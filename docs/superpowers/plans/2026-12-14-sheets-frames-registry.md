# Viewframes, Section Grids, Sheets and the Rock Halo on the Registry Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers-extended-cc:subagent-driven-development (recommended) or superpowers-extended-cc:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Every setting of a viewframe (Scale, 1:N, Twist, Lock, Label, Shows), a section cell (Lock, LRUD ticks, Station mark, read-only Scale, Twist, Grid), a section grid (Which, Trip, Paper, Scale, Portrait, Shows, Title block words), a stored sheet (Name, Paper, Portrait, Band, Title block words) and the rock halo (Show, Distance, Fade, now kept in the cave) is a property in the registry, drawn by the standard picked-things tab and the phone strip; `HaloTab`, `ViewframeTab` and `SectionGridTab` retire.

**Architecture:** No new field, no new kind, no museum folder. Sheets stay JSON blobs in Setting entities, but each change moves into Rust: `cave-sheet` gains pure edits (`edit_frame`, `edit_sheet`, `repaper`, `remove_frames`, `set_title`) and carries keys a newer version wrote (`extra` on every sheet struct); `cave-wasm/src/sheets.rs` gains doors that read the sheet fresh, change one thing and store it as one step in `sheets`. The halo becomes three Setting entities (`halo`, `halo-reach`, `halo-fade`) in `cave-draw`, with doors in `cave-wasm` on `settings` and a copy-in that goes on no history. The web app keeps the rules engine-free (`lib/sheet-props.ts`, `lib/halo-props.ts`, `lib/sheet-scale.ts`, tested in Node), wires them in `lib/property-defs.ts`, and teaches `lib/properties.ts` three things: a setting greyed for a reason (`disabled`), a setting kept under a group's **All fields…** (`more`), and a text field that shows what it follows (`placeholder`). Choices may follow the pick (`options(subjects)`).

**Tech Stack:** Rust 2024 (cave-sheet, cave-draw, cave-wasm), Svelte 5 runes, TypeScript, Node `--experimental-strip-types` check scripts.

**Spec:** `docs/superpowers/specs/2026-12-14-sheets-frames-registry-design.md` (decisions 1–6 given; 7–29 "for review" are implemented as written). **Mockup:** `docs/prototypes/registry-sheets-mockup.html` (where it differs from the spec, the spec wins).

**User decisions (already made):**
- "New kinds `viewframe`, `sectiongrid`, `sheet`, `halo`; viewframes and grids multi-pickable; a sheet picked from the Sheet panel's list; each gets the standard tab and the phone strip; HaloTab, ViewframeTab, SectionGridTab retire."
- "Viewframe: Scale (list + typed 1:N; several: one value on all), Locked, Twist, Label (one only), hidden kinds as toggles per drawn-kind family. Box and map centre stay geometry. A section cell's scale and turn are its grid's (read-only)."
- "Section grid: Which, Trip, Scale (0 = best fit), Paper, Turned, Title block on, cell extras, title values. Picked stations stay the checklist / map-pick action."
- "Sheet: Name (one only), Paper, Turned, Band, title values. Furniture stays generated."
- "Rock halo moves from device localStorage into the cave as Setting entities; the first open of a cave copies the device's values in once."
- "Out: cave-wide preferences and the Sheets tab's quick sheet."
- "Go ahead with the recommended choices" (spec decisions 7–29, implemented as written).
- "Stay on branch feat/clip-lidar; no new branch."

**Build order.** This is piece 4 of 4. It is built AFTER piece 2 (`docs/superpowers/plans/2026-12-14-survey-drawn-registry.md`: `Prop.one`, the `Name` group, `MIXED`, `Info` last, a refused text field goes back, `RegistryGroup.write` returns whether it worked) and piece 3 (spec `docs/superpowers/specs/2026-12-14-trips-scans-registry-design.md`: `date`, `team`, `multi` controls, `Prop.total`, `Prop.writeMany`, the `Team`/`Start`/`Page`/`Fit` groups, trips/members/scan pages picked only among their own kind, `ScanTab` retired). Piece 3's spec does not define `Prop.disabled` or `Prop.more`, so this plan defines them (Task 5).

**Ground rules for every task** (from `CLAUDE.md`):
- Toolchain first on PATH: `export PATH=/opt/homebrew/opt/rustup/bin:$PATH`.
- Rust checks before a Rust commit: `cargo fmt -p <crate>` (never the whole workspace), `cargo clippy -p <crate> --all-targets -- -D warnings`, `cargo test -p <crate>`, the wasm32 line, `python3 tools/make_code_index.py` then `--check`.
- Web checks before a web commit: `cd apps/web && npx svelte-check` (0 errors) and the task's check scripts.
- No field is added, so `crates/cave-doc/tests/field-names.lock` and the museum are untouched; `cargo test -p cave-sqlite --test museum` must still pass.
- Viewframe, sheet and grid edits are one undo step in `sheets`; the halo's in `settings`.
- Ribbon content fits `--ribbon-body` (two short rows); the ribbon never changes height.
- **Re-read the files first; pieces 2 and 3 changed them.** Every task that edits a web file (`lib/properties.ts`, `lib/property-defs.ts`, `lib/note-prop.ts`, `lib/ribbon-groups.ts`, `lib/pick-facts.ts`, `lib/cave.svelte.ts`, `lib/inspectors.ts`, `lib/engine.ts`, `lib/readonly.ts`, `components/RegistryGroup.svelte`, `CommonProps.svelte`, `PickWhat.svelte`, `PickActions.svelte`, `Ribbon.svelte`, `PhoneObjectSettings.svelte`, `panels/SheetPanel.svelte`, `tests/properties.check.ts`, `tests/ribbon-groups.check.ts`, `package.json`) re-reads it before editing. The `old_string` blocks below are the code as of commit `7cc346f` (piece 2 in progress). When a block no longer matches, apply the same change to the code as it now reads; never undo what pieces 2 and 3 added.
- New lines appended to `tests/properties.check.ts` and `tests/ribbon-groups.check.ts` go before the final `if (bad) process.exit(1);`. Names already declared there by pieces 1–3 (`ok`, `note`, `st`, `sh`, `sh2`, `io`, `GROUPS`, `MIXED`, `at`, `none`, `ids`, `line` ...) are reused, never declared again (an `import` of a name already imported is a syntax error: add the name to the existing import instead).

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
| `crates/cave-sheet/Cargo.toml` | modify | `serde_json` becomes a dependency (the `extra` maps) |
| `crates/cave-sheet/src/sheetset.rs` | modify | `extra` on `SheetDef`, `Viewframe`, `PieceDef`, `Auto`, `MatchEdge`; `merge` carries them; `SheetError`, `RATIO_RANGE`, `FrameEdit`, `edit_frame`, `wrap_twist`, `SheetEdit`, `edit_sheet`, `repaper`, `remove_frames`, `set_title` |
| `crates/cave-sheet/tests/sheetset.rs`, `tests/sections.rs` | modify | unknown keys round-trip; struct literals gain `extra` |
| `crates/cave-sheet/tests/edits.rs` | create | the new edits and refusals |
| `crates/cave-wasm/src/sheets.rs` | modify | `extra` on `GenParams`, `SectionGridParams`; `generate_sections_now`; doors `sheet_set_frame`, `sheet_set`, `sheet_set_title`, `sheet_grid_set_title`, `sheet_remove_frames`, `sheet_grid_set`, `sheet_remove_group`; door tests |
| `crates/cave-draw/src/lib.rs` | modify | `Halo`, `HALO_DEFAULT`, `HALO_REACH_RANGE`, `halo`, `halo_is_set`, `set_halo_show`, `set_halo_reach`, `set_halo_fade` |
| `crates/cave-draw/tests/halo.rs` | create | defaults, ranges, convergence |
| `crates/cave-wasm/src/lib.rs` | modify | doors `halo`, `set_halo`, `halo_adopt`; door tests |
| `apps/web/src/lib/engine.ts` | modify | wrappers and types (`FrameEdit`, `SheetEdit`, `GridPatch`, `HaloSettings`) |
| `apps/web/src/lib/readonly.ts` | modify | the ten new calls classified |
| `apps/web/src/lib/properties.ts` | modify | `SubjectType`; `GROUPS`; `Prop.options(subjects)`, `disabled`, `more`, `placeholder`; `disabledWhy` |
| `apps/web/src/lib/note-prop.ts` | modify | no Note for viewframes, grids, sheets, the halo |
| `apps/web/src/lib/sheet-scale.ts` | create | `parseScale` |
| `apps/web/src/lib/sheet-props.ts` | create | data types, helpers, `frameProps`, `gridProps`, `sheetProps`, `titleProps` |
| `apps/web/src/lib/halo-props.ts` | create | `haloProps`, `deviceHalo`, `HALO_DEFAULT` |
| `apps/web/src/lib/property-defs.ts` | modify | subject types; `PROPERTIES`; `loadSubjects` frames, grids, sheets, halo |
| `apps/web/src/lib/ribbon-groups.ts`, `lib/pick-facts.ts` | modify | facts, titles, actions of the new kinds |
| `apps/web/src/lib/cave.svelte.ts` | modify | `PickKind` `sheet`; own-kind picking; `haloOn`/`haloReach`/`haloFade` from the cave; the copy-in |
| `apps/web/src/lib/viewframe.svelte.ts` | modify | `addViewframe`, `addFrame`; `editFrame`, `pickedFrame`, `scaleRatio` go |
| `apps/web/src/lib/section-grid.svelte.ts` | modify | `gridSet` replaces `regrid`; `startPicking` goes |
| `apps/web/src/lib/inspectors.ts` | modify | halo, viewframe, section grid entries go |
| `apps/web/src/lib/run-function.ts` | modify | `view.halo` writes the cave |
| `apps/web/src/components/RegistryGroup.svelte`, `CommonProps.svelte` | modify | greyed settings, All fields…, linked placeholder, choices that follow the pick, Lock icon, button runs of four, three-choice words |
| `apps/web/src/components/PickWhat.svelte`, `PickActions.svelte` | modify | the new kinds' What and Actions |
| `apps/web/src/components/Ribbon.svelte`, `PhoneObjectSettings.svelte` | modify | the new kinds drawn from the registry; View tab's Rock halo writes the cave |
| `apps/web/src/components/Viewport3D.svelte`, `panels/ProfilePanel.svelte`, `panels/SectionPanel.svelte` | modify | the halo read from the cave |
| `apps/web/src/panels/SheetPanel.svelte` | modify | sheet and grid list; Shift-click frames; empty paper picks the sheet |
| `apps/web/src/components/HaloTab.svelte`, `ViewframeTab.svelte`, `SectionGridTab.svelte` | delete | retired |
| `apps/web/tests/properties.check.ts`, `ribbon-groups.check.ts` | modify | the new cases |
| `apps/web/tests/sheet-scale.check.ts`, `apps/web/package.json` | create / modify | `test:sheetscale` |
| `CLAUDE.md`, `apps/web/src/handbook/pages/sheet.md`, `options.md`, `docs/CODE-INDEX.md` | modify | docs |

---

### Task 1: Carry keys a newer version wrote in sheets and grid settings

**Goal:** Every sheet struct (`SheetDef`, `Viewframe`, `PieceDef`, `Auto`, `MatchEdge`) and the grids' kept settings (`GenParams`, `SectionGridParams`) carry JSON keys they do not know through load, edit and save, and regenerating a grid keeps them on sheets it rewrites or leaves alone (format rule: unknown data from a newer version is carried, not dropped).

**Files:**
- Modify: `crates/cave-sheet/Cargo.toml`
- Modify: `crates/cave-sheet/src/sheetset.rs` (the five structs; every struct literal; `merge`)
- Modify: `crates/cave-sheet/tests/sheetset.rs` (append), `crates/cave-sheet/tests/sections.rs` (literal)
- Modify: `crates/cave-wasm/src/sheets.rs` (`GenParams`, `SectionGridParams`; a test in `section_grid_tests`)

**Acceptance Criteria:**
- [ ] `cargo test -p cave-sheet` passes, including `keys_from_a_newer_version_are_carried_through_load_and_save` and `regenerating_keeps_a_newer_versions_keys`.
- [ ] `cargo test -p cave-wasm` passes, including `a_grids_kept_settings_carry_a_newer_versions_keys`.
- [ ] `cargo test -p cave-sqlite --test museum` and the wasm32 build still pass (no format change).

**Verify:** `export PATH=/opt/homebrew/opt/rustup/bin:$PATH && cargo test -p cave-sheet -p cave-wasm` → all `ok`, 0 failed.

**Steps:**

- [ ] **Step 1: Write the failing tests.** Append to `crates/cave-sheet/tests/sheetset.rs`:

```rust
// Spec 2026-12-14-sheets-frames-registry decision 27: a key a newer version wrote is carried, never dropped.

#[test]
fn keys_from_a_newer_version_are_carried_through_load_and_save() {
    let json = r#"{"id":"x","name":"x","paper":"ANSI B -- 17 x 11","future":{"a":1},
        "frames":[{"id":"main","rect":[0.5,0.5,16.5,10.5],"center":[0,0],"feet_per_inch":50,"glow":true}],
        "pieces":[{"kind":"title","tint":"red"}],
        "auto":{"group":"g","tile":"A1","sheen":2,"matches":[{"edge":"N","to":"B","fold":1}]}}"#;
    let mut def: SheetDef = serde_json::from_str(json).unwrap();
    def.frames[0].twist = 5.0; // an edit
    let back = serde_json::to_value(&def).unwrap();
    assert_eq!(back["future"]["a"], 1);
    assert_eq!(back["frames"][0]["glow"], true);
    assert_eq!(back["frames"][0]["twist"], 5.0);
    assert_eq!(back["pieces"][0]["tint"], "red");
    assert_eq!(back["auto"]["sheen"], 2);
    assert_eq!(back["auto"]["matches"][0]["fold"], 1);
}

fn generated_sheet() -> SheetDef {
    let mut d = blank("g-A1", "A1", &a3(), false, [0.0, 0.0], 50.0).unwrap();
    d.auto = Some(Auto {
        group: "g".into(),
        tile: "A1".into(),
        edited: false,
        overlap_in: 0.0,
        matches: vec![],
        extra: Default::default(),
    });
    d
}

#[test]
fn regenerating_keeps_a_newer_versions_keys() {
    let mut stored = generated_sheet();
    stored.extra.insert("future".into(), serde_json::json!(1));
    stored.frames[0]
        .extra
        .insert("glow".into(), serde_json::json!(true));
    let (changes, _) = merge(std::slice::from_ref(&stored), vec![generated_sheet()], "g");
    assert!(
        changes.is_empty(),
        "a sheet that differs only by a newer version's keys is not rewritten"
    );
    let mut renamed = generated_sheet();
    renamed.name = "A1 (new)".into();
    let (changes, _) = merge(std::slice::from_ref(&stored), vec![renamed], "g");
    let Change::Put(s) = &changes[0] else {
        panic!("the changed sheet is rewritten")
    };
    assert_eq!(s.extra["future"], 1, "and keeps the newer keys");
    assert_eq!(s.frames[0].extra["glow"], true);
}
```

Add to the `section_grid_tests` module at the end of `crates/cave-wasm/src/sheets.rs`:

```rust
    #[test]
    fn a_grids_kept_settings_carry_a_newer_versions_keys() {
        let p: SectionGridParams = serde_json::from_str(
            r#"{"group":"g","paper":"ANSI B -- 17 x 11","mode":"all","future":{"x":1}}"#,
        )
        .unwrap();
        assert_eq!(serde_json::to_value(&p).unwrap()["future"]["x"], 1);
        let g: GenParams = serde_json::from_str(
            r#"{"group":"g","paper":"ANSI B -- 17 x 11","turned":0,"feet_per_inch":0,"title":true,"bar":true,"north":true,"later":2}"#,
        )
        .unwrap();
        assert_eq!(serde_json::to_value(&g).unwrap()["later"], 2);
    }
```

Run: `export PATH=/opt/homebrew/opt/rustup/bin:$PATH && cargo test -p cave-sheet -p cave-wasm`
Expected: does not compile (`extra` is no field of `Auto`, `SheetDef`, `Viewframe`).

- [ ] **Step 2: The dependency.** In `crates/cave-sheet/Cargo.toml` replace

```toml
[dependencies]
serde = { version = "1", features = ["derive"] }

[dev-dependencies]
serde_json = { version = "1", features = ["float_roundtrip"] }
```

with

```toml
[dependencies]
serde = { version = "1", features = ["derive"] }
serde_json = { version = "1", features = ["float_roundtrip"] }
```

(`serde_json` is pure Rust and builds for `wasm32-unknown-unknown`.)

- [ ] **Step 3: The catch-all fields.** In `crates/cave-sheet/src/sheetset.rs`, add as the LAST field of each of `Viewframe`, `PieceDef`, `MatchEdge`, `Auto` and `SheetDef`:

```rust
    /// Keys a newer version wrote that this one does not know: carried through load and save, never dropped.
    #[serde(flatten)]
    pub extra: serde_json::Map<String, serde_json::Value>,
```

Then add `extra: Default::default(),` to every struct literal of those five types: in `sheetset.rs` (`generate`: two `PieceDef`, the `SheetDef`, its `Viewframe`, its `Auto`, the `MatchEdge` in `.map(|e| MatchEdge {`; `section_sheet`: two `PieceDef`, the `SheetDef`, its `Auto`; `section_frame`: the `Viewframe`; `blank`: the `SheetDef`, its `PieceDef`, the `Viewframe`) and in `crates/cave-sheet/tests/sections.rs` (`section_sheet`: the `SheetDef` and the `Viewframe`). `cargo build -p cave-sheet --tests` lists any left.

- [ ] **Step 4: Regenerating carries them.** In `merge`, replace

```rust
    for s in generated {
        match existing.iter().find(|e| e.id == s.id) {
            Some(e) if e.auto.as_ref().is_some_and(|a| a.edited) => kept.push(e.id.clone()),
            Some(e) if *e == s => {}
            _ => changes.push(Change::Put(Box::new(s))),
        }
    }
    (changes, kept)
}
```

with

```rust
    for mut s in generated {
        match existing.iter().find(|e| e.id == s.id) {
            Some(e) if e.auto.as_ref().is_some_and(|a| a.edited) => kept.push(e.id.clone()),
            Some(e) => {
                carry_extra(e, &mut s);
                if *e != s {
                    changes.push(Change::Put(Box::new(s)));
                }
            }
            None => changes.push(Change::Put(Box::new(s))),
        }
    }
    (changes, kept)
}

/// A regenerated sheet keeps the keys a newer version wrote on the sheet it replaces (and on its frames, by id).
fn carry_extra(from: &SheetDef, to: &mut SheetDef) {
    to.extra = from.extra.clone();
    for f in &mut to.frames {
        if let Some(o) = from.frames.iter().find(|o| o.id == f.id) {
            f.extra = o.extra.clone();
        }
    }
}
```

- [ ] **Step 5: The grid settings.** In `crates/cave-wasm/src/sheets.rs`, add as the last field of `GenParams` (after `occupied`) and of `SectionGridParams` (after `values`):

```rust
    /// Keys a newer version wrote: carried, never dropped.
    #[serde(flatten)]
    extra: serde_json::Map<String, serde_json::Value>,
```

- [ ] **Step 6: Run the tests and the checks.**

```bash
export PATH=/opt/homebrew/opt/rustup/bin:$PATH
cargo test -p cave-sheet -p cave-wasm
cargo test -p cave-sqlite --test museum
cargo fmt -p cave-sheet -p cave-wasm
cargo clippy -p cave-sheet -p cave-wasm --all-targets -- -D warnings
cargo build --target wasm32-unknown-unknown -p cave-id -p cave-store -p cave-log -p cave-geom -p cave-doc -p cave-survey -p cave-notebook -p cave-scans -p cave-pattern -p cave-snap -p cave-geo -p cave-oplog -p cave-shield -p cave-photo -p cave-depth -p cave-voice -p cave-team -p cave-fold -p cave-cloudwalls
python3 tools/make_code_index.py && python3 tools/make_code_index.py --check
```

Expected: all pass; the index gains the five `extra` fields.

- [ ] **Step 7: Commit**

```bash
git add crates/cave-sheet/Cargo.toml crates/cave-sheet/src/sheetset.rs crates/cave-sheet/tests/sheetset.rs crates/cave-sheet/tests/sections.rs crates/cave-wasm/src/sheets.rs docs/CODE-INDEX.md
git commit -m "feat(sheet): sheets and grid settings carry keys a newer version wrote

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>"
```

---

### Task 2: Change a sheet one setting at a time (cave-sheet)

**Goal:** `cave-sheet` can change one viewframe setting (scale in 1:10–1:100 000, twist wrapped to −180…180, lock, label, hidden kinds; a locked frame refuses scale and twist, a section cell refuses scale, twist and label; a change marks a generated sheet as hand-changed), a sheet's name, paper, way up and band (an empty or taken name refused; frames refitted or kept on the paper with no map centre moving), remove frames but never the last, and type or give back one title block field.

**Files:**
- Modify: `crates/cave-sheet/src/sheetset.rs` (new items after `default_rect`)
- Create: `crates/cave-sheet/tests/edits.rs`

**Acceptance Criteria:**
- [ ] `cargo test -p cave-sheet` passes, including the eight tests of `tests/edits.rs`.
- [ ] A refusal leaves the sheet as it was; a change that changes nothing leaves `auto.edited` alone.

**Verify:** `export PATH=/opt/homebrew/opt/rustup/bin:$PATH && cargo test -p cave-sheet` → all `ok`, 0 failed.

**Steps:**

- [ ] **Step 1: Write the failing tests.** Create `crates/cave-sheet/tests/edits.rs`:

```rust
//! Changing a sheet one setting at a time (spec 2026-12-14-sheets-frames-registry): what is refused, what a paper
//! change does to the frames, and a title block field typed and then given back to the notebook.

use cave_sheet::MARGIN_INCHES as M;
use cave_sheet::sheetset::*;
use cave_sheet::title::{Link, Values};
use std::collections::BTreeMap;

const B: &str = "ANSI B -- 17 x 11";
const A4: &str = "ISO A4 -- 297 x 210 mm";

/// A sheet with its main frame filling the default box and a detail frame near the right edge.
fn sheet() -> SheetDef {
    let mut d = blank("s1", "Sheet 1", B, false, [10.0, 20.0], 50.0).unwrap();
    d.frames.push(Viewframe {
        id: "d".into(),
        rect: [12.0, 6.0, 16.0, 9.0],
        center: [5.0, 5.0],
        feet_per_inch: 20.0,
        twist: 0.0,
        locked: false,
        hidden: vec![],
        clip: vec![],
        label: "Detail".into(),
        shows: String::new(),
        extra: Default::default(),
    });
    d
}

/// The same with the detail turned into a section grid's cell.
fn cell() -> SheetDef {
    let mut d = sheet();
    d.frames[1].shows = "section:abc".into();
    d.auto = Some(Auto {
        group: "sections-1".into(),
        tile: "S1".into(),
        edited: false,
        overlap_in: 0.0,
        matches: vec![],
        extra: Default::default(),
    });
    d
}

fn none() -> BTreeMap<String, String> {
    BTreeMap::new()
}

#[test]
fn a_twist_wraps_and_a_scale_out_of_range_is_refused() {
    let mut d = sheet();
    edit_frame(&mut d, "d", &FrameEdit { twist: Some(370.0), ..Default::default() }).unwrap();
    assert!((d.frames[1].twist - 10.0).abs() < 1e-9);
    edit_frame(&mut d, "d", &FrameEdit { twist: Some(-190.0), ..Default::default() }).unwrap();
    assert!((d.frames[1].twist - 170.0).abs() < 1e-9);
    let before = d.clone();
    assert_eq!(
        edit_frame(&mut d, "d", &FrameEdit { feet_per_inch: Some(0.5), ..Default::default() }),
        Err(SheetError::BadScale),
        "1:6 is under 1:10"
    );
    assert_eq!(
        edit_frame(&mut d, "d", &FrameEdit { feet_per_inch: Some(10_000.0), ..Default::default() }),
        Err(SheetError::BadScale),
        "1:120000 is over 1:100000"
    );
    assert_eq!(
        edit_frame(&mut d, "d", &FrameEdit { twist: Some(f64::NAN), ..Default::default() }),
        Err(SheetError::BadNumber)
    );
    assert_eq!(edit_frame(&mut d, "x", &FrameEdit::default()), Err(SheetError::NoFrame));
    assert_eq!(d, before, "a refusal changes nothing");
}

#[test]
fn a_locked_frame_keeps_its_scale_and_twist_but_can_be_unlocked_in_the_same_edit() {
    let mut d = sheet();
    edit_frame(&mut d, "d", &FrameEdit { locked: Some(true), ..Default::default() }).unwrap();
    let before = d.clone();
    assert_eq!(
        edit_frame(&mut d, "d", &FrameEdit { feet_per_inch: Some(10.0), ..Default::default() }),
        Err(SheetError::Locked)
    );
    assert_eq!(
        edit_frame(&mut d, "d", &FrameEdit { twist: Some(5.0), ..Default::default() }),
        Err(SheetError::Locked)
    );
    assert_eq!(d, before);
    edit_frame(
        &mut d,
        "d",
        &FrameEdit { label: Some(" B ".into()), hidden: Some(vec!["wall".into(), "wall".into()]), ..Default::default() },
    )
    .unwrap();
    assert_eq!(d.frames[1].label, "B", "the label is trimmed; it stays open on a locked frame");
    assert_eq!(d.frames[1].hidden, vec!["wall".to_string()], "kinds are kept once");
    edit_frame(
        &mut d,
        "d",
        &FrameEdit { locked: Some(false), feet_per_inch: Some(10.0), ..Default::default() },
    )
    .unwrap();
    assert_eq!((d.frames[1].locked, d.frames[1].feet_per_inch), (false, 10.0));
}

#[test]
fn a_section_cell_takes_scale_twist_and_label_from_its_grid_and_a_change_keeps_its_sheet() {
    let mut d = cell();
    for e in [
        FrameEdit { feet_per_inch: Some(10.0), ..Default::default() },
        FrameEdit { twist: Some(5.0), ..Default::default() },
        FrameEdit { label: Some("X".into()), ..Default::default() },
    ] {
        assert_eq!(edit_frame(&mut d, "d", &e), Err(SheetError::FromGrid));
    }
    assert!(!d.auto.as_ref().unwrap().edited);
    edit_frame(&mut d, "d", &FrameEdit { hidden: Some(vec![]), ..Default::default() }).unwrap();
    assert!(!d.auto.as_ref().unwrap().edited, "a change to nothing is not an edit");
    edit_frame(&mut d, "d", &FrameEdit { hidden: Some(vec!["lrud".into()]), ..Default::default() }).unwrap();
    assert!(
        d.auto.as_ref().unwrap().edited,
        "a hand-changed cell's sheet is kept when the grid is laid out again"
    );
}

#[test]
fn a_new_paper_refits_the_default_frame_and_keeps_the_others_on_the_paper() {
    let mut d = sheet();
    let centres: Vec<[f64; 2]> = d.frames.iter().map(|f| f.center).collect();
    let detail = d.frames[1].rect;
    edit_sheet(
        &mut d,
        &[],
        &SheetEdit { paper: Some(A4.into()), turned: Some(true), ..Default::default() },
        &none(),
    )
    .unwrap();
    let want = default_rect(&d, &effective_values(&d, &none())).unwrap();
    assert_eq!(d.frames[0].rect, want, "the frame that filled the old box fills the new one");
    let (w, h) = paper_size(&d).unwrap();
    let r = d.frames[1].rect;
    assert!((r[2] - r[0] - (detail[2] - detail[0])).abs() < 1e-9);
    assert!((r[3] - r[1] - (detail[3] - detail[1])).abs() < 1e-9, "a detail keeps its size in inches");
    assert!(
        r[0] >= M - 1e-9 && r[2] <= w - M + 1e-9 && r[1] >= M - 1e-9 && r[3] <= h - M + 1e-9,
        "and is moved back inside the margin"
    );
    assert_eq!(
        d.frames.iter().map(|f| f.center).collect::<Vec<_>>(),
        centres,
        "no map centre moves"
    );
}

#[test]
fn turning_the_band_off_gives_the_default_frame_the_whole_paper() {
    let mut d = sheet();
    edit_sheet(&mut d, &[], &SheetEdit { band: Some(false), ..Default::default() }, &none()).unwrap();
    let (w, h) = paper_size(&d).unwrap();
    assert_eq!(d.frames[0].rect, [M, M, w - M, h - M]);
    edit_sheet(&mut d, &[], &SheetEdit { band: Some(true), ..Default::default() }, &none()).unwrap();
    assert!(d.frames[0].rect[1] > M, "back above the band");
}

#[test]
fn a_sheet_name_must_be_given_and_not_taken() {
    let mut d = sheet();
    let other = blank("s2", "Cave Map", B, false, [0.0, 0.0], 50.0).unwrap();
    let others = std::slice::from_ref(&other);
    let name = |n: &str| SheetEdit { name: Some(n.into()), ..Default::default() };
    assert_eq!(edit_sheet(&mut d, others, &name("  "), &none()), Err(SheetError::EmptyName));
    assert_eq!(
        edit_sheet(&mut d, others, &name("cave map"), &none()),
        Err(SheetError::NameTaken("cave map".into())),
        "names that differ only in case would print alike"
    );
    edit_sheet(&mut d, others, &name(" Sheet 1 "), &none()).unwrap();
    assert_eq!(d.name, "Sheet 1", "its own name again is fine");
    assert_eq!(
        edit_sheet(&mut d, &[], &SheetEdit { paper: Some("Napkin".into()), ..Default::default() }, &none()),
        Err(SheetError::UnknownPaper)
    );
}

#[test]
fn the_last_frame_of_a_sheet_stays() {
    let mut d = cell();
    assert_eq!(remove_frames(&mut d, &["main".into(), "d".into()]), Err(SheetError::LastFrame));
    assert_eq!(remove_frames(&mut d, &["nope".into()]), Err(SheetError::NoFrame));
    remove_frames(&mut d, &["d".into()]).unwrap();
    assert_eq!(d.frames.len(), 1);
    assert!(d.auto.as_ref().unwrap().edited, "a grid's sheet with a frame taken off is kept");
}

#[test]
fn a_typed_title_field_is_kept_and_clearing_it_follows_the_notebook_again() {
    let filled: BTreeMap<String, String> = [("caveName".to_string(), "Pitfall Cave".to_string())].into();
    let mut d = sheet();
    set_title(&mut d.values, "caveName", Some("Pitfall")).unwrap();
    assert_eq!(d.values["caveName"].link, Link::Manual);
    assert_eq!(effective_values(&d, &filled)["caveName"], "Pitfall", "the person's words win");
    set_title(&mut d.values, "caveName", Some("")).unwrap();
    assert_eq!(effective_values(&d, &filled)["caveName"], "Pitfall Cave", "cleared: the notebook's again");
    set_title(&mut d.values, "location", Some("Big Hollow")).unwrap();
    set_title(&mut d.values, "location", None).unwrap();
    assert!(!d.values.contains_key("location"), "an unlinked field cleared is empty");
    let before: Values = d.values.clone();
    assert_eq!(
        set_title(&mut d.values, "sheetNumber", Some("2")),
        Err(SheetError::UnknownField),
        "the Sheet line is the sheet's name"
    );
    assert_eq!(set_title(&mut d.values, "colour", Some("x")), Err(SheetError::UnknownField));
    assert_eq!(d.values, before);
}
```

(`cargo fmt -p cave-sheet` reflows the long lines.)

Run: `cargo test -p cave-sheet --test edits` → does not compile (`FrameEdit`, `edit_frame` ... do not exist).

- [ ] **Step 2: The edits.** In `crates/cave-sheet/src/sheetset.rs`, after `default_rect`, add:

```rust
/// Why a change to a sheet was refused.
#[derive(Clone, Debug, PartialEq)]
pub enum SheetError {
    /// No viewframe with that id on the sheet.
    NoFrame,
    /// The frame is locked: its scale and twist stay.
    Locked,
    /// A section cell takes its scale, twist and label from its grid.
    FromGrid,
    /// A scale outside 1:10 to 1:100 000.
    BadScale,
    /// A twist that is not a number.
    BadNumber,
    /// A paper that is not in [`papers`].
    UnknownPaper,
    /// Another sheet already has this name (as typed).
    NameTaken(String),
    /// A sheet needs a name.
    EmptyName,
    /// A sheet keeps at least one viewframe.
    LastFrame,
    /// Not a title block field a person types (the Sheet line is the sheet's name).
    UnknownField,
}

/// The range a frame's scale may take, as the N of 1:N (the drawing scale's range, `cave_draw::SCALE_RANGE`).
pub const RATIO_RANGE: (f64, f64) = (10.0, 100_000.0);

/// One change to a viewframe's settings; `None` leaves that setting as it is.
#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct FrameEdit {
    /// Feet of cave per inch of paper.
    pub feet_per_inch: Option<f64>,
    /// Degrees counter-clockwise (wrapped to −180…180).
    pub twist: Option<f64>,
    /// Locked: scale and twist stay.
    pub locked: Option<bool>,
    /// The name shown on the frame (empty: none).
    pub label: Option<String>,
    /// Every kind not shown through the frame.
    pub hidden: Option<Vec<String>>,
}

/// `deg` turned into −180…180.
pub fn wrap_twist(deg: f64) -> f64 {
    let t = deg.rem_euclid(360.0);
    if t > 180.0 { t - 360.0 } else { t }
}

/// Changes one viewframe of `def`. A locked frame refuses scale and twist (unless the same edit unlocks it); a
/// section cell refuses scale, twist and label (its grid's). A change marks a generated sheet as changed by hand,
/// so laying its grid out again keeps it. A refusal changes nothing.
pub fn edit_frame(def: &mut SheetDef, frame: &str, e: &FrameEdit) -> Result<(), SheetError> {
    let f = def
        .frames
        .iter_mut()
        .find(|f| f.id == frame)
        .ok_or(SheetError::NoFrame)?;
    let turns = e.feet_per_inch.is_some() || e.twist.is_some();
    if is_section(f) && (turns || e.label.is_some()) {
        return Err(SheetError::FromGrid);
    }
    if turns && e.locked.unwrap_or(f.locked) {
        return Err(SheetError::Locked);
    }
    if let Some(fpi) = e.feet_per_inch {
        let n = fpi * 12.0;
        if !n.is_finite() || n < RATIO_RANGE.0 - 1e-9 || n > RATIO_RANGE.1 + 1e-9 {
            return Err(SheetError::BadScale);
        }
    }
    if e.twist.is_some_and(|t| !t.is_finite()) {
        return Err(SheetError::BadNumber);
    }
    let before = f.clone();
    if let Some(v) = e.locked {
        f.locked = v;
    }
    if let Some(v) = e.feet_per_inch {
        f.feet_per_inch = v;
    }
    if let Some(v) = e.twist {
        f.twist = wrap_twist(v);
    }
    if let Some(v) = &e.label {
        f.label = v.trim().to_string();
    }
    if let Some(v) = &e.hidden {
        let mut kinds: Vec<String> = Vec::new();
        for k in v {
            if !kinds.contains(k) {
                kinds.push(k.clone());
            }
        }
        f.hidden = kinds;
    }
    if *f != before
        && let Some(a) = def.auto.as_mut()
    {
        a.edited = true;
    }
    Ok(())
}

/// One change to a sheet; `None` leaves that setting as it is.
#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct SheetEdit {
    /// The name people see (and the title block's Sheet line).
    pub name: Option<String>,
    /// A paper's name from [`papers`].
    pub paper: Option<String>,
    /// Portrait.
    pub turned: Option<bool>,
    /// Keep a band under the frame clear for the title.
    pub band: Option<bool>,
}

/// Changes a sheet's name, paper, way up or band. A name must be given and no other sheet of `others` may have it
/// (ignoring case and spaces at the ends); a new paper, way up or band refits the frames ([`repaper`]).
pub fn edit_sheet(
    def: &mut SheetDef,
    others: &[SheetDef],
    e: &SheetEdit,
    filled: &BTreeMap<String, String>,
) -> Result<(), SheetError> {
    if let Some(n) = &e.name {
        let n = n.trim();
        if n.is_empty() {
            return Err(SheetError::EmptyName);
        }
        if others
            .iter()
            .any(|o| o.id != def.id && o.name.trim().eq_ignore_ascii_case(n))
        {
            return Err(SheetError::NameTaken(n.to_string()));
        }
    }
    if let Some(p) = &e.paper
        && !papers().iter().any(|x| x.name == p)
    {
        return Err(SheetError::UnknownPaper);
    }
    let before = def.clone();
    if let Some(n) = &e.name {
        def.name = n.trim().to_string();
    }
    if let Some(p) = &e.paper {
        def.paper = p.clone();
    }
    if let Some(t) = e.turned {
        def.turned = t;
    }
    if let Some(b) = e.band {
        def.band = b;
    }
    if def.paper != before.paper || def.turned != before.turned || def.band != before.band {
        repaper(&before, def, filled);
    }
    Ok(())
}

/// After a sheet's paper, way up or band changed (`before` is the sheet as it was): a frame that filled the old
/// usable box fills the new one; any other keeps its size in inches and is moved back inside the margin if it would
/// fall off. No frame's map centre changes. Furniture a person moved stays where it was put.
pub fn repaper(before: &SheetDef, def: &mut SheetDef, filled: &BTreeMap<String, String>) {
    let old = default_rect(before, &effective_values(before, filled));
    let Some(new) = default_rect(def, &effective_values(def, filled)) else {
        return;
    };
    let Some((w, h)) = paper_size(def) else {
        return;
    };
    let m = MARGIN_INCHES;
    for f in &mut def.frames {
        if old.is_some_and(|o| o.iter().zip(f.rect).all(|(a, b)| (a - b).abs() < 1e-6)) {
            f.rect = new;
            continue;
        }
        let (fw, fh) = (f.rect[2] - f.rect[0], f.rect[3] - f.rect[1]);
        let x0 = f.rect[0].min(w - m - fw).max(m);
        let y0 = f.rect[1].min(h - m - fh).max(m);
        f.rect = [x0, y0, x0 + fw, y0 + fh];
    }
}

/// Takes frames off a sheet, never its last one. A generated sheet is then kept when its grid is laid out again.
pub fn remove_frames(def: &mut SheetDef, ids: &[String]) -> Result<(), SheetError> {
    if !def.frames.iter().any(|f| ids.contains(&f.id)) {
        return Err(SheetError::NoFrame);
    }
    if def.frames.iter().all(|f| ids.contains(&f.id)) {
        return Err(SheetError::LastFrame);
    }
    def.frames.retain(|f| !ids.contains(&f.id));
    if let Some(a) = def.auto.as_mut() {
        a.edited = true;
    }
    Ok(())
}

/// Types one title block field (`Some` words: the person's, never overwritten by the notebook) or clears it
/// (`None` or empty: a linked field follows the notebook again, any other is empty). The Sheet line is refused: it is
/// the sheet's name.
pub fn set_title(values: &mut Values, field: &str, text: Option<&str>) -> Result<(), SheetError> {
    let f = title::field(field)
        .filter(|f| f.id != "sheetNumber")
        .ok_or(SheetError::UnknownField)?;
    match text.map(str::trim).filter(|t| !t.is_empty()) {
        Some(t) => title::edit(values, f.id, t),
        None if f.linked => title::relink(values, f.id),
        None => {
            values.remove(f.id);
        }
    }
    Ok(())
}
```

`papers` and `MARGIN_INCHES` are imported at the top of the file already (`use crate::{..., MARGIN_INCHES, ..., papers, ...}`); `Deserialize` is imported with `Serialize`; `title` is the module (`use crate::title::{self, Values}`).

- [ ] **Step 3: Run the tests and the checks.**

```bash
export PATH=/opt/homebrew/opt/rustup/bin:$PATH
cargo test -p cave-sheet
cargo fmt -p cave-sheet
cargo clippy -p cave-sheet --all-targets -- -D warnings
python3 tools/make_code_index.py && python3 tools/make_code_index.py --check
```

Expected: all pass. If `turning_the_band_off_gives_the_default_frame_the_whole_paper` finds no band (footer 0 on a blank sheet), the blank sheet holds no title piece: check `blank` still pushes `title`, `bar`, `north`.

- [ ] **Step 4: Commit**

```bash
git add crates/cave-sheet/src/sheetset.rs crates/cave-sheet/tests/edits.rs docs/CODE-INDEX.md
git commit -m "feat(sheet): change a viewframe, a sheet or a title field one setting at a time

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>"
```

---

### Task 3: Sheet doors in cave-wasm and engine.ts

**Goal:** Every sheet change is one engine call that reads the sheet fresh, changes one thing and stores it as one undo step in `sheets`, with refusals in words: a frame's settings, a sheet's name and paper, one title field of a sheet or of a whole grid, taking frames off, a section grid's settings laid out again in the same call, and deleting a grid. `lib/engine.ts` exposes them and `lib/readonly.ts` classifies them.

**Files:**
- Modify: `crates/cave-wasm/src/sheets.rs` (imports; helpers; `generate_sections_now`; seven doors; `registry_door_tests`)
- Modify: `apps/web/src/lib/engine.ts` (wasm import line; types after `SectionGridResult`; wrappers after `sheetSetValues`)
- Modify: `apps/web/src/lib/readonly.ts` (`WRITES`)

**Acceptance Criteria:**
- [ ] `cargo test -p cave-wasm` passes, including the six tests of `registry_door_tests`; the existing `section_grid_tests` still pass (Regenerate is unchanged).
- [ ] `sheet_set(b, {"name":"sheet 1"})` returns `error: another sheet is already called sheet 1`; `sheet_set_frame` on a locked frame's scale returns `error: this viewframe is locked: unlock it to change its scale or twist`.
- [ ] After the wasm rebuild, `npx svelte-check` reports 0 errors and `npm run test:readonly` passes.

**Verify:** `export PATH=/opt/homebrew/opt/rustup/bin:$PATH && cargo test -p cave-wasm && wasm-pack build crates/cave-wasm --target web --out-dir "$PWD/apps/web/src/wasm" --out-name cave_wasm --dev && (cd apps/web && npx svelte-check && npm run test:readonly)` → 0 failed; `svelte-check found 0 errors`; readonly ok.

**Steps:**

- [ ] **Step 1: Write the failing door tests.** Append to `crates/cave-wasm/src/sheets.rs`:

```rust
#[cfg(test)]
mod registry_door_tests {
    use super::*;
    use crate::undo;

    const B: &str = "ANSI B -- 17 x 11";

    fn open() {
        let text = include_str!("../../cave-survey/tests/golden/PitfallCave.json");
        let mut v: serde_json::Value = serde_json::from_str(text).unwrap();
        v["sampleSections"] = serde_json::Value::Bool(true);
        assert!(!crate::open_demo(&v.to_string()).starts_with("error"));
    }

    fn stored() -> Vec<SheetDef> {
        serde_json::from_str(&sheets_list()).unwrap()
    }

    fn sheet(id: &str) -> SheetDef {
        stored().into_iter().find(|s| s.id == id).unwrap()
    }

    fn grid(group: &str, mode: &str, stations: &[&str]) -> String {
        serde_json::json!({
            "group": group, "paper": B, "turned": false, "feet_per_inch": 0.0, "metric": false,
            "mode": mode, "trip": "", "stations": stations, "hidden": [], "title": true, "values": {}
        })
        .to_string()
    }

    fn sections() -> Vec<cave_scene::SectionStation> {
        DOC.with(|d| {
            cave_scene::section_stations(
                d.borrow().as_ref().unwrap(),
                true,
                false,
                &cave_scene::ViewFilter::default(),
            )
        })
    }

    #[test]
    fn a_frame_change_is_one_undo_step_and_a_locked_frame_says_so() {
        open();
        let id = sheet_new("Sheet 1", B, false, 0.0, 0.0, 50.0);
        assert_eq!(sheet_set_frame(&id, "main", r#"{"feet_per_inch":20,"twist":370}"#), "ok");
        let f = &sheet(&id).frames[0];
        assert_eq!((f.feet_per_inch, f.twist), (20.0, 10.0));
        assert!(undo("sheets"));
        let f = &sheet(&id).frames[0];
        assert_eq!((f.feet_per_inch, f.twist), (50.0, 0.0), "scale and twist were one step");
        assert_eq!(sheet_set_frame(&id, "main", r#"{"locked":true}"#), "ok");
        assert_eq!(
            sheet_set_frame(&id, "main", r#"{"feet_per_inch":10}"#),
            "error: this viewframe is locked: unlock it to change its scale or twist"
        );
        assert_eq!(sheet_set_frame(&id, "nope", "{}"), "error: no such viewframe");
        assert_eq!(sheet_remove_frames(&id, r#"["main"]"#), "error: a sheet keeps at least one viewframe");
    }

    #[test]
    fn a_sheet_rename_refuses_a_taken_name_and_a_new_paper_keeps_frames_on_it() {
        open();
        let _a = sheet_new("Sheet 1", B, false, 0.0, 0.0, 50.0);
        let b = sheet_new("Sheet 2", B, false, 0.0, 0.0, 50.0);
        assert_eq!(sheet_set(&b, r#"{"name":"sheet 1"}"#), "error: another sheet is already called sheet 1");
        assert_eq!(sheet_set(&b, r#"{"name":"  "}"#), "error: a sheet needs a name");
        assert_eq!(sheet_set(&b, r#"{"paper":"ISO A4 -- 297 x 210 mm","turned":true}"#), "ok");
        let s = sheet(&b);
        let (w, h) = sheetset::paper_size(&s).unwrap();
        assert!(s.frames.iter().all(|f| f.rect[2] <= w && f.rect[3] <= h));
    }

    #[test]
    fn a_paper_change_keeps_the_stations_of_a_picked_grid_and_its_newer_keys() {
        open();
        let list = sections();
        let (a, b) = (list[5].id.clone(), list[2].id.clone());
        sheet_generate_sections(&grid("sections-1", "pick", &[&a, &b]));
        // a key a newer version wrote in the grid's kept settings
        DOC.with(|d| {
            let mut slot = d.borrow_mut();
            let doc = slot.as_mut().unwrap();
            let mut p: serde_json::Value =
                serde_json::from_str(&blobs::get(doc, "sheetgen:sections-1").unwrap()).unwrap();
            p["future"] = 7.into();
            let acts = blobs::put(doc, "sheetgen:sections-1", &p.to_string());
            doc.edit(acts).unwrap();
        });
        let r = sheet_grid_set("sections-1", r#"{"paper":"ISO A3 -- 420 x 297 mm"}"#);
        assert!(!r.starts_with("error"), "{r}");
        let shown: Vec<String> = stored().into_iter().flat_map(|s| s.frames).map(|f| f.shows).collect();
        assert_eq!(shown, vec![format!("section:{b}"), format!("section:{a}")]);
        assert!(stored().iter().all(|s| s.paper.starts_with("ISO A3")));
        let p: serde_json::Value = serde_json::from_str(&sheet_gen_params("sections-1")).unwrap();
        assert_eq!((p["mode"].as_str(), p["future"].as_i64()), (Some("pick"), Some(7)));
        assert!(undo("sheets"));
        assert!(stored().iter().all(|s| s.paper.starts_with("ANSI B")), "one undo step");
        assert!(sheet_grid_set("sections-1", r#"{"mode":"some"}"#).starts_with("error"));
        assert_eq!(sheet_grid_set("nope", "{}"), "error: no such section grid");
    }

    #[test]
    fn a_grid_title_field_changes_every_sheet_and_the_kept_settings() {
        open();
        sheet_generate_sections(&grid("sections-1", "all", &[]));
        assert_eq!(sheet_grid_set_title("sections-1", "location", "Big Hollow"), "ok");
        let all = stored();
        assert!(!all.is_empty());
        assert!(all.iter().all(|s| s.values["location"].text == "Big Hollow"));
        let p: serde_json::Value = serde_json::from_str(&sheet_gen_params("sections-1")).unwrap();
        assert_eq!(p["values"]["location"]["text"], "Big Hollow");
        assert!(undo("sheets"));
        assert!(stored().iter().all(|s| !s.values.contains_key("location")), "one undo step");
        assert!(sheet_grid_set_title("sections-1", "sheetNumber", "2").starts_with("error"));
    }

    #[test]
    fn a_sheets_own_title_field_is_typed_and_given_back() {
        open();
        let id = sheet_new("Sheet 1", B, false, 0.0, 0.0, 50.0);
        assert_eq!(sheet_set_title(&id, "caveName", "Pitfall"), "ok");
        assert_eq!(sheet(&id).values["caveName"].text, "Pitfall");
        assert_eq!(sheet_set_title(&id, "caveName", ""), "ok");
        assert!(!sheet(&id).values.contains_key("caveName"), "it follows the notebook again");
    }

    #[test]
    fn removing_a_grid_leaves_other_groups_and_hand_sheets() {
        open();
        sheet_generate_sections(&grid("sections-1", "all", &[]));
        sheet_generate_sections(&grid("sections-2", "all", &[]));
        let hand = sheet_new("Hand", B, false, 0.0, 0.0, 50.0);
        assert_eq!(sheet_remove_group("sections-1"), "ok");
        let left = stored();
        let group = |s: &SheetDef, g: &str| s.auto.as_ref().is_some_and(|a| a.group == g);
        assert!(!left.iter().any(|s| group(s, "sections-1")));
        assert!(left.iter().any(|s| group(s, "sections-2")));
        assert!(left.iter().any(|s| s.id == hand));
        assert_eq!(sheet_gen_params("sections-1"), "null");
        assert!(undo("sheets"));
        assert!(stored().iter().any(|s| group(s, "sections-1")), "one undo step brings it back");
        assert_eq!(sheet_remove_group("nope"), "error: no such section grid");
    }
}
```

If `cave_scene::SectionStation` is named differently, use the type `cave_scene::section_stations` returns (see `docs/CODE-INDEX.md`).

Run: `cargo test -p cave-wasm registry_door_tests` → does not compile.

- [ ] **Step 2: Imports and helpers.** In `crates/cave-wasm/src/sheets.rs` replace

```rust
use cave_sheet::sheetset::{self, Change, Context, Gen, SectionBox, SectionGen, SheetDef};
```

with

```rust
use cave_sheet::sheetset::{
    self, Change, Context, FrameEdit, Gen, SectionBox, SectionGen, SheetDef, SheetEdit, SheetError,
};
```

and after `fn status(...)` add:

```rust
/// A refused sheet change, in words.
fn said(e: SheetError) -> String {
    match e {
        SheetError::NoFrame => "no such viewframe".into(),
        SheetError::Locked => "this viewframe is locked: unlock it to change its scale or twist".into(),
        SheetError::FromGrid => "a section cell takes its scale, twist and label from its grid".into(),
        SheetError::BadScale => "a scale must be between 1:10 and 1:100000".into(),
        SheetError::BadNumber => "that is not a number".into(),
        SheetError::UnknownPaper => "unknown paper".into(),
        SheetError::NameTaken(n) => format!("another sheet is already called {n}"),
        SheetError::EmptyName => "a sheet needs a name".into(),
        SheetError::LastFrame => "a sheet keeps at least one viewframe".into(),
        SheetError::UnknownField => "no such title block field".into(),
    }
}

/// The stored sheet `id`, read fresh.
fn one(doc: &Document, id: &str) -> Result<SheetDef, String> {
    all(doc)
        .into_iter()
        .find(|s| s.id == id)
        .ok_or_else(|| "no such sheet".to_string())
}

/// Actions that store `def`.
fn put_def(doc: &Document, def: &SheetDef) -> Result<Vec<cave_doc::Action>, String> {
    let text = serde_json::to_string(def).map_err(|e| e.to_string())?;
    Ok(blobs::put(doc, &format!("{PREFIX}{}", def.id), &text))
}

/// Reads sheet `id` fresh, changes it with `change` and stores it as one step in `sheets` (nothing when unchanged).
fn change_sheet(
    id: &str,
    change: impl FnOnce(&Document, &mut SheetDef) -> Result<(), String>,
) -> String {
    status(with_doc(|doc| {
        let mut def = one(doc, id)?;
        let before = def.clone();
        change(doc, &mut def)?;
        if def == before {
            return Ok(());
        }
        let actions = put_def(doc, &def)?;
        apply(doc, actions)
    }))
}

/// A title field's typed words, or `None` to clear it.
fn words(text: &str) -> Option<&str> {
    (!text.trim().is_empty()).then_some(text)
}
```

- [ ] **Step 3: Factor out laying out a grid.** In `sheet_generate_sections`, replace the opening

```rust
pub fn sheet_generate_sections(params: &str) -> String {
    let r = with_doc(|doc| {
        let mut p = serde_json::from_str::<SectionGridParams>(params).map_err(|e| e.to_string())?;
        p.kind = sections_kind();
```

with

```rust
pub fn sheet_generate_sections(params: &str) -> String {
    let r = with_doc(|doc| {
        let p = serde_json::from_str::<SectionGridParams>(params).map_err(|e| e.to_string())?;
        generate_sections_now(doc, p)
    });
    match r {
        Ok(v) => v.to_string(),
        Err(e) => format!("error: {e}"),
    }
}

/// Lays a section grid out with settings `p` and stores its sheets and settings as one step in `sheets`
/// (sheets a person changed by hand are kept). Gives `{sheets, sections, scale, kept, too_big}`.
fn generate_sections_now(
    doc: &mut Document,
    mut p: SectionGridParams,
) -> Result<serde_json::Value, String> {
    {
        p.kind = sections_kind();
```

and replace its end

```rust
        apply(doc, actions)?;
        Ok(
            serde_json::json!({"sheets": count, "sections": boxes.len(), "scale": fpi, "kept": kept, "too_big": too_big}),
        )
    });
    match r {
        Ok(v) => v.to_string(),
        Err(e) => format!("error: {e}"),
    }
}
```

with

```rust
        apply(doc, actions)?;
        Ok(
            serde_json::json!({"sheets": count, "sections": boxes.len(), "scale": fpi, "kept": kept, "too_big": too_big}),
        )
    }
}
```

(The body in between stays as it is; the inner block keeps its indentation so the diff is small. `cargo fmt -p cave-wasm` tidies it.)

- [ ] **Step 4: The doors.** After `sheet_set_values` add:

```rust
/// Changes one viewframe of a stored sheet (`edit` is JSON: any of `feet_per_inch`, `twist`, `locked`, `label`,
/// `hidden`). One undo step in `sheets`. Returns `ok` or `error: ...` in words.
#[wasm_bindgen]
pub fn sheet_set_frame(sheet: &str, frame: &str, edit: &str) -> String {
    change_sheet(sheet, |_, def| {
        let e: FrameEdit = serde_json::from_str(edit).map_err(|e| e.to_string())?;
        sheetset::edit_frame(def, frame, &e).map_err(said)
    })
}

/// Changes a stored sheet's name, paper, way up or band (`edit` is JSON). A name another sheet has is refused.
/// One undo step in `sheets`. Returns `ok` or `error: ...` in words.
#[wasm_bindgen]
pub fn sheet_set(sheet: &str, edit: &str) -> String {
    change_sheet(sheet, |doc, def| {
        let e: SheetEdit = serde_json::from_str(edit).map_err(|e| e.to_string())?;
        let others: Vec<SheetDef> = all(doc).into_iter().filter(|s| s.id != def.id).collect();
        sheetset::edit_sheet(def, &others, &e, &context(doc).filled).map_err(said)
    })
}

/// Types one title block field of a stored sheet (empty text: it follows the notebook again, or is empty).
/// One undo step in `sheets`. Returns `ok` or `error: ...`.
#[wasm_bindgen]
pub fn sheet_set_title(sheet: &str, field: &str, text: &str) -> String {
    change_sheet(sheet, |_, def| {
        sheetset::set_title(&mut def.values, field, words(text)).map_err(said)
    })
}

/// Types one title block field on every sheet of a grid and in the settings it is laid out from (empty text: it
/// follows the notebook again, or is empty). One field per call, so two people typing different fields both keep
/// theirs. One undo step in `sheets`. Returns `ok` or `error: ...`.
#[wasm_bindgen]
pub fn sheet_grid_set_title(group: &str, field: &str, text: &str) -> String {
    status(with_doc(|doc| {
        let key = format!("{GEN_PREFIX}{group}");
        let mut actions = Vec::new();
        let mut found = false;
        for mut s in all(doc)
            .into_iter()
            .filter(|s| s.auto.as_ref().is_some_and(|a| a.group == group))
        {
            found = true;
            let before = s.clone();
            sheetset::set_title(&mut s.values, field, words(text)).map_err(said)?;
            if s != before {
                actions.extend(put_def(doc, &s)?);
            }
        }
        if let Some(raw) = blobs::get(doc, &key)
            && let Ok(mut p) = serde_json::from_str::<serde_json::Value>(&raw)
        {
            found = true;
            let mut v: Values = serde_json::from_value(p["values"].take()).unwrap_or_default();
            sheetset::set_title(&mut v, field, words(text)).map_err(said)?;
            p["values"] = serde_json::to_value(&v).map_err(|e| e.to_string())?;
            actions.extend(blobs::put(doc, &key, &p.to_string()));
        }
        if !found {
            return Err("no such section grid".into());
        }
        apply(doc, actions)
    }))
}

/// Takes viewframes (`ids`, a JSON array) off a stored sheet, never its last one. One undo step in `sheets`.
#[wasm_bindgen]
pub fn sheet_remove_frames(sheet: &str, ids: &str) -> String {
    change_sheet(sheet, |_, def| {
        let ids: Vec<String> = serde_json::from_str(ids).map_err(|e| e.to_string())?;
        sheetset::remove_frames(def, &ids).map_err(said)
    })
}

/// A partial change to a section grid's kept settings.
#[derive(Default, Deserialize)]
#[serde(default)]
struct GridPatch {
    mode: Option<String>,
    trip: Option<String>,
    stations: Option<Vec<String>>,
    feet_per_inch: Option<f64>,
    paper: Option<String>,
    turned: Option<bool>,
    hidden: Option<Vec<String>>,
    title: Option<bool>,
}

/// Changes a section grid's settings (`patch`: any of `mode`, `trip`, `stations`, `feet_per_inch`, `paper`,
/// `turned`, `hidden`, `title`) read fresh, and lays the grid out again in the same undo step in `sheets` (sheets
/// changed by hand are kept). Returns `{sheets, sections, scale, kept, too_big}` or `error: ...`.
#[wasm_bindgen]
pub fn sheet_grid_set(group: &str, patch: &str) -> String {
    let r = with_doc(|doc| {
        let raw = blobs::get(doc, &format!("{GEN_PREFIX}{group}")).ok_or("no such section grid")?;
        let v: serde_json::Value = serde_json::from_str(&raw).map_err(|e| e.to_string())?;
        if v["kind"] != "sections" {
            return Err("no such section grid".into());
        }
        let mut p: SectionGridParams = serde_json::from_value(v).map_err(|e| e.to_string())?;
        let q: GridPatch = serde_json::from_str(patch).map_err(|e| e.to_string())?;
        if let Some(m) = q.mode {
            if !["all", "trip", "pick"].contains(&m.as_str()) {
                return Err(format!("no way of choosing sections called {m}"));
            }
            p.mode = m;
        }
        if let Some(t) = q.trip {
            p.trip = t;
        }
        if let Some(s) = q.stations {
            p.stations = s;
        }
        if let Some(f) = q.feet_per_inch {
            if !f.is_finite() || f < 0.0 {
                return Err("not a scale".into());
            }
            p.feet_per_inch = f;
        }
        if let Some(x) = q.paper {
            p.paper = x;
        }
        if let Some(t) = q.turned {
            p.turned = t;
        }
        if let Some(h) = q.hidden {
            p.hidden = h;
        }
        if let Some(t) = q.title {
            p.title = t;
        }
        generate_sections_now(doc, p)
    });
    match r {
        Ok(v) => v.to_string(),
        Err(e) => format!("error: {e}"),
    }
}

/// Deletes a section grid: every sheet it made (changed by hand or not: the person asked to delete the grid) and
/// its kept settings, as one undo step in `sheets`. Other grids and hand-made sheets stay.
#[wasm_bindgen]
pub fn sheet_remove_group(group: &str) -> String {
    status(with_doc(|doc| {
        let key = format!("{GEN_PREFIX}{group}");
        let ids: Vec<String> = all(doc)
            .into_iter()
            .filter(|s| s.auto.as_ref().is_some_and(|a| a.group == group))
            .map(|s| s.id)
            .collect();
        if ids.is_empty() && blobs::get(doc, &key).is_none() {
            return Err("no such section grid".into());
        }
        let mut actions: Vec<cave_doc::Action> = ids
            .iter()
            .flat_map(|id| blobs::remove(doc, &format!("{PREFIX}{id}")))
            .collect();
        actions.extend(blobs::remove(doc, &key));
        apply(doc, actions)
    }))
}
```

- [ ] **Step 5: Run the Rust tests and checks.**

```bash
export PATH=/opt/homebrew/opt/rustup/bin:$PATH
cargo test -p cave-wasm
cargo fmt -p cave-wasm
cargo clippy -p cave-wasm --all-targets -- -D warnings
python3 tools/make_code_index.py && python3 tools/make_code_index.py --check
```

Expected: all pass.

- [ ] **Step 6: engine.ts types and wrappers.** Re-read `apps/web/src/lib/engine.ts`. In the wasm import line, before ` } from '../wasm/cave_wasm.js';`, add `, sheet_set_frame, sheet_set, sheet_set_title, sheet_grid_set_title, sheet_remove_frames, sheet_grid_set, sheet_remove_group`. After the `SectionGridResult` interface add:

```ts
/** One change to a viewframe: only what is given changes (spec 2026-12-14-sheets-frames-registry). */
export interface FrameEdit {
  feet_per_inch?: number;
  /** Degrees counter-clockwise (the engine wraps it to −180…180). */
  twist?: number;
  locked?: boolean;
  label?: string;
  /** Every kind not shown through the frame. */
  hidden?: string[];
}
/** One change to a stored sheet. */
export interface SheetEdit {
  name?: string;
  paper?: string;
  turned?: boolean;
  band?: boolean;
}
/** A partial change to a section grid's kept settings (laid out again in the same step). */
export type GridPatch = Partial<Pick<SectionGridParams, 'mode' | 'trip' | 'stations' | 'feet_per_inch' | 'paper' | 'turned' | 'hidden' | 'title'>>;
```

After the `sheetSetValues` wrapper add:

```ts
  /** Changes one viewframe (one undo step in Sheets); `ok` or `error: ...` in words. */
  sheetSetFrame: (sheet: string, frame: string, e: FrameEdit): string => sheet_set_frame(sheet, frame, JSON.stringify(e)),
  /** Changes a sheet's name, paper, way up or band (a taken name is refused). */
  sheetSet: (sheet: string, e: SheetEdit): string => sheet_set(sheet, JSON.stringify(e)),
  /** Types one title block field of a sheet ('' follows the notebook again). */
  sheetSetTitle: (sheet: string, field: string, text: string): string => sheet_set_title(sheet, field, text),
  /** Types one title block field on every sheet of a grid and in its kept settings. */
  sheetGridSetTitle: (group: string, field: string, text: string): string => sheet_grid_set_title(group, field, text),
  /** Takes viewframes off a sheet, never its last one. */
  sheetRemoveFrames: (sheet: string, ids: string[]): string => sheet_remove_frames(sheet, JSON.stringify(ids)),
  /** Changes a section grid's settings and lays it out again, one undo step. */
  sheetGridSet: (group: string, patch: GridPatch): SectionGridResult | string => {
    const r = sheet_grid_set(group, JSON.stringify(patch));
    return r.startsWith('error') ? r : (JSON.parse(r) as SectionGridResult);
  },
  /** Deletes a section grid: its sheets and its kept settings, one undo step. */
  sheetRemoveGroup: (group: string): string => sheet_remove_group(group),
```

- [ ] **Step 7: Classify the writes.** Re-read `apps/web/src/lib/readonly.ts`. In `WRITES`, after `'sheetSetValues',` add:

```ts
  'sheetSetFrame',
  'sheetSet',
  'sheetSetTitle',
  'sheetGridSetTitle',
  'sheetRemoveFrames',
  'sheetGridSet',
  'sheetRemoveGroup',
```

- [ ] **Step 8: Check the web build.**

```bash
wasm-pack build crates/cave-wasm --target web --out-dir "$PWD/apps/web/src/wasm" --out-name cave_wasm --dev
cd apps/web && npx svelte-check && npm run test:readonly
```

Expected: `svelte-check found 0 errors`; readonly passes.

- [ ] **Step 9: Commit**

```bash
git add crates/cave-wasm/src/sheets.rs apps/web/src/lib/engine.ts apps/web/src/lib/readonly.ts docs/CODE-INDEX.md
git commit -m "feat(wasm): one-change doors for viewframes, sheets, title fields and section grids

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>"
```

---

### Task 4: The rock halo kept in the cave (cave-draw, cave-wasm, engine.ts)

**Goal:** The halo is three Setting entities (`halo`, `halo-reach`, `halo-fade`) read with defaults (on, 6 m, 0.5) and clamped (1–60 m, 0–1); each write is one step in `settings`; two devices changing Distance and Fade at once both keep theirs; a device's own halo can be copied into a cave that has none, on no undo history.

**Files:**
- Modify: `crates/cave-draw/src/lib.rs` (after `set_drawing_scale`)
- Create: `crates/cave-draw/tests/halo.rs`
- Modify: `crates/cave-wasm/src/lib.rs` (doors after `set_drawing_scale`; `halo_door_tests` at the end)
- Modify: `apps/web/src/lib/engine.ts` (import line; `HaloSettings`; wrappers after `setDrawingScale`)
- Modify: `apps/web/src/lib/readonly.ts` (`WRITES`, `READS`)

**Acceptance Criteria:**
- [ ] `cargo test -p cave-draw` passes, including the three tests of `tests/halo.rs` (convergence among them).
- [ ] `cargo test -p cave-wasm` passes, including `the_halo_is_kept_in_the_cave_on_the_settings_history` and `a_devices_halo_is_copied_in_once_and_is_not_undone`.
- [ ] After the wasm rebuild, `npx svelte-check` 0 errors and `npm run test:readonly` passes.

**Verify:** `export PATH=/opt/homebrew/opt/rustup/bin:$PATH && cargo test -p cave-draw -p cave-wasm && wasm-pack build crates/cave-wasm --target web --out-dir "$PWD/apps/web/src/wasm" --out-name cave_wasm --dev && (cd apps/web && npx svelte-check && npm run test:readonly)` → 0 failed; 0 errors.

**Steps:**

- [ ] **Step 1: Write the failing tests.** Create `crates/cave-draw/tests/halo.rs`:

```rust
//! The rock halo kept in the cave (spec 2026-12-14-sheets-frames-registry decision 25): three settings with
//! defaults, held to their ranges, and two people's changes to different ones both kept.

use cave_doc::{ActorId, Document};
use cave_draw::{
    HALO_DEFAULT, Halo, halo, halo_is_set, set_halo_fade, set_halo_reach, set_halo_show,
};

#[test]
fn a_cave_with_no_halo_reads_the_defaults() {
    let doc = Document::new(ActorId(1));
    assert_eq!(halo(&doc), HALO_DEFAULT);
    assert_eq!(HALO_DEFAULT, Halo { show: true, reach: 6.0, fade: 0.5 });
    assert!(!halo_is_set(&doc));
}

#[test]
fn values_are_held_to_their_ranges_and_an_unchanged_one_writes_nothing() {
    let mut doc = Document::new(ActorId(1));
    doc.edit(set_halo_reach(&doc, 99.0).unwrap()).unwrap();
    doc.edit(set_halo_fade(&doc, -1.0).unwrap()).unwrap();
    doc.edit(set_halo_show(&doc, false).unwrap()).unwrap();
    assert_eq!(halo(&doc), Halo { show: false, reach: 60.0, fade: 0.0 });
    assert!(halo_is_set(&doc));
    assert!(set_halo_reach(&doc, 60.0).unwrap().is_empty());
    assert!(set_halo_show(&doc, false).unwrap().is_empty());
    assert!(set_halo_reach(&doc, f64::NAN).is_err());
    assert!(set_halo_fade(&doc, f64::INFINITY).is_err());
}

#[test]
fn two_people_changing_distance_and_fade_at_once_both_keep_theirs() {
    let base = Document::new(ActorId(1));
    let copy = |actor: u64| {
        let mut d = Document::new(ActorId(actor));
        for op in base.snapshot() {
            d.apply(&op).unwrap();
        }
        d
    };
    let (mut x, mut y) = (copy(2), copy(3));
    let ax = set_halo_reach(&x, 12.0).unwrap();
    let ox = x.edit(ax).unwrap().ops;
    let ay = set_halo_fade(&y, 0.2).unwrap();
    let oy = y.edit(ay).unwrap().ops;
    let (mut p, mut q) = (copy(4), copy(5));
    for op in ox.iter().chain(&oy) {
        p.apply(op).unwrap();
    }
    for op in oy.iter().chain(&ox) {
        q.apply(op).unwrap();
    }
    assert_eq!(p, q, "either order gives the same cave");
    assert_eq!(halo(&p), Halo { show: true, reach: 12.0, fade: 0.2 });
}
```

Run: `cargo test -p cave-draw --test halo` → does not compile.

- [ ] **Step 2: The halo settings.** In `crates/cave-draw/src/lib.rs`, after `set_drawing_scale`, add:

```rust
/// The rock halo: whether it is drawn, how far it reaches into the rock (metres) and how it fades (0 holds then
/// drops, 1 quick with a long tail). Kept in the cave, so everyone looking at it sees the same halo.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Halo {
    /// Drawn or not.
    pub show: bool,
    /// How far it reaches, metres.
    pub reach: f64,
    /// How it fades, 0 to 1.
    pub fade: f64,
}

/// The halo a cave has until one is set.
pub const HALO_DEFAULT: Halo = Halo {
    show: true,
    reach: 6.0,
    fade: 0.5,
};

/// The range the halo's reach may take, metres.
pub const HALO_REACH_RANGE: (f64, f64) = (1.0, 60.0);

/// The halo's setting keys: each its own Setting entity, so two people changing different ones both keep theirs.
const HALO_KEYS: [&str; 3] = ["halo", "halo-reach", "halo-fade"];

fn halo_number(doc: &Document, key: &str) -> Option<f64> {
    blobs::get(doc, key)
        .and_then(|t| t.trim().parse::<f64>().ok())
        .filter(|n| n.is_finite())
}

/// A number as short text (`6`, `0.25`).
fn short_number(n: f64) -> String {
    let r = (n * 1000.0).round() / 1000.0;
    format!("{r}")
}

/// The cave's halo; a missing or unreadable setting reads as the default, one out of range is held to it.
pub fn halo(doc: &Document) -> Halo {
    Halo {
        show: blobs::get(doc, HALO_KEYS[0]).map_or(HALO_DEFAULT.show, |t| t.trim() != "0"),
        reach: halo_number(doc, HALO_KEYS[1]).map_or(HALO_DEFAULT.reach, |n| {
            n.clamp(HALO_REACH_RANGE.0, HALO_REACH_RANGE.1)
        }),
        fade: halo_number(doc, HALO_KEYS[2]).map_or(HALO_DEFAULT.fade, |n| n.clamp(0.0, 1.0)),
    }
}

/// True when the cave has any of the halo's settings (a device's own halo is then never copied in).
pub fn halo_is_set(doc: &Document) -> bool {
    HALO_KEYS.iter().any(|k| blobs::get(doc, k).is_some())
}

/// Actions that show or hide the halo (nothing when it already is).
pub fn set_halo_show(doc: &Document, show: bool) -> Result<Vec<Action>, DrawError> {
    Ok(blobs::put(doc, HALO_KEYS[0], if show { "1" } else { "0" }))
}

/// Actions that set how far the halo reaches, metres (held to `HALO_REACH_RANGE`; nothing when unchanged).
pub fn set_halo_reach(doc: &Document, metres: f64) -> Result<Vec<Action>, DrawError> {
    if !metres.is_finite() {
        return Err(DrawError::BadStroke);
    }
    let m = metres.clamp(HALO_REACH_RANGE.0, HALO_REACH_RANGE.1);
    Ok(blobs::put(doc, HALO_KEYS[1], &short_number(m)))
}

/// Actions that set how the halo fades, 0 to 1 (held to it; nothing when unchanged).
pub fn set_halo_fade(doc: &Document, fade: f64) -> Result<Vec<Action>, DrawError> {
    if !fade.is_finite() {
        return Err(DrawError::BadStroke);
    }
    Ok(blobs::put(doc, HALO_KEYS[2], &short_number(fade.clamp(0.0, 1.0))))
}
```

(`blobs` is this crate's module; `Document`, `Action` are imported at the top of `lib.rs`.)

- [ ] **Step 3: The doors.** In `crates/cave-wasm/src/lib.rs`, after `set_drawing_scale`, add:

```rust
/// The rock halo as JSON `{show, reach, fade}` (reach in metres); the defaults when the cave has none.
#[wasm_bindgen]
pub fn halo() -> String {
    let h = DOC.with(|d| {
        d.borrow()
            .as_ref()
            .map_or(cave_draw::HALO_DEFAULT, cave_draw::halo)
    });
    serde_json::json!({"show": h.show, "reach": h.reach, "fade": h.fade}).to_string()
}

/// Sets one of the halo's settings (`show`: 0 or 1; `reach`: metres; `fade`: 0 to 1). One undoable edit in the
/// settings history. Returns `ok` or `error: ...`.
#[wasm_bindgen]
pub fn set_halo(field: &str, value: f64) -> String {
    let result = DOC.with(|d| {
        let mut slot = d.borrow_mut();
        let doc = slot.as_mut().ok_or("no cave is open")?;
        let actions = match field {
            "show" => cave_draw::set_halo_show(doc, value != 0.0),
            "reach" => cave_draw::set_halo_reach(doc, value),
            "fade" => cave_draw::set_halo_fade(doc, value),
            _ => return Err(format!("no halo setting called {field}")),
        }
        .map_err(|e| format!("{e:?}"))?;
        if actions.is_empty() {
            return Ok(());
        }
        let edit = doc.edit(actions).map_err(|e| format!("{e:?}"))?;
        record_edit("settings", &edit);
        Ok::<(), String>(())
    });
    match result {
        Ok(()) => "ok".into(),
        Err(e) => format!("error: {e}"),
    }
}

/// Copies a device's own halo (`{show, reach, fade}`) into a cave that has none (spec 2026-12-14-sheets-frames-registry
/// decision 26): all three in one edit, journalled and synced like any change but put on no undo history, so a
/// person's first Undo never takes back what they did not do. Nothing when the cave already has a halo.
#[wasm_bindgen]
pub fn halo_adopt(json: &str) -> String {
    #[derive(serde::Deserialize)]
    struct Given {
        show: bool,
        reach: f64,
        fade: f64,
    }
    let result = DOC.with(|d| {
        let mut slot = d.borrow_mut();
        let doc = slot.as_mut().ok_or("no cave is open")?;
        let g: Given = serde_json::from_str(json).map_err(|e| e.to_string())?;
        if cave_draw::halo_is_set(doc) {
            return Ok(());
        }
        let mut actions = cave_draw::set_halo_show(doc, g.show).map_err(|e| format!("{e:?}"))?;
        actions.extend(cave_draw::set_halo_reach(doc, g.reach).map_err(|e| format!("{e:?}"))?);
        actions.extend(cave_draw::set_halo_fade(doc, g.fade).map_err(|e| format!("{e:?}"))?);
        let edit = doc.edit(actions).map_err(|e| format!("{e:?}"))?;
        filelog::record("settings", &edit, false, false); // journalled, on no history
        Ok::<(), String>(())
    });
    match result {
        Ok(()) => "ok".into(),
        Err(e) => format!("error: {e}"),
    }
}
```

At the end of the file add:

```rust
#[cfg(test)]
mod halo_door_tests {
    use super::*;

    fn open() {
        let text = include_str!("../../cave-survey/tests/golden/PitfallCave.json");
        assert!(!open_demo(text).starts_with("error"));
    }

    fn now() -> serde_json::Value {
        serde_json::from_str(&halo()).unwrap()
    }

    #[test]
    fn the_halo_is_kept_in_the_cave_on_the_settings_history() {
        open();
        assert_eq!(now(), serde_json::json!({"show": true, "reach": 6.0, "fade": 0.5}));
        assert_eq!(set_halo("reach", 99.0), "ok");
        assert_eq!(now()["reach"], 60.0, "held to 60 m");
        assert!(set_halo("glow", 1.0).starts_with("error"));
        assert!(undo("settings"));
        assert_eq!(now()["reach"], 6.0);
    }

    #[test]
    fn a_devices_halo_is_copied_in_once_and_is_not_undone() {
        open();
        assert_eq!(halo_adopt(r#"{"show":false,"reach":12,"fade":0.2}"#), "ok");
        assert_eq!(now(), serde_json::json!({"show": false, "reach": 12.0, "fade": 0.2}));
        assert!(!undo("settings"), "the copy-in is on no history");
        assert_eq!(halo_adopt(r#"{"show":true,"reach":30,"fade":0.9}"#), "ok");
        assert_eq!(now()["reach"], 12.0, "a cave that has a halo keeps it");
    }
}
```

- [ ] **Step 4: Run the Rust tests and checks.**

```bash
export PATH=/opt/homebrew/opt/rustup/bin:$PATH
cargo test -p cave-draw -p cave-wasm
cargo fmt -p cave-draw -p cave-wasm
cargo clippy -p cave-draw -p cave-wasm --all-targets -- -D warnings
python3 tools/make_code_index.py && python3 tools/make_code_index.py --check
```

- [ ] **Step 5: engine.ts and readonly.ts.** Re-read both. In `engine.ts`'s wasm import line, before ` } from '../wasm/cave_wasm.js';`, add `, halo, set_halo, halo_adopt`. Near `SheetOptions` add:

```ts
/** The rock halo as the cave keeps it (spec 2026-12-14-sheets-frames-registry decision 25). */
export interface HaloSettings {
  show: boolean;
  /** Metres. */
  reach: number;
  /** 0 holds then drops, 1 quick with a long tail. */
  fade: number;
}
```

After the `setDrawingScale` wrapper add:

```ts
  /** The cave's rock halo (the defaults when it has none). */
  halo: (): HaloSettings => JSON.parse(halo()),
  /** Sets one halo setting (`show` 0 or 1, `reach` metres, `fade` 0–1): one undo step in Settings. */
  setHalo: (field: 'show' | 'reach' | 'fade', value: number): string => set_halo(field, value),
  /** Copies this device's halo into a cave that has none, on no undo history. */
  haloAdopt: (h: HaloSettings): string => halo_adopt(JSON.stringify(h)),
```

In `readonly.ts`, add `'setHalo',` and `'haloAdopt',` to `WRITES` (after `'sheetRemoveGroup',`) and `'halo',` to `READS` (after `'drawingScale',`).

- [ ] **Step 6: Check the web build.**

```bash
wasm-pack build crates/cave-wasm --target web --out-dir "$PWD/apps/web/src/wasm" --out-name cave_wasm --dev
cd apps/web && npx svelte-check && npm run test:readonly
```

- [ ] **Step 7: Commit**

```bash
git add crates/cave-draw/src/lib.rs crates/cave-draw/tests/halo.rs crates/cave-wasm/src/lib.rs apps/web/src/lib/engine.ts apps/web/src/lib/readonly.ts docs/CODE-INDEX.md
git commit -m "feat(draw): the rock halo kept in the cave as three settings, with a one-time copy-in

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>"
```

---

### Task 5: Greyed settings, All fields, placeholders and the new groups (properties.ts)

**Goal:** The registry knows the four new subject types and six new groups (`Frame`, `Sections`, `Paper`, `Shows`, `Title block`, `Halo` after `Leader`, before `Dimensions`); a `Prop` may be greyed with a reason (`disabled`), kept under its group's All fields… (`more`), show what an empty text field follows (`placeholder`) and offer choices that follow the pick (`options(subjects)`); viewframes, grids, sheets and the halo have no Note.

**Files:**
- Modify: `apps/web/src/lib/properties.ts` (`SubjectType`, `GROUPS`, `Prop`, new `disabledWhy`)
- Modify: `apps/web/src/lib/note-prop.ts` (`applies`)
- Modify: `apps/web/tests/properties.check.ts` (append)

**Acceptance Criteria:**
- [ ] `npm run test:properties` passes with the new cases (greyed only when every picked thing gives a reason; the group order; no Note on the four new kinds).
- [ ] `npm run test:media` and `npx svelte-check` still pass (every existing `options: () => ...` still type-checks).

**Verify:** `cd apps/web && npm run test:properties && npm run test:media && npx svelte-check` → `properties ok`; media ok; 0 errors.

**Steps:**

- [ ] **Step 1: Write the failing tests.** Re-read `apps/web/tests/properties.check.ts` (pieces 2 and 3 appended to it). Append before the final `if (bad) process.exit(1);` (if `GROUPS` or `noteProp`/`io` are named differently now, use the names the file has):

```ts
// spec 2026-12-14-sheets-frames-registry: greyed settings, the sheet groups, no Note on sheets and the halo
import { disabledWhy } from '../src/lib/properties.ts';
const p4locked: Prop<S> = { ...note, id: 'locked', disabled: (s) => (s.data.note === 'x' ? 'Locked' : null) };
ok(disabledWhy([st, sh], p4locked) === 'Locked', 'every picked thing gives a reason: greyed, with that reason');
ok(disabledWhy([st, sh2], p4locked) === null, 'one of them can change: not greyed');
ok(disabledWhy([], p4locked) === null && disabledWhy([st], note) === null, 'nothing picked, or no rule: not greyed');
const p4at = (g: string) => (GROUPS as readonly string[]).indexOf(g);
ok(
  ['Frame', 'Sections', 'Paper', 'Shows', 'Title block', 'Halo'].every((g, i) => p4at(g) === p4at('Leader') + 1 + i) && p4at('Dimensions') === p4at('Halo') + 1,
  'the sheet groups come after Leader, before Dimensions',
);
const p4note = noteProp(io, (s) => s.data as NoteData, () => false);
ok(
  ['viewframe', 'sectiongrid', 'sheet', 'halo'].every((type) => !p4note.applies({ type, id: 'x', data: {} } as Subject)) && p4note.applies({ type: 'station', id: 'a', data: {} }),
  'viewframes, grids, sheets and the halo have no Note',
);
```

Run: `cd apps/web && npm run test:properties` → fails (`disabledWhy` is not exported).

- [ ] **Step 2: properties.ts.** Re-read `apps/web/src/lib/properties.ts`.

(a) Add the four kinds to `SubjectType` (keep every kind pieces 2 and 3 added). As of `7cc346f`, replace

```ts
export type SubjectType = 'station' | 'shot' | 'drawn' | 'scan' | 'photo' | 'voice' | 'measure' | 'caver';
```

with

```ts
export type SubjectType = 'station' | 'shot' | 'drawn' | 'scan' | 'photo' | 'voice' | 'measure' | 'caver' | 'viewframe' | 'sectiongrid' | 'sheet' | 'halo';
```

(b) In `GROUPS`, insert `'Frame', 'Sections', 'Paper', 'Shows', 'Title block', 'Halo'` right after `'Leader'` and before `'Dimensions'`, and add to the comment above it: `spec 2026-12-14-sheets-frames-registry decision 7: Frame, Sections, Paper, Shows, Title block and Halo after Leader`. As of `7cc346f` the line becomes:

```ts
export const GROUPS = ['Clip', 'Name', 'Note', 'Symbol', 'Line', 'Text format', 'Leader', 'Frame', 'Sections', 'Paper', 'Shows', 'Title block', 'Halo', 'Dimensions', 'Measured', 'Flags', 'Mark', 'Lead', 'Trip', 'Scan', 'Photo', 'Voice note', 'Aim', 'By', 'Caver', 'Info'] as const;
```

(piece 3 adds `Team`, `Start`, `Page`, `Fit` and may move `Name`: keep those, only insert the six.)

(c) In `Prop`, replace

```ts
  /** The choices of a select, as [value, label] (read when the panel is drawn, so the list can follow the cave). */
  options?: () => [string, string][];
```

with

```ts
  /** The choices of a select, as [value, label] (read when the panel is drawn, so the list can follow the cave). Given
   * the picked things, the list may follow them too (a viewframe's unlisted scale offered as "1:N (custom)"). */
  options?: (subjects?: S[]) => [string, string][];
```

and after `one?: true;` add:

```ts
  /** Why this setting cannot be changed on that object now (a locked frame's Scale), or null. Greyed, with the reason
   * as its tooltip, when EVERY picked thing gives one (spec 2026-12-14-sheets-frames-registry decision 12). */
  disabled?(s: S): string | null;
  /** Kept under its group's All fields… on the desktop ribbon (a title block's less used fields); the phone lists it. */
  more?: true;
  /** What an empty text field follows, shown in its place (a linked title field: the notebook's words), or ''. */
  placeholder?(subjects: S[]): string;
```

(d) After `sharedValue` add:

```ts
/** Why a setting is greyed for these subjects: the first reason when every one of them gives one, else null. */
export function disabledWhy<S extends Subject>(subjects: S[], p: Prop<S>): string | null {
  if (!p.disabled || !subjects.length) return null;
  const why = subjects.map((s) => p.disabled!(s));
  return why.every((w) => !!w) ? why[0] : null;
}
```

- [ ] **Step 3: No Note for the new kinds.** Re-read `apps/web/src/lib/note-prop.ts` (piece 3 may already exclude trips and members: add these four to the same rule). As of `7cc346f`, in the header comment replace `// The Note: the one property EVERY selectable object has, so any selection, whatever it mixes, shares at least a Note.` with `// The Note: the property every thing in the cave has (not a viewframe, section grid, sheet or the rock halo: paper and view settings), so any mix of them shares at least a Note.` and replace

```ts
    applies: () => true,
```

with

```ts
    applies: (s) => !NO_NOTE.has(s.type),
```

and above `export function noteProp` add:

```ts
/** Kinds with no Note: settings of paper and view, not things in the cave (spec 2026-12-14-sheets-frames-registry). */
const NO_NOTE = new Set<string>(['viewframe', 'sectiongrid', 'sheet', 'halo']);
```

- [ ] **Step 4: Run the checks.**

```bash
cd apps/web && npm run test:properties && npm run test:media && npx svelte-check
```

Expected: `properties ok`; media ok; `svelte-check found 0 errors`.

- [ ] **Step 5: Commit**

```bash
git add apps/web/src/lib/properties.ts apps/web/src/lib/note-prop.ts apps/web/tests/properties.check.ts
git commit -m "feat(web): registry groups for sheets and the halo, greyed settings, All fields and placeholders

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>"
```

---

### Task 6: A typed plot scale (parseScale)

**Goal:** One helper turns a typed scale (`1:240`, `240`, `1" = 20 ft`, `1 in = 20 ft`, `1 in = 6 m`) into feet of cave per inch of paper, refusing junk and anything outside 1:10 to 1:100 000, with a Node check in `npm test`.

**Files:**
- Create: `apps/web/src/lib/sheet-scale.ts`
- Create: `apps/web/tests/sheet-scale.check.ts`
- Modify: `apps/web/package.json` (`test:sheetscale`; the `test` chain)

**Acceptance Criteria:**
- [ ] `npm run test:sheetscale` prints `sheet scale ok`.
- [ ] `npm test` runs it.

**Verify:** `cd apps/web && npm run test:sheetscale` → `sheet scale ok`.

**Steps:**

- [ ] **Step 1: Write the failing check.** Create `apps/web/tests/sheet-scale.check.ts`:

```ts
// A typed plot scale (spec 2026-12-14-sheets-frames-registry decision 13): paper to ground as 1:N or N, or an inch on
// paper to so many feet or metres of cave; anything else, or a scale outside 1:10 to 1:100 000, is refused.
import { parseScale } from '../src/lib/sheet-scale.ts';

let bad = false;
const ok = (c: boolean, m: string) => {
  if (!c) {
    bad = true;
    console.error('FAIL:', m);
  }
};
const near = (a: number | null, b: number) => a !== null && Math.abs(a - b) < 1e-9;

ok(near(parseScale('1:240'), 20), '1:240 is 20 ft per inch');
ok(near(parseScale('240'), 20), 'a bare N is 1:N');
ok(near(parseScale(' 1 : 1000 '), 1000 / 12), 'spaces are fine');
ok(near(parseScale('1" = 20 ft'), 20), '1" = 20 ft');
ok(near(parseScale('1 in = 20 ft'), 20), '1 in = 20 ft');
ok(near(parseScale('1 inch = 20 feet'), 20), 'words spelled out');
ok(near(parseScale('1 in = 6 m'), 6 / 0.3048), 'metres of cave per inch');
ok(parseScale('') === null && parseScale('abc') === null && parseScale('2:100') === null, 'junk is refused');
ok(parseScale('1:5') === null && parseScale('1:200000') === null && parseScale('1:-5') === null, 'out of range is refused');

if (bad) process.exit(1);
console.log('sheet scale ok');
```

Re-read `apps/web/package.json`. Add `"test:sheetscale": "node --experimental-strip-types tests/sheet-scale.check.ts",` after `"test:ribbongroups"` and append ` && npm run test:sheetscale` to the end of the `"test"` script's command.

Run: `cd apps/web && npm run test:sheetscale` → fails (module not found).

- [ ] **Step 2: The helper.** Create `apps/web/src/lib/sheet-scale.ts`:

```ts
// A plot scale typed by a person (spec 2026-12-14-sheets-frames-registry decision 13). Engine-free.

/** The range a frame's scale may take, as the N of 1:N (`cave_sheet::sheetset::RATIO_RANGE`). */
export const RATIO_RANGE: [number, number] = [10, 100_000];

/** Feet of cave per inch of paper for a typed scale: `1:240` or `240` (paper to ground), or `1" = 20 ft`,
 * `1 in = 20 ft`, `1 in = 6 m`. Null for anything else, or a scale outside 1:10 to 1:100 000. */
export function parseScale(text: string): number | null {
  const t = text.trim().toLowerCase().replace(/\s+/g, ' ').replace(/[”″]/g, '"').replace(/[’′]/g, "'");
  let n: number | null = null;
  let m = t.match(/^(?:1 ?: ?)?(\d+(?:\.\d+)?)$/);
  if (m) n = Number(m[1]);
  else if ((m = t.match(/^1 ?(?:"|in|inch|inches) ?= ?(\d+(?:\.\d+)?) ?(ft|feet|foot|'|m|metres?|meters?)$/))) {
    const feetPerInch = Number(m[1]) * (m[2].startsWith('m') ? 1 / 0.3048 : 1);
    n = feetPerInch * 12;
  }
  if (n === null || !Number.isFinite(n) || n < RATIO_RANGE[0] || n > RATIO_RANGE[1]) return null;
  return n / 12;
}
```

- [ ] **Step 3: Run the check.** `cd apps/web && npm run test:sheetscale` → `sheet scale ok`.

- [ ] **Step 4: Commit**

```bash
git add apps/web/src/lib/sheet-scale.ts apps/web/tests/sheet-scale.check.ts apps/web/package.json
git commit -m "feat(web): parse a typed plot scale (1:N, N, 1\" = 20 ft)

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>"
```

---

### Task 7: Draw greyed settings, All fields, placeholders and Lock (ribbon and phone)

**Goal:** `RegistryGroup` and `CommonProps` grey a setting every picked thing gives a reason for (the reason as its tooltip; on the phone also as words), pass the pick to `options`, show a linked text field's placeholder in the accent colour, draw a `lock` face, break a run of letter buttons into rows of four (Shows: 4 × 2), show the words of a three-choice segmented select, put `more` settings behind the group's **All fields…** popup on the desktop, and send the new kinds' edits to the right Undo (`sheets`, `settings`).

**Files:**
- Modify: `apps/web/src/components/RegistryGroup.svelte`
- Modify: `apps/web/src/components/CommonProps.svelte`

**Acceptance Criteria:**
- [ ] `npx svelte-check` 0 errors; `npm run test:properties` still passes.
- [ ] No setting yet uses `disabled`, `more` or `placeholder`, so the dev build looks unchanged (stations, lines, clips): checked by eye on Pitfall Cave.

**Verify:** `cd apps/web && npx svelte-check && npm run test:properties` → 0 errors; `properties ok`.

**Steps:**

- [ ] **Step 1: RegistryGroup.** Re-read `apps/web/src/components/RegistryGroup.svelte` (piece 2 changed `write` to return whether it worked and made a refused text field go back; piece 3 added `date`, `team`, `multi`, datalist branches).

(a) Imports: add `Lock` to the `@lucide/svelte` import and `disabledWhy` to the `../lib/properties` import. In `ICONS` add `lock: Lock`.

(b) Choices that follow the pick: replace every `p.options?.()` with `p.options?.(subjects)` (the segmented and the select branches, and any piece 3 added).

(c) Rows of four buttons, and more settings set aside. Replace, in the `cells` derivation,

```ts
    for (const p of list) {
```

with

```ts
    for (const p of list.filter((q) => !q.more)) {
```

and

```ts
        if (last && 'letters' in last) last.letters.push(p);
```

with

```ts
        // a run of buttons breaks into rows of four (a viewframe's Shows: 4 × 2)
        if (last && 'letters' in last && last.letters.length < 4) last.letters.push(p);
```

and after `const bigs = ...` add:

```ts
  /** Settings kept under All fields… (a title block's less used fields), drawn in a popup. */
  const moreList = $derived(list.filter((p) => p.more));
  let moreAt = $state<{ x: number; y: number } | null>(null);
  function openMore(e: MouseEvent) {
    const r = (e.currentTarget as HTMLElement).getBoundingClientRect();
    moreAt = moreAt ? null : { x: Math.max(8, Math.min(r.left, window.innerWidth - 420)), y: r.bottom + 4 };
  }
  /** Why a setting is greyed now (every picked thing gives a reason), or null. */
  const why = (p: Prop): string | null => disabledWhy(subjects, p);
  /** A text field's words as shown: '' when the picked things differ. */
  const textOf = (p: Prop): string => {
    const sv = sharedValue(subjects, p);
    return sv.various ? '' : String(sv.value ?? '');
  };
  /** What an empty text field shows: VARIOUS, what it follows (a linked title field), or its name. */
  const hintOf = (p: Prop): string => (sharedValue(subjects, p).various ? 'VARIOUS' : p.placeholder?.(subjects) || p.label);
  /** A linked text field following something (drawn in the accent colour). */
  const follows = (p: Prop): boolean => !textOf(p) && !!p.placeholder?.(subjects) && !sharedValue(subjects, p).various;
```

and in the pick-reset `untrack` block add `moreAt = null;`.

(d) Grey a setting. Replace

```svelte
            {@const p = cell.p}
            {@const sv = sharedValue(subjects, p)}
```

with

```svelte
            {@const p = cell.p}
            {@const sv = sharedValue(subjects, p)}
            {@const off = why(p)}
            <!-- a fieldset greys every control inside it at once; `display: contents` keeps the layout -->
            <fieldset class="dis" disabled={!!off} title={off ?? undefined}>
```

and close it: the generic branch's inner `{#if relative(...)} ... {/if}` chain is followed by the outer `{/if}` and `</span>`. Replace

```svelte
            {/if}
          {/if}
        </span>
```

with

```svelte
            {/if}
            </fieldset>
          {/if}
        </span>
```

In the `letters` branch's button and the `icon` branch's button, and in the `bigs` tool button, add `disabled={!!why(p)}` and make the title `title={why(p) ?? (st === 'mixed' ? `${p.label}: various` : p.label)}`.

(e) Placeholder. In the `text`/`note` branch's `<input class="txt" ...>`, replace `value={sv.various ? '' : String(sv.value ?? '')} placeholder={sv.various ? 'VARIOUS' : p.label}` with `value={textOf(p)} placeholder={hintOf(p)} class:linked={follows(p)}`; where piece 2's refusal handler puts the stored words back (`box.value = sv.various ? '' : String(sv.value ?? '')`), use `box.value = textOf(p)`.

(f) Three choices show their words. In the segmented branch, the button text is `{label[0]}` as of `7cc346f`; piece 2 shows the words for two choices. Make it show the words for up to three choices and the first letter otherwise:

```svelte
                {@const opts = p.options?.(subjects) ?? []}
                {#each opts as [v, label] (v)}
                  {@const on = !sv.various && sv.value === v}
                  <button class:pressed={on} aria-label={label} aria-pressed={on} title={label} onclick={() => write(p, v)}>{opts.length <= 3 ? label : label[0]}</button>
                {/each}
```

(keep piece 2's VARIOUS marking of the segmented group if it added one).

(g) All fields…. After the closing `</div>` of `<div class="grid" ...>` (inside `{#if noteChoices.length || cells.length}`), add:

```svelte
    {#if moreList.length}<button class="small morebtn" aria-expanded={!!moreAt} onclick={openMore}>All fields…</button>{/if}
```

and before `{#if message}` add:

```svelte
  {#if moreAt}
    <!-- fixed, so the ribbon's clipping never cuts it; it closes on Escape, a click outside, or Close -->
    <div class="more" role="dialog" aria-label={`${part}: all fields`} style:left="{moreAt.x}px" style:top="{moreAt.y}px">
      {#each moreList as p (p.id)}
        {@const off = why(p)}
        <fieldset class="dis" disabled={!!off} title={off ?? undefined}>
          <label class="num"><span>{p.label}</span><input class="txt" type="text" maxlength="200" value={textOf(p)} placeholder={hintOf(p)} class:linked={follows(p)} aria-label={p.label}
            onchange={(e) => {
              const box = e.currentTarget;
              if (!write(p, box.value)) box.value = textOf(p);
            }}
            onkeydown={(e) => e.key === 'Enter' && e.currentTarget.blur()} /></label>
        </fieldset>
      {/each}
      <button class="small" onclick={() => (moreAt = null)}>Close</button>
    </div>
  {/if}
<svelte:window onpointerdown={(e) => moreAt && !(e.target as Element | null)?.closest?.('.more, .morebtn') && (moreAt = null)} onkeydown={(e) => moreAt && e.key === 'Escape' && (moreAt = null)} />
```

(`more` is used only by text settings, the title block's fields; a later non-text `more` setting would need its branch here.) If piece 2 left `write` returning nothing, make it return `r === 'ok'` as piece 2's Task 6 Step 4 shows.

(h) Styles. Add:

```css
  .dis { display: contents; border: 0; margin: 0; padding: 0; min-width: 0; }
  fieldset.dis:disabled :is(input, select, button, label, span) { opacity: 0.5; cursor: not-allowed; }
  button:disabled { opacity: 0.45; cursor: not-allowed; }
  input.linked::placeholder { color: var(--accent); }
  .more { position: fixed; z-index: 60; display: grid; grid-template-columns: repeat(2, auto); gap: 6px 14px; align-items: center; padding: 10px; background: var(--panel); border: 1px solid var(--line); border-radius: var(--radius); box-shadow: 0 6px 24px rgba(0, 0, 0, 0.35); font-size: 12px; }
```

- [ ] **Step 2: CommonProps (phone).** Re-read `apps/web/src/components/CommonProps.svelte`.

(a) Imports: add `Lock` to the `@lucide/svelte` import and `disabledWhy` to the `../lib/properties` import; in `ICONS` add `lock: Lock`.

(b) Replace `p.options?.()` with `p.options?.(subjects)`.

(c) Grey a setting, and say why (a phone has no hover). Replace

```svelte
            {#each g.props as p (p.id)}
              {@const sv = sharedValue(subjects, p)}
```

with

```svelte
            {#each g.props as p (p.id)}
              {@const sv = sharedValue(subjects, p)}
              {@const off = disabledWhy(subjects, p)}
              <fieldset class="dis" disabled={!!off} title={off ?? undefined}>
```

and replace (the end of that chain, the LengthField fallback)

```svelte
              {/if}
            {/each}
```

with

```svelte
              {/if}
              {#if off}<small class="why">{off}</small>{/if}
              </fieldset>
            {/each}
```

(d) Placeholder. In the `text` branch's input, `placeholder={sv.various ? 'VARIOUS' : (p.placeholder?.(subjects) || p.label)}` and `class:linked={!sv.various && !sv.value && !!p.placeholder?.(subjects)}`. The phone lists `more` settings with the rest: nothing to do.

(e) The new kinds' histories. In `scopes`, replace

```ts
    const names: Record<string, string> = { stations: 'the survey', map: 'the map', profile: 'the profile', section: 'the cross section', scans: 'the scans', cavers: 'the Cavers list', photos: 'Photos', notes: 'Notes' };
```

with the same object plus `sheets: 'the sheets', settings: 'settings'`, and in `own` add `viewframe: 'sheets', sectiongrid: 'sheets', sheet: 'sheets', halo: 'settings'` (keep what piece 3 added).

(f) Styles. Add:

```css
  .dis { display: contents; border: 0; margin: 0; padding: 0; min-width: 0; }
  fieldset.dis:disabled :is(input, select, button, label, textarea) { opacity: 0.5; }
  .why { flex-basis: 100%; color: var(--muted); font-size: 11px; }
  input.linked::placeholder { color: var(--accent); }
```

- [ ] **Step 3: Run the checks.**

```bash
cd apps/web && npx svelte-check && npm run test:properties
```

Then `npm run dev`, open Pitfall Cave, pick a station, a wall and a clip: the tab looks as before (nothing uses the new fields yet).

- [ ] **Step 4: Commit**

```bash
git add apps/web/src/components/RegistryGroup.svelte apps/web/src/components/CommonProps.svelte
git commit -m "feat(web): the ribbon and phone strip draw greyed settings, All fields, linked placeholders and Lock

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>"
```

---

### Task 8: Viewframes, grids and sheets as subjects: facts, titles and actions

**Goal:** The engine-free shapes and helpers of the new kinds exist (`lib/sheet-props.ts`: `FrameData`, `GridData`, `SheetData`, `TITLE_FIELDS` checked against the Rust list, `FAMILIES`, `familyState`, `withFamily`, `scaleKey`, `ratioText`, `gridName`, `splitFrame`), the registry's subject types know them, and the picked-things tab can title them and run their actions (Focus inside, Delete, Pick stations, Regenerate, Delete grid, Add viewframe, Delete sheet, Undo/Redo in Sheets or Settings, Done). Nothing is picked as these kinds yet: the next tasks turn each on.

**Files:**
- Create: `apps/web/src/lib/sheet-props.ts`
- Modify: `apps/web/src/lib/property-defs.ts` (subject types; `AnySubject`)
- Modify: `apps/web/src/lib/ribbon-groups.ts` (`PickFacts`, `ActionId`, `tabTitle`, `whatName`, `actionsFor`)
- Modify: `apps/web/src/lib/pick-facts.ts`
- Modify: `apps/web/src/lib/viewframe.svelte.ts` (`addViewframe` moved here)
- Modify: `apps/web/src/panels/SheetPanel.svelte` (Add viewframe calls it)
- Modify: `apps/web/src/components/PickActions.svelte`, `PickWhat.svelte` (counts)
- Modify: `apps/web/tests/ribbon-groups.check.ts`, `apps/web/tests/properties.check.ts`

**Acceptance Criteria:**
- [ ] `npm run test:ribbongroups` passes with the new titles and actions.
- [ ] `npm run test:properties` passes with the helper cases and `TITLE_FIELDS` matching `cave_sheet::title::FIELDS` (ids and linked) without the Sheet line.
- [ ] `npx svelte-check` 0 errors; Add viewframe on the Sheet panel's bar still adds a frame (dev build, Pitfall Cave).

**Verify:** `cd apps/web && npm run test:ribbongroups && npm run test:properties && npx svelte-check` → `ribbon groups: ok`; `properties ok`; 0 errors.

**Steps:**

- [ ] **Step 1: Write the failing tests.** Re-read `apps/web/tests/ribbon-groups.check.ts`. Add `frames: 0, cells: 0, grids: 0, sheets: 0, halo: 0` to the `none` facts object, and append before the final `if (bad)`:

```ts
// spec 2026-12-14-sheets-frames-registry: viewframes, section cells, grids, sheets and the halo
ok(tabTitle({ ...none, frames: 1 }) === 'Viewframe', 'one frame: Viewframe');
ok(tabTitle({ ...none, frames: 2 }) === 'Viewframes (2)' && tabTitle({ ...none, frames: 1, cells: 1 }) === 'Viewframes (2)', 'several frames: Viewframes (n)');
ok(tabTitle({ ...none, cells: 1 }) === 'Section cell', 'one cell: Section cell');
ok(tabTitle({ ...none, grids: 1 }) === 'Section grid' && tabTitle({ ...none, grids: 2 }) === 'Section grids (2)', 'grids');
ok(tabTitle({ ...none, sheets: 1 }) === 'Sheet' && tabTitle({ ...none, sheets: 3 }) === 'Sheets (3)', 'sheets');
ok(tabTitle({ ...none, halo: 1 }) === 'Rock halo' && whatName({ ...none, halo: 1 }) === 'Rock halo', 'the halo');
ok(whatName({ ...none, cells: 1 }) === 'Section cell' && whatName({ ...none, frames: 2 }) === 'Selection', 'What names one, Selection for several');
ok(ids({ ...none, frames: 1 }) === 'focus-inside,delete-frames,undo-sheets,done', 'one frame: Focus inside, Delete, Undo, Done');
ok(ids({ ...none, frames: 2 }) === 'delete-frames,undo-sheets,done', 'two frames: no Focus inside');
ok(ids({ ...none, cells: 1 }) === 'delete-frames,undo-sheets,done', 'a cell: no Focus inside');
ok(ids({ ...none, grids: 1 }) === 'pick-stations,regenerate,delete-grid,undo-sheets,done', 'one grid');
ok(ids({ ...none, grids: 2 }) === 'regenerate,delete-grid,undo-sheets,done', 'Pick stations needs one grid');
ok(ids({ ...none, sheets: 1 }) === 'add-viewframe,delete-sheet,undo-sheets,done', 'one sheet');
ok(ids({ ...none, sheets: 2 }) === 'delete-sheet,undo-sheets,done', 'two sheets: no Add viewframe');
ok(ids({ ...none, halo: 1 }) === 'undo-settings,done', 'the halo: Undo in Settings, Done');
```

Re-read `apps/web/tests/properties.check.ts` and append before its final `if (bad)`:

```ts
// spec 2026-12-14-sheets-frames-registry: the sheet helpers, and the title fields as the Rust list has them
import { readFileSync } from 'node:fs';
import { FAMILIES, TITLE_FIELDS, familyState, gridName, ratioText, scaleKey, splitFrame, withFamily } from '../src/lib/sheet-props.ts';
const p4rust = readFileSync(new URL('../../../crates/cave-sheet/src/title.rs', import.meta.url), 'utf8');
const p4list = p4rust.slice(p4rust.indexOf('pub const FIELDS'), p4rust.indexOf('];', p4rust.indexOf('pub const FIELDS')));
const p4fields = [...p4list.matchAll(/id: "(\w+)",[\s\S]*?linked: (true|false)/g)].map((m) => `${m[1]}:${m[2]}`).filter((x) => !x.startsWith('sheetNumber:'));
ok(p4fields.join() === TITLE_FIELDS.map((f) => `${f.id}:${f.linked}`).join(), `the title fields follow cave_sheet::title::FIELDS (got ${p4fields.join()})`);
ok(TITLE_FIELDS.filter((f) => f.ribbon).map((f) => f.id).join() === 'caveName,location,surveyedBy,date', 'four title fields on the ribbon');
ok(FAMILIES.length === 8 && FAMILIES.map((f) => f.face).join() === 'Walls,Centre,Lines,Passage,Geology,Notes,Symbols,Other', 'eight Shows buttons, in order');
ok(familyState([], ['wall', 'ledge']) === true && familyState(['wall', 'ledge', 'x'], ['wall', 'ledge']) === false && familyState(['wall'], ['wall', 'ledge']) === MIXED, 'a family is shown, hidden, or some of each');
ok(familyState(['x'], []) === true, 'a family with no kinds reads shown');
ok(withFamily(['x', 'wall'], ['wall', 'ledge'], true).join() === 'x' && withFamily(['x'], ['wall', 'ledge'], false).join() === 'x,wall,ledge', 'showing or hiding a family leaves other kinds alone');
ok(scaleKey(20) === '20' && scaleKey(20.0000000001) === '20' && ratioText(20) === '1:240' && ratioText(1000 / 12) === '1:1000', 'scales as keys and as 1:N');
ok(gridName('sections-3') === 'Section grid 3' && gridName('odd') === 'Section grid odd', 'a grid is named by its number');
ok(splitFrame('sheet-1|frame-2|x').join() === 'sheet-1,frame-2|x', 'a frame pick id is its sheet, then the frame');
```

(`MIXED` is imported by piece 2's block; if not, add it to that import.)

Run both checks → they fail (`sheet-props.ts` missing; new facts unknown).

- [ ] **Step 2: The shapes and helpers.** Create `apps/web/src/lib/sheet-props.ts`:

```ts
// The settings of viewframes, section grids and stored sheets as registry properties (spec
// 2026-12-14-sheets-frames-registry). This file holds what a subject of each kind carries and the helpers the
// properties share; the properties themselves are added beside them (frameProps, gridProps, sheetProps, titleProps).
// Engine-free (the engine comes in as small IO interfaces), so the rules are checked in Node.
import { MIXED, type Value } from './properties.ts';
import type { SectionGridParams, TitleValue } from './engine';

/** A picked viewframe: which sheet it is on, that sheet's name and grid (a section cell's), and the frame as stored. */
export interface FrameData {
  sheet: string;
  sheetName: string;
  /** The section grid that made the sheet, or ''. */
  group: string;
  frame: { id: string; feet_per_inch: number; twist: number; locked: boolean; hidden: string[]; label: string; shows: string };
}
/** A title block's typed words and what each field prints now (typed or the notebook's). */
export interface TitleData {
  values: Record<string, TitleValue>;
  shown: Record<string, string>;
}
/** A picked section grid: its kept settings and how many sheets and cells it has. */
export interface GridData extends TitleData {
  group: string;
  params: SectionGridParams;
  sheets: number;
  cells: number;
}
/** A picked stored sheet. */
export interface SheetData extends TitleData {
  id: string;
  name: string;
  paper: string;
  turned: boolean;
  band: boolean;
}

/** The title block fields a person types (`cave_sheet::title::FIELDS` without the Sheet line, which is the sheet's
 * name), in print order. `linked` ones follow the notebook until typed over; `ribbon` ones show in the ribbon, the
 * rest under the group's All fields…. Checked against the Rust list by tests/properties.check.ts. */
export const TITLE_FIELDS = [
  { id: 'caveName', label: 'Cave name', linked: true, ribbon: true },
  { id: 'location', label: 'Location', linked: false, ribbon: true },
  { id: 'surveyedBy', label: 'Surveyed by', linked: true, ribbon: true },
  { id: 'cartographyBy', label: 'Cartography by', linked: false, ribbon: false },
  { id: 'date', label: 'Date', linked: true, ribbon: true },
  { id: 'surveyMethod', label: 'Survey method', linked: false, ribbon: false },
  { id: 'length', label: 'Surveyed length', linked: true, ribbon: false },
  { id: 'depth', label: 'Vertical extent', linked: true, ribbon: false },
  { id: 'personnel', label: 'Personnel', linked: false, ribbon: false },
  { id: 'surveyCode', label: 'Survey grade', linked: true, ribbon: false },
  { id: 'copyright', label: 'Copyright', linked: false, ribbon: false },
  { id: 'legendNote', label: 'Legend note', linked: false, ribbon: false },
] as const;

/** The eight Shows buttons of a viewframe (decision 15): the walls, the centreline, one per Draw-tab family (keys
 * are `cave_style::TOOL_GROUPS` names), every symbol, and everything else. Which kinds each holds is asked at write
 * time, so the list follows the cave. */
export const FAMILIES = [
  { key: 'walls', label: 'Walls', face: 'Walls' },
  { key: 'centreline', label: 'Centreline', face: 'Centre' },
  { key: 'Linework', label: 'Linework', face: 'Lines' },
  { key: 'Passage lines', label: 'Passage lines', face: 'Passage' },
  { key: 'Geology and relief', label: 'Geology and relief', face: 'Geology' },
  { key: 'Annotation', label: 'Annotation', face: 'Notes' },
  { key: 'symbols', label: 'Symbols', face: 'Symbols' },
  { key: 'other', label: 'Other', face: 'Other' },
] as const;

/** A family's state in one frame: shown (none of its kinds hidden), hidden (all), or some of each (`MIXED`). */
export function familyState(hidden: string[], kinds: readonly string[]): Value {
  if (!kinds.length) return true;
  const n = kinds.filter((k) => hidden.includes(k)).length;
  return n === 0 ? true : n === kinds.length ? false : MIXED;
}

/** A frame's hidden kinds with a family shown or hidden; other kinds are left as they are. */
export function withFamily(hidden: string[], kinds: readonly string[], show: boolean): string[] {
  const rest = hidden.filter((k) => !kinds.includes(k));
  return show ? rest : [...rest, ...kinds];
}

/** A scale (feet per inch) as a choice's value: the same scale always gives the same key. */
export const scaleKey = (feetPerInch: number): string => String(Math.round(feetPerInch * 1e6) / 1e6);

/** A scale as people read it on paper: `1:N`. */
export const ratioText = (feetPerInch: number): string => `1:${Math.round(feetPerInch * 12)}`;

/** What a section grid is called: `sections-3` → `Section grid 3`. */
export const gridName = (group: string): string => `Section grid ${group.replace(/^sections-/, '')}`;

/** A viewframe's pick id (`<sheet id>|<frame id>`) as its sheet and frame. */
export function splitFrame(id: string): [string, string] {
  const i = id.indexOf('|');
  return [id.slice(0, i), id.slice(i + 1)];
}
```

- [ ] **Step 3: Subject types.** Re-read `apps/web/src/lib/property-defs.ts`. Add `import type { FrameData, GridData, SheetData } from './sheet-props';` and, after `CaverSubject` (and piece 3's subject types):

```ts
/** A viewframe on a stored sheet, picked in the Sheet panel (id `<sheet>|<frame>`). */
export type FrameSubject = Subject<FrameData> & { type: 'viewframe' };
/** A section grid (id: its group). */
export type GridSubject = Subject<GridData> & { type: 'sectiongrid' };
/** A stored sheet of your own (id: the sheet's). */
export type SheetSubject = Subject<SheetData> & { type: 'sheet' };
```

and add `| FrameSubject | GridSubject | SheetSubject` to `AnySubject`.

- [ ] **Step 4: Facts, titles and actions.** Re-read `apps/web/src/lib/ribbon-groups.ts`. In `PickFacts` add:

```ts
  /** Map viewframes and section cells (a cell is a frame that shows a cross section). */
  frames: number;
  cells: number;
  /** Section grids, stored sheets, the rock halo. */
  grids: number;
  sheets: number;
  halo: number;
```

Add to `ActionId`: `| 'focus-inside' | 'delete-frames' | 'pick-stations' | 'regenerate' | 'delete-grid' | 'add-viewframe' | 'delete-sheet' | 'undo-sheets' | 'undo-settings'`. In `total`, add `+ f.frames + f.cells + f.grids + f.sheets + f.halo`. After `mediaName` add:

```ts
/** The name of one picked viewframe, cell, grid, sheet or the halo, or ''. */
const paperName = (f: PickFacts): string => (f.frames ? 'Viewframe' : f.cells ? 'Section cell' : f.grids ? 'Section grid' : f.sheets ? 'Sheet' : f.halo ? 'Rock halo' : '');
```

In `tabTitle`, after `if (mediaName(f)) return mediaName(f);` add `if (paperName(f)) return paperName(f);`, and before the final `return \`Selection (${n})\`;` add:

```ts
  if (n > 1 && f.frames + f.cells === n) return `Viewframes (${n})`;
  if (n > 1 && f.grids === n) return `Section grids (${n})`;
  if (n > 1 && f.sheets === n) return `Sheets (${n})`;
```

In `whatName`, replace `return f.drawn[0]?.label ?? (mediaName(f) || 'Selection');` with `return f.drawn[0]?.label ?? (mediaName(f) || paperName(f) || 'Selection');`. In `actionsFor`, before `out.push('done');` add:

```ts
  // spec 2026-12-14-sheets-frames-registry decisions 17 and 23
  const paper = f.frames + f.cells;
  if (one && f.frames === 1) out.push('focus-inside');
  if (paper > 0 && paper === total(f)) out.push('delete-frames');
  if (one && f.grids === 1) out.push('pick-stations');
  if (f.grids > 0 && f.grids === total(f)) out.push('regenerate', 'delete-grid');
  if (one && f.sheets === 1) out.push('add-viewframe');
  if (f.sheets > 0 && f.sheets === total(f)) out.push('delete-sheet');
  if (paper + f.grids + f.sheets > 0) out.push('undo-sheets');
  if (f.halo) out.push('undo-settings');
```

Update the file's header comment: "every picked station, leg, splay, drawn object, photo, clip, voice note, viewframe, section grid, sheet and the rock halo".

- [ ] **Step 5: Fill the facts.** Re-read `apps/web/src/lib/pick-facts.ts`. Add `import type { FrameData } from './sheet-props';`, add `frames: 0, cells: 0, grids: 0, sheets: 0, halo: 0` to the initial `f`, and before `else f.others += 1;` add:

```ts
    else if (s.type === 'viewframe') {
      if ((s.data as FrameData).frame.shows.startsWith('section:')) f.cells += 1;
      else f.frames += 1;
    } else if (s.type === 'sectiongrid') f.grids += 1;
    else if (s.type === 'sheet') f.sheets += 1;
    else if (s.type === 'halo') f.halo += 1;
```

(`'halo'` is a `SubjectType` since Task 5; `HaloSubject` joins `AnySubject` in Task 9. If svelte-check flags the comparison as non-overlapping until then, compare `(s.type as string) === 'halo'`.)

- [ ] **Step 6: Add viewframe moves into the library.** Re-read `apps/web/src/lib/viewframe.svelte.ts`. Add `import { currentSheet } from './sheet-export';` and append:

```ts
/** Adds a viewframe to a stored sheet: a window in its free space beside the title block, aimed at the station
 * nearest the first frame's middle at twice its detail. One undo step in Sheets. Returns the new frame's id, or
 * `error: ...`. */
export function addViewframe(sheetId: string): string {
  const def = engine.sheetsList().find((d) => d.id === sheetId);
  const r = engine.sheetRender(sheetId);
  if (!def || !r) return 'error: no such sheet';
  const base = def.frames[0];
  const id = `frame-${def.frames.length + 1}-${Math.random().toString(36).slice(2, 7)}`;
  const { scene } = currentSheet();
  const from = base ? base.center : [0, 0];
  let aim: [number, number] = [from[0], from[1]];
  let best = Infinity;
  for (const st of scene.stations) {
    const d = (st.at[0] - from[0]) ** 2 + (st.at[1] - from[1]) ** 2;
    if (d < best) {
      best = d;
      aim = [st.at[0], st.at[1]];
    }
  }
  def.frames.push({ id, rect: [r.w * 0.55, r.h * 0.14, r.w * 0.96, r.h * 0.56], center: aim, feet_per_inch: base ? base.feet_per_inch / 2 : 25, twist: 0, locked: false, hidden: [], clip: [], shows: '', label: `Detail ${def.frames.length}` });
  const res = engine.sheetPut(def);
  if (res !== 'ok') return res;
  changed();
  return id;
}
```

Re-read `apps/web/src/panels/SheetPanel.svelte`. Replace the whole `function addViewframe() { ... }` (from `/** Adds a viewframe to the shown sheet:` to its closing brace before `loadEngine().then(...)`) with:

```ts
  /** Adds a viewframe to the shown sheet (lib/viewframe.svelte.ts) and picks it. */
  function addFrameHere() {
    if (!chosen) return;
    const id = addViewframe(chosen);
    if (id.startsWith('error')) return engine.log('warn', 'sheet', id);
    readStored();
    pickFrame(chosen, id);
    paint();
  }
```

change the import to `import { vf, pickFrame, addViewframe } from '../lib/viewframe.svelte';` and the bar button's `onclick={addViewframe}` to `onclick={addFrameHere}`.

- [ ] **Step 7: The actions.** Re-read `apps/web/src/components/PickActions.svelte`. Add icons `Maximize2, Trash2, ListChecks, SquarePlus` to the `@lucide/svelte` import, and:

```ts
  import { addViewframe, pickFrame, vf } from '../lib/viewframe.svelte';
  import { doneGrid, grid, gridParams, shownStations } from '../lib/section-grid.svelte';
  import { splitFrame } from '../lib/sheet-props';
```

After `const voiceId = ...` add:

```ts
  const frameIds = $derived(subjects.filter((s) => s.type === 'viewframe').map((s) => s.id));
  const gridIds = $derived(subjects.filter((s) => s.type === 'sectiongrid').map((s) => s.id));
  const sheetIds = $derived(subjects.filter((s) => s.type === 'sheet').map((s) => s.id));
  /** The picked frames by sheet. */
  const framesBySheet = $derived.by(() => {
    const m = new Map<string, string[]>();
    for (const id of frameIds) {
      const [sheet, frame] = splitFrame(id);
      m.set(sheet, [...(m.get(sheet) ?? []), frame]);
    }
    return m;
  });
  /** Delete never takes a sheet's last frame (decision 17). */
  const canDelete = $derived.by(() => {
    void cave.version;
    if (!acts.has('delete-frames')) return false;
    const all = engine.sheetsList();
    return [...framesBySheet].every(([sheet, ids]) => (all.find((d) => d.id === sheet)?.frames.length ?? 0) > ids.length);
  });
  /** Runs `each` over ids as one undo step; `ok` or the last error. */
  const allOf = (list: string[], each: (id: string) => string): string =>
    engine.editGroup(() => list.map(each).reduce((r, x) => (x === 'ok' ? r : x), 'ok'));
  function deleteFrames() {
    run(engine.editGroup(() => [...framesBySheet].map(([sheet, ids]) => engine.sheetRemoveFrames(sheet, ids)).reduce((r, x) => (x === 'ok' ? r : x), 'ok')));
    pickFrame('', '');
  }
  /** Pick stations: the grid's checklist and map clicks (its mode becomes Picked, starting from the stations shown). */
  function pickStations() {
    const g = gridIds[0];
    if (grid.picking) {
      grid.picking = false;
      return;
    }
    const p = gridParams(g);
    if (p && p.mode !== 'pick') {
      const r = engine.sheetGridSet(g, { mode: 'pick', stations: shownStations(g) });
      if (typeof r === 'string') return run(r);
    }
    grid.group = g;
    grid.picking = true;
    showPanel('sheet');
    changed();
  }
  function regenerate() {
    let kept = 0;
    const r = allOf(gridIds, (g) => {
      const out = engine.sheetGridSet(g, {});
      if (typeof out === 'string') return out;
      kept += out.kept.length;
      return 'ok';
    });
    run(r);
    if (r === 'ok' && kept) message = `${kept} sheet${kept === 1 ? '' : 's'} changed by hand kept as they are`;
  }
  function deleteGrids() {
    run(allOf(gridIds, (g) => engine.sheetRemoveGroup(g)));
    doneGrid();
    clearPick();
  }
  function addFrame() {
    const id = addViewframe(sheetIds[0]);
    if (id.startsWith('error')) return run(id);
    pickFrame(sheetIds[0], id);
    showPanel('sheet');
  }
  function deleteSheets() {
    run(allOf(sheetIds, (id) => engine.sheetRemove(id)));
    clearPick();
  }
```

In the markup, after the `{#if acts.has('transcribe') ...}{/if}` block, add:

```svelte
  {#if acts.has('focus-inside')}
    <button class="tool" aria-pressed={vf.inside} title="Work inside the frame: drag pans its map, the wheel zooms it (or double-click inside the frame). Esc to come back out" onclick={() => (showPanel('sheet'), (vf.inside = !vf.inside))}><Maximize2 size={22} strokeWidth={1.6} /><span>{vf.inside ? 'Inside' : 'Focus inside'}</span></button>
  {/if}
  {#if acts.has('delete-frames')}
    <button class="tool" disabled={!canDelete} title={canDelete ? 'Delete the picked viewframes' : 'A sheet keeps at least one viewframe'} onclick={deleteFrames}><Trash2 size={22} strokeWidth={1.6} /><span>Delete</span></button>
  {/if}
  {#if acts.has('pick-stations')}
    <button class="tool" aria-pressed={grid.picking} title="Tick stations in the Sheet panel, or click them on the map" onclick={pickStations}><ListChecks size={22} strokeWidth={1.6} /><span>Pick stations</span></button>
  {/if}
  {#if acts.has('regenerate')}
    <button class="tool" title="Lay the grid out again (sheets you changed by hand are kept)" onclick={regenerate}><RefreshCw size={22} strokeWidth={1.6} /><span>Regenerate</span></button>
  {/if}
  {#if acts.has('delete-grid')}
    <button class="tool" title="Delete the grid: its sheets and its settings (one undo step)" onclick={deleteGrids}><Trash2 size={22} strokeWidth={1.6} /><span>Delete grid</span></button>
  {/if}
  {#if acts.has('add-viewframe')}
    <button class="tool" title="Add a viewframe: a window onto the map at twice the detail" onclick={addFrame}><SquarePlus size={22} strokeWidth={1.6} /><span>Add viewframe</span></button>
  {/if}
  {#if acts.has('delete-sheet')}
    <button class="tool" title="Delete the picked sheets (one undo step)" onclick={deleteSheets}><Trash2 size={22} strokeWidth={1.6} /><span>Delete sheet</span></button>
  {/if}
  {#if acts.has('undo-sheets')}<div class="undo"><PanelUndo scope="sheets" label="sheet edits" /></div>{/if}
  {#if acts.has('undo-settings')}<div class="undo"><PanelUndo scope="settings" label="settings" /></div>{/if}
```

`.tool[aria-pressed='true']` gets the pressed look: add `.tool[aria-pressed='true'] { background: var(--accent-bg); outline: 1px solid var(--accent); }` to the styles. (`changed`, `clearPick` and `showPanel` are imported already; add any that are not.)

- [ ] **Step 8: Counts in What.** Re-read `apps/web/src/components/PickWhat.svelte`. Add `viewframe: 0, sectiongrid: 0, sheet: 0` to the `n` counts, count those three types by their own name (extend the `s.type === ...` list), and add to `what`: `counts.viewframe && plural(counts.viewframe, 'viewframe'), counts.sectiongrid && plural(counts.sectiongrid, 'section grid'), counts.sheet && plural(counts.sheet, 'sheet')`.

- [ ] **Step 9: Run the checks.**

```bash
cd apps/web && npm run test:ribbongroups && npm run test:properties && npx svelte-check
```

Then `npm run dev`, Pitfall Cave, Sheet panel: New sheet, Add viewframe → a Detail frame appears and is picked (its old tab still shows; it moves to the registry in Task 10).

- [ ] **Step 10: Commit**

```bash
git add apps/web/src/lib/sheet-props.ts apps/web/src/lib/property-defs.ts apps/web/src/lib/ribbon-groups.ts apps/web/src/lib/pick-facts.ts apps/web/src/lib/viewframe.svelte.ts apps/web/src/panels/SheetPanel.svelte apps/web/src/components/PickActions.svelte apps/web/src/components/PickWhat.svelte apps/web/tests/ribbon-groups.check.ts apps/web/tests/properties.check.ts
git commit -m "feat(web): viewframes, grids, sheets and the halo as registry subjects: titles and actions

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>"
```

---

### Task 9: The rock halo on the registry, kept in the cave

**Goal:** View › Rock halo › Settings picks the halo and the standard tab shows Halo (Show, Distance in the View tab's unit, Fade in words, Distance and Fade greyed while off) and Actions (Undo/Redo in Settings, Done); every view, the View tab's Rock halo button and the `view.halo` function read and write the cave; the first open of an editable cave with no halo copies this device's old values in once, on no undo history; `HaloTab` retires.

**Files:**
- Create: `apps/web/src/lib/halo-props.ts`
- Modify: `apps/web/src/lib/property-defs.ts` (`HaloSubject`; `PROPERTIES`; `loadSubjects`)
- Modify: `apps/web/src/lib/cave.svelte.ts` (`haloNow`, `haloOn`, `haloReach`, `haloFade`; the copy-in)
- Modify: `apps/web/src/components/Viewport3D.svelte`, `apps/web/src/panels/ProfilePanel.svelte`, `apps/web/src/panels/SectionPanel.svelte`
- Modify: `apps/web/src/components/Ribbon.svelte` (View tab; `BY_REGISTRY`; `loadSubjects` call)
- Modify: `apps/web/src/lib/run-function.ts` (`view.halo`)
- Modify: `apps/web/src/components/PickWhat.svelte`, `apps/web/src/components/PhoneObjectSettings.svelte`
- Modify: `apps/web/src/lib/inspectors.ts`; Delete: `apps/web/src/components/HaloTab.svelte`
- Modify: `apps/web/tests/properties.check.ts`

**Acceptance Criteria:**
- [ ] `npm run test:properties` passes with the halo cases (three settings; Distance formats in feet and metres; Fade's words; greyed while off; the copy-in only for a device off the defaults).
- [ ] `grep -rn "option('halo'\|'haloReach'\|'haloFade'\|HaloTab" apps/web/src` finds nothing; `npx svelte-check` 0 errors.
- [ ] In the dev build: the halo's tab is drawn from the registry; changing Distance redraws the Map, Profile and Cross Section; the tab's Undo takes it back.

**Verify:** `cd apps/web && npm run test:properties && npm run test:ribbongroups && npx svelte-check && ! grep -rn "option('halo'\|'haloReach'\|'haloFade'\|HaloTab" src` → pass; 0 errors; grep prints nothing.

**Steps:**

- [ ] **Step 1: Write the failing tests.** Append to `apps/web/tests/properties.check.ts` before the final `if (bad)`:

```ts
// The rock halo kept in the cave (lib/halo-props.ts)
import { HALO_DEFAULT, deviceHalo, fadeWords, haloProps } from '../src/lib/halo-props.ts';
const hCalls: string[] = [];
const hio = { setHalo: (f: 'show' | 'reach' | 'fade', v: number) => (hCalls.push(`${f}=${v}`), 'ok') };
const [hShow, hReach, hFade] = haloProps<Subject>(hio, (m) => `${Math.round(m / 0.3048)} ft`);
const [, hReachM] = haloProps<Subject>(hio, (m) => `${m} m`);
const haloS = (o: Partial<typeof HALO_DEFAULT> = {}): Subject => ({ type: 'halo', id: 'halo', data: { ...HALO_DEFAULT, ...o } });
ok(commonProps([haloS()], [hShow, hReach, hFade]).length === 3 && !hShow.applies({ type: 'station', id: 'a', data: {} }), 'the halo has Show, Distance and Fade; nothing else does');
ok(hReach.format!(6) === '20 ft' && hReachM.format!(6) === '6 m', 'Distance reads in the View tab unit, feet or metres');
ok(fadeWords(0.2) === 'holds, then drops' && fadeWords(0.5) === 'even' && fadeWords(0.9) === 'quick, long tail' && hFade.format === fadeWords, 'Fade reads in words');
ok(disabledWhy([haloS({ show: false })], hReach) !== null && disabledWhy([haloS()], hReach) === null, 'Distance and Fade are greyed while the halo is off');
hCalls.length = 0;
writeAll([haloS()], hReach, 12);
writeAll([haloS()], hShow, false);
ok(hCalls.join() === 'reach=12,show=0', `each setting is one write (got ${hCalls.join()})`);
ok(deviceHalo({}) === null && deviceHalo({ halo: true, haloReach: 6, haloFade: 0.5 }) === null, 'a device on the defaults has nothing to copy in');
ok(JSON.stringify(deviceHalo({ haloReach: 15 })) === JSON.stringify({ show: true, reach: 15, fade: 0.5 }), 'a changed distance is copied in with the rest');
ok(JSON.stringify(deviceHalo({ halo: false, haloFade: 'x' })) === JSON.stringify({ show: false, reach: 6, fade: 0.5 }), 'an unreadable value reads as the default');
```

Run: `npm run test:properties` → fails (module missing).

- [ ] **Step 2: The engine-free props.** Create `apps/web/src/lib/halo-props.ts`:

```ts
// The rock halo as registry properties (spec 2026-12-14-sheets-frames-registry decisions 25 and 26): Show, Distance
// and Fade, kept in the cave so everyone sees the same halo, and the one-time copy-in of what this device kept
// before. Engine-free (the engine comes in as `HaloIO`).
import type { Prop, Subject } from './properties';

/** The halo as the cave keeps it. */
export interface HaloData {
  show: boolean;
  /** Metres. */
  reach: number;
  fade: number;
}
/** The engine call the halo writes through (lib/engine.ts). */
export interface HaloIO {
  setHalo(field: 'show' | 'reach' | 'fade', value: number): string;
}
/** The halo a cave has until one is set (`cave_draw::HALO_DEFAULT`). */
export const HALO_DEFAULT: HaloData = { show: true, reach: 6, fade: 0.5 };

/** How a fade reads. */
export const fadeWords = (v: number): string => (v < 0.35 ? 'holds, then drops' : v > 0.65 ? 'quick, long tail' : 'even');

/** Show, Distance, Fade. `length` writes metres in the View tab's unit. */
export function haloProps<S extends Subject>(io: HaloIO, length: (m: number) => string): Prop<S>[] {
  const hd = (s: S) => s.data as HaloData;
  const isHalo = (s: S) => s.type === 'halo';
  const off = (s: S) => (hd(s).show ? null : 'The halo is off: Show it to change this');
  return [
    { id: 'halo.show', label: 'Show', group: 'Halo', control: 'toggle', applies: isHalo, read: (s) => hd(s).show, write: (_s, v) => io.setHalo('show', v ? 1 : 0) },
    { id: 'halo.reach', label: 'Distance', group: 'Halo', control: 'range', min: 1, max: 60, step: 1, format: length, applies: isHalo, disabled: off, read: (s) => hd(s).reach, write: (_s, v) => io.setHalo('reach', Number(v)) },
    { id: 'halo.fade', label: 'Fade', group: 'Halo', control: 'range', min: 0, max: 1, step: 0.05, format: fadeWords, applies: isHalo, disabled: off, read: (s) => hd(s).fade, write: (_s, v) => io.setHalo('fade', Number(v)) },
  ];
}

/** The halo this device kept before it moved into the cave (options `halo`, `haloReach`, `haloFade`), when it
 * differs from the defaults; null when there is nothing to copy in. An unreadable value reads as the default. */
export function deviceHalo(o: Record<string, unknown>): HaloData | null {
  const num = (v: unknown, d: number) => (typeof v === 'number' && Number.isFinite(v) ? v : d);
  const h: HaloData = { show: typeof o.halo === 'boolean' ? o.halo : HALO_DEFAULT.show, reach: num(o.haloReach, HALO_DEFAULT.reach), fade: num(o.haloFade, HALO_DEFAULT.fade) };
  return h.show === HALO_DEFAULT.show && h.reach === HALO_DEFAULT.reach && h.fade === HALO_DEFAULT.fade ? null : h;
}
```

- [ ] **Step 3: Read the halo from the cave, and copy the device's in once.** Re-read `apps/web/src/lib/cave.svelte.ts`. Add `import { untrack } from 'svelte';` and `import { HALO_DEFAULT, deviceHalo, type HaloData } from './halo-props';`. Replace

```ts
/** The rock halo's settings, shared by every view: how far it reaches (metres) and how it fades. */
export const haloReach = () => option('haloReach', 6);
export const haloFade = () => option('haloFade', 0.5);
```

with

```ts
/** The rock halo, kept in the cave (spec 2026-12-14-sheets-frames-registry decision 25): the same on every device.
 * Reactive: read again whenever the cave changes. */
export function haloNow(): HaloData {
  void cave.version;
  try {
    return engine.halo();
  } catch {
    return HALO_DEFAULT; // the engine is not loaded yet
  }
}
/** Whether the halo is drawn, how far it reaches (metres) and how it fades. */
export const haloOn = () => haloNow().show;
export const haloReach = () => haloNow().reach;
export const haloFade = () => haloNow().fade;

// Once per cave opened (decision 26): a cave with none of the halo's settings takes this device's old halo, when it
// differs from the defaults and the cave can be edited. It goes on no undo history; the device's own keys stay (other
// caves may still need them). A refused copy (a read-only cave) is tried again after the next change.
let haloCopiedFor = -1;
function copyDeviceHalo() {
  let serial: number;
  try {
    serial = engine.docSerial();
  } catch {
    return; // no engine yet
  }
  if (serial === haloCopiedFor) return;
  const mine = deviceHalo(cave.options);
  if (!mine) {
    haloCopiedFor = serial;
    return;
  }
  const r = engine.haloAdopt(mine);
  if (r.startsWith('error')) return;
  haloCopiedFor = serial;
  changed();
}
$effect.root(() => {
  $effect(() => {
    void cave.version;
    untrack(copyDeviceHalo);
  });
});
```

(`changed` is defined further down the same module: a function declaration, so it is in scope.)

- [ ] **Step 4: Views read the cave.** Re-read each file.
  - `apps/web/src/components/Viewport3D.svelte`: in its `lib/cave.svelte` import add `haloOn`; replace `const halo = option('halo', true);` with `const halo = haloOn();`.
  - `apps/web/src/panels/ProfilePanel.svelte` and `apps/web/src/panels/SectionPanel.svelte`: add `haloOn` to the import; replace `void option('halo', true);` with `void haloOn();` and `if (option('halo', true)) {` with `if (haloOn()) {`.

- [ ] **Step 5: The View tab and the function write the cave.** Re-read `apps/web/src/components/Ribbon.svelte`. Add `haloOn` (and `changed` if missing) to its `lib/cave.svelte` import. Replace

```ts
      { name: 'Rock halo', items: [{ label: 'Rock halo', icon: Mountain, run: () => setOption('halo', !option('halo', true)), pressed: () => option('halo', true) }, { label: 'Settings', icon: SlidersHorizontal, run: () => setPick('halo', 'halo'), pressed: () => cave.pick.kind === 'halo' }] },
```

with

```ts
      { name: 'Rock halo', items: [{ label: 'Rock halo', icon: Mountain, title: 'Rock halo: kept in the cave, so everyone sees the same (one undo step in Settings)', run: () => (engine.setHalo('show', haloOn() ? 0 : 1), changed()), pressed: () => haloOn() }, { label: 'Settings', icon: SlidersHorizontal, run: () => setPick('halo', 'halo'), pressed: () => cave.pick.kind === 'halo' }] },
```

In the same file, add `'halo'` to `BY_REGISTRY`, and in the `pickSubjects` `loadSubjects({...})` call add `halo: cave.picks.some((p) => p.kind === 'halo')`. Update the comment above `lineIds` ("One measurement, scan (or only scans), halo, viewframe or section grid keeps its own tab") to drop the halo.

Re-read `apps/web/src/lib/run-function.ts`. Add `haloOn, changed` to its `./cave.svelte` import (and `engine` from `./engine` if missing). Replace

```ts
  'view.halo': (o) => setOption('halo', flip(option('halo', true), o)),
```

with

```ts
  'view.halo': (o) => {
    const r = engine.setHalo('show', flip(haloOn(), o) ? 1 : 0);
    changed();
    return r === 'ok' ? undefined : r;
  },
```

(If `RUN`'s entries must return `void` or a message string, keep the shape the other entries use.)

- [ ] **Step 6: Wire the props and the subject.** Re-read `apps/web/src/lib/property-defs.ts`. Add `import { haloProps, type HaloData } from './halo-props';` and `import { formatLength } from './units';` (piece 2 may have added it). After `SheetSubject` add `export type HaloSubject = Subject<HaloData> & { type: 'halo' };` and add `| HaloSubject` to `AnySubject`. In `PROPERTIES` add `...haloProps(engine, (m) => formatLength(m, cave.units)),`. In `loadSubjects`, add `halo?: boolean` to the `sel` type and at the end, before `return out;`:

```ts
  if (sel.halo) out.push({ type: 'halo', id: 'halo', data: engine.halo() });
```

- [ ] **Step 7: What, phone, retire the tab.**
  - `apps/web/src/components/PickWhat.svelte`: add `import type { HaloData } from '../lib/halo-props';` and before `{:else}` add:

```svelte
  {:else if one?.type === 'halo'}
    {@const h = one.data as HaloData}
    <div class="row"><strong class="label">Rock halo</strong><span class="muted">{h.show ? 'shown' : 'off'}</span></div>
    <div class="row muted">Kept in the cave: the same on every device</div>
```

  - `apps/web/src/components/PhoneObjectSettings.svelte`: add `halo: 'Rock halo'` to `REGISTRY_NAMES`, and to its `loadSubjects({...})` call `halo: picks.some((p) => p.kind === 'halo')`.
  - `apps/web/src/lib/inspectors.ts`: remove `import HaloTab ...` and the `halo:` entry of `INSPECTORS`; add `| 'halo'` to the `InspectorKind` `Exclude<...>` list.
  - `git rm apps/web/src/components/HaloTab.svelte`.

- [ ] **Step 8: Run the checks.**

```bash
cd apps/web && npm run test:properties && npm run test:ribbongroups && npx svelte-check && ! grep -rn "option('halo'\|'haloReach'\|'haloFade'\|HaloTab" src
```

Then `npm run dev`: Pitfall Cave, View › Rock halo › Settings: the tab reads "Rock halo" with What, Halo, Actions; Distance shows feet with Imperial and metres with Metric; untick Show: Distance and Fade grey out with the reason as tooltip; the Map redraws on each change; the tab's Undo takes back the last change. With a fresh cave and `localStorage` options `haloReach: 15` set before opening it, the cave opens with 15 m and the Settings Undo is empty.

- [ ] **Step 9: Commit**

```bash
git add apps/web/src/lib/halo-props.ts apps/web/src/lib/property-defs.ts apps/web/src/lib/cave.svelte.ts apps/web/src/components/Viewport3D.svelte apps/web/src/panels/ProfilePanel.svelte apps/web/src/panels/SectionPanel.svelte apps/web/src/components/Ribbon.svelte apps/web/src/lib/run-function.ts apps/web/src/components/PickWhat.svelte apps/web/src/components/PhoneObjectSettings.svelte apps/web/src/lib/inspectors.ts apps/web/src/components/HaloTab.svelte apps/web/tests/properties.check.ts
git commit -m "feat(web): the rock halo on the registry, kept in the cave, copied in once from the device

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>"
```

---

### Task 10: Viewframes on the registry

**Goal:** Clicking a frame in the Sheet panel picks it and Shift-click adds frames of the same sheet; the tab shows Frame (Scale with "1:N (custom)", 1:N typed, Twist, Lock, Label for one), Shows (eight buttons, 4 × 2), Actions; a section cell shows Lock, LRUD ticks, Station mark and Info (Scale, Twist, Grid); a locked frame greys Scale, 1:N and Twist, and a mixed pick skips locked frames with a hint; frames, sheets and grids are picked only among their own kind; `ViewframeTab` retires.

**Files:**
- Modify: `apps/web/src/lib/sheet-props.ts` (`frameProps`)
- Modify: `apps/web/src/lib/property-defs.ts` (`PROPERTIES`; `loadSubjects` frames)
- Modify: `apps/web/src/lib/cave.svelte.ts` (`PickKind` `sheet`; own-kind picking)
- Modify: `apps/web/src/lib/viewframe.svelte.ts` (`addFrame`; `editFrame`, `pickedFrame`, `scaleRatio` go)
- Modify: `apps/web/src/panels/SheetPanel.svelte` (Shift-click; grips let go)
- Modify: `apps/web/src/components/Ribbon.svelte`, `PickWhat.svelte`, `PhoneObjectSettings.svelte`
- Modify: `apps/web/src/lib/inspectors.ts`; Delete: `apps/web/src/components/ViewframeTab.svelte`
- Modify: `apps/web/tests/properties.check.ts`

**Acceptance Criteria:**
- [ ] `npm run test:properties` passes with the frame cases: two frames' different scales read VARIOUS and one typed write sets both; Label only for one; a locked frame greys Scale and a mixed pick's write skips it with "1 locked frame keeps its scale and twist."; a family partly hidden reads VARIOUS and pressing it shows all its kinds; Symbols off hides every symbol; a cell has Lock, its Shows and Info; an unlisted scale is offered as custom.
- [ ] `npx svelte-check` 0 errors; `grep -rn "ViewframeTab\|editFrame\|pickedFrame\|scaleRatio" apps/web/src` finds nothing.
- [ ] In the dev build, Main + Detail picked show VARIOUS Scale; Lock one and change both: only the other changes, and the hint shows.

**Verify:** `cd apps/web && npm run test:properties && npm run test:ribbongroups && npx svelte-check && ! grep -rn "ViewframeTab\|editFrame\|pickedFrame\|scaleRatio" src` → pass; 0 errors; grep prints nothing.

**Steps:**

- [ ] **Step 1: Write the failing tests.** Append to `apps/web/tests/properties.check.ts` before the final `if (bad)`:

```ts
// A viewframe's settings (lib/sheet-props.ts frameProps)
import { frameProps, type FrameData } from '../src/lib/sheet-props.ts';
const fCalls: string[] = [];
const fio = { sheetSetFrame: (sheet: string, frame: string, e: object) => (fCalls.push(`${sheet}|${frame} ${JSON.stringify(e)}`), 'ok') };
const fKinds: Record<string, string[]> = { walls: ['passage-wall'], centreline: ['centerline'], Linework: ['wall', 'ledge'], symbols: ['sym-a', 'sym-b'] };
const fprops = frameProps<Subject>(fio, () => [[20, '1" = 20 ft'], [50, '1" = 50 ft']], (k) => fKinds[k] ?? []);
const fp = (id: string) => fprops.find((p) => p.id === id)!;
const frameS = (id: string, o: Partial<FrameData['frame']> = {}, group = ''): Subject => ({ type: 'viewframe', id: `s1|${id}`, data: { sheet: 's1', sheetName: 'Sheet 1', group, frame: { id, feet_per_inch: 50, twist: 0, locked: false, hidden: [], label: '', shows: '', ...o } } });
const fMain = frameS('main');
const fDetail = frameS('d', { feet_per_inch: 20 });
ok(sharedValue([fMain, fDetail], fp('frame.scale')).various, 'two frames with different scales read VARIOUS');
fCalls.length = 0;
writeAll([fMain, fDetail], fp('frame.ratio'), '1:120');
ok(fCalls.join('|') === 's1|main {"feet_per_inch":10}|s1|d {"feet_per_inch":10}', `one typed scale sets both (got ${fCalls.join('|')})`);
ok(fp('frame.ratio').write(fMain, 'junk').startsWith('error'), 'a scale that is not one is refused');
ok(!commonProps([fMain, fDetail], fprops).some((p) => p.id === 'frame.label') && commonProps([fMain], fprops).some((p) => p.id === 'frame.label'), 'Label only for one frame');
const fLocked = frameS('k', { locked: true });
ok(!!disabledWhy([fLocked], fp('frame.scale'))?.startsWith('Locked') && disabledWhy([fLocked, fMain], fp('frame.scale')) === null, 'a locked frame greys Scale; with an unlocked one picked too it does not');
fCalls.length = 0;
writeAll([fLocked, fMain], fp('frame.twist'), 15);
ok(fCalls.join('|') === 's1|main {"twist":15}', `a mixed pick skips the locked frame (got ${fCalls.join('|')})`);
ok(fp('frame.scale').hint!([fLocked, fMain])?.text === '1 locked frame keeps its scale and twist.', 'and says so');
const fPart = frameS('p', { hidden: ['wall'] });
ok(fp('frame.shows.Linework').read(fPart) === MIXED && sharedValue([fPart], fp('frame.shows.Linework')).various, 'a family partly hidden reads VARIOUS');
fCalls.length = 0;
writeAll([fPart], fp('frame.shows.Linework'), true);
ok(fCalls.join() === 's1|p {"hidden":[]}', 'pressing it shows all its kinds');
fCalls.length = 0;
writeAll([fMain], fp('frame.shows.symbols'), false);
ok(fCalls.join() === 's1|main {"hidden":["sym-a","sym-b"]}', 'Symbols off hides every symbol');
const fCell = frameS('c', { shows: 'section:abc', feet_per_inch: 10 }, 'sections-2');
ok(commonProps([fCell], fprops).map((p) => p.id).join() === 'frame.locked,cell.lrud,cell.mark,cell.scale,cell.twist,cell.grid', 'a section cell: Lock, its own Shows and Info');
ok(fp('cell.scale').read(fCell) === '1:120' && fp('cell.grid').read(fCell) === 'Section grid 2' && fp('cell.mark').hint!([fCell]) !== null, 'its scale and grid read-only; a change keeps its sheet');
ok(commonProps([fMain, fCell], fprops).map((p) => p.id).join() === 'frame.locked', 'a frame and a cell share Lock');
ok(fp('frame.scale').options!([fMain, frameS('x', { feet_per_inch: 250 / 12 })]).some(([, l]) => l === '1:250 (custom)'), 'an unlisted scale is offered as custom');
```

Run → fails (`frameProps` missing).

- [ ] **Step 2: The frame props.** Append to `apps/web/src/lib/sheet-props.ts` (add `import type { Prop, Subject } from './properties';` and `import type { FrameEdit } from './engine';` and `import { parseScale } from './sheet-scale.ts';` at the top):

```ts
/** The engine call a viewframe's settings write through (lib/engine.ts). */
export interface FrameIO {
  sheetSetFrame(sheet: string, frame: string, e: FrameEdit): string;
}

const fd = (s: Subject): FrameData => s.data as FrameData;
const isFrame = (s: Subject): boolean => s.type === 'viewframe';
const isCell = (s: Subject): boolean => isFrame(s) && fd(s).frame.shows.startsWith('section:');
const isMapFrame = (s: Subject): boolean => isFrame(s) && !isCell(s);
const readOnly = () => 'error: this is read only';

/** Scale choices: the listed scales (`[feet per inch, label]`), after any `first`, plus each held scale not listed as
 * "1:N (custom)" (decision 13). */
export function scaleChoices(list: [number, string][], held: number[], first: [string, string][] = []): [string, string][] {
  const out: [string, string][] = [...first, ...list.map(([f, l]): [string, string] => [scaleKey(f), l])];
  for (const f of held) if (!out.some(([k]) => k === scaleKey(f))) out.push([scaleKey(f), `${ratioText(f)} (custom)`]);
  return out;
}

/** What to type for a scale. */
export const SCALE_HELP = 'type a scale like 1:250 or 1" = 20 ft (1:10 to 1:100000)';

/** A viewframe's settings (decisions 2, 11–16): Frame (Scale, 1:N, Twist, Lock, Label), Shows (eight families), and
 * for a section cell Lock, LRUD ticks, Station mark and read-only Scale, Twist and Grid. `scales` lists the plot
 * scales in the View tab's units; `kindsOf` says which kinds a Shows family holds now. */
export function frameProps<S extends Subject>(io: FrameIO, scales: () => [number, string][], kindsOf: (family: string) => string[]): Prop<S>[] {
  const set = (s: S, e: FrameEdit) => io.sheetSetFrame(fd(s).sheet, fd(s).frame.id, e);
  // a mixed pick: a locked frame keeps its scale and twist (the hint says how many), so the change goes to the rest
  const unlessLocked = (s: S, e: FrameEdit) => (fd(s).frame.locked ? 'ok' : set(s, e));
  const lockedWhy = (s: S) => (fd(s).frame.locked ? 'Locked: unlock to change' : null);
  const lockHint = (subjects: S[]) => {
    const n = subjects.filter((s) => isFrame(s) && fd(s).frame.locked).length;
    return n > 0 && n < subjects.length ? { text: `${n} locked ${n === 1 ? 'frame keeps its' : 'frames keep their'} scale and twist.` } : null;
  };
  const shows = (family: string, label: string, face: string): Prop<S> => ({
    id: `frame.shows.${family}`,
    label,
    face,
    group: 'Shows',
    control: 'toggle',
    look: 'button',
    applies: isMapFrame,
    read: (s) => familyState(fd(s).frame.hidden, kindsOf(family)),
    write: (s, v) => set(s, { hidden: withFamily(fd(s).frame.hidden, kindsOf(family), !!v) }),
  });
  const cellShows = (key: 'lrud' | 'mark', label: string): Prop<S> => ({
    id: `cell.${key}`,
    label,
    group: 'Shows',
    control: 'toggle',
    applies: isCell,
    read: (s) => !fd(s).frame.hidden.includes(key),
    write: (s, v) => set(s, { hidden: withFamily(fd(s).frame.hidden, [key], !!v) }),
  });
  const info = (id: string, label: string, text: (d: FrameData) => string): Prop<S> => ({ id, label, group: 'Info', control: 'info', applies: isCell, read: (s) => text(fd(s)), write: readOnly });
  return [
    {
      id: 'frame.scale',
      label: 'Scale',
      group: 'Frame',
      control: 'select',
      options: (subjects = []) => scaleChoices(scales(), subjects.filter(isMapFrame).map((s) => fd(s).frame.feet_per_inch)),
      applies: isMapFrame,
      disabled: lockedWhy,
      hint: lockHint,
      read: (s) => scaleKey(fd(s).frame.feet_per_inch),
      write: (s, v) => unlessLocked(s, { feet_per_inch: Number(v) }),
    },
    {
      id: 'frame.ratio',
      label: '1:N',
      group: 'Frame',
      control: 'text',
      applies: isMapFrame,
      disabled: lockedWhy,
      read: (s) => ratioText(fd(s).frame.feet_per_inch),
      write: (s, v) => {
        const fpi = parseScale(String(v ?? ''));
        return fpi === null ? `error: ${SCALE_HELP}` : unlessLocked(s, { feet_per_inch: fpi });
      },
    },
    { id: 'frame.twist', label: 'Twist', group: 'Frame', control: 'angle', applies: isMapFrame, disabled: lockedWhy, read: (s) => fd(s).frame.twist, write: (s, v) => unlessLocked(s, { twist: v === null ? 0 : Number(v) }) },
    { id: 'frame.locked', label: 'Lock', group: 'Frame', control: 'toggle', look: 'button', face: 'lock', applies: isFrame, read: (s) => fd(s).frame.locked, write: (s, v) => set(s, { locked: !!v }) },
    { id: 'frame.label', label: 'Label', group: 'Frame', control: 'text', one: true, applies: isMapFrame, read: (s) => fd(s).frame.label, write: (s, v) => set(s, { label: String(v ?? '') }) },
    ...FAMILIES.map((f) => shows(f.key, f.label, f.face)),
    cellShows('lrud', 'LRUD ticks'),
    { ...cellShows('mark', 'Station mark'), hint: (subjects: S[]) => (subjects.length && subjects.every(isCell) ? { text: 'A changed cell keeps its sheet when the grid is laid out again.' } : null) },
    info('cell.scale', 'Scale', (d) => ratioText(d.frame.feet_per_inch)),
    info('cell.twist', 'Twist', (d) => `${Math.round(d.frame.twist)}°`),
    info('cell.grid', 'Grid', (d) => gridName(d.group)),
  ];
}
```

- [ ] **Step 3: Wire them.** Re-read `apps/web/src/lib/property-defs.ts`. Add `import { frameProps, splitFrame } from './sheet-props';`, `import { orderedScales } from './sheet.svelte';` and `import { isSymbolKind } from './symbols';` (if not imported). After `stationChoices` add:

```ts
/** The plot scales in the View tab's units, as [feet per inch, label]. */
const plotScales = (): [number, string][] => {
  try {
    return orderedScales(engine.sheetOptions().scales, cave.units).map((s) => [s.feet_per_inch, s.label] as [number, string]);
  } catch {
    return [];
  }
};
/** Which kinds a viewframe's Shows family holds now (lib/sheet-props.ts FAMILIES). */
const familyKinds = (family: string): string[] => {
  try {
    if (family === 'walls') return ['passage-wall'];
    if (family === 'centreline') return ['centerline'];
    const groups = engine.drawToolGroups();
    const g = groups.find((x) => x.name === family);
    if (g) return g.tools.map((t) => t.key);
    if (family === 'symbols') return engine.symbols().map((s) => s.key);
    // Other: areas, and any kind the map holds that no family names
    const named = new Set([...groups.flatMap((x) => x.tools.map((t) => t.key)), 'passage-wall', 'centerline']);
    const kinds = new Set([...engine.fills().map((f) => f.key), 'fill-custom', ...engine.mapLines(cave.adjusted).map((l) => l.kind)]);
    return [...kinds].filter((k) => !named.has(k) && !isSymbolKind(k));
  } catch {
    return [];
  }
};
```

In `PROPERTIES` add `...frameProps(engine, plotScales, familyKinds),`. In `loadSubjects`, add `frames?: string[]; grids?: string[]; sheets?: string[]` to the `sel` type, and before the halo line:

```ts
  // the stored sheets, read once for every viewframe, grid and sheet picked
  const sheetsAll = sel.frames?.length || sel.grids?.length || sel.sheets?.length ? engine.sheetsList() : [];
  for (const id of sel.frames ?? []) {
    const [sheet, frame] = splitFrame(id);
    const d = sheetsAll.find((x) => x.id === sheet);
    const f = d?.frames.find((x) => x.id === frame);
    if (d && f) out.push({ type: 'viewframe', id, data: { sheet, sheetName: d.name, group: d.auto?.group ?? '', frame: f } });
  }
```

- [ ] **Step 4: Picked only among their own kind.** Re-read `apps/web/src/lib/cave.svelte.ts` (piece 3 made trips, members and scan pages pick only among their own kind: if it added a set or a rule for that, add `'viewframe', 'sectiongrid', 'sheet'` to it instead of the code below). Add `'sheet'` to `PickKind`. Replace the start of `togglePick`

```ts
export function togglePick(kind: PickKind, id: string) {
  if (!kind) return setPick('', '');
```

with

```ts
export function togglePick(kind: PickKind, id: string) {
  if (!kind) return setPick('', '');
  if (OWN_KIND.has(kind)) {
    // frames, sheets and grids are picked only with their own kind (decision 9): no tab offers a setting half the pick lacks
    const same = cave.picks.filter((p) => p.kind === kind);
    if (!same.length || same.length !== cave.picks.length) return setPick(kind, id);
    const next = same.some((p) => p.id === id) ? same.filter((p) => p.id !== id) : [...same, { kind, id }];
    cave.picks = next;
    cave.pick = next[0] ? { ...next[0] } : { kind: '', id: '' };
    if (next.length) cave.selected = '';
    return;
  }
```

and above `togglePick` add:

```ts
/** Kinds picked only among their own kind: picking one lets go of every other kind. */
const OWN_KIND = new Set<PickKind>(['viewframe', 'sectiongrid', 'sheet']);
```

Update `togglePick`'s comment: "A halo is always picked alone; viewframes, section grids and sheets only with their own kind."

- [ ] **Step 5: Shift-click frames in the Sheet panel.** Re-read `apps/web/src/lib/viewframe.svelte.ts`. Change the import to `import { changed, setPick, clearPick, cave, togglePick } from './cave.svelte';`, delete `pickedFrame`, `editFrame` and `scaleRatio` (and the now-unused type imports `SheetDef`, `Viewframe` if nothing else uses them), and add:

```ts
/** Shift-click: adds a frame of the shown sheet to the picked ones, or takes it out (frames of another sheet are let go). */
export function addFrame(sheet: string, frame: string) {
  const key = `${sheet}|${frame}`;
  if (!cave.picks.every((p) => p.kind === 'viewframe' && p.id.startsWith(`${sheet}|`))) return pickFrame(sheet, frame);
  togglePick('viewframe', key);
  const last = cave.picks.at(-1)?.id ?? '';
  vf.sheet = last ? sheet : '';
  vf.frame = last ? last.slice(sheet.length + 1) : ''; // the grips go on the last one picked
  vf.inside = false;
}
```

Update the header comment: "click a frame to pick it (Shift-click adds frames of the same sheet; the ribbon shows their settings)".

Re-read `apps/web/src/panels/SheetPanel.svelte`. Change the import to `import { vf, pickFrame, addViewframe, addFrame } from '../lib/viewframe.svelte';`. In `onDown`, replace

```ts
    pickFrame(chosen, hit.f.id);
    begin(e, 'move', -1, hit.f);
    paint();
  }
```

with

```ts
    if (e.shiftKey) {
      addFrame(chosen, hit.f.id); // several frames: their shared settings in the ribbon
      paint();
      return;
    }
    pickFrame(chosen, hit.f.id);
    begin(e, 'move', -1, hit.f);
    paint();
  }
```

After the `lastKind` effect add:

```ts
  // no frame picked any more (Done, Escape, another kind picked): no grips left drawn, no working inside
  $effect(() => {
    const any = cave.picks.some((p) => p.kind === 'viewframe');
    untrack(() => {
      if (any || !vf.frame) return;
      vf.sheet = '';
      vf.frame = '';
      vf.inside = false;
      paint();
    });
  });
```

and in the `tellLocked` message replace "unlock it in the Viewframe tab" with "unlock it in its tab (Lock)".

- [ ] **Step 6: Ribbon, What, phone; retire the tab.**
  - `Ribbon.svelte`: add `'viewframe'` to `BY_REGISTRY`; in the `loadSubjects` call add `frames: of('viewframe')`.
  - `PickWhat.svelte`: add `import { gridName, ratioText, type FrameData } from '../lib/sheet-props';` and before `{:else}`:

```svelte
  {:else if one?.type === 'viewframe'}
    {@const d = one.data as FrameData}
    {@const cell = d.frame.shows.startsWith('section:')}
    <div class="row"><strong class="label">{cell ? `Cell ${d.frame.label}` : d.frame.label || (d.frame.id === 'main' ? 'Main frame' : 'Viewframe')}</strong>{#if d.frame.locked}<span class="tag">Locked</span>{/if}</div>
    <div class="row muted">{cell ? gridName(d.group) : d.sheetName} · {ratioText(d.frame.feet_per_inch)}</div>
```

  - `PhoneObjectSettings.svelte`: add `viewframe: 'Viewframe'` to `REGISTRY_NAMES`; add `const frameIds = $derived(picks.filter((p) => p.kind === 'viewframe').map((p) => p.id));`, pass `frames: frameIds` to `loadSubjects`, and add `...count(frameIds.length, 'viewframe', 'viewframes')` to `multiTitle`.
  - `inspectors.ts`: remove `import ViewframeTab ...` and the `viewframe:` entry; add `| 'viewframe' | 'sheet'` to `InspectorKind`'s `Exclude<...>` list.
  - `git rm apps/web/src/components/ViewframeTab.svelte`.

- [ ] **Step 7: Run the checks.**

```bash
cd apps/web && npm run test:properties && npm run test:ribbongroups && npx svelte-check && ! grep -rn "ViewframeTab\|editFrame\|pickedFrame\|scaleRatio" src
```

Then `npm run dev`, Pitfall Cave, Sheet panel, a stored sheet with Main + Detail: click Main, Shift-click Detail: tab "Viewframes (2)", Scale VARIOUS; Lock on Main alone, then both picked and 1:N `1:500`: Detail changes, Main keeps, the hint shows; Symbols off on Main: symbols vanish in it; Twist 30 on Detail; one frame: Label, Focus inside, Delete; a section cell: Lock, LRUD ticks, Station mark, Info.

- [ ] **Step 8: Commit**

```bash
git add apps/web/src/lib/sheet-props.ts apps/web/src/lib/property-defs.ts apps/web/src/lib/cave.svelte.ts apps/web/src/lib/viewframe.svelte.ts apps/web/src/panels/SheetPanel.svelte apps/web/src/components/Ribbon.svelte apps/web/src/components/PickWhat.svelte apps/web/src/components/PhoneObjectSettings.svelte apps/web/src/lib/inspectors.ts apps/web/src/components/ViewframeTab.svelte apps/web/tests/properties.check.ts
git commit -m "feat(web): viewframes on the registry: scale, twist, lock, label and shown kinds on several at once

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>"
```

---

### Task 11: Section grids and title block words on the registry

**Goal:** A picked section grid (one or several) shows Sections (Which: All sketched / By trip / Picked; Trip, greyed unless By trip), Paper (Paper, Scale with Best fit, Portrait), Shows (Label, LRUD ticks, Station mark, Border, Title block), Title block (Cave name, Location, Surveyed by, Date, and eight more under All fields…, a linked field showing the notebook's words in blue), and Actions; every change lays the grid out again in one undo step; `SectionGridTab` retires.

**Files:**
- Modify: `apps/web/src/lib/sheet-props.ts` (`gridProps`, `titleProps`, `titleText`)
- Modify: `apps/web/src/lib/section-grid.svelte.ts` (`gridSet` replaces `regrid`; `toggleStation`; `startPicking` goes)
- Modify: `apps/web/src/lib/property-defs.ts` (`PROPERTIES`; `loadSubjects` grids)
- Modify: `apps/web/src/components/Ribbon.svelte`, `PickWhat.svelte`, `PhoneObjectSettings.svelte`
- Modify: `apps/web/src/lib/inspectors.ts`; Delete: `apps/web/src/components/SectionGridTab.svelte`
- Modify: `apps/web/tests/properties.check.ts`

**Acceptance Criteria:**
- [ ] `npm run test:properties` passes with the grid and title cases: Trip greyed unless By trip; By trip with no trip takes the first; Picked starts from the stations shown; Scale 0 is Best fit; a write to two grids goes through each; a linked title field reads empty with the notebook's words as placeholder; a typed one reads its words; an empty write relinks; twelve title fields, four on the ribbon.
- [ ] `npx svelte-check` 0 errors; `grep -rn "SectionGridTab\|regrid\b\|startPicking" apps/web/src` finds nothing.
- [ ] In the dev build: a grid By trip → Picked → All, title words typed and cleared; Delete grid then Undo brings it back.

**Verify:** `cd apps/web && npm run test:properties && npm run test:ribbongroups && npx svelte-check && ! grep -rnw "SectionGridTab\|regrid\|startPicking" src` → pass; 0 errors; grep prints nothing.

**Steps:**

- [ ] **Step 1: Write the failing tests.** Append to `apps/web/tests/properties.check.ts` before the final `if (bad)`:

```ts
// A section grid's settings and the title block words (lib/sheet-props.ts gridProps, titleProps)
import { gridProps, titleProps } from '../src/lib/sheet-props.ts';
const gCalls: string[] = [];
const gprops = gridProps<Subject>({ sheetGridSet: (g: string, p: object) => (gCalls.push(`${g} ${JSON.stringify(p)}`), 'ok') }, () => ['ANSI B -- 17 x 11'], () => [[20, '1" = 20 ft']], () => [['t1', 'Trip 1'], ['t2', 'Trip 2']], () => ['st1', 'st2']);
const gp = (id: string) => gprops.find((p) => p.id === id)!;
const gridS = (group: string, o: object = {}, values: object = {}): Subject => ({
  type: 'sectiongrid',
  id: group,
  data: { group, params: { kind: 'sections', group, paper: 'ANSI B -- 17 x 11', turned: false, feet_per_inch: 0, metric: false, mode: 'all', trip: '', stations: [], hidden: [], title: true, values, ...o }, sheets: 1, cells: 2, values, shown: { caveName: 'Pitfall Cave' } },
});
ok(disabledWhy([gridS('g1')], gp('grid.trip')) !== null && disabledWhy([gridS('g1', { mode: 'trip', trip: 't1' })], gp('grid.trip')) === null, 'Trip is greyed unless By trip');
gCalls.length = 0;
writeAll([gridS('g1')], gp('grid.mode'), 'trip');
ok(gCalls.join() === 'g1 {"mode":"trip","trip":"t1"}', `By trip with no trip takes the first (got ${gCalls.join()})`);
gCalls.length = 0;
writeAll([gridS('g1')], gp('grid.mode'), 'pick');
ok(gCalls.join() === 'g1 {"mode":"pick","stations":["st1","st2"]}', 'Picked starts from the stations shown now');
ok(gp('grid.scale').read(gridS('g1')) === '0' && gp('grid.scale').options!([gridS('g1')])[0].join() === '0,Best fit', 'scale 0 is Best fit');
gCalls.length = 0;
writeAll([gridS('g1'), gridS('g2', { hidden: ['lrud'] })], gp('grid.show.lrud'), false);
ok(gCalls.join('|') === 'g1 {"hidden":["lrud"]}', 'a change to several grids goes to each that differs');
const tCalls: string[] = [];
const tprops = titleProps<Subject>({ sheetSetTitle: (s: string, f: string, t: string) => (tCalls.push(`sheet ${s} ${f}=${t}`), 'ok'), sheetGridSetTitle: (g: string, f: string, t: string) => (tCalls.push(`grid ${g} ${f}=${t}`), 'ok') });
const tp = (id: string) => tprops.find((p) => p.id === `title.${id}`)!;
const tLinked = gridS('g1');
ok(tp('caveName').read(tLinked) === '' && tp('caveName').placeholder!([tLinked]) === 'Pitfall Cave', 'a linked field following the notebook reads empty, the notebook words as placeholder');
const tTyped = gridS('g3', {}, { caveName: { text: 'Pitfall', link: 'manual' } });
ok(tp('caveName').read(tTyped) === 'Pitfall' && tp('caveName').placeholder!([tTyped]) === '', 'a typed field reads its words');
tCalls.length = 0;
writeAll([tTyped], tp('caveName'), '');
ok(tCalls.join() === 'grid g3 caveName=', 'clearing it follows the notebook again');
ok(tprops.length === 12 && tprops.filter((p) => !p.more).map((p) => p.id).join() === 'title.caveName,title.location,title.surveyedBy,title.date', 'twelve fields, four on the ribbon, the rest under All fields…');
```

Run → fails (`gridProps` missing).

- [ ] **Step 2: The grid and title props.** Append to `apps/web/src/lib/sheet-props.ts` (add `GridPatch` to the `import type { ... } from './engine'`):

```ts
/** The engine call a grid's settings write through: lays the grid out again; `ok` or `error: ...`. */
export interface GridIO {
  sheetGridSet(group: string, patch: GridPatch): string;
}

const gd = (s: Subject): GridData => s.data as GridData;
const isGrid = (s: Subject): boolean => s.type === 'sectiongrid';
const MODES: [string, string][] = [['all', 'All sketched'], ['trip', 'By trip'], ['pick', 'Picked']];

/** A section grid's settings (decisions 3, 18, 19): Which and Trip, Paper, Scale (0 best fit) and Portrait, and what
 * each cell shows. `trips` lists the cave's trips; `shown` the stations a grid shows now (Picked starts from them). */
export function gridProps<S extends Subject>(io: GridIO, papers: () => string[], scales: () => [number, string][], trips: () => [string, string][], shown: (group: string) => string[]): Prop<S>[] {
  const set = (s: S, patch: GridPatch) => io.sheetGridSet(gd(s).group, patch);
  const extra = (key: string, label: string): Prop<S> => ({
    id: `grid.show.${key}`,
    label,
    group: 'Shows',
    control: 'toggle',
    applies: isGrid,
    read: (s) => !gd(s).params.hidden.includes(key),
    write: (s, v) => set(s, { hidden: withFamily(gd(s).params.hidden, [key], !!v) }),
  });
  return [
    {
      id: 'grid.mode',
      label: 'Which',
      group: 'Sections',
      control: 'select',
      look: 'segmented',
      options: () => MODES,
      applies: isGrid,
      read: (s) => gd(s).params.mode,
      write: (s, v) => {
        const p = gd(s).params;
        if (v === 'trip') return set(s, { mode: 'trip', trip: p.trip || trips()[0]?.[0] || '' });
        if (v === 'pick') return set(s, { mode: 'pick', stations: p.mode === 'pick' ? p.stations : shown(gd(s).group) });
        return set(s, { mode: 'all' });
      },
    },
    { id: 'grid.trip', label: 'Trip', group: 'Sections', control: 'select', options: () => trips(), applies: isGrid, disabled: (s) => (gd(s).params.mode === 'trip' ? null : 'Choose By trip first'), read: (s) => gd(s).params.trip, write: (s, v) => set(s, { trip: String(v ?? '') }) },
    { id: 'grid.paper', label: 'Paper', group: 'Paper', control: 'select', options: () => papers().map((p): [string, string] => [p, p]), applies: isGrid, read: (s) => gd(s).params.paper, write: (s, v) => set(s, { paper: String(v) }) },
    {
      id: 'grid.scale',
      label: 'Scale',
      group: 'Paper',
      control: 'select',
      options: (subjects = []) => scaleChoices(scales(), subjects.filter(isGrid).map((s) => gd(s).params.feet_per_inch).filter((f) => f > 0), [['0', 'Best fit']]),
      applies: isGrid,
      read: (s) => (gd(s).params.feet_per_inch > 0 ? scaleKey(gd(s).params.feet_per_inch) : '0'),
      write: (s, v) => set(s, { feet_per_inch: Number(v) }),
    },
    { id: 'grid.turned', label: 'Portrait', group: 'Paper', control: 'toggle', applies: isGrid, read: (s) => gd(s).params.turned, write: (s, v) => set(s, { turned: !!v }) },
    extra('label', 'Label'),
    extra('lrud', 'LRUD ticks'),
    extra('mark', 'Station mark'),
    extra('border', 'Border'),
    { id: 'grid.title', label: 'Title block', group: 'Shows', control: 'toggle', applies: isGrid, read: (s) => gd(s).params.title, write: (s, v) => set(s, { title: !!v }) },
  ];
}

/** The engine calls the title words write through: one field per write, '' follows the notebook again. */
export interface TitleIO {
  sheetSetTitle(sheet: string, field: string, text: string): string;
  sheetGridSetTitle(group: string, field: string, text: string): string;
}

/** A title field's typed words, or '' when it follows the notebook (or is not typed). */
export const titleText = (d: TitleData, field: string): string => (d.values[field]?.link === 'manual' ? d.values[field].text : '');

/** The title block's words, ONE property per field for sheets and grids (decision 20). A linked field following the
 * notebook reads '' and shows the notebook's words as its placeholder. A grid's write goes to the grid (all its
 * sheets and its kept settings); a sheet's to that sheet. */
export function titleProps<S extends Subject>(io: TitleIO): Prop<S>[] {
  const td = (s: S) => s.data as TitleData;
  return TITLE_FIELDS.map(
    (f): Prop<S> => ({
      id: `title.${f.id}`,
      label: f.label,
      group: 'Title block',
      control: 'text',
      ...(f.ribbon ? {} : { more: true as const }),
      applies: (s) => s.type === 'sheet' || s.type === 'sectiongrid',
      read: (s) => titleText(td(s), f.id),
      placeholder: (subjects) => {
        if (!f.linked || !subjects.length) return '';
        const words = subjects.map((s) => (td(s).values[f.id]?.link === 'manual' ? null : (td(s).shown[f.id] ?? '')));
        return words.every((w) => w !== null && w === words[0]) ? (words[0] ?? '') : '';
      },
      write: (s, v) => {
        const text = String(v ?? '').trim();
        return s.type === 'sheet' ? io.sheetSetTitle(s.id, f.id, text) : io.sheetGridSetTitle(s.id, f.id, text);
      },
    }),
  );
}
```

- [ ] **Step 3: One write path for grids.** Re-read `apps/web/src/lib/section-grid.svelte.ts`. Change the engine import to `import { engine, type GridPatch, type SectionGridParams, type SectionGridResult } from './engine';`. Replace `regrid` and `startPicking` (both functions with their comments) with:

```ts
/** Changes a grid's settings and lays it out again, one undo step in Sheets (the engine reads the grid fresh).
 * Tells the console what a person should know; gives `ok` or `error: ...`. */
export function gridSet(group: string, patch: GridPatch): string {
  const r = engine.sheetGridSet(group, patch);
  if (typeof r === 'string') {
    engine.log('warn', 'sheet', r);
    return r;
  }
  if (r.too_big) engine.log('warn', 'sheet', 'A section is bigger than the paper at this scale: pick a smaller scale or a bigger paper.');
  if (r.kept.length) engine.log('info', 'sheet', `${r.kept.length} sheet${r.kept.length === 1 ? '' : 's'} changed by hand kept as they are.`);
  changed();
  return 'ok';
}
```

and replace `toggleStation` with:

```ts
/** Puts a station in the picked list or takes it out (mode becomes Picked, starting from the stations shown). */
export function toggleStation(group: string, station: string) {
  const p = gridParams(group);
  if (!p) return;
  const base = p.mode === 'pick' ? p.stations : shownStations(group);
  gridSet(group, { mode: 'pick', stations: base.includes(station) ? base.filter((s) => s !== station) : [...base, station] });
}
```

Update the header comment: "The grid itself lives in the cave (sheetgen:<group>); its settings are registry properties (lib/sheet-props.ts gridProps)."

- [ ] **Step 4: Wire them.** Re-read `apps/web/src/lib/property-defs.ts`. Extend the sheet-props import with `gridProps, titleProps`, and add `import { gridParams, gridSet, shownStations } from './section-grid.svelte';`. After `familyKinds` add:

```ts
/** The papers a sheet or grid may use, by name. */
const paperNames = (): string[] => {
  try {
    return engine.sheetOptions().papers.map((p) => p.name);
  } catch {
    return [];
  }
};
/** The cave's trips as [id, name] for a grid's Trip. */
const tripChoices = (): [string, string][] => {
  try {
    return engine.notebookTrips().map((t) => [t.id, t.name || t.date || t.id] as [string, string]);
  } catch {
    return [];
  }
};
```

In `PROPERTIES` add `...gridProps({ sheetGridSet: gridSet }, paperNames, plotScales, tripChoices, shownStations),` and `...titleProps(engine),`. In `loadSubjects`, after the frames loop:

```ts
  for (const group of sel.grids ?? []) {
    const params = gridParams(group);
    if (!params) continue;
    const sheets = sheetsAll.filter((d) => d.auto?.group === group);
    const cells = sheets.reduce((n, d) => n + d.frames.filter((f) => f.shows.startsWith('section:')).length, 0);
    const shown = (sheets[0] && engine.sheetTitleValues(sheets[0].id)) || {};
    out.push({ type: 'sectiongrid', id: group, data: { group, params, sheets: sheets.length, cells, values: params.values ?? {}, shown } });
  }
```

- [ ] **Step 5: Ribbon, What, phone; retire the tab.**
  - `Ribbon.svelte`: add `'sectiongrid'` to `BY_REGISTRY`; in the `loadSubjects` call add `grids: of('sectiongrid')`.
  - `PickWhat.svelte`: add `type GridData` to the sheet-props import and before `{:else}`:

```svelte
  {:else if one?.type === 'sectiongrid'}
    {@const d = one.data as GridData}
    <div class="row"><strong class="label">{gridName(d.group)}</strong></div>
    <div class="row muted">{d.cells} cell{d.cells === 1 ? '' : 's'} · {d.sheets} sheet{d.sheets === 1 ? '' : 's'}</div>
```

  - `PhoneObjectSettings.svelte`: add `sectiongrid: 'Section grid'` to `REGISTRY_NAMES`; add `const gridIds = $derived(picks.filter((p) => p.kind === 'sectiongrid').map((p) => p.id));`, pass `grids: gridIds` to `loadSubjects`, and add `...count(gridIds.length, 'section grid', 'section grids')` to `multiTitle`.
  - `inspectors.ts`: remove `import SectionGridTab ...` and the `sectiongrid:` entry; add `| 'sectiongrid'` to `InspectorKind`'s `Exclude<...>`; update the header comment (only measurements keep a tab of their own, and scans if piece 3 kept one).
  - `git rm apps/web/src/components/SectionGridTab.svelte`.

- [ ] **Step 6: Run the checks.**

```bash
cd apps/web && npm run test:properties && npm run test:ribbongroups && npx svelte-check && ! grep -rnw "SectionGridTab\|regrid\|startPicking" src
```

Then `npm run dev`, Pitfall Cave, Sheets tab › Section grid: the grid's tab shows What, Sections, Paper, Shows, Title block, Actions. By trip (Trip enables, first trip chosen) → Picked (the checklist via Pick stations starts with the shown stations) → All sketched; Cave name typed then cleared (the notebook's name comes back in blue); All fields… opens the other eight; Delete grid then the tab's Undo (or the Sheet panel's) brings it back.

- [ ] **Step 7: Commit**

```bash
git add apps/web/src/lib/sheet-props.ts apps/web/src/lib/section-grid.svelte.ts apps/web/src/lib/property-defs.ts apps/web/src/components/Ribbon.svelte apps/web/src/components/PickWhat.svelte apps/web/src/components/PhoneObjectSettings.svelte apps/web/src/lib/inspectors.ts apps/web/src/components/SectionGridTab.svelte apps/web/tests/properties.check.ts
git commit -m "feat(web): section grids and title block words on the registry

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>"
```

---

### Task 12: Stored sheets on the registry, and the Sheet panel's list

**Goal:** The Sheet panel's sheet `<select>` becomes a list (button + popup: Quick sheet, your sheets, then each section grid with its sheets under it); clicking a row shows and picks it (a grid's sheet picks its grid), Shift-click adds a row of the same kind; clicking a sheet's empty paper picks that sheet; a picked sheet shows Name (one only; empty or taken refused and the field goes back), Paper (Paper, Portrait, Band for the title), Title block, and Actions (Add viewframe, Delete sheet, Undo/Redo, Done).

**Files:**
- Modify: `apps/web/src/lib/sheet-props.ts` (`sheetProps`)
- Modify: `apps/web/src/lib/property-defs.ts` (`PROPERTIES`; `loadSubjects` sheets)
- Modify: `apps/web/src/panels/SheetPanel.svelte` (the list; picking; empty paper; Escape)
- Modify: `apps/web/src/components/Ribbon.svelte`, `PickWhat.svelte`, `PhoneObjectSettings.svelte`
- Modify: `apps/web/tests/properties.check.ts`

**Acceptance Criteria:**
- [ ] `npm run test:properties` passes with the sheet cases (Name, Paper, Title block groups; Name only for one; a taken name refused; Paper written to each picked sheet; a sheet's title words go to that sheet).
- [ ] `npx svelte-check` 0 errors.
- [ ] In the dev build: the list shows your sheets and each grid with its sheets; a rename to another sheet's name is refused with "another sheet is already called …" and the field goes back; ANSI B → A4 portrait keeps every frame on the paper.

**Verify:** `cd apps/web && npm run test:properties && npm run test:ribbongroups && npx svelte-check` → pass; 0 errors.

**Steps:**

- [ ] **Step 1: Write the failing tests.** Append to `apps/web/tests/properties.check.ts` before the final `if (bad)`:

```ts
// A stored sheet's settings (lib/sheet-props.ts sheetProps)
import { sheetProps } from '../src/lib/sheet-props.ts';
const shCalls: string[] = [];
const shprops = sheetProps<Subject>(
  { sheetSet: (id: string, e: { name?: string }) => (shCalls.push(`${id} ${JSON.stringify(e)}`), id === 's2' && e.name === 'Sheet 1' ? 'error: another sheet is already called Sheet 1' : 'ok') },
  () => ['ANSI B -- 17 x 11', 'ISO A4 -- 297 x 210 mm'],
);
const shp = (id: string) => shprops.find((p) => p.id === id)!;
const sheetS = (id: string, name: string): Subject => ({ type: 'sheet', id, data: { id, name, paper: 'ANSI B -- 17 x 11', turned: false, band: true, values: {}, shown: {} } });
ok([...new Set(commonProps([sheetS('s1', 'Sheet 1')], [...shprops, ...tprops]).map((p) => p.group))].join() === 'Name,Paper,Title block', 'a sheet: Name, Paper, Title block');
ok(!commonProps([sheetS('s1', 'A'), sheetS('s2', 'B')], shprops).some((p) => p.id === 'sheet.name'), 'Name only for one sheet');
ok(shp('sheet.name').write(sheetS('s2', 'Sheet 2'), 'Sheet 1').startsWith('error'), 'a taken name is refused');
shCalls.length = 0;
writeAll([sheetS('s1', 'A'), sheetS('s2', 'B')], shp('sheet.paper'), 'ISO A4 -- 297 x 210 mm');
ok(shCalls.length === 2, 'Paper goes to every picked sheet');
tCalls.length = 0;
writeAll([sheetS('s1', 'A')], tp('location'), 'Big Hollow');
ok(tCalls.join() === 'sheet s1 location=Big Hollow', "a sheet's title words go to that sheet");
```

Run → fails (`sheetProps` missing).

- [ ] **Step 2: The sheet props.** Append to `apps/web/src/lib/sheet-props.ts` (add `SheetEdit` to the engine type import):

```ts
/** The engine call a sheet's settings write through (a taken or empty name is refused in words). */
export interface SheetIO {
  sheetSet(sheet: string, e: SheetEdit): string;
}

/** A stored sheet's settings (decisions 4, 21, 22): Name (one sheet at a time), Paper, Portrait, Band for the title. */
export function sheetProps<S extends Subject>(io: SheetIO, papers: () => string[]): Prop<S>[] {
  const sd = (s: S) => s.data as SheetData;
  const isSheet = (s: S) => s.type === 'sheet';
  const set = (s: S, e: SheetEdit) => io.sheetSet(sd(s).id, e);
  return [
    { id: 'sheet.name', label: 'Name', group: 'Name', control: 'text', one: true, applies: isSheet, read: (s) => sd(s).name, write: (s, v) => set(s, { name: String(v ?? '') }) },
    { id: 'sheet.paper', label: 'Paper', group: 'Paper', control: 'select', options: () => papers().map((p): [string, string] => [p, p]), applies: isSheet, read: (s) => sd(s).paper, write: (s, v) => set(s, { paper: String(v) }) },
    { id: 'sheet.turned', label: 'Portrait', group: 'Paper', control: 'toggle', applies: isSheet, read: (s) => sd(s).turned, write: (s, v) => set(s, { turned: !!v }) },
    { id: 'sheet.band', label: 'Band for the title', group: 'Paper', control: 'toggle', applies: isSheet, read: (s) => sd(s).band, write: (s, v) => set(s, { band: !!v }) },
  ];
}
```

- [ ] **Step 3: Wire them.** Re-read `apps/web/src/lib/property-defs.ts`. Extend the sheet-props import with `sheetProps`. In `PROPERTIES` add `...sheetProps(engine, paperNames),`. In `loadSubjects`, after the grids loop:

```ts
  for (const id of sel.sheets ?? []) {
    const d = sheetsAll.find((x) => x.id === id);
    if (d) out.push({ type: 'sheet', id, data: { id, name: d.name, paper: d.paper, turned: d.turned, band: d.band, values: d.values ?? {}, shown: engine.sheetTitleValues(id) ?? {} } });
  }
```

- [ ] **Step 4: The Sheet panel's list.** Re-read `apps/web/src/panels/SheetPanel.svelte`. Change the `lib/cave.svelte` import to `import { cave, changed, clearPick, option, setPick, togglePick } from '../lib/cave.svelte';`. After `let chosen = $state('');` add:

```ts
  /** The sheet list is open. */
  let listOpen = $state(false);
  /** Your own sheets (not made by a section grid). */
  const own = $derived(stored.filter((d) => !d.auto || !isSectionGroup(d.auto.group)));
  /** Each section grid with its sheets, in the order they were made. */
  const gridRows = $derived.by(() => {
    const m = new Map<string, SheetDef[]>();
    for (const d of stored) if (d.auto && isSectionGroup(d.auto.group)) m.set(d.auto.group, [...(m.get(d.auto.group) ?? []), d]);
    return [...m].map(([group, sheets]) => ({ group, sheets }));
  });
  const chosenName = $derived(stored.find((d) => d.id === chosen)?.name ?? 'Quick sheet');
  const isPicked = (kind: string, id: string) => cave.picks.some((p) => p.kind === kind && p.id === id);
  /** Picks what the shown sheet is: its grid, the sheet itself, or nothing (the quick sheet). */
  function pickShown() {
    const g = stored.find((d) => d.id === chosen)?.auto?.group;
    if (g && isSectionGroup(g)) openGrid(g);
    else if (chosen) setPick('sheet', chosen);
    else if (cave.pick.kind === 'sheet') clearPick();
  }
  /** A row of the list: shows that sheet and picks it; Shift adds it (or its grid) to what is picked instead. */
  function choose(e: MouseEvent, id: string) {
    const g = stored.find((d) => d.id === id)?.auto?.group;
    const ofGrid = !!g && isSectionGroup(g);
    if (e.shiftKey && id) return togglePick(ofGrid ? 'sectiongrid' : 'sheet', ofGrid ? g! : id);
    listOpen = false;
    if (chosen === id) pickShown();
    else chosen = id; // the effect below picks it
  }
  /** A grid's row: shows its first sheet and picks the grid (Shift adds the grid). */
  function chooseGrid(e: MouseEvent, group: string) {
    if (e.shiftKey) return togglePick('sectiongrid', group);
    listOpen = false;
    const first = stored.find((d) => d.auto?.group === group);
    if (!first) return;
    if (chosen === first.id) openGrid(group);
    else chosen = first.id;
  }
```

Replace the "choosing a sheet" effect

```ts
  // choosing a sheet: a section grid's sheet shows the grid's tab, any other lets go of it
  $effect(() => {
    const id = chosen;
    untrack(() => {
      const g = stored.find((d) => d.id === id)?.auto?.group;
      if (g && isSectionGroup(g)) openGrid(g);
      else if (grid.group && !grid.show) doneGrid();
    });
  });
```

with

```ts
  // choosing a sheet shows it and picks it (decision 9): a grid's sheet picks its grid, your own sheet the sheet, the
  // quick sheet lets go of a picked sheet; work on another grid ends
  $effect(() => {
    const id = chosen;
    untrack(() => {
      const g = stored.find((d) => d.id === id)?.auto?.group;
      if (grid.group && !grid.show && g !== grid.group) doneGrid();
      if (ready) pickShown();
    });
  });
```

In `onDown`, replace the empty-paper branch

```ts
      // empty paper (or off it): drag to move the paper; a click lets go of the picked frame
      pickFrame('', '');
      paint();
      return beginView(e);
```

with

```ts
      // empty paper (or off it): drag to move the paper; a click picks the sheet itself (a grid's sheet, its grid)
      vf.sheet = '';
      vf.frame = '';
      vf.inside = false;
      pickShown();
      paint();
      return beginView(e);
```

In `onKey`, replace `} else pickFrame('', '');` with:

```ts
    } else {
      pickFrame('', '');
      if (cave.pick.kind === 'sheet') clearPick();
    }
```

In the markup, replace

```svelte
    <select bind:value={chosen} aria-label="Which sheet" title="The quick sheet of the Sheets tab, or a sheet of your own with viewframes">
      <option value="">Quick sheet</option>
      {#each stored as d (d.id)}<option value={d.id}>{d.name}</option>{/each}
    </select>
```

with

```svelte
    <div class="chooser">
      <button class="which" aria-haspopup="listbox" aria-expanded={listOpen} title="Which sheet: the quick sheet of the Sheets tab, your own sheets, and each section grid's. Click shows and picks; Shift-click adds to what is picked" onclick={() => (listOpen = !listOpen)}>{chosenName} ▾</button>
      {#if listOpen}
        <div class="list" role="listbox" aria-label="Sheets">
          <button role="option" aria-selected={chosen === ''} onclick={(e) => choose(e, '')}>Quick sheet</button>
          {#each own as d (d.id)}<button role="option" aria-selected={chosen === d.id} class:picked={isPicked('sheet', d.id)} onclick={(e) => choose(e, d.id)}>{d.name}</button>{/each}
          {#each gridRows as g (g.group)}
            <button role="option" aria-selected={false} class="grid" class:picked={isPicked('sectiongrid', g.group)} onclick={(e) => chooseGrid(e, g.group)}>{gridName(g.group)}</button>
            {#each g.sheets as d (d.id)}<button role="option" aria-selected={chosen === d.id} class="sub" onclick={(e) => choose(e, d.id)}>{d.name}</button>{/each}
          {/each}
        </div>
      {/if}
    </div>
```

add `import { gridName } from '../lib/sheet-props';`, and after `</div>` of `.sheetpanel` add `<svelte:window onpointerdown={(e) => listOpen && !(e.target as Element | null)?.closest?.('.chooser') && (listOpen = false)} />`. Styles:

```css
  .chooser { position: relative; }
  .which { font-size: 12px; max-width: 220px; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .list { position: absolute; top: calc(100% + 4px); left: 0; z-index: 3; display: flex; flex-direction: column; min-width: 200px; max-height: 60vh; overflow: auto; padding: 4px; background: var(--panel); border: 1px solid var(--line); border-radius: var(--radius); box-shadow: 0 6px 24px rgba(0, 0, 0, 0.35); }
  .list button { text-align: left; font-size: 12px; padding: 4px 8px; border: 0; border-radius: 4px; background: none; color: var(--text); cursor: pointer; }
  .list button:hover { background: var(--panel-2); }
  .list button[aria-selected='true'] { font-weight: 600; }
  .list button.picked { background: var(--accent-bg); color: var(--accent); }
  .list .grid { margin-top: 4px; color: var(--muted); }
  .list .sub { padding-left: 20px; }
```

- [ ] **Step 5: Ribbon, What, phone.**
  - `Ribbon.svelte`: add `'sheet'` to `BY_REGISTRY`; in the `loadSubjects` call add `sheets: of('sheet')`.
  - `PickWhat.svelte`: add `type SheetData` to the sheet-props import and before `{:else}`:

```svelte
  {:else if one?.type === 'sheet'}
    {@const d = one.data as SheetData}
    <div class="row"><strong class="label">{d.name}</strong></div>
    <div class="row muted">{d.paper}{d.turned ? ' · portrait' : ''}</div>
```

  - `PhoneObjectSettings.svelte`: add `sheet: 'Sheet'` to `REGISTRY_NAMES`; add `const sheetIds = $derived(picks.filter((p) => p.kind === 'sheet').map((p) => p.id));`, pass `sheets: sheetIds` to `loadSubjects`, and add `...count(sheetIds.length, 'sheet', 'sheets')` to `multiTitle`.

- [ ] **Step 6: Run the checks.**

```bash
cd apps/web && npm run test:properties && npm run test:ribbongroups && npx svelte-check
```

Then `npm run dev`, Pitfall Cave, Sheet panel: New sheet twice; the list shows Quick sheet, Sheet 1, Sheet 2 (and any grid with its sheets indented); choose Sheet 2: tab "Sheet" with Name, Paper, Title block, Actions; Name `Sheet 1` → "another sheet is already called Sheet 1", the field reads Sheet 2 again; Paper ISO A4 + Portrait: every frame stays on the paper; Band off: the main frame runs to the margin; Shift-click Sheet 1 in the list: "Sheets (2)" with Paper and Title block, no Name; click empty paper: the sheet is picked; Escape lets go.

- [ ] **Step 7: Commit**

```bash
git add apps/web/src/lib/sheet-props.ts apps/web/src/lib/property-defs.ts apps/web/src/panels/SheetPanel.svelte apps/web/src/components/Ribbon.svelte apps/web/src/components/PickWhat.svelte apps/web/src/components/PhoneObjectSettings.svelte apps/web/tests/properties.check.ts
git commit -m "feat(web): stored sheets on the registry and the Sheet panel's sheet and grid list

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>"
```

---

### Task 13: Docs, full checks, and the walk-through

**Goal:** CLAUDE.md and the handbook say what is now true; every check passes; every case in the spec's "By hand" list is seen working on Pitfall Cave and Plumbline Pit at desktop and phone width.

**Files:**
- Modify: `CLAUDE.md` (the property-registry section)
- Modify: `apps/web/src/handbook/pages/sheet.md`, `apps/web/src/handbook/pages/options.md`
- Modify: `docs/CODE-INDEX.md` (only if the index script changes it)

**Acceptance Criteria:**
- [ ] CLAUDE.md's registry section names the new kinds and files (`sheet-props.ts`, `halo-props.ts`, `sheet-scale.ts`), `disabled`, `more`, `placeholder`, `options(subjects)`, the sheet doors, the halo's three Settings and the copy-in, and its list of kinds with a tab of their own no longer names halos, viewframes or section grids.
- [ ] The handbook's Sheet page describes the sheet list, the picked frame, grid and sheet settings; Options says the rock halo is kept in the cave; `npm run test:handbook` passes.
- [ ] All checks in Step 4 pass; each walk-through item in Step 5 was seen working (or the failing case is written in the report).

**Verify:** `export PATH=/opt/homebrew/opt/rustup/bin:$PATH && cargo test && cargo clippy --all-targets -- -D warnings && python3 tools/make_code_index.py --check && (cd apps/web && npx svelte-check && npm test)` → all pass, 0 errors.

**Steps:**

- [ ] **Step 1: CLAUDE.md.** Re-read `CLAUDE.md` (pieces 2 and 3 added paragraphs to the registry section). In the section "Every setting of every object is in the property registry", replace the sentence that lists the kinds keeping a tab of their own (as of `7cc346f`: "only things with a tab of their own (`lib/inspectors.ts`: scans, measurements, halos, viewframes, section grids) keep one") so it names only what is left (measurements, and scans if piece 3 kept their tab). At the end of the section add:

```markdown
Viewframes, section grids, sheets and the rock halo (spec `docs/superpowers/specs/2026-12-14-sheets-frames-registry-design.md`): a viewframe's Scale, 1:N, Twist, Lock, Label and eight Shows buttons (a section cell: Lock, LRUD ticks, Station mark, read-only Scale, Twist, Grid), a section grid's Which, Trip, Paper, Scale, Portrait and cell extras, a stored sheet's Name, Paper, Portrait and Band, and ONE property per title block field for sheets and grids are registry properties (`lib/sheet-props.ts`; a typed scale is `parseScale` in `lib/sheet-scale.ts`); the rock halo's Show, Distance and Fade are `lib/halo-props.ts`. Frames are Shift-clicked in the Sheet panel; the panel's list picks sheets and grids; frames, sheets and grids are picked only with their own kind. A setting may be greyed for a reason (`disabled`: greyed when every picked thing gives one), kept under its group's All fields… on the desktop (`more`), show what an empty text field follows (`placeholder`: a linked title field shows the notebook's words), and offer choices that follow the pick (`options(subjects)`: an unlisted scale as "1:N (custom)"). Every sheet change is one Rust door that reads the sheet fresh and changes one thing (`cave-wasm/src/sheets.rs`: `sheet_set_frame`, `sheet_set`, `sheet_set_title`, `sheet_grid_set_title`, `sheet_remove_frames`, `sheet_grid_set`, `sheet_remove_group`; the rules in `cave_sheet::sheetset`), one step in `sheets`; sheet JSON carries keys a newer version wrote (`extra`). The halo is three Settings (`halo`, `halo-reach`, `halo-fade`, `cave_draw::halo`), one step in `settings`; the first open of an editable cave with none copies the device's old values in once (`halo_adopt`, on no history). The Sheets tab's quick sheet stays a device setting.
```

- [ ] **Step 2: Handbook, Sheet.** In `apps/web/src/handbook/pages/sheet.md` replace

```markdown
## What can go wrong
```

with

```markdown
### Sheets of your own, viewframes and section grids

1. Click the sheet name at the top left of the **Sheet** panel to open the list: the **Quick sheet**, your own sheets, then each section grid with its sheets under it. Click one to show it. Its settings open in a tab on the ribbon (on a phone, in the settings strip).
2. A sheet of your own shows **Name**, **Paper** (**Paper**, **Portrait**, **Band for the title**) and **Title block**. Two sheets cannot share a name. Frames that filled the page fill the new paper; others keep their size and stay on it.
3. Click a viewframe on the sheet to change its **Scale** (or type one in **1:N**, such as `1:250` or `1" = 20 ft`), **Twist**, **Lock** and **Label**. **Shows** has a button for walls, the centreline, each Draw tab family, symbols and everything else: press one to hide or show that family through this frame. Shift-click more frames to change them together. A locked frame keeps its scale and twist.
4. A section grid's sheet shows the grid's settings: **Which** sections (**All sketched**, **By trip**, **Picked**), **Trip**, **Paper**, **Scale**, **Portrait**, what each cell shows, and its title block. Every change lays the grid out again; sheets you changed by hand are kept.
5. In **Title block**, a blue word is what the notebook fills in. Type over it to make it yours; clear it to follow the notebook again. **All fields…** has the rest.
6. Each sheet, frame and grid change is one step of the Sheet panel's **Undo**.

## What can go wrong
```

and in the table under "What can go wrong" add the rows

```markdown
| "another sheet is already called …" | Two sheets cannot share a name. | Choose another name. |
| Scale and Twist are greyed | The frame is locked. | Press **Lock** to unlock it. |
| "a scale must be between 1:10 and 1:100000" | The typed scale is too large or too small. | Type a scale in that range. |
```

- [ ] **Step 3: Handbook, Options.** In `apps/web/src/handbook/pages/options.md`, after the line that names **Rock halo**, add the sentence: `The rock halo is kept in the cave, so everyone who opens it sees the same halo; **Rock halo › Settings** changes its distance and fade (one step of Undo).` Run `cd apps/web && npm run test:handbook` → passes.

- [ ] **Step 4: All checks.**

```bash
export PATH=/opt/homebrew/opt/rustup/bin:$PATH
cargo fmt -p cave-sheet -p cave-draw -p cave-wasm --check
cargo clippy --all-targets -- -D warnings
cargo test
cargo build --target wasm32-unknown-unknown -p cave-id -p cave-store -p cave-log -p cave-geom -p cave-doc -p cave-survey -p cave-notebook -p cave-scans -p cave-pattern -p cave-snap -p cave-geo -p cave-oplog -p cave-shield -p cave-photo -p cave-depth -p cave-voice -p cave-team -p cave-fold -p cave-cloudwalls
python3 tools/make_code_index.py --check || python3 tools/make_code_index.py
wasm-pack build crates/cave-wasm --target web --out-dir "$PWD/apps/web/src/wasm" --out-name cave_wasm --dev
(cd apps/web && npx svelte-check && npm test)
```

Expected: everything passes; the museum test still passes (no format change); commit the index if the script rewrote it.

- [ ] **Step 5: Walk-through** (dev build `npm run dev`; Pitfall Cave, then Plumbline Pit; desktop width, then the `mobile` preset), ticking each:
  - a sheet with Main + Detail: both picked read VARIOUS Scale; lock Main and type `1:500` with both picked: only Detail changes and the hint says one locked frame kept its scale; Symbols off in Main only;
  - Twist 30 on Detail: its map turns about the frame's middle (the station at the middle stays);
  - a section cell: Lock, LRUD ticks, Station mark change it and Regenerate keeps its sheet (the hint said so); Scale, Twist, Grid read only;
  - section grid By trip → Picked (Pick stations' checklist starts with the shown stations) → All sketched; Cave name typed, then cleared back to the notebook's (blue); All fields… opens and closes (Escape, a click outside);
  - Delete grid, then Undo: the grid and its sheets come back in one step;
  - a sheet's paper ANSI B → ISO A4 portrait: every frame on the paper; Band off and on;
  - rename a sheet to another's name: refused, the field goes back; on the phone the message shows under the rows;
  - the halo changed on one browser and seen on another after sync (or after a sync file round trip); the Map, Profile and Cross Section redraw on each change;
  - the copy-in: set `haloReach` 15 in a browser's options, open a fresh cave: it has 15 m and the Settings Undo is empty; a second cave with its own halo keeps it;
  - Plumbline Pit: a sheet of the pit with a twisted detail and the halo at 20 m: nothing invents a bearing, the frame turns about its middle;
  - at 1440 px: a viewframe's Frame and Shows fit (Shows 4 × 2); a section grid's Title block folds into its button; a wider window folds nothing; the ribbon's height never changes;
  - phone width: a picked viewframe, grid, sheet and the halo each show the strip with their settings (greyed ones say why).

- [ ] **Step 6: Commit**

```bash
git add CLAUDE.md apps/web/src/handbook/pages/sheet.md apps/web/src/handbook/pages/options.md docs/CODE-INDEX.md
git commit -m "docs: viewframes, section grids, sheets and the rock halo on the property registry

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>"
```

---

## What can go wrong

- **Pieces 2 and 3 move the same lines.** `properties.ts` (`GROUPS`, `Prop`), `note-prop.ts`, `RegistryGroup`/`CommonProps` (refused text, segmented words, `date`/`team`/`multi` branches), `PickFacts` and its test's `none`, `togglePick`, `PhoneObjectSettings` and `Ribbon`'s `loadSubjects` call are all edited by the earlier pieces. Every web task re-reads first and applies the same change to the code as it reads; the fieldset wrap in Task 7 is the most fragile (it must close after the generic branch's whole `{#if}` chain).
- **`#[serde(flatten)]`** buffers each struct before reading it; numbers still arrive as `f64`. `merge` now compares after carrying the stored sheet's `extra`, so a sheet that differs only by a newer version's keys is not rewritten (tested).
- **Whole-sheet JSON** stays: two people editing the same sheet at the same moment can still lose one change (spec open point 1; the doors make the window as small as one engine call).
- **The halo copy-in runs in an effect** keyed on `docSerial`: a read-only cave refuses it and it is tried again after the next change; the device's own keys stay (other caves may need them).
- **Shows "Other"** is worked out at write time from the cave's map lines and the fill list, so a kind added later shows until the button is pressed again (accepted in decision 15).
- **Title field labels** are kept in TypeScript; `tests/properties.check.ts` reads `title.rs` and fails if the ids or linked flags drift.
- **All fields…** is `position: fixed`; an ancestor with a `transform` would misplace it (none today). Check it inside a folded group's popup.
- **Several frames picked** show grips on the last one picked only.

## Self-review against the spec

**Coverage.**
- What changes, Viewframe: Frame and Shows (Tasks 2, 3, 10), Actions (Task 8), section cell Lock, Shows, Info (Task 10). Section grid: Sections, Paper, Shows (Tasks 3, 11), Title block (Tasks 2, 3, 11), Actions (Task 8). Sheet: Name, Paper (Tasks 2, 3, 12), Title block (Task 11 props, used by sheets in Task 12), Actions (Task 8). Rock halo (Tasks 4, 9).
- Decisions 1 (kinds, tabs retire): Tasks 5, 9–12. 2: Task 10. 3: Task 11. 4: Task 12. 5: Tasks 4, 9. 6: nothing built (quick sheet untouched). 7 (groups): Task 5. 8 (ids, `PickKind` sheet): Tasks 8, 10. 9 (picking, own kind, list, empty paper, Escape): Tasks 10, 12. 10 (a grid's sheets pick the grid): Task 12 (`pickShown`). 11 (cells): Tasks 2, 10. 12 (locked, `disabled`, skip + hint): Tasks 2, 5, 7, 10. 13 (scale list + custom + `parseScale`, range): Tasks 2, 6, 10. 14 (twist wrap, about the middle): Task 2 (centre unchanged is what turning about the middle means), Task 10. 15 (Shows families): Tasks 8, 10. 16 (Label one, map frames): Task 10. 17 (frame actions, never the last frame): Tasks 2, 8. 18 (Which/Trip, first trip, Picked from shown): Task 11. 19 (one step, kept reported): Tasks 3, 11. 20 (twelve title props, four on the ribbon, `more`, linked placeholder, edit/relink, grid vs sheet): Tasks 2, 3, 5, 7, 11. 21 (Name one, empty/taken refused, field goes back): Tasks 2, 3, 12 (the going back is piece 2's). 22 (repaper): Task 2. 23 (sheet and grid actions, Delete sheet, Delete grid): Tasks 3, 8. 24 (scopes): Tasks 3, 4, 7, 8. 25 (three Settings, defaults, View tab and `view.halo` write the cave): Tasks 4, 9. 26 (copy-in once, editable, differs from defaults, no history, device keys kept): Tasks 4, 9. 27 (no format change, `extra` with round-trip test): Task 1. 28 (two rows, Shows 4 × 2, folding): Task 7, walk-through. 29 (phone: no screen of its own, strip works): Tasks 9–12.
- Engine tests: `edit_frame`, `repaper` (refit, moved inside, centres, band), `edit_sheet`, `remove_frames`, `set_title`, unknown keys (Tasks 1, 2); doors one step, Picked grid keeps stations on a paper change, grid title on every sheet and the kept settings, remove group leaves others (Task 3); halo defaults, clamping, convergence, adopt only when unset and on no history (Task 4).
- Web tests: every case of the spec's `tests/properties.check.ts` list (Tasks 9–12), `tests/ribbon-groups.check.ts` titles and actions (Task 8), `parseScale` (Task 6).

**Placeholders.** None: every code step has its code; the steps without code are by-hand checks that list what to look at, or edits described against the code pieces 2 and 3 will have changed.

**Names and types checked across tasks.** Rust: `SheetError` (with `BadNumber`, `UnknownField`, `NameTaken(String)`), `FrameEdit`, `SheetEdit`, `edit_frame`, `edit_sheet`, `repaper(before, def, filled)`, `remove_frames`, `set_title`, `RATIO_RANGE` (Task 2) are what `said`, `change_sheet` and the doors use (Task 3); `Halo`, `HALO_DEFAULT`, `halo`, `halo_is_set`, `set_halo_*` (Task 4) are what the doors call. Web: `FrameEdit`, `SheetEdit`, `GridPatch`, `HaloSettings` (engine.ts, Tasks 3, 4) are the IO types of `sheet-props.ts`/`halo-props.ts`; `engine.sheetSetFrame/sheetSet/sheetSetTitle/sheetGridSetTitle/setHalo` match `FrameIO`, `SheetIO`, `TitleIO`, `HaloIO`; `gridSet` (Task 11) matches `GridIO.sheetGridSet`; `FrameData`, `GridData`, `SheetData`, `HaloData` are filled by `loadSubjects` (Tasks 9–12) and read by `PickWhat`, `pick-facts.ts` and the props; `disabledWhy` (Task 5) is used by `RegistryGroup`, `CommonProps` and the tests; `PickFacts.frames/cells/grids/sheets/halo` and the nine new `ActionId`s (Task 8) are filled by `pick-facts.ts` and drawn by `PickActions`; the ten new engine calls are classified in `readonly.ts` (Tasks 3, 4).

**Spec points planned with a judgement call** (see the report): `repaper` takes the sheet as it was (`repaper(before, def, filled)`) because a mutated sheet no longer knows its old box; `SheetError` gains `BadNumber` (a twist that is not a number) and `UnknownField` (`set_title`), and `NameTaken` carries the typed name for the message; sheet names are compared ignoring case and end spaces (they would print alike); a section cell gets read-only Twist besides Scale and Grid (decision 11 lists Scale and Twist); `GridPatch` also takes `stations` (Picked starts from the shown stations); the title block's Location and Date use the short labels the spec names; Shows faces are short words (Walls, Centre, Lines, Passage, Geology, Notes, Symbols, Other) with the family name as the tooltip; choosing Picked does not open the checklist by itself (Pick stations does, as today's Pick button did); the halo's Undo is an `undo-settings` action; hand-moved furniture is not moved back by a paper change.
