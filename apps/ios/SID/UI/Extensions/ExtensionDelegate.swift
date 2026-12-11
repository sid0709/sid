import UIKit
import WebKit

/// What WebKit asks of the browser for the extensions: its windows, new tabs, the popup of an extension's button, its
/// options page, and the person's leave when an extension asks for more than it was given.
@available(iOS 18.4, *)
extension ExtensionHost: WKWebExtensionControllerDelegate {
    func webExtensionController(
        _ controller: WKWebExtensionController, openWindowsFor extensionContext: WKWebExtensionContext
    ) -> [any WKWebExtensionWindow] {
        [window]
    }

    func webExtensionController(
        _ controller: WKWebExtensionController, focusedWindowFor extensionContext: WKWebExtensionContext
    ) -> (any WKWebExtensionWindow)? {
        store.state.privateMode ? nil : window
    }

    func webExtensionController(
        _ controller: WKWebExtensionController, openNewTabUsing configuration: WKWebExtension.TabConfiguration,
        for extensionContext: WKWebExtensionContext,
        completionHandler: @escaping ((any WKWebExtensionTab)?, (any Error)?) -> Void
    ) {
        let address = configuration.url?.absoluteString ?? ""
        guard let id = store.openTab(address, inPrivate: false, background: !configuration.shouldBeActive) else {
            completionHandler(nil, nil)
            return
        }
        syncTabs()
        completionHandler(tabs[id], nil)
    }

    func webExtensionController(
        _ controller: WKWebExtensionController, openOptionsPageFor extensionContext: WKWebExtensionContext,
        completionHandler: @escaping ((any Error)?) -> Void
    ) {
        ExtensionPages.showOptions(of: extensionContext)
        completionHandler(nil)
    }

    func webExtensionController(
        _ controller: WKWebExtensionController, presentActionPopup action: WKWebExtension.Action,
        for context: WKWebExtensionContext, completionHandler: @escaping ((any Error)?) -> Void
    ) {
        if let popup = action.popupViewController { ExtensionPages.present(popup, title: context.webExtension.displayName) }
        completionHandler(nil)
    }

    func webExtensionController(
        _ controller: WKWebExtensionController, didUpdate action: WKWebExtension.Action,
        forExtensionContext context: WKWebExtensionContext
    ) {
        owner.actionChanged()
    }

    func webExtensionController(
        _ controller: WKWebExtensionController, promptForPermissions permissions: Set<WKWebExtension.Permission>,
        in tab: (any WKWebExtensionTab)?, for extensionContext: WKWebExtensionContext,
        completionHandler: @escaping (Set<WKWebExtension.Permission>, Date?) -> Void
    ) {
        let names = permissions.map(\.rawValue).sorted()
        ask(extensionContext, t("ios_ext_prompt_permissions", names.joined(separator: ", "))) { [weak self] allowed in
            if allowed, let id = self?.itemID(of: extensionContext) { self?.owner.remember(id, permissions: names) }
            completionHandler(allowed ? permissions : [], nil)
        }
    }

    func webExtensionController(
        _ controller: WKWebExtensionController, promptForPermissionToAccess urls: Set<URL>,
        in tab: (any WKWebExtensionTab)?, for extensionContext: WKWebExtensionContext,
        completionHandler: @escaping (Set<URL>, Date?) -> Void
    ) {
        let hosts = Array(Set(urls.compactMap(\.host))).sorted()
        ask(extensionContext, t("ios_ext_prompt_sites", hosts.joined(separator: ", "))) { [weak self] allowed in
            if allowed, let id = self?.itemID(of: extensionContext) { self?.owner.remember(id, sites: hosts) }
            completionHandler(allowed ? urls : [], nil)
        }
    }

    func webExtensionController(
        _ controller: WKWebExtensionController, promptForPermissionMatchPatterns matchPatterns: Set<WKWebExtension.MatchPattern>,
        in tab: (any WKWebExtensionTab)?, for extensionContext: WKWebExtensionContext,
        completionHandler: @escaping (Set<WKWebExtension.MatchPattern>, Date?) -> Void
    ) {
        let patterns = matchPatterns.map(\.string).sorted()
        ask(extensionContext, t("ios_ext_prompt_sites", patterns.joined(separator: ", "))) { [weak self] allowed in
            if allowed, let id = self?.itemID(of: extensionContext) { self?.owner.remember(id, patterns: patterns) }
            completionHandler(allowed ? matchPatterns : [], nil)
        }
    }

    /// Asks the person with the system's alert; an alert that cannot be shown counts as a no.
    private func ask(_ context: WKWebExtensionContext, _ message: String, answer: @escaping @MainActor (Bool) -> Void) {
        let name = context.webExtension.displayName ?? ""
        let alert = UIAlertController(title: t("ios_ext_prompt_title", name), message: message, preferredStyle: .alert)
        alert.addAction(UIAlertAction(title: t("ios_ext_dont_allow"), style: .cancel) { _ in answer(false) })
        alert.addAction(UIAlertAction(title: t("common_allow"), style: .default) { _ in answer(true) })
        Presenter.present(alert, giveUp: { answer(false) })
    }
}

/// The extensions' own pages over the browser: the popup of an extension's button, and its options page.
@available(iOS 18.4, *)
@MainActor
enum ExtensionPages {
    /// Shows `controller` as a sheet that stops at half the screen and can be pulled up, with a Done button.
    static func present(_ controller: UIViewController, title: String?) {
        let navigation = UINavigationController(rootViewController: controller)
        controller.title = title
        controller.navigationItem.rightBarButtonItem = UIBarButtonItem(
            systemItem: .done, primaryAction: UIAction { [weak navigation] _ in navigation?.dismiss(animated: true) })
        navigation.modalPresentationStyle = .pageSheet
        if let sheet = navigation.sheetPresentationController {
            sheet.detents = [.medium(), .large()]
            sheet.prefersGrabberVisible = true
        }
        Presenter.top?.present(navigation, animated: true)
    }

    /// The options page runs in a web view of the extension's own configuration.
    static func showOptions(of context: WKWebExtensionContext) {
        guard let url = context.optionsPageURL, let configuration = context.webViewConfiguration else { return }
        let page = WKWebView(frame: .zero, configuration: configuration)
        page.load(URLRequest(url: url))
        let controller = UIViewController()
        controller.view = page
        present(controller, title: context.webExtension.displayName)
    }
}
