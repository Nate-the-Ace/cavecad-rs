package app.cavecad.android

import org.junit.Assert.assertArrayEquals
import org.junit.Assert.assertEquals
import org.junit.Test

class BleUuidTest {
    @Test fun shortExpands() = assertEquals("0000ffe0-0000-1000-8000-00805f9b34fb", BleUuid.normalize("FFE0"))
    @Test fun thirtyTwoBitExpands() = assertEquals("0000ffe0-0000-1000-8000-00805f9b34fb", BleUuid.normalize("0000FFE0"))
    @Test fun longLowercases() = assertEquals("6e400001-b5a3-f393-e0a9-e50e24dcca9e", BleUuid.normalize("6E400001-B5A3-F393-E0A9-E50E24DCCA9E"))
    @Test fun hexRoundTrip() {
        assertEquals("0aff", BleUuid.hex(byteArrayOf(0x0a, 0xff.toByte())))
        assertArrayEquals(byteArrayOf(0x0a, 0xff.toByte()), BleUuid.bytes("0aff"))
        assertArrayEquals(byteArrayOf(0x0a, 0xff.toByte()), BleUuid.bytes("0A FF"))
    }
    @Test fun emptyHex() { assertEquals("", BleUuid.hex(ByteArray(0))); assertEquals(0, BleUuid.bytes("").size) }
}
