package org.sid.browser.agent

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.gestures.detectDragGestures
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.text.BasicText
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.draw.shadow
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.layout.LayoutCoordinates
import androidx.compose.ui.layout.onGloballyPositioned
import androidx.compose.ui.text.AnnotatedString
import androidx.compose.ui.text.SpanStyle
import androidx.compose.ui.text.buildAnnotatedString
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.withStyle
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import java.time.LocalDate
import java.time.format.DateTimeFormatter
import java.util.Locale

/* The Today pane: the day as a river with a "now" line, a digest of what happened while the person was away. */

private const val NOW_MIN = 15 * 60 + 12

private fun minutesOf(t: String): Int {
    val m = Regex("(\\d+):(\\d+)").find(t) ?: return 0
    val v = m.groupValues[1].toInt() * 60 + m.groupValues[2].toInt()
    return if (t.startsWith("Tomorrow")) v + 1440 else v
}

@Composable
private fun Rich(text: AnnotatedString, size: Float, color: Color, lh: Float) {
    BasicText(text, style = agStyle(size, 400, color, lh))
}

@Composable
internal fun TodayPane(st: AgentState, short: Boolean, dockSpace: Dp, modifier: Modifier = Modifier) {
    Column(
        modifier.fillMaxSize().verticalScroll(rememberScrollState()).padding(start = 14.dp, end = 14.dp, top = 4.dp, bottom = dockSpace + 20.dp),
        verticalArrangement = Arrangement.spacedBy(14.dp),
    ) {
        Row(Modifier.fillMaxWidth().padding(start = 4.dp, end = 4.dp, top = 2.dp), horizontalArrangement = Arrangement.SpaceBetween) {
            AgText("Today", size = if (short) 26f else 30f, weight = 790, ls = -.035f, lh = 1.2f, modifier = Modifier.alignByBaseline())
            AgText(LocalDate.now().format(DateTimeFormatter.ofPattern("EEEE, MMM d", Locale.ENGLISH)), size = 13f, color = Ag.Muted, lh = 1.4f, modifier = Modifier.alignByBaseline())
        }
        Digest(st)
        Row(Modifier.padding(start = 4.dp, end = 4.dp).offset(y = (-4).dp), horizontalArrangement = Arrangement.spacedBy(6.dp), verticalAlignment = Alignment.CenterVertically) {
            AgIcon("grip", size = 14.dp, tint = Ag.Muted)
            Rich(
                buildAnnotatedString {
                    append("Hold the handle and drag it to the ")
                    withStyle(SpanStyle(color = Color(0xFF9DB8FF), fontWeight = FontWeight.Bold)) { append("Sid orb") }
                    append(" below to hand it over.")
                },
                size = 12f, color = Ag.Muted, lh = 1.4f,
            )
        }
        River(st)
    }
}

@Composable
private fun Digest(st: AgentState) {
    val nd = st.attention.size
    val dn = st.finished.size
    val shape = RoundedCornerShape(22.dp)
    Row(
        Modifier.fillMaxWidth().clip(shape)
            .background(Brush.linearGradient(listOf(rgba(85, 132, 251, .2f), rgba(83, 210, 240, .08f))), shape)
            .border(1.dp, rgba(143, 173, 255, .24f), shape)
            .tap(scale = .98f) { st.goPane(2) }.padding(horizontal = 14.dp, vertical = 12.dp),
        horizontalArrangement = Arrangement.spacedBy(12.dp), verticalAlignment = Alignment.CenterVertically,
    ) {
        Box(Modifier.size(38.dp).clip(RoundedCornerShape(13.dp)).background(rgba(85, 132, 251, .28f)), contentAlignment = Alignment.Center) {
            AgIcon("route", size = 19.dp, tint = Color(0xFFB4C8FF))
        }
        Column(Modifier.weight(1f)) {
            AgText("While you were away", size = 12f, color = Ag.Muted, lh = 1.45f)
            val bold = SpanStyle(color = Color(0xFF9DB8FF), fontWeight = FontWeight.Bold)
            Rich(
                buildAnnotatedString {
                    when {
                        nd > 0 -> { withStyle(bold) { append("$nd to confirm") }; append(" waiting for you.") }
                        dn > 0 -> { append("Just finished "); withStyle(bold) { append("$dn") }; append(".") }
                        else -> { append("I sent the morning brief and sorted "); withStyle(bold) { append("12") }; append(" receipt emails.") }
                    }
                },
                size = 14f, color = Ag.Ink, lh = 1.45f,
            )
        }
        AgIcon("chev", size = 16.dp, tint = Ag.Muted)
    }
}

@Composable
private fun River(st: AgentState) {
    Column(
        Modifier.fillMaxWidth().drawBehind {
            val x = 21.dp.toPx()
            drawRect(
                Brush.verticalGradient(
                    0f to rgba(143, 173, 255, .05f), .1f to rgba(143, 173, 255, .3f), .9f to rgba(143, 173, 255, .3f), 1f to rgba(143, 173, 255, .05f),
                    startY = 6.dp.toPx(), endY = size.height - 6.dp.toPx(),
                ),
                topLeft = Offset(x, 6.dp.toPx()), size = Size(2.dp.toPx(), (size.height - 12.dp.toPx()).coerceAtLeast(0f)),
            )
        },
        verticalArrangement = Arrangement.spacedBy(10.dp),
    ) {
        var placed = false
        st.today.forEach { item ->
            if (!placed && minutesOf(item.time) > NOW_MIN) { NowRow(); placed = true }
            TodayRow(st, item)
        }
        if (!placed) NowRow()
    }
}

@Composable
private fun NowRow() {
    Row(
        Modifier.fillMaxWidth().height(26.dp).drawBehind {
            val x0 = 14.dp.toPx()
            drawRect(
                Brush.horizontalGradient(listOf(Color(0xFF53D2F0), Color(0x0053D2F0)), startX = x0, endX = size.width),
                topLeft = Offset(x0, size.height / 2f - .75.dp.toPx()), size = Size(size.width - x0, 1.5.dp.toPx()),
            )
        },
        verticalAlignment = Alignment.CenterVertically,
    ) {
        val shape = RoundedCornerShape(11.dp)
        Box(
            Modifier.height(22.dp).shadow(12.dp, shape, ambientColor = rgba(83, 210, 240, .6f), spotColor = rgba(83, 210, 240, .6f))
                .clip(shape).background(Color(0xFF53D2F0)).padding(horizontal = 10.dp),
            contentAlignment = Alignment.Center,
        ) { AgText("Now ${NOW_MIN / 60}:${(NOW_MIN % 60).toString().padStart(2, '0')}", size = 11.5f, weight = 800, color = Color(0xFF04202A), ls = .03f, lh = 1.1f, tnum = true) }
    }
}

@OptIn(ExperimentalLayoutApi::class)
@Composable
private fun TodayRow(st: AgentState, item: TodayItem) {
    val delegable = item.mission != null && !item.bySid && !item.done
    Box(Modifier.fillMaxWidth()) {
        // the dot on the river
        if (item.bySid) {
            Box(Modifier.align(Alignment.CenterStart).offset(x = 13.dp).size(16.dp).background(rgba(85, 132, 251, .3f), CircleShape).padding(3.dp).background(Color(0xFF5584FB), CircleShape))
        } else {
            Box(Modifier.align(Alignment.CenterStart).offset(x = 14.dp).size(14.dp).background(rgba(143, 173, 255, .35f), CircleShape).padding(2.dp).background(Ag.Paper, CircleShape))
        }
        Row(
            Modifier.padding(start = 46.dp).fillMaxWidth().alpha(if (item.done) .6f else 1f)
                .agCard(20.dp).padding(start = 14.dp, end = if (delegable) 6.dp else 10.dp, top = 12.dp, bottom = 12.dp),
            horizontalArrangement = Arrangement.spacedBy(10.dp), verticalAlignment = Alignment.CenterVertically,
        ) {
            Column(Modifier.weight(1f)) {
                AgText(item.title, size = 15f, weight = 700, ls = -.01f, lh = 1.35f)
                AgText(item.sub, size = 12.5f, color = Ag.Muted, lh = 1.4f, modifier = Modifier.padding(top = 1.dp))
                FlowRow(Modifier.padding(top = 6.dp), horizontalArrangement = Arrangement.spacedBy(5.dp), verticalArrangement = Arrangement.spacedBy(5.dp)) {
                    TgTag(item.time, 3)
                    TgTag(item.src, if (item.src == "Memory") 0 else 2)
                    if (item.bySid) TgTag(if (item.done) "Sid did it" else if (item.running) "Sid is on it" else "Sid does it on its own", 1)
                }
            }
            when {
                delegable -> {
                    GoButton("Hand over", false) { st.delegate(item) }
                    Grip(st, item)
                }
                item.running && !item.done -> GoButton("See mission", true) { st.goPane(2) }
                item.auto -> AgSwitch(item.autoOn, { st.toggleAuto(item.id) })
                item.done -> Box(Modifier.size(30.dp).background(rgba(47, 191, 126, .2f), CircleShape), contentAlignment = Alignment.Center) {
                    AgIcon("check", size = 16.dp, tint = Ag.Ok)
                }
            }
        }
    }
}

@Composable
private fun GoButton(label: String, quiet: Boolean, onClick: () -> Unit) {
    val shape = RoundedCornerShape(19.dp)
    Box(
        Modifier.height(38.dp).clip(shape)
            .background(if (quiet) rgba(255, 255, 255, .08f) else mix(Ag.Brand, Ag.Wash, .30f), shape)
            .then(if (quiet) Modifier else Modifier.border(1.dp, rgba(143, 173, 255, .4f), shape))
            .tap(onClick = onClick).padding(horizontal = 14.dp),
        contentAlignment = Alignment.Center,
    ) { AgText(label, size = 13.5f, weight = 720, color = if (quiet) Ag.Ink else Color.White, lh = 1.2f) }
}

/** The handle: hold it and drag the to-do onto Sid's orb in the dock. The flying chip is drawn by the home. */
@Composable
private fun Grip(st: AgentState, item: TodayItem) {
    var coords by remember { mutableStateOf<LayoutCoordinates?>(null) }
    var active by remember { mutableStateOf(false) }
    Box(
        Modifier.size(30.dp, 48.dp).clip(RoundedCornerShape(12.dp))
            .onGloballyPositioned { coords = it }
            .pointerInput(item.id) {
                detectDragGestures(
                    onDragStart = { off ->
                        active = true
                        st.dragTitle = item.title
                        coords?.let { st.dragAt = it.localToRoot(off) }
                    },
                    onDrag = { change, _ ->
                        change.consume()
                        coords?.let { st.dragAt = it.localToRoot(change.position) }
                    },
                    onDragEnd = {
                        val hit = st.catching
                        active = false
                        st.dragTitle = null
                        if (hit) st.delegate(item) else st.toast("Drop it on the Sid orb to hand it over", "Or tap “Hand over”")
                    },
                    onDragCancel = { active = false; st.dragTitle = null },
                )
            },
        contentAlignment = Alignment.Center,
    ) { AgIcon("grip", size = 18.dp, tint = if (active) Color.White else Ag.Muted) }
}
