package org.sid.browser

import android.content.Context
import android.view.ViewGroup
import android.webkit.WebView
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import uniffi.sid_mobile.MobileBookmark
import uniffi.sid_mobile.MobileBrowser
import uniffi.sid_mobile.MobileLibrary
import uniffi.sid_mobile.MobileTab
import uniffi.sid_mobile.MobileVisit
import uniffi.sid_mobile.addressForInput
import uniffi.sid_mobile.allowedPageAddress

internal class BrowserStore(private val context: Context) {
    private val preferences = context.getSharedPreferences("sid", Context.MODE_PRIVATE)
    private val model = MobileBrowser(preferences.getString("session", "") ?: "")
    private val library = MobileLibrary(context.filesDir.resolve("library.json").path)
    private val pages = mutableMapOf<ULong, WebView>()
    var state by mutableStateOf(model.state())
        private set
    var bookmarks: List<MobileBookmark> by mutableStateOf(library.bookmarks())
        private set
    var history: List<MobileVisit> by mutableStateOf(library.history())
        private set

    /** Whether the active page is bookmarked. Recomposition follows the state and bookmark updates. */
    val isBookmarked: Boolean
        get() = state.active?.let { library.isBookmarked(it.address) } ?: false

    fun page(tab: MobileTab): WebView = pages[tab.id] ?: createPage(context, tab.id, ::onPageChanged, ::onPageFinished)
        .also { page ->
            pages[tab.id] = page
            page.loadUrl(tab.address)
        }

    fun open(address: String = "") {
        model.open(address)
        refresh()
    }

    fun select(tab: MobileTab) {
        model.select(tab.id)
        refresh()
    }

    fun close(tab: MobileTab) {
        pages.remove(tab.id)?.let(::destroy)
        model.close(tab.id)
        refresh()
    }

    fun navigate(address: String) {
        state.active?.let { page(it).loadUrl(addressForInput(address)) }
    }

    fun back() { current()?.goBack() }
    fun forward() { current()?.goForward() }

    fun reload() {
        val page = current() ?: return
        if (state.active?.loading == true) page.stopLoading() else page.reload()
    }

    fun toggleBookmark() {
        val tab = state.active ?: return
        if (library.toggleBookmark(tab.title, tab.address)) refreshLibrary()
    }

    fun removeBookmark(bookmark: MobileBookmark) {
        if (library.toggleBookmark(bookmark.title, bookmark.address)) refreshLibrary()
    }

    fun removeVisit(visit: MobileVisit) {
        if (library.removeVisit(visit.address)) refreshLibrary()
    }

    fun clearHistory() {
        library.clearHistory()
        refreshLibrary()
    }

    fun dispose() {
        val openPages = pages.values.toList()
        pages.clear()
        openPages.forEach(::destroy)
        model.destroy()
        library.destroy()
    }

    private fun current(): WebView? = state.active?.let { pages[it.id] }

    private fun destroy(page: WebView) {
        page.stopLoading()
        (page.parent as? ViewGroup)?.removeView(page)
        page.destroy()
    }

    private fun onPageChanged(id: ULong, page: WebView, loading: Boolean) {
        if (pages[id] !== page) return
        model.committed(
            id, page.url ?: "about:blank", page.title.orEmpty(),
            loading, page.canGoBack(), page.canGoForward()
        )
        refresh()
    }

    /** Records a visit once a real web page has finished loading. */
    private fun onPageFinished(id: ULong, page: WebView) {
        if (pages[id] !== page) return
        val address = page.url ?: return
        if (allowedPageAddress(address) && library.recordVisit(page.title.orEmpty(), address)) refreshLibrary()
    }

    private fun refresh() {
        state = model.state()
        preferences.edit().putString("session", model.session()).apply()
    }

    private fun refreshLibrary() {
        bookmarks = library.bookmarks()
        history = library.history()
    }
}
