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

  override func load(webview: WKWebView) {
    web = webview
    if WCSession.isSupported() {
      let s = WCSession.default
      s.delegate = self
      s.activate()
    }
    NotificationCenter.default.addObserver(
      self, selector: #selector(resign), name: UIApplication.willResignActiveNotification, object: nil)
  }

  // ---- into the page ----

  private func deliver(_ js: String) {
    DispatchQueue.main.async {
      self.web?.evaluateJavaScript("window.__cavecadWatch && window.__cavecadWatch(\(js))", completionHandler: nil)
    }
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
    guard let (js, obj) = Self.clean(message) else {
      replyHandler(["json": "{\"v\":1,\"type\":\"reply\",\"id\":\"\",\"ok\":false,\"error\":\"bad message\"}"])
      return
    }
    if let id = obj["id"] as? String {
      DispatchQueue.main.async {
        self.replies[id] = replyHandler
        DispatchQueue.main.asyncAfter(deadline: .now() + 5) { self.replies.removeValue(forKey: id) }
      }
    }
    deliver(js)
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
      UIApplication.shared.isIdleTimerDisabled = a.on
      if a.on && a.dim {
        if self.savedBrightness == nil { self.savedBrightness = UIScreen.main.brightness }
        UIScreen.main.brightness = 0.05
      } else {
        self.restoreBrightness()
      }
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
  }
}

@_cdecl("init_plugin_watch_link")
func initPlugin() -> Plugin {
  NSLog("[watch-link] plugin loaded")
  return WatchLinkPlugin()
}
