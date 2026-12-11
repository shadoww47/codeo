package com.codeo.app

import androidx.compose.foundation.background
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.material3.Surface
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.Spacer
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
            if (round > 0) kotlinx.coroutines.delay(700)
            heard = ""
            dictation.language = vm.settings.voiceLang
            dictation.alsoLanguages = VoiceLangs.mixFor(vm.settings.voiceLang)
            dictation.start(
                onPartialText = { p -> heard = p },
                onFinalText = { f ->
                    if (f.isBlank()) { fails++; if (fails >= 3) { fails = 0; heard = "Paused. Tap the flower to talk."; phase = 3 } else round++ } else {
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
                        if (fails >= 3) { fails = 0; heard = "Paused. Tap the flower to talk."; phase = 3 } else round++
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


object VoiceLangs {
    val all = listOf(
        "" to "Auto (phone language)", "en-GB" to "English (United Kingdom)", "en-US" to "English (United States)", "en-IN" to "English (India)",
        "en-AU" to "English (Australia)", "hi-IN" to "Hindi", "bn-IN" to "Bengali", "ta-IN" to "Tamil", "te-IN" to "Telugu", "mr-IN" to "Marathi",
        "gu-IN" to "Gujarati", "kn-IN" to "Kannada", "ml-IN" to "Malayalam", "pa-IN" to "Punjabi", "ur-PK" to "Urdu",
        "es-ES" to "Spanish (Spain)", "es-MX" to "Spanish (Mexico)", "fr-FR" to "French", "de-DE" to "German", "it-IT" to "Italian",
        "pt-BR" to "Portuguese (Brazil)", "pt-PT" to "Portuguese (Portugal)", "nl-NL" to "Dutch", "sv-SE" to "Swedish", "pl-PL" to "Polish",
        "tr-TR" to "Turkish", "ru-RU" to "Russian", "uk-UA" to "Ukrainian", "el-GR" to "Greek", "he-IL" to "Hebrew", "ar-SA" to "Arabic",
        "fa-IR" to "Persian", "id-ID" to "Indonesian", "ms-MY" to "Malay", "vi-VN" to "Vietnamese", "th-TH" to "Thai", "fil-PH" to "Filipino",
        "ja-JP" to "Japanese", "ko-KR" to "Korean", "zh-CN" to "Chinese (Mandarin)", "zh-TW" to "Chinese (Taiwan)", "yue-HK" to "Cantonese", "sw-KE" to "Swahili",
    )
    fun nameOf(tag: String) = all.firstOrNull { it.first == tag }?.second ?: tag

    /** Extra languages offered to the recogniser so that mixed speech (Hindi + English and so on) is understood. */
    fun mixFor(tag: String): List<String> {
        val lang = tag.substringBefore('-').ifBlank { java.util.Locale.getDefault().language }
        return when {
            lang == "en" -> listOf("hi-IN")
            lang in listOf("hi", "bn", "ta", "te", "mr", "gu", "kn", "ml", "pa", "ur") -> listOf("en-IN")
            else -> listOf("en-US")
        }
    }
}

/** First-use sheet (also reachable from Settings): pick the languages for dictation and for voice mode. */
@OptIn(androidx.compose.material3.ExperimentalMaterial3Api::class)
@Composable
fun VoiceSetupSheet(vm: MainViewModel) {
    var dict by remember { mutableStateOf(vm.settings.dictLang) }
    var voice by remember { mutableStateOf(vm.settings.voiceLang) }
    var rate by remember { mutableStateOf(vm.settings.voiceRate) }
    val close = { vm.showVoiceSetup = false }
    androidx.compose.material3.ModalBottomSheet(onDismissRequest = { close() }, containerColor = MaterialTheme.colorScheme.background) {
        Column(Modifier.fillMaxWidth().padding(horizontal = 20.dp).padding(bottom = 24.dp)) {
            Text("Talk to Codeo with your voice.", fontWeight = FontWeight.SemiBold, fontSize = 26.sp, lineHeight = 32.sp, modifier = Modifier.padding(bottom = 18.dp))
            listOf(Ic.GLOBE to "Choose a language to speak in", Ic.TIMER to "Speak as long as you need", Ic.BOLT to "Chat more quickly and naturally").forEach { (ic, t) ->
                Row(Modifier.padding(vertical = 9.dp), verticalAlignment = Alignment.CenterVertically) {
                    Icon(ic, MaterialTheme.colorScheme.onSurfaceVariant, 26.dp)
                    Text(t, fontSize = 16.sp, fontWeight = FontWeight.Medium, modifier = Modifier.padding(start = 16.dp))
                }
            }
            Spacer(Modifier.height(14.dp))
            @Composable
            fun Picker(label: String, value: String, set: (String) -> Unit) {
                var open by remember { mutableStateOf(false) }
                Box(Modifier.padding(bottom = 10.dp)) {
                    Surface(shape = RoundedCornerShape(16.dp), color = MaterialTheme.colorScheme.surface, border = androidx.compose.foundation.BorderStroke(1.dp, MaterialTheme.colorScheme.outline), modifier = Modifier.fillMaxWidth().clickable { open = true }) {
                        Row(Modifier.padding(horizontal = 16.dp, vertical = 12.dp), verticalAlignment = Alignment.CenterVertically) {
                            Column(Modifier.weight(1f)) {
                                Text(label, fontSize = 13.sp, color = MaterialTheme.colorScheme.onSurfaceVariant)
                                Text(VoiceLangs.nameOf(value), fontSize = 17.sp)
                            }
                            Icon(Ic.CHEV_DOWN, MaterialTheme.colorScheme.onSurfaceVariant, 22.dp)
                        }
                    }
                    androidx.compose.material3.DropdownMenu(expanded = open, onDismissRequest = { open = false }) {
                        VoiceLangs.all.forEach { (tag, name) -> androidx.compose.material3.DropdownMenuItem(text = { Text(name) }, onClick = { set(tag); open = false }) }
                    }
                }
            }
            Picker("Dictation language", dict) { dict = it }
            Picker("Voice mode language", voice) { voice = it }
            Text("Reply speed", fontSize = 13.sp, color = MaterialTheme.colorScheme.onSurfaceVariant, modifier = Modifier.padding(top = 4.dp, bottom = 6.dp))
            Row(horizontalArrangement = Arrangement.spacedBy(8.dp), modifier = Modifier.padding(bottom = 10.dp)) {
                listOf(0.85f to "Slow", 1.0f to "Normal", 1.2f to "Fast", 1.45f to "Faster").forEach { (v, n) -> Pill(n, on = rate == v) { rate = v } }
            }
            Spacer(Modifier.height(8.dp))
            Box(
                Modifier.fillMaxWidth().clip(RoundedCornerShape(50)).background(MaterialTheme.colorScheme.onBackground).clickable {
                    vm.settings.dictLang = dict
                    vm.settings.voiceLang = voice
                    vm.settings.voiceRate = rate
                    vm.settings.voiceSetupDone = true
                    close()
                }.padding(vertical = 16.dp),
                contentAlignment = Alignment.Center,
            ) { Text("Continue", color = MaterialTheme.colorScheme.background, fontSize = 17.sp, fontWeight = FontWeight.SemiBold) }
        }
    }
}
