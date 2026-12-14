import SwiftUI

/// The first page of Settings on a phone, the way the design has it (`renderSettings`): one page that scrolls through
/// the groups, with the switches and choices in place: where the address bar sits, the theme, the screen, privacy, Sid,
/// and the rest. What has more to it (the blocker's lists, the search engine, the account, site permissions, the default
/// browser, about) is a row that goes to its own page.
struct SettingsHome: View {
    @EnvironmentObject private var store: BrowserStore
    @Environment(\.sid) private var sid
    @ObservedObject private var chrome = ChromePrefs.shared
    @ObservedObject private var proxy = ProxyPrefs.shared
    @ObservedObject private var agent = AgentPrefs.shared
    let sections: [SettingsSection]
    let clearing: Bool
    let onOpenSection: (SettingsSection) -> Void
    let onClearData: () -> Void
    let onMessage: (String) -> Void

    private var themes: [(value: MobileTheme, label: String)] {
        [(.system, t("settings_ui_theme_system")), (.light, t("settings_theme_light")), (.dark, t("settings_theme_dark"))]
    }

    var body: some View {
        let settings = store.settings
        if sections.contains(.account) {
            SettingsAccountCard(account: store.account, choices: store.account.choices) { onOpenSection(.account) }
        }
        SettingsGroup(title: t("settings_ui_bar_heading")) {
            SettingsBarPicker(
                onTop: chrome.barOnTop, onChange: { chrome.barOnTop = $0 },
                bottomLabel: t("settings_ui_bar_bottom"), topLabel: t("settings_ui_bar_top"))
            SettingsNote(t("settings_ui_bar_hint"))
        }
        SettingsGroup(title: t("settings_theme_heading")) {
            SettingsSegmented(options: themes, selected: settings.theme) { theme in
                store.changeSettings { $0.theme = theme }
            }
        }
        SettingsGroup(title: t("settings_ui_screen_heading")) {
            SettingsCard {
                SettingsSwitchRow(
                    title: t("settings_hide_on_scroll"), summary: t("settings_hide_on_scroll_summary"), checked: chrome.hideOnScroll
                ) { chrome.hideOnScroll = $0 }
                SettingsSwitchRow(
                    title: t("ios_pull_setting"), summary: t("ios_pull_setting_summary"), checked: chrome.pullActions
                ) { chrome.pullActions = $0 }
                SettingsSwitchRow(
                    title: t("sid_set_haptics"), summary: t("sid_set_haptics_hint"), checked: chrome.haptics
                ) { chrome.haptics = $0 }
            }
        }
        SettingsGroup(title: t("settings_section_privacy")) {
            SettingsCard {
                SettingsSwitchRow(
                    title: t("settings_shields_enabled"), summary: nil, checked: store.shields.enabled()
                ) { store.setShieldsEnabled($0) }
                SettingsSwitchRow(
                    title: t("settings_https_first"), summary: t("settings_https_first_summary"), checked: settings.httpsOnly
                ) { on in store.changeSettings { $0.httpsOnly = on } }
                SettingsRow(
                    title: t("ios_set_tracking_title"), summary: t("ios_set_tracking_summary"),
                    trailing: { SettingsText(t("common_on"), size: 15.5, color: sid.muted) })
            }
            SettingsCard {
                SettingsEntryRow(title: SettingsSection.shields.title, summary: nil) { onOpenSection(.shields) }
                SettingsEntryRow(title: SettingsSection.proxy.title, summary: proxy.summary) { onOpenSection(.proxy) }
                SettingsEntryRow(
                    title: t("settings_section_permissions"), summary: t("settings_site_permissions_entry_summary")
                ) { onOpenSection(.permissions) }
            }
            .padding(.top, 12)
            SettingsButton(
                t("settings_clear_data_entry"), look: .danger, icon: "trash", spinning: clearing, enabled: !clearing,
                action: onClearData
            )
            .padding(.top, 12)
        }
        SettingsExtraGroups()
        SettingsGroup(title: t("sid_set_heading")) {
            SettingsCard {
                SettingsSwitchRow(title: t("sid_set_on"), summary: t("sid_set_on_hint"), checked: chrome.sidOn) { chrome.sidOn = $0 }
                if chrome.sidOn {
                    SettingsSwitchRow(
                        title: t("sid_set_button"), summary: t("sid_set_button_hint"), checked: chrome.sidButton
                    ) { chrome.sidButton = $0 }
                    SettingsSwitchRow(
                        title: t("sid_set_shake"), summary: t("sid_set_shake_hint"), checked: chrome.sidShake
                    ) { chrome.sidShake = $0 }
                    SettingsSwitchRow(
                        title: t("sid_set_pinch"), summary: t("sid_set_pinch_hint"), checked: chrome.sidPinch
                    ) { chrome.sidPinch = $0 }
                }
            }
            if chrome.sidOn {
                SettingsCard {
                    SettingsEntryRow(
                        title: SettingsSection.agent.title,
                        summary: t(agent.hasKey ? "ios_agent_settings_on" : "ios_agent_settings_off")
                    ) { onOpenSection(.agent) }
                }
                .padding(.top, 12)
            }
        }
        SettingsGroup(title: t("sid_set_general")) {
            SettingsCard {
                TextSizeRows()
                ForEach(sections.filter { ![.shields, .proxy, .permissions, .appearance, .privacy, .account, .agent].contains($0) }, id: \.self) { section in
                    SettingsEntryRow(title: section.title, summary: summary(of: section)) { onOpenSection(section) }
                }
                SettingsEntryRow(title: t("sid_set_tips_again"), summary: nil) {
                    chrome.gestureTipHidden = false
                    chrome.sidTipHidden = false
                    onMessage(t("sid_set_tips_back"))
                }
            }
        }
    }

    private func summary(of section: SettingsSection) -> String? {
        switch section {
        case .defaultBrowser: return t("settings_default_browser_summary")
        default: return nil
        }
    }
}

/// The default text size: a stepper and a line to see it on (`.step`).
struct TextSizeRows: View {
    @EnvironmentObject private var store: BrowserStore
    private let sizes = textSizes()

    var body: some View {
        let selected = nearestStep(to: store.settings.textSize)
        let index = sizes.firstIndex(of: selected)
        SettingsStaticRow(minHeight: 58) {
            SettingsText(t("settings_ui_text_size_default"), size: 15.5)
                .frame(maxWidth: .infinity, alignment: .leading)
            SettingsStepper(
                value: t("settings_text_size_value", Int(selected)),
                smallerLabel: t("settings_ui_step_smaller"), smallerDescription: t("settings_ui_text_smaller"),
                onSmaller: step(-1, from: index),
                largerLabel: t("settings_ui_step_larger"), largerDescription: t("settings_ui_text_larger"),
                onLarger: step(1, from: index))
        }
        SettingsStaticRow {
            SettingsText(t("settings_text_size_sample"), size: 16 * CGFloat(selected) / 100)
                .frame(maxWidth: .infinity, alignment: .leading)
        }
    }

    private func nearestStep(to value: UInt32) -> UInt32 {
        sizes.min { abs(Int($0) - Int(value)) < abs(Int($1) - Int(value)) } ?? value
    }

    private func step(_ offset: Int, from index: Int?) -> (() -> Void)? {
        guard let index, sizes.indices.contains(index + offset) else { return nil }
        let size = sizes[index + offset]
        return { store.changeSettings { $0.textSize = size } }
    }
}
