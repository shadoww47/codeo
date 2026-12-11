package com.codeo.app

import android.Manifest
import android.content.ClipData
import android.content.ClipboardManager
import android.content.Context
import android.content.Intent
import android.content.pm.PackageManager
import android.net.Uri
import android.os.Build
import android.os.Bundle
import android.provider.Settings as AndroidSettings
import androidx.activity.ComponentActivity
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.compose.setContent
import androidx.activity.enableEdgeToEdge
import androidx.activity.result.contract.ActivityResultContracts
import androidx.activity.viewModels
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.imePadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.safeDrawingPadding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.selection.SelectionContainer
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.DropdownMenu
import androidx.compose.material3.DropdownMenuItem
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.RadioButton
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.material3.darkColorScheme
import androidx.compose.material3.lightColorScheme
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.AnnotatedString
import androidx.compose.ui.text.SpanStyle
import androidx.compose.ui.text.buildAnnotatedString
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.Font
import androidx.compose.ui.text.TextStyle
import androidx.compose.material3.Typography
import androidx.compose.ui.text.font.FontStyle
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.PasswordVisualTransformation
import androidx.compose.ui.text.withStyle
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.role
import androidx.compose.ui.semantics.semantics
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.layout.wrapContentWidth
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.material3.DrawerValue
import androidx.compose.material3.ModalDrawerSheet
import androidx.compose.material3.ModalNavigationDrawer
import androidx.compose.material3.Shapes
import androidx.compose.material3.rememberDrawerState
import androidx.compose.ui.draw.clip
import androidx.compose.animation.animateContentSize
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.foundation.interaction.collectIsPressedAsState
import androidx.compose.animation.togetherWith
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.em
import androidx.compose.ui.unit.sp
import androidx.compose.ui.viewinterop.AndroidView
import androidx.compose.foundation.isSystemInDarkTheme
import androidx.core.content.ContextCompat
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext

private val Red = Color(0xFFD1453B)
private val Green = Color(0xFF3F9B6A)

// ---------------------------------------------------------------------------------------------- settings

@Composable
fun SettingsScreen(vm: MainViewModel, open: (Screen) -> Unit, back: () -> Unit) {
    val ctx = LocalContext.current
    val s = vm.settings
    val ui = vm.ui
    var model by remember(ui.provider) { mutableStateOf(ui.model) }
    var key by remember { mutableStateOf("") }
    var menu by remember { mutableStateOf(false) }
    var chats by remember { mutableStateOf(vm.chats()) }
    var page by SettingsNav::page
    androidx.activity.compose.BackHandler(enabled = page != "") { page = "" }

    @Composable
    fun Card(content: @Composable () -> Unit) {
        Surface(shape = RoundedCornerShape(10.dp), color = MaterialTheme.colorScheme.surface, border = androidx.compose.foundation.BorderStroke(1.dp, MaterialTheme.colorScheme.outline), modifier = Modifier.fillMaxWidth().padding(vertical = 5.dp)) {
            Column(Modifier.padding(16.dp)) { content() }
        }
    }

    Column(Modifier.fillMaxSize().verticalScroll(rememberScrollState()).padding(16.dp)) {
        if (page == "") {
            val upd = vm.update
            if (upd != null) SettingGroup {
                SettingRow(Ic.REFRESH, "Update available", "Codeo ${upd.name} is ready to install") { page = "update" }
            }
            SettingGroup {
                SettingRow(Ic.ARCHIVE, "Google Drive backup", "Encrypted backup of your chats, restore on a new phone") { page = "account" }
            }
            Text("Tools", color = MaterialTheme.colorScheme.onSurfaceVariant, fontSize = 13.sp, modifier = Modifier.padding(start = 6.dp, top = 14.dp, bottom = 4.dp))
            SettingGroup {
                SettingRow(Ic.TERMINAL, "Engine status", "Check and repair the Termux engine") { open(Screen.ENGINE) }
                SettingRow(Ic.CUBES, "Compare models", "Ask two models the same question") { open(Screen.COMPARE) }
                SettingRow(Ic.PHONE, "Local model", "Run a model on this phone") { open(Screen.LOCAL) }
                SettingRow(Ic.GLOBE, "Preview", "Open and test web pages") { open(Screen.PREVIEW) }
            }
            var engineKind by remember { mutableStateOf(vm.settings.engineKind) }
            Text("Code engine", color = MaterialTheme.colorScheme.onSurfaceVariant, fontSize = 13.sp, modifier = Modifier.padding(start = 6.dp, top = 14.dp, bottom = 4.dp))
            Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                Pill("Python", on = engineKind == "python") { engineKind = "python"; vm.settings.engineKind = "python" }
                Pill("Rust", on = engineKind == "rust") { engineKind = "rust"; vm.settings.engineKind = "rust" }
            }
            Text(
                if (engineKind == "rust") "Rust runs the agent loop and fast tools. Helper agents and anything it does not support run as Python scripts automatically."
                else "Python runs everything. Switch to Rust for the faster native loop; you can switch back any time.",
                fontSize = 12.sp, color = MaterialTheme.colorScheme.onSurfaceVariant, modifier = Modifier.padding(start = 6.dp, top = 6.dp),
            )
            Text("AI", color = MaterialTheme.colorScheme.onSurfaceVariant, fontSize = 13.sp, modifier = Modifier.padding(start = 6.dp, top = 14.dp, bottom = 4.dp))
            SettingGroup {
                SettingRow(Ic.SPARK, "Model", ui.provider + " - " + ui.model.substringAfterLast('/')) { page = "model" }
                SettingRow(Ic.CUBES, "My models", "Up to ${ModelKit.MAX}, models file and free list") { page = "models" }
                SettingRow(Ic.EDIT, "Custom instructions", "Rules and response style") { page = "custom" }
                SettingRow(Ic.PERSON, "Memory", "What Codeo should always know") { page = "memory" }
                SettingRow(Ic.GLOBE, "Web search", "Free search and link reading") { page = "web" }
                SettingRow(Ic.PUZZLE, "Connectors", "GitHub token for repo links") { page = "conn" }
                SettingRow(Ic.STAR_OUTLINE, "Skills", "Playbooks the agent can use") { page = "skills" }
            }
            Text("Experience", color = MaterialTheme.colorScheme.onSurfaceVariant, fontSize = 13.sp, modifier = Modifier.padding(start = 6.dp, top = 14.dp, bottom = 4.dp))
            SettingGroup {
                SettingRow(Ic.CONTRAST, "Appearance and app", "Colour mode, accent, font, name") { page = "look" }
                SettingRow(Ic.VOICE, "Voice and alerts", "Read aloud, notifications") { page = "voice" }
                SettingRow(Ic.TERMINAL, "Agent", "Steps, thinking lines") { page = "agent" }
            }
            Text("Data and privacy", color = MaterialTheme.colorScheme.onSurfaceVariant, fontSize = 13.sp, modifier = Modifier.padding(start = 6.dp, top = 14.dp, bottom = 4.dp))
            SettingGroup {
                SettingRow(Ic.SHIELD, "Security and privacy", "Lock, privacy mode, wipe") { page = "sec" }
                SettingRow(Ic.CHAT, "Saved chats", "${chats.size} saved") { page = "chats" }
                SettingRow(Ic.ARCHIVE, "Backup and restore", "Move chats to another phone") { page = "backup" }
            }
            Text("App", color = MaterialTheme.colorScheme.onSurfaceVariant, fontSize = 13.sp, modifier = Modifier.padding(start = 6.dp, top = 14.dp, bottom = 4.dp))
            SettingGroup {
                SettingRow(Ic.REFRESH, "Updates", if (vm.update != null) "Version ${vm.update?.name} available" else "Version ${BuildConfigVersion.name(ctx)}") { page = "update" }
                SettingRow(Ic.INFO, "About", "Licences and links") { page = "about" }
            }
        }
        if (page == "model") {
        SectionTitle("My models (max ${ModelKit.MAX})")
        Card {
            var names by remember { mutableStateOf(s.profileNames()) }
            var pname by remember { mutableStateOf("") }
            if (names.isEmpty()) Text("Save the provider, model and key you use now, then switch between setups in one tap.", fontSize = 13.sp, color = MaterialTheme.colorScheme.onSurfaceVariant)
            names.forEach { n ->
                Row(verticalAlignment = Alignment.CenterVertically) {
                    Text(n, modifier = Modifier.weight(1f), maxLines = 1, overflow = TextOverflow.Ellipsis)
                    TextButton(onClick = { s.useProfile(n); vm.refresh(); model = s.model; vm.notice = "Using $n." }) { Text("Use") }
                    TextButton(onClick = { s.deleteProfile(n); names = s.profileNames() }) { Text("Delete") }
                }
            }
            Row(verticalAlignment = Alignment.CenterVertically, modifier = Modifier.padding(top = 6.dp)) {
                OutlinedTextField(value = pname, onValueChange = { pname = it }, label = { Text("Profile name") }, singleLine = true, modifier = Modifier.weight(1f))
                TextButton(onClick = { if (s.saveProfile(pname)) { names = s.profileNames(); pname = "" } else vm.notice = "You can keep up to ${ModelKit.MAX} models. Delete one first." }, enabled = pname.isNotBlank()) { Text("Save") }
            }
        }
        SectionTitle("Model")
        Card {
            Box {
                OutlinedButton(onClick = { menu = true }) { Text("Provider: ${ui.provider}") }
                DropdownMenu(expanded = menu, onDismissRequest = { menu = false }) {
                    Providers.names.forEach { n ->
                        DropdownMenuItem(text = { Text(n) }, onClick = {
                            s.chooseProvider(n)
                            vm.refresh()
                            menu = false
                        })
                    }
                }
            }
            OutlinedTextField(value = model, onValueChange = { model = it; s.model = it; vm.refresh() }, label = { Text("Model") }, singleLine = true, modifier = Modifier.fillMaxWidth().padding(top = 8.dp))
            OutlinedTextField(
                value = key, onValueChange = {
                    key = it
                    if (it.isNotBlank()) {
                        s.apiKey = it
                        // a pasted key tells which provider it belongs to: switch to it and its default free-tier model
                        KeyKit.detect(KeyKit.clean(it))?.let { g -> if (g != s.provider) { s.chooseProvider(g); model = s.model; vm.notice = "Recognised a $g key. Switched provider to $g." } }
                        vm.refresh()
                    }
                },
                label = { Text(if (ui.apiKeySet) "API key (saved, hidden)" else "API key (not set)") },
                visualTransformation = PasswordVisualTransformation(), singleLine = true, modifier = Modifier.fillMaxWidth().padding(top = 8.dp),
            )
            var testing by remember { mutableStateOf(false) }
            var result by remember { mutableStateOf("") }
            val testScope = androidx.compose.runtime.rememberCoroutineScope()
            Row(verticalAlignment = Alignment.CenterVertically, modifier = Modifier.padding(top = 6.dp)) {
                Pill(if (testing) "Testing..." else "Test connection", icon = Ic.BOLT) {
                    if (testing) return@Pill
                    testing = true
                    result = ""
                    testScope.launch {
                        val err = kotlinx.coroutines.withContext(kotlinx.coroutines.Dispatchers.IO) {
                            DirectChat.stream(s.endpoint, s.apiKey, s.model, "Reply with the single word OK.", listOf("user" to "ping"), emptyList(), { }, { })
                        }
                        result = if (err == null) "Connected. The model answered." else err.take(220) + (if (Regex("401|403").containsMatchIn(err)) KeyKit.mismatch(s.endpoint, s.apiKey) else "")
                        testing = false
                    }
                }
                if (result.isNotEmpty()) Text(result, fontSize = 13.sp, color = if (result.startsWith("Connected")) Color(0xFF3F9B6A) else Red, modifier = Modifier.padding(start = 10.dp).weight(1f))
            }
            TextButton(onClick = { vm.showModels = true }) { Text("Browse and switch models...") }
        }

        }
        if (page == "look") {
        AppSettingsGroup(vm)

        Card {
            Text("Accent colour", fontWeight = FontWeight.SemiBold)
            Row(Modifier.horizontalScroll(rememberScrollState()).padding(top = 8.dp), horizontalArrangement = Arrangement.spacedBy(10.dp)) {
                Accents.presets.forEach { (name, c) ->
                    Box(
                        Modifier.size(38.dp).clip(CircleShape).background(Color(c))
                            .then(if (ui.accent == name) Modifier.border(3.dp, MaterialTheme.colorScheme.onBackground, CircleShape) else Modifier)
                            .clickable { vm.setAccent(name) },
                    )
                }
            }
            Text("Text size", fontWeight = FontWeight.SemiBold, modifier = Modifier.padding(top = 14.dp))
            Row(Modifier.padding(top = 6.dp), horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                listOf(0.9f to "Small", 1f to "Normal", 1.15f to "Large", 1.3f to "Huge").forEach { (f, l) -> Pill(l, on = ui.fontScale == f) { vm.setFontScale(f) } }
            }
        }

        }
        if (page == "sec") {
        SectionTitle("Security and privacy")
        Card {
            val act = ctx as? androidx.fragment.app.FragmentActivity
            var pinDialog by remember { mutableStateOf(false) }
            var wipeDialog by remember { mutableStateOf(false) }
            Text("App lock", fontWeight = FontWeight.SemiBold)
            Row(Modifier.padding(top = 6.dp), horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                Pill("Off", on = ui.lockMode == "off") { vm.setSecurity { lockMode = "off" } }
                Pill("Fingerprint / face / phone PIN", on = ui.lockMode == "biometric") {
                    if (act != null) promptBiometric(act, "Turn on Codeo lock", { vm.setSecurity { lockMode = "biometric" } }, { vm.notice = it })
                }
                Pill("Codeo PIN", on = ui.lockMode == "pin") { pinDialog = true }
            }
            if (ui.lockMode != "off") {
                Text("Lock after leaving the app", fontSize = 13.sp, modifier = Modifier.padding(top = 10.dp))
                Row(Modifier.padding(top = 4.dp), horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                    listOf(0 to "At once", 60 to "1 min", 300 to "5 min").forEach { (sec, l) -> Pill(l, on = ui.lockAfter == sec) { vm.setSecurity { lockAfter = sec } } }
                }
            }
            @Composable
            fun Toggle(on: Boolean, title: String, sub: String, set: (Boolean) -> Unit) {
                Row(verticalAlignment = Alignment.CenterVertically, modifier = Modifier.padding(top = 12.dp)) {
                    Switch(checked = on, onCheckedChange = set)
                    Spacer(Modifier.width(10.dp))
                    Column { Text(title); Text(sub, fontSize = 12.sp, color = MaterialTheme.colorScheme.onSurfaceVariant) }
                }
            }
            Toggle(ui.secure, "Hide in recent apps and block screenshots", "Content is blank in the app switcher and screenshots are blocked.") { on -> vm.setSecurity { secure = on } }
            Toggle(ui.privacy, "Privacy mode", "Chats are not saved, and engine conversation files are removed when you leave.") { on -> vm.setSecurity { privacy = on } }
            Toggle(ui.confirmFiles, "Ask before sending files", "Shows which files will go to your model provider.") { on -> vm.setSecurity { confirmFiles = on } }
            Toggle(ui.scanSecrets, "Secret scanner", "Warns if a message or file contains a key or password.") { on -> vm.setSecurity { scanSecrets = on } }
            OutlinedButton(onClick = { wipeDialog = true }, modifier = Modifier.padding(top = 14.dp), colors = ButtonDefaults.outlinedButtonColors(contentColor = Red)) { Text("Wipe all Codeo data") }
            if (pinDialog) {
                var a by remember { mutableStateOf("") }
                var b by remember { mutableStateOf("") }
                AlertDialog(
                    onDismissRequest = { pinDialog = false },
                    title = { Text("Set a Codeo PIN") },
                    text = {
                        Column {
                            OutlinedTextField(value = a, onValueChange = { a = it.filter { c -> c.isDigit() }.take(8) }, label = { Text("PIN (4 to 8 digits)") }, singleLine = true, visualTransformation = PasswordVisualTransformation())
                            OutlinedTextField(value = b, onValueChange = { b = it.filter { c -> c.isDigit() }.take(8) }, label = { Text("Repeat PIN") }, singleLine = true, visualTransformation = PasswordVisualTransformation())
                        }
                    },
                    confirmButton = { TextButton(enabled = a.length >= 4 && a == b, onClick = { Pin.set(s, a); vm.setSecurity { lockMode = "pin" }; pinDialog = false }) { Text("Save") } },
                    dismissButton = { TextButton(onClick = { pinDialog = false }) { Text("Cancel") } },
                )
            }
            if (wipeDialog) {
                AlertDialog(
                    onDismissRequest = { wipeDialog = false },
                    title = { Text("Wipe all data?") },
                    text = { Text("This deletes your chats, API key, settings, custom skills and the engine's working files, then closes Codeo. Files you exported or projects in your folders are not touched. This cannot be undone.") },
                    confirmButton = { TextButton(onClick = { Wipe.all(ctx, vm.engine) }) { Text("Wipe everything", color = Red) } },
                    dismissButton = { TextButton(onClick = { wipeDialog = false }) { Text("Cancel") } },
                )
            }
        }

        }
        if (page == "voice") {
        SectionTitle("Voice and alerts")
        Card {
            val askNotif = rememberLauncherForActivityResult(ActivityResultContracts.RequestPermission()) { ok -> vm.setNotify(ok) }
            Row(verticalAlignment = Alignment.CenterVertically) {
                Switch(checked = ui.speak, onCheckedChange = { vm.setSpeak(it) })
                Spacer(Modifier.width(10.dp))
                Column { Text("Read answers aloud"); Text("Uses your phone's voice. Tap the square button to stop.", fontSize = 12.sp, color = MaterialTheme.colorScheme.onSurfaceVariant) }
            }
            Row(verticalAlignment = Alignment.CenterVertically, modifier = Modifier.padding(top = 10.dp)) {
                Switch(checked = ui.notify, onCheckedChange = { on ->
                    if (on && Build.VERSION.SDK_INT >= 33 && ContextCompat.checkSelfPermission(ctx, Manifest.permission.POST_NOTIFICATIONS) != PackageManager.PERMISSION_GRANTED) askNotif.launch(Manifest.permission.POST_NOTIFICATIONS)
                    else vm.setNotify(on)
                })
                Spacer(Modifier.width(10.dp))
                Column { Text("Notify me when a task finishes"); Text("Only when Codeo is in the background.", fontSize = 12.sp, color = MaterialTheme.colorScheme.onSurfaceVariant) }
            }
        }

        }
        if (page == "agent") {
        SectionTitle("Agent")
        Card {
            Text("Permissions (Code mode)", fontWeight = FontWeight.SemiBold)
            Perm.entries.forEach { p ->
                Row(verticalAlignment = Alignment.CenterVertically) {
                    RadioButton(selected = ui.perm == p, onClick = { vm.setPerm(p) })
                    Text(p.label)
                }
            }
            Row(verticalAlignment = Alignment.CenterVertically, modifier = Modifier.padding(top = 6.dp)) {
                Switch(checked = ui.thinking, onCheckedChange = { s.thinking = it; vm.refresh() })
                Spacer(Modifier.padding(4.dp))
                Text("Show thinking lines")
            }
        }

        }
        if (page == "skills") {
        SkillsSection(ctx)

        }
        if (page == "custom") {
        SectionTitle("Response style")
        Card {
            var st by remember { mutableStateOf(s.style) }
            var sf by remember { mutableStateOf(s.serifAnswers) }
            Row(Modifier.horizontalScroll(rememberScrollState()), horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                listOf("Normal", "Concise", "Explanatory", "Formal", "Learning").forEach { n -> Pill(n, on = st == n) { st = n; s.style = n } }
            }
            Row(verticalAlignment = Alignment.CenterVertically, modifier = Modifier.padding(top = 10.dp)) {
                Switch(checked = sf, onCheckedChange = { sf = it; s.serifAnswers = it })
                Spacer(Modifier.width(10.dp))
                Text("Serif font (Lora) for answers")
            }
        }
        SectionTitle("Custom instructions")
        Card {
            var ci by remember { mutableStateOf(s.customInstructions) }
            Text("Rules added to every message in Chat and Code, for example tone, language or format.", fontSize = 13.sp, color = MaterialTheme.colorScheme.onSurfaceVariant)
            OutlinedTextField(
                value = ci, onValueChange = { ci = it; s.customInstructions = it },
                placeholder = { Text("For example: Answer briefly. Reply in English. Show code before explaining.") },
                minLines = 4, maxLines = 8, modifier = Modifier.fillMaxWidth().padding(top = 8.dp),
            )
        }
        }
        if (page == "conn") {
        SectionTitle("Connectors")
        Card {
            var gh by remember { mutableStateOf(s.githubToken) }
            Text("GitHub", fontWeight = FontWeight.SemiBold)
            Text("Paste a repository link in chat and Codeo reads its README. In Code mode the agent can clone, commit, push and open pull requests. Use a fine-grained token limited to the repositories you choose, with Contents and Pull requests set to read and write. The token is encrypted on this phone, is never saved in backups, and is only sent to github.com.", fontSize = 13.sp, color = MaterialTheme.colorScheme.onSurfaceVariant, modifier = Modifier.padding(top = 4.dp))
            OutlinedTextField(
                value = gh, onValueChange = { gh = it; s.githubToken = it },
                label = { Text(if (gh.isEmpty()) "Personal access token (optional)" else "Personal access token (saved, hidden)") }, singleLine = true,
                visualTransformation = androidx.compose.ui.text.input.PasswordVisualTransformation(),
                modifier = Modifier.fillMaxWidth().padding(top = 8.dp),
            )
        }
        }
        if (page == "web") {
        SectionTitle("Web search")
        Card {
            var sx by remember { mutableStateOf(s.searxUrl) }
            Text("Chat tries your SearXNG server first (if set), then DuckDuckGo, then Wikipedia. Links you paste are read through r.jina.ai.", fontSize = 13.sp, color = MaterialTheme.colorScheme.onSurfaceVariant)
            OutlinedTextField(
                value = sx, onValueChange = { sx = it; s.searxUrl = it },
                label = { Text("SearXNG address (optional)") },
                placeholder = { Text("https://searx.example.org") },
                singleLine = true, modifier = Modifier.fillMaxWidth().padding(top = 8.dp),
            )
            Text("The server must allow format=json.", fontSize = 12.sp, color = MaterialTheme.colorScheme.onSurfaceVariant, modifier = Modifier.padding(top = 6.dp))
        }
        }
        if (page == "memory") {
        Card { MemorySection(vm) { vm.openNotes() } }

        }
        if (page == "models") {
        val ver = vm.version
        SectionTitle("Models file")
        Card {
            var text by remember(ver) { mutableStateOf(s.modelsJson()) }
            var msg by remember { mutableStateOf("") }
            val clip = androidx.compose.ui.platform.LocalClipboardManager.current
            Text("One JSON file holding up to ${ModelKit.MAX} models, each with its own endpoint, model and key. A blank key uses your main key. The file lives only inside Codeo and keys are stored encrypted.", fontSize = 13.sp, color = MaterialTheme.colorScheme.onSurfaceVariant)
            OutlinedTextField(
                value = text, onValueChange = { text = it; msg = "" }, minLines = 10, maxLines = 18,
                textStyle = androidx.compose.ui.text.TextStyle(fontFamily = androidx.compose.ui.text.font.FontFamily.Monospace, fontSize = 12.sp),
                modifier = Modifier.fillMaxWidth().padding(top = 8.dp),
            )
            if (msg.isNotEmpty()) Text(msg, fontSize = 13.sp, color = if (msg.startsWith("Saved")) MaterialTheme.colorScheme.onSurfaceVariant else MaterialTheme.colorScheme.error, modifier = Modifier.padding(top = 6.dp))
            Row(Modifier.padding(top = 10.dp).horizontalScroll(rememberScrollState()), horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                Button(onClick = { msg = s.setModelsJson(text) ?: "Saved ${s.profiles().size} model${if (s.profiles().size == 1) "" else "s"}." }) { Text("Validate and save") }
                OutlinedButton(onClick = { text = ModelKit.EXAMPLE; msg = "" }) { Text("Example") }
                OutlinedButton(onClick = { clip.setText(androidx.compose.ui.text.AnnotatedString(ModelKit.EXAMPLE)); vm.notice = "Example copied." }) { Text("Copy example") }
            }
        }
        SectionTitle("Free models")
        Card {
            var text2 by remember { mutableStateOf("") }
            var found by remember { mutableStateOf<List<String>?>(null) }
            var busy by remember { mutableStateOf(false) }
            val scope = rememberCoroutineScope()
            Text("Add a ready-made model that has a free tier. Names and limits can change, so check your provider.", fontSize = 13.sp, color = MaterialTheme.colorScheme.onSurfaceVariant)
            ModelKit.FREE.forEach { f ->
                Row(verticalAlignment = Alignment.CenterVertically) {
                    Text(f.name, modifier = Modifier.weight(1f).padding(vertical = 8.dp), fontSize = 14.sp)
                    TextButton(onClick = {
                        val k = if (KeyKit.detect(s.apiKey) == f.provider) s.apiKey else ""
                        vm.notice = if (s.addProfile(f.copy(key = k))) (if (k.isEmpty()) "Added. Add a ${f.provider} key in the models file." else "Added.") else "You can keep up to ${ModelKit.MAX} models. Delete one first."
                        vm.version++
                    }) { Text("Add") }
                }
            }
            Text("Detect from my key", fontWeight = FontWeight.SemiBold, modifier = Modifier.padding(top = 10.dp))
            Text("Asks ${ui.provider} which models your current key can use, and keeps the free ones.", fontSize = 12.sp, color = MaterialTheme.colorScheme.onSurfaceVariant)
            OutlinedButton(enabled = !busy && s.apiKey.isNotEmpty(), onClick = {
                busy = true
                scope.launch {
                    val ids = withContext(Dispatchers.IO) { Models.fetch(s.endpoint, s.apiKey) }
                    found = ids?.let { ModelKit.freeOnly(s.provider, it) } ?: emptyList()
                    if (ids == null) vm.notice = "Could not reach ${s.provider}. Check the key and connection."
                    busy = false
                }
            }, modifier = Modifier.padding(top = 6.dp)) { Text(if (busy) "Checking..." else "Detect free models") }
            found?.forEach { id ->
                Row(verticalAlignment = Alignment.CenterVertically) {
                    Text(id, modifier = Modifier.weight(1f).padding(vertical = 8.dp), fontSize = 13.sp, maxLines = 1, overflow = TextOverflow.Ellipsis)
                    TextButton(onClick = {
                        vm.notice = if (s.addProfile(Prof(id.substringAfterLast('/').take(40), s.provider, s.endpoint, id, s.apiKey))) "Added." else "You can keep up to ${ModelKit.MAX} models. Delete one first."
                        vm.version++
                    }) { Text("Add") }
                }
            }
            if (found?.isEmpty() == true && !busy) Text("No models found.", fontSize = 13.sp, color = MaterialTheme.colorScheme.onSurfaceVariant)
        }
        }
        if (page == "account") AccountPage(vm)
        if (page == "update") {
        SectionTitle("Updates")
        Card {
            val up = vm.update
            Text("Installed: ${BuildConfigVersion.name(ctx)}", fontWeight = FontWeight.Medium)
            Text(
                when {
                    vm.updateState == "checking" -> "Checking for updates..."
                    vm.updateState == "downloading" -> "Downloading ${vm.updateProgress}%"
                    vm.updateState == "installing" -> "Installing. Android may ask you to confirm."
                    vm.updateState == "failed" -> Updater.lastResult.ifEmpty { "Update failed." }
                    up != null -> "Version ${up.name} is available."
                    vm.updateState == "uptodate" -> "You have the latest version."
                    else -> "Not checked yet."
                },
                color = MaterialTheme.colorScheme.onSurfaceVariant, modifier = Modifier.padding(top = 4.dp),
            )
            if (up != null && up.notes.isNotBlank()) Text(up.notes, fontSize = 13.sp, modifier = Modifier.padding(top = 10.dp))
            Row(Modifier.padding(top = 12.dp), horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                if (up != null) Button(onClick = { vm.installUpdate() }, enabled = vm.updateState != "downloading" && vm.updateState != "installing") { Text("Download and install") }
                OutlinedButton(onClick = { vm.checkUpdate() }, enabled = vm.updateState != "checking") { Text("Check now") }
            }
        }
        Card {
            var au by remember { mutableStateOf(s.autoUpdate) }
            Row(verticalAlignment = Alignment.CenterVertically) {
                Switch(checked = au, onCheckedChange = { au = it; s.autoUpdate = it })
                Spacer(Modifier.width(10.dp))
                Text("Update automatically")
            }
            Text(
                "Codeo checks for updates when you open it and installs them by itself. " +
                    (if (Updater.canInstall(ctx)) "" else "First allow Codeo to install apps: tap Download and install once. ") +
                    "Android only skips the confirmation on version 12 or newer, and only when Codeo installed the current version itself. The first update after installing by hand still asks once.",
                fontSize = 12.sp, color = MaterialTheme.colorScheme.onSurfaceVariant, modifier = Modifier.padding(top = 8.dp),
            )
        }
        }
        if (page == "backup") {
        SectionTitle("Backup and restore")
        Card {
            val saver = rememberLauncherForActivityResult(ActivityResultContracts.CreateDocument("application/json")) { uri ->
                if (uri != null) vm.notice = try { ctx.contentResolver.openOutputStream(uri)?.use { it.write(Exporter.backupJson(ctx, s).toByteArray()) }; "Backup saved." } catch (e: Exception) { "Could not save the backup." }
            }
            val loader = rememberLauncherForActivityResult(ActivityResultContracts.OpenDocument()) { uri ->
                if (uri != null) {
                    val n = try { Exporter.restoreJson(ctx, s, ctx.contentResolver.openInputStream(uri)!!.bufferedReader().use { it.readText() }) } catch (e: Exception) { -1 }
                    vm.notice = if (n < 0) "That file is not a Codeo backup." else "Restored $n chat${if (n == 1) "" else "s"}."
                    chats = ChatStore(ctx).list()
                    vm.refresh()
                }
            }
            Text("A backup holds your chats, memory, custom instructions and style. It does not hold your API key. The file is plain text, so keep it somewhere private.", fontSize = 13.sp, color = MaterialTheme.colorScheme.onSurfaceVariant)
            Row(Modifier.padding(top = 12.dp), horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                Button(onClick = { saver.launch("codeo-backup.json") }) { Text("Save backup") }
                OutlinedButton(onClick = { loader.launch(arrayOf("application/json", "text/plain", "*/*")) }) { Text("Restore") }
            }
        }
        }
        if (page == "chats") {
        SectionTitle("Saved chats")
        Card {
            if (chats.isEmpty()) Text("No saved chats yet.", color = MaterialTheme.colorScheme.onSurfaceVariant)
            chats.take(30).forEach { c ->
                Row(verticalAlignment = Alignment.CenterVertically) {
                    TextButton(onClick = {
                        vm.loadChat(c.id)
                        back()
                    }, modifier = Modifier.weight(1f)) { Text(c.title.ifEmpty { "(untitled)" }, maxLines = 1, overflow = TextOverflow.Ellipsis) }
                    TextButton(onClick = {
                        chats = chats.filter { it.id != c.id }
                        ChatStore(ctx).delete(c.id)
                    }) { Text("Delete", color = Red) }
                }
            }
        }

        }
        if (page == "about") {
        SectionTitle("About")
        Text("Codeo ${BuildConfigVersion.name(ctx)} - ${ui.provider}", fontSize = 13.sp, color = MaterialTheme.colorScheme.onSurfaceVariant)
        Text("Engine status, usage, tips and licences are in the side menu under Info.", fontSize = 13.sp, color = MaterialTheme.colorScheme.onSurfaceVariant)
        }
        Spacer(Modifier.height(40.dp))
    }
}
