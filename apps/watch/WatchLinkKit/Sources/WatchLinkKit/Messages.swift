// The watch link's messages (docs/WATCH-LINK.md) as Swift types, for the CaveCAD watch app.

import Foundation

public let watchLinkVersion = 1

public enum WatchLinkError: Error, Equatable {
  case version
  case badMessage
}

public enum ShotKind: String, Codable, Sendable { case leg, splay, refused }

public struct Shot: Codable, Equatable, Sendable {
  public var distance: Double
  public var azimuth: Double
  public var inclination: Double
  public var kind: ShotKind
  public var text: String
}

public struct Standing: Codable, Equatable, Sendable {
  public var id: String?
  public var label: String
}

public struct Walls: Codable, Equatable, Sendable {
  public var left: Double?
  public var right: Double?
  public var up: Double?
  public var down: Double?
}

public struct Held: Codable, Equatable, Sendable {
  public var count: Int
  public var text: String
}

public struct X1: Codable, Equatable, Sendable {
  public var linked: Bool
  public var battery: Double?
}

public struct Status: Codable, Equatable, Sendable {
  public var v: Int
  public var type: String
  public var seq: Int
  public var from: String
  public var to: String
  public var standing: Standing?
  public var waiting: Int
  public var last: Shot?
  public var splaysHere: Int
  public var walls: Walls?
  public var missing: [String]
  public var instruction: String
  public var message: String
  public var held: Held?
  public var x1: X1
  public var phoneBattery: Double?
  public var shotsTrip: Int?
  public var uploadsWaiting: Int?
  public var laser: Bool?
  public var units: String
}

public enum EventKind: String, Codable, Sendable { case splay, group, leg, refused, link_lost }

public struct Event: Codable, Equatable, Sendable {
  public var v: Int
  public var type: String
  public var seq: Int
  public var kind: EventKind
  public var n: Int?
}

public enum CommandName: String, Codable, Sendable {
  case undo, next_station, accept, discard, laser_on, laser_off, fire, photo
}

public struct Command: Codable, Equatable, Sendable {
  public var v: Int = watchLinkVersion
  public var type: String = "cmd"
  public var id: String
  public var name: CommandName
  public init(id: String = UUID().uuidString, name: CommandName) {
    self.id = id
    self.name = name
  }
}

public struct Reply: Codable, Equatable, Sendable {
  public var v: Int
  public var type: String
  public var id: String
  public var ok: Bool
  public var error: String?
}

public struct Note: Codable, Equatable, Sendable {
  public var v: Int = watchLinkVersion
  public var type: String = "note"
  public var id: String
  public var station: String
  public var text: String
  public var spokenAt: String
  public init(id: String = UUID().uuidString, station: String, text: String, spokenAt: String) {
    self.id = id
    self.station = station
    self.text = text
    self.spokenAt = spokenAt
  }
}

public struct Baro: Codable, Equatable, Sendable {
  public var v: Int = watchLinkVersion
  public var type: String = "baro"
  public var station: String
  public var metres: Double
  public init(station: String, metres: Double) {
    self.station = station
    self.metres = metres
  }
}

/** Any message, told apart by `type`. */
public enum Message: Equatable, Sendable {
  case status(Status), event(Event), reply(Reply), cmd(Command), note(Note), baro(Baro)

  /// The message as the JSON string that travels under the key `json`.
  public func json() throws -> String {
    let e = JSONEncoder()
    let d: Data
    switch self {
    case .status(let m): d = try e.encode(m)
    case .event(let m): d = try e.encode(m)
    case .reply(let m): d = try e.encode(m)
    case .cmd(let m): d = try e.encode(m)
    case .note(let m): d = try e.encode(m)
    case .baro(let m): d = try e.encode(m)
    }
    return String(decoding: d, as: UTF8.self)
  }
}

private struct Head: Decodable {
  let v: Int
  let type: String
}

/// Decodes one message; throws `.version` for another contract version, `.badMessage` for anything else wrong.
public func decodeAny(_ text: String) throws -> Message {
  let data = Data(text.utf8)
  let dec = JSONDecoder()
  guard let head = try? dec.decode(Head.self, from: data) else { throw WatchLinkError.badMessage }
  guard head.v == watchLinkVersion else { throw WatchLinkError.version }
  do {
    switch head.type {
    case "status": return .status(try dec.decode(Status.self, from: data))
    case "event": return .event(try dec.decode(Event.self, from: data))
    case "reply": return .reply(try dec.decode(Reply.self, from: data))
    case "cmd": return .cmd(try dec.decode(Command.self, from: data))
    case "note": return .note(try dec.decode(Note.self, from: data))
    case "baro": return .baro(try dec.decode(Baro.self, from: data))
    default: throw WatchLinkError.badMessage
    }
  } catch let e as WatchLinkError {
    throw e
  } catch {
    throw WatchLinkError.badMessage
  }
}

/// A length for the watch: metres in, the View tab's units out, up to two decimals ("12.44 m", "3.9 ft"); "—" for none.
public func formatLength(_ metres: Double?, units: String) -> String {
  guard let m = metres, m.isFinite else { return "—" }
  let imperial = units == "imperial"
  let v = imperial ? m / 0.3048 : m
  let digits = imperial ? 1 : 2
  var s = String(format: "%.\(digits)f", v)
  while s.contains(".") && (s.hasSuffix("0") || s.hasSuffix(".")) { s.removeLast() }
  if s == "-0" { s = "0" }
  return "\(s) \(imperial ? "ft" : "m")"
}
