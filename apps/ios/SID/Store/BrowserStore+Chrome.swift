import Foundation
import WebKit

/// What the bars of the browser screen ask of the store: what is known of the page in front, the pages behind the one
/// showing, a jump back to one of them, and bringing back the tab that was closed last.
extension BrowserStore {
    /// The most pages the long press on back lists.
    private static let mostBackStops = 7

    /// Whether the page of `tab` is secure: from its address, and never when its certificate was refused.
    func security(of tab: MobileTab?) -> MobileSecurity {
        guard let tab, !tab.isStartPage else { return .none }
        if certificateErrors.contains(tab.id) { return .notSecure }
        return addressSecurity(address: tab.address)
    }

    /// Whether the blocker is on for the page of `tab`, which is a secure one.
    func isShielded(_ tab: MobileTab?) -> Bool {
        guard let tab, security(of: tab) == .secure else { return false }
        return shields.blockingFor(address: tab.address)
    }

    /// The pages behind the one showing, nearest first, for the long press on back.
    func backStops() -> [HistoryStop] {
        guard let list = activePage?.webView.backForwardList else { return [] }
        let nearest = list.backList.reversed().prefix(Self.mostBackStops)
        return nearest.enumerated().map { index, item in
            let address = item.url.absoluteString
            let host = displayHost(address: address).isEmpty ? address : displayHost(address: address)
            let name = item.title ?? ""
            return HistoryStop(title: name.isEmpty ? host : name, host: host, offset: -(index + 1))
        }
    }

    /// Goes `offset` pages in the history of the page in front (negative is back).
    func goBy(_ offset: Int) {
        guard let page = activePage, let item = page.webView.backForwardList.item(at: offset) else { return }
        page.historyAsked()
        sidHaptic(.medium)
        page.webView.go(to: item)
    }

    /// Whether a closed tab can be brought back.
    var hasClosedTab: Bool { browser.canReopenClosed() }

    /// Brings back the tab that was closed last.
    func reopenLastClosedTab() {
        guard let closed = browser.recentlyClosed().first else { return }
        reopenClosedTab(index: closed.index)
    }
}
