package org.sid.browser.agent

import androidx.compose.animation.animateContentSize
import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.animation.core.tween
import androidx.compose.foundation.ExperimentalFoundationApi
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.gestures.snapping.rememberSnapFlingBehavior
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyRow
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.shadow
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import kotlinx.coroutines.delay

/* The cards of the missions pane that wait for the person: a decision to approve, options to choose from, a block. */

/** `.dc` / `.rc`: the card surface. It flashes once when the person is sent here from the Sid pane. */
@Composable
internal fun MsCard(
    st: AgentState,
    id: String,
    ring: Color = Ag.Line,
    ringWidth: Dp = 1.dp,
    glow: Color? = null,
    modifier: Modifier = Modifier,
    pad: Boolean = true,
    content: @Composable ColumnScope.() -> Unit,
) {
    val shape = RoundedCornerShape(24.dp)
    var shown by remember { mutableStateOf(false) }
    val flash = st.flashId == id
    LaunchedEffect(flash) {
        if (flash) {
            shown = true
            delay(150)
            shown = false
            st.flashId = null
        }
    }
    val fa by animateFloatAsState(if (shown) 1f else 0f, tween(if (shown) 0 else 1300), label = "flash")
    Column(
        modifier.fillMaxWidth()
            .then(if (glow != null) Modifier.shadow(14.dp, shape, clip = false, ambientColor = glow, spotColor = glow) else Modifier)
            .agCard(24.dp, line = ring, lineWidth = ringWidth)
            .border(2.dp, Color(0xFF53D2F0).copy(alpha = fa), shape)
            .then(if (pad) Modifier.padding(14.dp) else Modifier.padding(vertical = 14.dp)),
        verticalArrangement = Arrangement.spacedBy(10.dp),
        content = content,
    )
}

@Composable
internal fun MsHeader(left: @Composable () -> Unit, right: @Composable () -> Unit) {
    Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(8.dp), verticalAlignment = Alignment.CenterVertically) {
        left()
        Box(Modifier.weight(1f), contentAlignment = Alignment.CenterEnd) { right() }
    }
}

/** `.dc-site`: a lock and the site, or just text. */
@Composable
internal fun SiteText(site: String, icon: String? = "lock") {
    Row(horizontalArrangement = Arrangement.spacedBy(5.dp), verticalAlignment = Alignment.CenterVertically) {
        if (icon != null) AgIcon(icon, size = 13.dp, tint = Ag.Muted)
        AgText(site, size = 12f, color = Ag.Muted, lh = 1.3f, maxLines = 1, ellipsis = true)
    }
}

/** The title and the line under it: they sit closer than the other rows of the card. */
@Composable
internal fun MsTitle(title: String, sub: String? = null) {
    Column(verticalArrangement = Arrangement.spacedBy(6.dp)) {
        AgText(title, size = 17f, weight = 700, ls = -.015f, lh = 1.35f)
        if (!sub.isNullOrEmpty()) AgText(sub, size = 13.5f, color = Ag.Muted, lh = 1.5f)
    }
}

@Composable
private fun KeyRows(rows: List<Pair<String, String>>) {
    Column(Modifier.fillMaxWidth().clip(RoundedCornerShape(14.dp)).background(rgba(255, 255, 255, .05f)).padding(horizontal = 12.dp, vertical = 10.dp), verticalArrangement = Arrangement.spacedBy(6.dp)) {
        rows.forEach { (k, v) ->
            Row(horizontalArrangement = Arrangement.spacedBy(10.dp)) {
                AgText(k, size = 13.5f, color = Ag.Muted, modifier = Modifier.width(84.dp))
                AgText(v, size = 13.5f, weight = 600, modifier = Modifier.weight(1f))
            }
        }
    }
}

// ---------------------------------------------------------------- slide to approve

@OptIn(ExperimentalLayoutApi::class)
@Composable
internal fun DecisionCard(st: AgentState, m: Mission) {
    val c = m.confirm ?: return
    MsCard(st, m.id, rgba(255, 176, 32, .65f), 1.8.dp, glow = rgba(255, 176, 32, .12f)) {
        MsHeader({ StatusChip("Needs you", rgba(255, 176, 32, .20f), Color(0xFFFFC766)) }) { if (c.site.isNotEmpty()) SiteText(c.site) else SiteText(m.title, null) }
        MsTitle(c.title, m.title + if (c.body.isNotEmpty()) " · " + c.body else "")
        RouteStrip(m.phases, m::step, m.state)
        KeyRows(c.rows)
        if (c.notes.isNotEmpty()) {
            Column(verticalArrangement = Arrangement.spacedBy(2.dp)) {
                c.notes.forEach { n ->
                    Row(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                        AgText("•", size = 13.5f, lh = 1.5f)
                        AgText(n, size = 13.5f, lh = 1.5f, modifier = Modifier.weight(1f))
                    }
                }
            }
        }
        SlideConfirm("Slide to ${c.primary.lowercase()}", { st.approve(m) })
        FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
            c.others.forEach { (label, danger) ->
                AgBtn(label, { if (danger) st.drop(m) else st.toast("Opening the form so you can edit", m.sites.firstOrNull() ?: "") }, kind = if (danger) BtnKind.Danger else BtnKind.Normal)
            }
        }
    }
}

// ---------------------------------------------------------------- choose one of the options

private val TAG_LABEL = listOf("Memory", "Just said", "Page")

@OptIn(ExperimentalLayoutApi::class, ExperimentalFoundationApi::class)
@Composable
internal fun ChooseCard(st: AgentState, m: Mission, wide: Boolean) {
    BoxWithConstraints(Modifier.fillMaxWidth()) {
        val inner = maxWidth - 28.dp
        val optW = if (wide) minOf(300.dp, inner * .86f) else inner * .78f
        MsCard(st, m.id, rgba(255, 176, 32, .65f), 1.8.dp, glow = rgba(255, 176, 32, .12f), pad = false) {
            Column(Modifier.padding(horizontal = 14.dp), verticalArrangement = Arrangement.spacedBy(10.dp)) {
                MsHeader({ StatusChip("Needs you", rgba(255, 176, 32, .20f), Color(0xFFFFC766)) }) { SiteText(m.title, null) }
                MsTitle("Which one should I go with?", m.optBody)
                RouteStrip(m.phases, m::step, m.state)
            }
            val rowState = rememberLazyListState()
            LazyRow(
                state = rowState,
                flingBehavior = rememberSnapFlingBehavior(rowState),
                contentPadding = PaddingValues(start = 14.dp, end = 14.dp, top = 2.dp, bottom = 8.dp),
                horizontalArrangement = Arrangement.spacedBy(10.dp),
            ) {
                items(m.options) { o -> OptCard(o, optW) { st.pick(m, o) } }
            }
            Row(Modifier.padding(horizontal = 14.dp)) { AgBtn("Never mind", { st.drop(m) }, kind = BtnKind.Danger) }
        }
    }
}

@OptIn(ExperimentalLayoutApi::class)
@Composable
private fun OptCard(o: Opt, w: Dp, onPick: () -> Unit) {
    val shape = RoundedCornerShape(22.dp)
    var open by remember { mutableStateOf(false) }
    Column(
        Modifier.width(w)
            .then(if (o.primary) Modifier.shadow(12.dp, shape, clip = false, ambientColor = rgba(85, 132, 251, .24f), spotColor = rgba(85, 132, 251, .24f)) else Modifier)
            .clip(shape).background(Ag.Wash, shape)
            .border(if (o.primary) 1.8.dp else 1.dp, if (o.primary) rgba(143, 173, 255, .75f) else Ag.Line, shape)
            .padding(10.dp),
        verticalArrangement = Arrangement.spacedBy(8.dp),
    ) {
        Box {
            AgImg(o.ih)
            if (o.badge.isNotEmpty()) {
                Box(
                    Modifier.padding(8.dp).height(24.dp).clip(RoundedCornerShape(12.dp)).background(rgba(6, 10, 20, .7f)).padding(horizontal = 10.dp),
                    contentAlignment = Alignment.Center,
                ) { AgText(o.badge, size = 11.5f, weight = 760, color = Color.White, lh = 1.1f) }
            }
        }
        AgText(o.label, size = 17f, weight = 700, ls = -.015f, lh = 1.3f, modifier = Modifier.padding(start = 2.dp, end = 2.dp, top = 2.dp))
        FlowRow(Modifier.padding(horizontal = 2.dp), horizontalArrangement = Arrangement.spacedBy(6.dp), verticalArrangement = Arrangement.spacedBy(6.dp)) {
            o.meta.forEach {
                Box(Modifier.height(22.dp).clip(RoundedCornerShape(11.dp)).background(rgba(255, 255, 255, .07f)).padding(horizontal = 9.dp), contentAlignment = Alignment.Center) {
                    AgText(it, size = 11.5f, weight = 650, color = Ag.SoftText, lh = 1.1f)
                }
            }
        }
        AgText(
            o.fit, size = 13f, weight = 700, lh = 1.4f, modifier = Modifier.padding(horizontal = 2.dp),
            color = when (o.fitLevel) { 0 -> Color(0xFF7BDDAA); 1 -> Color(0xFFFFD38A); else -> Color(0xFFFFA99C) },
        )
        Column(Modifier.padding(horizontal = 2.dp).animateContentSize()) {
            Row(
                Modifier.height(32.dp).tap(scale = 1f) { open = !open },
                horizontalArrangement = Arrangement.spacedBy(6.dp), verticalAlignment = Alignment.CenterVertically,
            ) {
                AgText("Why this one?", size = 12.5f, weight = 700, color = Color(0xFF9DB8FF), lh = 1.2f)
                AgIcon("chev-d", size = 14.dp, tint = Color(0xFF9DB8FF), modifier = Modifier.graphicsLayer { rotationZ = if (open) 180f else 0f })
            }
            if (open) {
                Column(Modifier.padding(top = 2.dp, bottom = 4.dp), verticalArrangement = Arrangement.spacedBy(7.dp)) {
                    o.why.forEach { w ->
                        Row(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalAlignment = Alignment.Top) {
                            TgTag(TAG_LABEL[w.tag], w.tag)
                            AgText(w.text, size = 12.5f, color = if (w.neg) Color(0xFFFFB9AE) else Ag.SoftText, lh = 1.45f, modifier = Modifier.weight(1f))
                        }
                    }
                }
            }
        }
        AgBtn(
            "I'll go with this", onPick, Modifier.fillMaxWidth(), kind = if (o.primary) BtnKind.Primary else BtnKind.Normal,
            height = 46.dp, radius = 15.dp, size = 15f, bg = if (o.primary) null else rgba(255, 255, 255, .08f),
        )
    }
}

// ---------------------------------------------------------------- it cannot go on

private fun errChip(k: ErrKind): Pair<String, String> = when (k) {
    ErrKind.Login -> "lock" to "Login needed"
    ErrKind.Site -> "warn" to "Blocked"
    ErrKind.Net -> "wifi-off" to "Connection lost"
    ErrKind.Perm -> "scissors" to "Permission changed"
}

@OptIn(ExperimentalLayoutApi::class)
@Composable
internal fun BlockedCard(st: AgentState, m: Mission) {
    val e = m.err ?: return
    val (icon, label) = errChip(e.kind)
    MsCard(st, m.id, rgba(255, 107, 94, .6f), 1.8.dp, glow = rgba(255, 107, 94, .10f)) {
        MsHeader({ StatusChip(label, rgba(255, 107, 94, .18f), Color(0xFFFF9D8F), icon = icon) }) {
            SiteText(if (e.kind == ErrKind.Perm && e.node != null) st.node(e.node).name else m.sites.firstOrNull() ?: "", null)
        }
        MsTitle(e.title, e.why)
        RouteStrip(m.phases, m::step, m.state)
        Row(
            Modifier.fillMaxWidth().clip(RoundedCornerShape(14.dp)).background(rgba(47, 191, 126, .10f)).border(1.dp, rgba(47, 191, 126, .25f), RoundedCornerShape(14.dp)).padding(horizontal = 12.dp, vertical = 10.dp),
            horizontalArrangement = Arrangement.spacedBy(9.dp), verticalAlignment = Alignment.Top,
        ) {
            AgIcon("shield", size = 16.dp, tint = Ag.Ok, modifier = Modifier.padding(top = 1.dp))
            AgText(e.safe, size = 13f, color = Color(0xFFBFEBD3), lh = 1.45f, modifier = Modifier.weight(1f))
        }
        FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
            when (e.kind) {
                ErrKind.Perm -> AgBtn(e.primary, { st.reconnect(m) }, kind = BtnKind.Primary, icon = "link")
                ErrKind.Login -> AgBtn(e.primary, { st.toast("Opening your tab", "Sid never types passwords") }, kind = BtnKind.Primary, icon = "ext")
                else -> AgBtn(e.primary, { st.retry(m) }, kind = BtnKind.Primary, icon = "reload")
            }
            if (e.kind == ErrKind.Site || e.kind == ErrKind.Net) AgBtn("Do it in the tab myself", { st.toast("Opening your tab", "You can finish this one yourself") })
            AgBtn("Record", { st.sheet = SheetKind.Detail(m) })
            AgBtn("Drop it", { st.drop(m) }, kind = BtnKind.Danger)
        }
    }
}
