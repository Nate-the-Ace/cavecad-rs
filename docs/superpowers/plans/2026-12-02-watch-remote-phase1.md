# Apple Watch Remote, Phase 1 (Link and Readout) Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers-extended-cc:subagent-driven-development (recommended) or superpowers-extended-cc:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** A watch app that shows each X1 shot as it lands on the phone (leg-building dots, "Leg A7 -> A8", "Splay 2 at A8"), the LRUD from splays at the standing station, and sends Undo / Next station / Accept / Discard back, verified end to end on paired iPhone + Apple Watch Ultra simulators.

**Architecture:** Spec `docs/superpowers/specs/2026-12-02-watch-remote-design.md` (approach A). A new Tauri iOS plugin (`tauri-plugin-watch-link`) owns `WCSession` and keep-awake, and pushes watch messages into the web page with `evaluateJavaScript` (same pattern as `ble.rs`'s `window.__cavecadBle`). The web app's only door is `lib/watch-link.svelte.ts`, which uses pure functions in `lib/watch-protocol.ts` to build the status, find haptic events and run commands through the survey store. The watch app is SwiftUI with a small Swift package (`WatchLinkKit`) holding the contract types, tested on macOS with `swift test` against shared JSON fixtures.

**Tech Stack:** Svelte 5 / TypeScript (node `--experimental-strip-types` checks), Rust (Tauri 2 plugin), Swift (WatchConnectivity, SwiftUI, watchOS 10+), XcodeGen 2.46, Xcode 27.3 beta, simulators iPhone 17 + Apple Watch Ultra 4 (49mm) already paired (`xcrun simctl list pairs`: pair `9A23FB69-…`).

**User decisions (already made):**
- "think of what the use of a watch remote control would even do" → picked 2, 3, 4, 7, 9, 10, 11, 13, 14 (spec "Scope").
- Approach A: watch ↔ running phone app over WatchConnectivity, phone kept awake.
- "the X1 and its three frontsights establish a leg and all others are considered splays that COULD constitute LRUD equivalent shots. so shot choice is not something im concerned with." → no shot-type switch on the watch.
- Action button = voice note (phase 2, not in this plan).
- Nathan wears an Apple Watch Ultra (1st gen): no double-tap gesture.
- "be sure to utilize the simulator and then once we're happy, we'll build it for my own watch." → this plan ends at the simulator; device install is phase 4.

**Out of this plan (later phases, per spec):** Tools page UI (laser/fire buttons), voice note + Action button, barometer, complication, photo, device install. The command mapping for laser and fire is written now (it is cheap and tested), but no watch button sends them yet.

**Working copy:** worktree `/Users/nathanschonegg/Documents/github/cavecad-rs-watch`, branch `feat/watch-remote`. Run every command from there (never from the main checkout `cavecad-rs`, which other sessions use). `export PATH=/opt/homebrew/opt/rustup/bin:$PATH` before cargo.

---

## File structure

| File | Job |
|---|---|
| `docs/WATCH-LINK.md` | The message contract (human-readable) |
| `docs/watch-link/fixtures/*.json` | Example messages both sides test against |
| `apps/web/src/lib/watch-protocol.ts` | Pure: types, `buildStatus`, `eventsBetween`, `runCommand`, `parseInbound`. No Svelte, no engine |
| `apps/web/tests/watchlink.check.ts` | Checks for `watch-protocol.ts` against the fixtures |
| `apps/web/src/lib/watch-link.svelte.ts` | Wiring: listens to the plugin, sends status/events, runs commands, keep-awake |
| `apps/web/src/App.svelte` | Starts the watch link on iPhone (one line) |
| `apps/desktop/src-tauri/plugins/tauri-plugin-watch-link/` | Rust handle + Swift `WatchLinkPlugin` (WCSession, keep-awake, eval into page) |
| `apps/desktop/src-tauri/src/watch.rs` | The app's Tauri commands `watch_send`, `watch_reply`, `watch_awake`, `watch_state` |
| `apps/watch/WatchLinkKit/` | Swift package: contract types, decode/encode, length formatting; `swift test` |
| `apps/watch/CaveCADWatch/` | The watch app: `PhoneLink` (WCSession + haptics), three pages |
| `apps/desktop/src-tauri/gen/apple/project.yml` | Adds the watch target and the package; regenerated `.xcodeproj` |

---

### Task 1: Message contract and fixtures

**Goal:** `docs/WATCH-LINK.md` and the fixture folder exist, so both sides have one source of truth.

**Files:**
- Create: `docs/WATCH-LINK.md`
- Create: `docs/watch-link/fixtures/status-splay.json`, `event-leg.json`, `event-group.json`, `cmd-undo.json`, `reply-ok.json`, `reply-error.json`, `note.json`, `baro.json`

**Acceptance Criteria:**
- [ ] Every fixture parses as JSON (`python3 -m json.tool` exits 0 for each)
- [ ] Every fixture has `"v": 1` and a `type` from {status, event, cmd, reply, note, baro}
- [ ] `WATCH-LINK.md` lists every field used in the fixtures

**Verify:** `for f in docs/watch-link/fixtures/*.json; do python3 -m json.tool "$f" >/dev/null || echo BAD $f; done` → no output

**Steps:**

- [ ] **Step 1: Write the fixtures**

`docs/watch-link/fixtures/status-splay.json` (the status for the snapshot in Task 2's check: a leg A7 -> A8 then one splay at A8):

```json
{
  "v": 1,
  "type": "status",
  "seq": 7,
  "from": "A8",
  "to": "A9",
  "standing": { "id": "stn-a8", "label": "A8" },
  "waiting": 0,
  "last": { "distance": 1.2, "azimuth": 140, "inclination": 0, "kind": "splay", "text": "splay at A8" },
  "splaysHere": 1,
  "walls": { "left": 1.2, "right": null, "up": null, "down": null },
  "missing": ["right", "up", "down"],
  "instruction": "Shoot A8 to A9: three close shots make a leg. A single shot is a splay at A8.",
  "message": "",
  "held": null,
  "x1": { "linked": true, "battery": null },
  "phoneBattery": null,
  "shotsTrip": 2,
  "uploadsWaiting": null,
  "laser": null,
  "units": "metric"
}
```

`event-leg.json`:

```json
{ "v": 1, "type": "event", "seq": 8, "kind": "leg" }
```

`event-group.json`:

```json
{ "v": 1, "type": "event", "seq": 9, "kind": "group", "n": 2 }
```

`cmd-undo.json`:

```json
{ "v": 1, "type": "cmd", "id": "c1", "name": "undo" }
```

`reply-ok.json`:

```json
{ "v": 1, "type": "reply", "id": "c1", "ok": true }
```

`reply-error.json`:

```json
{ "v": 1, "type": "reply", "id": "c2", "ok": false, "error": "Nothing to undo" }
```

`note.json`:

```json
{ "v": 1, "type": "note", "id": "n1", "station": "stn-a8", "text": "Flowstone on the left wall", "spokenAt": "2026-12-02T15:04:05Z" }
```

`baro.json`:

```json
{ "v": 1, "type": "baro", "station": "stn-a8", "metres": -1.9 }
```

- [ ] **Step 2: Write `docs/WATCH-LINK.md`**

```markdown
# Watch link: the messages between CaveCAD on iPhone and the watch

Design: `docs/superpowers/specs/2026-12-02-watch-remote-design.md`. Examples both sides test against:
`docs/watch-link/fixtures/` (TS: `apps/web/tests/watchlink.check.ts`; Swift: `apps/watch/WatchLinkKit/Tests`).

Every message is a JSON object with `v` (contract version, now 1) and `type`. Over WatchConnectivity each one
travels as the string value of the key `json` in the dictionary (`["json": "<the JSON>"]`). Lengths are metres;
the watch formats them with `units`. Stations are named by `cave_id::Id` (`standing.id`, `note.station`); labels are
display text only.

## Phone -> watch

### status (`updateApplicationContext`: only the latest is kept)

| Field | Type | Meaning |
|---|---|---|
| seq | int | increases with every status and event |
| from, to | string | the stations being shot between |
| standing | {id: string or null, label} or null | where the surveyor stands; id null for a station not yet in the cave |
| waiting | 0, 1, 2 | close shots grouping toward a leg |
| last | {distance, azimuth, inclination, kind: leg/splay/refused, text} or null | the latest thing written, or the refused reading |
| splaysHere | int | splays written at the standing station this session |
| walls | {left, right, up, down: number or null} or null | dimensions at the standing station from its splays; null when the station has no line yet |
| missing | string[] | wall names with no value (empty when `walls` is null) |
| instruction | string | the session's next-step line |
| message | string | refusal or error text, empty when all is well |
| held | {count, text} or null | only when `auto` is off and something waits for Accept |
| x1 | {linked: bool, battery: number or null} | instrument link (battery unknown in phase 1) |
| phoneBattery | 0..1 or null | |
| shotsTrip | int or null | shots written this session |
| uploadsWaiting | int or null | edits waiting to upload (null until phase 2) |
| laser | bool or null | |
| units | "metric" or "imperial" | the View tab's unit setting |

### event (`sendMessage`, only when reachable)

`{ seq, kind: "splay" | "group" | "leg" | "refused" | "link_lost", n? }`; `n` is the group size for `group`.
The watch plays one haptic per seq and ignores a seq it has seen.

### reply (answer to a cmd, through the cmd's reply handler)

`{ id, ok, error? }`, `id` the cmd's id.

## Watch -> phone

### cmd (`sendMessage` with a reply handler; never queued)

`{ id, name }`, name one of `undo`, `next_station`, `accept`, `discard`, `laser_on`, `laser_off`, `fire`, `photo`.
No reply in 3 s: the watch gives the warning haptic and "Phone didn't answer".

### note (`transferUserInfo`: queued)

`{ id, station, text, spokenAt }`: filed as a voice note on that station through the app's own station voice notes
(phase 2; the fields may grow to carry audio once that feature lands); a repeated id is ignored; spokenAt is display only.

### baro (`transferUserInfo`: queued)

`{ station, metres }`: the watch's relative altitude when the leg reaching `station` arrived. Display only.

## Phone-internal (plugin -> web page, never sent to the watch)

`{ type: "link", paired, installed, reachable }`: the plugin's view of the watch, sent on every change.
```

- [ ] **Step 3: Verify and commit**

Run: `for f in docs/watch-link/fixtures/*.json; do python3 -m json.tool "$f" >/dev/null || echo BAD $f; done`
Expected: no output.

```bash
git add docs/WATCH-LINK.md docs/watch-link
git commit -m "docs: watch link message contract and fixtures"
```

---

### Task 2: `watch-protocol.ts` (pure status, events, commands)

**Goal:** Pure functions that turn the survey `Snapshot` into a `status`, find haptic events between two snapshots, run a watch command through injected actions, and parse inbound messages, all checked against the fixtures.

**Files:**
- Create: `apps/web/src/lib/watch-protocol.ts`
- Create: `apps/web/tests/watchlink.check.ts`
- Modify: `apps/web/package.json` (add `test:watchlink`, append it to `test`)

**Acceptance Criteria:**
- [ ] `buildStatus` on the check's snapshot equals `docs/watch-link/fixtures/status-splay.json` (deep equal)
- [ ] `eventsBetween` gives `leg` for a new leg log entry, `splay` for a new splay, `group` with n when `waiting` grows, `refused` when `message` becomes non-empty, `link_lost` when the link drops from connected; seq numbers increase by one per event
- [ ] `runCommand` maps each of the 8 names; `undo` with nothing to undo replies `{ok:false, error:"Nothing to undo"}`; `fire` with no X1 replies `{ok:false, error:"No X1 linked"}`; `photo` replies `{ok:false, error:"Photo comes in a later version"}`
- [ ] `parseInbound` accepts `cmd-undo.json`, `note.json`, `baro.json`; rejects `v: 2` with error `"version"` and junk with error `"bad message"`

**Verify:** `cd apps/web && npm run test:watchlink` → prints `watch link: ok`, exit 0

**Steps:**

- [ ] **Step 1: Write the failing check** `apps/web/tests/watchlink.check.ts`

```ts
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { buildStatus, eventsBetween, parseInbound, runCommand, type WatchActions } from '../src/lib/watch-protocol.ts';
import type { Snapshot } from '../src/lib/survey-types.ts';

const fx = (name: string) => JSON.parse(readFileSync(new URL(`../../../docs/watch-link/fixtures/${name}`, import.meta.url), 'utf8'));

const leg = { distance: 12.44, azimuth: 231.5, inclination: -8.1, roll: null, source: 'x1', leg: true };
const splay = { distance: 1.2, azimuth: 140, inclination: 0, roll: null, source: 'x1' };
const base = {
  trip: 't1',
  state: { mode: 'leg', backsights: false, from: 'A8', to: 'A9', awaiting: null, last: null },
  instruction: 'Shoot A8 to A9: three close shots make a leg. A single shot is a splay at A8.',
  standing: 'A8',
  auto: true,
  groups_legs: true,
  held: [],
  waiting: 0,
  last: splay,
  stored: [],
  reading_memory: false,
  feature: null,
  feature_hits: [],
  log: [
    { n: 1, kind: 'leg', label: 'A7 to A8', reading: leg, warnings: [], shot: 's1' },
    { n: 2, kind: 'splay', label: 'splay at A8', reading: splay, warnings: [], shot: 's2' },
  ],
  message: '',
  warnings: [],
  standing_walls: { station: 'A8', left: 1.2, right: null, up: null, down: null },
  edits: 2,
  sweep: null,
  last_sweep: null,
  sweep_kind: 'lrud',
  standard: 'digital',
} as unknown as Snapshot;

// ---- status ----
const status = buildStatus({ snap: base, seq: 7, standingId: 'stn-a8', link: 'connected', laser: null, units: 'metric', phoneBattery: null });
assert.deepEqual(status, fx('status-splay.json'), 'status matches the fixture');

const empty = buildStatus({ snap: { ...base, standing: '', log: [], last: null, standing_walls: null } as Snapshot, seq: 1, standingId: null, link: 'idle', laser: null, units: 'imperial', phoneBattery: 0.5 });
assert.equal(empty.standing, null, 'no standing station');
assert.equal(empty.last, null, 'nothing written yet');
assert.deepEqual(empty.missing, [], 'no walls asked for without a line');
assert.equal(empty.x1.linked, false);
assert.equal(empty.units, 'imperial');

const heldSnap = { ...base, auto: false, held: [{ text: 'Write A8 to A9', warnings: [], reject: null, reading: leg }, { text: 'Write splay at A9', warnings: [], reject: null, reading: splay }] } as unknown as Snapshot;
assert.deepEqual(buildStatus({ snap: heldSnap, seq: 2, standingId: null, link: 'connected', laser: true, units: 'metric', phoneBattery: null }).held, { count: 2, text: 'Write A8 to A9' });

const refusedSnap = { ...base, message: 'That shot is too far from the last one.', last: { ...splay, distance: 99 } } as Snapshot;
const refused = buildStatus({ snap: refusedSnap, seq: 3, standingId: null, link: 'connected', laser: null, units: 'metric', phoneBattery: null });
assert.equal(refused.last?.kind, 'refused');
assert.equal(refused.last?.distance, 99);
assert.equal(refused.last?.text, 'That shot is too far from the last one.');

// ---- events ----
const before = { ...base, log: [base.log[0]], waiting: 0 } as Snapshot;
let ev = eventsBetween(before, base, 'connected', 'connected', 10);
assert.deepEqual(ev, [{ v: 1, type: 'event', seq: 10, kind: 'splay' }], 'a new splay');
ev = eventsBetween({ ...base, log: [] } as Snapshot, base, 'connected', 'connected', 20);
assert.deepEqual(ev.map((e) => [e.seq, e.kind]), [[20, 'leg'], [21, 'splay']], 'leg then splay, seq by one');
ev = eventsBetween(base, { ...base, waiting: 2 } as Snapshot, 'connected', 'connected', 30);
assert.deepEqual(ev, [{ v: 1, type: 'event', seq: 30, kind: 'group', n: 2 }], 'group grows');
ev = eventsBetween(base, refusedSnap, 'connected', 'connected', 40);
assert.deepEqual(ev.map((e) => e.kind), ['refused']);
ev = eventsBetween(base, base, 'connected', 'lost', 50);
assert.deepEqual(ev.map((e) => e.kind), ['link_lost']);
assert.deepEqual(eventsBetween(null, base, 'idle', 'connected', 60), [], 'first snapshot: no buzz for history');
assert.deepEqual(eventsBetween(base, base, 'connected', 'connected', 70), [], 'nothing new');
// a backsight counts as a leg (station confirmed); an LRUD wall shot as a splay
ev = eventsBetween(base, { ...base, log: [...base.log, { n: 3, kind: 'back', label: 'backsight A8 to A7', reading: leg, warnings: [], shot: 's1' }, { n: 4, kind: 'lrud', label: 'left wall at A8', reading: splay, warnings: [], shot: null }] } as Snapshot, 'connected', 'connected', 80);
assert.deepEqual(ev.map((e) => e.kind), ['leg', 'splay']);

// ---- commands ----
const calls: string[] = [];
const actions = (over: Partial<WatchActions> = {}): WatchActions => ({
  undo: () => (calls.push('undo'), true),
  nextStation: () => calls.push('next'),
  accept: () => calls.push('accept'),
  discard: () => calls.push('discard'),
  laser: (on) => calls.push(`laser ${on}`),
  fire: () => calls.push('fire'),
  canLaser: () => true,
  ...over,
});
assert.deepEqual(runCommand({ v: 1, type: 'cmd', id: 'c1', name: 'undo' }, actions()), fx('reply-ok.json'));
assert.deepEqual(runCommand({ v: 1, type: 'cmd', id: 'c2', name: 'undo' }, actions({ undo: () => false })), fx('reply-error.json'));
for (const name of ['next_station', 'accept', 'discard', 'laser_on', 'laser_off', 'fire'] as const) assert.equal(runCommand({ v: 1, type: 'cmd', id: name, name }, actions()).ok, true, name);
assert.deepEqual(calls, ['undo', 'next', 'accept', 'discard', 'laser true', 'laser false', 'fire']);
assert.deepEqual(runCommand({ v: 1, type: 'cmd', id: 'f', name: 'fire' }, actions({ canLaser: () => false })), { v: 1, type: 'reply', id: 'f', ok: false, error: 'No X1 linked' });
assert.deepEqual(runCommand({ v: 1, type: 'cmd', id: 'p', name: 'photo' }, actions()), { v: 1, type: 'reply', id: 'p', ok: false, error: 'Photo comes in a later version' });

// ---- inbound ----
assert.deepEqual(parseInbound(JSON.stringify(fx('cmd-undo.json'))), fx('cmd-undo.json'));
assert.deepEqual(parseInbound(JSON.stringify(fx('note.json'))), fx('note.json'));
assert.deepEqual(parseInbound(JSON.stringify(fx('baro.json'))), fx('baro.json'));
assert.deepEqual(parseInbound(JSON.stringify({ ...fx('cmd-undo.json'), v: 2 })), { error: 'version' });
assert.deepEqual(parseInbound('not json'), { error: 'bad message' });
assert.deepEqual(parseInbound(JSON.stringify({ v: 1, type: 'cmd', id: 'x', name: 'format_disk' })), { error: 'bad message' });

console.log('watch link: ok');
```

- [ ] **Step 2: Add the script and run it to see it fail**

In `apps/web/package.json` add after `"test:numpad"`:

```json
    "test:watchlink": "node --experimental-strip-types tests/watchlink.check.ts"
```

and append ` && npm run test:watchlink` to the end of the `test` script.

Run: `cd apps/web && npm run test:watchlink`
Expected: FAIL, `Cannot find module '…/src/lib/watch-protocol.ts'`.

- [ ] **Step 3: Write `apps/web/src/lib/watch-protocol.ts`**

```ts
// The watch link's messages (docs/WATCH-LINK.md), as pure functions: what the watch is told about the survey, which
// haptic events a change makes, and what a watch command does. No Svelte and no engine here (the survey actions come
// in as `WatchActions`), so tests/watchlink.check.ts runs it against docs/watch-link/fixtures with plain node.
import type { LinkStatus, LogEntry, Snapshot } from './survey-types';
import type { Units } from './units';

/** The contract version; a message with another `v` is refused. */
export const WATCH_V = 1;

export type WallName = 'left' | 'right' | 'up' | 'down';
const WALLS: WallName[] = ['left', 'right', 'up', 'down'];

/** The latest thing written (or refused), for the watch's big display. */
export interface WatchShot {
  distance: number;
  azimuth: number;
  inclination: number;
  kind: 'leg' | 'splay' | 'refused';
  text: string;
}

/** Everything the watch shows (phone -> watch, kept as the latest application context). */
export interface WatchStatus {
  v: 1;
  type: 'status';
  seq: number;
  from: string;
  to: string;
  standing: { id: string | null; label: string } | null;
  waiting: number;
  last: WatchShot | null;
  splaysHere: number;
  walls: Record<WallName, number | null> | null;
  missing: WallName[];
  instruction: string;
  message: string;
  held: { count: number; text: string } | null;
  x1: { linked: boolean; battery: number | null };
  phoneBattery: number | null;
  shotsTrip: number | null;
  uploadsWaiting: number | null;
  laser: boolean | null;
  units: Units;
}

export type WatchEventKind = 'splay' | 'group' | 'leg' | 'refused' | 'link_lost';
/** A haptic for the watch (phone -> watch, only when reachable). */
export interface WatchEvent {
  v: 1;
  type: 'event';
  seq: number;
  kind: WatchEventKind;
  n?: number;
}

export const COMMANDS = ['undo', 'next_station', 'accept', 'discard', 'laser_on', 'laser_off', 'fire', 'photo'] as const;
export type CommandName = (typeof COMMANDS)[number];
export interface WatchCommand {
  v: 1;
  type: 'cmd';
  id: string;
  name: CommandName;
}
export interface WatchReply {
  v: 1;
  type: 'reply';
  id: string;
  ok: boolean;
  error?: string;
}
export interface WatchNote {
  v: 1;
  type: 'note';
  id: string;
  station: string;
  text: string;
  spokenAt: string;
}
export interface WatchBaro {
  v: 1;
  type: 'baro';
  station: string;
  metres: number;
}
export type WatchInbound = WatchCommand | WatchNote | WatchBaro;

/** What `buildStatus` needs besides the session's snapshot. */
export interface StatusInput {
  snap: Snapshot;
  seq: number;
  /** The standing station's id, looked up by the caller (null when it is not in the cave yet). */
  standingId: string | null;
  link: LinkStatus;
  laser: boolean | null;
  units: Units;
  phoneBattery: number | null;
}

const kindOf = (e: LogEntry): 'leg' | 'splay' => (e.kind === 'leg' || e.kind === 'back' ? 'leg' : 'splay');

/** The status for the watch, from the session's snapshot. */
export function buildStatus(i: StatusInput): WatchStatus {
  const s = i.snap;
  const newest = s.log.length ? s.log[s.log.length - 1] : null;
  let last: WatchShot | null = null;
  if (s.message && s.last) last = { distance: s.last.distance, azimuth: s.last.azimuth, inclination: s.last.inclination, kind: 'refused', text: s.message };
  else if (newest) last = { distance: newest.reading.distance, azimuth: newest.reading.azimuth, inclination: newest.reading.inclination, kind: kindOf(newest), text: newest.label };
  const w = s.standing_walls;
  const walls = w ? { left: w.left, right: w.right, up: w.up, down: w.down } : null;
  return {
    v: WATCH_V,
    type: 'status',
    seq: i.seq,
    from: s.state.from,
    to: s.state.to,
    standing: s.standing ? { id: i.standingId, label: s.standing } : null,
    waiting: s.waiting,
    last,
    splaysHere: s.standing ? s.log.filter((e) => e.kind === 'splay' && e.label === `splay at ${s.standing}`).length : 0,
    walls,
    missing: walls ? WALLS.filter((k) => walls[k] === null) : [],
    instruction: s.instruction,
    message: s.message,
    held: !s.auto && s.held.length ? { count: s.held.length, text: s.held[0].text } : null,
    x1: { linked: i.link === 'connected', battery: null },
    phoneBattery: i.phoneBattery,
    shotsTrip: newest ? newest.n : 0,
    uploadsWaiting: null,
    laser: i.laser,
    units: i.units,
  };
}

/** The haptic events between two snapshots, numbered from `seq`. The first snapshot (prev null) makes none. */
export function eventsBetween(prev: Snapshot | null, next: Snapshot, prevLink: LinkStatus, nextLink: LinkStatus, seq: number): WatchEvent[] {
  const out: WatchEvent[] = [];
  const add = (kind: WatchEventKind, n?: number) => out.push(n === undefined ? { v: WATCH_V, type: 'event', seq: seq + out.length, kind } : { v: WATCH_V, type: 'event', seq: seq + out.length, kind, n });
  if (prev) {
    const seen = prev.log.length ? prev.log[prev.log.length - 1].n : 0;
    for (const e of next.log) if (e.n > seen) add(kindOf(e));
    if (next.waiting > prev.waiting && next.waiting > 0) add('group', next.waiting);
    if (next.message && next.message !== prev.message) add('refused');
  }
  if (prevLink === 'connected' && nextLink !== 'connected') add('link_lost');
  return out;
}

/** The survey actions a watch command can reach (the same ones the phone's own buttons call). */
export interface WatchActions {
  /** Takes back the last thing written; false when there was nothing to take back. */
  undo(): boolean;
  nextStation(): void;
  accept(): void;
  discard(): void;
  laser(on: boolean): void;
  fire(): void;
  /** An X1 is linked and can be driven from here. */
  canLaser(): boolean;
}

/** Runs one watch command and says how it went. */
export function runCommand(c: WatchCommand, a: WatchActions): WatchReply {
  const ok = (): WatchReply => ({ v: WATCH_V, type: 'reply', id: c.id, ok: true });
  const no = (error: string): WatchReply => ({ v: WATCH_V, type: 'reply', id: c.id, ok: false, error });
  switch (c.name) {
    case 'undo':
      return a.undo() ? ok() : no('Nothing to undo');
    case 'next_station':
      return (a.nextStation(), ok());
    case 'accept':
      return (a.accept(), ok());
    case 'discard':
      return (a.discard(), ok());
    case 'laser_on':
    case 'laser_off':
    case 'fire':
      if (!a.canLaser()) return no('No X1 linked');
      if (c.name === 'fire') a.fire();
      else a.laser(c.name === 'laser_on');
      return ok();
    case 'photo':
      return no('Photo comes in a later version');
  }
}

const str = (x: unknown): x is string => typeof x === 'string';

/** A message from the watch, checked; `{error}` for a wrong version or anything malformed. */
export function parseInbound(text: string): WatchInbound | { error: 'version' | 'bad message' } {
  let m: Record<string, unknown>;
  try {
    m = JSON.parse(text);
  } catch {
    return { error: 'bad message' };
  }
  if (!m || typeof m !== 'object') return { error: 'bad message' };
  if (m.v !== WATCH_V) return { error: 'version' };
  if (m.type === 'cmd' && str(m.id) && (COMMANDS as readonly unknown[]).includes(m.name)) return m as unknown as WatchCommand;
  if (m.type === 'note' && str(m.id) && str(m.station) && str(m.text) && str(m.spokenAt)) return m as unknown as WatchNote;
  if (m.type === 'baro' && str(m.station) && typeof m.metres === 'number') return m as unknown as WatchBaro;
  return { error: 'bad message' };
}
```

- [ ] **Step 4: Run the check**

Run: `cd apps/web && npm run test:watchlink`
Expected: `watch link: ok`. If the status deep-equal fails, fix `buildStatus` (the fixture is the contract), not the fixture, unless the fixture contradicts `docs/WATCH-LINK.md`.

- [ ] **Step 5: Type check and commit**

Run: `cd apps/web && npx svelte-check --threshold error`
Expected: 0 errors.

```bash
git add apps/web/src/lib/watch-protocol.ts apps/web/tests/watchlink.check.ts apps/web/package.json
git commit -m "feat(web): watch link protocol: status, haptic events, commands"
```

---

### Task 3: `tauri-plugin-watch-link` and the app's watch commands

**Goal:** On iOS the app holds a `WCSession`: watch messages reach the page as `window.__cavecadWatch(msg)`, and the page can send status/events, reply to commands, keep the phone awake and dim, and read the link state. Off iOS every call fails with the plugin's "not here" error.

**Files:**
- Create: `apps/desktop/src-tauri/plugins/tauri-plugin-watch-link/Cargo.toml`
- Create: `apps/desktop/src-tauri/plugins/tauri-plugin-watch-link/build.rs`
- Create: `apps/desktop/src-tauri/plugins/tauri-plugin-watch-link/src/lib.rs`
- Create: `apps/desktop/src-tauri/plugins/tauri-plugin-watch-link/ios/Package.swift`
- Create: `apps/desktop/src-tauri/plugins/tauri-plugin-watch-link/ios/Sources/WatchLinkPlugin.swift`
- Create: `apps/desktop/src-tauri/src/watch.rs`
- Modify: `apps/desktop/src-tauri/Cargo.toml` (dependency next to `tauri-plugin-capture-link`, line 33)
- Modify: `apps/desktop/src-tauri/src/lib.rs` (`mod watch;`, `.plugin(tauri_plugin_watch_link::init())` after line 278, the four commands in `generate_handler!`)

**Acceptance Criteria:**
- [ ] `cargo test` in the plugin passes `off_ios_every_call_says_not_here`
- [ ] `cargo test` and `cargo clippy --all-targets -- -D warnings` pass in `apps/desktop/src-tauri`
- [ ] `npx tauri ios build --debug --target aarch64-sim` in `apps/desktop` succeeds (Swift compiles)
- [ ] The Swift side re-serializes every inbound JSON with `JSONSerialization` before `evaluateJavaScript` (no raw watch text reaches the page)

**Verify:** `cd apps/desktop/src-tauri && cargo test -p tauri-plugin-watch-link && cargo clippy --all-targets -- -D warnings` → `test result: ok`, no warnings

**Steps:**

- [ ] **Step 1: Cargo.toml and build.rs**

`plugins/tauri-plugin-watch-link/Cargo.toml`:

```toml
[package]
name = "tauri-plugin-watch-link"
version = "0.0.1"
edition = "2024"
publish = false
links = "tauri-plugin-watch-link"
description = "CaveCAD on iPhone: the Apple Watch remote's link (WatchConnectivity), keep-awake and dimming. A no-op everywhere else."

[dependencies]
tauri = "2"
serde = { version = "1", features = ["derive"] }
serde_json = "1"

[build-dependencies]
tauri-plugin = { version = "2", features = ["build"] }
```

`plugins/tauri-plugin-watch-link/build.rs`:

```rust
fn main() {
    tauri_plugin::Builder::new(&[]).ios_path("ios").build();
}
```

- [ ] **Step 2: Write the handle with its off-iOS test** `plugins/tauri-plugin-watch-link/src/lib.rs`

```rust
//! CaveCAD on iPhone and the Apple Watch remote (docs/WATCH-LINK.md):
//! - the Swift side owns the `WCSession`; what the watch sends is put into the page as
//!   `window.__cavecadWatch(<message>)` (re-serialized JSON only), as `ble.rs` does for Bluetooth;
//! - the page sends status (latest only) and events, replies to commands, and keeps the phone awake and dim
//!   during a survey.
//!
//! The Swift side is `ios/Sources/WatchLinkPlugin.swift`. The app's commands (`src/watch.rs`) call
//! [`WatchLink`]. Off iOS every call fails with [`NOT_HERE`].

use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use tauri::plugin::{Builder, TauriPlugin};
use tauri::{Manager, Runtime};

#[cfg(target_os = "ios")]
tauri::ios_plugin_binding!(init_plugin_watch_link);

/// The error every call gives off iOS.
pub const NOT_HERE: &str = "only in CaveCAD on iPhone";

/// The watch as the phone sees it.
#[derive(Clone, Debug, Default, Deserialize, Serialize)]
pub struct LinkState {
    /// This device can talk to a watch at all.
    pub supported: bool,
    /// A watch is paired.
    pub paired: bool,
    /// CaveCAD is installed on it.
    pub installed: bool,
    /// It can be messaged right now.
    pub reachable: bool,
}

#[derive(Deserialize)]
struct Sent {
    sent: bool,
}

/// The plugin's handle, kept in the app's state.
pub struct WatchLink<R: Runtime>(#[allow(dead_code)] Option<tauri::plugin::PluginHandle<R>>);

impl<R: Runtime> WatchLink<R> {
    /// Sends one message to the watch: `latest` as the application context (status), else a live
    /// message (events; dropped when the watch is not reachable). True when it went.
    pub fn send(&self, json: &str, latest: bool) -> Result<bool, String> {
        self.call::<Sent>("send", serde_json::json!({ "json": json, "latest": latest }))
            .map(|s| s.sent)
    }

    /// Answers the watch command `id` with `json` (a reply message).
    pub fn reply(&self, id: &str, json: &str) -> Result<(), String> {
        self.call::<serde_json::Value>("reply", serde_json::json!({ "id": id, "json": json }))
            .map(|_| ())
    }

    /// Keeps the phone from locking (`on`), and dims it while on (`dim`).
    pub fn set_awake(&self, on: bool, dim: bool) -> Result<(), String> {
        self.call::<serde_json::Value>("setAwake", serde_json::json!({ "on": on, "dim": dim }))
            .map(|_| ())
    }

    /// The watch as the phone sees it now.
    pub fn state(&self) -> Result<LinkState, String> {
        self.call("state", serde_json::json!({}))
    }

    fn call<T: DeserializeOwned>(&self, cmd: &str, args: serde_json::Value) -> Result<T, String> {
        match &self.0 {
            #[cfg(target_os = "ios")]
            Some(h) => h.run_mobile_plugin(cmd, args).map_err(|e| e.to_string()),
            #[cfg(not(target_os = "ios"))]
            Some(_) => {
                let _ = (cmd, args);
                Err(NOT_HERE.into())
            }
            None => {
                let _ = (cmd, args);
                Err(NOT_HERE.into())
            }
        }
    }
}

/// The plugin: registers the Swift side on iOS and puts a [`WatchLink`] in the app's state.
pub fn init<R: Runtime>() -> TauriPlugin<R> {
    Builder::new("watch-link")
        .setup(|app, _api| {
            #[cfg(target_os = "ios")]
            let h = Some(_api.register_ios_plugin(init_plugin_watch_link)?);
            #[cfg(not(target_os = "ios"))]
            let h = None;
            app.manage(WatchLink::<R>(h));
            Ok(())
        })
        .build()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn off_ios_every_call_says_not_here() {
        let w: WatchLink<tauri::Wry> = WatchLink(None);
        assert_eq!(w.send("{}", true).unwrap_err(), NOT_HERE);
        assert_eq!(w.reply("c1", "{}").unwrap_err(), NOT_HERE);
        assert_eq!(w.set_awake(true, true).unwrap_err(), NOT_HERE);
        assert_eq!(w.state().unwrap_err(), NOT_HERE);
    }
}
```

Run: `cd apps/desktop/src-tauri/plugins/tauri-plugin-watch-link && cargo test`
Expected: PASS (the test exercises the off-iOS path, which is the only one runnable on the Mac). If it fails to build, fix the crate before going on.

- [ ] **Step 3: Swift package and plugin**

`ios/Package.swift`:

```swift
// swift-tools-version:5.5
import PackageDescription

let package = Package(
  name: "tauri-plugin-watch-link",
  platforms: [
    .iOS(.v15)
  ],
  products: [
    .library(
      name: "tauri-plugin-watch-link",
      type: .static,
      targets: ["tauri-plugin-watch-link"])
  ],
  dependencies: [
    .package(name: "Tauri", path: "../.tauri/tauri-api")
  ],
  targets: [
    .target(
      name: "tauri-plugin-watch-link",
      dependencies: [
        .byName(name: "Tauri")
      ],
      path: "Sources")
  ]
)
```

`ios/Sources/WatchLinkPlugin.swift`:

```swift
// CaveCAD on iPhone <-> the CaveCAD watch app (docs/WATCH-LINK.md). Every message travels as ["json": "<JSON>"].
// Inbound messages are parsed and re-serialized before they reach the page, so only JSON objects ever get there.

import Foundation
import Tauri
import UIKit
import WatchConnectivity
import WebKit

struct SendArgs: Decodable {
  let json: String
  let latest: Bool
}

struct ReplyArgs: Decodable {
  let id: String
  let json: String
}

struct AwakeArgs: Decodable {
  let on: Bool
  let dim: Bool
}

class WatchLinkPlugin: Plugin, WCSessionDelegate {
  private weak var web: WKWebView?
  /// Reply handlers of watch commands waiting for the page's answer, by command id (main queue only).
  private var replies: [String: ([String: Any]) -> Void] = [:]
  /// Brightness before dimming, to put back.
  private var savedBrightness: CGFloat?

  override func load(webview: WKWebView) {
    web = webview
    if WCSession.isSupported() {
      let s = WCSession.default
      s.delegate = self
      s.activate()
    }
    NotificationCenter.default.addObserver(
      self, selector: #selector(resign), name: UIApplication.willResignActiveNotification, object: nil)
  }

  // ---- into the page ----

  private func deliver(_ js: String) {
    DispatchQueue.main.async {
      self.web?.evaluateJavaScript("window.__cavecadWatch && window.__cavecadWatch(\(js))", completionHandler: nil)
    }
  }

  /// The JSON object inside a WatchConnectivity payload, re-serialized; nil for anything else.
  static func clean(_ payload: [String: Any]) -> (String, [String: Any])? {
    guard let s = payload["json"] as? String, let d = s.data(using: .utf8),
      let obj = try? JSONSerialization.jsonObject(with: d) as? [String: Any],
      let out = try? JSONSerialization.data(withJSONObject: obj),
      let js = String(data: out, encoding: .utf8)
    else { return nil }
    return (js, obj)
  }

  private func pushState() {
    let s = WCSession.default
    deliver(
      "{\"type\":\"link\",\"paired\":\(s.isPaired),\"installed\":\(s.isWatchAppInstalled),\"reachable\":\(s.isReachable)}")
  }

  // ---- WCSessionDelegate ----

  func session(_ session: WCSession, activationDidCompleteWith state: WCSessionActivationState, error: Error?) {
    NSLog("[watch-link] activated state=%d error=%@", state.rawValue, String(describing: error))
    pushState()
  }
  func sessionDidBecomeInactive(_ session: WCSession) {}
  func sessionDidDeactivate(_ session: WCSession) { session.activate() }
  func sessionReachabilityDidChange(_ session: WCSession) { pushState() }
  func sessionWatchStateDidChange(_ session: WCSession) { pushState() }

  func session(
    _ session: WCSession, didReceiveMessage message: [String: Any],
    replyHandler: @escaping ([String: Any]) -> Void
  ) {
    guard let (js, obj) = Self.clean(message) else {
      replyHandler(["json": "{\"v\":1,\"type\":\"reply\",\"id\":\"\",\"ok\":false,\"error\":\"bad message\"}"])
      return
    }
    if let id = obj["id"] as? String {
      DispatchQueue.main.async {
        self.replies[id] = replyHandler
        DispatchQueue.main.asyncAfter(deadline: .now() + 5) { self.replies.removeValue(forKey: id) }
      }
    }
    deliver(js)
  }

  func session(_ session: WCSession, didReceiveMessage message: [String: Any]) {
    if let (js, _) = Self.clean(message) { deliver(js) }
  }

  func session(_ session: WCSession, didReceiveUserInfo userInfo: [String: Any] = [:]) {
    if let (js, _) = Self.clean(userInfo) { deliver(js) }
  }

  // ---- commands from the page ----

  @objc public func send(_ invoke: Invoke) throws {
    let a = try invoke.parseArgs(SendArgs.self)
    guard WCSession.isSupported() else { return invoke.resolve(["sent": false]) }
    let s = WCSession.default
    guard s.activationState == .activated, s.isPaired, s.isWatchAppInstalled else {
      return invoke.resolve(["sent": false])
    }
    if a.latest {
      do {
        try s.updateApplicationContext(["json": a.json])
        invoke.resolve(["sent": true])
      } catch {
        invoke.reject("status not sent: \(error.localizedDescription)")
      }
    } else if s.isReachable {
      s.sendMessage(["json": a.json], replyHandler: nil, errorHandler: nil)
      invoke.resolve(["sent": true])
    } else {
      invoke.resolve(["sent": false])
    }
  }

  @objc public func reply(_ invoke: Invoke) throws {
    let a = try invoke.parseArgs(ReplyArgs.self)
    DispatchQueue.main.async {
      self.replies.removeValue(forKey: a.id)?(["json": a.json])
      invoke.resolve([:])
    }
  }

  @objc public func setAwake(_ invoke: Invoke) throws {
    let a = try invoke.parseArgs(AwakeArgs.self)
    DispatchQueue.main.async {
      UIApplication.shared.isIdleTimerDisabled = a.on
      if a.on && a.dim {
        if self.savedBrightness == nil { self.savedBrightness = UIScreen.main.brightness }
        UIScreen.main.brightness = 0.05
      } else {
        self.restoreBrightness()
      }
      invoke.resolve([:])
    }
  }

  @objc public func state(_ invoke: Invoke) {
    let ok = WCSession.isSupported()
    let s = WCSession.default
    invoke.resolve([
      "supported": ok, "paired": ok && s.isPaired, "installed": ok && s.isWatchAppInstalled,
      "reachable": ok && s.isReachable,
    ])
  }

  // ---- leaving the app: never leave the phone stuck awake or dark ----

  @objc func resign() {
    DispatchQueue.main.async {
      UIApplication.shared.isIdleTimerDisabled = false
      self.restoreBrightness()
    }
  }

  private func restoreBrightness() {
    if let b = savedBrightness {
      UIScreen.main.brightness = b
      savedBrightness = nil
    }
  }
}

@_cdecl("init_plugin_watch_link")
func initPlugin() -> Plugin {
  NSLog("[watch-link] plugin loaded")
  return WatchLinkPlugin()
}
```

- [ ] **Step 4: The app's commands** `apps/desktop/src-tauri/src/watch.rs`

The plugin's Swift calls hop to the main queue, so every command is `async` and runs the call on a blocking thread (a sync Tauri command runs on the main thread and would wait on itself).

```rust
//! The Apple Watch remote's doors for the page (`apps/web/src/lib/watch-link.svelte.ts`). The work is in
//! `tauri-plugin-watch-link`; off iOS each call answers with its "not here" error.

use tauri::{AppHandle, Manager, State};
use tauri_plugin_watch_link::{LinkState, WatchLink};

/// The largest message the page may send (a status is well under 4 KB).
const MAX_JSON: usize = 16 * 1024;

fn link(app: &AppHandle) -> State<'_, WatchLink<tauri::Wry>> {
    app.state::<WatchLink<tauri::Wry>>()
}

async fn blocking<T: Send + 'static>(
    app: &AppHandle,
    f: impl FnOnce(&WatchLink<tauri::Wry>) -> Result<T, String> + Send + 'static,
) -> Result<T, String> {
    let handle = app.clone();
    tauri::async_runtime::spawn_blocking(move || f(&link(&handle)))
        .await
        .map_err(|e| e.to_string())?
}

/// Sends a status (`latest`) or an event to the watch. True when it went.
#[tauri::command]
pub async fn watch_send(app: AppHandle, json: String, latest: bool) -> Result<bool, String> {
    if json.len() > MAX_JSON {
        return Err("watch message too large".into());
    }
    blocking(&app, move |w| w.send(&json, latest)).await
}

/// Answers a watch command.
#[tauri::command]
pub async fn watch_reply(app: AppHandle, id: String, json: String) -> Result<(), String> {
    if json.len() > MAX_JSON {
        return Err("watch message too large".into());
    }
    blocking(&app, move |w| w.reply(&id, &json)).await
}

/// Keeps the phone awake (and dim) during a survey driven from the watch, or lets it lock again.
#[tauri::command]
pub async fn watch_awake(app: AppHandle, on: bool, dim: bool) -> Result<(), String> {
    blocking(&app, move |w| w.set_awake(on, dim)).await
}

/// The watch as the phone sees it.
#[tauri::command]
pub async fn watch_state(app: AppHandle) -> Result<LinkState, String> {
    blocking(&app, |w| w.state()).await
}
```

- [ ] **Step 5: Register**

`apps/desktop/src-tauri/Cargo.toml`, after line 33:

```toml
tauri-plugin-watch-link = { path = "plugins/tauri-plugin-watch-link" }
```

`apps/desktop/src-tauri/src/lib.rs`: add `mod watch;` next to the other `mod` lines; after `.plugin(tauri_plugin_capture_link::init())` add `.plugin(tauri_plugin_watch_link::init())`; at the end of `generate_handler![…]` add:

```rust
            capture::capture_section,
            watch::watch_send,
            watch::watch_reply,
            watch::watch_awake,
            watch::watch_state
```

(replacing the existing last line `capture::capture_section` so the list keeps one trailing item without a comma).

- [ ] **Step 6: Check and build for the simulator**

Run: `cd apps/desktop/src-tauri && cargo test && cargo clippy --all-targets -- -D warnings && cargo fmt -p tauri-plugin-watch-link --check`
Expected: all pass.

Run (from `apps/desktop`, with `VITE_PASS_PUBLIC_KEY=x VITE_NO_UPDATE=1 VITE_ACCOUNT_BASE=https://api.cavecad.com` exported): `npx tauri ios build --debug --target aarch64-sim 2>&1 | tail -20`
Expected: ends with the bundle path `…/gen/apple/build/arm64-sim/CaveCAD.app` and no Swift errors.

- [ ] **Step 7: Commit**

```bash
git add apps/desktop/src-tauri/plugins/tauri-plugin-watch-link apps/desktop/src-tauri/src/watch.rs apps/desktop/src-tauri/src/lib.rs apps/desktop/src-tauri/Cargo.toml apps/desktop/src-tauri/Cargo.lock
git commit -m "feat(ios): watch link plugin: WatchConnectivity relay, keep-awake and dimming"
```

---

### Task 4: `watch-link.svelte.ts`, the web app's door to the watch

**Goal:** On iPhone, the survey's state goes to the watch as `status` (on every change, at most 4 per second), new shots and link drops go as `event`s, watch commands run through the survey store and get replies, and the phone stays awake and dim while a survey link is up and a watch has the app.

**Files:**
- Create: `apps/web/src/lib/watch-link.svelte.ts` (`.svelte.ts` because it uses runes)
- Modify: `apps/web/src/App.svelte:182` (start it next to `startCaptureShare`)

**Acceptance Criteria:**
- [ ] In a browser (no `__TAURI_INTERNALS__`) `startWatchLink()` returns without calling anything
- [ ] Status is sent with `latest: true` whenever the survey snapshot, link status, units or watch link change, throttled to 250 ms
- [ ] Events are sent with `latest: false` with increasing `seq` shared with status
- [ ] A `cmd` from the watch runs via `runCommand` with the real survey actions and is answered with `watch_reply`
- [ ] `watch_awake(on=true, dim=true)` while `survey.status === 'connected'` and the watch app is installed; `on=false` otherwise; re-applied when the page becomes visible again
- [ ] `npx svelte-check --threshold error` in `apps/web` reports 0 errors

**Verify:** `cd apps/web && npx svelte-check --threshold error && npm run test:watchlink` → 0 errors, `watch link: ok`

**Steps:**

- [ ] **Step 1: Write `apps/web/src/lib/watch-link.svelte.ts`**

```ts
// The Apple Watch remote, as the web app sees it (docs/WATCH-LINK.md). The only door to the watch: the plugin
// (apps/desktop/src-tauri/plugins/tauri-plugin-watch-link) puts what the watch sends into the page as
// `window.__cavecadWatch(msg)`; this answers through the app's `watch_*` commands. What a message means is in
// `watch-protocol.ts` (pure, tested); this file only wires it to the survey store. In a browser it does nothing.
import { cave } from './cave.svelte';
import { engine } from './engine';
import { accept, discard, laser, nextStation, survey, takeShot, undoLast } from './survey.svelte';
import type { LinkStatus, Snapshot } from './survey-types';
import { buildStatus, eventsBetween, parseInbound, runCommand, type WatchActions, type WatchInbound } from './watch-protocol';

type Invoke = (cmd: string, args?: Record<string, unknown>) => Promise<unknown>;
const invoke = (): Invoke | undefined => (window as unknown as { __TAURI_INTERNALS__?: { invoke: Invoke } }).__TAURI_INTERNALS__?.invoke;

/** At most this often a status goes to the watch. */
const STATUS_EVERY_MS = 250;

const watch = { installed: false, reachable: false };
let seq = 1;
let prevSnap: Snapshot | null = null;
let prevLink: LinkStatus = 'idle';
let statusTimer: ReturnType<typeof setTimeout> | undefined;
let awake = false;

const call = (cmd: string, args?: Record<string, unknown>) => invoke()?.(cmd, args).catch(() => undefined);

/** The snapshot the survey store mirrors, rebuilt from its fields (the store keeps no copy of the raw one). */
function snapshot(): Snapshot {
  return {
    state: survey.state,
    instruction: survey.instruction,
    standing: survey.standing,
    auto: survey.auto,
    groups_legs: survey.groupsLegs,
    held: survey.held,
    waiting: survey.waiting,
    last: survey.last,
    log: survey.log,
    message: survey.message,
    standing_walls: survey.standingWalls,
  } as Snapshot;
}

/** The standing station's id, or null when it is not in the cave yet. */
function standingId(label: string): string | null {
  if (!label) return null;
  try {
    return engine.stationRows(false).find((r) => r.station === label)?.id ?? null;
  } catch {
    return null;
  }
}

const actions: WatchActions = {
  undo: () => undoLast(),
  nextStation,
  accept,
  discard,
  laser,
  fire: () => takeShot(), // one shot now (the phone's shot button aims first on an X1; the watch fires outright)
  canLaser: () => survey.canLaser,
};

function sendStatus() {
  const snap = snapshot();
  const status = buildStatus({ snap, seq: seq++, standingId: standingId(snap.standing), link: survey.status, laser: null, units: cave.units, phoneBattery: null });
  void call('watch_send', { json: JSON.stringify(status), latest: true });
}

/** Called whenever something the watch shows may have changed. */
function changed() {
  if (!watch.installed) return;
  const snap = snapshot();
  for (const e of eventsBetween(prevSnap, snap, prevLink, survey.status, seq)) {
    seq = e.seq + 1;
    void call('watch_send', { json: JSON.stringify(e), latest: false });
  }
  prevSnap = $state.snapshot(snap) as Snapshot;
  prevLink = survey.status;
  clearTimeout(statusTimer);
  statusTimer = setTimeout(sendStatus, STATUS_EVERY_MS);
  setAwake(survey.status === 'connected');
}

function setAwake(on: boolean) {
  if (on === awake) return;
  awake = on;
  void call('watch_awake', { on, dim: on });
}

function received(m: WatchInbound) {
  if (m.type === 'cmd') {
    const reply = runCommand(m, actions);
    void call('watch_reply', { id: m.id, json: JSON.stringify(reply) });
  }
  // note and baro: phase 2
}

/** Starts the watch link (CaveCAD on iPhone; a no-op elsewhere). */
export async function startWatchLink() {
  if (!invoke()) return;
  (window as unknown as { __cavecadWatch?: (m: unknown) => void }).__cavecadWatch = (m) => {
    const o = m as { type?: string; installed?: boolean; reachable?: boolean };
    if (o?.type === 'link') {
      watch.installed = !!o.installed;
      watch.reachable = !!o.reachable;
      changed();
      return;
    }
    const parsed = parseInbound(JSON.stringify(m));
    if ('error' in parsed) return;
    received(parsed);
  };
  const st = (await call('watch_state')) as { installed?: boolean; reachable?: boolean } | undefined;
  watch.installed = !!st?.installed;
  watch.reachable = !!st?.reachable;
  $effect.root(() => {
    $effect(() => {
      // read what the watch shows, so this runs again when any of it changes
      void [survey.log, survey.waiting, survey.message, survey.standing, survey.standingWalls, survey.held, survey.state, survey.status, cave.units];
      changed();
    });
  });
  document.addEventListener('visibilitychange', () => {
    if (document.visibilityState !== 'visible') return;
    awake = false; // the phone let go when the app left the screen: ask again
    changed();
  });
}
```

- [ ] **Step 2: Start it in `apps/web/src/App.svelte`**

Add the import after line 3:

```ts
  import { startWatchLink } from './lib/watch-link.svelte';
```

and change line 182 to:

```ts
        void startCaptureShare().then(startCaptureShots); // CaveCAD on iPhone/iPad: stations to Capture, its LiDAR rooms back
        void startWatchLink(); // CaveCAD on iPhone: the Apple Watch remote
```

- [ ] **Step 3: Check**

Run: `cd apps/web && npx svelte-check --threshold error`
Expected: 0 errors. If `engine.stationRows` throws before a cave is open, `standingId` already catches it.

Run: `cd apps/web && npm run test:watchlink`
Expected: `watch link: ok`.

- [ ] **Step 4: Commit**

```bash
git add apps/web/src/lib/watch-link.svelte.ts apps/web/src/App.svelte
git commit -m "feat(web): watch link door: status, haptic events, commands, keep-awake"
```

---

### Task 5: `WatchLinkKit` Swift package (contract types for the watch)

**Goal:** The watch's Codable types for every message, decoding by `type`, encoding, and length formatting in the View tab's units, tested on macOS against the same fixtures.

**Files:**
- Create: `apps/watch/WatchLinkKit/Package.swift`
- Create: `apps/watch/WatchLinkKit/Sources/WatchLinkKit/Messages.swift`
- Create: `apps/watch/WatchLinkKit/Tests/WatchLinkKitTests/FixtureTests.swift`

**Acceptance Criteria:**
- [ ] Every fixture in `docs/watch-link/fixtures` decodes with `decodeAny`, and status/event/reply/cmd/note/baro round-trip (decode -> encode -> decode equal)
- [ ] `formatLength(1.2, units: "metric")` == `"1.2 m"`, `formatLength(1.2, units: "imperial")` == `"3.9 ft"`
- [ ] A status with `v: 2` throws `WatchLinkError.version`

**Verify:** `cd apps/watch/WatchLinkKit && swift test 2>&1 | tail -3` → `Test Suite 'All tests' passed` (or swift-testing's "passed")

**Steps:**

- [ ] **Step 1: Package.swift**

```swift
// swift-tools-version:5.9
import PackageDescription

let package = Package(
  name: "WatchLinkKit",
  platforms: [.watchOS(.v10), .iOS(.v17), .macOS(.v14)],
  products: [.library(name: "WatchLinkKit", targets: ["WatchLinkKit"])],
  targets: [
    .target(name: "WatchLinkKit"),
    .testTarget(name: "WatchLinkKitTests", dependencies: ["WatchLinkKit"]),
  ]
)
```

- [ ] **Step 2: Write the failing tests** `Tests/WatchLinkKitTests/FixtureTests.swift`

```swift
import Foundation
import XCTest
@testable import WatchLinkKit

final class FixtureTests: XCTestCase {
  /// docs/watch-link/fixtures, found from this file's path (apps/watch/WatchLinkKit/Tests/WatchLinkKitTests/).
  static let fixtures = URL(fileURLWithPath: #filePath)
    .deletingLastPathComponent().deletingLastPathComponent().deletingLastPathComponent()
    .deletingLastPathComponent().deletingLastPathComponent().deletingLastPathComponent()
    .appendingPathComponent("docs/watch-link/fixtures")

  func text(_ name: String) throws -> String {
    try String(contentsOf: Self.fixtures.appendingPathComponent(name), encoding: .utf8)
  }

  func testEveryFixtureDecodes() throws {
    let names = try FileManager.default.contentsOfDirectory(atPath: Self.fixtures.path).filter { $0.hasSuffix(".json") }
    XCTAssertGreaterThanOrEqual(names.count, 8)
    for n in names { XCTAssertNoThrow(try decodeAny(text(n)), n) }
  }

  func testStatusFields() throws {
    guard case .status(let s) = try decodeAny(text("status-splay.json")) else { return XCTFail("not a status") }
    XCTAssertEqual(s.standing?.label, "A8")
    XCTAssertEqual(s.standing?.id, "stn-a8")
    XCTAssertEqual(s.last?.kind, .splay)
    XCTAssertEqual(s.walls?.left, 1.2)
    XCTAssertNil(s.walls?.up)
    XCTAssertEqual(s.missing, ["right", "up", "down"])
    XCTAssertEqual(s.splaysHere, 1)
    XCTAssertNil(s.held)
  }

  func testRoundTrip() throws {
    for n in ["status-splay.json", "event-leg.json", "event-group.json", "cmd-undo.json", "reply-ok.json", "reply-error.json", "note.json", "baro.json"] {
      let a = try decodeAny(text(n))
      let b = try decodeAny(a.json())
      XCTAssertEqual(a, b, n)
    }
  }

  func testWrongVersion() throws {
    let t = try text("status-splay.json").replacingOccurrences(of: "\"v\": 1", with: "\"v\": 2")
    XCTAssertThrowsError(try decodeAny(t)) { XCTAssertEqual($0 as? WatchLinkError, .version) }
  }

  func testLengths() {
    XCTAssertEqual(formatLength(1.2, units: "metric"), "1.2 m")
    XCTAssertEqual(formatLength(1.2, units: "imperial"), "3.9 ft")
    XCTAssertEqual(formatLength(12.44, units: "metric"), "12.44 m")
    XCTAssertEqual(formatLength(nil, units: "metric"), "—")
  }
}
```

Run: `cd apps/watch/WatchLinkKit && swift test`
Expected: FAIL to compile (`cannot find 'decodeAny' in scope`).

- [ ] **Step 3: Write `Sources/WatchLinkKit/Messages.swift`**

```swift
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
}

public struct Baro: Codable, Equatable, Sendable {
  public var v: Int = watchLinkVersion
  public var type: String = "baro"
  public var station: String
  public var metres: Double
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
  guard let m = metres else { return "—" }
  let imperial = units == "imperial"
  let v = imperial ? m / 0.3048 : m
  let digits = imperial ? 1 : 2
  var s = String(format: "%.\(digits)f", v)
  while s.contains(".") && (s.hasSuffix("0") || s.hasSuffix(".")) { s.removeLast() }
  return "\(s) \(imperial ? "ft" : "m")"
}
```

- [ ] **Step 4: Run the tests**

Run: `cd apps/watch/WatchLinkKit && swift test 2>&1 | tail -5`
Expected: all 5 tests pass. (Encoding drops nil keys; the round-trip compares decoded values, so that is fine.)

- [ ] **Step 5: Commit**

```bash
git add apps/watch/WatchLinkKit
git commit -m "feat(watch): WatchLinkKit: contract types, decoding, lengths, fixture tests"
```

---

### Task 6: The watch app (Shot, Station, Status pages) in the iOS project

**Goal:** A watchOS app, embedded in the iPhone app, that keeps the latest status from the phone, plays one haptic per event, shows three vertical pages, and sends Undo / Next station / Accept / Discard with a 3 s reply timeout.

**Files:**
- Create: `apps/watch/CaveCADWatch/CaveCADWatchApp.swift`
- Create: `apps/watch/CaveCADWatch/PhoneLink.swift`
- Create: `apps/watch/CaveCADWatch/Pages.swift`
- Create: `apps/watch/CaveCADWatch/Info.plist` (generated by XcodeGen from `info.properties`)
- Modify: `apps/desktop/src-tauri/gen/apple/project.yml` (package, watch target, iOS target dependency)
- Regenerate: `apps/desktop/src-tauri/gen/apple/cavecad-desktop.xcodeproj` (`xcodegen generate`)

**Acceptance Criteria:**
- [ ] `xcodebuild -scheme CaveCADWatch -destination 'platform=watchOS Simulator,name=Apple Watch Ultra 4 (49mm)' build` succeeds
- [ ] The iPhone app build (`npx tauri ios build --debug --target aarch64-sim`) still succeeds and `CaveCAD.app/Watch/CaveCADWatch.app` exists inside it
- [ ] With no status the watch shows "Start a survey on your phone"; with the phone unreachable the buttons are greyed and it shows "Open CaveCAD on your phone"
- [ ] A status with another `v` shows "Update CaveCAD on phone or watch"

**Verify:** `ls apps/desktop/src-tauri/gen/apple/build/arm64-sim/CaveCAD.app/Watch/` → `CaveCADWatch.app`

**Steps:**

- [ ] **Step 1: `CaveCADWatchApp.swift`**

```swift
import SwiftUI

@main
struct CaveCADWatchApp: App {
  @State private var link = PhoneLink()

  var body: some Scene {
    WindowGroup {
      Pages().environment(link)
    }
  }
}
```

- [ ] **Step 2: `PhoneLink.swift`**

```swift
// The watch's side of the watch link (docs/WATCH-LINK.md): keeps the latest status, plays one haptic per event,
// sends commands and waits up to 3 s for each reply. No survey logic: the phone decides everything.

import Foundation
import Observation
import WatchConnectivity
import WatchKit
import WatchLinkKit

@MainActor
@Observable
final class PhoneLink: NSObject, WCSessionDelegate {
  private(set) var status: Status?
  private(set) var reachable = false
  private(set) var versionMismatch = false
  /// A short line under the buttons: the last command's error, or "Phone didn't answer".
  private(set) var notice = ""
  private var lastSeq = 0

  override init() {
    super.init()
    if WCSession.isSupported() {
      WCSession.default.delegate = self
      WCSession.default.activate()
    }
  }

  // ---- incoming ----

  private func take(_ payload: [String: Any]) {
    guard let text = payload["json"] as? String else { return }
    do {
      switch try decodeAny(text) {
      case .status(let s):
        versionMismatch = false
        status = s
      case .event(let e):
        guard e.seq > lastSeq else { return }
        lastSeq = e.seq
        buzz(e.kind)
      default:
        break
      }
    } catch WatchLinkError.version {
      versionMismatch = true
    } catch {}
  }

  private func buzz(_ kind: EventKind) {
    let d = WKInterfaceDevice.current()
    switch kind {
    case .splay: d.play(.click)
    case .group:
      d.play(.click)
      DispatchQueue.main.asyncAfter(deadline: .now() + 0.25) { d.play(.click) }
    case .leg: d.play(.success)
    case .refused, .link_lost: d.play(.failure)
    }
  }

  // ---- outgoing ----

  /// Commands sent and not answered yet, by id.
  private var pending: Set<String> = []

  func send(_ name: CommandName) {
    guard reachable, !versionMismatch else {
      WKInterfaceDevice.current().play(.failure)
      return
    }
    let cmd = Command(name: name)
    guard let json = try? Message.cmd(cmd).json() else { return }
    let id = cmd.id
    notice = ""
    pending.insert(id)
    WCSession.default.sendMessage(
      ["json": json],
      replyHandler: { reply in
        let text = reply["json"] as? String
        Task { @MainActor in self.answered(id, text) }
      },
      errorHandler: { _ in
        Task { @MainActor in self.answered(id, nil) }
      })
    DispatchQueue.main.asyncAfter(deadline: .now() + 3) {
      if self.pending.remove(id) != nil { self.fail("Phone didn't answer") }
    }
  }

  private func answered(_ id: String, _ text: String?) {
    guard pending.remove(id) != nil else { return }  // too late: the timeout already spoke
    guard let text, case .reply(let r)? = try? decodeAny(text) else { return fail("Phone didn't answer") }
    if !r.ok { fail(r.error ?? "Didn't work") }
  }

  private func fail(_ why: String) {
    notice = why
    WKInterfaceDevice.current().play(.failure)
  }

  // ---- WCSessionDelegate (called off the main actor) ----

  nonisolated func session(_ session: WCSession, activationDidCompleteWith state: WCSessionActivationState, error: Error?) {
    let ctx = session.receivedApplicationContext
    let r = session.isReachable
    Task { @MainActor in
      self.reachable = r
      self.take(ctx)
    }
  }

  nonisolated func sessionReachabilityDidChange(_ session: WCSession) {
    let r = session.isReachable
    Task { @MainActor in self.reachable = r }
  }

  nonisolated func session(_ session: WCSession, didReceiveApplicationContext ctx: [String: Any]) {
    Task { @MainActor in self.take(ctx) }
  }

  nonisolated func session(_ session: WCSession, didReceiveMessage message: [String: Any]) {
    Task { @MainActor in self.take(message) }
  }
}
```

If the compiler rejects passing `[String: Any]` into the `Task` under strict concurrency, extract `payload["json"] as? String` before the `Task` and pass the `String` instead (change `take` to take a `String?`).

- [ ] **Step 3: `Pages.swift`**

```swift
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
```

- [ ] **Step 4: Add the target to `project.yml`**

After the `fileGroups:` line add:

```yaml
packages:
  WatchLinkKit:
    path: ../../../../watch/WatchLinkKit
```

Under `targets:` add (sibling of `cavecad-desktop_iOS`):

```yaml
  CaveCADWatch:
    type: application
    platform: watchOS
    deploymentTarget: "10.0"
    sources:
      - path: ../../../../watch/CaveCADWatch
    info:
      path: ../../../../watch/CaveCADWatch/Info.plist
      properties:
        CFBundleDisplayName: CaveCAD
        CFBundleShortVersionString: 0.0.1
        CFBundleVersion: "0.0.1"
        WKApplication: true
        WKCompanionAppBundleIdentifier: app.cavecad.desktop
    settings:
      base:
        PRODUCT_BUNDLE_IDENTIFIER: app.cavecad.desktop.watchkitapp
        PRODUCT_NAME: CaveCADWatch
        TARGETED_DEVICE_FAMILY: 4
        SWIFT_VERSION: "5.0"
        GENERATE_INFOPLIST_FILE: false
    dependencies:
      - package: WatchLinkKit
```

In `cavecad-desktop_iOS` → `dependencies:` add at the top:

```yaml
      - target: CaveCADWatch
```

- [ ] **Step 5: Regenerate and build the watch app alone**

Run: `cd apps/desktop/src-tauri/gen/apple && xcodegen generate`
Expected: `Created project at …/cavecad-desktop.xcodeproj`.

Run: `xcodebuild -project cavecad-desktop.xcodeproj -scheme CaveCADWatch -destination 'platform=watchOS Simulator,name=Apple Watch Ultra 4 (49mm)' -configuration debug build 2>&1 | tail -5`
Expected: `** BUILD SUCCEEDED **`. Fix compile errors in the watch sources until it does.

- [ ] **Step 6: Build the iPhone app with the watch inside**

Run (from `apps/desktop`, env as in Task 3): `npx tauri ios build --debug --target aarch64-sim 2>&1 | tail -10`
Then: `ls apps/desktop/src-tauri/gen/apple/build/arm64-sim/CaveCAD.app/Watch/`
Expected: `CaveCADWatch.app`. If the folder is missing, check that the iOS target's dependency on `CaveCADWatch` produced an "Embed Watch Content" build phase in the regenerated project (`grep -n "Embed Watch Content" cavecad-desktop.xcodeproj/project.pbxproj`).

- [ ] **Step 7: Commit**

```bash
git add apps/watch/CaveCADWatch apps/desktop/src-tauri/gen/apple/project.yml apps/desktop/src-tauri/gen/apple/cavecad-desktop.xcodeproj
git commit -m "feat(watch): CaveCAD watch app: shot, station and status pages, haptics, commands"
```

---

### Task 7: End to end on the paired simulators

**Goal:** On the paired iPhone 17 + Apple Watch Ultra 4 (49mm) simulators, three agreeing simulator X1 shots fill the watch's dots and show "Leg made" with the leg buzz, splays count and fill the LRUD on the Station page, and Undo from the watch takes back the last shot on the phone, with screenshots captured as evidence.

> **USER-ORDERED GATE — NON-SKIPPABLE.** This task was requested by the user in the current conversation. It MUST NOT be closed by walking around it, by declaring it "verified inline", or by substituting a cheaper check. Close only after every item in `acceptanceCriteria` has been re-validated independently, with output captured.

**Files:**
- Create: `docs/watch-link/sim-check-2026-12-02.md` (what was run, screenshots listed, what passed)
- Create: `docs/watch-link/sim/*.png` (watch and phone screenshots)

**Acceptance Criteria:**
- [ ] Watch screenshot after the phone's simulator shoots a station: Shot page shows "Leg made" or the leg text "A? to A?" in green
- [ ] Watch screenshot of the Station page: From -> To matches the phone's Capture panel, splay count > 0, at least one L/R/U/D value shown
- [ ] Tapping Undo on the watch: the phone's capture log loses its last entry (phone screenshot before and after), and the watch's status updates (`seq` grows, last shot changes)
- [ ] With the phone app sent to the background (`xcrun simctl launch` another app or Home), the watch shows "Open CaveCAD on your phone" and Undo is greyed
- [ ] `docs/watch-link/sim-check-2026-12-02.md` lists each check with its screenshot file

**Verify:** `ls docs/watch-link/sim/*.png | wc -l` → at least 5, and the check file names each

**Steps:**

- [ ] **Step 1: Boot the pair and open the panel for Nathan**

Use `mcp__Claude_Code_iOS_Simulator__control` `attach` with device `iPhone 17` first (so Nathan can watch), then boot the watch: `xcrun simctl boot 982DD13D-0A49-4F01-ABC2-3439438D2211`. The pair `9A23FB69-33B7-499B-BA6B-A54971490084` (iPhone 17 + Apple Watch Ultra 4 (49mm)) already exists; check `xcrun simctl list pairs | grep -A2 9A23FB69` says `(active, connected)` once both are booted.

- [ ] **Step 2: Install**

`launch` action with `app_path` `…/cavecad-rs-watch/apps/desktop/src-tauri/gen/apple/build/arm64-sim/CaveCAD.app` on `iPhone 17`. Installing the iPhone app on a paired simulator installs the embedded watch app too; if it does not appear on the watch within a minute, install it directly: `xcrun simctl install 982DD13D-0A49-4F01-ABC2-3439438D2211 …/CaveCAD.app/Watch/CaveCADWatch.app` and launch it with `xcrun simctl launch 982DD13D-0A49-4F01-ABC2-3439438D2211 app.cavecad.desktop.watchkitapp`.

If the phone app asks to sign in, stop and ask Nathan to sign in on the simulator himself (never sign in for him). Open Pitfall Cave (the default test cave).

- [ ] **Step 3: Start the simulated X1**

On the phone: Survey tab → Simulator, device X1, connect. Screenshot the phone (`docs/watch-link/sim/01-phone-sim-connected.png`) and the watch (`xcrun simctl io 982DD13D-0A49-4F01-ABC2-3439438D2211 screenshot docs/watch-link/sim/02-watch-start.png`).

- [ ] **Step 4: Shoot a station and check the watch**

Press the phone's station-to-station shot (the simulator shoots a whole station: three close shots, backsight, splays). Screenshot the watch Shot page (`03-watch-leg.png`). Move to the Station page with `control` `swipe` on the watch's UDID from (100, 180) to (100, 60) (start more than 4 pt from the edge), screenshot it (`04-watch-station.png`), and compare From -> To with the phone's Capture panel (`05-phone-capture.png`). If the swipe does not change page on the watch simulator, record that in the check file and check the Station page by turning the Digital Crown in the Simulator app by hand with Nathan.

- [ ] **Step 5: Undo from the watch**

Tap Undo on the watch (`control` `tap` with device the watch's UDID, coordinates from its screenshot). Screenshot both (`06-watch-after-undo.png`, `07-phone-after-undo.png`). The phone's last log entry must be gone.

- [ ] **Step 6: Phone out of reach**

Press Home on the phone (`control` `button` `HOME`). Screenshot the watch (`08-watch-unreachable.png`): "Open CaveCAD on your phone", Undo greyed. Reopen CaveCAD.

- [ ] **Step 7: Write the record and commit**

`docs/watch-link/sim-check-2026-12-02.md`: one line per acceptance criterion with pass/fail and its screenshot, plus anything that did not work and why.

```bash
git add docs/watch-link/sim-check-2026-12-02.md docs/watch-link/sim
git commit -m "test(watch): phase 1 end to end on paired simulators"
```

- [ ] **Step 8: Show Nathan**

Leave the simulator panel open, list what passed and what did not, and ask whether he is happy before any device build (phase 4) or phase 2 starts.

---

## Self-review notes

- Spec phase 1 items: add-on (Task 3), `watch-link.svelte.ts` (Task 4), contract + fixtures (Task 1, checked by Tasks 2 and 5), Shot/Station/Status pages + haptics + Undo/Next station/Accept/Discard (Task 6), keep-awake and dimming (Tasks 3 and 4), simulator check (Task 7). Status fields the spec lists that are not known yet in phase 1 are sent as null (`x1.battery`, `phoneBattery`, `uploadsWaiting`, `laser`) and shown as "—"; phase 2 fills them.
- `shotsTrip` is "shots written this session" (the session log's last `n`), as `docs/WATCH-LINK.md` says.
- The "Dim screen while the watch drives" phone setting from the spec is fixed to on in phase 1 (`dim: on`); the setting itself is phase 2.
