# Trips, Trip Members and Scan Pages on the Registry Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers-extended-cc:subagent-driven-development (recommended) or superpowers-extended-cc:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** A trip (Name, Date, Instruments, Decl., Team, Prefix, Start station; read-only Unit, Tape, Decl. from, Order, Shots, Length), a trip member (Role; read-only Caver, Trips, Other roles) and a scan page (Note, Complete, Hidden, Trips, Fit, Clean paper, Strength, Opacity; read-only Placed, Matches, Drift) are registry subjects: picked from the Notebook's trip chip and list, the Survey's trip name, the Cave Shelf, a team chip and the Scans list, shown on the desktop ribbon's picked-things tab and the phone's strip, changed several at a time; a placed scan picked in a view gets the same registry tab (with Fit) and `ScanTab` goes.

**Architecture:** No new field and no format change. The engine gains one reader (`cave_notebook::trip_detail`, door `trip_detail`) and records a typed declination's source. The rules stay engine-free (`lib/trip-props.ts`, `lib/scan-props.ts`, `lib/pick-run.ts`, tested in Node), wired to the engine in `lib/property-defs.ts`; `lib/properties.ts` learns the controls `date`, `team` and `multi`, one call for many (`writeMany`), totals (`total`), a ⚠ (`warn`) and words after a change (`done`). The panels keep their own fields but write through the same properties (`writeById`, `tickById`): one code path.

**Tech Stack:** Rust 2024 (cave-notebook, cave-wasm), Svelte 5 runes, TypeScript, Node `--experimental-strip-types` check scripts.

**Spec:** `docs/superpowers/specs/2026-12-14-trips-scans-registry-design.md` (every decision implemented as written, the ones marked "for review" included). **Mockup:** `docs/prototypes/registry-trips-scans-mockup.html` (where it differs from the spec, the spec wins).

**User decisions (already made):**
- "Three new kinds: registry subject kinds `trip`, `member`, `scanpage`; each gets the standard picked-things tab (What, registry groups, Actions) and the phone strip." (decision 1)
- "Trip settings: Name, Date (several: same date for all), Team (several: add a caver to all / remove from all), Instruments, Declination (turns every bearing; warned; several: the same value), Station prefix (one trip), Start station (one trip). Read-only: distance unit, tape mode, declination source, order, shot count, length." (decision 2)
- "Member: Role, a choice of the five roles or typed; several members: the same role." (decision 3)
- "Scan page: Fit mode, Complete, Hidden, linked Trips, the existing look (clean, strength, opacity), Note. Matches and trim stay actions." (decision 4)
- "Retire only what the registry draws the same; otherwise the panel keeps its UI and calls the same registry property." (decision 5)
- "Go ahead with the recommended choices" (decisions 6 to 30, implemented as written).
- "Stay on branch feat/clip-lidar; no new branch."

**Ground rules for every task** (from `CLAUDE.md`):
- **Build this AFTER piece 2** (`docs/superpowers/plans/2026-12-14-survey-drawn-registry.md`). It uses piece 2's `Prop.one`, `MIXED`, the `Name` and `Info` groups, `write` returning a boolean in `RegistryGroup`/`CommonProps` (a refused text goes back), the segmented words rule, `lib/trip-prop.ts` (`tripLabel`, `tripProp`), `DrawnFacts.otherLevel` and the `other-level` action.
- **Re-read the files first: piece 2 changed them.** Every task that edits a web file re-reads it before editing. The `old_string` blocks below are the code as piece 2's plan leaves it (where piece 2 does not touch a block, as of commit `bd52abb`). If a block no longer matches, apply the same change to the code as it now reads.
- Toolchain first on PATH: `export PATH=/opt/homebrew/opt/rustup/bin:$PATH`.
- Rust checks before a Rust commit: `cargo fmt -p <crate>` (never the whole workspace), `cargo clippy -p <crate> --all-targets -- -D warnings`, `cargo test -p <crate>`, the wasm32 build, `python3 tools/make_code_index.py` then `--check`.
- Web checks before a web commit: `cd apps/web && npx svelte-check` (0 errors), the task's check script, then `npm test` (every web check).
- No field is added: `crates/cave-doc/tests/field-names.lock` and the museum stay untouched; `cargo test -p cave-sqlite --test museum` still passes.
- Trip and member edits are undo steps in `notebook`; scan page edits in `scans`. Several things changed together are one undo step (`engine.editGroup`).
- Ribbon content fits `--ribbon-body` (two short rows); the ribbon never changes height.
- A new Node check script is added to `apps/web/package.json` (its own `test:<name>` and the end of the `test` chain) in the task that creates it.

The wasm32 line (used as "the wasm32 build" below):

```bash
cargo build --target wasm32-unknown-unknown -p cave-id -p cave-store -p cave-log -p cave-geom -p cave-doc -p cave-survey -p cave-notebook -p cave-scans -p cave-pattern -p cave-snap -p cave-geo -p cave-oplog -p cave-shield -p cave-photo -p cave-depth -p cave-voice -p cave-team -p cave-fold -p cave-cloudwalls
```

The web engine rebuild (used as "the wasm rebuild" below; what the Vite plugin runs):

```bash
wasm-pack build crates/cave-wasm --target web --out-dir "$PWD/apps/web/src/wasm" --out-name cave_wasm --dev
```

---

## File map

| File | Status | Job |
|---|---|---|
| `crates/cave-notebook/src/page.rs`, `src/lib.rs` | modify | `TripDetail`, `trip_detail` (a page's totals without its closures: private `lines`) |
| `crates/cave-notebook/src/edit.rs` | modify | `set_trip_declination` records `TripDeclinationSource = "user"` |
| `crates/cave-notebook/tests/notebook.rs` | modify | `trip_detail`; the source; convergence with a date change |
| `crates/cave-wasm/src/lib.rs` | modify | door `trip_detail`; `trip_door_tests` |
| `apps/web/src/lib/notebook.ts`, `lib/engine.ts`, `lib/readonly.ts` | modify | `TripDetail`; `engine.tripDetail`; classified as a read |
| `apps/web/src/lib/properties.ts` | modify | subject kinds `trip`/`member`/`scanpage`; controls `date`/`team`/`multi`; groups `Team`/`Start`/`Page`/`Fit`; `Prop.team/has/tick/writeMany/total/warn/done`; `applyAll`, `applyTick`, `multiState`, `tickAll`, `teamChips`, `addToAll`, `removeFromAll` |
| `apps/web/src/lib/pick-run.ts` | create | `toggledPicks` (own-kind picking), `runBetween`, `listClick` |
| `apps/web/src/lib/cave.svelte.ts`, `lib/inspectors.ts` | modify | `PickKind` gains the three; `togglePick` through `toggledPicks`; `setPicks` |
| `apps/web/src/lib/trip-props.ts` | create | `tripProps`, `memberProps`, `memberId`, `roleLabel` |
| `apps/web/src/lib/scan-props.ts` | create | `scanPageProps`, `scanFitProp`, `scanLookProps`, `placementFor`, `scanWhat`, `viewWords` |
| `apps/web/src/lib/note-prop.ts` | modify | a scan page's Note; trips and members have none |
| `apps/web/src/lib/property-defs.ts` | modify | subject types, `loadSubjects` (trips, members, scan pages; a scan's alignment), the new props, `propById`, `writeById`, `tickById` |
| `apps/web/src/components/TeamField.svelte` | rewrite | several trips, partial chips, through `trip.team`; chip picks a member unless `popup` |
| `apps/web/src/components/RegistryGroup.svelte`, `CommonProps.svelte` | modify | draw `date`, `team`, `multi`, text with options, totals, ⚠, words after a change |
| `apps/web/src/lib/ribbon-groups.ts`, `lib/pick-facts.ts` | modify | trips, members, pages, scans in `PickFacts`; titles; the new actions |
| `apps/web/src/components/Ribbon.svelte`, `PickWhat.svelte`, `PickActions.svelte` | modify | the three kinds and placed scans drawn by the registry |
| `apps/web/src/lib/trip-actions.ts`, `lib/caver-focus.svelte.ts` | create | Delete trip (shared by the Notebook and Actions); show a caver in the Cavers panel |
| `apps/web/src/panels/CaversPanel.svelte` | modify | follows `caverFocus` |
| `apps/web/src/components/ScanTab.svelte`, `RibbonProps.svelte` | delete | the registry draws a placed scan |
| `apps/web/src/components/PhoneObjectSettings.svelte`, `panels/SurveyPanel.svelte`, `components/PhoneSurveyMore.svelte` | modify | the phone strip for trips and members; the Survey's trip name picks the trip |
| `apps/web/src/panels/NotebookPanel.svelte`, `components/TripSheet.svelte` | modify | trip chip and list; fields through the registry |
| `apps/web/src/panels/ScansPanel.svelte`, `components/CaveShelf.svelte` | modify | pages picked; Link, Mark complete, Hide, Fit through the registry; the shelf's trip rows pick |
| `apps/web/tests/properties.check.ts`, `ribbon-groups.check.ts`; new `pickrun.check.ts`, `trip-props.check.ts`, `scan-props.check.ts` | modify / create | the new cases |
| `apps/web/package.json` | modify | `test:pickrun`, `test:tripprops`, `test:scanprops` |
| `CLAUDE.md`, `apps/web/src/handbook/pages/notebook.md`, `scans.md`, `docs/CODE-INDEX.md` | modify | docs |

---

### Task 1: A trip's detail and a typed declination's source (cave-notebook)

**Goal:** `cave_notebook::trip_detail` gives one trip's settings and totals (name, date, instruments, declination and its source, unit, tape mode, prefix, start, order, shots, splays, length, bearings) without solving the cave's loops; changing a trip's declination records its source as typed (`user`).

**Files:**
- Modify: `crates/cave-notebook/src/page.rs` (`TripDetail` after `TripChoice`; private `lines` cut out of `page`; `trip_detail` after `trips`)
- Modify: `crates/cave-notebook/src/lib.rs` (the `pub use page::` line)
- Modify: `crates/cave-notebook/src/edit.rs` (`set_trip_declination`)
- Modify: `crates/cave-notebook/tests/notebook.rs` (append three tests)

**Acceptance Criteria:**
- [ ] `cargo test -p cave-notebook` passes, including `a_trips_detail_reads_its_settings_and_the_pages_totals`, `a_typed_declination_is_recorded_as_typed` and `a_declination_and_a_date_in_either_order_give_the_same_cave`.
- [ ] `trip_detail` on a trip set to feet, horizontal tape and source `file` reads `ft`, `horizontal`, `file`; its shots, splays and length equal the page's totals.
- [ ] `cargo test -p cave-formats -p cave-wasm` still pass; the wasm32 build passes; the code index is current.

**Verify:** `export PATH=/opt/homebrew/opt/rustup/bin:$PATH && cargo test -p cave-notebook -p cave-formats -p cave-wasm && cargo clippy -p cave-notebook --all-targets -- -D warnings && cargo build --target wasm32-unknown-unknown -p cave-id -p cave-store -p cave-log -p cave-geom -p cave-doc -p cave-survey -p cave-notebook -p cave-scans -p cave-pattern -p cave-snap -p cave-geo -p cave-oplog -p cave-shield -p cave-photo -p cave-depth -p cave-voice -p cave-team -p cave-fold -p cave-cloudwalls && python3 tools/make_code_index.py --check` → 0 failed; index current.

**Steps:**

- [ ] **Step 1: Write the failing tests.** Append to the end of `crates/cave-notebook/tests/notebook.rs` (`Action` and `Value` are already imported in this file by piece 2's move tests; do not import them again):

```rust
// ---- a trip's settings for the registry (spec 2026-12-14-trips-scans-registry) ----
use cave_notebook::{TripField, set_trip_field, trip_detail};

#[test]
fn a_trips_detail_reads_its_settings_and_the_pages_totals() {
    let mut doc = load("PitfallCave");
    let mut h = History::new();
    let trip = trips(&doc)[0].id;
    apply(
        &mut doc,
        &mut h,
        vec![
            Action::Set {
                id: trip,
                field: Field::TripDistanceUnit,
                value: Value::Text("ft".into()),
            },
            Action::Set {
                id: trip,
                field: Field::TripTapeMode,
                value: Value::Text("horizontal".into()),
            },
            Action::Set {
                id: trip,
                field: Field::TripDeclinationSource,
                value: Value::Text("file".into()),
            },
        ],
    );
    let d = trip_detail(&doc, trip).unwrap();
    let p = page(&doc, trip).unwrap();
    assert_eq!(
        (d.unit.as_str(), d.tape_mode.as_str(), d.declination_source.as_str()),
        ("ft", "horizontal", "file")
    );
    assert_eq!((d.index, d.count), (0, trips(&doc).len()));
    assert_eq!((d.shots, d.splays), (p.totals.shots, p.totals.splays));
    assert!((d.length - p.totals.length).abs() < 1e-9);
    assert_eq!(
        (&d.name, &d.date, &d.prefix, d.start, d.declination),
        (&p.name, &p.date, &p.prefix, p.start, p.declination)
    );
    assert!(d.bearings > 0 && d.bearings <= d.shots + d.splays);
    assert!(trip_detail(&doc, Id::from_name("no such trip")).is_none());
}

#[test]
fn a_typed_declination_is_recorded_as_typed() {
    let mut doc = load("PitfallCave");
    let mut h = History::new();
    let trip = trips(&doc)[0].id;
    let a = set_trip_declination(&doc, trip, 1.37).unwrap();
    apply(&mut doc, &mut h, a);
    assert_eq!(
        doc.entity(trip).unwrap().text(Field::TripDeclinationSource),
        "user"
    );
    assert_eq!(trip_detail(&doc, trip).unwrap().declination_source, "user");
    assert!(
        set_trip_declination(&doc, trip, 1.37).unwrap().is_empty(),
        "the same value again writes nothing"
    );
    h.undo(&mut doc).unwrap();
    assert_ne!(trip_detail(&doc, trip).unwrap().declination_source, "user");
}

#[test]
fn a_declination_and_a_date_in_either_order_give_the_same_cave() {
    let base = load("PitfallCave");
    let trip = trips(&base)[0].id;
    let copy = |actor: u64| {
        let mut d = Document::new(ActorId(actor));
        for op in base.snapshot() {
            d.apply(&op).unwrap();
        }
        d
    };
    let (mut x, mut y) = (copy(2), copy(3));
    let ax = set_trip_declination(&x, trip, 2.25).unwrap();
    let ox = x.edit(ax).unwrap().ops;
    let ay = set_trip_field(&y, trip, TripField::Date, "2026-11-29").unwrap();
    let oy = y.edit(ay).unwrap().ops;
    let (mut p, mut q) = (copy(4), copy(5));
    for op in ox.iter().chain(&oy) {
        p.apply(op).unwrap();
    }
    for op in oy.iter().chain(&ox) {
        q.apply(op).unwrap();
    }
    assert_eq!(p, q);
    let d = trip_detail(&p, trip).unwrap();
    assert_eq!((d.declination, d.declination_source.as_str(), d.date.as_str()), (Some(2.25), "user", "2026-11-29"));
}
```

Run: `cargo test -p cave-notebook`
Expected: fails to compile (`trip_detail`, `TripDetail` not found).

- [ ] **Step 2: The page's lines without its closures.** In `crates/cave-notebook/src/page.rs` replace

```rust
/// The page for `trip`, or `None` when there is no such trip.
pub fn page(doc: &Document, trip: Id) -> Option<Page> {
    let t = doc.entity(trip).filter(|e| e.kind() == Kind::Trip)?;
    let index = ordered(doc, Kind::Trip, Field::TripOrder)
        .iter()
        .position(|x| *x == trip)
        .unwrap_or(0);
    let factor = factor_of(doc, Some(trip));
```

with

```rust
/// The page's lines and running totals, top to bottom: what [`page`] shows, without the loops and ties (which solve the
/// whole cave). [`trip_detail`] reads the totals from here.
fn lines(doc: &Document, t: &Entity, trip: Id) -> (Vec<Row>, Totals) {
    let factor = factor_of(doc, Some(trip));
```

Leave the loop as it is. Replace the two lines that end it

```rust
    names.remove("");
    totals.stations = names.len();
```

with

```rust
    names.remove("");
    totals.stations = names.len();
    (rows, totals)
}

/// The page for `trip`, or `None` when there is no such trip.
pub fn page(doc: &Document, trip: Id) -> Option<Page> {
    let t = doc.entity(trip).filter(|e| e.kind() == Kind::Trip)?;
    let index = ordered(doc, Kind::Trip, Field::TripOrder)
        .iter()
        .position(|x| *x == trip)
        .unwrap_or(0);
    let (rows, totals) = lines(doc, t, trip);
```

(`page` goes on unchanged from `// Loops and ties closed by this trip's shots`.)

- [ ] **Step 3: `TripDetail` and `trip_detail`.** In `page.rs`, after the `TripChoice` struct, add:

```rust
/// One trip's settings and totals, as its registry settings read them (spec 2026-12-14-trips-scans-registry).
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct TripDetail {
    /// The trip.
    pub id: Id,
    /// Its place among the trips (0 first).
    pub index: usize,
    /// How many trips the cave has.
    pub count: usize,
    /// Trip name.
    pub name: String,
    /// Date as `YYYY-MM-DD`, or empty.
    pub date: String,
    /// What they measured with.
    pub instruments: String,
    /// Magnetic declination, degrees east.
    pub declination: Option<f64>,
    /// Where the declination came from: `file`, `user`, `igrf`, or empty.
    pub declination_source: String,
    /// `ft` or `m`.
    pub unit: String,
    /// `slope` or `horizontal` (empty is read as `slope`).
    pub tape_mode: String,
    /// The station prefix, or empty.
    pub prefix: String,
    /// The station the trip starts from, if set.
    pub start: Option<Id>,
    /// That station's label, or empty.
    pub start_label: String,
    /// Shots between stations that count (the page's total).
    pub shots: usize,
    /// Splays.
    pub splays: usize,
    /// Surveyed length, metres (the page's total).
    pub length: f64,
    /// Shots with a bearing (foresight or backsight): what a declination change turns.
    pub bearings: usize,
}
```

After the `trips` function, add:

```rust
/// One trip's settings and totals, or `None` when there is no such trip. Cheaper than [`page`]: no loops are solved.
pub fn trip_detail(doc: &Document, trip: Id) -> Option<TripDetail> {
    let t = doc.entity(trip).filter(|e| e.kind() == Kind::Trip)?;
    let order = ordered(doc, Kind::Trip, Field::TripOrder);
    let index = order.iter().position(|x| *x == trip).unwrap_or(0);
    let (_, totals) = lines(doc, t, trip);
    let bearings = trip_shots(doc, trip)
        .into_iter()
        .filter(|s| {
            doc.entity(*s).is_some_and(|e| {
                e.number(Field::ShotAzimuth).is_some() || e.number(Field::ShotBackAzimuth).is_some()
            })
        })
        .count();
    let start = t
        .reference(Field::TripStartStation)
        .filter(|s| doc.entity(*s).is_some());
    Some(TripDetail {
        id: trip,
        index,
        count: order.len(),
        name: t.text(Field::TripName),
        date: t.text(Field::TripDate),
        instruments: t.text(Field::TripInstruments),
        declination: t.number(Field::TripDeclination),
        declination_source: t.text(Field::TripDeclinationSource),
        unit: if t.text(Field::TripDistanceUnit) == "ft" { "ft" } else { "m" }.into(),
        tape_mode: if t.text(Field::TripTapeMode) == "horizontal" { "horizontal" } else { "slope" }.into(),
        prefix: t.text(Field::TripPrefix),
        start,
        start_label: start.map(|s| label(doc, Some(s))).unwrap_or_default(),
        shots: totals.shots,
        splays: totals.splays,
        length: totals.length,
        bearings,
    })
}
```

In `crates/cave-notebook/src/lib.rs` replace

```rust
pub use page::{ClosureRow, Lrud, Page, Row, RowKind, Totals, TripChoice, page, trips};
```

with

```rust
pub use page::{
    ClosureRow, Lrud, Page, Row, RowKind, Totals, TripChoice, TripDetail, page, trip_detail, trips,
};
```

- [ ] **Step 4: A typed declination says so.** In `crates/cave-notebook/src/edit.rs`, in `set_trip_declination`, replace

```rust
    if t.number(Field::TripDeclination) != Some(new) {
        actions.push(Action::Set {
            id: trip,
            field: Field::TripDeclination,
            value: Value::Number(Some(new)),
        });
    }
    Ok(actions)
}
```

with

```rust
    if t.number(Field::TripDeclination) != Some(new) {
        actions.push(Action::Set {
            id: trip,
            field: Field::TripDeclination,
            value: Value::Number(Some(new)),
        });
        if t.text(Field::TripDeclinationSource) != "user" {
            // typed here, so the trip's Info says "typed", not the file's or IGRF's
            actions.push(Action::Set {
                id: trip,
                field: Field::TripDeclinationSource,
                value: Value::Text("user".into()),
            });
        }
    }
    Ok(actions)
}
```

and add a line to its doc comment: `/// A changed value is recorded as typed (`TripDeclinationSource` = `user`).`

- [ ] **Step 5: Run the checks.**

```bash
export PATH=/opt/homebrew/opt/rustup/bin:$PATH
cargo fmt -p cave-notebook
cargo test -p cave-notebook -p cave-formats -p cave-wasm
cargo clippy -p cave-notebook --all-targets -- -D warnings
cargo build --target wasm32-unknown-unknown -p cave-id -p cave-store -p cave-log -p cave-geom -p cave-doc -p cave-survey -p cave-notebook -p cave-scans -p cave-pattern -p cave-snap -p cave-geo -p cave-oplog -p cave-shield -p cave-photo -p cave-depth -p cave-voice -p cave-team -p cave-fold -p cave-cloudwalls
python3 tools/make_code_index.py && python3 tools/make_code_index.py --check
```

Expected: all `ok`, 0 failed; the index is rewritten with `TripDetail` and `trip_detail`. If a `cave-formats` export test fails because a typed declination now carries `user`, read the failing assertion: the exporter must treat `user` as a given value (as it does `file`); fix the test's expectation only if the exporter's output is right.

- [ ] **Step 6: Commit**

```bash
git add crates/cave-notebook/src/page.rs crates/cave-notebook/src/lib.rs crates/cave-notebook/src/edit.rs crates/cave-notebook/tests/notebook.rs docs/CODE-INDEX.md
git commit -m "feat(notebook): a trip's detail without solving loops; a typed declination is recorded as typed

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>"
```

---

### Task 2: The trip_detail door and engine.tripDetail

**Goal:** The web app reads one trip's detail through `engine.tripDetail(trip)` (one door, JSON or `null`), classified as a read; a declination typed through the Notebook's door reads back as `user` and one Notebook undo takes both back.

**Files:**
- Modify: `crates/cave-wasm/src/lib.rs` (door after `notebook_trip_removal`; new test module at the end)
- Modify: `apps/web/src/lib/notebook.ts` (`TripDetail` after `TripChoice`)
- Modify: `apps/web/src/lib/engine.ts` (wasm import line; the `./notebook` type import; wrapper after `notebookTripRemoval`)
- Modify: `apps/web/src/lib/readonly.ts` (`READS`)

**Acceptance Criteria:**
- [ ] `cargo test -p cave-wasm` passes, including the two tests of `trip_door_tests`.
- [ ] `trip_detail("not an id")` is `null`; after `notebook_set_declination(trip, 1.37)` the detail's `declination_source` is `user`, and `undo("notebook")` gives back the detail as it was.
- [ ] After the wasm rebuild, `npx svelte-check` reports 0 errors and `npm test` passes (`test:readonly` included).

**Verify:** `export PATH=/opt/homebrew/opt/rustup/bin:$PATH && cargo test -p cave-wasm && cargo clippy -p cave-wasm --all-targets -- -D warnings && wasm-pack build crates/cave-wasm --target web --out-dir "$PWD/apps/web/src/wasm" --out-name cave_wasm --dev && (cd apps/web && npx svelte-check && npm test) && python3 tools/make_code_index.py --check` → 0 failed; `svelte-check found 0 errors`; index current.

**Steps:**

- [ ] **Step 1: Write the failing door tests.** Append to the end of `crates/cave-wasm/src/lib.rs`:

```rust
#[cfg(test)]
mod trip_door_tests {
    use super::*;

    fn open_pitfall() {
        let json = std::fs::read_to_string(format!(
            "{}/../cave-survey/tests/golden/PitfallCave.json",
            env!("CARGO_MANIFEST_DIR")
        ))
        .unwrap();
        assert!(!open_demo(&json).starts_with("error"));
    }

    fn first_trip() -> String {
        let v: serde_json::Value = serde_json::from_str(&notebook_trips()).unwrap();
        v[0]["id"].as_str().unwrap().to_string()
    }

    fn detail(trip: &str) -> serde_json::Value {
        serde_json::from_str(&trip_detail(trip)).unwrap()
    }

    #[test]
    fn a_trips_detail_matches_its_page() {
        open_pitfall();
        let t = first_trip();
        let d = detail(&t);
        let p: serde_json::Value = serde_json::from_str(&notebook_page(&t)).unwrap();
        assert_eq!(d["shots"], p["totals"]["shots"]);
        assert_eq!(d["length"], p["totals"]["length"]);
        assert_eq!(d["index"], 0);
        assert_eq!(d["tape_mode"], "slope");
        assert_eq!(trip_detail("not an id"), "null");
    }

    #[test]
    fn a_declination_typed_in_the_notebook_reads_typed_and_one_undo_takes_it_back() {
        open_pitfall();
        let t = first_trip();
        let before = detail(&t);
        assert_eq!(notebook_set_declination(&t, 1.37), "ok");
        assert_eq!(detail(&t)["declination_source"], "user");
        assert!(undo("notebook"));
        assert_eq!(detail(&t), before);
    }
}
```

Run: `cargo test -p cave-wasm trip_door_tests`
Expected: fails to compile (`trip_detail` not found).

- [ ] **Step 2: The door.** In `crates/cave-wasm/src/lib.rs`, after the `notebook_trip_removal` function, add:

```rust
/// One trip's settings and totals (JSON, crates/cave-notebook `TripDetail`), or `null` when there is no such trip.
#[wasm_bindgen]
pub fn trip_detail(trip: &str) -> String {
    DOC.with(|d| {
        let t = parse_id(trip)
            .zip(d.borrow().as_ref())
            .and_then(|(t, doc)| cave_notebook::trip_detail(doc, t));
        serde_json::to_string(&t).unwrap_or_else(|_| "null".into())
    })
}
```

- [ ] **Step 3: Run the Rust checks.**

```bash
export PATH=/opt/homebrew/opt/rustup/bin:$PATH
cargo fmt -p cave-wasm && cargo test -p cave-wasm && cargo clippy -p cave-wasm --all-targets -- -D warnings
python3 tools/make_code_index.py && python3 tools/make_code_index.py --check
```

Expected: 0 failed.

- [ ] **Step 4: The web type and wrapper.** Re-read `apps/web/src/lib/notebook.ts`. After the `TripChoice` interface add:

```ts
/** One trip's settings and totals (crates/cave-notebook `TripDetail`): what a picked trip's settings read. */
export interface TripDetail {
  id: string;
  index: number;
  count: number;
  name: string;
  date: string;
  instruments: string;
  declination: number | null;
  /** `file`, `user` (typed), `igrf`, or ''. */
  declination_source: string;
  unit: 'ft' | 'm';
  tape_mode: 'slope' | 'horizontal';
  prefix: string;
  start: string | null;
  start_label: string;
  shots: number;
  splays: number;
  /** Metres. */
  length: number;
  /** Shots with a bearing: what a declination change turns. */
  bearings: number;
}
```

Re-read `apps/web/src/lib/engine.ts`. In the long `import init, { ... } from '../wasm/cave_wasm.js';` line add `trip_detail, ` right after `notebook_trip_removal, `. Replace

```ts
import type { Lrud, NotebookPage, TripChoice } from './notebook';
```

with

```ts
import type { Lrud, NotebookPage, TripChoice, TripDetail } from './notebook';
```

After the `notebookTripRemoval` wrapper (ending `  },`) add:

```ts
  /** One trip's settings and totals (a picked trip's registry settings read them), or null. */
  tripDetail: (trip: string): TripDetail | null => JSON.parse(trip_detail(trip)),
```

Re-read `apps/web/src/lib/readonly.ts`. In `READS` add `'tripDetail',` after `'notebookPage',` (or wherever the notebook reads are listed).

- [ ] **Step 5: Check the web build.**

```bash
export PATH=/opt/homebrew/opt/rustup/bin:$PATH
wasm-pack build crates/cave-wasm --target web --out-dir "$PWD/apps/web/src/wasm" --out-name cave_wasm --dev
cd apps/web && npx svelte-check && npm test
```

Expected: `svelte-check found 0 errors`; every check passes (`readonly ok`).

- [ ] **Step 6: Commit**

```bash
git add crates/cave-wasm/src/lib.rs apps/web/src/lib/notebook.ts apps/web/src/lib/engine.ts apps/web/src/lib/readonly.ts docs/CODE-INDEX.md
git commit -m "feat(wasm): trip_detail door and engine.tripDetail

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>"
```

---

### Task 3: New controls, groups and one-call writes in properties.ts

**Goal:** The registry knows the subject kinds `trip`, `member` and `scanpage`; the controls `date`, `team` and `multi`; the groups `Team`, `Start`, `Page` and `Fit` (between Trip and Scan); and a property may write many things in one call (`writeMany`), show a total for several (`total`), carry a ⚠ (`warn`), say what a change did (`done`, read before the change), list people (`team`) or tick options (`has`/`tick`).

**Files:**
- Modify: `apps/web/src/lib/properties.ts`
- Modify: `apps/web/tests/properties.check.ts` (append before the final `if (bad)`)

**Acceptance Criteria:**
- [ ] `npm run test:properties` passes with the new cases: `writeMany` gets one call with only the things that differ; a tick list counts "k of n" and ticks or unticks only where needed, with words; `applyAll` gives words only for a change that went through; team chips are the union with "k of n" and a role that differs reads null (various); add to all skips trips that have the person (by id, or by name with case and spaces ignored); remove from all; the group order.
- [ ] `npx svelte-check` 0 errors; `npm test` passes.

**Verify:** `cd apps/web && npm run test:properties && npx svelte-check && npm test` → `properties ok`; 0 errors; all pass.

**Steps:**

- [ ] **Step 1: Write the failing tests.** Re-read `apps/web/tests/properties.check.ts` (piece 2 added cases and `at`). Insert before the final `if (bad) process.exit(1);`:

```ts
// spec 2026-12-14-trips-scans-registry: one call for many, totals, tick lists, teams, words after a change
import { addToAll, applyAll, applyTick, multiState, removeFromAll, teamChips, tickAll, type TeamPerson } from '../src/lib/properties.ts';
const many: string[] = [];
const allAtOnce: Prop<S> = { ...note, id: 'many', control: 'toggle', read: (s) => s.data.note === 'y', write: () => 'error: one at a time', writeMany: (subs, v) => (many.push(`${subs.map((s) => s.id).join('+')}=${v}`), 'ok') };
ok(writeAll([st, sh, sh2], allAtOnce, true) === 'ok' && many.join('|') === 'a+b=true', `one call for every thing that differs (got ${many.join('|')})`);
many.length = 0;
ok(writeAll([sh2], allAtOnce, true) === 'ok' && many.length === 0, 'nothing differs: no call');
const shotsIn: Prop<S> = { ...note, id: 'shots', control: 'info', read: (s) => s.data.tape ?? 0, write: () => 'error: read only', total: (subs) => `${subs.reduce((n, s) => n + (s.data.tape ?? 0), 0)} in all` };
ok(shotsIn.total!([sh, sh2]) === '6 in all', 'a total for several');
// a tick list: which trips a page goes with
const linksOf = new Map<string, Set<string>>([['pa', new Set(['t1'])], ['pb', new Set(['t1', 't2'])]]);
const ticks: string[] = [];
const tripsOf: Prop<S> = {
  ...note,
  id: 'trips',
  control: 'multi',
  options: () => [['t1', 'One'], ['t2', 'Two']],
  read: (s) => [...linksOf.get(s.id)!].sort().join(),
  has: (s, o) => linksOf.get(s.id)!.has(o),
  tick: (s, o, on) => (ticks.push(`${on ? '+' : '-'}${s.id}:${o}`), 'ok'),
  write: () => 'error: tick them',
  done: (subs, v) => (String(v).startsWith('-') ? `took ${subs.length} off` : ''),
};
const pA: S = { type: 'scanpage', id: 'pa', data: { note: '' } };
const pB: S = { type: 'scanpage', id: 'pb', data: { note: '' } };
ok(multiState([pA, pB], tripsOf, 't1').on === 2 && multiState([pA, pB], tripsOf, 't2').on === 1 && multiState([pA, pB], tripsOf, 't2').of === 2, 'how many hold each option');
ok(tickAll([pA, pB], tripsOf, 't2', true) === 'ok' && ticks.join() === '+pa:t2', 'ticking adds only where it is missing');
ticks.length = 0;
const untick = applyTick([pA, pB], tripsOf, 't1', false);
ok(ticks.join() === '-pa:t1,-pb:t1' && untick.said === 'took 2 off', `unticking takes it off each, with words (got ${ticks.join()} / ${untick.said})`);
// words after a change, read before it
const saying: Prop<S> = { ...note, id: 'saying', done: (subs, v) => `set ${subs.length} to ${v}` };
ok(applyAll([st, sh2], saying, 'y').said === 'set 2 to y', 'the words of a change that went through');
ok(applyAll([sh2], saying, 'y').said === '', 'nothing changed: no words');
// teams of several trips
const teamsOf = new Map<string, TeamPerson[]>([
  ['t1', [{ caver: 'ana', name: 'Ana Ruiz', role: 'book', written: false }, { caver: 'ben', name: 'Ben Cole', role: '', written: false }]],
  ['t2', [{ caver: 'ana', name: 'Ana Ruiz', role: 'point', written: false }]],
  ['t3', [{ caver: 'ana', name: 'Ana Ruiz', role: 'book', written: false }, { caver: 'cat', name: 'Cat Diaz', role: '', written: true }]],
]);
const tc: string[] = [];
const teamP: Prop<S> = {
  ...note,
  id: 'team',
  group: 'Team',
  control: 'team',
  read: () => null,
  write: () => 'error: use the chips',
  team: { list: (s) => teamsOf.get(s.id) ?? [], add: (s, who) => (tc.push(`+${s.id}:${who.caver ?? who.name}`), 'ok'), remove: (s, c) => (tc.push(`-${s.id}:${c}`), 'ok') },
};
const T = (id: string): S => ({ type: 'trip', id, data: { note: '' } });
const three = [T('t1'), T('t2'), T('t3')];
const chips = teamChips(three, teamP);
ok(chips.map((c) => `${c.name}:${c.on}/${c.of}:${c.role}`).join('|') === 'Ana Ruiz:3/3:null|Ben Cole:1/3:|Cat Diaz:1/3:', `everyone on any trip, on how many, a differing role is null (got ${chips.map((c) => `${c.name}:${c.on}/${c.of}:${c.role}`).join('|')})`);
ok(chips.find((c) => c.caver === 'cat')!.written && !chips.find((c) => c.caver === 'ana')!.written, 'a name only written on a trip stays grey');
ok(addToAll(three, teamP, { caver: 'ben' }) === 'ok' && tc.join() === '+t2:ben,+t3:ben', 'add to all skips trips that have them');
tc.length = 0;
addToAll([T('t1'), T('t2')], teamP, { name: 'ana  RUIZ' });
ok(tc.length === 0, 'a typed name matches with case and spaces ignored');
removeFromAll(three, teamP, 'ben');
ok(tc.join() === '-t1:ben', 'remove from all takes them off only where they are');
ok(['Trip', 'Team', 'Start', 'Page', 'Fit', 'Scan'].map(at).every((x, i, a) => x >= 0 && (i === 0 || x === a[i - 1] + 1)), 'Team, Start, Page and Fit come between Trip and Scan');
```

Run: `cd apps/web && npm run test:properties`
Expected: fails to load (`addToAll` is not exported).

- [ ] **Step 2: Kinds, controls and groups.** Re-read `apps/web/src/lib/properties.ts`. Replace

```ts
export type SubjectType = 'station' | 'shot' | 'drawn' | 'scan' | 'photo' | 'voice' | 'measure' | 'caver';
```

with

```ts
export type SubjectType = 'station' | 'shot' | 'drawn' | 'scan' | 'photo' | 'voice' | 'measure' | 'caver' | 'trip' | 'member' | 'scanpage';
```

In the `Control` type's doc comment add `` `date` a date (`YYYY-MM-DD`, empty clears); `team` people as chips (`Prop.team`); `multi` a tick per option (`Prop.has`, `Prop.tick`).`` and add `| 'date' | 'team' | 'multi'` at the end of the union.

Replace piece 2's `GROUPS` line (it reads `export const GROUPS = ['Clip', 'Name', ... 'Lead', 'Trip', 'Scan', ...`) so that `'Team', 'Start', 'Page', 'Fit'` come right after `'Trip'`:

```ts
/** The groups settings are listed under, in order (spec 2026-12-14-survey-drawn-registry decision 5; spec
 * 2026-12-14-trips-scans-registry decision 9: Team, Start, Page and Fit after Trip). */
export const GROUPS = ['Clip', 'Name', 'Note', 'Symbol', 'Line', 'Text format', 'Leader', 'Dimensions', 'Measured', 'Flags', 'Mark', 'Lead', 'Trip', 'Team', 'Start', 'Page', 'Fit', 'Scan', 'Photo', 'Voice note', 'Aim', 'By', 'Caver', 'Info'] as const;
```

(If piece 2's list reads differently, keep it and insert the four names after `'Trip'`.)

- [ ] **Step 3: The new `Prop` fields.** Before `export interface Prop` add:

```ts
/** One person on a trip, as a team setting lists them. `written`: a name only written on the trip so far. */
export interface TeamPerson {
  caver: string;
  name: string;
  role: string;
  written: boolean;
}
```

In `Prop`, after the `one?: true;` field piece 2 added, add:

```ts
  /** Several picked: one call that writes `v` to all of them (one engine call for every picked page). `writeAll` uses it when present. */
  writeMany?(subjects: S[], v: Value): string;
  /** Several picked: the words a read-only row shows for all of them together (`132 in all`) instead of the shared value or VARIOUS. */
  total?(subjects: S[]): string;
  /** What a change does, said before it is made: a ⚠ beside the setting (its words as the tooltip; under it on the phone). */
  warn?(subjects: S[]): string;
  /** After a change went through: what it did in words ("Turned 46 bearings by +1.5°. Undo turns them back."), read from
   * the picked things as they were before it; '' for nothing to say. For a `multi` setting `v` is `+<option>` or `-<option>`. */
  done?(subjects: S[], v: Value): string;
  /** A `team` setting: the people on one thing, and putting one on or taking one off. */
  team?: { list(s: S): TeamPerson[]; add(s: S, who: { caver?: string; name?: string }): string; remove(s: S, caver: string): string };
  /** A `multi` setting: whether one thing holds `option` (one of `options`). */
  has?(s: S, option: string): boolean;
  /** A `multi` setting: ticks or unticks `option` on one thing. */
  tick?(s: S, option: string, on: boolean): string;
```

- [ ] **Step 4: `writeAll` and the helpers.** Replace

```ts
/** Writes `v` to every subject that does not already hold it. Returns `ok`, or the last error. */
export function writeAll<S extends Subject>(subjects: S[], p: Prop<S>, v: Value): string {
  let out = 'ok';
  for (const s of subjects) {
    if (same(p.read(s), v)) continue;
    const r = p.write(s, v);
    if (r !== 'ok') out = r;
  }
  return out;
}
```

with

```ts
/** Writes `v` to every subject that does not already hold it (in one call when the property has `writeMany`). Returns `ok`, or the last error. */
export function writeAll<S extends Subject>(subjects: S[], p: Prop<S>, v: Value): string {
  const todo = subjects.filter((s) => !same(p.read(s), v));
  if (p.writeMany) return todo.length ? p.writeMany(todo, v) : 'ok';
  let out = 'ok';
  for (const s of todo) {
    const r = p.write(s, v);
    if (r !== 'ok') out = r;
  }
  return out;
}

/** `writeAll`, and what the change did in words (`done`, read before the change) when it went through. */
export function applyAll<S extends Subject>(subjects: S[], p: Prop<S>, v: Value): { result: string; said: string } {
  const said = p.done && subjects.some((s) => !same(p.read(s), v)) ? p.done(subjects, v) : '';
  const result = writeAll(subjects, p, v);
  return { result, said: result === 'ok' ? said : '' };
}

/** How many of the picked things hold a `multi` setting's option. */
export function multiState<S extends Subject>(subjects: S[], p: Prop<S>, option: string): { on: number; of: number } {
  return { on: subjects.filter((s) => !!p.has?.(s, option)).length, of: subjects.length };
}

/** Ticks (or unticks) an option on every picked thing that does not hold it that way yet. `ok`, or the last error. */
export function tickAll<S extends Subject>(subjects: S[], p: Prop<S>, option: string, on: boolean): string {
  if (!p.tick || !p.has) return 'error: this setting has nothing to tick';
  let out = 'ok';
  for (const s of subjects) {
    if (p.has(s, option) === on) continue;
    const r = p.tick(s, option, on);
    if (r !== 'ok') out = r;
  }
  return out;
}

/** `tickAll`, and what it did in words (`done` with `+<option>` or `-<option>`). */
export function applyTick<S extends Subject>(subjects: S[], p: Prop<S>, option: string, on: boolean): { result: string; said: string } {
  const said = p.done && subjects.some((s) => !!p.has?.(s, option) !== on) ? p.done(subjects, `${on ? '+' : '-'}${option}`) : '';
  const result = tickAll(subjects, p, option, on);
  return { result, said: result === 'ok' ? said : '' };
}

/** One person across the picked things' teams: on how many of them, and their role (null when it differs). */
export interface TeamChip {
  caver: string;
  name: string;
  role: string | null;
  written: boolean;
  on: number;
  of: number;
}

/** Everyone on any picked thing's team, in the order first met. */
export function teamChips<S extends Subject>(subjects: S[], p: Prop<S>): TeamChip[] {
  const out: TeamChip[] = [];
  for (const s of subjects)
    for (const m of p.team?.list(s) ?? []) {
      const c = out.find((x) => x.caver === m.caver);
      if (!c) out.push({ caver: m.caver, name: m.name, role: m.role, written: m.written, on: 1, of: subjects.length });
      else {
        c.on += 1;
        c.written ||= m.written;
        if (c.role !== m.role) c.role = null;
      }
    }
  return out;
}

/** A name with case and spaces ignored (the rule of crates/cave-team `name_key` and lib/caver-index.ts `nameKey`). */
const personKey = (n: string): string => n.replace(/\s+/g, '').toLowerCase();

/** Puts a person on every picked thing's team that does not have them (by caver id, or by name). `ok`, or the last error. */
export function addToAll<S extends Subject>(subjects: S[], p: Prop<S>, who: { caver?: string; name?: string }): string {
  if (!p.team) return 'error: this setting has no team';
  let out = 'ok';
  for (const s of subjects) {
    const now = p.team.list(s);
    if (now.some((m) => (who.caver ? m.caver === who.caver : personKey(m.name) === personKey(who.name ?? '')))) continue;
    const r = p.team.add(s, who);
    if (r !== 'ok') out = r;
  }
  return out;
}

/** Takes a person off every picked thing's team that has them. `ok`, or the last error. */
export function removeFromAll<S extends Subject>(subjects: S[], p: Prop<S>, caver: string): string {
  if (!p.team) return 'error: this setting has no team';
  let out = 'ok';
  for (const s of subjects) {
    if (!p.team.list(s).some((m) => m.caver === caver)) continue;
    const r = p.team.remove(s, caver);
    if (r !== 'ok') out = r;
  }
  return out;
}
```

- [ ] **Step 5: Run the checks.**

```bash
cd apps/web && npm run test:properties && npx svelte-check && npm test
```

Expected: `properties ok`; `svelte-check found 0 errors` (the new controls are not drawn yet: `RegistryGroup` and `CommonProps` fall through their `{#if}` chains for them); every check passes.

- [ ] **Step 6: Commit**

```bash
git add apps/web/src/lib/properties.ts apps/web/tests/properties.check.ts
git commit -m "feat(web): registry kinds trip, member, scan page; date, team and tick-list settings; one call for many

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>"
```

---

### Task 4: Trips, members and scan pages are picked among their own kind

**Goal:** `PickKind` has `trip`, `member` and `scanpage`; Shift/Ctrl-adding one of them keeps only others of the same kind (and lets go of lines), while stations, shots, scans, photos, voice notes and measurements still mix as before; a list can pick a run (`runBetween`) or a set at once (`setPicks`).

**Files:**
- Create: `apps/web/src/lib/pick-run.ts`
- Create: `apps/web/tests/pickrun.check.ts`
- Modify: `apps/web/package.json` (`test:pickrun`, the `test` chain)
- Modify: `apps/web/src/lib/cave.svelte.ts` (`PickKind`, `togglePick`, new `setPicks`)
- Modify: `apps/web/src/lib/inspectors.ts` (`InspectorKind`)

**Acceptance Criteria:**
- [ ] `npm run test:pickrun` passes: survey things still mix; a trip lets go of other kinds; trips add and drop among themselves; members and trips do not mix; a halo is picked alone; a run either way; Shift-click, Ctrl-click and a plain click in a list.
- [ ] `npx svelte-check` 0 errors; `npm test` passes.

**Verify:** `cd apps/web && npm run test:pickrun && npx svelte-check && npm test` → `pick run ok`; 0 errors; all pass.

**Steps:**

- [ ] **Step 1: Write the failing tests.** Create `apps/web/tests/pickrun.check.ts`:

```ts
// What is picked when a trip, member or scan page joins a pick, and a list's Shift / Ctrl clicks (lib/pick-run.ts).
import { listClick, runBetween, toggledPicks, type Pick } from '../src/lib/pick-run.ts';

let bad = false;
const ok = (c: boolean, m: string) => {
  if (!c) {
    bad = true;
    console.error('FAIL:', m);
  }
};
const P = (kind: string, id: string): Pick => ({ kind, id });
const txt = (l: Pick[] | null) => (l === null ? 'alone' : l.map((p) => `${p.kind}:${p.id}`).join());

ok(txt(toggledPicks([P('station', 'a')], 'leg', 'b')) === 'station:a,leg:b', 'survey things still mix');
ok(txt(toggledPicks([P('station', 'a'), P('scan', 's')], 'trip', 't1')) === 'trip:t1', 'a trip lets go of other kinds');
ok(txt(toggledPicks([P('trip', 't1')], 'trip', 't2')) === 'trip:t1,trip:t2', 'trips add among themselves');
ok(txt(toggledPicks([P('trip', 't1'), P('trip', 't2')], 'trip', 't1')) === 'trip:t2', 'and drop again');
ok(txt(toggledPicks([P('trip', 't1')], 'station', 'a')) === 'station:a', 'a station lets go of trips');
ok(txt(toggledPicks([P('member', 'm')], 'trip', 't1')) === 'trip:t1', 'members and trips do not mix');
ok(txt(toggledPicks([P('scanpage', 'p1')], 'scanpage', 'p2')) === 'scanpage:p1,scanpage:p2', 'scan pages add among themselves');
ok(toggledPicks([], 'halo', 'h') === null, 'a halo is picked alone');
ok(runBetween(['a', 'b', 'c', 'd'], 'b', 'd').join() === 'b,c,d' && runBetween(['a', 'b', 'c', 'd'], 'c', 'a').join() === 'a,b,c', 'a run either way');
ok(runBetween(['a', 'b'], 'x', 'b').join() === 'b' && runBetween(['a'], 'a', 'z').length === 0, 'no anchor: just the one; not in the list: nothing');
const order = ['a', 'b', 'c'];
ok(txt(listClick([P('trip', 'a')], 'trip', order, 'a', 'c', { shift: true, toggle: false })) === 'trip:a,trip:b,trip:c', 'Shift-click picks the run');
ok(txt(listClick([P('trip', 'a')], 'trip', order, 'a', 'c', { shift: false, toggle: true })) === 'trip:a,trip:c', 'Ctrl-click adds one');
ok(txt(listClick([P('trip', 'a'), P('trip', 'c')], 'trip', order, 'a', 'c', { shift: false, toggle: true })) === 'trip:a', 'Ctrl-click drops one');
ok(txt(listClick([P('trip', 'a'), P('trip', 'c')], 'trip', order, 'a', 'b', { shift: false, toggle: false })) === 'trip:b', 'a plain click picks one');

if (bad) process.exit(1);
console.log('pick run ok');
```

In `apps/web/package.json` add `"test:pickrun": "node --experimental-strip-types tests/pickrun.check.ts",` after `"test:ribbongroups"`, and append ` && npm run test:pickrun` to the end of the `"test"` script.

Run: `cd apps/web && npm run test:pickrun`
Expected: fails to load (`pick-run.ts` does not exist).

- [ ] **Step 2: The rules.** Create `apps/web/src/lib/pick-run.ts`:

```ts
// Which things are picked, as rules the views and the lists share (spec 2026-12-14-trips-scans-registry decisions 7, 8
// and 21). A trip, a trip member or a scan page is picked only among its own kind: picking one lets go of everything
// else, and Shift/Ctrl adds only others of that kind (a mix would share no setting). Stations, legs, splays, placed
// scans, photos, voice notes and measurements mix as before. Engine-free: tests/pickrun.check.ts.

/** One picked thing. */
export interface Pick {
  kind: string;
  id: string;
}

/** Kinds picked only among themselves. */
export const OWN_KINDS: readonly string[] = ['trip', 'member', 'scanpage'];
/** Kinds that can be picked several at a time. */
const MULTI: readonly string[] = ['station', 'leg', 'splay', 'scan', 'photo', 'voice', 'measure', ...OWN_KINDS];

/** The picks after `kind`/`id` is added (or taken out again), or null when that kind is always picked alone (a halo). */
export function toggledPicks(picks: Pick[], kind: string, id: string): Pick[] | null {
  if (!MULTI.includes(kind)) return null;
  const own = OWN_KINDS.includes(kind);
  const base = picks.filter((p) => (own ? p.kind === kind : MULTI.includes(p.kind) && !OWN_KINDS.includes(p.kind)));
  const has = base.some((p) => p.kind === kind && p.id === id);
  return has ? base.filter((p) => !(p.kind === kind && p.id === id)) : [...base, { kind, id }];
}

/** Shift-click in a list: the ids from `anchor` to `to` in list order (just `to` when the anchor is not in it; none when `to` is not). */
export function runBetween(order: string[], anchor: string, to: string): string[] {
  const a = order.indexOf(anchor);
  const b = order.indexOf(to);
  if (b < 0) return [];
  if (a < 0) return [to];
  return order.slice(Math.min(a, b), Math.max(a, b) + 1);
}

/** A click on `id` in a list of `kind`: plain picks it alone, Shift the run from `anchor`, Ctrl/⌘ adds or drops it. */
export function listClick(picks: Pick[], kind: string, order: string[], anchor: string, id: string, mods: { shift: boolean; toggle: boolean }): Pick[] {
  if (mods.shift) return runBetween(order, anchor, id).map((x) => ({ kind, id: x }));
  if (mods.toggle) return toggledPicks(picks, kind, id) ?? [{ kind, id }];
  return [{ kind, id }];
}
```

- [ ] **Step 3: Use them.** Re-read `apps/web/src/lib/cave.svelte.ts`. Add `import { OWN_KINDS, toggledPicks } from './pick-run';` with its other imports. Replace

```ts
export type PickKind = '' | 'station' | 'leg' | 'splay' | 'halo' | 'viewframe' | 'scan' | 'sectiongrid' | 'photo' | 'voice' | 'measure';
```

with

```ts
export type PickKind = '' | 'station' | 'leg' | 'splay' | 'halo' | 'viewframe' | 'scan' | 'sectiongrid' | 'photo' | 'voice' | 'measure' | 'trip' | 'member' | 'scanpage';
```

Replace the body of `togglePick`

```ts
  if (!kind) return setPick('', '');
  const multi = (k: PickKind) => k === 'station' || k === 'leg' || k === 'splay' || k === 'scan' || k === 'photo' || k === 'voice' || k === 'measure';
  if (!multi(kind)) return setPick(kind, id);
  const has = cave.picks.some((p) => p.kind === kind && p.id === id);
  const base = cave.picks.filter((p) => multi(p.kind));
  const next = has ? base.filter((p) => !(p.kind === kind && p.id === id)) : [...base, { kind, id }];
  cave.picks = next;
  cave.pick = next[0] ? { ...next[0] } : { kind: '', id: '' };
```

with

```ts
  if (!kind) return setPick('', '');
  const next = toggledPicks(cave.picks, kind, id) as { kind: PickKind; id: string }[] | null;
  if (!next) return setPick(kind, id);
  // a trip, member or scan page is picked only among its own kind: lines selected go too (lib/pick-run.ts)
  if (OWN_KINDS.includes(kind)) cave.selected = '';
  cave.picks = next;
  cave.pick = next[0] ? { ...next[0] } : { kind: '', id: '' };
```

and update its doc comment's first line to `Adds a thing to what is picked (or takes it out again): a station, leg, splay, placed scan, photo, voice note or measurement keeps lines already selected (a touch screen builds a multiple selection by tapping); a trip, member or scan page joins only others of its kind.` After `dropPick` add:

```ts
/** Picks several things at once (a run picked in a list); the first is `pick`. Lines selected are let go. */
export function setPicks(list: { kind: PickKind; id: string }[]) {
  cave.picks = list.map((p) => ({ ...p }));
  cave.pick = list[0] ? { ...list[0] } : { kind: '', id: '' };
  if (list.length) cave.selected = '';
}
```

Re-read `apps/web/src/lib/inspectors.ts`. Replace

```ts
export type InspectorKind = Exclude<PickKind, '' | 'station' | 'leg' | 'splay' | 'photo' | 'voice'>;
```

with

```ts
export type InspectorKind = Exclude<PickKind, '' | 'station' | 'leg' | 'splay' | 'photo' | 'voice' | 'trip' | 'member' | 'scanpage'>;
```

- [ ] **Step 4: Run the checks.**

```bash
cd apps/web && npm run test:pickrun && npx svelte-check && npm test
```

Expected: `pick run ok`; 0 errors; all pass.

- [ ] **Step 5: Commit**

```bash
git add apps/web/src/lib/pick-run.ts apps/web/tests/pickrun.check.ts apps/web/package.json apps/web/src/lib/cave.svelte.ts apps/web/src/lib/inspectors.ts
git commit -m "feat(web): trips, members and scan pages are picked among their own kind; list runs

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>"
```

---

### Task 5: A trip's and a member's settings (lib/trip-props.ts)

**Goal:** Engine-free properties for a trip (Name, Date with the "no date" hint, Instruments, Decl. with its ⚠ and the "Turned … bearings" words, Team, Prefix with the clash hint and "Use D", Start station, read-only Unit, Tape, Decl. from, Order, Shots and Length with totals) and a member (Role with the five roles offered, read-only Caver, Trips, Other roles); a prefix or start change on the open trip makes the Survey take it up.

**Files:**
- Create: `apps/web/src/lib/trip-props.ts`
- Create: `apps/web/tests/trip-props.check.ts`
- Modify: `apps/web/package.json` (`test:tripprops`, the `test` chain)

**Acceptance Criteria:**
- [ ] `npm run test:tripprops` passes: Name, Prefix, Start, Order for one trip and not for two; Date and Decl. VARIOUS for differing trips and one write reaches each that differs; Decl. empty is refused; the turn words for one trip and for several; Shots and Length totals; Decl. from words; prefix clash hint and its fix (with follow); a refused prefix does not follow; Start follows; team chips "k of n" through the trip's `team`; Role reads its label, writes what was typed, reads VARIOUS for two members; member ids.
- [ ] `npx svelte-check` 0 errors; `npm test` passes.

**Verify:** `cd apps/web && npm run test:tripprops && npx svelte-check && npm test` → `trip props ok`; 0 errors; all pass.

**Steps:**

- [ ] **Step 1: Write the failing tests.** Create `apps/web/tests/trip-props.check.ts`:

```ts
// A trip's and a trip member's settings (lib/trip-props.ts, spec 2026-12-14-trips-scans-registry), with a stand-in engine.
import { applyAll, commonProps, sharedValue, teamChips, writeAll, type Prop, type Subject, type TeamPerson } from '../src/lib/properties.ts';
import { memberId, memberProps, parseMemberId, roleLabel, tripProps, type MemberData, type TripData } from '../src/lib/trip-props.ts';

let bad = false;
const ok = (c: boolean, m: string) => {
  if (!c) {
    bad = true;
    console.error('FAIL:', m);
  }
};
type T = Subject<TripData>;
type M = Subject<MemberData>;
const calls: string[] = [];
const teams = new Map<string, TeamPerson[]>();
const clashes: Record<string, string[]> = { C: ['Upper series'] };
const io = {
  setTripField: (t: string, f: string, x: string) => (calls.push(`${f} ${t}=${x}`), 'ok'),
  setDeclination: (t: string, d: number) => (calls.push(`decl ${t}=${d}`), 'ok'),
  tripTeam: (t: string) => teams.get(t) ?? [],
  addCaver: (t: string, c: string) => (calls.push(`+${t}:${c}`), 'ok'),
  addMember: (t: string, n: string) => (calls.push(`+${t}:${n}`), 'ok'),
  removeMember: (t: string, c: string) => (calls.push(`-${t}:${c}`), 'ok'),
  setRole: (t: string, c: string, r: string) => (calls.push(`role ${t}:${c}=${r}`), 'ok'),
  setPrefix: (t: string, p: string) => (calls.push(`prefix ${t}=${p}`), /\d$/.test(p) ? 'error: a station prefix must not end in a digit' : 'ok'),
  setStart: (t: string, s: string) => (calls.push(`start ${t}=${s}`), 'ok'),
  prefixClashes: (_t: string, p: string) => clashes[p] ?? [],
  nextPrefix: () => 'D',
  follow: (t: string) => void calls.push(`follow ${t}`),
};
const props = tripProps<T>(io, (s) => s.data, (m) => `${m.toFixed(1)} m`, () => [['s7', 'A7']]);
const byId = (id: string): Prop<T> => props.find((p) => p.id === id)!;
const trip = (id: string, o: Partial<TripData> = {}): T => ({ type: 'trip', id, data: { name: id, date: '2026-11-29', instruments: 'DistoX', declination: 1.5, source: 'user', unit: 'ft', tape: 'slope', prefix: '', start: null, index: 2, count: 12, shots: 46, splays: 20, length: 186.7, bearings: 66, ...o } });
const ids = (subs: T[]) => commonProps(subs, props).map((p) => p.id);

ok(['trip.name', 'trip.prefix', 'trip.start', 'trip.order'].every((id) => ids([trip('a')]).includes(id)), 'one trip: Name, Prefix, Start station and Order');
ok(['trip.name', 'trip.prefix', 'trip.start', 'trip.order'].every((id) => !ids([trip('a'), trip('b')]).includes(id)), 'two trips: none of those');
ok(sharedValue([trip('a'), trip('b', { date: '2026-12-06' })], byId('trip.date')).various, 'Date reads VARIOUS when trips differ');
calls.length = 0;
writeAll([trip('a'), trip('b', { date: '' }), trip('c', { date: '2026-12-01' })], byId('trip.date'), '2026-11-29');
ok(calls.join('|') === 'date b=2026-11-29|date c=2026-11-29', `one date for all, only where it differs (got ${calls.join('|')})`);
ok(byId('trip.date').hint!([trip('a', { date: '' })])!.text.startsWith('No date'), 'a trip with no date says so');
ok(byId('trip.date').hint!([trip('a')]) === null, 'a dated trip: no hint');
ok(sharedValue([trip('a'), trip('b', { declination: 2 })], byId('trip.declination')).various, 'Decl. reads VARIOUS when trips differ');
ok(byId('trip.declination').write(trip('a'), null).startsWith('error'), 'an empty declination is refused');
ok(byId('trip.declination').warn!([trip('a')]) === 'Changing it turns every bearing of this trip (66 shots). Undo turns them back.', 'the warning names the shots');
ok(applyAll([trip('a')], byId('trip.declination'), 3).said === 'Turned 66 bearings by +1.5°. Undo turns them back.', 'the words after one trip turned');
ok(applyAll([trip('a'), trip('b', { declination: 0 }), trip('c', { declination: 3 })], byId('trip.declination'), 3).said === 'Turned 132 bearings on 2 trips. Undo turns them back.', 'several: the trips that turned');
ok(byId('trip.shots').total!([trip('a'), trip('b', { shots: 86 })]) === '132 in all' && byId('trip.length').total!([trip('a'), trip('b', { length: 100 })]) === '286.7 m in all', 'Shots and Length are totals for several');
ok(byId('trip.decl_source').read(trip('a')) === 'typed' && byId('trip.decl_source').read(trip('b', { source: 'igrf' })) === 'IGRF' && byId('trip.decl_source').read(trip('c', { source: '' })) === '—', 'Decl. from in words');
ok(byId('trip.unit').read(trip('a')) === 'feet' && byId('trip.order').read(trip('a')) === '3 of 12', 'Unit and Order in words');
const clash = byId('trip.prefix').hint!([trip('a', { prefix: 'C' })])!;
ok(clash.text.startsWith('Upper series already uses C') && clash.fix?.label === 'Use D', 'a clash names the other trip and offers the free letter');
calls.length = 0;
clash.fix!.run();
ok(calls.join('|') === 'prefix a=D|follow a', `Use D sets it and the Survey follows (got ${calls.join('|')})`);
calls.length = 0;
ok(byId('trip.prefix').write(trip('a'), 'B2').startsWith('error') && !calls.includes('follow a'), 'a refused prefix does not follow');
calls.length = 0;
byId('trip.start').write(trip('a'), 's7');
ok(calls.join('|') === 'start a=s7|follow a' && byId('trip.start').options!()[0][1] === 'Not set', 'Start station follows; Not set first');
teams.set('t1', [{ caver: 'ana', name: 'Ana Ruiz', role: 'book', written: false }]);
teams.set('t2', []);
teams.set('t3', [{ caver: 'ana', name: 'Ana Ruiz', role: 'book', written: false }]);
ok(teamChips([trip('t1'), trip('t2'), trip('t3')], byId('trip.team')).map((c) => `${c.name} ${c.on} of ${c.of}`).join() === 'Ana Ruiz 2 of 3', 'a team of three trips: Ana on two');

const mprops = memberProps<M>(io, (s) => s.data);
const role = mprops.find((p) => p.id === 'member.role')!;
const mem = (trip: string, caver: string, r = ''): M => ({ type: 'member', id: memberId(trip, caver), data: { trip, caver, name: 'Ana Ruiz', role: r, tripName: 'Lower Pitfall', tripDate: '2026-11-29', trips: 7, roles: ['book', 'point'] } });
ok(role.read(mem('t1', 'ana', 'photographer')) === 'Photographer' && roleLabel('rigging') === 'rigging', 'a known role reads its label, another as typed');
calls.length = 0;
writeAll([mem('t1', 'ana', 'book'), mem('t2', 'ana')], role, 'photo');
ok(calls.join('|') === 'role t1:ana=photo|role t2:ana=photo', `one role for all, as typed (the engine keeps "photo" as photographer) (got ${calls.join('|')})`);
ok(sharedValue([mem('t1', 'ana', 'book'), mem('t2', 'ana', 'point')], role).various, 'Role reads VARIOUS for two members');
ok(role.options!().map(([, l]) => l).join() === 'Instruments,Book,Sketch,Point,Photographer', 'the five roles offered as you type');
ok(mprops.find((p) => p.id === 'member.roles')!.read(mem('t1', 'ana', 'book')) === 'Point', 'Other roles leave out this trip’s');
ok(JSON.stringify(parseMemberId(memberId('t1', 'ana'))) === '{"trip":"t1","caver":"ana"}' && parseMemberId('nonsense') === null, 'member ids');

if (bad) process.exit(1);
console.log('trip props ok');
```

In `apps/web/package.json` add `"test:tripprops": "node --experimental-strip-types tests/trip-props.check.ts",` and append ` && npm run test:tripprops` to the `"test"` script.

Run: `cd apps/web && npm run test:tripprops`
Expected: fails to load (`trip-props.ts` does not exist).

- [ ] **Step 2: The props.** Create `apps/web/src/lib/trip-props.ts`:

```ts
// A trip's and a trip member's settings as registry properties (spec 2026-12-14-trips-scans-registry decisions 2, 3 and
// 10 to 18): a trip's Name (one trip), Date, Instruments, Decl., Team, Prefix and Start station (one trip), read-only
// Unit, Tape, Decl. from, Order (one trip), Shots and Length (totals for several); a member's Role and read-only Caver,
// Trips and Other roles. Engine-free (the engine comes in as `TripSettingsIO`), checked in tests/trip-props.check.ts.
// The Notebook's header and the Trip sheet write through these same properties (lib/property-defs.ts `writeById`).
// Not to be confused with lib/trip-prop.ts: the one Trip a shot, a drawing or a photo belongs to.
import type { Prop, Subject, TeamPerson, Value } from './properties';

/** The engine calls the trip and member settings write through (lib/engine.ts), and the Survey's follow. */
export interface TripSettingsIO {
  setTripField(trip: string, field: 'name' | 'date' | 'instruments', text: string): string;
  setDeclination(trip: string, degrees: number): string;
  tripTeam(trip: string): TeamPerson[];
  addCaver(trip: string, caver: string): string;
  addMember(trip: string, name: string): string;
  removeMember(trip: string, caver: string): string;
  setRole(trip: string, caver: string, role: string): string;
  setPrefix(trip: string, prefix: string): string;
  setStart(trip: string, station: string): string;
  prefixClashes(trip: string, prefix: string): string[];
  nextPrefix(trip: string): string;
  /** The Survey on the open trip takes up a new prefix or start at once (lib/survey.svelte.ts `syncToTrip`). */
  follow(trip: string): void;
}

/** What a trip's settings read (lib/engine.ts `tripDetail`). */
export interface TripData {
  name: string;
  date: string;
  instruments: string;
  declination: number | null;
  /** `file`, `user`, `igrf` or ''. */
  source: string;
  unit: 'ft' | 'm';
  tape: 'slope' | 'horizontal';
  prefix: string;
  start: string | null;
  index: number;
  count: number;
  shots: number;
  splays: number;
  /** Metres. */
  length: number;
  bearings: number;
}

/** What a member's settings read: the person on one trip, and the caver across the cave. */
export interface MemberData {
  trip: string;
  caver: string;
  name: string;
  role: string;
  tripName: string;
  tripDate: string;
  /** Trips the caver was on in this cave. */
  trips: number;
  /** Every role the caver had on a trip. */
  roles: string[];
}

/** The five roles (crates/cave-team `ROLES`) and how they read. */
export const ROLE_LABELS: [string, string][] = [
  ['instruments', 'Instruments'],
  ['book', 'Book'],
  ['sketch', 'Sketch'],
  ['point', 'Point'],
  ['photographer', 'Photographer'],
];
/** A role as it reads: one of the five by its label, anything else as typed. */
export const roleLabel = (role: string): string => ROLE_LABELS.find(([k]) => k === role)?.[1] ?? role;

/** A member's pick id: trip and caver (a team only written on an older trip has no member records yet: decision 6). */
export const memberId = (trip: string, caver: string): string => `${trip}\t${caver}`;
/** A member pick id back into trip and caver, or null. */
export function parseMemberId(id: string): { trip: string; caver: string } | null {
  const [trip, caver, ...rest] = id.split('\t');
  return trip && caver && !rest.length ? { trip, caver } : null;
}

const SOURCE: Record<string, string> = { file: 'file', user: 'typed', igrf: 'IGRF' };
const degrees = (d: number): string => `${d > 0 ? '+' : d < 0 ? '−' : ''}${Math.round(Math.abs(d) * 100) / 100}°`;
const readOnly = (): string => 'error: this is read only';

/** A trip's settings, in the order they show. `length` writes metres in the View tab's unit; `stations` are the cave's ([id, label]). */
export function tripProps<S extends Subject>(io: TripSettingsIO, data: (s: S) => TripData, length: (m: number) => string, stations: () => [string, string][]): Prop<S>[] {
  const isTrip = (s: S) => s.type === 'trip';
  const followed = (s: S, r: string): string => {
    if (r === 'ok') io.follow(s.id);
    return r;
  };
  const info = (id: string, label: string, read: (d: TripData) => string, extra: Partial<Prop<S>> = {}): Prop<S> => ({ id, label, group: 'Info', control: 'info', applies: isTrip, read: (s) => read(data(s)), write: readOnly, ...extra });
  const bearings = (subs: S[]) => subs.reduce((n, s) => n + data(s).bearings, 0);
  return [
    { id: 'trip.name', label: 'Name', group: 'Name', control: 'text', one: true, applies: isTrip, read: (s) => data(s).name, write: (s, v) => io.setTripField(s.id, 'name', String(v ?? '')) },
    {
      id: 'trip.date',
      label: 'Date',
      group: 'Trip',
      control: 'date',
      applies: isTrip,
      read: (s) => data(s).date,
      write: (s, v) => io.setTripField(s.id, 'date', String(v ?? '')),
      hint: (subs) => {
        const none = subs.filter((s) => !data(s).date).length;
        if (!none) return null;
        return { text: `${subs.length === 1 ? 'No date' : `${none} of ${subs.length} have no date`}: the date sets the magnetic declination and goes into Compass, Walls and Survex exports.` };
      },
    },
    { id: 'trip.instruments', label: 'Instruments', group: 'Trip', control: 'text', applies: isTrip, read: (s) => data(s).instruments, write: (s, v) => io.setTripField(s.id, 'instruments', String(v ?? '')) },
    {
      id: 'trip.declination',
      label: 'Decl.',
      group: 'Trip',
      control: 'angle',
      applies: isTrip,
      read: (s) => data(s).declination,
      write: (s, v: Value) => (typeof v === 'number' && Number.isFinite(v) ? io.setDeclination(s.id, v) : 'error: a declination is degrees east (type 0 for none)'),
      warn: (subs) => `Changing it turns every bearing of ${subs.length === 1 ? 'this trip' : `these ${subs.length} trips`} (${bearings(subs)} shots). Undo turns them back.`,
      done: (subs, v) => {
        const d = Number(v);
        const moved = subs.filter((s) => data(s).declination !== d);
        const n = bearings(moved);
        if (!n) return '';
        if (moved.length === 1) return `Turned ${n} bearing${n === 1 ? '' : 's'} by ${degrees(d - (data(moved[0]).declination ?? 0))}. Undo turns them back.`;
        return `Turned ${n} bearings on ${moved.length} trips. Undo turns them back.`;
      },
    },
    {
      id: 'trip.team',
      label: 'Team',
      group: 'Team',
      control: 'team',
      applies: isTrip,
      read: (s) => io.tripTeam(s.id).map((m) => m.caver).sort().join(),
      write: () => 'error: add or take off people with the chips',
      team: {
        list: (s) => io.tripTeam(s.id),
        add: (s, who) => (who.caver ? io.addCaver(s.id, who.caver) : io.addMember(s.id, who.name ?? '')),
        remove: (s, caver) => io.removeMember(s.id, caver),
      },
    },
    {
      id: 'trip.prefix',
      label: 'Prefix',
      group: 'Start',
      control: 'text',
      one: true,
      applies: isTrip,
      read: (s) => data(s).prefix,
      write: (s, v) => followed(s, io.setPrefix(s.id, String(v ?? ''))),
      // warned, not refused: a team may carry on another's line (decision 16)
      hint: (subs) => {
        if (subs.length !== 1) return null;
        const s = subs[0];
        const p = data(s).prefix;
        const clash = p ? io.prefixClashes(s.id, p) : [];
        if (!clash.length) return null;
        const free = io.nextPrefix(s.id);
        return {
          text: `${clash.join(', ')} already ${clash.length === 1 ? 'uses' : 'use'} ${p}: both would name stations ${p}1, ${p}2, …`,
          fix: free ? { label: `Use ${free}`, run: () => followed(s, io.setPrefix(s.id, free)) } : undefined,
        };
      },
    },
    {
      id: 'trip.start',
      label: 'Start station',
      group: 'Start',
      control: 'select',
      one: true,
      options: () => [['', 'Not set'], ...stations()],
      applies: isTrip,
      read: (s) => data(s).start ?? '',
      write: (s, v) => followed(s, io.setStart(s.id, String(v ?? ''))),
    },
    info('trip.unit', 'Unit', (d) => (d.unit === 'ft' ? 'feet' : 'metres')),
    info('trip.tape', 'Tape', (d) => d.tape),
    info('trip.decl_source', 'Decl. from', (d) => SOURCE[d.source] ?? '—'),
    info('trip.order', 'Order', (d) => `${d.index + 1} of ${d.count}`, { one: true }),
    info('trip.shots', 'Shots', (d) => String(d.shots), { total: (subs) => `${subs.reduce((n, s) => n + data(s).shots, 0)} in all` }),
    info('trip.length', 'Length', (d) => length(d.length), { total: (subs) => `${length(subs.reduce((n, s) => n + data(s).length, 0))} in all` }),
  ];
}

/** A member's settings: Role (the five offered as you type; anything typed is kept, "photo" as photographer by the engine), read-only Caver, Trips and Other roles. */
export function memberProps<S extends Subject>(io: Pick<TripSettingsIO, 'setRole'>, data: (s: S) => MemberData): Prop<S>[] {
  const isMember = (s: S) => s.type === 'member';
  return [
    {
      id: 'member.role',
      label: 'Role',
      group: 'Team',
      control: 'text',
      options: () => ROLE_LABELS.map(([, l]): [string, string] => [l, l]),
      applies: isMember,
      read: (s) => roleLabel(data(s).role),
      write: (s, v) => io.setRole(data(s).trip, data(s).caver, String(v ?? '').trim()),
    },
    { id: 'member.caver', label: 'Caver', group: 'Info', control: 'info', one: true, applies: isMember, read: (s) => data(s).name, write: readOnly },
    { id: 'member.trips', label: 'Trips', group: 'Info', control: 'info', one: true, applies: isMember, read: (s) => `${data(s).trips} in this cave`, write: readOnly },
    {
      id: 'member.roles',
      label: 'Other roles',
      group: 'Info',
      control: 'info',
      one: true,
      applies: isMember,
      read: (s) => {
        const rest = data(s).roles.filter((r) => r !== data(s).role).map(roleLabel);
        return rest.length ? rest.join(', ') : '—';
      },
      write: readOnly,
    },
  ];
}
```

- [ ] **Step 3: Run the checks.**

```bash
cd apps/web && npm run test:tripprops && npx svelte-check && npm test
```

Expected: `trip props ok`; 0 errors; all pass.

- [ ] **Step 4: Commit**

```bash
git add apps/web/src/lib/trip-props.ts apps/web/tests/trip-props.check.ts apps/web/package.json
git commit -m "feat(web): a trip's and a trip member's settings as registry properties

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>"
```

---

### Task 6: A scan page's settings, Fit, and the Note of a page (lib/scan-props.ts)

**Goal:** Engine-free properties for a scan page (Complete and Hidden in one call for all, Trips as a tick per trip with words when one is taken off, read-only Placed, Matches, Drift), a placement's Fit (Rigid / Warp / Rubber, with the "fitted rigid" hint) and look (Clean paper, Strength, Opacity) for a placed scan or a page's placement, the rule that picks a page's placement, and a scan page's Note (trips and members have none).

**Files:**
- Create: `apps/web/src/lib/scan-props.ts`
- Create: `apps/web/tests/scan-props.check.ts`
- Modify: `apps/web/package.json` (`test:scanprops`, the `test` chain)
- Modify: `apps/web/src/lib/note-prop.ts` (`applies`; the scan branch of `read`/`write`)
- Modify: `apps/web/tests/properties.check.ts` (append before the final `if (bad)`)

**Acceptance Criteria:**
- [ ] `npm run test:scanprops` passes: the placement choice (open trip linked → it; one link → it; several and none open → none; not placed → none); Complete and Hidden write once for the pages that differ; Trips tri-state and tick / untick across two pages with words; Fit only with a placement that has matches, the warp hint; look on a page's placement and on a placed scan; Placed, Matches, Drift words; `scanWhat`.
- [ ] `npm run test:properties` passes with the Note cases: a scan page reads and writes its page's note; a trip and a member have no Note.
- [ ] `npx svelte-check` 0 errors; `npm test` passes.

**Verify:** `cd apps/web && npm run test:scanprops && npm run test:properties && npx svelte-check && npm test` → `scan props ok`, `properties ok`; 0 errors; all pass.

**Steps:**

- [ ] **Step 1: Write the failing tests.** Create `apps/web/tests/scan-props.check.ts`:

```ts
// A scan page's settings, a placement's Fit and look (lib/scan-props.ts, spec 2026-12-14-trips-scans-registry).
import { applyTick, commonProps, multiState, sharedValue, tickAll, writeAll, type Subject } from '../src/lib/properties.ts';
import { placementFor, scanFitProp, scanLookProps, scanPageProps, scanWhat, type Placement, type ScanPageData } from '../src/lib/scan-props.ts';

let bad = false;
const ok = (c: boolean, m: string) => {
  if (!c) {
    bad = true;
    console.error('FAIL:', m);
  }
};
type D = { page?: ScanPageData; place: Placement | null };
type S = Subject<D>;
const calls: string[] = [];
const look0 = { clean: false, strength: 0.5, opacity: 0.6 };
const io = {
  setComplete: (p: string[], on: boolean) => (calls.push(`complete ${p.join('+')}=${on}`), 'ok'),
  setHidden: (p: string[], on: boolean) => (calls.push(`hidden ${p.join('+')}=${on}`), 'ok'),
  link: (t: string, p: string) => (calls.push(`link ${t}:${p}`), 'ok'),
  unlink: (t: string, p: string) => (calls.push(`unlink ${t}:${p}`), 'ok'),
  setMode: (t: string, v: string, p: string, m: string) => (calls.push(`mode ${t}:${v}:${p}=${m}`), 'ok'),
  look: () => look0,
  setLook: (t: string, v: string, p: string, l: typeof look0) => (calls.push(`look ${t}:${v}:${p}=${l.clean},${l.strength},${l.opacity}`), 'ok'),
};
const links = [{ trip: 't1', path: 'a/p.jpg' }, { trip: 't2', path: 'a/p.jpg' }, { trip: 't1', path: 'a/q.jpg' }];
const yes = () => true;
ok(placementFor('a/p.jpg', links, 't2', 'map', yes)?.trip === 't2', 'the open trip, when the page is linked to it');
ok(placementFor('a/q.jpg', links, 't3', 'map', yes)?.trip === 't1', 'else its only linked trip');
ok(placementFor('a/p.jpg', links, 't3', 'map', yes) === null, 'several links and none open: none');
ok(placementFor('a/q.jpg', links, 't1', 'map', () => false) === null, 'not placed in that view: none');

const placed = (mode: Placement['mode'], matches = 4): Placement => ({ ref: { trip: 't1', view: 'map', path: 'a/p.jpg' }, look: look0, mode, matches });
const page = (path: string, o: Partial<ScanPageData> = {}): S => ({ type: 'scanpage', id: path, data: { page: { path, complete: false, hidden: false, trips: ['t1'], at: null, tripName: 'Lower Pitfall', drift: null, ...o }, place: o.at ?? null } });
const pageProps = scanPageProps<S>(io, (s) => s.data.page!, () => [['t1', 'Nov 29 · Lower Pitfall'], ['t2', 'Dec 6 · Upper series']], (m) => `${m.toFixed(1)} m`);
const p = (id: string) => pageProps.find((x) => x.id === id)!;
calls.length = 0;
writeAll([page('a/p.jpg', { complete: true }), page('a/q.jpg'), page('a/r.jpg')], p('scanpage.complete'), true);
writeAll([page('a/p.jpg'), page('a/q.jpg', { hidden: true })], p('scanpage.hidden'), true);
ok(calls.join('|') === 'complete a/q.jpg+a/r.jpg=true|hidden a/p.jpg=true', `one call each, only the pages that differ (got ${calls.join('|')})`);
const two = [page('a/p.jpg', { trips: ['t1', 't2'] }), page('a/q.jpg')];
const trips = p('scanpage.trips');
ok(multiState(two, trips, 't1').on === 2 && multiState(two, trips, 't2').on === 1, 'Trips: t1 on both, t2 on one (dashed, 1 of 2)');
calls.length = 0;
tickAll(two, trips, 't2', true);
ok(calls.join() === 'link t2:a/q.jpg', 'ticking links only the page that lacks it');
calls.length = 0;
const off = applyTick(two, trips, 't1', false);
ok(calls.join() === 'unlink t1:a/p.jpg,unlink t1:a/q.jpg' && off.said.startsWith('Took 2 pages off Nov 29 · Lower Pitfall'), `unticking unlinks each and says what went (got ${calls.join()} / ${off.said})`);

const fit = scanFitProp<S>(io, (s) => s.data.place);
const scanS = (pl: Placement | null): S => ({ type: 'scan', id: 'x', data: { place: pl } });
ok(!fit.applies(page('a/p.jpg')) && !fit.applies(scanS(placed(null))) && fit.applies(scanS(placed('rigid'))), 'Fit only with a placement that has matches');
ok(fit.options!().map(([, l]) => l).join() === 'Rigid,Warp,Rubber' && fit.look === 'segmented', 'Rigid / Warp / Rubber as buttons');
calls.length = 0;
fit.write(scanS(placed('rigid')), 'warp');
ok(calls.join() === 'mode t1:map:a/p.jpg=warp', 'Fit writes the placement');
ok(fit.hint!([scanS(placed('warp', 2))])?.text.includes('rigid') && fit.hint!([scanS(placed('warp', 3))]) === null, 'warp with fewer than three matches says it is fitted rigid');
const looks = scanLookProps<S>(io, (s) => s.data.place);
const opacity = looks.find((x) => x.id === 'scan.opacity')!;
ok(opacity.applies(page('a/p.jpg', { at: placed('rigid') })) && opacity.applies(scanS(placed(null))) && !opacity.applies(page('a/q.jpg')), 'the look applies to a page with a placement and to a placed scan');
calls.length = 0;
opacity.write(page('a/p.jpg', { at: placed('rigid') }), 0.8);
ok(calls.join() === 'look t1:map:a/p.jpg=false,0.5,0.8', 'a look change keeps the rest of the look');
ok(sharedValue([page('a/p.jpg', { at: placed('rigid') }), scanS({ ...placed(null), look: { ...look0, opacity: 0.3 } })], opacity).various, 'a page and a scan that differ read VARIOUS');
ok(p('scanpage.placed').read(page('a/p.jpg', { at: placed('rigid') })) === 'Map · Lower Pitfall' && p('scanpage.placed').read(page('a/q.jpg')) === 'Not placed', 'Placed in words');
ok(p('scanpage.matches').read(page('a/p.jpg', { at: placed('rigid', 4) })) === '4' && !p('scanpage.matches').applies(page('a/q.jpg')), 'Matches only when placed');
ok(p('scanpage.drift').read(page('a/p.jpg', { at: placed('rigid'), drift: 0.1 })) === '0.1 m', 'Drift in the unit');
ok(commonProps(two, pageProps).every((x) => !['scanpage.placed', 'scanpage.matches', 'scanpage.drift'].includes(x.id)), 'two pages: no Placed, Matches or Drift');
ok(scanWhat({ trip: 't', view: 'map', path: 'a/p3.jpg|#2' }) === 'p3.jpg (sketch 2) · under the Map', 'a placed scan named');

if (bad) process.exit(1);
console.log('scan props ok');
```

In `apps/web/package.json` add `"test:scanprops": "node --experimental-strip-types tests/scan-props.check.ts",` and append ` && npm run test:scanprops` to the `"test"` script.

Re-read `apps/web/tests/properties.check.ts`. Insert before the final `if (bad) process.exit(1);`:

```ts
// A scan page keeps its page's Note; a trip and a member have none (spec 2026-12-14-trips-scans-registry decisions 7, 27)
const pageN = (path: string): N => ({ type: 'scanpage', id: path, data: { scan: { path } } });
ok(real.read(pageN('a/p1.png')) === 'smudged', 'a scan page reads its own note');
calls.length = 0;
writeAll([pageN('a/p3.png')], real, 'seen');
ok(calls.join() === 'scanNote a/p3.png=seen', 'a scan page writes its own note');
ok(!real.applies({ type: 'trip', id: 't', data: {} }) && !real.applies({ type: 'member', id: 'm', data: {} }), 'a trip and a member have no Note');
```

Run: `cd apps/web && npm run test:scanprops; npm run test:properties`
Expected: the first fails to load (`scan-props.ts` does not exist); the second fails `a scan page reads its own note`.

- [ ] **Step 2: The scan props.** Create `apps/web/src/lib/scan-props.ts`:

```ts
// A scan page's settings and a placement's fit and look as registry properties (spec 2026-12-14-trips-scans-registry
// decisions 4 and 21 to 28): Complete and Hidden (one engine call for all the picked pages), Trips (which trips a page
// goes with: a tick per trip), read-only Placed, Matches and Drift (one page); Fit (Rigid / Warp / Rubber) and the look
// (Clean paper, Strength, Opacity) belong to a placement, a trip, view and page: a placed scan is one, a page resolves
// one (`placementFor`). Engine-free (the engine comes in as `ScanIO`), checked in tests/scan-props.check.ts.
import type { Prop, Subject } from './properties';
import type { ScanLook } from './engine';
import type { ScanRef } from './scan-ref';

export type FitMode = 'rigid' | 'warp' | 'rubber';

/** The engine calls the scan settings write through (lib/engine.ts; hiding through lib/scans.svelte.ts). */
export interface ScanIO {
  setComplete(paths: string[], complete: boolean): string;
  setHidden(paths: string[], hidden: boolean): string;
  link(trip: string, path: string): string;
  unlink(trip: string, path: string): string;
  setMode(trip: string, view: string, path: string, mode: FitMode): string;
  look(trip: string, view: string, path: string): ScanLook;
  setLook(trip: string, view: string, path: string, look: ScanLook): string;
}

/** A page placed in one view for one trip: how it is drawn there, and its fit when it has matches. */
export interface Placement {
  ref: ScanRef;
  look: ScanLook;
  /** null: no matches yet (nothing to fit). */
  mode: FitMode | null;
  matches: number;
}

/** What a scan page's settings read. */
export interface ScanPageData {
  /** The page (its piece mark stripped). */
  path: string;
  complete: boolean;
  hidden: boolean;
  /** The trips it is linked to. */
  trips: string[];
  /** The placement it resolves, or null (Not placed). */
  at: Placement | null;
  /** That placement's trip's name. */
  tripName: string;
  /** Metres the survey has bent under it since it was matched, or null. */
  drift: number | null;
}

/** The ONE placement a page's Fit and look act on (decision 22): the trip open in the Notebook when the page is linked
 * to it, else its only linked trip; in `view` (the Scans panel's); none when that is not placed there. */
export function placementFor(path: string, links: { trip: string; path: string }[], open: string, view: string, placed: (trip: string) => boolean): ScanRef | null {
  const trips = links.filter((l) => l.path === path).map((l) => l.trip);
  const trip = trips.includes(open) ? open : trips.length === 1 ? trips[0] : '';
  return trip && placed(trip) ? { trip, view, path } : null;
}

/** A view in words: `map` is the Map, `profile:<run>` a Profile, `section:<station>` a Cross Section. */
export const viewWords = (view: string): string => (view === 'map' ? 'Map' : view.startsWith('profile:') ? 'Profile' : view.startsWith('section:') ? 'Cross Section' : view);

/** A placed scan in words: `p3.jpg (sketch 2) · under the Map`. */
export function scanWhat(r: ScanRef): string {
  const name = r.path.replace(/\|#(\d+)$/, ' (sketch $1)').split('/').pop() ?? r.path;
  const where = r.view === 'map' ? 'under the Map' : r.view.startsWith('profile:') ? 'in a Profile' : 'in a Cross Section';
  return `${name} · ${where}`;
}

const FIT: [string, string][] = [
  ['rigid', 'Rigid'],
  ['warp', 'Warp'],
  ['rubber', 'Rubber'],
];
const percent = (v: number): string => `${Math.round(v * 100)}%`;

/** Fit: how a placement's matches are fitted (only one with matches: the engine writes nothing otherwise). */
export function scanFitProp<S extends Subject>(io: ScanIO, place: (s: S) => Placement | null): Prop<S> {
  return {
    id: 'scan.fit',
    label: 'Fit',
    group: 'Fit',
    control: 'select',
    look: 'segmented',
    options: () => FIT,
    applies: (s) => place(s)?.mode != null,
    read: (s) => place(s)?.mode ?? null,
    write: (s, v) => {
      const p = place(s);
      return p ? io.setMode(p.ref.trip, p.ref.view, p.ref.path, String(v) as FitMode) : 'error: this page is not placed';
    },
    hint: (subs) => (subs.some((s) => place(s)?.mode === 'warp' && place(s)!.matches < 3) ? { text: 'Warp needs three matches: it is fitted rigid until then.' } : null),
  };
}

/** Clean paper, Clean strength and Opacity of a placement (kept in the cave per trip, view and page). The look is read
 * from the engine at write time: several changes while the same things stay picked each build on the one before. */
export function scanLookProps<S extends Subject>(io: ScanIO, place: (s: S) => Placement | null): Prop<S>[] {
  const look = (id: string, label: string, control: 'toggle' | 'range', field: keyof ScanLook, extra: Partial<Prop<S>> = {}): Prop<S> => ({
    id,
    label,
    group: 'Scan',
    control,
    ...extra,
    applies: (s) => place(s) !== null,
    read: (s) => place(s)!.look[field],
    write: (s, v) => {
      const r = place(s)!.ref;
      const now = io.look(r.trip, r.view, r.path);
      return io.setLook(r.trip, r.view, r.path, { ...now, [field]: control === 'toggle' ? !!v : Number(v) });
    },
  });
  return [
    look('scan.clean', 'Clean paper', 'toggle', 'clean'),
    look('scan.strength', 'Clean strength', 'range', 'strength', { min: 0, max: 1, step: 0.05, format: percent }),
    look('scan.opacity', 'Opacity', 'range', 'opacity', { min: 0.05, max: 1, step: 0.05, format: percent }),
  ];
}

/** A scan page's own settings: Complete, Hidden, Trips; read-only Placed, Matches, Drift. `trips` are the cave's ([id, label]). */
export function scanPageProps<S extends Subject>(io: ScanIO, page: (s: S) => ScanPageData, trips: () => [string, string][], length: (m: number) => string): Prop<S>[] {
  const isPage = (s: S) => s.type === 'scanpage';
  const paths = (subs: S[]) => subs.map((s) => page(s).path);
  const readOnly = (): string => 'error: this is read only';
  const tripName = (id: string): string => trips().find(([t]) => t === id)?.[1] ?? 'that trip';
  return [
    { id: 'scanpage.complete', label: 'Complete', group: 'Page', control: 'toggle', applies: isPage, read: (s) => page(s).complete, write: (s, v) => io.setComplete([page(s).path], !!v), writeMany: (subs, v) => io.setComplete(paths(subs), !!v) },
    // a hidden page stays picked; nothing is deleted (the Hidden list shows it again)
    { id: 'scanpage.hidden', label: 'Hidden', group: 'Page', control: 'toggle', applies: isPage, read: (s) => page(s).hidden, write: (s, v) => io.setHidden([page(s).path], !!v), writeMany: (subs, v) => io.setHidden(paths(subs), !!v) },
    {
      id: 'scanpage.trips',
      label: 'Trips',
      group: 'Trip',
      control: 'multi',
      options: trips,
      applies: isPage,
      read: (s) => [...page(s).trips].sort().join(),
      write: () => 'error: tick the trips it goes with',
      has: (s, o) => page(s).trips.includes(o),
      // unlinking drops that trip's placements and outlines for the page in every view: no confirm, the words say it, Undo brings it back
      tick: (s, o, on) => (on ? io.link(o, page(s).path) : io.unlink(o, page(s).path)),
      done: (subs, v) => {
        const t = String(v);
        if (!t.startsWith('-')) return '';
        const off = subs.filter((s) => page(s).trips.includes(t.slice(1)));
        if (!off.length) return '';
        const one = off.length === 1;
        return `Took ${one ? (page(off[0]).path.split('/').pop() ?? '') : `${off.length} pages`} off ${tripName(t.slice(1))}: ${one ? 'its' : 'their'} matches and outlines for that trip went with ${one ? 'it' : 'them'}. Undo brings them back.`;
      },
    },
    {
      id: 'scanpage.placed',
      label: 'Placed',
      group: 'Info',
      control: 'info',
      one: true,
      applies: isPage,
      read: (s) => {
        const d = page(s);
        return d.at ? `${viewWords(d.at.ref.view)} · ${d.tripName}` : 'Not placed';
      },
      write: readOnly,
    },
    { id: 'scanpage.matches', label: 'Matches', group: 'Info', control: 'info', one: true, applies: (s) => isPage(s) && page(s).at !== null, read: (s) => String(page(s).at!.matches), write: readOnly },
    {
      id: 'scanpage.drift',
      label: 'Drift',
      group: 'Info',
      control: 'info',
      one: true,
      applies: (s) => isPage(s) && page(s).at !== null,
      read: (s) => {
        const d = page(s).drift;
        return d === null ? '—' : length(d);
      },
      write: readOnly,
    },
  ];
}
```

- [ ] **Step 3: A scan page's Note.** Re-read `apps/web/src/lib/note-prop.ts`. In the head comment replace `//  - a placed scan: the team's note on that page` with `//  - a placed scan or a scan page: the team's note on that page` and add a line `// A trip and a trip member have no Note (spec 2026-12-14-trips-scans-registry decision 7).` Replace

```ts
    applies: () => true,
```

with

```ts
    applies: (s) => s.type !== 'trip' && s.type !== 'member',
```

replace

```ts
      if (s.type === 'scan') return io.scanNote(scanPage(d.scan!.path));
```

with

```ts
      if (s.type === 'scan' || s.type === 'scanpage') return io.scanNote(scanPage(d.scan!.path));
```

and replace

```ts
      if (s.type === 'scan') return io.setScanNote(scanPage(d.scan!.path), text(v));
```

with

```ts
      if (s.type === 'scan' || s.type === 'scanpage') return io.setScanNote(scanPage(d.scan!.path), text(v));
```

- [ ] **Step 4: Run the checks.**

```bash
cd apps/web && npm run test:scanprops && npm run test:properties && npx svelte-check && npm test
```

Expected: `scan props ok`; `properties ok`; 0 errors; all pass.

- [ ] **Step 5: Commit**

```bash
git add apps/web/src/lib/scan-props.ts apps/web/tests/scan-props.check.ts apps/web/package.json apps/web/src/lib/note-prop.ts apps/web/tests/properties.check.ts
git commit -m "feat(web): a scan page's settings, a placement's Fit and look, and a page's Note

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>"
```

---

### Task 7: Wire trips, members and scan pages into property-defs

**Goal:** `loadSubjects` reads picked trips (`tripDetail`), members (`<trip>\t<caver>`) and scan pages (links, complete and hidden read once; the placement and its look per page), a placed scan carries its alignment; `PROPERTIES` holds the trip, member, scan page, Fit and look props wired to the engine; `propById`, `writeById` and `tickById` let a panel write through the same property as one undo step.

**Files:**
- Modify: `apps/web/src/lib/property-defs.ts`

**Acceptance Criteria:**
- [ ] `npx svelte-check` 0 errors; `npm test` passes (the engine-free checks did not change).
- [ ] In the dev build console on Pitfall Cave, `loadSubjects({ trips: [<first trip id>] })` gives one `trip` subject whose `sharedProps` include `trip.name`, `trip.date`, `trip.team`, `trip.prefix`, `trip.order`; a scan page linked to the open trip and aligned under the Map shares `scan.fit` and `scan.opacity`.

**Verify:** `cd apps/web && npx svelte-check && npm test` → 0 errors; all pass.

**Steps:**

- [ ] **Step 1: Imports.** Re-read `apps/web/src/lib/property-defs.ts` (piece 2 added its station, shot, line and trip imports). In the first `import { engine, SCAN_LOOK_DEFAULT, ... } from './engine';` line add `type ScanAlignment, ` before `type ScanLook`. Replace

```ts
import { commonProps, type Prop, type Subject, type Value } from './properties';
```

with

```ts
import { applyAll, applyTick, commonProps, type Prop, type Subject, type Value } from './properties';
import { memberProps, parseMemberId, tripProps, type MemberData, type TripData, type TripSettingsIO } from './trip-props';
import { placementFor, scanFitProp, scanLookProps, scanPageProps, type Placement, type ScanIO, type ScanPageData } from './scan-props';
import { align, isHidden, setHidden } from './scans.svelte';
import { syncToTrip } from './survey.svelte';
import type { TripDetail } from './notebook';
```

Change piece 2's `import { tripProp } from './trip-prop';` to `import { tripLabel, tripProp } from './trip-prop';`. Change `import { noteProp, type NoteData } from './note-prop';` to `import { noteProp, scanPage, type NoteData } from './note-prop';`. Add `import { formatLength } from './units';` unless piece 2 already added it.

- [ ] **Step 2: Subject types.** Replace

```ts
export type ScanSubject = Subject<{ ref: ScanRef; look: ScanLook }> & { type: 'scan' };
```

with

```ts
export type ScanSubject = Subject<{ ref: ScanRef; look: ScanLook; align: ScanAlignment | null }> & { type: 'scan' };
```

After `export type CaverSubject = ...;` add:

```ts
/** A trip (spec 2026-12-14-trips-scans-registry). */
export type TripSubject = Subject<TripData> & { type: 'trip' };
/** A person on a trip, by `<trip>\t<caver>` (lib/trip-props.ts `memberId`). */
export type MemberSubject = Subject<MemberData> & { type: 'member' };
/** A scanned page, by its path (its piece mark stripped). */
export type ScanPageSubject = Subject<ScanPageData> & { type: 'scanpage' };
```

and replace the `AnySubject` line with

```ts
export type AnySubject = StationSubject | ShotSubject | DrawnSubject | ScanSubject | PhotoSubject | VoiceSubject | MeasureSubject | CaverSubject | TripSubject | MemberSubject | ScanPageSubject;
```

- [ ] **Step 3: The engine doors as IO.** Replace the whole block from `const scanOf = (s: Subject) => (s.data as ScanSubject['data']).ref;` through the end of `export const SCAN_PROPERTIES: Prop[] = [ ... ];` with:

```ts
/** What a fit or look setting acts on: a placed scan, or the placement a scan page resolves (lib/scan-props.ts). */
const placeOf = (s: Subject): Placement | null => {
  if (s.type === 'scan') {
    const d = (s as ScanSubject).data;
    return { ref: d.ref, look: d.look, mode: d.align?.mode ?? null, matches: d.align?.anchors.length ?? 0 };
  }
  return s.type === 'scanpage' ? (s as ScanPageSubject).data.at : null;
};
const scanIO: ScanIO = {
  setComplete: (paths, on) => engine.scanSetComplete(paths, on),
  // through the scans list, so a page hidden or shown leaves or comes back to the tree at once
  setHidden: (paths, on) => {
    const m = setHidden(paths, on);
    return m ? `error: ${m}` : 'ok';
  },
  link: (trip, path) => engine.scanLink(trip, path),
  unlink: (trip, path) => engine.scanUnlink(trip, path),
  setMode: (trip, view, path, mode) => engine.scanSetMode(trip, view, path, mode),
  look: (trip, view, path) => engine.scanLook(trip, view, path) ?? SCAN_LOOK_DEFAULT,
  setLook: (trip, view, path, look) => engine.scanSetLook(trip, view, path, look),
};
/** The cave's trips as choices ([id, `date · name`]). */
const tripChoices = (): [string, string][] => tripDays().map((t) => [t.id, tripLabel(t)]);

/** The settings of a placed scan or a page's placement, per view: Clean paper, how much, and opacity. */
export const SCAN_PROPERTIES: Prop[] = scanLookProps(scanIO, placeOf);

const tripIO: TripSettingsIO = {
  setTripField: (trip, field, text) => engine.notebookSetTripField(trip, field, text),
  setDeclination: (trip, d) => engine.notebookSetDeclination(trip, d),
  tripTeam: (trip) => engine.tripTeam(trip).map((m) => ({ caver: m.caver, name: m.name, role: m.role, written: m.written })),
  addCaver: (trip, caver) => engine.tripAddCaver(trip, caver),
  addMember: (trip, name) => engine.tripAddMember(trip, name),
  removeMember: (trip, caver) => engine.tripRemoveMember(trip, caver),
  setRole: (trip, caver, role) => engine.tripSetRole(trip, caver, role),
  setPrefix: (trip, prefix) => engine.tripSetPrefix(trip, prefix),
  setStart: (trip, station) => engine.tripSetStart(trip, station),
  prefixClashes: (trip, prefix) => engine.tripPrefixClashes(trip, prefix),
  nextPrefix: (trip) => engine.tripNextPrefix(trip),
  // the Survey on the open trip takes up a new prefix or start at once (the Trip sheet's old `follow`)
  follow: (trip) => {
    if (cave.trip === trip) syncToTrip();
  },
};
const tripOfSubject = (s: Subject): TripData => s.data as TripData;
const memberOf = (s: Subject): MemberData => s.data as MemberData;
const pageOf = (s: Subject): ScanPageData => s.data as ScanPageData;
/** A trip's detail as its settings read it. */
const tripData = (d: TripDetail): TripData => ({ name: d.name, date: d.date, instruments: d.instruments, declination: d.declination, source: d.declination_source, unit: d.unit, tape: d.tape_mode, prefix: d.prefix, start: d.start, index: d.index, count: d.count, shots: d.shots, splays: d.splays, length: d.length, bearings: d.bearings });
```

- [ ] **Step 4: Into `PROPERTIES`.** Replace

```ts
  ...SCAN_PROPERTIES,
```

with

```ts
  scanFitProp(scanIO, placeOf),
  ...SCAN_PROPERTIES,
  ...scanPageProps(scanIO, pageOf, tripChoices, (m) => formatLength(m, cave.units, 2)),
  ...tripProps(tripIO, tripOfSubject, (m) => formatLength(m, cave.units, 1), stationChoices),
  ...memberProps(tripIO, memberOf),
```

In the `noteProp(` data function replace

```ts
      scan: s.type === 'scan' ? { path: (s as ScanSubject).data.ref.path } : undefined,
```

with

```ts
      scan: s.type === 'scan' ? { path: (s as ScanSubject).data.ref.path } : s.type === 'scanpage' ? { path: (s as ScanPageSubject).data.path } : undefined,
```

and update the comment above it to `// Note: every kind of object but a trip and a member has one (see note-prop.ts)`.

- [ ] **Step 5: `loadSubjects`.** Replace its signature and doc line

```ts
/** What a selection is made of: survey things picked (`stations`, `shots`: ids), drawn objects selected (ids), placed scans picked (scan pick ids). */
export function loadSubjects(sel: { stations: string[]; shots: string[]; drawn: string[]; scans?: string[]; photos?: string[]; voiceNotes?: string[]; measures?: string[]; cavers?: string[] }): AnySubject[] {
  const out: AnySubject[] = [];
  for (const id of sel.stations) {
```

with

```ts
/** What a selection is made of: survey things picked (`stations`, `shots`: ids), drawn objects selected (ids), placed
 * scans (scan pick ids), photos, voice notes, measurements, cavers, trips, members (`<trip>\t<caver>`) and scan pages (paths). */
export function loadSubjects(sel: { stations?: string[]; shots?: string[]; drawn?: string[]; scans?: string[]; photos?: string[]; voiceNotes?: string[]; measures?: string[]; cavers?: string[]; trips?: string[]; members?: string[]; scanPages?: string[] }): AnySubject[] {
  const out: AnySubject[] = [];
  for (const id of sel.stations ?? []) {
```

and change `for (const id of sel.shots) {` to `for (const id of sel.shots ?? []) {` and `for (const id of sel.drawn) {` to `for (const id of sel.drawn ?? []) {`. Replace

```ts
    if (ref) out.push({ type: 'scan', id, data: { ref, look: engine.scanLook(ref.trip, ref.view, ref.path) ?? SCAN_LOOK_DEFAULT } });
```

with

```ts
    if (ref) out.push({ type: 'scan', id, data: { ref, look: engine.scanLook(ref.trip, ref.view, ref.path) ?? SCAN_LOOK_DEFAULT, align: engine.scanAlignment(ref.trip, ref.view, ref.path) } });
```

Before the final `  return out;` of `loadSubjects` add:

```ts
  for (const id of sel.trips ?? []) {
    const d = engine.tripDetail(id);
    if (d) out.push({ type: 'trip', id, data: tripData(d) });
  }
  if (sel.members?.length) {
    const cavers = engine.caverList();
    const days = tripDays();
    for (const id of sel.members) {
      const m = parseMemberId(id);
      const on = m ? engine.tripTeam(m.trip).find((x) => x.caver === m.caver) : undefined;
      if (!m || !on) continue;
      const c = cavers.find((x) => x.id === m.caver);
      const t = days.find((x) => x.id === m.trip);
      out.push({ type: 'member', id, data: { trip: m.trip, caver: m.caver, name: on.name, role: on.role, tripName: t?.name ?? '', tripDate: t?.date ?? '', trips: c?.trips ?? 1, roles: c?.roles ?? [] } });
    }
  }
  if (sel.scanPages?.length) {
    const links = engine.scanLinks();
    const done = new Set(engine.scanCompleted());
    const days = tripDays();
    const view = align.view;
    for (const raw of sel.scanPages) {
      const path = scanPage(raw);
      const ref = placementFor(path, links, cave.trip, view, (t) => !!engine.scanAlignment(t, view, path) || !!engine.scanTrim(t, view, path));
      const al = ref ? engine.scanAlignment(ref.trip, ref.view, ref.path) : null;
      const at: Placement | null = ref ? { ref, look: engine.scanLook(ref.trip, ref.view, ref.path) ?? SCAN_LOOK_DEFAULT, mode: al?.mode ?? null, matches: al?.anchors.length ?? 0 } : null;
      out.push({
        type: 'scanpage',
        id: path,
        data: { path, complete: done.has(path), hidden: isHidden(path), trips: links.filter((l) => l.path === path).map((l) => l.trip), at, tripName: days.find((t) => t.id === ref?.trip)?.name ?? '', drift: al?.drift ?? null },
      });
    }
  }
```

- [ ] **Step 6: One code path for the panels.** After `export const sharedProps = ...` at the end of the file add:

```ts
/** A property by its id: a panel's own field writes through the same setting as the ribbon (one code path). */
export function propById(id: string): Prop {
  const p = PROPERTIES.find((x) => x.id === id);
  if (!p) throw new Error(`no property ${id}`);
  return p;
}

/** Writes `v` to `subjects` through property `id` as one undo step: the result and what it did in words. */
export const writeById = (id: string, subjects: AnySubject[], v: Value): { result: string; said: string } => engine.editGroup(() => applyAll(subjects, propById(id), v));

/** Ticks or unticks an option of a `multi` property (a page's Trips) on `subjects` as one undo step. */
export const tickById = (id: string, subjects: AnySubject[], option: string, on: boolean): { result: string; said: string } => engine.editGroup(() => applyTick(subjects, propById(id), option, on));
```

- [ ] **Step 7: Run the checks.**

```bash
cd apps/web && npx svelte-check && npm test
```

Expected: 0 errors; all pass. If `svelte-check` reports a circular-import problem (property-defs → scans.svelte or survey.svelte → … → property-defs), move the `setHidden`, `isHidden`, `align` and `syncToTrip` uses behind lazily read functions (`() => import(...)` is not needed: pass them in from the importer) and say so in the commit message. Then `npm run dev`, open Pitfall Cave, and in the console: `const d = await import('/src/lib/property-defs.ts'); const e = (await import('/src/lib/engine.ts')).engine; const t = e.notebookTrips()[0].id; d.sharedProps(d.loadSubjects({ trips: [t] })).map((p) => p.id)` → includes `trip.name`, `trip.date`, `trip.team`, `trip.prefix`, `trip.order`.

- [ ] **Step 8: Commit**

```bash
git add apps/web/src/lib/property-defs.ts
git commit -m "feat(web): trips, members, scan pages and a placement's fit wired into the registry

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>"
```

---

### Task 8: TeamField for one trip or several, through the trip's Team

**Goal:** The team chips show one trip as today or several picked trips at once (a caver on only some is dashed with "2 of 3" and a + that adds them to the rest; × takes them off every picked trip that has them; typing adds to all; a role that differs reads "various"), every change through the `trip.team` property as one undo step; a chip click picks that member (Shift/Ctrl adds) unless the field is a `popup` one (the Trip sheet and the phone), where it opens the role pop-up writing through `member.role`; in the ribbon (`compact`) the typing field opens from "+ Add".

**Files:**
- Modify (rewrite): `apps/web/src/components/TeamField.svelte`
- Modify: `apps/web/src/components/TripSheet.svelte` (its TeamField gets `popup`)
- Modify: `apps/web/src/panels/NotebookPanel.svelte` (the phone More sheet's TeamField gets `popup`)

**Acceptance Criteria:**
- [ ] `npx svelte-check` 0 errors; `npm test` passes.
- [ ] Its callers still compile with `trip={...}` (the one-trip shorthand); the `scope` prop is gone (no caller passes it: `grep -rn "TeamField" apps/web/src` shows none).

**Verify:** `cd apps/web && npx svelte-check && npm test && ! grep -rn "TeamField[^>]*scope=" src` → 0 errors; all pass; grep prints nothing.

**Steps:**

- [ ] **Step 1: Rewrite the component.** Re-read `apps/web/src/components/TeamField.svelte` (keep any change made since this plan was written that is not about the points below). Replace the whole file with:

```svelte
<script lang="ts">
  // A trip's team as chips: one trip (the Trip sheet, the Notebook's trip header) or several picked trips at once (the
  // ribbon and the phone strip, spec 2026-12-14-trips-scans-registry decision 13). With several, everyone on any of them
  // shows; one on only some is dashed with "2 of 3" and a + that adds them to the rest; × takes them off every picked
  // trip that has them; typing adds to all; a role that differs reads "various". Every change goes through the registry's
  // `trip.team` (lib/trip-props.ts), one undo step in the Notebook's history.
  // Typing suggests known cavers: this cave's first, the ones on recent trips first and not those already on every
  // picked trip, then cavers from the other caves on this device (lib/caver-index.ts), each with its cave's name in grey.
  // Tap picks one; the arrow keys choose one for Enter. Enter with none chosen adds a caver whose name is exactly what
  // was typed, else the typed text as a new caver (never a suggestion that only starts with it). Text typed and not yet
  // added is added when the sheet's Done is tapped (`flush`).
  // A chip click picks that member (Shift/Ctrl adds), so the ribbon shows their Role (decision 14); with `popup` (the
  // Trip sheet, the phone) it opens their role instead: Instruments, Book, Sketch, Point, Photographer, or another typed
  // in, written through the registry's `member.role`. `compact` (the ribbon) keeps the typing field behind "+ Add".
  // A trip whose team is only written (an older cave) shows grey chips; its first change makes them cavers.
  import { Plus, X } from '@lucide/svelte';
  import { cave, changed, setPicks, togglePick } from '../lib/cave.svelte';
  import { engine } from '../lib/engine';
  import { allCavers, enterChoice, nameKey, suggestCavers, type CaverSuggestion, type IndexedCave } from '../lib/caver-index';
  import { shelf } from '../lib/shelf.svelte';
  import { addToAll, removeFromAll, teamChips, type TeamChip } from '../lib/properties';
  import { loadSubjects, propById, writeById } from '../lib/property-defs';
  import { ROLE_LABELS, memberId, roleLabel } from '../lib/trip-props';

  let { trip = '', trips = [], popup = false, compact = false }: { trip?: string; trips?: string[]; popup?: boolean; compact?: boolean } = $props();

  const ids = $derived(trips.length ? trips : trip ? [trip] : []);
  const teamProp = propById('trip.team');
  /** The caver whose role panel is open ('' for none). */
  let editing = $state('');
  let typed = $state('');
  let focused = $state(false);
  /** The suggestion chosen with the arrow keys (-1: none; Enter then adds what was typed). */
  let active = $state(-1);
  let message = $state('');
  /** Compact: the typing field is open. */
  let adding = $state(false);
  let others = $state<IndexedCave[]>([]);
  allCavers()
    .then((c) => (others = c))
    .catch(() => {});

  const subjects = $derived.by(() => {
    void cave.version;
    try {
      return loadSubjects({ trips: ids });
    } catch {
      return [];
    }
  });
  const chips = $derived(teamChips(subjects, teamProp));
  const here = $derived.by(() => {
    void cave.version;
    try {
      return engine.caverList();
    } catch {
      return [];
    }
  });
  /** Not suggested: those already on every picked trip. */
  const onAll = $derived(new Set(chips.filter((c) => c.on === c.of).map((c) => nameKey(c.name))));
  const editingChip = $derived(chips.find((c) => c.caver === editing) ?? null);
  const rows = $derived.by<CaverSuggestion[]>(() => {
    if (!focused) return [];
    const list = suggestCavers(typed, here, others, onAll, shelf.currentId);
    const key = nameKey(typed);
    if (key && !onAll.has(key) && !list.some((s) => s.key === key)) list.push({ name: typed.trim(), key, from: '', isNew: true });
    return list;
  });

  function done(r: string) {
    const bad = r.startsWith('error');
    message = bad ? r.replace(/^error: /, '') : '';
    if (!bad) {
      typed = '';
      active = -1;
      changed();
    }
  }
  /** One change to every picked trip: one undo step. */
  const all = (fn: () => string) => done(engine.editGroup(fn));
  function add(name: string) {
    if (name.trim()) all(() => addToAll(subjects, teamProp, { name: name.trim() }));
  }
  /** A suggestion picked: one of this cave's cavers goes on by id; a name from another cave or a new one by name. */
  function pick(r: CaverSuggestion) {
    if (r.id) {
      const caver = r.id;
      all(() => addToAll(subjects, teamProp, { caver }));
    } else add(r.name);
  }
  function addTyped() {
    const c = enterChoice(typed, here, others, shelf.currentId);
    if (c) pick(c);
  }
  /** Adds text typed and not yet added (the trip sheet's Done calls it). False when that failed: the reason is shown. */
  export function flush(): boolean {
    if (!typed.trim()) return true;
    addTyped();
    return !message;
  }
  const remove = (caver: string) => all(() => removeFromAll(subjects, teamProp, caver));
  const addToRest = (caver: string) => all(() => addToAll(subjects, teamProp, { caver }));
  /** The members a chip stands for: that caver on every picked trip that has them. */
  const membersOf = (caver: string): string[] => subjects.filter((s) => teamProp.team!.list(s).some((m) => m.caver === caver)).map((s) => memberId(s.id, caver));
  function setRole(role: string) {
    if (!editingChip) return;
    done(writeById('member.role', loadSubjects({ members: membersOf(editingChip.caver) }), role.trim()).result);
  }
  function chipClick(e: MouseEvent, c: TeamChip) {
    if (popup) {
      editing = editing === c.caver ? '' : c.caver;
      return;
    }
    const m = membersOf(c.caver);
    if (e.shiftKey || e.metaKey || e.ctrlKey) for (const id of m) togglePick('member', id);
    else setPicks(m.map((id) => ({ kind: 'member' as const, id })));
  }
  function key(e: KeyboardEvent & { currentTarget: HTMLInputElement }) {
    if (e.key === 'ArrowDown' && rows.length) {
      e.preventDefault();
      active = active < 0 ? 0 : (active + 1) % rows.length;
    } else if (e.key === 'ArrowUp' && rows.length) {
      e.preventDefault();
      active = active < 0 ? rows.length - 1 : (active - 1 + rows.length) % rows.length;
    } else if (e.key === 'Enter') {
      e.preventDefault();
      if (active >= 0 && rows[active]) pick(rows[active]);
      else addTyped();
    } else if (e.key === 'Backspace' && !typed && chips.length && ids.length === 1) {
      remove(chips[chips.length - 1].caver);
    } else if (e.key === 'Escape') {
      typed = '';
      adding = false;
      e.currentTarget.blur();
    }
  }
</script>

<div class="team" class:compact>
  {#each chips as c (c.caver)}
    {@const part = c.on < c.of}
    <span class="chip" class:written={c.written} class:part class:open={editing === c.caver} title={part ? `On ${c.on} of ${c.of} picked trips` : c.written ? 'Written on the trip; becomes a caver of this cave when the team is changed' : popup ? 'Role on this trip' : 'Pick them to set their role (Shift adds)'}>
      <button class="who" onclick={(e) => chipClick(e, c)}>{c.name}{#if c.role === null}<span class="role"> · various</span>{:else if c.role}<span class="role"> · {roleLabel(c.role)}</span>{/if}{#if part}<span class="role"> {c.on} of {c.of}</span>{/if}</button>
      {#if part}<button class="x" aria-label="Put {c.name} on the other picked trips too" title="Add to the rest" onclick={() => addToRest(c.caver)}><Plus size={12} /></button>{/if}
      <button class="x" aria-label="Take {c.name} off {ids.length > 1 ? 'these trips' : 'this trip'}" onclick={() => remove(c.caver)}><X size={12} /></button>
    </span>
  {/each}
  {#if popup && editingChip}
    <div class="roles" role="group" aria-label="Role of {editingChip.name}">
      <b>{editingChip.name}</b>
      <div class="four">
        {#each ROLE_LABELS as [r, label] (r)}
          <button class:on={editingChip.role === r} aria-pressed={editingChip.role === r} onclick={() => setRole(editingChip.role === r ? '' : r)}>{label}</button>
        {/each}
      </div>
      <input value={editingChip.role === null || ROLE_LABELS.some(([r]) => r === editingChip.role) ? '' : editingChip.role} placeholder={editingChip.role === null ? 'various' : 'Other: rigging, survey lead…'} aria-label="Another role" onchange={(e) => setRole(e.currentTarget.value)} />
      <div class="end">
        <button
          onclick={() => {
            remove(editingChip.caver);
            editing = '';
          }}>Remove from {ids.length > 1 ? 'these trips' : 'trip'}</button
        >
        <button class="ok" onclick={() => (editing = '')}>Done</button>
      </div>
    </div>
  {/if}
  {#if !compact || adding}
    <input
      value={typed}
      oninput={(e) => {
        typed = e.currentTarget.value;
        active = -1;
      }}
      onfocus={() => (focused = true)}
      onblur={() => {
        focused = false;
        if (compact && !typed.trim()) adding = false;
      }}
      onkeydown={key}
      placeholder={chips.length ? (ids.length > 1 ? 'Add to all' : 'Add someone') : 'Who was on the trip?'}
      aria-label="Add a team member"
      autocomplete="off"
      autocapitalize="words"
    />
  {:else}
    <button class="add" onclick={() => (adding = true)}><Plus size={12} /> {ids.length > 1 ? 'Add to all' : 'Add'}</button>
  {/if}
  {#if rows.length}
    <ul class="list" role="listbox" aria-label="Known cavers">
      {#each rows as r, i (r.key + '|' + r.from)}
        {#if i === 0 && !r.from && !r.isNew}<li class="head" role="presentation">This cave</li>{/if}
        {#if r.from && (i === 0 || !rows[i - 1].from)}<li class="head" role="presentation">Other caves</li>{/if}
        <li
          role="option"
          aria-selected={i === active}
          class:on={i === active}
          onpointerdown={(e) => {
            e.preventDefault(); // keeps the field focused
            pick(r);
          }}
        >
          {r.isNew ? `Add “${r.name}” as a new caver` : r.name}{#if r.from}<span class="from">{r.from}</span>{:else if r.trips}<span class="from">{r.trips} {r.trips === 1 ? 'trip' : 'trips'}</span>{/if}
        </li>
      {/each}
    </ul>
  {/if}
  {#if message}<span class="msg" role="alert">{message}</span>{/if}
</div>
```

Keep the existing `<style>` block and add to it:

```css
  .chip.part { border-style: dashed; }
  .team.compact { flex-wrap: wrap; align-content: center; max-height: calc(var(--ribbon-body) - 2px); max-width: 360px; overflow: hidden; }
  .add { display: inline-flex; align-items: center; gap: 2px; font: inherit; font-size: 12px; padding: 1px 8px; border: 1px dashed var(--line); border-radius: 999px; background: none; color: var(--muted); cursor: pointer; }
```

(`setPicks` and `togglePick` take `PickKind`; `'member' as const` keeps the literal type.)

- [ ] **Step 2: The popup callers.** Re-read `apps/web/src/components/TripSheet.svelte` and replace `<TeamField bind:this={teamField} trip={page.trip} />` with `<TeamField bind:this={teamField} trip={page.trip} popup />`. Re-read `apps/web/src/panels/NotebookPanel.svelte` and, in the phone's More sheet only, replace `<TeamField bind:this={moreTeam} trip={page.trip} />` with `<TeamField bind:this={moreTeam} trip={page.trip} popup />` (the desktop header's `<TeamField trip={page.trip} />` stays: its chips pick members).

- [ ] **Step 3: Run the checks.**

```bash
cd apps/web && npx svelte-check && npm test && ! grep -rn "TeamField[^>]*scope=" src
```

Expected: 0 errors; all pass; grep prints nothing. In the dev build, the Trip sheet (Notebook > New trip) still adds and removes people and its chip opens the role panel; one undo in the Notebook takes back each change.

- [ ] **Step 4: Commit**

```bash
git add apps/web/src/components/TeamField.svelte apps/web/src/components/TripSheet.svelte apps/web/src/panels/NotebookPanel.svelte
git commit -m "feat(web): team chips for several trips at once, through the trip's Team setting; a chip picks the member

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>"
```

---

### Task 9: The ribbon group and the phone strip draw the new settings

**Goal:** `RegistryGroup` (desktop) and `CommonProps` (phone) draw `date`, `team` (TeamField over the picked trips), `multi` (a tick per option, dashed "1 of 2" where the picked things differ), a text with `options` (offered as you type), a read-only row's `total` for several, a `warn` (⚠ with its words), and the words a change leaves (`done`); a segmented setting whose choices share a first letter (Rigid / Rubber) shows words; trip and member edits list the Notebook's history, scan pages the Scans'.

**Files:**
- Modify: `apps/web/src/components/RegistryGroup.svelte`
- Modify: `apps/web/src/components/CommonProps.svelte`

**Acceptance Criteria:**
- [ ] `npx svelte-check` 0 errors; `npm test` passes.
- [ ] By hand in the dev build console (`cave.picks` cannot be set from the ribbon yet): `(await import('/src/lib/cave.svelte.ts')).setPick('trip', <first trip id>)` shows the Trip tab with Name, Trip (Date field, Instruments, Decl. with ⚠), Team (chips and "+ Add"), Start, Info.

**Verify:** `cd apps/web && npx svelte-check && npm test` → 0 errors; all pass.

**Steps:**

- [ ] **Step 1: The ribbon group.** Re-read `apps/web/src/components/RegistryGroup.svelte` (piece 2 made `write` return a boolean, added the refused-text path and the segmented words). In the script:

Add `import TeamField from './TeamField.svelte';` and change the `../lib/properties` import to also bring `applyAll, applyTick, multiState`.

After `let message = $state('');` add `/** What the last change did, in words ("Turned 46 bearings by +1.5°…"). */` and `let said = $state('');`, and in the pick-change `$effect` add `said = '';` beside `message = '';`.

Replace piece 2's `report` and `write`:

```ts
  function report(r: string) {
    message = r === 'ok' ? '' : r.replace(/^error: /, '');
    changed();
  }
```

with

```ts
  function report(r: string, words = '') {
    message = r === 'ok' ? '' : r.replace(/^error: /, '');
    said = r === 'ok' ? words : '';
    changed();
  }
```

and make `write` use `applyAll`:

```ts
  /** Writes `v` to every picked thing as one undo step; false when it was refused (the message says why). */
  function write(p: Prop, v: Value): boolean {
    const r = engine.editGroup(() => applyAll(subjects, p, v));
    report(r.result, r.said);
    return r.result === 'ok';
  }
  /** Ticks or unticks one option of a tick list on every picked thing, one undo step. */
  function tick(p: Prop, option: string, on: boolean) {
    const r = engine.editGroup(() => applyTick(subjects, p, option, on));
    report(r.result, r.said);
  }
  /** Team chips and tick lists are blocks of their own beside the two-row grid. */
  const blocks = $derived(list.filter((p) => p.control === 'team' || p.control === 'multi'));
```

In the `cells` loop, right after `for (const p of list) {`, add `if (p.control === 'team' || p.control === 'multi') continue;`.

In the template, replace the `info` branch

```svelte
            {:else if p.control === 'info'}
              <span class="num"><span>{p.label}</span><b>{sv.various ? 'VARIOUS' : String(sv.value ?? '—')}</b></span>
```

with

```svelte
            {:else if p.control === 'info'}
              <span class="num"><span>{p.label}</span><b>{subjects.length > 1 && p.total ? p.total(subjects) : sv.various ? 'VARIOUS' : String(sv.value ?? '—')}</b></span>
            {:else if p.control === 'date'}
              <label class="num"><span>{p.label}</span><input class="date" type="date" value={sv.various ? '' : String(sv.value ?? '')} title={sv.various ? 'VARIOUS: the picked things differ' : p.label} aria-label={p.label} onchange={(e) => write(p, e.currentTarget.value)} />{#if sv.various}<i class="none">VARIOUS</i>{/if}</label>
```

In the text branch (piece 2's, with the refused-text `onchange`), add to the `<input class="txt" ...>` the attribute `list={p.options ? `opts-${p.id}` : undefined}` and right after the input (inside the `<label>`) add `{#if p.options}<datalist id={`opts-${p.id}`}>{#each p.options() as [v, l] (v)}<option value={l}></option>{/each}</datalist>{/if}`.

In piece 2's segmented branch, replace its `{@const opts = p.options?.() ?? []}` with

```svelte
              {@const opts = p.options?.() ?? []}
              <!-- words when there are two choices, or when letters would not tell them apart (Rigid / Rubber) -->
              {@const words = opts.length <= 2 || new Set(opts.map(([, l]) => l[0])).size < opts.length}
```

and in that branch replace each `opts.length <= 2` with `words`.

At the end of each cell, just before its closing `</span>` (after the `{/if}` that closes the `'letters' in cell` chain), add:

```svelte
          {#if 'p' in cell && cell.p.warn}{@const w = cell.p.warn(subjects)}<span class="warn" title={w} aria-label={w}>⚠</span>{/if}
```

After the `{#each bigs as p (p.id)} ... {/each}` block add:

```svelte
  {#each blocks as p (p.id)}
    {#if p.control === 'team'}
      <div class="block"><TeamField trips={subjects.map((s) => s.id)} compact /></div>
    {:else}
      <div class="block multi" role="group" aria-label={p.label}>
        <span class="lb">{p.label}</span>
        <div class="ticks">
          {#each p.options?.() ?? [] as [v, label] (v)}
            {@const st = multiState(subjects, p, v)}
            {@const part = st.on > 0 && st.on < st.of}
            <label class="chk" class:part title={part ? `${label}: ${st.on} of ${st.of}` : label}><input type="checkbox" checked={st.on === st.of} indeterminate={part} onchange={(e) => tick(p, v, e.currentTarget.checked)} />{label}{#if part}<i class="none">&nbsp;{st.on} of {st.of}</i>{/if}</label>
          {/each}
        </div>
      </div>
    {/if}
  {/each}
```

and after `{#if message}<span class="msg" role="alert">{message}</span>{/if}` add `{#if said}<span class="said" role="status">{said}</span>{/if}`. In `<style>` add:

```css
  .block { display: flex; align-items: center; height: 100%; }
  .multi { gap: 6px; }
  .ticks { display: grid; grid-template-rows: repeat(2, auto); grid-auto-flow: column; gap: 2px 10px; }
  .chk.part { outline: 1px dashed var(--accent); outline-offset: 1px; border-radius: 4px; }
  .warn { color: var(--warn); cursor: help; }
  .said { color: var(--muted); font-size: 11px; max-width: 200px; white-space: normal; }
  .num input.date { width: 9.5em; text-align: left; }
```

(Add `.lb { color: var(--muted); }` only if piece 2 did not.)

- [ ] **Step 2: The phone strip.** Re-read `apps/web/src/components/CommonProps.svelte` (piece 2 made `write` return a boolean and the error line `.err`). Add `import TeamField from './TeamField.svelte';` and bring `applyAll, applyTick, multiState` from `../lib/properties`. After `let message = $state('');` add `let said = $state('');` and in the pick-change `$effect` (the one that resets `opened`) also reset `said = ''`. Make `write` use `applyAll` (as in Step 1: `const r = engine.editGroup(() => applyAll(subjects, p, v)); message = ...r.result...; said = r.result === 'ok' ? r.said : '';`, then `changed(); onwrite?.(scopes); return r.result === 'ok';`) and add:

```ts
  function tick(p: Prop, option: string, on: boolean) {
    const r = engine.editGroup(() => applyTick(subjects, p, option, on));
    message = r.result === 'ok' ? '' : r.result.replace(/^error: /, '');
    said = r.result === 'ok' ? r.said : '';
    changed();
    onwrite?.(scopes);
  }
```

In the `scopes` derived, replace

```ts
    const names: Record<string, string> = { stations: 'the survey', map: 'the map', profile: 'the profile', section: 'the cross section', scans: 'the scans', cavers: 'the Cavers list', photos: 'Photos', notes: 'Notes' };
    const seen = new Set<string>();
    const own: Record<string, string> = { scan: 'scans', caver: 'cavers', photo: 'photos', voice: 'notes', measure: 'photos' };
```

with

```ts
    const names: Record<string, string> = { stations: 'the survey', map: 'the map', profile: 'the profile', section: 'the cross section', scans: 'the scans', cavers: 'the Cavers list', photos: 'Photos', notes: 'Notes', notebook: 'the notebook' };
    const seen = new Set<string>();
    const own: Record<string, string> = { scan: 'scans', scanpage: 'scans', caver: 'cavers', photo: 'photos', voice: 'notes', measure: 'photos', trip: 'notebook', member: 'notebook' };
```

In the items loop, replace the `info` branch

```svelte
              {:else if p.control === 'info'}
                <span class="num"><span>{p.label}</span><b>{sv.various ? 'VARIOUS' : String(sv.value ?? '—')}</b></span>
```

with

```svelte
              {:else if p.control === 'info'}
                <span class="num"><span>{p.label}</span><b>{subjects.length > 1 && p.total ? p.total(subjects) : sv.various ? 'VARIOUS' : String(sv.value ?? '—')}</b></span>
              {:else if p.control === 'date'}
                <label class="txt"><span>{p.label}</span><input type="date" value={sv.various ? '' : String(sv.value ?? '')} aria-label={p.label} onchange={(e) => write(p, e.currentTarget.value)} />{#if sv.various}<i class="none">VARIOUS</i>{/if}</label>
              {:else if p.control === 'team'}
                <div class="txt"><span>{p.label}</span><TeamField trips={subjects.map((s) => s.id)} popup /></div>
              {:else if p.control === 'multi'}
                <div class="ticks" role="group" aria-label={p.label}>
                  {#each p.options?.() ?? [] as [v, label] (v)}
                    {@const st = multiState(subjects, p, v)}
                    {@const part = st.on > 0 && st.on < st.of}
                    <label class="chk" class:part><input type="checkbox" checked={st.on === st.of} indeterminate={part} onchange={(e) => tick(p, v, e.currentTarget.checked)} />{label}{#if part}<i class="none">&nbsp;{st.on} of {st.of}</i>{/if}</label>
                  {/each}
                </div>
```

In piece 2's `text` branch add to the input `list={p.options ? `copts-${p.id}` : undefined}` and after it `{#if p.options}<datalist id={`copts-${p.id}`}>{#each p.options() as [v, l] (v)}<option value={l}></option>{/each}</datalist>{/if}`. After the closing `{/if}` of the per-item chain (inside `{#each g.props as p (p.id)}`), add:

```svelte
              {#if p.warn}<div class="warnline">⚠ {p.warn(subjects)}</div>{/if}
```

After `{#if message}<div class="err" role="alert">{message}</div>{/if}` (piece 2's line) add `{#if said}<div class="hint" role="status">{said}</div>{/if}`. In `<style>` add:

```css
  .ticks { display: flex; flex-direction: column; gap: 4px; width: 100%; }
  .chk.part { outline: 1px dashed var(--accent); outline-offset: 2px; border-radius: 4px; }
  .warnline { flex-basis: 100%; color: var(--warn); font-size: 12px; }
```

- [ ] **Step 3: Run the checks.**

```bash
cd apps/web && npx svelte-check && npm test
```

Expected: 0 errors; all pass. Then `npm run dev`, open Pitfall Cave, and in the console run `(await import('/src/lib/cave.svelte.ts')).setPick('trip', (await import('/src/lib/engine.ts')).engine.notebookTrips()[0].id)`: the ribbon shows the tab with Name, Trip (Date, Instruments, Decl. ⚠), Team (chips, "+ Add"), Start, Info; the ribbon's height does not change. (Its title and What group are named in Task 10.)

- [ ] **Step 4: Commit**

```bash
git add apps/web/src/components/RegistryGroup.svelte apps/web/src/components/CommonProps.svelte
git commit -m "feat(web): the ribbon and the phone strip draw dates, teams, tick lists, totals and warnings

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>"
```

---

### Task 10: The picked-things tab for trips, members, scan pages and placed scans

**Goal:** A picked trip, member, scan page or placed scan (one or several of a kind) gets the registry tab: a title and What group that name it, its registry groups, and Actions (Trip: Open page, Scans, Delete trip, the Notebook's Undo; Member: Cavers, Take off trip, the Notebook's Undo; Scan page: Align under map and Trim to outline for one linked page, the Scans' Undo; placed scan: the Scans' Undo; each ends with Done); `ScanTab` and `RibbonProps` go.

**Files:**
- Modify: `apps/web/src/lib/ribbon-groups.ts` (`PickFacts`, `ActionId`, `tabTitle`, `whatName`, `actionsFor`)
- Modify: `apps/web/src/lib/pick-facts.ts`
- Modify: `apps/web/tests/ribbon-groups.check.ts`
- Create: `apps/web/src/lib/trip-actions.ts`, `apps/web/src/lib/caver-focus.svelte.ts`
- Modify: `apps/web/src/panels/CaversPanel.svelte` (follows `caverFocus`)
- Modify: `apps/web/src/components/PickWhat.svelte`, `apps/web/src/components/PickActions.svelte`, `apps/web/src/components/Ribbon.svelte`
- Modify: `apps/web/src/lib/inspectors.ts` (the `scan` entry goes)
- Delete: `apps/web/src/components/ScanTab.svelte`, `apps/web/src/components/RibbonProps.svelte`

**Acceptance Criteria:**
- [ ] `npm run test:ribbongroups` passes with the new titles, What names and actions (and every old case unchanged).
- [ ] `grep -rn "ScanTab\|RibbonProps" apps/web/src` finds nothing; `npx svelte-check` 0 errors; `npm test` passes.

**Verify:** `cd apps/web && npm run test:ribbongroups && npx svelte-check && npm test && ! grep -rn "ScanTab\|RibbonProps" src` → `ribbon groups: ok`; 0 errors; all pass; grep prints nothing.

**Steps:**

- [ ] **Step 1: Write the failing tests.** Re-read `apps/web/tests/ribbon-groups.check.ts`. Replace

```ts
const none: PickFacts = { stations: 0, legs: 0, splays: 0, drawn: [], photos: 0, clips: 0, voices: 0, others: 0 };
```

with

```ts
const none: PickFacts = { stations: 0, legs: 0, splays: 0, drawn: [], photos: 0, clips: 0, voices: 0, trips: 0, members: 0, pages: 0, scans: 0, pageLinked: false, others: 0 };
```

and before the line `// a switch drawn as a button` add:

```ts
// trips, members, scan pages and placed scans (spec 2026-12-14-trips-scans-registry)
ok(tabTitle({ ...none, trips: 1 }) === 'Trip' && tabTitle({ ...none, trips: 3 }) === 'Trips (3)', 'trip titles');
ok(tabTitle({ ...none, members: 1 }) === 'Team member' && tabTitle({ ...none, pages: 2 }) === 'Scan pages (2)' && tabTitle({ ...none, scans: 1 }) === 'Scan', 'member, page and scan titles');
ok(whatName({ ...none, trips: 1 }) === 'Trip' && whatName({ ...none, trips: 3 }) === 'Trips' && whatName({ ...none, members: 1 }) === 'Member' && whatName({ ...none, pages: 2 }) === 'Pages', 'What names');
ok(ids({ ...none, trips: 1 }) === 'open-page,trip-scans,delete-trip,undo-notebook,done', 'one trip: Open page, Scans, Delete trip, Undo, Done');
ok(ids({ ...none, trips: 3 }) === 'trip-scans,undo-notebook,done', 'three trips: Scans, Undo, Done');
ok(ids({ ...none, members: 1 }) === 'cavers,take-off,undo-notebook,done' && ids({ ...none, members: 2 }) === 'take-off,undo-notebook,done', 'members: Cavers for one, Take off trip');
ok(ids({ ...none, pages: 2 }) === 'align,trim,undo-scans,done', 'pages: Align and Trim (greyed unless one linked page), Undo');
ok(ids({ ...none, scans: 2 }) === 'undo-scans,done' && ids({ ...none, stations: 1, scans: 1 }) === 'undo-stations,undo-scans,done', 'placed scans: the Scans undo');
```

Run: `cd apps/web && npm run test:ribbongroups`
Expected: FAIL `trip titles`.

- [ ] **Step 2: The facts and decisions.** Re-read `apps/web/src/lib/ribbon-groups.ts` (piece 2 added `otherLevel` and `'other-level'`). Replace

```ts
  voices: number;
  others: number;
}
```

with

```ts
  voices: number;
  /** Trips, trip members, scan pages and placed scans picked (each only among its own kind but scans). */
  trips: number;
  members: number;
  pages: number;
  scans: number;
  /** One scan page is picked and it is linked to a trip (Align under map and Trim to outline can open on it). */
  pageLinked: boolean;
  others: number;
}
```

In `ActionId` add `| 'open-page' | 'trip-scans' | 'delete-trip' | 'undo-notebook' | 'cavers' | 'take-off' | 'align' | 'trim' | 'undo-scans'` before `| 'done'`. Replace

```ts
const total = (f: PickFacts): number => f.stations + f.legs + f.splays + f.drawn.length + f.photos + f.clips + f.voices + f.others;
```

with

```ts
const total = (f: PickFacts): number => f.stations + f.legs + f.splays + f.drawn.length + f.photos + f.clips + f.voices + f.trips + f.members + f.pages + f.scans + f.others;
/** The kinds picked on their own, with what one and several are called in the title and the What group. */
const OWN: { key: 'trips' | 'members' | 'pages' | 'scans'; one: string; many: string; what: string; whats: string }[] = [
  { key: 'trips', one: 'Trip', many: 'Trips', what: 'Trip', whats: 'Trips' },
  { key: 'members', one: 'Team member', many: 'Team members', what: 'Member', whats: 'Members' },
  { key: 'pages', one: 'Scan page', many: 'Scan pages', what: 'Page', whats: 'Pages' },
  { key: 'scans', one: 'Scan', many: 'Scans', what: 'Scan', whats: 'Scans' },
];
/** The own kind that makes up the whole pick, if one does. */
const ownKind = (f: PickFacts) => OWN.find((k) => f[k.key] > 0 && f[k.key] === total(f));
```

In `tabTitle`, replace `    if (mediaName(f)) return mediaName(f);\n  }` with

```ts
    if (mediaName(f)) return mediaName(f);
    if (ownKind(f)) return ownKind(f)!.one;
  }
  if (n > 1 && ownKind(f)) return `${ownKind(f)!.many} (${n})`;
```

In `whatName`, replace

```ts
  if (total(f) !== 1) return 'Selection';
```

with

```ts
  const own = ownKind(f);
  if (own) return total(f) === 1 ? own.what : own.whats;
  if (total(f) !== 1) return 'Selection';
```

In `actionsFor`, replace the last line `  out.push('done');` with

```ts
  if (one && f.trips === 1) out.push('open-page');
  if (f.trips) out.push('trip-scans');
  if (one && f.trips === 1) out.push('delete-trip');
  if (one && f.members === 1) out.push('cavers');
  if (f.members) out.push('take-off');
  if (f.trips || f.members) out.push('undo-notebook');
  if (f.pages) out.push('align', 'trim');
  if (f.pages || f.scans) out.push('undo-scans');
  out.push('done');
```

Re-read `apps/web/src/lib/pick-facts.ts`. Replace `const f: PickFacts = { stations: 0, legs: 0, splays: 0, drawn: [], photos: 0, clips: 0, voices: 0, others: 0 };` with `const f: PickFacts = { stations: 0, legs: 0, splays: 0, drawn: [], photos: 0, clips: 0, voices: 0, trips: 0, members: 0, pages: 0, scans: 0, pageLinked: false, others: 0 };`, add `import type { ScanPageData } from './scan-props';`, and replace `    } else if (s.type === 'voice') f.voices += 1;` with

```ts
    } else if (s.type === 'voice') f.voices += 1;
    else if (s.type === 'trip') f.trips += 1;
    else if (s.type === 'member') f.members += 1;
    else if (s.type === 'scan') f.scans += 1;
    else if (s.type === 'scanpage') {
      f.pages += 1;
      f.pageLinked = subjects.length === 1 && (s.data as ScanPageData).trips.length > 0;
    }
```

Run: `cd apps/web && npm run test:ribbongroups` → `ribbon groups: ok`.

- [ ] **Step 3: Shared actions.** Create `apps/web/src/lib/trip-actions.ts`:

```ts
// What a trip's Delete does, from the Notebook's bin button and from a picked trip's Actions (spec
// 2026-12-14-trips-scans-registry decision 29): a confirm that says what goes, then one undo step in the Notebook.
import { cave, changed, clearPick } from './cave.svelte';
import { engine } from './engine';

/** Deletes `trip` with everything it owns after a confirm. `ok`, '' (not asked, or the person said no), or `error: ...`. */
export function deleteTripAsked(trip: string): string {
  const trips = engine.notebookTrips();
  const t = trips.find((x) => x.id === trip);
  if (!t || trips.length < 2) return '';
  const n = engine.notebookTripRemoval(t.id);
  if (!n) return '';
  const nouns = `${n.shots} shot${n.shots === 1 ? '' : 's'}, ${n.stations} station${n.stations === 1 ? '' : 's'} and ${n.drawn} drawn item${n.drawn === 1 ? '' : 's'}`;
  if (!window.confirm(`Delete “${t.name || 'Untitled trip'}”? This removes ${nouns}. Undo brings it back.`)) return '';
  const next = trips[t.index - 1]?.id ?? trips[t.index + 1]?.id ?? '';
  const r = engine.notebookRemoveTrip(t.id);
  if (r !== 'ok') return r;
  if (cave.trip === t.id) cave.trip = next;
  if (cave.picks.some((p) => p.kind === 'trip' && p.id === t.id)) clearPick();
  changed();
  return 'ok';
}
```

Create `apps/web/src/lib/caver-focus.svelte.ts`:

```ts
// A caver to show in the Cavers panel (a picked member's Cavers action): the panel picks them and scrolls to them, then
// clears it.
export const caverFocus = $state({ id: '' });
```

Re-read `apps/web/src/panels/CaversPanel.svelte`. Import `caverFocus` and add after the `picked` state's effects:

```ts
  // a member's Cavers action: pick that caver here and bring their row into view
  $effect(() => {
    const id = caverFocus.id;
    if (!id || !rows.some((r) => r.id === id)) return;
    untrack(() => {
      picked = [id];
      caverFocus.id = '';
      queueMicrotask(() => document.querySelector(`[data-caver="${CSS.escape(id)}"]`)?.scrollIntoView({ block: 'nearest' }));
    });
  });
```

and give each row `data-caver={r.id ?? ''}` (on the `<tr class:on=...>`). Import `untrack` from `svelte` if the file does not.

- [ ] **Step 4: What.** Re-read `apps/web/src/components/PickWhat.svelte`. Add imports:

```ts
  import type { TripData, MemberData } from '../lib/trip-props';
  import { scanWhat, viewWords, type ScanPageData } from '../lib/scan-props';
  import type { ScanSubject } from '../lib/property-defs';
```

Replace the `counts` derived and `what` with:

```ts
  const counts = $derived.by(() => {
    const n = { station: 0, shot: 0, drawn: 0, photo: 0, clip: 0, voice: 0, trip: 0, member: 0, page: 0, scan: 0, other: 0 };
    for (const s of subjects) {
      if (s.type === 'photo') n[(s.data as PhotoInfo).seconds !== null ? 'clip' : 'photo'] += 1;
      else if (s.type === 'scanpage') n.page += 1;
      else n[s.type === 'station' || s.type === 'shot' || s.type === 'drawn' || s.type === 'voice' || s.type === 'trip' || s.type === 'member' || s.type === 'scan' ? s.type : 'other'] += 1;
    }
    return n;
  });
  const plural = (n: number, w: string) => `${n} ${w}${n === 1 ? '' : 's'}`;
  const what = $derived(
    [counts.station && plural(counts.station, 'station'), counts.shot && plural(counts.shot, 'shot'), counts.drawn && `${counts.drawn} drawn`, counts.photo && plural(counts.photo, 'photo'), counts.clip && plural(counts.clip, 'clip'), counts.voice && plural(counts.voice, 'voice note'), counts.trip && plural(counts.trip, 'trip'), counts.member && plural(counts.member, 'member'), counts.page && plural(counts.page, 'page'), counts.scan && plural(counts.scan, 'scan'), counts.other && `${counts.other} other`].filter(Boolean).join(' · '),
  );
  /** Picked on their own: Shift-click adds (a trip, member or page is never mixed with other kinds). */
  const own = $derived(subjects.length > 0 && subjects.every((s) => s.type === 'trip' || s.type === 'member' || s.type === 'scanpage'));
```

Before `  {:else}` (the several-things branch) add:

```svelte
  {:else if one?.type === 'trip'}
    {@const d = one.data as TripData}
    <div class="row"><strong class="label">{d.name || 'Untitled trip'}</strong>{#if d.prefix}<span class="tag">{d.prefix}</span>{/if}</div>
    <div class="row muted">Trip {d.index + 1} of {d.count} · {d.shots} shots · {formatLength(d.length, cave.units, 1)}</div>
  {:else if one?.type === 'member'}
    {@const d = one.data as MemberData}
    <div class="row"><strong class="label">{d.name}</strong></div>
    <div class="row muted">on {d.tripName || 'Untitled trip'}{d.tripDate ? ` · ${d.tripDate}` : ''}</div>
  {:else if one?.type === 'scanpage'}
    {@const d = one.data as ScanPageData}
    <div class="row" title={d.path}><strong class="label">{d.path.slice(d.path.lastIndexOf('/') + 1)}</strong>{#if d.hidden}<span class="tag">hidden</span>{/if}</div>
    <div class="row muted">{d.at ? `${viewWords(d.at.ref.view)} · ${d.at.matches} matches` : 'Not placed'}</div>
  {:else if one?.type === 'scan'}
    <div class="row"><strong class="label">{scanWhat((one.data as ScanSubject['data']).ref)}</strong></div>
```

and in the several-things branch replace `<div class="row muted">Click adds · Shift-click removes · Esc clears</div>` with `<div class="row muted">{own ? 'Shift-click adds · Esc clears' : 'Click adds · Shift-click removes · Esc clears'}</div>`.

- [ ] **Step 5: Actions.** Re-read `apps/web/src/components/PickActions.svelte` (piece 2 added Other level). Add to the lucide import `BookOpen, ScanLine, Trash2, Users, UserMinus, Crosshair` and add imports:

```ts
  import { deleteTripAsked } from '../lib/trip-actions';
  import { caverFocus } from '../lib/caver-focus.svelte';
  import { align, select, trimming } from '../lib/scans.svelte';
  import type { MemberSubject, ScanPageSubject } from '../lib/property-defs';
```

(`cave`, `changed`, `clearPick` and `showPanel` are already imported there). After `const voiceId = ...` add:

```ts
  const tripIds = $derived(subjects.filter((s) => s.type === 'trip').map((s) => s.id));
  const members = $derived(subjects.filter((s): s is MemberSubject => s.type === 'member'));
  const page = $derived(subjects.find((s): s is ScanPageSubject => s.type === 'scanpage'));
  /** A trip's page or its scans, turned to that trip. */
  const openTrip = (trip: string, panel: 'notebook' | 'scans') => {
    cave.trip = trip;
    showPanel(panel);
  };
  function takeOff() {
    run(engine.editGroup(() => members.map((m) => engine.tripRemoveMember(m.data.trip, m.data.caver)).find((r) => r !== 'ok') ?? 'ok'));
    clearPick();
  }
  /** Align under map or Trim to outline on the picked page, in the Scans panel, for its trip. */
  function openPage(mode: 'align' | 'trim') {
    const d = page?.data;
    if (!d || !d.trips.length) return;
    cave.trip = d.at?.ref.trip ?? (d.trips.includes(cave.trip) ? cave.trip : d.trips[0]);
    showPanel('scans');
    select(d.path);
    align.on = mode === 'align';
    trimming.on = mode === 'trim';
    trimming.draft = [];
  }
```

Before `{#if !facts.drawn.length}<button class="tool" onclick={done}>` add:

```svelte
  {#if acts.has('open-page')}
    <button class="tool" title="Turn the Notebook to this trip's page" onclick={() => openTrip(tripIds[0], 'notebook')}><BookOpen size={22} strokeWidth={1.6} /><span>Open page</span></button>
  {/if}
  {#if acts.has('trip-scans')}
    <button class="tool" title="Show the trip's scanned pages" onclick={() => openTrip(tripIds[0], 'scans')}><ScanLine size={22} strokeWidth={1.6} /><span>Scans</span></button>
  {/if}
  {#if acts.has('delete-trip')}
    <button class="tool" title="Delete this trip, its shots and what is drawn on them (Undo brings it back)" onclick={() => run(deleteTripAsked(tripIds[0]))}><Trash2 size={22} strokeWidth={1.6} /><span>Delete trip</span></button>
  {/if}
  {#if acts.has('cavers')}
    <button class="tool" title="Show this caver in the Cavers panel: their name, note and merging" onclick={() => ((caverFocus.id = members[0].data.caver), showPanel('cavers'))}><Users size={22} strokeWidth={1.6} /><span>Cavers</span></button>
  {/if}
  {#if acts.has('take-off')}
    <button class="tool" title="Take them off the trip (the caver stays in the cave)" onclick={takeOff}><UserMinus size={22} strokeWidth={1.6} /><span>Take off trip</span></button>
  {/if}
  {#if acts.has('undo-notebook')}<div class="undo"><PanelUndo scope="notebook" label="in the notebook" /></div>{/if}
  {#if acts.has('align')}
    <button class="tool" disabled={!(facts.pages === 1 && facts.pageLinked)} title={facts.pages === 1 && facts.pageLinked ? 'Match spots on this page to stations, in the Scans panel' : 'One page linked to a trip'} onclick={() => openPage('align')}><Crosshair size={22} strokeWidth={1.6} /><span>Align under map</span></button>
  {/if}
  {#if acts.has('trim')}
    <button class="tool" disabled={!(facts.pages === 1 && facts.pageLinked)} title={facts.pages === 1 && facts.pageLinked ? 'Trace round the sketch, in the Scans panel' : 'One page linked to a trip'} onclick={() => openPage('trim')}><Scissors size={22} strokeWidth={1.6} /><span>Trim to outline</span></button>
  {/if}
  {#if acts.has('undo-scans')}<div class="undo"><PanelUndo scope="scans" label="in the scans" /></div>{/if}
```

(`run` gives '' for a confirm that was declined: no message.)

- [ ] **Step 6: The ribbon.** Re-read `apps/web/src/components/Ribbon.svelte`. Replace

```ts
  const BY_REGISTRY = new Set(['station', 'leg', 'splay', 'photo', 'voice']);
  const ownInspector = $derived(!lineIds.length && cave.picks.length > 0 && ((cave.picks.length === 1 && !BY_REGISTRY.has(cave.picks[0].kind)) || cave.picks.every((p) => p.kind === 'scan')));
```

with

```ts
  const BY_REGISTRY = new Set(['station', 'leg', 'splay', 'photo', 'voice', 'trip', 'member', 'scanpage', 'scan']);
  const ownInspector = $derived(!lineIds.length && cave.picks.length === 1 && !BY_REGISTRY.has(cave.picks[0].kind));
```

and replace

```ts
    return loadSubjects({ stations: of('station'), shots: of('leg', 'splay'), drawn: lineIds, scans: of('scan'), photos: of('photo'), voiceNotes: of('voice'), measures: of('measure') });
```

with

```ts
    return loadSubjects({ stations: of('station'), shots: of('leg', 'splay'), drawn: lineIds, scans: of('scan'), photos: of('photo'), voiceNotes: of('voice'), measures: of('measure'), trips: of('trip'), members: of('member'), scanPages: of('scanpage') });
```

Update the comment above (`One measurement, scan (or only scans), halo…` → `One measurement, halo, viewframe or section grid keeps its own tab; trips, members, scan pages and placed scans come from the registry (spec 2026-12-14-trips-scans-registry).`).

- [ ] **Step 7: Retire ScanTab.** Re-read `apps/web/src/lib/inspectors.ts`. Delete the line `import ScanTab from '../components/ScanTab.svelte';`, the comment `// a placed scan: its settings in that view come from the property registry` and the `scan: { title: 'Scan', ... component: ScanTab },` entry; change `InspectorKind` to also exclude `'scan'`; in the head comment replace `Stations, legs, splays, photos and voice notes have none` with `Stations, legs, splays, photos, voice notes, trips, members, scan pages and placed scans have none`. Then:

```bash
git rm apps/web/src/components/ScanTab.svelte apps/web/src/components/RibbonProps.svelte
```

- [ ] **Step 8: Run the checks.**

```bash
cd apps/web && npm run test:ribbongroups && npx svelte-check && npm test && ! grep -rn "ScanTab\|RibbonProps" src
```

Expected: `ribbon groups: ok`; 0 errors; all pass; grep prints nothing. In the dev build, click a scan under the Map: the tab is "Scan" with What ("p3.jpg · under the Map"), Note, Fit, Scan, Actions.

- [ ] **Step 9: Commit**

```bash
git add apps/web/src/lib/ribbon-groups.ts apps/web/src/lib/pick-facts.ts apps/web/tests/ribbon-groups.check.ts apps/web/src/lib/trip-actions.ts apps/web/src/lib/caver-focus.svelte.ts apps/web/src/panels/CaversPanel.svelte apps/web/src/components/PickWhat.svelte apps/web/src/components/PickActions.svelte apps/web/src/components/Ribbon.svelte apps/web/src/lib/inspectors.ts
git commit -m "feat(web): picked trips, members, scan pages and placed scans get the registry tab; ScanTab retires

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>"
```

---

### Task 11: The phone strip for a trip, and the Survey's trip name picks it

**Goal:** On the phone, tapping the trip name in the Survey header, or More › Edit trip, picks the open trip and slides up the settings strip on the Survey screen (the same registry rows; a team chip opens the role pop-up); the Sketch strip ignores trips and members; on the desktop the Survey panel's trip name is a button that picks the trip; New trip still opens the Trip sheet.

**Files:**
- Modify: `apps/web/src/components/PhoneObjectSettings.svelte` (`kinds`; titles; the new ids into `loadSubjects`)
- Modify: `apps/web/src/panels/SurveyPanel.svelte` (phone: trip button and the strip; desktop: the trip name picks)
- Modify: `apps/web/src/components/PhoneSurveyMore.svelte` (Edit trip picks)

**Acceptance Criteria:**
- [ ] `npx svelte-check` 0 errors; `npm test` passes.
- [ ] By hand at the `mobile` preset on Pitfall Cave: tapping the trip name on the Survey screen shows the strip titled "Trip" with Name, Trip, Team, Start and Info rows; More › Edit trip does the same; switching to Sketch does not show it.

**Verify:** `cd apps/web && npx svelte-check && npm test` → 0 errors; all pass.

**Steps:**

- [ ] **Step 1: The strip.** Re-read `apps/web/src/components/PhoneObjectSettings.svelte`. After its imports add:

```ts
  /** Which picked kinds this strip shows: the Survey screen's shows `trip` and `member`; the Sketch's (empty) everything else. */
  let { kinds = [] }: { kinds?: string[] } = $props();
  const SURVEY_KINDS = ['trip', 'member'];
  const shows = (k: string) => (kinds.length ? kinds.includes(k) : !SURVEY_KINDS.includes(k));
```

Replace the `mode` derived

```ts
  const mode = $derived(cave.tool ? '' : infos.length + picks.length === 0 ? '' : picks.length === 0 ? 'selection' : infos.length === 0 && picks.length === 1 ? 'pick' : 'multi');
```

with

```ts
  /** Lines show only on the Sketch's strip. */
  const lines = $derived(kinds.length ? [] : infos);
  const mode = $derived(cave.tool || picks.some((p) => !shows(p.kind)) ? '' : lines.length + picks.length === 0 ? '' : picks.length === 0 ? 'selection' : lines.length === 0 && picks.length === 1 ? 'pick' : 'multi');
```

In the `subjects` derived replace `loadSubjects({ stations: stationIds, shots: shotIds, drawn: ids, scans: scanIds, photos: photoIds, voiceNotes: voiceIds, measures: measureIds })` with

```ts
loadSubjects({ stations: stationIds, shots: shotIds, drawn: kinds.length ? [] : ids, scans: scanIds, photos: photoIds, voiceNotes: voiceIds, measures: measureIds, trips: picks.filter((p) => p.kind === 'trip').map((p) => p.id), members: picks.filter((p) => p.kind === 'member').map((p) => p.id), scanPages: picks.filter((p) => p.kind === 'scanpage').map((p) => p.id) })
```

Replace

```ts
  const REGISTRY_NAMES: Record<string, string> = { station: 'Station', leg: 'Survey leg', splay: 'Splay', photo: 'Photo', voice: 'Voice note' };
```

with

```ts
  const REGISTRY_NAMES: Record<string, string> = { station: 'Station', leg: 'Survey leg', splay: 'Splay', photo: 'Photo', voice: 'Voice note', trip: 'Trip', member: 'Team member', scanpage: 'Scan page', scan: 'Scan' };
```

(In the rest of the file, the variable `infos` used by `mode`, `subtitle`, `names` and the multi title stays as it is; only `mode` and `subjects` use `lines`/`kinds`.)

- [ ] **Step 2: The Survey screen.** Re-read `apps/web/src/panels/SurveyPanel.svelte`. Add `import PhoneObjectSettings from '../components/PhoneObjectSettings.svelte';` and bring `setPick` from `../lib/cave.svelte` and `phone` (already imported) into use. Add in the script:

```ts
  /** The trip name picks the open trip: its settings show in the ribbon (desktop) or the strip (phone). */
  function pickTrip() {
    if (!cave.trip) return;
    setPick('trip', cave.trip);
    phone.objectSettings = true;
  }
```

In the phone branch, in `<div class="ptop">`, after the `.pill` button add:

```svelte
    <button class="ptrip" onclick={pickTrip} disabled={!cave.trip} title="This trip's settings" aria-label="Trip {tripName}: its settings">{tripName}</button>
```

and just before the phone branch's closing `</div>` of `<div class="panel ps" ...>` add `<PhoneObjectSettings kinds={['trip', 'member']} />`. In the desktop branch replace

```svelte
    <span class="trip" title="The notebook page shots are written to (choose it in the Notebook)">{tripName}</span>
```

with

```svelte
    <button class="trip" onclick={pickTrip} disabled={!cave.trip} title="The notebook page shots are written to. Click for its settings">{tripName}</button>
```

In `<style>` add:

```css
  .ps { position: relative; }
  .ptop .ptrip { flex: 0 1 auto; min-width: 0; max-width: 32vw; min-height: var(--p-hit); overflow: hidden; text-overflow: ellipsis; white-space: nowrap; border: 0; background: none; color: var(--text); font: inherit; font-size: var(--p-font-small); text-decoration: underline dotted; }
  button.trip { border: 0; background: none; padding: 0; cursor: pointer; text-decoration: underline dotted; }
```

- [ ] **Step 3: More › Edit trip.** Re-read `apps/web/src/components/PhoneSurveyMore.svelte`. Replace

```svelte
    <button onclick={act(() => openTripSheet(cave.trip))} disabled={!cave.trip}><Pencil size={18} /> Edit trip</button>
```

with

```svelte
    <button onclick={act(() => (setPick('trip', cave.trip), (phone.objectSettings = true)))} disabled={!cave.trip}><Pencil size={18} /> Edit trip</button>
```

importing `setPick` from `../lib/cave.svelte` and `phone` from `../lib/phone.svelte` if they are not imported. (New trip keeps `openTripSheet`: its prefix advice.)

- [ ] **Step 4: Run the checks.**

```bash
cd apps/web && npx svelte-check && npm test
```

Expected: 0 errors; all pass. Then `npm run dev` at the `mobile` preset on Pitfall Cave: tap the trip name on Survey → the strip "Trip"; tap a team chip → the role panel; More › Edit trip → the same strip; open Sketch → no trip strip; Done hides it.

- [ ] **Step 5: Commit**

```bash
git add apps/web/src/components/PhoneObjectSettings.svelte apps/web/src/panels/SurveyPanel.svelte apps/web/src/components/PhoneSurveyMore.svelte
git commit -m "feat(web): the Survey's trip name picks the trip; its settings on the phone strip

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>"
```

---

### Task 12: The Notebook's trip chip and list, and its fields through the registry

**Goal:** On the desktop the Notebook's trip `<select>` is a chip that opens a trip list (click turns the page and picks the trip; Shift-click picks a run; Ctrl/⌘-click adds or drops one; "+ New trip" at the end); the Trip settings button picks the trip; the header's Name, Date, Instruments and Decl. (and the phone More sheet's) write through the registry properties, Decl. showing the "Turned … bearings" words; the bin button and Actions share one Delete trip; the Trip sheet's Name, Date, Prefix and Start write through the registry (the Survey follow now lives in the property).

**Files:**
- Modify: `apps/web/src/panels/NotebookPanel.svelte`
- Modify: `apps/web/src/components/TripSheet.svelte`

**Acceptance Criteria:**
- [ ] `npx svelte-check` 0 errors; `npm test` passes (`test:notebook` included).
- [ ] By hand on Pitfall Cave (desktop): the chip opens the list; a click turns the page and the ribbon shows the Trip tab; Shift-click on another picks the run ("Trips (3)"); Decl. typed in the header shows "Turned … bearings by …"; the Notebook's Undo takes it back.

**Verify:** `cd apps/web && npx svelte-check && npm test` → 0 errors; all pass.

**Steps:**

- [ ] **Step 1: The header writes through the registry.** Re-read `apps/web/src/panels/NotebookPanel.svelte`. Change the `cave.svelte` import to `import { cave, changed, setPick, setPicks, type PickKind } from '../lib/cave.svelte';` and add:

```ts
  import { loadSubjects, writeById } from '../lib/property-defs';
  import { listClick } from '../lib/pick-run';
  import { deleteTripAsked } from '../lib/trip-actions';
```

Replace

```ts
  const field = (f: 'name' | 'date' | 'team' | 'instruments', text: string) => page && run(engine.notebookSetTripField(page.trip, f, text));

  function declination(text: string) {
    if (!page) return;
    const v = parseFloat(text);
    if (!Number.isFinite(v)) {
      message = 'Declination is degrees, east positive.';
      redraw += 1;
      return;
    }
    run(engine.notebookSetDeclination(page.trip, v));
  }
```

with

```ts
  /** A header field: written through the trip's registry setting (one code path with the ribbon), its words shown after. */
  function through(id: string, v: string | number): boolean {
    if (!page) return false;
    const r = writeById(id, loadSubjects({ trips: [page.trip] }), v);
    const ok = run(r.result);
    if (ok && r.said) message = r.said;
    return ok;
  }
  const field = (f: 'name' | 'date' | 'instruments', text: string) => through(`trip.${f}`, text);

  function declination(text: string) {
    if (!page) return;
    const v = parseFloat(text);
    if (!Number.isFinite(v)) {
      message = 'Declination is degrees, east positive.';
      redraw += 1;
      return;
    }
    through('trip.declination', v);
  }
```

Replace the whole `deleteTrip` function with:

```ts
  /** Deletes the trip on screen with everything it owns, after a confirm that says what goes. One undo step. */
  function deleteTrip() {
    sheet = null;
    run(deleteTripAsked(cave.trip) || 'ok');
  }
```

- [ ] **Step 2: The trip chip and list.** Add to the script:

```ts
  /** The desktop trip list (the chip opens it). */
  let listOpen = $state(false);
  /** Where a Shift-click run starts: the last trip clicked. */
  let anchor = '';
  const pickedTrips = $derived(new Set(cave.picks.filter((p) => p.kind === 'trip').map((p) => p.id)));
  /** Click turns the page and picks the trip; Shift-click picks a run; Ctrl/⌘-click adds or drops one (spec decision 8). */
  function tripClick(e: MouseEvent, id: string) {
    const toggle = e.metaKey || e.ctrlKey;
    const next = listClick(cave.picks, 'trip', trips.map((t) => t.id), anchor || cave.trip, id, { shift: e.shiftKey, toggle });
    if (!e.shiftKey) anchor = id;
    if (!e.shiftKey && !toggle) {
      cave.trip = id;
      listOpen = false;
    }
    setPicks(next as { kind: PickKind; id: string }[]);
  }
```

In the desktop bar replace the whole `<select value={cave.trip} aria-label="Trip" onchange={...}> ... </select>` (the one with `NEW_TRIP`) with:

```svelte
    <div class="tripchip">
      <button class="chipbtn" aria-haspopup="listbox" aria-expanded={listOpen} title="Turn to another trip, or pick trips to change their settings together" onclick={() => (listOpen = !listOpen)}>{trips.find((t) => t.id === cave.trip) ? tripLabel(trips.find((t) => t.id === cave.trip)!) : 'No trip'} ▾</button>
      {#if listOpen}
        <div class="listveil" role="presentation" onclick={() => (listOpen = false)}></div>
        <div class="triplist" role="listbox" aria-label="Trips" aria-multiselectable="true" tabindex="-1" onkeydown={(e) => e.key === 'Escape' && (listOpen = false)}>
          {#each trips as t (t.id)}
            <button role="option" aria-selected={pickedTrips.has(t.id)} class:cur={t.id === cave.trip} class:picked={pickedTrips.has(t.id)} onclick={(e) => tripClick(e, t.id)}>{tripLabel(t)}</button>
          {/each}
          <hr />
          <button role="option" aria-selected="false" onclick={() => ((listOpen = false), newTrip())}>+ New trip</button>
          <p class="tip">Click turns the page and picks the trip · Shift-click picks several · Ctrl/⌘-click adds or drops one</p>
        </div>
      {/if}
    </div>
```

Delete the now unused `const NEW_TRIP = '__new_trip__';` line and its comment. Replace the Trip settings button

```svelte
    <button class="icon" title="Trip settings: name, date, team, starting station and station prefix" aria-label="Trip settings" disabled={!page} onclick={() => page && openTripSheet(page.trip)}><SlidersHorizontal size={15} /></button>
```

with

```svelte
    <button class="icon" title="Trip settings in the ribbon: name, date, team, starting station and station prefix" aria-label="Trip settings" disabled={!page} onclick={() => page && setPick('trip', page.trip)}><SlidersHorizontal size={15} /></button>
```

(`openTripSheet` stays imported for `newTrip`.) In `<style>` add:

```css
  .tripchip { position: relative; }
  .chipbtn { font: inherit; padding: 2px 10px; border: 1px solid var(--line); border-radius: 999px; background: var(--panel-2); color: var(--text); cursor: pointer; max-width: 22em; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .listveil { position: fixed; inset: 0; z-index: 40; }
  .triplist { position: absolute; z-index: 41; top: 100%; left: 0; margin-top: 2px; min-width: 260px; max-height: 60vh; overflow-y: auto; display: flex; flex-direction: column; padding: 4px; background: var(--panel); border: 1px solid var(--line); border-radius: 8px; box-shadow: 0 6px 18px rgba(0, 0, 0, 0.3); }
  .triplist button { text-align: left; font: inherit; padding: 4px 8px; border: 0; border-radius: 6px; background: none; color: var(--text); cursor: pointer; }
  .triplist button:hover { background: var(--panel-2); }
  .triplist button.cur { font-weight: 600; }
  .triplist button.picked { background: var(--accent-bg); color: var(--accent); }
  .triplist hr { width: 100%; border: 0; border-top: 1px solid var(--line); margin: 4px 0; }
  .triplist .tip { margin: 4px 8px 2px; font-size: 11px; color: var(--muted); }
```

- [ ] **Step 3: The Trip sheet writes through the registry.** Re-read `apps/web/src/components/TripSheet.svelte`. Remove `import { syncToTrip } from '../lib/survey.svelte';`, add `import { loadSubjects, writeById } from '../lib/property-defs';`, and replace

```ts
  const field = (f: 'name' | 'date', text: string) => page && run(engine.notebookSetTripField(page.trip, f, text));
  /** The Survey on the open trip takes up a new prefix or start at once (crates/cave-session `sync_to_trip`). */
  const follow = () => page && cave.trip === page.trip && syncToTrip();
  function setPrefix(text: string) {
    if (page && run(engine.tripSetPrefix(page.trip, text))) {
      prefix = text.trim().toUpperCase();
      follow();
    }
  }
  function setStart(id: string) {
    if (page && run(engine.tripSetStart(page.trip, id))) follow();
  }
```

with

```ts
  /** Each field writes through the trip's registry setting (one code path with the ribbon); a prefix or start change
   * on the open trip makes the Survey take it up at once (lib/property-defs.ts `follow`). */
  const through = (id: string, v: string): boolean => !!page && run(writeById(id, loadSubjects({ trips: [page.trip] }), v).result);
  const field = (f: 'name' | 'date', text: string) => through(`trip.${f}`, text);
  function setPrefix(text: string) {
    if (through('trip.prefix', text)) prefix = text.trim().toUpperCase();
  }
  const setStart = (id: string) => through('trip.start', id);
```

Update the file's head comment: replace `Every change is one undo step in the Notebook's history.` with `Every change is one undo step in the Notebook's history, written through the trip's registry settings (lib/trip-props.ts). Picking a trip (the Notebook's Trip settings, the phone's Edit trip) shows the same settings in the ribbon or the strip; this sheet stays for a new trip.`

- [ ] **Step 4: Run the checks.**

```bash
cd apps/web && npx svelte-check && npm test
```

Expected: 0 errors; all pass. Then by hand (desktop, Pitfall Cave): the chip lists the trips; a click turns the page and the ribbon shows Trip; Shift-click two below picks "Trips (3)"; typing `1.5` in Decl. shows "Turned … bearings by …"; the Notebook's Undo takes it back; Trip settings picks the trip; New trip opens the sheet, and its prefix and start still update the Survey's next station.

- [ ] **Step 5: Commit**

```bash
git add apps/web/src/panels/NotebookPanel.svelte apps/web/src/components/TripSheet.svelte
git commit -m "feat(web): the Notebook's trip chip and list pick trips; its fields and the Trip sheet write through the registry

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>"
```

---

### Task 13: Scan pages picked in the Scans list; the Cave Shelf's trip rows pick

**Goal:** A click on a page in the Scans list shows and picks it; Shift-click picks a run, Ctrl/⌘-click adds or drops one; Link / Unlink, the menus' Mark complete / incomplete (a page or every page in a folder), Hide in CaveCAD (a page, or every page in a folder) and Show again, and the Fit list in Align under map all write through the registry (`scanpage.trips`, `scanpage.complete`, `scanpage.hidden`, `scan.fit`); for the open cave, a click on a trip row in the Cave Shelf picks the trip (Shift / Ctrl as in the Notebook) and a button shows its settings.

**Files:**
- Modify: `apps/web/src/panels/ScansPanel.svelte`
- Modify: `apps/web/src/components/CaveShelf.svelte`

**Acceptance Criteria:**
- [ ] `npx svelte-check` 0 errors; `npm test` passes (`test:scantree` included).
- [ ] By hand: two pages Shift-picked show "Scan pages (2)" in the ribbon; Mark complete from the folder menu and from the ribbon's Complete are each one undo step in the Scans history; Unlink says what went and Undo brings it back.

**Verify:** `cd apps/web && npx svelte-check && npm test && ! grep -n "engine.scanSetComplete\|engine.scanLink\|engine.scanUnlink\|engine.scanSetMode" src/panels/ScansPanel.svelte` → 0 errors; all pass; grep prints nothing.

**Steps:**

- [ ] **Step 1: Pick pages.** Re-read `apps/web/src/panels/ScansPanel.svelte`. Change the `cave.svelte` import to include `setPicks` and `type PickKind`, and add:

```ts
  import { loadSubjects, tickById, writeById } from '../lib/property-defs';
  import { listClick } from '../lib/pick-run';
  import { scanRefId } from '../lib/scan-ref';
```

Add to the script, after the `const rows = $derived(...)` line (`fileOrder` reads it):

```ts
  /** Where a Shift-click run of pages starts. */
  let pageAnchor = '';
  const pickedPages = $derived(new Set(cave.picks.filter((p) => p.kind === 'scanpage').map((p) => p.id)));
  /** A page clicked: shown, and picked (Shift: the run in the list's order; Ctrl/⌘: added or dropped) (spec decision 21). */
  function pageClick(e: MouseEvent, path: string, order: string[]) {
    select(path);
    const toggle = e.metaKey || e.ctrlKey;
    const next = listClick(cave.picks, 'scanpage', order, pageAnchor || path, path, { shift: e.shiftKey, toggle });
    if (!e.shiftKey) pageAnchor = path;
    setPicks(next as { kind: PickKind; id: string }[]);
  }
  /** Writes through a scan page setting (one code path with the ribbon) and says what went wrong or what it did. */
  function through(r: { result: string; said: string }) {
    scans.message = r.result.startsWith('error') ? r.result.replace(/^error: /, '') : r.said;
    changed();
  }
  const fileOrder = $derived(rows.filter((r) => r.kind === 'file').map((r) => r.path));
```

On the "This trip's scans" buttons replace `onclick={() => select(p)}` with `class:picked={pickedPages.has(p)} onclick={(e) => pageClick(e, p, mine)}`; on the tree's file buttons replace `onclick={() => select(r.path)}` with `class:picked={pickedPages.has(r.path)} onclick={(e) => pageClick(e, r.path, fileOrder)}`. In `<style>` add `.file.picked { outline: 1px solid var(--accent); outline-offset: -1px; }`.

- [ ] **Step 2: The panel's controls through the registry.** Replace the body of `mark`

```ts
  function mark(r: TreeRow, complete: boolean) {
    const res = engine.scanSetComplete(targets(r), complete);
    scans.message = res.startsWith('error') ? res.replace(/^error: /, '') : '';
    menu = null;
    changed();
  }
```

with

```ts
  function mark(r: TreeRow, complete: boolean) {
    through(writeById('scanpage.complete', loadSubjects({ scanPages: targets(r) }), complete));
    menu = null;
  }
```

Replace

```ts
  const setMode = (mode: 'rigid' | 'warp' | 'rubber') => {
    engine.scanSetMode(cave.trip, align.view, here, mode);
    changed();
  };
```

with

```ts
  /** The Fit list in Align under map: the same Fit as the ribbon's, on this sketch's placement. */
  const setMode = (mode: 'rigid' | 'warp' | 'rubber') => through(writeById('scan.fit', loadSubjects({ scans: [scanRefId({ trip: cave.trip, view: align.view, path: here })] }), mode));
```

Replace the body of `toggleLink`

```ts
    const r = linkedHere ? engine.scanUnlink(cave.trip, scans.selected) : engine.scanLink(cave.trip, scans.selected);
    scans.message = r.startsWith('error') ? r.replace(/^error: /, '') : '';
    changed();
```

with

```ts
    through(tickById('scanpage.trips', loadSubjects({ scanPages: [scans.selected] }), cave.trip, !linkedHere));
```

Replace `hideInCave` and `showAgain`

```ts
  async function hideInCave(path: string) {
    menu = null;
    if (!window.confirm('Hide this page in CaveCAD? The file itself is not deleted.')) return;
    scans.message = await removePage(path);
    if (!scans.message) changed();
  }

  /** Brings a hidden page back into sight. */
  function showAgain(path: string) {
    scans.message = setHidden([path], false);
  }
```

with

```ts
  /** Takes pages out of sight in CaveCAD (a page, or every page in a folder). Nothing is deleted: the Hidden list shows them again. */
  function hideInCave(r: TreeRow) {
    menu = null;
    const paths = targets(r);
    if (!paths.length || !window.confirm(paths.length === 1 ? 'Hide this page in CaveCAD? The file itself is not deleted.' : `Hide the ${paths.length} pages in this folder in CaveCAD? The files themselves are not deleted.`)) return;
    through(writeById('scanpage.hidden', loadSubjects({ scanPages: paths }), true));
  }

  /** Brings a hidden page back into sight. */
  const showAgain = (path: string) => through(writeById('scanpage.hidden', loadSubjects({ scanPages: [path] }), false));
```

In the menu, change the file entry `onclick={() => menu && void hideInCave(menu.row.path)}` to `onclick={() => menu && hideInCave(menu.row as TreeRow)}`, and in the folder part of the menu, after `Mark all incomplete`, add:

```svelte
      {#if room.role !== 'watcher'}<button role="menuitem" title="Takes every page in this folder out of sight here. The files are not deleted, and the Hidden list shows them again." onclick={() => menu && hideInCave(menu.row as TreeRow)}>Hide all in CaveCAD…</button>{/if}
```

Remove `removePage` and `setHidden` from the imports if nothing else in the file uses them. Update the hint `Click a scan in a view for its settings` and its title to `Click a page (Shift / Ctrl for several), or a scan in a view, for its settings in the ribbon`.

- [ ] **Step 3: The Cave Shelf's trip rows.** Re-read `apps/web/src/components/CaveShelf.svelte`. Change its `cave.svelte` import to bring `setPicks` and `type PickKind`, and add `import { listClick } from '../lib/pick-run';`. Add to the script, after the `const record = $derived(...)` line (`openHere` reads it):

```ts
  /** The cave on the right is the one open now: its trip rows pick the trip (desktop; the phone picks from Survey). */
  const openHere = $derived(!!record && record.id === shelf.currentId && cave.hasCave && !phone.on);
  const pickedTrips = $derived(new Set(cave.picks.filter((p) => p.kind === 'trip').map((p) => p.id)));
  let tripAnchor = '';
  function shelfTripClick(e: MouseEvent, id: string, order: string[]) {
    if (!openHere) return;
    const toggle = e.metaKey || e.ctrlKey;
    const next = listClick(cave.picks, 'trip', order, tripAnchor || id, id, { shift: e.shiftKey, toggle });
    if (!e.shiftKey) tripAnchor = id;
    setPicks(next as { kind: PickKind; id: string }[]);
  }
```

Replace the trip row's opening tag

```svelte
                  <tr ondblclick={() => atTrip(t.index)} oncontextmenu={(e) => tripClick(e, t.index, t.name)} title="Double-click to open the cave at this trip">
```

with

```svelte
                  <tr class:picked={openHere && pickedTrips.has(t.id)} onclick={(e) => shelfTripClick(e, t.id, summary.trips.map((x) => x.id))} ondblclick={() => atTrip(t.index)} oncontextmenu={(e) => tripClick(e, t.index, t.name)} title={openHere ? 'Click picks the trip (Shift / Ctrl for several); double-click opens the cave at it' : 'Double-click to open the cave at this trip'}>
```

After the table's closing `</div>` (the `<div class="table">`), add:

```svelte
          {#if openHere && pickedTrips.size}
            <p class="picked-note">{pickedTrips.size} trip{pickedTrips.size === 1 ? '' : 's'} picked. <button onclick={() => (shelf.open = false)}>Show {pickedTrips.size === 1 ? 'its' : 'their'} settings</button></p>
          {/if}
```

and in `<style>` add `tr.picked td { background: var(--accent-bg); }` and `.picked-note { font-size: 12px; color: var(--muted); }`.

- [ ] **Step 4: Run the checks.**

```bash
cd apps/web && npx svelte-check && npm test && ! grep -n "engine.scanSetComplete\|engine.scanLink\|engine.scanUnlink\|engine.scanSetMode" src/panels/ScansPanel.svelte
```

Expected: 0 errors; all pass; grep prints nothing. By hand (desktop, Pitfall Cave with a few scans added): click a page → the ribbon shows "Scan page"; Shift-click another → "Scan pages (2)"; tick Complete in the ribbon → both marked, one Scans undo; untick a trip in Trips → the message says what went; Undo brings it back; the folder menu's Mark all complete and Hide all work; in the Cave Shelf, clicking a trip row of the open cave picks it and "Show its settings" closes the shelf onto the Trip tab.

- [ ] **Step 5: Commit**

```bash
git add apps/web/src/panels/ScansPanel.svelte apps/web/src/components/CaveShelf.svelte
git commit -m "feat(web): scan pages picked in the Scans list; its controls and the shelf's trip rows through the registry

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>"
```

---

### Task 14: Docs, full checks, and the walk-through

**Goal:** CLAUDE.md and the handbook say what is now true; every check passes; every case in the spec's "By hand" list is seen working on Pitfall Cave and Plumbline Pit at desktop and phone width.

**Files:**
- Modify: `CLAUDE.md` (the property-registry section)
- Modify: `apps/web/src/handbook/pages/notebook.md`, `apps/web/src/handbook/pages/scans.md`
- Modify: `docs/CODE-INDEX.md` (only if the index script changes it)

**Acceptance Criteria:**
- [ ] CLAUDE.md's registry section names the trip, member and scan page settings and their files (`trip-props.ts`, `scan-props.ts`, `pick-run.ts`), the new controls and `Prop` fields, `writeById`/`tickById`, and that `ScanTab` is gone.
- [ ] The handbook's Notebook and Scans pages describe picking trips, members and pages and their settings; `npm run test:handbook` passes.
- [ ] All checks in Step 4 pass; each walk-through item in Step 5 was seen working (or the failing case is written in the report).

**Verify:** `export PATH=/opt/homebrew/opt/rustup/bin:$PATH && cargo test && cargo clippy --all-targets -- -D warnings && python3 tools/make_code_index.py --check && (cd apps/web && npx svelte-check && npm test)` → all pass, 0 errors.

**Steps:**

- [ ] **Step 1: CLAUDE.md.** Re-read `CLAUDE.md` (pieces 1 and 2 extended the registry section). At the end of the section "Every setting of every object is in the property registry", after its last paragraph, add:

```markdown
Trips, trip members and scan pages (spec `docs/superpowers/specs/2026-12-14-trips-scans-registry-design.md`) are registry subjects `trip`, `member` (id `<trip>\t<caver>`) and `scanpage` (its path, piece mark stripped): a trip's Name, Date, Instruments, Decl., Team, Prefix, Start station and read-only Unit, Tape, Decl. from, Order, Shots, Length, and a member's Role (`lib/trip-props.ts`); a page's Complete, Hidden, Trips and read-only Placed, Matches, Drift, and a placement's Fit and look, shared with a placed scan (`lib/scan-props.ts`; `ScanTab` is gone). They are picked only among their own kind (`lib/pick-run.ts`): the Notebook's trip chip and list, the Survey's trip name, the Cave Shelf's trip rows, a team chip (a member), the Scans list. `Prop` can now say `writeMany` (one engine call for all), `total` (several read-only rows summed), `warn` (⚠), `done` (words after a change), `team` and `has`/`tick` (controls `team`, `multi`; also `date`). A panel's own field writes through the same property with `writeById` / `tickById` (`lib/property-defs.ts`): never call the engine setter beside the registry for a setting it holds. Trip and member edits go to the `notebook` history, scan pages to `scans`; a typed declination is recorded as `user`.
```

- [ ] **Step 2: Handbook, Notebook.** In `apps/web/src/handbook/pages/notebook.md` replace the paragraph under `### Trip settings and station prefix` (it starts `Click **Trip settings** (the sliders button beside the trip list) to open the trip sheet:`) with:

```markdown
Click the trip's name at the top of the Notebook to open the trip list. A click turns to that trip's page and picks it: its settings show in the ribbon. **Shift**-click picks a run of trips and **Ctrl**-click (⌘ on a Mac) adds or drops one, to change them together (a date, the declination, the team). **Trip settings** (the sliders button) picks the trip on screen.

A trip's settings: **Name**, **Date**, **Instruments**, **Decl.**, the **Team**, and for one trip its **Prefix** (short text: `B`, or `LS` for Lower Stream) and **Start station**. With prefix `B` the next station after the starting station is `B1`, then `B2`, and so on. Give each team its own prefix before it goes underground and two teams surveying from the same station never use the same names. The ribbon warns (but does not stop you) when another trip already uses the prefix, and offers the next free letter. **Info** shows the trip's unit, tape, where its declination came from, its place among the trips, its shots and length (totals when several are picked).

Click a name in the **Team** to pick that person: their **Role** on the trip (Instruments, Book, Sketch, Point, Photographer, or anything typed) shows in the ribbon. Photos taken on the trip are credited to its photographer. With several trips picked, someone on only some of them shows dashed with "2 of 3": **+** adds them to the rest, **×** takes them off all.

**New trip** opens the trip sheet: name, date, team, start and prefix in one place. On the phone, tap the trip's name on the Survey screen, or Survey > More > **Edit trip**, for the same settings.
```

and in the section `### Declination` add a third line: `3. The ribbon says how many bearings turned. Picking several trips and typing one declination sets it on all of them, each turning by its own difference; **Undo** takes it all back.`

- [ ] **Step 3: Handbook, Scans.** In `apps/web/src/handbook/pages/scans.md` replace the paragraph under `### Fit style` with:

```markdown
With matches made, **Fit** chooses how the page is fitted: **Rigid** keeps the scan's shape, **Warp** (stretch) takes out scanner stretch, and **Rubber** (rubber sheet) bends the scan so every match lands on its station. Warp needs three matches; with fewer the page is fitted rigid. Fit is in the Align bar here, and in the ribbon when the page or the scan under the Map is picked.
```

and before `### Track what you have done` add:

```markdown
### Change pages from the ribbon

- Click a page in the list to show it and pick it. **Shift**-click picks a run of pages, **Ctrl**-click (⌘ on a Mac) adds or drops one.
- The ribbon shows the pages' **Note**, **Complete** and **Hidden**, the **Trips** they go with (a tick each; a dashed box means only some of the picked pages have it), and for a page placed under the trip open in the Notebook its **Fit**, **Clean paper**, **Strength** and **Opacity**. One page also shows where it is placed, how many matches it has and how far the survey has drifted under it.
- Unticking a trip takes the pages off it, with their matches and outlines for that trip. The message says so, and **Undo** brings them back.
- A scan clicked in the Map, a Profile or a Cross Section shows the same settings, for that view.
```

Run: `cd apps/web && npm run test:handbook` → `handbook ok`.

- [ ] **Step 4: All checks.**

```bash
export PATH=/opt/homebrew/opt/rustup/bin:$PATH
cargo fmt -p cave-notebook -p cave-wasm --check
cargo clippy --all-targets -- -D warnings
cargo test
cargo build --target wasm32-unknown-unknown -p cave-id -p cave-store -p cave-log -p cave-geom -p cave-doc -p cave-survey -p cave-notebook -p cave-scans -p cave-pattern -p cave-snap -p cave-geo -p cave-oplog -p cave-shield -p cave-photo -p cave-depth -p cave-voice -p cave-team -p cave-fold -p cave-cloudwalls
python3 tools/make_code_index.py --check || python3 tools/make_code_index.py
wasm-pack build crates/cave-wasm --target web --out-dir "$PWD/apps/web/src/wasm" --out-name cave_wasm --dev
(cd apps/web && npx svelte-check && npm test)
```

Expected: everything passes; the museum test still passes (no format change); commit the index if the script rewrote it.

- [ ] **Step 5: Walk-through** (dev build `npm run dev`; Pitfall Cave, then Plumbline Pit; desktop width, then the `mobile` preset), ticking each:
  - pick a trip from the Notebook's chip: the page turns and the ribbon shows Trip (What "Trip n of m · shots · length", Name, Trip, Team, Start, Info, Actions); Shift-click two more in the list → "Trips (3)" with no Name, Start or Order; Ctrl-click drops one;
  - pick a trip from the Cave Shelf's table for the open cave (Shift / Ctrl too); "Show its settings" closes the shelf onto the Trip tab; a cave that is not open does not pick;
  - Date on three trips: reads VARIOUS; one date sets all three, one Notebook undo; a trip with no date shows the hint;
  - Decl. on three trips: ⚠ tooltip; typing a value turns their bearings (the Map moves as it should; Plumbline Pit's pitches stay without a bearing), the message says how many; Info's Decl. from reads "typed"; one Notebook undo turns them back;
  - Team on three trips: a caver on only some is dashed "k of n"; + adds to the rest; × removes from all; typing a name adds to all (one undo each);
  - Role: click a chip → the member tab (What "on <trip> · <date>"), Role offers the five roles as you type, "photo" is kept as Photographer; two members (Shift-click chips) with different roles read VARIOUS; Cavers shows the caver picked in the Cavers panel; Take off trip;
  - Prefix: type another trip's prefix → the hint names that trip with "Use D", which sets D; `B2` is refused with the rule and the field goes back; Start station and Prefix on the open trip move the Survey's next station at once;
  - phone: tap the Survey's trip name and More › Edit trip → the strip with the same rows; a chip opens the role panel; the Sketch strip does not show the trip; New trip still opens the sheet;
  - two scan pages (Shift-click in the Scans list): Complete (one call, one Scans undo), Hidden (they leave the tree and stay picked; Show brings them back), Trips tick / untick (the message says what went; matches and outlines gone; Undo brings them back);
  - Fit on a page placed under the Map for the open trip, and on a placed scan picked under the Map: Rigid / Warp / Rubber move it; a page linked to two trips with neither open shows no Fit or look and Info "Not placed"; Warp with two matches shows the hint;
  - Align under map and Trim to outline from Actions open the Scans panel in that mode on that page (greyed for two pages);
  - at 1440 px: one trip folds Info and Actions; two pages fold only Actions; a wider window folds nothing; the ribbon's height never changes.

- [ ] **Step 6: Commit**

```bash
git add CLAUDE.md apps/web/src/handbook/pages/notebook.md apps/web/src/handbook/pages/scans.md docs/CODE-INDEX.md
git commit -m "docs: trips, trip members and scan pages on the property registry

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>"
```

---

## Self-review against the spec

**Coverage.**
- What changes, Trip: Name, Date, Instruments, Decl., Team, Prefix, Start (Task 5, wired in 7, drawn in 9); read-only Unit, Tape, Decl. from, Order, Shots, Length (Tasks 1, 2, 5); Actions Open page, Scans, Delete trip (Task 10). Picked from the Notebook's chip and list and Trip settings (12), the Cave Shelf (13), the Survey's trip name and More › Edit trip (11). Member: Role, Caver, Trips, Other roles (5), picked by a team chip (8), Actions Cavers, Take off trip (10). Scan page: Note (6), Complete, Hidden, Trips, Fit, Clean, Strength, Opacity, Placed, Matches, Drift (6, 7), Actions Align, Trim (10), picked in the Scans list (13). A placed scan: the registry tab with Fit; `ScanTab` gone (6, 7, 10).
- Decisions 1-5 (given): Tasks 3-13; decision 5 (panels keep their UI and call the same property): `writeById`/`tickById` in Tasks 8, 12, 13.
- 6 (ids): `memberId` (5), scan page path with the piece mark stripped (`scanPage` in 7). 7 (own kind): Task 4. 8 (where trips are picked): Tasks 11, 12, 13; the phone picks one trip (11). 9 (groups and order): Task 3 (see the note on Clip/Name below). 10 (one-trip settings, empty name allowed): Task 5. 11 (Date control, one date for all, no-date hint): Tasks 3, 5, 9. 12 (Decl.: ⚠, words, one value for all, one undo step, source recorded): Tasks 1, 5, 9 (`editGroup` in RegistryGroup/CommonProps/`writeById`). 13 (team control, partial chips, +, ×, add to all, "various", "+ Add" in the ribbon): Tasks 3, 8, 9. 14 (chip picks the member; the pop-up stays on the sheet, writing through `member.role`): Task 8. 15 (Role text with options): Tasks 3, 5, 9. 16 (prefix warned, rule enforced, "Use D"): Task 5 (the rule is the engine's `check_prefix`; the field goes back by piece 2). 17 (Start station, Survey follows): Tasks 5, 7. 18 (Trip Info, totals): Tasks 3, 5, 9. 19 (histories): Task 9 (`own` scopes), Task 10 (Undo actions). 20 (Notebook header and Trip sheet write through the props; phone Edit trip picks): Tasks 11, 12. 21 (picking pages; folder menu through the props): Task 13. 22 (one placement per page): `placementFor` (6) in `loadSubjects` (7). 23 (Fit segmented, only with an alignment, warp hint): Task 6; words for Rigid/Rubber (9). 24 (Trips tick list, unlink words, no confirm): Tasks 3, 6, 9, 13. 25 (Complete, Hidden in one call; a hidden page stays picked): `writeMany` (3, 6); `loadSubjects` reads hidden pages (7). 26 (page Info, one page): Task 6. 27 (Note): Task 6. 28 (ScanTab retires, PickWhat names placed scans): Task 10. 29 (Actions): Task 10. 30 (no new fields): no field added anywhere; the museum test runs in Task 14.
- Engine tests: `trip_detail` on a trip set to feet, horizontal, file (1); source written (1, 2); convergence with a date change (1). Web tests: Name, Prefix, Start, Order dropped for two trips; Date and Decl. VARIOUS and one write sets all; Shots / Length totals; Role (label, typed, VARIOUS); team union "k of n", add to all, remove from all; prefix hint and free letter; Trips tri-state and tick / untick; Complete and Hidden through `writeMany` once; Fit only with a placement; the placement choice (Tasks 3, 5, 6). The one-undo-step guarantee is `engine.editGroup` (checked by hand in Task 14).

**Placeholders.** None: every code step has its code; the steps without code are by-hand checks that list what to look at.

**Names and types checked across tasks.** Rust: `TripDetail` fields (Task 1) match `lib/notebook.ts` `TripDetail` (Task 2) and `tripData` (Task 7) into `TripData` (Task 5). Web: `TeamPerson` (Task 3) is what `TripSettingsIO.tripTeam` returns (5) and `tripIO` maps (7, `written` from `TeamMember.written`); `Prop.team/has/tick/writeMany/total/warn/done`, `applyAll`, `applyTick`, `multiState`, `teamChips`, `addToAll`, `removeFromAll` (3) are used by trip-props (5), scan-props (6), TeamField (8), RegistryGroup/CommonProps (9) and `writeById`/`tickById` (7); `toggledPicks`, `listClick`, `OWN_KINDS`, `setPicks` (4) by TeamField (8), Notebook (12), Scans and Shelf (13); `memberId`, `parseMemberId`, `ROLE_LABELS`, `roleLabel` (5) by property-defs (7) and TeamField (8); `Placement`, `ScanPageData`, `placementFor`, `scanWhat`, `viewWords` (6) by property-defs (7), pick-facts and PickWhat (10); `PickFacts.trips/members/pages/scans/pageLinked` and the action ids (10) match the test's `none`. Property ids used by panels: `trip.name`, `trip.date`, `trip.instruments`, `trip.declination`, `trip.prefix`, `trip.start`, `trip.team`, `member.role`, `scanpage.complete`, `scanpage.hidden`, `scanpage.trips`, `scan.fit` are all defined in Tasks 5 and 6.

**Spec points planned with a judgement call** (see the report): `GROUPS` keeps piece 2's `Clip` before `Name` (the spec's list puts Name first; no pick has both, so nothing shows differently); `TripDetail` adds `bearings` (the count the Decl. words and ⚠ need) and splits the page's rows from its closures so a trip's detail does not solve the cave; a member's Caver, Trips and Other roles are one-member rows; the ⚠ is a new `Prop.warn` and the "Turned … bearings" words a new `Prop.done` (the spec names the behaviour, not the field); a tick list is `Prop.has`/`tick` with `+`/`-` option values for `done`; the team helpers take subjects as the spec's `team.list(s)` says, and TeamField loads trip subjects itself; the phone Survey screen gets its own strip (`PhoneObjectSettings kinds`) since the strip was only on Sketch, and a trip-name button in its crowded top bar; the Cave Shelf is a modal on the desktop, so picking there adds "Show its settings" to close it; the folder menu gains "Hide all in CaveCAD…" (the spec says the folder menu's Hide runs the prop; there was none); Fit's labels are the spec's Rigid / Warp / Rubber, while the Scans panel's own list keeps "Stretch" and "Rubber sheet" (the handbook names both); a placed page with no matches (only an outline) still resolves a placement, so its look shows but Fit does not; the scan page strip has no Actions on the phone (there is no Scans panel on the phone).
