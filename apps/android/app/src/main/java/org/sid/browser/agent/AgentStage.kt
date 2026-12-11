package org.sid.browser.agent

import androidx.compose.animation.core.animateDpAsState
import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.animation.core.tween
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicText
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.drawWithContent
import androidx.compose.ui.graphics.BlendMode
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.CompositingStrategy
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.layout.layout
import androidx.compose.ui.text.SpanStyle
import androidx.compose.ui.text.buildAnnotatedString
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.text.withStyle
import androidx.compose.ui.unit.Constraints
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp

/* The Sid pane: the constellation, one line about what Sid is doing, and the thread of cards. */

internal fun devLabel(m: Mission): String = when (m.device) {
    Dev.Mac -> "On your Mac"
    Dev.Cloud -> "On a server"
    Dev.Phone -> "On this phone"
}

/** Places the child at its full height, [up] above the box's top, the way the prototype slides `.cn` up in focus mode. */
private fun Modifier.overhang(full: Dp, up: Dp): Modifier = layout { measurable, constraints ->
    val p = measurable.measure(Constraints.fixed(constraints.maxWidth, full.roundToPx()))
    layout(constraints.maxWidth, constraints.maxHeight) { p.place(0, -up.roundToPx()) }
}

@Composable
internal fun StagePane(st: AgentState, wide: Boolean, short: Boolean, dockSpace: Dp, modifier: Modifier = Modifier) {
    Column(modifier.fillMaxSize()) {
        Hero(st, wide, short)
        StatusLine(st)
        ThreadList(st, dockSpace, Modifier.weight(1f))
    }
}

@Composable
private fun Hero(st: AgentState, wide: Boolean, short: Boolean) {
    val full = if (wide) 290.dp else if (short) 196.dp else 236.dp
    val up = if (short) 44.dp else 58.dp
    val focus = st.focus
    val h by animateDpAsState(if (focus) 92.dp else full, tween(500, easing = AgEase), label = "heroH")
    val shift by animateDpAsState(if (focus) up else 0.dp, tween(500, easing = AgEase), label = "heroUp")
    val fade by animateFloatAsState(if (focus) 1f else 0f, tween(350), label = "heroFade")
    Box(Modifier.padding(horizontal = 12.dp).fillMaxWidth().height(h)) {
        Constellation(
            nodes = st.nodes, mems = st.mems, hot = st.hot, cut = st.cut.toSet(), orb = st.orb,
            modifier = Modifier.fillMaxWidth().overhang(full, shift),
            fade = fade,
            onNode = { id -> st.sheet = if (id == "mem") SheetKind.Memory else SheetKind.Node(id) },
            onCore = { st.xray = true },
        )
        Row(
            Modifier.align(Alignment.TopCenter).offset(y = (-6).dp).graphicsLayer { alpha = 1f - fade }
                .height(32.dp).clip(RoundedCornerShape(16.dp)).background(Ag.Pill)
                .tap { if (fade < .5f) st.xray = true }.padding(start = 10.dp, end = 12.dp),
            horizontalArrangement = Arrangement.spacedBy(5.dp), verticalAlignment = Alignment.CenterVertically,
        ) {
            AgIcon("scissors", size = 14.dp, tint = Ag.Muted)
            AgText("Edit connections", size = 12f, weight = 720, color = Ag.Muted, lh = 1.2f)
        }
    }
}

// ---------------------------------------------------------------- the line under the orb

@Composable
private fun StatusLine(st: AgentState) {
    val needs = st.attention.firstOrNull()
    val run = st.missions.firstOrNull { it.state == MState.Running }
    val paused = st.missions.firstOrNull { it.state == MState.Paused }
    Box(Modifier.fillMaxWidth().heightIn(min = 36.dp).padding(horizontal = 14.dp), contentAlignment = Alignment.Center) {
        when {
            needs != null -> Stt("Waiting for your OK", " · " + (needs.confirm?.title ?: needs.title), amber = true, icon = "hand", chev = true) { st.goPane(2) }
            run != null -> Stt(run.current.ifEmpty { "Getting ready" }, " · " + devLabel(run), spin = true)
            paused != null -> Stt("Paused", " · " + paused.title)
            !st.webOn -> Stt("Web is turned off", " · I can't start new missions", amber = true, chev = true) { st.xray = true }
            else -> Stt("", "Standing by · I'll start as soon as you call")
        }
    }
}

/** `.stt`: one line of status with an optional spinner, icon and chevron; amber when it needs a tap from the person. */
@Composable
private fun Stt(bold: String, rest: String, amber: Boolean = false, spin: Boolean = false, icon: String? = null, chev: Boolean = false, onClick: (() -> Unit)? = null) {
    val shape = RoundedCornerShape(16.dp)
    val base = Modifier.heightIn(min = 32.dp)
    val mod = when {
        amber -> base.clip(shape).background(rgba(255, 176, 32, .14f), shape).border(1.dp, rgba(255, 176, 32, .4f), shape).let { if (onClick != null) it.tap(onClick = onClick) else it }.padding(start = 10.dp, end = 12.dp)
        else -> base.padding(horizontal = 4.dp)
    }
    Row(mod, horizontalArrangement = Arrangement.spacedBy(8.dp), verticalAlignment = Alignment.CenterVertically) {
        if (spin) Spinner()
        if (icon != null) AgIcon(icon, size = 16.dp, tint = Color(0xFFFFD38A))
        val text = buildAnnotatedString {
            if (bold.isNotEmpty()) withStyle(SpanStyle(color = if (amber) Color(0xFFFFE2AE) else Ag.Ink, fontWeight = FontWeight.Bold)) { append(bold) }
            append(rest)
        }
        BasicText(text, style = agStyle(13.5f, 400, if (amber) Color(0xFFFFD38A) else Ag.Muted, 1.4f, align = TextAlign.Center), maxLines = 1, overflow = TextOverflow.Ellipsis, modifier = Modifier.weight(1f, fill = false))
        if (chev) AgIcon("chev", size = 16.dp, tint = Color(0xFFFFD38A))
    }
}

// ---------------------------------------------------------------- the thread of cards

@Composable
private fun ThreadList(st: AgentState, dockSpace: Dp, modifier: Modifier) {
    val list = rememberLazyListState()
    LaunchedEffect(st.thread.size) { if (st.thread.isNotEmpty()) list.animateScrollToItem(st.thread.lastIndex) }
    LazyColumn(
        modifier
            .graphicsLayer { compositingStrategy = CompositingStrategy.Offscreen }
            .drawWithContent {
                drawContent()
                drawRect(Brush.verticalGradient(listOf(Color.Transparent, Color.Black), startY = 0f, endY = 16.dp.toPx()), blendMode = BlendMode.DstIn)
            },
        state = list,
        contentPadding = PaddingValues(start = 14.dp, end = 14.dp, top = 6.dp, bottom = dockSpace + 22.dp),
        verticalArrangement = Arrangement.spacedBy(12.dp),
    ) {
        itemsIndexed(st.thread) { i, th -> ThreadItem(st, i, th) }
    }
}

@Composable
private fun ThreadItem(st: AgentState, i: Int, th: Th) {
    when (th) {
        is Th.Hello -> HelloCard(th.n, th.chips, { st.helloChip(it) }) { tag -> st.sheet = if (tag == "mode") SheetKind.Modes else SheetKind.Help }
        is Th.User -> UserBubble(th.text)
        is Th.Note -> NoteCard(th.text, th.chips) { st.noteChip(th.chips[it]) }
        is Th.Ask -> AskCard(th) { st.answerAsk(it) }
        is Th.Pass -> PassCard(
            spec = th.spec,
            onChange = { st.thread[i] = Th.Pass(it) },
            onSet = { st.sheet = SheetKind.Where(i) },
            onCancel = { st.cancelPass(i) },
            onSlide = { st.startPass(i) },
        )
        is Th.Live -> LiveCard(th.m) { st.focusMission(th.m.id) }
        is Th.MemQ -> MemQCard(th, onYes = { st.thread.removeAt(i); st.toast("I'll remember that", th.text) }, onNo = { st.thread.removeAt(i) })
        is Th.Answer -> AnswerCard(th) { st.toast("Opening $it…") }
    }
}
