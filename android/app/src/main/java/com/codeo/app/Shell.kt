package com.codeo.app

import android.view.HapticFeedbackConstants
import android.view.View
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.ExperimentalFoundationApi
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.semantics.role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.foundation.combinedClickable
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.ime
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.imePadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.DropdownMenu
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.ModalBottomSheet
import androidx.compose.material3.DropdownMenuItem
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.ui.platform.LocalContext
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.LocalView
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import java.io.File
import java.text.SimpleDateFormat
import java.util.Date
import java.util.Locale

/** Tap feedback (the "Haptic feedback" setting). */
object Feel {
    var on = true
    fun tap(v: View) {
        if (on) try { v.performHapticFeedback(HapticFeedbackConstants.KEYBOARD_TAP) } catch (e: Exception) { }
    }
}

/** Which Settings page is open (lets the top bar show a back arrow). */
object SettingsNav {
    var page by mutableStateOf("")
}

fun Modifier.dashedBorder(color: Color, radiusDp: Float = 14f): Modifier = this.drawBehind {
    drawRoundRect(color, cornerRadius = androidx.compose.ui.geometry.CornerRadius(radiusDp.dp.toPx()), style = androidx.compose.ui.graphics.drawscope.Stroke(width = 1.5.dp.toPx(), pathEffect = androidx.compose.ui.graphics.PathEffect.dashPathEffect(floatArrayOf(18f, 12f))))
}

object Look {
    var style by mutableStateOf("default")
    var calm by mutableStateOf(false)
}

private val Muted: Color @Composable get() = MaterialTheme.colorScheme.onSurfaceVariant
private val Bad2 = Color(0xFFD1453B)

fun greeting(name: String): String {
    val h = java.util.Calendar.getInstance().get(java.util.Calendar.HOUR_OF_DAY)
    val g = when { h < 5 -> "Good night"; h < 12 -> "Good morning"; h < 17 -> "Good afternoon"; h < 21 -> "Good evening"; else -> "Good night" }
    return if (name.isBlank()) g else "$g, $name"
}

/** One short, friendly line for the time of day, shown on the empty chat. */
fun tagline(): String {
    val c = java.util.Calendar.getInstance()
    val h = c.get(java.util.Calendar.HOUR_OF_DAY)
    val weekend = c.get(java.util.Calendar.DAY_OF_WEEK).let { it == java.util.Calendar.SATURDAY || it == java.util.Calendar.SUNDAY }
    return when {
        h < 5 -> "It's a late-night jam session."
        h < 9 -> "A fresh start. What are we building?"
        h < 12 -> if (weekend) "A slow weekend morning. What shall we try?" else "Good time to get something done."
        h < 17 -> "Afternoon focus. What is on your mind?"
        h < 21 -> "Winding down, or one more idea?"
        else -> "Quiet hours are good for big ideas."
    }
}

fun dateText(ms: Long): String = SimpleDateFormat("d MMM yyyy", Locale.getDefault()).format(Date(ms))

// ---------------------------------------------------------------------------------------------- side menu

@Composable
fun NavRow(icon: Ic, label: String, selected: Boolean = false, onClick: () -> Unit) {
    val view = LocalView.current
    Row(
        Modifier.fillMaxWidth().padding(horizontal = 12.dp, vertical = 1.dp).bounceClick { Feel.tap(view); onClick() }.clip(RoundedCornerShape(14.dp))
            .background(if (selected) MaterialTheme.colorScheme.surfaceVariant else Color.Transparent)
            .padding(horizontal = 14.dp, vertical = 14.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Box(Modifier.width(40.dp)) { Icon(icon, MaterialTheme.colorScheme.onBackground, 24.dp) }
        Text(label, fontSize = 18.sp, maxLines = 1, overflow = TextOverflow.Ellipsis, color = MaterialTheme.colorScheme.onBackground)
    }
}

@Composable
fun MenuHeader(t: String) {
    Text(t, color = Muted, fontSize = 15.sp, fontWeight = FontWeight.Medium, modifier = Modifier.padding(start = 26.dp, top = 18.dp, bottom = 4.dp))
}

@OptIn(ExperimentalFoundationApi::class)
@Composable
private fun LongRow(icon: Ic, label: String, selected: Boolean, onClick: () -> Unit, onLong: () -> Unit) {
    val view = LocalView.current
    Row(
        Modifier.fillMaxWidth().padding(horizontal = 12.dp, vertical = 1.dp).clip(RoundedCornerShape(9.dp))
            .background(if (selected) MaterialTheme.colorScheme.surfaceVariant else Color.Transparent)
            .combinedClickable(onClick = { Feel.tap(view); onClick() }, onLongClick = { view.performHapticFeedback(HapticFeedbackConstants.LONG_PRESS); onLong() })
            .padding(horizontal = 14.dp, vertical = 10.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Box(Modifier.width(34.dp)) { Icon(icon, Muted, if (icon == Ic.DOT) 12.dp else 18.dp) }
        Text(label, fontSize = 16.sp, maxLines = 1, overflow = TextOverflow.Ellipsis, color = MaterialTheme.colorScheme.onBackground)
    }
}

/** Rename, pin and delete menu for a saved chat. */
@Composable
fun ChatMenu(vm: MainViewModel, c: ChatMeta, dismiss: () -> Unit) {
    var rename by remember { mutableStateOf(false) }
    var confirm by remember { mutableStateOf(false) }
    var t by remember { mutableStateOf(c.title) }
    var folderDlg by remember { mutableStateOf(false) }
    var fname by remember { mutableStateOf(vm.folderOf(c.id)) }
    val pinned = c.id in vm.settings.pinnedChats
    if (folderDlg) AlertDialog(
        onDismissRequest = dismiss, title = { Text("Folder") },
        text = {
            Column {
                OutlinedTextField(value = fname, onValueChange = { fname = it }, singleLine = true, label = { Text("Folder name (empty removes)") })
                vm.allFolders().forEach { f -> TextButton(onClick = { fname = f }) { Text(f) } }
            }
        },
        confirmButton = { TextButton(onClick = { vm.setFolder(c.id, fname); dismiss() }) { Text("Save") } },
        dismissButton = { TextButton(onClick = dismiss) { Text("Cancel") } },
    ) else if (rename) AlertDialog(
        onDismissRequest = dismiss, title = { Text("Rename chat") },
        text = { OutlinedTextField(value = t, onValueChange = { t = it }, singleLine = true) },
        confirmButton = { TextButton(enabled = t.isNotBlank(), onClick = { vm.renameChat(c.id, t); dismiss() }) { Text("Save") } },
        dismissButton = { TextButton(onClick = dismiss) { Text("Cancel") } },
    ) else if (confirm) AlertDialog(
        onDismissRequest = dismiss, title = { Text("Delete this chat?") }, text = { Text(c.title.ifEmpty { "(untitled)" }) },
        confirmButton = { TextButton(onClick = { vm.deleteChat(c.id); dismiss() }) { Text("Delete", color = Bad2) } },
        dismissButton = { TextButton(onClick = dismiss) { Text("Cancel") } },
    ) else AlertDialog(
        onDismissRequest = dismiss, title = { Text(c.title.ifEmpty { "(untitled)" }, maxLines = 2, overflow = TextOverflow.Ellipsis) },
        text = {
            Column {
                TextButton(onClick = { rename = true }) { Text("Rename") }
                TextButton(onClick = { vm.togglePinChat(c.id); dismiss() }) { Text(if (pinned) "Unpin" else "Pin") }
                TextButton(onClick = { folderDlg = true }) { Text(vm.folderOf(c.id).let { if (it.isEmpty()) "Move to folder" else "Folder: $it" }) }
                TextButton(onClick = { confirm = true }) { Text("Delete", color = Bad2) }
            }
        },
        confirmButton = { TextButton(onClick = dismiss) { Text("Close") } },
    )
}

@Composable
fun DrawerContent(vm: MainViewModel, screen: Screen, go: (Screen) -> Unit, newChat: () -> Unit, loadChat: (String) -> Unit) {
    val recents = remember(vm.version, vm.items.size) { vm.chats() }
    val pins = vm.settings.pinnedChats
    val projects = remember(vm.version) { vm.projects(false).take(4) }
    var menuFor by remember { mutableStateOf<ChatMeta?>(null) }
    var closedFolders by remember { mutableStateOf(setOf<String>()) }
    var profile by remember { mutableStateOf(false) }
    menuFor?.let { c -> ChatMenu(vm, c) { menuFor = null } }
    Box(Modifier.fillMaxSize()) {
        Column(Modifier.fillMaxSize().verticalScroll(rememberScrollState()).padding(bottom = 96.dp)) {
            Row(Modifier.padding(start = 26.dp, top = 24.dp, bottom = 14.dp), verticalAlignment = Alignment.CenterVertically) {
                Text("Codeo", fontFamily = SerifFont, fontWeight = FontWeight.SemiBold, fontSize = 30.sp)
                Spacer(Modifier.weight(1f))
                Box(Modifier.padding(end = 18.dp).size(40.dp).clip(CircleShape).clickable { go(Screen.SEARCH) }, contentAlignment = Alignment.Center) { Icon(Ic.SEARCH, MaterialTheme.colorScheme.onBackground, 24.dp) }
            }
            if (projects.isNotEmpty()) {
                MenuHeader("Projects")
                projects.forEach { p ->
                    LongRow(Ic.JAR, p.name, p.path == vm.project && screen == Screen.CODE, { vm.selectProject(p.path); go(Screen.CODE) }, { go(Screen.PROJECTS) })
                }
                Box(Modifier.fillMaxWidth().padding(horizontal = 24.dp, vertical = 10.dp).height(1.dp).background(MaterialTheme.colorScheme.outline))
            }
            val pinned = recents.filter { it.id in pins }
            if (pinned.isNotEmpty()) {
                MenuHeader("Pinned")
                pinned.forEach { c -> LongRow(Ic.PIN, c.title.ifEmpty { "(untitled)" }, false, { loadChat(c.id) }, { menuFor = c }) }
            }
            val foldered = recents.filter { it.id !in pins && vm.folderOf(it.id).isNotEmpty() }
            foldered.map { vm.folderOf(it.id) }.distinct().sorted().forEach { f ->
                val inside = foldered.filter { vm.folderOf(it.id) == f }
                val shut = f in closedFolders
                Row(
                    Modifier.fillMaxWidth().clickable { closedFolders = if (shut) closedFolders - f else closedFolders + f }.padding(start = 26.dp, end = 24.dp, top = 18.dp, bottom = 4.dp),
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    Text(f, color = Muted, fontSize = 15.sp, fontWeight = FontWeight.Medium, modifier = Modifier.weight(1f))
                    Text("${inside.size}", color = Muted, fontSize = 13.sp)
                    Spacer(Modifier.width(6.dp))
                    Icon(if (shut) Ic.CHEV_RIGHT else Ic.CHEV_DOWN, Muted, 16.dp)
                }
                androidx.compose.animation.AnimatedVisibility(visible = !shut) {
                    Column { inside.forEach { c -> LongRow(Ic.FOLDER, c.title.ifEmpty { "(untitled)" }, false, { loadChat(c.id) }, { menuFor = c }) } }
                }
            }
            MenuHeader("Recents")
            val others = recents.filter { it.id !in pins && vm.folderOf(it.id).isEmpty() }
            if (others.isEmpty() && recents.isEmpty()) PaperEmpty("No chats yet", "Your conversations will appear here.")
            others.take(8).forEach { c -> LongRow(Ic.CHAT, c.title.ifEmpty { "(untitled)" }, false, { loadChat(c.id) }, { menuFor = c }) }
            Row(
                Modifier.fillMaxWidth().padding(horizontal = 12.dp, vertical = 4.dp).clip(RoundedCornerShape(9.dp)).clickable { go(Screen.SEARCH) }.padding(horizontal = 14.dp, vertical = 12.dp),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Text("View all", color = Muted, fontSize = 16.sp, modifier = Modifier.weight(1f))
                Icon(Ic.CHEV_RIGHT, Muted, 20.dp)
            }
        }
        Row(Modifier.align(Alignment.BottomCenter).fillMaxWidth().padding(horizontal = 18.dp, vertical = 16.dp), verticalAlignment = Alignment.CenterVertically) {
            val view = LocalView.current
            Box {
                Box(
                    Modifier.size(56.dp).bounceClick { Feel.tap(view); profile = true }.clip(CircleShape).background(MaterialTheme.colorScheme.surfaceVariant).semantics { contentDescription = "Settings and more"; role = androidx.compose.ui.semantics.Role.Button },
                    contentAlignment = Alignment.Center,
                ) { Icon(Ic.GEAR, MaterialTheme.colorScheme.onBackground, 26.dp) }
                DropdownMenu(expanded = profile, onDismissRequest = { profile = false }) {
                    listOf(
                        Triple(Screen.HOME, Ic.TIMER, "Home and focus"),
                        Triple(Screen.SETTINGS, Ic.PERSON, "Settings"),
                        Triple(Screen.PRIVACY, Ic.SHIELD, "Privacy and security"),
                        Triple(Screen.USAGE, Ic.FILTER, "Usage and context"),
                        Triple(Screen.PROMPTS, Ic.SPARK, "Prompt library"),
                        Triple(Screen.EXPORT, Ic.ARCHIVE, "Zip and export"),
                        Triple(Screen.TIPS, Ic.STAR_OUTLINE, "Tips and shortcuts"),
                        Triple(Screen.ABOUT, Ic.INFO, "About"),
                    ).forEach { (sc, ic, l) ->
                        DropdownMenuItem(
                            text = { Text(l, fontSize = 15.sp) },
                            leadingIcon = { Icon(ic, MaterialTheme.colorScheme.onSurfaceVariant, 20.dp) },
                            onClick = { profile = false; go(sc) },
                        )
                    }
                }
            }
            Spacer(Modifier.weight(1f))
            Box(
                Modifier.size(58.dp).bounceClick { Feel.tap(view); newChat() }.clip(CircleShape).background(MaterialTheme.colorScheme.onBackground).semantics { contentDescription = "New chat"; role = androidx.compose.ui.semantics.Role.Button },
                contentAlignment = Alignment.Center,
            ) { Icon(Ic.EDIT, MaterialTheme.colorScheme.background, 26.dp) }
        }
    }
}

// ---------------------------------------------------------------------------------------------- projects

@Composable
fun NewProjectSheet(vm: MainViewModel, dismiss: () -> Unit, created: () -> Unit) {
    var name by remember { mutableStateOf("") }
    var goal by remember { mutableStateOf("") }
    var tpl by remember { mutableStateOf<Template?>(null) }
    var error by remember { mutableStateOf<String?>(null) }
    androidx.compose.ui.window.Dialog(onDismissRequest = dismiss, properties = androidx.compose.ui.window.DialogProperties(usePlatformDefaultWidth = false, decorFitsSystemWindows = false)) {
        Surface(color = MaterialTheme.colorScheme.background, modifier = Modifier.fillMaxSize()) {
            Column(Modifier.fillMaxSize().imePadding().padding(horizontal = 18.dp)) {
                Row(Modifier.fillMaxWidth().padding(top = 28.dp, bottom = 8.dp), verticalAlignment = Alignment.CenterVertically) {
                    RoundBtn("", Color.Transparent, MaterialTheme.colorScheme.onBackground, size = 44, icon = Ic.CLOSE) { dismiss() }
                    Text("Create a project", fontWeight = FontWeight.Medium, fontSize = 19.sp, textAlign = TextAlign.Center, modifier = Modifier.weight(1f))
                    Spacer(Modifier.width(44.dp))
                }
                Column(Modifier.weight(1f).verticalScroll(rememberScrollState())) {
                    Text("What are you working on?", fontWeight = FontWeight.Medium, fontSize = 17.sp, color = Muted, modifier = Modifier.padding(top = 14.dp, bottom = 8.dp))
                    OutlinedTextField(value = name, onValueChange = { name = it }, singleLine = true, placeholder = { Text("Name your project") }, modifier = Modifier.fillMaxWidth(), shape = RoundedCornerShape(14.dp))
                    Text("What are you trying to achieve?", fontWeight = FontWeight.Medium, fontSize = 17.sp, color = Muted, modifier = Modifier.padding(top = 18.dp, bottom = 8.dp))
                    OutlinedTextField(value = goal, onValueChange = { goal = it }, minLines = 4, maxLines = 8, placeholder = { Text("Describe your project, goals, or subject") }, modifier = Modifier.fillMaxWidth(), shape = RoundedCornerShape(14.dp))
                    Text("Start from a template (optional)", fontWeight = FontWeight.Medium, fontSize = 17.sp, color = Muted, modifier = Modifier.padding(top = 18.dp, bottom = 8.dp))
                    Row(Modifier.horizontalScroll(rememberScrollState()), horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                        Templates.all.forEach { t -> Pill(t.label, on = tpl?.id == t.id) { tpl = if (tpl?.id == t.id) null else t } }
                    }
                    tpl?.let { Text(it.about, fontSize = 13.sp, color = Muted, modifier = Modifier.padding(top = 6.dp)) }
                    Text("The goal is saved as CODEO.md in the project, and the agent reads it every time.", fontSize = 13.sp, color = Muted, modifier = Modifier.padding(top = 12.dp))
                    error?.let { Text(it, color = Bad2, fontSize = 13.sp, modifier = Modifier.padding(top = 6.dp)) }
                }
                Button(
                    enabled = name.isNotBlank(), shape = RoundedCornerShape(50),
                    onClick = {
                        error = vm.createProject(name, goal, tpl)
                        if (error == null) created()
                    },
                    modifier = Modifier.fillMaxWidth().padding(top = 10.dp, bottom = 22.dp).height(56.dp),
                ) { Text("Create project", fontSize = 17.sp) }
            }
        }
    }
}

@Composable
private fun ProjectMenu(vm: MainViewModel, p: MainViewModel.ProjectInfo, archived: Boolean, dismiss: () -> Unit) {
    var mode by remember { mutableStateOf("menu") }
    var name by remember { mutableStateOf(p.name) }
    var error by remember { mutableStateOf<String?>(null) }
    when (mode) {
        "rename" -> AlertDialog(
            onDismissRequest = dismiss, title = { Text("Rename project") },
            text = { Column { OutlinedTextField(value = name, onValueChange = { name = it }, singleLine = true); error?.let { Text(it, color = Bad2, fontSize = 13.sp) } } },
            confirmButton = { TextButton(onClick = { error = vm.renameProject(p.path, name); if (error == null) dismiss() }) { Text("Rename") } },
            dismissButton = { TextButton(onClick = dismiss) { Text("Cancel") } },
        )
        "delete" -> AlertDialog(
            onDismissRequest = dismiss, title = { Text("Delete ${p.name}?") },
            text = { Column { Text("This deletes the folder and every file in it from your phone. It cannot be undone."); error?.let { Text(it, color = Bad2, fontSize = 13.sp) } } },
            confirmButton = { TextButton(onClick = { error = vm.deleteProject(p.path); if (error == null) dismiss() }) { Text("Delete", color = Bad2) } },
            dismissButton = { TextButton(onClick = dismiss) { Text("Cancel") } },
        )
        else -> AlertDialog(
            onDismissRequest = dismiss, title = { Text(p.name) },
            text = {
                Column {
                    TextButton(onClick = { mode = "rename" }) { Text("Rename") }
                    TextButton(onClick = { error = vm.duplicateProject(p.path); if (error == null) dismiss() }) { Text("Duplicate") }
                    TextButton(onClick = { vm.togglePinProject(p.path); dismiss() }) { Text(if (p.pinned) "Unpin" else "Pin") }
                    TextButton(onClick = { vm.toggleArchiveProject(p.path); dismiss() }) { Text(if (archived) "Move back to Yours" else "Archive") }
                    TextButton(onClick = { mode = "delete" }) { Text("Delete", color = Bad2) }
                    error?.let { Text(it, color = Bad2, fontSize = 13.sp) }
                }
            },
            confirmButton = { TextButton(onClick = dismiss) { Text("Close") } },
        )
    }
}

@OptIn(ExperimentalFoundationApi::class)
@Composable
fun ProjectsScreen(vm: MainViewModel, openCode: () -> Unit, openKnowledge: (String) -> Unit, openChat: (String) -> Unit) {
    var query by remember { mutableStateOf("") }
    var archived by remember { mutableStateOf(false) }
    var filter by remember { mutableStateOf(false) }
    var sheet by remember { mutableStateOf(false) }
    var menuFor by remember { mutableStateOf<MainViewModel.ProjectInfo?>(null) }
    var page by remember { mutableStateOf<String?>(null) }
    var error by remember { mutableStateOf<String?>(null) }
    val list = remember(vm.version, archived, query) { vm.projects(archived).filter { it.name.contains(query, true) } }
    val pick = rememberLauncherForActivityResult(ActivityResultContracts.OpenDocumentTree()) { uri ->
        if (uri != null) {
            val p = treeToPath(uri)
            if (p == null) error = "Could not read that folder." else {
                vm.selectProject(p)
                vm.version++
                openCode()
            }
        }
    }
    if (sheet) NewProjectSheet(vm, { sheet = false }) { sheet = false; openCode() }
    menuFor?.let { p -> ProjectMenu(vm, p, archived) { menuFor = null } }
    val open = page
    if (open != null) {
        val info = File(open)
        val goal = remember(open) { runCatching { File(info, "CODEO.md").readText().lines().drop(1).joinToString("\n").trim().take(600) }.getOrDefault("") }
        val chats = remember(open, vm.version) { vm.chatsFor(open) }
        Column(Modifier.fillMaxSize().verticalScroll(rememberScrollState()).padding(horizontal = 18.dp)) {
            BackBtn("Projects") { page = null }
            Text(info.name, fontFamily = SerifFont, fontWeight = FontWeight.SemiBold, fontSize = 28.sp)
            Text(open, fontSize = 12.sp, color = Muted, fontFamily = MonoFont, modifier = Modifier.padding(bottom = 10.dp))
            if (goal.isNotEmpty()) Surface(shape = RoundedCornerShape(10.dp), color = MaterialTheme.colorScheme.surface, border = BorderStroke(1.dp, MaterialTheme.colorScheme.outline), modifier = Modifier.fillMaxWidth()) {
                Text(goal, fontSize = 14.sp, modifier = Modifier.padding(14.dp))
            }
            Row(Modifier.padding(vertical = 12.dp), horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                Button(onClick = { vm.selectProject(open); vm.newChat(); openCode() }) { Text("New chat here") }
                OutlinedButton(onClick = { vm.selectProject(open); vm.openNotes() }) { Text("Edit goal") }
            }
            val knowPick = rememberLauncherForActivityResult(ActivityResultContracts.OpenMultipleDocuments()) { uris -> if (uris.isNotEmpty()) vm.addKnowledge(open, uris) }
            val know = remember(vm.version, open) { vm.knowledgeFiles(open) }
            Text("Knowledge", color = Muted, fontSize = 14.sp, modifier = Modifier.padding(top = 6.dp, bottom = 4.dp))
            Text(
                if (know.isEmpty()) "Add text or code files. Chat with knowledge reads them before answering." else know.joinToString(", "),
                fontSize = 13.sp, color = Muted,
            )
            Row(Modifier.padding(vertical = 8.dp), horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                OutlinedButton(onClick = { knowPick.launch(arrayOf("text/*", "application/json", "application/octet-stream")) }) { Text("Add files") }
                Button(onClick = { vm.selectProject(open); openKnowledge(open) }) { Text("Chat with knowledge") }
            }
            Text("Chats in this project", color = Muted, fontSize = 14.sp, modifier = Modifier.padding(top = 6.dp, bottom = 4.dp))
            if (chats.isEmpty()) Text("No chats yet. Chats you have in Code mode with this project selected show up here.", fontSize = 13.sp, color = Muted)
            chats.forEach { c ->
                Text(c.title.ifEmpty { "(untitled)" }, maxLines = 1, overflow = TextOverflow.Ellipsis, modifier = Modifier.fillMaxWidth().clip(RoundedCornerShape(12.dp)).clickable { vm.selectProject(open); openChat(c.id) }.padding(vertical = 12.dp, horizontal = 6.dp))
            }
        }
        return
    }
    Box(Modifier.fillMaxSize()) {
        Column(Modifier.fillMaxSize().padding(horizontal = 16.dp)) {
            Row(verticalAlignment = Alignment.CenterVertically) {
                OutlinedTextField(
                    value = query, onValueChange = { query = it }, singleLine = true, placeholder = { Text("Search projects") },
                    leadingIcon = { Icon(Ic.SEARCH, MaterialTheme.colorScheme.onSurfaceVariant, 20.dp) },
                    shape = RoundedCornerShape(50), modifier = Modifier.weight(1f),
                )
                Box {
                    RoundBtn("", Color.Transparent, MaterialTheme.colorScheme.onBackground, size = 44, icon = Ic.FILTER) { filter = true }
                    DropdownMenu(expanded = filter, onDismissRequest = { filter = false }) {
                        DropdownMenuItem(
                            text = { Text("Yours", color = if (!archived) Accents.color else MaterialTheme.colorScheme.onSurface) },
                            leadingIcon = { Icon(Ic.PERSON, if (!archived) Accents.color else MaterialTheme.colorScheme.onSurface, 20.dp) },
                            trailingIcon = { if (!archived) Icon(Ic.CHECK, Accents.color, 18.dp) },
                            onClick = { archived = false; filter = false },
                        )
                        DropdownMenuItem(
                            text = { Text("Archived", color = if (archived) Accents.color else MaterialTheme.colorScheme.onSurface) },
                            leadingIcon = { Icon(Ic.ARCHIVE, if (archived) Accents.color else MaterialTheme.colorScheme.onSurface, 20.dp) },
                            trailingIcon = { if (archived) Icon(Ic.CHECK, Accents.color, 18.dp) },
                            onClick = { archived = true; filter = false },
                        )
                    }
                }
            }
            error?.let { Text(it, color = Bad2, fontSize = 13.sp) }
            OutlinedButton(onClick = { pick.launch(null) }, modifier = Modifier.padding(vertical = 4.dp)) { Text("Open an existing folder...") }
            if (list.isEmpty()) Text(
                if (archived) "Nothing archived." else "No projects yet. Tap New project to make one. Each project is a folder on your phone in Codeo/Projects.",
                color = Muted, modifier = Modifier.padding(top = 20.dp),
            )
            LazyColumn(Modifier.fillMaxSize()) {
                items(list.sortedByDescending { it.pinned }, key = { it.path }) { p ->
                    val view = LocalView.current
                    val ordered = list.sortedByDescending { it.pinned }
                    Column(Modifier.staggerIn(ordered.indexOf(p))) {
                    if (p.pinned && p == ordered.first()) Text("Pinned", color = Muted, fontSize = 14.sp, modifier = Modifier.padding(start = 8.dp, top = 8.dp))
                    if (!p.pinned && ordered.first().pinned && p == ordered.first { !it.pinned }) Text("Projects", color = Muted, fontSize = 14.sp, modifier = Modifier.padding(start = 8.dp, top = 14.dp))
                    Column(
                        Modifier.fillMaxWidth().clip(RoundedCornerShape(9.dp))
                            .combinedClickable(onClick = { Feel.tap(view); page = p.path }, onLongClick = { view.performHapticFeedback(HapticFeedbackConstants.LONG_PRESS); menuFor = p })
                            .padding(horizontal = 8.dp, vertical = 14.dp),
                    ) {
                        Row(verticalAlignment = Alignment.CenterVertically) {
                            Text(p.name, fontSize = 22.sp, maxLines = 1, overflow = TextOverflow.Ellipsis, modifier = Modifier.weight(1f, fill = false))
                            if (p.pinned) { Spacer(Modifier.width(8.dp)); Icon(Ic.PIN, MaterialTheme.colorScheme.onSurfaceVariant, 18.dp) }
                            if (p.path == vm.project) Text("  - selected", color = Muted, fontSize = 13.sp)
                        }
                        Text(dateText(p.modified), color = Muted, fontSize = 15.sp)
                    }
                    }
                }
                item { Spacer(Modifier.height(90.dp)) }
            }
        }
        val view = LocalView.current
        Row(
            Modifier.align(Alignment.BottomEnd).padding(18.dp).clip(RoundedCornerShape(50)).background(MaterialTheme.colorScheme.onBackground)
                .clickable { Feel.tap(view); sheet = true }.padding(horizontal = 24.dp, vertical = 16.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) { Icon(Ic.PLUS, MaterialTheme.colorScheme.background, 20.dp); Spacer(Modifier.width(10.dp)); Text("New project", color = MaterialTheme.colorScheme.background, fontSize = 17.sp, fontWeight = FontWeight.Medium) }
    }
}

// ---------------------------------------------------------------------------------------------- artifacts (files Codeo made)

private val webExt = setOf("html", "htm", "css", "js")
private val docExt = setOf("md", "txt", "csv", "json")
private val codeExt = setOf("py", "rs", "kt", "java", "c", "cpp", "h", "go", "ts", "tsx", "lua", "sh", "rb", "php", "swift", "cs")

@Composable
fun GalleryScreen(vm: MainViewModel, openEditor: () -> Unit, openSite: () -> Unit) {
    var filter by remember { mutableStateOf("all") }
    var query by remember { mutableStateOf("") }
    val all = remember(vm.version) {
        val out = ArrayList<File>()
        vm.projects(false).forEach { p -> File(p.path).walkTopDown().maxDepth(4).onEnter { it.name != "node_modules" && it.name != ".git" && it.name != "target" }.filter { it.isFile && it.extension.lowercase() in setOf("html", "htm") }.take(200).forEach { out.add(it) } }
        out.sortedByDescending { it.lastModified() }.take(300)
    }
    val shown = all.filter {
        val e = it.extension.lowercase()
        (filter == "all" || (filter == "web" && e in webExt) || (filter == "code" && e in codeExt) || (filter == "docs" && e in docExt)) && it.name.contains(query, true)
    }
    var searching by remember { mutableStateOf(false) }
    var menu by remember { mutableStateOf(false) }
    val labels = listOf("all" to "HTML pages")
    Box(Modifier.fillMaxSize()) {
        Column(Modifier.fillMaxSize().padding(horizontal = 16.dp)) {
            Row(verticalAlignment = Alignment.CenterVertically) {
                Text(labels.first { it.first == filter }.second, color = Muted, fontSize = 15.sp, modifier = Modifier.weight(1f).padding(start = 6.dp))
                if (labels.size > 1) Box {
                    RoundBtn("filter", Color.Transparent, MaterialTheme.colorScheme.onBackground, size = 44, icon = Ic.FILTER) { menu = true }
                    DropdownMenu(expanded = menu, onDismissRequest = { menu = false }) {
                        labels.forEach { (id, l) ->
                            val on = filter == id
                            DropdownMenuItem(
                                text = { Text(l, color = if (on) Accents.color else MaterialTheme.colorScheme.onSurface) },
                                leadingIcon = { Icon(when (id) { "web" -> Ic.GLOBE; "code" -> Ic.CODE; "docs" -> Ic.FILE; else -> Ic.CUBES }, if (on) Accents.color else MaterialTheme.colorScheme.onSurface, 20.dp) },
                                trailingIcon = { if (on) Icon(Ic.CHECK, Accents.color, 18.dp) },
                                onClick = { filter = id; menu = false },
                            )
                        }
                    }
                }
            }
            if (searching) OutlinedTextField(value = query, onValueChange = { query = it }, singleLine = true, placeholder = { Text("Search files") }, leadingIcon = { Icon(Ic.SEARCH, Muted, 20.dp) }, shape = RoundedCornerShape(50), modifier = Modifier.fillMaxWidth().padding(bottom = 6.dp))
            if (shown.isEmpty()) Text("Web pages Codeo and you make in your projects show up here as live previews, newest first. Ask for a page in Code mode to create one.", color = Muted, modifier = Modifier.padding(top = 16.dp))
            LazyColumn(Modifier.fillMaxSize()) {
                items(shown, key = { it.path }) { f ->
                    val e = f.extension.lowercase()
                    val view = LocalView.current
                    val snippet = remember(f.path) { runCatching { if (f.length() < 200_000) f.readText().take(220) else "" }.getOrDefault("") }
                    Surface(
                        shape = RoundedCornerShape(16.dp), color = MaterialTheme.colorScheme.surface,
                        modifier = Modifier.fillMaxWidth().padding(vertical = 6.dp).staggerIn(shown.indexOf(f)).clip(RoundedCornerShape(16.dp)).clickable {
                            Feel.tap(view)
                            if (e == "html" || e == "htm") { vm.openSite("file://${f.path}"); openSite() } else { vm.editTarget = f; openEditor() }
                        },
                    ) {
                        Row(Modifier.padding(14.dp), verticalAlignment = Alignment.CenterVertically) {
                            Box(Modifier.width(128.dp).height(92.dp).clip(RoundedCornerShape(10.dp)).background(MaterialTheme.colorScheme.background), contentAlignment = Alignment.Center) {
                                if (e == "html" || e == "htm") HtmlThumb(f)
                                else if (snippet.isBlank()) Icon(if (e in webExt) Ic.GLOBE else if (e in docExt) Ic.FILE else Ic.CODE, Muted, 30.dp)
                                else Text(snippet, fontSize = 6.sp, lineHeight = 8.sp, fontFamily = MonoFont, color = Muted, overflow = TextOverflow.Clip, modifier = Modifier.padding(8.dp))
                            }
                            Spacer(Modifier.width(14.dp))
                            Column(Modifier.weight(1f)) {
                                Text(f.name, fontSize = 19.sp, maxLines = 1, overflow = TextOverflow.Ellipsis)
                                Row(verticalAlignment = Alignment.CenterVertically, modifier = Modifier.padding(top = 6.dp)) {
                                    Icon(Ic.LOCK, Muted, 16.dp); Spacer(Modifier.width(6.dp)); Text("Only you", color = Muted, fontSize = 15.sp)
                                }
                                Text("Edited " + dateText(f.lastModified()), color = Muted, fontSize = 15.sp, modifier = Modifier.padding(top = 4.dp))
                            }
                        }
                    }
                }
                item { Spacer(Modifier.height(90.dp)) }
            }
        }
        Box(Modifier.align(Alignment.BottomStart).padding(18.dp)) {
            RoundBtn("", MaterialTheme.colorScheme.surface, MaterialTheme.colorScheme.onSurface, size = 56, bordered = true, icon = Ic.SEARCH) { searching = !searching; if (!searching) query = "" }
        }
    }
}

// ---------------------------------------------------------------------------------------------- settings pieces

@Composable
fun SettingRow(icon: Ic, title: String, value: String? = null, trailing: (@Composable () -> Unit)? = null, onClick: (() -> Unit)? = null) {
    val view = LocalView.current
    Row(
        Modifier.fillMaxWidth().then(if (onClick != null) Modifier.bounceClick { Feel.tap(view); onClick() } else Modifier).padding(horizontal = 16.dp, vertical = 15.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Box(Modifier.width(40.dp)) { Icon(icon, MaterialTheme.colorScheme.onSurface, 24.dp) }
        Column(Modifier.weight(1f)) {
            Text(title, fontSize = 16.sp)
            if (value != null) Text(value, fontSize = 14.sp, color = Muted)
        }
        trailing?.invoke()
    }
}

@Composable
fun SettingGroup(content: @Composable () -> Unit) {
    Surface(shape = RoundedCornerShape(22.dp), color = MaterialTheme.colorScheme.surface, border = androidx.compose.foundation.BorderStroke(1.dp, MaterialTheme.colorScheme.outlineVariant), modifier = Modifier.fillMaxWidth().padding(vertical = 6.dp)) {
        Column { content() }
    }
}

@Composable
private fun Tile(label: String, selected: Boolean, light: Boolean?, onClick: () -> Unit) {
    val bgOuter = when (light) { true -> Color(0xFFF6F3EC); false -> Color(0xFF1C1B19); null -> Color(0xFF1C1B19) }
    val card = when (light) { true -> Color.White; false -> Color(0xFF262522); null -> Color(0xFF262522) }
    Column(horizontalAlignment = Alignment.CenterHorizontally, modifier = Modifier.clickable(onClick = onClick)) {
        Box(
            Modifier.size(width = 98.dp, height = 66.dp).clip(RoundedCornerShape(10.dp)).background(bgOuter)
                .then(if (selected) Modifier.border(2.dp, Accents.color, RoundedCornerShape(10.dp)) else Modifier),
            contentAlignment = Alignment.Center,
        ) {
            Box(Modifier.size(width = 80.dp, height = 48.dp).clip(RoundedCornerShape(10.dp)).background(card)) {
                Box(Modifier.padding(start = 10.dp, top = 11.dp).size(width = 38.dp, height = 4.dp).clip(CircleShape).background(if (light == true) Color(0xFF8C8A82) else Color(0xFFB9B6AC)))
                Box(Modifier.padding(start = 10.dp, top = 19.dp).size(width = 28.dp, height = 4.dp).clip(CircleShape).background(if (light == true) Color(0xFF8C8A82) else Color(0xFFB9B6AC)))
                Box(Modifier.align(Alignment.BottomEnd).padding(6.dp).size(10.dp).clip(CircleShape).background(Accents.color))
            }
        }
        Text(label, fontSize = 14.sp, color = if (selected) Accents.color else Muted, modifier = Modifier.padding(top = 4.dp))
    }
}

@Composable
fun ColorModeTiles(current: String, set: (String) -> Unit) {
    Column(Modifier.padding(16.dp)) {
        Row(Modifier.padding(bottom = 12.dp), verticalAlignment = Alignment.CenterVertically) { Box(Modifier.width(40.dp)) { Icon(Ic.CONTRAST, MaterialTheme.colorScheme.onSurface, 24.dp) }; Text("Color mode", fontSize = 18.sp) }
        Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.SpaceEvenly) {
            Tile("Light", current == "light", true) { set("light") }
            Tile("Dark", current == "dark", false) { set("dark") }
            Tile("System", current == "system", null) { set("system") }
        }
    }
}

@Composable
fun AppSettingsGroup(vm: MainViewModel) {
    var nameDialog by remember { mutableStateOf(false) }
    var tabMenu by remember { mutableStateOf(false) }
    var fontMenu by remember { mutableStateOf(false) }
    var n by remember { mutableStateOf(vm.ui.userName) }
    if (nameDialog) AlertDialog(
        onDismissRequest = { nameDialog = false }, title = { Text("What should I call you?") },
        text = { OutlinedTextField(value = n, onValueChange = { n = it }, singleLine = true) },
        confirmButton = { TextButton(onClick = { vm.setUserName(n); nameDialog = false }) { Text("Save") } },
        dismissButton = { TextButton(onClick = { nameDialog = false }) { Text("Cancel") } },
    )
    SectionTitle("App")
    SettingGroup {
        SettingRow(Ic.VOICE, "Voice and dictation language", if (vm.settings.voiceLang.isBlank()) "Auto" else VoiceLangs.nameOf(vm.settings.voiceLang)) { vm.showVoiceSetup = true }
        SettingRow(Ic.PERSON, "Your name", vm.ui.userName.ifEmpty { "Not set" }) { n = vm.ui.userName; nameDialog = true }
        Box {
            SettingRow(Ic.PHONE, "Default tab", when (vm.ui.defaultTab) { "code" -> "Code"; "last" -> "Last used"; else -> "Chat" }) { tabMenu = true }
            DropdownMenu(expanded = tabMenu, onDismissRequest = { tabMenu = false }) {
                listOf("chat" to "Chat", "code" to "Code", "last" to "Last used").forEach { (id, l) ->
                    DropdownMenuItem(text = { Text(l) }, onClick = { vm.setSecurity { defaultTab = id }; tabMenu = false })
                }
            }
        }
        SettingRow(Ic.VIBRATE, "Haptic feedback", trailing = {
            Switch(checked = vm.ui.haptics, onCheckedChange = { v -> vm.setSecurity { haptics = v }; Feel.on = v })
        })
    }
    SectionTitle("Appearance")
    SettingGroup {
        ColorModeTiles(vm.ui.theme) { vm.setTheme(it) }
    }
    var calm by remember { mutableStateOf(Look.calm) }
    SettingGroup {
        SettingRow(Ic.BOLT, "Battery saver", "Fewer animations: no press bounce, no spinning mark", trailing = { Switch(checked = calm, onCheckedChange = { calm = it; Look.calm = it; vm.settings.calmMotion = it }) }) { calm = !calm; Look.calm = calm; vm.settings.calmMotion = calm }
    }
    SettingGroup {
        Box {
            SettingRow(Ic.FONT, "Font style", when (vm.ui.fontStyle) { "mono" -> "Mono"; "sans" -> "Sans only"; else -> "Editorial (serif headings)" }) { fontMenu = true }
            DropdownMenu(expanded = fontMenu, onDismissRequest = { fontMenu = false }) {
                listOf("default" to "Editorial (serif headings)", "sans" to "Sans only", "mono" to "Mono").forEach { (id, l) ->
                    DropdownMenuItem(text = { Text(l) }, onClick = { vm.setSecurity { fontStyle = id }; Look.style = id; fontMenu = false })
                }
            }
        }
    }
}

// ---------------------------------------------------------------------------------------------- home pieces

@Composable
fun StarterChips(mode: Mode, pick: (String) -> Unit) {
    val items = if (mode == Mode.CODE) listOf(
        "Build a website" to "Build a simple website with a home page, an about page and a contact form. Put the files in the project folder and show me how to open it.",
        "Fix failing tests" to "Run the tests, find out why they fail and fix them.",
        "Add a feature" to "I want to add a feature to this project: ",
        "Explain this project" to "Look through this project and explain what it does and how it is organised.",
    ) else listOf(
        "Learn to code" to "Teach me to code from zero. Ask me what I want to build, then give me the first small lesson and an exercise.",
        "Fix a bug" to "I have a bug. I will paste the code and the error, and you tell me the cause and the fix.",
        "Build a website" to "Help me plan a simple website, then write the HTML, CSS and JavaScript for it.",
        "Explain code" to "Explain this code step by step: ",
        "Write something" to "Help me write: ",
    )
    Column(horizontalAlignment = Alignment.CenterHorizontally, modifier = Modifier.fillMaxWidth().padding(top = 22.dp)) {
        items.chunked(2).forEach { row ->
            Row(horizontalArrangement = Arrangement.spacedBy(8.dp), modifier = Modifier.padding(vertical = 4.dp)) {
                row.forEach { (l, p) -> Pill(l) { pick(p) } }
            }
        }
    }
}

@Composable
fun LimitCard(vm: MainViewModel) {
    val msg = vm.limit ?: return
    Surface(shape = RoundedCornerShape(12.dp), color = MaterialTheme.colorScheme.surfaceVariant, modifier = Modifier.fillMaxWidth().padding(horizontal = 14.dp, vertical = 4.dp)) {
        Column(Modifier.padding(16.dp)) {
            Text("Limit reached", fontWeight = FontWeight.Bold, fontSize = 17.sp)
            Text("Your provider says you have used up its rate limit or quota. Wait a little, or switch to another model.", fontSize = 13.sp, color = Muted, modifier = Modifier.padding(top = 2.dp))
            Text(msg, fontSize = 11.sp, color = Muted, maxLines = 2, overflow = TextOverflow.Ellipsis, fontFamily = MonoFont, modifier = Modifier.padding(top = 4.dp))
            Row(Modifier.padding(top = 10.dp), horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                Button(onClick = { vm.showModels = true }, shape = RoundedCornerShape(50)) { Text("Switch model") }
                TextButton(onClick = { vm.limit = null }) { Text("Dismiss") }
            }
        }
    }
}

// ---------------------------------------------------------------------------------------------- plan and diff cards

@Composable
fun PlanCard(text: String) {
    val rows = text.lines().filter { r -> r.isNotBlank() }
    val done = rows.count { r -> r.startsWith("\u2611") }
    Surface(color = MaterialTheme.colorScheme.surfaceVariant, shape = RoundedCornerShape(10.dp), modifier = Modifier.fillMaxWidth().padding(top = 10.dp)) {
        Column(Modifier.padding(12.dp)) {
            Text("Plan  -  $done of ${rows.size} done", fontWeight = FontWeight.SemiBold, fontSize = 13.sp, color = Muted)
            rows.forEach { r ->
                val ok = r.startsWith("\u2611")
                Row(Modifier.padding(top = 6.dp)) {
                    Box(Modifier.width(26.dp).padding(top = 1.dp)) { Icon(if (ok) Ic.CHECK else Ic.CIRCLE, if (ok) Color(0xFF3F9B6A) else Muted, 18.dp) }
                    Text(
                        r.drop(2), fontSize = 14.sp, color = if (ok) Muted else MaterialTheme.colorScheme.onSurface,
                        textDecoration = if (ok) androidx.compose.ui.text.style.TextDecoration.LineThrough else androidx.compose.ui.text.style.TextDecoration.None,
                    )
                }
            }
        }
    }
}

@Composable
fun DiffCard(text: String, undone: List<String>, onUndo: (String) -> Unit) {
    val lines = text.lines()
    val head = lines.firstOrNull().orEmpty()
    val id = Regex("#(\\d+)$").find(head)?.groupValues?.get(1)
    val title = head.replace(Regex(" #\\d+$"), "")
    val body = lines.drop(1)
    var open by remember(text) { mutableStateOf(false) }
    val long = body.size > 12
    val shown = if (open || !long) body else body.take(12)
    val green = Color(0xFF3F9B6A)
    Surface(color = MaterialTheme.colorScheme.surfaceVariant, shape = RoundedCornerShape(10.dp), modifier = Modifier.fillMaxWidth().padding(top = 8.dp)) {
        Column(Modifier.padding(12.dp)) {
            Row(verticalAlignment = Alignment.CenterVertically) {
                Icon(Ic.FILE, Muted, 16.dp); Spacer(Modifier.width(6.dp)); Text(title, fontWeight = FontWeight.SemiBold, fontSize = 13.sp, maxLines = 2, modifier = Modifier.weight(1f))
                if (id != null) {
                    if (id in undone) Text("Undone", color = Muted, fontSize = 13.sp)
                    else TextButton(onClick = { onUndo(id) }) { Text("Undo", color = Accents.color) }
                }
            }
            shown.forEach { l ->
                Text(
                    l.ifEmpty { " " }, fontFamily = MonoFont, fontSize = 12.sp, maxLines = 3,
                    color = when {
                        l.startsWith("+") -> green
                        l.startsWith("-") -> Bad2
                        l.startsWith("@@") -> Accents.color
                        else -> Muted
                    },
                )
            }
            if (long) Text(if (open) "Show less" else "Show ${body.size - 12} more lines", color = Accents.color, fontSize = 12.sp, modifier = Modifier.clickable { open = !open }.padding(top = 6.dp))
        }
    }
}

@Composable
fun BackBtn(label: String, onClick: () -> Unit) {
    val view = LocalView.current
    Row(
        Modifier.clip(RoundedCornerShape(50)).clickable { Feel.tap(view); onClick() }.padding(horizontal = 10.dp, vertical = 10.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Icon(Ic.BACK, Accents.color, 20.dp)
        Spacer(Modifier.width(8.dp))
        Text(label, color = Accents.color, fontSize = 15.sp)
    }
}


// ---------------------------------------------------------------------------------------------- add to chat sheet

@Composable
private fun SheetRow(ic: Ic, title: String, value: String? = null, enabled: Boolean = true, trailing: (@Composable () -> Unit)? = null, onClick: () -> Unit) {
    val view = LocalView.current
    Row(
        Modifier.fillMaxWidth().padding(top = 10.dp).clip(RoundedCornerShape(20.dp)).background(MaterialTheme.colorScheme.surface)
            .clickable(enabled = enabled) { Feel.tap(view); onClick() }.padding(horizontal = 14.dp, vertical = 12.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Box(Modifier.size(48.dp).clip(CircleShape).background(MaterialTheme.colorScheme.surfaceVariant), contentAlignment = Alignment.Center) {
            Icon(ic, if (enabled) MaterialTheme.colorScheme.onBackground else Muted, 24.dp)
        }
        Column(Modifier.weight(1f).padding(start = 14.dp)) {
            Text(title, fontSize = 17.sp, color = if (enabled) MaterialTheme.colorScheme.onBackground else Muted)
            if (value != null) Text(value, color = Muted, fontSize = 14.sp)
        }
        if (trailing != null) trailing() else if (enabled) Icon(Ic.CHEV_RIGHT, Muted, 20.dp)
    }
}

@OptIn(ExperimentalMaterial3Api::class)
@Composable
private fun SheetFrame(title: String, dismiss: () -> Unit, content: @Composable ColumnScope.() -> Unit) {
    ModalBottomSheet(onDismissRequest = dismiss, containerColor = MaterialTheme.colorScheme.background) {
        Column(Modifier.fillMaxWidth().verticalScroll(rememberScrollState()).padding(horizontal = 16.dp).padding(bottom = 28.dp)) {
            Row(Modifier.fillMaxWidth().padding(bottom = 6.dp), verticalAlignment = Alignment.CenterVertically) {
                RoundBtn("close", Color.Transparent, MaterialTheme.colorScheme.onBackground, size = 44, icon = Ic.CLOSE) { dismiss() }
                Text(title, fontWeight = FontWeight.Medium, fontSize = 19.sp, textAlign = TextAlign.Center, modifier = Modifier.weight(1f))
                Spacer(Modifier.width(44.dp))
            }
            content()
        }
    }
}

/** The + menu: a small rounded popup above the message box. */
@Composable
fun AddSheet(vm: MainViewModel, dismiss: () -> Unit, pickFile: () -> Unit, pickImage: () -> Unit, takePhoto: () -> Unit, openScreen: (Screen) -> Unit) {
    val view = LocalView.current
    var more by remember { mutableStateOf(false) }
    var connectors by remember { mutableStateOf(false) }
    if (more) {
        SheetFrame("More", dismiss) {
            SheetRow(Ic.GLOBE, "Web search", trailing = { Switch(checked = vm.webSearch, onCheckedChange = { vm.toggleWebSearch() }) }) { vm.toggleWebSearch() }
            SheetRow(Ic.SEARCH, "Research", "Several searches, reads sources", trailing = { Switch(checked = vm.research, onCheckedChange = { vm.toggleResearch() }) }) { vm.toggleResearch() }
            SheetRow(Ic.PUZZLE, "Skills", "Playbooks Codeo can use") { dismiss(); SettingsNav.page = "skills"; openScreen(Screen.SETTINGS) }
            SheetRow(Ic.SPARK, "Prompt library", "Ready-made prompts") { dismiss(); openScreen(Screen.PROMPTS) }
            SheetRow(Ic.ARCHIVE, "Zip and export", "Zip a project or save this chat") { dismiss(); openScreen(Screen.EXPORT) }
            SheetRow(Ic.CUBES, "Model", vm.activeModel.substringAfterLast('/')) { dismiss(); vm.showModels = true }
        }
        return
    }
    if (connectors) {
        SheetFrame("Connectors", dismiss) {
            SheetRow(Ic.GLOBE, "Web search", "Look things up while answering", trailing = { Switch(checked = vm.webSearch, onCheckedChange = { vm.toggleWebSearch() }) }) { vm.toggleWebSearch() }
            SheetRow(Ic.PUZZLE, "Search settings", "Search server and sources") { dismiss(); SettingsNav.page = "web"; openScreen(Screen.SETTINGS) }
            SheetRow(Ic.ARCHIVE, "Google Drive", "Encrypted chat backup") { dismiss(); SettingsNav.page = "account"; openScreen(Screen.SETTINGS) }
            SheetRow(Ic.LINK, "GitHub", "Token for private repos, push and pull requests") { dismiss(); SettingsNav.page = "conn"; openScreen(Screen.SETTINGS) }
        }
        return
    }
    val lift = with(androidx.compose.ui.platform.LocalDensity.current) { 96.dp.roundToPx() }
    val inset = with(androidx.compose.ui.platform.LocalDensity.current) { 14.dp.roundToPx() }
    androidx.compose.ui.window.Popup(
        alignment = Alignment.BottomStart,
        offset = androidx.compose.ui.unit.IntOffset(inset, -lift),
        onDismissRequest = dismiss,
        properties = androidx.compose.ui.window.PopupProperties(focusable = true),
    ) {
        Surface(
            shape = RoundedCornerShape(26.dp), color = MaterialTheme.colorScheme.surface, shadowElevation = 10.dp,
            border = BorderStroke(1.dp, MaterialTheme.colorScheme.outline), modifier = Modifier.width(250.dp),
        ) {
            Column(Modifier.padding(vertical = 8.dp)) {
                @Composable
                fun Item(ic: Ic, label: String, act: () -> Unit) {
                    Row(Modifier.fillMaxWidth().bounceClick { Feel.tap(view); act() }.padding(horizontal = 20.dp, vertical = 15.dp), verticalAlignment = Alignment.CenterVertically) {
                        Icon(ic, MaterialTheme.colorScheme.onBackground, 24.dp)
                        Text(label, fontSize = 17.sp, modifier = Modifier.padding(start = 16.dp))
                    }
                }
                Item(Ic.CAMERA, "Camera") { dismiss(); takePhoto() }
                Item(Ic.IMAGE, "Photos") { dismiss(); pickImage() }
                Item(Ic.FILE, "Files") { dismiss(); pickFile() }
                Item(Ic.JAR, "Project") { dismiss(); vm.showProjects = true }
                Box(Modifier.fillMaxWidth().padding(horizontal = 20.dp, vertical = 4.dp).height(1.dp).background(MaterialTheme.colorScheme.outline))
                Item(Ic.PUZZLE, "Connectors") { connectors = true }
                Item(Ic.DOTS, "More") { more = true }
            }
        }
    }
}


// ---------------------------------------------------------------------------------------------- bottom tabs and sheet

/** The slightly lifted surface behind the main screens (the rounded sheet). */
@Composable
fun sheetColor(): Color = androidx.compose.ui.graphics.lerp(MaterialTheme.colorScheme.background, MaterialTheme.colorScheme.onBackground, 0.04f)

/** Four main places, always one tap away. The active one sits in a rounded pill. */
@Composable
fun BottomTabs(screen: Screen, go: (Screen) -> Unit) {
    val view = LocalView.current
    val keyboard = WindowInsets.ime.getBottom(androidx.compose.ui.platform.LocalDensity.current) > 0
    if (keyboard) return
    val tabs = listOf(
        Triple(Ic.CHAT, "Chats", listOf(Screen.CHAT)),
        Triple(Ic.JAR, "Projects", listOf(Screen.PROJECTS)),
        Triple(Ic.CODE, "Code", listOf(Screen.CODE, Screen.FILES, Screen.TERMINAL, Screen.BUILD, Screen.SITE)),
        Triple(Ic.CUBES, "Artifacts", listOf(Screen.GALLERY)),
    )
    val active = tabs.indexOfFirst { screen in it.third }
    androidx.compose.foundation.layout.BoxWithConstraints(Modifier.fillMaxWidth().padding(horizontal = 14.dp, vertical = 8.dp)) {
        val slot = maxWidth / tabs.size
        val pillW = 92.dp
        val x by androidx.compose.animation.core.animateDpAsState(
            if (active >= 0) slot * active + (slot - pillW) / 2 else 0.dp,
            androidx.compose.animation.core.spring(dampingRatio = 0.78f, stiffness = androidx.compose.animation.core.Spring.StiffnessMediumLow), label = "pill",
        )
        if (active >= 0) Box(Modifier.offset(x = x).width(pillW).height(56.dp).clip(RoundedCornerShape(50)).background(Accents.color.copy(alpha = 0.12f)))
        Row(Modifier.fillMaxWidth()) {
            tabs.forEachIndexed { i, (ic, label, group) ->
                val on = i == active
                val tint by androidx.compose.animation.animateColorAsState(if (on) Accents.color else Muted, androidx.compose.animation.core.tween(200), label = "tint")
                Box(
                    Modifier.weight(1f).height(56.dp).clip(RoundedCornerShape(50))
                        .semantics { contentDescription = label; role = androidx.compose.ui.semantics.Role.Tab }
                        .clickable { Feel.tap(view); if (!on) go(group.first()) },
                    contentAlignment = Alignment.Center,
                ) {
                    Column(horizontalAlignment = Alignment.CenterHorizontally) {
                        Icon(ic, tint, 22.dp)
                        Text(label, fontSize = 11.sp, color = tint, fontWeight = if (on) FontWeight.SemiBold else FontWeight.Normal, maxLines = 1, modifier = Modifier.padding(top = 2.dp))
                    }
                }
            }
        }
    }
}


/** A tiny, non-interactive live preview of a local HTML page (scripts off, so it is safe and cheap). */
@Composable
fun HtmlThumb(f: File) {
    androidx.compose.ui.viewinterop.AndroidView(
        modifier = Modifier.fillMaxSize(),
        factory = { c ->
            android.webkit.WebView(c).apply {
                settings.javaScriptEnabled = false
                settings.allowFileAccess = true
                settings.loadWithOverviewMode = true
                settings.useWideViewPort = true
                setBackgroundColor(android.graphics.Color.WHITE)
                setInitialScale(28)
                isVerticalScrollBarEnabled = false
                isHorizontalScrollBarEnabled = false
                setOnTouchListener { _, _ -> true }
                importantForAccessibility = android.view.View.IMPORTANT_FOR_ACCESSIBILITY_NO
                loadUrl("file://" + f.path)
            }
        },
        onRelease = { it.destroy() },
    )
}

/** Slash commands: type "/" in the message box. Each one only fills the box with a ready-made request. */
private data class Slash(val name: String, val hint: String, val text: String)

private val SLASH = listOf(
    Slash("skill", "Use one of your skills", ""),
    Slash("find", "Find text in this chat", "/find "),
    Slash("clone", "Clone a GitHub repository", "Clone this GitHub repository into the project and tell me what is in it: "),
    Slash("commit", "Commit the changes", "Commit my changes with a clear message."),
    Slash("push", "Branch, commit and push", "Create a new branch, commit my changes and push it to GitHub."),
    Slash("pr", "Open a pull request", "Push the current branch and open a pull request that explains the change."),
    Slash("zip", "Zip the project", "Zip the project folder (leave out build and node_modules folders) and export the zip."),
    Slash("unzip", "Unpack an attached archive", "Unzip the attached archive into the project and show me what was inside."),
    Slash("plan", "Plan first, then wait", "Make a short plan first and wait for my OK before changing anything: "),
)

@Composable
fun SlashMenu(text: String, pick: (String) -> Unit) {
    if (!text.startsWith("/") || text.contains('\n')) return
    val ctx = LocalContext.current
    val q = text.drop(1)
    val word = q.substringBefore(' ').lowercase()
    val skillMode = word == "skill" && q.contains(' ')
    val rows: List<Triple<String, String, String>> = if (skillMode) {
        val arg = q.substringAfter(' ').trim().lowercase()
        val store = remember { SkillStore(ctx) }
        remember(arg) { store.all().filter { store.enabled(it.name) && (arg.isEmpty() || it.name.lowercase().contains(arg)) } }
            .take(6).map { Triple("/skill ${it.name}", it.description.take(70), "Use the \"${it.name}\" skill: ") }
    } else {
        SLASH.filter { it.name.startsWith(word) }.take(8).map { s -> Triple("/" + s.name, s.hint, if (s.name == "skill") "/skill " else s.text) }
    }
    if (rows.isEmpty() || (q.contains(' ') && !skillMode)) return
    AppearIn { Surface(shape = RoundedCornerShape(18.dp), color = MaterialTheme.colorScheme.surface, border = androidx.compose.foundation.BorderStroke(1.dp, MaterialTheme.colorScheme.outlineVariant), shadowElevation = 2.dp, modifier = Modifier.fillMaxWidth().padding(horizontal = 12.dp, vertical = 2.dp)) {
        Column(Modifier.padding(vertical = 6.dp)) {
            rows.forEach { (name, hint, fill) ->
                Row(Modifier.fillMaxWidth().clickable { pick(fill) }.padding(horizontal = 16.dp, vertical = 10.dp), verticalAlignment = Alignment.CenterVertically) {
                    Text(name, fontFamily = MonoFont, fontSize = 14.sp, fontWeight = FontWeight.SemiBold, color = Accents.color)
                    Spacer(Modifier.width(12.dp))
                    Text(hint, fontSize = 13.sp, color = Muted, maxLines = 1, overflow = androidx.compose.ui.text.style.TextOverflow.Ellipsis)
                }
            }
        }
    } }
}

/** Search bar for the open chat: type to count matches, the arrows jump between them. */
@Composable
fun FindBar(query: String, count: Int, index: Int, onQuery: (String) -> Unit, onPrev: () -> Unit, onNext: () -> Unit, onClose: () -> Unit) {
    AppearIn { Surface(shape = RoundedCornerShape(22.dp), color = MaterialTheme.colorScheme.surface, border = androidx.compose.foundation.BorderStroke(1.dp, MaterialTheme.colorScheme.outlineVariant), modifier = Modifier.fillMaxWidth().padding(horizontal = 12.dp, vertical = 6.dp)) {
        Row(Modifier.padding(start = 16.dp, end = 4.dp), verticalAlignment = Alignment.CenterVertically) {
            Icon(Ic.SEARCH, MaterialTheme.colorScheme.onSurfaceVariant, 18.dp)
            Box(Modifier.weight(1f).padding(horizontal = 10.dp, vertical = 12.dp)) {
                if (query.isEmpty()) Text("Find in this chat", color = Muted, fontSize = 15.sp)
                androidx.compose.foundation.text.BasicTextField(
                    value = query, onValueChange = onQuery, singleLine = true,
                    textStyle = androidx.compose.ui.text.TextStyle(color = MaterialTheme.colorScheme.onSurface, fontSize = 15.sp, fontFamily = AppFont),
                    cursorBrush = androidx.compose.ui.graphics.SolidColor(Accents.color),
                )
            }
            if (query.isNotEmpty()) Text(if (count == 0) "0" else "${index + 1}/$count", color = Muted, fontSize = 13.sp)
            RoundBtn("previous match", Color.Transparent, MaterialTheme.colorScheme.onBackground, size = 36, icon = Ic.CHEV_UP, enabled = count > 0) { onPrev() }
            RoundBtn("next match", Color.Transparent, MaterialTheme.colorScheme.onBackground, size = 36, icon = Ic.CHEV_DOWN, enabled = count > 0) { onNext() }
            RoundBtn("close search", Color.Transparent, MaterialTheme.colorScheme.onBackground, size = 36, icon = Ic.CLOSE) { onClose() }
        }
    } }
}
