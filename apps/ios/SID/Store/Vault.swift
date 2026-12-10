import SwiftUI
import WebKit

/// Saved passwords, addresses and cards, kept in the Keychain and opened with Face ID. The store owns one (`BrowserStore.vault`).
@MainActor
final class Vault: ObservableObject {
    unowned let store: BrowserStore

    init(store: BrowserStore) {
        self.store = store
    }

    /// A page script posted to one of this feature's channels. True when it was one of them.
    func receive(_ message: WKScriptMessage, from page: PageController) -> Bool {
        false
    }
}

/// The scripts that find sign-in and address forms (`ScriptRegistry` installs them on every web view).
enum AutofillScripts {
    static var all: [PageScript] { [] }
}

/// The groups of Settings the vault adds (passwords, addresses, cards).
struct VaultSettingsGroup: View {
    var body: some View {
        EmptyView()
    }
}

/// What the vault draws over the page, between the bars: the offer to save a password, the bar that fills a form.
struct VaultLayer: View {
    var body: some View {
        EmptyView()
    }
}
