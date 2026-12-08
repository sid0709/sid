@file:OptIn(ExperimentalMaterial3Api::class)

package org.sid.browser.ui

import android.graphics.Bitmap
import androidx.activity.compose.BackHandler
import androidx.compose.foundation.background
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.displayCutoutPadding
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.systemBarsPadding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.lazy.grid.GridCells
import androidx.compose.foundation.lazy.grid.LazyVerticalGrid
import androidx.compose.foundation.lazy.grid.items
import androidx.compose.foundation.rememberScrollState
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.Add
import androidx.compose.material.icons.filled.Done
import androidx.compose.material.icons.filled.MoreVert
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.DropdownMenu
import androidx.compose.material3.DropdownMenuItem
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.FilledTonalButton
import androidx.compose.material3.FilterChip
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.material3.minimumInteractiveComponentSize
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.pluralStringResource
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import org.sid.browser.R
import uniffi.sid_mobile.MobileClosedTab
import uniffi.sid_mobile.MobileTab

/** Most recently closed tabs listed in the menu. */
private const val MOST_CLOSED_SHOWN = 8

/**
 * The tab switcher: the Regular/Private switch, a grid of tab cards with a preview of each page, and a bottom
 * bar with New tab, a menu (Close all, reopen a closed tab) and Done. It fills its parent, draws its own
 * background and keeps clear of the system bars.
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
    BackHandler(onBack = onDismiss)
    var confirmCloseAll by remember { mutableStateOf(false) }

    Column(
        modifier = modifier
            .fillMaxSize()
            .background(MaterialTheme.colorScheme.surface)
            .systemBarsPadding()
            .displayCutoutPadding(),
    ) {
        SwitcherHeader(
            privateMode = privateMode,
            normalCount = normalCount,
            privateCount = privateCount,
            privateAvailable = privateAvailable,
            onSetPrivate = onSetPrivate,
            onOpenAgent = onOpenAgent,
        )
        Box(modifier = Modifier.weight(1f).fillMaxWidth()) {
            if (tabs.isEmpty()) {
                EmptyTabs(privateMode = privateMode, onNewTab = onNewTab)
            } else {
                TabGrid(
                    tabs = tabs,
                    activeId = activeId,
                    previews = previews,
                    onSelect = onSelect,
                    onClose = onClose,
                    onMove = onMove,
                )
            }
        }
        HorizontalDivider()
        SwitcherBar(
            privateMode = privateMode,
            canCloseAll = tabs.isNotEmpty(),
            closedTabs = closedTabs,
            onNewTab = onNewTab,
            onAskCloseAll = { confirmCloseAll = true },
            onReopen = onReopen,
            onDismiss = onDismiss,
        )
    }

    if (confirmCloseAll) {
        AlertDialog(
            onDismissRequest = { confirmCloseAll = false },
            title = {
                Text(
                    stringResource(
                        if (privateMode) R.string.tabs_close_all_private_title else R.string.tabs_close_all_title,
                    ),
                )
            },
            text = {
                Text(
                    pluralStringResource(
                        if (privateMode) R.plurals.tabs_close_all_private_message else R.plurals.tabs_close_all_message,
                        tabs.size,
                        tabs.size,
                    ),
                )
            },
            confirmButton = {
                TextButton(
                    onClick = {
                        confirmCloseAll = false
                        onCloseAll()
                    },
                ) { Text(stringResource(R.string.tabs_close_all)) }
            },
            dismissButton = {
                TextButton(onClick = { confirmCloseAll = false }) { Text(stringResource(R.string.common_cancel)) }
            },
        )
    }
}

/** The Regular/Private switch, or a plain count when private tabs are not possible. */
@Composable
private fun SwitcherHeader(
    privateMode: Boolean,
    normalCount: Int,
    privateCount: Int,
    privateAvailable: Boolean,
    onSetPrivate: (Boolean) -> Unit,
    onOpenAgent: (() -> Unit)?,
) {
    Row(
        modifier = Modifier
            .fillMaxWidth()
            .horizontalScroll(rememberScrollState())
            .padding(horizontal = 16.dp, vertical = 8.dp),
        horizontalArrangement = Arrangement.spacedBy(8.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        if (privateAvailable) {
            ModeChip(
                chosen = !privateMode,
                label = stringResource(R.string.tabs_switch_regular, normalCount),
                onClick = { onSetPrivate(false) },
            )
            ModeChip(
                chosen = privateMode,
                label = stringResource(R.string.tabs_switch_private, privateCount),
                onClick = { onSetPrivate(true) },
            )
        } else {
            Text(
                text = pluralStringResource(R.plurals.tabs_count, normalCount, normalCount),
                style = MaterialTheme.typography.titleLarge,
                modifier = Modifier.semantics { heading() },
            )
        }
        // The third place of the design: the agent home. It opens a screen of its own rather than switching the grid.
        if (onOpenAgent != null) {
            ModeChip(chosen = false, label = stringResource(R.string.tabs_switch_agent), onClick = onOpenAgent)
        }
    }
}

/** One side of the switch. The chosen side also shows a check mark, so the choice is not told by colour alone. */
@Composable
private fun ModeChip(chosen: Boolean, label: String, onClick: () -> Unit) {
    FilterChip(
        selected = chosen,
        onClick = onClick,
        label = { Text(label) },
        modifier = Modifier.minimumInteractiveComponentSize(),
        leadingIcon = if (chosen) {
            { Icon(Icons.Filled.Done, contentDescription = null, modifier = Modifier.size(18.dp)) }
        } else {
            null
        },
    )
}

@Composable
private fun TabGrid(
    tabs: List<MobileTab>,
    activeId: ULong?,
    previews: Map<ULong, Bitmap>,
    onSelect: (ULong) -> Unit,
    onClose: (ULong) -> Unit,
    onMove: (ULong, ULong) -> Unit,
) {
    val firstId = tabs.first().id
    LazyVerticalGrid(
        columns = GridCells.Adaptive(minSize = 160.dp),
        modifier = Modifier.fillMaxSize(),
        contentPadding = PaddingValues(start = 12.dp, end = 12.dp, top = 4.dp, bottom = 12.dp),
        horizontalArrangement = Arrangement.spacedBy(12.dp),
        verticalArrangement = Arrangement.spacedBy(12.dp),
    ) {
        // The key is a Long: a lazy item key must fit in a Bundle, and a ULong does not.
        items(items = tabs, key = { tab -> tab.id.toLong() }) { tab ->
            TabSwitcherCard(
                tab = tab,
                active = tab.id == activeId,
                preview = previews[tab.id],
                canMoveToStart = tab.id != firstId,
                onSelect = { onSelect(tab.id) },
                onClose = { onClose(tab.id) },
                onMoveToStart = { onMove(tab.id, firstId) },
            )
        }
    }
}

@Composable
private fun EmptyTabs(privateMode: Boolean, onNewTab: () -> Unit) {
    Column(
        modifier = Modifier.fillMaxSize().padding(24.dp),
        horizontalAlignment = Alignment.CenterHorizontally,
        verticalArrangement = Arrangement.Center,
    ) {
        if (privateMode) {
            Text(
                text = stringResource(R.string.tabs_empty_private_title),
                style = MaterialTheme.typography.titleMedium,
                textAlign = TextAlign.Center,
            )
            Spacer(modifier = Modifier.height(8.dp))
            Text(
                text = stringResource(R.string.tabs_empty_private_message),
                style = MaterialTheme.typography.bodyMedium,
                color = MaterialTheme.colorScheme.onSurfaceVariant,
                textAlign = TextAlign.Center,
            )
        } else {
            Text(
                text = stringResource(R.string.tabs_empty_regular),
                style = MaterialTheme.typography.bodyLarge,
                textAlign = TextAlign.Center,
            )
        }
        Spacer(modifier = Modifier.height(16.dp))
        FilledTonalButton(onClick = onNewTab, modifier = Modifier.heightIn(min = 48.dp)) {
            Text(
                stringResource(if (privateMode) R.string.common_new_private_tab else R.string.common_new_tab),
            )
        }
    }
}

/** New tab, a menu with Close all and the recently closed tabs, and Done. At most 720 dp wide. */
@Composable
private fun SwitcherBar(
    privateMode: Boolean,
    canCloseAll: Boolean,
    closedTabs: List<MobileClosedTab>,
    onNewTab: () -> Unit,
    onAskCloseAll: () -> Unit,
    onReopen: (UInt) -> Unit,
    onDismiss: () -> Unit,
) {
    var menuOpen by remember { mutableStateOf(false) }
    Box(modifier = Modifier.fillMaxWidth(), contentAlignment = Alignment.Center) {
        Row(
            modifier = Modifier
                .widthIn(max = 720.dp)
                .fillMaxWidth()
                .padding(horizontal = 8.dp, vertical = 4.dp),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(8.dp),
        ) {
            Box {
                IconButton(onClick = { menuOpen = true }) {
                    Icon(
                        imageVector = Icons.Filled.MoreVert,
                        contentDescription = stringResource(R.string.common_more_options),
                    )
                }
                DropdownMenu(expanded = menuOpen, onDismissRequest = { menuOpen = false }) {
                    DropdownMenuItem(
                        text = { Text(stringResource(R.string.tabs_close_all)) },
                        enabled = canCloseAll,
                        onClick = {
                            menuOpen = false
                            onAskCloseAll()
                        },
                    )
                    if (closedTabs.isNotEmpty()) {
                        HorizontalDivider()
                        Text(
                            text = stringResource(R.string.tabs_reopen_closed),
                            style = MaterialTheme.typography.labelMedium,
                            color = MaterialTheme.colorScheme.onSurfaceVariant,
                            modifier = Modifier
                                .padding(horizontal = 12.dp, vertical = 8.dp)
                                .semantics { heading() },
                        )
                        closedTabs.take(MOST_CLOSED_SHOWN).forEach { closed ->
                            DropdownMenuItem(
                                text = {
                                    Text(
                                        text = closed.title.ifEmpty { closed.address },
                                        maxLines = 1,
                                        overflow = TextOverflow.Ellipsis,
                                    )
                                },
                                onClick = {
                                    menuOpen = false
                                    onReopen(closed.index)
                                },
                            )
                        }
                    }
                }
            }
            Spacer(modifier = Modifier.weight(1f))
            FilledTonalButton(onClick = onNewTab, modifier = Modifier.heightIn(min = 48.dp)) {
                Icon(imageVector = Icons.Filled.Add, contentDescription = null, modifier = Modifier.size(18.dp))
                Spacer(modifier = Modifier.width(8.dp))
                Text(
                    stringResource(if (privateMode) R.string.common_new_private_tab else R.string.common_new_tab),
                )
            }
            TextButton(onClick = onDismiss, modifier = Modifier.heightIn(min = 48.dp)) {
                Text(stringResource(R.string.common_done))
            }
        }
    }
}
