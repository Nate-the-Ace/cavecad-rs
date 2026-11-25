# iPhone app design

Date: 2026-11-25. Branch: `iphone-app`. Status: design agreed with Nathan in conversation; not yet built.

## Goal

A real iPhone app for gathering survey and rough sketching in the cave, the way TopoDroid does on
Android. Today the phone gets the full desktop UI in Safari (98px ribbon, dockview grid, footer): too
cluttered, and it behaves like a webpage.

Decisions made with Nathan:

- Main job: **survey entry and rough sketching underground** (not viewing, not full editing).
- Shape: **hybrid**. A native SwiftUI shell owns navigation and hardware; a `WKWebView` runs the
  existing web app's panels. Not a Swift rewrite of the engine or panels.
- First instrument: **Cavway X1 (BLE)**. Nathan also has a **SAP6** on hand; it is a later addition
  (see "Instruments").
- DistoX2 is out: it is Classic Bluetooth, which an iOS app cannot use without Apple's MFi program.
  Only BLE instruments work.

## Why hybrid, and why not translate the Rust

- iOS has no Web Bluetooth, in Safari or in a `WKWebView` (`docs/HANDOFF-survey.md` already names a
  native wrapper as the answer). That is the one thing the web build cannot do.
- The survey rules, notebook writer, units parser, per-panel undo, sketching and instrument decoders
  already exist and are tested (`lib/survey*.ts`, `lib/instrument/`, `cave-instrument`, `SketchPad`,
  `NotebookPanel`). Rewriting them in Swift forks the engine, loses golden-test parity and
  convergence tests, and doubles every future fix.
- So native does chrome and hardware only. **One engine (the existing wasm) and one cave state,
  inside the webview.** Native never holds a second copy.

## Architecture

New `apps/ios`: a SwiftUI app, outside the engine workspace (like `apps/desktop`, which is also not
in it, so the engine keeps building for the browser). It bundles the built `apps/web` output, so the
app works with no signal (this also settles the open offline-loading question for the phone).

```
SwiftUI shell ── top tab row, caves shelf, document picker, haptics, keep-awake
   │  Bridge.swift  ⇄  lib/native.ts      (typed messages, one file each side)
   ▼
WKWebView ── apps/web in `?shell=app` mode: ONE panel full-screen, engine + cave state
   ▲
CoreBluetooth transport ── scan, connect, reconnect; raw bytes in and out, no protocol logic
```

`lib/native.ts` is the single door, like `lib/desktop.ts`: `isNative()`, every caller keeps a browser
fallback.

### Phone shell mode (web side)

`App.svelte`, when launched with `?shell=app`, does not mount `Ribbon`, `CaveShelf`, dockview or the
footer. It mounts one panel chosen by the shell, full-bleed, with safe-area padding
(`viewport-fit=cover`, `env(safe-area-inset-*)`), no rubber-band scroll, and no text-selection or
callout on canvases. The desktop layout is untouched. Panels are reused as they are; the changes are
phone sizing (44pt targets, no hover-only controls, no Ctrl/Cmd-only actions) inside the panels'
own CSS behind a `.phone` class.

### Screens

Top tab row (Nathan, 2026-11-25: all functions as tabs along the top, with each screen's own controls as a second row of the same kind directly beneath; no bottom bar): **Survey · Sketch · Notebook · Caves**.

- **Survey**: the existing `SurveyPanel` (Take shot, Undo last shot, Next station, L R U D, the
  session's shot list). Connect X1 calls native.
- **Sketch**: Map, Profile and Cross Section behind a segmented switch, as the existing `SketchPad`
  panes. A finger draws or pans (`touch.ts`: one finger draws while a tool runs, two fingers pan and
  pinch, a second finger cancels the stroke); a pen draws and makes fingers a palm (`pen.ts`).
  Floating undo/redo per pane (`PanelUndo`, own scope, never another panel's history). The running
  command's options come up as a bottom sheet, not a ribbon tab: the options are still defined in
  `commands.ts` (`optionsFor`), only their container differs on a phone. A Done path (button) always
  exists.
- **Notebook**: the existing `NotebookPanel` page with phone-sized cells and a numeric keypad. All
  lengths still go through `LengthField` / `parseLength` / `formatLength` (units rule).
- **Caves**: native list of caves (large rows: Open, New, Forget), the four test caves under Samples,
  Import through the iOS document picker. The summary data is the existing `cave-shelf` output
  (`shelf_summarize`); the list is read over the bridge from the web shelf (`shelf.svelte.ts`),
  so there is one source of truth.

Left out of v1: Sheet, Scans, Console, Symbols, Stations panels (stay desktop-only), the ribbon, and
Live Share UI.

### Bridge

JSON messages, versioned, typed on both sides.

- Swift → web: `openCave`, `showPanel`, `bleState`, `bleBytes(characteristic, bytes)`, `appActive`.
- Web → Swift: `bleConnect(instrument)`, `bleDisconnect`, `bleWrite(characteristic, bytes)`
  (acks, take-shot, laser commands), `caveList`, `dirty`, `haptic(kind)`, `keepAwake(on)`.

Instrument logic stays in TypeScript: `webble.ts`'s role (transport) is replaced on iOS by a
`NativeBle` transport implementing the same transport interface in `lib/instrument/`, so `link.ts`,
`cavway.ts`, `legs.ts` and `survey-run.ts` run unchanged.

### Instruments

- **X1 (first).** Nordic UART, 64-byte packets, device decides legs (`docs/CAVWAY-X1.md`). Decoder
  exists and is tested without hardware; the UNVERIFIED list there is settled on a real unit.
- **SAP6 (later).** Not designed here beyond keeping the door open: it is one more
  `InstrumentPlugin` (see "Modularity and plugins"): a `BleProfile`, a TypeScript decoder alongside
  `sap5.ts`/`caveble.ts` and its Rust twin in `cave-instrument`. Native passes bytes through and never
  interprets them. Open question for that step: its protocol, to be confirmed from the unit the same
  way the X1 is. Nothing in v1 may hard-code the X1.

### Files and storage

The web app keeps caves in IndexedDB (autosave about a second after each edit and on page hide). In a
`WKWebView` that storage can be evicted under pressure, so v1 adds an iOS branch in `files.ts` /
`shelf.svelte.ts`: after each autosave the cave's DXF text is also written to the app's Documents
folder through the bridge, and the shelf restores from it if IndexedDB comes back empty. Export and
import use the document picker. No coordinates are logged or shared (standing rule).

## Modularity and plugins (standing requirement from Nathan, 2026-11-25)

Everything the phone app does beyond the bare shell is a **plugin** registered at one seam, so
functions and instrument support can be added later without editing the core. This follows the
repo's own rules: one job per module, small public surface, plugins depend on core and never on
each other.

Four extension points, each a small typed interface and a registry (the existing `PANELS` record in
`workspace.svelte.ts` is the model: add an entry, nothing else changes):

1. **Instrument plugin.** One per device family (X1 first; SAP6, SAP5, BRIC, CaveBLE later).
   - Web side (`lib/instrument/`): `InstrumentPlugin { id, name, ble: BleProfile, decode(bytes) →
     Reading[], commands: { ack?, takeShot?, … }, session: SessionMode }`. `link.ts`, `legs.ts` and
     `survey-run.ts` consume only this interface. The existing X1, SAP5, BRIC and CaveBLE decoders
     become plugin entries; none is special-cased.
   - `BleProfile { namePrefixes, serviceUuids, characteristics: { notify[], write[] } }` is plain data
     handed to native, so native needs **no code change** to scan, connect and pipe bytes for a new
     device.
   - Rust side: `cave-instrument` keeps one module per family behind one trait; a new instrument is a
     new module plus a registry line, with golden/frame tests.
   - A "capture" plugin (any device, hex log) stays as the fallback for unknown protocols.
2. **Screen plugin.** A tab is `ScreenPlugin { id, title, icon, component, phone: boolean, order }`
   in a `SCREENS` registry. The native top tab row is built from the list the web sends at start-up
   (`showPanel` / `screens` message), so adding a tab (Stations, Scans, Sketch tools) is one web
   entry, no Swift edit. Overflow beyond five tabs goes under a **More** tab automatically.
3. **Bridge capability plugin.** Each native ability is a capability module with its own message
   namespace (`ble`, `files`, `haptics`, `keepAwake`, later `camera`, `location`). Swift:
   `protocol BridgeCapability { var namespace: String; func handle(_ msg) }` registered in one
   list; web: `native.capability('ble')`. A capability the OS or build lacks reports itself
   unavailable and callers fall back, as `isDesktop()` callers do now. Capabilities do not call each
   other; they talk only through the bridge.
4. **Command/tool plugin.** Sketch tools and their options already live in `commands.ts`
   (`optionsFor`); the phone tool strip and bottom sheet read that registry, so a new tool appears on
   the phone with no phone-specific code.

Rules that keep it modular:

- A plugin gets what it needs through an injected context (cave state, `native`, `Store`), never
  by importing another plugin or reaching for globals.
- Core modules (`native.ts`, the registries, `Bridge.swift`) hold no instrument, screen or device
  names. A grep for `X1` in them returns nothing.
- Each registry has a test that registers a stub plugin and shows it appears (a fake instrument
  decodes and writes a shot; a fake screen shows up in the tab list; a fake capability answers).
- Plugin interfaces are versioned (`apiVersion`); the shell refuses a plugin built for a newer
  version and logs why, instead of failing half-way.
- Plugins are compiled in for v1 (they ship in the app bundle and are enabled from a settings list).
  Loading third-party code at run time is **not** in scope: App Store rules and the cave-privacy
  rules (no entrance coordinates leaking) make that a separate decision.

## Android later (standing requirement from Nathan, 2026-11-25)

The iPhone app is built so an Android app reuses everything except a thin native layer. Nathan's
Android test device runs **Android 10 (API 29)**.

- **Shared (written once, in `apps/web` and `docs/NATIVE-BRIDGE.md`):** the engine, every panel, the
  phone shell mode (`?shell=app`, platform-neutral), the screen/instrument/tool registries, the
  instrument decoders and the `GattInstrument` layer. The web side never says "iOS": it asks
  `native.platform()` (`'ios' | 'android'`) only to pick wording and safe-area handling.
- **Per platform (thin):** the host app (tab row, caves list), the bundle loader, the BLE capability,
  haptics, keep-awake, files. iOS: SwiftUI + `WKWebView` + CoreBluetooth. Android: Kotlin + Jetpack
  Compose + `WebView` + `android.bluetooth.le`, built the same way later.
- **One contract** (`docs/NATIVE-BRIDGE.md` plus `apps/native-contract/fixtures/*.json`): the message
  envelope, every capability's message types, and the BLE rules (lowercase 128-bit UUIDs, hex bytes,
  the connect-time service tree). The fixtures are replayed by the TypeScript tests now and by the
  Swift tests; Android's Kotlin tests replay the same files. A new platform is done when the fixtures
  pass.
- **Transport door:** native-to-web is `window.__cavecadNative(json)` on both. Web-to-native is
  `webkit.messageHandlers.cavecad.postMessage` (iOS) or `CaveCADNative.postMessage` (Android
  `addJavascriptInterface`); `lib/native.ts` is the only code that knows both.
- **Android 10 limits, so they are designed for now:**
  - Bluetooth LE scanning on API 29 needs the `ACCESS_FINE_LOCATION` permission and Location
    switched on; `BLUETOOTH_SCAN`/`CONNECT` only exist from Android 12. The `ble` capability's `pick`
    message therefore returns a typed error (`permission`, `location-off`) that the web shows in
    words, on either platform.
  - `WebView` is updatable through Google Play; an Android 10 phone without Play updates may have an
    old Chromium. The web build targets `es2022` (Chrome 94+); a start-up check
    (`native.engineOk()`) tells the app to say so instead of showing a blank page. Verify on the
    device before committing to API 29 as the minimum.
  - Android Chrome already has Web Bluetooth, so the existing web build works there as a stopgap
    (`webble.ts`); the Android *app* is wanted for the same reasons as the iPhone one (full-screen,
    offline bundle, background Bluetooth, files).
  - Android Studio and an SDK are not on this machine today; setting them up is the first task of
    the Android plan, not this one.
- **Not in this plan:** any Kotlin. This plan only guarantees the contract and the shared web side are
  platform-neutral and tested against fixtures.

## Build order (each phase shippable)

1. **Shell**: `apps/ios` project, bundle loading, bridge skeleton **with the capability registry**,
   `?shell=app` mode and the `SCREENS` registry, safe areas, Sketch panel running full-screen on the
   iPhone simulator.
2. **Navigation**: top tab row built from `SCREENS`, native Caves list, open/new/forget, undo/redo and
   tool strip, command options as a bottom sheet.
3. **Survey + BLE**: `InstrumentPlugin` interface and registry, the X1 as the first plugin, `ble`
   capability with `NativeBle` transport, Survey panel in phone sizing, X1 connect/reconnect,
   haptic per shot, keep-awake. Simulator-driven (`x1sim.ts`) until a device is attached.
4. **Notebook** phone layout and keypad.
5. **Durable storage** (Documents mirror) and offline check.
6. Later: SAP6; Profile/Section polish; Bluetooth background behaviour.

## Testing

- Pitfall Cave is the default fixture; every geometry, wall or view decision is also checked on
  Plumbline Pit (and Stairstep).
- Bridge: TypeScript tests for message encode/decode and the `NativeBle` transport against a fake
  native side (`test:native`); XCTest for the Swift encoder and a fake `CBPeripheral` byte path.
- Existing checks still pass: `npm run test:cavway`, `test:legs`, `test:x1session`, `test:units`,
  `npx svelte-check`; and for anything under `apps/ios` the Xcode build for the simulator.
- Phases 1, 2, 4, 5 run in the iPhone simulator. Phase 3's Bluetooth needs a real iPhone and a real
  X1 (the simulator has no Bluetooth); until then the X1 simulator drives the same code path.

## Not in scope

Run-time loading of third-party plugins, a Swift or UniFFI engine, an Android app, Classic Bluetooth instruments (DistoX2), Live Share on the
phone, Scans/Sheets/Console, App Store submission, and iCloud sync.

## Open risks

- Reconnect and screen-off behaviour of CoreBluetooth with the X1 are only learnt on a real unit.
- `WKWebView` memory limits with the three.js viewport on older iPhones; check Plumbline Pit and the
  largest sample on the oldest supported device.
- The X1's advertised name/service list is not in any source (`HANDOFF-survey.md`); the native scan
  must be able to show every device, as the web "Show every Bluetooth device" option does.
