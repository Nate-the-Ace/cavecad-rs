# Station Photos Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers-extended-cc:subagent-driven-development (recommended) or superpowers-extended-cc:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** A surveyor takes a photo on the phone at the station they stand at (or adds one on the desktop to the picked station); the photo is an object in the cave tied to that station, with caption, heading and tilt; its picture is a file in the package's `images/` folder; people see photos in a Photos panel and as camera marks on the Map.

**Architecture:** `Kind::Photo` and nine `Photo*` fields in `cave-doc` (a new kind is an entity; the cave file needs no change). A new wasm32-safe core crate, `crates/cave-photo`, holds the rules (station match by id or waiting label, declination, the checks of an add) and is exposed by a thin `cave-wasm/src/photos.rs`. In the web app, `lib/photo-files.ts` holds the browser-free rules (paths, words, camera aim from the orientation sensors), `lib/photos.svelte.ts` finds and keeps pictures where the cave keeps files (the local page store, the desktop cave folder's `images/`, the CaveCAD server's file route), the property registry gains the photo subject, and the UI is a Photos panel, a camera button on the phone, and camera marks on the Map.

**Tech Stack:** Rust 2024 (cave-doc, cave-photo, cave-wasm, cave-sqlite tests), wasm-bindgen, Svelte 5 runes, TypeScript checks under `node --experimental-strip-types`, Tauri 2 (desktop commands), node:test (server).

**User decisions (already made):**
- Photos tie to the current (standing) station and can be moved to another station later.
- A photo keeps a caption, plus heading and tilt when the phone can measure them.
- A Photos panel, plus camera markers on the Map with a toggle in the Map menu.
- Free users and members both get photos.
- The original file is kept as taken; 25 MB cap.

---

## Deviations from spec

1. **Picture identity lives on the photo entity too** (`PhotoSha`, `PhotoSize`, two fields beyond the spec's seven), as `LidarSha`/`LidarSize` do. The web app's file image does not carry `asset_checks` (`apps/web/src/lib/cavedb.ts` only notes that table when a file already has rows), so the browser could not record or read the check. Native files still record it (`cave-sqlite` test, Task 3); the browser checks a picture against `PhotoSha`/`PhotoSize`.
2. **cave-wasm has no LiDAR doors** to copy; the photo doors follow the Scans doors (`DOC` + `record_edit`) in a new module `cave-wasm/src/photos.rs`. cave-wasm has no list of scopes, so `photos` is added to `Scope` in `engine.ts` only.
3. **Phone: Photos is a third view of the Notebook tab** (beside Notebook and Stations), not a sixth top tab: the top row is built to fit exactly five pills on a 375pt iPhone (`PhoneShell.svelte`).
4. **A photo's caption is its Note** in the property registry: every object has exactly one Note (`note-prop.ts`, `applies: () => true`), so a separate Caption would be the same setting twice. The station is `photo.station` in a new `Photo` group.
5. **No bearing is kept when the camera is more than 80° from level** (rule in `cave-photo::add`), so a photo down a pitch keeps its tilt and never an invented bearing.
6. **Which trip's declination:** the trip of the first leg (by `ShotOrder`, then id) arriving at the photo's station, else the first leaving it; a leg's own `ShotDeclination` wins over its trip's.
7. **Server caves reuse the scan-file route** (`/api/caves/:cave/scans?path=images/<id>.<ext>`); the server learns HEIC/HEIF (Task 7). The scan list the server returns is split into scan pages and photos by path shape.
8. **Desktop:** new `write_photo`/`read_photo` commands, because `write_scan`/`read_scan` refuse HEIC (and must keep doing so: the Scans panel lists that folder). A browser-picked cave folder (a handle, not a path) keeps photos in the browser store only. The handoff plan's Task 5 `write_package` can call `files::write_photo` for `images/`.
9. **A Handbook page `photos`** is added: `tests/handbook.check.ts` requires one for every panel, and `tests/capabilities.check.ts` requires the panel and page to be classified (`FREE_PANELS`, `FREE_HANDBOOK`).
10. **Store key collision (ruling asked for):** photos are kept at `images/<photo id>.<ext>` and LiDAR shots at `lidar/<shot id>.cvcap` in the local page store, and scan pages keep their current paths. What a key is, is decided by its **shape**: `images/` + a 26-character Crockford id + a photo extension is a photo; `lidar/` + a Capture shot id + `.cvcap` is a LiDAR shot; anything else is a scan page. A scan page whose own path has one of those two shapes (a scans sub-folder named `images` holding a file named exactly like a photo id) is stored under a reserved `scans/` prefix, and any stored key starting with `scans/` is that scan page with the prefix taken off. Existing stores need no migration (a scan page kept today at `images/foo.jpg` is not photo-shaped, so it stays a scan page). Functions: `storeKind`, `scanStoreKey`, `scanPathOfKey` in `local-pages.ts` (Task 6). **Effect on the handoff plan:** its `storePathOf('scans/x')` must return `scanStoreKey(x)` (not plain `x`) and `packagePathOf` must use `scanPathOfKey`.
11. **Removing a photo leaves its picture** in the package; nothing tidies the package yet (the spec's "until the cave is tidied" has no tidy step to hook into).

---

## File structure

| File | Job |
| --- | --- |
| Modify `crates/cave-doc/src/field.rs` | `Kind::Photo` and the nine `Photo*` fields with kinds and value types. |
| Modify `crates/cave-doc/tests/field-names.lock` | The nine new permanent field names. |
| Modify `crates/cave-doc/tests/convergence.rs` | Photo edits merged in any order give one document. |
| Create `crates/cave-photo/Cargo.toml` | The new core crate. |
| Create `crates/cave-photo/src/lib.rs` | Photo rules: add (checks), move, caption, remove, station match, declination, display heading, `PhotoInfo` list; unit tests. |
| Modify `CLAUDE.md` | `-p cave-photo` on the wasm32 build line; one sentence on photos in the cave-file section. |
| Modify `crates/cave-sqlite/Cargo.toml` | Dev-dependency on `cave-photo`. |
| Create `crates/cave-sqlite/tests/photos.rs` | Photos survive the v2 file; pictures are checked, never stored. |
| Modify `crates/cave-wasm/Cargo.toml` | Dependency on `cave-photo`. |
| Create `crates/cave-wasm/src/photos.rs` | Doors `photo_list`, `photo_add`, `photo_move`, `photo_set_caption`, `photo_remove`; tests. |
| Modify `crates/cave-wasm/src/lib.rs` | `mod photos;`. |
| Modify `docs/CODE-INDEX.md` | Regenerated. |
| Modify `apps/web/src/lib/engine.ts` | `Scope` gains `photos`; `PhotoInfo`, `NewPhoto`; engine methods. |
| Modify `apps/web/src/lib/readonly.ts` | The new methods classified as reads or writes. |
| Create `apps/web/src/lib/photo-files.ts` | Browser-free photo rules: paths, extensions, size, words, camera aim, counts, grouping, SHA-256. |
| Create `apps/web/tests/photos.check.ts` | Checks for `photo-files.ts` (and later `photo-mark.ts`). |
| Modify `apps/web/package.json` | `test:photos` script and chain. |
| Modify `apps/web/src/lib/local-pages.ts` | Store-key kinds (`storeKind`, `scanStoreKey`, `scanPathOfKey`); cap wording covers photos. |
| Modify `apps/web/tests/localpages.check.ts` | `images/` and `lidar/` keys accepted, unsafe ones refused, collision rule. |
| Modify `apps/web/src/lib/scans.svelte.ts` | Scan pages go through `scanStoreKey`/`scanPathOfKey`; photo and LiDAR keys never listed as pages. |
| Modify `apps/web/src/lib/cave-pages.svelte.ts` | `cannotAdd(what)`, `pages.photos`, `putPage`. |
| Modify `apps/server/src/scans.ts` | HEIC/HEIF accepted. |
| Modify `apps/server/tests/scans.test.ts` | Photo path accepted. |
| Modify `apps/desktop/src-tauri/src/files.rs` | `write_photo`, `read_photo` (photo extensions, HEIC included); tests. |
| Modify `apps/desktop/src-tauri/src/lib.rs` | `write_photo`, `read_photo` commands registered. |
| Modify `apps/web/src/lib/desktop.ts` | `writePhotoNative`, `readPhotoNative`. |
| Modify `apps/web/src/lib/cavefolder.svelte.ts` | `homeImagesPath`. |
| Create `apps/web/src/lib/photos.svelte.ts` | The open cave's photos: list, pictures found and checked, `addPhotos`, pending pictures. |
| Modify `apps/web/src/App.svelte` | `startPhotos()` at start-up. |
| Modify `apps/web/src/lib/properties.ts` | `SubjectType` gains `photo`; `GROUPS` gains `Photo`. |
| Modify `apps/web/src/lib/note-prop.ts` | A photo's Note is its caption. |
| Create `apps/web/src/lib/photo-props.ts` | The `photo.station` property (engine-free). |
| Modify `apps/web/src/lib/property-defs.ts` | `PhotoSubject`, `loadSubjects({photos})`, photo properties in `PROPERTIES`. |
| Modify `apps/web/tests/properties.check.ts` | Caption and station cases. |
| Modify `apps/web/src/lib/cave.svelte.ts` | `PickKind` gains `photo` (multi). |
| Create `apps/web/src/components/PhotoTab.svelte` | Ribbon tab for picked photos, from the registry. |
| Modify `apps/web/src/lib/inspectors.ts` | `photo` inspector. |
| Modify `apps/web/src/components/Ribbon.svelte` | Photos in the several-picks subjects. |
| Modify `apps/web/src/components/PhoneObjectSettings.svelte` | Photos in the phone's settings strip. |
| Create `apps/web/src/panels/PhotosPanel.svelte` | The Photos panel. |
| Modify `apps/web/src/lib/workspace.svelte.ts` | `photos` in `PANELS`. |
| Modify `apps/web/src/lib/capabilities.ts` | `photos` in `FREE_PANELS` and `FREE_HANDBOOK`. |
| Modify `apps/web/src/lib/phone.svelte.ts` | `NotebookView` gains `photos`; `PANEL_TO_TAB.photos`. |
| Modify `apps/web/src/components/PhoneNotebook.svelte` | Third segment: Photos. |
| Create `apps/web/src/handbook/pages/photos.md` | Handbook page. |
| Modify `apps/web/src/handbook/index.json` | Page entry. |
| Create `apps/web/src/handbook/shots/photos.png` | Screenshot (tool-made). |
| Modify `apps/web/src/handbook/shots.json` | Its source hash (tool-made). |
| Create `apps/web/src/components/CameraButton.svelte` | The phone's take / pick photo buttons with the camera's aim. |
| Modify `apps/web/src/panels/SurveyPanel.svelte` | Camera button in the phone bar. |
| Modify `apps/web/src/components/PhoneSketch.svelte` | Camera button in the bar's free `.tools`. |
| Create `apps/web/src/lib/viewport/photo-mark.ts` | Camera mark: offset, hit test, drawing. |
| Modify `apps/web/src/lib/viewport/cave-view.ts` | Draw marks; `setPhotoMarks`, `photoMarkAt`. |
| Modify `apps/web/src/components/Viewport3D.svelte` | Marks fed from the engine; click on a mark; Map menu > Survey > Photos. |

---

### Task 1: Kind::Photo and its fields in cave-doc

**Goal:** The cave knows a new kind of authored object, `Photo`, with nine permanent fields, and photo edits merge in any order.

**Files:**
- Modify: `crates/cave-doc/src/field.rs` (enum `Kind` at its end after `Setting`; enum `Field` at its end after `TextRotation`; `Field::meta` match)
- Modify: `crates/cave-doc/tests/field-names.lock` (append nine lines)
- Modify: `crates/cave-doc/tests/convergence.rs` (new generator and test)
- Modify: `docs/CODE-INDEX.md` (regenerated)
- Test: `crates/cave-doc/tests/convergence.rs`, `crates/cave-doc/tests/field_names.rs`

**Acceptance Criteria:**
- [ ] `Kind::Photo` exists; `Field::PhotoStation.kind() == Kind::Photo` and its value type is `Ref`.
- [ ] `field-names.lock` ends with the nine `Photo*` lines, and `cargo test -p cave-doc --test field_names` passes.
- [ ] `photo_edits_in_any_order_give_the_same_document` passes for 40 seeds.
- [ ] `cargo clippy -p cave-doc --all-targets -- -D warnings` and `cargo fmt -p cave-doc --check` are clean.

**Verify:** `export PATH=/opt/homebrew/opt/rustup/bin:$PATH && cargo test -p cave-doc` → all tests pass, including `photo_edits_in_any_order_give_the_same_document`

**Steps:**

- [ ] **Step 1: Write the failing convergence test.** Append to `crates/cave-doc/tests/convergence.rs`:

```rust
/// Three editors edit photos on their own copies: create, remove, caption, move to a station, clear the waiting label,
/// set the heading.
fn random_photo_ops(seed: u64) -> Vec<Op> {
    let mut rng = Rng(seed);
    let mut ids = SeqIds::new(11);
    let photos: Vec<Id> = (0..4).map(|_| ids.next_id()).collect();
    let stations: Vec<Id> = (0..3).map(|_| ids.next_id()).collect();
    let mut all = Vec::new();
    for actor in 1..=3 {
        let mut d = Document::new(ActorId(actor));
        for _ in 0..25 {
            let id = photos[rng.below(photos.len())];
            let action = match rng.below(6) {
                0 => Action::Create {
                    id,
                    kind: Kind::Photo,
                },
                1 => Action::Remove {
                    id,
                    kind: Kind::Photo,
                },
                2 => Action::Set {
                    id,
                    field: Field::PhotoCaption,
                    value: Value::Text(format!("c{}", rng.below(5))),
                },
                3 => Action::Set {
                    id,
                    field: Field::PhotoStation,
                    value: Value::Ref(Some(stations[rng.below(stations.len())])),
                },
                4 => Action::Set {
                    id,
                    field: Field::PhotoStationLabel,
                    value: Value::Text(String::new()),
                },
                _ => Action::Set {
                    id,
                    field: Field::PhotoHeading,
                    value: Value::Number(Some(rng.below(360) as f64)),
                },
            };
            all.extend(d.edit(vec![action]).unwrap().ops);
        }
    }
    all
}

#[test]
fn photo_edits_in_any_order_give_the_same_document() {
    for seed in 1..=40u64 {
        let ops = random_photo_ops(seed);
        let mut rng = Rng(seed * 104_729);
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
    assert_eq!(Field::PhotoStation.kind(), Kind::Photo);
    assert_eq!(Field::PhotoStation.value_type(), cave_doc::ValueType::Ref);
}
```

- [ ] **Step 2: Run it and see it fail.** `export PATH=/opt/homebrew/opt/rustup/bin:$PATH && cargo test -p cave-doc --test convergence` → compile error: `no variant or associated item named 'Photo' found for enum 'Kind'`.

- [ ] **Step 3: Add the kind.** In `crates/cave-doc/src/field.rs`, enum `Kind`, after the `Setting,` variant (last one) add:

```rust
    /// A station photo: a picture in the package's `images/` folder, tied to a station (by id, or by a typed label while
    /// the station does not exist yet). Like a scan page it is an entry that references a file: the picture is never in
    /// the cave file.
    Photo,
```

- [ ] **Step 4: Add the fields.** In enum `Field`, after the last variant `TextRotation,` add:

```rust
    /// Where the photo's picture is in the package, relative to it: `images/<photo id>.<ext>` (the extension of the file
    /// taken).
    PhotoPath,
    /// The station the photo is tied to, by id. Empty while it waits for a station that does not exist yet.
    PhotoStation,
    /// The station label typed when the photo was taken before its station existed: the photo is matched by this label
    /// (case and spaces ignored, first in survey order) until it is moved, which clears it.
    PhotoStationLabel,
    /// The caption (optional).
    PhotoCaption,
    /// Where the camera pointed, degrees magnetic, as the phone measured it; `None` when not measured. Shown with the
    /// trip's declination added.
    PhotoHeading,
    /// Degrees above (+) or below (-) level the camera pointed; `None` when not measured.
    PhotoTilt,
    /// When it was taken (ISO 8601, from the phone or the file). Display only: never orders anything.
    PhotoTakenAt,
    /// SHA-256 (lowercase hex) of the picture when it was added: what tells the right file from a changed one.
    PhotoSha,
    /// The picture's size in bytes when it was added.
    PhotoSize,
```

In `Field::meta`, after the line `TextRotation => (K::Text, V::Number),` add:

```rust
            PhotoPath | PhotoStationLabel | PhotoCaption | PhotoTakenAt | PhotoSha => {
                (K::Photo, V::Text)
            }
            PhotoStation => (K::Photo, V::Ref),
            PhotoHeading | PhotoTilt | PhotoSize => (K::Photo, V::Number),
```

- [ ] **Step 5: See the lock test ask for the names, then add them.** `export PATH=/opt/homebrew/opt/rustup/bin:$PATH && cargo test -p cave-doc --test field_names` → FAIL: `add these lines to crates/cave-doc/tests/field-names.lock`. Then `FIELD_LOCK_ADD=1 cargo test -p cave-doc --test field_names` and confirm the file now ends with exactly:

```
PhotoPath Photo Text
PhotoStation Photo Ref
PhotoStationLabel Photo Text
PhotoCaption Photo Text
PhotoHeading Photo Number
PhotoTilt Photo Number
PhotoTakenAt Photo Text
PhotoSha Photo Text
PhotoSize Photo Number
```

- [ ] **Step 6: Run everything for the crate.** `export PATH=/opt/homebrew/opt/rustup/bin:$PATH && cargo test -p cave-doc && cargo fmt -p cave-doc --check && cargo clippy -p cave-doc --all-targets -- -D warnings && python3 tools/make_code_index.py` → tests pass, fmt and clippy silent, index rewritten.

- [ ] **Step 7: Commit.**

```bash
git add crates/cave-doc/src/field.rs crates/cave-doc/tests/field-names.lock crates/cave-doc/tests/convergence.rs docs/CODE-INDEX.md
git commit -m "cave-doc: Kind::Photo and its fields (station photos)" -m "Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>"
```

---

### Task 2: cave-photo crate rules with tests

**Goal:** A wasm32-safe crate holds every photo rule: what an add writes and refuses, moving, captioning, removing, which station a photo is at (by id; by waiting label in survey order), the declination at a station, the heading shown, and the list the app draws.

**Files:**
- Create: `crates/cave-photo/Cargo.toml`
- Create: `crates/cave-photo/src/lib.rs`
- Modify: `CLAUDE.md` (wasm32 build line; cave-file paragraph)
- Modify: `docs/CODE-INDEX.md` (regenerated)
- Test: `crates/cave-photo/src/lib.rs` (`mod tests`)

**Acceptance Criteria:**
- [ ] A photo with `PhotoStation` follows that station's id through a rename and is never matched by label.
- [ ] A photo with only a label waits (`unplaced`) and lands when a station with that label appears, without any write; a label tie goes to the first station in survey order.
- [ ] `move_to` sets `PhotoStation` and clears `PhotoStationLabel`; it is empty when nothing changes.
- [ ] `display_heading(Some(358), Some(4)) == Some(2)`; a missing heading stays missing; `declination_at` reads the arriving leg's trip.
- [ ] An add with tilt beyond ±80° keeps the tilt and stores no heading.
- [ ] `add` refuses a bad type, more than 25 MB, a bad SHA-256, no station, and an id that is not a station.
- [ ] Two devices editing one photo (caption on one, move on the other) agree after exchanging ops.
- [ ] `cargo build --target wasm32-unknown-unknown -p cave-photo` succeeds; fmt and clippy clean.

**Verify:** `export PATH=/opt/homebrew/opt/rustup/bin:$PATH && cargo test -p cave-photo` → `test result: ok. 9 passed`

**Steps:**

- [ ] **Step 1: Read the checklist.** Read "Standing considerations" in `docs/DESIGN.md` (required before adding a crate). The crate keeps to it: stable ids, edits as actions, no clock, no files.

- [ ] **Step 2: Create the crate with its tests first.** `crates/cave-photo/Cargo.toml`:

```toml
[package]
name = "cave-photo"
edition.workspace = true
version.workspace = true
publish.workspace = true

[lints]
workspace = true

[dependencies]
cave-doc = { path = "../cave-doc" }
cave-id = { path = "../cave-id" }
cave-lidar = { path = "../cave-lidar" }
serde = { version = "1", features = ["derive"] }

[dev-dependencies]
cave-fixture = { path = "../cave-fixture" }
cave-folder = { path = "../cave-folder" }
```

Create `crates/cave-photo/src/lib.rs` with only the module doc, `use` lines and the test module below (the functions do not exist yet):

```rust
//! Station photos (filled in by Step 4).

#[cfg(test)]
mod tests {
    use super::*;
    use cave_doc::{Action, ActorId, Document, Field, Kind, Value};
    use cave_id::Id;
    use cave_lidar::survey_order;

    fn cave() -> Document {
        let path = format!(
            "{}/../cave-survey/tests/golden/PlumblinePit.json",
            env!("CARGO_MANIFEST_DIR")
        );
        cave_fixture::from_shot_list(&std::fs::read_to_string(path).unwrap(), ActorId(1)).unwrap()
    }

    /// Applies actions as one edit (nothing when there are none).
    macro_rules! go {
        ($doc:ident, $actions:expr $(,)?) => {{
            let actions: Vec<Action> = $actions;
            if !actions.is_empty() {
                $doc.edit(actions).unwrap();
            }
        }};
    }

    fn station(doc: &Document, label: &str) -> Id {
        survey_order(doc)
            .into_iter()
            .find(|(_, l)| l == label)
            .unwrap()
            .0
    }

    fn at(station: Option<Id>, label: &str) -> NewPhoto {
        NewPhoto {
            ext: "jpg".into(),
            sha: "ab".repeat(32),
            size: 1000,
            station,
            label: label.into(),
            ..NewPhoto::default()
        }
    }

    #[test]
    fn a_photo_follows_its_station_by_id_not_its_label() {
        let mut doc = cave();
        let a2 = station(&doc, "A2");
        let p = Id::from_name("photo-id");
        go!(doc, add(&doc, p, &at(Some(a2), "ignored")).unwrap());
        assert_eq!(
            doc.entity(p).unwrap().text(Field::PhotoStationLabel),
            "",
            "a photo with a station keeps no label"
        );
        go!(
            doc,
            vec![Action::Set {
                id: a2,
                field: Field::StationLabel,
                value: Value::Text("renamed".into())
            }]
        );
        let r = Resolver::new(&doc);
        assert_eq!(r.station_of(p), Some(a2));
        assert_eq!(r.photos_at(a2), vec![p]);
        assert_eq!(r.info(p).unwrap().station_label, "renamed");
    }

    #[test]
    fn a_waiting_photo_lands_when_its_labelled_station_appears() {
        let mut doc = cave();
        let p = Id::from_name("photo-wait");
        go!(doc, add(&doc, p, &at(None, " Z Z 9 ")).unwrap());
        assert_eq!(Resolver::new(&doc).unplaced(), vec![p], "no station ZZ9 yet: waiting");
        let info = Resolver::new(&doc).info(p).unwrap();
        assert!(info.waiting && info.station.is_none());
        assert_eq!(info.station_label, "Z Z 9");
        let a4 = station(&doc, "A4");
        let zz9 = Id::from_name("test-zz9");
        let leg = Id::from_name("test-leg");
        go!(
            doc,
            vec![
                Action::Create { id: zz9, kind: Kind::Station },
                Action::Set { id: zz9, field: Field::StationLabel, value: Value::Text("zz9".into()) },
                Action::Create { id: leg, kind: Kind::Shot },
                Action::Set { id: leg, field: Field::ShotFrom, value: Value::Ref(Some(a4)) },
                Action::Set { id: leg, field: Field::ShotTo, value: Value::Ref(Some(zz9)) },
                Action::Set { id: leg, field: Field::ShotDistance, value: Value::Number(Some(5.0)) },
                Action::Set { id: leg, field: Field::ShotAzimuth, value: Value::Number(Some(90.0)) },
                Action::Set { id: leg, field: Field::ShotInclination, value: Value::Number(Some(0.0)) },
            ]
        );
        assert_eq!(
            Resolver::new(&doc).station_of(p),
            Some(zz9),
            "case and spaces ignored; derived, nothing was written"
        );
        assert_eq!(doc.entity(p).unwrap().reference(Field::PhotoStation), None);
    }

    #[test]
    fn a_label_tie_goes_to_the_first_station_in_survey_order() {
        let mut doc = cave();
        let order = survey_order(&doc);
        let (first, second) = (order[0].0, order[1].0);
        go!(
            doc,
            vec![
                Action::Set { id: first, field: Field::StationLabel, value: Value::Text("DUP".into()) },
                Action::Set { id: second, field: Field::StationLabel, value: Value::Text("dup".into()) },
            ]
        );
        let p = Id::from_name("photo-tie");
        go!(doc, add(&doc, p, &at(None, " Dup ")).unwrap());
        assert_eq!(Resolver::new(&doc).station_of(p), Some(first));
        assert_eq!(Resolver::new(&doc).by_label("dUP"), Some(first));
    }

    #[test]
    fn moving_a_photo_ties_it_to_the_station_and_clears_the_waiting_label() {
        let mut doc = cave();
        let a4 = station(&doc, "A4");
        let p = Id::from_name("photo-move");
        go!(doc, add(&doc, p, &at(None, "not yet")).unwrap());
        go!(doc, move_to(&doc, &[p], a4).unwrap());
        let e = doc.entity(p).unwrap();
        assert_eq!(
            (e.reference(Field::PhotoStation), e.text(Field::PhotoStationLabel)),
            (Some(a4), String::new())
        );
        assert_eq!(Resolver::new(&doc).station_of(p), Some(a4));
        assert!(move_to(&doc, &[p], a4).unwrap().is_empty(), "already there: nothing to do");
        go!(doc, set_caption(&doc, p, "  the squeeze ").unwrap());
        assert_eq!(doc.entity(p).unwrap().text(Field::PhotoCaption), "the squeeze");
        go!(doc, remove(&doc, &[p]).unwrap());
        assert!(doc.entity(p).is_none());
        assert_eq!(move_to(&doc, &[p], a4), Err(PhotoError::NotAPhoto));
    }

    #[test]
    fn the_heading_shown_adds_the_trips_declination_and_a_missing_one_stays_missing() {
        let mut doc = cave();
        let a2 = station(&doc, "A2");
        let trip = Id::from_name("test-trip");
        let mut acts = vec![
            Action::Create { id: trip, kind: Kind::Trip },
            Action::Set { id: trip, field: Field::TripDeclination, value: Value::Number(Some(4.0)) },
        ];
        for leg in doc.ids_of(Kind::Shot) {
            let e = doc.entity(leg).unwrap();
            if e.reference(Field::ShotTo) == Some(a2) || e.reference(Field::ShotFrom) == Some(a2) {
                acts.push(Action::Set { id: leg, field: Field::ShotTrip, value: Value::Ref(Some(trip)) });
                acts.push(Action::Set { id: leg, field: Field::ShotDeclination, value: Value::Number(None) });
            }
        }
        go!(doc, acts);
        assert_eq!(declination_at(&doc, a2), Some(4.0));
        assert_eq!(display_heading(Some(358.0), Some(4.0)), Some(2.0));
        assert_eq!(display_heading(Some(10.0), None), Some(10.0));
        assert_eq!(display_heading(None, Some(4.0)), None);
        let p = Id::from_name("photo-dec");
        go!(
            doc,
            add(&doc, p, &NewPhoto { heading: Some(358.0), tilt: Some(-5.0), ..at(Some(a2), "") }).unwrap()
        );
        let info = Resolver::new(&doc).info(p).unwrap();
        assert_eq!(
            (info.heading, info.shown_heading, info.tilt),
            (Some(358.0), Some(2.0), Some(-5.0))
        );
    }

    #[test]
    fn a_photo_down_a_pitch_keeps_its_tilt_and_never_an_invented_bearing() {
        let mut doc = cave();
        let a3 = station(&doc, "A3");
        let p = Id::from_name("photo-pitch");
        go!(
            doc,
            add(&doc, p, &NewPhoto { heading: Some(120.0), tilt: Some(-88.0), ..at(Some(a3), "") }).unwrap()
        );
        let info = Resolver::new(&doc).info(p).unwrap();
        assert_eq!((info.heading, info.shown_heading, info.tilt), (None, None, Some(-88.0)));
        let q = Id::from_name("photo-nosensor");
        go!(doc, add(&doc, q, &at(Some(a3), "")).unwrap());
        let info = Resolver::new(&doc).info(q).unwrap();
        assert_eq!((info.heading, info.tilt), (None, None), "no sensor: nothing measured, nothing invented");
    }

    #[test]
    fn an_add_is_checked() {
        let doc = cave();
        let a1 = station(&doc, "A1");
        let id = Id::from_name("photo-bad");
        assert_eq!(add(&doc, id, &NewPhoto { ext: "gif".into(), ..at(Some(a1), "") }), Err(PhotoError::BadType));
        assert_eq!(add(&doc, id, &NewPhoto { size: MAX_BYTES + 1, ..at(Some(a1), "") }), Err(PhotoError::TooBig));
        assert_eq!(add(&doc, id, &NewPhoto { sha: "XYZ".into(), ..at(Some(a1), "") }), Err(PhotoError::BadSha));
        assert_eq!(add(&doc, id, &at(None, "  ")), Err(PhotoError::NoStation));
        assert_eq!(add(&doc, id, &at(Some(id), "")), Err(PhotoError::NotAStation));
        let ok = add(&doc, id, &NewPhoto { ext: "HEIC".into(), ..at(Some(a1), "") }).unwrap();
        assert!(ok.contains(&Action::Set {
            id,
            field: Field::PhotoPath,
            value: Value::Text(format!("images/{id}.heic"))
        }));
        assert_eq!(FOLDER, cave_folder::IMAGES);
        assert_eq!(extension_of("IMG_0042.HEIC").as_deref(), Some("heic"));
        assert_eq!(extension_of("notes.txt"), None);
    }

    #[test]
    fn two_devices_editing_one_photo_agree() {
        let base = cave();
        let (a2, a3) = (station(&base, "A2"), station(&base, "A3"));
        let mut a = Document::from_json(&base.to_json(), ActorId(10)).unwrap();
        let mut b = Document::from_json(&base.to_json(), ActorId(20)).unwrap();
        let p = Id::from_name("photo-merge");
        go!(a, add(&a, p, &at(Some(a2), "")).unwrap());
        for op in a.take_outbox() {
            b.apply(&op).unwrap();
        }
        go!(a, set_caption(&a, p, "squeeze").unwrap());
        go!(b, move_to(&b, &[p], a3).unwrap());
        let (oa, ob) = (a.take_outbox(), b.take_outbox());
        for op in &ob {
            a.apply(op).unwrap();
        }
        for op in &oa {
            b.apply(op).unwrap();
        }
        assert_eq!(a, b);
        let r = Resolver::new(&a);
        assert_eq!(r.station_of(p), Some(a3));
        assert_eq!(r.info(p).unwrap().caption, "squeeze");
    }

    #[test]
    fn the_list_goes_by_station_in_survey_order_then_waiting_photos() {
        let mut doc = cave();
        let (a1, a3) = (station(&doc, "A1"), station(&doc, "A3"));
        let (p1, p2, p3) = (Id::from_name("l1"), Id::from_name("l2"), Id::from_name("l3"));
        go!(doc, add(&doc, p1, &at(None, "later")).unwrap());
        go!(doc, add(&doc, p2, &at(Some(a3), "")).unwrap());
        go!(doc, add(&doc, p3, &at(Some(a1), "")).unwrap());
        let ids: Vec<String> = Resolver::new(&doc).list().into_iter().map(|i| i.id).collect();
        assert_eq!(ids, vec![p3.to_string(), p2.to_string(), p1.to_string()]);
    }
}
```

- [ ] **Step 3: Run and see it fail.** `export PATH=/opt/homebrew/opt/rustup/bin:$PATH && cargo test -p cave-photo` → compile errors: `cannot find function 'add'`, `cannot find struct 'NewPhoto'`, ….

- [ ] **Step 4: Write the crate.** Replace the first line of `crates/cave-photo/src/lib.rs` (`//! Station photos (filled in by Step 4).`) with:

```rust
//! Station photos: a photo is an entry in the cave (a stable id, the path of its picture in the package's `images/`
//! folder, the picture's size and SHA-256, and what the phone measured), tied to a station. The picture itself is never
//! in the cave file: a missing or changed picture is a status, not damage. Pure rules, no file or clock access.
//!
//! **Which station a photo is at follows the LiDAR rule** (`cave-lidar`):
//! - a photo with `PhotoStation` is matched by that id only, never by a label;
//! - a photo with only `PhotoStationLabel` (taken before its station existed) is matched by that label, ignoring case
//!   and spaces, and the first station in survey order wins a tie;
//! - that match is derived each time and never written back, so the photo lands as soon as the station exists.
//!
//! Moving a photo sets `PhotoStation` and clears `PhotoStationLabel`. The heading people see is the stored magnetic
//! heading plus the declination at the station, worked out when shown; a missing heading stays missing (a pitch has no
//! bearing, and nothing may invent one).

use cave_doc::{Action, Document, Entity, Field, Kind, Value};
use cave_id::Id;
use cave_lidar::{label_key, survey_order};
use serde::Serialize;
use std::collections::HashMap;

/// The package folder photos are kept in (`cave-folder`'s `IMAGES`).
pub const FOLDER: &str = "images";
/// The largest picture kept, in bytes (the same as a scan page).
pub const MAX_BYTES: u64 = 25 * 1024 * 1024;
/// The picture types a photo may be, by extension (lower case).
pub const EXTENSIONS: [&str; 6] = ["jpg", "jpeg", "png", "heic", "heif", "webp"];
/// A heading is kept only while the camera points within this many degrees of level: straight up or down has no bearing.
pub const MAX_TILT_FOR_HEADING: f64 = 80.0;

/// Why a photo edit was refused.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PhotoError {
    /// The picture is not one of [`EXTENSIONS`].
    BadType,
    /// The picture is larger than [`MAX_BYTES`].
    TooBig,
    /// The SHA-256 is not 64 lower-case hex characters.
    BadSha,
    /// Neither a station nor a station label was given.
    NoStation,
    /// No such station in the cave.
    NotAStation,
    /// No such photo in the cave.
    NotAPhoto,
}

impl std::fmt::Display for PhotoError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            PhotoError::BadType => "that is not a photo (JPEG, PNG, HEIC or WebP)",
            PhotoError::TooBig => "the photo is over 25 MB",
            PhotoError::BadSha => "the photo's fingerprint is not valid",
            PhotoError::NoStation => "a photo needs a station",
            PhotoError::NotAStation => "no such station",
            PhotoError::NotAPhoto => "no such photo",
        })
    }
}

impl std::error::Error for PhotoError {}

/// The photo extension a file name or path ends in, lower case (`IMG_1.HEIC` gives `heic`); `None` for any other file.
pub fn extension_of(name: &str) -> Option<String> {
    let ext = name.rsplit_once('.')?.1.to_ascii_lowercase();
    EXTENSIONS.contains(&ext.as_str()).then_some(ext)
}

/// Where a photo's picture is, relative to the package folder: `images/<photo id>.<ext>`.
pub fn path_of(photo: Id, ext: &str) -> String {
    format!("{FOLDER}/{photo}.{}", ext.to_ascii_lowercase())
}

/// What is known about a photo when it is added.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct NewPhoto {
    /// The picture's extension (`jpg`, `heic`, ...).
    pub ext: String,
    /// SHA-256 of the picture, lower-case hex.
    pub sha: String,
    /// Its size in bytes.
    pub size: u64,
    /// The station it is tied to, when the cave has it.
    pub station: Option<Id>,
    /// The station's label as typed, kept only when `station` is `None` (taken before the station existed).
    pub label: String,
    /// The caption (may be empty).
    pub caption: String,
    /// Degrees magnetic, as measured.
    pub heading: Option<f64>,
    /// Degrees above (+) or below (-) level.
    pub tilt: Option<f64>,
    /// When it was taken (ISO 8601); display only.
    pub taken_at: String,
}

fn station_entity(doc: &Document, s: Id) -> Result<&Entity, PhotoError> {
    doc.entity(s)
        .filter(|e| e.kind() == Kind::Station)
        .ok_or(PhotoError::NotAStation)
}

fn photo_entity(doc: &Document, p: Id) -> Result<&Entity, PhotoError> {
    doc.entity(p)
        .filter(|e| e.kind() == Kind::Photo)
        .ok_or(PhotoError::NotAPhoto)
}

fn set(id: Id, field: Field, value: Value) -> Action {
    Action::Set { id, field, value }
}

/// The actions that add the photo `photo` (an id from the app's id source): its object, the path of its picture, the
/// picture's identity, its station (by id, or by the typed label while the cave lacks it) and what the phone measured.
/// A tilt beyond [`MAX_TILT_FOR_HEADING`] keeps no heading.
pub fn add(doc: &Document, photo: Id, p: &NewPhoto) -> Result<Vec<Action>, PhotoError> {
    let ext = p.ext.to_ascii_lowercase();
    if !EXTENSIONS.contains(&ext.as_str()) {
        return Err(PhotoError::BadType);
    }
    if p.size > MAX_BYTES {
        return Err(PhotoError::TooBig);
    }
    if p.sha.len() != 64 || !p.sha.chars().all(|c| c.is_ascii_digit() || ('a'..='f').contains(&c)) {
        return Err(PhotoError::BadSha);
    }
    if let Some(s) = p.station {
        station_entity(doc, s)?;
    }
    let label = p.label.trim();
    if p.station.is_none() && label.is_empty() {
        return Err(PhotoError::NoStation);
    }
    let tilt = p.tilt.filter(|t| t.is_finite()).map(|t| t.clamp(-90.0, 90.0));
    let heading = p
        .heading
        .filter(|h| h.is_finite() && tilt.is_none_or(|t| t.abs() <= MAX_TILT_FOR_HEADING))
        .map(|h| h.rem_euclid(360.0));
    let mut out = vec![
        Action::Create { id: photo, kind: Kind::Photo },
        set(photo, Field::PhotoPath, Value::Text(path_of(photo, &ext))),
        set(photo, Field::PhotoSha, Value::Text(p.sha.clone())),
        set(photo, Field::PhotoSize, Value::Number(Some(p.size as f64))),
    ];
    match p.station {
        Some(s) => out.push(set(photo, Field::PhotoStation, Value::Ref(Some(s)))),
        None => out.push(set(photo, Field::PhotoStationLabel, Value::Text(label.into()))),
    }
    if !p.caption.trim().is_empty() {
        out.push(set(photo, Field::PhotoCaption, Value::Text(p.caption.trim().into())));
    }
    if heading.is_some() {
        out.push(set(photo, Field::PhotoHeading, Value::Number(heading)));
    }
    if tilt.is_some() {
        out.push(set(photo, Field::PhotoTilt, Value::Number(tilt)));
    }
    if !p.taken_at.is_empty() {
        let taken: String = p.taken_at.chars().take(40).collect();
        out.push(set(photo, Field::PhotoTakenAt, Value::Text(taken)));
    }
    Ok(out)
}

/// Moves photos to a station: each gets `PhotoStation` and loses any waiting label. A photo already there is left.
pub fn move_to(doc: &Document, photos: &[Id], station: Id) -> Result<Vec<Action>, PhotoError> {
    station_entity(doc, station)?;
    let mut out = Vec::new();
    for &p in photos {
        let e = photo_entity(doc, p)?;
        if e.reference(Field::PhotoStation) != Some(station) {
            out.push(set(p, Field::PhotoStation, Value::Ref(Some(station))));
        }
        if !e.text(Field::PhotoStationLabel).is_empty() {
            out.push(set(p, Field::PhotoStationLabel, Value::Text(String::new())));
        }
    }
    Ok(out)
}

/// Sets a photo's caption (trimmed); nothing when it is already that.
pub fn set_caption(doc: &Document, photo: Id, text: &str) -> Result<Vec<Action>, PhotoError> {
    let e = photo_entity(doc, photo)?;
    let text = text.trim();
    Ok(if e.text(Field::PhotoCaption) == text {
        Vec::new()
    } else {
        vec![set(photo, Field::PhotoCaption, Value::Text(text.into()))]
    })
}

/// Takes photos out of the cave (their pictures stay in the package, so an undo brings them back whole).
pub fn remove(doc: &Document, photos: &[Id]) -> Result<Vec<Action>, PhotoError> {
    photos
        .iter()
        .map(|&p| {
            photo_entity(doc, p)?;
            Ok(Action::Remove { id: p, kind: Kind::Photo })
        })
        .collect()
}

/// The declination at a station: of the first leg (by `ShotOrder`, then id) arriving at it, else of the first leaving
/// it; the leg's own `ShotDeclination` when it has one, else its trip's. `None` when nothing says.
pub fn declination_at(doc: &Document, station: Id) -> Option<f64> {
    let legs: Vec<(f64, Id, bool)> = doc
        .ids_of(Kind::Shot)
        .into_iter()
        .filter_map(|id| {
            let e = doc.entity(id)?;
            if e.flag(Field::ShotSplay) {
                return None;
            }
            let arrives = e.reference(Field::ShotTo) == Some(station);
            let leaves = e.reference(Field::ShotFrom) == Some(station);
            (arrives || leaves).then(|| (e.number(Field::ShotOrder).unwrap_or(f64::MAX), id, arrives))
        })
        .collect();
    let first = |arriving: bool| {
        legs.iter()
            .filter(|l| l.2 == arriving)
            .min_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)))
            .map(|l| l.1)
    };
    let leg = doc.entity(first(true).or_else(|| first(false))?)?;
    if let Some(d) = leg.number(Field::ShotDeclination) {
        return Some(d);
    }
    doc.entity(leg.reference(Field::ShotTrip)?)?
        .number(Field::TripDeclination)
}

/// The heading people see: magnetic plus declination, 0 to 360. A missing heading stays missing.
pub fn display_heading(magnetic: Option<f64>, declination: Option<f64>) -> Option<f64> {
    magnetic.map(|h| (h + declination.unwrap_or(0.0)).rem_euclid(360.0))
}

/// What the app shows about one photo.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct PhotoInfo {
    /// The photo's id.
    pub id: String,
    /// Where the picture is in the package: `images/<id>.<ext>`.
    pub path: String,
    /// The station it is at, or `None` while it waits (or its station is gone).
    pub station: Option<String>,
    /// That station's label, or the label it waits for.
    pub station_label: String,
    /// No station yet.
    pub waiting: bool,
    /// The caption.
    pub caption: String,
    /// Degrees magnetic as measured.
    pub heading: Option<f64>,
    /// The heading shown: with the declination at its station.
    pub shown_heading: Option<f64>,
    /// Degrees above (+) or below (-) level.
    pub tilt: Option<f64>,
    /// When it was taken (display only).
    pub taken_at: String,
    /// SHA-256 of the picture when it was added.
    pub sha: String,
    /// Its size in bytes when it was added.
    pub size: u64,
}

/// Answers "which station is this photo at" for a cave, with the survey order worked out once.
pub struct Resolver<'a> {
    doc: &'a Document,
    order: Vec<(Id, String)>,
}

impl<'a> Resolver<'a> {
    /// For this cave as it is now.
    pub fn new(doc: &'a Document) -> Self {
        Resolver { doc, order: survey_order(doc) }
    }

    /// The station a label names now: the first in survey order whose label matches, ignoring case and spaces.
    pub fn by_label(&self, label: &str) -> Option<Id> {
        let want = label_key(label);
        if want.is_empty() {
            return None;
        }
        self.order.iter().find(|(_, l)| label_key(l) == want).map(|(s, _)| *s)
    }

    /// The station a photo is at: its `PhotoStation` when that station is in the cave (by id only), else the station its
    /// waiting label names. `None` while it waits.
    pub fn station_of(&self, photo: Id) -> Option<Id> {
        let e = photo_entity(self.doc, photo).ok()?;
        match e.reference(Field::PhotoStation) {
            Some(s) => station_entity(self.doc, s).ok().map(|_| s),
            None => self.by_label(&e.text(Field::PhotoStationLabel)),
        }
    }

    /// The photos at a station, oldest first.
    pub fn photos_at(&self, station: Id) -> Vec<Id> {
        let mut v: Vec<(String, Id)> = self
            .doc
            .ids_of(Kind::Photo)
            .into_iter()
            .filter(|p| self.station_of(*p) == Some(station))
            .map(|p| (self.doc.entity(p).map(|e| e.text(Field::PhotoTakenAt)).unwrap_or_default(), p))
            .collect();
        v.sort();
        v.into_iter().map(|x| x.1).collect()
    }

    /// Photos with no station: waiting for one, or whose station is gone.
    pub fn unplaced(&self) -> Vec<Id> {
        self.doc
            .ids_of(Kind::Photo)
            .into_iter()
            .filter(|p| self.station_of(*p).is_none())
            .collect()
    }

    /// What the app shows about a photo, or `None` when it is not a photo of this cave.
    pub fn info(&self, photo: Id) -> Option<PhotoInfo> {
        let e = photo_entity(self.doc, photo).ok()?;
        let station = self.station_of(photo);
        let heading = e.number(Field::PhotoHeading);
        let station_label = match station {
            Some(s) => self.doc.entity(s).map(|st| st.text(Field::StationLabel)).unwrap_or_default(),
            None => e.text(Field::PhotoStationLabel),
        };
        Some(PhotoInfo {
            id: photo.to_string(),
            path: e.text(Field::PhotoPath),
            station: station.map(|s| s.to_string()),
            station_label,
            waiting: station.is_none(),
            caption: e.text(Field::PhotoCaption),
            heading,
            shown_heading: display_heading(heading, station.and_then(|s| declination_at(self.doc, s))),
            tilt: e.number(Field::PhotoTilt),
            taken_at: e.text(Field::PhotoTakenAt),
            sha: e.text(Field::PhotoSha),
            size: e.number(Field::PhotoSize).unwrap_or(0.0) as u64,
        })
    }

    /// Every photo of the cave: by station in survey order (oldest first at each), then the ones with no station.
    pub fn list(&self) -> Vec<PhotoInfo> {
        let seq: HashMap<String, usize> = self
            .order
            .iter()
            .enumerate()
            .map(|(i, (s, _))| (s.to_string(), i))
            .collect();
        let rank = |p: &PhotoInfo| p.station.as_ref().and_then(|s| seq.get(s).copied()).unwrap_or(usize::MAX);
        let mut v: Vec<PhotoInfo> = self
            .doc
            .ids_of(Kind::Photo)
            .into_iter()
            .filter_map(|p| self.info(p))
            .collect();
        v.sort_by(|a, b| {
            rank(a)
                .cmp(&rank(b))
                .then_with(|| a.taken_at.cmp(&b.taken_at))
                .then_with(|| a.id.cmp(&b.id))
        });
        v
    }
}
```

In the test module, the `use cave_doc::{...}` and `use cave_id::Id;` lines duplicate names already in scope through `use super::*`; keep only `use super::*; use cave_doc::ActorId; use cave_lidar::survey_order;` if the compiler warns about unused or redundant imports.

- [ ] **Step 5: Run the tests.** `export PATH=/opt/homebrew/opt/rustup/bin:$PATH && cargo test -p cave-photo` → `test result: ok. 9 passed`.

- [ ] **Step 6: Add the crate to the wasm32 line in `CLAUDE.md`** (append ` -p cave-photo` after `-p cave-shield` in the `cargo build --target wasm32-unknown-unknown ...` line), and after the sentence on LiDAR shots in "The cave file" section add: `Station photos attach the same way (`crates/cave-photo`: a `Photo` entity that references `images/<photo id>.<ext>`; by station id, or by a typed label until that station exists).`

- [ ] **Step 7: Standing checks.**

```bash
export PATH=/opt/homebrew/opt/rustup/bin:$PATH
cargo fmt -p cave-photo
cargo fmt -p cave-photo --check
cargo clippy -p cave-photo --all-targets -- -D warnings
cargo build --target wasm32-unknown-unknown -p cave-id -p cave-store -p cave-log -p cave-geom -p cave-doc -p cave-survey -p cave-notebook -p cave-scans -p cave-pattern -p cave-snap -p cave-geo -p cave-oplog -p cave-lidar -p cave-shield -p cave-photo
python3 tools/make_code_index.py
```
Expected: fmt silent, clippy no warnings, wasm build `Finished`, index rewritten.

- [ ] **Step 8: Commit.**

```bash
git add crates/cave-photo Cargo.lock CLAUDE.md docs/CODE-INDEX.md
git commit -m "cave-photo: station photo rules (match by id or waiting label, declination, checks)" -m "Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>"
```

---

### Task 3: Photos survive the v2 cave file

**Goal:** Prove the file format needs no change: photo ops go through the v2 file and back, and a picture is only referenced (checked by `asset_checks` in a native file, never stored).

**Files:**
- Modify: `crates/cave-sqlite/Cargo.toml` (`[dev-dependencies]`: `cave-photo = { path = "../cave-photo" }`)
- Create: `crates/cave-sqlite/tests/photos.rs`
- Test: `crates/cave-sqlite/tests/photos.rs`

**Acceptance Criteria:**
- [ ] A cave with two photos (one at a station, one waiting) is saved, sealed, verified, reopened from bytes and equals the original; the resolver places them the same way.
- [ ] `check_asset` says `Ok`, then `Changed` after the picture is rewritten, then `Missing` after it is deleted; the entry stays.
- [ ] No op payload in the file is over 2000 bytes.

**Verify:** `export PATH=/opt/homebrew/opt/rustup/bin:$PATH && cargo test -p cave-sqlite --test photos` → `test result: ok. 1 passed`

**Steps:**

- [ ] **Step 1: Write the test** `crates/cave-sqlite/tests/photos.rs`:

```rust
//! Station photos go through the v2 cave file as entries, the way LiDAR shots do: the photo is a `Photo` entity whose
//! settings are `set` ops (the format needs no change), the picture is a file in the package's `images/` folder, and a
//! missing or changed picture is a status, never a broken cave.

use cave_doc::{ActorId, Document, Field, Kind};
use cave_id::Id;
use cave_oplog::{
    AppendCtx, AssetCheck, AssetStatus, OpStore, TxnBatch, check_asset, load_report, seal, verify,
};
use cave_photo::{NewPhoto, Resolver, add, path_of};
use cave_sqlite::CaveFile;
use cave_store::{Expect, MemoryStore, Store, StorePath};
use pollster::block_on;

fn cave() -> Document {
    let path = format!(
        "{}/../cave-survey/tests/golden/PlumblinePit.json",
        env!("CARGO_MANIFEST_DIR")
    );
    cave_fixture::from_shot_list(&std::fs::read_to_string(path).unwrap(), ActorId(1)).unwrap()
}

#[test]
fn photos_survive_the_file_and_their_pictures_are_checked_not_stored() {
    let mut doc = cave();
    let stations: Vec<Id> = cave_lidar::survey_order(&doc).into_iter().map(|s| s.0).collect();
    let f = CaveFile::memory("c1").unwrap();
    block_on(cave_oplog::save_document(&f, &doc, &AppendCtx::default())).unwrap();
    let package = MemoryStore::new();
    let photos = [
        (Id::from_name("ph-a"), Some(stations[1]), ""),
        (Id::from_name("ph-b"), None, "NOT-YET"),
    ];
    for (i, (id, station, label)) in photos.iter().enumerate() {
        let bytes = format!("JPEG bytes of photo {i}").into_bytes();
        let path = path_of(*id, "jpg");
        block_on(package.write(&StorePath::new(&path).unwrap(), &bytes, Expect::Any)).unwrap();
        let rec = AssetCheck::of(&path, &bytes);
        f.record_asset(&rec).unwrap();
        let p = NewPhoto {
            ext: "jpg".into(),
            sha: rec.sha256.clone(),
            size: rec.size,
            station: *station,
            label: (*label).into(),
            caption: format!("photo {i}"),
            heading: Some(90.0),
            tilt: Some(-3.0),
            taken_at: "2026-12-11T10:00:00Z".into(),
        };
        let e = doc.edit(add(&doc, *id, &p).unwrap()).unwrap();
        let batch = TxnBatch::from_ops(&e.ops, "add-photo", "photos").unwrap();
        block_on(f.append_txn(&batch, &AppendCtx { recorded_at: Some(i as i64) })).unwrap();
    }
    block_on(seal(&f, &AppendCtx::default())).unwrap();
    assert!(block_on(verify(&f)).unwrap().ok());

    let again = CaveFile::from_bytes(&f.to_file_bytes().unwrap()).unwrap();
    let (back, rep) = block_on(load_report(&again, ActorId(9))).unwrap();
    assert!(rep.warnings.is_empty());
    assert_eq!(back, doc);
    assert_eq!(back.ids_of(Kind::Photo).len(), 2);
    let r = Resolver::new(&back);
    assert_eq!(r.station_of(photos[0].0), Some(stations[1]));
    assert_eq!(r.unplaced(), vec![photos[1].0], "the photo taken before its station waits");

    let path = path_of(photos[0].0, "jpg");
    let rec = again.asset_check(&path).unwrap();
    assert_eq!(block_on(check_asset(&package, &path, rec.as_ref())), AssetStatus::Ok);
    block_on(package.write(&StorePath::new(&path).unwrap(), b"edited", Expect::Any)).unwrap();
    assert_eq!(block_on(check_asset(&package, &path, rec.as_ref())), AssetStatus::Changed);
    block_on(package.delete(&StorePath::new(&path).unwrap(), Expect::Any)).unwrap();
    assert_eq!(block_on(check_asset(&package, &path, rec.as_ref())), AssetStatus::Missing);
    assert_eq!(
        back.entity(photos[0].0).unwrap().text(Field::PhotoPath),
        path,
        "the entry stays; the panel shows a placeholder"
    );
    let rows = block_on(again.read_ops(0)).unwrap();
    assert!(rows.iter().all(|(_, r)| r.payload.len() < 2000), "no picture data in the file");
}
```

- [ ] **Step 2: Run it and see it fail.** `export PATH=/opt/homebrew/opt/rustup/bin:$PATH && cargo test -p cave-sqlite --test photos` → `error[E0432]: unresolved import 'cave_photo'`.

- [ ] **Step 3: Add the dev-dependency** line `cave-photo = { path = "../cave-photo" }` under `[dev-dependencies]` in `crates/cave-sqlite/Cargo.toml` (after `cave-lidar`).

- [ ] **Step 4: Run it.** Same command → `test result: ok. 1 passed`. If `read_ops` or `append_txn` signatures moved with the oplog changes of PR #83, follow `crates/cave-sqlite/tests/lidar.rs`, which uses the same calls.

- [ ] **Step 5: Standing checks.** `export PATH=/opt/homebrew/opt/rustup/bin:$PATH && cargo fmt -p cave-sqlite --check && cargo clippy -p cave-sqlite --all-targets -- -D warnings` → clean.

- [ ] **Step 6: Commit.**

```bash
git add crates/cave-sqlite/Cargo.toml crates/cave-sqlite/tests/photos.rs Cargo.lock
git commit -m "cave-sqlite: station photos survive the v2 file; pictures checked, not stored" -m "Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>"
```

---

### Task 4: Photo doors in cave-wasm

**Goal:** The browser can list photos and add, move, caption and remove them, each as one undoable edit in the scope it names.

**Files:**
- Modify: `crates/cave-wasm/Cargo.toml` (`cave-photo = { path = "../cave-photo" }` under `[dependencies]`)
- Modify: `crates/cave-wasm/src/lib.rs` (add `mod photos;` after `mod geo;`)
- Create: `crates/cave-wasm/src/photos.rs`
- Modify: `docs/CODE-INDEX.md`
- Test: `crates/cave-wasm/src/photos.rs` (`mod tests`)

**Acceptance Criteria:**
- [ ] `photo_add` with an empty `station` and the standing label returns `{id, path}` with `path == images/<id>.jpg`, ties the photo to that station, and `undo("notebook")` removes it.
- [ ] A label the cave lacks gives a waiting photo (`station: null`, `waiting: true`).
- [ ] Caption, move and remove in `photos` work, and `undo("photos")` brings a removed photo back with its caption.
- [ ] A bad type, a bad station id and an unknown photo each return `error: ...`.

**Verify:** `export PATH=/opt/homebrew/opt/rustup/bin:$PATH && cargo test -p cave-wasm photos::` → `test result: ok. 4 passed`

**Steps:**

- [ ] **Step 1: Write the module with its tests and stub doors.** Create `crates/cave-wasm/src/photos.rs`:

```rust
//! Station photos for the browser: the cave's photos with where each sits, adding one (from the phone's camera or the
//! Photos panel), moving, captioning and removing them. Thin wrappers; the rules are in `cave-photo`.

use crate::{DOC, parse_id, random_ids, record_edit};
use cave_doc::Document;
use cave_id::{Id, IdSource};
use cave_photo::{NewPhoto, Resolver};
use serde::Deserialize;
use wasm_bindgen::prelude::*;

/// What the app sends to add a photo: `station` is a station id or empty; `label` is the standing station's label.
#[derive(Deserialize)]
struct Wire {
    ext: String,
    sha: String,
    size: u64,
    #[serde(default)]
    station: String,
    #[serde(default)]
    label: String,
    #[serde(default)]
    caption: String,
    #[serde(default)]
    heading: Option<f64>,
    #[serde(default)]
    tilt: Option<f64>,
    #[serde(default)]
    taken_at: String,
}

/// Runs a photo edit as one undoable edit in `scope`.
fn apply(
    scope: &str,
    build: impl FnOnce(&Document) -> Result<Vec<cave_doc::Action>, String>,
) -> Result<(), String> {
    DOC.with(|d| {
        let mut slot = d.borrow_mut();
        let doc = slot.as_mut().ok_or("no cave is open")?;
        let actions = build(doc)?;
        if actions.is_empty() {
            return Ok(());
        }
        let edit = doc.edit(actions).map_err(|e| format!("{e:?}"))?;
        record_edit(scope, &edit);
        Ok(())
    })
}

fn status(r: Result<(), String>) -> String {
    match r {
        Ok(()) => "ok".into(),
        Err(e) => format!("error: {e}"),
    }
}

fn ids(json: &str) -> Result<Vec<Id>, String> {
    let raw: Vec<String> = serde_json::from_str(json).map_err(|_| "not a list of photos".to_string())?;
    raw.iter()
        .map(|s| parse_id(s).ok_or_else(|| "no such photo".to_string()))
        .collect()
}

/// The cave's photos, JSON `[PhotoInfo]` (see `cave_photo::PhotoInfo`): by station in survey order, then waiting ones.
#[wasm_bindgen]
pub fn photo_list() -> String {
    DOC.with(|d| {
        let list = d
            .borrow()
            .as_ref()
            .map(|doc| Resolver::new(doc).list())
            .unwrap_or_default();
        serde_json::to_string(&list).unwrap_or_else(|_| "[]".into())
    })
}

/// Adds a photo (JSON: `ext`, `sha`, `size`, `station`, `label`, `caption`, `heading`, `tilt`, `taken_at`) as one
/// undoable edit in `scope` (the panel it was taken or added in). Its station is the one with id `station`; else the
/// station named `label` (first in survey order); else it waits for `label`. Gives back `{"id", "path"}` (where the
/// picture goes in the package), or `error: ...`.
#[wasm_bindgen]
pub fn photo_add(json: &str, scope: &str) -> String {
    let w: Wire = match serde_json::from_str(json) {
        Ok(w) => w,
        Err(e) => return format!("error: {e}"),
    };
    let id = random_ids().next_id();
    let mut path = String::new();
    let r = apply(scope, |doc| {
        let station = if w.station.is_empty() {
            Resolver::new(doc).by_label(&w.label)
        } else {
            Some(parse_id(&w.station).ok_or("no such station")?)
        };
        let p = NewPhoto {
            ext: w.ext.clone(),
            sha: w.sha.clone(),
            size: w.size,
            station,
            label: if station.is_some() { String::new() } else { w.label.clone() },
            caption: w.caption.clone(),
            heading: w.heading,
            tilt: w.tilt,
            taken_at: w.taken_at.clone(),
        };
        path = cave_photo::path_of(id, &p.ext);
        cave_photo::add(doc, id, &p).map_err(|e| e.to_string())
    });
    match r {
        Ok(()) => serde_json::json!({ "id": id.to_string(), "path": path }).to_string(),
        Err(e) => format!("error: {e}"),
    }
}

/// Moves photos (JSON list of ids) to a station, one undoable edit in `scope`.
#[wasm_bindgen]
pub fn photo_move(photos: &str, station: &str, scope: &str) -> String {
    status(ids(photos).and_then(|list| {
        let s = parse_id(station).ok_or("no such station")?;
        apply(scope, |doc| cave_photo::move_to(doc, &list, s).map_err(|e| e.to_string()))
    }))
}

/// Sets a photo's caption, one undoable edit in `scope`.
#[wasm_bindgen]
pub fn photo_set_caption(photo: &str, text: &str, scope: &str) -> String {
    status(parse_id(photo).ok_or_else(|| "no such photo".to_string()).and_then(|p| {
        apply(scope, |doc| cave_photo::set_caption(doc, p, text).map_err(|e| e.to_string()))
    }))
}

/// Takes photos (JSON list of ids) out of the cave, one undoable edit in `scope`. Their pictures stay in the package.
#[wasm_bindgen]
pub fn photo_remove(photos: &str, scope: &str) -> String {
    status(ids(photos).and_then(|list| {
        apply(scope, |doc| cave_photo::remove(doc, &list).map_err(|e| e.to_string()))
    }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::{Value, json};

    fn open_pitfall() {
        let text = include_str!("../../cave-survey/tests/golden/PitfallCave.json");
        assert!(!crate::open_demo(text).starts_with("error"));
    }

    fn list() -> Vec<Value> {
        serde_json::from_str(&photo_list()).unwrap()
    }

    fn sha() -> String {
        "ab".repeat(32)
    }

    /// Two stations whose labels name them (unique in survey order): (id, label) each.
    fn two_stations() -> [(String, String); 2] {
        DOC.with(|d| {
            let slot = d.borrow();
            let doc = slot.as_ref().unwrap();
            let r = Resolver::new(doc);
            let found: Vec<(String, String)> = doc
                .ids_of(cave_doc::Kind::Station)
                .into_iter()
                .filter_map(|id| {
                    let label = doc.entity(id)?.text(cave_doc::Field::StationLabel);
                    (!label.is_empty() && r.by_label(&label) == Some(id)).then(|| (id.to_string(), label))
                })
                .take(2)
                .collect();
            [found[0].clone(), found[1].clone()]
        })
    }

    #[test]
    fn a_photo_taken_at_the_standing_station_is_one_undo_step_in_that_panel() {
        open_pitfall();
        let [(id, label), _] = two_stations();
        let r: Value = serde_json::from_str(&photo_add(
            &json!({"ext": "JPG", "sha": sha(), "size": 1234, "station": "", "label": label,
                    "heading": 90.0, "tilt": -10.0, "taken_at": "2026-12-11T10:00:00Z"})
            .to_string(),
            "notebook",
        ))
        .unwrap();
        let pid = r["id"].as_str().unwrap().to_string();
        assert_eq!(r["path"], format!("images/{pid}.jpg"));
        let l = list();
        assert_eq!(l.len(), 1);
        assert_eq!(l[0]["station"], id);
        assert_eq!(l[0]["waiting"], false);
        assert_eq!(l[0]["tilt"], -10.0);
        assert!(crate::undo("notebook"));
        assert!(list().is_empty());
    }

    #[test]
    fn a_photo_taken_before_its_station_waits_for_the_label() {
        open_pitfall();
        let out = photo_add(
            &json!({"ext": "heic", "sha": sha(), "size": 10, "station": "", "label": "NEW 99"}).to_string(),
            "notebook",
        );
        assert!(!out.starts_with("error"), "{out}");
        let l = list();
        assert_eq!((l[0]["station"].clone(), l[0]["waiting"].clone()), (Value::Null, Value::Bool(true)));
        assert_eq!(l[0]["station_label"], "NEW 99");
    }

    #[test]
    fn caption_move_and_remove_are_undone_in_the_photos_panel() {
        open_pitfall();
        let [(a, _), (b, _)] = two_stations();
        let r: Value = serde_json::from_str(&photo_add(
            &json!({"ext": "png", "sha": sha(), "size": 5, "station": a}).to_string(),
            "photos",
        ))
        .unwrap();
        let pid = r["id"].as_str().unwrap().to_string();
        assert_eq!(photo_set_caption(&pid, "Squeeze", "photos"), "ok");
        assert_eq!(photo_move(&json!([pid]).to_string(), &b, "photos"), "ok");
        assert_eq!((list()[0]["caption"].clone(), list()[0]["station"].clone()), (json!("Squeeze"), json!(b)));
        assert_eq!(photo_remove(&json!([pid]).to_string(), "photos"), "ok");
        assert!(list().is_empty());
        assert!(crate::undo("photos"));
        assert_eq!(list()[0]["caption"], "Squeeze", "the photo comes back whole");
    }

    #[test]
    fn bad_input_is_refused_in_words() {
        open_pitfall();
        let [(a, _), _] = two_stations();
        assert!(photo_add(&json!({"ext": "gif", "sha": sha(), "size": 5, "station": a}).to_string(), "photos").starts_with("error"));
        assert!(photo_add(&json!({"ext": "jpg", "sha": sha(), "size": 5, "station": "nope"}).to_string(), "photos").starts_with("error"));
        assert!(photo_move(r#"["nope"]"#, &a, "photos").starts_with("error"));
        assert!(photo_set_caption("nope", "x", "photos").starts_with("error"));
    }
}
```

- [ ] **Step 2: Wire it and see the tests fail first on the missing dependency.** Add `mod photos;` after `mod geo;` in `crates/cave-wasm/src/lib.rs`. `export PATH=/opt/homebrew/opt/rustup/bin:$PATH && cargo test -p cave-wasm photos::` → `error[E0432]: unresolved import 'cave_photo'`.

- [ ] **Step 3: Add the dependency** `cave-photo = { path = "../cave-photo" }` under `[dependencies]` in `crates/cave-wasm/Cargo.toml` (after `cave-scans`).

- [ ] **Step 4: Run the tests.** Same command → `test result: ok. 4 passed`.

- [ ] **Step 5: Standing checks.**

```bash
export PATH=/opt/homebrew/opt/rustup/bin:$PATH
cargo fmt -p cave-wasm --check
cargo clippy -p cave-wasm --all-targets -- -D warnings
cargo test -p cave-wasm
python3 tools/make_code_index.py
```
Expected: clean; all cave-wasm tests pass; index rewritten.

- [ ] **Step 6: Commit.**

```bash
git add crates/cave-wasm/Cargo.toml crates/cave-wasm/src/lib.rs crates/cave-wasm/src/photos.rs Cargo.lock docs/CODE-INDEX.md
git commit -m "cave-wasm: photo doors (list, add, move, caption, remove)" -m "Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>"
```

---

### Task 5: Engine bindings and the browser-free photo rules

**Goal:** The web app can call the photo doors (with the `photos` undo scope), and every photo rule that needs no browser is in `lib/photo-files.ts` with checks.

**Files:**
- Modify: `apps/web/src/lib/engine.ts` (import list line 3; `Scope` line 60; new interfaces after `Scope`; methods after `setScanNote` near line 1088)
- Modify: `apps/web/src/lib/readonly.ts` (end of `WRITES`, line 100; end of `READS`, line 255)
- Create: `apps/web/src/lib/photo-files.ts`
- Create: `apps/web/tests/photos.check.ts`
- Modify: `apps/web/package.json` (`test:photos` script after `test:localpages`; chain)
- Test: `apps/web/tests/photos.check.ts`, `apps/web/tests/readonly.check.ts`

**Acceptance Criteria:**
- [ ] `npm run test:photos` prints `photos ok`.
- [ ] `photoExt('IMG_1.HEIC') === 'heic'`, `photoExt('blob', 'image/jpeg') === 'jpg'`, `photoExt('x.txt') === null`.
- [ ] `isPhotoPath` accepts `images/<26-char id>.jpg` and refuses a scan path, a bad id and `images/../x.jpg`.
- [ ] `cameraAim`: upright facing north gives heading 0 and tilt 0; facing east (alpha 270, absolute) gives 90; flat face up gives tilt -90 and no heading; Safari's compass is used when present; no sensors gives both null.
- [ ] `aimText(null, -88)` is `No heading · Tilt -88°`.
- [ ] `npm run test:readonly` passes (every new engine method classified).

**Verify:** `cd apps/web && npm run test:photos && npm run test:readonly` → `photos ok` and the readonly check passes

**Steps:**

- [ ] **Step 1: Write the failing check** `apps/web/tests/photos.check.ts`:

```ts
// Station photos without a browser (lib/photo-files.ts): which files are photos, where a photo's picture is kept, the
// words for heading and tilt, the camera's aim from the orientation sensors, counts and groups for the Map and the panel.
// Run: npm run test:photos
import { MAX_PHOTO_BYTES, aimText, cameraAim, groupPhotos, isPhotoPath, photoCounts, photoExt, photoFileName, photoProblem, sha256Hex } from '../src/lib/photo-files.ts';

let bad = 0;
const ok = (c: boolean, m: string) => {
  if (!c) {
    bad++;
    console.log('FAIL', m);
  }
};
const ID = '01J9Z8Q4V6W2X3Y4Z5A6B7C8D9';

// files
ok(photoExt('IMG_0042.HEIC') === 'heic' && photoExt('a.jpeg') === 'jpeg' && photoExt('a.webp') === 'webp', 'photo extensions, any case');
ok(photoExt('blob', 'image/jpeg') === 'jpg' && photoExt('blob', 'image/heic') === 'heic', 'a camera file with no extension goes by its type');
ok(photoExt('notes.txt') === null && photoExt('scan.pdf', 'application/pdf') === null, 'anything else is not a photo');
ok(isPhotoPath(`images/${ID}.jpg`) && isPhotoPath(`images/${ID}.HEIC`), 'a photo path: images/ + photo id + photo extension');
ok(!isPhotoPath('images/holiday.jpg') && !isPhotoPath(`Trip 1/${ID}.jpg`) && !isPhotoPath(`images/../${ID}.jpg`), 'a scan page or an unsafe path is not a photo path');
ok(photoFileName(`images/${ID}.jpg`) === `${ID}.jpg`, 'the name inside images/');
ok(MAX_PHOTO_BYTES === 25 * 1024 * 1024, 'the same 25 MB as a scan page');
ok(photoProblem('a.jpg', 26 * 1024 * 1024).includes('25 MB') && photoProblem('a.txt', 3).includes('not a photo') && photoProblem('a.jpg', 3) === '', 'what cannot be added says why');

// words
ok(aimText(123.4, -8.2) === 'Heading 123° · Tilt -8°', 'heading and tilt in words');
ok(aimText(null, -88) === 'No heading · Tilt -88°', 'a pitch: tilt, and no invented bearing');
ok(aimText(5, 12) === 'Heading 5° · Tilt +12°' && aimText(null, null) === 'No heading', 'up is +; nothing measured says so');

// the camera's aim from the orientation sensors
const north = cameraAim({ alpha: 0, beta: 90, gamma: 0, absolute: true });
ok(north.heading === 0 && north.tilt === 0, `upright facing north (got ${JSON.stringify(north)})`);
ok(cameraAim({ alpha: 270, beta: 90, gamma: 0, absolute: true }).heading === 90, 'facing east');
ok(cameraAim({ alpha: 0, beta: 120, gamma: 0, absolute: true }).tilt === 30, 'tilted up 30°');
const down = cameraAim({ alpha: 0, beta: 0, gamma: 0, absolute: true });
ok(down.tilt === -90 && down.heading === null, 'flat, camera straight down: tilt -90 and no bearing');
ok(cameraAim({ alpha: 10, beta: 90, gamma: 0, webkitCompassHeading: 123.4, webkitCompassAccuracy: 10 }).heading === 123.4, "Safari's compass when it has one");
const rel = cameraAim({ alpha: 10, beta: 90, gamma: 0, absolute: false });
ok(rel.heading === null && rel.tilt === 0, 'a relative reading gives tilt only');
ok(JSON.stringify(cameraAim(null)) === '{"heading":null,"tilt":null}', 'no sensor: nothing measured');

// counts and groups
const L = [
  { station: 'S1', station_label: 'A1', waiting: false },
  { station: 'S1', station_label: 'A1', waiting: false },
  { station: null, station_label: 'B9', waiting: true },
  { station: 'S2', station_label: 'A2', waiting: false },
];
ok(JSON.stringify(photoCounts(L)) === '{"S1":2,"S2":1}', 'counts per station; waiting photos have none');
ok(groupPhotos(L).map((g) => `${g.title}:${g.photos.length}`).join('|') === 'Station A1:2|Waiting for station B9:1|Station A2:1', 'groups in the order given');

// fingerprint
ok((await sha256Hex(new Blob(['abc']))) === 'ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad', 'SHA-256 of a picture');

if (bad) process.exit(1);
console.log('photos ok');
```

- [ ] **Step 2: Add the script and see it fail.** In `apps/web/package.json` add after the `"test:localpages"` line: `"test:photos": "node --experimental-strip-types tests/photos.check.ts",` and append ` && npm run test:photos` at the end of the `"test"` chain (just before its closing quote). `cd apps/web && npm run test:photos` → `ERR_MODULE_NOT_FOUND ... photo-files.ts`.

- [ ] **Step 3: Write** `apps/web/src/lib/photo-files.ts`:

```ts
// Station photos without a browser in them: which files are photos, where a photo's picture is kept, the size rule, the
// words shown for heading and tilt, reading the camera's direction from the orientation sensors, and counting and
// grouping photos for the Map and the Photos panel. `photos.svelte.ts` does the browser side; the rules that change
// the cave are in crates/cave-photo.
import { MAX_PAGE_BYTES } from './local-pages.ts';

/** The package folder photos are kept in (crates/cave-photo `FOLDER`). */
export const PHOTO_DIR = 'images';
/** The largest picture kept: the same 25 MB as a scan page (crates/cave-photo `MAX_BYTES`). */
export const MAX_PHOTO_BYTES = MAX_PAGE_BYTES;
/** The picture types a photo may be (crates/cave-photo `EXTENSIONS`). */
export const PHOTO_EXTS = ['jpg', 'jpeg', 'png', 'heic', 'heif', 'webp'] as const;
const BY_TYPE: Record<string, string> = { 'image/jpeg': 'jpg', 'image/png': 'png', 'image/heic': 'heic', 'image/heif': 'heif', 'image/webp': 'webp' };

/** A picked or taken file's photo extension, from its name, else its type; null when it is not a photo. */
export function photoExt(name: string, type = ''): string | null {
  const dot = name.lastIndexOf('.');
  const ext = dot >= 0 ? name.slice(dot + 1).toLowerCase() : '';
  if ((PHOTO_EXTS as readonly string[]).includes(ext)) return ext;
  return BY_TYPE[type.toLowerCase()] ?? null;
}

const PHOTO_PATH = new RegExp(`^${PHOTO_DIR}/[0-7][0-9A-HJKMNP-TV-Z]{25}\\.(${PHOTO_EXTS.join('|')})$`, 'i');
/** True for a photo's picture as the cave names it (`images/<photo id>.<ext>`). */
export const isPhotoPath = (path: string): boolean => PHOTO_PATH.test(path);

/** The picture's name inside the `images/` folder (`images/X.jpg` gives `X.jpg`). */
export const photoFileName = (path: string): string => path.slice(path.lastIndexOf('/') + 1);

/** Why a picture cannot be added, in words, or ''. */
export function photoProblem(name: string, size: number, type = ''): string {
  if (!photoExt(name, type)) return `${name} is not a photo (JPEG, PNG, HEIC or WebP).`;
  if (size > MAX_PHOTO_BYTES) return `${name} is over 25 MB and was not added.`;
  return '';
}

const deg = (v: number) => `${Math.round(v)}°`;
/** Heading and tilt in words (`Heading 123° · Tilt -8°`); a photo with no heading says so rather than inventing one. */
export function aimText(shownHeading: number | null, tilt: number | null): string {
  const parts = [shownHeading === null ? 'No heading' : `Heading ${deg(shownHeading)}`];
  if (tilt !== null) parts.push(`Tilt ${tilt > 0 ? '+' : ''}${deg(tilt)}`);
  return parts.join(' · ');
}

/** What the orientation sensors said (a `deviceorientation` event, with Safari's compass fields). */
export interface OrientationSample {
  alpha: number | null;
  beta: number | null;
  gamma: number | null;
  absolute?: boolean;
  webkitCompassHeading?: number;
  webkitCompassAccuracy?: number;
}

const RAD = Math.PI / 180;
const round1 = (v: number) => Math.round(v * 10) / 10 + 0; // + 0 turns -0 into 0

/**
 * Where the back camera points: its tilt above (+) or below (-) level, and its magnetic heading when the platform
 * measures one (Safari's compass, or an absolute reading elsewhere). More than 80° from level has no bearing, so the
 * heading is null there; no sensors, both null.
 */
export function cameraAim(s: OrientationSample | null): { heading: number | null; tilt: number | null } {
  if (!s || s.beta === null || s.gamma === null || !Number.isFinite(s.beta) || !Number.isFinite(s.gamma)) return { heading: null, tilt: null };
  const b = s.beta * RAD;
  const g = s.gamma * RAD;
  // the camera looks along the device's -z; in the earth frame (W3C Z-X'-Y'') its up part is -cos(beta)·cos(gamma)
  const tilt = Math.asin(Math.max(-1, Math.min(1, -Math.cos(b) * Math.cos(g)))) / RAD;
  if (Math.abs(tilt) > 80) return { heading: null, tilt: round1(tilt) };
  let heading: number | null = null;
  if (typeof s.webkitCompassHeading === 'number' && Number.isFinite(s.webkitCompassHeading) && (s.webkitCompassAccuracy ?? 0) >= 0) heading = s.webkitCompassHeading;
  else if (s.absolute && s.alpha !== null && Number.isFinite(s.alpha)) {
    const a = s.alpha * RAD;
    const x = -Math.sin(g);
    const y = Math.cos(g) * Math.sin(b);
    const east = Math.cos(a) * x - Math.sin(a) * y;
    const north = Math.sin(a) * x + Math.cos(a) * y;
    heading = (Math.atan2(east, north) / RAD + 360) % 360;
  }
  return { heading: heading === null ? null : round1(heading), tilt: round1(tilt) };
}

/** How many photos each station has (station id to count), for the Map's camera marks. Waiting photos have none. */
export function photoCounts(list: { station: string | null }[]): Record<string, number> {
  const out: Record<string, number> = {};
  for (const p of list) if (p.station) out[p.station] = (out[p.station] ?? 0) + 1;
  return out;
}

/** Photos grouped for the Photos panel, in the order given (the engine lists them by station in survey order). */
export function groupPhotos<P extends { station: string | null; station_label: string; waiting: boolean }>(list: P[]): { key: string; title: string; photos: P[] }[] {
  const groups = new Map<string, { key: string; title: string; photos: P[] }>();
  for (const p of list) {
    const key = p.station ?? `waiting:${p.station_label}`;
    const title = p.station ? `Station ${p.station_label}` : p.station_label ? `Waiting for station ${p.station_label}` : 'No station';
    if (!groups.has(key)) groups.set(key, { key, title, photos: [] });
    groups.get(key)!.photos.push(p);
  }
  return [...groups.values()];
}

/** SHA-256 of a picture, lower-case hex. */
export async function sha256Hex(blob: Blob): Promise<string> {
  const d = await crypto.subtle.digest('SHA-256', await blob.arrayBuffer());
  return Array.from(new Uint8Array(d), (b) => b.toString(16).padStart(2, '0')).join('');
}
```

- [ ] **Step 4: Run.** `cd apps/web && npm run test:photos` → `photos ok`.

- [ ] **Step 5: Engine bindings.** In `apps/web/src/lib/engine.ts`:
  - Line 3: replace `x1fw_progress } from '../wasm/cave_wasm.js';` with `x1fw_progress, photo_list, photo_add, photo_move, photo_set_caption, photo_remove } from '../wasm/cave_wasm.js';`.
  - Line 60: replace `export type Scope = 'profile' | 'section' | 'map' | 'stations' | 'notebook' | 'scans' | 'settings' | 'sheets';` with `export type Scope = 'profile' | 'section' | 'map' | 'stations' | 'notebook' | 'scans' | 'settings' | 'sheets' | 'photos';`.
  - After that line add:

```ts
/** One station photo (crates/cave-photo `PhotoInfo`). */
export interface PhotoInfo {
  id: string;
  /** Where the picture is in the package: `images/<id>.<ext>`. */
  path: string;
  /** The station it is at, or null while it waits for one (or its station is gone). */
  station: string | null;
  /** That station's label, or the label it waits for. */
  station_label: string;
  waiting: boolean;
  caption: string;
  /** Degrees magnetic as measured, or null. */
  heading: number | null;
  /** The heading shown: with the declination at its station. */
  shown_heading: number | null;
  tilt: number | null;
  taken_at: string;
  sha: string;
  size: number;
}
/** What adding a photo needs (`station`: a station id, or '' to use `label`, the station stood at). */
export interface NewPhoto { ext: string; sha: string; size: number; station: string; label: string; caption: string; heading: number | null; tilt: number | null; taken_at: string }
```

  - After the `setScanNote: ...` line in `rawEngine` add:

```ts
  /** The cave's photos, each with its station (or the label it waits for), caption, heading and tilt. */
  photoList: (): PhotoInfo[] => JSON.parse(photo_list()),
  /** Adds a photo as one undoable edit in `scope` (the panel it was taken or added in): its id and where its picture goes, or `error: ...`. */
  photoAdd: (p: NewPhoto, scope: Scope): { id: string; path: string } | string => {
    const r = photo_add(JSON.stringify(p), scope);
    return r.startsWith('error') ? r : (JSON.parse(r) as { id: string; path: string });
  },
  /** Moves photos to a station (and out of waiting for a label). */
  photoMove: (ids: string[], station: string, scope: Scope = 'photos'): string => photo_move(JSON.stringify(ids), station, scope),
  /** A photo's caption (its Note in the property registry). */
  setPhotoCaption: (id: string, text: string, scope: Scope = 'photos'): string => photo_set_caption(id, text, scope),
  /** Takes photos out of the cave; their pictures stay in the package, so Undo brings them back whole. */
  photoRemove: (ids: string[], scope: Scope = 'photos'): string => photo_remove(JSON.stringify(ids), scope),
```

- [ ] **Step 6: See the readonly audit fail, then classify.** `cd apps/web && npm run test:readonly` → FAIL `engine.photoList must be listed as a read or as a write`. In `apps/web/src/lib/readonly.ts` replace the end of `WRITES`:

```ts
  'scanKeepMatches',
];
```
with
```ts
  'scanKeepMatches',
  'photoAdd',
  'photoMove',
  'setPhotoCaption',
  'photoRemove',
];
```
and the end of `READS`:
```ts
  'mapLineLevel',
  'hiddenDrawings',
];
```
with
```ts
  'mapLineLevel',
  'hiddenDrawings',
  'photoList',
];
```
Run again → passes.

- [ ] **Step 7: Build the WASM and type-check.** `cd apps/web && npm run build` (the Vite plugin builds `cave_wasm.js` with the new exports) then `npx svelte-check` → `0 errors`.

- [ ] **Step 8: Commit.**

```bash
git add apps/web/src/lib/engine.ts apps/web/src/lib/readonly.ts apps/web/src/lib/photo-files.ts apps/web/tests/photos.check.ts apps/web/package.json
git commit -m "web: photo engine bindings, photos undo scope, browser-free photo rules" -m "Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>"
```

---

### Task 6: The local store accepts images/ (and lidar/) beside scan pages

**Goal:** The local page store keeps photos at `images/<photo id>.<ext>` (and later LiDAR at `lidar/...`) beside scan pages, which keep their paths; a key's kind is decided by its shape, and a scan page that would look like a photo or LiDAR key is kept under the reserved `scans/` prefix. The Scans side never lists photo or LiDAR keys as pages; `cannotAdd` speaks of photos too; server caves keep photos through the scan-file route.

**Files:**
- Modify: `apps/web/src/lib/local-pages.ts` (header comment; `storeKind`, `scanStoreKey`, `scanPathOfKey`; `planAdd` wording)
- Modify: `apps/web/tests/localpages.check.ts`
- Modify: `apps/web/src/lib/scans.svelte.ts` (`storeLocal` put, `addLocal` kept list, `follow` reads at the two `allPages(id)` calls)
- Modify: `apps/web/src/lib/cave-pages.svelte.ts` (`cannotAdd(what)`, `waitUntilAddable(ms, what)`, `pages.photos`, `refreshPages` split, `putPage`)
- Test: `apps/web/tests/localpages.check.ts`

**Acceptance Criteria:**
- [ ] `storeKind('images/<id>.jpg') === 'photo'`, `storeKind('lidar/shot-1.cvcap') === 'lidar'`, `storeKind('images/holiday.jpg') === 'scan'`.
- [ ] `scanStoreKey('Trip 1/p.jpg') === 'Trip 1/p.jpg'`; `scanStoreKey('images/<id>.jpg') === 'scans/images/<id>.jpg'`; `scanPathOfKey` inverts both.
- [ ] `cleanPath` keeps an `images/` path and refuses one that climbs out.
- [ ] The cap message says "scans and photos" and never mentions the server.
- [ ] `npm run test:localpages` prints its ok line; `npx svelte-check` 0 errors.

**Verify:** `cd apps/web && npm run test:localpages && npm run test:photos` → both pass

**Steps:**

- [ ] **Step 1: Write the failing checks.** In `apps/web/tests/localpages.check.ts` add `scanPathOfKey, scanStoreKey, storeKind,` to the import list, and before `// the store contract` add:

```ts
// photos and LiDAR shots kept beside the scan pages: a key's kind is its shape
const PID = '01J9Z8Q4V6W2X3Y4Z5A6B7C8D9';
ok(storeKind(`images/${PID}.jpg`) === 'photo' && storeKind(`images/${PID}.HEIC`) === 'photo', 'images/ + photo id + photo extension is a photo');
ok(storeKind('lidar/188bed09-3d95-48c0-ae27-27fb48823382.cvcap') === 'lidar', 'lidar/ + shot id + .cvcap is a LiDAR shot');
ok(storeKind('images/holiday.jpg') === 'scan' && storeKind('Trip 1/p.jpg') === 'scan' && storeKind('lidar/notes.png') === 'scan', 'anything else is a scan page (a scans folder may have its own images/)');
ok(scanStoreKey('Trip 1/p.jpg') === 'Trip 1/p.jpg' && scanStoreKey('images/holiday.jpg') === 'images/holiday.jpg', 'scan pages keep their paths');
ok(scanStoreKey(`images/${PID}.jpg`) === `scans/images/${PID}.jpg`, 'a scan page shaped like a photo key goes under scans/');
ok(scanStoreKey('scans/x.png') === 'scans/scans/x.png', 'a scan page under a scans/ folder of its own keeps the prefix rule unambiguous');
ok(scanPathOfKey(`scans/images/${PID}.jpg`) === `images/${PID}.jpg` && scanPathOfKey('Trip 1/p.jpg') === 'Trip 1/p.jpg', 'and back');
ok(scanPathOfKey(`images/${PID}.jpg`) === null && scanPathOfKey('lidar/s.cvcap') === null, 'a photo or LiDAR key is not a scan page');
ok(cleanPath(`images/${PID}.jpg`) === `images/${PID}.jpg` && cleanPath('images/../../x.jpg') === null, 'an images/ path is kept; one that climbs out is refused');
{
  const p = planAdd([{ path: `images/${PID}.jpg`, size: 495 * MB }], [{ path: 'p.jpg', size: 10 * MB }]);
  ok(p.noRoom.join() === 'p.jpg' && /scans and photos/.test(p.reason), 'photos count toward the cave’s 500 MB, and the reason says so');
}
```

In `contract`, after the line that puts `'c2', 'a.png'`, add `await store.put('c1', \`images/${PID}.jpg\`, blob('photo'));` and change the list expectation from `'Trip 1/a.png,b.png'` to `` `Trip 1/a.png,b.png,images/${PID}.jpg` `` (sorted order: `T` < `b` < `i`). Keep any usage totals that follow consistent by adding 5 bytes for `'photo'` where they sum cave `c1`.

`cd apps/web && npm run test:localpages` → FAIL (`storeKind` is not exported).

- [ ] **Step 2: Implement in `apps/web/src/lib/local-pages.ts`.** Change the first line of the header comment to `// Scan pages, station photos and LiDAR shots kept in this browser with a local cave (a cave that is not on the CaveCAD server: every cave of a free`, and add after `cleanPath`:

```ts
const PHOTO_KEY = /^images\/[0-7][0-9A-HJKMNP-TV-Z]{25}\.(jpg|jpeg|png|heic|heif|webp)$/i;
const LIDAR_KEY = /^lidar\/[A-Za-z0-9_:-][A-Za-z0-9_.:-]{0,99}\.cvcap$/;
/** The reserved prefix of a scan page whose own path is shaped like a photo or LiDAR key (or starts with it). */
const SCAN_PREFIX = 'scans/';

/**
 * What a store key holds, by its shape: `images/<photo id>.<ext>` is a station photo (crates/cave-photo), `lidar/<shot
 * id>.cvcap` a LiDAR shot (crates/cave-lidar), anything else a scan page (kept at its path inside `scans/`).
 */
export function storeKind(key: string): 'photo' | 'lidar' | 'scan' {
  if (PHOTO_KEY.test(key)) return 'photo';
  if (LIDAR_KEY.test(key)) return 'lidar';
  return 'scan';
}

/** The store key of a scan page: its path, or `scans/` + its path when that path would read as a photo, a LiDAR shot or a prefixed key. */
export function scanStoreKey(path: string): string {
  return storeKind(path) !== 'scan' || path.startsWith(SCAN_PREFIX) ? `${SCAN_PREFIX}${path}` : path;
}

/** The scan page a store key holds (its path in `scans/`), or null for a photo or LiDAR key. */
export function scanPathOfKey(key: string): string | null {
  if (storeKind(key) !== 'scan') return null;
  return key.startsWith(SCAN_PREFIX) ? key.slice(SCAN_PREFIX.length) : key;
}
```

In `planAdd` replace `This cave already keeps ${MB(MAX_TOTAL_BYTES)} of scans in this browser, so ${noRoom.length} page${noRoom.length === 1 ? ' was' : 's were'} not added` with `This cave already keeps ${MB(MAX_TOTAL_BYTES)} of scans and photos in this browser, so ${noRoom.length} file${noRoom.length === 1 ? ' was' : 's were'} not added`.

Run `npm run test:localpages` → passes.

- [ ] **Step 3: Scan pages go through the key rule.** In `apps/web/src/lib/scans.svelte.ts`:
  - Import: add `scanPathOfKey, scanStoreKey,` to the `./local-pages` import (line 20).
  - In `storeLocal`, replace
    ```ts
    const kept = new Map((await idbPages.list(key)).map((p) => [p.path, p] as const));
    ```
    with
    ```ts
    const kept = new Map((await idbPages.list(key)).map((p) => [p.path, p] as const)); // store keys
    ```
    and replace `if (mergeAction(kept.get(path), { size: f.size, sha }) === 'same') continue;` and `await idbPages.put(key, path, f, { sha, type: f.type || typeOf(path) });` with
    ```ts
      const at = scanStoreKey(path);
      if (mergeAction(kept.get(at), { size: f.size, sha }) === 'same') continue;
      await idbPages.put(key, at, f, { sha, type: f.type || typeOf(path) });
    ```
  - In `addLocal`, replace `kept = [...kept.filter((k) => !fromLocal.has(k.path)), ...(await idbPages.list(key))];` with
    ```ts
      kept = [...kept.filter((k) => !fromLocal.has(k.path)), ...(await idbPages.list(key)).map((p) => ({ path: scanPathOfKey(p.path) ?? p.path, size: p.size }))];
    ```
    and before `const plan = planAdd(` nothing changes (photos stay in `kept`, so they count toward the 500 MB).
  - In `follow`, replace `        const stored = await allPages(id);` (server branch, 8 spaces) with
    ```ts
        const stored = (await allPages(id)).flatMap((pg) => { const path = scanPathOfKey(pg.path); return path ? [{ ...pg, path }] : []; });
    ```
    and replace `    stored = await allPages(id);` (local branch, 4 spaces) with
    ```ts
    stored = (await allPages(id)).flatMap((pg) => { const path = scanPathOfKey(pg.path); return path ? [{ ...pg, path }] : []; });
    ```
  - Search the file for any other `idbPages.remove(` or `idbPages.get(` with a page path (`grep -n "idbPages\." apps/web/src/lib/scans.svelte.ts`) and wrap its path argument in `scanStoreKey(...)`.

- [ ] **Step 4: `cave-pages.svelte.ts`.** Import `isPhotoPath` from `./photo-files`. Replace the `SAMPLE` constant and `cannotAdd`/`waitUntilAddable` with:

```ts
const sample = (what: string) => `Sample caves can’t keep ${what}. Start or open your own cave, then add them.`;

/** Why `what` (scans, photos) cannot be added to the open cave right now, or '' when they can. */
export function cannotAdd(what = 'scans'): string {
  if (!openCave.hasCave) return `Open or start a cave first: ${what} are kept with a cave.`;
  // A local cave (always, for a free user): the files are kept in this browser, and nothing here mentions the server.
  if (!onServer()) return localSample() ? sample(what) : '';
  if (!signedIn()) return `Sign in to add ${what}: they are kept with the cave on the CaveCAD server.`;
  if (isSampleCave()) return sample(what);
  if (room.role === 'watcher') return `You can look at this cave’s ${what} but not add them.`;
  if (room.status === 'error') return `This cave is not syncing, so ${what} cannot be added to it now.`;
  if (!engine.roomId()) {
    if (room.status === 'offline') return `Can’t reach the CaveCAD server, so ${what} can’t be added yet. Try again once it shows Synced.`;
    return 'This cave is still being put on the CaveCAD server. Try again in a moment.';
  }
  return '';
}

/**
 * Waits (up to `ms`) for the open cave to be on the server, when the only thing in the way is that it is still
 * being put there. Gives back what `cannotAdd` says after waiting.
 */
export async function waitUntilAddable(ms = 20_000, what = 'scans'): Promise<string> {
  const end = Date.now() + ms;
  for (;;) {
    const no = cannotAdd(what);
    if (!no || !onServer() || engine.roomId() || Date.now() >= end) return no; // a local cave never waits
    if (!signedIn() || isSampleCave() || !openCave.hasCave || room.status === 'error' || room.role === 'watcher') return no;
    await new Promise((r) => setTimeout(r, 400));
  }
}
```

In `pages` add `/** The cave's station photos on the server (files at `images/<id>.<ext>`), by path. */ photos: [] as CavePage[],` after `list`. In `refreshPages`, in the `if (!cave)` branch add `pages.photos = [];`, and replace `pages.list = got.scans;` with:

```ts
    pages.list = got.scans.filter((s) => !isPhotoPath(s.path)); // photos share the route, never the Scans list
    pages.photos = got.scans.filter((s) => isPhotoPath(s.path));
```

After `uploadPages` add:

```ts
/** Keeps one file with the open cave on the server at `path` (a photo under `images/`). The kept page, or null. */
export async function putPage(path: string, file: Blob): Promise<CavePage | null> {
  const cave = engine.roomId();
  const a = await serverAccess();
  if (!cave || !a) return null;
  return uploading(async () => {
    try {
      const res = await a.fetch(a.base + pathOf(cave, path), { method: 'PUT', headers: headersOf(a, 'application/octet-stream'), body: file, credentials: 'same-origin' });
      if (!res.ok) return null;
      const got = (await res.json()) as { scan: CavePage };
      await keepLocal(got.scan.sha, file);
      pages.photos = [...pages.photos.filter((p) => p.path !== got.scan.path), got.scan];
      return got.scan;
    } catch {
      return null;
    }
  });
}
```

`keepLocal` is declared lower in the file as a function declaration, so it is hoisted.

- [ ] **Step 5: Checks.** `cd apps/web && npm run test:localpages && npm run test:scanroot && npx svelte-check` → passes, `0 errors`.

- [ ] **Step 6: Commit.**

```bash
git add apps/web/src/lib/local-pages.ts apps/web/tests/localpages.check.ts apps/web/src/lib/scans.svelte.ts apps/web/src/lib/cave-pages.svelte.ts
git commit -m "web: local page store keeps photos and LiDAR keys beside scan pages" -m "Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>"
```

---

### Task 7: The server keeps HEIC photos

**Goal:** A member's server cave can keep a phone's HEIC/HEIF photos through the existing scan-file route.

**Files:**
- Modify: `apps/server/src/scans.ts` (`TYPES`, line 16)
- Modify: `apps/server/tests/scans.test.ts`
- Test: `apps/server/tests/scans.test.ts`

**Acceptance Criteria:**
- [ ] `scanPath('images/<id>.heic')` and `.HEIF` are accepted; a `.txt` is still `bad-type`.
- [ ] The whole server suite passes.

**Verify:** `cd apps/server && node --test tests/scans.test.ts` → all tests pass

**Steps:**

- [ ] **Step 1: Write the failing test.** Append to `apps/server/tests/scans.test.ts`:

```ts
test('a phone photo (HEIC or HEIF) is kept beside the scans', () => {
  assert.equal(scanPath('images/01J9Z8Q4V6W2X3Y4Z5A6B7C8D9.heic'), 'images/01J9Z8Q4V6W2X3Y4Z5A6B7C8D9.heic');
  assert.equal(scanPath('images/01J9Z8Q4V6W2X3Y4Z5A6B7C8D9.HEIF'), 'images/01J9Z8Q4V6W2X3Y4Z5A6B7C8D9.HEIF');
  assert.throws(() => scanPath('images/notes.txt'), /bad-type/);
});
```

`cd apps/server && node --test tests/scans.test.ts` → FAIL (`bad-type` thrown for `.heic`).

- [ ] **Step 2: Implement.** In `apps/server/src/scans.ts` replace the `TYPES` line with:

```ts
const TYPES: Record<string, string> = { png: 'image/png', jpg: 'image/jpeg', jpeg: 'image/jpeg', webp: 'image/webp', gif: 'image/gif', tif: 'image/tiff', tiff: 'image/tiff', pdf: 'application/pdf', heic: 'image/heic', heif: 'image/heif' };
```

and change its doc comment to `/** The kinds of file a page or a station photo can be, by extension. */`.

- [ ] **Step 3: Run.** `cd apps/server && node --test tests/scans.test.ts && npm test` → all pass.

- [ ] **Step 4: Commit.**

```bash
git add apps/server/src/scans.ts apps/server/tests/scans.test.ts
git commit -m "server: keep HEIC/HEIF station photos with a cave" -m "Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>"
```

---

### Task 8: Desktop: photos written into the cave folder's images/

**Goal:** The desktop app writes a photo into `<cave>/images/` (never replacing a different file) and reads it back, HEIC included, without letting HEIC into the Scans folder listing.

**Files:**
- Modify: `apps/desktop/src-tauri/src/files.rs` (`EXTENSIONS` block lines 9-12, `wanted` lines 25-30, `read` lines 84-91, `write` lines 133-…; tests)
- Modify: `apps/desktop/src-tauri/src/lib.rs` (commands after `write_scan` near line 113; `generate_handler!` near line 336)
- Modify: `apps/web/src/lib/desktop.ts` (after `writeScanNative`, line 78)
- Modify: `apps/web/src/lib/cavefolder.svelte.ts` (after `homeScansPath`)
- Test: `apps/desktop/src-tauri/src/files.rs`

**Acceptance Criteria:**
- [ ] `write_photo(images, "<id>.heic", …)` writes and `read_photo` reads it back; a `.txt` and a path out of the folder are refused.
- [ ] A missing `images/` inside an existing cave folder is made; a cave folder that is not there is never made.
- [ ] `read(images, "<id>.heic")` (the scans reader) still refuses HEIC.
- [ ] `cargo test`, `cargo clippy --all-targets -- -D warnings` in `apps/desktop/src-tauri` pass; `npx svelte-check` 0 errors.

**Verify:** `cd apps/desktop/src-tauri && cargo test files:: && cargo clippy --all-targets -- -D warnings` → tests pass, no warnings

**Steps:**

- [ ] **Step 1: Write the failing test.** In the `tests` module of `apps/desktop/src-tauri/src/files.rs` add:

```rust
    #[test]
    fn writes_and_reads_a_photo_in_images_heic_included() {
        let cave = tree("photo");
        let images = cave.join("images");
        let name = "01J9Z8Q4V6W2X3Y4Z5A6B7C8D9.heic";
        assert_eq!(write_photo(&images, name, b"heic").unwrap(), name);
        assert_eq!(read_photo(&images, name).unwrap(), b"heic");
        assert!(write_photo(&images, "notes.txt", b"x").is_err(), "not a photo");
        assert!(write_photo(&images, "../out.jpg", b"x").is_err(), "outside the folder");
        assert!(
            write_photo(&cave.join("gone/images"), "a.jpg", b"x").is_err(),
            "a cave folder that is not there is never made"
        );
        assert!(!cave.join("gone").exists());
        assert!(read(&images, name).is_err(), "a HEIC photo is not a scan page");
        let _ = fs::remove_dir_all(cave);
    }
```

`cd apps/desktop/src-tauri && cargo test files::` → compile error `cannot find function 'write_photo'`.

- [ ] **Step 2: Implement in `files.rs`.** After the `EXTENSIONS` constant add:

```rust
/// Photos a cave keeps in its `images/` folder: what phone cameras write, HEIC included.
const PHOTO_EXTENSIONS: &[&str] = &["jpg", "jpeg", "png", "heic", "heif", "webp"];
```

Replace `fn wanted` with:

```rust
fn has_extension(name: &str, list: &[&str]) -> bool {
    Path::new(name)
        .extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| list.contains(&e.to_ascii_lowercase().as_str()))
}

fn wanted(name: &str) -> bool {
    has_extension(name, EXTENSIONS)
}

fn photo_file(name: &str) -> bool {
    has_extension(name, PHOTO_EXTENSIONS)
}
```

Rename the body of `pub fn read` into `fn read_checked(root: &Path, rel: &str, ok: fn(&str) -> bool, what: &str) -> io::Result<Vec<u8>>` (replace `if !wanted(rel) { return Err(io::Error::other("that is not a scan")); }` with `if !ok(rel) { return Err(io::Error::other(format!("that is not a {what}"))); }`) and add:

```rust
/// One page's bytes.
pub fn read(root: &Path, rel: &str) -> io::Result<Vec<u8>> {
    read_checked(root, rel, wanted, "scan")
}

/// One photo's bytes, from a cave's `images/` folder.
pub fn read_photo(root: &Path, rel: &str) -> io::Result<Vec<u8>> {
    read_checked(root, rel, photo_file, "photo")
}
```

Rename `pub fn write` to `fn write_checked(root: &Path, rel: &str, bytes: &[u8], ok: fn(&str) -> bool, what: &str) -> io::Result<String>` the same way (its `if !wanted(rel)` becomes `if !ok(rel)` with `format!("that is not a {what}")`), keep its doc comment, and add:

```rust
/// Writes a page into the scans folder `root` (see [`write_checked`]: never replaces anything).
pub fn write(root: &Path, rel: &str, bytes: &[u8]) -> io::Result<String> {
    write_checked(root, rel, bytes, wanted, "scan")
}

/// Writes a photo into a cave's `images/` folder `root`, never replacing anything. `images/` is made when the cave folder
/// holding it exists (a cave made before it had one); a cave folder that is not there is never made.
pub fn write_photo(root: &Path, rel: &str, bytes: &[u8]) -> io::Result<String> {
    if !root.exists() && root.parent().is_some_and(Path::is_dir) {
        fs::create_dir(root)?;
    }
    write_checked(root, rel, bytes, photo_file, "photo")
}
```

- [ ] **Step 3: Commands.** In `apps/desktop/src-tauri/src/lib.rs`, after `fn write_scan` add:

```rust
/// Writes a photo into a cave's `images/` folder (bytes in the body; `x-root`, the folder, and `x-rel`, the photo's
/// name in it, in headers). Never replaces anything, as `write_scan`. Gives back the name it is at.
#[tauri::command]
fn write_photo(request: Request) -> Result<String, String> {
    let root = header(&request, "x-root")?;
    let rel = header(&request, "x-rel")?;
    files::write_photo(&PathBuf::from(root), &rel, body(&request)?).map_err(|e| e.to_string())
}

/// One photo's bytes, straight from a cave's `images/` folder (never from outside it).
#[tauri::command]
async fn read_photo(root: String, rel: String) -> Result<Response, String> {
    files::read_photo(&PathBuf::from(root), &rel)
        .map(Response::new)
        .map_err(|e| e.to_string())
}
```

and in `tauri::generate_handler![` add `write_photo,` and `read_photo,` after `write_scan,`.

- [ ] **Step 4: Web side.** In `apps/web/src/lib/desktop.ts` after `writeScanNative` add:

```ts
/** Writes a photo into a cave's `images/` folder (never replacing a different file). Gives back its name there. */
export const writePhotoNative = (root: string, rel: string, bytes: Uint8Array): Promise<string> => send('write_photo', bytes, { 'x-root': root, 'x-rel': rel });

/** A photo's bytes, straight from a cave's `images/` folder. */
export const readPhotoNative = (root: string, rel: string): Promise<ArrayBuffer> => call('read_photo', { root, rel });
```

In `apps/web/src/lib/cavefolder.svelte.ts` import `PHOTO_DIR` from `./photo-files` and after `homeScansPath` add:

```ts
/** The real path of the cave's `images/` (desktop app: its photos), or '' for a browser folder. */
export const homeImagesPath = (home: Home): string => (home.kind === 'path' ? join(home.path, PHOTO_DIR) : '');
```

- [ ] **Step 5: Checks (desktop rule: both desktop commands too).**

```bash
cd apps/desktop/src-tauri && cargo test && cargo clippy --all-targets -- -D warnings
cd ../../web && npx svelte-check
cd ../desktop && npm run build:debug
```
Expected: tests pass, clippy clean, `0 errors`, the `.app` builds (the final updater-signing step may fail without `TAURI_SIGNING_PRIVATE_KEY`; the `.app` is built by then).

- [ ] **Step 6: Commit.**

```bash
git add apps/desktop/src-tauri/src/files.rs apps/desktop/src-tauri/src/lib.rs apps/web/src/lib/desktop.ts apps/web/src/lib/cavefolder.svelte.ts
git commit -m "desktop: write and read station photos in the cave folder's images/" -m "Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>"
```

---

### Task 9: The photos store in the web app

**Goal:** One module lists the open cave's photos after every change, finds each picture where the cave keeps it, checks it against the recorded size and SHA-256 (ok, changed, missing), and adds photos: the entry is one undoable edit in the given panel, the picture is kept with the cave.

**Files:**
- Create: `apps/web/src/lib/photos.svelte.ts`
- Modify: `apps/web/src/App.svelte` (import near line 49; start near line 239; stop near line 265)
- Test: `npx svelte-check`; behaviour checked by hand in Task 14

**Acceptance Criteria:**
- [ ] `photos.list` follows `cave.version`; `photos.status[id]` is `ok`, `changed` or `missing`; `photos.urls[id]` is an object URL for a found picture.
- [ ] `addPhotos` refuses with `cannotAdd('photos')` (sample cave, watcher …) and with no station; refuses non-photos and files over 25 MB in words; undoes the entry when the picture could be kept nowhere.
- [ ] Local cave: picture stored in the page store at `images/<id>.<ext>` (or held until the cave has its shelf id); desktop cave folder: also written to `<cave>/images/`; server cave: `putPage`.
- [ ] `npx svelte-check` 0 errors.

**Verify:** `cd apps/web && npx svelte-check` → `0 errors`

**Steps:**

- [ ] **Step 1: Write** `apps/web/src/lib/photos.svelte.ts`:

```ts
// The open cave's station photos in this browser: the list from the engine, each picture found where the cave keeps it
// (this browser's page store for a local cave, the cave's own `images/` folder in the desktop app, the CaveCAD server
// for a member's cave) and checked against the size and SHA-256 the cave recorded, and adding photos: the entry is one
// undoable edit in the panel that took it, the picture is kept beside the cave's scan pages. A picture that is missing
// or changed is a status (the panel and the Map name the file), never damage. The rules are in photo-files.ts.
import { untrack } from 'svelte';
import { engine, type PhotoInfo, type Scope } from './engine';
import { cave, changed } from './cave.svelte';
import { shelf } from './shelf.svelte';
import { idbPages } from './local-pages-idb';
import { planAdd, storageMessage } from './local-pages';
import { cannotAdd, fetchPage, onServer, pages, putPage, refreshPages } from './cave-pages.svelte';
import { isDesktop, readPhotoNative, writePhotoNative } from './desktop';
import { currentHome, homeImagesPath } from './cavefolder.svelte';
import { photoExt, photoFileName, photoProblem, sha256Hex } from './photo-files';

export type PhotoStatus = 'ok' | 'missing' | 'changed' | 'loading';

export const photos = $state({
  list: [] as PhotoInfo[],
  /** Object URLs of the pictures found, by photo id. */
  urls: {} as Record<string, string>,
  status: {} as Record<string, PhotoStatus>,
  /** What the last add said, or ''. */
  message: '',
  busy: false,
});

/** Pictures added before a new local cave had its shelf id, by path: held here and stored once it has one. */
const pending = new Map<string, Blob>();
/** Pictures found this session, by path. */
const found = new Map<string, Blob>();

async function findPicture(p: PhotoInfo): Promise<Blob | null> {
  const mem = found.get(p.path) ?? pending.get(p.path);
  if (mem) return mem;
  if (!onServer() && shelf.currentId) {
    try {
      const got = await idbPages.get(shelf.currentId, p.path);
      if (got) return got.blob;
    } catch {
      /* storage blocked: try the folder */
    }
  }
  const home = currentHome();
  if (isDesktop() && home?.kind === 'path') {
    try {
      return new Blob([await readPhotoNative(homeImagesPath(home), photoFileName(p.path))]);
    } catch {
      /* not in the folder */
    }
  }
  const page = pages.photos.find((pg) => pg.path === p.path);
  return page ? fetchPage(page) : null;
}

let seq = 0;

/** Reads the photos again and finds (and checks) the pictures not found yet. */
export async function refreshPhotos(): Promise<void> {
  const mine = ++seq;
  let list: PhotoInfo[] = [];
  try {
    list = engine.photoList();
  } catch {
    list = []; // the engine has not loaded yet
  }
  photos.list = list;
  const settled = (id: string) => photos.status[id] === 'ok' || photos.status[id] === 'changed';
  if (onServer() && list.some((p) => !settled(p.id) && !pages.photos.some((pg) => pg.path === p.path))) await refreshPages();
  for (const p of list) {
    if (settled(p.id)) continue;
    photos.status[p.id] = 'loading';
    const blob = await findPicture(p);
    if (mine !== seq) return;
    if (!blob) {
      photos.status[p.id] = 'missing';
      continue;
    }
    found.set(p.path, blob);
    photos.status[p.id] = blob.size === p.size && (await sha256Hex(blob)) === p.sha ? 'ok' : 'changed';
    photos.urls[p.id] ??= URL.createObjectURL(blob);
  }
}

/** Forgets the pictures of the cave that was open. */
function forget() {
  for (const u of Object.values(photos.urls)) URL.revokeObjectURL(u);
  photos.urls = {};
  photos.status = {};
  photos.list = [];
  photos.message = '';
  found.clear();
  pending.clear();
}

async function flushPending(key: string): Promise<void> {
  if (!key || onServer() || !pending.size) return;
  const todo = [...pending];
  pending.clear();
  for (const [path, blob] of todo) {
    try {
      await idbPages.put(key, path, blob, { sha: await sha256Hex(blob), type: blob.type });
      found.set(path, blob);
    } catch (e) {
      photos.message = storageMessage(e);
      pending.set(path, blob);
    }
  }
}

/**
 * Follows the open cave: its photos are listed again after every change, and pictures added before a new local cave had
 * its shelf id are kept under it once it has one. Call once, at start-up.
 */
export function startPhotos(): () => void {
  let opened = -1;
  return $effect.root(() => {
    $effect(() => {
      void cave.version;
      const now = cave.opened;
      untrack(() => {
        if (now !== opened) {
          forget();
          opened = now;
        }
        void refreshPhotos();
      });
    });
    $effect(() => {
      const key = shelf.currentId;
      untrack(() => void flushPending(key));
    });
  });
}

/** Keeps a picture where the open cave keeps its files. `kept` false when it is kept nowhere. */
async function keepPicture(path: string, file: Blob, sha: string): Promise<{ kept: boolean; message: string }> {
  found.set(path, file);
  let kept = false;
  let message = '';
  if (onServer()) {
    kept = !!(await putPage(path, file));
    if (!kept) message = 'The photo could not be uploaded. Add it again to retry.';
  } else if (!shelf.currentId) {
    pending.set(path, file); // a cave just started: stored as soon as it has its shelf id
    kept = true;
  } else {
    try {
      const plan = planAdd(await idbPages.list(shelf.currentId), [{ path, size: file.size }]);
      if (plan.accept.length) {
        await idbPages.put(shelf.currentId, path, file, { sha, type: file.type });
        kept = true;
      } else message = plan.reason;
    } catch (e) {
      message = storageMessage(e);
    }
  }
  const home = currentHome();
  if (isDesktop() && home?.kind === 'path') {
    try {
      const name = photoFileName(path);
      const at = await writePhotoNative(homeImagesPath(home), name, new Uint8Array(await file.arrayBuffer()));
      kept = true;
      if (at !== name) message = `A different file already had this photo’s name in the images folder, so it was written as ${at}.`;
    } catch {
      message ||= 'The photo could not be written to the cave’s images folder.';
    }
  }
  return { kept, message };
}

/** Where new photos go: a station id (the Photos panel's picked station), or the label of the station stood at (the phone). */
export interface PhotoTarget {
  station: string;
  label: string;
}

/**
 * Adds photos to the open cave, each tied to `at`, each one undoable edit in `scope` (the panel it was added in).
 * `aim`: the camera's heading and tilt when the shutter screen opened (the phone's camera button), else nothing measured.
 * Gives back what to tell the person, or ''.
 */
export async function addPhotos(files: File[], at: PhotoTarget, scope: Scope, aim: { heading: number | null; tilt: number | null } = { heading: null, tilt: null }): Promise<string> {
  const no = cannotAdd('photos');
  if (no) return (photos.message = no);
  if (!at.station && !at.label.trim()) return (photos.message = 'Pick a station first: a photo is kept at a station.');
  const said: string[] = [];
  photos.busy = true;
  try {
    for (const f of files) {
      const problem = photoProblem(f.name, f.size, f.type);
      if (problem) {
        said.push(problem);
        continue;
      }
      const sha = await sha256Hex(f);
      const r = engine.photoAdd(
        { ext: photoExt(f.name, f.type)!, sha, size: f.size, station: at.station, label: at.label, caption: '', heading: aim.heading, tilt: aim.tilt, taken_at: new Date(f.lastModified || Date.now()).toISOString() },
        scope,
      );
      if (typeof r === 'string') {
        said.push(r.replace(/^error: /, ''));
        continue;
      }
      const kept = await keepPicture(r.path, f, sha);
      if (!kept.kept) engine.undo(scope); // the picture is kept nowhere: the entry goes too
      if (kept.message) said.push(kept.message);
    }
  } finally {
    photos.busy = false;
    changed();
  }
  photos.message = said.join(' ');
  return photos.message;
}
```

- [ ] **Step 2: Start it.** In `apps/web/src/App.svelte` add `import { startPhotos } from './lib/photos.svelte';` after the `./lib/scans.svelte` import; after `const stopLocalScans = startLocalScans(); ...` add `const stopPhotos = startPhotos(); // the open cave's photos and their pictures`; after `stopLocalScans();` add `stopPhotos();`.

- [ ] **Step 3: Type-check.** `cd apps/web && npx svelte-check` → `0 errors`. If `fetchPage` or `pages` changed shape in PR #83, adapt to `cave-pages.svelte.ts` as it is (it was unchanged by PR #83 when this plan was written).

- [ ] **Step 4: Commit.**

```bash
git add apps/web/src/lib/photos.svelte.ts apps/web/src/App.svelte
git commit -m "web: the open cave's photos: pictures found, checked and kept with the cave" -m "Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>"
```

---

### Task 10: Photo caption and station in the property registry

**Goal:** A photo is a subject of the property registry: its Note is its caption and its Station moves it, so any selection of photos (alone or with other objects) shows and edits what they share, on the desktop ribbon and the phone's settings strip.

**Files:**
- Modify: `apps/web/src/lib/properties.ts` (`SubjectType`, `GROUPS`)
- Modify: `apps/web/src/lib/note-prop.ts` (`NoteIO`, `NoteData`, read/write)
- Create: `apps/web/src/lib/photo-props.ts`
- Modify: `apps/web/src/lib/property-defs.ts` (types, `PROPERTIES`, `loadSubjects`)
- Modify: `apps/web/tests/properties.check.ts`
- Modify: `apps/web/src/lib/cave.svelte.ts` (`PickKind` line 44, `multi` line 59)
- Create: `apps/web/src/components/PhotoTab.svelte`
- Modify: `apps/web/src/lib/inspectors.ts`
- Modify: `apps/web/src/components/Ribbon.svelte` (line 192)
- Modify: `apps/web/src/components/PhoneObjectSettings.svelte` (lines 37-45)
- Test: `apps/web/tests/properties.check.ts`

**Acceptance Criteria:**
- [ ] A photo reads its caption as its Note; writing the Note to several photos writes only those that differ, through `setPhotoCaption`.
- [ ] A photo and a station share exactly the Note.
- [ ] Two photos share `photo.station`; different stations read VARIOUS; a waiting photo reads ''; a station has no `photo.station`.
- [ ] `npm run test:properties` prints `properties ok`; `npx svelte-check` 0 errors.

**Verify:** `cd apps/web && npm run test:properties` → `properties ok`

**Steps:**

- [ ] **Step 1: Write the failing cases.** In `apps/web/tests/properties.check.ts`, add to the stand-in `io` object (after `setScanNote`) the line `setPhotoCaption: (id: string, t: string) => (calls.push(\`photoCaption ${id}=${t}\`), 'ok'),` and before `if (bad) process.exit(1);` add:

```ts
// A photo: its Note is its caption (lib/note-prop.ts), and its Station moves it (lib/photo-props.ts)
const photoN = (id: string, caption = ''): N => ({ type: 'photo', id, data: { photo: { caption } } });
ok(real.read(photoN('p1', 'the squeeze')) === 'the squeeze', 'a photo reads its caption as its Note');
calls.length = 0;
writeAll([photoN('p2', 'old'), photoN('p3', 'new')], real, 'new');
ok(calls.join('|') === 'photoCaption p2=new', `a caption change goes to each photo that differs (got ${calls.join('|')})`);
ok(commonProps([photoN('p4'), station('s7', [])], [real]).map((p) => p.id).join() === 'note', 'a photo and a station share the Note');

import { photoStationProp, type PhotoData } from '../src/lib/photo-props.ts';
type P = Subject<PhotoData>;
const moved: string[] = [];
const stationP = photoStationProp<P>({ photoMove: (ids, st) => (moved.push(`${ids.join()}>${st}`), 'ok') }, (s) => s.data, () => [['A', 'A1'], ['B', 'A2']]);
const ph = (id: string, at: string | null): P => ({ type: 'photo', id, data: { station: at } });
ok(commonProps([ph('p1', 'A'), ph('p2', 'B')], [stationP]).length === 1, 'two photos share the Station setting');
ok(sharedValue([ph('p1', 'A'), ph('p2', 'B')], stationP).various, 'photos at different stations read VARIOUS');
ok(sharedValue([ph('p1', 'A'), ph('p3', 'A')], stationP).value === 'A', 'photos at one station show it');
ok(stationP.read(ph('p4', null)) === '', 'a waiting photo has no station yet');
writeAll([ph('p1', 'A'), ph('p2', 'B')], stationP, 'B');
ok(moved.join('|') === 'p1>B', 'only the photo not already there is moved');
ok(commonProps([ph('p1', 'A'), { type: 'station', id: 's', data: { station: null } }], [stationP]).length === 0, 'a station has no Station setting');
```

`cd apps/web && npm run test:properties` → FAIL (`photo-props.ts` not found; a photo's Note is read as a drawn object).

- [ ] **Step 2: Engine-free parts.**
  - `apps/web/src/lib/properties.ts`: `export type SubjectType = 'station' | 'shot' | 'drawn' | 'scan' | 'photo';` and `GROUPS = ['Note', 'Symbol', 'Line', 'Text format', 'Leader', 'Dimensions', 'Measured', 'Flags', 'Mark', 'Scan', 'Photo'] as const;`.
  - `apps/web/src/lib/note-prop.ts`: add the header line `//  - a station photo: its caption`; in `NoteIO` add `setPhotoCaption(id: string, text: string): string;`; in `NoteData` add `photo?: { caption: string };`; in `read` add `if (s.type === 'photo') return d.photo!.caption;` before the `scan` line; in `write` add `if (s.type === 'photo') return io.setPhotoCaption(s.id, text(v));` before the `scan` line.
  - Create `apps/web/src/lib/photo-props.ts`:

```ts
// The setting of a station photo that is not its Note (a photo's Note is its caption, see note-prop.ts): which station it
// is at. Engine-free (the engine comes in as `PhotoIO`), so the rule is testable without the browser build.
import type { Prop, Subject } from './properties';

/** The engine call the Station write goes through. */
export interface PhotoIO {
  photoMove(ids: string[], station: string): string;
}
/** What the Station reads from a photo subject. */
export interface PhotoData {
  station: string | null;
}

/** A photo's Station: a choice of the cave's stations; a change moves the photo there (and out of waiting for a label). */
export function photoStationProp<S extends Subject>(io: PhotoIO, data: (s: S) => PhotoData, stations: () => [string, string][]): Prop<S> {
  return {
    id: 'photo.station',
    label: 'Station',
    group: 'Photo',
    control: 'select',
    options: stations,
    applies: (s) => s.type === 'photo',
    read: (s) => data(s).station ?? '',
    write: (s, v) => (v ? io.photoMove([s.id], String(v)) : 'error: pick a station'),
  };
}
```

Run `npm run test:properties` → `properties ok`.

- [ ] **Step 3: The registry.** In `apps/web/src/lib/property-defs.ts`:
  - Import `type PhotoInfo` from `./engine` (add to the existing engine import) and `import { photoStationProp } from './photo-props';`.
  - After `ScanSubject` add `export type PhotoSubject = Subject<PhotoInfo> & { type: 'photo' };` and make `AnySubject = StationSubject | ShotSubject | DrawnSubject | ScanSubject | PhotoSubject;`.
  - After `const drawn = ...` add:

```ts
const photoOf = (s: Subject): PhotoInfo => s.data as PhotoInfo;
/** The cave's stations as choices ([id, label]), for a photo's Station. */
const stationChoices = (): [string, string][] => {
  try {
    return engine.stationRows(cave.adjusted).map((r) => [r.id, r.station] as [string, string]);
  } catch {
    return [];
  }
};
```

  - In the `noteProp(` data function add `photo: s.type === 'photo' ? { caption: photoOf(s).caption } : undefined,`.
  - In `PROPERTIES` after `...SCAN_PROPERTIES,` add `photoStationProp(engine, (s) => ({ station: photoOf(s).station }), stationChoices),`.
  - `loadSubjects` signature: `sel: { stations: string[]; shots: string[]; drawn: string[]; scans?: string[]; photos?: string[] }`, and before `return out;`:

```ts
  if (sel.photos?.length) {
    const all = engine.photoList();
    for (const id of sel.photos) {
      const data = all.find((p) => p.id === id);
      if (data) out.push({ type: 'photo', id, data });
    }
  }
```

- [ ] **Step 4: Photos can be picked.** In `apps/web/src/lib/cave.svelte.ts`: `export type PickKind = '' | 'station' | 'leg' | 'splay' | 'halo' | 'viewframe' | 'scan' | 'sectiongrid' | 'photo';` and `const multi = (k: PickKind) => k === 'station' || k === 'leg' || k === 'splay' || k === 'scan' || k === 'photo';`.

- [ ] **Step 5: The ribbon tab.** Create `apps/web/src/components/PhotoTab.svelte`:

```svelte
<script lang="ts">
  // The contextual tab of picked photos (in the Photos panel): where each is and its caption, straight from the property
  // registry (lib/property-defs.ts: the photo's Station, and its Note, which is its caption). Several picked photos show
  // what they share and change together, one undo step in the Photos panel's history.
  import PicksTab from './PicksTab.svelte';
  import { cave } from '../lib/cave.svelte';
  import { loadSubjects } from '../lib/property-defs';

  let { part }: { part: string; kind?: string } = $props();
  const ids = $derived(cave.picks.filter((p) => p.kind === 'photo').map((p) => p.id));
  const subjects = $derived.by(() => {
    void cave.version; // read again after a change
    return loadSubjects({ stations: [], shots: [], drawn: [], photos: ids });
  });
  const what = $derived.by(() => {
    const s = subjects[0];
    if (subjects.length !== 1 || s?.type !== 'photo') return `${subjects.length} photos`;
    return s.data.station_label ? `Photo at ${s.data.station_label}` : 'Photo (no station yet)';
  });
</script>

{#if part === 'info'}
  <div class="info" title={what}>{what}</div>
{:else}
  <PicksTab part={part} {subjects} />
{/if}

<style>
  .info { display: flex; align-items: center; height: 100%; max-width: 220px; font-size: 12px; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
</style>
```

In `apps/web/src/lib/inspectors.ts` import `PhotoTab from '../components/PhotoTab.svelte'` and add to `INSPECTORS`:

```ts
  // a station photo: its Station and caption come from the property registry
  photo: { title: 'Photo', groups: [{ name: 'Photo', part: 'info' }, { name: 'Station', part: 'Photo' }, { name: 'Caption', part: 'Note' }], component: PhotoTab },
```

- [ ] **Step 6: Several picks, desktop and phone.** `Ribbon.svelte` line 192: `return loadSubjects({ stations: of('station'), shots: of('leg', 'splay'), drawn: lineIds, scans: of('scan'), photos: of('photo') });`. In `PhoneObjectSettings.svelte`: after the `scanIds` line add `const photoIds = $derived(picks.filter((p) => p.kind === 'photo').map((p) => p.id));`; make the subjects call `loadSubjects({ stations: stationIds, shots: shotIds, drawn: ids, scans: scanIds, photos: photoIds })`; in `multiTitle` replace `...count(scanIds.length, 'scan', 'scans')].join(', '));` with `...count(scanIds.length, 'scan', 'scans'), ...count(photoIds.length, 'photo', 'photos')].join(', '));`.

- [ ] **Step 7: Checks.** `cd apps/web && npm run test:properties && npm run test:registry && npx svelte-check` → `properties ok`, registry passes, `0 errors`.

- [ ] **Step 8: Commit.**

```bash
git add apps/web/src/lib/properties.ts apps/web/src/lib/note-prop.ts apps/web/src/lib/photo-props.ts apps/web/src/lib/property-defs.ts apps/web/tests/properties.check.ts apps/web/src/lib/cave.svelte.ts apps/web/src/components/PhotoTab.svelte apps/web/src/lib/inspectors.ts apps/web/src/components/Ribbon.svelte apps/web/src/components/PhoneObjectSettings.svelte
git commit -m "web: photo caption and station in the property registry; photos can be picked" -m "Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>"
```

---

### Task 11: The Photos panel

**Goal:** A dockable Photos panel (a third Notebook view on the phone) lists the picked station's photos or every photo grouped by station, opens a full-size view with caption, station, heading and tilt, adds photos by button or drop to the picked station, removes them, and has its own Undo and Redo. It has a Handbook page.

**Files:**
- Create: `apps/web/src/panels/PhotosPanel.svelte`
- Modify: `apps/web/src/lib/workspace.svelte.ts` (import after `ScansPanel`; `PANELS` after `scans`)
- Modify: `apps/web/src/lib/capabilities.ts` (`FREE_PANELS`, `FREE_HANDBOOK`)
- Modify: `apps/web/src/lib/phone.svelte.ts` (`NotebookView`, `PANEL_TO_TAB`)
- Modify: `apps/web/src/components/PhoneNotebook.svelte`
- Create: `apps/web/src/handbook/pages/photos.md`
- Modify: `apps/web/src/handbook/index.json`
- Create: `apps/web/src/handbook/shots/photos.png`; Modify: `apps/web/src/handbook/shots.json` (both by `tools/handbook-shots.mjs`)
- Test: `apps/web/tests/capabilities.check.ts`, `apps/web/tests/handbook.check.ts`

**Acceptance Criteria:**
- [ ] View > Photos opens the panel; on the phone, Notebook shows a third segment that opens it.
- [ ] With a station picked, only its photos show; with nothing picked, every photo grouped by station, waiting ones under "Waiting for station …".
- [ ] A missing picture shows "Missing: <file>"; a changed one shows "Changed".
- [ ] Add photos (and a drop) tie pictures to the picked station; with none picked it says to pick a station.
- [ ] Remove takes the picked photos out; the panel's Undo (and Ctrl/Cmd+Z in the panel) brings them back; Undo never touches another panel's work.
- [ ] `npm run test:capabilities` and `npm run test:handbook` pass; `npx svelte-check` 0 errors.

**Verify:** `cd apps/web && npm run test:capabilities && npm run test:handbook && npx svelte-check` → all pass, `0 errors`

**Steps:**

- [ ] **Step 1: See the audits fail first.** Add the panel entry only: in `workspace.svelte.ts` import `PhotosPanel from '../panels/PhotosPanel.svelte';` and in `PANELS` after `scans` add `photos: { title: 'Photos', component: PhotosPanel, width: 420, openWithin: 'scans' },`. Create a placeholder-free minimal panel file by writing the full component of Step 2 first, then run `cd apps/web && npm run test:capabilities && npm run test:handbook` → FAIL `panel "photos" is classified` and `panel "photos" has no Handbook page`.

- [ ] **Step 2: Write** `apps/web/src/panels/PhotosPanel.svelte`:

```svelte
<script lang="ts">
  // The Photos panel: the station photos of the open cave. With a station picked (on the Map, in the Stations table) it
  // lists that station's photos; with nothing picked, every photo grouped by station, the ones waiting for their station
  // last. Click a photo to pick it (its Station and caption are on the ribbon, or the phone's settings strip, from the
  // property registry); double-click it (or tap a picked one on the phone) for the full-size view. Add photos (or drop
  // pictures on the panel) to tie them to the picked station. The panel keeps its own Undo and Redo (scope `photos`).
  import type { Snippet } from 'svelte';
  import { ImagePlus, Trash2, X } from '@lucide/svelte';
  import PanelUndo from '../components/PanelUndo.svelte';
  import { cave, changed, clearPick, setPick, togglePick } from '../lib/cave.svelte';
  import { engine, type PhotoInfo } from '../lib/engine';
  import { phone } from '../lib/phone.svelte';
  import { addPhotos, photos } from '../lib/photos.svelte';
  import { aimText, groupPhotos, photoFileName } from '../lib/photo-files';

  let { compact = false, lead }: { compact?: boolean; lead?: Snippet } = $props();

  /** The station whose photos are listed ('' for every photo): follows the picked station, kept while a photo is picked. */
  let at = $state('');
  $effect(() => {
    const picks = cave.picks;
    const s = picks.find((p) => p.kind === 'station')?.id;
    if (s) at = s;
    else if (!picks.length) at = '';
  });
  const atLabel = $derived.by(() => {
    void cave.version;
    try {
      return at ? (engine.stationDetail(at, cave.adjusted)?.label ?? '') : '';
    } catch {
      return '';
    }
  });
  const shown = $derived(at ? photos.list.filter((p) => p.station === at) : []);
  const groups = $derived(at ? [] : groupPhotos(photos.list));
  const picked = $derived(new Set(cave.picks.filter((p) => p.kind === 'photo').map((p) => p.id)));
  let full = $state('');
  const fullPhoto = $derived(photos.list.find((p) => p.id === full) ?? null);
  let broken = $state<Record<string, boolean>>({});
  let input: HTMLInputElement;
  let message = $state('');

  async function add(files: FileList | File[] | null | undefined) {
    if (!files?.length) return;
    message = await addPhotos([...files], { station: at, label: '' }, 'photos');
  }
  function click(id: string, e: MouseEvent) {
    if (phone.on && picked.has(id)) full = id;
    else if (e.shiftKey || e.metaKey || e.ctrlKey || phone.on) togglePick('photo', id);
    else setPick('photo', id);
  }
  function remove(ids: string[]) {
    const r = engine.photoRemove(ids);
    message = r === 'ok' ? '' : r.replace(/^error: /, '');
    if (ids.includes(full)) full = '';
    clearPick();
    changed();
  }
  function onKey(e: KeyboardEvent) {
    if (e.key === 'Escape') {
      full = '';
      return;
    }
    if (!(e.ctrlKey || e.metaKey) || e.key.toLowerCase() !== 'z') return;
    e.preventDefault();
    if (e.shiftKey ? engine.redo('photos') : engine.undo('photos')) changed();
  }
  const placeholder = (p: PhotoInfo) =>
    photos.status[p.id] === 'loading' ? 'Loading…' : photos.status[p.id] === 'missing' ? `Missing: ${photoFileName(p.path)}` : `No preview: ${photoFileName(p.path)}`;
</script>

{#snippet thumb(p: PhotoInfo)}
  <button class="thumb" class:on={picked.has(p.id)} title={p.caption || photoFileName(p.path)} onclick={(e) => click(p.id, e)} ondblclick={() => (full = p.id)}>
    {#if photos.urls[p.id] && !broken[p.id]}
      <img src={photos.urls[p.id]} alt={p.caption || 'Station photo'} loading="lazy" onerror={() => (broken[p.id] = true)} />
    {:else}
      <span class="ph">{placeholder(p)}</span>
    {/if}
    {#if photos.status[p.id] === 'changed'}<span class="warn" title="This is not the picture the cave recorded">Changed</span>{/if}
    {#if p.caption}<span class="cap">{p.caption}</span>{/if}
  </button>
{/snippet}

<!-- svelte-ignore a11y_no_noninteractive_element_interactions: the panel takes Escape and Ctrl/Cmd+Z for its own history -->
<div
  class="panel"
  class:compact
  role="region"
  aria-label="Photos"
  tabindex="-1"
  onkeydown={onKey}
  ondragover={(e) => e.preventDefault()}
  ondrop={(e) => {
    e.preventDefault();
    void add(e.dataTransfer?.files);
  }}
>
  <div class="bar">
    {#if lead}{@render lead()}{/if}
    <PanelUndo scope="photos" label="in Photos" />
    <span class="where">{at ? `Station ${atLabel}` : 'All photos'}</span>
    {#if at}<button onclick={() => (at = '')}>All</button>{/if}
    <span class="grow"></span>
    {#if picked.size}<button onclick={() => remove([...picked])} title="Take the picked photos out of the cave (Undo brings them back)"><Trash2 size={15} /> Remove</button>{/if}
    <button disabled={photos.busy} onclick={() => input.click()} title="Add pictures to the picked station (or drop them here)"><ImagePlus size={15} /> Add photos</button>
    <input bind:this={input} type="file" accept="image/*,.heic,.heif" multiple hidden onchange={(e) => { void add(e.currentTarget.files); e.currentTarget.value = ''; }} />
  </div>
  {#if message || photos.message}<p class="msg" role="status">{message || photos.message}</p>{/if}
  <div class="body">
    {#if !photos.list.length}
      <p class="empty">No photos yet. Pick a station and choose Add photos, or take one with the camera button on the phone’s Survey or Sketch screen.</p>
    {:else if at}
      {#if shown.length}
        <div class="grid">{#each shown as p (p.id)}{@render thumb(p)}{/each}</div>
      {:else}
        <p class="empty">No photos at this station yet.</p>
      {/if}
    {:else}
      {#each groups as g (g.key)}
        <h4>{g.title}</h4>
        <div class="grid">{#each g.photos as p (p.id)}{@render thumb(p)}{/each}</div>
      {/each}
    {/if}
  </div>
  {#if fullPhoto}
    <div class="full" role="dialog" aria-label="Photo">
      <header>
        <strong>{fullPhoto.station_label ? `${fullPhoto.waiting ? 'Waiting for station' : 'Station'} ${fullPhoto.station_label}` : 'No station'}</strong>
        <span class="aim">{aimText(fullPhoto.shown_heading, fullPhoto.tilt)}</span>
        <span class="grow"></span>
        <button onclick={() => remove([fullPhoto.id])}><Trash2 size={15} /> Remove</button>
        <button aria-label="Close" onclick={() => (full = '')}><X size={16} /></button>
      </header>
      {#if photos.urls[fullPhoto.id] && !broken[fullPhoto.id]}
        <img src={photos.urls[fullPhoto.id]} alt={fullPhoto.caption || 'Station photo'} />
      {:else}
        <p class="ph big">{placeholder(fullPhoto)}</p>
      {/if}
      <footer>
        {#if fullPhoto.caption}<p>{fullPhoto.caption}</p>{/if}
        <small>{photoFileName(fullPhoto.path)}{fullPhoto.taken_at ? ` · ${new Date(fullPhoto.taken_at).toLocaleString()}` : ''}</small>
      </footer>
    </div>
  {/if}
</div>

<style>
  .panel { position: relative; display: flex; flex-direction: column; height: 100%; min-height: 0; outline: none; }
  .bar { display: flex; align-items: center; gap: 6px; padding: 4px 6px; border-bottom: 1px solid var(--line); flex: none; }
  .bar button { display: inline-flex; align-items: center; gap: 4px; }
  .where { font-size: 12px; font-weight: 600; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .grow { flex: 1; }
  .msg { margin: 4px 8px; font-size: 12px; color: var(--muted); }
  .body { flex: 1; min-height: 0; overflow: auto; padding: 6px 8px; }
  h4 { margin: 8px 0 4px; font-size: 12px; }
  .grid { display: grid; grid-template-columns: repeat(auto-fill, minmax(110px, 1fr)); gap: 6px; }
  .thumb { position: relative; aspect-ratio: 4 / 3; padding: 0; border: 2px solid transparent; border-radius: 6px; overflow: hidden; background: var(--panel-2); cursor: pointer; }
  .thumb.on { border-color: var(--accent); }
  .thumb img { width: 100%; height: 100%; object-fit: cover; display: block; }
  .ph { display: grid; place-items: center; height: 100%; padding: 4px; font-size: 11px; color: var(--muted); word-break: break-all; }
  .ph.big { flex: 1; }
  .warn { position: absolute; top: 3px; left: 3px; padding: 0 4px; border-radius: 3px; font-size: 10px; background: #b45309; color: #fff; }
  .cap { position: absolute; left: 0; right: 0; bottom: 0; padding: 1px 4px; font-size: 11px; background: rgba(0, 0, 0, 0.55); color: #fff; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .empty { font-size: 12px; color: var(--muted); }
  .full { position: absolute; inset: 0; display: flex; flex-direction: column; background: var(--bg, var(--panel)); z-index: 2; }
  .full header { display: flex; align-items: center; gap: 8px; padding: 6px 8px; border-bottom: 1px solid var(--line); }
  .full header button { display: inline-flex; align-items: center; gap: 4px; }
  .full .aim { font-size: 12px; color: var(--muted); }
  .full img { flex: 1; min-height: 0; object-fit: contain; width: 100%; }
  .full footer { padding: 6px 8px; font-size: 12px; }
  .full footer p { margin: 0 0 2px; }
  .compact .bar { min-height: var(--p-hit, 40px); }
</style>
```

- [ ] **Step 3: Classify and document.** In `apps/web/src/lib/capabilities.ts` add `'photos'` to the end of `FREE_PANELS` and of `FREE_HANDBOOK`. Create `apps/web/src/handbook/pages/photos.md`:

```markdown
# Photos

The Photos panel shows the photos taken at stations: a squeeze, a formation, a lead, the view down a pitch. Each photo belongs to a station and keeps its caption and, when the phone could measure it, the direction the camera pointed.

## When you reach for it

- You want to see what a station looks like before the next trip.
- You took photos underground on the phone and want to caption them or move one to the right station.
- You want to add pictures from a camera to a station on the desktop.

![The Photos panel](photos.png)

## How to use it

1. Open **Photos** from the View tab. On the phone it is the third button on the [Notebook](notebook) screen.
2. Pick a station on the [Map](map) or in [Stations](stations): the panel shows that station's photos. With nothing picked it shows every photo, station by station. Choose **All** to see every photo again.
3. To add pictures, pick a station, then choose **Add photos**, or drop pictures on the panel.
4. On the phone, press the camera button on the Survey or Sketch screen. The photo goes to the station you stand at, with the direction the camera pointed when the phone can tell.
5. Click a photo to pick it. Its **Station** and its **Note** (the caption) show on the ribbon, or in the settings strip on the phone. Pick several to change them together.
6. Double-click a photo (on the phone, tap a picked photo) to see it full size with its station, heading and tilt.
7. Choose **Remove** to take picked photos out of the cave. **Undo** in the panel brings them back.

On the Map a small camera beside a station means it has photos. Click the camera to open them here. Map menu > Survey > **Photos** hides the cameras.

## What can go wrong

- **"Missing: …"**: the picture is not where the cave keeps it (for example the cave was copied without its `images` folder). The photo stays; put the file back and it shows again.
- **"Changed"**: a different picture is at that name. It is still shown.
- **No preview**: this browser cannot show the picture type (HEIC outside Safari). The photo is kept.
- **No heading**: the phone could not measure one, or the camera pointed nearly straight up or down, where a direction means nothing.
- **"Waiting for station …"**: the photo was taken before its station was surveyed. It moves to the station as soon as one with that name exists.

## Related

- [Stations](stations)
- [Map](map)
- [Scans](scans)
```

In `apps/web/src/handbook/index.json`, after the object whose `"id"` is `"scans"`, insert:

```json
  {
    "id": "photos",
    "group": "Panels",
    "title": "Photos",
    "panel": "photos"
  },
```

- [ ] **Step 4: The phone.** In `apps/web/src/lib/phone.svelte.ts`: `export type NotebookView = 'notebook' | 'stations' | 'photos';` and in `PANEL_TO_TAB` after `stations` add `photos: { tab: 'notebook', notebook: 'photos' },`. In `apps/web/src/components/PhoneNotebook.svelte`: import `Images` beside `BookOpen, Table2`, import `PhotosPanel from '../panels/PhotosPanel.svelte'`, add `{ id: 'photos', title: 'Photos', panel: PhotosPanel },` to `VIEWS`, set the switch's `aria-label="Notebook, stations or photos"`, and make the icon line `{#if v.id === 'notebook'}<BookOpen size={18} />{:else if v.id === 'stations'}<Table2 size={18} />{:else}<Images size={18} />{/if}`.

- [ ] **Step 5: The screenshot.** Start the dev server (`cd apps/web && npm run dev`, port 5173), then from the repo root `node tools/handbook-shots.mjs http://localhost:5173`. Keep only the new shot: `git checkout -- $(git diff --name-only apps/web/src/handbook/shots | grep -v 'photos.png')` and keep `apps/web/src/handbook/shots.json` (it now records the Photos panel's source hash).

- [ ] **Step 6: Checks.** `cd apps/web && npm run test:capabilities && npm run test:handbook && npm run test:docktidy && npx svelte-check` → all pass, `0 errors`.

- [ ] **Step 7: Commit.**

```bash
git add apps/web/src/panels/PhotosPanel.svelte apps/web/src/lib/workspace.svelte.ts apps/web/src/lib/capabilities.ts apps/web/src/lib/phone.svelte.ts apps/web/src/components/PhoneNotebook.svelte apps/web/src/handbook/pages/photos.md apps/web/src/handbook/index.json apps/web/src/handbook/shots/photos.png apps/web/src/handbook/shots.json
git commit -m "web: Photos panel (desktop dock, phone Notebook view) with its own undo" -m "Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>"
```

---

### Task 12: Camera button on the phone

**Goal:** The phone's Survey and Sketch screens have a camera button that opens the phone's camera (and a second button to pick a photo already taken); the photo goes to the standing station with the camera's heading and tilt from the orientation sensors, one undo step in that screen's panel.

**Files:**
- Create: `apps/web/src/components/CameraButton.svelte`
- Modify: `apps/web/src/panels/SurveyPanel.svelte` (phone `.ptop` row, after the `.undo` span)
- Modify: `apps/web/src/components/PhoneSketch.svelte` (`<div class="tools"></div>`)
- Test: `npx svelte-check`; behaviour by hand in Task 14

**Acceptance Criteria:**
- [ ] On the phone's Survey screen the camera button takes a photo that lands at `survey.standing`, undoable with the Survey bar's Undo (scope `notebook`).
- [ ] On the Sketch screen it is undoable with the active view's Undo (`map`, `profile` or `section`).
- [ ] With no standing station both buttons are disabled.
- [ ] iOS asks for motion permission once; refused or absent sensors leave heading and tilt unmeasured; a picked (not taken) photo is never given an aim.

**Verify:** `cd apps/web && npx svelte-check` → `0 errors`

**Steps:**

- [ ] **Step 1: Write** `apps/web/src/components/CameraButton.svelte`:

```svelte
<script lang="ts">
  // The phone's camera buttons (Survey and Sketch screens): take a photo with the phone's own camera, or pick one already
  // taken, and tie it to the station the surveyor stands at (`survey.standing`). The camera's heading and tilt are read
  // from the orientation sensors as the shutter screen opens (iOS asks for permission once); with no sensor or no
  // permission both stay unmeasured, and a picked photo is never given one. One undo step in `scope`.
  import { Camera, Images } from '@lucide/svelte';
  import type { Scope } from '../lib/engine';
  import { survey } from '../lib/survey.svelte';
  import { addPhotos } from '../lib/photos.svelte';
  import { cameraAim, type OrientationSample } from '../lib/photo-files';

  let { scope }: { scope: Scope } = $props();
  type Aim = { heading: number | null; tilt: number | null };
  const NONE: Aim = { heading: null, tilt: null };
  let shoot: HTMLInputElement;
  let pick: HTMLInputElement;
  let aimNow: Promise<Aim> | null = null;
  let message = $state('');

  type Permission = { requestPermission?: () => Promise<'granted' | 'denied'> };
  /** One reading of the orientation sensors (nothing after `ms` with none). Asks iOS for permission the first time. */
  async function readAim(ms = 600): Promise<Aim> {
    try {
      const D = (globalThis as unknown as { DeviceOrientationEvent?: Permission }).DeviceOrientationEvent;
      if (!D) return NONE;
      if (typeof D.requestPermission === 'function' && (await D.requestPermission()) !== 'granted') return NONE;
      const sample = await new Promise<OrientationSample | null>((resolve) => {
        const done = (s: OrientationSample | null) => {
          window.removeEventListener('deviceorientation', on);
          clearTimeout(timer);
          resolve(s);
        };
        const on = (e: Event) => done(e as unknown as OrientationSample);
        const timer = setTimeout(() => done(null), ms);
        window.addEventListener('deviceorientation', on);
      });
      return cameraAim(sample);
    } catch {
      return NONE;
    }
  }

  function open(input: HTMLInputElement, measure: boolean) {
    aimNow = measure ? readAim() : null;
    input.click(); // in the same tap: the browser only opens the camera from a user's press
  }

  async function got(input: HTMLInputElement) {
    const files = input.files ? [...input.files] : [];
    input.value = '';
    if (!files.length) return;
    const aim = (await aimNow) ?? NONE;
    aimNow = null;
    message = await addPhotos(files, { station: '', label: survey.standing }, scope, aim);
    if (message) setTimeout(() => (message = ''), 6000);
  }
</script>

<span class="cam">
  <button aria-label="Take a photo at {survey.standing || 'the station'}" title="Take a photo at the station you stand at" disabled={!survey.standing} onclick={() => open(shoot, true)}><Camera size={20} /></button>
  <button aria-label="Add a photo already taken" title="Add a photo already taken, at the station you stand at" disabled={!survey.standing} onclick={() => open(pick, false)}><Images size={20} /></button>
  <input bind:this={shoot} type="file" accept="image/*" capture="environment" hidden onchange={() => void got(shoot)} />
  <input bind:this={pick} type="file" accept="image/*,.heic,.heif" hidden onchange={() => void got(pick)} />
  {#if message}<span class="msg" role="status">{message}</span>{/if}
</span>

<style>
  .cam { position: relative; display: inline-flex; flex: none; }
  .cam button { min-width: var(--p-hit, 40px); min-height: var(--p-hit, 40px); padding: 0; border: 0; border-radius: var(--p-radius, 6px); background: none; color: var(--text); display: inline-grid; place-items: center; cursor: pointer; touch-action: manipulation; }
  .cam button:disabled { opacity: 0.35; }
  .msg { position: absolute; top: 100%; left: 0; z-index: 5; width: max-content; max-width: 260px; padding: 4px 8px; border-radius: 6px; background: var(--panel); border: 1px solid var(--line); font-size: 12px; }
</style>
```

- [ ] **Step 2: Place it.** In `apps/web/src/panels/SurveyPanel.svelte` import `CameraButton from '../components/CameraButton.svelte'` and in the phone `.ptop` row, right after `<span class="undo"><PanelUndo scope="notebook" label="in the notebook" /></span>`, add `<CameraButton scope="notebook" />`. In `apps/web/src/components/PhoneSketch.svelte` import it and replace `<div class="tools"></div>` with `<div class="tools"><CameraButton scope={current.id} /></div>`.

- [ ] **Step 3: Checks.** `cd apps/web && npx svelte-check && npm run test:phonesurvey` → `0 errors`, phonesurvey passes. Then in the dev server at phone size (Browser pane, mobile preset): Survey and Sketch bars show the two buttons; the top tab row still fits at 375 px with a cave open.

- [ ] **Step 4: Commit.**

```bash
git add apps/web/src/components/CameraButton.svelte apps/web/src/panels/SurveyPanel.svelte apps/web/src/components/PhoneSketch.svelte
git commit -m "web: phone camera button ties a photo to the standing station with its aim" -m "Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>"
```

---

### Task 13: Camera marks on the Map and their toggle

**Goal:** The Map draws a small camera beside each station that has photos; clicking it picks the station and shows the Photos panel; Map menu > Survey > Photos hides only the marks.

**Files:**
- Create: `apps/web/src/lib/viewport/photo-mark.ts`
- Modify: `apps/web/tests/photos.check.ts` (mark hit test)
- Modify: `apps/web/src/lib/viewport/cave-view.ts` (field; `setPhotoMarks`, `photoMarkAt` beside `pickStation` near line 2348; drawing after the station loop near line 2889)
- Modify: `apps/web/src/components/Viewport3D.svelte` (effect; `items` near line 489; Survey group near line 888)
- Test: `apps/web/tests/photos.check.ts`

**Acceptance Criteria:**
- [ ] `onPhotoMark` is true on the mark (station + offset) and false on the station itself.
- [ ] Pitfall Cave with a photo at a station shows one camera beside it; clicking it picks the station and opens Photos (desktop) or Notebook > Photos (phone).
- [ ] Unticking Map menu > Survey > Photos hides the marks only; stations, labels and lines stay.
- [ ] `npm run test:photos` passes; `npx svelte-check` 0 errors.

**Verify:** `cd apps/web && npm run test:photos && npx svelte-check` → `photos ok`, `0 errors`

**Steps:**

- [ ] **Step 1: Failing check.** Append to `apps/web/tests/photos.check.ts` before `if (bad) process.exit(1);`:

```ts
import { PHOTO_MARK_DX, PHOTO_MARK_DY, onPhotoMark } from '../src/lib/viewport/photo-mark.ts';
ok(onPhotoMark(100 + PHOTO_MARK_DX, 100 + PHOTO_MARK_DY, 100, 100), 'a click on the camera mark hits it');
ok(!onPhotoMark(100, 100, 100, 100), 'a click on the station itself is not the mark');
```

`npm run test:photos` → `ERR_MODULE_NOT_FOUND ... photo-mark.ts`.

- [ ] **Step 2: Write** `apps/web/src/lib/viewport/photo-mark.ts`:

```ts
// The camera mark the Map draws beside a station that has photos (Map menu > Survey > Photos hides them): where it sits
// from the station, drawing it, and whether a click is on it. Pixel maths only.

/** Where the mark sits from its station, in screen pixels: up and to the right, clear of the station marker. */
export const PHOTO_MARK_DX = 11;
export const PHOTO_MARK_DY = -12;
/** How near (pixels) a click must be to the mark's middle. */
export const PHOTO_MARK_HIT = 8;

/** True when the screen point (x, y) is on the mark of a station drawn at (sx, sy). */
export function onPhotoMark(x: number, y: number, sx: number, sy: number): boolean {
  return Math.hypot(x - (sx + PHOTO_MARK_DX), y - (sy + PHOTO_MARK_DY)) <= PHOTO_MARK_HIT;
}

/** A small camera (body, viewfinder bump and lens) centred at (x, y), in the current stroke and fill. */
export function drawCameraMark(g: CanvasRenderingContext2D, x: number, y: number): void {
  g.beginPath();
  g.rect(x - 6, y - 3.5, 12, 8);
  g.rect(x - 2.5, y - 5.5, 5, 2);
  g.fill();
  g.stroke();
  g.beginPath();
  g.arc(x, y + 0.5, 2.3, 0, Math.PI * 2);
  g.stroke();
}
```

Run `npm run test:photos` → `photos ok`.

- [ ] **Step 3: The view.** In `apps/web/src/lib/viewport/cave-view.ts`:
  - Import `{ PHOTO_MARK_DX, PHOTO_MARK_DY, drawCameraMark, onPhotoMark } from './photo-mark';`.
  - Beside `private showLabels = true;` add `/** Stations with photos: a camera mark is drawn beside each (empty when Map menu > Photos is off). */ private photoMarks = new Set<string>();`.
  - After the `pickStation` method add:

```ts
  /** The stations with photos, whose camera marks are drawn beside them (none: no marks). */
  setPhotoMarks(stations: Iterable<string>) {
    this.photoMarks = new Set(stations);
    this.requestRender();
  }

  /** The station whose camera mark is under a screen point, or null. */
  photoMarkAt(clientX: number, clientY: number): { id: string; label: string } | null {
    const s = this.data;
    if (!s || !this.photoMarks.size) return null;
    const rect = this.canvas.getBoundingClientRect();
    const x = clientX - rect.left;
    const y = clientY - rect.top;
    for (const st of s.stations) {
      if (!this.photoMarks.has(st.id)) continue;
      const p = this.project(st.at);
      if (p && onPhotoMark(x, y, p[0], p[1])) return { id: st.id, label: st.label };
    }
    return null;
  }
```

  - In the overlay drawing, right after the station-marker loop (the `for (const st of s.station_marks === false ? [] : s.stations) { … drawStationMarker(…) }` block) and before `if (pxPerM > 3 && this.showLabels)`, add:

```ts
    // camera marks beside stations that have photos (drawn even when the station markers are hidden)
    if (this.photoMarks.size) {
      g.save();
      g.lineWidth = 1.2;
      g.strokeStyle = css.text;
      g.fillStyle = `#${this.theme.bg.getHexString()}`;
      for (const st of s.stations) {
        if (!this.photoMarks.has(st.id)) continue;
        const p = this.project(st.at);
        if (!p || p[0] < -20 || p[1] < -20 || p[0] > this.width + 20 || p[1] > this.height + 20) continue;
        drawCameraMark(g, p[0] + PHOTO_MARK_DX, p[1] + PHOTO_MARK_DY);
      }
      g.restore();
    }
```

- [ ] **Step 4: The Map.** In `apps/web/src/components/Viewport3D.svelte`:
  - Import `{ photoCounts } from '../lib/photo-files';`.
  - After the effect that calls `view?.setPicked(...)` add:

```ts
  // Camera marks beside the stations that have photos; Map menu > Survey > Photos hides only the marks.
  $effect(() => {
    void cave.version;
    void cave.opened;
    const on = option('showPhotos', true);
    const ready = loaded;
    untrack(() => {
      if (!view || !ready) return;
      let ids: string[] = [];
      try {
        ids = on ? Object.keys(photoCounts(engine.photoList())) : [];
      } catch {
        ids = [];
      }
      view.setPhotoMarks(ids);
    });
  });
```

  - In `onUp`, make the first entry of `const items: (Candidate & { z: number })[] = [` this spread (before `...lines.map(`):

```ts
      // a station's camera mark: picks the station and shows its photos
      ...(() => {
        const m = view.photoMarkAt(e.clientX, e.clientY);
        return m ? [{ key: `photos:${m.id}`, label: `Photos at ${m.label}`, choose: () => (cave.station = m.id, pick('station', m.id), showPanel('photos')), z: Infinity }] : [];
      })(),
```

  - In the Survey group of the Map menu, replace

```svelte
            {#each surveyListed as t}
              <label><input type="checkbox" checked={!filter.hiddenTypes.includes(t.key)} onchange={(e) => (setShown('types', t.key, e.currentTarget.checked), refresh())} /> <span class="sw" style:background={swatch(t.key).color}></span>{t.label}</label>
            {/each}
          {/if}
```

with

```svelte
            {#each surveyListed as t}
              <label><input type="checkbox" checked={!filter.hiddenTypes.includes(t.key)} onchange={(e) => (setShown('types', t.key, e.currentTarget.checked), refresh())} /> <span class="sw" style:background={swatch(t.key).color}></span>{t.label}</label>
            {/each}
            <label title="The camera marks beside stations that have photos (the photos stay; only the marks hide)"><input type="checkbox" checked={option('showPhotos', true)} onchange={(e) => setOption('showPhotos', e.currentTarget.checked)} /> Photos</label>
          {/if}
```

- [ ] **Step 5: Checks.** `cd apps/web && npm run test:photos && npx svelte-check && npm test` → all pass, `0 errors`.

- [ ] **Step 6: Commit.**

```bash
git add apps/web/src/lib/viewport/photo-mark.ts apps/web/tests/photos.check.ts apps/web/src/lib/viewport/cave-view.ts apps/web/src/components/Viewport3D.svelte
git commit -m "web: camera marks beside stations with photos; Map menu > Survey > Photos" -m "Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>"
```

---

### Task 14: Full checks and the hand check on Pitfall Cave and Plumbline Pit

**Goal:** Every standing check passes, and photos work by hand on the default test cave and on the vertical guard cave.

**Files:**
- Test: whole repo (no file changes expected; fix forward in the task that owns a failure)

**Acceptance Criteria:**
- [ ] All standing checks pass (below).
- [ ] Pitfall Cave: a photo taken on the phone layout at the standing station lands there; caption edited in the settings strip; moved to another station from the ribbon on desktop; removed and undone in Photos; the camera mark shows and opens Photos; Map menu toggle hides only marks; Undo in Map does not touch photo edits and vice versa.
- [ ] A photo taken at a label with no station yet waits, then lands when the leg to that station is added.
- [ ] Plumbline Pit (a pitch): a photo with the phone flat (camera straight down) shows `No heading · Tilt -90°`; a photo held level shows a heading with the trip's declination added.
- [ ] Desktop app with a cave folder: the picture is in `<cave>/images/`; a HEIC shows a "No preview" placeholder in the desktop webview rather than breaking.
- [ ] A free (signed-out) user can add photos to a local cave; a sample cave says "Sample caves can’t keep photos…".

**Verify:** `export PATH=/opt/homebrew/opt/rustup/bin:$PATH && cargo test && cd apps/web && npm test && npx svelte-check` → all pass, `0 errors`

**Steps:**

- [ ] **Step 1: Standing checks.**

```bash
export PATH=/opt/homebrew/opt/rustup/bin:$PATH
cargo fmt -p cave-doc -p cave-photo -p cave-wasm -p cave-sqlite --check
cargo clippy --all-targets -- -D warnings
cargo test
cargo build --target wasm32-unknown-unknown -p cave-id -p cave-store -p cave-log -p cave-geom -p cave-doc -p cave-survey -p cave-notebook -p cave-scans -p cave-pattern -p cave-snap -p cave-geo -p cave-oplog -p cave-lidar -p cave-shield -p cave-photo
python3 tools/make_code_index.py --check
(cd apps/web && npm test && npx svelte-check)
(cd apps/server && npm test)
(cd apps/desktop/src-tauri && cargo test && cargo clippy --all-targets -- -D warnings)
(cd apps/desktop && npm run build:debug)
```
Expected: every command succeeds.

- [ ] **Step 2: Pitfall Cave, phone layout.** `cd apps/web && npm run dev`; open http://localhost:5173 in the Browser pane with the mobile preset; open Pitfall Cave and save it as your own copy (a sample cannot keep photos: confirm the sample message first). On Survey, with a standing station, press the gallery button and pick a JPEG; check Notebook > Photos lists it under that station; tap it, then set its Note (caption) in the settings strip. Press Undo in the Survey bar: the photo goes; Redo brings it back.

- [ ] **Step 3: Waiting photo.** In Survey, type a new To station name (one the cave lacks) and set it as the standing station by the session's next-station flow, add a photo: Photos shows "Waiting for station …". Take the leg to that station: the photo moves under it with no further action.

- [ ] **Step 4: Desktop layout.** Reset the viewport to desktop. Pick a station on the Map; View > Photos; Add photos (two pictures, one over 25 MB: the big one is refused in words). Pick both photos, change **Station** on the ribbon: both move, one undo step in Photos. Remove one, Undo in Photos: it returns with its caption. Click the camera mark on the Map: the station is picked and Photos shows. Untick Map menu > Survey > Photos: marks go, stations and labels stay.

- [ ] **Step 5: Plumbline Pit (vertical guard).** Open Plumbline Pit (own copy). In Chrome DevTools > Sensors set orientation alpha 0, beta 0, gamma 0 (flat, camera down) and take a photo with the camera button at a pitch station: the full view says `No heading · Tilt -90°`. Set beta 90 (upright) with alpha 270 and the browser's `absolute` orientation, take another: a heading shows (with the trip's declination added when the trip has one). Check the Profile and Map still draw the pitch as before.

- [ ] **Step 6: Desktop app.** Run the debug `.app`, open a cave with a folder, add a HEIC and a JPEG: both files appear in `<cave folder>/images/` named `<photo id>.heic/.jpg`; the HEIC tile reads "No preview: …" if the webview cannot draw it. Delete the JPEG from Finder and reopen the cave: its tile reads "Missing: …", the cave opens normally.

- [ ] **Step 7: Record the result.** No commit unless a fix was needed (commit the fix in the owning task's files with its own message ending `Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>`).

---

## Self-review

| Spec Part A requirement | Task |
| --- | --- |
| `Kind::Photo`, stable id, settings as `set` ops, no file change | 1, 3 |
| Fields PhotoPath, PhotoStation, PhotoStationLabel, PhotoCaption, PhotoHeading, PhotoTilt, PhotoTakenAt in the permanent list | 1 (plus PhotoSha, PhotoSize: Deviation 1) |
| Match by id only; waiting label by `label_key`, first in survey order, derived never written | 2 |
| Moving sets PhotoStation and clears PhotoStationLabel | 2, 4, 10 |
| Display heading = magnetic + trip declination; missing heading stays missing; pitch shows tilt, no invented bearing | 2, 5, 11, 14 |
| `crates/cave-photo` wasm32-safe, doors in cave-wasm, added to the CLAUDE.md wasm line | 2, 4 |
| Picture never in the cave file; size and SHA-256 recorded and checked; missing/changed is a status with a placeholder naming the file | 3, 9, 11 (Deviation 1) |
| Original kept, 25 MB cap | 2, 5, 9 |
| Local caves: local page store widened to `images/`, key `(cave, path)`, `cleanPath`, `MAX_TOTAL_BYTES`, `mergeAction` reused | 6, 9 (collision ruling: Deviation 10) |
| Desktop with a cave folder: photos written to `<cave>/images/` | 8, 9 |
| Server caves: upload and download like scan pages | 6, 7, 9 |
| Phone camera button in survey and sketch screens, `capture="environment"`, second choice picks an existing photo | 12 |
| Attaches to `cave_session::rules::standing` (via `survey.standing`); waits by label if no entity | 4, 12 |
| Heading and tilt from orientation sensors, iOS permission once, none: `None` | 5, 12 |
| One undo step in the panel that took it | 4, 9, 12 |
| Desktop: Photos panel > Add photos to the selected station; drag and drop | 11 |
| Photos panel in `PANELS` (phone: a tab beside the others), selected station's photos or all grouped, full-size view | 11 (Deviation 3) |
| Caption and station in `property-defs.ts`, `loadSubjects`, `PROPERTIES`, phone properties panel | 10 (Deviation 4) |
| Photos panel own Undo/Redo, `Scope` gains `photos`, `<PanelUndo scope="photos">` | 5, 11 |
| Map camera markers; click selects the station and shows Photos; Map menu survey-group toggle hides markers only | 13 |
| Removing a photo is a `remove` op; file stays; undo brings it back whole | 2, 4, 11 |
| Free tier: `cannotAdd()` rules incl. the sample-cave case | 6, 9, 14 |
| Tests: convergence, id not label, waiting lands, tie, declination, missing heading, field names | 1, 2 |
| Tests: `local-pages` accepts `images/`, refuses unsafe; property cases for caption and station | 6, 10 |
| By hand on Pitfall Cave and Plumbline Pit | 14 |
| Standing checks before each commit (fmt, clippy, tests, wasm32, code index, svelte-check, desktop checks) | every task; 14 |

Out of scope here and left to the handoff plan: carrying photos between devices (Part B), which must adopt the key rule of Deviation 10.
