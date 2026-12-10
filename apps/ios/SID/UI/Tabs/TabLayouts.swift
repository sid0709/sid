import SwiftUI

// The other ways to lay the open tabs out, besides the grid: a list of rows, a stack of overlapping cards that scrolls
// up and down (as Samsung Internet shows tabs), and a row of big cards to swipe through, with the tabs as small pictures
// under it (as Opera shows them). They are given what the grid is given and build their cards the same way.

/// What every layout is handed.
struct TabLayoutInput {
    let tabs: [MobileTab]
    let labels: [UInt64: TabLabel]
    let activeId: UInt64?
    let previews: [UInt64: UIImage]
    let size: CGSize
    let pageWidth: CGFloat
    let actions: TabGridActions

    func card(
        _ tab: MobileTab, shape: TabCard.Shape = .card, ratio: CGFloat = 1.3, swipeToClose: Bool = true,
        closeAxis: Axis = .horizontal, swiping: @escaping (Bool) -> Void = { _ in }
    ) -> TabCard {
        actions.card(
            tab, in: tabs, labels: labels, activeId: activeId, previews: previews, pageWidth: pageWidth, shape: shape, ratio: ratio,
            swipeToClose: swipeToClose, closeAxis: closeAxis, swiping: swiping)
    }
}

/// One row per tab, a card wide, 99 pt tall: a small picture, the name and the host, and the close button.
struct TabList: View {
    let input: TabLayoutInput
    @State private var swiping = false

    var body: some View {
        ScrollView {
            VStack(spacing: 10) {
                ForEach(input.tabs, id: \.id) { tab in
                    input.card(tab, shape: .row, swiping: { swiping = $0 })
                        .tabReorderable(
                            tab: tab.id, label: input.labels[tab.id] ?? TabLabel(tab), picture: input.previews[tab.id],
                            actions: input.actions)
                        .transition(.tabCard)
                }
            }
            .padding(EdgeInsets(top: 10, leading: 14, bottom: SwitcherFootMetrics.height + 34, trailing: 14))
            .animation(.tabReflow, value: input.tabs.map(\.id))
        }
        .scrollIndicators(.hidden)
        .scrollDisabled(swiping)
    }
}

/// The tabs as a stack: every card but the last shows only its title row, 56 pt of it, and the next card lies over the rest;
/// the last one is whole. It scrolls up and down; a tap on a card opens it, a swipe sideways closes it. A card going out at
/// the top shrinks a little and leans back, as the cards of a deck do, so that the stack has depth as it moves.
struct TabStack: View {
    @Environment(\.accessibilityReduceMotion) private var calm
    let input: TabLayoutInput
    @State private var swiping = false

    private let peek: CGFloat = 56
    private let ratio: CGFloat = 0.95

    var body: some View {
        let width = input.size.width - 28
        let cardHeight = 40 + width * ratio
        ScrollView {
            VStack(spacing: peek - cardHeight) {
                ForEach(Array(input.tabs.enumerated()), id: \.element.id) { index, tab in
                    input.card(tab, ratio: ratio, swiping: { swiping = $0 })
                        .visualEffect { [calm] card, proxy in
                            // 0 while the card's top is in view, 1 once it is 220 pt above the top of the stack (always 0
                            // when motion is reduced).
                            let gone = calm ? 0 : min(max(-proxy.frame(in: .scrollView).minY / 220, 0), 1)
                            return card
                                .scaleEffect(1 - gone * 0.07, anchor: .bottom)
                                .rotation3DEffect(.degrees(gone * 12), axis: (x: 1, y: 0, z: 0), anchor: .bottom, perspective: 0.6)
                        }
                        .zIndex(Double(index))
                        .transition(.tabCard)
                }
            }
            .padding(EdgeInsets(top: 12, leading: 14, bottom: SwitcherFootMetrics.height + 34, trailing: 14))
            .animation(.tabReflow, value: input.tabs.map(\.id))
        }
        .scrollIndicators(.hidden)
        .scrollDisabled(swiping)
        .defaultScrollAnchor(.bottom)
    }
}

/// Big cards in a row, one in the middle with its neighbours showing at the edges, the card in front there first; a swipe
/// sideways pages to the next, a swipe up closes the one in the middle (it follows the finger, as the cards of the grid do
/// sideways) and its neighbour slides into its place. Under the row the tabs are small pictures, the one in the middle
/// ringed; the strip keeps it in view, and each card that comes to the middle ticks, as the wheels of a picker do.
struct TabCarousel: View {
    @Environment(\.sid) private var sid
    let input: TabLayoutInput
    /// The tab whose card is in the middle.
    @State private var current: UInt64?
    @State private var swiping = false

    init(input: TabLayoutInput) {
        self.input = input
        _current = State(initialValue: input.activeId ?? input.tabs.first?.id)
    }

    private var cardWidth: CGFloat { min(input.size.width * 0.72, 340) }

    var body: some View {
        VStack(spacing: 0) {
            Spacer(minLength: 0)
            ScrollViewReader { reader in
                cards.onAppear {
                    // (in case the row was laid out before its place was set)
                    guard let id = current else { return }
                    DispatchQueue.main.async { reader.scrollTo(id, anchor: .center) }
                }
            }
            strip.padding(.top, 22)
            Spacer(minLength: 0)
            Color.clear.frame(height: SwitcherFootMetrics.height + 10)
        }
        .animation(.tabReflow, value: input.tabs.map(\.id))
        .onChange(of: input.tabs.map(\.id)) { old, new in
            // The card in the middle was closed: its neighbour, sliding into its place, is the one in the middle now.
            guard let current, !new.contains(current), !new.isEmpty else { return }
            let index = old.firstIndex(of: current) ?? 0
            withAnimation(.tabReflow) { self.current = new[min(index, new.count - 1)] }
        }
        .sensoryFeedback(.selection, trigger: current) { old, new in old != nil && new != nil }
    }

    /// The row of big cards, paging one card at a time.
    private var cards: some View {
        ScrollView(.horizontal) {
            LazyHStack(spacing: 14) {
                ForEach(input.tabs, id: \.id) { tab in
                    input.card(tab, ratio: 1.45, closeAxis: .vertical, swiping: { swiping = $0 })
                        .frame(width: cardWidth)
                        .scrollTransition(axis: .horizontal) { card, phase in
                            card.scaleEffect(phase.isIdentity ? 1 : 0.9).opacity(phase.isIdentity ? 1 : 0.65)
                        }
                        .transition(.tabCard)
                        .id(tab.id)
                }
            }
            .scrollTargetLayout()
            .padding(.vertical, 6)
        }
        .contentMargins(.horizontal, (input.size.width - cardWidth) / 2, for: .scrollContent)
        .scrollTargetBehavior(.viewAligned)
        .scrollPosition(id: $current, anchor: .center)
        .scrollIndicators(.hidden)
        .scrollDisabled(swiping)
        // A card swiped up leaves the row's bounds on its way out: the row does not cut it off.
        .scrollClipDisabled()
        .frame(height: 40 + cardWidth * 1.45 + 12)
    }

    /// The tabs as pictures, 30 by 44, the one in the middle ringed; a tap brings one to the middle. The strip scrolls along
    /// to keep the ringed one in view.
    private var strip: some View {
        ScrollViewReader { reader in
            ScrollView(.horizontal, showsIndicators: false) {
                HStack(spacing: 8) {
                    ForEach(input.tabs, id: \.id) { tab in
                        let on = tab.id == (current ?? input.activeId)
                        Button {
                            withAnimation(.tabReflow) { current = tab.id }
                        } label: {
                            mini(tab)
                                .frame(width: 30, height: 44)
                                .clipShape(RoundedRectangle(cornerRadius: 6, style: .continuous))
                                .overlay(
                                    RoundedRectangle(cornerRadius: 6, style: .continuous)
                                        .strokeBorder(on ? sid.brand : sid.line, lineWidth: on ? 2 : 1))
                                .scaleEffect(on ? 1.08 : 1)
                                .animation(.tabSettle, value: on)
                        }
                        .buttonStyle(.plain)
                        .accessibilityLabel((input.labels[tab.id] ?? TabLabel(tab)).title)
                        .id(tab.id)
                    }
                }
                .padding(.horizontal, 20)
                .frame(minWidth: input.size.width)
            }
            .frame(height: 52)
            .onAppear { if let current { reader.scrollTo(current, anchor: .center) } }
            .onChange(of: current) { _, id in
                guard let id else { return }
                withAnimation(.tabReflow) { reader.scrollTo(id, anchor: .center) }
            }
        }
    }

    @ViewBuilder
    private func mini(_ tab: MobileTab) -> some View {
        let label = input.labels[tab.id] ?? TabLabel(tab)
        if tab.private {
            sid.wash.overlay(SidIcon("mask", size: 16, tint: sid.accent))
        } else if let preview = input.previews[tab.id], !tab.isStartPage {
            Image(uiImage: preview).resizable().aspectRatio(contentMode: .fill).frame(width: 30, height: 44, alignment: .top).clipped()
        } else {
            sid.card.overlay(SiteFav(host: label.host, label: label.host, size: 18, radius: 6, fontSize: 10))
        }
    }
}
