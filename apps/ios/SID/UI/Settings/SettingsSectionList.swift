import SwiftUI

/// The list of pages, each with a line saying how it is set now. In the two-pane layout (`inPane`) the open page is
/// marked and the rows have no chevron.
struct SettingsSectionList: View {
    @EnvironmentObject private var store: BrowserStore
    @ObservedObject private var proxy = ProxyPrefs.shared
    let sections: [SettingsSection]
    var selected: SettingsSection?
    var inPane = false
    let onOpen: (SettingsSection) -> Void
    private let engines = searchEngines()

    var body: some View {
        SettingsGroup {
            SettingsCard {
                ForEach(sections, id: \.self) { section in
                    SettingsEntryRow(
                        title: section.title, summary: summary(of: section),
                        selected: inPane && section == selected, inPane: inPane
                    ) { onOpen(section) }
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
        case .proxy:
            return proxy.summary
        case .permissions:
            return tplural("settings_summary_permissions", store.library.sitePermissions().count)
        case .agent:
            return t(AgentPrefs.shared.hasKey ? "ios_agent_settings_on" : "ios_agent_settings_off")
        case .defaultBrowser:
            return t("settings_summary_default_browser")
        case .about:
            let version = SettingsAppVersion.version
            return version.isEmpty ? nil : version
        }
    }
}

/// The page of one section. The pages that raise a confirm sheet ask the screen for it (`onAsk`), as the sheet covers
/// the whole screen; the privacy page can go on to the permissions page (`onOpenSection`).
struct SettingsSectionContent: View {
    @EnvironmentObject private var store: BrowserStore
    let section: SettingsSection
    let clearing: Bool
    let onOpenSection: (SettingsSection) -> Void
    let onAsk: (SettingsSheet) -> Void
    let onOpenAddress: (String) -> Void

    var body: some View {
        switch section {
        case .account:
            if !store.state.privateMode {
                AccountSettingsPage(
                    account: store.account,
                    regularTabs: { store.browser.syncTabs() },
                    library: store.library,
                    onLibraryChange: store.accountLibraryChanged,
                    open: onOpenAddress
                )
            }
        case .search:
            SearchSettingsPage()
        case .appearance:
            AppearanceSettingsPage()
        case .privacy:
            PrivacySettingsPage(
                clearing: clearing,
                onOpenPermissions: { onOpenSection(.permissions) },
                onClearData: { onAsk(.clearData) }
            )
            SettingsExtraGroups()
        case .shields:
            ShieldsSettingsPage()
        case .proxy:
            ProxySettingsPage()
        case .permissions:
            PermissionsSettingsPage(onResetAll: { onAsk(.resetPermissions) })
        case .agent:
            AgentSettingsPage()
        case .defaultBrowser:
            DefaultBrowserSettingsPage()
        case .about:
            AboutSettingsPage()
        }
    }
}
