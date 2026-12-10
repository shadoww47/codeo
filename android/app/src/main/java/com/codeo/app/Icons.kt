package com.codeo.app

import androidx.compose.foundation.Canvas
import androidx.compose.foundation.layout.size
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Rect
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.StrokeJoin
import androidx.compose.ui.graphics.drawscope.DrawScope
import androidx.compose.ui.graphics.drawscope.Fill
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import kotlin.math.PI
import kotlin.math.cos
import kotlin.math.sin

/** Line icons drawn in code (no emoji, no font symbols), on a 24 x 24 grid. */
enum class Ic {
    MENU, CLOSE, PLUS, SEND, STOP, MIC, VOICE, GHOST, CHAT, FOLDER, CODE, FILE, CUBES, STAR, STAR_OUTLINE, SEARCH,
    CHEV_DOWN, CHEV_UP, CHEV_RIGHT, BACK, UP, CHECK, WARN, SHIELD, CONTRAST, PERSON, PHONE, TERMINAL, INFO, SPARK, GLOBE, DOT, CIRCLE, FONT, VIBRATE, FILTER, CAMERA, IMAGE, LOCK, ARCHIVE, PIN, COPY, REFRESH, SHARE, EDIT, PUZZLE, PLAY, LIKE, DISLIKE, JAR, GEAR, LINK, BOLT, TIMER, DOTS, NONE,
}

@Composable
fun Icon(ic: Ic, tint: Color, size: Dp = 22.dp, modifier: Modifier = Modifier) {
    if (ic == Ic.NONE) return
    Canvas(modifier.size(size)) {
        val s = this.size.width / 24f
        draw(ic, s, tint)
    }
}

private fun DrawScope.draw(ic: Ic, s: Float, c: Color) {
    val st = Stroke(width = 1.9f * s, cap = StrokeCap.Round, join = StrokeJoin.Round)
    fun p(x: Float, y: Float) = Offset(x * s, y * s)
    fun line(x1: Float, y1: Float, x2: Float, y2: Float) = drawLine(c, p(x1, y1), p(x2, y2), strokeWidth = st.width, cap = StrokeCap.Round)
    fun poly(vararg v: Float, close: Boolean = false, fill: Boolean = false) {
        val path = Path()
        for (i in 0 until v.size / 2) if (i == 0) path.moveTo(v[0] * s, v[1] * s) else path.lineTo(v[2 * i] * s, v[2 * i + 1] * s)
        if (close) path.close()
        drawPath(path, c, style = if (fill) Fill else st)
    }
    fun rr(l: Float, t: Float, r: Float, b: Float, rad: Float, fill: Boolean = false) =
        drawRoundRect(c, p(l, t), Size((r - l) * s, (b - t) * s), CornerRadius(rad * s), style = if (fill) Fill else st)
    fun dot(x: Float, y: Float, r: Float) = drawCircle(c, r * s, p(x, y))
    when (ic) {
        Ic.MENU -> { line(4f, 8f, 20f, 8f); line(4f, 15f, 14f, 15f) }
        Ic.CLOSE -> { line(6f, 6f, 18f, 18f); line(18f, 6f, 6f, 18f) }
        Ic.PLUS -> { line(12f, 5f, 12f, 19f); line(5f, 12f, 19f, 12f) }
        Ic.SEND, Ic.UP -> { line(12f, 19f, 12f, 5f); poly(6f, 11f, 12f, 5f, 18f, 11f) }
        Ic.STOP -> rr(6f, 6f, 18f, 18f, 3f, fill = true)
        Ic.MIC -> {
            rr(9f, 3f, 15f, 14f, 3f)
            val a = Path().apply { arcTo(Rect(p(6f, 7f), p(18f, 19f)), 0f, 180f, true) }
            drawPath(a, c, style = st)
            line(12f, 19f, 12f, 22f)
        }
        Ic.VOICE -> {
            line(4f, 10f, 4f, 14f); line(8f, 7f, 8f, 17f); line(12f, 4f, 12f, 20f); line(16f, 8f, 16f, 16f); line(20f, 10f, 20f, 14f)
        }
        Ic.GHOST -> {
            val g = Path().apply {
                moveTo(5f * s, 20f * s); lineTo(5f * s, 11f * s)
                arcTo(Rect(p(5f, 4f), p(19f, 18f)), 180f, 180f, false)
                lineTo(19f * s, 20f * s); lineTo(16.5f * s, 18f * s); lineTo(14f * s, 20f * s); lineTo(11.5f * s, 18f * s); lineTo(9f * s, 20f * s); lineTo(7f * s, 18.2f * s); close()
            }
            drawPath(g, c, style = st)
            dot(9.5f, 11f, 1.2f); dot(14.5f, 11f, 1.2f)
        }
        Ic.CHAT -> { rr(4f, 4f, 20f, 16f, 4f); poly(8f, 16f, 8f, 20.5f, 12.5f, 16f) }
        Ic.FOLDER -> poly(3f, 6f, 9f, 6f, 11f, 8.5f, 21f, 8.5f, 21f, 19f, 3f, 19f, close = true)
        Ic.CODE -> { poly(8f, 7f, 3f, 12f, 8f, 17f); poly(16f, 7f, 21f, 12f, 16f, 17f); line(14f, 5f, 10f, 19f) }
        Ic.FILE -> { poly(6f, 3f, 14f, 3f, 19f, 8f, 19f, 21f, 6f, 21f, close = true); poly(14f, 3f, 14f, 8f, 19f, 8f); line(9f, 13f, 16f, 13f); line(9f, 17f, 14f, 17f) }
        Ic.CUBES -> { rr(4f, 8f, 14f, 20f, 2.5f); rr(10f, 4f, 20f, 15f, 2.5f) }
        Ic.STAR, Ic.STAR_OUTLINE -> {
            val path = Path()
            for (i in 0 until 10) {
                val r = if (i % 2 == 0) 9f else 4f
                val a = -PI / 2 + i * PI / 5
                val x = (12 + r * cos(a)).toFloat() * s
                val y = (12.5 + r * sin(a)).toFloat() * s
                if (i == 0) path.moveTo(x, y) else path.lineTo(x, y)
            }
            path.close()
            drawPath(path, c, style = if (ic == Ic.STAR) Fill else st)
        }
        Ic.SEARCH -> { drawCircle(c, 6f * s, p(11f, 11f), style = st); line(15.5f, 15.5f, 20f, 20f) }
        Ic.CHEV_DOWN -> poly(6f, 9f, 12f, 15f, 18f, 9f)
        Ic.CHEV_UP -> poly(6f, 15f, 12f, 9f, 18f, 15f)
        Ic.CHEV_RIGHT -> poly(9f, 6f, 15f, 12f, 9f, 18f)
        Ic.BACK -> { line(19f, 12f, 5f, 12f); poly(11f, 6f, 5f, 12f, 11f, 18f) }
        Ic.CHECK -> poly(5f, 12.5f, 10f, 17.5f, 19f, 7f)
        Ic.WARN -> { poly(12f, 4f, 21f, 19f, 3f, 19f, close = true); line(12f, 10f, 12f, 14f); dot(12f, 16.6f, 1f) }
        Ic.SHIELD -> poly(12f, 3f, 19f, 6f, 19f, 12f, 12f, 21f, 5f, 12f, 5f, 6f, close = true)
        Ic.CONTRAST -> {
            drawCircle(c, 8f * s, p(12f, 12f), style = st)
            drawArc(c, -90f, 180f, true, p(4f, 4f), Size(16f * s, 16f * s))
        }
        Ic.PERSON -> {
            drawCircle(c, 3.6f * s, p(12f, 8f), style = st)
            val a = Path().apply { arcTo(Rect(p(5f, 14f), p(19f, 28f)), 180f, 180f, true) }
            drawPath(a, c, style = st)
        }
        Ic.PHONE -> { rr(7f, 3f, 17f, 21f, 2.5f); line(11f, 18f, 13f, 18f) }
        Ic.VIBRATE -> { rr(8f, 4f, 16f, 20f, 2f); line(4f, 9f, 4f, 15f); line(20f, 9f, 20f, 15f) }
        Ic.TERMINAL -> { rr(3f, 5f, 21f, 19f, 3f); poly(7f, 10f, 10f, 12f, 7f, 14f); line(12f, 15f, 16f, 15f) }
        Ic.INFO -> { drawCircle(c, 9f * s, p(12f, 12f), style = st); line(12f, 11f, 12f, 16f); dot(12f, 8f, 1f) }
        Ic.SPARK -> {
            val sp = Path().apply {
                moveTo(12f * s, 3f * s); quadraticBezierTo(12f * s, 12f * s, 21f * s, 12f * s); quadraticBezierTo(12f * s, 12f * s, 12f * s, 21f * s)
                quadraticBezierTo(12f * s, 12f * s, 3f * s, 12f * s); quadraticBezierTo(12f * s, 12f * s, 12f * s, 3f * s); close()
            }
            drawPath(sp, c, style = st)
        }
        Ic.GLOBE -> { drawCircle(c, 9f * s, p(12f, 12f), style = st); line(3f, 12f, 21f, 12f); drawOval(c, p(8f, 3f), Size(8f * s, 18f * s), style = st) }
        Ic.DOT -> dot(12f, 12f, 3f)
        Ic.CIRCLE -> drawCircle(c, 7f * s, p(12f, 12f), style = st)
        Ic.FONT -> { line(5f, 6f, 19f, 6f); line(12f, 6f, 12f, 19f); line(9f, 19f, 15f, 19f) }
        Ic.FILTER -> { line(4f, 7f, 20f, 7f); line(7f, 12f, 17f, 12f); line(10f, 17f, 14f, 17f) }
        Ic.CAMERA -> { rr(3f, 7f, 21f, 19f, 3f); drawCircle(c, 3.5f * s, p(12f, 13f), style = st); line(8f, 7f, 9.5f, 4.5f); line(9.5f, 4.5f, 14.5f, 4.5f); line(14.5f, 4.5f, 16f, 7f) }
        Ic.IMAGE -> { rr(4f, 4f, 20f, 20f, 3f); dot(9f, 9f, 1.4f); poly(5f, 18f, 10f, 13f, 14f, 17f, 16f, 15f, 19.5f, 18.5f) }
        Ic.LOCK -> { rr(5f, 10f, 19f, 20f, 3f); val a = Path().apply { arcTo(Rect(p(8f, 4f), p(16f, 14f)), 180f, 180f, true) }; drawPath(a, c, style = st) }
        Ic.ARCHIVE -> { rr(4f, 4f, 20f, 9f, 2f); poly(5f, 9f, 5f, 19f, 19f, 19f, 19f, 9f); line(10f, 13f, 14f, 13f) }
        Ic.PIN -> { poly(9f, 4f, 15f, 4f, 14f, 11f, 17f, 14f, 7f, 14f, 10f, 11f, close = true); line(12f, 14f, 12f, 21f) }
        Ic.COPY -> { rr(9f, 9f, 20f, 20f, 3f); poly(5f, 15f, 5f, 5f, 15f, 5f) }
        Ic.REFRESH -> { drawArc(c, 30f, 280f, false, p(5f, 5f), Size(14f * s, 14f * s), style = st); poly(12.5f, 4.5f, 16.5f, 6.5f, 17.8f, 10.5f) }
        Ic.SHARE -> { dot(18f, 5.5f, 2.4f); dot(6f, 12f, 2.4f); dot(18f, 18.5f, 2.4f); line(8f, 11f, 16f, 6.7f); line(8f, 13f, 16f, 17.3f) }
        Ic.EDIT -> { poly(5f, 19f, 6f, 14.5f, 15.5f, 5f, 19f, 8.5f, 9.5f, 18f, close = true); line(13.5f, 7f, 17f, 10.5f) }
        Ic.PUZZLE -> { rr(4f, 4f, 11f, 11f, 2f); rr(13f, 4f, 20f, 11f, 2f); rr(4f, 13f, 11f, 20f, 2f); rr(13f, 13f, 20f, 20f, 2f) }
        Ic.PLAY -> poly(8f, 5f, 19f, 12f, 8f, 19f, close = true)
        Ic.LIKE -> { rr(3.5f, 11f, 7.5f, 20f, 1.5f); poly(7.5f, 11f, 11.5f, 4f, 14f, 4f, 14f, 9f, 19.5f, 9f, 18.5f, 19.5f, 7.5f, 19.5f) }
        Ic.DISLIKE -> { rr(3.5f, 4f, 7.5f, 13f, 1.5f); poly(7.5f, 13f, 11.5f, 20f, 14f, 20f, 14f, 15f, 19.5f, 15f, 18.5f, 4.5f, 7.5f, 4.5f) }
        Ic.JAR -> { line(7f, 4f, 17f, 4f); line(6f, 8f, 18f, 8f); poly(5f, 11f, 19f, 11f, 17.5f, 20f, 6.5f, 20f, close = true) }
        Ic.GEAR -> {
            drawCircle(c, 3f * s, p(12f, 12f), style = st)
            drawCircle(c, 7f * s, p(12f, 12f), style = st)
            for (i in 0 until 8) {
                val a = i * PI / 4
                line((12 + 7f * cos(a)).toFloat(), (12 + 7f * sin(a)).toFloat(), (12 + 9.6f * cos(a)).toFloat(), (12 + 9.6f * sin(a)).toFloat())
            }
        }
        Ic.LINK -> { rr(3f, 9f, 13f, 15f, 3f); rr(11f, 9f, 21f, 15f, 3f) }
        Ic.BOLT -> poly(13f, 3f, 5f, 13.5f, 11f, 13.5f, 10f, 21f, 19f, 9.5f, 13f, 9.5f, close = true)
        Ic.TIMER -> { drawCircle(c, 7.5f * s, p(12f, 13.5f), style = st); line(10f, 3.5f, 14f, 3.5f); line(12f, 13.5f, 14.8f, 10.8f) }
        Ic.DOTS -> { dot(5f, 12f, 1.6f); dot(12f, 12f, 1.6f); dot(19f, 12f, 1.6f) }
        Ic.NONE -> {}
    }
}
