import SwiftUI
import UIKit

/// The form of a signed-out account: the fields as rows of a card, the main button under it and, under that, the other
/// things the person can do (create an account, recover one, or go back to signing in). The password and the key are
/// handed over once and cleared from the form. `defaultServer` is what the server field says until it is changed. A new
/// account can carry an invite code, for a server that asks for one (the Mac's form has the same field).
struct AccountSignInForm: View {
    typealias Mode = AccountController.AuthMode

    let defaultServer: String
    let busy: Bool
    let onSubmit: (_ mode: Mode, _ server: String, _ email: String, _ password: String, _ recovery: String, _ invite: String) -> Void
    @State private var mode = Mode.signIn
    @State private var server: String
    @State private var email = ""
    @State private var password = ""
    @State private var recovery = ""
    @State private var invite = ""

    init(
        defaultServer: String,
        busy: Bool,
        onSubmit: @escaping (Mode, String, String, String, String, String) -> Void
    ) {
        self.defaultServer = defaultServer
        self.busy = busy
        self.onSubmit = onSubmit
        _server = State(initialValue: defaultServer)
    }

    private var ready: Bool {
        !busy && !server.isEmpty && !email.isEmpty && !password.isEmpty && (mode != .recover || !recovery.isEmpty)
    }

    var body: some View {
        SettingsGroup {
            SettingsCard {
                SettingsField(label: t("sync_server"), text: $server, enabled: !busy, keyboard: .URL)
                SettingsField(
                    label: t("sync_email"), text: $email, enabled: !busy,
                    keyboard: .emailAddress, contentType: .username
                )
                if mode == .recover {
                    SettingsField(label: t("sync_recovery_key"), text: $recovery, enabled: !busy, secret: true)
                }
                SettingsField(
                    label: t(mode == .recover ? "sync_new_password" : "sync_password"), text: $password,
                    enabled: !busy, secret: true, contentType: mode == .signIn ? .password : .newPassword
                )
                if mode == .register {
                    SettingsField(label: t("ios_account_invite"), text: $invite, enabled: !busy, contentType: .oneTimeCode)
                }
            }
            SettingsNote(t("ios_account_connection"))
        }
        SettingsButton(title(of: mode), look: .primary, enabled: ready, action: submit)
        HStack(spacing: 0) {
            if mode == .signIn {
                SettingsTextButton(title(of: .register), enabled: !busy) { mode = .register }
                SettingsTextButton(title(of: .recover), enabled: !busy) { mode = .recover }
            } else {
                SettingsTextButton(title(of: .signIn), enabled: !busy) {
                    mode = .signIn
                    recovery = ""
                }
            }
        }
        .frame(maxWidth: .infinity)
        .padding(.top, 8)
        .onChange(of: defaultServer) { _, new in server = new }
    }

    /// The words of what the form does in a mode: on its main button and on the buttons that lead to it.
    private func title(of mode: Mode) -> String {
        switch mode {
        case .signIn: return t("sync_sign_in")
        case .register: return t("sync_create_account")
        case .recover: return t("sync_recover_account")
        }
    }

    private func submit() {
        let (password, recovery) = (self.password, self.recovery)
        self.password = ""
        self.recovery = ""
        onSubmit(mode, server, email, password, recovery, mode == .register ? invite : "")
    }
}

/// One field of a form in Settings: its label in small muted type over the text (and the `prompt` in the field while it is
/// empty); a tap anywhere in the row types in it. The account's sign-in and the proxy use it.
struct SettingsField: View {
    @Environment(\.sid) private var sid
    @FocusState private var focused: Bool
    let label: String
    @Binding var text: String
    var enabled = true
    var secret = false
    var keyboard = UIKeyboardType.default
    var contentType: UITextContentType?
    var prompt: String?

    var body: some View {
        SettingsStaticRow(minHeight: 60, dimmed: !enabled) {
            VStack(alignment: .leading, spacing: 0) {
                SettingsText(label, size: 12.5, color: sid.muted)
                    .accessibilityHidden(true)
                field
            }
            .frame(maxWidth: .infinity, alignment: .leading)
        }
        .contentShape(Rectangle())
        .onTapGesture { if enabled { focused = true } }
    }

    private var field: some View {
        Group {
            if secret {
                SecureField("", text: $text, prompt: prompt.map { Text($0).foregroundStyle(sid.muted) })
            } else {
                TextField("", text: $text, prompt: prompt.map { Text($0).foregroundStyle(sid.muted) })
            }
        }
        .focused($focused)
        .font(.system(size: 16))
        .foregroundStyle(sid.ink)
        .keyboardType(keyboard)
        .textContentType(contentType)
        .textInputAutocapitalization(.never)
        .autocorrectionDisabled()
        .disabled(!enabled)
        .accessibilityLabel(label)
    }
}
