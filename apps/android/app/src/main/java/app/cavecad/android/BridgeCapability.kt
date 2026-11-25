package app.cavecad.android

import org.json.JSONObject

/**
 * One request from the web. Answer it once with [succeed] or [fail]; a fire-and-forget message has no id and the
 * answer is dropped.
 */
class Call(
    val ns: String,
    val type: String,
    val id: Int?,
    val data: JSONObject,
    private val send: (String) -> Unit,
) {
    fun succeed(data: Any = JSONObject()) {
        val id = id ?: return
        send(Bridge.encode(mapOf("ns" to ns, "id" to id, "ok" to true, "data" to data)))
    }

    fun fail(word: String) {
        val id = id ?: return
        send(Bridge.encode(mapOf("ns" to ns, "id" to id, "ok" to false, "error" to word)))
    }
}

/** One native ability, by namespace (docs/NATIVE-BRIDGE.md). Capabilities talk to the web through `bridge.emit`. */
interface BridgeCapability {
    val namespace: String
    fun handle(call: Call, bridge: Bridge)
}
