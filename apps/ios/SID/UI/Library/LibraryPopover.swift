import SwiftUI

private enum PopoverMetrics {
    /// How near to the sides of the screen a popover may come, and how far from its anchor it stands (the design's 12
    /// and 10).
    static let sideMargin: CGFloat = 12
    static let anchorGap: CGFloat = 10
}

/// Where a popover goes: under the middle of its anchor, or above it when the page has no room below, and never nearer
/// the sides than the margin. `origin` tells where it grows from: the point of the anchor it came out of.
private struct PopoverSpot {
    let left: CGFloat
    let top: CGFloat
    let origin: UnitPoint

    init(anchor: CGRect, card: CGSize, page: CGSize) {
        let middle = anchor.midX
        left = min(max(middle - card.width / 2, PopoverMetrics.sideMargin), max(PopoverMetrics.sideMargin, page.width - PopoverMetrics.sideMargin - card.width))
        let below = page.height - PopoverMetrics.sideMargin - (anchor.maxY + PopoverMetrics.anchorGap) >= card.height
        top = below ? anchor.maxY + PopoverMetrics.anchorGap : max(PopoverMetrics.sideMargin, anchor.minY - PopoverMetrics.anchorGap - card.height)
        let across = card.width > 0 ? min(max((middle - left) / card.width, 0), 1) : 0.5
        origin = UnitPoint(x: across, y: below ? 0 : 1)
    }
}

/// The popover layer of a page: a small menu that pops out of the thing that opened it (the design's `.pop`), rounded,
/// on the sheet colour, growing from 86% with a little overshoot. It stays drawn while it fades away.
struct LibraryPopoverLayer: View {
    @ObservedObject var overlays: LibraryOverlays
    @State private var drawn: LibraryPopoverRequest?
    @State private var shown = false

    var body: some View {
        ZStack {
            if let request = drawn {
                LibraryPopoverCard(
                    request: request, shown: shown, open: overlays.popover != nil, close: { overlays.closePopover() }
                )
            }
        }
        .task(id: overlays.popover?.id) { await follow(overlays.popover) }
    }

    private func follow(_ request: LibraryPopoverRequest?) async {
        if let request {
            drawn = request
            shown = false
            // One beat for the card to be measured and put in its place before it grows.
            try? await Task.sleep(for: .milliseconds(30))
            if !Task.isCancelled { shown = true }
        } else {
            shown = false
            try? await Task.sleep(for: .milliseconds(320))
            if !Task.isCancelled { drawn = nil }
        }
    }
}

private struct LibraryPopoverCard: View {
    @Environment(\.sid) private var sid
    let request: LibraryPopoverRequest
    let shown: Bool
    /// False once the popover is closing: the scrim and the card stop taking touches while it fades.
    let open: Bool
    let close: () -> Void
    @State private var size = CGSize.zero

    var body: some View {
        GeometryReader { page in
            let origin = page.frame(in: .global).origin
            let spot = PopoverSpot(
                anchor: request.anchor.offsetBy(dx: -origin.x, dy: -origin.y), card: size, page: page.size
            )
            ZStack(alignment: .topLeading) {
                Color.clear
                    .contentShape(Rectangle())
                    .onTapGesture(perform: close)
                    .accessibilityHidden(true)
                card(widest: page.size.width - PopoverMetrics.sideMargin * 2)
                    .onGeometryChange(for: CGSize.self, of: { $0.size }) { size = $0 }
                    .opacity(shown ? 1 : 0)
                    .animation(.libCss(0.16), value: shown)
                    .scaleEffect(shown ? 1 : 0.86, anchor: spot.origin)
                    .animation(.libSpring(0.3), value: shown)
                    .position(x: spot.left + size.width / 2, y: spot.top + size.height / 2)
                    .accessibilityElement(children: .contain)
                    .accessibilityAddTraits(.isModal)
                    .accessibilityAction(.escape, close)
            }
            .allowsHitTesting(open)
        }
    }

    /// The card: as wide as its widest line, 216 pt at least, with the design's shadow and a hairline ring.
    private func card(widest: CGFloat) -> some View {
        let shape = RoundedRectangle(cornerRadius: 20)
        let ring = sid.dark ? rgba(255, 255, 255, 0.07) : rgba(14, 22, 36, 0.06)
        let cast = sid.dark ? rgba(0, 0, 0, 0.5) : rgba(10, 20, 40, 0.16)
        return request.content
            .padding(6)
            .frame(minWidth: 216, maxWidth: max(216, widest))
            .fixedSize()
            .background {
                // The design's `0 0 0 1px` ring sits outside the card.
                ZStack {
                    shape.fill(ring).padding(-1)
                    shape.fill(sid.sheet)
                }
            }
            .shadow(color: cast, radius: 15, x: 0, y: 10)
    }
}

/// One line of a popover (the design's `.pi`): an icon and the `label`. `danger` makes it red.
struct LibraryPopItem: View {
    @Environment(\.sid) private var sid
    let icon: String
    let label: String
    var danger = false
    let action: () -> Void

    var body: some View {
        Button(action: action) {
            HStack(spacing: 12) {
                SidIcon(icon, size: 20, tint: danger ? sid.danger : sid.muted)
                LibText(label, size: 15, color: danger ? sid.danger : sid.ink, weight: 560)
                    .frame(maxWidth: .infinity, alignment: .leading)
            }
            .padding(.horizontal, 12)
            .frame(maxWidth: .infinity, minHeight: 46, alignment: .leading)
        }
        .buttonStyle(LibraryPressStyle(rest: .clear, held: sid.wash, shape: RoundedRectangle(cornerRadius: 13)))
    }
}

/// A thin line between groups of popover lines (the design's `hr` in a popover).
struct LibraryPopDivider: View {
    @Environment(\.sid) private var sid

    var body: some View {
        sid.line
            .frame(height: 1)
            .padding(.horizontal, 8)
            .padding(.vertical, 4)
    }
}
