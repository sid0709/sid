import SwiftUI

/// The pages of Settings, in the order they are listed.
enum SettingsSection: CaseIterable, Hashable {
    case account, search, appearance, privacy, shields, permissions, defaultBrowser, about

    var title: String {
        switch self {
        case .account: return t("ios_account_title")
        case .search: return t("settings_section_search")
        case .appearance: return t("settings_section_appearance")
        case .privacy: return t("settings_section_privacy")
        case .shields: return t("settings_section_shields")
        case .permissions: return t("settings_section_permissions")
        case .defaultBrowser: return t("settings_section_default_browser")
        case .about: return t("settings_section_about")
        }
    }

    var systemImage: String {
        switch self {
        case .account: return "person.crop.circle"
        case .search: return "magnifyingglass"
        case .appearance: return "textformat.size"
        case .privacy: return "lock.shield"
        case .shields: return "shield.lefthalf.filled"
        case .permissions: return "hand.raised"
        case .defaultBrowser: return "globe"
        case .about: return "info.circle"
        }
    }
}

/// Where a push in Settings goes: a page of the list, or the page that clears browsing data.
enum SettingsDestination: Hashable {
    case section(SettingsSection)
    case clearData
}

/// Settings: a list of pages, each with a line saying how it is set now. `onOpen` is for pages that open a web
/// address; Settings has none today, but the presenter passes it as it does to the other screens.
struct SettingsScreen: View {
    let onOpen: (String) -> Void
    @EnvironmentObject private var store: BrowserStore
    @Environment(\.dismiss) private var dismiss
    private let engines = searchEngines()

    var body: some View {
        NavigationStack {
            List {
                ForEach(SettingsSection.allCases.filter { $0 != .account || (syncEnabled() && !store.state.privateMode) }, id: \.self) { section in
                    NavigationLink(value: SettingsDestination.section(section)) {
                        SettingsSummaryRow(
                            title: section.title,
                            summary: summary(of: section),
                            systemImage: section.systemImage
                        )
                    }
                }
            }
            .navigationTitle(t("settings_title"))
            .navigationBarTitleDisplayMode(.inline)
            .toolbar {
                ToolbarItem(placement: .confirmationAction) {
                    Button(t("common_done")) { dismiss() }
                }
            }
            .navigationDestination(for: SettingsDestination.self) { destination in
                switch destination {
                case .section(let section):
                    SettingsPage(section: section, onOpen: onOpen)
                case .clearData:
                    ClearDataPage()
                }
            }
        }
    }

    /// How the page is set now, in one line.
    private func summary(of section: SettingsSection) -> String? {
        let settings = store.settings
        switch section {
        case .account:
            return t("ios_account_settings_summary")
        case .search:
            return engines.first { $0.key == settings.searchEngine }?.name ?? settings.searchEngine
        case .appearance:
            return t("settings_summary_appearance", settingsThemeLabel(settings.theme), Int(settings.textSize))
        case .privacy:
            return t("settings_summary_privacy")
        case .shields:
            return t(store.shields.enabled() ? "common_on" : "common_off")
        case .permissions:
            return tplural("settings_summary_permissions", store.library.sitePermissions().count)
        case .defaultBrowser:
            return t("settings_summary_default_browser")
        case .about:
            let version = SettingsAppVersion.version
            return version.isEmpty ? nil : version
        }
    }
}

/// The page a row of the list opens.
private struct SettingsPage: View {
    let section: SettingsSection
    let onOpen: (String) -> Void
    @EnvironmentObject private var store: BrowserStore

    var body: some View {
        content
            .navigationTitle(section.title)
            .navigationBarTitleDisplayMode(.inline)
    }

    @ViewBuilder
    private var content: some View {
        switch section {
        case .account:
            if !store.state.privateMode {
                AccountSettingsPage(
                    account: store.account,
                    regularTabs: { store.browser.syncTabs() },
                    library: store.library,
                    onLibraryChange: store.accountLibraryChanged,
                    open: onOpen
                )
            }
        case .search: SearchSettingsPage()
        case .appearance: AppearanceSettingsPage()
        case .privacy: PrivacySettingsPage()
        case .shields: ShieldsSettingsPage()
        case .permissions: PermissionsSettingsPage()
        case .defaultBrowser: DefaultBrowserSettingsPage()
        case .about: AboutSettingsPage()
        }
    }
}
