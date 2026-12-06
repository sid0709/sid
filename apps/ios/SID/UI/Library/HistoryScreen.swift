import SwiftUI

/// The pages visited, newest first, grouped by day, with a search and a way to clear them. `onOpen` gets the address
/// of the page that was chosen; the presenter closes the screen.
struct HistoryScreen: View {
    let onOpen: (String) -> Void

    @Environment(\.dismiss) private var dismiss
    @EnvironmentObject private var store: BrowserStore
    @State private var query = ""
    @State private var visits: [MobileVisit] = []
    /// `visits` under their days; made again whenever `visits` changes.
    @State private var days: [HistoryDay] = []
    @State private var hasMore = false
    /// The query the rows on screen answer; nil until the first load is done.
    @State private var loadedQuery: String?
    @State private var clearing = false
    @State private var message: String?

    /// Rows read from the bridge at a time: the history holds up to 10,000 visits.
    private static let pageSize = 100
    /// How long typing pauses before the search runs.
    private static let searchDelay: Duration = .milliseconds(150)

    private struct LoadKey: Hashable {
        let version: Int
        let query: String
    }

    private var words: String {
        query.trimmingCharacters(in: .whitespacesAndNewlines)
    }

    var body: some View {
        NavigationStack {
            List {
                ForEach(days) { day in
                    Section {
                        ForEach(day.items) { item in
                            row(item)
                        }
                    } header: {
                        Text(day.title)
                    }
                }
                if hasMore {
                    // Shown only at the end of the list: reaching it loads the next page.
                    HStack {
                        Spacer()
                        ProgressView()
                        Spacer()
                    }
                    .listRowSeparator(.hidden)
                    .onAppear { loadMore() }
                }
            }
            .listStyle(.plain)
            .overlay { emptyState }
            .navigationTitle(t("library_history_title"))
            .navigationBarTitleDisplayMode(.inline)
            .searchable(text: $query, prompt: t("library_history_search"))
            .textInputAutocapitalization(.never)
            .autocorrectionDisabled()
            .toolbar {
                ToolbarItemGroup(placement: .topBarTrailing) {
                    Button {
                        clearing = true
                    } label: {
                        Label(t("library_history_clear"), systemImage: "trash")
                    }
                    DoneButton { dismiss() }
                }
            }
            .task(id: LoadKey(version: store.libraryVersion, query: words)) { await reload() }
            .confirmationDialog(t("library_history_clear"), isPresented: $clearing, titleVisibility: .visible) {
                Button(t("library_history_clear_hour"), role: .destructive) { clear(.hour) }
                Button(t("library_history_clear_today"), role: .destructive) { clear(.today) }
                Button(t("library_history_clear_all"), role: .destructive) { clear(.all) }
                Button(t("common_cancel"), role: .cancel) {}
            } message: {
                Text(t("library_history_clear_message"))
            }
        }
        .libraryMessage($message)
    }

    private func row(_ item: HistoryItem) -> some View {
        let address = item.visit.address
        let host = hostOrAddress(address)
        return Button {
            onOpen(address)
        } label: {
            PageRowLabel(
                title: item.visit.title,
                address: address,
                detail: item.time.isEmpty ? host : t("library_history_detail", host, item.time),
                systemImage: "clock"
            )
        }
        .buttonStyle(.plain)
        .swipeActions(edge: .trailing, allowsFullSwipe: true) {
            Button(role: .destructive) {
                remove(address)
            } label: {
                Label(t("common_delete"), systemImage: "trash")
            }
        }
        .contextMenu {
            PageMenuItems(address: address, message: $message)
            Divider()
            Button(role: .destructive) {
                remove(address)
            } label: {
                Label(t("common_delete"), systemImage: "trash")
            }
        }
    }

    @ViewBuilder
    private var emptyState: some View {
        if visits.isEmpty && loadedQuery == words {
            if words.isEmpty {
                LibraryEmpty(
                    title: t("library_history_empty_title"),
                    message: t("library_history_empty_message"),
                    systemImage: "clock"
                )
            } else {
                LibraryEmpty(title: t("library_history_no_results"), systemImage: "magnifyingglass")
            }
        }
    }

    // MARK: Loading and changes

    /// Starts again from the newest visit when the words or the library change, keeping as many rows as were loaded.
    private func reload() async {
        let current = words
        if !current.isEmpty {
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
        days = HistoryGrouping.group(list, earlier: t("library_history_earlier"))
    }

    private func remove(_ address: String) {
        if store.library.removeVisit(address: address) { store.libraryChanged() }
    }

    private func clear(_ range: HistoryClearRange) {
        store.library.clearHistory(since: range.since())
        store.libraryChanged()
        message = t("library_history_cleared")
    }
}
