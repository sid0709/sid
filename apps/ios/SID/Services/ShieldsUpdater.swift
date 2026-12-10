import Foundation
import WebKit

/// Keeps the blocker's lists fresh. WebKit blocks only with rules compiled ahead, so the work is: download the
/// lists that changed (the bridge says which, once a day), let the bridge turn them into Safari content-blocker
/// JSON, compile the JSON with `WKContentRuleListStore` and hand the compiled lists to the store. The slow parts run
/// off the main thread.
@MainActor
final class ShieldsUpdater {
    private let shields: MobileShields
    private unowned let store: BrowserStore
    private var running = false
    /// The blocking engine (`MobileShields.shouldBlock` answers only while it is at work). WebKit blocks with the compiled
    /// rules alone; the engine is loaded only when it is first asked for (the count of blocked requests in the site info),
    /// and then kept up to date with the lists.
    private var engine: Task<Bool, Never>?

    init(shields: MobileShields, store: BrowserStore) {
        self.shields = shields
        self.store = store
    }

    /// At app start: compile the rules made earlier, then check the lists if a day has passed.
    func start() { schedule(force: false, buildFirst: true) }

    /// The app came back to the front.
    func updateIfDue() { schedule(force: false, buildFirst: false) }

    /// "Update lists now": every list is downloaded, whether or not a day has passed.
    func updateNow() { schedule(force: true, buildFirst: false) }

    private func schedule(force: Bool, buildFirst: Bool) {
        guard !running else { return }
        running = true
        store.setListsUpdating(true)
        Task {
            if buildFirst { await install(await build()) }
            if await refresh(force: force) {
                await install(await build())
                if engine != nil {
                    let shields = shields
                    engine = Task.detached(priority: .utility) { shields.rebuildEngine() }
                }
            }
            running = false
            store.setListsUpdating(false)
        }
    }

    /// Puts the blocking engine to work, off the main thread, the first time it is asked for: the one kept on disk, or one
    /// built from the lists. Whether it is at work; false while there are no lists yet (it is tried again next time).
    func engineReady() async -> Bool {
        if let engine { return await engine.value }
        let shields = shields
        let loading = Task.detached(priority: .userInitiated) { shields.loadEngine() }
        engine = loading
        let ready = await loading.value
        if !ready, engine == loading { engine = nil }
        return ready
    }

    private func build() async -> [MobileRuleList] {
        let shields = shields
        return await Task.detached(priority: .utility) { shields.buildRuleLists() }.value
    }

    /// Downloads what is due. Returns whether a list changed.
    private func refresh(force: Bool) async -> Bool {
        let shields = shields
        var requests = await Task.detached(priority: .utility) { shields.listsToFetch() }.value
        if requests.isEmpty && force {
            requests = filterLists().map { MobileListRequest(id: $0.id, url: $0.url, etag: nil) }
        }
        guard !requests.isEmpty else { return false }
        var reached = false
        var changed = false
        for request in requests {
            switch await fetch(request) {
            case .notModified:
                reached = true
            case let .text(text, etag):
                reached = true
                let stored = await Task.detached(priority: .utility) {
                    shields.storeList(id: request.id, text: text, etag: etag)
                }.value
                changed = changed || stored
            case .failed:
                break
            }
        }
        // Offline: do not note a check, so the next start tries again.
        if reached { shields.listsChecked() }
        return changed
    }

    private enum Fetched {
        case notModified, failed
        case text(String, String?)
    }

    private func fetch(_ request: MobileListRequest) async -> Fetched {
        guard request.url.hasPrefix("https://"), let url = URL(string: request.url) else { return .failed }
        var urlRequest = URLRequest(url: url, cachePolicy: .reloadIgnoringLocalCacheData, timeoutInterval: 60)
        if let etag = request.etag { urlRequest.setValue(etag, forHTTPHeaderField: "If-None-Match") }
        do {
            let (data, response) = try await URLSession.shared.data(for: urlRequest)
            guard let http = response as? HTTPURLResponse else { return .failed }
            if http.statusCode == 304 { return .notModified }
            guard http.statusCode == 200, data.count <= 32 * 1024 * 1024,
                  let text = String(data: data, encoding: .utf8) else { return .failed }
            return .text(text, http.value(forHTTPHeaderField: "ETag"))
        } catch {
            return .failed
        }
    }

    /// Compiles the rule lists (once each: WebKit keeps them by name) and gives them to the store.
    private func install(_ rules: [MobileRuleList]) async {
        guard !rules.isEmpty, let compiler = WKContentRuleListStore.default() else { return }
        var compiled: [WKContentRuleList] = []
        var names: Set<String> = []
        for rule in rules {
            let name = "sid-\(rule.id)-\(rule.revision)"
            names.insert(name)
            if let known = try? await compiler.contentRuleList(forIdentifier: name) {
                compiled.append(known)
                continue
            }
            guard let json = try? String(contentsOfFile: rule.path, encoding: .utf8),
                  let list = try? await compiler.compileContentRuleList(forIdentifier: name, encodedContentRuleList: json)
            else { continue }
            compiled.append(list)
        }
        // Rules of earlier revisions are dropped.
        for name in (await compiler.availableIdentifiers()) ?? [] where name.hasPrefix("sid-") && !names.contains(name) {
            try? await compiler.removeContentRuleList(forIdentifier: name)
        }
        store.setRuleLists(compiled)
    }
}
