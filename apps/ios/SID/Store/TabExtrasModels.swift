import SwiftUI

// What the tabs keep besides Rust's model: the shapes of what is saved (groups, one note per regular tab, the archive) and
// the person's choices (the Face ID lock of private tabs, closing tabs that rest). Private tabs appear in none of it.

/// The colours a group of tabs can have.
enum TabGroupColor: String, Codable, CaseIterable, Identifiable {
    case blue, red, orange, yellow, green, teal, purple, pink

    var id: String { rawValue }

    var color: Color {
        switch self {
        case .blue: return Color(hex: 0x3B82F6)
        case .red: return Color(hex: 0xEF4444)
        case .orange: return Color(hex: 0xF97316)
        case .yellow: return Color(hex: 0xEAB308)
        case .green: return Color(hex: 0x22C55E)
        case .teal: return Color(hex: 0x14B8A6)
        case .purple: return Color(hex: 0x8B5CF6)
        case .pink: return Color(hex: 0xEC4899)
        }
    }

    /// What VoiceOver calls the colour.
    var name: String { t("ios_tx_color_\(rawValue)") }
}

/// A named, coloured set of regular tabs.
struct TabGroup: Codable, Identifiable, Equatable {
    var id = UUID()
    var name: String
    var color: TabGroupColor
}

/// What is kept of one regular tab, in the place the tab has in the order: its address (which lets the note find the tab
/// again after a restart, because the model numbers restored tabs afresh), its group, and when it was last in front.
struct TabNote: Codable, Equatable {
    var address: String
    var group: UUID?
    var used: Date
}

/// A tab that was closed because it had not been used for as long as the person chose.
struct ArchivedTab: Codable, Identifiable, Equatable {
    var id = UUID()
    var address: String
    var title: String
    var closed: Date
}

/// The file `tab-extras.json`.
struct TabExtrasFile: Codable, Equatable {
    var groups: [TabGroup] = []
    var tabs: [TabNote] = []
    var archive: [ArchivedTab] = []
}

/// How long a tab may stay unused before it is closed for the person (and kept in the archive).
enum TabCloseAfter: String, CaseIterable {
    case never, day, week, month

    /// How long a tab may rest, in seconds; nil is for ever.
    var seconds: TimeInterval? {
        switch self {
        case .never: return nil
        case .day: return 86_400
        case .week: return 7 * 86_400
        case .month: return 30 * 86_400
        }
    }

    var label: String { t("ios_tx_close_\(rawValue)") }
}

/// The person's choices about the tabs, kept in the app's own defaults (the Android app keeps its own).
final class TabExtrasPrefs: ObservableObject {
    static let shared = TabExtrasPrefs()

    /// Private tabs are opened with Face ID, Touch ID or the passcode after the app has been left.
    @Published var lockPrivate: Bool {
        didSet { defaults.set(lockPrivate, forKey: Keys.lock) }
    }

    /// Tabs that were not in front for this long are closed when the app opens (those in a group stay).
    @Published var closeAfter: TabCloseAfter {
        didSet { defaults.set(closeAfter.rawValue, forKey: Keys.closeAfter) }
    }

    private let defaults = UserDefaults.standard

    private enum Keys {
        static let lock = "sid.tabs.lockPrivate"
        static let closeAfter = "sid.tabs.closeAfter"
    }

    private init() {
        lockPrivate = defaults.bool(forKey: Keys.lock)
        closeAfter = defaults.string(forKey: Keys.closeAfter).flatMap(TabCloseAfter.init(rawValue:)) ?? .never
    }
}
