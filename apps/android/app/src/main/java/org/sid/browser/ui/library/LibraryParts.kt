package org.sid.browser.ui.library

import android.content.ActivityNotFoundException
import android.content.ClipData
import android.content.ClipboardManager
import android.content.Context
import android.content.Intent
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.RowScope
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.selection.selectable
import androidx.compose.foundation.text.KeyboardActions
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.filled.ArrowBack
import androidx.compose.material.icons.filled.Clear
import androidx.compose.material.icons.filled.MoreVert
import androidx.compose.material3.DropdownMenu
import androidx.compose.material3.DropdownMenuItem
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.RadioButton
import androidx.compose.material3.Scaffold
import androidx.compose.material3.SnackbarHost
import androidx.compose.material3.SnackbarHostState
import androidx.compose.material3.Text
import androidx.compose.material3.TextField
import androidx.compose.material3.TextFieldDefaults
import androidx.compose.material3.TopAppBar
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalFocusManager
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import org.sid.browser.BrowserStore
import org.sid.browser.R
import uniffi.sid_mobile.shareableLink

/** Widest a list gets: on a tablet the list stays a readable column in the middle. */
private val LIST_MAX_WIDTH = 720.dp

/** A library screen: top bar with a back arrow, a snackbar host and the content below. */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
internal fun LibraryScaffold(
    title: @Composable () -> Unit,
    onBack: () -> Unit,
    snackbar: SnackbarHostState,
    actions: @Composable RowScope.() -> Unit = {},
    content: @Composable (PaddingValues) -> Unit,
) {
    Scaffold(
        topBar = {
            TopAppBar(
                title = title,
                navigationIcon = {
                    IconButton(onClick = onBack) {
                        Icon(
                            Icons.AutoMirrored.Filled.ArrowBack,
                            contentDescription = stringResource(R.string.common_back),
                        )
                    }
                },
                actions = actions,
            )
        },
        snackbarHost = { SnackbarHost(snackbar) },
        content = content,
    )
}

/** The area under the top bar: a column no wider than [LIST_MAX_WIDTH], centred on wide screens. */
@Composable
internal fun LibraryBody(padding: PaddingValues, content: @Composable ColumnScope.() -> Unit) {
    Box(Modifier.fillMaxSize().padding(padding), contentAlignment = Alignment.TopCenter) {
        Column(
            Modifier.fillMaxHeight().widthIn(max = LIST_MAX_WIDTH).fillMaxWidth(),
            content = content,
        )
    }
}

/** What a list says when it has nothing to show. */
@Composable
internal fun LibraryEmpty(title: String, message: String?, modifier: Modifier = Modifier) {
    Column(
        modifier.fillMaxWidth().padding(horizontal = 32.dp, vertical = 48.dp),
        horizontalAlignment = Alignment.CenterHorizontally,
    ) {
        Text(title, style = MaterialTheme.typography.titleMedium, textAlign = TextAlign.Center)
        if (message != null) {
            Spacer(Modifier.height(8.dp))
            Text(
                message,
                style = MaterialTheme.typography.bodyMedium,
                color = MaterialTheme.colorScheme.onSurfaceVariant,
                textAlign = TextAlign.Center,
            )
        }
    }
}

/** A three-dot button that opens a menu; [menu] gets a function that closes it. */
@Composable
internal fun RowMenu(contentDescription: String, menu: @Composable ColumnScope.(close: () -> Unit) -> Unit) {
    var open by remember { mutableStateOf(false) }
    Box {
        IconButton(onClick = { open = true }) {
            Icon(Icons.Filled.MoreVert, contentDescription = contentDescription)
        }
        DropdownMenu(expanded = open, onDismissRequest = { open = false }) {
            menu { open = false }
        }
    }
}

/** The menu entries every page row shares: open in a new tab, in a private tab, copy the link, share it. */
@Composable
internal fun PageMenuItems(
    store: BrowserStore,
    title: String,
    address: String,
    close: () -> Unit,
    onOpenInNewTab: (String, Boolean) -> Unit,
    onMessage: (String) -> Unit,
) {
    val context = LocalContext.current
    val copied = stringResource(R.string.library_link_copied)
    DropdownMenuItem(
        text = { Text(stringResource(R.string.common_open_in_new_tab)) },
        onClick = {
            close()
            onOpenInNewTab(address, false)
        },
    )
    if (store.privateSupported) {
        DropdownMenuItem(
            text = { Text(stringResource(R.string.common_open_in_private_tab)) },
            onClick = {
                close()
                onOpenInNewTab(address, true)
            },
        )
    }
    DropdownMenuItem(
        text = { Text(stringResource(R.string.common_copy_link)) },
        onClick = {
            close()
            copyLinkToClipboard(context, address)
            onMessage(copied)
        },
    )
    DropdownMenuItem(
        text = { Text(stringResource(R.string.common_share)) },
        onClick = {
            close()
            shareLink(context, title, address)
        },
    )
}

/** A radio button with its label, one tap target at least 48 dp high. */
@Composable
internal fun LibraryRadioRow(label: String, selected: Boolean, onSelect: () -> Unit) {
    Row(
        Modifier
            .fillMaxWidth()
            .heightIn(min = 48.dp)
            .selectable(selected = selected, onClick = onSelect, role = Role.RadioButton),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        RadioButton(selected = selected, onClick = null)
        Text(
            label,
            Modifier.padding(start = 12.dp),
            style = MaterialTheme.typography.bodyLarge,
            maxLines = 2,
            overflow = TextOverflow.Ellipsis,
        )
    }
}

/** A text field for the top bar's title slot: focused when it appears, with a clear button. */
@Composable
internal fun LibrarySearchField(value: String, onValueChange: (String) -> Unit, placeholder: String) {
    val focusRequester = remember { FocusRequester() }
    val focusManager = LocalFocusManager.current
    TextField(
        value = value,
        onValueChange = onValueChange,
        modifier = Modifier.fillMaxWidth().focusRequester(focusRequester),
        singleLine = true,
        placeholder = { Text(placeholder, maxLines = 1, overflow = TextOverflow.Ellipsis) },
        trailingIcon = {
            if (value.isNotEmpty()) {
                IconButton(onClick = { onValueChange("") }) {
                    Icon(Icons.Filled.Clear, contentDescription = stringResource(R.string.library_clear_search))
                }
            }
        },
        keyboardOptions = KeyboardOptions(imeAction = ImeAction.Search),
        keyboardActions = KeyboardActions(onSearch = { focusManager.clearFocus() }),
        colors = TextFieldDefaults.colors(
            focusedContainerColor = Color.Transparent,
            unfocusedContainerColor = Color.Transparent,
            focusedIndicatorColor = Color.Transparent,
            unfocusedIndicatorColor = Color.Transparent,
        ),
    )
    LaunchedEffect(Unit) {
        // The field may not be attached yet on some devices; a missed focus is harmless.
        try {
            focusRequester.requestFocus()
        } catch (ignored: IllegalStateException) {
        }
    }
}

/** Puts the link, without tracking parameters, on the clipboard. */
internal fun copyLinkToClipboard(context: Context, address: String) {
    val clipboard = context.getSystemService(Context.CLIPBOARD_SERVICE) as? ClipboardManager ?: return
    clipboard.setPrimaryClip(ClipData.newPlainText(context.getString(R.string.app_name), shareableLink(address)))
}

/** Opens the system share sheet with the link, without tracking parameters. */
internal fun shareLink(context: Context, title: String, address: String) {
    val send = Intent(Intent.ACTION_SEND).apply {
        type = "text/plain"
        putExtra(Intent.EXTRA_TEXT, shareableLink(address))
        if (title.isNotBlank()) putExtra(Intent.EXTRA_SUBJECT, title)
    }
    try {
        context.startActivity(Intent.createChooser(send, context.getString(R.string.common_share)))
    } catch (ignored: ActivityNotFoundException) {
        // No app can take shared text: there is nothing more to do.
    }
}
