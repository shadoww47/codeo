package com.kryptx.analyzer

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
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.LinearProgressIndicator
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Surface
import androidx.compose.material3.Switch
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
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
    Surface(color = MaterialTheme.colorScheme.surface, shape = RoundedCornerShape(9.dp), border = BorderStroke(1.dp, MaterialTheme.colorScheme.outline), modifier = Modifier.fillMaxWidth().padding(vertical = 6.dp)) {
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
                Text(text, fontFamily = MonoFont, fontSize = 12.5.sp, lineHeight = 18.sp, color = MaterialTheme.colorScheme.onSurface, modifier = Modifier.horizontalScroll(rememberScrollState()).padding(12.dp))
            }
        }
    }
}

@Composable
fun SheetDialog(onDismiss: () -> Unit, content: @Composable androidx.compose.foundation.layout.ColumnScope.() -> Unit) {
    Dialog(onDismissRequest = onDismiss) {
        Surface(shape = RoundedCornerShape(24.dp), color = MaterialTheme.colorScheme.background, border = BorderStroke(1.dp, MaterialTheme.colorScheme.outline), modifier = Modifier.fillMaxWidth().heightIn(max = 560.dp)) {
            Column(Modifier.padding(18.dp)) { content() }
        }
    }
}

@Composable
private fun Card(modifier: Modifier = Modifier, content: @Composable () -> Unit) {
    Surface(shape = RoundedCornerShape(10.dp), color = MaterialTheme.colorScheme.surface, border = BorderStroke(1.dp, MaterialTheme.colorScheme.outline), modifier = modifier.fillMaxWidth().padding(vertical = 5.dp)) {
        Column(Modifier.padding(16.dp)) { content() }
    }
}

@Composable
fun Pill(label: String, modifier: Modifier = Modifier, on: Boolean = false, icon: Ic = Ic.NONE, onClick: () -> Unit) {
    val view = androidx.compose.ui.platform.LocalView.current
    val bg by androidx.compose.animation.animateColorAsState(if (on) Accent else MaterialTheme.colorScheme.surfaceVariant, androidx.compose.animation.core.tween(200), label = "pill")
    val fg = if (on) Color.White else MaterialTheme.colorScheme.onSurface
    Row(
        modifier.clip(RoundedCornerShape(50)).background(bg).clickable { Feel.tap(view); onClick() }.padding(horizontal = 13.dp, vertical = 8.dp),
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
        Row(Modifier.horizontalScroll(rememberScrollState()).padding(vertical = 10.dp), horizontalArrangement = Arrangement.spacedBy(6.dp)) {
            Providers.names.forEach { n -> Pill(n, on = n == provider) { provider = n } }
        }
        Text(
            if (loading) "Loading the provider's model list..." else if (fetched != null) "${list.size} models from ${provider}" else "Built-in list (could not reach ${provider}, or no key yet)",
            fontSize = 12.sp, color = MaterialTheme.colorScheme.onSurfaceVariant,
        )
        LazyColumn(Modifier.weight(1f, fill = false).padding(top = 6.dp)) {
            items(list, key = { it }) { m ->
                val current = provider == s.provider && m == s.model
                Row(verticalAlignment = Alignment.CenterVertically, modifier = Modifier.fillMaxWidth().clip(RoundedCornerShape(12.dp)).background(if (current) MaterialTheme.colorScheme.surfaceVariant else Color.Transparent)) {
                    Text(
                        m, maxLines = 1, overflow = TextOverflow.Ellipsis, fontWeight = if (current) FontWeight.SemiBold else FontWeight.Normal,
                        modifier = Modifier.weight(1f).clickable {
                            vm.setModel(provider, m)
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

// ---------------------------------------------------------------------------------------------- info screens

@Composable
fun UsageScreen(vm: MainViewModel) {
    val ctxTokens = vm.chatTokens()
    val window = 128_000
    Column(Modifier.fillMaxSize().verticalScroll(rememberScrollState()).padding(18.dp)) {
        Text("Usage and context", fontFamily = SerifFont, fontWeight = FontWeight.SemiBold, fontSize = 26.sp)
        Text("${vm.ui.provider} - ${vm.ui.model}", color = MaterialTheme.colorScheme.onSurfaceVariant, fontSize = 13.sp)
        Card(Modifier.padding(top = 12.dp)) {
            Text("This chat", fontWeight = FontWeight.SemiBold)
            Text("About $ctxTokens tokens of the context are used", fontSize = 14.sp, modifier = Modifier.padding(top = 6.dp))
            LinearProgressIndicator(progress = { (ctxTokens.toFloat() / window).coerceIn(0f, 1f) }, color = Accent, modifier = Modifier.fillMaxWidth().padding(vertical = 8.dp))
            Text("Bar scale: ${window / 1000}k tokens, a common window. Your model's real limit may differ.", fontSize = 12.sp, color = MaterialTheme.colorScheme.onSurfaceVariant)
        }
        Card {
            Text("Since you opened this chat", fontWeight = FontWeight.SemiBold)
            Text("Messages sent: ${vm.turns}", modifier = Modifier.padding(top = 6.dp))
            Text("Tokens sent to the model: ~${vm.usageIn}")
            Text("Tokens received: ~${vm.usageOut}")
            Text("Total: ~${vm.usageIn + vm.usageOut}", fontWeight = FontWeight.SemiBold)
        }
        Text("These are estimates (about 4 characters per token), counted on your phone. Prices differ per provider, so no cost is shown; check your provider's dashboard for exact usage.", fontSize = 12.sp, color = MaterialTheme.colorScheme.onSurfaceVariant, modifier = Modifier.padding(top = 8.dp))
    }
}

@Composable
private fun StatusRow(ok: Boolean, label: String, hint: String) {
    Row(Modifier.padding(vertical = 5.dp), verticalAlignment = Alignment.Top) {
        Box(Modifier.width(30.dp).padding(top = 2.dp)) { Icon(if (ok) Ic.CHECK else Ic.WARN, if (ok) Good else Bad, 20.dp) }
        Column {
            Text(label, fontWeight = FontWeight.SemiBold)
            if (!ok) Text(hint, fontSize = 13.sp, color = MaterialTheme.colorScheme.onSurfaceVariant)
        }
    }
}

@Composable
fun EngineScreen(vm: MainViewModel) {
    val ctx = LocalContext.current
    val scope = rememberCoroutineScope()
    var tick by remember { mutableStateOf(0) }
    var testing by remember { mutableStateOf(false) }
    var result by remember { mutableStateOf("") }
    val installed = remember(tick) { vm.engine.termuxInstalled() }
    val files = remember(tick) { vm.engine.hasAllFiles() }
    val runPerm = remember(tick) { ContextCompat.checkSelfPermission(ctx, "com.termux.permission.RUN_COMMAND") == PackageManager.PERMISSION_GRANTED }
    val ready = remember(tick) { vm.engine.termuxReady() }
    val grant = androidx.activity.compose.rememberLauncherForActivityResult(androidx.activity.result.contract.ActivityResultContracts.RequestPermission()) { tick++ }
    Column(Modifier.fillMaxSize().verticalScroll(rememberScrollState()).padding(18.dp)) {
        Text("Engine status", fontFamily = SerifFont, fontWeight = FontWeight.SemiBold, fontSize = 26.sp)
        Text("Codeo runs the AI agent and your shell inside Termux. It sets itself up the first time you use Code, Terminal or Build; this page shows what is missing if that fails.", fontSize = 14.sp, color = MaterialTheme.colorScheme.onSurfaceVariant, modifier = Modifier.padding(vertical = 8.dp))
        Card {
            StatusRow(installed, "Termux is installed", "Install Termux from F-Droid or its GitHub releases (not the old Play Store version).")
            StatusRow(files, "All files access", "Tap \"Allow all files\" below, then switch it on for Codeo.")
            StatusRow(runPerm, "Permission to run commands in Termux", "Android Settings > Apps > Codeo > Permissions > Additional permissions > Run commands in Termux environment. In Termux also set allow-external-apps=true in ~/.termux/termux.properties.")
            StatusRow(ready, "Engine set up in Termux", "Send a message in Code mode or run a command in Terminal; setup starts automatically. Or tap \"Set up now\".")
        }
        Row(Modifier.padding(top = 8.dp), horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            OutlinedButton(onClick = { ctx.packageManager.getLaunchIntentForPackage(Engine.TERMUX)?.let { ctx.startActivity(it) } }) { Text("Open Termux") }
            OutlinedButton(enabled = !runPerm, onClick = { grant.launch("com.termux.permission.RUN_COMMAND") }) { Text("Allow Termux commands") }
            OutlinedButton(onClick = {
                val i = if (Build.VERSION.SDK_INT >= 30) Intent(AndroidSettings.ACTION_MANAGE_APP_ALL_FILES_ACCESS_PERMISSION, Uri.parse("package:${ctx.packageName}"))
                else Intent(AndroidSettings.ACTION_APPLICATION_DETAILS_SETTINGS, Uri.parse("package:${ctx.packageName}"))
                ctx.startActivity(i)
            }) { Text("Allow all files") }
        }
        Row(Modifier.padding(top = 8.dp), horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            OutlinedButton(enabled = !testing, onClick = {
                testing = true
                result = "Working..."
                scope.launch {
                    val err = withContext(Dispatchers.IO) { vm.engine.autoSetup { s -> result = s } }
                    result = err ?: "Engine is ready."
                    testing = false
                    tick++
                }
            }) { Text("Set up now") }
            OutlinedButton(enabled = !testing, onClick = {
                testing = true
                result = "Testing..."
                scope.launch {
                    val r = withContext(Dispatchers.IO) { vm.engine.ping() }
                    result = r.fold({ it.trim() }, { "Failed: ${it.message}" })
                    testing = false
                    tick++
                }
            }) { Text("Test") }
            OutlinedButton(onClick = { tick++ }) { Text("Refresh") }
        }
        if (result.isNotEmpty()) Text(result, fontFamily = MonoFont, fontSize = 12.sp, modifier = Modifier.padding(top = 10.dp))
        OutlinedButton(modifier = Modifier.padding(top = 8.dp), onClick = {
            (ctx.getSystemService(Context.CLIPBOARD_SERVICE) as ClipboardManager).setPrimaryClip(ClipData.newPlainText("Codeo setup", Engine.SETUP_COMMAND))
            vm.notice = "Setup command copied. You can paste it into Termux yourself."
        }) { Text("Copy setup command (manual)") }
    }
}

@Composable
fun TipsScreen() {
    Column(Modifier.fillMaxSize().verticalScroll(rememberScrollState()).padding(18.dp)) {
        Text("Tips and shortcuts", fontFamily = SerifFont, fontWeight = FontWeight.SemiBold, fontSize = 26.sp)
        listOf(
            "Chat" to "Everyday assistant: questions, writing, learning, code snippets in any language. No tools, nothing runs on your phone. Code blocks have colours and a Copy button.",
            "Code" to "A coding agent for any language. Pick a project folder (the chip above the message box), then say what you want. It reads files, writes code, runs, builds and tests, and installs compilers with pkg. It asks before each action unless you change the permission chip.",
            "Terminal" to "A real shell on the phone, inside Termux. Type commands, tap the quick chips, use the up arrow for history. cd is remembered. Risky commands (like rm -rf /) ask first.",
            "Build" to "One-tap Install, Build, Test and Run for the selected folder. It detects Rust, Node, Gradle, Maven, Go, CMake/Make, Python, Lua, C, C++, Java and plain web folders.",
            "Models" to "Tap the model chip in the message box to switch provider or model. A filled star marks favourites. You can type any model name.",
            "Skills" to "Settings > Skills: switch playbooks on or off, or write your own. The agent loads a skill when it matches your task.",
            "Search and export" to "Side menu > Search chats finds any past message. Share this chat or Save chat as Markdown (saved in Download/Codeo/exports).",
            "Look and sound" to "Settings: accent colour, text size, read answers aloud, and a notification when a task finishes while Codeo is in the background.",
            "Security" to "Settings > Security and privacy: lock the app, hide it in recents, privacy mode, secret scanner, wipe all data. The side menu has a Privacy and security page.",
            "Project templates" to "When you create a project (the project chip), pick a template first: web page, Python, Rust, Node, Discord bot, C, Lua or Java. It adds starter files you can build and run.",
            "Files and editor" to "Side menu > Files and editor: browse the project, edit files with colours, save, create and delete. CODEO.md holds notes the agent reads every time.",
            "Web preview" to "Side menu > Web preview shows your project's index.html, or a server on localhost (start one from Build).",
            "Prompt library" to "Ready-made prompts for learning, debugging and building, with {fields} to fill in. Save your own.",
            "Compare models" to "Ask two models the same question and read both answers.",
            "Local model" to "Side menu > Local model: install Ollama in Termux, download a small model and chat with it offline.",
            "Side menu" to "Tap the menu button at the top left. Long-press a chat to rename, pin or delete it. Projects shows your project folders; long-press one to rename, duplicate, pin, archive or delete. Artifacts lists files made in your projects.",
            "Incognito" to "Tap the ghost at the top right of an empty chat. Nothing is saved or searchable.",
            "Voice mode" to "Tap the sound-bars button when the message box is empty, speak, and the answer is read aloud.",
            "Memory" to "Settings > Memory: facts Codeo always knows about you. Stored encrypted.",
            "Files" to "Tap + to attach files, or share a file to Codeo from another app.",
            "Permissions" to "Tap the shield chip above the message box (Code mode): Ask before every action, Auto-run inside the folder, or YOLO (no questions).",
            "Stop" to "The square button stops the agent or the running command.",
        ).forEach { (t, d) ->
            Card {
                Text(t, fontFamily = SerifFont, fontWeight = FontWeight.SemiBold, fontSize = 18.sp)
                Text(d, fontSize = 14.sp, modifier = Modifier.padding(top = 4.dp))
            }
        }
    }
}

@Composable
fun AboutScreen(ctx: Context) {
    Column(Modifier.fillMaxSize().verticalScroll(rememberScrollState()).padding(18.dp)) {
        Bloom(44.sp)
        Text("Codeo", fontFamily = SerifFont, fontWeight = FontWeight.Medium, fontSize = 32.sp)
        Text("Version ${BuildConfigVersion.name(ctx)}", color = MaterialTheme.colorScheme.onSurfaceVariant)
        Text("An AI coding assistant for your phone: chat, a coding agent, a terminal and build tools. You bring your own model and API key.", modifier = Modifier.padding(vertical = 10.dp))
        SectionTitle("What's new")
        Card {
            Text("2.0 - first Codeo release", fontWeight = FontWeight.SemiBold)
            Text("New name and icon, Claude-style design with animations, four modes (Chat, Code, Terminal, Build), project folders, model switcher, skills, search, share and export, accent colour and text size, read aloud, notifications, app lock, encrypted key and chats, privacy mode, secret scanner, wipe all data and a Privacy page. Lua deobfuscation and APK reverse engineering were removed.", fontSize = 14.sp)
        }
        Card {
            Text("2.0 - also in this release", fontWeight = FontWeight.SemiBold)
            Text("Tidier layout: Chat and Code at the top, with Agent, Files, Terminal, Build and Web as tabs inside Code; Settings is a list that opens one page per topic; project and permission chips sit above the message box. New look: ribbon-C app icon with a rounded-flower mark in the app, squarer cards with round buttons, all-sans text. New side menu like the Claude app (Chats, Projects, Code, Files, Artifacts), a Projects screen with search, pin, archive, rename, duplicate and delete, project goals saved as CODEO.md, chats grouped per project, Claude-style settings rows with colour-mode tiles and a font style, incognito chat, long-press chat menu (rename, pin, delete), voice mode, starter chips, a limit-reached card, haptics, default tab, and your name. Also: project templates, file browser and editor, web preview, prompt library, compare two models, local model helper (Ollama), memory and CODEO.md, tutor skills.", fontSize = 14.sp)
        }
        SectionTitle("Licences")
        Text("Inter font by Rasmus Andersson, SIL Open Font License 1.1. DejaVu Sans Mono, free Bitstream Vera/DejaVu licence. Jetpack Compose and AndroidX, Apache 2.0.", fontSize = 13.sp, color = MaterialTheme.colorScheme.onSurfaceVariant)
        Text("Codeo is independent and is not made by or affiliated with Anthropic.", fontSize = 13.sp, color = MaterialTheme.colorScheme.onSurfaceVariant, modifier = Modifier.padding(top = 8.dp))
    }
}

// ---------------------------------------------------------------------------------------------- skills (inside Settings)

@Composable
fun SkillsSection(ctx: Context) {
    val store = remember { SkillStore(ctx) }
    var tick by remember { mutableStateOf(0) }
    var adding by remember { mutableStateOf(false) }
    val skills = remember(tick) { store.all() }
    Text("Playbooks the agent loads when they match your task. Switch off the ones you don't want.", fontSize = 14.sp, color = MaterialTheme.colorScheme.onSurfaceVariant, modifier = Modifier.padding(bottom = 6.dp))
    skills.forEach { sk ->
        Row(
            Modifier.fillMaxWidth().padding(top = 10.dp).clip(RoundedCornerShape(22.dp)).background(MaterialTheme.colorScheme.surface).padding(horizontal = 14.dp, vertical = 12.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Box(Modifier.size(52.dp).clip(androidx.compose.foundation.shape.CircleShape).background(MaterialTheme.colorScheme.surfaceVariant), contentAlignment = Alignment.Center) {
                Icon(Ic.PUZZLE, MaterialTheme.colorScheme.onBackground, 24.dp)
            }
            Column(Modifier.weight(1f).padding(horizontal = 14.dp)) {
                Text(sk.name, fontSize = 18.sp, fontWeight = FontWeight.Medium, maxLines = 1, overflow = TextOverflow.Ellipsis)
                if (sk.description.isNotBlank()) Text(sk.description, fontSize = 14.sp, color = MaterialTheme.colorScheme.onSurfaceVariant, maxLines = 2, overflow = TextOverflow.Ellipsis)
            }
            if (!sk.builtIn) Box(Modifier.size(40.dp).clip(androidx.compose.foundation.shape.CircleShape).clickable { store.remove(sk.name); tick++ }, contentAlignment = Alignment.Center) {
                Icon(Ic.CLOSE, Bad, 20.dp)
            }
            Switch(checked = store.enabled(sk.name), onCheckedChange = { store.setEnabled(sk.name, it); tick++ })
        }
    }
    Row(
        Modifier.fillMaxWidth().padding(top = 12.dp).clip(RoundedCornerShape(22.dp)).background(MaterialTheme.colorScheme.surface).clickable { adding = true }.padding(horizontal = 14.dp, vertical = 14.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Box(Modifier.size(52.dp).clip(androidx.compose.foundation.shape.CircleShape).background(Accent), contentAlignment = Alignment.Center) { Icon(Ic.PLUS, Color.White, 24.dp) }
        Text("New skill", fontSize = 18.sp, fontWeight = FontWeight.Medium, modifier = Modifier.padding(start = 14.dp))
    }
    if (adding) {
        var n by remember { mutableStateOf("") }
        var d by remember { mutableStateOf("") }
        var b by remember { mutableStateOf("") }
        AlertDialog(
            onDismissRequest = { adding = false },
            title = { Text("New skill") },
            text = {
                Column {
                    OutlinedTextField(value = n, onValueChange = { n = it }, label = { Text("Name") }, singleLine = true)
                    OutlinedTextField(value = d, onValueChange = { d = it }, label = { Text("When to use it") }, singleLine = true)
                    OutlinedTextField(value = b, onValueChange = { b = it }, label = { Text("Instructions") }, minLines = 4, maxLines = 8)
                }
            },
            confirmButton = { TextButton(enabled = n.isNotBlank() && b.isNotBlank(), onClick = { store.add(n, d, b); adding = false; tick++ }) { Text("Save") } },
            dismissButton = { TextButton(onClick = { adding = false }) { Text("Cancel") } },
        )
    }
}

// ---------------------------------------------------------------------------------------------- privacy and security

@Composable
fun PrivacyScreen(vm: MainViewModel) {
    val ctx = LocalContext.current
    val fp = remember { Tamper.fingerprint(ctx) }
    val installer = remember { Tamper.installer(ctx) }
    val warns = remember { Tamper.warnings(ctx, vm.settings) }
    Column(Modifier.fillMaxSize().verticalScroll(rememberScrollState()).padding(18.dp)) {
        Text("Privacy and security", fontFamily = SerifFont, fontWeight = FontWeight.SemiBold, fontSize = 26.sp)
        Text("What Codeo keeps, what leaves your phone, and how it is protected. Controls are in Settings > Security and privacy.", fontSize = 14.sp, color = MaterialTheme.colorScheme.onSurfaceVariant, modifier = Modifier.padding(vertical = 8.dp))
        if (warns.isNotEmpty()) Card {
            Text("Warnings", fontWeight = FontWeight.SemiBold, color = Bad)
            warns.forEach { Text("- $it", fontSize = 14.sp, modifier = Modifier.padding(top = 4.dp)) }
        }
        Card {
            Text("Stored on this phone", fontFamily = SerifFont, fontWeight = FontWeight.SemiBold, fontSize = 18.sp)
            Text("- Your API key and saved chats are encrypted with a key kept in the Android Keystore.\n- The app lock PIN is stored only as a salted hash.\n- Settings, skills and recent project paths are in the app's private storage, which other apps cannot read (unless the phone is rooted).\n- Chats are not stored when Privacy mode is on.", fontSize = 14.sp, modifier = Modifier.padding(top = 6.dp))
        }
        Card {
            Text("Sent to your model provider (${vm.ui.provider})", fontFamily = SerifFont, fontWeight = FontWeight.SemiBold, fontSize = 18.sp)
            Text("- Your messages and the conversation so far.\n- Files you attach, and in Code mode the project files and command output the agent reads.\n- Your API key, as the login for the request.\nCodeo has no server of its own: there is no account, analytics or ads. Your provider's own privacy policy applies to what it receives. A model running on this phone sends nothing out.", fontSize = 14.sp, modifier = Modifier.padding(top = 6.dp))
        }
        Card {
            Text("Shared with Termux", fontFamily = SerifFont, fontWeight = FontWeight.SemiBold, fontSize = 18.sp)
            Text("The engine runs in Termux and talks to Codeo through a hidden folder in Download/kryptx_out. It holds the conversation files and, for a moment while a job starts, a script with your key that deletes itself as it starts. Apps with All files access can read that folder. Privacy mode and Wipe all data clear it.", fontSize = 14.sp, modifier = Modifier.padding(top = 6.dp))
        }
        Card {
            Text("The app itself", fontFamily = SerifFont, fontWeight = FontWeight.SemiBold, fontSize = 18.sp)
            Text("- Release builds are shrunk and renamed (R8), which makes the code harder to read or copy. This slows people down; it cannot make an APK uncopyable.\n- Only HTTPS is allowed, except a model server on this phone.\n- Backups are off.", fontSize = 14.sp, modifier = Modifier.padding(top = 6.dp))
            Text("Installed by: $installer", fontSize = 13.sp, color = MaterialTheme.colorScheme.onSurfaceVariant, modifier = Modifier.padding(top = 8.dp))
            Text("Signing certificate (SHA-256):", fontSize = 13.sp, color = MaterialTheme.colorScheme.onSurfaceVariant, modifier = Modifier.padding(top = 4.dp))
            Text(fp.ifEmpty { "not available" }, fontFamily = MonoFont, fontSize = 11.sp)
            Text("Compare this with the value of the official release. If it differs, the app was re-signed by someone else.", fontSize = 12.sp, color = MaterialTheme.colorScheme.onSurfaceVariant, modifier = Modifier.padding(top = 4.dp))
        }
        Card {
            Text("Permissions", fontFamily = SerifFont, fontWeight = FontWeight.SemiBold, fontSize = 18.sp)
            Text("- Internet: talk to your model provider.\n- All files access: share files with Termux and your projects.\n- Run commands in Termux: start the engine and your shell.\n- Microphone: voice dictation, only while you hold it on.\n- Notifications: tell you when a task finishes (optional).", fontSize = 14.sp, modifier = Modifier.padding(top = 6.dp))
        }
    }
}

/** Opens HTML written in a chat answer in a full-screen page. Scripts run, but the page has no access to the app. */
@Composable
fun HtmlPreview(html: String, close: () -> Unit) {
    androidx.compose.ui.window.Dialog(onDismissRequest = close, properties = androidx.compose.ui.window.DialogProperties(usePlatformDefaultWidth = false)) {
        Surface(color = MaterialTheme.colorScheme.background, modifier = Modifier.fillMaxSize()) {
            Column(Modifier.fillMaxSize()) {
                Row(Modifier.fillMaxWidth().padding(horizontal = 8.dp, vertical = 6.dp), verticalAlignment = Alignment.CenterVertically) {
                    RoundBtn("", Color.Transparent, MaterialTheme.colorScheme.onBackground, size = 44, icon = Ic.CLOSE) { close() }
                    Text("Preview", fontWeight = FontWeight.Medium, fontSize = 18.sp, modifier = Modifier.padding(start = 8.dp))
                }
                androidx.compose.ui.viewinterop.AndroidView(
                    modifier = Modifier.fillMaxSize(),
                    factory = { c ->
                        android.webkit.WebView(c).apply {
                            settings.javaScriptEnabled = true
                            settings.allowFileAccess = false
                            settings.allowContentAccess = false
                            loadDataWithBaseURL(null, html, "text/html", "utf-8", null)
                        }
                    },
                )
            }
        }
    }
}
