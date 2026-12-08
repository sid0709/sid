package org.sid.browser.agent

import androidx.compose.animation.core.EaseInOut
import androidx.compose.animation.core.RepeatMode
import androidx.compose.animation.core.animateFloat
import androidx.compose.animation.core.infiniteRepeatable
import androidx.compose.animation.core.rememberInfiniteTransition
import androidx.compose.animation.core.tween
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.unit.dp

/* The cards of the missions pane that are not waiting for the person: running, queued, scheduled, finished. */

/** Text a finished mission can be found by in the record search. */
internal fun resText(res: Res?): String = when (res) {
    is Res.Rows -> res.title + " " + res.rows.joinToString(" ") { it.first + " " + it.second }
    is Res.Items -> res.title + " " + res.items.joinToString(" ")
    is Res.Summary -> res.lines.joinToString(" ") + " " + res.source
    null -> ""
}

/** `.hands`: the little window on what the mission is doing. Remote and queued missions have an icon instead of a page. */
@Composable
private fun Hands(m: Mission) {
    val shape = RoundedCornerShape(12.dp)
    val box = Modifier.size(96.dp, 68.dp).clip(shape)
    when {
        m.state == MState.Queued -> Box(box.background(rgba(255, 255, 255, .05f)).border(1.dp, rgba(14, 22, 36, .10f), shape), contentAlignment = Alignment.Center) {
            AgIcon("clock", size = 26.dp, tint = Color(0xFF2750D6))
        }
        m.device != Dev.Phone -> Box(box.background(rgba(255, 255, 255, .05f)).border(1.dp, rgba(14, 22, 36, .10f), shape), contentAlignment = Alignment.Center) {
            AgIcon(if (m.device == Dev.Mac) "desktop" else "cloud", size = 26.dp, tint = Color(0xFF2750D6))
        }
        else -> {
            val t = rememberInfiniteTransition(label = "sk")
            val a by t.animateFloat(1f, .5f, infiniteRepeatable(tween(700, easing = EaseInOut), RepeatMode.Reverse), label = "skp")
            Column(box.background(Color(0xFFEEF1F7)).border(1.dp, rgba(14, 22, 36, .10f), shape).padding(9.dp), verticalArrangement = Arrangement.spacedBy(7.dp)) {
                listOf(.7f to 14.dp, 1f to 8.dp, .5f to 8.dp).forEach { (w, h) ->
                    Box(Modifier.fillMaxWidth(w).height(h).alpha(a).clip(RoundedCornerShape(4.dp)).background(Color(0xFFD5DBE8)))
                }
            }
        }
    }
}

private fun devIcon(d: Dev) = when (d) { Dev.Mac -> "desktop"; Dev.Cloud -> "cloud"; Dev.Phone -> "phone" }

@OptIn(ExperimentalLayoutApi::class)
@Composable
internal fun RunCard(st: AgentState, m: Mission) {
    val remote = m.device != Dev.Phone
    val (txt, bg, fg) = stateChip(m.state, m.stepWait)
    val label = when (m.state) {
        MState.Queued -> m.queueNote.ifEmpty { "I'll start when the one before it finishes" }
        MState.Paused -> m.note.ifEmpty { "Paused" }
        else -> m.current.ifEmpty { "Getting ready" }
    }
    val sub = when {
        m.state == MState.Queued -> "I'll tell you when it's your turn"
        m.device == Dev.Mac -> "Working on MacBook Pro · your phone only gets requests to confirm"
        m.device == Dev.Cloud -> "Working on a server · keeps going if you turn your phone off"
        else -> (m.sites.firstOrNull()?.let { "$it · " } ?: "") + "A new agent tab · your tabs stay as they are"
    }
    MsCard(st, m.id) {
        MsHeader({
            StatusChip(txt + if (m.state == MState.Queued) "" else " ${m.done}/${m.stepCount}", bg, fg, dot = m.state == MState.Running)
        }) {
            Row(horizontalArrangement = Arrangement.spacedBy(5.dp), verticalAlignment = Alignment.CenterVertically) {
                AgIcon(devIcon(m.device), size = 14.dp, tint = Ag.Muted)
                AgText(devLabel(m), size = 12f, color = Ag.Muted, lh = 1.3f)
            }
        }
        AgText(m.title, size = 17f, weight = 700, ls = -.015f, lh = 1.35f)
        RouteStrip(m.phases, m::step, m.state)
        Row(horizontalArrangement = Arrangement.spacedBy(12.dp), verticalAlignment = Alignment.CenterVertically) {
            Hands(m)
            Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(3.dp)) {
                Row(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalAlignment = Alignment.CenterVertically) {
                    if (m.state == MState.Running) Spinner()
                    AgText(label, size = 14f, weight = 700, lh = 1.35f, modifier = Modifier.weight(1f, fill = false))
                }
                AgText(sub, size = 12f, color = Ag.Muted, lh = 1.4f)
            }
        }
        FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
            when (m.state) {
                MState.Queued -> {
                    AgBtn("Start now", { st.startNow(m) }, kind = BtnKind.Primary, icon = "play")
                    AgBtn("Cancel", { st.drop(m) }, kind = BtnKind.Danger)
                }
                MState.Running -> {
                    AgBtn("Pause", { st.pause(m) }, icon = "pause")
                    AgBtn("Stop", { st.stop(m) }, kind = BtnKind.Danger, icon = "stop")
                    if (!remote) AgBtn("See tab", { st.toast("Opening the agent tab", m.sites.firstOrNull() ?: "") })
                    AgBtn(if (remote) "Where to run" else "To Mac", { st.sheet = SheetKind.Where(-1, m) }, icon = "desktop")
                    AgBtn("Record", { st.sheet = SheetKind.Detail(m) })
                }
                MState.Paused -> {
                    AgBtn(if (m.stepWait) "Next step" else "Continue", { st.resume(m) }, kind = BtnKind.Primary, icon = "play")
                    AgBtn("Stop", { st.stop(m) }, kind = BtnKind.Danger)
                    AgBtn("See tab", { st.toast("Opening the agent tab", m.sites.firstOrNull() ?: "") })
                    AgBtn("Record", { st.sheet = SheetKind.Detail(m) })
                }
                else -> Unit
            }
        }
    }
}

// ---------------------------------------------------------------- schedules and watches

@OptIn(ExperimentalLayoutApi::class)
@Composable
internal fun SchedCard(st: AgentState, s: Sched) {
    val chipBg = if (s.on) rgba(85, 132, 251, .24f) else rgba(255, 255, 255, .07f)
    val chipFg = if (s.on) Color(0xFFA9C0FF) else Ag.Muted
    MsCard(st, "sched-${s.id}", modifier = Modifier.alpha(if (s.on) 1f else .62f)) {
        MsHeader({ StatusChip(if (s.watch) "Watching" else "Scheduled", chipBg, chipFg, icon = if (s.watch) "eye" else "reload") }) {
            AgText("${s.rule} · ${WHERE_LABEL.getValue(s.where)}", size = 12f, color = Ag.Muted, lh = 1.3f, maxLines = 1, ellipsis = true)
        }
        AgText(s.title, size = 17f, weight = 700, ls = -.015f, lh = 1.35f)
        AgText("Next · ${s.next}\nLast · ${s.last}", size = 13.5f, color = Ag.Muted, lh = 1.5f)
        Row(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalAlignment = Alignment.CenterVertically) {
            AgSwitch(s.on, { st.toggleSched(s.id) })
            AgBtn("Run now", { st.runSched(s) })
            AgBtn("Delete", { st.deleteSched(s.id) }, kind = BtnKind.Danger)
        }
    }
}

// ---------------------------------------------------------------- finished

@OptIn(ExperimentalLayoutApi::class)
@Composable
internal fun DoneCard(st: AgentState, m: Mission) {
    val (txt, bg, fg) = stateChip(m.state, false)
    MsCard(st, m.id) {
        MsHeader({ StatusChip(txt, bg, fg) }) { AgText(m.ago, size = 12f, color = Ag.Muted, lh = 1.3f) }
        AgText(m.title, size = 17f, weight = 700, ls = -.015f, lh = 1.35f)
        val res = m.res
        if (res != null) ResultView(res) else AgText("Stopped partway. What was done stays as it was.", size = 13.5f, color = Ag.Muted, lh = 1.5f)
        FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
            if (res is Res.Items) AgBtn("Copy list", { st.toast("Copied the list") }, icon = "copy")
            if (m.key == "club" && m.state == MState.Done) AgBtn("Cancel sign-up", { st.toast("Asked the club to cancel", "Concept demo: nothing was sent") }, icon = "undo")
            AgBtn("Record", { st.sheet = SheetKind.Detail(m) })
            AgBtn("Clear", { st.missions.removeAll { it.id == m.id } })
        }
    }
}

@OptIn(ExperimentalLayoutApi::class)
@Composable
internal fun HistCard(st: AgentState, h: Hist) {
    val (txt, bg, fg) = stateChip(MState.Done, false)
    MsCard(st, "hist-${h.id}") {
        MsHeader({ StatusChip(txt, bg, fg) }) { AgText(h.whenText, size = 12f, color = Ag.Muted, lh = 1.3f) }
        AgText(h.title, size = 17f, weight = 700, ls = -.015f, lh = 1.35f)
        AgText(h.res, size = 13.5f, color = Ag.Muted, lh = 1.5f)
        if (h.undo != null) FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            AgBtn("Undo", { st.toast("Undone", h.undo) }, icon = "undo")
        }
    }
}
