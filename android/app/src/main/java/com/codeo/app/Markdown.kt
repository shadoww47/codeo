package com.codeo.app

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.AnnotatedString
import androidx.compose.ui.text.LinkAnnotation
import androidx.compose.ui.text.SpanStyle
import androidx.compose.ui.text.TextLinkStyles
import androidx.compose.ui.text.buildAnnotatedString
import androidx.compose.ui.text.font.FontStyle
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextDecoration
import androidx.compose.ui.text.withLink
import androidx.compose.ui.text.withStyle
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp

private val inlineRe = Regex("(`[^`]+`|\\*\\*[^*]+\\*\\*|\\*[^*\\s][^*]*\\*|\\[[^\\]]+\\]\\([^)\\s]+\\)|https?://[^\\s)\\]]+)")

/** Bold, italic, inline code and links. */
fun inlineMd(text: String, accent: Color): AnnotatedString = buildAnnotatedString {
    var last = 0
    for (m in inlineRe.findAll(text)) {
        append(text.substring(last, m.range.first))
        val tok = m.value
        when {
            tok.startsWith("`") -> withStyle(SpanStyle(fontFamily = MonoFont, color = accent, fontSize = 13.sp, background = Color(0x22808080))) { append(tok.substring(1, tok.length - 1)) }
            tok.startsWith("**") -> withStyle(SpanStyle(fontWeight = FontWeight.SemiBold)) { append(tok.substring(2, tok.length - 2)) }
            tok.startsWith("*") -> withStyle(SpanStyle(fontStyle = FontStyle.Italic)) { append(tok.substring(1, tok.length - 1)) }
            tok.startsWith("[") -> {
                val label = tok.substringAfter("[").substringBefore("](")
                val url = tok.substringAfter("](").removeSuffix(")")
                withLink(LinkAnnotation.Url(url, TextLinkStyles(SpanStyle(color = accent, textDecoration = TextDecoration.Underline)))) { append(label) }
            }
            else -> withLink(LinkAnnotation.Url(tok, TextLinkStyles(SpanStyle(color = accent, textDecoration = TextDecoration.Underline)))) { append(tok) }
        }
        last = m.range.last + 1
    }
    append(text.substring(last))
}

/** Headings, bullet and numbered lists, quotes, tables and paragraphs, in the app's own sans font. */
@Composable
fun Markdown(text: String, accent: Color) {
    val lines = text.lines()
    val muted = MaterialTheme.colorScheme.onSurfaceVariant
    val line = MaterialTheme.colorScheme.outline
    val serif = androidx.compose.ui.platform.LocalContext.current.let { c: android.content.Context -> remember { Settings(c).serifAnswers } }
    androidx.compose.material3.ProvideTextStyle(androidx.compose.material3.LocalTextStyle.current.merge(androidx.compose.ui.text.TextStyle(fontFamily = if (serif) LoraFont else null))) {
    Column(Modifier.fillMaxWidth().padding(vertical = 3.dp)) {
        var i = 0
        while (i < lines.size) {
            val raw = lines[i]
            val t = raw.trim()
            when {
                t.isEmpty() -> { Spacer(Modifier.height(6.dp)); i++ }
                t.startsWith("#") -> {
                    val level = t.takeWhile { it == '#' }.length.coerceIn(1, 4)
                    val size = when (level) { 1 -> 24.sp; 2 -> 20.sp; 3 -> 18.sp; else -> 16.sp }
                    Text(inlineMd(t.trimStart('#').trim(), accent), fontSize = size, fontWeight = FontWeight.SemiBold, lineHeight = (size.value * 1.3f).sp, modifier = Modifier.padding(top = 10.dp, bottom = 4.dp))
                    i++
                }
                t == "---" || t == "***" -> { Box(Modifier.fillMaxWidth().padding(vertical = 8.dp).height(1.dp).background(line)); i++ }
                t.startsWith("- ") || t.startsWith("* ") || t.startsWith("+ ") -> {
                    val indent = (raw.length - raw.trimStart().length) / 2
                    Row(Modifier.padding(start = (indent * 16).dp, top = 3.dp)) {
                        Box(Modifier.padding(top = 10.dp, end = 12.dp, start = 4.dp).width(5.dp).height(5.dp).clip(RoundedCornerShape(50)).background(MaterialTheme.colorScheme.onBackground))
                        Text(inlineMd(t.drop(2), accent), fontSize = 16.sp, lineHeight = 24.sp)
                    }
                    i++
                }
                Regex("^\\d+[.)] ").containsMatchIn(t) -> {
                    val num = t.substringBefore(' ')
                    Row(Modifier.padding(top = 3.dp)) {
                        Text(num, fontSize = 16.sp, color = muted, modifier = Modifier.width(28.dp))
                        Text(inlineMd(t.substringAfter(' '), accent), fontSize = 16.sp, lineHeight = 24.sp)
                    }
                    i++
                }
                t.startsWith(">") -> {
                    Row(Modifier.padding(vertical = 4.dp).height(androidx.compose.foundation.layout.IntrinsicSize.Min)) {
                        Box(Modifier.width(3.dp).fillMaxHeight().background(line))
                        Text(inlineMd(t.removePrefix(">").trim(), accent), color = muted, fontSize = 16.sp, lineHeight = 24.sp, modifier = Modifier.padding(start = 12.dp))
                    }
                    i++
                }
                t.startsWith("|") -> {
                    val rows = ArrayList<List<String>>()
                    while (i < lines.size && lines[i].trim().startsWith("|")) {
                        val cells = lines[i].trim().trim('|').split("|").map { it.trim() }
                        if (!cells.all { c -> c.isNotEmpty() && c.all { ch -> ch == '-' || ch == ':' } }) rows.add(cells)
                        i++
                    }
                    androidx.compose.foundation.layout.BoxWithConstraints(Modifier.padding(vertical = 6.dp)) {
                        val cols = rows.maxOfOrNull { it.size }?.coerceAtLeast(1) ?: 1
                        // fit the screen when the columns are few; scroll sideways only when they are many
                        val fit = maxWidth / cols
                        val cw = if (fit >= 100.dp) fit else 140.dp
                        val sideways = cw * cols > maxWidth
                        Column(Modifier.clip(RoundedCornerShape(10.dp)).border(1.dp, line, RoundedCornerShape(10.dp)).then(if (sideways) Modifier.horizontalScroll(rememberScrollState()) else Modifier)) {
                            rows.forEachIndexed { r, cells ->
                                Row(Modifier.background(if (r == 0) MaterialTheme.colorScheme.surfaceVariant else Color.Transparent)) {
                                    for (ci in 0 until cols) Text(inlineMd(cells.getOrElse(ci) { "" }, accent), fontSize = 14.sp, fontWeight = if (r == 0) FontWeight.SemiBold else FontWeight.Normal, modifier = Modifier.width(cw).padding(10.dp))
                                }
                            }
                        }
                    }
                }
                else -> {
                    val sb = StringBuilder(t)
                    i++
                    while (i < lines.size && lines[i].isNotBlank() && !Regex("^\\s*([-*+] |\\d+[.)] |#|>|\\|)").containsMatchIn(lines[i])) { sb.append(' ').append(lines[i].trim()); i++ }
                    Text(inlineMd(sb.toString(), accent), fontSize = 16.sp, lineHeight = 25.sp, modifier = Modifier.padding(vertical = 2.dp))
                }
            }
        }
    }
}
}
