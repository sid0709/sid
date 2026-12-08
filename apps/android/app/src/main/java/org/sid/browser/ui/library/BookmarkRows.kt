package org.sid.browser.ui.library

import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.pluralStringResource
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.unit.dp
import org.sid.browser.BrowserStore
import org.sid.browser.R
import org.sid.browser.ui.SidIcon
import org.sid.browser.ui.SiteFav
import org.sid.browser.ui.sid
import uniffi.sid_mobile.MobileBookmark
import uniffi.sid_mobile.MobileBookmarkEntry
import uniffi.sid_mobile.MobileLibrary
import uniffi.sid_mobile.displayHost

/** A key for a list row that stays the same while the row stays where it is. */
internal fun entryKey(entry: MobileBookmarkEntry): String {
    val location = entry.path.joinToString("/")
    return if (entry.isFolder) "f$location" else "p$location:${entry.index}"
}

/** "Bookmarks > Work > Notes" as chips: each one above the last jumps up to that folder. */
@Composable
internal fun Breadcrumb(library: MobileLibrary, version: Int, path: List<UInt>, onNavigate: (List<UInt>) -> Unit) {
    val names = remember(version, path) {
        path.indices.map { library.bookmarkFolderName(path.take(it + 1)).orEmpty() }
    }
    Row(
        Modifier.fillMaxWidth().horizontalScroll(rememberScrollState()).padding(horizontal = 14.dp, vertical = 6.dp),
        horizontalArrangement = Arrangement.spacedBy(8.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Crumb(stringResource(R.string.library_bookmarks_title), last = false) { onNavigate(emptyList()) }
        names.forEachIndexed { index, name ->
            Crumb(name, last = index == names.lastIndex) { onNavigate(path.take(index + 1)) }
        }
    }
}

/** One chip of the breadcrumb (the design's `.chip`); the last one is where the list is and does nothing. */
@Composable
private fun Crumb(label: String, last: Boolean, onClick: () -> Unit) {
    Row(
        Modifier
            .height(38.dp)
            .tappable(sid.wash, sid.pill, RoundedCornerShape(19.dp), onClick = if (last) null else onClick)
            .padding(horizontal = 14.dp),
        horizontalArrangement = Arrangement.spacedBy(7.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        LibText(label, 13.5f, color = if (last) sid.accent else sid.ink, weight = 620)
        if (!last) SidIcon("chev", size = 17.dp, tint = sid.muted)
    }
}

/** The row at the top of a folder that goes up to the folder around it: [label] is that folder's name. */
@Composable
internal fun BackRow(label: String, onClick: () -> Unit) {
    LibraryRow(onClick, lead = { RowTile("back") }) { RowTitle(label) }
}

@Composable
internal fun FolderRow(entry: MobileBookmarkEntry, onOpen: () -> Unit, onRename: () -> Unit, onDelete: () -> Unit) {
    val count = entry.pageCount.toInt()
    LibraryRow(
        onClick = onOpen,
        lead = { RowTile("folder") },
        trailing = {
            RowMenu(stringResource(R.string.library_options_for, entry.title)) { close ->
                PopItem("text", stringResource(R.string.common_rename), onClick = {
                    close()
                    onRename()
                })
                PopItem("trash", stringResource(R.string.common_delete), danger = true, onClick = {
                    close()
                    onDelete()
                })
            }
            SidIcon("chev", tint = sid.ink)
        },
    ) {
        RowTitle(entry.title)
        RowSub(pluralStringResource(R.plurals.library_folder_pages, count, count))
    }
}

@Composable
internal fun PageRow(
    store: BrowserStore,
    entry: MobileBookmarkEntry,
    onOpen: () -> Unit,
    onOpenInNewTab: (String, Boolean) -> Unit,
    onEdit: () -> Unit,
    onDelete: () -> Unit,
    onMessage: (String) -> Unit,
) {
    val title = entry.title.ifEmpty { entry.address }
    val host = displayHost(entry.address).ifEmpty { entry.address }
    SwipeRow(identity = entry, onThrown = onDelete) {
        LibraryRow(
            onClick = onOpen,
            lead = { SiteFav(host) },
            endPadding = 6.dp,
            trailing = {
                RowMenu(stringResource(R.string.library_options_for, title)) { close ->
                    PageMenuItems(store, title, entry.address, close, onOpenInNewTab, onMessage)
                    PopDivider()
                    BookmarkEditItems(close, onEdit, onDelete)
                }
            },
        ) {
            RowTitle(title)
            RowSub(host)
        }
    }
}

/** The search results: every bookmark with the words, from any folder, with its folder as detail. */
@Composable
internal fun ColumnScope.SearchResults(
    store: BrowserStore,
    results: List<MobileBookmark>,
    onOpen: (String) -> Unit,
    onOpenInNewTab: (String, Boolean) -> Unit,
    onEdit: (MobileBookmark) -> Unit,
    onDelete: (MobileBookmark) -> Unit,
    onMessage: (String) -> Unit,
) {
    if (results.isEmpty()) {
        LibraryEmpty("search", stringResource(R.string.library_search_no_results), null)
        return
    }
    LazyColumn(Modifier.weight(1f).fillMaxWidth(), contentPadding = listPadding()) {
        items(results, key = { "s${it.place.folder.joinToString("/")}:${it.place.index}" }) { bookmark ->
            val title = bookmark.title.ifEmpty { bookmark.address }
            val host = displayHost(bookmark.address).ifEmpty { bookmark.address }
            val folder = bookmark.folder
            SwipeRow(identity = bookmark, onThrown = { onDelete(bookmark) }) {
                LibraryRow(
                    onClick = { onOpen(bookmark.address) },
                    lead = { SiteFav(host) },
                    endPadding = 6.dp,
                    trailing = {
                        RowMenu(stringResource(R.string.library_options_for, title)) { close ->
                            PageMenuItems(store, title, bookmark.address, close, onOpenInNewTab, onMessage)
                            PopDivider()
                            BookmarkEditItems(close, { onEdit(bookmark) }, { onDelete(bookmark) })
                        }
                    },
                ) {
                    RowTitle(title)
                    RowSub(if (folder == null) host else stringResource(R.string.library_result_detail, folder, host))
                }
            }
        }
    }
}

/** Edit and delete, the two menu entries only a bookmark has. */
@Composable
internal fun BookmarkEditItems(close: () -> Unit, onEdit: () -> Unit, onDelete: () -> Unit) {
    PopItem("bm-on", stringResource(R.string.common_edit), onClick = {
        close()
        onEdit()
    })
    PopItem("trash", stringResource(R.string.common_delete), danger = true, onClick = {
        close()
        onDelete()
    })
}
