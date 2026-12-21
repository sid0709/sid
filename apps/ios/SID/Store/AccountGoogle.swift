import Foundation

/// Signing in to a Sid account with Google on iPhone and iPad (`sid-server/docs/federated-sign-in.md` 4.1–4.4). Google
/// says who the person is; the account key comes only from another device of the account (the person matches the six
/// digits both show), the recovery key, or the account's password. What it led to is `state`; once this device holds the
/// key, `onSignedIn` hands over to the account controller, with the recovery key to show when this device made the keys.
@MainActor
final class AccountGoogle: ObservableObject {
    enum State: Equatable {
        case idle
        /// No Sid account uses this Google account yet: the person may make one.
        case offer(email: String?)
        /// This device is in the account without the key.
        case waiting(Waiting)
    }

    struct Waiting: Equatable {
        var email: String?
        var password: Bool
        var recovery: Bool
        /// The six digits to compare, once another device opened the request.
        var code: String?
        /// Set when the request ended without the key (the person may ask again or take another way).
        var ended: Ended?
    }

    enum Ended: Equatable { case denied, expired, unreachable }

    @Published private(set) var state = State.idle
    @Published private(set) var busy = false
    @Published var failure: String?

    /// Sid's iOS client in Google Cloud (`SID_GOOGLE_IOS_CLIENT_ID`, Common.xcconfig). Without one the button hides.
    static var clientID: String {
        ((Bundle.main.object(forInfoDictionaryKey: "SIDGoogleClientID") as? String) ?? "")
            .trimmingCharacters(in: .whitespaces)
    }

    static var available: Bool { clientID.hasSuffix(".apps.googleusercontent.com") }

    /// Sign in with Apple is in this build's signature (a paid team's).
    static var appleAvailable: Bool { SidCapabilities.signInWithApple }

    var onSignedIn: (@MainActor (_ recoveryKey: String?) async -> Void)?

    private let account: MobileAccount
    private let web = GoogleWebSignIn()
    private let apple = AppleIDSignIn()
    private var waiter: Task<Void, Never>?

    init(account: MobileAccount) {
        self.account = account
    }

    /// Google's page, then what it led to.
    func signIn(server: String) async {
        guard !busy else { return }
        busy = true
        defer { busy = false }
        failure = nil
        let account = self.account
        let client = Self.clientID
        do {
            let start = try await Task.detached { try account.googleBegin(server: server, clientId: client) }.value
            let back = try await web.run(start)
            let outcome = try await Task.detached { try account.googleFinish(callbackUrl: back) }.value
            await take(outcome)
        } catch GoogleWebSignIn.Failure.cancelled {
            account.googleCancel()
        } catch {
            account.googleCancel()
            failure = AccountGoogle.message(error)
        }
    }

    /// Apple's sheet, then what it led to: the same as with Google (`sid-server/docs/federated-sign-in.md` 4.9).
    func signInWithApple(server: String) async {
        guard !busy else { return }
        busy = true
        defer { busy = false }
        failure = nil
        let account = self.account
        do {
            let nonce = try await Task.detached { try account.appleBegin(server: server) }.value
            let answer = try await apple.run(nonce: nonce)
            let outcome = try await Task.detached {
                try account.appleFinish(identityToken: answer.identityToken, authorizationCode: answer.authorizationCode)
            }.value
            await take(outcome)
        } catch AppleIDSignIn.Failure.cancelled {
            account.appleCancel()
        } catch {
            account.appleCancel()
            failure = AccountGoogle.message(error)
        }
    }

    /// A fresh Sign in with Apple to the signed-in account, then its deletion; the server revokes Apple's tokens. True
    /// when the account is gone.
    func deleteAccountWithApple() async -> Bool {
        guard !busy else { return false }
        busy = true
        defer { busy = false }
        failure = nil
        let account = self.account
        do {
            let nonce = try await Task.detached { try account.appleReauthBegin() }.value
            let answer = try await apple.run(nonce: nonce)
            try await Task.detached {
                try account.deleteAccountWithApple(
                    identityToken: answer.identityToken, authorizationCode: answer.authorizationCode
                )
            }.value
            return true
        } catch AppleIDSignIn.Failure.cancelled {
            account.appleCancel()
        } catch {
            account.appleCancel()
            failure = AccountGoogle.message(error)
        }
        return false
    }

    /// Makes the account the sign-in offered. A refused invite leaves the offer on screen to try again.
    func create(invite: String) async {
        guard !busy, case .offer = state else { return }
        busy = true
        defer { busy = false }
        await make(invite: invite)
    }

    private func make(invite: String) async {
        failure = nil
        let account = self.account
        do {
            let key = try await Task.detached { try account.googleCreate(invite: invite) }.value
            state = .idle
            await onSignedIn?(key)
        } catch {
            failure = AccountGoogle.message(error)
        }
    }

    func unlock(recoveryKey: String) async {
        await unlock { account in try account.unlockWithRecoveryKey(recoveryKey: recoveryKey) }
    }

    func unlock(password: String) async {
        await unlock { account in try account.unlockWithPassword(password: password) }
    }

    /// Asks the other devices again, after a request ended.
    func askAgain() async {
        guard case var .waiting(waiting) = state else { return }
        waiting.code = nil
        waiting.ended = nil
        state = .waiting(waiting)
        await requestKey()
    }

    /// Leaves the sign-in: the device leaves the account, nothing is kept.
    func cancel() async {
        waiter?.cancel()
        waiter = nil
        state = .idle
        failure = nil
        let account = self.account
        _ = try? await Task.detached { try account.providerCancel() }.value
    }

    /// A fresh Google sign-in to the signed-in account's identity, then the account's deletion (an account without a
    /// password proves its owner this way). True when the account is gone.
    func deleteAccount() async -> Bool {
        guard !busy else { return false }
        busy = true
        defer { busy = false }
        failure = nil
        let account = self.account
        let client = Self.clientID
        do {
            let start = try await Task.detached { try account.googleReauthBegin(clientId: client) }.value
            let back = try await web.run(start)
            try await Task.detached { try account.deleteAccountWithGoogle(callbackUrl: back) }.value
            return true
        } catch GoogleWebSignIn.Failure.cancelled {
            account.googleCancel()
        } catch {
            account.googleCancel()
            failure = AccountGoogle.message(error)
        }
        return false
    }

    /// How the signed-in account signs in (whether it has a password), or nil when the server cannot say now.
    func signInMethods() async -> MobileSignInMethods? {
        let account = self.account
        return try? await Task.detached { try account.signInMethods() }.value
    }

    private func take(_ outcome: MobileProviderOutcome) async {
        switch outcome {
        case let .signUp(email):
            // Chrome's way: a first sign-in makes the account at once. The offer, with its invite field, stays on
            // screen only when the server asks for an invite or the making failed.
            state = .offer(email: email)
            await make(invite: "")
        case let .signedIn(recoveryKey):
            state = .idle
            await onSignedIn?(recoveryKey)
        case let .waiting(email, password, recovery):
            state = .waiting(Waiting(email: email, password: password, recovery: recovery, code: nil, ended: nil))
            await requestKey()
        }
    }

    private func unlock(_ work: @escaping @Sendable (MobileAccount) throws -> Void) async {
        guard !busy, case .waiting = state else { return }
        busy = true
        defer { busy = false }
        failure = nil
        let account = self.account
        do {
            try await Task.detached { try work(account) }.value
            waiter?.cancel()
            waiter = nil
            state = .idle
            await onSignedIn?(nil)
        } catch {
            failure = AccountGoogle.message(error)
        }
    }

    /// Asks the account's other devices for the key and follows the request until it is granted or over.
    private func requestKey() async {
        waiter?.cancel()
        let account = self.account
        do {
            try await Task.detached { try account.joinRequest() }.value
        } catch {
            failure = AccountGoogle.message(error)
            return
        }
        waiter = Task { [weak self] in
            var failures = 0
            while !Task.isCancelled {
                let progress: MobileJoinProgress
                do {
                    progress = try await Task.detached { try account.joinWait(waitSeconds: 20) }.value
                    failures = 0
                } catch {
                    failures += 1
                    if failures > 5 {
                        self?.end(.unreachable)
                        return
                    }
                    try? await Task.sleep(for: .seconds(2))
                    continue
                }
                guard let self, !Task.isCancelled else { return }
                switch progress {
                case .waiting:
                    continue
                case let .code(code):
                    self.show(code: code)
                case .joined:
                    self.waiter = nil
                    self.state = .idle
                    await self.onSignedIn?(nil)
                    return
                case .denied:
                    self.end(.denied)
                    return
                case .expired:
                    self.end(.expired)
                    return
                }
            }
        }
    }

    private func show(code: String) {
        guard case var .waiting(waiting) = state else { return }
        waiting.code = code
        state = .waiting(waiting)
    }

    private func end(_ how: Ended) {
        guard case var .waiting(waiting) = state else { return }
        waiting.code = nil
        waiting.ended = how
        state = .waiting(waiting)
    }

    static func message(_ error: Error) -> String {
        switch error as? SyncError {
        case .some(.Unavailable): t("sync_send_error_unavailable")
        case .some(.NotSignedIn): t("sync_send_error_not_signed_in")
        case let .some(.Failed(reason)) where reason == "RegistrationClosed": t("ios_account_closed")
        case let .some(.Failed(reason)) where reason == "EmailTaken": t("ios_google_email_taken")
        case let .some(.Failed(reason)) where reason == "InvalidCredentials" || reason == "Invalid":
            t("ios_google_wrong_key")
        default: t("ios_account_failed")
        }
    }
}
