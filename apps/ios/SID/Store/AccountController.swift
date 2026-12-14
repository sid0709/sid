import BackgroundTasks
import Combine
import SwiftUI
import UIKit
import UserNotifications

@MainActor
final class AccountController: ObservableObject {
    @Published private(set) var view: MobileAccountView
    @Published private(set) var inbox: [MobileInboxTab] = []
    @Published private(set) var busy = false
    @Published private(set) var failure: String?
    @Published var recoveryKey: String?
    /// A word for the signed-out page, after the account was deleted.
    @Published var notice: String?
    @Published var notifications: Bool
    /// "Turn on sync?" waits for the person's answer after a sign-in (`AccountPrompts`).
    @Published private(set) var askSync = false
    /// What this device syncs: everything, or the kinds chosen in Settings.
    let choices = AccountSyncChoices()
    /// Signing in with Google, and what this device answers for the account (other devices' requests, deletions).
    let google: AccountGoogle
    let approvals: AccountApprovals

    /// The account server the form offers until one is typed: the build's `SID_SERVER_URL` (Common.xcconfig, the hosted
    /// server the Mac's release offers too), or nothing.
    static var defaultServer: String {
        (Bundle.main.object(forInfoDictionaryKey: "SIDServerURL") as? String)?
            .trimmingCharacters(in: .whitespaces) ?? ""
    }

    static var backgroundIdentifier: String {
        (Bundle.main.bundleIdentifier ?? "org.sid.browser") + ".account-refresh"
    }

    private let http: AccountHTTP
    private let account: MobileAccount
    private var eventTask: Task<Void, Never>?
    private var eventGeneration = 0
    private var foreground: Foreground?
    private var timer: Task<Void, Never>?
    private var loaded = false
    private var refreshing = false
    private var lastNotification: Date?
    /// The received tabs already announced, kept across launches (a push can wake a new process for the same inbox).
    private var announced = Set(UserDefaults.standard.stringArray(forKey: AccountController.announcedKey) ?? [])
    private var observers: [NSObjectProtocol] = []
    /// A new account's recovery key, shown once "Turn on sync?" is answered.
    private var keyAfterAnswer: String?

    private struct Foreground {
        let library: MobileLibrary
        let vault: Vault
        let tabs: @MainActor () -> [MobileOpenTab]?
        let libraryChanged: @MainActor () -> Void
    }

    init(sync: MobileSync) {
        let device = UIDevice.current.userInterfaceIdiom == .pad ? "Sid (iPad)" : "Sid (iPhone)"
        http = AccountHTTP()
        account = MobileAccount(transport: http, secrets: AccountKeychain(), deviceName: device, platform: "ios")
        sync.setAccount(account: account)
        google = AccountGoogle(account: account)
        approvals = AccountApprovals(account: account)
        view = account.view()
        notifications = UserDefaults.standard.bool(forKey: "sid.account.notifications")
        AccountPush.shared.attach(self)
        observeNotificationTaps()
        google.onSignedIn = { [weak self] key in await self?.signedIn(recoveryKey: key) }
        approvals.onDeleted = { [weak self] in self?.left(notice: t("ios_account_deleted")) }
    }

    func start(
        library: MobileLibrary,
        vault: Vault,
        tabs: @escaping @MainActor () -> [MobileOpenTab]?,
        libraryChanged: @escaping @MainActor () -> Void
    ) {
        guard syncEnabled() else { return }
        pauseForeground()
        foreground = Foreground(library: library, vault: vault, tabs: tabs, libraryChanged: libraryChanged)
        timer = Task { [weak self] in
            while !Task.isCancelled {
                if let self, self.foreground?.tabs() != nil {
                    await self.resume()
                    await self.foregroundRefresh()
                    self.startEventsIfSignedIn()
                    if self.view.email != nil { await self.approvals.check() }
                }
                try? await Task.sleep(for: .seconds(30))
            }
        }
    }

    func pauseForeground() {
        timer?.cancel()
        timer = nil
        stopEvents()
        foreground = nil
    }

    func stop() {
        pauseForeground()
        scheduleBackground()
    }

    private func stopEvents() {
        eventGeneration += 1
        eventTask?.cancel()
        eventTask = nil
    }

    private func startEventsIfSignedIn() {
        guard eventTask == nil, foreground?.tabs() != nil, view.email != nil else { return }
        eventGeneration += 1
        let generation = eventGeneration
        eventTask = Task { [weak self] in
            defer {
                if let self, self.eventGeneration == generation { self.eventTask = nil }
            }
            var delay = 2
            var refreshToken = false
            while !Task.isCancelled {
                guard let self, self.foreground?.tabs() != nil, self.view.email != nil else { return }
                let now = Date.now
                let account = self.account
                let refresh = refreshToken
                do {
                    let request = try await Task.detached { try account.eventRequest(refresh: refresh) }.value
                    try Task.checkCancellation()
                    guard self.foreground?.tabs() != nil else { return }
                    try await self.http.events(request) { [weak self] kind in
                        // The account's own events ask this device something; the others are data to fetch.
                        if kind == .account { await self?.approvals.check() } else { await self?.foregroundRefresh() }
                    }
                    refreshToken = false
                } catch AccountHTTP.EventError.authorization {
                    refreshToken = !refresh
                } catch SyncError.NotSignedIn {
                    self.view = account.view()
                    return
                } catch {
                    refreshToken = false
                }
                if Date.now.timeIntervalSince(now) >= 20 { delay = 2 }
                try? await Task.sleep(for: .seconds(delay))
                delay = min(delay * 2, 60)
            }
        }
    }

    private func foregroundRefresh() async {
        guard !Task.isCancelled, let foreground, let tabs = foreground.tabs() else { return }
        await refresh(tabs: tabs)
        guard !Task.isCancelled, foreground.tabs() != nil else { return }
        if await refreshLibrary(foreground.library) { foreground.libraryChanged() }
        await refreshVault()
    }

    func resume() async {
        guard !loaded, syncEnabled() else { return }
        let account = self.account
        let resumed: Void? = await Task.detached { try? account.resume() }.value
        loaded = resumed != nil
        view = account.view()
        if loaded { updatePush() }
    }

    func authenticate(
        mode: AuthMode, server: String, email: String, password: String, recovery: String, invite: String = ""
    ) async {
        guard !busy else { return }
        busy = true
        defer { busy = false }
        failure = nil
        notice = nil
        await resume()
        let account = self.account
        do {
            let key = try await Task.detached {
                switch mode {
                case .signIn:
                    try account.signIn(server: server, email: email, password: password)
                    return nil as String?
                case .register:
                    return try account.registerWithInvite(server: server, email: email, password: password, invite: invite)
                case .recover:
                    try account.recover(server: server, email: email, recoveryKey: recovery, password: password)
                    return nil as String?
                }
            }.value
            await signedIn(recoveryKey: key)
        } catch {
            failure = Self.message(error)
        }
    }

    /// This device holds the account now (a password, a Google sign-in, another device's yes or the recovery key).
    func signedIn(recoveryKey key: String?) async {
        choices.clear()
        keyAfterAnswer = key
        askSync = true
        failure = nil
        notice = nil
        loaded = true
        view = account.view()
        startEventsIfSignedIn()
        updatePush()
        await refresh(tabs: [], inboxOnly: true)
        await approvals.check()
    }

    func signOut() async {
        guard !busy else { return }
        busy = true
        defer { busy = false }
        let account = self.account
        stopEvents()
        do {
            try await Task.detached { try account.signOut() }.value
            inbox = []
            remember(announced: [])
            recoveryKey = nil
            askSync = false
            keyAfterAnswer = nil
            view = account.view()
            // The server forgot the device, and its push token with it.
            UserDefaults.standard.removeObject(forKey: Self.pushSentKey)
        } catch {
            failure = Self.message(error)
            view = account.view()
            startEventsIfSignedIn()
        }
    }

    /// Deletes the account and everything its server holds, after the password (Apple asks that an account made in the
    /// app can be deleted in it). This device is signed out; what is on it stays. False when it was not deleted.
    func deleteAccount(password: String) async -> Bool {
        guard !busy else { return false }
        busy = true
        defer { busy = false }
        failure = nil
        stopEvents()
        let account = self.account
        do {
            try await Task.detached { try account.deleteAccount(password: password) }.value
            left(notice: t("ios_account_deleted"))
            return true
        } catch {
            failure = Self.message(error)
            view = account.view()
            startEventsIfSignedIn()
            return false
        }
    }

    /// The account is gone from this device (deleted here or from a confirmation): what was shown of it goes.
    func left(notice: String?) {
        stopEvents()
        inbox = []
        remember(announced: [])
        recoveryKey = nil
        askSync = false
        keyAfterAnswer = nil
        UserDefaults.standard.removeObject(forKey: Self.pushSentKey)
        approvals.reset()
        view = account.view()
        self.notice = notice
    }

    func refresh(tabs: [MobileOpenTab], inboxOnly: Bool = false, reportError: Bool = false) async {
        guard !refreshing, view.email != nil else { return }
        refreshing = true
        defer { refreshing = false }
        let account = self.account
        let shouldShare = choices.syncs(.openTabs) && !inboxOnly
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

    /// The answer to "Turn on sync?": Chrome's "Yes, I'm in" syncs everything now, "No thanks" nothing yet (the switches
    /// stay in Settings). A new account's recovery key comes next.
    func answerSync(_ yes: Bool) async {
        askSync = false
        recoveryKey = keyAfterAnswer
        keyAfterAnswer = nil
        guard yes else { return }
        choices.chooseEverything(true)
        await foregroundRefresh()
    }

    /// One switch of "Manage what you sync", or "Sync everything" itself when `item` is nil. What it turned on syncs
    /// now; open tabs it turned off leave the account. True when the library changed.
    func setSync(_ item: AccountSyncChoices.Item?, on: Bool, tabs: [MobileOpenTab], library: MobileLibrary) async -> Bool {
        let shared = choices.syncs(.openTabs)
        if let item { choices.set(item, on) } else { choices.chooseEverything(on) }
        if shared, !choices.syncs(.openTabs) {
            let account = self.account
            do {
                try await Task.detached { try account.clearSharedTabs() }.value
                failure = nil
            } catch {
                failure = Self.message(error)
            }
        }
        await refresh(tabs: tabs, reportError: true)
        await refreshVault(reportError: true)
        return await refreshLibrary(library, reportError: true)
    }

    func refreshLibrary(_ library: MobileLibrary, reportError: Bool = false) async -> Bool {
        let choices = MobileLibrarySyncChoices(
            bookmarks: self.choices.syncs(.bookmarks),
            history: self.choices.syncs(.history),
            readingList: self.choices.syncs(.readingList)
        )
        guard view.email != nil, choices.bookmarks || choices.history || choices.readingList else { return false }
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

    /// The vault's passwords and addresses, when they are synced and the vault can be read whole: in the foreground, on
    /// an unlocked device with a passcode. A vault read in part is never synced (what is missing would go everywhere).
    func refreshVault(reportError: Bool = false) async {
        let wanted = MobileVaultSyncChoices(passwords: choices.syncs(.passwords), addresses: choices.syncs(.addresses))
        guard view.email != nil, wanted.passwords || wanted.addresses, let foreground,
              let snapshot = foreground.vault.syncSnapshot() else { return }
        let account = self.account
        let library = foreground.library
        let wire = snapshot.wire
        do {
            let edits = try await Task.detached {
                try account.refreshVault(library: library, snapshot: wire, choices: wanted)
            }.value
            foreground.vault.applySync(edits, snapshot: snapshot)
        } catch {
            if reportError { failure = Self.message(error) }
            view = account.view()
        }
    }

    func setNotifications(_ enabled: Bool) async {
        notifications = enabled
        if enabled {
            notifications = (try? await UNUserNotificationCenter.current().requestAuthorization(options: [.alert, .sound])) == true
        }
        UserDefaults.standard.set(notifications, forKey: "sid.account.notifications")
        updatePush()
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
        remember(announced: announced.union([latest.id]).intersection(tabs.map(\.id) + [latest.id]))
        lastNotification = .now
        let content = UNMutableNotificationContent()
        content.title = t("ios_push_title")
        let host = displayHost(address: latest.address)
        content.body = latest.title.isEmpty ? host : latest.title + "\n" + host
        content.threadIdentifier = "sid.account"
        content.userInfo = [Self.tabIdKey: latest.id, Self.tabAddressKey: latest.address]
        try? await UNUserNotificationCenter.current().add(
            UNNotificationRequest(identifier: "sid.account." + latest.id, content: content, trigger: nil)
        )
        await AccountPush.removePlainNotifications()
    }

    private func remember(announced ids: Set<String>) {
        announced = ids
        UserDefaults.standard.set(Array(ids.prefix(200)), forKey: Self.announcedKey)
    }

    // MARK: push for sent tabs (AccountPush)

    private static let announcedKey = "sid.account.announced"
    /// The server, account and token last handed over, so that a launch does not hand the same again.
    private static let pushSentKey = "sid.account.pushSent"
    nonisolated static let tabIdKey = "sid.account.id"
    nonisolated static let tabAddressKey = "sid.account.address"

    /// This device gets pushes: a build that may, signed in, and received tabs announced.
    private var wantsPush: Bool { SidCapabilities.push && notifications && view.email != nil }

    /// Asks for a token, or takes it back from the server, as `wantsPush` says. At each start and whenever the person
    /// signs in or turns the switch.
    func updatePush() {
        if wantsPush {
            if AccountPush.shared.token != nil { pushTokenArrived() }
            AccountPush.shared.register()
        } else if view.email != nil, UserDefaults.standard.string(forKey: Self.pushSentKey) != nil {
            let account = self.account
            Task {
                let cleared: Void? = try? await Task.detached { try account.clearPushToken() }.value
                if cleared != nil { UserDefaults.standard.removeObject(forKey: Self.pushSentKey) }
            }
        }
    }

    func pushTokenArrived() {
        guard wantsPush, let token = AccountPush.shared.token, let email = view.email else { return }
        let sent = [view.server ?? "", email, token].joined(separator: "|")
        guard UserDefaults.standard.string(forKey: Self.pushSentKey) != sent else { return }
        let account = self.account
        Task {
            let done: Void? = try? await Task.detached { try account.setPushToken(provider: "apns", token: token) }.value
            if done != nil { UserDefaults.standard.set(sent, forKey: Self.pushSentKey) }
        }
    }

    /// A push woke the app: the inbox is read, and what came is announced by name (`refresh` does, with the switch on).
    func pushWake() async -> Bool {
        await resume()
        let before = Set(inbox.map(\.id))
        await refresh(tabs: [], inboxOnly: true)
        return inbox.contains { !before.contains($0.id) }
    }

    /// A tap on a notification: a named tab opens and is acknowledged; the server's plain one opens the newest tab.
    private func observeNotificationTaps() {
        let center = NotificationCenter.default
        observers = [
            center.addObserver(forName: Self.tabOpened, object: nil, queue: .main) { [weak self] note in
                guard let id = note.object as? String else { return }
                Task { @MainActor in await self?.acknowledge(id) }
            },
            center.addObserver(forName: Self.plainPushOpened, object: nil, queue: .main) { [weak self] _ in
                Task { @MainActor in await self?.openNewest() }
            },
        ]
    }

    nonisolated static let tabOpened = Notification.Name("sid.account.tabOpened")
    nonisolated static let plainPushOpened = Notification.Name("sid.account.plainPushOpened")

    private func openNewest() async {
        await resume()
        await refresh(tabs: [], inboxOnly: true)
        await AccountPush.removePlainNotifications()
        guard let newest = inbox.first else { return }
        IntentRouter.shared.send(host: "open", query: ["url": newest.address])
        await acknowledge(newest.id)
    }

    private static func message(_ error: Error) -> String {
        switch error as? SyncError {
        case .some(.Unavailable): t("sync_send_error_unavailable")
        case .some(.NotSignedIn): t("sync_send_error_not_signed_in")
        case let .some(.Failed(reason)) where reason == "RegistrationClosed": t("ios_account_closed")
        default: t("ios_account_failed")
        }
    }
}
