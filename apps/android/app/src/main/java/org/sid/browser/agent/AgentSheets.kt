package org.sid.browser.agent

import androidx.compose.animation.AnimatedVisibility
import androidx.compose.animation.core.tween
import androidx.compose.animation.slideInVertically
import androidx.compose.animation.slideOutVertically
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.gestures.detectTapGestures
import androidx.compose.foundation.gestures.detectVerticalDragGestures
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicText
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableFloatStateOf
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
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.text.SpanStyle
import androidx.compose.ui.text.buildAnnotatedString
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.withStyle
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.IntOffset
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import kotlin.math.roundToInt

/* The bottom sheet of the home and the small parts its contents share. */

@Composable
internal fun SheetHost(st: AgentState, wide: Boolean, navBottom: Dp, modifier: Modifier = Modifier) {
    var shown by remember { mutableStateOf<SheetKind?>(null) }
    st.sheet?.let { shown = it }
    BoxWithConstraints(modifier.fillMaxSize(), contentAlignment = Alignment.BottomCenter) {
        val cap = maxHeight * (if (wide) .84f else .88f)
        val shape = if (wide) RoundedCornerShape(28.dp) else RoundedCornerShape(topStart = 28.dp, topEnd = 28.dp)
        AnimatedVisibility(
            visible = st.sheet != null,
            enter = slideInVertically(tween(420, easing = AgEase)) { it + 40 },
            exit = slideOutVertically(tween(320, easing = AgEase)) { it + 40 },
        ) {
            var drag by remember { mutableFloatStateOf(0f) }
            val threshold = with(androidx.compose.ui.platform.LocalDensity.current) { 90.dp.toPx() }
            Column(
                (if (wide) Modifier.padding(bottom = 18.dp).width(minOf(520.dp, maxWidth)) else Modifier.fillMaxWidth())
                    .heightIn(max = cap)
                    .offset { IntOffset(0, drag.roundToInt()) }
                    .shadow(44.dp, shape, clip = false, ambientColor = Color.Black.copy(alpha = .55f), spotColor = Color.Black.copy(alpha = .55f))
                    .clip(shape).background(Ag.Sheet, shape)
                    .drawBehind { drawLine(rgba(150, 180, 255, .22f), Offset(24.dp.toPx(), .5f), Offset(size.width - 24.dp.toPx(), .5f), 1.dp.toPx()) }
                    .pointerInput(Unit) { detectTapGestures { } },
            ) {
                Box(
                    Modifier.fillMaxWidth().height(28.dp).pointerInput(Unit) {
                        detectVerticalDragGestures(
                            onDragEnd = { if (drag > threshold) st.sheet = null else drag = 0f },
                            onDragCancel = { drag = 0f },
                        ) { _, dy -> drag = (drag + dy).coerceAtLeast(0f) }
                    },
                    contentAlignment = Alignment.Center,
                ) { Box(Modifier.size(40.dp, 5.dp).clip(RoundedCornerShape(3.dp)).background(rgba(150, 180, 255, .35f))) }
                Column(
                    Modifier.weight(1f, fill = false).verticalScroll(rememberScrollState()).padding(start = 16.dp, end = 16.dp, bottom = navBottom + 22.dp),
                    verticalArrangement = Arrangement.spacedBy(14.dp),
                ) {
                    shown?.let { SheetBody(st, it) }
                }
            }
        }
    }
}

@Composable
private fun SheetBody(st: AgentState, kind: SheetKind) {
    when (kind) {
        is SheetKind.Where -> WhereSheet(st, kind)
        is SheetKind.Node -> NodeSheet(st, kind.id)
        is SheetKind.Memory -> MemorySheet(st)
        is SheetKind.MemEdit -> MemEditSheet(st, kind.id)
        is SheetKind.Detail -> DetailSheet(st, kind.m)
        is SheetKind.Help -> HelpSheet()
        is SheetKind.Intro -> IntroSheet(st)
        is SheetKind.Modes -> ModesSheet(st)
        is SheetKind.Confirm -> ConfirmSheet(st, kind)
    }
}

// ---------------------------------------------------------------- shared parts

/** `.sh-t`: the title of a sheet, with a quieter word after it and a line under it. */
@Composable
internal fun ShTitle(title: String, small: String? = null, sub: String? = null) {
    Column(verticalArrangement = Arrangement.spacedBy(4.dp), modifier = Modifier.padding(top = 2.dp)) {
        BasicText(
            buildAnnotatedString {
                append(title)
                if (small != null) withStyle(SpanStyle(fontSize = 14.sp, color = Ag.Muted, fontWeight = FontWeight.SemiBold)) { append("  $small") }
            },
            style = agStyle(21f, 700, Ag.Ink, 1.3f, ls = -.02f),
        )
        if (sub != null) AgText(sub, size = 14f, color = Ag.Muted, lh = 1.55f)
    }
}

/** `.ag-h5` and what follows it, kept closer together than the sheet's usual rhythm. */
@Composable
internal fun ShGroup(title: String, content: @Composable () -> Unit) {
    Column(Modifier.padding(top = 4.dp), verticalArrangement = Arrangement.spacedBy(10.dp)) {
        AgText(title, size = 12.5f, weight = 700, color = Ag.Muted, ls = .04f, lh = 1.3f, modifier = Modifier.padding(horizontal = 2.dp))
        content()
    }
}

@Composable
internal fun Fine(icon: String, text: String, modifier: Modifier = Modifier) {
    Row(modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(8.dp)) {
        AgIcon(icon, size = 15.dp, tint = Ag.Muted, modifier = Modifier.padding(top = 1.dp))
        AgText(text, size = 12.5f, color = Ag.Muted, lh = 1.5f, modifier = Modifier.weight(1f))
    }
}

/** `.nc-b .btn`: a full-width sheet button. */
@Composable
internal fun NcBtn(label: String, onClick: () -> Unit, kind: BtnKind = BtnKind.Normal, icon: String? = null) {
    AgBtn(label, onClick, Modifier.fillMaxWidth(), kind = kind, icon = icon, height = 50.dp, radius = 15.dp, size = 15f, iconSize = 19.dp)
}

@Composable
internal fun NcBtns(content: @Composable () -> Unit) {
    Column(verticalArrangement = Arrangement.spacedBy(10.dp)) { content() }
}

/** `.pc` without an icon: a small plain chip. */
@Composable
internal fun PlainChip(text: String) {
    Box(Modifier.height(28.dp).clip(RoundedCornerShape(14.dp)).background(rgba(255, 255, 255, .07f)).padding(horizontal = 10.dp), contentAlignment = Alignment.Center) {
        AgText(text, size = 12f, weight = 650, color = Color(0xFFCBD7F2), lh = 1.2f, maxLines = 1)
    }
}

/** `.ag-rad`: a choice with an icon, two lines of text and a radio on the right. */
@Composable
internal fun Rad(icon: String, title: String, sub: String, on: Boolean, onClick: () -> Unit, extra: String? = null, dis: Boolean = false) {
    val shape = RoundedCornerShape(18.dp)
    Row(
        Modifier.fillMaxWidth().alpha(if (dis) .5f else 1f).clip(shape)
            .background(if (on) mix(Ag.Brand, Ag.Wash, .18f) else Ag.Wash, shape)
            .border(if (on) 1.8.dp else 1.dp, if (on) rgba(143, 173, 255, .75f) else Ag.Line, shape)
            .tap(scale = .98f, onClick = onClick).padding(horizontal = 14.dp, vertical = 12.dp),
        horizontalArrangement = Arrangement.spacedBy(12.dp), verticalAlignment = Alignment.CenterVertically,
    ) {
        AgIcon(icon, size = 22.dp, tint = Ag.Accent)
        Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(1.dp)) {
            AgText(title, size = 15f, weight = 700, lh = 1.4f)
            AgText(sub, size = 12.5f, color = Ag.Muted, lh = 1.4f)
            if (extra != null) AgText(extra, size = 12.5f, color = Ag.SoftText, lh = 1.4f, modifier = Modifier.padding(top = 2.dp))
        }
        Box(
            Modifier.size(22.dp).clip(CircleShape).background(if (on) Ag.Brand else Color.Transparent).border(2.dp, if (on) Ag.Brand else Ag.Line, CircleShape),
            contentAlignment = Alignment.Center,
        ) { if (on) Box(Modifier.size(8.dp).background(Color.White, CircleShape)) }
    }
}

/** `.ag-row`: a line with a title, a note and a switch. */
@Composable
internal fun SwitchRow(title: String, note: String, on: Boolean, onChange: (Boolean) -> Unit) {
    Row(
        Modifier.fillMaxWidth().clip(RoundedCornerShape(18.dp)).background(Ag.Wash).padding(horizontal = 14.dp, vertical = 12.dp),
        horizontalArrangement = Arrangement.spacedBy(12.dp), verticalAlignment = Alignment.CenterVertically,
    ) {
        Column(Modifier.weight(1f)) {
            AgText(title, size = 14.5f, weight = 700, lh = 1.4f)
            AgText(note, size = 12.5f, color = Ag.Muted, lh = 1.4f)
        }
        AgSwitch(on, onChange)
    }
}

@Composable
internal fun ConfirmSheet(st: AgentState, k: SheetKind.Confirm) {
    ShTitle("Do you want to ${k.label.lowercase()}?", sub = "Some things can't be undone. Please check once more.")
    NcBtns {
        NcBtn(k.label, { st.sheet = null; k.onOk() }, BtnKind.Primary)
        NcBtn("Go back", { st.sheet = null })
    }
}
