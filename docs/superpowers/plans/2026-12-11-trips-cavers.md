# Trips, Teams and Cavers Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers-extended-cc:subagent-driven-development (recommended) or superpowers-extended-cc:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** A cave keeps a list of the cavers who worked on it; each trip has a team of those cavers (typed as chips, with suggestions from this cave and from the other caves on this device), a starting station and a station prefix, set up on the phone or the desktop; with a prefix the next-station suggestion counts `B1`, `B2`, ... so teams that sync into one cave never hand out the same names; a Cavers view lists everyone, with Merge for a misspelt name.

**Architecture:** Two new kinds of authored object in `cave-doc` (`Caver`, `TripMember`) and two new trip fields (`TripPrefix`, `TripStartStation`); a new entity needs no file change. A new wasm32-safe core crate, `crates/cave-team`, holds every rule (name key, ids from names, the import split, add/remove/role, rename, note, Merge, the contributors list, prefix checks and clashes) as functions that return ordinary `Action`s, so team edits merge, sync and undo like any edit. `cave-notebook` gains the prefixed next-name rule (`suggest_next_prefixed`) and shows prefix, start and team on the page; `cave-session` (the phone's Survey) follows the prefix and start; `cave-formats` makes cavers on import and writes members' names on export. `cave-wasm/src/team.rs` holds the doors. In the web app: engine bindings with a `cavers` undo scope, a device-wide caver index in IndexedDB (`lib/caver-index.ts`, pure ranking tested in Node), a chip `TeamField`, one `TripSheet` for phone and desktop, the caver subject in the property registry, and a dockable Cavers panel that is also a view of the phone's Notebook tab.

**Tech Stack:** Rust 2024 (cave-doc, cave-team, cave-notebook, cave-session, cave-formats, cave-wasm), wasm-bindgen, Svelte 5 runes, TypeScript checks under `node --experimental-strip-types`, IndexedDB.

**User decisions (already made):**
- The cave keeps a list of cavers who worked on it.
- Typing a team member suggests known names: this cave's cavers first, then cavers from the other caves on this device.
- Trips and teams can be set up on the phone or the desktop.
- A station prefix per trip, so teams never hand out the same station names.
- Several teams may sync into one cave.

---

## Prerequisites

This is Part E of `docs/superpowers/specs/2026-12-11-photos-handoff-big-design.md` and comes after Part A (`docs/superpowers/plans/2026-12-11-station-photos.md`) and Part B (`docs/superpowers/plans/2026-12-11-cave-handoff.md`), as the spec's order of work says. Anchors below name what those plans add (`Kind::Photo`, `Field::PhotoSize`, `Scope` `'photos'`, `GROUPS` `'Photo'`, `NotebookView` `'photos'`, `photoStationProp`, `-p cave-photo`). Where Part A is not merged yet, the anchor in brackets applies instead (for example "after `Photo,` [else after `Setting,`]"). Nothing in this plan needs Part B's code to build; the by-hand check (Task 12) uses Part B's Sync to phone / Sync from phone.

## Deviations from spec

1. **The phone's next station is suggested in Rust, not by `suggestNext`.** `suggestNext` in `lib/notebook.ts` serves only the desktop Notebook; the phone's Survey asks `cave_session::rules::advance`, which calls `cave_notebook::suggest_next`. The prefix is honoured in both: a new `cave_notebook::suggest_next_prefixed`, a `prefix` on `SessionState` read from the trip, and `suggestNext(from, taken, prefix)` in TypeScript (same rule, both tested).
2. **A new trip field, `TripStartStation` (Ref to a station).** The spec's trip sheet has a starting station, but no field held it (`cave.tripFrom` in the web app is memory only), so a trip planned on the desktop ("from A7") could not reach the phone. The phone's Survey and the desktop Notebook start an empty trip's page there.
3. **Older trips keep their written team.** A trip with `TripTeam` text and no members (an older cave, a file imported before this change) shows the written names as grey chips (`Member.written`); its first team edit turns them into cavers and members (`cave_team::import_team`), so no name is lost. Team edits also rewrite `TripTeam` (the names joined with ", "), so an older CaveCAD still reads the team. `TripTeam` keeps its meaning; exports use `cave_team::team_text` (the written text while it names exactly the members, the members' names otherwise).
4. **Prefix rules (not in the spec):** letters, digits, `-` and `_`, at most 8 characters, not ending in a digit (`B2` would read as `B` + 2); clashes compare without case. The clash warning shows on the trip sheet on both phone and desktop (the spec names the phone; the sheet is shared).
5. **Trip settings stay out of the property registry.** A trip is not a selectable object (no subject type, no picks); its name, date and team already live in the Notebook's trip header. Prefix and start join them in the trip sheet. The caver, which is listed and picked in the Cavers view, is a registry subject.
6. **A caver's note is its Note.** Every object has exactly one Note (`lib/note-prop.ts`, `applies: () => true`), as the station-photos plan did for captions; `caver.name` is the caver's other property, in a new `Caver` group.
7. **The Cavers view keeps its own picks** (not `cave.picks`: a caver is not on the map), and shows the picked cavers' properties with `CommonProps` inside the panel.
8. **A Handbook page `cavers`** is required: `tests/handbook.check.ts` wants a page for every panel and `tests/capabilities.check.ts` wants the panel and page classified (`FREE_PANELS`, `FREE_HANDBOOK`). The Notebook page gains a short section on the trip sheet and prefix.
9. **Removing a trip removes its members** (`cave_notebook::remove_trip`), so no member points at a deleted trip; the cavers stay.
10. **Editors come from the people table plus the person editing now** (`filelog::editor_names`): the table is only written when the cave is saved, so a cave opened fresh would otherwise list nobody as "edited".

---

## File structure

| File | Job |
| --- | --- |
| Modify `crates/cave-doc/src/field.rs` | `Kind::Caver`, `Kind::TripMember`; fields `CaverName`, `CaverNote`, `MemberTrip`, `MemberCaver`, `MemberRole`, `TripPrefix`, `TripStartStation`. |
| Modify `crates/cave-doc/src/check.rs` | The new references are checked (`MemberTrip`, `MemberCaver`, `TripStartStation`). |
| Modify `crates/cave-doc/tests/field-names.lock` | Seven new permanent names. |
| Modify `crates/cave-doc/tests/convergence.rs` | Team ops converge in any order; a place of a removed caver is reported. |
| Create `crates/cave-team/Cargo.toml` | The new core crate. |
| Create `crates/cave-team/src/lib.rs` | All team rules and their unit tests. |
| Create `crates/cave-team/tests/convergence.rs` | Two-device convergence: same caver, different members, Merge in any order. |
| Modify `CLAUDE.md` | `-p cave-team` on the wasm32 build line; one sentence on cavers in the cave-file section. |
| Modify `crates/cave-notebook/Cargo.toml` | Depends on `cave-team`. |
| Modify `crates/cave-notebook/src/live.rs` | `suggest_next_prefixed`. |
| Modify `crates/cave-notebook/src/lib.rs` | Re-export it. |
| Modify `crates/cave-notebook/src/page.rs` | `Page` gains `prefix`, `start`, `start_label`; `team` from `cave_team::team_text`. |
| Modify `crates/cave-notebook/src/edit.rs` | `remove_trip` removes the trip's members. |
| Modify `crates/cave-notebook/tests/live.rs` | Prefix cases. |
| Create `crates/cave-notebook/tests/teams.rs` | Page fields, trip removal, two teams from one tie-in synced in every order. |
| Modify `crates/cave-session/src/rules.rs` | `SessionState.prefix`; `advance` uses it. |
| Modify `crates/cave-session/src/session.rs` | `sync_to_trip` reads prefix and start; refreshes the prefix on the same trip. |
| Modify `crates/cave-session/tests/session.rs` | A prefixed trip from a tie-in. |
| Modify `crates/cave-formats/Cargo.toml` | Depends on `cave-team`. |
| Modify `crates/cave-formats/src/document.rs` | Import makes cavers and members; export writes `team_text`. |
| Modify `crates/cave-wasm/Cargo.toml` | Depends on `cave-team`. |
| Create `crates/cave-wasm/src/team.rs` | Doors: team, cavers list, add/remove/role, rename, note, merge, prefix, start, clashes; tests. |
| Modify `crates/cave-wasm/src/lib.rs` | `mod team;`. |
| Modify `crates/cave-wasm/src/filelog.rs` | `editor_names()`. |
| Modify `apps/web/src/lib/engine.ts` | `Scope` gains `cavers`; `TeamMember`, `CaverRow`; eleven methods. |
| Modify `apps/web/src/lib/readonly.ts` | The new methods classified as reads or writes. |
| Modify `apps/web/src/lib/notebook.ts` | `NotebookPage` fields; `suggestNext` with a prefix. |
| Modify `apps/web/tests/notebook.check.ts` | Prefix cases. |
| Modify `apps/web/src/panels/NotebookPanel.svelte` | Prefix and start in the next suggestion; Team as chips; Trip settings button; New trip opens the sheet. |
| Create `apps/web/src/lib/caver-index.ts` | Device-wide caver index (IndexedDB) and the pure ranking. |
| Create `apps/web/tests/caverindex.check.ts` | Ranking and index-entry checks. |
| Modify `apps/web/package.json` | `test:caverindex`, and in `test`. |
| Modify `apps/web/src/lib/shelf.svelte.ts` | The index is written on every save and dropped when a cave is forgotten. |
| Create `apps/web/src/components/TeamField.svelte` | The chip Team field with suggestions. |
| Create `apps/web/src/lib/trip-sheet.svelte.ts` | Which trip's sheet is open. |
| Create `apps/web/src/components/TripSheet.svelte` | Name, date, team, start, prefix, clash warning. |
| Modify `apps/web/src/App.svelte` | Mounts `TripSheet`. |
| Modify `apps/web/src/components/PhoneSurveyMore.svelte` | New trip / Edit trip under the Trip picker. |
| Modify `apps/web/src/lib/caves.ts` | A started trip records its start station and opens the sheet. |
| Modify `apps/web/src/lib/properties.ts` | `SubjectType` `caver`; `GROUPS` `Caver`. |
| Modify `apps/web/src/lib/note-prop.ts` | A caver's Note is its note. |
| Create `apps/web/src/lib/caver-props.ts` | `caver.name`. |
| Modify `apps/web/src/lib/property-defs.ts` | `CaverSubject`, `PROPERTIES`, `loadSubjects({cavers})`. |
| Modify `apps/web/src/components/CommonProps.svelte` | A caver's changes go to the `cavers` history. |
| Modify `apps/web/tests/properties.check.ts` | Caver cases. |
| Create `apps/web/src/panels/CaversPanel.svelte` | The Cavers view, Merge, own Undo. |
| Modify `apps/web/src/lib/workspace.svelte.ts` | `cavers` in `PANELS`. |
| Modify `apps/web/src/lib/capabilities.ts` | `cavers` free. |
| Modify `apps/web/src/lib/phone.svelte.ts` | `NotebookView` `cavers`; `PANEL_TO_TAB.cavers`. |
| Modify `apps/web/src/components/PhoneNotebook.svelte` | Fourth segment: Cavers. |
| Create `apps/web/src/handbook/pages/cavers.md` | Handbook page. |
| Modify `apps/web/src/handbook/pages/notebook.md` | Trip sheet and prefix. |
| Modify `apps/web/src/handbook/index.json` | Page entry. |
| Create `apps/web/src/handbook/shots/cavers.png`; Modify `apps/web/src/handbook/shots.json` | Screenshot (by `tools/handbook-shots.mjs`). |
| Modify `docs/CODE-INDEX.md` | Regenerated after each Rust task. |

---

### Task 1: Caver, TripMember and the trip fields in cave-doc

**Goal:** The cave knows two new kinds of authored object, `Caver` and `TripMember`, and two new trip settings, `TripPrefix` and `TripStartStation`; their names are permanent, their references are checked, and team edits merge in any order.

**Files:**
- Modify: `crates/cave-doc/src/field.rs` (enum `Kind` end; enum `Field` end; `Field::meta`)
- Modify: `crates/cave-doc/src/check.rs` (`REFS` lines 38-47, `KINDS` lines 56-63)
- Modify: `crates/cave-doc/tests/field-names.lock` (seven lines appended)
- Modify: `crates/cave-doc/tests/convergence.rs` (new generator and two tests)
- Modify: `docs/CODE-INDEX.md` (regenerated)
- Test: `crates/cave-doc/tests/convergence.rs`, `crates/cave-doc/tests/field_names.rs`

**Acceptance Criteria:**
- [ ] `Field::MemberCaver.kind() == Kind::TripMember` with value type `Ref`; `Field::TripPrefix.kind() == Kind::Trip` with type `Text`; `Field::TripStartStation` is a `Ref` of `Kind::Trip`.
- [ ] `field-names.lock` ends with the seven new lines and `cargo test -p cave-doc --test field_names` passes.
- [ ] `team_edits_in_any_order_give_the_same_document` passes for 40 seeds.
- [ ] `a_trip_place_of_a_removed_caver_is_reported` passes (`validate` reports `DanglingReference` on `MemberCaver`).
- [ ] `cargo fmt -p cave-doc --check` and `cargo clippy -p cave-doc --all-targets -- -D warnings` are clean.

**Verify:** `export PATH=/opt/homebrew/opt/rustup/bin:$PATH && cargo test -p cave-doc` → all tests pass, including `team_edits_in_any_order_give_the_same_document`

**Steps:**

- [ ] **Step 1: Write the failing tests.** Append to `crates/cave-doc/tests/convergence.rs`:

```rust
/// Three editors edit cavers and trip members on their own copies: make a caver (the same person typed two ways gives
/// one id), put someone on a trip, take them off, set a role, remove a caver.
fn random_team_ops(seed: u64) -> Vec<Op> {
    let mut rng = Rng(seed);
    let names = ["Ana Ruiz", "ana ruiz", "Ben Ott", "C. Hale"];
    let trips: Vec<Id> = (0..2)
        .map(|i| Id::from_name(&format!("test-trip-{i}")))
        .collect();
    let key = |n: &str| -> String {
        n.chars()
            .filter(|c| !c.is_whitespace())
            .flat_map(char::to_lowercase)
            .collect()
    };
    let caver = |n: &str| Id::from_name(&format!("caver|{}", key(n)));
    let member = |t: Id, c: Id| Id::from_name(&format!("trip-member|{t}|{c}"));
    let mut all = Vec::new();
    for actor in 1..=3 {
        let mut d = Document::new(ActorId(actor));
        for _ in 0..25 {
            let name = names[rng.below(names.len())];
            let c = caver(name);
            let t = trips[rng.below(trips.len())];
            let m = member(t, c);
            let actions = match rng.below(5) {
                0 => vec![
                    Action::Create {
                        id: c,
                        kind: Kind::Caver,
                    },
                    Action::Set {
                        id: c,
                        field: Field::CaverName,
                        value: Value::Text(name.into()),
                    },
                ],
                1 => vec![
                    Action::Create {
                        id: m,
                        kind: Kind::TripMember,
                    },
                    Action::Set {
                        id: m,
                        field: Field::MemberTrip,
                        value: Value::Ref(Some(t)),
                    },
                    Action::Set {
                        id: m,
                        field: Field::MemberCaver,
                        value: Value::Ref(Some(c)),
                    },
                ],
                2 => vec![Action::Remove {
                    id: m,
                    kind: Kind::TripMember,
                }],
                3 => {
                    let role = ["book", "sketch", "instruments"][rng.below(3)];
                    vec![Action::Set {
                        id: m,
                        field: Field::MemberRole,
                        value: Value::Text(role.into()),
                    }]
                }
                _ => vec![Action::Remove {
                    id: c,
                    kind: Kind::Caver,
                }],
            };
            all.extend(d.edit(actions).unwrap().ops);
        }
    }
    all
}

#[test]
fn team_edits_in_any_order_give_the_same_document() {
    for seed in 1..=40u64 {
        let ops = random_team_ops(seed);
        let mut rng = Rng(seed * 7_919);
        let mut reference = Document::new(ActorId(99));
        for op in &ops {
            reference.apply(op).unwrap();
        }
        for _ in 0..10 {
            let mut d = Document::new(ActorId(98));
            for op in shuffled(&ops, &mut rng) {
                d.apply(&op).unwrap();
            }
            assert_eq!(d, reference, "seed {seed}");
        }
    }
    assert_eq!(Field::MemberCaver.kind(), Kind::TripMember);
    assert_eq!(Field::MemberCaver.value_type(), cave_doc::ValueType::Ref);
    assert_eq!(Field::TripPrefix.kind(), Kind::Trip);
    assert_eq!(Field::TripStartStation.value_type(), cave_doc::ValueType::Ref);
}

#[test]
fn a_trip_place_of_a_removed_caver_is_reported() {
    let mut d = Document::new(ActorId(1));
    let (t, c, m) = (
        Id::from_name("test-trip"),
        Id::from_name("caver|ana"),
        Id::from_name("test-member"),
    );
    d.edit(vec![
        Action::Create {
            id: t,
            kind: Kind::Trip,
        },
        Action::Create {
            id: c,
            kind: Kind::Caver,
        },
        Action::Create {
            id: m,
            kind: Kind::TripMember,
        },
        Action::Set {
            id: m,
            field: Field::MemberTrip,
            value: Value::Ref(Some(t)),
        },
        Action::Set {
            id: m,
            field: Field::MemberCaver,
            value: Value::Ref(Some(c)),
        },
    ])
    .unwrap();
    assert!(cave_doc::validate(&d).is_empty());
    d.edit(vec![Action::Remove {
        id: c,
        kind: Kind::Caver,
    }])
    .unwrap();
    assert_eq!(
        cave_doc::validate(&d),
        vec![cave_doc::Issue::DanglingReference {
            entity: m,
            field: Field::MemberCaver,
            target: c,
        }]
    );
}
```

- [ ] **Step 2: Run them and see them fail.** `export PATH=/opt/homebrew/opt/rustup/bin:$PATH && cargo test -p cave-doc --test convergence` → compile error: `no variant or associated item named 'Caver' found for enum 'Kind'`.

- [ ] **Step 3: Add the kinds.** In `crates/cave-doc/src/field.rs`, enum `Kind`, after the last variant `Photo,` [else `Setting,`] add:

```rust
    /// A person who worked on the cave. Its id comes from the name with case and spaces ignored (`cave_team::caver_id`),
    /// so two devices that type the same name offline make one caver; a rename keeps the id.
    Caver,
    /// One person on one trip. Its id comes from the trip and the caver (`cave_team::member_id`), so two devices adding
    /// the same person to the same trip agree, and people added on different devices are all kept.
    TripMember,
```

- [ ] **Step 4: Add the fields.** In enum `Field`, after the last variant `PhotoSize,` [else `TextRotation,`] add:

```rust
    /// The caver's name as typed. Display only: the id came from the name when the caver was first made, and a rename
    /// keeps it.
    CaverName,
    /// A note about the caver (optional).
    CaverNote,
    /// The trip the member was on.
    MemberTrip,
    /// The caver the member is.
    MemberCaver,
    /// What they did on the trip (`instruments`, `book`, `sketch`, `point`, or free text); empty when not said.
    MemberRole,
    /// The trip's station prefix: the next-station suggestion counts `<prefix>1`, `<prefix>2`, ... so teams surveying
    /// offline from one tie-in station never hand out the same names. Empty for none.
    TripPrefix,
    /// The station the trip starts from (its tie-in), by id; none when not set. An empty page starts there.
    TripStartStation,
```

In `Field::meta`, after the last arm (`PhotoHeading | PhotoTilt | PhotoSize => (K::Photo, V::Number),` [else `TextRotation => (K::Text, V::Number),`]) add:

```rust
            CaverName | CaverNote => (K::Caver, V::Text),
            MemberTrip => (K::TripMember, V::Ref),
            MemberCaver => (K::TripMember, V::Ref),
            MemberRole => (K::TripMember, V::Text),
            TripPrefix => (K::Trip, V::Text),
            TripStartStation => (K::Trip, V::Ref),
```

- [ ] **Step 5: Check the new references.** In `crates/cave-doc/src/check.rs`, add to the end of `REFS` (before `];`):

```rust
    (Field::MemberTrip, Kind::Trip),
    (Field::MemberCaver, Kind::Caver),
    (Field::TripStartStation, Kind::Station),
```

and to the end of `KINDS` (after `Kind::Text,`):

```rust
    Kind::TripMember,
```

- [ ] **Step 6: See the lock test ask for the names, then add them.** `export PATH=/opt/homebrew/opt/rustup/bin:$PATH && cargo test -p cave-doc --test field_names` → FAIL: `add these lines to crates/cave-doc/tests/field-names.lock`. Then `FIELD_LOCK_ADD=1 cargo test -p cave-doc --test field_names` and confirm the file now ends with exactly:

```
CaverName Caver Text
CaverNote Caver Text
MemberTrip TripMember Ref
MemberCaver TripMember Ref
MemberRole TripMember Text
TripPrefix Trip Text
TripStartStation Trip Ref
```

- [ ] **Step 7: Run the crate's checks.** `export PATH=/opt/homebrew/opt/rustup/bin:$PATH && cargo test -p cave-doc && cargo fmt -p cave-doc --check && cargo clippy -p cave-doc --all-targets -- -D warnings && python3 tools/make_code_index.py` → tests pass, fmt and clippy silent, index rewritten.

- [ ] **Step 8: Commit.**

```bash
git add crates/cave-doc/src/field.rs crates/cave-doc/src/check.rs crates/cave-doc/tests/field-names.lock crates/cave-doc/tests/convergence.rs docs/CODE-INDEX.md
git commit -m "cave-doc: Caver and TripMember kinds, trip prefix and start station" -m "Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>"
```

---

### Task 2: cave-team crate rules with tests

**Goal:** A wasm32-safe crate holds every team rule: the name key and the ids made from names, the split of a written team, adding, removing and roles (keeping written names), renaming, notes, Merge, the contributors list, the team text exports write, and the station prefix and start; two devices converge.

**Files:**
- Create: `crates/cave-team/Cargo.toml`
- Create: `crates/cave-team/src/lib.rs`
- Create: `crates/cave-team/tests/convergence.rs`
- Modify: `CLAUDE.md` (wasm32 build line; cave-file paragraph)
- Modify: `Cargo.lock`, `docs/CODE-INDEX.md` (generated)
- Test: `crates/cave-team/src/lib.rs` (`mod tests`), `crates/cave-team/tests/convergence.rs`

**Acceptance Criteria:**
- [ ] `name_key(" Ana  Ruiz ") == "anaruiz"` and `caver_id("Ana Ruiz") == caver_id("ana ruiz")`.
- [ ] `split_team("Ana Ruiz and Ben Ott; carl")` gives three names; `"Andy Sandal"` stays one.
- [ ] Same caver and member typed on two devices converge to one of each; different members on two devices are both kept; Merge gives the same cave in either order.
- [ ] Merge moves every trip, keeps a role and a note, and removes the merged caver; merging a caver into itself is refused.
- [ ] `cargo build --target wasm32-unknown-unknown -p cave-team` succeeds; fmt and clippy clean.

**Verify:** `export PATH=/opt/homebrew/opt/rustup/bin:$PATH && cargo test -p cave-team` → all unit and convergence tests pass

**Steps:**

- [ ] **Step 1: Create the crate manifest** `crates/cave-team/Cargo.toml` (the workspace takes every `crates/*`):

```toml
[package]
name = "cave-team"
edition.workspace = true
version.workspace = true
publish.workspace = true

[lints]
workspace = true

[dependencies]
cave-doc = { path = "../cave-doc" }
cave-id = { path = "../cave-id" }
serde = { version = "1", features = ["derive"] }
```

- [ ] **Step 2: Write the convergence tests first.** Create `crates/cave-team/tests/convergence.rs`:

```rust
//! Teams merge like every other edit: the same person typed on two devices is one caver with one place on the trip,
//! different people added on different devices are all kept, and Merge gives the same cave whatever order the edits
//! arrive in.

use cave_doc::{Action, ActorId, Document, Field, Kind, Value};
use cave_id::Id;
use cave_team::{add_member, caver_id, contributors, merge, set_role, team};

/// A cave with two dated trips, its outbox empty (so each device's outbox is only its own edits).
fn cave() -> (Document, Vec<Id>) {
    let mut d = Document::new(ActorId(1));
    let trips: Vec<Id> = (0..2)
        .map(|i| Id::from_name(&format!("test-trip-{i}")))
        .collect();
    for (i, &t) in trips.iter().enumerate() {
        d.edit(vec![
            Action::Create {
                id: t,
                kind: Kind::Trip,
            },
            Action::Set {
                id: t,
                field: Field::TripName,
                value: Value::Text(format!("Trip {}", i + 1)),
            },
            Action::Set {
                id: t,
                field: Field::TripDate,
                value: Value::Text(format!("2026-0{}-01", i + 1)),
            },
        ])
        .unwrap();
    }
    d.take_outbox();
    (d, trips)
}

fn device(base: &Document, actor: u64) -> Document {
    let mut d = base.clone();
    d.set_actor(ActorId(actor));
    d
}

fn run(d: &mut Document, f: impl FnOnce(&Document) -> Result<Vec<Action>, cave_team::TeamError>) {
    let actions = f(d).unwrap();
    d.edit(actions).unwrap();
}

fn exchange(a: &mut Document, b: &mut Document) {
    let (to_b, to_a) = (a.take_outbox(), b.take_outbox());
    for op in &to_b {
        b.apply(op).unwrap();
    }
    for op in &to_a {
        a.apply(op).unwrap();
    }
}

#[test]
fn the_same_caver_typed_on_two_devices_is_one_caver_and_one_place() {
    let (base, trips) = cave();
    let (mut a, mut b) = (device(&base, 2), device(&base, 3));
    run(&mut a, |d| add_member(d, trips[0], "Ana Ruiz"));
    run(&mut b, |d| add_member(d, trips[0], "ana  ruiz"));
    exchange(&mut a, &mut b);
    assert_eq!(a, b);
    assert_eq!(a.ids_of(Kind::Caver), vec![caver_id("Ana Ruiz").unwrap()]);
    assert_eq!(a.ids_of(Kind::TripMember).len(), 1);
    assert_eq!(team(&a, trips[0]).len(), 1);
}

#[test]
fn different_people_added_on_two_devices_are_both_kept() {
    let (base, trips) = cave();
    let (mut a, mut b) = (device(&base, 2), device(&base, 3));
    run(&mut a, |d| add_member(d, trips[0], "Ana Ruiz"));
    run(&mut b, |d| add_member(d, trips[0], "Ben Ott"));
    exchange(&mut a, &mut b);
    assert_eq!(a, b);
    let mut names: Vec<String> = team(&a, trips[0]).into_iter().map(|m| m.name).collect();
    names.sort();
    assert_eq!(names, ["Ana Ruiz", "Ben Ott"]);
}

#[test]
fn merge_and_an_add_elsewhere_give_one_cave_in_either_order() {
    let (mut base, trips) = cave();
    run(&mut base, |d| add_member(d, trips[0], "Ana Ruis"));
    run(&mut base, |d| add_member(d, trips[1], "Ana Ruiz"));
    let (typo, ana) = (caver_id("Ana Ruis").unwrap(), caver_id("Ana Ruiz").unwrap());
    run(&mut base, |d| set_role(d, trips[0], typo, "book"));
    base.take_outbox();
    let (mut a, mut b) = (device(&base, 2), device(&base, 3));
    run(&mut a, |d| merge(d, typo, ana));
    run(&mut b, |d| add_member(d, trips[1], "Ben Ott"));
    let (sa, sb) = (a.take_outbox(), b.take_outbox());
    let mut ab = base.clone();
    for op in sa.iter().chain(&sb) {
        ab.apply(op).unwrap();
    }
    let mut ba = base.clone();
    for op in sb.iter().chain(&sa) {
        ba.apply(op).unwrap();
    }
    assert_eq!(ab, ba);
    assert!(ab.entity(typo).is_none(), "the misspelt caver is gone");
    let rows = contributors(&ab, &[]);
    assert_eq!(rows.iter().find(|r| r.id == Some(ana)).unwrap().trips, 2);
    assert_eq!(team(&ab, trips[0])[0].role, "book", "the role moved with the place");
    assert!(team(&ab, trips[1]).iter().any(|m| m.name == "Ben Ott"));
}

#[test]
fn the_same_merge_on_two_devices_makes_one_place_per_trip() {
    let (mut base, trips) = cave();
    run(&mut base, |d| add_member(d, trips[0], "Ana Ruis"));
    run(&mut base, |d| add_member(d, trips[1], "Ana Ruiz"));
    base.take_outbox();
    let (typo, ana) = (caver_id("Ana Ruis").unwrap(), caver_id("Ana Ruiz").unwrap());
    let (mut a, mut b) = (device(&base, 2), device(&base, 3));
    run(&mut a, |d| merge(d, typo, ana));
    run(&mut b, |d| merge(d, typo, ana));
    exchange(&mut a, &mut b);
    assert_eq!(a, b);
    assert_eq!(a.ids_of(Kind::TripMember).len(), 2);
    assert_eq!(a.ids_of(Kind::Caver), vec![ana]);
}
```

- [ ] **Step 3: Create the library with only its tests**, so the run fails. Create `crates/cave-team/src/lib.rs` containing the line `//! Trips, teams and cavers (filled in by Step 5).` followed by this test module:

```rust
#[cfg(test)]
mod tests {
    use super::*;
    use cave_doc::ActorId;

    fn cave() -> (Document, Id) {
        let mut d = Document::new(ActorId(1));
        let t = Id::from_name("test-trip");
        d.edit(vec![
            Action::Create {
                id: t,
                kind: Kind::Trip,
            },
            Action::Set {
                id: t,
                field: Field::TripName,
                value: Value::Text("Trip 1".into()),
            },
        ])
        .unwrap();
        (d, t)
    }

    fn run(d: &mut Document, f: impl FnOnce(&Document) -> Result<Vec<Action>, TeamError>) {
        let actions = f(d).unwrap();
        d.edit(actions).unwrap();
    }

    fn set(d: &mut Document, id: Id, field: Field, value: Value) {
        d.edit(vec![Action::Set { id, field, value }]).unwrap();
    }

    fn create(d: &mut Document, id: Id, kind: Kind) {
        d.edit(vec![Action::Create { id, kind }]).unwrap();
    }

    fn names(d: &Document, t: Id) -> Vec<String> {
        team(d, t).into_iter().map(|m| m.name).collect()
    }

    #[test]
    fn a_name_key_ignores_case_and_spaces() {
        assert_eq!(name_key(" Ana  Ruiz "), "anaruiz");
        assert_eq!(caver_id("Ana Ruiz"), caver_id("ana ruiz"));
        assert_ne!(caver_id("Ana Ruiz"), caver_id("Ana Ruis"));
        assert_eq!(caver_id("   "), None);
    }

    #[test]
    fn a_written_team_splits_on_commas_semicolons_and_and() {
        assert_eq!(split_team("N. SCHONEGG, R. WEBB"), ["N. SCHONEGG", "R. WEBB"]);
        assert_eq!(
            split_team("Ana Ruiz and Ben Ott; carl"),
            ["Ana Ruiz", "Ben Ott", "carl"]
        );
        assert_eq!(
            split_team("Andy Sandal AND Brandon"),
            ["Andy Sandal", "Brandon"]
        );
        assert_eq!(split_team("Ana, ana ,, and"), ["Ana"]);
        assert!(split_team("").is_empty());
    }

    #[test]
    fn importing_a_trip_makes_its_cavers_and_members() {
        let (mut d, t) = cave();
        set(&mut d, t, Field::TripTeam, Value::Text("Ana Ruiz and Ben Ott".into()));
        assert!(team(&d, t).iter().all(|m| m.written));
        run(&mut d, |d| Ok(import_team(d, t)));
        assert_eq!(d.ids_of(Kind::Caver).len(), 2);
        assert_eq!(names(&d, t), ["Ana Ruiz", "Ben Ott"]);
        assert!(team(&d, t).iter().all(|m| !m.written));
        assert!(import_team(&d, t).is_empty(), "a trip with members is not imported again");
        assert_eq!(team_text(&d, t), "Ana Ruiz and Ben Ott", "the written team is kept while it names the members");
    }

    #[test]
    fn adding_someone_twice_keeps_one_and_keeps_the_written_names() {
        let (mut d, t) = cave();
        set(&mut d, t, Field::TripTeam, Value::Text("Ana Ruiz; Ben Ott".into()));
        run(&mut d, |d| add_member(d, t, "Carl Hale"));
        run(&mut d, |d| add_member(d, t, "carl  hale"));
        assert_eq!(names(&d, t), ["Ana Ruiz", "Ben Ott", "Carl Hale"]);
        assert_eq!(d.ids_of(Kind::TripMember).len(), 3);
        assert_eq!(
            d.entity(t).unwrap().text(Field::TripTeam),
            "Ana Ruiz, Ben Ott, Carl Hale"
        );
        assert_eq!(add_member(&d, t, "  "), Err(TeamError::EmptyName));
        assert_eq!(
            add_member(&d, Id::from_name("nowhere"), "Ana"),
            Err(TeamError::NoSuchTrip)
        );
    }

    #[test]
    fn taking_someone_off_a_trip_removes_only_their_place() {
        let (mut d, t) = cave();
        run(&mut d, |d| add_member(d, t, "Ana Ruiz"));
        run(&mut d, |d| add_member(d, t, "Ben Ott"));
        let ben = caver_id("Ben Ott").unwrap();
        run(&mut d, |d| remove_member(d, t, ben));
        assert_eq!(names(&d, t), ["Ana Ruiz"]);
        assert!(d.entity(ben).is_some(), "Ben stays a caver of the cave");
        assert_eq!(d.entity(t).unwrap().text(Field::TripTeam), "Ana Ruiz");
    }

    #[test]
    fn taking_a_written_name_off_makes_no_caver_for_it() {
        let (mut d, t) = cave();
        set(&mut d, t, Field::TripTeam, Value::Text("Ana Ruiz, Ben Ott".into()));
        let ben = caver_id("Ben Ott").unwrap();
        run(&mut d, |d| remove_member(d, t, ben));
        assert!(d.entity(ben).is_none());
        assert_eq!(names(&d, t), ["Ana Ruiz"]);
        assert!(!team(&d, t)[0].written);
    }

    #[test]
    fn exports_name_the_members_as_they_are_called_now() {
        let (mut d, t) = cave();
        set(&mut d, t, Field::TripTeam, Value::Text("Ana Ruis".into()));
        run(&mut d, |d| Ok(import_team(d, t)));
        let ana = caver_id("Ana Ruis").unwrap();
        run(&mut d, |d| rename(d, ana, "Ana Ruiz"));
        assert_eq!(team_text(&d, t), "Ana Ruiz");
        assert_eq!(rename(&d, ana, " "), Err(TeamError::EmptyName));
    }

    #[test]
    fn merge_moves_every_trip_keeps_the_role_and_note_and_removes_the_typo() {
        let (mut d, t) = cave();
        let t2 = Id::from_name("test-trip-2");
        create(&mut d, t2, Kind::Trip);
        run(&mut d, |d| add_member(d, t, "Ana Ruis"));
        run(&mut d, |d| add_member(d, t2, "Ana Ruis"));
        run(&mut d, |d| add_member(d, t2, "Ana Ruiz"));
        let (typo, ana) = (caver_id("Ana Ruis").unwrap(), caver_id("Ana Ruiz").unwrap());
        run(&mut d, |d| set_role(d, t, typo, "book"));
        run(&mut d, |d| set_note(d, typo, "rigs the drop"));
        assert_eq!(merge(&d, ana, ana), Err(TeamError::SameCaver));
        run(&mut d, |d| merge(d, typo, ana));
        assert!(d.entity(typo).is_none());
        assert_eq!(team(&d, t)[0].caver, ana);
        assert_eq!(team(&d, t)[0].role, "book");
        assert_eq!(team(&d, t2).len(), 1, "Ana was on trip 2 already: one place, not two");
        assert_eq!(d.entity(ana).unwrap().text(Field::CaverNote), "rigs the drop");
    }

    #[test]
    fn the_cavers_list_counts_trips_dates_and_editors() {
        let (mut d, t) = cave();
        let t2 = Id::from_name("test-trip-2");
        create(&mut d, t2, Kind::Trip);
        set(&mut d, t, Field::TripDate, Value::Text("2026-03-01".into()));
        set(&mut d, t2, Field::TripDate, Value::Text("2026-10-12".into()));
        run(&mut d, |d| add_member(d, t, "Ana Ruiz"));
        run(&mut d, |d| add_member(d, t2, "Ana Ruiz"));
        run(&mut d, |d| add_member(d, t2, "Ben Ott"));
        let rows = contributors(&d, &["ana ruiz".to_string(), "Nathan".to_string(), " ".to_string()]);
        let shown: Vec<&str> = rows.iter().map(|r| r.name.as_str()).collect();
        assert_eq!(shown, ["Ana Ruiz", "Ben Ott", "Nathan"]);
        assert_eq!(
            (rows[0].trips, rows[0].first.as_str(), rows[0].last.as_str(), rows[0].edited),
            (2, "2026-03-01", "2026-10-12", true)
        );
        assert_eq!((rows[1].trips, rows[1].edited), (1, false));
        assert_eq!((rows[2].id, rows[2].trips, rows[2].edited), (None, 0, true));
    }

    #[test]
    fn a_station_prefix_is_checked_and_clashes_are_named() {
        assert_eq!(check_prefix(" b "), Ok("b".to_string()));
        assert_eq!(check_prefix(""), Ok(String::new()));
        assert!(matches!(check_prefix("B2"), Err(TeamError::BadPrefix(_))));
        assert!(matches!(check_prefix("B 1x"), Err(TeamError::BadPrefix(_))));
        assert!(matches!(check_prefix("ABCDEFGHI"), Err(TeamError::BadPrefix(_))));
        let (mut d, t) = cave();
        let t2 = Id::from_name("test-trip-2");
        create(&mut d, t2, Kind::Trip);
        set(&mut d, t2, Field::TripName, Value::Text("Team B".into()));
        run(&mut d, |d| set_prefix(d, t2, "B"));
        assert_eq!(prefix_clashes(&d, t, "b"), ["Team B"]);
        assert!(prefix_clashes(&d, t2, "B").is_empty(), "a trip does not clash with itself");
        assert!(prefix_clashes(&d, t, "").is_empty());
    }

    #[test]
    fn the_start_station_must_be_a_station() {
        let (mut d, t) = cave();
        let s = Id::from_name("test-station");
        create(&mut d, s, Kind::Station);
        run(&mut d, |d| set_start(d, t, Some(s)));
        assert_eq!(d.entity(t).unwrap().reference(Field::TripStartStation), Some(s));
        assert_eq!(set_start(&d, t, Some(t)), Err(TeamError::NoSuchStation));
        run(&mut d, |d| set_start(d, t, None));
        assert_eq!(d.entity(t).unwrap().reference(Field::TripStartStation), None);
    }
}
```

- [ ] **Step 4: Run and see it fail.** `export PATH=/opt/homebrew/opt/rustup/bin:$PATH && cargo test -p cave-team` → compile errors: `cannot find function 'name_key'`, `cannot find type 'Document'`, ….

- [ ] **Step 5: Write the crate.** Replace the first line of `crates/cave-team/src/lib.rs` (`//! Trips, teams and cavers (filled in by Step 5).`) with:

```rust
//! Trips, teams and cavers: who worked on a cave. Pure rules on the document; no file, clock or entropy access
//! (wasm32-safe). Every edit is returned as ordinary [`Action`]s, so it merges, syncs and undoes like any other.
//!
//! - A **caver** (`Kind::Caver`) is one person who worked on the cave. Its id comes from the name with case and spaces
//!   ignored ([`caver_id`]), so two devices that type "Ana Ruiz" and "ana ruiz" offline make one caver. A rename sets
//!   `CaverName` and keeps the id.
//! - A **trip member** (`Kind::TripMember`) is one person on one trip. Its id comes from trip and caver
//!   ([`member_id`]), so two devices adding Ana to the same trip agree, and Ana added on one phone and Ben on another
//!   are both kept. Taking someone off a trip removes that member entity.
//! - `TripTeam` (free text) keeps its meaning. Imports fill it and [`import_team`] makes cavers and members from it
//!   (split on commas, semicolons and "and"); a trip with a written team and no members yet shows the written names
//!   ([`team`]) and its first team edit makes them, so no name is lost; team edits rewrite `TripTeam` so an older
//!   CaveCAD still reads the team; exports write [`team_text`].
//! - **Merge** ([`merge`]) moves every place of one caver onto another (new member entities, the old ones removed) and
//!   removes the merged caver.
//! - A trip's **station prefix** (`TripPrefix`, [`check_prefix`]) keeps teams from handing out the same station names;
//!   [`prefix_clashes`] names the other trips that already use it. `TripStartStation` is where the trip starts.

use cave_doc::{Action, Document, Entity, Field, Kind, Value};
use cave_id::Id;
use serde::Serialize;
use std::collections::{BTreeMap, BTreeSet};

/// The longest name, note or role kept, in characters.
pub const MAX_TEXT: usize = 200;
/// The longest station prefix, in characters.
pub const MAX_PREFIX: usize = 8;

/// Why a team edit was refused.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TeamError {
    /// The trip is not in the cave.
    NoSuchTrip,
    /// The caver is not in the cave, or not on that trip.
    NoSuchCaver,
    /// The station is not in the cave.
    NoSuchStation,
    /// A caver's name is empty (or only spaces).
    EmptyName,
    /// A caver cannot be merged into itself.
    SameCaver,
    /// The station prefix cannot be used; the words say why.
    BadPrefix(&'static str),
}

impl std::fmt::Display for TeamError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            TeamError::NoSuchTrip => write!(f, "there is no such trip"),
            TeamError::NoSuchCaver => write!(f, "there is no such caver"),
            TeamError::NoSuchStation => write!(f, "there is no such station"),
            TeamError::EmptyName => write!(f, "a caver needs a name"),
            TeamError::SameCaver => write!(f, "a caver cannot be merged into itself"),
            TeamError::BadPrefix(why) => write!(f, "{why}"),
        }
    }
}

impl std::error::Error for TeamError {}

/// One person on a trip, as the team field shows them.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Member {
    /// The member entity's id ([`member_id`]).
    pub id: Id,
    /// The caver.
    pub caver: Id,
    /// The caver's name.
    pub name: String,
    /// What they did on the trip, or empty.
    pub role: String,
    /// A name only written in the trip's `TripTeam` so far: no caver or member exists for it yet (the trip's first team
    /// edit makes them).
    pub written: bool,
}

/// One person in the Cavers list.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Contributor {
    /// The caver, or `None` for someone who only edited the cave (the file's people table).
    pub id: Option<Id>,
    /// Their name.
    pub name: String,
    /// The note kept about them.
    pub note: String,
    /// How many trips they were on.
    pub trips: usize,
    /// The date of their first dated trip (`YYYY-MM-DD`), or empty.
    pub first: String,
    /// The date of their last dated trip, or empty.
    pub last: String,
    /// They edited the cave in CaveCAD.
    pub edited: bool,
}

/// A name as names are matched: lower case, every space removed (`" Ana  Ruiz"` and `"ana ruiz"` are one person).
pub fn name_key(name: &str) -> String {
    name.chars()
        .filter(|c| !c.is_whitespace())
        .flat_map(char::to_lowercase)
        .collect()
}

/// The id of the caver called `name`: the same on every device, so the same person typed twice is one caver. `None`
/// for a name with nothing in it.
pub fn caver_id(name: &str) -> Option<Id> {
    let key = name_key(name);
    (!key.is_empty()).then(|| Id::from_name(&format!("caver|{key}")))
}

/// The id of `caver`'s place on `trip`: the same on every device.
pub fn member_id(trip: Id, caver: Id) -> Id {
    Id::from_name(&format!("trip-member|{trip}|{caver}"))
}

fn clean(text: &str) -> String {
    text.trim().chars().take(MAX_TEXT).collect()
}

/// The names in a written team, split on commas, semicolons and the word "and" (any case, standing alone), each once.
pub fn split_team(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut seen = BTreeSet::new();
    for part in text.split([',', ';']) {
        for piece in split_and(part) {
            let name = clean(&piece);
            if !name.is_empty() && seen.insert(name_key(&name)) {
                out.push(name);
            }
        }
    }
    out
}

/// `part` split on the word "and": "Ana and Ben" is two names, "Andy Sandal" one.
fn split_and(part: &str) -> Vec<String> {
    let mut out = vec![String::new()];
    for word in part.split_whitespace() {
        if word.eq_ignore_ascii_case("and") {
            out.push(String::new());
        } else if let Some(last) = out.last_mut() {
            if !last.is_empty() {
                last.push(' ');
            }
            last.push_str(word);
        }
    }
    out
}

fn trip_of(doc: &Document, trip: Id) -> Result<&Entity, TeamError> {
    doc.entity(trip)
        .filter(|e| e.kind() == Kind::Trip)
        .ok_or(TeamError::NoSuchTrip)
}

fn caver_of(doc: &Document, caver: Id) -> Result<&Entity, TeamError> {
    doc.entity(caver)
        .filter(|e| e.kind() == Kind::Caver)
        .ok_or(TeamError::NoSuchCaver)
}

/// The actions that make sure a caver called `name` is in the cave: none when one with that name key is (its name as
/// first typed is kept), else make it with the name as typed. Returns its id too.
pub fn ensure_caver(doc: &Document, name: &str) -> Result<(Id, Vec<Action>), TeamError> {
    let name = clean(name);
    let id = caver_id(&name).ok_or(TeamError::EmptyName)?;
    if caver_of(doc, id).is_ok() {
        return Ok((id, Vec::new()));
    }
    Ok((
        id,
        vec![
            Action::Create {
                id,
                kind: Kind::Caver,
            },
            Action::Set {
                id,
                field: Field::CaverName,
                value: Value::Text(name),
            },
        ],
    ))
}

fn member_actions(trip: Id, caver: Id) -> Vec<Action> {
    let id = member_id(trip, caver);
    vec![
        Action::Create {
            id,
            kind: Kind::TripMember,
        },
        Action::Set {
            id,
            field: Field::MemberTrip,
            value: Value::Ref(Some(trip)),
        },
        Action::Set {
            id,
            field: Field::MemberCaver,
            value: Value::Ref(Some(caver)),
        },
    ]
}

/// The trip's members (live, with a live caver), by name.
pub fn members(doc: &Document, trip: Id) -> Vec<Member> {
    let mut out: Vec<Member> = doc
        .ids_of(Kind::TripMember)
        .into_iter()
        .filter_map(|id| {
            let m = doc.entity(id)?;
            if m.reference(Field::MemberTrip) != Some(trip) {
                return None;
            }
            let caver = m.reference(Field::MemberCaver)?;
            let c = caver_of(doc, caver).ok()?;
            Some(Member {
                id,
                caver,
                name: c.text(Field::CaverName),
                role: m.text(Field::MemberRole),
                written: false,
            })
        })
        .collect();
    out.sort_by(|a, b| {
        name_key(&a.name)
            .cmp(&name_key(&b.name))
            .then(a.caver.cmp(&b.caver))
    });
    out
}

/// The trip's team as people see it: its members in the order the trip's written team names them (the rest after,
/// by name), or, for a trip with no members yet, the written names marked `written`.
pub fn team(doc: &Document, trip: Id) -> Vec<Member> {
    let Ok(t) = trip_of(doc, trip) else {
        return Vec::new();
    };
    let typed = split_team(&t.text(Field::TripTeam));
    let mut live = members(doc, trip);
    if live.is_empty() {
        return typed
            .into_iter()
            .filter_map(|name| {
                let caver = caver_id(&name)?;
                Some(Member {
                    id: member_id(trip, caver),
                    caver,
                    name,
                    role: String::new(),
                    written: true,
                })
            })
            .collect();
    }
    let mut out = Vec::new();
    for n in &typed {
        let k = name_key(n);
        if let Some(i) = live.iter().position(|m| name_key(&m.name) == k) {
            out.push(live.remove(i));
        }
    }
    out.extend(live);
    out
}

/// What a survey file's team line says for the trip: the written team while it names exactly the members (so an
/// imported file goes out as it came in), else the members' names as they are called now, joined with ", ".
pub fn team_text(doc: &Document, trip: Id) -> String {
    let Ok(t) = trip_of(doc, trip) else {
        return String::new();
    };
    let written = t.text(Field::TripTeam);
    let live = members(doc, trip);
    if live.is_empty() {
        return written;
    }
    let typed: BTreeSet<String> = split_team(&written).iter().map(|n| name_key(n)).collect();
    let have: BTreeSet<String> = live.iter().map(|m| name_key(&m.name)).collect();
    if typed == have {
        return written;
    }
    team(doc, trip)
        .into_iter()
        .map(|m| m.name)
        .collect::<Vec<_>>()
        .join(", ")
}

/// Sets `TripTeam` to `names` (so an older CaveCAD still reads the team), when it differs.
fn team_text_actions(doc: &Document, trip: Id, names: &[String]) -> Vec<Action> {
    let text = names.join(", ");
    match doc.entity(trip) {
        Some(t) if t.text(Field::TripTeam) != text => vec![Action::Set {
            id: trip,
            field: Field::TripTeam,
            value: Value::Text(text),
        }],
        _ => Vec::new(),
    }
}

fn import_except(doc: &Document, trip: Id, except: Option<Id>) -> Vec<Action> {
    let Ok(t) = trip_of(doc, trip) else {
        return Vec::new();
    };
    if !members(doc, trip).is_empty() {
        return Vec::new();
    }
    let mut actions = Vec::new();
    for name in split_team(&t.text(Field::TripTeam)) {
        let Ok((caver, made)) = ensure_caver(doc, &name) else {
            continue;
        };
        if Some(caver) == except {
            continue;
        }
        actions.extend(made);
        actions.extend(member_actions(trip, caver));
    }
    actions
}

/// The actions that turn a trip's written team (`TripTeam`) into cavers and members, for a trip with no members yet;
/// nothing otherwise. Imports call it for every trip; the team edits call it first so no written name is lost.
pub fn import_team(doc: &Document, trip: Id) -> Vec<Action> {
    import_except(doc, trip, None)
}

/// Puts the caver called `name` on the trip (making the caver when the cave has none of that name). Nothing when they
/// are on it already.
pub fn add_member(doc: &Document, trip: Id, name: &str) -> Result<Vec<Action>, TeamError> {
    trip_of(doc, trip)?;
    let before = team(doc, trip);
    let mut actions = import_team(doc, trip);
    let (caver, made) = ensure_caver(doc, name)?;
    if before.iter().any(|m| m.caver == caver) {
        return Ok(actions);
    }
    let shown = caver_of(doc, caver)
        .map(|c| c.text(Field::CaverName))
        .unwrap_or_else(|_| clean(name));
    actions.extend(made);
    actions.extend(member_actions(trip, caver));
    let mut names: Vec<String> = before.into_iter().map(|m| m.name).collect();
    names.push(shown);
    actions.extend(team_text_actions(doc, trip, &names));
    Ok(actions)
}

/// Takes `caver` off the trip (the caver stays in the cave). Nothing when they are not on it.
pub fn remove_member(doc: &Document, trip: Id, caver: Id) -> Result<Vec<Action>, TeamError> {
    trip_of(doc, trip)?;
    let before = team(doc, trip);
    if !before.iter().any(|m| m.caver == caver) {
        return Ok(Vec::new());
    }
    let mut actions = import_except(doc, trip, Some(caver));
    if members(doc, trip).iter().any(|m| m.caver == caver) {
        actions.push(Action::Remove {
            id: member_id(trip, caver),
            kind: Kind::TripMember,
        });
    }
    let names: Vec<String> = before
        .into_iter()
        .filter(|m| m.caver != caver)
        .map(|m| m.name)
        .collect();
    actions.extend(team_text_actions(doc, trip, &names));
    Ok(actions)
}

/// Sets what `caver` did on the trip (empty clears it).
pub fn set_role(doc: &Document, trip: Id, caver: Id, role: &str) -> Result<Vec<Action>, TeamError> {
    trip_of(doc, trip)?;
    let now = team(doc, trip)
        .into_iter()
        .find(|m| m.caver == caver)
        .ok_or(TeamError::NoSuchCaver)?;
    let role = clean(role);
    if now.role == role {
        return Ok(Vec::new());
    }
    let mut actions = import_team(doc, trip);
    actions.push(Action::Set {
        id: member_id(trip, caver),
        field: Field::MemberRole,
        value: Value::Text(role),
    });
    Ok(actions)
}

/// Renames a caver. The id stays; a name that is now another caver's too is left for Merge.
pub fn rename(doc: &Document, caver: Id, name: &str) -> Result<Vec<Action>, TeamError> {
    let c = caver_of(doc, caver)?;
    let name = clean(name);
    if name.is_empty() {
        return Err(TeamError::EmptyName);
    }
    if c.text(Field::CaverName) == name {
        return Ok(Vec::new());
    }
    Ok(vec![Action::Set {
        id: caver,
        field: Field::CaverName,
        value: Value::Text(name),
    }])
}

/// Sets the note kept about a caver (empty clears it).
pub fn set_note(doc: &Document, caver: Id, note: &str) -> Result<Vec<Action>, TeamError> {
    let c = caver_of(doc, caver)?;
    let note = clean(note);
    if c.text(Field::CaverNote) == note {
        return Ok(Vec::new());
    }
    Ok(vec![Action::Set {
        id: caver,
        field: Field::CaverNote,
        value: Value::Text(note),
    }])
}

/// Folds `from` into `into`: every place `from` has on a trip moves to `into` (a new member entity, the old one
/// removed; a trip `into` was on already keeps one place), a role and a note `into` lacks are kept, and `from` is
/// removed.
pub fn merge(doc: &Document, from: Id, into: Id) -> Result<Vec<Action>, TeamError> {
    if from == into {
        return Err(TeamError::SameCaver);
    }
    let f = caver_of(doc, from)?;
    let t = caver_of(doc, into)?;
    let mut actions = Vec::new();
    for id in doc.ids_of(Kind::TripMember) {
        let Some(m) = doc.entity(id) else { continue };
        if m.reference(Field::MemberCaver) != Some(from) {
            continue;
        }
        let Some(trip) = m.reference(Field::MemberTrip) else {
            continue;
        };
        let role = m.text(Field::MemberRole);
        actions.push(Action::Remove {
            id,
            kind: Kind::TripMember,
        });
        let target = member_id(trip, into);
        let target_role = match doc.entity(target) {
            Some(e) => e.text(Field::MemberRole),
            None => {
                actions.extend(member_actions(trip, into));
                String::new()
            }
        };
        if target_role.is_empty() && !role.is_empty() {
            actions.push(Action::Set {
                id: target,
                field: Field::MemberRole,
                value: Value::Text(role),
            });
        }
    }
    let note = f.text(Field::CaverNote);
    if t.text(Field::CaverNote).is_empty() && !note.is_empty() {
        actions.push(Action::Set {
            id: into,
            field: Field::CaverNote,
            value: Value::Text(note),
        });
    }
    actions.push(Action::Remove {
        id: from,
        kind: Kind::Caver,
    });
    Ok(actions)
}

/// Everyone who worked on the cave: each caver with their trip count and first and last trip dates, then each of
/// `editors` (the names in the file's people table) marked `edited`: on the caver of that name, or a row of its own.
/// By name. Derived each time; nothing is stored.
pub fn contributors(doc: &Document, editors: &[String]) -> Vec<Contributor> {
    let mut by_caver: BTreeMap<Id, (usize, String, String)> = BTreeMap::new();
    for id in doc.ids_of(Kind::TripMember) {
        let Some(m) = doc.entity(id) else { continue };
        let (Some(c), Some(t)) = (m.reference(Field::MemberCaver), m.reference(Field::MemberTrip)) else {
            continue;
        };
        let Ok(trip) = trip_of(doc, t) else { continue };
        let date = trip.text(Field::TripDate);
        let e = by_caver.entry(c).or_default();
        e.0 += 1;
        if !date.is_empty() {
            if e.1.is_empty() || date < e.1 {
                e.1 = date.clone();
            }
            if date > e.2 {
                e.2 = date;
            }
        }
    }
    let mut out: Vec<Contributor> = doc
        .ids_of(Kind::Caver)
        .into_iter()
        .filter_map(|id| {
            let c = doc.entity(id)?;
            let (trips, first, last) = by_caver.remove(&id).unwrap_or_default();
            Some(Contributor {
                id: Some(id),
                name: c.text(Field::CaverName),
                note: c.text(Field::CaverNote),
                trips,
                first,
                last,
                edited: false,
            })
        })
        .collect();
    for name in editors {
        let name = clean(name);
        let key = name_key(&name);
        if key.is_empty() {
            continue;
        }
        match out.iter_mut().find(|c| name_key(&c.name) == key) {
            Some(c) => c.edited = true,
            None => out.push(Contributor {
                id: None,
                name,
                note: String::new(),
                trips: 0,
                first: String::new(),
                last: String::new(),
                edited: true,
            }),
        }
    }
    out.sort_by(|a, b| name_key(&a.name).cmp(&name_key(&b.name)).then(a.id.cmp(&b.id)));
    out
}

/// A station prefix as it is kept (trimmed), or why it cannot be one: letters, digits, `-` and `_`, at most
/// [`MAX_PREFIX`] characters, not ending in a digit (`B2` would read as `B` and 2). Empty is no prefix.
pub fn check_prefix(prefix: &str) -> Result<String, TeamError> {
    let p = prefix.trim();
    if p.is_empty() {
        return Ok(String::new());
    }
    if p.chars().count() > MAX_PREFIX {
        return Err(TeamError::BadPrefix("a station prefix is at most 8 characters"));
    }
    if !p.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_') {
        return Err(TeamError::BadPrefix("a station prefix is letters and digits only"));
    }
    if p.ends_with(|c: char| c.is_ascii_digit()) {
        return Err(TeamError::BadPrefix(
            "a station prefix must not end in a digit (B, not B2): the numbers come after it",
        ));
    }
    Ok(p.to_string())
}

/// Sets the trip's station prefix (empty clears it).
pub fn set_prefix(doc: &Document, trip: Id, prefix: &str) -> Result<Vec<Action>, TeamError> {
    let t = trip_of(doc, trip)?;
    let p = check_prefix(prefix)?;
    if t.text(Field::TripPrefix) == p {
        return Ok(Vec::new());
    }
    Ok(vec![Action::Set {
        id: trip,
        field: Field::TripPrefix,
        value: Value::Text(p),
    }])
}

/// The names of the other trips that already use `prefix` (case ignored), in trip order. Empty for no prefix.
pub fn prefix_clashes(doc: &Document, trip: Id, prefix: &str) -> Vec<String> {
    let p = prefix.trim().to_lowercase();
    if p.is_empty() {
        return Vec::new();
    }
    let mut out: Vec<(f64, Id, String)> = doc
        .ids_of(Kind::Trip)
        .into_iter()
        .filter(|id| *id != trip)
        .filter_map(|id| {
            let e = doc.entity(id)?;
            if e.text(Field::TripPrefix).trim().to_lowercase() != p {
                return None;
            }
            let name = e.text(Field::TripName);
            Some((
                e.number(Field::TripOrder).unwrap_or(f64::MAX),
                id,
                if name.is_empty() {
                    "Untitled trip".to_string()
                } else {
                    name
                },
            ))
        })
        .collect();
    out.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
    out.into_iter().map(|(_, _, name)| name).collect()
}

/// Sets the station the trip starts from (`None` clears it).
pub fn set_start(doc: &Document, trip: Id, station: Option<Id>) -> Result<Vec<Action>, TeamError> {
    let t = trip_of(doc, trip)?;
    if let Some(s) = station {
        doc.entity(s)
            .filter(|e| e.kind() == Kind::Station)
            .ok_or(TeamError::NoSuchStation)?;
    }
    if t.reference(Field::TripStartStation) == station {
        return Ok(Vec::new());
    }
    Ok(vec![Action::Set {
        id: trip,
        field: Field::TripStartStation,
        value: Value::Ref(station),
    }])
}
```

- [ ] **Step 6: Run the tests.** `export PATH=/opt/homebrew/opt/rustup/bin:$PATH && cargo test -p cave-team` → every unit test and the four convergence tests pass.

- [ ] **Step 7: Add the crate to the wasm32 line in `CLAUDE.md`**: append ` -p cave-team` at the end of the `cargo build --target wasm32-unknown-unknown ...` line (after `-p cave-photo` [else after `-p cave-shield`]). At the end of the paragraph under `## The cave file (op log in SQLite, format 2)` add: `Cavers and trip teams are entities too (`crates/cave-team`: a caver's id comes from its name with case and spaces ignored, a trip member's from trip and caver, so the same person typed on two devices is one caver).`

- [ ] **Step 8: Checks and index.**

```bash
export PATH=/opt/homebrew/opt/rustup/bin:$PATH
cargo fmt -p cave-team
cargo fmt -p cave-team --check
cargo clippy -p cave-team --all-targets -- -D warnings
cargo build --target wasm32-unknown-unknown -p cave-id -p cave-store -p cave-log -p cave-geom -p cave-doc -p cave-survey -p cave-notebook -p cave-scans -p cave-pattern -p cave-snap -p cave-geo -p cave-oplog -p cave-lidar -p cave-shield -p cave-photo -p cave-team
python3 tools/make_code_index.py
```

Expected: fmt silent, clippy silent, the wasm32 build finishes, index rewritten. (Leave `-p cave-photo` out if Part A is not merged.)

- [ ] **Step 9: Commit.**

```bash
git add crates/cave-team Cargo.lock CLAUDE.md docs/CODE-INDEX.md
git commit -m "cave-team: cavers, trip members, merge and station prefix rules" -m "Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>"
```

---

### Task 3: The prefix and start in the notebook and the phone's Survey

**Goal:** With a trip prefix the next station name counts `<prefix>1`, `<prefix>2`, ... from the tie-in, on the phone's Survey (Rust session) and in the notebook rules; an empty trip starts at its start station; the notebook page shows prefix, start and team; deleting a trip takes its team; two teams surveying from one tie-in and synced in any order give one cave with no shared names.

**Files:**
- Modify: `crates/cave-notebook/Cargo.toml` (`[dependencies]`)
- Modify: `crates/cave-notebook/src/live.rs` (after `suggest_next`, line 37)
- Modify: `crates/cave-notebook/src/lib.rs` (`pub use live::{...}`, lines 22-25)
- Modify: `crates/cave-notebook/src/page.rs` (`Page` lines 160-185; its literal near line 441)
- Modify: `crates/cave-notebook/src/edit.rs` (`remove_trip`, lines 498-519)
- Modify: `crates/cave-notebook/tests/live.rs`
- Create: `crates/cave-notebook/tests/teams.rs`
- Modify: `crates/cave-session/src/rules.rs` (import line 13; `SessionState` lines 43-56; `advance` 408-418; `start` 536-547)
- Modify: `crates/cave-session/src/session.rs` (imports lines 14-21; `sync_to_trip` lines 350-376)
- Modify: `crates/cave-session/tests/session.rs`
- Modify: `docs/CODE-INDEX.md`
- Test: `crates/cave-notebook/tests/live.rs`, `crates/cave-notebook/tests/teams.rs`, `crates/cave-session/tests/session.rs`, `crates/cave-session/tests/rules_golden.rs` (unchanged, must still pass)

**Acceptance Criteria:**
- [ ] `suggest_next_prefixed("A7", "B", ..)` is `B1`; `("B3", "B")` is `B4`; taken names are skipped; an empty prefix behaves as `suggest_next`.
- [ ] On the phone's Survey a trip with prefix B and start A2 stands at A2 with B1 next; after a leg it stands at B1 with B2 next; changing the prefix to C on the same trip makes the next name C1.
- [ ] `page()` gives `prefix`, `start`, `start_label`, and `team` from the members.
- [ ] Removing a trip removes its members and leaves no dangling reference.
- [ ] Desktop plus two teams (prefixes B and C from A2) synced in all six orders give equal caves with A1, A2, B1, B2, C1, C2 and no `DuplicateLabel`; Ana typed on both phones is one caver.
- [ ] The session golden tests still pass (the state's JSON is unchanged when there is no prefix).

**Verify:** `export PATH=/opt/homebrew/opt/rustup/bin:$PATH && cargo test -p cave-notebook -p cave-session` → all tests pass

**Steps:**

- [ ] **Step 1: Write the failing notebook tests.** In `crates/cave-notebook/tests/live.rs` add `suggest_next_prefixed` to the `use cave_notebook::{...}` list and append:

```rust
#[test]
fn a_prefix_starts_its_own_names_at_the_tie_in() {
    let none = HashSet::new();
    assert_eq!(suggest_next_prefixed("A7", "B", &none), "B1");
    assert_eq!(suggest_next_prefixed("B3", "B", &none), "B4");
    assert_eq!(suggest_next_prefixed("A7", "B", &set(&["B1", "B2"])), "B3");
    assert_eq!(suggest_next_prefixed("BX3", "B", &none), "B1");
    assert_eq!(suggest_next_prefixed("A7", "", &none), "A8");
    assert_eq!(suggest_next_prefixed("A7", "  ", &none), "A8");
}
```

Create `crates/cave-notebook/tests/teams.rs`:

```rust
//! Trips with teams, start stations and station prefixes on the notebook page, and several teams surveying from one
//! tie-in on their own phones, synced into one cave in every order.

use cave_doc::{Action, ActorId, Document, Field, Issue, Kind, validate};
use cave_id::{Id, SeqIds};
use cave_notebook::{
    add_shot, new_cave, new_trip, page, remove_trip, stations_in_use, suggest_next_prefixed, trips,
};

fn commit(doc: &mut Document, actions: Vec<Action>) {
    doc.edit(actions).unwrap();
}

fn station(doc: &Document, label: &str) -> Id {
    doc.ids_of(Kind::Station)
        .into_iter()
        .find(|id| doc.entity(*id).is_some_and(|e| e.text(Field::StationLabel) == label))
        .unwrap()
}

/// A trip planned on the desktop: a name, a station prefix and the station it starts from.
fn plan_trip(doc: &mut Document, ids: &mut SeqIds, name: &str, prefix: &str, from: &str) -> Id {
    let (t, a) = new_trip(doc, ids, name).unwrap();
    commit(doc, a);
    let a = cave_team::set_prefix(doc, t, prefix).unwrap();
    commit(doc, a);
    let s = station(doc, from);
    let a = cave_team::set_start(doc, t, Some(s)).unwrap();
    commit(doc, a);
    t
}

/// Surveys a leg from `from` to the next name the trip's prefix gives; returns that name.
fn survey_on(doc: &mut Document, ids: &mut SeqIds, trip: Id, from: &str) -> String {
    let prefix = page(doc, trip).unwrap().prefix;
    let to = suggest_next_prefixed(from, &prefix, &stations_in_use(doc));
    let (_, a) = add_shot(doc, ids, trip, from, &to, false).unwrap();
    commit(doc, a);
    to
}

fn add(doc: &mut Document, trip: Id, name: &str) {
    let a = cave_team::add_member(doc, trip, name).unwrap();
    commit(doc, a);
}

#[test]
fn the_page_shows_the_prefix_the_start_and_the_team() {
    let mut ids = SeqIds::new(31);
    let mut doc = new_cave(ActorId(1), &mut ids, "T", "Trip 1", "m").unwrap();
    let t = trips(&doc)[0].id;
    let (_, a) = add_shot(&doc, &mut ids, t, "A1", "A2", false).unwrap();
    commit(&mut doc, a);
    let a1 = station(&doc, "A1");
    let a = cave_team::set_prefix(&doc, t, "B").unwrap();
    commit(&mut doc, a);
    let a = cave_team::set_start(&doc, t, Some(a1)).unwrap();
    commit(&mut doc, a);
    add(&mut doc, t, "Ana Ruiz");
    let p = page(&doc, t).unwrap();
    assert_eq!(
        (p.prefix.as_str(), p.start, p.start_label.as_str(), p.team.as_str()),
        ("B", Some(a1), "A1", "Ana Ruiz")
    );
}

#[test]
fn removing_a_trip_takes_its_team_and_keeps_the_cavers() {
    let mut ids = SeqIds::new(41);
    let mut doc = new_cave(ActorId(1), &mut ids, "T", "Trip 1", "m").unwrap();
    let (t2, a) = new_trip(&doc, &mut ids, "Trip 2").unwrap();
    commit(&mut doc, a);
    add(&mut doc, t2, "Ana Ruiz");
    let a = remove_trip(&doc, t2).unwrap();
    commit(&mut doc, a);
    assert!(doc.ids_of(Kind::TripMember).is_empty());
    assert_eq!(doc.ids_of(Kind::Caver).len(), 1);
    assert!(!validate(&doc).iter().any(|i| matches!(i, Issue::DanglingReference { .. })));
}

#[test]
fn two_teams_from_one_tie_in_never_share_a_name_and_merge_in_any_order() {
    let mut ids = SeqIds::new(21);
    let mut desk = new_cave(ActorId(1), &mut ids, "Pitfall", "Trip 1", "m").unwrap();
    let t1 = trips(&desk)[0].id;
    let (_, a) = add_shot(&desk, &mut ids, t1, "A1", "A2", false).unwrap();
    commit(&mut desk, a);
    // the desktop plans both teams' trips before they go: both from A2, prefixes B and C
    let tb = plan_trip(&mut desk, &mut ids, "Team B", "B", "A2");
    let tc = plan_trip(&mut desk, &mut ids, "Team C", "C", "A2");
    desk.take_outbox();
    let base = desk.clone();

    // each team's phone gets the cave (a sync), surveys offline from A2 and writes its team
    let mut phone_b = base.clone();
    phone_b.set_actor(ActorId(2));
    let mut ids_b = SeqIds::new(2002);
    let mut at = "A2".to_string();
    for _ in 0..2 {
        at = survey_on(&mut phone_b, &mut ids_b, tb, &at);
    }
    add(&mut phone_b, tb, "Dana Lee");
    add(&mut phone_b, tb, "Ana Ruiz");

    let mut phone_c = base.clone();
    phone_c.set_actor(ActorId(3));
    let mut ids_c = SeqIds::new(3003);
    let mut at = "A2".to_string();
    for _ in 0..2 {
        at = survey_on(&mut phone_c, &mut ids_c, tc, &at);
    }
    add(&mut phone_c, tc, "ana ruiz");
    add(&mut phone_c, tc, "Eli Park");

    // the desktop carries on meanwhile
    add(&mut desk, t1, "Nathan Schonegg");

    let sends = [desk.take_outbox(), phone_b.take_outbox(), phone_c.take_outbox()];
    let orders = [[0, 1, 2], [0, 2, 1], [1, 0, 2], [1, 2, 0], [2, 0, 1], [2, 1, 0]];
    let mut results = Vec::new();
    for order in orders {
        let mut d = base.clone();
        for i in order {
            for op in &sends[i] {
                d.apply(op).unwrap();
            }
        }
        // a sync file brought in twice changes nothing
        for op in &sends[order[0]] {
            d.apply(op).unwrap();
        }
        results.push(d);
    }
    assert!(results.iter().all(|d| *d == results[0]), "every order gives the same cave");
    let d = &results[0];
    let names = stations_in_use(d);
    for n in ["A1", "A2", "B1", "B2", "C1", "C2"] {
        assert!(names.contains(n), "{n} is in the cave");
    }
    assert!(!validate(d).iter().any(|i| matches!(i, Issue::DuplicateLabel { .. })));
    let team_b: Vec<String> = cave_team::team(d, tb).into_iter().map(|m| m.name).collect();
    assert_eq!(team_b, ["Dana Lee", "Ana Ruiz"]);
    let anas = d
        .ids_of(Kind::Caver)
        .into_iter()
        .filter(|id| cave_team::name_key(&d.entity(*id).unwrap().text(Field::CaverName)) == "anaruiz")
        .count();
    assert_eq!(anas, 1, "Ana typed on both phones is one caver");
}
```

- [ ] **Step 2: Run and see them fail.** `export PATH=/opt/homebrew/opt/rustup/bin:$PATH && cargo test -p cave-notebook` → compile errors: `unresolved import cave_notebook::suggest_next_prefixed`, `use of undeclared crate cave_team`, `no field 'prefix' on type 'Page'`.

- [ ] **Step 3: The notebook.** In `crates/cave-notebook/Cargo.toml` `[dependencies]` add `cave-team = { path = "../cave-team" }`.

In `crates/cave-notebook/src/live.rs`, after the end of `suggest_next` (line 37), add:

```rust
/// The next station name on a trip with a station prefix (`TripPrefix`): standing at one of the prefix's stations
/// (`B3`, the prefix then only digits) it is the usual next one (`B4`); standing anywhere else (the tie-in `A7`) it is
/// the first `<prefix><n>` not taken (`B1`). With no prefix it is [`suggest_next`]. This is what keeps two teams
/// surveying offline from one tie-in from handing out the same names.
pub fn suggest_next_prefixed(from: &str, prefix: &str, taken: &HashSet<String>) -> String {
    let p = prefix.trim();
    if p.is_empty() {
        return suggest_next(from, taken);
    }
    let from = from.trim();
    if let Some(rest) = from.strip_prefix(p)
        && !rest.is_empty()
        && rest.chars().all(|c| c.is_ascii_digit())
    {
        return suggest_next(from, taken);
    }
    (1..=1000)
        .map(|n| format!("{p}{n}"))
        .find(|name| !taken.contains(name))
        .unwrap_or_default()
}
```

In `crates/cave-notebook/src/lib.rs`, in `pub use live::{...}` add `suggest_next_prefixed` after `suggest_next`.

In `crates/cave-notebook/src/page.rs`, in `pub struct Page`, after the field `pub declination: Option<f64>,` add:

```rust
    /// The trip's station prefix (`B`: new stations are `B1`, `B2`, ...), or empty.
    pub prefix: String,
    /// The station the trip starts from, if set.
    pub start: Option<Id>,
    /// That station's label, or empty.
    pub start_label: String,
```

Change the doc of `pub team: String,` to `/// Who was on the trip: the members' names (crates/cave-team `team_text`), or the team as written.` In the `Some(Page { ... })` literal at the end of `page()`, replace `team: t.text(Field::TripTeam),` with `team: cave_team::team_text(doc, trip),` and after `declination: t.number(Field::TripDeclination),` add:

```rust
        prefix: t.text(Field::TripPrefix),
        start: t.reference(Field::TripStartStation),
        start_label: t
            .reference(Field::TripStartStation)
            .map(|s| label(doc, Some(s)))
            .unwrap_or_default(),
```

In `crates/cave-notebook/src/edit.rs`, in `remove_trip`, before `actions.push(Action::Remove { id: trip, kind: Kind::Trip, });` add:

```rust
    // the trip's team goes with it; the cavers stay in the cave
    actions.extend(
        cave_team::members(doc, trip)
            .into_iter()
            .map(|m| Action::Remove {
                id: m.id,
                kind: Kind::TripMember,
            }),
    );
```

Run `export PATH=/opt/homebrew/opt/rustup/bin:$PATH && cargo test -p cave-notebook` → all pass.

- [ ] **Step 4: Write the failing session test.** Append to `crates/cave-session/tests/session.rs`:

```rust
#[test]
fn a_trip_with_a_prefix_names_its_stations_from_it() {
    use cave_doc::{Field, Kind, Value};
    let mut book = Book::new();
    // the first trip surveys A1 to A2
    let mut s = session(&book, false, false);
    s.set_mode(&book, Mode::Leg);
    s.reading(&mut book, r(5.0, 100.0, 2.0));
    assert_eq!(book.leg_names(), "A1-A2");
    // Team B's trip, planned from A2 with prefix B
    let (trip_b, made) = cave_notebook::new_trip(&book.doc, &mut book.ids, "Team B").unwrap();
    book.commit(made).unwrap();
    let a2 = book
        .doc
        .ids_of(Kind::Station)
        .into_iter()
        .find(|id| book.doc.entity(*id).is_some_and(|e| e.text(Field::StationLabel) == "A2"))
        .unwrap();
    book.commit(vec![
        Action::Set {
            id: trip_b,
            field: Field::TripPrefix,
            value: Value::Text("B".into()),
        },
        Action::Set {
            id: trip_b,
            field: Field::TripStartStation,
            value: Value::Ref(Some(a2)),
        },
    ])
    .unwrap();
    book.trip = trip_b;
    let mut s = session(&book, false, false);
    assert_eq!((s.state().from.as_str(), s.state().to.as_str()), ("A2", "B1"));
    s.set_mode(&book, Mode::Leg);
    s.reading(&mut book, r(4.0, 45.0, 1.0));
    assert_eq!((s.state().from.as_str(), s.state().to.as_str()), ("B1", "B2"));
    // the trip sheet changes the prefix: the next name follows it at once
    book.commit(vec![Action::Set {
        id: trip_b,
        field: Field::TripPrefix,
        value: Value::Text("C".into()),
    }])
    .unwrap();
    s.sync_to_trip(&book, trip_b);
    assert_eq!(s.state().to, "C1");
}
```

`export PATH=/opt/homebrew/opt/rustup/bin:$PATH && cargo test -p cave-session --test session a_trip_with_a_prefix` → FAIL: `left: ("A2", "A3")`, `right: ("A2", "B1")` (the session ignores the prefix).

- [ ] **Step 5: The session's rules.** In `crates/cave-session/src/rules.rs`:
  - Line 13: `use cave_notebook::{suggest_next, suggest_next_prefixed};`
  - In `pub struct SessionState`, after `pub last: Option<Awaiting>,` add:

```rust
    /// The trip's station prefix (`TripPrefix`): new names count `<prefix>1`, `<prefix>2`, ... Empty for none (and then
    /// left out of the JSON, so the state reads as before).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub prefix: String,
```

  - In `advance`, replace `to: suggest_next(&stand, &names),` with `to: suggest_next_prefixed(&stand, &state.prefix, &names),`.
  - In `start`, in the `SessionState { ... }` literal, after `last: None,` add `prefix: String::new(),`.

- [ ] **Step 6: The session follows the trip.** In `crates/cave-session/src/session.rs` make the import `use cave_doc::{Action, Document, Field};` and add `suggest_next_prefixed` to the `use cave_notebook::{...}` list. Replace the whole of `sync_to_trip` (its doc comment and body) with:

```rust
    /// Sets the session up for `trip`: standing at the last station on its page, or on an empty page at the trip's
    /// start station (else `A1`, or `<prefix>1` with a prefix), keeping the surveyor's mode and backsight choice. The next
    /// name follows the trip's station prefix. Called again for the same trip it only takes up a changed prefix.
    pub fn sync_to_trip(&mut self, host: &dyn Host, trip: Id) {
        let doc = host.doc();
        let prefix = doc
            .entity(trip)
            .map(|t| t.text(Field::TripPrefix))
            .unwrap_or_default();
        if self.trip == Some(trip) {
            // the trip sheet changed the prefix: the next name follows it from now on
            if prefix != self.state.prefix {
                self.state.prefix = prefix;
                if self.state.awaiting.is_none() {
                    let mut names = stations_in_use(doc);
                    names.insert(self.state.from.trim().to_string());
                    self.state.to =
                        suggest_next_prefixed(&self.state.from, &self.state.prefix, &names);
                }
            }
            return;
        }
        self.trip = Some(trip);
        let page = cave_notebook::page(doc, trip);
        let last = page.as_ref().and_then(|p| {
            p.rows
                .iter()
                .rev()
                .find(|r| r.kind == cave_notebook::RowKind::Station)
                .map(|r| r.label.clone())
        });
        let begin = page
            .as_ref()
            .map(|p| p.start_label.clone())
            .filter(|l| !l.is_empty());
        let first = last.or(begin).unwrap_or_else(|| {
            if prefix.is_empty() {
                "A1".to_string()
            } else {
                format!("{prefix}1")
            }
        });
        let taken = stations_in_use(doc);
        self.state = start(
            &first,
            &taken,
            Some((self.state.mode, self.state.backsights)),
        );
        let mut names = taken;
        names.insert(first.clone());
        self.state.to = suggest_next_prefixed(&first, &prefix, &names);
        self.state.prefix = prefix;
        self.log.clear();
        self.held.clear();
        self.message.clear();
        self.warnings.clear();
        self.assembler.reset();
    }
```

- [ ] **Step 7: Run both crates.** `export PATH=/opt/homebrew/opt/rustup/bin:$PATH && cargo test -p cave-notebook -p cave-session` → all pass, including `rules_golden` and the new prefix tests.

- [ ] **Step 8: Checks and index.**

```bash
export PATH=/opt/homebrew/opt/rustup/bin:$PATH
cargo fmt -p cave-notebook -p cave-session
cargo fmt -p cave-notebook -p cave-session --check
cargo clippy -p cave-notebook -p cave-session --all-targets -- -D warnings
cargo build --target wasm32-unknown-unknown -p cave-notebook -p cave-team
python3 tools/make_code_index.py
```

- [ ] **Step 9: Commit.**

```bash
git add crates/cave-notebook crates/cave-session Cargo.lock docs/CODE-INDEX.md
git commit -m "Trip station prefix and start station in the notebook and the Survey session" -m "Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>"
```

---

### Task 4: Survey imports make cavers, exports write members' names

**Goal:** Compass, Walls, Survex and Therion imports (all through `cave_formats::to_document`) keep `TripTeam` and also make the trip's cavers and members; every survey export writes `cave_team::team_text` (the written team while it names the members, their current names otherwise).

**Files:**
- Modify: `crates/cave-formats/Cargo.toml` (`[dependencies]`)
- Modify: `crates/cave-formats/src/document.rs` (`to_document` trips loop near line 125; `from_document` line 296; `mod tests`)
- Modify: `docs/CODE-INDEX.md`
- Test: `crates/cave-formats/src/document.rs` (`mod tests`), `crates/cave-formats/tests` (unchanged, must still pass)

**Acceptance Criteria:**
- [ ] Importing two trips written "N. SCHONEGG, R. WEBB" and "N. Schonegg and T. Hale" makes 3 cavers and 4 members.
- [ ] Exported team lines equal the imported text exactly.
- [ ] After a rename and an added member, the export reads "Ana Ruiz, Ben Ott".
- [ ] `cargo test -p cave-formats` passes, including the golden and real-data tests.

**Verify:** `export PATH=/opt/homebrew/opt/rustup/bin:$PATH && cargo test -p cave-formats` → all tests pass

**Steps:**

- [ ] **Step 1: Write the failing tests.** In `crates/cave-formats/src/document.rs`, inside `mod tests`, add:

```rust
    #[test]
    fn a_written_team_becomes_cavers_and_goes_out_as_it_came_in() {
        let mut survey = Survey::default();
        survey.trips = vec![
            Trip {
                name: "One".into(),
                date: "2026-03-01".into(),
                team: "N. SCHONEGG, R. WEBB".into(),
                ..Trip::default()
            },
            Trip {
                name: "Two".into(),
                date: "2026-04-01".into(),
                team: "N. Schonegg and T. Hale".into(),
                ..Trip::default()
            },
        ];
        survey.shots.push(Shot {
            from: "A".into(),
            to: "B".into(),
            distance: 10.0,
            ..Shot::default()
        });
        let doc = to_document(&survey, ActorId(1)).unwrap();
        assert_eq!(doc.ids_of(Kind::Caver).len(), 3, "N. Schonegg is one caver on both trips");
        assert_eq!(doc.ids_of(Kind::TripMember).len(), 4);
        let back = from_document(&doc);
        assert_eq!(back.trips[0].team, "N. SCHONEGG, R. WEBB");
        assert_eq!(back.trips[1].team, "N. Schonegg and T. Hale");
    }

    #[test]
    fn an_export_names_the_trips_members_as_they_are_now() {
        let mut survey = Survey::default();
        survey.trips = vec![Trip {
            name: "One".into(),
            team: "Ana Ruis".into(),
            ..Trip::default()
        }];
        survey.shots.push(Shot {
            from: "A".into(),
            to: "B".into(),
            distance: 10.0,
            ..Shot::default()
        });
        let mut doc = to_document(&survey, ActorId(1)).unwrap();
        let trip = doc.ids_of(Kind::Trip)[0];
        let ana = cave_team::caver_id("Ana Ruis").unwrap();
        let a = cave_team::rename(&doc, ana, "Ana Ruiz").unwrap();
        doc.edit(a).unwrap();
        let a = cave_team::add_member(&doc, trip, "Ben Ott").unwrap();
        doc.edit(a).unwrap();
        assert_eq!(from_document(&doc).trips[0].team, "Ana Ruiz, Ben Ott");
    }
```

`export PATH=/opt/homebrew/opt/rustup/bin:$PATH && cargo test -p cave-formats --lib` → compile error `use of undeclared crate or module cave_team`.

- [ ] **Step 2: Import.** In `crates/cave-formats/Cargo.toml` `[dependencies]` add `cave-team = { path = "../cave-team" }`. In `to_document`, replace

```rust
        edit(&mut doc, actions)?;
        trips.push(id);
```

(the end of the trips loop) with

```rust
        edit(&mut doc, actions)?;
        // the people written on the trip become the cave's cavers and the trip's members (TripTeam stays as written)
        let team = cave_team::import_team(&doc, id);
        if !team.is_empty() {
            edit(&mut doc, team)?;
        }
        trips.push(id);
```

- [ ] **Step 3: Export.** In `from_document`, replace `team: t.text(Field::TripTeam),` with `team: cave_team::team_text(doc, tid),`. Add to the module doc (after the "Out of it:" sentence): `A trip's team goes out as written while it names exactly the trip's members, else as the members' names now (crates/cave-team).`

- [ ] **Step 4: Run.** `export PATH=/opt/homebrew/opt/rustup/bin:$PATH && cargo test -p cave-formats && cargo test -p cave-fixture -p cave-dxf -p cave-th2` → all pass (the fixtures carry no teams; real files round-trip their team text unchanged).

- [ ] **Step 5: Checks and index.**

```bash
export PATH=/opt/homebrew/opt/rustup/bin:$PATH
cargo fmt -p cave-formats
cargo fmt -p cave-formats --check
cargo clippy -p cave-formats --all-targets -- -D warnings
python3 tools/make_code_index.py
```

- [ ] **Step 6: Commit.**

```bash
git add crates/cave-formats Cargo.lock docs/CODE-INDEX.md
git commit -m "Survey imports make cavers and trip members; exports write the members' names" -m "Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>"
```

---

### Task 5: Team and caver doors in cave-wasm

**Goal:** The browser can read a trip's team and the Cavers list (with who edited the cave) and make every team edit (add, remove, role, rename, note, merge, prefix, start) as one undo step in the history of the panel that made it, and ask which other trips use a prefix.

**Files:**
- Modify: `crates/cave-wasm/Cargo.toml` (`[dependencies]`)
- Create: `crates/cave-wasm/src/team.rs`
- Modify: `crates/cave-wasm/src/lib.rs` (`mod` list, lines 17-23)
- Modify: `crates/cave-wasm/src/filelog.rs` (after `cave_id`, near line 287)
- Modify: `docs/CODE-INDEX.md`
- Test: `crates/cave-wasm/src/team.rs` (`mod tests`)

**Acceptance Criteria:**
- [ ] `trip_add_member` twice with "Ana Ruiz" and "ana ruiz" leaves one name on the team and one caver in `caver_list`.
- [ ] `undo("notebook")` takes the add back; `undo("cavers")` changes nothing it did not do.
- [ ] `caver_merge` in scope `cavers` folds a typo into the right caver and `undo("cavers")` brings it back.
- [ ] `trip_set_prefix(.., "B2", ..)` answers `error: ...`; `trip_prefix_clashes` names the other trip.
- [ ] `cargo clippy -p cave-wasm --all-targets -- -D warnings` clean.

**Verify:** `export PATH=/opt/homebrew/opt/rustup/bin:$PATH && cargo test -p cave-wasm team::` → the team door tests pass

**Steps:**

- [ ] **Step 1: The people who edited the cave.** In `crates/cave-wasm/src/filelog.rs`, after the function `cave_id()` add:

```rust
/// The names of everyone who has edited the open cave: the file's people table, and whoever is editing now (written
/// into the table only when the cave is saved). Empty names are left out.
pub(crate) fn editor_names() -> Vec<String> {
    LOG.with(|l| {
        let l = l.borrow();
        let mut out: Vec<String> = block_on(l.store.users())
            .unwrap_or_default()
            .into_iter()
            .map(|u| if u.name.is_empty() { u.guest_name } else { u.name })
            .collect();
        out.push(l.identity.name.clone());
        out.retain(|n| !n.trim().is_empty());
        out
    })
}
```

- [ ] **Step 2: Write the doors with their tests.** In `crates/cave-wasm/Cargo.toml` `[dependencies]` add `cave-team = { path = "../cave-team" }`; in `crates/cave-wasm/src/lib.rs` add `mod team;` after `mod survey;`. Create `crates/cave-wasm/src/team.rs`:

```rust
//! Doors for trips' teams and the cave's cavers (`cave-team`): a trip's team as chips, adding and removing people and
//! their roles, the Cavers list with who edited the cave, rename, note and Merge, and a trip's station prefix and start
//! station. Thin wrappers; the rules are in `cave-team`. Every edit is one undo step in the history of the panel that
//! made it (`scope`: `notebook` for the trip sheet and the Notebook, `cavers` for the Cavers panel).

use crate::{DOC, filelog, record_edit};
use cave_doc::{Action, Document};
use cave_id::Id;
use cave_team::TeamError;
use wasm_bindgen::prelude::*;

fn id(text: &str) -> Option<Id> {
    text.trim().parse().ok()
}

/// Runs a team edit as one undo step in `scope`. `ok` or `error: ...`.
fn team_edit(
    scope: &str,
    build: impl FnOnce(&Document) -> Result<Vec<Action>, TeamError>,
) -> String {
    DOC.with(|d| {
        let mut slot = d.borrow_mut();
        let Some(doc) = slot.as_mut() else {
            return "error: no cave is open".to_string();
        };
        let actions = match build(doc) {
            Ok(a) => a,
            Err(e) => return format!("error: {e}"),
        };
        if actions.is_empty() {
            return "ok".to_string();
        }
        match doc.edit(actions) {
            Ok(edit) => {
                record_edit(scope, &edit);
                "ok".to_string()
            }
            Err(e) => format!("error: {e:?}"),
        }
    })
}

/// JSON of what `f` reads from the open cave, or `empty` with no cave open.
fn read<T: serde::Serialize>(empty: &str, f: impl FnOnce(&Document) -> T) -> String {
    DOC.with(|d| match d.borrow().as_ref() {
        Some(doc) => serde_json::to_string(&f(doc)).unwrap_or_else(|_| empty.to_string()),
        None => empty.to_string(),
    })
}

/// A trip's team as its chips show it (JSON array of `{id, caver, name, role, written}`).
#[wasm_bindgen]
pub fn trip_team(trip: &str) -> String {
    let Some(trip) = id(trip) else {
        return "[]".into();
    };
    read("[]", |doc| cave_team::team(doc, trip))
}

/// Everyone who worked on the open cave (JSON array of `{id, name, note, trips, first, last, edited}`).
#[wasm_bindgen]
pub fn caver_list() -> String {
    let editors = filelog::editor_names();
    read("[]", |doc| cave_team::contributors(doc, &editors))
}

/// Puts the caver called `name` on the trip (making the caver if the cave has none of that name).
#[wasm_bindgen]
pub fn trip_add_member(trip: &str, name: &str, scope: &str) -> String {
    let Some(trip) = id(trip) else {
        return "error: there is no such trip".into();
    };
    team_edit(scope, |doc| cave_team::add_member(doc, trip, name))
}

/// Takes a caver off a trip.
#[wasm_bindgen]
pub fn trip_remove_member(trip: &str, caver: &str, scope: &str) -> String {
    let (Some(trip), Some(caver)) = (id(trip), id(caver)) else {
        return "error: there is no such trip or caver".into();
    };
    team_edit(scope, |doc| cave_team::remove_member(doc, trip, caver))
}

/// Sets what a caver did on a trip.
#[wasm_bindgen]
pub fn trip_set_role(trip: &str, caver: &str, role: &str, scope: &str) -> String {
    let (Some(trip), Some(caver)) = (id(trip), id(caver)) else {
        return "error: there is no such trip or caver".into();
    };
    team_edit(scope, |doc| cave_team::set_role(doc, trip, caver, role))
}

/// Renames a caver (the id stays).
#[wasm_bindgen]
pub fn caver_rename(caver: &str, name: &str, scope: &str) -> String {
    let Some(caver) = id(caver) else {
        return "error: there is no such caver".into();
    };
    team_edit(scope, |doc| cave_team::rename(doc, caver, name))
}

/// Sets the note kept about a caver.
#[wasm_bindgen]
pub fn caver_set_note(caver: &str, note: &str, scope: &str) -> String {
    let Some(caver) = id(caver) else {
        return "error: there is no such caver".into();
    };
    team_edit(scope, |doc| cave_team::set_note(doc, caver, note))
}

/// Folds caver `from` into caver `into`: every trip of `from` moves to `into`, and `from` is removed.
#[wasm_bindgen]
pub fn caver_merge(from: &str, into: &str, scope: &str) -> String {
    let (Some(from), Some(into)) = (id(from), id(into)) else {
        return "error: there is no such caver".into();
    };
    team_edit(scope, |doc| cave_team::merge(doc, from, into))
}

/// Sets a trip's station prefix (empty clears it).
#[wasm_bindgen]
pub fn trip_set_prefix(trip: &str, prefix: &str, scope: &str) -> String {
    let Some(trip) = id(trip) else {
        return "error: there is no such trip".into();
    };
    team_edit(scope, |doc| cave_team::set_prefix(doc, trip, prefix))
}

/// Sets the station a trip starts from (`station` empty clears it).
#[wasm_bindgen]
pub fn trip_set_start(trip: &str, station: &str, scope: &str) -> String {
    let Some(trip) = id(trip) else {
        return "error: there is no such trip".into();
    };
    let station = if station.trim().is_empty() {
        None
    } else {
        match id(station) {
            Some(s) => Some(s),
            None => return "error: there is no such station".into(),
        }
    };
    team_edit(scope, |doc| cave_team::set_start(doc, trip, station))
}

/// The other trips that already use `prefix` (JSON array of trip names).
#[wasm_bindgen]
pub fn trip_prefix_clashes(trip: &str, prefix: &str) -> String {
    let Some(trip) = id(trip) else {
        return "[]".into();
    };
    read("[]", |doc| cave_team::prefix_clashes(doc, trip, prefix))
}

#[cfg(test)]
mod tests {
    use super::*;

    const CAVE: &str = r#"{"unit":"m","name":"t","shots":[
        {"from":"A1","to":"A2","distance":10,"azimuth":0,"inclination":0}]}"#;

    fn first_trip() -> String {
        let v: serde_json::Value = serde_json::from_str(&crate::notebook_trips()).unwrap();
        v[0]["id"].as_str().unwrap().to_string()
    }

    fn team_names(trip: &str) -> Vec<String> {
        let v: serde_json::Value = serde_json::from_str(&trip_team(trip)).unwrap();
        v.as_array()
            .unwrap()
            .iter()
            .map(|m| m["name"].as_str().unwrap().to_string())
            .collect()
    }

    fn cavers() -> Vec<serde_json::Value> {
        let v: serde_json::Value = serde_json::from_str(&caver_list()).unwrap();
        v.as_array()
            .unwrap()
            .iter()
            .filter(|c| c["id"].is_string())
            .cloned()
            .collect()
    }

    fn caver(name: &str) -> String {
        cavers()
            .into_iter()
            .find(|c| c["name"] == name)
            .unwrap()["id"]
            .as_str()
            .unwrap()
            .to_string()
    }

    #[test]
    fn a_team_member_is_added_once_and_undone_in_its_own_panel() {
        crate::open_demo(CAVE);
        let t = first_trip();
        assert_eq!(trip_add_member(&t, "Ana Ruiz", "notebook"), "ok");
        assert_eq!(trip_add_member(&t, "ana ruiz", "notebook"), "ok");
        assert_eq!(team_names(&t), ["Ana Ruiz"]);
        assert_eq!(cavers().len(), 1);
        assert!(!crate::undo("cavers"), "the Cavers panel did nothing to undo");
        assert!(crate::undo("notebook"));
        assert!(team_names(&t).is_empty());
    }

    #[test]
    fn merge_rename_and_prefix_go_through_their_doors() {
        crate::open_demo(CAVE);
        let t1 = first_trip();
        let t2 = crate::notebook_new_trip("Trip 2");
        assert_eq!(trip_add_member(&t1, "Ana Ruis", "notebook"), "ok");
        assert_eq!(trip_add_member(&t2, "Ana Ruiz", "notebook"), "ok");
        let (typo, ana) = (caver("Ana Ruis"), caver("Ana Ruiz"));
        assert_eq!(caver_merge(&typo, &ana, "cavers"), "ok");
        assert_eq!(team_names(&t1), ["Ana Ruiz"]);
        assert_eq!(cavers().len(), 1);
        assert!(crate::undo("cavers"));
        assert_eq!(cavers().len(), 2, "undo brings the merged caver back");
        assert_eq!(caver_rename(&ana, "Ana R. Ruiz", "cavers"), "ok");
        assert_eq!(caver_set_note(&ana, "rigs the drop", "cavers"), "ok");
        assert!(trip_set_prefix(&t1, "B2", "notebook").starts_with("error:"));
        assert_eq!(trip_set_prefix(&t2, "B", "notebook"), "ok");
        assert_eq!(trip_prefix_clashes(&t1, "b"), r#"["Trip 2"]"#);
        assert!(trip_set_start(&t2, "not-an-id", "notebook").starts_with("error:"));
    }
}
```

- [ ] **Step 3: Run.** `export PATH=/opt/homebrew/opt/rustup/bin:$PATH && cargo test -p cave-wasm team::` → both tests pass. Then the whole crate: `cargo test -p cave-wasm` → all pass.

- [ ] **Step 4: Checks and index.**

```bash
export PATH=/opt/homebrew/opt/rustup/bin:$PATH
cargo fmt -p cave-wasm
cargo fmt -p cave-wasm --check
cargo clippy -p cave-wasm --all-targets -- -D warnings
python3 tools/make_code_index.py
```

- [ ] **Step 5: Commit.**

```bash
git add crates/cave-wasm Cargo.lock docs/CODE-INDEX.md
git commit -m "cave-wasm: doors for trip teams, cavers, merge and station prefix" -m "Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>"
```

---

### Task 6: Engine bindings, the cavers undo scope, and the prefix on the desktop Notebook

**Goal:** The web app can call every team door (classified read or write for the offline lock), has a `cavers` undo scope, knows a page's prefix and start, and the desktop Notebook's next-station suggestion honours the prefix and starts an empty page at the trip's start station.

**Files:**
- Modify: `apps/web/src/lib/engine.ts` (import list line 3; `Scope` line 60; interfaces after `Scope`; methods after `notebookTripRemoval`, near line 784)
- Modify: `apps/web/src/lib/readonly.ts` (`WRITES`, `READS`)
- Modify: `apps/web/src/lib/notebook.ts` (`NotebookPage` lines 47-59; `suggestNext` lines 111-128)
- Modify: `apps/web/tests/notebook.check.ts` (after line 24)
- Modify: `apps/web/src/panels/NotebookPanel.svelte` (effects near lines 70-93)
- Test: `apps/web/tests/notebook.check.ts`, `apps/web/tests/readonly.check.ts`

**Acceptance Criteria:**
- [ ] `suggestNext('A7', new Set(), 'B') === 'B1'`, `suggestNext('B3', new Set(), 'B') === 'B4'`, a taken `B1` is skipped, no prefix behaves as before.
- [ ] `npm run test:readonly` passes with the eleven new methods classified.
- [ ] `Scope` includes `cavers`.
- [ ] The desktop Notebook on an empty trip with start A2 and prefix B shows From A2, To B1.
- [ ] `npm run build` then `npx svelte-check` reports 0 errors.

**Verify:** `cd apps/web && npm run test:notebook && npm run test:readonly && npm run build && npx svelte-check` → `notebook ok`, `readonly ok`, build succeeds, `0 errors`

**Steps:**

- [ ] **Step 1: Write the failing prefix cases.** In `apps/web/tests/notebook.check.ts`, after line 24 (`ok(suggestNext('ENT', ...`), add:

```ts
ok(suggestNext('A7', new Set(), 'B') === 'B1', 'a prefix starts its own names at the tie-in');
ok(suggestNext('B3', new Set(), 'B') === 'B4', 'within the prefix the number goes on');
ok(suggestNext('A7', new Set(['B1', 'B2']), 'B') === 'B3', 'a prefixed name already taken is skipped');
ok(suggestNext('BX3', new Set(), 'B') === 'B1', 'a name that only starts with the prefix letters is not one of its stations');
ok(suggestNext('A7', new Set(), '') === 'A8' && suggestNext('A7', new Set(), ' ') === 'A8', 'no prefix, as before');
```

`cd apps/web && npm run test:notebook` → FAIL `a prefix starts its own names at the tie-in`.

- [ ] **Step 2: The rule in TypeScript** (the same rule as `cave_notebook::suggest_next_prefixed`). In `apps/web/src/lib/notebook.ts` replace the doc comment and first line of `suggestNext` so the function reads:

```ts
/**
 * The station a surveyor writes next: the same name with its trailing number one higher (`A93` is
 * followed by `A94`, `B2a` by... nothing, a name that does not end in a number has no obvious next).
 * Skips names already taken, so a suggestion never silently joins an existing station and closes
 * a loop. Empty when there is no suggestion. With the trip's station `prefix` (crates/cave-notebook
 * `suggest_next_prefixed`), standing anywhere but one of the prefix's stations gives the first free
 * `<prefix><n>`: two teams surveying from one tie-in never hand out the same names.
 */
export function suggestNext(from: string, taken: ReadonlySet<string>, prefix = ''): string {
  const p = prefix.trim();
  if (p) {
    const f = from.trim();
    if (!(f.startsWith(p) && /^\d+$/.test(f.slice(p.length)))) {
      for (let n = 1; n <= 1000; n++) if (!taken.has(`${p}${n}`)) return `${p}${n}`;
      return '';
    }
  }
  const m = /^(.*?)(\d+)$/.exec(from.trim());
```

(the rest of the function body stays). In `NotebookPage`, after `declination: number | null;` add:

```ts
  /** The trip's station prefix (`B`: new stations are B1, B2, ...), or ''. */
  prefix: string;
  /** The station the trip starts from (id), or null. */
  start: string | null;
  /** That station's label, or ''. */
  start_label: string;
```

`npm run test:notebook` → passes.

- [ ] **Step 3: Engine bindings.** In `apps/web/src/lib/engine.ts`:
  - Line 3: add `trip_team, caver_list, trip_add_member, trip_remove_member, trip_set_role, caver_rename, caver_set_note, caver_merge, trip_set_prefix, trip_set_start, trip_prefix_clashes, ` after `notebook_trip_removal, ` in the import list.
  - Line 60: add `| 'cavers'` before the closing `;` of `export type Scope = ...`.
  - After the `Scope` line add:

```ts
/** One person on a trip (crates/cave-team `Member`); `written` is a name only written on the trip so far (no caver yet). */
export interface TeamMember {
  id: string;
  caver: string;
  name: string;
  role: string;
  written: boolean;
}
/** One person in the Cavers list (crates/cave-team `Contributor`): a caver of this cave, or (`id` null) someone who only edited it. */
export interface CaverRow {
  id: string | null;
  name: string;
  note: string;
  trips: number;
  first: string;
  last: string;
  edited: boolean;
}
```

  - After the `notebookTripRemoval` method add:

```ts
  // ---- trips' teams and the cave's cavers (crates/cave-team) ----
  /** A trip's team as its chips show it. */
  tripTeam: (trip: string): TeamMember[] => JSON.parse(trip_team(trip)),
  /** Everyone who worked on the cave: its cavers (trip count, first and last trip) and whoever edited it. */
  caverList: (): CaverRow[] => JSON.parse(caver_list()),
  /** Puts the caver called `name` on the trip (making the caver when the cave has none of that name). */
  tripAddMember: (trip: string, name: string, scope: Scope = 'notebook'): string => trip_add_member(trip, name, scope),
  /** Takes a caver off a trip (the caver stays in the cave). */
  tripRemoveMember: (trip: string, caver: string, scope: Scope = 'notebook'): string => trip_remove_member(trip, caver, scope),
  /** What a caver did on a trip (`instruments`, `book`, `sketch`, `point`, or free text). */
  tripSetRole: (trip: string, caver: string, role: string, scope: Scope = 'notebook'): string => trip_set_role(trip, caver, role, scope),
  /** Renames a caver; the id stays. */
  caverRename: (caver: string, name: string, scope: Scope = 'cavers'): string => caver_rename(caver, name, scope),
  /** The note kept about a caver (a caver's Note in the property registry). */
  setCaverNote: (caver: string, note: string, scope: Scope = 'cavers'): string => caver_set_note(caver, note, scope),
  /** Folds caver `from` into `into`: every trip moves, `from` is removed. */
  caverMerge: (from: string, into: string, scope: Scope = 'cavers'): string => caver_merge(from, into, scope),
  /** A trip's station prefix (empty clears it). */
  tripSetPrefix: (trip: string, prefix: string, scope: Scope = 'notebook'): string => trip_set_prefix(trip, prefix, scope),
  /** The station a trip starts from (id; empty clears it). */
  tripSetStart: (trip: string, station: string, scope: Scope = 'notebook'): string => trip_set_start(trip, station, scope),
  /** The names of the other trips already using `prefix`. */
  tripPrefixClashes: (trip: string, prefix: string): string[] => JSON.parse(trip_prefix_clashes(trip, prefix)),
```

- [ ] **Step 4: See the read-only audit fail, then classify.** `cd apps/web && npm run test:readonly` → FAIL `engine.tripTeam must be listed as a read or as a write in lib/readonly.ts` (and the ten others). In `apps/web/src/lib/readonly.ts` add to the end of `WRITES` (before its `];`):

```ts
  'tripAddMember',
  'tripRemoveMember',
  'tripSetRole',
  'caverRename',
  'setCaverNote',
  'caverMerge',
  'tripSetPrefix',
  'tripSetStart',
```

and to the end of `READS` (before its `];`):

```ts
  // a trip's team, the Cavers list and the prefix check only read the cave
  'tripTeam',
  'caverList',
  'tripPrefixClashes',
```

`npm run test:readonly` → passes.

- [ ] **Step 5: The desktop Notebook follows prefix and start.** In `apps/web/src/panels/NotebookPanel.svelte`, in the first `$effect` (the one with `const hint = cave.tripFrom;`) replace

```ts
      const hint = cave.tripFrom;
      from = last?.label ?? (hint && page ? hint : page ? 'A1' : '');
      toTyped = false;
      if (!last && hint && page) cave.tripFrom = ''; // used once
```

with

```ts
      // the trip's own start station (TripStartStation, set on the trip sheet or by a planned trip) when nothing was picked
      const hint = cave.tripFrom || page?.start_label || '';
      from = last?.label ?? (hint && page ? hint : page ? (page.prefix ? `${page.prefix}1` : 'A1') : '');
      toTyped = false;
      if (!last && cave.tripFrom && page) cave.tripFrom = ''; // used once
```

and in the next `$effect` replace `to = suggestNext(f, taken);` with `to = suggestNext(f, taken, page?.prefix ?? '');`.

- [ ] **Step 6: Build and type-check.** `cd apps/web && npm run build && npx svelte-check` → build succeeds (the Vite plugin builds `cave_wasm.js` with the new exports), `0 errors`.

- [ ] **Step 7: Commit.**

```bash
git add apps/web/src/lib/engine.ts apps/web/src/lib/readonly.ts apps/web/src/lib/notebook.ts apps/web/tests/notebook.check.ts apps/web/src/panels/NotebookPanel.svelte
git commit -m "web: team and caver engine calls, cavers undo scope, prefix in the Notebook" -m "Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>"
```

---

### Task 7: The device-wide caver index

**Goal:** Every cave saved on this device leaves its cavers' names in a small IndexedDB index (`cavecad-cavers`), dropped when the cave leaves the shelf; a pure ranking orders suggestions (this cave's cavers by most recent trip, then other caves' cavers with their cave's name, skipping those on the trip) and is checked in Node.

**Files:**
- Create: `apps/web/src/lib/caver-index.ts`
- Create: `apps/web/tests/caverindex.check.ts`
- Modify: `apps/web/package.json` (`scripts`: `test:caverindex`; append to `test`)
- Modify: `apps/web/src/lib/shelf.svelte.ts` (imports; `storeNow` after `engine.fileImage` near line 838 and after `journalAppend` near line 850; `forgetCave` after `journalForget` near line 1061)
- Test: `apps/web/tests/caverindex.check.ts`

**Acceptance Criteria:**
- [ ] With nothing typed the order is this cave's cavers by last trip (newest first), then other caves' cavers by last trip, never this cave's own index entry, never a name already listed.
- [ ] Typing matches the start of any word of a name; someone already on the trip is not suggested; the list is cut to the limit.
- [ ] `indexEntry` keeps one entry per name key and no empty names.
- [ ] Saving a cave writes its entry; forgetting a cave deletes it.
- [ ] `npm run test:caverindex` prints `caverindex ok`; `npx svelte-check` 0 errors.

**Verify:** `cd apps/web && npm run test:caverindex` → `caverindex ok`

**Steps:**

- [ ] **Step 1: Write the failing check.** Create `apps/web/tests/caverindex.check.ts`:

```ts
// The device-wide caver index (lib/caver-index.ts): the ranking that orders team suggestions, and what is kept per cave.
import { indexEntry, nameKey, suggestCavers, type HereCaver, type IndexedCave } from '../src/lib/caver-index.ts';

let bad = 0;
const ok = (c: boolean, m: string) => {
  if (!c) {
    bad++;
    console.log('FAIL', m);
  }
};

ok(nameKey(' Ana  Ruiz ') === 'anaruiz', 'a name key ignores case and spaces (as crates/cave-team name_key)');

const here: HereCaver[] = [
  { id: 'c1', name: 'Ana Ruiz', last: '2026-05-01', trips: 3 },
  { id: 'c2', name: 'Ben Ott', last: '2026-11-02', trips: 1 },
  { id: null, name: 'Nathan', last: '', trips: 0 },
];
const others: IndexedCave[] = [
  { cave: 'k1', caveName: 'Fingerprint Cave', cavers: [{ name: 'ana ruiz', last: '2025-01-01' }, { name: 'Dana Lee', last: '2025-03-01' }] },
  { cave: 'k2', caveName: 'Plumbline Pit', cavers: [{ name: 'Dan Ott', last: '2026-01-01' }] },
  { cave: 'here', caveName: 'Pitfall Cave', cavers: [{ name: 'Old Name', last: '2020-01-01' }] },
];

const all = suggestCavers('', here, others, new Set(), 'here');
ok(all.map((s) => s.name).join() === 'Ben Ott,Ana Ruiz,Nathan,Dan Ott,Dana Lee', `this cave first by last trip, then other caves (got ${all.map((s) => s.name).join()})`);
ok(all.find((s) => s.name === 'Dana Lee')?.from === 'Fingerprint Cave', "another cave's caver carries that cave's name");
ok(all.find((s) => s.name === 'Ben Ott')?.from === '', "this cave's caver carries no cave name");
ok(!all.some((s) => s.name === 'Old Name'), "this cave's own index entry is never read (the cave itself is)");
const da = suggestCavers('da', here, others, new Set(), 'here');
ok(da.map((s) => s.name).join() === 'Dan Ott,Dana Lee', `typing matches the start of a name or a word (got ${da.map((s) => s.name).join()})`);
const ott = suggestCavers('ott', here, others, new Set(['benott']), 'here');
ok(ott.map((s) => s.name).join() === 'Dan Ott', 'someone already on this trip is not suggested');
ok(suggestCavers('', here, others, new Set(), 'here', 2).length === 2, 'the list is cut to the limit');

const e = indexEntry('k9', 'Stairstep Cave', [
  { id: 'c1', name: 'Ana Ruiz', last: '2026-01-01', trips: 1 },
  { id: null, name: 'ana ruiz', last: '', trips: 0 },
  { id: 'c3', name: '  ', last: '', trips: 0 },
]);
ok(e.cave === 'k9' && e.caveName === 'Stairstep Cave' && e.cavers.length === 1 && e.cavers[0].name === 'Ana Ruiz', 'the index keeps one entry per name, none empty');

console.log(bad ? 'FAILED' : 'caverindex ok');
if (bad) process.exit(1);
```

In `apps/web/package.json` add the script `"test:caverindex": "node --experimental-strip-types tests/caverindex.check.ts",` after `"test:properties"`, and append ` && npm run test:caverindex` to the end of the `"test"` script. `cd apps/web && npm run test:caverindex` → fails: `Cannot find module '../src/lib/caver-index.ts'`.

- [ ] **Step 2: Write the index.** Create `apps/web/src/lib/caver-index.ts`:

```ts
// The cavers of every cave kept on this device, so typing a team member can suggest names from the other caves
// without opening them: one IndexedDB record per shelf cave (database `cavecad-cavers`, store `caves`, keyed by the
// shelf record id), written whenever that cave is saved here (lib/shelf.svelte.ts) and deleted when it leaves the
// shelf. Nothing in it goes into a cave file or a sync file unless a name is picked. The ranking is pure (no browser),
// so it is checked in Node (tests/caverindex.check.ts); only the three store functions touch IndexedDB.

/** One caver as the index keeps it: the name and the date of their last trip ('' when none). */
export interface IndexedCaver {
  name: string;
  last: string;
}
/** What the index keeps for one cave on the shelf. */
export interface IndexedCave {
  cave: string;
  caveName: string;
  cavers: IndexedCaver[];
}
/** One of the open cave's cavers, as the engine lists them (engine.ts `CaverRow` has these and more). */
export interface HereCaver {
  id: string | null;
  name: string;
  last: string;
  trips: number;
}
/** A suggestion: the name, its key, the other cave it comes from ('' for this cave), and whether it is a new name typed. */
export interface CaverSuggestion {
  name: string;
  key: string;
  from: string;
  isNew?: boolean;
}

/** A name as names are matched: lower case, every space removed (crates/cave-team `name_key`). */
export const nameKey = (name: string): string => name.replace(/\s+/g, '').toLowerCase();

const cmp = (a: string, b: string): number => (a < b ? -1 : a > b ? 1 : 0);

/** Whether `name` fits what was typed: its key starts with the typed key, or one of its words starts with the typed text. */
function matches(name: string, typed: string): boolean {
  const t = typed.trim().toLowerCase();
  if (!t) return true;
  if (nameKey(name).startsWith(nameKey(t))) return true;
  return name.toLowerCase().split(/[\s.,;'-]+/).some((w) => w.startsWith(t));
}

/**
 * The names to offer for what was typed: this cave's cavers first (most recent trip first, then most trips, then by
 * name), then cavers from the other caves on this device (most recent first), each with its cave's name. Names in
 * `onTrip` (keys) and names already offered are skipped; `thisCave` is the shelf id of the open cave, whose own index
 * entry is never read (the cave itself is). At most `limit`.
 */
export function suggestCavers(typed: string, here: readonly HereCaver[], others: readonly IndexedCave[], onTrip: ReadonlySet<string>, thisCave: string, limit = 8): CaverSuggestion[] {
  const seen = new Set<string>(onTrip);
  const out: CaverSuggestion[] = [];
  const mine = [...here].sort((a, b) => cmp(b.last, a.last) || b.trips - a.trips || cmp(nameKey(a.name), nameKey(b.name)));
  for (const c of mine) {
    const key = nameKey(c.name);
    if (!key || seen.has(key) || !matches(c.name, typed)) continue;
    seen.add(key);
    out.push({ name: c.name.trim(), key, from: '' });
  }
  const theirs: { name: string; key: string; from: string; last: string }[] = [];
  for (const cave of others) {
    if (cave.cave === thisCave) continue;
    for (const c of cave.cavers) theirs.push({ name: c.name, key: nameKey(c.name), from: cave.caveName, last: c.last });
  }
  theirs.sort((a, b) => cmp(b.last, a.last) || cmp(a.key, b.key));
  for (const c of theirs) {
    if (!c.key || seen.has(c.key) || !matches(c.name, typed)) continue;
    seen.add(c.key);
    out.push({ name: c.name, key: c.key, from: c.from });
  }
  return out.slice(0, limit);
}

/** What the index keeps for a cave: each name once (the first of a key), none empty. */
export function indexEntry(cave: string, caveName: string, here: readonly HereCaver[]): IndexedCave {
  const seen = new Set<string>();
  const cavers: IndexedCaver[] = [];
  for (const c of here) {
    const name = c.name.trim();
    const key = nameKey(name);
    if (!key || seen.has(key)) continue;
    seen.add(key);
    cavers.push({ name, last: c.last });
  }
  return { cave, caveName, cavers };
}

const DB = 'cavecad-cavers';
const STORE = 'caves';
let opening: Promise<IDBDatabase> | null = null;

function open(): Promise<IDBDatabase> {
  opening ??= new Promise<IDBDatabase>((resolve, reject) => {
    const r = indexedDB.open(DB, 1);
    r.onupgradeneeded = () => {
      if (!r.result.objectStoreNames.contains(STORE)) r.result.createObjectStore(STORE);
    };
    r.onsuccess = () => resolve(r.result);
    r.onerror = () => {
      opening = null;
      reject(r.error);
    };
  });
  return opening;
}

const finished = (tx: IDBTransaction) =>
  new Promise<void>((resolve, reject) => {
    tx.oncomplete = () => resolve();
    tx.onerror = () => reject(tx.error);
    tx.onabort = () => reject(tx.error);
  });

/** Keeps a cave's cavers in the index (a cave with none leaves no record). */
export async function noteCavers(entry: IndexedCave): Promise<void> {
  const d = await open();
  const tx = d.transaction(STORE, 'readwrite');
  if (entry.cavers.length) tx.objectStore(STORE).put(entry, entry.cave);
  else tx.objectStore(STORE).delete(entry.cave);
  await finished(tx);
}

/** Drops a cave from the index (it left the shelf). */
export async function forgetCavers(cave: string): Promise<void> {
  const d = await open();
  const tx = d.transaction(STORE, 'readwrite');
  tx.objectStore(STORE).delete(cave);
  await finished(tx);
}

/** Every cave's entry in the index. */
export async function allCavers(): Promise<IndexedCave[]> {
  const d = await open();
  const req = d.transaction(STORE, 'readonly').objectStore(STORE).getAll();
  return new Promise<IndexedCave[]>((resolve, reject) => {
    req.onsuccess = () => resolve(req.result as IndexedCave[]);
    req.onerror = () => reject(req.error);
  });
}
```

`npm run test:caverindex` → `caverindex ok`.

- [ ] **Step 3: Keep it up to date on save.** In `apps/web/src/lib/shelf.svelte.ts`:
  - Add `import { forgetCavers, indexEntry, noteCavers } from './caver-index';` after the `import { idbPages } from './local-pages-idb';` line.
  - In `storeNow`, after the line `if (image.startsWith('error:')) throw new Error(image);` add:

```ts
    // read with the image: from here on another cave may be opened while this one is stored
    const cavers = engine.caverList();
```

  - After `await journalAppend(rec.id, image);` add:

```ts
    // the device-wide caver index (lib/caver-index.ts): what other caves' team fields suggest from this one
    void noteCavers(indexEntry(rec.id, rec.name, cavers)).catch(() => {});
```

  - In `forgetCave`, after `await journalForget(id);` add `await forgetCavers(id).catch(() => {}); // its names leave the caver index too`.

- [ ] **Step 4: Checks.** `cd apps/web && npm run test:caverindex && npm run test:shelfowner && npm run test:storageguard && npx svelte-check` → passes, `0 errors`.

- [ ] **Step 5: Commit.**

```bash
git add apps/web/src/lib/caver-index.ts apps/web/tests/caverindex.check.ts apps/web/package.json apps/web/src/lib/shelf.svelte.ts
git commit -m "web: device-wide caver index, written on save, with tested ranking" -m "Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>"
```

---

### Task 8: The chip Team field

**Goal:** A trip's Team is shown and edited as chips on phone and desktop: typing suggests this cave's cavers then other caves' (grey cave name), Tap or Enter picks, Enter on a new name adds a new caver, × takes someone off; the desktop Notebook's two Team text boxes become this field.

**Files:**
- Create: `apps/web/src/components/TeamField.svelte`
- Modify: `apps/web/src/panels/NotebookPanel.svelte` (imports lines 10-21; Team at line 296 and line 453; `<style>`)
- Test: `npx svelte-check`; behaviour by hand in Task 12

**Acceptance Criteria:**
- [ ] The Notebook header (desktop) and its compact "This trip" sheet (phone) show the trip's team as chips; a trip with only a written team shows grey chips.
- [ ] Typing "da" lists matching cavers of this cave first, then other caves' with their cave name in grey; Enter or a tap adds the highlighted one; a name nobody has shows `Add "<name>"`.
- [ ] × on a chip takes that person off the trip; each change is one Notebook undo step.
- [ ] `npx svelte-check` 0 errors.

**Verify:** `cd apps/web && npx svelte-check` → `0 errors`

**Steps:**

- [ ] **Step 1: Write the component.** Create `apps/web/src/components/TeamField.svelte`:

```svelte
<script lang="ts">
  // A trip's team as chips (the trip sheet and the Notebook's trip header). Typing suggests known cavers: this cave's
  // first, the ones on recent trips first and not those already on the trip, then cavers from the other caves on this
  // device (lib/caver-index.ts), each with its cave's name in grey. Tap or Enter picks the highlighted one; a name
  // nobody has is offered as "Add …" and makes a new caver in this cave; a name from another cave makes a caver here
  // with that name (the same id, if the caves were ever synced). × takes that person off this trip. A trip whose team
  // is only written (an older cave) shows grey chips; its first change makes them cavers. Each change is one undo step
  // in `scope`.
  import { X } from '@lucide/svelte';
  import { cave, changed } from '../lib/cave.svelte';
  import { engine, type Scope } from '../lib/engine';
  import { allCavers, nameKey, suggestCavers, type CaverSuggestion, type IndexedCave } from '../lib/caver-index';
  import { shelf } from '../lib/shelf.svelte';

  let { trip, scope = 'notebook' }: { trip: string; scope?: Scope } = $props();

  let typed = $state('');
  let focused = $state(false);
  let active = $state(0);
  let message = $state('');
  let others = $state<IndexedCave[]>([]);
  allCavers()
    .then((c) => (others = c))
    .catch(() => {});

  const team = $derived.by(() => {
    void cave.version;
    try {
      return trip ? engine.tripTeam(trip) : [];
    } catch {
      return [];
    }
  });
  const here = $derived.by(() => {
    void cave.version;
    try {
      return engine.caverList();
    } catch {
      return [];
    }
  });
  const onTrip = $derived(new Set(team.map((m) => nameKey(m.name))));
  /** The rows under the field: the suggestions, and "Add …" for a typed name nobody has yet. */
  const rows = $derived.by<CaverSuggestion[]>(() => {
    if (!focused) return [];
    const list = suggestCavers(typed, here, others, onTrip, shelf.currentId);
    const key = nameKey(typed);
    if (key && !onTrip.has(key) && !list.some((s) => s.key === key)) list.push({ name: typed.trim(), key, from: '', isNew: true });
    return list;
  });

  function done(r: string) {
    const bad = r.startsWith('error');
    message = bad ? r.replace(/^error: /, '') : '';
    if (!bad) {
      typed = '';
      active = 0;
      changed();
    }
  }
  function add(name: string) {
    if (name.trim()) done(engine.tripAddMember(trip, name.trim(), scope));
  }
  const remove = (caver: string) => done(engine.tripRemoveMember(trip, caver, scope));
  function key(e: KeyboardEvent & { currentTarget: HTMLInputElement }) {
    if (e.key === 'ArrowDown' && rows.length) {
      e.preventDefault();
      active = (active + 1) % rows.length;
    } else if (e.key === 'ArrowUp' && rows.length) {
      e.preventDefault();
      active = (active - 1 + rows.length) % rows.length;
    } else if (e.key === 'Enter') {
      e.preventDefault();
      add(rows[active]?.name ?? typed);
    } else if (e.key === 'Backspace' && !typed && team.length) {
      remove(team[team.length - 1].caver);
    } else if (e.key === 'Escape') {
      typed = '';
      e.currentTarget.blur();
    }
  }
</script>

<div class="team">
  {#each team as m (m.caver)}
    <span class="chip" class:written={m.written} title={m.written ? 'Written on the trip; becomes a caver of this cave when the team is changed' : m.role ? `${m.name}: ${m.role}` : m.name}>
      {m.name}<button aria-label="Take {m.name} off this trip" onclick={() => remove(m.caver)}><X size={12} /></button>
    </span>
  {/each}
  <input
    value={typed}
    oninput={(e) => {
      typed = e.currentTarget.value;
      active = 0;
    }}
    onfocus={() => (focused = true)}
    onblur={() => (focused = false)}
    onkeydown={key}
    placeholder={team.length ? 'Add someone' : 'Who was on the trip?'}
    aria-label="Add a team member"
    autocomplete="off"
    autocapitalize="words"
  />
  {#if rows.length}
    <ul class="list" role="listbox" aria-label="Known cavers">
      {#each rows as r, i (r.key + '|' + r.from)}
        <li
          role="option"
          aria-selected={i === active}
          class:on={i === active}
          onpointerdown={(e) => {
            e.preventDefault(); // keeps the field focused
            add(r.name);
          }}
        >
          {r.isNew ? `Add “${r.name}”` : r.name}{#if r.from}<span class="from">{r.from}</span>{/if}
        </li>
      {/each}
    </ul>
  {/if}
  {#if message}<span class="msg" role="alert">{message}</span>{/if}
</div>

<style>
  .team { position: relative; display: flex; flex-wrap: wrap; align-items: center; gap: 4px; min-width: 200px; }
  .chip { display: inline-flex; align-items: center; gap: 2px; padding: 1px 2px 1px 8px; border-radius: 999px; background: var(--panel-2); border: 1px solid var(--line); font-size: 12px; white-space: nowrap; }
  .chip.written { color: var(--muted); border-style: dashed; }
  .chip button { display: inline-grid; place-items: center; width: 18px; height: 18px; padding: 0; border: 0; border-radius: 50%; background: transparent; color: inherit; cursor: pointer; }
  input { flex: 1 1 120px; min-width: 100px; font: inherit; }
  .list { position: absolute; z-index: 70; top: 100%; left: 0; right: 0; margin: 2px 0 0; padding: 2px 0; list-style: none; max-height: 220px; overflow-y: auto; background: var(--panel); border: 1px solid var(--line); border-radius: 6px; box-shadow: 0 4px 14px rgba(0, 0, 0, 0.25); }
  .list li { display: flex; justify-content: space-between; gap: 8px; padding: 6px 8px; cursor: pointer; font-size: 13px; }
  .list li.on { background: var(--accent); color: #fff; }
  .from { color: var(--muted); font-size: 11px; }
  .list li.on .from { color: inherit; opacity: 0.8; }
  .msg { flex-basis: 100%; font-size: 11px; color: var(--warn); }
</style>
```

- [ ] **Step 2: Use it in the Notebook.** In `apps/web/src/panels/NotebookPanel.svelte`:
  - Add `import TeamField from '../components/TeamField.svelte';` after the `NotebookSheet` import.
  - Replace `<label>Team <input class="wide" value={page.team} maxlength="200" onchange={(e) => field('team', e.currentTarget.value)} onkeydown={enter} /></label>` with `<div class="teamcell">Team <TeamField trip={page.trip} /></div>`.
  - Replace `<label class="fld">Team <input value={page.team} maxlength="200" onchange={(e) => field('team', e.currentTarget.value)} onkeydown={enter} /></label>` with `<div class="fld">Team <TeamField trip={page.trip} /></div>`.
  - Append to the component's `<style>` block: `.teamcell { display: inline-flex; align-items: center; gap: 4px; }`.

- [ ] **Step 3: Type-check.** `cd apps/web && npx svelte-check` → `0 errors`.

- [ ] **Step 4: Commit.**

```bash
git add apps/web/src/components/TeamField.svelte apps/web/src/panels/NotebookPanel.svelte
git commit -m "web: a trip's team as chips with suggestions from this cave and the device" -m "Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>"
```

---

### Task 9: The trip sheet on phone and desktop

**Goal:** One trip sheet (name, date, team, starting station, station prefix with its clash warning) opens from Survey > More > Trip (New trip, Edit trip) on the phone, and from the cave shelf's New trip, the Notebook's new-trip button and its Trip settings button on the desktop; a started trip records its start station; the phone's Survey takes up a changed prefix at once.

**Files:**
- Create: `apps/web/src/lib/trip-sheet.svelte.ts`
- Create: `apps/web/src/components/TripSheet.svelte`
- Modify: `apps/web/src/App.svelte` (import after line 37; mount after line 387)
- Modify: `apps/web/src/components/PhoneSurveyMore.svelte` (imports lines 5-14; after the Trip row, line 45)
- Modify: `apps/web/src/lib/caves.ts` (`startTrip`, lines 526-536)
- Modify: `apps/web/src/panels/NotebookPanel.svelte` (`newTrip` lines 162-167; header buttons after line 290)
- Test: `npx svelte-check`; behaviour by hand in Task 12

**Acceptance Criteria:**
- [ ] Survey > More shows New trip and Edit trip under the Trip picker; New trip makes "Trip N", picks it and opens its sheet.
- [ ] The cave shelf's New trip (and "New trip from <station>") opens the sheet, with Start set to that station.
- [ ] The Notebook's + button and Trip settings button open the sheet for that trip.
- [ ] Typing a prefix another trip uses shows "<trip> already uses the prefix B: …"; a bad prefix ("B2") shows the reason and is not kept.
- [ ] After setting prefix B on the open trip, the phone's Survey next station reads B1 without reopening the trip.
- [ ] `npx svelte-check` 0 errors.

**Verify:** `cd apps/web && npx svelte-check` → `0 errors`

**Steps:**

- [ ] **Step 1: The open-sheet state.** Create `apps/web/src/lib/trip-sheet.svelte.ts`:

```ts
// Which trip's sheet is open (components/TripSheet.svelte), '' for none. One sheet for the phone and the desktop.
export const tripSheet = $state({ trip: '' });

/** Opens the trip sheet for `trip`. */
export function openTripSheet(trip: string) {
  tripSheet.trip = trip;
}

/** Closes the trip sheet. */
export function closeTripSheet() {
  tripSheet.trip = '';
}
```

- [ ] **Step 2: The sheet.** Create `apps/web/src/components/TripSheet.svelte`:

```svelte
<script lang="ts">
  // The trip sheet: a trip's name, date, team, starting station and station prefix, on the phone (Survey > More > Trip:
  // New trip, Edit trip) and the desktop (the cave shelf's New trip, the Notebook's new-trip and Trip settings buttons).
  // Every change is one undo step in the Notebook's history. With a prefix (B) the next-station suggestion starts at B1
  // and counts from there, so teams surveying offline from one tie-in never hand out the same names; another trip that
  // already uses the prefix is named in a warning. A trip planned here on the desktop ("Team B, from A7, prefix B")
  // reaches a phone with the cave when it is synced.
  import { untrack } from 'svelte';
  import TeamField from './TeamField.svelte';
  import { cave, changed } from '../lib/cave.svelte';
  import { engine } from '../lib/engine';
  import { phone } from '../lib/phone.svelte';
  import { syncToTrip } from '../lib/survey.svelte';
  import { closeTripSheet, tripSheet } from '../lib/trip-sheet.svelte';

  const page = $derived.by(() => {
    void cave.version;
    try {
      return tripSheet.trip ? engine.notebookPage(tripSheet.trip) : null;
    } catch {
      return null;
    }
  });
  const stations = $derived.by(() => {
    void cave.version;
    try {
      return engine.stationRows(cave.adjusted).map((r) => ({ id: r.id, label: r.station }));
    } catch {
      return [];
    }
  });
  let prefix = $state('');
  let message = $state('');
  $effect(() => {
    void tripSheet.trip;
    untrack(() => {
      prefix = page?.prefix ?? '';
      message = '';
    });
  });
  const clashes = $derived.by(() => {
    void cave.version;
    try {
      return tripSheet.trip && prefix.trim() ? engine.tripPrefixClashes(tripSheet.trip, prefix) : [];
    } catch {
      return [];
    }
  });

  function run(r: string): boolean {
    const bad = r.startsWith('error');
    message = bad ? r.replace(/^error: /, '') : '';
    if (!bad) changed();
    return !bad;
  }
  const field = (f: 'name' | 'date', text: string) => page && run(engine.notebookSetTripField(page.trip, f, text));
  /** The Survey on the open trip takes up a new prefix or start at once (crates/cave-session `sync_to_trip`). */
  const follow = () => page && cave.trip === page.trip && syncToTrip();
  function setPrefix(text: string) {
    if (page && run(engine.tripSetPrefix(page.trip, text))) {
      prefix = text.trim();
      follow();
    }
  }
  function setStart(id: string) {
    if (page && run(engine.tripSetStart(page.trip, id))) follow();
  }
</script>

{#if page}
  <div class="veil" role="presentation" onclick={closeTripSheet}></div>
  <div class="sheet" class:phone={phone.on} role="dialog" aria-label="Trip">
    <header><b>Trip</b><button class="done" onclick={closeTripSheet}>Done</button></header>
    <label class="row"><span class="lab">Name</span><input value={page.name} maxlength="200" onchange={(e) => field('name', e.currentTarget.value)} /></label>
    <label class="row"><span class="lab">Date</span><input type="date" value={page.date} onchange={(e) => field('date', e.currentTarget.value)} /></label>
    <div class="row"><span class="lab">Team</span><TeamField trip={page.trip} /></div>
    <label class="row"><span class="lab">Start</span>
      <select value={page.start ?? ''} onchange={(e) => setStart(e.currentTarget.value)} aria-label="Starting station">
        <option value="">Not set</option>
        {#each stations as s (s.id)}<option value={s.id}>{s.label}</option>{/each}
      </select>
    </label>
    <label class="row"><span class="lab">Prefix</span>
      <input value={prefix} maxlength="8" placeholder="B" autocapitalize="characters" autocomplete="off" oninput={(e) => (prefix = e.currentTarget.value)} onchange={(e) => setPrefix(e.currentTarget.value)} aria-label="Station prefix" />
    </label>
    <p class="hint">{prefix.trim() ? `New stations on this trip are named ${prefix.trim()}1, ${prefix.trim()}2, …` : 'With a prefix, each team names its own stations (B1, B2, …), so two teams never use the same names.'}</p>
    {#if clashes.length}<p class="warn" role="alert">{clashes.join(', ')} already {clashes.length === 1 ? 'uses' : 'use'} the prefix {prefix.trim()}: pick another, or two teams will name stations alike.</p>{/if}
    {#if message}<p class="warn" role="status">{message}</p>{/if}
  </div>
{/if}

<style>
  .veil { position: fixed; inset: 0; z-index: 60; background: rgba(0, 0, 0, 0.4); }
  .sheet {
    position: fixed; z-index: 61; top: 12vh; left: 50%; transform: translateX(-50%); width: min(460px, calc(100vw - 32px));
    display: flex; flex-direction: column; gap: 8px; padding: 12px; box-sizing: border-box;
    background: var(--panel); color: var(--text); border: 1px solid var(--line); border-radius: 10px; box-shadow: 0 10px 30px rgba(0, 0, 0, 0.35);
  }
  .sheet.phone {
    top: auto; bottom: 0; left: 0; right: 0; transform: none; width: auto; max-height: 85vh; overflow-y: auto;
    padding: var(--p-pad) var(--p-pad) calc(var(--p-pad) + env(safe-area-inset-bottom)); gap: var(--p-gap); border-radius: 12px 12px 0 0;
  }
  header { display: flex; align-items: center; justify-content: space-between; }
  .row { display: flex; gap: 8px; align-items: center; }
  .row > :not(.lab) { flex: 1 1 auto; min-width: 0; }
  .lab { flex: 0 0 56px; color: var(--muted); font-size: 12px; }
  input, select { font: inherit; padding: 4px 6px; border: 1px solid var(--line); border-radius: 6px; background: var(--panel-2); color: var(--text); box-sizing: border-box; }
  .phone input, .phone select { min-height: var(--p-row); font-size: var(--p-font-input); }
  .done { min-width: 72px; background: var(--accent); border: 1px solid var(--accent); color: var(--on-accent, #fff); font-weight: 600; border-radius: 6px; padding: 4px 10px; cursor: pointer; }
  .hint { margin: 0; font-size: 12px; color: var(--muted); }
  .warn { margin: 0; font-size: 12px; color: var(--warn); }
</style>
```

- [ ] **Step 3: Mount it once.** In `apps/web/src/App.svelte` add `import TripSheet from './components/TripSheet.svelte';` after the `import CaveShelf ...` line, and after the line `{#if !phone.on}<CaveShelf />{/if}<!-- the phone shows it as its Caves tab -->` add `<TripSheet /><!-- one trip sheet for the phone and the desktop -->`.

- [ ] **Step 4: Phone: New trip and Edit trip.** In `apps/web/src/components/PhoneSurveyMore.svelte`:
  - Change the lucide import to `import { ChevronLeft, Flashlight, FlashlightOff, Pencil, Plus, Radar, ScanLine, Star } from '@lucide/svelte';`, make the cave import `import { cave, changed } from '../lib/cave.svelte';` and add `import { openTripSheet } from '../lib/trip-sheet.svelte';`.
  - After `const act = ...;` add:

```ts
  /** A new trip (a new page), picked at once, with its sheet open to name it and set its team and prefix. */
  function newTrip() {
    const made = engine.notebookNewTrip(`Trip ${trips.length + 1}`);
    if (made.startsWith('error')) return;
    cave.trip = made;
    changed();
    openTripSheet(made);
  }
```

  - After the closing `</label>` of the Trip row add:

```svelte
  <div class="row">
    <button onclick={act(newTrip)}><Plus size={18} /> New trip</button>
    <button onclick={act(() => openTripSheet(cave.trip))} disabled={!cave.trip}><Pencil size={18} /> Edit trip</button>
  </div>
```

- [ ] **Step 5: Desktop: a started trip opens its sheet.** In `apps/web/src/lib/caves.ts` add `import { openTripSheet } from './trip-sheet.svelte';` with the other imports, and replace the body of `startTrip` with:

```ts
function startTrip(station: string): string | null {
  const trips = engine.notebookTrips();
  const made = engine.notebookNewTrip(`Trip ${trips.length + 1}`);
  if (made.startsWith('error')) return made.replace(/^error: /, '');
  // the trip starts where it was picked up, kept on the trip so a phone it is synced to starts there too
  const at = station ? engine.stationRows(cave.adjusted).find((r) => r.station === station)?.id : undefined;
  if (at) engine.tripSetStart(made, at);
  cave.tripFrom = station; // before the trip is shown, so the Notebook finds it
  cave.trip = made;
  changed();
  workLayout(); // the scans and the notebook side by side, ready to type
  openTripSheet(made); // its name, date, team and station prefix, before the first shot
  void storeOpenCave();
  return null;
}
```

- [ ] **Step 6: Desktop Notebook buttons.** In `apps/web/src/panels/NotebookPanel.svelte`:
  - Make the lucide import `import { Plus, ScanLine, SlidersHorizontal, Trash2 } from '@lucide/svelte';` and add `import { openTripSheet } from '../lib/trip-sheet.svelte';`.
  - In `function newTrip()`, after `changed();` add `openTripSheet(r);`.
  - After the Delete trip button (the `<button class="icon" ... aria-label="Delete trip" ...>` line) add:

```svelte
    <button class="icon" title="Trip settings: name, date, team, starting station and station prefix" aria-label="Trip settings" disabled={!page} onclick={() => page && openTripSheet(page.trip)}><SlidersHorizontal size={15} /></button>
```

- [ ] **Step 7: Type-check.** `cd apps/web && npx svelte-check` → `0 errors`.

- [ ] **Step 8: Commit.**

```bash
git add apps/web/src/lib/trip-sheet.svelte.ts apps/web/src/components/TripSheet.svelte apps/web/src/App.svelte apps/web/src/components/PhoneSurveyMore.svelte apps/web/src/lib/caves.ts apps/web/src/panels/NotebookPanel.svelte
git commit -m "web: trip sheet (team, start station, station prefix) on phone and desktop" -m "Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>"
```

---

### Task 10: Caver name and note in the property registry

**Goal:** A caver is a subject of the property registry: its Note is its note and `caver.name` renames it, so any picked cavers show and edit what they share, with changes going to the `cavers` history.

**Files:**
- Modify: `apps/web/src/lib/properties.ts` (`SubjectType`, `GROUPS`)
- Modify: `apps/web/src/lib/note-prop.ts` (header comment, `NoteIO`, `NoteData`, `read`, `write`)
- Create: `apps/web/src/lib/caver-props.ts`
- Modify: `apps/web/src/lib/property-defs.ts` (engine import; types; `PROPERTIES`; `noteProp` data; `loadSubjects`)
- Modify: `apps/web/src/components/CommonProps.svelte` (`scopes`, lines 72-77)
- Modify: `apps/web/tests/properties.check.ts`
- Test: `apps/web/tests/properties.check.ts`

**Acceptance Criteria:**
- [ ] A caver reads its note as its Note; writing the Note to several cavers writes only those that differ, through `setCaverNote`.
- [ ] Two cavers share `caver.name`; different names read VARIOUS; renaming to nothing is refused; a station has no `caver.name`.
- [ ] `npm run test:properties` prints `properties ok`; `npx svelte-check` 0 errors.

**Verify:** `cd apps/web && npm run test:properties` → `properties ok`

**Steps:**

- [ ] **Step 1: Write the failing cases.** In `apps/web/tests/properties.check.ts`, add to the stand-in `io` object (after `setScanNote`, or after `setPhotoCaption` once Part A is in) the line `setCaverNote: (id: string, t: string) => (calls.push(\`caverNote ${id}=${t}\`), 'ok'),`, and before `if (bad) process.exit(1);` add:

```ts
// A caver: its Note is its note (lib/note-prop.ts), and its Name renames it (lib/caver-props.ts)
const caverN = (id: string, note = ''): N => ({ type: 'caver', id, data: { caver: { note } } });
ok(real.read(caverN('c1', 'rigs the drop')) === 'rigs the drop', 'a caver reads its note as its Note');
calls.length = 0;
writeAll([caverN('c2', 'old'), caverN('c3', 'new')], real, 'new');
ok(calls.join('|') === 'caverNote c2=new', `a note change goes to each caver that differs (got ${calls.join('|')})`);

import { caverNameProp, type CaverData } from '../src/lib/caver-props.ts';
type C = Subject<CaverData>;
const renamed: string[] = [];
const nameP = caverNameProp<C>({ caverRename: (id, n) => (renamed.push(`${id}=${n}`), 'ok') }, (s) => s.data);
const cv = (id: string, name: string): C => ({ type: 'caver', id, data: { name } });
ok(commonProps([cv('c1', 'Ana'), cv('c2', 'Ben')], [nameP]).length === 1, 'two cavers share the Name');
ok(sharedValue([cv('c1', 'Ana'), cv('c2', 'Ben')], nameP).various, 'cavers with different names read VARIOUS');
ok(nameP.write(cv('c1', 'Ana'), '  ').startsWith('error'), 'a caver cannot be renamed to nothing');
writeAll([cv('c1', 'Ana'), cv('c2', 'Ana Ruiz')], nameP, 'Ana Ruiz');
ok(renamed.join('|') === 'c1=Ana Ruiz', 'only the caver whose name differs is renamed');
ok(commonProps([cv('c1', 'Ana'), { type: 'station', id: 's', data: { name: '' } }], [nameP]).length === 0, 'a station has no caver Name');
```

`cd apps/web && npm run test:properties` → FAIL (`caver-props.ts` not found).

- [ ] **Step 2: Engine-free parts.**
  - `apps/web/src/lib/properties.ts`: add `| 'caver'` to the end of `SubjectType` (it then reads `'station' | 'shot' | 'drawn' | 'scan' | 'photo' | 'caver'` [else without `'photo'`]) and `'Caver'` to the end of `GROUPS` (after `'Photo'` [else after `'Scan'`]).
  - `apps/web/src/lib/note-prop.ts`: add the header line `//  - a caver (the Cavers panel): the note kept about them`; in `NoteIO` add `setCaverNote(id: string, text: string): string;`; in `NoteData` add `caver?: { note: string };`; in `read` add `if (s.type === 'caver') return d.caver!.note;` before the `scan` line; in `write` add `if (s.type === 'caver') return io.setCaverNote(s.id, text(v));` before the `scan` line.
  - Create `apps/web/src/lib/caver-props.ts`:

```ts
// The setting of a caver that is not its Note (a caver's Note is the note kept about them, see note-prop.ts): the name.
// Engine-free (the engine comes in as `CaverIO`), so the rule is testable without the browser build.
import type { Prop, Subject } from './properties';

/** The engine call the Name write goes through. */
export interface CaverIO {
  caverRename(id: string, name: string): string;
}
/** What the Name reads from a caver subject. */
export interface CaverData {
  name: string;
}

/** A caver's Name: a rename keeps the caver (its id), its trips and its note. */
export function caverNameProp<S extends Subject>(io: CaverIO, data: (s: S) => CaverData): Prop<S> {
  return {
    id: 'caver.name',
    label: 'Name',
    group: 'Caver',
    control: 'text',
    applies: (s) => s.type === 'caver',
    read: (s) => data(s).name,
    write: (s, v) => {
      const name = String(v ?? '').trim();
      return name ? io.caverRename(s.id, name) : 'error: a caver needs a name';
    },
  };
}
```

`npm run test:properties` → `properties ok`.

- [ ] **Step 3: The registry.** In `apps/web/src/lib/property-defs.ts`:
  - Add `type CaverRow` to the `./engine` import, and `import { caverNameProp } from './caver-props';`.
  - After the `PhotoSubject` type [else after `ScanSubject`] add `export type CaverSubject = Subject<CaverRow> & { type: 'caver' };` and add `| CaverSubject` to the end of `AnySubject`.
  - After `const drawn = ...` add `const caverOf = (s: Subject): CaverRow => s.data as CaverRow;`.
  - In the `noteProp(` data function add `caver: s.type === 'caver' ? { note: caverOf(s).note } : undefined,`.
  - In `PROPERTIES` after the `photoStationProp(...)` line [else after `...SCAN_PROPERTIES,`] add `caverNameProp(engine, (s) => ({ name: caverOf(s).name })),`.
  - Add `cavers?: string[]` to the `loadSubjects` parameter type and, before `return out;`:

```ts
  if (sel.cavers?.length) {
    const all = engine.caverList();
    for (const id of sel.cavers) {
      const data = all.find((c) => c.id === id);
      if (data) out.push({ type: 'caver', id, data });
    }
  }
```

- [ ] **Step 4: A caver's change goes to the Cavers history.** In `apps/web/src/components/CommonProps.svelte`, in the `scopes` derivation, add `cavers: 'Cavers'` to the `names` record and replace `s.type === 'scan' ? 'scans' : 'stations'` with `s.type === 'scan' ? 'scans' : s.type === 'caver' ? 'cavers' : 'stations'` (keep any `photo` branch Part A added before it).

- [ ] **Step 5: Checks.** `cd apps/web && npm run test:properties && npm run test:registry && npx svelte-check` → `properties ok`, registry passes, `0 errors`.

- [ ] **Step 6: Commit.**

```bash
git add apps/web/src/lib/properties.ts apps/web/src/lib/note-prop.ts apps/web/src/lib/caver-props.ts apps/web/src/lib/property-defs.ts apps/web/src/components/CommonProps.svelte apps/web/tests/properties.check.ts
git commit -m "web: caver name and note in the property registry" -m "Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>"
```

---

### Task 11: The Cavers panel and the phone's Cavers view

**Goal:** A dockable Cavers panel (and a fourth view of the phone's Notebook tab, beside Photos) lists everyone who has been on a trip with trip count and first and last dates, plus everyone who edited the cave marked "edited"; picked cavers show their Name and Note from the registry; Merge folds one into another; the panel has its own Undo and Redo and a Handbook page.

**Files:**
- Create: `apps/web/src/panels/CaversPanel.svelte`
- Modify: `apps/web/src/lib/workspace.svelte.ts` (import; `PANELS` after `photos` [else after `scans`])
- Modify: `apps/web/src/lib/capabilities.ts` (`FREE_PANELS`, `FREE_HANDBOOK`)
- Modify: `apps/web/src/lib/phone.svelte.ts` (`NotebookView` line 16; `PANEL_TO_TAB`)
- Modify: `apps/web/src/components/PhoneNotebook.svelte`
- Create: `apps/web/src/handbook/pages/cavers.md`
- Modify: `apps/web/src/handbook/pages/notebook.md` (step 2 of "How to use it"; new section before "### Backsights"; Related)
- Modify: `apps/web/src/handbook/index.json`
- Create: `apps/web/src/handbook/shots/cavers.png`; Modify: `apps/web/src/handbook/shots.json` (both by `tools/handbook-shots.mjs`)
- Test: `apps/web/tests/capabilities.check.ts`, `apps/web/tests/handbook.check.ts`, `apps/web/tests/docktidy.check.ts`

**Acceptance Criteria:**
- [ ] View > Cavers opens the panel; on the phone the Notebook tab shows a fourth segment (people icon) that opens it.
- [ ] Each caver row shows trips and "first – last"; someone who only edited shows "edited" and no trips.
- [ ] Picking a caver shows Name and Note; Shift/Ctrl-click picks several and a Note change goes to all.
- [ ] Merge into another caver moves every trip; the panel's Undo (and Ctrl/Cmd+Z in the panel) brings the merged caver back; it never undoes Notebook work.
- [ ] `npm run test:capabilities`, `npm run test:handbook` and `npm run test:docktidy` pass; `npx svelte-check` 0 errors.

**Verify:** `cd apps/web && npm run test:capabilities && npm run test:handbook && npm run test:docktidy && npx svelte-check` → all pass, `0 errors`

**Steps:**

- [ ] **Step 1: See the audits fail first.** In `apps/web/src/lib/workspace.svelte.ts` add `import CaversPanel from '../panels/CaversPanel.svelte';` beside the other panel imports, and in `PANELS` after the `photos` entry [else after `scans`] add `cavers: { title: 'Cavers', component: CaversPanel, width: 380, openWithin: 'stations' },`. Write the component of Step 2, then run `cd apps/web && npm run test:capabilities && npm run test:handbook` → FAIL `panel "cavers" ... classified` and `panel "cavers" has no Handbook page`.

- [ ] **Step 2: Write** `apps/web/src/panels/CaversPanel.svelte`:

```svelte
<script lang="ts">
  // The Cavers panel: everyone who has been on a trip in this cave, with how many trips and the first and last trip
  // dates, plus everyone who edited the cave (the file's people) marked "edited". Derived from the cave each time
  // (crates/cave-team `contributors`); nothing extra is stored. Pick a caver (Shift or Ctrl/Cmd for several) to change
  // the Name and Note, straight from the property registry (lib/property-defs.ts). Merge folds a misspelt caver into the
  // right one: every trip of the one moves to the other. The panel keeps its own Undo and Redo (scope `cavers`). On the
  // phone it is a view of the Notebook tab (components/PhoneNotebook.svelte).
  import { untrack, type Snippet } from 'svelte';
  import { Merge } from '@lucide/svelte';
  import PanelUndo from '../components/PanelUndo.svelte';
  import CommonProps from '../components/CommonProps.svelte';
  import { cave, changed } from '../lib/cave.svelte';
  import { engine, loadEngine, type CaverRow } from '../lib/engine';
  import { loadSubjects } from '../lib/property-defs';

  let { compact = false, lead }: { compact?: boolean; lead?: Snippet } = $props();

  let ready = $state(false);
  loadEngine().then(() => (ready = true));
  const rows = $derived.by<CaverRow[]>(() => {
    void cave.version;
    if (!ready) return [];
    try {
      return engine.caverList();
    } catch {
      return [];
    }
  });
  let picked = $state<string[]>([]);
  // a caver merged away or undone out of existence is no longer picked
  $effect(() => {
    const live = new Set(rows.map((r) => r.id).filter((id): id is string => !!id));
    untrack(() => {
      if (picked.some((id) => !live.has(id))) picked = picked.filter((id) => live.has(id));
    });
  });
  const subjects = $derived.by(() => {
    void cave.version;
    return ready && picked.length ? loadSubjects({ stations: [], shots: [], drawn: [], cavers: picked }) : [];
  });
  const others = $derived(rows.filter((r) => r.id && r.id !== picked[0]));
  let into = $state('');
  let message = $state('');
  const count = $derived(rows.filter((r) => r.id).length);

  function pick(r: CaverRow, e: MouseEvent) {
    if (!r.id) return;
    const id = r.id;
    const many = e.shiftKey || e.metaKey || e.ctrlKey;
    picked = many ? (picked.includes(id) ? picked.filter((x) => x !== id) : [...picked, id]) : [id];
    into = '';
  }
  function merge() {
    const from = picked[0];
    if (!from || !into || from === into) return;
    const r = engine.caverMerge(from, into);
    message = r === 'ok' ? '' : r.replace(/^error: /, '');
    if (r !== 'ok') return;
    picked = [into];
    into = '';
    changed();
  }
  function onKey(e: KeyboardEvent) {
    if (!(e.ctrlKey || e.metaKey) || e.key.toLowerCase() !== 'z') return;
    e.preventDefault();
    if (e.shiftKey ? engine.redo('cavers') : engine.undo('cavers')) changed();
  }
  const dates = (r: CaverRow): string => (!r.first ? '' : r.first === r.last ? r.first : `${r.first} – ${r.last}`);
</script>

<!-- svelte-ignore a11y_no_noninteractive_element_interactions: the panel takes Ctrl/Cmd+Z for its own history -->
<div class="panel" class:compact role="region" aria-label="Cavers" tabindex="-1" onkeydown={onKey}>
  <div class="bar">
    {#if lead}{@render lead()}{/if}
    <PanelUndo scope="cavers" label="in Cavers" />
    <span class="where">{count} {count === 1 ? 'caver' : 'cavers'}</span>
  </div>
  <div class="body">
    {#if !rows.length}
      <p class="empty">No cavers yet. Add people to a trip's Team (the Notebook, or the trip sheet: on the phone Survey &gt; More &gt; Edit trip) and they are listed here.</p>
    {:else}
      <table>
        <thead><tr><th>Name</th><th class="num">Trips</th><th>When</th><th></th></tr></thead>
        <tbody>
          {#each rows as r (r.id ?? `edited:${r.name}`)}
            <tr class:on={!!r.id && picked.includes(r.id)}>
              <td>
                {#if r.id}<button class="name" onclick={(e) => pick(r, e)}>{r.name}</button>{:else}<span class="name only">{r.name}</span>{/if}
                {#if r.note}<span class="note">{r.note}</span>{/if}
              </td>
              <td class="num">{r.trips || ''}</td>
              <td class="when">{dates(r)}</td>
              <td>{#if r.edited}<span class="tag" title="Edited this cave in CaveCAD">edited</span>{/if}</td>
            </tr>
          {/each}
        </tbody>
      </table>
    {/if}
  </div>
  {#if subjects.length}
    <div class="props">
      <CommonProps {subjects} undo={false} />
      {#if picked.length === 1 && others.length}
        <div class="merge">
          <label>Merge into
            <select bind:value={into} aria-label="Merge into">
              <option value="">Choose…</option>
              {#each others as r (r.id)}<option value={r.id}>{r.name}</option>{/each}
            </select>
          </label>
          <button disabled={!into} onclick={merge} title="Every trip of the picked caver moves to this one, and the picked caver is removed (Undo brings it back)"><Merge size={14} /> Merge</button>
        </div>
      {/if}
    </div>
  {/if}
  {#if message}<p class="msg" role="alert">{message}</p>{/if}
</div>

<style>
  .panel { display: flex; flex-direction: column; height: 100%; min-height: 0; outline: none; }
  .bar { display: flex; align-items: center; gap: 6px; padding: 4px 6px; border-bottom: 1px solid var(--line); flex: none; }
  .where { font-size: 12px; color: var(--muted); }
  .body { flex: 1; min-height: 0; overflow: auto; padding: 4px 6px; }
  table { width: 100%; border-collapse: collapse; font-size: 12px; }
  th { text-align: left; font-weight: 600; color: var(--muted); padding: 2px 4px; border-bottom: 1px solid var(--line); }
  td { padding: 3px 4px; border-bottom: 1px solid var(--line); vertical-align: top; }
  tr.on td { background: color-mix(in srgb, var(--accent) 18%, transparent); }
  .num { text-align: right; font-variant-numeric: tabular-nums; }
  .when { white-space: nowrap; color: var(--muted); }
  .name { padding: 0; border: 0; background: none; color: var(--text); font: inherit; font-weight: 600; cursor: pointer; text-align: left; }
  .name.only { font-weight: 400; color: var(--muted); cursor: default; }
  .note { display: block; color: var(--muted); font-size: 11px; }
  .tag { padding: 0 4px; border-radius: 3px; font-size: 10px; background: var(--panel-2); border: 1px solid var(--line); }
  .props { flex: none; border-top: 1px solid var(--line); padding: 6px; max-height: 45%; overflow: auto; }
  .merge { display: flex; align-items: center; gap: 6px; margin-top: 6px; font-size: 12px; }
  .merge button { display: inline-flex; align-items: center; gap: 4px; }
  .empty, .msg { font-size: 12px; color: var(--muted); margin: 6px; }
  .compact .bar { min-height: var(--p-hit, 40px); }
</style>
```

- [ ] **Step 3: Classify and document.** In `apps/web/src/lib/capabilities.ts` add `'cavers'` to the end of `FREE_PANELS` and of `FREE_HANDBOOK`. Create `apps/web/src/handbook/pages/cavers.md`:

```markdown
# Cavers

The Cavers panel lists everyone who has worked on this cave: each person who has been on a trip, with how many trips and the dates of their first and last, and everyone who has edited the cave in CaveCAD, marked "edited".

## When you reach for it

- You want to know who surveyed in this cave, and when each person was last there.
- A name was typed two ways ("A. Ruiz" and "Ana Ruiz") and should be one person.
- You want to fix how someone's name is spelled, or keep a note about them ("rigs the entrance drop").

![The Cavers panel](cavers.png)

## How to use it

1. Open **Cavers** from the View tab. On the phone it is the fourth button on the [Notebook](notebook) screen.
2. The list is worked out from the trips each time. Add people to a trip's **Team** (in the [Notebook](notebook), or on the trip sheet) and they appear here.
3. Click a name to pick it. Its **Name** and **Note** show below the list; change them there. Shift-click or Ctrl-click to pick several and change their notes together.
4. To fold a misspelt name into the right one, pick the misspelt name, choose the right one under **Merge into**, then **Merge**. Every trip of the first moves to the second, and the first is gone.
5. **Undo** in the panel takes back a rename, a note or a Merge.

When you type a team member on a trip, CaveCAD suggests this cave's cavers first (the most recent trips first), then cavers from your other caves on this device, with that cave's name in grey.

## What can go wrong

- **The same person twice**: names that differ only in capitals or spaces are already one caver. Any other difference makes two: Merge them.
- **"edited" with no trips**: that person changed the cave in CaveCAD but is not on any trip's team.
- **An old spelling in an exported survey file**: the export writes the trip's members as they are named now. Rename the caver, then export again.

## Related

- [Notebook](notebook)
- [Survey](survey)
- [Caves](caves)
```

In `apps/web/src/handbook/index.json`, after the object whose `"id"` is `"photos"` [else `"scans"`], insert:

```json
  {
    "id": "cavers",
    "group": "Panels",
    "title": "Cavers",
    "panel": "cavers"
  },
```

In `apps/web/src/handbook/pages/notebook.md`: replace step 2 of "How to use it" (`2. Fill in **Name**, **Date** (as YYYY-MM-DD), **Team** and **Instruments**. Press Enter to keep each one.`) with `2. Fill in **Name**, **Date** (as YYYY-MM-DD) and **Instruments**, pressing Enter to keep each one. Type each person in **Team** and pick them from the list, or press Enter to add a new name.`; before the line `### Backsights` insert:

```markdown
### Trip settings and station prefix

Click **Trip settings** (the sliders button beside the trip list) to open the trip sheet: name, date, team, the station the trip starts from, and a **station prefix**. With prefix `B` the next station after the starting station is `B1`, then `B2`, and so on. Give each team its own prefix before it goes underground and two teams surveying from the same station never use the same names. The sheet warns when another trip already uses the prefix. On the phone the same sheet is under Survey > More > **Edit trip**.
```

and add `- [Cavers](cavers)` at the end of "## Related".

- [ ] **Step 4: The phone.** In `apps/web/src/lib/phone.svelte.ts`: add `| 'cavers'` to the end of `NotebookView` and in `PANEL_TO_TAB` after `photos` [else after `stations`] add `cavers: { tab: 'notebook', notebook: 'cavers' },`. In `apps/web/src/components/PhoneNotebook.svelte`: add `Users` to the lucide import, import `CaversPanel from '../panels/CaversPanel.svelte'`, add `{ id: 'cavers', title: 'Cavers', panel: CaversPanel },` at the end of `VIEWS`, set the switch's `aria-label="Notebook, stations, photos or cavers"`, and make the icon line `{#if v.id === 'notebook'}<BookOpen size={18} />{:else if v.id === 'stations'}<Table2 size={18} />{:else if v.id === 'photos'}<Images size={18} />{:else}<Users size={18} />{/if}` [without Part A: `{#if v.id === 'notebook'}<BookOpen size={18} />{:else if v.id === 'stations'}<Table2 size={18} />{:else}<Users size={18} />{/if}`].

- [ ] **Step 5: The screenshot.** Start the dev server (`cd apps/web && npm run dev`, port 5173), then from the repo root `node tools/handbook-shots.mjs http://localhost:5173`. Keep only the new shot: `git checkout -- $(git diff --name-only apps/web/src/handbook/shots | grep -v 'cavers.png')` and keep `apps/web/src/handbook/shots.json` (it now records the Cavers panel's source hash).

- [ ] **Step 6: Checks.** `cd apps/web && npm run test:capabilities && npm run test:handbook && npm run test:docktidy && npx svelte-check` → all pass, `0 errors`.

- [ ] **Step 7: Commit.**

```bash
git add apps/web/src/panels/CaversPanel.svelte apps/web/src/lib/workspace.svelte.ts apps/web/src/lib/capabilities.ts apps/web/src/lib/phone.svelte.ts apps/web/src/components/PhoneNotebook.svelte apps/web/src/handbook/pages/cavers.md apps/web/src/handbook/pages/notebook.md apps/web/src/handbook/index.json apps/web/src/handbook/shots/cavers.png apps/web/src/handbook/shots.json
git commit -m "web: Cavers panel (desktop dock, phone Notebook view) with Merge and its own undo" -m "Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>"
```

---

### Task 12: Full checks and the two-team check on Pitfall Cave and Plumbline Pit

**Goal:** Every standing check passes, and by hand two phones' worth of trips (Team B and Team C) planned on the desktop, surveyed offline and synced back in both orders give one cave with no shared station names and one list of cavers, on Pitfall Cave and on Plumbline Pit.

**Files:**
- No new files. Fixes found here go in the file they belong to, with a test, in their own commit.
- Test: the whole workspace and `apps/web` checks

**Acceptance Criteria:**
- [ ] `cargo fmt -p cave-doc -p cave-team -p cave-notebook -p cave-session -p cave-formats -p cave-wasm --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test`, the wasm32 build line and `python3 tools/make_code_index.py --check` pass.
- [ ] `cd apps/web && npm test` and `npx svelte-check` pass (0 errors).
- [ ] By hand on Pitfall Cave: Team B and Team C trips planned on the desktop (prefixes B, C, same start), each surveyed on its own phone, synced back in both orders: stations B1, B2, C1, C2 all present, no duplicate-name warning, the same caver typed on both phones listed once, Merge works and undoes.
- [ ] By hand on Plumbline Pit: a prefixed trip starting at a pitch station names its stations from the prefix and the pitch leg shows no invented bearing.
- [ ] An exported Compass file's team line lists the trip's members.

**Verify:** `export PATH=/opt/homebrew/opt/rustup/bin:$PATH && cargo test && cd apps/web && npm test && npx svelte-check` → all pass, `0 errors`

**Steps:**

- [ ] **Step 1: The Rust checks.**

```bash
export PATH=/opt/homebrew/opt/rustup/bin:$PATH
cargo fmt -p cave-doc -p cave-team -p cave-notebook -p cave-session -p cave-formats -p cave-wasm --check
cargo clippy --all-targets -- -D warnings
cargo test
cargo build --target wasm32-unknown-unknown -p cave-id -p cave-store -p cave-log -p cave-geom -p cave-doc -p cave-survey -p cave-notebook -p cave-scans -p cave-pattern -p cave-snap -p cave-geo -p cave-oplog -p cave-lidar -p cave-shield -p cave-photo -p cave-team
python3 tools/make_code_index.py --check
```

Expected: fmt silent, clippy silent, every test passes, the wasm32 build finishes, the index is current.

- [ ] **Step 2: The web checks.** `cd apps/web && npm test && npx svelte-check` → every check prints its ok line, `0 errors`.

- [ ] **Step 3: Plan two teams on the desktop (Pitfall Cave).** `cd apps/web && npm run dev`; open http://localhost:5173 at desktop size. Open Pitfall Cave from the Cave Shelf (keep it: make one change so it is your own copy). Right-click the last station of MAIN TRUNK on the Map and choose "New trip from <station>": the trip sheet opens with Start set to that station. Name it "Team B", set Prefix `B`, add Team "Ana Ruiz" and "Ben Ott". Repeat for "Team C" with Prefix `C` and Team "Carl Hale". Type `B` in Team C's Prefix first: the warning names Team B; change it to `C`. Type `B2` in a prefix: the reason shows and it is not kept. View > Cavers lists Ana Ruiz, Ben Ott and Carl Hale, each with 1 trip.

- [ ] **Step 4: Two phones.** Home > File > **Sync to phone…** saves the sync file. Open a normal Chrome window and a private window, both at http://localhost:5173 with DevTools' device toolbar on (iPhone size): two phones with their own storage. On each, Settings > Cave > **Sync from desktop** and pick the file. Phone 1: Survey > More > Trip: pick Team B; Edit trip shows prefix B and the start station. In the Notebook tab, the To box suggests B1; add a leg, then B2. Add "ana ruiz" and "Dana Lee" to the team: the list suggests Ana Ruiz (this cave) first. Phone 2: pick Team C, add two legs (C1, C2), add "Ana Ruiz" and "Eli Park". On a phone, change Team B's prefix to `D` and back to `B` in Edit trip: the Survey screen's next station follows at once.

- [ ] **Step 5: Sync back in both orders.** On each phone Settings > Cave > **Sync to desktop** (save the file). On the desktop bring in Phone 2's file, then Phone 1's (Home > File > Sync from phone…). Check: stations B1, B2, C1, C2 exist; no "stations share a name" line; Cavers lists Ana Ruiz once (2 trips), Ben Ott, Carl Hale, Dana Lee, Eli Park, and the desktop's own name marked "edited". Bring in Phone 1's file again: "Already in sync". Start from a fresh copy of the planned cave on a second desktop browser profile and bring them in the other order (Phone 1, then Phone 2): the Stations table and the Cavers list are the same.

- [ ] **Step 6: Merge and export.** Add "Ana Ruis" to Team C, then in Cavers pick Ana Ruis, Merge into Ana Ruiz: Ana Ruiz now has both trips; the Cavers panel's Undo brings Ana Ruis back and the Notebook's Undo is untouched; Merge again. Pick Ana Ruiz and set a Note; pick two cavers and change both notes at once. Export > Compass (.dat): the Team C header line reads "Carl Hale, Ana Ruiz, Eli Park" (the members as named now).

- [ ] **Step 7: Plumbline Pit (vertical guard).** Open Plumbline Pit; New trip from a station at the top of a shaft in ENTRANCE DROP with prefix `P`. On a phone (as in Step 4), add a near-vertical leg (inclination -88°): it is named P1, the next suggestion is P2, and the Map and the station detail show no bearing invented for the pitch leg.

- [ ] **Step 8: Commit** only if Steps 1-7 needed fixes (each with its test):

```bash
git add -A crates apps/web docs/CODE-INDEX.md
git commit -m "Trips, teams and cavers: fixes from the full and by-hand checks" -m "Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>"
```

---

## Self-review: Part E requirements to tasks

| Spec requirement (Part E, and the Product decisions it serves) | Task |
| --- | --- |
| `Kind::Caver` with `CaverName`, `CaverNote`; id from `Id::from_name("caver|" + key)`, case and spaces ignored | 1 (kind, fields), 2 (`caver_id`, `name_key`) |
| `Kind::TripMember` with `MemberTrip`, `MemberCaver`, `MemberRole`; id from trip and caver; removing someone removes the member | 1, 2 (`member_id`, `remove_member`) |
| `TripTeam` unchanged in meaning; imports (Compass, Walls, Survex, Therion) fill it and make cavers and members (split on commas, semicolons, "and") | 2 (`split_team`, `import_team`), 4 (`to_document`) |
| Exports write members' names when a trip has members, else `TripTeam` | 2 (`team_text`), 4 (`from_document`) |
| Rename sets `CaverName`, id unchanged | 2 (`rename`), 5 (door), 10 (`caver.name`) |
| Merge moves every member (new entities, old removed) and removes the merged caver | 2 (`merge`), 5, 11 (Merge UI) |
| New fields in the permanent list | 1 |
| Rules in `crates/cave-team` (wasm32-safe), doors in `cave-wasm`; on the wasm32 build line | 2, 5 |
| Cavers view: desktop panel, phone Notebook view beside Photos; trip count, first and last dates; editors (`UserRow`) marked "edited"; derived each time | 2 (`contributors`), 5 (`editor_names`, `caver_list`), 11 |
| Caver name and note are properties in `lib/property-defs.ts` | 10 |
| Team field as chips; suggestions: this cave's cavers (recent trips first, not those on the trip), then other caves' with cave name in grey | 7 (ranking), 8 (`TeamField`) |
| Tap or Enter picks; Enter on a new name makes a new caver; a name from another cave makes a caver here with the same id | 8, 2 (`ensure_caver` from name) |
| Device-wide index `lib/caver-index.ts` in IndexedDB, updated on save, no other cave opened, never in a cave or sync file unless picked | 7 |
| Trip sheet on the phone (Survey > More > Trip > New trip, Edit trip) and desktop (shelf New trip, trip properties): name, date, team, starting station, prefix | 9 (and Deviation 2 for the start field) |
| Prefix: next-station suggestion starts at `B1` and counts; `TripPrefix` Text | 1, 3 (Rust: notebook and Survey session), 6 (`suggestNext`) |
| Phone warns when another trip uses the prefix | 2 (`prefix_clashes`), 5, 9 |
| A trip planned on the desktop and synced to a phone, or set up in the field | 9, 3 (session reads start and prefix), 12 (by hand) |
| Several teams, one cave: same result in any order; repeats harmless | 1 (random convergence), 2 (two-device tests), 3 (desktop + two teams in all six orders, repeat), 12 |
| Tests: name key; same caver and member offline converge; different members kept; Merge moves members, order-independent; import split | 2, 4 |
| Undo scope where edits happen (`notebook` for the sheet and Notebook, `cavers` for the panel); per-panel undo rule | 5 (scoped doors), 6 (`Scope`), 11 (`PanelUndo`, keys) |
| Stable ids, edits are ops, field names permanent, no file change for a new kind | 1, 2 |
| Pitfall Cave and Plumbline Pit checks; standing checks | 12 |
| Handbook page for a new panel (existing tests require it) | 11 |
