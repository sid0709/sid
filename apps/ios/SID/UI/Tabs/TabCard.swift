import SwiftUI

/// What a tab is called on its card, and the host its tile is made from (empty for the start page).
struct TabLabel: Equatable {
    let title: String
    let host: String

    /// The name of `tab`: its page's title, else its host, else its address; the start page and a tab with nothing to show
    /// have names of their own.
    init(_ tab: MobileTab) {
        let host = tab.isStartPage ? "" : displayHost(address: tab.address)
        self.host = host
        if tab.isStartPage {
            title = t("tabs_new_tab_title")
        } else if !tab.title.isEmpty {
            title = tab.title
        } else if !host.isEmpty {
            title = host
        } else if !tab.address.isEmpty {
            title = tab.address
        } else {
            title = t("common_untitled")
        }
    }
}

/// What a card can do. `moveToStart` and `duplicate` are nil where they make no sense: the tab is first already, or it
/// has no page to copy.
struct TabCardActions {
    let select: () -> Void
    let close: () -> Void
    let moveToStart: (() -> Void)?
    let duplicate: (() -> Void)?
    /// What the card's menu (a long press) offers besides closing the tab.
    let menu: TabCardMenu
    /// Tells the grid that a card is being dragged sideways (so that it stops scrolling) or has been let go.
    let swiping: (Bool) -> Void
}

/// What a card's menu offers for its tab besides closing it, each nil where it makes no sense: moving the tab to the
/// start or the end of all the tabs, a copy of it, putting it in a group or taking it out of one.
struct TabCardMenu {
    var moveToStart: (() -> Void)?
    var moveToEnd: (() -> Void)?
    var duplicate: (() -> Void)?
    var addToGroup: (() -> Void)?
    var removeFromGroup: (() -> Void)?
}

/// A card dragged sideways: how far it is, and with that how much it tilts and fades (the design's `bindCard`).
private struct CardSwipe {
    var x: CGFloat = 0
    var tilt: CGFloat = 0
    var alpha: CGFloat = 1

    /// Puts the card `dx` pt from where it rests: it tilts a degree for every 36 pt and fades out over 240 pt.
    mutating func follow(_ dx: CGFloat) {
        x = dx
        tilt = dx / 36
        alpha = 1 - min(0.85, abs(dx) / 240)
    }
}

/// One card of the tab switcher (`.card`): the page's tile and name with a close button, then its picture. A tap selects
/// the tab; a long press lifts it into the system's context menu, the page made large above the menu as Safari shows a
/// tab; a swipe sideways closes it: let go past 96 pt, or fast, it flies off and the tab closes; otherwise it springs back. The active card has a ring in the
/// brand colour and is marked selected for screen readers.
struct TabCard: View {
    /// What a card looks like: the grid's card (a title row over a picture), or a row (a small picture, the name and the host).
    enum Shape { case card, row }

    @Environment(\.sid) private var sid
    let tab: MobileTab
    let label: TabLabel
    let active: Bool
    let preview: UIImage?
    let pageWidth: CGFloat
    let actions: TabCardActions
    var shape = Shape.card
    /// How much taller than wide the picture of a card is.
    var ratio: CGFloat = 1.3
    /// A sideways swipe closes the card; off where a sideways swipe means something else (a row of cards to page through).
    var swipeToClose = true
    /// The group the tab is in: its tag lies on the picture (on the grid's card) or under the name (in a row).
    var group: TabGroupBadge?

    private enum Mode { case idle, horizontal, ignored }

    @State private var swipe = CardSwipe()
    @State private var mode = Mode.idle
    @GestureState private var live = false

    /// How far a finger goes before it is a drag (the design's `slop`).
    private let slop: CGFloat = 9

    var body: some View {
        let shape = RoundedRectangle(cornerRadius: 20)
        ZStack(alignment: self.shape == .row ? .trailing : .topTrailing) {
            face
            .background(sid.card)
            .clipShape(shape)
            .contentShape(shape)
            .onTapGesture(perform: actions.select)
            .contentShape(.contextMenuPreview, shape)
            .contextMenu {
                menuItems
            } preview: {
                // The preview is drawn apart from the switcher: it is handed the look in force.
                CardMenuPreview(tab: tab, label: label, preview: preview, pageWidth: pageWidth).environment(\.sid, sid)
            }
            .simultaneousGesture(
                DragGesture(minimumDistance: slop)
                    .updating($live) { _, state, _ in state = true }
                    .onChanged { if swipeToClose { follow($0) } }
                    .onEnded { if swipeToClose { settle($0) } }
            )
            .accessibilityElement(children: .ignore)
            .accessibilityLabel(label.title)
            .accessibilityValue(spokenState)
            .accessibilityAddTraits(active ? [.isButton, .isSelected] : .isButton)
            .accessibilityAction(.default, actions.select)
            .accessibilityAction(named: t("tabs_move_to_start"), actions.moveToStart)
            .accessibilityAction(named: t("ios_tabs_duplicate"), actions.duplicate)
            .accessibilityAction(named: t("common_close"), actions.close)
            Button(action: actions.close) {
                SidIcon("x", size: 16, tint: sid.muted).frame(width: 36, height: 36)
            }
            .buttonStyle(SwitcherPress(shape: Circle(), pressed: sid.pill))
            .padding(.top, self.shape == .row ? 0 : 2)
            .padding(.trailing, self.shape == .row ? 8 : 3)
            .accessibilityLabel(t("tabs_close_tab", label.title))
        }
        // Resting: `0 0 0 1px line, 0 4px 14px rgba(10,20,40,.07)`. Active: `0 0 0 2.5px brand, 0 8px 20px rgba(10,20,40,.14)`.
        .background {
            SwitcherSurface(
                fill: sid.card, radius: 20,
                shade: rgba(10, 20, 40, active ? 0.14 : 0.07), blur: active ? 20 : 14, dy: active ? 8 : 4,
                ring: active ? sid.brand : sid.line, width: active ? 2.5 : 1
            )
        }
        .animation(.cssEase(0.2), value: active)
        .rotationEffect(.degrees(swipe.tilt))
        .offset(x: swipe.x)
        .opacity(swipe.alpha)
        .onChange(of: live) { _, now in if !now && mode != .idle { cancel() } }
    }

    /// The inside of the card: the grid's title row over the picture, or a row with a small picture beside the name.
    @ViewBuilder
    private var face: some View {
        switch shape {
        case .card:
            VStack(spacing: 0) {
                CardHead(label: label)
                TabThumb(tab: tab, label: label, preview: preview, pageWidth: pageWidth, ratio: ratio)
                    .overlay(alignment: .bottomLeading) {
                        if let group { TabGroupTag(badge: group).padding(8).transition(.scale.combined(with: .opacity)) }
                    }
            }
        case .row:
            HStack(spacing: 12) {
                TabThumb(tab: tab, label: label, preview: preview, pageWidth: pageWidth)
                    .frame(width: 64)
                    .clipShape(RoundedRectangle(cornerRadius: 13, style: .continuous))
                VStack(alignment: .leading, spacing: 3) {
                    SwitcherText(label.title, size: 15, weight: 650, color: sid.ink, maxLines: 1)
                    if !label.host.isEmpty { SwitcherText(label.host, size: 12.5, color: sid.muted, maxLines: 1) }
                    if let group { TabGroupTag(badge: group).padding(.top, 3) }
                }
                .frame(maxWidth: .infinity, alignment: .leading)
                Color.clear.frame(width: 44, height: 36)
            }
            .padding(8)
        }
    }

    /// The card's menu, the system's: moving the tab, a copy of it, its group, and closing it.
    @ViewBuilder
    private var menuItems: some View {
        let menu = actions.menu
        Section {
            if let move = menu.moveToStart {
                Button(action: move) { Label(t("tabs_move_to_start"), systemImage: "arrow.up.to.line") }
            }
            if let move = menu.moveToEnd {
                Button(action: move) { Label(t("ios_tx_move_to_end"), systemImage: "arrow.down.to.line") }
            }
            if let copy = menu.duplicate {
                Button(action: copy) { Label(t("ios_tabs_duplicate"), systemImage: "plus.square.on.square") }
            }
        }
        Section {
            if let add = menu.addToGroup {
                Button(action: add) { Label(t("ios_tx_add_to_group"), systemImage: "folder.badge.plus") }
            }
            if let remove = menu.removeFromGroup {
                Button(action: remove) { Label(t("ios_tx_group_remove"), systemImage: "folder.badge.minus") }
            }
        }
        Section {
            Button(role: .destructive, action: actions.close) { Label(t("common_close"), systemImage: "xmark") }
        }
    }

    /// What a screen reader adds to the name: that the tab is private, and that it is the one in front.
    private var spokenState: String {
        [tab.private ? t("ios_tab_card_private") : nil, group?.name, active ? t("ios_tab_card_selected") : nil]
            .compactMap { $0 }
            .joined(separator: ", ")
    }

    // MARK: swiping

    /// The drag without the slop, so that the card starts to move from where the slop was crossed.
    private func past(_ dx: CGFloat) -> CGFloat { dx > 0 ? max(0, dx - slop) : min(0, dx + slop) }

    private func follow(_ drag: DragGesture.Value) {
        if mode == .idle {
            // Decided once per drag: sideways (the design's `axis`), or left to the grid's scrolling.
            let across = abs(drag.translation.width)
            mode = across > abs(drag.translation.height) * 1.15 ? .horizontal : .ignored
            if mode == .horizontal { actions.swiping(true) }
        }
        guard mode == .horizontal else { return }
        swipe.follow(past(drag.translation.width))
    }

    private func settle(_ drag: DragGesture.Value) {
        defer { mode = .idle }
        guard mode == .horizontal else { return }
        actions.swiping(false)
        // The finger's speed in pt a second: the drag predicts where it would stop a quarter of a second on.
        let speed = (drag.predictedEndTranslation.width - drag.translation.width) * 4
        if abs(swipe.x) <= 96 && abs(speed) <= 550 {
            withAnimation(.agSpring(0.3)) { swipe = CardSwipe() }
            return
        }
        let side: CGFloat = swipe.x > 0 ? 1 : -1
        withAnimation(.switcherEaseIn(0.22), completionCriteria: .logicallyComplete) {
            swipe.x = side * 340
            swipe.tilt = side * 14
            swipe.alpha = 0
        } completion: {
            actions.close()
        }
    }

    /// The drag was taken away from the card (the grid started to scroll, or the touch was cancelled): back to rest.
    private func cancel() {
        mode = .idle
        actions.swiping(false)
        withAnimation(.agSpring(0.3)) { swipe = CardSwipe() }
    }
}

/// The title row of a card (`.card-h`, 40 high): the site's small tile and its name. The close button is drawn over the
/// end of the row; the row leaves its place free (`closeRoom`).
private struct CardHead: View {
    @Environment(\.sid) private var sid
    let label: TabLabel
    var closeRoom = true

    var body: some View {
        HStack(spacing: 7) {
            SiteFav(host: label.host, label: label.host, size: 18, radius: 6, fontSize: 10)
            SwitcherText(label.title, size: 12.5, weight: 650, color: sid.ink, maxLines: 1)
                .frame(maxWidth: .infinity, alignment: .leading)
            if closeRoom { Color.clear.frame(width: 36, height: 36) }
        }
        .padding(.leading, 10)
        .padding(.trailing, closeRoom ? 3 : 10)
        .frame(height: 40)
    }
}

/// What a card's menu lifts out of the switcher: the card made large, its title row over its page, as Safari shows the tab
/// its menu acts on. As wide as fits beside the screen's edges, 320 pt at most.
private struct CardMenuPreview: View {
    @Environment(\.sid) private var sid
    let tab: MobileTab
    let label: TabLabel
    let preview: UIImage?
    let pageWidth: CGFloat

    var body: some View {
        let width = max(220, min(320, pageWidth - 64))
        VStack(spacing: 0) {
            CardHead(label: label, closeRoom: false)
            TabThumb(tab: tab, label: label, preview: preview, pageWidth: pageWidth)
        }
        .frame(width: width, height: 40 + width * 1.3)
        .background(sid.card)
    }
}

private extension View {
    /// A named action for a screen reader, when there is something to do.
    @ViewBuilder
    func accessibilityAction(named name: String, _ action: (() -> Void)?) -> some View {
        if let action {
            accessibilityAction(named: Text(name), action)
        } else {
            self
        }
    }
}
