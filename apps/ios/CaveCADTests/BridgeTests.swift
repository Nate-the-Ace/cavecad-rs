// apps/ios/CaveCADTests/BridgeTests.swift
import XCTest
@testable import CaveCAD

@MainActor
final class BridgeTests: XCTestCase {
    @MainActor
    final class Stub: BridgeCapability {
        let namespace = "stub"
        var seen: [Call] = []
        func handle(_ call: Call, bridge: Bridge) {
            seen.append(call)
            if call.type == "boom" { call.fail("permission") } else { call.succeed(["echo": call.data["x"] ?? NSNull()]) }
        }
    }

    func testRoutesAndReplies() {
        let bridge = Bridge()
        var sent: [String] = []
        bridge.outbox = { sent.append($0) }
        let stub = Stub()
        bridge.register(stub)
        bridge.receive(#"{"ns":"stub","type":"hi","id":3,"data":{"x":5}}"#)
        XCTAssertEqual(stub.seen.first?.type, "hi")
        let reply = try! JSONSerialization.jsonObject(with: Data(sent[0].utf8)) as! [String: Any]
        XCTAssertEqual(reply["id"] as? Int, 3)
        XCTAssertEqual(reply["ok"] as? Bool, true)
        XCTAssertEqual((reply["data"] as? [String: Any])?["echo"] as? Int, 5)
    }

    func testFailureReply() {
        let bridge = Bridge()
        var sent: [String] = []
        bridge.outbox = { sent.append($0) }
        bridge.register(Stub())
        bridge.receive(#"{"ns":"stub","type":"boom","id":4,"data":{}}"#)
        let reply = try! JSONSerialization.jsonObject(with: Data(sent[0].utf8)) as! [String: Any]
        XCTAssertEqual(reply["ok"] as? Bool, false)
        XCTAssertEqual(reply["error"] as? String, "permission")
    }

    func testUnknownNamespace() {
        let bridge = Bridge()
        var sent: [String] = []
        bridge.outbox = { sent.append($0) }
        bridge.receive(#"{"ns":"nope","type":"x","id":9,"data":{}}"#)
        XCTAssertTrue(sent[0].contains("no-capability"))
        sent.removeAll()
        bridge.receive(#"{"ns":"nope","type":"x","data":{}}"#)
        XCTAssertTrue(sent.isEmpty)
    }

    func testArrayDataIsKeptUnderUnderscore() {
        let p = Bridge.parse(#"{"ns":"screens","type":"list","data":[{"id":"survey"},{"id":"sketch"}]}"#)
        let arr = p?.data["_"] as? [[String: Any]]
        XCTAssertEqual(arr?.count, 2)
        XCTAssertEqual(arr?.first?["id"] as? String, "survey")
    }

    func testEmitProducesSortedEventJSON() {
        let bridge = Bridge()
        var sent: [String] = []
        bridge.outbox = { sent.append($0) }
        bridge.emit("app", "info", ["platform": "ios"])
        XCTAssertEqual(sent, [#"{"data":{"platform":"ios"},"ns":"app","type":"info"}"#])
    }
}
