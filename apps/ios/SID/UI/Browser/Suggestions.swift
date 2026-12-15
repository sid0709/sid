import SwiftUI

/// One row under the address bar.
enum SuggestionRow: Identifiable, Equatable {
    /// What was typed: opened as an address, or searched for with the engine called `engineName` (empty when unknown).
    case typed(text: String, opensAddress: Bool, engineName: String = "")
    /// Ask Sid about the page in front with what was typed (`sid_ask_row`): its chat opens with the question.
    case askSid(String)
    /// The answer to a sum or a unit conversion.
    case answer(sum: String, result: String)
    /// A bookmark or a visited page.
    case page(title: String, host: String, address: String, bookmark: Bool)
    /// An open tab to switch to.
    case tab(id: UInt64, title: String, host: String)
    /// A suggestion from the search engine.
    case search(String)
    /// A small heading over a group of rows (`.sg-h`).
    case head(String)
    /// The "Copy address" and "Share" chips under an address that has just been opened for editing (`.chips`).
    case chips

    var id: String {
        switch self {
        case let .typed(text, _, _): return "typed:\(text)"
        case let .askSid(text): return "ask:\(text)"
        case let .answer(sum, _): return "answer:\(sum)"
        case let .page(_, _, address, _): return "page:\(address)"
        case let .tab(id, _, _): return "tab:\(id)"
        case let .search(text): return "search:\(text)"
        case let .head(title): return "head:\(title)"
        case .chips: return "chips"
        }
    }
}

enum SuggestionRows {
    /// Most rows shown at once.
    static let limit = 10

    /// What shows before anything is typed (`buildRows('')` in the prototype): the bookmarks (3) and the last visited pages
    /// (5), each group under its heading. With the bar at the bottom the list is read from the field upwards, so a heading
    /// comes after its rows; with the bar on top it comes before them.
    static func empty(
        bookmarks: [SuggestionRow], history: [SuggestionRow], barOnTop: Bool, bookmarksTitle: String, historyTitle: String
    ) -> [SuggestionRow] {
        func group(_ title: String, _ rows: [SuggestionRow]) -> [SuggestionRow] {
            if rows.isEmpty { return [] }
            return barOnTop ? [.head(title)] + rows : rows + [.head(title)]
        }
        return group(bookmarksTitle, bookmarks) + group(historyTitle, history)
    }

    /// Typed text first, then Ask Sid (when `askSid`, for words that are not an address), then what the library knows
    /// (answers, then pages), then open tabs, then the engine's suggestions. A page is listed once; an engine suggestion that
    /// repeats the typed text or an earlier one is dropped.
    static func merge(
        typed: String, opensAddress: Bool, answers: [SuggestionRow], pages: [SuggestionRow],
        tabs: [SuggestionRow], engine: [String], limit: Int = SuggestionRows.limit, engineName: String = "",
        askSid: Bool = false
    ) -> [SuggestionRow] {
        let text = typed.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !text.isEmpty else { return [] }
        var rows: [SuggestionRow] = [.typed(text: text, opensAddress: opensAddress, engineName: engineName)]
        if askSid, !opensAddress { rows.append(.askSid(text)) }
        rows += answers
        var seen = Set<String>()
        for row in pages where seen.insert(row.id).inserted { rows.append(row) }
        rows += tabs
        var words: Set<String> = [text.lowercased()]
        for word in engine {
            let clean = word.trimmingCharacters(in: .whitespacesAndNewlines)
            if !clean.isEmpty, words.insert(clean.lowercased()).inserted { rows.append(.search(clean)) }
        }
        return Array(rows.prefix(limit))
    }
}

/// The rows for what is typed: what the library knows at once, then the search engine's suggestions when they
/// arrive (after 250 ms without typing, and never in a private tab).
@MainActor
final class SuggestionModel: ObservableObject {
    @Published private(set) var rows: [SuggestionRow] = []
    private var engine: [String] = []
    private var local: (
        typed: String, opens: Bool, engineName: String, answers: [SuggestionRow], pages: [SuggestionRow], tabs: [SuggestionRow],
        askSid: Bool
    )?
    private var fetch: Task<Void, Never>?

    func update(text: String, store: BrowserStore) {
        fetch?.cancel()
        let query = text.trimmingCharacters(in: .whitespacesAndNewlines)
        engine = []
        guard !query.isEmpty else {
            local = nil
            rows = Self.emptyRows(store: store)
            return
        }
        let isPrivate = store.state.privateMode
        let address = store.library.addressFor(input: query, private: isPrivate)
        let engine = searchEngines().first { $0.key == store.settings.searchEngine }
        // Text that turned into the engine's search address is a search; anything else is an address.
        let opens = engine == nil || !address.hasPrefix("\(engine?.endpoint ?? "")?q=")
        var answers: [SuggestionRow] = []
        var pages: [SuggestionRow] = []
        for suggestion in store.library.suggest(query: query) {
            if suggestion.kind == .answer {
                answers.append(.answer(sum: suggestion.title, result: suggestion.address))
            } else {
                pages.append(.page(
                    title: suggestion.title, host: suggestion.detail, address: suggestion.address,
                    bookmark: suggestion.kind == .bookmark
                ))
            }
        }
        let tabs: [SuggestionRow] = store.browser.tabMatches(query: query, limit: 3).map { tab in
            let host = displayHost(address: tab.address)
            return .tab(id: tab.id, title: tab.title.isEmpty ? (host.isEmpty ? tab.address : host) : tab.title, host: host)
        }
        // Sid answers about the page in front, so it is offered over a web page only, and never in a private tab (where
        // Sid's button is not shown either).
        let onPage = store.state.active.map { !$0.isStartPage } ?? false && store.activePage != nil
        let askSid = ChromePrefs.shared.sidOn && !isPrivate && onPage
        local = (query, opens, engine?.name ?? "", answers, pages, tabs, askSid)
        merge()
        guard let url = store.library.searchSuggestionUrl(query: query, private: isPrivate) else { return }
        fetch = Task { [weak self] in
            try? await Task.sleep(for: .milliseconds(250))
            guard !Task.isCancelled, let body = await Self.get(url) else { return }
            self?.engine = parseSearchSuggestions(body: body)
            self?.merge()
        }
    }

    /// The bookmarks and recent pages shown while the field is empty.
    private static func emptyRows(store: BrowserStore) -> [SuggestionRow] {
        let marks: [SuggestionRow] = store.library.bookmarkEntries(folder: []).filter { !$0.isFolder }.prefix(3).map {
            .page(title: $0.title, host: displayHost(address: $0.address), address: $0.address, bookmark: true)
        }
        var seen = Set<String>()
        let recent: [SuggestionRow] = store.library.history(query: "", offset: 0, limit: 12).filter { seen.insert($0.address).inserted }.prefix(5).map {
            .page(title: $0.title.isEmpty ? displayHost(address: $0.address) : $0.title, host: displayHost(address: $0.address), address: $0.address, bookmark: false)
        }
        return SuggestionRows.empty(
            bookmarks: marks, history: recent, barOnTop: ChromePrefs.shared.barOnTop,
            bookmarksTitle: t("menu_bookmarks"), historyTitle: t("chrome_omni_recent"))
    }

    private func merge() {
        guard let local else { return }
        rows = SuggestionRows.merge(
            typed: local.typed, opensAddress: local.opens, answers: local.answers, pages: local.pages,
            tabs: local.tabs, engine: engine, engineName: local.engineName, askSid: local.askSid
        )
    }

    nonisolated private static func get(_ address: String) async -> String? {
        guard let url = URL(string: address), url.scheme == "https" else { return nil }
        var request = URLRequest(url: url, cachePolicy: .reloadIgnoringLocalCacheData, timeoutInterval: 5)
        request.setValue("application/json", forHTTPHeaderField: "Accept")
        let session = await ProxyPrefs.shared.session
        guard let (data, response) = try? await session.data(for: request),
              (response as? HTTPURLResponse)?.statusCode == 200, data.count <= 65_536 else { return nil }
        return String(data: data, encoding: .utf8)
    }
}
