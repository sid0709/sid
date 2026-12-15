import XCTest
@testable import SID

final class SuggestionRowsTests: XCTestCase {
    private func page(_ address: String, title: String? = nil, bookmark: Bool = false) -> SuggestionRow {
        .page(title: title ?? address, host: "example.org", address: address, bookmark: bookmark)
    }

    private func merge(
        typed: String = "rust", opensAddress: Bool = false, answers: [SuggestionRow] = [], pages: [SuggestionRow] = [],
        tabs: [SuggestionRow] = [], engine: [String] = [], limit: Int = SuggestionRows.limit
    ) -> [SuggestionRow] {
        SuggestionRows.merge(
            typed: typed, opensAddress: opensAddress, answers: answers, pages: pages, tabs: tabs, engine: engine,
            limit: limit
        )
    }

    func testNothingTypedGivesNoRows() {
        XCTAssertTrue(merge(typed: "", pages: [page("https://example.org/a")], engine: ["rust"]).isEmpty)
        XCTAssertTrue(merge(typed: "   \t ", pages: [page("https://example.org/a")], engine: ["rust"]).isEmpty)
    }

    func testTheTypedTextComesFirstAndIsTrimmed() {
        let rows = merge(typed: "  rust  ", pages: [page("https://example.org/a")])
        XCTAssertEqual(rows.first, .typed(text: "rust", opensAddress: false))
    }

    func testTheTypedRowRemembersWhetherItOpensAnAddress() {
        XCTAssertEqual(merge(typed: "example.org", opensAddress: true), [.typed(text: "example.org", opensAddress: true)])
        XCTAssertEqual(merge(typed: "cats", opensAddress: false), [.typed(text: "cats", opensAddress: false)])
    }

    func testRowsComeInTheDocumentedOrder() {
        let answer = SuggestionRow.answer(sum: "2+2", result: "4")
        let bookmark = page("https://example.org/b", title: "Bookmark", bookmark: true)
        let visit = page("https://example.org/v", title: "Visit")
        let tab = SuggestionRow.tab(id: 7, title: "Open tab", host: "example.org")
        let rows = merge(
            answers: [answer], pages: [bookmark, visit], tabs: [tab], engine: ["rust lang", "rust book"]
        )
        XCTAssertEqual(rows, [
            .typed(text: "rust", opensAddress: false), answer, bookmark, visit, tab,
            .search("rust lang"), .search("rust book"),
        ])
    }

    func testAPageIsListedOnceByAddressAndTheFirstOneWins() {
        let first = page("https://example.org/a", title: "As a bookmark", bookmark: true)
        let again = page("https://example.org/a", title: "As a visit")
        let other = page("https://example.org/b")
        XCTAssertEqual(merge(pages: [first, again, other]), [.typed(text: "rust", opensAddress: false), first, other])
    }

    func testEngineWordsThatRepeatTheTextOrEachOtherAreDroppedIgnoringCase() {
        let rows = merge(typed: "Rust", engine: ["rust", "RUST lang", "Rust Lang", "  rust book  ", "", "   "])
        XCTAssertEqual(rows, [
            .typed(text: "Rust", opensAddress: false), .search("RUST lang"), .search("rust book"),
        ])
    }

    func testOpenTabsKeepTheirOrder() {
        let tabs: [SuggestionRow] = [
            .tab(id: 3, title: "Three", host: "three.example"),
            .tab(id: 1, title: "One", host: "one.example"),
            .tab(id: 2, title: "Two", host: "two.example"),
        ]
        XCTAssertEqual(Array(merge(tabs: tabs).dropFirst()), tabs)
    }

    func testTheLimitCutsFromTheEndSoPagesWinOverTabsAndEngineWords() {
        let answer = SuggestionRow.answer(sum: "1+1", result: "2")
        let pages = (1...12).map { page("https://example.org/\($0)") }
        let rows = merge(
            answers: [answer], pages: pages, tabs: [.tab(id: 9, title: "Tab", host: "example.org")], engine: ["rust lang"]
        )
        XCTAssertEqual(SuggestionRows.limit, 10)
        XCTAssertEqual(rows.count, 10)
        XCTAssertEqual(rows[0], .typed(text: "rust", opensAddress: false))
        XCTAssertEqual(rows[1], answer)
        XCTAssertEqual(rows.last, pages[7])
        XCTAssertFalse(rows.contains { if case .tab = $0 { return true } else if case .search = $0 { return true } else { return false } })
    }

    func testACustomLimitIsHonoured() {
        let pages = (1...5).map { page("https://example.org/\($0)") }
        XCTAssertEqual(merge(pages: pages, limit: 1).count, 1)
        XCTAssertEqual(merge(pages: pages, limit: 3), [.typed(text: "rust", opensAddress: false), pages[0], pages[1]])
    }

    func testAskSidFollowsTheTypedWords() {
        let rows = SuggestionRows.merge(
            typed: " what is rust ", opensAddress: false, answers: [], pages: [page("https://example.org/a")], tabs: [],
            engine: ["rust lang"], askSid: true)
        XCTAssertEqual(rows.prefix(2), [.typed(text: "what is rust", opensAddress: false), .askSid("what is rust")])
        XCTAssertEqual(rows.count, 4)
    }

    func testAskSidIsNotOfferedForAnAddressOrWhenOff() {
        let address = SuggestionRows.merge(
            typed: "example.org", opensAddress: true, answers: [], pages: [], tabs: [], engine: [], askSid: true)
        XCTAssertEqual(address, [.typed(text: "example.org", opensAddress: true)])
        let off = SuggestionRows.merge(typed: "cats", opensAddress: false, answers: [], pages: [], tabs: [], engine: [])
        XCTAssertFalse(off.contains(.askSid("cats")))
    }
}
