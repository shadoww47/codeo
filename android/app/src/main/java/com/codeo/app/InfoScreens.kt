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
private fun Card(modifier: Modifier = Modifier, content: @Composable () -> Unit) {
    Surface(shape = RoundedCornerShape(10.dp), color = MaterialTheme.colorScheme.surface, border = BorderStroke(1.dp, MaterialTheme.colorScheme.outline), modifier = modifier.fillMaxWidth().padding(vertical = 5.dp)) {
        Column(Modifier.padding(16.dp)) { content() }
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
        val rows = remember(vm.turns) { vm.settings.usageRows() }
        if (rows.isNotEmpty()) {
            Card {
                Text("Last days", fontWeight = FontWeight.SemiBold)
                rows.groupBy { it[0] as String }.entries.take(7).forEach { (day, rs) ->
                    val tot = rs.sumOf { (it[2] as Int) + (it[3] as Int) }
                    Row(Modifier.fillMaxWidth().padding(top = 6.dp)) {
                        Text(day, modifier = Modifier.weight(1f), fontSize = 14.sp)
                        Text("~$tot tokens", fontSize = 14.sp)
                    }
                }
            }
            Card {
                Text("By model", fontWeight = FontWeight.SemiBold)
                rows.groupBy { it[1] as String }.entries.sortedByDescending { e -> e.value.sumOf { (it[2] as Int) + (it[3] as Int) } }.take(6).forEach { (m, rs) ->
                    Row(Modifier.fillMaxWidth().padding(top = 6.dp)) {
                        Text(m.substringAfterLast('/'), modifier = Modifier.weight(1f), fontSize = 14.sp, maxLines = 1, overflow = TextOverflow.Ellipsis)
                        Text("~" + rs.sumOf { (it[2] as Int) + (it[3] as Int) } + " tokens", fontSize = 14.sp)
                    }
                }
            }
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
            Text("2.5 - latest", fontWeight = FontWeight.SemiBold)
            Text("Paper look everywhere, Battery saver, optional Rust code engine with native shell and git, Review mode with diff preview, Run tests button, per-chat model, PDF export, chat folders and search, smarter stop-on-failure and setup checks for the agent.", fontSize = 14.sp)
        }
        Card {
            Text("2.0 - first Codeo release", fontWeight = FontWeight.SemiBold)
            Text("New name and icon, Claude-style design with animations, four modes (Chat, Code, Terminal, Build), project folders, model switcher, skills, search, share and export, accent colour and text size, read aloud, notifications, app lock, encrypted key and chats, privacy mode, secret scanner, wipe all data and a Privacy page. Lua deobfuscation and APK reverse engineering were removed.", fontSize = 14.sp)
        }
        Card {
            Text("2.0 - also in this release", fontWeight = FontWeight.SemiBold)
            Text("Tidier layout: Chat and Code at the top, with Agent, Files, Terminal, Build and Web as tabs inside Code; Settings is a list that opens one page per topic; project and permission chips sit above the message box. New look: rounded-flower app icon and in-app mark, squarer cards with round buttons, all-sans text. New side menu like the Claude app (Chats, Projects, Code, Files, Artifacts), a Projects screen with search, pin, archive, rename, duplicate and delete, project goals saved as CODEO.md, chats grouped per project, Claude-style settings rows with colour-mode tiles and a font style, incognito chat, long-press chat menu (rename, pin, delete), voice mode, starter chips, a limit-reached card, haptics, default tab, and your name. Also: project templates, file browser and editor, web preview, prompt library, compare two models, local model helper (Ollama), memory and CODEO.md, tutor skills.", fontSize = 14.sp)
        }
        SectionTitle("Licences")
        Text("Inter font by Rasmus Andersson and Lora font by Cyreal, both SIL Open Font License 1.1. DejaVu Sans Mono, free Bitstream Vera/DejaVu licence. Jetpack Compose and AndroidX, Apache 2.0.", fontSize = 13.sp, color = MaterialTheme.colorScheme.onSurfaceVariant)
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
            Text("The engine runs in Termux and talks to Codeo through a hidden folder in Download/codeo_out. It holds the conversation files and, for a moment while a job starts, a script with your key that deletes itself as it starts. Apps with All files access can read that folder. Privacy mode and Wipe all data clear it.", fontSize = 14.sp, modifier = Modifier.padding(top = 6.dp))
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
