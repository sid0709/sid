import SwiftUI
import UIKit

/// How many tiles stand in a row.
private let gridColumns = 4

/// The page a new tab shows, as the design's `ntpPage` draws it: the Sid name, a search pill that opens the address editor,
/// the most visited sites as tiles with the bookmarks as the last one (a long press on a site offers to remove it), then a
/// card with the gesture tip and the reading list. A private tab shows what private browsing does instead. The Android app
/// has the same (`NewTabPage.kt`). There is no card with what the blocker did: WebKit does not say how many requests its
/// rules stopped.
struct NewTabPage: View {
    @EnvironmentObject private var store: BrowserStore
    @Environment(\.sid) private var sid
    @ObservedObject private var prefs = ChromePrefs.shared
    let isPrivate: Bool
    let onSearch: () -> Void
    @Environment(\.pageInsets) private var pageInsets

    var body: some View {
        // The sites and the saved pages are read again when the library says it changed.
        let _ = store.libraryVersion
        ScrollView {
            VStack(spacing: 26) {
                if isPrivate {
                    PrivateNotes().padding(.horizontal, 18)
                } else {
                    Brand().padding(.horizontal, 18)
                    SearchPill(onSearch: onSearch).padding(.horizontal, 18)
                    SiteGrid(
                        sites: store.library.topSites(limit: 7), onOpen: { store.openInActive($0.address) }, onRemove: remove,
                        onBookmarks: { store.overlay = .bookmarks }
                    )
                    .padding(.horizontal, 18)
                    if prefs.sidOn && !prefs.sidTipHidden {
                        NtpCard(
                            icon: "", title: t("sid_tip_title"), message: t("sid_tip_body"), mark: true,
                            onClose: { prefs.sidTipHidden = true }
                        )
                        .padding(.horizontal, 18)
                    }
                    if !prefs.gestureTipHidden {
                        NtpCard(
                            icon: "hand", title: t("newtab_tip_title"), message: t("newtab_tip_body"),
                            onClose: { prefs.gestureTipHidden = true }
                        )
                        .padding(.horizontal, 18)
                    }
                    readingList
                }
            }
            .frame(maxWidth: 640)
            .padding(.top, 30)
            .padding(.bottom, 14)
            .frame(maxWidth: .infinity)
        }
        .scrollIndicators(.hidden)
        .contentMargins(.top, pageInsets.top, for: .scrollContent)
        .contentMargins(.bottom, pageInsets.bottom, for: .scrollContent)
        .contentMargins(.bottom, pageInsets.bottom, for: .scrollIndicators)
        .background { NewTabBackdrop() }
        .onAppear(perform: seedShortcuts)
    }

    /// The first time the page is shown in an empty profile, the grid is filled with a few well-known sites, as the design's
    /// page is, so that it is not a blank grid. They are shortcuts like any other: a long press removes one.
    private func seedShortcuts() {
        let key = "ntp.shortcutsSeeded"
        guard !UserDefaults.standard.bool(forKey: key) else { return }
        UserDefaults.standard.set(true, forKey: key)
        guard store.library.topSites(limit: 1).isEmpty else { return }
        let sites = [
            ("Wikipedia", "https://www.wikipedia.org/"), ("YouTube", "https://www.youtube.com/"),
            ("GitHub", "https://github.com/"), ("Reddit", "https://www.reddit.com/"),
            ("Hacker News", "https://news.ycombinator.com/"), ("OpenStreetMap", "https://www.openstreetmap.org/"),
            ("Internet Archive", "https://archive.org/"),
        ]
        for (title, address) in sites { _ = store.library.addShortcut(title: title, address: address) }
        store.libraryChanged()
    }

    @ViewBuilder
    private var readingList: some View {
        let saved = Array(store.library.readingList().prefix(4))
        if !saved.isEmpty {
            ReadingList(sites: saved, onOpen: { store.openInActive($0.address) }, onSeeAll: { store.overlay = .readingList })
        }
    }

    /// Takes a site off the page: a shortcut goes, and a site that is only in the history is forgotten there.
    private func remove(_ site: MobileSite) {
        if !store.library.removeShortcut(address: site.address) {
            _ = store.library.removeVisit(address: site.address)
        }
        store.libraryChanged()
    }
}

/// The Sid mark and name (`.ntp-brand`).
private struct Brand: View {
    @Environment(\.sid) private var sid

    var body: some View {
        HStack(spacing: 10) {
            SidMark(width: 30, tint: sid.brand)
            ChromeText(t("app_name"), 32, weight: 790, spacing: -0.035)
        }
        .frame(maxWidth: .infinity)
        .padding(.top, 6)
        .accessibilityElement(children: .combine)
        .accessibilityAddTraits(.isHeader)
    }
}

/// Looks like a search field but is one button: it hands the typing to the address bar (`.ntp-search`).
private struct SearchPill: View {
    @Environment(\.sid) private var sid
    let onSearch: () -> Void

    var body: some View {
        // The pill is one button; the two small ones at its end (speak, scan) sit over it, not inside it.
        ZStack(alignment: .trailing) {
            Button(action: onSearch) {
                HStack(spacing: 10) {
                    SidIcon("search", size: 21, tint: sid.muted)
                    ChromeText(t("newtab_search_hint"), 16.5, color: sid.muted, maxLines: 1)
                    Spacer(minLength: 0)
                }
                .padding(.leading, 20)
                .padding(.trailing, 92)
                .frame(maxWidth: .infinity)
                .frame(height: 54)
                .background { if !SidGlassSystem.isLiquid { Capsule().fill(sid.wash) } }
                .overlay { if !SidGlassSystem.isLiquid { Capsule().strokeBorder(sid.line, lineWidth: 1) } }
                .contentShape(Capsule())
            }
            .buttonStyle(ChromeFlat())
            .sidGlass(Capsule(), fallback: .clear, interactive: true)
            .accessibilityLabel(t("newtab_search_hint"))
            InputFieldButtons()
                .padding(.trailing, 6)
        }
    }
}

/// One cell of the grid: a site, or the bookmarks tile that ends it.
private enum GridCell: Identifiable {
    case site(MobileSite)
    case bookmarks

    var id: String {
        switch self {
        case .site(let site): return site.address
        case .bookmarks: return "\u{0}bookmarks"
        }
    }
}

/// The sites in rows of four (`.ntp-grid`), then the bookmarks tile; a short last row keeps the tile width.
private struct SiteGrid: View {
    let sites: [MobileSite]
    let onOpen: (MobileSite) -> Void
    let onRemove: (MobileSite) -> Void
    let onBookmarks: () -> Void

    var body: some View {
        let cells = sites.map(GridCell.site) + [GridCell.bookmarks]
        let rows = stride(from: 0, to: cells.count, by: gridColumns).map { Array(cells[$0..<min($0 + gridColumns, cells.count)]) }
        VStack(spacing: 16) {
            ForEach(rows, id: \.first?.id) { row in
                HStack(alignment: .top, spacing: 6) {
                    ForEach(row) { cell in
                        switch cell {
                        case .site(let site): SiteTile(site: site, onOpen: { onOpen(site) }, onRemove: { onRemove(site) })
                        case .bookmarks: BookmarksTile(onClick: onBookmarks)
                        }
                    }
                    ForEach(0..<(gridColumns - row.count), id: \.self) { _ in Color.clear.frame(maxWidth: .infinity) }
                }
            }
        }
    }
}

/// One site: its tile and its name under it (`.ntp-site`). A long press opens a Remove menu.
private struct SiteTile: View {
    let site: MobileSite
    let onOpen: () -> Void
    let onRemove: () -> Void
    @State private var menuOpen = false

    var body: some View {
        let host = displayHost(address: site.address)
        let label = site.title.isEmpty ? (host.isEmpty ? site.address : host) : site.title
        VStack(spacing: 8) {
            SiteFav(host: host.isEmpty ? site.address : host, label: label, size: 58, radius: 19, fontSize: 23)
            TileLabel(text: label)
        }
        .frame(maxWidth: .infinity)
        .contentShape(Rectangle())
        .gesture(
            ExclusiveGesture(LongPressGesture(minimumDuration: 0.5), TapGesture()).onEnded { pressed in
                switch pressed {
                case .first:
                    sidHaptic(.medium)
                    menuOpen = true
                case .second:
                    onOpen()
                }
            }
        )
        .chromePopover(isPresented: $menuOpen) {
            ChromeMenuItem(t("common_remove"), icon: "trash") {
                menuOpen = false
                onRemove()
            }
        }
        .accessibilityElement(children: .ignore)
        .accessibilityLabel(label)
        .accessibilityAddTraits(.isButton)
        .accessibilityAction(.default, onOpen)
        .accessibilityAction(named: t("common_remove"), onRemove)
    }
}

/// The bookmarks tile that ends the grid: the same size as a site's, in the wash colour with an accent bookmark.
private struct BookmarksTile: View {
    @Environment(\.sid) private var sid
    let onClick: () -> Void

    var body: some View {
        let label = t("newtab_bookmarks")
        Button(action: onClick) {
            VStack(spacing: 8) {
                SidIcon("bm", tint: sid.accent)
                    .frame(width: 58, height: 58)
                    .sidGlass(RoundedRectangle(cornerRadius: 19, style: .continuous), fallback: sid.wash, interactive: false)
                TileLabel(text: label)
            }
            .frame(maxWidth: .infinity)
            .contentShape(Rectangle())
        }
        .buttonStyle(ChromeFlat())
        .accessibilityLabel(label)
    }
}

private struct TileLabel: View {
    let text: String

    var body: some View {
        ChromeText(text, 12, weight: 620, maxLines: 1, align: .center)
            .frame(maxWidth: .infinity)
    }
}
