package org.sid.browser.ui

import androidx.compose.animation.animateColorAsState
import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.animation.core.tween
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.interaction.collectIsPressedAsState
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.WindowInsetsSides
import androidx.compose.foundation.layout.displayCutout
import androidx.compose.foundation.layout.defaultMinSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.only
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.systemBars
import androidx.compose.foundation.layout.union
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.layout.windowInsetsPadding
import androidx.compose.foundation.selection.selectable
import androidx.compose.foundation.selection.selectableGroup
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.foundation.text.KeyboardActions
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.geometry.Rect
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.platform.LocalSoftwareKeyboardController
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import org.sid.browser.R
import org.sid.browser.agent.SidMark

/** The agent segment counts agent tabs. The app has none yet (the segment opens the agent demo), so it reads 0. */
private const val AGENT_TABS = 0

/** Glow under the New tab button (`rgba(39,80,214,.32)`): the same blue in every look. */
private val GlowBlue = Color(39, 80, 214, 82)

/** The head of the switcher (`.sw-head`): the segments, or the search field, and the round "..." button. */
@Composable
internal fun SwitcherHead(
    searching: Boolean,
    query: String,
    privateMode: Boolean,
    normalCount: Int,
    privateCount: Int,
    privateAvailable: Boolean,
    onQuery: (String) -> Unit,
    onSetPrivate: (Boolean) -> Unit,
    onOpenAgent: (() -> Unit)?,
    onMore: (Rect) -> Unit,
    modifier: Modifier = Modifier,
) {
    val more = remember { SwitcherAnchor() }
    Row(
        modifier = modifier.fillMaxWidth().padding(start = 14.dp, end = 14.dp, top = 12.dp, bottom = 6.dp),
        horizontalArrangement = Arrangement.spacedBy(8.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        if (searching) {
            SwitcherSearchField(query, onQuery, Modifier.weight(1f))
        } else {
            SwitcherSegments(
                privateMode = privateMode,
                normalCount = normalCount,
                privateCount = privateCount,
                privateAvailable = privateAvailable,
                onSetPrivate = onSetPrivate,
                onOpenAgent = onOpenAgent,
                modifier = Modifier.weight(1f),
            )
        }
        SwitcherPress(
            onClick = { onMore(more.bounds) },
            modifier = Modifier.size(44.dp).switcherAnchor(more),
            rest = sid.wash,
            description = stringResource(R.string.common_more_options),
        ) { SidIcon("dots") }
    }
}

/** Tabs, Private and Agent (`.seg`). The chosen one is lifted on a card; Agent opens its own screen and never stays chosen. */
@Composable
private fun SwitcherSegments(
    privateMode: Boolean,
    normalCount: Int,
    privateCount: Int,
    privateAvailable: Boolean,
    onSetPrivate: (Boolean) -> Unit,
    onOpenAgent: (() -> Unit)?,
    modifier: Modifier = Modifier,
) {
    // With three segments the design makes the labels and icons smaller (`.seg.three`).
    val compact = privateAvailable && onOpenAgent != null
    Row(
        modifier = modifier
            .clip(RoundedCornerShape(14.dp))
            .background(sid.wash)
            .padding(3.dp)
            .selectableGroup(),
        horizontalArrangement = Arrangement.spacedBy(2.dp),
    ) {
        SwitcherSegment(
            selected = !privateMode,
            label = stringResource(R.string.tabs_switch_regular, normalCount),
            compact = compact,
            onClick = { onSetPrivate(false) },
            modifier = Modifier.weight(1f),
        ) { tint, size -> SidIcon("grid", size = size, tint = tint) }
        if (privateAvailable) {
            SwitcherSegment(
                selected = privateMode,
                label = stringResource(R.string.tabs_switch_private, privateCount),
                compact = compact,
                onClick = { onSetPrivate(true) },
                modifier = Modifier.weight(1f),
            ) { tint, size -> SidIcon("mask", size = size, tint = tint) }
        }
        if (onOpenAgent != null) {
            SwitcherSegment(
                selected = false,
                label = stringResource(R.string.switcher_agent_count, AGENT_TABS),
                compact = compact,
                onClick = onOpenAgent,
                modifier = Modifier.weight(1f),
            ) { _, size ->
                // The Sid mark (82.56 x 100) fits the icon box by its height; it is blue whatever the segment's colour.
                Box(Modifier.size(size), contentAlignment = Alignment.Center) {
                    SidMark(width = size * 0.8256f, tint = sid.brand)
                }
            }
        }
    }
}

/** One segment (`.seg button`): an icon and a label, whose colours and card fade over 0.2 s. */
@Composable
private fun SwitcherSegment(
    selected: Boolean,
    label: String,
    compact: Boolean,
    onClick: () -> Unit,
    modifier: Modifier,
    icon: @Composable (tint: Color, size: Dp) -> Unit,
) {
    val ink by animateColorAsState(if (selected) sid.ink else sid.muted, tween(200), label = "segment ink")
    val fill by animateColorAsState(if (selected) sid.card else sid.card.copy(alpha = 0f), tween(200), label = "segment fill")
    Row(
        modifier = modifier
            .height(36.dp)
            .then(
                if (selected) {
                    Modifier.switcherShadow(Color.Black.copy(alpha = .16f), blur = 3.dp, dy = 1.dp, radius = 11.dp)
                } else {
                    Modifier
                },
            )
            .clip(RoundedCornerShape(11.dp))
            .background(fill)
            .selectable(
                selected = selected,
                interactionSource = remember { MutableInteractionSource() },
                indication = null,
                role = Role.Tab,
                onClick = onClick,
            )
            .padding(horizontal = if (compact) 3.dp else 8.dp),
        horizontalArrangement = Arrangement.spacedBy(if (compact) 4.dp else 6.dp, Alignment.CenterHorizontally),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        icon(ink, if (compact) 15.dp else 17.dp)
        SwitcherText(label, switcherStyle(ink, if (compact) 13f else 14f, 620), maxLines = 1)
    }
}

/** The search field that takes the place of the segments (`.lib-search`, 40 high): it filters the cards as one types. */
@Composable
private fun SwitcherSearchField(query: String, onQuery: (String) -> Unit, modifier: Modifier = Modifier) {
    val focus = remember { FocusRequester() }
    val keyboard = LocalSoftwareKeyboardController.current
    val hint = stringResource(R.string.switcher_search_tabs)
    LaunchedEffect(Unit) { focus.requestFocus() }
    Row(
        modifier = modifier
            .height(40.dp)
            .clip(RoundedCornerShape(21.dp))
            .background(sid.wash)
            .padding(horizontal = 14.dp),
        horizontalArrangement = Arrangement.spacedBy(8.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        SidIcon("search", size = 18.dp, tint = sid.muted)
        BasicTextField(
            value = query,
            onValueChange = onQuery,
            modifier = Modifier.weight(1f).focusRequester(focus).semantics { contentDescription = hint },
            textStyle = switcherStyle(sid.ink, 16f),
            singleLine = true,
            cursorBrush = SolidColor(sid.ink),
            keyboardOptions = KeyboardOptions(imeAction = ImeAction.Search),
            keyboardActions = KeyboardActions(onSearch = { keyboard?.hide() }),
            decorationBox = { field ->
                Box(contentAlignment = Alignment.CenterStart) {
                    if (query.isEmpty()) SwitcherText(hint, switcherStyle(sid.muted, 16f), maxLines = 1)
                    field()
                }
            },
        )
    }
}

/**
 * The foot of the switcher (`.sw-foot`): search on the left, New tab in the middle, Done on the right, over a fade into
 * the background so that cards slide under it. [bottom] is the system bar below it, at least 8 dp.
 */
@Composable
internal fun SwitcherFoot(
    privateMode: Boolean,
    bottom: Dp,
    onSearch: () -> Unit,
    onNewTab: () -> Unit,
    onDone: () -> Unit,
    modifier: Modifier = Modifier,
) {
    val ground = sid.bg
    Box(
        modifier = modifier
            .fillMaxWidth()
            .background(Brush.verticalGradient(0f to ground.copy(alpha = 0f), .42f to ground, 1f to ground)),
        contentAlignment = Alignment.BottomCenter,
    ) {
        Row(
            modifier = Modifier
                .windowInsetsPadding(WindowInsets.systemBars.union(WindowInsets.displayCutout).only(WindowInsetsSides.Horizontal))
                .widthIn(max = 720.dp)
                .fillMaxWidth()
                .padding(start = 14.dp, end = 14.dp, top = 26.dp, bottom = bottom + 8.dp),
            horizontalArrangement = Arrangement.SpaceBetween,
            verticalAlignment = Alignment.CenterVertically,
        ) {
            SwitcherFootButton(onClick = onSearch, description = stringResource(R.string.switcher_search_tabs)) {
                SidIcon("search", size = 22.dp, tint = sid.accent)
            }
            SwitcherNewTab(
                label = stringResource(if (privateMode) R.string.common_new_private_tab else R.string.common_new_tab),
                onClick = onNewTab,
            )
            SwitcherFootButton(onClick = onDone) {
                SwitcherText(stringResource(R.string.common_done), switcherStyle(sid.accent, 14f, 680), maxLines = 1)
            }
        }
    }
}

/** A quiet button of the foot (`.sw-txt`): at least 64 wide, 46 high, fills on a press. */
@Composable
private fun SwitcherFootButton(onClick: () -> Unit, description: String? = null, content: @Composable () -> Unit) {
    SwitcherPress(
        onClick = onClick,
        modifier = Modifier.defaultMinSize(minWidth = 64.dp).height(46.dp),
        shape = RoundedCornerShape(23.dp),
        description = description,
    ) { Box(Modifier.padding(horizontal = 14.dp)) { content() } }
}

/** The big New tab button (`.fab`): the accent colour with a blue glow, a little smaller while pressed. */
@Composable
private fun SwitcherNewTab(label: String, onClick: () -> Unit) {
    val source = remember { MutableInteractionSource() }
    val down by source.collectIsPressedAsState()
    val scale by animateFloatAsState(if (down) .95f else 1f, tween(150, easing = SwitcherEase), label = "new tab press")
    Row(
        modifier = Modifier
            .height(54.dp)
            .graphicsLayer {
                scaleX = scale
                scaleY = scale
            }
            .switcherShadow(GlowBlue, blur = 24.dp, dy = 10.dp, radius = 27.dp)
            .clip(RoundedCornerShape(27.dp))
            .background(sid.accent)
            .clickable(interactionSource = source, indication = null, role = Role.Button, onClick = onClick)
            .padding(start = 18.dp, end = 24.dp),
        horizontalArrangement = Arrangement.spacedBy(8.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        SidIcon("plus", size = 22.dp, tint = sid.onAccent)
        SwitcherText(label, switcherStyle(sid.onAccent, 14f, 720), maxLines = 1)
    }
}
