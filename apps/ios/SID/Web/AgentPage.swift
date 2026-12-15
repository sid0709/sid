import UIKit
import WebKit

/// The agent's page: the run's tab, as the harness asks it through the bridge (`MobilePage`, docs/agent-core.md H4.3).
/// The harness writes what runs in the page (its page script, the same on every platform) and makes sense of what comes
/// back; this only does it on WebKit. A call runs as the body of an async function in a content world of the agent's
/// own, so the page's scripts cannot see it. The picture is the viewport's, at one pixel a point, as a JPEG. The pages
/// read out of sight get web views of their own, with the tab's data store, so a login holds there too.
///
/// The harness calls from a run's own thread, never the main one. Each call hops to the main thread for WebKit and waits
/// for the answer, so everything below the hop runs on the main thread, and nothing waits on the main thread itself.
final class AgentPage: MobilePage, @unchecked Sendable {
    /// How long a call may take before it counts as unanswered.
    private static let wait: TimeInterval = 10
    /// A picture that does not come in this time leaves the look with the page map only.
    private static let pictureWait: TimeInterval = 4

    // Touched on the main thread only.
    private weak var store: BrowserStore?
    /// The tab the run works in, when the app has set one; else the tab in front.
    private var tabID: UInt64?
    private var research: [(view: WKWebView, watcher: ResearchWatcher)] = []
    /// The pages of the sites the skills reach, kept out of sight for the run, by the address each was opened at
    /// (`sitePage`): an account's own pages (`/mail/u/1/`) are a page of their own.
    private var sites: [(address: String, view: WKWebView, watcher: SiteWatcher)] = []
    /// How long a site's page may take to open, and how many are kept.
    private static let siteOpenWait: TimeInterval = 30
    private static let mostSites = 6

    private let world = WKContentWorld.world(name: "SidAgent")

    @MainActor
    init(store: BrowserStore) {
        self.store = store
    }

    /// Sets the tab the run works in; nil for the tab in front. The pages of sites a run before it opened are let go.
    @MainActor
    func work(in tab: UInt64?) {
        tabID = tab
        closeSites()
    }

    // MARK: MobilePage

    func frame(page: MobilePageId) throws -> MobileFrame {
        try onMain(Self.wait) { done in
            switch page {
            case .run:
                guard let (controller, tab) = self.runTab() else {
                    return done(.failure(.Failed(reason: "The run's tab is closed.")))
                }
                guard let controller else {
                    // A tab with no page yet shows the app's new tab page.
                    return done(.success(MobileFrame(url: "", document: "", loadFailure: nil, startPage: true)))
                }
                let failure = controller.errorAddress == nil ? nil : controller.loadFailure
                done(.success(MobileFrame(
                    url: controller.webView.url?.absoluteString ?? "",
                    document: Self.document(controller.webView, controller.committed),
                    loadFailure: failure,
                    startPage: tab.isStartPage && !tab.loading)))
            case .research(let index):
                guard let (view, watcher) = self.researchPage(index) else {
                    return done(.failure(.Failed(reason: "That page is not read out of sight.")))
                }
                done(.success(MobileFrame(
                    url: view.url?.absoluteString ?? "", document: Self.document(view, watcher.committed),
                    loadFailure: watcher.failure, startPage: false)))
            }
        }
    }

    func runScript(page: MobilePageId, body: String) throws -> String {
        try onMain(Self.wait) { done in
            guard let view = self.webView(page) else {
                return done(.failure(.Failed(reason: "The page is not open.")))
            }
            view.callAsyncJavaScript(body, arguments: [:], in: nil, in: self.world) { result in
                switch result {
                case .success(let value): done(.success(value as? String ?? ""))
                case .failure(let error): done(.failure(.Failed(reason: error.localizedDescription)))
                }
            }
        }
    }

    func picture(page: MobilePageId) throws -> Data {
        try onMain(Self.pictureWait) { done in
            guard let view = self.webView(page) else {
                return done(.failure(.Failed(reason: "The page is not open.")))
            }
            // The page's viewport: the web view less what the app's bars cover of it.
            let inset = view.scrollView.adjustedContentInset
            let configuration = WKSnapshotConfiguration()
            configuration.rect = CGRect(
                x: 0, y: inset.top, width: view.bounds.width,
                height: max(1, view.bounds.height - inset.top - inset.bottom))
            configuration.afterScreenUpdates = false
            view.takeSnapshot(with: configuration) { image, error in
                guard let image else {
                    return done(.failure(.Failed(reason: error?.localizedDescription ?? "The page gave no picture.")))
                }
                done(.success(Self.jpeg(image)))
            }
        }
    }

    func navigate(to: MobileNavigation) throws {
        let _: Void = try onMain(Self.wait) { done in
            guard let store = self.store, let (controller, tab) = self.runTab() else {
                return done(.failure(.Failed(reason: "The run's tab is closed.")))
            }
            guard let controller else {
                // A tab with no page yet gets one as the person's own address would give it.
                if case .load(let url) = to, store.state.active?.id == tab.id {
                    store.openInActive(url)
                    return done(.success(()))
                }
                return done(.failure(.Failed(reason: "The run's tab shows no page.")))
            }
            switch to {
            case .load(let url): store.load(controller, url)
            case .back:
                controller.historyAsked()
                controller.webView.goBack()
            case .forward:
                controller.historyAsked()
                controller.webView.goForward()
            case .reload(let ignoreCache):
                if ignoreCache { controller.webView.reloadFromOrigin() } else { store.reload(controller) }
            case .stop: controller.webView.stopLoading()
            }
            done(.success(()))
        }
    }

    func history() throws -> MobileHistory {
        try onMain(Self.wait) { done in
            guard let (controller, _) = self.runTab() else {
                return done(.failure(.Failed(reason: "The run's tab is closed.")))
            }
            done(.success(MobileHistory(
                canGoBack: controller?.webView.canGoBack ?? false,
                canGoForward: controller?.webView.canGoForward ?? false)))
        }
    }

    func openResearch(urls: [String]) throws {
        let _: Void = try onMain(Self.wait) { done in
            self.closeResearchViews()
            guard let (controller, _) = self.runTab(), let controller else {
                return done(.failure(.Failed(reason: "The run's tab shows no page.")))
            }
            let size = controller.webView.bounds.size == .zero
                ? CGSize(width: 390, height: 844) : controller.webView.bounds.size
            for address in urls {
                // The tab's own configuration: its data store, so its logins hold here.
                let view = WKWebView(frame: CGRect(origin: .zero, size: size), configuration: controller.webView.configuration)
                let watcher = ResearchWatcher()
                view.navigationDelegate = watcher
                if let url = URL(string: address) { view.load(URLRequest(url: url)) }
                self.research.append((view, watcher))
            }
            done(.success(()))
        }
    }

    func closeResearch() {
        _ = try? onMain(Self.wait) { (done: @escaping (Result<Void, PageFailure>) -> Void) in
            self.closeResearchViews()
            done(.success(()))
        }
    }

    func cookieNames(address: String) throws -> [String] {
        try onMain(Self.wait) { done in
            guard let (controller, _) = self.runTab(), let controller, let url = URL(string: address) else {
                return done(.failure(.Failed(reason: "The run's tab shows no page.")))
            }
            controller.webView.configuration.websiteDataStore.httpCookieStore.getAllCookies { cookies in
                done(.success(cookies.filter { Self.cookie($0, goesTo: url) }.map(\.name)))
            }
        }
    }

    /// A skill's function in a page of its site, kept out of sight (docs/skills.md in the harness): `origin` + `path` is
    /// opened once in a web view of its own, kept for the next ask of the same address, with the run's tab's data store so
    /// the person's login holds there, and `body` runs in the agent's content world when it has loaded. What the site's
    /// page holds for its requests stays in it.
    func sitePage(origin: String, path: String, body: String, timeoutMs: UInt64) throws -> String {
        try onMain(Self.siteOpenWait + TimeInterval(timeoutMs) / 1000) { done in
            let run: @MainActor (WKWebView) -> Void = { view in
                view.callAsyncJavaScript(body, arguments: [:], in: nil, in: self.world) { result in
                    switch result {
                    case .success(let value): done(.success(value as? String ?? ""))
                    case .failure(let error): done(.failure(.Failed(reason: error.localizedDescription)))
                    }
                }
            }
            let opened: @MainActor (WKWebView, String?) -> Void = { view, failure in
                if let failure {
                    // A page that did not open is let go, so the next ask opens it again.
                    self.sites.removeAll { $0.view === view }
                    done(.failure(.Failed(reason: "The page of \(origin) did not open: \(failure)")))
                } else {
                    run(view)
                }
            }
            let address = origin + path
            if let site = self.sites.first(where: { $0.address == address }) {
                site.watcher.whenLoaded { opened(site.view, $0) }
                return
            }
            guard let url = URL(string: address) else {
                return done(.failure(.Failed(reason: "\(address) is no address.")))
            }
            guard let configuration = self.siteConfiguration() else {
                return done(.failure(.Failed(reason: "The run's tab is closed, or private: its login is its own, and no skill's page opens with it.")))
            }
            if self.sites.count >= Self.mostSites {
                let oldest = self.sites.removeFirst()
                oldest.view.stopLoading()
                oldest.view.navigationDelegate = nil
            }
            let view = WKWebView(frame: CGRect(x: 0, y: 0, width: 390, height: 844), configuration: configuration)
            let watcher = SiteWatcher()
            view.navigationDelegate = watcher
            self.sites.append((address, view, watcher))
            watcher.whenLoaded { opened(view, $0) }
            view.load(URLRequest(url: url))
        }
    }

    /// The app shows nothing for a look yet.
    func looked() {}

    // MARK: Below the hop (main thread)

    /// The run's tab, and its page when it has one.
    @MainActor
    private func runTab() -> (PageController?, MobileTab)? {
        guard let store, let id = tabID ?? store.state.active?.id,
              let tab = store.state.tabs.first(where: { $0.id == id }) else { return nil }
        return (store.pages[id], tab)
    }

    @MainActor
    private func researchPage(_ index: UInt32) -> (WKWebView, ResearchWatcher)? {
        let index = Int(index)
        return research.indices.contains(index) ? research[index] : nil
    }

    @MainActor
    private func webView(_ page: MobilePageId) -> WKWebView? {
        switch page {
        case .run: runTab()?.0?.webView
        case .research(let index): researchPage(index)?.0
        }
    }

    /// The configuration a site's page is made with: the run's tab's own, with its data store; else the profile's store for a
    /// tab with no page yet. None for a private tab with no page, whose store is its own.
    @MainActor
    private func siteConfiguration() -> WKWebViewConfiguration? {
        guard let (controller, tab) = runTab() else { return nil }
        if let controller { return controller.webView.configuration }
        if tab.private { return nil }
        return WebConfiguration.make(dataStore: ProxyPrefs.shared.attached(.default()))
    }

    @MainActor
    private func closeSites() {
        for site in sites {
            site.view.stopLoading()
            site.view.navigationDelegate = nil
        }
        sites.removeAll()
    }

    @MainActor
    private func closeResearchViews() {
        for (view, _) in research {
            view.stopLoading()
            view.navigationDelegate = nil
        }
        research.removeAll()
    }

    /// Which document a web view shows: the view and how many documents it committed, so that a reload of the same
    /// address is a new document too.
    private static func document(_ view: WKWebView, _ committed: Int) -> String {
        "\(UInt(bitPattern: ObjectIdentifier(view).hashValue))-\(committed)"
    }

    /// A JPEG of `image` at one pixel a point: the page's own pixels, as its map counts them.
    private static func jpeg(_ image: UIImage) -> Data {
        let format = UIGraphicsImageRendererFormat()
        format.scale = 1
        format.opaque = true
        return UIGraphicsImageRenderer(size: image.size, format: format).jpegData(withCompressionQuality: 0.8) { _ in
            image.draw(in: CGRect(origin: .zero, size: image.size))
        }
    }

    /// Whether a cookie goes with a request to `url`: its domain, its path, and HTTPS for a secure one.
    private static func cookie(_ cookie: HTTPCookie, goesTo url: URL) -> Bool {
        guard let host = url.host?.lowercased() else { return false }
        let domain = cookie.domain.lowercased()
        let bare = domain.hasPrefix(".") ? String(domain.dropFirst()) : domain
        let matchesDomain = host == bare || (domain.hasPrefix(".") && host.hasSuffix(domain))
        let path = url.path.isEmpty ? "/" : url.path
        return matchesDomain && path.hasPrefix(cookie.path) && (!cookie.isSecure || url.scheme == "https")
    }

    // MARK: The hop

    /// Runs `work` on the main thread and waits up to `wait` seconds for the answer it gives. A call on the main thread
    /// itself is refused: the main thread cannot wait for itself.
    private func onMain<T>(
        _ wait: TimeInterval, _ work: @escaping @MainActor (@escaping (Result<T, PageFailure>) -> Void) -> Void
    ) throws -> T {
        if Thread.isMainThread {
            throw PageFailure.Failed(reason: "The agent's page was asked on the main thread.")
        }
        let answer = Answer<T>()
        DispatchQueue.main.async {
            MainActor.assumeIsolated { work { answer.give($0) } }
        }
        guard let result = answer.wait(wait) else {
            throw PageFailure.NoAnswer(reason: "The page did not answer in time.")
        }
        return try result.get()
    }
}

/// One answer, given once from the main thread and waited for on another.
private final class Answer<T>: @unchecked Sendable {
    private let lock = NSLock()
    private let given = DispatchSemaphore(value: 0)
    private var result: Result<T, PageFailure>?

    func give(_ value: Result<T, PageFailure>) {
        lock.lock()
        defer { lock.unlock() }
        guard result == nil else { return }
        result = value
        given.signal()
    }

    func wait(_ seconds: TimeInterval) -> Result<T, PageFailure>? {
        guard given.wait(timeout: .now() + seconds) == .success else { return nil }
        lock.lock()
        defer { lock.unlock() }
        return result
    }
}

/// What a page read out of sight said of its loads: how many documents it committed, and why the last load failed.
@MainActor
private final class ResearchWatcher: NSObject, WKNavigationDelegate {
    private(set) var committed = 0
    private(set) var failure: String?

    func webView(_ webView: WKWebView, didCommit navigation: WKNavigation!) {
        committed += 1
        failure = nil
    }

    func webView(_ webView: WKWebView, didFailProvisionalNavigation navigation: WKNavigation!, withError error: Error) {
        failure = error.localizedDescription
    }

    func webView(_ webView: WKWebView, didFail navigation: WKNavigation!, withError error: Error) {
        failure = error.localizedDescription
    }
}

/// When a site's page kept out of sight has loaded, or why it did not: what waits for it runs then, or at once when it has.
@MainActor
private final class SiteWatcher: NSObject, WKNavigationDelegate {
    private var loaded = false
    private var failure: String?
    private var waiting: [@MainActor (String?) -> Void] = []

    func whenLoaded(_ then: @escaping @MainActor (String?) -> Void) {
        if loaded { then(failure) } else { waiting.append(then) }
    }

    private func settle(_ failure: String?) {
        guard !loaded else { return }
        loaded = true
        self.failure = failure
        let ready = waiting
        waiting.removeAll()
        for then in ready { then(failure) }
    }

    func webView(_ webView: WKWebView, didFinish navigation: WKNavigation!) {
        settle(nil)
    }

    func webView(_ webView: WKWebView, didFailProvisionalNavigation navigation: WKNavigation!, withError error: Error) {
        settle(error.localizedDescription)
    }

    func webView(_ webView: WKWebView, didFail navigation: WKNavigation!, withError error: Error) {
        settle(error.localizedDescription)
    }
}
