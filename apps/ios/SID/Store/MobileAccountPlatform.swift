import Foundation
import Security
import UIKit

/// Sid account requests use their own session. A server cannot redirect credentials to another host.
final class AccountHTTP: NSObject, MobileAccountTransport, URLSessionTaskDelegate, @unchecked Sendable {
    private lazy var session: URLSession = {
        let configuration = URLSessionConfiguration.ephemeral
        configuration.httpShouldSetCookies = false
        configuration.httpCookieStorage = nil
        configuration.urlCredentialStorage = nil
        configuration.urlCache = nil
        return URLSession(configuration: configuration, delegate: self, delegateQueue: nil)
    }()
    private let sessionLock = NSLock()

    func request(request: MobileAccountRequest) throws -> MobileAccountResponse {
        guard let url = URL(string: request.url) else { throw SyncError.Unavailable }
        let seconds = Double(request.timeoutSeconds)
        var call = URLRequest(url: url, cachePolicy: .reloadIgnoringLocalCacheData, timeoutInterval: seconds)
        call.httpMethod = request.method
        call.allHTTPHeaderFields = request.headers
        call.httpShouldHandleCookies = false
        if !request.body.isEmpty { call.httpBody = request.body }
        let completion = AccountHTTPResult()
        let client = sessionLock.withLock { session }
        let task = client.dataTask(with: call) { bytes, response, _ in
            defer { completion.ready.signal() }
            guard let response = response as? HTTPURLResponse, let bytes,
                  bytes.count <= 128 * 1024 * 1024,
                  let status = UInt16(exactly: response.statusCode) else { return }
            let headers = response.allHeaderFields.reduce(into: [String: String]()) { values, header in
                if let key = header.key as? String, let value = header.value as? String {
                    values[key] = value
                }
            }
            completion.set(MobileAccountResponse(status: status, headers: headers, body: bytes))
        }
        task.resume()
        guard completion.ready.wait(timeout: .now() + seconds) == .success else {
            task.cancel()
            throw SyncError.Unavailable
        }
        guard let response = completion.get() else { throw SyncError.Unavailable }
        return response
    }

    func urlSession(
        _ session: URLSession,
        task: URLSessionTask,
        willPerformHTTPRedirection response: HTTPURLResponse,
        newRequest request: URLRequest,
        completionHandler: @escaping @Sendable (URLRequest?) -> Void
    ) {
        completionHandler(nil)
    }
}

private final class AccountHTTPResult: @unchecked Sendable {
    let ready = DispatchSemaphore(value: 0)
    private let lock = NSLock()
    private var result: MobileAccountResponse?

    func set(_ result: MobileAccountResponse) { lock.withLock { self.result = result } }
    func get() -> MobileAccountResponse? { lock.withLock { result } }
}

final class AccountKeychain: MobileAccountSecrets, Sendable {
    private let service = (Bundle.main.bundleIdentifier ?? "org.sid.browser") + ".account"

    private var query: [String: Any] {
        [
            kSecClass as String: kSecClassGenericPassword,
            kSecAttrService as String: service,
            kSecAttrAccount as String: "profile",
        ]
    }

    func load() throws -> Data {
        var request = query
        request[kSecReturnData as String] = true
        request[kSecMatchLimit as String] = kSecMatchLimitOne
        var found: CFTypeRef?
        let status = SecItemCopyMatching(request as CFDictionary, &found)
        if status == errSecItemNotFound { return Data() }
        guard status == errSecSuccess, let data = found as? Data else { throw SyncError.Unavailable }
        return data
    }

    func save(bytes: Data) throws {
        if bytes.isEmpty {
            let status = SecItemDelete(query as CFDictionary)
            guard status == errSecSuccess || status == errSecItemNotFound else { throw SyncError.Unavailable }
            return
        }
        let update = [kSecValueData as String: bytes]
        let status = SecItemUpdate(query as CFDictionary, update as CFDictionary)
        if status == errSecSuccess { return }
        guard status == errSecItemNotFound else { throw SyncError.Unavailable }
        var add = query
        add[kSecValueData as String] = bytes
        add[kSecAttrAccessible as String] = kSecAttrAccessibleAfterFirstUnlockThisDeviceOnly
        guard SecItemAdd(add as CFDictionary, nil) == errSecSuccess else { throw SyncError.Unavailable }
    }
}

@MainActor
final class SendTabActivity: UIActivity {
    private let send: @MainActor @Sendable () -> Void

    init(send: @escaping @MainActor @Sendable () -> Void) {
        self.send = send
        super.init()
    }

    override var activityType: UIActivity.ActivityType? { .init("org.sid.browser.send-tab") }
    override var activityTitle: String? { t("menu_send_to_device") }
    override var activityImage: UIImage? { UIImage(systemName: "paperplane") }

    override func canPerform(withActivityItems activityItems: [Any]) -> Bool {
        activityItems.contains { item in
            guard let url = item as? URL else { return false }
            return isWebPage(address: url.absoluteString)
        }
    }

    override func perform() {
        activityDidFinish(true)
        DispatchQueue.main.asyncAfter(deadline: .now() + 0.35, execute: send)
    }
}
