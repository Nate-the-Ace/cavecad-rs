import XCTest
@testable import CaveCAD

final class AppSchemeHandlerTests: XCTestCase {
    private let root = URL(fileURLWithPath: "/tmp/cavecad-web-root")

    func testRootMapsToIndexHtml() {
        let h = AppSchemeHandler(root: root)
        XCTAssertEqual(h.fileURL(forPath: "/")?.lastPathComponent, "index.html")
        XCTAssertEqual(h.fileURL(forPath: "")?.lastPathComponent, "index.html")
    }

    func testTraversalIsRefused() {
        let h = AppSchemeHandler(root: root)
        XCTAssertNil(h.fileURL(forPath: "/../secret.txt"))
        XCTAssertNil(h.fileURL(forPath: "/assets/../../etc/passwd"))
        XCTAssertNotNil(h.fileURL(forPath: "/assets/app.js"))
    }

    func testMime() {
        XCTAssertEqual(AppSchemeHandler.mime(for: "wasm"), "application/wasm")
        XCTAssertEqual(AppSchemeHandler.mime(for: "JS"), "text/javascript")
    }
}
