import SwiftUI

/// The Apple and Google part of a signed-out account page (`sid-server/docs/federated-sign-in.md` 4.1–4.4, 4.9): the
/// buttons, then what the sign-in led to. The offer to make an account (with an invite code, for a server that asks for one), or this
/// iPhone waiting for the account key: the six digits to compare once another device opened the request, the recovery
/// key, or the account's password. Apple shows when the build is signed with it, Google when it carries Sid's iOS
/// client.
struct AccountGoogleSection: View {
    @Environment(\.sid) private var sid
    @ObservedObject var google: AccountGoogle
    /// The account server the form says (the one Google signs in to).
    let server: String
    @State private var invite = ""
    @State private var recoveryKey = ""
    @State private var password = ""

    var body: some View {
        switch google.state {
        case .idle:
            // Apple first: guideline 4.8 asks that the private option be offered at least as plainly as Google.
            if AccountGoogle.appleAvailable {
                AppleIDButton(enabled: !google.busy && !server.isEmpty) {
                    Task { await google.signInWithApple(server: server) }
                }
                .padding(.horizontal, 16)
                .padding(.vertical, 6)
            }
            if AccountGoogle.available {
                SettingsButton(
                    t("ios_google_continue"), look: .primary, spinning: google.busy,
                    enabled: !google.busy && !server.isEmpty
                ) {
                    Task { await google.signIn(server: server) }
                }
            }
            SettingsNote(t("ios_signin_note"))
            failure
            SettingsNote(t("ios_google_or_password"))
        case let .offer(email):
            offer(email: email)
        case let .waiting(waiting):
            waitingForKey(waiting)
        }
    }

    @ViewBuilder
    private var failure: some View {
        if let failure = google.failure { SettingsNote(failure, color: sid.danger) }
    }

    /// No Sid account uses this Google account yet.
    @ViewBuilder
    private func offer(email: String?) -> some View {
        SettingsGroup(title: t("ios_google_create_title")) {
            SettingsNote(email.map { t("ios_google_no_account", $0) } ?? t("ios_google_no_account_plain"))
            SettingsCard {
                SettingsField(
                    label: t("ios_account_invite"), text: $invite, enabled: !google.busy, contentType: .oneTimeCode
                )
            }
            SettingsNote(t("ios_google_create_note"))
        }
        SettingsButton(t("ios_account_register"), look: .primary, spinning: google.busy, enabled: !google.busy) {
            let code = invite
            Task { await google.create(invite: code) }
        }
        failure
        cancelButton
    }

    /// This iPhone is in the account and waits for its key.
    @ViewBuilder
    private func waitingForKey(_ waiting: AccountGoogle.Waiting) -> some View {
        SettingsGroup(title: t("ios_google_waiting_title")) {
            if let code = waiting.code {
                SettingsNote(t("ios_google_compare"))
                AccountCode(code: code)
            } else if let ended = waiting.ended {
                SettingsNote(endedText(ended), color: sid.danger)
            } else {
                SettingsNote(t("ios_google_waiting"))
            }
        }
        if waiting.ended != nil {
            SettingsButton(t("ios_google_ask_again"), look: .primary, enabled: !google.busy) {
                Task { await google.askAgain() }
            }
        }
        if waiting.recovery {
            SettingsGroup(title: t("ios_google_other_ways")) {
                SettingsCard {
                    SettingsField(label: t("sync_recovery_key"), text: $recoveryKey, enabled: !google.busy, secret: true)
                }
            }
            SettingsButton(t("ios_google_use_key"), enabled: !google.busy && !recoveryKey.isEmpty) {
                let key = recoveryKey
                recoveryKey = ""
                Task { await google.unlock(recoveryKey: key) }
            }
        }
        if waiting.password {
            SettingsGroup {
                SettingsCard {
                    SettingsField(
                        label: t("sync_password"), text: $password, enabled: !google.busy, secret: true,
                        contentType: .password
                    )
                }
            }
            SettingsButton(t("ios_google_use_password"), enabled: !google.busy && !password.isEmpty) {
                let typed = password
                password = ""
                Task { await google.unlock(password: typed) }
            }
        }
        failure
        cancelButton
    }

    private var cancelButton: some View {
        HStack(spacing: 0) {
            SettingsTextButton(t("common_cancel"), enabled: !google.busy) {
                invite = ""
                recoveryKey = ""
                password = ""
                Task { await google.cancel() }
            }
            Spacer(minLength: 0)
        }
    }

    private func endedText(_ ended: AccountGoogle.Ended) -> String {
        switch ended {
        case .denied: t("ios_google_denied")
        case .expired: t("ios_google_expired")
        case .unreachable: t("sync_send_error_unavailable")
        }
    }
}
