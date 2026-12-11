import SwiftUI

/// The picture area of a card is this much taller than it is wide (`--th` is the card's width times 1.3).
private let THUMB_HEIGHT: CGFloat = 1.3

/// The picture area of a card (`.thumb`): a hairline on top, then the page, the new tab page, or for a private tab a mask
/// instead of a page (the design never shows a private page). A page that has no picture yet shows its tile. `pageWidth`
/// is the width of the screen the page is drawn for, which the new tab page needs to shrink right.
struct TabThumb: View {
    @Environment(\.sid) private var sid
    let tab: MobileTab
    let label: TabLabel
    let preview: UIImage?
    let pageWidth: CGFloat
    /// How much taller than wide the picture area is.
    var ratio: CGFloat = THUMB_HEIGHT

    var body: some View {
        Color.clear
            .aspectRatio(1 / ratio, contentMode: .fit)
            .overlay(alignment: .top) {
                TabPicture(tab: tab, label: label, preview: preview, pageWidth: pageWidth).padding(.top, 1)
            }
            .background(sid.bg)
            .overlay(alignment: .top) { sid.line.frame(height: 1) }
            .clipped()
            // It is only a picture: the card around it takes the touches, and what the picture cuts off takes none.
            .allowsHitTesting(false)
            .accessibilityHidden(true)
    }
}

/// What the picture area of a card shows, filling the room it is given: the page from its top, the new tab page, a mask for
/// a private tab, or the site's tile while there is no picture of the page. The zoom that opens a tab draws the same.
struct TabPicture: View {
    let tab: MobileTab
    let label: TabLabel
    let preview: UIImage?
    let pageWidth: CGFloat

    var body: some View {
        if tab.private {
            PrivateThumb()
        } else if tab.isStartPage {
            NewTabThumb(pageWidth: pageWidth)
        } else if let preview {
            // The picture of the page is as wide as the card and shows its top; what does not fit is cut off at the foot.
            Image(uiImage: preview)
                .resizable()
                .aspectRatio(contentMode: .fill)
        } else {
            SiteFav(host: label.host, label: label.host, size: 54, radius: 18, fontSize: 22)
                .frame(maxWidth: .infinity, maxHeight: .infinity)
        }
    }
}

/// What a private card shows instead of its page (`.thumb-priv`): a mask and its name on the wash colour.
private struct PrivateThumb: View {
    @Environment(\.sid) private var sid

    var body: some View {
        VStack(spacing: 8) {
            SidIcon("mask", size: 34, tint: sid.accent)
            SwitcherText(t("switcher_private_tab"), size: 12, weight: 650, color: sid.accent, maxLines: 1)
        }
        .frame(maxWidth: .infinity, maxHeight: .infinity)
        .background(sid.wash)
    }
}

/// The new tab page, drawn the way the design draws the page of a card: the page at the size of a screen, shrunk to the
/// card from its top left corner (the design's `.thumb-in`: `scale(var(--k))` from `0 0`). It keeps the page's layout (the
/// name, the search box, two rows of site tiles, two cards) and leaves the sites out.
private struct NewTabThumb: View {
    @Environment(\.sid) private var sid
    let pageWidth: CGFloat

    var body: some View {
        GeometryReader { box in
            // The page is laid out as wide as a screen and as tall as the box needs at that scale, then shrunk.
            let shrink = box.size.width / max(pageWidth, 1)
            page
                .frame(width: pageWidth, height: box.size.height / shrink, alignment: .top)
                .scaleEffect(shrink, anchor: .topLeading)
                .frame(width: box.size.width, height: box.size.height, alignment: .topLeading)
        }
        .clipped()
    }

    private var page: some View {
        VStack(spacing: 26) {
            HStack(spacing: 10) {
                SidMark(width: 30, tint: sid.brand)
                Text(t("app_name"))
                    .font(agFont(32, 790))
                    .tracking(-0.035 * 32)
                    .foregroundStyle(sid.ink)
            }
            .frame(maxWidth: .infinity)
            .padding(.top, 6)
            HStack(spacing: 10) {
                SidIcon("search", size: 21, tint: sid.muted)
                Text(t("newtab_search_hint")).font(agFont(16.5)).foregroundStyle(sid.muted).lineLimit(1)
                Spacer(minLength: 0)
            }
            .padding(.horizontal, 20)
            .frame(height: 54)
            .background(sid.wash, in: RoundedRectangle(cornerRadius: 27))
            .overlay(RoundedRectangle(cornerRadius: 27).strokeBorder(sid.line, lineWidth: 1))
            VStack(spacing: 16) {
                ForEach(0..<2, id: \.self) { _ in
                    HStack(spacing: 6) {
                        ForEach(0..<4, id: \.self) { _ in
                            RoundedRectangle(cornerRadius: 19).fill(sid.pill)
                                .frame(width: 58, height: 58)
                                .frame(maxWidth: .infinity)
                                .frame(height: 83, alignment: .top)
                        }
                    }
                }
            }
            ForEach(0..<2, id: \.self) { _ in
                RoundedRectangle(cornerRadius: 22).fill(sid.wash).frame(height: 94)
            }
        }
        .padding(.horizontal, 18)
        .padding(.top, 30)
        .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .top)
        .background(sid.bg)
    }
}
