import SwiftUI

/// HTTPS first, the tracking protection iOS always has, and the two ways on: site permissions (another page) and
/// clearing browsing data (a sheet the screen raises, `onClearData`; the button turns while `clearing` goes on).
struct PrivacySettingsPage: View {
    @EnvironmentObject private var store: BrowserStore
    @Environment(\.sid) private var sid
    let clearing: Bool
    let onOpenPermissions: () -> Void
    let onClearData: () -> Void

    var body: some View {
        let settings = store.settings
        SettingsGroup {
            SettingsCard {
                SettingsSwitchRow(
                    title: t("settings_https_first"),
                    summary: t("settings_https_first_summary"),
                    checked: settings.httpsOnly
                ) { on in
                    store.changeSettings { $0.httpsOnly = on }
                }
                // Android has a switch for third-party cookies. iOS always prevents cross-site tracking, so here it is
                // only said, and `blockThirdPartyCookies` is left as it is.
                SettingsRow(
                    title: t("ios_set_tracking_title"),
                    summary: t("ios_set_tracking_summary"),
                    trailing: { SettingsText(t("common_on"), size: 15.5, color: sid.muted) }
                )
            }
        }
        SettingsGroup {
            SettingsCard {
                SettingsEntryRow(
                    title: t("settings_section_permissions"),
                    summary: t("settings_site_permissions_entry_summary"),
                    onClick: onOpenPermissions
                )
            }
        }
        SettingsGroup {
            SettingsButton(
                t("settings_clear_data_entry"), look: .danger, icon: "trash",
                spinning: clearing, enabled: !clearing, action: onClearData
            )
            SettingsNote(t("settings_clear_data_entry_summary"))
        }
    }
}
