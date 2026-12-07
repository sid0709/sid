import XCTest
@testable import SID

final class LinkHitTestTests: XCTestCase {
    func testALinkAndAnImageBecomeATarget() {
        let json = #"{"link":"https://example.org/a","image":"https://example.org/a.png","text":"Example"}"#
        let target = LinkHitTest.target(json, isPrivate: false)
        XCTAssertEqual(target?.link, "https://example.org/a")
        XCTAssertEqual(target?.image, "https://example.org/a.png")
        XCTAssertEqual(target?.text, "Example")
        XCTAssertEqual(target?.isPrivate, false)
    }

    func testOnlyWebAddressesBecomeTargets() {
        XCTAssertNil(LinkHitTest.target(#"{"link":"javascript:alert(1)","image":null,"text":""}"#, isPrivate: false))
        XCTAssertNil(LinkHitTest.target(#"{"link":"file:///private","image":"data:image/png;base64,AA==","text":""}"#, isPrivate: false))
        let mixed = LinkHitTest.target(#"{"link":"javascript:void(0)","image":"https://example.org/i.png","text":""}"#, isPrivate: true)
        XCTAssertNil(mixed?.link)
        XCTAssertEqual(mixed?.image, "https://example.org/i.png")
        XCTAssertEqual(mixed?.isPrivate, true)
    }

    func testNothingUnderTheFingerGivesNoTarget() {
        XCTAssertNil(LinkHitTest.target("not json", isPrivate: false))
        XCTAssertNil(LinkHitTest.target(#"{"link":null,"image":null,"text":""}"#, isPrivate: false))
    }

    func testTheScriptAsksForThePointItWasGiven() {
        XCTAssertTrue(LinkHitTest.script(x: 12.7, y: 40.2).hasSuffix("(12, 40)"))
    }
}
