import XCTest
@testable import SID

final class AccountEventTests: XCTestCase {
    func testServerEventRefreshesOnlyAfterACompleteRelevantFrame() {
        var frame = AccountEventFrame()
        XCTAssertNil(frame.accept("event: inbox\r"))
        XCTAssertNil(frame.accept("data: {}\r"))
        XCTAssertEqual(frame.accept("\r"), .data)
        XCTAssertNil(frame.accept(""))
        XCTAssertNil(frame.accept(": heartbeat"))
        XCTAssertNil(frame.accept(""))
        XCTAssertNil(frame.accept("event: unrelated"))
        XCTAssertNil(frame.accept(""))
        XCTAssertNil(frame.accept("event: sync"))
        XCTAssertEqual(frame.accept(""), .data)
    }

    func testRequestsForTheKeyAndDeletionsAreQuestionsForThisDevice() {
        var frame = AccountEventFrame()
        for name in ["join", "join-update", "deletion"] {
            XCTAssertNil(frame.accept("event: \(name)"))
            XCTAssertNil(frame.accept("data: {}"))
            XCTAssertEqual(frame.accept(""), .account, name)
        }
    }
}
