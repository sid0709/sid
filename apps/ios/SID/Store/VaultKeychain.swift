import Foundation
import Security

/// The Keychain items the vault is made of: one generic password per record, its id as the account and the record, written
/// as JSON, as the data. Items can be read only while the device is unlocked, never leave this device (no iCloud Keychain,
/// no backup that restores onto another one), and belong to this app alone.
enum VaultKeychain {
    private static func service(_ kind: VaultKind) -> String {
        (Bundle.main.bundleIdentifier ?? "org.sid.browser") + ".vault." + kind.rawValue
    }

    private static func query(_ kind: VaultKind, id: UUID? = nil) -> [String: Any] {
        var found: [String: Any] = [
            kSecClass as String: kSecClassGenericPassword,
            kSecAttrService as String: service(kind),
            kSecAttrSynchronizable as String: false,
        ]
        if let id { found[kSecAttrAccount as String] = id.uuidString }
        return found
    }

    /// Writes a record, a new one or the new state of one that is kept. False when the Keychain refused.
    @discardableResult
    static func save<Record: VaultRecord>(_ record: Record) -> Bool {
        guard let data = try? JSONEncoder().encode(record) else { return false }
        let match = query(Record.kind, id: record.id)
        let status = SecItemUpdate(match as CFDictionary, [kSecValueData as String: data] as CFDictionary)
        if status == errSecItemNotFound {
            var add = match
            add[kSecValueData as String] = data
            add[kSecAttrAccessible as String] = kSecAttrAccessibleWhenUnlockedThisDeviceOnly
            return SecItemAdd(add as CFDictionary, nil) == errSecSuccess
        }
        return status == errSecSuccess
    }

    /// Every record of a kind that is kept.
    static func all<Record: VaultRecord>(_ type: Record.Type) -> [Record] {
        var request = query(Record.kind)
        request[kSecMatchLimit as String] = kSecMatchLimitAll
        request[kSecReturnData as String] = true
        var result: CFTypeRef?
        guard SecItemCopyMatching(request as CFDictionary, &result) == errSecSuccess, let rows = result as? [Data] else { return [] }
        let decoder = JSONDecoder()
        return rows.compactMap { try? decoder.decode(Record.self, from: $0) }
    }

    /// Every record of a kind, or nil when they cannot all be read: the device is locked, the Keychain failed, or a
    /// record does not decode. Sync reads this way, since a record missing from what it read would be deleted everywhere.
    static func allWhole<Record: VaultRecord>(_ type: Record.Type) -> [Record]? {
        var request = query(Record.kind)
        request[kSecMatchLimit as String] = kSecMatchLimitAll
        request[kSecReturnData as String] = true
        var result: CFTypeRef?
        let status = SecItemCopyMatching(request as CFDictionary, &result)
        if status == errSecItemNotFound { return [] }
        guard status == errSecSuccess, let rows = result as? [Data] else { return nil }
        let decoder = JSONDecoder()
        var records: [Record] = []
        for row in rows {
            guard let record = try? decoder.decode(Record.self, from: row) else { return nil }
            records.append(record)
        }
        return records
    }

    /// How many records of a kind are kept, counted without reading what is in them.
    static func count(_ kind: VaultKind) -> Int {
        var request = query(kind)
        request[kSecMatchLimit as String] = kSecMatchLimitAll
        request[kSecReturnAttributes as String] = true
        var result: CFTypeRef?
        guard SecItemCopyMatching(request as CFDictionary, &result) == errSecSuccess, let rows = result as? [[String: Any]] else { return 0 }
        return rows.count
    }

    static func record<Record: VaultRecord>(_ type: Record.Type, id: UUID) -> Record? {
        var request = query(Record.kind, id: id)
        request[kSecMatchLimit as String] = kSecMatchLimitOne
        request[kSecReturnData as String] = true
        var result: CFTypeRef?
        guard SecItemCopyMatching(request as CFDictionary, &result) == errSecSuccess, let data = result as? Data else { return nil }
        return try? JSONDecoder().decode(Record.self, from: data)
    }

    static func delete(_ kind: VaultKind, id: UUID) {
        SecItemDelete(query(kind, id: id) as CFDictionary)
    }
}
