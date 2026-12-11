package com.codeo.app

import android.Manifest
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.content.Context
import android.content.Intent
import android.content.pm.PackageManager
import android.os.Build
import android.provider.Settings as AndroidSettings
import android.speech.tts.TextToSpeech
import androidx.compose.animation.AnimatedVisibility
import androidx.compose.animation.core.InfiniteRepeatableSpec
import androidx.compose.animation.core.LinearEasing
import androidx.compose.animation.core.MutableTransitionState
import androidx.compose.animation.core.RepeatMode
import androidx.compose.animation.core.StartOffset
import androidx.compose.animation.core.animateFloat
import androidx.compose.animation.core.infiniteRepeatable
import androidx.compose.animation.core.rememberInfiniteTransition
import androidx.compose.animation.core.tween
import androidx.compose.animation.fadeIn
import androidx.compose.animation.slideInVertically
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.Canvas
import androidx.compose.ui.draw.rotate
import androidx.compose.ui.graphics.drawscope.rotate
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.animation.animateContentSize
import androidx.compose.foundation.layout.Box
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.toArgb
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.TextUnit
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import java.io.File
import java.util.Locale

/** The accent colour, chosen in Settings. Compose state, so every screen follows when it changes. */
object Accents {
    val presets = linkedMapOf(
        "Terracotta" to 0xFFD97757, "Blue" to 0xFF4C8DDB, "Green" to 0xFF3F9B6A,
        "Purple" to 0xFF8B6CC7, "Pink" to 0xFFD25C8B, "Slate" to 0xFF6B7280,
    )
    var color by mutableStateOf(Color(0xFFD97757))

    fun set(name: String) {
        color = Color(presets[name] ?: presets.getValue("Terracotta"))
    }
}

val Orange: Color get() = Accents.color

/** False when the phone has animations switched off, so spinners and dots stay still. */
fun motionOn(ctx: Context): Boolean = !Look.calm &&
    try { AndroidSettings.Global.getFloat(ctx.contentResolver, AndroidSettings.Global.ANIMATOR_DURATION_SCALE, 1f) != 0f } catch (e: Exception) { true }

/** The Codeo mark in the app: a rounded flower. While [spinning] it turns slowly; otherwise it is the accent colour. */
@Composable
fun Starburst(size: TextUnit, spinning: Boolean = false, seconds: Int = 10) = Bloom(size, spinning, seconds)

@Composable
fun Bloom(size: TextUnit, thinking: Boolean = false, seconds: Int = 10) {
    val ctx = LocalContext.current
    val on = thinking && remember { motionOn(ctx) }
    val t = rememberInfiniteTransition(label = "bloom")
    val turn by t.animateFloat(0f, 360f, infiniteRepeatable(tween(maxOf(seconds, 4) * 1000, easing = LinearEasing)), label = "turn")
    val dp = with(androidx.compose.ui.platform.LocalDensity.current) { size.toDp() }
    val accent = Orange
    val breathe by t.animateFloat(0.9f, 1.07f, infiniteRepeatable(tween(1300, easing = androidx.compose.animation.core.FastOutSlowInEasing), androidx.compose.animation.core.RepeatMode.Reverse), label = "breathe")
    Canvas(Modifier.size(dp * 1.1f).graphicsLayer { val k = if (on) breathe else 1f; scaleX = k; scaleY = k }.rotate(if (on) turn else 0f)) {
        val w = this.size.width
        val c = androidx.compose.ui.geometry.Offset(w / 2, w / 2)
        for (i in 0 until 8) {
            val col = accent
            rotate(i * 45f, c) {
                drawOval(
                    col.copy(alpha = if (i % 2 == 0) 1f else 0.78f),
                    topLeft = androidx.compose.ui.geometry.Offset(c.x - w * 0.115f, c.y - w * 0.46f),
                    size = androidx.compose.ui.geometry.Size(w * 0.23f, w * 0.34f),
                )
            }
        }
        drawCircle(Color.White.copy(alpha = 0.85f), radius = w * 0.07f, center = c)
    }
}

/** Three dots that pulse one after the other while the agent works. */
@Composable
fun TypingDots() {
    val ctx = LocalContext.current
    val on = remember { motionOn(ctx) }
    val t = rememberInfiniteTransition(label = "dots")
    Row(horizontalArrangement = Arrangement.spacedBy(5.dp), verticalAlignment = Alignment.CenterVertically) {
        for (i in 0..2) {
            val a = if (on) {
                val v by t.animateFloat(0.25f, 1f, InfiniteRepeatableSpec(tween(520), RepeatMode.Reverse, StartOffset(i * 170)), label = "d$i")
                v
            } else 0.6f
            androidx.compose.foundation.layout.Box(Modifier.size(7.dp).alpha(a).clip(CircleShape).background(Orange))
        }
    }
}

/** New messages fade and slide in once; older ones just appear. */
@Composable
fun FadeIn(animate: Boolean, modifier: Modifier = Modifier, content: @Composable () -> Unit) {
    if (!animate || Look.calm) {
        Box(modifier.animateContentSize(androidx.compose.animation.core.spring(stiffness = androidx.compose.animation.core.Spring.StiffnessMediumLow))) { content() }
        return
    }
    val state = remember { MutableTransitionState(false).apply { targetState = true } }
    AnimatedVisibility(visibleState = state, modifier = modifier.animateContentSize(androidx.compose.animation.core.spring(stiffness = androidx.compose.animation.core.Spring.StiffnessMediumLow)), enter = fadeIn(tween(260)) + slideInVertically(androidx.compose.animation.core.spring(dampingRatio = 0.85f, stiffness = androidx.compose.animation.core.Spring.StiffnessLow)) { it / 5 }) { content() }
}

// ---------------------------------------------------------------------------------------------- read aloud

class Speaker(private val ctx: Context) {
    private var tts: TextToSpeech? = null
    @Volatile private var ready = false
    @Volatile private var current = ""
    @Volatile private var lastId = ""
    private val main = android.os.Handler(android.os.Looper.getMainLooper())

    /** True while speech is playing. */
    @Volatile var speaking = false

    /** Called once when everything queued by the latest speak() has finished (never for a speech that was stopped). */
    @Volatile var onDone: (() -> Unit)? = null

    private fun ensure() {
        if (tts != null) return
        tts = TextToSpeech(ctx.applicationContext) { st ->
            ready = st == TextToSpeech.SUCCESS
            if (ready) {
                tts?.language = baseLocale()
                tts?.setOnUtteranceProgressListener(object : android.speech.tts.UtteranceProgressListener() {
                    override fun onStart(utteranceId: String?) { speaking = true }
                    override fun onDone(utteranceId: String?) { finished(utteranceId) }
                    @Deprecated("Deprecated in Java")
                    override fun onError(utteranceId: String?) { finished(utteranceId) }
                })
            }
        }
    }

    private fun baseLocale(): Locale = Settings(ctx).voiceLang.let { if (it.isBlank()) Locale.getDefault() else Locale.forLanguageTag(it) }

    /** Picks the language a piece of text is written in (by script), so a Hindi or Arabic reply is read in that language. */
    private fun localeFor(text: String, base: Locale): Locale {
        val c = IntArray(12)
        for (ch in text) {
            val x = ch.code
            when {
                x in 0x0900..0x097F -> c[0]++
                x in 0x0980..0x09FF -> c[1]++
                x in 0x0A00..0x0A7F -> c[2]++
                x in 0x0A80..0x0AFF -> c[3]++
                x in 0x0B80..0x0BFF -> c[4]++
                x in 0x0C00..0x0C7F -> c[5]++
                x in 0x0C80..0x0CFF -> c[6]++
                x in 0x0D00..0x0D7F -> c[7]++
                x in 0x0600..0x06FF -> c[8]++
                x in 0x0400..0x04FF -> c[9]++
                x in 0x3040..0x30FF -> c[10]++
                x in 0x4E00..0x9FFF || x in 0xAC00..0xD7AF || x in 0x0E00..0x0E7F || x in 0x0590..0x05FF || x in 0x0370..0x03FF -> c[11]++
                else -> {}
            }
        }
        val latin = text.count { it in 'a'..'z' || it in 'A'..'Z' }
        val best = c.indices.maxByOrNull { c[it] } ?: 0
        if (c[best] > 0 && c[best] >= latin / 3) {
            when (best) {
                0 -> return Locale.forLanguageTag("hi-IN")
                1 -> return Locale.forLanguageTag("bn-IN")
                2 -> return Locale.forLanguageTag("pa-IN")
                3 -> return Locale.forLanguageTag("gu-IN")
                4 -> return Locale.forLanguageTag("ta-IN")
                5 -> return Locale.forLanguageTag("te-IN")
                6 -> return Locale.forLanguageTag("kn-IN")
                7 -> return Locale.forLanguageTag("ml-IN")
                8 -> return if (base.language in listOf("ur", "fa", "ar")) base else Locale.forLanguageTag("ar-SA")
                9 -> return if (base.language in listOf("uk", "bg", "sr", "ru")) base else Locale.forLanguageTag("ru-RU")
                10 -> return Locale.forLanguageTag("ja-JP")
                else -> {
                    val t = text.firstOrNull { it.code in 0x4E00..0x9FFF || it.code in 0xAC00..0xD7AF || it.code in 0x0E00..0x0E7F || it.code in 0x0590..0x05FF || it.code in 0x0370..0x03FF }?.code ?: 0
                    return when {
                        t in 0xAC00..0xD7AF -> Locale.forLanguageTag("ko-KR")
                        t in 0x0E00..0x0E7F -> Locale.forLanguageTag("th-TH")
                        t in 0x0590..0x05FF -> Locale.forLanguageTag("he-IL")
                        t in 0x0370..0x03FF -> Locale.forLanguageTag("el-GR")
                        base.language == "zh" -> base
                        else -> Locale.forLanguageTag("zh-CN")
                    }
                }
            }
        }
        // Latin letters: keep the chosen language when it is Latin-script, otherwise read it as English
        val nonLatin = setOf("hi", "bn", "pa", "gu", "ta", "te", "kn", "ml", "mr", "ar", "ur", "fa", "he", "th", "ko", "ja", "zh", "ru", "uk", "el", "yue")
        return if (base.language in nonLatin) Locale.forLanguageTag(if (base.country == "IN") "en-IN" else "en-US") else base
    }

    /** The best installed voice for the language (highest quality first, then the lowest delay). */
    private fun bestVoice(loc: Locale): android.speech.tts.Voice? {
        val t = tts ?: return null
        val all = runCatching { t.voices }.getOrNull() ?: return null
        return all.filter { it.locale.language == loc.language && !it.features.contains("notInstalled") }
            .sortedWith(compareByDescending<android.speech.tts.Voice> { it.locale.country == loc.country }.thenByDescending { it.quality }.thenBy { it.latency })
            .firstOrNull()
    }

    private fun finished(id: String?) {
        // only the last chunk of the current speech ends it; stale callbacks from a stopped speech are ignored
        if (id != null && id == lastId && id.startsWith(current)) {
            speaking = false
            val cb = onDone
            if (cb != null) main.post { cb() }
        }
    }

    /** Text without Markdown marks, split into pieces the speech engine accepts. */
    private fun pieces(text: String): List<String> {
        val clean = text.replace(Regex("```[\\s\\S]*?```"), " code block. ")
            .replace(Regex("\\[([^\\]]+)]\\([^)]*\\)"), "$1")
            .replace(Regex("https?://\\S+"), " link ")
            .replace(Regex("[\\u2190-\\u21FF\\u2300-\\u23FF\\u2600-\\u27BF\\x{1F000}-\\x{1FAFF}]"), "")
            .replace(Regex("^#{1,6}\\s*", RegexOption.MULTILINE), "")
            .replace(Regex("[`*_>|]"), "")
            .replace(Regex("\\s*\\n\\s*"), ". ")
            .replace(Regex("\\.(\\s*\\.)+"), ".")
            .trim()
        val out = ArrayList<String>()
        var rest = clean
        while (rest.isNotEmpty() && out.size < 40) {
            if (rest.length <= 1500) { out.add(rest); break }
            val cut = rest.lastIndexOf(". ", 1500).let { if (it < 300) 1500 else it + 1 }
            out.add(rest.substring(0, cut).trim())
            rest = rest.substring(cut).trim()
        }
        return out.filter { it.isNotBlank() }
    }

    fun speak(text: String) {
        val parts = pieces(text)
        if (parts.isEmpty()) { val cb = onDone; if (cb != null) main.post { cb() }; return }
        ensure()
        val id = "codeo" + System.nanoTime()
        current = id
        // the engine may still be starting: try again shortly
        Thread {
            var n = 0
            while (!ready && n++ < 40) Thread.sleep(150)
            if (!ready) { speaking = false; val cb = onDone; if (cb != null) main.post { cb() }; return@Thread }
            val base = baseLocale()
            tts?.setSpeechRate(Settings(ctx).voiceRate)
            parts.forEachIndexed { i, p ->
                val uid = id + "_" + i
                if (i == parts.lastIndex) lastId = uid
                val loc = localeFor(p, base)
                runCatching {
                    val r = tts?.setLanguage(loc)
                    if (r == TextToSpeech.LANG_MISSING_DATA || r == TextToSpeech.LANG_NOT_SUPPORTED) tts?.setLanguage(base) else bestVoice(loc)?.let { v -> tts?.voice = v }
                }
                tts?.speak(p, if (i == 0) TextToSpeech.QUEUE_FLUSH else TextToSpeech.QUEUE_ADD, null, uid)
            }
        }.start()
    }

    fun stop() {
        current = "stopped" + System.nanoTime()
        speaking = false
        tts?.stop()
    }

    fun shutdown() {
        tts?.shutdown()
        tts = null
        ready = false
    }
}

// ---------------------------------------------------------------------------------------------- notification when done

object Notifier {
    private const val CH = "codeo_answers"

    /** A quiet, Claude-style notification: the chat title on top, the start of the answer below, tap to return. */
    fun done(ctx: Context, title: String, text: String, ok: Boolean = true, paused: Boolean = false) {
        if (Build.VERSION.SDK_INT >= 33 && ctx.checkSelfPermission(Manifest.permission.POST_NOTIFICATIONS) != PackageManager.PERMISSION_GRANTED) return
        val nm = ctx.getSystemService(Context.NOTIFICATION_SERVICE) as NotificationManager
        if (Build.VERSION.SDK_INT >= 26) {
            nm.createNotificationChannel(NotificationChannel(CH, "Answers", NotificationManager.IMPORTANCE_DEFAULT).apply { description = "Tells you when Codeo has finished answering in the background"; setShowBadge(true) })
        }
        val open = PendingIntent.getActivity(
            ctx, 0,
            Intent(ctx, MainActivity::class.java).addFlags(Intent.FLAG_ACTIVITY_SINGLE_TOP or Intent.FLAG_ACTIVITY_CLEAR_TOP),
            PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT,
        )
        val body = if (paused) "Paused at the step limit. Tap Continue to carry on where it stopped." else text.replace(Regex("[`*#>_]"), "").replace(Regex("\\s+"), " ").trim()
        val cont = PendingIntent.getActivity(
            ctx, 1,
            Intent(ctx, MainActivity::class.java).setAction("com.codeo.app.CONTINUE").addFlags(Intent.FLAG_ACTIVITY_SINGLE_TOP or Intent.FLAG_ACTIVITY_CLEAR_TOP),
            PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT,
        )
        val b = androidx.core.app.NotificationCompat.Builder(ctx, CH)
            .setSmallIcon(R.drawable.ic_stat_codeo)
            .setColor(Accents.color.toArgb())
            .setContentTitle(if (paused) "Codeo needs you" else title.ifBlank { "Codeo" }.take(60))
            .setContentText(if (ok || paused) body.take(120) else "Stopped: " + body.take(110))
            .setSubText("Codeo")
            .setStyle(androidx.core.app.NotificationCompat.BigTextStyle().bigText(body.take(700)))
            .setCategory(androidx.core.app.NotificationCompat.CATEGORY_MESSAGE)
            .setOnlyAlertOnce(true)
            .setAutoCancel(true)
            .setContentIntent(open)
        if (paused) b.addAction(0, "Continue", cont)
        nm.notify(7, b.build())
    }
}

// ---------------------------------------------------------------------------------------------- export

object Export {
    /** The chat as Markdown. */
    fun markdown(title: String, lines: List<ChatLine>): String = buildString {
        append("# ").append(title.ifEmpty { "Codeo chat" }).append("\n\n")
        var inQuote = false
        for (l in lines) {
            when (l.k) {
                0 -> append("\n**You:** ").append(l.t).append("\n\n")
                1 -> append(l.t).append("\n")
                2 -> append("\n- `").append(l.t.replace("`", "'")).append("`\n")
                3 -> append("  ```\n  ").append(l.t.replace("\n", "\n  ")).append("\n  ```\n")
                6 -> append("\n> Error: ").append(l.t).append("\n")
                else -> {}
            }
            inQuote = false
        }
    }

    fun share(ctx: Context, title: String, md: String) {
        val i = Intent(Intent.ACTION_SEND).setType("text/plain").putExtra(Intent.EXTRA_SUBJECT, title.ifEmpty { "Codeo chat" }).putExtra(Intent.EXTRA_TEXT, md)
        ctx.startActivity(Intent.createChooser(i, "Share chat").addFlags(Intent.FLAG_ACTIVITY_NEW_TASK))
    }

    /** Saves to Download/Codeo/exports; needs All files access. Returns the path or an error text. */
    fun save(title: String, md: String): String {
        return try {
            val dir = File(android.os.Environment.getExternalStorageDirectory(), "Download/Codeo/exports").apply { mkdirs() }
            val name = title.ifEmpty { "chat" }.replace(Regex("[^A-Za-z0-9 _-]"), "").trim().replace(' ', '-').take(40).ifEmpty { "chat" }
            val f = File(dir, "$name-${System.currentTimeMillis() / 1000}.md")
            f.writeText(md)
            "Saved to ${f.path.removePrefix(android.os.Environment.getExternalStorageDirectory().path + "/")}"
        } catch (e: Exception) {
            "Could not save: ${e.message}"
        }
    }
}

// ---------------------------------------------------------------------------------------------- search chats

private data class Hit(val id: String, val title: String, val snippet: String, val at: Int, val len: Int, val updated: Long)

private fun ago(sec: Long): String {
    val d = System.currentTimeMillis() / 1000 - sec
    return when { d < 90 -> "now"; d < 3600 -> "${d / 60} min"; d < 86400 -> "${d / 3600} h"; d < 86400 * 14 -> "${d / 86400} d"; else -> "${d / 86400 / 7} wk" }
}

@Composable
fun SearchScreen(vm: MainViewModel, open: (String) -> Unit) {
    val ctx = LocalContext.current
    var q by remember { mutableStateOf("") }
    var filter by remember { mutableStateOf("All") }
    var hits by remember { mutableStateOf<List<Hit>>(emptyList()) }
    var busy by remember { mutableStateOf(false) }
    val pins = vm.settings.pinnedChats
    LaunchedEffect(q, filter) {
        val needle = q.trim()
        if (needle.length < 2) {
            hits = emptyList()
            busy = false
            return@LaunchedEffect
        }
        busy = true
        kotlinx.coroutines.delay(280) // wait for the typing to pause: every search decrypts the chats
        hits = withContext(Dispatchers.IO) {
            val store = ChatStore(ctx)
            store.list().filter { m ->
                when (filter) {
                    "All" -> true
                    "Chat" -> m.project.isEmpty()
                    "Code" -> m.project.isNotEmpty()
                    "Pinned" -> m.id in pins
                    else -> vm.folderOf(m.id) == filter
                }
            }.mapNotNull { m ->
                val (title, lines) = store.load(m.id) ?: return@mapNotNull null
                val line = lines.firstOrNull { it.k != 2 && it.k != 3 && it.t.contains(needle, ignoreCase = true) }
                if (line == null && !title.contains(needle, ignoreCase = true)) null
                else {
                    val t = (line?.t ?: title).replace('\n', ' ')
                    val at = t.indexOf(needle, ignoreCase = true).coerceAtLeast(0)
                    val from = (at - 30).coerceAtLeast(0)
                    Hit(m.id, title.ifEmpty { "(untitled)" }, t.substring(from, (at + 90).coerceAtMost(t.length)), at - from, needle.length, m.updated)
                }
            }
        }
        busy = false
    }
    Column(Modifier.fillMaxSize().padding(horizontal = 16.dp)) {
        OutlinedTextField(value = q, onValueChange = { q = it }, singleLine = true, label = { Text("Search all chats") }, leadingIcon = { Icon(Ic.SEARCH, MaterialTheme.colorScheme.onSurfaceVariant, 20.dp) }, modifier = Modifier.fillMaxWidth().padding(top = 6.dp))
        Row(Modifier.horizontalScroll(androidx.compose.foundation.rememberScrollState()).padding(top = 8.dp), horizontalArrangement = Arrangement.spacedBy(6.dp)) {
            (listOf("All", "Chat", "Code", "Pinned") + vm.allFolders()).forEach { f -> Pill(f, on = filter == f) { filter = f } }
        }
        if (q.trim().length < 2) PaperEmpty("Search your chats", "Type two letters or more. Titles and messages are searched on this phone only.")
        else if (hits.isEmpty() && !busy) PaperEmpty("Nothing found", "Try another word, or change the filter above.")
        else if (hits.isNotEmpty()) Text("${hits.size} chat${if (hits.size == 1) "" else "s"}", fontSize = 12.sp, color = MaterialTheme.colorScheme.onSurfaceVariant, modifier = Modifier.padding(top = 10.dp, start = 4.dp))
        LazyColumn(Modifier.fillMaxSize().padding(top = 4.dp)) {
            items(hits, key = { it.id }) { h ->
                Column(Modifier.fillMaxWidth().padding(vertical = 3.dp).clip(RoundedCornerShape(12.dp)).clickable { open(h.id) }.padding(horizontal = 10.dp, vertical = 10.dp)) {
                    Row(verticalAlignment = Alignment.CenterVertically) {
                        Text(h.title, fontWeight = FontWeight.SemiBold, maxLines = 1, overflow = TextOverflow.Ellipsis, modifier = Modifier.weight(1f))
                        Text(ago(h.updated), fontSize = 12.sp, color = MaterialTheme.colorScheme.onSurfaceVariant)
                    }
                    val hi = Accents.color
                    val shown = androidx.compose.ui.text.buildAnnotatedString {
                        append(h.snippet)
                        if (h.len > 0 && h.at in 0..h.snippet.length) addStyle(androidx.compose.ui.text.SpanStyle(color = hi, fontWeight = FontWeight.SemiBold), h.at, (h.at + h.len).coerceAtMost(h.snippet.length))
                    }
                    Text(shown, fontSize = 13.sp, color = MaterialTheme.colorScheme.onSurfaceVariant, maxLines = 2, overflow = TextOverflow.Ellipsis)
                }
            }
        }
    }
}

/** Quiet empty state: the flower mark, a title and one line of help. */
@Composable
fun PaperEmpty(title: String, hint: String = "", modifier: Modifier = Modifier) {
    Column(modifier.fillMaxWidth().padding(vertical = 28.dp, horizontal = 24.dp), horizontalAlignment = Alignment.CenterHorizontally) {
        Bloom(30.sp)
        Text(title, fontFamily = SerifFont, fontSize = 18.sp, modifier = Modifier.padding(top = 10.dp))
        if (hint.isNotEmpty()) Text(hint, fontSize = 13.sp, color = MaterialTheme.colorScheme.onSurfaceVariant, textAlign = androidx.compose.ui.text.style.TextAlign.Center, modifier = Modifier.padding(top = 4.dp))
    }
}
