package org.sid.browser.ui

import android.view.ViewGroup
import androidx.activity.compose.BackHandler
import androidx.compose.animation.animateColorAsState
import androidx.compose.animation.core.tween
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.imePadding
import androidx.compose.foundation.layout.navigationBars
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.statusBars
import androidx.compose.foundation.layout.systemBarsPadding
import androidx.compose.foundation.layout.windowInsetsBottomHeight
import androidx.compose.foundation.layout.windowInsetsTopHeight
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.drawBehind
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
import org.sid.browser.agent.AgentDemoActivity
import org.sid.browser.ui.library.AddBookmarkSheet
import org.sid.browser.ui.settings.SendToDeviceSheet
import uniffi.sid_mobile.MobileSecurity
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

    // The bars of a phone slide away while a page is read, and give way to the find bar; typing an address, a new page
    // or a new tab brings them back.
    val barsHidden = !wide && chrome.collapsed && !editing && prefs.hideOnScroll
    LaunchedEffect(tab?.id, tab?.address, prefs.hideOnScroll, editing) { chrome.reveal() }
    val barsShown = !barsHidden && (find == null || editing)
    val security = securityOf(store, tab)
    val address = tab?.address.orEmpty()
    val shielded = remember(store.settingsVersion, address, security) {
        security == MobileSecurity.SECURE && store.shields.blockingFor(address)
    }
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
    // The closed pill with the menu of its long press, and the same place while an address is typed.
    val closedPill: @Composable (Modifier) -> Unit = { pillModifier ->
        Box(pillModifier) {
            AddressBar(
                host = pageHost,
                security = security,
                shielded = shielded,
                loading = tab?.loading == true,
                onStartEditing = startEditing,
                onReloadOrStop = { store.reloadOrStop() },
                modifier = Modifier.fillMaxWidth(),
                progress = if (wide) null else tab?.let { current -> store.progress[current.id] },
                gestures = if (wide) null else pillGestures,
                slide = slide,
            )
            PillMenu(
                expanded = pillMenu,
                hasPage = tab != null && !tab.isStartPage,
                below = prefs.barOnTop,
                onDismiss = { pillMenu = false },
                onCopy = { tab?.let { current -> store.actions.copyLink(current.address) } },
                onShare = { tab?.let { current -> store.actions.shareLink(current.address) } },
                onPaste = { clipboard.getText()?.text?.takeIf { text -> text.isNotBlank() }?.let(submit) },
            )
        }
    }
    val editRow: @Composable (Modifier) -> Unit = { rowModifier ->
        AddressEditRow(
            field = field,
            onFieldChange = { value -> field = value },
            onSubmit = submit,
            onStopEditing = { editing = false },
            modifier = rowModifier,
        )
    }
    // The row of a phone: the pill and Sid's button beside it (a private tab is not seen by Sid), or the input row.
    val phoneRow: @Composable () -> Unit = {
        val inset = Modifier.padding(horizontal = 12.dp, vertical = 8.dp)
        if (editing) {
            editRow(inset)
        } else {
            Row(
                inset.fillMaxWidth(),
                horizontalArrangement = Arrangement.spacedBy(8.dp),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                closedPill(Modifier.weight(1f))
                if (!state.privateMode) {
                    SidButton(onClick = { context.startActivity(AgentDemoActivity.intent(context)) })
                }
            }
        }
    }
    val findBar: @Composable () -> Unit = {
        if (find != null) {
            FindBar(
                state = find,
                onQuery = { text -> store.actions.findQuery(text) },
                onStep = { forward -> store.actions.findStep(forward) },
                onClose = { store.actions.closeFind() },
            )
        }
    }
    // Behind the system's bars the screen carries the colour of the bar that stands next to it.
    val ground = sid.bg
    val barGround = sid.chromeSolid
    val topUp = wide || (prefs.barOnTop && barsShown && !editing)
    val bottomUp = !wide && !editing && (barsShown || find != null)
    val topColor by animateColorAsState(if (topUp) barGround else ground, tween(250), label = "statusGround")
    val bottomColor by animateColorAsState(if (bottomUp) barGround else ground, tween(250), label = "navigationGround")

    Box(Modifier.fillMaxSize().background(sid.bg)) {
        Box(Modifier.align(Alignment.TopCenter).fillMaxWidth().windowInsetsTopHeight(WindowInsets.statusBars).drawBehind { drawRect(topColor) })
        Box(Modifier.align(Alignment.BottomCenter).fillMaxWidth().windowInsetsBottomHeight(WindowInsets.navigationBars).drawBehind { drawRect(bottomColor) })
        Column(Modifier.fillMaxSize().systemBarsPadding().imePadding()) {
            if (wide) {
                WideBar(
                    tabs = state.tabs,
                    activeId = tab?.id,
                    canGoBack = tab?.canGoBack == true,
                    canGoForward = tab?.canGoForward == true,
                    progress = tab?.let { current -> store.progress[current.id] },
                    onSelect = { id -> store.selectTab(id) },
                    onClose = { id -> store.closeTab(id) },
                    onNewTab = { store.openTab() },
                    onBack = { if (tab?.canGoBack == true) store.goBack() },
                    onForward = { if (tab?.canGoForward == true) store.goForward() },
                    onTabs = { openOverlay(Overlay.Tabs) },
                    onMenu = { menuOpen = true },
                ) { if (editing) editRow(Modifier) else closedPill(Modifier.fillMaxWidth()) }
                findBar()
            } else if (prefs.barOnTop) {
                SlideBar(
                    visible = barsShown,
                    onTop = true,
                    container = if (editing) sid.bg else sid.chromeSolid,
                    line = !editing,
                ) { phoneRow() }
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
                        onPage = { target ->
                            editing = false
                            store.openInActive(target)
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
                        onFill = { text -> field = TextFieldValue(text, TextRange(text.length)) },
                    )
                }
                MiniPill(
                    visible = barsHidden,
                    label = pageHost.ifEmpty { stringResource(R.string.tabs_new_tab_title) },
                    icon = pillIcon(security, shielded = false),
                    onTop = prefs.barOnTop,
                    onClick = { chrome.reveal() },
                )
                ChromeToastHost(chrome)
            }
            if (!wide) {
                findBar()
                PhoneBottomBar(
                    store = store,
                    chrome = chrome,
                    visible = barsShown,
                    onTop = prefs.barOnTop,
                    editing = editing,
                    address = phoneRow,
                    onTabs = { openOverlay(Overlay.Tabs) },
                    onMenu = { menuOpen = true },
                )
            }
        }

        OverlayHost(
            store = store,
            overlay = overlay,
            onClose = closeOverlay,
            onOpen = { target ->
                overlay = Overlay.None
                store.openInActive(target)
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
    BrowserPrompts(store) { target -> sendTarget = displayHost(target) to target }
}

/**
 * What stands under the page of a phone: with the address at the bottom, the pill row and the toolbar on one bar; with
 * it on top (where [address] is drawn instead), the toolbar alone. While an address is typed the toolbar steps aside.
 */
@Composable
private fun PhoneBottomBar(
    store: BrowserStore,
    chrome: ChromeState,
    visible: Boolean,
    onTop: Boolean,
    editing: Boolean,
    address: @Composable () -> Unit,
    onTabs: () -> Unit,
    onMenu: () -> Unit,
) {
    val tab = store.state.active
    val noEarlier = stringResource(R.string.chrome_no_earlier)
    val noLater = stringResource(R.string.chrome_no_later)
    val closedText = stringResource(R.string.chrome_tab_closed)
    val undoText = stringResource(R.string.chrome_undo)
    val toolbar: @Composable () -> Unit = {
        PhoneToolbar(
            canGoBack = tab?.canGoBack == true,
            canGoForward = tab?.canGoForward == true,
            tabCount = store.state.tabs.size,
            privateAvailable = store.privateSupported,
            canReopen = { store.browser.recentlyClosed().isNotEmpty() },
            history = { backStops(store) },
            onBack = { if (tab?.canGoBack == true) store.goBack() else chrome.showToast(noEarlier) },
            onForward = { if (tab?.canGoForward == true) store.goForward() else chrome.showToast(noLater) },
            onNewTab = { store.openTab() },
            onTabs = onTabs,
            onMenu = onMenu,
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
    if (onTop) {
        SlideBar(visible = visible && !editing, onTop = false) { toolbar() }
    } else {
        SlideBar(
            visible = visible,
            onTop = false,
            container = if (editing) sid.bg else sid.chromeSolid,
            line = !editing,
        ) {
            Column {
                address()
                if (!editing) toolbar()
            }
        }
    }
}

/** Whether the page in front is secure: from its address, and never when its certificate was refused. */
private fun securityOf(store: BrowserStore, tab: MobileTab?): MobileSecurity = when {
    tab == null || tab.isStartPage -> MobileSecurity.NONE
    store.certificateErrors[tab.id] == true -> MobileSecurity.NOT_SECURE
    else -> addressSecurity(tab.address)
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
