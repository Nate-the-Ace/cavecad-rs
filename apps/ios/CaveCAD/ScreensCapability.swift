// apps/ios/CaveCAD/ScreensCapability.swift
import Foundation

@MainActor
final class ScreensCapability: BridgeCapability {
    let namespace = "screens"
    private let model: ShellModel
    init(model: ShellModel) { self.model = model }
    func handle(_ call: Call, bridge: Bridge) {
        // `list` carries an array, not an object: Bridge puts a non-object `data` under "_".
        if call.type == "list" { model.setScreens(call.data["_"] as? [[String: Any]] ?? []) }
        call.succeed()
    }
}
