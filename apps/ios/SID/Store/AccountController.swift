import BackgroundTasks
import Combine
import SwiftUI
import UIKit
import UserNotifications

@MainActor
final class AccountController: ObservableObject {
    enum AuthMode: String, CaseIterable, Sendable {
        case signIn, register, recover

        var title: String {
            switch self {
            case .signIn: t("ios_account_sign_in")
            case .register: t("ios_account_register")
            case .recover: t("ios_account_recover")
            }
        }
    }

    enum LibraryCollection: String, CaseIterable, Hashable, Sendable {
        case bookmarks, history, readingList

        var title: String {
            switch self {
            case .bookmarks: t("menu_bookmarks")
            case .history: t("menu_history")
            case .readingList: t("menu_reading_list")
            }
        }
    }

    @Published private(set) var view: MobileAccountView
    @Published private(set) var libraryCollections: Set<LibraryCollection>
    @Published private(set) var inbox: [MobileInboxTab] = []
    @Published private(set) var busy = false
    @Published private(set) var failure: String?
    @Published var recoveryKey: String?
    @Published var shareTabs: Bool
    @Published var notifications: Bool

    static var backgroundIdentifier: String {
        (Bundle.main.bundleIdentifier ?? "org.sid.browser") + ".account-refresh"
    }

    private let account: MobileAccount
    private var timer: Task<Void, Never>?
    private var loaded = false
    private var refreshing = false
    private var lastNotification: Date?
    private var announced: Set<String> = []

    init(sync: MobileSync) {
        let device = UIDevice.current.userInterfaceIdiom == .pad ? "Sid (iPad)" : "Sid (iPhone)"
        account = MobileAccount(transport: AccountHTTP(), secrets: AccountKeychain(), deviceName: device, platform: "ios")
        sync.setAccount(account: account)
        view = account.view()
        shareTabs = UserDefaults.standard.bool(forKey: "sid.account.syncTabs")
        libraryCollections = Set(
            (UserDefaults.standard.stringArray(forKey: "sid.account.syncLibrary") ?? [])
                .compactMap(LibraryCollection.init(rawValue:))
        )
        notifications = UserDefaults.standard.bool(forKey: "sid.account.notifications")
    }

    func start(
        library: MobileLibrary,
        tabs: @escaping @MainActor () -> [MobileOpenTab]?,
        libraryChanged: @escaping @MainActor () -> Void
    ) {
        guard syncEnabled() else { return }
        timer?.cancel()
        timer = Task { [weak self] in
            while !Task.isCancelled {
                if let self, let openTabs = tabs() {
                    await self.resume()
                    await self.refresh(tabs: openTabs)
                    if await self.refreshLibrary(library) { libraryChanged() }
                }
                try? await Task.sleep(for: .seconds(30))
            }
        }
    }

    func stop() {
        timer?.cancel()
        timer = nil
        scheduleBackground()
    }

    func resume() async {
        guard !loaded, syncEnabled() else { return }
        let account = self.account
        let resumed: Void? = await Task.detached { try? account.resume() }.value
        loaded = resumed != nil
        view = account.view()
    }

    func authenticate(mode: AuthMode, server: String, email: String, password: String, recovery: String) async {
        guard !busy else { return }
        busy = true
        defer { busy = false }
        failure = nil
        await resume()
        let account = self.account
        do {
            let key = try await Task.detached {
                switch mode {
                case .signIn:
                    try account.signIn(server: server, email: email, password: password)
                    return nil as String?
                case .register:
                    return try account.register(server: server, email: email, password: password)
                case .recover:
                    try account.recover(server: server, email: email, recoveryKey: recovery, password: password)
                    return nil as String?
                }
            }.value
            shareTabs = false
            libraryCollections = []
            UserDefaults.standard.removeObject(forKey: "sid.account.syncLibrary")
            UserDefaults.standard.set(false, forKey: "sid.account.syncTabs")
            recoveryKey = key
            view = account.view()
            await refresh(tabs: [], inboxOnly: true)
        } catch {
            failure = Self.message(error)
        }
    }

    func signOut() async {
        guard !busy else { return }
        busy = true
        defer { busy = false }
        let account = self.account
        do {
            try await Task.detached { try account.signOut() }.value
            inbox = []
            announced.removeAll()
            recoveryKey = nil
            view = account.view()
        } catch {
            failure = Self.message(error)
            view = account.view()
        }
    }

    func refresh(tabs: [MobileOpenTab], inboxOnly: Bool = false, reportError: Bool = false) async {
        guard !refreshing, view.email != nil else { return }
        refreshing = true
        defer { refreshing = false }
        let account = self.account
        let shouldShare = shareTabs && !inboxOnly
        do {
            let incoming = try await Task.detached {
                try account.refresh(tabs: tabs, shareTabs: shouldShare)
            }.value
            if !Task.isCancelled {
                inbox = incoming
                if notifications { await announce(incoming) }
                if reportError { failure = nil }
            }
        } catch {
            if reportError { failure = Self.message(error) }
        }
        view = account.view()
    }

    func setLibraryCollection(_ collection: LibraryCollection, enabled: Bool, library: MobileLibrary) async -> Bool {
        if enabled {
            libraryCollections.insert(collection)
        } else {
            libraryCollections.remove(collection)
        }
        UserDefaults.standard.set(libraryCollections.map(\.rawValue), forKey: "sid.account.syncLibrary")
        return enabled ? await refreshLibrary(library, reportError: true) : false
    }

    func refreshLibrary(_ library: MobileLibrary, reportError: Bool = false) async -> Bool {
        guard view.email != nil, !libraryCollections.isEmpty else { return false }
        let choices = MobileLibrarySyncChoices(
            bookmarks: libraryCollections.contains(.bookmarks),
            history: libraryCollections.contains(.history),
            readingList: libraryCollections.contains(.readingList)
        )
        let account = self.account
        do {
            return try await Task.detached {
                try account.refreshLibrary(library: library, choices: choices)
            }.value
        } catch {
            if reportError { failure = Self.message(error) }
            view = account.view()
            return false
        }
    }

    func setShareTabs(_ enabled: Bool, tabs: [MobileOpenTab]) async {
        shareTabs = enabled
        UserDefaults.standard.set(enabled, forKey: "sid.account.syncTabs")
        if enabled {
            await refresh(tabs: tabs, reportError: true)
        } else {
            let account = self.account
            do {
                try await Task.detached { try account.clearSharedTabs() }.value
                failure = nil
            } catch {
                failure = Self.message(error)
            }
        }
    }

    func setNotifications(_ enabled: Bool) async {
        notifications = enabled
        if enabled {
            notifications = (try? await UNUserNotificationCenter.current().requestAuthorization(options: [.alert, .sound])) == true
        }
        UserDefaults.standard.set(notifications, forKey: "sid.account.notifications")
    }

    func acknowledge(_ id: String) async {
        let account = self.account
        do {
            try await Task.detached { try account.acknowledge(id: id) }.value
            inbox.removeAll { $0.id == id }
        } catch {
            failure = Self.message(error)
        }
    }

    func backgroundRefresh(library: MobileLibrary) async -> Bool {
        await resume()
        await refresh(tabs: [], inboxOnly: true)
        let changed = await refreshLibrary(library)
        scheduleBackground()
        return changed
    }

    private func scheduleBackground() {
        guard view.email != nil else { return }
        let task = BGAppRefreshTaskRequest(identifier: Self.backgroundIdentifier)
        task.earliestBeginDate = .now.addingTimeInterval(15 * 60)
        try? BGTaskScheduler.shared.submit(task)
    }

    private func announce(_ tabs: [MobileInboxTab]) async {
        guard lastNotification.map({ Date.now.timeIntervalSince($0) >= 60 }) ?? true,
              let latest = tabs.first(where: { !announced.contains($0.id) }) else { return }
        announced.insert(latest.id)
        lastNotification = .now
        let content = UNMutableNotificationContent()
        content.title = t("ios_account_received")
        content.body = displayHost(address: latest.address)
        try? await UNUserNotificationCenter.current().add(
            UNNotificationRequest(identifier: "sid.account." + latest.id, content: content, trigger: nil)
        )
    }

    private static func message(_ error: Error) -> String {
        switch error as? SyncError {
        case .some(.Unavailable): t("sync_send_error_unavailable")
        case .some(.NotSignedIn): t("sync_send_error_not_signed_in")
        default: t("ios_account_failed")
        }
    }
}
