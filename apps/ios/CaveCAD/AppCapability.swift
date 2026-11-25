// apps/ios/CaveCAD/AppCapability.swift
import Foundation

/// The web's side of the `app` namespace: `screenChanged {id}` when the web switches screens by itself.
@MainActor
final class AppCapability: BridgeCapability {
    let namespace = "app"
    private let model: ShellModel
    init(model: ShellModel) { self.model = model }
    func handle(_ call: Call, bridge: Bridge) {
        if call.type == "screenChanged", let id = call.data["id"] as? String { model.selectFromWeb(id) }
        call.succeed()
    }
}
