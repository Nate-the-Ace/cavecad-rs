import UIKit

@MainActor
final class HapticsCapability: BridgeCapability {
    let namespace = "haptics"
    func handle(_ call: Call, bridge: Bridge) {
        switch call.data["kind"] as? String {
        case "shot": UIImpactFeedbackGenerator(style: .light).impactOccurred()
        case "success": UINotificationFeedbackGenerator().notificationOccurred(.success)
        case "warning": UINotificationFeedbackGenerator().notificationOccurred(.warning)
        default: break
        }
        call.succeed()
    }
}
