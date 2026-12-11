package org.sid.browser.agent

import androidx.compose.animation.core.LinearEasing
import androidx.compose.animation.core.animateFloat
import androidx.compose.animation.core.infiniteRepeatable
import androidx.compose.animation.core.rememberInfiniteTransition
import androidx.compose.animation.core.tween
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.gestures.detectTapGestures
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicText
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.graphics.drawscope.rotate
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.text.AnnotatedString
import androidx.compose.ui.text.SpanStyle
import androidx.compose.ui.text.TextLayoutResult
import androidx.compose.ui.text.buildAnnotatedString
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextDecoration
import androidx.compose.ui.text.withStyle
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp

/* The cards of the Sid pane's thread. Each one is the `.th-s` card of the prototype or a small variation of it. */

/** The `.th-s` card: a faint sheen over the card colour, a 1dp line, 14dp inside, 10dp between the parts. */
@Composable
internal fun ThCard(modifier: Modifier = Modifier, line: Color = Ag.Line, lineWidth: Dp = 1.dp, content: @Composable () -> Unit) {
    Column(modifier.fillMaxWidth().agCard(22.dp, line = line, lineWidth = lineWidth).padding(14.dp), verticalArrangement = Arrangement.spacedBy(10.dp)) { content() }
}

@Composable
private fun ThHead(text: String, icon: String? = null) {
    Row(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalAlignment = Alignment.CenterVertically) {
        if (icon == null) SidMark(width = 13.dp) else AgIcon(icon, size = 16.dp, tint = Ag.Accent)
        AgText(text, size = 12.5f, weight = 660, color = Ag.Muted, lh = 1.2f)
    }
}

@Composable
private fun BigHello(text: AnnotatedString) {
    BasicText(text, style = agStyle(19f, 700, Ag.Ink, 1.4f, -.02f))
}

/** The pill chip (`.ag-chip`): 40dp high, a one-tap answer or shortcut. */
@Composable
internal fun AgChip(text: String, onClick: () -> Unit, modifier: Modifier = Modifier, primary: Boolean = false, icon: String? = null) {
    val shape = RoundedCornerShape(20.dp)
    Row(
        modifier.height(40.dp).clip(shape)
            .background(if (primary) mix(Ag.Brand, Ag.Wash, .30f) else Ag.Wash, shape)
            .border(1.dp, if (primary) rgba(143, 173, 255, .5f) else Ag.Line, shape)
            .tap(onClick = onClick).padding(horizontal = 15.dp),
        horizontalArrangement = Arrangement.spacedBy(6.dp), verticalAlignment = Alignment.CenterVertically,
    ) {
        if (icon != null) AgIcon(icon, size = 16.dp, tint = Ag.Ink)
        AgText(text, size = 14f, weight = 660, color = if (primary) Color.White else Ag.Ink, lh = 1.2f)
    }
}

/** Text with parts that can be tapped (the links of the hello card). */
@Composable
internal fun LinkedText(text: AnnotatedString, onTag: (String) -> Unit, modifier: Modifier = Modifier, size: Float = 12.5f, color: Color = Ag.Muted) {
    var layout by remember { mutableStateOf<TextLayoutResult?>(null) }
    BasicText(
        text, modifier.pointerInput(text) {
            detectTapGestures { pos ->
                val l = layout ?: return@detectTapGestures
                val off = l.getOffsetForPosition(pos)
                text.getStringAnnotations("tag", off, off).firstOrNull()?.let { onTag(it.item) }
            }
        },
        style = agStyle(size, 400, color, 1.5f), onTextLayout = { layout = it },
    )
}

private fun link(b: AnnotatedString.Builder, label: String, tag: String) {
    b.pushStringAnnotation("tag", tag)
    b.withStyle(SpanStyle(color = Ag.Accent, fontWeight = FontWeight.Bold)) { append(label) }
    b.pop()
}

@OptIn(ExperimentalLayoutApi::class)
@Composable
internal fun HelloCard(n: Int, chips: List<String>, onChip: (Int) -> Unit, onTag: (String) -> Unit) {
    ThCard {
        ThHead("Sid")
        BigHello(
            buildAnnotatedString {
                append("Good afternoon, ${AgData.PERSON}.\n")
                withStyle(SpanStyle(color = Color(0xFF9DB8FF))) { append("$n things") }
                append(" you can hand to Sid today.")
            },
        )
        FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
            chips.forEachIndexed { i, c -> AgChip(c, { onChip(i) }) }
        }
        Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            AgIcon("eye", size = 15.dp, tint = Ag.Muted, modifier = Modifier.padding(top = 1.dp))
            LinkedText(
                buildAnnotatedString {
                    append("Sid always sees this mode's tabs and remembers only what you allow. You can also speak or long-press to hand things over. ")
                    link(this, "Mode guide", "mode"); append(" · "); link(this, "Gesture guide", "help")
                },
                onTag,
            )
        }
    }
}

@Composable
internal fun UserBubble(text: String, modifier: Modifier = Modifier) {
    BoxWithConstraints(modifier.fillMaxWidth(), contentAlignment = Alignment.CenterEnd) {
        val cap = maxWidth * .84f
        val shape = RoundedCornerShape(18.dp, 18.dp, 6.dp, 18.dp)
        Box(Modifier.widthIn(max = cap).clip(shape).background(rgba(85, 132, 251, .24f), shape).border(1.dp, rgba(143, 173, 255, .28f), shape).padding(horizontal = 14.dp, vertical = 9.dp)) {
            AgText(text, size = 14.5f, lh = 1.45f)
        }
    }
}

@OptIn(ExperimentalLayoutApi::class)
@Composable
internal fun NoteCard(text: String, chips: List<String>, onChip: (Int) -> Unit) {
    ThCard {
        ThHead("Sid")
        AgText(text, size = 14.5f, lh = 1.55f)
        if (chips.isNotEmpty()) FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
            chips.forEachIndexed { i, c -> AgChip(c, { onChip(i) }, primary = i == 0) }
        }
    }
}

/** One question of a few ("How many people?") with its answers as chips and a line on what Sid used. */
@OptIn(ExperimentalLayoutApi::class)
@Composable
internal fun AskCard(a: Th.Ask, onPick: (String) -> Unit) {
    ThCard {
        Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            SidMark(width = 13.dp)
            AgText("Just ${a.total} quick questions first", size = 12.5f, weight = 660, color = Ag.Muted, lh = 1.2f, modifier = Modifier.weight(1f))
            Row(horizontalArrangement = Arrangement.spacedBy(5.dp)) {
                repeat(a.total) { i -> Box(Modifier.width(18.dp).height(4.dp).clip(RoundedCornerShape(2.dp)).background(if (i <= a.idx) Ag.Brand else Ag.Line)) }
            }
        }
        AgText(a.q, size = 18f, weight = 740, ls = -.015f, lh = 1.45f)
        FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) { a.opts.forEach { AgChip(it, { onPick(it) }) } }
        Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            AgIcon("net", size = 15.dp, tint = Ag.Muted, modifier = Modifier.padding(top = 1.dp))
            AgText(a.hint, size = 12.5f, color = Ag.Muted, lh = 1.5f)
        }
    }
}

@Composable
internal fun Spinner(color: Color = Ag.Glow, size: Dp = 13.dp, stroke: Dp = 2.4.dp) {
    val t = rememberInfiniteTransition(label = "spin")
    val r by t.animateFloat(0f, 360f, infiniteRepeatable(tween(800, easing = LinearEasing)), label = "r")
    Canvas(Modifier.size(size)) {
        val s = stroke.toPx()
        rotate(r) { drawArc(color, 0f, 270f, false, Offset(s / 2, s / 2), Size(this.size.width - s, this.size.height - s), style = Stroke(s)) }
    }
}

/** The mission in the thread: its status, its route and its result, never its controls (those are in the missions pane). */
@Composable
internal fun LiveCard(m: Mission, onGo: () -> Unit) {
    val line = when (m.state) { MState.Needs -> rgba(255, 176, 32, .6f); MState.Done -> rgba(47, 191, 126, .5f); else -> Ag.Line }
    ThCard(line = line, lineWidth = if (m.state == MState.Needs || m.state == MState.Done) 1.5.dp else 1.dp) {
        val (txt, bg, fg) = stateChip(m.state, m.stepWait)
        Row(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalAlignment = Alignment.CenterVertically) {
            StatusChip(txt + if (m.state == MState.Running || m.state == MState.Paused) " ${m.done}/${m.stepCount}" else "", bg, fg, dot = m.state == MState.Running)
            AgText(m.title, size = 13f, weight = 700, lh = 1.2f, maxLines = 1, ellipsis = true, modifier = Modifier.weight(1f))
        }
        RouteStrip(m.phases, m::step, m.state)
        when (m.state) {
            MState.Running -> Row(horizontalArrangement = Arrangement.spacedBy(9.dp), verticalAlignment = Alignment.CenterVertically) {
                Spinner(); AgText(m.current.ifEmpty { "Getting ready" }, size = 14f, weight = 650, lh = 1.3f)
            }
            MState.Needs, MState.Blocked, MState.Error -> AgChip(if (m.state == MState.Needs) "Go and confirm" else "See what happened", onGo, primary = true, icon = "hand")
            MState.Paused -> AgText(m.note.ifEmpty { "Paused" }, size = 14f, weight = 650, lh = 1.3f)
            MState.Done -> m.res?.let { ResultView(it, Ag.Wash) }
            else -> Unit
        }
    }
}

/** "Remember this?": what Sid learned, asked before it is kept. */
@Composable
internal fun MemQCard(q: Th.MemQ, onYes: () -> Unit, onNo: () -> Unit) {
    ThCard {
        ThHead("Remember this?", "net")
        AgText(q.text, size = 16.5f, weight = 720, ls = -.01f, lh = 1.4f)
        AgText(q.src, size = 12.5f, color = Ag.Muted, lh = 1.4f)
        Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) { AgChip("Remember", onYes, primary = true); AgChip("Just this time", onNo) }
        Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            AgIcon("lock", size = 15.dp, tint = Ag.Muted, modifier = Modifier.padding(top = 1.dp))
            AgText("Memories stay on your phone. You can edit or forget them anytime in the memory list.", size = 12.5f, color = Ag.Muted, lh = 1.5f)
        }
    }
}

@Composable
internal fun AnswerCard(a: Th.Answer, onSource: (String) -> Unit) {
    ThCard {
        ThHead("Sid")
        AgText(a.text, size = 14.5f, lh = 1.55f)
        AgText(if (a.mode == "live") "Written by Claude. It can be wrong." else "This is a sample answer.", size = 12f, color = Ag.Muted, lh = 1.4f)
        a.sources.forEach { s ->
            Row(
                Modifier.fillMaxWidth().height(46.dp).clip(RoundedCornerShape(14.dp)).background(Ag.Wash).tap { onSource(s) }.padding(horizontal = 10.dp),
                horizontalArrangement = Arrangement.spacedBy(10.dp), verticalAlignment = Alignment.CenterVertically,
            ) {
                Box(Modifier.size(18.dp).clip(RoundedCornerShape(6.dp)).background(Color.hsl(148f, .52f, .40f)), contentAlignment = Alignment.Center) { AgText(s.take(1), size = 10f, weight = 750, color = Color.White, lh = 1f) }
                AgText(s, size = 13.5f, weight = 620, lh = 1.2f, maxLines = 1, ellipsis = true)
            }
        }
    }
}

/** What a finished mission hands back: key facts, a checklist, or a short summary with its source. */
@Composable
internal fun ResultView(res: Res, bg: Color = rgba(255, 255, 255, .05f), modifier: Modifier = Modifier) {
    val shape = RoundedCornerShape(16.dp)
    Column(modifier.fillMaxWidth().clip(shape).background(bg, shape).padding(horizontal = 14.dp, vertical = 12.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
        when (res) {
            is Res.Rows -> {
                AgText(res.title, size = 14f, weight = 700, lh = 1.4f)
                Column(Modifier.fillMaxWidth().clip(RoundedCornerShape(14.dp)).background(rgba(255, 255, 255, .05f)).padding(horizontal = 12.dp, vertical = 10.dp), verticalArrangement = Arrangement.spacedBy(6.dp)) {
                    res.rows.forEach { (k, v) -> Row(horizontalArrangement = Arrangement.spacedBy(10.dp)) { AgText(k, size = 13.5f, color = Ag.Muted, modifier = Modifier.width(84.dp)); AgText(v, size = 13.5f, weight = 600, modifier = Modifier.weight(1f)) } }
                }
            }
            is Res.Items -> {
                AgText(res.title, size = 14f, weight = 700, lh = 1.4f)
                res.items.forEach { CheckRow(it) }
            }
            is Res.Summary -> {
                res.lines.forEachIndexed { i, l ->
                    Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                        AgText("•", size = 15.5f, lh = 1.65f)
                        Row(Modifier.weight(1f), horizontalArrangement = Arrangement.spacedBy(4.dp)) {
                            AgText(l, size = 15.5f, lh = 1.65f, modifier = Modifier.weight(1f, fill = false))
                            Box(Modifier.padding(top = 4.dp).height(19.dp).width(19.dp).clip(RoundedCornerShape(7.dp)).background(rgba(85, 132, 251, .18f)), contentAlignment = Alignment.Center) { AgText("${i + 1}", size = 11f, weight = 760, color = Ag.Accent, lh = 1f) }
                        }
                    }
                }
                Row(Modifier.fillMaxWidth().height(46.dp).clip(RoundedCornerShape(14.dp)).background(Ag.Wash).padding(horizontal = 10.dp), horizontalArrangement = Arrangement.spacedBy(10.dp), verticalAlignment = Alignment.CenterVertically) {
                    Box(Modifier.size(18.dp).clip(RoundedCornerShape(6.dp)).background(Color.hsl(8f, .52f, .40f)), contentAlignment = Alignment.Center) { AgText("D", size = 10f, weight = 750, color = Color.White, lh = 1f) }
                    AgText(res.source, size = 13.5f, weight = 620, lh = 1.2f, maxLines = 1, ellipsis = true)
                }
            }
        }
    }
}

@Composable
private fun CheckRow(text: String) {
    var on by remember { mutableStateOf(false) }
    Row(Modifier.fillMaxWidth().height(40.dp).tap(scale = 1f) { on = !on }, horizontalArrangement = Arrangement.spacedBy(12.dp), verticalAlignment = Alignment.CenterVertically) {
        Box(
            Modifier.size(22.dp).clip(RoundedCornerShape(5.dp)).background(if (on) Ag.Brand else Color.Transparent).border(1.5.dp, if (on) Ag.Brand else Color(0xFF7F8BA3), RoundedCornerShape(5.dp)),
            contentAlignment = Alignment.Center,
        ) { if (on) AgIcon("check", size = 15.dp, tint = Color.White, stroke = 2.6f) }
        AgText(text, size = 15f, color = if (on) Ag.Muted else Ag.Ink, deco = if (on) TextDecoration.LineThrough else null, lh = 1.3f)
    }
}
