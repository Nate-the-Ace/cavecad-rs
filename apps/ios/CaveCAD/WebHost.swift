// apps/ios/CaveCAD/WebHost.swift
import SwiftUI
import WebKit

/// The one WKWebView the app owns: the CaveCAD web app in ?shell=app mode.
struct WebHost: UIViewRepresentable {
    let bridge: Bridge

    func makeUIView(context: Context) -> WKWebView {
        let config = WKWebViewConfiguration()
        let root = Bundle.main.resourceURL!.appendingPathComponent("Web")
        config.setURLSchemeHandler(AppSchemeHandler(root: root), forURLScheme: "app")
        config.userContentController.add(bridge, name: "cavecad")
        config.allowsInlineMediaPlayback = true
        let view = WKWebView(frame: .zero, configuration: config)
        view.scrollView.bounces = false
        view.scrollView.contentInsetAdjustmentBehavior = .never
        view.isOpaque = false
        view.backgroundColor = .clear
        #if DEBUG
        view.isInspectable = true
        #endif
        view.navigationDelegate = context.coordinator
        bridge.attach(view)
        view.load(URLRequest(url: URL(string: "app://localhost/index.html?shell=app")!))
        return view
    }

    func makeCoordinator() -> Coordinator { Coordinator(bridge: bridge) }

    final class Coordinator: NSObject, WKNavigationDelegate {
        let bridge: Bridge
        init(bridge: Bridge) { self.bridge = bridge }
        func webView(_ webView: WKWebView, didFinish navigation: WKNavigation!) {
            Task { @MainActor in self.bridge.onPageLoaded() }
        }
    }

    func updateUIView(_ uiView: WKWebView, context: Context) {}
}
