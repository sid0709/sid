@file:OptIn(ExperimentalFoundationApi::class)

package org.sid.browser.ui

import androidx.compose.animation.AnimatedVisibility
import androidx.compose.animation.core.Animatable
import androidx.compose.animation.core.Spring
import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.animation.core.spring
import androidx.compose.animation.core.tween
import androidx.compose.animation.expandVertically
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.animation.shrinkVertically
import androidx.compose.foundation.ExperimentalFoundationApi
import androidx.compose.foundation.LocalIndication
import androidx.compose.foundation.border
import androidx.compose.foundation.combinedClickable
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.interaction.collectIsPressedAsState
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxScope
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.filled.ArrowBack
import androidx.compose.material.icons.automirrored.filled.ArrowForward
import androidx.compose.material.icons.filled.Add
import androidx.compose.material.icons.filled.MoreVert
import androidx.compose.material3.DropdownMenu
import androidx.compose.material3.DropdownMenuItem
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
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
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import kotlinx.coroutines.delay
import org.sid.browser.R
import uniffi.sid_mobile.MobileSecurity

/** One page the back button's long press can jump to: its name, its host, and how many steps back it is (negative). */
internal class HistoryStop(val title: String, val host: String, val offset: Int)

/** A bar that slides away (up for the one on top, down for the one at the bottom) and back. */
@Composable
internal fun SlideBar(visible: Boolean, onTop: Boolean, content: @Composable () -> Unit) {
    val edge = if (onTop) Alignment.Top else Alignment.Bottom
    AnimatedVisibility(
        visible = visible,
        enter = expandVertically(tween(300), expandFrom = edge) + fadeIn(tween(200)),
        exit = shrinkVertically(tween(300), shrinkTowards = edge) + fadeOut(tween(200)),
    ) {
        Surface(color = MaterialTheme.colorScheme.surfaceContainer, modifier = Modifier.fillMaxWidth()) {
            Column {
                if (!onTop) HorizontalDivider(color = MaterialTheme.colorScheme.outlineVariant)
                content()
                if (onTop) HorizontalDivider(color = MaterialTheme.colorScheme.outlineVariant)
            }
        }
    }
}

/** A toolbar button: a press shrinks it a little, a long press can open a menu. */
@Composable
private fun ToolButton(
    description: String,
    dimmed: Boolean,
    onClick: () -> Unit,
    modifier: Modifier = Modifier,
    onLongClick: (() -> Unit)? = null,
    content: @Composable () -> Unit,
) {
    val source = remember { MutableInteractionSource() }
    val pressed by source.collectIsPressedAsState()
    val scale by animateFloatAsState(if (pressed) 0.93f else 1f, label = "toolPress")
    Box(
        modifier
            .height(52.dp)
            .graphicsLayer {
                scaleX = scale
                scaleY = scale
                alpha = if (dimmed) 0.32f else 1f
            }
            .clip(RoundedCornerShape(14.dp))
            .combinedClickable(
                interactionSource = source,
                indication = LocalIndication.current,
                role = Role.Button,
                onLongClick = onLongClick,
                onClick = onClick,
            )
            .semantics { contentDescription = description },
        contentAlignment = Alignment.Center,
    ) { content() }
}

/** The tab count in a rounded square, which pops a little when the count changes. */
@Composable
private fun TabBox(count: Int) {
    val scale = remember { Animatable(1f) }
    var first by remember { mutableStateOf(true) }
    LaunchedEffect(count) {
        if (first) {
            first = false
        } else {
            scale.animateTo(1.22f, tween(110))
            scale.animateTo(1f, spring(dampingRatio = Spring.DampingRatioMediumBouncy))
        }
    }
    Box(
        Modifier
            .size(26.dp)
            .graphicsLayer {
                scaleX = scale.value
                scaleY = scale.value
            }
            .border(2.dp, MaterialTheme.colorScheme.onSurface, RoundedCornerShape(8.dp)),
        contentAlignment = Alignment.Center,
    ) {
        Text(
            text = if (count > 99) stringResource(R.string.browser_many_tabs) else count.toString(),
            fontSize = 12.sp,
            fontWeight = FontWeight.Bold,
            maxLines = 1,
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
        Modifier.fillMaxWidth().padding(horizontal = 6.dp),
        horizontalArrangement = Arrangement.SpaceEvenly,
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
            ) { Icon(Icons.AutoMirrored.Filled.ArrowBack, contentDescription = null) }
            DropdownMenu(expanded = backMenu, onDismissRequest = { backMenu = false }) {
                stops.forEach { stop ->
                    DropdownMenuItem(
                        text = {
                            Column {
                                Text(stop.title, maxLines = 1, overflow = TextOverflow.Ellipsis)
                                Text(
                                    stop.host,
                                    style = MaterialTheme.typography.labelSmall,
                                    color = MaterialTheme.colorScheme.onSurfaceVariant,
                                    maxLines = 1,
                                )
                            }
                        },
                        onClick = {
                            backMenu = false
                            onGoTo(stop.offset)
                        },
                    )
                }
            }
        }
        ToolButton(
            description = stringResource(R.string.browser_forward),
            dimmed = !canGoForward,
            onClick = onForward,
            modifier = Modifier.weight(1f),
        ) { Icon(Icons.AutoMirrored.Filled.ArrowForward, contentDescription = null) }
        ToolButton(
            description = stringResource(R.string.common_new_tab),
            dimmed = false,
            onClick = onNewTab,
            modifier = Modifier.weight(1f),
        ) { Icon(Icons.Filled.Add, contentDescription = null) }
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
            DropdownMenu(expanded = tabsMenu, onDismissRequest = { tabsMenu = false }) {
                DropdownMenuItem(
                    text = { Text(stringResource(R.string.common_new_tab)) },
                    onClick = {
                        tabsMenu = false
                        onNewTab()
                    },
                )
                if (privateAvailable) {
                    DropdownMenuItem(
                        text = { Text(stringResource(R.string.chrome_new_private_tab)) },
                        onClick = {
                            tabsMenu = false
                            onNewPrivateTab()
                        },
                    )
                }
                HorizontalDivider()
                DropdownMenuItem(
                    text = { Text(stringResource(R.string.chrome_close_tab)) },
                    onClick = {
                        tabsMenu = false
                        onCloseTab()
                    },
                )
                DropdownMenuItem(
                    text = { Text(stringResource(R.string.chrome_reopen_tab)) },
                    enabled = reopenable,
                    onClick = {
                        tabsMenu = false
                        onReopenTab()
                    },
                )
            }
        }
        ToolButton(
            description = stringResource(R.string.browser_menu),
            dimmed = false,
            onClick = onMenu,
            modifier = Modifier.weight(1f),
        ) { Icon(Icons.Filled.MoreVert, contentDescription = null) }
    }
}

/** The address menu of a long press on the pill. */
@Composable
internal fun PillMenu(
    expanded: Boolean,
    hasPage: Boolean,
    onDismiss: () -> Unit,
    onCopy: () -> Unit,
    onShare: () -> Unit,
    onPaste: () -> Unit,
) {
    DropdownMenu(expanded = expanded, onDismissRequest = onDismiss) {
        if (hasPage) {
            DropdownMenuItem(text = { Text(stringResource(R.string.chrome_copy_address)) }, onClick = { onDismiss(); onCopy() })
            DropdownMenuItem(text = { Text(stringResource(R.string.chrome_share)) }, onClick = { onDismiss(); onShare() })
        }
        DropdownMenuItem(text = { Text(stringResource(R.string.chrome_paste_go)) }, onClick = { onDismiss(); onPaste() })
    }
}

/** What stays of the bars while they are away: a small pill with the site that brings them back. */
@Composable
internal fun BoxScope.MiniPill(label: String, security: MobileSecurity, onTop: Boolean, onClick: () -> Unit) {
    Surface(
        onClick = onClick,
        modifier = Modifier
            .align(if (onTop) Alignment.TopCenter else Alignment.BottomCenter)
            .padding(8.dp)
            .heightIn(min = 34.dp),
        shape = RoundedCornerShape(17.dp),
        color = MaterialTheme.colorScheme.surfaceContainerHigh,
        shadowElevation = 6.dp,
    ) {
        Row(Modifier.padding(start = 11.dp, end = 14.dp), verticalAlignment = Alignment.CenterVertically) {
            SecurityMark(security, Modifier.size(15.dp))
            Spacer(Modifier.width(7.dp))
            Text(
                text = label,
                fontSize = 13.5.sp,
                fontWeight = FontWeight.SemiBold,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis,
                modifier = Modifier.widthIn(max = 240.dp),
            )
        }
    }
}

/** The message over the page: it goes by itself after a few seconds, or when its action was taken. */
@Composable
internal fun BoxScope.ChromeToastHost(chrome: ChromeState) {
    val toast = chrome.toast ?: return
    LaunchedEffect(toast) {
        delay(TOAST_MS)
        chrome.dismissToast(toast)
    }
    Surface(
        modifier = Modifier.align(Alignment.BottomCenter).padding(horizontal = 14.dp, vertical = 12.dp),
        shape = RoundedCornerShape(16.dp),
        color = MaterialTheme.colorScheme.inverseSurface,
        contentColor = MaterialTheme.colorScheme.inverseOnSurface,
        shadowElevation = 8.dp,
    ) {
        Row(Modifier.padding(start = 16.dp, end = 6.dp), verticalAlignment = Alignment.CenterVertically) {
            Text(toast.text, style = MaterialTheme.typography.bodyMedium, modifier = Modifier.padding(vertical = 12.dp))
            val label = toast.actionLabel
            val action = toast.action
            if (label != null && action != null) {
                TextButton(onClick = {
                    chrome.dismissToast(toast)
                    action()
                }) { Text(label, color = MaterialTheme.colorScheme.inversePrimary, fontWeight = FontWeight.Bold) }
            } else {
                Spacer(Modifier.width(10.dp))
            }
        }
    }
}

private const val TOAST_MS = 4000L
