import UIKit
import WebKit

/// A regular tab as the extensions see it (`browser.tabs`). Only regular tabs are told to WebKit: the private set never is,
/// and while it is in front the regular tabs stay as they were.
@available(iOS 18.4, *)
@MainActor
final class ExtensionTab: NSObject, WKWebExtensionTab {
    let id: UInt64
    weak var host: ExtensionHost?
    weak var page: PageController?

    init(id: UInt64, host: ExtensionHost) {
        self.id = id
        self.host = host
    }

    private var model: MobileTab? { host?.store.state.tabs.first { $0.id == id } }

    func window(for context: WKWebExtensionContext) -> (any WKWebExtensionWindow)? { host?.window }

    func indexInWindow(for context: WKWebExtensionContext) -> Int { host?.order.firstIndex(of: id) ?? 0 }

    func webView(for context: WKWebExtensionContext) -> WKWebView? { page?.webView }

    func title(for context: WKWebExtensionContext) -> String? { page?.webView.title ?? model?.title }

    func url(for context: WKWebExtensionContext) -> URL? { page?.webView.url ?? model.flatMap { URL(string: $0.address) } }

    func isLoadingComplete(for context: WKWebExtensionContext) -> Bool { !(page?.webView.isLoading ?? false) }

    func isSelected(for context: WKWebExtensionContext) -> Bool { host?.activeID == id }

    func zoomFactor(for context: WKWebExtensionContext) -> Double { Double(page?.webView.pageZoom ?? 1) }

    func activate(for context: WKWebExtensionContext, completionHandler: @escaping ((any Error)?) -> Void) {
        host?.store.selectTab(id)
        completionHandler(nil)
    }

    func close(for context: WKWebExtensionContext, completionHandler: @escaping ((any Error)?) -> Void) {
        host?.store.closeTab(id)
        completionHandler(nil)
    }

    func loadURL(_ url: URL, for context: WKWebExtensionContext, completionHandler: @escaping ((any Error)?) -> Void) {
        if let page, let store = host?.store { store.load(page, url.absoluteString) }
        completionHandler(nil)
    }

    func reload(fromOrigin: Bool, for context: WKWebExtensionContext, completionHandler: @escaping ((any Error)?) -> Void) {
        if fromOrigin { page?.webView.reloadFromOrigin() } else { page?.webView.reload() }
        completionHandler(nil)
    }

    func goBack(for context: WKWebExtensionContext, completionHandler: @escaping ((any Error)?) -> Void) {
        page?.webView.goBack()
        completionHandler(nil)
    }

    func goForward(for context: WKWebExtensionContext, completionHandler: @escaping ((any Error)?) -> Void) {
        page?.webView.goForward()
        completionHandler(nil)
    }
}

/// The one window of regular tabs.
@available(iOS 18.4, *)
@MainActor
final class ExtensionWindow: NSObject, WKWebExtensionWindow {
    weak var host: ExtensionHost?

    func tabs(for context: WKWebExtensionContext) -> [any WKWebExtensionTab] {
        guard let host else { return [] }
        return host.order.compactMap { host.tabs[$0] }
    }

    func activeTab(for context: WKWebExtensionContext) -> (any WKWebExtensionTab)? {
        host?.activeID.flatMap { host?.tabs[$0] }
    }

    func windowType(for context: WKWebExtensionContext) -> WKWebExtension.WindowType { .normal }

    func windowState(for context: WKWebExtensionContext) -> WKWebExtension.WindowState { .fullscreen }

    func isPrivate(for context: WKWebExtensionContext) -> Bool { false }

    func screenFrame(for context: WKWebExtensionContext) -> CGRect {
        Presenter.top?.view.window?.screen.bounds ?? .zero
    }

    func frame(for context: WKWebExtensionContext) -> CGRect {
        Presenter.top?.view.window?.bounds ?? .zero
    }
}

@available(iOS 18.4, *)
extension ExtensionHost {
    /// Tells WebKit what changed among the regular tabs since it last heard: tabs opened and closed, a new address, title or
    /// load state, the tab in front. Nothing is told while the private set is in front.
    func syncTabs() {
        guard !store.state.privateMode else { return }
        let current = store.state.tabs.filter { !$0.private }
        let ids = Set(current.map(\.id))
        for (id, tab) in tabs where !ids.contains(id) {
            controller.didCloseTab(tab, windowIsClosing: false)
            forget(id)
        }
        setOrder(current.map(\.id))
        for model in current {
            if let tab = tabs[model.id] {
                tab.page = store.pages[model.id]
                var changed: WKWebExtension.TabChangedProperties = []
                if let old = known[model.id] {
                    if old.address != model.address { changed.insert(.URL) }
                    if old.title != model.title { changed.insert(.title) }
                    if old.loading != model.loading { changed.insert(.loading) }
                }
                if !changed.isEmpty { controller.didChangeTabProperties(changed, for: tab) }
            } else {
                let tab = ExtensionTab(id: model.id, host: self)
                tab.page = store.pages[model.id]
                remember(tab)
                controller.didOpenTab(tab)
            }
            note(model)
        }
        if let active = store.state.active, !active.private, let tab = tabs[active.id], active.id != activeID {
            let previous = activeID.flatMap { tabs[$0] }
            setActive(active.id)
            controller.didActivateTab(tab, previousActiveTab: previous)
        }
    }
}
