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
import androidx.compose.ui.text.font.Font
import androidx.compose.ui.text.TextStyle
import androidx.compose.material3.Typography
import androidx.compose.ui.text.font.FontStyle
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.PasswordVisualTransformation
import androidx.compose.ui.text.withStyle
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.material3.DrawerValue
import androidx.compose.material3.ModalDrawerSheet
import androidx.compose.material3.ModalNavigationDrawer
import androidx.compose.material3.Shapes
import androidx.compose.material3.rememberDrawerState
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.compose.ui.viewinterop.AndroidView
import androidx.compose.foundation.isSystemInDarkTheme
import androidx.core.content.ContextCompat
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext

private val Orange = Color(0xFFD97757)
private val Red = Color(0xFFD1453B)
private val Green = Color(0xFF3F9B6A)

private val LightScheme = lightColorScheme(
    primary = Orange, onPrimary = Color.White,
    background = Color(0xFFFAF9F5), onBackground = Color(0xFF141413),
    surface = Color(0xFFFFFFFF), onSurface = Color(0xFF141413),
    surfaceVariant = Color(0xFFF0EEE6), onSurfaceVariant = Color(0xFF73726C),
    outline = Color(0xFFE3E0D5), outlineVariant = Color(0xFFE3E0D5),
    secondaryContainer = Color(0xFFF0EEE6), onSecondaryContainer = Color(0xFF141413),
)
private val DarkScheme = darkColorScheme(
    primary = Orange, onPrimary = Color.White,
    background = Color(0xFF262624), onBackground = Color(0xFFFAF9F5),
    surface = Color(0xFF30302E), onSurface = Color(0xFFFAF9F5),
    surfaceVariant = Color(0xFF3A3936), onSurfaceVariant = Color(0xFFA6A39A),
    outline = Color(0xFF4A4843), outlineVariant = Color(0xFF4A4843),
    secondaryContainer = Color(0xFF3A3936), onSecondaryContainer = Color(0xFFFAF9F5),
)

class MainActivity : ComponentActivity() {
    private val vm: MainViewModel by viewModels()

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        enableEdgeToEdge()
        handleShare(intent)
        setContent {
            val dark = isSystemInDarkTheme()
            MaterialTheme(
                typography = KxTypography,
                shapes = Shapes(small = RoundedCornerShape(12.dp), medium = RoundedCornerShape(16.dp), large = RoundedCornerShape(24.dp)),
                colorScheme = if (dark) DarkScheme else LightScheme,
            ) {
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

/** Round icon-style button drawn from a glyph, so no icon library is needed. */
@Composable
fun RoundBtn(label: String, bg: Color, fg: Color, bordered: Boolean = false, enabled: Boolean = true, size: Int = 36, onClick: () -> Unit) {
    Box(
        Modifier.size(size.dp).clip(CircleShape).background(bg)
            .then(if (bordered) Modifier.border(1.dp, MaterialTheme.colorScheme.outline, CircleShape) else Modifier)
            .clickable(enabled = enabled, onClick = onClick),
        contentAlignment = Alignment.Center,
    ) { Text(label, color = fg, fontSize = 18.sp, fontWeight = FontWeight.Medium) }
}

@Composable
fun SectionTitle(t: String) {
    Text(t, fontFamily = SerifFont, fontWeight = FontWeight.SemiBold, fontSize = 20.sp, modifier = Modifier.padding(top = 20.dp, bottom = 8.dp))
}

@Composable
private fun DrawerRow(label: String, selected: Boolean = false, onClick: () -> Unit) {
    Text(
        label, maxLines = 1, overflow = TextOverflow.Ellipsis,
        color = MaterialTheme.colorScheme.onBackground,
        modifier = Modifier.fillMaxWidth().padding(horizontal = 12.dp, vertical = 2.dp).clip(RoundedCornerShape(12.dp))
            .background(if (selected) MaterialTheme.colorScheme.surfaceVariant else Color.Transparent)
            .clickable(onClick = onClick).padding(horizontal = 14.dp, vertical = 12.dp),
    )
}

@Composable
fun KryptxApp(vm: MainViewModel) {
    var tab by remember { mutableStateOf(Tab.CHAT) }
    var welcome by remember { mutableStateOf(!vm.ui.welcomed || vm.ui.needsKey) }
    if (welcome) {
        WelcomeScreen(vm) { welcome = false }
        return
    }
    val drawer = rememberDrawerState(DrawerValue.Closed)
    val scope = rememberCoroutineScope()
    val recents = remember(drawer.currentValue, vm.items.size) { vm.chats() }
    fun go(t: Tab) {
        tab = t
        scope.launch { drawer.close() }
    }
    ModalNavigationDrawer(
        drawerState = drawer,
        drawerContent = {
            ModalDrawerSheet(drawerContainerColor = MaterialTheme.colorScheme.background, modifier = Modifier.width(300.dp)) {
                Row(Modifier.padding(start = 26.dp, top = 22.dp, bottom = 12.dp), verticalAlignment = Alignment.CenterVertically) {
                    Text("✻", color = Orange, fontSize = 24.sp)
                    Spacer(Modifier.width(10.dp))
                    Text("Kryptx", fontFamily = SerifFont, fontWeight = FontWeight.SemiBold, fontSize = 24.sp)
                }
                DrawerRow("+  New chat") {
                    vm.newChat()
                    go(Tab.CHAT)
                }
                DrawerRow("Chat", tab == Tab.CHAT) { go(Tab.CHAT) }
                DrawerRow("Preview", tab == Tab.PREVIEW) { go(Tab.PREVIEW) }
                DrawerRow("Settings", tab == Tab.SETTINGS) { go(Tab.SETTINGS) }
                Text("Recents", color = MaterialTheme.colorScheme.onSurfaceVariant, fontSize = 13.sp, modifier = Modifier.padding(start = 26.dp, top = 22.dp, bottom = 6.dp))
                Column(Modifier.verticalScroll(rememberScrollState())) {
                    if (recents.isEmpty()) Text("No chats yet", color = MaterialTheme.colorScheme.onSurfaceVariant, fontSize = 14.sp, modifier = Modifier.padding(start = 26.dp))
                    recents.take(30).forEach { c ->
                        DrawerRow(c.title.ifEmpty { "(untitled)" }) {
                            vm.loadChat(c.id)
                            go(Tab.CHAT)
                        }
                    }
                }
            }
        },
    ) {
        Column(Modifier.fillMaxSize()) {
            Row(Modifier.fillMaxWidth().padding(horizontal = 8.dp, vertical = 6.dp), verticalAlignment = Alignment.CenterVertically) {
                RoundBtn("☰", Color.Transparent, MaterialTheme.colorScheme.onBackground, size = 44) { scope.launch { drawer.open() } }
                Text(
                    if (tab == Tab.CHAT) "Kryptx" else tab.label,
                    fontFamily = SerifFont, fontWeight = FontWeight.SemiBold, fontSize = 19.sp,
                    textAlign = TextAlign.Center, modifier = Modifier.weight(1f),
                )
                RoundBtn("+", Color.Transparent, MaterialTheme.colorScheme.onBackground, size = 44) {
                    vm.newChat()
                    tab = Tab.CHAT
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
    Column(Modifier.fillMaxSize().verticalScroll(rememberScrollState()).padding(horizontal = 22.dp, vertical = 28.dp)) {
        Text("✻", color = Orange, fontSize = 44.sp)
        Spacer(Modifier.height(8.dp))
        Text("Welcome to Kryptx", fontFamily = SerifFont, fontWeight = FontWeight.Medium, fontSize = 32.sp, lineHeight = 38.sp)
        Spacer(Modifier.height(10.dp))
        Text("An AI agent that works with files on your phone and runs its tools in Termux. It uses your own API key, or a model on this device.", color = MaterialTheme.colorScheme.onSurfaceVariant)
        Spacer(Modifier.height(22.dp))
        Text("How do you want to connect?", fontFamily = SerifFont, fontWeight = FontWeight.SemiBold, fontSize = 18.sp)
        Spacer(Modifier.height(8.dp))
        options.forEach { (id, label) ->
            val on = provider == id
            Surface(
                shape = RoundedCornerShape(16.dp), color = MaterialTheme.colorScheme.surface,
                border = androidx.compose.foundation.BorderStroke(if (on) 2.dp else 1.dp, if (on) Orange else MaterialTheme.colorScheme.outline),
                modifier = Modifier.fillMaxWidth().padding(vertical = 4.dp).clip(RoundedCornerShape(16.dp)).clickable { provider = id },
            ) { Text(label, modifier = Modifier.padding(16.dp), fontWeight = if (on) FontWeight.SemiBold else FontWeight.Normal) }
        }
        if (needsKey) {
            Spacer(Modifier.height(8.dp))
            OutlinedTextField(value = key, onValueChange = { key = it }, label = { Text("${provider} API key") }, visualTransformation = PasswordVisualTransformation(), singleLine = true, modifier = Modifier.fillMaxWidth())
        }
        Spacer(Modifier.height(20.dp))
        Button(
            enabled = !(needsKey && key.isBlank()),
            modifier = Modifier.fillMaxWidth().height(50.dp),
            onClick = {
                provider?.let { vm.settings.chooseProvider(it) }
                if (needsKey) vm.settings.apiKey = key.trim()
                vm.settings.welcomed = true
                vm.refresh()
                done()
            },
        ) { Text(if (provider == null) "Skip for now" else "Continue", fontSize = 16.sp) }
    }
}

// ---------------------------------------------------------------------------------------------- chat

fun markdownLite(text: String, code: Color): AnnotatedString = buildAnnotatedString {
    val re = Regex("(`[^`]+`|\\*\\*[^*]+\\*\\*)")
    var last = 0
    for (m in re.findAll(text)) {
        append(text.substring(last, m.range.first))
        val tok = m.value
        if (tok.startsWith("`")) withStyle(SpanStyle(fontFamily = MonoFont, color = code, fontSize = 14.sp)) { append(tok.substring(1, tok.length - 1)) }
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
        LazyColumn(state = listState, modifier = Modifier.weight(1f).fillMaxWidth().padding(horizontal = 18.dp)) {
            if (vm.items.isEmpty()) {
                item {
                    Column(Modifier.fillMaxWidth().padding(top = 90.dp), horizontalAlignment = Alignment.CenterHorizontally) {
                        Text("✻", color = Orange, fontSize = 44.sp)
                        Spacer(Modifier.height(10.dp))
                        Text("How can I help you today?", fontFamily = SerifFont, fontSize = 30.sp, lineHeight = 36.sp, textAlign = TextAlign.Center)
                        Spacer(Modifier.height(10.dp))
                        Text("Attach an APK, a Lua script or any file with +. I ask before I run a command, write a file or install something.", color = dim, fontSize = 14.sp, textAlign = TextAlign.Center)
                    }
                }
            }
            items(vm.items, key = { it.id }) { it -> ItemView(it, dim) }
            if (vm.ask != null) item { AskCard(vm) }
            if (vm.running && vm.ask == null) item { Text("✻ Working…", color = Orange, modifier = Modifier.padding(vertical = 12.dp)) }
        }
        vm.notice?.let {
            Row(Modifier.fillMaxWidth().padding(horizontal = 18.dp), verticalAlignment = Alignment.CenterVertically) {
                Text(it, color = Red, fontSize = 13.sp, modifier = Modifier.weight(1f))
                TextButton(onClick = { vm.notice = null }) { Text("OK") }
            }
        }
        if (vm.files.isNotEmpty()) {
            Row(Modifier.fillMaxWidth().padding(horizontal = 14.dp).horizontalScroll(rememberScrollState())) {
                vm.files.forEach { f ->
                    Surface(shape = RoundedCornerShape(50), color = MaterialTheme.colorScheme.surfaceVariant, modifier = Modifier.padding(end = 6.dp).clip(RoundedCornerShape(50)).clickable { vm.files.remove(f) }) {
                        Text("${f.name}  ✕", fontSize = 13.sp, modifier = Modifier.padding(horizontal = 12.dp, vertical = 6.dp))
                    }
                }
            }
        }
        Surface(
            shape = RoundedCornerShape(26.dp), color = MaterialTheme.colorScheme.surface, shadowElevation = 3.dp,
            border = androidx.compose.foundation.BorderStroke(1.dp, MaterialTheme.colorScheme.outline),
            modifier = Modifier.fillMaxWidth().padding(horizontal = 12.dp, vertical = 6.dp),
        ) {
            Column(Modifier.padding(start = 16.dp, end = 10.dp, top = 12.dp, bottom = 10.dp)) {
                BasicTextField(
                    value = text, onValueChange = { text = it }, maxLines = 6,
                    textStyle = TextStyle(color = MaterialTheme.colorScheme.onSurface, fontSize = 16.sp, fontFamily = AppFont),
                    cursorBrush = SolidColor(Orange),
                    modifier = Modifier.fillMaxWidth().heightIn(min = 44.dp),
                    decorationBox = { inner ->
                        Box { if (text.isEmpty()) Text("What should Kryptx do?", color = dim, fontSize = 16.sp); inner() }
                    },
                )
                Row(verticalAlignment = Alignment.CenterVertically) {
                    RoundBtn("+", Color.Transparent, MaterialTheme.colorScheme.onSurface, bordered = true) { pick.launch(arrayOf("*/*")) }
                    Spacer(Modifier.width(8.dp))
                    Text(
                        "» ${vm.ui.perm.label}", fontSize = 13.sp, color = dim, maxLines = 1,
                        modifier = Modifier.clip(RoundedCornerShape(50)).clickable { vm.setPerm(vm.ui.perm.next()) }.padding(horizontal = 10.dp, vertical = 8.dp),
                    )
                    Spacer(Modifier.weight(1f))
                    RoundBtn(if (listening) "■" else "🎤", Color.Transparent, if (listening) Red else dim) {
                        if (listening) {
                            dictation.stop()
                            listening = false
                        } else if (ContextCompat.checkSelfPermission(ctx, Manifest.permission.RECORD_AUDIO) == PackageManager.PERMISSION_GRANTED) startDictation()
                        else mic.launch(Manifest.permission.RECORD_AUDIO)
                    }
                    Spacer(Modifier.width(4.dp))
                    if (vm.running) {
                        RoundBtn("■", MaterialTheme.colorScheme.onSurface, MaterialTheme.colorScheme.surface) { vm.cancel() }
                    } else {
                        RoundBtn("↑", if (text.isNotBlank()) Orange else MaterialTheme.colorScheme.surfaceVariant, if (text.isNotBlank()) Color.White else dim, enabled = text.isNotBlank()) {
                            vm.send(text)
                            text = ""
                        }
                    }
                }
            }
        }
        Row(Modifier.fillMaxWidth().padding(horizontal = 24.dp).padding(bottom = 4.dp), verticalAlignment = Alignment.CenterVertically) {
            Text(vm.ui.model, fontSize = 11.sp, color = dim, maxLines = 1, overflow = TextOverflow.Ellipsis, textAlign = TextAlign.Center, modifier = Modifier.weight(1f))
        }
    }
}

@Composable
fun ItemView(it: Item, dim: Color) {
    val mono = MonoFont
    val surf = MaterialTheme.colorScheme.surfaceVariant
    SelectionContainer {
        when (it.kind) {
            Kind.USER -> Row(Modifier.fillMaxWidth().padding(top = 18.dp, bottom = 6.dp), horizontalArrangement = Arrangement.End) {
                Surface(color = surf, shape = RoundedCornerShape(20.dp), modifier = Modifier.widthIn(max = 320.dp)) {
                    Text(it.text, modifier = Modifier.padding(horizontal = 16.dp, vertical = 11.dp))
                }
            }
            Kind.STEP -> Row(Modifier.padding(top = 10.dp), verticalAlignment = Alignment.CenterVertically) {
                Text("●", color = Orange, fontSize = 10.sp)
                Spacer(Modifier.width(8.dp))
                Text(it.text, fontWeight = FontWeight.SemiBold, fontSize = 14.sp)
            }
            Kind.RESULT -> Surface(color = surf, shape = RoundedCornerShape(10.dp), modifier = Modifier.fillMaxWidth().padding(start = 18.dp, top = 4.dp)) {
                Text(it.text, color = dim, fontFamily = mono, fontSize = 12.sp, modifier = Modifier.padding(horizontal = 10.dp, vertical = 6.dp))
            }
            Kind.THOUGHT -> Text(it.text, color = dim, fontStyle = FontStyle.Italic, fontSize = 13.sp, modifier = Modifier.padding(start = 18.dp, top = 2.dp))
            Kind.ERROR -> Text("✗ ${it.text}", color = Red, modifier = Modifier.padding(vertical = 4.dp))
            Kind.OK -> Text("✔ ${it.text}", color = Green, modifier = Modifier.padding(vertical = 4.dp))
            Kind.CODE -> Surface(color = MaterialTheme.colorScheme.surface, shape = RoundedCornerShape(14.dp), border = androidx.compose.foundation.BorderStroke(1.dp, MaterialTheme.colorScheme.outline), modifier = Modifier.fillMaxWidth().padding(vertical = 6.dp)) {
                Text(it.text, fontFamily = mono, fontSize = 12.sp, modifier = Modifier.padding(12.dp))
            }
            Kind.TEXT -> Text(markdownLite(it.text, Orange), fontFamily = SerifFont, fontSize = 16.sp, lineHeight = 25.sp, modifier = Modifier.padding(vertical = 3.dp))
        }
    }
}

@Composable
fun AskCard(vm: MainViewModel) {
    val a = vm.ask ?: return
    Surface(shape = RoundedCornerShape(20.dp), color = MaterialTheme.colorScheme.surface, border = androidx.compose.foundation.BorderStroke(1.dp, Orange), modifier = Modifier.fillMaxWidth().padding(vertical = 10.dp)) {
        Column(Modifier.padding(16.dp)) {
            Text("Allow Kryptx to ${toolTitle(a.tool)}?", fontFamily = SerifFont, fontWeight = FontWeight.SemiBold, fontSize = 17.sp)
            Surface(color = MaterialTheme.colorScheme.surfaceVariant, shape = RoundedCornerShape(10.dp), modifier = Modifier.fillMaxWidth().padding(vertical = 10.dp)) {
                Text(a.what, fontFamily = MonoFont, fontSize = 12.sp, modifier = Modifier.padding(10.dp))
            }
            Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                Button(onClick = { vm.answer("y") }) { Text("Allow") }
                if (a.tool != "setup") OutlinedButton(onClick = { vm.answer("a") }) { Text("Always") }
                OutlinedButton(onClick = { vm.answer("n") }, colors = ButtonDefaults.outlinedButtonColors(contentColor = Red)) { Text("Deny") }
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
        SectionTitle("Model & provider")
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
        SectionTitle("Permissions")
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
        SectionTitle("Termux (runs the AI engine and its tools)")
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
        if (pingText.isNotEmpty()) Text(pingText, fontFamily = MonoFont, fontSize = 12.sp, modifier = Modifier.padding(top = 6.dp))

        Spacer(Modifier.height(16.dp))
        SectionTitle("Saved chats")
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
        SectionTitle("About")
        Text("Kryptx ${BuildConfigVersion.name(ctx)} · ${ui.provider} · Kotlin + Jetpack Compose, engine in Termux", fontSize = 13.sp, color = MaterialTheme.colorScheme.onSurfaceVariant)
        Text("Skills, plugins and MCP servers are managed in the desktop app.", fontSize = 13.sp, color = MaterialTheme.colorScheme.onSurfaceVariant)
        Spacer(Modifier.height(40.dp))
    }
}


val AppFont = FontFamily(
    Font(R.font.dejavusans, FontWeight.Normal),
    Font(R.font.dejavusans_bold, FontWeight.Bold),
)
val MonoFont = FontFamily(Font(R.font.dejavusansmono, FontWeight.Normal))
val SerifFont = FontFamily(Font(R.font.lora, FontWeight.Normal), Font(R.font.lora, FontWeight.Medium), Font(R.font.lora, FontWeight.SemiBold), Font(R.font.lora, FontWeight.Bold))

private val KxTypography: Typography = Typography().let { t ->
    fun TextStyle.f() = copy(fontFamily = AppFont)
    t.copy(
        displayLarge = t.displayLarge.f(), displayMedium = t.displayMedium.f(), displaySmall = t.displaySmall.f(),
        headlineLarge = t.headlineLarge.f(), headlineMedium = t.headlineMedium.f(), headlineSmall = t.headlineSmall.f(),
        titleLarge = t.titleLarge.f(), titleMedium = t.titleMedium.f(), titleSmall = t.titleSmall.f(),
        bodyLarge = t.bodyLarge.f(), bodyMedium = t.bodyMedium.f(), bodySmall = t.bodySmall.f(),
        labelLarge = t.labelLarge.f(), labelMedium = t.labelMedium.f(), labelSmall = t.labelSmall.f(),
    )
}
