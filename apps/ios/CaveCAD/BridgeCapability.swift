// apps/ios/CaveCAD/BridgeCapability.swift
import Foundation

struct BridgeError: Error { let word: String; init(_ word: String) { self.word = word } }

/// One request from the web. Answer it once with `succeed` or `fail` (a fire-and-forget message has no id and the
/// answer is dropped).
struct Call {
    let ns: String
    let type: String
    let id: Int?
    let data: [String: Any]
    let send: (String) -> Void

    func succeed(_ data: Any = [String: Any]()) {
        guard let id else { return }
        send(Bridge.encode(["ns": ns, "id": id, "ok": true, "data": data]))
    }
    func fail(_ word: String) {
        guard let id else { return }
        send(Bridge.encode(["ns": ns, "id": id, "ok": false, "error": word]))
    }
}

/// One native ability, by namespace (docs/NATIVE-BRIDGE.md). Capabilities never call each other; they talk
/// to the web through `bridge.emit`.
@MainActor
protocol BridgeCapability: AnyObject {
    var namespace: String { get }
    func handle(_ call: Call, bridge: Bridge)
}
