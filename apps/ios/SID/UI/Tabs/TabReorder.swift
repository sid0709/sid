import SwiftUI
import UniformTypeIdentifiers

// Rearranging the tabs. "Rearrange tabs" in the switcher's menu puts the cards in a mode like the Home Screen's: they wiggle,
// a touch picks one up instead of opening it, and dropping it on another card puts it in that card's place (the model keeps
// the order: `TabExtras.move`). The mode is separate from the card's own touches on purpose, so that a long press (the
// card's menu) and a drag never fight over the same finger.

/// What is carried while a card is dragged: the tab's id. It never leaves the app's own window.
struct TabDragItem: Codable, Transferable {
    let id: UInt64

    static var transferRepresentation: some TransferRepresentation {
        CodableRepresentation(contentType: .json)
    }
}

/// Makes a card rearrangeable while `on`: the card wiggles, cannot be tapped, can be picked up, and takes a drop.
private struct TabReorderable: ViewModifier {
    @Environment(\.sid) private var sid
    @Environment(\.accessibilityReduceMotion) private var calm
    let tab: UInt64
    let label: TabLabel
    let picture: UIImage?
    let on: Bool
    let drop: (UInt64, UInt64) -> Void
    @State private var targeted = false
    @State private var tilt = false

    func body(content: Content) -> some View {
        content
            .allowsHitTesting(!on)
            .overlay {
                if on {
                    Color.clear
                        .contentShape(RoundedRectangle(cornerRadius: 20, style: .continuous))
                        .draggable(TabDragItem(id: tab)) { preview }
                        .dropDestination(for: TabDragItem.self) { items, _ in
                            guard let dragged = items.first?.id else { return false }
                            drop(dragged, tab)
                            return true
                        } isTargeted: { targeted = $0 }
                        .accessibilityLabel(label.title)
                        .accessibilityHint(t("ios_tx_reorder_a11y"))
                }
            }
            .overlay {
                if on && targeted {
                    RoundedRectangle(cornerRadius: 22, style: .continuous)
                        .strokeBorder(sid.brand, lineWidth: 3)
                        .padding(-2)
                        .allowsHitTesting(false)
                        .transition(.opacity)
                }
            }
            .scaleEffect(targeted ? 0.96 : 1)
            .animation(.sidGlassQuick, value: targeted)
            .rotationEffect(.degrees(on && !calm ? (tilt ? 1.1 : -1.1) : 0))
            .animation(
                on && !calm ? .easeInOut(duration: 0.14 + Double(tab % 5) * 0.012).repeatForever(autoreverses: true) : .default,
                value: tilt
            )
            .onChange(of: on, initial: true) { _, now in tilt = now }
    }

    /// What follows the finger: the page's picture (or the site's tile) on a card.
    private var preview: some View {
        ZStack {
            sid.card
            if let picture {
                Image(uiImage: picture).resizable().aspectRatio(contentMode: .fill).frame(width: 120, height: 150, alignment: .top)
            } else {
                SiteFav(host: label.host, label: label.host, size: 44, radius: 14, fontSize: 20)
            }
        }
        .frame(width: 120, height: 150)
        .clipShape(RoundedRectangle(cornerRadius: 16, style: .continuous))
    }
}

extension View {
    /// Lets a card of the switcher be picked up and dropped on another while `on`. `drop` gets the tab that was dragged and
    /// the one it was dropped on.
    func tabReorderable(
        tab: UInt64, label: TabLabel, picture: UIImage?, on: Bool, drop: @escaping (UInt64, UInt64) -> Void
    ) -> some View {
        modifier(TabReorderable(tab: tab, label: label, picture: picture, on: on, drop: drop))
    }
}

/// The glass strip that tells what the mode is and ends it.
struct TabReorderBanner: View {
    @Environment(\.sid) private var sid
    let onDone: () -> Void

    var body: some View {
        HStack(spacing: 10) {
            SidIcon("grip", size: 20, tint: sid.accent)
            SwitcherText(t("ios_tx_reorder_hint"), size: 13.5, weight: 600, color: sid.ink, maxLines: 2)
                .frame(maxWidth: .infinity, alignment: .leading)
            Button(action: onDone) {
                SwitcherText(t("common_done"), size: 14, weight: 700, color: sid.onAccent, maxLines: 1)
                    .padding(.horizontal, 16)
                    .frame(height: 34)
                    .sidPane(Capsule(), tint: sid.accent, interactive: true, fallback: SidGlassFallback(wash: sid.accent))
                    .contentShape(Capsule())
            }
            .sidGlassTouch()
        }
        .padding(.leading, 16)
        .padding(.trailing, 6)
        .padding(.vertical, 6)
        .sidPane(Capsule(), fallback: SidGlassFallback(wash: sid.chrome, line: sid.line))
        .padding(.horizontal, 14)
        .padding(.vertical, 4)
        .transition(.move(edge: .top).combined(with: .opacity))
    }
}
