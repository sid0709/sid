import SwiftUI
import WebKit

/// What is behind a link, shown small above the choices of the link sheet. The page is loaded by a web view of its own that
/// keeps nothing (no cookies, no storage, no cache), runs no script, cannot be touched and has the blocker's rules on it, so
/// looking does not tell the site who looked more than the load itself does. Only HTTPS links are shown.
@MainActor
final class LinkPreviewModel: NSObject, ObservableObject, WKNavigationDelegate {
    enum Phase { case loading, ready, failed }

    @Published private(set) var phase = Phase.loading
    let webView: WKWebView

    init(rules: [WKContentRuleList]) {
        let configuration = WKWebViewConfiguration()
        configuration.websiteDataStore = ProxyPrefs.shared.attached(.nonPersistent())
        configuration.defaultWebpagePreferences.allowsContentJavaScript = false
        configuration.applicationNameForUserAgent = WebConfiguration.applicationName
        configuration.mediaTypesRequiringUserActionForPlayback = .all
        configuration.allowsInlineMediaPlayback = false
        for rule in rules { configuration.userContentController.add(rule) }
        webView = WKWebView(frame: .zero, configuration: configuration)
        super.init()
        webView.navigationDelegate = self
        webView.isUserInteractionEnabled = false
        webView.scrollView.isScrollEnabled = false
        webView.isOpaque = false
        webView.backgroundColor = .clear
    }

    func load(_ address: String) {
        guard let url = URL(string: address), url.scheme?.lowercased() == "https" else {
            phase = .failed
            return
        }
        webView.load(URLRequest(url: url, cachePolicy: .reloadIgnoringLocalCacheData, timeoutInterval: 15))
    }

    func stop() {
        webView.stopLoading()
        webView.navigationDelegate = nil
    }

    func webView(_ webView: WKWebView, didFinish navigation: WKNavigation!) {
        phase = .ready
    }

    func webView(_ webView: WKWebView, didFail navigation: WKNavigation!, withError error: Error) {
        phase = .failed
    }

    func webView(_ webView: WKWebView, didFailProvisionalNavigation navigation: WKNavigation!, withError error: Error) {
        phase = .failed
    }

    /// A file is not a page: it is not downloaded for a preview.
    func webView(
        _ webView: WKWebView, decidePolicyFor response: WKNavigationResponse,
        decisionHandler: @escaping @MainActor (WKNavigationResponsePolicy) -> Void
    ) {
        decisionHandler(response.canShowMIMEType ? .allow : .cancel)
    }
}

/// The card: the page in a rounded frame, a spinner while it loads, and the site's name on a pill of glass.
struct LinkPreviewCard: View {
    @EnvironmentObject private var store: BrowserStore
    @Environment(\.sid) private var sid
    let address: String
    @State private var model: LinkPreviewModel?

    var body: some View {
        let shape = RoundedRectangle(cornerRadius: 18, style: .continuous)
        ZStack {
            sid.wash
            if let model {
                PreviewWebView(model: model)
                PreviewOverlay(model: model, address: address)
            }
        }
        .frame(height: 188)
        .clipShape(shape)
        .overlay { shape.strokeBorder(sid.line, lineWidth: 1) }
        .transition(.opacity.combined(with: .scale(scale: 0.97)))
        .accessibilityElement(children: .ignore)
        .accessibilityLabel(t("ios_pt_preview_label", displayHost(address: address)))
        .task {
            guard model == nil else { return }
            let rules = store.shields.blockingFor(address: address) ? store.ruleLists : []
            let made = LinkPreviewModel(rules: rules)
            model = made
            made.load(address)
        }
        .onDisappear { model?.stop() }
    }
}

private struct PreviewWebView: UIViewRepresentable {
    let model: LinkPreviewModel

    func makeUIView(context: Context) -> WKWebView { model.webView }
    func updateUIView(_ view: WKWebView, context: Context) {}
}

private struct PreviewOverlay: View {
    @Environment(\.sid) private var sid
    @ObservedObject var model: LinkPreviewModel
    let address: String

    var body: some View {
        ZStack(alignment: .bottomLeading) {
            switch model.phase {
            case .loading:
                SheetSpinner(size: 22).frame(maxWidth: .infinity, maxHeight: .infinity)
            case .failed:
                SheetText(t("ios_pt_preview_failed"), size: 13.5, color: sid.muted, align: .center)
                    .padding(24)
                    .frame(maxWidth: .infinity, maxHeight: .infinity)
            case .ready:
                EmptyView()
            }
            SidGlassPill(height: 30, horizontal: 11) {
                SidIcon("lock", size: 13, tint: sid.muted)
                SheetText(displayHost(address: address), size: 12.5, weight: 620, maxLines: 1)
            }
            .padding(10)
        }
        .animation(.sidGlassQuick, value: model.phase == .ready)
    }
}
