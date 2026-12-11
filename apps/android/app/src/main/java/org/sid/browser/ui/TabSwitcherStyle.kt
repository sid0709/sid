package org.sid.browser.ui

import androidx.compose.animation.core.CubicBezierEasing
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.interaction.collectIsPressedAsState
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxScope
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.text.BasicText
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Rect
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Paint
import androidx.compose.ui.graphics.Shape
import androidx.compose.ui.graphics.drawscope.DrawScope
import androidx.compose.ui.graphics.drawscope.drawIntoCanvas
import androidx.compose.ui.graphics.toArgb
import androidx.compose.ui.layout.boundsInWindow
import androidx.compose.ui.layout.onGloballyPositioned
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.LineHeightStyle
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.TextUnit
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.em
import androidx.compose.ui.unit.sp

/*
 * What the tab switcher's files share: the design's motion curves, its text as the CSS writes it, the CSS box-shadow
 * and ring, and the press fill of a button. Every number in the switcher comes from the prototype's `overlays.css`.
 */

/** The design's `--ease` (`tokens.css`): most of the motion. */
internal val SwitcherEase = CubicBezierEasing(.2f, .8f, .2f, 1f)

/** The design's `--spring`: goes a little past its mark and settles back. */
internal val SwitcherSpring = CubicBezierEasing(.34f, 1.4f, .5f, 1f)

/** The design's `--ease-in`: a card leaving. */
internal val SwitcherEaseIn = CubicBezierEasing(.4f, 0f, 1f, 1f)

/** CSS `ease`, which a transition gets when the stylesheet names no curve. */
internal val SwitcherPlainEase = CubicBezierEasing(.25f, .1f, .25f, 1f)

/**
 * A text style as the CSS writes it: [size] in sp, [weight] as a number, [spacing] as a fraction of the size (`-.012em`
 * is -0.012) and [line] as a multiple of the size (the design's body is 1.45). The line is centred, as a browser does.
 */
internal fun switcherStyle(
    color: Color,
    size: Float,
    weight: Int = 400,
    spacing: Float = 0f,
    line: Float = 1.45f,
    align: TextAlign = TextAlign.Start,
): TextStyle = TextStyle(
    color = color,
    fontSize = size.sp,
    fontWeight = FontWeight(weight),
    letterSpacing = if (spacing == 0f) TextUnit.Unspecified else spacing.em,
    lineHeight = (size * line).sp,
    textAlign = align,
    lineHeightStyle = LineHeightStyle(LineHeightStyle.Alignment.Center, LineHeightStyle.Trim.None),
)

/** Text in a [switcherStyle]. One line ends in an ellipsis; more lines wrap. */
@Composable
internal fun SwitcherText(text: String, style: TextStyle, modifier: Modifier = Modifier, maxLines: Int = Int.MAX_VALUE) {
    BasicText(
        text = text,
        modifier = modifier,
        style = style,
        overflow = TextOverflow.Ellipsis,
        maxLines = maxLines,
    )
}

/**
 * Draws a CSS `box-shadow` with a blur: [color] blurred by [blur] and moved down by [dy], in the shape of a rounded
 * rectangle with corners of [radius]; [spread] grows the shape. The platform blurs it from Android 9 on; before that
 * it draws no shadow at all, which only loses the soft edge.
 */
internal fun DrawScope.drawBoxShadow(color: Color, blur: Dp, dy: Dp, radius: Dp, spread: Dp = 0.dp) {
    drawIntoCanvas { canvas ->
        val paint = Paint()
        val framework = paint.asFrameworkPaint()
        framework.color = color.copy(alpha = 0f).toArgb()
        // CSS blurs with a Gaussian of half the blur radius; the platform's radius is that deviation less a half, over 0.577.
        val deviation = blur.toPx() / 2f
        framework.setShadowLayer(((deviation - .5f) / .57735f).coerceAtLeast(.01f), 0f, dy.toPx(), color.toArgb())
        val grow = spread.toPx()
        val round = radius.toPx() + grow
        canvas.drawRoundRect(-grow, -grow, size.width + grow, size.height + grow, round, round, paint)
    }
}

/** Draws a CSS ring (`box-shadow: 0 0 0 Npx color`): a line [width] thick around the outside of a rounded rectangle. */
internal fun DrawScope.drawBoxRing(color: Color, width: Dp, radius: Dp) {
    val grow = width.toPx()
    drawRoundRect(
        color = color,
        topLeft = Offset(-grow, -grow),
        size = Size(size.width + 2f * grow, size.height + 2f * grow),
        cornerRadius = CornerRadius(radius.toPx() + grow),
    )
}

/** A soft CSS shadow behind a rounded rectangle; see [drawBoxShadow]. */
internal fun Modifier.switcherShadow(color: Color, blur: Dp, dy: Dp, radius: Dp, spread: Dp = 0.dp): Modifier =
    drawBehind { drawBoxShadow(color, blur, dy, radius, spread) }

/** A CSS ring around a rounded rectangle; see [drawBoxRing]. */
internal fun Modifier.switcherRing(color: Color, width: Dp, radius: Dp): Modifier =
    drawBehind { drawBoxRing(color, width, radius) }

/**
 * A button that fills with [pressed] while a finger is on it (the design's `:active`) and has no ripple. [description] is
 * what a screen reader says for a button that shows only an icon.
 */
@Composable
internal fun SwitcherPress(
    onClick: () -> Unit,
    modifier: Modifier = Modifier,
    shape: Shape = CircleShape,
    rest: Color = Color.Transparent,
    pressed: Color = sid.pill,
    description: String? = null,
    content: @Composable BoxScope.() -> Unit,
) {
    val source = remember { MutableInteractionSource() }
    val down by source.collectIsPressedAsState()
    Box(
        modifier = modifier
            .clip(shape)
            .background(if (down) pressed else rest)
            .clickable(interactionSource = source, indication = null, role = Role.Button, onClick = onClick)
            .then(if (description != null) Modifier.semantics { contentDescription = description } else Modifier),
        contentAlignment = Alignment.Center,
        content = content,
    )
}

/** Where a control is in the window, kept so that a popover can open from it. */
internal class SwitcherAnchor {
    var bounds: Rect = Rect.Zero
}

/** Keeps [anchor] up to date with where this sits in the window. */
internal fun Modifier.switcherAnchor(anchor: SwitcherAnchor): Modifier =
    onGloballyPositioned { anchor.bounds = it.boundsInWindow() }
