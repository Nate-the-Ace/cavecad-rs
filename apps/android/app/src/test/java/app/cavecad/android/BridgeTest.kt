package app.cavecad.android

import org.json.JSONObject
import org.junit.Assert.*
import org.junit.Test

class BridgeTest {
    class Stub : BridgeCapability {
        override val namespace = "stub"
        val seen = ArrayList<Call>()
        override fun handle(call: Call, bridge: Bridge) {
            seen.add(call)
            if (call.type == "boom") call.fail("permission")
            else call.succeed(mapOf("echo" to (if (call.data.has("x")) call.data.get("x") else JSONObject.NULL)))
        }
    }

    private fun bridge(sent: MutableList<String>) = Bridge().also { it.outbox = { s -> sent.add(s) } }

    @Test fun routesAndReplies() {
        val sent = ArrayList<String>()
        val b = bridge(sent)
        val stub = Stub()
        b.register(stub)
        b.receive("""{"ns":"stub","type":"hi","id":3,"data":{"x":5}}""")
        assertEquals("hi", stub.seen.first().type)
        val reply = JSONObject(sent[0])
        assertEquals(3, reply.getInt("id"))
        assertTrue(reply.getBoolean("ok"))
        assertEquals(5, reply.getJSONObject("data").getInt("echo"))
    }

    @Test fun failureReply() {
        val sent = ArrayList<String>()
        val b = bridge(sent)
        b.register(Stub())
        b.receive("""{"ns":"stub","type":"boom","id":4,"data":{}}""")
        val reply = JSONObject(sent[0])
        assertFalse(reply.getBoolean("ok"))
        assertEquals("permission", reply.getString("error"))
    }

    @Test fun unknownNamespace() {
        val sent = ArrayList<String>()
        val b = bridge(sent)
        b.receive("""{"ns":"nope","type":"x","id":9,"data":{}}""")
        assertTrue(sent[0].contains("no-capability"))
        sent.clear()
        b.receive("""{"ns":"nope","type":"x","data":{}}""")
        assertTrue(sent.isEmpty())
    }

    @Test fun arrayDataIsKeptUnderUnderscore() {
        val p = Bridge.parse("""{"ns":"screens","type":"list","data":[{"id":"survey"},{"id":"sketch"}]}""")
        val arr = p!!.data.getJSONArray("_")
        assertEquals(2, arr.length())
        assertEquals("survey", arr.getJSONObject(0).getString("id"))
    }

    @Test fun emitProducesSortedEventJSON() {
        val sent = ArrayList<String>()
        val b = bridge(sent)
        b.emit("app", "info", mapOf("platform" to "android"))
        assertEquals(listOf("""{"data":{"platform":"android"},"ns":"app","type":"info"}"""), sent)
    }
}
