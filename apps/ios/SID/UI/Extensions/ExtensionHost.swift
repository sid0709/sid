import Combine
import UIKit
import WebKit

/// The WebKit side of the extensions: one persistent `WKWebExtensionController`, a context per extension (its unique
/// identifier and base URL fixed, so what it stores is found again), the person's choices put on each context, and the
/// regular tabs told to WebKit as they open, change, come forward and close (`ExtensionTabs.swift`).
@available(iOS 18.4, *)
@MainActor
final class ExtensionHost: NSObject {
    unowned let owner: WebExtensions
    let controller = WKWebExtensionController(configuration: .default())
    let window = ExtensionWindow()
    private(set) var contexts: [String: WKWebExtensionContext] = [:]
    private(set) var tabs: [UInt64: ExtensionTab] = [:]
    /// The regular tabs in their order, and how each looked when WebKit last heard of it.
    private(set) var order: [UInt64] = []
    private(set) var known: [UInt64: MobileTab] = [:]
    private(set) var activeID: UInt64?
    private var watching: AnyCancellable?

    init(owner: WebExtensions) {
        self.owner = owner
        super.init()
        controller.delegate = self
        window.host = self
        watching = owner.store.$state
            .receive(on: DispatchQueue.main)
            .sink { [weak self] _ in self?.syncTabs() }
    }

    var store: BrowserStore { owner.store }

    // MARK: Extensions

    /// Opens every added extension (and loads the ones that are on).
    func start(_ installed: [InstalledExtension]) {
        Task {
            for item in installed {
                let url = ExtensionFiles.folder.appendingPathComponent(item.file)
                guard let reading = try? await WKWebExtension(resourceBaseURL: url) else { continue }
                install(item, reading: reading)
            }
            syncTabs()
        }
    }

    /// Reads an extension from its files in the extensions' folder, for the install question.
    func read(file: String, id: String) async throws -> PendingExtension {
        let reading = try await WKWebExtension(resourceBaseURL: ExtensionFiles.folder.appendingPathComponent(file))
        let sites = reading.allRequestedMatchPatterns.map(\.string).sorted()
        return PendingExtension(
            id: id, file: file, name: reading.displayName ?? reading.displayShortName ?? file,
            version: reading.displayVersion ?? reading.version ?? "", permissions: reading.requestedPermissions.map(\.rawValue).sorted(),
            sites: sites, problems: reading.errors.map(\.localizedDescription), reading: reading)
    }

    /// Makes the extension's context, puts the person's choices on it, and loads it when it is on.
    func install(_ item: InstalledExtension, reading: AnyObject) {
        guard let reading = reading as? WKWebExtension else { return }
        let context = WKWebExtensionContext(for: reading)
        context.uniqueIdentifier = item.id
        if let base = URL(string: "webkit-extension://\(item.id.lowercased())/") { context.baseURL = base }
        #if DEBUG
        context.isInspectable = true
        #endif
        contexts[item.id] = context
        applyChoices(item)
        if item.enabled { try? controller.load(context) }
    }

    func setLoaded(_ item: InstalledExtension, _ on: Bool) {
        guard let context = contexts[item.id] else { return }
        if on && !context.isLoaded {
            applyChoices(item)
            try? controller.load(context)
        } else if !on && context.isLoaded {
            try? controller.unload(context)
        }
    }

    /// What the extension may use and where: every permission it asks for (the person saw them before adding it), and its
    /// sites: all it asks for, or only the ones the person allowed.
    func applyChoices(_ item: InstalledExtension) {
        guard let context = contexts[item.id] else { return }
        let reading = context.webExtension
        var permissions = Array(reading.requestedPermissions)
        permissions += item.extraPermissions.map { WKWebExtension.Permission(rawValue: $0) }
        context.grantedPermissions = Dictionary(permissions.map { ($0, Date.distantFuture) }, uniquingKeysWith: { first, _ in first })
        var patterns = item.allSites ? Array(reading.allRequestedMatchPatterns) : item.sites.compactMap(Self.pattern(host:))
        patterns += item.extraPatterns.compactMap { try? WKWebExtension.MatchPattern(string: $0) }
        context.deniedPermissionMatchPatterns = [:]
        context.grantedPermissionMatchPatterns = Dictionary(
            patterns.map { ($0, Date.distantFuture) }, uniquingKeysWith: { first, _ in first })
    }

    /// Unloads the extension and deletes what it stored.
    func uninstall(_ item: InstalledExtension) {
        guard let context = contexts.removeValue(forKey: item.id) else { return }
        if context.isLoaded { try? controller.unload(context) }
        let controller = controller
        controller.fetchDataRecord(ofTypes: WKWebExtensionController.allExtensionDataTypes, for: context) { record in
            guard let record else { return }
            controller.removeData(ofTypes: WKWebExtensionController.allExtensionDataTypes, from: [record]) {}
        }
    }

    func details(_ id: String) -> ExtensionDetails? {
        guard let reading = contexts[id]?.webExtension else { return nil }
        return ExtensionDetails(
            description: reading.displayDescription ?? "", permissions: reading.requestedPermissions.map(\.rawValue).sorted(),
            sites: reading.allRequestedMatchPatterns.map(\.string).sorted(), problems: reading.errors.map(\.localizedDescription),
            hasOptionsPage: reading.hasOptionsPage)
    }

    static func pattern(host: String) -> WKWebExtension.MatchPattern? {
        try? WKWebExtension.MatchPattern(scheme: "*", host: host, path: "/*")
    }

    // MARK: What the page menu shows

    /// The extensions that are on, as the page menu lists them for the tab in front.
    func menuEntries(tab: MobileTab) -> [ExtensionMenuEntry] {
        let url = URL(string: tab.address)
        let host = url?.host ?? ""
        let extTab = tabs[tab.id]
        return owner.installed.compactMap { item in
            guard item.enabled, let context = contexts[item.id], context.isLoaded, let url else { return nil }
            let asks = context.webExtension.allRequestedMatchPatterns.contains { $0.matches(url) }
            let allowed = context.hasAccess(to: url, in: extTab)
            let action = context.action(for: extTab)
            return ExtensionMenuEntry(
                id: item.id, name: item.name, host: host, asksForSite: asks, allowedHere: allowed, allSites: item.allSites,
                actionLabel: action?.label, badge: action?.badgeText ?? "", actionEnabled: action?.isEnabled ?? false)
        }
    }

    func performAction(_ id: String, tabID: UInt64) {
        guard let context = contexts[id] else { return }
        context.performAction(for: tabs[tabID])
    }

    func openOptions(_ id: String) {
        guard let context = contexts[id] else { return }
        ExtensionPages.showOptions(of: context)
    }

    /// The extension a context belongs to, by its unique identifier.
    func itemID(of context: WKWebExtensionContext) -> String? {
        contexts.first { $0.value === context }?.key
    }

    // MARK: Bookkeeping of the tabs (`syncTabs`)

    func forget(_ id: UInt64) {
        tabs[id] = nil
        known[id] = nil
        if activeID == id { activeID = nil }
    }

    func setOrder(_ ids: [UInt64]) { order = ids }
    func remember(_ tab: ExtensionTab) { tabs[tab.id] = tab }
    func note(_ model: MobileTab) { known[model.id] = model }
    func setActive(_ id: UInt64) { activeID = id }
}

/// One row of the page menu's extensions.
struct ExtensionMenuEntry: Identifiable {
    let id: String
    let name: String
    let host: String
    /// The extension asks for this site (so allowing it here means something).
    let asksForSite: Bool
    let allowedHere: Bool
    let allSites: Bool
    /// The extension's button: its label (nil when it has none), its badge, whether it can be pressed now.
    let actionLabel: String?
    let badge: String
    let actionEnabled: Bool
}
