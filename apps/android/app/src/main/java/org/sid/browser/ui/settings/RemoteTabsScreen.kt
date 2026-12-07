package org.sid.browser.ui.settings

import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.filled.ArrowBack
import androidx.compose.material.icons.filled.Refresh
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.ListItem
import androidx.compose.material3.ListItemDefaults
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Scaffold
import androidx.compose.material3.Text
import androidx.compose.material3.TopAppBar
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.produceState
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import org.sid.browser.BrowserStore
import org.sid.browser.R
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

/** "Tabs from your other devices". Only reachable when `syncEnabled()` is true. */
@OptIn(ExperimentalMaterial3Api::class)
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
    Scaffold(
        topBar = {
            TopAppBar(
                title = { Text(stringResource(R.string.sync_remote_tabs_title)) },
                navigationIcon = {
                    IconButton(onClick = onBack) {
                        Icon(
                            Icons.AutoMirrored.Filled.ArrowBack,
                            contentDescription = stringResource(R.string.common_back),
                        )
                    }
                },
                actions = {
                    IconButton(onClick = { reloads += 1 }) {
                        Icon(
                            Icons.Filled.Refresh,
                            contentDescription = stringResource(R.string.sync_refresh),
                        )
                    }
                },
            )
        },
    ) { padding ->
        Box(
            modifier = Modifier.fillMaxSize().padding(padding),
            contentAlignment = Alignment.TopCenter,
        ) {
            when (val state = loaded) {
                RemoteTabsState.Loading -> CenteredProgress()
                RemoteTabsState.SignedOut -> CenteredMessage(stringResource(R.string.sync_not_signed_in))
                is RemoteTabsState.Ready ->
                    if (state.rows.isEmpty()) {
                        CenteredMessage(stringResource(R.string.sync_no_tabs))
                    } else {
                        RemoteTabList(state.rows, onOpen)
                    }
            }
        }
    }
}

@Composable
private fun CenteredProgress() {
    Box(Modifier.fillMaxSize(), contentAlignment = Alignment.Center) {
        CircularProgressIndicator()
    }
}

@Composable
private fun CenteredMessage(text: String) {
    Box(Modifier.fillMaxSize().padding(24.dp), contentAlignment = Alignment.Center) {
        Text(
            text = text,
            style = MaterialTheme.typography.bodyLarge,
            textAlign = TextAlign.Center,
        )
    }
}

@OptIn(ExperimentalMaterial3Api::class)
@Composable
private fun RemoteTabList(rows: List<RemoteRow>, onOpen: (String) -> Unit) {
    val unknownDevice = stringResource(R.string.sync_device_unknown_name)
    LazyColumn(Modifier.widthIn(max = 720.dp).fillMaxWidth()) {
        items(rows, key = { it.key }) { row ->
            when (row) {
                is RemoteRow.Header -> Text(
                    text = row.name.ifEmpty { unknownDevice },
                    style = MaterialTheme.typography.titleSmall,
                    color = MaterialTheme.colorScheme.primary,
                    modifier = Modifier
                        .padding(start = 16.dp, end = 16.dp, top = 16.dp, bottom = 4.dp)
                        .semantics { heading() },
                )
                is RemoteRow.Page -> {
                    val tab = row.tab
                    ListItem(
                        headlineContent = {
                            Text(tab.title.ifEmpty { tab.address }, maxLines = 1, overflow = TextOverflow.Ellipsis)
                        },
                        supportingContent = {
                            Text(
                                displayHost(tab.address).ifEmpty { tab.address },
                                maxLines = 1,
                                overflow = TextOverflow.Ellipsis,
                            )
                        },
                        colors = ListItemDefaults.colors(containerColor = Color.Transparent),
                        modifier = Modifier.clickable(role = Role.Button) { onOpen(tab.address) },
                    )
                }
            }
        }
    }
}
