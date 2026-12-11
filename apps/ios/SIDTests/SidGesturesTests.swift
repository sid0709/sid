import XCTest
@testable import SID

final class SidGesturesTests: XCTestCase {
    private func gate(
        sidOn: Bool = true, switchOn: Bool = true, privateTab: Bool = false, onPage: Bool = true, busy: Bool = false,
        sinceLast: TimeInterval = 60
    ) -> SidGestureGate {
        SidGestureGate(
            sidOn: sidOn, switchOn: switchOn, privateTab: privateTab, onPage: onPage, busy: busy, sinceLast: sinceLast)
    }

    func testAGestureSummarizesARegularPage() {
        XCTAssertTrue(gate().allows)
    }

    func testEachConditionCanStopIt() {
        XCTAssertFalse(gate(sidOn: false).allows)
        XCTAssertFalse(gate(switchOn: false).allows)
        XCTAssertFalse(gate(privateTab: true).allows)
        XCTAssertFalse(gate(onPage: false).allows)
        XCTAssertFalse(gate(busy: true).allows)
    }

    func testAShakeFeltTwiceAsksOnce() {
        XCTAssertFalse(gate(sinceLast: 0.4).allows)
        XCTAssertTrue(gate(sinceLast: SidGestureGate.pause).allows)
    }

    func testAPinchCountsOnlyFromTheSmallestZoom() {
        XCTAssertTrue(SidPinch.atMinimum(zoom: 1, minimum: 1))
        XCTAssertTrue(SidPinch.atMinimum(zoom: 0.401, minimum: 0.4))
        XCTAssertFalse(SidPinch.atMinimum(zoom: 1.5, minimum: 1))
    }

    func testAPinchHasToCloseFarEnough() {
        XCTAssertTrue(SidPinch.closed(scale: 0.5))
        XCTAssertTrue(SidPinch.closed(scale: SidPinch.threshold))
        XCTAssertFalse(SidPinch.closed(scale: 0.9))
        XCTAssertFalse(SidPinch.closed(scale: 1.4))
        XCTAssertFalse(SidPinch.closed(scale: 0))
    }
}
