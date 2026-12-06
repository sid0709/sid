package org.sid.browser.ui.library

import android.content.Context
import android.net.Uri
import android.provider.OpenableColumns
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.res.stringResource
import java.io.ByteArrayOutputStream
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import org.sid.browser.BrowserStore
import org.sid.browser.R

/** The two ways bookmarks leave and enter: a bookmarks HTML file the person picks or creates. */
internal class BookmarkTransfer(val importFile: () -> Unit, val exportFile: () -> Unit)

/** The biggest bookmarks file read here. The bridge's own limit is larger; a phone should not need it. */
private const val LARGEST_FILE_BYTES = 8 * 1024 * 1024

/**
 * Sets up the Storage Access Framework pickers. [showMessage] tells the person what happened
 * (it is called on the main thread).
 */
@Composable
internal fun rememberBookmarkTransfer(store: BrowserStore, showMessage: (String) -> Unit): BookmarkTransfer {
    val context = LocalContext.current
    val scope = rememberCoroutineScope()
    val fileName = stringResource(R.string.library_export_file_name)
    val importLauncher = rememberLauncherForActivityResult(ActivityResultContracts.OpenDocument()) { uri: Uri? ->
        if (uri != null) scope.launch { runImport(context, store, uri, showMessage) }
    }
    val exportLauncher = rememberLauncherForActivityResult(ActivityResultContracts.CreateDocument("text/html")) { uri: Uri? ->
        if (uri != null) scope.launch { runExport(context, store, uri, showMessage) }
    }
    return remember(importLauncher, exportLauncher, fileName) {
        BookmarkTransfer(
            importFile = { importLauncher.launch(arrayOf("text/html")) },
            exportFile = { exportLauncher.launch(fileName) },
        )
    }
}

private suspend fun runImport(context: Context, store: BrowserStore, uri: Uri, showMessage: (String) -> Unit) {
    val fallbackSource = context.getString(R.string.library_import_source)
    val outcome = withContext(Dispatchers.IO) {
        val html = readLimited(context, uri) ?: return@withContext null
        val source = displayName(context, uri)
            ?.substringBeforeLast('.')
            ?.trim()
            .orEmpty()
            .ifEmpty { fallbackSource }
        store.library.importBookmarksHtml(html, source)
    }
    if (outcome == null) {
        showMessage(context.getString(R.string.library_import_failed))
        return
    }
    if (outcome.found == 0u) {
        showMessage(context.getString(R.string.library_import_not_bookmarks))
        return
    }
    val found = outcome.found.toInt()
    val added = outcome.added.toInt()
    if (added > 0) {
        store.libraryChanged()
        showMessage(context.resources.getQuantityString(R.plurals.library_import_done, found, added, found))
    } else {
        showMessage(context.resources.getQuantityString(R.plurals.library_import_nothing_new, found, found))
    }
}

private suspend fun runExport(context: Context, store: BrowserStore, uri: Uri, showMessage: (String) -> Unit) {
    val saved = withContext(Dispatchers.IO) {
        try {
            val html = store.library.exportBookmarksHtml()
            val stream = context.contentResolver.openOutputStream(uri, "wt")
            if (stream == null) {
                false
            } else {
                stream.use { output ->
                    output.write(html.toByteArray(Charsets.UTF_8))
                    true
                }
            }
        } catch (ignored: Exception) {
            false
        }
    }
    showMessage(context.getString(if (saved) R.string.library_export_done else R.string.library_export_failed))
}

/** The file's text, or null when it cannot be read or is bigger than [LARGEST_FILE_BYTES]. */
private fun readLimited(context: Context, uri: Uri): String? {
    return try {
        val input = context.contentResolver.openInputStream(uri) ?: return null
        input.use { stream ->
            val bytes = ByteArrayOutputStream()
            val buffer = ByteArray(16 * 1024)
            var total = 0
            while (true) {
                val read = stream.read(buffer)
                if (read < 0) break
                total += read
                if (total > LARGEST_FILE_BYTES) return null
                bytes.write(buffer, 0, read)
            }
            String(bytes.toByteArray(), Charsets.UTF_8)
        }
    } catch (ignored: Exception) {
        null
    }
}

/** The file's name as the provider shows it, when it says. */
private fun displayName(context: Context, uri: Uri): String? {
    return try {
        context.contentResolver.query(uri, arrayOf(OpenableColumns.DISPLAY_NAME), null, null, null)?.use { cursor ->
            if (cursor.moveToFirst()) cursor.getString(0) else null
        }
    } catch (ignored: Exception) {
        null
    }
}
