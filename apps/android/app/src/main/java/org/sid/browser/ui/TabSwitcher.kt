package org.sid.browser.ui

import android.graphics.Bitmap
import androidx.activity.compose.BackHandler
import androidx.compose.animation.core.Animatable
import androidx.compose.animation.core.tween
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.WindowInsetsSides
import androidx.compose.foundation.layout.displayCutout
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.ime
import androidx.compose.foundation.layout.only
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.systemBars
import androidx.compose.foundation.layout.union
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.layout.windowInsetsPadding
import androidx.compose.foundation.lazy.grid.GridCells
import androidx.compose.foundation.lazy.grid.LazyVerticalGrid
import androidx.compose.foundation.lazy.grid.items
import androidx.compose.foundation.lazy.grid.rememberLazyGridState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.runtime.snapshotFlow
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Rect
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.platform.LocalConfiguration
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.res.pluralStringResource
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.coerceAtLeast
import androidx.compose.ui.unit.dp
import kotlinx.coroutines.flow.first
import org.sid.browser.R
import uniffi.sid_mobile.MobileClosedTab
import uniffi.sid_mobile.MobileTab

/** Most recently closed tabs listed in the menu. */
private const val MOST_CLOSED_SHOWN = 8

/** A window at least this wide (in dp) gets as many columns as fit; a narrower one always gets two, as the design has. */
private const val WIDE_WIDTH_DP = 600

/** The widest the switcher's content gets; on a wider screen it stays in the middle. */
private const val CONTENT_MAX_WIDTH_DP = 720

/** The menu of one card, open at [anchor] (the card's title row, in the switcher's own coordinates). */
private class CardMenu(val tab: MobileTab, val anchor: Rect)

/** What the close-all sheet says. It is fixed when the sheet opens, so that it does not change as the tabs close. */
private class CloseAllQuestion(val title: String, val message: String)

/**
 * The tab switcher, drawn as the design draws it: a switch between Tabs, Private and Agent with a round menu button, a
 * grid of cards (a tile, a name, a close button and a picture of the page each), and a foot with search, New tab and
 * Done. It fills its parent, draws its own background and keeps clear of the system bars.
 */
@Composable
internal fun TabSwitcher(
    tabs: List<MobileTab>,
    activeId: ULong?,
    privateMode: Boolean,
    normalCount: Int,
    privateCount: Int,
    privateAvailable: Boolean,
    previews: Map<ULong, Bitmap>,
    closedTabs: List<MobileClosedTab>,
    onSelect: (ULong) -> Unit,
    onClose: (ULong) -> Unit,
    onNewTab: () -> Unit,
    onSetPrivate: (Boolean) -> Unit,
    onCloseAll: () -> Unit,
    onReopen: (index: UInt) -> Unit,
    onMove: (id: ULong, before: ULong) -> Unit,
    onDismiss: () -> Unit,
    onOpenAgent: (() -> Unit)? = null,
    modifier: Modifier = Modifier,
) {
    var searching by remember { mutableStateOf(false) }
    var query by remember { mutableStateOf("") }
    var mainOpen by remember { mutableStateOf(false) }
    var mainAnchor by remember { mutableStateOf(Rect.Zero) }
    var cardOpen by remember { mutableStateOf(false) }
    var cardMenu by remember { mutableStateOf<CardMenu?>(null) }
    var asking by remember { mutableStateOf(false) }
    var question by remember { mutableStateOf(CloseAllQuestion("", "")) }
    // The last one composed is the first to hear Back: the question, then a menu, then the search, then the switcher.
    BackHandler(onBack = onDismiss)
    BackHandler(enabled = searching) {
        searching = false
        query = ""
    }
    BackHandler(enabled = mainOpen || cardOpen) {
        mainOpen = false
        cardOpen = false
    }
    BackHandler(enabled = asking) { asking = false }

    val newTabTitle = stringResource(R.string.tabs_new_tab_title)
    val untitled = stringResource(R.string.common_untitled)
    val labels = remember(tabs, newTabTitle, untitled) {
        tabs.associate { tab -> tab.id to tabLabel(tab, newTabTitle, untitled) }
    }
    val filter = query.trim().lowercase()
    val shown = if (filter.isEmpty()) {
        tabs
    } else {
        tabs.filter { tab -> labels.getValue(tab.id).let { name -> "${name.title} ${name.host}".lowercase().contains(filter) } }
    }
    val closeAllTitle = stringResource(if (privateMode) R.string.tabs_close_all_private_title else R.string.tabs_close_all_title)
    val closeAllMessage = pluralStringResource(
        if (privateMode) R.plurals.tabs_close_all_private_message else R.plurals.tabs_close_all_message,
        tabs.size,
        tabs.size,
    )

    val density = LocalDensity.current
    val sides = WindowInsets.systemBars.union(WindowInsets.displayCutout)
    // The foot rests on the system bar, or on the keyboard while one types a search; 8 dp at least.
    val bottom = with(density) { WindowInsets.systemBars.union(WindowInsets.ime).getBottom(density).toDp() }.coerceAtLeast(8.dp)
    val appear = remember { Animatable(0f) }
    LaunchedEffect(Unit) { appear.animateTo(1f, tween(220, easing = SwitcherPlainEase)) }
    val origin = remember { SwitcherAnchor() }
    val pageWidth = LocalConfiguration.current.screenWidthDp.dp

    Box(
        modifier = modifier
            .fillMaxSize()
            .graphicsLayer { alpha = appear.value }
            .background(sid.bg)
            .switcherAnchor(origin),
    ) {
        Box(
            modifier = Modifier
                .fillMaxSize()
                .windowInsetsPadding(sides.only(WindowInsetsSides.Horizontal + WindowInsetsSides.Top)),
            contentAlignment = Alignment.TopCenter,
        ) {
            Column(Modifier.fillMaxHeight().widthIn(max = CONTENT_MAX_WIDTH_DP.dp).fillMaxWidth()) {
                SwitcherHead(
                    searching = searching,
                    query = query,
                    privateMode = privateMode,
                    normalCount = normalCount,
                    privateCount = privateCount,
                    privateAvailable = privateAvailable,
                    onQuery = { query = it },
                    onSetPrivate = onSetPrivate,
                    onOpenAgent = onOpenAgent,
                    onMore = { bounds ->
                        mainAnchor = bounds.translate(-origin.bounds.topLeft)
                        mainOpen = true
                    },
                )
                BoxWithConstraints(Modifier.weight(1f).fillMaxWidth()) {
                    if (shown.isEmpty()) {
                        SwitcherEmpty(filtering = filter.isNotEmpty(), privateMode = privateMode)
                    } else {
                        TabGrid(
                            tabs = shown,
                            labels = labels,
                            activeId = activeId,
                            previews = previews,
                            cells = if (maxWidth < WIDE_WIDTH_DP.dp) GridCells.Fixed(2) else GridCells.Adaptive(180.dp),
                            pageWidth = pageWidth,
                            bottom = bottom + 122.dp,
                            onSelect = onSelect,
                            onClose = onClose,
                            onLongPress = { tab, bounds ->
                                cardMenu = CardMenu(tab, bounds.translate(-origin.bounds.topLeft))
                                cardOpen = true
                            },
                        )
                    }
                }
            }
        }
        SwitcherFoot(
            privateMode = privateMode,
            bottom = bottom,
            onSearch = {
                searching = !searching
                if (!searching) query = ""
            },
            onNewTab = onNewTab,
            onDone = onDismiss,
            modifier = Modifier.align(Alignment.BottomCenter),
        )
        SwitcherPop(open = mainOpen, anchor = mainAnchor, onDismiss = { mainOpen = false }) {
            SwitcherPopItem(
                label = stringResource(if (privateMode) R.string.switcher_close_all_private else R.string.tabs_close_all),
                icon = "trash",
                enabled = tabs.isNotEmpty(),
                danger = tabs.isNotEmpty(),
                count = tabs.size.toString(),
                onClick = {
                    mainOpen = false
                    question = CloseAllQuestion(closeAllTitle, closeAllMessage)
                    asking = true
                },
            )
            if (closedTabs.isNotEmpty()) {
                SwitcherPopRule()
                SwitcherPopHeading(stringResource(R.string.tabs_reopen_closed))
                closedTabs.take(MOST_CLOSED_SHOWN).forEach { closed ->
                    SwitcherPopItem(
                        label = closed.title.ifEmpty { closed.address },
                        icon = "undo",
                        onClick = {
                            mainOpen = false
                            onReopen(closed.index)
                        },
                    )
                }
            }
        }
        cardMenu?.let { menu ->
            val first = tabs.firstOrNull()?.id
            SwitcherPop(open = cardOpen, anchor = menu.anchor, onDismiss = { cardOpen = false }) {
                if (first != null && first != menu.tab.id) {
                    SwitcherPopItem(
                        label = stringResource(R.string.tabs_move_to_start),
                        icon = "fill",
                        onClick = {
                            cardOpen = false
                            onMove(menu.tab.id, first)
                        },
                    )
                }
                SwitcherPopItem(
                    label = stringResource(R.string.common_close),
                    icon = "x",
                    onClick = {
                        cardOpen = false
                        onClose(menu.tab.id)
                    },
                )
            }
        }
        SwitcherConfirmSheet(
            open = asking,
            title = question.title,
            message = question.message,
            confirm = stringResource(R.string.tabs_close_all),
            cancel = stringResource(R.string.common_cancel),
            bottom = bottom,
            onConfirm = {
                asking = false
                onCloseAll()
            },
            onDismiss = { asking = false },
        )
    }
}

/** The cards (`.sw-grid`): two columns on a phone, 14 dp from the sides and 12 across, 14 between rows. */
@Composable
private fun TabGrid(
    tabs: List<MobileTab>,
    labels: Map<ULong, TabLabel>,
    activeId: ULong?,
    previews: Map<ULong, Bitmap>,
    cells: GridCells,
    pageWidth: Dp,
    bottom: Dp,
    onSelect: (ULong) -> Unit,
    onClose: (ULong) -> Unit,
    onLongPress: (MobileTab, Rect) -> Unit,
) {
    val state = rememberLazyGridState()
    // Opening the switcher shows the active card: when it is not in view, the grid starts there.
    LaunchedEffect(Unit) {
        val index = tabs.indexOfFirst { tab -> tab.id == activeId }
        if (index < 0) return@LaunchedEffect
        snapshotFlow { state.layoutInfo.visibleItemsInfo.isNotEmpty() }.first { ready -> ready }
        if (state.layoutInfo.visibleItemsInfo.none { item -> item.index == index }) state.scrollToItem(index)
    }
    LazyVerticalGrid(
        columns = cells,
        state = state,
        modifier = Modifier.fillMaxSize(),
        contentPadding = PaddingValues(start = 14.dp, end = 14.dp, top = 10.dp, bottom = bottom),
        horizontalArrangement = Arrangement.spacedBy(12.dp),
        verticalArrangement = Arrangement.spacedBy(14.dp),
    ) {
        // The key is a Long: a lazy item key must fit in a Bundle, and a ULong does not.
        items(items = tabs, key = { tab -> tab.id.toLong() }) { tab ->
            TabSwitcherCard(
                tab = tab,
                label = labels.getValue(tab.id),
                active = tab.id == activeId,
                preview = previews[tab.id],
                pageWidth = pageWidth,
                onSelect = { onSelect(tab.id) },
                onClose = { onClose(tab.id) },
                onLongPress = { bounds -> onLongPress(tab, bounds) },
                // The other cards glide into the place a closed one leaves (the design takes 0.34 s).
                modifier = Modifier.animateItem(
                    fadeInSpec = null,
                    placementSpec = tween(340, easing = SwitcherEase),
                    fadeOutSpec = null,
                ),
            )
        }
    }
}

/** What the grid says when it has no card (`.sw-empty`): no match for a search, no private tab, or no tab. */
@Composable
private fun SwitcherEmpty(filtering: Boolean, privateMode: Boolean) {
    Column(
        modifier = Modifier.fillMaxSize().padding(start = 40.dp, end = 40.dp, top = 74.dp),
        horizontalAlignment = Alignment.CenterHorizontally,
    ) {
        val title = switcherStyle(sid.ink, 17f, 700, line = 1.6f, align = TextAlign.Center)
        val message = switcherStyle(sid.muted, 14f, line = 1.6f, align = TextAlign.Center)
        when {
            filtering -> SwitcherText(stringResource(R.string.switcher_no_matches), title)
            privateMode -> {
                SidIcon("mask", size = 44.dp, tint = sid.accent)
                Spacer(Modifier.height(14.dp))
                SwitcherText(stringResource(R.string.tabs_empty_private_title), title)
                Spacer(Modifier.height(4.dp))
                SwitcherText(stringResource(R.string.tabs_empty_private_message), message)
            }
            else -> SwitcherText(stringResource(R.string.tabs_empty_regular), title)
        }
    }
}
