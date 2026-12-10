import SwiftUI

// How the tab switcher moves, as the system's own screens move: springs, which keep the finger's speed and can be taken
// over halfway, instead of the fixed curves of the design's CSS. And the zoom of a card's picture into its page when a tab
// is opened from the switcher, as Safari opens a tab.

extension Animation {
    /// Cards gliding into new places: a tab closed, opened, moved, or filtered out by a search.
    static var tabReflow: Animation { .spring(response: 0.36, dampingFraction: 0.86) }
    /// Something a finger let go of settling where it belongs: a card that was not swiped far enough, a pressed button.
    static var tabSettle: Animation { .spring(response: 0.34, dampingFraction: 0.72) }
    /// The switcher coming and going, and a card's picture growing into its page.
    static var tabZoom: Animation { .spring(response: 0.42, dampingFraction: 0.86) }
}

extension AnyTransition {
    /// A card coming or going: it grows out of its place, or shrinks into it, as it fades.
    static var tabCard: AnyTransition { .scale(scale: 0.86).combined(with: .opacity) }
}

/// The browser screen's own space, in which the pictures of the cards and the page are measured and the zoom is drawn.
enum TabZoomSpace {
    static let name = "sid.tabZoom"
}

/// Where the pictures of the cards and the page are on the browser screen, kept up as the views are laid out. A plain
/// object that nothing watches: the frames change at every step of a scroll, and only the zoom reads them, when it starts.
final class TabZoomFrames {
    var pictures: [UInt64: CGRect] = [:]
    var page: CGRect?
}

private struct TabZoomFramesKey: EnvironmentKey {
    static let defaultValue: TabZoomFrames? = nil
}

extension EnvironmentValues {
    /// Where the zoom finds the pictures of the cards and the page (nil outside the browser screen).
    var tabZoomFrames: TabZoomFrames? {
        get { self[TabZoomFramesKey.self] }
        set { self[TabZoomFramesKey.self] = newValue }
    }
}

extension View {
    /// Tells the zoom where the picture of `tab`'s card is.
    func tabZoomSource(_ tab: UInt64) -> some View {
        modifier(TabZoomSource(tab: tab))
    }

    /// Tells the zoom where the page is: where a picture that grows into it ends.
    func tabZoomPage(_ frames: TabZoomFrames) -> some View {
        onGeometryChange(for: CGRect.self) { $0.frame(in: .named(TabZoomSpace.name)) } action: { frames.page = $0 }
    }
}

private struct TabZoomSource: ViewModifier {
    @Environment(\.tabZoomFrames) private var frames
    let tab: UInt64

    func body(content: Content) -> some View {
        content
            .onGeometryChange(for: CGRect.self) { $0.frame(in: .named(TabZoomSpace.name)) } action: { frames?.pictures[tab] = $0 }
            .onDisappear { frames?.pictures[tab] = nil }
    }
}

/// A card's picture on its way into its page: what it shows, where it starts and where the page is.
struct TabZoom {
    let tab: MobileTab
    let label: TabLabel
    let preview: UIImage?
    let from: CGRect
    let to: CGRect
}

/// The picture of the card that was opened, drawn over the browser and grown from the card into the page while the
/// switcher fades away; then it fades too and the page is there. The page's picture is drawn as wide as the frame and from
/// its top, as the card draws it, so that it is the card at the start and the page at the end.
struct TabZoomHero: View {
    @Environment(\.sid) private var sid
    let zoom: TabZoom
    let onDone: () -> Void
    @State private var grown = false

    var body: some View {
        let frame = grown ? zoom.to : zoom.from
        Color.clear
            .frame(width: frame.width, height: frame.height)
            .overlay(alignment: .top) {
                TabPicture(tab: zoom.tab, label: zoom.label, preview: zoom.preview, pageWidth: zoom.to.width)
            }
            .background(sid.bg)
            .clipShape(RoundedRectangle(cornerRadius: grown ? 0 : 16, style: .continuous))
            .position(x: frame.midX, y: frame.midY)
            .allowsHitTesting(false)
            .accessibilityHidden(true)
            .onAppear {
                withAnimation(.tabZoom, completionCriteria: .logicallyComplete) { grown = true } completion: { onDone() }
            }
    }
}
