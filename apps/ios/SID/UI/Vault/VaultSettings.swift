import SwiftUI

/// The groups of Settings the vault adds: whether to offer saving and filling, and the three lists (passwords, addresses,
/// payment cards), each opened with Face ID.
struct VaultSettingsGroup: View {
    @EnvironmentObject private var store: BrowserStore

    var body: some View {
        VaultSettingsContent(vault: store.vault)
    }
}

private struct VaultSettingsContent: View {
    @ObservedObject var vault: Vault
    @ObservedObject private var prefs = VaultPrefs.shared
    @State private var showLogins = false
    @State private var showAddresses = false
    @State private var showCards = false

    var body: some View {
        SettingsGroup(title: t("ios_vault_settings_heading")) {
            SettingsCard {
                SettingsSwitchRow(
                    title: t("ios_vault_offer_title"), summary: t("ios_vault_offer_summary"), checked: prefs.offerSave
                ) { prefs.offerSave = $0 }
                SettingsSwitchRow(
                    title: t("ios_vault_autofill_title"), summary: t("ios_vault_autofill_summary"), checked: prefs.autofill
                ) { prefs.autofill = $0 }
                SettingsRow(
                    title: t("ios_vault_passwords"), summary: summary(.login), icon: "key",
                    onClick: { open { showLogins = true } })
                SettingsRow(
                    title: t("ios_vault_addresses"), summary: summary(.address), icon: "person",
                    onClick: { open { showAddresses = true } })
                SettingsRow(
                    title: t("ios_vault_cards"), summary: summary(.card), icon: "card", onClick: { open { showCards = true } })
                SettingsRow(title: t("ios_passkeys_title"), summary: PasskeyNotice.summary, icon: "key")
            }
            SettingsNote(t("ios_vault_settings_note"))
        }
        .sidSheet(isPresented: $showLogins, label: t("ios_vault_passwords")) { PasswordsSheet(vault: vault) }
        .sidSheet(isPresented: $showAddresses, label: t("ios_vault_addresses")) { AddressesSheet(vault: vault) }
        .sidSheet(isPresented: $showCards, label: t("ios_vault_cards")) { CardsSheet(vault: vault) }
    }

    /// "3 saved" or "None saved"; `revision` is read so the line follows a change made in a sheet.
    private func summary(_ kind: VaultKind) -> String {
        _ = vault.revision
        let count = vault.count(kind)
        return count == 0 ? t("ios_vault_none") : tplural("ios_vault_count", count)
    }

    /// Opens a list after Face ID; a device without a passcode cannot keep or open anything, and says so.
    private func open(_ show: @escaping () -> Void) {
        guard vault.available else {
            vault.store.toast(t("ios_vault_needs_passcode"))
            return
        }
        Task {
            if await vault.authorize(t("ios_vault_reason_open")) { show() }
        }
    }
}
