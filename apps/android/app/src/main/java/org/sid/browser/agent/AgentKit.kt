package org.sid.browser.agent

import androidx.compose.animation.animateColorAsState
import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.animation.core.spring
import androidx.compose.animation.core.tween
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.gestures.detectTapGestures
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicText
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.composed
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.shadow
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.ColorFilter
import androidx.compose.ui.graphics.Shape
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.StrokeJoin
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.graphics.vector.PathParser
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.role
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.LineHeightStyle
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextDecoration
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.TextUnit
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.em
import androidx.compose.ui.unit.sp
import org.sid.browser.R

/*
 * Design kit of the agent mode: the "night" colours, text styles, small controls and the line icons.
 * Every number below is taken from the design prototype (CSS px = dp, font px = sp).
 */

internal object Ag {
    val Bg = Color(0xFF060A14)
    val Ink = Color(0xFFEAF0FC)
    val Muted = Color(0xFF93A2C2)
    val Paper = Color(0xFF0A1020)
    val Card = Color(0xFF101A30)
    val Wash = Color(0xFF16213B)
    val Accent = Color(0xFF8FADFF)
    val OnAccent = Color(0xFF091030)
    val Sheet = Color(0xFF111B33)
    val Ok = Color(0xFF6BD39B)
    val Warn = Color(0xFFFFB84D)
    val Danger = Color(0xFFFF8B7B)
    val Brand = Color(0xFF5584FB)
    val Glow = Color(0xFF53D2F0)
    val Amber = Color(0xFFFFB020)
    val Mint = Color(0xFF2FBF7E)
    val Coral = Color(0xFFFF6B5E)

    // rgba() tints used all over the design
    val Pill = rgba(150, 180, 255, .10f)
    val Line = rgba(150, 180, 255, .15f)
    val LineStrong = rgba(150, 180, 255, .20f)
    val White07 = rgba(255, 255, 255, .07f)
    val White08 = rgba(255, 255, 255, .08f)
    val White10 = rgba(255, 255, 255, .10f)
    val SoftText = Color(0xFFC5D1EC)
    val DockBg = rgba(13, 21, 40, .74f)
}

internal fun rgba(r: Int, g: Int, b: Int, a: Float): Color = Color(r, g, b, (a * 255f + .5f).toInt().coerceIn(0, 255))

internal val AgEase = androidx.compose.animation.core.CubicBezierEasing(.2f, .8f, .2f, 1f)
internal val AgSpring = androidx.compose.animation.core.CubicBezierEasing(.34f, 1.4f, .5f, 1f)

// ---------------------------------------------------------------- text

internal fun agStyle(
    size: Float, weight: Int = 400, color: Color = Ag.Ink, lh: Float = 1.45f, ls: Float = 0f,
    align: TextAlign = TextAlign.Start, tnum: Boolean = false, deco: TextDecoration? = null,
): TextStyle = TextStyle(
    color = color,
    fontSize = size.sp,
    fontWeight = FontWeight(weight),
    lineHeight = (size * lh).sp,
    letterSpacing = if (ls == 0f) TextUnit.Unspecified else ls.em,
    textAlign = align,
    fontFeatureSettings = if (tnum) "tnum" else null,
    textDecoration = deco,
    lineHeightStyle = LineHeightStyle(LineHeightStyle.Alignment.Center, LineHeightStyle.Trim.None),
)

@Composable
internal fun AgText(
    text: String,
    modifier: Modifier = Modifier,
    size: Float = 14f,
    weight: Int = 400,
    color: Color = Ag.Ink,
    lh: Float = 1.45f,
    ls: Float = 0f,
    align: TextAlign = TextAlign.Start,
    maxLines: Int = Int.MAX_VALUE,
    ellipsis: Boolean = false,
    tnum: Boolean = false,
    deco: TextDecoration? = null,
) {
    BasicText(
        text = text,
        modifier = modifier,
        style = agStyle(size, weight, color, lh, ls, align, tnum, deco),
        maxLines = maxLines,
        overflow = if (ellipsis) TextOverflow.Ellipsis else TextOverflow.Clip,
    )
}

// ---------------------------------------------------------------- modifiers

/** A tap with the design's small press-in (scale .95) and no ripple. */
internal fun Modifier.tap(scale: Float = .95f, onClick: () -> Unit): Modifier = composed {
    var pressed by remember { mutableStateOf(false) }
    val s by animateFloatAsState(if (pressed) scale else 1f, tween(120), label = "tap")
    this
        .graphicsLayer { scaleX = s; scaleY = s }
        .pointerInput(onClick) {
            detectTapGestures(onPress = { pressed = true; tryAwaitRelease(); pressed = false }, onTap = { onClick() })
        }
        .semantics { role = Role.Button }
}

/** The card surface of the home: a faint top sheen over the card colour and a 1dp inset line. */
internal fun Modifier.agCard(radius: Dp = 22.dp, bg: Color = Ag.Card, line: Color = Ag.Line, lineWidth: Dp = 1.dp): Modifier {
    val shape = RoundedCornerShape(radius)
    return this
        .clip(shape)
        .background(bg, shape)
        .background(Brush.verticalGradient(0f to Color.White.copy(alpha = .04f), .5f to Color.White.copy(alpha = 0f), 1f to Color.White.copy(alpha = 0f)), shape)
        .border(lineWidth, line, shape)
}

internal fun Modifier.ring(color: Color, shape: Shape, width: Dp = 1.dp): Modifier = this.border(width, color, shape)

internal fun Modifier.softShadow(elevation: Dp, shape: Shape, alpha: Float = .5f): Modifier =
    this.shadow(elevation, shape, clip = false, ambientColor = Color.Black.copy(alpha = alpha), spotColor = Color.Black.copy(alpha = alpha))

// ---------------------------------------------------------------- the toggle (.sw)

@Composable
internal fun AgSwitch(on: Boolean, onChange: (Boolean) -> Unit, modifier: Modifier = Modifier) {
    val x by animateFloatAsState(if (on) 20f else 0f, spring(dampingRatio = .62f, stiffness = 420f), label = "sw")
    val bg by animateColorAsState(if (on) Ag.Accent else Ag.Muted.copy(alpha = .38f), tween(220), label = "swbg")
    Box(
        modifier
            .size(51.dp, 31.dp)
            .clip(RoundedCornerShape(16.dp))
            .background(bg)
            .tap(scale = 1f) { onChange(!on) }
            .semantics { role = Role.Switch },
    ) {
        Box(
            Modifier
                .offset(x = (2f + x).dp, y = 2.dp)
                .size(27.dp)
                .shadow(2.dp, CircleShape)
                .background(Color.White, CircleShape),
        )
    }
}

// ---------------------------------------------------------------- line icons (24 x 24, stroke 1.8, round)

internal fun circ(cx: Float, cy: Float, r: Float) = "M${cx - r} ${cy}a$r $r 0 1 0 ${2 * r} 0a$r $r 0 1 0 ${-2 * r} 0z"
internal fun rr(x: Float, y: Float, w: Float, h: Float, r: Float) =
    "M${x + r} ${y}H${x + w - r}a$r $r 0 0 1 $r $r V${y + h - r}a$r $r 0 0 1 -$r $r H${x + r}a$r $r 0 0 1 -$r -$r V${y + r}a$r $r 0 0 1 $r -$r z"

internal class IconSpec(val paths: List<String>, val fill: Boolean = false, val widths: Map<Int, Float> = emptyMap())

internal val ICONS: Map<String, IconSpec> = mapOf(
    "back" to IconSpec(listOf("M15 5l-7 7 7 7")),
    "fwd" to IconSpec(listOf("M9 5l7 7-7 7")),
    "plus" to IconSpec(listOf("M12 5v14M5 12h14")),
    "x" to IconSpec(listOf("M6 6l12 12M18 6L6 18")),
    "search" to IconSpec(listOf(circ(11f, 11f, 6.5f), "M16 16l4.5 4.5")),
    "lock" to IconSpec(listOf(rr(5.5f, 10.5f, 13f, 9.5f, 2.5f), "M8.5 10.5V8a3.5 3.5 0 0 1 7 0v2.5")),
    "warn" to IconSpec(listOf("M12 4.5l8.5 14.5h-17z", "M12 10v4M12 16.8v.2")),
    "shield" to IconSpec(listOf("M12 3.5l7 2.6v5.4c0 4.3-2.8 7.4-7 9-4.2-1.6-7-4.7-7-9V6.1z", "M8.8 12l2.2 2.2 4.2-4.4")),
    "reload" to IconSpec(listOf("M19.5 12a7.5 7.5 0 1 1-2.2-5.3", "M19.5 4.5v4h-4")),
    "clock" to IconSpec(listOf(circ(12f, 12f, 8f), "M12 7.5V12l3 2")),
    "check" to IconSpec(listOf("M5 12.5l4.5 4.5L19 7.5")),
    "trash" to IconSpec(listOf("M5 7.5h14M9.5 7.5V5h5v2.5M7 7.5l.8 11.5h8.4L17 7.5M10.5 11v5M13.5 11v5")),
    "copy" to IconSpec(listOf(rr(8.5f, 8.5f, 11f, 11f, 2.5f), "M15.5 8.5V6.5a2 2 0 0 0-2-2h-7a2 2 0 0 0-2 2v7a2 2 0 0 0 2 2h2")),
    "link" to IconSpec(listOf("M10.2 13.8a3.6 3.6 0 0 0 5.1 0l3-3a3.6 3.6 0 0 0-5.1-5.1l-1 1", "M13.8 10.2a3.6 3.6 0 0 0-5.1 0l-3 3a3.6 3.6 0 0 0 5.1 5.1l1-1")),
    "ext" to IconSpec(listOf("M13.5 4.5h6v6M19.5 4.5l-8 8M17.5 14v4a1.5 1.5 0 0 1-1.5 1.5H6A1.5 1.5 0 0 1 4.5 18V8A1.5 1.5 0 0 1 6 6.5h4")),
    "globe" to IconSpec(listOf(circ(12f, 12f, 8.5f), "M3.5 12h17M12 3.5c2.4 2.4 3.5 5.2 3.5 8.5s-1.1 6.1-3.5 8.5C9.6 18.1 8.5 15.3 8.5 12S9.6 5.9 12 3.5z")),
    "undo" to IconSpec(listOf("M8.5 6.5l-4 4 4 4", "M5 10.5h9.5a4.5 4.5 0 0 1 0 9H11")),
    "file" to IconSpec(listOf("M7 3.5h6.5L18 8v11a1.5 1.5 0 0 1-1.5 1.5h-9A1.5 1.5 0 0 1 6 19V5a1.5 1.5 0 0 1 1-1.5z", "M13.5 3.5V8H18")),
    "wifi-off" to IconSpec(listOf("M3 9.5a14 14 0 0 1 4-2.4M21 9.5a14 14 0 0 0-5-2.8M6.5 13a9 9 0 0 1 3-1.7M17.5 13a9 9 0 0 0-3-1.7M9.5 16.3a4.5 4.5 0 0 1 5 0", "M12 19.6v.1M4 4l16 16")),
    "hand" to IconSpec(listOf("M8 12V6.5a1.5 1.5 0 0 1 3 0V11M11 10V5a1.5 1.5 0 0 1 3 0v6M14 10V6.5a1.5 1.5 0 0 1 3 0V13a6 6 0 0 1-6 6h-.5a5 5 0 0 1-4-2L4.5 13.5a1.5 1.5 0 0 1 2.4-1.8L8 13")),
    "grid" to IconSpec(listOf(rr(4.5f, 4.5f, 6f, 6f, 1.6f), rr(13.5f, 4.5f, 6f, 6f, 1.6f), rr(4.5f, 13.5f, 6f, 6f, 1.6f), rr(13.5f, 13.5f, 6f, 6f, 1.6f))),
    "bolt" to IconSpec(listOf("M13 3.5L5.5 13.5H11l-1 7 8-10.5h-5.5z")),
    "mic" to IconSpec(listOf(rr(9f, 3.5f, 6f, 11f, 3f), "M5.5 11.5a6.5 6.5 0 0 0 13 0M12 18v3")),
    "send" to IconSpec(listOf("M12 19V5M6.5 10.5L12 5l5.5 5.5")),
    "stop" to IconSpec(listOf(rr(7f, 7f, 10f, 10f, 2.5f)), fill = true),
    "pause" to IconSpec(listOf("M9 6v12M15 6v12")),
    "play" to IconSpec(listOf("M8 5.5v13l10-6.5z"), fill = true),
    "reader" to IconSpec(listOf(rr(4.5f, 4f, 15f, 16f, 2.5f), "M8 9h8M8 12.5h8M8 16h5")),
    "desktop" to IconSpec(listOf(rr(3.5f, 5f, 17f, 11f, 2f), "M9 20h6M12 16v4")),
    "mask" to IconSpec(listOf("M6.5 11l1.8-6h7.4l1.8 6", "M3.5 11h17", circ(8f, 16f, 2.3f), circ(16f, 16f, 2.3f), "M10.3 15.6h3.4")),
    "chev" to IconSpec(listOf("M9.5 6l6 6-6 6")),
    "chev-d" to IconSpec(listOf("M6 9.5l6 6 6-6")),
    "chev-u" to IconSpec(listOf("M6 14.5l6-6 6 6")),
    "eye" to IconSpec(listOf("M2.8 12S6 6 12 6s9.2 6 9.2 6-3.2 6-9.2 6S2.8 12 2.8 12z", circ(12f, 12f, 2.7f))),
    "eye-off" to IconSpec(listOf("M3.2 12.5S6.3 7 12 7c1.1 0 2.1.2 3 .5M20.6 11.6S17.8 17 12 17c-1.1 0-2.1-.2-3-.5", "M4 4l16 16", "M9.7 10a2.7 2.7 0 0 0 3.6 3.6")),
    "mail" to IconSpec(listOf(rr(3.5f, 5.5f, 17f, 13f, 2.8f), "M4.2 7.6L12 13.2l7.8-5.6")),
    "cal" to IconSpec(listOf(rr(4f, 5.5f, 16f, 14.5f, 3.2f), "M4 10.2h16M8.5 3.5v3.6M15.5 3.5v3.6", "M8.6 14h.01M12 14h.01M15.4 14h.01M8.6 17h.01M12 17h.01"), widths = mapOf(2 to 2.4f)),
    "note" to IconSpec(listOf("M7 3.5h7.5L19 8v11a1.6 1.6 0 0 1-1.6 1.5H7A1.6 1.6 0 0 1 5.5 19V5A1.6 1.6 0 0 1 7 3.5z", "M9 11.5h6M9 15h4")),
    "pin" to IconSpec(listOf("M12 20.6s6-5.2 6-10.2a6 6 0 0 0-12 0c0 5 6 10.2 6 10.2z", circ(12f, 10.4f, 2.3f))),
    "cloud" to IconSpec(listOf("M7.2 18.5a4 4 0 0 1-.5-7.97 5.6 5.6 0 0 1 10.7 1.4A3.3 3.3 0 0 1 17 18.5z")),
    "net" to IconSpec(listOf(circ(7.5f, 8.5f, 2.4f), circ(16.8f, 7.5f, 2.1f), circ(12f, 16.8f, 2.7f), "M9.6 9.8l1.3 4.5M15.5 9.4l-2.3 5.3M9.9 8.3l4.8-.6")),
    "route" to IconSpec(listOf(circ(6.5f, 6.5f, 2.3f), circ(17.5f, 17.5f, 2.3f), "M8.8 6.5H14a3 3 0 0 1 0 6h-4a3 3 0 0 0 0 6h5.2")),
    "sun" to IconSpec(listOf(circ(12f, 12f, 3.8f), "M12 3.5v2.2M12 18.3v2.2M3.5 12h2.2M18.3 12h2.2M6 6l1.5 1.5M16.5 16.5L18 18M18 6l-1.5 1.5M7.5 16.5L6 18")),
    "phone" to IconSpec(listOf(rr(7f, 3.5f, 10f, 17f, 2.6f), "M10.5 17.5h3")),
    "scissors" to IconSpec(listOf(circ(6.8f, 7f, 2.4f), circ(6.8f, 17f, 2.4f), "M8.8 8.6L19.5 17M8.8 15.4L19.5 7")),
    "scale" to IconSpec(listOf("M12 4v16M6 20h12M5 7.5h14", "M7.5 7.5L4.5 13.5a3 3 0 0 0 6 0z", "M16.5 7.5l-3 6a3 3 0 0 0 6 0z")),
    "grip" to IconSpec(listOf(circ(9f, 6.5f, 1.6f), circ(15f, 6.5f, 1.6f), circ(9f, 12f, 1.6f), circ(15f, 12f, 1.6f), circ(9f, 17.5f, 1.6f), circ(15f, 17.5f, 1.6f)), fill = true),
    "arrow-r" to IconSpec(listOf("M5 12h13.5M13 6.3l5.7 5.7-5.7 5.7")),
    "flag" to IconSpec(listOf("M6 20.5V4.5M6 5h11l-2.2 3.6L17 12.2H6")),
    "sliders" to IconSpec(listOf("M4 7h9M17 7h3M4 17h3M11 17h9", circ(15f, 7f, 2f), circ(9f, 17f, 2f))),
)

private val iconCache = HashMap<String, ImageVector>()

internal fun agVector(name: String, stroke: Float = 1.8f): ImageVector = iconCache.getOrPut("$name/$stroke") {
    val spec = ICONS[name] ?: ICONS.getValue("x")
    val b = ImageVector.Builder(name, 24.dp, 24.dp, 24f, 24f)
    spec.paths.forEachIndexed { i, d ->
        val nodes = PathParser().parsePathString(d).toNodes()
        if (spec.fill) {
            b.addPath(nodes, fill = SolidColor(Color.Black))
        } else {
            b.addPath(nodes, stroke = SolidColor(Color.Black), strokeLineWidth = spec.widths[i] ?: stroke, strokeLineCap = StrokeCap.Round, strokeLineJoin = StrokeJoin.Round)
        }
    }
    b.build()
}

@Composable
internal fun AgIcon(name: String, modifier: Modifier = Modifier, size: Dp = 24.dp, tint: Color = Ag.Ink, stroke: Float = 1.8f) {
    Image(
        imageVector = agVector(name, stroke),
        contentDescription = null,
        modifier = modifier.size(size),
        colorFilter = ColorFilter.tint(tint),
    )
}

/** The Sid mark, drawn in one colour. */
@Composable
internal fun SidMark(modifier: Modifier = Modifier, width: Dp = 18.dp, tint: Color = Ag.Brand) {
    Image(
        painter = painterResource(R.drawable.ic_sid_mark),
        contentDescription = null,
        modifier = modifier.size(width, width * (100f / 82.56f)),
        colorFilter = ColorFilter.tint(tint),
    )
}

/** A thin vertical gap helper kept here so the files read like the CSS (gap: 12px). */
@Composable
internal fun Gap(h: Dp) = Box(Modifier.height(h))

internal val FullBox = Modifier.fillMaxSize()

@Composable
internal fun Dot(color: Color, size: Dp = 6.dp) = Canvas(Modifier.size(size)) { drawCircle(color) }
