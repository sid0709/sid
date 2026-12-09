import SwiftUI

/// One row under the address bar.
enum SuggestionRow: Identifiable, Equatable {
    /// What was typed: opened as an address, or searched for with the engine called `engineName` (empty when unknown).
    case typed(text: String, opensAddress: Bool, engineName: String = "")
    /// The answer to a sum or a unit conversion.
    case answer(sum: String, result: String)
    /// A bookmark or a visited page.
    case page(title: String, host: String, address: String, bookmark: Bool)
    /// An open tab to switch to.
    case tab(id: UInt64, title: String, host: String)
    /// A suggestion from the search engine.
    case search(String)

    var id: String {
        switch self {
        case let .typed(text, _, _): return "typed:\(text)"
        case let .answer(sum, _): return "answer:\(sum)"
        case let .page(_, _, address, _): return "page:\(address)"
        case let .tab(id, _, _): return "tab:\(id)"
        case let .search(text): return "search:\(text)"
        }
    }
}

enum SuggestionRows {
    /// Most rows shown at once.
    static let limit = 10

    /// Typed text first, then what the library knows (answers, then pages), then open tabs, then the engine's
    /// suggestions. A page is listed once; an engine suggestion that repeats the typed text or an earlier one is dropped.
    static func merge(
        typed: String, opensAddress: Bool, answers: [SuggestionRow], pages: [SuggestionRow],
        tabs: [SuggestionRow], engine: [String], limit: Int = SuggestionRows.limit, engineName: String = ""
    ) -> [SuggestionRow] {
        let text = typed.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !text.isEmpty else { return [] }
        var rows: [SuggestionRow] = [.typed(text: text, opensAddress: opensAddress, engineName: engineName)]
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
    private var local: (typed: String, opens: Bool, engineName: String, answers: [SuggestionRow], pages: [SuggestionRow], tabs: [SuggestionRow])?
    private var fetch: Task<Void, Never>?

    func update(text: String, store: BrowserStore) {
        fetch?.cancel()
        let query = text.trimmingCharacters(in: .whitespacesAndNewlines)
        engine = []
        guard !query.isEmpty else {
            local = nil
            rows = []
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
        local = (query, opens, engine?.name ?? "", answers, pages, tabs)
        merge()
        guard let url = store.library.searchSuggestionUrl(query: query, private: isPrivate) else { return }
        fetch = Task { [weak self] in
            try? await Task.sleep(for: .milliseconds(250))
            guard !Task.isCancelled, let body = await Self.get(url) else { return }
            self?.engine = parseSearchSuggestions(body: body)
            self?.merge()
        }
    }

    private func merge() {
        guard let local else { return }
        rows = SuggestionRows.merge(
            typed: local.typed, opensAddress: local.opens, answers: local.answers, pages: local.pages,
            tabs: local.tabs, engine: engine, engineName: local.engineName
        )
    }

    nonisolated private static func get(_ address: String) async -> String? {
        guard let url = URL(string: address), url.scheme == "https" else { return nil }
        var request = URLRequest(url: url, cachePolicy: .reloadIgnoringLocalCacheData, timeoutInterval: 5)
        request.setValue("application/json", forHTTPHeaderField: "Accept")
        guard let (data, response) = try? await URLSession.shared.data(for: request),
              (response as? HTTPURLResponse)?.statusCode == 200, data.count <= 65_536 else { return nil }
        return String(data: data, encoding: .utf8)
    }
}
