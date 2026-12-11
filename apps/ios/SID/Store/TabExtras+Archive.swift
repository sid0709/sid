import SwiftUI

/// The archive keeps this many closed tabs; the oldest are dropped past it.
private let ARCHIVE_LIMIT = 200

// Tabs that rest. With "Close tabs" on, a tab that was not in front for as long as the person chose is closed when the app
// opens, and what it showed is kept in the archive, from which it can be opened again. A tab in a group, the tab in front
// and a tab with nothing on it are never touched; only regular tabs are looked at.

extension TabExtras {
    /// Closes the tabs that rested too long. It does nothing while private tabs are in front (the regular ones cannot be
    /// seen then) and runs again as soon as the regular set is back.
    func sweepIfDue() {
        guard let rest = prefs.closeAfter.seconds else { return }
        let state = store.state
        guard !state.privateMode else { return }
        let now = Date()
        let front = state.active?.id
        let old = state.tabs.filter { tab in
            tab.id != front && membership[tab.id] == nil && now.timeIntervalSince(used[tab.id] ?? now) > rest
        }
        guard !old.isEmpty else { return }
        var kept = 0
        for tab in old {
            if !tab.isStartPage && isWebPage(address: tab.address) {
                archive.insert(ArchivedTab(address: tab.address, title: tab.title, closed: now), at: 0)
                kept += 1
            }
            store.closeTab(tab.id)
        }
        if archive.count > ARCHIVE_LIMIT { archive.removeLast(archive.count - ARCHIVE_LIMIT) }
        saveSoon()
        if kept > 0 { store.toast(tplural("ios_tx_archived_toast", kept)) }
    }

    /// Opens an archived tab again, in front, and takes it out of the archive.
    func reopen(_ item: ArchivedTab) {
        guard !store.state.privateMode else { return }
        archive.removeAll { $0.id == item.id }
        saveSoon()
        store.openTab(item.address, inPrivate: false)
    }

    /// Opens every archived tab again, behind the one in front.
    func reopenAll() {
        guard !store.state.privateMode else { return }
        let all = archive
        archive = []
        saveSoon()
        for item in all.reversed() { store.openTab(item.address, inPrivate: false, background: true) }
    }

    func forget(_ item: ArchivedTab) {
        archive.removeAll { $0.id == item.id }
        saveSoon()
    }

    func clearArchive() {
        archive = []
        saveSoon()
    }
}
