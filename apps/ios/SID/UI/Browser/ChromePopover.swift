import SwiftUI

// The design's popover (`.pop`): a rounded card in the sheet colour that pops out of the button it belongs to, above it
// (below it for a bar on top), at least 216 pt wide and 12 pt from the sides of the screen. A view asks for one with
// `.chromePopover(isPresented:)`; the browser screen draws it over everything else (`ChromePopoverLayer`), so no parent
// can cut it off. The Android app has the same (`ChromePopover.kt`).

/// A popover that is open: where its button is, which side it opens to, what it holds, and how to close it.
struct ChromePopoverEntry {
    let anchor: Anchor<CGRect>
    let below: Bool
    let content: AnyView
    let dismiss: () -> Void
}

struct ChromePopoverKey: PreferenceKey {
    static var defaultValue: [ChromePopoverEntry] = []
    static func reduce(value: inout [ChromePopoverEntry], nextValue: () -> [ChromePopoverEntry]) {
        value += nextValue()
    }
}

extension View {
    /// Pops a card of rows (`ChromeMenuItem`s) out of this view while `isPresented` is true: above it, or below it with
    /// `below`. A tap anywhere else closes it. Call it on the button the card belongs to.
    func chromePopover<Content: View>(
        isPresented: Binding<Bool>, below: Bool = false, @ViewBuilder content: () -> Content
    ) -> some View {
        let open = isPresented.wrappedValue
        let rows = open ? AnyView(VStack(alignment: .leading, spacing: 0) { content() }) : AnyView(EmptyView())
        return anchorPreference(key: ChromePopoverKey.self, value: .bounds) { anchor in
            guard open else { return [] }
            return [ChromePopoverEntry(anchor: anchor, below: below, content: rows, dismiss: { isPresented.wrappedValue = false })]
        }
    }
}

/// Draws the popover that a view below asked for: a scrim that closes it, and the card, which grows out of the middle of
/// its button's edge (the design's `scale(.86)` with the transform origin on the button).
struct ChromePopoverLayer: View {
    @Environment(\.sid) private var sid
    let entries: [ChromePopoverEntry]
    /// The popover that was open last: it stays drawn while it shrinks away.
    @State private var held: ChromePopoverEntry?
    @State private var grown = false

    private static let gap: CGFloat = 10
    private static let margin: CGFloat = 12
    private static let from: CGFloat = 0.86

    var body: some View {
        let live = entries.first
        GeometryReader { geo in
            if let entry = live ?? held {
                let anchor = geo[entry.anchor]
                let edge = entry.below ? anchor.maxY + Self.gap : anchor.minY - Self.gap
                ZStack(alignment: .topLeading) {
                    Color.clear
                        .contentShape(Rectangle())
                        .onTapGesture { entry.dismiss() }
                        .accessibilityHidden(true)
                    PopoverPlacement(anchor: anchor, below: entry.below, gap: Self.gap, margin: Self.margin) {
                        card(entry, widest: geo.size.width - 2 * Self.margin)
                    }
                    .scaleEffect(
                        grown ? 1 : Self.from,
                        anchor: UnitPoint(x: anchor.midX / max(geo.size.width, 1), y: edge / max(geo.size.height, 1))
                    )
                    .animation(.chromeSpring(0.3), value: grown)
                    .opacity(grown ? 1 : 0)
                    .animation(.easeOut(duration: 0.16), value: grown)
                }
                .allowsHitTesting(live != nil)
            }
        }
        .onChange(of: live != nil) { _, open in
            if open {
                held = live
                // The card starts small and clear, and grows on the next frame.
                DispatchQueue.main.async { grown = true }
            } else {
                withAnimation(.chromeSpring(0.3), completionCriteria: .removed) {
                    grown = false
                } completion: {
                    if !grown { held = nil }
                }
            }
        }
    }

    private func card(_ entry: ChromePopoverEntry, widest: CGFloat) -> some View {
        let shape = RoundedRectangle(cornerRadius: 20, style: .continuous)
        return entry.content
            .frame(minWidth: 216, maxWidth: max(216, widest))
            .padding(6)
            .background(shape.fill(sid.sheet))
            .chromeShadow(shape)
            .accessibilityElement(children: .contain)
            .accessibilityAddTraits(.isModal)
            .accessibilityAction(.escape) { entry.dismiss() }
    }
}

/// Puts its one child where the design puts a popover: centred on the button, kept 12 pt from the sides of the screen,
/// 10 pt above the button (or below it).
private struct PopoverPlacement: Layout {
    let anchor: CGRect
    let below: Bool
    let gap: CGFloat
    let margin: CGFloat

    func sizeThatFits(proposal: ProposedViewSize, subviews: Subviews, cache: inout ()) -> CGSize {
        CGSize(width: proposal.width ?? 0, height: proposal.height ?? 0)
    }

    func placeSubviews(in bounds: CGRect, proposal: ProposedViewSize, subviews: Subviews, cache: inout ()) {
        guard let card = subviews.first else { return }
        let size = card.sizeThatFits(.unspecified)
        let left = min(max(anchor.midX - size.width / 2, margin), max(margin, bounds.width - margin - size.width))
        let top = below ? anchor.maxY + gap : anchor.minY - gap - size.height
        card.place(at: CGPoint(x: bounds.minX + left, y: bounds.minY + top), anchor: .topLeading, proposal: ProposedViewSize(size))
    }
}

// MARK: - rows

/// What presses a row of a popover: the wash colour under it (`.pi:active`).
private struct MenuItemStyle: ButtonStyle {
    @Environment(\.sid) private var sid

    func makeBody(configuration: Configuration) -> some View {
        configuration.label
            .background(RoundedRectangle(cornerRadius: 13, style: .continuous).fill(configuration.isPressed ? sid.wash : .clear))
            .contentShape(RoundedRectangle(cornerRadius: 13, style: .continuous))
    }
}

/// A row of a popover (`.pi`): an icon of the design (or `leading`), the words, and a small `detail` at the end. A row that
/// is not `enabled` is dimmed and does nothing.
struct ChromeMenuItem: View {
    @Environment(\.sid) private var sid
    let label: String
    var icon: String?
    var detail: String?
    var enabled = true
    var leading: AnyView?
    let onClick: () -> Void

    init(
        _ label: String, icon: String? = nil, detail: String? = nil, enabled: Bool = true, leading: AnyView? = nil,
        onClick: @escaping () -> Void
    ) {
        self.label = label
        self.icon = icon
        self.detail = detail
        self.enabled = enabled
        self.leading = leading
        self.onClick = onClick
    }

    var body: some View {
        Button(action: onClick) {
            HStack(spacing: 12) {
                if let leading {
                    leading
                } else if let icon {
                    SidIcon(icon, size: 20, tint: sid.muted)
                }
                ChromeText(label, 15, weight: 560, maxLines: 1)
                    .frame(maxWidth: .infinity, alignment: .leading)
                if let detail {
                    ChromeText(detail, 12.5, color: sid.muted, maxLines: 1).padding(.leading, 8)
                }
            }
            .padding(.horizontal, 12)
            .frame(minHeight: 46)
            .frame(maxWidth: .infinity)
            .opacity(enabled ? 1 : 0.4)
        }
        .buttonStyle(MenuItemStyle())
        .disabled(!enabled)
    }
}

/// The small heading over a popover's rows (`.pop-h`).
struct ChromeMenuHeading: View {
    @Environment(\.sid) private var sid
    let text: String

    var body: some View {
        ChromeText(text, 12, weight: 700, color: sid.muted)
            .padding(.init(top: 8, leading: 12, bottom: 4, trailing: 12))
            .accessibilityAddTraits(.isHeader)
    }
}

/// The hairline between groups of a popover's rows (`hr`).
struct ChromeMenuDivider: View {
    @Environment(\.sid) private var sid

    var body: some View {
        sid.line.frame(height: 1).padding(.horizontal, 8).padding(.vertical, 4)
    }
}
