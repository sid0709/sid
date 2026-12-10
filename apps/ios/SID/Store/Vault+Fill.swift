import Foundation

// Filling a form with what is saved: the bar's suggestions when a field takes the focus, and what happens when one is tapped.

extension Vault {
    /// A field that the vault can fill took the focus: the bar offers what is saved for it. For a password only what was saved
    /// for this very site is offered.
    func focused(kind: String, host: String, page: PageController) {
        guard prefs.autofill, available, store.activePage === page, let kind = VaultKind(rawValue: kind) else {
            offer = nil
            return
        }
        let chips: [FillChip]
        switch kind {
        case .login:
            chips = VaultKeychain.all(VaultLogin.self)
                .filter { $0.host == host }
                .sorted { ($0.lastUsed ?? $0.modified) > ($1.lastUsed ?? $1.modified) }
                .map { FillChip(id: $0.id, title: $0.username.isEmpty ? host : $0.username, subtitle: host) }
        case .address:
            chips = VaultKeychain.all(VaultAddress.self)
                .sorted { $0.modified > $1.modified }
                .map { FillChip(id: $0.id, title: $0.title, subtitle: $0.summary) }
        case .card:
            chips = VaultKeychain.all(VaultCard.self)
                .sorted { $0.modified > $1.modified }
                .map { FillChip(id: $0.id, title: $0.title, subtitle: $0.masked) }
        }
        offer = chips.isEmpty ? nil : FillOffer(tabID: page.tabID, kind: kind, chips: Array(chips.prefix(6)))
    }

    /// The person tapped a suggestion: after Face ID the saved item goes into the form.
    func fill(_ chip: FillChip) {
        guard let offer, let page = store.activePage, page.tabID == offer.tabID else { return }
        let kind = offer.kind
        Task {
            guard await authorize(t("ios_vault_reason_fill")) else { return }
            await perform(kind, id: chip.id, on: page)
        }
    }

    private func perform(_ kind: VaultKind, id: UUID, on page: PageController) async {
        defer { offer = nil }
        switch kind {
        case .login:
            guard var login = VaultKeychain.record(VaultLogin.self, id: id), isOnSite(page, host: login.host) else { return }
            let done = await page.call(
                "return window.__sidVault ? window.__sidVault.fillLogin(user, pass) : false",
                ["user": login.username, "pass": login.password])
            if done as? Bool == true {
                login.lastUsed = Date()
                VaultKeychain.save(login)
            }
        case .address:
            guard let item = VaultKeychain.record(VaultAddress.self, id: id) else { return }
            await page.call("return window.__sidVault ? window.__sidVault.fillAddress(data) : false", ["data": item.formData])
        case .card:
            guard let item = VaultKeychain.record(VaultCard.self, id: id) else { return }
            await page.call("return window.__sidVault ? window.__sidVault.fillCard(data) : false", ["data": item.formData])
        }
    }

    /// The page is still on the site a password was saved for, over an encrypted connection: the person may have gone
    /// elsewhere while Face ID was asking.
    private func isOnSite(_ page: PageController, host: String) -> Bool {
        guard let url = page.webView.url, url.scheme == "https", let current = url.host else { return false }
        return VaultHost.key(current) == host
    }
}

extension VaultAddress {
    /// What the page script fills in, by the role of each field.
    var formData: [String: Any] {
        var first = name
        var last = ""
        if let space = name.firstIndex(of: " ") {
            first = String(name[..<space])
            last = String(name[name.index(after: space)...]).trimmingCharacters(in: .whitespaces)
        } else if (2...4).contains(name.count), name.unicodeScalars.allSatisfy({ (0xAC00...0xD7A3).contains($0.value) }) {
            // A Korean name written as one word: the family name is its first letter.
            first = String(name.dropFirst())
            last = String(name.prefix(1))
        }
        return [
            "name": name, "first": first, "last": last, "org": organization, "line1": street, "line2": street2, "city": city,
            "region": region, "postal": postal, "country": country, "phone": phone, "email": email,
        ]
    }
}

extension VaultCard {
    /// What the page script fills in. The security code is not among it: the person types that.
    var formData: [String: Any] {
        ["number": number, "holder": holder, "month": month, "year": year, "yy": String(year.suffix(2))]
    }
}
