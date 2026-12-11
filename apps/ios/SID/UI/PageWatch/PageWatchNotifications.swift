import UIKit
import UserNotifications

/// The notifications of watched pages, and the app's notification delegate. A tap on one opens the page in a regular tab
/// (through `IntentRouter`, which waits while the app starts). Only these notifications show while Sid is in front; the
/// others (a tab sent from another device) keep the system's default, which is to show nothing then, as before. A tap on a
/// sent tab's notification opens it too: the one Sid wrote names the tab, the server's plain push opens the newest.
final class WatchNotifications: NSObject, UNUserNotificationCenterDelegate {
    static let shared = WatchNotifications()
    /// Posted with the watch's id when its notification is opened.
    static let opened = Notification.Name("sid.watch.opened")
    private static let prefix = "sid.watch."
    private static let addressKey = "sid.watch.address"
    private static let idKey = "sid.watch.id"

    /// Becomes the delegate of the notification center: call it while the app starts, before it has finished launching.
    func install() {
        UNUserNotificationCenter.current().delegate = self
    }

    /// Asks once for leave to show notifications (iOS asks the person only the first time).
    static func askPermission() async {
        _ = try? await UNUserNotificationCenter.current().requestAuthorization(options: [.alert, .sound])
    }

    /// Says that `page` changed, when notifications are allowed (Settings lists the change either way).
    static func announce(_ page: WatchedPage) async {
        let center = UNUserNotificationCenter.current()
        let status = await center.notificationSettings().authorizationStatus
        guard status == .authorized || status == .provisional || status == .ephemeral else { return }
        let content = UNMutableNotificationContent()
        content.title = t("ios_watch_notify_title")
        if let part = page.part {
            content.body = t("ios_watch_notify_part", part.label, page.name)
        } else {
            content.body = t("ios_watch_notify_page", page.name)
        }
        content.sound = .default
        content.threadIdentifier = "sid.watch"
        content.userInfo = [addressKey: page.address, idKey: page.id.uuidString]
        try? await center.add(UNNotificationRequest(identifier: prefix + page.id.uuidString, content: content, trigger: nil))
    }

    func userNotificationCenter(
        _ center: UNUserNotificationCenter, willPresent notification: UNNotification,
        withCompletionHandler completionHandler: @escaping (UNNotificationPresentationOptions) -> Void
    ) {
        completionHandler(notification.request.identifier.hasPrefix(Self.prefix) ? [.banner, .list, .sound] : [])
    }

    func userNotificationCenter(
        _ center: UNUserNotificationCenter, didReceive response: UNNotificationResponse,
        withCompletionHandler completionHandler: @escaping () -> Void
    ) {
        let info = response.notification.request.content.userInfo
        if response.actionIdentifier == UNNotificationDefaultActionIdentifier, let address = info[AccountController.tabAddressKey] as? String {
            let id = info[AccountController.tabIdKey] as? String
            Task { @MainActor in
                if let id { NotificationCenter.default.post(name: AccountController.tabOpened, object: id) }
                IntentRouter.shared.send(host: "open", query: ["url": address])
            }
        } else if response.actionIdentifier == UNNotificationDefaultActionIdentifier, AccountPush.isSentTab(info) {
            Task { @MainActor in NotificationCenter.default.post(name: AccountController.plainPushOpened, object: nil) }
        } else if response.actionIdentifier == UNNotificationDefaultActionIdentifier, let address = info[Self.addressKey] as? String {
            let id = (info[Self.idKey] as? String).flatMap(UUID.init(uuidString:))
            Task { @MainActor in
                if let id { NotificationCenter.default.post(name: Self.opened, object: id) }
                IntentRouter.shared.send(host: "open", query: ["url": address])
            }
        }
        completionHandler()
    }
}
