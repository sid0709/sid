import SwiftUI

/// The Sid account: signing in, what is synced, the tabs received from other devices. The recovery key of a new account
/// is shown on a sheet of the screen. Not shown in a private tab.
struct AccountSettingsPage: View {
    @Environment(\.sid) private var sid
    @ObservedObject var account: AccountController
    let regularTabs: () -> [MobileOpenTab]
    let library: MobileLibrary
    let onLibraryChange: () -> Void
    let open: (String) -> Void
    @State private var deleting = false
    @State private var deletingWithGoogle = false
    @State private var deletingWithApple = false
    @State private var deletePassword = ""

    var body: some View {
        VStack(alignment: .leading, spacing: 0) {
            if let email = account.view.email {
                signedIn(email)
            } else {
                signedOut
            }
            if let failure = account.failure { SettingsNote(failure, color: sid.danger) }
            if account.view.email == nil, let notice = account.notice { SettingsNote(notice) }
        }
        .task { await account.resume() }
        .alert(t("ios_account_delete_title"), isPresented: $deleting) {
            SecureField(t("sync_password"), text: $deletePassword)
            Button(t("ios_account_delete"), role: .destructive) {
                let password = deletePassword
                deletePassword = ""
                Task { _ = await account.deleteAccount(password: password) }
            }
            Button(t("common_cancel"), role: .cancel) { deletePassword = "" }
        } message: {
            Text(verbatim: t("ios_account_delete_body"))
        }
        .alert(t("ios_account_delete_title"), isPresented: $deletingWithGoogle) {
            Button(t("ios_google_delete"), role: .destructive) {
                Task {
                    if await account.google.deleteAccount() { account.left(notice: t("ios_account_deleted")) }
                }
            }
            Button(t("common_cancel"), role: .cancel) {}
        } message: {
            Text(verbatim: t("ios_google_delete_body"))
        }
        .alert(t("ios_account_delete_title"), isPresented: $deletingWithApple) {
            Button(t("ios_apple_delete"), role: .destructive) {
                Task {
                    if await account.google.deleteAccountWithApple() { account.left(notice: t("ios_account_deleted")) }
                }
            }
            Button(t("common_cancel"), role: .cancel) {}
        } message: {
            Text(verbatim: t("ios_apple_delete_body"))
        }
    }

    /// Google first when this build can sign in with it; the email and password form under it, and alone while a
    /// Google sign-in waits for the person.
    private var signedOut: some View {
        let defaultServer = account.view.server ?? AccountController.defaultServer
        return SignedOutAccount(google: account.google, server: defaultServer) {
            AccountSignInForm(defaultServer: defaultServer, busy: account.busy || account.google.busy) {
                mode, server, email, password, recovery, invite in
                Task {
                    await account.authenticate(
                        mode: mode, server: server, email: email, password: password, recovery: recovery, invite: invite
                    )
                }
            }
        }
    }

    /// An account with a password proves its owner with it; one made with Google, with a fresh Google sign-in.
    private func askToDelete() {
        Task {
            let methods = await account.google.signInMethods()
            if methods?.password == false, methods?.apple == true, AccountGoogle.appleAvailable {
                deletingWithApple = true
            } else if methods?.password == false, AccountGoogle.available {
                deletingWithGoogle = true
            } else {
                deleting = true
            }
        }
    }

    /// What a signed-in account shows: who it is, what is synced, the two things to do, and the tabs received.
    @ViewBuilder
    private func signedIn(_ email: String) -> some View {
        let enabled = !account.busy
        ManageSync(
            account: account, choices: account.choices, email: email, enabled: enabled,
            regularTabs: regularTabs, library: library, onLibraryChange: onLibraryChange
        )
        SettingsGroup {
            SettingsCard {
                SettingsSwitchRow(
                    title: t("sync_received_notifications"), checked: account.notifications, enabled: enabled
                ) { value in
                    Task { await account.setNotifications(value) }
                }
            }
            SettingsNote(t("ios_account_tab_privacy"))
        }
        SettingsGroup {
            SettingsCard {
                SettingsRow(title: t("sync_now"), icon: "reload", enabled: enabled, onClick: syncNow)
                SettingsRow(
                    title: t("sync_sign_out"), icon: "lock", enabled: enabled,
                    onClick: { Task { await account.signOut() } }
                )
                SettingsRow(
                    title: t("ios_account_delete"), icon: "trash", iconTint: sid.danger, enabled: enabled,
                    onClick: askToDelete
                )
            }
        }
        SettingsGroup(title: t("sync_received_title")) {
            if account.inbox.isEmpty {
                SettingsNote(t("sync_received_empty"))
            } else {
                SettingsCard {
                    ForEach(account.inbox, id: \.id) { tab in receivedRow(tab) }
                }
            }
        }
    }

    private func syncNow() {
        Task {
            await account.refresh(tabs: regularTabs(), reportError: true)
            if await account.refreshLibrary(library, reportError: true) { onLibraryChange() }
            await account.refreshVault(reportError: true)
        }
    }

    /// A tab sent from another device: pressing the row opens it, the chip dismisses it.
    private func receivedRow(_ tab: MobileInboxTab) -> some View {
        let host = displayHost(address: tab.address)
        return SettingsRow(
            title: tab.title.isEmpty ? host : tab.title,
            summary: host,
            enabled: !account.busy,
            onClick: {
                guard isWebPage(address: tab.address) else { return }
                open(tab.address)
                Task { await account.acknowledge(tab.id) }
            },
            trailing: {
                SettingsChip(t("sync_dismiss_received"), enabled: !account.busy) {
                    Task { await account.acknowledge(tab.id) }
                }
            }
        )
    }
}

/// The signed-out page follows the Google sign-in: the password form hides while Google's waits for the person.
private struct SignedOutAccount<Form: View>: View {
    @ObservedObject var google: AccountGoogle
    let server: String
    @ViewBuilder let form: () -> Form

    var body: some View {
        if AccountGoogle.available || AccountGoogle.appleAvailable {
            AccountGoogleSection(google: google, server: server)
        }
        if google.state == .idle { form() }
    }
}

/// Who is signed in and whether sync is on, then Chrome's "Manage what you sync": "Sync everything", and under it each
/// kind, locked on while everything syncs.
private struct ManageSync: View {
    @ObservedObject var account: AccountController
    @ObservedObject var choices: AccountSyncChoices
    let email: String
    let enabled: Bool
    let regularTabs: () -> [MobileOpenTab]
    let library: MobileLibrary
    let onLibraryChange: () -> Void

    var body: some View {
        SettingsGroup {
            SettingsCard {
                SettingsRow(title: email, summary: status)
            }
        }
        SettingsGroup(title: t("ios_sync_manage_title")) {
            SettingsCard {
                SettingsSwitchRow(title: t("ios_sync_everything"), checked: choices.everything, enabled: enabled) { on in
                    set(nil, on)
                }
                ForEach(AccountSyncChoices.Item.allCases, id: \.self) { item in
                    SettingsSwitchRow(
                        title: item.title, summary: item.inVault && !Biometrics.canAsk ? t("ios_sync_needs_passcode") : nil,
                        checked: choices.syncs(item), enabled: enabled && !choices.everything
                    ) { on in
                        set(item, on)
                    }
                }
            }
            SettingsNote(t("ios_sync_note"))
        }
    }

    private var status: String {
        let sync = choices.syncsAnything ? t("ios_sync_on") : t("ios_sync_off")
        guard let server = account.view.server else { return sync }
        return sync + " · " + displayHost(address: server)
    }

    private func set(_ item: AccountSyncChoices.Item?, _ on: Bool) {
        Task {
            if await account.setSync(item, on: on, tabs: regularTabs(), library: library) { onLibraryChange() }
        }
    }
}
