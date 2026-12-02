# Apple Watch remote for in-cave survey (design)

Date: 2026-12-02. Branch `feat/watch-remote`. Status: design agreed with Nathan, plan next.

## Why

In the cave the phone is in a drybag, a pocket or on a ledge, hands hold the X1 and a notebook, gloves are muddy.
The watch is on the wrist, waterproof and always in view. It should let the surveyor follow and steer the survey
without touching the phone: see each shot land, see a leg form from three frontsights, see whether the splays at a
station cover the walls, take back a mistake, and pin a spoken note to a station.

Nathan's watch: Apple Watch Ultra (1st generation). It has the Action button, a barometer and a depth gauge. It does
NOT have the double-tap pinch gesture (Series 9 / Ultra 2 and later), so the design never relies on it.

## The survey method the watch follows

The X1 workflow is unchanged and the watch never asks what a shot is:

- Three consecutive close frontsights make a leg (`cave-instrument::legs::LegAssembler`: tape within 5 cm or 0.5 %,
  compass and clino within 2 degrees). While a group builds, the session reports `waiting` (0, 1 or 2).
- Every other shot is a splay. A group that does not reach three settles as splays after the pause.
- The passage dimensions at the standing station come from the splays (`Snapshot.standing_walls`); they are the LRUD
  equivalent. The watch shows them and names missing walls.
- Shots are written at once (`Snapshot.auto`, the default). Accept and Discard appear only when the surveyor has
  turned `auto` off on the phone and something is held.

## Scope

In v1:

| # | Function | Notes |
|---|---|---|
| 2 | Shot readout | last reading, leg-building dots, "Leg A7 -> A8" or "Splay 5 at A7" |
| 3 | Undo (and Accept / Discard when held) | the session's `undo_last`, `accept`, `discard` |
| 4 | Station stepping | From -> To, splay count, LRUD from splays, missing walls, backsight prompt, Next station |
| 7 | Laser on / off, Fire | X1 commands `0x36`, `0x37`, `0x38` through the existing instrument code |
| 10 | Status complication | X1 link, battery, shots this trip, uploads waiting |
| 11 | Voice note | Action button; recorded on the watch; becomes one of the app's station voice notes (see "Voice notes") |
| 13 | Barometer height | watch altimeter at each leg vs. the survey's height change; display only |
| 14 | Action button | voice note at the standing station |
| 9 | Photo shutter | phase 3: needs a new station-photo attachment (see "Photo") |

Out of v1 (kept as ideas): sweep coach on the wrist, LiDAR / gimbal remote, trip timer, "sweep before moving on"
reminder, shot-type switch (not needed: see the method above).

## Approach

Approach A, agreed: the watch talks to the running phone app over Apple's WatchConnectivity; the phone app stays
awake during a survey. The survey engine is not touched: every watch action calls the same session action as the
phone's own buttons.

Rejected: (B) moving the survey session into the native layer so it runs with the phone locked: a rewrite of working
code, kept in reserve if battery underground proves a problem. (C) the watch talking to the X1 directly: the X1 takes
one connection, so it would fight the phone, and the survey logic would exist twice.

## Parts

Four parts, one job each.

### 1. Watch app (`apps/watch/`, SwiftUI)

- Screens, buttons, haptics, dictation, altimeter readings, and a WidgetKit complication.
- Holds no survey logic: it shows the last `status` the phone sent and sends commands back.
- A target in the iOS app's XcodeGen project (`apps/desktop/src-tauri/gen/apple/project.yml`), embedded in the iPhone
  app. Bundle id `app.cavecad.desktop.watchkitapp`, complication extension `app.cavecad.desktop.watchkitapp.widgets`.
- Deployment target: the lowest watchOS that the simulator runtime (27.3) and Nathan's Ultra 1 both run; checked
  on the watch before the first device install.

### 2. Phone add-on (`apps/desktop/src-tauri/plugins/tauri-plugin-watch-link/`, Swift + Rust)

- Same pattern as `tauri-plugin-capture-link`: Swift on iOS, every call fails with a "not here" error elsewhere,
  so desktop, web and Android builds are unaffected.
- Owns the `WCSession`: activates it, passes watch messages up to the web page as Tauri events, sends `status` and
  `event` messages down.
- Owns keep-awake and dimming (see "Keeping the phone awake").
- Phase 3: takes the station photo natively.

### 3. Web door (`apps/web/src/lib/watch-link.ts`)

- The web app's only door to the watch, like `lib/desktop.ts`. In a browser, or with no watch paired, it does nothing.
- Builds `status` from the survey `Snapshot` and the app's own state (X1 link, uploads waiting) and sends it when it
  changes, at most a few times a second.
- Turns each `cmd` into the same call the phone's own button makes (`survey.svelte.ts`: undo, next station, accept,
  discard; the instrument code: laser and fire), and replies ok or the error text.
- Turns `event`s from the session (a splay written, the group growing, a leg written, a refusal, a link drop) into
  `event` messages for haptics.
- Hands a `note` to the app's own voice notes for the station it names (by id), and keeps `baro` readings in memory
  for the Status page.
- Labels are display text: every message that names a station carries its `cave_id::Id`, and the phone resolves the
  label only for display.

### 4. Message contract (`docs/WATCH-LINK.md`)

- Versioned JSON, below. One folder of example messages (`docs/watch-link/fixtures/*.json`) is checked by both the
  TS tests and the Swift tests, so the two sides cannot drift.
- No new Rust crate and no change to the cave file.

Data path: X1 -> native Bluetooth (`src-tauri/src/ble.rs`) -> web page -> engine (`cave-session` in wasm) ->
`watch-link.ts` -> add-on -> watch. A watch tap runs the same path in reverse.

## Watch screens

Four pages, moved between with the Digital Crown or a vertical swipe. Every target at least 44 pt (gloves).

1. **Shot.** The last reading in large digits (distance, azimuth, inclination). Three dots for the leg group
   (`waiting`: two filled = two agreeing frontsights, one to go). After the third: "Leg A7 -> A8" in green with the
   leg's mean reading. Otherwise "Splay 5 at A7". One Undo button. When `auto` is off and something is held: its text
   with Accept and Discard instead of Undo.
2. **Station.** From -> To, splays at the standing station, L / R / U / D from the splays with missing walls named
   ("No Up yet"), the session's instruction line ("Backsight next"), and Next station (for a station reached without
   a leg).
3. **Tools.** Laser (on / off), Fire, Photo (phase 3), Voice note.
4. **Status.** X1 linked and its battery, phone battery, shots this trip, uploads waiting, and height change since the
   last station: barometer / survey.

Action button: voice note at the standing station (press, speak, done). It never fires and never undoes.

Haptics: splay, one short tap; second agreeing frontsight, two taps; leg written, a distinct success pattern; shot
refused or a link lost, the warning pattern. Each `event` carries `seq`, so a buzz never plays twice.

Complication: small, X1 link state and shots this trip; large, also From -> To.

## Messages

Every message is a JSON object with `v` (the contract version, starting at 1) and `type`.

### Phone -> watch

**`status`**: sent with `updateApplicationContext` (only the latest is kept; the watch has it after a relaunch).

| Field | Meaning |
|---|---|
| `seq` | increases with every status |
| `from`, `to` | station labels the surveyor is shooting between |
| `standing` | `{ id, label }` of the station the surveyor stands at |
| `waiting` | 0, 1 or 2 close shots grouping toward a leg |
| `last` | `{ distance, azimuth, inclination, kind: "leg" \| "splay" \| "refused", text }` or null |
| `splaysHere` | splays written at the standing station |
| `walls` | `{ left, right, up, down }`, metres or null each |
| `missing` | wall names without a value |
| `instruction` | the session's next-step line |
| `message` | refusal or error text, empty when all is well |
| `held` | `{ count, text }` when `auto` is off and something is held, else null |
| `x1` | `{ linked, battery }` (battery null when unknown) |
| `phoneBattery` | 0..1 or null |
| `shotsTrip` | shots written this trip |
| `uploadsWaiting` | edits waiting to upload |
| `laser` | true, false or null when unknown |
| `units` | `"metric"` or `"imperial"`: the watch formats lengths with the View tab's unit setting |

**`event`**: sent with `sendMessage`, only when the watch is reachable. `{ seq, kind: "splay" | "group" | "leg" |
"refused" | "link_lost", n? }`.

### Watch -> phone

**`cmd`**: sent with `sendMessage` and a reply handler, only when the phone is reachable; never queued (an undo
delivered minutes late would take back the wrong shot). `{ id, name: "undo" | "next_station" | "accept" | "discard" |
"laser_on" | "laser_off" | "fire" | "photo" }`. Reply `{ id, ok, error? }`. No reply in 3 s: warning haptic and
"Phone didn't answer".

**`note`**: sent with `transferUserInfo` (queued, delivered when the phone is back in reach). `{ id, station, text,
spokenAt }`. `station` is the id from the `status` current when the note was spoken; the phone files it as a voice
note on that station (see "Voice notes"), whatever station the surveyor stands at by then. `id` makes a repeat delivery a
no-op. `spokenAt` is display only, never ordering.

**`baro`**: sent with `transferUserInfo`. `{ station, metres }`: the watch's relative altitude taken when a `leg`
event arrives, for the station the leg reached. The phone pairs consecutive readings with the survey's height change
between the same stations for the Status page. Not stored in the cave in v1.

### When things go wrong

- Phone not reachable: buttons grey out, the watch shows "Open CaveCAD on your phone". Notes and barometer readings
  still queue.
- Contract versions differ: the watch shows "Update CaveCAD on phone or watch" and sends nothing but notes.
- No status yet (no survey open): the watch says "Start a survey on your phone".
- X1 link lost: warning haptic, Status page shows it, Fire and Laser grey out.

## Voice notes (shared with the app's own)

Station voice notes are being added to the CaveCAD app itself in a separate session (Nathan, 2026-12-02). Notes
must be tied to stations: that is the point of them. The watch does not get a voice-note system of its own; it is one
more way to make the app's station voice notes:

- The watch records (and dictates, where the app's notes keep a transcript), tagged with the standing station's id
  from the current `status`, and queues it to the phone (`transferUserInfo` for the text, `transferFile` for the audio
  if the app's notes keep audio).
- The phone adds it through the app's voice-note door, so a watch note and a phone note are the same kind of thing in
  the cave, listed and played in the same place.
- The exact `note` message (which fields, audio or not) follows the app's voice-note design once that lands; the
  `note` message above is the text-only starting point. Phase 2 starts after that feature is merged.

## Keeping the phone awake

The phone app has no iOS background mode: when the phone locks, the web page and the engine pause. So:

- While a survey session is open and a watch is paired, the add-on sets `isIdleTimerDisabled` so the phone never
  auto-locks.
- A phone setting "Dim screen while the watch drives" (on by default) drops brightness to the minimum and restores it
  after.
- Both end when the session ends or the app goes to the background.
- Cost: the screen stays on, dimmed, for the survey. Approach B stays available if that proves too much.

## Photo (phase 3)

There is no station photo attachment today (only LiDAR shots, `crates/cave-lidar`). Phase 3 adds one the same way:
a station photo is a new kind of authored entity with a stable id, its settings `set` ops, its bytes a file in the
package's `photos/` folder, attached to the station by id. The add-on takes the photo with `AVCaptureSession` while
the app is in the foreground (no camera screen), then hands the file to the web page to attach. Its own short spec
comes before phase 3.

## Phases

1. **Link and readout.** Add-on, `watch-link.ts`, contract and fixtures, watch app with the Shot, Station and Status
   pages, haptics, Undo / Next station / Accept / Discard, keep-awake and dimming. Done when, on paired simulators,
   three agreeing simulator shots show the dots fill and "Leg" with its buzz, splays count and fill the LRUD, and
   Undo from the watch takes back the last shot on the phone.
2. **Hands-busy extras.** Tools page (laser, fire), voice note on the Action button, barometer, complication.
3. **Photo.** Station-photo attachment and the native shutter.
4. **Nathan's devices.** Install on his iPhone and Ultra 1; check camera, altimeter, Action button and a real X1 leg.

## Testing

- **Contract:** the fixtures decode and round-trip in the Swift tests (watch app and add-on) and in a TS check
  (`apps/web`, alongside the existing `tests/*.check.ts`).
- **Web door:** a TS check feeds recorded `Snapshot`s into the status builder and command mapper, with no browser.
- **Engine:** unchanged, so no new Rust tests; if a small door is added to `cave-wasm` (for example a station id for
  `standing`), it gets a test there.
- **Simulators, end to end:** paired iPhone and Apple Watch Ultra simulators (watchOS 27.3). The phone app's X1
  simulator (Survey tab -> Simulator) fires three agreeing shots, then splays. The watch is driven by taps and checked
  by screenshots. The simulator has no altimeter and no camera: a scripted height and a test image stand in.
- **Devices:** phase 4, Nathan's iPhone (iOS 27.3 beta, Xcode 27.3 beta) and Ultra 1. Pairing needs the VPNs (Tailscale)
  off once (`xcrun devicectl manage pair`, then `tools/ipad-install.sh`); later installs work over the cable with
  them on.

## Standing rules this respects

- No change to the cave file format from the watch; voice notes go through the app's own station voice notes, and the
  phase 3 photo is a new entity with set ops, which needs no format change.
- Stations are referred to by id; labels are display text.
- Lengths on the watch follow the View tab's unit setting (`units` in `status`).
- The phone stays offline-first: nothing here needs a network.
