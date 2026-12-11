import AppIntents
import SwiftUI

/// What a widget opens. Each is a `sid://` link the app carries out: an empty search opens a tab with the address field ready
/// for typing, the others open a new tab, a new private tab, the code scanner or voice search. The words and symbols are
/// those of the App Shortcuts (`SID/Intents/SidIntents.swift`).
enum SidWidgetAction: String, AppEnum, CaseIterable {
    case search, newTab, privateTab, scan, voice

    static let typeDisplayRepresentation = TypeDisplayRepresentation(
        name: LocalizedStringResource("ios_widget_action", defaultValue: "Action"))

    static let caseDisplayRepresentations: [SidWidgetAction: DisplayRepresentation] = [
        .search: DisplayRepresentation(
            title: LocalizedStringResource("ios_widget_search", defaultValue: "Search"),
            image: .init(systemName: "magnifyingglass")),
        .newTab: DisplayRepresentation(
            title: LocalizedStringResource("ios_widget_new_tab", defaultValue: "New tab"),
            image: .init(systemName: "plus.square.on.square")),
        .privateTab: DisplayRepresentation(
            title: LocalizedStringResource("ios_widget_private_tab_long", defaultValue: "New private tab"),
            image: .init(systemName: "eye.slash")),
        .scan: DisplayRepresentation(
            title: LocalizedStringResource("ios_widget_scan_long", defaultValue: "Scan a code"),
            image: .init(systemName: "qrcode.viewfinder")),
        .voice: DisplayRepresentation(
            title: LocalizedStringResource("ios_widget_voice_long", defaultValue: "Search by voice"),
            image: .init(systemName: "mic")),
    ]

    var link: URL {
        switch self {
        case .search: URL(string: "sid://search?q=")!
        case .newTab: URL(string: "sid://new-tab")!
        case .privateTab: URL(string: "sid://new-private-tab")!
        case .scan: URL(string: "sid://scan")!
        case .voice: URL(string: "sid://voice")!
        }
    }

    var symbol: String {
        switch self {
        case .search: "magnifyingglass"
        case .newTab: "plus.square.on.square"
        case .privateTab: "eye.slash"
        case .scan: "qrcode.viewfinder"
        case .voice: "mic"
        }
    }

    /// The name under a button.
    var shortTitle: LocalizedStringResource {
        switch self {
        case .search: LocalizedStringResource("ios_widget_search", defaultValue: "Search")
        case .newTab: LocalizedStringResource("ios_widget_new_tab", defaultValue: "New tab")
        case .privateTab: LocalizedStringResource("ios_widget_private_tab", defaultValue: "Private")
        case .scan: LocalizedStringResource("ios_widget_scan", defaultValue: "Scan")
        case .voice: LocalizedStringResource("ios_widget_voice", defaultValue: "Voice")
        }
    }

    /// The name where there is room for it, and for VoiceOver.
    var longTitle: LocalizedStringResource {
        switch self {
        case .search: LocalizedStringResource("ios_widget_search_inline", defaultValue: "Search with Sid")
        case .newTab: LocalizedStringResource("ios_widget_new_tab", defaultValue: "New tab")
        case .privateTab: LocalizedStringResource("ios_widget_private_tab_long", defaultValue: "New private tab")
        case .scan: LocalizedStringResource("ios_widget_scan_long", defaultValue: "Scan a code")
        case .voice: LocalizedStringResource("ios_widget_voice_long", defaultValue: "Search by voice")
        }
    }
}

/// The choice behind a quick action widget (long-press the widget, Edit Widget).
struct SidActionChoice: WidgetConfigurationIntent {
    static let title = LocalizedStringResource("ios_widget_action_title", defaultValue: "Choose what to open")
    static let description = IntentDescription(
        LocalizedStringResource("ios_widget_action_desc", defaultValue: "Opens Sid to do the one thing you choose."))

    @Parameter(title: LocalizedStringResource("ios_widget_action", defaultValue: "Action"), default: .newTab)
    var action: SidWidgetAction
}
