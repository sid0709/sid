package org.sid.browser.ui.library

import androidx.activity.compose.BackHandler
import androidx.compose.animation.core.LinearEasing
import androidx.compose.animation.core.RepeatMode
import androidx.compose.animation.core.animateFloat
import androidx.compose.animation.core.infiniteRepeatable
import androidx.compose.animation.core.rememberInfiniteTransition
import androidx.compose.animation.core.tween
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.unit.dp
import kotlinx.coroutines.delay
import org.sid.browser.BrowserStore
import org.sid.browser.R
import org.sid.browser.ui.Overlay
import org.sid.browser.ui.SidIcon
import org.sid.browser.ui.SiteFav
import org.sid.browser.ui.sid
import uniffi.sid_mobile.MobileVisit
import uniffi.sid_mobile.displayHost

/** Rows fetched from the bridge at a time: the history holds up to 10,000 visits. */
private const val PAGE = 50

/** How long typing pauses before the search runs. */
private const val SEARCH_DELAY_MS = 150L

/**
 * The pages visited, newest first, grouped by day, with a search and a way to clear them. A visit is thrown away by
 * pulling its row to the left, as in the design.
 */
@Composable
internal fun HistoryScreen(
    store: BrowserStore,
    onBack: () -> Unit,
    onOpen: (String) -> Unit,
    onOpenInNewTab: (String, Boolean) -> Unit,
    onSwitch: (Overlay) -> Unit,
) {
    val library = store.library
    val version = store.libraryVersion
    val overlays = rememberLibraryOverlays()
    val showMessage: (String) -> Unit = { text -> overlays.showToast(text) }
    val today = stringResource(R.string.library_history_today)
    val yesterday = stringResource(R.string.library_history_yesterday)
    val earlier = stringResource(R.string.library_history_earlier)
    val clearTitle = stringResource(R.string.library_history_clear)
    val clearMessage = stringResource(R.string.library_history_clear_message)
    val clearedMessage = stringResource(R.string.library_history_cleared)
    val rangeLabels = ClearRange.entries.map { stringResource(it.label) }

    var query by remember { mutableStateOf("") }
    var visits by remember { mutableStateOf(emptyList<MobileVisit>()) }
    var hasMore by remember { mutableStateOf(false) }
    // The query the rows on screen answer; null until the first load is done.
    var loadedQuery by remember { mutableStateOf<String?>(null) }

    // Starts again from the newest visit when the words or the library change, keeping as many rows as were loaded.
    LaunchedEffect(version, query) {
        if (query.isNotEmpty()) delay(SEARCH_DELAY_MS)
        val keep = if (loadedQuery == query) maxOf(PAGE, visits.size) else PAGE
        val loaded = library.history(query, 0u, keep.toUInt())
        visits = loaded
        hasMore = loaded.size >= keep
        loadedQuery = query
    }
    BackHandler(enabled = query.isNotEmpty()) { query = "" }

    val rows = remember(visits, today, yesterday, earlier) { groupByDay(visits, DayLabels(today, yesterday, earlier)) }

    LibraryPage(
        section = Overlay.History,
        title = stringResource(R.string.library_history_title),
        onSwitch = onSwitch,
        onClose = onBack,
        overlays = overlays,
        actions = {
            HeaderButton("trash", clearTitle) {
                overlays.open(
                    LibrarySheet(clearTitle) { close ->
                        ClearHistoryBody(clearTitle, clearMessage, rangeLabels, close) { range ->
                            library.clearHistory(sinceSeconds(range))
                            store.libraryChanged()
                            showMessage(clearedMessage)
                        }
                    },
                )
            }
        },
        search = LibrarySearch(query, { query = it }, stringResource(R.string.library_history_search)),
    ) {
        if (rows.isEmpty()) {
            if (loadedQuery == query) {
                if (query.isBlank()) {
                    LibraryEmpty(
                        "clock",
                        stringResource(R.string.library_history_empty_title),
                        stringResource(R.string.library_history_empty_message),
                    )
                } else {
                    LibraryEmpty("search", stringResource(R.string.library_history_no_results), null)
                }
            }
        } else {
            LazyColumn(Modifier.weight(1f).fillMaxWidth(), contentPadding = listPadding()) {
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
                        LoadingMore()
                    }
                }
            }
        }
    }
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
    SwipeRow(identity = visit, onThrown = onDelete) {
        LibraryRow(
            onClick = onOpen,
            lead = { SiteFav(host) },
            endPadding = 6.dp,
            trailing = {
                if (time.isNotEmpty()) RowMeta(time)
                RowMenu(stringResource(R.string.library_options_for, title)) { close ->
                    PageMenuItems(store, title, visit.address, close, onOpenInNewTab, onMessage)
                    PopDivider()
                    PopItem("trash", stringResource(R.string.common_delete), danger = true, onClick = {
                        close()
                        onDelete()
                    })
                }
            },
        ) {
            RowTitle(title)
            RowSub(host)
        }
    }
}

/** Last hour, today or all of it: one choice, then Clear. [onClear] gets the choice once the sheet is on its way out. */
@Composable
private fun ClearHistoryBody(
    title: String,
    message: String,
    labels: List<String>,
    close: () -> Unit,
    onClear: (ClearRange) -> Unit,
) {
    var range by remember { mutableStateOf(ClearRange.Hour) }
    SheetHeading(title, message)
    ChoiceList(labels, ClearRange.entries.indexOf(range)) { range = ClearRange.entries[it] }
    SheetButtons(
        ok = stringResource(R.string.common_clear),
        danger = true,
        onOk = {
            close()
            onClear(range)
        },
        onCancel = close,
    )
}

/** What the end of the list shows while the next page comes: the reload icon, turning. */
@Composable
private fun LoadingMore() {
    val turn by rememberInfiniteTransition(label = "loading more").animateFloat(
        initialValue = 0f,
        targetValue = 360f,
        animationSpec = infiniteRepeatable(tween(800, easing = LinearEasing), RepeatMode.Restart),
        label = "turn",
    )
    Box(Modifier.fillMaxWidth().padding(16.dp), contentAlignment = Alignment.Center) {
        SidIcon("reload", Modifier.graphicsLayer { rotationZ = turn }, tint = sid.accent)
    }
}
