package org.sid.browser.ui

import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.Bookmark
import androidx.compose.material.icons.filled.ContentCopy
import androidx.compose.material.icons.filled.History
import androidx.compose.material.icons.filled.Language
import androidx.compose.material.icons.filled.Search
import androidx.compose.material.icons.filled.Tab
import androidx.compose.material3.Icon
import androidx.compose.material3.ListItem
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.text.style.TextOverflow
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
    val answers: List<SuggestionRow.Answer>,
    val pages: List<SuggestionRow.Page>,
    val tabs: List<SuggestionRow.Tab>,
)

private fun localRows(store: BrowserStore, text: String, privateMode: Boolean): LocalRows {
    val query = text.trim()
    if (query.isEmpty()) return LocalRows(false, emptyList(), emptyList(), emptyList())
    val address = store.library.addressFor(query, privateMode)
    val endpoint = searchEngines().firstOrNull { engine -> engine.key == store.settings.searchEngine }?.endpoint
    // Text that turned into the engine's search address is a search; anything else is an address.
    val opens = endpoint == null || !address.startsWith("$endpoint?q=")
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
    return LocalRows(opens, answers, pages, tabs)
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
        )
    }
}

/** The list itself. Each callback gets what its row stands for. */
@Composable
internal fun SuggestionList(
    rows: List<SuggestionRow>,
    onTyped: (String) -> Unit,
    onPage: (String) -> Unit,
    onTab: (ULong) -> Unit,
    onSearch: (String) -> Unit,
    onAnswer: (String) -> Unit,
    modifier: Modifier = Modifier,
) {
    Surface(modifier.fillMaxSize()) {
        LazyColumn(Modifier.fillMaxSize()) {
            itemsIndexed(rows, key = { index, _ -> index }) { _, row ->
                when (row) {
                    is SuggestionRow.Typed -> ListItem(
                        headlineContent = {
                            Text(
                                stringResource(
                                    if (row.opensAddress) R.string.address_open_typed else R.string.address_search_typed,
                                    row.text,
                                ),
                                maxLines = 1,
                                overflow = TextOverflow.Ellipsis,
                            )
                        },
                        leadingContent = {
                            Icon(if (row.opensAddress) Icons.Filled.Language else Icons.Filled.Search, contentDescription = null)
                        },
                        modifier = Modifier.clickable(role = Role.Button) { onTyped(row.text) },
                    )
                    is SuggestionRow.Answer -> ListItem(
                        headlineContent = { Text(row.sum, maxLines = 1, overflow = TextOverflow.Ellipsis) },
                        supportingContent = { Text(stringResource(R.string.address_copy_answer)) },
                        leadingContent = { Icon(Icons.Filled.ContentCopy, contentDescription = null) },
                        modifier = Modifier.clickable(role = Role.Button) { onAnswer(row.result) },
                    )
                    is SuggestionRow.Page -> ListItem(
                        headlineContent = { Text(row.title, maxLines = 1, overflow = TextOverflow.Ellipsis) },
                        supportingContent = { Text(row.host, maxLines = 1, overflow = TextOverflow.Ellipsis) },
                        leadingContent = {
                            Icon(
                                if (row.bookmark) Icons.Filled.Bookmark else Icons.Filled.History,
                                contentDescription = stringResource(
                                    if (row.bookmark) R.string.address_kind_bookmark else R.string.address_kind_history,
                                ),
                            )
                        },
                        modifier = Modifier.clickable(role = Role.Button) { onPage(row.address) },
                    )
                    is SuggestionRow.Tab -> ListItem(
                        headlineContent = { Text(row.title, maxLines = 1, overflow = TextOverflow.Ellipsis) },
                        supportingContent = { Text(stringResource(R.string.address_switch_to_tab, row.host)) },
                        leadingContent = { Icon(Icons.Filled.Tab, contentDescription = null) },
                        modifier = Modifier.clickable(role = Role.Button) { onTab(row.id) },
                    )
                    is SuggestionRow.Search -> ListItem(
                        headlineContent = { Text(row.text, maxLines = 1, overflow = TextOverflow.Ellipsis) },
                        leadingContent = { Icon(Icons.Filled.Search, contentDescription = null) },
                        modifier = Modifier.clickable(role = Role.Button) { onSearch(row.text) },
                    )
                }
            }
        }
    }
}
