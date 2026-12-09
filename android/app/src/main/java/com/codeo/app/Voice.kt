package com.codeo.app

import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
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
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.compose.ui.window.Dialog
import androidx.compose.ui.window.DialogProperties

/** Full-screen voice conversation: listen, send, wait for the answer, read it aloud, listen again. */
@Composable
fun VoiceMode(vm: MainViewModel, dictation: Dictation, close: () -> Unit) {
    // 0 listening, 1 thinking, 2 speaking, 3 paused (muted)
    var phase by remember { mutableStateOf(0) }
    var heard by remember { mutableStateOf("") }
    var reply by remember { mutableStateOf("") }
    var round by remember { mutableStateOf(0) }
    var fails by remember { mutableStateOf(0) }
    var sizeAtSend by remember { mutableStateOf(0) }

    LaunchedEffect(phase, round) {
        if (phase == 0) {
            if (round > 0) kotlinx.coroutines.delay(350)
            heard = ""
            dictation.start(
                onPartialText = { p -> heard = p },
                onFinalText = { f ->
                    if (f.isBlank()) { fails++; if (fails > 8) { vm.notice = "Codeo could not hear you. Check the microphone and speech service."; close() } else round++ } else {
                        fails = 0
                        heard = f
                        reply = ""
                        sizeAtSend = vm.items.size
                        vm.speakNext = false
                        vm.send(f)
                        phase = 1
                    }
                },
                onFail = { m ->
                    if (m.startsWith("Did not catch")) {
                        fails++
                        if (fails > 8) { vm.notice = "Codeo could not hear you. Check the microphone and speech service."; close() } else round++
                    } else { vm.notice = m; close() }
                },
            )
        } else dictation.stop()
    }
    LaunchedEffect(phase, vm.running) {
        if (phase == 1 && !vm.running) {
            val answer = if (vm.items.size > sizeAtSend) vm.items.lastOrNull { it.kind == Kind.TEXT }?.text.orEmpty() else ""
            val err = if (vm.items.size > sizeAtSend) vm.items.lastOrNull { it.kind == Kind.ERROR }?.text.orEmpty() else ""
            if (answer.isBlank()) { if (err.isNotBlank()) { vm.notice = err.take(160); close() } else phase = 0 }
            else { reply = answer; phase = 2; vm.speakThen(answer) { if (phase == 2) phase = 0 } }
        }
    }
    DisposableEffect(Unit) { onDispose { dictation.stop(); vm.stopSpeaking() } }

    val fg = MaterialTheme.colorScheme.onBackground
    Dialog(onDismissRequest = close, properties = DialogProperties(usePlatformDefaultWidth = false, decorFitsSystemWindows = false)) {
        Box(Modifier.fillMaxSize().background(MaterialTheme.colorScheme.background)) {
            Column(Modifier.align(Alignment.Center).padding(horizontal = 28.dp), horizontalAlignment = Alignment.CenterHorizontally, verticalArrangement = Arrangement.spacedBy(22.dp)) {
                Box(Modifier.clip(CircleShape).clickable {
                    // tap the flower: stop talking and listen, or resume when muted
                    if (phase == 2) { vm.stopSpeaking(); phase = 0; round++ } else if (phase == 3) { phase = 0; round++ }
                }.padding(12.dp)) { Bloom(110.sp, thinking = phase == 1 || phase == 2) }
                Text(
                    when (phase) { 0 -> "Listening"; 1 -> "Thinking"; 2 -> "Speaking"; else -> "Muted" },
                    fontSize = 22.sp, fontWeight = androidx.compose.ui.text.font.FontWeight.Medium,
                )
                val caption = if (phase == 2 || phase == 1 && reply.isNotEmpty()) reply else heard.ifEmpty { if (phase == 0) "Say something" else if (phase == 3) "Tap the flower to talk" else "" }
                Text(
                    caption, fontSize = 16.sp, textAlign = TextAlign.Center, color = MaterialTheme.colorScheme.onSurfaceVariant, maxLines = 6,
                    overflow = androidx.compose.ui.text.style.TextOverflow.Ellipsis,
                )
                if (phase == 2) Text("Tap the flower to interrupt", fontSize = 13.sp, color = MaterialTheme.colorScheme.onSurfaceVariant)
            }
            Row(Modifier.align(Alignment.BottomCenter).padding(bottom = 48.dp), horizontalArrangement = Arrangement.spacedBy(28.dp), verticalAlignment = Alignment.CenterVertically) {
                Box(
                    Modifier.size(64.dp).clip(CircleShape).background(MaterialTheme.colorScheme.surface).clickable {
                        if (phase == 3) { phase = 0; round++ } else { vm.stopSpeaking(); phase = 3 }
                    },
                    contentAlignment = Alignment.Center,
                ) { Icon(Ic.MIC, if (phase == 3) MaterialTheme.colorScheme.error else fg, 28.dp) }
                Box(
                    Modifier.size(64.dp).clip(CircleShape).background(fg).clickable { close() },
                    contentAlignment = Alignment.Center,
                ) { Icon(Ic.CLOSE, MaterialTheme.colorScheme.background, 28.dp) }
            }
        }
    }
}
