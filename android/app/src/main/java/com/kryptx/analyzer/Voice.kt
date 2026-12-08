package com.kryptx.analyzer

import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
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
    // 0 listening, 1 thinking, 2 speaking
    var phase by remember { mutableStateOf(0) }
    var heard by remember { mutableStateOf("") }
    var round by remember { mutableStateOf(0) }
    var sizeAtSend by remember { mutableStateOf(0) }

    LaunchedEffect(phase, round) {
        if (phase == 0) {
            heard = ""
            dictation.start(
                onPartialText = { p -> heard = p },
                onFinalText = { f ->
                    if (f.isBlank()) round++ else {
                        heard = f
                        sizeAtSend = vm.items.size
                        vm.speakNext = false
                        vm.send(f)
                        phase = 1
                    }
                },
                onFail = { m ->
                    if (m.startsWith("Did not catch")) round++ else { vm.notice = m; close() }
                },
            )
        }
    }
    LaunchedEffect(phase, vm.running) {
        if (phase == 1 && !vm.running) {
            val answer = if (vm.items.size > sizeAtSend) vm.items.lastOrNull { it.kind == Kind.TEXT }?.text.orEmpty() else ""
            if (answer.isBlank()) phase = 0 else { phase = 2; vm.speakThen(answer) { phase = 0 } }
        }
    }
    DisposableEffect(Unit) { onDispose { dictation.stop(); vm.stopSpeaking() } }

    Dialog(onDismissRequest = close, properties = DialogProperties(usePlatformDefaultWidth = false, decorFitsSystemWindows = false)) {
        Box(Modifier.fillMaxSize().background(MaterialTheme.colorScheme.background), contentAlignment = Alignment.Center) {
            Column(horizontalAlignment = Alignment.CenterHorizontally, verticalArrangement = Arrangement.spacedBy(28.dp), modifier = Modifier.padding(32.dp)) {
                Bloom(110.sp, thinking = phase != 0)
                Text(
                    when (phase) { 0 -> "Listening"; 1 -> "Thinking"; else -> "Speaking" },
                    fontSize = 22.sp, fontWeight = androidx.compose.ui.text.font.FontWeight.Medium,
                )
                Text(
                    heard.ifEmpty { if (phase == 0) "Say something" else "" }, fontSize = 16.sp, textAlign = TextAlign.Center,
                    color = MaterialTheme.colorScheme.onSurfaceVariant, maxLines = 4,
                )
                Box(
                    Modifier.size(64.dp).clip(CircleShape).background(MaterialTheme.colorScheme.onBackground).clickable { close() },
                    contentAlignment = Alignment.Center,
                ) { Icon(Ic.CLOSE, MaterialTheme.colorScheme.background, 28.dp) }
            }
        }
    }
}
