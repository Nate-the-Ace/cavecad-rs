# Bring One Cave Into Another Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers-extended-cc:subagent-driven-development (recommended) or superpowers-extended-cc:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** On the desktop and web app a person brings a same-name cave that a phone started on its own ("Pitfall Cave (from Ana's iPhone)", another cave id) into the real cave: its survey tied in by stations the person picks, its trips, cavers, photos, clips, voice notes and drawing brought along, every clash shown with what happens to it, and later sync files from that phone landing in the real cave by themselves.

**Architecture:** Two new kinds in `cave-doc`: `StationTie` (an equate: their station is your station) and `CaveFold` (the record that this cave holds another cave). `cave-survey`'s `extract` turns each tie into a rigid zero-length leg, so tied stations share a position and a second tie closes a loop. A new wasm32-safe core crate, `crates/cave-fold`, holds every rule as pure functions over two `Document`s (suggested ties, the preview with counts, clashes and loop misfits, and the actions of the bring-in transaction, also for later files). `cave-wasm` adds `filelog::bring_in` (the sync merge without the cave-id check, then one transaction of the person's own under the new scope `cave`) and doors for preview, bring-in, the fold ids of an image, and whether an image holds all of another. The web app adds `lib/bring-in.ts` (browser-free rules and the folded-cave index), `lib/bring-in.svelte.ts` (the window's state and the flow), the window `components/BringInWindow.svelte`, routing in `lib/handoff-flow.ts`, shelf states in `components/CaveShelf.svelte`, and the phone's replace prompt.

**Tech Stack:** Rust 2024 (cave-doc, cave-survey, new cave-fold, cave-wasm, cave-sqlite tests), wasm-bindgen, Svelte 5 runes, TypeScript checks under `node --experimental-strip-types`.

**User decisions (already made):**
- Mockup `docs/prototypes/reconcile-caves-mockup.html` approved (Nathan, 2026-12-12: "i love that mock up workflow. very nice. proceed."); refinement questions then answered in chat the same day (below).
- Desktop and web only; the phone only gets the result.
- Direction: always the "(from device)" copy into the original. No Swap.
- Their edits come in as they were made (actor, clock, hash, people, transactions); the ties and renames are one transaction of the person's.
- A tie is an equate: both stations stay.
- A cave with legs needs at least one tie; a cave with no legs needs none. A second tie shows the loop misfit.
- Station names both caves use: renamed with a prefix (default: next free trip prefix); "Keep both names" is the other choice. A name that is not letters then a number ("Entrance") is left as is (marked as shared).
- Drawing-wide settings and patterns: yours is kept, theirs listed; a same-name different pattern comes in as "<name> from <device>" (a pattern name allows only letters, digits, spaces, - _ .) and their lines use it.
- Label-only photos, clips, voice notes and LiDAR shots are tied to their station by id.
- Their copy is moved to the shelf's Trash at once.
- Later sync files of theirs go into yours by themselves.
- Their phone asks "Replace your <name> with the one from <device>? Everything of yours is in it."
- Undo bring-in is on the result line and in your cave's shelf menu while nothing else changed (earlier copy; brings the copy back from Trash), not in a panel's undo.

Spec: `docs/superpowers/specs/2026-12-11-photos-handoff-big-design.md`, Part B, "Bringing one cave into another".

---

## File structure

| File | Job |
| --- | --- |
| `crates/cave-doc/src/field.rs` | `Kind::StationTie`, `Kind::CaveFold`; fields `TieStation`, `TieTo`, `TieFold`, `FoldCaveId`, `FoldCaveName`, `FoldFromDevice`, `FoldPrefix`. |
| `crates/cave-doc/src/check.rs` | Tie refs in `REFS`, kinds in `KINDS`; tied stations are not a `DuplicateLabel`. |
| `crates/cave-doc/tests/field-names.lock` | The seven new permanent field names. |
| `crates/cave-survey/src/extract.rs` | Ties become rigid zero-length legs. |
| `crates/cave-fold/` (new) | Rules: `suggest_ties`, `preview`, `bring_in_actions`, `again_actions`, `rename_label`. |
| `crates/cave-wasm/src/fold.rs` (new) | Doors: `bring_in_preview`, `bring_in`, `fold_ids_of_image`, `holds_all_of_image`. |
| `crates/cave-wasm/src/filelog.rs` | `merge_report` split: `add_their_log` (shared), `bring_in`. |
| `apps/web/src/lib/engine.ts` | `Scope` gains `cave`; wrappers `bringInPreview`, `bringIn`, `foldIdsOf`, `holdsAllOf`. |
| `apps/web/src/lib/bring-in.ts` (new) | Browser-free: folded index (`cavecad.folded:<caveId>`), result lines, prefix check. |
| `apps/web/src/lib/bring-in.svelte.ts` (new) | Window state, run the bring-in, Undo bring-in. |
| `apps/web/src/components/BringInWindow.svelte` (new) | The three-step window. |
| `apps/web/src/components/BringInPlan.svelte` (new) | The tie step's plan view (both surveys, ties, floating theirs). |
| `apps/web/src/lib/handoff-flow.ts` | Route a folded cave's sync file into yours; phone replace prompt. |
| `apps/web/src/lib/handoff.ts` | Result lines for "went into" and the button on the same-name line. |
| `apps/web/src/components/CaveShelf.svelte` | Menu items "Bring into <name>…" and "Undo bring-in of <their name>". |
| `apps/web/tests/bringin.check.ts` (new) | Checks for `lib/bring-in.ts`. |
| `apps/web/src/handbook/pages/bring-cave-in.md` (new) | Handbook page with its clip. |

Order: Task 1 → 2 → 3 → 4 → 5 → 6 → 7 → 8 → 9 → 10. Tasks 6 and 8 both touch `handoff-flow.ts`; keep them in order.

---

### Task 1: StationTie and CaveFold kinds in cave-doc

**Goal:** The cave knows ties and bring-in records as authored objects with permanent fields, and tied stations sharing a label are not reported as a clash.

**Files:**
- Modify: `crates/cave-doc/src/field.rs` (enum `Kind` after `TripMember`; enum `Field` after `NoteBy`; `Field::meta` match after `NoteBy => (K::VoiceNote, V::Ref)`)
- Modify: `crates/cave-doc/src/check.rs` (`REFS`, `KINDS`, `validate`)
- Modify: `crates/cave-doc/tests/field-names.lock`
- Test: `crates/cave-doc/tests/convergence.rs`, `crates/cave-doc/src/check.rs` (unit tests module)

**Acceptance Criteria:**
- [ ] `Kind::StationTie` and `Kind::CaveFold` exist with `///` docs.
- [ ] Fields `TieStation`, `TieTo`, `TieFold` (Ref), `FoldCaveId`, `FoldCaveName`, `FoldFromDevice`, `FoldPrefix` (Text) exist and are in `field-names.lock`.
- [ ] `validate` gives no `DuplicateLabel` for two stations with the same label that a `StationTie` joins (directly or through a chain); still gives one for a third untied station of that label.
- [ ] `validate` gives `DanglingReference` for a tie whose `TieStation` or `TieTo` station was removed.
- [ ] A convergence test: a tie and a fold record created on two copies in either order give the same document.

**Verify:** `cargo test -p cave-doc` → all pass, including `field_names` and the new tests.

**Steps:**

- [ ] **Step 1: Write the failing tests** in `crates/cave-doc/src/check.rs`'s test module:

```rust
#[test]
fn tied_stations_sharing_a_label_are_not_a_clash() {
    let mut doc = Document::default();
    let (a, b, c, tie) = (Id::from_name("a"), Id::from_name("b"), Id::from_name("c"), Id::from_name("t"));
    for s in [a, b, c] {
        apply(&mut doc, Action::Create { id: s, kind: Kind::Station });
        apply(&mut doc, Action::Set { id: s, field: Field::StationLabel, value: Value::Text("A1".into()) });
    }
    apply(&mut doc, Action::Create { id: tie, kind: Kind::StationTie });
    apply(&mut doc, Action::Set { id: tie, field: Field::TieStation, value: Value::Ref(Some(b)) });
    apply(&mut doc, Action::Set { id: tie, field: Field::TieTo, value: Value::Ref(Some(a)) });
    let dups: Vec<_> = validate(&doc).into_iter().filter(|i| matches!(i, Issue::DuplicateLabel { .. })).collect();
    // a and b are one place; c is still a second station called A1
    assert_eq!(dups.len(), 1);
    let Issue::DuplicateLabel { stations, .. } = &dups[0] else { unreachable!() };
    assert_eq!(stations.len(), 2);
    assert!(stations.contains(&c));
}

#[test]
fn a_tie_to_a_removed_station_dangles() {
    let mut doc = Document::default();
    let (a, tie) = (Id::from_name("a"), Id::from_name("t"));
    apply(&mut doc, Action::Create { id: tie, kind: Kind::StationTie });
    apply(&mut doc, Action::Set { id: tie, field: Field::TieStation, value: Value::Ref(Some(a)) });
    assert!(validate(&doc).iter().any(|i| matches!(i, Issue::DanglingReference { field: Field::TieStation, .. })));
}
```

(Use the module's existing helper for applying an action with a fresh stamp; if it has none, add `fn apply(doc: &mut Document, a: Action)` that wraps it in an `Op` with a counter that increases per call.)

- [ ] **Step 2: Run** `cargo test -p cave-doc tied_stations` → FAIL (no `Kind::StationTie`).

- [ ] **Step 3: Add the kinds** to `enum Kind` after `TripMember`:

```rust
    /// One station of a cave brought into this one is the same place as a station of this one (an equate, like Survex's
    /// `*equate`). Both stations stay; the survey joins them with a rigid zero-length leg.
    StationTie,
    /// The record that another cave (another cave id) was brought into this one: which cave, from which device, and the
    /// prefix its clashing station names were given. Its id comes from that cave's id, so the record is one object
    /// wherever the bring-in is repeated.
    CaveFold,
```

Add the fields after `NoteBy` in `enum Field`, each with a `///` line:

```rust
    /// The brought-in cave's station this tie joins.
    TieStation,
    /// This cave's station it is the same place as.
    TieTo,
    /// The bring-in this tie was made by.
    TieFold,
    /// The id of the cave that was brought in (as its file records it).
    FoldCaveId,
    /// Its name when it was brought in.
    FoldCaveName,
    /// The device its sync file came from ("Ana's iPhone").
    FoldFromDevice,
    /// The prefix its clashing station names were given; empty when both names were kept.
    FoldPrefix,
```

In `Field::meta`:

```rust
            TieStation | TieTo | TieFold => (K::StationTie, V::Ref),
            FoldCaveId | FoldCaveName | FoldFromDevice | FoldPrefix => (K::CaveFold, V::Text),
```

Append to `crates/cave-doc/tests/field-names.lock` (same format as the existing lines):

```
TieStation StationTie Ref
TieTo StationTie Ref
TieFold StationTie Ref
FoldCaveId CaveFold Text
FoldCaveName CaveFold Text
FoldFromDevice CaveFold Text
FoldPrefix CaveFold Text
```

If `Kind` has a name table or a `ALL` list used by serialisation, add both kinds there too (search `TripMember` in `crates/cave-doc/src`).

- [ ] **Step 4: Make `validate` tie-aware.** In `check.rs` add to `REFS`:

```rust
    (Field::TieStation, Kind::Station),
    (Field::TieTo, Kind::Station),
    (Field::TieFold, Kind::CaveFold),
```

and `Kind::StationTie, Kind::CaveFold` to `KINDS`. Add a public helper (the survey and `cave-fold` use it too):

```rust
/// Which station each station is one place with, through ties: every tied station maps to the smallest id of its group
/// (a station with no tie maps to itself and is left out). Ties to a missing station are ignored.
pub fn tie_groups(doc: &Document) -> BTreeMap<Id, Id> {
    let mut parent: BTreeMap<Id, Id> = BTreeMap::new();
    fn root(p: &mut BTreeMap<Id, Id>, x: Id) -> Id {
        let mut r = x;
        while let Some(&n) = p.get(&r) { if n == r { break } r = n; }
        p.insert(x, r);
        r
    }
    let station = |id: Option<Id>| id.filter(|s| doc.entity(*s).is_some_and(|e| e.kind() == Kind::Station));
    for t in doc.ids_of(Kind::StationTie) {
        let Some(e) = doc.entity(t) else { continue };
        let (Some(a), Some(b)) = (station(e.reference(Field::TieStation)), station(e.reference(Field::TieTo))) else { continue };
        parent.entry(a).or_insert(a);
        parent.entry(b).or_insert(b);
        let (ra, rb) = (root(&mut parent, a), root(&mut parent, b));
        let (lo, hi) = if ra <= rb { (ra, rb) } else { (rb, ra) };
        parent.insert(hi, lo);
    }
    let keys: Vec<Id> = parent.keys().copied().collect();
    keys.into_iter().map(|k| (k, root(&mut parent, k))).collect()
}
```

In `validate`, after collecting `labels`, count each tie group once:

```rust
    let groups = tie_groups(doc);
    for (label, stations) in labels {
        let mut seen = BTreeSet::new();
        let distinct = stations.iter().filter(|s| seen.insert(*groups.get(s).unwrap_or(s))).count();
        if distinct > 1 {
            let mut seen = BTreeSet::new();
            let stations: Vec<Id> = stations.into_iter().filter(|s| seen.insert(*groups.get(s).unwrap_or(s))).collect();
            out.push(Issue::DuplicateLabel { label, stations });
        }
    }
```

(Keep the first station of each group, so the issue lists one per place.) Fix the test's expectation if the kept member of the tied pair is `a` rather than `b`: the assertion only needs `stations.len() == 2` and `c` in it.

- [ ] **Step 5: Convergence test** in `crates/cave-doc/tests/convergence.rs`, in the style of the existing ones: two actors, one creates a `StationTie` with both refs and a `CaveFold` with its four texts, the other relabels one of the tied stations; apply in both orders; assert equal documents.

- [ ] **Step 6: Run** `cargo test -p cave-doc` → PASS. Run `cargo clippy -p cave-doc --all-targets -- -D warnings` → clean. `cargo fmt -p cave-doc`.

- [ ] **Step 7: Commit**

```bash
git add crates/cave-doc
git commit -m "feat(doc): StationTie and CaveFold kinds; tied stations are one place"
```

---

### Task 2: Ties join the survey

**Goal:** `cave_survey::extract` turns each tie into a rigid zero-length leg so tied stations get one position and a second tie closes a loop.

**Files:**
- Modify: `crates/cave-survey/src/extract.rs` (`extract`, after the shot loop)
- Test: `crates/cave-survey/src/extract.rs` tests module (or `crates/cave-survey/tests/ties.rs`)

**Acceptance Criteria:**
- [ ] A tie between their A1 and your A1 makes both stations' adjusted positions equal (within 1e-9 m).
- [ ] With a second tie at the far end, `resolve(...).loops()` has one closure that contains the tie legs, and its misfit equals the gap between the two ends before adjustment.
- [ ] A tie whose station is missing makes no leg.
- [ ] A tie leg has `azimuth_omitted: true` and `no_adjust: true`; a tie at a pitch (Plumbline Pit fixture, `cave-fixture`) gives the tied station no bearing anywhere (no invented bearing).
- [ ] Existing golden tests still pass.

**Verify:** `cargo test -p cave-survey` → all pass.

**Steps:**

- [ ] **Step 1: Write the failing test:**

```rust
#[test]
fn a_tie_puts_two_stations_in_one_place() {
    // yours: Y1 -> Y2 10 m north. theirs: T1 -> T2 10 m east. Tie T1 = Y1.
    let mut doc = fixture_two_lines(); // helper below
    tie(&mut doc, "T1", "Y1");
    let ex = extract(&doc);
    assert!(ex.legs.iter().any(|l| l.distance == 0.0 && l.no_adjust && l.azimuth_omitted));
    let adj = adjust(&ex.legs, &resolve(&ex.legs, &ex.fixed), &Params::default());
    let (t1, y1) = (station(&doc, "T1"), station(&doc, "Y1"));
    let d = adj.position(t1).unwrap() - adj.position(y1).unwrap();
    assert!(d.length() < 1e-9);
}
```

Write `fixture_two_lines`, `tie` and `station` in the test module with the same action helpers the module's other tests use (create stations, a trip, two shots with `ShotFrom`/`ShotTo`/length/bearing/inclination fields; `tie` creates a `StationTie` with `TieStation` = theirs, `TieTo` = yours). Use the real names of `Adjusted`'s position accessor (look at `adjust.rs:211` and the `Adjusted` struct).

- [ ] **Step 2: Run** `cargo test -p cave-survey a_tie_puts` → FAIL (no tie leg).

- [ ] **Step 3: Implement.** After the shot loop in `extract`, before returning:

```rust
    // A tie (a cave brought into this one) is an equate: a rigid leg of no length, so both stations are one place and a
    // second tie closes a loop the adjustment spreads. It has no direction, so it never gives a station a bearing.
    let is_station = |s: Option<Id>| s.filter(|s| doc.entity(*s).is_some_and(|x| x.kind() == Kind::Station));
    for t in doc.ids_of(Kind::StationTie) {
        let Some(e) = doc.entity(t) else { continue };
        let (Some(theirs), Some(yours)) = (is_station(e.reference(Field::TieStation)), is_station(e.reference(Field::TieTo))) else { continue };
        legs.push(Leg { shot: t, from: yours, to: theirs, offset: Vec3::default(), distance: 0.0, no_adjust: true, azimuth_omitted: true });
    }
```

(Use the crate's `Vec3` zero constructor if `Default` is not derived.) If later code in `extract` keys anything on `legs` being shots (for example `readings` lookups by `leg.shot`), make it skip ids that are not `Kind::Shot`; grep for `.shot` in `extract.rs`, `traverse.rs` and `sweeps.rs` and guard each lookup with `readings.get(&leg.shot)` returning `None` for a tie.

- [ ] **Step 4: Loop test.** Add `a_second_tie_closes_a_loop`: yours Y1→Y2 10 m north; theirs T1→T2 10 m north then T2→T3 0.4 m east of where Y2 is; tie T1=Y1 and T3=Y2; assert one loop in `resolve(...).loops()` and that its misfit (field name per `Closure`) is 0.4 m ± 1e-6.

- [ ] **Step 5: Pitch guard.** Add `a_tie_at_a_pitch_invents_no_bearing`: load the Plumbline Pit fixture the crate's tests already use, add a second cave's station tied to a station at the bottom of a pitch, and assert the bearing the crate reports for that station (the same function the vertical-bearing tests use) is `None`.

- [ ] **Step 6: Run** `cargo test -p cave-survey` → PASS. `cargo clippy -p cave-survey --all-targets -- -D warnings`, `cargo fmt -p cave-survey`.

- [ ] **Step 7: Commit**

```bash
git add crates/cave-survey
git commit -m "feat(survey): station ties are rigid zero-length legs"
```

---

### Task 3: cave-fold crate (the rules)

**Goal:** A wasm32-safe crate that, given yours and theirs as `Document`s and the person's choices, suggests ties, builds the preview, and gives the actions of the bring-in transaction (also for a later file of theirs).

**Files:**
- Create: `crates/cave-fold/Cargo.toml`, `crates/cave-fold/src/lib.rs`, `crates/cave-fold/src/rename.rs`, `crates/cave-fold/src/preview.rs`, `crates/cave-fold/src/actions.rs`
- Modify: root `Cargo.toml` (workspace members), `CLAUDE.md` (wasm32 build line: add `-p cave-fold`)
- Test: `crates/cave-fold/tests/fold.rs`

**Acceptance Criteria:**
- [ ] `rename_label("A2", "N") == Some("N2")`, `rename_label("14", "N") == Some("N14")`, `rename_label("LS3", "N") == Some("N3")`, `rename_label("Entrance", "N") == None` (left as is).
- [ ] `suggest_ties` puts the entrance pair first (first station of each cave's first trip, when the labels match), then other same-label pairs by survey order; never suggests one station twice.
- [ ] `preview` counts theirs (stations, legs, splays, trips, cavers, photos, clips, voice notes, features, symbols), lists clashes (`NameClash`, `SettingDiffers`, `PatternDiffers`, `LabelOnly`, `SameCaver`), says whether a tie is required and missing, and gives each loop's misfit for the chosen ties.
- [ ] `bring_in_actions` produces: the `CaveFold` record; one `StationTie` per tie; label renames (prefix chosen) for every untied clashing station of theirs and `TripPrefix` on their trips; `PhotoStation`/`NoteStation`/`LidarStation` set and the label field cleared for their label-only items; your values set again for every `SettingDiffers`; a renamed pattern copy plus `FeatureStyle` rewrites for every `PatternDiffers`.
- [ ] `again_actions` (a later file of theirs, fold record already present) renames only new clashing stations and ties only new label-only items, and gives nothing when nothing new clashes.
- [ ] Convergence: bringing in then applying a later file's ops and `again_actions`, versus applying the later ops first then `bring_in_actions`, gives documents with the same stations, labels, ties and photo stations.
- [ ] Builds for `wasm32-unknown-unknown`.

**Verify:** `cargo test -p cave-fold` → all pass; `cargo build --target wasm32-unknown-unknown -p cave-fold` → ok.

**Steps:**

- [ ] **Step 1: Crate skeleton.** `crates/cave-fold/Cargo.toml`:

```toml
[package]
name = "cave-fold"
version = "0.1.0"
edition = "2024"
description = "Bringing one cave into another: suggested ties, the preview and the bring-in's own edits."

[dependencies]
cave-id = { path = "../cave-id" }
cave-doc = { path = "../cave-doc" }
cave-survey = { path = "../cave-survey" }
cave-team = { path = "../cave-team" }
cave-draw = { path = "../cave-draw" }
serde = { version = "1", features = ["derive"] }
```

(Match the versions and `serde` line other core crates use; check `crates/cave-photo/Cargo.toml`.) Add `"crates/cave-fold"` to the root workspace members. `src/lib.rs`:

```rust
//! Bringing one cave into another (a cave a phone started on its own, with another cave id): which stations tie the two
//! surveys, what the person will see before anything changes, and the edits of the bring-in itself. Pure: no file,
//! clock or entropy; the caller supplies both documents and the new ids.
#![warn(missing_docs)]

mod actions;
mod preview;
mod rename;

pub use actions::{again_actions, bring_in_actions, fold_id, Choices, Tie};
pub use preview::{preview, suggest_ties, Clash, Counts, Loop, Placed, Preview};
pub use rename::rename_label;
```

- [ ] **Step 2: Rename rule, test first** (`tests/fold.rs`):

```rust
use cave_fold::rename_label;
#[test]
fn renames_replace_the_leading_letters() {
    assert_eq!(rename_label("A2", "N").as_deref(), Some("N2"));
    assert_eq!(rename_label("14", "N").as_deref(), Some("N14"));
    assert_eq!(rename_label("LS3", "N").as_deref(), Some("N3"));
    assert_eq!(rename_label(" a7 ", "n").as_deref(), Some("N7"));
    // not letters then a number: left as is (Nathan, 2026-12-12)
    assert_eq!(rename_label("Entrance", "N"), None);
    assert_eq!(rename_label("A2b", "N"), None);
}
```

`src/rename.rs`:

```rust
/// A station name given a prefix: the leading letters of a letters-then-digits name are replaced (`A2` with `N` is `N2`,
/// `14` is `N14`). Any other name (`Entrance`) is left as is: `None` (Nathan, 2026-12-12). The prefix is upper-cased;
/// spaces are trimmed.
pub fn rename_label(label: &str, prefix: &str) -> Option<String> {
    let (label, prefix) = (label.trim(), prefix.trim().to_uppercase());
    let digits = label.trim_start_matches(|c: char| c.is_ascii_alphabetic());
    (!digits.is_empty() && digits.chars().all(|c| c.is_ascii_digit())).then(|| format!("{prefix}{digits}"))
}
```

Run `cargo test -p cave-fold renames` → PASS.

- [ ] **Step 3: Choices and ties** (`src/actions.rs` head):

```rust
use cave_doc::{Action, Document, Field, Kind, Value};
use cave_id::Id;
use serde::{Deserialize, Serialize};

/// One tie the person made: their station is the same place as yours.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Tie {
    /// The station in the cave brought in.
    pub theirs: Id,
    /// The station in this cave.
    pub yours: Id,
}

/// What the person chose in the window.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Choices {
    /// Their cave's id and name, and the device its file came from.
    pub cave_id: String,
    /// Their cave's name.
    pub cave_name: String,
    /// "Ana's iPhone".
    pub from_device: String,
    /// The ties, in the order made.
    pub ties: Vec<Tie>,
    /// The prefix for clashing names; empty keeps both names.
    pub prefix: String,
}

/// The id of the bring-in record of the cave `cave_id`: the same on every device.
pub fn fold_id(cave_id: &str) -> Id {
    Id::from_name(&format!("fold|{cave_id}"))
}

/// The id of a tie: from the bring-in and the two stations, so making the same tie twice is one tie.
fn tie_id(fold: Id, t: Tie) -> Id {
    Id::from_name(&format!("tie|{fold}|{}|{}", t.theirs, t.yours))
}
```

(If `Id` does not implement `Display`, use its text form the codebase uses, e.g. `to_string()` via the existing method; grep `impl fmt::Display for Id` in `crates/cave-id`.)

- [ ] **Step 4: Preview types and tests.** Write tests in `tests/fold.rs` using a builder helper (`struct Cave { doc: Document, clock: u64, actor: u64 }` with `station(label)`, `leg(from, to, len, bearing, incl, trip)`, `trip(name)`, `photo_label_only(label)`, `setting(key, value)`, `pattern(kind, name, def)`, `caver(name)`) that applies `Op`s with its own actor:

```rust
#[test]
fn the_entrance_pair_is_suggested_first() {
    let (yours, theirs) = pitfall_pair(); // yours A1..A8 + B1..B7; theirs A1..A11 from A1
    let s = cave_fold::suggest_ties(&yours.doc, &theirs.doc);
    assert_eq!(label(&theirs.doc, s[0].theirs), "A1");
    assert_eq!(label(&yours.doc, s[0].yours), "A1");
}

#[test]
fn the_preview_lists_every_kind_of_clash() {
    let (mut yours, mut theirs) = pitfall_pair();
    yours.setting("drawing-scale", "500"); theirs.setting("drawing-scale", "250");
    yours.pattern("fill", "Breakdown", "a"); theirs.pattern("fill", "Breakdown", "b");
    yours.caver("Ana Ruiz"); theirs.caver("Ana Ruiz");
    theirs.photo_label_only("A5");
    let ties = vec![tie(&yours, &theirs, "A1", "A1")];
    let p = cave_fold::preview(&yours.doc, &theirs.doc, &ties);
    assert!(p.clashes.iter().any(|c| matches!(c, Clash::NameClash { labels, left } if labels.len() == 10 && left.is_empty())));
    assert!(p.clashes.iter().any(|c| matches!(c, Clash::SettingDiffers { key, .. } if key == "drawing-scale")));
    assert!(p.clashes.iter().any(|c| matches!(c, Clash::PatternDiffers { name, .. } if name == "Breakdown")));
    assert!(p.clashes.iter().any(|c| matches!(c, Clash::SameCaver { name } if name == "Ana Ruiz")));
    assert!(p.clashes.iter().any(|c| matches!(c, Clash::LabelOnly { label, .. } if label == "A5")));
    assert!(!p.needs_tie);
}

#[test]
fn a_survey_with_no_tie_cannot_come_in() {
    let (yours, theirs) = pitfall_pair();
    assert!(cave_fold::preview(&yours.doc, &theirs.doc, &[]).needs_tie);
}

#[test]
fn notes_only_need_no_tie() {
    let (yours, _) = pitfall_pair();
    let mut theirs = Cave::new(9); theirs.photo_label_only("A5");
    assert!(!cave_fold::preview(&yours.doc, &theirs.doc, &[]).needs_tie);
}

#[test]
fn a_second_tie_reports_the_loop() {
    let (yours, theirs) = pitfall_pair(); // theirs A11 ends 0.4 m from yours B7
    let ties = vec![tie(&yours, &theirs, "A1", "A1"), tie(&yours, &theirs, "A11", "B7")];
    let p = cave_fold::preview(&yours.doc, &theirs.doc, &ties);
    assert_eq!(p.loops.len(), 1);
    assert!((p.loops[0].misfit - 0.4).abs() < 0.05);
}
```

`src/preview.rs` types:

```rust
/// What theirs holds, for step 1.
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct Counts { pub stations: u32, pub legs: u32, pub splays: u32, pub trips: u32, pub cavers: u32, pub photos: u32, pub clips: u32, pub voice_notes: u32, pub features: u32, pub symbols: u32 }

/// One thing the two caves disagree on.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(tag = "kind", rename_all = "kebab-case")]
pub enum Clash {
    /// Untied stations of theirs whose names this cave uses too: `labels` can take the prefix, `left` cannot (not letters
    /// then a number) and stay shared.
    NameClash { labels: Vec<String>, left: Vec<String> },
    /// A drawing-wide setting both set differently: yours is kept.
    SettingDiffers { key: String, yours: String, theirs: String },
    /// A pattern of the same kind and name with another definition: theirs comes in renamed.
    PatternDiffers { kind: String, name: String },
    /// A photo, clip, voice note or LiDAR shot of theirs tied only by a typed name: it is tied to that station by id.
    LabelOnly { entity: Id, label: String, station: Option<Id> },
    /// A caver both caves have: one caver.
    SameCaver { name: String },
}

/// A loop a second tie closes.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Loop { pub misfit: f64, pub length: f64 }

/// Everything the window shows before anything changes.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Preview { pub counts: Counts, pub suggested: Vec<Tie>, pub clashes: Vec<Clash>, pub needs_tie: bool, pub loops: Vec<Loop>, pub next_prefix: String, pub positions: Vec<Placed> }

/// A station as the tie step draws it: plan position from the scratch survey (theirs at their own origin while untied).
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Placed { pub id: Id, pub x: f64, pub y: f64, pub theirs: bool, pub label: String }
```

(Each field gets a `///` line in the real file; they are shortened here for the plan.)

- [ ] **Step 5: Implement `suggest_ties` and `preview`.**
  - `suggest_ties`: first station of each cave's first trip (lowest `ShotOrder` leg's `ShotFrom`), paired when `cave_survey::order::label_key` matches; then every other same-key pair in theirs' survey order; skip any station already used.
  - Counts: `ids_of(Kind::...)`; legs vs splays by `Field::ShotSplay`; clips are photos with a `PhotoSeconds` value; features exclude `section-placement` records.
  - `NameClash`: their stations not in any tie (`ties[].theirs`) whose `label_key` is a label key of yours, sorted by survey order; split into `labels` (`rename_label(.., "X").is_some()`) and `left`.
  - `SettingDiffers`: for each `Kind::Setting` id in both docs (same id), compare `SettingValue`.
  - `PatternDiffers`: for each `Kind::Pattern` id in both, compare `PatternDef`.
  - `LabelOnly`: their `Photo` with `PhotoStation` empty and `PhotoStationLabel` set, likewise `VoiceNote` (`NoteStation`/`NoteStationLabel`) and `LidarShot` (`LidarStation`/`LidarStationLabel`); `station` = the station that label means in theirs, by the matching crate's own rule (`cave_photo`, `cave_voice`, `cave_lidar` match functions).
  - `SameCaver`: `Kind::Caver` ids in both.
  - `needs_tie`: theirs has a leg (non-splay shot) and `ties` is empty.
  - `loops`: build a scratch document = yours with theirs' entities copied in (apply every entity's current fields as `Set` actions under a scratch actor; ids are unique so nothing collides except derived ids, which do not touch the survey) plus the ties, run `cave_survey::extract` and `resolve`, and report each closure whose legs include a tie (`misfit` = closure error length, `length` = summed leg distance).
  - `next_prefix`: `cave_team::next_free_prefix(yours, <an id no trip has>)`.
  - `positions`: every station of both caves from the scratch survey's adjusted positions (x east, y north); when no tie is made, theirs are surveyed on their own and keep their own origin (the window offsets them).

- [ ] **Step 6: Implement `bring_in_actions(yours_after_merge, theirs, &Choices) -> Vec<Action>`.** `yours_after_merge` is yours with all their ops applied (the engine merges first, then asks for these). In order:
  1. `Create` `CaveFold` at `fold_id(cave_id)`; `Set` its four texts.
  2. For each tie: `Create` `StationTie` at `tie_id`; `Set` `TieStation`, `TieTo`, `TieFold`.
  3. If `prefix` is not empty: for each `NameClash` station of theirs where `rename_label(old, prefix)` is `Some(new)`, `Set StationLabel = new` (the `left` ones are not touched); for each `Kind::Trip` of theirs (ids from `theirs`), `Set TripPrefix = prefix`.
  4. For each `LabelOnly` with a station: `Set PhotoStation/NoteStation/LidarStation = Ref(Some(station))` and the label field to `Text("")`. This uses `theirs` to decide the station, so it is computed before renames change anything (the order of actions in one transaction does not matter for this: the decision is made on `theirs`).
  5. For each `SettingDiffers`: `Set SettingValue = yours` (re-set so it is later than theirs).
  6. For each `PatternDiffers`: new name `<name> from <device>` (a pattern name allows only letters, digits, spaces, - _ .; at most 40 characters, " 2", " 3", ... when taken); `Create` a `Pattern` at `cave_draw::patterns::pattern_id(kind, new_name)` with their `PatternKind`/`PatternDef` and the new `PatternName`; `Set PatternDef` of the shared id to yours; for each of their `Feature`s whose `FeatureStyle` names the old pattern (`cave_draw::patterns::pattern_style`), `Set FeatureStyle` with `pat:<new name>` in place of `pat:<name>` (keep the `;scale;density` tail).

- [ ] **Step 7: Implement `again_actions(yours_after_merge, theirs_new: &Document, fold: Id) -> Vec<Action>`.** Read the `CaveFold` record (`FoldPrefix`); compute `NameClash` and `LabelOnly` against `yours_after_merge` for stations and items of theirs that are not yet renamed or tied (their label still clashes with a station not in their tie group); produce steps 3 and 4 only. Nothing new: empty vec.

- [ ] **Step 8: Action tests.** Add tests that apply `bring_in_actions` to a merged document and assert: their A2..A11 read N2..N11; a clashing "Entrance" of theirs keeps its name and is the one `DuplicateLabel` left; their trip has `TripPrefix` "N"; the label-only photo has `PhotoStation` = their A5's id; the drawing scale reads yours; "Breakdown from Anas iPhone" exists with their def and their feature's style names it; `cave_doc::validate` reports no other `DuplicateLabel`. Add `bringing_in_twice_changes_nothing` (apply `bring_in_actions` again on the result: every `Set` equals the current value) and the convergence test from the Acceptance Criteria.

- [ ] **Step 9: Run** `cargo test -p cave-fold`, `cargo clippy -p cave-fold --all-targets -- -D warnings`, `cargo fmt -p cave-fold`, `cargo build --target wasm32-unknown-unknown -p cave-fold` → all clean. Add `-p cave-fold` to the wasm32 build line in `CLAUDE.md`.

- [ ] **Step 10: Commit**

```bash
git add Cargo.toml Cargo.lock CLAUDE.md crates/cave-fold
git commit -m "feat(fold): rules for bringing one cave into another"
```

---

### Task 4: cave-wasm doors and the `cave` scope

**Goal:** The engine can preview and perform a bring-in of a stored image, and answer which caves an image holds and whether it holds all of another.

**Files:**
- Modify: `crates/cave-wasm/src/filelog.rs` (`merge_report` at ~line 324)
- Create: `crates/cave-wasm/src/fold.rs`
- Modify: `crates/cave-wasm/src/lib.rs` (module, `#[wasm_bindgen]` doors, scope list), `crates/cave-wasm/Cargo.toml` (`cave-fold` dependency)
- Modify: `apps/web/src/lib/engine.ts` (`Scope`, wrappers)
- Test: `crates/cave-wasm/src/fold.rs` tests module

**Acceptance Criteria:**
- [ ] `bring_in_preview(image, ties_json)` returns the `Preview` as JSON and changes nothing (the log head and the document are the same before and after).
- [ ] `bring_in(image, choices_json)` refuses an image of this same cave ("that copy is this cave: sync it instead") and a cave needing a tie with none; otherwise adds all their transactions, people and actors (as `merge_report` does) and then one transaction labelled `Bring in <their name>` under scope `cave` holding `bring_in_actions`; returns `{added, touched}`.
- [ ] A later image of the same other cave, when this cave holds its `CaveFold`, goes through `bring_in_again(image)`: their new ops, then `again_actions` under scope `cave` (only when not empty).
- [ ] `fold_ids_of_image(image)` returns the `FoldCaveId` of every `CaveFold` in that image without opening it; `holds_all_of_image(image)` is true when every op hash of that image is in the open cave's log.
- [ ] `engine.undo('map')` after a bring-in does not undo it.
- [ ] Merge of a same-cave image still works and still refuses another cave (`NOT_THIS_CAVE`).

**Verify:** `cargo test -p cave-wasm fold` → pass; `cargo test -p cave-wasm` → all pass.

**Steps:**

- [ ] **Step 1: Split the merge.** In `filelog.rs`, move the body of `merge_report` after the cave-id check into:

```rust
/// Adds another copy's transactions, people and actors to the open cave's log and applies the ops this cave did not
/// have. The caller has decided the copy may come in (the same cave, or a cave the person is bringing in).
fn add_their_log(doc: &mut Document, theirs: &MemoryOpStore) -> Result<(u64, Vec<Op>), String> { /* the old body */ }
```

`merge_report` keeps its check and calls it. Add:

```rust
/// What `bring_in` answers for a copy of this very cave.
pub(crate) const SAME_CAVE: &str = "that copy is this cave: sync it instead";

/// Brings another cave's log into this one (the person chose to): everything of theirs, as `merge` would add it.
pub(crate) fn bring_in_log(doc: &mut Document, image: &str) -> Result<(u64, Vec<Op>, String), String> {
    let fail = |e: cave_oplog::OplogError| e.to_string();
    let theirs = MemoryOpStore::from_image(image).map_err(fail)?;
    block_on(cave_oplog::check_levels(&theirs)).map_err(fail)?;
    let their_id = block_on(theirs.meta("cave_id")).map_err(fail)?.unwrap_or_default();
    if !their_id.is_empty() && their_id == cave_id() { return Err(SAME_CAVE.into()); }
    let (added, ops) = add_their_log(doc, &theirs)?;
    Ok((added, ops, their_id))
}
```

- [ ] **Step 2: `fold.rs`.** Doors work on the open document `DOC` like `merge_image_report`:
  - `preview(doc, image, ties) -> Preview`: load their document from the image without touching the log (the same way `MemoryOpStore::from_image` + decode + apply builds a `Document`; reuse the loader `merge_report`'s caller or the shelf's preview uses; grep `fn doc_of_image` / `from_image` in `cave-wasm`), then `cave_fold::preview(doc, &theirs, ties)`.
  - `bring_in(doc, image, choices) -> (added, touched)`: build `theirs` document first; refuse `needs_tie`; `bring_in_log`; then `record_edit("cave", &format!("Bring in {}", choices.cave_name), cave_fold::bring_in_actions(doc, &theirs, &choices))` using the same function other doors use to record an edit (grep `fn record_edit` in `cave-wasm/src/lib.rs`).
  - `bring_in_again(doc, image)`: needs the open cave to hold `fold_id(their_id)`; `bring_in_log`; `again_actions`; record only when not empty.
  - `fold_ids_of_image(image) -> Vec<String>` and `holds_all_of_image(image) -> bool` (compare `op_hash` sets from `read_ops(0)` of both stores).

- [ ] **Step 3: Doors in `lib.rs`** (each `#[wasm_bindgen]`, JSON in and out, `"error: ..."` on failure, like `merge_image_report`):

```rust
/// What bringing the cave in `image` into the open cave would do, with the ties given (JSON `[{"theirs","yours"}]`). Changes nothing.
#[wasm_bindgen] pub fn bring_in_preview(image: &str, ties: &str) -> String { /* DOC.with -> fold::preview -> json */ }
/// Brings the cave in `image` into the open cave with the person's choices (JSON `cave_fold::Choices`).
#[wasm_bindgen] pub fn bring_in(image: &str, choices: &str) -> String { /* ... */ }
/// Brings a later file of a cave already brought in into the open cave.
#[wasm_bindgen] pub fn bring_in_again(image: &str) -> String { /* ... */ }
/// The ids of the caves the cave in `image` holds (its bring-in records), as JSON.
#[wasm_bindgen] pub fn fold_ids_of_image(image: &str) -> String { /* ... */ }
/// Whether the open cave holds every change of the cave in `image`.
#[wasm_bindgen] pub fn holds_all_of_image(image: &str) -> bool { /* ... */ }
```

Add `"cave"` wherever `cave-wasm` lists the scopes it accepts (grep `"cavers"` in `crates/cave-wasm/src`).

- [ ] **Step 4: Tests** in `fold.rs`: build two caves with the test helpers `filelog`'s tests use (two different `cave_id`s), take their images, and assert each Acceptance Criterion: preview leaves `head()` unchanged; bring-in of a same-id image errors with `SAME_CAVE`; after bring-in the log has their ops (by hash) and one more transaction with scope `cave`; undo with scope `map` changes nothing; `bring_in_again` with a later image adds the new ops and renames a new clashing station; `fold_ids_of_image` of the result's image lists their id; `holds_all_of_image(their image)` is true after bring-in, false before.

- [ ] **Step 5: Web wrappers** in `apps/web/src/lib/engine.ts`: add `'cave'` to `Scope` (with a comment: "the bring-in; no panel undoes it"), import the five doors, and add:

```ts
  /** What bringing the cave in `image` in would do (crates/cave-fold `Preview`). Changes nothing. */
  bringInPreview: (image: string, ties: BringInTie[]): BringInPreview | { error: string } => {
    const r = bring_in_preview(image, JSON.stringify(ties));
    return r.startsWith('error:') ? { error: r.replace(/^error: /, '') } : (JSON.parse(r) as BringInPreview);
  },
  /** Brings the cave in `image` into the open cave. */
  bringIn: (image: string, choices: BringInChoices): { ok: true; added: number; touched: Touched[] } | { ok: false; error: string } => {
    const r = bring_in(image, JSON.stringify(choices));
    return r.startsWith('error:') ? { ok: false, error: r.replace(/^error: /, '') } : { ok: true, ...(JSON.parse(r) as { added: number; touched: Touched[] }) };
  },
  /** Brings a later file of a cave already brought in. */
  bringInAgain: (image: string): { ok: true; added: number; touched: Touched[] } | { ok: false; error: string } => {
    const r = bring_in_again(image);
    return r.startsWith('error:') ? { ok: false, error: r.replace(/^error: /, '') } : { ok: true, ...(JSON.parse(r) as { added: number; touched: Touched[] }) };
  },
  /** The ids of the caves the cave in `image` holds. */
  foldIdsOf: (image: string): string[] => JSON.parse(fold_ids_of_image(image)),
  /** Whether the open cave holds every change of the cave in `image`. */
  holdsAllOf: (image: string): boolean => holds_all_of_image(image),
```

with types `BringInTie`, `BringInChoices`, `BringInPreview`, `BringInClash` mirroring the Rust ones (snake_case keys as serde writes them).

- [ ] **Step 6: Run** `cargo test -p cave-wasm`, `cargo clippy -p cave-wasm --all-targets -- -D warnings`, `cargo fmt -p cave-wasm`, `cd apps/web && npx svelte-check` → clean.

- [ ] **Step 7: Commit**

```bash
git add crates/cave-wasm apps/web/src/lib/engine.ts
git commit -m "feat(wasm): bring-in doors and the cave scope"
```

---

### Task 5: Browser-free rules (lib/bring-in.ts)

**Goal:** The web app's rules that need no browser: the folded-cave index, result lines, and the prefix check, with a node check.

**Files:**
- Create: `apps/web/src/lib/bring-in.ts`
- Create: `apps/web/tests/bringin.check.ts`
- Modify: `apps/web/package.json` (`test:bringin`, and add it to `test`)

**Acceptance Criteria:**
- [ ] `readFolded(store, theirId)` / `writeFolded(store, theirId, { into, name, from })` keep the index under `cavecad.folded:<caveId>`; a missing or broken entry reads `null`.
- [ ] `broughtInLine({ theirName, yourName, stations, tied, renamed, prefix, trips, photos, clips, notes, from })` gives exactly "Brought Pitfall Cave (from Ana's iPhone) into Pitfall Cave: 11 stations (2 tied, 10 renamed N2 to N11), 1 trip, 4 photos, 1 clip, 2 voice notes. Ana's iPhone gets this cave at its next sync." for the mockup's numbers, and drops zero counts.
- [ ] `againLine(from, theirName, yourName, changes)` gives "Ana's iPhone sent more of its own Pitfall Cave (3 changes); it went into Pitfall Cave."
- [ ] `replaceQuestion(name, from)` gives "Replace your Pitfall Cave with the one from Nathan's Mac? Everything of yours is in it."
- [ ] `checkBringInPrefix(p)` accepts 1 to 8 letters (`cave_team::MAX_PREFIX`), upper-cases, refuses digits and empty with a sentence.

**Verify:** `cd apps/web && npm run test:bringin` → "bringin: all checks passed".

**Steps:**

- [ ] **Step 1: Write the check** (`tests/bringin.check.ts`, same style as `tests/syncholdings.check.ts`):

```ts
import assert from 'node:assert/strict';
import { readFolded, writeFolded, broughtInLine, againLine, replaceQuestion, checkBringInPrefix } from '../src/lib/bring-in.ts';

const mem = new Map<string, string>();
const store = { getItem: (k: string) => mem.get(k) ?? null, setItem: (k: string, v: string) => void mem.set(k, v), removeItem: (k: string) => void mem.delete(k) };
assert.equal(readFolded(store, 'b'), null);
writeFolded(store, 'b', { into: 'shelf-a', name: 'Pitfall Cave', from: "Ana's iPhone" });
assert.deepEqual(readFolded(store, 'b'), { into: 'shelf-a', name: 'Pitfall Cave', from: "Ana's iPhone" });
mem.set('cavecad.folded:x', '{broken');
assert.equal(readFolded(store, 'x'), null);

assert.equal(
  broughtInLine({ theirName: "Pitfall Cave (from Ana's iPhone)", yourName: 'Pitfall Cave', stations: 11, tied: 2, renamed: ['N2', 'N11'], renamedCount: 10, trips: 1, photos: 4, clips: 1, notes: 2, from: "Ana's iPhone" }),
  "Brought Pitfall Cave (from Ana's iPhone) into Pitfall Cave: 11 stations (2 tied, 10 renamed N2 to N11), 1 trip, 4 photos, 1 clip, 2 voice notes. Ana's iPhone gets this cave at its next sync.",
);
assert.equal(
  broughtInLine({ theirName: 'X', yourName: 'Y', stations: 0, tied: 0, renamed: [], renamedCount: 0, trips: 0, photos: 3, clips: 0, notes: 0, from: 'Phone' }),
  'Brought X into Y: 3 photos. Phone gets this cave at its next sync.',
);
assert.equal(againLine("Ana's iPhone", 'Pitfall Cave', 'Pitfall Cave', 3), "Ana's iPhone sent more of its own Pitfall Cave (3 changes); it went into Pitfall Cave.");
assert.equal(replaceQuestion('Pitfall Cave', "Nathan's Mac"), "Replace your Pitfall Cave with the one from Nathan's Mac? Everything of yours is in it.");
assert.deepEqual(checkBringInPrefix(' n '), { ok: true, prefix: 'N' });
assert.equal(checkBringInPrefix('').ok, false);
assert.equal(checkBringInPrefix('N2').ok, false);
assert.equal(checkBringInPrefix('ABCDEFGHI').ok, false);
console.log('bringin: all checks passed');
```

- [ ] **Step 2: Run** `node --experimental-strip-types tests/bringin.check.ts` → FAIL (module missing).

- [ ] **Step 3: Implement `src/lib/bring-in.ts`:**

```ts
/**
 * Bringing one cave into another, the parts that need no browser: which shelf cave a cave brought in went into (kept on
 * this device), and what the window and the result lines say. Spec: Part B "Bringing one cave into another".
 */
import type { KeyValueStorage } from './sync-holdings.ts';

/** Where a cave brought in went, on this device. */
export interface Folded { into: string; name: string; from: string }

const foldedKey = (caveId: string): string => `cavecad.folded:${caveId}`;

/** The shelf cave the cave `caveId` was brought into, or null. */
export function readFolded(store: KeyValueStorage | null, caveId: string): Folded | null {
  try {
    const v = store?.getItem(foldedKey(caveId));
    if (!v) return null;
    const f = JSON.parse(v) as Folded;
    return typeof f?.into === 'string' && f.into ? f : null;
  } catch {
    return null;
  }
}

/** Keeps where the cave `caveId` was brought into. False when nothing was kept. */
export function writeFolded(store: KeyValueStorage | null, caveId: string, f: Folded): boolean {
  try {
    store?.setItem(foldedKey(caveId), JSON.stringify(f));
    return !!store;
  } catch {
    return false;
  }
}

const n = (k: number, one: string, many = `${one}s`): string => `${k} ${k === 1 ? one : many}`;

/** The result line after a bring-in. `renamed` is the first and last new name; zero counts are left out. */
export function broughtInLine(o: { theirName: string; yourName: string; stations: number; tied: number; renamed: string[]; renamedCount: number; trips: number; photos: number; clips: number; notes: number; from: string }): string {
  const parts: string[] = [];
  if (o.stations) {
    const how = [o.tied ? `${o.tied} tied` : '', o.renamedCount ? `${o.renamedCount} renamed ${o.renamed[0]} to ${o.renamed[o.renamed.length - 1]}` : ''].filter(Boolean).join(', ');
    parts.push(how ? `${n(o.stations, 'station')} (${how})` : n(o.stations, 'station'));
  }
  if (o.trips) parts.push(n(o.trips, 'trip'));
  if (o.photos) parts.push(n(o.photos, 'photo'));
  if (o.clips) parts.push(n(o.clips, 'clip'));
  if (o.notes) parts.push(n(o.notes, 'voice note'));
  return `Brought ${o.theirName} into ${o.yourName}: ${parts.join(', ')}. ${o.from} gets this cave at its next sync.`;
}

/** The result line when a later sync file of a cave brought in went into yours. */
export const againLine = (from: string, theirName: string, yourName: string, changes: number): string =>
  `${from} sent more of its own ${theirName} (${n(changes, 'change')}); it went into ${yourName}.`;

/** What the phone asks when the cave it gets holds the phone's own copy. */
export const replaceQuestion = (name: string, from: string): string => `Replace your ${name} with the one from ${from}? Everything of yours is in it.`;

/** The prefix for clashing station names: 1 to 8 letters. */
export function checkBringInPrefix(p: string): { ok: true; prefix: string } | { ok: false; why: string } {
  const prefix = p.trim().toUpperCase();
  if (!prefix) return { ok: false, why: 'Type a prefix of one or more letters.' };
  if (!/^[A-Z]+$/.test(prefix)) return { ok: false, why: 'A prefix is letters only (A to Z).' };
  if (prefix.length > 8) return { ok: false, why: 'A prefix is at most 8 letters.' };
  return { ok: true, prefix };
}
```

(If `KeyValueStorage` is not exported from `sync-holdings.ts`, import it from where it is defined.)

- [ ] **Step 4: Run** `npm run test:bringin` → passes. Add `"test:bringin": "node --experimental-strip-types tests/bringin.check.ts"` and `&& npm run test:bringin` at the end of `test`.

- [ ] **Step 5: Commit**

```bash
git add apps/web/src/lib/bring-in.ts apps/web/tests/bringin.check.ts apps/web/package.json
git commit -m "feat(web): bring-in rules, index and result lines"
```

---

### Task 6: The flow (lib/bring-in.svelte.ts) and sync routing

**Goal:** The app can run a bring-in from a shelf copy, keep an earlier copy for Undo bring-in, move the copy to the Trash, and send later sync files of that cave into yours.

**Files:**
- Create: `apps/web/src/lib/bring-in.svelte.ts`
- Modify: `apps/web/src/lib/handoff-flow.ts` (`syncFromBytes`, ~line 318)
- Modify: `apps/web/src/lib/handoff.ts` (`SyncSummary`: `bringIn?: { copyId: string; into: string }`, `again?: ...`; the same-name line's button)
- Modify: shelf record type (where `shelf.records` entries are defined; grep `interface ShelfRecord` / `records:` in `lib/caves.ts`): optional `bringInUndo?: { copyId: string; theirCaveId: string; theirName: string; earlierCopy: string; headAfter: string }` on YOUR cave's record

**Acceptance Criteria:**
- [ ] `bringIn.open(copyShelfId)` opens the window state: `theirs` = the copy's image and name, `yours` = the shelf cave whose name the copy carries (`ownCaveName`'s base), preview loaded with suggested ties.
- [ ] `bringIn.run()`: opens yours, keeps an earlier copy named "Before bringing in <their name>" (the shelf's earlier-copy store), calls `engine.bringIn`, keeps the cave, writes their package files through the existing `keepFiles` (their files, `from` = their device), writes the folded index, moves the copy to the shelf's Trash, sets `bringInUndo` on yours, shows `broughtInLine` with an Undo button.
- [ ] `bringIn.undo(yoursShelfId)`: when yours' head is still `bringInUndo.headAfter`, puts the earlier copy back, brings the copy back from the Trash, clears `bringInUndo` and the folded index; else says "Pitfall Cave changed since; its earlier copies are in the shelf's history." and changes nothing. Any later change to yours clears `bringInUndo` (the menu item goes away).
- [ ] In `syncFromBytes`: a sync file whose cave id has a folded index entry opens that target and calls `engine.bringInAgain`; the line is `againLine`. A same-name new cave's summary carries `bringIn: { copyId, into }` so the result line shows **Bring it into <name>…**.
- [ ] Every device learns the folded index from the cave itself (Nathan, 2026-12-12: phones never bring in, but in-cave phone-to-phone sync must not duplicate): whenever a cave is kept on the shelf after a sync, an open or a bring-in, for each id in `engine.foldIdsOf(<its file image>)` with no index entry, `writeFolded(deviceStore(), id, { into: <that shelf id>, name, from: '' })`. So a phone that got the real cave, then gets the old copy's file from another phone in the cave, brings it in with `bringInAgain` instead of adding "(from …)". A check in `tests/bringin.check.ts` covers the pure part (`foldedToLearn(foldIds, shelfId, name, store)` returns only ids not yet indexed).

**Verify:** `cd apps/web && npx svelte-check && npm run test:handoff && npm run test:bringin` → clean; then the manual run in Task 7.

**Steps:**

- [ ] **Step 1: State module.** `bring-in.svelte.ts` exports one `$state` object and functions:

```ts
/** The bring-in window: which cave comes into which, the ties, the prefix and the preview. Null when closed. */
export const bringIn = $state<{
  win: null | { copyId: string; theirs: { id: string; name: string; image: string; from: string }; yours: { id: string; name: string }; ties: BringInTie[]; prefix: string; keepBoth: boolean; step: 0 | 1 | 2; preview: BringInPreview | null; busy: boolean; problem: string };
}>({ win: null });
```

Functions: `openBringIn(copyId)`, `addTie(t)`, `removeTie(i)`, `setPrefix(p)`, `setKeepBoth(b)`, `refreshPreview()` (calls `engine.bringInPreview` with the open cave = yours; opening yours uses `openKept(yours.id)` as `syncFromBytes` does), `runBringIn()`, `undoBringIn(yoursId)`, `closeBringIn()`. The copy's image comes from the shelf's stored bytes (the same reader `openKept` uses; grep `readKeptBytes` / `shelfBytes` in `lib/caves.ts`) turned into the image with `cavefile.ts`.

- [ ] **Step 2: `runBringIn`** in this order: `await flush()`; open yours; `keepEarlierCopy(yours.id, \`Before bringing in ${theirs.name}\`)` (grep `storage-guard.ts` and `lib/caves.ts` for the function that writes an earlier copy; if earlier copies are only made on a timer, add a named one beside them, kept until the next bring-in or Undo); `engine.bringIn(image, { cave_id, cave_name, from_device, ties, prefix: keepBoth ? '' : prefix })`; `storeOpenCave()`; `keepFiles(yours.id, theirSyncLike, from)`; `writeFolded(deviceStore(), theirCaveId, { into: yours.id, name: yours.name, from })`; move the copy's record to the shelf's Trash (the existing move-to-Trash function); set yours' `bringInUndo = { copyId, theirCaveId, theirName, earlierCopy, headAfter: engine.head() }`; show the line (`broughtInLine`) with an Undo button (`undoBringIn(yours.id)`) through the same result display `syncFromBytes` uses; `closeBringIn()`. Where the shelf stores a cave after an edit, clear `bringInUndo` when the head differs from `headAfter`.

- [ ] **Step 3: Routing in `syncFromBytes`.** Before `const rec = await shelfCaveWithId(sync.caveId);`:

```ts
  const folded = readFolded(deviceStore(), sync.caveId);
  if (folded) return syncIntoFolded(name, sync, folded, tail);
```

`syncIntoFolded` opens `folded.into` (`openKept`), calls `engine.bringInAgain(sync.bundle.image)`, keeps the cave, keeps files, and returns a `SyncResult` whose line is `againLine(from, sync.manifest?.cave_name ?? folded.name, folded.name, r.added)`. In the `own.clash` branch, after the new cave is stored, set `summary.bringIn = { copyId: shelf.currentId, into: <the shelf id of the same-name cave> }`.

- [ ] **Step 4: Result line button.** Where the sync result is shown (grep `sync-result.svelte.ts` and the component that renders `SyncResult`), when `bringIn` is set show a button "Bring it into <name>…" that calls `openBringIn(copyId)`.

- [ ] **Step 5: Run** `npx svelte-check`, `npm run test:handoff`, `npm run test:bringin` → clean.

- [ ] **Step 6: Commit**

```bash
git add apps/web/src/lib
git commit -m "feat(web): bring-in flow, undo, and later files of a cave brought in"
```

---

### Task 7: The window

**Goal:** The three-step window as in the mockup, reachable from the sync result line and the copy's shelf menu, on desktop and web.

**Files:**
- Create: `apps/web/src/components/BringInWindow.svelte`, `apps/web/src/components/BringInPlan.svelte`
- Modify: `apps/web/src/components/CaveShelf.svelte` (menu item "Bring into <name>…" on a copy whose name ends in "(from …)" and whose base name is on the shelf; "Undo bring-in of <their name>" on a cave with `bringInUndo`)
- Modify: the app root that mounts dialogs (grep where another modal such as `AliasEditor` or the repair bench is mounted) to mount `BringInWindow` when `bringIn.win` is set

**Acceptance Criteria:**
- [ ] Step 1 shows both caves' counts side by side (no Swap); Next goes to step 2.
- [ ] Step 2 shows the plan of yours (solid) and theirs (dashed, beside yours) until a tie exists, then theirs in place; suggested ties listed with a Tie button; clicking one of theirs then one of yours adds a tie (picks go through `PaneSnap.pick`, so station snap works); each tie can be removed; loops show "Loop closes: … m apart over … m (…%)"; Next is disabled with "Tie at least one station" while `needs_tie`.
- [ ] Step 3 lists every clash with its outcome text from the spec; the name clash has the two choices and the prefix field (`checkBringInPrefix` error shown under it) and names the ones left as is ("Entrance stays a shared name"); a small plan beside it shows the renamed labels; **Bring in** runs `runBringIn`.
- [ ] Escape and Cancel close the window with nothing changed.
- [ ] The window is not offered on the phone layout.
- [ ] Checked on Pitfall Cave (a copy with another id, made with the harness) and on Plumbline Pit (a tie at a pitch: the plan draws theirs in place and no bearing is invented).

**Verify:** `cd apps/web && npx svelte-check` → clean; manual run below with screenshots.

**Steps:**

- [ ] **Step 1: `BringInPlan.svelte`** draws an SVG plan from the engine's scene data for each cave (`Preview.positions` from Task 3; before a tie, theirs are drawn offset by the bounding-box width of yours plus a margin). Station dots are clickable; the component emits `pick(id, theirs)`. Colours: yours the accent, theirs `--theirs` (`#d9480f`), tie rings `--ok`.

- [ ] **Step 2: `BringInWindow.svelte`** follows the mockup's markup (`.win`, `.steps`, `.side`, `.clash`) with the app's tokens from `app.css`; text exactly as in the mockup and spec. Step 2's side list: suggested ties (dashed) with "Tie", made ties (green) with "×". Step 3's list: one card per clash kind, in this order: names, settings, label-only, patterns, cavers, files (files come from the sync file plan's `conflicting` for their package; when none, the card is not shown).

- [ ] **Step 3: Shelf.** In `CaveShelf.svelte`'s per-cave menu add `{ label: \`Bring into ${base}…\`, run: () => openBringIn(rec.id) }` where `base` is the name without its "(from …)" tail and a shelf cave of that name exists. A record with `bringInUndo` gets `{ label: \`Undo bring-in of ${rec.bringInUndo.theirName}\`, run: () => undoBringIn(rec.id) }`.

- [ ] **Step 4: Manual run.** `cd apps/web && npm run dev`; open Pitfall Cave; in the console, make a copy of Pitfall Cave with a new cave id and a short survey from A1 (use `npm run harness` on a fresh cave named "Pitfall Cave", survey A1→A2→A3, sync file out, then sync it into the dev app). Walk the window: suggested A1=A1, tie, clash list, prefix N, Bring in. Check: the Map shows theirs joined at A1; Stations table shows N2, N3 and no shared-name marks; the copy is in the shelf's Trash; Undo (result line, then again from the shelf menu after a second bring-in) restores Pitfall Cave and the copy; an edit after a bring-in removes the menu item; sync the same file again: "went into" line. Repeat with Plumbline Pit. Take screenshots of each step for the PR.

- [ ] **Step 5: Commit**

```bash
git add apps/web/src/components apps/web/src/App.svelte
git commit -m "feat(web): bring-in window and shelf states"
```

(Use the real root file name found in Step 3's grep.)

---

### Task 8: The phone gets the result

**Goal:** A phone whose own cave was brought in replaces it with the real cave when it next syncs, after asking.

**Files:**
- Modify: `apps/web/src/lib/handoff-flow.ts` (`syncFromBytes`, the `else` branch for a cave not on the shelf)
- Test: `apps/web/tests/handoff.check.ts` (the decision function)

**Acceptance Criteria:**
- [ ] A pure function `replaceTarget(foldIds: string[], shelf: { id: string; caveId: string }[]): string | null` returns the shelf id of a cave whose cave id the incoming cave holds; checked in `handoff.check.ts`.
- [ ] When it finds one, the phone asks `replaceQuestion(name, from)`. On yes: the incoming cave is added as `<name>` (not "(from …)"), opened, the phone's own copy's image is brought in with `engine.bringInAgain` (anything of its own not yet in it), the cave is kept, and the own copy goes to the shelf's Trash. On no: the old behaviour (added as its own cave "(from …)").
- [ ] When `engine.holdsAllOf(ownImage)` is true the bring-in-again step is skipped.

**Verify:** `cd apps/web && npm run test:handoff && npx svelte-check` → clean; run in the iOS simulator (not Safari): sync the desktop's cave into the phone app holding its own copy, answer yes, check the phone's shelf shows one Pitfall Cave with the desktop's stations and its own.

**Steps:**

- [ ] **Step 1: Test** in `tests/handoff.check.ts`:

```ts
assert.equal(replaceTarget(['b-id'], [{ id: 's1', caveId: 'a-id' }, { id: 's2', caveId: 'b-id' }]), 's2');
assert.equal(replaceTarget([], [{ id: 's1', caveId: 'a-id' }]), null);
```

- [ ] **Step 2: Implement** `replaceTarget` in `lib/handoff.ts` (browser-free), and in `syncFromBytes`'s new-cave branch, before `ownCaveName`: `const target = replaceTarget(engine.foldIdsOf(sync.bundle.image), shelfCaveIds())` and the ask (the app's confirm sheet used by `confirmDiscard`'s neighbours on the phone).

- [ ] **Step 3: Run** checks and the simulator run (build the Tauri iOS app; never Safari).

- [ ] **Step 4: Commit**

```bash
git add apps/web/src/lib apps/web/tests/handoff.check.ts
git commit -m "feat(sync): a phone replaces its own copy once it was brought in"
```

---

### Task 9: Handbook page with its clip

**Goal:** A handbook page "Bring one cave into another" with an animation of the flow.

**Files:**
- Create: `apps/web/src/handbook/pages/bring-cave-in.md`
- Modify: the handbook index (grep where `survey.md` is listed in `apps/web/src/handbook`)
- Create: the page's clip with the handbook clip tool (`lib/handbook-clip.ts`; follow how an existing process page records its clip)

**Acceptance Criteria:**
- [ ] The page explains when it happens, the three steps, what happens to the copy, and the phone question, in the spec's words.
- [ ] The clip shows the window's three steps on Pitfall Cave.
- [ ] `npm run test:handbook` passes.

**Verify:** `cd apps/web && npm run test:handbook` → passes; the page opens in the app's handbook with its clip playing.

**Steps:**

- [ ] **Step 1:** Write the page from the spec section.
- [ ] **Step 2:** Record the clip with the same tool and settings the newest process page used.
- [ ] **Step 3:** Run `npm run test:handbook`.
- [ ] **Step 4: Commit**

```bash
git add apps/web/src/handbook
git commit -m "docs(handbook): bring one cave into another"
```

---

### Task 10: Index and full checks

**Goal:** The code index is current and every hand-run check passes.

**Files:**
- Modify: `docs/CODE-INDEX.md` (regenerated)

**Acceptance Criteria:**
- [ ] `python3 tools/make_code_index.py --check` passes.
- [ ] `cargo fmt --check` on the changed crates, `cargo clippy --all-targets -- -D warnings`, `cargo test`, the wasm32 build line from `CLAUDE.md` (with `-p cave-fold`), and `npx svelte-check` and `npm test` in `apps/web` all pass.

**Verify:** the commands above → all succeed.

**Steps:**

- [ ] **Step 1:** `python3 tools/make_code_index.py`
- [ ] **Step 2:** Run every check listed; fix what fails.
- [ ] **Step 3: Commit**

```bash
git add docs/CODE-INDEX.md
git commit -m "chore: code index for bring-in"
```
