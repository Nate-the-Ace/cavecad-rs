import UIKit

@MainActor
final class KeepAwakeCapability: BridgeCapability {
    let namespace = "keepAwake"
    /// What actually keeps the screen on; replaceable so tests need no host app.
    var setIdleDisabled: (Bool) -> Void = { UIApplication.shared.isIdleTimerDisabled = $0 }
    func handle(_ call: Call, bridge: Bridge) {
        setIdleDisabled(call.data["on"] as? Bool ?? false)
        call.succeed()
    }
}
