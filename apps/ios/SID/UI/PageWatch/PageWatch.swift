import BackgroundTasks
import SwiftUI
import UserNotifications
import WebKit

/// Watching pages for changes (Safari's Notify Me, without AI): the page in front, or the words selected on it, is read
/// again now and then, without its scripts, and a notification says when its text changed. Checks run when the app comes
/// forward and, when iOS lets them, in the background (`BGAppRefreshTask`: iOS decides when, and how often). Never for a
/// private tab. A page that has not changed for thirty days stops being watched by itself.
@MainActor
final class PageWatch: ObservableObject {
    static var backgroundIdentifier: String { (Bundle.main.bundleIdentifier ?? "org.sid.browser") + ".page-watch" }
    /// A page is read again at most this often while the app is in front, and asked about in the background this often.
    static let foregroundInterval: TimeInterval = 30 * 60
    static let backgroundInterval: TimeInterval = 60 * 60

    unowned let store: BrowserStore
    @Published private(set) var pages: [WatchedPage]
    /// A watch is being set up (the page is read twice first).
    @Published private(set) var starting = false
    private var checking = false
    private var opened: NSObjectProtocol?

    init(store: BrowserStore) {
        self.store = store
        pages = WatchFile.load()
        opened = NotificationCenter.default.addObserver(forName: WatchNotifications.opened, object: nil, queue: .main) {
            [weak self] note in
            guard let id = note.object as? UUID else { return }
            Task { @MainActor in self?.markSeen(id) }
        }
    }

    /// The watch on `address`, if one is running.
    func watching(_ address: String) -> WatchedPage? { pages.first { $0.address == address && !$0.stopped } }

    // MARK: Starting and stopping

    /// Starts watching the page in front, or (`part`) the words selected on it. The page is read twice first: a page that
    /// differs each time it loads would say it changed at every check, so it is not taken.
    func watchActivePage(part: Bool) {
        guard !starting, !store.state.privateMode, let tab = store.state.active, !tab.private, !tab.isStartPage,
              let page = store.activePage, !page.isPrivate, isWebPage(address: tab.address) else { return }
        starting = true
        let address = tab.address
        let title = tab.title
        Task {
            defer { starting = false }
            let found = await page.watchSelection()
            if part && found.selection.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty {
                store.toast(t("ios_watch_select_first"))
                return
            }
            let session = WatchFetch.session()
            defer { session.finishTasksAndInvalidate() }
            guard let first = await WatchFetch.pageText(address: address, userAgent: found.userAgent, session: session) else {
                store.toast(t("ios_watch_failed"))
                return
            }
            var watched: WatchedPart?
            if part {
                guard let made = WatchText.part(selection: found.selection, context: found.context, in: first) else {
                    store.toast(t("ios_watch_part_missing"))
                    return
                }
                watched = made
            }
            try? await Task.sleep(for: .seconds(1))
            guard let second = await WatchFetch.pageText(address: address, userAgent: found.userAgent, session: session) else {
                store.toast(t("ios_watch_failed"))
                return
            }
            let steady = watched.map { WatchText.region(of: $0, in: second) == $0.text } ?? (first == second)
            guard steady else {
                store.toast(t(part ? "ios_watch_unstable_part" : "ios_watch_unstable"))
                return
            }
            guard !store.state.privateMode else { return }
            let now = Date.now
            pages.removeAll { $0.address == address }
            pages.append(WatchedPage(
                id: UUID(), address: address, title: title, part: watched,
                hash: WatchText.hash(watched?.text ?? first), userAgent: found.userAgent, added: now, lastChecked: now,
                lastChange: now, unseenChange: false, stopped: false))
            WatchFile.save(pages)
            schedule()
            store.toast(t(part ? "ios_watch_started_part" : "ios_watch_started"))
            await WatchNotifications.askPermission()
        }
    }

    /// Stops the watch and takes it out of the list.
    func remove(_ id: UUID) {
        pages.removeAll { $0.id == id }
        WatchFile.save(pages)
        schedule()
    }

    /// Opens the watched page in a regular tab; its change counts as seen.
    func open(_ id: UUID) {
        guard let page = pages.first(where: { $0.id == id }) else { return }
        markSeen(id)
        store.openExternal(page.address)
    }

    private func markSeen(_ id: UUID) {
        guard let index = pages.firstIndex(where: { $0.id == id }), pages[index].unseenChange else { return }
        pages[index].unseenChange = false
        WatchFile.save(pages)
    }

    // MARK: Checking

    func sceneBecameActive() {
        Task { await checkDue(olderThan: Self.foregroundInterval) }
    }

    func sceneLeftForeground() { schedule() }

    /// The background refresh: what is due is read, and the next refresh asked for.
    func checkInBackground() async {
        await checkDue(olderThan: Self.backgroundInterval * 0.75)
        schedule()
    }

    /// Reads again every running watch last read more than `age` ago (the longest waiting first, four at a time), and says
    /// which changed. A page that could not be read keeps its last check; a watch quiet for thirty days stops.
    func checkDue(olderThan age: TimeInterval) async {
        guard !checking else { return }
        checking = true
        defer { checking = false }
        let now = Date.now
        stopQuiet(now: now)
        let due = pages
            .filter { !$0.stopped && ($0.lastChecked.map { now.timeIntervalSince($0) >= age } ?? true) }
            .sorted { ($0.lastChecked ?? .distantPast) < ($1.lastChecked ?? .distantPast) }
        guard !due.isEmpty else { return }
        let session = WatchFetch.session()
        defer { session.finishTasksAndInvalidate() }
        let results = await withTaskGroup(of: (UUID, WatchCheck?).self) { group in
            var waiting = due[...]
            var out: [(UUID, WatchCheck?)] = []
            for _ in 0 ..< 4 {
                guard let page = waiting.popFirst() else { break }
                group.addTask { (page.id, await WatchFile.check(page, session: session)) }
            }
            while let result = await group.next() {
                out.append(result)
                if !Task.isCancelled, let page = waiting.popFirst() {
                    group.addTask { (page.id, await WatchFile.check(page, session: session)) }
                }
            }
            return out
        }
        var changed: [WatchedPage] = []
        for (id, check) in results {
            guard let check, let index = pages.firstIndex(where: { $0.id == id }) else { continue }
            pages[index].lastChecked = .now
            if check.hash != pages[index].hash {
                pages[index].hash = check.hash
                pages[index].lastChange = .now
                pages[index].unseenChange = true
                changed.append(pages[index])
            }
            if let part = check.part { pages[index].part = part }
        }
        WatchFile.save(pages)
        for page in changed { await WatchNotifications.announce(page) }
    }

    private func stopQuiet(now: Date) {
        var stopped = false
        for index in pages.indices where !pages[index].stopped
            && now.timeIntervalSince(pages[index].lastChange) >= WatchedPage.quietLimit {
            pages[index].stopped = true
            stopped = true
        }
        if stopped { WatchFile.save(pages) }
    }

    /// Asks iOS for the next background refresh while a watch is running (and cancels the request when none is).
    func schedule() {
        guard pages.contains(where: { !$0.stopped }) else {
            BGTaskScheduler.shared.cancel(taskRequestWithIdentifier: Self.backgroundIdentifier)
            return
        }
        let request = BGAppRefreshTaskRequest(identifier: Self.backgroundIdentifier)
        request.earliestBeginDate = .now.addingTimeInterval(Self.backgroundInterval)
        try? BGTaskScheduler.shared.submit(request)
    }
}

extension BrowserStore {
    /// The background refresh of the watched pages (`SIDApp`'s `backgroundTask`).
    func checkWatchedPagesInBackground() async { await watch.checkInBackground() }
}

extension PageController {
    /// What a watch needs from the page in front: the browser's user agent, the words selected on it, and the text just
    /// before them on the page. Read in the app's own script world, where the page's scripts cannot change the answer.
    func watchSelection() async -> (userAgent: String, selection: String, context: String) {
        let body = """
        const s = window.getSelection();
        let text = s ? s.toString() : '', before = '';
        if (text.trim() && s.rangeCount) {
          try {
            const r = document.createRange();
            r.selectNodeContents(document.body);
            r.setEnd(s.getRangeAt(0).startContainer, s.getRangeAt(0).startOffset);
            before = r.toString().slice(-300);
          } catch (e) {}
        }
        return {ua: navigator.userAgent, text: text.slice(0, 2000), before: before};
        """
        guard let found = await call(body) as? [String: Any] else { return ("", "", "") }
        return (found["ua"] as? String ?? "", found["text"] as? String ?? "", found["before"] as? String ?? "")
    }
}
