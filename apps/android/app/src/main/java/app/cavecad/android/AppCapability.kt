package app.cavecad.android

/** The web's side of the `app` namespace: `screenChanged {id}` when the web switches screens by itself. */
class AppCapability(private val model: ShellModel) : BridgeCapability {
    override val namespace = "app"
    override fun handle(call: Call, bridge: Bridge) {
        when (call.type) {
            "screenChanged" -> { val id = call.data.optString("id", ""); if (id.isNotEmpty()) model.selectFromWeb(id) }
            "gate" -> model.setGate(call.data.optBoolean("locked", false), if (call.data.has("message")) call.data.optString("message") else null)
            "requestCaves" -> model.requestCaves()
        }
        call.succeed()
    }
}
