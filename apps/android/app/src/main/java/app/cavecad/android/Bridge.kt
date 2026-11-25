package app.cavecad.android

import android.os.Handler
import android.os.Looper
import android.webkit.JavascriptInterface
import org.json.JSONArray
import org.json.JSONObject

/**
 * The Kotlin end of docs/NATIVE-BRIDGE.md: JSON in from the web (`CaveCADNative.postMessage`), routed by namespace
 * to registered capabilities; JSON out to the page through [outbox] (`window.__cavecadNative`).
 */
class Bridge {
    private val capabilities = HashMap<String, BridgeCapability>()

    /** Where outgoing JSON goes. WebHost points it at the webview; tests replace it. */
    var outbox: (String) -> Unit = {}

    /** Called when the page finishes loading (the app re-announces itself then). */
    var onPageLoaded: () -> Unit = {}

    /** Runs a block on the main thread. Tests replace it with a direct call. */
    var mainPost: (Runnable) -> Unit = { r -> Handler(Looper.getMainLooper()).post(r) }

    fun register(cap: BridgeCapability) { capabilities[cap.namespace] = cap }

    /** An event for the web (no id). */
    fun emit(ns: String, type: String, data: Any = JSONObject()) = outbox(encodeEvent(ns, type, data))

    data class Parsed(val ns: String, val type: String, val id: Int?, val data: JSONObject)

    fun receive(json: String) {
        val p = parse(json) ?: return
        val call = Call(p.ns, p.type, p.id, p.data) { outbox(it) }
        val cap = capabilities[p.ns]
        if (cap == null) { call.fail("no-capability"); return }
        cap.handle(call, this)
    }

    /** Entry point from the page; arrives on a WebView binder thread, so hop to main. */
    @JavascriptInterface
    fun postMessage(json: String) {
        mainPost(Runnable { receive(json) })
    }

    companion object {
        /** Deterministic JSON: object keys sorted, like Swift's `.sortedKeys`. */
        fun encode(obj: Any?): String = StringBuilder().also { write(it, obj) }.toString()

        fun encodeEvent(ns: String, type: String, data: Any?): String =
            encode(mapOf("ns" to ns, "type" to type, "data" to (data ?: JSONObject())))

        private fun write(sb: StringBuilder, v: Any?) {
            when (v) {
                null, JSONObject.NULL -> sb.append("null")
                is JSONObject -> {
                    sb.append('{')
                    v.keys().asSequence().sorted().forEachIndexed { i, k ->
                        if (i > 0) sb.append(',')
                        sb.append(JSONObject.quote(k)).append(':'); write(sb, v.opt(k))
                    }
                    sb.append('}')
                }
                is Map<*, *> -> {
                    sb.append('{')
                    v.entries.sortedBy { it.key.toString() }.forEachIndexed { i, e ->
                        if (i > 0) sb.append(',')
                        sb.append(JSONObject.quote(e.key.toString())).append(':'); write(sb, e.value)
                    }
                    sb.append('}')
                }
                is JSONArray -> {
                    sb.append('[')
                    for (i in 0 until v.length()) { if (i > 0) sb.append(','); write(sb, v.opt(i)) }
                    sb.append(']')
                }
                is Iterable<*> -> {
                    sb.append('[')
                    v.forEachIndexed { i, x -> if (i > 0) sb.append(','); write(sb, x) }
                    sb.append(']')
                }
                is Boolean -> sb.append(v.toString())
                is Number -> sb.append(JSONObject.numberToString(v))
                else -> sb.append(JSONObject.quote(v.toString()))
            }
        }

        /** A non-object `data` (the arrays of `screens.list` and `shelf.list`) is kept under the key `"_"`. */
        fun parse(json: String): Parsed? {
            val obj = try { JSONObject(json) } catch (e: Exception) { return null }
            val ns = obj.optString("ns", "").ifEmpty { return null }
            val type = obj.optString("type", "").ifEmpty { return null }
            val raw = obj.opt("data")
            val data = when {
                raw is JSONObject -> raw
                raw == null || raw == JSONObject.NULL -> JSONObject()
                else -> JSONObject().put("_", raw)
            }
            val id = if (obj.has("id") && obj.opt("id") is Int) obj.getInt("id") else null
            return Parsed(ns, type, id, data)
        }
    }
}
