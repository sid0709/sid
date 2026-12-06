package org.sid.browser.ui.library

import androidx.compose.foundation.clickable
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.rememberScrollState
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.filled.KeyboardArrowRight
import androidx.compose.material.icons.filled.Folder
import androidx.compose.material.icons.filled.Public
import androidx.compose.material3.DropdownMenuItem
import androidx.compose.material3.Icon
import androidx.compose.material3.ListItem
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.pluralStringResource
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import org.sid.browser.BrowserStore
import org.sid.browser.R
import uniffi.sid_mobile.MobileBookmark
import uniffi.sid_mobile.MobileBookmarkEntry
import uniffi.sid_mobile.MobileLibrary
import uniffi.sid_mobile.displayHost

/** A key for a list row that stays the same while the row stays where it is. */
internal fun entryKey(entry: MobileBookmarkEntry): String {
    val location = entry.path.joinToString("/")
    return if (entry.isFolder) "f$location" else "p$location:${entry.index}"
}

/** "Bookmarks > Work > Notes": each part above the last jumps up to that folder. */
@Composable
internal fun Breadcrumb(library: MobileLibrary, version: Int, path: List<UInt>, onNavigate: (List<UInt>) -> Unit) {
    val names = remember(version, path) {
        path.indices.map { library.bookmarkFolderName(path.take(it + 1)).orEmpty() }
    }
    Row(
        Modifier.fillMaxWidth().horizontalScroll(rememberScrollState()).padding(horizontal = 8.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        TextButton(onClick = { onNavigate(emptyList()) }) {
            Text(stringResource(R.string.library_bookmarks_title), maxLines = 1)
        }
        names.forEachIndexed { index, name ->
            Icon(
                Icons.AutoMirrored.Filled.KeyboardArrowRight,
                contentDescription = null,
                tint = MaterialTheme.colorScheme.onSurfaceVariant,
            )
            if (index < names.lastIndex) {
                TextButton(onClick = { onNavigate(path.take(index + 1)) }) { Text(name, maxLines = 1) }
            } else {
                Text(
                    name,
                    Modifier.padding(horizontal = 12.dp),
                    style = MaterialTheme.typography.labelLarge,
                    fontWeight = FontWeight.Bold,
                    maxLines = 1,
                )
            }
        }
    }
}

@Composable
internal fun FolderRow(entry: MobileBookmarkEntry, onOpen: () -> Unit, onRename: () -> Unit, onDelete: () -> Unit) {
    val count = entry.pageCount.toInt()
    ListItem(
        headlineContent = { Text(entry.title, maxLines = 1, overflow = TextOverflow.Ellipsis) },
        supportingContent = { Text(pluralStringResource(R.plurals.library_folder_pages, count, count)) },
        leadingContent = { Icon(Icons.Filled.Folder, contentDescription = null) },
        trailingContent = {
            RowMenu(stringResource(R.string.library_options_for, entry.title)) { close ->
                DropdownMenuItem(
                    text = { Text(stringResource(R.string.common_rename)) },
                    onClick = {
                        close()
                        onRename()
                    },
                )
                DropdownMenuItem(
                    text = { Text(stringResource(R.string.common_delete)) },
                    onClick = {
                        close()
                        onDelete()
                    },
                )
            }
        },
        modifier = Modifier.clickable(onClick = onOpen),
    )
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
    ListItem(
        headlineContent = { Text(title, maxLines = 1, overflow = TextOverflow.Ellipsis) },
        supportingContent = {
            Text(displayHost(entry.address).ifEmpty { entry.address }, maxLines = 1, overflow = TextOverflow.Ellipsis)
        },
        leadingContent = { Icon(Icons.Filled.Public, contentDescription = null) },
        trailingContent = {
            RowMenu(stringResource(R.string.library_options_for, title)) { close ->
                PageMenuItems(store, title, entry.address, close, onOpenInNewTab, onMessage)
                BookmarkEditItems(close, onEdit, onDelete)
            }
        },
        modifier = Modifier.clickable(onClick = onOpen),
    )
}

/** The search results: every bookmark with the words, from any folder, with its folder as detail. */
@Composable
internal fun ColumnScope.SearchResults(
    store: BrowserStore,
    query: String,
    results: List<MobileBookmark>,
    onOpen: (String) -> Unit,
    onOpenInNewTab: (String, Boolean) -> Unit,
    onEdit: (MobileBookmark) -> Unit,
    onDelete: (MobileBookmark) -> Unit,
    onMessage: (String) -> Unit,
) {
    if (results.isEmpty()) {
        if (query.isNotBlank()) {
            LibraryEmpty(stringResource(R.string.library_search_no_results), null)
        }
        return
    }
    LazyColumn(Modifier.weight(1f).fillMaxWidth()) {
        items(results, key = { "s${it.place.folder.joinToString("/")}:${it.place.index}" }) { bookmark ->
            val title = bookmark.title.ifEmpty { bookmark.address }
            val host = displayHost(bookmark.address).ifEmpty { bookmark.address }
            val folder = bookmark.folder
            ListItem(
                headlineContent = { Text(title, maxLines = 1, overflow = TextOverflow.Ellipsis) },
                supportingContent = {
                    Text(
                        if (folder == null) host else stringResource(R.string.library_result_detail, folder, host),
                        maxLines = 1,
                        overflow = TextOverflow.Ellipsis,
                    )
                },
                leadingContent = { Icon(Icons.Filled.Public, contentDescription = null) },
                trailingContent = {
                    RowMenu(stringResource(R.string.library_options_for, title)) { close ->
                        PageMenuItems(store, title, bookmark.address, close, onOpenInNewTab, onMessage)
                        BookmarkEditItems(close, { onEdit(bookmark) }, { onDelete(bookmark) })
                    }
                },
                modifier = Modifier.clickable { onOpen(bookmark.address) },
            )
        }
    }
}

/** Edit and delete, the two menu entries only a bookmark has. */
@Composable
internal fun BookmarkEditItems(close: () -> Unit, onEdit: () -> Unit, onDelete: () -> Unit) {
    DropdownMenuItem(
        text = { Text(stringResource(R.string.common_edit)) },
        onClick = {
            close()
            onEdit()
        },
    )
    DropdownMenuItem(
        text = { Text(stringResource(R.string.common_delete)) },
        onClick = {
            close()
            onDelete()
        },
    )
}
