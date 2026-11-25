package app.cavecad.android

import org.json.JSONObject
import org.junit.Assert.*
import org.junit.Test

class ShellModelTest {
    private fun screens(n: Int) = (1..n).map { JSONObject().put("id", "s$it").put("title", "S$it").put("icon", "more") }

    @Test fun tabsFollowTheWebList() {
        val m = ShellModel(); m.setScreens(screens(3))
        assertEquals(listOf("s1", "s2", "s3"), m.tabs.map { it.id })
    }

    @Test fun everyScreenIsATab() {
        val m = ShellModel(); m.setScreens(screens(8))
        assertEquals(8, m.tabs.size)
    }

    @Test fun selectingEmitsShowScreen() {
        val m = ShellModel()
        val emitted = mutableListOf<Triple<String, String, Any>>()
        m.emit = { a, b, c -> emitted.add(Triple(a, b, c)) }
        m.setScreens(screens(2))
        m.select("s2")
        assertEquals("s2", m.selected)
        assertEquals("showScreen", emitted.last().second)
        assertEquals(mapOf("id" to "s2"), emitted.last().third)
    }

    @Test fun cavesAreReplacedByEachList() {
        val m = ShellModel()
        m.setCaves(listOf(JSONObject().put("id", "1").put("name", "Pitfall").put("subtitle", "3 trips").put("favorite", true).put("openNow", true)))
        assertEquals("Pitfall", m.caves.first().name)
        assertTrue(m.caves.first().favorite)
        m.setCaves(emptyList())
        assertTrue(m.caves.isEmpty())
    }

    @Test fun samplesAreKeptSeparately() {
        val m = ShellModel()
        m.setSamples(listOf(JSONObject().put("id", "sample:pitfall").put("name", "Pitfall Cave").put("subtitle", "Sample")))
        assertEquals("sample:pitfall", m.samples.first().id)
        assertTrue(m.caves.isEmpty())
    }

    @Test fun capabilitiesFeedTheModel() {
        val m = ShellModel(); val b = Bridge()
        b.mainPost = { it.run() }; b.outbox = {}
        b.register(ScreensCapability(m)); b.register(ShelfCapability(m))
        b.receive("""{"ns":"screens","type":"list","id":1,"data":[{"id":"survey","title":"Survey"},{"id":"sketch","title":"Sketch"}]}""")
        b.receive("""{"ns":"shelf","type":"list","id":2,"data":{"caves":[],"samples":[{"id":"sample:pitfall","name":"Pitfall Cave"}]}}""")
        assertEquals(listOf("survey", "sketch"), m.tabs.map { it.id })
        assertEquals("survey", m.selected)
        assertEquals("sample:pitfall", m.samples.single().id)
    }

    @Test fun selectFromWebDoesNotEmitAndClosesCaves() {
        val m = ShellModel()
        var emitted = 0; var changed = 0
        m.emit = { _, _, _ -> emitted++ }
        m.setScreens(screens(3))
        emitted = 0
        m.onChange = { changed++ }
        m.showCaves(); changed = 0
        m.selectFromWeb("s3")
        assertEquals("s3", m.selected)
        assertFalse(m.showingCaves)
        assertEquals(0, emitted)
        assertEquals(1, changed)
    }

    @Test fun selectFromWebIgnoresUnknownIds() {
        val m = ShellModel(); m.setScreens(screens(2))
        m.selectFromWeb("nope")
        assertEquals("s1", m.selected)
    }

    @Test fun appCapabilityRoutesScreenChanged() {
        val m = ShellModel(); val b = Bridge(); val sent = ArrayList<String>()
        b.mainPost = { it.run() }; b.outbox = { sent.add(it) }
        var emitted = 0
        m.emit = { _, _, _ -> emitted++ }
        m.setScreens(screens(3)); emitted = 0
        b.register(AppCapability(m))
        b.receive("""{"ns":"app","type":"screenChanged","data":{"id":"s2"}}""")
        assertEquals("s2", m.selected)
        assertEquals(0, emitted)
        assertTrue(sent.isEmpty())
        b.receive("""{"ns":"app","type":"screenChanged","data":{"id":"zzz"}}""")
        assertEquals("s2", m.selected)
    }

    @Test fun settingsIsPinnedLast() {
        val m = ShellModel()
        m.setScreens(listOf("settings", "survey", "extra", "sketch").map { JSONObject().put("id", it).put("title", it) })
        assertEquals(listOf("survey", "extra", "sketch", "settings"), m.tabs.map { it.id })
    }

    @Test fun startupSelectionIsFirstWebScreenNotSettingsOrCaves() {
        val m = ShellModel()
        m.setScreens(listOf("settings", "survey").map { JSONObject().put("id", it).put("title", it) })
        assertEquals("survey", m.selected)
        assertFalse(m.showingCaves)
    }

    @Test fun cavesIsNativeAndShowsTheListWhenSelected() {
        val m = ShellModel(); m.setScreens(screens(2))
        assertTrue(m.tabs.none { it.id == "caves" })
        m.showCaves()
        assertTrue(m.showingCaves)
        assertEquals("s1", m.selected)
    }

    @Test fun lockedForcesCavesAndBlocksSelect() {
        val m = ShellModel(); m.setScreens(screens(3))
        var emitted = 0
        m.emit = { _, _, _ -> emitted++ }
        m.setGate(true, "Pick or start a cave to continue")
        assertTrue(m.locked); assertTrue(m.showingCaves)
        assertEquals("Pick or start a cave to continue", m.gateMessage)
        m.select("s3")
        assertEquals("s1", m.selected); assertEquals(0, emitted)
        m.selectFromWeb("s2")
        assertEquals("s1", m.selected); assertTrue(m.showingCaves)
    }

    @Test fun unlockLeavesCavesAndSelectsFirstScreen() {
        val m = ShellModel(); m.setScreens(screens(3))
        val shown = mutableListOf<Any>()
        m.emit = { _, t, d -> if (t == "showScreen") shown.add(d) }
        m.setGate(true, "x")
        m.setGate(false, null)
        assertFalse(m.locked); assertFalse(m.showingCaves)
        assertEquals("s1", m.selected)
        assertEquals(listOf<Any>(mapOf("id" to "s1")), shown)
        m.select("s3")
        assertEquals("s3", m.selected)
    }

    @Test fun requestCavesShowsTheList() {
        val m = ShellModel(); m.setScreens(screens(2))
        m.requestCaves()
        assertTrue(m.showingCaves)
    }

    @Test fun gateAndRequestCavesComeFromTheAppCapability() {
        val m = ShellModel(); val b = Bridge()
        b.mainPost = { it.run() }; b.outbox = {}
        m.setScreens(screens(2))
        b.register(AppCapability(m))
        b.receive("""{"ns":"app","type":"gate","data":{"locked":true,"reason":"cave","message":"Pick"}}""")
        assertTrue(m.locked); assertTrue(m.showingCaves)
        b.receive("""{"ns":"app","type":"gate","data":{"locked":false}}""")
        assertFalse(m.showingCaves)
        m.setGate(true, null); m.showingCaves = false
        b.receive("""{"ns":"app","type":"requestCaves","data":{}}""")
        assertTrue(m.showingCaves)
    }

    @Test fun newCaveWhileLockedShowsTheWebDialogAndOpenWaitsForTheGate() {
        val m = ShellModel(); m.setScreens(screens(2))
        val sent = mutableListOf<String>()
        m.emit = { ns, t, _ -> sent.add("$ns.$t") }
        m.setGate(true, "x")
        m.openCave("c1")
        assertTrue(m.showingCaves)
        m.startNewCave()
        assertFalse(m.showingCaves)
        assertEquals(listOf("shelf.openCave", "shelf.newCave"), sent)
        m.requestCaves()
        assertTrue(m.showingCaves)
    }
}
