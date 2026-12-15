import UIKit

/// What SwiftUI has no form for: the push token APNs gives the app, and a push that wakes it (`AccountPush`).
@MainActor
final class SidAppDelegate: NSObject, UIApplicationDelegate {
    func application(_ application: UIApplication, didRegisterForRemoteNotificationsWithDeviceToken deviceToken: Data) {
        AccountPush.shared.received(token: deviceToken)
    }

    func application(_ application: UIApplication, didFailToRegisterForRemoteNotificationsWithError error: Error) {
        AccountPush.shared.failed(error)
    }

    func application(
        _ application: UIApplication, didReceiveRemoteNotification userInfo: [AnyHashable: Any]
    ) async -> UIBackgroundFetchResult {
        await AccountPush.shared.wake(userInfo)
    }
}
