package org.sid.browser.ui.library

import androidx.activity.compose.BackHandler
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.CreateNewFolder
import androidx.compose.material.icons.filled.Search
import androidx.compose.material3.DropdownMenuItem
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.SnackbarHostState
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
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
import uniffi.sid_mobile.MobileBookmarkEntry
import uniffi.sid_mobile.MobilePlace

/** A bookmark that is being edited: the sheet looks it up by its address. */
private class BookmarkRef(val title: String, val address: String)

/**
 * The bookmarks: folders to open and pages to tap, a search over all of them, new folders, and
 * import and export of a bookmarks HTML file.
 */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
internal fun BookmarksScreen(
    store: BrowserStore,
    onBack: () -> Unit,
    onOpen: (address: String) -> Unit,
    onOpenInNewTab: (address: String, isPrivate: Boolean) -> Unit,
) {
    val library = store.library
    val version = store.libraryVersion
    val scope = rememberCoroutineScope()
    val snackbar = remember { SnackbarHostState() }
    val showMessage: (String) -> Unit = { text -> scope.launch { snackbar.showSnackbar(text) } }
    val transfer = rememberBookmarkTransfer(store, showMessage)

    var path by remember { mutableStateOf(emptyList<UInt>()) }
    var searching by remember { mutableStateOf(false) }
    var query by remember { mutableStateOf("") }
    var newFolder by remember { mutableStateOf(false) }
    var renaming by remember { mutableStateOf<MobileBookmarkEntry?>(null) }
    var deleting by remember { mutableStateOf<MobileBookmarkEntry?>(null) }
    var editing by remember { mutableStateOf<BookmarkRef?>(null) }

    val entries = remember(version, path) { library.bookmarkEntries(path) }
    val folderTitle = remember(version, path) { if (path.isEmpty()) null else library.bookmarkFolderName(path) }
    val results = remember(version, searching, query) {
        if (searching && query.isNotBlank()) library.searchBookmarks(query) else emptyList()
    }
    val folderFailed = stringResource(R.string.library_folder_failed)

    // A folder that went away (another screen changed the tree) sends the list back up.
    LaunchedEffect(version, path) {
        if (path.isNotEmpty() && library.bookmarkFolderName(path) == null) path = path.dropLast(1)
    }
    BackHandler(enabled = searching) {
        searching = false
        query = ""
    }
    BackHandler(enabled = !searching && path.isNotEmpty()) { path = path.dropLast(1) }

    LibraryScaffold(
        title = {
            if (searching) {
                LibrarySearchField(query, { query = it }, stringResource(R.string.library_bookmarks_search))
            } else {
                Text(
                    folderTitle ?: stringResource(R.string.library_bookmarks_title),
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis,
                )
            }
        },
        onBack = {
            when {
                searching -> {
                    searching = false
                    query = ""
                }
                path.isNotEmpty() -> {
                    path = path.dropLast(1)
                }
                else -> onBack()
            }
        },
        snackbar = snackbar,
        actions = {
            if (!searching) {
                IconButton(onClick = { searching = true }) {
                    Icon(Icons.Filled.Search, contentDescription = stringResource(R.string.common_search))
                }
                IconButton(onClick = { newFolder = true }) {
                    Icon(Icons.Filled.CreateNewFolder, contentDescription = stringResource(R.string.library_new_folder))
                }
                RowMenu(stringResource(R.string.common_more_options)) { close ->
                    DropdownMenuItem(
                        text = { Text(stringResource(R.string.library_import_bookmarks)) },
                        onClick = {
                            close()
                            transfer.importFile()
                        },
                    )
                    DropdownMenuItem(
                        text = { Text(stringResource(R.string.library_export_bookmarks)) },
                        onClick = {
                            close()
                            transfer.exportFile()
                        },
                    )
                }
            }
        },
    ) { padding ->
        LibraryBody(padding) {
            if (searching) {
                SearchResults(
                    store = store,
                    query = query,
                    results = results,
                    onOpen = onOpen,
                    onOpenInNewTab = onOpenInNewTab,
                    onEdit = { editing = BookmarkRef(it.title, it.address) },
                    onDelete = {
                        if (library.removeBookmark(it.place)) store.libraryChanged()
                    },
                    onMessage = showMessage,
                )
            } else {
                if (path.isNotEmpty()) {
                    Breadcrumb(library, version, path) { path = it }
                }
                if (entries.isEmpty()) {
                    if (path.isEmpty()) {
                        LibraryEmpty(
                            stringResource(R.string.library_bookmarks_empty_title),
                            stringResource(R.string.library_bookmarks_empty_message),
                        )
                    } else {
                        LibraryEmpty(
                            stringResource(R.string.library_folder_empty_title),
                            stringResource(R.string.library_folder_empty_message),
                        )
                    }
                } else {
                    LazyColumn(Modifier.weight(1f).fillMaxWidth()) {
                        items(entries, key = { entryKey(it) }) { entry ->
                            if (entry.isFolder) {
                                FolderRow(
                                    entry = entry,
                                    onOpen = { path = entry.path },
                                    onRename = { renaming = entry },
                                    onDelete = { deleting = entry },
                                )
                            } else {
                                PageRow(
                                    store = store,
                                    entry = entry,
                                    onOpen = { onOpen(entry.address) },
                                    onOpenInNewTab = onOpenInNewTab,
                                    onEdit = { editing = BookmarkRef(entry.title, entry.address) },
                                    onDelete = {
                                        if (library.removeBookmark(MobilePlace(folder = entry.path, index = entry.index))) {
                                            store.libraryChanged()
                                        }
                                    },
                                    onMessage = showMessage,
                                )
                            }
                        }
                    }
                }
            }
        }
    }

    if (newFolder) {
        FolderNameDialog(
            title = stringResource(R.string.library_new_folder),
            initial = "",
            confirmLabel = stringResource(R.string.library_create),
            onConfirm = { name ->
                newFolder = false
                if (library.addBookmarkFolder(path, name)) store.libraryChanged() else showMessage(folderFailed)
            },
            onDismiss = { newFolder = false },
        )
    }
    renaming?.let { folder ->
        FolderNameDialog(
            title = stringResource(R.string.library_folder_rename_title),
            initial = folder.title,
            confirmLabel = stringResource(R.string.common_save),
            onConfirm = { name ->
                renaming = null
                if (library.renameBookmarkFolder(folder.path, name)) store.libraryChanged() else showMessage(folderFailed)
            },
            onDismiss = { renaming = null },
        )
    }
    deleting?.let { folder ->
        DeleteFolderDialog(
            name = folder.title,
            pageCount = folder.pageCount.toInt(),
            onConfirm = {
                deleting = null
                if (library.removeBookmarkFolder(folder.path)) store.libraryChanged()
            },
            onDismiss = { deleting = null },
        )
    }
    editing?.let { bookmark ->
        AddBookmarkSheet(
            store = store,
            title = bookmark.title,
            address = bookmark.address,
            onDismiss = { editing = null },
        )
    }
}
