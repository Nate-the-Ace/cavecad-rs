// apps/ios/CaveCADTests/ContractTests.swift
import XCTest
@testable import CaveCAD

@MainActor
final class ContractTests: XCTestCase {
    private func fixture(_ name: String) -> [String: Any] {
        let bundle = Bundle(for: Self.self)
        let url = bundle.url(forResource: name, withExtension: "json", subdirectory: "fixtures")
            ?? bundle.url(forResource: name, withExtension: "json")!
        return try! JSONSerialization.jsonObject(with: Data(contentsOf: url)) as! [String: Any]
    }
    private func same(_ a: Any, _ b: Any) -> Bool {
        let da = try! JSONSerialization.data(withJSONObject: a, options: [.sortedKeys, .fragmentsAllowed])
        let db = try! JSONSerialization.data(withJSONObject: b, options: [.sortedKeys, .fragmentsAllowed])
        return da == db
    }

    func testEventFixturesRoundTrip() {
        for name in ["envelope", "ble-session"] {
            for step in fixture(name)["steps"] as! [[String: Any]] where step["kind"] as? String == "event" {
                let msg = step["message"] as! [String: Any]
                let json = Bridge.encodeEvent(ns: msg["ns"] as! String, type: msg["type"] as! String, data: msg["data"] ?? [:])
                let back = try! JSONSerialization.jsonObject(with: Data(json.utf8))
                XCTAssertTrue(same(back, msg), "\(name): event \(msg["type"]!) differs")
            }
        }
    }

    func testCallFixturesParse() {
        for name in ["envelope", "ble-session"] {
            for step in fixture(name)["steps"] as! [[String: Any]] where step["kind"] as? String == "call" {
                var posted = step["posted"] as! [String: Any]
                posted["id"] = 1
                let json = String(data: try! JSONSerialization.data(withJSONObject: posted), encoding: .utf8)!
                let call = Bridge.parse(json)
                XCTAssertEqual(call?.ns, step["ns"] as? String)
                XCTAssertEqual(call?.type, step["type"] as? String)
                XCTAssertEqual(call?.id, 1)
            }
        }
    }
}
