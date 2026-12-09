import SwiftUI

/// The page: the new tab page, or the tab's web view (kept alive by its `PageController`; only put on the screen while it
/// is shown). Scrolling the web view tells `chrome`, which slides the bars away while the page is read. The Android app has
/// the same (`PageArea.kt`).
struct PageArea: View {
    @EnvironmentObject private var store: BrowserStore
    @Environment(\.sid) private var sid
    let tab: MobileTab?
    let chrome: ChromeState
    let onSearch: () -> Void
    @Environment(\.pageInsets) private var pageInsets

    var body: some View {
        if let tab {
            if tab.isStartPage && !tab.loading {
                NewTabPage(isPrivate: tab.private, onSearch: onSearch)
            } else if let page = store.pages[tab.id] {
                // The pull-to-refresh spinner takes the colours of the look in force from here.
                PageContainer(page: page, ground: UIColor(sid.bg), accent: UIColor(sid.accent), insets: pageInsets, onScroll: scrolled)
                    .id(page.tabID)
            } else {
                Color.clear
            }
        } else {
            Color.clear
        }
    }

    private func scrolled(_ y: CGFloat, _ previousY: CGFloat, _ viewport: CGFloat, _ content: CGFloat) {
        if ChromePrefs.shared.hideOnScroll {
            chrome.scrolled(y: y, previousY: previousY, viewport: viewport, content: content)
        }
    }
}
