// The watch's side of the watch link (docs/WATCH-LINK.md): keeps the latest status, plays one haptic per event,
// sends commands and waits up to 3 s for each reply. No survey logic: the phone decides everything.

import Foundation
import Observation
import WatchConnectivity
import WatchKit
import WatchLinkKit

@MainActor
@Observable
final class PhoneLink: NSObject, WCSessionDelegate {
  private(set) var status: Status?
  private(set) var reachable = false
  private(set) var versionMismatch = false
  /// A short line under the buttons: the last command's error, or "Phone didn't answer".
  private(set) var notice = ""
  private var lastSeq = 0
  private var lastStatusSeq = 0
  private var latestId = ""

  override init() {
    super.init()
    if WCSession.isSupported() {
      WCSession.default.delegate = self
      WCSession.default.activate()
    }
  }

  // ---- incoming ----

  private func take(_ text: String?) {
    guard let text else { return }
    do {
      switch try decodeAny(text) {
      case .status(let s):
        versionMismatch = false
        if s.seq < lastStatusSeq { lastSeq = 0 }  // the phone restarted: its numbering starts again
        lastStatusSeq = s.seq
        status = s
      case .event(let e):
        guard e.seq > lastSeq else { return }
        lastSeq = e.seq
        buzz(e.kind)
      default:
        break
      }
    } catch WatchLinkError.version {
      versionMismatch = true
    } catch {}
  }

  private func buzz(_ kind: EventKind) {
    let d = WKInterfaceDevice.current()
    switch kind {
    case .splay: d.play(.click)
    case .group:
      d.play(.click)
      DispatchQueue.main.asyncAfter(deadline: .now() + 0.25) { d.play(.click) }
    case .leg: d.play(.success)
    case .refused, .link_lost: d.play(.failure)
    }
  }

  // ---- outgoing ----

  /// Commands sent and not answered yet, by id.
  private var pending: Set<String> = []

  func send(_ name: CommandName) {
    guard reachable, !versionMismatch else {
      WKInterfaceDevice.current().play(.failure)
      return
    }
    let cmd = Command(name: name)
    guard let json = try? Message.cmd(cmd).json() else { return }
    let id = cmd.id
    notice = ""
    latestId = id
    pending.insert(id)
    WCSession.default.sendMessage(
      ["json": json],
      replyHandler: { reply in
        let text = reply["json"] as? String
        Task { @MainActor in self.answered(id, text) }
      },
      errorHandler: { _ in
        Task { @MainActor in self.answered(id, nil) }
      })
    Task { @MainActor in
      try? await Task.sleep(for: .seconds(3))
      if self.pending.remove(id) != nil { self.fail("Phone didn't answer", id) }
    }
  }

  private func answered(_ id: String, _ text: String?) {
    guard pending.remove(id) != nil else { return }  // too late: the timeout already spoke
    guard let text, case .reply(let r)? = try? decodeAny(text) else { return fail("Phone didn't answer", id) }
    if !r.ok { fail(r.error ?? "Didn't work", id) }
  }

  private func fail(_ why: String, _ id: String) {
    if id == latestId { notice = why }
    WKInterfaceDevice.current().play(.failure)
  }

  // ---- WCSessionDelegate (called off the main actor) ----

  nonisolated func session(_ session: WCSession, activationDidCompleteWith state: WCSessionActivationState, error: Error?) {
    let json = session.receivedApplicationContext["json"] as? String
    let r = session.isReachable
    Task { @MainActor in
      self.reachable = r
      if self.status == nil { self.take(json) }  // never overwrite a status that already arrived
    }
  }

  nonisolated func sessionReachabilityDidChange(_ session: WCSession) {
    let r = session.isReachable
    Task { @MainActor in self.reachable = r }
  }

  nonisolated func session(_ session: WCSession, didReceiveApplicationContext ctx: [String: Any]) {
    let json = ctx["json"] as? String
    Task { @MainActor in self.take(json) }
  }

  nonisolated func session(_ session: WCSession, didReceiveMessage message: [String: Any]) {
    let json = message["json"] as? String
    Task { @MainActor in self.take(json) }
  }
}
