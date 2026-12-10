package org.sid.browser.ui

import androidx.activity.compose.BackHandler
import androidx.compose.animation.AnimatedVisibility
import androidx.compose.animation.core.tween
import androidx.compose.animation.slideInVertically
import androidx.compose.animation.slideOutVertically
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.material3.LocalContentColor
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.platform.LocalContext
import org.sid.browser.BrowserStore
import org.sid.browser.R
import org.sid.browser.agent.AgentDemoActivity
import org.sid.browser.ui.library.BookmarksScreen
import org.sid.browser.ui.library.DownloadsScreen
import org.sid.browser.ui.library.EASE
import org.sid.browser.ui.library.HistoryScreen
import org.sid.browser.ui.library.ReadingListScreen
import org.sid.browser.ui.library.rememberHeld
import org.sid.browser.ui.settings.RemoteTabsScreen
import org.sid.browser.ui.settings.SettingsScreen
import uniffi.sid_mobile.isWebPage

/** How long a full-screen page takes to rise from the bottom or sink back (the design's `.lib` transition). */
private const val RISE_MS = 440

/** A full-screen page waits this many heights below the screen (the design's `translateY(104%)`). */
private const val WAITING_AT = 1.04f

/**
 * The screens drawn over the browser. The library, the settings and the other pages rise from the bottom over the page
 * and sink back when they close; each gets a back handler of its own, composed before the screen so that a screen's own
 * handler (a folder up, a section back) wins over it. The library's tab bar changes the list that is shown without
 * leaving the library.
 */
@Composable
internal fun OverlayHost(
    store: BrowserStore,
    overlay: Overlay,
    onClose: () -> Unit,
    onOpen: (address: String) -> Unit,
) {
    val openInNewTab: (String, Boolean) -> Unit = { address, isPrivate ->
        store.openTab(address, inPrivate = isPrivate, background = true)
        store.toast(if (isPrivate) R.string.browser_opened_private_tab else R.string.browser_opened_new_tab)
    }
    if (overlay == Overlay.Tabs) TabsOverlay(store, onClose)

    // The tab bar of the library chooses the list here; the browser only knows that the library is open.
    var section by rememberSaveable(overlay) { mutableStateOf(overlay) }
    val screen = when {
        overlay.isLibrary -> section
        overlay == Overlay.Settings || overlay == Overlay.AccountInbox -> overlay
        overlay == Overlay.RemoteTabs && !store.state.privateMode -> overlay
        else -> null
    }
    // A screen that is closing is still drawn while it sinks.
    val drawn = rememberHeld(screen)
    AnimatedVisibility(
        visible = screen != null,
        modifier = Modifier.fillMaxSize(),
        enter = slideInVertically(tween(RISE_MS, easing = EASE)) { (it * WAITING_AT).toInt() },
        exit = slideOutVertically(tween(RISE_MS, easing = EASE)) { (it * WAITING_AT).toInt() },
    ) {
        FullScreen(enabled = screen != null, onBack = onClose) {
            when (drawn) {
                Overlay.Bookmarks -> BookmarksScreen(store, onClose, onOpen, openInNewTab) { section = it }
                Overlay.History -> HistoryScreen(store, onClose, onOpen, openInNewTab) { section = it }
                Overlay.ReadingList -> ReadingListScreen(store, onClose, onOpen, openInNewTab) { section = it }
                Overlay.Downloads -> DownloadsScreen(store, onClose) { section = it }
                Overlay.Settings -> SettingsScreen(store, onClose)
                Overlay.AccountInbox -> SettingsScreen(store, onClose, openAccount = true)
                Overlay.RemoteTabs -> RemoteTabsScreen(store, onClose) { address ->
                    if (isWebPage(address) && !store.state.privateMode) {
                        store.openTab(address, inPrivate = false)
                        onClose()
                    }
                }
                else -> Unit
            }
        }
    }
}

/** A page over the whole browser: it paints the page colour and takes every touch, so nothing reaches the page below. */
@Composable
private fun FullScreen(enabled: Boolean, onBack: () -> Unit, content: @Composable () -> Unit) {
    Box(Modifier.fillMaxSize().background(sid.bg).pointerInput(Unit) {}) {
        BackHandler(enabled = enabled, onBack = onBack)
        CompositionLocalProvider(LocalContentColor provides sid.ink) { content() }
    }
}

@Composable
private fun TabsOverlay(store: BrowserStore, onClose: () -> Unit) {
    val state = store.state
    val closed = remember(state) { store.browser.recentlyClosed() }
    val context = LocalContext.current
    TabSwitcher(
        tabs = state.tabs,
        activeId = state.active?.id,
        privateMode = state.privateMode,
        normalCount = state.normalCount.toInt(),
        privateCount = state.privateCount.toInt(),
        privateAvailable = store.privateSupported,
        previews = store.previews,
        closedTabs = closed,
        onSelect = { id ->
            store.selectTab(id)
            onClose()
        },
        onClose = { id -> store.closeTab(id) },
        onNewTab = {
            store.openTab()
            onClose()
        },
        onSetPrivate = { on -> store.setPrivateMode(on) },
        onCloseAll = { store.closeAllTabs() },
        onReopen = { index ->
            store.reopenClosedTab(index)
            onClose()
        },
        onMove = { id, before -> store.moveTab(id, before) },
        onDismiss = onClose,
        onOpenAgent = { context.startActivity(AgentDemoActivity.intent(context)) },
    )
}
