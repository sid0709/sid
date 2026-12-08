package org.sid.browser.agent

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.shadow
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.unit.dp

/* The sheets about what Sid is connected to and what it remembers. */

private val APP_PERM = listOf("Read only", "Ask before writing", "Writes too")
private val WEB_PERM = listOf("View only", "Ask before typing", "Types on its own")

@Composable
internal fun NodeSheet(st: AgentState, id: String) {
    val n = st.node(id)
    val used = id in st.hot
    val labels = when (n.kind) { NodeKind.App -> APP_PERM; NodeKind.Web -> WEB_PERM; else -> null }
    val state = (if (!n.on) "Not connected" else if (used) "In use right now" else "Connected") + if (n.on && labels != null) " · ${labels[n.perm]}" else ""
    Row(horizontalArrangement = Arrangement.spacedBy(14.dp), verticalAlignment = Alignment.CenterVertically) {
        val ring = if (used) Modifier.shadow(14.dp, CircleShape, clip = false, ambientColor = rgba(83, 210, 240, .6f), spotColor = rgba(83, 210, 240, .6f)) else Modifier
        Box(
            Modifier.size(54.dp).then(ring).clip(CircleShape)
                .background(if (used) mix(Ag.Brand, Ag.Wash, .34f) else if (n.on) Ag.Wash else Color.Transparent, CircleShape)
                .border(if (used) 2.dp else if (n.on) 1.dp else 1.4.dp, if (used) Ag.Glow else if (n.on) Ag.Line else rgba(143, 173, 255, .3f), CircleShape),
            contentAlignment = Alignment.Center,
        ) { AgIcon(n.icon, size = 25.dp, tint = if (used) Color.White else if (n.on) Ag.Accent else Ag.Muted) }
        Column(Modifier.weight(1f)) {
            AgText(n.name, size = 19f, weight = 700, ls = -.02f, lh = 1.3f)
            AgText(state, size = 13f, color = if (used) Color(0xFF7BE0F6) else Ag.Muted, lh = 1.4f)
        }
        Box(Modifier.height(24.dp).clip(RoundedCornerShape(12.dp)).background(Ag.Wash).padding(horizontal = 10.dp), contentAlignment = Alignment.Center) {
            AgText(when (n.kind) { NodeKind.App -> "App"; NodeKind.Skill -> "Skill"; else -> "Web" }, size = 12f, weight = 700, color = Ag.Muted, lh = 1.1f)
        }
    }
    AgText(n.desc, size = 14.5f, color = Ag.SoftText, lh = 1.55f)
    if (n.on && labels != null) {
        Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
            AgText("What Sid can do", size = 12.5f, weight = 650, color = Ag.Muted, lh = 1.3f)
            Seg3(labels, n.perm, { st.setNode(id, true, perm = it) })
        }
    }
    if (n.last.isNotEmpty()) {
        Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
            AgText("Recently did", size = 12.5f, weight = 650, color = Ag.Muted, lh = 1.3f)
            Column(verticalArrangement = Arrangement.spacedBy(6.dp)) {
                n.last.forEach {
                    AgText(it, size = 13.5f, lh = 1.45f, modifier = Modifier.fillMaxWidth().clip(RoundedCornerShape(12.dp)).background(rgba(255, 255, 255, .05f)).padding(horizontal = 12.dp, vertical = 9.dp))
                }
            }
        }
    }
    NcBtns {
        if (n.on) NcBtn("Disconnect", { st.cutNode(id); st.sheet = null }, BtnKind.Danger, "scissors")
        else NcBtn("Connect", { st.connectNode(id); st.sheet = null }, BtnKind.Primary, "link")
        NcBtn("Close", { st.sheet = null })
    }
    Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(7.dp, Alignment.CenterHorizontally), verticalAlignment = Alignment.CenterVertically) {
        AgIcon("lock", size = 14.dp, tint = Ag.Muted)
        AgText("Payments and passwords are never used, whichever permission you pick.", size = 12.5f, color = Ag.Muted, lh = 1.4f, modifier = Modifier.weight(1f, fill = false))
    }
}

// ---------------------------------------------------------------- memory

@Composable
internal fun MemorySheet(st: AgentState) {
    ShTitle("Sid's memory", "${st.mems.count { it.on }}/${st.mems.size}", "These are what missions use. Turning one off or making Sid forget it takes effect right away.")
    Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
        if (st.mems.isEmpty()) AgText("No memories", size = 14f, color = Ag.Muted, lh = 1.4f, modifier = Modifier.padding(8.dp))
        st.mems.toList().forEachIndexed { i, m ->
            Row(
                Modifier.fillMaxWidth().clip(RoundedCornerShape(18.dp)).background(Ag.Wash).padding(start = 14.dp, end = 8.dp, top = 12.dp, bottom = 12.dp),
                horizontalArrangement = Arrangement.spacedBy(8.dp), verticalAlignment = Alignment.CenterVertically,
            ) {
                Column(Modifier.weight(1f).alpha(if (m.on) 1f else .5f).tap(scale = 1f) { st.sheet = SheetKind.MemEdit(m.id) }, verticalArrangement = Arrangement.spacedBy(1.dp)) {
                    AgText(m.text, size = 15f, weight = 700, ls = -.01f, lh = 1.35f)
                    if (m.detail.isNotEmpty()) AgText(m.detail, size = 13f, color = Ag.SoftText, lh = 1.4f)
                    AgText("${m.source} · ${usedText(m.uses)}", size = 12f, color = Ag.Muted, lh = 1.4f)
                }
                AgSwitch(m.on, { st.mems[i] = m.copy(on = it) })
                Box(Modifier.size(40.dp).clip(CircleShape).tap(scale = .9f) {
                    st.mems.removeAt(i)
                    st.toast("Forgot it", m.text, "Undo") { st.mems.add(i.coerceAtMost(st.mems.size), m) }
                }, contentAlignment = Alignment.Center) { AgIcon("trash", size = 19.dp, tint = Ag.Muted) }
            }
        }
    }
    SwitchRow("Don't remember this time", "When on, I won't save what I learn in this home", st.amnesia) {
        st.amnesia = it
        st.toast(if (it) "I won't remember this time" else "I remember again", if (it) "I won't use memories or save anything new" else "")
    }
}

private fun usedText(n: Int) = "used $n ${if (n == 1) "time" else "times"}"

private val MEM_USES = mapOf(
    "id" to listOf("Join One Plate Club"),
    "spice" to listOf("Pick tonight's dinner"),
    "quick" to listOf("Pick tonight's dinner"),
    "brief" to listOf("Dawn News summary"),
    "area" to listOf("Find nearby places"),
)

@OptIn(ExperimentalLayoutApi::class)
@Composable
internal fun MemEditSheet(st: AgentState, id: String) {
    val i = st.mems.indexOfFirst { it.id == id }
    if (i < 0) {
        LaunchedEffect(Unit) { st.sheet = SheetKind.Memory }
        return
    }
    val m = st.mems[i]
    var title by remember(id) { mutableStateOf(m.text) }
    var detail by remember(id) { mutableStateOf(m.detail) }
    ShTitle("Edit a memory", sub = "${m.source} · ${usedText(m.uses)}")
    Field("What Sid remembers", title) { title = it }
    if (m.detail.isNotEmpty()) Field("Details", detail) { detail = it }
    Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
        AgText("Where this is used", size = 12.5f, weight = 650, color = Ag.Muted, lh = 1.3f)
        FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
            (MEM_USES[id] ?: listOf("Not used anywhere yet")).forEach { PlainChip(it) }
        }
    }
    NcBtns {
        NcBtn("Save", {
            if (title.isNotBlank()) st.mems[i] = m.copy(text = title.trim(), detail = detail.trim())
            st.toast("Updated", title.trim())
            st.sheet = SheetKind.Memory
        }, BtnKind.Primary)
        NcBtn("Forget", {
            st.mems.removeAt(i)
            st.toast("Forgot it", m.text, "Undo") { st.mems.add(i.coerceAtMost(st.mems.size), m) }
            st.sheet = SheetKind.Memory
        }, BtnKind.Danger, "trash")
        NcBtn("Back to the list", { st.sheet = SheetKind.Memory })
    }
}

/** `.me-f`: a label over a rounded text field. */
@Composable
private fun Field(label: String, value: String, onChange: (String) -> Unit) {
    Column(verticalArrangement = Arrangement.spacedBy(6.dp)) {
        AgText(label, size = 12.5f, weight = 650, color = Ag.Muted, lh = 1.3f)
        Box(Modifier.fillMaxWidth().height(50.dp).clip(RoundedCornerShape(15.dp)).background(Ag.Pill).padding(horizontal = 16.dp), contentAlignment = Alignment.CenterStart) {
            BasicTextField(
                value = value, onValueChange = onChange, singleLine = true,
                textStyle = agStyle(16f, 400, Ag.Ink, 1.2f), cursorBrush = SolidColor(Ag.Accent), modifier = Modifier.fillMaxWidth(),
            )
        }
    }
}
