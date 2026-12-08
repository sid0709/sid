package org.sid.browser.agent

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
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.PathEffect
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp

/* The mission pass: a plan you can read at a glance (route, what it touches, how it runs), with a stub to slide. */

internal val WHEN_LABEL = mapOf(When.Now to "Now", When.Later to "Today 18:00", When.Daily to "Daily 08:30", When.Watch to "On change")
internal val WHEN_DESC = mapOf(When.Now to "Starts now", When.Later to "Starts today at 18:00", When.Daily to "Starts every day at 08:30", When.Watch to "Checks once a day and tells you when it changes")
internal val WHERE_LABEL = mapOf(Dev.Phone to "This phone", Dev.Mac to "Mac", Dev.Cloud to "Server")
internal val WHERE_ICON = mapOf(Dev.Phone to "phone", Dev.Mac to "desktop", Dev.Cloud to "cloud")
internal val WHERE_HINT = mapOf(Dev.Phone to "It may stop if the phone screen turns off", Dev.Mac to "Sid on your Mac carries on · the phone only gets requests to confirm", Dev.Cloud to "Runs on a server · fine if you turn the phone off")

/** The three amounts of freedom: label, icon and a line that tells what it means. */
internal val LEASH = listOf(
    Triple("Watch", "eye", "Stops after every step and shows you"),
    Triple("Ask first", "hand", "Always stops before anything that can't be undone"),
    Triple("Auto", "bolt", "Reads and fills in on its own"),
)

internal fun ellipsize(t: String, max: Int = 11): String = if (t.length > max) t.take(max - 1) + "…" else t

/** The `.pc` chip: what the plan touches. [kind] 0 plain, 1 memory, 2 stops and asks, 3 cannot be undone. */
@Composable
internal fun PcChip(text: String, icon: String, kind: Int = 0, dim: Boolean = false) {
    val (bg, fg) = when (kind) {
        1 -> (if (dim) rgba(255, 255, 255, .05f) else rgba(85, 132, 251, .22f)) to (if (dim) Color(0xFF7F8DAA) else Color(0xFFB4C8FF))
        2 -> rgba(255, 176, 32, .16f) to Color(0xFFFFCB6E)
        3 -> rgba(255, 139, 123, .14f) to Color(0xFFFFA99C)
        else -> rgba(255, 255, 255, .07f) to Color(0xFFCBD7F2)
    }
    Row(
        Modifier.height(28.dp).clip(RoundedCornerShape(14.dp)).background(bg).padding(horizontal = 10.dp),
        horizontalArrangement = Arrangement.spacedBy(5.dp), verticalAlignment = Alignment.CenterVertically,
    ) {
        AgIcon(icon, size = 14.dp, tint = fg)
        AgText(text, size = 12f, weight = 650, color = fg, lh = 1.2f)
    }
}

@OptIn(ExperimentalLayoutApi::class)
@Composable
internal fun PassCard(
    spec: PassSpec,
    onChange: (PassSpec) -> Unit,
    onSet: () -> Unit,
    onCancel: () -> Unit,
    onSlide: () -> Unit,
    modifier: Modifier = Modifier,
) {
    val shape = RoundedCornerShape(24.dp)
    Box(
        modifier.fillMaxWidth()
            .softShadow(14.dp, shape, .35f)
            .clip(shape)
            .background(Brush.linearGradient(listOf(Color(0xFF192A57), Color(0xFF111B35), Color(0xFF0E1730)), Offset(0f, 0f), Offset(260f, 1100f)))
            .drawBehind {
                val r = 110.dp.toPx()
                val c = Offset(size.width - 50.dp.toPx(), 40.dp.toPx())
                drawCircle(Brush.radialGradient(0f to rgba(83, 210, 240, .16f), .66f to Color.Transparent, center = c, radius = r * 1.414f), r, c)
            }
            .border(1.dp, rgba(143, 173, 255, .26f), shape),
    ) {
        Column(Modifier.padding(top = 14.dp, bottom = 12.dp), verticalArrangement = Arrangement.spacedBy(10.dp)) {
            Column(Modifier.padding(horizontal = 14.dp), verticalArrangement = Arrangement.spacedBy(10.dp)) {
                Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.SpaceBetween, verticalAlignment = Alignment.CenterVertically) {
                    Row(horizontalArrangement = Arrangement.spacedBy(6.dp), verticalAlignment = Alignment.CenterVertically) {
                        AgIcon("flag", size = 14.dp, tint = Color(0xFF8FB2FF))
                        AgText("MISSION PASS", size = 11f, weight = 800, color = Color(0xFF8FB2FF), ls = .14f, lh = 1.2f)
                    }
                    Row(
                        Modifier.height(32.dp).widthIn(max = 230.dp).clip(RoundedCornerShape(16.dp)).background(Ag.White08).tap(onClick = onSet).padding(start = 10.dp, end = 9.dp),
                        horizontalArrangement = Arrangement.spacedBy(6.dp), verticalAlignment = Alignment.CenterVertically,
                    ) {
                        AgIcon(WHERE_ICON.getValue(spec.where), size = 15.dp, tint = Color(0xFFDCE6FF))
                        AgText("${WHEN_LABEL.getValue(spec.whenK)} · ${WHERE_LABEL.getValue(spec.where)}", size = 12.5f, weight = 700, color = Color(0xFFDCE6FF), lh = 1.2f, maxLines = 1, ellipsis = true)
                        AgIcon("chev-d", size = 13.dp, tint = Color(0xFFDCE6FF).copy(alpha = .7f))
                    }
                }
                AgText(spec.title, size = 20f, weight = 760, lh = 1.3f, ls = -.02f)
                FlowRow(horizontalArrangement = Arrangement.spacedBy(4.dp), verticalArrangement = Arrangement.spacedBy(4.dp), modifier = Modifier.padding(top = 0.dp)) {
                    AgText(spec.can, size = 13f, color = Color(0xFFA8B8DC), lh = 1.5f)
                    if (spec.params.isNotEmpty()) TgTag(spec.params, 1)
                }
                RouteStrip(spec.phases, { StepS.Todo }, null, plan = true)
                FlowRow(horizontalArrangement = Arrangement.spacedBy(6.dp), verticalArrangement = Arrangement.spacedBy(6.dp)) {
                    PcChip(spec.site, "globe")
                    spec.mems.forEach { PcChip(it, "net", kind = 1) }
                    if (spec.gates > 0) PcChip(if (spec.gates == 1) "1 check" else "${spec.gates} checks", "hand", kind = 2)
                    if (spec.lock) PcChip("Can't be undone", "lock", kind = 3)
                    PcChip(spec.eta, "clock")
                }
                AgText("${WHEN_DESC.getValue(spec.whenK)} · ${WHERE_HINT.getValue(spec.where)}", size = 12f, color = Color(0xFF8E9DBD), lh = 1.45f)
            }
            // the perforation between the plan and the stub, with the two notches
            Box(
                Modifier.fillMaxWidth().padding(top = 4.dp).height(1.dp).drawBehind {
                    val y = size.height / 2f
                    drawLine(rgba(143, 173, 255, .3f), Offset(0f, y), Offset(size.width, y), 1.6.dp.toPx(), pathEffect = PathEffect.dashPathEffect(floatArrayOf(4.dp.toPx(), 3.dp.toPx())))
                    for (x in listOf(0f, size.width)) {
                        drawCircle(Color(0xFF070B16), 10.dp.toPx(), Offset(x, y))
                        drawCircle(rgba(143, 173, 255, .18f), 10.dp.toPx(), Offset(x, y), style = Stroke(1.dp.toPx()))
                    }
                },
            )
            Column(Modifier.padding(horizontal = 14.dp), verticalArrangement = Arrangement.spacedBy(10.dp)) {
                Column(verticalArrangement = Arrangement.spacedBy(6.dp)) {
                    AgText("How much to hand over", size = 12f, weight = 650, color = Ag.Muted, lh = 1.3f)
                    Seg3(LEASH.map { it.first }, spec.leash, { onChange(spec.copy(leash = it)) }, icons = LEASH.map { it.second })
                }
                SlideConfirm(if (spec.whenK == When.Now) "Slide to hand off" else if (spec.whenK == When.Watch) "Slide to start watching" else "Slide to schedule", onSlide)
                Box(
                    Modifier.align(Alignment.CenterHorizontally).height(36.dp).clip(RoundedCornerShape(18.dp)).tap(onClick = onCancel).padding(horizontal = 18.dp),
                    contentAlignment = Alignment.Center,
                ) { AgText("Cancel", size = 13f, weight = 650, color = Color(0xFF8E9DBD), lh = 1.2f, align = TextAlign.Center) }
            }
        }
    }
}
