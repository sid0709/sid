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

    private let world = WKContentWorld.world(name: "SidAgent")

    @MainActor
    init(store: BrowserStore) {
        self.store = store
    }

    /// Sets the tab the run works in; nil for the tab in front.
    @MainActor
    func work(in tab: UInt64?) {
        tabID = tab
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
