package org.sid.browser.ui.settings

import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.animation.core.tween
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.interaction.collectIsPressedAsState
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.RowScope
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.selection.selectable
import androidx.compose.foundation.selection.toggleable
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicText
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.LineHeightStyle
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.em
import androidx.compose.ui.unit.sp
import org.sid.browser.ui.SidIcon
import org.sid.browser.ui.sid

// What every Settings page is made of, drawn as the design's `.grp`, `.lst`, `.row` and `.hint` (overlays.css). One
// row is one touch target: the switch inside a switch row and the check inside a choice row carry no click handler
// of their own, the whole row toggles or selects. Rows belong in a SettingsCard, which cuts off the first divider.

/** The design's `.row` height, and the 60 dp of a row with a second line or a switch (`swRow`). */
private val PLAIN_ROW = 54.dp
private val TALL_ROW = 60.dp

/**
 * The design's text: [size] in sp and [weight] as the CSS gives them, [lineHeight] times the size (the page's 1.45
 * unless the CSS says otherwise), [spacing] in em; [tabular] gives digits of one width. Drawn by hand so no Material
 * type style leaks in.
 */
@Composable
internal fun SettingsText(
    text: String,
    modifier: Modifier = Modifier,
    size: Float = 14f,
    weight: Int = 400,
    color: Color = sid.ink,
    lineHeight: Float = 1.45f,
    spacing: Float = 0f,
    align: TextAlign = TextAlign.Start,
    maxLines: Int = Int.MAX_VALUE,
    tabular: Boolean = false,
    monospace: Boolean = false,
) {
    BasicText(
        text = text,
        modifier = modifier,
        style = TextStyle(
            color = color,
            fontSize = size.sp,
            fontWeight = FontWeight(weight),
            fontFamily = if (monospace) FontFamily.Monospace else null,
            fontFeatureSettings = if (tabular) "tnum" else null,
            lineHeight = (size * lineHeight).sp,
            letterSpacing = spacing.em,
            textAlign = align,
            lineHeightStyle = LineHeightStyle(LineHeightStyle.Alignment.Center, LineHeightStyle.Trim.None),
        ),
        maxLines = maxLines,
        overflow = if (maxLines == Int.MAX_VALUE) TextOverflow.Clip else TextOverflow.Ellipsis,
    )
}

/** `.row+.row::before`: a 1 dp line from 52 dp in, drawn just above the row (the first one falls outside its card). */
private fun Modifier.rowDivider(color: Color): Modifier = drawBehind {
    val inset = 52.dp.toPx()
    val thickness = 1.dp.toPx()
    drawRect(color, Offset(inset, -thickness), Size(size.width - inset, thickness))
}

/** `box-shadow: 0 0 0 1px var(--line)`: a hairline just outside the card. */
private fun Modifier.outerRing(color: Color, radius: Dp): Modifier = drawBehind {
    val grow = 1.dp.toPx()
    drawRoundRect(
        color = color,
        topLeft = Offset(-grow, -grow),
        size = Size(size.width + 2 * grow, size.height + 2 * grow),
        cornerRadius = CornerRadius(radius.toPx() + grow),
    )
}

/**
 * The frame every row shares: [minHeight], 16 dp at the sides, 14 dp between the parts, the pill colour while it is
 * pressed. `action` builds what the row does from the interaction source the press colour listens to.
 */
@Composable
private fun RowFrame(
    action: (MutableInteractionSource) -> Modifier,
    minHeight: Dp,
    modifier: Modifier = Modifier,
    dimmed: Boolean = false,
    highlighted: Boolean = false,
    content: @Composable RowScope.() -> Unit,
) {
    val source = remember { MutableInteractionSource() }
    val pressed by source.collectIsPressedAsState()
    val opacity by animateFloatAsState(if (dimmed) .4f else 1f, tween(150), label = "rowDim")
    val fill = when {
        pressed -> sid.pill
        highlighted -> sid.wash
        else -> Color.Transparent
    }
    Row(
        modifier
            .fillMaxWidth()
            .rowDivider(sid.line)
            .alpha(opacity)
            .then(action(source))
            .background(fill)
            .heightIn(min = minHeight)
            .padding(horizontal = 16.dp, vertical = 8.dp),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(14.dp),
        content = content,
    )
}

/** The words of a row: the title (15.5 sp) and under it, when there is one, the muted second line (12.5 sp). */
@Composable
private fun RowScope.RowLabel(title: String, summary: String?, titleColor: Color = sid.ink) {
    Column(Modifier.weight(1f)) {
        SettingsText(title, size = 15.5f, color = titleColor)
        if (summary != null) SettingsText(summary, size = 12.5f, color = sid.muted)
    }
}

/** A row that does nothing when pressed, for what is not a button: a sample, a field, a stepper. */
@Composable
internal fun SettingsStaticRow(
    modifier: Modifier = Modifier,
    minHeight: Dp = PLAIN_ROW,
    dimmed: Boolean = false,
    content: @Composable RowScope.() -> Unit,
) {
    RowFrame(action = { Modifier }, minHeight = minHeight, modifier = modifier, dimmed = dimmed, content = content)
}

/**
 * A row with a title, a second line if [summary] is given, an [icon] in front and anything at its end. It acts when
 * [onClick] is given; [enabled] false dims it as the design dims a disabled row.
 */
@Composable
internal fun SettingsRow(
    title: String,
    modifier: Modifier = Modifier,
    summary: String? = null,
    icon: String? = null,
    iconTint: Color = sid.muted,
    enabled: Boolean = true,
    onClick: (() -> Unit)? = null,
    trailing: (@Composable () -> Unit)? = null,
) {
    RowFrame(
        action = { source ->
            if (onClick == null) {
                Modifier
            } else {
                Modifier.clickable(
                    interactionSource = source,
                    indication = null,
                    enabled = enabled,
                    role = Role.Button,
                    onClick = onClick,
                )
            }
        },
        minHeight = if (summary == null) PLAIN_ROW else TALL_ROW,
        modifier = modifier,
        dimmed = !enabled,
    ) {
        if (icon != null) SidIcon(icon, size = 22.dp, tint = iconTint)
        RowLabel(title, summary)
        trailing?.invoke()
    }
}

/** A row with a switch at its end. */
@Composable
internal fun SettingsSwitchRow(
    title: String,
    summary: String?,
    checked: Boolean,
    onCheckedChange: (Boolean) -> Unit,
    modifier: Modifier = Modifier,
    enabled: Boolean = true,
) {
    RowFrame(
        action = { source ->
            Modifier.toggleable(
                value = checked,
                interactionSource = source,
                indication = null,
                enabled = enabled,
                role = Role.Switch,
                onValueChange = onCheckedChange,
            )
        },
        minHeight = TALL_ROW,
        modifier = modifier,
        dimmed = !enabled,
    ) {
        RowLabel(title, summary)
        SettingsSwitch(checked)
    }
}

/** A row that is one choice of a list: the chosen one carries the accent check. */
@Composable
internal fun SettingsRadioRow(
    title: String,
    summary: String?,
    selected: Boolean,
    onSelect: () -> Unit,
    modifier: Modifier = Modifier,
) {
    RowFrame(
        action = { source ->
            Modifier.selectable(
                selected = selected,
                interactionSource = source,
                indication = null,
                role = Role.RadioButton,
                onClick = onSelect,
            )
        },
        minHeight = if (summary == null) PLAIN_ROW else TALL_ROW,
        modifier = modifier,
    ) {
        RowLabel(title, summary)
        if (selected) SidIcon("check", size = 22.dp, tint = sid.accent)
    }
}

/**
 * A row that goes somewhere. `inPane` is the two-pane layout: the row then marks the open section (a wash behind it,
 * its title in the accent colour) and has no chevron.
 */
@Composable
internal fun SettingsEntryRow(
    title: String,
    summary: String?,
    onClick: () -> Unit,
    modifier: Modifier = Modifier,
    selected: Boolean = false,
    inPane: Boolean = false,
) {
    RowFrame(
        action = { source ->
            if (inPane) {
                Modifier.selectable(
                    selected = selected,
                    interactionSource = source,
                    indication = null,
                    role = Role.Tab,
                    onClick = onClick,
                )
            } else {
                Modifier.clickable(interactionSource = source, indication = null, role = Role.Button, onClick = onClick)
            }
        },
        minHeight = TALL_ROW,
        modifier = modifier,
        highlighted = selected,
    ) {
        RowLabel(title, summary, if (selected) sid.accent else sid.ink)
        if (!inPane) SidIcon("chev", size = 18.dp, tint = sid.muted.copy(alpha = .7f))
    }
}

/** `.grp h3`: the small muted heading above a group. */
@Composable
internal fun SettingsHeading(text: String, modifier: Modifier = Modifier) {
    SettingsText(
        text = text,
        modifier = modifier.padding(start = 8.dp, end = 8.dp, bottom = 8.dp).semantics { heading() },
        size = 12.5f,
        weight = 700,
        color = sid.muted,
        spacing = .03f,
    )
}

/** `.hint`: explaining text under a group of rows. */
@Composable
internal fun SettingsNote(text: String, modifier: Modifier = Modifier, color: Color = sid.muted) {
    SettingsText(
        text = text,
        modifier = modifier.fillMaxWidth().padding(start = 4.dp, top = 8.dp, end = 4.dp),
        size = 12.5f,
        color = color,
        lineHeight = 1.5f,
    )
}

/** `.grp`: an optional heading and what belongs under it, 20 dp above the next group. */
@Composable
internal fun SettingsGroup(title: String? = null, content: @Composable ColumnScope.() -> Unit) {
    Column(Modifier.fillMaxWidth().padding(bottom = 20.dp)) {
        if (title != null) SettingsHeading(title)
        content()
    }
}

/**
 * `.grp .lst`: rows on the card colour with rounded corners and a hairline round them. In a sheet (`inSheet`) the
 * list is the wash colour with no hairline, as the design draws it there.
 */
@Composable
internal fun SettingsCard(
    modifier: Modifier = Modifier,
    inSheet: Boolean = false,
    content: @Composable ColumnScope.() -> Unit,
) {
    Column(
        modifier
            .fillMaxWidth()
            .then(if (inSheet) Modifier else Modifier.outerRing(sid.line, CARD_RADIUS))
            .clip(RoundedCornerShape(CARD_RADIUS))
            .background(if (inSheet) sid.wash else sid.card),
        content = content,
    )
}

private val CARD_RADIUS = 18.dp
