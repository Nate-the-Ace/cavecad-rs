# Peer link spike (tauri-plugin-peer-link)

SPIKE, 2026-12-23. Throwaway code to learn on real phones, in a cave, whether two to four phones can share a trip's
ops over Bluetooth LE with no network, iPhone to Android. Not the shipped design and not shipped UI. Design context:
`docs/superpowers/specs/2026-12-23-phone-cave-mode-design.md`, "The phone-to-phone link".

## What is here

| Part | Where |
| --- | --- |
| Rust handle (`PeerLink`: start_hub, join, stop, send, read_rssi, poll) | `src/lib.rs` |
| iPhone/iPad: hub = `CBPeripheralManager`, client = its own `CBCentralManager` | `ios/Sources/PeerLinkPlugin.swift` |
| Android: hub = `BluetoothGattServer` + LE advertiser, client = scanner + `connectGatt` | `android/src/main/java/PeerLinkPlugin.kt` |
| The page's door (one `peer` command) | `src-tauri/src/peer.rs`, `apps/web/src/lib/desktop.ts` `peerLink` |
| Op exchange (pure, tested) | `apps/web/src/lib/peer-spike/exchange.ts`, `apps/web/tests/peerspike.check.ts` |
| Test screen | `apps/web/src/lib/peer-spike/PeerSpike.svelte` (mounted instead of the app when `VITE_PEER_SPIKE=1`) |

The link: one service `7a1c0001-5e3b-4c8e-9f2a-ca7e00c0ffee`, a write characteristic `…0002` (client to hub, write
with response) and a notify characteristic `…0003` (hub to client). Messages are UTF-8 JSON cut to the link's MTU
(first byte 1 on a message's last chunk). Plain GATT only: no L2CAP channel yet (add it if GATT proves too slow; ops
are small). The instruments' Bluetooth (btleplug, `src/ble.rs`) is untouched; the plugin keeps its own managers.

The exchange: on link up each side sends `have` (its test cave id and the content hash of every op it holds); the
other answers with the ops missing from the list. After that, sync is manual (live push on hold, 2026-12-23): ops
made on a phone wait until the instruments phone, as hub, taps **Sync**, which swaps what each linked phone lacks both
ways; ops the hub receives are passed on to its other clients in the same round (hashes stop loops). The **live**
switch brings back push-as-made for comparison. A client whose cave is not the hub's takes the
hub's cave once (the test caves are throwaway). Pings every 2 s carry the client's RSSI reading to the hub.

## Build and install

The usual install scripts, with the spike screen switched on (the env var reaches the web build):

    VITE_PEER_SPIKE=1 tools/android-install.sh [adb-serial]
    VITE_PEER_SPIKE=1 tools/ipad-install.sh <apple-team-id> <iphone-udid>    # xcrun devicectl list devices

Without `VITE_PEER_SPIKE=1` the app is the normal app (the plugin is in it, idle). The spike adds the iOS background
modes `bluetooth-central` and `bluetooth-peripheral` (`Info.ios.plist`) and Android's `BLUETOOTH_ADVERTISE`
permission (this plugin's manifest): decide before merging whether they stay.

## The test screen

- **Hub** advertises (iPhone shows `CaveCAD <tag>`); **Join** scans, connects to the first hub found and keeps
  reconnecting; **Stop** closes everything. **saver**: low-power advertising and scanning on Android while phones are
  apart (iOS keeps its own duty cycle; tick it before Hub or Join). On Android the first tap may ask for Bluetooth
  permission: allow, tap again.
- Status: link state, shots in the test cave, this phone's stations, ops held.
- Table, one row per link: peer id, role, RSSI (client's own reading), peer RSSI (from its pings), ops sent/received,
  seconds since the last message. `…` after the id: not caught up yet.
- **Same**: the peer's last ping (every 2 s) carried the same op count and digest (a hash of the sorted op hashes)
  as this phone holds. When every link says yes the screen shows "Every phone has everything" with the seconds since
  the first phone of this gathering was found or linked (logged too): the sync stop's tick.
- Meetings: "Last synced with <tag> N min ago" per phone, and each meeting's catch-up: ops and kB in and out, seconds
  from link up to done, and on a client seconds from discovery (scan found the hub) to done. Kept across restarts.
- **Op** makes one dummy op (a notebook shot `<tag>n` to `<tag>n+1`); **Auto ops** makes one every N seconds;
  **Many** makes the number beside it at once (the work of a phone apart for an hour).
- **Copy log** / **Share log**: the whole log as text (Share sends a .txt to Files, Mail, Messages…). The log has every
  discovery, link up and down, each meeting's numbers, a line per link every 10 s (RSSI both ways, silence, counts) and
  battery every 5 min where the WebView can read it (Android yes; iPhone no: note it from Settings > Battery).
- **X1** connects the Cavway X1 through the app's instrument Bluetooth beside the peer link and counts its frames.
- **New cave** starts a fresh test cave on this phone (the hub's is taken by clients when they connect).

Converged = every phone shows the same Shots count, and each phone's "my stations" grows on the others.

## On a desk first

1. Phone A: Hub. Phone B: Join. Both show `linked` within a few seconds and B's cave id becomes A's (the entrance
   sync: B's meeting line shows the whole cave's size and seconds).
2. Op on each phone: the other's Shots count goes up within a second.
3. Stop on B. On both, Many 300. Join on B: read the meeting line on each (ops, kB, seconds from discovery to done).
4. Swap: B hub, A joins. Then an iPhone hub with an Android client, and the reverse.

## Field tests (priority order, 2026-12-23)

Phones are apart most of the trip; they sync fully at the entrance and whenever the instruments phone (Hub) taps
**Sync** with others linked, so they get new stations and LRUDs; at planned sync stops all phones are brought together
and the instruments phone syncs until every phone has everything. Leave **live** off unless a test says otherwise. Write down for each
test: date, phones (model, OS), which is hub, saver on or off, and Share the log from every phone afterwards.

1. **Catch-up when phones meet**: phones apart 30–90 minutes, each making ops (Auto ops every 10–30 s, or Many 200–500
   before meeting). Bring them together: note seconds from discovery to done and kB each way (the meeting line), then
   make more ops on the client and tap **Sync** on the hub: note that round's meeting line.
   Repeat with saver on: how much slower is discovery?
2. **Entrance sync of a whole cave**: New cave on the hub, Many 2000–5000 (a few MB), then a phone with another cave
   joins. Seconds and kB for the cave (its meeting line). Is it tolerable, or should the entrance use an Android
   hotspot that the iPhone joins (not built: decide from this number)?
3. **Sync stop with 3–4 phones**: one phone Hub (the primary), the others Join, each having made ops apart (Many).
   Time from tapping **Sync** on the hub to "Every phone has everything" on the hub (and on each client). Note whether hub and spoke is enough (clients converge through the hub's relay) or clients lag.
4. **Discovery cost while apart**: hub and client out of range of each other for 6 hours with saver on, screens off.
   Battery at start and end on both; then bring them together and time discovery.
5. **Range**: hub at a station, client walks down a straight passage, then round one and two bends, in hand and in a
   pocket. Note where the link drops (`link down`) and comes back, and the RSSI there.
6. **X1 and peer link together**: tap **X1** on a phone and pick the Cavway X1 (the app's own instrument Bluetooth,
   untouched by the spike). Take shots on the X1 during a meeting: every X1 frame is logged and counted.
7. **Drop detection**: cover the client (metal tin) and time how long until each side logs `link down`; the
   `silent … s` lines show what a ping-based warning could use instead.
8. Lower priority, note what you see: a locked iPhone as hub and as client for 30+ min (expect a locked iPhone hub to
   be invisible to Android scans; an open link should survive), and a middle phone relaying (hub between two clients).
9. **L2CAP**: not built (GATT only, clients write without response). If test 1 or 2 is too slow, add it and repeat.

## Known gaps (spike)

- One hub, any number of clients; no hub hand-over when the hub drops (clients rescan and find whichever hub comes up).
- A client connects to the first hub it hears (no choosing).
- The exchange sends every hash on each meeting (about 18 bytes an op): fine for thousands of ops, not for very many.
- The test screen drains the engine's outbox itself: never run it beside a server room.
- An iPhone hub answers every write request, also writes without response (harmless as far as known; watch the log).
