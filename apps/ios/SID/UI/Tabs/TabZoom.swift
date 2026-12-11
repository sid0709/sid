import SwiftUI

// The zoom between a card of the switcher and its page, both ways, as Safari has it: opening the switcher shrinks the page
// into its card while the switcher fades in around it, and opening a tab grows its card's picture into the page while the
// switcher fades away. The picture is drawn over the browser, in the browser's own space (`TabZoomSpace`), and lies exactly
// over the card or over the page at either end, so that the hand-over to them is not seen.

/// One zoom between a card and its page.
struct TabZoom: Identifiable {
    enum Way {
        /// The card's picture grows into the page: a tab was opened from the switcher, or Done brought the one in front back.
        case open
        /// The page shrinks into its card: the switcher is opening. The card is found once the switcher is laid out.
        case close
    }

    let id = UUID()
    let way: Way
    let tab: MobileTab
    let label: TabLabel
    let preview: UIImage?
    /// The page's whole rect (the web view's, the room under the bars too), and the part of it that shows between the bars.
    let page: CGRect
    let shown: CGRect
    /// Where the card's picture is: known when a card was tapped, found later when the switcher opens.
    var card: TabZoomSpot? = nil
}

/// The picture on its way between a card and its page. It starts where the zoom starts, showing what is there, moves on the
/// switcher's spring, and is gone, fading, once it lies over its end. Opening the switcher, it first waits for the cards to
/// be laid out (the grid may scroll the card in front into view); with that card out of view, it only fades.
struct TabZoomHero: View {
    @Environment(\.sid) private var sid
    @Environment(\.tabZoomFrames) private var frames
    let zoom: TabZoom
    let onDone: () -> Void
    /// Where the picture is drawn: over the card, or over the page.
    @State private var atCard: Bool
    @State private var card: TabZoomSpot?

    init(zoom: TabZoom, onDone: @escaping () -> Void) {
        self.zoom = zoom
        self.onDone = onDone
        _atCard = State(initialValue: zoom.way == .open)
        _card = State(initialValue: zoom.card)
    }

    var body: some View {
        let look = look
        ZStack(alignment: .topLeading) {
            picture(look)
        }
        .frame(width: look.frame.width, height: look.frame.height, alignment: .topLeading)
        .background(sid.bg)
        .clipShape(UnevenRoundedRectangle(cornerRadii: look.radii, style: .continuous))
        .position(x: look.frame.midX, y: look.frame.midY)
        .allowsHitTesting(false)
        .accessibilityHidden(true)
        .onAppear {
            guard zoom.way == .open else { return }
            withAnimation(.tabZoom, completionCriteria: .logicallyComplete) { atCard = false } completion: { onDone() }
        }
        .task {
            guard zoom.way == .close else { return }
            let found = await findCard()
            guard !Task.isCancelled else { return }
            guard let found else {
                onDone()
                return
            }
            withAnimation(.tabZoom, completionCriteria: .logicallyComplete) {
                card = found
                atCard = true
            } completion: {
                onDone()
            }
        }
    }

    /// Where the picture is cut out (`frame`), where the page's picture lies under the cut (`picture`), and its corners.
    private struct Look {
        var frame: CGRect
        var picture: CGRect
        var radii: RectangleCornerRadii
    }

    private var look: Look {
        if atCard, let card {
            // The card draws the page as wide as its picture and from its top, under a hairline.
            let rect = card.rect
            let picture = CGRect(x: rect.minX, y: rect.minY + 1, width: rect.width, height: rect.width * pageAspect)
            return Look(frame: rect, picture: picture, radii: card.radii)
        }
        return Look(frame: zoom.shown, picture: zoom.page, radii: RectangleCornerRadii())
    }

    /// How much taller than wide the page's picture is.
    private var pageAspect: CGFloat {
        if let size = zoom.preview?.size, size.width > 0 { return size.height / size.width }
        return zoom.page.width > 0 ? zoom.page.height / zoom.page.width : 1
    }

    /// The page's picture where it lies, or what the card shows instead of it (the new tab page, the site's tile). A private
    /// card shows a mask instead of its page: on the way, the one turns into the other.
    @ViewBuilder
    private func picture(_ look: Look) -> some View {
        if let preview = zoom.preview, !zoom.tab.isStartPage {
            Image(uiImage: preview)
                .resizable()
                .aspectRatio(contentMode: .fill)
                .frame(width: look.picture.width, height: look.picture.height, alignment: .top)
                .offset(x: look.picture.minX - look.frame.minX, y: look.picture.minY - look.frame.minY)
            if zoom.tab.private {
                TabPicture(tab: zoom.tab, label: zoom.label, preview: nil, pageWidth: zoom.page.width)
                    .frame(width: look.frame.width, height: look.frame.height)
                    .opacity(atCard ? 1 : 0)
            }
        } else {
            TabPicture(tab: zoom.tab, label: zoom.label, preview: zoom.preview, pageWidth: zoom.page.width)
                .frame(width: look.frame.width, height: look.frame.height, alignment: .top)
        }
    }

    /// Waits for the switcher to lay its cards out and to scroll the card in front into view (a frame or two), then says
    /// where that card's picture is: nil when it is not laid out within a few frames, or lies out of view.
    private func findCard() async -> TabZoomSpot? {
        var last: TabZoomSpot?
        for _ in 0..<8 {
            try? await Task.sleep(for: .milliseconds(16))
            if Task.isCancelled { return nil }
            let now = frames?.pictures[zoom.tab.id]
            if let now, now == last { break }
            last = now
        }
        guard let last, zoom.page.contains(CGPoint(x: last.rect.midX, y: last.rect.midY)) else { return nil }
        return last
    }
}
