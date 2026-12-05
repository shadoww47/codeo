package com.kryptx.analyzer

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
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.imePadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.safeDrawingPadding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.selection.SelectionContainer
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.DropdownMenu
import androidx.compose.material3.DropdownMenuItem
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.RadioButton
import androidx.compose.material3.Surface
import androidx.compose.material3.Switch
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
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
import androidx.compose.ui.text.font.FontStyle
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.PasswordVisualTransformation
import androidx.compose.ui.text.withStyle
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.compose.ui.viewinterop.AndroidView
import androidx.compose.foundation.isSystemInDarkTheme
import androidx.core.content.ContextCompat
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext

private val Orange = androidx.compose.ui.graphics.Color(0xFFE8946A)
private val Red = androidx.compose.ui.graphics.Color(0xFFEB5757)
private val Green = androidx.compose.ui.graphics.Color(0xFF6FCF97)

class MainActivity : ComponentActivity() {
    private val vm: MainViewModel by viewModels()

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        enableEdgeToEdge()
        handleShare(intent)
        setContent {
            val dark = isSystemInDarkTheme()
            MaterialTheme(colorScheme = if (dark) darkColorScheme(primary = Orange) else lightColorScheme(primary = androidx.compose.ui.graphics.Color(0xFFC4562A))) {
                Surface(modifier = Modifier.fillMaxSize().safeDrawingPadding().imePadding(), color = MaterialTheme.colorScheme.background) {
                    KryptxApp(vm)
                }
            }
        }
    }

    override fun onNewIntent(intent: Intent) {
        super.onNewIntent(intent)
        handleShare(intent)
    }

    /** "Share to Kryptx" / "Open with Kryptx": the file goes with the next message. */
    private fun handleShare(i: Intent?) {
        val uri: Uri? = when (i?.action) {
            Intent.ACTION_SEND -> if (Build.VERSION.SDK_INT >= 33) i.getParcelableExtra(Intent.EXTRA_STREAM, Uri::class.java) else @Suppress("DEPRECATION") i.getParcelableExtra<Uri>(Intent.EXTRA_STREAM)
            Intent.ACTION_VIEW -> i.data
            else -> null
        }
        if (uri != null) vm.addFile(uri)
    }
}

private enum class Tab(val label: String) { CHAT("Chat"), PREVIEW("Preview"), SETTINGS("Settings") }

@Composable
fun KryptxApp(vm: MainViewModel) {
    var tab by remember { mutableStateOf(Tab.CHAT) }
    var welcome by remember { mutableStateOf(!vm.ui.welcomed || vm.ui.needsKey) }
    if (welcome) {
        WelcomeScreen(vm) { welcome = false }
        return
    }
    Column(Modifier.fillMaxSize()) {
        Row(Modifier.fillMaxWidth().padding(horizontal = 12.dp, vertical = 4.dp), verticalAlignment = Alignment.CenterVertically) {
            Text("{ ||| }", color = Orange, fontFamily = FontFamily.Monospace, fontWeight = FontWeight.Bold)
            Spacer(Modifier.padding(4.dp))
            Text("Kryptx", fontWeight = FontWeight.Bold)
            Spacer(Modifier.weight(1f))
            Tab.entries.forEach { t ->
                TextButton(onClick = { tab = t }) {
                    Text(t.label, color = if (tab == t) MaterialTheme.colorScheme.primary else MaterialTheme.colorScheme.onSurfaceVariant, fontWeight = if (tab == t) FontWeight.Bold else FontWeight.Normal)
                }
            }
        }
        Box(Modifier.weight(1f).fillMaxWidth()) {
            when (tab) {
                Tab.CHAT -> ChatScreen(vm) { tab = Tab.SETTINGS }
                Tab.PREVIEW -> PreviewScreen(vm)
                Tab.SETTINGS -> SettingsScreen(vm) { tab = Tab.CHAT }
            }
        }
    }
}

// ---------------------------------------------------------------------------------------------- welcome

@Composable
fun WelcomeScreen(vm: MainViewModel, done: () -> Unit) {
    var provider by remember { mutableStateOf<String?>(null) }
    var key by remember { mutableStateOf("") }
    val needsKey = provider != null && provider !in Providers.local
    val options = listOf(
        "nvidia" to "NVIDIA NIM · API key, free tier available",
        "groq" to "Groq · API key, very fast",
        "openrouter" to "OpenRouter · API key, many models",
        "openai" to "OpenAI · API key",
        "ollama" to "Ollama · local model, no key",
        "lmstudio" to "LM Studio · local model, no key",
    )
    Column(Modifier.fillMaxSize().verticalScroll(rememberScrollState()).padding(20.dp)) {
        Text("Welcome to Kryptx", color = Orange, fontWeight = FontWeight.Bold, fontSize = 24.sp)
        Spacer(Modifier.height(12.dp))
        Text("   *            *       ▄▄▄▄▄▄▄▄▄▄▄▄\n ░░░░░░░░   *         █ {  ▌▌▌  } █\n░░░░░░░░░░░░           ▀▀▀▀▀▀▀▀▀▀▀▀\n      *    ░░░░░░         ▀▀   ▀▀", fontFamily = FontFamily.Monospace, fontSize = 12.sp, color = MaterialTheme.colorScheme.onSurfaceVariant)
        Spacer(Modifier.height(12.dp))
        Text("Kryptx is an AI agent that works with files on your phone and runs its tools in Termux. It uses your own API key, or a model on this device.")
        Spacer(Modifier.height(16.dp))
        Text("Select how to connect", fontWeight = FontWeight.Bold)
        options.forEach { (id, label) ->
            Row(verticalAlignment = Alignment.CenterVertically) {
                RadioButton(selected = provider == id, onClick = { provider = id })
                Text(label)
            }
        }
        if (needsKey) {
            OutlinedTextField(value = key, onValueChange = { key = it }, label = { Text("${provider} API key") }, visualTransformation = PasswordVisualTransformation(), singleLine = true, modifier = Modifier.fillMaxWidth())
        }
        Spacer(Modifier.height(12.dp))
        Button(
            enabled = !(needsKey && key.isBlank()),
            onClick = {
                provider?.let { vm.settings.chooseProvider(it) }
                if (needsKey) vm.settings.apiKey = key.trim()
                vm.settings.welcomed = true
                vm.refresh()
                done()
            },
        ) { Text(if (provider == null) "Skip for now" else "Continue") }
    }
}

// ---------------------------------------------------------------------------------------------- chat

fun markdownLite(text: String, code: androidx.compose.ui.graphics.Color): AnnotatedString = buildAnnotatedString {
    val re = Regex("(`[^`]+`|\\*\\*[^*]+\\*\\*)")
    var last = 0
    for (m in re.findAll(text)) {
        append(text.substring(last, m.range.first))
        val tok = m.value
        if (tok.startsWith("`")) withStyle(SpanStyle(fontFamily = FontFamily.Monospace, color = code)) { append(tok.substring(1, tok.length - 1)) }
        else withStyle(SpanStyle(fontWeight = FontWeight.Bold)) { append(tok.substring(2, tok.length - 2)) }
        last = m.range.last + 1
    }
    append(text.substring(last))
}

private fun toolTitle(tool: String) = when (tool) {
    "sh" -> "run this command"
    "write_file" -> "write this file"
    "run_python" -> "run this Python script"
    "install" -> "install this package"
    "download" -> "download this"
    "unzip" -> "unpack this archive"
    "export" -> "copy this to the output folder"
    "setup" -> "change your Kryptx setup"
    else -> "do this"
}

@Composable
fun ChatScreen(vm: MainViewModel, openSettings: () -> Unit) {
    val ctx = LocalContext.current
    var text by remember { mutableStateOf("") }
    val listState = rememberLazyListState()
    val dim = MaterialTheme.colorScheme.onSurfaceVariant
    val dictation = remember { Dictation(ctx) }
    var listening by remember { mutableStateOf(false) }
    DisposableEffect(Unit) { onDispose { dictation.stop() } }

    val pick = rememberLauncherForActivityResult(ActivityResultContracts.OpenMultipleDocuments()) { uris -> uris.forEach { vm.addFile(it) } }
    fun startDictation() {
        listening = true
        val base = text
        dictation.start(
            onPartialText = { p -> text = (base + " " + p).trim() },
            onFinalText = { f ->
                text = (base + " " + f).trim()
                listening = false
            },
            onFail = { m ->
                vm.notice = m
                listening = false
            },
        )
    }
    val mic = rememberLauncherForActivityResult(ActivityResultContracts.RequestPermission()) { granted ->
        if (granted) startDictation() else vm.notice = "Allow the microphone to dictate."
    }

    LaunchedEffect(vm.items.size, vm.items.lastOrNull()?.text?.length, vm.ask, vm.running) {
        if (vm.items.isNotEmpty()) listState.scrollToItem(vm.items.size - 1 + (if (vm.ask != null || vm.running) 1 else 0))
    }

    Column(Modifier.fillMaxSize()) {
        LazyColumn(state = listState, modifier = Modifier.weight(1f).fillMaxWidth().padding(horizontal = 12.dp)) {
            if (vm.items.isEmpty()) {
                item {
                    Column(Modifier.fillMaxWidth().padding(top = 60.dp), horizontalAlignment = Alignment.CenterHorizontally) {
                        Text("{ ||| }", color = Orange, fontFamily = FontFamily.Monospace, fontWeight = FontWeight.Bold, fontSize = 34.sp)
                        Text("Tell Kryptx what to do. Attach an APK, a Lua script or any file with ＋.", color = dim)
                        Text("It asks before it runs a command, writes a file or installs something.", color = dim, fontSize = 13.sp)
                    }
                }
            }
            items(vm.items, key = { it.id }) { it -> ItemView(it, dim) }
            if (vm.ask != null) item { AskCard(vm) }
            if (vm.running && vm.ask == null) item { Text("✻ Working…", color = Orange, modifier = Modifier.padding(vertical = 8.dp)) }
        }
        vm.notice?.let {
            Row(Modifier.fillMaxWidth().padding(horizontal = 12.dp), verticalAlignment = Alignment.CenterVertically) {
                Text(it, color = Red, fontSize = 13.sp, modifier = Modifier.weight(1f))
                TextButton(onClick = { vm.notice = null }) { Text("OK") }
            }
        }
        if (vm.files.isNotEmpty()) {
            Row(Modifier.fillMaxWidth().padding(horizontal = 12.dp)) {
                vm.files.forEach { f -> TextButton(onClick = { vm.files.remove(f) }) { Text("${f.name} ✕", fontSize = 12.sp) } }
            }
        }
        Column(Modifier.fillMaxWidth().padding(horizontal = 12.dp, vertical = 4.dp)) {
            OutlinedTextField(value = text, onValueChange = { text = it }, placeholder = { Text("What should Kryptx do?") }, modifier = Modifier.fillMaxWidth(), maxLines = 5)
            Row(verticalAlignment = Alignment.CenterVertically) {
                TextButton(onClick = { pick.launch(arrayOf("*/*")) }) { Text("＋ File") }
                TextButton(onClick = { vm.newChat() }) { Text("New chat") }
                TextButton(
                    onClick = {
                        if (listening) {
                            dictation.stop()
                            listening = false
                        } else if (ContextCompat.checkSelfPermission(ctx, Manifest.permission.RECORD_AUDIO) == PackageManager.PERMISSION_GRANTED) startDictation()
                        else mic.launch(Manifest.permission.RECORD_AUDIO)
                    },
                ) { Text(if (listening) "■ Listening" else "🎤 Dictate", color = if (listening) Red else MaterialTheme.colorScheme.primary) }
                Spacer(Modifier.weight(1f))
                if (vm.running) {
                    OutlinedButton(onClick = { vm.cancel() }) { Text("Stop", color = Red) }
                } else {
                    Button(enabled = text.isNotBlank(), onClick = {
                        vm.send(text)
                        text = ""
                    }) { Text("Send") }
                }
            }
            Row(verticalAlignment = Alignment.CenterVertically) {
                TextButton(onClick = { vm.setPerm(vm.ui.perm.next()) }) { Text("⏵⏵ ${vm.ui.perm.label}", fontSize = 12.sp) }
                Text(vm.ui.model, fontSize = 12.sp, color = dim, maxLines = 1)
                Spacer(Modifier.weight(1f))
                TextButton(onClick = openSettings) { Text("Settings", fontSize = 12.sp) }
            }
        }
    }
}

@Composable
fun ItemView(it: Item, dim: androidx.compose.ui.graphics.Color) {
    val mono = FontFamily.Monospace
    SelectionContainer {
        when (it.kind) {
            Kind.USER -> Surface(color = MaterialTheme.colorScheme.surfaceVariant, shape = RoundedCornerShape(10.dp), modifier = Modifier.fillMaxWidth().padding(top = 14.dp, bottom = 4.dp)) {
                Text("❯ ${it.text}", modifier = Modifier.padding(10.dp))
            }
            Kind.STEP -> Text("● ${it.text}", color = Orange, fontWeight = FontWeight.SemiBold, modifier = Modifier.padding(top = 6.dp))
            Kind.RESULT -> Text("⎿ ${it.text}", color = dim, fontFamily = mono, fontSize = 12.sp, modifier = Modifier.padding(start = 14.dp))
            Kind.THOUGHT -> Text(it.text, color = dim, fontStyle = FontStyle.Italic, fontSize = 13.sp, modifier = Modifier.padding(start = 14.dp))
            Kind.ERROR -> Text("✗ ${it.text}", color = Red)
            Kind.OK -> Text("✔ ${it.text}", color = Green)
            Kind.CODE -> Surface(color = MaterialTheme.colorScheme.surfaceVariant, shape = RoundedCornerShape(8.dp), modifier = Modifier.fillMaxWidth().padding(vertical = 4.dp)) {
                Text(it.text, fontFamily = mono, fontSize = 12.sp, modifier = Modifier.padding(8.dp))
            }
            Kind.TEXT -> Text(markdownLite(it.text, MaterialTheme.colorScheme.primary), modifier = Modifier.padding(vertical = 2.dp))
        }
    }
}

@Composable
fun AskCard(vm: MainViewModel) {
    val a = vm.ask ?: return
    Surface(shape = RoundedCornerShape(10.dp), color = MaterialTheme.colorScheme.surfaceVariant, border = androidx.compose.foundation.BorderStroke(1.dp, Orange), modifier = Modifier.fillMaxWidth().padding(vertical = 8.dp)) {
        Column(Modifier.padding(12.dp)) {
            Text("Allow Kryptx to ${toolTitle(a.tool)}?", fontWeight = FontWeight.Bold)
            Text(a.what, fontFamily = FontFamily.Monospace, fontSize = 12.sp, modifier = Modifier.padding(vertical = 6.dp))
            Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                Button(onClick = { vm.answer("y") }) { Text("Yes") }
                if (a.tool != "setup") OutlinedButton(onClick = { vm.answer("a") }) { Text("Always (${a.tool})") }
                OutlinedButton(onClick = { vm.answer("n") }, colors = ButtonDefaults.outlinedButtonColors(contentColor = Red)) { Text("No") }
            }
        }
    }
}

// ---------------------------------------------------------------------------------------------- preview (web view)

@Composable
fun PreviewScreen(vm: MainViewModel) {
    val ctx = LocalContext.current
    val bridge = remember { PreviewBridge(ctx, vm.engine, vm.settings) }
    AndroidView(modifier = Modifier.fillMaxSize(), factory = { createPreviewWebView(it, bridge) })
}

// ---------------------------------------------------------------------------------------------- settings

@Composable
fun SettingsScreen(vm: MainViewModel, back: () -> Unit) {
    val ctx = LocalContext.current
    val scope = rememberCoroutineScope()
    val s = vm.settings
    val ui = vm.ui
    var model by remember(ui.provider) { mutableStateOf(ui.model) }
    var key by remember { mutableStateOf("") }
    var menu by remember { mutableStateOf(false) }
    var pingText by remember { mutableStateOf("") }
    var pinging by remember { mutableStateOf(false) }
    var allFiles by remember { mutableStateOf(vm.engine.hasAllFiles()) }
    var chats by remember { mutableStateOf(vm.chats()) }
    LaunchedEffect(Unit) { allFiles = vm.engine.hasAllFiles() }

    Column(Modifier.fillMaxSize().verticalScroll(rememberScrollState()).padding(16.dp)) {
        Text("Model & provider", color = Orange, fontWeight = FontWeight.Bold)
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
        OutlinedTextField(value = model, onValueChange = { model = it; s.model = it; vm.refresh() }, label = { Text("Model") }, singleLine = true, modifier = Modifier.fillMaxWidth())
        OutlinedTextField(
            value = key, onValueChange = { key = it; if (it.isNotBlank()) { s.apiKey = it.trim(); vm.refresh() } },
            label = { Text(if (ui.apiKeySet) "API key (saved, hidden)" else "API key (not set)") },
            visualTransformation = PasswordVisualTransformation(), singleLine = true, modifier = Modifier.fillMaxWidth(),
        )

        Spacer(Modifier.height(16.dp))
        Text("Permissions", color = Orange, fontWeight = FontWeight.Bold)
        Perm.entries.forEach { p ->
            Row(verticalAlignment = Alignment.CenterVertically) {
                RadioButton(selected = ui.perm == p, onClick = { vm.setPerm(p) })
                Text(p.label)
            }
        }
        Row(verticalAlignment = Alignment.CenterVertically) {
            Switch(checked = ui.thinking, onCheckedChange = { s.thinking = it; vm.refresh() })
            Spacer(Modifier.padding(4.dp))
            Text("Show thinking lines")
        }

        Spacer(Modifier.height(16.dp))
        Text("Termux (runs the AI engine and its tools)", color = Orange, fontWeight = FontWeight.Bold)
        val installed = vm.engine.termuxInstalled()
        Text("${if (installed) "✔" else "✗"} Termux installed   ${if (allFiles) "✔" else "✗"} All files access   ${if (vm.engine.termuxReady()) "✔" else "·"} Kryptx set up in Termux", fontSize = 13.sp)
        Text("1. In Termux, run the setup command once. 2. Give Kryptx the permission \"Run commands in Termux environment\" (Android Settings > Apps > Kryptx > Permissions > Additional permissions). 3. Tap Test.", fontSize = 13.sp, modifier = Modifier.padding(vertical = 6.dp))
        Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            OutlinedButton(onClick = {
                (ctx.getSystemService(Context.CLIPBOARD_SERVICE) as ClipboardManager).setPrimaryClip(ClipData.newPlainText("Kryptx setup", Engine.SETUP_COMMAND))
                vm.notice = "Setup command copied. Paste it into Termux."
            }) { Text("Copy setup command") }
            OutlinedButton(onClick = { ctx.packageManager.getLaunchIntentForPackage(Engine.TERMUX)?.let { ctx.startActivity(it) } }) { Text("Open Termux") }
        }
        Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            OutlinedButton(onClick = {
                val i = if (Build.VERSION.SDK_INT >= 30) Intent(AndroidSettings.ACTION_MANAGE_APP_ALL_FILES_ACCESS_PERMISSION, Uri.parse("package:${ctx.packageName}"))
                else Intent(AndroidSettings.ACTION_APPLICATION_DETAILS_SETTINGS, Uri.parse("package:${ctx.packageName}"))
                ctx.startActivity(i)
            }) { Text("Allow all files") }
            OutlinedButton(enabled = !pinging, onClick = {
                pinging = true
                scope.launch {
                    val r = withContext(Dispatchers.IO) { vm.engine.ping() }
                    pingText = r.fold({ it.trim() }, { "✗ ${it.message}" })
                    pinging = false
                    allFiles = vm.engine.hasAllFiles()
                }
            }) { Text(if (pinging) "Testing…" else "Test") }
        }
        if (pingText.isNotEmpty()) Text(pingText, fontFamily = FontFamily.Monospace, fontSize = 12.sp, modifier = Modifier.padding(top = 6.dp))

        Spacer(Modifier.height(16.dp))
        Text("Saved chats", color = Orange, fontWeight = FontWeight.Bold)
        if (chats.isEmpty()) Text("No saved chats yet.", color = MaterialTheme.colorScheme.onSurfaceVariant)
        chats.take(30).forEach { c ->
            Row(verticalAlignment = Alignment.CenterVertically) {
                TextButton(onClick = {
                    vm.loadChat(c.id)
                    back()
                }, modifier = Modifier.weight(1f)) { Text(c.title.ifEmpty { "(untitled)" }, maxLines = 1) }
                TextButton(onClick = {
                    chats = chats.filter { it.id != c.id }
                    ChatStore(ctx).delete(c.id)
                }) { Text("Delete", color = Red) }
            }
        }

        Spacer(Modifier.height(16.dp))
        Text("About", color = Orange, fontWeight = FontWeight.Bold)
        Text("Kryptx ${BuildConfigVersion.name(ctx)} · ${ui.provider} · Kotlin + Jetpack Compose, engine in Termux", fontSize = 13.sp, color = MaterialTheme.colorScheme.onSurfaceVariant)
        Text("Skills, plugins and MCP servers are managed in the desktop app.", fontSize = 13.sp, color = MaterialTheme.colorScheme.onSurfaceVariant)
        Spacer(Modifier.height(40.dp))
    }
}
