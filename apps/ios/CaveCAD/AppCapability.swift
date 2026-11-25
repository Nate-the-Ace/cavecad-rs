// apps/ios/CaveCAD/AppCapability.swift
import Foundation

/// The web's side of the `app` namespace: `screenChanged {id}` when the web switches screens by itself, `gate {locked,reason,message}`, `requestCaves {}`.
@MainActor
final class AppCapability: BridgeCapability {
    let namespace = "app"
    private let model: ShellModel
    init(model: ShellModel) { self.model = model }
    func handle(_ call: Call, bridge: Bridge) {
        switch call.type {
        case "screenChanged": if let id = call.data["id"] as? String { model.selectFromWeb(id) }
        case "gate": model.setGate(locked: call.data["locked"] as? Bool ?? false, message: call.data["message"] as? String)
        case "requestCaves": model.requestCaves()
        default: break
        }
        call.succeed()
    }
}
