package org.sid.browser.agent

import androidx.compose.animation.core.LinearEasing
import androidx.compose.animation.core.animateFloat
import androidx.compose.animation.core.infiniteRepeatable
import androidx.compose.animation.core.rememberInfiniteTransition
import androidx.compose.animation.core.tween
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.PathEffect
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.layout.Layout
import androidx.compose.ui.layout.ParentDataModifier
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.unit.Constraints
import androidx.compose.ui.unit.Density
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import kotlin.math.cos
import kotlin.math.roundToInt
import kotlin.math.sin

/** A line of the map: from the core to a star ([node] set) or between two stars ([link] set). */
internal class MapEdge(val id: String, val a: Offset, val b: Offset, val node: String? = null, val link: String? = null)

internal const val CORE_V = .44f

internal fun mapEdges(nodes: List<AgNode>, cut: Set<String>, w: Float, h: Float): List<MapEdge> {
    val c = Offset(w * .5f, h * CORE_V)
    val out = ArrayList<MapEdge>()
    nodes.forEach { if (it.on) out += MapEdge("core-${it.id}", c, Offset(it.u * w, it.v * h), node = it.id) }
    AG_LINKS.forEach { (x, y) ->
        val a = nodes.first { it.id == x }
        val b = nodes.first { it.id == y }
        val key = "$x-$y"
        if (a.on && b.on && key !in cut) out += MapEdge("lk-$key", Offset(a.u * w, a.v * h), Offset(b.u * w, b.v * h), link = key)
    }
    return out
}

private data class Frac(val u: Float, val v: Float)

private fun Modifier.frac(u: Float, v: Float): Modifier = this.then(object : ParentDataModifier {
    override fun Density.modifyParentData(parentData: Any?): Any = Frac(u, v)
})

/** Puts each child so that its centre sits at (u, v) of the box, the way the prototype's translate(-50%, -50%) does. */
@Composable
private fun FracLayout(modifier: Modifier, content: @Composable () -> Unit) {
    Layout(content, modifier) { measurables, constraints ->
        val w = constraints.maxWidth
        val h = constraints.maxHeight
        val placeables = measurables.map { it.measure(Constraints()) }
        layout(w, h) {
            placeables.forEachIndexed { i, p ->
                val f = measurables[i].parentData as? Frac ?: return@forEachIndexed
                p.place((f.u * w - p.width / 2f).roundToInt(), (f.v * h - p.height / 2f).roundToInt())
            }
        }
    }
}

/**
 * The constellation: Sid in the middle, what it is connected to around it. Stars that a running mission uses glow and
 * get a pulse travelling along their line; stars that are cut are dashed. [big] is the full-screen map (edit mode).
 */
@Composable
internal fun Constellation(
    nodes: List<AgNode>,
    mems: List<Mem>,
    hot: Set<String>,
    cut: Set<String>,
    orb: OrbState,
    modifier: Modifier = Modifier,
    big: Boolean = false,
    fade: Float = 0f,
    onNode: (String) -> Unit = {},
    onCore: () -> Unit = {},
) {
    val memHot = hot.filter { it.startsWith("mem:") }.map { it.removePrefix("mem:") }.toSet()
    fun isHot(n: AgNode) = n.on && if (n.kind == NodeKind.Mem) memHot.isNotEmpty() else n.id in hot
    val t = rememberInfiniteTransition(label = "pulses")
    val prog by t.animateFloat(0f, 1f, infiniteRepeatable(tween(1350, easing = LinearEasing)), label = "prog")
    val dens = LocalDensity.current

    Box(modifier) {
        Canvas(Modifier.fillMaxSize().graphicsLayer { alpha = 1f - fade }) {
            val w = size.width
            val h = size.height
            val c = Offset(w * .5f, h * CORE_V)
            val dash = PathEffect.dashPathEffect(floatArrayOf(2.dp.toPx(), 6.dp.toPx()))
            nodes.forEach { n ->
                val p = Offset(n.u * w, n.v * h)
                val hotN = isHot(n)
                when {
                    !n.on -> drawLine(rgba(143, 173, 255, .11f), c, p, (if (big) 1.8f else 1.2f).dp.toPx(), pathEffect = dash)
                    hotN -> {
                        drawLine(rgba(83, 210, 240, .30f), c, p, 4.5.dp.toPx(), StrokeCap.Round)
                        drawLine(rgba(83, 210, 240, .95f), c, p, 1.9.dp.toPx(), StrokeCap.Round)
                    }
                    else -> drawLine(rgba(143, 173, 255, if (big) .38f else .24f), c, p, (if (big) 1.8f else 1.2f).dp.toPx())
                }
            }
            AG_LINKS.forEach { (x, y) ->
                val a = nodes.first { it.id == x }
                val b = nodes.first { it.id == y }
                if (!a.on || !b.on || "$x-$y" in cut) return@forEach
                val both = isHot(a) && isHot(b)
                drawLine(if (both) rgba(83, 210, 240, .95f) else rgba(143, 173, 255, if (big) .38f else .14f), Offset(a.u * w, a.v * h), Offset(b.u * w, b.v * h), (if (both) 1.9f else if (big) 1.8f else 1.2f).dp.toPx())
            }
            // a light travelling from the core to each star that is in use
            var i = 0
            nodes.forEach { n ->
                if (!isHot(n)) return@forEach
                val k = ((prog - i * .237f) % 1f + 1f) % 1f
                val a = when { k < .18f -> k / .18f; k > .8f -> (1f - k) / .2f; else -> 1f }
                val p = Offset(c.x + (n.u * w - c.x) * k, c.y + (n.v * h - c.y) * k)
                drawCircle(Brush.radialGradient(0f to rgba(83, 210, 240, .9f), 1f to Color.Transparent, center = p, radius = 10.dp.toPx()), 10.dp.toPx(), p, alpha = a)
                drawCircle(Color(0xFFA8EBFF), 3.5.dp.toPx(), p, alpha = a)
                i++
            }
        }
        FracLayout(Modifier.fillMaxSize()) {
            nodes.forEach { n -> NodeView(n, isHot(n), big, mems, memHot, Modifier.frac(n.u, n.v).graphicsLayer { alpha = 1f - fade }) { if (fade < .5f) onNode(n.id) } }
            Box(Modifier.frac(.5f, CORE_V).size(if (big) 96.dp else 70.dp).tap(scale = .96f, onClick = onCore), contentAlignment = Alignment.Center) {
                AgOrb(if (big) 84.dp else 62.dp, state = orb)
            }
        }
    }
}

@Composable
private fun NodeView(n: AgNode, hot: Boolean, big: Boolean, mems: List<Mem>, memHot: Set<String>, modifier: Modifier, onClick: () -> Unit) {
    val skill = n.kind == NodeKind.Skill
    val box: Dp = if (skill) (if (big) 46.dp else 40.dp) else (if (big) 52.dp else 44.dp)
    val shape = if (skill) RoundedCornerShape(14.dp) else CircleShape
    val bg: Brush = when {
        !n.on -> Brush.linearGradient(listOf(Color.Transparent, Color.Transparent))
        hot -> Brush.linearGradient(listOf(mix(Ag.Brand, Ag.Wash, .34f), mix(Ag.Brand, Ag.Wash, .34f)))
        n.kind == NodeKind.Web -> Brush.linearGradient(listOf(mix(Ag.Brand, Ag.Wash, .30f), Ag.Wash))
        n.kind == NodeKind.Mem -> Brush.linearGradient(listOf(Color.Transparent, Color.Transparent))
        else -> Brush.linearGradient(listOf(Ag.Wash, Ag.Wash))
    }
    val ring = when {
        hot -> Ag.Glow
        !n.on -> rgba(143, 173, 255, .3f)
        else -> Ag.Line
    }
    Column(modifier.width(if (big) 72.dp else 64.dp).tap(scale = .92f, onClick = onClick), horizontalAlignment = Alignment.CenterHorizontally, verticalArrangement = Arrangement.spacedBy(3.dp)) {
        Box(
            Modifier.size(box).alpha(if (n.on) 1f else .75f)
                .drawBehind { if (hot) drawCircle(Brush.radialGradient(0f to rgba(83, 210, 240, .55f), 1f to Color.Transparent, center = center, radius = size.minDimension * .95f), size.minDimension * .95f) }
                .clip(shape).background(bg, shape).border(if (hot) 2.dp else 1.dp, ring, shape),
            contentAlignment = Alignment.Center,
        ) {
            if (n.kind == NodeKind.Mem) {
                mems.forEachIndexed { i, m ->
                    val a = Math.toRadians((i * 72 - 90).toDouble())
                    val r = 19.dp
                    Box(
                        Modifier.offset(x = r * cos(a).toFloat(), y = r * sin(a).toFloat()).size(7.dp).then(
                            when {
                                m.id in memHot -> Modifier.drawBehind { drawCircle(Brush.radialGradient(0f to rgba(83, 210, 240, .9f), 1f to Color.Transparent, center = center, radius = 9.dp.toPx()), 9.dp.toPx()); drawCircle(Ag.Glow) }
                                m.on -> Modifier.background(Ag.Accent, CircleShape)
                                else -> Modifier.alpha(.6f).border(1.4.dp, Ag.Muted, CircleShape)
                            },
                        ),
                    )
                }
                AgText(mems.count { it.on }.toString(), size = 13f, weight = 800, color = Ag.Accent, lh = 1f, tnum = true)
            } else {
                AgIcon(n.icon, size = if (big) 24.dp else 21.dp, tint = when { hot -> Color.White; !n.on -> Ag.Muted; else -> Ag.Accent })
            }
        }
        AgText(n.name, size = if (big) 12.5f else 11f, weight = if (hot) 700 else 400, color = when { hot -> Ag.Ink; else -> Ag.Muted.copy(alpha = if (n.on) 1f else .6f) }, lh = 1.45f, maxLines = 1)
    }
}

/** color-mix(in srgb, [a] [pct]%, [b]) */
internal fun mix(a: Color, b: Color, pct: Float): Color = Color(
    red = a.red * pct + b.red * (1f - pct), green = a.green * pct + b.green * (1f - pct), blue = a.blue * pct + b.blue * (1f - pct), alpha = 1f,
)
