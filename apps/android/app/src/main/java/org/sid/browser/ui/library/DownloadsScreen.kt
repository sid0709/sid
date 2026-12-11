package org.sid.browser.ui.library

import android.text.format.Formatter
import androidx.compose.animation.core.LinearEasing
import androidx.compose.animation.core.RepeatMode
import androidx.compose.animation.core.animateFloat
import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.animation.core.infiniteRepeatable
import androidx.compose.animation.core.rememberInfiniteTransition
import androidx.compose.animation.core.tween
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.remember
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.res.pluralStringResource
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.unit.dp
import java.text.DateFormat
import java.util.Date
import org.sid.browser.BrowserStore
import org.sid.browser.R
import org.sid.browser.ui.Overlay
import org.sid.browser.ui.SidIcon
import org.sid.browser.ui.sid
import uniffi.sid_mobile.MobileDownload
import uniffi.sid_mobile.MobileDownloadState
import uniffi.sid_mobile.displayHost

/**
 * The files downloaded, newest first, with progress for the ones still coming. A finished or failed download is thrown
 * away by pulling its row to the left, as in the design; a running one has a button that stops it instead.
 */
@Composable
internal fun DownloadsScreen(store: BrowserStore, onBack: () -> Unit, onSwitch: (Overlay) -> Unit) {
    val version = store.downloadsVersion
    val downloads = remember(version) { store.downloadList.list() }
    val finishedCount = downloads.count { it.state != MobileDownloadState.RUNNING }
    val overlays = rememberLibraryOverlays()
    val clearLabel = stringResource(R.string.library_downloads_clear_finished)
    val clearTitle = stringResource(R.string.library_downloads_clear_title)
    val clearMessage = pluralStringResource(R.plurals.library_downloads_clear_message, finishedCount, finishedCount)

    LibraryPage(
        section = Overlay.Downloads,
        title = stringResource(R.string.library_downloads_title),
        onSwitch = onSwitch,
        onClose = onBack,
        overlays = overlays,
        actions = {
            HeaderButton("trash", clearLabel, enabled = finishedCount > 0) {
                overlays.confirm(clearTitle, clearMessage, clearLabel) { store.clearFinishedDownloads() }
            }
        },
    ) {
        if (downloads.isEmpty()) {
            LibraryEmpty(
                "download",
                stringResource(R.string.library_downloads_empty_title),
                stringResource(R.string.library_downloads_empty_message),
            )
        } else {
            LazyColumn(Modifier.weight(1f).fillMaxWidth(), contentPadding = listPadding()) {
                items(downloads, key = { it.id }) { download ->
                    val deletedMessage = stringResource(R.string.library_download_deleted, download.fileName)
                    DownloadRow(
                        download = download,
                        onOpen = { store.openDownload(download.id) },
                        onCancel = { store.cancelDownload(download.id) },
                        onDelete = {
                            store.deleteDownload(download.id)
                            overlays.showToast(deletedMessage)
                        },
                    )
                }
            }
        }
    }
}

@Composable
private fun DownloadRow(download: MobileDownload, onOpen: () -> Unit, onCancel: () -> Unit, onDelete: () -> Unit) {
    val done = download.state == MobileDownloadState.DONE
    val running = download.state == MobileDownloadState.RUNNING
    val host = displayHost(download.address).ifEmpty { download.address }
    SwipeRow(identity = download.id, onThrown = onDelete, enabled = !running) {
        LibraryRow(
            onClick = if (done) onOpen else null,
            lead = { RowTile("file") },
            endPadding = 6.dp,
            trailing = {
                if (running) {
                    RowButton("x", stringResource(R.string.library_download_cancel), onCancel)
                } else {
                    if (done) SidIcon("check", tint = sid.muted)
                    RowMenu(stringResource(R.string.library_options_for, download.fileName)) { close ->
                        if (done) {
                            PopItem("ext", stringResource(R.string.common_open), onClick = {
                                close()
                                onOpen()
                            })
                        }
                        PopItem("trash", stringResource(R.string.common_delete), danger = true, onClick = {
                            close()
                            onDelete()
                        })
                    }
                }
            },
        ) {
            RowTitle(download.fileName, lines = 2)
            RowSub(host)
            RowSub(statusText(download))
            if (running) ProgressBar(download)
        }
    }
}

/** How much of the bar the moving piece covers when the total is not known. */
private const val SEGMENT = 0.4f

/** The bar under a running download (the design's `.pbar`): known total, a bar that fills; unknown, one that moves. */
@Composable
private fun ProgressBar(download: MobileDownload) {
    val total = download.total
    Box(Modifier.padding(top = 6.dp).fillMaxWidth().height(4.dp).clip(RoundedCornerShape(2.dp)).background(sid.wash)) {
        if (total != null && total > 0uL) {
            val fraction = (download.bytes.toLong().toFloat() / total.toLong().toFloat()).coerceIn(0f, 1f)
            val filled by animateFloatAsState(fraction, tween(200, easing = LinearEasing), label = "download fill")
            Box(Modifier.fillMaxHeight().fillMaxWidth(filled).clip(RoundedCornerShape(2.dp)).background(sid.brand))
        } else {
            val slide by rememberInfiniteTransition(label = "download wait").animateFloat(
                initialValue = -SEGMENT,
                targetValue = 1f,
                animationSpec = infiniteRepeatable(tween(1200, easing = LinearEasing), RepeatMode.Restart),
                label = "slide",
            )
            Box(
                Modifier
                    .fillMaxHeight()
                    .fillMaxWidth(SEGMENT)
                    .graphicsLayer { translationX = slide * size.width / SEGMENT }
                    .clip(RoundedCornerShape(2.dp))
                    .background(sid.brand),
            )
        }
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
