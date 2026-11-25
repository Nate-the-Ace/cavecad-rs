package app.cavecad.android

import org.json.JSONObject

data class Tab(val id: String, val title: String, val icon: String)
data class CaveRow(val id: String, val name: String, val subtitle: String, val favorite: Boolean, val openNow: Boolean)

/** What the native chrome shows: the tabs the web reported, which is selected, and the caves list. */
class ShellModel {
    var all: List<Tab> = emptyList(); private set
    var caves: List<CaveRow> = emptyList(); private set
    var samples: List<CaveRow> = emptyList(); private set
    var selected = ""; private set
    var showingCaves = false

    /** The web's gate (`app.gate`): while locked nothing but the Caves list is usable. */
    var locked = false; private set
    var gateMessage: String? = null; private set

    /** How the model tells the web something (set by the app to `bridge.emit`). */
    var emit: (String, String, Any) -> Unit = { _, _, _ -> }

    /** The view redraws on this (set by the activity). */
    var onChange: () -> Unit = {}

    /** The top row scrolls, so every screen is a tab. */
    val tabs: List<Tab> get() = all

    fun setScreens(list: List<JSONObject>) {
        val web = list.mapNotNull {
            val id = it.optString("id", ""); val title = it.optString("title", "")
            if (id.isEmpty() || title.isEmpty()) null else Tab(id, title, it.optString("icon", "more"))
        }
        // Caves is the native tab at the far left; Settings is pinned to the far right whatever order the web lists.
        all = web.filter { it.id != "settings" } + web.filter { it.id == "settings" }
        if (selected.isEmpty() || all.none { it.id == selected }) all.firstOrNull()?.let { select(it.id) }
        onChange()
    }

    private fun rows(list: List<JSONObject>) = list.mapNotNull {
        val id = it.optString("id", ""); val name = it.optString("name", "")
        if (id.isEmpty() || name.isEmpty()) null
        else CaveRow(id, name, it.optString("subtitle", ""), it.optBoolean("favorite", false), it.optBoolean("openNow", false))
    }

    fun setCaves(list: List<JSONObject>) { caves = rows(list); onChange() }
    fun setSamples(list: List<JSONObject>) { samples = rows(list); onChange() }

    fun select(id: String) {
        if (locked) return
        selected = id
        showingCaves = false
        emit("app", "showScreen", mapOf("id" to id))
        onChange()
    }

    /** The web switched screens by itself: follow it without telling it back. */
    fun selectFromWeb(id: String) {
        if (locked || all.none { it.id == id }) return
        selected = id
        showingCaves = false
        onChange()
    }

    fun showCaves() { showingCaves = true; onChange() }

    /** The web says it is blocked (or no longer). Locking forces the Caves list; unlocking leaves it for the first web screen. */
    fun setGate(lock: Boolean, message: String?) {
        val was = locked
        locked = lock
        gateMessage = if (lock) message else null
        if (lock) { showingCaves = true; onChange() }
        else if (was) { showingCaves = false; all.firstOrNull()?.let { select(it.id) } ?: onChange() }
        else onChange()
    }

    /** The web asked to see the Caves list (its "Open Caves" button). */
    fun requestCaves() = showCaves()

    /** "New cave" in the Caves list: the web asks for the name. Locked, the web's pick-a-cave view and dialog is shown instead of the list. */
    fun startNewCave() {
        emit("shelf", "newCave", emptyMap<String, Any>())
        if (locked) { showingCaves = false; onChange() } else all.firstOrNull()?.let { select(it.id) }
    }

    /** A cave row was tapped. Unlocked: go to the first screen now. Locked: the web's `gate` unlocks us when it opens. */
    fun openCave(id: String) {
        emit("shelf", "openCave", mapOf("id" to id))
        if (!locked) all.firstOrNull()?.let { select(it.id) }
    }
}
