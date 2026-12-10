package org.sid.browser.agent

import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicText
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.shadow
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.PathEffect
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.graphics.drawscope.rotate
import androidx.compose.ui.text.SpanStyle
import androidx.compose.ui.text.buildAnnotatedString
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.withStyle
import androidx.compose.ui.unit.dp
import kotlin.math.cos
import kotlin.math.sin

/* The sheets that explain: the first run, the gesture guide, the three modes of a tab. */

// ---------------------------------------------------------------- first run

private class EyeOpt(val title: String, val sub: String, val icon: String)

private val EYE = listOf(
    EyeOpt("All agent tabs", "Recommended · speaks up first when it can help", "eye"),
    EyeOpt("Ask for each site", "Asks permission on a site you visit for the first time", "lock"),
    EyeOpt("Only when I call", "Never speaks up first", "hand"),
)

@Composable
internal fun IntroSheet(st: AgentState) {
    Box(Modifier.fillMaxWidth().padding(top = 16.dp, bottom = 10.dp), contentAlignment = Alignment.Center) { AgOrb(84.dp, state = OrbState.Idle) }
    AgText("Sid helps with this mode's tabs", size = 22f, weight = 700, ls = -.02f, lh = 1.3f, align = TextAlign.Center, modifier = Modifier.fillMaxWidth())
    Column(verticalArrangement = Arrangement.spacedBy(10.dp)) {
        listOf(
            Triple("eye", "Eyes", "Sees the tabs in this mode. Never sees private tabs."),
            Triple("net", "Memory", "Remembers only what you allow. You can edit or forget it anytime."),
            Triple("hand", "Hands", "Takes on missions and does them for you. Always asks before anything that can't be undone."),
        ).forEach { (icon, b, text) ->
            Row(horizontalArrangement = Arrangement.spacedBy(12.dp)) {
                AgIcon(icon, size = 22.dp, tint = Ag.Accent, modifier = Modifier.padding(top = 2.dp))
                Column {
                    AgText(b, size = 15f, weight = 700, lh = 1.4f)
                    AgText(text, size = 14f, color = Ag.SoftText, lh = 1.5f)
                }
            }
        }
    }
    ShGroup("How far can Sid's eyes see?") {
        Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
            EYE.forEachIndexed { i, o -> Rad(o.icon, o.title, o.sub, st.eye == i, { st.eye = i }) }
        }
    }
    Fine("lock", "You can change this later in Settings.")
    NcBtns { NcBtn("Get started", { st.sheet = null }, BtnKind.Primary) }
}

// ---------------------------------------------------------------- gesture guide

@Composable
internal fun HelpSheet() {
    ShTitle("Gesture guide", sub = "Sid has only five gestures, and each means the same everywhere.")
    Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
        listOf(
            Triple("Tap", "Choose or open", 0),
            Triple("Press and hold", "More options · on the Sid button it opens a menu, on a paragraph it selects, on a link it previews", 1),
            Triple("Drag to the orb", "Hand over · drop a to-do's handle on the orb to hand it over", 2),
            Triple("Slide all the way", "Confirm · for things that are hard to undo, like handing off and approving", 3),
            Triple("Swipe across", "Cut · swipe across a line on the connection map to cut it", 4),
        ).forEach { (title, text, kind) ->
            Row(
                Modifier.fillMaxWidth().clip(RoundedCornerShape(18.dp)).background(Ag.Wash).padding(horizontal = 14.dp, vertical = 12.dp),
                horizontalArrangement = Arrangement.spacedBy(14.dp), verticalAlignment = Alignment.CenterVertically,
            ) {
                Glyph(kind)
                Column(Modifier.weight(1f)) {
                    AgText(title, size = 15f, weight = 700, lh = 1.4f)
                    AgText(text, size = 13f, color = Ag.SoftText, lh = 1.45f)
                }
            }
        }
    }
    Fine("hand", "If dragging is hard, turn on “Buttons instead of sliding” in Settings. Every gesture has a button.")
}

/** `.hg`: a 56dp tile with a small drawing of the gesture. */
@Composable
private fun Glyph(kind: Int) {
    Canvas(Modifier.size(56.dp).clip(RoundedCornerShape(16.dp)).background(rgba(255, 255, 255, .05f))) {
        val c = center
        val acc = Ag.Accent
        val soft = rgba(143, 173, 255, .25f)
        fun dp(v: Float) = v.dp.toPx()
        when (kind) {
            0 -> {
                drawCircle(rgba(143, 173, 255, .12f), dp(19f), c)
                drawCircle(soft, dp(13f), c)
                drawCircle(acc, dp(7f), c)
            }
            1 -> {
                drawCircle(soft, dp(13f), c)
                drawCircle(acc, dp(8f), c)
                drawCircle(rgba(143, 173, 255, .6f), dp(19f), c, style = Stroke(dp(2f), pathEffect = PathEffect.dashPathEffect(floatArrayOf(dp(4f), dp(3f)))))
            }
            2 -> {
                val a = Offset(c.x - dp(13f), c.y - dp(11f))
                val ang = Math.toRadians(38.0)
                val b = Offset(a.x + dp(28f) * cos(ang).toFloat(), a.y + dp(28f) * sin(ang).toFloat())
                drawLine(Brush.linearGradient(listOf(rgba(143, 173, 255, .1f), acc), a, b), a, b, dp(2f), StrokeCap.Round)
                drawCircle(acc, dp(4.5f), a)
                val o = Offset(c.x + dp(10.5f), c.y + dp(10.5f))
                drawCircle(Brush.radialGradient(0f to Color(0xFFD4E3FF), .6f to Color(0xFF5584FB), 1f to Color(0xFF17297A), center = Offset(o.x - dp(2f), o.y - dp(2.5f)), radius = dp(9f)), dp(7f), o)
            }
            3 -> {
                val left = c.x - dp(19f)
                drawRoundRect(soft, Offset(left, c.y - dp(7f)), Size(dp(38f), dp(14f)), CornerRadius(dp(7f)))
                drawCircle(acc, dp(6f), Offset(left + dp(7f), c.y))
                val p = Path().apply {
                    val x0 = left + dp(19f)
                    val y0 = c.y - dp(7f) + dp(2f)
                    fun pt(fx: Float, fy: Float) = Offset(x0 + dp(14f) * fx, y0 + dp(10f) * fy)
                    moveTo(pt(0f, .28f).x, pt(0f, .28f).y)
                    listOf(.58f to .28f, .58f to 0f, 1f to .5f, .58f to 1f, .58f to .72f, 0f to .72f).forEach { (fx, fy) -> lineTo(pt(fx, fy).x, pt(fx, fy).y) }
                    close()
                }
                drawPath(p, Brush.horizontalGradient(listOf(Color.Transparent, rgba(143, 173, 255, .8f)), startX = left + dp(19f), endX = left + dp(33f)))
            }
            else -> {
                val ang = Math.toRadians(-24.0)
                val d = Offset(dp(18f) * cos(ang).toFloat(), dp(18f) * sin(ang).toFloat())
                drawLine(rgba(143, 173, 255, .5f), c - d, c + d, dp(2f), StrokeCap.Round)
                rotate(24f, c) {
                    drawRoundRect(rgba(83, 210, 240, .5f), Offset(c.x - dp(3.5f), c.y - dp(16f)), Size(dp(7f), dp(32f)), CornerRadius(dp(3.5f)))
                    drawRoundRect(Color.White, Offset(c.x - dp(1.5f), c.y - dp(15f)), Size(dp(3f), dp(30f)), CornerRadius(dp(1.5f)))
                }
            }
        }
    }
}

// ---------------------------------------------------------------- the three modes

@Composable
internal fun ModesSheet(st: AgentState) {
    Column(Modifier.padding(top = 2.dp), verticalArrangement = Arrangement.spacedBy(6.dp)) {
        AgText("Three modes for a tab", size = 21f, weight = 700, ls = -.02f, lh = 1.3f)
        val b = SpanStyle(color = Ag.Ink, fontWeight = FontWeight.Bold)
        BasicText(
            buildAnnotatedString {
                append("A mode decides ")
                withStyle(b) { append("what Sid sees") }; append(", ")
                withStyle(b) { append("what it remembers") }; append(" and ")
                withStyle(b) { append("what it can do") }
                append(". Every tab shows it with its screen colour and the eye mark.")
            },
            style = agStyle(14f, 400, Ag.Muted, 1.55f),
        )
    }
    Column(verticalArrangement = Arrangement.spacedBy(10.dp)) {
        ModeCard(
            "grid", "Regular", cur = false, agent = false,
            dot = { Box(Modifier.size(10.dp).background(Brush.linearGradient(listOf(Color(0xFFC9D3E6), Color(0xFF8FA0BF))), CircleShape)) },
            rows = listOf(
                Triple("eye", "Look", "Reads this page only when you call"),
                Triple("net", "Remember", "Doesn't save anything"),
                Triple("hand", "Do", "Answers your questions, and asks first when you hand something over"),
            ),
        )
        ModeCard(
            "mask", "Private", cur = false, agent = false, iconTint = Color(0xFF8C74F0),
            dot = { Box(Modifier.size(10.dp).shadow(4.dp, CircleShape, clip = false, ambientColor = rgba(140, 116, 240, .6f), spotColor = rgba(140, 116, 240, .6f)).background(Color(0xFF8C74F0), CircleShape)) },
            rows = listOf(
                Triple("eye-off", "Look", "Can't see"),
                Triple("net", "Remember", "Leaves nothing behind"),
                Triple("hand", "Do", "Can't do anything"),
            ),
        )
        ModeCard(
            "sid", "Agent", cur = true, agent = true,
            dot = { Box(Modifier.size(10.dp).shadow(6.dp, CircleShape, clip = false, ambientColor = Ag.Glow, spotColor = Ag.Glow).background(Ag.Glow, CircleShape)) },
            rows = listOf(
                Triple("eye", "Look", "Always sees this mode's tabs"),
                Triple("net", "Remember", "Only what you allow"),
                Triple("hand", "Do", "Takes on missions for you. Asks first before anything that can't be undone"),
            ),
        )
    }
    NcBtns { NcBtn("Got it", { st.sheet = null }) }
}

@Composable
private fun ModeCard(icon: String, name: String, cur: Boolean, agent: Boolean, dot: @Composable () -> Unit, rows: List<Triple<String, String, String>>, iconTint: Color = Ag.Accent) {
    val shape = RoundedCornerShape(20.dp)
    Column(
        Modifier.fillMaxWidth().clip(shape)
            .background(if (agent) Brush.linearGradient(listOf(mix(Ag.Brand, Ag.Wash, .16f), Ag.Wash)) else Brush.linearGradient(listOf(Ag.Wash, Ag.Wash)), shape)
            .border(if (cur) 2.dp else 1.dp, if (cur) Ag.Brand else Ag.Line, shape).padding(horizontal = 14.dp, vertical = 12.dp),
    ) {
        Row(Modifier.padding(bottom = 4.dp), horizontalArrangement = Arrangement.spacedBy(8.dp), verticalAlignment = Alignment.CenterVertically) {
            dot()
            if (icon == "sid") SidMark(width = 16.dp, tint = iconTint) else AgIcon(icon, size = 20.dp, tint = iconTint)
            AgText(name, size = 16f, weight = 700, lh = 1.3f)
            if (cur) {
                Box(Modifier.weight(1f), contentAlignment = Alignment.CenterEnd) {
                    Box(Modifier.height(22.dp).clip(RoundedCornerShape(10.dp)).background(rgba(85, 132, 251, .16f)).padding(horizontal = 9.dp), contentAlignment = Alignment.Center) {
                        AgText("Now", size = 11.5f, weight = 760, color = Ag.Accent, lh = 1.1f)
                    }
                }
            }
        }
        rows.forEach { (ic, label, text) ->
            Row(Modifier.padding(vertical = 6.dp), horizontalArrangement = Arrangement.spacedBy(10.dp)) {
                AgIcon(ic, size = 17.dp, tint = Ag.Muted, modifier = Modifier.padding(top = 2.dp))
                Column {
                    AgText(label, size = 12f, weight = 700, color = Ag.Ink, ls = .04f, lh = 1.3f)
                    AgText(text, size = 13.5f, color = Ag.Muted, lh = 1.45f)
                }
            }
        }
    }
}
