import SwiftUI

/// Handoff of the page in front: a Mac or an iPad signed in to the same Apple Account can go on with it (the Mac opens it in
/// its default browser). Only a regular tab's web page is offered: never a private tab, the new tab page, or an address that
/// is not http or https (WebKit's `webpageURL` takes no other scheme). The activity follows the tab in front and its page,
/// because the browser screen is drawn again whenever either changes; the app takes pages handed over the other way in
/// `BrowserStore.handleActivity`.
struct PageHandoff: ViewModifier {
    @ObservedObject var store: BrowserStore

    func body(content: Content) -> some View {
        let page = Self.page(in: store.state)
        content.userActivity(NSUserActivityTypeBrowsingWeb, isActive: page != nil) { activity in
            guard let page else { return }
            activity.webpageURL = page.url
            activity.title = page.title
            activity.isEligibleForHandoff = true
            // Handoff only: the pages a person reads are not put in Spotlight, the system's suggestions or the web index.
            activity.isEligibleForSearch = false
            activity.isEligibleForPublicIndexing = false
            activity.isEligibleForPrediction = false
        }
    }

    /// The page another device may continue, if the tab in front has one.
    static func page(in state: MobileState) -> (url: URL, title: String)? {
        guard !state.privateMode, let tab = state.active, !tab.private, !tab.isStartPage,
              let url = URL(string: tab.address), let scheme = url.scheme?.lowercased(),
              scheme == "http" || scheme == "https", let host = url.host, !host.isEmpty else { return nil }
        return (url, tab.title.isEmpty ? displayHost(address: tab.address) : tab.title)
    }
}
