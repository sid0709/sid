import Foundation

/// What the team that signed this build may do, as the build says: `SID_CAPABILITIES` in Common.xcconfig (set in
/// Local.xcconfig), written into Info.plist as `SIDCapabilities`. Build.xcconfig picks the entitlements file by the same
/// setting, so the app never offers what its signature lacks:
/// - `none`, a free personal team: no push, no default browser, no passkeys;
/// - `push`, a paid team: push notifications wake the app for a tab sent from another device;
/// - `browser`, once Apple has granted the team the default-browser entitlement: push too, and Sid can be the default
///   browser, and WebKit answers pages' passkey and security-key requests (WebAuthn) for any site.
enum SidCapabilities {
    enum Level: Int, Comparable {
        case none, push, browser

        /// The level a build setting names; anything else (an unset `$(SID_CAPABILITIES)`, a typo) is `none`.
        init(name: String?) {
            switch name?.trimmingCharacters(in: .whitespaces).lowercased() {
            case "push": self = .push
            case "browser": self = .browser
            default: self = .none
            }
        }

        static func < (lhs: Level, rhs: Level) -> Bool { lhs.rawValue < rhs.rawValue }
    }

    static let level = Level(name: Bundle.main.object(forInfoDictionaryKey: "SIDCapabilities") as? String)

    /// The app may ask APNs for a token and the server may wake it.
    static var push: Bool { level >= .push }
    /// Sign in with Apple is in the signature (a paid team's, with push): the account page offers it.
    static var signInWithApple: Bool { level >= .push }
    /// The default-browser entitlement is in the signature: Sid can be the default browser, and passkeys work.
    static var browser: Bool { level >= .browser }
    static var passkeys: Bool { browser }
}
