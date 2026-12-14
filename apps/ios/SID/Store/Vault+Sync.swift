import Foundation

// The vault's side of account sync (`AccountController.refreshVault`, `crates/mobile-bridge/.../vault.rs`): every password
// and address read whole into a snapshot, and the account's answer written back an edit at a time, each only over a record
// that still equals the snapshot. A record changed meanwhile stays as the person left it and goes up at the next pass.

/// The vault as it was read for one sync pass.
struct VaultSyncSnapshot {
    let logins: [UUID: VaultLogin]
    let addresses: [UUID: VaultAddress]

    var wire: MobileVaultSnapshot {
        MobileVaultSnapshot(logins: logins.values.map(\.syncRecord), addresses: addresses.values.map(\.syncRecord))
    }
}

extension Vault {
    /// Every password and address, or nil when the vault cannot be read whole: no passcode, a locked device, or a
    /// Keychain error. A part must never be synced: what is missing from it would be deleted on every device.
    func syncSnapshot() -> VaultSyncSnapshot? {
        guard available,
              let logins = VaultKeychain.allWhole(VaultLogin.self),
              let addresses = VaultKeychain.allWhole(VaultAddress.self) else { return nil }
        return VaultSyncSnapshot(
            logins: Dictionary(logins.map { ($0.id, $0) }, uniquingKeysWith: { first, _ in first }),
            addresses: Dictionary(addresses.map { ($0.id, $0) }, uniquingKeysWith: { first, _ in first })
        )
    }

    /// Writes what the account answered for `snapshot`.
    func applySync(_ edits: [MobileVaultEdit], snapshot: VaultSyncSnapshot) {
        var changed = false
        for edit in edits {
            switch edit {
            case let .addLogin(login):
                // The same password kept here under the site alone (`example.com` for `https://www.example.com`):
                // take the account's origin, so that the devices keep one record instead of one each.
                let host = VaultHost.key(typed: login.origin)
                if let twin = snapshot.logins.values.first(where: {
                    $0.host == host && $0.username == login.username && $0.password == login.password
                }), VaultKeychain.record(VaultLogin.self, id: twin.id) == twin {
                    var next = twin
                    next.origin = login.origin
                    next.totp = login.totp
                    changed = VaultKeychain.save(next) || changed
                } else {
                    changed = VaultKeychain.save(VaultLogin(synced: login)) || changed
                }
            case let .saveAddress(replacing, address):
                guard let replacing else {
                    changed = VaultKeychain.save(VaultAddress().synced(address)) || changed
                    continue
                }
                guard let id = UUID(uuidString: replacing), let before = snapshot.addresses[id],
                      VaultKeychain.record(VaultAddress.self, id: id) == before else { continue }
                changed = VaultKeychain.save(before.synced(address)) || changed
            case let .remove(id):
                guard let id = UUID(uuidString: id) else { continue }
                if let before = snapshot.logins[id], VaultKeychain.record(VaultLogin.self, id: id) == before {
                    VaultKeychain.delete(.login, id: id)
                    changed = true
                } else if let before = snapshot.addresses[id], VaultKeychain.record(VaultAddress.self, id: id) == before {
                    VaultKeychain.delete(.address, id: id)
                    changed = true
                }
            }
        }
        if changed { revision += 1 }
    }
}

extension VaultLogin {
    /// The site as the account keeps it: the origin it came with while that still names this record's site, else the
    /// site over https.
    var syncOrigin: String {
        if let origin, VaultHost.key(typed: origin) == host { return origin }
        return "https://" + host
    }

    var syncRecord: MobileVaultLogin {
        MobileVaultLogin(id: id.uuidString, origin: syncOrigin, username: username, password: password, totp: totp)
    }

    /// A password another device saved, kept under a new id.
    init(synced login: MobileVaultLogin) {
        self.init(host: VaultHost.key(typed: login.origin), username: login.username, password: login.password)
        origin = login.origin
        totp = login.totp
    }
}

extension VaultAddress {
    /// The account keeps every street line in one field, a line each.
    var syncRecord: MobileVaultAddress {
        MobileVaultAddress(
            id: id.uuidString, name: name, organization: organization,
            street: [street, street2].filter { !$0.isEmpty }.joined(separator: "\n"),
            city: city, region: region, postal: postal, country: country, tel: phone, email: email
        )
    }

    /// This record with what another device wrote: the first street line, then the others; the label stays this one's.
    func synced(_ address: MobileVaultAddress) -> VaultAddress {
        var next = self
        let lines = address.street.split(separator: "\n", maxSplits: 1, omittingEmptySubsequences: false)
        next.name = address.name
        next.organization = address.organization
        next.street = lines.first.map(String.init) ?? ""
        next.street2 = lines.count > 1 ? String(lines[1]) : ""
        next.city = address.city
        next.region = address.region
        next.postal = address.postal
        next.country = address.country
        next.phone = address.tel
        next.email = address.email
        next.modified = Date()
        return next
    }
}
