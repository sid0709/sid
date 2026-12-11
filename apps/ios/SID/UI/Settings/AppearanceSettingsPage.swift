import SwiftUI

/// Theme (system, light, dark), where the address bar sits, whether the bars hide, and the general text size.
struct AppearanceSettingsPage: View {
    @EnvironmentObject private var store: BrowserStore
    @ObservedObject private var chrome = ChromePrefs.shared
    private let sizes = textSizes()

    /// The short words of the segmented control, where "System default" would not fit.
    private var themes: [(value: MobileTheme, label: String)] {
        [(.system, t("settings_ui_theme_system")), (.light, t("settings_theme_light")), (.dark, t("settings_theme_dark"))]
    }

    var body: some View {
        let settings = store.settings
        let selected = nearestStep(to: settings.textSize)
        let index = sizes.firstIndex(of: selected)
        SettingsGroup(title: t("settings_theme_heading")) {
            SettingsSegmented(options: themes, selected: settings.theme) { theme in
                store.changeSettings { $0.theme = theme }
            }
        }
        SettingsGroup(title: t("settings_ui_bar_heading")) {
            SettingsBarPicker(
                onTop: chrome.barOnTop,
                onChange: { chrome.barOnTop = $0 },
                bottomLabel: t("settings_ui_bar_bottom"),
                topLabel: t("settings_ui_bar_top")
            )
            SettingsNote(t("settings_ui_bar_hint"))
        }
        SettingsGroup(title: t("settings_ui_screen_heading")) {
            SettingsCard {
                SettingsSwitchRow(
                    title: t("settings_hide_on_scroll"),
                    summary: t("settings_hide_on_scroll_summary"),
                    checked: chrome.hideOnScroll
                ) { chrome.hideOnScroll = $0 }
                SettingsSwitchRow(
                    title: t("ios_pull_setting"), summary: t("ios_pull_setting_summary"), checked: chrome.pullActions
                ) { chrome.pullActions = $0 }
            }
        }
        SettingsGroup(title: t("settings_text_size_heading")) {
            SettingsCard {
                SettingsStaticRow(minHeight: 58) {
                    SettingsText(t("settings_ui_text_size_default"), size: 15.5)
                        .frame(maxWidth: .infinity, alignment: .leading)
                    SettingsStepper(
                        value: t("settings_text_size_value", Int(selected)),
                        smallerLabel: t("settings_ui_step_smaller"),
                        smallerDescription: t("settings_ui_text_smaller"),
                        onSmaller: step(-1, from: index),
                        largerLabel: t("settings_ui_step_larger"),
                        largerDescription: t("settings_ui_text_larger"),
                        onLarger: step(1, from: index)
                    )
                }
                SettingsStaticRow {
                    SettingsText(t("settings_text_size_sample"), size: 16 * CGFloat(selected) / 100)
                        .frame(maxWidth: .infinity, alignment: .leading)
                }
            }
            SettingsNote(t("settings_text_size_summary"))
        }
    }

    /// The step of the list that is closest to `value`; `value` itself when the list is empty.
    private func nearestStep(to value: UInt32) -> UInt32 {
        sizes.min { abs(Int($0) - Int(value)) < abs(Int($1) - Int(value)) } ?? value
    }

    /// What the stepper's button does: the step `offset` places from `index`, or nothing (dimmed) at the end of the list.
    private func step(_ offset: Int, from index: Int?) -> (() -> Void)? {
        guard let index, sizes.indices.contains(index + offset) else { return nil }
        let size = sizes[index + offset]
        return { store.changeSettings { $0.textSize = size } }
    }
}
