// apps/ios/CaveCAD/ShellModel.swift
import SwiftUI

struct Tab: Identifiable, Equatable { let id: String; let title: String; let icon: String }
struct CaveRow: Identifiable, Equatable { let id: String; let name: String; let subtitle: String; let favorite: Bool; let openNow: Bool }

/// What the native chrome shows: the tabs the web reported, which is selected, and the caves list.
@MainActor
@Observable
final class ShellModel {
    private(set) var all: [Tab] = []
    private(set) var caves: [CaveRow] = []
    private(set) var samples: [CaveRow] = []
    var selected = ""
    var showingCaves = false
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

    private static func rows(_ list: [[String: Any]]) -> [CaveRow] {
        list.compactMap {
            guard let id = $0["id"] as? String, let name = $0["name"] as? String else { return nil }
            return CaveRow(id: id, name: name, subtitle: $0["subtitle"] as? String ?? "", favorite: $0["favorite"] as? Bool ?? false, openNow: $0["openNow"] as? Bool ?? false)
        }
    }

    func setCaves(_ list: [[String: Any]]) { caves = Self.rows(list) }
    func setSamples(_ list: [[String: Any]]) { samples = Self.rows(list) }

    func select(_ id: String) {
        selected = id
        showingCaves = false
        emit("app", "showScreen", ["id": id])
    }

    /// The web switched screens by itself: follow it without telling it back.
    func selectFromWeb(_ id: String) {
        guard all.contains(where: { $0.id == id }) else { return }
        selected = id
        showingCaves = false
    }
}
