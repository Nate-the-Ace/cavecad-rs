<!-- docs/NATIVE-BRIDGE.md -->
# Native bridge contract (iOS now, Android later)

One JSON envelope each way. The host app (Swift or Kotlin) and the web app both implement this file;
`apps/native-contract/fixtures/*.json` are replayed by every implementation's tests.

## Envelope

    web → native   JSON string   {"ns":"ble","type":"pick","id":7,"data":{...}}
    native → web   JSON string   {"ns":"ble","type":"value","data":{...}}            (event, no id)
    native → web   JSON string   {"ns":"ble","id":7,"ok":true,"data":{...}}          (reply)
    native → web   JSON string   {"ns":"ble","id":7,"ok":false,"error":"permission"} (failed reply)

- `ns` is the capability namespace; `type` is the message; `id` is present on a web call and echoed
  on its reply (integers, unique per page load). Events have no `id`.
- Web → native: iOS `window.webkit.messageHandlers.cavecad.postMessage(jsonString)`;
  Android `window.CaveCADNative.postMessage(jsonString)` (`addJavascriptInterface`).
- Native → web: both call `window.__cavecadNative(jsonString)` (`evaluateJavaScript` /
  `evaluateJavascript`). `jsonString` is passed as a JS string literal.
- Bytes are lowercase hex strings. UUIDs are lowercase 128-bit (`6e400001-b5a3-f393-e0a9-e50e24dcca9e`);
  16- and 32-bit Bluetooth UUIDs are expanded onto the Bluetooth base UUID by the native side.

## Capabilities

### `app` (always present)
- native → web event `info` `{platform:"ios"|"android", version, safeArea:{top,right,bottom,left}}`
- native → web event `showScreen` `{id}`
- web → native event `screenChanged` `{id}`: sent when the web switches screens by itself (a tap on the Survey status
  pill opens `settings`), so the host's tab row can highlight it. Not sent in reply to `showScreen`.
- web → native event `gate` `{locked:boolean, reason?:"login"|"cave", message?:string}`: the web is blocked until the
  person does one thing (`reason`; ordered `login` then `cave`, first that holds wins; only `cave` exists today).
  Sent whenever the state changes and once after `info`. While `locked` the host shows its Caves list with `message`
  as a banner, dims and disables every other tab, ignores `screenChanged`, and keeps "New cave" enabled. When
  `locked:false` arrives the host leaves Caves and selects the first web screen (the web switches to it as well).
  The web renders only its own "Pick a cave" view while locked. The check list lives in `apps/web/src/lib/gates.ts`.
- web → native event `requestCaves` `{}`: show the host's Caves list (the web's "Open Caves" button, and cancelling
  the New cave dialog while locked).

### `screens`
- web → native `list` `[{id,title,icon}]` (the tabs the web offers, in order). `icon` is an SF-Symbol-style
  semantic name from this set: `survey`, `sketch`, `notebook`, `settings`, `caves`, `more`.

### `shelf`
- web → native `list` `{caves:[{id,name,subtitle,favorite,openNow}], samples:[{id,name,subtitle}]}` (the caves this app keeps, and the built-in samples; sample ids are `sample:<id>`).
- native → web `openCave` `{id}` (a kept cave, or a `sample:<id>`), `forgetCave` `{id}`, `newCave` `{}`.

### `ble`
- `pick` (call) `{anyDevice, namePrefixes[], filterServices[], reach[]}` → `{deviceId,name}` or `null`
  if cancelled. Native shows its own device chooser. Failure `error`: `permission`, `location-off`
  (Android ≤ 11 needs Location on), `bluetooth-off`, `unsupported`.
- `connect` (call) `{deviceId}` → `{deviceId, services:[{uuid, chars:[{uuid, props:[...]}]}]}`
  (the whole tree, discovered natively). `props` ⊆ `read`, `write`, `writeNoResponse`, `notify`, `indicate`.
- `subscribe` (call) `{deviceId, service, char}` → `{}` after notifications are on.
- `read` (call) `{deviceId, service, char}` → `{hex}`.
- `write` (call) `{deviceId, service, char, hex, response}` → `{}` after the write finished.
- `disconnect` (send) `{deviceId}`.
- native → web events: `value` `{deviceId, service, char, hex}`, `disconnected` `{deviceId}`.

### `haptics` (send only) `tap` `{kind:"shot"|"success"|"warning"}`
### `keepAwake` (send only) `set` `{on:boolean}`
