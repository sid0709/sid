import Foundation

// What Settings lists and edits: every record of the vault, read from the Keychain when asked for, never kept in memory.

extension Vault {
    func logins() -> [VaultLogin] {
        VaultKeychain.all(VaultLogin.self).sorted { ($0.host, $0.username.lowercased()) < ($1.host, $1.username.lowercased()) }
    }

    func addresses() -> [VaultAddress] {
        VaultKeychain.all(VaultAddress.self).sorted { $0.modified > $1.modified }
    }

    func cards() -> [VaultCard] {
        VaultKeychain.all(VaultCard.self).sorted { $0.modified > $1.modified }
    }

    /// How many records of a kind there are, without reading what they say.
    func count(_ kind: VaultKind) -> Int { VaultKeychain.count(kind) }

    /// Keeps a record, new or changed. False when the Keychain refused (and the person is told).
    @discardableResult
    func keep<Record: VaultRecord>(_ record: Record) -> Bool {
        let done = VaultKeychain.save(record)
        if done { revision += 1 } else { store.toast(t("ios_vault_save_failed")) }
        return done
    }

    func remove(_ kind: VaultKind, id: UUID) {
        VaultKeychain.delete(kind, id: id)
        revision += 1
    }
}
