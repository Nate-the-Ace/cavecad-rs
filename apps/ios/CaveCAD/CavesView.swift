// apps/ios/CaveCAD/CavesView.swift
import SwiftUI

struct CavesView: View {
    let model: ShellModel
    let bridge: Bridge
    @State private var asking: CaveRow?

    var body: some View {
        NavigationStack {
            List {
                if model.locked {
                    Section {
                        Label(model.gate.message ?? "Pick or start a cave to continue", systemImage: "exclamationmark.circle.fill")
                            .font(.headline).foregroundStyle(.white).frame(maxWidth: .infinity, alignment: .leading).padding(.vertical, 8)
                    }.listRowBackground(Color.accentColor)
                }
                Section {
                    if model.caves.isEmpty { Text("No caves kept yet. Start one, or open a sample.").foregroundStyle(.secondary) }
                    ForEach(model.caves) { c in row(c).swipeActions { Button("Forget", role: .destructive) { asking = c } } }
                }
                if !model.samples.isEmpty {
                    Section("Samples") { ForEach(model.samples) { row($0) } }
                }
            }
            .navigationTitle("Caves")
            .toolbar { Button("New cave", systemImage: "plus") { model.startNewCave() } }
            .confirmationDialog("Forget this cave?", isPresented: Binding(get: { asking != nil }, set: { if !$0 { asking = nil } }), presenting: asking) { c in
                Button("Forget \(c.name)", role: .destructive) { bridge.emit("shelf", "forgetCave", ["id": c.id]) }
            } message: { c in Text("This removes the copy this app keeps of \(c.name). Files you exported are not touched.") }
        }
    }

    private func row(_ c: CaveRow) -> some View {
        Button {
            model.openCave(c.id)
        } label: {
            VStack(alignment: .leading) {
                HStack { Text(c.name).font(.headline); if c.favorite { Image(systemName: "star.fill") }; if c.openNow { Text("open now").font(.caption).foregroundStyle(.secondary) } }
                Text(c.subtitle).font(.subheadline).foregroundStyle(.secondary)
            }.frame(minHeight: 44)
        }
    }
}
