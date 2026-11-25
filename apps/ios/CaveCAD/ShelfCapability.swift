// apps/ios/CaveCAD/ShelfCapability.swift
import Foundation

@MainActor
final class ShelfCapability: BridgeCapability {
    let namespace = "shelf"
    private let model: ShellModel
    init(model: ShellModel) { self.model = model }
    func handle(_ call: Call, bridge: Bridge) {
        // `list` is {caves:[...], samples:[...]} (docs/NATIVE-BRIDGE.md).
        if call.type == "list" {
            model.setCaves(call.data["caves"] as? [[String: Any]] ?? [])
            model.setSamples(call.data["samples"] as? [[String: Any]] ?? [])
        }
        call.succeed()
    }
}
