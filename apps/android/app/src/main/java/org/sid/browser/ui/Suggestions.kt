package org.sid.browser.ui

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalConfiguration
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.unit.dp
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.delay
import kotlinx.coroutines.withContext
import org.sid.browser.BrowserStore
import org.sid.browser.R
import org.sid.browser.SuggestionFetch
import org.sid.browser.SuggestionRow
import org.sid.browser.SuggestionRows
import uniffi.sid_mobile.MobileSuggestionKind
import uniffi.sid_mobile.displayHost
import uniffi.sid_mobile.parseSearchSuggestions
import uniffi.sid_mobile.searchEngines

private class LocalRows(
    val opensAddress: Boolean,
    val engineName: String,
    val answers: List<SuggestionRow.Answer>,
    val pages: List<SuggestionRow.Page>,
    val tabs: List<SuggestionRow.Tab>,
)

private fun localRows(store: BrowserStore, text: String, privateMode: Boolean): LocalRows {
    val query = text.trim()
    if (query.isEmpty()) return LocalRows(false, "", emptyList(), emptyList(), emptyList())
    val address = store.library.addressFor(query, privateMode)
    val engine = searchEngines().firstOrNull { candidate -> candidate.key == store.settings.searchEngine }
    // Text that turned into the engine's search address is a search; anything else is an address.
    val opens = engine == null || !address.startsWith("${engine.endpoint}?q=")
    val answers = ArrayList<SuggestionRow.Answer>()
    val pages = ArrayList<SuggestionRow.Page>()
    for (suggestion in store.library.suggest(query)) {
        if (suggestion.kind == MobileSuggestionKind.ANSWER) {
            answers.add(SuggestionRow.Answer(suggestion.title, suggestion.address))
        } else {
            pages.add(
                SuggestionRow.Page(
                    suggestion.title,
                    suggestion.detail,
                    suggestion.address,
                    suggestion.kind == MobileSuggestionKind.BOOKMARK,
                ),
            )
        }
    }
    val tabs = store.browser.tabMatches(query, 3u).map { tab ->
        val host = displayHost(tab.address)
        SuggestionRow.Tab(tab.id, tab.title.ifEmpty { host.ifEmpty { tab.address } }, host)
    }
    return LocalRows(opens, engine?.name.orEmpty(), answers, pages, tabs)
}

/**
 * The rows under the address bar for the text typed: what is known at once, then the search engine's
 * suggestions when they arrive (after 250 ms of no typing, and never in a private tab).
 */
@Composable
internal fun rememberSuggestionRows(store: BrowserStore, text: String): List<SuggestionRow> {
    val privateMode = store.state.privateMode
    val local = remember(text, privateMode, store.libraryVersion, store.settingsVersion, store.state) {
        localRows(store, text, privateMode)
    }
    var engine by remember(text, privateMode) { mutableStateOf(emptyList<String>()) }
    LaunchedEffect(text, privateMode, store.settingsVersion) {
        val query = text.trim()
        if (query.isEmpty()) return@LaunchedEffect
        delay(250)
        val address = store.library.searchSuggestionUrl(query, privateMode) ?: return@LaunchedEffect
        val body = withContext(Dispatchers.IO) { SuggestionFetch.get(address) } ?: return@LaunchedEffect
        engine = parseSearchSuggestions(body)
    }
    return remember(local, engine, text) {
        SuggestionRows.merge(
            typed = text,
            opensAddress = local.opensAddress,
            answers = local.answers,
            pages = local.pages,
            tabs = local.tabs,
            engine = engine,
            engineName = local.engineName,
        )
    }
}

/**
 * The list itself (`.omni-list`). Each callback gets what its row stands for. [onFill] puts a row's words into the address
 * field (the arrow at the end of a row); without it the rows have no arrow. With the bar at the foot of a phone the first
 * row stands next to the bar and the others go up from it.
 */
@Composable
internal fun SuggestionList(
    rows: List<SuggestionRow>,
    onTyped: (String) -> Unit,
    onPage: (String) -> Unit,
    onTab: (ULong) -> Unit,
    onSearch: (String) -> Unit,
    onAnswer: (String) -> Unit,
    modifier: Modifier = Modifier,
    onFill: ((String) -> Unit)? = null,
) {
    val prefs = ChromePrefs.of(LocalContext.current)
    val atBottom = LocalConfiguration.current.screenWidthDp < 600 && !prefs.barOnTop
    val query = (rows.firstOrNull() as? SuggestionRow.Typed)?.text.orEmpty()
    val fillWith: (String) -> (() -> Unit)? = { text -> onFill?.let { fill -> { fill(text) } } }
    LazyColumn(
        modifier.fillMaxSize().background(sid.bg),
        reverseLayout = atBottom,
        contentPadding = PaddingValues(vertical = if (atBottom) 6.dp else 4.dp),
    ) {
        itemsIndexed(rows, key = { index, _ -> index }) { index, row ->
            val best = index == 0
            when (row) {
                is SuggestionRow.Typed -> SuggestionLine(
                    icon = if (row.opensAddress) "globe" else "search",
                    title = row.text,
                    query = query,
                    sub = when {
                        row.opensAddress -> stringResource(R.string.common_open)
                        row.engineName.isEmpty() -> stringResource(R.string.common_search)
                        else -> stringResource(R.string.sheets_suggest_search_with, row.engineName)
                    },
                    best = best,
                    onClick = { onTyped(row.text) },
                    description = stringResource(
                        if (row.opensAddress) R.string.address_open_typed else R.string.address_search_typed,
                        row.text,
                    ),
                    onFill = fillWith(row.text),
                )
                is SuggestionRow.Answer -> AnswerCard(row) { onAnswer(row.result) }
                is SuggestionRow.Page -> SuggestionLine(
                    icon = if (row.bookmark) "bm" else "clock",
                    title = row.title,
                    query = query,
                    sub = stringResource(
                        R.string.sheets_suggest_kind_host,
                        stringResource(if (row.bookmark) R.string.address_kind_bookmark else R.string.address_kind_history),
                        row.host,
                    ),
                    best = best,
                    onClick = { onPage(row.address) },
                    onFill = fillWith(row.address),
                )
                is SuggestionRow.Tab -> SuggestionLine(
                    icon = "grid",
                    title = row.title,
                    query = query,
                    sub = stringResource(R.string.address_switch_to_tab, row.host),
                    best = best,
                    onClick = { onTab(row.id) },
                    accent = true,
                )
                is SuggestionRow.Search -> SuggestionLine(
                    icon = "search",
                    title = row.text,
                    query = query,
                    sub = null,
                    best = best,
                    onClick = { onSearch(row.text) },
                    onFill = fillWith(row.text),
                )
            }
        }
    }
}
