@file:OptIn(ExperimentalFoundationApi::class)

package org.sid.browser.ui

import androidx.compose.animation.AnimatedVisibility
import androidx.compose.animation.animateColorAsState
import androidx.compose.animation.core.Animatable
import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.animation.core.tween
import androidx.compose.animation.expandVertically
import androidx.compose.animation.shrinkVertically
import androidx.compose.animation.slideInVertically
import androidx.compose.animation.slideOutVertically
import androidx.compose.foundation.ExperimentalFoundationApi
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.combinedClickable
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.interaction.collectIsPressedAsState
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.res.pluralStringResource
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp
import org.sid.browser.R

/** One page the back button's long press can jump to: its name, its host, and how many steps back it is (negative). */
internal class HistoryStop(val title: String, val host: String, val offset: Int)

/**
 * A bar that slides away (up for the one on top, down for the one at the bottom) and back, on the chrome colour with
 * the hairline on the side of the page. [container] is that colour, and [line] draws the hairline: the address that is
 * being typed sits on the page's own ground, without one.
 */
@Composable
internal fun SlideBar(
    visible: Boolean,
    onTop: Boolean,
    container: Color = sid.chromeSolid,
    line: Boolean = true,
    content: @Composable () -> Unit,
) {
    val edge = if (onTop) Alignment.Top else Alignment.Bottom
    val away: (Int) -> Int = { full -> if (onTop) -full else full }
    val ground by animateColorAsState(container, tween(200), label = "barGround")
    AnimatedVisibility(
        visible = visible,
        enter = expandVertically(tween(340, easing = ChromeEase), expandFrom = edge) +
            slideInVertically(tween(340, easing = ChromeEase), initialOffsetY = away),
        exit = shrinkVertically(tween(340, easing = ChromeEase), shrinkTowards = edge) +
            slideOutVertically(tween(340, easing = ChromeEase), targetOffsetY = away),
    ) {
        Column(Modifier.fillMaxWidth().drawBehind { drawRect(ground) }) {
            if (line && !onTop) Box(Modifier.fillMaxWidth().height(1.dp).background(sid.line))
            content()
            if (line && onTop) Box(Modifier.fillMaxWidth().height(1.dp).background(sid.line))
        }
    }
}

/**
 * A button of the bars (`.tb`): a press shrinks it and lights a rounded patch behind the icon, a dimmed one is
 * unavailable but still answers, and a long press can open a menu.
 */
@Composable
internal fun ToolButton(
    description: String,
    dimmed: Boolean,
    onClick: () -> Unit,
    modifier: Modifier = Modifier,
    onLongClick: (() -> Unit)? = null,
    content: @Composable () -> Unit,
) {
    val source = remember { MutableInteractionSource() }
    val pressed by source.collectIsPressedAsState()
    val scale by animateFloatAsState(if (pressed) 0.93f else 1f, tween(140, easing = ChromeEase), label = "toolPress")
    val glow by animateFloatAsState(if (pressed) 1f else 0f, tween(150), label = "toolGlow")
    val fade by animateFloatAsState(if (dimmed) 0.32f else 1f, tween(200), label = "toolFade")
    Box(
        modifier
            .height(52.dp)
            .graphicsLayer {
                scaleX = scale
                scaleY = scale
                alpha = fade
            }
            .combinedClickable(
                interactionSource = source,
                indication = null,
                role = Role.Button,
                onLongClick = onLongClick,
                onClick = onClick,
            )
            .semantics { contentDescription = description },
        contentAlignment = Alignment.Center,
    ) {
        Box(
            Modifier
                .matchParentSize()
                .padding(horizontal = 8.dp, vertical = 5.dp)
                .graphicsLayer { alpha = glow }
                .background(sid.pill, RoundedCornerShape(14.dp)),
        )
        content()
    }
}

/** The tab count in a rounded square (`.tabbox`), which pops a little when the count changes. */
@Composable
internal fun TabBox(count: Int) {
    val pop = remember { Animatable(1f) }
    var first by remember { mutableStateOf(true) }
    LaunchedEffect(count) {
        if (first) {
            first = false
        } else {
            pop.animateTo(1.22f, tween(144, easing = ChromeSpring))
            pop.animateTo(1f, tween(216, easing = ChromeSpring))
        }
    }
    Box(
        Modifier
            .size(26.dp)
            .graphicsLayer {
                scaleX = pop.value
                scaleY = pop.value
            }
            .border(2.dp, sid.ink, RoundedCornerShape(8.dp)),
        contentAlignment = Alignment.Center,
    ) {
        ChromeText(
            text = if (count > 99) stringResource(R.string.browser_many_tabs) else count.toString(),
            size = 12f,
            weight = 750,
            line = 1f,
            maxLines = 1,
            tabular = true,
        )
    }
}

/**
 * Back, forward, new tab, tabs and menu. A long press on back lists the pages behind it, a long press on tabs
 * offers a new tab, a new private tab, closing this tab and bringing back a closed one.
 */
@Composable
internal fun PhoneToolbar(
    canGoBack: Boolean,
    canGoForward: Boolean,
    tabCount: Int,
    privateAvailable: Boolean,
    canReopen: () -> Boolean,
    history: () -> List<HistoryStop>,
    onBack: () -> Unit,
    onForward: () -> Unit,
    onNewTab: () -> Unit,
    onTabs: () -> Unit,
    onMenu: () -> Unit,
    onGoTo: (Int) -> Unit,
    onNoHistory: () -> Unit,
    onNewPrivateTab: () -> Unit,
    onCloseTab: () -> Unit,
    onReopenTab: () -> Unit,
) {
    var backMenu by remember { mutableStateOf(false) }
    var stops by remember { mutableStateOf(emptyList<HistoryStop>()) }
    var tabsMenu by remember { mutableStateOf(false) }
    var reopenable by remember { mutableStateOf(false) }
    Row(
        Modifier.fillMaxWidth().aboveSystemBar().padding(horizontal = 6.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Box(Modifier.weight(1f)) {
            ToolButton(
                description = stringResource(R.string.browser_back),
                dimmed = !canGoBack,
                onClick = onBack,
                modifier = Modifier.fillMaxWidth(),
                onLongClick = {
                    stops = history()
                    if (stops.isEmpty()) onNoHistory() else backMenu = true
                },
            ) { SidIcon("back") }
            BackHistoryMenu(expanded = backMenu, stops = stops, onDismiss = { backMenu = false }, onGoTo = onGoTo)
        }
        ToolButton(
            description = stringResource(R.string.browser_forward),
            dimmed = !canGoForward,
            onClick = onForward,
            modifier = Modifier.weight(1f),
        ) { SidIcon("fwd") }
        ToolButton(
            description = stringResource(R.string.common_new_tab),
            dimmed = false,
            onClick = onNewTab,
            modifier = Modifier.weight(1f),
        ) { SidIcon("plus") }
        Box(Modifier.weight(1f)) {
            ToolButton(
                description = pluralStringResource(R.plurals.browser_tabs_button, tabCount, tabCount),
                dimmed = false,
                onClick = onTabs,
                modifier = Modifier.fillMaxWidth(),
                onLongClick = {
                    reopenable = canReopen()
                    tabsMenu = true
                },
            ) { TabBox(tabCount) }
            TabsMenu(
                expanded = tabsMenu,
                privateAvailable = privateAvailable,
                reopenable = reopenable,
                onDismiss = { tabsMenu = false },
                onNewTab = onNewTab,
                onNewPrivateTab = onNewPrivateTab,
                onCloseTab = onCloseTab,
                onReopenTab = onReopenTab,
            )
        }
        ToolButton(
            description = stringResource(R.string.browser_menu),
            dimmed = false,
            onClick = onMenu,
            modifier = Modifier.weight(1f),
        ) { SidIcon("dots") }
    }
}
