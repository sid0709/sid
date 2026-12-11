package org.sid.browser.agent

import androidx.compose.animation.core.EaseInOut
import androidx.compose.animation.core.LinearEasing
import androidx.compose.animation.core.RepeatMode
import androidx.compose.animation.core.animateFloat
import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.animation.core.infiniteRepeatable
import androidx.compose.animation.core.rememberInfiniteTransition
import androidx.compose.animation.core.tween
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.size
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.graphics.drawscope.rotate
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import kotlin.math.hypot

/** What the orb shows. One state, drawn the same everywhere (dock, hero, notifications). */
internal enum class OrbState { Idle, Think, Run, Needs, Listen, Done }

/**
 * Sid's face: a lit sphere with a breathing halo, a spinning ring while it works, and the mark in the middle.
 * [haloInset] is how far the halo reaches past the sphere (0.36 for the big ones, 0.30 for the small ones).
 */
@Composable
internal fun AgOrb(size: Dp, modifier: Modifier = Modifier, state: OrbState = OrbState.Idle, haloInset: Float = if (size <= 36.dp) .30f else .36f) {
    val needs = state == OrbState.Needs
    val t = rememberInfiniteTransition(label = "orb")
    val breathe by t.animateFloat(.94f, 1.08f, infiniteRepeatable(tween(if (needs) 1500 else 4400, easing = EaseInOut), RepeatMode.Reverse), label = "breathe")
    val pulse by t.animateFloat(1f, 1.35f, infiniteRepeatable(tween(900, easing = EaseInOut), RepeatMode.Reverse), label = "pulse")
    val spin by t.animateFloat(0f, 360f, infiniteRepeatable(tween(if (needs) 2200 else 1100, easing = LinearEasing)), label = "spin")
    val ringA by animateFloatAsState(if (state == OrbState.Think || state == OrbState.Run || needs) 1f else 0f, tween(300), label = "ringA")

    val haloScale = if (state == OrbState.Listen) pulse else breathe
    val haloAlpha = if (state == OrbState.Listen) 1f - (pulse - 1f) * 1.2f else .8f + (breathe - .94f) / .14f * .2f
    val bodyScale = if (state == OrbState.Listen) 1f + (pulse - 1f) * .2f else 1f
    val c0: Color
    val c1: Color
    when (state) {
        OrbState.Needs -> { c0 = rgba(255, 176, 32, .5f); c1 = rgba(255, 176, 32, .16f) }
        OrbState.Done -> { c0 = rgba(47, 191, 126, .55f); c1 = rgba(47, 191, 126, .16f) }
        else -> { c0 = rgba(83, 210, 240, .4f); c1 = rgba(85, 132, 251, .17f) }
    }
    val ring0 = if (needs) Color(0xFFFFD27A) else Ag.Glow
    val ring1 = if (needs) Ag.Amber else Ag.Brand

    Box(modifier.size(size), contentAlignment = Alignment.Center) {
        Canvas(Modifier.fillMaxSize()) {
            val d = this.size.minDimension
            val c = Offset(this.size.width / 2f, this.size.height / 2f)
            // the halo: radial-gradient(circle, c0 0, c1 46%, transparent 70%) in a box that reaches haloInset past the sphere
            val box = d * (1f + 2f * haloInset)
            val r = hypot(box / 2f, box / 2f)
            drawCircle(
                brush = Brush.radialGradient(0f to c0, .46f to c1, .70f to Color.Transparent, center = c, radius = r),
                radius = box / 2f * haloScale, center = c, alpha = haloAlpha.coerceIn(0f, 1f),
            )
            // the soft drop glow under the sphere
            drawCircle(
                brush = Brush.radialGradient(0f to rgba(85, 132, 251, .5f), 1f to Color.Transparent, center = Offset(c.x, c.y + d * .1f), radius = d * .5f + d * .36f),
                radius = d * .5f + d * .36f, center = Offset(c.x, c.y + d * .1f),
            )
            val br = d / 2f * bodyScale
            // the lit body: radial-gradient(circle at 34% 28%, ...)
            val bc = Offset(c.x - d / 2f + d * .34f, c.y - d / 2f + d * .28f)
            drawCircle(
                brush = Brush.radialGradient(
                    0f to Color(0xFFD4E3FF), .22f to Color(0xFF86A8FF), .48f to Color(0xFF5584FB), .78f to Color(0xFF2B4CC8), 1f to Color(0xFF17297A),
                    center = bc, radius = hypot(.66f * d, .72f * d),
                ),
                radius = br, center = c,
            )
            // the inner shade (bottom right) and the inner light (top left)
            drawCircle(
                brush = Brush.radialGradient(0f to Color.Transparent, .55f to Color.Transparent, 1f to rgba(10, 20, 70, .55f), center = Offset(c.x - d * .08f, c.y - d * .1f), radius = d * .78f),
                radius = br, center = c,
            )
            drawCircle(
                brush = Brush.radialGradient(0f to Color.White.copy(alpha = .42f), 1f to Color.Transparent, center = Offset(c.x - d * .2f, c.y - d * .22f), radius = d * .42f),
                radius = br, center = c,
            )
            // the ring while it works (conic-gradient from the top, 2.6dp wide, 5dp outside the sphere)
            if (ringA > .01f) {
                val rr = d / 2f + 5.dp.toPx() - 1.3.dp.toPx()
                rotate(spin - 90f, c) {
                    drawCircle(
                        brush = Brush.sweepGradient(0f to Color.Transparent, .18f to Color.Transparent, .42f to ring0, .62f to ring1, .84f to Color.Transparent, 1f to Color.Transparent, center = c),
                        radius = rr, center = c, style = Stroke(2.6.dp.toPx()), alpha = ringA,
                    )
                }
            }
        }
        SidMark(width = size * .30f, tint = Color.White)
    }
}
