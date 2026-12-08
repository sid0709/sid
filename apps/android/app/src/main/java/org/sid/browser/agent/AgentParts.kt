package org.sid.browser.agent

import androidx.compose.animation.core.animateDpAsState
import androidx.compose.animation.core.tween
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.aspectRatio
import androidx.compose.foundation.layout.defaultMinSize
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicText
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.shadow
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.text.SpanStyle
import androidx.compose.ui.text.buildAnnotatedString
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.withStyle
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp

/* Small controls shared by the panes and the sheets: status chips, tags, buttons, the 3-way switch, the sample picture. */

/** The `.ms-st` status chip. */
@Composable
internal fun StatusChip(text: String, bg: Color, fg: Color, modifier: Modifier = Modifier, icon: String? = null, dot: Boolean = false) {
    Row(
        modifier.height(24.dp).clip(RoundedCornerShape(12.dp)).background(bg).padding(horizontal = 10.dp),
        horizontalArrangement = Arrangement.spacedBy(6.dp), verticalAlignment = Alignment.CenterVertically,
    ) {
        if (dot) Dot(fg, 7.dp)
        if (icon != null) AgIcon(icon, size = 14.dp, tint = fg)
        AgText(text, size = 12f, weight = 720, color = fg, lh = 1.2f, tnum = true)
    }
}

internal fun stateChip(state: MState, stepWait: Boolean = false): Triple<String, Color, Color> = when {
    stepWait -> Triple("Step done", rgba(255, 255, 255, .10f), Ag.Ink)
    state == MState.Running -> Triple("Running", rgba(85, 132, 251, .24f), Color(0xFFA9C0FF))
    state == MState.Paused -> Triple("Paused", rgba(255, 255, 255, .10f), Ag.Ink)
    state == MState.Needs -> Triple("Needs you", rgba(255, 176, 32, .20f), Color(0xFFFFC766))
    state == MState.Done -> Triple("Done", rgba(47, 191, 126, .20f), Color(0xFF7BDDAA))
    state == MState.Stopped -> Triple("Stopped", rgba(255, 255, 255, .07f), Ag.Muted)
    state == MState.Queued -> Triple("Queued", rgba(255, 255, 255, .10f), Ag.Ink)
    else -> Triple("Blocked", rgba(255, 107, 94, .18f), Color(0xFFFF9D8F))
}

/** The `.tg` tag: kind 0 memory, 1 "just said", 2 page, 3 plain, 4 time. */
@Composable
internal fun TgTag(text: String, kind: Int, modifier: Modifier = Modifier) {
    val (bg, fg) = when (kind) {
        0 -> rgba(85, 132, 251, .22f) to Color(0xFFA9C0FF)
        1 -> rgba(47, 191, 126, .18f) to Color(0xFF7BDDAA)
        2 -> rgba(255, 255, 255, .08f) to Color(0xFFB6C2DD)
        else -> Ag.Wash to Ag.Muted
    }
    Box(modifier.height(21.dp).clip(RoundedCornerShape(11.dp)).background(bg).padding(horizontal = 8.dp), contentAlignment = Alignment.Center) {
        AgText(text, size = 11.5f, weight = 720, color = fg, lh = 1.1f)
    }
}

internal enum class BtnKind { Normal, Primary, Danger }

/** The `.btn.sm` pill button (and, with [height] 50, the wide `.btn`). */
@Composable
internal fun AgBtn(
    label: String,
    onClick: () -> Unit,
    modifier: Modifier = Modifier,
    kind: BtnKind = BtnKind.Normal,
    icon: String? = null,
    height: Dp = 40.dp,
    radius: Dp = 20.dp,
    size: Float = 13.5f,
    padH: Dp = 14.dp,
    bg: Color? = null,
    iconSize: Dp = 16.dp,
) {
    val fg = when (kind) { BtnKind.Primary -> Color.White; BtnKind.Danger -> Ag.Danger; else -> Ag.Ink }
    val fill = bg ?: if (kind == BtnKind.Primary) Ag.Brand else Ag.Wash
    Row(
        modifier.height(height).clip(RoundedCornerShape(radius)).background(fill).tap(onClick = onClick).padding(horizontal = padH),
        horizontalArrangement = Arrangement.spacedBy(8.dp, Alignment.CenterHorizontally), verticalAlignment = Alignment.CenterVertically,
    ) {
        if (icon != null) AgIcon(icon, size = iconSize, tint = fg)
        AgText(label, size = size, weight = 700, color = fg, lh = 1.2f)
    }
}

/** The 3-way switch with a knob that springs from one side to the other (leash, permissions). */
@Composable
internal fun Seg3(labels: List<String>, selected: Int, onSelect: (Int) -> Unit, modifier: Modifier = Modifier, icons: List<String>? = null) {
    val shape = RoundedCornerShape(16.dp)
    BoxWithConstraints(modifier.fillMaxWidth().clip(shape).background(Ag.White07).padding(3.dp)) {
        val n = labels.size
        val cell = (maxWidth - 2.dp * (n - 1)) / n
        val x by animateDpAsState((cell + 2.dp) * selected, tween(450, easing = AgSpring), label = "knob")
        Box(
            Modifier.offset(x = x).width(cell).height(42.dp)
                .shadow(8.dp, RoundedCornerShape(13.dp), ambientColor = rgba(85, 132, 251, .5f), spotColor = rgba(85, 132, 251, .5f))
                .clip(RoundedCornerShape(13.dp))
                .background(Brush.linearGradient(listOf(Color(0xFF3A60DA), Ag.Brand))),
        )
        Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(2.dp)) {
            labels.forEachIndexed { i, l ->
                val on = i == selected
                Row(
                    Modifier.width(cell).height(42.dp).tap(scale = 1f) { onSelect(i) }.padding(horizontal = 4.dp),
                    horizontalArrangement = Arrangement.spacedBy(5.dp, Alignment.CenterHorizontally), verticalAlignment = Alignment.CenterVertically,
                ) {
                    if (icons != null) AgIcon(icons[i], size = 15.dp, tint = if (on) Color.White else Ag.Muted)
                    AgText(l, size = 13f, weight = 700, color = if (on) Color.White else Ag.Muted, lh = 1.2f, align = TextAlign.Center)
                }
            }
        }
    }
}

/** The sample picture of the prototype (`.w-img`): a hue gradient, a mountain line and a pale sun. */
@Composable
internal fun AgImg(ih: Int, modifier: Modifier = Modifier, ratio: Float = 16f / 9f, radius: Dp = 14.dp) {
    val shape = RoundedCornerShape(radius)
    Canvas(modifier.fillMaxWidth().aspectRatio(ratio).clip(shape)) {
        val w = size.width
        val h = size.height
        drawRect(Brush.linearGradient(listOf(Color.hsl(ih.toFloat(), .72f, .64f), Color.hsl((ih + 46).toFloat() % 360f, .62f, .38f)), Offset.Zero, Offset(w, h)))
        val mh = h * .46f
        val top = h + h * .02f - mh
        val path = Path().apply {
            fun p(x: Float, y: Float) = Offset(-w * .1f + (w * 1.2f) * x, top + mh * y)
            moveTo(p(0f, .6f).x, p(0f, .6f).y)
            listOf(.16f to .3f, .30f to .52f, .48f to .14f, .66f to .48f, .82f to .26f, 1f to .54f, 1f to 1f, 0f to 1f).forEach { (x, y) -> lineTo(p(x, y).x, p(x, y).y) }
            close()
        }
        drawPath(path, Brush.verticalGradient(listOf(Color.Transparent, Color.Black.copy(alpha = .34f)), top, top + mh))
        drawCircle(Color.White.copy(alpha = .55f), w * .10f, Offset(w * (1f - .12f - .10f), h * .14f + w * .10f))
    }
}

/** A section title of the missions pane: "Your turn 1". */
@Composable
internal fun SectionTitle(text: String, count: Int, modifier: Modifier = Modifier) {
    Row(modifier.padding(horizontal = 4.dp), horizontalArrangement = Arrangement.spacedBy(8.dp), verticalAlignment = Alignment.CenterVertically) {
        AgText(text, size = 12.5f, weight = 700, color = Ag.Muted, ls = .06f, lh = 1.2f)
        Box(Modifier.height(20.dp).defaultMinSize(minWidth = 20.dp).clip(RoundedCornerShape(10.dp)).background(Ag.Wash).padding(horizontal = 6.dp), contentAlignment = Alignment.Center) {
            AgText(count.toString(), size = 11.5f, weight = 700, lh = 1.1f, tnum = true)
        }
    }
}

/** An empty state row of the missions pane. */
@Composable
internal fun EmptyRow(icon: String, title: String, sub: String, modifier: Modifier = Modifier) {
    Row(
        modifier.fillMaxWidth().clip(RoundedCornerShape(20.dp)).background(rgba(255, 255, 255, .03f)).border(1.dp, Ag.Line, RoundedCornerShape(20.dp)).padding(14.dp),
        horizontalArrangement = Arrangement.spacedBy(12.dp), verticalAlignment = Alignment.CenterVertically,
    ) {
        AgIcon(icon, size = 22.dp, tint = Ag.Accent)
        Column {
            AgText(title, size = 14f, weight = 700, lh = 1.45f)
            AgText(sub, size = 13f, color = Ag.Muted, lh = 1.45f)
        }
    }
}

internal fun hostHue(host: String): Float = when (host) {
    "news.example" -> 8f; "docs.example" -> 222f; "recipes.example" -> 148f; "club.example" -> 175f; else -> 215f
}

@Composable
internal fun FullSize(content: @Composable () -> Unit) = Box(Modifier.fillMaxSize()) { content() }

/** A line that starts with a few bold words in the ink colour and goes on in [color] (the `<b>` of the prototype's fine print). */
@Composable
internal fun Lead(bold: String, rest: String, modifier: Modifier = Modifier, size: Float = 13f, color: Color = Ag.Muted, lh: Float = 1.5f, boldColor: Color = Ag.Ink) {
    BasicText(
        buildAnnotatedString {
            withStyle(SpanStyle(color = boldColor, fontWeight = FontWeight.Bold)) { append(bold) }
            append(rest)
        },
        modifier, style = agStyle(size, 400, color, lh),
    )
}
