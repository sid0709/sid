package org.sid.browser.ui

import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.filled.ArrowBack
import androidx.compose.material.icons.automirrored.filled.ArrowForward
import androidx.compose.material.icons.filled.Add
import androidx.compose.material.icons.filled.Close
import androidx.compose.material.icons.filled.MoreVert
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.LinearProgressIndicator
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.material3.minimumInteractiveComponentSize
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.pluralStringResource
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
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

/** The tabs of the set in front in a row above the page, for wide screens. */
@Composable
internal fun TabStrip(
    tabs: List<MobileTab>,
    activeId: ULong?,
    onSelect: (ULong) -> Unit,
    onClose: (ULong) -> Unit,
    onNewTab: () -> Unit,
    modifier: Modifier = Modifier,
) {
    Row(modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically) {
        Row(
            Modifier.weight(1f).horizontalScroll(rememberScrollState()).padding(start = 8.dp),
            horizontalArrangement = Arrangement.spacedBy(4.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            for (tab in tabs) {
                val selected = tab.id == activeId
                val label = tabLabel(tab)
                Surface(
                    shape = RoundedCornerShape(12.dp),
                    color = if (selected) MaterialTheme.colorScheme.secondaryContainer else MaterialTheme.colorScheme.surfaceVariant,
                    modifier = Modifier.widthIn(min = 120.dp, max = 220.dp),
                ) {
                    Row(verticalAlignment = Alignment.CenterVertically) {
                        Text(
                            label,
                            style = MaterialTheme.typography.labelLarge,
                            maxLines = 1,
                            overflow = TextOverflow.Ellipsis,
                            modifier = Modifier
                                .weight(1f)
                                .clickable(role = Role.Tab) { onSelect(tab.id) }
                                .minimumInteractiveComponentSize()
                                .padding(start = 12.dp),
                        )
                        IconButton(onClick = { onClose(tab.id) }) {
                            Icon(Icons.Filled.Close, contentDescription = stringResource(R.string.tabs_close_tab, label))
                        }
                    }
                }
            }
        }
        IconButton(onClick = onNewTab) {
            Icon(Icons.Filled.Add, contentDescription = stringResource(R.string.common_new_tab))
        }
    }
}

/** The tab switcher button: a rounded square with the number of tabs in it. */
@Composable
internal fun TabCountButton(count: Int, onClick: () -> Unit, modifier: Modifier = Modifier) {
    val description = pluralStringResource(R.plurals.browser_tabs_button, count, count)
    IconButton(onClick = onClick, modifier = modifier) {
        Box(
            Modifier
                .size(24.dp)
                .border(BorderStroke(2.dp, MaterialTheme.colorScheme.onSurface), RoundedCornerShape(6.dp))
                .semantics { contentDescription = description },
            contentAlignment = Alignment.Center,
        ) {
            Text(
                text = if (count > 99) stringResource(R.string.browser_many_tabs) else count.toString(),
                style = MaterialTheme.typography.labelSmall,
                maxLines = 1,
            )
        }
    }
}

/** Back, forward, new tab, tabs and menu along the bottom edge of a phone. */
@Composable
internal fun BottomBar(
    canGoBack: Boolean,
    canGoForward: Boolean,
    tabCount: Int,
    onBack: () -> Unit,
    onForward: () -> Unit,
    onNewTab: () -> Unit,
    onTabs: () -> Unit,
    onMenu: () -> Unit,
    modifier: Modifier = Modifier,
) {
    Surface(tonalElevation = 3.dp, modifier = modifier.fillMaxWidth()) {
        Row(
            Modifier.fillMaxWidth().height(56.dp),
            horizontalArrangement = Arrangement.SpaceEvenly,
            verticalAlignment = Alignment.CenterVertically,
        ) {
            IconButton(onClick = onBack, enabled = canGoBack) {
                Icon(Icons.AutoMirrored.Filled.ArrowBack, contentDescription = stringResource(R.string.browser_back))
            }
            IconButton(onClick = onForward, enabled = canGoForward) {
                Icon(Icons.AutoMirrored.Filled.ArrowForward, contentDescription = stringResource(R.string.browser_forward))
            }
            IconButton(onClick = onNewTab) {
                Icon(Icons.Filled.Add, contentDescription = stringResource(R.string.common_new_tab))
            }
            TabCountButton(count = tabCount, onClick = onTabs)
            IconButton(onClick = onMenu) {
                Icon(Icons.Filled.MoreVert, contentDescription = stringResource(R.string.browser_menu))
            }
        }
    }
}

/** A thin bar under the address bar while a page loads. */
@Composable
internal fun LoadingBar(percent: Int?, modifier: Modifier = Modifier) {
    if (percent == null) {
        Box(modifier.fillMaxWidth().height(2.dp))
    } else {
        LinearProgressIndicator(
            progress = { percent.coerceIn(0, 100) / 100f },
            modifier = modifier.fillMaxWidth().height(2.dp),
        )
    }
}
