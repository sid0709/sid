package org.sid.browser.ui.library

import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.unit.dp
import org.sid.browser.BrowserStore
import org.sid.browser.R
import org.sid.browser.ui.Overlay
import org.sid.browser.ui.SiteFav
import uniffi.sid_mobile.MobileSite
import uniffi.sid_mobile.displayHost

/** Pages saved to read later, newest first. A page is taken off the list by pulling its row to the left, as in the design. */
@Composable
internal fun ReadingListScreen(
    store: BrowserStore,
    onBack: () -> Unit,
    onOpen: (String) -> Unit,
    onOpenInNewTab: (String, Boolean) -> Unit,
    onSwitch: (Overlay) -> Unit,
) {
    val library = store.library
    val version = store.libraryVersion
    val overlays = rememberLibraryOverlays()
    val showMessage: (String) -> Unit = { text -> overlays.showToast(text) }
    val sites = remember(version) { library.readingList() }
    val removedMessage = stringResource(R.string.library_reading_removed)
    val clearLabel = stringResource(R.string.library_reading_clear)
    val clearTitle = stringResource(R.string.library_reading_clear_title)
    val clearMessage = stringResource(R.string.library_reading_clear_message)

    LibraryPage(
        section = Overlay.ReadingList,
        title = stringResource(R.string.library_reading_title),
        onSwitch = onSwitch,
        onClose = onBack,
        overlays = overlays,
        actions = {
            HeaderButton("trash", clearLabel, enabled = sites.isNotEmpty()) {
                overlays.confirm(clearTitle, clearMessage, clearLabel) {
                    library.clearReadingList()
                    store.libraryChanged()
                }
            }
        },
    ) {
        if (sites.isEmpty()) {
            LibraryEmpty(
                "book",
                stringResource(R.string.library_reading_empty_title),
                stringResource(R.string.library_reading_empty_message),
            )
        } else {
            LazyColumn(Modifier.weight(1f).fillMaxWidth(), contentPadding = listPadding()) {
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
    val host = displayHost(site.address).ifEmpty { site.address }
    SwipeRow(identity = site, onThrown = onRemove) {
        LibraryRow(
            onClick = onOpen,
            lead = { SiteFav(host) },
            endPadding = 6.dp,
            trailing = {
                RowMenu(stringResource(R.string.library_options_for, title)) { close ->
                    PageMenuItems(store, title, site.address, close, onOpenInNewTab, onMessage)
                    PopDivider()
                    PopItem("trash", stringResource(R.string.common_remove), danger = true, onClick = {
                        close()
                        onRemove()
                    })
                }
            },
        ) {
            RowTitle(title, lines = 2)
            RowSub(host)
        }
    }
}
