// apps/ios/CaveCAD/BleCapability.swift
import CoreBluetooth

/// The `ble` capability: scanning, picking, connecting, discovering, subscribing, reading and writing through
/// CoreBluetooth, as docs/NATIVE-BRIDGE.md describes. Passes bytes through; never interprets them.
///
/// The central manager runs on the main queue, so its delegate callbacks arrive on the main actor; the
/// `@preconcurrency` conformances let the main-actor methods serve the (unannotated) CoreBluetooth protocols.
@MainActor
final class BleCapability: NSObject, BridgeCapability, @preconcurrency CBCentralManagerDelegate, @preconcurrency CBPeripheralDelegate {
    let namespace = "ble"
    private let picker: BlePicker
    /// Created on the first `pick`, so the Bluetooth permission prompt appears when the person asks for an instrument.
    private var central: CBCentralManager?
    private weak var bridge: Bridge?
    private var request: (prefixes: [String], services: [String], any: Bool)?
    private var pickCall: Call?
    private var found: [UUID: CBPeripheral] = [:]
    private var peripherals: [String: CBPeripheral] = [:]   // by deviceId, once picked
    private var closing: [UUID: CBPeripheral] = [:]         // kept alive until the disconnect is confirmed
    private var connectCall: [UUID: Call] = [:]
    private var discoveryLeft: [UUID: Int] = [:]
    private var subscribeCall: [String: Call] = [:]         // "\(deviceId)/\(service)/\(char)"
    private var readCall: [String: Call] = [:]
    private var writeCall: [String: Call] = [:]

    init(picker: BlePicker) {
        self.picker = picker
        super.init()
    }

    private func manager() -> CBCentralManager {
        if let central { return central }
        let c = CBCentralManager(delegate: self, queue: nil)
        central = c
        return c
    }

    // MARK: bridge

    func handle(_ call: Call, bridge: Bridge) {
        self.bridge = bridge
        switch call.type {
        case "pick": pick(call)
        case "connect": connect(call)
        case "subscribe": withChar(call) { p, c in self.subscribeCall[self.key(p, c)] = call; p.setNotifyValue(true, for: c) }
        case "read": withChar(call) { p, c in self.readCall[self.key(p, c)] = call; p.readValue(for: c) }
        case "write": write(call)
        case "disconnect": disconnect(call)
        default: call.fail("unknown-message")
        }
    }

    private func key(_ p: CBPeripheral, _ c: CBCharacteristic) -> String {
        "\(p.identifier.uuidString)/\(BleUuid.normalize(c.service?.uuid.uuidString ?? ""))/\(BleUuid.normalize(c.uuid.uuidString))"
    }

    // MARK: pick

    private func pick(_ call: Call) {
        let central = manager()
        if let word = Self.failure(for: central.state) { return call.fail(word) }
        pickCall?.succeed(NSNull()) // a second pick replaces the first
        pickCall = call
        request = (call.data["namePrefixes"] as? [String] ?? [],
                   call.data["filterServices"] as? [String] ?? [],
                   call.data["anyDevice"] as? Bool ?? false)
        found = [:]; picker.found = []
        picker.onChoose = { [weak self] id in self?.finishPick(id) }
        picker.presenting = true
        startScan()
    }

    /// The error word for a radio that cannot scan, or nil when it can (or may yet: `unknown`/`resetting`).
    private static func failure(for state: CBManagerState) -> String? {
        switch state {
        case .unauthorized: return "permission"
        case .poweredOff: return "bluetooth-off"
        case .unsupported: return "unsupported"
        default: return nil
        }
    }

    private func startScan() {
        guard let central, central.state == .poweredOn else { return }
        central.scanForPeripherals(withServices: nil, options: [CBCentralManagerScanOptionAllowDuplicatesKey: false])
    }

    private func finishPick(_ id: UUID?) {
        central?.stopScan()
        guard let call = pickCall else { return }
        pickCall = nil
        request = nil
        guard let id, let p = found[id] else { return call.succeed(NSNull()) }
        peripherals[id.uuidString] = p
        p.delegate = self
        call.succeed(["deviceId": id.uuidString, "name": p.name ?? ""])
    }

    func centralManagerDidUpdateState(_ c: CBCentralManager) {
        onState(c.state)
    }

    private func onState(_ state: CBManagerState) {
        guard pickCall != nil else { return }
        if let word = Self.failure(for: state) {
            // The radio went away (or was refused) while the sheet was up: close it and say why.
            let call = pickCall
            pickCall = nil; request = nil; picker.onChoose = nil; picker.presenting = false
            call?.fail(word)
        } else { startScan() }
    }

    func centralManager(_ c: CBCentralManager, didDiscover p: CBPeripheral, advertisementData: [String: Any], rssi RSSI: NSNumber) {
        onDiscover(p, advertisementData, RSSI.intValue)
    }

    private func onDiscover(_ p: CBPeripheral, _ ad: [String: Any], _ rssi: Int) {
        guard let req = request, pickCall != nil else { return }
        let name = (ad[CBAdvertisementDataLocalNameKey] as? String) ?? p.name ?? ""
        let advertised = ((ad[CBAdvertisementDataServiceUUIDsKey] as? [CBUUID]) ?? []).map(\.uuidString)
        guard BleMatch.matches(name: name, advertised: advertised, prefixes: req.prefixes, services: req.services, any: req.any) else { return }
        found[p.identifier] = p
        let entry = Found(id: p.identifier, name: name, rssi: rssi)
        if let i = picker.found.firstIndex(where: { $0.id == entry.id }) { picker.found[i] = entry } else { picker.found.append(entry) }
    }

    // MARK: connect and discover

    private func connect(_ call: Call) {
        guard let id = call.data["deviceId"] as? String, let p = peripherals[id], let central else { return call.fail("no-device") }
        p.delegate = self
        connectCall[p.identifier]?.fail("connect-failed") // a repeated connect replaces the first
        connectCall[p.identifier] = call
        central.connect(p)
    }

    func centralManager(_ c: CBCentralManager, didConnect p: CBPeripheral) {
        p.discoverServices(nil)
    }

    func centralManager(_ c: CBCentralManager, didFailToConnect p: CBPeripheral, error: Error?) {
        abandon(p, "connect-failed")
    }

    func centralManager(_ c: CBCentralManager, didDisconnectPeripheral p: CBPeripheral, error: Error?) {
        closing.removeValue(forKey: p.identifier)
        abandon(p, "disconnected")
        bridge?.emit("ble", "disconnected", ["deviceId": p.identifier.uuidString])
    }

    /// Answers every call still waiting on this peripheral with `word`, and forgets its discovery progress.
    private func abandon(_ p: CBPeripheral, _ word: String) {
        discoveryLeft.removeValue(forKey: p.identifier)
        connectCall.removeValue(forKey: p.identifier)?.fail(word)
        let prefix = p.identifier.uuidString + "/"
        for k in subscribeCall.keys where k.hasPrefix(prefix) { subscribeCall.removeValue(forKey: k)?.fail(word) }
        for k in readCall.keys where k.hasPrefix(prefix) { readCall.removeValue(forKey: k)?.fail(word) }
        for k in writeCall.keys where k.hasPrefix(prefix) { writeCall.removeValue(forKey: k)?.fail(word) }
    }

    private func disconnect(_ call: Call) {
        if let id = call.data["deviceId"] as? String, let p = peripherals.removeValue(forKey: id) {
            closing[p.identifier] = p
            central?.cancelPeripheralConnection(p)
        }
        call.succeed()
    }

    func peripheral(_ p: CBPeripheral, didDiscoverServices error: Error?) {
        if error != nil { return abandonAndDrop(p, "connect-failed") }
        let services = p.services ?? []
        discoveryLeft[p.identifier] = services.count
        if services.isEmpty { finishConnect(p) }
        for s in services { p.discoverCharacteristics(nil, for: s) }
    }

    func peripheral(_ p: CBPeripheral, didDiscoverCharacteristicsFor s: CBService, error: Error?) {
        if error != nil { return abandonAndDrop(p, "connect-failed") }
        guard discoveryLeft[p.identifier] != nil else { return }
        discoveryLeft[p.identifier, default: 1] -= 1
        if discoveryLeft[p.identifier] == 0 { finishConnect(p) }
    }

    /// Discovery failed: answer the connect and drop the link so the person can retry from scratch.
    private func abandonAndDrop(_ p: CBPeripheral, _ word: String) {
        abandon(p, word)
        central?.cancelPeripheralConnection(p)
    }

    private func props(_ c: CBCharacteristic) -> [String] {
        var out: [String] = []
        if c.properties.contains(.read) { out.append("read") }
        if c.properties.contains(.write) { out.append("write") }
        if c.properties.contains(.writeWithoutResponse) { out.append("writeNoResponse") }
        if c.properties.contains(.notify) { out.append("notify") }
        if c.properties.contains(.indicate) { out.append("indicate") }
        return out
    }

    private func finishConnect(_ p: CBPeripheral) {
        discoveryLeft.removeValue(forKey: p.identifier)
        let tree: [[String: Any]] = (p.services ?? []).map { s in
            ["uuid": BleUuid.normalize(s.uuid.uuidString), "chars": (s.characteristics ?? []).map { ["uuid": BleUuid.normalize($0.uuid.uuidString), "props": props($0)] as [String: Any] }]
        }
        connectCall.removeValue(forKey: p.identifier)?.succeed(["deviceId": p.identifier.uuidString, "services": tree])
    }

    // MARK: characteristics

    private func withChar(_ call: Call, _ body: (CBPeripheral, CBCharacteristic) -> Void) {
        guard let id = call.data["deviceId"] as? String, let p = peripherals[id],
              let sUuid = call.data["service"] as? String, let cUuid = call.data["char"] as? String,
              let c = p.services?.first(where: { BleUuid.normalize($0.uuid.uuidString) == BleUuid.normalize(sUuid) })?.characteristics?.first(where: { BleUuid.normalize($0.uuid.uuidString) == BleUuid.normalize(cUuid) })
        else { return call.fail("no-characteristic") }
        body(p, c)
    }

    private func write(_ call: Call) {
        withChar(call) { p, c in
            let data = BleUuid.data(hex: call.data["hex"] as? String ?? "")
            // Without response only if the characteristic can; otherwise fall back to with response (the core asks for "without" by default).
            if (call.data["response"] as? Bool ?? false) || !c.properties.contains(.writeWithoutResponse) {
                writeCall[key(p, c)] = call
                p.writeValue(data, for: c, type: .withResponse)
            } else {
                p.writeValue(data, for: c, type: .withoutResponse)
                call.succeed()
            }
        }
    }

    func peripheral(_ p: CBPeripheral, didUpdateNotificationStateFor c: CBCharacteristic, error: Error?) {
        let call = subscribeCall.removeValue(forKey: key(p, c))
        if error != nil { call?.fail("subscribe-failed") } else { call?.succeed() }
    }

    func peripheral(_ p: CBPeripheral, didUpdateValueFor c: CBCharacteristic, error: Error?) {
        let k = key(p, c)
        if error != nil { return readCall.removeValue(forKey: k)?.fail("read-failed") ?? () }
        guard let data = c.value else { return }
        if let call = readCall.removeValue(forKey: k) { return call.succeed(["hex": BleUuid.hex(data)]) }
        bridge?.emit("ble", "value", ["deviceId": p.identifier.uuidString, "service": BleUuid.normalize(c.service?.uuid.uuidString ?? ""), "char": BleUuid.normalize(c.uuid.uuidString), "hex": BleUuid.hex(data)])
    }

    func peripheral(_ p: CBPeripheral, didWriteValueFor c: CBCharacteristic, error: Error?) {
        let call = writeCall.removeValue(forKey: key(p, c))
        if error != nil { call?.fail("write-failed") } else { call?.succeed() }
    }
}
