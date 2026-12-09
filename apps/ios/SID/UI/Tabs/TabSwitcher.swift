import SwiftUI

/// Most recently closed tabs listed in the menu.
private let MOST_CLOSED_SHOWN = 8

/// The widest the switcher's content gets; on a wider screen it stays in the middle.
private let CONTENT_MAX_WIDTH: CGFloat = 720

/// The menu of one card, open at `anchor` (the card's title row, in the switcher's own coordinates).
private struct CardMenu {
    let tab: MobileTab
    let anchor: CGRect
}

/// What the close-all sheet says. It is fixed when the sheet opens, so that it does not change as the tabs close.
private struct CloseAllQuestion {
    var title = ""
    var message = ""
}

/// All the open tabs of one set (regular or private), drawn as the design draws them: a switch between Tabs, Private and
/// Agent with a round menu button, a grid of cards (a tile, a name, a close button and a picture of the page each), and a
/// foot with search, New tab and Done. It fills the screen it is presented on and follows the set it shows: while the
/// private set is in front, the colours are the private ones.
struct TabSwitcher: View {
    let onClose: () -> Void

    var body: some View {
        // A presentation does not always carry the colours of the app's root, so the switcher sets them itself.
        SidThemeRoot { SwitcherScreen(onClose: onClose) }
    }
}

private struct SwitcherScreen: View {
    @EnvironmentObject private var store: BrowserStore
    @Environment(\.sid) private var sid
    let onClose: () -> Void

    @State private var searching = false
    @State private var query = ""
    @State private var mainOpen = false
    @State private var mainAnchor = CGRect.zero
    @State private var closedTabs: [MobileClosedTab] = []
    @State private var cardOpen = false
    @State private var cardMenu: CardMenu?
    @State private var asking = false
    @State private var question = CloseAllQuestion()
    @State private var showAgent = false
    @State private var choosingLayout = false
    @ObservedObject private var prefs = ChromePrefs.shared

    var body: some View {
        let state = store.state
        let labels = Dictionary(state.tabs.map { ($0.id, TabLabel($0)) }, uniquingKeysWith: { first, _ in first })
        GeometryReader { root in
            ZStack(alignment: .bottom) {
                VStack(spacing: 0) {
                    SwitcherHead(
                        searching: searching, query: $query, privateMode: state.privateMode,
                        normalCount: Int(state.normalCount), privateCount: Int(state.privateCount),
                        onSetPrivate: { store.setPrivateMode($0) }, onOpenAgent: { showAgent = true },
                        onMore: { openMainMenu($0) }
                    )
                    GeometryReader { area in
                        content(state, labels, area.size, pageWidth: root.size.width + root.safeAreaInsets.leading + root.safeAreaInsets.trailing)
                    }
                }
                .frame(maxWidth: CONTENT_MAX_WIDTH)
                .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .top)
                SwitcherFoot(
                    privateMode: state.privateMode,
                    onSearch: toggleSearch,
                    onNewTab: { store.openTab("", inPrivate: state.privateMode) },
                    onDone: onClose
                )
                mainMenu(state)
                cardMenuPop(state)
            }
            .coordinateSpace(.named(switcherSpace))
        }
        .background(sid.bg.ignoresSafeArea())
        .sidSheet(isPresented: $asking, label: question.title) { closeAllSheet }
        .sidSheet(isPresented: $choosingLayout, label: t("tabs_view_title")) { TabLayoutSheet() }
        .fullScreenCover(isPresented: $showAgent) { AgentDemoView(scene: .home, onClose: { showAgent = false }) }
        .accessibilityElement(children: .contain)
        .accessibilityLabel(t("ios_tabs_title"))
    }

    // MARK: the cards

    /// The grid, or what stands in its place when there is no card to show.
    @ViewBuilder
    private func content(_ state: MobileState, _ labels: [UInt64: TabLabel], _ area: CGSize, pageWidth: CGFloat) -> some View {
        let filter = query.trimmingCharacters(in: .whitespacesAndNewlines).lowercased()
        let shown = filter.isEmpty ? state.tabs : state.tabs.filter { tab in
            guard let name = labels[tab.id] else { return false }
            return "\(name.title) \(name.host)".lowercased().contains(filter)
        }
        if shown.isEmpty {
            SwitcherEmpty(filtering: !filter.isEmpty, privateMode: state.privateMode)
        } else {
            let actions = TabGridActions(
                select: { select($0) },
                close: { store.closeTab($0) },
                moveToStart: { moveToStart($0) },
                duplicate: { store.duplicateTab($0) },
                menu: { openCardMenu($0, $1) }
            )
            let input = TabLayoutInput(
                tabs: shown, labels: labels, activeId: state.active?.id, previews: store.previews, size: area, pageWidth: pageWidth,
                actions: actions)
            switch prefs.tabLayout {
            case .grid:
                TabGrid(
                    tabs: shown, labels: labels, activeId: state.active?.id, previews: store.previews,
                    size: area, pageWidth: pageWidth, actions: actions
                )
            case .list: TabList(input: input)
            case .stack: TabStack(input: input)
            case .carousel: TabCarousel(input: input)
            }
        }
    }

    private func select(_ id: UInt64) {
        store.selectTab(id)
        onClose()
    }

    private func moveToStart(_ id: UInt64) {
        guard let first = store.state.tabs.first, first.id != id else { return }
        store.moveTab(id, before: first.id)
    }

    private func toggleSearch() {
        searching.toggle()
        if !searching { query = "" }
    }

    // MARK: the menus

    private func openMainMenu(_ anchor: CGRect) {
        mainAnchor = anchor
        closedTabs = store.browser.recentlyClosed()
        mainOpen = true
    }

    private func openCardMenu(_ tab: MobileTab, _ anchor: CGRect) {
        cardMenu = CardMenu(tab: tab, anchor: anchor)
        cardOpen = true
    }

    /// The menu of the round button: close all, and the tabs that were closed last.
    private func mainMenu(_ state: MobileState) -> some View {
        SwitcherPop(open: mainOpen, anchor: mainAnchor, onDismiss: { mainOpen = false }) {
            SwitcherPopItem(label: t("tabs_view_menu"), icon: "grid") {
                mainOpen = false
                choosingLayout = true
            }
            SwitcherPopRule()
            SwitcherPopItem(
                label: t(state.privateMode ? "switcher_close_all_private" : "tabs_close_all"),
                icon: "trash", enabled: !state.tabs.isEmpty, danger: !state.tabs.isEmpty, count: String(state.tabs.count)
            ) {
                mainOpen = false
                question = CloseAllQuestion(
                    title: t(state.privateMode ? "tabs_close_all_private_title" : "tabs_close_all_title"),
                    message: tplural(state.privateMode ? "tabs_close_all_private_message" : "tabs_close_all_message", state.tabs.count)
                )
                asking = true
            }
            if !closedTabs.isEmpty {
                SwitcherPopRule()
                SwitcherPopHeading(t("tabs_reopen_closed"))
                ForEach(Array(closedTabs.prefix(MOST_CLOSED_SHOWN)), id: \.index) { closed in
                    SwitcherPopItem(label: closed.title.isEmpty ? closed.address : closed.title, icon: "undo") {
                        mainOpen = false
                        store.reopenClosedTab(index: closed.index)
                        onClose()
                    }
                }
            }
        }
    }

    /// The menu of one card, opened by a long press on it. It is in the tree before it opens, with nothing in it.
    private func cardMenuPop(_ state: MobileState) -> some View {
        SwitcherPop(open: cardOpen, anchor: cardMenu?.anchor ?? .zero, onDismiss: { cardOpen = false }) {
            if let menu = cardMenu {
                if let first = state.tabs.first?.id, first != menu.tab.id {
                    SwitcherPopItem(label: t("tabs_move_to_start"), icon: "fill") {
                        cardOpen = false
                        moveToStart(menu.tab.id)
                    }
                }
                if !menu.tab.isStartPage {
                    SwitcherPopItem(label: t("ios_tabs_duplicate"), icon: "copy") {
                        cardOpen = false
                        store.duplicateTab(menu.tab.id)
                    }
                }
                SwitcherPopItem(label: t("common_close"), icon: "x") {
                    cardOpen = false
                    store.closeTab(menu.tab.id)
                }
            }
        }
    }

    // MARK: the question

    /// The question that rises from the bottom (`confirmSheet`): a title, a message and two buttons, the first one in the
    /// danger colour. It closes at once, and the tabs close as it slides away.
    private var closeAllSheet: some View {
        VStack(alignment: .leading, spacing: 0) {
            VStack(alignment: .leading, spacing: 6) {
                SwitcherText(question.title, size: 20, weight: 700, color: sid.ink, spacing: -0.02)
                SwitcherText(question.message, size: 14, color: sid.muted, line: 1.55)
            }
            .padding(EdgeInsets(top: 4, leading: 4, bottom: 6, trailing: 4))
            SheetButton(t("tabs_close_all"), kind: .danger) {
                asking = false
                store.closeAllTabs()
            }
            .padding(.top, 16)
            SheetButton(t("common_cancel")) { asking = false }
                .padding(.top, 10)
        }
    }
}
