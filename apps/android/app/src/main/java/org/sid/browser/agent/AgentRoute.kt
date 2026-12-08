package org.sid.browser.agent

import androidx.compose.animation.core.Animatable
import androidx.compose.animation.core.LinearEasing
import androidx.compose.animation.core.RepeatMode
import androidx.compose.animation.core.animateFloat
import androidx.compose.animation.core.infiniteRepeatable
import androidx.compose.animation.core.rememberInfiniteTransition
import androidx.compose.animation.core.tween
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.gestures.detectHorizontalDragGestures
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.layout.Row
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.draw.shadow
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.TileMode
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.semantics.onClick
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.IntOffset
import androidx.compose.ui.unit.dp
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch
import kotlin.math.roundToInt

/** How one stop on the route is drawn. */
private enum class StopKind { Todo, Done, Cur, Needs, Paused, Stop }

/**
 * The route: a row of stops joined by a line, with the stop that is "now" glowing and the line before it flowing.
 * [plan] is a route that has not started. A stop with flag 'g' is a diamond (it stops and asks), 'l' shows a lock.
 */
@Composable
internal fun RouteStrip(phases: List<Phase>, step: (Int) -> StepS, state: MState?, plan: Boolean = false, modifier: Modifier = Modifier) {
    val bad = state == MState.Error || state == MState.Blocked
    val fin = state == MState.Done
    val count = (phases.maxOfOrNull { it.b } ?: 0) + 1
    val cur = phases.indexOfFirst { p -> (p.a..p.b).any { step(it) == StepS.Doing } }
        .let { if (it >= 0) it else phases.indexOfFirst { p -> (p.a..p.b).any { step(it) != StepS.Done } } }
    val kinds = phases.mapIndexed { i, p ->
        val done = !plan && (p.a..p.b).all { step(it) == StepS.Done }
        val live = !plan && !fin && !bad && i == cur && (state == MState.Running || state == MState.Needs || state == MState.Paused)
        when {
            done -> StopKind.Done
            bad && i == cur -> StopKind.Stop
            live && state == MState.Needs -> StopKind.Needs
            live && state == MState.Paused -> StopKind.Paused
            live -> StopKind.Cur
            else -> StopKind.Todo
        }
    }
    val flow = rememberInfiniteTransition(label = "flow")
    val off by flow.animateFloat(0f, 1f, infiniteRepeatable(tween(1100, easing = LinearEasing), RepeatMode.Restart), label = "off")
    val pulse by flow.animateFloat(1f, 1.14f, infiniteRepeatable(tween(1400), RepeatMode.Reverse), label = "pulse")
    val allDone = fin

    Row(
        modifier.fillMaxWidth().padding(top = 4.dp).padding(horizontal = 2.dp).drawBehind {
            val cw = size.width / phases.size
            val y = 11.dp.toPx()
            for (i in 1 until phases.size) {
                val x1 = cw * (i + .5f)
                val x0 = x1 - cw
                val k = kinds[i]
                val brush = when {
                    allDone || k == StopKind.Done -> Brush.horizontalGradient(listOf(Ag.Glow, Ag.Brand), x0, x1)
                    k == StopKind.Cur -> Brush.horizontalGradient(listOf(Ag.Brand, Ag.Glow, Ag.Brand), x0 - cw * off * 2f, x0 + cw * 2f - cw * off * 2f, TileMode.Repeated)
                    k == StopKind.Needs || k == StopKind.Paused -> Brush.horizontalGradient(listOf(Ag.Glow, Ag.Brand), x0, x1)
                    k == StopKind.Stop -> Brush.horizontalGradient(listOf(Ag.Brand, Ag.Coral), x0, x1)
                    else -> Brush.horizontalGradient(listOf(rgba(143, 173, 255, .22f), rgba(143, 173, 255, .22f)), x0, x1)
                }
                drawLine(brush, Offset(x0, y), Offset(x1, y), 2.5.dp.toPx(), StrokeCap.Round)
            }
        },
    ) {
        phases.forEachIndexed { i, p ->
            Column(Modifier.weight(1f), horizontalAlignment = Alignment.CenterHorizontally, verticalArrangement = Arrangement.spacedBy(6.dp)) {
                Stop(kinds[i], p.flag, pulse)
                val strong = kinds[i] == StopKind.Cur || kinds[i] == StopKind.Needs
                AgText(
                    p.k, size = 11.5f, weight = if (strong || kinds[i] == StopKind.Stop) 700 else 400, lh = 1.2f, align = TextAlign.Center,
                    color = when (kinds[i]) { StopKind.Stop -> Color(0xFFFFB9AE); StopKind.Cur, StopKind.Needs -> Color.White; else -> Ag.Muted },
                )
            }
        }
    }
}

@Composable
private fun Stop(kind: StopKind, flag: Char, pulse: Float) {
    val gate = flag == 'g'
    val lock = flag == 'l'
    val ringColor = when {
        kind == StopKind.Done -> Color.Transparent
        kind == StopKind.Cur -> Ag.Glow
        kind == StopKind.Needs -> Ag.Amber
        kind == StopKind.Paused -> Ag.Muted
        kind == StopKind.Stop -> Ag.Coral
        gate -> rgba(255, 176, 32, .7f)
        lock -> rgba(255, 139, 123, .6f)
        else -> rgba(143, 173, 255, .4f)
    }
    val ringW = if (kind == StopKind.Cur || kind == StopKind.Needs || kind == StopKind.Paused || kind == StopKind.Stop) 2.5.dp else 2.dp
    val fill: Brush = when (kind) {
        StopKind.Done -> Brush.linearGradient(listOf(Ag.Brand, Ag.Glow))
        StopKind.Needs -> Brush.linearGradient(listOf(Color(0xFF3A2A06), Color(0xFF3A2A06)))
        StopKind.Stop -> Brush.linearGradient(listOf(Color(0xFF3A1210), Color(0xFF3A1210)))
        else -> Brush.linearGradient(listOf(Color(0xFF0C1428), Color(0xFF0C1428)))
    }
    val glyphColor = when {
        kind == StopKind.Done -> Color.White
        kind == StopKind.Needs -> Color(0xFFFFC766)
        kind == StopKind.Stop -> Color(0xFFFF9D8F)
        gate -> Ag.Amber
        lock -> Color(0xFFFF9D8F)
        else -> Color.White
    }
    val glyph = when {
        kind == StopKind.Done -> "check"
        kind == StopKind.Stop -> "x"
        gate -> "hand"
        lock -> "lock"
        else -> null
    }
    val shape = if (gate && kind != StopKind.Done) RoundedCornerShape(7.dp) else CircleShape
    val rot = if (gate && kind != StopKind.Done) 45f else 0f
    val glow = kind == StopKind.Cur || kind == StopKind.Needs
    Box(
        Modifier.size(22.dp)
            .graphicsLayer { val s = if (kind == StopKind.Cur) pulse else 1f; scaleX = s; scaleY = s; rotationZ = rot }
            .drawBehind {
                if (glow) drawCircle(Brush.radialGradient(0f to (if (kind == StopKind.Needs) rgba(255, 176, 32, .8f) else rgba(83, 210, 240, .85f)), 1f to Color.Transparent, center = center, radius = 18.dp.toPx()), 18.dp.toPx())
            }
            .clip(shape).background(fill, shape).then(if (ringColor == Color.Transparent) Modifier else Modifier.border(ringW, ringColor, shape)),
        contentAlignment = Alignment.Center,
    ) {
        if (glyph != null) AgIcon(glyph, Modifier.graphicsLayer { rotationZ = -rot }, size = 12.dp, tint = glyphColor, stroke = 2.6f)
    }
}

/**
 * Slide to confirm: the thumb must reach the end (86%) to count, so it is hard to trigger by accident and easy with a thumb.
 * In the demo, finishing only shows [onDone] and then springs back after a moment.
 */
@Composable
internal fun SlideConfirm(label: String, onDone: () -> Unit, modifier: Modifier = Modifier) {
    val density = LocalDensity.current
    val shape = RoundedCornerShape(28.dp)
    BoxWithConstraints(modifier.fillMaxWidth()) {
        val maxPx = with(density) { (maxWidth - 56.dp).toPx() }
        val x = remember { Animatable(0f) }
        var done by remember { mutableStateOf(false) }
        val scope = rememberCoroutineScope()
        val p = if (maxPx > 0f) (x.value / maxPx).coerceIn(0f, 1f) else 0f
        val green = done
        val track = if (green) rgba(47, 191, 126, .25f) else rgba(85, 132, 251, .16f)
        val line = if (green) rgba(47, 191, 126, .6f) else rgba(143, 173, 255, .34f)
        LaunchedEffect(done) { if (done) { onDone(); delay(1200); done = false; x.snapTo(0f) } }
        Box(
            Modifier.fillMaxWidth().height(56.dp).clip(shape).background(track).border(1.dp, line, shape)
                .semantics { onClick(label) { if (!done) { done = true; scope.launch { x.snapTo(maxPx) } }; true } },
        ) {
            Box(
                Modifier.fillMaxHeight().width(with(density) { x.value.toDp() } + 56.dp).clip(shape)
                    .background(Brush.horizontalGradient(if (green) listOf(rgba(47, 191, 126, .2f), rgba(47, 191, 126, .75f)) else listOf(rgba(85, 132, 251, .15f), rgba(85, 132, 251, .7f)))),
            )
            Box(Modifier.fillMaxSize().padding(start = 48.dp), contentAlignment = Alignment.Center) {
                AgText(label, size = 15f, weight = 740, color = Color(0xFFCFE0FF).copy(alpha = (1f - p * 1.4f).coerceIn(0f, 1f)), ls = .01f, lh = 1.2f)
            }
            Box(
                Modifier.offset { IntOffset(x.value.roundToInt(), 0) }.padding(4.dp).size(48.dp)
                    .shadow(8.dp, CircleShape, ambientColor = rgba(85, 132, 251, .6f), spotColor = rgba(85, 132, 251, .6f))
                    .clip(CircleShape)
                    .background(Brush.linearGradient(if (green) listOf(Color(0xFF8CF0C0), Ag.Mint) else listOf(Color(0xFFA9C0FF), Ag.Brand)))
                    .pointerInput(maxPx, done) {
                        if (!done) detectHorizontalDragGestures(
                            onDragEnd = {
                                if (x.value > maxPx * .86f) { done = true; scope.launch { x.animateTo(maxPx, tween(120)) } } else scope.launch { x.animateTo(0f, tween(450, easing = AgSpring)) }
                            },
                            onDragCancel = { scope.launch { x.animateTo(0f, tween(450, easing = AgSpring)) } },
                        ) { change, dx -> change.consume(); scope.launch { x.snapTo((x.value + dx).coerceIn(0f, maxPx)) } }
                    },
                contentAlignment = Alignment.Center,
            ) {
                AgIcon(if (green) "check" else "arrow-r", size = 22.dp, tint = Color.White, stroke = 2.2f)
            }
        }
    }
}
