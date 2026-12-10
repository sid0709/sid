package org.sid.browser.agent

import androidx.compose.animation.core.EaseInOut
import androidx.compose.animation.core.RepeatMode
import androidx.compose.animation.core.animateFloat
import androidx.compose.animation.core.infiniteRepeatable
import androidx.compose.animation.core.rememberInfiniteTransition
import androidx.compose.animation.core.tween
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.remember
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.unit.dp
import kotlin.math.floor
import kotlin.math.max

private class Star(val x: Float, val y: Float, val r: Float, val a: Float)

/**
 * The night sky of the home. The stars come from the same seeded generator as the prototype (seed 20261208), so the
 * same 48 + 26 stars sit in the same places on a 390 x 844 tile; larger screens repeat the tile.
 */
private val SKY: Pair<List<Star>, List<Star>> by lazy {
    var s = 20261208
    fun rnd(): Float {
        s += 0x6D2B79F5
        var t = (s xor (s ushr 15)) * (1 or s)
        t = (t + (t xor (t ushr 7)) * (61 or t)) xor t
        return (((t xor (t ushr 14)).toLong() and 0xFFFFFFFFL).toDouble() / 4294967296.0).toFloat()
    }
    fun layer(n: Int): List<Star> = List(n) {
        val x = rnd() * 390f
        val y = rnd() * 844f
        val r = .4f + rnd() * .8f
        val a = .25f + rnd() * .65f
        Star(x, y, r, a)
    }
    val a = layer(48)
    val b = layer(26)
    a to b
}

/** [shift] is the pager position (-1..1 around the Sid pane) in dp, so the sky drifts a little as the panes slide. */
@Composable
internal fun AgSky(shift: Float, modifier: Modifier = Modifier.fillMaxSize()) {
    val t = rememberInfiniteTransition(label = "twinkle")
    val tw by t.animateFloat(1f, .2f, infiniteRepeatable(tween(2500, easing = EaseInOut), RepeatMode.Reverse), label = "tw")
    val (a, b) = remember { SKY }
    Canvas(modifier) {
        val w = size.width
        val h = size.height
        val dx = shift.dp.toPx()
        // radial-gradient(560px 380px at 50% -2%, rgba(85,132,251,.36), transparent 68%) and its two companions
        fun glow(cx: Float, cy: Float, rx: Float, ry: Float, c: Color, stop: Float) {
            val r = max(rx, ry)
            drawCircle(
                brush = Brush.radialGradient(0f to c, stop to Color.Transparent, center = Offset(cx, cy), radius = r),
                radius = r, center = Offset(cx, cy),
            )
        }
        val px = 1.dp.toPx()
        glow(w * .5f + dx, -h * .02f, 560f * px, 380f * px, rgba(85, 132, 251, .36f), .68f)
        glow(w + dx, h * .62f, 420f * px, 320f * px, rgba(83, 210, 240, .10f), .70f)
        glow(0f + dx, h, 460f * px, 340f * px, rgba(122, 92, 255, .13f), .70f)
        // two star layers repeating every 390 x 844 dp
        fun stars(list: List<Star>, alpha: Float, ox: Float, oy: Float) {
            val tw0 = 390f * px
            val th0 = 844f * px
            val cols = floor(w / tw0).toInt() + 2
            val rows = floor(h / th0).toInt() + 2
            for (i in -1 until cols) for (j in -1 until rows) for (st in list) {
                val x = i * tw0 + st.x * px + ox * px + dx
                val y = j * th0 + st.y * px + oy * px
                if (x < -4f || x > w + 4f || y < -4f || y > h + 4f) continue
                drawCircle(Color.White.copy(alpha = st.a * alpha), st.r * px, Offset(x, y))
            }
        }
        stars(a, .9f, 0f, 0f)
        stars(b, tw, 130f, 260f)
    }
}
