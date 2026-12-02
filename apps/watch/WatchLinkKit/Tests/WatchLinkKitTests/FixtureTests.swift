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

  func testBadMessages() throws {
    func bad(_ t: String, _ e: WatchLinkError, _ line: UInt = #line) {
      XCTAssertThrowsError(try decodeAny(t), line: line) { XCTAssertEqual($0 as? WatchLinkError, e, line: line) }
    }
    bad("{", .badMessage)
    bad("{\"v\":1,\"type\":\"bogus\"}", .badMessage)
    let noSeq = try text("status-splay.json").replacingOccurrences(
      of: "\"seq\"\\s*:\\s*[0-9]+\\s*,?", with: "", options: .regularExpression)
    XCTAssertFalse(noSeq.contains("\"seq\""))
    bad(noSeq, .badMessage)
    bad("{\"v\":1,\"type\":\"cmd\",\"id\":\"x\",\"name\":\"format_disk\"}", .badMessage)
    let ev2 = try text("event-leg.json").replacingOccurrences(of: "\"v\": 1", with: "\"v\": 2")
    XCTAssertTrue(ev2.contains("\"v\": 2"))
    bad(ev2, .version)
  }

  func testMoreLengths() {
    XCTAssertEqual(formatLength(10.0, units: "metric"), "10 m")
    XCTAssertEqual(formatLength(0, units: "metric"), "0 m")
    XCTAssertEqual(formatLength(0.05, units: "metric"), "0.05 m")
    XCTAssertEqual(formatLength(30.48, units: "imperial"), "100 ft")
    XCTAssertEqual(formatLength(-1.9, units: "metric"), "-1.9 m")
    XCTAssertEqual(formatLength(-0.004, units: "metric"), "0 m")
    XCTAssertEqual(formatLength(-0.004, units: "imperial"), "0 ft")
    XCTAssertEqual(formatLength(.nan, units: "metric"), "—")
    XCTAssertEqual(formatLength(.infinity, units: "metric"), "—")
    XCTAssertEqual(formatLength(-.infinity, units: "imperial"), "—")
  }

  func testNoteAndBaroInits() throws {
    let n = Note(station: "A8", text: "wet crawl", spokenAt: "2026-12-02T10:00:00Z")
    guard case .note(let back) = try decodeAny(Message.note(n).json()) else { return XCTFail("not a note") }
    XCTAssertEqual(back, n)
    let b = Baro(station: "A8", metres: 12.5)
    guard case .baro(let bb) = try decodeAny(Message.baro(b).json()) else { return XCTFail("not a baro") }
    XCTAssertEqual(bb, b)
  }
}
