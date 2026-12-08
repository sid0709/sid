package org.sid.browser.ui

import android.view.ViewGroup
import android.webkit.WebView
import androidx.activity.compose.BackHandler
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.imePadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.systemBarsPadding
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.filled.ArrowBack
import androidx.compose.material.icons.automirrored.filled.ArrowForward
import androidx.compose.material.icons.filled.MoreVert
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.key
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.LocalClipboardManager
import androidx.compose.ui.platform.LocalConfiguration
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.TextRange
import androidx.compose.ui.text.input.TextFieldValue
import androidx.compose.ui.unit.dp
import androidx.compose.ui.viewinterop.AndroidView
import org.sid.browser.BrowserStore
import org.sid.browser.R
import org.sid.browser.ui.library.AddBookmarkSheet
import org.sid.browser.ui.settings.SendToDeviceSheet
import uniffi.sid_mobile.MobileSecurity
import uniffi.sid_mobile.MobileSite
import uniffi.sid_mobile.MobileTab
import uniffi.sid_mobile.addressSecurity
import uniffi.sid_mobile.displayHost
import uniffi.sid_mobile.isWebPage
import uniffi.sid_mobile.syncEnabled

/** The browser: tabs, address bar, page, bars, and whatever is drawn over them. */
@Composable
internal fun BrowserScreen(store: BrowserStore) {
    val state = store.state
    val tab = state.active
    val wide = LocalConfiguration.current.screenWidthDp >= 600
    var overlay by rememberSaveable { mutableStateOf(Overlay.None) }
    var editing by rememberSaveable { mutableStateOf(false) }
    var menuOpen by rememberSaveable { mutableStateOf(false) }
    var bookmarkSheet by rememberSaveable { mutableStateOf(false) }
    var sendTarget by remember { mutableStateOf<Pair<String, String>?>(null) }
    var sizeDialog by rememberSaveable { mutableStateOf(false) }
    var pillMenu by remember { mutableStateOf(false) }
    val context = LocalContext.current
    val prefs = remember { ChromePrefs.of(context) }
    val chrome = remember { ChromeState() }
    val scope = rememberCoroutineScope()
    val swipe = remember(store) { SwipeState(store, scope) }
    var field by remember { mutableStateOf(TextFieldValue("")) }
    val find = store.actions.find
    val customView = store.customView

    val startEditing: () -> Unit = {
        val text = if (tab == null || tab.isStartPage) "" else tab.address
        field = TextFieldValue(text, TextRange(0, text.length))
        editing = true
    }
    val openOverlay: (Overlay) -> Unit = { target ->
        if (target == Overlay.Tabs) store.capturePreview()
        menuOpen = false
        editing = false
        overlay = target
    }
    val closeOverlay: () -> Unit = {
        overlay = Overlay.None
        // The private set can be empty when the switcher closes: it never shows nothing.
        if (store.state.active == null) store.openTab()
    }
    LaunchedEffect(store.accountInboxRequested) {
        if (store.accountInboxRequested) {
            store.accountInboxRequested = false
            if (!state.privateMode) openOverlay(Overlay.AccountInbox)
        }
    }
    LaunchedEffect(state.privateMode) {
        if (state.privateMode) sendTarget = null
    }
    val submit: (String) -> Unit = { text ->
        editing = false
        store.navigate(text)
    }

    BackHandler(enabled = overlay == Overlay.None && tab?.canGoBack == true) { store.goBack() }
    BackHandler(enabled = overlay == Overlay.None && editing) { editing = false }
    BackHandler(enabled = overlay == Overlay.None && find != null) { store.actions.closeFind() }
    BackHandler(enabled = customView != null) { store.leaveCustomView() }

    // The bars of a phone slide away while a page is read; typing an address, a new page or a new tab brings them back.
    val barsHidden = !wide && chrome.collapsed && !editing && prefs.hideOnScroll
    LaunchedEffect(tab?.id, tab?.address, prefs.hideOnScroll, editing) { chrome.reveal() }
    val security = securityOf(store, tab)
    val pageHost = if (tab == null || tab.isStartPage) "" else displayHost(tab.address).ifEmpty { tab.address }
    val slide = if (!wide && swipe.kind == SwipeKind.Tabs && swipe.x != 0f) {
        val ahead = swipe.x < 0f
        val neighbour = if (ahead) swipe.next else swipe.previous
        PillSlide(
            x = swipe.x,
            ghost = if (neighbour != null) tabLabel(neighbour) else if (ahead) swipeNewTabLabel() else "",
            ghostIsNew = ahead && neighbour == null,
        )
    } else {
        null
    }
    val clipboard = LocalClipboardManager.current
    val pillGestures = rememberPillGestures(
        onTap = startEditing,
        onLongPress = { pillMenu = true },
        onSideways = { dx -> swipe.dragTabs(dx) },
        onSidewaysEnd = { dx, velocity, cancelled -> swipe.endTabs(dx, velocity, cancelled) },
        onUp = { openOverlay(Overlay.Tabs) },
    )
    val addressBar: @Composable (Modifier) -> Unit = { barModifier ->
        Box(barModifier) {
            AddressBar(
                host = pageHost,
                security = security,
                editing = editing,
                field = field,
                loading = tab?.loading == true,
                onFieldChange = { value -> field = value },
                onStartEditing = startEditing,
                onSubmit = submit,
                onStopEditing = { editing = false },
                onReloadOrStop = { store.reloadOrStop() },
                pill = !wide,
                progress = if (wide) null else tab?.let { current -> store.progress[current.id] },
                gestures = if (wide) null else pillGestures,
                slide = slide,
            )
            PillMenu(
                expanded = pillMenu,
                hasPage = tab != null && !tab.isStartPage,
                onDismiss = { pillMenu = false },
                onCopy = { tab?.let { current -> store.actions.copyLink(current.address) } },
                onShare = { tab?.let { current -> store.actions.shareLink(current.address) } },
                onPaste = { clipboard.getText()?.text?.takeIf { text -> text.isNotBlank() }?.let(submit) },
            )
        }
    }

    Box(Modifier.fillMaxSize().background(MaterialTheme.colorScheme.background)) {
        Column(Modifier.fillMaxSize().systemBarsPadding().imePadding()) {
            if (wide) {
                TabStrip(
                    tabs = state.tabs,
                    activeId = tab?.id,
                    onSelect = { id -> store.selectTab(id) },
                    onClose = { id -> store.closeTab(id) },
                    onNewTab = { store.openTab() },
                )
                Row(
                    Modifier.fillMaxWidth().padding(horizontal = 8.dp, vertical = 4.dp),
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    IconButton(onClick = { store.goBack() }, enabled = tab?.canGoBack == true) {
                        Icon(Icons.AutoMirrored.Filled.ArrowBack, contentDescription = stringResource(R.string.browser_back))
                    }
                    IconButton(onClick = { store.goForward() }, enabled = tab?.canGoForward == true) {
                        Icon(Icons.AutoMirrored.Filled.ArrowForward, contentDescription = stringResource(R.string.browser_forward))
                    }
                    addressBar(Modifier.weight(1f))
                    TabCountButton(count = state.tabs.size, onClick = { openOverlay(Overlay.Tabs) })
                    IconButton(onClick = { menuOpen = true }) {
                        Icon(Icons.Filled.MoreVert, contentDescription = stringResource(R.string.browser_menu))
                    }
                }
                LoadingBar(tab?.let { current -> store.progress[current.id] })
            } else if (prefs.barOnTop) {
                SlideBar(visible = !barsHidden, onTop = true) {
                    Row(Modifier.fillMaxWidth().padding(horizontal = 12.dp, vertical = 8.dp)) {
                        addressBar(Modifier.weight(1f))
                    }
                }
            }
            if (find != null) {
                FindBar(
                    state = find,
                    onQuery = { text -> store.actions.findQuery(text) },
                    onStep = { forward -> store.actions.findStep(forward) },
                    onClose = { store.actions.closeFind() },
                )
            }
            Box(Modifier.weight(1f).fillMaxWidth()) {
                SwipeLayer(
                    state = swipe,
                    store = store,
                    canGoBack = tab?.canGoBack == true,
                    canGoForward = tab?.canGoForward == true,
                    edgesEnabled = !wide && !editing && tab?.isStartPage == false,
                ) {
                    PageArea(store, tab, startEditing, openOverlay, chrome, prefs)
                }
                if (editing) {
                    val rows = rememberSuggestionRows(store, field.text)
                    SuggestionList(
                        rows = rows,
                        onTyped = submit,
                        onPage = { address ->
                            editing = false
                            store.openInActive(address)
                        },
                        onTab = { id ->
                            editing = false
                            store.selectTab(id)
                        },
                        onSearch = submit,
                        onAnswer = { answer ->
                            editing = false
                            store.actions.copyText(answer)
                        },
                    )
                }
                if (barsHidden) {
                    MiniPill(
                        label = pageHost.ifEmpty { stringResource(R.string.tabs_new_tab_title) },
                        security = security,
                        onTop = prefs.barOnTop,
                        onClick = { chrome.reveal() },
                    )
                }
                ChromeToastHost(chrome)
            }
            if (!wide && !prefs.barOnTop) {
                val noEarlier = stringResource(R.string.chrome_no_earlier)
                val noLater = stringResource(R.string.chrome_no_later)
                val closedText = stringResource(R.string.chrome_tab_closed)
                val undoText = stringResource(R.string.chrome_undo)
                SlideBar(visible = !barsHidden, onTop = false) {
                    Column {
                        Row(Modifier.fillMaxWidth().padding(horizontal = 12.dp, vertical = 8.dp)) {
                            addressBar(Modifier.weight(1f))
                        }
                        if (!editing) {
                            PhoneToolbar(
                                canGoBack = tab?.canGoBack == true,
                                canGoForward = tab?.canGoForward == true,
                                tabCount = state.tabs.size,
                                privateAvailable = store.privateSupported,
                                canReopen = { store.browser.recentlyClosed().isNotEmpty() },
                                history = { backStops(store) },
                                onBack = { if (tab?.canGoBack == true) store.goBack() else chrome.showToast(noEarlier) },
                                onForward = { if (tab?.canGoForward == true) store.goForward() else chrome.showToast(noLater) },
                                onNewTab = { store.openTab() },
                                onTabs = { openOverlay(Overlay.Tabs) },
                                onMenu = { menuOpen = true },
                                onGoTo = { offset -> store.actions.goBy(offset) },
                                onNoHistory = { chrome.showToast(noEarlier) },
                                onNewPrivateTab = { store.openTab(inPrivate = true) },
                                onCloseTab = {
                                    tab?.let { current ->
                                        store.closeTab(current.id)
                                        chrome.showToast(closedText, undoText) {
                                            store.browser.recentlyClosed().firstOrNull()?.let { closed ->
                                                store.reopenClosedTab(closed.index)
                                            }
                                        }
                                    }
                                },
                                onReopenTab = {
                                    store.browser.recentlyClosed().firstOrNull()?.let { closed ->
                                        store.reopenClosedTab(closed.index)
                                    }
                                },
                            )
                        }
                    }
                }
            }
        }


        OverlayHost(
            store = store,
            overlay = overlay,
            onClose = closeOverlay,
            onOpen = { address ->
                overlay = Overlay.None
                store.openInActive(address)
            },
        )
        customView?.let { view ->
            AndroidView(
                factory = { _ ->
                    (view.parent as? ViewGroup)?.removeView(view)
                    view
                },
                modifier = Modifier.fillMaxSize().background(Color.Black),
            )
        }
    }

    if (menuOpen) {
        PageMenu(
            store = store,
            onDismiss = { menuOpen = false },
            onOverlay = openOverlay,
            onBookmark = { bookmarkSheet = true },
            onSendToDevice = {
                if (tab != null && !tab.`private` && isWebPage(tab.address)) {
                    sendTarget = tab.title.ifEmpty { displayHost(tab.address) } to tab.address
                }
            },
            onTextSize = { sizeDialog = true },
        )
    }
    if (bookmarkSheet && tab != null) {
        AddBookmarkSheet(
            store = store,
            title = tab.title.ifEmpty { displayHost(tab.address) },
            address = tab.address,
            onDismiss = { bookmarkSheet = false },
        )
    }
    if (!state.privateMode && syncEnabled()) {
        sendTarget?.let { (title, address) ->
            SendToDeviceSheet(store, title, address, onDismiss = { sendTarget = null })
        }
    }
    if (sizeDialog && tab != null) {
        val current = remember(store.libraryVersion, tab.address) { store.library.textSize(tab.address) }
        TextSizeDialog(
            current = current,
            onPick = { percent -> store.actions.setTextSize(percent) },
            onDismiss = { sizeDialog = false },
        )
    }
    BrowserPrompts(store) { address -> sendTarget = displayHost(address) to address }
}

/** Whether the page in front is secure: from its address, and never when its certificate was refused. */
private fun securityOf(store: BrowserStore, tab: MobileTab?): MobileSecurity = when {
    tab == null || tab.isStartPage -> MobileSecurity.NONE
    store.certificateErrors[tab.id] == true -> MobileSecurity.NOT_SECURE
    else -> addressSecurity(tab.address)
}

/** The page: the new tab page, or the tab's web view (kept alive; only attached while shown). */
@Composable
private fun PageArea(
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
        val inPrivate = tab.`private`
        val sites: List<MobileSite> = remember(store.libraryVersion, inPrivate) {
            if (inPrivate) emptyList() else store.library.topSites(8u)
        }
        NewTabPage(
            sites = sites,
            privateMode = inPrivate,
            onSearch = onSearch,
            onOpenSite = { site -> store.openInActive(site.address) },
            onRemoveSite = { site ->
                if (!store.library.removeShortcut(site.address)) store.library.removeVisit(site.address)
                store.libraryChanged()
            },
            onOpenBookmarks = { onOverlay(Overlay.Bookmarks) },
            onOpenHistory = { onOverlay(Overlay.History) },
            onOpenReadingList = { onOverlay(Overlay.ReadingList) },
            onOpenDownloads = { onOverlay(Overlay.Downloads) },
            modifier = Modifier.fillMaxSize(),
        )
        return
    }
    val page = store.pages[tab.id]
    if (page == null) {
        Box(Modifier.fillMaxSize())
        return
    }
    key(tab.id, store.pageGeneration[tab.id] ?: 0) {
        AndroidView(
            factory = { _ ->
                (page.container.parent as? ViewGroup)?.removeView(page.container)
                page.container
            },
            modifier = Modifier.fillMaxSize(),
            update = { _ ->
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

/** The pages behind the one showing, nearest first (at most seven), for the long press on back. */
internal fun backStops(store: BrowserStore): List<HistoryStop> {
    val list = store.activePage()?.webView?.copyBackForwardList() ?: return emptyList()
    val current = list.currentIndex
    return (current - 1 downTo maxOf(0, current - 7)).mapNotNull { index ->
        val item = list.getItemAtIndex(index) ?: return@mapNotNull null
        val host = displayHost(item.url).ifEmpty { item.url }
        HistoryStop(item.title.orEmpty().ifEmpty { host }, host, index - current)
    }
}

/** The questions that wait for an answer: site permissions, risky downloads, a bookmarks file, a link's menu. */
@Composable
private fun BrowserPrompts(store: BrowserStore, onSendLink: (String) -> Unit) {
    store.permissions.current?.let { ask ->
        PermissionPromptDialog(
            host = ask.host,
            permissions = ask.permissions,
            canRemember = ask.canRemember,
            onDecision = { allow, remember -> store.permissions.decide(allow, remember) },
            onDismiss = { store.permissions.dismiss() },
        )
    }
    store.actions.pendingDownload?.let { pending ->
        DownloadWarningDialog(
            fileName = pending.request.fileName,
            host = displayHost(pending.request.url).ifEmpty { pending.request.url },
            warning = pending.warning,
            onDownload = { store.actions.confirmDownload() },
            onCancel = { store.actions.cancelPendingDownload() },
        )
    }
    store.actions.pendingImport?.let { pending ->
        AlertDialog(
            onDismissRequest = { store.actions.cancelImport() },
            title = { Text(stringResource(R.string.browser_import_title)) },
            text = { Text(stringResource(R.string.browser_import_message, pending.name)) },
            confirmButton = {
                TextButton(onClick = { store.actions.confirmImport() }) {
                    Text(stringResource(R.string.browser_import_confirm))
                }
            },
            dismissButton = {
                TextButton(onClick = { store.actions.cancelImport() }) { Text(stringResource(R.string.common_cancel)) }
            },
        )
    }
    store.linkTarget?.let { target ->
        LinkSheet(
            target = target,
            privateAvailable = store.privateSupported,
            onOpenInNewTab = { address ->
                store.openTab(address, inPrivate = store.state.privateMode, background = true)
                store.toast(R.string.browser_opened_new_tab)
            },
            onOpenInPrivateTab = { address ->
                store.openTab(address, inPrivate = true, background = true)
                store.toast(R.string.browser_opened_private_tab)
            },
            onCopyLink = { address -> store.actions.copyLink(address) },
            onShare = { address -> store.actions.shareLink(address) },
            onSendToDevice = onSendLink.takeIf { !store.state.privateMode && syncEnabled() },
            onDownloadImage = { address -> store.actions.downloadImage(address) },
            onOpenImageInNewTab = { address ->
                store.openTab(address, inPrivate = store.state.privateMode, background = true)
                store.toast(R.string.browser_opened_new_tab)
            },
            onDismiss = { store.linkTarget = null },
        )
    }
}
