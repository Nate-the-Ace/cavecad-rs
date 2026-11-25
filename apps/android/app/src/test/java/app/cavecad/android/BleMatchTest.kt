package app.cavecad.android

import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

class BleMatchTest {
    private val nus = "6E400001-B5A3-F393-E0A9-E50E24DCCA9E"
    @Test fun prefixMatches() = assertTrue(BleMatch.matches("CavwayX1-1234", emptyList(), listOf("CavwayX1-"), emptyList(), false))
    @Test fun otherNameDoesNotMatch() = assertFalse(BleMatch.matches("JBL Speaker", emptyList(), listOf("CavwayX1-"), emptyList(), false))
    @Test fun emptyNameDoesNotMatchPrefix() = assertFalse(BleMatch.matches("", emptyList(), listOf("CavwayX1-"), emptyList(), false))
    @Test fun anyMatchesAll() = assertTrue(BleMatch.matches("", emptyList(), emptyList(), emptyList(), true))
    @Test fun serviceMatches() = assertTrue(BleMatch.matches("x", listOf(nus.lowercase()), emptyList(), listOf(nus), false))
    @Test fun shortServiceMatchesLongForm() = assertTrue(BleMatch.matches("", listOf("FFE0"), emptyList(), listOf("0000ffe0-0000-1000-8000-00805f9b34fb"), false))
    @Test fun unwantedServiceDoesNotMatch() = assertFalse(BleMatch.matches("", listOf("180F"), emptyList(), listOf(nus), false))
    @Test fun nothingRequestedMatchesNothing() = assertFalse(BleMatch.matches("CavwayX1-1", listOf(nus), emptyList(), emptyList(), false))
}
