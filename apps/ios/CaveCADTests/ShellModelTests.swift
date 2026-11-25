// apps/ios/CaveCADTests/ShellModelTests.swift
import XCTest
@testable import CaveCAD

@MainActor
final class ShellModelTests: XCTestCase {
    func screens(_ n: Int) -> [[String: Any]] { (1...n).map { ["id": "s\($0)", "title": "S\($0)", "icon": "more"] } }

    func testTabsFollowTheWebList() {
        let m = ShellModel()
        m.setScreens(screens(3))
        XCTAssertEqual(m.tabs.map(\.id), ["s1", "s2", "s3"])
    }

    func testEveryScreenIsATab() {
        let m = ShellModel()
        m.setScreens(screens(8))
        XCTAssertEqual(m.tabs.count, 8)
    }

    func testSelectingEmitsShowScreen() {
        let m = ShellModel()
        var emitted: [(String, String, Any)] = []
        m.emit = { emitted.append(($0, $1, $2)) }
        m.setScreens(screens(2))
        m.select("s2")
        XCTAssertEqual(m.selected, "s2")
        XCTAssertEqual(emitted.last?.1, "showScreen")
    }

    func testCavesAreReplacedByEachList() {
        let m = ShellModel()
        m.setCaves([["id": "1", "name": "Pitfall", "subtitle": "3 trips", "favorite": true, "openNow": true]])
        XCTAssertEqual(m.caves.first?.name, "Pitfall")
        m.setCaves([])
        XCTAssertTrue(m.caves.isEmpty)
    }

    func testSamplesAreKeptSeparately() {
        let m = ShellModel()
        m.setSamples([["id": "sample:pitfall", "name": "Pitfall Cave", "subtitle": "Sample"]])
        XCTAssertEqual(m.samples.first?.id, "sample:pitfall")
        XCTAssertTrue(m.caves.isEmpty)
    }

    func testSelectFromWebDoesNotEmitAndClosesCaves() {
        let m = ShellModel()
        var emitted = 0
        m.emit = { _, _, _ in emitted += 1 }
        m.setScreens(screens(3))
        emitted = 0
        m.showingCaves = true
        m.selectFromWeb("s3")
        XCTAssertEqual(m.selected, "s3")
        XCTAssertFalse(m.showingCaves)
        XCTAssertEqual(emitted, 0)
    }

    func testSelectFromWebIgnoresUnknownIds() {
        let m = ShellModel()
        m.setScreens(screens(2))
        m.selectFromWeb("nope")
        XCTAssertEqual(m.selected, "s1")
    }

    func testAppCapabilityRoutesScreenChanged() {
        let m = ShellModel()
        let bridge = Bridge()
        var sent: [String] = []
        bridge.outbox = { sent.append($0) }
        var emitted = 0
        m.emit = { _, _, _ in emitted += 1 }
        m.setScreens(screens(3))
        emitted = 0
        bridge.register(AppCapability(model: m))
        bridge.receive(#"{"ns":"app","type":"screenChanged","data":{"id":"s2"}}"#)
        XCTAssertEqual(m.selected, "s2")
        XCTAssertEqual(emitted, 0)
        XCTAssertTrue(sent.isEmpty)
        bridge.receive(#"{"ns":"app","type":"screenChanged","data":{"id":"zzz"}}"#)
        XCTAssertEqual(m.selected, "s2")
    }

    func testSettingsIsPinnedLast() {
        let m = ShellModel()
        m.setScreens([["id": "settings", "title": "Settings"], ["id": "survey", "title": "Survey"], ["id": "extra", "title": "Extra"], ["id": "sketch", "title": "Sketch"]])
        XCTAssertEqual(m.tabs.map(\.id), ["survey", "extra", "sketch", "settings"])
    }

    func testStartupSelectionIsFirstWebScreenNotSettingsOrCaves() {
        let m = ShellModel()
        m.setScreens([["id": "settings", "title": "Settings"], ["id": "survey", "title": "Survey"]])
        XCTAssertEqual(m.selected, "survey")
        XCTAssertFalse(m.showingCaves)
    }

    func testCavesIsNativeAndNotInTheWebTabs() {
        let m = ShellModel()
        m.setScreens(screens(2))
        XCTAssertFalse(m.tabs.contains { $0.id == "caves" })
        m.showingCaves = true
        XCTAssertTrue(m.showingCaves)
        XCTAssertEqual(m.selected, "s1")
    }
}
