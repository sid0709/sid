package org.sid.browser.ui.library

import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.DeleteSweep
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.DropdownMenuItem
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.ListItem
import androidx.compose.material3.SnackbarHostState
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.style.TextOverflow
import kotlinx.coroutines.launch
import org.sid.browser.BrowserStore
import org.sid.browser.R
import uniffi.sid_mobile.MobileSite
import uniffi.sid_mobile.displayHost

/** Pages saved to read later, newest first. */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
internal fun ReadingListScreen(
    store: BrowserStore,
    onBack: () -> Unit,
    onOpen: (String) -> Unit,
    onOpenInNewTab: (String, Boolean) -> Unit,
) {
    val library = store.library
    val version = store.libraryVersion
    val scope = rememberCoroutineScope()
    val snackbar = remember { SnackbarHostState() }
    val showMessage: (String) -> Unit = { text -> scope.launch { snackbar.showSnackbar(text) } }
    val sites = remember(version) { library.readingList() }
    var confirmClear by remember { mutableStateOf(false) }
    val removedMessage = stringResource(R.string.library_reading_removed)

    LibraryScaffold(
        title = { Text(stringResource(R.string.library_reading_title), maxLines = 1, overflow = TextOverflow.Ellipsis) },
        onBack = onBack,
        snackbar = snackbar,
        actions = {
            IconButton(onClick = { confirmClear = true }, enabled = sites.isNotEmpty()) {
                Icon(Icons.Filled.DeleteSweep, contentDescription = stringResource(R.string.library_reading_clear))
            }
        },
    ) { padding ->
        LibraryBody(padding) {
            if (sites.isEmpty()) {
                LibraryEmpty(
                    stringResource(R.string.library_reading_empty_title),
                    stringResource(R.string.library_reading_empty_message),
                )
            } else {
                LazyColumn(Modifier.weight(1f).fillMaxWidth()) {
                    items(sites, key = { it.address }) { site ->
                        ReadingRow(
                            store = store,
                            site = site,
                            onOpen = { onOpen(site.address) },
                            onOpenInNewTab = onOpenInNewTab,
                            onRemove = {
                                if (library.removeFromReadingList(site.address)) {
                                    store.libraryChanged()
                                    showMessage(removedMessage)
                                }
                            },
                            onMessage = showMessage,
                        )
                    }
                }
            }
        }
    }

    if (confirmClear) {
        AlertDialog(
            onDismissRequest = { confirmClear = false },
            title = { Text(stringResource(R.string.library_reading_clear_title)) },
            text = { Text(stringResource(R.string.library_reading_clear_message)) },
            confirmButton = {
                TextButton(
                    onClick = {
                        confirmClear = false
                        library.clearReadingList()
                        store.libraryChanged()
                    },
                ) {
                    Text(stringResource(R.string.library_reading_clear))
                }
            },
            dismissButton = {
                TextButton(onClick = { confirmClear = false }) { Text(stringResource(R.string.common_cancel)) }
            },
        )
    }
}

@Composable
private fun ReadingRow(
    store: BrowserStore,
    site: MobileSite,
    onOpen: () -> Unit,
    onOpenInNewTab: (String, Boolean) -> Unit,
    onRemove: () -> Unit,
    onMessage: (String) -> Unit,
) {
    val title = site.title.ifEmpty { site.address }
    ListItem(
        headlineContent = { Text(title, maxLines = 2, overflow = TextOverflow.Ellipsis) },
        supportingContent = {
            Text(displayHost(site.address).ifEmpty { site.address }, maxLines = 1, overflow = TextOverflow.Ellipsis)
        },
        trailingContent = {
            RowMenu(stringResource(R.string.library_options_for, title)) { close ->
                PageMenuItems(store, title, site.address, close, onOpenInNewTab, onMessage)
                DropdownMenuItem(
                    text = { Text(stringResource(R.string.common_remove)) },
                    onClick = {
                        close()
                        onRemove()
                    },
                )
            }
        },
        modifier = Modifier.clickable(onClick = onOpen),
    )
}
