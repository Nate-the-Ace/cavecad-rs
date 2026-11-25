// apps/ios/CaveCAD/ShellModel.swift
import SwiftUI

struct Tab: Identifiable, Equatable { let id: String; let title: String; let icon: String }
struct CaveRow: Identifiable, Equatable { let id: String; let name: String; let subtitle: String; let favorite: Bool; let openNow: Bool }

/// The web's gate (`app.gate`): while locked nothing but the Caves list is usable.
struct Gate: Equatable { var locked = false; var message: String? = nil }

/// What the native chrome shows: the tabs the web reported, which is selected, and the caves list.
@MainActor
@Observable
final class ShellModel {
    private(set) var all: [Tab] = []
    private(set) var caves: [CaveRow] = []
    private(set) var samples: [CaveRow] = []
    var selected = ""
    var showingCaves = false
    private(set) var gate = Gate()
    var locked: Bool { gate.locked }
    /// How the model tells the web something (set by the app to `bridge.emit`).
    var emit: (String, String, Any) -> Void = { _, _, _ in }

    /// The top row scrolls, so every screen is a tab.
    var tabs: [Tab] { all }

    func setScreens(_ list: [[String: Any]]) {
        let web: [Tab] = list.compactMap {
            guard let id = $0["id"] as? String, let title = $0["title"] as? String else { return nil }
            return Tab(id: id, title: title, icon: $0["icon"] as? String ?? "more")
        }
        // Caves is the native tab at the far left; Settings is pinned to the far right whatever order the web lists.
        all = web.filter { $0.id != "settings" } + web.filter { $0.id == "settings" }
        if selected.isEmpty || !all.contains(where: { $0.id == selected }) { if let f = all.first { select(f.id) } }
    }

    /// The web says it is blocked (or no longer). Locking forces the Caves list; unlocking leaves it for the first web screen.
    func setGate(locked: Bool, message: String?) {
        let was = gate.locked
        gate = Gate(locked: locked, message: locked ? message : nil)
        if locked { showingCaves = true }
        else if was { showingCaves = false; if let f = all.first { select(f.id) } }
    }

    /// The web asked to see the Caves list (its "Open Caves" button).
    func requestCaves() { showingCaves = true }

    /// "New cave" in the Caves list: the web asks for the name. Unlocked, the web screen comes up; locked, the web's
    /// pick-a-cave view (and its dialog) is shown instead of the list until the dialog is cancelled or a cave starts.
    func startNewCave() {
        emit("shelf", "newCave", [:] as [String: Any])
        if locked { showingCaves = false } else if let f = tabs.first { select(f.id) }
    }

    /// A cave row was tapped. Unlocked: go to the first screen now. Locked: the web's `gate` unlocks us when it opens.
    func openCave(_ id: String) {
        emit("shelf", "openCave", ["id": id])
        if !locked, let f = tabs.first { select(f.id) }
    }

    private static func rows(_ list: [[String: Any]]) -> [CaveRow] {
        list.compactMap {
            guard let id = $0["id"] as? String, let name = $0["name"] as? String else { return nil }
            return CaveRow(id: id, name: name, subtitle: $0["subtitle"] as? String ?? "", favorite: $0["favorite"] as? Bool ?? false, openNow: $0["openNow"] as? Bool ?? false)
        }
    }

    func setCaves(_ list: [[String: Any]]) { caves = Self.rows(list) }
    func setSamples(_ list: [[String: Any]]) { samples = Self.rows(list) }

    func select(_ id: String) {
        if locked { return }
        selected = id
        showingCaves = false
        emit("app", "showScreen", ["id": id])
    }

    /// The web switched screens by itself: follow it without telling it back.
    func selectFromWeb(_ id: String) {
        guard !locked, all.contains(where: { $0.id == id }) else { return }
        selected = id
        showingCaves = false
    }
}
