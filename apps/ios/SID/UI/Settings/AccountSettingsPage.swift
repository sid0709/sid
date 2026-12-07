import SwiftUI
import UIKit

struct AccountSettingsPage: View {
    @ObservedObject var account: AccountController
    let regularTabs: () -> [MobileOpenTab]
    let library: MobileLibrary
    let onLibraryChange: () -> Void
    let open: (String) -> Void
    @State private var mode = AccountController.AuthMode.signIn
    @State private var server = ""
    @State private var email = ""
    @State private var password = ""
    @State private var recovery = ""

    var body: some View {
        Form {
            if let email = account.view.email {
                signedIn(email)
            } else {
                credentials
            }
            if let failure = account.failure {
                Section { Text(failure).foregroundStyle(.red) }
            }
        }
        .disabled(account.busy)
        .task {
            await account.resume()
            if let saved = account.view.server { server = saved }
        }
        .sheet(isPresented: Binding(
            get: { account.recoveryKey != nil },
            set: { if !$0 { account.recoveryKey = nil } }
        )) {
            recoverySheet
                .interactiveDismissDisabled()
        }
    }

    private var credentials: some View {
        Section {
            Picker(t("ios_account_action"), selection: $mode) {
                ForEach(AccountController.AuthMode.allCases, id: \.self) { choice in
                    Text(choice.title).tag(choice)
                }
            }
            TextField(t("ios_account_server"), text: $server)
                .keyboardType(.URL)
                .textInputAutocapitalization(.never)
                .autocorrectionDisabled()
            TextField(t("ios_account_email"), text: $email)
                .keyboardType(.emailAddress)
                .textContentType(.username)
                .textInputAutocapitalization(.never)
                .autocorrectionDisabled()
            if mode == .recover {
                SecureField(t("ios_account_recovery_key"), text: $recovery)
            }
            SecureField(t("ios_account_password"), text: $password)
                .textContentType(mode == .signIn ? .password : .newPassword)
            Button(mode.title) {
                let password = self.password
                let recovery = self.recovery
                self.password = ""
                self.recovery = ""
                Task { await account.authenticate(mode: mode, server: server, email: email, password: password, recovery: recovery) }
            }
            .disabled(server.isEmpty || email.isEmpty || password.isEmpty || (mode == .recover && recovery.isEmpty))
        } footer: {
            Text(t("ios_account_connection"))
        }
    }

    @ViewBuilder
    private func signedIn(_ email: String) -> some View {
        Section {
            Text(email)
            if let server = account.view.server { Text(server).foregroundStyle(.secondary) }
            Toggle(t("ios_account_share_tabs"), isOn: Binding(
                get: { account.shareTabs },
                set: { value in Task { await account.setShareTabs(value, tabs: regularTabs()) } }
            ))
            Toggle(t("ios_account_notify"), isOn: Binding(
                get: { account.notifications },
                set: { value in Task { await account.setNotifications(value) } }
            ))
            Button(t("sync_refresh")) {
                Task {
                    await account.refresh(tabs: regularTabs(), reportError: true)
                    if await account.refreshLibrary(library, reportError: true) { onLibraryChange() }
                }
            }
            Button(t("ios_account_sign_out"), role: .destructive) { Task { await account.signOut() } }
        } footer: {
            Text(t("ios_account_tab_privacy"))
        }

        Section {
            ForEach(AccountController.LibraryCollection.allCases, id: \.self) { collection in
                Toggle(collection.title, isOn: Binding(
                    get: { account.libraryCollections.contains(collection) },
                    set: { value in
                        Task {
                            if await account.setLibraryCollection(collection, enabled: value, library: library) {
                                onLibraryChange()
                            }
                        }
                    }
                ))
            }
        } header: {
            Text(t("ios_account_library"))
        } footer: {
            Text(t("ios_account_library_privacy"))
        }

        Section(t("ios_account_received")) {
            if account.inbox.isEmpty {
                Text(t("ios_account_no_received")).foregroundStyle(.secondary)
            }
            ForEach(account.inbox, id: \.id) { tab in
                let host = displayHost(address: tab.address)
                Button {
                    guard isWebPage(address: tab.address) else { return }
                    open(tab.address)
                    Task { await account.acknowledge(tab.id) }
                } label: {
                    VStack(alignment: .leading) {
                        Text(tab.title.isEmpty ? host : tab.title)
                        Text(host).font(.footnote).foregroundStyle(.secondary)
                    }
                }
                .swipeActions {
                    Button(t("ios_account_dismiss"), role: .destructive) {
                        Task { await account.acknowledge(tab.id) }
                    }
                }
            }
        }
    }

    private var recoverySheet: some View {
        NavigationStack {
            Form {
                Text(t("ios_account_save_recovery"))
                if let key = account.recoveryKey {
                    Text(key).font(.body.monospaced()).textSelection(.enabled)
                    Button(t("ios_account_copy_key")) { UIPasteboard.general.string = key }
                }
                Button(t("ios_account_saved_key")) { account.recoveryKey = nil }
            }
            .navigationTitle(t("ios_account_recovery_key"))
            .navigationBarTitleDisplayMode(.inline)
        }
    }
}
