// apps/ios/CaveCAD/AppSchemeHandler.swift
import WebKit
import UniformTypeIdentifiers

/// Serves the bundled web app at app://localhost/…, so ES modules and wasm load as they do from a web server
/// (file:// URLs cannot). Files come only from the bundle's `Web` folder.
final class AppSchemeHandler: NSObject, WKURLSchemeHandler {
    private let root: URL

    init(root: URL) { self.root = root.standardizedFileURL }

    static func mime(for ext: String) -> String {
        switch ext.lowercased() {
        case "wasm": return "application/wasm"
        case "js", "mjs": return "text/javascript"
        case "css": return "text/css"
        case "html": return "text/html"
        case "json": return "application/json"
        case "svg": return "image/svg+xml"
        default: return UTType(filenameExtension: ext)?.preferredMIMEType ?? "application/octet-stream"
        }
    }

    /// The file a URL path means, or nil when it would leave the root.
    func fileURL(forPath path: String) -> URL? {
        let rel = path == "/" || path.isEmpty ? "/index.html" : path
        let url = root.appendingPathComponent(String(rel.dropFirst())).standardizedFileURL
        return url.path.hasPrefix(root.path) ? url : nil
    }

    func webView(_ webView: WKWebView, start task: any WKURLSchemeTask) {
        guard let url = task.request.url, let file = fileURL(forPath: url.path),
              let data = try? Data(contentsOf: file) else {
            task.didReceive(HTTPURLResponse(url: task.request.url!, statusCode: 404, httpVersion: nil, headerFields: nil)!)
            task.didFinish()
            return
        }
        let headers = ["Content-Type": Self.mime(for: file.pathExtension), "Content-Length": "\(data.count)", "Cache-Control": "no-store"]
        task.didReceive(HTTPURLResponse(url: url, statusCode: 200, httpVersion: nil, headerFields: headers)!)
        task.didReceive(data)
        task.didFinish()
    }

    func webView(_ webView: WKWebView, stop task: any WKURLSchemeTask) {}
}
