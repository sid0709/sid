import SwiftUI
import UIKit

/// What brings the bars back when it changes: another tab or page, the setting that hides them, or an address being typed.
private struct RevealKey: Equatable {
    let tab: UInt64?
    let address: String?
    let hideOnScroll: Bool
    let editing: Bool
}

/// The browser: tabs, address bar, page, bars, and whatever is drawn over them. The Android app has the same
/// (`BrowserScreen.kt`).
struct BrowserView: View {
    @EnvironmentObject private var store: BrowserStore
    @Environment(\.horizontalSizeClass) private var sizeClass
    @Environment(\.sid) private var sid
    @ObservedObject private var prefs = ChromePrefs.shared
    @StateObject private var chrome = ChromeState()
    @StateObject private var suggestions = SuggestionModel()
    @StateObject private var assist = AddressAssist()
    @StateObject private var sidChat = SidModel()
    /// The address as it stood when it was opened for editing: while the field still says it, "Copy address" and "Share"
    /// are offered (`.chips`).
    @State private var openedWith = ""
    /// The sideways swipe of the page is read by the views that draw it, so this view holds it without watching it.
    @State private var swipe = SwipeState()
    @State private var editing = false
    @State private var field = ""
    @State private var showMenu = false
    @State private var showBookmarkSheet = false
    @State private var showTextSize = false
    @State private var showAgent = false
    @State private var showConnection = false
    /// Where the switcher's card pictures and the page are, for the zoom that opens a tab, and the zoom in flight.
    @State private var zoomFrames = TabZoomFrames()
    @State private var zoom: TabZoom?
    @Environment(\.accessibilityReduceMotion) private var reduceMotion
    /// The room the system keeps at the edges of the screen (the notch, the gesture bar, the keyboard).
    @State private var insets = EdgeInsets()
    /// How tall the bars are right now (they slide away, so it changes), and the find bar over the bottom one.
    @State private var topBarHeight: CGFloat = 0
    @State private var bottomBarHeight: CGFloat = 0
    @State private var findHeight: CGFloat = 0

    private var wide: Bool { sizeClass == .regular }

    var body: some View {
        let tab = store.state.active
        // The bars of a phone slide away while a page is read, and give way to the find bar; typing an address, a new page
        // or a new tab brings them back.
        let barsHidden = !wide && chrome.collapsed && !editing && prefs.hideOnScroll
        let barsShown = !barsHidden && (store.find == nil || editing)
        ZStack {
            // (on iOS 26 the phone's bars are glass over the page, so what lies behind the system's bars is the page's ground)
            grounds(
                topUp: wide || (!SidGlassSystem.isLiquid && prefs.barOnTop && barsShown && !editing),
                bottomUp: !wide && !SidGlassSystem.isLiquid && !editing && (barsShown || store.find != nil))
            column(tab: tab, barsHidden: barsHidden, barsShown: barsShown)
            tabSwitcher
            if let zoom {
                TabZoomHero(zoom: zoom, onDone: { endZoom(zoom.id) })
                    .id(zoom.id)
                    .transition(.asymmetric(insertion: .identity, removal: .opacity))
            }
            OverlayHost()
            if sidChat.lasso { SidLassoLayer().transition(.opacity) }
            sheets
            BrowserPrompts()
            AccountPrompts()
            InputLayer()
            TabLockLayer()
        }
        .coordinateSpace(.named(TabZoomSpace.name))
        .environment(\.tabZoomFrames, zoomFrames)
        .environment(\.tabZoomHidden, zoom?.tab.id)
        .environmentObject(assist)
        .environmentObject(sidChat)
        .sheet(isPresented: $sidChat.open) {
            SidChatSheet().environmentObject(sidChat).environmentObject(store)
        }
        .modifier(SidGestureTriggers(model: sidChat, busy: editing || showMenu))
        .onChange(of: showMenu) { _, now in if now { sidChat.open = false; sidChat.lasso = false } }
        .onChange(of: store.state.active?.id) { _, _ in sidChat.lasso = false }
        .onAppear {
            sidChat.store = store
            sidChat.onAgentHome = { showAgent = true }
        }
        .onAppear { assist.complete = { [store, weak assist] typed in assist?.hostCompletion(typed: typed, store: store) } }
        .environment(\.chromeRoom, max(0, 8 - insets.bottom))
        .onChange(of: field) { _, new in if editing { suggestions.update(text: new, store: store) } }
        .onChange(of: store.state.active?.id) { _, _ in editing = false }
        .onChange(of: store.addressFocusRequests) { _, _ in startEditing(store.state.active) }
        .onChange(of: store.overlay) { _, overlay in if overlay != nil { editing = false } }
        .onChange(of: revealKey) { _, _ in chrome.reveal() }
        .onChange(of: store.toastText) { _, text in
            if let text { chrome.showToast(text, announce: false) }
        }
        .fullScreenCover(isPresented: $showAgent) {
            AgentLiveView(hub: AgentHub.shared(store: store), onClose: { showAgent = false })
        }
    }

    private var revealKey: RevealKey {
        RevealKey(
            tab: store.state.active?.id, address: store.state.active?.address, hideOnScroll: prefs.hideOnScroll, editing: editing)
    }

    // MARK: Layout

    /// Behind the system's bars the screen carries the colour of the bar that stands next to it, and the page's ground where
    /// there is none: over a web page, the page's own (`StatusGround`), so that no band of another colour stands above it.
    private func grounds(topUp: Bool, bottomUp: Bool) -> some View {
        VStack(spacing: 0) {
            Group {
                if topUp {
                    sid.chromeSolid
                } else if let page = shownWebPage {
                    StatusGround(page: page, fallback: sid.bg)
                } else {
                    sid.bg
                }
            }
            .frame(height: insets.top)
            Spacer(minLength: 0)
            (bottomUp ? sid.chromeSolid : sid.bg).frame(height: insets.bottom)
        }
        .frame(maxWidth: .infinity, maxHeight: .infinity)
        .background(sid.bg)
        .animation(.easeInOut(duration: 0.25), value: topUp)
        .animation(.easeInOut(duration: 0.25), value: bottomUp)
        .ignoresSafeArea()
    }

    /// The tab's web page, while it is what shows (not the new tab page).
    private var shownWebPage: PageController? {
        guard let tab = store.state.active, !(tab.isStartPage && !tab.loading) else { return nil }
        return store.pages[tab.id]
    }

    /// The bars and the page between them, with the popovers of the bars over all of it.
    private func column(tab: MobileTab?, barsHidden: Bool, barsShown: Bool) -> some View {
        VStack(spacing: 0) {
            if wide {
                wideBar(tab)
            } else if prefs.barOnTop {
                SlideBar(visible: barsShown, onTop: true, container: editing ? sid.bg : nil, line: !editing) { phoneRow }
                    .onGeometryChange(for: CGFloat.self, of: { $0.size.height }, action: { topBarHeight = $0 })
                    .zIndex(2)
            }
            pageStack(tab: tab, barsHidden: barsHidden)
            findBar
                .onGeometryChange(for: CGFloat.self, of: { $0.size.height }, action: { findHeight = $0 })
                .zIndex(2)
            if !wide {
                PhoneBottomBar(
                    chrome: chrome, visible: barsShown, onTop: prefs.barOnTop, editing: editing, onTabs: openSwitcher,
                    onMenu: { showMenu = true }
                ) { phoneRow }
                    .onGeometryChange(for: CGFloat.self, of: { $0.size.height }, action: { bottomBarHeight = $0 })
                    .zIndex(2)
            }
        }
        .onGeometryChange(for: EdgeInsets.self) { $0.safeAreaInsets } action: { insets = $0 }
        .overlayPreferenceValue(ChromePopoverKey.self) { ChromePopoverLayer(entries: $0) }
        // The lock (or shield, or warning) at the left of the address opens the connection security.
        .environment(\.openConnectionInfo, { showConnection = true })
    }

    /// The bar of a wide screen: the tabs, and the address in its middle.
    private func wideBar(_ tab: MobileTab?) -> some View {
        WideBar(
            tabs: store.state.tabs, activeId: tab?.id, canGoBack: tab?.canGoBack == true, canGoForward: tab?.canGoForward == true,
            page: store.activePage, onSelect: { store.selectTab($0) }, onClose: { id in
                sidHaptic(.light)
                store.closeTab(id)
            }, onNewTab: {
                sidHaptic(.light)
                store.openTab()
            },
            onBack: { if tab?.canGoBack == true { store.goBack() } },
            onForward: { if tab?.canGoForward == true { store.goForward() } },
            onTabs: openSwitcher, onMenu: { showMenu = true },
            showSid: !store.state.privateMode && prefs.sidOn && prefs.sidButton
        ) {
            if editing {
                AddressEditRow(field: $field, onSubmit: submit, onStopEditing: { editing = false })
            } else {
                ClosedPill(swipe: swipe, wide: true, onStartEditing: { startEditing(tab) }, onSubmit: submit, onTabs: openSwitcher)
            }
        }
    }

    /// The row of a phone: the pill and Sid's button, or the input row.
    private var phoneRow: some View {
        PhoneRow(
            editing: editing, field: $field, swipe: swipe, onStartEditing: { startEditing(store.state.active) }, onSubmit: submit,
            onStopEditing: { editing = false }, onTabs: openSwitcher)
    }

    /// The page, with what lies over it: the suggestions while an address is typed, the little pill that stands for the bars
    /// while they are away, and the message.
    private func pageStack(tab: MobileTab?, barsHidden: Bool) -> some View {
        GeometryReader { area in
            ZStack {
                // The page runs behind the bars and keeps its content clear of them: the bars are glass over it.
                SwipeLayer(swipe: swipe, page: PageArea(tab: tab, chrome: chrome, onSearch: { startEditing(tab) }))
                    .environment(\.pageInsets, pageInsets)
                    .padding(.top, -pageInsets.top)
                    .padding(.bottom, -pageInsets.bottom)
                    .tabZoomPage(zoomFrames)
                if editing { suggestionLayer }
                MiniPill(
                    visible: barsHidden, label: pageHost(of: tab).isEmpty ? t("tabs_new_tab_title") : pageHost(of: tab),
                    icon: pillIcon(store.security(of: tab), shielded: false), onTop: prefs.barOnTop,
                    maxWidth: area.size.width * 0.72, onClick: { chrome.reveal() })
                ChromeToastHost(chrome: chrome, bottom: 12)
                ReadingToolsLayer()
                PageToolsLayer()
                VaultLayer()
            }
        }
    }

    /// The room of the bars over the page: none on a wide screen, whose bar stands above the page.
    private var pageInsets: PageInsets {
        guard !wide else { return PageInsets() }
        return PageInsets(top: prefs.barOnTop ? topBarHeight : 0, bottom: bottomBarHeight + (store.find != nil ? findHeight : 0))
    }

    private var suggestionLayer: some View {
        SuggestionList(
            rows: rowsWithChips,
            onTyped: submit,
            onPage: { address in
                editing = false
                store.openInActive(address)
            },
            onTab: { id in
                editing = false
                store.selectTab(id)
            },
            onSearch: submit,
            onAnswer: { answer in
                editing = false
                store.copyText(answer)
            },
            onAskSid: { question in
                editing = false
                sidChat.show()
                sidChat.ask(question)
            },
            onFill: { field = $0 },
            onCopyAddress: {
                editing = false
                if let tab = store.state.active { store.copyLink(tab.address) }
            },
            onShare: {
                editing = false
                store.sharePage()
            }
        )
        .contentShape(Rectangle())
        // With nothing typed, a tap beside the bar puts the address away.
        .onTapGesture { if field.isEmpty { editing = false } }
    }

    /// The rows, with the chips for the opened address at the far end of the list (the design puts them last, which is the
    /// top of a list that grows from the bar at the bottom).
    private var rowsWithChips: [SuggestionRow] {
        let rows = suggestions.rows
        guard !openedWith.isEmpty, field.isEmpty || field == openedWith else { return rows }
        return !wide && !prefs.barOnTop ? rows + [.chips] : [.chips] + rows
    }

    @ViewBuilder
    private var findBar: some View {
        if let find = store.find {
            FindBar(
                state: find, onQuery: { store.findQuery($0) },
                onStep: { forward in store.findQuery(find.query, backwards: !forward) }, onClose: { store.closeFindBar() })
        }
    }

    // MARK: Typing an address

    private func startEditing(_ tab: MobileTab?) {
        field = (tab == nil || tab?.isStartPage == true) ? "" : (tab?.address ?? "")
        openedWith = field
        editing = true
        chrome.reveal()
        suggestions.update(text: field, store: store)
    }

    private func submit(_ text: String) {
        editing = false
        store.navigate(text)
    }

    // MARK: The tab switcher and the sheets

    /// The page shrinks into its card while the switcher fades in around it (a web page; else the switcher grows in).
    private func openSwitcher() {
        editing = false
        zoom = store.capturePreview(atOnce: true) ? shrinkingZoom() : nil
        store.overlay = .tabs
    }

    /// The zoom of the page in front into its card (its picture was just taken), when motion is not reduced.
    private func shrinkingZoom() -> TabZoom? {
        guard !reduceMotion, let tab = store.state.active, !tab.isStartPage, store.pages[tab.id] != nil,
              let preview = store.previews[tab.id], let page = zoomFrames.page else { return nil }
        return TabZoom(way: .close, tab: tab, label: TabLabel(tab), preview: preview, page: page, shown: shown(of: page))
    }

    /// The part of the page that shows between the bars.
    private func shown(of page: CGRect) -> CGRect {
        let insets = pageInsets
        return CGRect(x: page.minX, y: page.minY + insets.top, width: page.width, height: max(1, page.height - insets.top - insets.bottom))
    }

    /// The zoom is over its end: it fades, and the card or the page it lies over is there. (A zoom that took its place goes on.)
    private func endZoom(_ id: UUID) {
        guard zoom?.id == id else { return }
        withAnimation(.easeOut(duration: 0.16)) { zoom = nil }
    }

    /// Done: the tab in front grows back into the page, as a tapped card does.
    private func closeSwitcher() {
        leaveSwitcher(growing: store.state.active?.id)
    }

    /// A card was tapped: its tab comes in front, and its picture grows into the page while the switcher fades.
    private func openFromSwitcher(_ id: UInt64) {
        store.selectTab(id)
        leaveSwitcher(growing: id)
    }

    /// Closes the switcher, growing the picture of `id`'s card into the page when the card is in view (and motion is not
    /// reduced); else the switcher only fades.
    private func leaveSwitcher(growing id: UInt64?) {
        zoom = nil
        if let id, !reduceMotion, let card = zoomFrames.pictures[id], let page = zoomFrames.page,
           page.contains(CGPoint(x: card.rect.midX, y: card.rect.midY)), let tab = store.state.tabs.first(where: { $0.id == id }) {
            zoom = TabZoom(
                way: .open, tab: tab, label: TabLabel(tab), preview: store.previews[id], page: page, shown: shown(of: page), card: card)
        }
        store.overlay = nil
        // The private set can be empty when the switcher closes: the screen never shows nothing.
        if store.state.active == nil { store.openTab("", inPrivate: store.state.privateMode) }
    }

    /// The tab switcher: a layer over the browser that fades in while the page shrinks into its card (`TabZoomHero`), or
    /// comes in growing out of the page, a little larger at first, when there is no picture to shrink; it goes fading while
    /// a card's picture grows into the page. All on the switcher's spring.
    private var tabSwitcher: some View {
        ZStack {
            if store.overlay == .tabs {
                TabSwitcher(onClose: closeSwitcher, onOpen: openFromSwitcher)
                    .transition(.asymmetric(insertion: switcherInsertion, removal: .opacity))
                    .accessibilityAddTraits(.isModal)
                    .accessibilityAction(.escape) { closeSwitcher() }
            }
        }
        .animation(.tabZoom, value: store.overlay == .tabs)
    }

    /// How the switcher comes in: fading only while the page shrinks into its card (whose place must stay still for it).
    private var switcherInsertion: AnyTransition {
        reduceMotion || zoom?.way == .close ? .opacity : .opacity.combined(with: .scale(scale: 1.06))
    }

    /// The page menu and what it opens, each drawn at the root of the screen while it is wanted.
    @ViewBuilder
    private var sheets: some View {
        let tab = store.state.active
        if showMenu {
            PageMenu(
                onDismiss: { showMenu = false },
                onBookmark: { showBookmarkSheet = true },
                onSendToDevice: sendToDevice,
                onTextSize: { showTextSize = true })
        }
        if showBookmarkSheet, let tab {
            AddBookmarkSheet(
                title: tab.title.isEmpty ? displayHost(address: tab.address) : tab.title, address: tab.address,
                onDismiss: { showBookmarkSheet = false })
        }
        if showTextSize {
            TextSizeSheet(onDismiss: { showTextSize = false })
        }
        if showConnection {
            ConnectionSheet(onDismiss: { showConnection = false })
        }
        if case let .sendTab(title, address) = store.overlay {
            SendToDeviceSheet(title: title, address: address, onDismiss: { store.overlay = nil })
        }
    }

    /// Asks for the page in front to be sent to another device: the sheet is the overlay, as it is for a link.
    private func sendToDevice() {
        guard let tab = store.state.active, !tab.private, isWebPage(address: tab.address) else { return }
        store.overlay = .sendTab(title: tab.title.isEmpty ? displayHost(address: tab.address) : tab.title, address: tab.address)
    }
}
