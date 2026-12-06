import SwiftUI

/// Ad and tracker blocking: the switch, the lists, updating them, and the sites it is off for.
struct ShieldsSettingsPage: View {
    @EnvironmentObject private var store: BrowserStore
    private let lists = filterLists()

    var body: some View {
        let hasLists = store.shields.hasLists()
        let sites = store.shields.allowedSites()
        List {
            Section {
                SettingsToggleRow(
                    title: t("settings_shields_enabled"),
                    summary: t("settings_shields_enabled_summary"),
                    isOn: Binding(
                        get: { store.shields.enabled() },
                        set: { store.setShieldsEnabled($0) }
                    )
                )
            }
            Section {
                SettingsSummaryRow(
                    title: tplural("settings_shields_lists", lists.count),
                    summary: lists.map(\.name).joined(separator: ", ")
                )
                SettingsSummaryRow(
                    title: checkedText(),
                    summary: hasLists ? nil : t("settings_shields_no_lists")
                )
                Button {
                    store.updateShieldsNow()
                } label: {
                    HStack(spacing: 8) {
                        Text(t(store.listsUpdating ? "settings_shields_updating" : "settings_shields_update_now"))
                        if store.listsUpdating {
                            Spacer()
                            ProgressView()
                        }
                    }
                }
                .disabled(store.listsUpdating)
            }
            Section {
                if sites.isEmpty {
                    SettingsNote(text: t("settings_shields_sites_empty"))
                } else {
                    ForEach(sites, id: \.self) { host in
                        HStack(spacing: 8) {
                            Text(host)
                                .font(.body)
                            Spacer(minLength: 8)
                            Button(t("common_remove")) {
                                store.setSiteBlocking("https://\(host)/", blocks: true)
                            }
                            .buttonStyle(.borderless)
                            .accessibilityLabel(t("settings_shields_site_remove_description", host))
                        }
                    }
                }
            } header: {
                Text(t("settings_shields_sites_heading"))
            } footer: {
                Text(t("settings_shields_sites_hint"))
            }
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
