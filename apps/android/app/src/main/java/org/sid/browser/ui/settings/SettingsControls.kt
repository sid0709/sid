package org.sid.browser.ui.settings

import androidx.compose.animation.animateColorAsState
import androidx.compose.animation.core.CubicBezierEasing
import androidx.compose.animation.core.animateDpAsState
import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.animation.core.tween
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.border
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
import androidx.compose.foundation.selection.selectable
import androidx.compose.foundation.selection.selectableGroup
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.shadow
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.IntOffset
import androidx.compose.ui.unit.dp
import org.sid.browser.ui.sid

// The controls of the design's Settings that are not rows: the switch (`.sw`), the segmented control (`.seg`), the
// stepper (`.step`) and the address bar picker (`.bp`).

/** The easing of the design's `--spring`: it runs a little past its end and settles back. */
private val SpringEasing = CubicBezierEasing(.34f, 1.4f, .5f, 1f)

/**
 * The design's switch (`.sw`): a 51 x 31 track, accent when on and the muted colour at 38% when off, with a white thumb
 * that springs 20 dp across. It only shows the state; the row around it is what is pressed.
 */
@Composable
internal fun SettingsSwitch(checked: Boolean, modifier: Modifier = Modifier) {
    val thumb by animateFloatAsState(if (checked) 1f else 0f, tween(280, easing = SpringEasing), label = "switchThumb")
    val track by animateColorAsState(
        targetValue = if (checked) sid.accent else sid.muted.copy(alpha = .38f),
        animationSpec = tween(220),
        label = "switchTrack",
    )
    Box(modifier.size(51.dp, 31.dp).background(track, RoundedCornerShape(16.dp))) {
        Box(
            Modifier
                .offset { IntOffset((2.dp + 20.dp * thumb).roundToPx(), 2.dp.roundToPx()) }
                .size(27.dp)
                .shadow(2.dp, CircleShape)
                .background(Color.White, CircleShape),
        )
    }
}

/**
 * The design's segmented control (`.seg`): the choices side by side in a wash track, the chosen one lifted onto the
 * card colour. One choice is always on.
 */
@Composable
internal fun <T> SettingsSegmented(
    options: List<Pair<T, String>>,
    selected: T,
    onSelect: (T) -> Unit,
    modifier: Modifier = Modifier,
) {
    Row(
        modifier
            .fillMaxWidth()
            .selectableGroup()
            .background(sid.wash, RoundedCornerShape(14.dp))
            .padding(3.dp),
        horizontalArrangement = Arrangement.spacedBy(2.dp),
    ) {
        options.forEach { (value, label) ->
            Segment(label, value == selected, { onSelect(value) }, Modifier.weight(1f))
        }
    }
}

@Composable
private fun Segment(label: String, selected: Boolean, onClick: () -> Unit, modifier: Modifier) {
    val shape = RoundedCornerShape(11.dp)
    val fill by animateColorAsState(
        targetValue = if (selected) sid.card else sid.card.copy(alpha = 0f),
        animationSpec = tween(200),
        label = "segmentFill",
    )
    val ink by animateColorAsState(if (selected) sid.ink else sid.muted, tween(200), label = "segmentInk")
    Box(
        modifier
            .height(36.dp)
            .then(if (selected) Modifier.shadow(1.dp, shape, clip = false) else Modifier)
            .background(fill, shape)
            .selectable(
                selected = selected,
                interactionSource = remember { MutableInteractionSource() },
                indication = null,
                role = Role.RadioButton,
                onClick = onClick,
            )
            .padding(horizontal = 8.dp),
        contentAlignment = Alignment.Center,
    ) {
        SettingsText(label, size = 14f, weight = 620, color = ink, maxLines = 1)
    }
}

/**
 * The design's stepper (`.step`): a smaller button, the value, a larger button. A button whose action is null is at
 * its end and is dimmed. Its buttons have the card colour, as in the design, so only their letters show on a card.
 */
@Composable
internal fun SettingsStepper(
    value: String,
    smallerLabel: String,
    smallerDescription: String,
    onSmaller: (() -> Unit)?,
    largerLabel: String,
    largerDescription: String,
    onLarger: (() -> Unit)?,
    modifier: Modifier = Modifier,
) {
    Row(modifier, verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(6.dp)) {
        StepButton(smallerLabel, smallerDescription, onSmaller)
        SettingsText(
            text = value,
            modifier = Modifier.widthIn(min = 48.dp),
            size = 15.5f,
            weight = 700,
            align = TextAlign.Center,
            tabular = true,
        )
        StepButton(largerLabel, largerDescription, onLarger)
    }
}

@Composable
private fun StepButton(label: String, description: String, onClick: (() -> Unit)?) {
    val source = remember { MutableInteractionSource() }
    val pressed by source.collectIsPressedAsState()
    Box(
        Modifier
            .size(44.dp, 38.dp)
            .alpha(if (onClick == null) .38f else 1f)
            .background(if (pressed) sid.pill else sid.card, RoundedCornerShape(12.dp))
            .clickable(
                interactionSource = source,
                indication = null,
                enabled = onClick != null,
                role = Role.Button,
                onClick = { onClick?.invoke() },
            )
            .semantics { contentDescription = description },
        contentAlignment = Alignment.Center,
    ) {
        SettingsText(label, size = 15f, weight = 750, maxLines = 1)
    }
}

/**
 * The design's address bar picker (`.bp`): two cards, each with a little phone that has the address bar where that
 * choice puts it. The chosen card has an accent ring and accent colours.
 */
@Composable
internal fun SettingsBarPicker(
    onTop: Boolean,
    onChange: (Boolean) -> Unit,
    bottomLabel: String,
    topLabel: String,
    modifier: Modifier = Modifier,
) {
    Row(modifier.fillMaxWidth().selectableGroup(), horizontalArrangement = Arrangement.spacedBy(10.dp)) {
        BarChoice(bottomLabel, atTop = false, selected = !onTop, onClick = { onChange(false) }, Modifier.weight(1f))
        BarChoice(topLabel, atTop = true, selected = onTop, onClick = { onChange(true) }, Modifier.weight(1f))
    }
}

@Composable
private fun BarChoice(label: String, atTop: Boolean, selected: Boolean, onClick: () -> Unit, modifier: Modifier) {
    val shape = RoundedCornerShape(18.dp)
    val ring by animateDpAsState(if (selected) 2.5.dp else 2.dp, tween(200), label = "barRingWidth")
    val ringColor by animateColorAsState(
        targetValue = if (selected) sid.accent else sid.accent.copy(alpha = 0f),
        animationSpec = tween(200),
        label = "barRing",
    )
    val ink by animateColorAsState(if (selected) sid.accent else sid.ink, tween(200), label = "barInk")
    Column(
        modifier
            .clip(shape)
            .background(sid.wash)
            .border(ring, ringColor, shape)
            .selectable(
                selected = selected,
                interactionSource = remember { MutableInteractionSource() },
                indication = null,
                role = Role.RadioButton,
                onClick = onClick,
            )
            .padding(start = 10.dp, top = 14.dp, end = 10.dp, bottom = 12.dp),
        horizontalAlignment = Alignment.CenterHorizontally,
        verticalArrangement = Arrangement.spacedBy(9.dp),
    ) {
        PhoneMock(ink, atTop)
        SettingsText(label, size = 13.5f, weight = 660, color = ink, align = TextAlign.Center)
    }
}

/** `.mp`: a 48 x 80 phone outline with the address bar's pill at the top or the bottom and the home bar under it. */
@Composable
private fun PhoneMock(color: Color, atTop: Boolean) {
    Canvas(Modifier.size(48.dp, 80.dp)) {
        val line = 2.dp.toPx()
        val body = color.copy(alpha = .92f)
        drawRoundRect(
            color = body,
            topLeft = Offset(line / 2, line / 2),
            size = Size(size.width - line, size.height - line),
            cornerRadius = CornerRadius(10.dp.toPx()),
            style = Stroke(line),
        )
        val left = 8.dp.toPx()
        val width = 32.dp.toPx()
        drawRoundRect(
            color = color.copy(alpha = .4f * .92f),
            topLeft = Offset(left, 69.dp.toPx()),
            size = Size(width, 4.dp.toPx()),
            cornerRadius = CornerRadius(2.dp.toPx()),
        )
        drawRoundRect(
            color = body,
            topLeft = Offset(left, (if (atTop) 8.dp else 54.dp).toPx()),
            size = Size(width, 10.dp.toPx()),
            cornerRadius = CornerRadius(5.dp.toPx()),
        )
    }
}
