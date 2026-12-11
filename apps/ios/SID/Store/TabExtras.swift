import Combine
import SwiftUI

/// What the tabs remember besides Rust's model (which owns their order, selection and session): which group each regular
/// tab is in, when each was last in front, the tabs that were closed for resting too long, and whether the private tabs are
/// locked behind Face ID. The store owns one (`BrowserStore.tabExtras`) and calls `stateChanged()` after every `refresh()`.
///
/// Private tabs are never written down: groups, notes and the archive hold regular tabs only. The model numbers a restored
/// tab afresh, so what is kept per tab is saved in the tabs' order with the tab's address, and found again by both.
@MainActor
final class TabExtras: ObservableObject {
    unowned let store: BrowserStore
    let prefs = TabExtrasPrefs.shared

    // These change only here and in the extensions of this class (the files of Store/TabExtras+*).
    /// The groups, in the order they were made.
    @Published var groups: [TabGroup] = []
    /// The group of each regular tab that is in one.
    @Published var membership: [UInt64: UUID] = [:]
    /// Tabs that were closed for resting too long, the last one first.
    @Published var archive: [ArchivedTab] = []
    /// The private tabs are behind Face ID until the person has got through it.
    @Published var privateLocked = false

    /// When each regular tab was last in front.
    var used: [UInt64: Date] = [:]
    var lastActive: UInt64?
    /// What the file holds, or will hold when the write that is waiting is done.
    var saved = TabExtrasFile()
    var writing: Task<Void, Never>?
    private var forwarding: AnyCancellable?

    init(store: BrowserStore) {
        self.store = store
        let file = Self.read()
        saved = file
        groups = file.groups
        archive = file.archive
        restore(file.tabs, onto: store.state.tabs)
        // Views watch the store, so a change here is a change there.
        forwarding = objectWillChange.sink { [weak store] _ in store?.objectWillChange.send() }
    }

    // MARK: Following the model

    /// The tabs, the one in front or the set in front may have changed: forget closed tabs, note who is in front, and save.
    func stateChanged() {
        let state = store.state
        if privateLocked && (state.privateCount == 0 || !Biometrics.canAsk) { privateLocked = false }
        guard !state.privateMode else { return }
        let now = Date()
        let ids = Set(state.tabs.map(\.id))
        let kept = membership.filter { ids.contains($0.key) }
        if kept.count != membership.count { membership = kept }
        used = used.filter { ids.contains($0.key) }
        for tab in state.tabs where used[tab.id] == nil { used[tab.id] = now }
        if let front = state.active?.id, front != lastActive {
            if let old = lastActive, ids.contains(old) { used[old] = now }
            used[front] = now
            lastActive = front
        }
        saveSoon()
    }

    /// Gives the tabs of a restart what was kept for them: each saved note goes to the first later tab with its address, so a
    /// note that has no tab any more (a page that did not restore) is skipped and the ones after it still find theirs.
    private func restore(_ notes: [TabNote], onto tabs: [MobileTab]) {
        let known = Set(groups.map(\.id))
        let now = Date()
        var from = 0
        for tab in tabs where !tab.private {
            guard let at = notes[from...].firstIndex(where: { $0.address == tab.address }) else {
                used[tab.id] = now
                continue
            }
            from = at + 1
            used[tab.id] = notes[at].used
            if let group = notes[at].group, known.contains(group) { membership[tab.id] = group }
        }
    }

    func sceneBecameActive() {
        sweepIfDue()
    }

    func sceneLeftForeground() {
        if prefs.lockPrivate && store.state.privateCount > 0 && Biometrics.canAsk { privateLocked = true }
        flush()
    }

    // MARK: Groups

    func group(of tab: UInt64) -> TabGroup? {
        guard let id = membership[tab] else { return nil }
        return groups.first { $0.id == id }
    }

    func count(in group: UUID) -> Int {
        membership.values.filter { $0 == group }.count
    }

    /// Makes a group; with `tab` that tab is its first.
    @discardableResult
    func createGroup(name: String, color: TabGroupColor, adding tab: UInt64? = nil) -> TabGroup {
        let clean = name.trimmingCharacters(in: .whitespacesAndNewlines)
        let group = TabGroup(name: clean.isEmpty ? t("ios_tx_group_default", groups.count + 1) : clean, color: color)
        groups.append(group)
        if let tab { membership[tab] = group.id }
        saveSoon()
        return group
    }

    /// Puts a tab in a group, or takes it out of the one it is in (`group` nil).
    func assign(_ tab: UInt64, to group: UUID?) {
        membership[tab] = group
        saveSoon()
    }

    func rename(_ group: UUID, to name: String) {
        let clean = name.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !clean.isEmpty, let at = groups.firstIndex(where: { $0.id == group }) else { return }
        groups[at].name = clean
        saveSoon()
    }

    func recolor(_ group: UUID, to color: TabGroupColor) {
        guard let at = groups.firstIndex(where: { $0.id == group }) else { return }
        groups[at].color = color
        saveSoon()
    }

    /// Dissolves a group: its tabs stay open, with no group.
    func deleteGroup(_ group: UUID) {
        groups.removeAll { $0.id == group }
        membership = membership.filter { $0.value != group }
        saveSoon()
    }

    /// Closes the tabs of a group, and the group with them.
    func closeGroup(_ group: UUID) {
        let ids = membership.filter { $0.value == group }.map(\.key)
        for id in ids { store.closeTab(id) }
        deleteGroup(group)
    }

    // MARK: Order

    /// A tab dropped on another: it takes the other's place, so it lands before it when it came from after it, and after it
    /// when it came from before it.
    func move(_ id: UInt64, onto target: UInt64) {
        let ids = store.state.tabs.map(\.id)
        guard id != target, let from = ids.firstIndex(of: id), let to = ids.firstIndex(of: target) else { return }
        if from > to {
            store.moveTab(id, before: target)
        } else if to + 1 < ids.count {
            store.moveTab(id, before: ids[to + 1])
        } else {
            moveToEnd(id)
        }
    }

    /// The model can only move a tab before another, so each tab that comes after this one goes before it.
    func moveToEnd(_ id: UInt64) {
        let ids = store.state.tabs.map(\.id)
        guard let at = ids.firstIndex(of: id), at + 1 < ids.count else { return }
        for later in ids[(at + 1)...] { _ = store.browser.moveBefore(id: later, target: id) }
        store.refresh()
    }

    // MARK: Saving

    /// Saves in half a second, when nothing else has changed by then. Private tabs are not written: while they are in front
    /// the notes of the regular tabs stay as they were.
    func saveSoon() {
        let state = store.state
        let tabs = state.privateMode ? saved.tabs : state.tabs.map {
            TabNote(address: $0.address, group: membership[$0.id], used: used[$0.id] ?? Date())
        }
        let next = TabExtrasFile(groups: groups, tabs: tabs, archive: archive)
        guard next != saved else { return }
        saved = next
        writing?.cancel()
        writing = Task {
            try? await Task.sleep(nanoseconds: 500_000_000)
            guard !Task.isCancelled else { return }
            Self.write(next)
        }
    }

    /// Writes what is waiting at once (the app is leaving the screen).
    func flush() {
        writing?.cancel()
        writing = nil
        Self.write(saved)
    }

    private static var fileURL: URL {
        let base = FileManager.default.urls(for: .applicationSupportDirectory, in: .userDomainMask)[0]
        let folder = base.appendingPathComponent("SID", isDirectory: true)
        try? FileManager.default.createDirectory(at: folder, withIntermediateDirectories: true)
        return folder.appendingPathComponent("tab-extras.json")
    }

    private static func read() -> TabExtrasFile {
        guard let data = try? Data(contentsOf: fileURL),
              let file = try? JSONDecoder().decode(TabExtrasFile.self, from: data)
        else { return TabExtrasFile() }
        return file
    }

    private static func write(_ file: TabExtrasFile) {
        guard let data = try? JSONEncoder().encode(file) else { return }
        try? data.write(to: fileURL, options: [.atomic, .completeFileProtectionUntilFirstUserAuthentication])
    }
}
