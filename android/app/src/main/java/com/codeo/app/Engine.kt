package com.codeo.app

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
 * Runs the Codeo AI engine (Python) inside Termux and streams its output.
 *
 * App and Termux share a folder in public storage: the app writes run.sh and ai_engine.py there, Termux writes
 * `log`, `log.err` and `done`, and the app tails them. Permission questions travel as files too
 * (`ask/request.json` from the engine, `ask/answer` from the app), so "ask before every action" works on the phone.
 */
class Engine(private val ctx: Context) {
    companion object {
        const val TERMUX = "com.termux"
        const val REPO = "shadoww47/codeo"
        const val SETUP_COMMAND = "CODEO_REPO=$REPO curl -fsSL https://raw.githubusercontent.com/$REPO/main/tools/termux-setup.sh | bash"

        const val NOT_INSTALLED = "Termux is not installed. Install Termux from F-Droid or its GitHub releases (not the old Play Store version), then try again. Details: Info > Engine status."
        const val NOT_ALLOWED = "Android would not hand the job to Termux. Give Codeo the permission \"Run commands in Termux environment\" (Android Settings > Apps > Codeo > Permissions > Additional permissions) and try again. Details: Info > Engine status."

        fun q(s: String) = "'" + s.replace("'", "'\\''") + "'"
    }

    val outDir: File get() = File(Environment.getExternalStorageDirectory(), "Download/codeo_out")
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
        lastError = ""
        return try {
            val ok = try {
                androidx.core.content.ContextCompat.startForegroundService(ctx, i) != null
            } catch (e: Exception) {
                ctx.startService(i) != null
            }
            if (!ok) lastError = "Termux did not accept the request. Open Termux and make sure ~/.termux/termux.properties has allow-external-apps=true, then close and reopen Termux."
            ok
        } catch (e: Exception) {
            lastError = "${e.javaClass.simpleName}: ${e.message}"
            false
        }
    }

    /** Why the last hand-off to Termux failed (shown with the permission hint). */
    var lastError: String = ""
        private set

    fun notAllowed(): String = if (lastError.isEmpty()) NOT_ALLOWED else "$NOT_ALLOWED\nAndroid said: $lastError"

    fun hasRunPermission(): Boolean =
        androidx.core.content.ContextCompat.checkSelfPermission(ctx, "com.termux.permission.RUN_COMMAND") == PackageManager.PERMISSION_GRANTED

    /** Settings > Termux > Test. */
    fun ping(): Result<String> {
        if (!termuxInstalled()) return Result.failure(IllegalStateException(NOT_INSTALLED))
        runDir.mkdirs()
        val out = File(runDir, "ping").also { it.delete() }
        val cmd = "{ echo codeo-ok; python3 --version; ls -l \"\$HOME/.codeo/codeo\"; } > ${q(out.path)} 2>&1"
        if (!termuxRun(cmd)) return Result.failure(IllegalStateException(notAllowed()))
        val t0 = System.currentTimeMillis()
        while (System.currentTimeMillis() - t0 < 20_000) {
            val t = out.takeIf { it.isFile }?.readText().orEmpty()
            if ("codeo-ok" in t) {
                Thread.sleep(600)
                return Result.success(out.readText())
            }
            Thread.sleep(250)
        }
        return Result.failure(IllegalStateException("No answer from Termux after 20 seconds. ${notAllowed()}"))
    }

    private fun skillsJson(): String = SkillStore(ctx).json()

    fun engineArgs(s: Settings, prompt: String, files: List<File>, chatId: String, mode: Mode = Mode.CODE, project: String = "", model: String? = null): List<String> {
        val a = mutableListOf("-p", s.provider, "-e", s.endpoint, "-m", model ?: s.model)
        if (s.apiKey.isNotEmpty()) a += listOf("-k", s.apiKey)
        files.take(40).forEach { a += listOf("-f", it.path) }
        if (mode == Mode.CHAT) {
            a += listOf("--talk", "--session", File(runDir, "talk_$chatId.json").path, "--timeout", "120", "--max-tokens", "4096", "--retries", "3")
            a += prompt
            return a
        }
        a += listOf("--agent", "--role", "code", "--sandbox", project.ifEmpty { workDir.path }, "--session", File(runDir, "session_$chatId.json").path)
        a += listOf("--timeout", "120", "--max-tokens", "4096", "--retries", "3", "--max-steps", s.maxSteps.toString())
        if (s.thinking) a += "--thinking"
        when (s.perm) {
            Perm.YOLO -> a += "--yolo"
            Perm.AUTO -> a += "--confine"
            Perm.ASK -> a += listOf("--confine", "--ask", askDir.path)
            Perm.REVIEW -> a += listOf("--confine", "--ask", askDir.path, "--ask-tools", "write_file,edit_file")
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
            append("export PYTHONUNBUFFERED=1 CODEO_USAGE=1\n")
            Settings(ctx).githubToken.takeIf { it.isNotEmpty() }?.let { append("export CODEO_GIT_TOKEN=${q(it)}\n") }
            append("export CODEO_CANCEL_FILE=$r/cancel\n")
            append("export CODEO_BIN=\"\$HOME/.codeo/codeo\"\n")
            append("export PATH=\"\$HOME/.codeo/bin:\$PATH\"\n")
            append("if ! command -v python3 >/dev/null 2>&1; then echo 'python3 is not installed in Termux: open Info > Engine status in Codeo' > $r/log.err; echo 127 > $r/done; exit 0; fi\n")
            val py = q(File(runDir, "ai_engine.py").path)
            val a = args.joinToString(" ") { q(it) }
            append("export CODEO_ENGINE_PY=$py\n")
            if (Settings(ctx).engineKind == "rust") {
                // Rust engine when the helper binary has it; otherwise (old binary) the Python engine runs as before
                append("if [ -x \"\$CODEO_BIN\" ] && \"\$CODEO_BIN\" --help 2>/dev/null | grep -q ' agent '; then\n")
                append("  \"\$CODEO_BIN\" agent $a > $r/log 2> $r/log.err\n")
                append("else\n  python3 -u $py $a > $r/log 2> $r/log.err\nfi\n")
            } else {
                append("python3 -u $py $a > $r/log 2> $r/log.err\n")
            }
            append("echo \$? > $r/done\n")
        }
    }

    /** Runs one shell command in [cwd]; the command is written to a file, so no quoting problems. */
    private fun shellScript(cwd: String): String {
        val r = q(runDir.path)
        return buildString {
            append("rm -f -- \"\$0\"\n")
            append("cd $r || exit 1\n")
            append("rm -f $r/done $r/cancel $r/log.err\n: > $r/log\n")
            append("export PATH=\"\$HOME/.codeo/bin:\$PATH\" TERM=dumb NO_COLOR=1\n")
            append("bash -c 'cd \"\$1\" 2>/dev/null || cd \"\$HOME\"; . \"\$2\"; ec=\$?; pwd > \"\$3\"; exit \$ec' _ ${q(cwd)} $r/cmd.sh $r/cwd > $r/log 2>&1 &\n")
            append("pid=\$!\n")
            append("while kill -0 \$pid 2>/dev/null; do\n")
            append("  if [ -f $r/cancel ]; then pkill -TERM -P \$pid 2>/dev/null; kill \$pid 2>/dev/null; break; fi\n")
            append("  sleep 0.3\n")
            append("done\n")
            append("wait \$pid 2>/dev/null\n")
            append("echo \$? > $r/done\n")
        }
    }

    /** Removes conversation files the engine keeps in the shared folder (used by privacy mode). */
    fun wipeSessions() {
        try {
            (runDir.listFiles() ?: emptyArray()).filter { it.name.startsWith("session_") || it.name.startsWith("talk_") || it.name in setOf("log", "log.err", "cmd.sh", "cwd", "done") }.forEach { it.delete() }
            File(runDir, "in").deleteRecursively()
            File(runDir, "undo").deleteRecursively()
        } catch (e: Exception) {
        }
    }

    /** Folder the last terminal command ended in (so `cd` sticks between commands). */
    fun lastCwd(): String? = File(runDir, "cwd").takeIf { it.isFile }?.readText()?.trim()?.takeIf { it.isNotEmpty() }

    fun lastExit(): Int? = File(runDir, "done").takeIf { it.isFile }?.readText()?.trim()?.toIntOrNull()

    /**
     * First-time setup without any screen: runs the setup command inside Termux and waits for the "ready" mark.
     * Returns an error text, or null when the engine is ready. Call it off the main thread.
     */
    fun autoSetup(onStatus: (String) -> Unit): String? {
        if (!termuxInstalled()) return NOT_INSTALLED
        if (termuxReady()) return null
        runDir.mkdirs()
        val log = File(runDir, "setup.log").also { it.delete() }
        if (!termuxRun("($SETUP_COMMAND) > ${q(log.path)} 2>&1")) return notAllowed()
        val t0 = System.currentTimeMillis()
        var shown = ""
        while (System.currentTimeMillis() - t0 < 20 * 60_000) {
            if (termuxReady()) return null
            val last = log.takeIf { it.isFile }?.readText()?.lines()?.lastOrNull { it.isNotBlank() }?.trim().orEmpty().take(90)
            if (last.isNotEmpty() && last != shown) {
                shown = last
                onStatus(last)
            }
            if (System.currentTimeMillis() - t0 > 45_000 && !log.isFile) return notAllowed()
            Thread.sleep(1500)
        }
        return "Setting up took longer than 20 minutes. Open Info > Engine status for details."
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
        onAsk: (tool: String, what: String, preview: String) -> Unit,
        mode: Mode = Mode.CODE,
        project: String = "",
        shell: String? = null,
        shellCwd: String = "",
        modelOverride: String? = null,
    ): String? {
        if (!termuxInstalled()) return NOT_INSTALLED
        if (!hasAllFiles()) return "Codeo needs \"All files access\" so Termux can share files with it: Allow it when Android asks."
        try {
            runDir.mkdirs()
            workDir.mkdirs()
            askDir.mkdirs()
        } catch (e: Exception) {
            return "cannot create ${runDir.path}: ${e.message}"
        }
        cancelled = false
        resetAsk()
        listOf("log", "log.err", "done", "cancel").forEach { File(runDir, it).delete() }
        val sh = File(runDir, "run.sh")
        if (shell != null) {
            File(runDir, "cmd.sh").writeText(shell + "\n")
            sh.writeText(shellScript(shellCwd.ifEmpty { workDir.path }))
        } else {
            File(runDir, "ai_engine.py").writeBytes(ctx.assets.open("ai_engine.py").use { it.readBytes() })
            File(runDir, "skills.json").writeText(skillsJson())
            sh.writeText(script(engineArgs(s, prompt, files, chatId, mode, project, modelOverride)))
        }
        if (!termuxRun("bash ${q(sh.path)}")) {
            sh.delete()
            return notAllowed()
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
                        onAsk(o.optString("tool"), o.optString("what"), o.optString("preview"))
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
                return "Termux did not start the engine within 30 seconds. ${notAllowed()}"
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
