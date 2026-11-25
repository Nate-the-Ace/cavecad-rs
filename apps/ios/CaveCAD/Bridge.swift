// apps/ios/CaveCAD/Bridge.swift
import WebKit

/// The Swift end of docs/NATIVE-BRIDGE.md: JSON in from the web, routed by namespace to registered
/// capabilities; JSON out to the page through `window.__cavecadNative`.
@MainActor
final class Bridge: NSObject, WKScriptMessageHandler {
    weak var web: WKWebView?
    private var capabilities: [String: BridgeCapability] = [:]
    /// Where outgoing JSON goes. The webview by default; tests replace it.
    /// Called when the page finishes loading (the app re-announces itself then).
    var onPageLoaded: () -> Void = {}
    var outbox: (String) -> Void = { _ in }

    override init() {
        super.init()
        outbox = { [weak self] json in
            // The JSON travels as a JS string literal (the JSON of a string is one).
            guard let lit = try? JSONEncoder().encode(json), let s = String(data: lit, encoding: .utf8) else { return }
            self?.web?.evaluateJavaScript("window.__cavecadNative && window.__cavecadNative(\(s))")
        }
    }

    func attach(_ view: WKWebView) { web = view }
    func register(_ cap: BridgeCapability) { capabilities[cap.namespace] = cap }

    nonisolated static func encode(_ obj: Any) -> String {
        let data = (try? JSONSerialization.data(withJSONObject: obj, options: [.sortedKeys, .fragmentsAllowed])) ?? Data("{}".utf8)
        return String(decoding: data, as: UTF8.self)
    }

    nonisolated static func encodeEvent(ns: String, type: String, data: Any) -> String {
        encode(["ns": ns, "type": type, "data": data])
    }

    /// An event for the web (no id).
    func emit(_ ns: String, _ type: String, _ data: Any = [String: Any]()) {
        outbox(Self.encodeEvent(ns: ns, type: type, data: data))
    }

    struct Parsed { let ns: String; let type: String; let id: Int?; let data: [String: Any] }

    /// A non-object `data` (the arrays of `screens.list` and `shelf.list`) is kept under the key `"_"`.
    nonisolated static func parse(_ json: String) -> Parsed? {
        guard let obj = try? JSONSerialization.jsonObject(with: Data(json.utf8)) as? [String: Any],
              let ns = obj["ns"] as? String, let type = obj["type"] as? String else { return nil }
        let data: [String: Any]
        if let d = obj["data"] as? [String: Any] { data = d }
        else if let raw = obj["data"], !(raw is NSNull) { data = ["_": raw] }
        else { data = [:] }
        return Parsed(ns: ns, type: type, id: obj["id"] as? Int, data: data)
    }

    func receive(_ json: String) {
        guard let p = Self.parse(json) else { return }
        let call = Call(ns: p.ns, type: p.type, id: p.id, data: p.data, send: outbox)
        guard let cap = capabilities[p.ns] else { call.fail("no-capability"); return }
        cap.handle(call, bridge: self)
    }

    nonisolated func userContentController(_ c: WKUserContentController, didReceive m: WKScriptMessage) {
        guard let json = m.body as? String else { return }
        Task { @MainActor in self.receive(json) }
    }
}
