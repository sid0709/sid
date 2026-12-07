import SwiftUI

/// What sites were allowed or blocked to use the camera, the microphone and the location.
struct PermissionsSettingsPage: View {
    @EnvironmentObject private var store: BrowserStore
    @State private var confirmingReset = false

    var body: some View {
        let groups = grouped(store.library.sitePermissions())
        List {
            if groups.isEmpty {
                Section {
                    SettingsNote(text: t("settings_permissions_empty"))
                }
            } else {
                ForEach(groups, id: \.origin) { group in
                    Section {
                        ForEach(group.entries, id: \.permission) { entry in
                            row(entry)
                        }
                    } header: {
                        // A site's address, not a heading to shout: no capitals.
                        Text(group.origin)
                            .textCase(nil)
                    }
                }
                Section {
                    Button(t("settings_permissions_reset_all"), role: .destructive) {
                        confirmingReset = true
                    }
                }
            }
        }
        .confirmationDialog(
            t("settings_permissions_reset_all_title"),
            isPresented: $confirmingReset,
            titleVisibility: .visible
        ) {
            Button(t("settings_permissions_reset_all"), role: .destructive) {
                store.library.resetSitePermissions()
                store.libraryChanged()
            }
            Button(t("common_cancel"), role: .cancel) {}
        } message: {
            Text(t("settings_permissions_reset_all_message"))
        }
    }

    private func row(_ entry: MobileSitePermission) -> some View {
        let permission = permissionName(entry.permission)
        return HStack(spacing: 8) {
            Text(t("settings_permissions_row", permission, stateName(entry.state)))
                .font(.body)
            Spacer(minLength: 8)
            Button(t("settings_permissions_reset")) {
                store.library.setPermissionState(address: entry.origin, permission: entry.permission, state: .ask)
                store.libraryChanged()
            }
            .buttonStyle(.borderless)
            .accessibilityLabel(t("settings_permissions_reset_description", permission, entry.origin))
        }
    }

    /// The decisions of one site, in the order sites first appear.
    private struct SiteDecisions {
        let origin: String
        var entries: [MobileSitePermission]
    }

    private func grouped(_ entries: [MobileSitePermission]) -> [SiteDecisions] {
        var groups: [SiteDecisions] = []
        for entry in entries {
            if let index = groups.firstIndex(where: { $0.origin == entry.origin }) {
                groups[index].entries.append(entry)
            } else {
                groups.append(SiteDecisions(origin: entry.origin, entries: [entry]))
            }
        }
        return groups
    }

    private func permissionName(_ permission: MobilePermission) -> String {
        switch permission {
        case .camera: return t("settings_permission_camera")
        case .microphone: return t("settings_permission_microphone")
        case .location: return t("settings_permission_location")
        }
    }

    private func stateName(_ state: MobilePermissionState) -> String {
        switch state {
        case .ask: return t("settings_permission_state_ask")
        case .allow: return t("settings_permission_state_allowed")
        case .block: return t("settings_permission_state_blocked")
        }
    }
}
