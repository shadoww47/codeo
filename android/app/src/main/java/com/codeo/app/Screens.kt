package com.codeo.app

import android.Manifest
import android.content.ClipData
import android.content.ClipboardManager
import android.content.Context
import android.content.Intent
import android.content.pm.PackageManager
import android.net.Uri
import android.os.Build
import android.os.Environment
import android.provider.DocumentsContract
import android.provider.Settings as AndroidSettings
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.border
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
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.foundation.text.KeyboardActions
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.foundation.text.selection.SelectionContainer
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.LinearProgressIndicator
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.graphics.luminance
import androidx.compose.ui.platform.LocalClipboardManager
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.AnnotatedString
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.compose.ui.window.Dialog
import androidx.core.content.ContextCompat
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import java.io.File

private val Accent: Color get() = Accents.color
private val Bad = Color(0xFFD1453B)
private val Good = Color(0xFF3F9B6A)

private fun isDark(c: Color) = c.luminance() < 0.5f

// ---------------------------------------------------------------------------------------------- shared bits

/** A code block from a chat answer: language label, syntax colours, copy button. */
@Composable
fun CodeBlock(code: String, lang: String) {
    val clip = LocalClipboardManager.current
    val pal = if (isDark(MaterialTheme.colorScheme.background)) Highlight.dark else Highlight.light
    val text = remember(code, lang, pal) { Highlight.apply(code, lang, pal) }
    var copied by remember { mutableStateOf(false) }
    var live by remember { mutableStateOf(false) }
    val isHtml = lang.lowercase() in listOf("html", "htm", "svg") || code.trimStart().startsWith("<!doctype html", ignoreCase = true)
    if (live) HtmlPreview(code) { live = false }
    Surface(color = MaterialTheme.colorScheme.surface, shape = RoundedCornerShape(16.dp), border = BorderStroke(1.dp, MaterialTheme.colorScheme.outlineVariant), modifier = Modifier.fillMaxWidth().padding(vertical = 8.dp)) {
        Column {
            Row(Modifier.fillMaxWidth().background(MaterialTheme.colorScheme.surfaceVariant).padding(start = 14.dp, end = 4.dp), verticalAlignment = Alignment.CenterVertically) {
                Text(lang.ifEmpty { "code" }, fontSize = 12.sp, color = MaterialTheme.colorScheme.onSurfaceVariant, modifier = Modifier.weight(1f))
                if (isHtml) TextButton(onClick = { live = true }) { Text("Preview", fontSize = 12.sp) }
                TextButton(onClick = {
                    clip.setText(AnnotatedString(code))
                    copied = true
                }) { Text(if (copied) "Copied" else "Copy", fontSize = 12.sp) }
            }
            SelectionContainer {
                Text(text, fontFamily = MonoFont, fontSize = 12.5.sp, lineHeight = 19.sp, color = MaterialTheme.colorScheme.onSurface, modifier = Modifier.horizontalScroll(rememberScrollState()).padding(12.dp))
            }
        }
    }
}

@Composable
fun SheetDialog(onDismiss: () -> Unit, content: @Composable androidx.compose.foundation.layout.ColumnScope.() -> Unit) {
    Dialog(onDismissRequest = onDismiss) {
        Surface(shape = RoundedCornerShape(28.dp), color = MaterialTheme.colorScheme.background, border = BorderStroke(1.dp, MaterialTheme.colorScheme.outlineVariant), modifier = Modifier.fillMaxWidth().heightIn(max = 560.dp)) {
            Column(Modifier.padding(18.dp)) { content() }
        }
    }
}

@Composable
private fun Card(modifier: Modifier = Modifier, content: @Composable () -> Unit) {
    Surface(shape = RoundedCornerShape(18.dp), color = MaterialTheme.colorScheme.surface, border = BorderStroke(1.dp, MaterialTheme.colorScheme.outlineVariant), modifier = modifier.fillMaxWidth().padding(vertical = 5.dp)) {
        Column(Modifier.padding(16.dp)) { content() }
    }
}

@Composable
fun Pill(label: String, modifier: Modifier = Modifier, on: Boolean = false, icon: Ic = Ic.NONE, onClick: () -> Unit) {
    val view = androidx.compose.ui.platform.LocalView.current
    val bg by androidx.compose.animation.animateColorAsState(if (on) Accent else MaterialTheme.colorScheme.surfaceVariant, androidx.compose.animation.core.tween(200), label = "pill")
    val fg = if (on) Color.White else MaterialTheme.colorScheme.onSurface
    Row(
        modifier.bounceClick { Feel.tap(view); onClick() }.clip(RoundedCornerShape(50)).background(bg).then(if (on) Modifier else Modifier.border(1.dp, MaterialTheme.colorScheme.outlineVariant, RoundedCornerShape(50))).padding(horizontal = 14.dp, vertical = 8.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        if (icon != Ic.NONE) { Icon(icon, fg, 15.dp); Spacer(Modifier.width(6.dp)) }
        Text(label, fontSize = 13.sp, maxLines = 1, overflow = TextOverflow.Ellipsis, color = fg, modifier = Modifier.widthIn(max = 220.dp))
    }
}

fun treeToPath(uri: Uri): String? = try {
    val id = DocumentsContract.getTreeDocumentId(uri)
    val vol = id.substringBefore(':')
    val rel = id.substringAfter(':', "")
    val base = if (vol == "primary") Environment.getExternalStorageDirectory().path else "/storage/$vol"
    if (rel.isEmpty()) base else "$base/$rel"
} catch (e: Exception) {
    null
}

// ---------------------------------------------------------------------------------------------- model switcher

@Composable
fun ModelDialog(vm: MainViewModel) {
    val s = vm.settings
    var provider by remember { mutableStateOf(s.provider) }
    var custom by remember { mutableStateOf("") }
    var fetched by remember { mutableStateOf<List<String>?>(null) }
    var loading by remember { mutableStateOf(false) }
    var favs by remember { mutableStateOf(s.favModels) }
    LaunchedEffect(provider) {
        fetched = null
        loading = true
        val ep = if (provider == s.provider) s.endpoint else Providers.preset(provider).first
        val key = if (provider == s.provider) s.apiKey else ""
        fetched = withContext(Dispatchers.IO) { Models.fetch(ep, key) }
        loading = false
    }
    val list = (fetched ?: Models.builtIn(provider)).distinct().let { l -> (favs.filter { it in l }.sorted() + l.filter { it !in favs }) }
    SheetDialog(onDismiss = { vm.showModels = false }) {
        Text("Switch model", fontFamily = SerifFont, fontWeight = FontWeight.SemiBold, fontSize = 22.sp)
        Text("Now: ${vm.ui.provider} - ${vm.ui.model}", fontSize = 12.sp, color = MaterialTheme.colorScheme.onSurfaceVariant, maxLines = 1, overflow = TextOverflow.Ellipsis)
        var thisChat by remember { mutableStateOf(vm.chatModelName.isNotEmpty()) }
        Row(Modifier.padding(top = 8.dp), horizontalArrangement = Arrangement.spacedBy(6.dp)) {
            Pill("Only for this chat", on = thisChat) { thisChat = !thisChat }
            if (vm.chatModelName.isNotEmpty()) Pill("Use default model") { vm.setChatModel(""); vm.showModels = false }
        }
        if (thisChat) Text("Pinned to this chat: ${vm.chatModelName.ifEmpty { "pick a model below" }} (same provider as now). Other chats keep ${vm.ui.model}.", fontSize = 12.sp, color = MaterialTheme.colorScheme.onSurfaceVariant, modifier = Modifier.padding(top = 4.dp))
        val mine = remember(vm.version) { s.profiles() }
        if (mine.isNotEmpty()) {
            Text("My models", fontWeight = FontWeight.SemiBold, modifier = Modifier.padding(top = 10.dp, bottom = 4.dp))
            Row(Modifier.horizontalScroll(rememberScrollState()), horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                mine.forEach { pr -> Pill(pr.name, on = pr.model == s.model && pr.endpoint == s.endpoint) { s.useProfile(pr.name); vm.refresh(); vm.showModels = false } }
                if (mine.size > 1) Pill("Ask all ${mine.size}", icon = Ic.CUBES) { vm.showModels = false; vm.shortcut = "com.codeo.app.COMPARE" }
            }
        }
        Row(Modifier.horizontalScroll(rememberScrollState()).padding(vertical = 10.dp), horizontalArrangement = Arrangement.spacedBy(6.dp)) {
            Providers.names.forEach { n -> Pill(n, on = n == provider) { provider = n } }
        }
        Text(
            if (loading) "Loading the provider's model list..." else if (fetched != null) "${list.size} models from ${provider}" else "Built-in list (could not reach ${provider}, or no key yet)",
            fontSize = 12.sp, color = MaterialTheme.colorScheme.onSurfaceVariant,
        )
        LazyColumn(Modifier.weight(1f, fill = false).padding(top = 6.dp)) {
            items(list, key = { it }) { m ->
                val current = provider == s.provider && m == (if (thisChat) vm.chatModelName.ifEmpty { s.model } else s.model)
                Row(verticalAlignment = Alignment.CenterVertically, modifier = Modifier.fillMaxWidth().clip(RoundedCornerShape(12.dp)).background(if (current) MaterialTheme.colorScheme.surfaceVariant else Color.Transparent)) {
                    Text(
                        m, maxLines = 1, overflow = TextOverflow.Ellipsis, fontWeight = if (current) FontWeight.SemiBold else FontWeight.Normal,
                        modifier = Modifier.weight(1f).clickable {
                            if (thisChat && provider == s.provider) vm.setChatModel(m) else vm.setModel(provider, m)
                            vm.showModels = false
                        }.padding(horizontal = 12.dp, vertical = 11.dp),
                    )
                    Box(
                        Modifier.clip(RoundedCornerShape(50)).clickable {
                            favs = if (m in favs) favs - m else favs + m
                            s.favModels = favs
                        }.padding(horizontal = 12.dp, vertical = 8.dp),
                    ) { Icon(if (m in favs) Ic.STAR else Ic.STAR_OUTLINE, Accent, 20.dp) }
                }
            }
        }
        Row(Modifier.padding(top = 10.dp), verticalAlignment = Alignment.CenterVertically) {
            OutlinedTextField(value = custom, onValueChange = { custom = it }, singleLine = true, label = { Text("Other model name") }, modifier = Modifier.weight(1f))
            Spacer(Modifier.width(8.dp))
            Button(enabled = custom.isNotBlank(), onClick = {
                vm.setModel(provider, custom.trim())
                vm.showModels = false
            }) { Text("Use") }
        }
        if (provider != s.provider) Text("Switching provider keeps your API key setting. Add a key for ${provider} in Settings if it needs one.", fontSize = 12.sp, color = MaterialTheme.colorScheme.onSurfaceVariant, modifier = Modifier.padding(top = 6.dp))
    }
}

// ---------------------------------------------------------------------------------------------- project folders

@Composable
fun ProjectDialog(vm: MainViewModel) {
    val ctx = LocalContext.current
    var name by remember { mutableStateOf("") }
    var error by remember { mutableStateOf<String?>(null) }
    var tpl by remember { mutableStateOf<Template?>(null) }
    val pick = rememberLauncherForActivityResult(ActivityResultContracts.OpenDocumentTree()) { uri ->
        if (uri != null) {
            val p = treeToPath(uri)
            if (p == null) error = "Could not read that folder." else {
                vm.selectProject(p)
                vm.showProjects = false
            }
        }
    }
    val inRoot = remember(vm.showProjects) { vm.projectsRoot.listFiles { f -> f.isDirectory }?.map { it.path }?.sorted() ?: emptyList() }
    val recents = vm.settings.recentProjects.filter { File(it).isDirectory }
    SheetDialog(onDismiss = { vm.showProjects = false }) {
        Text("Project folder", fontFamily = SerifFont, fontWeight = FontWeight.SemiBold, fontSize = 22.sp)
        Text(if (vm.project.isEmpty()) "None selected" else vm.project, fontSize = 12.sp, color = MaterialTheme.colorScheme.onSurfaceVariant, fontFamily = MonoFont)
        Column(Modifier.weight(1f, fill = false).verticalScroll(rememberScrollState())) {
            Row(Modifier.padding(top = 12.dp), horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                Button(onClick = { pick.launch(null) }) { Text("Open a folder...") }
            }
            Row(Modifier.padding(top = 10.dp), verticalAlignment = Alignment.CenterVertically) {
                OutlinedTextField(value = name, onValueChange = { name = it }, singleLine = true, label = { Text("New project name") }, modifier = Modifier.weight(1f))
                Spacer(Modifier.width(8.dp))
                OutlinedButton(onClick = {
                    error = vm.newProject(name, tpl)
                    if (error == null) vm.showProjects = false
                }) { Text("Create") }
            }
            Text("Start from a template", fontSize = 13.sp, color = MaterialTheme.colorScheme.onSurfaceVariant, modifier = Modifier.padding(top = 10.dp, bottom = 4.dp))
            Row(Modifier.horizontalScroll(rememberScrollState()), horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                Templates.all.forEach { t -> Pill(t.label, on = tpl?.id == t.id) { tpl = if (tpl?.id == t.id) null else t } }
            }
            tpl?.let { Text(it.about, fontSize = 12.sp, color = MaterialTheme.colorScheme.onSurfaceVariant, modifier = Modifier.padding(top = 4.dp)) }
            error?.let { Text(it, color = Bad, fontSize = 13.sp) }
            val shown = (recents + inRoot).distinct()
            if (shown.isNotEmpty()) Text("Recent and in Codeo/Projects", fontSize = 13.sp, color = MaterialTheme.colorScheme.onSurfaceVariant, modifier = Modifier.padding(top = 14.dp, bottom = 4.dp))
            shown.forEach { p ->
                Text(
                    p.removePrefix(Environment.getExternalStorageDirectory().path + "/"), maxLines = 1, overflow = TextOverflow.Ellipsis,
                    fontWeight = if (p == vm.project) FontWeight.SemiBold else FontWeight.Normal,
                    modifier = Modifier.fillMaxWidth().clip(RoundedCornerShape(12.dp)).background(if (p == vm.project) MaterialTheme.colorScheme.surfaceVariant else Color.Transparent).clickable {
                        vm.selectProject(p)
                        vm.showProjects = false
                    }.padding(horizontal = 12.dp, vertical = 11.dp),
                )
            }
            Text("Projects you create live in ${vm.projectsRoot.path.removePrefix(Environment.getExternalStorageDirectory().path + "/")}.", fontSize = 12.sp, color = MaterialTheme.colorScheme.onSurfaceVariant, modifier = Modifier.padding(top = 12.dp))
        }
        TextButton(onClick = { vm.showProjects = false }, modifier = Modifier.padding(top = 6.dp)) { Text("Close") }
    }
}

// ---------------------------------------------------------------------------------------------- terminal

@Composable
fun TermLog(vm: MainViewModel, modifier: Modifier) {
    val state = rememberLazyListState()
    LaunchedEffect(vm.term.size) { if (vm.term.isNotEmpty()) state.scrollToItem(vm.term.size - 1) }
    SelectionContainer {
        LazyColumn(state = state, modifier = modifier.background(MaterialTheme.colorScheme.surfaceVariant, RoundedCornerShape(9.dp)).padding(10.dp)) {
            if (vm.term.isEmpty()) item { Text("Output appears here.", fontFamily = MonoFont, fontSize = 12.sp, color = MaterialTheme.colorScheme.onSurfaceVariant) }
            items(vm.term, key = { it.id }) { l ->
                when (l.kind) {
                    0 -> Text("$ ${l.text}", fontFamily = MonoFont, fontSize = 12.5.sp, color = Accent, fontWeight = FontWeight.SemiBold, modifier = Modifier.padding(top = 8.dp))
                    2 -> Text(l.text, fontFamily = MonoFont, fontSize = 12.5.sp, color = Bad)
                    else -> Text(l.text, fontFamily = MonoFont, fontSize = 12.5.sp, color = MaterialTheme.colorScheme.onSurface)
                }
            }
            if (vm.termRunning) item { Text("running...", fontFamily = MonoFont, fontSize = 12.sp, color = MaterialTheme.colorScheme.onSurfaceVariant) }
        }
    }
}

@Composable
fun TerminalScreen(vm: MainViewModel) {
    var cmd by remember { mutableStateOf("") }
    var hist by remember { mutableStateOf(-1) }
    var confirm by remember { mutableStateOf<Pair<String, String>?>(null) }
    fun run(c: String) {
        val t = c.trim()
        if (t.isEmpty()) return
        if (t == "clear") {
            vm.clearTerm()
            cmd = ""
            return
        }
        val risk = BuildTools.risk(t)
        if (risk != null) confirm = t to risk else {
            vm.runShell(t)
            cmd = ""
            hist = -1
        }
    }
    confirm?.let { (c, why) ->
        AlertDialog(
            onDismissRequest = { confirm = null },
            title = { Text("Run this command?") },
            text = { Column { Text(c, fontFamily = MonoFont, fontSize = 13.sp); Spacer(Modifier.height(8.dp)); Text(why) } },
            confirmButton = { TextButton(onClick = { vm.runShell(c); cmd = ""; confirm = null }) { Text("Run anyway", color = Bad) } },
            dismissButton = { TextButton(onClick = { confirm = null }) { Text("Cancel") } },
        )
    }
    Column(Modifier.fillMaxSize().padding(horizontal = 14.dp)) {
        Row(verticalAlignment = Alignment.CenterVertically) {
            Text(vm.termCwd.ifEmpty { "(no folder: using Codeo's work folder)" }, fontFamily = MonoFont, fontSize = 12.sp, color = MaterialTheme.colorScheme.onSurfaceVariant, maxLines = 1, overflow = TextOverflow.Ellipsis, modifier = Modifier.weight(1f))
            TextButton(onClick = { vm.showProjects = true }) { Text("Folder") }
            TextButton(onClick = { vm.clearTerm() }) { Text("Clear") }
        }
        TermLog(vm, Modifier.weight(1f).fillMaxWidth())
        Row(Modifier.horizontalScroll(rememberScrollState()).padding(top = 8.dp), horizontalArrangement = Arrangement.spacedBy(6.dp)) {
            listOf("ls -la", "cd ..", "pwd", "git status", "git log --oneline -5", "df -h .").forEach { q -> Pill(q) { cmd = q } }
        }
        Surface(shape = RoundedCornerShape(24.dp), color = MaterialTheme.colorScheme.surface, border = BorderStroke(1.dp, MaterialTheme.colorScheme.outline), modifier = Modifier.fillMaxWidth().padding(vertical = 8.dp)) {
            Row(Modifier.padding(start = 16.dp, end = 6.dp, top = 6.dp, bottom = 6.dp), verticalAlignment = Alignment.CenterVertically) {
                Text("$", color = Accent, fontFamily = MonoFont, fontWeight = FontWeight.Bold)
                Spacer(Modifier.width(8.dp))
                BasicTextField(
                    value = cmd, onValueChange = { cmd = it }, singleLine = true,
                    textStyle = TextStyle(color = MaterialTheme.colorScheme.onSurface, fontSize = 14.sp, fontFamily = MonoFont),
                    cursorBrush = SolidColor(Accent),
                    keyboardOptions = KeyboardOptions(imeAction = ImeAction.Go),
                    keyboardActions = KeyboardActions(onGo = { run(cmd) }),
                    modifier = Modifier.weight(1f),
                    decorationBox = { inner -> Box { if (cmd.isEmpty()) Text("type a command", color = MaterialTheme.colorScheme.onSurfaceVariant, fontFamily = MonoFont, fontSize = 14.sp); inner() } },
                )
                RoundBtn("", Color.Transparent, MaterialTheme.colorScheme.onSurfaceVariant, icon = Ic.UP) {
                    if (vm.history.isNotEmpty()) {
                        hist = if (hist < 0) vm.history.lastIndex else (hist - 1).coerceAtLeast(0)
                        cmd = vm.history[hist]
                    }
                }
                if (vm.termRunning) RoundBtn("", MaterialTheme.colorScheme.onSurface, MaterialTheme.colorScheme.surface, icon = Ic.STOP) { vm.stopShell() }
                else RoundBtn("", if (cmd.isNotBlank()) Accent else MaterialTheme.colorScheme.surfaceVariant, if (cmd.isNotBlank()) Color.White else MaterialTheme.colorScheme.onSurfaceVariant, enabled = cmd.isNotBlank(), icon = Ic.SEND) { run(cmd) }
            }
        }
        Text("Commands run one at a time (no keyboard input to running programs). Folder changes with cd are remembered.", fontSize = 11.sp, color = MaterialTheme.colorScheme.onSurfaceVariant, modifier = Modifier.padding(bottom = 4.dp))
    }
}

// ---------------------------------------------------------------------------------------------- build and test

@Composable
fun BuildScreen(vm: MainViewModel) {
    val actions = remember(vm.project, vm.termRunning) { if (vm.project.isEmpty()) emptyList() else BuildTools.detect(File(vm.project)) }
    Column(Modifier.fillMaxSize().padding(horizontal = 14.dp)) {
        Card {
            Text("Project", color = MaterialTheme.colorScheme.onSurfaceVariant, fontSize = 12.sp)
            Text(if (vm.project.isEmpty()) "No folder selected" else vm.project.substringAfterLast('/'), fontFamily = SerifFont, fontWeight = FontWeight.SemiBold, fontSize = 18.sp)
            if (vm.project.isNotEmpty()) Text(vm.project, fontFamily = MonoFont, fontSize = 11.sp, color = MaterialTheme.colorScheme.onSurfaceVariant, maxLines = 1, overflow = TextOverflow.Ellipsis)
            Row(Modifier.padding(top = 8.dp), horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                OutlinedButton(onClick = { vm.showProjects = true }) { Text(if (vm.project.isEmpty()) "Choose folder" else "Change folder") }
                if (vm.termRunning) OutlinedButton(onClick = { vm.stopShell() }, colors = ButtonDefaults.outlinedButtonColors(contentColor = Bad)) { Text("Stop") }
            }
        }
        if (vm.project.isNotEmpty()) {
            if (actions.size <= 1) Text("No known project type found here. Use Terminal, or ask Code mode to create one.", fontSize = 13.sp, color = MaterialTheme.colorScheme.onSurfaceVariant, modifier = Modifier.padding(vertical = 6.dp))
            actions.chunked(2).forEach { row ->
                Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                    row.forEach { a ->
                        val primary = a.label == "Build" || a.label.startsWith("Run")
                        Button(
                            enabled = !vm.termRunning, modifier = Modifier.weight(1f), contentPadding = androidx.compose.foundation.layout.PaddingValues(horizontal = 8.dp, vertical = 10.dp),
                            colors = if (primary) ButtonDefaults.buttonColors() else ButtonDefaults.filledTonalButtonColors(),
                            onClick = {
                                vm.termCwd = vm.project
                                vm.runShell(a.cmd)
                            },
                        ) { Text(a.label, maxLines = 1, overflow = TextOverflow.Ellipsis, fontSize = 13.sp) }
                    }
                    if (row.size == 1) Spacer(Modifier.weight(1f))
                }
            }
        }
        Spacer(Modifier.height(8.dp))
        TermLog(vm, Modifier.weight(1f).fillMaxWidth())
        Spacer(Modifier.height(10.dp))
    }
}

