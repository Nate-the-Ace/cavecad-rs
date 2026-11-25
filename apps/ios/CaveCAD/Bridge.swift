// apps/ios/CaveCAD/Bridge.swift  (stub; Task 12 replaces it)
import WebKit
final class Bridge: NSObject, WKScriptMessageHandler {
    weak var web: WKWebView?
    func attach(_ view: WKWebView) { web = view }
    func userContentController(_ c: WKUserContentController, didReceive m: WKScriptMessage) {}
}
