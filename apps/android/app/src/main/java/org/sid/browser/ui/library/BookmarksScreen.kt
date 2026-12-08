package org.sid.browser.ui.library

import androidx.activity.compose.BackHandler
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import org.sid.browser.BrowserStore
import org.sid.browser.R
import org.sid.browser.ui.Overlay
import uniffi.sid_mobile.MobilePlace

/** A bookmark that is being edited: the sheet looks it up by its address. */
private class BookmarkRef(val title: String, val address: String)

/**
 * The bookmarks: folders to open and pages to tap, a search over all of them, new folders, and import and export of a
 * bookmarks HTML file. A page row is thrown away by pulling it to the left, as in the design.
 */
@Composable
internal fun BookmarksScreen(
    store: BrowserStore,
    onBack: () -> Unit,
    onOpen: (address: String) -> Unit,
    onOpenInNewTab: (address: String, isPrivate: Boolean) -> Unit,
    onSwitch: (Overlay) -> Unit,
) {
    val library = store.library
    val version = store.libraryVersion
    val overlays = rememberLibraryOverlays()
    val showMessage: (String) -> Unit = { text -> overlays.showToast(text) }
    val transfer = rememberBookmarkTransfer(store, showMessage)

    var path by remember { mutableStateOf(emptyList<UInt>()) }
    var query by remember { mutableStateOf("") }
    var menu by remember { mutableStateOf(false) }
    var editing by remember { mutableStateOf<BookmarkRef?>(null) }

    val entries = remember(version, path) { library.bookmarkEntries(path) }
    val folderTitle = remember(version, path) { if (path.isEmpty()) null else library.bookmarkFolderName(path) }
    val parentTitle = remember(version, path) { if (path.size < 2) null else library.bookmarkFolderName(path.dropLast(1)) }
    val searching = query.isNotBlank()
    val results = remember(version, query) { if (searching) library.searchBookmarks(query) else emptyList() }
    val bookmarksTitle = stringResource(R.string.library_bookmarks_title)
    val folderFailed = stringResource(R.string.library_folder_failed)
    val newFolderTitle = stringResource(R.string.library_new_folder)
    val createLabel = stringResource(R.string.library_create)
    val renameTitle = stringResource(R.string.library_folder_rename_title)
    val saveLabel = stringResource(R.string.common_save)
    val deleteTitle = stringResource(R.string.library_folder_delete_title)

    // A folder that went away (another screen changed the tree) sends the list back up.
    LaunchedEffect(version, path) {
        if (path.isNotEmpty() && library.bookmarkFolderName(path) == null) path = path.dropLast(1)
    }
    BackHandler(enabled = query.isNotEmpty()) { query = "" }
    BackHandler(enabled = query.isEmpty() && path.isNotEmpty()) { path = path.dropLast(1) }

    val newFolder: () -> Unit = {
        overlays.askFolderName(newFolderTitle, "", createLabel) { name ->
            if (library.addBookmarkFolder(path, name)) store.libraryChanged() else showMessage(folderFailed)
        }
    }

    LibraryPage(
        section = Overlay.Bookmarks,
        title = folderTitle ?: bookmarksTitle,
        onSwitch = onSwitch,
        onClose = onBack,
        overlays = overlays,
        actions = {
            Box {
                HeaderButton("dots", stringResource(R.string.common_more_options)) { menu = true }
                Popover(menu, onDismiss = { menu = false }) {
                    PopItem("folder", newFolderTitle, onClick = {
                        menu = false
                        newFolder()
                    })
                    PopItem("download", stringResource(R.string.library_import_bookmarks), onClick = {
                        menu = false
                        transfer.importFile()
                    })
                    PopItem("share", stringResource(R.string.library_export_bookmarks), onClick = {
                        menu = false
                        transfer.exportFile()
                    })
                }
            }
        },
        search = LibrarySearch(query, { query = it }, stringResource(R.string.library_bookmarks_search)),
    ) {
        if (searching) {
            SearchResults(
                store = store,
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
            if (path.size >= 2) Breadcrumb(library, version, path) { path = it }
            val goUp: () -> Unit = { path = path.dropLast(1) }
            if (entries.isEmpty()) {
                if (path.isEmpty()) {
                    LibraryEmpty(
                        "bm",
                        stringResource(R.string.library_bookmarks_empty_title),
                        stringResource(R.string.library_bookmarks_empty_message),
                    )
                } else {
                    Column(Modifier.fillMaxWidth()) {
                        BackRow(parentTitle ?: bookmarksTitle, goUp)
                        LibraryEmpty(
                            "folder",
                            stringResource(R.string.library_folder_empty_title),
                            stringResource(R.string.library_folder_empty_message),
                        )
                    }
                }
            } else {
                LazyColumn(Modifier.weight(1f).fillMaxWidth(), contentPadding = listPadding()) {
                    if (path.isNotEmpty()) item(key = "up") { BackRow(parentTitle ?: bookmarksTitle, goUp) }
                    items(entries, key = { entryKey(it) }) { entry ->
                        if (entry.isFolder) {
                            FolderRow(
                                entry = entry,
                                onOpen = { path = entry.path },
                                onRename = {
                                    overlays.askFolderName(renameTitle, entry.title, saveLabel) { name ->
                                        if (library.renameBookmarkFolder(entry.path, name)) store.libraryChanged() else showMessage(folderFailed)
                                    }
                                },
                                onDelete = {
                                    overlays.confirmDeleteFolder(deleteTitle, entry.title, entry.pageCount.toInt()) {
                                        if (library.removeBookmarkFolder(entry.path)) store.libraryChanged()
                                    }
                                },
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

    editing?.let { bookmark ->
        AddBookmarkSheet(
            store = store,
            title = bookmark.title,
            address = bookmark.address,
            onDismiss = { editing = null },
        )
    }
}
