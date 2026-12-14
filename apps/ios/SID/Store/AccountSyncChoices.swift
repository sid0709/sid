import Foundation

/// What this device syncs with the Sid account, as Chrome's "Manage what you sync" has it: everything (every kind, and
/// the kinds a later version adds), or the kinds the person picked. Picking starts with every kind on, as Chrome's
/// "Customize sync" does. A sign-in syncs nothing until the person answers "Turn on sync?" (`AccountController.askSync`).
/// Kept in the app's defaults; the Mac keeps the same choice in its profile (`AccountPreferences.sync_everything`).
@MainActor
final class AccountSyncChoices: ObservableObject {
    /// The kinds this device can sync, in Chrome's order. Payment cards are never synced.
    enum Item: String, CaseIterable, Hashable, Sendable {
        case bookmarks, history, readingList, openTabs, passwords, addresses

        var title: String {
            switch self {
            case .bookmarks: t("ios_sync_bookmarks")
            case .history: t("ios_sync_history")
            case .readingList: t("ios_sync_reading_list")
            case .openTabs: t("ios_sync_open_tabs")
            case .passwords: t("ios_sync_passwords")
            case .addresses: t("ios_sync_addresses")
            }
        }

        /// Passwords and addresses live in the vault, which needs a passcode on the device.
        var inVault: Bool { self == .passwords || self == .addresses }
    }

    @Published private(set) var everything: Bool
    @Published private(set) var chosen: Set<Item>

    private let defaults: UserDefaults

    private enum Keys {
        static let everything = "sid.account.syncEverything"
        static let chosen = "sid.account.syncChosen"
        /// Before 1.46: the open tabs switch, and the library's switches by the same raw values.
        static let tabs = "sid.account.syncTabs"
        static let library = "sid.account.syncLibrary"
    }

    init(defaults: UserDefaults = .standard) {
        self.defaults = defaults
        everything = defaults.bool(forKey: Keys.everything)
        if let saved = defaults.stringArray(forKey: Keys.chosen) {
            chosen = Set(saved.compactMap(Item.init(rawValue:)))
        } else {
            var carried = Set((defaults.stringArray(forKey: Keys.library) ?? []).compactMap(Item.init(rawValue:)))
            if defaults.bool(forKey: Keys.tabs) { carried.insert(.openTabs) }
            chosen = carried
        }
    }

    func syncs(_ item: Item) -> Bool { everything || chosen.contains(item) }

    var syncsAnything: Bool { everything || !chosen.isEmpty }

    /// "Yes, I'm in" and "Sync everything" turned on (true), or turned off to customize (false): either way every
    /// switch starts on.
    func chooseEverything(_ on: Bool) {
        everything = on
        chosen = Set(Item.allCases)
        save()
    }

    /// One switch of a customized sync. Ignored while everything is synced: its switches stay on.
    func set(_ item: Item, _ on: Bool) {
        guard !everything else { return }
        if on { chosen.insert(item) } else { chosen.remove(item) }
        save()
    }

    /// Nothing synced: a new sign-in before its answer, and "No thanks".
    func clear() {
        everything = false
        chosen = []
        save()
    }

    private func save() {
        defaults.set(everything, forKey: Keys.everything)
        defaults.set(chosen.map(\.rawValue).sorted(), forKey: Keys.chosen)
        defaults.removeObject(forKey: Keys.tabs)
        defaults.removeObject(forKey: Keys.library)
    }
}
