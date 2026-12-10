import SwiftUI

/// What sites were allowed or blocked to use the camera, the microphone and the location. Resetting them all is asked
/// on a sheet the screen raises (`onResetAll`).
struct PermissionsSettingsPage: View {
    @EnvironmentObject private var store: BrowserStore
    let onResetAll: () -> Void

    var body: some View {
        let entries = store.library.sitePermissions()
        SettingsGroup {
            if entries.isEmpty {
                SettingsNote(t("settings_permissions_empty"))
            } else {
                SettingsCard {
                    ForEach(entries, id: \.self) { entry in row(entry) }
                }
                SettingsButton(t("settings_permissions_reset_all"), look: .danger, icon: "undo", action: onResetAll)
                    .padding(.top, 16)
            }
        }
    }

    private func row(_ entry: MobileSitePermission) -> some View {
        let permission = permissionName(entry.permission)
        return SettingsRow(
            title: entry.origin,
            summary: t("settings_permissions_row", permission, stateName(entry.state)),
            trailing: {
                SettingsChip(
                    t("settings_permissions_reset"),
                    description: t("settings_permissions_reset_description", permission, entry.origin)
                ) {
                    store.library.setPermissionState(address: entry.origin, permission: entry.permission, state: .ask)
                    store.libraryChanged()
                }
            }
        )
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
