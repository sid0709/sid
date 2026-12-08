package org.sid.browser.ui

import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.animation.core.snap
import androidx.compose.animation.core.tween
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.res.pluralStringResource
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import org.sid.browser.R
import uniffi.sid_mobile.MobileTab
import uniffi.sid_mobile.displayHost

/** What a tab is called in lists: its title, else its host, else its address. */
@Composable
internal fun tabLabel(tab: MobileTab): String = when {
    tab.isStartPage -> stringResource(R.string.tabs_new_tab_title)
    tab.title.isNotEmpty() -> tab.title
    else -> displayHost(tab.address).ifEmpty { tab.address }
}

/**
 * The bar of a wide screen: the tabs of the set in front in a row, under it back, forward, the address ([address]),
 * the tab count and the menu, and the load line. It uses the phone's colours, icons and pill; the design has no
 * wide layout of its own.
 */
@Composable
internal fun WideBar(
    tabs: List<MobileTab>,
    activeId: ULong?,
    canGoBack: Boolean,
    canGoForward: Boolean,
    progress: Int?,
    onSelect: (ULong) -> Unit,
    onClose: (ULong) -> Unit,
    onNewTab: () -> Unit,
    onBack: () -> Unit,
    onForward: () -> Unit,
    onTabs: () -> Unit,
    onMenu: () -> Unit,
    address: @Composable () -> Unit,
) {
    Column(Modifier.fillMaxWidth().background(sid.chromeSolid)) {
        TabStrip(tabs, activeId, onSelect, onClose, onNewTab)
        Row(
            Modifier.fillMaxWidth().padding(horizontal = 8.dp, vertical = 4.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            ToolButton(stringResource(R.string.browser_back), !canGoBack, onBack, Modifier.width(52.dp)) { SidIcon("back") }
            ToolButton(stringResource(R.string.browser_forward), !canGoForward, onForward, Modifier.width(52.dp)) { SidIcon("fwd") }
            Box(Modifier.weight(1f).padding(horizontal = 4.dp)) { address() }
            TabCountButton(count = tabs.size, onClick = onTabs)
            ToolButton(stringResource(R.string.browser_menu), false, onMenu, Modifier.width(52.dp)) { SidIcon("dots") }
        }
        LoadingBar(progress)
        Box(Modifier.fillMaxWidth().height(1.dp).background(sid.line))
    }
}

/** The tabs of the set in front in a row above the page, for wide screens, and a button for one more. */
@Composable
internal fun TabStrip(
    tabs: List<MobileTab>,
    activeId: ULong?,
    onSelect: (ULong) -> Unit,
    onClose: (ULong) -> Unit,
    onNewTab: () -> Unit,
    modifier: Modifier = Modifier,
) {
    Row(modifier.fillMaxWidth().padding(top = 6.dp), verticalAlignment = Alignment.CenterVertically) {
        Row(
            Modifier.weight(1f).horizontalScroll(rememberScrollState()).padding(start = 8.dp),
            horizontalArrangement = Arrangement.spacedBy(4.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            for (tab in tabs) {
                val selected = tab.id == activeId
                val label = tabLabel(tab)
                val shape = RoundedCornerShape(12.dp)
                Row(
                    Modifier
                        .widthIn(min = 120.dp, max = 220.dp)
                        .height(36.dp)
                        .clip(shape)
                        .background(if (selected) sid.card else sid.pill)
                        .then(if (selected) Modifier.border(1.dp, sid.line, shape) else Modifier),
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    Row(
                        Modifier
                            .weight(1f)
                            .fillMaxHeight()
                            .chromeClickable(role = Role.Tab) { onSelect(tab.id) }
                            .padding(start = 10.dp),
                        horizontalArrangement = Arrangement.spacedBy(7.dp),
                        verticalAlignment = Alignment.CenterVertically,
                    ) {
                        SiteFav(
                            host = if (tab.isStartPage) "" else displayHost(tab.address),
                            label = label,
                            size = 18.dp,
                            radius = 6.dp,
                            fontSize = 10.sp,
                        )
                        ChromeText(
                            text = label,
                            size = 12.5f,
                            weight = 650,
                            line = 1.3f,
                            maxLines = 1,
                            overflow = TextOverflow.Ellipsis,
                        )
                    }
                    val closeLabel = stringResource(R.string.tabs_close_tab, label)
                    Box(
                        Modifier
                            .size(36.dp)
                            .clip(CircleShape)
                            .chromeClickable { onClose(tab.id) }
                            .semantics { contentDescription = closeLabel },
                        contentAlignment = Alignment.Center,
                    ) { SidIcon("x", size = 16.dp, tint = sid.muted) }
                }
            }
        }
        ToolButton(stringResource(R.string.common_new_tab), false, onNewTab, Modifier.width(52.dp)) { SidIcon("plus") }
    }
}

/** The tab switcher button of a wide screen: the tab count in a rounded square. */
@Composable
internal fun TabCountButton(count: Int, onClick: () -> Unit, modifier: Modifier = Modifier) {
    ToolButton(
        description = pluralStringResource(R.plurals.browser_tabs_button, count, count),
        dimmed = false,
        onClick = onClick,
        modifier = modifier.width(52.dp),
    ) { TabBox(count) }
}

/**
 * The line that shows how far a page has loaded (`.progress`): 3 dp of the brand colour with a rounded end. It fades
 * out when the load is over, and starts again from nothing on the next one.
 */
@Composable
internal fun ProgressLine(progress: Int?, modifier: Modifier = Modifier) {
    var shown by remember { mutableIntStateOf(0) }
    LaunchedEffect(progress) { if (progress != null) shown = progress }
    val fade by animateFloatAsState(if (progress != null) 1f else 0f, tween(250), label = "progressFade")
    val reach by animateFloatAsState(
        targetValue = shown.coerceIn(0, 100) / 100f,
        animationSpec = if (fade < 0.02f) snap() else tween(300, easing = ChromeEase),
        label = "progressReach",
    )
    if (fade > 0f) {
        Box(
            modifier
                .fillMaxWidth(reach)
                .height(3.dp)
                .graphicsLayer { alpha = fade }
                .background(sid.brand, RoundedCornerShape(topEnd = 3.dp, bottomEnd = 3.dp)),
        )
    }
}

/** The load line under the bar of a wide screen; it keeps its room while idle so the page does not jump. */
@Composable
internal fun LoadingBar(percent: Int?, modifier: Modifier = Modifier) {
    Box(modifier.fillMaxWidth().height(3.dp)) { ProgressLine(percent) }
}
