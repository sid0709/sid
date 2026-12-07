import SwiftUI

/// HTTPS first, the tracking protection iOS always has, and the two ways on: site permissions and clearing data.
struct PrivacySettingsPage: View {
    @EnvironmentObject private var store: BrowserStore

    var body: some View {
        List {
            Section {
                SettingsToggleRow(
                    title: t("settings_https_first"),
                    summary: t("settings_https_first_summary"),
                    isOn: store.settingBinding(\.httpsOnly)
                )
                // Android has a switch for third-party cookies. iOS always prevents cross-site tracking, so here it is
                // only said, and `blockThirdPartyCookies` is left as it is.
                SettingsStaticRow(
                    title: t("ios_set_tracking_title"),
                    summary: t("ios_set_tracking_summary"),
                    value: t("common_on")
                )
            }
            Section {
                NavigationLink(value: SettingsDestination.section(.permissions)) {
                    SettingsSummaryRow(
                        title: t("settings_section_permissions"),
                        summary: t("settings_site_permissions_entry_summary")
                    )
                }
                NavigationLink(value: SettingsDestination.clearData) {
                    SettingsSummaryRow(
                        title: t("settings_clear_data_entry"),
                        summary: t("settings_clear_data_entry_summary")
                    )
                }
            }
        }
    }
}
