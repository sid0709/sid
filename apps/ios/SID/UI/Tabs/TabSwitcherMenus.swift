import SwiftUI

/// Where a popover goes: under its anchor, centred on it and 12 pt from the sides, or above it when there is no room below.
private struct SwitcherPopPlace {
    let x: CGFloat
    let y: CGFloat
    /// The point the popover grows from: the anchor's middle, on the edge of the popover that is next to it.
    let origin: UnitPoint

    init(anchor: CGRect, panel: CGSize, box: CGSize) {
        let margin: CGFloat = 12
        let gap: CGFloat = 10
        let fitsBelow = anchor.maxY + gap + panel.height <= box.height - margin
        let fitsAbove = anchor.minY - gap - panel.height >= margin
        let below = fitsBelow || !fitsAbove
        let widest = max(margin, box.width - margin - panel.width)
        x = min(max(anchor.midX - panel.width / 2, margin), widest).rounded()
        y = (below ? anchor.maxY + gap : anchor.minY - gap - panel.height).rounded()
        origin = UnitPoint(x: panel.width > 0 ? (anchor.midX - x) / panel.width : 0.5, y: below ? 0 : 1)
    }
}

/// A layer that takes the first touch of a finger, the moment it lands, and hands it to `action`.
private struct SwitcherTouchDown: View {
    let action: () -> Void

    var body: some View {
        Color.clear
            .contentShape(Rectangle())
            .gesture(DragGesture(minimumDistance: 0).onChanged { _ in action() })
    }
}

/// A popover (`.pop`) that opens from `anchor` (a rectangle in the switcher's own coordinates). It grows from the anchor
/// with a small spring. A touch outside it closes it at once. It stays in the tree while it is closed, so that it knows
/// its size when it opens and can play its way out; a closed one takes no touch and says nothing to a screen reader.
struct SwitcherPop<Content: View>: View {
    @Environment(\.sid) private var sid
    let open: Bool
    let anchor: CGRect
    let onDismiss: () -> Void
    @ViewBuilder let content: () -> Content

    @State private var size = CGSize.zero

    var body: some View {
        GeometryReader { box in
            let place = SwitcherPopPlace(anchor: anchor, panel: size, box: box.size)
            ZStack(alignment: .topLeading) {
                if open { SwitcherTouchDown(action: onDismiss) }
                panel(maxWidth: box.size.width - 24, maxHeight: box.size.height - 24)
                    .onGeometryChange(for: CGSize.self, of: { $0.size }, action: { size = $0 })
                    .scaleEffect(open ? 1 : 0.86, anchor: place.origin)
                    .animation(.agSpring(0.3), value: open)
                    .opacity(open ? 1 : 0)
                    .animation(.cssEase(0.16), value: open)
                    .offset(x: place.x, y: place.y)
                    .allowsHitTesting(open)
                    .accessibilityHidden(!open)
            }
            .frame(width: box.size.width, height: box.size.height, alignment: .topLeading)
        }
        .allowsHitTesting(open)
    }

    /// The menu: as wide as its widest row but at least 216 pt, and as tall as its rows, or as the room there is, when it
    /// scrolls. The design's `--shadow` is one soft shadow and a hairline ring, a little different in the dark looks.
    private func panel(maxWidth: CGFloat, maxHeight: CGFloat) -> some View {
        let rows = VStack(alignment: .leading, spacing: 0) { content() }
        let shade = sid.dark ? rgba(0, 0, 0, 0.5) : rgba(10, 20, 40, 0.16)
        let ring = sid.dark ? rgba(255, 255, 255, 0.07) : rgba(14, 22, 36, 0.06)
        return ViewThatFits(in: .vertical) {
            rows
            ScrollView { rows }.scrollIndicators(.hidden)
        }
        .padding(6)
        .frame(minWidth: 216, maxWidth: max(216, maxWidth), alignment: .leading)
        .fixedSize(horizontal: true, vertical: false)
        .frame(maxHeight: maxHeight)
        .background { SwitcherSurface(fill: sid.sheet, radius: 20, shade: shade, blur: 30, dy: 10, ring: ring, width: 1) }
        .accessibilityAddTraits(.isModal)
        .accessibilityAction(.escape, onDismiss)
    }
}

/// One row of a popover (`.pi`): an icon, a label, and perhaps a small count at the end. A dimmed row does nothing.
struct SwitcherPopItem: View {
    @Environment(\.sid) private var sid
    let label: String
    let icon: String
    var enabled = true
    var danger = false
    var count: String?
    let action: () -> Void

    var body: some View {
        Button(action: action) {
            HStack(spacing: 12) {
                SidIcon(icon, size: 20, tint: danger ? sid.danger : sid.muted)
                SwitcherText(label, size: 15, weight: 560, color: danger ? sid.danger : sid.ink, maxLines: 1)
                    .frame(maxWidth: .infinity, alignment: .leading)
                if let count {
                    SwitcherText(count, size: 12.5, color: sid.muted, maxLines: 1).padding(.leading, 8)
                }
            }
            .padding(.horizontal, 12)
            .frame(minHeight: 46)
        }
        .buttonStyle(SwitcherPress(shape: RoundedRectangle(cornerRadius: 13), pressed: sid.wash))
        .disabled(!enabled)
        .opacity(enabled ? 1 : 0.4)
    }
}

/// A small heading inside a popover (`.pop-h`).
struct SwitcherPopHeading: View {
    @Environment(\.sid) private var sid
    let text: String

    init(_ text: String) { self.text = text }

    var body: some View {
        SwitcherText(text, size: 12, weight: 700, color: sid.muted, maxLines: 1)
            .padding(.horizontal, 12)
            .padding(.top, 8)
            .padding(.bottom, 4)
            .accessibilityAddTraits(.isHeader)
    }
}

/// A hairline between groups of a popover (`.pop hr`).
struct SwitcherPopRule: View {
    @Environment(\.sid) private var sid

    var body: some View {
        Rectangle().fill(sid.line).frame(height: 1).padding(.horizontal, 8).padding(.vertical, 4)
    }
}
