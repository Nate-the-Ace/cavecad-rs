package app.cavecad.android

import org.json.JSONObject
import org.junit.Assert.*
import org.junit.Test

class NativeFeelTest {
    private fun bridge(sent: MutableList<String>) = Bridge().also { it.outbox = { s -> sent.add(s) } }

    @Test fun hapticKindsRouteAndUnknownStillSucceeds() {
        val sent = ArrayList<String>()
        val b = bridge(sent)
        val played = ArrayList<HapticKind>()
        b.register(HapticsCapability { played.add(it) })
        b.receive("""{"ns":"haptics","type":"tap","id":1,"data":{"kind":"bogus"}}""")
        assertTrue(JSONObject(sent[0]).getBoolean("ok"))
        assertTrue(played.isEmpty())
        for ((i, k) in listOf("shot", "success", "warning").withIndex())
            b.receive("""{"ns":"haptics","type":"tap","id":${i + 2},"data":{"kind":"$k"}}""")
        assertEquals(listOf(HapticKind.Shot, HapticKind.Success, HapticKind.Warning), played)
        assertEquals(4, sent.size)
        assertTrue(sent.all { JSONObject(it).getBoolean("ok") })
    }

    @Test fun hapticWithoutKindOrIdIsHarmless() {
        val sent = ArrayList<String>()
        val b = bridge(sent)
        val played = ArrayList<HapticKind>()
        b.register(HapticsCapability { played.add(it) })
        b.receive("""{"ns":"haptics","type":"tap","data":{"kind":"shot"}}""")
        b.receive("""{"ns":"haptics","type":"tap","id":9,"data":{}}""")
        assertEquals(listOf(HapticKind.Shot), played)
        assertEquals(1, sent.size) // only the one with an id is answered
    }

    @Test fun keepAwakeSetsAndRestores() {
        val sent = ArrayList<String>()
        val b = bridge(sent)
        val state = ArrayList<Boolean>()
        b.register(KeepAwakeCapability { state.add(it) })
        b.receive("""{"ns":"keepAwake","type":"set","id":1,"data":{"on":true}}""")
        b.receive("""{"ns":"keepAwake","type":"set","id":2,"data":{"on":false}}""")
        assertEquals(listOf(true, false), state)
        assertEquals(2, sent.size)
        assertTrue(JSONObject(sent[0]).getBoolean("ok"))
    }

    @Test fun radioOffStates() {
        assertTrue(BleRadio.isOff(android.bluetooth.BluetoothAdapter.STATE_OFF))
        assertTrue(BleRadio.isOff(android.bluetooth.BluetoothAdapter.STATE_TURNING_OFF))
        assertFalse(BleRadio.isOff(android.bluetooth.BluetoothAdapter.STATE_ON))
        assertFalse(BleRadio.isOff(android.bluetooth.BluetoothAdapter.STATE_TURNING_ON))
    }
}
