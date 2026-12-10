import AppIntents
import Foundation

// What Siri, Spotlight, the Shortcuts app and the Action button can ask Sid to do: open a new tab (also a private one), scan
// a code, search by voice, search for words, open a link. Each intent opens the app and hands a `sid://` link to the router;
// the app, once it is on the screen, carries the link out the way it carries out any other (`BrowserStore.handleIncoming`).

/// Where the intents leave the links they ask for until the app can act on them (it may be starting).
@MainActor
final class IntentRouter {
    static let shared = IntentRouter()

    private var pending: [URL] = []
    private var deliver: ((URL) -> Void)?

    /// Asks the app for something: `sid://<host>?<query>`.
    func send(host: String, query: [String: String] = [:]) {
        var parts = URLComponents()
        parts.scheme = "sid"
        parts.host = host
        if !query.isEmpty { parts.queryItems = query.sorted { $0.key < $1.key }.map { URLQueryItem(name: $0.key, value: $0.value) } }
        guard let link = parts.url else { return }
        if let deliver {
            deliver(link)
        } else {
            pending.append(link)
        }
    }

    /// The app is on the screen: everything that was asked for while it started is carried out now, and what is asked for
    /// from here on at once.
    func attach(_ deliver: @escaping (URL) -> Void) {
        self.deliver = deliver
        let waiting = pending
        pending = []
        waiting.forEach(deliver)
    }
}

struct NewTabIntent: AppIntent {
    static let title = LocalizedStringResource("ios_in_intent_new_tab", defaultValue: "New tab")
    static let description = IntentDescription(
        LocalizedStringResource("ios_in_intent_new_tab_desc", defaultValue: "Opens Sid with an empty tab."))
    static let openAppWhenRun = true

    @MainActor
    func perform() async throws -> some IntentResult {
        IntentRouter.shared.send(host: "new-tab")
        return .result()
    }
}

struct NewPrivateTabIntent: AppIntent {
    static let title = LocalizedStringResource("ios_in_intent_private_tab", defaultValue: "New private tab")
    static let description = IntentDescription(
        LocalizedStringResource("ios_in_intent_private_tab_desc", defaultValue: "Opens Sid with an empty private tab."))
    static let openAppWhenRun = true

    @MainActor
    func perform() async throws -> some IntentResult {
        IntentRouter.shared.send(host: "new-private-tab")
        return .result()
    }
}

struct ScanCodeIntent: AppIntent {
    static let title = LocalizedStringResource("ios_in_intent_scan", defaultValue: "Scan a code")
    static let description = IntentDescription(
        LocalizedStringResource("ios_in_intent_scan_desc", defaultValue: "Opens Sid's scanner for QR codes and bar codes."))
    static let openAppWhenRun = true

    @MainActor
    func perform() async throws -> some IntentResult {
        IntentRouter.shared.send(host: "scan")
        return .result()
    }
}

struct VoiceSearchIntent: AppIntent {
    static let title = LocalizedStringResource("ios_in_intent_voice", defaultValue: "Search by voice")
    static let description = IntentDescription(
        LocalizedStringResource("ios_in_intent_voice_desc", defaultValue: "Opens Sid and listens for what to search for."))
    static let openAppWhenRun = true

    @MainActor
    func perform() async throws -> some IntentResult {
        IntentRouter.shared.send(host: "voice")
        return .result()
    }
}

struct SearchIntent: AppIntent {
    static let title = LocalizedStringResource("ios_in_intent_search", defaultValue: "Search the web")
    static let description = IntentDescription(
        LocalizedStringResource("ios_in_intent_search_desc", defaultValue: "Searches for words in a new tab of Sid."))
    static let openAppWhenRun = true

    @Parameter(title: LocalizedStringResource("ios_in_intent_search_param", defaultValue: "Search for"))
    var words: String

    @MainActor
    func perform() async throws -> some IntentResult {
        IntentRouter.shared.send(host: "search", query: ["q": words])
        return .result()
    }
}

struct OpenLinkIntent: AppIntent {
    static let title = LocalizedStringResource("ios_in_intent_open", defaultValue: "Open a link")
    static let description = IntentDescription(
        LocalizedStringResource("ios_in_intent_open_desc", defaultValue: "Opens a web address in Sid."))
    static let openAppWhenRun = true

    @Parameter(title: LocalizedStringResource("ios_in_intent_open_param", defaultValue: "Link"))
    var link: URL

    @MainActor
    func perform() async throws -> some IntentResult {
        IntentRouter.shared.send(host: "open", query: ["url": link.absoluteString])
        return .result()
    }
}

/// The shortcuts that need no setup: they are offered to Siri and Spotlight by the phrases, and to the Shortcuts app.
struct SidShortcuts: AppShortcutsProvider {
    static var appShortcuts: [AppShortcut] {
        AppShortcut(
            intent: NewTabIntent(),
            phrases: ["New tab in \(.applicationName)", "Open a new tab in \(.applicationName)"],
            shortTitle: LocalizedStringResource("ios_in_intent_new_tab", defaultValue: "New tab"),
            systemImageName: "plus.square.on.square")
        AppShortcut(
            intent: NewPrivateTabIntent(),
            phrases: ["New private tab in \(.applicationName)", "Open a private tab in \(.applicationName)"],
            shortTitle: LocalizedStringResource("ios_in_intent_private_tab", defaultValue: "New private tab"),
            systemImageName: "eye.slash")
        AppShortcut(
            intent: ScanCodeIntent(),
            phrases: ["Scan a code with \(.applicationName)", "Scan a QR code in \(.applicationName)"],
            shortTitle: LocalizedStringResource("ios_in_intent_scan", defaultValue: "Scan a code"),
            systemImageName: "qrcode.viewfinder")
        AppShortcut(
            intent: VoiceSearchIntent(),
            phrases: ["Search by voice in \(.applicationName)", "Voice search in \(.applicationName)"],
            shortTitle: LocalizedStringResource("ios_in_intent_voice", defaultValue: "Search by voice"),
            systemImageName: "mic")
    }
}
