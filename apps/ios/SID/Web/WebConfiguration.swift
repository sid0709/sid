import UIKit
import WebKit

/// How the app makes web views.
enum WebConfiguration {
    /// Safari's own tail on the user agent: without it many sites take the web view for an in-app browser.
    static let applicationName: String = {
        let major = ProcessInfo.processInfo.operatingSystemVersion.majorVersion
        return "Version/\(major).0 Mobile/15E148 Safari/604.1"
    }()

    /// Taking the callout off links and images leaves the long press to Sid's own menu.
    private static let calloutScript = WKUserScript(
        source: """
        (function() {
          var style = document.createElement('style');
          style.textContent = 'a, img { -webkit-touch-callout: none !important; }';
          (document.head || document.documentElement).appendChild(style);
        })();
        """,
        injectionTime: .atDocumentStart,
        forMainFrameOnly: false
    )

    static func make(dataStore: WKWebsiteDataStore) -> WKWebViewConfiguration {
        let configuration = WKWebViewConfiguration()
        configuration.websiteDataStore = dataStore
        configuration.applicationNameForUserAgent = applicationName
        configuration.allowsInlineMediaPlayback = true
        configuration.allowsPictureInPictureMediaPlayback = true
        configuration.preferences.javaScriptCanOpenWindowsAutomatically = false
        configuration.preferences.isFraudulentWebsiteWarningEnabled = true
        configuration.defaultWebpagePreferences.allowsContentJavaScript = true
        configuration.userContentController.addUserScript(calloutScript)
        return configuration
    }
}

/// The scene's top view controller and the system dialogs the app puts over it.
@MainActor
enum Presenter {
    static var top: UIViewController? {
        let scenes = UIApplication.shared.connectedScenes.compactMap { $0 as? UIWindowScene }
        let scene = scenes.first { $0.activationState == .foregroundActive } ?? scenes.first
        var controller = scene?.keyWindow?.rootViewController ?? scene?.windows.first?.rootViewController
        while let presented = controller?.presentedViewController {
            controller = presented
        }
        return controller
    }

    /// Whether the app is drawing a dark theme now.
    static var isDark: Bool {
        top?.traitCollection.userInterfaceStyle == .dark
    }

    static func share(_ items: [Any]) {
        guard let controller = top else { return }
        let sheet = UIActivityViewController(activityItems: items, applicationActivities: nil)
        if let popover = sheet.popoverPresentationController {
            popover.sourceView = controller.view
            popover.sourceRect = CGRect(x: controller.view.bounds.midX, y: controller.view.bounds.maxY - 8, width: 1, height: 1)
            popover.permittedArrowDirections = []
        }
        controller.present(sheet, animated: true)
    }

    /// The sign-in of a site that asks for a name and a password (HTTP authentication). `finish(nil, nil)` is a refusal.
    static func credentials(host: String, realm: String?, finish: @escaping @MainActor (String?, String?) -> Void) {
        guard let controller = top else {
            finish(nil, nil)
            return
        }
        let alert = UIAlertController(title: t("ios_auth_title", host), message: realm, preferredStyle: .alert)
        alert.addTextField { field in
            field.placeholder = t("ios_auth_username")
            field.autocapitalizationType = .none
            field.autocorrectionType = .no
            field.textContentType = .username
        }
        alert.addTextField { field in
            field.placeholder = t("ios_auth_password")
            field.isSecureTextEntry = true
            field.textContentType = .password
        }
        alert.addAction(UIAlertAction(title: t("common_cancel"), style: .cancel) { _ in finish(nil, nil) })
        alert.addAction(UIAlertAction(title: t("ios_auth_signin"), style: .default) { _ in
            finish(alert.textFields?.first?.text ?? "", alert.textFields?.last?.text ?? "")
        })
        controller.present(alert, animated: true)
    }

    /// A page's own `alert`, `confirm` or `prompt`. `finish(accepted, text)` is called once.
    static func dialog(
        host: String, message: String, defaultText: String?, cancellable: Bool,
        finish: @escaping @MainActor (Bool, String) -> Void
    ) {
        guard let controller = top else {
            finish(false, "")
            return
        }
        let alert = UIAlertController(
            title: host.isEmpty ? nil : t("ios_js_dialog_title", host), message: message, preferredStyle: .alert
        )
        var field: UITextField?
        if let defaultText {
            alert.addTextField { input in
                input.text = defaultText
                field = input
            }
        }
        if cancellable {
            alert.addAction(UIAlertAction(title: t("common_cancel"), style: .cancel) { _ in finish(false, "") })
        }
        alert.addAction(UIAlertAction(title: t("common_ok"), style: .default) { _ in
            finish(true, field?.text ?? "")
        })
        controller.present(alert, animated: true)
    }
}
