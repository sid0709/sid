import Foundation

// Asking whether to keep a password after a form with one was sent. The question comes up only when the sign-in seems to have
// worked: a page that shows its sign-in form again (the password was wrong) takes it back.

extension Vault {
    /// A form with a password was sent. When the password is new for the site, or is not the saved one any more, the question
    /// is held back for a moment and then asked.
    func submitted(user: String, password: String, host: String, page: PageController) {
        guard prefs.offerSave, available, !page.isPrivate, store.activePage === page,
              !password.isEmpty, !host.isEmpty, !prefs.isNever(host) else { return }
        let known = VaultKeychain.all(VaultLogin.self).filter { $0.host == host }
        // A form of passwords only (a password change) is about the one login of the site, when there is just one.
        let same = known.first { $0.username == user } ?? (user.isEmpty && known.count == 1 ? known.first : nil)
        if let same, same.password == password { return }
        let ask = SaveAsk(
            tabID: page.tabID, host: host, username: same?.username ?? user, password: password, replacing: same?.id)
        pending = ask
        Task {
            try? await Task.sleep(nanoseconds: 2_000_000_000)
            guard let waiting = pending, waiting.id == ask.id else { return }
            pending = nil
            if store.activePage?.tabID == waiting.tabID { saveAsk = waiting }
        }
    }

    /// The page the password was sent from (or the one after it) shows a sign-in form again: it did not work.
    func signInStayed(tabID: UInt64) {
        if pending?.tabID == tabID { pending = nil }
    }

    /// "Save" or "Update": the password goes into the Keychain.
    func acceptSave(_ ask: SaveAsk) {
        saveAsk = nil
        let login: VaultLogin
        if let id = ask.replacing, var kept = VaultKeychain.record(VaultLogin.self, id: id) {
            kept.password = ask.password
            kept.modified = Date()
            login = kept
        } else {
            login = VaultLogin(host: ask.host, username: ask.username, password: ask.password)
        }
        if VaultKeychain.save(login) {
            revision += 1
            store.toast(ask.replacing == nil ? t("ios_vault_saved") : t("ios_vault_updated"))
        } else {
            store.toast(t("ios_vault_save_failed"))
        }
    }

    /// "Not now", or "Never for this site".
    func declineSave(_ ask: SaveAsk, never: Bool) {
        saveAsk = nil
        guard never else { return }
        prefs.setNever(ask.host, true)
        store.toast(t("ios_vault_never_done", ask.host))
    }
}
