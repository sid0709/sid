import SwiftUI
import UniformTypeIdentifiers

// Rearranging the tabs. "Rearrange tabs" in the switcher's menu puts the cards in a mode like the Home Screen's: they wiggle,
// a touch picks one up instead of opening it, and as it is carried over the others it takes their places at once, the others
// gliding aside to make room (the model keeps the order: `TabExtras.move`); its own place stays faint until it is let go.
// The mode is separate from the card's own touches on purpose, so that a long press (the card's menu) and a drag never
// fight over the same finger.

/// What is carried while a card is dragged: the tab's id. It never leaves the app.
struct TabDragItem: Codable {
    let id: UInt64

    var provider: NSItemProvider {
        let provider = NSItemProvider()
        let data = try? JSONEncoder().encode(self)
        provider.registerDataRepresentation(forTypeIdentifier: UTType.json.identifier, visibility: .ownProcess) { done in
            done(data, nil)
            return nil
        }
        return provider
    }
}

/// Makes a card rearrangeable while the cards are being rearranged: the card wiggles, cannot be tapped, can be picked up,
/// and gives its place to a card carried over it.
private struct TabReorderable: ViewModifier {
    @Environment(\.sid) private var sid
    @Environment(\.accessibilityReduceMotion) private var calm
    let tab: UInt64
    let label: TabLabel
    let picture: UIImage?
    let actions: TabGridActions
    @State private var tilt = false

    func body(content: Content) -> some View {
        let on = actions.reordering
        let carried = on && actions.carried == tab
        content
            .allowsHitTesting(!on)
            .overlay {
                if on {
                    Color.clear
                        .contentShape(RoundedRectangle(cornerRadius: 20, style: .continuous))
                        .onDrag {
                            actions.pickUp(tab)
                            return TabDragItem(id: tab).provider
                        } preview: {
                            preview
                        }
                        .onDrop(of: [.json], delegate: TabReorderDrop(tab: tab, actions: actions))
                        .accessibilityLabel(label.title)
                        .accessibilityHint(t("ios_tx_reorder_a11y"))
                }
            }
            // The place of the card being carried: faint and a little smaller, where it lands when it is let go.
            .opacity(carried ? 0.3 : 1)
            .scaleEffect(carried ? 0.94 : 1)
            .animation(.tabSettle, value: carried)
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

/// A card that a carried card comes over: the carried card takes its place at once, and the cards between glide aside. The
/// drag shows a move, not a copy.
private struct TabReorderDrop: DropDelegate {
    let tab: UInt64
    let actions: TabGridActions

    func dropEntered(info: DropInfo) {
        guard let carried = actions.carried, carried != tab else { return }
        actions.carry(carried, tab)
    }

    func dropUpdated(info: DropInfo) -> DropProposal? {
        DropProposal(operation: .move)
    }

    func performDrop(info: DropInfo) -> Bool {
        actions.putDown()
        return true
    }
}

/// Wherever else in the switcher a carried card is let go (the head, the foot, between the cards), it stays in the place it
/// was last given.
struct TabReorderRest: DropDelegate {
    let putDown: () -> Void

    func dropUpdated(info: DropInfo) -> DropProposal? {
        DropProposal(operation: .move)
    }

    func performDrop(info: DropInfo) -> Bool {
        putDown()
        return true
    }
}

extension View {
    /// Lets a card of the switcher be picked up and carried over the others while `actions.reordering`.
    func tabReorderable(tab: UInt64, label: TabLabel, picture: UIImage?, actions: TabGridActions) -> some View {
        modifier(TabReorderable(tab: tab, label: label, picture: picture, actions: actions))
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
