import SwiftUI

@main
struct SIDApp: App {
    @StateObject private var store = BrowserStore()
    @Environment(\.scenePhase) private var phase

    var body: some Scene {
        WindowGroup {
            BrowserView()
                .environmentObject(store)
                .preferredColorScheme(store.preferredScheme)
                .onOpenURL { store.handleIncoming($0) }
                .onContinueUserActivity(NSUserActivityTypeBrowsingWeb) { store.handleActivity($0) }
        }
        .commands { BrowserCommands(store: store) }
        .backgroundTask(.appRefresh(AccountController.backgroundIdentifier)) {
            await store.refreshAccountInBackground()
        }
        .onChange(of: phase, initial: true) { _, new in
            switch new {
            case .active: store.sceneBecameActive()
            case .background: store.sceneLeftForeground()
            default: break
            }
        }
    }
}

/// The menu of an iPad with a keyboard (and the shortcuts a Mac-like keyboard expects).
struct BrowserCommands: Commands {
    @ObservedObject var store: BrowserStore

    var body: some Commands {
        CommandGroup(replacing: .newItem) {
            Button(t("common_new_tab")) { store.openTab("", inPrivate: false) }
                .keyboardShortcut("t")
            Button(t("common_new_private_tab")) { store.openTab("", inPrivate: true) }
                .keyboardShortcut("n", modifiers: [.command, .shift])
            Button(t("common_close")) {
                if let id = store.state.active?.id { store.closeTab(id) }
            }
            .keyboardShortcut("w")
        }
        CommandGroup(after: .toolbar) {
            Button(t("address_edit")) { store.requestAddressFocus() }
                .keyboardShortcut("l")
            Button(t("browser_reload")) { store.reloadOrStop() }
                .keyboardShortcut("r")
            Button(t("browser_back")) { store.goBack() }
                .keyboardShortcut("[")
            Button(t("browser_forward")) { store.goForward() }
                .keyboardShortcut("]")
            Button(t("menu_find")) { store.openFind() }
                .keyboardShortcut("f")
            Button(t("menu_bookmarks")) { store.overlay = .bookmarks }
                .keyboardShortcut("b", modifiers: [.command, .option])
            Button(t("menu_history")) { store.overlay = .history }
                .keyboardShortcut("y")
        }
    }
}
