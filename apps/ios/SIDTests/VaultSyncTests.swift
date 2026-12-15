import XCTest
@testable import SID

final class VaultSyncTests: XCTestCase {
    func testALoginKeepsTheOriginItCameWithWhileItNamesItsSite() {
        let synced = VaultLogin(synced: MobileVaultLogin(
            id: "", origin: "https://www.example.com", username: "kim", password: "test-only-password", totp: "otp-test"
        ))
        XCTAssertEqual(synced.host, "example.com")
        XCTAssertEqual(synced.syncRecord.origin, "https://www.example.com")
        XCTAssertEqual(synced.syncRecord.totp, "otp-test")
        var moved = synced
        moved.host = "example.org"
        XCTAssertEqual(moved.syncOrigin, "https://example.org")
        let saved = VaultLogin(host: "example.net", username: "kim", password: "test-only-password")
        XCTAssertEqual(saved.syncRecord.origin, "https://example.net")
        XCTAssertEqual(saved.syncRecord.id, saved.id.uuidString)
    }

    func testAnAddressKeepsItsStreetLinesAndItsLabel() {
        var address = VaultAddress()
        address.label = "Home"
        address.street = "1 Test Street"
        address.street2 = "Flat 2"
        address.phone = "010-0000-0000"
        XCTAssertEqual(address.syncRecord.street, "1 Test Street\nFlat 2")
        XCTAssertEqual(address.syncRecord.tel, "010-0000-0000")
        var incoming = address.syncRecord
        incoming.street = "2 Other Road\nUnit 5\nBack door"
        let next = address.synced(incoming)
        XCTAssertEqual(next.street, "2 Other Road")
        XCTAssertEqual(next.street2, "Unit 5\nBack door")
        XCTAssertEqual(next.label, "Home")
        XCTAssertEqual(next.id, address.id)
        XCTAssertEqual(next.syncRecord.street, incoming.street)
    }
}
