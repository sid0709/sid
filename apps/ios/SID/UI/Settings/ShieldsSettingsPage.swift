import SwiftUI

/// Ad and tracker blocking: the switch, the lists, updating them, and the sites it is off for.
struct ShieldsSettingsPage: View {
    @EnvironmentObject private var store: BrowserStore
    private let lists = filterLists()

    var body: some View {
        let hasLists = store.shields.hasLists()
        let sites = store.shields.allowedSites()
        let updating = store.listsUpdating
        SettingsGroup {
            SettingsCard {
                SettingsSwitchRow(
                    title: t("settings_shields_enabled"),
                    summary: t("settings_shields_enabled_summary"),
                    checked: store.shields.enabled()
                ) { on in
                    store.setShieldsEnabled(on)
                }
            }
        }
        SettingsGroup {
            SettingsCard {
                SettingsRow(
                    title: tplural("settings_shields_lists", lists.count),
                    summary: lists.map(\.name).joined(separator: ", ")
                )
                SettingsRow(title: checkedText(), summary: hasLists ? nil : t("settings_shields_no_lists"))
            }
            SettingsButton(
                t(updating ? "settings_shields_updating" : "settings_shields_update_now"), icon: "reload",
                spinning: updating, enabled: !updating
            ) {
                store.updateShieldsNow()
            }
            .padding(.top, 16)
        }
        SettingsGroup(title: t("settings_shields_sites_heading")) {
            if sites.isEmpty {
                SettingsNote(t("settings_shields_sites_empty"))
            } else {
                SettingsCard {
                    ForEach(sites, id: \.self) { host in
                        SettingsRow(title: host, trailing: {
                            SettingsChip(t("common_remove"), description: t("settings_shields_site_remove_description", host)) {
                                store.setSiteBlocking("https://\(host)/", blocks: true)
                            }
                        })
                    }
                }
            }
            SettingsNote(t("settings_shields_sites_hint"))
        }
    }

    /// When the lists were last looked at, in the person's own date format.
    private func checkedText() -> String {
        guard let seconds = store.shields.lastChecked() else {
            return t("settings_shields_never_checked")
        }
        let moment = Date(timeIntervalSince1970: TimeInterval(seconds))
        return t("settings_shields_checked", moment.formatted(date: .abbreviated, time: .shortened))
    }
}
