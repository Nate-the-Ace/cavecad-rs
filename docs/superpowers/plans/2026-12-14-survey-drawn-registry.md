# Stations, Shots and Drawn Things on the Registry Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers-extended-cc:subagent-driven-development (recommended) or superpowers-extended-cc:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Every setting of a station, a leg or splay, and a drawn line, area or symbol that the cave already stores is a property in the registry (station Name, Status, Who has it, Team note, read-only Fixed E/N/elev.; shot Left out of length, No bearing recorded, Class, read-only Kind, Decl., Sweep; drawn Symbol and All stretches; one shared Trip for shots, drawn things, photos, clips and voice notes), and a Map line over two levels gets Other level in Actions.

**Architecture:** No new fields and no format change: every setting writes a field that exists. The engine gains small setters (`cave-draw`: shot switches in `set_shot`, `set_shot_class`, `set_station_field`, `set_stroke_trip`; `cave-notebook`: `move_shot_to_trip`), readers (`cave-scene` `StationDetail`/`ShotDetail`, `cave-wasm` `line_info`) and doors (`cave-wasm`), each one undo step. The web app keeps the rules engine-free (`lib/station-props.ts`, `lib/shot-props.ts`, `lib/line-props.ts`, `lib/trip-prop.ts`, tested in Node by `tests/properties.check.ts`), wires them into `lib/property-defs.ts`, and teaches `lib/properties.ts` two things: a setting only one thing at a time may take (`one`), and one thing that holds some of each (`MIXED`, read VARIOUS). Other level becomes a shared helper (`lib/line-level.ts`) used by the Map's toast and the picked line's Actions.

**Tech Stack:** Rust 2024 (cave-draw, cave-notebook, cave-scene, cave-wasm), Svelte 5 runes, TypeScript, Node `--experimental-strip-types` check scripts.

**Spec:** `docs/superpowers/specs/2026-12-14-survey-drawn-registry-design.md` (approved; decisions marked "for review" are implemented as written). **Mockup:** `docs/prototypes/registry-survey-drawn-mockup.html` (where it differs from the spec, the spec wins).

**User decisions (already made):**
- "Station: Name (one station only, renamed through the Notebook's engine path), Status, Who has it, Team note; Fixed X/Y/Z read-only; section sketch placement is not a setting."
- "Shot: Left out of length, No bearing recorded (never invents or deletes data), Trip (move the shot), Instrument class; leg/splay, declination and sweep read-only."
- "Drawn: Symbol (symbols only), Trip, straight stretches as a press-style setting (mixed reads VARIOUS); Other level stays an action; tags, pen widths, leader attach points out."
- "Read-only rows reuse piece 1's `control: 'info'`."
- "Go ahead with the recommended choices" (spec decisions 5 to 21, implemented as written).
- "Trip is ONE shared `trip` prop for shots, drawn objects AND media" (the media piece's `media.trip` is folded into it in Task 9).
- "Stay on branch feat/clip-lidar; no new branch."

**Ground rules for every task** (from `CLAUDE.md`):
- Toolchain first on PATH: `export PATH=/opt/homebrew/opt/rustup/bin:$PATH`.
- Rust checks before a Rust commit: `cargo fmt -p <crate>` (never the whole workspace), `cargo clippy -p <crate> --all-targets -- -D warnings`, `cargo test -p <crate>`, the wasm32 line, `python3 tools/make_code_index.py` then `--check`.
- Web checks before a web commit: `cd apps/web && npx svelte-check` (0 errors) and the task's check scripts (`npm run test:properties`, `test:ribbongroups`, `test:media`, `test:readonly`).
- No field is added, so `crates/cave-doc/tests/field-names.lock` and the museum are untouched; `cargo test -p cave-sqlite --test museum` must still pass.
- Station and shot edits are one undo step in `stations`; a drawn thing's edits in its view's history (`change_line`).
- Ribbon content fits `--ribbon-body` (two short rows); the ribbon never changes height.
- **Re-read before editing.** The media piece (photos, clips, voice) has just landed on this branch and another agent may still be touching `lib/property-defs.ts`, `lib/voice-props.ts` and `lib/ribbon-groups.ts`. Every task that edits a web file re-reads it first; the `old_string` blocks below are the code as of commit `cecbf77`. If a block no longer matches, apply the same change to the code as it now reads.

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
| `crates/cave-draw/Cargo.toml` | modify | depends on `cave-survey` (`ShotClass`, `PLUMB_DEG`) |
| `crates/cave-draw/src/lib.rs` | modify | `DrawError::{NoBearing, NoTrip}`; `set_station_field`; `set_stroke_trip` |
| `crates/cave-draw/src/station_survey.rs` | modify | `ShotEdit.exclude_from_length/azimuth_omitted` (`Option<bool>`), the No bearing refusal; `set_shot_class` |
| `crates/cave-draw/tests/registry_settings.rs` | create | the new setters, refusals, convergence |
| `crates/cave-notebook/src/edit.rs`, `src/lib.rs` | modify | `move_shot_to_trip` |
| `crates/cave-notebook/tests/notebook.rs` | modify | the move keeps the cave; refusals; convergence |
| `crates/cave-scene/src/detail.rs`, `src/lib.rs` | modify | `StationDetail.status/assigned/fixed`; `ShotDetail.trip_id/...`; `SweepInfo` |
| `crates/cave-scene/tests/station_detail.rs` | modify | the new readers |
| `crates/cave-wasm/src/lib.rs` | modify | `Said`; `set_shot` takes the two switches; doors `rename_station`, `set_station_status`, `set_station_assigned`, `set_shot_class`, `move_shot_to_trip`, `set_line_trip`; `line_info.trip/points`; door tests |
| `apps/web/src/lib/engine.ts` | modify | wrappers; `StationDetail`, `ShotEdit`, `ShotDetail`, `lineInfo` types |
| `apps/web/src/lib/readonly.ts` | modify | the six new writes |
| `apps/web/src/lib/properties.ts` | modify | `GROUPS` (Name, Lead; Trip after Lead; Info last); `Prop.one`; `MIXED` |
| `apps/web/src/lib/station-props.ts` | create | Name, Status, Who has it, Team note, Fixed E/N/elev. |
| `apps/web/src/lib/shot-props.ts` | create | Class, Kind, Decl., Sweep |
| `apps/web/src/lib/line-props.ts` | create | Symbol, All stretches, `straightState` |
| `apps/web/src/lib/trip-prop.ts` | create | the one Trip |
| `apps/web/src/lib/line-level.ts` | create | Other level, shared by the Map's toast and Actions |
| `apps/web/src/lib/property-defs.ts` | modify | the new props wired to the engine; `mediaTripProp` replaced |
| `apps/web/src/lib/media-props.ts` | modify | `mediaTripProp` removed |
| `apps/web/src/lib/symbols.ts` | modify | `symbolChoices()` |
| `apps/web/src/lib/ribbon-groups.ts`, `lib/pick-facts.ts` | modify | `DrawnFacts.otherLevel`, action `other-level` |
| `apps/web/src/components/RegistryGroup.svelte`, `CommonProps.svelte` | modify | a refused text goes back; two-choice segmented shows words and VARIOUS; the phone shows refusals |
| `apps/web/src/components/PickActions.svelte`, `Viewport3D.svelte` | modify | Other level through `lib/line-level.ts` |
| `apps/web/tests/properties.check.ts`, `ribbon-groups.check.ts`, `media.check.ts` | modify | the new cases |
| `CLAUDE.md`, `apps/web/src/handbook/pages/stations.md`, `map.md`, `docs/CODE-INDEX.md` | modify | docs |

---

### Task 1: Shot switches, class, station field and drawn trip in cave-draw

**Goal:** `cave-draw` can write a shot's Left out of length and No bearing recorded (leaving them alone when a caller does not ask, refusing No bearing where it would invent due north), a shot's class, one field of a station's lead mark, and a drawn thing's trip; the `set_shot` door accepts the two switches and says the refusal in words.

**Files:**
- Modify: `crates/cave-draw/Cargo.toml` (`[dependencies]`)
- Modify: `crates/cave-draw/src/lib.rs` (`DrawError`; after `set_station_mark`; after `set_stroke_kind`; the `pub use station_survey` line)
- Modify: `crates/cave-draw/src/station_survey.rs` (`ShotEdit`, `set_shot`, `shot_now`; new `set_shot_class`)
- Create: `crates/cave-draw/tests/registry_settings.rs`
- Modify: `crates/cave-wasm/src/lib.rs` (`set_shot` door; new `Said` before `scoped_edit`)

**Acceptance Criteria:**
- [ ] `cargo test -p cave-draw` passes, including the six tests of `tests/registry_settings.rs`.
- [ ] `ShotEdit { exclude_from_length: None, azimuth_omitted: None, ..now }` writes nothing; turning No bearing on for a shot with no azimuth and no back azimuth whose inclination is missing or under 85° is `Err(DrawError::NoBearing)`; with a kept reading only `ShotAzimuthOmitted` is written.
- [ ] `cargo test -p cave-scene -p cave-notebook -p cave-wasm` still pass (the struct change compiles everywhere).

**Verify:** `export PATH=/opt/homebrew/opt/rustup/bin:$PATH && cargo test -p cave-draw -p cave-scene -p cave-notebook -p cave-wasm` → all `ok`, 0 failed.

**Steps:**

- [ ] **Step 1: Write the failing tests.** Create `crates/cave-draw/tests/registry_settings.rs`:

```rust
//! A shot's switches and class, one field of a station's lead mark, and a drawn thing's trip (spec
//! 2026-12-14-survey-drawn-registry): only what changes is written, refusals change nothing, and two editors' changes
//! give the same cave in either order.

use cave_doc::{Action, ActorId, Document, Field, Kind, Value};
use cave_draw::{
    DrawError, ShotEdit, set_shot, set_shot_class, set_station_field, set_stroke_trip, shot_now,
};
use cave_id::Id;

#[derive(Clone, Copy)]
struct Ids {
    trip: Id,
    other: Id,
    a: Id,
    b: Id,
    shot: Id,
    line: Id,
}

/// Two trips in metres, stations A1 and A2, a 5 m leg between them with bearing `az` and inclination `inc`, and a
/// wall drawn on the Map.
fn cave(az: Option<f64>, inc: Option<f64>) -> (Document, Ids) {
    let mut doc = Document::new(ActorId(1));
    let ids = Ids {
        trip: Id::from_name("trip"),
        other: Id::from_name("trip2"),
        a: Id::from_name("a"),
        b: Id::from_name("b"),
        shot: Id::from_name("shot"),
        line: Id::from_name("line"),
    };
    let mut acts = vec![
        Action::Create { id: ids.trip, kind: Kind::Trip },
        Action::Create { id: ids.other, kind: Kind::Trip },
        Action::Create { id: ids.a, kind: Kind::Station },
        Action::Create { id: ids.b, kind: Kind::Station },
        Action::Create { id: ids.shot, kind: Kind::Shot },
        Action::Create { id: ids.line, kind: Kind::Feature },
    ];
    let mut set = |id: Id, field: Field, value: Value| acts.push(Action::Set { id, field, value });
    set(ids.a, Field::StationLabel, Value::Text("A1".into()));
    set(ids.b, Field::StationLabel, Value::Text("A2".into()));
    set(ids.shot, Field::ShotTrip, Value::Ref(Some(ids.trip)));
    set(ids.shot, Field::ShotFrom, Value::Ref(Some(ids.a)));
    set(ids.shot, Field::ShotTo, Value::Ref(Some(ids.b)));
    set(ids.shot, Field::ShotDistance, Value::Number(Some(5.0)));
    set(ids.shot, Field::ShotAzimuth, Value::Number(az));
    set(ids.shot, Field::ShotInclination, Value::Number(inc));
    set(ids.line, Field::FeatureView, Value::Text("map".into()));
    set(ids.line, Field::FeatureType, Value::Text("wall".into()));
    doc.edit(acts).unwrap();
    (doc, ids)
}

/// Two editors make their changes on their own copies of `base`; their ops applied in both orders give one cave.
fn converges(
    base: &Document,
    a: impl Fn(&Document) -> Vec<Action>,
    b: impl Fn(&Document) -> Vec<Action>,
) {
    let copy = |actor: u64| {
        let mut d = Document::new(ActorId(actor));
        for op in base.snapshot() {
            d.apply(&op).unwrap();
        }
        d
    };
    let (mut x, mut y) = (copy(2), copy(3));
    let ax = a(&x);
    let ox = x.edit(ax).unwrap().ops;
    let ay = b(&y);
    let oy = y.edit(ay).unwrap().ops;
    let (mut p, mut q) = (copy(4), copy(5));
    for op in ox.iter().chain(&oy) {
        p.apply(op).unwrap();
    }
    for op in oy.iter().chain(&ox) {
        q.apply(op).unwrap();
    }
    assert_eq!(p, q, "either order gives the same cave");
    assert_ne!(p, *base, "the edits did something");
}

#[test]
fn the_two_new_switches_are_written_only_when_asked_and_changed() {
    let (doc, ids) = cave(Some(45.0), Some(10.0));
    let now = shot_now(&doc, ids.shot).unwrap();
    assert_eq!(
        (now.exclude_from_length, now.azimuth_omitted),
        (Some(false), Some(false))
    );
    let left_out = ShotEdit {
        exclude_from_length: None,
        azimuth_omitted: None,
        ..now
    };
    assert!(
        set_shot(&doc, ids.shot, left_out).unwrap().is_empty(),
        "a caller that leaves them out leaves them as they are"
    );
    let on = ShotEdit {
        exclude_from_length: Some(true),
        ..now
    };
    assert_eq!(
        set_shot(&doc, ids.shot, on).unwrap(),
        vec![Action::Set {
            id: ids.shot,
            field: Field::ShotExcludeFromLength,
            value: Value::Flag(true),
        }]
    );
}

#[test]
fn no_bearing_recorded_never_invents_due_north() {
    let omit = |doc: &Document, shot: Id| {
        set_shot(
            doc,
            shot,
            ShotEdit {
                azimuth_omitted: Some(true),
                ..shot_now(doc, shot).unwrap()
            },
        )
    };
    let (doc, ids) = cave(None, Some(10.0));
    assert_eq!(
        omit(&doc, ids.shot),
        Err(DrawError::NoBearing),
        "sloping with no bearing: it would be drawn due north"
    );
    let (doc, ids) = cave(None, None);
    assert_eq!(
        omit(&doc, ids.shot),
        Err(DrawError::NoBearing),
        "no inclination is no evidence of a pitch"
    );
    let (doc, ids) = cave(None, Some(-88.0));
    assert_eq!(omit(&doc, ids.shot).unwrap().len(), 1, "a pitch may have no bearing");
    let (doc, ids) = cave(Some(45.0), Some(10.0));
    assert_eq!(
        omit(&doc, ids.shot).unwrap(),
        vec![Action::Set {
            id: ids.shot,
            field: Field::ShotAzimuthOmitted,
            value: Value::Flag(true),
        }],
        "a kept reading: only the switch is written, the reading stays and still places the leg"
    );
}

#[test]
fn a_shots_class_is_one_of_four_and_blank_clears_it() {
    let (mut doc, ids) = cave(Some(45.0), Some(10.0));
    let a = set_shot_class(&doc, ids.shot, " Ridge ").unwrap();
    assert_eq!(
        a,
        vec![Action::Set {
            id: ids.shot,
            field: Field::ShotClass,
            value: Value::Text("ridge".into()),
        }]
    );
    doc.edit(a).unwrap();
    assert!(set_shot_class(&doc, ids.shot, "ridge").unwrap().is_empty(), "unchanged: nothing");
    assert_eq!(set_shot_class(&doc, ids.shot, "bogus"), Err(DrawError::BadStroke));
    assert_eq!(
        set_shot_class(&doc, ids.shot, "").unwrap(),
        vec![Action::Set {
            id: ids.shot,
            field: Field::ShotClass,
            value: Value::Text(String::new()),
        }]
    );
    assert_eq!(
        set_shot_class(&doc, ids.a, "feature"),
        Err(DrawError::NoStations),
        "a station is not a shot"
    );
}

#[test]
fn a_station_field_changes_alone_and_only_the_lead_mark() {
    let (mut doc, ids) = cave(Some(45.0), Some(10.0));
    let a = set_station_field(&doc, ids.a, Field::StationStatus, " pushed ").unwrap();
    assert_eq!(a.len(), 1);
    doc.edit(a).unwrap();
    let b = set_station_field(&doc, ids.a, Field::StationAssigned, "Ana").unwrap();
    assert_eq!(
        b,
        vec![Action::Set {
            id: ids.a,
            field: Field::StationAssigned,
            value: Value::Text("Ana".into()),
        }],
        "Who is written alone: the status stays as stored"
    );
    doc.edit(b).unwrap();
    assert_eq!(doc.entity(ids.a).unwrap().text(Field::StationStatus), "pushed");
    assert!(set_station_field(&doc, ids.a, Field::StationAssigned, "Ana").unwrap().is_empty());
    assert_eq!(
        set_station_field(&doc, ids.a, Field::StationLabel, "X"),
        Err(DrawError::BadStroke),
        "the name has its own edit"
    );
    assert_eq!(
        set_station_field(&doc, ids.shot, Field::StationStatus, "open"),
        Err(DrawError::NoStations)
    );
}

#[test]
fn a_drawn_things_trip_must_be_a_trip_of_the_cave() {
    let (mut doc, ids) = cave(Some(45.0), Some(10.0));
    let a = set_stroke_trip(&doc, ids.line, ids.other).unwrap();
    assert_eq!(
        a,
        vec![Action::Set {
            id: ids.line,
            field: Field::FeatureTrip,
            value: Value::Ref(Some(ids.other)),
        }]
    );
    doc.edit(a).unwrap();
    assert!(set_stroke_trip(&doc, ids.line, ids.other).unwrap().is_empty());
    assert_eq!(
        set_stroke_trip(&doc, ids.line, ids.a),
        Err(DrawError::NoTrip),
        "a station is not a trip"
    );
    assert_eq!(
        set_stroke_trip(&doc, ids.line, Id::from_name("nowhere")),
        Err(DrawError::NoTrip)
    );
    assert_eq!(
        set_stroke_trip(&doc, ids.shot, ids.trip),
        Err(DrawError::NoStations),
        "a shot is not a drawing"
    );
}

#[test]
fn two_editors_in_either_order_give_the_same_cave() {
    let (base, ids) = cave(Some(45.0), Some(10.0));
    converges(
        &base,
        |d| {
            let mut v = set_shot_class(d, ids.shot, "feature").unwrap();
            v.extend(set_station_field(d, ids.a, Field::StationStatus, "open").unwrap());
            v.extend(
                set_shot(
                    d,
                    ids.shot,
                    ShotEdit {
                        exclude_from_length: Some(true),
                        ..shot_now(d, ids.shot).unwrap()
                    },
                )
                .unwrap(),
            );
            v
        },
        |d| {
            let mut v = set_shot_class(d, ids.shot, "ridge").unwrap();
            v.extend(set_station_field(d, ids.a, Field::StationAssigned, "Ana").unwrap());
            v.extend(set_stroke_trip(d, ids.line, ids.other).unwrap());
            v
        },
    );
}
```

- [ ] **Step 2: Run them to see them fail.**

Run: `export PATH=/opt/homebrew/opt/rustup/bin:$PATH && cargo test -p cave-draw --test registry_settings`
Expected: compile errors (`set_shot_class`, `set_station_field`, `set_stroke_trip`, `DrawError::NoBearing`, `NoTrip`, the `ShotEdit` fields do not exist).

- [ ] **Step 3: The dependency.** In `crates/cave-draw/Cargo.toml` under `[dependencies]`, after `cave-pattern = { path = "../cave-pattern" }`, add:

```toml
cave-survey = { path = "../cave-survey" }
```

(`cave-survey` depends only on `cave-id`, `cave-doc` and `cave-sweep`: no cycle.)

- [ ] **Step 4: The two errors.** In `crates/cave-draw/src/lib.rs` replace

```rust
    /// A line style that is not `linetype;scale;density`.
    BadStyle,
}
```

with

```rust
    /// A line style that is not `linetype;scale;density`.
    BadStyle,
    /// "No bearing recorded" asked of a shot that has no bearing at all and is not a pitch: it would be drawn due north.
    NoBearing,
    /// There is no such trip.
    NoTrip,
}
```

- [ ] **Step 5: The shot switches and the refusal.** In `crates/cave-draw/src/station_survey.rs` replace

```rust
    /// Held as measured when the survey is adjusted.
    pub no_adjust: bool,
}
```

with

```rust
    /// Held as measured when the survey is adjusted.
    pub no_adjust: bool,
    /// Left out of length totals; `None` leaves it as it is.
    pub exclude_from_length: Option<bool>,
    /// The notes record no bearing (a plumbed pitch); `None` leaves it as it is. Readings are never touched. Turning it
    /// on is refused for a shot with no bearing at all that is not a pitch ([`DrawError::NoBearing`]).
    pub azimuth_omitted: Option<bool>,
}
```

Replace

```rust
/// Sets what is measured on a shot: only what differs from now is written. A distance must be zero or
/// more, a bearing finite, an inclination between -90 and 90 degrees.
```

with

```rust
/// Sets what is measured on a shot: only what differs from now is written. A distance must be zero or
/// more, a bearing finite, an inclination between -90 and 90 degrees. The two switches that are `None` are left as
/// they are. No bearing recorded is refused for a shot that would then be placed due north: no azimuth and no back
/// azimuth, and an inclination that is missing or under `cave_survey::PLUMB_DEG`.
```

In the same function replace

```rust
        return Err(DrawError::BadStroke);
    }
    let mut actions = Vec::new();
    let mut number = |field: Field, want: Option<f64>, scale: f64| {
```

with

```rust
        return Err(DrawError::BadStroke);
    }
    if edit.azimuth_omitted == Some(true) && !e.flag(Field::ShotAzimuthOmitted) {
        let inclination = edit.inclination.or(edit.back_inclination.map(|b| -b));
        if edit.azimuth.is_none()
            && edit.back_azimuth.is_none()
            && inclination.is_none_or(|i| i.abs() < cave_survey::PLUMB_DEG)
        {
            return Err(DrawError::NoBearing);
        }
    }
    let mut actions = Vec::new();
    let mut number = |field: Field, want: Option<f64>, scale: f64| {
```

and replace

```rust
        (Field::ShotNoAdjust, edit.no_adjust),
    ] {
        if e.flag(field) != want {
            actions.push(Action::Set {
                id: shot,
                field,
                value: Value::Flag(want),
            });
        }
    }
    Ok(actions)
}
```

with

```rust
        (Field::ShotNoAdjust, edit.no_adjust),
    ] {
        if e.flag(field) != want {
            actions.push(Action::Set {
                id: shot,
                field,
                value: Value::Flag(want),
            });
        }
    }
    for (field, want) in [
        (Field::ShotExcludeFromLength, edit.exclude_from_length),
        (Field::ShotAzimuthOmitted, edit.azimuth_omitted),
    ] {
        if let Some(want) = want
            && e.flag(field) != want
        {
            actions.push(Action::Set {
                id: shot,
                field,
                value: Value::Flag(want),
            });
        }
    }
    Ok(actions)
}

/// Actions that set a shot's instrument class (`feature`, `ridge`, `generic`, `backsight`, in any case; blank clears
/// it). For a splay it decides the layer that draws it; for a leg it is kept and shown. Anything else is refused.
pub fn set_shot_class(doc: &Document, shot: Id, class: &str) -> Result<Vec<Action>, DrawError> {
    let e = doc
        .entity(shot)
        .filter(|e| e.kind() == Kind::Shot)
        .ok_or(DrawError::NoStations)?;
    let t = class.trim().to_ascii_lowercase();
    let value = if t.is_empty() {
        String::new()
    } else {
        cave_survey::ShotClass::parse(&t)
            .ok_or(DrawError::BadStroke)?
            .name()
            .to_string()
    };
    if e.text(Field::ShotClass) == value {
        return Ok(Vec::new());
    }
    Ok(vec![Action::Set {
        id: shot,
        field: Field::ShotClass,
        value: Value::Text(value),
    }])
}
```

In `shot_now` replace

```rust
        no_adjust: e.flag(Field::ShotNoAdjust),
    })
}
```

with

```rust
        no_adjust: e.flag(Field::ShotNoAdjust),
        exclude_from_length: Some(e.flag(Field::ShotExcludeFromLength)),
        azimuth_omitted: Some(e.flag(Field::ShotAzimuthOmitted)),
    })
}
```

- [ ] **Step 6: The station field and the drawn trip.** In `crates/cave-draw/src/lib.rs` replace

```rust
pub use station_survey::{
    ShotEdit, Walls, WallsSource, factor_of, note_sources, set_note, set_shot,
    set_station_benchmark, set_station_walls, set_walls_at, shot_now, walls_at, walls_source,
};
```

with

```rust
pub use station_survey::{
    ShotEdit, Walls, WallsSource, factor_of, note_sources, set_note, set_shot, set_shot_class,
    set_station_benchmark, set_station_walls, set_walls_at, shot_now, walls_at, walls_source,
};
```

After the closing brace of `pub fn set_station_mark(...)` (the line `    Ok(actions)\n}` that ends it, before `/// Adds a text to a new stroke's actions`), add:

```rust
/// Actions that change one part of a station's lead mark, `StationStatus` or `StationAssigned`, compared with the
/// station as it is now, so a status set by someone else is never written back by a change of who has it. Blank clears
/// it; nothing is written when it is unchanged. Any other field is refused.
pub fn set_station_field(
    doc: &Document,
    station: Id,
    field: Field,
    text: &str,
) -> Result<Vec<Action>, DrawError> {
    if !matches!(field, Field::StationStatus | Field::StationAssigned) {
        return Err(DrawError::BadStroke);
    }
    let e = doc
        .entity(station)
        .filter(|e| e.kind() == Kind::Station)
        .ok_or(DrawError::NoStations)?;
    let value: String = text.trim().chars().take(MAX_TEXT).collect();
    if e.text(field) == value {
        return Ok(Vec::new());
    }
    Ok(vec![Action::Set {
        id: station,
        field,
        value: Value::Text(value),
    }])
}
```

After the closing brace of `pub fn set_stroke_kind(...)` add:

```rust
/// Actions that say which trip a drawn thing goes with (`FeatureTrip`): the trip must exist. Nothing when it already does.
pub fn set_stroke_trip(doc: &Document, id: Id, trip: Id) -> Result<Vec<Action>, DrawError> {
    drawn_in(doc, id).ok_or(DrawError::NoStations)?;
    doc.entity(trip)
        .filter(|t| t.kind() == Kind::Trip)
        .ok_or(DrawError::NoTrip)?;
    if doc.entity(id).and_then(|e| e.reference(Field::FeatureTrip)) == Some(trip) {
        return Ok(Vec::new());
    }
    Ok(vec![Action::Set {
        id,
        field: Field::FeatureTrip,
        value: Value::Ref(Some(trip)),
    }])
}
```

- [ ] **Step 7: The `set_shot` door takes the switches and says the refusal in words.** In `crates/cave-wasm/src/lib.rs`, before the doc line of `fn scoped_edit` (the line starting `/// Runs an edit as one undoable edit in the history of`), add:

```rust
/// An error already in plain words: `scoped_edit` shows an error with `{:?}`, which would quote a `String`.
struct Said(String);

impl std::fmt::Debug for Said {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}
```

Replace the doc comment and struct head of `set_shot`

```rust
/// Changes what is measured on a shot. `edit` is JSON `{distance, azimuth, inclination, back_azimuth,
/// back_inclination, exclude_from_plot, exclude_from_all, no_adjust}` (metres, degrees, null for not
/// measured). Writes only what changed, as one undoable edit.
```

with

```rust
/// Changes what is measured on a shot. `edit` is JSON `{distance, azimuth, inclination, back_azimuth,
/// back_inclination, exclude_from_plot, exclude_from_all, no_adjust, exclude_from_length?, azimuth_omitted?}` (metres,
/// degrees, null for not measured; a switch left out stays as it is). Writes only what changed, as one undoable edit in
/// `stations`. No bearing recorded on a shot it would place due north is refused in words.
```

Replace

```rust
        #[serde(default)]
        no_adjust: bool,
    }
    let (Ok(shot), Ok(e)) = (id.parse::<cave_id::Id>(), serde_json::from_str::<E>(edit)) else {
```

with

```rust
        #[serde(default)]
        no_adjust: bool,
        #[serde(default)]
        exclude_from_length: Option<bool>,
        #[serde(default)]
        azimuth_omitted: Option<bool>,
    }
    let (Ok(shot), Ok(e)) = (id.parse::<cave_id::Id>(), serde_json::from_str::<E>(edit)) else {
```

and replace

```rust
        no_adjust: e.no_adjust,
    };
    station_edit(|doc| cave_draw::set_shot(doc, shot, edit))
}
```

with

```rust
        no_adjust: e.no_adjust,
        exclude_from_length: e.exclude_from_length,
        azimuth_omitted: e.azimuth_omitted,
    };
    scoped_edit("stations", |doc| {
        cave_draw::set_shot(doc, shot, edit).map_err(|e| {
            Said(match e {
                cave_draw::DrawError::NoBearing => "this shot has no bearing and is not a pitch: with No bearing recorded it would be drawn due north".into(),
                e => format!("{e:?}"),
            })
        })
    })
}
```

- [ ] **Step 8: Run the tests and the checks.**

```bash
export PATH=/opt/homebrew/opt/rustup/bin:$PATH
cargo fmt -p cave-draw -p cave-wasm
cargo test -p cave-draw -p cave-scene -p cave-notebook -p cave-wasm
cargo clippy -p cave-draw -p cave-wasm --all-targets -- -D warnings
cargo build --target wasm32-unknown-unknown -p cave-id -p cave-store -p cave-log -p cave-geom -p cave-doc -p cave-survey -p cave-notebook -p cave-scans -p cave-pattern -p cave-snap -p cave-geo -p cave-oplog -p cave-shield -p cave-photo -p cave-depth -p cave-voice -p cave-team -p cave-fold -p cave-cloudwalls
python3 tools/make_code_index.py && python3 tools/make_code_index.py --check
```

Expected: all pass (the existing `a_shot_edits_in_metres_and_degrees_and_undoes` in cave-scene still writes 3 actions: `shot_now` returns the switches as they are, so nothing else is written); clippy clean; the index is current.

- [ ] **Step 9: Commit**

```bash
git add crates/cave-draw/Cargo.toml crates/cave-draw/src/lib.rs crates/cave-draw/src/station_survey.rs crates/cave-draw/tests/registry_settings.rs crates/cave-wasm/src/lib.rs Cargo.lock docs/CODE-INDEX.md
git commit -m "feat(draw): shot length and no-bearing switches, shot class, station lead field, drawn trip

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>"
```

---

### Task 2: Move a shot to another trip without moving the cave (cave-notebook)

**Goal:** `cave_notebook::move_shot_to_trip` moves a shot onto another trip's page so that nothing in the cave moves: distance and walls are converted into the new trip's unit, the declination its bearing was reduced with is pinned when the new trip's differs, its survey order is kept, and a move between trips that hold the tape differently is refused.

**Files:**
- Modify: `crates/cave-notebook/src/edit.rs` (imports; new function after `rename_station`)
- Modify: `crates/cave-notebook/src/lib.rs` (`pub use edit::{...}`)
- Modify: `crates/cave-notebook/tests/notebook.rs` (append)

**Acceptance Criteria:**
- [ ] `cargo test -p cave-notebook` passes, including `moving_a_shot_to_another_trip_never_moves_the_cave`, `a_move_that_would_change_the_cave_or_goes_nowhere_is_refused` and `a_move_and_a_reading_in_either_order_give_the_same_cave`.
- [ ] Moving Pitfall's first shot from its feet trip (declination −4.66) to a metre trip at +10: the stored distance becomes the old length in metres, `ShotAzimuth` is unchanged, `ShotDeclination` is −4.66, and the new page shows the same tape (metres) and the same compass reading; one Undo puts it back.
- [ ] The wasm32 build still passes.

**Verify:** `export PATH=/opt/homebrew/opt/rustup/bin:$PATH && cargo test -p cave-notebook` → all `ok`, 0 failed.

**Steps:**

- [ ] **Step 1: Write the failing tests.** Append to `crates/cave-notebook/tests/notebook.rs`:

```rust
use cave_doc::{Action, Value};
use cave_notebook::{EditError, move_shot_to_trip};

/// A trip in metres with its own declination, added after the cave's others.
fn metric_trip(doc: &mut Document, h: &mut History, declination: f64) -> Id {
    let mut ids = SeqIds::new(0xfeed);
    let (trip, a) = new_trip(doc, &mut ids, "METRIC").unwrap();
    apply(doc, h, a);
    apply(
        doc,
        h,
        vec![
            Action::Set {
                id: trip,
                field: Field::TripDistanceUnit,
                value: Value::Text("m".into()),
            },
            Action::Set {
                id: trip,
                field: Field::TripDeclination,
                value: Value::Number(Some(declination)),
            },
        ],
    );
    trip
}

#[test]
fn moving_a_shot_to_another_trip_never_moves_the_cave() {
    let mut doc = load("PitfallCave");
    let mut h = History::new();
    let trip = trips(&doc)[0].id;
    let (row, shot) = first_shot_row(&doc, trip);
    let (tape, compass) = {
        let r = &page(&doc, trip).unwrap().rows[row];
        (r.distance.unwrap(), r.az_fs.unwrap())
    };
    let true_bearing = doc.entity(shot).unwrap().number(Field::ShotAzimuth).unwrap();
    let decl = doc.entity(trip).unwrap().number(Field::TripDeclination).unwrap();
    let other = metric_trip(&mut doc, &mut h, 10.0);
    let a = move_shot_to_trip(&doc, shot, other).unwrap();
    apply(&mut doc, &mut h, a);
    let e = doc.entity(shot).unwrap();
    assert_eq!(e.reference(Field::ShotTrip), Some(other));
    assert!(
        (e.number(Field::ShotDistance).unwrap() - tape).abs() < 1e-9,
        "kept in the new trip's unit (metres), the same length"
    );
    assert!(
        (e.number(Field::ShotAzimuth).unwrap() - true_bearing).abs() < 1e-9,
        "the true bearing stays"
    );
    assert_eq!(
        e.number(Field::ShotDeclination),
        Some(decl),
        "it keeps the declination it was reduced with"
    );
    let p = page(&doc, other).unwrap();
    let now = p.rows.iter().find(|r| r.shot == Some(shot)).unwrap();
    assert!((now.distance.unwrap() - tape).abs() < 1e-9, "the page shows the same tape");
    assert!(
        (now.az_fs.unwrap() - compass).abs() < 1e-9,
        "and the same compass reading"
    );
    h.undo(&mut doc).unwrap();
    assert_eq!(
        doc.entity(shot).unwrap().reference(Field::ShotTrip),
        Some(trip),
        "one undo step puts it back"
    );
}

#[test]
fn a_move_that_would_change_the_cave_or_goes_nowhere_is_refused() {
    let mut doc = load("PitfallCave");
    let mut h = History::new();
    let trip = trips(&doc)[0].id;
    let (_, shot) = first_shot_row(&doc, trip);
    let other = metric_trip(&mut doc, &mut h, 0.0);
    apply(
        &mut doc,
        &mut h,
        vec![Action::Set {
            id: other,
            field: Field::TripTapeMode,
            value: Value::Text("horizontal".into()),
        }],
    );
    assert!(
        matches!(move_shot_to_trip(&doc, shot, other), Err(EditError::Invalid(_))),
        "a slope tape read as a horizontal one would move the station"
    );
    assert_eq!(move_shot_to_trip(&doc, shot, shot), Err(EditError::NoSuchTrip));
    assert!(
        move_shot_to_trip(&doc, shot, trip).unwrap().is_empty(),
        "already there: nothing to do"
    );
}

#[test]
fn a_move_and_a_reading_in_either_order_give_the_same_cave() {
    let mut base = load("PitfallCave");
    let mut h = History::new();
    let trip = trips(&base)[0].id;
    let (_, shot) = first_shot_row(&base, trip);
    let other = metric_trip(&mut base, &mut h, 10.0);
    let copy = |actor: u64| {
        let mut d = Document::new(ActorId(actor));
        for op in base.snapshot() {
            d.apply(&op).unwrap();
        }
        d
    };
    let (mut x, mut y) = (copy(2), copy(3));
    let ax = move_shot_to_trip(&x, shot, other).unwrap();
    let ox = x.edit(ax).unwrap().ops;
    let ay = set_reading(&y, shot, Reading::InclinationFs, Some(-12.0)).unwrap();
    let oy = y.edit(ay).unwrap().ops;
    let (mut p, mut q) = (copy(4), copy(5));
    for op in ox.iter().chain(&oy) {
        p.apply(op).unwrap();
    }
    for op in oy.iter().chain(&ox) {
        q.apply(op).unwrap();
    }
    assert_eq!(p, q);
}
```

Run: `export PATH=/opt/homebrew/opt/rustup/bin:$PATH && cargo test -p cave-notebook --test notebook move`
Expected: compile error (`move_shot_to_trip` is not exported).

- [ ] **Step 2: The function.** In `crates/cave-notebook/src/edit.rs` replace

```rust
use cave_draw::{DrawError, Walls, WallsSource, set_walls_at, shot_now, walls_source};
```

with

```rust
use cave_draw::{
    DrawError, Walls, WallsSource, factor_of, set_walls_at, shot_now, walls_source,
};
```

After the closing brace of `pub fn rename_station(...)` add:

```rust
/// Moves a shot onto another trip's page without moving the cave (spec 2026-12-14-survey-drawn-registry, decision
/// 10): its tape and walls are turned into the new trip's unit so they stay the same in metres, and when the new trip's
/// declination differs from the one its bearing was reduced with, the shot keeps that one as its own, so its true
/// bearing and the compass reading on the page both stay. Its place in survey order (which is cave-wide) is kept.
/// Refused when the two trips hold the tape differently (slope or horizontal), which would move where it lands.
pub fn move_shot_to_trip(doc: &Document, shot: Id, trip: Id) -> Result<Vec<Action>, EditError> {
    let e = shot_entity(doc, shot)?;
    let to = doc
        .entity(trip)
        .filter(|t| t.kind() == Kind::Trip)
        .ok_or(EditError::NoSuchTrip)?;
    let from_id = e.reference(Field::ShotTrip);
    if from_id == Some(trip) {
        return Ok(Vec::new());
    }
    let from = from_id.and_then(|t| doc.entity(t));
    let horizontal =
        |t: Option<&cave_doc::Entity>| t.is_some_and(|t| t.text(Field::TripTapeMode) == "horizontal");
    if horizontal(from) != horizontal(Some(to)) {
        return Err(EditError::Invalid(
            "the two trips hold the tape differently (slope and horizontal)",
        ));
    }
    let mut actions = vec![Action::Set {
        id: shot,
        field: Field::ShotTrip,
        value: Value::Ref(Some(trip)),
    }];
    let (was, now) = (factor_of(doc, from_id), factor_of(doc, Some(trip)));
    if (was - now).abs() > 1e-12 {
        for field in [
            Field::ShotDistance,
            Field::ShotLeft,
            Field::ShotRight,
            Field::ShotUp,
            Field::ShotDown,
        ] {
            if let Some(v) = e.number(field) {
                actions.push(Action::Set {
                    id: shot,
                    field,
                    value: Value::Number(Some(v * was / now)),
                });
            }
        }
    }
    let used = applied_declination(e, from);
    if e.number(Field::ShotDeclination).is_none()
        && (used - applied_declination(e, Some(to))).abs() > 1e-9
    {
        actions.push(Action::Set {
            id: shot,
            field: Field::ShotDeclination,
            value: Value::Number(Some(used)),
        });
    }
    Ok(actions)
}
```

- [ ] **Step 3: Export it.** In `crates/cave-notebook/src/lib.rs` replace

```rust
pub use edit::{
    EditError, Reading, TripField, TripRemoval, add_shot, new_cave, new_trip, remove_shot,
    remove_trip, rename_station, set_cave_name, set_notes, set_reading, set_trip_declination,
    set_trip_field, set_walls, trip_removal,
};
```

with

```rust
pub use edit::{
    EditError, Reading, TripField, TripRemoval, add_shot, move_shot_to_trip, new_cave, new_trip,
    remove_shot, remove_trip, rename_station, set_cave_name, set_notes, set_reading,
    set_trip_declination, set_trip_field, set_walls, trip_removal,
};
```

- [ ] **Step 4: Run the tests and the checks.**

```bash
export PATH=/opt/homebrew/opt/rustup/bin:$PATH
cargo fmt -p cave-notebook
cargo test -p cave-notebook
cargo clippy -p cave-notebook --all-targets -- -D warnings
cargo build --target wasm32-unknown-unknown -p cave-id -p cave-store -p cave-log -p cave-geom -p cave-doc -p cave-survey -p cave-notebook -p cave-scans -p cave-pattern -p cave-snap -p cave-geo -p cave-oplog -p cave-shield -p cave-photo -p cave-depth -p cave-voice -p cave-team -p cave-fold -p cave-cloudwalls
python3 tools/make_code_index.py && python3 tools/make_code_index.py --check
```

Expected: all pass; clippy clean.

- [ ] **Step 5: Commit**

```bash
git add crates/cave-notebook/src/edit.rs crates/cave-notebook/src/lib.rs crates/cave-notebook/tests/notebook.rs docs/CODE-INDEX.md
git commit -m "feat(notebook): move a shot to another trip without moving the cave

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>"
```

---

### Task 3: What a station and a shot show (cave-scene readers)

**Goal:** `StationDetail` carries the lead mark (`status`, `assigned`) and, for a fixed station, `fixed` (east, north, elevation in metres); `ShotDetail` carries `trip_id`, `exclude_from_length`, `azimuth_omitted`, `class`, `declination` (its own), `applied_declination` (own, else the trip's) and `sweep` (`SweepInfo`).

**Files:**
- Modify: `crates/cave-scene/src/detail.rs`
- Modify: `crates/cave-scene/src/lib.rs` (`pub use detail::{...}`)
- Modify: `crates/cave-scene/tests/station_detail.rs` (append)

**Acceptance Criteria:**
- [ ] `cargo test -p cave-scene` passes, including `a_station_shows_its_lead_mark_and_where_a_fixed_one_is_fixed` and `a_shot_shows_its_trip_switches_class_declination_and_sweep`.
- [ ] `fixed` is `None` unless all three of `StationFixedX/Y/Z` are set; `applied_declination` is the shot's own when set, else the trip's, else `None`; `sweep` counts the splays sharing its `ShotSweep` and numbers them from 1 in survey order.

**Verify:** `export PATH=/opt/homebrew/opt/rustup/bin:$PATH && cargo test -p cave-scene` → all `ok`, 0 failed.

**Steps:**

- [ ] **Step 1: Write the failing tests.** Append to `crates/cave-scene/tests/station_detail.rs`:

```rust
use cave_doc::{Action, Value};

fn shots(doc: &Document, splay: bool) -> Vec<Id> {
    let mut v: Vec<Id> = doc
        .ids_of(Kind::Shot)
        .into_iter()
        .filter(|id| doc.entity(*id).unwrap().flag(Field::ShotSplay) == splay)
        .collect();
    v.sort();
    v
}

#[test]
fn a_station_shows_its_lead_mark_and_where_a_fixed_one_is_fixed() {
    let mut doc = pitfall();
    let a1 = station(&doc, "A1");
    let set = |field: Field, value: Value| Action::Set {
        id: a1,
        field,
        value,
    };
    doc.edit(vec![
        set(Field::StationStatus, Value::Text("pushed".into())),
        set(Field::StationAssigned, Value::Text("Ana".into())),
        set(Field::StationFixedX, Value::Number(Some(100.0))),
        set(Field::StationFixedY, Value::Number(Some(200.0))),
    ])
    .unwrap();
    let d = station_detail(&doc, true, a1).unwrap();
    assert_eq!((d.status.as_str(), d.assigned.as_str()), ("pushed", "Ana"));
    assert_eq!(d.fixed, None, "two of three numbers is not a fixed point");
    doc.edit(vec![set(Field::StationFixedZ, Value::Number(Some(-3.0)))])
        .unwrap();
    assert_eq!(
        station_detail(&doc, true, a1).unwrap().fixed,
        Some([100.0, 200.0, -3.0])
    );
}

#[test]
fn a_shot_shows_its_trip_switches_class_declination_and_sweep() {
    let mut doc = pitfall();
    let leg = shots(&doc, false)[0];
    let trip = doc.entity(leg).unwrap().reference(Field::ShotTrip).unwrap();
    let d = cave_scene::shot_detail(&doc, leg).unwrap();
    assert_eq!(d.trip_id, trip.to_string());
    assert!(!d.exclude_from_length && !d.azimuth_omitted && d.class.is_empty());
    assert_eq!((d.declination, d.sweep.is_none()), (None, true));
    assert_eq!(
        d.applied_declination,
        doc.entity(trip).unwrap().number(Field::TripDeclination),
        "the trip's, when it has none of its own"
    );
    let set = |id: Id, field: Field, value: Value| Action::Set { id, field, value };
    doc.edit(vec![
        set(leg, Field::ShotExcludeFromLength, Value::Flag(true)),
        set(leg, Field::ShotAzimuthOmitted, Value::Flag(true)),
        set(leg, Field::ShotClass, Value::Text("ridge".into())),
        set(leg, Field::ShotDeclination, Value::Number(Some(4.0))),
    ])
    .unwrap();
    let d = cave_scene::shot_detail(&doc, leg).unwrap();
    assert!(d.exclude_from_length && d.azimuth_omitted);
    assert_eq!(
        (d.class.as_str(), d.declination, d.applied_declination),
        ("ridge", Some(4.0), Some(4.0))
    );
    let splays = shots(&doc, true);
    let first = splays[0].to_string();
    doc.edit(
        splays[..3]
            .iter()
            .map(|s| set(*s, Field::ShotSweep, Value::Text(first.clone())))
            .collect(),
    )
    .unwrap();
    let sweep = cave_scene::shot_detail(&doc, splays[2])
        .unwrap()
        .sweep
        .expect("a splay in a sweep");
    assert_eq!((sweep.first.as_str(), sweep.count), (first.as_str(), 3));
    assert!((1..=3).contains(&sweep.index));
    let from = doc.entity(splays[2]).unwrap().reference(Field::ShotFrom).unwrap();
    assert_eq!(sweep.at, doc.entity(from).unwrap().text(Field::StationLabel));
    assert!(cave_scene::shot_detail(&doc, splays[3]).unwrap().sweep.is_none());
}
```

Run: `export PATH=/opt/homebrew/opt/rustup/bin:$PATH && cargo test -p cave-scene --test station_detail`
Expected: compile errors (no field `status`, `fixed`, `trip_id`, ...).

- [ ] **Step 2: The station reader.** In `crates/cave-scene/src/detail.rs` replace the module comment's last sentence

```rust
//! with the thing that holds it so an edit goes to the right place, and whether it is a benchmark.
//! Elevation only, never a plan position.
```

with

```rust
//! with the thing that holds it so an edit goes to the right place, whether it is a benchmark, the team's lead mark,
//! and, for a fixed station only, where it is fixed (read-only; nothing here ever takes a coordinate).
```

Replace

```rust
    /// The team's own note on the station (what the Note reads and writes when no survey note is written there).
    pub team_note: String,
}
```

with

```rust
    /// The team's own note on the station (what the Note reads and writes when no survey note is written there).
    pub team_note: String,
    /// The team's mark: `open`, `assigned`, `pushed`, `closed`, `not a lead` (empty: none).
    pub status: String,
    /// Who has the lead.
    pub assigned: String,
    /// Where a fixed station is fixed (east, north, elevation; metres), when all three are set.
    pub fixed: Option<[f64; 3]>,
}
```

and in `station_detail` replace

```rust
        team_note: e.text(Field::StationTeamNote),
    })
}
```

with

```rust
        team_note: e.text(Field::StationTeamNote),
        status: e.text(Field::StationStatus),
        assigned: e.text(Field::StationAssigned),
        fixed: match (
            e.number(Field::StationFixedX),
            e.number(Field::StationFixedY),
            e.number(Field::StationFixedZ),
        ) {
            (Some(x), Some(y), Some(z)) => Some([x, y, z]),
            _ => None,
        },
    })
}
```

- [ ] **Step 3: The shot reader.** Replace

```rust
    /// Why the survey cannot use it, in words (empty when it is used).
    pub problem: String,
}
```

with

```rust
    /// Why the survey cannot use it, in words (empty when it is used).
    pub problem: String,
    /// The trip it belongs to (an id as text; empty for none).
    pub trip_id: String,
    /// Left out of length totals.
    pub exclude_from_length: bool,
    /// The notes record no bearing for it (a plumbed pitch).
    pub azimuth_omitted: bool,
    /// The class the instrument gave it (`feature`, `ridge`, `generic`, `backsight`; empty for none).
    pub class: String,
    /// Its own declination (degrees), when it has one.
    pub declination: Option<f64>,
    /// The declination its bearing was reduced with: its own, else its trip's, else none.
    pub applied_declination: Option<f64>,
    /// Where a splay taken in a sweep sits in it.
    pub sweep: Option<SweepInfo>,
}

/// Where a splay taken in a sweep (an instrument's scan mode) sits in it.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct SweepInfo {
    /// The sweep, as `ShotSweep` holds it (its first shot's id).
    pub first: String,
    /// Its place in the sweep, 1 first, in survey order.
    pub index: usize,
    /// How many splays the sweep has.
    pub count: usize,
    /// The station it was taken at.
    pub at: String,
}

fn sweep_of(doc: &Document, shot: Id) -> Option<SweepInfo> {
    let e = doc.entity(shot)?;
    let first = e.text(Field::ShotSweep);
    if first.is_empty() {
        return None;
    }
    let mut members: Vec<(f64, Id)> = doc
        .ids_of(cave_doc::Kind::Shot)
        .into_iter()
        .filter(|id| {
            doc.entity(*id)
                .is_some_and(|x| x.text(Field::ShotSweep) == first)
        })
        .map(|id| {
            (
                doc.entity(id)
                    .and_then(|x| x.number(Field::ShotOrder))
                    .unwrap_or(f64::MAX),
                id,
            )
        })
        .collect();
    members.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
    Some(SweepInfo {
        index: members.iter().position(|m| m.1 == shot).map_or(1, |i| i + 1),
        count: members.len(),
        at: label_of(doc, e.reference(Field::ShotFrom)),
        first,
    })
}
```

and in `shot_detail` replace

```rust
        note: e.text(Field::ShotNote),
        problem,
    })
}
```

with

```rust
        note: e.text(Field::ShotNote),
        problem,
        trip_id: trip_ref.map(|t| t.to_string()).unwrap_or_default(),
        exclude_from_length: e.flag(Field::ShotExcludeFromLength),
        azimuth_omitted: e.flag(Field::ShotAzimuthOmitted),
        class: e.text(Field::ShotClass),
        declination: e.number(Field::ShotDeclination),
        applied_declination: e.number(Field::ShotDeclination).or_else(|| {
            trip_ref
                .and_then(|t| doc.entity(t))
                .and_then(|t| t.number(Field::TripDeclination))
        }),
        sweep: sweep_of(doc, shot),
    })
}
```

- [ ] **Step 4: Export `SweepInfo`.** In `crates/cave-scene/src/lib.rs` replace

```rust
pub use detail::{NoteField, ShotDetail, StationDetail, WallsOut, shot_detail, station_detail};
```

with

```rust
pub use detail::{
    NoteField, ShotDetail, StationDetail, SweepInfo, WallsOut, shot_detail, station_detail,
};
```

- [ ] **Step 5: Run the tests and the checks.**

```bash
export PATH=/opt/homebrew/opt/rustup/bin:$PATH
cargo fmt -p cave-scene
cargo test -p cave-scene
cargo clippy -p cave-scene --all-targets -- -D warnings
python3 tools/make_code_index.py && python3 tools/make_code_index.py --check
```

Expected: all pass; clippy clean.

- [ ] **Step 6: Commit**

```bash
git add crates/cave-scene/src/detail.rs crates/cave-scene/src/lib.rs crates/cave-scene/tests/station_detail.rs docs/CODE-INDEX.md
git commit -m "feat(scene): station lead mark and fixed point; shot trip, switches, class, declination, sweep

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>"
```

---
### Task 4: Doors in cave-wasm, line_info trip and points, engine.ts wrappers

**Goal:** Every new setter is one undoable door (station and shot edits in `stations`, a drawn thing's trip in its view), a refused rename says which name is taken, `line_info` gives a line's trip and fit-point count, and `lib/engine.ts` exposes all of it with the new `StationDetail`, `ShotEdit`, `ShotDetail` and `lineInfo` fields, classified in `lib/readonly.ts`.

**Files:**
- Modify: `crates/cave-wasm/src/lib.rs` (doors after `set_station_benchmark`; `line_info`; new test module at the end)
- Modify: `apps/web/src/lib/engine.ts` (wasm import line; `ShotEdit`, `ShotDetail`, `StationDetail`; wrappers after `setStationMark`; `lineInfo`)
- Modify: `apps/web/src/lib/readonly.ts` (`WRITES`)

**Acceptance Criteria:**
- [ ] `cargo test -p cave-wasm` passes, including the four tests of `registry_door_tests`.
- [ ] `rename_station(A1, "A2")` returns `error: another station is already called A2`; `rename_station(A1, "ENT")` is undone by `undo("stations")`.
- [ ] After the wasm rebuild, `npx svelte-check` reports 0 errors and `npm run test:readonly` passes.

**Verify:** `export PATH=/opt/homebrew/opt/rustup/bin:$PATH && cargo test -p cave-wasm && wasm-pack build crates/cave-wasm --target web --out-dir "$PWD/apps/web/src/wasm" --out-name cave_wasm --dev && (cd apps/web && npx svelte-check && npm run test:readonly)` → 0 failed; `svelte-check found 0 errors`; `readonly ok`.

**Steps:**

- [ ] **Step 1: Write the failing door tests.** Append to the end of `crates/cave-wasm/src/lib.rs`:

```rust
#[cfg(test)]
mod registry_door_tests {
    use super::*;

    fn open_pitfall() {
        let json = std::fs::read_to_string(format!(
            "{}/../cave-survey/tests/golden/PitfallCave.json",
            env!("CARGO_MANIFEST_DIR")
        ))
        .unwrap();
        assert!(!open_demo(&json).starts_with("error"));
    }

    fn station_id(label: &str) -> String {
        DOC.with(|d| {
            let slot = d.borrow();
            let doc = slot.as_ref().unwrap();
            doc.ids_of(cave_doc::Kind::Station)
                .into_iter()
                .find(|id| doc.entity(*id).unwrap().text(cave_doc::Field::StationLabel) == label)
                .unwrap()
                .to_string()
        })
    }

    /// The first leg in survey order (Pitfall's A1 -> A2).
    fn first_leg() -> String {
        DOC.with(|d| {
            let slot = d.borrow();
            let doc = slot.as_ref().unwrap();
            let mut legs: Vec<(f64, cave_id::Id)> = doc
                .ids_of(cave_doc::Kind::Shot)
                .into_iter()
                .filter(|id| !doc.entity(*id).unwrap().flag(cave_doc::Field::ShotSplay))
                .map(|id| {
                    (
                        doc.entity(id)
                            .unwrap()
                            .number(cave_doc::Field::ShotOrder)
                            .unwrap_or(f64::MAX),
                        id,
                    )
                })
                .collect();
            legs.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
            legs[0].1.to_string()
        })
    }

    fn station(id: &str) -> serde_json::Value {
        serde_json::from_str(&station_detail(id, false)).unwrap()
    }

    fn shot(id: &str) -> serde_json::Value {
        serde_json::from_str(&shot_detail(id)).unwrap()
    }

    #[test]
    fn a_rename_from_the_ribbon_is_one_step_in_stations_and_a_taken_name_is_refused_in_words() {
        open_pitfall();
        let a1 = station_id("A1");
        assert_eq!(
            rename_station(&a1, "A2"),
            "error: another station is already called A2"
        );
        assert_eq!(rename_station(&a1, "  "), "error: a station needs a name");
        assert_eq!(rename_station(&a1, "ENT"), "ok");
        assert_eq!(station(&a1)["label"], "ENT");
        assert!(undo("stations"));
        assert_eq!(station(&a1)["label"], "A1");
    }

    #[test]
    fn status_and_who_are_written_one_at_a_time() {
        open_pitfall();
        let a5 = station_id("A5");
        assert_eq!(set_station_status(&a5, "pushed"), "ok");
        assert_eq!(set_station_assigned(&a5, "Ana"), "ok");
        let d = station(&a5);
        assert_eq!(
            (d["status"].as_str(), d["assigned"].as_str()),
            (Some("pushed"), Some("Ana"))
        );
        assert!(undo("stations"));
        assert_eq!(station(&a5)["status"], "pushed", "undoing Who leaves the Status");
        assert_eq!(station(&a5)["assigned"], "");
    }

    #[test]
    fn a_shot_moves_trip_and_takes_a_class_as_steps_in_stations() {
        open_pitfall();
        let leg = first_leg();
        let trips: Vec<serde_json::Value> = serde_json::from_str(&notebook_trips()).unwrap();
        let from = shot(&leg)["trip_id"].as_str().unwrap().to_string();
        let to = trips
            .iter()
            .map(|t| t["id"].as_str().unwrap().to_string())
            .find(|t| *t != from)
            .unwrap();
        assert_eq!(move_shot_to_trip(&leg, &to), "ok");
        assert_eq!(shot(&leg)["trip_id"], to.as_str());
        assert_eq!(set_shot_class(&leg, "feature"), "ok");
        assert_eq!(shot(&leg)["class"], "feature");
        assert!(set_shot_class(&leg, "bogus").starts_with("error"));
        assert!(undo("stations") && undo("stations"));
        assert_eq!(shot(&leg)["trip_id"], from.as_str());
    }

    #[test]
    fn no_bearing_is_refused_in_words_where_it_would_invent_one() {
        open_pitfall();
        let leg = first_leg();
        let d = shot(&leg);
        let edit = |azimuth: serde_json::Value, inclination: serde_json::Value| {
            serde_json::json!({
                "distance": d["distance"], "azimuth": azimuth, "inclination": inclination,
                "back_azimuth": null, "back_inclination": null,
                "exclude_from_plot": d["exclude_from_plot"], "exclude_from_all": d["exclude_from_all"],
                "no_adjust": d["no_adjust"], "azimuth_omitted": true
            })
            .to_string()
        };
        assert!(
            set_shot(&leg, &edit(serde_json::Value::Null, serde_json::json!(10.0)))
                .starts_with("error: this shot has no bearing")
        );
        assert_eq!(shot(&leg)["azimuth"], d["azimuth"], "nothing changed");
        assert_eq!(set_shot(&leg, &edit(d["azimuth"].clone(), d["inclination"].clone())), "ok");
        let after = shot(&leg);
        assert_eq!(after["azimuth_omitted"], true);
        assert_eq!(after["azimuth"], d["azimuth"], "the kept reading stays");
    }
}
```

Run: `export PATH=/opt/homebrew/opt/rustup/bin:$PATH && cargo test -p cave-wasm registry_door_tests`
Expected: compile errors (`rename_station`, `set_station_status`, ... are not defined).

- [ ] **Step 2: The doors.** In `crates/cave-wasm/src/lib.rs`, after the closing brace of `pub fn set_station_benchmark(...)`, add:

```rust
/// A notebook refusal in words (`NameTaken` names the name; `Invalid` says why).
fn edit_words(e: cave_notebook::EditError, name: &str) -> Said {
    Said(match e {
        cave_notebook::EditError::NameTaken => format!("another station is already called {name}"),
        cave_notebook::EditError::Invalid(why) => why.to_string(),
        e => format!("{e:?}"),
    })
}

/// Renames a station from the picked-things tab or the phone's strip: one undoable edit in the Stations history (the
/// Notebook's own rename stays in its history). A name another station has, or no name, is refused in words.
#[wasm_bindgen]
pub fn rename_station(id: &str, name: &str) -> String {
    let Some(station) = parse_id(id) else {
        return "error: no such station".into();
    };
    let wanted = name.trim().to_string();
    scoped_edit("stations", |doc| {
        cave_notebook::rename_station(doc, station, name).map_err(|e| edit_words(e, &wanted))
    })
}

/// A station's status (`open`, `assigned`, `pushed`, `closed`, `not a lead`; empty for none). Only the status is
/// written, compared with the station as it is now. One undoable edit in Stations.
#[wasm_bindgen]
pub fn set_station_status(id: &str, status: &str) -> String {
    let Some(station) = parse_id(id) else {
        return "error: no such station".into();
    };
    station_edit(|doc| {
        cave_draw::set_station_field(doc, station, cave_doc::Field::StationStatus, status)
    })
}

/// Who has a station's lead (empty for nobody). Only that is written. One undoable edit in Stations.
#[wasm_bindgen]
pub fn set_station_assigned(id: &str, who: &str) -> String {
    let Some(station) = parse_id(id) else {
        return "error: no such station".into();
    };
    station_edit(|doc| {
        cave_draw::set_station_field(doc, station, cave_doc::Field::StationAssigned, who)
    })
}

/// A shot's instrument class (`feature`, `ridge`, `generic`, `backsight`; empty clears it). One undoable edit in Stations.
#[wasm_bindgen]
pub fn set_shot_class(id: &str, class: &str) -> String {
    let Some(shot) = parse_id(id) else {
        return "error: no such shot".into();
    };
    station_edit(|doc| cave_draw::set_shot_class(doc, shot, class))
}

/// Moves a shot to another trip without moving the cave (`cave_notebook::move_shot_to_trip`). One undoable edit in
/// Stations; a refusal is said in words.
#[wasm_bindgen]
pub fn move_shot_to_trip(id: &str, trip: &str) -> String {
    let (Some(shot), Some(trip)) = (parse_id(id), parse_id(trip)) else {
        return "error: no such shot or trip".into();
    };
    scoped_edit("stations", |doc| {
        cave_notebook::move_shot_to_trip(doc, shot, trip).map_err(|e| edit_words(e, ""))
    })
}

/// Which trip a drawn thing goes with (it must be a trip of the cave). One undoable edit in the history of the view it
/// was drawn in.
#[wasm_bindgen]
pub fn set_line_trip(id: &str, trip: &str) -> String {
    let Some(trip) = parse_id(trip) else {
        return "error: no such trip".into();
    };
    change_line(id, |doc, line| cave_draw::set_stroke_trip(doc, line, trip))
}
```

- [ ] **Step 3: `line_info` gives the trip and the fit-point count.** Replace the doc line

```rust
/// What a drawn line is: JSON `{"kind","view","closed"}`, or `null` when `id` is not a drawn line.
```

with

```rust
/// What a drawn line is: JSON `{"kind","view","closed","flip","text","note","style","straight","trip","points"}`
/// (`trip` the `FeatureTrip` id or empty, `points` how many fit points it has), or `null` when `id` is not a drawn line.
```

and in the function replace

```rust
            let closed = match (
                e.get(cave_doc::Field::FeaturePath),
                e.get(cave_doc::Field::FeatureAnchored),
            ) {
                (cave_doc::Value::Path(Some(cave_geom::Path::Spline { closed, .. })), _) => closed,
                (_, cave_doc::Value::Anchored(Some(a))) => a.closed,
                _ => false,
            };
            Some(serde_json::json!({"kind": e.text(cave_doc::Field::FeatureType), "view": view, "closed": closed, "flip": e.flag(cave_doc::Field::FeatureFlip), "text": e.text(cave_doc::Field::FeatureText), "note": e.text(cave_doc::Field::FeatureNote), "style": e.text(cave_doc::Field::FeatureStyle), "straight": e.text(cave_doc::Field::FeatureStraight)}))
```

with

```rust
            let (closed, points) = match (
                e.get(cave_doc::Field::FeaturePath),
                e.get(cave_doc::Field::FeatureAnchored),
            ) {
                (
                    cave_doc::Value::Path(Some(cave_geom::Path::Spline { closed, points, .. })),
                    _,
                ) => (closed, points.len()),
                (cave_doc::Value::Path(Some(cave_geom::Path::Polyline { vertices, .. })), _) => {
                    (false, vertices.len())
                }
                (_, cave_doc::Value::Anchored(Some(a))) => (a.closed, a.points.len()),
                _ => (false, 0),
            };
            let trip = e
                .reference(cave_doc::Field::FeatureTrip)
                .map(|t| t.to_string())
                .unwrap_or_default();
            Some(serde_json::json!({"kind": e.text(cave_doc::Field::FeatureType), "view": view, "closed": closed, "flip": e.flag(cave_doc::Field::FeatureFlip), "text": e.text(cave_doc::Field::FeatureText), "note": e.text(cave_doc::Field::FeatureNote), "style": e.text(cave_doc::Field::FeatureStyle), "straight": e.text(cave_doc::Field::FeatureStraight), "trip": trip, "points": points}))
```

- [ ] **Step 4: Run the Rust tests and checks.**

```bash
export PATH=/opt/homebrew/opt/rustup/bin:$PATH
cargo fmt -p cave-wasm
cargo test -p cave-wasm
cargo clippy -p cave-wasm --all-targets -- -D warnings
python3 tools/make_code_index.py && python3 tools/make_code_index.py --check
```

Expected: all pass; clippy clean.

- [ ] **Step 5: engine.ts types.** Re-read `apps/web/src/lib/engine.ts`. Replace

```ts
  exclude_from_plot: boolean;
  exclude_from_all: boolean;
  no_adjust: boolean;
}
/** What the shot tab shows (a leg or a splay). */
export interface ShotDetail extends ShotEdit {
  id: string;
  splay: boolean;
  from: string;
  to: string;
  trip: number;
  trip_name: string;
  note: string;
  problem: string;
}
```

with

```ts
  exclude_from_plot: boolean;
  exclude_from_all: boolean;
  no_adjust: boolean;
  /** Left out of length totals; left out of the edit: stays as it is. */
  exclude_from_length?: boolean;
  /** The notes record no bearing (a pitch); left out of the edit: stays as it is. */
  azimuth_omitted?: boolean;
}
/** Where a splay taken in a sweep sits in it. */
export interface SweepInfo {
  first: string;
  /** 1 first, in survey order. */
  index: number;
  count: number;
  /** The station it was taken at. */
  at: string;
}
/** What the shot tab shows (a leg or a splay). */
export interface ShotDetail extends ShotEdit {
  id: string;
  splay: boolean;
  from: string;
  to: string;
  trip: number;
  trip_name: string;
  note: string;
  problem: string;
  /** Its trip's id ('' for none). */
  trip_id: string;
  exclude_from_length: boolean;
  azimuth_omitted: boolean;
  /** `feature`, `ridge`, `generic`, `backsight` or ''. */
  class: string;
  /** Its own declination, or null for the trip's. */
  declination: number | null;
  /** The declination its bearing was reduced with (own, else the trip's), or null for none. */
  applied_declination: number | null;
  sweep: SweepInfo | null;
}
```

Replace

```ts
  notes: { source: string; on: string; text: string }[];
  /** The team's own note, for a station no survey note is written on. */
  team_note: string;
}
```

with

```ts
  notes: { source: string; on: string; text: string }[];
  /** The team's own note, for a station no survey note is written on. */
  team_note: string;
  /** The team's mark (`open`, `assigned`, ...; '' none). */
  status: string;
  /** Who has the lead. */
  assigned: string;
  /** Where a fixed station is fixed: east, north, elevation in metres; null for any other station. */
  fixed: [number, number, number] | null;
}
```

Replace the `lineInfo` line

```ts
  lineInfo: (id: string): { kind: string; view: 'profile' | 'section' | 'map'; closed: boolean; flip: boolean; text: string; note: string; style: string; straight: string } | null => JSON.parse(line_info(id)),
```

with

```ts
  lineInfo: (id: string): { kind: string; view: 'profile' | 'section' | 'map'; closed: boolean; flip: boolean; text: string; note: string; style: string; straight: string; trip: string; points: number } | null => JSON.parse(line_info(id)),
```

- [ ] **Step 6: engine.ts wrappers.** On the wasm import line (line 3, ending `} from '../wasm/cave_wasm.js';`), add before the closing ` }`:

```ts
, rename_station, set_station_status, set_station_assigned, set_shot_class, move_shot_to_trip, set_line_trip
```

(so the line ends `..., set_shot_class, move_shot_to_trip, set_line_trip } from '../wasm/cave_wasm.js';`). After the line

```ts
  setStationMark: (id: string, status: string, team: string, who: string): string => set_station_mark(id, status, team, who),
```

add

```ts
  /** Renames a station (one undoable edit in the Stations history; the Notebook keeps its own); a taken or empty name is refused in words. */
  renameStation: (id: string, name: string): string => rename_station(id, name),
  /** A station's status ('' for none): only the status is written. One undoable edit in Stations. */
  setStationStatus: (id: string, status: string): string => set_station_status(id, status),
  /** Who has a station's lead ('' for nobody): only that is written. One undoable edit in Stations. */
  setStationAssigned: (id: string, who: string): string => set_station_assigned(id, who),
  /** A shot's instrument class (`feature`, `ridge`, `generic`, `backsight`; '' clears it). One undoable edit in Stations. */
  setShotClass: (id: string, cls: string): string => set_shot_class(id, cls),
  /** Moves a shot to another trip without moving the cave (unit converted, declination kept). One undoable edit in Stations. */
  moveShotToTrip: (id: string, trip: string): string => move_shot_to_trip(id, trip),
  /** Which trip a drawn thing goes with. One undoable edit in its view's history. */
  setLineTrip: (id: string, trip: string): string => set_line_trip(id, trip),
```

- [ ] **Step 7: Classify the writes.** In `apps/web/src/lib/readonly.ts` replace

```ts
  'notebookRenameStation',
```

with

```ts
  'notebookRenameStation',
  'renameStation',
  'setStationStatus',
  'setStationAssigned',
  'setShotClass',
  'moveShotToTrip',
  'setLineTrip',
```

- [ ] **Step 8: Check the web build.**

```bash
export PATH=/opt/homebrew/opt/rustup/bin:$PATH
wasm-pack build crates/cave-wasm --target web --out-dir "$PWD/apps/web/src/wasm" --out-name cave_wasm --dev
cd apps/web && npx svelte-check && npm run test:readonly
```

Expected: `svelte-check found 0 errors`; `readonly ok` (every engine method is a read or a write).

- [ ] **Step 9: Commit**

```bash
git add crates/cave-wasm/src/lib.rs apps/web/src/lib/engine.ts apps/web/src/lib/readonly.ts docs/CODE-INDEX.md
git commit -m "feat(wasm): doors for station rename, status, who, shot class, shot trip, line trip; line_info trip and points

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>"
```

---

### Task 5: One-only settings, VARIOUS from one thing, and the new groups (properties.ts)

**Goal:** `GROUPS` has Name first after Clip, Lead after Mark, Trip after Lead, and Info last; a `Prop` may say `one: true` (left out when several things are picked); a property that reads `MIXED` for one thing (some of each) shows VARIOUS.

**Files:**
- Modify: `apps/web/src/lib/properties.ts` (`GROUPS`, `Prop`, `commonProps`, `sharedValue`, new `MIXED`)
- Modify: `apps/web/tests/properties.check.ts` (append before the final `if (bad)`)

**Acceptance Criteria:**
- [ ] `npm run test:properties` passes with the new cases (a one-only setting for one thing and not for two; one thing reading `MIXED` is VARIOUS; the group order).
- [ ] `npm run test:media` and `npx svelte-check` still pass (the media groups keep their names; only Trip and Info move).

**Verify:** `cd apps/web && npm run test:properties && npm run test:media && npx svelte-check` → `properties ok`, media ok, 0 errors.

**Steps:**

- [ ] **Step 1: Write the failing tests.** Re-read `apps/web/tests/properties.check.ts`. Insert before the final `if (bad) process.exit(1);`:

```ts
// spec 2026-12-14-survey-drawn-registry: a setting for one thing at a time, VARIOUS from one thing, the group order
import { GROUPS, MIXED } from '../src/lib/properties.ts';
const nameOnly: Prop<S> = { ...note, id: 'name', group: 'Name', one: true };
ok(commonProps([st], [nameOnly, note]).map((p) => p.id).join() === 'name,note', 'one thing picked: a one-only setting is offered');
ok(commonProps([st, sh], [nameOnly, note]).map((p) => p.id).join() === 'note', 'two picked: a one-only setting is left out');
const someOfEach: Prop<S> = { ...note, id: 'mixed', read: (s) => (s.id === 'a' ? MIXED : 'x') };
ok(sharedValue([st], someOfEach).various && sharedValue([st], someOfEach).value === null, 'one thing that holds some of each reads VARIOUS');
ok(sharedValue([sh, sh2], someOfEach).value === 'x' && !sharedValue([sh, sh2], someOfEach).various, 'things that hold one value alike show it');
const at = (g: string) => (GROUPS as readonly string[]).indexOf(g);
ok(at('Name') >= 0 && at('Name') < at('Note'), 'Name comes before the Note');
ok(at('Lead') === at('Mark') + 1 && at('Trip') === at('Lead') + 1, 'Lead and Trip come after Mark');
ok(GROUPS[GROUPS.length - 1] === 'Info', 'Info is last');
```

Run: `cd apps/web && npm run test:properties`
Expected: fails to load (`GROUPS` has no `Name`; `MIXED` is not exported; `one` is not a `Prop` field at runtime it is ignored, so the first new check fails).

- [ ] **Step 2: The groups, `one` and `MIXED`.** Re-read `apps/web/src/lib/properties.ts`. Replace

```ts
/** The groups settings are listed under, in order. */
export const GROUPS = ['Clip', 'Note', 'Symbol', 'Line', 'Text format', 'Leader', 'Dimensions', 'Measured', 'Flags', 'Mark', 'Scan', 'Photo', 'Voice note', 'Aim', 'Trip', 'By', 'Info', 'Caver'] as const;
```

with

```ts
/** The groups settings are listed under, in order (spec 2026-12-14-survey-drawn-registry decision 5: Name first, Lead
 * and Trip after Mark, the read-only Info last). */
export const GROUPS = ['Clip', 'Name', 'Note', 'Symbol', 'Line', 'Text format', 'Leader', 'Dimensions', 'Measured', 'Flags', 'Mark', 'Lead', 'Trip', 'Scan', 'Photo', 'Voice note', 'Aim', 'By', 'Caver', 'Info'] as const;
```

Replace

```ts
  /** Whether this setting exists for that object. */
  applies(s: S): boolean;
```

with

```ts
  /** A setting only one thing at a time may take (a station's Name): left out when several things are picked. */
  one?: true;
  /** Whether this setting exists for that object. */
  applies(s: S): boolean;
```

Replace

```ts
/** The properties every one of `subjects` has, in the order of `props`. None when there are no subjects. */
export function commonProps<S extends Subject>(subjects: S[], props: Prop<S>[]): Prop<S>[] {
  return subjects.length ? props.filter((p) => subjects.every((s) => p.applies(s))) : [];
}

const same = (a: Value, b: Value): boolean => (typeof a === 'number' && typeof b === 'number' ? Math.abs(a - b) < 1e-9 : a === b);

/** The value the subjects share, or `various` when they differ. */
export function sharedValue<S extends Subject>(subjects: S[], p: Prop<S>): { value: Value; various: boolean } {
  const vals = subjects.map((s) => p.read(s));
  const various = vals.length > 0 && !vals.every((v) => same(v, vals[0]));
  return { value: various || vals.length === 0 ? null : vals[0], various };
}
```

with

```ts
/** The properties every one of `subjects` has, in the order of `props` (a one-only setting only when one is picked). None when there are no subjects. */
export function commonProps<S extends Subject>(subjects: S[], props: Prop<S>[]): Prop<S>[] {
  return subjects.length ? props.filter((p) => !(p.one && subjects.length > 1) && subjects.every((s) => p.applies(s))) : [];
}

const same = (a: Value, b: Value): boolean => (typeof a === 'number' && typeof b === 'number' ? Math.abs(a - b) < 1e-9 : a === b);

/** What a property reads for ONE thing that holds some of each (a line with some straight and some curved stretches): shown VARIOUS. */
export const MIXED = '\u0000various';

/** The value the subjects share, or `various` when they differ (or one of them holds some of each). */
export function sharedValue<S extends Subject>(subjects: S[], p: Prop<S>): { value: Value; various: boolean } {
  const vals = subjects.map((s) => p.read(s));
  const various = vals.some((v) => v === MIXED) || (vals.length > 0 && !vals.every((v) => same(v, vals[0])));
  return { value: various || vals.length === 0 ? null : vals[0], various };
}
```

- [ ] **Step 3: Run the checks.**

```bash
cd apps/web && npm run test:properties && npm run test:media && npx svelte-check
```

Expected: `properties ok`; media passes; `svelte-check found 0 errors`.

- [ ] **Step 4: Commit**

```bash
git add apps/web/src/lib/properties.ts apps/web/tests/properties.check.ts
git commit -m "feat(web): registry groups Name and Lead, one-only settings, VARIOUS from one thing

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>"
```

---
### Task 6: A station's Name, Lead mark and fixed point on the registry

**Goal:** A picked station shows Name (one station only), Status, Who has it and Team note (group Lead), and on a fixed station the read-only Fixed E, Fixed N and Fixed elev. (group Info), on the desktop ribbon and the phone's strip; a refused rename puts the field back and says which name is taken, on both.

**Files:**
- Create: `apps/web/src/lib/station-props.ts`
- Modify: `apps/web/src/lib/property-defs.ts` (imports; `PROPERTIES`)
- Modify: `apps/web/src/components/RegistryGroup.svelte` (`write` returns whether it worked; a refused text goes back)
- Modify: `apps/web/src/components/CommonProps.svelte` (the same; its own message shown)
- Modify: `apps/web/tests/properties.check.ts` (append before the final `if (bad)`)

**Acceptance Criteria:**
- [ ] `npm run test:properties` passes with the station cases: Name for one station and not for two; Status VARIOUS for three differing stations; a Status write calls only `setStationStatus` (Who stays as stored); an unmarked lead reads "open (a lead)" and choosing it clears the mark; Fixed rows only on a fixed station, as words in the View tab's unit, read-only.
- [ ] `npx svelte-check` 0 errors.
- [ ] In the dev build, one picked station on Pitfall Cave shows a Name group and a Lead group; renaming it to another station's name shows "another station is already called …" and the field goes back.

**Verify:** `cd apps/web && npm run test:properties && npx svelte-check` → `properties ok`; `svelte-check found 0 errors`.

**Steps:**

- [ ] **Step 1: Write the failing tests.** Re-read `apps/web/tests/properties.check.ts`. Insert before the final `if (bad) process.exit(1);`:

```ts
// A station's Name, Lead mark and fixed point (lib/station-props.ts)
import { stationProps, UNMARKED_LEAD, type StationData } from '../src/lib/station-props.ts';
type SD = Subject<StationData>;
const sCalls: string[] = [];
const sio = {
  renameStation: (id: string, n: string) => (sCalls.push(`name ${id}=${n}`), n === 'A2' ? 'error: another station is already called A2' : 'ok'),
  setStationStatus: (id: string, v: string) => (sCalls.push(`status ${id}=${v}`), 'ok'),
  setStationAssigned: (id: string, v: string) => (sCalls.push(`who ${id}=${v}`), 'ok'),
  setStationTeamNote: (id: string, v: string) => (sCalls.push(`team ${id}=${v}`), 'ok'),
};
const [nameS, statusS, whoS, teamS, fixE, fixN, fixZ] = stationProps<SD>(sio, (s) => s.data, (m) => `${m.toFixed(1)} m`);
const stn = (id: string, o: Partial<StationData> = {}): SD => ({ type: 'station', id, data: { label: id.toUpperCase(), status: '', assigned: '', team_note: '', kinds: [], fixed: null, ...o } });
ok(commonProps([stn('a1')], [nameS, statusS]).map((p) => p.id).join() === 'station.name,station.status', 'one station: Name and Status');
ok(commonProps([stn('a1'), stn('a2')], [nameS, statusS]).map((p) => p.id).join() === 'station.status', 'two stations: no Name');
ok(nameS.write(stn('a1'), 'A2').startsWith('error'), 'a taken name is refused');
ok(sharedValue([stn('a', { status: 'open' }), stn('b', { status: 'pushed' }), stn('c')], statusS).various, 'Status reads VARIOUS for three differing stations');
ok(statusS.read(stn('d', { kinds: ['lead'] })) === UNMARKED_LEAD && statusS.options!().some(([v, l]) => v === UNMARKED_LEAD && l === 'open (a lead)'), 'an unmarked lead reads open (a lead)');
ok(statusS.options!()[0][1] === '—' && statusS.read(stn('d2')) === '', 'no mark reads —');
sCalls.length = 0;
writeAll([stn('e', { assigned: 'Ana' })], statusS, 'pushed');
ok(sCalls.join('|') === 'status e=pushed', `a Status write changes the status only; Who is left as stored (got ${sCalls.join('|')})`);
sCalls.length = 0;
statusS.write(stn('f', { status: 'open', kinds: ['lead'] }), UNMARKED_LEAD);
ok(sCalls.join() === 'status f=', 'choosing open (a lead) clears the mark');
sCalls.length = 0;
writeAll([stn('g', { assigned: 'Ana' }), stn('h')], whoS, 'Ana');
writeAll([stn('i')], teamS, 'tight but goes');
ok(sCalls.join('|') === 'who h=Ana|team i=tight but goes', `Who and Team note go through their own doors (got ${sCalls.join('|')})`);
const fixedAt = stn('j', { fixed: [1204.6, 3377, -2.5] });
ok(!fixE.applies(stn('k')) && fixE.applies(fixedAt) && fixN.applies(fixedAt), 'Fixed rows only on a fixed station');
ok(fixE.read(fixedAt) === '1204.6 m' && fixN.read(fixedAt) === '3377.0 m' && fixZ.read(fixedAt) === '-2.5 m', 'fixed coordinates as words in the unit');
ok(fixZ.read(stn('l', { fixed: [0, 0, 3] })) === '+3.0 m', 'an elevation above the datum reads with its sign');
ok(fixE.control === 'info' && fixE.write(fixedAt, 1).startsWith('error'), 'read only: no coordinate entry');
```

Run: `cd apps/web && npm run test:properties`
Expected: fails to load (`station-props.ts` does not exist).

- [ ] **Step 2: The engine-free props.** Create `apps/web/src/lib/station-props.ts`:

```ts
// The settings of a station that are not its Note, walls or Benchmark (spec 2026-12-14-survey-drawn-registry): its Name
// (one station at a time; a name another station has is refused), its Lead mark (Status, Who has it, Team note: the
// Stations panel's columns, each written on its own so a change never writes back another field someone else set) and,
// read-only, where a fixed station is fixed. Engine-free (the engine comes in as `StationIO`), so the rules are testable.
import type { Prop, Subject } from './properties';
import { STATUSES } from './station-table.ts';

/** The engine calls the station settings write through (lib/engine.ts). */
export interface StationIO {
  renameStation(id: string, name: string): string;
  setStationStatus(id: string, status: string): string;
  setStationAssigned(id: string, who: string): string;
  setStationTeamNote(id: string, text: string): string;
}

/** What the station settings read from a station subject. */
export interface StationData {
  label: string;
  status: string;
  assigned: string;
  team_note: string;
  /** Kinds of place (`lead`, `junction`, ...). */
  kinds: string[];
  /** East, north, elevation in metres, for a fixed station only. */
  fixed: [number, number, number] | null;
}

/** The Status an unmarked lead reads (it counts as open, as the Stations panel shows it); choosing it clears the mark. */
export const UNMARKED_LEAD = '~lead';

/** Name, Status, Who has it, Team note, Fixed E, Fixed N, Fixed elev., in that order. `length` writes metres in the View tab's unit. */
export function stationProps<S extends Subject>(io: StationIO, data: (s: S) => StationData, length: (m: number) => string): Prop<S>[] {
  const isStation = (s: S) => s.type === 'station';
  const readOnly = () => 'error: this is read only';
  const fixed = (i: 0 | 1 | 2, id: string, label: string): Prop<S> => ({
    id,
    label,
    group: 'Info',
    control: 'info',
    applies: (s) => isStation(s) && data(s).fixed !== null,
    read: (s) => {
      const f = data(s).fixed;
      return f ? (i === 2 && f[2] > 0 ? '+' : '') + length(f[i]) : null;
    },
    write: readOnly,
  });
  return [
    {
      id: 'station.name',
      label: 'Name',
      group: 'Name',
      control: 'text',
      one: true,
      applies: isStation,
      read: (s) => data(s).label,
      write: (s, v) => io.renameStation(s.id, String(v ?? '')),
    },
    {
      id: 'station.status',
      label: 'Status',
      group: 'Lead',
      control: 'select',
      options: () => [['', '—'], [UNMARKED_LEAD, 'open (a lead)'], ...STATUSES.map((x): [string, string] => [x, x])],
      applies: isStation,
      read: (s) => data(s).status || (data(s).kinds.includes('lead') ? UNMARKED_LEAD : ''),
      write: (s, v) => io.setStationStatus(s.id, v === UNMARKED_LEAD ? '' : String(v ?? '')),
    },
    {
      id: 'station.assigned',
      label: 'Who has it',
      group: 'Lead',
      control: 'text',
      applies: isStation,
      read: (s) => data(s).assigned,
      write: (s, v) => io.setStationAssigned(s.id, String(v ?? '')),
    },
    {
      id: 'station.team_note',
      label: 'Team note',
      group: 'Lead',
      control: 'text',
      applies: isStation,
      read: (s) => data(s).team_note,
      write: (s, v) => io.setStationTeamNote(s.id, String(v ?? '')),
    },
    fixed(0, 'station.fixed_e', 'Fixed E'),
    fixed(1, 'station.fixed_n', 'Fixed N'),
    fixed(2, 'station.fixed_z', 'Fixed elev.'),
  ];
}
```

- [ ] **Step 3: Wire them.** Re-read `apps/web/src/lib/property-defs.ts`. After the line `import { photoStationProp } from './photo-props';` add:

```ts
import { stationProps } from './station-props';
import { formatLength } from './units';
```

In `PROPERTIES`, replace

```ts
  ...EDGES.map(wallProp),
  ...EDGES.map(openProp),
```

with

```ts
  ...stationProps(
    engine,
    (s) => {
      const d = station(s);
      return { label: d.label, status: d.status, assigned: d.assigned, team_note: d.team_note, kinds: d.kinds, fixed: d.fixed };
    },
    (m) => formatLength(m, cave.units, 1),
  ),
  ...EDGES.map(wallProp),
  ...EDGES.map(openProp),
```

- [ ] **Step 4: A refused text goes back (ribbon).** Re-read `apps/web/src/components/RegistryGroup.svelte`. Replace

```ts
  function write(p: Prop, v: Value) {
    report(engine.editGroup(() => writeAll(subjects, p, v)));
  }
```

with

```ts
  /** Writes `v` to every picked thing as one undo step; false when it was refused (the message says why). */
  function write(p: Prop, v: Value): boolean {
    const r = engine.editGroup(() => writeAll(subjects, p, v));
    report(r);
    return r === 'ok';
  }
```

and replace

```svelte
              <label class="num"><span>{p.label}</span><input class="txt" type="text" maxlength="200" value={sv.various ? '' : String(sv.value ?? '')} placeholder={sv.various ? 'VARIOUS' : p.label} aria-label={p.label} onchange={(e) => write(p, e.currentTarget.value)} onkeydown={(e) => e.key === 'Enter' && e.currentTarget.blur()} /></label>
```

with

```svelte
              <label class="num"><span>{p.label}</span><input class="txt" type="text" maxlength="200" value={sv.various ? '' : String(sv.value ?? '')} placeholder={sv.various ? 'VARIOUS' : p.label} aria-label={p.label}
                onchange={(e) => {
                  const box = e.currentTarget;
                  // refused (a name another station has): the field goes back to what is stored
                  if (!write(p, box.value)) box.value = sv.various ? '' : String(sv.value ?? '');
                }}
                onkeydown={(e) => e.key === 'Enter' && e.currentTarget.blur()} /></label>
```

- [ ] **Step 5: The same on the phone.** Re-read `apps/web/src/components/CommonProps.svelte`. Replace

```ts
  function write(p: Prop, v: Value) {
    // one change to several things is one undo step (in each panel it touches)
    const r = engine.editGroup(() => writeAll(subjects, p, v));
    message = r === 'ok' ? '' : r.replace(/^error: /, '');
    changed();
    onwrite?.(scopes);
  }
```

with

```ts
  /** Writes `v` to every picked thing; false when it was refused (the message says why). */
  function write(p: Prop, v: Value): boolean {
    // one change to several things is one undo step (in each panel it touches)
    const r = engine.editGroup(() => writeAll(subjects, p, v));
    message = r === 'ok' ? '' : r.replace(/^error: /, '');
    changed();
    onwrite?.(scopes);
    return r === 'ok';
  }
```

replace

```svelte
                <label class="txt"><span>{p.label}</span><input type="text" maxlength="200" value={sv.various ? '' : String(sv.value ?? '')} placeholder={sv.various ? 'VARIOUS' : p.label} aria-label={p.label} onchange={(e) => write(p, e.currentTarget.value)} /></label>
```

with

```svelte
                <label class="txt"><span>{p.label}</span><input type="text" maxlength="200" value={sv.various ? '' : String(sv.value ?? '')} placeholder={sv.various ? 'VARIOUS' : p.label} aria-label={p.label}
                  onchange={(e) => {
                    const box = e.currentTarget;
                    if (!write(p, box.value)) box.value = sv.various ? '' : String(sv.value ?? '');
                  }} /></label>
```

The strip hides every `.msg` inside it (`.common :global(.msg) { display: none; }`, meant for the length fields' own notes), so a refusal is never seen on the phone. Replace

```svelte
  {#if message}<div class="msg" role="alert">{message}</div>{/if}
```

with

```svelte
  {#if message}<div class="err" role="alert">{message}</div>{/if}
```

and after the style rule `.msg { color: var(--danger); font-size: 11px; }` add

```css
  .err { color: var(--danger); font-size: 12px; }
```

- [ ] **Step 6: Run the checks.**

```bash
cd apps/web && npm run test:properties && npx svelte-check
```

Expected: `properties ok`; `svelte-check found 0 errors`. Then `npm run dev`, open Pitfall Cave, pick station A5 on the Map: the tab shows What, Name, Note, Dimensions, Mark, Lead, Actions; type `A4` in Name → "another station is already called A4" and the field reads A5 again; type `A5x` → the label changes, the tab's Undo takes it back.

- [ ] **Step 7: Commit**

```bash
git add apps/web/src/lib/station-props.ts apps/web/src/lib/property-defs.ts apps/web/src/components/RegistryGroup.svelte apps/web/src/components/CommonProps.svelte apps/web/tests/properties.check.ts
git commit -m "feat(web): a station's Name, Status, Who has it, Team note and fixed point on the registry

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>"
```

---

### Task 7: A shot's switches, Class and read-only Info on the registry

**Goal:** A picked leg or splay shows Left out of length, No bearing recorded and Class in Flags, and the read-only Kind, Decl. and (for a splay in a sweep) Sweep in Info; the switches go through `setShot` with only the switch asked for, so a refusal leaves everything as it was.

**Files:**
- Create: `apps/web/src/lib/shot-props.ts`
- Modify: `apps/web/src/lib/property-defs.ts` (imports; `ShotFlag`; `PROPERTIES`)
- Modify: `apps/web/tests/properties.check.ts` (append before the final `if (bad)`)

**Acceptance Criteria:**
- [ ] `npm run test:properties` passes with the shot cases (Class choices and writes; Kind; Decl. own / trip / none; Sweep only for a splay in a sweep; a station has no Class).
- [ ] `npx svelte-check` 0 errors.
- [ ] In the dev build, one leg on Pitfall Cave shows the five switches and Class in Flags and Kind and Decl. in Info.

**Verify:** `cd apps/web && npm run test:properties && npx svelte-check` → `properties ok`; 0 errors.

**Steps:**

- [ ] **Step 1: Write the failing tests.** Re-read `apps/web/tests/properties.check.ts`. Insert before the final `if (bad) process.exit(1);`:

```ts
// A shot's Class and read-only Kind, Decl. and Sweep (lib/shot-props.ts)
import { shotProps, type ShotData } from '../src/lib/shot-props.ts';
type SHD = Subject<ShotData>;
const cls: string[] = [];
const [classS, kindS, declS, sweepS] = shotProps<SHD>({ setShotClass: (id: string, c: string) => (cls.push(`${id}=${c}`), 'ok') }, (s) => s.data);
const shotD = (id: string, o: Partial<ShotData> = {}): SHD => ({ type: 'shot', id, data: { splay: false, class: '', declination: null, applied_declination: null, sweep: null, ...o } });
ok(classS.options!().map(([v]) => v).join() === ',feature,ridge,generic,backsight' && classS.options!()[0][1] === 'None', 'Class: None, then the four');
writeAll([shotD('s1', { class: 'ridge' }), shotD('s2')], classS, 'ridge');
ok(cls.join() === 's2=ridge', 'a class goes to each shot that differs');
ok(classS.group === 'Flags', 'Class is in Flags');
ok(kindS.read(shotD('s3')) === 'Leg' && kindS.read(shotD('s4', { splay: true })) === 'Splay', 'Kind reads Leg or Splay');
ok(declS.read(shotD('s5', { applied_declination: 4 })) === '+4.0° (trip)', "the trip's declination");
ok(declS.read(shotD('s6', { declination: -2.5, applied_declination: -2.5 })) === '-2.5° (own)', 'its own declination');
ok(declS.read(shotD('s7')) === null, 'no declination at all reads as nothing');
const inSweep = shotD('s9', { splay: true, sweep: { first: 'x', index: 1, count: 24, at: 'B23' } });
ok(!sweepS.applies(shotD('s8', { splay: true })) && sweepS.applies(inSweep) && sweepS.read(inSweep) === '1 of 24 at B23', 'Sweep only for a splay taken in a sweep');
ok(commonProps([shotD('a'), { type: 'station', id: 'st', data: shotD('z').data }], [classS]).length === 0, 'a station has no Class');
```

Run: `cd apps/web && npm run test:properties`
Expected: fails to load (`shot-props.ts` does not exist).

- [ ] **Step 2: The engine-free props.** Create `apps/web/src/lib/shot-props.ts`:

```ts
// The settings of a leg or splay that are not its readings or its plain switches (spec 2026-12-14-survey-drawn-registry):
// its instrument Class (in Flags: for a splay it decides which splay layer draws it), and read-only Kind (leg or splay),
// Decl. (the declination its bearing was reduced with: its own, or its trip's) and Sweep (which sweep a splay was taken
// in). Engine-free (the engine comes in as `ShotIO`), so the rules are testable without the browser build.
import type { Prop, Subject } from './properties';

/** The engine call Class writes through (lib/engine.ts). */
export interface ShotIO {
  setShotClass(id: string, cls: string): string;
}

/** What these settings read from a shot subject (lib/engine.ts `ShotDetail`). */
export interface ShotData {
  splay: boolean;
  class: string;
  declination: number | null;
  applied_declination: number | null;
  sweep: { first: string; index: number; count: number; at: string } | null;
}

/** Class choices: none, then the four an instrument gives. */
export const CLASS_CHOICES: [string, string][] = [['', 'None'], ['feature', 'Feature'], ['ridge', 'Ridge'], ['generic', 'Generic'], ['backsight', 'Backsight']];

/** Class, Kind, Decl., Sweep, in that order. */
export function shotProps<S extends Subject>(io: ShotIO, data: (s: S) => ShotData): Prop<S>[] {
  const isShot = (s: S) => s.type === 'shot';
  const readOnly = () => 'error: this is read only';
  return [
    {
      id: 'shot.class',
      label: 'Class',
      group: 'Flags',
      control: 'select',
      options: () => CLASS_CHOICES,
      applies: isShot,
      read: (s) => data(s).class,
      write: (s, v) => io.setShotClass(s.id, String(v ?? '')),
    },
    { id: 'shot.kind', label: 'Kind', group: 'Info', control: 'info', applies: isShot, read: (s) => (data(s).splay ? 'Splay' : 'Leg'), write: readOnly },
    {
      id: 'shot.declination',
      label: 'Decl.',
      group: 'Info',
      control: 'info',
      applies: isShot,
      read: (s) => {
        const d = data(s);
        if (d.applied_declination === null) return null;
        const a = d.applied_declination;
        return `${a >= 0 ? '+' : ''}${a.toFixed(1)}° (${d.declination !== null ? 'own' : 'trip'})`;
      },
      write: readOnly,
    },
    {
      id: 'shot.sweep',
      label: 'Sweep',
      group: 'Info',
      control: 'info',
      applies: (s) => isShot(s) && data(s).splay && data(s).sweep !== null,
      read: (s) => {
        const w = data(s).sweep;
        return w ? `${w.index} of ${w.count} at ${w.at}` : null;
      },
      write: readOnly,
    },
  ];
}
```

- [ ] **Step 3: Wire them.** Re-read `apps/web/src/lib/property-defs.ts`. After `import { stationProps } from './station-props';` add:

```ts
import { shotProps } from './shot-props';
```

Replace

```ts
type ShotFlag = 'exclude_from_plot' | 'exclude_from_all' | 'no_adjust';
```

with

```ts
type ShotFlag = 'exclude_from_plot' | 'exclude_from_all' | 'no_adjust' | 'exclude_from_length' | 'azimuth_omitted';
```

Replace

```ts
  shotFlag('no_adjust', 'Hold fixed'),
```

with

```ts
  shotFlag('no_adjust', 'Hold fixed'),
  // only the switch asked for is sent (editShot leaves the other two out), so a refused No bearing changes nothing
  shotFlag('exclude_from_length', 'Left out of length'),
  shotFlag('azimuth_omitted', 'No bearing recorded'),
  ...shotProps(engine, (s) => shot(s)),
```

(`editShot` builds the edit from the five readings and the three old switches and adds only the patch, so `exclude_from_length` and `azimuth_omitted` reach the engine only when their own switch is pressed.)

- [ ] **Step 4: Run the checks.**

```bash
cd apps/web && npm run test:properties && npx svelte-check
```

Expected: `properties ok`; `svelte-check found 0 errors`. In the dev build pick the leg A1 → A2 on Pitfall Cave: Flags shows Not on map, Void shot, Hold fixed, Left out of length, No bearing recorded and Class; Info shows Kind Leg and Decl.; ticking No bearing recorded on a sloping leg with its bearing kept works and the leg does not move.

- [ ] **Step 5: Commit**

```bash
git add apps/web/src/lib/shot-props.ts apps/web/src/lib/property-defs.ts apps/web/tests/properties.check.ts
git commit -m "feat(web): a shot's Left out of length, No bearing recorded, Class and Info on the registry

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>"
```

---

### Task 8: A symbol's Symbol and a line's All stretches on the registry

**Goal:** A picked symbol can be swapped for another catalogue symbol (it keeps place, size, rotation and label); a picked line or area has All stretches with Straight and Curved buttons that set every stretch at once, reading VARIOUS when some are straight and some curved (within one line or across several).

**Files:**
- Create: `apps/web/src/lib/line-props.ts`
- Modify: `apps/web/src/lib/symbols.ts` (new `symbolChoices`)
- Modify: `apps/web/src/lib/property-defs.ts` (imports; `DRAWN_PROPERTIES`)
- Modify: `apps/web/src/components/RegistryGroup.svelte` (a two-choice segmented setting shows its words and VARIOUS)
- Modify: `apps/web/tests/properties.check.ts` (append before the final `if (bad)`)

**Acceptance Criteria:**
- [ ] `npm run test:properties` passes with the drawn cases: `straightState` for none, all, some, a closed line and flags that do not fit; VARIOUS for one mixed line and for a curved plus a straight line; Straight writes one `1` per point, Curved writes `''`; All stretches not on symbols, texts or leaders; Symbol only on symbols, refusing a non-symbol kind.
- [ ] `npx svelte-check` 0 errors.
- [ ] In the dev build a wall with some straight stretches shows All stretches with neither button pressed and VARIOUS; Straight straightens every stretch as one undo step in the Map.

**Verify:** `cd apps/web && npm run test:properties && npx svelte-check` → `properties ok`; 0 errors.

**Steps:**

- [ ] **Step 1: Write the failing tests.** Re-read `apps/web/tests/properties.check.ts`. Insert before the final `if (bad) process.exit(1);`:

```ts
// A symbol's Symbol and a line's All stretches (lib/line-props.ts)
import { straightProp, straightState, symbolKindProp, type LineData } from '../src/lib/line-props.ts';
type L = Subject<LineData>;
const lc: string[] = [];
const lio = {
  setLineKind: (id: string, k: string) => (lc.push(`kind ${id}=${k}`), 'ok'),
  setLineStraight: (id: string, f: string) => (lc.push(`straight ${id}=${f}`), 'ok'),
};
const isStamp = (k: string) => k.startsWith('sym-') || k === 'text' || k === 'callout';
const strP = straightProp<L>(lio, (s) => s.data, isStamp);
const symP = symbolKindProp<L>(lio, (s) => s.data, () => [['sym-pit', 'Pit'], ['sym-column', 'Column']]);
const ln = (id: string, o: Partial<LineData> = {}): L => ({ type: 'drawn', id, data: { kind: 'wall', straight: '', points: 4, closed: false, ...o } });
ok(straightState(ln('a').data) === 'curved', 'no flags: curved');
ok(straightState(ln('b', { straight: '1110' }).data) === 'straight', 'every stretch of an open line straight (the last point leads nowhere)');
ok(straightState(ln('c', { straight: '1000' }).data) === 'mixed', 'some of each');
ok(straightState(ln('d', { straight: '1110', closed: true }).data) === 'mixed', 'a closed line also has the stretch back to its start');
ok(straightState(ln('e', { straight: '11' }).data) === 'curved', 'flags that do not fit the points count as none');
ok(sharedValue([ln('f', { straight: '1000' })], strP).various, 'one line with some of each reads VARIOUS');
ok(sharedValue([ln('g'), ln('h', { straight: '1111' })], strP).various, 'a curved and a straight line read VARIOUS');
ok(sharedValue([ln('i', { straight: '1111' }), ln('j', { straight: '1110' })], strP).value === 'straight', 'two straight lines read Straight');
lc.length = 0;
writeAll([ln('k', { straight: '1000' }), ln('l', { points: 3 })], strP, 'straight');
ok(lc.join('|') === 'straight k=1111|straight l=111', `Straight writes one 1 per point (got ${lc.join('|')})`);
lc.length = 0;
writeAll([ln('m', { straight: '1111' })], strP, 'curved');
ok(lc.join() === 'straight m=', 'Curved clears every flag');
ok(!strP.applies(ln('n', { kind: 'sym-pit' })) && !strP.applies(ln('o', { kind: 'callout' })) && strP.applies(ln('p', { kind: 'fill-sand' })), 'All stretches: lines and areas, not symbols, texts or leaders');
ok(symP.applies(ln('q', { kind: 'sym-pit' })) && !symP.applies(ln('r')) && !symP.applies(ln('s', { kind: 'text' })), 'Symbol applies only to symbols');
lc.length = 0;
writeAll([ln('t', { kind: 'sym-pit' })], symP, 'sym-column');
ok(lc.join() === 'kind t=sym-column', 'a symbol swap changes only its kind');
ok(symP.write(ln('u', { kind: 'sym-pit' }), 'wall').startsWith('error'), 'a symbol cannot become a line');
```

Run: `cd apps/web && npm run test:properties`
Expected: fails to load (`line-props.ts` does not exist).

- [ ] **Step 2: The engine-free props.** Create `apps/web/src/lib/line-props.ts`:

```ts
// Two settings of drawn things (spec 2026-12-14-survey-drawn-registry): a symbol's Symbol (which catalogue symbol it is;
// place, size, rotation and label stay) and a line's or area's All stretches (Straight or Curved for every stretch at
// once; one stretch at a time stays on the grip bar). Engine-free (the engine comes in as `LineIO`).
import { MIXED, type Prop, type Subject } from './properties.ts';

/** The engine calls these write through (lib/engine.ts). */
export interface LineIO {
  setLineKind(id: string, kind: string): string;
  setLineStraight(id: string, flags: string): string;
}

/** What these settings read from a drawn subject (lib/engine.ts `lineInfo`). */
export interface LineData {
  kind: string;
  /** One `0` or `1` per fit point (`1`: the stretch leaving it is straight), or '' for all curved. */
  straight: string;
  /** How many fit points it has. */
  points: number;
  closed: boolean;
}

/** Whether every stretch of a line is straight, none is, or some are. Flags that do not fit the points count as none
 * (as `cave_geom::spline::straight_flags` reads them); an open line's last point leads nowhere. */
export function straightState(d: LineData): 'straight' | 'curved' | 'mixed' {
  const fits = d.straight.length === d.points && /^[01]*$/.test(d.straight);
  const used = (fits ? d.straight : '').slice(0, d.closed ? d.points : d.points - 1);
  if (!used.includes('1')) return 'curved';
  return used.includes('0') ? 'mixed' : 'straight';
}

/** All stretches: Straight or Curved, for plain lines and areas (`isStamp`: symbols, texts and leaders have no stretches to set). */
export function straightProp<S extends Subject>(io: LineIO, data: (s: S) => LineData, isStamp: (kind: string) => boolean): Prop<S> {
  return {
    id: 'draw.straight',
    label: 'All stretches',
    group: 'Line',
    control: 'select',
    look: 'segmented',
    options: () => [['straight', 'Straight'], ['curved', 'Curved']],
    applies: (s) => s.type === 'drawn' && !isStamp(data(s).kind),
    read: (s) => {
      const st = straightState(data(s));
      return st === 'mixed' ? MIXED : st;
    },
    write: (s, v) => io.setLineStraight(s.id, v === 'straight' ? '1'.repeat(data(s).points) : ''),
  };
}

/** Symbol: which catalogue symbol a placed symbol is (`choices` the catalogue's `sym-*` kinds with their names). */
export function symbolKindProp<S extends Subject>(io: LineIO, data: (s: S) => LineData, choices: () => [string, string][]): Prop<S> {
  return {
    id: 'symbol.kind',
    label: 'Symbol',
    group: 'Symbol',
    control: 'select',
    options: choices,
    applies: (s) => s.type === 'drawn' && data(s).kind.startsWith('sym-'),
    read: (s) => data(s).kind,
    write: (s, v) => (String(v ?? '').startsWith('sym-') ? io.setLineKind(s.id, String(v)) : 'error: a symbol can only become another symbol'),
  };
}
```

- [ ] **Step 3: The catalogue as choices.** In `apps/web/src/lib/symbols.ts`, after the closing brace of `setSymbolCatalogue`, add:

```ts
/** The catalogue's symbols as choices ([kind, name], by name): what a placed symbol may be changed to. */
export function symbolChoices(): [string, string][] {
  return [...catalogue.values()]
    .filter((s) => s.key.startsWith('sym-'))
    .map((s): [string, string] => [s.key, s.name])
    .sort((a, b) => a[1].localeCompare(b[1]));
}
```

- [ ] **Step 4: Wire them.** Re-read `apps/web/src/lib/property-defs.ts`. After `import { shotProps } from './shot-props';` add:

```ts
import { straightProp, symbolKindProp, type LineData } from './line-props';
```

Replace

```ts
import { isSymbolKind } from './symbols';
```

with

```ts
import { isSymbolKind, symbolChoices } from './symbols';
```

Replace

```ts
const shapeOfSubject = (s: Subject) => shapeOf(placedPoints(s.id, drawn(s).view) ?? []);
```

with

```ts
const shapeOfSubject = (s: Subject) => shapeOf(placedPoints(s.id, drawn(s).view) ?? []);
/** What Symbol and All stretches read from a drawn thing (lib/line-props.ts). */
const lineData = (s: Subject): LineData => ({ kind: drawn(s).kind, straight: drawn(s).straight, points: drawn(s).points, closed: drawn(s).closed });
```

Replace

```ts
export const DRAWN_PROPERTIES: Prop[] = [
  // what a symbol is like
  {
```

with

```ts
export const DRAWN_PROPERTIES: Prop[] = [
  // which symbol it is, then what it is like
  symbolKindProp(engine, lineData, symbolChoices),
  {
```

Replace

```ts
  styleRange('draw.scale', 'Linetype scale', 'Line', 'scale', 0.25, 4, 0.05, hasPattern),
```

with

```ts
  styleRange('draw.scale', 'Linetype scale', 'Line', 'scale', 0.25, 4, 0.05, hasPattern),
  straightProp(engine, lineData, isStampKind),
```

- [ ] **Step 5: Two choices show their words and VARIOUS.** Re-read `apps/web/src/components/RegistryGroup.svelte`. Replace

```svelte
            {:else if p.control === 'select' && p.look === 'segmented'}
              <span class="seg" role="group" aria-label={p.label}>
                {#each p.options?.() ?? [] as [v, label] (v)}
                  {@const on = !sv.various && sv.value === v}
                  <button class:pressed={on} aria-label={label} aria-pressed={on} title={label} onclick={() => write(p, v)}>{label[0]}</button>
                {/each}
              </span>
```

with

```svelte
            {:else if p.control === 'select' && p.look === 'segmented'}
              {@const opts = p.options?.() ?? []}
              <!-- two choices (All stretches: Straight / Curved) show their words and their name; more (Align) a letter each -->
              {#if opts.length <= 2}<span class="lb">{p.label}</span>{/if}
              <span class="seg" role="group" aria-label={p.label}>
                {#each opts as [v, label] (v)}
                  {@const on = !sv.various && sv.value === v}
                  <button class:pressed={on} class:mixed={sv.various} aria-label={label} aria-pressed={on} title={sv.various ? `${p.label}: various` : label} onclick={() => write(p, v)}>{opts.length <= 2 ? label : label[0]}</button>
                {/each}
              </span>
              {#if sv.various}<i class="none">VARIOUS</i>{/if}
```

and in its `<style>` after `.none { color: var(--muted); font-style: normal; }` add

```css
  .lb { color: var(--muted); }
```

(The phone's `CommonProps` draws a segmented setting as its plain list, which already reads VARIOUS.)

- [ ] **Step 6: Run the checks.**

```bash
cd apps/web && npm run test:properties && npx svelte-check
```

Expected: `properties ok`; `svelte-check found 0 errors`. In the dev build: draw a wall on the Map, make one stretch straight with the grip bar, pick it: Line shows All stretches, neither button pressed, VARIOUS; Straight straightens every stretch, the Map's Undo takes it back in one step. Pick a stalagmite: Symbol lists the catalogue; Column swaps it in place.

- [ ] **Step 7: Commit**

```bash
git add apps/web/src/lib/line-props.ts apps/web/src/lib/symbols.ts apps/web/src/lib/property-defs.ts apps/web/src/components/RegistryGroup.svelte apps/web/tests/properties.check.ts
git commit -m "feat(web): a symbol's Symbol and a line's All stretches on the registry

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>"
```

---
### Task 9: One Trip for shots, drawn things, photos, clips and voice notes

**Goal:** One registry property `trip` (group Trip) replaces the media piece's `media.trip`: a pick of shots, drawn things, photos, clips and voice notes in any mix shares it and moves together, each through its own door (a shot without moving the cave, a drawn thing in its view's history, media in Photos or Notes); a shot or a drawn thing cannot be set back to no trip.

**Files:**
- Create: `apps/web/src/lib/trip-prop.ts`
- Modify: `apps/web/src/lib/media-props.ts` (remove `mediaTripProp`)
- Modify: `apps/web/src/lib/property-defs.ts` (imports; `tripOf`; `PROPERTIES`)
- Modify: `apps/web/tests/media.check.ts` (the media Trip cases use `tripProp`)
- Modify: `apps/web/tests/properties.check.ts` (append before the final `if (bad)`)

**Acceptance Criteria:**
- [ ] `npm run test:properties` passes with the Trip cases (a shot and a wall share one Trip; shots, drawings, photos and voice notes all have it, a station does not; each goes through its own door and one already there is left; a drawing with no trip reads "(none)"; '' is refused for a shot and a drawing, allowed for a photo; trip labels).
- [ ] `npm run test:media` passes with `media.trip` replaced by `trip`.
- [ ] `grep -rn "mediaTripProp\|'media.trip'" apps/web/src apps/web/tests` finds nothing; `npx svelte-check` 0 errors.

**Verify:** `cd apps/web && npm run test:properties && npm run test:media && npx svelte-check && ! grep -rn "mediaTripProp\|'media.trip'" src tests` → all pass; 0 errors; grep prints nothing.

**Steps:**

- [ ] **Step 1: Write the failing tests.** Re-read `apps/web/tests/properties.check.ts`. Insert before the final `if (bad) process.exit(1);`:

```ts
// One Trip for shots, drawn things, photos and voice notes (lib/trip-prop.ts)
import { tripLabel, tripProp } from '../src/lib/trip-prop.ts';
type TS = Subject<{ trip: string | null }>;
const tc: string[] = [];
const tio = {
  photoSetTrip: (ids: string[], t: string) => (tc.push(`photo ${ids.join()}=${t}`), 'ok'),
  noteSetTrip: (ids: string[], t: string) => (tc.push(`note ${ids.join()}=${t}`), 'ok'),
  moveShotToTrip: (id: string, t: string) => (tc.push(`shot ${id}=${t}`), 'ok'),
  setLineTrip: (id: string, t: string) => (tc.push(`line ${id}=${t}`), 'ok'),
};
const tripT = tripProp<TS>(tio, (s) => s.data.trip, () => [{ id: 't1', name: 'Lower Pitfall', date: 'Nov 29' }, { id: 't2', name: '', date: '' }]);
const thing = (type: TS['type'], id: string, trip: string | null): TS => ({ type, id, data: { trip } });
ok(commonProps([thing('shot', 's1', 't1'), thing('drawn', 'w1', 't1')], [tripT]).length === 1 && sharedValue([thing('shot', 's1', 't1'), thing('drawn', 'w1', 't1')], tripT).value === 't1', 'a shot and a wall share one Trip');
ok(commonProps([thing('shot', 's', 't1'), thing('photo', 'p', 't1'), thing('voice', 'v', null), thing('drawn', 'w', null)], [tripT]).length === 1, 'shots, drawings, photos and voice notes all have it');
ok(commonProps([thing('station', 'x', null)], [tripT]).length === 0, 'a station has no Trip');
tc.length = 0;
writeAll([thing('shot', 's1', 't1'), thing('drawn', 'w1', null), thing('photo', 'p1', 't1'), thing('voice', 'v1', 't2')], tripT, 't2');
ok(tc.join('|') === 'shot s1=t2|line w1=t2|photo p1=t2', `each goes through its own door; one already there is left (got ${tc.join('|')})`);
ok(tripT.read(thing('drawn', 'w2', null)) === '' && tripT.options!()[0][1] === '(none)', 'a drawing with no trip reads (none)');
ok(tripT.write(thing('drawn', 'w3', 't1'), '').startsWith('error') && tripT.write(thing('shot', 's3', 't1'), '').startsWith('error'), 'a shot or a drawing cannot be set back to no trip');
tc.length = 0;
tripT.write(thing('photo', 'p4', 't1'), '');
ok(tc.join() === 'photo p4=', 'a photo can be on no trip');
ok(tripLabel({ id: 't1', name: 'Lower Pitfall', date: 'Nov 29' }) === 'Nov 29 · Lower Pitfall' && tripLabel({ id: 't2', name: '', date: '' }) === 'Trip', 'trip labels');
```

Run: `cd apps/web && npm run test:properties`
Expected: fails to load (`trip-prop.ts` does not exist).

- [ ] **Step 2: The one Trip.** Create `apps/web/src/lib/trip-prop.ts`:

```ts
// Trip: ONE property for every kind of thing that belongs to a trip (spec 2026-12-14-survey-drawn-registry decision 13):
// shots, drawn lines, areas and symbols, photos, clips and voice notes, so a mixed pick moves trip together. Each goes
// through its own door: a shot is moved without moving the cave (lib/engine.ts `moveShotToTrip`), a drawn thing in its
// view's history, a photo or voice note in Photos or Notes. Only the cave's trips are offered; a shot or a drawn thing
// cannot be set back to no trip, a photo or a voice note can. Engine-free (the engine comes in as `TripIO`).
import type { Prop, Subject } from './properties';

/** The engine calls Trip writes through (lib/engine.ts). */
export interface TripIO {
  photoSetTrip(ids: string[], trip: string): string;
  noteSetTrip(ids: string[], trip: string): string;
  moveShotToTrip(id: string, trip: string): string;
  setLineTrip(id: string, trip: string): string;
}

/** A trip of the cave as Trip offers it. */
export interface TripPick {
  id: string;
  name: string;
  date: string;
}

/** How a trip reads in the list: `date · name`, or whichever it has. */
export const tripLabel = (t: TripPick): string => (t.date && t.name ? `${t.date} · ${t.name}` : t.name || t.date || 'Trip');

const KINDS = new Set(['shot', 'drawn', 'photo', 'voice']);

/** The Trip of anything that has one; `trip` reads its trip id (null for none). */
export function tripProp<S extends Subject>(io: TripIO, trip: (s: S) => string | null, trips: () => TripPick[]): Prop<S> {
  return {
    id: 'trip',
    label: 'Trip',
    group: 'Trip',
    control: 'select',
    options: () => [['', '(none)'], ...trips().map((t): [string, string] => [t.id, tripLabel(t)])],
    applies: (s) => KINDS.has(s.type),
    read: (s) => trip(s) ?? '',
    write: (s, v) => {
      const to = String(v ?? '');
      if (s.type === 'photo') return io.photoSetTrip([s.id], to);
      if (s.type === 'voice') return io.noteSetTrip([s.id], to);
      if (!to) return s.type === 'shot' ? 'error: a shot always belongs to a trip' : 'error: a drawing keeps a trip once it has one';
      return s.type === 'shot' ? io.moveShotToTrip(s.id, to) : io.setLineTrip(s.id, to);
    },
  };
}
```

- [ ] **Step 3: Fold the media Trip into it.** Re-read `apps/web/src/lib/media-props.ts`. Delete the whole `mediaTripProp` function (from its doc line `/** Which trip a photo or voice note was on: a choice of the cave's trips ('' for none). */` through its closing `}`), and in the file's head comment replace `Trip and Time (one property each for photos and voice notes, so a mixed pick changes them together)` with `Time (one property for photos and voice notes, so a mixed pick changes them together; Trip is lib/trip-prop.ts, shared with shots and drawn things)`. `MediaIO` keeps `photoSetTrip` and `noteSetTrip` (Time's Move to uses them).

Re-read `apps/web/src/lib/property-defs.ts`. Replace

```ts
import { clipProps, mediaInfoProps, mediaTimeProp, mediaTripProp, photoHeadingProp, photoTiltProp, NO_CLIP, type MediaData } from './media-props';
```

with

```ts
import { clipProps, mediaInfoProps, mediaTimeProp, photoHeadingProp, photoTiltProp, NO_CLIP, type MediaData } from './media-props';
import { tripProp } from './trip-prop';
```

After the `tripDays` function (ending `};` after `return [];\n  }\n};`), add:

```ts
/** Which trip a photo, voice note, shot or drawn thing is on (lib/trip-prop.ts), or null. */
const tripOf = (s: Subject): string | null => {
  if (s.type === 'photo' || s.type === 'voice') return mediaOf(s).trip;
  if (s.type === 'shot') return shot(s).trip_id || null;
  if (s.type === 'drawn') return drawn(s).trip || null;
  return null;
};
```

In `PROPERTIES` replace

```ts
  mediaTripProp(engine, mediaOf, tripDays),
```

with

```ts
  tripProp(engine, tripOf, tripDays),
```

- [ ] **Step 4: The media test uses it.** Re-read `apps/web/tests/media.check.ts`. Replace

```ts
import { clipProps, mediaInfoProps, mediaTimeProp, mediaTripProp, photoHeadingProp, photoTiltProp, NO_CLIP, type MediaData } from '../src/lib/media-props.ts';
```

with

```ts
import { clipProps, mediaInfoProps, mediaTimeProp, photoHeadingProp, photoTiltProp, NO_CLIP, type MediaData } from '../src/lib/media-props.ts';
import { tripProp } from '../src/lib/trip-prop.ts';
```

replace

```ts
const tripP = mediaTripProp<M>(io, data, tripsP);
```

with

```ts
const tripP = tripProp<M>({ ...io, moveShotToTrip: () => 'ok', setLineTrip: () => 'ok' }, (s) => s.data.trip, tripsP);
```

and in the next check replace `=== 'media.time,media.trip'` with `=== 'media.time,trip'`.

- [ ] **Step 5: Run the checks.**

```bash
cd apps/web && npm run test:properties && npm run test:media && npx svelte-check && ! grep -rn "mediaTripProp\|'media.trip'" src tests
```

Expected: `properties ok`; media passes; `svelte-check found 0 errors`; grep prints nothing. In the dev build pick a leg and a wall together: one Trip list; choosing another trip moves both (the leg's stations do not move), each undone in its own panel's history.

- [ ] **Step 6: Commit**

```bash
git add apps/web/src/lib/trip-prop.ts apps/web/src/lib/media-props.ts apps/web/src/lib/property-defs.ts apps/web/tests/media.check.ts apps/web/tests/properties.check.ts
git commit -m "feat(web): one Trip for shots, drawn things, photos, clips and voice notes

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>"
```

---

### Task 10: Other level in Actions for a Map line over two levels

**Goal:** When exactly one Map line is picked and it starts where two passages overlap, Actions shows Other level (its tooltip names the leg it would move to); pressing it moves the line onto the other level, and pressing again moves it back. The Map's toast just after drawing runs the same function.

**Files:**
- Create: `apps/web/src/lib/line-level.ts`
- Modify: `apps/web/src/lib/ribbon-groups.ts` (`DrawnFacts.otherLevel`, `ActionId`, `actionsFor`)
- Modify: `apps/web/src/lib/pick-facts.ts` (fill `otherLevel`)
- Modify: `apps/web/src/components/PickActions.svelte` (the button)
- Modify: `apps/web/src/components/Viewport3D.svelte` (`flipLevel` through the helper)
- Modify: `apps/web/tests/ribbon-groups.check.ts`

**Acceptance Criteria:**
- [ ] `npm run test:ribbongroups` passes: `other-level` only for one Map line with another level, after Station swap; not for two lines, not with a station.
- [ ] `npx svelte-check` 0 errors.
- [ ] In the dev build, a line drawn over the two-level crossing shows Other level in Actions; pressing it moves it and pressing again moves it back, each one undo step in the Map.

**Verify:** `cd apps/web && npm run test:ribbongroups && npx svelte-check` → `ribbon groups: ok`; 0 errors.

**Steps:**

- [ ] **Step 1: Write the failing tests.** Re-read `apps/web/tests/ribbon-groups.check.ts`. Replace

```ts
const line = (o: Partial<DrawnFacts> = {}): DrawnFacts => ({ kind: 'wall', label: 'Wall', symbol: false, fill: false, customFill: false, leader: false, map: true, pattern: true, ...o });
```

with

```ts
const line = (o: Partial<DrawnFacts> = {}): DrawnFacts => ({ kind: 'wall', label: 'Wall', symbol: false, fill: false, customFill: false, leader: false, map: true, pattern: true, otherLevel: false, ...o });
```

and before the line `// a switch drawn as a button` add:

```ts
// Other level (spec 2026-12-14-survey-drawn-registry decision 17)
ok(ids({ ...none, drawn: [line({ otherLevel: true })] }) === 'refit,station-swap,other-level,edit-pattern,reset-style,done', 'one Map line over two levels: Other level, after Station swap');
ok(ids({ ...none, drawn: [line({ otherLevel: true }), line({ otherLevel: true })] }) === 'station-swap,join,reset-style,done', 'two lines: no Other level');
ok(!actionsFor({ ...none, stations: 1, drawn: [line({ otherLevel: true })] }).includes('other-level'), 'a line and a station: no Other level');
```

Run: `cd apps/web && npm run test:ribbongroups`
Expected: FAIL `one Map line over two levels: Other level, after Station swap`.

- [ ] **Step 2: The fact and the action.** Re-read `apps/web/src/lib/ribbon-groups.ts`. Replace

```ts
  /** Edit pattern… / Make a pattern… has something to open for it. */
  pattern: boolean;
}
```

with

```ts
  /** Edit pattern… / Make a pattern… has something to open for it. */
  pattern: boolean;
  /** One Map line that starts where two passages overlap: Other level can move it onto the other one. */
  otherLevel: boolean;
}
```

In the `ActionId` type add `| 'other-level'` after `'station-swap'` (so it reads `... | 'refit' | 'station-swap' | 'other-level' | 'join' | ...`). In `actionsFor` replace

```ts
  if (d.some((x) => x.map)) out.push('station-swap');
```

with

```ts
  if (d.some((x) => x.map)) out.push('station-swap');
  if (one && d.length === 1 && d[0].otherLevel) out.push('other-level');
```

- [ ] **Step 3: The shared helper.** Create `apps/web/src/lib/line-level.ts`:

```ts
// A Map line drawn where two passages overlap hangs on one of them; it can be moved onto the other (spec
// 2026-12-14-survey-drawn-registry decision 17). One function for the Map's toast just after drawing (Viewport3D) and
// the picked line's Other level action (PickActions), so both do exactly the same thing.
import { engine } from './engine';
import { cave, changed } from './cave.svelte';

/** The leg (two station ids) of the other level a Map line could hang on, or null when there is none. */
export function otherLevel(id: string): [string, string] | null {
  try {
    return engine.mapLineLevel(id, cave.adjusted)?.other ?? null;
  } catch {
    return null;
  }
}

/** The action's tooltip: which leg the line would move to. */
export function otherLevelTitle(id: string): string {
  const o = otherLevel(id);
  if (!o) return 'This line hangs on the only passage there';
  const name = (s: string) => engine.stationDetail(s, cave.adjusted)?.label ?? '?';
  return `This line starts where two passages overlap. Move it to the other level, on the leg ${name(o[0])} → ${name(o[1])} (press again to move it back).`;
}

/** Moves the line onto the other level: one undo step in the Map's history. `ok` or `error: ...`. */
export function moveToOtherLevel(id: string): string {
  const o = otherLevel(id);
  if (!o) return 'error: this line has no other level to go to';
  const r = engine.reanchorLine(id, o[0], o[1], cave.adjusted);
  changed();
  return r;
}
```

- [ ] **Step 4: Fill the fact.** Re-read `apps/web/src/lib/pick-facts.ts`. After `import { patternFor } from './pattern-focus.svelte';` add:

```ts
import { otherLevel } from './line-level';
```

Replace

```ts
      f.drawn.push({ kind: i.kind, label: kindName(i.kind), symbol: isStampKind(i.kind), fill: isFillKind(i.kind), customFill: i.kind === 'fill-custom', leader: i.kind === 'callout', map: i.view === 'map', pattern: !!patternFor(s.id) });
```

with

```ts
      // Other level is asked only for ONE picked Map line (it reads where the line hangs)
      const level = subjects.length === 1 && i.view === 'map' && !isStampKind(i.kind) && otherLevel(s.id) !== null;
      f.drawn.push({ kind: i.kind, label: kindName(i.kind), symbol: isStampKind(i.kind), fill: isFillKind(i.kind), customFill: i.kind === 'fill-custom', leader: i.kind === 'callout', map: i.view === 'map', pattern: !!patternFor(s.id), otherLevel: level });
```

- [ ] **Step 5: The button.** Re-read `apps/web/src/components/PickActions.svelte`. Replace

```ts
  import { Check, Merge, ArrowUpDown, Scissors, RefreshCw, Image as ImageIcon } from '@lucide/svelte';
```

with

```ts
  import { Check, Merge, ArrowUpDown, Scissors, RefreshCw, Image as ImageIcon, Layers } from '@lucide/svelte';
  import { moveToOtherLevel, otherLevelTitle } from '../lib/line-level';
```

After the `swaps` derived (its closing `});`), add:

```ts
  const levelTitle = $derived.by(() => {
    void cave.version;
    return acts.has('other-level') ? otherLevelTitle(lineIds[0]) : '';
  });
```

Replace

```svelte
  {#if acts.has('join')}
```

with

```svelte
  {#if acts.has('other-level')}
    <button class="tool" title={levelTitle} onclick={() => run(moveToOtherLevel(lineIds[0]))}><Layers size={22} strokeWidth={1.6} /><span>Other level</span></button>
  {/if}
  {#if acts.has('join')}
```

- [ ] **Step 6: The Map's toast runs the same function.** Re-read `apps/web/src/components/Viewport3D.svelte`. Replace

```ts
  /** Moves the line just drawn onto the other level; offered again, so it can go back. */
  function flipLevel() {
    if (!levelChoice) return;
    const { id, other } = levelChoice;
    const r = engine.reanchorLine(id, other[0], other[1], cave.adjusted);
    if (r !== 'ok') engine.log('warn', 'draw', r);
    changed();
    showLevel(id);
  }
```

with

```ts
  /** Moves the line just drawn onto the other level (lib/line-level.ts, the same as the Other level action); offered again, so it can go back. */
  function flipLevel() {
    if (!levelChoice) return;
    const id = levelChoice.id;
    const r = moveToOtherLevel(id);
    if (r !== 'ok') engine.log('warn', 'draw', r);
    showLevel(id);
  }
```

and add to its script's imports (next to the other `../lib/` imports):

```ts
  import { moveToOtherLevel } from '../lib/line-level';
```

- [ ] **Step 7: Run the checks.**

```bash
cd apps/web && npm run test:ribbongroups && npx svelte-check
```

Expected: `ribbon groups: ok`; `svelte-check found 0 errors` (if `changed` is no longer used in Viewport3D, svelte-check stays clean: it is used elsewhere in that file). In the dev build, on Pitfall Cave draw a short wall on the Map where two passages cross over each other, press Escape, pick it: Actions shows Other level with the leg in its tooltip; press it (the line moves), press again (it comes back); the Map's Undo takes each back.

- [ ] **Step 8: Commit**

```bash
git add apps/web/src/lib/line-level.ts apps/web/src/lib/ribbon-groups.ts apps/web/src/lib/pick-facts.ts apps/web/src/components/PickActions.svelte apps/web/src/components/Viewport3D.svelte apps/web/tests/ribbon-groups.check.ts
git commit -m "feat(web): Other level in Actions for a picked Map line over two levels

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>"
```

---

### Task 11: Docs, full checks, and the walk-through

**Goal:** CLAUDE.md and the handbook say what is now true; every check passes; every case in the spec's "By hand" list is seen working on Pitfall Cave and Plumbline Pit at desktop and phone width.

**Files:**
- Modify: `CLAUDE.md` (the property-registry section)
- Modify: `apps/web/src/handbook/pages/stations.md`, `apps/web/src/handbook/pages/map.md`
- Modify: `docs/CODE-INDEX.md` (only if the index script changes it)

**Acceptance Criteria:**
- [ ] CLAUDE.md's registry section names the station, shot and drawn settings and their files (`station-props.ts`, `shot-props.ts`, `line-props.ts`, `trip-prop.ts`, `line-level.ts`), `one`, `MIXED`, the `stations`-scoped rename and the trip move that keeps the cave.
- [ ] The handbook's Stations and Map pages describe the new settings and Other level; `npm run test:handbook` passes.
- [ ] All checks in Step 4 pass; each walk-through item in Step 5 was seen working (or the failing case is written in the report).

**Verify:** `export PATH=/opt/homebrew/opt/rustup/bin:$PATH && cargo test && cargo clippy --all-targets -- -D warnings && python3 tools/make_code_index.py --check && (cd apps/web && npx svelte-check && npm test)` → all pass, 0 errors.

**Steps:**

- [ ] **Step 1: CLAUDE.md.** Re-read `CLAUDE.md` (the media piece's docs task may have changed the registry section). At the end of the section "Every setting of every object is in the property registry", after its last sentence, add one paragraph:

```markdown
Stations, shots and drawn things (spec `docs/superpowers/specs/2026-12-14-survey-drawn-registry-design.md`): a station's Name, Status, Who has it, Team note and read-only Fixed E / N / elev. (`lib/station-props.ts`), a shot's Left out of length, No bearing recorded, Class and read-only Kind, Decl. and Sweep (`lib/shot-props.ts`), a symbol's Symbol and a line's All stretches (`lib/line-props.ts`), and ONE Trip for shots, drawn things, photos, clips and voice notes (`lib/trip-prop.ts`) are registry properties, all engine-free and checked in `tests/properties.check.ts`. A setting only one thing at a time may take says `one: true` (`commonProps` leaves it out when several are picked); one thing that holds some of each reads `MIXED` and shows VARIOUS. The picked station's rename is its own door (`rename_station`: one step in `stations`, a taken name refused in words; the Notebook keeps its own); Status and Who are written one field at a time (`cave_draw::set_station_field`); a shot moved to another trip keeps its length in metres and its true bearing (`cave_notebook::move_shot_to_trip`); No bearing recorded is refused where it would place a shot due north. A Map line over two levels gets Other level in Actions (`lib/line-level.ts`, the same function as the toast after drawing). Line and area colour is not a setting until the renderer draws it (`lib/ink.ts` draws a type's ink).
```

- [ ] **Step 2: Handbook, Stations.** In `apps/web/src/handbook/pages/stations.md` replace

```markdown
## What can go wrong
```

with

```markdown
### Change a station from the ribbon or the phone

1. Pick a station on the [Map](map), Profile or [Cross Section](section). Its tab on the ribbon (and the settings strip on a phone) shows its settings.
2. Type a new **Name** to rename it. A name another station already has is refused, and the message says so. Name is only there when one station is picked.
3. Set **Status**, **Who has it** and **Team note** in the **Lead** group: the same marks as this panel's columns. A lead nobody has marked reads **open (a lead)**.
4. Pick several stations to set a status on all of them at once. A setting they differ in reads VARIOUS.
5. A fixed station (one with a known position, like the entrance) shows **Fixed E**, **Fixed N** and **Fixed elev.** in the **Info** group. They can be read, not typed.
6. **Undo** in the tab takes back each change, one at a time.

## What can go wrong
```

and in the table under "What can go wrong" add the row

```markdown
| "another station is already called …" | Two stations cannot share a name. | Choose another name, or rename the other station first. |
```

- [ ] **Step 3: Handbook, Map.** In `apps/web/src/handbook/pages/map.md` replace

```markdown
## What can go wrong
```

with

```markdown
### Change a picked shot or drawing

1. Click a leg or a splay. In its tab, **Trip** moves it to another trip: its length and direction stay, so the cave does not move.
2. Tick **Left out of length** to keep it out of the cave's length, or **No bearing recorded** for a pitch measured without a compass. Turning that on is refused for a sloping shot that has no bearing at all, since the map would have to guess one.
3. **Class** is the mark the instrument gave a shot (Feature, Ridge, Generic, Backsight); for a splay it decides which splay layer draws it. **Info** shows whether it is a leg or a splay, the declination its bearing used, and which sweep a splay belongs to.
4. Click a symbol and choose another in **Symbol**: it keeps its place, size, turn and label.
5. Click a line or an area and press **Straight** or **Curved** under **All stretches** to make every stretch straight or curved at once. A line with some of each reads VARIOUS.
6. Pick drawings and shots together to give them all one **Trip**.
7. A Map line that starts where two passages overlap shows **Other level** in **Actions**: press it to move the line to the other passage, and again to move it back.

## What can go wrong
```

Run: `cd apps/web && npm run test:handbook` → `handbook ok`.

- [ ] **Step 4: All checks.**

```bash
export PATH=/opt/homebrew/opt/rustup/bin:$PATH
cargo fmt -p cave-draw -p cave-notebook -p cave-scene -p cave-wasm --check
cargo clippy --all-targets -- -D warnings
cargo test
cargo build --target wasm32-unknown-unknown -p cave-id -p cave-store -p cave-log -p cave-geom -p cave-doc -p cave-survey -p cave-notebook -p cave-scans -p cave-pattern -p cave-snap -p cave-geo -p cave-oplog -p cave-shield -p cave-photo -p cave-depth -p cave-voice -p cave-team -p cave-fold -p cave-cloudwalls
python3 tools/make_code_index.py --check || python3 tools/make_code_index.py
wasm-pack build crates/cave-wasm --target web --out-dir "$PWD/apps/web/src/wasm" --out-name cave_wasm --dev
(cd apps/web && npx svelte-check && npm test)
```

Expected: everything passes; the museum test still passes (no format change); commit the index if the script rewrote it.

- [ ] **Step 5: Walk-through** (dev build `npm run dev`; Pitfall Cave, then Plumbline Pit; desktop width, then the `mobile` preset), ticking each:
  - rename one station from the ribbon: a taken name is refused with "another station is already called …" and the field goes back; a new name shows on the Map; the tab's Undo takes it back (and the Notebook's own history is untouched);
  - the same rename on the phone strip: the message shows under the rows;
  - Status on three stations with different marks: reads VARIOUS; choosing pushed sets all three, one undo step; Who has it then changes only Who (the Stations panel shows the status unchanged);
  - a fixed station (Pitfall's entrance if it carries a fixed point; else set one through an imported fixed survey) shows Fixed E / N / elev. as text in the View tab's unit, feet and metres;
  - move a leg from a feet trip to a metre trip (Notebook: New trip, set its unit to m): the Map does not move, the Notebook page of the new trip shows the same tape and compass; Undo moves it back;
  - No bearing recorded on a Plumbline Pit pitch: allowed, nothing moves; on a sloping Pitfall leg whose bearing was cleared in the Notebook: refused with the due-north message;
  - Class Feature on a splay: it moves to the feature splay layer (Show > Types); Class on a leg is kept and shown;
  - Symbol: swap a stalagmite for a column: same place, size, turn and label;
  - All stretches on a wall with mixed stretches: VARIOUS, then Straight and Curved, each one Map undo step; the grip bar's per-stretch Make straight still works;
  - Trip on a leg and a wall together, and on a photo plus a voice note plus a wall: one list, all move;
  - Other level on a line drawn over two overlapping passages: appears in Actions, moves the line, again moves it back; the toast after drawing still works;
  - at 1440 px: one station folds Lead (LRUD stays), one leg folds Flags (readings stay), one wall folds Actions (Type and Linetype stay); a wider window folds nothing; the ribbon's height never changes.

- [ ] **Step 6: Commit**

```bash
git add CLAUDE.md apps/web/src/handbook/pages/stations.md apps/web/src/handbook/pages/map.md docs/CODE-INDEX.md
git commit -m "docs: stations, shots and drawn things on the property registry

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>"
```

---

## Self-review against the spec

**Coverage.**
- What changes, Station: Name (Tasks 4, 6), Status, Who has it, Team note (Tasks 1, 3, 4, 6), Fixed E/N/elev. (Tasks 3, 6). Leg or splay: Trip (Tasks 2, 4, 9), Left out of length, No bearing recorded (Tasks 1, 7), Class (Tasks 1, 4, 7), Kind, Decl., Sweep (Tasks 3, 7). Drawn: Symbol (Task 8), Trip (Tasks 1, 4, 9), All stretches (Tasks 4 `points`, 8), Other level (Task 10).
- Decisions 1-4 (given): Tasks 6, 7, 8, 9; read-only rows use `control: 'info'` (Tasks 6, 7).
- 5 (groups): Task 5. 6 (`one`): Task 5, used by Name in Task 6. 7 (rename in `stations`, taken or empty refused in words, field goes back): Tasks 4, 6. 8 ("—", "open (a lead)", one field at a time, team note through `set_station_team_note`): Tasks 1, 4, 6. 9 (Note keeps its fallback): unchanged code (`note-prop.ts` untouched). 10 (trip move keeps the cave, one step in `stations`): Tasks 2, 4. 11 (No bearing: only the flag, refusal rule): Tasks 1, 4, 7. 12 (Class on legs and splays, None clears): Tasks 1, 7. 13 (one shared `trip`; only the cave's trips; drawn and shot cannot go back to none; texts and older symbol entities out): Task 9. 14 (no colour): nothing built; CLAUDE.md says why (Task 11). 15 (Symbol lists `sym-*`, only `FeatureType` changes): Task 8. 16 (All stretches reading and writing): Task 8. 17 (Other level: one Map line, tooltip names the leg, press again moves back): Task 10. 18 (Fixed as text in the unit, only on a fixed station): Task 6. 19 (Shot Info): Task 7. 20 (folding): no code change; walk-through (Task 11). 21 (new flags `Option<bool>`): Tasks 1, 4.
- Engine tests: convergence for each new setter (Tasks 1, 2); rename refusals (Task 4, and the existing notebook test); trip move keeps length, true bearing and the page's magnetic reading across feet/metres and declination (Task 2); No bearing refused and allowed (Tasks 1, 4); class parse and clear (Task 1); `set_stroke_trip` refuses an unknown trip (Task 1).
- Web tests: `one`, Status VARIOUS, fresh-read Status write, Trip shared by a shot and a wall, Straight/Curved/VARIOUS, Symbol only on symbols (Tasks 5-9); `other-level` (Task 10).

**Placeholders.** None: every code step has its code; the steps without code are by-hand checks that list what to look at.

**Names and types checked across tasks.** Rust: `ShotEdit.exclude_from_length/azimuth_omitted: Option<bool>`, `DrawError::{NoBearing, NoTrip}`, `set_shot_class`, `set_station_field`, `set_stroke_trip` (Task 1) are what the doors call (Task 4); `cave_notebook::move_shot_to_trip`, `EditError::{NameTaken, Invalid}` (Task 2) are mapped by `edit_words` (Task 4); `StationDetail.status/assigned/fixed`, `ShotDetail.trip_id/exclude_from_length/azimuth_omitted/class/declination/applied_declination/sweep`, `SweepInfo{first,index,count,at}` (Task 3) match `engine.ts` (Task 4) and `StationData`/`ShotData` (Tasks 6, 7); `line_info` `trip`/`points` (Task 4) are read by `lineData` (Task 8) and `tripOf` (Task 9). Web: `renameStation`, `setStationStatus`, `setStationAssigned`, `setStationTeamNote` match `StationIO`; `setShotClass` matches `ShotIO`; `setLineKind`, `setLineStraight` match `LineIO`; `photoSetTrip`, `noteSetTrip`, `moveShotToTrip`, `setLineTrip` match `TripIO`; `MIXED` (Task 5) is used by `line-props.ts` (Task 8); `DrawnFacts.otherLevel` is filled by `pick-facts.ts` and the test's `line()` (Task 10). The six new engine methods are in `readonly.ts` `WRITES` (Task 4).

**Spec points planned with a judgement call** (see the report): a move between trips that hold the tape differently (slope / horizontal) is refused, since the spec's rule "the cave never moves" cannot otherwise hold; "the message names the station that has it" is "another station is already called <name>" (the name is what identifies it; `EditError::NameTaken` carries no id); the Status "open (a lead)" is a sentinel choice that clears the mark; a refused rename on the phone needed the strip's hidden message made visible; `straightState` counts an open line's last flag as unused; Sweep's index counts from 1 in survey order; Decl. reads nothing (shown "—") when neither the shot nor its trip has a declination; the "does not move" check for No bearing with a kept reading is by the rule (only the flag is written) plus the walk-through, not a position comparison.
