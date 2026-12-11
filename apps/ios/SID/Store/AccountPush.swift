import UIKit
import UserNotifications

/// Push for sent tabs (APNs), in builds whose team may use it (`SidCapabilities.push`).
///
/// While the person is signed in to a Sid account and has received tabs announced (the switch under Sid Account), the app
/// asks APNs for a token and the account hands it to the server; with the switch off, or signed out, it takes it back.
/// A tab sent to this device then makes the server send a push in the app's own words (`ios_push_title`,
/// `ios_push_body`, named by key) and with no content, so it shows at once, even when Sid is not running, and the server
/// and Apple learn nothing of the tab. When iOS also wakes Sid for it (`content-available`), the account reads its inbox
/// and puts a notification with the page's own name in place of the plain one. A tap on either opens the tab.
@MainActor
final class AccountPush {
    static let shared = AccountPush()
    /// The key the server puts beside `aps` in every push of Sid's, with the value `inbox`.
    nonisolated static let marker = "sid"

    /// This install's token, once APNs has given it (hex).
    private(set) var token: String?
    private weak var account: AccountController?

    func attach(_ account: AccountController) {
        self.account = account
    }

    /// Asks APNs for the token. iOS answers at each launch, at once when it already has one.
    func register() {
        guard SidCapabilities.push else { return }
        UIApplication.shared.registerForRemoteNotifications()
    }

    func received(token data: Data) {
        token = Self.hex(data)
        account?.pushTokenArrived()
    }

    /// No token (no network, or a build signed without the capability): sent tabs still arrive at the next sync.
    func failed(_ error: Error) {
        token = nil
    }

    /// iOS woke the app for a push. One of Sid's makes the account read its inbox; the answer says whether a tab came.
    func wake(_ userInfo: [AnyHashable: Any]) async -> UIBackgroundFetchResult {
        guard Self.isSentTab(userInfo) else { return .noData }
        // A push can start the app before the store (and its account) is made: wait a little for it.
        for _ in 0 ..< 50 where account == nil {
            try? await Task.sleep(for: .milliseconds(100))
        }
        guard let account else { return .failed }
        return await account.pushWake() ? .newData : .noData
    }

    /// Takes away the plain notifications the server's pushes showed, once the inbox is read and the tabs announced by
    /// name (or opened).
    static func removePlainNotifications() async {
        let center = UNUserNotificationCenter.current()
        let plain = await center.deliveredNotifications()
            .filter { isSentTab($0.request.content.userInfo) }
            .map(\.request.identifier)
        if !plain.isEmpty { center.removeDeliveredNotifications(withIdentifiers: plain) }
    }

    nonisolated static func hex(_ data: Data) -> String {
        data.map { String(format: "%02x", $0) }.joined()
    }

    nonisolated static func isSentTab(_ userInfo: [AnyHashable: Any]) -> Bool {
        (userInfo[marker] as? String) == "inbox"
    }
}
