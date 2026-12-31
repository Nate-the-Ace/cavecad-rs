# One Scans Panel Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers-extended-cc:subagent-driven-development (recommended) or superpowers-extended-cc:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** One panel called Scans does every job of today's Scans panel and of Trim & Place, in the new look, and both old panels are gone.

**Architecture:** The engine gains two answers (which one trip a page is listed under, and how far the survey moved under a sketch) and one door (Still fits). The page view already built (`PlacePage.svelte`) stays; a new list component and menu go beside it; the small Map goes, and the open Map, Profile and Cross Section draw the sketch being dragged from one shared state (`trying.now`). The panel keeps the id `scans`, so saved layouts, links and the tutorial's grid keep working.

**Tech Stack:** Rust (`cave-scans`, `cave-wasm`), Svelte 5, dockview, three.js.

**User decisions (already made, Nathan, 2026-12-31):**
- The panel is called "Scans".
- "once assigned a trip they are shown in that trip only, unassign scans are kept in their folder tree". One list, no switch.
- A page with stations from two trips: "First trip only. One place per page."
- Page complete turns to the next unfinished page.
- No small Map: "if they want to see it placed in real time they can have a Map panel open wherever they want it to be."
- No panel opens another or moves panels. Saved layouts do that.
- The new look is "the way forward when it comes to how cavecad will look."
- Desktop dock only (desktop, web, iPad). The phone has no Scans screen today and gets none here.

**Mockup:** `docs/prototypes/one-scans-panel-mockup.html`. **Spec:** `docs/superpowers/specs/2026-12-31-trim-and-place-design.md`, "What leaves Scans".

## Order and what waits

- Tasks 1 to 4 need nothing else and change no look. They can be built now.
- Tasks 5 to 7 use the new look's tokens (`--row`, `--fs`, `--fs-num`, square corners, joined tabs). They start once the branch that adds those to `apps/web/src/app.css` is merged into this one. On 2026-12-31 that branch (`claude/friendly-brahmagupta-adfe6e`) had the look as a mockup only. Never copy its values into this panel.
- Merging branches is Nathan's call each time. Trial merges with that branch and with `claude/admiring-bassi-7dc5ca` had no conflicts on 2026-12-31.

Every task ends with the hand checks in `CLAUDE.md` for what it touched, and its own commit. Commands assume
`export PATH=/opt/homebrew/opt/rustup/bin:$PATH`. Format only touched files (`rustfmt --edition 2024 <file>`).

## Files

| File (under `apps/web/src` unless said) | Job |
|---|---|
| `crates/cave-scans/src/trips.rs` | `PageTrips.home`: the one trip a page is listed under |
| `crates/cave-scans/src/sketch.rs`, `crates/cave-wasm/src/sketches.rs` | how far the survey moved under a sketch; Still fits |
| `lib/scan-list.ts` (new) | the list as plain rows: trips, folders, search, hide complete. No engine, no Svelte |
| `lib/live-scan.ts` (new) | puts the sketch being dragged into a view's placed scans |
| `lib/place.svelte.ts` | the panel's shared state |
| `components/ScanList.svelte` (new) | draws the list and its menus |
| `components/ScanReveal.svelte` (new) | the "where is this folder" question and the copied path, moved out of the old panel |
| `components/SketchTurn.svelte` (new) | the round turn handle over the Map |
| `components/PlacePage.svelte` | the page (exists) |
| `panels/ScansPanel.svelte` | rewritten: list beside page, slim, drop, empty |
| `components/tabs/ScansTab.svelte`, `scans-tab.ts` | rewritten: Add, Page, Sketch, List |
| removed at the end | `panels/PlacePanel.svelte`, `components/PlaceResult.svelte`, `components/ScanViewer.svelte`, `components/tabs/PlaceTab.svelte`, `place-tab.ts`, `lib/scans-view.svelte.ts`, handbook page `place.md` |

---

### Task 1: The one trip a page is listed under

**Goal:** `scan_page_trips` names one `home` trip per placed page, and a station shared by two trips never files a page under the wrong one.

**Why not simply the first trip:** surveys tie in. A page drawn on trip 2 that starts at A7, a station of trip 1, belongs to both trips today, so "first" would file it under trip 1. The home trip is the first trip, in trip order, that alone surveyed a station on the page. When every station is shared, it is the first trip.

**Files:**
- Modify: `crates/cave-scans/src/trips.rs` (`PageTrips`, `all_page_trips`, tests)
- Modify: `apps/web/src/lib/engine.ts` (`scanPageTrips` type)

**Acceptance Criteria:**
- [x] A page on trip 2 with a tie-in station of trip 1 has `home` = trip 2, and `trips` still lists both.
- [x] A page with stations only trip 1 has and stations only trip 2 has: `home` = trip 1.
- [x] A page whose stations are all shared: `home` = the first of its trips. A placed page on no trip's station: `home` = null.
- [x] The same answer whatever order the records arrived in.

**Verify:** `cargo test -p cave-scans trips` → all pass

**Steps:**

- [x] **Step 1: Tests.** In the `tests` module of `trips.rs`, using its `cave()` and `matched()` helpers. There, `a` is on trip 1 alone, `c` on trip 2 alone, and `b` is the tie-in (a shot of each trip).

```rust
#[test]
fn a_page_is_listed_under_one_trip_and_a_tie_in_does_not_decide_it() {
    let home = |c: &Cave| all_page_trips(&c.doc)[0].home;
    // stations of both trips: the first
    let mut c = cave();
    let (t1, t2, a, tie, st2) = (c.t1, c.t2, c.a, c.b, c.c);
    matched(&mut c.doc, t1, "map", "p.png", a);
    matched(&mut c.doc, t1, "map", "p.png", st2);
    assert_eq!(home(&c), Some(t1));
    // the tie-in and a station of trip 2 alone: trip 2, though the tie-in is on trip 1 too
    let mut c = cave();
    matched(&mut c.doc, t2, "map", "p.png", tie);
    assert_eq!(home(&c), Some(t1), "only a shared station: the first of its trips");
    matched(&mut c.doc, t2, "map", "p.png", st2);
    assert_eq!(page_trips(&c.doc, "p.png"), vec![t1, t2]);
    assert_eq!(home(&c), Some(t2));
}
```

`worked_out_the_same_whatever_order_the_records_came_in` compares whole `PageTrips`, so it covers `home` once the field exists.

- [x] **Step 2:** `cargo test -p cave-scans trips` → does not compile: no field `home`.
- [x] **Step 3: Code.**

```rust
pub struct PageTrips {
    /// The page, relative to the scans folder.
    pub path: String,
    /// Its trips, in trip order. Empty: not placed (or placed only on spots no station marks).
    pub trips: Vec<Id>,
    /// The one trip it is listed under: the first that alone surveyed a station on it, else the first of `trips`.
    /// A station two trips share (a tie-in) does not decide it.
    pub home: Option<Id>,
}

// in all_page_trips, for each (path, stations):
let of: Vec<&BTreeSet<Id>> = stations.iter().filter_map(|s| sets.get(s)).collect();
let mine: BTreeSet<Id> = of.iter().flat_map(|t| t.iter().copied()).collect();
let alone: BTreeSet<Id> = of.iter().filter(|t| t.len() == 1).flat_map(|t| t.iter().copied()).collect();
let trips: Vec<Id> = order.iter().copied().filter(|t| mine.contains(t)).collect();
let home = trips.iter().copied().find(|t| alone.contains(t)).or(trips.first().copied());
PageTrips { path, trips, home }
```

In `engine.ts`: `scanPageTrips: (): { path: string; trips: string[]; home: string | null }[]`.

- [x] **Step 4:** the tests pass; `cargo test -p cave-wasm scan` passes.
- [x] **Step 5:** `python3 tools/make_code_index.py`, commit `feat(scans): one trip each page is listed under`.

---

### Task 2: Survey moved, and Still fits, for sketches

**Goal:** A sketch made in the panel knows how far the survey moved under it, and Still fits clears that without asking for Complete again.

**What is missing today:** only scans placed the old way keep where their stations were (`Pin.seen`), so a new sketch can never say "Survey moved".

**Files:**
- Modify: `crates/cave-scans/src/sketch.rs` (`edit`, `set_kind`, new `moved`, `keep_sketch`), `crates/cave-scans/src/lib.rs` (exports)
- Modify: `crates/cave-wasm/src/sketches.rs` (`Out.moved`, `sketch_set_pin`, `sketch_set_kind`, new `sketch_keep`, `SCOPE`)
- Modify: `apps/web/src/lib/engine.ts` (`ScanSketch.moved`, `sketchKeep`)
- Test: `crates/cave-scans/tests/sketches.rs`, tests in `sketches.rs` of `cave-wasm`

**Acceptance Criteria:**
- [x] A plan on A1, A2, A3 with one shot then changed by 3 m reports `moved` over 1; moving or turning the whole survey reports under 1e-6.
- [x] `sketch_keep` returns `moved` to 0 and leaves `done` as it was; one Undo puts the warning back.
- [x] A plan made a profile (or back) keeps a baseline in its new view.
- [x] Two people: one presses Still fits while the other drags a pin, both arrival orders end with the same pin on both devices.
- [x] Sketch edits and hiding or completing a page are one history: `undo("scans")` takes back whichever came last.
- [x] No new `Kind` or `Field`; `crates/cave-doc/tests` untouched.

**Verify:** `cargo test -p cave-scans --test sketches && cargo test -p cave-wasm sketches` → all pass

**Steps:**

- [x] **Step 1: Tests** in `tests/sketches.rs`. `cave()` there gives `(Document, trips, stations)`; use `new`, `pin` and `act` from the same file.

```rust
#[test]
fn a_sketch_tells_when_the_survey_moved_under_it_and_still_fits_ends_that() {
    let (mut d, _, st) = cave();
    let s = new(&mut d, "s", "p.png", at(0.0, 0.0, 500.0, 300.0), SketchKind::Plan);
    let was = [(0.0, 0.0), (10.0, 0.0), (20.0, 5.0)];
    for (i, p) in was.iter().enumerate() {
        let mut q = pin(i as f64 * 100.0, 50.0, PinAt::Station(st[i]));
        q.seen = Some(*p);
        let a = set_pin(&d, s, q);
        act(&mut d, a);
    }
    let a = set_done(&d, s, true);
    act(&mut d, a);
    let now = |bend: f64| -> Positions {
        (0..3).map(|i| (st[i], (was[i].0 + 7.0 + if i == 2 { bend } else { 0.0 }, was[i].1))).collect()
    };
    let moved = |d: &Document, p: &Positions| cave_scans::moved(d, &sketch(d, s).unwrap(), &Names::of(d), p);
    assert!(moved(&d, &now(0.0)).unwrap() < 1e-6, "all of it moved: nothing to look at");
    assert!(moved(&d, &now(3.0)).unwrap() > 0.5);
    let a = keep_sketch(&d, s, &now(3.0));
    act(&mut d, a);
    assert!(moved(&d, &now(3.0)).unwrap() < 1e-6);
    assert!(sketch(&d, s).unwrap().done, "still complete");
}
```

For two people, follow `two_people_on_one_sketch_both_keep_their_stations` with `copy` and `swap`: device one calls `keep_sketch`, device two `set_pin` moving pin 1, swapped both ways round; assert both documents list equal pins.

- [x] **Step 2:** run → does not compile.
- [x] **Step 3: `cave-scans`.**

```rust
/// How far (in the view's units) the survey has bent under a sketch since its stations were put on it or it was last
/// kept, as [`Alignment::drift`]: `None` with fewer than three stations whose places then are known.
pub fn moved(doc: &Document, s: &Sketch, names: &Names, positions: &Positions) -> Option<f64> {
    let anchors = s
        .pins
        .iter()
        .filter_map(|p| {
            let id = names.station(doc, &p.at)?;
            Some(Anchor { px: p.x, py: p.y, target: Target::Station { id }, seen: p.seen })
        })
        .collect();
    Alignment { mode: s.fit, anchors }.drift(positions)
}

/// Keeps a sketch as right against the survey as it is now (`positions`, as measured in its view). It stays complete.
pub fn keep_sketch(doc: &Document, id: Id, positions: &Positions) -> Result<Vec<Action>, ScanError> {
    let names = Names::of(doc);
    edit(doc, id, |s| {
        for p in &mut s.pins {
            if let Some(at) = names.station(doc, &p.at).and_then(|st| positions.get(&st)) {
                p.seen = Some(*at);
            }
        }
        Ok(())
    })
}
```

In `edit`, where the station was then is not a change to the drawing, so it must not clear `done`:

```rust
let mut quiet = Sketch { done: have.done, look: have.look, ..want.clone() };
for (q, h) in quiet.pins.iter_mut().zip(&have.pins) {
    if (q.x, q.y) == (h.x, h.y) && q.at == h.at {
        q.seen = h.seen;
    }
}
```

`set_kind` gains `seen: &Positions` (where stations are in the view it moves to). Replace `p.seen = None` with `p.seen = names.station(doc, &p.at).and_then(|st| seen.get(&st).copied())`, with `let names = Names::of(doc);` taken before `edit`. Update its callers in the tests (`&Positions::default()`).

- [x] **Step 4: `cave-wasm`.** `const SCOPE: &str = "scans";` and change the test lines that say `undo("scans")` is false and `undo("place")` is true. Take `"place"` out of the lists in `layers.rs` and `fuzz_doors.rs`, and out of `Scope` in `engine.ts`. The scope name is not in any released version or file. In `sketch_list`, keep one `HashMap<String, Positions>` of `raw_positions(doc, &view)` so each view is worked out once, and add to `Out`:

```rust
/// How far the survey moved under it, metres; null when not known.
moved: Option<f64>,
```

```rust
/// The view a sketch would be in as `kind`: where its stations were is read there.
fn view_as(doc: &Document, s: &Sketch, kind: SketchKind) -> String {
    let f = frames(doc, false);
    let names = Names::of(doc);
    let known: Vec<Id> = s.pins.iter().filter_map(|p| names.station(doc, &p.at)).collect();
    let mut one = s.clone();
    one.kind = Some(kind);
    let mut standing = cave_scans::stand(doc, std::slice::from_ref(&one), &f).remove(0);
    standing.spot = None; // where it belongs, not where it was
    view_of(&one, &standing, &known, &f)
}

/// Keeps a sketch as right against the survey as it is now: "Still fits".
#[wasm_bindgen]
pub fn sketch_keep(sketch: &str) -> String {
    on(sketch, |doc, s| {
        let k = cave_scans::sketch(doc, s).ok_or(ScanError::NoSuchSketch)?;
        let view = k.older.as_ref().map(|o| o.view.clone())
            .or_else(|| k.kind.map(|kind| view_as(doc, &k, kind)))
            .unwrap_or_default();
        cave_scans::keep_sketch(doc, s, &crate::raw_positions(doc, &view))
    })
}
```

`sketch_set_pin` reads `seen` from the same view (older or `view_as`) in place of `older` alone. `sketch_set_kind` passes `&raw_positions(doc, &view_as(doc, &k, kind))`.

- [x] **Step 5:** add `moved: number | null` to `ScanSketch` and `sketchKeep: (id: string): string => sketch_keep(id)` to `engine.ts`; add `sketchKeep` beside the other sketch edits in the guard list of `lib/readonly.ts`, so a watcher cannot call it.
- [x] **Step 6:** tests pass. Time `sketch_list` with the existing 300-page speed test: no more than 1 ms slower.
- [x] **Step 7:** code index, commit `feat(scans): sketches notice the survey moving, and Still fits`.

---

### Task 3: The list, as plain rows

**Goal:** `lib/scan-list.ts` turns pages, trips, sketches and a search into the rows the panel draws, with no engine or Svelte in it.

**Files:**
- Create: `apps/web/src/lib/scan-list.ts`, `apps/web/tests/scanlist.check.ts`
- Modify: `apps/web/package.json` (`test:scanlist`, and in `test`)

**Acceptance Criteria:**
- [x] A placed page is in exactly one row, under its home trip; a page without a trip is only in the folder tree.
- [x] Trips come first in trip order, only those with pages; then the folder tree, nested as today.
- [x] Searching a trip's name finds pages with any station of that trip, even when they are listed under another.
- [x] Hide complete leaves out complete pages but never the page on show.
- [x] Shift-click runs follow the order on screen, across trips and folders.

**Verify:** `cd apps/web && npm run test:scanlist` → `scan list: ok`

**Steps:**

- [x] **Step 1: Test.**

```ts
// The Scans panel's list (lib/scan-list.ts). Run: node --experimental-strip-types tests/scanlist.check.ts
import assert from 'node:assert/strict';
import { fileOrder, listRows, nextUnfinished } from '../src/lib/scan-list.ts';

const trips = [{ id: 't1', name: 'Entrance' }, { id: 't2', name: 'Lower Maze' }, { id: 't3', name: 'Sump' }];
const base = {
  pages: ['Fall/Page 1.png', 'Spring/Page 1.jpg', 'Summer/Page 2.jpg'],
  trips,
  of: [
    { path: 'Spring/Page 1.jpg', trips: ['t1'], home: 't1' },
    { path: 'Summer/Page 2.jpg', trips: ['t2', 't3'], home: 't2' },
  ],
  done: new Set(['Spring/Page 1.jpg']),
  shut: new Set<string>(),
  find: '',
  hideDone: false,
  on: '',
};
const files = (o = {}) => fileOrder(listRows({ ...base, ...o }));
assert.deepEqual(files(), ['Spring/Page 1.jpg', 'Summer/Page 2.jpg', 'Fall/Page 1.png'], 'trips, then folders; each page once');
const heads = listRows(base).filter((r) => r.kind !== 'file').map((r) => [r.kind, r.name, r.done, r.count]);
assert.deepEqual(heads, [['trip', 'Entrance', 1, 1], ['trip', 'Lower Maze', 0, 1], ['folder', 'Fall', 0, 1]]);
assert.deepEqual(files({ find: 'sump' }), ['Summer/Page 2.jpg'], 'found by its other trip');
assert.deepEqual(files({ find: 'page 1' }), ['Spring/Page 1.jpg', 'Fall/Page 1.png']);
assert.deepEqual(files({ find: 'spring' }), ['Spring/Page 1.jpg'], 'found by its folder');
assert.deepEqual(files({ hideDone: true }), ['Summer/Page 2.jpg', 'Fall/Page 1.png']);
assert.equal(files({ hideDone: true, on: 'Spring/Page 1.jpg' }).length, 3, 'the page on show stays');
assert.deepEqual(files({ shut: new Set(['trip:t1']) }), ['Summer/Page 2.jpg', 'Fall/Page 1.png']);
assert.equal(files({ shut: new Set(['trip:t1']), find: 'page' }).length, 3, 'a search opens everything');
// a trip that is gone, or a page on no trip: back in its folder
assert.ok(listRows({ ...base, of: [{ path: 'Spring/Page 1.jpg', trips: [], home: null }] }).some((r) => r.kind === 'folder' && r.name === 'Spring'));
const order = ['a', 'b', 'c'];
assert.equal(nextUnfinished(order, new Set(['b']), 'a'), 'c');
assert.equal(nextUnfinished(order, new Set(['c']), 'c'), 'a', 'round to the start');
assert.equal(nextUnfinished(order, new Set(order), 'a'), '', 'all complete: stay');
console.log('scan list: ok');
```

- [x] **Step 2:** add the script to `package.json`; run → module not found.
- [x] **Step 3: Code.** `TreeRow` has `kind`, `path`, `name`, `depth`, `count`, `collapsed`; `treeRows(paths, collapsed, filter)` is in `lib/scan-tree.ts`.

```ts
// The Scans panel's list: a page is under the one trip it is listed under, or, with no trip, in its folder (Nathan,
// 2026-12-31). Engine-free: tests/scanlist.check.ts.
import { filesUnder, treeRows } from './scan-tree.ts';

export interface ListTrip { id: string; name: string }
export interface PageTrip { path: string; trips: string[]; home: string | null }
export interface ListRow {
  kind: 'trip' | 'folder' | 'file';
  /** `trip:<id>`, a folder's path or a page's path. */
  path: string;
  name: string;
  depth: number;
  /** Pages in it, and how many are complete. */
  count: number;
  done: number;
  collapsed: boolean;
  /** Under a trip: the folder the page is in, since pages of different folders share names. */
  folder: string;
}
export interface ListInput {
  pages: string[];
  trips: ListTrip[];
  of: PageTrip[];
  done: ReadonlySet<string>;
  shut: ReadonlySet<string>;
  find: string;
  hideDone: boolean;
  /** The page on show. */
  on: string;
}

const base = (p: string) => p.slice(p.lastIndexOf('/') + 1);
const folderOf = (p: string) => p.slice(0, Math.max(0, p.lastIndexOf('/')));

export function listRows(o: ListInput): ListRow[] {
  const by = new Map(o.of.map((p) => [p.path, p]));
  const name = new Map(o.trips.map((t) => [t.id, t.name]));
  const home = (p: string) => { const h = by.get(p)?.home ?? ''; return h && name.has(h) ? h : ''; };
  const find = o.find.trim().toLowerCase();
  const hit = (p: string) => !find || p.toLowerCase().includes(find) || (by.get(p)?.trips ?? []).some((t) => name.get(t)?.toLowerCase().includes(find));
  const all = o.pages.filter(hit);
  const shown = all.filter((p) => !o.hideDone || p === o.on || !o.done.has(p));
  const doneIn = (l: string[]) => l.filter((p) => o.done.has(p)).length;
  const shut = (id: string) => !find && o.shut.has(id);
  const file = (path: string, depth: number, folder: string): ListRow => ({ kind: 'file', path, name: base(path), depth, count: 1, done: o.done.has(path) ? 1 : 0, collapsed: false, folder });
  const out: ListRow[] = [];
  for (const t of o.trips) {
    const pages = shown.filter((p) => home(p) === t.id);
    if (!pages.length) continue;
    const whole = all.filter((p) => home(p) === t.id);
    const id = `trip:${t.id}`;
    out.push({ kind: 'trip', path: id, name: t.name, depth: 0, count: whole.length, done: doneIn(whole), collapsed: shut(id), folder: '' });
    if (!shut(id)) out.push(...pages.map((p) => file(p, 1, folderOf(p))));
  }
  const loose = all.filter((p) => !home(p));
  for (const r of treeRows(shown.filter((p) => !home(p)), find ? new Set() : o.shut)) {
    if (r.kind === 'file') out.push(file(r.path, r.depth, ''));
    else {
      const whole = filesUnder(loose, r.path);
      out.push({ kind: 'folder', path: r.path, name: r.name, depth: r.depth, count: whole.length, done: doneIn(whole), collapsed: shut(r.path), folder: '' });
    }
  }
  return out;
}

/** The pages in the order they are on screen. */
export const fileOrder = (rows: ListRow[]): string[] => rows.filter((r) => r.kind === 'file').map((r) => r.path);

/** The page to turn to after `from` is complete: the next that is not, going round; '' when all are. */
export function nextUnfinished(order: string[], done: ReadonlySet<string>, from: string): string {
  const at = order.indexOf(from);
  return [...order.slice(at + 1), ...order.slice(0, Math.max(0, at))].find((p) => !done.has(p)) ?? '';
}
```

- [x] **Step 4:** `npm run test:scanlist` → `scan list: ok`; `npx svelte-check` 0 errors.
- [x] **Step 5:** commit `feat(web): the Scans list as plain rows`.

---

### Task 4: The open Map, Profile and Cross Section follow a drag

**Goal:** While a station dot is dragged on the page, the sketch moves in whichever drawing panels are open, and a one-station plan is turned by a handle on the Map.

**Files:**
- Create: `apps/web/src/lib/live-scan.ts`, `apps/web/src/components/SketchTurn.svelte`, `apps/web/tests/livescan.check.ts`
- Modify: `lib/place.svelte.ts`, `components/PlacePage.svelte`, `panels/PlacePanel.svelte`, `components/PlaceResult.svelte`, `components/Viewport3D.svelte:225-300`, `panels/ProfilePanel.svelte` (`refresh`, the draw loop over `placed`), `panels/SectionPanel.svelte` (same two places), `lib/viewport/cave-view.ts` (`project`, `planPoint`), `package.json`

**Acceptance Criteria:**
- [x] Dragging a dot moves the sketch on the Map, in the Profile of its run and in the Cross Section of its station, before release. Escape puts all of them back. Release is one Undo step.
- [x] A drag makes no `scanPlacements` or `scene` call.
- [ ] Under 16 ms a frame on a cave with 200 placed pages. Measured 2026-12-31 (optimised engine, 200 pages on Pitfall Cave, a busy Mac): median 17 ms, 95% 36 ms. The drag's own share is about 1 ms (0.7 trying it, 0.2 bending the picture); the rest is the Map's own redraw, about 30 ms, mostly its cross section outlines, the same as when the Map is panned. Measure again in Task 8.
- [x] With none of the three open, dragging works and nothing opens.
- [x] The handle shows only for the picked, Estimated plan, for someone who may edit, in Top view. Escape during a turn puts it back.
- [x] While the name box is open, clicking a station on the Map names the spot and picks nothing.
- [x] A scan placed before sketches follows its dots too.

**Verify:** `cd apps/web && npm run test:livescan && npm run test:panelsstayput && npx svelte-check` → `live scan: ok`, `panels stay put: ok`, 0 errors

**Steps:**

- [x] **Step 1: Test.**

```ts
// Run: node --experimental-strip-types --import ./tests/ts-resolve.mjs tests/livescan.check.ts
import assert from 'node:assert/strict';
import { liveScans } from '../src/lib/live-scan.ts';
const m = (n: number) => [n, 0, 0, 0, n, 0] as [number, number, number, number, number, number];
const at = (view: string, n: number) => ({ view, matrix: m(n), bend: null, rms: 0, stations: ['a'] });
const placed = [{ trip: 't', path: 'old.png', piece: 2, matrix: m(1), used: 2, rms: 0, mode: 'rigid', trim: null }, { trip: '', path: 'p.png', piece: 1000, sketch: 's', matrix: m(1), used: 2, rms: 0, mode: 'rubber', trim: null }] as any[];
const sk = (o = {}) => ({ id: 's', page: 'p.png', outline: [], fit: 'rubber', older: null, look: undefined, ...o }) as any;
assert.equal(liveScans(placed, 'map', null), placed, 'nothing dragged: the same list');
const now = liveScans(placed, 'map', { sketch: sk(), spot: at('map', 9) });
assert.equal(now[0], placed[0], 'the others are the same objects');
assert.deepEqual([now[1].matrix[0], now[1].piece, now.length], [9, 1000, 2]);
assert.equal(liveScans(placed, 'map', { sketch: sk(), spot: null }).length, 1, 'no longer placed: gone while it is so');
assert.equal(liveScans([], 'profile:r', { sketch: sk(), spot: at('profile:r', 3) }).length, 1, 'placed by the drag itself');
assert.equal(liveScans(placed, 'section:x', { sketch: sk({ id: 'z' }), spot: at('map', 3) }).length, 2, 'another view is left alone');
const old = sk({ id: 'o', page: 'old.png', older: { trip: 't', view: 'map', path: 'old.png|#2' } });
assert.equal(liveScans(placed, 'map', { sketch: old, spot: at('map', 5) })[0].matrix[0], 5);
console.log('live scan: ok');
```

- [x] **Step 2: `live-scan.ts`.**

```ts
// The sketch being dragged on the Scans page, put into a drawing panel's placed scans: nothing is written until it is let go.
import type { ScanPlacement, ScanSketch, SketchSpot } from './engine';
import { piecePath } from './scan-ref';

export interface Live { sketch: ScanSketch; spot: SketchSpot | null }

/** `placed` with the dragged sketch where it stands now. Every other placement stays the same object, so a view can keep what it worked out for it. */
export function liveScans(placed: ScanPlacement[], view: string, live: Live | null): ScanPlacement[] {
  if (!live) return placed;
  const { sketch: k, spot } = live;
  const mine = (p: ScanPlacement) => (k.older ? view === k.older.view && p.trip === k.older.trip && piecePath(p.path, p.piece) === k.older.path : p.sketch === k.id);
  const at = placed.findIndex(mine);
  if (at < 0 && spot?.view !== view) return placed;
  const out = placed.slice();
  if (spot?.view !== view) return out.toSpliced(at, 1);
  const was = placed[at] ?? { trip: '', path: k.page, piece: 999, sketch: k.id, trim: k.outline.length ? k.outline : null, look: k.look };
  const next = { ...was, matrix: spot.matrix, warp: spot.bend, used: spot.stations.length, rms: spot.rms, mode: k.fit, stations: spot.stations } as ScanPlacement;
  return at < 0 ? [...out, next] : out.with(at, next);
}
```

- [x] **Step 3: Shared state.** In `place.svelte.ts` add `trial: null as SketchTry | null` and `dragging: false` to `place`, and:

```ts
/** The picked sketch as it is being dragged or turned, for the open drawing panels; null when nothing is. */
export const live = (): Live | null => {
  const k = picked();
  return k && place.dragging && trying.now ? { sketch: k, spot: trying.now.standing.spot } : null;
};
```

`PlacePage` drops its `trial` and `moving` bindings and writes `trying.now` and `place.dragging`; `PlacePanel` and `PlaceResult` read them until task 7 removes those two. Clear both in `turnTo`, `pickSketch` and on the panel's `onDestroy`.

- [x] **Step 4: Map.** In `Viewport3D`'s scans effect, keep `placedMap = engine.scanPlacements('map', …).filter(…)`, move the body of its `.map(...)` into `const item = (p: ScanPlacement) => …`, and keep the rest of the list (profile scans, surface photo) as `rest`. Then:

```ts
const items = new WeakMap<ScanPlacement, ScanItem | null>(); // new for each run of the effect: planes and heights are worked out once
drawScans = () => {
  const own = liveScans(placedMap, 'map', live()).map((p) => {
    if (!items.has(p)) items.set(p, item(p));
    return items.get(p);
  });
  view?.setScans([...own.filter((i): i is ScanItem => !!i), ...rest]);
};
drawScans();
```

`type ScanItem = Parameters<CaveView['setScans']>[0][number]`; `let drawScans = () => {}` at component level. A second effect calls it on a drag, once more when the drag ends:

```ts
$effect(() => {
  void trying.now;
  void place.dragging;
  untrack(() => drawScans());
});
```

The main effect must not read `trying.now`: it calls `drawScans` inside its existing `untrack`.

- [x] **Step 5: Profile and Cross Section.** The draw loop goes over `liveScans(placed, view, live())` with `view` = `` `profile:${cave.run}` `` or `` `section:${cave.station}` ``, and each panel gets the same second effect calling its `schedule()`.
- [x] **Step 6: Turn handle.** Make `project` and `planPoint` public in `cave-view.ts` with a one-line doc each. `SketchTurn.svelte` is a `<button aria-label="Turn the sketch">` placed over the Map, drawn from the camera on `view.onRender` (chain the handler `Viewport3D` already sets; do not replace it). Its centre is `project` of the station's `at`; the knob sits 70 px from it along the sketch's own up direction. On `pointermove`: `a = Math.atan2(...)` of `planPoint(e.clientX, e.clientY)` about the station, `trying.now = engine.sketchTry(k.id, { turn: was + d }, cave.adjusted)` once per animation frame, with `d = Math.atan2(Math.sin(a - from), Math.cos(a - from))` as in `PlaceResult.move`. On release `setProp('sketch.turn', turn * 180 / Math.PI)`. Escape: clear `trying.now` and `place.dragging`, write nothing. Left and right arrows on the focused button turn it by 1 degree (Shift: 10).
- [x] **Step 7: Naming from the Map.** At the start of `Viewport3D.onUp`, after the moved-too-far test:

```ts
if (place.ask) {
  const st = view.stationsAt(e.clientX, e.clientY)[0];
  if (st) return void take(st.label);
}
```

- [x] **Step 8:** in the browser (`npm run harness`) on Pitfall Cave and Plumbline Pit, check each criterion above, a profile on a pitch included. Measure the frame time with `performance.now()` round `drawScans` on 200 copies of a placed page.
- [x] **Step 9:** commit `feat(web): open drawing panels follow a sketch as it is dragged`.

---

### Task 5: The list and its menus

**Goal:** `ScanList.svelte` draws the rows of task 3 with every page job of today's panel in its menus, in the new look.

**Files:**
- Create: `apps/web/src/components/ScanList.svelte`, `apps/web/src/components/ScanReveal.svelte`
- Modify: `lib/place.svelte.ts` (`find`, `shut`, `several`), `lib/scans.svelte.ts` (`scans.collapsed` keeps `trip:<id>` too)
- Read: `panels/ScansPanel.svelte:315-460` and its markup; the mockup's `side()`, `row()` and `menu()`

**Acceptance Criteria:**
- [ ] A page's menu: Mark complete / not complete, Hide, Reveal (words from `revealLabel`), Delete…; for several picked pages each says how many. A trip's or folder's: the same for all pages in it, Expand all, Collapse all. The Hidden heading's: Unhide all, Delete…; a hidden page's: Unhide, Delete….
- [ ] Click shows and picks a page, Shift-click picks a run in screen order, ⌘/Ctrl-click adds or drops one (`listClick`, `menuIds`); picks are the registry's `scanpage` picks, so the ribbon's settings act on them.
- [ ] The page on show lists its sketches under it (`inOrder`), with Survey moved, waiting, Estimated or placed as an icon with a `title`, and who placed it only in that `title`.
- [ ] A page row shows amber when a sketch on it has `moved` of 0.3 m or more, a clock when one is waiting, a cloud when the cave does not keep it yet.
- [ ] Touch: holding a row 450 ms opens its menu, and Pick several is in it. The hold's own click does nothing.
- [ ] A watcher's menus hold only Reveal, Expand all and Collapse all.
- [ ] Deleting asks through `ask` / `deleteAsked`, never `confirm`.

**Verify:** `cd apps/web && npx svelte-check && npm run test:scanlist && npm run test:pickrun` → 0 errors, all pass

**Steps:**

- [ ] **Step 1:** `ScanList.svelte` takes no props and reads `scans`, `place`, `cave.picks`. Its rows:

```ts
const of = $derived.by(() => { void cave.version; return engine.scanPageTrips(); });
const trips = $derived.by(() => { void cave.version; return engine.notebookTrips().map((t) => ({ id: t.id, name: `${t.index + 1}. ${tripLabel(t)}` })); });
const rows = $derived(listRows({ pages: scans.shown, trips, of, done: new Set(place.done), shut: new Set(scans.collapsed), find: place.find, hideDone: place.hideDone, on: pageOn() }));
const order = $derived(fileOrder(rows));
```

- [ ] **Step 2:** move `pageClick`, `through`, `mark`, `fold`, `hideInCave`, `showAgain`, `deleteForGood`, `openHiddenMenu` and `onScreen` over from `ScansPanel.svelte`. `targets` becomes: a page, `menuIds(cave.picks, 'scanpage', order, path)`; a trip, every shown page whose `home` is it; a folder, `filesUnder` over pages with no home. A folder's Hide must not take pages that moved under a trip.
- [ ] **Step 3:** `ScanReveal.svelte` takes over `reveal`, `saveRoot` and their two boxes unchanged, exporting `reveal(path)`.
- [ ] **Step 4:** the search field is a full-width row on top, the Keep with cave line at the foot only while `notUploaded()` has pages and `room.role` is not `watcher`. Sizes only from `--row`, `--fs`, `--fs-num`; lines `1px solid var(--line)`; no radius.
- [ ] **Step 5:** hold: `pointerdown` with `pointerType === 'touch'` starts a 450 ms timer, dropped on moving 8 px or lifting; when it fires, open the menu and stop the next `click` in the capture phase.
- [ ] **Step 6:** commit `feat(web): the Scans list with its menus`.

---

### Task 6: The panel and its tab

**Goal:** The panel with id `scans` is the new one: list beside page, slim, empty, dropped files, one Undo, and a tab with Add, Page, Sketch and List.

**Files:**
- Rewrite: `apps/web/src/panels/ScansPanel.svelte`, `components/tabs/ScansTab.svelte`, `components/tabs/scans-tab.ts`
- Modify: `components/PlacePage.svelte` (corner strip, card, Still fits, `scope="scans"`), `lib/place.svelte.ts` (`togglePageDone`, `placePages`, `keep`), `lib/scan-props.ts` (read-only Drift from `moved`)

**Acceptance Criteria:**
- [ ] The floating card never covers part of the picked sketch where a station may still be clicked. (Found 2026-12-31: in a low panel, with one station named, the card lay over the bottom of the sketch and the click landed on Complete.)
- [ ] Under 620 px wide the list folds into the page's name in the corner strip; picking a page folds it away again. Wider, a divider sets the list's width, remembered on the device (the old panel's key).
- [ ] No pages: only Add scans…, disabled for a watcher. Files dropped anywhere on the panel are added.
- [ ] Previous and Next follow the list on screen. Page complete turns to `nextUnfinished`; pressed on a complete page it takes that back and stays.
- [ ] Survey moved shows on the card from 0.3 m, the distance through `formatLength`, with Still fits. Below that, nothing.
- [ ] ⌘Z / Ctrl+Z in the panel takes back the last change of any sort: a dot, a hidden page, a completed page.
- [ ] Turning to a trip in the Notebook shows that trip's first page only while Scans is open, and never brings Scans to the front. Picking a page turns the Notebook to its `home` trip.
- [ ] The tab fits `--ribbon-body` at Compact, Roomy and touch, with button words off too.
- [ ] A PDF still opens and is brought in as pictures, as today.

**Verify:** `cd apps/web && npx svelte-check && npm run test:place && npm run test:placetwo && npm run test:scanprops && npm run test:panelsstayput` → 0 errors, all pass

**Steps:**

- [ ] **Step 1:** in `place.svelte.ts`:

```ts
/** Says the sketch still fits the survey as it is now. */
export const stillFits = (): boolean => act(() => engine.sketchKeep(place.sel));

/** The survey moved this far under a sketch before it is worth saying: about a foot, less is the slack of a hand-drawn sketch. */
export const MOVED_M = 0.3;

export function togglePageDone(order: string[]): void {
  const page = pageOn();
  const was = place.done.includes(page);
  if (!page || !act(() => writeById('scanpage.complete', loadSubjects({ scanPages: [page] }), !was).result) || was) return;
  const next = nextUnfinished(order, new Set([...place.done, page]), page);
  if (next) turnTo(next);
}
```

`place.order` holds the list's `fileOrder` (written by `ScanList`), so the tab's Previous, Next and Page complete use what is on screen; `step` uses it too.

- [ ] **Step 2:** `ScansPanel.svelte` is `PlacePanel`'s script with `ScanList` in place of its `.side`, no `PlaceResult`, `data-panel="scans"`, scope `scans`, plus these moved from the old panel: `drop`, the 30-second `refreshCavePages`, and the two effects between trip and page, rewritten with `home`. `panelState.active === 'scans'` replaces `'place'`.
- [ ] **Step 3:** the tab's groups, as in the mockup: Add (Add scans… with `data-tour="scans-add"`, Reopen folder), Page (Previous, Next, Page complete, Turn), Sketch (Whole page is one sketch, Fit, Delete sketch), List (Hide complete, Choose folders… opening `scanFoldersWindow`). No Notebook button: it is in the View tab.
- [ ] **Step 4:** Turn: the page view turns by a quarter for the eye only, kept per page on the device. Pins, loops and what is stored stay in scan pixels.
- [ ] **Step 5:** browser check of every line above, dark and light, Compact, Roomy and iPad size, beside the mockup.
- [ ] **Step 6:** commit `feat(web): one Scans panel`.

---

### Task 7: The old ones go

**Goal:** Trim & Place, the small Map, Trim to outline and Align under map are gone from the code, the tutorial and the Handbook, and nothing they did is lost.

**Files:**
- Remove: the files in the last row of the table above
- Modify: `lib/workspace.svelte.ts` (`PANELS.place`), `lib/scans.svelte.ts` (`align`, `trimming`, `waitingForPoint`, `givePoint`), `panels/ProfilePanel.svelte:555`, `panels/SectionPanel.svelte:508`, `components/PickActions.svelte` (`openPage`), `lib/property-defs.ts`, `components/PanelsGroup.svelte`, `lib/capabilities.ts`, `lib/run-function.ts`, `components/tabs/NotebookTab.svelte`, `lib/tour.ts`, `tests/tour.check.ts`, `tests/panels-stay-put.check.ts`, `handbook/pages/scans.md`, `handbook/index.json`, `handbook/shots.json`, `CLAUDE.md`, `docs/DESIGN.md`

**Acceptance Criteria:**
- [ ] `git grep -nE "PlacePanel|PlaceResult|scans-view|trimming|waitingForPoint|Trim & Place|Align under map|Trim to outline" -- apps/web/src apps/web/tests` finds nothing.
- [ ] A layout saved on a build that had Trim & Place opens with everything else where it was.
- [ ] A picked page's ribbon has Open in Scans in place of Align and Trim.
- [ ] The tutorial's third scan step points at the page in the Scans panel and says to draw round a sketch; steps keep their order.
- [ ] A cave with trims and matches from the released version opens with each as a sketch, placed exactly as before (matrices equal to 1e-9).

**Verify:** `cd apps/web && npx svelte-check && npm test` → 0 errors, all pass (`test:handbook:strict` needs new pictures, step 5)

**Steps:**

- [ ] **Step 1:** before restoring any layout, take unknown panels out rather than dropping the layout. In `workspace.svelte.ts`, for dockview's `{ grid, panels, activeGroup }`:

```ts
/** A saved layout without the panels this version does not have; null when none are left. */
export function knownPanels<T extends { grid: { root: any }; panels: Record<string, unknown>; activeGroup?: string }>(layout: T, known: (id: string) => boolean): T | null {
  const trim = (n: any): any => {
    if (n.type === 'leaf') {
      const views = n.data.views.filter(known);
      return views.length ? { ...n, data: { ...n.data, views, activeView: views.includes(n.data.activeView) ? n.data.activeView : views[0] } } : null;
    }
    const data = n.data.map(trim).filter(Boolean);
    return data.length ? { ...n, data } : null;
  };
  const root = trim(layout.grid.root);
  return root && { ...layout, grid: { ...layout.grid, root }, panels: Object.fromEntries(Object.entries(layout.panels).filter(([id]) => known(id))) };
}
```

Put it in `lib/known-panels.ts` so `tests/docktidy.check.ts` can test it without Svelte: a layout with `place` beside `map` in one cell, and one with `place` alone in a cell. A maximized or floating group that held only `place` is dropped the same way (`layout.floatingGroups`, same `data` shape).

- [ ] **Step 2:** remove files and references; `npx svelte-check` names what is left.
- [ ] **Step 3:** a cave test: write old trims and matches with `scan_add_anchor` and `scan_set_trim`, compare `scan_placements` before and after opening the panel and picking each sketch.
- [ ] **Step 4:** `CLAUDE.md`: a short "Scans" section (one panel, one home trip per page, live panels through `lib/live-scan.ts`, scope `scans`), and the media and trips paragraphs' mentions of the old panel.
- [ ] **Step 5:** Handbook: fold what is still true in `place.md` into `scans.md`, redirect the id `place` to it, record the Scans pictures again.
- [ ] **Step 6:** commit `feat(web)!: Trim & Place and the old Scans panel are gone`.

---

### Task 8: Tried whole

**Goal:** The finished panel is used from a new cave to a placed page by two people, and by Nathan on real scans.

**Files:** none kept but fixes; results in this plan.

**Acceptance Criteria:**
- [ ] Two real browsers in one cave: both loop on one page; one drags while the other names; each Undo takes back only one's own; a page placed by one moves under its trip for the other within 2 s.
- [ ] A watcher can turn pages and open sketches and change nothing.
- [ ] Pitfall Cave and Plumbline Pit: plan, profile and cross section each placed from the panel.
- [ ] iPad: loop, name, drag, hold for the menu, all by finger.
- [ ] Nathan has placed at least three pages of a real data set (a copy) and says it may go on.
- [ ] The full hand checks in `CLAUDE.md` pass: clippy, `cargo test`, the wasm32 line, the code index, svelte-check, every `test:*`.

**Verify:** the list above, each with what was seen written beside it.

**Steps:**
- [ ] **Step 1:** run the hand checks, in parallel where they do not share a build folder.
- [ ] **Step 2:** the two-browser and watcher runs.
- [ ] **Step 3:** the iPad, then Nathan's own try. Fix what comes up and repeat the step it came from.

## Risks

- **A name that waited for its survey** gets no baseline when its station arrives, so Survey moved cannot fire for that dot until it is moved or Still fits is pressed. Writing it by itself would be an edit nobody made, and could overwrite another person's drag.
- **The look is not in the app yet.** Tasks 5 to 7 wait for it; building them in the old look would mean doing them twice.
- **Two other branches touch `ScansPanel.svelte`** (`claude/friendly-brahmagupta-adfe6e`, `claude/admiring-bassi-7dc5ca`). Task 6 rewrites it: compare their changes to it with the old file first and carry over what is not here.
