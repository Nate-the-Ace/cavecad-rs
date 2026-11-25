// apps/ios/CaveCAD/RootView.swift
import SwiftUI

struct RootView: View {
    @State private var bridge = Bridge()
    var body: some View {
        WebHost(bridge: bridge).ignoresSafeArea()
    }
}
