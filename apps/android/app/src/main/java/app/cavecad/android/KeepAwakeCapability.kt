package app.cavecad.android

/**
 * `keepAwake` `set {on}`: holds the screen on (FLAG_KEEP_SCREEN_ON). [setKeepOn] does it on the main thread and is
 * replaceable so tests need no activity.
 */
class KeepAwakeCapability(private val setKeepOn: (Boolean) -> Unit) : BridgeCapability {
    override val namespace = "keepAwake"
    override fun handle(call: Call, bridge: Bridge) {
        setKeepOn(call.data.optBoolean("on", false))
        call.succeed()
    }
}
