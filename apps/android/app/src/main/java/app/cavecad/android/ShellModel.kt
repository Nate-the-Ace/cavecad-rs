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

    /** How the model tells the web something (set by the app to `bridge.emit`). */
    var emit: (String, String, Any) -> Unit = { _, _, _ -> }

    /** The view redraws on this (set by the activity). */
    var onChange: () -> Unit = {}

    /** The top row scrolls, so every screen is a tab. */
    val tabs: List<Tab> get() = all

    fun setScreens(list: List<JSONObject>) {
        all = list.mapNotNull {
            val id = it.optString("id", ""); val title = it.optString("title", "")
            if (id.isEmpty() || title.isEmpty()) null else Tab(id, title, it.optString("icon", "more"))
        }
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
        selected = id
        showingCaves = false
        emit("app", "showScreen", mapOf("id" to id))
        onChange()
    }

    fun showCaves() { showingCaves = true; onChange() }
}
