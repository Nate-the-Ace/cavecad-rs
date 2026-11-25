// apps/ios/CaveCADTests/BleUuidTests.swift
import XCTest
@testable import CaveCAD

final class BleUuidTests: XCTestCase {
    func testShortExpands() { XCTAssertEqual(BleUuid.normalize("FFE0"), "0000ffe0-0000-1000-8000-00805f9b34fb") }
    func testThirtyTwoBitExpands() { XCTAssertEqual(BleUuid.normalize("0000FFE0"), "0000ffe0-0000-1000-8000-00805f9b34fb") }
    func testLongLowercases() { XCTAssertEqual(BleUuid.normalize("6E400001-B5A3-F393-E0A9-E50E24DCCA9E"), "6e400001-b5a3-f393-e0a9-e50e24dcca9e") }
    func testHexRoundTrip() { XCTAssertEqual(BleUuid.hex(Data([0x0a, 0xff])), "0aff"); XCTAssertEqual(BleUuid.data(hex: "0aff"), Data([0x0a, 0xff])) }
}

final class BleMatchTests: XCTestCase {
    private let nus = "6E400001-B5A3-F393-E0A9-E50E24DCCA9E"
    func testPrefixMatches() { XCTAssertTrue(BleMatch.matches(name: "CavwayX1-1234", advertised: [], prefixes: ["CavwayX1-"], services: [], any: false)) }
    func testOtherNameDoesNotMatch() { XCTAssertFalse(BleMatch.matches(name: "JBL Speaker", advertised: [], prefixes: ["CavwayX1-"], services: [], any: false)) }
    func testEmptyNameDoesNotMatchPrefix() { XCTAssertFalse(BleMatch.matches(name: "", advertised: [], prefixes: ["CavwayX1-"], services: [], any: false)) }
    func testAnyMatchesAll() { XCTAssertTrue(BleMatch.matches(name: "", advertised: [], prefixes: [], services: [], any: true)) }
    func testServiceMatches() { XCTAssertTrue(BleMatch.matches(name: "x", advertised: [nus.lowercased()], prefixes: [], services: [nus], any: false)) }
    func testShortServiceMatchesLongForm() { XCTAssertTrue(BleMatch.matches(name: "", advertised: ["FFE0"], prefixes: [], services: ["0000ffe0-0000-1000-8000-00805f9b34fb"], any: false)) }
    func testUnwantedServiceDoesNotMatch() { XCTAssertFalse(BleMatch.matches(name: "", advertised: ["180F"], prefixes: [], services: [nus], any: false)) }
    func testNothingRequestedMatchesNothing() { XCTAssertFalse(BleMatch.matches(name: "CavwayX1-1", advertised: [nus], prefixes: [], services: [], any: false)) }
}
