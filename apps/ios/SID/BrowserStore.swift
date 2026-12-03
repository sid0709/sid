import Combine
import Foundation
import WebKit

@MainActor
final class BrowserStore: ObservableObject {
    @Published private(set) var state: MobileState
    @Published var address = ""

    private let browser: MobileBrowser
    private var pages: [UInt64: BrowserPage] = [:]
    private let sessionKey = "sid.browser.session"

    init() {
        let browser = MobileBrowser(session: UserDefaults.standard.string(forKey: sessionKey) ?? "")
        self.browser = browser
        state = browser.state()
    }

    func page(for tab: MobileTab) -> WKWebView {
        if let page = pages[tab.id] { return page.view }
        let page = BrowserPage(tabID: tab.id, store: self)
        pages[tab.id] = page
        page.load(tab.address)
        return page.view
    }

    func open(_ address: String = "") {
        _ = browser.open(address: address)
        refresh()
    }

    func select(_ tab: MobileTab) {
        browser.select(id: tab.id)
        refresh()
    }

    func close(_ tab: MobileTab) {
        let page = pages.removeValue(forKey: tab.id)
        page?.view.stopLoading()
        browser.close(id: tab.id)
        refresh()
    }

    func navigate(_ input: String) {
        guard let tab = state.active else { return }
        _ = page(for: tab)
        pages[tab.id]?.load(addressForInput(input: input))
    }

    func back() { _ = currentPage?.goBack() }
    func forward() { _ = currentPage?.goForward() }
    func reload() {
        guard let view = currentPage else { return }
        if view.isLoading { view.stopLoading() } else { _ = view.reload() }
    }

    func pageChanged(_ tabID: UInt64, _ view: WKWebView) {
        guard pages[tabID]?.view === view else { return }
        browser.committed(
            id: tabID, address: view.url?.absoluteString ?? "about:blank",
            title: view.title ?? "", loading: view.isLoading,
            back: view.canGoBack, forward: view.canGoForward
        )
        refresh()
    }

    private var currentPage: WKWebView? {
        state.active.flatMap { pages[$0.id]?.view }
    }

    private func refresh() {
        state = browser.state()
        UserDefaults.standard.set(browser.session(), forKey: sessionKey)
    }
}
