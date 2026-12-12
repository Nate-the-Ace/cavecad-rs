import XCTest
@testable import StationCards

/// A card is accepted once seen well for about half a second (Nathan, 2026-12-11): yellow "steadying" before, a tick after.
final class CardSteadyTests: XCTestCase {
    func testHalfASecondOfGoodSightingsAcceptsACard() {
        XCTAssertEqual(CardSteady.seconds, 0.5)
        XCTAssertFalse(CardSteady.accepted(times: [0.0, 0.2, 0.4]), "under half a second: still steadying")
        XCTAssertTrue(CardSteady.accepted(times: [0.0, 0.3, 0.55]))
        XCTAssertFalse(CardSteady.accepted(times: [0.0, 0.6]), "two sightings are not enough")
        XCTAssertTrue(CardSteady.accepted(times: [1.2, 0.4, 0.9, 0.7]), "in any order")
    }
}
