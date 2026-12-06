import XCTest
@testable import SID

/// A smoke test of the generated bindings and the Rust library inside the app; the rules themselves are tested in
/// `crates/mobile-bridge` (`cargo test -p mobile-bridge`).
final class BridgeTests: XCTestCase {
    private var folder: URL!

    override func setUpWithError() throws {
        folder = FileManager.default.temporaryDirectory.appendingPathComponent("sid-tests-\(UUID().uuidString)")
        try FileManager.default.createDirectory(at: folder, withIntermediateDirectories: true)
    }

    override func tearDownWithError() throws {
        try? FileManager.default.removeItem(at: folder)
    }

    private func library() -> MobileLibrary {
        MobileLibrary(path: folder.appendingPathComponent("library.json").path)
    }

    func testANewBrowserHasOneStartPageAndPrivateTabsAreASetOfTheirOwn() {
        let browser = MobileBrowser(session: "")
        XCTAssertEqual(browser.state().tabs.count, 1)
        XCTAssertEqual(browser.state().active?.isStartPage, true)
        let regular = browser.state().active!.id
        let secret = browser.open(address: "https://secret.example/", private: true, background: false)
        XCTAssertNotEqual(secret, regular)
        let state = browser.state()
        XCTAssertTrue(state.privateMode)
        XCTAssertEqual(state.privateCount, 1)
        XCTAssertFalse(browser.session().contains("secret.example"))
        browser.close(id: secret)
        XCTAssertFalse(browser.state().privateMode)
    }

    func testTheAddressBarsRules() {
        XCTAssertEqual(displayHost(address: "https://www.example.org/a?b=c"), "example.org")
        XCTAssertEqual(addressSecurity(address: "https://example.org/"), .secure)
        XCTAssertEqual(addressSecurity(address: "http://example.org/"), .notSecure)
        XCTAssertEqual(addressSecurity(address: "about:blank"), .none)
        XCTAssertTrue(isWebPage(address: "https://example.org/"))
        XCTAssertFalse(isWebPage(address: "javascript:alert(1)"))
        let words = library().addressFor(input: "rust ownership", private: false)
        XCTAssertTrue(isWebPage(address: words))
        XCTAssertTrue(words.contains("ownership"))
        XCTAssertEqual(library().addressFor(input: "https://example.org/x", private: false), "https://example.org/x")
    }

    func testBookmarksAndHistorySurviveARestart() {
        let first = library()
        XCTAssertTrue(first.toggleBookmark(title: "Example", address: "https://example.org/"))
        XCTAssertTrue(first.recordVisit(title: "Example", address: "https://example.org/a"))
        XCTAssertTrue(first.addBookmarkFolder(parent: [], title: "Work"))
        let second = library()
        XCTAssertTrue(second.isBookmarked(address: "https://example.org/"))
        XCTAssertEqual(second.history(query: "", offset: 0, limit: 10).first?.address, "https://example.org/a")
        XCTAssertEqual(second.bookmarkEntries(folder: []).filter(\.isFolder).first?.title, "Work")
        XCTAssertTrue(second.exportBookmarksHtml().contains("https://example.org/"))
    }

    func testAnHttpAddressIsAskedForOverHttpsUnlessItIsLocal() {
        let https = MobileHttps()
        XCTAssertEqual(https.upgrade(tab: 1, address: "http://example.org/", enabled: true), "https://example.org/")
        XCTAssertNil(https.upgrade(tab: 1, address: "http://example.org/", enabled: false))
        XCTAssertNil(https.upgrade(tab: 2, address: "http://localhost/", enabled: true))
        XCTAssertEqual(https.fallback(tab: 1, failed: "https://example.org/"), "http://example.org/")
    }

    func testTheErrorPageCarriesTheWordsItWasGiven() {
        let text = MobileErrorText(
            title: "No <secure> connection", message: "Message", detail: "", retry: "Try again", back: "Go back", proceed: ""
        )
        let html = errorPageHtml(text: text, address: "https://example.org/", proceedLink: nil, dark: false)
        XCTAssertTrue(html.contains("No &lt;secure&gt; connection"))
        XCTAssertTrue(html.contains("Try again"))
        XCTAssertFalse(html.contains("<secure>"))
    }

    func testDownloadNamesAreSafeAndUnique() {
        XCTAssertEqual(uniqueFileName(suggested: "a.pdf", taken: []), "a.pdf")
        XCTAssertEqual(uniqueFileName(suggested: "a.pdf", taken: ["a.pdf"]), "a (1).pdf")
        XCTAssertEqual(uniqueFileName(suggested: "../../etc/passwd", taken: []), "passwd")
        XCTAssertNotNil(downloadWarning(fileName: "setup.exe", address: "https://example.org/setup.exe"))
        XCTAssertNil(downloadWarning(fileName: "photo.jpg", address: "https://example.org/photo.jpg"))
    }

    func testTheBlockerHasNothingToBuildBeforeItsListsAreDownloaded() {
        let shields = MobileShields(folder: folder.appendingPathComponent("shields").path)
        XCTAssertTrue(shields.buildRuleLists().isEmpty)
        XCTAssertFalse(shields.hasLists())
        XCTAssertEqual(shields.listsToFetch().count, filterLists().count)
    }

    func testSyncIsOffAndSendsNothing() {
        XCTAssertFalse(syncEnabled())
        let sync = MobileSync()
        XCTAssertFalse(sync.signedIn())
        XCTAssertTrue(sync.devices().isEmpty)
        XCTAssertThrowsError(try sync.sendTab(deviceId: "d", title: "t", address: "https://example.org/"))
    }
}
