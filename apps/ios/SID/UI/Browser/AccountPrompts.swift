import SwiftUI

/// The account's questions for this device, over everything like the other prompts: another device asks for the
/// account key (show the code, compare it, approve after Face ID), a deletion asked for on the website waits for this
/// device's yes, a sign-in asks Chrome's "Turn on sync?", and a first run offers to sign in. Each is a sheet while
/// `AccountApprovals` or the account holds it.
struct AccountPrompts: View {
    @EnvironmentObject private var store: BrowserStore

    var body: some View {
        AccountPromptsBody(approvals: store.account.approvals, account: store.account)
    }
}

private struct AccountPromptsBody: View {
    @EnvironmentObject private var store: BrowserStore
    @ObservedObject var approvals: AccountApprovals
    @ObservedObject var account: AccountController
    /// Chrome's first-run question was answered, or this device was signed in already: it is never asked again.
    @AppStorage("sid.account.firstRunAsked") private var firstRunAsked = false
    @State private var firstRun = false

    var body: some View {
        ZStack {
            if let request = approvals.request {
                JoinRequestSheet(approvals: approvals, request: request).id(request.id)
            } else if let deletion = approvals.deletion {
                DeletionRequestSheet(approvals: approvals).id(deletion.id)
            } else if account.askSync {
                TurnOnSyncSheet(account: account)
            } else if firstRun, account.view.email == nil, !store.state.privateMode, store.overlay == nil {
                FirstSignInSheet(onSignIn: { answerFirstRun(signIn: true) }, onSkip: { answerFirstRun(signIn: false) })
            }
        }
        .task {
            guard !firstRunAsked, syncEnabled() else { return }
            await account.resume()
            if account.view.email == nil { firstRun = true } else { firstRunAsked = true }
        }
    }

    /// Signing in opens the account's page, where Apple and Google are offered side by side.
    private func answerFirstRun(signIn: Bool) {
        firstRunAsked = true
        firstRun = false
        guard signIn else { return }
        store.settingsSection = .account
        store.overlay = .settings
    }
}

/// Chrome's first-run question, once: sign in to get everything on every device, or use Sid without an account.
/// Closing the sheet is "Continue without an account"; the account card atop Settings still offers it.
private struct FirstSignInSheet: View {
    @Environment(\.sid) private var sid
    let onSignIn: () -> Void
    let onSkip: () -> Void

    var body: some View {
        SidSheet(onDismiss: onSkip, label: t("ios_sync_promo_title")) {
            AccountSheetBody {
                SheetText(t("ios_sync_promo_title"), size: 20, weight: 700, spacing: -0.02)
                    .accessibilityAddTraits(.isHeader)
                SheetText(t("ios_sync_promo_body"), size: 14, color: sid.muted, lineHeight: 1.55)
            } buttons: {
                SheetButton(t("ios_sync_promo_button"), kind: .primary) { onSignIn() }
                SheetButton(t("ios_sync_first_skip")) { onSkip() }
            }
        }
    }
}

/// "Kim's iPhone asks to join your Sid account": show the code (then compare it), or refuse. Closing the sheet puts the
/// question off: another device of the account can still answer it.
private struct JoinRequestSheet: View {
    @Environment(\.sid) private var sid
    @ObservedObject var approvals: AccountApprovals
    let request: AccountApprovals.Request

    var body: some View {
        SidSheet(onDismiss: { approvals.later() }, label: t("ios_join_title")) {
            AccountSheetBody {
                SheetText(t("ios_join_title"), size: 20, weight: 700, spacing: -0.02)
                    .accessibilityAddTraits(.isHeader)
                SheetText(message, size: 14, color: sid.muted, lineHeight: 1.55)
                if case let .compare(code) = request.step {
                    AccountCode(code: code)
                }
                if let failure = approvals.failure {
                    SheetText(failure, size: 14, color: sid.danger, lineHeight: 1.55)
                }
            } buttons: {
                switch request.step {
                case .asked:
                    SheetButton(t("ios_join_show_code"), kind: .primary) { Task { await approvals.open() } }
                    SheetButton(t("ios_join_deny")) { Task { await approvals.deny() } }
                case .opening:
                    SheetButton(t("ios_join_deny")) { Task { await approvals.deny() } }
                case .compare:
                    SheetButton(t("ios_join_codes_match"), kind: .primary) { Task { await approvals.grant() } }
                    SheetButton(t("ios_join_codes_differ")) { Task { await approvals.deny() } }
                }
            }
        }
    }

    private var message: String {
        switch request.step {
        case .asked: t("ios_join_message", request.deviceName)
        case .opening: t("ios_join_opening", request.deviceName)
        case .compare: t("ios_join_compare", request.deviceName)
        }
    }
}

/// "Delete your Sid account?": someone signed in with Google on the website asked for it. Keep the account, or delete it
/// after Face ID. Closing the sheet puts it off until the next check.
private struct DeletionRequestSheet: View {
    @Environment(\.sid) private var sid
    @ObservedObject var approvals: AccountApprovals

    var body: some View {
        SidSheet(onDismiss: { approvals.deletionLater() }, label: t("ios_delete_request_title")) {
            AccountSheetBody {
                SheetText(t("ios_delete_request_title"), size: 20, weight: 700, spacing: -0.02)
                    .accessibilityAddTraits(.isHeader)
                SheetText(t("ios_delete_request_message"), size: 14, color: sid.muted, lineHeight: 1.55)
                if let failure = approvals.failure {
                    SheetText(failure, size: 14, color: sid.danger, lineHeight: 1.55)
                }
            } buttons: {
                SheetButton(t("ios_delete_request_keep"), kind: .primary) { Task { await approvals.keepAccount() } }
                SheetButton(t("ios_delete_request_delete"), kind: .danger) { Task { await approvals.deleteAccount() } }
            }
        }
    }
}

/// Chrome's "Turn on sync?" after a sign-in: everything syncs, or nothing yet (the switches wait in Settings). Closing
/// the sheet is "No thanks".
private struct TurnOnSyncSheet: View {
    @Environment(\.sid) private var sid
    let account: AccountController

    var body: some View {
        SidSheet(onDismiss: { Task { await account.answerSync(false) } }, label: t("ios_sync_question_title")) {
            AccountSheetBody {
                SheetText(t("ios_sync_question_title"), size: 20, weight: 700, spacing: -0.02)
                    .accessibilityAddTraits(.isHeader)
                SheetText(t("ios_sync_question_body"), size: 14, color: sid.muted, lineHeight: 1.55)
            } buttons: {
                SheetButton(t("ios_sync_question_yes"), kind: .primary) { Task { await account.answerSync(true) } }
                SheetButton(t("ios_sync_question_no")) { Task { await account.answerSync(false) } }
            }
        }
    }
}

/// The words of an account sheet over its buttons, spaced as the confirm sheets are.
private struct AccountSheetBody<Words: View, Buttons: View>: View {
    @ViewBuilder let words: () -> Words
    @ViewBuilder let buttons: () -> Buttons

    var body: some View {
        VStack(alignment: .leading, spacing: 8) { words() }
            .padding(EdgeInsets(top: 4, leading: 4, bottom: 6, trailing: 4))
            .frame(maxWidth: .infinity, alignment: .leading)
        VStack(spacing: 10) { buttons() }
            .padding(.top, 16)
    }
}

/// Six digits to compare between two devices, in two groups of three.
struct AccountCode: View {
    @Environment(\.sid) private var sid
    let code: String

    var body: some View {
        let digits = Array(code)
        let shown = digits.count == 6 ? String(digits[0..<3]) + " " + String(digits[3...]) : code
        Text(verbatim: shown)
            .font(.system(size: 34, weight: .semibold, design: .monospaced))
            .foregroundStyle(sid.ink)
            .frame(maxWidth: .infinity)
            .padding(.vertical, 12)
            .accessibilityLabel(Text(verbatim: digits.map(String.init).joined(separator: " ")))
    }
}
