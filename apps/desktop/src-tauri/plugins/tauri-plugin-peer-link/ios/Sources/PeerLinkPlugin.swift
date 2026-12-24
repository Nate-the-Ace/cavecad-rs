// SPIKE (2026-12-23): the peer link on iPhone and iPad. A hub is a CBPeripheralManager with one service (a write
// characteristic for clients to write to, a notify characteristic it notifies on); a client is a CBCentralManager of
// its own (never btleplug's, so the X1 keeps its link) that scans for the service, connects, subscribes, and scans
// again whenever the link drops. Clients write without response, paced by CoreBluetooth's flow control. iOS sets its own
// scan and advertise duty cycle, so `saver` is Android's only. Text is cut into chunks (first byte 1 on a message's last chunk, 0 before). Events
// queue here until the page polls. See ../../README.md for the field tests.

import CoreBluetooth
import Foundation
import Tauri

private let serviceUUID = CBUUID(string: "7a1c0001-5e3b-4c8e-9f2a-ca7e00c0ffee")
private let writeUUID = CBUUID(string: "7a1c0002-5e3b-4c8e-9f2a-ca7e00c0ffee")
private let notifyUUID = CBUUID(string: "7a1c0003-5e3b-4c8e-9f2a-ca7e00c0ffee")
/// Restore ids: iOS hands the managers back after relaunching the app in the background for a Bluetooth event.
private let peripheralRestoreId = "app.cavecad.peerlink.hub"
private let centralRestoreId = "app.cavecad.peerlink.client"

struct HubArgs: Decodable { let name: String? }
struct SendArgs: Decodable {
  let link: String?
  let text: String
}

/// Cuts and joins messages. A chunk: one flag byte (1 = last) then up to `room - 1` bytes of the message.
final class Framer {
  private var partial: [String: Data] = [:]

  static func chunks(_ text: String, room: Int) -> [Data] {
    let bytes = Data(text.utf8)
    let size = max(1, room - 1)
    var out: [Data] = []
    var at = 0
    repeat {
      let end = min(bytes.count, at + size)
      var c = Data([end >= bytes.count ? 1 : 0])
      c.append(bytes.subdata(in: at..<end))
      out.append(c)
      at = end
    } while at < bytes.count
    return out
  }

  /// A whole message when `chunk` ends one, else nil.
  func take(_ link: String, _ chunk: Data) -> String? {
    guard let flag = chunk.first else { return nil }
    var buf = partial[link] ?? Data()
    buf.append(chunk.dropFirst())
    if flag == 1 {
      partial[link] = nil
      return String(data: buf, encoding: .utf8)
    }
    partial[link] = buf
    return nil
  }

  func drop(_ link: String) { partial[link] = nil }
}

class PeerLinkPlugin: Plugin, CBPeripheralManagerDelegate, CBCentralManagerDelegate, CBPeripheralDelegate {
  private let queue = DispatchQueue(label: "app.cavecad.peerlink")
  private var events: [[String: Any]] = []
  private var state = "idle"
  private let framer = Framer()

  // hub
  private var peripheral: CBPeripheralManager?
  private var notifyChar: CBMutableCharacteristic?
  private var hubName = "CaveCAD"
  private var subscribed: [String: CBCentral] = [:]
  /// Chunks waiting for the notify queue to have room, in order, each with the centrals it goes to (nil: all).
  private var notifyQueue: [(Data, [CBCentral]?)] = []

  // client
  private var central: CBCentralManager?
  private var hubs: [String: CBPeripheral] = [:]
  private var writeChars: [String: CBCharacteristic] = [:]
  private var writeQueue: [String: [Data]] = [:]
  private var joining = false
  /// Hubs being connected to that have not yet subscribed; iOS never times a connect out by itself.
  private var pending: Set<String> = []
  private let connectTimeout: TimeInterval = 10

  // MARK: events

  private func emit(_ e: [String: Any]) {
    var e = e
    e["at"] = Date().timeIntervalSince1970 * 1000
    events.append(e)
    if events.count > 5000 { events.removeFirst(events.count - 5000) }
  }

  private func log(_ text: String) { emit(["e": "log", "text": text]) }

  private func setState(_ s: String, _ detail: String = "") {
    state = s
    emit(["e": "state", "state": s, "detail": detail])
  }

  // MARK: commands

  @objc public func startHub(_ invoke: Invoke) {
    let args = try? invoke.parseArgs(HubArgs.self)
    queue.async {
      self.stopAll()
      self.hubName = args?.name ?? "CaveCAD"
      self.setState("starting", "hub")
      self.peripheral = CBPeripheralManager(
        delegate: self, queue: self.queue,
        options: [CBPeripheralManagerOptionRestoreIdentifierKey: peripheralRestoreId])
      invoke.resolve(["ok": true])
    }
  }

  @objc public func join(_ invoke: Invoke) {
    queue.async {
      self.stopAll()
      self.joining = true
      self.setState("starting", "client")
      self.central = CBCentralManager(
        delegate: self, queue: self.queue,
        options: [CBCentralManagerOptionRestoreIdentifierKey: centralRestoreId])
      invoke.resolve(["ok": true])
    }
  }

  @objc public func stop(_ invoke: Invoke) {
    queue.async {
      self.stopAll()
      self.setState("idle")
      invoke.resolve(["ok": true])
    }
  }

  @objc public func send(_ invoke: Invoke) {
    guard let args = try? invoke.parseArgs(SendArgs.self) else {
      invoke.reject("expected link and text")
      return
    }
    queue.async {
      let link = args.link ?? ""
      var sent = 0
      if self.peripheral != nil {
        let targets: [CBCentral]? = link.isEmpty ? nil : self.subscribed[link].map { [$0] }
        if !link.isEmpty && targets == nil {
          invoke.reject("no such link")
          return
        }
        let room = (targets ?? Array(self.subscribed.values)).map { $0.maximumUpdateValueLength }.min() ?? 20
        for c in Framer.chunks(args.text, room: room) { self.notifyQueue.append((c, targets)) }
        sent = self.subscribed.count
        self.pumpNotify()
      } else {
        for (id, p) in self.hubs where link.isEmpty || id == link {
          guard self.writeChars[id] != nil else { continue }
          // The ATT MTU less 3: one chunk is one write, never a long (prepared) write.
          let room = p.maximumWriteValueLength(for: .withoutResponse)
          self.writeQueue[id, default: []].append(contentsOf: Framer.chunks(args.text, room: room))
          self.pumpWrite(id)
          sent += 1
        }
      }
      invoke.resolve(["links": sent])
    }
  }

  @objc public func readRssi(_ invoke: Invoke) {
    queue.async {
      for p in self.hubs.values where p.state == .connected { p.readRSSI() }
      invoke.resolve(["ok": true])
    }
  }

  @objc public func poll(_ invoke: Invoke) {
    queue.async {
      let out = self.events
      self.events = []
      invoke.resolve(["state": self.state, "events": out])
    }
  }

  private func stopAll() {
    if let p = peripheral {
      if p.state == .poweredOn {
        p.stopAdvertising()
        p.removeAllServices()
      }
      p.delegate = nil
    }
    peripheral = nil
    notifyChar = nil
    subscribed = [:]
    notifyQueue = []
    joining = false
    if let c = central {
      if c.state == .poweredOn { c.stopScan() }
      for p in hubs.values { c.cancelPeripheralConnection(p) }
      c.delegate = nil
    }
    central = nil
    hubs = [:]
    pending = []
    writeChars = [:]
    writeQueue = [:]
  }

  // MARK: hub (peripheral)

  func peripheralManagerDidUpdateState(_ p: CBPeripheralManager) {
    log("hub bluetooth state \(p.state.rawValue)")
    guard p.state == .poweredOn else {
      setState("off", "bluetooth not on (state \(p.state.rawValue))")
      return
    }
    let notify = CBMutableCharacteristic(type: notifyUUID, properties: [.notify], value: nil, permissions: [.readable])
    let write = CBMutableCharacteristic(
      type: writeUUID, properties: [.write, .writeWithoutResponse], value: nil, permissions: [.writeable])
    let service = CBMutableService(type: serviceUUID, primary: true)
    service.characteristics = [write, notify]
    notifyChar = notify
    p.removeAllServices()
    p.add(service)
  }

  func peripheralManager(_ p: CBPeripheralManager, willRestoreState dict: [String: Any]) {
    log("hub restored by iOS")
  }

  func peripheralManager(_ p: CBPeripheralManager, didAdd service: CBService, error: Error?) {
    if let error = error {
      setState("error", "add service: \(error.localizedDescription)")
      return
    }
    p.startAdvertising([
      CBAdvertisementDataServiceUUIDsKey: [serviceUUID],
      CBAdvertisementDataLocalNameKey: hubName,
    ])
  }

  func peripheralManagerDidStartAdvertising(_ p: CBPeripheralManager, error: Error?) {
    if let error = error {
      setState("error", "advertise: \(error.localizedDescription)")
    } else {
      setState("advertising", hubName)
    }
  }

  func peripheralManager(_ p: CBPeripheralManager, central c: CBCentral, didSubscribeTo ch: CBCharacteristic) {
    let id = c.identifier.uuidString
    subscribed[id] = c
    p.setDesiredConnectionLatency(.low, for: c)
    emit(["e": "up", "link": id, "role": "hub", "mtu": c.maximumUpdateValueLength])
    setState("linked", "\(subscribed.count) client(s)")
  }

  func peripheralManager(_ p: CBPeripheralManager, central c: CBCentral, didUnsubscribeFrom ch: CBCharacteristic) {
    let id = c.identifier.uuidString
    subscribed[id] = nil
    framer.drop(id)
    emit(["e": "down", "link": id, "reason": "unsubscribed"])
    setState(subscribed.isEmpty ? "advertising" : "linked", "\(subscribed.count) client(s)")
  }

  func peripheralManager(_ p: CBPeripheralManager, didReceiveWrite requests: [CBATTRequest]) {
    for r in requests {
      let id = r.central.identifier.uuidString
      if subscribed[id] == nil {
        // A write before the subscribe (or after iOS restored us): the link is real, count it.
        subscribed[id] = r.central
        emit(["e": "up", "link": id, "role": "hub", "mtu": r.central.maximumUpdateValueLength])
      }
      if let v = r.value, let text = framer.take(id, v) {
        emit(["e": "msg", "link": id, "text": text])
      }
    }
    if let first = requests.first { p.respond(to: first, withResult: .success) }
  }

  func peripheralManagerIsReady(toUpdateSubscribers p: CBPeripheralManager) { pumpNotify() }

  private func pumpNotify() {
    guard let p = peripheral, let ch = notifyChar else { return }
    while let next = notifyQueue.first {
      let (chunk, targets) = next
      if !p.updateValue(chunk, for: ch, onSubscribedCentrals: targets) { return }  // full: wait for IsReady
      notifyQueue.removeFirst()
    }
  }

  // MARK: client (central)

  func centralManagerDidUpdateState(_ c: CBCentralManager) {
    log("client bluetooth state \(c.state.rawValue)")
    guard c.state == .poweredOn else {
      setState("off", "bluetooth not on (state \(c.state.rawValue))")
      return
    }
    if joining && hubs.isEmpty { scan() }
  }

  func centralManager(_ c: CBCentralManager, willRestoreState dict: [String: Any]) {
    log("client restored by iOS")
    for p in (dict[CBCentralManagerRestoredStatePeripheralsKey] as? [CBPeripheral]) ?? [] {
      p.delegate = self
      hubs[p.identifier.uuidString] = p
    }
  }

  private func scan() {
    guard let c = central, c.state == .poweredOn else { return }
    // Filtered by the service: the only way iOS finds a hub that is an iPhone in the background.
    c.scanForPeripherals(withServices: [serviceUUID], options: nil)
    setState("scanning")
  }

  func centralManager(
    _ c: CBCentralManager, didDiscover p: CBPeripheral, advertisementData: [String: Any], rssi: NSNumber
  ) {
    let id = p.identifier.uuidString
    guard hubs[id] == nil else { return }
    let name = (advertisementData[CBAdvertisementDataLocalNameKey] as? String) ?? p.name ?? "?"
    log("found hub \(name)")
    emit(["e": "found", "link": id, "rssi": rssi.intValue])
    c.stopScan()
    hubs[id] = p
    p.delegate = self
    emit(["e": "rssi", "link": id, "rssi": rssi.intValue])
    setState("connecting", name)
    pending.insert(id)
    c.connect(p, options: nil)
    queue.asyncAfter(deadline: .now() + connectTimeout) { [weak self] in
      guard let self, self.pending.contains(id), let p = self.hubs[id] else { return }
      self.central?.cancelPeripheralConnection(p)
      self.lost(p, "no link after \(Int(self.connectTimeout)) s: gave up, scanning again")
    }
  }

  func centralManager(_ c: CBCentralManager, didConnect p: CBPeripheral) {
    log("connected, discovering")
    p.discoverServices([serviceUUID])
  }

  func centralManager(_ c: CBCentralManager, didFailToConnect p: CBPeripheral, error: Error?) {
    lost(p, "connect failed: \(error?.localizedDescription ?? "?")")
  }

  func centralManager(_ c: CBCentralManager, didDisconnectPeripheral p: CBPeripheral, error: Error?) {
    lost(p, error?.localizedDescription ?? "disconnected")
  }

  private func lost(_ p: CBPeripheral, _ why: String) {
    let id = p.identifier.uuidString
    guard hubs[id] != nil else { return }  // already handled (a timed-out connect's late disconnect)
    pending.remove(id)
    let wasUp = writeChars[id] != nil
    hubs[id] = nil
    writeChars[id] = nil
    writeQueue[id] = nil
    framer.drop(id)
    if wasUp { emit(["e": "down", "link": id, "reason": why]) } else { log("lost \(id): \(why)") }
    if joining { scan() }
  }

  func peripheral(_ p: CBPeripheral, didDiscoverServices error: Error?) {
    guard let s = p.services?.first(where: { $0.uuid == serviceUUID }) else {
      log("no peer service: \(error?.localizedDescription ?? "")")
      central?.cancelPeripheralConnection(p)
      return
    }
    p.discoverCharacteristics([writeUUID, notifyUUID], for: s)
  }

  func peripheral(_ p: CBPeripheral, didDiscoverCharacteristicsFor s: CBService, error: Error?) {
    let id = p.identifier.uuidString
    for ch in s.characteristics ?? [] {
      if ch.uuid == writeUUID { writeChars[id] = ch }
      if ch.uuid == notifyUUID { p.setNotifyValue(true, for: ch) }
    }
  }

  func peripheral(_ p: CBPeripheral, didUpdateNotificationStateFor ch: CBCharacteristic, error: Error?) {
    let id = p.identifier.uuidString
    if let error = error {
      log("subscribe failed: \(error.localizedDescription)")
      central?.cancelPeripheralConnection(p)
      return
    }
    guard ch.isNotifying else { return }
    pending.remove(id)
    emit(["e": "up", "link": id, "role": "client", "mtu": p.maximumWriteValueLength(for: .withoutResponse)])
    setState("linked", p.name ?? id)
    p.readRSSI()
  }

  func peripheral(_ p: CBPeripheral, didUpdateValueFor ch: CBCharacteristic, error: Error?) {
    let id = p.identifier.uuidString
    guard ch.uuid == notifyUUID, let v = ch.value else { return }
    if let text = framer.take(id, v) { emit(["e": "msg", "link": id, "text": text]) }
  }

  func peripheral(_ p: CBPeripheral, didReadRSSI rssi: NSNumber, error: Error?) {
    if error == nil { emit(["e": "rssi", "link": p.identifier.uuidString, "rssi": rssi.intValue]) }
  }

  func peripheral(_ p: CBPeripheral, didWriteValueFor ch: CBCharacteristic, error: Error?) {
    if let error = error { log("write failed: \(error.localizedDescription)") }
  }

  /// CoreBluetooth's own flow control for writes without response: room again in its queue.
  func peripheralIsReady(toSendWriteWithoutResponse p: CBPeripheral) {
    pumpWrite(p.identifier.uuidString)
  }

  /// Writes without response while CoreBluetooth has room (much faster than one round trip per chunk); it calls
  /// peripheralIsReady when it has room again.
  private func pumpWrite(_ id: String) {
    guard let p = hubs[id], let ch = writeChars[id] else { return }
    while var q = writeQueue[id], !q.isEmpty, p.canSendWriteWithoutResponse {
      let chunk = q.removeFirst()
      writeQueue[id] = q
      p.writeValue(chunk, for: ch, type: .withoutResponse)
    }
  }
}

@_cdecl("init_plugin_peer_link")
func initPlugin() -> Plugin {
  return PeerLinkPlugin()
}
