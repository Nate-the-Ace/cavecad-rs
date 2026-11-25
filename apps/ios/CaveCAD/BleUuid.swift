// apps/ios/CaveCAD/BleUuid.swift
import Foundation

/// The bridge's wire forms: lowercase 128-bit UUIDs and lowercase hex bytes (docs/NATIVE-BRIDGE.md).
enum BleUuid {
    static func normalize(_ s: String) -> String {
        let u = s.lowercased()
        switch u.count {
        case 4: return "0000\(u)-0000-1000-8000-00805f9b34fb"
        case 8: return "\(u)-0000-1000-8000-00805f9b34fb"
        default: return u
        }
    }
    static func hex(_ d: Data) -> String { d.map { String(format: "%02x", $0) }.joined() }
    static func data(hex: String) -> Data {
        var out = Data(); var i = hex.startIndex
        while i < hex.endIndex, let j = hex.index(i, offsetBy: 2, limitedBy: hex.endIndex), let b = UInt8(hex[i..<j], radix: 16) { out.append(b); i = j }
        return out
    }
}

/// Whether an advertisement is one the page asked for: its name starts with a prefix, it advertises a wanted
/// service, or any device will do. Pure so it can be tested without a radio.
enum BleMatch {
    static func matches(name: String, advertised: [String], prefixes: [String], services: [String], any: Bool) -> Bool {
        if any { return true }
        if prefixes.contains(where: { !$0.isEmpty && name.hasPrefix($0) }) { return true }
        let wanted = Set(services.map(BleUuid.normalize))
        return advertised.contains { wanted.contains(BleUuid.normalize($0)) }
    }
}
