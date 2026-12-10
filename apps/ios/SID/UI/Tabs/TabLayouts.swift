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

    func card(_ tab: MobileTab, shape: TabCard.Shape = .card, ratio: CGFloat = 1.3, swipeToClose: Bool = true, swiping: @escaping (Bool) -> Void = { _ in }) -> TabCard {
        actions.card(
            tab, in: tabs, labels: labels, activeId: activeId, previews: previews, pageWidth: pageWidth, shape: shape, ratio: ratio,
            swipeToClose: swipeToClose, swiping: swiping)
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
                            on: input.actions.reordering, drop: input.actions.drop
                        )
                        .transition(.identity)
                }
            }
            .padding(EdgeInsets(top: 10, leading: 14, bottom: SwitcherFootMetrics.height + 34, trailing: 14))
            .animation(.agEase(0.34), value: input.tabs.map(\.id))
        }
        .scrollIndicators(.hidden)
        .scrollDisabled(swiping)
    }
}

/// The tabs as a stack: every card but the last shows only its title row, 56 pt of it, and the next card lies over the rest;
/// the last one is whole. It scrolls up and down; a tap on a card opens it, a swipe sideways closes it.
struct TabStack: View {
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
                        .zIndex(Double(index))
                        .transition(.identity)
                }
            }
            .padding(EdgeInsets(top: 12, leading: 14, bottom: SwitcherFootMetrics.height + 34, trailing: 14))
            .animation(.agEase(0.34), value: input.tabs.map(\.id))
        }
        .scrollIndicators(.hidden)
        .scrollDisabled(swiping)
        .defaultScrollAnchor(.bottom)
    }
}

/// Big cards in a row, one in the middle with its neighbours showing at the edges; a swipe sideways pages to the next, a
/// swipe up closes the one in the middle. Under the row the tabs are small pictures, the one in the middle ringed.
struct TabCarousel: View {
    @Environment(\.sid) private var sid
    let input: TabLayoutInput
    @State private var current: UInt64?

    private var cardWidth: CGFloat { min(input.size.width * 0.72, 340) }

    var body: some View {
        VStack(spacing: 0) {
            Spacer(minLength: 0)
            ScrollView(.horizontal) {
                LazyHStack(spacing: 14) {
                    ForEach(input.tabs, id: \.id) { tab in
                        input.card(tab, ratio: 1.45, swipeToClose: false)
                            .frame(width: cardWidth)
                            .simultaneousGesture(closeUp(tab.id))
                            .scrollTransition(axis: .horizontal) { card, phase in
                                card.scaleEffect(phase.isIdentity ? 1 : 0.9).opacity(phase.isIdentity ? 1 : 0.65)
                            }
                            .id(tab.id)
                    }
                }
                .scrollTargetLayout()
                .padding(.vertical, 6)
            }
            .contentMargins(.horizontal, (input.size.width - cardWidth) / 2, for: .scrollContent)
            .scrollTargetBehavior(.viewAligned)
            .scrollPosition(id: $current)
            .scrollIndicators(.hidden)
            .frame(height: 40 + cardWidth * 1.45 + 12)
            strip.padding(.top, 22)
            Spacer(minLength: 0)
            Color.clear.frame(height: SwitcherFootMetrics.height + 10)
        }
        .onAppear { current = input.activeId ?? input.tabs.first?.id }
        .animation(.agEase(0.34), value: input.tabs.map(\.id))
    }

    /// A flick up on the middle card closes it, as a flick on a card of the grid does sideways.
    private func closeUp(_ id: UInt64) -> some Gesture {
        DragGesture(minimumDistance: 24).onEnded { drag in
            guard drag.translation.height < -90, abs(drag.translation.width) < abs(drag.translation.height) else { return }
            input.actions.close(id)
        }
    }

    /// The tabs as pictures, 30 by 44, the one in the middle ringed; a tap brings one to the middle.
    private var strip: some View {
        ScrollView(.horizontal, showsIndicators: false) {
            HStack(spacing: 8) {
                ForEach(input.tabs, id: \.id) { tab in
                    let on = tab.id == (current ?? input.activeId)
                    Button {
                        withAnimation(.agEase(0.34)) { current = tab.id }
                    } label: {
                        mini(tab)
                            .frame(width: 30, height: 44)
                            .clipShape(RoundedRectangle(cornerRadius: 6, style: .continuous))
                            .overlay(RoundedRectangle(cornerRadius: 6, style: .continuous).strokeBorder(on ? sid.brand : sid.line, lineWidth: on ? 2 : 1))
                            .scaleEffect(on ? 1.08 : 1)
                    }
                    .buttonStyle(.plain)
                    .accessibilityLabel((input.labels[tab.id] ?? TabLabel(tab)).title)
                }
            }
            .padding(.horizontal, 20)
            .frame(minWidth: input.size.width)
        }
        .frame(height: 52)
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
