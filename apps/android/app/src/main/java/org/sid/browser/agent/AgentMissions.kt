package org.sid.browser.agent

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.layout.onGloballyPositioned
import androidx.compose.ui.layout.positionInParent
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import kotlin.math.roundToInt

/* The Missions pane: what waits for the person first, then what is running, what is scheduled, and the record. */

@Composable
internal fun MissionsPane(st: AgentState, short: Boolean, wide: Boolean, dockSpace: Dp, modifier: Modifier = Modifier) {
    val needs = st.attention
    val run = st.running
    val fin = st.finished.asReversed()
    val total = fin.size + st.hist.size
    var query by remember { mutableStateOf("") }
    val q = query.trim().lowercase()
    val scroll = rememberScrollState()
    val density = LocalDensity.current
    var schedY by remember { mutableIntStateOf(0) }
    var finY by remember { mutableIntStateOf(0) }
    LaunchedEffect(st.msScroll, schedY, finY) {
        val y = when (st.msScroll) { "sched" -> schedY; "fin" -> finY; else -> 0 }
        if (st.msScroll != null && y > 0) {
            scroll.animateScrollTo((y - with(density) { 8.dp.roundToPx() }).coerceAtLeast(0))
            st.msScroll = null
        }
    }

    Column(
        modifier.fillMaxSize().verticalScroll(scroll).padding(start = 14.dp, end = 14.dp, top = 4.dp, bottom = dockSpace + 20.dp),
        verticalArrangement = Arrangement.spacedBy(14.dp),
    ) {
        Row(Modifier.fillMaxWidth().padding(start = 4.dp, end = 4.dp, top = 2.dp), horizontalArrangement = Arrangement.SpaceBetween) {
            AgText("Missions", size = if (short) 26f else 30f, weight = 790, ls = -.035f, lh = 1.2f, modifier = Modifier.alignByBaseline())
            AgText(
                when {
                    needs.isNotEmpty() -> "${needs.size} need you"
                    run.isNotEmpty() -> "${run.size} in progress"
                    else -> "All quiet"
                },
                size = 13f, color = Ag.Muted, lh = 1.4f, modifier = Modifier.alignByBaseline(),
            )
        }

        Section("Your turn", needs.size) {
            if (needs.isEmpty()) EmptyRow("check", "Nothing is waiting for you", "Anything that needs a check shows up here first")
            needs.forEach { m ->
                when {
                    m.state == MState.Needs && m.options.isNotEmpty() -> ChooseCard(st, m, wide)
                    m.state == MState.Needs -> DecisionCard(st, m)
                    else -> BlockedCard(st, m)
                }
            }
        }

        Section("In progress", run.size) {
            if (run.isEmpty()) EmptyRow("route", "No missions in progress", "Drag something from Today, or tell Sid")
            run.forEach { RunCard(st, it) }
        }

        Section("Scheduled & watching", st.sched.size, Modifier.onGloballyPositioned { schedY = it.positionInParent().y.roundToInt() }) {
            if (st.sched.isEmpty()) EmptyRow("clock", "Nothing scheduled", "Pick “Daily” or “When it changes” on a mission pass and it gathers here")
            st.sched.forEach { SchedCard(st, it) }
        }

        Section("Finished", total, Modifier.onGloballyPositioned { finY = it.positionInParent().y.roundToInt() }) {
            if (total >= 3) SearchField(query) { query = it }
            fin.filter { q.isEmpty() || (it.title + " " + resText(it.res)).lowercase().contains(q) }.forEach { DoneCard(st, it) }
            st.hist.filter { q.isEmpty() || (it.title + " " + it.res).lowercase().contains(q) }.forEach { HistCard(st, it) }
        }
    }
}

@Composable
private fun Section(title: String, count: Int, modifier: Modifier = Modifier, content: @Composable () -> Unit) {
    Column(modifier, verticalArrangement = Arrangement.spacedBy(10.dp)) {
        SectionTitle(title, count)
        content()
    }
}

/** `.ms-q`: the search field of the record. */
@Composable
private fun SearchField(value: String, onChange: (String) -> Unit) {
    Row(
        Modifier.fillMaxWidth().height(42.dp).clip(RoundedCornerShape(21.dp)).background(Ag.Pill).padding(horizontal = 14.dp),
        horizontalArrangement = Arrangement.spacedBy(8.dp), verticalAlignment = Alignment.CenterVertically,
    ) {
        AgIcon("search", size = 18.dp, tint = Ag.Muted)
        Box(Modifier.weight(1f), contentAlignment = Alignment.CenterStart) {
            if (value.isEmpty()) AgText("Search the record", size = 15f, color = Ag.Muted, lh = 1.2f)
            BasicTextField(
                value = value, onValueChange = onChange, singleLine = true,
                textStyle = agStyle(15f, 400, Ag.Ink, 1.2f), cursorBrush = SolidColor(Ag.Accent),
                modifier = Modifier.fillMaxWidth(),
            )
        }
    }
}
