package com.codeo.app

import android.content.Context
import android.content.Intent
import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.core.content.FileProvider
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import java.io.File
import java.util.zip.ZipEntry
import java.util.zip.ZipOutputStream

object Exporter {
    private val skip = setOf(".git", "node_modules", "build", "target", ".gradle", "__pycache__", ".idea")

    fun dir(ctx: Context) = File(ctx.cacheDir, "exports").apply { mkdirs() }

    fun safe(s: String) = s.replace(Regex("[^A-Za-z0-9._-]+"), "_").trim('_').ifEmpty { "codeo" }.take(60)

    /** Zips a folder (without .git, node_modules and build output). Returns the zip and the number of files. */
    fun zipFolder(ctx: Context, folder: File): Pair<File, Int> {
        val out = File(dir(ctx), safe(folder.name) + ".zip")
        var n = 0
        ZipOutputStream(out.outputStream().buffered()).use { z ->
            folder.walkTopDown().onEnter { it.name !in skip }.filter { it.isFile && it.length() < 50_000_000 }.forEach { f ->
                z.putNextEntry(ZipEntry(f.relativeTo(folder).path.replace('\\', '/')))
                f.inputStream().use { it.copyTo(z) }
                z.closeEntry()
                n++
            }
        }
        // a copy the Files app can see
        runCatching {
            val pub = File(android.os.Environment.getExternalStorageDirectory(), "Download/Codeo").apply { mkdirs() }
            out.copyTo(File(pub, out.name), overwrite = true)
        }
        return out to n
    }

    fun share(ctx: Context, f: File, mime: String) {
        val uri = FileProvider.getUriForFile(ctx, ctx.packageName + ".files", f)
        val i = Intent(Intent.ACTION_SEND).setType(mime).putExtra(Intent.EXTRA_STREAM, uri).addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION)
        ctx.startActivity(Intent.createChooser(i, "Share").addFlags(Intent.FLAG_ACTIVITY_NEW_TASK))
    }

    /** Plain-text backup of every chat and the portable settings (never the API key). */
    fun backupJson(ctx: Context, s: Settings): String {
        val store = ChatStore(ctx)
        val chats = org.json.JSONArray()
        store.list().forEach { m ->
            val (t, ls) = store.load(m.id) ?: return@forEach
            chats.put(org.json.JSONObject().put("id", m.id).put("title", t).put("project", m.project).put("lines", org.json.JSONArray().also { a -> ls.forEach { a.put(org.json.JSONObject().put("k", it.k).put("t", it.t)) } }))
        }
        val set = org.json.JSONObject().put("customInstructions", s.customInstructions).put("style", s.style).put("serifAnswers", s.serifAnswers)
            .put("searxUrl", s.searxUrl).put("memory", s.memory).put("userName", s.userName).put("model", s.model).put("provider", s.provider)
        return org.json.JSONObject().put("app", "codeo").put("version", 1).put("chats", chats).put("settings", set).toString()
    }

    /** Restores a backup. Returns the number of chats added, or -1 when the file is not a Codeo backup. */
    fun restoreJson(ctx: Context, s: Settings, text: String): Int = try {
        val o = org.json.JSONObject(text)
        if (o.optString("app") != "codeo") -1 else {
            val store = ChatStore(ctx)
            val have = store.list().map { it.id }.toSet()
            val a = o.optJSONArray("chats")
            var n = 0
            for (i in 0 until (a?.length() ?: 0)) {
                val c = a!!.getJSONObject(i)
                val id = c.optString("id").ifEmpty { store.newId() }.let { if (it in have) store.newId() else it }
                val la = c.getJSONArray("lines")
                store.save(id, c.optString("title"), (0 until la.length()).map { ChatLine(la.getJSONObject(it).getInt("k"), la.getJSONObject(it).getString("t")) }, c.optString("project"))
                n++
            }
            o.optJSONObject("settings")?.let { st ->
                s.customInstructions = st.optString("customInstructions", s.customInstructions)
                s.style = st.optString("style", s.style)
                s.serifAnswers = st.optBoolean("serifAnswers", s.serifAnswers)
                s.searxUrl = st.optString("searxUrl", s.searxUrl)
                s.memory = st.optString("memory", s.memory)
                s.userName = st.optString("userName", s.userName)
            }
            n
        }
    } catch (e: Exception) {
        -1
    }

    /** Draws an answer as a plain card image (white page, dark text) and shares it. */
    fun shareImage(ctx: Context, markdown: String) {
        val plain = markdown.lineSequence().joinToString("\n") { l ->
            l.replace(Regex("^#{1,6}\\s*"), "").replace("**", "").replace("`", "").replace(Regex("^\\s*[-*]\\s+"), "\u2022 ")
        }.trim().take(6000)
        val w = 1080
        val pad = 72
        val tp = android.text.TextPaint(android.graphics.Paint.ANTI_ALIAS_FLAG).apply { color = 0xFF1F1E1D.toInt(); textSize = 40f }
        val tag = android.text.TextPaint(android.graphics.Paint.ANTI_ALIAS_FLAG).apply { color = 0xFF8A857D.toInt(); textSize = 30f }
        val layout = android.text.StaticLayout.Builder.obtain(plain, 0, plain.length, tp, w - pad * 2).setLineSpacing(10f, 1f).build()
        val h = pad + layout.height + 60 + 30 + pad
        val bmp = android.graphics.Bitmap.createBitmap(w, h, android.graphics.Bitmap.Config.ARGB_8888)
        val cv = android.graphics.Canvas(bmp)
        cv.drawColor(0xFFFAF9F5.toInt())
        cv.save(); cv.translate(pad.toFloat(), pad.toFloat()); layout.draw(cv); cv.restore()
        cv.drawText("Codeo", pad.toFloat(), (h - pad).toFloat(), tag)
        val f = File(ctx.cacheDir, "share").apply { mkdirs() }.let { File(it, "answer.png") }
        f.outputStream().use { bmp.compress(android.graphics.Bitmap.CompressFormat.PNG, 100, it) }
        share(ctx, f, "image/png")
    }

    /** Saves every code block of an answer as a file and zips them. Returns null when there are none. */
    fun zipCodeBlocks(ctx: Context, markdown: String): File? {
        val blocks = Regex("```([^\\n`]*)\\n([\\s\\S]*?)```").findAll(markdown).toList()
        if (blocks.isEmpty()) return null
        val ext = mapOf("kotlin" to "kt", "python" to "py", "javascript" to "js", "typescript" to "ts", "rust" to "rs", "bash" to "sh", "shell" to "sh", "html" to "html", "css" to "css", "json" to "json", "java" to "java", "c" to "c", "cpp" to "cpp", "go" to "go", "xml" to "xml", "yaml" to "yml", "sql" to "sql", "markdown" to "md")
        val out = File(dir(ctx), "codeo-files.zip")
        val used = HashSet<String>()
        ZipOutputStream(out.outputStream().buffered()).use { z ->
            blocks.forEachIndexed { i, m ->
                val info = m.groupValues[1].trim()
                val lang = info.substringBefore(' ').lowercase()
                var name = info.substringAfter(' ', "").trim().takeIf { it.contains('.') && !it.contains(' ') }
                    ?: Regex("^(?://|#|--|<!--)\\s*(?:file(?:name)?:\\s*)?([\\w./-]+\\.\\w+)").find(m.groupValues[2].trimStart())?.groupValues?.get(1)
                    ?: "file${i + 1}." + (ext[lang] ?: lang.ifEmpty { "txt" })
                name = name.trimStart('/').replace("..", "_")
                while (!used.add(name)) name = "copy_$name"
                z.putNextEntry(ZipEntry(name))
                z.write(m.groupValues[2].toByteArray())
                z.closeEntry()
            }
        }
        return out
    }

    /** Writes the chat as a simple A4 PDF (plain text, wrapped, monospace for code lines) and returns the file. */
    fun chatPdf(ctx: Context, title: String, markdown: String): File {
        val doc = android.graphics.pdf.PdfDocument()
        val w = 595
        val h = 842
        val margin = 48f
        val body = android.graphics.Paint().apply { textSize = 11f; color = android.graphics.Color.rgb(30, 28, 24); isAntiAlias = true }
        val mono = android.graphics.Paint(body).apply { typeface = android.graphics.Typeface.MONOSPACE; textSize = 9.5f }
        val head = android.graphics.Paint(body).apply { textSize = 15f; typeface = android.graphics.Typeface.create(android.graphics.Typeface.SERIF, android.graphics.Typeface.BOLD) }
        var page = doc.startPage(android.graphics.pdf.PdfDocument.PageInfo.Builder(w, h, 1).create())
        var canvas = page.canvas
        var y = margin
        var n = 1
        fun newPage() {
            doc.finishPage(page)
            n++
            page = doc.startPage(android.graphics.pdf.PdfDocument.PageInfo.Builder(w, h, n).create())
            canvas = page.canvas
            y = margin
        }
        fun line(text: String, paint: android.graphics.Paint) {
            val lh = paint.textSize * 1.4f
            // wrap to the page width
            var rest = text
            do {
                var cut = paint.breakText(rest, true, w - 2 * margin, null).coerceAtLeast(1)
                if (cut < rest.length) rest.lastIndexOf(' ', cut).takeIf { it > cut / 2 }?.let { cut = it + 1 }
                if (y + lh > h - margin) newPage()
                canvas.drawText(rest.substring(0, cut).trimEnd(), margin, y + paint.textSize, paint)
                y += lh
                rest = rest.substring(cut)
            } while (rest.isNotEmpty())
        }
        line(title.ifEmpty { "Codeo chat" }, head)
        y += 8f
        var code = false
        for (raw in markdown.lines()) {
            if (raw.trim().startsWith("```")) { code = !code; continue }
            val t = raw.replace("\t", "    ")
            when {
                code -> line(t.ifEmpty { " " }, mono)
                t.startsWith("#") -> { y += 4f; line(t.trimStart('#', ' '), head.also { it.textSize = 13f }) }
                t.isBlank() -> y += 6f
                else -> line(t, body)
            }
        }
        doc.finishPage(page)
        val f = File(dir(ctx), safe(title.ifEmpty { "chat" }) + ".pdf")
        f.outputStream().use { doc.writeTo(it) }
        doc.close()
        return f
    }

    fun shareText(ctx: Context, text: String) {
        val i = Intent(Intent.ACTION_SEND).setType("text/plain").putExtra(Intent.EXTRA_TEXT, text)
        ctx.startActivity(Intent.createChooser(i, "Share").addFlags(Intent.FLAG_ACTIVITY_NEW_TASK))
    }
}

@Composable
fun ExportScreen(vm: MainViewModel) {
    val ctx = LocalContext.current
    val scope = rememberCoroutineScope()
    var status by remember { mutableStateOf("") }
    var busy by remember { mutableStateOf(false) }
    val projects = remember(vm.version) { vm.projects(false) }
    Column(Modifier.fillMaxSize().verticalScroll(rememberScrollState()).padding(16.dp)) {
        Text("Zip and export", fontSize = 24.sp, fontWeight = FontWeight.SemiBold)
        Text("Pack a project into a zip, or save this chat as a file. Zip files you attach to a chat are read too: Codeo lists what is inside and reads the text files.", color = MaterialTheme.colorScheme.onSurfaceVariant, modifier = Modifier.padding(top = 6.dp, bottom = 10.dp))
        Surface(shape = RoundedCornerShape(16.dp), color = MaterialTheme.colorScheme.surface, modifier = Modifier.fillMaxWidth().padding(vertical = 5.dp)) {
            Column(Modifier.padding(16.dp)) {
                Text("This chat", fontWeight = FontWeight.Medium, fontSize = 17.sp)
                Text(if (!vm.hasChat) "Nothing to export yet." else vm.chatTitle.ifEmpty { "Untitled chat" }, color = MaterialTheme.colorScheme.onSurfaceVariant, modifier = Modifier.padding(top = 2.dp, bottom = 10.dp), maxLines = 1, overflow = TextOverflow.Ellipsis)
                Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                    Button(enabled = vm.hasChat && !busy, onClick = {
                        val f = File(Exporter.dir(ctx), Exporter.safe(vm.chatTitle.ifEmpty { "chat" }) + ".md")
                        f.writeText(vm.chatMarkdown())
                        Exporter.share(ctx, f, "text/markdown")
                        status = "Saved ${f.name}"
                    }) { Icon(Ic.SHARE, MaterialTheme.colorScheme.onPrimary, 18.dp); Spacer(Modifier.width(8.dp)); Text("Share file") }
                    OutlinedButton(enabled = vm.hasChat && !busy, onClick = {
                        val r = runCatching { Exporter.chatPdf(ctx, vm.chatTitle, vm.chatMarkdown()) }
                        r.onSuccess { Exporter.share(ctx, it, "application/pdf"); status = "Saved ${it.name}" }
                        r.onFailure { status = "Could not make the PDF: ${it.message}" }
                    }) { Text("PDF") }
                    OutlinedButton(enabled = vm.hasChat, onClick = { Exporter.shareText(ctx, vm.chatMarkdown()) }) { Icon(Ic.COPY, MaterialTheme.colorScheme.onSurface, 18.dp); Spacer(Modifier.width(8.dp)); Text("Share text") }
                }
            }
        }
        Text("Zip a project", color = MaterialTheme.colorScheme.onSurfaceVariant, fontSize = 14.sp, modifier = Modifier.padding(top = 14.dp, bottom = 4.dp))
        if (projects.isEmpty()) Text("No projects yet. Make one in Projects.", color = MaterialTheme.colorScheme.onSurfaceVariant)
        projects.forEach { p ->
            Surface(shape = RoundedCornerShape(16.dp), color = MaterialTheme.colorScheme.surface, modifier = Modifier.fillMaxWidth().padding(vertical = 5.dp)) {
                Row(Modifier.padding(14.dp), verticalAlignment = Alignment.CenterVertically) {
                    Icon(Ic.FOLDER, MaterialTheme.colorScheme.onSurfaceVariant, 22.dp)
                    Text(p.name, fontSize = 17.sp, maxLines = 1, overflow = TextOverflow.Ellipsis, modifier = Modifier.weight(1f).padding(horizontal = 12.dp))
                    OutlinedButton(enabled = !busy, onClick = {
                        busy = true
                        status = "Zipping ${p.name}..."
                        scope.launch {
                            val r = withContext(Dispatchers.IO) { runCatching { Exporter.zipFolder(ctx, File(p.path)) } }
                            busy = false
                            r.onSuccess { (f, n) -> status = "Zipped $n files into ${f.name} (also saved in Download/Codeo)"; Exporter.share(ctx, f, "application/zip") }
                            r.onFailure { status = "Could not zip: ${it.message}" }
                        }
                    }) { Icon(Ic.ARCHIVE, MaterialTheme.colorScheme.onSurface, 18.dp); Spacer(Modifier.width(8.dp)); Text("Zip") }
                }
            }
        }
        if (status.isNotEmpty()) Text(status, color = MaterialTheme.colorScheme.onSurfaceVariant, fontSize = 14.sp, modifier = Modifier.padding(top = 12.dp))
    }
}
