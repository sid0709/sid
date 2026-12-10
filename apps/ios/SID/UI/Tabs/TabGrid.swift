import SwiftUI

/// A window at least this wide (in pt) gets as many columns as fit; a narrower one always gets two, as the design has.
private let WIDE_WIDTH: CGFloat = 600

/// What the grid's cards can do, each call told which tab it is for.
struct TabGridActions {
    let select: (UInt64) -> Void
    let close: (UInt64) -> Void
    let moveToStart: (UInt64) -> Void
    let duplicate: (UInt64) -> Void
    /// What a tab's card menu offers besides closing it.
    let menu: (MobileTab) -> TabCardMenu
    /// The group a tab is in, for the tag on its card.
    var group: (UInt64) -> TabGroupBadge? = { _ in nil }
    /// The cards are being rearranged: each can be picked up (`pickUp`) and carried over the others, taking the place of each
    /// it comes over (`carry` is told the carried tab and the other), until it is let go (`putDown`).
    var reordering = false
    /// The tab whose card is being carried.
    var carried: UInt64? = nil
    var pickUp: (UInt64) -> Void = { _ in }
    var carry: (UInt64, UInt64) -> Void = { _, _ in }
    var putDown: () -> Void = {}
}

extension TabGridActions {
    /// One tab's card, with what the card can do wired to these actions. Every way of laying the tabs out builds its cards here.
    func card(
        _ tab: MobileTab, in tabs: [MobileTab], labels: [UInt64: TabLabel], activeId: UInt64?, previews: [UInt64: UIImage],
        pageWidth: CGFloat, shape: TabCard.Shape = .card, ratio: CGFloat = 1.3, swipeToClose: Bool = true,
        closeAxis: Axis = .horizontal, swiping: @escaping (Bool) -> Void
    ) -> TabCard {
        let first = tabs.first?.id
        return TabCard(
            tab: tab,
            label: labels[tab.id] ?? TabLabel(tab),
            active: tab.id == activeId,
            preview: previews[tab.id],
            pageWidth: pageWidth,
            actions: TabCardActions(
                select: { select(tab.id) },
                close: { close(tab.id) },
                moveToStart: first == tab.id ? nil : { moveToStart(tab.id) },
                duplicate: tab.isStartPage ? nil : { duplicate(tab.id) },
                menu: menu(tab),
                swiping: swiping
            ),
            shape: shape, ratio: ratio, swipeToClose: swipeToClose, closeAxis: closeAxis, group: group(tab.id)
        )
    }
}

/// The cards (`.sw-grid`): two columns on a phone, 14 pt from the sides and 12 across, 14 between rows; as many columns as
/// fit, 180 pt wide at least, on a wide screen. Opening the switcher shows the active card: when it is not in view, the
/// grid starts there. A card comes and goes growing and fading, and the others glide on a spring into the place it leaves.
struct TabGrid: View {
    let tabs: [MobileTab]
    let labels: [UInt64: TabLabel]
    let activeId: UInt64?
    let previews: [UInt64: UIImage]
    /// The size of the area the grid fills.
    let size: CGSize
    let pageWidth: CGFloat
    let actions: TabGridActions

    /// A card is being dragged sideways: the grid does not scroll while it is.
    @State private var swiping = false

    private var wide: Bool { size.width >= WIDE_WIDTH }

    private var columns: [GridItem] {
        wide
            ? [GridItem(.adaptive(minimum: 180), spacing: 12)]
            : [GridItem(.flexible(), spacing: 12), GridItem(.flexible(), spacing: 12)]
    }

    var body: some View {
        ScrollViewReader { reader in
            ScrollView {
                LazyVGrid(columns: columns, spacing: 14) {
                    ForEach(tabs, id: \.id) { tab in
                        card(tab).transition(.tabCard)
                    }
                }
                // The foot lies over the last row, and the row may be scrolled clear of it, 34 pt over.
                .padding(EdgeInsets(top: 10, leading: 14, bottom: SwitcherFootMetrics.height + 34, trailing: 14))
                .animation(.tabReflow, value: tabs.map(\.id))
            }
            .scrollIndicators(.hidden)
            .scrollDisabled(swiping)
            .scrollDismissesKeyboard(.interactively)
            .onAppear { reveal(with: reader) }
        }
    }

    private func card(_ tab: MobileTab) -> some View {
        actions.card(
            tab, in: tabs, labels: labels, activeId: activeId, previews: previews, pageWidth: pageWidth,
            swiping: { swiping = $0 }
        )
        .tabReorderable(tab: tab.id, label: labels[tab.id] ?? TabLabel(tab), picture: previews[tab.id], actions: actions)
    }

    /// Brings the active card into view if the foot or the screen's edge hides it: the card goes to the top.
    private func reveal(with reader: ScrollViewProxy) {
        guard let activeId, let index = tabs.firstIndex(where: { $0.id == activeId }) else { return }
        let perRow = wide ? max(1, Int((size.width - 28 + 12) / (180 + 12))) : 2
        let cardWidth = (size.width - 28 - CGFloat(perRow - 1) * 12) / CGFloat(perRow)
        let cardHeight = 40 + cardWidth * 1.3
        let bottom = 10 + CGFloat(index / perRow + 1) * cardHeight + CGFloat(index / perRow) * 14
        guard bottom > size.height - SwitcherFootMetrics.height else { return }
        // The grid has not been laid out yet.
        DispatchQueue.main.async { reader.scrollTo(activeId, anchor: .top) }
    }
}

/// What the grid says when it has no card (`.sw-empty`): no match for a search, no private tab, or no tab.
struct SwitcherEmpty: View {
    @Environment(\.sid) private var sid
    let filtering: Bool
    let privateMode: Bool

    var body: some View {
        VStack(spacing: 0) {
            if filtering {
                title(t("switcher_no_matches"))
            } else if privateMode {
                SidIcon("mask", size: 44, tint: sid.accent)
                title(t("tabs_empty_private_title")).padding(.top, 14)
                SwitcherText(t("tabs_empty_private_message"), size: 14, color: sid.muted, line: 1.6, align: .center)
                    .padding(.top, 4)
            } else {
                title(t("tabs_empty_regular"))
            }
        }
        .padding(.horizontal, 40)
        .padding(.top, 74)
        .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .top)
    }

    private func title(_ text: String) -> some View {
        SwitcherText(text, size: 17, weight: 700, color: sid.ink, line: 1.6, align: .center)
    }
}
