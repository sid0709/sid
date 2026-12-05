import WebKit

@MainActor
final class BrowserPage: NSObject, WKNavigationDelegate {
    let view = WKWebView()
    private let tabID: UInt64
    private weak var store: BrowserStore?

    init(tabID: UInt64, store: BrowserStore) {
        self.tabID = tabID
        self.store = store
        super.init()
        view.navigationDelegate = self
        view.allowsBackForwardNavigationGestures = true
        view.configuration.preferences.javaScriptCanOpenWindowsAutomatically = false
    }

    func load(_ address: String) {
        guard allowedPageAddress(address: address), let url = URL(string: address) else { return }
        view.load(URLRequest(url: url))
    }

    func webView(
        _ webView: WKWebView, decidePolicyFor action: WKNavigationAction,
        decisionHandler: @escaping @MainActor (WKNavigationActionPolicy) -> Void
    ) {
        let address = action.request.url?.absoluteString ?? ""
        if action.targetFrame?.isMainFrame == false {
            decisionHandler(.allow)
        } else if !allowedPageAddress(address: address) {
            decisionHandler(.cancel)
        } else if action.targetFrame == nil {
            if action.navigationType == .linkActivated { store?.open(address) }
            decisionHandler(.cancel)
        } else {
            decisionHandler(.allow)
        }
    }

    func webView(_ webView: WKWebView, didStartProvisionalNavigation _: WKNavigation!) {
        store?.pageChanged(tabID, webView)
    }

    func webView(_ webView: WKWebView, didCommit _: WKNavigation!) {
        store?.pageChanged(tabID, webView)
    }

    func webView(_ webView: WKWebView, didFinish _: WKNavigation!) {
        store?.pageChanged(tabID, webView)
        store?.pageFinished(tabID, webView)
    }

    func webView(_ webView: WKWebView, didFail _: WKNavigation!, withError _: Error) {
        store?.pageChanged(tabID, webView)
    }

    func webView(_ webView: WKWebView, didFailProvisionalNavigation _: WKNavigation!, withError _: Error) {
        store?.pageChanged(tabID, webView)
    }
}
