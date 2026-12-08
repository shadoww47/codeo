package com.kryptx.analyzer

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
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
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
fun motionOn(ctx: Context): Boolean =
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
    Canvas(Modifier.size(dp * 1.1f).rotate(if (on) turn else 0f)) {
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
fun FadeIn(animate: Boolean, content: @Composable () -> Unit) {
    if (!animate) {
        content()
        return
    }
    val state = remember { MutableTransitionState(false).apply { targetState = true } }
    AnimatedVisibility(visibleState = state, enter = fadeIn(tween(240)) + slideInVertically(tween(240)) { it / 6 }) { content() }
}

// ---------------------------------------------------------------------------------------------- read aloud

class Speaker(private val ctx: Context) {
    private var tts: TextToSpeech? = null
    private var ready = false

    /** Called when the current speech has finished (or failed). */
    @Volatile var onDone: (() -> Unit)? = null

    private fun ensure() {
        if (tts != null) return
        tts = TextToSpeech(ctx.applicationContext) { st ->
            ready = st == TextToSpeech.SUCCESS
            if (ready) {
                tts?.language = Locale.getDefault()
                tts?.setOnUtteranceProgressListener(object : android.speech.tts.UtteranceProgressListener() {
                    override fun onStart(utteranceId: String?) {}
                    override fun onDone(utteranceId: String?) { onDone?.invoke() }
                    @Deprecated("Deprecated in Java")
                    override fun onError(utteranceId: String?) { onDone?.invoke() }
                })
            }
        }
    }

    fun speak(text: String) {
        val clean = text.replace(Regex("```[\\s\\S]*?```"), " code block. ").replace(Regex("[`*#>_]"), "").trim().take(3500)
        if (clean.isEmpty()) return
        ensure()
        // the engine may still be starting: try again shortly
        Thread {
            var n = 0
            while (!ready && n++ < 20) Thread.sleep(150)
            if (ready) tts?.speak(clean, TextToSpeech.QUEUE_FLUSH, null, "codeo")
        }.start()
    }

    fun stop() {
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
    private const val CH = "codeo_done"

    fun done(ctx: Context, title: String, text: String) {
        if (Build.VERSION.SDK_INT >= 33 && ctx.checkSelfPermission(Manifest.permission.POST_NOTIFICATIONS) != PackageManager.PERMISSION_GRANTED) return
        val nm = ctx.getSystemService(Context.NOTIFICATION_SERVICE) as NotificationManager
        if (Build.VERSION.SDK_INT >= 26) nm.createNotificationChannel(NotificationChannel(CH, "Finished tasks", NotificationManager.IMPORTANCE_DEFAULT))
        val open = PendingIntent.getActivity(ctx, 0, Intent(ctx, MainActivity::class.java).addFlags(Intent.FLAG_ACTIVITY_SINGLE_TOP), PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT)
        val b = androidx.core.app.NotificationCompat.Builder(ctx, CH)
            .setSmallIcon(android.R.drawable.stat_notify_chat)
            .setContentTitle(title)
            .setContentText(text.take(140))
            .setStyle(androidx.core.app.NotificationCompat.BigTextStyle().bigText(text.take(600)))
            .setAutoCancel(true)
            .setContentIntent(open)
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

private data class Hit(val id: String, val title: String, val snippet: String)

@Composable
fun SearchScreen(vm: MainViewModel, open: (String) -> Unit) {
    val ctx = LocalContext.current
    var q by remember { mutableStateOf("") }
    var hits by remember { mutableStateOf<List<Hit>>(emptyList()) }
    var busy by remember { mutableStateOf(false) }
    LaunchedEffect(q) {
        val needle = q.trim()
        if (needle.length < 2) {
            hits = emptyList()
            return@LaunchedEffect
        }
        busy = true
        hits = withContext(Dispatchers.IO) {
            val store = ChatStore(ctx)
            store.list().mapNotNull { m ->
                val (title, lines) = store.load(m.id) ?: return@mapNotNull null
                val line = lines.firstOrNull { it.t.contains(needle, ignoreCase = true) }
                if (line == null && !title.contains(needle, ignoreCase = true)) null
                else {
                    val t = line?.t ?: title
                    val at = t.indexOf(needle, ignoreCase = true).coerceAtLeast(0)
                    Hit(m.id, title.ifEmpty { "(untitled)" }, t.substring((at - 30).coerceAtLeast(0), (at + 90).coerceAtMost(t.length)).replace('\n', ' '))
                }
            }
        }
        busy = false
    }
    Column(Modifier.fillMaxSize().padding(horizontal = 16.dp)) {
        OutlinedTextField(value = q, onValueChange = { q = it }, singleLine = true, label = { Text("Search all chats") }, modifier = Modifier.fillMaxWidth().padding(top = 6.dp))
        if (q.trim().length >= 2 && hits.isEmpty() && !busy) Text("Nothing found.", color = MaterialTheme.colorScheme.onSurfaceVariant, modifier = Modifier.padding(top = 14.dp))
        LazyColumn(Modifier.fillMaxSize().padding(top = 8.dp)) {
            items(hits, key = { it.id }) { h ->
                Column(Modifier.fillMaxWidth().padding(vertical = 3.dp).clip(RoundedCornerShape(9.dp)).clickable { open(h.id) }.padding(horizontal = 10.dp, vertical = 10.dp)) {
                    Text(h.title, fontWeight = FontWeight.SemiBold, maxLines = 1, overflow = TextOverflow.Ellipsis)
                    Text(h.snippet, fontSize = 13.sp, color = MaterialTheme.colorScheme.onSurfaceVariant, maxLines = 2, overflow = TextOverflow.Ellipsis)
                }
            }
        }
    }
}
