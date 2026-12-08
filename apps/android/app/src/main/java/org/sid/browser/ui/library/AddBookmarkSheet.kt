package org.sid.browser.ui.library

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.unit.dp
import org.sid.browser.BrowserStore
import org.sid.browser.R
import org.sid.browser.ui.SheetButton
import org.sid.browser.ui.SheetButtonKind
import org.sid.browser.ui.SheetCaption
import org.sid.browser.ui.SheetField
import org.sid.browser.ui.SheetList
import org.sid.browser.ui.SheetRow
import org.sid.browser.ui.SheetText
import org.sid.browser.ui.SidIcon
import org.sid.browser.ui.SidSheet
import org.sid.browser.ui.rememberSheetState
import org.sid.browser.ui.sid
import uniffi.sid_mobile.MobileFolder

/**
 * Saves a page as a bookmark, in a folder the person picks. When the page is bookmarked
 * already the same sheet edits it (title, address, folder) and can remove it.
 */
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
    val sheet = rememberSheetState()
    val sheetTitle = stringResource(if (editing) R.string.library_edit_bookmark else R.string.library_add_bookmark)

    fun save() {
        val newTitle = titleText.trim().ifEmpty { addressText.trim() }
        if (existing == null) {
            if (library.addBookmark(newTitle, address, folder)) {
                store.libraryChanged()
                sheet.dismiss()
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
        if (moved) sheet.dismiss() else failed = true
    }

    SidSheet(onDismiss = onDismiss, label = sheetTitle, state = sheet) {
        Column(Modifier.padding(start = 4.dp, top = 4.dp, end = 4.dp, bottom = 14.dp)) {
            SheetText(sheetTitle, 20f, Modifier.semantics { heading() }, weight = 700, spacing = -.02f, maxLines = 2)
            if (!editing) SheetText(address, 13f, Modifier.padding(top = 2.dp), color = sid.muted, maxLines = 2)
        }
        Column(verticalArrangement = Arrangement.spacedBy(10.dp)) {
            SheetField(
                value = titleText,
                onValueChange = {
                    titleText = it
                    failed = false
                },
                label = stringResource(R.string.library_bookmark_title_label),
                icon = "bm",
            )
            if (editing) {
                SheetField(
                    value = addressText,
                    onValueChange = {
                        addressText = it
                        failed = false
                    },
                    label = stringResource(R.string.library_bookmark_address_label),
                    icon = "globe",
                    keyboardType = KeyboardType.Uri,
                )
            }
        }
        SheetCaption(stringResource(R.string.library_bookmark_folder_label), Modifier.padding(top = 16.dp))
        FolderPicker(
            folders = folders,
            selected = folder,
            onSelect = { folder = it },
            onNewFolder = { creatingFolder = true },
        )
        if (failed) {
            SheetText(
                stringResource(R.string.library_save_failed),
                12.5f,
                Modifier.padding(start = 4.dp, top = 10.dp, end = 4.dp).semantics { liveRegion = LiveRegionMode.Polite },
                color = sid.danger,
                lineHeight = 1.5f,
            )
        }
        Column(Modifier.padding(top = 16.dp), verticalArrangement = Arrangement.spacedBy(10.dp)) {
            SheetButton(stringResource(R.string.common_save), onClick = { save() }, kind = SheetButtonKind.Primary)
            if (existing != null) {
                SheetButton(
                    stringResource(R.string.library_remove_bookmark),
                    onClick = {
                        if (library.removeBookmark(existing.place)) store.libraryChanged()
                        sheet.dismiss()
                    },
                    kind = SheetButtonKind.Danger,
                )
            }
            SheetButton(stringResource(R.string.common_cancel), onClick = { sheet.dismiss() })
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
    Box(Modifier.heightIn(max = 240.dp).clip(RoundedCornerShape(18.dp)).verticalScroll(rememberScrollState())) {
        SheetList {
            row { FolderChoice(stringResource(R.string.library_top_level), "bm", selected.isEmpty()) { onSelect(emptyList()) } }
            folders.forEach { item ->
                row { FolderChoice(item.name, "folder", item.path == selected) { onSelect(item.path) } }
            }
            row { SheetRow(stringResource(R.string.library_new_folder), icon = "plus", onClick = onNewFolder) }
        }
    }
}

/** One choice of the folder list: a check in the accent colour marks the chosen one. */
@Composable
private fun FolderChoice(label: String, icon: String, chosen: Boolean, onChoose: () -> Unit) {
    SheetRow(
        label,
        icon = icon,
        role = Role.RadioButton,
        selected = chosen,
        trailing = { if (chosen) SidIcon("check", size = 22.dp, tint = sid.accent) },
        onClick = onChoose,
    )
}
