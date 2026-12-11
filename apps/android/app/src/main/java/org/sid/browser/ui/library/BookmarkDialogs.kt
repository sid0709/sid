package org.sid.browser.ui.library

import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.foundation.text.KeyboardActions
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.res.pluralStringResource
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.TextRange
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.input.TextFieldValue
import androidx.compose.ui.unit.dp
import org.sid.browser.R
import org.sid.browser.ui.sid

/** What a sheet that asks for a folder's name holds: the field, with its text selected, and the buttons. */
@Composable
private fun FolderNameBody(
    title: String,
    initial: String,
    confirmLabel: String,
    onConfirm: (String) -> Unit,
    close: () -> Unit,
) {
    var field by remember { mutableStateOf(TextFieldValue(initial, TextRange(0, initial.length))) }
    val focus = remember { FocusRequester() }
    val name = stringResource(R.string.library_folder_name)
    val valid = field.text.isNotBlank()
    val accept = {
        close()
        onConfirm(field.text.trim())
    }
    SheetHeading(title)
    PillFrame(icon = "folder", modifier = Modifier.padding(top = 14.dp)) {
        BasicTextField(
            value = field,
            onValueChange = { field = it },
            modifier = Modifier.fillMaxWidth().focusRequester(focus).semantics { contentDescription = name },
            singleLine = true,
            textStyle = fieldTextStyle(),
            cursorBrush = SolidColor(sid.ink),
            keyboardOptions = KeyboardOptions(imeAction = ImeAction.Done),
            keyboardActions = KeyboardActions(onDone = { if (valid) accept() }),
            decorationBox = { inner ->
                Box(contentAlignment = Alignment.CenterStart) {
                    if (field.text.isEmpty()) FieldHint(name)
                    inner()
                }
            },
        )
    }
    SheetButtons(ok = confirmLabel, okEnabled = valid, onOk = accept, onCancel = close)
    LaunchedEffect(Unit) {
        // The field may not be attached yet on some devices; a missed focus is harmless.
        try {
            focus.requestFocus()
        } catch (ignored: IllegalStateException) {
        }
    }
}

/** Asks for a folder's name in this page's sheet: for a new folder (empty [initial]) and for renaming one. */
internal fun LibraryOverlays.askFolderName(title: String, initial: String, confirmLabel: String, onConfirm: (String) -> Unit) {
    open(LibrarySheet(title) { close -> FolderNameBody(title, initial, confirmLabel, onConfirm, close) })
}

/**
 * Asks for a folder's name in a sheet of its own window, for the screens that are not a library page (the add-bookmark
 * sheet makes new folders this way).
 */
@Composable
internal fun FolderNameDialog(
    title: String,
    initial: String,
    confirmLabel: String,
    onConfirm: (String) -> Unit,
    onDismiss: () -> Unit,
) {
    val confirm by rememberUpdatedState(onConfirm)
    SheetWindow(LibrarySheet(title) { close -> FolderNameBody(title, initial, confirmLabel, { confirm(it) }, close) }, onDismiss)
}

/** Confirms deleting a folder with everything in it; says how many bookmarks go with it. */
internal fun LibraryOverlays.confirmDeleteFolder(title: String, name: String, pageCount: Int, onConfirm: () -> Unit) {
    open(
        LibrarySheet(title) { close ->
            val message = if (pageCount == 0) {
                stringResource(R.string.library_folder_delete_empty, name)
            } else {
                pluralStringResource(R.plurals.library_folder_delete_message, pageCount, name, pageCount)
            }
            SheetHeading(title, message)
            SheetButtons(ok = stringResource(R.string.common_delete), danger = true, onOk = {
                close()
                onConfirm()
            }, onCancel = close)
        },
    )
}
