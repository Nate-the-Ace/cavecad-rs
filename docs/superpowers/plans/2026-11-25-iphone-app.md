# iPhone app (hybrid, plugin-based) Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers-extended-cc:subagent-driven-development (recommended) or superpowers-extended-cc:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** A SwiftUI iPhone app that runs CaveCAD's existing Survey, Sketch and Notebook panels full-screen in a `WKWebView`, with a native TOP tab row (all functions as tabs along the top, Nathan 2026-11-25), caves list and CoreBluetooth link to the Cavway X1, built on a platform-neutral bridge so an Android app can reuse everything but the thin native layer.

**Architecture:** One engine and one cave state live in the webview (`apps/web`, new `?shell=app` mode mounts one panel). Native (`apps/ios`) owns chrome and hardware and talks to the web over a typed JSON bridge defined once in `docs/NATIVE-BRIDGE.md` with replayable fixtures. Extension points are four registries (instrument, screen, bridge capability, tool). Instruments become plugins on a transport-neutral GATT layer that Web Bluetooth and the native bridge both implement.

**Tech Stack:** Svelte 5 + TypeScript (`node --experimental-strip-types` tests), Swift 6 / SwiftUI / WKWebView / CoreBluetooth, XcodeGen (`/opt/homebrew/bin/xcodegen`), XCTest, Xcode 27.2 and the iPhone 18 Pro simulator.

**User decisions (already made):**
- "we need to work on the mobile version of cavecad on the iphone, it's FAR too cluttered and acts like a webpage"
- "go with the hybrid, option 2" (native shell, webview for the cave panels)
- "the main reason for the phone app is to use it to gather survey and rough sketching in cave, just like topodroid" (Survey, Sketch and Notebook are the v1 screens)
- "Approve, X1 (BLE)": first instrument is the Cavway X1. SAP6 on hand for later.
- "write it to be as modular as possible so that we can add functions and support with plugins later" (four registries, compile-in plugins only)
- "make sure that we can also use this for the basis of a future android version of the app" (Android 10 test device; platform-neutral bridge, fixtures, no Kotlin in this plan)

**Scope note:** This plan covers phases 1-3 of the spec (shell, navigation, Survey + BLE). Notebook phone layout polish, durable Documents-folder storage, SAP6 support and the Android app each get their own plan after this one ships.

**Standing rules that bind every task** (from `CLAUDE.md`): lengths go through `formatLength`/`LengthField`; each editable panel keeps its own undo scope; a running command's options come from `commands.ts` (`optionsFor`) and need a Done path; never log or store entrance coordinates; Pitfall Cave is the default test cave and Plumbline Pit the vertical guard; `npx svelte-check` and `npm test` stay green in `apps/web`. TS tests run with `node --experimental-strip-types`, so TS files use `.ts` import suffixes and avoid enums and constructor parameter properties.

---

## File structure

**Create (web, `apps/web/src/lib/`):**
- `plugin.ts`: generic `Registry<T>` with apiVersion refusal.
- `native.ts`: the single door to the host app (platform-neutral); capability helper with `send`, `call`, `on`.
- `shell.ts`: `shellMode()` and safe-area/platform flags.
- `screens.ts`: `SCREENS` registry and `ScreenPlugin` type.
- `instrument/gatt.ts`: transport-neutral GATT types, `InstrumentPlugin`/`InstrumentDriver`, `GattInstrument`.
- `instrument/plugins/{x1,sap5,sap6,bric,nordic}.ts`, `instrument/plugins/index.ts`: driver plugins and the default catalog.
- `instrument/native-ble.ts`: `NativeBleInstrument` over the `ble` capability.
- `native-shelf.ts`: pushes the caves list to native and handles `openCave`/`forgetCave`/`newCave`.

**Create (web, components/tests):**
- `apps/web/src/components/PhoneShell.svelte`, `PhoneSketch.svelte`, `PhoneToolStrip.svelte`, `PhoneSheet.svelte`.
- `apps/web/tests/{registry,native,gatt,nativeble,screens}.check.ts`.

**Modify:** `apps/web/src/lib/instrument/webble.ts` (becomes a thin Web Bluetooth transport over `GattInstrument`), `apps/web/src/App.svelte`, `apps/web/index.html`, `apps/web/src/app.css`, `apps/web/src/lib/survey.svelte.ts` (connect picks the transport), `apps/web/package.json` (scripts).

**Create (shared contract):** `docs/NATIVE-BRIDGE.md`, `apps/native-contract/fixtures/{envelope,ble-session,shelf,screens}.json`.

**Create (iOS, `apps/ios/`):** `project.yml`, `scripts/build-web.sh`, `CaveCAD/{CaveCADApp,RootView,ShellModel,WebHost,AppSchemeHandler,Bridge,BridgeCapability,BleCapability,BlePicker,HapticsCapability,KeepAwakeCapability,ShelfCapability,ScreensCapability,BleUuid}.swift`, `CaveCAD/Info.plist` entries via `project.yml`, `CaveCADTests/{ContractTests,BridgeTests,BleUuidTests}.swift`, `docs/IPHONE-DEVICE-CHECK.md`.

---

### Task 0: Commit the spec and the plan skeleton on the branch

**Goal:** The design is committed on `iphone-app` before any code.

**Files:**
- Modify: `docs/superpowers/specs/2026-11-25-iphone-app-design.md` (already edited)
- Create: `docs/superpowers/plans/2026-11-25-iphone-app.md`

**Acceptance Criteria:**
- [ ] `git log -1 --stat` shows the spec and plan on branch `iphone-app`.

**Verify:** `git branch --show-current && git log -1 --oneline` → `iphone-app` and a `docs:` commit.

**Steps:**
- [ ] **Step 1: Commit**

```bash
cd /Users/nathanschonegg/Documents/github/cavecad-rs
git add docs/superpowers/specs/2026-11-25-iphone-app-design.md docs/superpowers/plans/2026-11-25-iphone-app.md
git commit -m "docs: iPhone app design and plan (hybrid shell, plugins, Android-ready bridge)"
```

---

### Task 1: Generic plugin registry

**Goal:** One small `Registry<T>` every extension point uses, refusing plugins built for another API version.

**Files:**
- Create: `apps/web/src/lib/plugin.ts`
- Test: `apps/web/tests/registry.check.ts`
- Modify: `apps/web/package.json` (add `test:registry`, append to `test`)

**Acceptance Criteria:**
- [ ] A stub plugin registers and is returned by `get` and `list` in registration order.
- [ ] A plugin with a different `apiVersion` is refused: `register` returns `false`, `refusals()` says why, the registry does not contain it.
- [ ] A duplicate id throws.

**Verify:** `cd apps/web && npm run test:registry` → prints nothing and exits 0.

**Steps:**

- [ ] **Step 1: Write the failing test**

```ts
// apps/web/tests/registry.check.ts
import { Registry, type Plugin } from '../src/lib/plugin.ts';

let bad = 0;
const ok = (c: boolean, m: string) => { if (!c) { bad++; console.log('FAIL', m); } };

interface Stub extends Plugin { hello: string }
const r = new Registry<Stub>('stubs', 1);
ok(r.register({ id: 'a', apiVersion: 1, hello: 'A' }) === true, 'a current plugin registers');
ok(r.register({ id: 'b', apiVersion: 1, hello: 'B' }) === true, 'a second one registers');
ok(r.list().map((p) => p.id).join() === 'a,b', 'list keeps registration order');
ok(r.get('b')?.hello === 'B', 'get finds by id');
ok(r.get('zzz') === undefined, 'get of an unknown id is undefined');
ok(r.register({ id: 'old', apiVersion: 2, hello: 'X' }) === false, 'a plugin for another api version is refused');
ok(r.get('old') === undefined, 'a refused plugin is not kept');
ok(/old/.test(r.refusals()[0] ?? '') && /stubs/.test(r.refusals()[0] ?? ''), 'the refusal names the plugin and the registry');
let threw = false;
try { r.register({ id: 'a', apiVersion: 1, hello: 'again' }); } catch { threw = true; }
ok(threw, 'a duplicate id throws');
process.exit(bad ? 1 : 0);
```

- [ ] **Step 2: Run to confirm it fails**

Run: `cd apps/web && node --experimental-strip-types tests/registry.check.ts`
Expected: FAIL / `ERR_MODULE_NOT_FOUND` for `plugin.ts`.

- [ ] **Step 3: Implement**

```ts
// apps/web/src/lib/plugin.ts
// Every extension point (instruments, screens, bridge capabilities, tools) is a Registry: a plugin is
// plain data plus a few functions, registered once at start-up, and the core never names any of them.
// A plugin built for another apiVersion is refused with a reason, never half-loaded.

export interface Plugin {
  readonly id: string;
  readonly apiVersion: number;
}

export class Registry<T extends Plugin> {
  private readonly items = new Map<string, T>();
  private readonly refused: string[] = [];
  private readonly name: string;
  private readonly apiVersion: number;

  constructor(name: string, apiVersion: number) {
    this.name = name;
    this.apiVersion = apiVersion;
  }

  /** Adds a plugin. Returns false (and remembers why) when it was built for another api version. */
  register(p: T): boolean {
    if (p.apiVersion !== this.apiVersion) {
      this.refused.push(`${this.name}: "${p.id}" is for api version ${p.apiVersion}, this app speaks ${this.apiVersion}`);
      return false;
    }
    if (this.items.has(p.id)) throw new Error(`${this.name}: "${p.id}" is already registered`);
    this.items.set(p.id, p);
    return true;
  }

  get(id: string): T | undefined {
    return this.items.get(id);
  }

  /** Every plugin, in the order they were registered. */
  list(): T[] {
    return [...this.items.values()];
  }

  /** Why each refused plugin was refused. */
  refusals(): string[] {
    return [...this.refused];
  }
}
```

- [ ] **Step 4: Add the script and run**

In `apps/web/package.json` add `"test:registry": "node --experimental-strip-types tests/registry.check.ts",` and append `&& npm run test:registry` to `"test"`.
Run: `cd apps/web && npm run test:registry`
Expected: exit 0, no output.

- [ ] **Step 5: Commit**

```bash
git add apps/web/src/lib/plugin.ts apps/web/tests/registry.check.ts apps/web/package.json
git commit -m "web: Registry, the one shape every plugin point uses"
```

---

### Task 2: The native bridge contract, fixtures and `lib/native.ts`

**Goal:** A platform-neutral description of the host-app bridge, fixtures both platforms replay, and the web door that talks to it.

**Files:**
- Create: `docs/NATIVE-BRIDGE.md`
- Create: `apps/native-contract/fixtures/envelope.json`, `apps/native-contract/fixtures/ble-session.json`
- Create: `apps/web/src/lib/native.ts`
- Test: `apps/web/tests/native.check.ts`
- Modify: `apps/web/package.json`

**Acceptance Criteria:**
- [ ] `isNative()` is true when either `webkit.messageHandlers.cavecad` (iOS) or `CaveCADNative` (Android) exists.
- [ ] `cap.call()` posts `{ns,type,id,data}` as a JSON string, resolves on a reply with the same `id`, rejects on `ok:false`.
- [ ] Events (no `id`) go to `cap.on` listeners of that namespace only.
- [ ] Outside the app, `cap.call()` rejects with `not in the app` and `cap.available()` is false.
- [ ] Every step of both fixture files passes.

**Verify:** `cd apps/web && npm run test:native` → exit 0.

**Steps:**

- [ ] **Step 1: Write the contract document**

```markdown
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

### `screens`
- web → native `list` `[{id,title,icon}]` (the tabs the web offers, in order). `icon` is an SF-Symbol-style
  semantic name from this set: `survey`, `sketch`, `notebook`, `caves`, `more`.

### `shelf`
- web → native `list` `[{id,name,subtitle,favorite,openNow}]` (the caves this app keeps).
- native → web `openCave` `{id}`, `forgetCave` `{id}`, `newCave` `{}`.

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
```

- [ ] **Step 2: Write the fixtures**

`apps/native-contract/fixtures/envelope.json`:

```json
{
  "name": "envelope",
  "steps": [
    { "kind": "call", "ns": "ble", "type": "ping", "data": {}, "posted": { "ns": "ble", "type": "ping", "id": "$id", "data": {} }, "reply": { "ns": "ble", "id": "$id", "ok": true, "data": { "pong": true } }, "result": { "pong": true } },
    { "kind": "call", "ns": "ble", "type": "ping", "data": {}, "posted": { "ns": "ble", "type": "ping", "id": "$id", "data": {} }, "reply": { "ns": "ble", "id": "$id", "ok": false, "error": "permission" }, "error": "permission" },
    { "kind": "event", "message": { "ns": "ble", "type": "value", "data": { "x": 1 } }, "heardBy": "ble", "heard": { "type": "value", "data": { "x": 1 } } },
    { "kind": "event", "message": { "ns": "haptics", "type": "ignored", "data": {} }, "heardBy": "ble", "heard": null }
  ]
}
```

`apps/native-contract/fixtures/ble-session.json`:

```json
{
  "name": "ble-session",
  "steps": [
    { "kind": "call", "ns": "ble", "type": "pick", "data": { "anyDevice": false, "namePrefixes": ["CavwayX1-"], "filterServices": [], "reach": ["6e400001-b5a3-f393-e0a9-e50e24dcca9e"] },
      "posted": { "ns": "ble", "type": "pick", "id": "$id", "data": { "anyDevice": false, "namePrefixes": ["CavwayX1-"], "filterServices": [], "reach": ["6e400001-b5a3-f393-e0a9-e50e24dcca9e"] } },
      "reply": { "ns": "ble", "id": "$id", "ok": true, "data": { "deviceId": "D1", "name": "CavwayX1-1234" } },
      "result": { "deviceId": "D1", "name": "CavwayX1-1234" } },
    { "kind": "call", "ns": "ble", "type": "connect", "data": { "deviceId": "D1" },
      "posted": { "ns": "ble", "type": "connect", "id": "$id", "data": { "deviceId": "D1" } },
      "reply": { "ns": "ble", "id": "$id", "ok": true, "data": { "deviceId": "D1", "services": [ { "uuid": "6e400001-b5a3-f393-e0a9-e50e24dcca9e", "chars": [ { "uuid": "6e400002-b5a3-f393-e0a9-e50e24dcca9e", "props": ["write", "writeNoResponse"] }, { "uuid": "6e400003-b5a3-f393-e0a9-e50e24dcca9e", "props": ["notify"] } ] } ] } },
      "result": { "deviceId": "D1", "services": [ { "uuid": "6e400001-b5a3-f393-e0a9-e50e24dcca9e", "chars": [ { "uuid": "6e400002-b5a3-f393-e0a9-e50e24dcca9e", "props": ["write", "writeNoResponse"] }, { "uuid": "6e400003-b5a3-f393-e0a9-e50e24dcca9e", "props": ["notify"] } ] } ] } },
    { "kind": "call", "ns": "ble", "type": "subscribe", "data": { "deviceId": "D1", "service": "6e400001-b5a3-f393-e0a9-e50e24dcca9e", "char": "6e400003-b5a3-f393-e0a9-e50e24dcca9e" },
      "posted": { "ns": "ble", "type": "subscribe", "id": "$id", "data": { "deviceId": "D1", "service": "6e400001-b5a3-f393-e0a9-e50e24dcca9e", "char": "6e400003-b5a3-f393-e0a9-e50e24dcca9e" } },
      "reply": { "ns": "ble", "id": "$id", "ok": true, "data": {} }, "result": {} },
    { "kind": "call", "ns": "ble", "type": "write", "data": { "deviceId": "D1", "service": "6e400001-b5a3-f393-e0a9-e50e24dcca9e", "char": "6e400002-b5a3-f393-e0a9-e50e24dcca9e", "hex": "0a0b", "response": false },
      "posted": { "ns": "ble", "type": "write", "id": "$id", "data": { "deviceId": "D1", "service": "6e400001-b5a3-f393-e0a9-e50e24dcca9e", "char": "6e400002-b5a3-f393-e0a9-e50e24dcca9e", "hex": "0a0b", "response": false } },
      "reply": { "ns": "ble", "id": "$id", "ok": true, "data": {} }, "result": {} },
    { "kind": "event", "message": { "ns": "ble", "type": "value", "data": { "deviceId": "D1", "service": "6e400001-b5a3-f393-e0a9-e50e24dcca9e", "char": "6e400003-b5a3-f393-e0a9-e50e24dcca9e", "hex": "0102" } }, "heardBy": "ble", "heard": { "type": "value", "data": { "deviceId": "D1", "service": "6e400001-b5a3-f393-e0a9-e50e24dcca9e", "char": "6e400003-b5a3-f393-e0a9-e50e24dcca9e", "hex": "0102" } } },
    { "kind": "event", "message": { "ns": "ble", "type": "disconnected", "data": { "deviceId": "D1" } }, "heardBy": "ble", "heard": { "type": "disconnected", "data": { "deviceId": "D1" } } }
  ]
}
```

- [ ] **Step 3: Write the failing test** (replays the fixtures)

```ts
// apps/web/tests/native.check.ts
import { readFileSync } from 'node:fs';
import { capability, isNative, resetNativeForTests } from '../src/lib/native.ts';

let bad = 0;
const ok = (c: boolean, m: string) => { if (!c) { bad++; console.log('FAIL', m); } };
const same = (a: unknown, b: unknown) => JSON.stringify(a) === JSON.stringify(b);
const g = globalThis as unknown as Record<string, unknown>;

// Outside the app.
resetNativeForTests();
ok(!isNative(), 'no host: not native');
let rejected = '';
await capability('ble').call('ping', {}).catch((e: Error) => (rejected = e.message));
ok(/not in the app/.test(rejected), 'a call outside the app rejects with "not in the app"');

// iOS and Android both count.
const posted: string[] = [];
g.webkit = { messageHandlers: { cavecad: { postMessage: (s: string) => posted.push(s) } } };
ok(isNative(), 'iOS handler makes it native');
delete g.webkit;
g.CaveCADNative = { postMessage: (s: string) => posted.push(s) };
ok(isNative(), 'Android interface makes it native');

type Step = { kind: 'call' | 'event'; ns?: string; type?: string; data?: unknown; posted?: Record<string, unknown>; reply?: Record<string, unknown>; result?: unknown; error?: string; message?: Record<string, unknown>; heardBy?: string; heard?: unknown };
const receive = g.__cavecadNative as (json: string) => void;

for (const file of ['envelope', 'ble-session']) {
  const fx = JSON.parse(readFileSync(new URL(`../../native-contract/fixtures/${file}.json`, import.meta.url), 'utf8')) as { steps: Step[] };
  resetNativeForTests();
  g.CaveCADNative = { postMessage: (s: string) => posted.push(s) };
  const heard: Record<string, { type: string; data: unknown } | null> = {};
  const caps = new Map<string, ReturnType<typeof capability>>();
  const cap = (ns: string) => caps.get(ns) ?? (caps.set(ns, capability(ns)), caps.get(ns)!);
  cap('ble').on((type, data) => (heard.ble = { type, data }));
  let n = 0;
  for (const s of fx.steps) {
    n++;
    const label = `${file} step ${n}`;
    if (s.kind === 'call') {
      posted.length = 0;
      const p = cap(s.ns!).call(s.type!, s.data);
      const sent = JSON.parse(posted[0]) as { id: number };
      const want = JSON.parse(JSON.stringify(s.posted).replace('"$id"', String(sent.id)));
      ok(same(sent, want), `${label}: posted message matches`);
      receive(JSON.stringify(s.reply).replace('"$id"', String(sent.id)));
      if (s.error !== undefined) {
        let e = '';
        await p.catch((x: Error) => (e = x.message));
        ok(e === s.error, `${label}: rejects with ${s.error}`);
      } else {
        ok(same(await p, s.result), `${label}: result matches`);
      }
    } else {
      heard.ble = null;
      receive(JSON.stringify(s.message));
      ok(same(heard[s.heardBy!] ?? null, s.heard), `${label}: event heard as expected`);
    }
  }
}
process.exit(bad ? 1 : 0);
```

- [ ] **Step 4: Run to confirm it fails**

Run: `cd apps/web && node --experimental-strip-types tests/native.check.ts`
Expected: FAIL, `native.ts` not found.

- [ ] **Step 5: Implement**

```ts
// apps/web/src/lib/native.ts
// The single door to the host app (the iPhone app today, the Android app later). Outside the app none of
// this exists and `isNative()` is false; every caller keeps its browser way of doing things, as with
// `desktop.ts`. The message format is docs/NATIVE-BRIDGE.md; the fixtures in apps/native-contract replay it.

type Poster = { postMessage(json: string): void };
interface Host {
  webkit?: { messageHandlers?: { cavecad?: Poster } };
  CaveCADNative?: Poster;
  __cavecadNative?: (json: string) => void;
}
const g = globalThis as unknown as Host;

interface Reply {
  ns: string;
  id?: number;
  type?: string;
  ok?: boolean;
  error?: string;
  data?: unknown;
}

const poster = (): Poster | undefined => g.webkit?.messageHandlers?.cavecad ?? g.CaveCADNative;

/** True inside the iPhone (or Android) app. */
export const isNative = (): boolean => poster() !== undefined;

let nextId = 1;
const pending = new Map<number, { resolve: (v: unknown) => void; reject: (e: Error) => void }>();
const listeners = new Map<string, Set<(type: string, data: unknown) => void>>();

function receive(json: string) {
  let m: Reply;
  try {
    m = JSON.parse(json) as Reply;
  } catch {
    return; // not ours
  }
  if (m.id !== undefined && pending.has(m.id)) {
    const p = pending.get(m.id)!;
    pending.delete(m.id);
    if (m.ok === false) p.reject(new Error(m.error ?? 'failed'));
    else p.resolve(m.data);
    return;
  }
  if (m.type !== undefined) for (const l of listeners.get(m.ns) ?? []) l(m.type, m.data);
}
g.__cavecadNative = receive;

/** Test hook: forget every pending call and listener, and reinstall the receiver. */
export function resetNativeForTests() {
  pending.clear();
  listeners.clear();
  nextId = 1;
  delete g.webkit;
  delete g.CaveCADNative;
  g.__cavecadNative = receive;
}

export interface Capability {
  /** True when the host app is there to answer. */
  available(): boolean;
  /** Fire and forget. */
  send(type: string, data?: unknown): void;
  /** A request the host answers (or refuses with an error word). */
  call<T = unknown>(type: string, data?: unknown): Promise<T>;
  /** Events the host sends for this namespace. Returns the function that stops listening. */
  on(listener: (type: string, data: unknown) => void): () => void;
}

/** One capability's side of the bridge, by namespace (`ble`, `shelf`, `haptics`, ...). */
export function capability(ns: string): Capability {
  return {
    available: isNative,
    send(type, data) {
      poster()?.postMessage(JSON.stringify({ ns, type, data: data ?? {} }));
    },
    call<T>(type: string, data?: unknown): Promise<T> {
      const p = poster();
      if (!p) return Promise.reject(new Error('not in the app'));
      const id = nextId++;
      return new Promise<T>((resolve, reject) => {
        pending.set(id, { resolve: resolve as (v: unknown) => void, reject });
        p.postMessage(JSON.stringify({ ns, type, id, data: data ?? {} }));
      });
    },
    on(listener) {
      let set = listeners.get(ns);
      if (!set) listeners.set(ns, (set = new Set()));
      set.add(listener);
      return () => set!.delete(listener);
    },
  };
}

/** `'ios'`, `'android'`, or `null` in a browser. Set by the host's `app.info` event. */
let platformName: 'ios' | 'android' | null = null;
capability('app').on((type, data) => {
  if (type === 'info') platformName = (data as { platform?: 'ios' | 'android' }).platform ?? null;
});
export const platform = (): 'ios' | 'android' | null => platformName;
```

- [ ] **Step 6: Add the script, run, commit**

Add `"test:native": "node --experimental-strip-types tests/native.check.ts",` and append to `test`.
Run: `cd apps/web && npm run test:native` → exit 0.

```bash
git add docs/NATIVE-BRIDGE.md apps/native-contract apps/web/src/lib/native.ts apps/web/tests/native.check.ts apps/web/package.json
git commit -m "bridge: platform-neutral native contract, fixtures and lib/native.ts"
```

---

### Task 3: Transport-neutral GATT layer and `GattInstrument`

**Goal:** The connect/identify/attach/write-queue/reconnect logic, extracted from `webble.ts`, working against abstract GATT types so Web Bluetooth and the native bridge can both plug in, and instruments are plugins.

**Files:**
- Create: `apps/web/src/lib/instrument/gatt.ts`
- Test: `apps/web/tests/gatt.check.ts`
- Modify: `apps/web/package.json`

**Acceptance Criteria:**
- [ ] A stub plugin registered in a stub catalog connects through a fake transport, sets `canTakeShot`, decodes a notification into a `Reading`, and `takeShot()` writes the stub's command.
- [ ] An unavailable transport reports status `unsupported` with its message; a cancelled chooser reports `idle`.
- [ ] A catalog `identify` that returns `null` reports `error` with the "none of the services" text; `{unsupported}` reports "recognised but not supported yet".
- [ ] A dropped device reports `lost` and reconnects after the configured wait.
- [ ] `gatt.ts` contains no instrument names (`grep -in 'x1\|sap\|bric' gatt.ts` prints nothing).

**Verify:** `cd apps/web && npm run test:gatt` → exit 0.

**Steps:**

- [ ] **Step 1: Write the failing test**

```ts
// apps/web/tests/gatt.check.ts
import { GattInstrument, type GattChar, type GattDevice, type GattLink, type GattService, type GattTransport, type InstrumentCatalog, type InstrumentPlugin } from '../src/lib/instrument/gatt.ts';
import { Registry } from '../src/lib/plugin.ts';
import type { LinkEvents, LinkStatus, Reading } from '../src/lib/instrument/types.ts';

let bad = 0;
const ok = (c: boolean, m: string) => { if (!c) { bad++; console.log('FAIL', m); } };
const sleep = (ms: number) => new Promise((r) => setTimeout(r, ms));

class FakeChar implements GattChar {
  readonly uuid: string;
  readonly props: string[];
  written: { bytes: number[]; response: boolean }[] = [];
  private cb: ((b: Uint8Array) => void) | null = null;
  constructor(uuid: string, props: string[]) { this.uuid = uuid; this.props = props; }
  async subscribe(cb: (b: Uint8Array) => void) { this.cb = cb; }
  async read() { return Uint8Array.of(); }
  async write(d: Uint8Array, response: boolean) { this.written.push({ bytes: [...d], response }); }
  emit(bytes: number[]) { this.cb?.(Uint8Array.from(bytes)); }
}
class FakeService implements GattService {
  readonly uuid: string;
  readonly list: FakeChar[];
  constructor(uuid: string, list: FakeChar[]) { this.uuid = uuid; this.list = list; }
  async characteristics() { return this.list; }
  async characteristic(u: string) { return this.list.find((c) => c.uuid === u) ?? null; }
}
class FakeDevice implements GattDevice {
  readonly name?: string;
  readonly svc: FakeService[];
  private onLost: (() => void) | null = null;
  connects = 0;
  constructor(name: string, svc: FakeService[]) { this.name = name; this.svc = svc; }
  async connect(): Promise<GattLink> {
    this.connects++;
    return { services: async () => this.svc, service: async (u: string) => this.svc.find((s) => s.uuid === u) ?? null };
  }
  disconnect() {}
  onDisconnect(l: () => void) { this.onLost = l; }
  drop() { this.onLost?.(); }
}

// A stub instrument: one service, one notify char (one byte = distance in metres), one write char; takeShot writes [1].
const STUB_SVC = 'stub-svc', STUB_RX = 'stub-rx', STUB_TX = 'stub-tx';
const stubPlugin: InstrumentPlugin = {
  apiVersion: 1,
  id: 'stub',
  label: 'Stub',
  create(env) {
    return {
      reset() {},
      async attach(link, slot) {
        const s = await link.service(STUB_SVC);
        if (!s) throw new Error('no stub service');
        slot.use(await s.characteristic(STUB_TX));
        const rx = await s.characteristic(STUB_RX);
        await rx!.subscribe((b) => env.events.reading({ distance: b[0], azimuth: 0, inclination: 0, roll: null, source: 'stub' }));
        return { canTakeShot: true };
      },
      takeShot: () => Uint8Array.of(1),
    };
  },
};
const registry = new Registry<InstrumentPlugin>('instruments', 1);
registry.register(stubPlugin);
const catalog: InstrumentCatalog = {
  registry,
  request: (o) => ({ anyDevice: !!o.anyDevice, namePrefixes: ['STUB-'], filterServices: [], reach: [STUB_SVC, ...(o.services ?? [])] }),
  identify: (name) => (name?.startsWith('STUB-') ? { id: 'stub', label: 'Stub' } : name?.startsWith('NOPE-') ? { unsupported: 'Nope' } : null),
};

function rig(device: GattDevice | Error | null, available: string | null = null, retryWaits = [5]) {
  const statuses: { s: LinkStatus; d: string }[] = [];
  const readings: Reading[] = [];
  const ev: LinkEvents = { status: (s, d = '') => statuses.push({ s, d }), frame: () => {}, reading: (r) => readings.push(r) };
  const transport: GattTransport = { available: () => available, request: async () => { if (device instanceof Error) throw device; return device; } };
  return { statuses, readings, inst: new GattInstrument(transport, catalog, ev, { mode: 'auto', retryWaits }) };
}

const tx = new FakeChar(STUB_TX, ['write']);
const rx = new FakeChar(STUB_RX, ['notify']);
const dev = new FakeDevice('STUB-1', [new FakeService(STUB_SVC, [tx, rx])]);
const a = rig(dev);
await a.inst.connect();
ok(a.statuses.at(-1)?.s === 'connected', 'a stub plugin connects through the neutral layer');
ok(a.inst.canTakeShot && a.inst.kind === 'stub', 'it can take a shot, and the kind is the plugin id');
rx.emit([7]);
ok(a.readings.length === 1 && a.readings[0].distance === 7, 'a notification becomes a reading');
a.inst.takeShot();
await sleep(150);
ok(tx.written.length === 1 && tx.written[0].bytes[0] === 1 && tx.written[0].response === false, 'Take shot writes the plugin\'s command, without response');

const u = rig(dev, 'No Bluetooth here.');
await u.inst.connect();
ok(u.statuses.at(-1)?.s === 'unsupported' && u.statuses.at(-1)?.d === 'No Bluetooth here.', 'an unavailable transport says so');

const c = rig(null);
await c.inst.connect();
ok(c.statuses.at(-1)?.s === 'idle', 'a cancelled chooser is idle, not an error');

const e = rig(new Error('adapter off'));
await e.inst.connect();
ok(e.statuses.at(-1)?.s === 'error' && /adapter/.test(e.statuses.at(-1)?.d ?? ''), 'any other failure is said');

const none = rig(new FakeDevice('???', [new FakeService('x', [])]));
await none.inst.connect();
ok(none.statuses.at(-1)?.s === 'error' && /none of the services/.test(none.statuses.at(-1)?.d ?? ''), 'an unidentified device is refused with what to try');

const unsup = rig(new FakeDevice('NOPE-1', []));
await unsup.inst.connect();
ok(unsup.statuses.at(-1)?.s === 'error' && /not supported yet/.test(unsup.statuses.at(-1)?.d ?? ''), 'a recognised but unsupported instrument is said');

const d2 = new FakeDevice('STUB-2', [new FakeService(STUB_SVC, [new FakeChar(STUB_TX, ['write']), new FakeChar(STUB_RX, ['notify'])])]);
const r = rig(d2);
await r.inst.connect();
d2.drop();
ok(r.statuses.at(-1)?.s === 'lost', 'a drop is reported as lost');
await sleep(60);
ok(r.statuses.at(-1)?.s === 'connected' && d2.connects === 2, 'and it reconnects after the wait');

process.exit(bad ? 1 : 0);
```

- [ ] **Step 2: Run to confirm it fails**

Run: `cd apps/web && node --experimental-strip-types tests/gatt.check.ts` → FAIL, `gatt.ts` not found.

- [ ] **Step 3: Implement `gatt.ts`** (the logic of `webble.ts`'s `connect`/`attach`/`write`/`lost`/`attachCapture`, with no instrument names)

```ts
// apps/web/src/lib/instrument/gatt.ts
// Everything about reaching a Bluetooth instrument that does not depend on WHICH instrument or HOW the
// radio is reached. Two things plug in: a GattTransport (Web Bluetooth in a browser, the host app's
// native bridge in the iPhone/Android app) and instrument plugins (one per device family; see plugins/).
// This file names no instrument.

import { hex } from './caveble.ts';
import type { Registry } from '../plugin.ts';
import type { Plugin } from '../plugin.ts';
import type { Instrument, LinkEvents } from './types.ts';

// ---- the radio, as seen from here ----

export interface GattChar {
  readonly uuid: string;
  /** What it can do, from `read`, `write`, `writeNoResponse`, `notify`, `indicate`. */
  readonly props: string[];
  /** Turns notifications on and calls `cb` with each value. */
  subscribe(cb: (bytes: Uint8Array) => void): Promise<void>;
  read(): Promise<Uint8Array>;
  write(data: Uint8Array, withResponse: boolean): Promise<void>;
}
export interface GattService {
  readonly uuid: string;
  characteristics(): Promise<GattChar[]>;
  characteristic(uuid: string): Promise<GattChar | null>;
}
export interface GattLink {
  services(): Promise<GattService[]>;
  service(uuid: string): Promise<GattService | null>;
}
export interface GattDevice {
  readonly name?: string;
  connect(): Promise<GattLink>;
  disconnect(): void;
  onDisconnect(listener: () => void): void;
}
/** What the chooser is asked to show. The transport turns it into its own kind of request. */
export interface DeviceRequest {
  anyDevice: boolean;
  namePrefixes: string[];
  filterServices: string[];
  /** Every service the page may reach (a browser only allows ones named up front). */
  reach: string[];
}
export interface GattTransport {
  /** `null` when this transport can work, otherwise what to tell the person. */
  available(): string | null;
  /** Lets the person pick a device. `null` when they cancel; throws on a real failure. */
  request(r: DeviceRequest): Promise<GattDevice | null>;
}

// ---- instrument plugins ----

export interface WriterSlot {
  /** Which characteristic commands and acknowledgements go to, and whether it wants a response. */
  use(c: GattChar | null, withResponse?: boolean): void;
}
export interface PluginEnv {
  events: LinkEvents;
  /** Queues a write to the writer set with `slot.use`. */
  write(bytes: Uint8Array): void;
}
export interface InstrumentDriver {
  /** Forget per-connection state (repeat filters and the like). */
  reset(): void;
  /** Find the instrument's characteristics, subscribe, set the writer. */
  attach(link: GattLink, slot: WriterSlot): Promise<{ canTakeShot: boolean }>;
  /** The command that fires the instrument, or `null` when none is known. */
  takeShot?(): Uint8Array | null;
  /** Called on a deliberate disconnect. */
  flush?(): void;
}
export interface InstrumentPlugin extends Plugin {
  readonly label: string;
  create(env: PluginEnv): InstrumentDriver;
}

export interface GattOptions {
  mode: 'auto' | 'capture';
  /** Capture mode: more service uuids to be allowed to reach. */
  services?: string[];
  anyDevice?: boolean;
  /** Waits between reconnect attempts, in ms. */
  retryWaits?: number[];
}

/** What a set of instruments knows about itself: who they are, how to ask for them, which one a device is. */
export interface InstrumentCatalog {
  registry: Registry<InstrumentPlugin>;
  request(o: GattOptions): DeviceRequest;
  /** `{id,label}` for a plugin, `{unsupported}` for a known but unbuilt instrument, `null` when it cannot be told. */
  identify(name: string | undefined, serviceUuids: string[]): { id: string; label: string } | { unsupported: string } | null;
}

/** Finds a required service, or throws. For plugins. */
export async function needService(link: GattLink, uuid: string): Promise<GattService> {
  const s = await link.service(uuid);
  if (!s) throw new Error(`no service ${uuid}`);
  return s;
}
/** Finds a required characteristic, or throws. For plugins. */
export async function needChar(service: GattService, uuid: string): Promise<GattChar> {
  const c = await service.characteristic(uuid);
  if (!c) throw new Error(`no characteristic ${uuid}`);
  return c;
}

/** The instruments' microcontrollers need a gap between frames: writes go one at a time, this far apart. */
const WRITE_GAP_MS = 100;

export class GattInstrument implements Instrument {
  name = 'Bluetooth instrument';
  canTakeShot = false;
  groupsLegs = true;
  /** The id of the plugin that turned out to be the instrument, once known. */
  kind: string | null = null;
  private device: GattDevice | null = null;
  private writer: GattChar | null = null;
  private withResponse = false;
  private active: InstrumentDriver | null = null;
  private readonly drivers = new Map<string, InstrumentDriver>();
  private readonly transport: GattTransport;
  private readonly catalog: InstrumentCatalog;
  private readonly events: LinkEvents;
  private readonly opts: GattOptions;
  private wanted = false;
  private queue: Promise<void> = Promise.resolve();

  constructor(transport: GattTransport, catalog: InstrumentCatalog, events: LinkEvents, opts: GattOptions) {
    this.transport = transport;
    this.catalog = catalog;
    this.events = events;
    this.opts = opts;
    this.groupsLegs = opts.mode !== 'capture';
    for (const p of catalog.registry.list()) this.drivers.set(p.id, p.create({ events, write: (b) => this.write(b) }));
  }

  async connect() {
    const why = this.transport.available();
    if (why !== null) {
      this.events.status('unsupported', why);
      return;
    }
    this.events.status('connecting');
    try {
      const dev = await this.transport.request(this.catalog.request(this.opts));
      if (!dev) {
        this.events.status('idle');
        return;
      }
      this.device = dev;
      this.wanted = true;
      dev.onDisconnect(() => void this.lost());
      await this.attach();
    } catch (e) {
      this.events.status('error', e instanceof Error ? e.message : String(e));
    }
  }

  disconnect() {
    this.wanted = false;
    this.active?.flush?.();
    this.device?.disconnect();
    this.events.status('idle');
  }

  /** Fires the instrument, as pressing its own button does (where that is known to work). */
  takeShot() {
    const bytes = this.active?.takeShot?.();
    if (bytes) this.write(bytes);
  }

  /** Queues a write: one at a time, with a gap, and never throwing (a lost ack is sent again by the instrument). */
  private write(data: Uint8Array) {
    this.queue = this.queue.then(async () => {
      const c = this.writer;
      if (!c) return;
      try {
        await c.write(data, this.withResponse); // a transport falls back to "with response" itself when the characteristic cannot do without
      } catch {
        /* nothing to do: see above */
      }
      await new Promise((r) => setTimeout(r, WRITE_GAP_MS));
    });
  }

  private async attach() {
    const link = await this.device!.connect();
    for (const d of this.drivers.values()) d.reset();
    this.writer = null;
    this.withResponse = false;
    this.canTakeShot = false;
    this.active = null;
    const services = await link.services();
    if (this.opts.mode === 'capture') {
      await this.attachCapture(services);
      this.name = this.device?.name || 'Bluetooth device';
      this.events.status('connected', this.name);
      return;
    }
    const found = this.catalog.identify(this.device?.name, services.map((s) => s.uuid));
    if (!found) throw new Error('This device offers none of the services of a supported instrument. Try "Show every Bluetooth device" under the capture settings, or capture its frames to find out what it sends.');
    if ('unsupported' in found) throw new Error(`${found.unsupported} is recognised but not supported yet.`);
    const driver = this.drivers.get(found.id);
    if (!driver) throw new Error(`No plugin for ${found.label}.`);
    this.kind = found.id;
    this.active = driver;
    const slot: WriterSlot = {
      use: (c, withResponse = false) => {
        this.writer = c;
        this.withResponse = withResponse;
      },
    };
    const done = await driver.attach(link, slot);
    this.canTakeShot = done.canTakeShot;
    this.name = this.device?.name ? `${found.label} ${this.device.name}` : found.label;
    this.events.status('connected', this.name);
  }

  /** Capture: every notifiable characteristic of every service reached, logged as hex. */
  private async attachCapture(services: GattService[]) {
    for (const service of services) {
      for (const c of await service.characteristics()) {
        this.events.frame(`found ${service.uuid} / ${c.uuid}: ${c.props.join(' ')}`, 'found');
        if (c.props.includes('read')) {
          try {
            this.events.frame(hex(await c.read()), c.uuid);
          } catch {
            /* some characteristics refuse a read: the log says so by saying nothing */
          }
        }
        if (c.props.includes('notify') || c.props.includes('indicate')) {
          await c.subscribe((b) => this.events.frame(hex(b), c.uuid));
        }
      }
    }
  }

  /** The link dropped (the instrument went out of range, or into a pocket): try again a few times, quietly. */
  private async lost() {
    this.writer = null;
    if (!this.wanted) return;
    this.events.status('lost', 'Reconnecting…');
    for (const wait of this.opts.retryWaits ?? [500, 1500, 4000, 8000]) {
      await new Promise((r) => setTimeout(r, wait));
      if (!this.wanted) return;
      try {
        await this.attach();
        return;
      } catch {
        /* try the next wait */
      }
    }
    this.events.status('lost', 'Connection lost. Press Connect to try again.');
  }
}
```

- [ ] **Step 4: Add script, run, grep, commit**

Add `"test:gatt": "node --experimental-strip-types tests/gatt.check.ts",` and append to `test`.
Run: `cd apps/web && npm run test:gatt` → exit 0.
Run: `grep -in 'x1\|sap\|bric' src/lib/instrument/gatt.ts` → no output.

```bash
git add apps/web/src/lib/instrument/gatt.ts apps/web/tests/gatt.check.ts apps/web/package.json
git commit -m "instrument: transport-neutral GATT layer, plugin interface and GattInstrument"
```

---

### Task 4: Instrument driver plugins and the default catalog

**Goal:** The X1, SAP5, SAP6, BRIC and "unknown Nordic UART" attach logic from `webble.ts` become five plugins plus one catalog.

**Files:**
- Create: `apps/web/src/lib/instrument/plugins/{x1,sap5,sap6,bric,nordic,index}.ts`
- Test: extend `apps/web/tests/gatt.check.ts` is NOT used; the regression test for these is `tests/webble.check.ts` after Task 5.

**Acceptance Criteria:**
- [ ] `defaultCatalog.registry.list()` has ids `x1,sap5,sap6,bric,nus`.
- [ ] `defaultCatalog.identify('CavwayX1-1', [])` → `{id:'x1',label:'Cavway X1'}`; `identify('DistoXBLE-1', [])` → `{unsupported:'DistoX BLE'}`; `identify('foo', [X1_SERVICE])` → `{id:'nus',...}`; `identify('foo', [])` → `null`.
- [ ] `ALL_SERVICES` is exported and equals the old list.

**Verify:** `cd apps/web && npx svelte-check` → 0 errors (runtime behaviour is covered by Task 5's `test:webble`).

**Steps:**

- [ ] **Step 1: x1.ts**

```ts
// apps/web/src/lib/instrument/plugins/x1.ts
// The Cavway X1: write on 0002, packets notified on 0003, each one acknowledged.
import { X1Command, X1_NOTIFY, X1_SERVICE, X1_WRITE, command } from '../cavway.ts';
import { X1Link } from '../link.ts';
import { needChar, needService, type InstrumentPlugin } from '../gatt.ts';

export const x1Plugin: InstrumentPlugin = {
  apiVersion: 1,
  id: 'x1',
  label: 'Cavway X1',
  create(env) {
    const link = new X1Link(env.events, (bytes) => env.write(bytes), 'x1');
    return {
      reset: () => link.reset(),
      async attach(gatt, slot) {
        const service = await needService(gatt, X1_SERVICE);
        slot.use(await needChar(service, X1_WRITE));
        const notify = await needChar(service, X1_NOTIFY);
        await notify.subscribe((b) => link.onFrame(b));
        return { canTakeShot: true };
      },
      takeShot: () => command(X1Command.TRIGGER),
    };
  },
};
```

- [ ] **Step 2: sap5.ts**

```ts
// apps/web/src/lib/instrument/plugins/sap5.ts
// The SAP5: 8-byte DistoX packets notified on 0002, nothing to acknowledge.
import { SAP5_NOTIFY, SAP5_SERVICE, SAP5_WRITE } from '../sap5.ts';
import { Sap5Link } from '../link.ts';
import { needChar, needService, type InstrumentPlugin } from '../gatt.ts';

export const sap5Plugin: InstrumentPlugin = {
  apiVersion: 1,
  id: 'sap5',
  label: 'SAP5',
  create(env) {
    const link = new Sap5Link(env.events, 'sap5');
    return {
      reset: () => link.reset(),
      async attach(gatt, slot) {
        const service = await needService(gatt, SAP5_SERVICE);
        await (await needChar(service, SAP5_NOTIFY)).subscribe((b) => link.onFrame(b));
        slot.use(await service.characteristic(SAP5_WRITE));
        return { canTakeShot: false };
      },
    };
  },
};
```

- [ ] **Step 3: sap6.ts**

```ts
// apps/web/src/lib/instrument/plugins/sap6.ts
// The SAP6 (CaveBLE): legs notified, each acknowledged with 0x55 plus its sequence bit.
import { CAVE_BLE_SERVICE, COMMAND_CHARACTERISTIC, Command, LEG_CHARACTERISTIC, NAME_CHARACTERISTIC } from '../caveble.ts';
import { LegLink } from '../link.ts';
import { needChar, needService, type InstrumentPlugin } from '../gatt.ts';

export const sap6Plugin: InstrumentPlugin = {
  apiVersion: 1,
  id: 'sap6',
  label: 'SAP6',
  create(env) {
    const link = new LegLink(env.events, (b) => env.write(Uint8Array.of(b)), 'sap6');
    return {
      reset: () => link.reset(),
      async attach(gatt, slot) {
        const service = await needService(gatt, CAVE_BLE_SERVICE);
        slot.use(await needChar(service, COMMAND_CHARACTERISTIC));
        try {
          const nameChar = await service.characteristic(NAME_CHARACTERISTIC);
          if (nameChar) env.events.frame(`protocol: ${new TextDecoder().decode(await nameChar.read())}`, 'name');
        } catch {
          /* the name is only for the log */
        }
        await (await needChar(service, LEG_CHARACTERISTIC)).subscribe((b) => link.onFrame(b));
        return { canTakeShot: true };
      },
      takeShot: () => Uint8Array.of(Command.TAKE_SHOT),
    };
  },
};
```

- [ ] **Step 4: bric.ts**

```ts
// apps/web/src/lib/instrument/plugins/bric.ts
// The BRIC4 and BRIC5: three indications make a shot; commands are ASCII words written with a response.
import { BRIC_CONTROL, BRIC_CONTROL_SERVICE, BRIC_ERRORS, BRIC_MEASURE_SERVICE, BRIC_META, BRIC_PRIMARY, BricCommand, commandBytes } from '../bric.ts';
import { BricLink } from '../link.ts';
import { needChar, needService, type InstrumentPlugin } from '../gatt.ts';

export const bricPlugin: InstrumentPlugin = {
  apiVersion: 1,
  id: 'bric',
  label: 'BRIC',
  create(env) {
    const link = new BricLink(env.events, 'bric');
    return {
      reset: () => link.reset(),
      flush: () => link.flush(),
      async attach(gatt, slot) {
        const service = await needService(gatt, BRIC_MEASURE_SERVICE);
        for (const [uuid, kind] of [[BRIC_PRIMARY, 'primary'], [BRIC_META, 'meta'], [BRIC_ERRORS, 'errors']] as const) {
          await (await needChar(service, uuid)).subscribe((b) => link.onFrame(kind, b));
        }
        try {
          const control = await needService(gatt, BRIC_CONTROL_SERVICE);
          slot.use(await needChar(control, BRIC_CONTROL), true);
          return { canTakeShot: true };
        } catch {
          return { canTakeShot: false }; // shots still arrive; it just cannot be told to fire
        }
      },
      takeShot: () => commandBytes(BricCommand.SHOT),
    };
  },
};
```

- [ ] **Step 5: nordic.ts** (an unknown name on Nordic UART: tell by packet length)

```ts
// apps/web/src/lib/instrument/plugins/nordic.ts
// A Nordic UART instrument whose name is not known: listen on both characteristics and tell by the packets
// (8 bytes: SAP5; longer: X1).
import { SAP5_NOTIFY } from '../sap5.ts';
import { X1Command, X1_NOTIFY, X1_SERVICE, X1_WRITE, command } from '../cavway.ts';
import { Sap5Link, X1Link } from '../link.ts';
import { needService, type InstrumentPlugin } from '../gatt.ts';

export const nordicPlugin: InstrumentPlugin = {
  apiVersion: 1,
  id: 'nus',
  label: 'Nordic UART instrument',
  create(env) {
    const x1 = new X1Link(env.events, (b) => env.write(b), 'x1');
    const sap5 = new Sap5Link(env.events, 'sap5');
    let sawX1 = false;
    const route = (b: Uint8Array) => {
      if (b.length === 8) sap5.onFrame(b, 'sap5');
      else {
        sawX1 = true; // a packet of an X1's length: that is what it is
        x1.onFrame(b);
      }
    };
    return {
      reset() {
        x1.reset();
        sap5.reset();
        sawX1 = false;
      },
      async attach(gatt, slot) {
        const service = await needService(gatt, X1_SERVICE);
        for (const uuid of [SAP5_NOTIFY, X1_NOTIFY]) {
          const c = await service.characteristic(uuid);
          if (c && (c.props.includes('notify') || c.props.includes('indicate'))) await c.subscribe(route);
        }
        slot.use(await service.characteristic(X1_WRITE));
        return { canTakeShot: false };
      },
      takeShot: () => (sawX1 ? command(X1Command.TRIGGER) : null),
    };
  },
};
```

- [ ] **Step 6: index.ts**

```ts
// apps/web/src/lib/instrument/plugins/index.ts
// The instruments this build knows. Adding an instrument is: write a plugin beside these, add a name row to
// `identify.ts` if it advertises a recognisable name, and register it below. The core (gatt.ts) names none.
import { Registry } from '../../plugin.ts';
import { CAVE_BLE_SERVICE } from '../caveble.ts';
import { X1_SERVICE } from '../cavway.ts';
import { BATTERY_SERVICE, BRIC_CONTROL_SERVICE, BRIC_MEASURE_SERVICE, DEVICE_INFO_SERVICE } from '../bric.ts';
import { NAMES, hasNordicUart, identify } from '../identify.ts';
import type { GattOptions, InstrumentCatalog, InstrumentPlugin } from '../gatt.ts';
import { bricPlugin } from './bric.ts';
import { nordicPlugin } from './nordic.ts';
import { sap5Plugin } from './sap5.ts';
import { sap6Plugin } from './sap6.ts';
import { x1Plugin } from './x1.ts';

/** Every service the supported instruments use. A browser only lets a page reach services it named when asking, so all of them are named. */
export const ALL_SERVICES = [X1_SERVICE, CAVE_BLE_SERVICE, BRIC_MEASURE_SERVICE, BRIC_CONTROL_SERVICE, BATTERY_SERVICE, DEVICE_INFO_SERVICE];

export const instruments = new Registry<InstrumentPlugin>('instruments', 1);
for (const p of [x1Plugin, sap5Plugin, sap6Plugin, bricPlugin, nordicPlugin]) instruments.register(p);

export const defaultCatalog: InstrumentCatalog = {
  registry: instruments,
  request: (o: GattOptions) => ({
    anyDevice: o.mode === 'capture' || !!o.anyDevice,
    namePrefixes: NAMES.map((n) => n.prefix),
    filterServices: [CAVE_BLE_SERVICE, BRIC_MEASURE_SERVICE],
    reach: [...ALL_SERVICES, ...(o.services ?? [])],
  }),
  identify(name, serviceUuids) {
    const found = identify(name, serviceUuids);
    if (found) return found.kind === 'unsupported' ? { unsupported: found.label } : { id: found.kind, label: found.label };
    return hasNordicUart(serviceUuids) ? { id: 'nus', label: 'Nordic UART instrument' } : null;
  },
};
```

- [ ] **Step 7: Check types and commit**

Run: `cd apps/web && npx svelte-check` → 0 errors.

```bash
git add apps/web/src/lib/instrument/plugins
git commit -m "instrument: X1, SAP5, SAP6, BRIC and Nordic plugins and the default catalog"
```

---

### Task 5: Move `WebBleInstrument` onto the neutral layer (no behaviour change)

**Goal:** `webble.ts` becomes only a Web Bluetooth `GattTransport`; the existing 249-line `tests/webble.check.ts` passes unchanged, proving the refactor.

**Files:**
- Modify: `apps/web/src/lib/instrument/webble.ts` (replace whole file)
- Modify: `apps/web/src/lib/survey.svelte.ts` (no change expected; confirm it compiles)

**Acceptance Criteria:**
- [ ] `npm run test:webble`, `test:instruments`, `test:x1session`, `test:cavway` all pass unchanged.
- [ ] `WebBleInstrument`, `webBluetoothAvailable` and `ALL_SERVICES` are still exported from `webble.ts`.
- [ ] `npx svelte-check` reports 0 errors.

**Verify:** `cd apps/web && npm run test:webble && npm run test:instruments && npx svelte-check` → all exit 0.

**Steps:**

- [ ] **Step 1: Run the existing test as the baseline**

Run: `cd apps/web && npm run test:webble` → exit 0 (before the change).

- [ ] **Step 2: Replace `webble.ts`**

```ts
// apps/web/src/lib/instrument/webble.ts
// Web Bluetooth transport. Chromium browsers have it, and so does Bluefy on an iPad; Safari does not. This file is
// only the radio: finding a device in the browser's chooser and presenting its services and characteristics through
// the neutral GATT types. Which instrument it is, and how to talk to it, is the plugins' business (plugins/) and
// the connect/reconnect/write-queue logic is `gatt.ts`'s, shared with the iPhone app's native transport.

import { GattInstrument, type DeviceRequest, type GattChar, type GattDevice, type GattLink, type GattOptions, type GattService, type GattTransport } from './gatt.ts';
import { ALL_SERVICES, defaultCatalog } from './plugins/index.ts';
import type { LinkEvents } from './types.ts';

export { ALL_SERVICES };

// The Web Bluetooth types are not in the DOM lib this project builds against: only what is used.
interface Gatt {
  connected: boolean;
  connect(): Promise<Gatt>;
  disconnect(): void;
  getPrimaryServices(): Promise<WebService[]>;
  getPrimaryService(uuid: string): Promise<WebService>;
}
interface WebService {
  uuid: string;
  getCharacteristics(): Promise<WebChar[]>;
  getCharacteristic(uuid: string): Promise<WebChar>;
}
interface WebChar {
  uuid: string;
  value?: DataView;
  properties: { notify: boolean; indicate: boolean; read: boolean; write?: boolean; writeWithoutResponse?: boolean };
  startNotifications(): Promise<WebChar>;
  readValue(): Promise<DataView>;
  writeValueWithoutResponse?(v: ArrayBufferView): Promise<void>;
  writeValue(v: ArrayBufferView): Promise<void>;
  addEventListener(type: 'characteristicvaluechanged', l: (e: Event) => void): void;
}
interface BtDevice {
  name?: string;
  gatt?: Gatt;
  addEventListener(type: 'gattserverdisconnected', l: () => void): void;
}
interface BtApi {
  requestDevice(o: unknown): Promise<BtDevice>;
}

const api = (): BtApi | undefined => (navigator as unknown as { bluetooth?: BtApi }).bluetooth;

/** True when this browser can talk to Bluetooth devices from a page. */
export const webBluetoothAvailable = (): boolean => api() !== undefined;

const bytesOf = (v: DataView) => new Uint8Array(v.buffer, v.byteOffset, v.byteLength);

class WebGattChar implements GattChar {
  readonly uuid: string;
  readonly props: string[];
  private readonly c: WebChar;
  constructor(c: WebChar) {
    this.c = c;
    this.uuid = c.uuid;
    this.props = Object.entries(c.properties).filter(([, on]) => on).map(([k]) => k);
  }
  async subscribe(cb: (bytes: Uint8Array) => void) {
    this.c.addEventListener('characteristicvaluechanged', (e) => {
      const v = (e.target as unknown as WebChar).value;
      if (v) cb(bytesOf(v));
    });
    await this.c.startNotifications(); // these may indicate; the browser enables whichever the instrument offers
  }
  async read() {
    return bytesOf(await this.c.readValue());
  }
  async write(data: Uint8Array, withResponse: boolean) {
    if (!withResponse && this.c.writeValueWithoutResponse) await this.c.writeValueWithoutResponse(data);
    else await this.c.writeValue(data);
  }
}
class WebGattService implements GattService {
  readonly uuid: string;
  private readonly s: WebService;
  constructor(s: WebService) {
    this.s = s;
    this.uuid = s.uuid;
  }
  async characteristics() {
    return (await this.s.getCharacteristics()).map((c) => new WebGattChar(c));
  }
  async characteristic(uuid: string) {
    try {
      return new WebGattChar(await this.s.getCharacteristic(uuid));
    } catch {
      return null;
    }
  }
}
class WebGattLink implements GattLink {
  private readonly g: Gatt;
  constructor(g: Gatt) {
    this.g = g;
  }
  async services() {
    return (await this.g.getPrimaryServices()).map((s) => new WebGattService(s));
  }
  async service(uuid: string) {
    try {
      return new WebGattService(await this.g.getPrimaryService(uuid));
    } catch {
      return null;
    }
  }
}
class WebGattDevice implements GattDevice {
  readonly name?: string;
  private readonly d: BtDevice;
  constructor(d: BtDevice) {
    this.d = d;
    this.name = d.name;
  }
  async connect() {
    return new WebGattLink(await this.d.gatt!.connect());
  }
  disconnect() {
    this.d.gatt?.disconnect();
  }
  onDisconnect(l: () => void) {
    this.d.addEventListener('gattserverdisconnected', l);
  }
}

export const webTransport: GattTransport = {
  available: () => (api() ? null : 'This browser has no Web Bluetooth. On an iPad, open CaveCAD in the Bluefy browser.'),
  async request(r: DeviceRequest) {
    try {
      const chooser = r.anyDevice
        ? { acceptAllDevices: true, optionalServices: r.reach }
        : { filters: [...r.namePrefixes.map((namePrefix) => ({ namePrefix })), ...r.filterServices.map((s) => ({ services: [s] }))], optionalServices: r.reach };
      return new WebGattDevice(await api()!.requestDevice(chooser));
    } catch (e) {
      // The person closing the chooser is not an error worth shouting about.
      const msg = e instanceof Error ? e.message : String(e);
      if (/cancel|chosen/i.test(msg)) return null;
      throw e;
    }
  },
};

export type WebBleOptions = Omit<GattOptions, 'retryWaits'>;

/** The Web Bluetooth instrument: the shared connect logic over the browser's radio. */
export class WebBleInstrument extends GattInstrument {
  constructor(events: LinkEvents, opts: WebBleOptions) {
    super(webTransport, defaultCatalog, events, opts);
  }
}
```

- [ ] **Step 3: Run the regression tests**

Run: `cd apps/web && npm run test:webble && npm run test:instruments && npm run test:x1session && npx svelte-check`
Expected: all pass. If a webble assertion fails, compare with the old `attach*` in `git show HEAD:apps/web/src/lib/instrument/webble.ts` and fix the plugin that differs; do NOT edit `webble.check.ts`.

- [ ] **Step 4: Commit**

```bash
git add apps/web/src/lib/instrument/webble.ts
git commit -m "webble: reduced to the Web Bluetooth radio over the shared GattInstrument and plugins"
```

---

### Task 6: Native BLE transport (`NativeBleInstrument`)

**Goal:** The same `GattInstrument` over the host app's `ble` capability, proven against the shared fixtures and an X1 packet.

**Files:**
- Create: `apps/web/src/lib/instrument/native-ble.ts`
- Test: `apps/web/tests/nativeble.check.ts`
- Modify: `apps/web/package.json`

**Acceptance Criteria:**
- [ ] With a fake host answering per `ble-session.json`'s shapes, `NativeBleInstrument.connect()` ends `connected`, and an X1 packet delivered as a `value` event becomes a `Reading` and is acknowledged by a `write` call.
- [ ] A `pick` failure `permission` is reported as `error` with the word "Bluetooth permission" in the detail.
- [ ] `native-ble.ts` makes no `navigator.bluetooth` reference.

**Verify:** `cd apps/web && npm run test:nativeble` → exit 0.

**Steps:**

- [ ] **Step 1: Write the failing test**

```ts
// apps/web/tests/nativeble.check.ts
import { NativeBleInstrument } from '../src/lib/instrument/native-ble.ts';
import { X1_NOTIFY, X1_SERVICE, X1_WRITE, encodePacket } from '../src/lib/instrument/cavway.ts';
import { hex } from '../src/lib/instrument/caveble.ts';
import { resetNativeForTests } from '../src/lib/native.ts';
import type { LinkEvents, LinkStatus, Reading } from '../src/lib/instrument/types.ts';

let bad = 0;
const ok = (c: boolean, m: string) => { if (!c) { bad++; console.log('FAIL', m); } };
const sleep = (ms: number) => new Promise((r) => setTimeout(r, ms));
const g = globalThis as unknown as Record<string, unknown>;
const receive = () => g.__cavecadNative as (json: string) => void;

// A fake host: answers ble calls like the Swift/Kotlin side would.
function host(opts: { pickError?: string } = {}) {
  resetNativeForTests();
  const log: { type: string; data: Record<string, unknown> }[] = [];
  g.CaveCADNative = {
    postMessage: (s: string) => {
      const m = JSON.parse(s) as { ns: string; type: string; id?: number; data: Record<string, unknown> };
      log.push({ type: m.type, data: m.data });
      const reply = (data: unknown) => queueMicrotask(() => receive()(JSON.stringify({ ns: 'ble', id: m.id, ok: true, data })));
      if (m.type === 'pick') {
        if (opts.pickError) queueMicrotask(() => receive()(JSON.stringify({ ns: 'ble', id: m.id, ok: false, error: opts.pickError })));
        else reply({ deviceId: 'D1', name: 'CavwayX1-1' });
      } else if (m.type === 'connect') {
        reply({ deviceId: 'D1', services: [{ uuid: X1_SERVICE, chars: [{ uuid: X1_WRITE, props: ['write', 'writeNoResponse'] }, { uuid: X1_NOTIFY, props: ['notify'] }] }] });
      } else reply({});
    },
  };
  const statuses: { s: LinkStatus; d: string }[] = [];
  const readings: Reading[] = [];
  const ev: LinkEvents = { status: (s, d = '') => statuses.push({ s, d }), frame: () => {}, reading: (r) => readings.push(r) };
  return { log, statuses, readings, inst: new NativeBleInstrument(ev, { mode: 'auto' }) };
}

const h = host();
await h.inst.connect();
ok(h.statuses.at(-1)?.s === 'connected', 'connected through the host app');
ok(h.log[0].type === 'pick' && (h.log[0].data.namePrefixes as string[]).includes('CavwayX1-'), 'the pick request carries the instrument name prefixes');
ok(h.log.some((c) => c.type === 'subscribe' && c.data.char === X1_NOTIFY), 'the X1 notify characteristic was subscribed');
receive()(JSON.stringify({ ns: 'ble', type: 'value', data: { deviceId: 'D1', service: X1_SERVICE, char: X1_NOTIFY, hex: hex(encodePacket({ distance: 4.25, azimuth: 120, inclination: 5, leg: false, time: 7 })) } }));
await sleep(250);
ok(h.readings.length === 1 && Math.abs(h.readings[0].distance - 4.25) < 1e-3, 'an X1 packet from the host becomes a reading');
ok(h.log.some((c) => c.type === 'write' && c.data.char === X1_WRITE && c.data.response === false), 'and is acknowledged with a write to the X1 write characteristic');
receive()(JSON.stringify({ ns: 'ble', type: 'value', data: { deviceId: 'OTHER', service: X1_SERVICE, char: X1_NOTIFY, hex: '00' } }));
ok(h.readings.length === 1, 'a value from another device is ignored');

const p = host({ pickError: 'permission' });
await p.inst.connect();
ok(p.statuses.at(-1)?.s === 'error' && /Bluetooth permission/.test(p.statuses.at(-1)?.d ?? ''), 'a refused permission is explained');
process.exit(bad ? 1 : 0);
```

- [ ] **Step 2: Run to confirm it fails** (`native-ble.ts` missing).

- [ ] **Step 3: Implement**

```ts
// apps/web/src/lib/instrument/native-ble.ts
// The iPhone (and later Android) app's radio, reached over the `ble` capability of the native bridge
// (docs/NATIVE-BRIDGE.md). The host does the scanning, connecting and service discovery; this file presents the
// result through the neutral GATT types so the same plugins and `GattInstrument` run unchanged.

import { capability, type Capability } from '../native.ts';
import { GattInstrument, type DeviceRequest, type GattChar, type GattDevice, type GattLink, type GattOptions, type GattService, type GattTransport } from './gatt.ts';
import { defaultCatalog } from './plugins/index.ts';
import type { LinkEvents } from './types.ts';

interface Tree {
  deviceId: string;
  services: { uuid: string; chars: { uuid: string; props: string[] }[] }[];
}

const toHex = (b: Uint8Array) => Array.from(b, (x) => x.toString(16).padStart(2, '0')).join('');
const fromHex = (h: string) => Uint8Array.from(h.match(/../g) ?? [], (x) => parseInt(x, 16));

const WORDS: Record<string, string> = {
  permission: 'Bluetooth permission was refused. Allow Bluetooth for CaveCAD in Settings.',
  'location-off': 'Turn Location on: Android needs it to find Bluetooth devices.',
  'bluetooth-off': 'Bluetooth is off. Turn it on and try again.',
  unsupported: 'This device has no Bluetooth Low Energy.',
};

class NativeChar implements GattChar {
  readonly uuid: string;
  readonly props: string[];
  private readonly ble: Capability;
  private readonly deviceId: string;
  private readonly service: string;
  private readonly values: Map<string, (b: Uint8Array) => void>;
  constructor(ble: Capability, deviceId: string, service: string, uuid: string, props: string[], values: Map<string, (b: Uint8Array) => void>) {
    this.ble = ble;
    this.deviceId = deviceId;
    this.service = service;
    this.uuid = uuid;
    this.props = props;
    this.values = values;
  }
  async subscribe(cb: (b: Uint8Array) => void) {
    this.values.set(`${this.service}/${this.uuid}`, cb);
    await this.ble.call('subscribe', { deviceId: this.deviceId, service: this.service, char: this.uuid });
  }
  async read() {
    const r = await this.ble.call<{ hex: string }>('read', { deviceId: this.deviceId, service: this.service, char: this.uuid });
    return fromHex(r.hex);
  }
  async write(data: Uint8Array, withResponse: boolean) {
    await this.ble.call('write', { deviceId: this.deviceId, service: this.service, char: this.uuid, hex: toHex(data), response: withResponse });
  }
}

class NativeService implements GattService {
  readonly uuid: string;
  private readonly chars: NativeChar[];
  constructor(uuid: string, chars: NativeChar[]) {
    this.uuid = uuid;
    this.chars = chars;
  }
  async characteristics() {
    return this.chars;
  }
  async characteristic(uuid: string) {
    return this.chars.find((c) => c.uuid === uuid) ?? null;
  }
}

class NativeLink implements GattLink {
  private readonly list: NativeService[];
  constructor(list: NativeService[]) {
    this.list = list;
  }
  async services() {
    return this.list;
  }
  async service(uuid: string) {
    return this.list.find((s) => s.uuid === uuid) ?? null;
  }
}

class NativeDevice implements GattDevice {
  readonly name?: string;
  private readonly ble: Capability;
  private readonly id: string;
  private readonly values = new Map<string, (b: Uint8Array) => void>();
  private lost: (() => void) | null = null;
  private off: (() => void) | null = null;
  constructor(ble: Capability, id: string, name?: string) {
    this.ble = ble;
    this.id = id;
    this.name = name;
  }
  async connect() {
    const tree = await this.ble.call<Tree>('connect', { deviceId: this.id });
    this.off?.();
    this.off = this.ble.on((type, data) => {
      const d = data as { deviceId: string; service?: string; char?: string; hex?: string };
      if (d.deviceId !== this.id) return;
      if (type === 'value') this.values.get(`${d.service}/${d.char}`)?.(fromHex(d.hex ?? ''));
      else if (type === 'disconnected') this.lost?.();
    });
    return new NativeLink(tree.services.map((s) => new NativeService(s.uuid, s.chars.map((c) => new NativeChar(this.ble, this.id, s.uuid, c.uuid, c.props, this.values)))));
  }
  disconnect() {
    this.ble.send('disconnect', { deviceId: this.id });
    this.off?.();
    this.off = null;
  }
  onDisconnect(l: () => void) {
    this.lost = l;
  }
}

export const nativeTransport: GattTransport = {
  available: () => (capability('ble').available() ? null : 'Bluetooth is only available in the CaveCAD app.'),
  async request(r: DeviceRequest) {
    const ble = capability('ble');
    try {
      const picked = await ble.call<{ deviceId: string; name?: string } | null>('pick', r);
      return picked ? new NativeDevice(ble, picked.deviceId, picked.name) : null;
    } catch (e) {
      const code = e instanceof Error ? e.message : String(e);
      throw new Error(WORDS[code] ?? code);
    }
  },
};

export type NativeBleOptions = Omit<GattOptions, 'retryWaits'>;

/** The instrument over the host app's radio. */
export class NativeBleInstrument extends GattInstrument {
  constructor(events: LinkEvents, opts: NativeBleOptions) {
    super(nativeTransport, defaultCatalog, events, opts);
  }
}
```

- [ ] **Step 4: Add script, run, commit**

Add `"test:nativeble": "node --experimental-strip-types tests/nativeble.check.ts",`; append to `test`.
Run: `cd apps/web && npm run test:nativeble` → exit 0. Run: `grep -n 'navigator' src/lib/instrument/native-ble.ts` → no output.

```bash
git add apps/web/src/lib/instrument/native-ble.ts apps/web/tests/nativeble.check.ts apps/web/package.json
git commit -m "instrument: NativeBleInstrument over the host app's ble capability"
```

---

### Task 7: Choose the transport; screens registry; `?shell=app` mode

**Goal:** In the app the Survey connects through the native radio; the web mounts one registered screen full-screen instead of the dockview workspace; the host is told which tabs exist.

**Files:**
- Create: `apps/web/src/lib/shell.ts`, `apps/web/src/lib/screens.ts`, `apps/web/src/components/PhoneShell.svelte`
- Test: `apps/web/tests/screens.check.ts`
- Modify: `apps/web/src/App.svelte`, `apps/web/index.html`, `apps/web/src/lib/survey.svelte.ts` (line ~330, the `new WebBleInstrument(...)`), `apps/web/package.json`

**Acceptance Criteria:**
- [ ] `shellMode('?shell=app')` is `'app'`; `shellMode('')` is `'desktop'`.
- [ ] A stub screen registered in `SCREENS` appears in `screenList()` sorted by `order`; `phone: false` ones are excluded.
- [ ] `index.html` has `viewport-fit=cover`, `apple-mobile-web-app-capable`, and the viewport disables user zoom.
- [ ] In the browser at `http://localhost:5173/?shell=app` no ribbon, dockview or footer is mounted and the Sketch screen fills the window.
- [ ] `survey.svelte.ts` uses `NativeBleInstrument` when `isNative()` else `WebBleInstrument`.

**Verify:** `cd apps/web && npm run test:screens && npx svelte-check` → exit 0.

**Steps:**

- [ ] **Step 1: Write the failing test**

```ts
// apps/web/tests/screens.check.ts
import { shellMode } from '../src/lib/shell.ts';
import { SCREENS, screenList } from '../src/lib/screens.ts';

let bad = 0;
const ok = (c: boolean, m: string) => { if (!c) { bad++; console.log('FAIL', m); } };
ok(shellMode('?shell=app') === 'app', 'the app shell is chosen by ?shell=app');
ok(shellMode('?x=1&shell=app') === 'app', 'wherever it is in the query');
ok(shellMode('') === 'desktop' && shellMode('?shell=other') === 'desktop', 'anything else is the desktop');

const stub = { id: 'stub-b', apiVersion: 1, title: 'B', icon: 'more', order: 20, phone: true, component: null as never };
SCREENS.register({ ...stub, id: 'stub-a', title: 'A', order: 10 });
SCREENS.register(stub);
SCREENS.register({ ...stub, id: 'stub-desk', phone: false, order: 1 });
const ids = screenList().filter((s) => s.id.startsWith('stub')).map((s) => s.id);
ok(ids.join() === 'stub-a,stub-b', 'phone screens are listed by order, desktop-only ones left out');
process.exit(bad ? 1 : 0);
```

- [ ] **Step 2: Run to confirm it fails** (modules missing).

- [ ] **Step 3: Implement `shell.ts` and `screens.ts`**

```ts
// apps/web/src/lib/shell.ts
// Which way this page is laid out: the desktop workspace (ribbon + dockview), or the phone app's one-panel shell.
export type ShellMode = 'desktop' | 'app';

/** `?shell=app` selects the app shell (the host app loads the bundle with it); anything else is the desktop layout. */
export function shellMode(search: string = typeof location === 'undefined' ? '' : location.search): ShellMode {
  return new URLSearchParams(search).get('shell') === 'app' ? 'app' : 'desktop';
}
```

```ts
// apps/web/src/lib/screens.ts
// The phone app's tabs. Add a tab by registering a screen here: the host app builds its tab bar from
// `screenList()`, which the web sends it at start-up, so no native code changes. A screen is a Svelte
// component shown full-screen; it brings its own toolbar.
import type { Component } from 'svelte';
import { Registry, type Plugin } from './plugin.ts';

export interface ScreenPlugin extends Plugin {
  readonly title: string;
  /** A semantic icon name the host maps to its own symbol: survey, sketch, notebook, caves, more. */
  readonly icon: string;
  /** Tab order, low first. */
  readonly order: number;
  /** False for screens only the desktop shows. */
  readonly phone: boolean;
  readonly component: Component;
}

export const SCREENS = new Registry<ScreenPlugin>('screens', 1);

/** The screens the phone shows, in tab order. */
export const screenList = (): ScreenPlugin[] => SCREENS.list().filter((s) => s.phone).sort((a, b) => a.order - b.order);
```

- [ ] **Step 4: `index.html` meta, `PhoneShell.svelte`, `App.svelte` branch**

In `apps/web/index.html` replace the viewport meta and add two:

```html
    <meta name="viewport" content="width=device-width, initial-scale=1.0, maximum-scale=1.0, user-scalable=no, viewport-fit=cover" />
    <meta name="apple-mobile-web-app-capable" content="yes" />
    <meta name="mobile-web-app-capable" content="yes" />
```

```svelte
<!-- apps/web/src/components/PhoneShell.svelte -->
<script lang="ts">
  // The phone app's page: ONE registered screen, full-bleed, inside the safe area. The host app's tab bar picks
  // which (`app.showScreen`); the web tells the host which tabs exist (`screens.list`). No ribbon, no dockview.
  import { onMount } from 'svelte';
  import { capability } from '../lib/native';
  import { screenList } from '../lib/screens';
  import { engine, loadEngine } from '../lib/engine';

  const screens = screenList();
  let current = $state(screens[0]?.id ?? '');
  const Screen = $derived(screens.find((s) => s.id === current)?.component);
  let failed = $state('');

  onMount(() => {
    const app = capability('app');
    const off = app.on((type, data) => {
      if (type === 'showScreen') current = (data as { id: string }).id;
    });
    capability('screens').send('list', screens.map((s) => ({ id: s.id, title: s.title, icon: s.icon })));
    loadEngine().catch((e) => (failed = String(e)));
    return off;
  });
</script>

<div class="phone">
  {#if failed}<p class="err">Engine failed to load: {failed}</p>
  {:else if Screen}<Screen />{/if}
</div>

<style>
  .phone { position: fixed; inset: 0; padding: env(safe-area-inset-top) env(safe-area-inset-right) 0 env(safe-area-inset-left); background: var(--bg); overflow: hidden; touch-action: none; -webkit-user-select: none; user-select: none; -webkit-touch-callout: none; }
  .err { color: var(--danger); margin: 16px; }
</style>
```

In `App.svelte`: import `shellMode` and `PhoneShell`; wrap the desktop markup:

```svelte
<script lang="ts">
  import PhoneShell from './components/PhoneShell.svelte';
  import { shellMode } from './lib/shell';
  const app = shellMode() === 'app';
  // ... existing script unchanged, but guard the dock: only initWorkspace(host) when !app
</script>

{#if app}
  <PhoneShell />
{:else}
  <div class="shell"> ...existing desktop markup unchanged... </div>
{/if}
```

and in `onMount`, change `const teardown = initWorkspace(host);` to `const teardown = app ? () => {} : initWorkspace(host);`. Keep `installDiagnostics`, `loadShelf`, autosave and the effects (they apply to the app too).

- [ ] **Step 5: Choose the transport in `survey.svelte.ts`**

Replace `import { WebBleInstrument } from './instrument/webble';` with:

```ts
import { WebBleInstrument } from './instrument/webble';
import { NativeBleInstrument } from './instrument/native-ble';
import { isNative } from './native';
```
and at the `new WebBleInstrument(events, {...})` line:

```ts
    const Radio = isNative() ? NativeBleInstrument : WebBleInstrument;
    instrument = new Radio(events, { mode: kind === 'capture' ? 'capture' : 'auto', services: options.services, anyDevice: options.anyDevice });
```

- [ ] **Step 6: Run**

Add `"test:screens"` script (+ append to `test`). Run: `cd apps/web && npm run test:screens && npx svelte-check` → exit 0, 0 errors.

- [ ] **Step 7: Look at it**

Run `cd apps/web && npm run dev`, open `http://localhost:5173/?shell=app` in the built-in browser at the 390×844 viewport (`resize_window` mobile preset). Expected: blank shell (screens not registered yet; no ribbon/footer). Full check comes in Task 8.

- [ ] **Step 8: Commit**

```bash
git add apps/web/src/lib/shell.ts apps/web/src/lib/screens.ts apps/web/src/components/PhoneShell.svelte apps/web/src/App.svelte apps/web/index.html apps/web/src/lib/survey.svelte.ts apps/web/tests/screens.check.ts apps/web/package.json
git commit -m "web: ?shell=app one-panel shell, screens registry, native radio chosen in the app"
```

---

### Task 8: The Sketch screen (panes, tool strip, undo/redo, options sheet)

**Goal:** A phone Sketch screen: Map/Profile/Cross Section switch mounting the app's real MapPanel, ProfilePanel and SectionPanel (the same ones the desktop dock uses; SketchPane is not used because it belongs to the survey-sketchpad harness and only draws from `sketch.setSource()`, which the real app never calls), a floating tool strip fed by the engine's tool groups, per-pane undo/redo, and the running command's options in a bottom sheet with a Done button.

**Files:**
- Create: `apps/web/src/components/PhoneSketch.svelte`, `PhoneToolStrip.svelte`, `PhoneSheet.svelte`
- Modify: `apps/web/src/lib/screens.ts` consumers: create `apps/web/src/lib/screens-default.ts` registering screens; import it in `main.ts`
- Modify: `apps/web/src/app.css` (phone-only rules)

**Acceptance Criteria:**
- [ ] At 390×844 with `?shell=app`, Pitfall Cave (open from the existing shelf/sample) shows the Map panel full-bleed with a segmented Map/Profile/Cross Section switch, a tool strip, and undo/redo buttons ≥ 44px.
- [ ] Picking a tool shows its options in a bottom sheet (via `optionsFor(cave.tool)`/`ContextOptions`) with a Done button that puts the tool down (`cave.tool = ''`); Escape also does.
- [ ] Undo/redo call `PanelUndo` with the active pane's scope (`PANE_SCOPE[pane]`), never another pane's.
- [ ] One finger draws with a tool, two fingers pan/pinch (existing `touch.ts` behaviour is untouched).
- [ ] Plumbline Pit also renders in all three panes.

**Verify:** `cd apps/web && npx svelte-check` → 0 errors; plus the visual check below.

**Steps:**

- [ ] **Step 1: `PhoneSheet.svelte`**

```svelte
<!-- apps/web/src/components/PhoneSheet.svelte -->
<script lang="ts">
  // A bottom sheet: content slides up from the bottom edge above the safe area, with a Done button. For a
  // running command's options on the phone (the ribbon's contextual tab does this on the desktop).
  import type { Snippet } from 'svelte';
  let { title, onDone, children }: { title: string; onDone: () => void; children: Snippet } = $props();
</script>

<div class="sheet" role="dialog" aria-label={title}>
  <header><strong>{title}</strong><button class="done" onclick={onDone}>Done</button></header>
  <div class="body">{@render children()}</div>
</div>

<style>
  .sheet { position: absolute; left: 0; right: 0; bottom: 0; max-height: 45%; display: flex; flex-direction: column; background: var(--panel); border-top: 1px solid var(--line); border-radius: 14px 14px 0 0; padding-bottom: env(safe-area-inset-bottom); box-shadow: 0 -6px 20px rgba(0,0,0,.25); z-index: 20; }
  header { display: flex; align-items: center; justify-content: space-between; padding: 10px 14px; }
  .done { min-height: 44px; min-width: 72px; border: 0; border-radius: var(--radius); background: var(--accent); color: #fff; font-weight: 600; }
  .body { overflow: auto; padding: 0 14px 12px; }
</style>
```

- [ ] **Step 2: `PhoneToolStrip.svelte`** (reuses `engine.drawToolGroups()` and `setTool`, as `DrawTools.svelte` does)

```svelte
<!-- apps/web/src/components/PhoneToolStrip.svelte -->
<script lang="ts">
  // The drawing tools as a horizontally scrolling strip of 44pt buttons. Same tools and same state as the
  // desktop Draw tab (`cave.tool`, `setTool`): picking one again puts it down.
  import { cave, setTool } from '../lib/cave.svelte';
  import { engine, loadEngine, type TypeStyle } from '../lib/engine';

  let tools = $state<TypeStyle[]>([]);
  loadEngine().then(() => (tools = engine.drawToolGroups().flatMap((g) => g.tools)));
</script>

<div class="strip" role="group" aria-label="Drawing tools">
  {#each tools as t}
    <button class="tool" class:pressed={cave.tool === t.key} aria-pressed={cave.tool === t.key} onclick={() => setTool(t.key)}>{t.label}</button>
  {/each}
</div>

<style>
  .strip { display: flex; gap: 6px; overflow-x: auto; padding: 8px 10px; background: var(--panel); border-bottom: 1px solid var(--line); scrollbar-width: none; touch-action: pan-x; }
  .tool { flex: none; min-height: 44px; min-width: 56px; padding: 0 12px; border: 1px solid var(--line); border-radius: var(--radius); background: var(--panel-2); color: var(--text); font-size: 14px; }
  .tool.pressed { background: var(--accent-bg); border-color: var(--accent); color: var(--accent); }
</style>
```

- [ ] **Step 3: `PhoneSketch.svelte`**

```svelte
<!-- apps/web/src/components/PhoneSketch.svelte -->
<script lang="ts">
  // The Sketch tab: the app's own Map, Profile and Cross Section panels (the same ones the desktop dock mounts),
  // drawn on with finger or pen. SketchPane is not used: it belongs to the survey-sketchpad harness and draws only
  // from sketch.setSource(), which the real app never calls. This adds only the phone chrome around the panels.
  // The panels each carry their own undo/redo pair in their toolbar; it is hidden here (see .canvas) so the phone
  // shows just the big pair in the bar.
  import PanelUndo from './PanelUndo.svelte';
  import PhoneSheet from './PhoneSheet.svelte';
  import PhoneToolStrip from './PhoneToolStrip.svelte';
  import ContextOptions from './ContextOptions.svelte';
  import MapPanel from '../panels/MapPanel.svelte';
  import ProfilePanel from '../panels/ProfilePanel.svelte';
  import SectionPanel from '../panels/SectionPanel.svelte';
  import { cave } from '../lib/cave.svelte';
  import { optionsFor } from '../lib/commands';
  import type { Scope } from '../lib/engine';

  type View = 'map' | 'profile' | 'section';
  const VIEWS: { id: View & Scope; title: string }[] = [
    { id: 'map', title: 'Map' },
    { id: 'profile', title: 'Profile' },
    { id: 'section', title: 'Cross Section' },
  ];
  let view = $state<View>('map');
  const current = $derived(VIEWS.find((v) => v.id === view)!);
  const hasOptions = $derived(cave.tool !== '' && optionsFor(cave.tool).length > 0);
  const done = () => (cave.tool = '');
  const onKey = (e: KeyboardEvent) => { if (e.key === 'Escape') done(); };
</script>

<svelte:window onkeydown={onKey} />

<div class="sketch">
  <PhoneToolStrip />
  <div class="bar">
    <div class="seg" role="tablist">
      {#each VIEWS as v}
        <button role="tab" aria-selected={view === v.id} class:on={view === v.id} onclick={() => (view = v.id)}>{v.title}</button>
      {/each}
    </div>
    <div class="undo"><PanelUndo scope={current.id} label={current.title} /></div>
  </div>
  <div class="canvas">
    {#key view}
      {#if view === 'map'}<MapPanel />{:else if view === 'profile'}<ProfilePanel />{:else}<SectionPanel />{/if}
    {/key}
  </div>
  {#if hasOptions}
    <PhoneSheet title={cave.tool} onDone={done}><ContextOptions /></PhoneSheet>
  {/if}
</div>

<style>
  .sketch { position: relative; display: flex; flex-direction: column; height: 100%; }
  .bar { display: flex; align-items: center; justify-content: space-between; gap: 8px; padding: 6px 10px; background: var(--panel); border-bottom: 1px solid var(--line); }
  .seg { display: flex; border: 1px solid var(--line); border-radius: var(--radius); overflow: hidden; }
  .seg button { min-height: 44px; padding: 0 12px; border: 0; background: var(--panel-2); color: var(--text); }
  .seg button.on { background: var(--accent); color: #fff; }
  .undo { display: flex; gap: 4px; }
  .undo :global(button) { min-width: 44px; min-height: 44px; border: 1px solid var(--line); border-radius: var(--radius); background: var(--panel-2); color: var(--text); display: inline-flex; align-items: center; justify-content: center; }
  .undo :global(button:disabled) { opacity: .4; }
  .canvas { flex: 1; min-height: 0; position: relative; }
  /* the panels' own undo/redo duplicate the big pair in the bar */
  .canvas :global(button[aria-label^='Undo']), .canvas :global(button[aria-label^='Redo']) { display: none; }
</style>
```

- [ ] **Step 4: Register screens** (`screens-default.ts`) and import it before mount

```ts
// apps/web/src/lib/screens-default.ts
// The screens this build ships. Each is one registration; the host app's tab bar follows this list.
import { SCREENS } from './screens';
import PhoneSketch from '../components/PhoneSketch.svelte';

SCREENS.register({ id: 'sketch', apiVersion: 1, title: 'Sketch', icon: 'sketch', order: 20, phone: true, component: PhoneSketch });
```

In `main.ts` add `import './lib/screens-default';` after the `app.css` import. (Survey and Notebook join in Task 9.)

- [ ] **Step 5: Run the checks**

Run: `cd apps/web && npx svelte-check` → 0 errors.

- [ ] **Step 6: Look at it** (visual, required: UI work)

With `npm run dev` running: `resize_window` mobile preset, navigate to `http://localhost:5173/?shell=app`, open Pitfall Cave (the page's usual shelf is not mounted in app mode, so use `window.__...`: in the console call the existing opener, e.g. `import('/src/lib/caves.ts').then(m => m.openSample('pitfall'))`; confirm the sample id in `apps/web/src/lib/demos.ts`). Take screenshots of Map, Profile and Cross Section; pick a tool and confirm the sheet; press Done. Repeat with Plumbline Pit. Expected: no horizontal scroll, strip scrolls sideways, buttons ≥ 44px, sheet sits above the home indicator.

- [ ] **Step 7: Commit**

```bash
git add apps/web/src/components/Phone*.svelte apps/web/src/lib/screens-default.ts apps/web/src/main.ts
git commit -m "web: phone Sketch screen with tool strip, per-pane undo and options sheet"
```

---

### Task 9: Survey and Notebook screens, phone sizing, engine check

**Goal:** Survey and Notebook join the tab list with phone sizing; the page says so instead of going blank when the webview engine is too old.

Note: the app shell has no ribbon, so the phone Survey screen also needs its own `PhoneSurveyBar.svelte` (Connect, Simulator, Disconnect, trip choice, Backsights, Write at once) above the Survey panel.

**Files:**
- Create: `apps/web/src/components/PhoneSurvey.svelte`, `apps/web/src/components/PhoneNotebook.svelte`
- Modify: `apps/web/src/lib/screens-default.ts`, `apps/web/src/app.css`, `apps/web/src/components/PhoneShell.svelte`

**Acceptance Criteria:**
- [ ] `screenList()` order is Survey, Sketch, Notebook.
- [ ] Survey at 390px: the dock buttons (Take shot, Undo last shot, Next station) are ≥ 44px and nothing scrolls horizontally.
- [ ] Notebook cells ≥ 44px tall at 390px, numeric fields show a decimal keypad (`inputmode="decimal"`).
- [ ] If `'structuredClone' in globalThis && typeof WebAssembly === 'object'` is false, the shell shows "This device's browser engine is too old for CaveCAD. Update Android System WebView / iOS." instead of a blank page.

**Verify:** `cd apps/web && npx svelte-check && npm test` → all pass (the full suite, since `package.json` scripts now include the new ones).

**Steps:**

- [ ] **Step 1: Wrapper screens** (thin; the panels do the work)

```svelte
<!-- apps/web/src/components/PhoneSurvey.svelte -->
<script lang="ts">
  import SurveyPanel from '../panels/SurveyPanel.svelte';
</script>
<div class="phone-panel phone-survey"><SurveyPanel /></div>
```

```svelte
<!-- apps/web/src/components/PhoneNotebook.svelte -->
<script lang="ts">
  import NotebookPanel from '../panels/NotebookPanel.svelte';
</script>
<div class="phone-panel phone-notebook"><NotebookPanel /></div>
```

- [ ] **Step 2: Register in `screens-default.ts`**

```ts
import PhoneSurvey from '../components/PhoneSurvey.svelte';
import PhoneNotebook from '../components/PhoneNotebook.svelte';
SCREENS.register({ id: 'survey', apiVersion: 1, title: 'Survey', icon: 'survey', order: 10, phone: true, component: PhoneSurvey });
SCREENS.register({ id: 'notebook', apiVersion: 1, title: 'Notebook', icon: 'notebook', order: 30, phone: true, component: PhoneNotebook });
```

- [ ] **Step 3: Phone CSS** appended to `app.css` (scoped by the wrapper classes, desktop unaffected)

```css
/* Phone app shell: panels are shown one at a time at phone width. Touch targets are 44pt, fields use the right keypad. */
.phone-panel { height: 100%; overflow: auto; -webkit-overflow-scrolling: touch; touch-action: pan-y; }
.phone-panel button, .phone-panel select { min-height: 44px; }
.phone-panel input { min-height: 44px; font-size: 16px; } /* 16px stops iOS zooming the page on focus */
.phone-panel input[type='number'], .phone-panel input.num { inputmode: decimal; }
.phone-notebook td, .phone-notebook th { padding: 6px 4px; }
```

and in `NotebookPanel.svelte` add `inputmode="decimal"` to its tape/compass/clino/LRUD `<input>` cells (find them with `grep -n '<input' apps/web/src/panels/NotebookPanel.svelte`; each numeric cell gets the attribute).

- [ ] **Step 4: Engine check in `PhoneShell.svelte`** — before `loadEngine()` in `onMount`:

```ts
    if (!('structuredClone' in globalThis) || typeof WebAssembly !== 'object') {
      failed = "This device's browser engine is too old for CaveCAD. Update the system web view (Android System WebView, or iOS) and try again.";
      return off;
    }
```

- [ ] **Step 5: Run and look**

Run: `cd apps/web && npx svelte-check && npm test` → all pass.
Visual: mobile preset, `?shell=app`; screenshot Survey (Connect X1 button shows "Simulator" path works: press it, Take shot) and Notebook. Fix overflows before moving on.

- [ ] **Step 6: Commit**

```bash
git add apps/web/src apps/web/package.json
git commit -m "web: phone Survey and Notebook screens, 44pt targets, engine check"
```

---

### Task 10: iOS project scaffold (XcodeGen) and the web bundle script

**Goal:** `apps/ios` builds an empty SwiftUI app for the simulator, with the web bundle copied in as a resource.

**Files:**
- Create: `apps/ios/project.yml`, `apps/ios/scripts/build-web.sh`, `apps/ios/CaveCAD/CaveCADApp.swift`, `apps/ios/CaveCAD/RootView.swift`, `apps/ios/.gitignore`

**Acceptance Criteria:**
- [ ] `cd apps/ios && xcodegen generate && xcodebuild -scheme CaveCAD -destination 'platform=iOS Simulator,name=iPhone 18 Pro' build` → `** BUILD SUCCEEDED **`.
- [ ] `apps/ios/Web/` (the bundle) is git-ignored; the build script removes `dist/local` (real cave data) before copying.
- [ ] `Info.plist` has `NSBluetoothAlwaysUsageDescription` and `UIBackgroundModes: bluetooth-central`.

**Verify:** the `xcodebuild` command above.

**Steps:**

- [ ] **Step 1: `project.yml`**

```yaml
# apps/ios/project.yml
name: CaveCAD
options:
  bundleIdPrefix: app.cavecad
  deploymentTarget: { iOS: "17.0" }
settings:
  base:
    SWIFT_VERSION: "6.0"
    MARKETING_VERSION: "0.0.1"
    CURRENT_PROJECT_VERSION: "1"
targets:
  CaveCAD:
    type: application
    platform: iOS
    sources: [CaveCAD]
    resources:
      - { path: Web, type: folder, buildPhase: resources }
    preBuildScripts:
      - name: Build web bundle
        script: '"$SRCROOT/scripts/build-web.sh"'
        basedOnDependencyAnalysis: false
    info:
      path: CaveCAD/Info.plist
      properties:
        CFBundleDisplayName: CaveCAD
        UILaunchScreen: {}
        UISupportedInterfaceOrientations: [UIInterfaceOrientationPortrait, UIInterfaceOrientationLandscapeLeft, UIInterfaceOrientationLandscapeRight]
        NSBluetoothAlwaysUsageDescription: CaveCAD connects to your cave survey instrument over Bluetooth.
        UIBackgroundModes: [bluetooth-central]
        UIRequiresFullScreen: true
    settings:
      base:
        PRODUCT_BUNDLE_IDENTIFIER: app.cavecad.ios
  CaveCADTests:
    type: bundle.unit-test
    platform: iOS
    sources: [CaveCADTests]
    resources:
      - { path: ../native-contract/fixtures, type: folder }
    dependencies:
      - target: CaveCAD
schemes:
  CaveCAD:
    build: { targets: { CaveCAD: all } }
    test: { targets: [CaveCADTests] }
```

- [ ] **Step 2: `scripts/build-web.sh`**

```bash
#!/bin/bash
# Builds apps/web and copies the bundle into apps/ios/Web (the app's offline copy of CaveCAD).
# Never ships dist/local: that is real cave data.
set -euo pipefail
export PATH=/opt/homebrew/bin:/opt/homebrew/opt/rustup/bin:$PATH
HERE="$(cd "$(dirname "$0")/.." && pwd)"
WEB="$HERE/../web"
( cd "$WEB" && npm run build )
rm -rf "$HERE/Web" "$WEB/dist/local"
mkdir -p "$HERE/Web"
cp -R "$WEB/dist/." "$HERE/Web/"
```

Then: `chmod +x apps/ios/scripts/build-web.sh`. `.gitignore`: `Web/`, `*.xcodeproj`, `build/`, `DerivedData/`.

- [ ] **Step 3: Minimal app**

```swift
// apps/ios/CaveCAD/CaveCADApp.swift
import SwiftUI

@main
struct CaveCADApp: App {
    var body: some Scene {
        WindowGroup { RootView() }
    }
}
```

```swift
// apps/ios/CaveCAD/RootView.swift
import SwiftUI

struct RootView: View {
    var body: some View { Text("CaveCAD").font(.largeTitle) }
}
```

- [ ] **Step 4: Build**

Run:

```bash
cd apps/ios && mkdir -p Web && xcodegen generate && xcodebuild -scheme CaveCAD -destination 'platform=iOS Simulator,name=iPhone 18 Pro' build 2>&1 | tail -3
```
Expected: `** BUILD SUCCEEDED **`. (If `npm run build` fails because the Rust wasm cannot build, run it once by hand per `CLAUDE.md` first: `export PATH=/opt/homebrew/opt/rustup/bin:$PATH`.)

- [ ] **Step 5: Commit**

```bash
git add apps/ios/project.yml apps/ios/scripts apps/ios/CaveCAD apps/ios/.gitignore
git commit -m "ios: XcodeGen scaffold and web bundle build script"
```

---

### Task 11: Load the bundle in a `WKWebView` (custom scheme)

**Goal:** The app shows the CaveCAD web app, in `?shell=app` mode, from the bundled files, with wasm served as `application/wasm`.

**Files:**
- Create: `apps/ios/CaveCAD/AppSchemeHandler.swift`, `apps/ios/CaveCAD/WebHost.swift`
- Modify: `apps/ios/CaveCAD/RootView.swift`

**Acceptance Criteria:**
- [ ] In the iPhone 18 Pro simulator the app launches to the Sketch/Survey screen (no ribbon) with the engine loaded (version text not needed; no "Engine failed to load").
- [ ] `app://localhost/assets/*.wasm` is served with `Content-Type: application/wasm`.
- [ ] Unknown paths return 404, `..` is refused.

**Verify:** `xcodebuild ... build` succeeds; launch with the iOS Simulator tool and screenshot.

**Steps:**

- [ ] **Step 1: `AppSchemeHandler.swift`**

```swift
// apps/ios/CaveCAD/AppSchemeHandler.swift
import WebKit
import UniformTypeIdentifiers

/// Serves the bundled web app at app://localhost/…, so ES modules and wasm load as they do from a web server
/// (file:// URLs cannot). Files come only from the bundle's `Web` folder.
final class AppSchemeHandler: NSObject, WKURLSchemeHandler {
    private let root: URL

    init(root: URL) { self.root = root.standardizedFileURL }

    static func mime(for ext: String) -> String {
        switch ext.lowercased() {
        case "wasm": return "application/wasm"
        case "js", "mjs": return "text/javascript"
        case "css": return "text/css"
        case "html": return "text/html"
        case "json": return "application/json"
        case "svg": return "image/svg+xml"
        default: return UTType(filenameExtension: ext)?.preferredMIMEType ?? "application/octet-stream"
        }
    }

    /// The file a URL path means, or nil when it would leave the root.
    func fileURL(forPath path: String) -> URL? {
        let rel = path == "/" || path.isEmpty ? "/index.html" : path
        let url = root.appendingPathComponent(String(rel.dropFirst())).standardizedFileURL
        return url.path.hasPrefix(root.path) ? url : nil
    }

    func webView(_ webView: WKWebView, start task: any WKURLSchemeTask) {
        guard let url = task.request.url, let file = fileURL(forPath: url.path),
              let data = try? Data(contentsOf: file) else {
            task.didReceive(HTTPURLResponse(url: task.request.url!, statusCode: 404, httpVersion: nil, headerFields: nil)!)
            task.didFinish()
            return
        }
        let headers = ["Content-Type": Self.mime(for: file.pathExtension), "Content-Length": "\(data.count)", "Cache-Control": "no-store"]
        task.didReceive(HTTPURLResponse(url: url, statusCode: 200, httpVersion: nil, headerFields: headers)!)
        task.didReceive(data)
        task.didFinish()
    }

    func webView(_ webView: WKWebView, stop task: any WKURLSchemeTask) {}
}
```

- [ ] **Step 2: `WebHost.swift`**

```swift
// apps/ios/CaveCAD/WebHost.swift
import SwiftUI
import WebKit

/// The one WKWebView the app owns: the CaveCAD web app in ?shell=app mode.
struct WebHost: UIViewRepresentable {
    let bridge: Bridge

    func makeUIView(context: Context) -> WKWebView {
        let config = WKWebViewConfiguration()
        let root = Bundle.main.resourceURL!.appendingPathComponent("Web")
        config.setURLSchemeHandler(AppSchemeHandler(root: root), forURLScheme: "app")
        config.userContentController.add(bridge, name: "cavecad")
        config.allowsInlineMediaPlayback = true
        let view = WKWebView(frame: .zero, configuration: config)
        view.scrollView.bounces = false
        view.scrollView.contentInsetAdjustmentBehavior = .never
        view.isOpaque = false
        view.backgroundColor = .clear
        #if DEBUG
        view.isInspectable = true
        #endif
        bridge.attach(view)
        view.load(URLRequest(url: URL(string: "app://localhost/index.html?shell=app")!))
        return view
    }

    func updateUIView(_ uiView: WKWebView, context: Context) {}
}
```

- [ ] **Step 3: Stub `Bridge`** (replaced fully in Task 12) so this builds:

```swift
// apps/ios/CaveCAD/Bridge.swift  (stub; Task 12 replaces it)
import WebKit
final class Bridge: NSObject, WKScriptMessageHandler {
    weak var web: WKWebView?
    func attach(_ view: WKWebView) { web = view }
    func userContentController(_ c: WKUserContentController, didReceive m: WKScriptMessage) {}
}
```

- [ ] **Step 4: `RootView`** shows the webview full-screen:

```swift
import SwiftUI

struct RootView: View {
    @State private var bridge = Bridge()
    var body: some View {
        WebHost(bridge: bridge).ignoresSafeArea()
    }
}
```
(`@State` with a class needs `@State private var bridge = Bridge()`; if Swift 6 complains about `Observable`, make `Bridge` `@MainActor` and keep the property `let`.)

- [ ] **Step 5: Build, launch, look**

Run: `cd apps/ios && xcodegen generate && xcodebuild -scheme CaveCAD -destination 'platform=iOS Simulator,name=iPhone 18 Pro' -derivedDataPath build build | tail -2`
Then use `mcp__Claude_Code_iOS_Simulator__control`: `attach`, `launch` with `app_path: .../apps/ios/build/Build/Products/Debug-iphonesimulator/CaveCAD.app`, `screenshot`. Expected: the web app's first screen (Survey) filling the screen inside the notch, no browser chrome.

- [ ] **Step 6: Commit**

```bash
git add apps/ios/CaveCAD
git commit -m "ios: WKWebView host serving the bundled web app over app://"
```

---

### Task 12: Bridge, capability registry, contract tests (Swift)

**Goal:** The Swift side of `docs/NATIVE-BRIDGE.md`: parse the envelope, route by namespace to registered capabilities, reply and emit, proven with the same fixtures.

**Files:**
- Replace: `apps/ios/CaveCAD/Bridge.swift`
- Create: `apps/ios/CaveCAD/BridgeCapability.swift`
- Test: `apps/ios/CaveCADTests/BridgeTests.swift`, `apps/ios/CaveCADTests/ContractTests.swift`

**Acceptance Criteria:**
- [ ] A stub capability registered under `"stub"` receives `Call{type,data}` and its reply reaches the web as `{"ns","id","ok":true,"data"}`.
- [ ] A thrown `BridgeError("permission")` replies `ok:false,error:"permission"`.
- [ ] An unknown namespace replies `ok:false,error:"no-capability"` when the message has an `id`, and is dropped when it has none.
- [ ] Each `kind:"event"` fixture message round-trips through `Bridge.encodeEvent` to the same JSON.
- [ ] `xcodebuild test` passes.

**Verify:** `cd apps/ios && xcodebuild test -scheme CaveCAD -destination 'platform=iOS Simulator,name=iPhone 18 Pro' | tail -5` → `** TEST SUCCEEDED **`.

**Steps:**

- [ ] **Step 1: Write the failing tests**

```swift
// apps/ios/CaveCADTests/BridgeTests.swift
import XCTest
@testable import CaveCAD

@MainActor
final class BridgeTests: XCTestCase {
    final class Stub: BridgeCapability {
        let namespace = "stub"
        var seen: [Call] = []
        func handle(_ call: Call, bridge: Bridge) {
            seen.append(call)
            if call.type == "boom" { call.fail("permission") } else { call.succeed(["echo": call.data["x"] ?? NSNull()]) }
        }
    }

    func testRoutesAndReplies() {
        let bridge = Bridge()
        var sent: [String] = []
        bridge.outbox = { sent.append($0) }
        let stub = Stub()
        bridge.register(stub)
        bridge.receive(#"{"ns":"stub","type":"hi","id":3,"data":{"x":5}}"#)
        XCTAssertEqual(stub.seen.first?.type, "hi")
        let reply = try! JSONSerialization.jsonObject(with: Data(sent[0].utf8)) as! [String: Any]
        XCTAssertEqual(reply["id"] as? Int, 3)
        XCTAssertEqual(reply["ok"] as? Bool, true)
        XCTAssertEqual((reply["data"] as? [String: Any])?["echo"] as? Int, 5)
    }

    func testFailureReply() {
        let bridge = Bridge()
        var sent: [String] = []
        bridge.outbox = { sent.append($0) }
        bridge.register(Stub())
        bridge.receive(#"{"ns":"stub","type":"boom","id":4,"data":{}}"#)
        let reply = try! JSONSerialization.jsonObject(with: Data(sent[0].utf8)) as! [String: Any]
        XCTAssertEqual(reply["ok"] as? Bool, false)
        XCTAssertEqual(reply["error"] as? String, "permission")
    }

    func testUnknownNamespace() {
        let bridge = Bridge()
        var sent: [String] = []
        bridge.outbox = { sent.append($0) }
        bridge.receive(#"{"ns":"nope","type":"x","id":9,"data":{}}"#)
        XCTAssertTrue(sent[0].contains("no-capability"))
        sent.removeAll()
        bridge.receive(#"{"ns":"nope","type":"x","data":{}}"#)
        XCTAssertTrue(sent.isEmpty)
    }
}
```

```swift
// apps/ios/CaveCADTests/ContractTests.swift
import XCTest
@testable import CaveCAD

@MainActor
final class ContractTests: XCTestCase {
    private func fixture(_ name: String) -> [String: Any] {
        let url = Bundle(for: Self.self).url(forResource: name, withExtension: "json", subdirectory: "fixtures")!
        return try! JSONSerialization.jsonObject(with: Data(contentsOf: url)) as! [String: Any]
    }
    private func same(_ a: Any, _ b: Any) -> Bool {
        let da = try! JSONSerialization.data(withJSONObject: a, options: [.sortedKeys, .fragmentsAllowed])
        let db = try! JSONSerialization.data(withJSONObject: b, options: [.sortedKeys, .fragmentsAllowed])
        return da == db
    }

    func testEventFixturesRoundTrip() {
        for name in ["envelope", "ble-session"] {
            for step in fixture(name)["steps"] as! [[String: Any]] where step["kind"] as? String == "event" {
                let msg = step["message"] as! [String: Any]
                let json = Bridge.encodeEvent(ns: msg["ns"] as! String, type: msg["type"] as! String, data: msg["data"] ?? [:])
                let back = try! JSONSerialization.jsonObject(with: Data(json.utf8))
                XCTAssertTrue(same(back, msg), "\(name): event \(msg["type"]!) differs")
            }
        }
    }

    func testCallFixturesParse() {
        for name in ["envelope", "ble-session"] {
            for step in fixture(name)["steps"] as! [[String: Any]] where step["kind"] as? String == "call" {
                var posted = step["posted"] as! [String: Any]
                posted["id"] = 1
                let json = String(data: try! JSONSerialization.data(withJSONObject: posted), encoding: .utf8)!
                let call = Bridge.parse(json)
                XCTAssertEqual(call?.ns, step["ns"] as? String)
                XCTAssertEqual(call?.type, step["type"] as? String)
                XCTAssertEqual(call?.id, 1)
            }
        }
    }
}
```

- [ ] **Step 2: Run to confirm failure**

Run: `cd apps/ios && xcodegen generate && xcodebuild test -scheme CaveCAD -destination 'platform=iOS Simulator,name=iPhone 18 Pro' 2>&1 | tail -8` → compile errors (`Call`, `register`, `receive` missing).

- [ ] **Step 3: Implement**

```swift
// apps/ios/CaveCAD/BridgeCapability.swift
import Foundation

struct BridgeError: Error { let word: String; init(_ word: String) { self.word = word } }

/// One request from the web. Answer it once with `succeed` or `fail` (a fire-and-forget message has no id and the
/// answer is dropped).
struct Call {
    let ns: String
    let type: String
    let id: Int?
    let data: [String: Any]
    fileprivate let send: (String) -> Void

    func succeed(_ data: Any = [String: Any]()) {
        guard let id else { return }
        send(Bridge.encode(["ns": ns, "id": id, "ok": true, "data": data]))
    }
    func fail(_ word: String) {
        guard let id else { return }
        send(Bridge.encode(["ns": ns, "id": id, "ok": false, "error": word]))
    }
}

/// One native ability, by namespace (docs/NATIVE-BRIDGE.md). Capabilities never call each other; they talk
/// to the web through `bridge.emit`.
@MainActor
protocol BridgeCapability: AnyObject {
    var namespace: String { get }
    func handle(_ call: Call, bridge: Bridge)
}
```

```swift
// apps/ios/CaveCAD/Bridge.swift
import WebKit

/// The Swift end of docs/NATIVE-BRIDGE.md: JSON in from the web, routed by namespace to registered
/// capabilities; JSON out to the page through `window.__cavecadNative`.
@MainActor
final class Bridge: NSObject, WKScriptMessageHandler {
    weak var web: WKWebView?
    private var capabilities: [String: BridgeCapability] = [:]
    /// Where outgoing JSON goes. The webview by default; tests replace it.
    var outbox: (String) -> Void = { _ in }

    override init() {
        super.init()
        outbox = { [weak self] json in
            // The JSON travels as a JS string literal (the JSON of a string is one).
            guard let lit = try? JSONEncoder().encode(json), let s = String(data: lit, encoding: .utf8) else { return }
            self?.web?.evaluateJavaScript("window.__cavecadNative && window.__cavecadNative(\(s))")
        }
    }

    func attach(_ view: WKWebView) { web = view }
    func register(_ cap: BridgeCapability) { capabilities[cap.namespace] = cap }

    nonisolated static func encode(_ obj: Any) -> String {
        let data = (try? JSONSerialization.data(withJSONObject: obj, options: [.sortedKeys, .fragmentsAllowed])) ?? Data("{}".utf8)
        return String(decoding: data, as: UTF8.self)
    }

    nonisolated static func encodeEvent(ns: String, type: String, data: Any) -> String {
        encode(["ns": ns, "type": type, "data": data])
    }

    /// An event for the web (no id).
    func emit(_ ns: String, _ type: String, _ data: Any = [String: Any]()) {
        outbox(Self.encodeEvent(ns: ns, type: type, data: data))
    }

    struct Parsed { let ns: String; let type: String; let id: Int?; let data: [String: Any] }

    nonisolated static func parse(_ json: String) -> Parsed? {
        guard let obj = try? JSONSerialization.jsonObject(with: Data(json.utf8)) as? [String: Any],
              let ns = obj["ns"] as? String, let type = obj["type"] as? String else { return nil }
        return Parsed(ns: ns, type: type, id: obj["id"] as? Int, data: obj["data"] as? [String: Any] ?? [:])
    }

    func receive(_ json: String) {
        guard let p = Self.parse(json) else { return }
        let call = Call(ns: p.ns, type: p.type, id: p.id, data: p.data, send: outbox)
        guard let cap = capabilities[p.ns] else { call.fail("no-capability"); return }
        cap.handle(call, bridge: self)
    }

    nonisolated func userContentController(_ c: WKUserContentController, didReceive m: WKScriptMessage) {
        guard let json = m.body as? String else { return }
        Task { @MainActor in self.receive(json) }
    }
}
```

Fix up the test's `Parsed` use: in `ContractTests` the parse result has `.ns`, `.type`, `.id` (matches `Parsed`).

- [ ] **Step 4: Run tests**

Run: `cd apps/ios && xcodebuild test -scheme CaveCAD -destination 'platform=iOS Simulator,name=iPhone 18 Pro' 2>&1 | tail -5` → `** TEST SUCCEEDED **`.

- [ ] **Step 5: Commit**

```bash
git add apps/ios/CaveCAD apps/ios/CaveCADTests
git commit -m "ios: Bridge with capability registry, replaying the shared contract fixtures"
```

---

### Task 13: Native TOP tab row from the web's screen list, plus the Caves tab

**Goal:** A SwiftUI tab row ALONG THE TOP (under the status bar; horizontally scrolling when it does not fit; no bottom bar, so the canvas gets the whole height) built from whatever screens the web reports (no hard-coded tabs), and a native Caves list backed by the web shelf.

**Files:**
- Create: `apps/ios/CaveCAD/ShellModel.swift`, `ScreensCapability.swift`, `ShelfCapability.swift`, `AppCapability.swift`
- Modify: `apps/ios/CaveCAD/RootView.swift`
- Create (web): `apps/web/src/lib/native-shelf.ts`
- Modify (web): `apps/web/src/components/PhoneShell.svelte` (start the shelf bridge)
- Test: `apps/ios/CaveCADTests/ShellModelTests.swift`, `apps/web/tests/` shelf mapping via `native-shelf.ts` pure function

**Acceptance Criteria:**
- [ ] Given `screens.list [{id:"survey",title:"Survey",icon:"survey"},…]` the model exposes those tabs in order; selecting one emits `app.showScreen {id}`.
- [ ] Every screen is a tab in the top row (it scrolls sideways when there are many); there is no bottom bar and no overflow menu.
- [ ] The **Caves** tab (native, always present, last in the row) lists the caves from `shelf.list`; tapping a row emits `shelf.openCave {id}` then switches to the first screen; swipe-delete asks to confirm then emits `shelf.forgetCave`; a **New cave** button emits `shelf.newCave`.
- [ ] The web's `native-shelf.ts` maps `ShelfRecord[]` to `{id,name,subtitle,favorite,openNow}` (pure, tested) and answers the three commands through `openKept`, `forgetCave` and the existing New Cave flow.

**Verify:** `cd apps/ios && xcodebuild test … | tail -3` → `** TEST SUCCEEDED **`; `cd apps/web && npm run test:screens` (extended with the shelf mapping) → exit 0; simulator screenshot shows tabs.

**Steps:**

- [ ] **Step 1: Web: `native-shelf.ts`** (pure mapping first, test in `screens.check.ts`)

```ts
// apps/web/src/lib/native-shelf.ts
// Keeps the host app's Caves tab in step with the shelf, and does what it asks (open, forget, new).
import { capability } from './native.ts';
import type { ShelfRecord } from './shelf.svelte.ts';

export interface CaveRow { id: string; name: string; subtitle: string; favorite: boolean; openNow: boolean }

/** The shelf as the host's list rows (pure). */
export function rowsOf(records: ShelfRecord[], openName: string): CaveRow[] {
  return records.map((r) => {
    const s = r.summary;
    const bits = [s ? `${s.trips} trips` : '', new Date(r.updated).toLocaleDateString()].filter(Boolean);
    return { id: r.id, name: r.name, subtitle: bits.join(' · '), favorite: r.favorite, openNow: r.name === openName };
  });
}

/** Wires the shelf to the host: pushes rows now and whenever `getRows` changes (call again after each change), and answers commands. */
export function bindShelf(handlers: { open(id: string): Promise<void>; forget(id: string): Promise<void>; create(): void }): { push(rows: CaveRow[]): void; off(): void } {
  const shelf = capability('shelf');
  const off = shelf.on((type, data) => {
    const id = (data as { id?: string }).id ?? '';
    if (type === 'openCave') void handlers.open(id);
    else if (type === 'forgetCave') void handlers.forget(id);
    else if (type === 'newCave') handlers.create();
  });
  return { push: (rows) => shelf.send('list', rows), off };
}
```

Add to `tests/screens.check.ts` (import `rowsOf` and use a minimal record): assert `rowsOf([{id:'1',name:'Pitfall',source:'',favorite:true,updated:0,summary:null}], 'Pitfall')[0]` has `openNow === true` and `favorite === true`. In `PhoneShell.svelte` `onMount`, after `loadEngine`: import `shelf`, `loadShelf`, `forgetCave` from `../lib/shelf.svelte`, `openKept` from `../lib/caves`, `cave` from `../lib/cave.svelte`; create the binding and add an `$effect(() => bind.push(rowsOf(shelf.records, cave.name ?? '')))`. (Check the real field names for the list of records and the open cave's name in `shelf.svelte.ts` and `cave.svelte.ts` before writing; adapt `rowsOf`'s arguments, not the contract.) The `create` handler calls the existing New Cave flow (`startCave` from `lib/files`, see `NewCave.svelte`).

- [ ] **Step 2: Swift test first**

```swift
// apps/ios/CaveCADTests/ShellModelTests.swift
import XCTest
@testable import CaveCAD

@MainActor
final class ShellModelTests: XCTestCase {
    func screens(_ n: Int) -> [[String: Any]] { (1...n).map { ["id": "s\($0)", "title": "S\($0)", "icon": "more"] } }

    func testTabsFollowTheWebList() {
        let m = ShellModel()
        m.setScreens(screens(3))
        XCTAssertEqual(m.tabs.map(\.id), ["s1", "s2", "s3"])
    }

    func testEveryScreenIsATab() {
        let m = ShellModel()
        m.setScreens(screens(8))
        XCTAssertEqual(m.tabs.count, 8)
    }

    func testSelectingEmitsShowScreen() {
        let m = ShellModel()
        var emitted: [(String, String, Any)] = []
        m.emit = { emitted.append(($0, $1, $2)) }
        m.setScreens(screens(2))
        m.select("s2")
        XCTAssertEqual(m.selected, "s2")
        XCTAssertEqual(emitted.last?.1, "showScreen")
    }

    func testCavesAreReplacedByEachList() {
        let m = ShellModel()
        m.setCaves([["id": "1", "name": "Pitfall", "subtitle": "3 trips", "favorite": true, "openNow": true]])
        XCTAssertEqual(m.caves.first?.name, "Pitfall")
        m.setCaves([])
        XCTAssertTrue(m.caves.isEmpty)
    }
}
```

- [ ] **Step 3: Implement the model and capabilities**

```swift
// apps/ios/CaveCAD/ShellModel.swift
import SwiftUI

struct Tab: Identifiable, Equatable { let id: String; let title: String; let icon: String }
struct CaveRow: Identifiable, Equatable { let id: String; let name: String; let subtitle: String; let favorite: Bool; let openNow: Bool }

/// What the native chrome shows: the tabs the web reported, which is selected, and the caves list.
@MainActor
@Observable
final class ShellModel {
    private(set) var all: [Tab] = []
    private(set) var caves: [CaveRow] = []
    var selected = ""
    var showingCaves = false
    /// How the model tells the web something (set by the app to `bridge.emit`).
    var emit: (String, String, Any) -> Void = { _, _, _ in }

    /// The top row scrolls, so every screen is a tab.
    var tabs: [Tab] { all }

    func setScreens(_ list: [[String: Any]]) {
        all = list.compactMap {
            guard let id = $0["id"] as? String, let title = $0["title"] as? String else { return nil }
            return Tab(id: id, title: title, icon: $0["icon"] as? String ?? "more")
        }
        if selected.isEmpty || !all.contains(where: { $0.id == selected }) { if let f = all.first { select(f.id) } }
    }

    func setCaves(_ list: [[String: Any]]) {
        caves = list.compactMap {
            guard let id = $0["id"] as? String, let name = $0["name"] as? String else { return nil }
            return CaveRow(id: id, name: name, subtitle: $0["subtitle"] as? String ?? "", favorite: $0["favorite"] as? Bool ?? false, openNow: $0["openNow"] as? Bool ?? false)
        }
    }

    func select(_ id: String) {
        selected = id
        showingCaves = false
        emit("app", "showScreen", ["id": id])
    }
}
```

```swift
// apps/ios/CaveCAD/ScreensCapability.swift  (and the other small capabilities)
import Foundation

@MainActor
final class ScreensCapability: BridgeCapability {
    let namespace = "screens"
    private let model: ShellModel
    init(model: ShellModel) { self.model = model }
    func handle(_ call: Call, bridge: Bridge) {
        // `list` carries an array, not an object: Bridge puts a non-object `data` under "_".
        if call.type == "list" { model.setScreens(call.data["_"] as? [[String: Any]] ?? []) }
        call.succeed()
    }
}

@MainActor
final class ShelfCapability: BridgeCapability {
    let namespace = "shelf"
    private let model: ShellModel
    init(model: ShellModel) { self.model = model }
    func handle(_ call: Call, bridge: Bridge) {
        if call.type == "list" { model.setCaves(call.data["_"] as? [[String: Any]] ?? []) }
        call.succeed()
    }
}
```

In `Bridge.parse`, accept a non-object `data`: `data: (obj["data"] as? [String: Any]) ?? (obj["data"].map { ["_": $0] } ?? [:])`.

In `RootView`, create `ShellModel`, `Bridge`, register `ScreensCapability` and `ShelfCapability`, set `model.emit = { bridge.emit($0, $1, $2) }`, and on first appearance `bridge.emit("app", "info", ["platform": "ios", "version": "0.0.1", "safeArea": [...]])`. Build the UI:

```swift
// apps/ios/CaveCAD/RootView.swift
import SwiftUI

struct RootView: View {
    @State private var bridge = Bridge()
    @State private var model = ShellModel()

    var body: some View {
        VStack(spacing: 0) {
            tabBar
            ZStack {
                WebHost(bridge: bridge).ignoresSafeArea(edges: .bottom)
                if model.showingCaves { CavesView(model: model, bridge: bridge).background(.background) }
            }
        }
        .task {
            bridge.register(ScreensCapability(model: model))
            bridge.register(ShelfCapability(model: model))
            model.emit = { bridge.emit($0, $1, $2) }
        }
    }

    /// All functions as one tab row along the top: the web's screens, then Caves.
    /// It scrolls sideways when it does not fit, so no screen is ever hidden behind a menu unless there are very many.
    private var tabBar: some View {
        ScrollView(.horizontal, showsIndicators: false) {
            HStack(spacing: 6) {
                ForEach(model.all) { t in
                    tabChip(t.title, symbol(t.icon), on: !model.showingCaves && model.selected == t.id) { model.select(t.id) }
                }
                tabChip("Caves", "folder", on: model.showingCaves) { model.showingCaves = true }
            }
            .padding(.horizontal, 10).padding(.vertical, 6)
        }
        .background(.bar)
        .overlay(alignment: .bottom) { Divider() }
    }

    private func tabChip(_ title: String, _ sf: String, on: Bool, action: @escaping () -> Void) -> some View {
        Button(action: action) {
            HStack(spacing: 6) { Image(systemName: sf); Text(title).font(.subheadline.weight(on ? .semibold : .regular)) }
                .padding(.horizontal, 14).frame(minHeight: 44)
                .background(on ? Color.accentColor : Color.secondary.opacity(0.15), in: Capsule())
                .foregroundStyle(on ? Color.white : Color.primary)
        }
    }

    /// The web's semantic icon names mapped to SF Symbols (the one place that knows them).
    private func symbol(_ icon: String) -> String {
        ["survey": "ruler", "sketch": "scribble", "notebook": "book", "caves": "folder"][icon] ?? "square.grid.2x2"
    }
}
```

```swift
// apps/ios/CaveCAD/CavesView.swift
import SwiftUI

struct CavesView: View {
    let model: ShellModel
    let bridge: Bridge
    @State private var asking: CaveRow?

    var body: some View {
        NavigationStack {
            List {
                ForEach(model.caves) { c in
                    Button {
                        bridge.emit("shelf", "openCave", ["id": c.id])
                        if let first = model.tabs.first { model.select(first.id) }
                    } label: {
                        VStack(alignment: .leading) {
                            HStack { Text(c.name).font(.headline); if c.favorite { Image(systemName: "star.fill") }; if c.openNow { Text("open now").font(.caption).foregroundStyle(.secondary) } }
                            Text(c.subtitle).font(.subheadline).foregroundStyle(.secondary)
                        }.frame(minHeight: 44)
                    }
                    .swipeActions { Button("Forget", role: .destructive) { asking = c } }
                }
            }
            .navigationTitle("Caves")
            .toolbar { Button("New cave", systemImage: "plus") { bridge.emit("shelf", "newCave"); if let f = model.tabs.first { model.select(f.id) } } }
            .confirmationDialog("Forget this cave?", isPresented: Binding(get: { asking != nil }, set: { if !$0 { asking = nil } }), presenting: asking) { c in
                Button("Forget \(c.name)", role: .destructive) { bridge.emit("shelf", "forgetCave", ["id": c.id]) }
            } message: { c in Text("This removes the copy this app keeps of \(c.name). Files you exported are not touched.") }
        }
    }
}
```

Note: `RootView` calls `bridge.emit("shelf","newCave")` with default empty data; `emit`'s third argument already defaults to `[:]`.

- [ ] **Step 4: Run tests, build, look**

Run: `cd apps/ios && xcodegen generate && xcodebuild test -scheme CaveCAD -destination 'platform=iOS Simulator,name=iPhone 18 Pro' | tail -3` → `** TEST SUCCEEDED **`; `cd ../web && npm run test:screens` → exit 0.
Rebuild, `launch`, `screenshot`: expected tab bar Survey/Sketch/Notebook/Caves at the bottom; tap Caves, then a sample cave; confirm it opens and the first screen shows.

- [ ] **Step 5: Commit**

```bash
git add apps/ios apps/web/src/lib/native-shelf.ts apps/web/src/components/PhoneShell.svelte apps/web/tests/screens.check.ts
git commit -m "ios: tab bar from the web's screen list, native Caves tab over the shelf bridge"
```

---

### Task 14: CoreBluetooth capability (`ble`) with a native device picker

**Goal:** Scan, pick, connect, discover, subscribe, write and read through CoreBluetooth, per `docs/NATIVE-BRIDGE.md`.

**Files:**
- Create: `apps/ios/CaveCAD/BleUuid.swift`, `BleCapability.swift`, `BlePicker.swift`
- Modify: `apps/ios/CaveCAD/RootView.swift` (present the picker sheet, register capability)
- Test: `apps/ios/CaveCADTests/BleUuidTests.swift`

**Acceptance Criteria:**
- [ ] `BleUuid.normalize("FFE0")` → `0000ffe0-0000-1000-8000-00805f9b34fb`; a 128-bit input is lowercased; a 32-bit input is expanded.
- [ ] `pick` with `namePrefixes:["CavwayX1-"]` lists only devices whose advertised name starts with a prefix (or whose services match `filterServices`); `anyDevice:true` lists all. The person taps one; the call returns `{deviceId,name}`; Cancel returns `null`.
- [ ] `pick` while Bluetooth is off fails `bluetooth-off`; unauthorised fails `permission`.
- [ ] `connect` returns the full service tree (lowercase uuids and props per the contract) only after all characteristics are discovered.
- [ ] `subscribe` replies after `setNotifyValue` is confirmed; `write` with `response:true` replies on `didWriteValueFor`, with `response:false` replies immediately; `read` replies the hex; notifications emit `ble.value`; a drop emits `ble.disconnected`.
- [ ] (Device only) With a real X1 the Survey panel's Connect X1 button shows the picker, connects, and a shot arrives (see Task 16).

**Verify:** `cd apps/ios && xcodebuild test … | tail -3` → `** TEST SUCCEEDED **` (UUID tests); hardware steps in Task 16.

**Steps:**

- [ ] **Step 1: UUID test first**

```swift
// apps/ios/CaveCADTests/BleUuidTests.swift
import XCTest
@testable import CaveCAD

final class BleUuidTests: XCTestCase {
    func testShortExpands() { XCTAssertEqual(BleUuid.normalize("FFE0"), "0000ffe0-0000-1000-8000-00805f9b34fb") }
    func testThirtyTwoBitExpands() { XCTAssertEqual(BleUuid.normalize("0000FFE0"), "0000ffe0-0000-1000-8000-00805f9b34fb") }
    func testLongLowercases() { XCTAssertEqual(BleUuid.normalize("6E400001-B5A3-F393-E0A9-E50E24DCCA9E"), "6e400001-b5a3-f393-e0a9-e50e24dcca9e") }
    func testHexRoundTrip() { XCTAssertEqual(BleUuid.hex(Data([0x0a, 0xff])), "0aff"); XCTAssertEqual(BleUuid.data(hex: "0aff"), Data([0x0a, 0xff])) }
}
```

- [ ] **Step 2: Implement `BleUuid`**

```swift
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
```

- [ ] **Step 3: `BlePicker` model and view**

```swift
// apps/ios/CaveCAD/BlePicker.swift
import SwiftUI
import CoreBluetooth

struct Found: Identifiable { let id: UUID; let name: String; let rssi: Int }

/// The sheet the person picks an instrument from. The capability fills `found` while scanning and calls `choose`.
@MainActor
@Observable
final class BlePicker {
    var presenting = false
    var found: [Found] = []
    var onChoose: (UUID?) -> Void = { _ in }
    func choose(_ id: UUID?) { presenting = false; onChoose(id) }
}

struct BlePickerView: View {
    let picker: BlePicker
    var body: some View {
        NavigationStack {
            List(picker.found) { d in
                Button { picker.choose(d.id) } label: {
                    HStack { Text(d.name.isEmpty ? "Unnamed device" : d.name).frame(minHeight: 44); Spacer(); Text("\(d.rssi) dBm").font(.caption).foregroundStyle(.secondary) }
                }
            }
            .overlay { if picker.found.isEmpty { ContentUnavailableView("Looking for instruments…", systemImage: "antenna.radiowaves.left.and.right", description: Text("Switch the instrument on and keep it close.")) } }
            .navigationTitle("Instruments")
            .toolbar { Button("Cancel") { picker.choose(nil) } }
        }
        .presentationDetents([.medium, .large])
    }
}
```

- [ ] **Step 4: `BleCapability`**

```swift
// apps/ios/CaveCAD/BleCapability.swift
import CoreBluetooth

/// The `ble` capability: scanning, picking, connecting, discovering, subscribing, reading and writing through
/// CoreBluetooth, as docs/NATIVE-BRIDGE.md describes. Passes bytes through; never interprets them.
@MainActor
final class BleCapability: NSObject, BridgeCapability, CBCentralManagerDelegate, CBPeripheralDelegate {
    let namespace = "ble"
    private let picker: BlePicker
    private var central: CBCentralManager!
    private weak var bridge: Bridge?
    private var request: (prefixes: [String], services: [CBUUID], any: Bool)?
    private var pickCall: Call?
    private var found: [UUID: CBPeripheral] = [:]
    private var peripherals: [String: CBPeripheral] = [:]   // by deviceId, once picked
    private var connectCall: [UUID: Call] = [:]
    private var discoveryLeft: [UUID: Int] = [:]
    private var subscribeCall: [String: Call] = [:]         // "\(deviceId)/\(service)/\(char)"
    private var readCall: [String: Call] = [:]
    private var writeCall: [String: Call] = [:]

    init(picker: BlePicker) {
        self.picker = picker
        super.init()
        central = CBCentralManager(delegate: self, queue: nil)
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
        case "disconnect":
            if let p = peripherals[call.data["deviceId"] as? String ?? ""] { central.cancelPeripheralConnection(p) }
            call.succeed()
        default: call.fail("unknown-message")
        }
    }

    private func key(_ p: CBPeripheral, _ c: CBCharacteristic) -> String {
        "\(p.identifier.uuidString)/\(BleUuid.normalize(c.service?.uuid.uuidString ?? ""))/\(BleUuid.normalize(c.uuid.uuidString))"
    }

    // MARK: pick

    private func pick(_ call: Call) {
        switch central.state {
        case .unauthorized: return call.fail("permission")
        case .poweredOff: return call.fail("bluetooth-off")
        case .unsupported: return call.fail("unsupported")
        default: break
        }
        pickCall?.succeed(NSNull()) // a second pick replaces the first
        pickCall = call
        request = (call.data["namePrefixes"] as? [String] ?? [],
                   (call.data["filterServices"] as? [String] ?? []).map { CBUUID(string: $0) },
                   call.data["anyDevice"] as? Bool ?? false)
        found = [:]; picker.found = []
        picker.onChoose = { [weak self] id in self?.finishPick(id) }
        picker.presenting = true
        startScan()
    }

    private func startScan() { if central.state == .poweredOn { central.scanForPeripherals(withServices: nil, options: [CBCentralManagerScanOptionAllowDuplicatesKey: false]) } }

    private func finishPick(_ id: UUID?) {
        central.stopScan()
        guard let call = pickCall else { return }
        pickCall = nil
        guard let id, let p = found[id] else { return call.succeed(NSNull()) }
        peripherals[id.uuidString] = p
        p.delegate = self
        call.succeed(["deviceId": id.uuidString, "name": p.name ?? ""])
    }

    func centralManagerDidUpdateState(_ c: CBCentralManager) { if pickCall != nil { startScan() } }

    func centralManager(_ c: CBCentralManager, didDiscover p: CBPeripheral, advertisementData: [String: Any], rssi RSSI: NSNumber) {
        guard let req = request, pickCall != nil else { return }
        let name = (advertisementData[CBAdvertisementDataLocalNameKey] as? String) ?? p.name ?? ""
        let advertised = (advertisementData[CBAdvertisementDataServiceUUIDsKey] as? [CBUUID]) ?? []
        let matches = req.any || req.prefixes.contains { name.hasPrefix($0) } || advertised.contains { req.services.contains($0) }
        guard matches else { return }
        found[p.identifier] = p
        let entry = Found(id: p.identifier, name: name, rssi: RSSI.intValue)
        if let i = picker.found.firstIndex(where: { $0.id == entry.id }) { picker.found[i] = entry } else { picker.found.append(entry) }
    }

    // MARK: connect and discover

    private func connect(_ call: Call) {
        guard let id = call.data["deviceId"] as? String, let p = peripherals[id] else { return call.fail("no-device") }
        connectCall[p.identifier] = call
        central.connect(p)
    }

    func centralManager(_ c: CBCentralManager, didConnect p: CBPeripheral) { p.discoverServices(nil) }
    func centralManager(_ c: CBCentralManager, didFailToConnect p: CBPeripheral, error: Error?) {
        connectCall.removeValue(forKey: p.identifier)?.fail("connect-failed")
    }
    func centralManager(_ c: CBCentralManager, didDisconnectPeripheral p: CBPeripheral, error: Error?) {
        bridge?.emit("ble", "disconnected", ["deviceId": p.identifier.uuidString])
    }

    func peripheral(_ p: CBPeripheral, didDiscoverServices error: Error?) {
        let services = p.services ?? []
        discoveryLeft[p.identifier] = services.count
        if services.isEmpty { finishConnect(p) }
        for s in services { p.discoverCharacteristics(nil, for: s) }
    }

    func peripheral(_ p: CBPeripheral, didDiscoverCharacteristicsFor s: CBService, error: Error?) {
        discoveryLeft[p.identifier, default: 1] -= 1
        if discoveryLeft[p.identifier] == 0 { finishConnect(p) }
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
        let tree: [[String: Any]] = (p.services ?? []).map { s in
            ["uuid": BleUuid.normalize(s.uuid.uuidString), "chars": (s.characteristics ?? []).map { ["uuid": BleUuid.normalize($0.uuid.uuidString), "props": props($0)] as [String: Any] }]
        }
        connectCall.removeValue(forKey: p.identifier)?.succeed(["deviceId": p.identifier.uuidString, "services": tree])
    }

    // MARK: characteristics

    private func withChar(_ call: Call, _ body: (CBPeripheral, CBCharacteristic) -> Void) {
        guard let id = call.data["deviceId"] as? String, let p = peripherals[id],
              let sUuid = call.data["service"] as? String, let cUuid = call.data["char"] as? String,
              let c = p.services?.first(where: { BleUuid.normalize($0.uuid.uuidString) == sUuid })?.characteristics?.first(where: { BleUuid.normalize($0.uuid.uuidString) == cUuid })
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
        let k = key(p, c)
        if error != nil { subscribeCall.removeValue(forKey: k)?.fail("subscribe-failed") } else { subscribeCall.removeValue(forKey: k)?.succeed() }
    }

    func peripheral(_ p: CBPeripheral, didUpdateValueFor c: CBCharacteristic, error: Error?) {
        guard let data = c.value else { return }
        let k = key(p, c)
        if let call = readCall.removeValue(forKey: k) { return call.succeed(["hex": BleUuid.hex(data)]) }
        bridge?.emit("ble", "value", ["deviceId": p.identifier.uuidString, "service": BleUuid.normalize(c.service?.uuid.uuidString ?? ""), "char": BleUuid.normalize(c.uuid.uuidString), "hex": BleUuid.hex(data)])
    }

    func peripheral(_ p: CBPeripheral, didWriteValueFor c: CBCharacteristic, error: Error?) {
        let call = writeCall.removeValue(forKey: key(p, c))
        if error != nil { call?.fail("write-failed") } else { call?.succeed() }
    }
}
```

- [ ] **Step 5: Present the picker and register**

In `RootView`: `@State private var picker = BlePicker()`; in `.task` add `bridge.register(BleCapability(picker: picker))`; attach `.sheet(isPresented: $picker.presenting) { BlePickerView(picker: picker) }` to the root `VStack`. (`$picker.presenting` works because `BlePicker` is `@Observable` and held in `@State`; use `@Bindable var picker = picker` if the compiler asks.)

- [ ] **Step 6: Build and run unit tests**

Run: `cd apps/ios && xcodegen generate && xcodebuild test -scheme CaveCAD -destination 'platform=iOS Simulator,name=iPhone 18 Pro' | tail -3` → `** TEST SUCCEEDED **`.
Simulator has no Bluetooth: in the Survey screen the **Simulator** device (existing `x1sim.ts`) must still work end-to-end in the app. Launch, `screenshot`, press Simulator, Take shot, and see shots arrive.

- [ ] **Step 7: Commit**

```bash
git add apps/ios
git commit -m "ios: CoreBluetooth ble capability and native instrument picker"
```

---

### Task 15: Haptics, keep-awake, and a shot haptic from the web

**Goal:** A tap per accepted shot; the screen stays on during a survey; both through the registry.

**Files:**
- Create: `apps/ios/CaveCAD/HapticsCapability.swift`, `apps/ios/CaveCAD/KeepAwakeCapability.swift`, `apps/web/src/lib/native-feel.ts`
- Modify: `apps/ios/CaveCAD/RootView.swift` (register), `apps/web/src/lib/survey.svelte.ts` (call on a written shot and on connect/disconnect)
- Test: `apps/web/tests/native.check.ts` extended: `haptic('shot')` posts `{ns:"haptics",type:"tap",data:{kind:"shot"}}`; `keepAwake(true)` posts `{ns:"keepAwake",type:"set",data:{on:true}}`; both are silent no-ops in a browser.

**Acceptance Criteria:**
- [ ] The two web helpers post exactly the contract messages in the app and do nothing in a browser.
- [ ] Swift: `tap` with kind `shot` fires a light impact; `success`/`warning` fire notification feedback; `keepAwake.set on:true` sets `UIApplication.shared.isIdleTimerDisabled = true`, `false` restores it.
- [ ] In `survey.svelte.ts`: a haptic `shot` per shot written to the notebook, keep-awake on when an instrument is connected and off when it disconnects.

**Verify:** `cd apps/web && npm run test:native` → exit 0; `xcodebuild … build` succeeds.

**Steps:**

- [ ] **Step 1: Failing web test** appended to `tests/native.check.ts` (before the `process.exit`):

```ts
import { haptic, keepAwake } from '../src/lib/native-feel.ts';
resetNativeForTests();
haptic('shot'); keepAwake(true); // browser: silent
const sent: string[] = [];
g.CaveCADNative = { postMessage: (s: string) => sent.push(s) };
haptic('shot');
keepAwake(true);
ok(same(JSON.parse(sent[0]), { ns: 'haptics', type: 'tap', data: { kind: 'shot' } }), 'haptic posts the contract message');
ok(same(JSON.parse(sent[1]), { ns: 'keepAwake', type: 'set', data: { on: true } }), 'keepAwake posts the contract message');
```
(move the `import` line to the top of the file with the other imports.)

- [ ] **Step 2: Implement**

```ts
// apps/web/src/lib/native-feel.ts
// Small things only a phone app can do. Silent no-ops in a browser.
import { capability } from './native.ts';

export type HapticKind = 'shot' | 'success' | 'warning';

/** A tap under the finger: a shot was taken, a save worked, something needs a look. */
export const haptic = (kind: HapticKind): void => capability('haptics').send('tap', { kind });

/** Keeps the screen on (true) or lets it sleep again (false). */
export const keepAwake = (on: boolean): void => capability('keepAwake').send('set', { on });
```

Wire into `survey.svelte.ts`: `import { haptic, keepAwake } from './native-feel';`; in the status callback (line ~304 region) call `keepAwake(status === 'connected')`; where a shot is written (in the function that calls `run(...)` for an incoming reading, after a successful write) call `haptic('shot')`; on a refused/warned reading call `haptic('warning')`.

```swift
// apps/ios/CaveCAD/HapticsCapability.swift
import UIKit

@MainActor
final class HapticsCapability: BridgeCapability {
    let namespace = "haptics"
    func handle(_ call: Call, bridge: Bridge) {
        switch call.data["kind"] as? String {
        case "shot": UIImpactFeedbackGenerator(style: .light).impactOccurred()
        case "success": UINotificationFeedbackGenerator().notificationOccurred(.success)
        case "warning": UINotificationFeedbackGenerator().notificationOccurred(.warning)
        default: break
        }
        call.succeed()
    }
}
```

```swift
// apps/ios/CaveCAD/KeepAwakeCapability.swift
import UIKit

@MainActor
final class KeepAwakeCapability: BridgeCapability {
    let namespace = "keepAwake"
    func handle(_ call: Call, bridge: Bridge) {
        UIApplication.shared.isIdleTimerDisabled = call.data["on"] as? Bool ?? false
        call.succeed()
    }
}
```
Register both in `RootView`'s `.task`.

- [ ] **Step 3: Run, commit**

Run: `cd apps/web && npm run test:native && npx svelte-check` → exit 0. `cd apps/ios && xcodebuild -scheme CaveCAD -destination 'platform=iOS Simulator,name=iPhone 18 Pro' build | tail -2` → `** BUILD SUCCEEDED **`.

```bash
git add apps/ios apps/web
git commit -m "ios: haptics and keep-awake capabilities, shot haptic and keep-awake from the Survey"
```

---

### Task 16: Real-device checklist and wrap-up

**Goal:** A written, runnable list for the first test on a physical iPhone with a real X1, and the full check suite green.

**Files:**
- Create: `apps/ios/docs/IPHONE-DEVICE-CHECK.md`
- Modify: `docs/DESIGN.md` (append a dated section pointing to the spec, plan and bridge doc)

**Acceptance Criteria:**
- [ ] The full web suite passes: `cd apps/web && npm test && npx svelte-check`.
- [ ] iOS `xcodebuild test` passes.
- [ ] The checklist exists and names every UNVERIFIED item that `docs/CAVWAY-X1.md` lists for the iPhone path.
- [ ] `grep -rn 'X1\|x1' apps/web/src/lib/native.ts apps/web/src/lib/plugin.ts apps/web/src/lib/instrument/gatt.ts apps/ios/CaveCAD/Bridge*.swift apps/ios/CaveCAD/BleCapability.swift` prints nothing (the core names no instrument; `BleCapability` has the CaveBLE-style example only in tests).

**Verify:** the commands above.

**Steps:**

- [ ] **Step 1: Write the checklist**

```markdown
<!-- apps/ios/docs/IPHONE-DEVICE-CHECK.md -->
# First run on a real iPhone with a real X1

Needs: an iPhone on iOS 17+, the Cavway X1, a signing team in Xcode (Signing & Capabilities on target CaveCAD).

1. Build to the device from Xcode. Allow Bluetooth when asked. (Denying it: the picker says so in words.)
2. Survey tab, Connect X1. The sheet lists the X1 by name. If it does not, tick "Show every Bluetooth device"
   under the capture section and try again, then read the name and services in the capture log and add them
   to `identify.ts` / the X1 plugin (this is the X1's first UNVERIFIED item in `docs/CAVWAY-X1.md`).
3. Take a shot with the X1's own button. Check distance, compass and clino against the X1's display.
4. Take shot from the screen fires the X1.
5. Three close shots make a leg.
6. Walk out of range and back: status says Reconnecting, then connected, and no shot is lost or doubled.
7. Lock the phone for a minute while surveying: shots still arrive (background mode `bluetooth-central`).
8. Each accepted shot gives a light tap; the screen stays on while connected.
9. Sketch tab: draw a wall with a finger, with two fingers pan and pinch, undo and redo per pane.
10. Kill the app and reopen: the cave is on the Caves tab (IndexedDB can be cleared by iOS under storage
    pressure; if it ever is, that is the cue for the Documents-folder mirror plan).
Record each result in the PR description and the UNVERIFIED list.
```

- [ ] **Step 2: DESIGN.md pointer** (append):

```markdown
## 2026-11-25 — iPhone app (branch `iphone-app`)
Hybrid native shell: SwiftUI + WKWebView running the web panels one at a time, CoreBluetooth for the X1. Spec `docs/superpowers/specs/2026-11-25-iphone-app-design.md`, plan `docs/superpowers/plans/2026-11-25-iphone-app.md`, bridge contract `docs/NATIVE-BRIDGE.md` (replayed by TS and Swift tests; the Android app will replay it too). Extension points: instrument, screen, bridge-capability and tool registries.
```

- [ ] **Step 3: Full checks**

Run:

```bash
cd apps/web && npm test && npx svelte-check
cd ../ios && xcodebuild test -scheme CaveCAD -destination 'platform=iOS Simulator,name=iPhone 18 Pro' | tail -3
grep -rn 'X1\|x1' ../web/src/lib/native.ts ../web/src/lib/plugin.ts ../web/src/lib/instrument/gatt.ts CaveCAD/Bridge.swift CaveCAD/BridgeCapability.swift CaveCAD/BleCapability.swift
```
Expected: all tests pass, 0 svelte-check errors, `** TEST SUCCEEDED **`, grep prints nothing. Also run the repo's usual Rust checks only if any crate changed (none should have).

- [ ] **Step 4: Commit**

```bash
git add apps/ios/docs docs/DESIGN.md
git commit -m "ios: real-device checklist and design log entry"
```

---

## Self-review (against the spec)

- **Coverage:** one engine in the webview (Tasks 7, 11); native tab bar + caves + files-via-shelf (13); Survey/Sketch/Notebook screens (8, 9); CoreBluetooth + X1 (4, 5, 6, 14); SAP6 and the other BLE instruments carried as plugins, not special-cased (4); four registries (1, 3, 7, 12); platform-neutral bridge, fixtures and Android 10 handling (2, 6 `WORDS`, 9 engine check); haptics/keep-awake (15); simulator vs device testing (14, 16). **Deferred by design** (own plans): Notebook phone-layout polish beyond sizing, the Documents-folder durable-storage mirror, the iOS document-picker import, SAP6 hardware validation, and every line of Kotlin.
- **Placeholders:** the only open items are named API lookups inside Task 13 Step 1 (the shelf record list and open-cave name fields in `shelf.svelte.ts` / `cave.svelte.ts`) and Task 8 Step 6 (the Pitfall sample id in `demos.ts`); each says exactly where to read them.
- **Type consistency:** `InstrumentPlugin`/`InstrumentDriver`/`WriterSlot`/`GattChar.props`/`DeviceRequest` are defined in Task 3 and used unchanged in Tasks 4, 5, 6. Bridge message names (`pick`, `connect`, `subscribe`, `read`, `write`, `disconnect`, `value`, `disconnected`, `list`, `openCave`, `forgetCave`, `newCave`, `showScreen`, `info`, `tap`, `set`) match `docs/NATIVE-BRIDGE.md`, the fixtures, `native-ble.ts` and the Swift capabilities. `ShellModel.setScreens/setCaves/select/emit` match the tests.
- **Known risks flagged for execution:** Swift 6 strict-concurrency annotations may need small adjustments (`@MainActor`, `nonisolated`) on first compile; the `WKWebView` memory limit on old phones and the X1's real advertised name are only learnt on a device (Task 16).
