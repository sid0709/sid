import SwiftUI

/// The pages visited, newest first, grouped by day, with a search and a way to clear them. A visit is thrown away by
/// pulling its row to the left, as in the design. `onOpen` gets the address of the page that was chosen; the presenter
/// closes the screen.
struct HistoryScreen: View {
    let onOpen: (String) -> Void

    @EnvironmentObject private var store: BrowserStore
    @StateObject private var overlays = LibraryOverlays()
    @State private var query = ""
    @State private var visits: [MobileVisit] = []
    /// `visits` under their days; made again whenever `visits` changes.
    @State private var rows: [HistoryRow] = []
    @State private var hasMore = false
    /// The query the rows on screen answer; nil until the first load is done.
    @State private var loadedQuery: String?

    /// Rows read from the bridge at a time: the history holds up to 10,000 visits.
    private static let pageSize = 100
    /// How long typing pauses before the search runs.
    private static let searchDelay: Duration = .milliseconds(150)

    private struct LoadKey: Hashable {
        let version: Int
        let words: String
    }

    private var words: String {
        query.trimmingCharacters(in: .whitespacesAndNewlines)
    }

    var body: some View {
        LibraryPage(
            section: .history,
            title: t("library_history_title"),
            overlays: overlays,
            search: LibrarySearch(text: $query, placeholder: t("library_history_search"))
        ) {
            LibraryHeaderButton(icon: "trash", label: t("library_history_clear"), action: askClear)
        } content: {
            content
        }
        .task(id: LoadKey(version: store.libraryVersion, words: words)) { await reload() }
    }

    @ViewBuilder
    private var content: some View {
        if rows.isEmpty {
            if loadedQuery == words {
                if words.isEmpty {
                    LibraryEmpty(
                        icon: "clock", title: t("library_history_empty_title"), message: t("library_history_empty_message")
                    )
                } else {
                    LibraryEmpty(icon: "search", title: t("library_history_no_results"))
                }
            }
        } else {
            LibraryList {
                ForEach(rows) { row in
                    switch row {
                    case .day(_, let label):
                        LibraryDayHeading(label: label)
                    case .visit(_, let visit, let time):
                        VisitRow(
                            visit: visit,
                            time: time,
                            onOpen: { onOpen(visit.address) },
                            onDelete: {
                                if store.library.removeVisit(address: visit.address) { store.libraryChanged() }
                            },
                            onMessage: overlays.showToast
                        )
                    }
                }
                if hasMore {
                    // Shown only at the end of the list: reaching it loads the next page.
                    LibraryLoadingMore()
                        .onAppear { loadMore() }
                }
            }
        }
    }

    // MARK: Clearing

    /// Last hour, today or all of it: one choice, then Clear.
    private func askClear() {
        let title = t("library_history_clear")
        overlays.open(
            LibrarySheet(label: title) { close in
                AnyView(
                    ClearHistoryBody(title: title, message: t("library_history_clear_message"), close: close) { range in
                        store.library.clearHistory(since: range.since())
                        store.libraryChanged()
                        overlays.showToast(t("library_history_cleared"))
                    }
                )
            }
        )
    }

    // MARK: Loading

    /// Starts again from the newest visit when the words or the library change, keeping as many rows as were loaded.
    /// Typing waits a moment before it searches; a change in the library under the words on screen shows at once, so
    /// a visit thrown away does not come back for a moment.
    private func reload() async {
        let current = words
        if !current.isEmpty && loadedQuery != current {
            try? await Task.sleep(for: Self.searchDelay)
            if Task.isCancelled { return }
        }
        let keep = loadedQuery == current ? max(Self.pageSize, visits.count) : Self.pageSize
        let loaded = store.library.history(query: current, offset: 0, limit: UInt32(keep))
        show(loaded)
        hasMore = loaded.count >= keep
        loadedQuery = current
    }

    private func loadMore() {
        let current = words
        guard hasMore, loadedQuery == current else { return }
        let next = store.library.history(query: current, offset: UInt32(visits.count), limit: UInt32(Self.pageSize))
        show(visits + next)
        hasMore = next.count >= Self.pageSize
    }

    private func show(_ list: [MobileVisit]) {
        visits = list
        let labels = DayLabels(
            today: t("library_history_today"), yesterday: t("library_history_yesterday"), earlier: t("library_history_earlier")
        )
        rows = HistoryGrouping.group(list, labels: labels)
    }
}

private struct VisitRow: View {
    let visit: MobileVisit
    let time: String
    let onOpen: () -> Void
    let onDelete: () -> Void
    let onMessage: (String) -> Void

    var body: some View {
        let title = visit.title.isEmpty ? visit.address : visit.title
        let host = hostOrAddress(visit.address)
        LibrarySwipeRow(identity: visit, onThrown: onDelete) {
            LibraryRow(
                onClick: onOpen,
                endPadding: 6,
                lead: { SiteFav(host: host) },
                trailing: {
                    if !time.isEmpty { LibraryRowMeta(time) }
                    LibraryRowMenu(label: t("library_options_for", title)) { close in
                        PageMenuItems(address: visit.address, close: close, onMessage: onMessage)
                        LibraryPopDivider()
                        LibraryPopItem(icon: "trash", label: t("common_delete"), danger: true) {
                            close()
                            onDelete()
                        }
                    }
                }
            ) {
                LibraryRowTitle(title)
                LibraryRowSub(host)
            }
        }
    }
}

/// What the clear-history sheet holds: the heading, the three ranges and the buttons. `onClear` gets the range once
/// the sheet is on its way out.
private struct ClearHistoryBody: View {
    let title: String
    let message: String
    let close: () -> Void
    let onClear: (HistoryClearRange) -> Void
    @State private var range = HistoryClearRange.hour

    var body: some View {
        let ranges = HistoryClearRange.allCases
        VStack(spacing: 0) {
            LibrarySheetHeading(title: title, message: message)
            LibraryChoiceList(
                labels: ranges.map(\.label), selected: ranges.firstIndex(of: range) ?? 0
            ) { range = ranges[$0] }
            LibrarySheetButtons(
                ok: t("common_clear"),
                onOk: {
                    close()
                    onClear(range)
                },
                onCancel: close,
                danger: true
            )
        }
    }
}
