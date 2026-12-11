import SwiftUI
import WebKit

/// One suggestion of the fill bar: what is shown of a saved item and its id. The item itself is read from the Keychain when
/// the person taps, after Face ID.
struct FillChip: Identifiable, Equatable {
    let id: UUID
    let title: String
    let subtitle: String
}

/// What the fill bar offers while a field the vault can fill has the focus on a page.
struct FillOffer: Equatable {
    let tabID: UInt64
    let kind: VaultKind
    let chips: [FillChip]
}

/// The question about a password that was just sent: save it, or replace the one that is saved.
struct SaveAsk: Identifiable, Equatable {
    let id = UUID()
    let tabID: UInt64
    let host: String
    let username: String
    let password: String
    /// The saved password this one would replace; nil for a new one.
    let replacing: UUID?
}

/// Saved passwords, addresses and cards, kept in the Keychain and opened with Face ID. The store owns one
/// (`BrowserStore.vault`). `Vault+Fill` offers them on forms, `Vault+Save` asks about new passwords, `Vault+Records` is what
/// Settings lists and edits.
@MainActor
final class Vault: ObservableObject {
    unowned let store: BrowserStore
    let prefs = VaultPrefs.shared

    /// The bar over the page while a field of a form that can be filled has the focus.
    @Published var offer: FillOffer?
    /// The question about a password that was just sent, while it is up.
    @Published var saveAsk: SaveAsk?
    /// Counts up when a record is saved or removed, so the lists that show them read the Keychain again.
    @Published var revision = 0

    /// A password that was sent and is not asked about yet: the page must not show its sign-in form again first.
    var pending: SaveAsk?
    private var unlockedUntil = Date.distantPast

    init(store: BrowserStore) {
        self.store = store
    }

    /// Whether the device can keep a secret at all: it has a passcode. Without one nothing is saved and nothing is filled.
    var available: Bool { Biometrics.canAsk }

    /// True when the person proved who they are in the last minute, or does so now with Face ID, Touch ID or the passcode.
    func authorize(_ reason: String) async -> Bool {
        if unlockedUntil > Date() { return true }
        guard await Biometrics.confirm(reason: reason) else { return false }
        unlockedUntil = Date().addingTimeInterval(60)
        return true
    }

    /// The app leaves the screen: the next look at a secret asks again, and what was offered goes.
    func lock() {
        unlockedUntil = .distantPast
        offer = nil
        pending = nil
    }

    /// The tab in front changed: what was offered for another one goes.
    func tabChanged(to id: UInt64?) {
        if let offer, offer.tabID != id { self.offer = nil }
    }

    /// A page script posted to one of this feature's channels. True when it was one of them.
    func receive(_ message: WKScriptMessage, from page: PageController) -> Bool {
        guard message.name == AutofillScripts.channel else { return false }
        guard let body = message.body as? [String: Any], let type = body["t"] as? String else { return true }
        // Only a page that came over an encrypted connection is asked about or filled, and its site is the one the web view
        // says it is from, never what the script claims.
        let origin = message.frameInfo.securityOrigin
        guard origin.protocol == "https" else { return true }
        let host = VaultHost.key(origin.host)
        switch type {
        case "focus":
            focused(kind: body["kind"] as? String ?? "", host: host, page: page)
        case "blur":
            if offer?.tabID == page.tabID { offer = nil }
        case "submit":
            submitted(user: body["user"] as? String ?? "", password: body["pass"] as? String ?? "", host: host, page: page)
        case "stay":
            signInStayed(tabID: page.tabID)
        default:
            break
        }
        return true
    }
}
