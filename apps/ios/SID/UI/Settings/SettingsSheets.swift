import SwiftUI
import UIKit

// The confirm sheets of Settings, drawn as the design's `confirmSheet` (overlays.js) on the shared sheet (`sidSheet`).
// A sheet covers the whole screen, so the screen raises them (SettingsScreen); the pages only ask for one by name.

/// The sheets a page of Settings can ask the screen for.
enum SettingsSheet {
    case clearData
    case resetPermissions
}

/// The words of a confirm sheet: a 20 pt title and, under it, the muted message.
struct SettingsSheetText: View {
    @Environment(\.sid) private var sid
    let title: String
    var message: String?

    var body: some View {
        VStack(alignment: .leading, spacing: 6) {
            SettingsText(title, size: 20, weight: 700, spacing: -0.02)
                .accessibilityAddTraits(.isHeader)
            if let message { SettingsText(message, color: sid.muted, lineHeight: 1.55) }
        }
        .frame(maxWidth: .infinity, alignment: .leading)
        .padding(.horizontal, 4)
        .padding(.top, 4)
        .padding(.bottom, 6)
    }
}

/// The buttons of a confirm sheet, 16 pt under its words and 10 pt apart: the main one (red when `danger`, dimmed while
/// not `confirmEnabled`) and under it the other way out (Cancel unless said otherwise).
struct SettingsSheetButtons: View {
    let confirm: String
    let onConfirm: () -> Void
    var secondary = t("common_cancel")
    let onSecondary: () -> Void
    var danger = false
    var confirmEnabled = true

    var body: some View {
        VStack(spacing: 10) {
            SheetButton(confirm, kind: danger ? .danger : .primary, action: onConfirm)
                .disabled(!confirmEnabled)
            SheetButton(secondary, action: onSecondary)
        }
        .padding(.top, 16)
    }
}

/// What to clear is chosen here; all three are on at first. Nothing is cleared until Clear.
struct ClearDataSheet: View {
    @Binding var history: Bool
    @Binding var siteData: Bool
    @Binding var cache: Bool
    let onClear: () -> Void
    let onCancel: () -> Void

    var body: some View {
        VStack(alignment: .leading, spacing: 0) {
            SettingsSheetText(title: t("settings_clear_dialog_title"), message: t("settings_clear_dialog_warning"))
            SettingsCard(inSheet: true) {
                SettingsSwitchRow(title: t("settings_clear_history"), checked: history) { history = $0 }
                SettingsSwitchRow(title: t("settings_clear_site_data"), checked: siteData) { siteData = $0 }
                SettingsSwitchRow(title: t("settings_clear_cache"), checked: cache) { cache = $0 }
            }
            .padding(.top, 10)
            SettingsSheetButtons(
                confirm: t("common_clear"), onConfirm: onClear, onSecondary: onCancel,
                danger: true, confirmEnabled: history || siteData || cache
            )
        }
    }
}

/// Asks before every site is made to ask again.
struct ResetPermissionsSheet: View {
    let onReset: () -> Void
    let onCancel: () -> Void

    var body: some View {
        VStack(alignment: .leading, spacing: 0) {
            SettingsSheetText(
                title: t("settings_permissions_reset_all_title"), message: t("settings_permissions_reset_all_message")
            )
            SettingsSheetButtons(
                confirm: t("settings_permissions_reset_all"), onConfirm: onReset, onSecondary: onCancel, danger: true
            )
        }
    }
}

/// The recovery key of a new account: the key in a box, then "I saved it" and under it "Copy key".
private struct RecoveryKeySheet: View {
    @Environment(\.sid) private var sid
    let key: String
    let onSaved: () -> Void

    var body: some View {
        VStack(alignment: .leading, spacing: 0) {
            SettingsSheetText(title: t("sync_recovery_key"), message: t("sync_recovery_keep"))
            SettingsText(key, size: 13, lineHeight: 1.55, monospace: true)
                .textSelection(.enabled)
                .frame(maxWidth: .infinity, alignment: .leading)
                .padding(.horizontal, 16)
                .padding(.vertical, 14)
                .background(sid.wash, in: RoundedRectangle(cornerRadius: 18))
                .padding(.top, 10)
            SettingsSheetButtons(
                confirm: t("sync_recovery_saved"), onConfirm: onSaved, secondary: t("sync_copy_key"), onSecondary: copy
            )
        }
    }

    private func copy() {
        UIPasteboard.general.string = key
        AccessibilityNotification.Announcement(t("browser_copied")).post()
    }
}

/// Raises the recovery key of a new account on a sheet that only its own button closes: the key is shown once, so a tap on
/// the scrim or a pull on the handle must not drop it.
private struct RecoveryKeySheetHost: ViewModifier {
    @ObservedObject var account: AccountController

    func body(content: Content) -> some View {
        content.sidSheet(
            isPresented: Binding(get: { account.recoveryKey != nil }, set: { _ in }),
            dismissible: false,
            label: t("sync_recovery_key")
        ) {
            RecoveryKeySheet(key: account.recoveryKey ?? "") { account.recoveryKey = nil }
        }
    }
}

extension View {
    /// Shows the recovery key `account` has just made (if it has one) on its own sheet.
    func recoveryKeySheet(account: AccountController) -> some View {
        modifier(RecoveryKeySheetHost(account: account))
    }
}
