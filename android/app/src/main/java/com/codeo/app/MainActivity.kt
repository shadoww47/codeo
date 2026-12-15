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
import androidx.compose.foundation.gestures.detectTapGestures
import androidx.compose.ui.input.pointer.pointerInput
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
import androidx.compose.animation.animateContentSize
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
import androidx.compose.ui.graphics.toArgb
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

// 2.2.0 "calm and editorial": warm paper, ink text, hairline borders, one terracotta accent.
private fun lightScheme(accent: Color) = lightColorScheme(
    primary = accent, onPrimary = Color.White,
    background = Color(0xFFF6F3EC), onBackground = Color(0xFF1F1E1B),
    surface = Color(0xFFFFFEFB), onSurface = Color(0xFF1F1E1B),
    surfaceVariant = Color(0xFFEDE9DF), onSurfaceVariant = Color(0xFF6B685F),
    outline = Color(0xFFDDD8CA), outlineVariant = Color(0xFFE6E2D6),
    secondaryContainer = Color(0xFFEDE9DF), onSecondaryContainer = Color(0xFF1F1E1B),
    surfaceTint = Color.Transparent,
    surfaceContainerLowest = Color(0xFFFFFFFF), surfaceContainerLow = Color(0xFFFAF8F2), surfaceContainer = Color(0xFFFFFEFB),
    surfaceContainerHigh = Color(0xFFF3F0E7), surfaceContainerHighest = Color(0xFFEDE9DF),
    surfaceDim = Color(0xFFE8E4D8), surfaceBright = Color(0xFFFFFEFB),
    inverseSurface = Color(0xFF2B2A26), inverseOnSurface = Color(0xFFF0EDE4), primaryContainer = accent.copy(alpha = 0.16f), onPrimaryContainer = Color(0xFF1F1E1B),
    scrim = Color(0xFF000000),
)
private fun darkScheme(accent: Color) = darkColorScheme(
    primary = accent, onPrimary = Color.White,
    background = Color(0xFF1C1B19), onBackground = Color(0xFFF0EDE4),
    surface = Color(0xFF262522), onSurface = Color(0xFFF0EDE4),
    surfaceVariant = Color(0xFF302E2A), onSurfaceVariant = Color(0xFFB6B2A7),
    outline = Color(0xFF56534B), outlineVariant = Color(0xFF433F38),
    secondaryContainer = Color(0xFF302E2A), onSecondaryContainer = Color(0xFFF0EDE4),
    surfaceTint = Color.Transparent,
    surfaceContainerLowest = Color(0xFF171614), surfaceContainerLow = Color(0xFF211F1D), surfaceContainer = Color(0xFF2A2825),
    surfaceContainerHigh = Color(0xFF312F2B), surfaceContainerHighest = Color(0xFF3A3834),
    surfaceDim = Color(0xFF1C1B19), surfaceBright = Color(0xFF3A3834),
    inverseSurface = Color(0xFFF0EDE4), inverseOnSurface = Color(0xFF1F1E1B), primaryContainer = accent.copy(alpha = 0.22f), onPrimaryContainer = Color(0xFFF0EDE4),
    scrim = Color(0xFF000000),
)

class MainActivity : androidx.fragment.app.FragmentActivity() {
    private val vm: MainViewModel by viewModels()

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        enableEdgeToEdge()
        handleShare(intent)
        vm.shortcut = intent?.action?.takeIf { a -> a.startsWith("com.codeo.app.") }
        Accents.set(vm.settings.accent)
        Feel.on = vm.settings.haptics
        Look.style = vm.settings.fontStyle
        Look.calm = vm.settings.calmMotion
        setContent {
            val dark = when (vm.ui.theme) { "dark" -> true; "light" -> false; else -> isSystemInDarkTheme() }
            val d = androidx.compose.ui.platform.LocalDensity.current
            androidx.compose.runtime.CompositionLocalProvider(androidx.compose.ui.platform.LocalDensity provides androidx.compose.ui.unit.Density(d.density, d.fontScale * vm.ui.fontScale)) {
            MaterialTheme(
                typography = kxTypography(),
                shapes = Shapes(extraSmall = RoundedCornerShape(16.dp), small = RoundedCornerShape(12.dp), medium = RoundedCornerShape(18.dp), large = RoundedCornerShape(24.dp), extraLarge = RoundedCornerShape(28.dp)),
                colorScheme = if (dark) darkScheme(Accents.color) else lightScheme(Accents.color),
            ) {
                LaunchedEffect(vm.ui.secure) {
                    if (vm.ui.secure) window.addFlags(android.view.WindowManager.LayoutParams.FLAG_SECURE)
                    else window.clearFlags(android.view.WindowManager.LayoutParams.FLAG_SECURE)
                }
                // the system bars and window follow the app theme, not only the phone theme
                val windowBg = MaterialTheme.colorScheme.background.toArgb()
                androidx.compose.runtime.SideEffect {
                    window.setBackgroundDrawable(android.graphics.drawable.ColorDrawable(windowBg))
                    // enableEdgeToEdge decided its bar icons from the phone theme; redo it with the app theme so the bars match the screen.
                    val clear = android.graphics.Color.TRANSPARENT
                    val barStyle = if (dark) androidx.activity.SystemBarStyle.dark(clear) else androidx.activity.SystemBarStyle.light(clear, clear)
                    enableEdgeToEdge(statusBarStyle = barStyle, navigationBarStyle = barStyle)
                    androidx.core.view.WindowCompat.getInsetsController(window, window.decorView).apply { isAppearanceLightStatusBars = !dark; isAppearanceLightNavigationBars = !dark }
                }
                Surface(modifier = Modifier.fillMaxSize().safeDrawingPadding().imePadding(), color = MaterialTheme.colorScheme.background) {
                    if (vm.locked) LockScreen(vm) else CodeoApp(vm)
                }
            }
            }
        }
    }

    override fun onStart() {
        super.onStart()
        vm.onStarted()
    }

    override fun onStop() {
        super.onStop()
        vm.onStopped()
    }

    override fun onNewIntent(intent: Intent) {
        super.onNewIntent(intent)
        handleShare(intent)
        vm.shortcut = intent.action?.takeIf { a -> a.startsWith("com.codeo.app.") }
    }

    /** "Share to Codeo" / "Open with Codeo": the file goes with the next message. */
    private fun handleShare(i: Intent?) {
        val uri: Uri? = when (i?.action) {
            Intent.ACTION_SEND -> if (Build.VERSION.SDK_INT >= 33) i.getParcelableExtra(Intent.EXTRA_STREAM, Uri::class.java) else @Suppress("DEPRECATION") i.getParcelableExtra<Uri>(Intent.EXTRA_STREAM)
            Intent.ACTION_VIEW -> i.data
            else -> null
        }
        if (uri != null) vm.addFile(uri)
    }
}

enum class Screen(val label: String) {
    CHAT("Chat"), CODE("Code"), TERMINAL("Terminal"), BUILD("Build"), PREVIEW("Preview"), FILES("Files"), PROJECTS("Projects"), GALLERY("Artifacts"), SITE("Web preview"), PROMPTS("Prompt library"), COMPARE("Compare models"), LOCAL("Local model"), SETTINGS("Settings"), EXPORT("Zip and export"),
    HOME("Home"), SEARCH("Search chats"), PRIVACY("Privacy and security"), USAGE("Usage and context"), ENGINE("Engine status"), TIPS("Tips and shortcuts"), ABOUT("About")
}

/** Round icon-style button drawn from a glyph, so no icon library is needed. */
@Composable
fun RoundBtn(label: String, bg: Color, fg: Color, bordered: Boolean = false, enabled: Boolean = true, size: Int = 36, icon: Ic = Ic.NONE, onClick: () -> Unit) {
    val view = androidx.compose.ui.platform.LocalView.current
    val src = remember { androidx.compose.foundation.interaction.MutableInteractionSource() }
    val pressed by src.collectIsPressedAsState()
    val sc by androidx.compose.animation.core.animateFloatAsState(if (pressed) 0.86f else 1f, androidx.compose.animation.core.spring(dampingRatio = 0.42f, stiffness = 520f), label = "press")
    val bgAnim by androidx.compose.animation.animateColorAsState(bg, androidx.compose.animation.core.tween(200), label = "bg")
    Box(
        Modifier.size(size.dp).graphicsLayer { scaleX = sc; scaleY = sc }.clip(CircleShape).background(bgAnim)
            .then(if (bordered) Modifier.border(1.dp, MaterialTheme.colorScheme.outline, CircleShape) else Modifier)
            .semantics { contentDescription = label.ifBlank { icon.name.lowercase().replace('_', ' ') }; role = androidx.compose.ui.semantics.Role.Button }
            .clickable(interactionSource = src, indication = null, enabled = enabled) { Feel.tap(view); onClick() },
        contentAlignment = Alignment.Center,
    ) {
        if (icon != Ic.NONE) Icon(icon, fg, (size * 0.56f).dp) else Text(label, color = fg, fontSize = 18.sp, fontWeight = FontWeight.Medium)
    }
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
fun CodeoApp(vm: MainViewModel) {
    var screen by remember {
        mutableStateOf(
            when (vm.ui.defaultTab) {
                "code" -> Screen.CODE
                "last" -> when (vm.mode) { Mode.CHAT -> Screen.CHAT; Mode.CODE -> Screen.CODE; Mode.TERMINAL -> Screen.TERMINAL; Mode.BUILD -> Screen.BUILD }
                else -> Screen.CHAT
            },
        )
    }
    LaunchedEffect(Unit) { vm.switchMode(if (screen == Screen.CODE) Mode.CODE else if (screen == Screen.CHAT) Mode.CHAT else vm.mode) }
    val appCtx = LocalContext.current
    var whatsNew by remember { mutableStateOf(vm.settings.lastSeenCode in 1 until Updater.installedCode(appCtx)) }
    LaunchedEffect(Unit) { vm.settings.lastSeenCode = Updater.installedCode(appCtx) }
    if (whatsNew) AlertDialog(
        onDismissRequest = { whatsNew = false },
        title = { Text("What's new") },
        text = { Column(Modifier.verticalScroll(rememberScrollState())) { Text(WHATS_NEW, fontSize = 14.sp) } },
        confirmButton = { TextButton(onClick = { whatsNew = false }) { Text("Got it") } },
    )
    var askName by remember { mutableStateOf(!vm.settings.nameAsked) }
    var nameText by remember { mutableStateOf("") }
    var welcome by remember { mutableStateOf(!vm.ui.welcomed || vm.ui.needsKey) }
    if (welcome) {
        WelcomeScreen(vm) { welcome = false }
        return
    }
    if (askName) AlertDialog(
        onDismissRequest = { vm.setUserName(""); askName = false },
        title = { Text("What should I call you?") },
        text = { OutlinedTextField(value = nameText, onValueChange = { nameText = it }, singleLine = true, placeholder = { Text("Your name") }) },
        confirmButton = { TextButton(onClick = { vm.setUserName(nameText); askName = false }) { Text("Save") } },
        dismissButton = { TextButton(onClick = { vm.setUserName(""); askName = false }) { Text("Skip") } },
    )
    val ctx = LocalContext.current
    val drawer = rememberDrawerState(DrawerValue.Closed)
    val scope = rememberCoroutineScope()
    val recents = remember(drawer.currentValue, vm.items.size) { vm.chats() }
    LaunchedEffect(vm.wantSite) { if (vm.wantSite) { vm.wantSite = false; screen = Screen.SITE } }
    LaunchedEffect(vm.wantFiles) { if (vm.wantFiles) { vm.wantFiles = false; screen = Screen.FILES } }
    fun go(s: Screen) {
        screen = s
        SettingsNav.page = ""
        when (s) {
            Screen.CHAT -> vm.switchMode(Mode.CHAT)
            Screen.CODE -> vm.switchMode(Mode.CODE)
            Screen.TERMINAL -> vm.switchMode(Mode.TERMINAL)
            Screen.BUILD -> vm.switchMode(Mode.BUILD)
            else -> {}
        }
        scope.launch { drawer.close() }
    }
    LaunchedEffect(vm.shortcut) {
        when (vm.shortcut) {
            "com.codeo.app.NEW_CHAT" -> { vm.newChat(); go(Screen.CHAT) }
            "com.codeo.app.OPEN_CODE" -> go(Screen.CODE)
            "com.codeo.app.COMPARE" -> go(Screen.COMPARE)
            "com.codeo.app.CONTINUE" -> if (!vm.running) vm.send("Continue where you left off.")
            "com.codeo.app.VOICE" -> { vm.newChat(); go(Screen.CHAT); vm.wantVoice = true }
        }
        vm.shortcut = null
    }
    val isMode = screen in listOf(Screen.CHAT, Screen.CODE, Screen.TERMINAL, Screen.BUILD)
    val workspace = screen in listOf(Screen.CODE, Screen.FILES, Screen.TERMINAL, Screen.BUILD, Screen.SITE)
    ModalNavigationDrawer(
        drawerState = drawer,
        drawerContent = {
            ModalDrawerSheet(drawerContainerColor = MaterialTheme.colorScheme.background, modifier = Modifier.width(320.dp)) {
                DrawerContent(
                    vm, screen, { sc -> go(sc) },
                    { vm.newChat(); go(if (vm.mode == Mode.CODE) Screen.CODE else Screen.CHAT) },
                    { id -> vm.loadChat(id); go(if (vm.mode == Mode.CODE) Screen.CODE else Screen.CHAT) },
                )
            }
        },
    ) {
        Column(Modifier.fillMaxSize()) {
            Row(Modifier.fillMaxWidth().padding(horizontal = 8.dp, vertical = 6.dp), verticalAlignment = Alignment.CenterVertically) {
                val subPage = screen == Screen.SETTINGS && SettingsNav.page != ""
                if (subPage) RoundBtn("", Color.Transparent, MaterialTheme.colorScheme.onBackground, size = 44, icon = Ic.BACK) { SettingsNav.page = "" }
                else RoundBtn("", Color.Transparent, MaterialTheme.colorScheme.onBackground, size = 44, icon = Ic.MENU) { scope.launch { drawer.open() } }
                var titleMenu by remember { mutableStateOf(false) }
                val meta = if (!vm.incognito && screen == Screen.CHAT && vm.items.isNotEmpty()) vm.chats().firstOrNull { it.id == vm.currentChatId } else null
                if (titleMenu && meta != null) ChatMenu(vm, meta) { titleMenu = false }
                if (meta != null) Text(
                    meta.title.ifEmpty { "Chat" }, fontWeight = FontWeight.Medium, fontSize = 18.sp, maxLines = 1, overflow = TextOverflow.Ellipsis,
                    textAlign = TextAlign.Center, modifier = Modifier.weight(1f).clip(RoundedCornerShape(10.dp)).clickable { titleMenu = true }.padding(vertical = 8.dp),
                ) else if (!vm.incognito && (screen == Screen.CHAT || workspace)) Box(Modifier.weight(1f), contentAlignment = Alignment.Center) {
                    Segmented("Chat", "Code", workspace, { go(Screen.CHAT) }, { go(Screen.CODE) })
                } else Text(
                    if (vm.incognito) "Incognito chat" else if (subPage) settingsTitle(SettingsNav.page) else screen.label,
                    fontWeight = FontWeight.Medium, fontSize = 18.sp,
                    textAlign = TextAlign.Center, modifier = Modifier.weight(1f),
                )
                if (vm.incognito) RoundBtn("", Color.Transparent, MaterialTheme.colorScheme.onBackground, size = 44, icon = Ic.CLOSE) {
                    vm.newChat()
                    go(if (vm.mode == Mode.CODE) Screen.CODE else Screen.CHAT)
                } else if (isMode && (screen == Screen.CHAT || screen == Screen.CODE) && vm.items.isEmpty()) RoundBtn("", Color.Transparent, MaterialTheme.colorScheme.onBackground, size = 44, icon = Ic.GHOST) {
                    vm.startIncognito()
                } else if (isMode || workspace) RoundBtn("", Color.Transparent, MaterialTheme.colorScheme.onBackground, size = 44, icon = Ic.PLUS) {
                    vm.newChat()
                    go(if (vm.mode == Mode.CODE) Screen.CODE else Screen.CHAT)
                } else Spacer(Modifier.size(44.dp))
            }
            if (workspace) {
                Row(Modifier.fillMaxWidth().horizontalScroll(rememberScrollState()).padding(horizontal = 14.dp, vertical = 2.dp), horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                    listOf(Screen.CODE to "Agent", Screen.FILES to "Files", Screen.TERMINAL to "Terminal", Screen.BUILD to "Build", Screen.SITE to "Web").forEach { (sc, l) ->
                        Column(Modifier.clip(RoundedCornerShape(8.dp)).clickable { go(sc) }.padding(horizontal = 12.dp), horizontalAlignment = Alignment.CenterHorizontally) {
                            Text(
                                l, fontSize = 14.sp, fontWeight = if (screen == sc) FontWeight.SemiBold else FontWeight.Normal,
                                color = if (screen == sc) MaterialTheme.colorScheme.onBackground else MaterialTheme.colorScheme.onSurfaceVariant,
                                modifier = Modifier.padding(top = 8.dp, bottom = 6.dp),
                            )
                            Box(Modifier.width(26.dp).height(2.dp).clip(RoundedCornerShape(1.dp)).background(if (screen == sc) Orange else Color.Transparent))
                        }
                    }
                }
            }
            val warns = remember { Tamper.warnings(ctx, vm.settings) }
            var hideWarn by remember { mutableStateOf(false) }
            if (warns.isNotEmpty() && !hideWarn) {
                Text("${warns.first()}  (tap to hide)", color = Red, fontSize = 12.sp, modifier = Modifier.fillMaxWidth().clickable { hideWarn = true }.padding(horizontal = 18.dp, vertical = 4.dp))
            }
            vm.preparing?.let {
                Text(it, color = Orange, fontSize = 13.sp, modifier = Modifier.fillMaxWidth().padding(horizontal = 18.dp, vertical = 4.dp))
            }
            val motion = remember { motionOn(ctx) }
            val tabbed = screen in listOf(Screen.CHAT, Screen.CODE, Screen.PROJECTS, Screen.GALLERY, Screen.FILES, Screen.TERMINAL, Screen.BUILD, Screen.SITE)
            Box(Modifier.weight(1f).fillMaxWidth().then(if (tabbed) Modifier.clip(RoundedCornerShape(topStart = 26.dp, topEnd = 26.dp)).background(sheetColor()) else Modifier)) {
                androidx.compose.animation.AnimatedContent(
                    targetState = screen, label = "screen",
                    transitionSpec = { screenTransition(motion) },
                ) { sc ->
                when (sc) {
                    Screen.CHAT, Screen.CODE -> ChatScreen(vm) { sc -> screen = sc }
                    Screen.TERMINAL -> TerminalScreen(vm)
                    Screen.BUILD -> BuildScreen(vm)
                    Screen.PREVIEW -> PreviewScreen(vm)
                    Screen.FILES -> FilesScreen(vm)
                    Screen.PROJECTS -> ProjectsScreen(vm, { go(Screen.CODE) }, { p -> vm.switchMode(Mode.CHAT); vm.newChat(); vm.chatProject = p; go(Screen.CHAT) }) { id -> vm.loadChat(id); go(Screen.CODE) }
                    Screen.GALLERY -> GalleryScreen(vm, { screen = Screen.FILES }, { screen = Screen.SITE })
                    Screen.SITE -> SiteScreen(vm)
                    Screen.PROMPTS -> PromptsScreen(vm) { go(if (vm.mode == Mode.CODE) Screen.CODE else Screen.CHAT) }
                    Screen.COMPARE -> CompareScreen(vm)
                    Screen.LOCAL -> LocalScreen(vm)
                    Screen.SETTINGS -> SettingsScreen(vm, { go(it) }) { go(if (vm.mode == Mode.CODE) Screen.CODE else Screen.CHAT) }
                    Screen.SEARCH -> SearchScreen(vm) { id ->
                        vm.loadChat(id)
                        go(if (vm.mode == Mode.CODE) Screen.CODE else Screen.CHAT)
                    }
                    Screen.PRIVACY -> PrivacyScreen(vm)
                    Screen.USAGE -> UsageScreen(vm)
                    Screen.ENGINE -> EngineScreen(vm)
                    Screen.HOME -> HomeScreen(vm)
                    Screen.TIPS -> TipsScreen()
                    Screen.EXPORT -> ExportScreen(vm)
                    Screen.ABOUT -> AboutScreen(ctx)
                }
                }
            }
            if (tabbed && !vm.incognito) BottomTabs(screen) { sc -> go(sc) }
        }
    }
    if (vm.showModels) ModelDialog(vm)
    if (vm.showProjects) ProjectDialog(vm)
    if (vm.showVoiceSetup) VoiceSetupSheet(vm)
}

// ---------------------------------------------------------------------------------------------- welcome

@Composable
fun WelcomeScreen(vm: MainViewModel, done: () -> Unit) {
    var provider by remember { mutableStateOf<String?>(null) }
    var key by remember { mutableStateOf("") }
    val needsKey = provider != null && provider !in Providers.local
    val options = listOf(
        "nvidia" to "NVIDIA NIM - API key, free tier available",
        "groq" to "Groq - API key, very fast",
        "openrouter" to "OpenRouter - API key, many models",
        "openai" to "OpenAI - API key",
        "ollama" to "Ollama - local model, no key",
        "lmstudio" to "LM Studio - local model, no key",
    )
    Column(Modifier.fillMaxSize().verticalScroll(rememberScrollState()).padding(horizontal = 22.dp, vertical = 28.dp)) {
        Starburst(44.sp, spinning = true, seconds = 14)
        Spacer(Modifier.height(8.dp))
        Text("Welcome to Codeo", fontFamily = SerifFont, fontWeight = FontWeight.Medium, fontSize = 38.sp, lineHeight = 44.sp)
        Spacer(Modifier.height(10.dp))
        Text("An AI coding assistant for your phone: chat, a coding agent, a terminal and build tools. It uses your own API key, or a model on this device.", color = MaterialTheme.colorScheme.onSurfaceVariant)
        Spacer(Modifier.height(22.dp))
        Text("How do you want to connect?", fontFamily = SerifFont, fontWeight = FontWeight.SemiBold, fontSize = 18.sp)
        Spacer(Modifier.height(8.dp))
        options.forEach { (id, label) ->
            val on = provider == id
            Surface(
                shape = RoundedCornerShape(18.dp), color = if (on) Orange.copy(alpha = 0.08f) else MaterialTheme.colorScheme.surface,
                border = androidx.compose.foundation.BorderStroke(if (on) 1.5.dp else 1.dp, if (on) Orange else MaterialTheme.colorScheme.outlineVariant),
                modifier = Modifier.fillMaxWidth().padding(vertical = 4.dp).clip(RoundedCornerShape(18.dp)).clickable { provider = id },
            ) { Text(label, modifier = Modifier.padding(16.dp), fontWeight = if (on) FontWeight.SemiBold else FontWeight.Normal) }
        }
        if (needsKey) {
            Spacer(Modifier.height(8.dp))
            OutlinedTextField(value = key, onValueChange = { key = it }, label = { Text("${provider} API key") }, visualTransformation = PasswordVisualTransformation(), singleLine = true, modifier = Modifier.fillMaxWidth())
        }
        Spacer(Modifier.height(20.dp))
        Button(
            enabled = !(needsKey && key.isBlank()),
            shape = RoundedCornerShape(26.dp), modifier = Modifier.fillMaxWidth().height(54.dp),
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
    "edit_file" -> "edit this file"
    "run_binary" -> "run this program"
    "install_tool" -> "copy this program into the Termux home"
    "git" -> "run this git command"
    "pr" -> "open this pull request"
    "run_python" -> "run this Python script"
    "install" -> "install this package"
    "download" -> "download this"
    "unzip" -> "unpack this archive"
    "export" -> "copy this to the output folder"
    "setup" -> "change your Codeo setup"
    else -> "do this"
}

@Composable
fun ChatScreen(vm: MainViewModel, openScreen: (Screen) -> Unit) {
    val ctx = LocalContext.current
    var text by remember { mutableStateOf("") }
    val listState = rememberLazyListState()
    val dim = MaterialTheme.colorScheme.onSurfaceVariant
    val dictation = remember { Dictation(ctx) }
    var showCodePanel by remember { mutableStateOf(false) }
    var find by remember { mutableStateOf<String?>(null) }
    var findAt by remember { mutableStateOf(0) }
    val findHits = remember(find, vm.items.size) {
        val q = find?.trim().orEmpty()
        if (q.isEmpty()) emptyList() else vm.items.indices.filter { i -> vm.items[i].kind.let { it == Kind.USER || it == Kind.TEXT || it == Kind.RESULT } && vm.items[i].text.contains(q, ignoreCase = true) }
    }
    LaunchedEffect(find, findAt, findHits.size) {
        if (findHits.isNotEmpty()) listState.animateScrollToItem(findHits[findAt.coerceIn(0, findHits.lastIndex)])
    }
    var listening by remember { mutableStateOf(false) }
    DisposableEffect(Unit) { onDispose { dictation.stop() } }
    LaunchedEffect(vm.draft) { vm.draft?.let { text = it; vm.draft = null } }

    val scope = rememberCoroutineScope()
    var check by remember { mutableStateOf<MainViewModel.SendCheck?>(null) }
    check?.let { c ->
        AlertDialog(
            onDismissRequest = { check = null },
            title = { Text(if (c.secrets.isNotEmpty()) "This may contain a secret" else "Send these files?") },
            text = {
                Column {
                    if (c.secrets.isNotEmpty()) Text("Found in your message or files: ${c.secrets.joinToString("; ")}. It would be sent to ${vm.ui.provider}.", color = Red)
                    if (c.files.isNotEmpty()) {
                        Text("These files will be read and sent to ${vm.ui.provider}:", modifier = Modifier.padding(top = 8.dp))
                        c.files.take(8).forEach { f -> Text("${f.name} (${f.length() / 1024} KB)", fontSize = 13.sp) }
                    }
                }
            },
            confirmButton = { TextButton(onClick = { vm.send(text); text = ""; check = null }) { Text("Send anyway") } },
            dismissButton = { TextButton(onClick = { check = null }) { Text("Cancel") } },
        )
    }
    val pick = rememberLauncherForActivityResult(ActivityResultContracts.OpenMultipleDocuments()) { uris -> uris.forEach { vm.addFile(it) } }
    fun startDictation() {
        listening = true
        val base = text
        dictation.language = vm.settings.dictLang
        dictation.alsoLanguages = VoiceLangs.mixFor(vm.settings.dictLang)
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
    val termuxPerm = rememberLauncherForActivityResult(ActivityResultContracts.RequestPermission()) { }
    LaunchedEffect(Unit) {
        if (vm.engine.termuxInstalled() && !vm.engine.hasRunPermission()) termuxPerm.launch("com.termux.permission.RUN_COMMAND")
    }
    val mic = rememberLauncherForActivityResult(ActivityResultContracts.RequestPermission()) { granted ->
        if (granted) startDictation() else vm.notice = "Allow the microphone to dictate."
    }

    LaunchedEffect(vm.items.size, vm.items.lastOrNull()?.text?.length, vm.ask, vm.running) {
        if (vm.items.isNotEmpty()) listState.scrollToItem(vm.items.size - 1 + (if (vm.ask != null || vm.running) 1 else 0))
    }

    var showAdd by remember { mutableStateOf(false) }
    var showVoice by remember { mutableStateOf(false) }
    if (showVoice) VoiceMode(vm, dictation) { showVoice = false }
    LaunchedEffect(vm.wantVoice) {
        if (vm.wantVoice) {
            vm.wantVoice = false
            if (!vm.settings.voiceSetupDone) vm.showVoiceSetup = true
            else if (ContextCompat.checkSelfPermission(ctx, Manifest.permission.RECORD_AUDIO) == PackageManager.PERMISSION_GRANTED) showVoice = true
            else mic.launch(Manifest.permission.RECORD_AUDIO)
        }
    }
    androidx.compose.runtime.SideEffect { AskBus.send = { a -> vm.send(a) }; AskBus.edit = { a -> vm.editFrom(a) }; AskBus.speak = { a -> vm.readAloud(a) } }
    var camFile by remember { mutableStateOf<java.io.File?>(null) }
    val cam = rememberLauncherForActivityResult(ActivityResultContracts.TakePicture()) { ok -> if (ok) camFile?.let { vm.files.add(it) } }
    if (showAdd) AddSheet(
        vm, { showAdd = false }, { pick.launch(arrayOf("*/*")) }, { pick.launch(arrayOf("image/*")) },
        {
            val f = java.io.File(java.io.File(ctx.cacheDir, "in").apply { mkdirs() }, "photo_${System.currentTimeMillis()}.jpg")
            camFile = f
            cam.launch(androidx.core.content.FileProvider.getUriForFile(ctx, ctx.packageName + ".files", f))
        },
        { sc -> openScreen(sc) },
    )
    if (showCodePanel) CodePanel(vm) { showCodePanel = false }
    Column(Modifier.fillMaxSize().wrapContentWidth(Alignment.CenterHorizontally).widthIn(max = 760.dp)) {
        find?.let { q ->
            FindBar(q, findHits.size, findAt.coerceIn(0, maxOf(0, findHits.size - 1)), { find = it; findAt = 0 },
                { if (findHits.isNotEmpty()) findAt = (findAt - 1 + findHits.size) % findHits.size },
                { if (findHits.isNotEmpty()) findAt = (findAt + 1) % findHits.size },
                { find = null })
        }
        LazyColumn(state = listState, modifier = Modifier.weight(1f).fillMaxWidth().padding(horizontal = 18.dp)) {
            if (vm.items.isEmpty()) {
                item {
                    Column(Modifier.fillMaxWidth().padding(top = 72.dp), horizontalAlignment = Alignment.CenterHorizontally) {
                        if (vm.incognito) Icon(Ic.GHOST, MaterialTheme.colorScheme.onBackground, 64.dp) else Starburst(44.sp, spinning = true, seconds = 14)
                        Spacer(Modifier.height(10.dp))
                        if (!vm.incognito) Text(greeting(vm.ui.userName), fontFamily = SerifFont, fontSize = 34.sp, lineHeight = 40.sp, textAlign = TextAlign.Center)
                        else Text("Incognito", fontWeight = FontWeight.SemiBold, fontSize = 20.sp)
                        if (!vm.incognito) Text(tagline(), color = dim, fontSize = 15.sp, textAlign = TextAlign.Center, modifier = Modifier.padding(top = 2.dp))
                        if (!vm.incognito) ClockLine(dim)
                        if (!vm.incognito) RotatingQuote(dim)
                        Spacer(Modifier.height(10.dp))
                        Text(
                            if (vm.incognito) "Incognito chats stay out of your history and search, and are wiped when you close them."
                            else if (vm.mode == Mode.CODE) "Pick a project folder, then tell me what to write, run, build or fix. I ask before I run a command, write a file or install something."
                            else "Ask anything: questions, writing, learning, code in any language. Switch to Code mode to build and run things.",
                            color = dim, fontSize = if (vm.incognito) 16.sp else 14.sp, textAlign = TextAlign.Center,
                        )
                        if (!vm.incognito) StarterChips(vm.mode) { p -> text = p }
                        if (!vm.incognito) {
                            val recent = remember { vm.recentChats() }
                            if (recent.isNotEmpty()) {
                                Spacer(Modifier.height(22.dp))
                                Text("Recent", color = dim, fontSize = 12.sp, modifier = Modifier.align(Alignment.Start))
                                recent.forEach { c ->
                                    Text(
                                        c.title.ifBlank { "Untitled chat" }, fontSize = 15.sp, maxLines = 1,
                                        overflow = androidx.compose.ui.text.style.TextOverflow.Ellipsis,
                                        modifier = Modifier.fillMaxWidth().clip(RoundedCornerShape(10.dp)).clickable { vm.loadChat(c.id) }.padding(vertical = 10.dp, horizontal = 4.dp),
                                    )
                                }
                            }
                        }
                    }
                }
            }
            itemsIndexed(vm.items, key = { _, it -> it.id }) { idx, it -> FadeIn(animate = idx >= vm.items.size - 2 && vm.running, modifier = if (vm.running && idx >= vm.items.size - 3) Modifier.animateItem() else Modifier) { ItemView(it, dim, vm.undone, live = vm.running && idx == vm.items.size - 1) { id -> vm.undo(id) } } }
            if (!vm.running && vm.items.lastOrNull()?.kind.let { it == Kind.TEXT || it == Kind.ERROR }) item { AnswerActions(vm) }
            if (vm.ask != null) item { AskCard(vm) }
            if (vm.running && vm.ask == null) item {
                Row(Modifier.padding(vertical = 14.dp), verticalAlignment = Alignment.CenterVertically) {
                    Starburst(18.sp, spinning = true, seconds = 3)
                    Spacer(Modifier.width(10.dp))
                    TypingDots()
                }
            }
        }
        vm.notice?.let {
            Row(Modifier.fillMaxWidth().padding(horizontal = 18.dp), verticalAlignment = Alignment.CenterVertically) {
                Text(it, color = Red, fontSize = 13.sp, modifier = Modifier.weight(1f))
                TextButton(onClick = { vm.notice = null }) { Text("OK") }
            }
        }
        LimitCard(vm)
        if (vm.mode == Mode.CODE) Row(Modifier.fillMaxWidth().horizontalScroll(rememberScrollState()).padding(horizontal = 14.dp, vertical = 2.dp), horizontalArrangement = Arrangement.spacedBy(6.dp)) {
            Pill(if (vm.project.isEmpty()) "Choose project" else vm.project.substringAfterLast('/'), modifier = Modifier.widthIn(max = 200.dp), icon = Ic.FOLDER) { vm.showProjects = true }
            Pill(vm.ui.perm.label, icon = Ic.SHIELD) { vm.setPerm(vm.ui.perm.next()) }
            Pill("Files and output", icon = Ic.CODE) { showCodePanel = true }
        }
        if (vm.files.isNotEmpty()) {
            Row(Modifier.fillMaxWidth().padding(horizontal = 14.dp).horizontalScroll(rememberScrollState())) {
                vm.files.forEach { f ->
                    Surface(shape = RoundedCornerShape(50), color = MaterialTheme.colorScheme.surfaceVariant, modifier = Modifier.padding(end = 6.dp).clip(RoundedCornerShape(50)).clickable { vm.files.remove(f) }) {
                        Row(Modifier.padding(horizontal = 12.dp, vertical = 6.dp), verticalAlignment = Alignment.CenterVertically) { Text(f.name, fontSize = 13.sp); Spacer(Modifier.width(6.dp)); Icon(Ic.CLOSE, MaterialTheme.colorScheme.onSurfaceVariant, 14.dp) }
                    }
                }
            }
        }
        SlashMenu(text) { text = it }
        Surface(
            shape = RoundedCornerShape(26.dp), color = MaterialTheme.colorScheme.surface, shadowElevation = 1.dp,
            border = if (vm.incognito) null else androidx.compose.foundation.BorderStroke(1.dp, MaterialTheme.colorScheme.outline),
            modifier = Modifier.fillMaxWidth().padding(horizontal = 12.dp, vertical = 8.dp).animateContentSize().then(if (vm.incognito) Modifier.dashedBorder(MaterialTheme.colorScheme.onSurfaceVariant) else Modifier),
        ) {
            Column(Modifier.padding(start = 20.dp, end = 10.dp, top = 14.dp, bottom = 10.dp)) {
                BasicTextField(
                    value = text, onValueChange = { text = it }, maxLines = 6,
                    textStyle = TextStyle(color = MaterialTheme.colorScheme.onSurface, fontSize = 16.sp, fontFamily = AppFont),
                    cursorBrush = SolidColor(Orange),
                    modifier = Modifier.fillMaxWidth().heightIn(min = 44.dp),
                    decorationBox = { inner ->
                        Box { if (text.isEmpty()) Text(if (vm.mode == Mode.CODE) "Describe what to build or fix" else "Message Codeo", color = dim, fontSize = 16.sp); inner() }
                    },
                )
                Row(verticalAlignment = Alignment.CenterVertically) {
                    RoundBtn("", Color.Transparent, MaterialTheme.colorScheme.onSurface, bordered = true, icon = Ic.PLUS) { showAdd = true }
                    Spacer(Modifier.width(8.dp))
                    Pill(vm.activeModel.substringAfterLast('/'), modifier = Modifier.widthIn(max = 150.dp), icon = Ic.SPARK) { vm.showModels = true }
                    Spacer(Modifier.weight(1f, fill = true))
                    RoundBtn("", Color.Transparent, if (listening) Red else dim, icon = if (listening) Ic.STOP else Ic.MIC) {
                        if (listening) {
                            dictation.stop()
                            listening = false
                        } else if (ContextCompat.checkSelfPermission(ctx, Manifest.permission.RECORD_AUDIO) == PackageManager.PERMISSION_GRANTED) startDictation()
                        else mic.launch(Manifest.permission.RECORD_AUDIO)
                    }
                    Spacer(Modifier.width(4.dp))
                    androidx.compose.animation.Crossfade(targetState = vm.running, label = "sendstop") { running ->
                        if (running) {
                            RoundBtn("", MaterialTheme.colorScheme.onSurface, MaterialTheme.colorScheme.surface, icon = Ic.STOP) { vm.cancel() }
                        } else {
                            RoundBtn("", if (text.isNotBlank()) Orange else MaterialTheme.colorScheme.onBackground, if (text.isNotBlank()) Color.White else MaterialTheme.colorScheme.background, enabled = true, icon = if (text.isNotBlank()) Ic.SEND else Ic.VOICE) {
                                if (text.isBlank()) {
                                    if (!vm.settings.voiceSetupDone) { vm.showVoiceSetup = true; return@RoundBtn }
                                    if (ContextCompat.checkSelfPermission(ctx, Manifest.permission.RECORD_AUDIO) != PackageManager.PERMISSION_GRANTED) { mic.launch(Manifest.permission.RECORD_AUDIO); return@RoundBtn }
                                    showVoice = true
                                    return@RoundBtn
                                }
                                if (text.trimStart().startsWith("/find")) {
                                    find = text.trimStart().removePrefix("/find").trim()
                                    findAt = 0
                                    text = ""
                                    return@RoundBtn
                                }
                                scope.launch {
                                    val chk = withContext(kotlinx.coroutines.Dispatchers.IO) { vm.checkSend(text) }
                                    if (chk.secrets.isEmpty() && chk.files.isEmpty()) {
                                        vm.send(text)
                                        text = ""
                                    } else check = chk
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}

@Composable
fun ItemView(it: Item, dim: Color, undone: List<String> = emptyList(), live: Boolean = false, onUndo: (String) -> Unit = {}) {
    val mono = MonoFont
    val surf = MaterialTheme.colorScheme.surfaceVariant
    SelectionContainer {
        when (it.kind) {
            Kind.USER -> Row(Modifier.fillMaxWidth().padding(top = 24.dp, bottom = 8.dp), horizontalArrangement = Arrangement.End) {
                Column(horizontalAlignment = Alignment.End) {
                    var menu by remember { mutableStateOf(false) }
                    val clipboard = androidx.compose.ui.platform.LocalClipboardManager.current
                    val view = androidx.compose.ui.platform.LocalView.current
                    Box {
                        DropdownMenu(expanded = menu, onDismissRequest = { menu = false }) {
                            DropdownMenuItem(text = { Text("Copy") }, onClick = { menu = false; clipboard.setText(androidx.compose.ui.text.AnnotatedString(it.text)) })
                            DropdownMenuItem(text = { Text("Edit and resend") }, onClick = { menu = false; AskBus.edit(it.text) })
                            DropdownMenuItem(text = { Text("Read aloud") }, onClick = { menu = false; AskBus.speak(it.text) })
                        }
                    }
                    androidx.compose.foundation.text.selection.DisableSelection {
                        Surface(color = surf, shape = RoundedCornerShape(topStart = 22.dp, topEnd = 22.dp, bottomStart = 22.dp, bottomEnd = 6.dp), modifier = Modifier.widthIn(max = 330.dp).clip(RoundedCornerShape(22.dp)).pointerInput(it.text) { detectTapGestures(onLongPress = { Feel.tap(view); menu = true }) }) {
                            Text(it.text, fontSize = 16.sp, lineHeight = 23.sp, modifier = Modifier.padding(horizontal = 18.dp, vertical = 12.dp))
                        }
                    }
                    Text("Edit from here", fontSize = 12.sp, color = dim, modifier = Modifier.padding(top = 4.dp, end = 4.dp).clickable { AskBus.edit(it.text) })
                }
            }
            Kind.STEP -> {
                // a long command shows its start; tap to see all of it
                var openStep by remember(it.id) { mutableStateOf(false) }
                val longStep = it.text.length > 90
                Row(
                    Modifier.padding(top = 10.dp).animateContentSize().then(if (longStep) Modifier.clickable { openStep = !openStep } else Modifier),
                    verticalAlignment = Alignment.Top,
                ) {
                    Box(Modifier.padding(top = 4.dp)) { Icon(Ic.DOT, MaterialTheme.colorScheme.onBackground, 12.dp) }
                    Spacer(Modifier.width(8.dp))
                    Text(
                        if (longStep && !openStep) it.text.take(88).trimEnd() + "...)" else it.text.replace(" \u23CE ", "\n"),
                        fontFamily = mono, fontWeight = FontWeight.Medium, fontSize = 13.sp, modifier = Modifier.weight(1f, fill = false),
                    )
                    if (longStep) Text(if (openStep) "less" else "more", color = Orange, fontSize = 12.sp, modifier = Modifier.padding(start = 8.dp, top = 2.dp))
                }
            }
            Kind.RESULT -> {
                val all = it.text.lines()
                var open by remember(it.id) { mutableStateOf(false) }
                val long = all.size > 6
                Row(Modifier.fillMaxWidth().padding(start = 5.dp, top = 3.dp).animateContentSize().height(androidx.compose.foundation.layout.IntrinsicSize.Min)) {
                    Box(Modifier.width(1.5.dp).fillMaxHeight().background(MaterialTheme.colorScheme.outline))
                    Column(Modifier.padding(start = 12.dp)) {
                        Text(if (open || !long) it.text else all.take(6).joinToString("\n"), color = dim, fontFamily = mono, fontSize = 12.sp, lineHeight = 16.sp)
                        if (long) Text(if (open) "Show less" else "Show ${all.size - 6} more lines", color = Orange, fontSize = 12.sp, modifier = Modifier.clickable { open = !open }.padding(top = 4.dp))
                    }
                }
            }
            Kind.THOUGHT -> {
                var open by remember(it.id) { mutableStateOf(false) }
                Column(Modifier.padding(top = 8.dp, bottom = 2.dp).clip(RoundedCornerShape(8.dp)).clickable { open = !open }) {
                    Row(verticalAlignment = Alignment.CenterVertically) {
                        Icon(Ic.SPARK, dim, 15.dp)
                        Spacer(Modifier.width(6.dp))
                        ShimmerText("Thinking", dim, MaterialTheme.colorScheme.onBackground, 13.sp, active = live)
                        Spacer(Modifier.width(4.dp))
                        Icon(if (open) Ic.CHEV_UP else Ic.CHEV_DOWN, dim, 14.dp)
                    }
                    if (open) Text(it.text, color = dim, fontStyle = FontStyle.Italic, fontSize = 13.sp, lineHeight = 19.sp, modifier = Modifier.padding(start = 21.dp, top = 4.dp))
                }
            }
            Kind.ERROR -> Row(Modifier.padding(vertical = 4.dp)) { Icon(Ic.WARN, Red, 18.dp, Modifier.padding(top = 2.dp)); Spacer(Modifier.width(8.dp)); Text(it.text, color = Red) }
            Kind.OK -> Row(Modifier.padding(vertical = 4.dp)) { Icon(Ic.CHECK, Green, 18.dp, Modifier.padding(top = 2.dp)); Spacer(Modifier.width(8.dp)); Text(it.text, color = Green) }
            Kind.CODE -> if (it.lang == "ask") QuestionCard(it.text) else if (it.lang == "next") NextChips(it.text) else CodeBlock(it.text, it.lang)
            Kind.PLAN -> PlanCard(it.text)
            Kind.DIFF -> DiffCard(it.text, undone, onUndo)
            Kind.TEXT -> Markdown(it.text, Orange)
        }
    }
}

@Composable
fun AskCard(vm: MainViewModel) {
    val a = vm.ask ?: return
    Surface(shape = RoundedCornerShape(20.dp), color = MaterialTheme.colorScheme.surface, border = androidx.compose.foundation.BorderStroke(1.dp, Orange), modifier = Modifier.fillMaxWidth().padding(vertical = 10.dp)) {
        Column(Modifier.padding(16.dp)) {
            Text("Allow Codeo to ${toolTitle(a.tool)}?", fontFamily = SerifFont, fontWeight = FontWeight.SemiBold, fontSize = 17.sp)
            Surface(color = MaterialTheme.colorScheme.surfaceVariant, shape = RoundedCornerShape(10.dp), modifier = Modifier.fillMaxWidth().padding(vertical = 10.dp)) {
                Text(a.what, fontFamily = MonoFont, fontSize = 12.sp, modifier = Modifier.padding(10.dp))
            }
            if (a.preview.isNotBlank()) {
                // the change itself: green for added lines, red for removed ones
                Surface(color = MaterialTheme.colorScheme.surfaceVariant, shape = RoundedCornerShape(10.dp), modifier = Modifier.fillMaxWidth().padding(bottom = 10.dp)) {
                    Column(Modifier.heightIn(max = 260.dp).verticalScroll(rememberScrollState()).padding(10.dp)) {
                        a.preview.lines().take(80).forEach { ln ->
                            val c = when {
                                ln.startsWith("+") -> Color(0xFF3F7D5A)
                                ln.startsWith("-") -> Red
                                else -> MaterialTheme.colorScheme.onSurfaceVariant
                            }
                            Text(ln.ifEmpty { " " }, fontFamily = MonoFont, fontSize = 12.sp, color = c)
                        }
                    }
                }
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



private val DefaultFont = FontFamily(
    Font(R.font.inter_regular, FontWeight.Normal),
    Font(R.font.inter_medium, FontWeight.Medium),
    Font(R.font.inter_semibold, FontWeight.SemiBold),
    Font(R.font.inter_bold, FontWeight.Bold),
)
val AppFont: FontFamily get() = when (Look.style) { "mono" -> MonoFont; else -> DefaultFont }
val MonoFont = FontFamily(Font(R.font.dejavusansmono, FontWeight.Normal))
/** Editorial headings: Lora serif (mono users keep mono). Name kept so existing calls compile. */
val SerifFont: FontFamily get() = when (Look.style) { "mono" -> MonoFont; "sans" -> DefaultFont; else -> LoraFont }

/** Lora (SIL Open Font License), used only when "Serif font for answers" is on. */
val LoraFont: FontFamily = FontFamily(androidx.compose.ui.text.font.Font(R.font.lora))

private fun kxTypography(): Typography = Typography().let { t ->
    fun TextStyle.f(ls: Double = -0.1) = copy(fontFamily = AppFont, letterSpacing = ls.sp, lineHeight = 1.45.em)
    fun TextStyle.h() = copy(fontFamily = SerifFont, letterSpacing = (-0.2).sp, lineHeight = 1.25.em)
    t.copy(
        displayLarge = t.displayLarge.h(), displayMedium = t.displayMedium.h(), displaySmall = t.displaySmall.h(),
        headlineLarge = t.headlineLarge.h(), headlineMedium = t.headlineMedium.h(), headlineSmall = t.headlineSmall.h(),
        titleLarge = t.titleLarge.h(), titleMedium = t.titleMedium.f(), titleSmall = t.titleSmall.f(),
        bodyLarge = t.bodyLarge.f().copy(fontSize = 16.sp), bodyMedium = t.bodyMedium.f(), bodySmall = t.bodySmall.f(),
        labelLarge = t.labelLarge.f(), labelMedium = t.labelMedium.f(0.2), labelSmall = t.labelSmall.f(0.3),
    )
}

private fun settingsTitle(p: String) = when (p) {
    "model" -> "Model"; "look" -> "Appearance"; "sec" -> "Security and privacy"; "voice" -> "Voice and alerts"; "agent" -> "Agent"
    "skills" -> "Skills"; "memory" -> "Memory"; "custom" -> "Custom instructions"; "update" -> "Updates"; "account" -> "Google Drive backup"; "models" -> "My models"; "backup" -> "Backup and restore"; "conn" -> "Connectors"; "web" -> "Web search"; "chats" -> "Saved chats"; "about" -> "About"; else -> "Settings"
}

@Composable
fun Segmented(left: String, right: String, rightOn: Boolean, onLeft: () -> Unit, onRight: () -> Unit) {
    val view = androidx.compose.ui.platform.LocalView.current
    @Composable
    fun seg(label: String, on: Boolean, click: () -> Unit) {
        Text(
            label, fontSize = 14.sp, fontWeight = FontWeight.Medium,
            color = if (on) Color.White else MaterialTheme.colorScheme.onSurfaceVariant,
            modifier = Modifier.clip(RoundedCornerShape(50)).background(if (on) Orange else Color.Transparent)
                .clickable { Feel.tap(view); click() }.padding(horizontal = 22.dp, vertical = 8.dp),
        )
    }
    Row(Modifier.clip(RoundedCornerShape(50)).background(MaterialTheme.colorScheme.surfaceVariant).padding(3.dp)) {
        seg(left, !rightOn, onLeft)
        seg(right, rightOn, onRight)
    }
}

@Composable
fun AnswerActions(vm: MainViewModel) {
    val ctx = LocalContext.current
    val clip = androidx.compose.ui.platform.LocalClipboardManager.current
    val dim = MaterialTheme.colorScheme.onSurfaceVariant
    val hasAnswer = vm.items.lastOrNull()?.kind == Kind.TEXT
    val answer = vm.items.lastOrNull { it.kind == Kind.TEXT }?.text.orEmpty()
    var vote by remember(vm.items.size) { mutableStateOf(0) }
    var shareMenu by remember { mutableStateOf(false) }
    @Composable
    fun act(ic: Ic, tint: Color = dim, onClick: () -> Unit) {
        val view = androidx.compose.ui.platform.LocalView.current
        Box(Modifier.size(40.dp).clip(CircleShape).clickable { Feel.tap(view); onClick() }, contentAlignment = Alignment.Center) { Icon(ic, tint, 21.dp) }
    }
    Row(Modifier.padding(top = 2.dp, bottom = 10.dp), verticalAlignment = Alignment.CenterVertically) {
        if (hasAnswer) {
            act(Ic.COPY) { clip.setText(androidx.compose.ui.text.AnnotatedString(answer)) }
            Box {
                act(Ic.SHARE) { shareMenu = true }
                DropdownMenu(expanded = shareMenu, onDismissRequest = { shareMenu = false }) {
                    DropdownMenuItem(text = { Text("Share as text") }, onClick = { shareMenu = false; Exporter.shareText(ctx, answer) })
                    if (answer.contains("```")) DropdownMenuItem(text = { Text("Share code as zip") }, onClick = { shareMenu = false; Exporter.zipCodeBlocks(ctx, answer)?.let { Exporter.share(ctx, it, "application/zip") } })
                    DropdownMenuItem(text = { Text("Share as image") }, onClick = { shareMenu = false; runCatching { Exporter.shareImage(ctx, answer) } })
                }
            }
            act(Ic.PLAY) { vm.readAloud(answer) }
            act(Ic.LIKE, if (vote == 1) Orange else dim) { vote = if (vote == 1) 0 else 1 }
            act(Ic.DISLIKE, if (vote == -1) Orange else dim) { vote = if (vote == -1) 0 else -1 }
        }
        act(Ic.REFRESH) { vm.retry() }
        act(Ic.EDIT) { vm.editLast() }
        if (answer.contains("step limit reached")) Pill("Continue", icon = Ic.PLAY) { vm.send("Continue where you left off.") }
        if (hasAnswer) { Spacer(Modifier.weight(1f)); Bloom(14.sp) }
    }
}

/** Tappable follow-up questions the model suggests after an answer. */
@Composable
fun NextChips(json: String) {
    val items = remember(json) { runCatching { val a = org.json.JSONArray(json.trim()); (0 until a.length()).map { a.getString(it) }.take(3) }.getOrDefault(emptyList()) }
    Column(Modifier.padding(top = 4.dp)) {
        items.forEach { q ->
            Text(
                q, fontSize = 14.sp, color = MaterialTheme.colorScheme.onBackground,
                modifier = Modifier.padding(vertical = 3.dp).clip(RoundedCornerShape(50)).border(1.dp, MaterialTheme.colorScheme.outline, RoundedCornerShape(50))
                    .clickable { AskBus.send(q) }.padding(horizontal = 16.dp, vertical = 9.dp),
            )
        }
    }
}

/** Global hook so a question card can send the user's answers as the next message. */
object AskBus {
    var send: (String) -> Unit = {}
    var edit: (String) -> Unit = {}
    var speak: (String) -> Unit = {}
}

/** The model asked a question with a fenced ask block: one question at a time, numbered options, or a typed answer. */
@Composable
fun QuestionCard(json: String) {
    val parsed = remember(json) {
        runCatching {
            val arr = org.json.JSONObject(json).getJSONArray("questions")
            (0 until arr.length()).map { i ->
                val q = arr.getJSONObject(i)
                val o = q.optJSONArray("options")
                q.optString("q") to (0 until (o?.length() ?: 0)).map { j -> o!!.getString(j) }
            }
        }.getOrNull()
    }
    if (parsed == null || parsed.isEmpty()) { CodeBlock(json, "json"); return }
    val answers = remember(json) { androidx.compose.runtime.mutableStateListOf<String>() }
    var own by remember(json) { mutableStateOf("") }
    var skipped by remember(json) { mutableStateOf(false) }
    val dim = MaterialTheme.colorScheme.onSurfaceVariant
    val line = MaterialTheme.colorScheme.outline
    if (skipped || answers.size >= parsed.size) {
        Text(if (skipped) "Question skipped" else "Answered", color = dim, fontSize = 13.sp, modifier = Modifier.padding(vertical = 6.dp))
        return
    }
    val idx = answers.size
    fun choose(a: String) {
        answers.add(a)
        own = ""
        if (answers.size >= parsed.size) AskBus.send(parsed.withIndex().joinToString("\n") { (i, p) -> "${p.first} ${answers[i]}" })
    }
    Surface(shape = RoundedCornerShape(26.dp), color = MaterialTheme.colorScheme.surface, border = androidx.compose.foundation.BorderStroke(1.dp, line), modifier = Modifier.fillMaxWidth().padding(vertical = 8.dp)) {
        Column(Modifier.padding(horizontal = 20.dp, vertical = 16.dp)) {
            Row(verticalAlignment = Alignment.CenterVertically) {
                Text("${idx + 1} of ${parsed.size}", color = dim, fontSize = 16.sp, modifier = Modifier.weight(1f))
                Box(Modifier.size(40.dp).clip(CircleShape).clickable { skipped = true }, contentAlignment = Alignment.Center) { Icon(Ic.CLOSE, MaterialTheme.colorScheme.onSurface, 22.dp) }
            }
            Text(parsed[idx].first, fontSize = 24.sp, lineHeight = 31.sp, fontWeight = FontWeight.Medium, modifier = Modifier.padding(top = 10.dp, bottom = 10.dp))
            parsed[idx].second.forEachIndexed { i, o ->
                if (i > 0) Box(Modifier.fillMaxWidth().height(1.dp).background(line))
                Row(Modifier.fillMaxWidth().clickable { choose(o) }.padding(vertical = 14.dp), verticalAlignment = Alignment.CenterVertically) {
                    Box(Modifier.size(38.dp).clip(CircleShape).background(MaterialTheme.colorScheme.background), contentAlignment = Alignment.Center) { Text("${i + 1}", fontSize = 16.sp) }
                    Text(o, fontSize = 18.sp, lineHeight = 24.sp, modifier = Modifier.padding(start = 14.dp))
                }
            }
            Row(Modifier.padding(top = 8.dp), verticalAlignment = Alignment.CenterVertically) {
                androidx.compose.foundation.text.BasicTextField(
                    value = own, onValueChange = { own = it }, singleLine = true,
                    textStyle = androidx.compose.ui.text.TextStyle(color = MaterialTheme.colorScheme.onSurface, fontSize = 18.sp),
                    cursorBrush = androidx.compose.ui.graphics.SolidColor(Orange),
                    modifier = Modifier.weight(1f).padding(vertical = 12.dp),
                    decorationBox = { inner -> if (own.isEmpty()) Text("Type your own answer", color = dim, fontSize = 18.sp); inner() },
                )
                RoundBtn("", if (own.isNotBlank()) Orange else MaterialTheme.colorScheme.surfaceVariant, if (own.isNotBlank()) Color.White else dim, enabled = own.isNotBlank(), size = 44, icon = Ic.UP) { choose(own.trim()) }
            }
        }
    }
}

/** Shown once after an update. Edit this for each release. */
const val WHATS_NEW = "Codeo 2.6\n\nNew Home page (side menu profile button, Home and focus): daily goals, a focus timer that keeps running when you leave, and a streak with weekly bars. The empty chat now shows the date, time and rotating quotes. Battery saver turns these animations off.\n\nCodeo 2.5\n\nA new paper look on every button, dialog, switch and text box, with a Battery saver option that calms animations.\n\nRust code engine (optional, Settings, Code engine) with native file tools, shell and git; helper agents run in parallel.\n\nReview mode shows a diff before any file change. Run tests button, per-chat model, chat export to PDF.\n\nSmarter agent: stops after repeated failures, explains exit 126/127, checks shared storage, can run downloaded binaries and install tools you approve.\n\nChat folders and search with filters. Fixes: greeting now says Good night after 9 pm."
