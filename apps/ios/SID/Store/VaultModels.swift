import Foundation

// What the vault keeps: passwords, addresses and payment cards. Each record is one Keychain item (`VaultKeychain`) that only
// this device can open. Passwords and addresses leave it only when the person syncs them with their Sid account, encrypted
// on this device first (`Vault+Sync`); cards never do. The security code of a card is never asked for and never kept.

/// The three kinds of record.
enum VaultKind: String, CaseIterable {
    case login, address, card
}

/// A record of the vault: a value that is kept as one Keychain item under its own id.
protocol VaultRecord: Codable, Identifiable where ID == UUID {
    static var kind: VaultKind { get }
}

/// A password for one site.
struct VaultLogin: VaultRecord, Equatable {
    static let kind = VaultKind.login

    var id = UUID()
    /// The site it belongs to, as `VaultHost.key` writes it.
    var host: String
    var username: String
    var password: String
    var created = Date()
    var modified = Date()
    var lastUsed: Date?
    /// The origin the account keeps it under (`https://www.example.com` on a Mac), when it came through sync.
    var origin: String?
    /// A verification-code setup key a Mac saved with it, kept so that syncing it back does not lose it.
    var totp: String?
}

/// A postal address with the person's name, phone and e-mail, filled into the forms that ask for them.
struct VaultAddress: VaultRecord, Equatable {
    static let kind = VaultKind.address

    var id = UUID()
    var label = ""
    var name = ""
    var organization = ""
    var street = ""
    var street2 = ""
    var city = ""
    var region = ""
    var postal = ""
    var country = ""
    var phone = ""
    var email = ""
    var modified = Date()

    /// What the address is called in lists and on the fill bar: its label, or else the name or the street.
    var title: String {
        if !label.isEmpty { return label }
        if !name.isEmpty { return name }
        return street
    }

    /// One line that tells two addresses apart.
    var summary: String {
        [name, street, city].filter { !$0.isEmpty }.joined(separator: ", ")
    }

    var isEmpty: Bool {
        [name, organization, street, street2, city, region, postal, country, phone, email].allSatisfy { $0.isEmpty }
    }
}

/// A payment card: the number, the name on it and when it expires.
struct VaultCard: VaultRecord, Equatable {
    static let kind = VaultKind.card

    var id = UUID()
    var label = ""
    var holder = ""
    /// Digits only.
    var number = ""
    /// Two digits, "01" to "12".
    var month = ""
    /// Four digits.
    var year = ""
    var modified = Date()

    var last4: String { String(number.suffix(4)) }

    /// The number as it is drawn in lists: dots, then the last four digits.
    var masked: String { number.isEmpty ? "" : "•••• " + last4 }

    var title: String { label.isEmpty ? (holder.isEmpty ? masked : holder) : label }

    var expiry: String { month.isEmpty || year.isEmpty ? "" : month + "/" + String(year.suffix(2)) }

    /// The company that issues the card, told from the first digits; empty when they say nothing.
    var brand: String {
        let digits = number
        guard let first = digits.first else { return "" }
        let two = Int(digits.prefix(2)) ?? 0
        let four = Int(digits.prefix(4)) ?? 0
        if first == "4" { return "Visa" }
        if (51...55).contains(two) || (2221...2720).contains(four) { return "Mastercard" }
        if two == 34 || two == 37 { return "American Express" }
        if two == 62 { return "UnionPay" }
        if (3528...3589).contains(four) { return "JCB" }
        if two == 36 || two == 38 || two == 30 { return "Diners Club" }
        if four == 6011 || two == 65 { return "Discover" }
        return ""
    }
}

/// How the vault tells sites apart: strictly. A password is offered only on the site it was saved for, never on a sibling
/// (`login.example.com` is not `example.com`); the one thing set aside is a leading `www.`.
enum VaultHost {
    static func key(_ host: String) -> String {
        var key = host.lowercased().trimmingCharacters(in: .whitespacesAndNewlines)
        if key.hasPrefix("www.") { key.removeFirst(4) }
        return key
    }

    /// The site of an address a person typed or pasted, or of a bare host name; empty when there is none.
    static func key(typed text: String) -> String {
        let raw = text.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !raw.isEmpty else { return "" }
        let withScheme = raw.contains("://") ? raw : "https://" + raw
        return key(URLComponents(string: withScheme)?.host ?? "")
    }
}

/// The person's choices about the vault, kept in the app's own defaults.
final class VaultPrefs: ObservableObject {
    static let shared = VaultPrefs()

    /// Offer to save a password after a form with one was sent.
    @Published var offerSave: Bool {
        didSet { defaults.set(offerSave, forKey: Keys.offerSave) }
    }

    /// Offer the saved passwords, addresses and cards on the forms that ask for them.
    @Published var autofill: Bool {
        didSet { defaults.set(autofill, forKey: Keys.autofill) }
    }

    /// The sites the person said not to offer saving for.
    @Published private(set) var never: [String]

    private let defaults = UserDefaults.standard

    private enum Keys {
        static let offerSave = "sid.vault.offerSave"
        static let autofill = "sid.vault.autofill"
        static let never = "sid.vault.never"
    }

    private init() {
        offerSave = defaults.object(forKey: Keys.offerSave) as? Bool ?? true
        autofill = defaults.object(forKey: Keys.autofill) as? Bool ?? true
        never = defaults.stringArray(forKey: Keys.never) ?? []
    }

    func isNever(_ host: String) -> Bool { never.contains(VaultHost.key(host)) }

    func setNever(_ host: String, _ on: Bool) {
        let key = VaultHost.key(host)
        guard !key.isEmpty else { return }
        var next = never.filter { $0 != key }
        if on { next.append(key) }
        never = next.sorted()
        defaults.set(never, forKey: Keys.never)
    }
}
