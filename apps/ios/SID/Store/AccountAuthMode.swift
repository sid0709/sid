import Foundation

extension AccountController {
    /// What the email and password form does: sign in, make an account, or get back in with the recovery key.
    enum AuthMode: String, CaseIterable, Sendable {
        case signIn, register, recover

        var title: String {
            switch self {
            case .signIn: t("ios_account_sign_in")
            case .register: t("ios_account_register")
            case .recover: t("ios_account_recover")
            }
        }
    }
}
