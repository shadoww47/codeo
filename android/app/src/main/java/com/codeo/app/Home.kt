package com.codeo.app

import android.content.Context
import android.widget.Toast
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Button
import androidx.compose.material3.Checkbox
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableLongStateOf
import androidx.compose.runtime.mutableStateListOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import java.text.SimpleDateFormat
import java.util.Calendar
import java.util.Date
import java.util.Locale
import org.json.JSONArray
import org.json.JSONObject

/** Daily goals, focus minutes and streak. Everything stays on the phone (SharedPreferences). */
class HomeStore(ctx: Context) {
    private val p = ctx.getSharedPreferences("codeo_home", Context.MODE_PRIVATE)

    class Goal(val text: String, var done: Boolean)

    fun day(offset: Int = 0): String {
        val c = Calendar.getInstance(); c.add(Calendar.DAY_OF_YEAR, -offset)
        return SimpleDateFormat("yyyy-MM-dd", Locale.US).format(c.time)
    }

    fun goals(): MutableList<Goal> {
        val out = mutableListOf<Goal>()
        try {
            val a = JSONArray(p.getString("goals", "[]"))
            for (i in 0 until a.length()) { val o = a.getJSONObject(i); out.add(Goal(o.getString("t"), o.optBoolean("d"))) }
        } catch (_: Exception) {}
        if (p.getString("goalsDay", "") != day()) { // new day: unfinished goals carry over, finished ones go
            out.removeAll { it.done }; saveGoals(out)
        }
        return out
    }

    fun saveGoals(g: List<Goal>) {
        val a = JSONArray(); g.take(30).forEach { a.put(JSONObject().put("t", it.text).put("d", it.done)) }
        p.edit().putString("goals", a.toString()).putString("goalsDay", day()).apply()
    }

    private fun stats(): JSONObject = try { JSONObject(p.getString("stats", "{}")) } catch (_: Exception) { JSONObject() }

    fun minutes(offset: Int): Int = stats().optJSONObject(day(offset))?.optInt("m") ?: 0
    fun goalsDone(offset: Int): Int = stats().optJSONObject(day(offset))?.optInt("g") ?: 0

    fun addFocus(min: Int) = bump("m", min)
    fun addGoalDone() = bump("g", 1)

    private fun bump(k: String, n: Int) {
        val s = stats(); val d = s.optJSONObject(day()) ?: JSONObject()
        d.put(k, d.optInt(k) + n); s.put(day(), d)
        val keys = s.keys().asSequence().toList().sorted()
        keys.dropLast(120).forEach { s.remove(it) }
        p.edit().putString("stats", s.toString()).apply()
    }

    fun active(offset: Int) = minutes(offset) > 0 || goalsDone(offset) > 0

    /** Days in a row with focus or a finished goal. Today does not break the streak until it is over. */
    fun streak(): Int {
        var n = 0; var i = if (active(0)) 0 else 1
        while (i < 120 && active(i)) { n++; i++ }
        return n
    }

    // focus timer survives leaving the screen: stored as an end time
    var focusEnd: Long get() = p.getLong("focusEnd", 0L); set(v) { p.edit().putLong("focusEnd", v).apply() }
    var focusMin: Int get() = p.getInt("focusMin", 25); set(v) { p.edit().putInt("focusMin", v).apply() }
}

val QUOTES = listOf(
    "Small steps, taken daily, build large things.", "Make it work, make it right, then make it fast.", "A calm mind finds the bug sooner.",
    "Done is a feature. Ship the small version.", "Progress, not perfection.", "Write the next line. Only the next line.",
    "Rest is part of the work.", "Every expert once stared at a blank file.", "Clear names make clear thinking.",
    "One focused hour beats a distracted day.", "Break the problem until each piece is easy.", "You do not need to feel ready to begin.",
    "Good code is kind to the next reader.", "Take a breath, then read the error again.", "Quiet effort adds up.",
    "Ask a simpler question first.", "Today's small win is tomorrow's foundation.", "Curiosity is the engine. Patience is the fuel.",
)

fun quoteOfDay(): String = QUOTES[(System.currentTimeMillis() / 86_400_000L % QUOTES.size).toInt()]

fun clockText(): String = SimpleDateFormat("EEEE, d MMMM · h:mm a", Locale.getDefault()).format(Date())

/** Live date and time line for the empty chat. Updates every 20 seconds, and stays still in Battery saver. */
@Composable
fun ClockLine(color: androidx.compose.ui.graphics.Color) {
    var t by remember { mutableStateOf(clockText()) }
    LaunchedEffect(Unit) { while (!Look.calm) { kotlinx.coroutines.delay(20_000); t = clockText() } }
    if (!Look.calm) Text(t, color = color, fontSize = 13.sp, modifier = Modifier.padding(top = 2.dp))
}

/** A quote that changes every 14 seconds with a soft fade. */
@Composable
fun RotatingQuote(color: androidx.compose.ui.graphics.Color) {
    var i by remember { mutableStateOf((System.currentTimeMillis() / 1000 % QUOTES.size).toInt()) }
    LaunchedEffect(Unit) { while (!Look.calm) { kotlinx.coroutines.delay(14_000); i = (i + 1) % QUOTES.size } }
    androidx.compose.animation.Crossfade(targetState = i, animationSpec = androidx.compose.animation.core.tween(if (Look.calm) 0 else 400), label = "quote") {
        Text(QUOTES[it], color = color, fontSize = 13.sp, textAlign = androidx.compose.ui.text.style.TextAlign.Center, modifier = Modifier.padding(top = 6.dp, start = 24.dp, end = 24.dp))
    }
}

@Composable
private fun Card(title: String, content: @Composable ColumnScope.() -> Unit) {
    Column(
        Modifier.fillMaxWidth().padding(vertical = 6.dp).clip(RoundedCornerShape(16.dp)).background(MaterialTheme.colorScheme.surfaceVariant).padding(16.dp),
    ) {
        Text(title.uppercase(), fontSize = 11.sp, letterSpacing = 1.2.sp, color = MaterialTheme.colorScheme.onSurfaceVariant)
        Spacer(Modifier.height(8.dp)); content()
    }
}

@Composable
fun HomeScreen(vm: MainViewModel) {
    val ctx = LocalContext.current
    val store = remember { HomeStore(ctx) }
    val goals = remember { mutableStateListOf<HomeStore.Goal>().also { it.addAll(store.goals()) } }
    var draft by remember { mutableStateOf("") }
    var tick by remember { mutableLongStateOf(System.currentTimeMillis()) }
    var statsRev by remember { mutableStateOf(0) }
    var endAt by remember { mutableLongStateOf(store.focusEnd) }
    var minutes by remember { mutableStateOf(store.focusMin) }
    val dim = MaterialTheme.colorScheme.onSurfaceVariant

    LaunchedEffect(endAt) {
        while (endAt > 0L) {
            tick = System.currentTimeMillis()
            if (tick >= endAt) {
                store.addFocus(minutes); endAt = 0L; store.focusEnd = 0L; statsRev++
                Toast.makeText(ctx, "Focus session complete. Take a short break.", Toast.LENGTH_LONG).show()
            }
            kotlinx.coroutines.delay(500)
        }
    }
    val left = if (endAt > 0L) ((endAt - tick) / 1000).coerceAtLeast(0) else minutes * 60L

    Column(Modifier.fillMaxSize().verticalScroll(rememberScrollState()).padding(18.dp)) {
        Text(greeting(vm.ui.userName), fontFamily = SerifFont, fontWeight = FontWeight.SemiBold, fontSize = 28.sp)
        Text(clockText(), color = dim, fontSize = 13.sp)
        Text(quoteOfDay(), color = MaterialTheme.colorScheme.primary, fontSize = 15.sp, modifier = Modifier.padding(top = 8.dp, bottom = 8.dp))

        Card("Today's goals") {
            Row(verticalAlignment = Alignment.CenterVertically) {
                OutlinedTextField(draft, { draft = it.take(140) }, placeholder = { Text("One thing for today") }, singleLine = true, modifier = Modifier.weight(1f))
                Spacer(Modifier.size(8.dp))
                Button(onClick = {
                    val t = draft.trim()
                    if (t.isNotEmpty() && goals.size < 30) { goals.add(HomeStore.Goal(t, false)); store.saveGoals(goals); draft = "" }
                }) { Text("Add") }
            }
            if (goals.isEmpty()) Text("No goals yet.", color = dim, fontSize = 13.sp, modifier = Modifier.padding(top = 8.dp))
            goals.forEachIndexed { i, g ->
                Row(verticalAlignment = Alignment.CenterVertically, modifier = Modifier.fillMaxWidth()) {
                    Checkbox(g.done, { c ->
                        goals[i] = HomeStore.Goal(g.text, c); store.saveGoals(goals)
                        if (c) { store.addGoalDone(); statsRev++ }
                    })
                    Text(g.text, modifier = Modifier.weight(1f), color = if (g.done) dim else MaterialTheme.colorScheme.onBackground)
                    OutlinedButton(onClick = { goals.removeAt(i); store.saveGoals(goals) }) { Text("Remove", fontSize = 12.sp) }
                }
            }
        }

        Card("Focus timer") {
            Text("%02d:%02d".format(left / 60, left % 60), fontFamily = MonoFont, fontSize = 44.sp, modifier = Modifier.align(Alignment.CenterHorizontally))
            Row(Modifier.fillMaxWidth().padding(top = 8.dp), horizontalArrangement = Arrangement.spacedBy(8.dp, Alignment.CenterHorizontally)) {
                if (endAt == 0L) {
                    Button(onClick = { endAt = System.currentTimeMillis() + minutes * 60_000L; store.focusEnd = endAt }) { Text("Start") }
                    listOf(15, 25, 50).forEach { m ->
                        OutlinedButton(onClick = { minutes = m; store.focusMin = m }) { Text("$m min", fontWeight = if (m == minutes) FontWeight.Bold else FontWeight.Normal) }
                    }
                } else {
                    OutlinedButton(onClick = { endAt = 0L; store.focusEnd = 0L }) { Text("Stop") }
                }
            }
        }

        Card("Streak") {
            val s = remember(statsRev) { store.streak() }
            Text(if (s == 1) "1 day" else "$s days", fontFamily = SerifFont, fontSize = 26.sp)
            val vals = remember(statsRev) { (6 downTo 0).map { store.minutes(it) + store.goalsDone(it) * 10 } }
            val max = (vals.maxOrNull() ?: 1).coerceAtLeast(1)
            Row(Modifier.fillMaxWidth().height(70.dp).padding(top = 8.dp), horizontalArrangement = Arrangement.spacedBy(6.dp), verticalAlignment = Alignment.Bottom) {
                vals.forEachIndexed { i, v ->
                    Box(
                        Modifier.weight(1f).height((6 + 58f * v / max).dp).clip(RoundedCornerShape(4.dp))
                            .background(if (i == 6) MaterialTheme.colorScheme.primary else MaterialTheme.colorScheme.outline),
                    )
                }
            }
            val wk = remember(statsRev) { (0..6).sumOf { store.minutes(it) } }
            Text("$wk focus minutes this week", color = dim, fontSize = 12.sp, modifier = Modifier.padding(top = 6.dp))
        }
    }
}
