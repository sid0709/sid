import XCTest

@testable import SID

/// The card of a question that offers answers (docs/full-agent-harness.md §11 W3): the same order as the Mac's
/// (`agent_home::cards::in_order`).
final class ChoiceCardTests: XCTestCase {
    func testTheRecommendedAnswerComesFirstAndTheOthersKeepTheirOrder() {
        let choices = [
            CardChoice(label: "Thu 10:00"), CardChoice(label: "Fri 8:00"),
            CardChoice(label: "Tue 9:30", detail: "The first morning slot", recommended: true),
        ]
        XCTAssertEqual(cardOrder(choices).map(\.label), ["Tue 9:30", "Thu 10:00", "Fri 8:00"])
        XCTAssertEqual(cardOrder([CardChoice(label: "Blue"), CardChoice(label: "Red")]).map(\.label), ["Blue", "Red"])
    }

    func testAnAnswerOfTheBridgeKeepsItsLineAndItsRecommendation() {
        let choice = CardChoice(MobileChoice(label: "7 pm", detail: "The table by the window", recommended: true))
        XCTAssertEqual(choice, CardChoice(label: "7 pm", detail: "The table by the window", recommended: true))
    }
}
