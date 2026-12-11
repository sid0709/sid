package org.sid.browser.ui.settings

import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.interaction.collectIsPressedAsState
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.asPaddingValues
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.navigationBars
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.produceState
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.shadow
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.max
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import org.sid.browser.BrowserStore
import org.sid.browser.R
import org.sid.browser.ui.SiteFav
import org.sid.browser.ui.sid
import uniffi.sid_mobile.MobileRemoteTab
import uniffi.sid_mobile.SyncException
import uniffi.sid_mobile.displayHost
import uniffi.sid_mobile.isWebPage

/** What the screen shows: the answer is read off the main thread, as a real sync client may be slow. */
private sealed interface RemoteTabsState {
    data object Loading : RemoteTabsState
    data object SignedOut : RemoteTabsState
    data class Ready(val rows: List<RemoteRow>) : RemoteTabsState
}

/** A device's name, or one of its tabs. */
private sealed interface RemoteRow {
    val key: String

    data class Header(val deviceId: String, val name: String) : RemoteRow {
        override val key: String get() = "device:$deviceId"
    }

    data class Page(val index: Int, val tab: MobileRemoteTab) : RemoteRow {
        override val key: String get() = "tab:${tab.deviceId}:$index"
    }
}

/** The rows for a list of tabs: one header per device (in the order devices first appear), then its tabs. */
private fun groupByDevice(tabs: List<MobileRemoteTab>): List<RemoteRow> {
    val groups = LinkedHashMap<String, MutableList<MobileRemoteTab>>()
    for (tab in tabs) {
        groups.getOrPut(tab.deviceId) { ArrayList() }.add(tab)
    }
    val rows = ArrayList<RemoteRow>()
    var index = 0
    for ((deviceId, group) in groups) {
        rows.add(RemoteRow.Header(deviceId, group.first().deviceName))
        for (tab in group) {
            rows.add(RemoteRow.Page(index, tab))
            index += 1
        }
    }
    return rows
}

/** Reads the tabs of the other devices. A sync client that fails is shown as having nothing to show. */
private fun readRemoteTabs(store: BrowserStore): RemoteTabsState =
    try {
        if (store.account?.privateMode == false && store.sync.signedIn()) {
            RemoteTabsState.Ready(groupByDevice(store.sync.remoteTabs().filter { isWebPage(it.address) }))
        } else {
            RemoteTabsState.SignedOut
        }
    } catch (error: Exception) {
        RemoteTabsState.Ready(emptyList())
    }

/**
 * "Tabs from your other devices", drawn like the design's library pages: the title with a refresh and a close button,
 * then the devices as small headings over their tabs. Only reachable when `syncEnabled()` is true.
 */
@Composable
internal fun RemoteTabsScreen(store: BrowserStore, onBack: () -> Unit, onOpen: (String) -> Unit) {
    var reloads by remember { mutableIntStateOf(0) }
    val loaded by produceState<RemoteTabsState>(RemoteTabsState.Loading, store, reloads) {
        try {
            store.syncAccountNow()
        } catch (_: SyncException) {
            // An unavailable service can still leave a list from the previous sync.
        }
        value = withContext(Dispatchers.IO) { readRemoteTabs(store) }
    }
    Column(Modifier.fillMaxSize().background(sid.bg)) {
        SettingsHeader(
            title = stringResource(R.string.sync_remote_tabs_title),
            actions = {
                SettingsRoundButton("reload", stringResource(R.string.sync_refresh), onClick = { reloads += 1 })
                SettingsRoundButton("x", stringResource(R.string.common_close), onClick = onBack)
            },
        )
        Box(Modifier.weight(1f).fillMaxWidth(), contentAlignment = Alignment.TopCenter) {
            when (val state = loaded) {
                RemoteTabsState.Loading -> Spinner()
                RemoteTabsState.SignedOut -> SettingsEmpty("lock", stringResource(R.string.sync_not_signed_in))
                is RemoteTabsState.Ready ->
                    if (state.rows.isEmpty()) {
                        SettingsEmpty("desktop", stringResource(R.string.sync_no_tabs))
                    } else {
                        RemoteTabList(state.rows, onOpen)
                    }
            }
        }
    }
}

/** `.ptr`: the design's round indicator with its arrow turning, in the middle of the page while the list is read. */
@Composable
private fun Spinner() {
    Box(Modifier.fillMaxSize(), contentAlignment = Alignment.Center) {
        Box(
            Modifier.size(42.dp).shadow(8.dp, CircleShape).background(sid.card, CircleShape),
            contentAlignment = Alignment.Center,
        ) {
            SettingsSpinner()
        }
    }
}

@Composable
private fun RemoteTabList(rows: List<RemoteRow>, onOpen: (String) -> Unit) {
    val unknownDevice = stringResource(R.string.sync_device_unknown_name)
    val bottom = max(WindowInsets.navigationBars.asPaddingValues().calculateBottomPadding(), 8.dp) + 28.dp
    LazyColumn(Modifier.widthIn(max = 720.dp).fillMaxWidth(), contentPadding = PaddingValues(bottom = bottom)) {
        items(rows, key = { it.key }) { row ->
            when (row) {
                is RemoteRow.Header -> SettingsText(
                    text = row.name.ifEmpty { unknownDevice },
                    modifier = Modifier
                        .fillMaxWidth()
                        .padding(start = 20.dp, top = 16.dp, end = 20.dp, bottom = 6.dp)
                        .semantics { heading() },
                    size = 13f,
                    weight = 700,
                    color = sid.muted,
                )
                is RemoteRow.Page -> RemoteTabRow(row.tab, onOpen)
            }
        }
    }
}

/** `.li`: the site's tile, its title over its host, on the page colour; pressed it takes the wash colour. */
@Composable
private fun RemoteTabRow(tab: MobileRemoteTab, onOpen: (String) -> Unit) {
    val source = remember { MutableInteractionSource() }
    val pressed by source.collectIsPressedAsState()
    val host = displayHost(tab.address).ifEmpty { tab.address }
    Row(
        Modifier
            .fillMaxWidth()
            .background(if (pressed) sid.wash else sid.bg)
            .clickable(interactionSource = source, indication = null, role = Role.Button) { onOpen(tab.address) }
            .heightIn(min = 62.dp)
            .padding(horizontal = 18.dp, vertical = 8.dp),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(13.dp),
    ) {
        SiteFav(host = host)
        Column(Modifier.weight(1f)) {
            SettingsText(tab.title.ifEmpty { tab.address }, size = 15.5f, weight = 600, maxLines = 1)
            SettingsText(host, size = 12.5f, color = sid.muted, maxLines = 1)
        }
    }
}
