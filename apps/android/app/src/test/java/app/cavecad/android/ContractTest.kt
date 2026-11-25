package app.cavecad.android

import org.json.JSONArray
import org.json.JSONObject
import org.junit.Assert.*
import org.junit.Test

/** Replays the apps/native-contract fixtures, the same files the iOS ContractTests use. */
class ContractTest {
    private val names = listOf("envelope", "ble-session")

    private fun fixture(name: String): JSONObject {
        val stream = javaClass.classLoader!!.getResourceAsStream("fixtures/$name.json")
            ?: error("fixture $name.json not on the test classpath")
        return JSONObject(stream.bufferedReader().readText())
    }

    private fun steps(name: String, kind: String): List<JSONObject> {
        val arr: JSONArray = fixture(name).getJSONArray("steps")
        return (0 until arr.length()).map { arr.getJSONObject(it) }.filter { it.optString("kind") == kind }
    }

    @Test fun eventFixturesRoundTrip() {
        var n = 0
        for (name in names) for (step in steps(name, "event")) {
            val msg = step.getJSONObject("message")
            val data = if (msg.has("data")) msg.get("data") else JSONObject()
            val json = Bridge.encodeEvent(msg.getString("ns"), msg.getString("type"), data)
            val back = JSONObject(json)
            assertEquals("$name: event ${msg.getString("type")} differs", Bridge.encode(msg), Bridge.encode(back))
            n++
        }
        assertTrue("no event steps found", n > 0)
    }

    @Test fun callFixturesParse() {
        var n = 0
        for (name in names) for (step in steps(name, "call")) {
            val posted = JSONObject(step.getJSONObject("posted").toString())
            posted.put("id", 1)
            val call = Bridge.parse(posted.toString())
            assertEquals(step.getString("ns"), call?.ns)
            assertEquals(step.getString("type"), call?.type)
            assertEquals(1, call?.id)
            n++
        }
        assertTrue("no call steps found", n > 0)
    }
}
