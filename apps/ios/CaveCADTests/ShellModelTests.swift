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
}
