import SwiftUI

/// The list under the address bar (`.omni-list`) on the page's blurred, tinted ground. Each callback gets what its row
/// stands for. `onFill` puts a row's words into the address field (the arrow at the end of a row); without it the rows
/// have no arrow. With the bar at the foot of a phone the first row stands next to the bar and the others go up from it.
struct SuggestionList: View {
    @Environment(\.sid) private var sid
    @ObservedObject private var prefs = ChromePrefs.shared
    let rows: [SuggestionRow]
    let onTyped: (String) -> Void
    let onPage: (String) -> Void
    let onTab: (UInt64) -> Void
    let onSearch: (String) -> Void
    let onAnswer: (String) -> Void
    /// Ask Sid about the page with the typed words.
    let onAskSid: ((String) -> Void)?
    let onFill: ((String) -> Void)?
    /// What the two chips under an opened address do (`.chips`): copy it, share it.
    let onCopyAddress: (() -> Void)?
    let onShare: (() -> Void)?

    init(
        rows: [SuggestionRow], onTyped: @escaping (String) -> Void, onPage: @escaping (String) -> Void,
        onTab: @escaping (UInt64) -> Void, onSearch: @escaping (String) -> Void, onAnswer: @escaping (String) -> Void,
        onAskSid: ((String) -> Void)? = nil, onFill: ((String) -> Void)? = nil, onCopyAddress: (() -> Void)? = nil,
        onShare: (() -> Void)? = nil
    ) {
        self.onCopyAddress = onCopyAddress
        self.onShare = onShare
        self.rows = rows
        self.onTyped = onTyped
        self.onPage = onPage
        self.onTab = onTab
        self.onSearch = onSearch
        self.onAnswer = onAnswer
        self.onAskSid = onAskSid
        self.onFill = onFill
    }

    var body: some View {
        GeometryReader { screen in
            let atBottom = screen.size.width < 600 && !prefs.barOnTop
            let query: String = { if case let .typed(text, _, _)? = rows.first { return text } else { return "" } }()
            ScrollView {
                VStack(spacing: 0) {
                    // `column-reverse`: the first row is the one nearest the bar at the bottom.
                    ForEach(Array(rows.enumerated()).sorted { atBottom ? $0.offset > $1.offset : $0.offset < $1.offset }, id: \.element.id) { index, row in
                        line(row, best: index == 0, query: query)
                    }
                }
                .padding(.vertical, atBottom ? 6 : 4)
                .frame(maxWidth: .infinity)
            }
            .defaultScrollAnchor(atBottom ? .bottom : .top)
            .scrollDismissesKeyboard(.never)
        }
        .background {
            ZStack {
                Rectangle().fill(.ultraThinMaterial)
                sid.bg.opacity(0.78)
            }
        }
    }

    private func fill(_ text: String) -> (() -> Void)? {
        onFill.map { fill in { fill(text) } }
    }

    @ViewBuilder
    private func line(_ row: SuggestionRow, best: Bool, query: String) -> some View {
        switch row {
        case let .typed(text, opens, engineName):
            SuggestionLine(
                icon: opens ? "globe" : "search", title: text, query: query,
                sub: opens ? t("common_open") : (engineName.isEmpty ? t("common_search") : t("sheets_suggest_search_with", engineName)),
                best: best, description: t(opens ? "address_open_typed" : "address_search_typed", text),
                onClick: { onTyped(text) }, onFill: fill(text))
        case let .askSid(text):
            SuggestionLine(
                icon: "sparkles", title: text, query: query, sub: t("sid_ask_row"), best: best, accent: true,
                description: t("sid_ask_row_spoken", text), onClick: { onAskSid?(text) })
        case let .answer(sum, result):
            AnswerSuggestion(sum: sum, result: result) { onAnswer(result) }
        case let .page(title, host, address, bookmark):
            SuggestionLine(
                icon: bookmark ? "bm" : "clock", title: title, query: query,
                sub: t("sheets_suggest_kind_host", t(bookmark ? "address_kind_bookmark" : "address_kind_history"), host),
                best: best, onClick: { onPage(address) }, onFill: fill(address))
        case let .tab(id, title, host):
            SuggestionLine(
                icon: "grid", title: title, query: query, sub: t("address_switch_to_tab", host), best: best, accent: true,
                onClick: { onTab(id) })
        case let .search(text):
            SuggestionLine(icon: "search", title: text, query: query, sub: nil, best: best, onClick: { onSearch(text) }, onFill: fill(text))
        case let .head(title):
            // `.sg-h`: 12 pt, 700, muted, a little letter-spacing, 12 / 18 / 4 around it.
            Text(verbatim: title)
                .font(agFont(12, 700))
                .tracking(0.36)
                .foregroundStyle(sid.muted)
                .padding(EdgeInsets(top: 12, leading: 18, bottom: 4, trailing: 18))
                .frame(maxWidth: .infinity, alignment: .leading)
                .accessibilityAddTraits(.isHeader)
        case .chips:
            // `.chips`: two pills side by side under an opened address.
            SidGlassGroup(spacing: 8) {
                HStack(spacing: 8) {
                    OmniChip(icon: "copy", title: t("chrome_copy_address")) { onCopyAddress?() }
                    OmniChip(icon: "share", title: t("common_share")) { onShare?() }
                }
            }
            .padding(.horizontal, 14)
            .padding(.vertical, 6)
            .frame(maxWidth: .infinity, alignment: .leading)
        }
    }
}

/// A pill under an opened address (`.chip`): 38 pt tall, the wash colour, an icon and a short label.
private struct OmniChip: View {
    @Environment(\.sid) private var sid
    let icon: String
    let title: String
    let action: () -> Void

    var body: some View {
        Button(action: action) {
            HStack(spacing: 7) {
                SidIcon(icon, size: 17, tint: sid.muted)
                Text(verbatim: title).font(agFont(13.5, 620)).foregroundStyle(sid.ink).lineLimit(1)
            }
            .padding(.horizontal, 14)
            .frame(height: 38)
            .contentShape(Capsule())
        }
        .buttonStyle(.plain)
        .sidGlass(Capsule(), fallback: sid.wash, interactive: true)
    }
}
