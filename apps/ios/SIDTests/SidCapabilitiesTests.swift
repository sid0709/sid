import XCTest
@testable import SID

final class SidCapabilitiesTests: XCTestCase {
    func testTheBuildSettingNamesTheLevel() {
        XCTAssertEqual(SidCapabilities.Level(name: "push"), .push)
        XCTAssertEqual(SidCapabilities.Level(name: " Browser "), .browser)
        XCTAssertEqual(SidCapabilities.Level(name: "none"), SidCapabilities.Level.none)
    }

    func testAnUnsetOrUnknownSettingIsNone() {
        XCTAssertEqual(SidCapabilities.Level(name: nil), SidCapabilities.Level.none)
        XCTAssertEqual(SidCapabilities.Level(name: "$(SID_CAPABILITIES)"), SidCapabilities.Level.none)
        XCTAssertEqual(SidCapabilities.Level(name: "everything"), SidCapabilities.Level.none)
    }

    func testBrowserIncludesPush() {
        XCTAssertTrue(SidCapabilities.Level.browser >= .push)
        XCTAssertTrue(SidCapabilities.Level.push > .none)
    }
}
