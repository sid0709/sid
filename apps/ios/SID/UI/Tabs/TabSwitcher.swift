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
    @State private var closedTabs: [MobileClosedTab] = []
    @State private var cardOpen = false
    @State private var cardMenu: CardMenu?
    @State private var asking = false
    @State private var question = CloseAllQuestion()
    @State private var showAgent = false
    @State private var choosingLayout = false
    /// The group whose cards are shown (nil: all), the tab being put in a group, the group being edited, and the other sheets.
    @State private var groupFilter: UUID?
    @State private var grouping: MobileTab?
    @State private var groupingOpen = false
    @State private var editedGroup: TabGroup?
    @State private var editingGroup = false
    @State private var showArchive = false
    /// The cards wiggle and can be dragged onto one another.
    @State private var rearranging = false
    @ObservedObject private var prefs = ChromePrefs.shared

    /// The grid and the list can be rearranged; the stack and the carousel have no room to drop a card on another.
    private var canRearrange: Bool { prefs.tabLayout == .grid || prefs.tabLayout == .list }

    var body: some View {
        let state = store.state
        let extras = store.tabExtras
        let labels = Dictionary(state.tabs.map { ($0.id, TabLabel($0)) }, uniquingKeysWith: { first, _ in first })
        GeometryReader { root in
            ZStack(alignment: .bottom) {
                VStack(spacing: 0) {
                    SwitcherHead(
                        searching: searching, query: $query, privateMode: state.privateMode,
                        normalCount: Int(state.normalCount), privateCount: Int(state.privateCount),
                        onSetPrivate: { store.setPrivateMode($0) }, onOpenAgent: { showAgent = true },
                        menuItems: { mainMenuItems(state) }
                    )
                    if !state.privateMode && !extras.groups.isEmpty {
                        TabGroupBar(extras: extras, selection: $groupFilter, total: state.tabs.count, onEdit: { edit($0) })
                            .transition(.move(edge: .top).combined(with: .opacity))
                    }
                    if rearranging && canRearrange {
                        TabReorderBanner { withAnimation(.sidGlass) { rearranging = false } }
                    }
                    GeometryReader { area in
                        content(state, labels, area.size, pageWidth: root.size.width + root.safeAreaInsets.leading + root.safeAreaInsets.trailing)
                    }
                }
                .frame(maxWidth: CONTENT_MAX_WIDTH)
                .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .top)
                .animation(.sidGlass, value: extras.groups.isEmpty)
                .animation(.sidGlass, value: rearranging)
                SwitcherFoot(
                    privateMode: state.privateMode,
                    onSearch: toggleSearch,
                    onNewTab: { store.openTab("", inPrivate: state.privateMode) },
                    onDone: onClose
                )
                cardMenuPop(state)
            }
            .coordinateSpace(.named(switcherSpace))
        }
        .background(sid.bg.ignoresSafeArea())
        // The menu is the system's and has no moment of opening, so the closed tabs it lists are kept up to date instead.
        .onAppear { closedTabs = store.browser.recentlyClosed() }
        .onChange(of: store.state.tabs.map(\.id)) { _, _ in closedTabs = store.browser.recentlyClosed() }
        .onChange(of: store.state.privateMode) { _, _ in closedTabs = store.browser.recentlyClosed() }
        .sidSheet(isPresented: $asking, label: question.title) { closeAllSheet }
        .sidSheet(isPresented: $choosingLayout, label: t("tabs_view_title")) { TabLayoutSheet() }
        .sidSheet(isPresented: $groupingOpen, label: t("ios_tx_group_sheet_title")) {
            if let tab = grouping { TabGroupSheet(extras: store.tabExtras, tab: tab) }
        }
        .sidSheet(isPresented: $editingGroup, label: t("ios_tx_group_edit")) {
            if let group = editedGroup { TabGroupEditSheet(extras: store.tabExtras, group: group) }
        }
        .sidSheet(isPresented: $showArchive, label: t("ios_tx_archive_title")) { TabArchiveSheet(extras: store.tabExtras) }
        .fullScreenCover(isPresented: $showAgent) { AgentDemoView(scene: .home, onClose: { showAgent = false }) }
        .accessibilityElement(children: .contain)
        .accessibilityLabel(t("ios_tabs_title"))
    }

    // MARK: the cards

    /// The grid, or what stands in its place when there is no card to show.
    @ViewBuilder
    private func content(_ state: MobileState, _ labels: [UInt64: TabLabel], _ area: CGSize, pageWidth: CGFloat) -> some View {
        let extras = store.tabExtras
        let filtering = !query.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty || shownGroup(state) != nil
        let shown = visibleTabs(state, labels)
        if shown.isEmpty {
            SwitcherEmpty(filtering: filtering, privateMode: state.privateMode)
        } else {
            let actions = TabGridActions(
                select: { select($0) },
                close: { store.closeTab($0) },
                moveToStart: { moveToStart($0) },
                duplicate: { store.duplicateTab($0) },
                menu: { openCardMenu($0, $1) },
                group: { id in extras.group(of: id).map { TabGroupBadge(name: $0.name, color: $0.color) } },
                reordering: rearranging && canRearrange,
                drop: { extras.move($0, onto: $1) }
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

    /// The cards to show: those the search finds and, with a group chosen, those of the group.
    private func visibleTabs(_ state: MobileState, _ labels: [UInt64: TabLabel]) -> [MobileTab] {
        let filter = query.trimmingCharacters(in: .whitespacesAndNewlines).lowercased()
        var tabs = filter.isEmpty ? state.tabs : state.tabs.filter { tab in
            guard let name = labels[tab.id] else { return false }
            return "\(name.title) \(name.host)".lowercased().contains(filter)
        }
        if let group = shownGroup(state) { tabs = tabs.filter { store.tabExtras.membership[$0.id] == group } }
        return tabs
    }

    /// The group whose cards are shown: the one chosen, if it is still there (regular tabs only).
    private func shownGroup(_ state: MobileState) -> UUID? {
        guard !state.privateMode, let id = groupFilter, store.tabExtras.groups.contains(where: { $0.id == id }) else { return nil }
        return id
    }

    private func select(_ id: UInt64) {
        store.selectTab(id)
        onClose()
    }

    private func edit(_ group: TabGroup) {
        editedGroup = group
        editingGroup = true
    }

    /// A new group with the next colour, ready to be named.
    private func newGroup() {
        let extras = store.tabExtras
        let colors = TabGroupColor.allCases
        edit(extras.createGroup(name: "", color: colors[extras.groups.count % colors.count]))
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

    private func openCardMenu(_ tab: MobileTab, _ anchor: CGRect) {
        cardMenu = CardMenu(tab: tab, anchor: anchor)
        cardOpen = true
    }

    /// The items of the round button's menu, a system menu: how the tabs are shown, groups and the archive, close all, and
    /// the tabs that were closed last.
    @ViewBuilder
    private func mainMenuItems(_ state: MobileState) -> some View {
        Section {
            Button { choosingLayout = true } label: {
                Label(t("tabs_view_menu"), systemImage: "square.grid.2x2")
            }
            if canRearrange && state.tabs.count > 1 {
                Button { withAnimation(.sidGlass) { rearranging = true } } label: {
                    Label(t("ios_tx_rearrange"), systemImage: "arrow.up.and.down.and.arrow.left.and.right")
                }
            }
            if !state.privateMode {
                Button { newGroup() } label: {
                    Label(t("ios_tx_new_group"), systemImage: "folder.badge.plus")
                }
                Button { showArchive = true } label: {
                    Label(t("ios_tx_archive_title"), systemImage: "archivebox")
                }
                .badge(store.tabExtras.archive.count)
            }
        }
        Section {
            Button(role: .destructive) { askCloseAll(state) } label: {
                Label(t(state.privateMode ? "switcher_close_all_private" : "tabs_close_all"), systemImage: "trash")
            }
            .badge(state.tabs.count)
            .disabled(state.tabs.isEmpty)
        }
        if !closedTabs.isEmpty {
            Section(t("tabs_reopen_closed")) {
                ForEach(Array(closedTabs.prefix(MOST_CLOSED_SHOWN)), id: \.index) { closed in
                    Button {
                        store.reopenClosedTab(index: closed.index)
                        onClose()
                    } label: {
                        Label(closed.title.isEmpty ? closed.address : closed.title, systemImage: "arrow.uturn.backward")
                    }
                }
            }
        }
    }

    /// Asks before closing every tab of the set in front. What the question says is fixed now, so it does not change as
    /// the tabs close.
    private func askCloseAll(_ state: MobileState) {
        question = CloseAllQuestion(
            title: t(state.privateMode ? "tabs_close_all_private_title" : "tabs_close_all_title"),
            message: tplural(state.privateMode ? "tabs_close_all_private_message" : "tabs_close_all_message", state.tabs.count)
        )
        asking = true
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
                if let last = state.tabs.last?.id, last != menu.tab.id {
                    SwitcherPopItem(label: t("ios_tx_move_to_end"), icon: "arrow-r") {
                        cardOpen = false
                        store.tabExtras.moveToEnd(menu.tab.id)
                    }
                }
                if !menu.tab.isStartPage {
                    SwitcherPopItem(label: t("ios_tabs_duplicate"), icon: "copy") {
                        cardOpen = false
                        store.duplicateTab(menu.tab.id)
                    }
                }
                if !menu.tab.isStartPage && !menu.tab.private {
                    SwitcherPopItem(label: t("ios_tx_add_to_group"), icon: "folder") {
                        cardOpen = false
                        grouping = menu.tab
                        groupingOpen = true
                    }
                    if store.tabExtras.membership[menu.tab.id] != nil {
                        SwitcherPopItem(label: t("ios_tx_group_remove"), icon: "x") {
                            cardOpen = false
                            store.tabExtras.assign(menu.tab.id, to: nil)
                        }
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
