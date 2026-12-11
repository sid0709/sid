package org.sid.browser.agent

import androidx.compose.animation.core.Animatable
import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.animation.core.tween
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.gestures.awaitEachGesture
import androidx.compose.foundation.gestures.awaitFirstDown
import androidx.compose.foundation.gestures.detectTapGestures
import androidx.compose.foundation.gestures.drag
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.key
import androidx.compose.runtime.mutableStateListOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.StrokeJoin
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.IntOffset
import androidx.compose.ui.unit.dp
import kotlinx.coroutines.delay
import kotlin.math.roundToInt

/*
 * The connection map at full size. Swipe across a line to cut it; drag a dimmed star to the middle to connect it.
 * Taps on stars open their permission card (the constellation handles those itself).
 */

/** Where segment p1-p2 crosses segment p3-p4, or null. */
private fun segHit(p1: Offset, p2: Offset, p3: Offset, p4: Offset): Offset? {
    val d = (p2.x - p1.x) * (p4.y - p3.y) - (p2.y - p1.y) * (p4.x - p3.x)
    if (d == 0f) return null
    val t = ((p3.x - p1.x) * (p4.y - p3.y) - (p3.y - p1.y) * (p4.x - p3.x)) / d
    val u = ((p3.x - p1.x) * (p2.y - p1.y) - (p3.y - p1.y) * (p2.x - p1.x)) / d
    return if (t in 0f..1f && u in 0f..1f) Offset(p1.x + t * (p2.x - p1.x), p1.y + t * (p2.y - p1.y)) else null
}

@Composable
internal fun XrayOverlay(st: AgentState, top: Dp, bottom: Dp) {
    Column(Modifier.fillMaxSize().background(rgba(4, 8, 18, .985f)).pointerInput(Unit) { detectTapGestures { } }) {
        Row(Modifier.fillMaxWidth().padding(start = 12.dp, end = 12.dp, top = top + 10.dp, bottom = 6.dp), verticalAlignment = Alignment.CenterVertically) {
            Row(
                Modifier.height(40.dp).clip(RoundedCornerShape(20.dp)).background(Ag.Pill).tap { st.xray = false }.padding(start = 8.dp, end = 14.dp),
                horizontalArrangement = Arrangement.spacedBy(6.dp), verticalAlignment = Alignment.CenterVertically,
            ) {
                AgIcon("back", size = 18.dp, tint = Ag.Ink)
                AgText("Back", size = 13.5f, weight = 650, lh = 1.2f)
            }
            Box(Modifier.weight(1f), contentAlignment = Alignment.Center) { AgText("Sid's connections", size = 16f, weight = 700, lh = 1.3f) }
            Box(Modifier.width(90.dp))
        }
        XrayHost(st, Modifier.weight(1f).fillMaxWidth().padding(horizontal = 14.dp, vertical = 8.dp))
        Column(
            Modifier.fillMaxWidth().padding(start = 14.dp, end = 14.dp, top = 6.dp, bottom = bottom + 18.dp),
        ) {
            Column(
                Modifier.fillMaxWidth().clip(RoundedCornerShape(18.dp)).background(rgba(255, 255, 255, .06f)).padding(horizontal = 14.dp, vertical = 12.dp),
                verticalArrangement = Arrangement.spacedBy(3.dp),
            ) {
                AgText("Swipe across a line to cut it, drag a star to the middle to connect it", size = 14.5f, weight = 700, lh = 1.4f)
                AgText(
                    "Swiping across a line cuts the connection, and dragging a dimmed star to the middle connects it. Tap a star to choose what Sid can do with it.",
                    size = 13f, color = Ag.Muted, lh = 1.5f,
                )
            }
        }
    }
}

private class Pop(val id: Int, val at: Offset)

@Composable
private fun XrayHost(st: AgentState, modifier: Modifier) {
    val trail = remember { mutableStateListOf<Offset>() }
    var ghost by remember { mutableStateOf<AgNode?>(null) }
    var near by remember { mutableStateOf(false) }
    var fading by remember { mutableStateOf(false) }
    var lastId by remember { mutableStateOf(0) }
    val pops = remember { mutableStateListOf<Pop>() }
    val alpha by animateFloatAsState(if (fading) 0f else 1f, tween(if (fading) 400 else 1), label = "trail")
    LaunchedEffect(fading) {
        if (fading) {
            delay(450)
            trail.clear()
            ghost = null
            fading = false
        }
    }

    Box(
        modifier.pointerInput(Unit) {
            awaitEachGesture {
                val down = awaitFirstDown(requireUnconsumed = false)
                val w = size.width.toFloat()
                val h = size.height.toFloat()
                val core = Offset(w * .5f, h * CORE_V)
                val nodes = st.nodes.toList()
                val ghostHit = nodes.firstOrNull { !it.on && (Offset(it.u * w, it.v * h) - down.position).getDistance() < 36.dp.toPx() }
                val onHit = nodes.any { it.on && (Offset(it.u * w, it.v * h) - down.position).getDistance() < 34.dp.toPx() } || (core - down.position).getDistance() < 50.dp.toPx()
                if (onHit && ghostHit == null) return@awaitEachGesture
                var prev = down.position
                var started = false
                val slop = 4.dp.toPx()
                drag(down.id) { change ->
                    val p = change.position
                    if (!started && (p - down.position).getDistance() > slop) {
                        started = true
                        fading = false
                        trail.clear()
                        trail.add(down.position)
                        ghost = ghostHit
                    }
                    if (started) {
                        change.consume()
                        val g = ghost
                        if (g != null) {
                            trail.clear()
                            trail.add(Offset(g.u * w, g.v * h))
                            trail.add(p)
                            near = (p - core).getDistance() < 58.dp.toPx()
                        } else {
                            trail.add(p)
                            val edges = mapEdges(st.nodes.toList(), st.cut.toSet(), w, h)
                            for (e in edges) {
                                val hit = segHit(prev, p, e.a, e.b) ?: continue
                                val n = e.node
                                if (n != null) st.cutNode(n) else e.link?.let { st.cutLink(it) }
                                pops.add(Pop(++lastId, hit))
                                break
                            }
                        }
                        prev = p
                    }
                }
                val g = ghost
                if (g != null && near) st.connectNode(g.id)
                near = false
                if (started) fading = true
            }
        },
    ) {
        Constellation(
            nodes = st.nodes, mems = st.mems, hot = st.hot, cut = st.cut.toSet(), orb = st.orb,
            modifier = Modifier.fillMaxSize(), big = true,
            onNode = { id -> st.sheet = if (id == "mem") SheetKind.Memory else SheetKind.Node(id) },
        )
        Canvas(Modifier.fillMaxSize()) {
            if (near) drawCircle(Color(0xFF53D2F0).copy(alpha = .55f), 52.dp.toPx(), Offset(size.width * .5f, size.height * CORE_V), style = Stroke(2.5.dp.toPx()))
            if (trail.size > 1) {
                val path = Path().apply {
                    moveTo(trail[0].x, trail[0].y)
                    for (i in 1 until trail.size) lineTo(trail[i].x, trail[i].y)
                }
                drawPath(path, Color(0xFF53D2F0).copy(alpha = .35f * alpha), style = Stroke(9.dp.toPx(), cap = StrokeCap.Round, join = StrokeJoin.Round))
                drawPath(path, Color.White.copy(alpha = alpha), style = Stroke(3.dp.toPx(), cap = StrokeCap.Round, join = StrokeJoin.Round))
            }
        }
        pops.forEach { pop -> key(pop.id) { CutPop(pop.at) { pops.remove(pop) } } }
    }
}

/** `.xr-cut`: a white disc with scissors that pops where a line was cut and fades. */
@Composable
private fun CutPop(at: Offset, onDone: () -> Unit) {
    val p = remember { Animatable(0f) }
    LaunchedEffect(Unit) {
        p.animateTo(1f, tween(700))
        onDone()
    }
    val v = p.value
    val scale = if (v < .4f) .3f + (v / .4f) * .85f else 1.15f - ((v - .4f) / .6f) * .15f
    Box(
        Modifier.offset { IntOffset((at.x - 20.dp.toPx()).roundToInt(), (at.y - 20.dp.toPx()).roundToInt()) }
            .graphicsLayer { scaleX = scale; scaleY = scale; alpha = if (v < .4f) 1f else 1f - (v - .4f) / .6f }
            .size(40.dp).background(Color(0xFF53D2F0).copy(alpha = .35f), CircleShape).padding(3.dp).background(Color.White, CircleShape),
        contentAlignment = Alignment.Center,
    ) { AgIcon("scissors", size = 20.dp, tint = Color(0xFF0B1226)) }
}
