import SwiftUI

/// How long a full-screen page takes to rise from the bottom or sink back (the design's `.lib` transition).
private let riseSeconds = 0.44

/// A full-screen page waits this many heights below the screen (the design's `translateY(104%)`).
private let waitingAt: CGFloat = 1.04

/// The screens drawn over the browser: the library, the settings and the tabs of other devices. They rise from the bottom
/// over the page and sink back when `store.overlay` is cleared (by the page's own close button, or by a page that was
/// opened). The library's tab bar changes the list that is shown without leaving the library: the page changes in place.
/// The tab switcher and the sheets are not drawn here. The Android app has the same (`Overlays.kt`).
struct OverlayHost: View {
    @EnvironmentObject private var store: BrowserStore
    @Environment(\.sid) private var sid
    /// The page that is on the screen, kept while it sinks.
    @State private var drawn: Overlay?
    @State private var risen = false
    /// The whole screen's height, whatever the keyboard or the bars take.
    @State private var screenHeight: CGFloat = 0

    var body: some View {
        let wanted = Self.page(for: store.overlay, privateMode: store.state.privateMode)
        ZStack {
            Color.clear
                .ignoresSafeArea()
                .allowsHitTesting(false)
                .onGeometryChange(for: CGFloat.self) { $0.size.height } action: { screenHeight = $0 }
            if let drawn {
                screen(drawn)
                    .frame(maxWidth: .infinity, maxHeight: .infinity)
                    .background(sid.bg)
                    // It takes every touch, so nothing reaches the page below.
                    .contentShape(Rectangle())
                    .offset(y: risen ? 0 : screenHeight * waitingAt)
                    .accessibilityAddTraits(.isModal)
                    .accessibilityAction(.escape) { store.overlay = nil }
            }
        }
        .ignoresSafeArea(.container)
        .onAppear { show(wanted) }
        .onChange(of: wanted) { _, page in show(page) }
    }

    /// The overlay that is a full-screen page here, if it is one.
    private static func page(for overlay: Overlay?, privateMode: Bool) -> Overlay? {
        switch overlay {
        case .bookmarks, .history, .readingList, .downloads, .settings: return overlay
        case .remoteTabs where !privateMode: return overlay
        default: return nil
        }
    }

    /// Raises `page`, swaps it in place when another is up, or lowers the one that is.
    private func show(_ page: Overlay?) {
        guard let page else {
            guard drawn != nil else { return }
            withAnimation(.chromeEase(riseSeconds), completionCriteria: .removed) {
                risen = false
            } completion: {
                if !risen { drawn = nil }
            }
            return
        }
        let wasUp = drawn != nil
        drawn = page
        if wasUp {
            // Another page of the library takes the place of this one without moving; a page that was sinking rises again.
            if !risen { withAnimation(.chromeEase(riseSeconds)) { risen = true } }
        } else {
            // The page starts below the screen and rises on the next frame.
            risen = false
            DispatchQueue.main.async { withAnimation(.chromeEase(riseSeconds)) { risen = true } }
        }
    }

    @ViewBuilder
    private func screen(_ overlay: Overlay) -> some View {
        switch overlay {
        case .bookmarks: BookmarksScreen(onOpen: { store.openInActive($0) })
        case .history: HistoryScreen(onOpen: { store.openInActive($0) })
        case .readingList: ReadingListScreen(onOpen: { store.openInActive($0) })
        case .downloads: DownloadsScreen()
        case .settings: SettingsScreen(onOpen: { store.openInActive($0) })
        case .remoteTabs: RemoteTabsScreen(onOpen: { store.openTab($0, inPrivate: false) })
        case .tabs, .sendTab: EmptyView()
        }
    }
}
