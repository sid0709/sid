import XCTest
@testable import SID

@MainActor
final class AccountSyncChoicesTests: XCTestCase {
    private func freshDefaults() -> UserDefaults {
        let name = "sid.tests.sync." + UUID().uuidString
        let defaults = UserDefaults(suiteName: name)!
        defaults.removePersistentDomain(forName: name)
        return defaults
    }

    func testAnEarlierVersionsSwitchesAreCarriedOver() {
        let defaults = freshDefaults()
        defaults.set(["bookmarks", "readingList"], forKey: "sid.account.syncLibrary")
        defaults.set(true, forKey: "sid.account.syncTabs")
        let choices = AccountSyncChoices(defaults: defaults)
        XCTAssertFalse(choices.everything)
        XCTAssertEqual(choices.chosen, [.bookmarks, .readingList, .openTabs])
        XCTAssertFalse(choices.syncs(.passwords))
    }

    func testEverythingLocksTheSwitchesAndCustomizingStartsWithAllOn() {
        let defaults = freshDefaults()
        let choices = AccountSyncChoices(defaults: defaults)
        XCTAssertFalse(choices.syncsAnything)
        choices.chooseEverything(true)
        XCTAssertTrue(AccountSyncChoices.Item.allCases.allSatisfy { choices.syncs($0) })
        choices.set(.passwords, false)
        XCTAssertTrue(choices.syncs(.passwords), "a switch stays on while everything syncs")
        choices.chooseEverything(false)
        XCTAssertEqual(choices.chosen, Set(AccountSyncChoices.Item.allCases))
        choices.set(.passwords, false)
        XCTAssertFalse(choices.syncs(.passwords))
        XCTAssertEqual(AccountSyncChoices(defaults: defaults).chosen, choices.chosen)
        XCTAssertNil(defaults.object(forKey: "sid.account.syncTabs"))
        choices.clear()
        XCTAssertFalse(AccountSyncChoices(defaults: defaults).syncsAnything)
    }
}
