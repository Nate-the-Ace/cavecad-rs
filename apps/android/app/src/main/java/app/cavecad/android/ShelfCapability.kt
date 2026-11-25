package app.cavecad.android

class ShelfCapability(private val model: ShellModel) : BridgeCapability {
    override val namespace = "shelf"
    override fun handle(call: Call, bridge: Bridge) {
        // `list` is {caves:[...], samples:[...]} (docs/NATIVE-BRIDGE.md).
        if (call.type == "list") {
            model.setCaves(call.data.optJSONArray("caves").objects())
            model.setSamples(call.data.optJSONArray("samples").objects())
        }
        call.succeed()
    }
}
