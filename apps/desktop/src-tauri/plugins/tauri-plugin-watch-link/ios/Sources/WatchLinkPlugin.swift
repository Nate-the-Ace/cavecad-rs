// CaveCAD on iPhone <-> the CaveCAD watch app (docs/WATCH-LINK.md). Every message travels as ["json": "<JSON>"].
// Inbound messages are parsed and re-serialized before they reach the page, so only JSON objects ever get there.

import Foundation
import Tauri
import UIKit
import WatchConnectivity
import WebKit

struct SendArgs: Decodable {
  let json: String
  let latest: Bool
}

struct ReplyArgs: Decodable {
  let id: String
  let json: String
}

struct AwakeArgs: Decodable {
  let on: Bool
  let dim: Bool
}

class WatchLinkPlugin: Plugin, WCSessionDelegate {
  private weak var web: WKWebView?
  /// Reply handlers of watch commands waiting for the page's answer, by command id (main queue only).
  private var replies: [String: ([String: Any]) -> Void] = [:]
  /// Brightness before dimming, to put back.
  private var savedBrightness: CGFloat?
  /// What the page last asked for; re-applied when the app becomes active again.
  private var wantAwake = false
  private var wantDim = false
  private static let savedKey = "watchLinkSavedBrightness"

  // Everything starts here, not in load(webview:): Tauri calls load only for plugins registered before the webview
  // exists, and this app registers its plugins after (seen on the simulator: load never ran, WCSession never
  // activated). The webview is found when first needed instead (`webview()`).
  override init() {
    super.init()
    DispatchQueue.main.async { self.start() }
  }

  override func load(webview: WKWebView) {
    web = webview
  }

  private var started = false

  private func start() {
    guard !started else { return }
    started = true
    // The app was killed while dimmed: put the screen back.
    if let b = UserDefaults.standard.object(forKey: Self.savedKey) as? Double {
      UIScreen.main.brightness = CGFloat(b)
      UserDefaults.standard.removeObject(forKey: Self.savedKey)
    }
    if WCSession.isSupported() {
      let s = WCSession.default
      s.delegate = self
      s.activate()
    }
    NotificationCenter.default.addObserver(
      self, selector: #selector(resign), name: UIApplication.willResignActiveNotification, object: nil)
    NotificationCenter.default.addObserver(
      self, selector: #selector(becameActive), name: UIApplication.didBecomeActiveNotification, object: nil)
  }

  /// The app's webview (main queue): the one load(webview:) gave, else the first found under Tauri's view controller.
  private func webview() -> WKWebView? {
    if let w = web { return w }
    func find(_ v: UIView) -> WKWebView? {
      if let w = v as? WKWebView { return w }
      for s in v.subviews { if let w = find(s) { return w } }
      return nil
    }
    if let root = manager.viewController?.view, let w = find(root) { web = w }
    return web
  }

  // ---- into the page ----

  /// Puts `js` (re-serialized JSON) into the page; `done` says whether the page took it (main queue).
  private func deliver(_ js: String, done: ((Bool) -> Void)? = nil) {
    DispatchQueue.main.async {
      guard let web = self.webview() else { done?(false); return }
      web.evaluateJavaScript(
        "(typeof window.__cavecadWatch === 'function') ? (window.__cavecadWatch(\(js)), true) : false"
      ) { result, error in
        done?(error == nil && (result as? Bool) == true)
      }
    }
  }

  /// A reply message as the ["json": ...] payload, built without string interpolation.
  static func failure(_ id: String, _ error: String) -> [String: Any] {
    let obj: [String: Any] = ["v": 1, "type": "reply", "id": id, "ok": false, "error": error]
    let d = (try? JSONSerialization.data(withJSONObject: obj)) ?? Data("{}".utf8)
    return ["json": String(data: d, encoding: .utf8) ?? "{}"]
  }

  /// The JSON object inside a WatchConnectivity payload, re-serialized; nil for anything else.
  static func clean(_ payload: [String: Any]) -> (String, [String: Any])? {
    guard let s = payload["json"] as? String, let d = s.data(using: .utf8),
      let obj = try? JSONSerialization.jsonObject(with: d) as? [String: Any],
      let out = try? JSONSerialization.data(withJSONObject: obj),
      let js = String(data: out, encoding: .utf8)
    else { return nil }
    return (js, obj)
  }

  private func pushState() {
    let s = WCSession.default
    deliver(
      "{\"type\":\"link\",\"paired\":\(s.isPaired),\"installed\":\(s.isWatchAppInstalled),\"reachable\":\(s.isReachable)}")
  }

  // ---- WCSessionDelegate ----

  func session(_ session: WCSession, activationDidCompleteWith state: WCSessionActivationState, error: Error?) {
    NSLog("[watch-link] activated state=%d error=%@", state.rawValue, String(describing: error))
    pushState()
  }
  func sessionDidBecomeInactive(_ session: WCSession) {}
  func sessionDidDeactivate(_ session: WCSession) { session.activate() }
  func sessionReachabilityDidChange(_ session: WCSession) { pushState() }
  func sessionWatchStateDidChange(_ session: WCSession) { pushState() }

  func session(
    _ session: WCSession, didReceiveMessage message: [String: Any],
    replyHandler: @escaping ([String: Any]) -> Void
  ) {
    guard let (js, obj) = Self.clean(message), let id = obj["id"] as? String else {
      replyHandler(Self.failure("", "bad message"))
      return
    }
    DispatchQueue.main.async {
      // A suspended page would run the command late, when the app returns: refuse it now.
      guard UIApplication.shared.applicationState == .active else {
        replyHandler(Self.failure(id, "Open CaveCAD on your phone"))
        return
      }
      self.replies[id] = replyHandler
      DispatchQueue.main.asyncAfter(deadline: .now() + 5) { self.replies.removeValue(forKey: id) }
      self.deliver(js) { took in
        if !took, let h = self.replies.removeValue(forKey: id) {
          h(Self.failure(id, "CaveCAD is still starting"))
        }
      }
    }
  }

  func session(_ session: WCSession, didReceiveMessage message: [String: Any]) {
    if let (js, _) = Self.clean(message) { deliver(js) }
  }

  func session(_ session: WCSession, didReceiveUserInfo userInfo: [String: Any] = [:]) {
    if let (js, _) = Self.clean(userInfo) { deliver(js) }
  }

  // ---- commands from the page ----

  @objc public func send(_ invoke: Invoke) throws {
    let a = try invoke.parseArgs(SendArgs.self)
    guard WCSession.isSupported() else { return invoke.resolve(["sent": false]) }
    let s = WCSession.default
    guard s.activationState == .activated, s.isPaired, s.isWatchAppInstalled else {
      return invoke.resolve(["sent": false])
    }
    if a.latest {
      do {
        try s.updateApplicationContext(["json": a.json])
        invoke.resolve(["sent": true])
      } catch {
        invoke.reject("status not sent: \(error.localizedDescription)")
      }
    } else if s.isReachable {
      s.sendMessage(["json": a.json], replyHandler: nil, errorHandler: nil)
      invoke.resolve(["sent": true])
    } else {
      invoke.resolve(["sent": false])
    }
  }

  @objc public func reply(_ invoke: Invoke) throws {
    let a = try invoke.parseArgs(ReplyArgs.self)
    DispatchQueue.main.async {
      self.replies.removeValue(forKey: a.id)?(["json": a.json])
      invoke.resolve([:])
    }
  }

  @objc public func setAwake(_ invoke: Invoke) throws {
    let a = try invoke.parseArgs(AwakeArgs.self)
    DispatchQueue.main.async {
      self.wantAwake = a.on
      self.wantDim = a.on && a.dim
      self.apply()
      invoke.resolve([:])
    }
  }

  @objc public func state(_ invoke: Invoke) {
    let ok = WCSession.isSupported()
    let s = WCSession.default
    invoke.resolve([
      "supported": ok, "paired": ok && s.isPaired, "installed": ok && s.isWatchAppInstalled,
      "reachable": ok && s.isReachable,
    ])
  }

  // ---- leaving the app: never leave the phone stuck awake or dark ----

  private func apply() {
    UIApplication.shared.isIdleTimerDisabled = wantAwake
    if wantAwake && wantDim {
      if savedBrightness == nil {
        savedBrightness = UIScreen.main.brightness
        UserDefaults.standard.set(Double(savedBrightness!), forKey: Self.savedKey)
      }
      UIScreen.main.brightness = 0.05
    } else {
      restoreBrightness()
    }
  }

  @objc func becameActive() {
    DispatchQueue.main.async { self.apply() }
  }

  @objc func resign() {
    DispatchQueue.main.async {
      UIApplication.shared.isIdleTimerDisabled = false
      self.restoreBrightness()
    }
  }

  private func restoreBrightness() {
    if let b = savedBrightness {
      UIScreen.main.brightness = b
      savedBrightness = nil
    }
    UserDefaults.standard.removeObject(forKey: Self.savedKey)
  }
}

@_cdecl("init_plugin_watch_link")
func initPlugin() -> Plugin {
  NSLog("[watch-link] plugin loaded")
  return WatchLinkPlugin()
}
