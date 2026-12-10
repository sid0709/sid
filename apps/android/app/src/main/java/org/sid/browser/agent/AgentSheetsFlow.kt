package org.sid.browser.agent

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.defaultMinSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.shape.CircleShape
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
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.unit.dp

/* The sheets about running a mission: when and where, and the record of what it did. */

private class WhenOpt(val k: When, val title: String, val sub: String, val icon: String)
private class WhereOpt(val k: Dev, val title: String, val sub: String, val extra: String, val icon: String)

private val WHENS = listOf(
    WhenOpt(When.Now, "Start now", "Starts as soon as possible", "bolt"),
    WhenOpt(When.Later, "Later", "Starts today at 18:00", "clock"),
    WhenOpt(When.Daily, "Every day", "Starts every day at 08:30", "reload"),
    WhenOpt(When.Watch, "Tell me when it changes", "Checks once a day and tells you when it changes", "eye"),
)

private val WHERES = listOf(
    WhereOpt(Dev.Phone, "This phone", "Fastest while you're watching", "It may stop if the phone screen turns off", "phone"),
    WhereOpt(Dev.Mac, "Mac", "MacBook Pro · connected", "Work happens on the Mac, your phone only gets requests to confirm", "desktop"),
    WhereOpt(Dev.Cloud, "Server", "Keeps going if you turn the phone off", "Sites that need a login are hard", "cloud"),
)

@Composable
internal fun WhereSheet(st: AgentState, k: SheetKind.Where) {
    val m = k.mission
    if (m != null) HandoffBody(st, m) else PassBody(st, k.threadIndex)
}

@Composable
private fun PassBody(st: AgentState, idx: Int) {
    val th = st.thread.getOrNull(idx) as? Th.Pass
    if (th == null) {
        LaunchedEffect(Unit) { st.sheet = null }
        return
    }
    val s = th.spec
    ShTitle("How should I take this on?", sub = s.title)
    ShGroup("When") {
        Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
            WHENS.forEach { w ->
                Rad(w.icon, w.title, w.sub, s.whenK == w.k, {
                    st.thread[idx] = Th.Pass(s.copy(whenK = w.k, where = if (w.k != When.Now && s.where == Dev.Phone) Dev.Cloud else s.where))
                })
            }
        }
    }
    ShGroup("Where") {
        Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
            WHERES.forEach { w ->
                val dis = w.k == Dev.Phone && s.whenK != When.Now
                Rad(
                    w.icon, w.title, w.sub, s.where == w.k,
                    { if (dis) st.toast("Scheduled and watching can't run on the phone", "Use the Mac or a server") else st.thread[idx] = Th.Pass(s.copy(where = w.k)) },
                    extra = if (dis) "Scheduled and watching can't run on the phone" else w.extra, dis = dis,
                )
            }
        }
    }
    if (s.where == Dev.Mac) MacMock(s.title)
    NcBtns { NcBtn("Done", { st.sheet = null }, BtnKind.Primary) }
}

@Composable
private fun HandoffBody(st: AgentState, m0: Mission) {
    val m = st.missions.firstOrNull { it.id == m0.id } ?: m0
    var pick by remember { mutableStateOf(m.device) }
    ShTitle("Where should it carry on?", sub = m.title)
    ShGroup("Where") {
        Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
            WHERES.forEach { w -> Rad(w.icon, w.title, w.sub, pick == w.k, { pick = w.k }, extra = w.extra) }
        }
    }
    if (pick == Dev.Mac) MacMock(m.title)
    Fine("shield", "What's been done so far carries on as it is. Things that can't be undone are always asked first, wherever it runs.")
    NcBtns {
        NcBtn("Move it here", {
            st.update(m.id) { it.copy(device = pick) }
            st.sheet = null
            st.toast(
                when (pick) { Dev.Phone -> "Carrying on on this phone"; Dev.Mac -> "Sid on your Mac carries on"; Dev.Cloud -> "Carrying on on a server" },
                "Your phone only gets requests to confirm (concept demo)",
            )
        }, BtnKind.Primary)
        NcBtn("Leave it", { st.sheet = null })
    }
}

/** `.mac-mock`: a tiny picture of Sid's window on the Mac, so "run it on the Mac" has a face. */
@Composable
private fun MacMock(title: String) {
    val shape = RoundedCornerShape(14.dp)
    Column(
        Modifier.fillMaxWidth().shadow(12.dp, shape, clip = false, ambientColor = Color.Black.copy(alpha = .4f), spotColor = Color.Black.copy(alpha = .4f))
            .clip(shape).background(Color(0xFF0B1226), shape).border(1.dp, rgba(143, 173, 255, .25f), shape),
    ) {
        Row(Modifier.fillMaxWidth().height(24.dp).background(Color(0xFF141C32)).padding(horizontal = 10.dp), horizontalArrangement = Arrangement.spacedBy(5.dp), verticalAlignment = Alignment.CenterVertically) {
            listOf(Color(0xFFFF6B5E), Color(0xFFFFBD2E), Color(0xFF27C93F)).forEach { Box(Modifier.size(8.dp).background(it, CircleShape)) }
            AgText("Sid · MacBook Pro", size = 10.5f, color = Ag.Muted, lh = 1.2f, modifier = Modifier.padding(start = 3.dp))
        }
        Row(Modifier.fillMaxWidth().defaultMinSize(minHeight = 92.dp)) {
            Column(Modifier.width(44.dp).background(Color(0xFF0E1630)).padding(vertical = 10.dp), horizontalAlignment = Alignment.CenterHorizontally, verticalArrangement = Arrangement.spacedBy(8.dp)) {
                SidMark(width = 12.dp, tint = Ag.Accent)
                listOf(true, false, false).forEach { on ->
                    Box(Modifier.size(18.dp, 6.dp).clip(RoundedCornerShape(3.dp)).background(if (on) Color(0xFF5584FB) else rgba(255, 255, 255, .12f)))
                }
            }
            Column(Modifier.weight(1f).padding(horizontal = 12.dp, vertical = 10.dp), verticalArrangement = Arrangement.spacedBy(7.dp)) {
                AgText(title, size = 12.5f, weight = 700, lh = 1.3f, maxLines = 1, ellipsis = true)
                Row(horizontalArrangement = Arrangement.spacedBy(6.dp), verticalAlignment = Alignment.CenterVertically) {
                    repeat(5) { i ->
                        val bar = Modifier.weight(1f).height(5.dp).clip(RoundedCornerShape(3.dp))
                        when {
                            i < 2 -> Box(bar.background(Color(0xFF5584FB)))
                            i == 2 -> Box(bar.background(Brush.horizontalGradient(listOf(Color(0xFF5584FB), Color(0xFF53D2F0)))))
                            else -> Box(bar.background(rgba(255, 255, 255, .12f)))
                        }
                    }
                }
                AgText(AgData.MAC_NOTE, size = 10.5f, color = Ag.Muted, lh = 1.4f)
            }
        }
    }
}

// ---------------------------------------------------------------- a mission's record

@Composable
private fun MdSection(title: String, content: @Composable () -> Unit) {
    Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
        AgText(title, size = 12.5f, weight = 700, color = Ag.Muted, ls = .04f, lh = 1.3f)
        content()
    }
}

@OptIn(ExperimentalLayoutApi::class)
@Composable
internal fun DetailSheet(st: AgentState, m0: Mission) {
    val m = st.missions.firstOrNull { it.id == m0.id } ?: m0
    val status = stateChip(m.state, false).first
    ShTitle(m.title, sub = listOf(status, m.ago, devLabel(m)).filter { it.isNotEmpty() }.joinToString(" · "))
    RouteStrip(m.phases, m::step, m.state)
    MdSection("Places seen") {
        Column(verticalArrangement = Arrangement.spacedBy(6.dp)) {
            m.sites.forEach { host ->
                Row(
                    Modifier.fillMaxWidth().clip(RoundedCornerShape(14.dp)).background(rgba(255, 255, 255, .05f)).padding(horizontal = 12.dp, vertical = 10.dp),
                    horizontalArrangement = Arrangement.spacedBy(10.dp), verticalAlignment = Alignment.CenterVertically,
                ) {
                    AgIcon("globe", size = 18.dp, tint = Ag.Accent)
                    Column {
                        AgText(host, size = 14f, lh = 1.3f)
                        AgText("Opened in an agent tab", size = 12f, color = Ag.Muted, lh = 1.3f)
                    }
                }
            }
        }
    }
    MdSection("What was done ${m.done.coerceAtMost(m.stepCount)}/${m.stepCount}") {
        Column(Modifier.fillMaxWidth().clip(RoundedCornerShape(14.dp)).background(rgba(255, 255, 255, .04f)).padding(12.dp), verticalArrangement = Arrangement.spacedBy(5.dp)) {
            m.labels.forEachIndexed { i, label ->
                val s = m.step(i)
                Row(horizontalArrangement = Arrangement.spacedBy(9.dp), verticalAlignment = Alignment.CenterVertically) {
                    Box(
                        Modifier.size(18.dp).clip(CircleShape).background(if (s == StepS.Done) Ag.Brand else Color.Transparent).border(if (s == StepS.Done) 0.dp else 1.6.dp, Ag.Line, CircleShape),
                        contentAlignment = Alignment.Center,
                    ) {
                        when (s) {
                            StepS.Done -> AgIcon("check", size = 11.dp, tint = Color.White, stroke = 3f)
                            StepS.Doing -> Spinner(Ag.Brand, 12.dp, 2.dp)
                            StepS.Todo -> Spacer(Modifier.size(0.dp))
                        }
                    }
                    AgText(label, size = 13.5f, weight = if (s == StepS.Doing) 650 else 400, color = if (s == StepS.Doing) Ag.Ink else Ag.Muted, lh = 1.35f)
                }
            }
        }
    }
    MdSection("What it used") {
        val used = m.use.mapNotNull { k -> if (k.startsWith("mem:")) st.mems.firstOrNull { it.id == k.removePrefix("mem:") }?.text else st.nodes.firstOrNull { it.id == k }?.name }
        FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) { used.forEach { PlainChip(it) } }
    }
    MdSection("What it left behind") {
        val trace = if (m.key == "club") (if (m.state == MState.Done) "Submitted once, after your OK · confirmation SAMPLE-0042" else "Nothing has been submitted yet")
        else if (m.state == MState.Done) "Only read, nothing was changed" else "Nothing has changed yet"
        Row(horizontalArrangement = Arrangement.spacedBy(10.dp)) {
            AgIcon("shield", size = 18.dp, tint = Ag.Ok, modifier = Modifier.padding(top = 1.dp))
            AgText("$trace\nYour own tabs were left alone.", size = 13.5f, color = Ag.SoftText, lh = 1.5f, modifier = Modifier.weight(1f))
        }
    }
    NcBtns { NcBtn("Close", { st.sheet = null }) }
}
