package org.sid.browser.ui.library

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.imePadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.CreateNewFolder
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.ModalBottomSheet
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.material3.rememberModalBottomSheetState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import org.sid.browser.BrowserStore
import org.sid.browser.R
import uniffi.sid_mobile.MobileFolder

/**
 * Saves a page as a bookmark, in a folder the person picks. When the page is bookmarked
 * already the same sheet edits it (title, address, folder) and can remove it.
 */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
internal fun AddBookmarkSheet(store: BrowserStore, title: String, address: String, onDismiss: () -> Unit) {
    val library = store.library
    val existing = remember(address) { library.findBookmark(address) }
    val editing = existing != null
    var titleText by remember(address) { mutableStateOf(existing?.title ?: title) }
    var addressText by remember(address) { mutableStateOf(address) }
    var folder by remember(address) { mutableStateOf(existing?.place?.folder ?: emptyList<UInt>()) }
    var folders by remember(address) { mutableStateOf(library.bookmarkFolders()) }
    var failed by remember { mutableStateOf(false) }
    var creatingFolder by remember { mutableStateOf(false) }
    val sheetState = rememberModalBottomSheetState(skipPartiallyExpanded = true)

    fun save() {
        val newTitle = titleText.trim().ifEmpty { addressText.trim() }
        if (existing == null) {
            if (library.addBookmark(newTitle, address, folder)) {
                store.libraryChanged()
                onDismiss()
            } else {
                failed = true
            }
            return
        }
        // Editing keeps the place valid; only moving to another folder changes it, so that comes last.
        if (!library.editBookmark(existing.place, newTitle, addressText.trim())) {
            failed = true
            return
        }
        val moved = folder == existing.place.folder || library.moveBookmark(existing.place, folder)
        store.libraryChanged()
        if (moved) onDismiss() else failed = true
    }

    ModalBottomSheet(onDismissRequest = onDismiss, sheetState = sheetState) {
        Column(
            Modifier
                .fillMaxWidth()
                .imePadding()
                .verticalScroll(rememberScrollState())
                .padding(start = 24.dp, end = 24.dp, bottom = 24.dp),
            verticalArrangement = Arrangement.spacedBy(12.dp),
        ) {
            Text(
                stringResource(if (editing) R.string.library_edit_bookmark else R.string.library_add_bookmark),
                style = MaterialTheme.typography.titleLarge,
            )
            OutlinedTextField(
                value = titleText,
                onValueChange = {
                    titleText = it
                    failed = false
                },
                modifier = Modifier.fillMaxWidth(),
                singleLine = true,
                label = { Text(stringResource(R.string.library_bookmark_title_label)) },
            )
            if (editing) {
                OutlinedTextField(
                    value = addressText,
                    onValueChange = {
                        addressText = it
                        failed = false
                    },
                    modifier = Modifier.fillMaxWidth(),
                    singleLine = true,
                    label = { Text(stringResource(R.string.library_bookmark_address_label)) },
                    keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Uri),
                )
            } else {
                Text(
                    address,
                    style = MaterialTheme.typography.bodySmall,
                    color = MaterialTheme.colorScheme.onSurfaceVariant,
                    maxLines = 2,
                    overflow = TextOverflow.Ellipsis,
                )
            }
            Text(stringResource(R.string.library_bookmark_folder_label), style = MaterialTheme.typography.titleSmall)
            FolderPicker(
                folders = folders,
                selected = folder,
                onSelect = { folder = it },
                onNewFolder = { creatingFolder = true },
            )
            if (failed) {
                Text(
                    stringResource(R.string.library_save_failed),
                    style = MaterialTheme.typography.bodyMedium,
                    color = MaterialTheme.colorScheme.error,
                )
            }
            if (existing != null) {
                TextButton(
                    onClick = {
                        if (library.removeBookmark(existing.place)) store.libraryChanged()
                        onDismiss()
                    },
                    colors = ButtonDefaults.textButtonColors(contentColor = MaterialTheme.colorScheme.error),
                ) {
                    Text(stringResource(R.string.library_remove_bookmark))
                }
            }
            Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(8.dp, Alignment.End)) {
                TextButton(onClick = onDismiss) { Text(stringResource(R.string.common_cancel)) }
                Button(onClick = { save() }) { Text(stringResource(R.string.common_save)) }
            }
        }
    }

    if (creatingFolder) {
        FolderNameDialog(
            title = stringResource(R.string.library_new_folder),
            initial = "",
            confirmLabel = stringResource(R.string.library_create),
            onConfirm = { name ->
                creatingFolder = false
                // The new folder is made inside the one that is chosen. Existing paths do not move,
                // so the new folder is the one path that was not there before.
                val before = folders.map { it.path }.toSet()
                if (library.addBookmarkFolder(folder, name)) {
                    store.libraryChanged()
                    val updated = library.bookmarkFolders()
                    folders = updated
                    updated.firstOrNull { it.path !in before }?.let { folder = it.path }
                } else {
                    failed = true
                }
            },
            onDismiss = { creatingFolder = false },
        )
    }
}

/** Single choice among "Top level" and every folder, scrolling when there are many. */
@Composable
private fun FolderPicker(
    folders: List<MobileFolder>,
    selected: List<UInt>,
    onSelect: (List<UInt>) -> Unit,
    onNewFolder: () -> Unit,
) {
    Column(Modifier.fillMaxWidth().heightIn(max = 220.dp).verticalScroll(rememberScrollState())) {
        LibraryRadioRow(stringResource(R.string.library_top_level), selected.isEmpty()) { onSelect(emptyList()) }
        folders.forEach { item ->
            LibraryRadioRow(item.name, item.path == selected) { onSelect(item.path) }
        }
    }
    TextButton(onClick = onNewFolder) {
        Icon(Icons.Filled.CreateNewFolder, contentDescription = null)
        Spacer(Modifier.width(8.dp))
        Text(stringResource(R.string.library_new_folder))
    }
}
