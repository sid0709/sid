import XCTest
@testable import SID

final class AccountEventTests: XCTestCase {
    func testServerEventRefreshesOnlyAfterACompleteRelevantFrame() {
        var frame = AccountEventFrame()
        XCTAssertFalse(frame.accept("event: inbox\r"))
        XCTAssertFalse(frame.accept("data: {}\r"))
        XCTAssertTrue(frame.accept("\r"))
        XCTAssertFalse(frame.accept(""))
        XCTAssertFalse(frame.accept(": heartbeat"))
        XCTAssertFalse(frame.accept(""))
        XCTAssertFalse(frame.accept("event: unrelated"))
        XCTAssertFalse(frame.accept(""))
        XCTAssertFalse(frame.accept("event: sync"))
        XCTAssertTrue(frame.accept(""))
    }
}
