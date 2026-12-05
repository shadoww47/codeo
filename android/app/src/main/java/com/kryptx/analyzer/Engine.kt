package com.kryptx.analyzer

import android.content.ComponentName
import android.content.Context
import android.content.Intent
import android.content.pm.PackageManager
import android.os.Build
import android.os.Environment
import org.json.JSONObject
import java.io.File
import java.io.RandomAccessFile

/**
 * Runs the Kryptx AI engine (Python) inside Termux and streams its output.
 *
 * App and Termux share a folder in public storage: the app writes run.sh and ai_engine.py there, Termux writes
 * `log`, `log.err` and `done`, and the app tails them. Permission questions travel as files too
 * (`ask/request.json` from the engine, `ask/answer` from the app), so "ask before every action" works on the phone.
 */
class Engine(private val ctx: Context) {
    companion object {
        const val TERMUX = "com.termux"
        const val REPO = "shadoww47/kryptx"
        const val SETUP_COMMAND = "KRYPTX_REPO=$REPO curl -fsSL https://raw.githubusercontent.com/$REPO/main/tools/termux-setup.sh | bash"

        private const val NOT_INSTALLED = "Termux is not installed. Install Termux from F-Droid or its GitHub releases (not the old Play Store version), then open Settings > Termux in Kryptx."
        private const val NOT_ALLOWED = "Android would not hand the job to Termux. In Settings > Termux: (1) run the setup command once in Termux, (2) give Kryptx the permission \"Run commands in Termux environment\" (Android Settings > Apps > Kryptx > Permissions > Additional permissions), then tap Test."

        fun q(s: String) = "'" + s.replace("'", "'\\''") + "'"
    }

    val outDir: File get() = File(Environment.getExternalStorageDirectory(), "Download/kryptx_out")
    val runDir: File get() = File(outDir, ".run")
    val workDir: File get() = File(outDir, "work")
    private val askDir: File get() = File(runDir, "ask")

    fun termuxInstalled(): Boolean = try {
        ctx.packageManager.getPackageInfo(TERMUX, 0)
        true
    } catch (e: PackageManager.NameNotFoundException) {
        false
    }

    fun hasAllFiles(): Boolean = if (Build.VERSION.SDK_INT >= 30) Environment.isExternalStorageManager() else true

    fun termuxReady(): Boolean = File(runDir, "ready").isFile

    /** Hands a bash command to Termux without opening its window. */
    private fun termuxRun(cmd: String): Boolean {
        val i = Intent("com.termux.RUN_COMMAND").apply {
            component = ComponentName(TERMUX, "com.termux.app.RunCommandService")
            putExtra("com.termux.RUN_COMMAND_PATH", "/data/data/com.termux/files/usr/bin/bash")
            putExtra("com.termux.RUN_COMMAND_ARGUMENTS", arrayOf("-c", cmd))
            putExtra("com.termux.RUN_COMMAND_BACKGROUND", true)
        }
        return try {
            ctx.startService(i) != null
        } catch (e: Exception) {
            false
        }
    }

    /** Settings > Termux > Test. */
    fun ping(): Result<String> {
        if (!termuxInstalled()) return Result.failure(IllegalStateException(NOT_INSTALLED))
        runDir.mkdirs()
        val out = File(runDir, "ping").also { it.delete() }
        val cmd = "{ echo kryptx-ok; python3 --version; ls -l \"\$HOME/.kryptx/kryptx\"; } > ${q(out.path)} 2>&1"
        if (!termuxRun(cmd)) return Result.failure(IllegalStateException(NOT_ALLOWED))
        val t0 = System.currentTimeMillis()
        while (System.currentTimeMillis() - t0 < 20_000) {
            val t = out.takeIf { it.isFile }?.readText().orEmpty()
            if ("kryptx-ok" in t) {
                Thread.sleep(600)
                return Result.success(out.readText())
            }
            Thread.sleep(250)
        }
        return Result.failure(IllegalStateException("No answer from Termux after 20 seconds. $NOT_ALLOWED"))
    }

    private fun skillsJson(): String {
        val arr = org.json.JSONArray()
        val names = ctx.assets.list("skills") ?: emptyArray()
        for (n in names) {
            val text = ctx.assets.open("skills/$n").bufferedReader().use { it.readText() }
            val m = Regex("^---\\s*\\n(.*?)\\n---\\s*\\n(.*)$", RegexOption.DOT_MATCHES_ALL).find(text) ?: continue
            fun field(k: String) = Regex("^$k:\\s*(.*)$", RegexOption.MULTILINE).find(m.groupValues[1])?.groupValues?.get(1)?.trim().orEmpty()
            val name = field("name").ifEmpty { n.removeSuffix(".md") }
            arr.put(JSONObject().put("name", name).put("description", field("description")).put("body", m.groupValues[2].trim()).put("pinned", false))
        }
        return JSONObject().put("skills", arr).toString()
    }

    fun engineArgs(s: Settings, prompt: String, files: List<File>, chatId: String): List<String> {
        val a = mutableListOf("-p", s.provider, "-e", s.endpoint, "-m", s.model)
        if (s.apiKey.isNotEmpty()) a += listOf("-k", s.apiKey)
        files.take(40).forEach { a += listOf("-f", it.path) }
        a += listOf("--agent", "--sandbox", workDir.path, "--session", File(runDir, "session_$chatId.json").path)
        a += listOf("--timeout", "120", "--max-tokens", "4096", "--retries", "3", "--max-steps", s.maxSteps.toString())
        if (s.thinking) a += "--thinking"
        when (s.perm) {
            Perm.YOLO -> a += "--yolo"
            Perm.AUTO -> a += "--confine"
            Perm.ASK -> a += listOf("--confine", "--ask", askDir.path)
        }
        a += listOf("--notes", File(runDir, "notes_$chatId.json").path, "--skills", File(runDir, "skills.json").path)
        a += prompt
        return a
    }

    private fun script(args: List<String>): String {
        val r = q(runDir.path)
        return buildString {
            append("rm -f -- \"\$0\"\n")
            append("cd $r || exit 1\n")
            append("rm -f $r/done $r/cancel $r/log.err\n: > $r/log\n")
            append("export PYTHONUNBUFFERED=1 KRYPTX_USAGE=1\n")
            append("export KRYPTX_CANCEL_FILE=$r/cancel\n")
            append("export KRYPTX_BIN=\"\$HOME/.kryptx/kryptx\"\n")
            append("export PATH=\"\$HOME/.kryptx/bin:\$PATH\"\n")
            append("if ! command -v python3 >/dev/null 2>&1; then echo 'python3 is not installed in Termux: run the Kryptx setup command (Settings > Termux)' > $r/log.err; echo 127 > $r/done; exit 0; fi\n")
            append("python3 -u ${q(File(runDir, "ai_engine.py").path)} ${args.joinToString(" ") { q(it) }} > $r/log 2> $r/log.err\n")
            append("echo \$? > $r/done\n")
        }
    }

    @Volatile private var cancelled = false

    fun cancel() {
        cancelled = true
        File(runDir, "cancel").writeText("1")
    }

    /** Answer to a permission request: "y", "a" (always for this tool) or "n". */
    fun answer(v: String) {
        askDir.mkdirs()
        File(askDir, "answer").writeText(v)
    }

    fun resetAsk() {
        listOf("request.json", "answer", "always.txt").forEach { File(askDir, it).delete() }
    }

    /**
     * Runs one request. Blocks until the engine is done; call it off the main thread.
     * Files must already be readable by Termux (see [FileShare.copyToDir]).
     */
    fun run(
        s: Settings,
        prompt: String,
        files: List<File>,
        chatId: String,
        onChunk: (String) -> Unit,
        onAsk: (tool: String, what: String) -> Unit,
    ): String? {
        if (!termuxInstalled()) return NOT_INSTALLED
        if (!hasAllFiles()) return "Kryptx needs \"All files access\" so Termux can share files with it: Settings > Termux > Allow."
        try {
            runDir.mkdirs()
            workDir.mkdirs()
            askDir.mkdirs()
        } catch (e: Exception) {
            return "cannot create ${runDir.path}: ${e.message}"
        }
        cancelled = false
        resetAsk()
        File(runDir, "ai_engine.py").writeBytes(ctx.assets.open("ai_engine.py").use { it.readBytes() })
        File(runDir, "skills.json").writeText(skillsJson())
        listOf("log", "log.err", "done", "cancel").forEach { File(runDir, it).delete() }
        val sh = File(runDir, "run.sh")
        sh.writeText(script(engineArgs(s, prompt, files, chatId)))
        if (!termuxRun("bash ${q(sh.path)}")) {
            sh.delete()
            return NOT_ALLOWED
        }

        val log = File(runDir, "log")
        var offset = 0L
        var carry = ByteArray(0)
        fun readNew(final: Boolean): String {
            if (!log.isFile) return ""
            val fresh = RandomAccessFile(log, "r").use { f ->
                f.seek(offset)
                ByteArray((f.length() - offset).toInt().coerceAtLeast(0)).also { f.readFully(it) }
            }
            offset += fresh.size
            val all = carry + fresh
            // cut at the last newline: a newline byte is never inside a multi-byte character
            val cut = if (final) all.size else all.lastIndexOf(10.toByte()) + 1
            carry = all.copyOfRange(cut, all.size)
            return String(all, 0, cut, Charsets.UTF_8)
        }

        val t0 = System.currentTimeMillis()
        var cancelAt = 0L
        var lastAsk = ""
        val done = File(runDir, "done")
        while (true) {
            if (cancelled && cancelAt == 0L) cancelAt = System.currentTimeMillis()
            readNew(false).takeIf { it.isNotEmpty() }?.let(onChunk)
            val req = File(askDir, "request.json")
            if (req.isFile) {
                val raw = req.readText()
                if (raw != lastAsk) {
                    lastAsk = raw
                    try {
                        val o = JSONObject(raw)
                        onAsk(o.optString("tool"), o.optString("what"))
                    } catch (e: Exception) {
                        // half-written file: read it again next round
                        lastAsk = ""
                    }
                }
            } else {
                lastAsk = ""
            }
            if (done.isFile) {
                Thread.sleep(250)
                readNew(true).takeIf { it.isNotEmpty() }?.let(onChunk)
                break
            }
            if (!log.exists() && System.currentTimeMillis() - t0 > 30_000) {
                sh.delete()
                return "Termux did not start the engine within 30 seconds. $NOT_ALLOWED"
            }
            if (cancelAt != 0L && System.currentTimeMillis() - cancelAt > 20_000) {
                onChunk("! stopped\n")
                break
            }
            Thread.sleep(150)
        }
        File(runDir, "log.err").takeIf { it.isFile }?.readText()?.takeLast(6000)?.lines()?.filter { it.isNotBlank() }?.forEach { onChunk("! $it\n") }
        sh.delete()
        return null
    }
}
