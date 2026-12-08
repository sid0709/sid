package org.sid.browser.ui

import androidx.activity.compose.BackHandler
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.material3.Surface
import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import org.sid.browser.BrowserStore
import org.sid.browser.R
import org.sid.browser.agent.AgentDemoActivity
import org.sid.browser.ui.library.BookmarksScreen
import org.sid.browser.ui.library.DownloadsScreen
import org.sid.browser.ui.library.HistoryScreen
import org.sid.browser.ui.library.ReadingListScreen
import org.sid.browser.ui.settings.RemoteTabsScreen
import org.sid.browser.ui.settings.SettingsScreen
import uniffi.sid_mobile.isWebPage

/**
 * The screens drawn over the browser. Each gets a back handler of its own, composed before the
 * screen so that a screen's own handler (a folder up, a section back) wins over it.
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
    when (overlay) {
        Overlay.None -> Unit
        Overlay.Tabs -> TabsOverlay(store, onClose)
        Overlay.Bookmarks -> FullScreen(onClose) { BookmarksScreen(store, onClose, onOpen, openInNewTab) }
        Overlay.History -> FullScreen(onClose) { HistoryScreen(store, onClose, onOpen, openInNewTab) }
        Overlay.ReadingList -> FullScreen(onClose) { ReadingListScreen(store, onClose, onOpen, openInNewTab) }
        Overlay.Downloads -> FullScreen(onClose) { DownloadsScreen(store, onClose) }
        Overlay.Settings -> FullScreen(onClose) { SettingsScreen(store, onClose) }
        Overlay.AccountInbox -> FullScreen(onClose) { SettingsScreen(store, onClose, openAccount = true) }
        Overlay.RemoteTabs -> if (!store.state.privateMode) {
            FullScreen(onClose) {
                RemoteTabsScreen(store, onClose) { address ->
                    if (isWebPage(address) && !store.state.privateMode) {
                        store.openTab(address, inPrivate = false)
                        onClose()
                    }
                }
            }
        }
    }
}

@Composable
private fun FullScreen(onBack: () -> Unit, content: @Composable () -> Unit) {
    Surface(Modifier.fillMaxSize()) {
        BackHandler(onBack = onBack)
        content()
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
