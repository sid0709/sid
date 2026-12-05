package org.sid.browser

import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.ModalBottomSheet
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import java.text.DateFormat
import java.util.Date
import uniffi.sid_mobile.MobileBookmark
import uniffi.sid_mobile.MobileVisit

internal enum class LibrarySection { Bookmarks, History }

@OptIn(ExperimentalMaterial3Api::class)
@Composable
internal fun LibrarySheet(
    browser: BrowserStore,
    section: LibrarySection,
    onOpen: (String) -> Unit,
    onDismiss: () -> Unit,
) {
    ModalBottomSheet(onDismissRequest = onDismiss) {
        when (section) {
            LibrarySection.Bookmarks -> BookmarkList(browser, onOpen)
            LibrarySection.History -> HistoryList(browser, onOpen)
        }
    }
}

@Composable
private fun BookmarkList(browser: BrowserStore, onOpen: (String) -> Unit) {
    val bookmarks = browser.bookmarks
    Column(Modifier.fillMaxWidth().padding(bottom = 24.dp)) {
        SheetHeader(title = "Bookmarks")
        if (bookmarks.isEmpty()) EmptyNote("No bookmarks yet. Tap ☆ in the address bar to save a page.")
        LazyColumn(Modifier.heightIn(max = 520.dp)) {
            items(bookmarks, key = { it.address }) { bookmark ->
                LibraryRow(
                    title = bookmark.title.ifEmpty { bookmark.address },
                    detail = bookmark.folder?.let { "$it · ${bookmark.address}" } ?: bookmark.address,
                    onOpen = { onOpen(bookmark.address) },
                    onRemove = { browser.removeBookmark(bookmark) },
                )
            }
        }
    }
}

@Composable
private fun HistoryList(browser: BrowserStore, onOpen: (String) -> Unit) {
    val history = browser.history
    Column(Modifier.fillMaxWidth().padding(bottom = 24.dp)) {
        SheetHeader(title = "History") {
            TextButton(onClick = browser::clearHistory, enabled = history.isNotEmpty()) { Text("Clear") }
        }
        if (history.isEmpty()) EmptyNote("Pages you finish loading appear here.")
        LazyColumn(Modifier.heightIn(max = 520.dp)) {
            items(history, key = { it.address }) { visit ->
                LibraryRow(
                    title = visit.title.ifEmpty { visit.address },
                    detail = visit.visitedAt?.let { "${timeText(it)} · ${visit.address}" } ?: visit.address,
                    onOpen = { onOpen(visit.address) },
                    onRemove = { browser.removeVisit(visit) },
                )
            }
        }
    }
}

@Composable
private fun SheetHeader(title: String, trailing: @Composable () -> Unit = {}) {
    Row(Modifier.fillMaxWidth().padding(horizontal = 16.dp, vertical = 8.dp), verticalAlignment = Alignment.CenterVertically) {
        Text(title, style = MaterialTheme.typography.titleLarge, modifier = Modifier.weight(1f))
        trailing()
    }
}

@Composable
private fun EmptyNote(text: String) {
    Text(text, style = MaterialTheme.typography.bodyMedium, modifier = Modifier.padding(horizontal = 16.dp, vertical = 12.dp))
}

@Composable
private fun LibraryRow(title: String, detail: String, onOpen: () -> Unit, onRemove: () -> Unit) {
    Row(
        Modifier.fillMaxWidth().clickable(onClick = onOpen).padding(start = 16.dp, end = 8.dp, top = 8.dp, bottom = 8.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Column(Modifier.weight(1f)) {
            Text(title, style = MaterialTheme.typography.bodyLarge, maxLines = 1, overflow = TextOverflow.Ellipsis)
            Text(detail, style = MaterialTheme.typography.bodySmall, maxLines = 1, overflow = TextOverflow.Ellipsis)
        }
        TextButton(onClick = onRemove) { Text("Remove") }
    }
}

private fun timeText(seconds: ULong): String =
    DateFormat.getDateTimeInstance(DateFormat.MEDIUM, DateFormat.SHORT).format(Date(seconds.toLong() * 1000))
