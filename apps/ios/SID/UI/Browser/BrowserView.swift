import SwiftUI

/// The browser: tabs, address bar, page, bars, and whatever is drawn over them.
struct BrowserView: View {
    @EnvironmentObject private var store: BrowserStore
    @Environment(\.horizontalSizeClass) private var sizeClass
    @StateObject private var suggestions = SuggestionModel()
    @State private var editing = false
    @State private var field = ""
    @State private var showMenu = false
    @State private var showBookmarkSheet = false
    @State private var showSendSheet = false
    @State private var showTextSize = false
    @State private var afterMenu: (() -> Void)?
    @State private var afterLink: (() -> Void)?
    @State private var keyboardShown = false

    private var wide: Bool { sizeClass == .regular }

    var body: some View {
        let tab = store.state.active
        VStack(spacing: 0) {
            if wide {
                TabStrip(
                    tabs: store.state.tabs, activeID: tab?.id,
                    onSelect: { store.selectTab($0) }, onClose: { store.closeTab($0) },
                    onNewTab: { store.openTab() }
                )
            }
            topRow(tab)
            LoadingBar(page: store.activePage)
            if store.find != nil { FindBar() }
            ZStack {
                pageArea(tab)
                if editing { suggestionLayer }
            }
            .frame(maxWidth: .infinity, maxHeight: .infinity)
            if !wide && !editing && !keyboardShown {
                BottomBar(
                    tab: tab, tabCount: store.state.tabs.count,
                    onBack: { store.goBack() }, onForward: { store.goForward() },
                    onNewTab: { store.openTab() }, onTabs: openSwitcher, onMenu: { showMenu = true }
                )
            }
        }
        .background(Color(.systemBackground))
        .overlay(alignment: .bottom) { toast }
        .onReceive(NotificationCenter.default.publisher(for: UIResponder.keyboardWillShowNotification)) { _ in keyboardShown = true }
        .onReceive(NotificationCenter.default.publisher(for: UIResponder.keyboardWillHideNotification)) { _ in keyboardShown = false }
        .onChange(of: field) { _, new in if editing { suggestions.update(text: new, store: store) } }
        .onChange(of: store.state.active?.id) { _, _ in editing = false }
        .onChange(of: store.addressFocusRequests) { _, _ in startEditing(store.state.active) }
        .background {
            // Each presentation hangs on a view of its own: SwiftUI shows one presentation per view.
            Color.clear.fullScreenCover(isPresented: tabsPresented) {
                TabSwitcher(onClose: closeSwitcher).environmentObject(store)
            }
            Color.clear.sheet(item: otherOverlay) { overlay in
                overlayContent(overlay).environmentObject(store)
            }
            Color.clear.sheet(isPresented: $showMenu, onDismiss: runAfterMenu) {
                PageMenu(
                    then: { afterMenu = $0 },
                    onBookmark: { showBookmarkSheet = true },
                    onSendToDevice: { showSendSheet = true },
                    onTextSize: { showTextSize = true }
                )
                .environmentObject(store)
            }
            Color.clear.sheet(isPresented: $showBookmarkSheet) { bookmarkSheet.environmentObject(store) }
            Color.clear.sheet(isPresented: $showSendSheet) { sendSheet.environmentObject(store) }
            Color.clear.sheet(isPresented: $showTextSize) { TextSizeSheet().environmentObject(store) }
            Color.clear.sheet(item: $store.linkTarget, onDismiss: {
                let next = afterLink
                afterLink = nil
                next?()
            }) { target in
                LinkSheet(target: target, then: { afterLink = $0 }).environmentObject(store)
            }
            Color.clear.sheet(item: permissionBinding) { ask in
                PermissionPromptSheet(ask: ask) { allow, remember in
                    store.answer(ask, allow: allow, remember: remember)
                }
            }
        }
        .browserAlerts(store)
    }

    // MARK: The row at the top

    private func topRow(_ tab: MobileTab?) -> some View {
        HStack(spacing: 4) {
            if wide {
                iconButton("chevron.left", t("browser_back"), enabled: tab?.canGoBack == true) { store.goBack() }
                iconButton("chevron.right", t("browser_forward"), enabled: tab?.canGoForward == true) { store.goForward() }
            }
            AddressBar(
                host: hostText(tab), security: security(of: tab), isPrivate: tab?.private == true,
                loading: tab?.loading == true, editing: $editing, field: $field,
                onStartEditing: { startEditing(tab) }, onSubmit: submit, onReloadOrStop: { store.reloadOrStop() }
            )
            if wide {
                TabCountButton(count: store.state.tabs.count, action: openSwitcher)
                iconButton("ellipsis", t("browser_menu"), enabled: true) { showMenu = true }
            }
        }
        .padding(.horizontal, 8)
        .padding(.vertical, 4)
    }

    private func iconButton(_ symbol: String, _ label: String, enabled: Bool, action: @escaping () -> Void) -> some View {
        Button(action: action) { Image(systemName: symbol).frame(width: 40, height: 44) }
            .disabled(!enabled)
            .accessibilityLabel(label)
    }

    private func hostText(_ tab: MobileTab?) -> String {
        guard let tab, !tab.isStartPage else { return "" }
        let host = displayHost(address: tab.address)
        return host.isEmpty ? tab.address : host
    }

    /// Whether the page in front is secure: from its address, and never when its certificate was refused.
    private func security(of tab: MobileTab?) -> MobileSecurity {
        guard let tab, !tab.isStartPage else { return .none }
        if store.certificateErrors.contains(tab.id) { return .notSecure }
        return addressSecurity(address: tab.address)
    }

    private func startEditing(_ tab: MobileTab?) {
        field = (tab == nil || tab?.isStartPage == true) ? "" : (tab?.address ?? "")
        editing = true
        suggestions.update(text: field, store: store)
    }

    private func submit(_ text: String) {
        editing = false
        store.navigate(text)
    }

    // MARK: The page and what covers it

    @ViewBuilder
    private func pageArea(_ tab: MobileTab?) -> some View {
        if let tab {
            if tab.isStartPage && !tab.loading {
                NewTabPage(isPrivate: tab.private) { startEditing(tab) }
            } else if let page = store.pages[tab.id] {
                PageContainer(page: page).id(page.tabID)
            } else {
                Color.clear
            }
        } else {
            Color.clear
        }
    }

    private var suggestionLayer: some View {
        Group {
            if suggestions.rows.isEmpty {
                Color(.systemBackground).opacity(0.001).onTapGesture { editing = false }
            } else {
                SuggestionList(
                    rows: suggestions.rows,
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
                    }
                )
                .background(Color(.systemBackground))
            }
        }
    }

    private var toast: some View {
        Group {
            if let text = store.toastText {
                Text(text)
                    .font(.subheadline)
                    .multilineTextAlignment(.center)
                    .padding(.horizontal, 16)
                    .padding(.vertical, 10)
                    .background(.regularMaterial, in: Capsule())
                    .shadow(color: .black.opacity(0.15), radius: 6, y: 2)
                    .padding(.horizontal, 24)
                    .transition(.move(edge: .bottom).combined(with: .opacity))
            }
        }
        .padding(.bottom, wide ? 24 : 70)
        .animation(.easeInOut(duration: 0.2), value: store.toastText)
        .allowsHitTesting(false)
    }

    // MARK: Sheets

    private func openSwitcher() {
        editing = false
        store.capturePreview()
        store.overlay = .tabs
    }

    private func closeSwitcher() {
        store.overlay = nil
        // The private set can be empty when the switcher closes: the screen never shows nothing.
        if store.state.active == nil { store.openTab("", inPrivate: store.state.privateMode) }
    }

    private var tabsPresented: Binding<Bool> {
        Binding(
            get: { store.overlay == .tabs },
            set: { if !$0 && store.overlay == .tabs { store.overlay = nil } }
        )
    }

    private var otherOverlay: Binding<Overlay?> {
        Binding(
            get: { store.overlay == .tabs ? nil : store.overlay },
            set: { if $0 == nil && store.overlay != .tabs { store.overlay = nil } }
        )
    }

    /// The sheet cannot be closed except by its two buttons (`interactiveDismissDisabled`), so the binding only reads.
    private var permissionBinding: Binding<PermissionAsk?> {
        Binding(get: { store.permissionAsk }, set: { _ in })
    }

    private func runAfterMenu() {
        let next = afterMenu
        afterMenu = nil
        next?()
    }

    @ViewBuilder
    private func overlayContent(_ overlay: Overlay) -> some View {
        switch overlay {
        case .tabs: EmptyView()
        case .bookmarks: BookmarksScreen(onOpen: { store.openInActive($0) })
        case .history: HistoryScreen(onOpen: { store.openInActive($0) })
        case .readingList: ReadingListScreen(onOpen: { store.openInActive($0) })
        case .downloads: DownloadsScreen()
        case .settings: SettingsScreen(onOpen: { store.openInActive($0) })
        case .remoteTabs: RemoteTabsScreen(onOpen: { store.openTab($0, inPrivate: false) })
        case .sendTab(let title, let address): SendToDeviceSheet(title: title, address: address)
        }
    }

    @ViewBuilder
    private var bookmarkSheet: some View {
        if let tab = store.state.active {
            AddBookmarkSheet(title: tab.title.isEmpty ? displayHost(address: tab.address) : tab.title, address: tab.address)
        }
    }

    @ViewBuilder
    private var sendSheet: some View {
        if let tab = store.state.active {
            SendToDeviceSheet(title: tab.title.isEmpty ? displayHost(address: tab.address) : tab.title, address: tab.address)
        }
    }
}
