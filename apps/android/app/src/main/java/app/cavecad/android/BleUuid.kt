package app.cavecad.android

/** The bridge's wire forms: lowercase 128-bit UUIDs and lowercase compact hex bytes (docs/NATIVE-BRIDGE.md). */
object BleUuid {
    private const val BASE = "-0000-1000-8000-00805f9b34fb"

    fun normalize(s: String): String {
        val u = s.lowercase()
        return when (u.length) {
            4 -> "0000$u$BASE"
            8 -> "$u$BASE"
            else -> u
        }
    }

    fun hex(b: ByteArray): String = buildString(b.size * 2) { b.forEach { append("%02x".format(it.toInt() and 0xff)) } }

    /** Bytes from hex; spaces are tolerated, parsing stops at the first malformed pair (like the Swift side). */
    fun bytes(hex: String): ByteArray {
        val h = hex.filter { !it.isWhitespace() }
        val out = ArrayList<Byte>()
        var i = 0
        while (i + 2 <= h.length) {
            val v = h.substring(i, i + 2).toIntOrNull(16) ?: break
            out.add(v.toByte()); i += 2
        }
        return out.toByteArray()
    }
}

/** Whether an advertisement is one the page asked for. Pure so it can be tested without a radio. */
object BleMatch {
    fun matches(name: String, advertisedServices: List<String>, prefixes: List<String>, services: List<String>, any: Boolean): Boolean {
        if (any) return true
        if (prefixes.any { it.isNotEmpty() && name.startsWith(it) }) return true
        val wanted = services.map(BleUuid::normalize).toSet()
        return advertisedServices.any { BleUuid.normalize(it) in wanted }
    }
}
