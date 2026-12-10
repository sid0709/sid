import SwiftUI

// How the tab switcher moves, as the system's own screens move: springs, which keep the finger's speed and can be taken
// over halfway, instead of the fixed curves of the design's CSS. And where the zoom between a card and its page
// (`TabZoom.swift`) finds the cards and the page.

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

/// Where a card's picture is on the browser screen, and the corners it is cut with.
struct TabZoomSpot: Equatable {
    var rect: CGRect
    var radii: RectangleCornerRadii
}

/// Where the pictures of the cards and the page are on the browser screen, kept up as the views are laid out. A plain
/// object that nothing watches: the frames change at every step of a scroll, and only the zoom reads them.
final class TabZoomFrames {
    var pictures: [UInt64: TabZoomSpot] = [:]
    var page: CGRect?
}

private struct TabZoomFramesKey: EnvironmentKey {
    static let defaultValue: TabZoomFrames? = nil
}

private struct TabZoomHiddenKey: EnvironmentKey {
    static let defaultValue: UInt64? = nil
}

extension EnvironmentValues {
    /// Where the zoom finds the pictures of the cards and the page (nil outside the browser screen).
    var tabZoomFrames: TabZoomFrames? {
        get { self[TabZoomFramesKey.self] }
        set { self[TabZoomFramesKey.self] = newValue }
    }

    /// The tab whose card picture is away while the zoom carries it: the card shows an empty place for it.
    var tabZoomHidden: UInt64? {
        get { self[TabZoomHiddenKey.self] }
        set { self[TabZoomHiddenKey.self] = newValue }
    }
}

extension View {
    /// Tells the zoom where the picture of `tab`'s card is and how its corners are cut, and leaves the place empty while the
    /// zoom carries the picture.
    func tabZoomSource(_ tab: UInt64, radii: RectangleCornerRadii) -> some View {
        modifier(TabZoomSource(tab: tab, radii: radii))
    }

    /// Tells the zoom where the page is: where a picture that grows into it ends.
    func tabZoomPage(_ frames: TabZoomFrames) -> some View {
        onGeometryChange(for: CGRect.self) { $0.frame(in: .named(TabZoomSpace.name)) } action: { frames.page = $0 }
    }
}

private struct TabZoomSource: ViewModifier {
    @Environment(\.tabZoomFrames) private var frames
    @Environment(\.tabZoomHidden) private var hidden
    let tab: UInt64
    let radii: RectangleCornerRadii

    func body(content: Content) -> some View {
        let away = hidden == tab
        content
            .onGeometryChange(for: CGRect.self) { $0.frame(in: .named(TabZoomSpace.name)) } action: { rect in
                frames?.pictures[tab] = TabZoomSpot(rect: rect, radii: radii)
            }
            .onDisappear { frames?.pictures[tab] = nil }
            // The picture goes and comes back at once: the zoom's picture lies exactly over it.
            .opacity(away ? 0 : 1)
            .animation(nil, value: away)
    }
}
