import SwiftUI

/// The groups of Settings the tabs add: the lock of the private tabs and the archive, and how long a tab may rest before it
/// is closed.
struct TabsSettingsGroup: View {
    @EnvironmentObject private var store: BrowserStore

    var body: some View {
        TabsSettingsContent(extras: store.tabExtras)
    }
}

private struct TabsSettingsContent: View {
    @ObservedObject var extras: TabExtras
    @ObservedObject private var prefs = TabExtrasPrefs.shared
    @State private var showArchive = false

    var body: some View {
        SettingsGroup(title: t("ios_tx_settings_heading")) {
            SettingsCard {
                SettingsSwitchRow(
                    title: t("ios_tx_lock_setting_title"), summary: t("ios_tx_lock_setting_summary"), checked: prefs.lockPrivate
                ) { extras.setLock($0) }
                SettingsRow(
                    title: t("ios_tx_archive_title"),
                    summary: extras.archive.isEmpty ? t("ios_tx_archive_none") : tplural("ios_tx_archive_count", extras.archive.count),
                    icon: "archive", onClick: { showArchive = true })
            }
        }
        SettingsGroup(title: t("ios_tx_close_heading")) {
            SettingsCard {
                ForEach(TabCloseAfter.allCases, id: \.self) { option in
                    SettingsRadioRow(title: option.label, selected: prefs.closeAfter == option) { prefs.closeAfter = option }
                }
            }
            SettingsNote(t("ios_tx_close_note"))
        }
        .sidSheet(isPresented: $showArchive, label: t("ios_tx_archive_title")) { TabArchiveSheet(extras: extras) }
    }
}
