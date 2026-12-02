import SwiftUI
import WatchLinkKit

/// The three pages, moved between with the Digital Crown.
struct Pages: View {
  @Environment(PhoneLink.self) private var link

  var body: some View {
    if link.versionMismatch {
      Banner(text: "Update CaveCAD on phone or watch")
    } else if let s = link.status {
      TabView {
        ShotPage(s: s)
        StationPage(s: s)
        StatusPage(s: s)
      }
      .tabViewStyle(.verticalPage)
    } else {
      Banner(text: link.reachable ? "Start a survey on your phone" : "Open CaveCAD on your phone")
    }
  }
}

struct Banner: View {
  let text: String
  var body: some View {
    Text(text).font(.title3).multilineTextAlignment(.center).padding()
  }
}

/// A big glove-sized button that greys out when the phone is out of reach.
struct BigButton: View {
  @Environment(PhoneLink.self) private var link
  let title: String
  let tint: Color
  let name: CommandName

  var body: some View {
    Button(title) { link.send(name) }
      .font(.headline)
      .frame(maxWidth: .infinity, minHeight: 44)
      .tint(tint)
      .disabled(!link.reachable)
  }
}

struct Reachability: View {
  @Environment(PhoneLink.self) private var link
  var body: some View {
    if !link.reachable {
      Text("Open CaveCAD on your phone").font(.caption2).foregroundStyle(.orange)
    } else if !link.notice.isEmpty {
      Text(link.notice).font(.caption2).foregroundStyle(.orange)
    }
  }
}

struct ShotPage: View {
  let s: Status

  var body: some View {
    VStack(alignment: .leading, spacing: 4) {
      Text(heading).font(.caption).foregroundStyle(.secondary)
      if let l = s.last {
        Text(formatLength(l.distance, units: s.units)).font(.system(size: 30, weight: .semibold, design: .rounded))
        Text(String(format: "%.1f°   %+.1f°", l.azimuth, l.inclination)).font(.body)
        Text(l.text).font(.caption).foregroundStyle(l.kind == .leg ? .green : l.kind == .refused ? .orange : .primary)
      } else {
        Text("No shot yet").font(.title3)
      }
      HStack(spacing: 6) {
        ForEach(0..<3, id: \.self) { i in
          Circle().fill(i < s.waiting ? Color.green : Color.clear)
            .overlay(Circle().stroke(Color.gray, lineWidth: 1.5)).frame(width: 12, height: 12)
        }
      }
      Spacer(minLength: 0)
      if let h = s.held {
        Text(h.text).font(.caption2)
        HStack {
          BigButton(title: "Accept", tint: .green, name: .accept)
          BigButton(title: "Discard", tint: .red, name: .discard)
        }
      } else {
        BigButton(title: "Undo", tint: .gray, name: .undo)
      }
      Reachability()
    }
  }

  private var heading: String {
    if s.waiting > 0 { return "\(s.waiting) of 3 frontsights agree" }
    switch s.last?.kind {
    case .leg: return "Leg made"
    case .splay: return "Splay \(s.splaysHere) at \(s.standing?.label ?? "")"
    case .refused: return "Not written"
    case nil: return "Shot"
    }
  }
}

struct StationPage: View {
  let s: Status

  var body: some View {
    VStack(alignment: .leading, spacing: 4) {
      Text("At \(s.standing?.label ?? "—") · \(s.splaysHere) splays").font(.caption).foregroundStyle(.secondary)
      Text("\(s.from) → \(s.to)").font(.system(size: 26, weight: .semibold, design: .rounded))
      if let w = s.walls {
        Grid(alignment: .leading, horizontalSpacing: 12, verticalSpacing: 2) {
          GridRow { wall("L", w.left); wall("R", w.right) }
          GridRow { wall("U", w.up); wall("D", w.down) }
        }
        if !s.missing.isEmpty {
          Text("No \(s.missing.map { $0.capitalized }.joined(separator: ", ")) yet").font(.caption2).foregroundStyle(.orange)
        }
      }
      Text(s.instruction).font(.caption2).foregroundStyle(.secondary).lineLimit(2)
      Spacer(minLength: 0)
      BigButton(title: "Next station", tint: .gray, name: .next_station)
      Reachability()
    }
  }

  private func wall(_ k: String, _ v: Double?) -> some View {
    Text("\(k) \(v.map { formatLength($0, units: s.units) } ?? "—")").foregroundStyle(v == nil ? .orange : .primary)
  }
}

struct StatusPage: View {
  let s: Status

  var body: some View {
    VStack(alignment: .leading, spacing: 4) {
      Text("Status").font(.caption).foregroundStyle(.secondary)
      row("X1", s.x1.linked ? "linked" : "not linked", s.x1.linked ? .green : .orange)
      row("Phone", s.phoneBattery.map { "\(Int($0 * 100))%" } ?? "—", .primary)
      row("Shots", s.shotsTrip.map(String.init) ?? "—", .primary)
      row("Upload", s.uploadsWaiting.map { "\($0) waiting" } ?? "—", .primary)
      Spacer(minLength: 0)
    }
  }

  private func row(_ k: String, _ v: String, _ c: Color) -> some View {
    HStack { Text(k); Spacer(); Text(v).foregroundStyle(c) }
  }
}
