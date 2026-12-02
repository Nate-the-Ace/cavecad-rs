import Foundation
import XCTest
@testable import WatchLinkKit

final class FixtureTests: XCTestCase {
  /// docs/watch-link/fixtures, found from this file's path (apps/watch/WatchLinkKit/Tests/WatchLinkKitTests/).
  static let fixtures = URL(fileURLWithPath: #filePath)
    .deletingLastPathComponent().deletingLastPathComponent().deletingLastPathComponent()
    .deletingLastPathComponent().deletingLastPathComponent().deletingLastPathComponent()
    .appendingPathComponent("docs/watch-link/fixtures")

  func text(_ name: String) throws -> String {
    try String(contentsOf: Self.fixtures.appendingPathComponent(name), encoding: .utf8)
  }

  func testEveryFixtureDecodes() throws {
    let names = try FileManager.default.contentsOfDirectory(atPath: Self.fixtures.path).filter { $0.hasSuffix(".json") }
    XCTAssertGreaterThanOrEqual(names.count, 8)
    for n in names { XCTAssertNoThrow(try decodeAny(text(n)), n) }
  }

  func testStatusFields() throws {
    guard case .status(let s) = try decodeAny(text("status-splay.json")) else { return XCTFail("not a status") }
    XCTAssertEqual(s.standing?.label, "A8")
    XCTAssertEqual(s.standing?.id, "stn-a8")
    XCTAssertEqual(s.last?.kind, .splay)
    XCTAssertEqual(s.walls?.left, 1.2)
    XCTAssertNil(s.walls?.up)
    XCTAssertEqual(s.missing, ["right", "up", "down"])
    XCTAssertEqual(s.splaysHere, 1)
    XCTAssertNil(s.held)
  }

  func testRoundTrip() throws {
    for n in ["status-splay.json", "event-leg.json", "event-group.json", "cmd-undo.json", "reply-ok.json", "reply-error.json", "note.json", "baro.json"] {
      let a = try decodeAny(text(n))
      let b = try decodeAny(a.json())
      XCTAssertEqual(a, b, n)
    }
  }

  func testWrongVersion() throws {
    let t = try text("status-splay.json").replacingOccurrences(of: "\"v\": 1", with: "\"v\": 2")
    XCTAssertThrowsError(try decodeAny(t)) { XCTAssertEqual($0 as? WatchLinkError, .version) }
  }

  func testLengths() {
    XCTAssertEqual(formatLength(1.2, units: "metric"), "1.2 m")
    XCTAssertEqual(formatLength(1.2, units: "imperial"), "3.9 ft")
    XCTAssertEqual(formatLength(12.44, units: "metric"), "12.44 m")
    XCTAssertEqual(formatLength(nil, units: "metric"), "—")
  }
}
