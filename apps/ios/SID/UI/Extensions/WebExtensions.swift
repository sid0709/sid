import SwiftUI
import WebKit

/// Web extensions, through WebKit's `WKWebExtension` (iOS 18.4 and later). The person adds an unpacked extension (a folder
/// with a `manifest.json`, or a zip of one) from Settings, turns it on and off, and decides where it may act: on every site
/// it asks for, or only on the sites they allow, one by one from the page menu. Extensions run in regular tabs only: a
/// private tab's web view never gets the controller. Below iOS 18.4 this owner only says that extensions need a newer iOS.
@MainActor
final class WebExtensions: ObservableObject {
    unowned let store: BrowserStore
    @Published private(set) var installed: [InstalledExtension]
    /// An extension read from what the person picked, waiting for their yes.
    @Published var pending: PendingExtension?
    /// A word for the person after adding failed.
    @Published var failure: String?
    @Published private(set) var busy = false
    /// Counts up when an extension's action changed (its badge, its label), so the page menu draws it again.
    @Published private(set) var actionsVersion = 0
    private var engine: AnyObject?

    static var supported: Bool {
        if #available(iOS 18.4, *) { return true }
        return false
    }

    init(store: BrowserStore) {
        self.store = store
        installed = ExtensionFiles.load()
        if #available(iOS 18.4, *) {
            let host = ExtensionHost(owner: self)
            engine = host
            host.start(installed)
        }
    }

    @available(iOS 18.4, *)
    var host: ExtensionHost? { engine as? ExtensionHost }

    /// Puts the extensions' controller on a regular tab's web view (`BrowserStore.makePage`; never for a private tab).
    func attach(to configuration: WKWebViewConfiguration) {
        guard #available(iOS 18.4, *), let host, configuration.webExtensionController == nil else { return }
        configuration.webExtensionController = host.controller
    }

    // MARK: Adding

    /// Reads what the person picked and asks them about it (`pending`).
    func read(_ picked: URL) {
        guard #available(iOS 18.4, *), let host, !busy else { return }
        busy = true
        Task {
            defer { busy = false }
            let id = UUID().uuidString
            do {
                let file = try ExtensionFiles.copyIn(picked, id: id)
                pending = try await host.read(file: file, id: id)
            } catch {
                ExtensionFiles.delete(id)
                ExtensionFiles.delete(id + ".zip")
                failure = t("ios_ext_failed", error.localizedDescription)
            }
        }
    }

    /// The person's yes: the extension is added, on, on every site it asks for or (`allSites` false) on none yet.
    func confirm(allSites: Bool) {
        guard #available(iOS 18.4, *), let host, let pending else { return }
        self.pending = nil
        let item = InstalledExtension(
            id: pending.id, file: pending.file, name: pending.name, version: pending.version, enabled: true, allSites: allSites,
            sites: [], extraPermissions: [], extraPatterns: [])
        installed.append(item)
        save()
        host.install(item, reading: pending.reading)
    }

    func cancelPending() {
        if let pending { ExtensionFiles.delete(pending.file) }
        pending = nil
    }

    // MARK: Changing

    func setEnabled(_ id: String, _ enabled: Bool) {
        update(id) { $0.enabled = enabled }
        if #available(iOS 18.4, *), let item = item(id) { host?.setLoaded(item, enabled) }
    }

    func setAllSites(_ id: String, _ all: Bool) {
        update(id) { $0.allSites = all }
        reapply(id)
    }

    /// Allows the extension on `host`, or takes that back.
    func setSite(_ id: String, host site: String, allowed: Bool) {
        guard !site.isEmpty else { return }
        update(id) { item in
            item.sites.removeAll { $0 == site }
            if allowed { item.sites.append(site) }
        }
        reapply(id)
    }

    /// What the extension asked for later and the person allowed (`permissions.request`), kept for the next start.
    func remember(_ id: String, permissions: [String] = [], patterns: [String] = [], sites: [String] = []) {
        update(id) { item in
            item.extraPermissions = Array(Set(item.extraPermissions + permissions)).sorted()
            item.extraPatterns = Array(Set(item.extraPatterns + patterns)).sorted()
            item.sites = Array(Set(item.sites + sites)).sorted()
        }
    }

    /// Takes the extension out, with its files and what it stored.
    func remove(_ id: String) {
        guard let item = item(id) else { return }
        installed.removeAll { $0.id == id }
        save()
        if #available(iOS 18.4, *) { host?.uninstall(item) }
        ExtensionFiles.delete(item.file)
    }

    // MARK: Asking

    func item(_ id: String) -> InstalledExtension? { installed.first { $0.id == id } }

    func details(_ id: String) -> ExtensionDetails? {
        guard #available(iOS 18.4, *) else { return nil }
        return host?.details(id)
    }

    func openOptions(_ id: String) {
        if #available(iOS 18.4, *) { host?.openOptions(id) }
    }

    /// The extensions that are on, as the page menu lists them for `tab` (none for a private tab).
    func menuEntries(for tab: MobileTab) -> [ExtensionMenuEntry] {
        guard #available(iOS 18.4, *), !tab.private, let host else { return [] }
        return host.menuEntries(tab: tab)
    }

    /// Presses the extension's button for the tab (its popup opens, or the extension hears the click).
    func performAction(_ id: String, tabID: UInt64) {
        if #available(iOS 18.4, *) { host?.performAction(id, tabID: tabID) }
    }

    func actionChanged() { actionsVersion += 1 }

    private func update(_ id: String, _ change: (inout InstalledExtension) -> Void) {
        guard let index = installed.firstIndex(where: { $0.id == id }) else { return }
        change(&installed[index])
        save()
    }

    private func reapply(_ id: String) {
        if #available(iOS 18.4, *), let item = item(id) { host?.applyChoices(item) }
    }

    private func save() { ExtensionFiles.save(installed) }
}
