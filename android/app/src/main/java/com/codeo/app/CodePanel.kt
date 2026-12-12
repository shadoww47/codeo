package com.codeo.app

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
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.ModalBottomSheet
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.runtime.mutableStateListOf
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import java.io.File

/** One row of the file tree. */
private data class Node(val file: File, val depth: Int)

private val HIDDEN = setOf(".git", "node_modules", "build", ".gradle", "__pycache__", "target", ".venv", "venv", "dist")

private fun children(dir: File): List<File> =
    (runCatching { dir.listFiles() }.getOrNull() ?: emptyArray())
        .filter { it.name !in HIDDEN }
        .sortedWith(compareBy<File>({ !it.isDirectory }, { it.name.lowercase() }))

/**
 * Code mode panel: the project's files, the changes made in this chat (with Undo) and a live output view.
 * Everything is read from what is already on the phone; nothing is sent anywhere.
 */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun CodePanel(vm: MainViewModel, dismiss: () -> Unit) {
    var tab by remember { mutableStateOf(if (vm.running) 2 else 0) }
    ModalBottomSheet(onDismissRequest = dismiss, containerColor = MaterialTheme.colorScheme.background) {
        Column(Modifier.fillMaxWidth().height(560.dp).padding(horizontal = 16.dp)) {
            Row(horizontalArrangement = Arrangement.spacedBy(8.dp), modifier = Modifier.padding(bottom = 10.dp)) {
                val changes = vm.items.count { it.kind == Kind.DIFF }
                Pill("Files", on = tab == 0, icon = Ic.FOLDER) { tab = 0 }
                Pill(if (changes > 0) "Changes ($changes)" else "Changes", on = tab == 1, icon = Ic.EDIT) { tab = 1 }
                Pill("Output", on = tab == 2, icon = Ic.TERMINAL) { tab = 2 }
                if (!vm.running && vm.project.isNotEmpty()) Pill("Run tests", on = false, icon = Ic.PLAY) {
                    dismiss()
                    vm.send("Run this project's tests (find the right command: look for pytest, npm test, cargo test, go test, make test, gradle test). Report how many passed and failed, show the first failure with its file and line, and fix it only if I ask.")
                }
            }
            Box(Modifier.weight(1f).fillMaxWidth()) {
                when (tab) {
                    0 -> FilesTab(vm)
                    1 -> ChangesTab(vm)
                    else -> OutputTab(vm)
                }
            }
        }
    }
}

@Composable
private fun FilesTab(vm: MainViewModel) {
    val root = remember(vm.project) { if (vm.project.isEmpty()) null else File(vm.project) }
    if (root == null || !root.isDirectory) {
        Text("Pick a project folder first, then its files show here.", color = MaterialTheme.colorScheme.onSurfaceVariant, modifier = Modifier.padding(top = 8.dp))
        return
    }
    val open = remember(root) { mutableStateListOf<String>() }
    var viewing by remember { mutableStateOf<File?>(null) }
    var tick by remember { mutableStateOf(0) }
    val rows = remember(root, tick, open.toList()) {
        val out = ArrayList<Node>()
        fun walk(d: File, depth: Int) {
            for (f in children(d)) {
                out.add(Node(f, depth))
                if (f.isDirectory && f.path in open && out.size < 1500) walk(f, depth + 1)
            }
        }
        walk(root, 0)
        out
    }
    val file = viewing
    if (file != null) { FileViewer(file) { viewing = null }; return }
    if (rows.isEmpty()) { Text("This folder is empty. Ask Codeo to create something.", color = MaterialTheme.colorScheme.onSurfaceVariant); return }
    LazyColumn(Modifier.fillMaxSize()) {
        item {
            Row(verticalAlignment = Alignment.CenterVertically, modifier = Modifier.padding(bottom = 6.dp)) {
                Text(root.name, fontWeight = FontWeight.SemiBold, modifier = Modifier.weight(1f), maxLines = 1, overflow = TextOverflow.Ellipsis)
                Text("Refresh", color = Accents.color, fontSize = 14.sp, modifier = Modifier.clip(RoundedCornerShape(50)).clickable { tick++ }.padding(horizontal = 10.dp, vertical = 6.dp))
            }
        }
        items(rows, key = { it.file.path }) { n ->
            val dir = n.file.isDirectory
            Row(
                Modifier.fillMaxWidth().clip(RoundedCornerShape(10.dp))
                    .clickable { if (dir) { if (n.file.path in open) open.remove(n.file.path) else open.add(n.file.path) } else viewing = n.file }
                    .padding(start = (n.depth * 18).dp, top = 9.dp, bottom = 9.dp),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Icon(if (dir) Ic.FOLDER else Ic.FILE, MaterialTheme.colorScheme.onSurfaceVariant, 20.dp)
                Spacer(Modifier.width(10.dp))
                Text(n.file.name, fontSize = 15.sp, maxLines = 1, overflow = TextOverflow.Ellipsis, modifier = Modifier.weight(1f))
                if (dir) Icon(if (n.file.path in open) Ic.CHEV_DOWN else Ic.CHEV_RIGHT, MaterialTheme.colorScheme.onSurfaceVariant, 18.dp)
                else Text(sizeText(n.file.length()), fontSize = 12.sp, color = MaterialTheme.colorScheme.onSurfaceVariant)
            }
        }
    }
}

private fun sizeText(b: Long): String = when {
    b < 1024 -> "$b B"
    b < 1024 * 1024 -> "${b / 1024} KB"
    else -> "${b / (1024 * 1024)} MB"
}

@Composable
private fun FileViewer(f: File, back: () -> Unit) {
    val ctx = androidx.compose.ui.platform.LocalContext.current
    val text = remember(f) {
        runCatching {
            if (f.length() > 400_000) "(file is larger than 400 KB, open it with another app)"
            else {
                val bytes = f.readBytes()
                if (bytes.take(1024).any { it.toInt() == 0 }) "(binary file)" else String(bytes, Charsets.UTF_8)
            }
        }.getOrElse { "Could not read this file: ${it.message}" }
    }
    val lines = remember(text) { text.lines().take(4000) }
    Column(Modifier.fillMaxSize()) {
        Row(verticalAlignment = Alignment.CenterVertically, modifier = Modifier.padding(bottom = 8.dp)) {
            RoundBtn("back", Color.Transparent, MaterialTheme.colorScheme.onBackground, size = 40, icon = Ic.BACK) { back() }
            Text(f.name, fontWeight = FontWeight.SemiBold, modifier = Modifier.weight(1f), maxLines = 1, overflow = TextOverflow.Ellipsis)
            RoundBtn("copy", Color.Transparent, MaterialTheme.colorScheme.onBackground, size = 40, icon = Ic.COPY) {
                val cm = ctx.getSystemService(android.content.Context.CLIPBOARD_SERVICE) as android.content.ClipboardManager
                cm.setPrimaryClip(android.content.ClipData.newPlainText(f.name, text))
            }
        }
        Surface(shape = RoundedCornerShape(14.dp), color = MaterialTheme.colorScheme.surface, modifier = Modifier.fillMaxSize()) {
            val h = rememberScrollState()
            LazyColumn(Modifier.fillMaxSize().padding(10.dp)) {
                items(lines.size) { i ->
                    Row(Modifier.horizontalScroll(h)) {
                        Text((i + 1).toString().padStart(4), fontFamily = MonoFont, fontSize = 12.sp, color = MaterialTheme.colorScheme.onSurfaceVariant)
                        Spacer(Modifier.width(10.dp))
                        Text(lines[i], fontFamily = MonoFont, fontSize = 12.5.sp, softWrap = false)
                    }
                }
            }
        }
    }
}

@Composable
private fun ChangesTab(vm: MainViewModel) {
    val diffs = vm.items.filter { it.kind == Kind.DIFF }
    if (diffs.isEmpty()) {
        Text("Changes Codeo makes to your files show here, each with an Undo button.", color = MaterialTheme.colorScheme.onSurfaceVariant, modifier = Modifier.padding(top = 8.dp))
        return
    }
    LazyColumn(Modifier.fillMaxSize()) {
        items(diffs.reversed(), key = { it.id }) { d -> DiffCard(d.text, vm.undone) { id -> vm.undo(id) } }
    }
}

@Composable
private fun OutputTab(vm: MainViewModel) {
    val rows = vm.items.filter { it.kind == Kind.STEP || it.kind == Kind.RESULT || it.kind == Kind.ERROR || it.kind == Kind.OK }.takeLast(120)
    val state = rememberLazyListState()
    LaunchedEffect(rows.size, rows.lastOrNull()?.text?.length) { if (rows.isNotEmpty()) state.scrollToItem(rows.lastIndex) }
    if (rows.isEmpty()) {
        Text("Commands and their output appear here while Codeo works.", color = MaterialTheme.colorScheme.onSurfaceVariant, modifier = Modifier.padding(top = 8.dp))
        return
    }
    Surface(shape = RoundedCornerShape(14.dp), color = Color(0xFF16150F), modifier = Modifier.fillMaxSize()) {
        LazyColumn(state = state, modifier = Modifier.fillMaxSize().padding(12.dp)) {
            items(rows, key = { it.id }) { r ->
                val (prefix, color) = when (r.kind) {
                    Kind.STEP -> "$ " to Color(0xFFE8A27C)
                    Kind.ERROR -> "! " to Color(0xFFFF8A80)
                    Kind.OK -> "ok " to Color(0xFF8FD694)
                    else -> "" to Color(0xFFC9C5B8)
                }
                Text(prefix + r.text.take(1500), fontFamily = MonoFont, fontSize = 12.sp, lineHeight = 17.sp, color = color, modifier = Modifier.padding(bottom = if (r.kind == Kind.STEP) 2.dp else 8.dp))
            }
        }
    }
}
