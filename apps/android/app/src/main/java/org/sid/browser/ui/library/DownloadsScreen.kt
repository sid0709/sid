package org.sid.browser.ui.library

import android.text.format.Formatter
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.Cancel
import androidx.compose.material.icons.filled.DeleteSweep
import androidx.compose.material.icons.filled.FileDownload
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.DropdownMenuItem
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.LinearProgressIndicator
import androidx.compose.material3.ListItem
import androidx.compose.material3.MaterialTheme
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
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.res.pluralStringResource
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import java.text.DateFormat
import java.util.Date
import kotlinx.coroutines.launch
import org.sid.browser.BrowserStore
import org.sid.browser.R
import uniffi.sid_mobile.MobileDownload
import uniffi.sid_mobile.MobileDownloadState
import uniffi.sid_mobile.displayHost

/** The files downloaded, newest first, with progress for the ones still coming. */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
internal fun DownloadsScreen(store: BrowserStore, onBack: () -> Unit) {
    val version = store.downloadsVersion
    val downloads = remember(version) { store.downloadList.list() }
    val finishedCount = downloads.count { it.state != MobileDownloadState.RUNNING }
    val scope = rememberCoroutineScope()
    val snackbar = remember { SnackbarHostState() }
    var confirmClear by remember { mutableStateOf(false) }

    LibraryScaffold(
        title = { Text(stringResource(R.string.library_downloads_title), maxLines = 1, overflow = TextOverflow.Ellipsis) },
        onBack = onBack,
        snackbar = snackbar,
        actions = {
            IconButton(onClick = { confirmClear = true }, enabled = finishedCount > 0) {
                Icon(Icons.Filled.DeleteSweep, contentDescription = stringResource(R.string.library_downloads_clear_finished))
            }
        },
    ) { padding ->
        LibraryBody(padding) {
            if (downloads.isEmpty()) {
                LibraryEmpty(
                    stringResource(R.string.library_downloads_empty_title),
                    stringResource(R.string.library_downloads_empty_message),
                )
            } else {
                LazyColumn(Modifier.weight(1f).fillMaxWidth()) {
                    items(downloads, key = { it.id }) { download ->
                        val deletedMessage = stringResource(R.string.library_download_deleted, download.fileName)
                        DownloadRow(
                            download = download,
                            onOpen = { store.openDownload(download.id) },
                            onCancel = { store.cancelDownload(download.id) },
                            onDelete = {
                                store.deleteDownload(download.id)
                                scope.launch { snackbar.showSnackbar(deletedMessage) }
                            },
                        )
                    }
                }
            }
        }
    }

    if (confirmClear) {
        AlertDialog(
            onDismissRequest = { confirmClear = false },
            title = { Text(stringResource(R.string.library_downloads_clear_title)) },
            text = {
                Text(pluralStringResource(R.plurals.library_downloads_clear_message, finishedCount, finishedCount))
            },
            confirmButton = {
                TextButton(
                    onClick = {
                        confirmClear = false
                        store.clearFinishedDownloads()
                    },
                ) {
                    Text(stringResource(R.string.library_downloads_clear_finished))
                }
            },
            dismissButton = {
                TextButton(onClick = { confirmClear = false }) { Text(stringResource(R.string.common_cancel)) }
            },
        )
    }
}

@Composable
private fun DownloadRow(download: MobileDownload, onOpen: () -> Unit, onCancel: () -> Unit, onDelete: () -> Unit) {
    val done = download.state == MobileDownloadState.DONE
    val running = download.state == MobileDownloadState.RUNNING
    val host = displayHost(download.address).ifEmpty { download.address }
    ListItem(
        headlineContent = { Text(download.fileName, maxLines = 2, overflow = TextOverflow.Ellipsis) },
        supportingContent = {
            Column {
                Text(host, maxLines = 1, overflow = TextOverflow.Ellipsis)
                Text(
                    statusText(download),
                    style = MaterialTheme.typography.bodySmall,
                    color = MaterialTheme.colorScheme.onSurfaceVariant,
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis,
                )
                if (running) {
                    ProgressBar(download, Modifier.fillMaxWidth().padding(top = 8.dp))
                }
            }
        },
        leadingContent = { Icon(Icons.Filled.FileDownload, contentDescription = null) },
        trailingContent = {
            if (running) {
                IconButton(onClick = onCancel) {
                    Icon(Icons.Filled.Cancel, contentDescription = stringResource(R.string.library_download_cancel))
                }
            } else {
                RowMenu(stringResource(R.string.library_options_for, download.fileName)) { close ->
                    if (done) {
                        DropdownMenuItem(
                            text = { Text(stringResource(R.string.common_open)) },
                            onClick = {
                                close()
                                onOpen()
                            },
                        )
                    }
                    DropdownMenuItem(
                        text = { Text(stringResource(R.string.common_delete)) },
                        onClick = {
                            close()
                            onDelete()
                        },
                    )
                }
            }
        },
        modifier = if (done) Modifier.clickable(onClick = onOpen) else Modifier,
    )
}

/** Known total: a bar that fills; unknown: one that moves. */
@Composable
private fun ProgressBar(download: MobileDownload, modifier: Modifier) {
    val total = download.total
    if (total != null && total > 0uL) {
        val fraction = (download.bytes.toLong().toFloat() / total.toLong().toFloat()).coerceIn(0f, 1f)
        LinearProgressIndicator(progress = { fraction }, modifier = modifier)
    } else {
        LinearProgressIndicator(modifier = modifier)
    }
}

/** "12 MB of 40 MB" while it runs, the size and the date when it is done, or what went wrong. */
@Composable
private fun statusText(download: MobileDownload): String {
    val context = LocalContext.current
    val received = Formatter.formatShortFileSize(context, download.bytes.toLong())
    return when (download.state) {
        MobileDownloadState.RUNNING -> {
            val total = download.total
            if (total != null && total > 0uL) {
                stringResource(
                    R.string.library_download_running_known,
                    received,
                    Formatter.formatShortFileSize(context, total.toLong()),
                )
            } else {
                stringResource(R.string.library_download_running_unknown, received)
            }
        }
        MobileDownloadState.DONE -> {
            val started = DateFormat.getDateTimeInstance(DateFormat.MEDIUM, DateFormat.SHORT)
                .format(Date(download.startedAt.toLong() * 1000L))
            stringResource(R.string.library_download_done_detail, received, started)
        }
        MobileDownloadState.FAILED -> stringResource(R.string.library_download_failed)
        MobileDownloadState.CANCELLED -> stringResource(R.string.library_download_canceled)
    }
}
