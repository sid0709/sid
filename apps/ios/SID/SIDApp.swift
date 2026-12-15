import SwiftUI

@main
struct SIDApp: App {
    @UIApplicationDelegateAdaptor(SidAppDelegate.self) private var appDelegate
    @StateObject private var store = BrowserStore()
    @Environment(\.scenePhase) private var phase

    init() {
        // Before launching ends, so that a tap on a notification that started the app reaches it.
        WatchNotifications.shared.install()
    }

    /// `-sidAgentDemo <key>` on the command line opens one screen of the agent design demo instead of the browser:
    /// `xcrun simctl launch booted org.sid.browser -sidAgentDemo ms-choose`.
    private static let agentDemoKey: String? = {
        let args = ProcessInfo.processInfo.arguments
        guard let i = args.firstIndex(of: "-sidAgentDemo"), i + 1 < args.count else { return nil }
        return args[i + 1]
    }()

    var body: some Scene {
        WindowGroup {
            if let key = Self.agentDemoKey {
                AgentDemoView(scene: AgScene.of(key), onClose: {})
            } else {
                SidThemeRoot { BrowserView() }
                    .environmentObject(store)
                    .modifier(PageHandoff(store: store))
                    .onOpenURL { store.handleIncoming($0) }
                    .onContinueUserActivity(NSUserActivityTypeBrowsingWeb) { store.handleActivity($0) }
                    .onAppear { let store = store; IntentRouter.shared.attach { store.handleIncoming($0) } }
            }
        }
        .commands { BrowserCommands(store: store) }
        .backgroundTask(.appRefresh(AccountController.backgroundIdentifier)) {
            await store.refreshAccountInBackground()
        }
        .backgroundTask(.appRefresh(PageWatch.backgroundIdentifier)) {
            await store.checkWatchedPagesInBackground()
        }
        .onChange(of: phase, initial: true) { _, new in
            switch new {
            case .active:
                store.sceneBecameActive()
                store.watch.sceneBecameActive()
            case .background:
                store.sceneLeftForeground()
                store.watch.sceneLeftForeground()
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
