package org.sid.browser.ui.library

import androidx.activity.compose.BackHandler
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.DeleteSweep
import androidx.compose.material.icons.filled.Search
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.DropdownMenuItem
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.ListItem
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.SnackbarHostState
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import java.text.DateFormat
import java.util.Calendar
import java.util.Date
import java.util.TimeZone
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch
import org.sid.browser.BrowserStore
import org.sid.browser.R
import uniffi.sid_mobile.MobileVisit
import uniffi.sid_mobile.displayHost

/** Rows fetched from the bridge at a time: the history holds up to 10,000 visits. */
private const val PAGE = 50

/** How long typing pauses before the search runs. */
private const val SEARCH_DELAY_MS = 150L

private const val DAY_MILLIS = 24L * 60L * 60L * 1000L

/** A row of the list: a day's heading, or a visit. */
private sealed interface HistoryRow {
    val key: String

    class Day(override val key: String, val label: String) : HistoryRow

    class Visit(override val key: String, val visit: MobileVisit, val time: String) : HistoryRow
}

/** How much history "Clear history" forgets. */
private enum class ClearRange { Hour, Today, All }

/** The pages visited, newest first, grouped by day, with a search and a way to clear them. */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
internal fun HistoryScreen(
    store: BrowserStore,
    onBack: () -> Unit,
    onOpen: (String) -> Unit,
    onOpenInNewTab: (String, Boolean) -> Unit,
) {
    val library = store.library
    val version = store.libraryVersion
    val scope = rememberCoroutineScope()
    val snackbar = remember { SnackbarHostState() }
    val showMessage: (String) -> Unit = { text -> scope.launch { snackbar.showSnackbar(text) } }
    val earlier = stringResource(R.string.library_history_earlier)
    val clearedMessage = stringResource(R.string.library_history_cleared)

    var searching by remember { mutableStateOf(false) }
    var query by remember { mutableStateOf("") }
    var visits by remember { mutableStateOf(emptyList<MobileVisit>()) }
    var hasMore by remember { mutableStateOf(false) }
    // The query the rows on screen answer; null until the first load is done.
    var loadedQuery by remember { mutableStateOf<String?>(null) }
    var clearing by remember { mutableStateOf(false) }

    // Starts again from the newest visit when the words or the library change, keeping as many rows as were loaded.
    LaunchedEffect(version, query) {
        if (query.isNotEmpty()) delay(SEARCH_DELAY_MS)
        val keep = if (loadedQuery == query) maxOf(PAGE, visits.size) else PAGE
        val loaded = library.history(query, 0u, keep.toUInt())
        visits = loaded
        hasMore = loaded.size >= keep
        loadedQuery = query
    }
    BackHandler(enabled = searching) {
        searching = false
        query = ""
    }

    val rows = remember(visits, earlier) { groupByDay(visits, earlier) }

    LibraryScaffold(
        title = {
            if (searching) {
                LibrarySearchField(query, { query = it }, stringResource(R.string.library_history_search))
            } else {
                Text(stringResource(R.string.library_history_title), maxLines = 1, overflow = TextOverflow.Ellipsis)
            }
        },
        onBack = {
            if (searching) {
                searching = false
                query = ""
            } else {
                onBack()
            }
        },
        snackbar = snackbar,
        actions = {
            if (!searching) {
                IconButton(onClick = { searching = true }) {
                    Icon(Icons.Filled.Search, contentDescription = stringResource(R.string.common_search))
                }
                IconButton(onClick = { clearing = true }) {
                    Icon(Icons.Filled.DeleteSweep, contentDescription = stringResource(R.string.library_history_clear))
                }
            }
        },
    ) { padding ->
        LibraryBody(padding) {
            if (rows.isEmpty()) {
                if (loadedQuery == query) {
                    if (query.isBlank()) {
                        LibraryEmpty(
                            stringResource(R.string.library_history_empty_title),
                            stringResource(R.string.library_history_empty_message),
                        )
                    } else {
                        LibraryEmpty(stringResource(R.string.library_history_no_results), null)
                    }
                }
            } else {
                LazyColumn(Modifier.weight(1f).fillMaxWidth()) {
                    items(rows, key = { it.key }) { row ->
                        when (row) {
                            is HistoryRow.Day -> DayHeading(row.label)
                            is HistoryRow.Visit -> VisitRow(
                                store = store,
                                visit = row.visit,
                                time = row.time,
                                onOpen = { onOpen(row.visit.address) },
                                onOpenInNewTab = onOpenInNewTab,
                                onDelete = {
                                    if (library.removeVisit(row.visit.address)) store.libraryChanged()
                                },
                                onMessage = showMessage,
                            )
                        }
                    }
                    if (hasMore) {
                        item(key = "more") {
                            // Shown only at the end of the list: reaching it loads the next page.
                            LaunchedEffect(visits.size, query) {
                                if (loadedQuery == query) {
                                    val next = library.history(query, visits.size.toUInt(), PAGE.toUInt())
                                    visits = visits + next
                                    hasMore = next.size >= PAGE
                                }
                            }
                            Box(Modifier.fillMaxWidth().padding(16.dp), contentAlignment = Alignment.Center) {
                                CircularProgressIndicator()
                            }
                        }
                    }
                }
            }
        }
    }

    if (clearing) {
        ClearHistoryDialog(
            onConfirm = { range ->
                clearing = false
                library.clearHistory(sinceSeconds(range))
                store.libraryChanged()
                showMessage(clearedMessage)
            },
            onDismiss = { clearing = false },
        )
    }
}

@Composable
private fun DayHeading(label: String) {
    Text(
        label,
        Modifier
            .fillMaxWidth()
            .padding(start = 16.dp, end = 16.dp, top = 16.dp, bottom = 4.dp)
            .semantics { heading() },
        style = MaterialTheme.typography.titleSmall,
        color = MaterialTheme.colorScheme.primary,
    )
}

@Composable
private fun VisitRow(
    store: BrowserStore,
    visit: MobileVisit,
    time: String,
    onOpen: () -> Unit,
    onOpenInNewTab: (String, Boolean) -> Unit,
    onDelete: () -> Unit,
    onMessage: (String) -> Unit,
) {
    val title = visit.title.ifEmpty { visit.address }
    val host = displayHost(visit.address).ifEmpty { visit.address }
    ListItem(
        headlineContent = { Text(title, maxLines = 1, overflow = TextOverflow.Ellipsis) },
        supportingContent = {
            Text(
                if (time.isEmpty()) host else stringResource(R.string.library_history_detail, host, time),
                maxLines = 1,
                overflow = TextOverflow.Ellipsis,
            )
        },
        trailingContent = {
            RowMenu(stringResource(R.string.library_options_for, title)) { close ->
                PageMenuItems(store, title, visit.address, close, onOpenInNewTab, onMessage)
                DropdownMenuItem(
                    text = { Text(stringResource(R.string.common_delete)) },
                    onClick = {
                        close()
                        onDelete()
                    },
                )
            }
        },
        modifier = Modifier.clickable(onClick = onOpen),
    )
}

/** Last hour, today or all of it: one choice, then Clear. */
@Composable
private fun ClearHistoryDialog(onConfirm: (ClearRange) -> Unit, onDismiss: () -> Unit) {
    var range by remember { mutableStateOf(ClearRange.Hour) }
    AlertDialog(
        onDismissRequest = onDismiss,
        title = { Text(stringResource(R.string.library_history_clear)) },
        text = {
            Column {
                Text(stringResource(R.string.library_history_clear_message), style = MaterialTheme.typography.bodyMedium)
                Spacer(Modifier.height(8.dp))
                ClearRange.entries.forEach { option ->
                    LibraryRadioRow(stringResource(rangeLabel(option)), range == option) { range = option }
                }
            }
        },
        confirmButton = {
            TextButton(onClick = { onConfirm(range) }) { Text(stringResource(R.string.common_clear)) }
        },
        dismissButton = {
            TextButton(onClick = onDismiss) { Text(stringResource(R.string.common_cancel)) }
        },
    )
}

private fun rangeLabel(range: ClearRange): Int = when (range) {
    ClearRange.Hour -> R.string.library_history_clear_hour
    ClearRange.Today -> R.string.library_history_clear_today
    ClearRange.All -> R.string.library_history_clear_all
}

/** Seconds since the Unix epoch to forget history since, or null for all of it. */
private fun sinceSeconds(range: ClearRange): ULong? = when (range) {
    ClearRange.Hour -> (System.currentTimeMillis() / 1000L - 3600L).coerceAtLeast(0L).toULong()
    ClearRange.Today -> {
        val midnight = Calendar.getInstance().apply {
            set(Calendar.HOUR_OF_DAY, 0)
            set(Calendar.MINUTE, 0)
            set(Calendar.SECOND, 0)
            set(Calendar.MILLISECOND, 0)
        }
        (midnight.timeInMillis / 1000L).coerceAtLeast(0L).toULong()
    }
    ClearRange.All -> null
}

/** Puts a heading before the first visit of each day (local time); visits without a time come under [earlier]. */
private fun groupByDay(visits: List<MobileVisit>, earlier: String): List<HistoryRow> {
    val dayFormat = DateFormat.getDateInstance(DateFormat.FULL)
    val timeFormat = DateFormat.getTimeInstance(DateFormat.SHORT)
    val zone = TimeZone.getDefault()
    val rows = ArrayList<HistoryRow>(visits.size + 8)
    var lastDay = Long.MIN_VALUE
    visits.forEachIndexed { index, visit ->
        val seconds = visit.visitedAt
        val day: Long
        val label: String
        val time: String
        if (seconds == null) {
            day = Long.MIN_VALUE + 1L
            label = earlier
            time = ""
        } else {
            val millis = seconds.toLong() * 1000L
            day = (millis + zone.getOffset(millis)) / DAY_MILLIS
            label = dayFormat.format(Date(millis))
            time = timeFormat.format(Date(millis))
        }
        if (day != lastDay) {
            rows.add(HistoryRow.Day("d$index", label))
            lastDay = day
        }
        rows.add(HistoryRow.Visit("v$index", visit, time))
    }
    return rows
}
