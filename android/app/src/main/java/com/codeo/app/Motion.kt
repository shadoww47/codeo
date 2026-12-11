package com.codeo.app

import androidx.compose.animation.AnimatedContentTransitionScope
import androidx.compose.animation.ContentTransform
import androidx.compose.animation.core.Animatable
import androidx.compose.animation.core.LinearEasing
import androidx.compose.animation.core.RepeatMode
import androidx.compose.animation.core.Spring
import androidx.compose.animation.core.infiniteRepeatable
import androidx.compose.animation.core.rememberInfiniteTransition
import androidx.compose.animation.core.spring
import androidx.compose.animation.core.tween
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.animation.slideInHorizontally
import androidx.compose.animation.slideInVertically
import androidx.compose.animation.slideOutHorizontally
import androidx.compose.animation.togetherWith
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.remember
import androidx.compose.ui.Modifier
import androidx.compose.ui.composed
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.unit.TextUnit
import androidx.compose.ui.unit.dp
import androidx.compose.animation.core.animateFloat
import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.foundation.clickable
import androidx.compose.foundation.interaction.collectIsPressedAsState
import androidx.compose.ui.unit.sp

/** Motion helpers. Everything respects the phone's "Remove animations" setting. */

private fun tabIndex(s: Screen): Int = when (s) {
    Screen.CHAT -> 0
    Screen.PROJECTS -> 1
    Screen.CODE, Screen.FILES, Screen.TERMINAL, Screen.BUILD, Screen.SITE -> 2
    Screen.GALLERY -> 3
    else -> -1
}

/** Between tabs the page slides sideways a little while it fades; a detail screen rises into place. */
fun AnimatedContentTransitionScope<Screen>.screenTransition(on: Boolean): ContentTransform {
    if (!on) return fadeIn(tween(0)) togetherWith fadeOut(tween(0))
    val a = tabIndex(initialState)
    val b = tabIndex(targetState)
    return if (a >= 0 && b >= 0 && a != b) {
        val d = if (b > a) 1 else -1
        (fadeIn(tween(240, 60)) + slideInHorizontally(spring(stiffness = Spring.StiffnessMediumLow)) { d * it / 9 }) togetherWith
            (fadeOut(tween(110)) + slideOutHorizontally(tween(220)) { -d * it / 9 })
    } else if (b == -1) {
        (fadeIn(tween(240, 40)) + slideInVertically(spring(stiffness = Spring.StiffnessMediumLow)) { it / 12 }) togetherWith fadeOut(tween(120))
    } else {
        fadeIn(tween(200)) togetherWith fadeOut(tween(120))
    }
}

/** Items of a list ease in one after another the first time they appear. */
fun Modifier.staggerIn(index: Int): Modifier = composed {
    val ctx = LocalContext.current
    val on = remember { motionOn(ctx) }
    if (!on) return@composed this
    val p = remember { Animatable(0f) }
    LaunchedEffect(Unit) {
        kotlinx.coroutines.delay((index.coerceAtMost(8) * 40).toLong())
        p.animateTo(1f, spring(dampingRatio = 0.8f, stiffness = Spring.StiffnessLow))
    }
    this.graphicsLayer { alpha = p.value; translationY = (1f - p.value) * 24.dp.toPx() }
}

/** Text with a soft highlight sweeping across it: used for "Thinking". [active] false = plain static text. */
@Composable
fun ShimmerText(text: String, base: Color, highlight: Color, size: TextUnit = 13.sp, active: Boolean = true) {
    val ctx = LocalContext.current
    val on = active && remember { motionOn(ctx) }
    if (!on) {
        Text(text, color = base, fontSize = size)
        return
    }
    val t = rememberInfiniteTransition(label = "shimmer")
    val x by t.animateFloat(-120f, 320f, infiniteRepeatable(tween(1600, easing = LinearEasing), RepeatMode.Restart), label = "x")
    Text(
        text, fontSize = size,
        style = TextStyle(brush = Brush.linearGradient(listOf(base, highlight, base), start = Offset(x, 0f), end = Offset(x + 140f, 0f)), fontSize = size),
    )
}

/** Press feedback: the element springs down a little while pressed and back up on release. */
fun Modifier.bounceClick(enabled: Boolean = true, onClick: () -> Unit): Modifier = composed {
    val src = remember { androidx.compose.foundation.interaction.MutableInteractionSource() }
    val pressed by src.collectIsPressedAsState()
    val sc by animateFloatAsState(if (pressed && !Look.calm) 0.97f else 1f, spring(dampingRatio = 0.5f, stiffness = 600f), label = "press")
    this.graphicsLayer { scaleX = sc; scaleY = sc }
        .clickable(interactionSource = src, indication = androidx.compose.foundation.LocalIndication.current, enabled = enabled, onClick = onClick)
}

/** Fades and slides its content in the first time it is shown. */
@Composable
fun AppearIn(content: @Composable () -> Unit) {
    if (Look.calm) { content(); return }
    val state = remember { androidx.compose.animation.core.MutableTransitionState(false).apply { targetState = true } }
    androidx.compose.animation.AnimatedVisibility(
        visibleState = state,
        enter = androidx.compose.animation.fadeIn(androidx.compose.animation.core.tween(180)) + androidx.compose.animation.slideInVertically(androidx.compose.animation.core.tween(220)) { it / 3 } + androidx.compose.animation.expandVertically(),
    ) { content() }
}
