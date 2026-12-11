package org.sid.browser.ui

import androidx.compose.animation.animateColorAsState
import androidx.compose.animation.core.LinearEasing
import androidx.compose.animation.core.animateDpAsState
import androidx.compose.animation.core.animateFloat
import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.animation.core.infiniteRepeatable
import androidx.compose.animation.core.rememberInfiniteTransition
import androidx.compose.animation.core.tween
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.interaction.collectIsPressedAsState
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.shadow
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.semantics.toggleableState
import androidx.compose.ui.state.ToggleableState
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import org.sid.browser.R

/** How a button of a sheet is drawn (`.btn`, `.btn.pri`, `.btn.dng`). */
internal enum class SheetButtonKind { Primary, Neutral, Danger }

/** Pressed buttons are 6 % darker (`filter: brightness(.94)`). */
private fun Color.dimmed(): Color = Color(red * .94f, green * .94f, blue * .94f, alpha)

/** A full-width button (`.btn`): 50 dp tall, 15 dp corners, bold text, an optional [icon] before it. */
@Composable
internal fun SheetButton(
    text: String,
    onClick: () -> Unit,
    modifier: Modifier = Modifier,
    kind: SheetButtonKind = SheetButtonKind.Neutral,
    icon: String? = null,
    height: Dp = 50.dp,
    size: Float = 14f,
    enabled: Boolean = true,
) {
    val source = remember { MutableInteractionSource() }
    val down by source.collectIsPressedAsState()
    val base = if (kind == SheetButtonKind.Primary) sid.accent else sid.wash
    val ink = when (kind) {
        SheetButtonKind.Primary -> sid.onAccent
        SheetButtonKind.Danger -> sid.danger
        SheetButtonKind.Neutral -> sid.ink
    }
    Row(
        modifier
            .fillMaxWidth()
            .height(height)
            .alpha(if (enabled) 1f else .4f)
            .clip(RoundedCornerShape(15.dp))
            .background(if (down && enabled) base.dimmed() else base)
            .clickable(interactionSource = source, indication = null, enabled = enabled, role = Role.Button, onClick = onClick),
        horizontalArrangement = Arrangement.spacedBy(8.dp, Alignment.CenterHorizontally),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        if (icon != null) SidIcon(icon, tint = ink)
        SheetText(text, size, color = ink, weight = 700, maxLines = 1)
    }
}

/**
 * A square-ish action of the page menu (`.tile`): a 54 dp rounded square with an icon and a short label under it. [on] fills
 * the square with the accent colour; it shrinks a little while pressed. A [toggle] tells a screen reader whether it is on.
 */
@Composable
internal fun SheetTile(
    icon: String,
    label: String,
    on: Boolean,
    enabled: Boolean,
    toggle: Boolean,
    onClick: () -> Unit,
    modifier: Modifier = Modifier,
) {
    val source = remember { MutableInteractionSource() }
    val down by source.collectIsPressedAsState()
    val scale by animateFloatAsState(if (down) .93f else 1f, tween(200, easing = SheetSpring), label = "tileScale")
    val fill by animateColorAsState(if (on) sid.accent else sid.wash, tween(200), label = "tileFill")
    val ink by animateColorAsState(if (on) sid.onAccent else sid.ink, tween(200), label = "tileInk")
    Column(
        modifier
            .alpha(if (enabled) 1f else .38f)
            .clip(RoundedCornerShape(16.dp))
            .clickable(interactionSource = source, indication = null, enabled = enabled, role = Role.Button, onClick = onClick)
            .semantics { if (toggle) toggleableState = ToggleableState(on) }
            .padding(start = 2.dp, end = 2.dp, top = 8.dp, bottom = 6.dp),
        horizontalAlignment = Alignment.CenterHorizontally,
        verticalArrangement = Arrangement.spacedBy(7.dp),
    ) {
        Box(
            Modifier
                .size(54.dp)
                .graphicsLayer {
                    scaleX = scale
                    scaleY = scale
                }
                .clip(RoundedCornerShape(18.dp))
                .background(fill),
            contentAlignment = Alignment.Center,
        ) { SidIcon(icon, tint = ink) }
        SheetText(label, 12f, weight = 620, lineHeight = 1.25f, align = TextAlign.Center)
    }
}

/** The track and knob of a switch (`.sw`); the row around it takes the touch. */
@Composable
internal fun SheetSwitch(checked: Boolean, modifier: Modifier = Modifier) {
    val x by animateDpAsState(if (checked) 20.dp else 0.dp, tween(280, easing = SheetSpring), label = "knob")
    val track by animateColorAsState(if (checked) sid.accent else sid.muted.copy(alpha = .38f), tween(220), label = "track")
    Box(modifier.size(width = 51.dp, height = 31.dp).clip(RoundedCornerShape(16.dp)).background(track)) {
        Box(Modifier.offset(x = 2.dp + x, y = 2.dp).size(27.dp).shadow(3.dp, CircleShape).background(Color.White, CircleShape))
    }
}

/** A row with a switch at its end; a tap anywhere on the row flips it. */
@Composable
internal fun SheetSwitchRow(label: String, checked: Boolean, onToggle: () -> Unit, small: String? = null, enabled: Boolean = true) {
    SheetRow(
        label = label,
        small = small,
        enabled = enabled,
        minHeight = 62.dp,
        role = Role.Switch,
        modifier = Modifier.semantics { toggleableState = ToggleableState(checked) },
        trailing = { SheetSwitch(checked) },
        onClick = onToggle,
    )
}

/** The "A−  100%  A+" control (`.step`): two 44 x 38 buttons around the value. */
@Composable
internal fun SheetStepper(value: String, onLess: () -> Unit, onMore: () -> Unit, canLess: Boolean, canMore: Boolean) {
    Row(horizontalArrangement = Arrangement.spacedBy(6.dp), verticalAlignment = Alignment.CenterVertically) {
        StepButton(stringResource(R.string.sheets_text_minus), stringResource(R.string.sheets_text_smaller), canLess, onLess)
        SheetText(value, 15.5f, Modifier.widthIn(min = 48.dp), weight = 700, align = TextAlign.Center, tabular = true)
        StepButton(stringResource(R.string.sheets_text_plus), stringResource(R.string.sheets_text_larger), canMore, onMore)
    }
}

@Composable
private fun StepButton(text: String, description: String, enabled: Boolean, onClick: () -> Unit) {
    val shape = RoundedCornerShape(12.dp)
    Box(
        Modifier
            .size(width = 44.dp, height = 38.dp)
            .alpha(if (enabled) 1f else .4f)
            .background(sid.card, shape)
            .sheetTap(onClick, enabled, shape = shape)
            .semantics { contentDescription = description },
        contentAlignment = Alignment.Center,
    ) {
        SheetText(text, 15f, Modifier.clearAndSetSemantics { }, weight = 750)
    }
}

/** A number with its name under it (`.stat`), on a wash panel with 16 dp corners. */
@Composable
internal fun SheetStat(value: String, label: String, modifier: Modifier = Modifier) {
    Column(
        modifier.fillMaxWidth().clip(RoundedCornerShape(16.dp)).background(sid.wash).padding(horizontal = 6.dp, vertical = 12.dp),
        horizontalAlignment = Alignment.CenterHorizontally,
    ) {
        SheetText(value, 26f, weight = 750, lineHeight = 1.15f, spacing = -.02f, align = TextAlign.Center, tabular = true)
        SheetText(label, 12f, color = sid.muted, align = TextAlign.Center)
    }
}

/**
 * A one-line text box in the design's field shape (`.lib-search`): a 42 dp pill on the wash colour with an [icon] in
 * front. [label] is what it says while it is empty and what a screen reader calls it.
 */
@Composable
internal fun SheetField(
    value: String,
    onValueChange: (String) -> Unit,
    label: String,
    icon: String,
    modifier: Modifier = Modifier,
    keyboardType: KeyboardType = KeyboardType.Text,
) {
    Row(
        modifier.fillMaxWidth().height(42.dp).clip(CircleShape).background(sid.wash).padding(horizontal = 14.dp),
        horizontalArrangement = Arrangement.spacedBy(8.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        SidIcon(icon, size = 18.dp, tint = sid.muted)
        BasicTextField(
            value = value,
            onValueChange = onValueChange,
            singleLine = true,
            textStyle = sheetStyle(16f, sid.ink),
            cursorBrush = SolidColor(sid.ink),
            keyboardOptions = KeyboardOptions(keyboardType = keyboardType),
            modifier = Modifier.weight(1f).semantics { contentDescription = label },
            decorationBox = { inner ->
                Box(contentAlignment = Alignment.CenterStart) {
                    if (value.isEmpty()) SheetText(label, 16f, Modifier.clearAndSetSemantics { }, color = sid.muted, maxLines = 1)
                    inner()
                }
            },
        )
    }
}

/** The turning ring (`spin` in the design): a three-quarter arc that goes round once in .8 s. */
@Composable
internal fun SheetSpinner(modifier: Modifier = Modifier, size: Dp = 20.dp, tint: Color = sid.accent) {
    val turn by rememberInfiniteTransition(label = "spinner").animateFloat(
        initialValue = 0f,
        targetValue = 360f,
        animationSpec = infiniteRepeatable(tween(800, easing = LinearEasing)),
        label = "turn",
    )
    Canvas(modifier.size(size)) {
        val line = 2.dp.toPx()
        drawArc(
            color = tint,
            startAngle = turn,
            sweepAngle = 270f,
            useCenter = false,
            topLeft = Offset(line / 2, line / 2),
            size = Size(this.size.width - line, this.size.height - line),
            style = Stroke(line, cap = StrokeCap.Round),
        )
    }
}
