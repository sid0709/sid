package org.sid.browser.ui.library

import androidx.compose.animation.core.CubicBezierEasing
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.interaction.collectIsPressedAsState
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.navigationBars
import androidx.compose.foundation.selection.selectable
import androidx.compose.foundation.text.BasicText
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.RectangleShape
import androidx.compose.ui.graphics.Shape
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import org.sid.browser.ui.sid

/** The design's `--ease`: what slides in and out uses it. */
internal val EASE = CubicBezierEasing(0.2f, 0.8f, 0.2f, 1f)

/** The design's `--spring`: it runs a little past the end and comes back, for what pops in. */
internal val SPRING = CubicBezierEasing(0.34f, 1.4f, 0.5f, 1f)

/** CSS `ease`, the curve of a `transition` that names none. */
internal val CSS_EASE = CubicBezierEasing(0.25f, 0.1f, 0.25f, 1f)

/** The design's `--sb`: the room kept under the content for the gesture bar, 8 dp at least. */
@Composable
internal fun safeBottom(): Dp {
    val inset = with(LocalDensity.current) { WindowInsets.navigationBars.getBottom(this).toDp() }
    return maxOf(inset, 8.dp)
}

/** The room under the last row of a list (the design's `.lib-body` padding): 28 dp and the gesture bar's. */
@Composable
internal fun listPadding(): PaddingValues = PaddingValues(bottom = 28.dp + safeBottom())

/**
 * The design's text. [size] is in sp, [height] is the line height as a multiple of it (the CSS `line-height`) and
 * [tracking] is the CSS `letter-spacing` in em. Nothing comes from the Material type scale.
 */
@Composable
internal fun LibText(
    text: String,
    size: Float,
    modifier: Modifier = Modifier,
    color: Color = sid.ink,
    weight: Int = 400,
    tracking: Float = 0f,
    height: Float = 1.45f,
    maxLines: Int = 1,
    align: TextAlign = TextAlign.Unspecified,
) {
    BasicText(
        text = text,
        modifier = modifier,
        style = TextStyle(
            color = color,
            fontSize = size.sp,
            fontWeight = FontWeight(weight),
            letterSpacing = (tracking * size).sp,
            lineHeight = (size * height).sp,
            textAlign = align,
        ),
        overflow = TextOverflow.Ellipsis,
        maxLines = maxLines,
    )
}

/**
 * An area that is [rest] coloured and turns [held] coloured while a finger is on it (the design's `:active`). With no
 * [onClick] it only paints. A [selected] other than null makes it one choice of a group instead of a button.
 */
@Composable
internal fun Modifier.tappable(
    rest: Color,
    held: Color,
    shape: Shape = RectangleShape,
    enabled: Boolean = true,
    role: Role = Role.Button,
    selected: Boolean? = null,
    onClick: (() -> Unit)?,
): Modifier {
    val source = remember { MutableInteractionSource() }
    val down by source.collectIsPressedAsState()
    val painted = clip(shape).background(if (down && enabled && onClick != null) held else rest)
    return when {
        onClick == null -> painted
        selected == null ->
            painted.clickable(interactionSource = source, indication = null, enabled = enabled, role = role, onClick = onClick)
        else ->
            painted.selectable(selected, interactionSource = source, indication = null, enabled = enabled, role = role, onClick = onClick)
    }
}

/** The last value that was not null: a layer that animates away still draws what it showed. */
@Composable
internal fun <T : Any> rememberHeld(value: T?): T? {
    val held = remember { arrayOfNulls<Any>(1) }
    if (value != null) held[0] = value
    @Suppress("UNCHECKED_CAST")
    return held[0] as T?
}

/**
 * Whether a layer still has to be drawn: while it is [open] and until its closing animation is over. [animate] runs the
 * animation for the new state and returns when it has finished.
 */
@Composable
internal fun rememberPresent(open: Boolean, animate: suspend (open: Boolean) -> Unit): Boolean {
    var present by remember { mutableStateOf(false) }
    LaunchedEffect(open) {
        if (open) present = true
        animate(open)
        if (!open) present = false
    }
    return open || present
}
