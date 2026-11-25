import XCTest
@testable import CaveCAD

@MainActor
final class NativeFeelTests: XCTestCase {
    private func reply(_ sent: [String]) -> [String: Any] {
        try! JSONSerialization.jsonObject(with: Data(sent[0].utf8)) as! [String: Any]
    }

    func testHapticsUnknownKindStillSucceeds() {
        let bridge = Bridge()
        var sent: [String] = []
        bridge.outbox = { sent.append($0) }
        bridge.register(HapticsCapability())
        bridge.receive(#"{"ns":"haptics","type":"tap","id":1,"data":{"kind":"bogus"}}"#)
        XCTAssertEqual(reply(sent)["ok"] as? Bool, true)
        sent.removeAll()
        bridge.receive(#"{"ns":"haptics","type":"tap","id":2,"data":{"kind":"shot"}}"#)
        XCTAssertEqual(reply(sent)["ok"] as? Bool, true)
    }

    func testKeepAwakeSetsAndRestores() {
        let bridge = Bridge()
        var sent: [String] = []
        bridge.outbox = { sent.append($0) }
        let cap = KeepAwakeCapability()
        var state: [Bool] = []
        cap.setIdleDisabled = { state.append($0) }
        bridge.register(cap)
        bridge.receive(#"{"ns":"keepAwake","type":"set","id":1,"data":{"on":true}}"#)
        bridge.receive(#"{"ns":"keepAwake","type":"set","id":2,"data":{"on":false}}"#)
        XCTAssertEqual(state, [true, false])
        XCTAssertEqual(reply(sent)["ok"] as? Bool, true)
    }
}
