import Combine
import Foundation
import WebKit

@MainActor
final class BrowserStore: ObservableObject {
    @Published private(set) var state: MobileState
    @Published private(set) var bookmarks: [MobileBookmark] = []
    @Published private(set) var history: [MobileVisit] = []
    @Published var address = ""

    private let browser: MobileBrowser
    private let library: MobileLibrary
    private var pages: [UInt64: BrowserPage] = [:]
    private let sessionKey = "sid.browser.session"

    init() {
        let browser = MobileBrowser(session: UserDefaults.standard.string(forKey: sessionKey) ?? "")
        self.browser = browser
        state = browser.state()
        library = MobileLibrary(path: Self.libraryFile.path)
        refreshLibrary()
    }

    /// Bookmarks and visit history, saved by the shared Rust profile model in Application Support.
    private static var libraryFile: URL {
        let support = FileManager.default.urls(for: .applicationSupportDirectory, in: .userDomainMask)[0]
        return support.appendingPathComponent("SID", isDirectory: true).appendingPathComponent("library.json")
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

    /// Records a visit once the main frame has finished loading a real web page.
    func pageFinished(_ tabID: UInt64, _ view: WKWebView) {
        guard pages[tabID]?.view === view, let address = view.url?.absoluteString,
              allowedPageAddress(address: address) else { return }
        if library.recordVisit(title: view.title ?? "", address: address) {
            refreshLibrary()
        }
    }

    var activeIsBookmarked: Bool {
        guard let address = state.active?.address else { return false }
        return library.isBookmarked(address: address)
    }

    func toggleBookmark() {
        guard let tab = state.active else { return }
        _ = library.toggleBookmark(title: tab.title, address: tab.address)
        refreshLibrary()
    }

    func removeBookmark(_ bookmark: MobileBookmark) {
        _ = library.toggleBookmark(title: bookmark.title, address: bookmark.address)
        refreshLibrary()
    }

    func removeVisit(_ visit: MobileVisit) {
        _ = library.removeVisit(address: visit.address)
        refreshLibrary()
    }

    func clearHistory() {
        library.clearHistory()
        refreshLibrary()
    }

    private var currentPage: WKWebView? {
        state.active.flatMap { pages[$0.id]?.view }
    }

    private func refresh() {
        state = browser.state()
        UserDefaults.standard.set(browser.session(), forKey: sessionKey)
    }

    private func refreshLibrary() {
        bookmarks = library.bookmarks()
        history = library.history()
    }
}
