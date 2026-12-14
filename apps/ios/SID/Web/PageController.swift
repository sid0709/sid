import Combine
import UIKit
import WebKit

/// One tab's web view and everything WebKit says about it. Rust owns the tab (order, selection, the session);
/// this owns the page and tells the host what changed. It lives until the tab closes.
@MainActor
final class PageController: NSObject, ObservableObject {
    let tabID: UInt64
    let isPrivate: Bool
    let webView: WKWebView
    weak var host: PageHost?

    /// 0...1 while a load is on, else 0. The loading bar watches this alone, so a load does not redraw the screen.
    @Published private(set) var progress: Double = 0
    /// The page's own ground (`underPageBackgroundColor`, which WebKit takes from the page's <html> and <body>): what shows
    /// past its ends, and what the screen puts behind the status bar over it.
    @Published private(set) var groundColor: UIColor?

    /// The address an error page stands for, while the error page is shown.
    var errorAddress: String?
    /// Why the last load of the main frame failed: what the error page says, for the agent (`AgentPage`).
    private(set) var loadFailure: String?
    /// How many documents the main frame has committed: the agent tells one document from the next by it, a reload of
    /// the same address too (`AgentPage`).
    private(set) var committed = 0
    /// The HTTPS address that was asked for in place of an HTTP one last, so that a server that sends the person
    /// back to HTTP does not start a loop.
    var lastUpgrade: String?
    /// Whether the blocker's rules are on this page's web view now, and which set of them.
    var blockingApplied = false
    var rulesRevision = 0
    /// The web view's process ended while the tab was in the background: it is loaded again when it comes forward.
    var needsReload = false
    /// The visit that was recorded for the page and the title it had then.
    var visitAddress: String?
    var visitTitle = ""
    /// Told whenever the person scrolls the page: where it is now and was before, how much of it shows, how tall it is
    /// (points from the top of the page). The screen hides its bars by it.
    var onScroll: ((_ y: CGFloat, _ previousY: CGFloat, _ viewport: CGFloat, _ content: CGFloat) -> Void)?

    private var observations: [NSKeyValueObservation] = []
    /// When Sid's own buttons last asked for a step back or forward. A step WebKit takes on its own (the swipe from the
    /// screen's edge) gets the same tap of the Taptic Engine as the buttons give; a button's step is not tapped twice.
    private var historyAskedAt = Date.distantPast
    let refreshControl = UIRefreshControl()
    /// Sid's mark in the refresh control, in place of its spinner.
    private let refreshMark = RefreshMarkView()
    /// Chrome's pull-down action picker, while its setting is on (`PullActions.swift`), and the look's accent for it.
    var pullActions: PullActions?
    var pullSetting: AnyCancellable?
    private(set) var lookAccent: UIColor = .tintColor
    private var loadingErrorPage = false
    /// Pinch to summarize (`SidGestures.swift`).
    private var pinchWatcher: SidPinchWatcher?

    init(tabID: UInt64, isPrivate: Bool, configuration: WKWebViewConfiguration, host: PageHost) {
        self.tabID = tabID
        self.isPrivate = isPrivate
        self.host = host
        webView = WKWebView(frame: .zero, configuration: configuration)
        super.init()
        webView.navigationDelegate = self
        webView.uiDelegate = self
        webView.allowsBackForwardNavigationGestures = true
        // Links and images get Sid's own menu (see `longPressed`), not the system's preview.
        webView.allowsLinkPreview = false
        #if DEBUG
        webView.isInspectable = true
        #endif
        refreshControl.addTarget(self, action: #selector(refreshPulled), for: .valueChanged)
        refreshControl.tintColor = .clear
        refreshMark.frame = refreshControl.bounds
        refreshMark.autoresizingMask = [.flexibleWidth, .flexibleHeight]
        refreshControl.addSubview(refreshMark)
        webView.scrollView.refreshControl = refreshControl
        let press = UILongPressGestureRecognizer(target: self, action: #selector(longPressed(_:)))
        press.minimumPressDuration = 0.5
        press.cancelsTouchesInView = false
        press.delegate = self
        webView.addGestureRecognizer(press)
        pinchWatcher = SidPinchWatcher(page: self)
        observe()
        watchPullSetting()
    }

    // MARK: Observing the web view

    private func observe() {
        func changed<Value>(_ keyPath: KeyPath<WKWebView, Value>) -> NSKeyValueObservation {
            webView.observe(keyPath, options: [.new]) { [weak self] _, _ in
                Task { @MainActor [weak self] in self?.webViewChanged() }
            }
        }
        observations = [
            changed(\.url), changed(\.title), changed(\.canGoBack), changed(\.canGoForward), changed(\.isLoading),
            webView.observe(\.estimatedProgress, options: [.new]) { [weak self] _, _ in
                Task { @MainActor [weak self] in self?.updateProgress() }
            },
            webView.observe(\.underPageBackgroundColor, options: [.initial, .new]) { [weak self] _, _ in
                Task { @MainActor [weak self] in self?.groundChanged() }
            },
            // The offset changes on the main thread, as often as the screen draws while the page is touched.
            webView.scrollView.observe(\.contentOffset, options: [.old, .new]) { [weak self] scroll, change in
                guard let old = change.oldValue, let new = change.newValue else { return }
                MainActor.assumeIsolated { self?.scrolled(scroll, from: old, to: new) }
            },
        ]
    }

    private func scrolled(_ scroll: UIScrollView, from old: CGPoint, to new: CGPoint) {
        let inset = scroll.adjustedContentInset
        refreshMark.pulled(-(new.y + inset.top))
        pullActions?.pulled(scroll)
        guard let onScroll else { return }
        let viewport = scroll.bounds.height - inset.top - inset.bottom
        onScroll(new.y + inset.top, old.y + inset.top, viewport, scroll.contentSize.height)
    }

    /// The colour of the pull-to-refresh mark (`accent`). The screen sets it from the look in force, so it follows it.
    /// What shows past the page's ends is the page's own ground, as in Safari (`groundColor`).
    func setLook(accent: UIColor) {
        refreshMark.tint = accent
        lookAccent = accent
        pullActions?.tint = accent
    }

    private func groundChanged() {
        let color: UIColor? = webView.underPageBackgroundColor
        if color != groundColor { groundColor = color }
    }

    /// The room the bars take over the page, at its top and its foot: the page's content starts below the top one and ends
    /// above the other, and scrolls under them. A page that is at its top stays at its top as the room changes.
    func setInsets(top: CGFloat, bottom: CGFloat) {
        let scroll = webView.scrollView
        let old = scroll.contentInset
        guard abs(old.top - top) > 0.5 || abs(old.bottom - bottom) > 0.5 else { return }
        let atTop = scroll.contentOffset.y <= -old.top + 1
        scroll.contentInset = UIEdgeInsets(top: top, left: 0, bottom: bottom, right: 0)
        scroll.verticalScrollIndicatorInsets = scroll.contentInset
        if atTop { scroll.contentOffset.y = -top }
    }

    private func webViewChanged() {
        if !webView.isLoading { endRefreshing() }
        updateProgress()
        host?.pageChanged(self)
    }

    private func updateProgress() {
        let value = webView.isLoading ? max(webView.estimatedProgress, 0.05) : 0
        if abs(value - progress) > 0.01 || value == 0 { progress = value }
    }

    /// Ends everything the page does: the web view is about to be dropped.
    func teardown() {
        observations.forEach { $0.invalidate() }
        observations.removeAll()
        webView.stopLoading()
        webView.navigationDelegate = nil
        webView.uiDelegate = nil
        webView.removeFromSuperview()
    }

    // MARK: Loading

    func load(_ address: String) {
        guard let url = URL(string: address) else { return }
        webView.load(URLRequest(url: url))
    }

    /// Shows an error page for `failingURL` in the web view (its base address is the failing one, as on Android).
    func showHTML(_ html: String, for failingURL: String) {
        errorAddress = failingURL
        loadingErrorPage = true
        webView.loadHTMLString(html, baseURL: URL(string: failingURL))
    }

    @objc private func refreshPulled() {
        refreshMark.beginRefreshing()
        host?.reload(self)
    }

    /// Ends the pull-to-refresh. The mark stops at the end of a beat of its turning, and turns one beat at least, so that a
    /// page that reloads from the cache at once still shows it; the page is drawn meanwhile.
    private func endRefreshing() {
        guard refreshControl.isRefreshing else { return }
        let wait = refreshMark.untilRest
        guard wait <= 0 else {
            DispatchQueue.main.asyncAfter(deadline: .now() + wait) { [weak self] in
                guard let self, !self.webView.isLoading else { return }
                self.endRefreshing()
            }
            return
        }
        refreshMark.endRefreshing()
        refreshControl.endRefreshing()
    }

    /// Sid's own buttons are about to step back or forward in the page's history (they give the tap themselves).
    func historyAsked() {
        historyAskedAt = Date()
    }

    // MARK: Text size, find, snapshot

    func setTextSize(percent: UInt32) {
        webView.pageZoom = CGFloat(percent) / 100
    }

    /// Finds the next (or previous) match and shows it. False when there is none.
    func find(_ text: String, backwards: Bool) async -> Bool {
        guard !text.isEmpty else {
            clearFind()
            return false
        }
        let configuration = WKFindConfiguration()
        configuration.backwards = backwards
        configuration.caseSensitive = false
        configuration.wraps = true
        let result = try? await webView.find(text, configuration: configuration)
        return result?.matchFound ?? false
    }

    func clearFind() {
        webView.evaluateJavaScript("window.getSelection().removeAllRanges()", completionHandler: nil)
    }

    /// A small picture of the page for the tab switcher.
    func snapshot() async -> UIImage? {
        let configuration = WKSnapshotConfiguration()
        configuration.snapshotWidth = 420
        return try? await webView.takeSnapshot(configuration: configuration)
    }

    // MARK: Long press

    @objc private func longPressed(_ gesture: UILongPressGestureRecognizer) {
        guard gesture.state == .began else { return }
        let point = gesture.location(in: webView)
        let scale = max(webView.pageZoom * webView.scrollView.zoomScale, 0.1)
        let script = LinkHitTest.script(x: point.x / scale, y: point.y / scale)
        webView.evaluateJavaScript(script) { [weak self] result, _ in
            guard let self, let json = result as? String, let target = LinkHitTest.target(json, isPrivate: isPrivate) else {
                return
            }
            sidHaptic(.medium)
            host?.longPress(self, target: target)
        }
    }
}

// MARK: - Gestures

extension PageController: UIGestureRecognizerDelegate {
    nonisolated func gestureRecognizer(
        _ gestureRecognizer: UIGestureRecognizer,
        shouldRecognizeSimultaneouslyWith other: UIGestureRecognizer
    ) -> Bool {
        true
    }
}

// MARK: - Navigation

extension PageController: WKNavigationDelegate {
    /// Schemes whose links are never handed to another app.
    private static let neverOutside: Set<String> = ["javascript", "data", "file", "blob", "ws", "wss", "about", "sid-proceed"]

    func webView(
        _ webView: WKWebView, decidePolicyFor action: WKNavigationAction, preferences: WKWebpagePreferences,
        decisionHandler: @escaping @MainActor (WKNavigationActionPolicy, WKWebpagePreferences) -> Void
    ) {
        guard let url = action.request.url else {
            decisionHandler(.cancel, preferences)
            return
        }
        // Frames inside a page load whatever the page asks; the blocker's rules decide what they may fetch.
        if action.targetFrame?.isMainFrame == false {
            decisionHandler(.allow, preferences)
            return
        }
        // The swipe from the screen's edge went back or forward: the same tap as the buttons give.
        if action.navigationType == .backForward, Date().timeIntervalSince(historyAskedAt) > 1 { sidHaptic(.medium) }
        let address = url.absoluteString
        let scheme = url.scheme?.lowercased() ?? ""
        if loadingErrorPage {
            loadingErrorPage = false
            decisionHandler(.allow, preferences)
            return
        }
        guard let host else {
            decisionHandler(.cancel, preferences)
            return
        }
        if host.proceedOverHttp(self, link: address) {
            decisionHandler(.cancel, preferences)
            return
        }
        if scheme == "about" {
            decisionHandler(address == "about:blank" ? .allow : .cancel, preferences)
            return
        }
        // A link with a name to a file the page made itself (`blob:`, `data:`) is a download, where the page's own script
        // (see `BlobScript`) did not take it first.
        if scheme == "blob" || scheme == "data", action.shouldPerformDownload {
            decisionHandler(.download, preferences)
            return
        }
        guard scheme == "http" || scheme == "https" else {
            // mailto:, tel:, other apps' links: only when a person asked for it by touching.
            if !Self.neverOutside.contains(scheme), action.navigationType == .linkActivated {
                host.openOutside(url)
            }
            decisionHandler(.cancel, preferences)
            return
        }
        // A page that opens a window: the new tab's own page decides about the address (HTTPS first, the blocker's
        // rules), so nothing here may touch this page.
        if action.targetFrame == nil {
            decisionHandler(.allow, preferences)
            return
        }
        // A new load, "Try again" included, is a page of its own: the error page is over.
        errorAddress = nil
        if scheme == "http", let secure = host.upgrade(self, url: address), secure != lastUpgrade, let target = URL(string: secure) {
            lastUpgrade = secure
            webView.load(URLRequest(url: target))
            decisionHandler(.cancel, preferences)
            return
        }
        if action.shouldPerformDownload {
            decisionHandler(.download, preferences)
            return
        }
        if host.wantsDesktop(address) {
            preferences.preferredContentMode = .desktop
        }
        host.prepareBlocking(self, for: address)
        decisionHandler(.allow, preferences)
    }

    func webView(
        _ webView: WKWebView, decidePolicyFor response: WKNavigationResponse,
        decisionHandler: @escaping @MainActor (WKNavigationResponsePolicy) -> Void
    ) {
        guard response.isForMainFrame else {
            decisionHandler(.allow)
            return
        }
        var attachment = false
        if let http = response.response as? HTTPURLResponse,
           let disposition = http.value(forHTTPHeaderField: "Content-Disposition") {
            attachment = disposition.trimmingCharacters(in: .whitespaces).lowercased().hasPrefix("attachment")
        }
        decisionHandler(attachment || !response.canShowMIMEType ? .download : .allow)
    }

    func webView(_ webView: WKWebView, navigationAction: WKNavigationAction, didBecome download: WKDownload) {
        host?.downloadBegan(self, download: download)
    }

    func webView(_ webView: WKWebView, navigationResponse: WKNavigationResponse, didBecome download: WKDownload) {
        host?.downloadBegan(self, download: download)
    }

    func webView(_ webView: WKWebView, didStartProvisionalNavigation navigation: WKNavigation!) {
        host?.pageStarted(self, url: webView.url?.absoluteString ?? "")
    }

    func webView(_ webView: WKWebView, didCommit navigation: WKNavigation!) {
        committed += 1
        host?.pageChanged(self)
    }

    func webView(_ webView: WKWebView, didFinish navigation: WKNavigation!) {
        loadingErrorPage = false
        endRefreshing()
        host?.pageFinished(self, url: webView.url?.absoluteString ?? "")
    }

    func webView(_ webView: WKWebView, didFail navigation: WKNavigation!, withError error: Error) {
        failed(error)
    }

    func webView(_ webView: WKWebView, didFailProvisionalNavigation navigation: WKNavigation!, withError error: Error) {
        failed(error)
    }

    private func failed(_ error: Error) {
        loadingErrorPage = false
        endRefreshing()
        let error = error as NSError
        guard !WebErrors.isCancellation(error) else {
            host?.pageChanged(self)
            return
        }
        let failing = (error.userInfo[NSURLErrorFailingURLStringErrorKey] as? String)
            ?? (error.userInfo[NSURLErrorFailingURLErrorKey] as? URL)?.absoluteString
            ?? webView.url?.absoluteString ?? ""
        loadFailure = error.localizedDescription
        host?.loadFailed(self, failingURL: failing, error: error)
    }

    func webView(
        _ webView: WKWebView, didReceive challenge: URLAuthenticationChallenge,
        completionHandler: @escaping @MainActor (URLSession.AuthChallengeDisposition, URLCredential?) -> Void
    ) {
        let method = challenge.protectionSpace.authenticationMethod
        guard method == NSURLAuthenticationMethodHTTPBasic || method == NSURLAuthenticationMethodHTTPDigest
            || method == NSURLAuthenticationMethodNTLM else {
            // Certificates are judged by the system: a site it does not trust is refused.
            completionHandler(.performDefaultHandling, nil)
            return
        }
        let space = challenge.protectionSpace
        Presenter.credentials(host: space.host, realm: space.realm) { name, password in
            if let name, let password {
                // A private tab's sign-in is not remembered.
                let persistence: URLCredential.Persistence = self.isPrivate ? .none : .forSession
                completionHandler(.useCredential, URLCredential(user: name, password: password, persistence: persistence))
            } else {
                completionHandler(.cancelAuthenticationChallenge, nil)
            }
        }
    }

    func webViewWebContentProcessDidTerminate(_ webView: WKWebView) {
        host?.contentProcessEnded(self)
    }
}

// MARK: - UI

extension PageController: WKUIDelegate {
    func webView(
        _ webView: WKWebView, createWebViewWith configuration: WKWebViewConfiguration,
        for navigationAction: WKNavigationAction, windowFeatures: WKWindowFeatures
    ) -> WKWebView? {
        host?.createWindow(from: self, configuration: configuration)?.webView
    }

    func webViewDidClose(_ webView: WKWebView) {
        host?.closeWindow(self)
    }

    func webView(
        _ webView: WKWebView, requestMediaCapturePermissionFor origin: WKSecurityOrigin,
        initiatedByFrame frame: WKFrameInfo, type: WKMediaCaptureType,
        decisionHandler: @escaping @MainActor (WKPermissionDecision) -> Void
    ) {
        guard let host else {
            decisionHandler(.deny)
            return
        }
        host.mediaCapture(self, origin: origin, type: type, decide: decisionHandler)
    }

    func webView(
        _ webView: WKWebView, runJavaScriptAlertPanelWithMessage message: String, initiatedByFrame frame: WKFrameInfo,
        completionHandler: @escaping @MainActor () -> Void
    ) {
        Presenter.dialog(host: frame.request.url?.host ?? "", message: message, defaultText: nil, cancellable: false) { _, _ in
            completionHandler()
        }
    }

    func webView(
        _ webView: WKWebView, runJavaScriptConfirmPanelWithMessage message: String, initiatedByFrame frame: WKFrameInfo,
        completionHandler: @escaping @MainActor (Bool) -> Void
    ) {
        Presenter.dialog(host: frame.request.url?.host ?? "", message: message, defaultText: nil, cancellable: true) { accepted, _ in
            completionHandler(accepted)
        }
    }

    func webView(
        _ webView: WKWebView, runJavaScriptTextInputPanelWithPrompt prompt: String, defaultText: String?,
        initiatedByFrame frame: WKFrameInfo, completionHandler: @escaping @MainActor (String?) -> Void
    ) {
        Presenter.dialog(host: frame.request.url?.host ?? "", message: prompt, defaultText: defaultText ?? "", cancellable: true) { accepted, text in
            completionHandler(accepted ? text : nil)
        }
    }
}
