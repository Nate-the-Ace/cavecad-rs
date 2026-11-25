// apps/ios/CaveCAD/RootView.swift
import SwiftUI

struct RootView: View {
    @State private var bridge = Bridge()
    @State private var model = ShellModel()
    @State private var picker = BlePicker()

    var body: some View {
        VStack(spacing: 0) {
            tabBar
            ZStack {
                WebHost(bridge: bridge).ignoresSafeArea(edges: .bottom)
                if model.showingCaves { CavesView(model: model, bridge: bridge).background(.background) }
            }
        }
        .sheet(isPresented: $picker.presenting, onDismiss: { picker.choose(nil) }) { BlePickerView(picker: picker) }
        .task {
            bridge.register(ScreensCapability(model: model))
            bridge.register(ShelfCapability(model: model))
            bridge.register(BleCapability(picker: picker))
            bridge.register(HapticsCapability())
            bridge.register(KeepAwakeCapability())
            model.emit = { bridge.emit($0, $1, $2) }
            bridge.onPageLoaded = { announce() }
            announce()
        }
    }

    /// Tells the page what it is running in (the page listens for it; sent again when the page finishes loading).
    private func announce() { bridge.emit("app", "info", ["platform": "ios", "version": "0.0.1"]) }

    /// All functions as one tab row along the top: the web's screens, then Caves.
    /// It scrolls sideways when it does not fit, so no screen is ever hidden behind a menu.
    private var tabBar: some View {
        ScrollView(.horizontal, showsIndicators: false) {
            HStack(spacing: 4) {
                ForEach(model.all) { t in
                    tabChip(t.title, symbol(t.icon), on: !model.showingCaves && model.selected == t.id) { model.select(t.id) }
                }
                tabChip("Caves", "folder", on: model.showingCaves) { model.showingCaves = true }
            }
            .padding(.horizontal, 8).padding(.vertical, 6)
        }
        .background(.bar)
        .overlay(alignment: .bottom) { Divider() }
    }

    private func tabChip(_ title: String, _ sf: String, on: Bool, action: @escaping () -> Void) -> some View {
        Button(action: action) {
            HStack(spacing: 5) { Image(systemName: sf); Text(title).font(.subheadline.weight(on ? .semibold : .regular)) }
                .padding(.horizontal, 9).frame(minHeight: 44)
                .background(on ? Color.accentColor : Color.secondary.opacity(0.15), in: Capsule())
                .foregroundStyle(on ? Color.white : Color.primary)
        }
    }

    /// The web's semantic icon names mapped to SF Symbols (the one place that knows them).
    private func symbol(_ icon: String) -> String {
        ["survey": "ruler", "sketch": "scribble", "notebook": "book", "caves": "folder"][icon] ?? "square.grid.2x2"
    }
}
