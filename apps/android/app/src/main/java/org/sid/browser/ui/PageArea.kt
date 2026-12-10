package org.sid.browser.ui

import android.view.ViewGroup
import android.webkit.WebView
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.runtime.Composable
import androidx.compose.runtime.key
import androidx.compose.runtime.remember
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.toArgb
import androidx.compose.ui.viewinterop.AndroidView
import org.sid.browser.BrowserStore
import org.sid.browser.PageFactory
import uniffi.sid_mobile.MobileTab

/** The page: the new tab page, or the tab's web view (kept alive; only attached while shown). */
@Composable
internal fun PageArea(
    store: BrowserStore,
    tab: MobileTab?,
    onSearch: () -> Unit,
    onOverlay: (Overlay) -> Unit,
    chrome: ChromeState,
    prefs: ChromePrefs,
) {
    if (tab == null) {
        Box(Modifier.fillMaxSize())
        return
    }
    if (tab.isStartPage && !tab.loading) {
        StartPage(store, tab.`private`, prefs, onSearch, onOverlay, Modifier.fillMaxSize())
        return
    }
    val page = store.pages[tab.id]
    if (page == null) {
        Box(Modifier.fillMaxSize())
        return
    }
    // The pull-to-refresh circle is a view of its own: it takes the colours of the look in force from here.
    val disc = sid.card.toArgb()
    val arc = sid.accent.toArgb()
    key(tab.id, store.pageGeneration[tab.id] ?: 0) {
        AndroidView(
            factory = { _ ->
                (page.container.parent as? ViewGroup)?.removeView(page.container)
                page.container
            },
            modifier = Modifier.fillMaxSize(),
            update = { _ ->
                PageFactory.styleRefresh(page.container, disc, arc)
                val density = page.webView.resources.displayMetrics.density
                page.webView.setOnScrollChangeListener { view, _, y, _, previousY ->
                    if (prefs.hideOnScroll) {
                        val content = ((view as WebView).contentHeight * density).toInt()
                        chrome.scrolled(y, previousY, view.height, content, density)
                    }
                }
            },
        )
    }
}

/**
 * The new tab page with what the store knows: the most visited sites (seven, and the bookmarks make the eighth tile),
 * the first four saved pages and what the blocker did. A private tab has none of that.
 */
@Composable
internal fun StartPage(
    store: BrowserStore,
    privateMode: Boolean,
    prefs: ChromePrefs,
    onSearch: () -> Unit,
    onOverlay: (Overlay) -> Unit,
    modifier: Modifier = Modifier,
) {
    val sites = remember(store.libraryVersion, privateMode) {
        if (privateMode) emptyList() else store.library.topSites(7u)
    }
    val reading = remember(store.libraryVersion, privateMode) {
        if (privateMode) emptyList() else store.library.readingList().take(4)
    }
    NewTabPage(
        sites = sites,
        readingList = reading,
        blocked = store.host.blockedThisSession,
        privateMode = privateMode,
        tipHidden = prefs.gestureTipHidden,
        onHideTip = { prefs.hideGestureTip() },
        onSearch = onSearch,
        onOpenSite = { site -> store.openInActive(site.address) },
        onRemoveSite = { site ->
            if (!store.library.removeShortcut(site.address)) store.library.removeVisit(site.address)
            store.libraryChanged()
        },
        onOpenBookmarks = { onOverlay(Overlay.Bookmarks) },
        onOpenReadingList = { onOverlay(Overlay.ReadingList) },
        modifier = modifier,
    )
}
