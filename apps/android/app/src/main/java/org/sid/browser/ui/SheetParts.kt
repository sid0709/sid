package org.sid.browser.ui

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
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicText
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.RectangleShape
import androidx.compose.ui.graphics.Shape
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.selected
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.AnnotatedString
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.LineHeightStyle
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.TextUnit
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.em
import androidx.compose.ui.unit.sp

/**
 * Text as the design sets it: [size] in sp (the CSS px), [weight] as the CSS number, [lineHeight] as the CSS multiple and
 * [spacing] as the CSS `letter-spacing` in em. The line is centred in its box the way a browser does it.
 */
internal fun sheetStyle(
    size: Float,
    color: Color,
    weight: Int = 400,
    lineHeight: Float = 1.45f,
    spacing: Float = 0f,
    align: TextAlign = TextAlign.Unspecified,
    tabular: Boolean = false,
    mono: Boolean = false,
): TextStyle = TextStyle(
    color = color,
    fontSize = size.sp,
    fontWeight = FontWeight(weight),
    lineHeight = (size * lineHeight).sp,
    letterSpacing = if (spacing == 0f) TextUnit.Unspecified else spacing.em,
    textAlign = align,
    fontFamily = if (mono) FontFamily.Monospace else null,
    fontFeatureSettings = if (tabular) "tnum" else null,
    lineHeightStyle = LineHeightStyle(LineHeightStyle.Alignment.Center, LineHeightStyle.Trim.None),
)

/** A line or a block of text in the design's type; [maxLines] other than unlimited ends in an ellipsis. */
@Composable
internal fun SheetText(
    text: String,
    size: Float,
    modifier: Modifier = Modifier,
    color: Color = sid.ink,
    weight: Int = 400,
    lineHeight: Float = 1.45f,
    spacing: Float = 0f,
    align: TextAlign = TextAlign.Unspecified,
    maxLines: Int = Int.MAX_VALUE,
    tabular: Boolean = false,
    mono: Boolean = false,
) {
    BasicText(
        text = text,
        modifier = modifier,
        style = sheetStyle(size, color, weight, lineHeight, spacing, align, tabular, mono),
        maxLines = maxLines,
        overflow = if (maxLines == Int.MAX_VALUE) TextOverflow.Clip else TextOverflow.Ellipsis,
    )
}

/** [SheetText] for a text with parts in other weights (the matches in a suggestion). */
@Composable
internal fun SheetText(
    text: AnnotatedString,
    size: Float,
    modifier: Modifier = Modifier,
    color: Color = sid.ink,
    weight: Int = 400,
    lineHeight: Float = 1.45f,
    maxLines: Int = 1,
) {
    BasicText(
        text = text,
        modifier = modifier,
        style = sheetStyle(size, color, weight, lineHeight),
        maxLines = maxLines,
        overflow = TextOverflow.Ellipsis,
    )
}

/**
 * A tap that is felt without a ripple: while the finger is down the shape takes the [pressed] colour (`:active` in the
 * design). A disabled target does nothing and shows nothing.
 */
@Composable
internal fun Modifier.sheetTap(
    onClick: () -> Unit,
    enabled: Boolean = true,
    role: Role? = Role.Button,
    shape: Shape = RectangleShape,
    pressed: Color = sid.pill,
    onClickLabel: String? = null,
): Modifier {
    val source = remember { MutableInteractionSource() }
    val down by source.collectIsPressedAsState()
    return this
        .clip(shape)
        .background(if (down && enabled) pressed else Color.Transparent)
        .clickable(interactionSource = source, indication = null, enabled = enabled, role = role, onClickLabel = onClickLabel, onClick = onClick)
}

/**
 * The head of a sheet (`.sh-h`): a [leading] picture, a title and a line under it, and what comes [trailing]. Dragging it
 * down closes the sheet.
 */
@Composable
internal fun SheetHeader(
    title: String,
    subtitle: String?,
    modifier: Modifier = Modifier,
    trailing: (@Composable () -> Unit)? = null,
    leading: @Composable () -> Unit,
) {
    Row(
        modifier
            .fillMaxWidth()
            .then(LocalSheetDrag.current)
            .padding(start = 2.dp, end = 2.dp, top = 2.dp, bottom = 14.dp),
        horizontalArrangement = Arrangement.spacedBy(12.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        leading()
        Column(Modifier.weight(1f)) {
            SheetText(title, 16f, Modifier.semantics { heading() }, weight = 700, maxLines = 1)
            if (subtitle != null) SheetText(subtitle, 13f, color = sid.muted, maxLines = 1)
        }
        trailing?.invoke()
    }
}

/** The small pill beside a header (`.chip-btn`): an icon and a word or a number, in the accent colour. */
@Composable
internal fun SheetChip(icon: String, text: String, description: String, onClick: () -> Unit) {
    val shape = RoundedCornerShape(17.dp)
    Row(
        Modifier
            .height(34.dp)
            .background(sid.wash, shape)
            .sheetTap(onClick, shape = shape, onClickLabel = description)
            .padding(horizontal = 12.dp),
        horizontalArrangement = Arrangement.spacedBy(6.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        SidIcon(icon, size = 16.dp, tint = sid.accent)
        SheetText(text, 13f, color = sid.accent, weight = 650, maxLines = 1)
    }
}

/** What a [SheetList] is made of: its rows, in order. */
internal class SheetListScope {
    internal val rows = mutableListOf<@Composable () -> Unit>()

    /** Adds a row; the hairline between rows is drawn by the list. */
    fun row(content: @Composable () -> Unit) {
        rows += content
    }
}

/** A group of rows on a wash panel with 18 dp corners (`.lst`); rows are 54 dp or taller and a hairline apart. */
@Composable
internal fun SheetList(modifier: Modifier = Modifier, content: SheetListScope.() -> Unit) {
    val scope = SheetListScope().apply(content)
    Column(modifier.fillMaxWidth().clip(RoundedCornerShape(18.dp)).background(sid.wash)) {
        scope.rows.forEachIndexed { index, row ->
            // `.row+.row::before`: a 1 dp line from 52 dp in (16 padding, 22 icon, 14 gap) to the edge.
            if (index > 0) Box(Modifier.fillMaxWidth().padding(start = 52.dp).height(1.dp).background(sid.line))
            row()
        }
    }
}

/**
 * A row of a [SheetList] (`.row`): an [icon], a [label] with a smaller line under it, and what comes [trailing]. Without
 * [onClick] it is a plain row (for a stepper or a switch that handle the touch themselves). A [selected] other than null
 * is what a screen reader says of a choice among rows.
 */
@Composable
internal fun SheetRow(
    label: String,
    modifier: Modifier = Modifier,
    icon: String? = null,
    small: String? = null,
    enabled: Boolean = true,
    minHeight: Dp = 54.dp,
    role: Role? = Role.Button,
    selected: Boolean? = null,
    trailing: (@Composable () -> Unit)? = null,
    onClick: (() -> Unit)? = null,
) {
    Row(
        modifier
            .fillMaxWidth()
            .alpha(if (enabled) 1f else .4f)
            .then(if (onClick != null) Modifier.sheetTap(onClick, enabled, role) else Modifier)
            .then(if (selected != null) Modifier.semantics { this.selected = selected } else Modifier)
            .heightIn(min = minHeight)
            .padding(horizontal = 16.dp),
        horizontalArrangement = Arrangement.spacedBy(14.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        if (icon != null) SidIcon(icon, size = 22.dp, tint = sid.muted)
        Column(Modifier.weight(1f)) {
            SheetText(label, 15.5f)
            if (small != null) SheetText(small, 12.5f, color = sid.muted)
        }
        trailing?.invoke()
    }
}

/** The arrow at the end of a row that opens another screen (`.chev`). */
@Composable
internal fun SheetChevron() {
    SidIcon("chev", size = 18.dp, tint = sid.muted, modifier = Modifier.alpha(.7f))
}

/** A short paragraph under a group (`.hint`). */
@Composable
internal fun SheetHint(text: String, modifier: Modifier = Modifier) {
    SheetText(text, 12.5f, modifier.padding(start = 4.dp, end = 4.dp, top = 8.dp), color = sid.muted, lineHeight = 1.5f)
}

/** A small heading over a group (`.grp h3`). */
@Composable
internal fun SheetCaption(text: String, modifier: Modifier = Modifier) {
    SheetText(text, 12.5f, modifier.padding(start = 8.dp, end = 8.dp, bottom = 8.dp), color = sid.muted, weight = 700, spacing = .03f)
}

/** The icon tile of a header (`.fav.sid`): the wash colour with a picture in it, as big as a site's tile. */
@Composable
internal fun SheetIconTile(icon: String, tint: Color = sid.brand) {
    Box(Modifier.size(34.dp).clip(RoundedCornerShape(10.dp)).background(sid.wash), contentAlignment = Alignment.Center) {
        SidIcon(icon, tint = tint)
    }
}
