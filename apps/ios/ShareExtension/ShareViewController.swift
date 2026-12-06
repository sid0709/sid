import UIKit
import UniformTypeIdentifiers

/// "Open in Sid" in the share sheet of other apps. A share extension may not use `UIApplication.shared`, so
/// it hands the page to the app with a `sid://` link and asks the system to open that, the way other
/// browsers' extensions do. The app checks the address itself (see `BrowserStore.handleIncoming`).
final class ShareViewController: UIViewController {
    override func viewDidLoad() {
        super.viewDidLoad()
        view.backgroundColor = .clear
    }

    override func viewDidAppear(_ animated: Bool) {
        super.viewDidAppear(animated)
        Task { @MainActor in
            if let link = await handoffLink() {
                openApp(link)
            }
            extensionContext?.completeRequest(returningItems: nil)
        }
    }

    /// `sid://open?url=...` for a page, `sid://search?q=...` for other shared text.
    private func handoffLink() async -> URL? {
        let providers = (extensionContext?.inputItems as? [NSExtensionItem] ?? []).flatMap { $0.attachments ?? [] }
        for provider in providers where provider.hasItemConformingToTypeIdentifier(UTType.url.identifier) {
            if let item = try? await provider.loadItem(forTypeIdentifier: UTType.url.identifier),
               let url = (item as? URL) ?? (item as? NSURL) as URL?,
               let link = Self.link(host: "open", name: "url", value: url.absoluteString) {
                return link
            }
        }
        for provider in providers where provider.hasItemConformingToTypeIdentifier(UTType.plainText.identifier) {
            if let item = try? await provider.loadItem(forTypeIdentifier: UTType.plainText.identifier),
               let text = (item as? String)?.trimmingCharacters(in: .whitespacesAndNewlines), !text.isEmpty {
                let isAddress = URL(string: text).map { ["http", "https"].contains($0.scheme?.lowercased() ?? "") } ?? false
                return Self.link(host: isAddress ? "open" : "search", name: isAddress ? "url" : "q", value: text)
            }
        }
        return nil
    }

    private static func link(host: String, name: String, value: String) -> URL? {
        var parts = URLComponents()
        parts.scheme = "sid"
        parts.host = host
        parts.queryItems = [URLQueryItem(name: name, value: value)]
        return parts.url
    }

    /// Finds the running `UIApplication` up the responder chain and calls its public `open(_:options:completionHandler:)`
    /// by selector: the Swift API is marked unavailable in extensions, the method itself is not.
    private func openApp(_ url: URL) {
        let selector = NSSelectorFromString("openURL:options:completionHandler:")
        var responder: UIResponder? = self
        while let current = responder {
            if let application = current as? UIApplication, application.responds(to: selector) {
                typealias Open = @convention(c) (AnyObject, Selector, URL, [UIApplication.OpenExternalURLOptionsKey: Any], ((Bool) -> Void)?) -> Void
                let open = unsafeBitCast(application.method(for: selector), to: Open.self)
                open(application, selector, url, [:], nil)
                return
            }
            responder = current.next
        }
    }
}
