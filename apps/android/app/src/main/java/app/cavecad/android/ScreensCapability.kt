package app.cavecad.android

import org.json.JSONArray
import org.json.JSONObject

fun JSONArray?.objects(): List<JSONObject> =
    if (this == null) emptyList() else (0 until length()).mapNotNull { optJSONObject(it) }

class ScreensCapability(private val model: ShellModel) : BridgeCapability {
    override val namespace = "screens"
    override fun handle(call: Call, bridge: Bridge) {
        // `list` carries an array, not an object: Bridge puts a non-object `data` under "_".
        if (call.type == "list") model.setScreens(call.data.optJSONArray("_").objects())
        call.succeed()
    }
}
