package org.sid.browser.ui

import androidx.compose.animation.core.CubicBezierEasing
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.navigationBars
import androidx.compose.foundation.layout.union
import androidx.compose.foundation.layout.windowInsetsPadding
import androidx.compose.foundation.text.BasicText
import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.shadow
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Shape
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.LineHeightStyle
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp

/** The design's `--ease`: how its bars, sheets and menus move. */
internal val ChromeEase = CubicBezierEasing(0.2f, 0.8f, 0.2f, 1f)

/** The design's `--spring`: the same ease with a little overshoot, for things that pop. */
internal val ChromeSpring = CubicBezierEasing(0.34f, 1.4f, 0.5f, 1f)

/**
 * The design's `--shadow`: a soft drop shadow and a hairline ring around [shape]. Android draws the shadow from an
 * elevation, so it is close to the CSS blur but not the same.
 */
@Composable
internal fun Modifier.chromeShadow(shape: Shape, elevation: Dp = 10.dp): Modifier {
    val ring = if (sid.dark) Color.White.copy(alpha = 0.07f) else Color(14, 22, 36).copy(alpha = 0.06f)
    return shadow(elevation, shape, clip = false).border(1.dp, ring, shape)
}

/** A click without a ripple: the design gives most of its buttons no press style, or draws its own. */
@Composable
internal fun Modifier.chromeClickable(
    onClickLabel: String? = null,
    role: Role? = Role.Button,
    onClick: () -> Unit,
): Modifier = clickable(
    interactionSource = remember { MutableInteractionSource() },
    indication = null,
    onClickLabel = onClickLabel,
    role = role,
    onClick = onClick,
)

/**
 * The design's `--sb`: the room under the toolbar is the system's bottom bar, and at least 8 dp. The screen pads for the
 * system's own part already, so this adds only what is missing.
 */
@Composable
internal fun Modifier.aboveSystemBar(): Modifier =
    windowInsetsPadding(WindowInsets.navigationBars.union(WindowInsets(bottom = 8.dp)))

/**
 * Text as the design sets it: [size] in CSS px (= sp), [weight] as CSS gives it, [spacing] as `letter-spacing` in em, and
 * a line box of [line] times the size (the page's 1.45 unless the CSS says otherwise), the glyphs centred in it. It reads
 * nothing from Material's text style, which would add its own spacing and line height.
 */
@Composable
internal fun ChromeText(
    text: String,
    size: Float,
    modifier: Modifier = Modifier,
    weight: Int = 400,
    color: Color = sid.ink,
    spacing: Float = 0f,
    line: Float = 1.45f,
    maxLines: Int = Int.MAX_VALUE,
    overflow: TextOverflow = TextOverflow.Clip,
    align: TextAlign = TextAlign.Unspecified,
    tabular: Boolean = false,
) {
    BasicText(
        text = text,
        modifier = modifier,
        style = TextStyle(
            color = color,
            fontSize = size.sp,
            fontWeight = FontWeight(weight),
            letterSpacing = (spacing * size).sp,
            lineHeight = (line * size).sp,
            lineHeightStyle = LineHeightStyle(LineHeightStyle.Alignment.Center, LineHeightStyle.Trim.None),
            textAlign = align,
            fontFeatureSettings = if (tabular) "tnum" else null,
        ),
        overflow = overflow,
        maxLines = maxLines,
    )
}
