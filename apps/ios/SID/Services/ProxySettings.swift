import Foundation
import Network
import Security
import WebKit

/// How the proxy is spoken to: HTTP (a CONNECT tunnel for every page, secure or not) or SOCKS5.
enum ProxyKind: String, CaseIterable, Hashable {
    case http, socks5

    var label: String {
        switch self {
        case .http: return "HTTP"
        case .socks5: return "SOCKS5"
        }
    }
}

/// The proxy pages go through, as the person set it in Settings. It is kept in the app's defaults (the password in the
/// Keychain, on this device only) and put on every website data store the app browses with
/// (`WKWebsiteDataStore.proxyConfigurations`, iOS 17): the regular pages', the private tabs', and the link previews'. The
/// requests made for pages outside a web view go through it as well (`routed`, `session`): files saved from a page, and
/// search suggestions. When it cannot be reached a page does not load, rather than go around it. Sid's own requests (sync,
/// updates of the blocking lists) do not go through it.
@MainActor
final class ProxyPrefs: ObservableObject {
    static let shared = ProxyPrefs()

    @Published var enabled: Bool { didSet { changed() } }
    @Published var kind: ProxyKind { didSet { changed() } }
    /// The server as typed: an IP address or a host name; a port typed after it ("10.0.0.2:3128") counts when the port
    /// field is empty.
    @Published var host: String { didSet { changed() } }
    @Published var port: String { didSet { changed() } }
    @Published var username: String { didSet { changed() } }
    @Published var password: String {
        didSet {
            ProxyKeychain.write(password)
            changed()
        }
    }

    /// The proxy in use, as it is put on the stores: nil when it is off, or has no address or port.
    private struct Setting: Equatable {
        let kind: ProxyKind
        let server: String
        let port: UInt16
        let username: String
        let password: String
    }

    /// The data stores the proxy is put on. Weak: a private set's store goes when its last tab closes.
    private let stores = NSHashTable<WKWebsiteDataStore>.weakObjects()
    /// What was put on the stores last, so that typing in the fields of a proxy that is off, or a change that comes back
    /// to the same, leaves their connections alone.
    private var applied: Setting?
    /// The change waiting to be put on the stores: typing waits for a pause, rather than reach for a proxy at each key.
    private var pending: Task<Void, Never>?
    private var routedSession: (setting: Setting, session: URLSession)?
    private let defaults = UserDefaults.standard

    private init() {
        enabled = defaults.bool(forKey: Keys.enabled)
        kind = ProxyKind(rawValue: defaults.string(forKey: Keys.kind) ?? "") ?? .http
        host = defaults.string(forKey: Keys.host) ?? ""
        port = defaults.string(forKey: Keys.port) ?? ""
        username = defaults.string(forKey: Keys.username) ?? ""
        password = ProxyKeychain.read()
        applied = setting
    }

    private enum Keys {
        static let enabled = "sid.proxy.enabled"
        static let kind = "sid.proxy.kind"
        static let host = "sid.proxy.host"
        static let port = "sid.proxy.port"
        static let username = "sid.proxy.username"
    }

    /// The address field taken apart: the server, without what a pasted address may carry around it (a scheme, a path,
    /// the brackets of an IPv6 address), and the port typed after it, if any.
    private var address: (server: String, port: String) {
        var text = host.trimmingCharacters(in: .whitespacesAndNewlines)
        if let range = text.range(of: "://") { text = String(text[range.upperBound...]) }
        if let slash = text.firstIndex(of: "/") { text = String(text[..<slash]) }
        if text.hasPrefix("["), let close = text.firstIndex(of: "]") {
            let after = text[text.index(after: close)...]
            return (String(text[text.index(after: text.startIndex)..<close]), after.hasPrefix(":") ? String(after.dropFirst()) : "")
        }
        let parts = text.split(separator: ":", omittingEmptySubsequences: false)
        if parts.count == 2 { return (String(parts[0]), String(parts[1])) }
        return (text, "")
    }

    /// The server's address, as it is connected to.
    var server: String { address.server }

    /// The port as a number from 1 to 65535: the port field's, or the one typed after the address when that is empty.
    var portNumber: UInt16? {
        let typed = port.trimmingCharacters(in: .whitespaces)
        guard let number = UInt16(typed.isEmpty ? address.port : typed), number > 0 else { return nil }
        return number
    }

    /// Whether there is enough to reach a proxy: an address and a port.
    var complete: Bool { !server.isEmpty && portNumber != nil }

    /// What the Settings list says of it: off, the kind and the address, or that the address is missing.
    var summary: String {
        guard enabled else { return t("common_off") }
        guard let setting else { return t("ios_proxy_no_address") }
        let shown = setting.server.contains(":") ? "[\(setting.server)]" : setting.server
        return "\(setting.kind.label) · \(shown):\(setting.port)"
    }

    private var setting: Setting? {
        guard enabled, let number = portNumber, !server.isEmpty else { return nil }
        return Setting(kind: kind, server: server, port: number, username: username, password: password)
    }

    /// The proxy as the system takes it: nil when none is in use.
    private var proxyConfiguration: ProxyConfiguration? {
        guard let setting, let port = NWEndpoint.Port(rawValue: setting.port) else { return nil }
        let endpoint = NWEndpoint.hostPort(host: NWEndpoint.Host(setting.server), port: port)
        var configuration: ProxyConfiguration
        switch setting.kind {
        case .http: configuration = ProxyConfiguration(httpCONNECTProxy: endpoint, tlsOptions: nil)
        case .socks5: configuration = ProxyConfiguration(socksv5Proxy: endpoint)
        }
        if !setting.username.isEmpty { configuration.applyCredential(username: setting.username, password: setting.password) }
        // A proxy that cannot be reached stops the page: going around it would show the person's own address.
        configuration.allowFailover = false
        return configuration
    }

    /// Puts the proxy on `store` from now on, and returns it.
    @discardableResult
    func attached(_ store: WKWebsiteDataStore) -> WKWebsiteDataStore {
        if !stores.contains(store) {
            stores.add(store)
            put(on: store)
        }
        return store
    }

    /// `configuration` with the proxy on it, when one is in use: for a request made for a page outside its web view.
    func routed(_ configuration: URLSessionConfiguration) -> URLSessionConfiguration {
        if let proxy = proxyConfiguration { configuration.proxyConfigurations = [proxy] }
        return configuration
    }

    /// The session for short requests made for the pages (search suggestions): one through the proxy when one is in use,
    /// else the shared session.
    var session: URLSession {
        guard let setting else {
            routedSession?.session.finishTasksAndInvalidate()
            routedSession = nil
            return .shared
        }
        if let routedSession, routedSession.setting == setting { return routedSession.session }
        routedSession?.session.finishTasksAndInvalidate()
        let session = URLSession(configuration: routed(.default))
        routedSession = (setting, session)
        return session
    }

    private func changed() {
        defaults.set(enabled, forKey: Keys.enabled)
        defaults.set(kind.rawValue, forKey: Keys.kind)
        defaults.set(host, forKey: Keys.host)
        defaults.set(port, forKey: Keys.port)
        defaults.set(username, forKey: Keys.username)
        pending?.cancel()
        pending = Task { [weak self] in
            try? await Task.sleep(for: .milliseconds(400))
            guard !Task.isCancelled else { return }
            self?.apply()
        }
    }

    /// Puts the proxy as it is set now on every store the app browses with, if it changed.
    private func apply() {
        let now = setting
        guard now != applied else { return }
        applied = now
        for store in stores.allObjects { put(on: store) }
    }

    private func put(on store: WKWebsiteDataStore) {
        let wanted = proxyConfiguration.map { [$0] } ?? []
        // A store that never had a proxy is left as it is.
        if wanted.isEmpty && store.proxyConfigurations.isEmpty { return }
        store.proxyConfigurations = wanted
    }
}

/// The proxy's password in the Keychain: one item of this app, readable after the first unlock, never synced.
private enum ProxyKeychain {
    private static let query: [String: Any] = [
        kSecClass as String: kSecClassGenericPassword,
        kSecAttrService as String: "sid.proxy",
        kSecAttrAccount as String: "password",
    ]

    static func read() -> String {
        var search = query
        search[kSecReturnData as String] = true
        search[kSecMatchLimit as String] = kSecMatchLimitOne
        var found: CFTypeRef?
        guard SecItemCopyMatching(search as CFDictionary, &found) == errSecSuccess, let data = found as? Data else { return "" }
        return String(data: data, encoding: .utf8) ?? ""
    }

    static func write(_ password: String) {
        SecItemDelete(query as CFDictionary)
        guard !password.isEmpty else { return }
        var item = query
        item[kSecValueData as String] = Data(password.utf8)
        item[kSecAttrAccessible as String] = kSecAttrAccessibleAfterFirstUnlockThisDeviceOnly
        SecItemAdd(item as CFDictionary, nil)
    }
}
