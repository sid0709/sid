import Foundation
import Security

/// What the person set for the agent (docs/agent-core.md H4.5): the provider of their model key and the models in the
/// app's defaults, the key itself in the Keychain (this device only). A blank driving model is Sid's default
/// (`defaultAgentModel()`), a blank decision model the provider's own. The agent reads them when a run begins.
@MainActor
final class AgentPrefs: ObservableObject {
    static let shared = AgentPrefs()

    @Published var provider: MobileKeyProvider { didSet { changed() } }
    @Published var key: String {
        didSet {
            AgentKeychain.write(key.trimmingCharacters(in: .whitespacesAndNewlines))
            changed()
        }
    }
    @Published var drivingModel: String { didSet { changed() } }
    @Published var decisionModel: String { didSet { changed() } }

    /// Told when the settings change, so that the next run uses them.
    var onChange: (() -> Void)?

    private let defaults = UserDefaults.standard

    private init() {
        provider = defaults.string(forKey: Keys.provider) == "openai" ? .openAi : .openRouter
        key = AgentKeychain.read()
        drivingModel = defaults.string(forKey: Keys.driving) ?? ""
        decisionModel = defaults.string(forKey: Keys.decision) ?? ""
    }

    private enum Keys {
        static let provider = "sid.agent.provider"
        static let driving = "sid.agent.driving"
        static let decision = "sid.agent.decision"
    }

    /// Whether the agent has a key to run on.
    var hasKey: Bool { !key.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty }

    /// The settings as the agent takes them.
    var settings: MobileAgentSettings {
        MobileAgentSettings(
            provider: provider, key: key.trimmingCharacters(in: .whitespacesAndNewlines), server: nil,
            drivingModel: drivingModel.trimmingCharacters(in: .whitespacesAndNewlines),
            decisionModel: decisionModel.trimmingCharacters(in: .whitespacesAndNewlines), language: "")
    }

    private func changed() {
        defaults.set(provider == .openAi ? "openai" : "openrouter", forKey: Keys.provider)
        defaults.set(drivingModel, forKey: Keys.driving)
        defaults.set(decisionModel, forKey: Keys.decision)
        onChange?()
    }
}

/// The model key in the Keychain: readable after the first unlock, never synced or backed up to another device.
private enum AgentKeychain {
    private static let query: [String: Any] = [
        kSecClass as String: kSecClassGenericPassword,
        kSecAttrService as String: "sid.agent",
        kSecAttrAccount as String: "key",
    ]

    static func read() -> String {
        var search = query
        search[kSecReturnData as String] = true
        search[kSecMatchLimit as String] = kSecMatchLimitOne
        var found: CFTypeRef?
        guard SecItemCopyMatching(search as CFDictionary, &found) == errSecSuccess, let data = found as? Data else { return "" }
        return String(data: data, encoding: .utf8) ?? ""
    }

    static func write(_ key: String) {
        SecItemDelete(query as CFDictionary)
        guard !key.isEmpty else { return }
        var item = query
        item[kSecValueData as String] = Data(key.utf8)
        item[kSecAttrAccessible as String] = kSecAttrAccessibleAfterFirstUnlockThisDeviceOnly
        SecItemAdd(item as CFDictionary, nil)
    }
}
