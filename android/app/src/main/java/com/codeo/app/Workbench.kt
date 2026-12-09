package com.codeo.app

import android.annotation.SuppressLint
import android.content.Intent
import android.net.Uri
import android.webkit.WebResourceRequest
import android.webkit.WebView
import android.webkit.WebViewClient
import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.foundation.text.selection.SelectionContainer
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.Button
import androidx.compose.material3.DropdownMenu
import androidx.compose.material3.DropdownMenuItem
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.graphics.luminance
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.AnnotatedString
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.OffsetMapping
import androidx.compose.ui.text.input.TransformedText
import androidx.compose.ui.text.input.VisualTransformation
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.compose.ui.viewinterop.AndroidView
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import java.io.File

private val Acc: Color get() = Accents.color
private val Err = Color(0xFFD1453B)

@Composable
private fun Box2(content: @Composable () -> Unit) {
    Surface(shape = RoundedCornerShape(10.dp), color = MaterialTheme.colorScheme.surface, border = BorderStroke(1.dp, MaterialTheme.colorScheme.outline), modifier = Modifier.fillMaxWidth().padding(vertical = 5.dp)) {
        Column(Modifier.padding(16.dp)) { content() }
    }
}

// ---------------------------------------------------------------------------------------------- file browser and editor

private class HighlightTransformation(val lang: String, val pal: Highlight.Palette) : VisualTransformation {
    override fun filter(text: AnnotatedString): TransformedText = TransformedText(Highlight.apply(text.text, lang, pal), OffsetMapping.Identity)
}

@Composable
fun FilesScreen(vm: MainViewModel) {
    val target = vm.editTarget
    if (target != null) {
        EditorView(target) { vm.editTarget = null }
        return
    }
    val root = remember(vm.project) { File(vm.project.ifEmpty { vm.projectsRoot.path }) }
    var dir by remember(root) { mutableStateOf(root) }
    var tick by remember { mutableStateOf(0) }
    var creating by remember { mutableStateOf<String?>(null) }
    var name by remember { mutableStateOf("") }
    var error by remember { mutableStateOf<String?>(null) }
    val entries = remember(dir, tick) { dir.listFiles()?.sortedWith(compareBy({ !it.isDirectory }, { it.name.lowercase() })) ?: emptyList() }
    creating?.let { kind ->
        AlertDialog(
            onDismissRequest = { creating = null },
            title = { Text(if (kind == "file") "New file" else "New folder") },
            text = { OutlinedTextField(value = name, onValueChange = { name = it }, singleLine = true, label = { Text("Name") }) },
            confirmButton = {
                TextButton(enabled = name.isNotBlank() && !name.contains('/'), onClick = {
                    val f = File(dir, name.trim())
                    try {
                        if (kind == "file") f.createNewFile() else f.mkdirs()
                        if (kind == "file") vm.editTarget = f
                        error = null
                    } catch (e: Exception) {
                        error = e.message
                    }
                    name = ""
                    creating = null
                    tick++
                }) { Text("Create") }
            },
            dismissButton = { TextButton(onClick = { creating = null }) { Text("Cancel") } },
        )
    }
    Column(Modifier.fillMaxSize().padding(horizontal = 14.dp)) {
        Text(
            dir.path.removePrefix(root.parent ?: ""), fontFamily = MonoFont, fontSize = 12.sp, color = MaterialTheme.colorScheme.onSurfaceVariant,
            maxLines = 1, overflow = TextOverflow.Ellipsis, modifier = Modifier.padding(vertical = 6.dp),
        )
        Row(Modifier.horizontalScroll(rememberScrollState()), horizontalArrangement = Arrangement.spacedBy(6.dp)) {
            if (dir != root) Pill("Up", icon = Ic.UP) { dir = dir.parentFile ?: root }
            Pill("File", icon = Ic.PLUS) { creating = "file" }
            Pill("Folder", icon = Ic.PLUS) { creating = "dir" }
            Pill("Project") { vm.showProjects = true }
            Pill("CODEO.md") { vm.openNotes() }
        }
        error?.let { Text(it, color = Err, fontSize = 13.sp) }
        if (!root.exists()) Text("This folder does not exist yet. Choose or create a project first.", modifier = Modifier.padding(top = 14.dp), color = MaterialTheme.colorScheme.onSurfaceVariant)
        LazyColumn(Modifier.fillMaxSize().padding(top = 8.dp)) {
            if (entries.isEmpty() && root.exists()) item { Text("Empty folder.", color = MaterialTheme.colorScheme.onSurfaceVariant, modifier = Modifier.padding(8.dp)) }
            items(entries, key = { it.path }) { f ->
                Row(
                    Modifier.fillMaxWidth().clip(RoundedCornerShape(12.dp)).clickable { if (f.isDirectory) dir = f else vm.editTarget = f }.padding(horizontal = 10.dp, vertical = 12.dp),
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    Box(Modifier.width(30.dp)) { Icon(if (f.isDirectory) Ic.FOLDER else Ic.FILE, Acc, 20.dp) }
                    Text(f.name, maxLines = 1, overflow = TextOverflow.Ellipsis, modifier = Modifier.weight(1f), fontWeight = if (f.isDirectory) FontWeight.SemiBold else FontWeight.Normal)
                    if (f.isFile) Text("${(f.length() + 1023) / 1024} KB", fontSize = 12.sp, color = MaterialTheme.colorScheme.onSurfaceVariant)
                }
            }
        }
    }
}

@Composable
private fun EditorView(file: File, close: () -> Unit) {
    val pal = if (MaterialTheme.colorScheme.background.luminance() < 0.5f) Highlight.dark else Highlight.light
    val problem = remember(file) {
        when {
            file.exists() && file.length() > 300_000 -> "This file is larger than 300 KB; it is too big to edit here."
            file.exists() && runCatching { file.inputStream().use { s -> val b = ByteArray(2000); b.copyOf(maxOf(s.read(b), 0)).any { it.toInt() == 0 } } }.getOrDefault(false) -> "This looks like a binary file."
            else -> null
        }
    }
    var text by remember(file) { mutableStateOf(if (problem == null && file.exists()) runCatching { file.readText() }.getOrDefault("") else "") }
    var saved by remember(file) { mutableStateOf(text) }
    var msg by remember { mutableStateOf("") }
    var confirmDelete by remember { mutableStateOf(false) }
    var confirmLeave by remember { mutableStateOf(false) }
    val dirty = text != saved
    fun save() {
        try {
            file.parentFile?.mkdirs()
            file.writeText(text)
            saved = text
            msg = "Saved"
        } catch (e: Exception) {
            msg = "Could not save: ${e.message}"
        }
    }
    if (confirmDelete) AlertDialog(
        onDismissRequest = { confirmDelete = false },
        title = { Text("Delete ${file.name}?") }, text = { Text("This cannot be undone.") },
        confirmButton = { TextButton(onClick = { file.delete(); confirmDelete = false; close() }) { Text("Delete", color = Err) } },
        dismissButton = { TextButton(onClick = { confirmDelete = false }) { Text("Cancel") } },
    )
    if (confirmLeave) AlertDialog(
        onDismissRequest = { confirmLeave = false },
        title = { Text("Unsaved changes") }, text = { Text("Save ${file.name} before leaving?") },
        confirmButton = { TextButton(onClick = { save(); confirmLeave = false; close() }) { Text("Save") } },
        dismissButton = { TextButton(onClick = { confirmLeave = false; close() }) { Text("Discard") } },
    )
    Column(Modifier.fillMaxSize().padding(horizontal = 14.dp)) {
        Row(verticalAlignment = Alignment.CenterVertically) {
            BackBtn("Back") { if (dirty) confirmLeave = true else close() }
            Text(file.name + if (dirty) " (unsaved)" else "", fontWeight = FontWeight.SemiBold, maxLines = 1, overflow = TextOverflow.Ellipsis, modifier = Modifier.weight(1f))
            TextButton(onClick = { confirmDelete = true }) { Text("Delete", color = Err) }
            Button(enabled = dirty && problem == null, onClick = { save() }) { Text("Save") }
        }
        if (msg.isNotEmpty()) Text(msg, fontSize = 12.sp, color = MaterialTheme.colorScheme.onSurfaceVariant)
        if (problem != null) Text(problem, modifier = Modifier.padding(top = 12.dp), color = Err)
        else Surface(shape = RoundedCornerShape(9.dp), color = MaterialTheme.colorScheme.surface, border = BorderStroke(1.dp, MaterialTheme.colorScheme.outline), modifier = Modifier.fillMaxSize().padding(vertical = 8.dp)) {
            BasicTextField(
                value = text, onValueChange = { text = it; msg = "" },
                textStyle = TextStyle(color = MaterialTheme.colorScheme.onSurface, fontFamily = MonoFont, fontSize = 13.sp, lineHeight = 19.sp),
                cursorBrush = SolidColor(Acc),
                visualTransformation = HighlightTransformation(file.extension.lowercase(), pal),
                modifier = Modifier.fillMaxSize().verticalScroll(rememberScrollState()).padding(12.dp),
            )
        }
    }
}

// ---------------------------------------------------------------------------------------------- web preview of the project

@SuppressLint("SetJavaScriptEnabled")
@Composable
fun SiteScreen(vm: MainViewModel) {
    val ctx = LocalContext.current
    val pages = remember(vm.project) {
        if (vm.project.isEmpty()) emptyList() else File(vm.project).walkTopDown().maxDepth(3).filter { it.isFile && it.extension.lowercase() in setOf("html", "htm") }.take(30).toList()
    }
    var url by remember { mutableStateOf(vm.siteUrl.ifEmpty { null } ?: pages.firstOrNull { it.name == "index.html" }?.let { "file://${it.path}" } ?: pages.firstOrNull()?.let { "file://${it.path}" } ?: "") }
    var web by remember { mutableStateOf<WebView?>(null) }
    fun norm(u: String): String = when {
        u.startsWith("/") -> "file://$u"
        u.startsWith("http://") || u.startsWith("https://") || u.startsWith("file://") -> u
        else -> "http://$u"
    }
    DisposableEffect(Unit) { onDispose { web?.destroy() } }
    Column(Modifier.fillMaxSize()) {
        Row(Modifier.padding(horizontal = 14.dp), verticalAlignment = Alignment.CenterVertically) {
            OutlinedTextField(value = url, onValueChange = { url = it }, singleLine = true, label = { Text("Page or address") }, modifier = Modifier.weight(1f))
            Spacer(Modifier.width(6.dp))
            Button(onClick = { web?.loadUrl(norm(url.trim())) }) { Text("Go") }
        }
        Row(Modifier.horizontalScroll(rememberScrollState()).padding(horizontal = 14.dp, vertical = 6.dp), horizontalArrangement = Arrangement.spacedBy(6.dp)) {
            pages.forEach { f -> Pill(f.path.removePrefix(vm.project + "/")) { url = "file://${f.path}"; web?.loadUrl(url) } }
            Pill("Reload") { web?.reload() }
            Pill("localhost:8080") { url = "http://localhost:8080"; web?.loadUrl(url) }
            Pill("Open in browser") { try { ctx.startActivity(Intent(Intent.ACTION_VIEW, Uri.parse(norm(url.trim()))).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)) } catch (e: Exception) { vm.notice = "Could not open it: ${e.message}" } }
        }
        if (pages.isEmpty() && url.isEmpty()) Text("No .html file in this project yet. Create a Web page project, ask Code mode to build one, or start a server (Build > Serve on port 8080) and press localhost:8080.", fontSize = 13.sp, color = MaterialTheme.colorScheme.onSurfaceVariant, modifier = Modifier.padding(14.dp))
        AndroidView(
            modifier = Modifier.weight(1f).fillMaxWidth(),
            factory = { c ->
                WebView(c).apply {
                    settings.javaScriptEnabled = true
                    settings.domStorageEnabled = true
                    settings.allowFileAccess = true
                    settings.allowContentAccess = false
                    @Suppress("DEPRECATION")
                    settings.allowFileAccessFromFileURLs = false
                    @Suppress("DEPRECATION")
                    settings.allowUniversalAccessFromFileURLs = false
                    webViewClient = object : WebViewClient() {
                        override fun shouldOverrideUrlLoading(view: WebView, request: WebResourceRequest): Boolean {
                            val sc = request.url.scheme
                            if (sc == "http" || sc == "https" || sc == "file") return false
                            return true // block javascript:, intent: and other schemes
                        }
                    }
                    if (url.isNotEmpty()) loadUrl(norm(url))
                    web = this
                }
            },
        )
    }
}

// ---------------------------------------------------------------------------------------------- prompt library

@Composable
fun PromptsScreen(vm: MainViewModel, use: () -> Unit) {
    val ctx = LocalContext.current
    val store = remember { PromptStore(ctx) }
    var tick by remember { mutableStateOf(0) }
    val list = remember(tick) { store.all() }
    var picked by remember { mutableStateOf<SavedPrompt?>(null) }
    var adding by remember { mutableStateOf(false) }
    picked?.let { sp ->
        val fields = PromptStore.fields(sp.body)
        val values = remember(sp) { mutableStateOf(mapOf<String, String>()) }
        AlertDialog(
            onDismissRequest = { picked = null },
            title = { Text(sp.title) },
            text = {
                Column(Modifier.verticalScroll(rememberScrollState())) {
                    if (fields.isEmpty()) Text(sp.body, fontSize = 14.sp)
                    fields.forEach { f ->
                        OutlinedTextField(
                            value = values.value[f].orEmpty(), onValueChange = { v -> values.value = values.value + (f to v) }, label = { Text(f) },
                            minLines = if (f.length > 12 || f in setOf("code", "text", "diff or description", "error message")) 3 else 1, modifier = Modifier.fillMaxWidth().padding(top = 6.dp),
                        )
                    }
                }
            },
            confirmButton = { TextButton(onClick = { vm.draft = PromptStore.fill(sp.body, values.value); picked = null; use() }) { Text("Use") } },
            dismissButton = { TextButton(onClick = { picked = null }) { Text("Cancel") } },
        )
    }
    if (adding) {
        var t by remember { mutableStateOf("") }
        var b by remember { mutableStateOf("") }
        AlertDialog(
            onDismissRequest = { adding = false },
            title = { Text("New prompt") },
            text = {
                Column {
                    OutlinedTextField(value = t, onValueChange = { t = it }, singleLine = true, label = { Text("Title") })
                    OutlinedTextField(value = b, onValueChange = { b = it }, minLines = 4, maxLines = 8, label = { Text("Prompt. Use {name} for fields") })
                }
            },
            confirmButton = { TextButton(enabled = t.isNotBlank() && b.isNotBlank(), onClick = { store.add(t, b); adding = false; tick++ }) { Text("Save") } },
            dismissButton = { TextButton(onClick = { adding = false }) { Text("Cancel") } },
        )
    }
    Column(Modifier.fillMaxSize().padding(horizontal = 14.dp)) {
        Row(verticalAlignment = Alignment.CenterVertically, modifier = Modifier.padding(vertical = 6.dp)) {
            Text("Tap a prompt, fill in the {fields}, and it goes to the message box.", fontSize = 13.sp, color = MaterialTheme.colorScheme.onSurfaceVariant, modifier = Modifier.weight(1f))
            OutlinedButton(onClick = { adding = true }) { Icon(Ic.PLUS, Accents.color, 16.dp); Spacer(Modifier.width(6.dp)); Text("New") }
        }
        LazyColumn(Modifier.fillMaxSize()) {
            items(list, key = { (if (it.builtIn) "b:" else "c:") + it.title }) { sp ->
                Surface(shape = RoundedCornerShape(10.dp), color = MaterialTheme.colorScheme.surface, border = BorderStroke(1.dp, MaterialTheme.colorScheme.outline), modifier = Modifier.fillMaxWidth().padding(vertical = 4.dp).clip(RoundedCornerShape(10.dp)).clickable { picked = sp }) {
                    Row(Modifier.padding(14.dp), verticalAlignment = Alignment.CenterVertically) {
                        Column(Modifier.weight(1f)) {
                            Text(sp.title, fontWeight = FontWeight.SemiBold)
                            Text(sp.body.replace('\n', ' '), fontSize = 12.sp, maxLines = 2, overflow = TextOverflow.Ellipsis, color = MaterialTheme.colorScheme.onSurfaceVariant)
                        }
                        if (!sp.builtIn) TextButton(onClick = { store.remove(sp.title); tick++ }) { Text("Delete", color = Err) }
                    }
                }
            }
        }
    }
}

// ---------------------------------------------------------------------------------------------- compare two models

@Composable
fun CompareScreen(vm: MainViewModel) {
    var q by remember { mutableStateOf("") }
    var ma by remember { mutableStateOf(vm.ui.model) }
    var mb by remember { mutableStateOf("") }
    var list by remember { mutableStateOf(Models.builtIn(vm.ui.provider)) }
    LaunchedEffect(vm.ui.provider) {
        withContext(Dispatchers.IO) { Models.fetch(vm.settings.endpoint, vm.settings.apiKey) }?.let { list = it }
        if (mb.isEmpty()) mb = list.firstOrNull { it != ma } ?: ""
    }
    @Composable
    fun Pick(label: String, value: String, set: (String) -> Unit) {
        var open by remember { mutableStateOf(false) }
        Column(Modifier.fillMaxWidth().padding(vertical = 3.dp)) {
            Text(label, fontSize = 12.sp, color = MaterialTheme.colorScheme.onSurfaceVariant)
            Row(verticalAlignment = Alignment.CenterVertically) {
                OutlinedTextField(value = value, onValueChange = set, singleLine = true, modifier = Modifier.weight(1f))
                Box2Menu(open, { open = it }, list) { set(it) }
            }
        }
    }
    Column(Modifier.fillMaxSize().verticalScroll(rememberScrollState()).padding(horizontal = 14.dp)) {
        val mine = remember(vm.version) { vm.settings.profiles() }
        if (mine.size >= 2) {
            var qa by remember { mutableStateOf("") }
            Text("Ask all my models (${mine.size})", fontWeight = FontWeight.SemiBold, fontSize = 18.sp, modifier = Modifier.padding(top = 8.dp))
            Text("They all answer at the same time. Tap a card's Use button to continue with that model.", fontSize = 13.sp, color = MaterialTheme.colorScheme.onSurfaceVariant)
            OutlinedTextField(value = qa, onValueChange = { qa = it }, label = { Text("Your question") }, minLines = 2, modifier = Modifier.fillMaxWidth().padding(top = 6.dp))
            Button(enabled = qa.isNotBlank() && !vm.multiRunning, onClick = { vm.askAll(qa) }, modifier = Modifier.padding(top = 8.dp)) { Text(if (vm.multiRunning) "Running..." else "Ask all") }
            vm.multi.forEach { m ->
                Box2 {
                    Row(verticalAlignment = Alignment.CenterVertically) {
                        Text(m.name, fontWeight = FontWeight.SemiBold, modifier = Modifier.weight(1f), maxLines = 1, overflow = TextOverflow.Ellipsis)
                        if (m.done && m.error.isEmpty()) TextButton(onClick = { vm.continueWith(m) }) { Text("Use") }
                    }
                    if (m.error.isNotEmpty()) Text(m.error, color = MaterialTheme.colorScheme.error, fontSize = 13.sp)
                    else SelectionContainer { Text(m.text.ifEmpty { "..." }, fontSize = 15.sp, lineHeight = 22.sp, modifier = Modifier.padding(top = 6.dp)) }
                }
            }
            Text("Two models from one provider", fontWeight = FontWeight.SemiBold, fontSize = 18.sp, modifier = Modifier.padding(top = 22.dp))
        }
        Text("Ask two models the same question (${vm.ui.provider}, same API key). They run one after the other.", fontSize = 13.sp, color = MaterialTheme.colorScheme.onSurfaceVariant, modifier = Modifier.padding(vertical = 6.dp))
        Pick("Model A", ma) { ma = it }
        Pick("Model B", mb) { mb = it }
        OutlinedTextField(value = q, onValueChange = { q = it }, label = { Text("Your question") }, minLines = 3, modifier = Modifier.fillMaxWidth().padding(top = 6.dp))
        Button(enabled = q.isNotBlank() && ma.isNotBlank() && mb.isNotBlank() && !vm.cmpRunning, onClick = { vm.compare(q, ma, mb) }, modifier = Modifier.padding(top = 8.dp)) { Text(if (vm.cmpRunning) "Running..." else "Compare") }
        listOf(ma to vm.cmpA, mb to vm.cmpB).forEach { (m, out) ->
            if (out.isNotEmpty() || vm.cmpRunning) Box2 {
                Text(m, fontWeight = FontWeight.SemiBold, maxLines = 1, overflow = TextOverflow.Ellipsis)
                SelectionContainer { Text(out.ifEmpty { "..." }, fontFamily = SerifFont, fontSize = 15.sp, lineHeight = 22.sp, modifier = Modifier.padding(top = 6.dp)) }
            }
        }
        Spacer(Modifier.height(30.dp))
    }
}

@Composable
private fun Box2Menu(open: Boolean, setOpen: (Boolean) -> Unit, items: List<String>, pick: (String) -> Unit) {
    androidx.compose.foundation.layout.Box {
        TextButton(onClick = { setOpen(true) }) { Icon(Ic.CHEV_DOWN, Acc, 20.dp) }
        DropdownMenu(expanded = open, onDismissRequest = { setOpen(false) }) {
            items.take(80).forEach { m -> DropdownMenuItem(text = { Text(m, maxLines = 1, overflow = TextOverflow.Ellipsis) }, onClick = { pick(m); setOpen(false) }) }
        }
    }
}

// ---------------------------------------------------------------------------------------------- local model helper (Ollama in Termux)

@Composable
fun LocalScreen(vm: MainViewModel) {
    var tick by remember { mutableStateOf(0) }
    var models by remember { mutableStateOf<List<String>?>(null) }
    var checking by remember { mutableStateOf(false) }
    var pick by remember { mutableStateOf("qwen2.5-coder:1.5b") }
    LaunchedEffect(tick, vm.termRunning) {
        checking = true
        models = withContext(Dispatchers.IO) { Models.fetch("http://127.0.0.1:11434/v1/chat/completions", "") }
        checking = false
    }
    Column(Modifier.fillMaxSize().padding(horizontal = 14.dp)) {
        Column(Modifier.weight(1f, fill = false).verticalScroll(rememberScrollState())) {
            Text("Run a model on this phone with Ollama in Termux. Nothing is sent to the internet when you chat with it (the download itself uses the internet).", fontSize = 13.sp, color = MaterialTheme.colorScheme.onSurfaceVariant, modifier = Modifier.padding(vertical = 6.dp))
            Box2 {
                Text(if (checking) "Checking the server..." else if (models != null) "Ollama is running - ${models!!.size} model(s): ${models!!.take(4).joinToString()}" else "Ollama is not running", fontWeight = FontWeight.SemiBold, color = if (models != null) Color(0xFF3F9B6A) else Err)
                Row(Modifier.padding(top = 8.dp), horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                    OutlinedButton(onClick = { tick++ }) { Text("Check again") }
                }
            }
            Box2 {
                Text("1. Install", fontWeight = FontWeight.SemiBold)
                Text("If the package is not found, run: pkg install tur-repo", fontSize = 12.sp, color = MaterialTheme.colorScheme.onSurfaceVariant)
                OutlinedButton(enabled = !vm.termRunning, onClick = { vm.runShell("pkg install -y ollama") }, modifier = Modifier.padding(top = 6.dp)) { Text("Install Ollama") }
            }
            Box2 {
                Text("2. Start the server", fontWeight = FontWeight.SemiBold)
                OutlinedButton(enabled = !vm.termRunning, onClick = { vm.runShell("nohup ollama serve > \"\$HOME/ollama.log\" 2>&1 &\nsleep 3; echo started") }, modifier = Modifier.padding(top = 6.dp)) { Text("Start Ollama") }
            }
            Box2 {
                Text("3. Download a model", fontWeight = FontWeight.SemiBold)
                Text("Small models run on most phones. Larger ones need 8 GB+ RAM and are slow.", fontSize = 12.sp, color = MaterialTheme.colorScheme.onSurfaceVariant)
                Row(Modifier.horizontalScroll(rememberScrollState()).padding(vertical = 8.dp), horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                    listOf("llama3.2:1b" to "1B - tiny", "qwen2.5-coder:1.5b" to "1.5B - code", "llama3.2:3b" to "3B", "qwen2.5-coder:7b" to "7B - code, needs RAM", "deepseek-coder:6.7b" to "6.7B - code").forEach { (m, l) -> Pill("$m  ($l)", on = pick == m) { pick = m } }
                }
                OutlinedButton(enabled = !vm.termRunning, onClick = { vm.runShell("ollama pull $pick") }) { Text("Download $pick") }
            }
            Box2 {
                Text("4. Use it in Codeo", fontWeight = FontWeight.SemiBold)
                val have = models.orEmpty()
                if (have.isEmpty()) Text("Start the server and download a model first.", fontSize = 12.sp, color = MaterialTheme.colorScheme.onSurfaceVariant)
                Row(Modifier.horizontalScroll(rememberScrollState()).padding(top = 6.dp), horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                    have.forEach { m -> Pill(m) { vm.setModel("ollama", m); vm.notice = "Now using $m on this phone." } }
                }
            }
        }
        TermLog(vm, Modifier.height(170.dp).fillMaxWidth())
        Spacer(Modifier.height(8.dp))
    }
}

// ---------------------------------------------------------------------------------------------- memory (inside Settings)

@Composable
fun MemorySection(vm: MainViewModel, openNotes: () -> Unit) {
    var mem by remember { mutableStateOf(vm.settings.memory) }
    SectionTitle("Memory")
    Text("Things Codeo should always know about you. It is stored encrypted and added to every message you send (Chat and Code).", fontSize = 13.sp, color = MaterialTheme.colorScheme.onSurfaceVariant)
    OutlinedTextField(
        value = mem, onValueChange = { mem = it; vm.settings.memory = it },
        placeholder = { Text("For example: I am learning Python. Explain simply. I use a phone with Termux.") },
        minLines = 3, maxLines = 6, modifier = Modifier.fillMaxWidth().padding(top = 8.dp),
    )
    Row(verticalAlignment = Alignment.CenterVertically, modifier = Modifier.padding(top = 8.dp)) {
        androidx.compose.material3.Switch(checked = vm.ui.useMemory, onCheckedChange = { vm.setSecurity { useMemory = it } })
        Spacer(Modifier.width(10.dp))
        Text("Use memory and CODEO.md in messages")
    }
    OutlinedButton(onClick = openNotes, modifier = Modifier.padding(top = 6.dp)) { Text("Edit this project's CODEO.md") }
}
