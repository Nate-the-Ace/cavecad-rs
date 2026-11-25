// apps/ios/CaveCAD/BlePicker.swift
import SwiftUI

struct Found: Identifiable { let id: UUID; let name: String; let rssi: Int }

/// The sheet the person picks an instrument from. The capability fills `found` while scanning and calls `choose`.
@MainActor
@Observable
final class BlePicker {
    var presenting = false
    var found: [Found] = []
    var onChoose: ((UUID?) -> Void)?
    /// Closes the sheet and answers the waiting pick once (nil = cancelled). Safe to call again.
    func choose(_ id: UUID?) {
        presenting = false
        let f = onChoose
        onChoose = nil
        f?(id)
    }
}

struct BlePickerView: View {
    let picker: BlePicker
    var body: some View {
        NavigationStack {
            List(picker.found) { d in
                Button { picker.choose(d.id) } label: {
                    HStack { Text(d.name.isEmpty ? "Unnamed device" : d.name).frame(minHeight: 44); Spacer(); Text("\(d.rssi) dBm").font(.caption).foregroundStyle(.secondary) }
                }
            }
            .overlay { if picker.found.isEmpty { ContentUnavailableView("Looking for instruments…", systemImage: "antenna.radiowaves.left.and.right", description: Text("Switch the instrument on and keep it close.")) } }
            .navigationTitle("Instruments")
            .toolbar { Button("Cancel") { picker.choose(nil) } }
        }
        .presentationDetents([.medium, .large])
    }
}
