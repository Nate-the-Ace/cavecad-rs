# Depth in Clips Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers-extended-cc:subagent-driven-development (recommended) or superpowers-extended-cc:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** A station clip recorded on a phone that can sense depth also keeps how far away every part of the picture is: measured by LiDAR on iPhones and iPads, estimated by ARCore on Android. On playback (phone and desktop) a **Depth** switch tints the clip by distance, and a **Measure** switch lets a person tap a paused clip for a distance from the camera or between two points. **Save as note** keeps a measurement on the clip as a new object; its value is recomputed from the depth file each time.

While it records, the phone finds Capture's station cards (CURRENT, FORWARD, REAR). CaveCAD uses them to place the whole clip on the survey: its path, its direction (from the tracked pose) and its depth points. The points then show as a light cloud in 3D, coloured by distance from the camera, and as outline dots in the Map, Profile and Cross Section; during playback they fill in, in time with the clip. With no usable card, the clip is placed by the compass at the standing station, and the sheet says why.

**Architecture:** The depth is a package file beside the clip, `images/<photo id>.depth`, holding deflate-compressed 16-bit millimetre frames with their times, a lens header, the source (`lidar` or `estimated`) and the clip's SHA-256. A new wasm32-safe crate, `crates/cave-depth`, writes and reads it, looks up depth at (frame, x, y), unprojects to 3D, and measures with an uncertainty model. A saved measurement is `Kind::ClipMeasure` (picks stored, distance derived), with rules in `cave-photo` and doors in `cave-wasm`. The web app gets a browser-free `lib/depth-view.ts` (viridis, scale, words), a playback component for Depth colour and Measure, and the store kind `depth` for the sync plan. Placement is `cave_photo::place`: the depth file's cards (`cave_capture::CardSeen`) are fitted to the survey with `cave_capture`'s rules (scale-locked turn and shift, misfit limit), matched id first. It is derived each time and never stored; only a person's station choice is (`PhotoStationChosen`).

The native recorders of the station photos plan (Task 15, `tauri-plugin-clip-camera`) gain two recorders:
- iOS: an ARKit recorder (`ARSession` with scene depth and per-frame camera pose, north-aligned) using Capture's AprilTag card detector, moved into a Swift package both apps share (`apps/station-cards`).
- Android: an ARCore recorder (Shared Camera with MediaRecorder, depth and pose), finding cards with the same vendored AprilTag C library through the NDK.

The 3D view draws clouds, the playing camera's pyramid and cone, and the phone's path with three.js, as the existing LiDAR rooms are drawn.

**Tech Stack:** Rust 2024 (`cave-doc`, new `cave-depth` with `miniz_oxide`, `cave-photo`, `cave-wasm`), wasm-bindgen, Svelte 5, TypeScript checks under `node --experimental-strip-types`, Swift (ARKit, AVFoundation, CoreMotion, CryptoKit; a SwiftPM package with the vendored AprilTag C library), Kotlin (ARCore 1.44.0 pinned, Camera2, MediaRecorder, OpenGL ES 2; NDK 26.3.11579264 pinned with CMake), three.js (the app's 3D), Tauri 2 plugins.

**User decisions (already made):**
- Depth is recorded by CaveCAD's own Photo > Video (the native recorder), always when the phone can.
- Depth colour is yellow near, purple far (viridis), with a scale in the chosen units; the Depth switch is off by default and its last choice is kept per device.
- Measure: tap a paused clip; one tap gives the distance from the camera, two taps the distance between the points, each with its uncertainty.
- LiDAR iPhones and iPads measure depth; Android phones estimate it (ARCore) and say so everywhere a number appears.
- Measurements are kept with the clip (Save as note): `Kind::ClipMeasure` with the picks stored and the distance recomputed.
- Clips are 720p (station photos plan).
- Depth clips are placed by Capture's CURRENT, FORWARD and REAR cards: the same cards and detector as Capture, on iOS and Android (Android marked estimated). With no card, or cards that disagree, the clip is placed by the compass at the standing station, and the sheet says why. The CURRENT card's station wins, and the sheet says so.
- A card is accepted after about half a second of good sightings: outlined yellow while "steadying", then green with a tick. The recording screen names a missing card and where to turn ("REAR: turn toward A3").
- During playback the Map and 3D fill with depth points as the camera's view passes over them, in time with the clip. They are faint until the first card places the clip, then locked to the survey (an eased snap of about 0.6 s).
- Points are coloured by distance from the camera (viridis). Every card-placed clip's cloud shows in 3D at rest like LiDAR shots, hidden by a Map-menu switch that also hides the 2D outline dots. Clouds are thinned by default (deterministic, seeded) and shown in full when zoomed close.
- During playback the camera is drawn as a short wire pyramid and a long faint cone. The phone's path shows for the selected clip only. Direction comes from the tracked pose when placed, with the compass track as the fallback.
- Depth colour is a see-through tint over the picture, not a replacement.
- Depth points and directions are for the screen only: never printed or put in PDF or DXF exports.

This plan runs after `docs/superpowers/plans/2026-12-11-station-photos.md` and builds on its clips, recorder plugin, store kinds and playback components.

---

## Deviations from spec

1. **LiDAR clips are 960×720 (4:3), not 1280×720.** The LiDAR camera's depth-capable formats are 4:3, and depth maps onto the picture with no crop only at that aspect. The video is written at 720 lines from the smallest 4:3 depth-capable format at least 960 wide, scaled by AVAssetWriter.
2. **On iOS an ARKit recorder replaces the system camera picker on LiDAR devices.** `UIImagePickerController` cannot record depth or pose, so on a phone with scene depth the plugin presents its own `ARSession` recorder. ARKit gives depth, per-frame pose and Capture's cards, which AVCapture's LiDAR camera would not. It writes ARKit's camera frames (H.264, scaled to 960×720) and ARKit's own microphone audio (AAC). Depth is kept at about 10 frames a second with poses; motion samples are on the same uptime clock, so the direction track lines up exactly. Other iPhones keep the picker (station photos plan, Task 15).
3. **On Android, depth recording uses ARCore's Shared Camera (Camera2) with MediaRecorder at 1280×720, not CameraX.** ARCore and CameraX cannot share the camera. `DepthRecordActivity` is used when ARCore depth is available, falling back to the CameraX recorder and then to the camera app. Its depth frames' times use the camera's timestamps against the moment recording starts, which may differ by a frame.
4. **The `.depth` file adds `clip_sha` and video size to the header** (format, below), so a depth file is checked against its clip and picks in clip pixels map onto depth pixels.
5. **Desktop "Save as note" makes a `ClipMeasure`** (the spec's object), not caption text (the mockup's desktop caption). The Photos panel lists the measurements ("chamber width 3.6 m (0:11)").
6. **`ClipMeasure` is in the property registry** (the CLAUDE.md rule for every new kind): its Note is its label, so it can be renamed like any object. It can be picked from the panel's list (`PickKind` `measure`).
7. **Placement details the spec leaves open:**
   - CURRENT may be on the standing station or one of its leg neighbours (that is how "the CURRENT card's station wins"); FORWARD and REAR are tried on every neighbour of CURRENT's station; the best fit wins, preferring fewer dropped cards, then the standing station, then the smaller misfit.
   - A disagreeing card is dropped when the others still fit; the sheet names it ("FORWARD card is 0.6 m from where A5 should be, so it was not used").
   - The compass fallback, and the faint points before the first card, assume a hand-held phone 1.5 m above the station mark (`HANDHELD_HEIGHT_M`).
   - Placing a clip needs its depth file loaded, so the photo list shows the CURRENT card's station once the depth is in this browser.
8. **Capture's card code moves into a shared Swift package** (`apps/station-cards`, with the vendored AprilTag). Capture keeps its own "settled" rule; CaveCAD's recorder uses the new `CardSteady` (0.5 s, three or more sightings). On Android, cards are placed by their printed size only (no LiDAR), so their places are estimated like the depth.
9. **The 3D snap** at the first card's acceptance is drawn as the compass-to-cards change applied in reverse and eased out (`clip_snap`, `snapEase`): one rigid move of the whole cloud, as in the demo.
10. **The uncertainty model:**
   - LiDAR: σ = 3 cm + 1% of distance (±5 cm at 2 m).
   - Estimated: σ = 6 cm + 18% of distance (±0.6 m at 3 m).
   - Between two points: √(σa² + σb²).
   - It is a stated model, not a calibration; Task 13 compares it against a tape.

---

## The `.depth` file (format 1)

All numbers little-endian.

| Bytes | Content |
| --- | --- |
| 8 | Magic `CCDEPTH1` |
| 4 | Header length `n` (u32) |
| n | Header, UTF-8 JSON: `{"version":1,"source":"lidar"\|"estimated","width":256,"height":192,"video_width":960,"video_height":720,"lens":{"fx":…,"fy":…,"cx":…,"cy":…},"clip_sha":"<64 hex>"}`. Here `width`/`height` are the depth frame size; `lens` is the depth camera's intrinsics in depth pixels; `video_*` is the clip's picture size the depth covers. |
| 4 | Frame count (u32) |
| per frame | `t` (f64, seconds from the clip's start); when the header says `posed`, the camera's pose (12 × f32: camera to capture frame, 3×4 row-major); compressed length (u32), then raw-DEFLATE of `width×height` u16 millimetres, row by row from the top left, 0 for no reading |

The header JSON also has `north_aligned` (bool), `start_camera` ([x, y, z]), `cards` (`cave_capture::CardSeen` list, capture frame), `card_times` ([[card id, seconds], …], when each card was first accepted) and `posed` (bool). The capture frame is ARKit's/ARCore's world: y up, metres; north-aligned (x east, z south) on iOS.

---

## File structure

| File | Job |
| --- | --- |
| Modify `crates/cave-doc/src/field.rs` | `Kind::ClipMeasure`; fields `MeasurePhoto`, `MeasureAt`, `MeasureA`, `MeasureB`, `MeasureLabel`. |
| Modify `crates/cave-doc/tests/field-names.lock` | The five new permanent field names. |
| Modify `crates/cave-doc/tests/convergence.rs` | Measure edits in any order give one document. |
| Create `crates/cave-depth/Cargo.toml`, `crates/cave-depth/src/lib.rs` | The `.depth` format: write, read, lookup, unproject, measure, uncertainty; tests with synthetic frames. |
| Modify `CLAUDE.md` | `-p cave-depth` on the wasm32 line; one sentence on depth files. |
| Modify `crates/cave-photo/src/lib.rs` | `ClipMeasure` rules: add, label, remove, list. |
| Modify `crates/cave-wasm/Cargo.toml`, `src/lib.rs` | `cave-depth` dependency; `mod depth;`. |
| Create `crates/cave-wasm/src/depth.rs` | Doors: `depth_load`, `depth_frame`, `depth_measure`, `depth_drop`; placement and points: `clip_place`, `clip_cloud`, `clip_cloud_faint`, `clip_snap`, `clip_path`, `clip_pose_track`. |
| Modify `crates/cave-wasm/src/photos.rs` | Doors: `measure_add`, `measure_list`, `measure_set_label`, `measure_remove`, `station_neighbours`, `passage_bearing_at`; `photo_list` shows the CURRENT card's station. |
| Modify `docs/CODE-INDEX.md` | Regenerated. |
| Modify `apps/web/src/lib/engine.ts`, `apps/web/src/lib/readonly.ts` | Bindings and read/write classification. |
| Create `apps/web/src/lib/depth-view.ts` | Browser-free: depth path, viridis, colour image, scale labels, measure words, badges, the Depth switch. |
| Create `apps/web/tests/depthview.check.ts` | Checks for it. |
| Modify `apps/web/package.json` | `test:depthview`. |
| Modify `apps/web/src/lib/local-pages.ts`, `apps/web/tests/localpages.check.ts` | Store kind `depth` (the sync carries it); its size limit; counted with clips. |
| Modify `apps/server/src/scans.ts`, `apps/server/tests/scans.test.ts` | Accept `images/<id>.depth`. |
| Modify `apps/desktop/src-tauri/src/files.rs` | Write and read `.depth` in `images/`. |
| Modify `apps/web/src/lib/photos.svelte.ts` | Keep a clip's depth file; load it into the engine; `photos.depth`. |
| Modify `apps/web/src/components/PhotoSheet.svelte`, `PhotoView.svelte`, `apps/web/src/panels/PhotosPanel.svelte` | "Depth · LiDAR" / "Depth · estimated"; the playback component; the panel's measurement list. |
| Modify `apps/web/src/lib/properties.ts`, `note-prop.ts`, `property-defs.ts`, `cave.svelte.ts`, `inspectors.ts`, `apps/web/tests/properties.check.ts` | `ClipMeasure` as a registry subject. |
| Create `apps/web/src/components/MeasureTab.svelte` | Ribbon tab of a picked measurement. |
| Create `apps/web/src/components/ClipDepth.svelte` | Depth colour and Measure over a playing clip; Save as note. |
| Create `crates/cave-photo/src/place.rs` | Placing a clip by its cards (derived): fits, fallbacks and reasons; tests incl. Plumbline Pit. |
| Modify `crates/cave-doc/src/field.rs` (again) | `PhotoStationChosen` (a person's station choice). |
| Create `apps/station-cards/` (`Package.swift`, `Sources/CAprilTag`, `Sources/StationCards`, `Tests`) | Capture's card detector and tracking, shared; `CardSteady`. |
| Modify `apps/capture-ios/project.yml` and its card-using sources and tests | Use the shared package. |
| Modify `apps/desktop/src-tauri/plugins/tauri-plugin-clip-camera/src/lib.rs` | `Recorded.depth_path`; `record` takes the station labels. |
| Create `apps/desktop/src-tauri/plugins/tauri-plugin-clip-camera/ios/Sources/DepthRecorder.swift` | The ARKit recorder: depth, poses, cards, outlines, hints. |
| Modify `apps/desktop/src-tauri/plugins/tauri-plugin-clip-camera/ios/Sources/ClipCameraPlugin.swift`, `ios/Package.swift` | Use it on LiDAR devices; depend on `StationCards`. |
| Create `apps/desktop/src-tauri/plugins/tauri-plugin-clip-camera/android/src/main/java/DepthRecordActivity.kt` | The ARCore depth recorder with poses and cards. |
| Create the plugin's `android/src/main/java/CardFinder.kt`, `android/src/main/cpp/CMakeLists.txt`, `android/src/main/cpp/apriltag_jni.c` | Cards on Android: AprilTag through the NDK, placed by printed size and ARCore pose; outlines and hints. |
| Create `apps/web/src/lib/clip-clouds.svelte.ts` | Which clip clouds to draw (at rest; the playing one filling in). |
| Modify `apps/web/src/lib/viewport/cave-view.ts`, `apps/web/src/components/Viewport3D.svelte`, `apps/web/src/panels/ProfilePanel.svelte`, `apps/web/src/panels/SectionPanel.svelte` | The clouds, the camera pyramid and cone, the path, the snap, the outline dots, the Map-menu switch. |
| Modify the plugin's `android/build.gradle.kts`, `android/src/main/AndroidManifest.xml`, `android/src/main/java/ClipCameraPlugin.kt` | ARCore 1.44.0; the activity; the chain depth → CameraX → camera app. |
| Modify `apps/web/src/lib/desktop.ts`, `apps/web/src/components/CameraButton.svelte` | Hand the depth file over. |

---

### Task 1: Kind::ClipMeasure and its fields in cave-doc

**Goal:** The cave knows a saved clip measurement, `ClipMeasure`, with five permanent fields, and a photo knows when a person chose its station (`PhotoStationChosen`, the override that card placement never overrules, as for LiDAR shots). Measurement edits merge in any order.

**Files:**
- Modify: `crates/cave-doc/src/field.rs` (`Kind` after `Photo`; `Field` after `PhotoSeconds`; `Field::meta`)
- Modify: `crates/cave-doc/tests/field-names.lock`
- Modify: `crates/cave-doc/tests/convergence.rs`
- Modify: `docs/CODE-INDEX.md`
- Test: `crates/cave-doc/tests/convergence.rs`, `crates/cave-doc/tests/field_names.rs`

**Acceptance Criteria:**
- [ ] `Kind::ClipMeasure` exists. `MeasurePhoto` is a Ref, `MeasureAt` a Number, `MeasureA`/`MeasureB` Points and `MeasureLabel` Text, all of `Kind::ClipMeasure`.
- [ ] `PhotoStationChosen` is a Flag of `Kind::Photo`.
- [ ] The lock ends with the five `Measure*` lines and `PhotoStationChosen`; `cargo test -p cave-doc --test field_names` passes.
- [ ] `measure_edits_in_any_order_give_the_same_document` passes for 40 seeds.
- [ ] fmt and clippy clean.

**Verify:** `export PATH=/opt/homebrew/opt/rustup/bin:$PATH && cargo test -p cave-doc` → all pass, including `measure_edits_in_any_order_give_the_same_document`

**Steps:**

- [ ] **Step 1: Failing test.** Append to `crates/cave-doc/tests/convergence.rs`:

```rust
/// Three editors save, relabel, move and remove clip measurements on their own copies.
fn random_measure_ops(seed: u64) -> Vec<Op> {
    let mut rng = Rng(seed);
    let mut ids = SeqIds::new(13);
    let measures: Vec<Id> = (0..4).map(|_| ids.next_id()).collect();
    let clip = ids.next_id();
    let mut all = Vec::new();
    for actor in 1..=3 {
        let mut d = Document::new(ActorId(actor));
        for _ in 0..25 {
            let id = measures[rng.below(measures.len())];
            let action = match rng.below(6) {
                0 => Action::Create { id, kind: Kind::ClipMeasure },
                1 => Action::Remove { id, kind: Kind::ClipMeasure },
                2 => Action::Set { id, field: Field::MeasureLabel, value: Value::Text(format!("m{}", rng.below(5))) },
                3 => Action::Set { id, field: Field::MeasurePhoto, value: Value::Ref(Some(clip)) },
                4 => Action::Set { id, field: Field::MeasureAt, value: Value::Number(Some(rng.below(30) as f64)) },
                _ => Action::Set {
                    id,
                    field: Field::MeasureA,
                    value: Value::Point(Some(cave_geom::Point::new(rng.below(960) as f64, rng.below(720) as f64))),
                },
            };
            all.extend(d.edit(vec![action]).unwrap().ops);
        }
    }
    all
}

#[test]
fn measure_edits_in_any_order_give_the_same_document() {
    for seed in 1..=40u64 {
        let ops = random_measure_ops(seed);
        let mut rng = Rng(seed * 15_485_863);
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
    assert_eq!(Field::MeasureB.value_type(), cave_doc::ValueType::Point);
    assert_eq!(Field::MeasurePhoto.kind(), Kind::ClipMeasure);
    assert_eq!((Field::PhotoStationChosen.kind(), Field::PhotoStationChosen.value_type()), (Kind::Photo, cave_doc::ValueType::Flag));
}
```

If `cave_geom` is not yet a dev-dependency of `cave-doc`, use `cave_doc`'s re-export if there is one (`grep -n "pub use cave_geom" crates/cave-doc/src/lib.rs`); otherwise add `cave-geom = { path = "../cave-geom" }` under `[dev-dependencies]` in `crates/cave-doc/Cargo.toml` (it is already a dependency, so this adds nothing new to the build). Run `export PATH=/opt/homebrew/opt/rustup/bin:$PATH && cargo test -p cave-doc --test convergence` → compile error `no variant ... named 'ClipMeasure'`.

- [ ] **Step 2: The kind and fields.** In `Kind`, after `Photo,` add:

```rust
    /// A measurement saved on a clip with depth: where in the clip it was taken and the one or two points picked. The
    /// distance itself is never stored: it is worked out from the clip's depth file each time (source vs derived).
    ClipMeasure,
```

In `Field`, after `PhotoSeconds,` add:

```rust
    /// The clip (a `Photo` with depth) the measurement is on.
    MeasurePhoto,
    /// Seconds into the clip where it was measured.
    MeasureAt,
    /// The first point picked, in clip pixels from the top left (x right, y down).
    MeasureA,
    /// The second point picked, in clip pixels; `None` for a distance from the camera.
    MeasureB,
    /// The person's words for it ("chamber"), shown before the value.
    MeasureLabel,
    /// A person chose the photo's station (moved it): card placement keeps it, as a LiDAR shot keeps `LidarStation`.
    PhotoStationChosen,
```

In `Field::meta`, after the `Photo*` arms, add:

```rust
            MeasurePhoto => (K::ClipMeasure, V::Ref),
            MeasureAt => (K::ClipMeasure, V::Number),
            MeasureA | MeasureB => (K::ClipMeasure, V::Point),
            MeasureLabel => (K::ClipMeasure, V::Text),
            PhotoStationChosen => (K::Photo, V::Flag),
```

- [ ] **Step 3: Lock lines.** `cargo test -p cave-doc --test field_names` → FAIL asking for lines; `FIELD_LOCK_ADD=1 cargo test -p cave-doc --test field_names`, then confirm the lock ends with:

```
MeasurePhoto ClipMeasure Ref
MeasureAt ClipMeasure Number
MeasureA ClipMeasure Point
MeasureB ClipMeasure Point
MeasureLabel ClipMeasure Text
PhotoStationChosen Photo Flag
```

- [ ] **Step 4: Checks.** `export PATH=/opt/homebrew/opt/rustup/bin:$PATH && cargo test -p cave-doc && cargo fmt -p cave-doc --check && cargo clippy -p cave-doc --all-targets -- -D warnings && python3 tools/make_code_index.py` → pass, clean, index rewritten.

- [ ] **Step 5: Commit.**

```bash
git add crates/cave-doc/src/field.rs crates/cave-doc/tests/field-names.lock crates/cave-doc/tests/convergence.rs crates/cave-doc/Cargo.toml docs/CODE-INDEX.md
git commit -m "cave-doc: Kind::ClipMeasure and its fields; PhotoStationChosen" -m "Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>"
```

---

### Task 2: cave-depth: the .depth format, lookup and measurement

**Goal:** A wasm32-safe crate writes and reads `.depth` files and checks them against their clip. It looks up the depth at a clip pixel in the frame nearest a time (the median of the valid readings around it), unprojects to camera 3D, and measures the distance from the camera and between two picks, with the uncertainty model.

The header also carries what card placement needs: the station cards seen (`cave_capture::CardSeen`, capture frame), when each was first accepted, whether the frame is north-aligned, and the camera's start position. Each frame can carry the camera's pose, so the crate gives the clip's depth points and path in the capture frame, up to any time in the clip.

**Files:**
- Create: `crates/cave-depth/Cargo.toml`, `crates/cave-depth/src/lib.rs`
- Modify: `CLAUDE.md` (wasm32 line; cave-file paragraph)
- Modify: `docs/CODE-INDEX.md`
- Test: `crates/cave-depth/src/lib.rs`

**Acceptance Criteria:**
- [ ] `write` then `read` gives back the header and frames; a file for another clip, a bad magic, a truncated file and a frame of the wrong size are refused with their own errors.
- [ ] On a synthetic flat wall 2 m ahead (lens fx = fy = 200 at 256×192, video 960×720):
  - The centre reads 2.0 m from the camera, with σ = 0.05 m for LiDAR.
  - Picks 375 px either side of centre are 2.0 m apart, with σ = √2 × 0.05.
  - Estimated depth gives σ = 0.06 + 0.18·d.
- [ ] A hole (0) is no reading; the 3×3 median ignores holes; a pick with no readings around gives `None`.
- [ ] `frame_at` picks the frame nearest in time.
- [ ] A posed file gives its poses, the camera's position and forward direction per frame, and depth points in the capture frame (ARKit axes: x right, y up, the camera looking down −z), each with its distance from the camera, only from frames up to a time; an unposed file gives none.
- [ ] `thin_keep` thins deterministically by a seed (the same clip keeps the same points), keeps about the share asked, everything at 1.0 and nothing at 0.
- [ ] `cargo build --target wasm32-unknown-unknown -p cave-depth` succeeds; fmt and clippy clean.

**Verify:** `export PATH=/opt/homebrew/opt/rustup/bin:$PATH && cargo test -p cave-depth` → `test result: ok. 8 passed`

**Steps:**

- [ ] **Step 1: The crate and its tests.** `crates/cave-depth/Cargo.toml`:

```toml
[package]
name = "cave-depth"
edition.workspace = true
version.workspace = true
publish.workspace = true

[lints]
workspace = true

[dependencies]
cave-capture = { path = "../cave-capture" }
miniz_oxide = { version = "0.9.1", default-features = false, features = ["with-alloc"] }
serde = { version = "1", features = ["derive"] }
serde_json = "1"
```

Create `crates/cave-depth/src/lib.rs` containing only `//! Depth in clips (filled in by Step 3).` and this test module:

```rust
#[cfg(test)]
mod tests {
    use super::*;

    const SHA: &str = "abababababababababababababababababababababababababababababababab";

    fn header(source: Source) -> Header {
        Header {
            version: VERSION,
            source,
            width: 256,
            height: 192,
            video_width: 960,
            video_height: 720,
            lens: Lens { fx: 200.0, fy: 200.0, cx: 128.0, cy: 96.0 },
            clip_sha: SHA.into(),
            north_aligned: false,
            start_camera: [0.0, 0.0, 0.0],
            cards: Vec::new(),
            card_times: Vec::new(),
            posed: false,
        }
    }

    /// A flat wall `mm` millimetres straight ahead, with a hole in the top-left corner.
    fn wall(mm: u16) -> Vec<u16> {
        let mut f = vec![mm; 256 * 192];
        f[0] = 0;
        f
    }

    #[test]
    fn a_file_reads_back_as_written_and_is_checked() {
        let bytes = write(&header(Source::Lidar), &[(0.5, wall(2000)), (0.0, wall(1000))]);
        let f = read(&bytes, Some(SHA)).unwrap();
        assert_eq!(f.header, header(Source::Lidar));
        assert_eq!(f.len(), 2);
        assert_eq!((f.time_of(0), f.time_of(1)), (0.0, 0.5), "frames in time order");
        assert_eq!(f.frame(1).unwrap(), wall(2000));
        assert_eq!(read(&bytes, Some(&"cd".repeat(32))).unwrap_err(), DepthError::WrongClip);
        assert_eq!(read(b"NOTDEPTH....", None).unwrap_err(), DepthError::BadMagic);
        assert_eq!(read(&bytes[..bytes.len() - 3], None).unwrap_err(), DepthError::Truncated);
        let short = write(&header(Source::Lidar), &[(0.0, vec![1u16; 10])]);
        assert_eq!(read(&short, None).unwrap().frame(0).unwrap_err(), DepthError::BadFrame);
    }

    #[test]
    fn the_nearest_frame_in_time() {
        let f = read(&write(&header(Source::Lidar), &[(0.0, wall(1000)), (0.1, wall(1100)), (0.2, wall(1200))]), None).unwrap();
        assert_eq!((f.frame_at(0.04), f.frame_at(0.06), f.frame_at(9.0), f.frame_at(-1.0)), (Some(0), Some(1), Some(2), Some(0)));
    }

    #[test]
    fn depth_at_a_clip_pixel_and_its_point_in_3d() {
        let f = read(&write(&header(Source::Lidar), &[(0.0, wall(2000))]), None).unwrap();
        assert_eq!(f.depth_at(0, 480.0, 360.0).unwrap(), Some(2.0), "the centre of the picture");
        let p = f.point_at(0, 480.0 + 375.0, 360.0).unwrap().unwrap();
        assert!((p[0] - 1.0).abs() < 1e-9 && p[1].abs() < 1e-9 && (p[2] - 2.0).abs() < 1e-9, "100 depth px right at 2 m is 1 m right");
        assert_eq!(f.depth_at(0, 0.0, 0.0).unwrap(), Some(2.0), "the median of the readings around a hole");
    }

    #[test]
    fn holes_give_no_reading() {
        let f = read(&write(&header(Source::Lidar), &[(0.0, vec![0u16; 256 * 192])]), None).unwrap();
        assert_eq!(f.depth_at(0, 480.0, 360.0).unwrap(), None);
        assert!(f.measure(0.0, (480.0, 360.0), None).unwrap().is_none());
    }

    #[test]
    fn measuring_a_wall_from_two_metres() {
        let f = read(&write(&header(Source::Lidar), &[(0.0, wall(2000))]), None).unwrap();
        let one = f.measure(0.0, (480.0, 360.0), None).unwrap().unwrap();
        assert!((one.a - 2.0).abs() < 1e-9 && (one.a_sigma - 0.05).abs() < 1e-9 && one.between.is_none());
        let two = f.measure(0.0, (480.0 - 375.0, 360.0), Some((480.0 + 375.0, 360.0))).unwrap().unwrap();
        assert!((two.between.unwrap() - 2.0).abs() < 1e-9, "wall to wall across the picture");
        let sa = sigma(Source::Lidar, two.a);
        let sb = sigma(Source::Lidar, two.b.unwrap());
        assert!((two.between_sigma.unwrap() - sa.hypot(sb)).abs() < 1e-12);
        assert_eq!(two.source, Source::Lidar);
    }

    #[test]
    fn a_posed_file_gives_points_and_a_path_in_the_capture_frame() {
        let h = Header { posed: true, ..header(Source::Lidar) };
        // the camera 1 m up at (2, 1, 0), looking down -z (ARKit's camera axes are the capture frame's here)
        let pose: [f32; 12] = [1.0, 0.0, 0.0, 2.0, 0.0, 1.0, 0.0, 1.0, 0.0, 0.0, 1.0, 0.0];
        let f = read(&write_posed(&h, &[(0.0, pose, wall(2000)), (1.0, pose, wall(3000))]), None).unwrap();
        assert_eq!(f.position(0), Some([2.0, 1.0, 0.0]));
        assert_eq!(f.forward(0), Some([0.0, 0.0, -1.0]));
        let pts = f.cloud(f64::INFINITY, 1, 32, 1.0, 7).unwrap();
        // the centre pixel of each frame sits straight ahead, 2 m and 3 m from the camera
        assert!(pts.iter().any(|(p, d)| (p[0] - 2.0).abs() < 1e-6 && (p[1] - 1.0).abs() < 1e-6 && (p[2] + 2.0).abs() < 1e-6 && (d - 2.0).abs() < 1e-6));
        assert!(pts.iter().any(|(p, _)| (p[2] + 3.0).abs() < 1e-6));
        let early = f.cloud(0.5, 1, 32, 1.0, 7).unwrap();
        assert!(early.iter().all(|(p, _)| (p[2] + 2.0).abs() < 1e-6), "only frames up to 0.5 s");
        assert_eq!(f.path().len(), 2);
        let plain = read(&write(&header(Source::Lidar), &[(0.0, wall(2000))]), None).unwrap();
        assert!(plain.pose(0).is_none() && plain.cloud(9.0, 1, 64, 1.0, 7).unwrap().is_empty(), "no pose: no points");
    }

    #[test]
    fn thinning_is_seeded_and_keeps_about_the_share_asked() {
        let kept = |seed: u64, keep: f64| (0..20_000u64).filter(|&i| thin_keep(i, seed, keep)).collect::<Vec<_>>();
        assert_eq!(kept(42, 0.15), kept(42, 0.15), "the same seed keeps the same points");
        assert_ne!(kept(42, 0.15), kept(43, 0.15), "another clip keeps others");
        let n = kept(42, 0.15).len() as f64 / 20_000.0;
        assert!((n - 0.15).abs() < 0.01, "about 15 % kept (got {n})");
        assert_eq!(kept(42, 1.0).len(), 20_000, "in full when zoomed close");
        assert!(kept(42, 0.0).is_empty());
    }

    #[test]
    fn estimated_depth_has_a_wider_uncertainty() {
        assert!((sigma(Source::Lidar, 2.0) - 0.05).abs() < 1e-12);
        assert!((sigma(Source::Estimated, 3.0) - 0.6).abs() < 1e-12);
        let f = read(&write(&header(Source::Estimated), &[(0.0, wall(3000))]), None).unwrap();
        let m = f.measure(0.0, (480.0, 360.0), None).unwrap().unwrap();
        assert_eq!(m.source, Source::Estimated);
        assert!((m.a_sigma - 0.6).abs() < 1e-9);
    }
}
```

- [ ] **Step 2: See it fail.** `export PATH=/opt/homebrew/opt/rustup/bin:$PATH && cargo test -p cave-depth` → compile errors (`cannot find function 'write'`, …).

- [ ] **Step 3: Implement.** Replace the first line of `crates/cave-depth/src/lib.rs` with:

```rust
//! Depth in station clips (spec Part G). A clip recorded by a phone that senses depth keeps, beside it, how far away every
//! part of the picture was: `images/<photo id>.depth`. The file holds deflate-compressed 16-bit millimetre frames with
//! their times, the depth camera's lens values, the source (`lidar`: measured; `estimated`: ARCore's guess from the
//! phone's movement) and the clip's SHA-256. This crate writes and reads it, looks up depth at a clip pixel, turns a pick
//! into a point in the camera's 3D frame, and measures distances with an uncertainty. Pure: no file, clock or entropy.

use miniz_oxide::deflate::compress_to_vec;
use miniz_oxide::inflate::decompress_to_vec;
use serde::{Deserialize, Serialize};

/// The file's first bytes.
pub const MAGIC: &[u8; 8] = b"CCDEPTH1";
/// The format version this crate writes and reads.
pub const VERSION: u32 = 1;

/// Where the depth came from.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Source {
    /// Measured by LiDAR (iPhone, iPad).
    Lidar,
    /// Estimated by ARCore from the phone's movement (Android): wider uncertainty, said everywhere.
    Estimated,
}

/// The depth camera's intrinsics, in depth pixels.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Lens {
    /// Focal length, x (pixels).
    pub fx: f64,
    /// Focal length, y (pixels).
    pub fy: f64,
    /// Principal point, x (pixels).
    pub cx: f64,
    /// Principal point, y (pixels).
    pub cy: f64,
}

/// The file's header.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Header {
    /// The format version ([`VERSION`]).
    pub version: u32,
    /// Measured or estimated.
    pub source: Source,
    /// Depth frame width (pixels).
    pub width: u32,
    /// Depth frame height (pixels).
    pub height: u32,
    /// The clip's picture width the depth covers (pixels).
    pub video_width: u32,
    /// The clip's picture height the depth covers (pixels).
    pub video_height: u32,
    /// The depth camera's lens.
    pub lens: Lens,
    /// SHA-256 of the clip this depth was recorded with.
    pub clip_sha: String,
    /// The capture frame is north-aligned (ARKit `.gravityAndHeading`: x east, y up, z south); false on Android.
    #[serde(default)]
    pub north_aligned: bool,
    /// The camera's position in the capture frame when recording started.
    #[serde(default)]
    pub start_camera: [f64; 3],
    /// Station cards seen while recording, capture frame (`cave_capture::CardSeen`, as a LiDAR shot lists them).
    #[serde(default)]
    pub cards: Vec<cave_capture::CardSeen>,
    /// When each card was first accepted (steady), seconds into the clip: `(card id, t)`.
    #[serde(default)]
    pub card_times: Vec<(u32, f64)>,
    /// Each frame carries the camera's pose (camera to capture frame, 3×4 row-major, f32) after its time.
    #[serde(default)]
    pub posed: bool,
}

/// Why a depth file could not be used.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DepthError {
    /// It does not start with [`MAGIC`].
    BadMagic,
    /// The header is not this format's JSON (or another version).
    BadHeader(String),
    /// The file ends early.
    Truncated,
    /// A frame does not inflate to `width × height` readings, or there is no such frame.
    BadFrame,
    /// It belongs to another clip.
    WrongClip,
}

impl std::fmt::Display for DepthError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            DepthError::BadMagic => f.write_str("not a CaveCAD depth file"),
            DepthError::BadHeader(e) => write!(f, "the depth file's header cannot be read ({e})"),
            DepthError::Truncated => f.write_str("the depth file is cut short"),
            DepthError::BadFrame => f.write_str("a depth frame is damaged"),
            DepthError::WrongClip => f.write_str("the depth file belongs to another clip"),
        }
    }
}

impl std::error::Error for DepthError {}

/// Writes a depth file: `frames` are (seconds from the clip's start, millimetres row by row from the top left, 0 for
/// no reading), in any order.
pub fn write(header: &Header, frames: &[(f64, Vec<u16>)]) -> Vec<u8> {
    let h = Header { posed: false, ..header.clone() };
    write_frames(&h, frames.iter().map(|(t, mm)| (*t, None, mm.as_slice())))
}

/// Writes a depth file whose frames carry the camera's pose (camera to capture frame, 3×4 row-major).
pub fn write_posed(header: &Header, frames: &[(f64, [f32; 12], Vec<u16>)]) -> Vec<u8> {
    let h = Header { posed: true, ..header.clone() };
    write_frames(&h, frames.iter().map(|(t, p, mm)| (*t, Some(*p), mm.as_slice())))
}

fn write_frames<'a>(header: &Header, frames: impl ExactSizeIterator<Item = (f64, Option<[f32; 12]>, &'a [u16])>) -> Vec<u8> {
    let mut out = MAGIC.to_vec();
    let h = serde_json::to_vec(header).unwrap_or_default();
    out.extend((h.len() as u32).to_le_bytes());
    out.extend(h);
    out.extend((frames.len() as u32).to_le_bytes());
    for (t, pose, mm) in frames {
        let raw: Vec<u8> = mm.iter().flat_map(|v| v.to_le_bytes()).collect();
        let z = compress_to_vec(&raw, 6);
        out.extend(t.to_le_bytes());
        if let Some(p) = pose {
            for v in p {
                out.extend(v.to_le_bytes());
            }
        }
        out.extend((z.len() as u32).to_le_bytes());
        out.extend(z);
    }
    out
}

/// A read depth file: its header and its frames (kept compressed until asked for), in time order.
#[derive(Clone, Debug)]
pub struct DepthFile {
    /// The header.
    pub header: Header,
    frames: Vec<Frame>,
}

#[derive(Clone, Debug)]
struct Frame {
    t: f64,
    pose: Option<[f64; 12]>,
    z: Vec<u8>,
}

struct Cursor<'a> {
    b: &'a [u8],
    at: usize,
}

impl Cursor<'_> {
    fn take(&mut self, n: usize) -> Result<&[u8], DepthError> {
        let end = self.at.checked_add(n).ok_or(DepthError::Truncated)?;
        let s = self.b.get(self.at..end).ok_or(DepthError::Truncated)?;
        self.at = end;
        Ok(s)
    }
    fn u32(&mut self) -> Result<u32, DepthError> {
        Ok(u32::from_le_bytes(self.take(4)?.try_into().map_err(|_| DepthError::Truncated)?))
    }
    fn f64(&mut self) -> Result<f64, DepthError> {
        Ok(f64::from_le_bytes(self.take(8)?.try_into().map_err(|_| DepthError::Truncated)?))
    }
    fn f32(&mut self) -> Result<f32, DepthError> {
        Ok(f32::from_le_bytes(self.take(4)?.try_into().map_err(|_| DepthError::Truncated)?))
    }
}

/// Reads a depth file. `clip_sha`: when given, a file for another clip is refused.
pub fn read(bytes: &[u8], clip_sha: Option<&str>) -> Result<DepthFile, DepthError> {
    let mut c = Cursor { b: bytes, at: 0 };
    if bytes.len() < 8 || &bytes[..8] != MAGIC {
        return Err(DepthError::BadMagic);
    }
    c.take(8)?;
    let n = c.u32()? as usize;
    let header: Header = serde_json::from_slice(c.take(n)?).map_err(|e| DepthError::BadHeader(e.to_string()))?;
    if header.version != VERSION || header.width == 0 || header.height == 0 || header.video_width == 0 || header.video_height == 0 {
        return Err(DepthError::BadHeader("unsupported version or size".into()));
    }
    if clip_sha.is_some_and(|s| s != header.clip_sha) {
        return Err(DepthError::WrongClip);
    }
    let count = c.u32()? as usize;
    let mut frames = Vec::with_capacity(count.min(10_000));
    for _ in 0..count {
        let t = c.f64()?;
        let pose = if header.posed {
            let mut p = [0.0f64; 12];
            for v in &mut p {
                *v = c.f32()? as f64;
            }
            Some(p)
        } else {
            None
        };
        let len = c.u32()? as usize;
        frames.push(Frame { t, pose, z: c.take(len)?.to_vec() });
    }
    frames.sort_by(|a, b| a.t.total_cmp(&b.t));
    Ok(DepthFile { header, frames })
}

/// Whether point `index` survives thinning to about `keep` (0 to 1) of the points, decided by a seeded hash
/// (splitmix64): the same seed always keeps the same points, so a thinned cloud never flickers between redraws.
pub fn thin_keep(index: u64, seed: u64, keep: f64) -> bool {
    if keep >= 1.0 {
        return true;
    }
    let mut z = index ^ seed.wrapping_mul(0x9E37_79B9_7F4A_7C15);
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^= z >> 31;
    (z as f64) < keep.max(0.0) * u64::MAX as f64
}

/// One standard deviation of a depth reading `d` metres away: LiDAR 3 cm + 1% of the distance (about ±5 cm at 2 m);
/// estimated 6 cm + 18% (about ±0.6 m at 3 m).
pub fn sigma(source: Source, d: f64) -> f64 {
    match source {
        Source::Lidar => 0.03 + 0.01 * d,
        Source::Estimated => 0.06 + 0.18 * d,
    }
}

/// What a tap (or two) measured, in metres.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Measure {
    /// Measured or estimated.
    pub source: Source,
    /// The time of the depth frame used.
    pub frame_time: f64,
    /// The first point's distance from the camera.
    pub a: f64,
    /// Its uncertainty (one standard deviation).
    pub a_sigma: f64,
    /// The second point's distance from the camera.
    pub b: Option<f64>,
    /// Its uncertainty.
    pub b_sigma: Option<f64>,
    /// The distance between the two points.
    pub between: Option<f64>,
    /// Its uncertainty: √(σa² + σb²).
    pub between_sigma: Option<f64>,
}

impl DepthFile {
    /// How many frames.
    pub fn len(&self) -> usize {
        self.frames.len()
    }

    /// True with no frames.
    pub fn is_empty(&self) -> bool {
        self.frames.is_empty()
    }

    /// The time (seconds from the clip's start) of frame `i`.
    pub fn time_of(&self, i: usize) -> f64 {
        self.frames.get(i).map_or(f64::NAN, |f| f.t)
    }

    /// The frame nearest in time to `t`, or `None` with no frames.
    pub fn frame_at(&self, t: f64) -> Option<usize> {
        if self.frames.is_empty() {
            return None;
        }
        let i = self.frames.partition_point(|f| f.t < t);
        if i == 0 {
            return Some(0);
        }
        if i == self.frames.len() {
            return Some(i - 1);
        }
        Some(if (self.frames[i].t - t).abs() < (t - self.frames[i - 1].t).abs() { i } else { i - 1 })
    }

    /// Frame `i`'s readings, millimetres row by row (0: no reading).
    pub fn frame(&self, i: usize) -> Result<Vec<u16>, DepthError> {
        let z = &self.frames.get(i).ok_or(DepthError::BadFrame)?.z;
        let raw = decompress_to_vec(z).map_err(|_| DepthError::BadFrame)?;
        let n = (self.header.width * self.header.height) as usize;
        if raw.len() != n * 2 {
            return Err(DepthError::BadFrame);
        }
        Ok(raw.chunks_exact(2).map(|b| u16::from_le_bytes([b[0], b[1]])).collect())
    }

    /// The depth pixel under clip pixel (x, y).
    fn depth_px(&self, x: f64, y: f64) -> (f64, f64) {
        let h = &self.header;
        (x * h.width as f64 / h.video_width as f64, y * h.height as f64 / h.video_height as f64)
    }

    /// The median of the valid readings in the 3×3 around depth pixel (u, v) of `mm`, in metres.
    fn median_at(&self, mm: &[u16], u: f64, v: f64) -> Option<f64> {
        let (w, h) = (self.header.width as i64, self.header.height as i64);
        let (cu, cv) = (u.floor() as i64, v.floor() as i64);
        let mut vals: Vec<u16> = Vec::with_capacity(9);
        for dv in -1..=1 {
            for du in -1..=1 {
                let (x, y) = (cu + du, cv + dv);
                if x >= 0 && y >= 0 && x < w && y < h {
                    let r = mm[(y * w + x) as usize];
                    if r > 0 {
                        vals.push(r);
                    }
                }
            }
        }
        if vals.is_empty() {
            return None;
        }
        vals.sort_unstable();
        Some(vals[vals.len() / 2] as f64 / 1000.0)
    }

    /// The depth (metres along the camera's axis) at clip pixel (x, y) in frame `i`: the median of the valid readings
    /// around it; `None` where nothing was read.
    pub fn depth_at(&self, i: usize, x: f64, y: f64) -> Result<Option<f64>, DepthError> {
        let mm = self.frame(i)?;
        let (u, v) = self.depth_px(x, y);
        Ok(self.median_at(&mm, u, v))
    }

    /// The point under clip pixel (x, y) in frame `i`, in the camera's frame (metres; x right, y down, z ahead).
    pub fn point_at(&self, i: usize, x: f64, y: f64) -> Result<Option<[f64; 3]>, DepthError> {
        let mm = self.frame(i)?;
        Ok(self.point_in(&mm, x, y))
    }

    fn point_in(&self, mm: &[u16], x: f64, y: f64) -> Option<[f64; 3]> {
        let (u, v) = self.depth_px(x, y);
        let z = self.median_at(mm, u, v)?;
        let l = self.header.lens;
        // the pick's centre in depth pixels: the pixel's middle is at +0.5
        let (pu, pv) = (u.floor() + 0.5, v.floor() + 0.5);
        Some([(pu - 0.5 - l.cx) / l.fx * z, (pv - 0.5 - l.cy) / l.fy * z, z])
    }

    /// Frame `i`'s camera pose (camera to capture frame, 3×4 row-major), when the file is posed.
    pub fn pose(&self, i: usize) -> Option<[f64; 12]> {
        self.frames.get(i).and_then(|f| f.pose)
    }

    /// The camera's position in the capture frame at frame `i`.
    pub fn position(&self, i: usize) -> Option<[f64; 3]> {
        self.pose(i).map(|p| [p[3], p[7], p[11]])
    }

    /// Where the camera looks at frame `i` (unit, capture frame): its −z axis.
    pub fn forward(&self, i: usize) -> Option<[f64; 3]> {
        self.pose(i).map(|p| [-p[2], -p[6], -p[10]])
    }

    /// The camera's path: `(t, position)` for every posed frame, in time order.
    pub fn path(&self) -> Vec<(f64, [f64; 3])> {
        (0..self.frames.len()).filter_map(|i| self.position(i).map(|p| (self.frames[i].t, p))).collect()
    }

    /// Depth points in the capture frame, each with its distance from the camera that saw it, from every `every`-th
    /// posed frame up to `upto` seconds, every `stride`-th depth pixel each way, thinned to about `keep` of them
    /// ([`thin_keep`], seeded by `seed`: the same clip always keeps the same points). A pixel (u, v) at depth z is
    /// (u − cx)/fx·z right, (v − cy)/fy·z down, z ahead in the camera; ARKit and ARCore cameras have y up and look down
    /// −z, so that is (x, −y, −z) before the pose.
    pub fn cloud(&self, upto: f64, every: usize, stride: usize, keep: f64, seed: u64) -> Result<Vec<([f64; 3], f64)>, DepthError> {
        let (w, h) = (self.header.width as usize, self.header.height as usize);
        let l = self.header.lens;
        let mut out = Vec::new();
        for i in (0..self.frames.len()).step_by(every.max(1)) {
            let Some(p) = self.frames[i].pose.filter(|_| self.frames[i].t <= upto) else { continue };
            let mm = self.frame(i)?;
            for v in (0..h).step_by(stride.max(1)) {
                for u in (0..w).step_by(stride.max(1)) {
                    let d = mm[v * w + u];
                    if d == 0 || !thin_keep(((i as u64) << 32) | (v * w + u) as u64, seed, keep) {
                        continue;
                    }
                    let z = d as f64 / 1000.0;
                    let c = [(u as f64 - l.cx) / l.fx * z, -((v as f64 - l.cy) / l.fy * z), -z];
                    out.push((
                        [
                            p[0] * c[0] + p[1] * c[1] + p[2] * c[2] + p[3],
                            p[4] * c[0] + p[5] * c[1] + p[6] * c[2] + p[7],
                            p[8] * c[0] + p[9] * c[1] + p[10] * c[2] + p[11],
                        ],
                        (c[0] * c[0] + c[1] * c[1] + c[2] * c[2]).sqrt(),
                    ));
                }
            }
        }
        Ok(out)
    }

    /// Measures at `t` seconds: the first pick's distance from the camera, and with a second pick, the distance between
    /// them. `None` when the first pick (or the second, when given) has no reading.
    pub fn measure(&self, t: f64, a: (f64, f64), b: Option<(f64, f64)>) -> Result<Option<Measure>, DepthError> {
        let Some(i) = self.frame_at(t) else {
            return Ok(None);
        };
        let mm = self.frame(i)?;
        let src = self.header.source;
        let norm = |p: [f64; 3]| (p[0] * p[0] + p[1] * p[1] + p[2] * p[2]).sqrt();
        let Some(pa) = self.point_in(&mm, a.0, a.1) else {
            return Ok(None);
        };
        let da = norm(pa);
        let mut m = Measure { source: src, frame_time: self.time_of(i), a: da, a_sigma: sigma(src, da), b: None, b_sigma: None, between: None, between_sigma: None };
        if let Some(b) = b {
            let Some(pb) = self.point_in(&mm, b.0, b.1) else {
                return Ok(None);
            };
            let db = norm(pb);
            m.b = Some(db);
            m.b_sigma = Some(sigma(src, db));
            m.between = Some(norm([pa[0] - pb[0], pa[1] - pb[1], pa[2] - pb[2]]));
            m.between_sigma = Some(sigma(src, da).hypot(sigma(src, db)));
        }
        Ok(Some(m))
    }
}
```

The `- 0.5` and `+ 0.5` cancel, so a pick maps to its depth pixel's own coordinate `u.floor()`. The test checks 480 → u = 128 = cx → X = 0, and 855 → u = 228 → X = (228 − 128)/200 × 2 = 1.0. Run `cargo test -p cave-depth` → `test result: ok. 6 passed`.

- [ ] **Step 4: CLAUDE.md and checks.** Append ` -p cave-depth` to the wasm32 build line. In "The cave file" paragraph, after the station photos sentence, add: `A clip's depth is a package file beside it (`crates/cave-depth`: `images/<photo id>.depth`, measured or estimated); a saved measurement is a `ClipMeasure` that stores only the picks.` Then:

```bash
export PATH=/opt/homebrew/opt/rustup/bin:$PATH
cargo fmt -p cave-depth && cargo fmt -p cave-depth --check
cargo clippy -p cave-depth --all-targets -- -D warnings
cargo build --target wasm32-unknown-unknown -p cave-id -p cave-store -p cave-log -p cave-geom -p cave-doc -p cave-survey -p cave-notebook -p cave-scans -p cave-pattern -p cave-snap -p cave-geo -p cave-oplog -p cave-lidar -p cave-shield -p cave-photo -p cave-depth
python3 tools/make_code_index.py
```

- [ ] **Step 5: Commit.**

```bash
git add crates/cave-depth Cargo.lock CLAUDE.md docs/CODE-INDEX.md
git commit -m "cave-depth: the .depth file (frames, lens, source), lookup, measure with uncertainty" -m "Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>"
```

---

### Task 3: Placing a clip by Capture's station cards (cave-photo)

**Goal:** A depth clip whose file lists station cards is placed in the survey the way a LiDAR shot is. Each seen card goes to a station:
- CURRENT on the clip's station: the standing one, or one of its neighbours when that fits better. A person's chosen station is the only one tried.
- FORWARD and REAR on that station's neighbours along a leg.

Every assignment is tried, and the best fit within `cave_capture::misfit_limit` is kept (`cave_capture::fit_turn_shift`, scale locked). A north-aligned frame (iOS) can be placed by one card. A card that disagrees is dropped and named. With no usable cards the clip falls back to the compass at the standing station, saying why. The placement is derived each time and never stored. Moving a photo sets `PhotoStationChosen`.

**Files:**
- Create: `crates/cave-photo/src/place.rs`
- Modify: `crates/cave-photo/src/lib.rs` (`pub mod place;`; `move_to` sets `PhotoStationChosen`)
- Modify: `crates/cave-photo/Cargo.toml` (`cave-capture`, `cave-survey` dependencies)
- Modify: `docs/CODE-INDEX.md`
- Test: `crates/cave-photo/src/place.rs`

**Acceptance Criteria:**
- [ ] Three cards seen in a turned and shifted frame place the clip at its standing station with every card within a millimetre, and the transform takes each card onto its station.
- [ ] Cards that fit the standing station's neighbour (the person stood at A5, the session said A4) place it at A5, the CURRENT card's station.
- [ ] A chosen station is the only CURRENT tried.
- [ ] A FORWARD card 0.6 m off is dropped with "FORWARD card is 0.6 m from where A5 should be, so it was not used", and the other two place the clip.
- [ ] No card gives "no station card seen". One card in a frame without north gives "the direction cannot be fixed". One card in a north-aligned frame places by shift alone.
- [ ] Plumbline Pit: CURRENT and FORWARD straight above each other at a pitch cannot fix the direction without north (compass fallback, said so). With north they place by shift, and nothing invents a bearing.
- [ ] `move_to` sets `PhotoStationChosen`.

**Verify:** `export PATH=/opt/homebrew/opt/rustup/bin:$PATH && cargo test -p cave-photo place::` → `test result: ok. 6 passed`

**Steps:**

- [ ] **Step 1: Write the module with its tests.** Add `pub mod place;` at the top of `crates/cave-photo/src/lib.rs` (after the `use` lines), and add to `crates/cave-photo/Cargo.toml` `[dependencies]`: `cave-capture = { path = "../cave-capture" }` and `cave-survey = { path = "../cave-survey" }`. Create `crates/cave-photo/src/place.rs`:

```rust
//! Placing a depth clip by Capture's station cards (spec Part G, "Placed by station cards"). While a depth clip records,
//! the phone finds the CURRENT, FORWARD and REAR cards and keeps each one's place in its own tracked frame (the depth
//! file's `cards`, in `cave_capture::CardSeen` form). Here those places are matched to the survey's stations:
//! - CURRENT on the station the clip was taken at: the standing station, or one of its neighbours when the cards fit
//!   that better (a person's chosen station is the only one tried);
//! - FORWARD and REAR on that station's neighbours along a leg.
//!
//! Every assignment is tried and the best fit kept (`cave_capture::fit_turn_shift`, scale locked); a north-aligned frame
//! (ARKit `.gravityAndHeading`) needs only a shift, so one card is enough there. A card farther from its station than
//! `cave_capture::misfit_limit` allows is not used and is named. With no usable card the clip is placed by the compass at
//! its standing station and the reason is given. The placement is derived each time from the depth file and the survey,
//! never stored; only a person's choice of station is (`PhotoStationChosen`).

use cave_capture::{CardSeen, Rigid, capture_to_survey, fit_turn_shift, misfit_limit};
use cave_doc::Document;
use cave_id::Id;
use cave_lidar::{CARD_CURRENT, CARD_FORWARD, CARD_REAR};
use cave_survey::Vec3;
use serde::Serialize;

/// A station as placement sees it: its id, label and survey position.
#[derive(Clone, Debug, PartialEq)]
pub struct Station {
    /// Its id.
    pub id: Id,
    /// Its label.
    pub label: String,
    /// Survey position, metres (x east, y north, z up).
    pub pos: Vec3,
}

/// The cave's stations with their positions (as Capture places by them) and the station pairs joined by a leg.
pub fn survey_stations(doc: &Document) -> (Vec<Station>, Vec<(Id, Id)>) {
    let stations = cave_capture::stations(doc).into_iter().map(|s| Station { id: s.id, label: s.label, pos: s.pos }).collect();
    let legs = cave_survey::extract(doc).legs.iter().map(|l| (l.from, l.to)).collect();
    (stations, legs)
}

/// A card used to place a clip.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct CardUse {
    /// CURRENT, FORWARD or REAR.
    pub word: String,
    /// The station it was on (id).
    pub station: String,
    /// That station's label.
    pub label: String,
    /// How far the placed card is from its station, metres.
    pub off_m: f64,
}

/// How a clip is placed (derived each time, never stored).
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct ClipPlace {
    /// Placed by its cards; otherwise by the compass at the standing station.
    pub by_cards: bool,
    /// The station it was taken at: the CURRENT card's when placed by cards, else the standing station (id).
    pub station: Option<String>,
    /// That station's label.
    pub label: String,
    /// The cards used, CURRENT first.
    pub used: Vec<CardUse>,
    /// The largest distance left between a used card and its station, metres.
    pub residual_m: f64,
    /// Cards seen but not used, each with why.
    pub dropped: Vec<String>,
    /// Why it is not placed by cards ('' when it is).
    pub why: String,
}

/// A placement and, when placed by cards, the transform from the survey axes of the capture frame
/// (`cave_capture::capture_to_survey`) to the survey.
#[derive(Clone, Debug, PartialEq)]
pub struct Placed {
    /// The placement.
    pub place: ClipPlace,
    /// The transform, when placed by cards.
    pub rigid: Option<Rigid>,
}

/// Two cards must be at least this far apart sideways to fix the direction between them (as in `cave_capture`).
const SIDEWAYS_M: f64 = 0.30;

fn word(id: u32) -> &'static str {
    match id {
        CARD_CURRENT => "CURRENT",
        CARD_FORWARD => "FORWARD",
        _ => "REAR",
    }
}

struct Fit {
    rigid: Rigid,
    residual: f64,
    limit: f64,
    offs: Vec<f64>,
}

/// Fits cards (survey axes of the capture frame) onto stations: turn and shift when two or more are spread sideways,
/// shift alone in a north-aligned frame. `None` when the direction cannot be fixed.
fn fit(pairs: &[(Vec3, Vec3)], north_aligned: bool) -> Option<Fit> {
    if pairs.is_empty() {
        return None;
    }
    let most = |f: &dyn Fn(Vec3) -> f64| pairs.iter().flat_map(|a| pairs.iter().map(move |b| (a.1, b.1))).map(|(a, b)| f(b.minus(a))).fold(0.0, f64::max);
    let spread = most(&|v: Vec3| v.horizontal());
    let separation = most(&|v: Vec3| v.norm());
    let rigid = if pairs.len() >= 2 && spread >= SIDEWAYS_M {
        fit_turn_shift(pairs)?.0
    } else if north_aligned {
        let n = pairs.len() as f64;
        let d = pairs.iter().fold(Vec3::new(0.0, 0.0, 0.0), |a, (s, t)| {
            let m = t.minus(*s);
            Vec3::new(a.x + m.x / n, a.y + m.y / n, a.z + m.z / n)
        });
        Rigid { yaw: 0.0, shift: d }
    } else {
        return None;
    };
    let offs: Vec<f64> = pairs.iter().map(|(s, t)| rigid.apply(*s).minus(*t).norm()).collect();
    let residual = offs.iter().copied().fold(0.0, f64::max);
    Some(Fit { rigid, residual, limit: misfit_limit(separation), offs })
}

/// Places a clip by its `cards` (capture frame). `standing`: the photo's station; `chosen`: a person picked it (then it
/// is the only CURRENT tried). `north_aligned`: the frame's north is true north (iOS).
pub fn place_clip(stations: &[Station], legs: &[(Id, Id)], standing: Option<Id>, chosen: bool, cards: &[CardSeen], north_aligned: bool) -> Placed {
    let at = |id: Id| stations.iter().find(|s| s.id == id);
    let compass = |why: String, dropped: Vec<String>| Placed {
        place: ClipPlace {
            by_cards: false,
            station: standing.map(|s| s.to_string()),
            label: standing.and_then(at).map(|s| s.label.clone()).unwrap_or_default(),
            used: Vec::new(),
            residual_m: 0.0,
            dropped,
            why,
        },
        rigid: None,
    };
    let seen: Vec<(u32, Vec3)> = [CARD_CURRENT, CARD_FORWARD, CARD_REAR]
        .iter()
        .filter_map(|&id| cards.iter().find(|c| c.id == id).map(|c| (id, capture_to_survey(c.point))))
        .collect();
    let Some(standing_id) = standing.filter(|s| at(*s).is_some()) else {
        return compass("its station is not in the survey yet".into(), Vec::new());
    };
    if seen.is_empty() {
        return compass("no station card seen".into(), Vec::new());
    }
    let neighbours = |s: Id| -> Vec<Id> {
        let mut v: Vec<Id> = legs
            .iter()
            .filter_map(|&(a, b)| if a == s { Some(b) } else if b == s { Some(a) } else { None })
            .filter(|n| at(*n).is_some())
            .collect();
        v.sort();
        v.dedup();
        v
    };
    let currents: Vec<Id> = if chosen { vec![standing_id] } else { std::iter::once(standing_id).chain(neighbours(standing_id)).collect() };
    // (cards used with their stations, cards dropped with their stations, the fit)
    type Try = (Vec<(u32, Id)>, Vec<(u32, Id)>, Fit);
    let mut best: Option<Try> = None;
    let mut worst_miss: Option<(u32, Id, f64)> = None;
    let mut could_fit = false;
    for &c in &currents {
        let nb = neighbours(c);
        let options = |id: u32| -> Vec<Option<Id>> {
            if seen.iter().any(|s| s.0 == id) && !nb.is_empty() { nb.iter().map(|&n| Some(n)).collect() } else { vec![None] }
        };
        for f in options(CARD_FORWARD) {
            for r in options(CARD_REAR) {
                if f.is_some() && f == r {
                    continue;
                }
                let full: Vec<(u32, Id)> = seen
                    .iter()
                    .filter_map(|&(id, _)| match id {
                        CARD_CURRENT => Some((id, c)),
                        CARD_FORWARD => f.map(|s| (id, s)),
                        _ => r.map(|s| (id, s)),
                    })
                    .collect();
                // the full set, then each set with one card left out
                let mut sets: Vec<(Vec<(u32, Id)>, Vec<(u32, Id)>)> = vec![(full.clone(), Vec::new())];
                if full.len() > 1 {
                    for k in 0..full.len() {
                        let mut kept = full.clone();
                        let out = kept.remove(k);
                        sets.push((kept, vec![out]));
                    }
                }
                for (used, dropped) in sets {
                    let pairs: Vec<(Vec3, Vec3)> = used
                        .iter()
                        .map(|&(id, s)| (seen.iter().find(|x| x.0 == id).unwrap().1, at(s).unwrap().pos))
                        .collect();
                    let Some(fit) = fit(&pairs, north_aligned) else { continue };
                    if c == standing_id {
                        could_fit = true; // the reasons given refer to the standing station's own cards
                    }
                    if fit.residual > fit.limit {
                        let (k, off) = fit.offs.iter().copied().enumerate().fold((0, 0.0), |m, (i, o)| if o > m.1 { (i, o) } else { m });
                        if c == standing_id && dropped.is_empty() && worst_miss.is_none_or(|w| off < w.2) {
                            worst_miss = Some((used[k].0, used[k].1, off));
                        }
                        continue;
                    }
                    let rank = |t: &Try| (t.1.len(), t.0.first().is_some_and(|u| u.1 != standing_id), t.2.residual);
                    let cand: Try = (used, dropped, fit);
                    if best.as_ref().is_none_or(|b| rank(&cand).partial_cmp(&rank(b)) == Some(std::cmp::Ordering::Less)) {
                        best = Some(cand);
                    }
                }
            }
        }
    }
    let label = |s: Id| at(s).map(|x| x.label.clone()).unwrap_or_default();
    let Some((used, dropped, fit)) = best else {
        let why = match worst_miss {
            Some((id, s, off)) => format!("cards disagree: the {} card is {off:.1} m from where {} should be", word(id), label(s)),
            None if !could_fit && seen.len() == 1 => "one card seen, and this phone's frame has no north: the direction cannot be fixed".into(),
            None => "the cards are straight above each other, so the direction cannot be fixed".into(),
        };
        return compass(why, Vec::new());
    };
    let dropped_words: Vec<String> = dropped
        .iter()
        .map(|&(id, s)| {
            let p = seen.iter().find(|x| x.0 == id).unwrap().1;
            let off = fit.rigid.apply(p).minus(at(s).unwrap().pos).norm();
            format!("{} card is {off:.1} m from where {} should be, so it was not used", word(id), label(s))
        })
        .collect();
    let current = used.iter().find(|u| u.0 == CARD_CURRENT).map(|u| u.1).unwrap_or(standing_id);
    Placed {
        place: ClipPlace {
            by_cards: true,
            station: Some(current.to_string()),
            label: label(current),
            used: used
                .iter()
                .zip(&fit.offs)
                .map(|(&(id, s), &off)| CardUse { word: word(id).into(), station: s.to_string(), label: label(s), off_m: off })
                .collect(),
            residual_m: fit.residual,
            dropped: dropped_words,
            why: String::new(),
        },
        rigid: Some(fit.rigid),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use cave_doc::ActorId;

    fn st(name: &str, x: f64, y: f64, z: f64) -> Station {
        Station { id: Id::from_name(name), label: name.into(), pos: Vec3::new(x, y, z) }
    }

    /// A3 - A4 - A5 along a passage.
    fn passage() -> (Vec<Station>, Vec<(Id, Id)>) {
        let s = vec![st("A3", 0.0, 0.0, 0.0), st("A4", 5.0, 1.0, 0.0), st("A5", 9.0, 4.0, 1.0)];
        let legs = vec![(s[0].id, s[1].id), (s[1].id, s[2].id)];
        (s, legs)
    }

    /// The capture-frame point that a frame turned by `yaw` and shifted puts on survey point `v`.
    fn seen_at(frame: &Rigid, v: Vec3) -> [f64; 3] {
        let a = frame.inverse().apply(v); // survey axes of the capture frame
        [a.x, a.z, -a.y] // back out of capture_to_survey: (x, y, z) = (a.x, a.z, -a.y)
    }

    fn card(id: u32, p: [f64; 3]) -> CardSeen {
        CardSeen { id, word: word(id).into(), point: p, corners: Vec::new(), sightings: 12, spread_m: 0.01 }
    }

    fn frame() -> Rigid {
        Rigid { yaw: 37f64.to_radians(), shift: Vec3::new(120.0, -40.0, 3.0) }
    }

    #[test]
    fn three_cards_place_the_clip_on_its_survey() {
        let (s, legs) = passage();
        let f = frame();
        let cards = [card(CARD_CURRENT, seen_at(&f, s[1].pos)), card(CARD_FORWARD, seen_at(&f, s[2].pos)), card(CARD_REAR, seen_at(&f, s[0].pos))];
        let p = place_clip(&s, &legs, Some(s[1].id), false, &cards, false);
        assert!(p.place.by_cards && p.place.label == "A4" && p.place.used.len() == 3 && p.place.residual_m < 1e-6, "{:?}", p.place);
        let r = p.rigid.unwrap();
        for c in &cards {
            let to = r.apply(capture_to_survey(c.point));
            assert!(s.iter().any(|x| to.minus(x.pos).norm() < 1e-6), "each card lands on its station");
        }
    }

    #[test]
    fn the_current_cards_station_wins() {
        let (s, legs) = passage();
        let f = frame();
        // the person stood at A5 (CURRENT there, REAR on A4), the session still said A4
        let cards = [card(CARD_CURRENT, seen_at(&f, s[2].pos)), card(CARD_REAR, seen_at(&f, s[1].pos))];
        let p = place_clip(&s, &legs, Some(s[1].id), false, &cards, false);
        assert!(p.place.by_cards && p.place.label == "A5", "{:?}", p.place);
        let chosen = place_clip(&s, &legs, Some(s[1].id), true, &cards, false);
        assert_eq!(chosen.place.label, "A4", "a person's choice is the only station tried");
    }

    #[test]
    fn a_card_that_disagrees_is_dropped_and_named() {
        let (s, legs) = passage();
        let f = frame();
        let off = Vec3::new(s[2].pos.x + 0.6, s[2].pos.y, s[2].pos.z);
        let cards = [card(CARD_CURRENT, seen_at(&f, s[1].pos)), card(CARD_FORWARD, seen_at(&f, off)), card(CARD_REAR, seen_at(&f, s[0].pos))];
        let p = place_clip(&s, &legs, Some(s[1].id), false, &cards, false);
        assert!(p.place.by_cards && p.place.used.len() == 2, "{:?}", p.place);
        assert_eq!(p.place.dropped, vec!["FORWARD card is 0.6 m from where A5 should be, so it was not used".to_string()]);
    }

    #[test]
    fn without_cards_or_north_the_compass_places_it_and_says_why() {
        let (s, legs) = passage();
        let f = frame();
        let none = place_clip(&s, &legs, Some(s[1].id), false, &[], true);
        assert!(!none.place.by_cards && none.place.why == "no station card seen" && none.place.label == "A4");
        let one = [card(CARD_CURRENT, seen_at(&f, s[1].pos))];
        let p = place_clip(&s, &legs, Some(s[1].id), false, &one, false);
        assert!(!p.place.by_cards && p.place.why.contains("the direction cannot be fixed"), "{:?}", p.place);
        // north-aligned (iOS): one card places by a shift; the frame is not turned
        let north = Rigid { yaw: 0.0, shift: Vec3::new(10.0, 2.0, -1.0) };
        let q = place_clip(&s, &legs, Some(s[1].id), false, &[card(CARD_CURRENT, seen_at(&north, s[1].pos))], true);
        assert!(q.place.by_cards && q.rigid.unwrap().yaw == 0.0 && q.place.residual_m < 1e-9);
        assert!(!place_clip(&s, &legs, None, false, &one, true).place.by_cards, "a waiting photo is not placed");
    }

    #[test]
    fn plumbline_pit_cards_straight_above_each_other_need_north() {
        let path = format!("{}/../cave-survey/tests/golden/PlumblinePit.json", env!("CARGO_MANIFEST_DIR"));
        let doc = cave_fixture::from_shot_list(&std::fs::read_to_string(path).unwrap(), ActorId(1)).unwrap();
        let (s, legs) = survey_stations(&doc);
        // a pitch: a leg whose ends are within 30 cm sideways
        let (top, bottom) = legs
            .iter()
            .filter_map(|&(a, b)| Some((s.iter().find(|x| x.id == a)?, s.iter().find(|x| x.id == b)?)))
            .find(|(a, b)| b.pos.minus(a.pos).horizontal() < SIDEWAYS_M && (b.pos.z - a.pos.z).abs() > 2.0)
            .expect("Plumbline Pit has a free-hanging pitch");
        let f = frame();
        let cards = [card(CARD_CURRENT, seen_at(&f, top.pos)), card(CARD_FORWARD, seen_at(&f, bottom.pos))];
        let p = place_clip(&s, &legs, Some(top.id), false, &cards, false);
        assert!(!p.place.by_cards && p.place.why.contains("straight above each other"), "{:?}", p.place);
        let north = Rigid { yaw: 0.0, shift: Vec3::new(3.0, 4.0, 5.0) };
        let cards = [card(CARD_CURRENT, seen_at(&north, top.pos)), card(CARD_FORWARD, seen_at(&north, bottom.pos))];
        let q = place_clip(&s, &legs, Some(top.id), false, &cards, true);
        assert!(q.place.by_cards && q.rigid.unwrap().yaw == 0.0 && q.place.residual_m < 1e-6, "with north: a shift, no invented turn");
    }

    #[test]
    fn moving_a_photo_marks_its_station_as_chosen() {
        let path = format!("{}/../cave-survey/tests/golden/PlumblinePit.json", env!("CARGO_MANIFEST_DIR"));
        let mut doc = cave_fixture::from_shot_list(&std::fs::read_to_string(path).unwrap(), ActorId(1)).unwrap();
        let (s, _) = survey_stations(&doc);
        let p = Id::from_name("chosen");
        let add = crate::add(&doc, p, &crate::NewPhoto { ext: "mov".into(), sha: "ab".repeat(32), size: 5, seconds: Some(3.0), station: Some(s[0].id), ..crate::NewPhoto::default() }).unwrap();
        doc.edit(add).unwrap();
        assert!(!doc.entity(p).unwrap().flag(cave_doc::Field::PhotoStationChosen));
        doc.edit(crate::move_to(&doc, &[p], s[1].id).unwrap()).unwrap();
        assert!(doc.entity(p).unwrap().flag(cave_doc::Field::PhotoStationChosen));
    }
}
```

`cave_fixture` is already a dev-dependency of `cave-photo`.

- [ ] **Step 2: See it fail.** `export PATH=/opt/homebrew/opt/rustup/bin:$PATH && cargo test -p cave-photo place::`. All but the last test fail: `moving_a_photo_marks_its_station_as_chosen` asserts `PhotoStationChosen`, which `move_to` does not set yet. If Rust's `Option::is_none_or` or `Vec3`'s `minus`/`norm`/`horizontal` differ in name, use the names `crates/cave-survey/src/vec3.rs` has.

- [ ] **Step 3: `move_to` records the choice.** In `crates/cave-photo/src/lib.rs`'s `move_to`, inside the loop after the label line, add:

```rust
        if !e.flag(Field::PhotoStationChosen) {
            out.push(set(p, Field::PhotoStationChosen, Value::Flag(true))); // a person's choice: cards never overrule it
        }
```

Run `cargo test -p cave-photo` → all pass (`place::` → `test result: ok. 6 passed`). The station photos plan's `move_to` test still passes: it checks station and label only.

- [ ] **Step 4: Checks.** `export PATH=/opt/homebrew/opt/rustup/bin:$PATH && cargo fmt -p cave-photo --check && cargo clippy -p cave-photo --all-targets -- -D warnings`, the wasm32 line, and `python3 tools/make_code_index.py` → clean.

- [ ] **Step 5: Commit.**

```bash
git add crates/cave-photo Cargo.lock docs/CODE-INDEX.md
git commit -m "cave-photo: place a depth clip by Capture's station cards (derived, never stored); PhotoStationChosen" -m "Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>"
```

---

### Task 4: ClipMeasure rules and the depth and measure doors

**Goal:** Measurements can be saved, relabelled, removed and listed on a clip (one undo step each, in the Photos panel's history). The browser can load a clip's depth file into the engine and get a frame or a measurement from it. It can also ask how the clip is placed (by its cards, or by the compass) and for its depth points and path in the survey up to a time in the clip (thinned unless zoomed close). It can get the snap from the compass placement to the card placement, and the clip's direction from the tracked pose. The photo list shows a card-placed clip at its CURRENT card's station.

**Files:**
- Modify: `crates/cave-photo/src/lib.rs` (errors, `add_measure`, `set_measure_label`, `remove_measures`, `MeasureInfo`, `measures_of`; tests)
- Modify: `crates/cave-photo/Cargo.toml` (`cave-geom` dependency)
- Modify: `crates/cave-wasm/Cargo.toml` (`cave-depth`, `cave-survey`), `crates/cave-wasm/src/lib.rs` (`mod depth;`)
- Create: `crates/cave-wasm/src/depth.rs`
- Modify: `crates/cave-wasm/src/photos.rs` (measure doors; tests)
- Modify: `docs/CODE-INDEX.md`
- Test: `crates/cave-photo/src/lib.rs`, `crates/cave-wasm/src/depth.rs`, `crates/cave-wasm/src/photos.rs`

**Acceptance Criteria:**
- [ ] `add_measure` refuses a photo that is not a clip, a time outside the clip, and a non-finite pick. It stores photo, time, picks and the trimmed label; `measures_of` lists a clip's measurements by time.
- [ ] Removing a clip leaves its measurements in the cave, but `measures_of` of a removed clip lists none (they come back with an undo).
- [ ] `depth_load` (bytes and the clip's SHA-256) answers `{source, frames, width, height}` and refuses another clip's file.
- [ ] `depth_frame` gives the millimetres of the frame nearest a time; `depth_measure` gives the `Measure` JSON, or `null` on a hole.
- [ ] `measure_add` / `measure_set_label` / `measure_remove` are undone with `undo("photos")`.
- [ ] `clip_place` gives the placement with `origin` (its station's survey position) and `first_card`; `photo_list` lists a card-placed clip at the CURRENT card's station.
- [ ] `clip_cloud` gives depth points (x y z and distance from the camera) relative to that station, up to a time, thinned by a seed unless asked in full; `clip_path` gives the phone's path.
- [ ] Placed by cards, the points are locked to the survey. Otherwise they are placed by the compass in a north-aligned frame and marked faint (`clip_cloud_faint`), and there are none without north.
- [ ] `clip_snap` gives the change from the compass placement to the card placement, for the 3D view's snap when the first card is accepted.
- [ ] `clip_pose_track` gives true heading and tilt from the pose, with no bearing beyond 80° of tilt.
- [ ] A sheet and the DXF are the same with a placed clip's depth loaded (screen only).

**Verify:** `export PATH=/opt/homebrew/opt/rustup/bin:$PATH && cargo test -p cave-photo && cargo test -p cave-wasm depth:: && cargo test -p cave-wasm photos::` → all pass

**Steps:**

- [ ] **Step 1: Failing rule test.** Add to `crates/cave-photo/src/lib.rs` tests:

```rust
    #[test]
    fn measurements_live_on_a_clip() {
        let mut doc = cave();
        let a4 = station(&doc, "A4");
        let clip = Id::from_name("depth-clip");
        go!(doc, add(&doc, clip, &NewPhoto { ext: "mov".into(), seconds: Some(24.0), ..at(Some(a4), "") }).unwrap());
        let still = Id::from_name("depth-still");
        go!(doc, add(&doc, still, &at(Some(a4), "")).unwrap());
        let (m1, m2) = (Id::from_name("m1"), Id::from_name("m2"));
        let pa = cave_geom::Point::new(105.0, 360.0);
        let pb = cave_geom::Point::new(855.0, 360.0);
        go!(doc, add_measure(&doc, m2, clip, 11.0, pa, Some(pb), " chamber ").unwrap());
        go!(doc, add_measure(&doc, m1, clip, 4.0, pa, None, "").unwrap());
        let list = measures_of(&doc, clip);
        assert_eq!(list.iter().map(|m| m.id.clone()).collect::<Vec<_>>(), vec![m1.to_string(), m2.to_string()], "by time");
        assert_eq!((list[1].label.as_str(), list[1].b), ("chamber", Some([855.0, 360.0])));
        assert_eq!(add_measure(&doc, Id::from_name("x"), still, 1.0, pa, None, ""), Err(PhotoError::NotAClip));
        assert_eq!(add_measure(&doc, Id::from_name("x"), clip, 40.0, pa, None, ""), Err(PhotoError::BadMeasure));
        assert_eq!(add_measure(&doc, Id::from_name("x"), clip, 1.0, cave_geom::Point::new(f64::NAN, 1.0), None, ""), Err(PhotoError::BadMeasure));
        go!(doc, set_measure_label(&doc, m1, "pool").unwrap());
        assert_eq!(measures_of(&doc, clip)[0].label, "pool");
        go!(doc, remove(&doc, &[clip]).unwrap());
        assert!(measures_of(&doc, clip).is_empty(), "a removed clip lists none");
        assert!(doc.entity(m1).is_some(), "but they stay, so an undo brings them back with it");
        go!(doc, remove_measures(&doc, &[m1]).unwrap());
        assert!(doc.entity(m1).is_none());
        assert_eq!(set_measure_label(&doc, m1, "x"), Err(PhotoError::NotAMeasure));
    }
```

Add `cave-geom = { path = "../cave-geom" }` under `[dependencies]` in `crates/cave-photo/Cargo.toml`. `cargo test -p cave-photo` → compile error (`add_measure` not found).

- [ ] **Step 2: The rules.** In `PhotoError` add:

```rust
    /// The photo is not a clip (only a clip with depth takes measurements).
    NotAClip,
    /// No such measurement.
    NotAMeasure,
    /// A measurement outside its clip's time, or with a pick that is not a number.
    BadMeasure,
```

and to `Display`: `PhotoError::NotAClip => "only a clip takes measurements", PhotoError::NotAMeasure => "no such measurement", PhotoError::BadMeasure => "that measurement is outside the clip",`. Then add after `remove`:

```rust
/// A saved measurement as the app lists it. The distance is never stored: the app works it out from the depth file.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct MeasureInfo {
    /// Its id.
    pub id: String,
    /// The clip it is on.
    pub photo: String,
    /// Seconds into the clip.
    pub at: f64,
    /// The first pick, clip pixels.
    pub a: [f64; 2],
    /// The second pick, or `None` for a distance from the camera.
    pub b: Option<[f64; 2]>,
    /// The person's words for it.
    pub label: String,
}

fn measure_entity(doc: &Document, m: Id) -> Result<&Entity, PhotoError> {
    doc.entity(m).filter(|e| e.kind() == Kind::ClipMeasure).ok_or(PhotoError::NotAMeasure)
}

/// The actions that save a measurement `id` on the clip `photo`: the time and the one or two picks (clip pixels),
/// with the person's words for it. The distance is derived from the depth file, never stored.
pub fn add_measure(doc: &Document, id: Id, photo: Id, at: f64, a: cave_geom::Point, b: Option<cave_geom::Point>, label: &str) -> Result<Vec<Action>, PhotoError> {
    let clip = photo_entity(doc, photo)?;
    let seconds = clip.number(Field::PhotoSeconds).ok_or(PhotoError::NotAClip)?;
    let finite = |p: &cave_geom::Point| p.x.is_finite() && p.y.is_finite();
    if !at.is_finite() || at < 0.0 || at > seconds + CLIP_SLACK || !finite(&a) || b.as_ref().is_some_and(|p| !finite(p)) {
        return Err(PhotoError::BadMeasure);
    }
    Ok(vec![
        Action::Create { id, kind: Kind::ClipMeasure },
        set(id, Field::MeasurePhoto, Value::Ref(Some(photo))),
        set(id, Field::MeasureAt, Value::Number(Some(at))),
        set(id, Field::MeasureA, Value::Point(Some(a))),
        set(id, Field::MeasureB, Value::Point(b)),
        set(id, Field::MeasureLabel, Value::Text(label.trim().into())),
    ])
}

/// Sets a measurement's words (trimmed); nothing when unchanged.
pub fn set_measure_label(doc: &Document, id: Id, label: &str) -> Result<Vec<Action>, PhotoError> {
    let e = measure_entity(doc, id)?;
    let label = label.trim();
    Ok(if e.text(Field::MeasureLabel) == label { Vec::new() } else { vec![set(id, Field::MeasureLabel, Value::Text(label.into()))] })
}

/// Takes measurements out of the cave.
pub fn remove_measures(doc: &Document, ids: &[Id]) -> Result<Vec<Action>, PhotoError> {
    ids.iter()
        .map(|&m| {
            measure_entity(doc, m)?;
            Ok(Action::Remove { id: m, kind: Kind::ClipMeasure })
        })
        .collect()
}

/// A clip's saved measurements, by time (none when the clip itself is gone).
pub fn measures_of(doc: &Document, photo: Id) -> Vec<MeasureInfo> {
    if photo_entity(doc, photo).is_err() {
        return Vec::new();
    }
    let xy = |p: Option<cave_geom::Point>| p.map(|p| [p.x, p.y]);
    let mut v: Vec<MeasureInfo> = doc
        .ids_of(Kind::ClipMeasure)
        .into_iter()
        .filter_map(|m| {
            let e = doc.entity(m)?;
            (e.reference(Field::MeasurePhoto) == Some(photo)).then(|| MeasureInfo {
                id: m.to_string(),
                photo: photo.to_string(),
                at: e.number(Field::MeasureAt).unwrap_or(0.0),
                a: xy(e.point(Field::MeasureA)).unwrap_or([0.0, 0.0]),
                b: xy(e.point(Field::MeasureB)),
                label: e.text(Field::MeasureLabel),
            })
        })
        .collect();
    v.sort_by(|a, b| a.at.total_cmp(&b.at).then_with(|| a.id.cmp(&b.id)));
    v
}
```

`Entity` needs a point reader. If `e.point(Field)` does not exist (`grep -n "pub fn point" crates/cave-doc/src/entity.rs`), read it with `match e.get(Field::MeasureA) { Some(Value::Point(p)) => *p, _ => None }`; use whatever accessor `entity.rs` offers for `Value::Point`, as `cave-draw` does for `SymbolAt`. Run `cargo test -p cave-photo` → passes.

- [ ] **Step 3: The depth doors, test first.** Create `crates/cave-wasm/src/depth.rs`:

```rust
//! A clip's depth for the browser: a depth file is loaded once per clip (kept in this module by the clip's id), then
//! its frames are read for the Depth colour and its picks measured. Thin wrappers; the format and maths are in `cave-depth`.

use std::cell::RefCell;
use std::collections::HashMap;
use wasm_bindgen::prelude::*;

thread_local! {
    static FILES: RefCell<HashMap<String, cave_depth::DepthFile>> = RefCell::new(HashMap::new());
}

/// Loads a clip's depth file under `key` (the photo id), checked against the clip's SHA-256. Gives back
/// `{source, frames, width, height}` or `error: ...`.
#[wasm_bindgen]
pub fn depth_load(key: &str, bytes: &[u8], clip_sha: &str) -> String {
    match cave_depth::read(bytes, Some(clip_sha)) {
        Ok(f) => {
            let out = serde_json::json!({ "source": f.header.source, "frames": f.len(), "width": f.header.width, "height": f.header.height }).to_string();
            FILES.with(|m| m.borrow_mut().insert(key.to_string(), f));
            out
        }
        Err(e) => format!("error: {e}"),
    }
}

/// The millimetres (row by row, 0 for no reading) of the frame nearest `t` seconds; empty when there is none.
#[wasm_bindgen]
pub fn depth_frame(key: &str, t: f64) -> Vec<u16> {
    FILES.with(|m| {
        m.borrow()
            .get(key)
            .and_then(|f| f.frame_at(t).and_then(|i| f.frame(i).ok()))
            .unwrap_or_default()
    })
}

/// Measures at `t` seconds: the pick (`ax`, `ay`) and, unless `bx` is not a number, a second pick. JSON `Measure`
/// (see `cave_depth::Measure`) or `null` (no reading there, or no depth loaded).
#[wasm_bindgen]
pub fn depth_measure(key: &str, t: f64, ax: f64, ay: f64, bx: f64, by: f64) -> String {
    FILES.with(|m| {
        let b = (bx.is_finite() && by.is_finite()).then_some((bx, by));
        let out = m.borrow().get(key).and_then(|f| f.measure(t, (ax, ay), b).ok().flatten());
        serde_json::to_string(&out).unwrap_or_else(|_| "null".into())
    })
}

/// Forgets a loaded depth file.
#[wasm_bindgen]
pub fn depth_drop(key: &str) {
    FILES.with(|m| m.borrow_mut().remove(key));
}

#[cfg(test)]
mod tests {
    use super::*;
    use cave_depth::{Header, Lens, Source, VERSION, write};

    #[test]
    fn a_depth_file_is_loaded_once_then_read_and_measured() {
        let sha = "ab".repeat(32);
        let h = Header {
            version: VERSION,
            source: Source::Lidar,
            width: 256,
            height: 192,
            video_width: 960,
            video_height: 720,
            lens: Lens { fx: 200.0, fy: 200.0, cx: 128.0, cy: 96.0 },
            clip_sha: sha.clone(),
            north_aligned: true,
            start_camera: [0.0, 0.0, 0.0],
            cards: Vec::new(),
            card_times: Vec::new(),
            posed: false,
        };
        let bytes = write(&h, &[(0.0, vec![2000u16; 256 * 192])]);
        assert!(depth_load("k", &bytes, &"cd".repeat(32)).starts_with("error"), "another clip's depth is refused");
        let info: serde_json::Value = serde_json::from_str(&depth_load("k", &bytes, &sha)).unwrap();
        assert_eq!((info["source"].as_str(), info["frames"].as_u64()), (Some("lidar"), Some(1)));
        assert_eq!(depth_frame("k", 0.3).len(), 256 * 192);
        let m: serde_json::Value = serde_json::from_str(&depth_measure("k", 0.0, 105.0, 360.0, 855.0, 360.0)).unwrap();
        assert!((m["between"].as_f64().unwrap() - 2.0).abs() < 1e-9);
        assert_eq!(depth_measure("k", 0.0, 480.0, 360.0, f64::NAN, f64::NAN).contains("\"between\":null"), true);
        depth_drop("k");
        assert_eq!(depth_measure("k", 0.0, 480.0, 360.0, f64::NAN, f64::NAN), "null");
    }
}
```

Add `cave-depth = { path = "../cave-depth" }` to `crates/cave-wasm/Cargo.toml` and `mod depth;` after `mod geo;` in `lib.rs`. `cargo test -p cave-wasm depth::` → passes.

- [ ] **Step 4: The measure doors.** In `crates/cave-wasm/src/photos.rs` add:

```rust
#[derive(Deserialize)]
struct MeasureWire {
    photo: String,
    at: f64,
    a: [f64; 2],
    #[serde(default)]
    b: Option<[f64; 2]>,
    #[serde(default)]
    label: String,
}

/// Saves a measurement on a clip (JSON `{photo, at, a: [x, y], b: [x, y] | null, label}`, clip pixels), one undoable
/// edit in `scope`. Gives back `{"id"}`, or `error: ...`.
#[wasm_bindgen]
pub fn measure_add(json: &str, scope: &str) -> String {
    let w: MeasureWire = match serde_json::from_str(json) {
        Ok(w) => w,
        Err(e) => return format!("error: {e}"),
    };
    let Some(photo) = parse_id(&w.photo) else {
        return "error: no such photo".into();
    };
    let id = random_ids().next_id();
    let pt = |p: [f64; 2]| cave_geom::Point::new(p[0], p[1]);
    match apply(scope, |doc| cave_photo::add_measure(doc, id, photo, w.at, pt(w.a), w.b.map(pt), &w.label).map_err(|e| e.to_string())) {
        Ok(()) => serde_json::json!({ "id": id.to_string() }).to_string(),
        Err(e) => format!("error: {e}"),
    }
}

/// A clip's saved measurements, JSON `[MeasureInfo]` by time.
#[wasm_bindgen]
pub fn measure_list(photo: &str) -> String {
    DOC.with(|d| {
        let list = d.borrow().as_ref().zip(parse_id(photo)).map(|(doc, p)| cave_photo::measures_of(doc, p)).unwrap_or_default();
        serde_json::to_string(&list).unwrap_or_else(|_| "[]".into())
    })
}

/// Sets a measurement's words, one undoable edit in `scope`.
#[wasm_bindgen]
pub fn measure_set_label(id: &str, label: &str, scope: &str) -> String {
    status(parse_id(id).ok_or_else(|| "no such measurement".to_string()).and_then(|m| apply(scope, |doc| cave_photo::set_measure_label(doc, m, label).map_err(|e| e.to_string()))))
}

/// Takes measurements (JSON list of ids) out of the cave, one undoable edit in `scope`.
#[wasm_bindgen]
pub fn measure_remove(ids_json: &str, scope: &str) -> String {
    status(ids(ids_json).and_then(|list| apply(scope, |doc| cave_photo::remove_measures(doc, &list).map_err(|e| e.to_string()))))
}
```

Add `cave-geom = { path = "../cave-geom" }` to cave-wasm's dependencies if it is not there (it is: check `Cargo.toml`). Add to its tests:

```rust
    #[test]
    fn measurements_are_saved_relabelled_and_undone_in_photos() {
        open_pitfall();
        let [(a, _), _] = two_stations();
        let clip: Value = serde_json::from_str(&photo_add(&json!({"ext": "mov", "sha": sha(), "size": 5, "station": a, "seconds": 24.0}).to_string(), "photos")).unwrap();
        let pid = clip["id"].as_str().unwrap().to_string();
        let r: Value = serde_json::from_str(&measure_add(&json!({"photo": pid, "at": 11.0, "a": [105.0, 360.0], "b": [855.0, 360.0], "label": "chamber"}).to_string(), "photos")).unwrap();
        let mid = r["id"].as_str().unwrap().to_string();
        let list = || serde_json::from_str::<Vec<Value>>(&measure_list(&pid)).unwrap();
        assert_eq!((list()[0]["label"].clone(), list()[0]["at"].clone()), (json!("chamber"), json!(11.0)));
        assert_eq!(measure_set_label(&mid, "hall", "photos"), "ok");
        assert_eq!(list()[0]["label"], "hall");
        assert_eq!(measure_remove(&json!([mid]).to_string(), "photos"), "ok");
        assert!(list().is_empty());
        assert!(crate::undo("photos"));
        assert_eq!(list()[0]["label"], "hall");
        assert!(measure_add(&json!({"photo": pid, "at": 99.0, "a": [1.0, 1.0]}).to_string(), "photos").starts_with("error"));
    }
```

`cargo test -p cave-wasm photos::` → passes.

- [ ] **Step 4b: Placement, points, path, snap and pose direction.** Add `cave-survey = { path = "../cave-survey" }` to cave-wasm's `[dependencies]` (it is already in the wasm32 build). In `crates/cave-wasm/src/depth.rs` add:

```rust
use crate::DOC;
use cave_photo::place::{Placed, place_clip, survey_stations};
use cave_survey::Vec3;

/// Height of a hand-held phone above the station mark when a clip is placed by the compass alone, metres.
const HANDHELD_HEIGHT_M: f64 = 1.5;

/// Places the clip `key` by its depth file's cards against the cave as it is now (derived, never stored), with its
/// station's survey position.
fn placed(key: &str) -> Option<(Placed, Vec3)> {
    let (cards, north) = FILES.with(|m| m.borrow().get(key).map(|f| (f.header.cards.clone(), f.header.north_aligned)))?;
    DOC.with(|d| {
        let slot = d.borrow();
        let doc = slot.as_ref()?;
        let e = doc.entity(key.parse().ok()?)?;
        let (stations, legs) = survey_stations(doc);
        let p = place_clip(&stations, &legs, e.reference(cave_doc::Field::PhotoStation), e.flag(cave_doc::Field::PhotoStationChosen), &cards, north);
        let sid: cave_id::Id = p.place.station.as_deref()?.parse().ok()?;
        let o = stations.iter().find(|s| s.id == sid)?.pos;
        Some((p, o))
    })
}

/// The station a card-placed clip was taken at (id, label): the CURRENT card's. `None` when not placed by cards.
pub(crate) fn placed_station(key: &str) -> Option<(String, String)> {
    let (p, _) = placed(key)?;
    if !p.place.by_cards {
        return None;
    }
    Some((p.place.station?, p.place.label))
}

/// The seed a clip's thinning uses: from its id, so the same clip always keeps the same points.
fn seed_of(key: &str) -> u64 {
    cave_id::Id::from_name(key).as_u128() as u64
}

/// How the clip `key` is placed: JSON `ClipPlace` (see `cave_photo::place`) with `origin` ([x, y, z]: its station's
/// survey position) and `first_card` (seconds into the clip when the first card was accepted, or null). `null` when no
/// depth is loaded for it or its station is not in the survey.
#[wasm_bindgen]
pub fn clip_place(key: &str) -> String {
    let first = FILES.with(|m| m.borrow().get(key).and_then(|f| f.header.card_times.iter().map(|c| c.1).reduce(f64::min)));
    match placed(key) {
        Some((p, o)) => {
            let mut v = serde_json::to_value(&p.place).unwrap_or_default();
            v["origin"] = serde_json::json!([o.x, o.y, o.z]);
            v["first_card"] = serde_json::json!(first);
            v.to_string()
        }
        None => "null".into(),
    }
}

/// The compass placement at the standing station (a north-aligned frame only), as a turn-and-shift on survey axes of the
/// capture frame. `None` without north.
fn compass_rigid(key: &str, origin: Vec3) -> Option<cave_capture::Rigid> {
    let (north, start) = FILES.with(|m| m.borrow().get(key).map(|f| (f.header.north_aligned, f.header.start_camera)))?;
    if !north {
        return None;
    }
    let c = cave_capture::from_compass(origin, start, HANDHELD_HEIGHT_M)?;
    Some(cave_capture::Rigid::of_placement(&c))
}

/// How capture-frame points reach the survey: by the cards when they place the clip (locked), else by the compass in a
/// north-aligned frame (faint, approximate). `None` when neither.
fn mapping(key: &str) -> Option<(cave_capture::Rigid, Vec3, bool)> {
    let (p, origin) = placed(key)?;
    match p.rigid.filter(|_| p.place.by_cards) {
        Some(r) => Some((r, origin, false)),
        None => compass_rigid(key, origin).map(|r| (r, origin, true)),
    }
}

/// The clip's depth points from frames up to `upto` seconds (every `every`-th frame, every `stride`-th depth pixel,
/// thinned to about `keep` of them, seeded by the clip), survey metres relative to its station, each with its distance
/// from the camera: x y z d per point. Empty when they cannot be placed.
#[wasm_bindgen]
pub fn clip_cloud(key: &str, upto: f64, every: usize, stride: usize, keep: f64) -> Vec<f32> {
    let Some((r, o, _)) = mapping(key) else { return Vec::new() };
    let pts = FILES.with(|m| m.borrow().get(key).and_then(|f| f.cloud(upto, every, stride, keep, seed_of(key)).ok())).unwrap_or_default();
    pts.into_iter()
        .flat_map(|(p, d)| {
            let v = r.apply(cave_capture::capture_to_survey(p));
            [(v.x - o.x) as f32, (v.y - o.y) as f32, (v.z - o.z) as f32, d as f32]
        })
        .collect()
}

/// True when the clip's points are only approximate: placed by the compass, not by cards.
#[wasm_bindgen]
pub fn clip_cloud_faint(key: &str) -> bool {
    mapping(key).is_none_or(|m| m.2)
}

/// The change from the compass placement to the card placement, for the 3D view's snap when the first card is
/// accepted: JSON `{yaw, shift: [x, y, z]}` acting on points relative to the station (`null` when there is nothing to snap).
#[wasm_bindgen]
pub fn clip_snap(key: &str) -> String {
    let snap = (|| {
        let (p, o) = placed(key)?;
        let cards = p.rigid.filter(|_| p.place.by_cards)?;
        let compass = compass_rigid(key, o)?;
        // delta = cards after compass⁻¹, then made relative to the station: shift' = R·o + s − o
        let d = cards.then_after(&compass.inverse());
        let ro = d.turn(o);
        Some(serde_json::json!({ "yaw": d.yaw, "shift": [ro.x + d.shift.x - o.x, ro.y + d.shift.y - o.y, ro.z + d.shift.z - o.z] }))
    })();
    snap.map_or_else(|| "null".into(), |v| v.to_string())
}

/// The phone's path during the clip up to `upto` seconds, relative to its station: x y z per point (start first).
#[wasm_bindgen]
pub fn clip_path(key: &str, upto: f64) -> Vec<f32> {
    let Some((r, o, _)) = mapping(key) else { return Vec::new() };
    let path = FILES.with(|m| m.borrow().get(key).map(|f| f.path())).unwrap_or_default();
    path.into_iter()
        .filter(|(t, _)| *t <= upto)
        .flat_map(|(_, p)| {
            let v = r.apply(cave_capture::capture_to_survey(p));
            [(v.x - o.x) as f32, (v.y - o.y) as f32, (v.z - o.z) as f32]
        })
        .collect()
}

/// The clip's direction from its tracked pose when placed by cards: JSON `[[t, heading (true), tilt], …]` (no heading
/// beyond 80° of tilt); `[]` when not placed by cards (the compass track stands).
#[wasm_bindgen]
pub fn clip_pose_track(key: &str) -> String {
    let Some((r, _, false)) = mapping(key) else { return "[]".into() };
    let out: Vec<(f64, Option<f64>, f64)> = FILES.with(|m| {
        m.borrow()
            .get(key)
            .map(|f| {
                (0..f.len())
                    .filter_map(|i| {
                        let d = r.turn(cave_capture::capture_to_survey(f.forward(i)?));
                        let tilt = (d.z / d.norm().max(1e-12)).clamp(-1.0, 1.0).asin().to_degrees();
                        let heading = (tilt.abs() <= 80.0).then(|| cave_capture::bearing_deg(d.x, d.y));
                        Some((f.time_of(i), heading, tilt))
                    })
                    .collect()
            })
            .unwrap_or_default()
    });
    serde_json::to_string(&out).unwrap_or_else(|_| "[]".into())
}
```

`Rigid::then_after`, `inverse`, `of_placement`, `turn` and `apply` are `cave_capture`'s (`chain.rs`). If `then_after`'s order is the other way round (`a.then_after(b)` = a after b), swap its operands; the snap test below fails if the order is wrong.

In `crates/cave-wasm/src/photos.rs`'s `photo_list`, list a card-placed clip at its CURRENT card's station (in place of `.map(|doc| Resolver::new(doc).list())`):

```rust
            .map(|doc| {
                Resolver::new(doc)
                    .list()
                    .into_iter()
                    .map(|mut p| {
                        // a clip placed by its cards is at the CURRENT card's station (derived, unless a person chose one)
                        if let Some((sid, label)) = crate::depth::placed_station(&p.id).filter(|(s, _)| p.station.as_deref() != Some(s)) {
                            p.station = Some(sid);
                            p.station_label = label;
                            p.waiting = false;
                        }
                        p
                    })
                    .collect::<Vec<_>>()
            })
```

Add the test to `depth.rs`:

```rust
    #[test]
    fn a_clip_placed_by_its_cards_lists_at_the_current_cards_station_and_its_points_are_screen_only() {
        assert!(!crate::open_demo(include_str!("../../cave-survey/tests/golden/PitfallCave.json")).starts_with("error"));
        let (a, b, pa, pb) = DOC.with(|d| {
            let slot = d.borrow();
            let doc = slot.as_ref().unwrap();
            let (st, legs) = survey_stations(doc);
            let pos = |i: cave_id::Id| st.iter().find(|s| s.id == i).map(|s| s.pos);
            let &(x, y) = legs.iter().find(|(x, y)| pos(*x).zip(pos(*y)).is_some_and(|(p, q)| q.minus(p).horizontal() > 1.0)).unwrap();
            (x, y, pos(x).unwrap(), pos(y).unwrap())
        });
        let sha = "ab".repeat(32);
        // the clip is stored at b (the session's station); its CURRENT card is on a, FORWARD on b, in a north-aligned frame
        // shifted from the survey (so the compass placement and the card placement differ)
        let r: serde_json::Value = serde_json::from_str(&crate::photos::photo_add(&serde_json::json!({"ext": "mov", "sha": sha, "size": 5, "station": b.to_string(), "seconds": 3.0}).to_string(), "photos")).unwrap();
        let pid = r["id"].as_str().unwrap().to_string();
        let off = Vec3::new(0.4, -0.3, 0.0);
        let cap = |p: Vec3| [p.x + off.x, p.z + off.z, -(p.y + off.y)];
        let card = |id: u32, p: Vec3| cave_capture::CardSeen { id, word: String::new(), point: cap(p), corners: Vec::new(), sightings: 12, spread_m: 0.01 };
        let eye = Vec3::new(pa.x, pa.y, pa.z + 1.5);
        let h = Header {
            version: VERSION, source: Source::Lidar, width: 256, height: 192, video_width: 960, video_height: 720,
            lens: Lens { fx: 200.0, fy: 200.0, cx: 128.0, cy: 96.0 }, clip_sha: sha.clone(), north_aligned: true,
            start_camera: cap(eye), cards: vec![card(2, pa), card(12, pb)], card_times: vec![(2, 1.0), (12, 1.4)], posed: true,
        };
        let c = cap(eye);
        let pose: [f32; 12] = [1.0, 0.0, 0.0, c[0] as f32, 0.0, 1.0, 0.0, c[1] as f32, 0.0, 0.0, 1.0, c[2] as f32];
        let bytes = cave_depth::write_posed(&h, &[(0.5, pose, vec![2000u16; 256 * 192]), (2.0, pose, vec![2000u16; 256 * 192])]);
        let layers = |dxf: &str| dxf.matches("\nLAYER\n").count();
        let sheet = crate::sheets::sheet_new("check", "ANSI B -- 17 x 11", false, 0.0, 0.0, 0.0);
        let before = (crate::sheets::sheet_render(&sheet), layers(&crate::save_dxf(true)));
        assert!(!depth_load(&pid, &bytes, &sha).starts_with("error"));
        let place: serde_json::Value = serde_json::from_str(&clip_place(&pid)).unwrap();
        assert_eq!((place["by_cards"].as_bool(), place["station"].as_str()), (Some(true), Some(a.to_string().as_str())), "the CURRENT card's station");
        assert_eq!(place["first_card"], 1.0);
        let list: Vec<serde_json::Value> = serde_json::from_str(&crate::photos::photo_list()).unwrap();
        assert_eq!(list.iter().find(|p| p["id"] == pid.as_str()).unwrap()["station"], a.to_string());
        assert!(!clip_cloud_faint(&pid), "placed by cards: locked to the survey");
        let early = clip_cloud(&pid, 0.6, 1, 64, 1.0);
        let all = clip_cloud(&pid, 2.5, 1, 64, 1.0);
        assert!(!early.is_empty() && all.len() > early.len(), "the cloud fills in as the clip plays");
        assert!(clip_cloud(&pid, 2.5, 1, 64, 0.1).len() < all.len(), "thinned by default");
        let snap: serde_json::Value = serde_json::from_str(&clip_snap(&pid)).unwrap();
        assert!(snap["yaw"].as_f64().unwrap().abs() < 1e-9, "both north-aligned: the snap is a shift");
        assert!((snap["shift"][0].as_f64().unwrap() + off.x).abs() < 0.05 || (snap["shift"][0].as_f64().unwrap() - off.x).abs() < 0.05, "by about the frame's offset");
        assert_eq!(clip_path(&pid, 2.5).len(), 6, "two posed frames, x y z each");
        assert_eq!(serde_json::from_str::<Vec<serde_json::Value>>(&clip_pose_track(&pid)).unwrap().len(), 2);
        assert_eq!((crate::sheets::sheet_render(&sheet), layers(&crate::save_dxf(true))), before, "depth points are never printed or exported");
    }
```

Run `cargo test -p cave-wasm depth::` → passes.

- [ ] **Step 5: Checks.** `export PATH=/opt/homebrew/opt/rustup/bin:$PATH && cargo fmt -p cave-photo -p cave-wasm --check && cargo clippy -p cave-photo -p cave-wasm --all-targets -- -D warnings && cargo test -p cave-photo && cargo test -p cave-wasm && python3 tools/make_code_index.py` → clean, all pass.

- [ ] **Step 6: Commit.**

```bash
git add crates/cave-photo crates/cave-wasm Cargo.lock docs/CODE-INDEX.md
git commit -m "ClipMeasure rules and doors; depth file doors (load, frame, measure)" -m "Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>"
```

---

### Task 5: Web bindings, browser-free depth rules, the store kind `depth`

**Goal:** The web app can call the depth and measure doors. `lib/depth-view.ts` holds the browser-free pieces:
- the depth path;
- viridis and the colour image (yellow near, purple far);
- the scale in the chosen units;
- the measurement words ("2.1 m away", "width 3.6 m", "± 5 cm", "≈ … (estimated)", "chamber width 3.6 m (0:11)");
- the badges and the remembered Depth switch.

The local store, server and desktop accept the `.depth` file, with its own store kind `depth` for the sync plan.

**Files:**
- Modify: `apps/web/src/lib/engine.ts` (imports; `DepthInfo`, `DepthMeasure`, `MeasureInfo`; methods after `photoViewDirections`), `apps/web/src/lib/readonly.ts`
- Create: `apps/web/src/lib/depth-view.ts`, `apps/web/tests/depthview.check.ts`
- Modify: `apps/web/package.json` (`test:depthview` after `test:cliptrack`; chain)
- Modify: `apps/web/src/lib/local-pages.ts` (`DEPTH_KEY`, `storeKind` gains `'depth'`, `limitOf`, `caveSpace`), `apps/web/tests/localpages.check.ts`
- Modify: `apps/server/src/scans.ts`, `apps/server/tests/scans.test.ts`
- Modify: `apps/desktop/src-tauri/src/files.rs`
- Test: `apps/web/tests/depthview.check.ts`, `apps/web/tests/localpages.check.ts`, `apps/server/tests/scans.test.ts`, `files.rs` tests

**Acceptance Criteria:**
- [ ] `npm run test:depthview` prints `depthview ok`.
- [ ] `depthPathOf('images/<id>.mov') === 'images/<id>.depth'` (also with a retake mark); `isDepthPath` refuses anything else.
- [ ] `depthImage` colours 0.5 m yellow, 8 m and beyond purple, and a hole fully transparent; the colour is a see-through tint (alpha 110 of 255) over the picture.
- [ ] `placeWords` gives the sheet's lines. Placed by cards: `Placed by cards: A4 (CURRENT), A5 (FORWARD), A3 (REAR) · cards agree within 3 cm`, `from the CURRENT card, you were at A6`. Otherwise: `Placed by compass at A6 (standing station): no station card seen.`, plus the dropped cards' lines.
- [ ] `cloudColours` colours points by distance from the camera (viridis, near yellow).
- [ ] The scale reads `0.5 m · 3 m · 8 m+` (metric) and in feet for imperial.
- [ ] `measureWords` gives the labels "2.1 m away", "width 3.6 m" and "Width: 3.6 m · ± 5 cm". Estimated reads "≈ 3.0 m away" and "Distance: ≈ 3 m · ± 0.6 m (estimated)".
- [ ] `measureListLine` reads `chamber width 3.6 m (0:11)`.
- [ ] `depthBadge` reads `Depth · LiDAR` / `Depth · estimated`; the Depth switch is off by default and remembered.
- [ ] `storeKind` gives `'depth'` for a depth key (scan pages never take it); its limit is 40 MB; Settings > Cave counts it with clips; the server and the desktop accept it.
- [ ] `npm run test:readonly` passes.

**Verify:** `cd apps/web && npm run test:depthview && npm run test:localpages && npm run test:readonly && npx svelte-check` → all pass, `0 errors`

**Steps:**

- [ ] **Step 1: Failing check** `apps/web/tests/depthview.check.ts`:

```ts
// Depth in clips without a browser (lib/depth-view.ts): the depth file's path, depth colour, the scale, the words of a
// measurement and the badges. Run: npm run test:depthview
import { DEPTH_FAR, DEPTH_NEAR, depthBadge, depthImage, depthOn, depthPathOf, isDepthPath, measureListLine, measureWords, scaleLabels, setDepthOn, sigmaText, viridis } from '../src/lib/depth-view.ts';

let bad = 0;
const ok = (c: boolean, m: string) => {
  if (!c) {
    bad++;
    console.log('FAIL', m);
  }
};
const ID = '01J9Z8Q4V6W2X3Y4Z5A6B7C8D9';

ok(depthPathOf(`images/${ID}.mov`) === `images/${ID}.depth` && depthPathOf(`images/${ID}-cdcdcdcd.mp4`) === `images/${ID}-cdcdcdcd.depth`, 'depth sits beside its clip');
ok(isDepthPath(`images/${ID}.depth`) && !isDepthPath(`images/${ID}.track.json`) && !isDepthPath('Trip 1/x.depth'), 'a depth key and nothing else');

// colour: yellow near, purple far
ok(JSON.stringify(viridis(0)) === '[68,1,84]' && JSON.stringify(viridis(1)) === '[253,231,37]', 'the ends of viridis');
const img = depthImage(new Uint16Array([500, 8000, 20000, 0]), 4, 1);
ok(img[0] === 253 && img[1] === 231 && img[2] === 37, 'near (0.5 m) is yellow');
ok(img[4] === 68 && img[5] === 1 && img[6] === 84 && img[8] === 68, 'far (8 m) and beyond are purple');
ok(img[15] === 0 && img[3] === 110, 'a hole is see-through; the rest a see-through tint over the picture');
ok(DEPTH_NEAR === 0.5 && DEPTH_FAR === 8, 'the scale runs 0.5 m to 8 m');
ok(scaleLabels('metric').join(' · ') === '0.5 m · 3 m · 8 m+', `metric scale (got ${scaleLabels('metric').join(' · ')})`);
ok(scaleLabels('imperial').join(' · ') === '1.6 ft · 9.8 ft · 26.2 ft+', `imperial scale (got ${scaleLabels('imperial').join(' · ')})`);

// words
ok(sigmaText(0.05, 'metric') === '5 cm' && sigmaText(0.6, 'metric') === '0.6 m' && sigmaText(0.05, 'imperial') === '2 in', 'uncertainty in words');
const lid = { source: 'lidar' as const, frame_time: 11, a: 2.1, a_sigma: 0.051, b: 2.4, b_sigma: 0.054, between: 3.6, between_sigma: 0.05 };
const w = measureWords(lid, 'metric');
ok(w.aLabel === '2.1 m away' && w.bLabel === '2.4 m away' && w.mid === 'width 3.6 m' && w.line === 'Width: 3.6 m · ± 5 cm', `LiDAR words (got ${JSON.stringify(w)})`);
const est = measureWords({ source: 'estimated', frame_time: 4, a: 3.0, a_sigma: 0.6, b: null, b_sigma: null, between: null, between_sigma: null }, 'metric');
ok(est.aLabel === '≈ 3 m away' && est.line === 'Distance: ≈ 3 m · ± 0.6 m (estimated)' && est.mid === '', `estimated words (got ${JSON.stringify(est)})`);
ok(measureListLine('chamber', lid, 11, 'metric') === 'chamber width 3.6 m (0:11)', 'the panel’s line');
ok(measureListLine('', { ...lid, b: null, between: null, between_sigma: null }, 4.2, 'metric') === '2.1 m away (0:04)', 'a distance from the camera, unnamed');
ok(measureListLine('chamber', null, 11, 'metric') === 'chamber (no depth here) (0:11)', 'a pick with no reading says so');

// badges and the switch
ok(depthBadge('lidar') === 'Depth · LiDAR' && depthBadge('estimated') === 'Depth · estimated', 'the badges');
const mem = new Map<string, string>();
const st = { getItem: (k: string) => mem.get(k) ?? null, setItem: (k: string, v: string) => void mem.set(k, v) };
ok(depthOn(st) === false && depthOn(null) === false, 'Depth colour is off by default');
setDepthOn(st, true);
ok(depthOn(st) === true, 'the last choice is kept');

// how a clip is placed, in words
import { cloudColours, placeWords, type ClipPlace } from '../src/lib/depth-view.ts';
const byCards: ClipPlace = {
  by_cards: true, station: 'S4', label: 'A4', residual_m: 0.028, dropped: [], why: '',
  used: [{ word: 'CURRENT', station: 'S4', label: 'A4', off_m: 0.01 }, { word: 'FORWARD', station: 'S5', label: 'A5', off_m: 0.028 }, { word: 'REAR', station: 'S3', label: 'A3', off_m: 0.02 }],
};
const pw = placeWords(byCards, 'A4');
ok(pw.head === 'Placed by cards: A4 (CURRENT), A5 (FORWARD), A3 (REAR) · cards agree within 3 cm' && pw.sub === 'Direction and depth points follow the survey.', `placed by cards (got ${pw.head})`);
ok(pw.stationNote === 'from the CURRENT card' && placeWords(byCards, 'A6').stationNote === 'from the CURRENT card, you were at A6', 'the CURRENT card’s station wins, and says so');
const comp = placeWords({ by_cards: false, station: 'S6', label: 'A6', residual_m: 0, used: [], why: 'no station card seen', dropped: ['FORWARD card is 0.6 m from where A5 should be, so it was not used'] }, 'A6');
ok(comp.head === 'Placed by compass at A6 (standing station): no station card seen.' && comp.sub === 'Direction is approximate; depth points are not placed in the survey.' && comp.extra.length === 1, `placed by compass (got ${comp.head})`);
const cc = cloudColours(new Float32Array([0, 0, 0, 0.5, 1, 1, 1, 8]));
ok(cc.length === 6 && Math.abs(cc[0] - 253 / 255) < 1e-6 && Math.abs(cc[3] - 68 / 255) < 1e-6, 'points coloured by distance from the camera: near yellow, far purple');

if (bad) process.exit(1);
console.log('depthview ok');
```

Add `"test:depthview": "node --experimental-strip-types tests/depthview.check.ts",` after `"test:cliptrack"` and ` && npm run test:depthview` to the `test` chain. `npm run test:depthview` → `ERR_MODULE_NOT_FOUND`.

- [ ] **Step 2: Write** `apps/web/src/lib/depth-view.ts`:

```ts
// Depth in clips without a browser in it (spec Part G): the depth file's path beside its clip, depth colour (viridis:
// yellow near, purple far), the scale in the chosen units, a measurement in words with its uncertainty ("estimated"
// wherever ARCore's guess is shown), the panel's line, the badges and the remembered Depth switch. The file format
// and the maths are in crates/cave-depth.
import { formatLength, type Units } from './units.ts';

/** Where depth colour starts (yellow) and ends (purple), metres. */
export const DEPTH_NEAR = 0.5;
export const DEPTH_FAR = 8;

const DEPTH_PATH = /^images\/[0-7][0-9A-HJKMNP-TV-Z]{25}(-[0-9a-f]{8})?\.depth$/;
/** True for a depth file's package path and store key: `images/<photo id>.depth`. */
export const isDepthPath = (path: string): boolean => DEPTH_PATH.test(path);
/** The depth file beside a clip: the clip's path with `.depth` for its extension. */
export const depthPathOf = (clipPath: string): string => clipPath.replace(/\.[^./]+$/, '.depth');

/** The source of a clip's depth (crates/cave-depth `Source`). */
export type DepthSource = 'lidar' | 'estimated';
/** A measurement (crates/cave-depth `Measure`). */
export interface DepthMeasure {
  source: DepthSource;
  frame_time: number;
  a: number;
  a_sigma: number;
  b: number | null;
  b_sigma: number | null;
  between: number | null;
  between_sigma: number | null;
}

const STOPS: [number, number, number][] = [
  [68, 1, 84], [72, 40, 120], [62, 74, 137], [49, 104, 142], [38, 130, 142], [31, 158, 137], [53, 183, 121], [109, 205, 89], [253, 231, 37],
];
/** Viridis at `k` (0 purple … 1 yellow), as [r, g, b]. */
export function viridis(k: number): [number, number, number] {
  const x = Math.max(0, Math.min(1, k)) * (STOPS.length - 1);
  const i = Math.min(STOPS.length - 2, Math.floor(x));
  const f = x - i;
  return [0, 1, 2].map((c) => Math.round(STOPS[i][c] + (STOPS[i + 1][c] - STOPS[i][c]) * f)) as [number, number, number];
}

/** A depth frame (millimetres, 0 = none) as RGBA: near yellow, far purple, holes see-through; `alpha` for the rest. The
 *  default is a see-through tint (about 43 %): the picture shows through it, as Nathan chose. */
export function depthImage(mm: Uint16Array, w: number, h: number, alpha = 110): Uint8ClampedArray {
  const out = new Uint8ClampedArray(w * h * 4);
  for (let i = 0; i < w * h; i++) {
    const d = mm[i];
    if (!d) continue;
    const m = d / 1000;
    const [r, g, b] = viridis(1 - (Math.min(DEPTH_FAR, Math.max(DEPTH_NEAR, m)) - DEPTH_NEAR) / (DEPTH_FAR - DEPTH_NEAR));
    out.set([r, g, b, alpha], i * 4);
  }
  return out;
}

/** The scale's labels: near, middle (3 m) and far, in the chosen units. */
export function scaleLabels(units: Units): string[] {
  const one = (m: number) => formatLength(m, units, units === 'imperial' || m < 1 ? 1 : 0);
  return [one(DEPTH_NEAR), one(3), `${one(DEPTH_FAR)}+`];
}

/** An uncertainty in words: centimetres or inches when small. */
export function sigmaText(s: number, units: Units): string {
  if (units === 'imperial') return s < 0.3048 ? `${Math.round(s / 0.0254)} in` : formatLength(s, units, 1);
  return s < 1 ? (s < 0.1 ? `${Math.round(s * 100)} cm` : formatLength(s, units, 1)) : formatLength(s, units, 1);
}

const len = (m: number, units: Units) => formatLength(m, units, 1);

/** A measurement's words: the labels at the picks, the one between them, and the line under the clip. */
export function measureWords(m: DepthMeasure, units: Units): { aLabel: string; bLabel: string; mid: string; line: string } {
  const est = m.source === 'estimated';
  const about = est ? '≈ ' : '';
  const tail = est ? ' (estimated)' : '';
  const aLabel = `${about}${len(m.a, units)} away`;
  const bLabel = m.b === null ? '' : `${about}${len(m.b, units)} away`;
  if (m.between === null) return { aLabel, bLabel, mid: '', line: `Distance: ${about}${len(m.a, units)} · ± ${sigmaText(m.a_sigma, units)}${tail}` };
  return { aLabel, bLabel, mid: `${about}width ${len(m.between, units)}`, line: `Width: ${about}${len(m.between, units)} · ± ${sigmaText(m.between_sigma ?? 0, units)}${tail}` };
}

const clock = (s: number) => {
  const r = Math.round(s);
  return `${Math.floor(r / 60)}:${String(r % 60).padStart(2, '0')}`;
};
/** The Photos panel's line for a saved measurement: `chamber width 3.6 m (0:11)` (the value worked out again from the depth). */
export function measureListLine(label: string, m: DepthMeasure | null, at: number, units: Units): string {
  const value = m === null ? '(no depth here)' : m.between !== null ? measureWords(m, units).mid : measureWords(m, units).aLabel;
  return `${[label.trim(), value].filter(Boolean).join(' ')} (${clock(at)})`;
}

/** How a clip is placed (crates/cave-photo `place::ClipPlace`, with `origin` and `first_card` from the door). */
export interface ClipPlace {
  by_cards: boolean;
  station: string | null;
  label: string;
  used: { word: string; station: string; label: string; off_m: number }[];
  residual_m: number;
  dropped: string[];
  why: string;
  origin?: [number, number, number];
  first_card?: number | null;
}

/** The sheet's lines about placement: by cards (with how well they agree), or by the compass and why. */
export function placeWords(p: ClipPlace, standingLabel: string): { head: string; sub: string; stationNote: string; extra: string[] } {
  if (p.by_cards) {
    const cm = Math.max(1, Math.round(p.residual_m * 100));
    return {
      head: `Placed by cards: ${p.used.map((u) => `${u.label} (${u.word})`).join(', ')} · cards agree within ${cm} cm`,
      sub: 'Direction and depth points follow the survey.',
      stationNote: p.label && standingLabel && p.label !== standingLabel ? `from the CURRENT card, you were at ${standingLabel}` : 'from the CURRENT card',
      extra: p.dropped,
    };
  }
  return {
    head: `Placed by compass at ${p.label || standingLabel} (standing station): ${p.why}.`,
    sub: 'Direction is approximate; depth points are not placed in the survey.',
    stationNote: '',
    extra: p.dropped,
  };
}

/** Colours for a clip's points (x y z d per point, as `clip_cloud` gives them) by distance from the camera: rgb 0–1 per point. */
export function cloudColours(xyzd: Float32Array): Float32Array {
  const n = Math.floor(xyzd.length / 4);
  const out = new Float32Array(n * 3);
  for (let i = 0; i < n; i++) {
    const d = xyzd[i * 4 + 3];
    const [r, g, b] = viridis(1 - (Math.min(DEPTH_FAR, Math.max(DEPTH_NEAR, d)) - DEPTH_NEAR) / (DEPTH_FAR - DEPTH_NEAR));
    out.set([r / 255, g / 255, b / 255], i * 3);
  }
  return out;
}

/** The badge a clip with depth carries. */
export const depthBadge = (source: DepthSource): string => (source === 'lidar' ? 'Depth · LiDAR' : 'Depth · estimated');

/** The part of `localStorage` used here (passed in, so this runs in node). */
interface SwitchStorage {
  getItem(key: string): string | null;
  setItem(key: string, value: string): void;
}
const DEPTH_KEY = 'cavecad.clipDepth';
/** Whether depth colour is shown on this device (off unless the person turned it on). */
export function depthOn(storage: SwitchStorage | null): boolean {
  try {
    return storage?.getItem(DEPTH_KEY) === '1';
  } catch {
    return false;
  }
}
/** Remembers the person's choice for depth colour on this device. */
export function setDepthOn(storage: SwitchStorage | null, on: boolean): void {
  try {
    storage?.setItem(DEPTH_KEY, on ? '1' : '0');
  } catch {
    /* not remembered */
  }
}
```

Check the expected strings: `formatLength(3.0, 'metric', 1)` is `3 m` (`+toFixed` drops `.0`), so the estimated words read `≈ 3 m`. Imperial: 0.5 m = 1.6 ft, 3 m = 9.8 ft, 8 m = 26.2 ft. Run `npm run test:depthview` → `depthview ok`.

- [ ] **Step 3: Store kind `depth`.** In `apps/web/src/lib/local-pages.ts`:
  - Add `const DEPTH_KEY = /^images\/[0-7][0-9A-HJKMNP-TV-Z]{25}(-[0-9a-f]{8})?\.depth$/;`.
  - Make `storeKind` return `'photo' | 'lidar' | 'track' | 'depth' | 'scan'`, with `if (DEPTH_KEY.test(key)) return 'depth';` before the LiDAR test. Add "`images/<photo id>.depth` a clip's depth" to its comment.
  - Make `limitOf` give `MAX_DEPTH_BYTES` (`export const MAX_DEPTH_BYTES = 40 * 1024 * 1024;`) for a depth key.
  - In `caveSpace`, count `kind === 'depth'` with clips.
  - In `apps/web/tests/localpages.check.ts` add:

```ts
ok(storeKind(`images/${PID}.depth`) === 'depth' && scanStoreKey(`images/${PID}.depth`) === `scans/images/${PID}.depth`, 'a clip’s depth has its own kind (the sync carries it); no scan page takes its key');
ok(limitOf(`images/${PID}.depth`) === 40 * MB, 'a depth file up to 40 MB');
ok(caveSpace([{ path: `images/${PID}.depth`, size: 9 * MB }]).clips === 9 * MB, 'depth counts with clips');
```

  (add `limitOf` to its imports).

- [ ] **Step 4: Server and desktop.**
  - In `apps/server/src/scans.ts`, add `depth: 'application/octet-stream'` to `TYPES`. In `scanPath` add `if (s.toLowerCase().endsWith('.depth') && !/^images\/[^/]+\.depth$/.test(s)) fail('bad-type');`.
  - In `maxBytesOf` add `if (typeof path === 'string' && /\.depth$/i.test(path)) return 40 * 1024 * 1024;` first.
  - In the server test add `assert.equal(scanPath('images/01J9Z8Q4V6W2X3Y4Z5A6B7C8D9.depth'), 'images/01J9Z8Q4V6W2X3Y4Z5A6B7C8D9.depth'); assert.throws(() => scanPath('Trip 1/x.depth'), /bad-type/); assert.equal(maxBytesOf('images/01J9Z8Q4V6W2X3Y4Z5A6B7C8D9.depth'), 40 * 1024 * 1024);`.
  - In `apps/desktop/src-tauri/src/files.rs`, extend `photo_file` with `|| name.to_ascii_lowercase().ends_with(".depth")`, and add to the photo test `assert!(write_photo(&images, "01J9Z8Q4V6W2X3Y4Z5A6B7C8D9.depth", b"CCDEPTH1").is_ok(), "a clip's depth");`.

- [ ] **Step 5: Engine bindings.** In `engine.ts`:
  - Add `depth_load, depth_frame, depth_measure, depth_drop, measure_add, measure_list, measure_set_label, measure_remove` to the import list.
  - Add the types:

```ts
/** A loaded depth file (crates/cave-wasm `depth_load`). */
export interface DepthInfo { source: 'lidar' | 'estimated'; frames: number; width: number; height: number }
/** A saved measurement (crates/cave-photo `MeasureInfo`). */
export interface MeasureInfo { id: string; photo: string; at: number; a: [number, number]; b: [number, number] | null; label: string }
```

  - Add the methods after `photoViewDirections`:

```ts
  /** Loads a clip's depth file under the photo's id (checked against the clip's SHA-256). */
  depthLoad: (id: string, bytes: Uint8Array, clipSha: string): DepthInfo | string => {
    const r = depth_load(id, bytes, clipSha);
    return r.startsWith('error') ? r : (JSON.parse(r) as DepthInfo);
  },
  /** The millimetres of the depth frame nearest `t` seconds (empty: none). */
  depthFrame: (id: string, t: number): Uint16Array => depth_frame(id, t),
  /** A measurement at `t` seconds from one or two picks (clip pixels), or null where nothing was read. */
  depthMeasure: (id: string, t: number, a: [number, number], b: [number, number] | null): import('./depth-view').DepthMeasure | null => JSON.parse(depth_measure(id, t, a[0], a[1], b ? b[0] : NaN, b ? b[1] : NaN)),
  /** Forgets a loaded depth file. */
  depthDrop: (id: string): void => depth_drop(id),
  /** Saves a measurement on a clip; its id, or `error: ...`. */
  measureAdd: (m: { photo: string; at: number; a: [number, number]; b: [number, number] | null; label: string }, scope: Scope = 'photos'): { id: string } | string => {
    const r = measure_add(JSON.stringify(m), scope);
    return r.startsWith('error') ? r : (JSON.parse(r) as { id: string });
  },
  /** A clip's saved measurements, by time. */
  measureList: (photo: string): MeasureInfo[] => JSON.parse(measure_list(photo)),
  /** A measurement's words (its Note in the property registry). */
  setMeasureLabel: (id: string, label: string, scope: Scope = 'photos'): string => measure_set_label(id, label, scope),
  /** Takes measurements out of the cave. */
  measureRemove: (ids: string[], scope: Scope = 'photos'): string => measure_remove(JSON.stringify(ids), scope),
```

  - In `readonly.ts`, add `'depthLoad', 'depthFrame', 'depthMeasure', 'depthDrop', 'measureList'` to `READS` (loading a file into the engine changes no cave), and `'measureAdd', 'setMeasureLabel', 'measureRemove'` to `WRITES`.

- [ ] **Step 5b: Placement bindings.** In `engine.ts`:
  - Add `clip_place, clip_cloud, clip_cloud_faint, clip_snap, clip_path, clip_pose_track` to the import list.
  - After `measureRemove` add:

```ts
  /** How a clip is placed (by its cards, or the compass), or null with no depth loaded. */
  clipPlace: (id: string): import('./depth-view').ClipPlace | null => JSON.parse(clip_place(id)),
  /** A clip's depth points up to `upto` seconds, relative to its station, x y z d per point (d: from the camera); `keep` thins (1: in full). */
  clipCloud: (id: string, upto: number, keep: number, every = 2, stride = 4): Float32Array => clip_cloud(id, upto, every, stride, keep),
  /** True when the clip's points are only placed by the compass (faint). */
  clipCloudFaint: (id: string): boolean => clip_cloud_faint(id),
  /** The compass-to-cards change for the 3D snap, or null. */
  clipSnap: (id: string): { yaw: number; shift: [number, number, number] } | null => JSON.parse(clip_snap(id)),
  /** The phone's path up to `upto` seconds, relative to its station, x y z per point. */
  clipPath: (id: string, upto: number): Float32Array => clip_path(id, upto),
  /** The clip's direction from its tracked pose (true heading), when placed by cards. */
  clipPoseTrack: (id: string): [number, number | null, number][] => JSON.parse(clip_pose_track(id)),
```

  - Add the six names to `READS` in `readonly.ts`.

- [ ] **Step 6: Checks.** `cd apps/web && npm run build && npm run test:depthview && npm run test:localpages && npm run test:readonly && npx svelte-check`, then `cd ../server && node --test tests/scans.test.ts`, then `cd ../desktop/src-tauri && cargo test files::` → all pass.

- [ ] **Step 7: Commit.**

```bash
git add apps/web/src/lib/engine.ts apps/web/src/lib/readonly.ts apps/web/src/lib/depth-view.ts apps/web/tests/depthview.check.ts apps/web/package.json apps/web/src/lib/local-pages.ts apps/web/tests/localpages.check.ts apps/server/src/scans.ts apps/server/tests/scans.test.ts apps/desktop/src-tauri/src/files.rs
git commit -m "web: depth bindings, depth colour and measurement words, store kind 'depth'" -m "Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>"
```

---

### Task 6: A clip's depth kept, loaded and labelled

**Goal:** The photos store keeps a clip's depth file beside it when the recorder hands one over. When a clip's cards place it, the store holds the placement, and the direction comes from the tracked pose instead of the compass. The sheet says how the clip was placed. Whenever a clip is shown, it finds the depth file, loads it into the engine and checks it against the clip. A clip with depth is labelled "Depth · LiDAR" or "Depth · estimated" in the sheet, the full view and the panel.

**Files:**
- Modify: `apps/web/src/lib/photos.svelte.ts` (`photos.depth`, `keepDepth`, `addPhotos`/`retakePhoto` take depth bytes, `refreshPhotos` loads depth, `forget` drops)
- Modify: `apps/web/src/components/PhotoSheet.svelte`, `apps/web/src/components/PhotoView.svelte`, `apps/web/src/panels/PhotosPanel.svelte` (badges)
- Test: `npx svelte-check`; by hand in Task 13

**Acceptance Criteria:**
- [ ] `addPhotos(..., raw, depth)` keeps `images/<id>.depth` beside the clip (local store, desktop folder or server) when `depth` bytes are given.
- [ ] `photos.depth[id]` is `{source, frames, width, height}` for a clip whose depth file is found and belongs to it, else null. Another clip's file is not used.
- [ ] The sheet, full view and panel show the badge only for a clip with depth.
- [ ] `photos.place[id]` holds the placement. A card-placed clip's direction track comes from its pose (`clipPoseTrack`), and the photo is listed at the CURRENT card's station.
- [ ] The sheet shows `Placed by cards: … · cards agree within … cm`, "Direction and depth points follow the survey.", and "Station A4 · from the CURRENT card" (or "…, you were at A6"). Placed by the compass, it shows why, plus each dropped card's line.
- [ ] `npx svelte-check` 0 errors.

**Verify:** `cd apps/web && npx svelte-check` → `0 errors`

**Steps:**

- [ ] **Step 1: The store.** In `apps/web/src/lib/photos.svelte.ts`:
  - Import `{ depthPathOf } from './depth-view'` and the `DepthInfo` type from `./engine`.
  - Add to `photos`: `/** Each clip's loaded depth (null: none, or another clip's), by photo id. */ depth: {} as Record<string, DepthInfo | null>,`.
  - In `forget()`, before clearing, add `for (const id of Object.keys(photos.depth)) engine.depthDrop(id); photos.depth = {};`.
  - Add:

```ts
/** Keeps a clip's depth file beside it (the native recorder's, already checked to name this clip). */
async function keepDepth(clipPath: string, bytes: Uint8Array | null | undefined): Promise<void> {
  if (!bytes || !bytes.length) return;
  const blob = new Blob([bytes], { type: 'application/octet-stream' });
  await keepPicture(depthPathOf(clipPath), blob, await sha256Hex(blob));
}
```

  - `addPhotos` gains a last parameter `depth: Uint8Array | null = null`, and after `if (kept.kept && seconds !== null) await keepTrack(r.path, sha, seconds, raw);` add `if (kept.kept && seconds !== null) await keepDepth(r.path, depth);`. `retakePhoto` gains the same parameter and line, and after `delete photos.tracks[id];` adds `delete photos.depth[id]; engine.depthDrop(id);`.
  - In `refreshPhotos`, after loading the track, add:

```ts
    if (p.seconds !== null && !(p.id in photos.depth)) {
      const d = await findPicture({ ...p, path: depthPathOf(p.path) });
      const info = d ? engine.depthLoad(p.id, new Uint8Array(await d.arrayBuffer()), p.sha) : null;
      photos.depth[p.id] = info && typeof info !== 'string' ? info : null;
    }
```

- [ ] **Step 2: The badges.** Import `{ depthBadge } from '../lib/depth-view'` in each file, then add the badge:
  - `PhotoSheet.svelte`: after the clip's `.dur` span, `{#if photos.depth[p.id]}<span class="badge">{depthBadge(photos.depth[p.id]!.source)}</span>{/if}`.
  - `PhotoView.svelte`: in `.text`, after the station line, `{#if photos.depth[p.id]}<span class="dim">{depthBadge(photos.depth[p.id]!.source)}</span><br />{/if}`.
  - `PhotosPanel.svelte`: in `.cap2`, after the meta line, `{#if photos.depth[current.id]}<span class="meta"> · {depthBadge(photos.depth[current.id]!.source)}</span>{/if}`.
  - Add `.badge { align-self: flex-start; font-size: 11px; padding: 1px 6px; border-radius: 8px; background: var(--panel-2); color: var(--muted); }` to the sheet's styles.

- [ ] **Step 2b: Placement in the store and the sheet.** In `photos.svelte.ts`:
  - Import `type ClipPlace` from `./depth-view` and `makeTrack` from `./clip-track` (if not already imported).
  - Add to `photos`: `/** How each clip with depth is placed (by cards or compass), by photo id. */ place: {} as Record<string, ClipPlace | null>,`, and in `forget()` add `photos.place = {};`.
  - In `refreshPhotos`, right after `photos.depth[p.id] = …` add:

```ts
      if (photos.depth[p.id]) {
        const place = engine.clipPlace(p.id);
        photos.place[p.id] = place;
        if (place?.by_cards) {
          // placed by cards: the direction comes from the tracked pose (true heading); stored as a track whose headings
          // are taken back to magnetic with this photo's declination, so every view adds it again the same way
          const pose = engine.clipPoseTrack(p.id).map(([t, h, tilt]) => [t, h === null ? null : h - (p.declination ?? 0), tilt] as [number, number | null, number | null]);
          photos.tracks[p.id] = makeTrack(p.sha, pose);
        }
        changed(); // the list shows the CURRENT card's station
      }
```

  In `PhotoSheet.svelte`, import `{ placeWords }` from `../lib/depth-view`. Under the heading line add:

```svelte
    {#if photos.place[p.id]}
      {@const pw = placeWords(photos.place[p.id]!, survey.standing || p.station_label)}
      <p class="meta"><b>{pw.head}</b><br />{pw.sub}</p>
      {#each pw.extra as line}<p class="meta warn">{line}</p>{/each}
    {/if}
```

  and after the Station select, `{#if photos.place[p.id]?.by_cards}<span class="meta">{placeWords(photos.place[p.id]!, survey.standing || p.station_label).stationNote}</span>{/if}`. Also import `{ survey } from '../lib/survey.svelte'` and add `.warn { color: var(--warn, #a15c00); }`.

- [ ] **Step 3: Checks.** `cd apps/web && npx svelte-check` → `0 errors`.

- [ ] **Step 4: Commit.**

```bash
git add apps/web/src/lib/photos.svelte.ts apps/web/src/components/PhotoSheet.svelte apps/web/src/components/PhotoView.svelte apps/web/src/panels/PhotosPanel.svelte
git commit -m "web: a clip's depth file kept, loaded and checked; Depth · LiDAR / estimated badges" -m "Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>"
```

---

### Task 7: A saved measurement in the property registry

**Goal:** `ClipMeasure` is a registry subject (CLAUDE.md rule for a new kind). Its Note is its label, so a picked measurement can be renamed on the ribbon or the phone's settings strip, alone or with others.

**Files:**
- Modify: `apps/web/src/lib/properties.ts` (`SubjectType` gains `measure`), `apps/web/src/lib/note-prop.ts` (`NoteIO.setMeasureLabel`, `NoteData.measure`)
- Modify: `apps/web/src/lib/property-defs.ts` (`MeasureSubject`, `loadSubjects({measures})`, Note data)
- Modify: `apps/web/src/lib/cave.svelte.ts` (`PickKind` gains `measure`, multi)
- Create: `apps/web/src/components/MeasureTab.svelte`
- Modify: `apps/web/src/lib/inspectors.ts`, `apps/web/src/components/Ribbon.svelte`, `apps/web/src/components/PhoneObjectSettings.svelte`
- Modify: `apps/web/tests/properties.check.ts`
- Test: `apps/web/tests/properties.check.ts`

**Acceptance Criteria:**
- [ ] A measurement reads its label as its Note; a change writes `setMeasureLabel` only for those that differ; a measurement and a photo share exactly the Note.
- [ ] A picked measurement shows a "Measurement" ribbon tab with its Note.
- [ ] `npm run test:properties` prints `properties ok`; `npx svelte-check` 0 errors.

**Verify:** `cd apps/web && npm run test:properties && npx svelte-check` → `properties ok`, `0 errors`

**Steps:**

- [ ] **Step 1: Failing cases.** In `apps/web/tests/properties.check.ts`, add `setMeasureLabel: (id: string, t: string) => (calls.push(\`measure ${id}=${t}\`), 'ok'),` to the stand-in `io`, and before `if (bad)`:

```ts
const measureN = (id: string, label = ''): N => ({ type: 'measure', id, data: { measure: { label } } });
ok(real.read(measureN('m1', 'chamber')) === 'chamber', 'a measurement reads its label as its Note');
calls.length = 0;
writeAll([measureN('m2', 'old'), measureN('m3', 'hall')], real, 'hall');
ok(calls.join('|') === 'measure m2=hall', `a label change goes to each measurement that differs (got ${calls.join('|')})`);
ok(commonProps([measureN('m4'), photoN('p9')], [real]).map((p) => p.id).join() === 'note', 'a measurement and a photo share the Note');
```

`npm run test:properties` → FAIL.

- [ ] **Step 2: Engine-free parts.**
  - In `properties.ts`, `SubjectType` gains `| 'measure'`.
  - In `note-prop.ts`:
    - Add the header line `//  - a saved clip measurement: its label`.
    - In `NoteIO` add `setMeasureLabel(id: string, text: string): string;`.
    - In `NoteData` add `measure?: { label: string };`.
    - In `read` add `if (s.type === 'measure') return d.measure!.label;`.
    - In `write` add `if (s.type === 'measure') return io.setMeasureLabel(s.id, text(v));`, both before the photo lines.

  Run `npm run test:properties` → `properties ok`.

- [ ] **Step 3: The registry.** In `property-defs.ts`:
  - Import `type MeasureInfo` from `./engine`.
  - Add `export type MeasureSubject = Subject<MeasureInfo> & { type: 'measure' };` and add it to `AnySubject`.
  - In `noteProp`'s data add `measure: s.type === 'measure' ? { label: (s.data as MeasureInfo).label } : undefined,`.
  - `loadSubjects`' selection gains `measures?: string[]`. Before `return out;` add:

```ts
  if (sel.measures?.length) {
    const byPhoto = new Map<string, MeasureInfo[]>();
    for (const p of engine.photoList()) if (p.seconds !== null) byPhoto.set(p.id, engine.measureList(p.id));
    for (const id of sel.measures) {
      for (const list of byPhoto.values()) {
        const data = list.find((m) => m.id === id);
        if (data) out.push({ type: 'measure', id, data });
      }
    }
  }
```

- [ ] **Step 4: Picking and the tab.**
  - In `cave.svelte.ts`, `PickKind` gains `| 'measure'`, and `multi` adds `|| k === 'measure'`.
  - Create `apps/web/src/components/MeasureTab.svelte`:

```svelte
<script lang="ts">
  // The contextual tab of picked clip measurements (from the Photos panel's list): their Note (the measurement's
  // words), straight from the property registry. Several picked measurements change together, one undo step in Photos.
  import PicksTab from './PicksTab.svelte';
  import { cave } from '../lib/cave.svelte';
  import { loadSubjects } from '../lib/property-defs';

  let { part }: { part: string; kind?: string } = $props();
  const ids = $derived(cave.picks.filter((p) => p.kind === 'measure').map((p) => p.id));
  const subjects = $derived.by(() => {
    void cave.version;
    return loadSubjects({ stations: [], shots: [], drawn: [], measures: ids });
  });
</script>

{#if part === 'info'}
  <div class="info">{ids.length === 1 ? 'Measurement on a clip' : `${ids.length} measurements`}</div>
{:else}
  <PicksTab part={part} {subjects} />
{/if}

<style>
  .info { display: flex; align-items: center; height: 100%; font-size: 12px; white-space: nowrap; }
</style>
```

  - In `inspectors.ts` import it and add `measure: { title: 'Measurement', groups: [{ name: 'Measurement', part: 'info' }, { name: 'Words', part: 'Note' }], component: MeasureTab },`.
  - In `Ribbon.svelte`'s `loadSubjects` call add `measures: of('measure')`.
  - In `PhoneObjectSettings.svelte` add `const measureIds = $derived(picks.filter((p) => p.kind === 'measure').map((p) => p.id));`, pass `measures: measureIds` to `loadSubjects`, and add `...count(measureIds.length, 'measurement', 'measurements')` to `multiTitle`.

- [ ] **Step 5: Checks.** `cd apps/web && npm run test:properties && npm run test:registry && npx svelte-check` → pass, `0 errors`.

- [ ] **Step 6: Commit.**

```bash
git add apps/web/src/lib/properties.ts apps/web/src/lib/note-prop.ts apps/web/src/lib/property-defs.ts apps/web/src/lib/cave.svelte.ts apps/web/src/components/MeasureTab.svelte apps/web/src/lib/inspectors.ts apps/web/src/components/Ribbon.svelte apps/web/src/components/PhoneObjectSettings.svelte apps/web/tests/properties.check.ts
git commit -m "web: clip measurements in the property registry (their Note is their label)" -m "Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>"
```

---

### Task 8: Depth colour and Measure on playback; Save as note; the panel's list

**Goal:** A clip with depth shows two more switches beside Direction, on the phone's full view and in the desktop Photos panel:
- **Depth**: viridis colour over the clip with a scale in the chosen units. Off by default, remembered per device, and it follows the playing frame.
- **Measure**: on a paused clip, one tap shows "2.1 m away" at the point; a second tap shows the second distance, "width 3.6 m" between them, and the line "Width: 3.6 m · ± 5 cm" (estimated: "≈ …" and "(estimated)"). A third tap starts over.

**Save as note** keeps the measurement as a `ClipMeasure` with the label typed. The panel lists measurements as "chamber width 3.6 m (0:11)", recomputed from the depth file; clicking one seeks there and picks it.

**Files:**
- Create: `apps/web/src/components/ClipDepth.svelte`
- Modify: `apps/web/src/components/PhotoView.svelte`, `apps/web/src/panels/PhotosPanel.svelte`
- Test: `npx svelte-check`; by hand in Task 13

**Acceptance Criteria:**
- [ ] The Depth and Measure switches show only for a clip with depth.
- [ ] Depth colour is a see-through tint over the picture (the picture shows through; `depthImage`'s alpha 110), off by default and remembered. It draws the depth frame nearest the playing time over the video, with the scale `0.5 m · 3 m · 8 m+` (or feet).
- [ ] Measure works only while paused (it pauses the clip when switched on). The labels and line read as in the goal. A tap with no reading says "No depth there".
- [ ] Save as note asks for words, saves a `ClipMeasure` (one undo step in Photos), and the panel's list shows it with the recomputed value and time. Clicking it seeks and picks it (ribbon: its Note).
- [ ] `npx svelte-check` 0 errors.

**Verify:** `cd apps/web && npx svelte-check` → `0 errors`

**Steps:**

- [ ] **Step 1: Write** `apps/web/src/components/ClipDepth.svelte`:

```svelte
<script lang="ts">
  // Depth over a clip with depth (spec Part G): the Depth switch tints the picture by distance (viridis: yellow near,
  // purple far) with a scale in the chosen units, off by default and remembered on this device; the Measure switch
  // takes taps on the paused clip: one for a distance from the camera, two for the distance between the points, each
  // with its uncertainty ("estimated" for ARCore's guess). Save as note keeps the picks as a ClipMeasure; the distance
  // is worked out from the depth file each time. The video is given by the page (full view or Photos panel).
  import { onDestroy } from 'svelte';
  import { cave, changed } from '../lib/cave.svelte';
  import { engine, type DepthInfo } from '../lib/engine';
  import { depthImage, depthOn, measureWords, scaleLabels, setDepthOn, type DepthMeasure } from '../lib/depth-view';

  let { video, photo, info }: { video: HTMLVideoElement | null; photo: string; info: DepthInfo } = $props();
  const storage = (() => {
    try {
      return localStorage;
    } catch {
      return null;
    }
  })();
  let colour = $state(depthOn(storage));
  let measuring = $state(false);
  let picks = $state<[number, number][]>([]);
  let result = $state<DepthMeasure | null>(null);
  let missed = $state(false);
  let saving = $state(false);
  let words = $state('');
  let message = $state('');
  let canvas: HTMLCanvasElement;
  let frame = 0;
  const scratch = typeof document !== 'undefined' ? document.createElement('canvas') : null;

  /** The video's picture area on screen (object-fit: contain) and its pixel size. */
  function box() {
    if (!video) return null;
    const r = video.getBoundingClientRect();
    const vw = video.videoWidth || 1;
    const vh = video.videoHeight || 1;
    const k = Math.min(r.width / vw, r.height / vh);
    return { left: (r.width - vw * k) / 2, top: (r.height - vh * k) / 2, k, vw, vh, w: r.width, h: r.height };
  }

  function draw() {
    if (!canvas || !video) return;
    const b = box();
    if (!b) return;
    canvas.width = Math.round(b.w);
    canvas.height = Math.round(b.h);
    const g = canvas.getContext('2d');
    if (!g) return;
    g.clearRect(0, 0, canvas.width, canvas.height);
    if (colour && scratch) {
      const mm = engine.depthFrame(photo, video.currentTime);
      if (mm.length === info.width * info.height) {
        scratch.width = info.width;
        scratch.height = info.height;
        const sg = scratch.getContext('2d');
        if (sg) {
          sg.putImageData(new ImageData(depthImage(mm, info.width, info.height), info.width, info.height), 0, 0);
          g.imageSmoothingEnabled = true;
          g.drawImage(scratch, b.left, b.top, b.vw * b.k, b.vh * b.k);
        }
      }
    }
    // the picks and their labels
    const at = (p: [number, number]) => [b.left + p[0] * b.k, b.top + p[1] * b.k] as const;
    g.font = '13px system-ui, sans-serif';
    g.lineWidth = 2;
    g.strokeStyle = '#fff';
    g.fillStyle = '#fff';
    const w = result ? measureWords(result, cave.units) : null;
    picks.forEach((p, i) => {
      const [x, y] = at(p);
      g.beginPath();
      g.arc(x, y, 6, 0, Math.PI * 2);
      g.stroke();
      const label = w ? (i === 0 ? w.aLabel : w.bLabel) : '';
      if (label) g.fillText(label, x + 9, y - 9);
    });
    if (picks.length === 2) {
      const [x0, y0] = at(picks[0]);
      const [x1, y1] = at(picks[1]);
      g.setLineDash([6, 4]);
      g.beginPath();
      g.moveTo(x0, y0);
      g.lineTo(x1, y1);
      g.stroke();
      g.setLineDash([]);
      if (w?.mid) g.fillText(w.mid, (x0 + x1) / 2 + 6, (y0 + y1) / 2 - 8);
    }
  }
  function loop() {
    draw();
    if (video && !video.paused && !video.ended) frame = requestAnimationFrame(loop);
  }
  $effect(() => {
    const v = video;
    if (!v) return;
    const play = () => {
      cancelAnimationFrame(frame);
      picks = [];
      result = null;
      loop();
    };
    v.addEventListener('play', play);
    v.addEventListener('seeked', draw);
    v.addEventListener('loadeddata', draw);
    draw();
    return () => {
      v.removeEventListener('play', play);
      v.removeEventListener('seeked', draw);
      v.removeEventListener('loadeddata', draw);
      cancelAnimationFrame(frame);
    };
  });
  $effect(() => {
    void colour;
    void picks.length;
    void result;
    draw();
  });
  onDestroy(() => cancelAnimationFrame(frame));

  function toggleColour() {
    colour = !colour;
    setDepthOn(storage, colour);
  }
  function toggleMeasure() {
    measuring = !measuring;
    picks = [];
    result = null;
    missed = false;
    if (measuring) video?.pause();
  }
  function tap(e: MouseEvent) {
    if (!measuring || !video) return;
    const b = box();
    if (!b) return;
    const r = canvas.getBoundingClientRect();
    const x = (e.clientX - r.left - b.left) / b.k;
    const y = (e.clientY - r.top - b.top) / b.k;
    if (x < 0 || y < 0 || x > b.vw || y > b.vh) return;
    picks = picks.length >= 2 ? [[x, y]] : [...picks, [x, y]];
    result = engine.depthMeasure(photo, video.currentTime, picks[0], picks[1] ?? null);
    missed = result === null;
  }
  function save() {
    if (!video || !picks.length || !result) return;
    const r = engine.measureAdd({ photo, at: video.currentTime, a: picks[0], b: picks[1] ?? null, label: words });
    message = typeof r === 'string' ? r.replace(/^error: /, '') : 'Saved with the clip.';
    saving = false;
    words = '';
    changed();
  }
</script>

<!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions: taps on the picture are picks; the switches are buttons -->
<canvas class="dp" class:live={measuring} bind:this={canvas} onclick={tap}></canvas>
{#if colour}
  <div class="scale" aria-label="Depth scale">{#each scaleLabels(cave.units) as l}<span>{l}</span>{/each}</div>
{/if}
<div class="sw">
  <button class:on={colour} aria-pressed={colour} onclick={toggleColour}>Depth</button>
  <button class:on={measuring} aria-pressed={measuring} onclick={toggleMeasure}>Measure</button>
</div>
{#if measuring}
  <div class="line" role="status">
    {#if missed}No depth there. Tap somewhere else.
    {:else if result}{measureWords(result, cave.units).line} · <button class="link" onclick={() => (saving = true)}>Save as note</button>
    {:else}Tap a point on the paused clip.{/if}
    {#if saving}
      <span class="save"><input bind:value={words} placeholder="What is it? (chamber, pool…)" /><button onclick={save}>Save</button><button onclick={() => (saving = false)}>Cancel</button></span>
    {/if}
    {#if message}<span class="msg">{message}</span>{/if}
  </div>
{/if}

<style>
  .dp { position: absolute; inset: 0; width: 100%; height: 100%; pointer-events: none; }
  .dp.live { pointer-events: auto; cursor: crosshair; }
  .scale { position: absolute; right: 6px; top: 50%; transform: translateY(-50%); display: flex; flex-direction: column; justify-content: space-between; height: 40%; padding: 4px 4px 4px 14px; font-size: 11px; color: #fff; background: linear-gradient(#fde725, #35b779, #31688e, #440154) left / 8px 100% no-repeat; text-shadow: 0 1px 2px #000; }
  .sw { position: absolute; right: 100px; bottom: 44px; z-index: 2; display: flex; gap: 6px; }
  .sw button { min-height: 32px; padding: 0 10px; border-radius: 16px; border: 1px solid rgba(255, 255, 255, 0.6); background: rgba(0, 0, 0, 0.45); color: #fff; font: inherit; font-size: 12px; cursor: pointer; }
  .sw button.on { background: #2563eb; border-color: #2563eb; }
  .line { position: absolute; left: 8px; right: 8px; bottom: 82px; z-index: 2; padding: 6px 10px; border-radius: 8px; background: rgba(0, 0, 0, 0.6); color: #fff; font-size: 13px; }
  .link { border: 0; background: none; color: #9ec5ff; font: inherit; cursor: pointer; padding: 0; text-decoration: underline; }
  .save { display: flex; gap: 6px; margin-top: 6px; }
  .save input { flex: 1; min-height: 32px; font: inherit; }
  .msg { margin-left: 8px; color: #b8f5c8; }
</style>
```

- [ ] **Step 2: In the full view.** In `PhotoView.svelte` import `ClipDepth from './ClipDepth.svelte'`, and inside `.vwrap`, after the `ClipOverlay` line, add:

```svelte
          {#if photos.depth[p.id]}<ClipDepth video={videoEl} photo={p.id} info={photos.depth[p.id]!} />{/if}
```

- [ ] **Step 3: In the desktop panel, with the list.** In `PhotosPanel.svelte`:
  - Import `ClipDepth`, `{ measureListLine } from '../lib/depth-view'` and `setPick` (already imported).
  - Inside the large clip's `.vwrap`, after `ClipOverlay`, add `{#if photos.depth[current.id]}<ClipDepth video={bigVideo} photo={current.id} info={photos.depth[current.id]!} />{/if}`.
  - Under the range line add:

```svelte
          {#if photos.depth[current.id]}
            {@const measures = (void cave.version, engine.measureList(current.id))}
            {#if measures.length}
              <div class="meas">
                <span class="meta">Measurements saved:</span>
                {#each measures as m (m.id)}
                  <button class="mline" onclick={() => { if (bigVideo) bigVideo.currentTime = m.at; setPick('measure', m.id); }}>
                    {measureListLine(m.label, engine.depthMeasure(current.id, m.at, m.a, m.b), m.at, cave.units)}
                  </button>
                {/each}
              </div>
            {/if}
          {/if}
```

  - Add the styles `.meas { display: flex; flex-direction: column; gap: 2px; } .mline { text-align: left; border: 0; background: none; padding: 2px 0; font: inherit; font-size: 12px; color: var(--text); cursor: pointer; } .mline:hover { text-decoration: underline; }`.
  - Removing a measurement uses the ribbon's own Delete of picked objects. If the ribbon has no Delete for picks, add a **Remove** button beside the list for the picked measurements: `engine.measureRemove(cave.picks.filter((p) => p.kind === 'measure').map((p) => p.id)); changed();`.

- [ ] **Step 4: Checks.** `cd apps/web && npx svelte-check` → `0 errors`. In the dev server, use a clip with a synthetic depth file (`cargo test -p cave-depth` can write one: add a `#[test] #[ignore] fn write_sample()` that writes `target/sample.depth` for a known clip SHA, or use a real one from Task 10). Check the switches, the scale, two taps, Save as note, the list line, and Undo in Photos.

- [ ] **Step 5: Commit.**

```bash
git add apps/web/src/components/ClipDepth.svelte apps/web/src/components/PhotoView.svelte apps/web/src/panels/PhotosPanel.svelte
git commit -m "web: Depth colour and Measure on playback, Save as note, the panel's measurement list" -m "Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>"
```

---

### Task 9: Station cards in a Swift package both apps share

**Goal:** Capture's AprilTag card detector and card tracking (`CardDetector.swift`, `CardTracking.swift` and the vendored AprilTag C library) move into a Swift package, `apps/station-cards`, which CaveCAD Capture and CaveCAD's iOS clip plugin both use. Capture builds and its own tests still pass. The package adds `CardSteady` (a card is accepted after about 0.5 s of good sightings), with tests.

**Files:**
- Create: `apps/station-cards/Package.swift`, `apps/station-cards/Sources/CAprilTag/include/CAprilTag.h`, `apps/station-cards/Tests/StationCardsTests/CardSteadyTests.swift`
- Move: `apps/capture-ios/Vendor/apriltag/*` → `apps/station-cards/Sources/CAprilTag/`; `apps/capture-ios/Sources/CardDetector.swift`, `CardTracking.swift` → `apps/station-cards/Sources/StationCards/`
- Modify: the moved Swift files (`import CAprilTag`; `public` API; `CardSteady`)
- Modify: `apps/capture-ios/project.yml` (the package; no apriltag sources, bridging header or header path)
- Delete: `apps/capture-ios/Sources/CaveCADCapture-Bridging-Header.h`
- Modify: Capture's users of the card types (`import StationCards`): `Sources/CaptureView.swift`, `CardModel.swift`, `CardSheet.swift`, `Core.swift`, `ShotRecorder.swift`, `ShotView.swift`; tests `CardModelTests.swift`, `CardTrackingTests.swift`, `ShotRecorderTests.swift` (`@testable import StationCards`)
- Modify: `apps/desktop/src-tauri/plugins/tauri-plugin-clip-camera/ios/Package.swift` (depends on the package)
- Test: `apps/station-cards/Tests`, Capture's test suite

**Acceptance Criteria:**
- [ ] `cd apps/station-cards && swift test` passes, including `CardSteadyTests`: three or more good sightings spanning at least `CardSteady.seconds` (0.5) are accepted, and fewer or a shorter span are not.
- [ ] Capture builds from the package. `xcodebuild test` of Capture passes as before, with `CardTrackingTests` unchanged apart from its import.
- [ ] The vendored AprilTag keeps its BSD-2 licence and `VENDORED.txt` (commit `b7c0ebe…`), unmodified.
- [ ] The clip plugin's iOS package resolves `StationCards`.

**Verify:** `cd apps/station-cards && swift test && cd ../capture-ios && ./rust/build-xcframework.sh && xcodegen generate && xcodebuild test -scheme CaveCADCapture -destination 'platform=iOS Simulator,name=iPhone 18 Pro' CODE_SIGNING_ALLOWED=NO` → all tests pass

**Steps:**

- [ ] **Step 1: The steadiness test first.** Create `apps/station-cards/Tests/StationCardsTests/CardSteadyTests.swift`:

```swift
import XCTest
@testable import StationCards

/// A card is accepted once seen well for about half a second (Nathan, 2026-12-11): yellow "steadying" before, a tick after.
final class CardSteadyTests: XCTestCase {
    func testHalfASecondOfGoodSightingsAcceptsACard() {
        XCTAssertEqual(CardSteady.seconds, 0.5)
        XCTAssertFalse(CardSteady.accepted(times: [0.0, 0.2, 0.4]), "under half a second: still steadying")
        XCTAssertTrue(CardSteady.accepted(times: [0.0, 0.3, 0.55]))
        XCTAssertFalse(CardSteady.accepted(times: [0.0, 0.6]), "two sightings are not enough")
        XCTAssertTrue(CardSteady.accepted(times: [1.2, 0.4, 0.9, 0.7]), "in any order")
    }
}
```

- [ ] **Step 2: The package.** Move the files with git so history follows:

```bash
mkdir -p apps/station-cards/Sources/CAprilTag/include apps/station-cards/Sources/StationCards
git mv apps/capture-ios/Vendor/apriltag/* apps/station-cards/Sources/CAprilTag/
git mv apps/capture-ios/Sources/CardDetector.swift apps/capture-ios/Sources/CardTracking.swift apps/station-cards/Sources/StationCards/
git rm apps/capture-ios/Sources/CaveCADCapture-Bridging-Header.h
```

Create `apps/station-cards/Package.swift`:

```swift
// swift-tools-version:5.9
// Capture's station cards (AprilTag tag16h5 CURRENT, FORWARD, REAR): the detector and the per-card tracking, shared by
// CaveCAD Capture and CaveCAD's own clip recorder (tauri-plugin-clip-camera), so both apps find and place cards alike.
import PackageDescription

let package = Package(
    name: "StationCards",
    platforms: [.iOS(.v15), .macOS(.v13)],
    products: [.library(name: "StationCards", targets: ["StationCards"])],
    targets: [
        // AprilTag (BSD-2), vendored unmodified: core detector + tag16h5 only (see VENDORED.txt)
        .target(
            name: "CAprilTag",
            path: "Sources/CAprilTag",
            exclude: ["LICENSE.md", "VENDORED.txt"],
            cSettings: [.headerSearchPath(".")]
        ),
        .target(name: "StationCards", dependencies: ["CAprilTag"], path: "Sources/StationCards"),
        .testTarget(name: "StationCardsTests", dependencies: ["StationCards"], path: "Tests/StationCardsTests"),
    ]
)
```

Create `apps/station-cards/Sources/CAprilTag/include/CAprilTag.h` (what the bridging header held):

```c
// The AprilTag detector (BSD-2), tag16h5 only: the station cards.
#include "../apriltag.h"
#include "../tag16h5.h"
#include "../common/image_u8.h"
```

At the top of `CardDetector.swift` add `import CAprilTag`.

- [ ] **Step 3: `CardSteady` and the public API.** Append to `CardTracking.swift`:

```swift
/// When a card counts as found while a clip records (Nathan, 2026-12-11): after about half a second of good sightings.
/// Before that the recording screen outlines it in yellow ("steadying"), after it in green with a tick.
public enum CardSteady {
    /// Seconds of good sightings, first to last, that accept a card.
    public static let seconds = 0.5

    /// True once three or more good sightings (`times`, seconds, any order) span at least `seconds`.
    public static func accepted(times: [Double]) -> Bool {
        guard times.count >= 3, let lo = times.min(), let hi = times.max() else { return false }
        return hi - lo >= seconds
    }
}
```

Mark `public` every type the apps use, with their initialisers and the members they call:
- `GreyImage`, `CardFrame`, `CardResult`, `DepthGrid`, `CardDetector`, `StationCard`, `RawDetection`, `RangeSource`, `CardSighting`, `CardMath`, `MeshSnapshot`, `CardEstimate`, `CardTrack`, `CardSeenRecord`, `CardTracker`;
- `medianOf`, `medianPoint`, `weightedMedian`, `weightedMedianPoint`.

`CardFrame` needs an explicit `public init(luma:depth:intrinsics:camera:)` (a memberwise init is internal). `cd apps/station-cards && swift build` must succeed, and `swift test` must pass (Step 1's test).

- [ ] **Step 4: Capture uses the package.** In `apps/capture-ios/project.yml`:
  - Add at the top level:

```yaml
packages:
  StationCards:
    path: ../station-cards
```

  - In the `CaveCADCapture` target's `sources`, remove the `path: Vendor/apriltag` entry (and its comment).
  - Add `- package: StationCards` to its `dependencies`.
  - Remove the `SWIFT_OBJC_BRIDGING_HEADER` and `HEADER_SEARCH_PATHS` settings.

Add `import StationCards` to each Capture source file that uses the card types: `CaptureView.swift`, `CardModel.swift`, `CardSheet.swift`, `Core.swift`, `ShotRecorder.swift`, `ShotView.swift`. Check with `grep -ln "CardTracker\|CardDetector\|StationCard\|CardSighting\|DepthGrid\|GreyImage\|CardFrame\|CardSeenRecord\|CardMath\|medianOf\|weightedMedian" apps/capture-ios/Sources`. Add `@testable import StationCards` under `@testable import CaveCAD_Capture` in `CardModelTests.swift`, `CardTrackingTests.swift` and `ShotRecorderTests.swift`.

- [ ] **Step 5: The plugin depends on it.** In `apps/desktop/src-tauri/plugins/tauri-plugin-clip-camera/ios/Package.swift` add `.package(name: "StationCards", path: "../../../../../station-cards")` to `dependencies`, and `.product(name: "StationCards", package: "StationCards")` to the target's dependencies.

- [ ] **Step 6: Checks.** Run the Verify command, then `cd apps/desktop && npx tauri ios build --debug` → builds.

- [ ] **Step 7: Commit.**

```bash
git add apps/station-cards apps/capture-ios apps/desktop/src-tauri/plugins/tauri-plugin-clip-camera/ios/Package.swift
git commit -m "Station cards in a shared Swift package (Capture and CaveCAD); CardSteady: accepted after 0.5 s" -m "Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>"
```

---

### Task 10: iOS: the ARKit depth clip recorder, with cards

**Goal:** On a LiDAR iPhone or iPad, Photo > Video records with CaveCAD's own ARKit recorder:
- an `ARSession` with scene depth and a north-aligned frame (`.gravityAndHeading`);
- the camera picture written as a 960×720 H.264 clip with ARKit's AAC sound, stopping at 30 s;
- depth about 10 frames a second, each with the camera's pose;
- Capture's cards found with the shared `StationCards` detector, outlined on screen with their station, yellow while steadying and green with a tick once accepted (`CardSteady`), with a line naming the card still missing ("REAR: turn toward A3");
- CoreMotion samples for the direction track.

The depth file has `source: "lidar"`, the lens, the clip's SHA-256, `north_aligned: true`, the start camera, the cards (`CardSeen` form) and when each was accepted. Other iPhones keep the picker. The web takes the depth file and keeps it beside the clip.

**Files:**
- Create: `apps/desktop/src-tauri/plugins/tauri-plugin-clip-camera/ios/Sources/DepthRecorder.swift`
- Modify: `apps/desktop/src-tauri/plugins/tauri-plugin-clip-camera/ios/Sources/ClipCameraPlugin.swift` (`record` with the station labels)
- Modify: `apps/desktop/src-tauri/plugins/tauri-plugin-clip-camera/src/lib.rs` (`Recorded.depth_path`, `record(labels)`; test)
- Modify: `apps/desktop/src-tauri/src/clips.rs` (`record_clip` passes the labels)
- Modify: `crates/cave-wasm/src/photos.rs` (`station_neighbours`), `apps/web/src/lib/engine.ts`, `apps/web/src/lib/readonly.ts`
- Modify: `apps/web/src/lib/desktop.ts`, `apps/web/src/components/CameraButton.svelte`
- Test: plugin `cargo test`, `cargo test -p cave-wasm photos::`; by hand in Task 13

**Acceptance Criteria:**
- [ ] On a LiDAR device, the recorder shows the camera, a `0:12 / 0:30` timer and Record/Stop, stopping by itself at 30 s.
- [ ] Each card found is outlined with "CURRENT · A4": yellow while steadying, green with ✓ once accepted after about 0.5 s of good sightings. A line names the cards still missing with the station to turn toward ("REAR: turn toward A3").
- [ ] It returns a 960×720 `.mp4` with sound, `seconds`, motion `samples`, `ended`, `hfov` and `depth_path`.
- [ ] The depth file reads in `cave-depth` with `source: "lidar"`, poses on every frame, `north_aligned: true`, the cards and `card_times`, and the clip's SHA-256.
- [ ] `station_neighbours(label)` gives the FORWARD and REAR stations' labels (the first leg leaving and arriving), for the outlines and hints.
- [ ] Without LiDAR the picker is unchanged and no depth is written. Plugin and app tests pass; the iOS build compiles.

**Verify:** `export PATH=/opt/homebrew/opt/rustup/bin:$PATH && cargo test -p cave-wasm photos:: && cd apps/desktop/src-tauri/plugins/tauri-plugin-clip-camera && cargo test` → all pass

**Steps:**

- [ ] **Step 1: The neighbours door (test first).** Add to `crates/cave-wasm/src/photos.rs` tests:

```rust
    #[test]
    fn a_stations_neighbours_name_the_forward_and_rear_cards() {
        open_pitfall();
        let [(_, label), _] = two_stations();
        let n: Value = serde_json::from_str(&station_neighbours(&label)).unwrap();
        assert!(n["forward"].is_string() && n["rear"].is_string(), "{n}");
        assert_eq!(station_neighbours("no such station"), r#"{"forward":"","rear":""}"#);
    }
```

and the door:

```rust
/// The stations next to the one labelled `label` along the survey, for the recorder's card outlines and hints: JSON
/// `{forward, rear}` labels (the first leg leaving it, the first leg arriving; '' when none).
#[wasm_bindgen]
pub fn station_neighbours(label: &str) -> String {
    DOC.with(|d| {
        let slot = d.borrow();
        let found = slot.as_ref().and_then(|doc| {
            let s = Resolver::new(doc).by_label(label)?;
            let (stations, legs) = cave_photo::place::survey_stations(doc);
            let name = |id: Id| stations.iter().find(|x| x.id == id).map(|x| x.label.clone()).unwrap_or_default();
            let forward = legs.iter().find(|l| l.0 == s).map(|l| name(l.1)).unwrap_or_default();
            let rear = legs.iter().find(|l| l.1 == s).map(|l| name(l.0)).unwrap_or_default();
            Some((forward, rear))
        });
        let (forward, rear) = found.unwrap_or_default();
        serde_json::json!({ "forward": forward, "rear": rear }).to_string()
    })
}
```

`cargo test -p cave-wasm photos::` → passes. In `engine.ts`, import `station_neighbours` and add `stationNeighbours: (label: string): { forward: string; rear: string } => JSON.parse(station_neighbours(label)),`; add `'stationNeighbours'` to `READS`.

- [ ] **Step 2: Labels to the recorder; the depth file back (test first).**
  - In the plugin's `src/lib.rs`, add to `Recorded`:

```rust
    /// The clip's depth file (`cavecad-clip-*.depth`), when the phone recorded depth.
    #[serde(default)]
    pub depth_path: Option<String>,
```

    and change `record` to `pub fn record(&self, current: &str, forward: &str, rear: &str) -> Result<Recorded, String>`, passing `serde_json::json!({ "current": current, "forward": forward, "rear": rear })` to `run_mobile_plugin`.
  - Extend its test: `assert_eq!(c.record("A4", "A5", "A3").unwrap_err(), NOT_HERE);` and `let r: Recorded = serde_json::from_str(r#"{"path":"/tmp/cavecad-clip-2.mp4","depth_path":"/tmp/cavecad-clip-2.depth"}"#).unwrap(); assert_eq!(r.depth_path.as_deref(), Some("/tmp/cavecad-clip-2.depth"));`.
  - In `apps/desktop/src-tauri/src/clips.rs`, `record_clip` takes `current: String, forward: String, rear: String` and calls `.record(&current, &forward, &rear)`.
  - In `desktop.ts`: `recordClipNative = (labels: { current: string; forward: string; rear: string }): Promise<{ path: string | null; seconds: number | null; samples: [number, number | null, number | null][]; ended: number | null; hfov: number | null; depth_path: string | null }> => call('record_clip', labels);`.

- [ ] **Step 3: Write** `ios/Sources/DepthRecorder.swift`:

```swift
// CaveCAD on a LiDAR iPhone or iPad: records a station clip with its depth, placed by Capture's station cards.
// An ARSession (scene depth, a north-aligned frame) gives each camera frame, its depth (256x192), its pose and its
// intrinsics, and ARKit's own microphone audio. Frames go to an AVAssetWriter as H.264 960x720 with AAC, stopping at
// 30 s. About 10 depth frames a second are kept as millimetres (raw DEFLATE) with the camera's pose. Every 0.2 s the
// shared StationCards detector looks for the CURRENT, FORWARD and REAR cards; each found card is outlined with its
// station, yellow while steadying and green with a tick once CardSteady accepts it, and a line names the cards still
// missing. When recording stops, a `.depth` file (crates/cave-depth format 1) is written beside the clip with the lens
// (scaled to the depth size), the clip's SHA-256, the cards in cave_capture's CardSeen form and when each was accepted.
// CoreMotion samples heading and tilt for the direction track on the same uptime clock ARKit's timestamps use.

import ARKit
import AVFoundation
import CoreMotion
import CryptoKit
import StationCards
import UIKit

final class DepthRecorder: UIViewController, ARSessionDelegate {
    var onDone: (([String: Any]?) -> Void)?
    var onFail: ((String) -> Void)?
    /// The stations the cards stand on, for the outlines and hints ("CURRENT · A4", "REAR: turn toward A3").
    var labels: [StationCard: String] = [:]

    static var available: Bool { ARWorldTrackingConfiguration.supportsFrameSemantics(.sceneDepth) }

    private let arView = ARSCNView()
    private let outlines = CAShapeLayer()
    private let tags = UIView()
    private let hint = UILabel()
    private let timer = UILabel()
    private let button = UIButton(type: .system)
    private let detector = CardDetector()
    private var tracker = CardTracker()
    private var goodTimes: [StationCard: [Double]] = [:]
    private var acceptedAt: [StationCard: Double] = [:]
    private var detecting = false
    private var lastDetect = 0.0
    private var writer: AVAssetWriter?
    private var adaptor: AVAssetWriterInputPixelBufferAdaptor?
    private var audioIn: AVAssetWriterInput?
    private var start: TimeInterval?
    private var recording = false
    private var lastDepth = -1.0
    private var frames: [(Double, [Float], Data)] = []
    private var lens: [String: Double]?
    private var depthSize = (w: 0, h: 0)
    private var startCamera: [Double] = [0, 0, 0]
    private let motion = CMMotionManager()
    private var samples: [[Any]] = []
    private var clipURL: URL!
    private var tick: Timer?

    override func viewDidLoad() {
        super.viewDidLoad()
        view.backgroundColor = .black
        arView.frame = view.bounds
        arView.autoresizingMask = [.flexibleWidth, .flexibleHeight]
        arView.session.delegate = self
        view.addSubview(arView)
        outlines.fillColor = UIColor.clear.cgColor
        outlines.lineWidth = 3
        view.layer.addSublayer(outlines)
        tags.frame = view.bounds
        tags.isUserInteractionEnabled = false
        view.addSubview(tags)
        for l in [timer, hint] {
            l.textColor = .white
            l.numberOfLines = 0
            l.textAlignment = .center
            l.translatesAutoresizingMaskIntoConstraints = false
            l.backgroundColor = UIColor.black.withAlphaComponent(0.45)
            view.addSubview(l)
        }
        timer.font = .monospacedDigitSystemFont(ofSize: 18, weight: .semibold)
        timer.text = "0:00 / 0:30"
        hint.font = .systemFont(ofSize: 14)
        button.setTitle("Record", for: .normal)
        button.titleLabel?.font = .systemFont(ofSize: 20, weight: .bold)
        button.addTarget(self, action: #selector(toggle), for: .touchUpInside)
        button.translatesAutoresizingMaskIntoConstraints = false
        view.addSubview(button)
        let cancel = UIButton(type: .system)
        cancel.setTitle("Cancel", for: .normal)
        cancel.addTarget(self, action: #selector(cancelled), for: .touchUpInside)
        cancel.translatesAutoresizingMaskIntoConstraints = false
        view.addSubview(cancel)
        NSLayoutConstraint.activate([
            timer.topAnchor.constraint(equalTo: view.safeAreaLayoutGuide.topAnchor, constant: 12),
            timer.centerXAnchor.constraint(equalTo: view.centerXAnchor),
            hint.bottomAnchor.constraint(equalTo: button.topAnchor, constant: -16),
            hint.leadingAnchor.constraint(equalTo: view.leadingAnchor, constant: 16),
            hint.trailingAnchor.constraint(equalTo: view.trailingAnchor, constant: -16),
            button.bottomAnchor.constraint(equalTo: view.safeAreaLayoutGuide.bottomAnchor, constant: -24),
            button.centerXAnchor.constraint(equalTo: view.centerXAnchor),
            cancel.bottomAnchor.constraint(equalTo: view.safeAreaLayoutGuide.bottomAnchor, constant: -24),
            cancel.leadingAnchor.constraint(equalTo: view.leadingAnchor, constant: 24),
        ])
        showHint()
    }

    override func viewWillAppear(_ animated: Bool) {
        super.viewWillAppear(animated)
        let c = ARWorldTrackingConfiguration()
        c.frameSemantics = [.sceneDepth]
        c.worldAlignment = .gravityAndHeading // x east, y up, z south: the clip is north-aligned
        c.providesAudioData = true
        arView.session.run(c)
    }

    @objc private func cancelled() {
        recording = false
        tick?.invalidate()
        motion.stopDeviceMotionUpdates()
        writer?.cancelWriting()
        arView.session.pause()
        dismiss(animated: true) { self.onDone?(nil) }
    }

    @objc private func toggle() { if recording { stop() } else { begin() } }

    private func begin() {
        clipURL = FileManager.default.temporaryDirectory.appendingPathComponent("cavecad-clip-\(UUID().uuidString).mp4")
        guard let w = try? AVAssetWriter(outputURL: clipURL, fileType: .mp4) else { return }
        let v = AVAssetWriterInput(mediaType: .video, outputSettings: [
            AVVideoCodecKey: AVVideoCodecType.h264, AVVideoWidthKey: 960, AVVideoHeightKey: 720,
            AVVideoScalingModeKey: AVVideoScalingModeResizeAspect,
        ])
        v.expectsMediaDataInRealTime = true
        let a = AVAssetWriterInput(mediaType: .audio, outputSettings: [AVFormatIDKey: kAudioFormatMPEG4AAC, AVNumberOfChannelsKey: 1, AVSampleRateKey: 44100])
        a.expectsMediaDataInRealTime = true
        if w.canAdd(v) { w.add(v) }
        if w.canAdd(a) { w.add(a) }
        adaptor = AVAssetWriterInputPixelBufferAdaptor(assetWriterInput: v, sourcePixelBufferAttributes: nil)
        w.startWriting()
        writer = w
        audioIn = a
        start = nil
        frames = []
        lastDepth = -1
        tracker = CardTracker()
        goodTimes = [:]
        acceptedAt = [:]
        samples = []
        recording = true
        if motion.isDeviceMotionAvailable {
            motion.deviceMotionUpdateInterval = 0.1
            motion.startDeviceMotionUpdates(using: .xMagneticNorthZVertical, to: .main) { [weak self] m, _ in
                guard let self, let m else { return }
                let r = m.attitude.rotationMatrix
                let north = -r.m31, west = -r.m32, up = -r.m33
                let tilt = asin(max(-1, min(1, up))) * 180 / .pi
                let heading: Any = abs(tilt) > 80 ? NSNull() : (atan2(-west, north) * 180 / .pi + 360).truncatingRemainder(dividingBy: 360)
                self.samples.append([m.timestamp, heading, tilt])
            }
        }
        button.setTitle("Stop", for: .normal)
        let began = Date()
        tick = Timer.scheduledTimer(withTimeInterval: 0.25, repeats: true) { [weak self] _ in
            guard let self else { return }
            let s = Int(Date().timeIntervalSince(began))
            self.timer.text = String(format: "● 0:%02d / 0:30", min(s, 30))
            if s >= 30 { self.stop() }
        }
    }

    private func stop() {
        guard recording, let w = writer, let start else { return }
        recording = false
        tick?.invalidate()
        motion.stopDeviceMotionUpdates()
        adaptor?.assetWriterInput.markAsFinished()
        audioIn?.markAsFinished()
        w.finishWriting {
            let seconds = CMTimeGetSeconds(AVURLAsset(url: self.clipURL).duration)
            let depthURL = self.writeDepth()
            let result: [String: Any] = [
                "path": self.clipURL.path, "seconds": seconds, "samples": self.samples,
                "ended": start + seconds,
                "hfov": self.lens.map { 2 * atan(Double(self.depthSize.w) / (2 * $0["fx"]!)) * 180 / .pi } ?? NSNull(),
                "depth_path": depthURL?.path ?? NSNull(),
            ]
            DispatchQueue.main.async {
                self.arView.session.pause()
                self.dismiss(animated: true) { self.onDone?(result) }
            }
        }
    }

    // MARK: frames

    func session(_ session: ARSession, didUpdate frame: ARFrame) {
        findCards(frame)
        guard recording, let w = writer, let ad = adaptor else { return }
        let pts = CMTime(seconds: frame.timestamp, preferredTimescale: 1_000_000_000)
        if start == nil {
            start = frame.timestamp
            w.startSession(atSourceTime: pts)
            let c = frame.camera.transform.columns.3
            startCamera = [Double(c.x), Double(c.y), Double(c.z)]
        }
        if ad.assetWriterInput.isReadyForMoreMediaData { ad.append(frame.capturedImage, withPresentationTime: pts) }
        guard let s = start, let depth = frame.sceneDepth else { return }
        let t = frame.timestamp - s
        guard t - lastDepth >= 0.1, let packed = pack(depth.depthMap, camera: frame.camera) else { return }
        lastDepth = t
        let m = frame.camera.transform // camera to world (the capture frame), column-major
        let pose: [Float] = [m.columns.0.x, m.columns.1.x, m.columns.2.x, m.columns.3.x,
                             m.columns.0.y, m.columns.1.y, m.columns.2.y, m.columns.3.y,
                             m.columns.0.z, m.columns.1.z, m.columns.2.z, m.columns.3.z]
        frames.append((t, pose, packed))
    }

    func session(_ session: ARSession, didOutputAudioSampleBuffer audioSampleBuffer: CMSampleBuffer) {
        guard recording, start != nil, let a = audioIn, a.isReadyForMoreMediaData else { return }
        a.append(audioSampleBuffer)
    }

    /// Runs the shared card detector about 5 times a second (one detection in flight), keeps the sightings and draws
    /// the outlines.
    private func findCards(_ frame: ARFrame) {
        guard !detecting, frame.timestamp - lastDetect >= 0.2, let luma = GreyImage(lumaOf: frame.capturedImage) else { return }
        detecting = true
        lastDetect = frame.timestamp
        let depth = frame.sceneDepth.flatMap { DepthGrid(copying: $0.depthMap, confidence: $0.confidenceMap) }
        let at = frame.timestamp - (start ?? frame.timestamp)
        let camera = frame.camera
        let size = view.bounds.size
        detector.detect(CardFrame(luma: luma, depth: depth, intrinsics: camera.intrinsics, camera: camera.transform)) { r in
            DispatchQueue.main.async {
                self.detecting = false
                for s in r.found {
                    self.tracker.add(s)
                    if self.recording {
                        self.goodTimes[s.card, default: []].append(at)
                        if self.acceptedAt[s.card] == nil, CardSteady.accepted(times: self.goodTimes[s.card] ?? []) {
                            self.acceptedAt[s.card] = at
                        }
                    }
                }
                self.drawOutlines(r.found, camera: camera, size: size)
                self.showHint()
            }
        }
    }

    private func drawOutlines(_ found: [CardSighting], camera: ARCamera, size: CGSize) {
        let path = UIBezierPath()
        tags.subviews.forEach { $0.removeFromSuperview() }
        let orientation = view.window?.windowScene?.interfaceOrientation ?? .portrait
        var anyAccepted = false
        for s in found {
            let corners = s.corners.isEmpty ? (s.point.map { [$0] } ?? []) : s.corners
            let pts = corners.map { camera.projectPoint(SIMD3<Float>(Float($0.x), Float($0.y), Float($0.z)), orientation: orientation, viewportSize: size) }
            guard let first = pts.first else { continue }
            path.move(to: first)
            pts.dropFirst().forEach { path.addLine(to: $0) }
            path.close()
            let ok = acceptedAt[s.card] != nil
            anyAccepted = anyAccepted || ok
            let tag = UILabel()
            tag.text = "\(s.card.word) · \(labels[s.card] ?? "")\(ok ? " ✓" : "")"
            tag.font = .systemFont(ofSize: 13, weight: .semibold)
            tag.textColor = .black
            tag.backgroundColor = ok ? .systemGreen : .systemYellow
            tag.sizeToFit()
            tag.center = CGPoint(x: first.x, y: first.y - 18)
            tags.addSubview(tag)
        }
        outlines.strokeColor = (anyAccepted ? UIColor.systemGreen : UIColor.systemYellow).cgColor
        outlines.path = path.cgPath
    }

    /// Names the cards still missing and where to turn ("REAR: turn toward A3").
    private func showHint() {
        let missing = StationCard.allCases.filter { acceptedAt[$0] == nil && !(labels[$0] ?? "").isEmpty }
        let placed = StationCard.allCases.filter { acceptedAt[$0] != nil }
        var lines: [String] = []
        if !placed.isEmpty { lines.append("\(placed.count) card\(placed.count == 1 ? "" : "s") placed · " + placed.map { labels[$0] ?? $0.word }.joined(separator: ", ")) }
        for c in missing { lines.append(c == .current ? "CURRENT: show the card on \(labels[c]!)" : "\(c.word): turn toward \(labels[c]!)") }
        hint.text = lines.joined(separator: "\n")
        hint.isHidden = lines.isEmpty
    }

    /// One depth frame as raw-DEFLATE millimetres; notes the depth size and lens (scaled from the camera image) first.
    private func pack(_ px: CVPixelBuffer, camera: ARCamera) -> Data? {
        CVPixelBufferLockBaseAddress(px, .readOnly)
        defer { CVPixelBufferUnlockBaseAddress(px, .readOnly) }
        let w = CVPixelBufferGetWidth(px), h = CVPixelBufferGetHeight(px)
        guard let base = CVPixelBufferGetBaseAddress(px) else { return nil }
        let row = CVPixelBufferGetBytesPerRow(px)
        if lens == nil {
            let k = camera.intrinsics
            let sx = Double(w) / Double(camera.imageResolution.width), sy = Double(h) / Double(camera.imageResolution.height)
            lens = ["fx": Double(k.columns.0.x) * sx, "fy": Double(k.columns.1.y) * sy, "cx": Double(k.columns.2.x) * sx, "cy": Double(k.columns.2.y) * sy]
            depthSize = (w, h)
        }
        var mm = [UInt16](repeating: 0, count: w * h)
        for y in 0..<h {
            let line = base.advanced(by: y * row).assumingMemoryBound(to: Float32.self)
            for x in 0..<w {
                let m = line[x]
                mm[y * w + x] = m.isFinite && m > 0 ? UInt16(min(65535, (m * 1000).rounded())) : 0
            }
        }
        let raw = mm.withUnsafeBufferPointer { Data(buffer: $0) }
        return try? (raw as NSData).compressed(using: .zlib) as Data // Apple's zlib is raw DEFLATE
    }

    /// Writes the `.depth` file beside the clip (crates/cave-depth format 1, posed); nil when no depth was recorded.
    private func writeDepth() -> URL? {
        guard !frames.isEmpty, let lens, let clip = try? Data(contentsOf: clipURL) else { return nil }
        let sha = SHA256.hash(data: clip).map { String(format: "%02x", $0) }.joined()
        let cards = tracker.records.map(\.json)
        let times: [[Any]] = acceptedAt.map { [$0.key.rawValue, $0.value] }
        let header: [String: Any] = [
            "version": 1, "source": "lidar", "width": depthSize.w, "height": depthSize.h,
            "video_width": 960, "video_height": 720, "lens": lens, "clip_sha": sha,
            "north_aligned": true, "start_camera": startCamera, "cards": cards, "card_times": times, "posed": true,
        ]
        guard let json = try? JSONSerialization.data(withJSONObject: header) else { return nil }
        var out = Data("CCDEPTH1".utf8)
        func u32(_ v: Int) { var x = UInt32(v).littleEndian; out.append(Data(bytes: &x, count: 4)) }
        func f64(_ v: Double) { var x = v.bitPattern.littleEndian; out.append(Data(bytes: &x, count: 8)) }
        func f32(_ v: Float) { var x = v.bitPattern.littleEndian; out.append(Data(bytes: &x, count: 4)) }
        u32(json.count)
        out.append(json)
        u32(frames.count)
        for (t, pose, z) in frames {
            f64(t)
            pose.forEach(f32)
            u32(z.count)
            out.append(z)
        }
        let url = clipURL.deletingPathExtension().appendingPathExtension("depth")
        return (try? out.write(to: url)) != nil ? url : nil
    }
}
```

Points to check while wiring this in:
- `CardSighting.corners`, `point` and the `CardSeenRecord.json` keys are Capture's own (Task 9), so the header's `cards` deserialise as `cave_capture::CardSeen` (`id, word, point, corners, sightings, spread_m`).
- The camera's capture image is 4:3 (1920×1440), so the 960×720 clip covers it whole.
- ARKit's frame and audio timestamps are both on the uptime clock, so `ended` (start + seconds) lines the CoreMotion samples up with the clip.

- [ ] **Step 4: Use it on LiDAR devices.** In `ClipCameraPlugin.swift`, add `struct RecordArgs: Decodable { let current: String; let forward: String; let rear: String }`. At the start of `record`'s main-queue block add:

```swift
      if DepthRecorder.available, let vc = self.manager.viewController {
        let args = (try? invoke.parseArgs(RecordArgs.self))
        let r = DepthRecorder()
        r.modalPresentationStyle = .fullScreen
        r.labels = [.current: args?.current ?? "", .forward: args?.forward ?? "", .rear: args?.rear ?? ""]
        r.onDone = { result in invoke.resolve(result ?? ["path": NSNull()]) }
        r.onFail = { why in invoke.reject(why) }
        vc.present(r, animated: true)
        return
      }
```

and add `import StationCards` to the file.

- [ ] **Step 5: The web hands the labels over and takes the depth file.** In `CameraButton.svelte`:
  - Import `engine` from `../lib/engine`.
  - In `recordVideo`, call the recorder with the labels: `const n = engine.stationNeighbours(survey.standing); const r = await recordClipNative({ current: survey.standing, forward: survey.state.to.trim() || n.forward, rear: n.rear });`.
  - After `const bytes = await takeClipNative(r.path);` add `const depth = r.depth_path ? new Uint8Array(await takeClipNative(r.depth_path)) : null;`.
  - Pass `depth` through `save(file, aim, photo, raw, depth)` to `addPhotos(…, raw, depth)` / `retakePhoto(…, raw, depth)`.

- [ ] **Step 6: Checks.**

```bash
export PATH=/opt/homebrew/opt/rustup/bin:$PATH
cargo test -p cave-wasm photos::
cd apps/desktop/src-tauri/plugins/tauri-plugin-clip-camera && cargo test && cargo clippy --all-targets -- -D warnings
cd ../../ && cargo test && cargo clippy --all-targets -- -D warnings
cd ../ && npx tauri ios build --debug
cd ../web && npx svelte-check
```

- [ ] **Step 7: Commit.**

```bash
git add crates/cave-wasm/src/photos.rs apps/desktop/src-tauri/plugins/tauri-plugin-clip-camera apps/desktop/src-tauri/src/clips.rs apps/web/src/lib/engine.ts apps/web/src/lib/readonly.ts apps/web/src/lib/desktop.ts apps/web/src/components/CameraButton.svelte
git commit -m "iOS: ARKit depth clip recorder (960x720, sound, 30 s) with station cards, posed depth" -m "Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>"
```

---

### Task 11: Android: the ARCore depth recorder, with cards

**Goal:** On an Android phone with ARCore depth, Photo > Video records with `DepthRecordActivity`. ARCore's Shared Camera (Camera2) feeds both ARCore and a MediaRecorder: 1280×720 H.264 with AAC, stopping at 30 s or 100 MB. ARCore's depth is kept about 10 frames a second with the camera's pose, as a `.depth` file with `source: "estimated"`. The same AprilTag detector as Capture (the vendored C library from `apps/station-cards`, through the NDK) finds the cards in ARCore's camera image. Each card's place comes from its printed size and ARCore's pose (estimated); cards are outlined with their station, yellow while steadying and green with ✓ after 0.5 s, with the missing-card hint. Heading and tilt are sampled from the rotation vector. Without ARCore depth the plugin goes on to the CameraX recorder, then the camera app.

**Files:**
- Modify: `apps/desktop/src-tauri/plugins/tauri-plugin-clip-camera/android/build.gradle.kts` (ARCore 1.44.0)
- Modify: `apps/desktop/src-tauri/plugins/tauri-plugin-clip-camera/android/src/main/AndroidManifest.xml` (ARCore meta-data, the activity)
- Create: `apps/desktop/src-tauri/plugins/tauri-plugin-clip-camera/android/src/main/java/DepthRecordActivity.kt`
- Create: `apps/desktop/src-tauri/plugins/tauri-plugin-clip-camera/android/src/main/java/CardFinder.kt`, `android/src/main/cpp/CMakeLists.txt`, `android/src/main/cpp/apriltag_jni.c`
- Modify: `apps/desktop/src-tauri/plugins/tauri-plugin-clip-camera/android/src/main/java/ClipCameraPlugin.kt` (`record` tries depth first)
- Test: `npx tauri android build --debug`; by hand in Task 13

**Acceptance Criteria:**
- [ ] On an ARCore-depth phone, Video opens the depth recorder (viewfinder, timer, Record/Stop) and returns a 1280×720 clip with sound, stopped at 30 s.
- [ ] The depth file has `source: "estimated"`, ARCore's depth size, the lens scaled from the camera image to depth pixels, and the clip's SHA-256; `cave-depth` reads it.
- [ ] The clip shows "Depth · estimated", and every number reads "≈ … (estimated)".
- [ ] On a phone without ARCore depth (or ARCore not installed), Video opens the CameraX recorder as before.
- [ ] The cards are found by the same AprilTag code as Capture (NDK build of `apps/station-cards/Sources/CAprilTag`). They are placed from the printed glyph size (`GLYPH_SIDE_M` = 0.0762 m) and ARCore's pose, and listed in the header in `CardSeen` form with `card_times`; `north_aligned` is false.
- [ ] Each found card is outlined with "CURRENT · A4", yellow, then green ✓ after `STEADY_SECONDS` (0.5), and the hint names the missing cards ("REAR: turn toward A3").
- [ ] Every depth frame carries ARCore's camera pose.
- [ ] ARCore is pinned at 1.44.0, the NDK at 26.3.11579264, and the plugin builds.

**Verify:** `cd apps/desktop && npx tauri android build --debug` → builds

**Steps:**

- [ ] **Step 1: ARCore, pinned.** In `android/build.gradle.kts` add to `dependencies`: `implementation("com.google.ar:core:1.44.0") // pinned: ARCore Depth API and Shared Camera`. In `AndroidManifest.xml`, inside `<application>`, add:

```xml
        <meta-data android:name="com.google.ar.core" android:value="optional" />
        <activity
            android:name="app.cavecad.clipcamera.DepthRecordActivity"
            android:exported="false"
            android:theme="@style/Theme.AppCompat.NoActionBar" />
```

and beside the other features `<uses-feature android:name="android.hardware.camera.ar" android:required="false" />`.

- [ ] **Step 2: Write** `android/src/main/java/DepthRecordActivity.kt`:

```kotlin
// CaveCAD on Android with ARCore depth: records a station clip with ARCore's estimated depth. ARCore's Shared Camera
// opens the back camera through Camera2; its surfaces and a MediaRecorder's surface (1280x720 H.264, AAC, at most 30 s
// and 100 MB) share one capture session. ARCore draws the camera into a GL texture, which this activity also shows as
// the viewfinder, and gives a 16-bit millimetre depth image each frame; about 10 a second are kept, deflated, and written
// as a `.depth` file (crates/cave-depth format 1, source "estimated") with the camera's intrinsics scaled to the depth
// image and the clip's SHA-256. Heading and tilt come from the rotation vector, as in ClipRecordActivity. When ARCore or
// its depth is missing the activity answers RESULT_FIRST_USER and the plugin opens the CameraX recorder instead.
package app.cavecad.clipcamera

import android.Manifest
import android.content.Context
import android.content.Intent
import android.content.pm.PackageManager
import android.hardware.Sensor
import android.hardware.SensorEvent
import android.hardware.SensorEventListener
import android.hardware.SensorManager
import android.hardware.camera2.CameraCaptureSession
import android.hardware.camera2.CameraDevice
import android.hardware.camera2.CameraManager
import android.media.MediaRecorder
import android.opengl.GLES11Ext
import android.opengl.GLES20
import android.opengl.GLSurfaceView
import android.os.Bundle
import android.os.Handler
import android.os.HandlerThread
import android.os.SystemClock
import android.view.Gravity
import android.view.ViewGroup.LayoutParams.MATCH_PARENT
import android.view.ViewGroup.LayoutParams.WRAP_CONTENT
import android.widget.Button
import android.widget.FrameLayout
import android.widget.TextView
import androidx.appcompat.app.AppCompatActivity
import androidx.core.app.ActivityCompat
import androidx.core.content.ContextCompat
import com.google.ar.core.ArCoreApk
import com.google.ar.core.Config
import com.google.ar.core.Coordinates2d
import com.google.ar.core.Session
import com.google.ar.core.SharedCamera
import com.google.ar.core.exceptions.NotYetAvailableException
import java.io.ByteArrayOutputStream
import java.io.File
import java.nio.ByteBuffer
import java.nio.ByteOrder
import java.nio.FloatBuffer
import java.security.MessageDigest
import java.util.EnumSet
import java.util.zip.Deflater
import javax.microedition.khronos.egl.EGLConfig
import javax.microedition.khronos.opengles.GL10

class DepthRecordActivity : AppCompatActivity(), GLSurfaceView.Renderer, SensorEventListener {
    private lateinit var gl: GLSurfaceView
    private lateinit var button: Button
    private lateinit var timer: TextView
    private lateinit var sensors: SensorManager
    private var session: Session? = null
    private var shared: SharedCamera? = null
    private var cameraId = ""
    private var device: CameraDevice? = null
    private var capture: CameraCaptureSession? = null
    private var recorder: MediaRecorder? = null
    private val thread = HandlerThread("cavecad-depth").apply { start() }
    private val handler = Handler(thread.looper)
    private var texture = 0
    private var program = 0
    private var ready = false
    @Volatile private var recording = false
    private var startAt = Double.NaN
    private var lastDepth = -1.0
    private val frames = ArrayList<Triple<Double, FloatArray, ByteArray>>() // t, pose (3x4 row-major), deflated mm
    private var depthW = 0
    private var depthH = 0
    private var lens: DoubleArray? = null // fx, fy, cx, cy in depth pixels
    private val samples = ArrayList<Double>()
    private var lastSample = 0.0
    private lateinit var file: File

    private fun now() = SystemClock.elapsedRealtimeNanos() / 1e9
    private fun giveUp(why: String) {
        setResult(RESULT_FIRST_USER, Intent().putExtra("error", why))
        finish()
    }

    override fun onCreate(state: Bundle?) {
        super.onCreate(state)
        sensors = getSystemService(SENSOR_SERVICE) as SensorManager
        gl = GLSurfaceView(this).apply {
            preserveEGLContextOnPause = true
            setEGLContextClientVersion(2)
            setRenderer(this@DepthRecordActivity)
            renderMode = GLSurfaceView.RENDERMODE_CONTINUOUSLY
        }
        timer = TextView(this).apply { textSize = 18f; setTextColor(0xFFFFFFFF.toInt()); text = "0:00 / 0:30" }
        button = Button(this).apply { text = "Record"; isEnabled = false; setOnClickListener { toggle() } }
        val root = FrameLayout(this)
        root.addView(gl, FrameLayout.LayoutParams(MATCH_PARENT, MATCH_PARENT))
        root.addView(timer, FrameLayout.LayoutParams(WRAP_CONTENT, WRAP_CONTENT, Gravity.TOP or Gravity.CENTER_HORIZONTAL).apply { topMargin = 48 })
        root.addView(button, FrameLayout.LayoutParams(WRAP_CONTENT, WRAP_CONTENT, Gravity.BOTTOM or Gravity.CENTER_HORIZONTAL).apply { bottomMargin = 64 })
        overlay = CardFinder.Overlay(this)
        root.addView(overlay, FrameLayout.LayoutParams(MATCH_PARENT, MATCH_PARENT))
        setContentView(root)
        intent.getStringExtra("current")?.let { labels[CardFinder.CURRENT] = it }
        intent.getStringExtra("forward")?.let { labels[CardFinder.FORWARD] = it }
        intent.getStringExtra("rear")?.let { labels[CardFinder.REAR] = it }
        if (ArCoreApk.getInstance().checkAvailability(this) != ArCoreApk.Availability.SUPPORTED_INSTALLED) return giveUp("no ARCore")
        val need = arrayOf(Manifest.permission.CAMERA, Manifest.permission.RECORD_AUDIO)
        if (need.all { ContextCompat.checkSelfPermission(this, it) == PackageManager.PERMISSION_GRANTED }) open()
        else ActivityCompat.requestPermissions(this, need, 1)
    }

    override fun onRequestPermissionsResult(code: Int, permissions: Array<out String>, results: IntArray) {
        super.onRequestPermissionsResult(code, permissions, results)
        if (results.isNotEmpty() && results.all { it == PackageManager.PERMISSION_GRANTED }) open()
        else { setResult(RESULT_CANCELED); finish() }
    }

    private fun open() {
        try {
            val s = Session(this, EnumSet.of(Session.Feature.SHARED_CAMERA))
            if (!s.isDepthModeSupported(Config.DepthMode.AUTOMATIC)) { s.close(); return giveUp("no ARCore depth") }
            s.configure(s.config.apply { depthMode = Config.DepthMode.AUTOMATIC; focusMode = Config.FocusMode.AUTO })
            session = s
            shared = s.sharedCamera
            cameraId = s.cameraConfig.cameraId
            file = File(cacheDir, "cavecad-clip-${System.currentTimeMillis()}.mp4")
            val r = MediaRecorder(this).apply {
                setAudioSource(MediaRecorder.AudioSource.MIC)
                setVideoSource(MediaRecorder.VideoSource.SURFACE)
                setOutputFormat(MediaRecorder.OutputFormat.MPEG_4)
                setOutputFile(file.absolutePath)
                setVideoEncodingBitRate(6_000_000)
                setVideoFrameRate(30)
                setVideoSize(1280, 720)
                setVideoEncoder(MediaRecorder.VideoEncoder.H264)
                setAudioEncoder(MediaRecorder.AudioEncoder.AAC)
                setMaxDuration(30_000)
                setMaxFileSize(100L * 1024 * 1024)
                setOnInfoListener { _, what, _ ->
                    if (what == MediaRecorder.MEDIA_RECORDER_INFO_MAX_DURATION_REACHED || what == MediaRecorder.MEDIA_RECORDER_INFO_MAX_FILESIZE_REACHED) runOnUiThread { stop() }
                }
                prepare()
            }
            recorder = r
            shared!!.setAppSurfaces(cameraId, listOf(r.surface))
            val manager = getSystemService(Context.CAMERA_SERVICE) as CameraManager
            val onDevice = object : CameraDevice.StateCallback() {
                override fun onOpened(d: CameraDevice) {
                    device = d
                    val surfaces = shared!!.arCoreSurfaces + r.surface
                    val req = d.createCaptureRequest(CameraDevice.TEMPLATE_RECORD).apply { surfaces.forEach { addTarget(it) } }
                    val onSession = object : CameraCaptureSession.StateCallback() {
                        override fun onConfigured(cs: CameraCaptureSession) {
                            capture = cs
                            cs.setRepeatingRequest(req.build(), null, handler)
                            s.resume()
                            ready = true
                            runOnUiThread { button.isEnabled = true }
                        }
                        override fun onConfigureFailed(cs: CameraCaptureSession) = runOnUiThread { giveUp("camera session") }
                    }
                    @Suppress("DEPRECATION")
                    d.createCaptureSession(surfaces, shared!!.createARSessionStateCallback(onSession, handler), handler)
                }
                override fun onDisconnected(d: CameraDevice) { d.close() }
                override fun onError(d: CameraDevice, error: Int) = runOnUiThread { giveUp("camera error $error") }
            }
            if (ContextCompat.checkSelfPermission(this, Manifest.permission.CAMERA) == PackageManager.PERMISSION_GRANTED) {
                manager.openCamera(cameraId, shared!!.createARDeviceStateCallback(onDevice, handler), handler)
            }
        } catch (e: Exception) {
            giveUp(e.message ?: "ARCore")
        }
    }

    private fun toggle() = if (recording) stop() else start()

    private fun start() {
        val r = recorder ?: return
        samples.clear()
        frames.clear()
        lastDepth = -1.0
        sensors.getDefaultSensor(Sensor.TYPE_ROTATION_VECTOR)?.let { sensors.registerListener(this, it, SensorManager.SENSOR_DELAY_GAME) }
        r.start()
        startAt = now()
        recording = true
        button.text = "Stop"
        val began = SystemClock.elapsedRealtime()
        fun tick() {
            if (!recording) return
            val sec = ((SystemClock.elapsedRealtime() - began) / 1000).toInt()
            timer.text = "0:%02d / 0:30".format(minOf(sec, 30))
            timer.postDelayed({ tick() }, 250)
        }
        tick()
    }

    private fun stop() {
        if (!recording) return
        recording = false
        sensors.unregisterListener(this)
        try { recorder?.stop() } catch (_: RuntimeException) { /* too short: nothing written */ }
        capture?.close()
        device?.close()
        session?.pause()
        val seconds = android.media.MediaMetadataRetriever().run {
            setDataSource(file.absolutePath)
            val ms = extractMetadata(android.media.MediaMetadataRetriever.METADATA_KEY_DURATION)?.toDoubleOrNull()
            release()
            (ms ?: 0.0) / 1000.0
        }
        val depth = writeDepth()
        setResult(
            RESULT_OK,
            Intent()
                .putExtra("path", file.absolutePath)
                .putExtra("seconds", seconds)
                .putExtra("ended", startAt + seconds)
                .putExtra("samples", samples.toDoubleArray())
                .putExtra("depth_path", depth?.absolutePath),
        )
        finish()
    }

    // ---- GL: the viewfinder from ARCore's camera texture, and depth while recording ----
    override fun onSurfaceCreated(unused: GL10?, config: EGLConfig?) {
        val t = IntArray(1)
        GLES20.glGenTextures(1, t, 0)
        texture = t[0]
        GLES20.glBindTexture(GLES11Ext.GL_TEXTURE_EXTERNAL_OES, texture)
        GLES20.glTexParameteri(GLES11Ext.GL_TEXTURE_EXTERNAL_OES, GLES20.GL_TEXTURE_MIN_FILTER, GLES20.GL_LINEAR)
        GLES20.glTexParameteri(GLES11Ext.GL_TEXTURE_EXTERNAL_OES, GLES20.GL_TEXTURE_MAG_FILTER, GLES20.GL_LINEAR)
        program = link(
            "attribute vec2 p; attribute vec2 uv; varying vec2 v; void main() { v = uv; gl_Position = vec4(p, 0.0, 1.0); }",
            "#extension GL_OES_EGL_image_external : require\nprecision mediump float; varying vec2 v; uniform samplerExternalOES t; void main() { gl_FragColor = texture2D(t, v); }",
        )
    }

    override fun onSurfaceChanged(unused: GL10?, w: Int, h: Int) {
        GLES20.glViewport(0, 0, w, h)
        session?.setDisplayGeometry(windowManager.defaultDisplay.rotation, w, h)
    }

    private val quad: FloatBuffer = floats(floatArrayOf(-1f, -1f, 1f, -1f, -1f, 1f, 1f, 1f))
    private val uvs: FloatBuffer = floats(FloatArray(8))

    override fun onDrawFrame(unused: GL10?) {
        GLES20.glClear(GLES20.GL_COLOR_BUFFER_BIT)
        val s = session ?: return
        if (!ready) return
        s.setCameraTextureName(texture)
        val frame = try { s.update() } catch (_: Exception) { return }
        frame.transformCoordinates2d(Coordinates2d.OPENGL_NORMALIZED_DEVICE_COORDINATES, quad.apply { rewind() }, Coordinates2d.TEXTURE_NORMALIZED, uvs.apply { rewind() })
        GLES20.glUseProgram(program)
        val p = GLES20.glGetAttribLocation(program, "p")
        val uv = GLES20.glGetAttribLocation(program, "uv")
        GLES20.glVertexAttribPointer(p, 2, GLES20.GL_FLOAT, false, 0, quad.apply { rewind() })
        GLES20.glVertexAttribPointer(uv, 2, GLES20.GL_FLOAT, false, 0, uvs.apply { rewind() })
        GLES20.glEnableVertexAttribArray(p)
        GLES20.glEnableVertexAttribArray(uv)
        GLES20.glDrawArrays(GLES20.GL_TRIANGLE_STRIP, 0, 4)
        findCards(frame)
        if (!recording) return
        val t = frame.timestamp / 1e9 - startAt
        if (t < 0 || t - lastDepth < 0.1) return
        try {
            frame.acquireDepthImage16Bits().use { img ->
                val plane = img.planes[0]
                val w = img.width
                val h = img.height
                val buf = plane.buffer.order(ByteOrder.LITTLE_ENDIAN)
                val raw = ByteBuffer.allocate(w * h * 2).order(ByteOrder.LITTLE_ENDIAN)
                for (y in 0 until h) for (x in 0 until w) raw.putShort(buf.getShort(y * plane.rowStride + x * plane.pixelStride))
                if (lens == null) {
                    val k = frame.camera.imageIntrinsics
                    val dims = k.imageDimensions
                    val sx = w.toDouble() / dims[0]
                    val sy = h.toDouble() / dims[1]
                    lens = doubleArrayOf(k.focalLength[0] * sx, k.focalLength[1] * sy, k.principalPoint[0] * sx, k.principalPoint[1] * sy)
                    depthW = w
                    depthH = h
                }
                val m = FloatArray(16)
                frame.camera.pose.toMatrix(m, 0) // column-major 4x4, camera to world
                frames.add(Triple(t, floatArrayOf(m[0], m[4], m[8], m[12], m[1], m[5], m[9], m[13], m[2], m[6], m[10], m[14]), deflate(raw.array())))
                if (startCamera == null) startCamera = doubleArrayOf(m[12].toDouble(), m[13].toDouble(), m[14].toDouble())
                lastDepth = t
            }
        } catch (_: NotYetAvailableException) { /* ARCore has no depth for this frame yet */ }
    }

    // ---- the station cards: AprilTag in ARCore's camera image, placed by the printed size and ARCore's pose ----
    private val cards = CardFinder.Tracker()
    private var startCamera: DoubleArray? = null
    private var lastCards = -1.0
    private lateinit var overlay: CardFinder.Overlay
    private val labels = HashMap<Int, String>()

    private fun findCards(frame: com.google.ar.core.Frame) {
        val now = frame.timestamp / 1e9
        if (now - lastCards < 0.2) return
        lastCards = now
        val t = if (recording) now - startAt else -1.0
        try {
            frame.acquireCameraImage().use { img ->
                val y = img.planes[0]
                val w = img.width
                val h = img.height
                val grey = ByteArray(w * h)
                for (r in 0 until h) { y.buffer.position(r * y.rowStride); y.buffer.get(grey, r * w, w) }
                val k = frame.camera.imageIntrinsics
                val found = CardFinder.find(grey, w, h, k.focalLength, k.principalPoint, frame.camera.pose)
                if (recording) found.forEach { cards.add(it, t) }
                runOnUiThread { overlay.show(found, frame, cards, labels) }
            }
        } catch (_: NotYetAvailableException) { /* no camera image this frame */ }
    }

    private fun writeDepth(): File? {
        val l = lens ?: return null
        if (frames.isEmpty() || !file.exists()) return null
        val sha = MessageDigest.getInstance("SHA-256").digest(file.readBytes()).joinToString("") { "%02x".format(it) }
        val sc = startCamera ?: doubleArrayOf(0.0, 0.0, 0.0)
        val header = """{"version":1,"source":"estimated","width":$depthW,"height":$depthH,"video_width":1280,"video_height":720,"lens":{"fx":${l[0]},"fy":${l[1]},"cx":${l[2]},"cy":${l[3]}},"clip_sha":"$sha","north_aligned":false,"start_camera":[${sc[0]},${sc[1]},${sc[2]}],"cards":${cards.cardsJson()},"card_times":${cards.timesJson()},"posed":true}""".toByteArray()
        val out = ByteArrayOutputStream()
        fun u32(v: Int) = out.write(ByteBuffer.allocate(4).order(ByteOrder.LITTLE_ENDIAN).putInt(v).array())
        fun f64(v: Double) = out.write(ByteBuffer.allocate(8).order(ByteOrder.LITTLE_ENDIAN).putDouble(v).array())
        out.write("CCDEPTH1".toByteArray())
        u32(header.size)
        out.write(header)
        u32(frames.size)
        fun f32(v: Float) = out.write(ByteBuffer.allocate(4).order(ByteOrder.LITTLE_ENDIAN).putFloat(v).array())
        for ((t, pose, z) in frames) { f64(t); pose.forEach { f32(it) }; u32(z.size); out.write(z) }
        val depth = File(cacheDir, file.name.replace(".mp4", ".depth"))
        depth.writeBytes(out.toByteArray())
        return depth
    }

    private fun deflate(raw: ByteArray): ByteArray {
        val d = Deflater(6, true) // raw DEFLATE, as crates/cave-depth reads it
        d.setInput(raw)
        d.finish()
        val out = ByteArrayOutputStream()
        val chunk = ByteArray(64 * 1024)
        while (!d.finished()) out.write(chunk, 0, d.deflate(chunk))
        d.end()
        return out.toByteArray()
    }

    override fun onSensorChanged(e: SensorEvent) {
        val at = e.timestamp / 1e9
        if (at - lastSample < 0.09) return
        lastSample = at
        val r = FloatArray(9)
        SensorManager.getRotationMatrixFromVector(r, e.values)
        val tilt = Math.toDegrees(Math.asin((-r[8].toDouble()).coerceIn(-1.0, 1.0)))
        val heading = if (Math.abs(tilt) > 80) Double.NaN else (Math.toDegrees(Math.atan2(-r[2].toDouble(), -r[5].toDouble())) + 360) % 360
        samples.add(at); samples.add(heading); samples.add(tilt)
    }

    override fun onAccuracyChanged(sensor: Sensor?, accuracy: Int) {}

    override fun onResume() { super.onResume(); gl.onResume() }
    override fun onPause() { gl.onPause(); super.onPause() }
    override fun onDestroy() {
        sensors.unregisterListener(this)
        if (recording) try { recorder?.stop() } catch (_: RuntimeException) {}
        recorder?.release()
        capture?.close()
        device?.close()
        session?.close()
        thread.quitSafely()
        super.onDestroy()
    }

    private companion object {
        fun floats(a: FloatArray): FloatBuffer = ByteBuffer.allocateDirect(a.size * 4).order(ByteOrder.nativeOrder()).asFloatBuffer().apply { put(a); rewind() }
        fun link(vs: String, fs: String): Int {
            fun shader(type: Int, src: String) = GLES20.glCreateShader(type).also { GLES20.glShaderSource(it, src); GLES20.glCompileShader(it) }
            return GLES20.glCreateProgram().also {
                GLES20.glAttachShader(it, shader(GLES20.GL_VERTEX_SHADER, vs))
                GLES20.glAttachShader(it, shader(GLES20.GL_FRAGMENT_SHADER, fs))
                GLES20.glLinkProgram(it)
            }
        }
    }
}
```

Two things to check while wiring this in:
- ARCore's `acquireDepthImage16Bits` gives millimetres in the 16 bits, matching cave-depth's format.
- Its depth image is aligned with the CPU camera image whose intrinsics `imageIntrinsics` gives, scaled here to the depth size.

The video is 1280×720 (16:9). If the camera image ARCore uses is 4:3, the depth covers a wider picture than the clip. Then set `video_width`/`video_height` in the header to the ARCore image's own size (`k.imageDimensions`), and map clip pixels with the 16:9 crop. Measure the crop by hand in Task 13 by tapping a known point at the picture's edges, and record the finding in the code's comment.

- [ ] **Step 3: Try depth first.** In `ClipCameraPlugin.kt`, change `record` to open the depth recorder, and send its "cannot" on to the CameraX recorder:

```kotlin
    @Command
    fun record(invoke: Invoke) {
        val a = invoke.parseArgs(RecordArgs::class.java)
        val i = Intent(activity, DepthRecordActivity::class.java).putExtra("current", a.current).putExtra("forward", a.forward).putExtra("rear", a.rear)
        startActivityForResult(invoke, i, "recordedWithDepth")
    }

    @ActivityCallback
    fun recordedWithDepth(invoke: Invoke, result: ActivityResult) {
        if (result.resultCode == Activity.RESULT_FIRST_USER) {
            // no ARCore depth here: the CameraX recorder (and, after it, the camera app)
            startActivityForResult(invoke, Intent(activity, ClipRecordActivity::class.java), "recorded")
            return
        }
        recorded(invoke, result)
    }
```

In `recorded`'s `RESULT_OK` branch add `out.put("depth_path", data?.getStringExtra("depth_path"))`.

- [ ] **Step 3b: AprilTag through the NDK, and the card finder.**

The plugin's `RecordArgs` (add beside the class in `ClipCameraPlugin.kt`):

```kotlin
@app.tauri.annotation.InvokeArg
class RecordArgs {
    var current: String = ""
    var forward: String = ""
    var rear: String = ""
}
```

`android/src/main/cpp/CMakeLists.txt`, building Capture's vendored AprilTag (`apps/station-cards`, Task 9) unmodified:

```cmake
cmake_minimum_required(VERSION 3.22)
project(cardfinder C)
# AprilTag (BSD-2), the same vendored copy CaveCAD Capture uses: apps/station-cards/Sources/CAprilTag
set(AT ${CMAKE_CURRENT_SOURCE_DIR}/../../../../../../../../station-cards/Sources/CAprilTag)
file(GLOB AT_SRC ${AT}/*.c ${AT}/common/*.c)
add_library(cardfinder SHARED apriltag_jni.c ${AT_SRC})
target_include_directories(cardfinder PRIVATE ${AT})
target_compile_options(cardfinder PRIVATE -w -O2)
target_link_libraries(cardfinder m)
```

`android/src/main/cpp/apriltag_jni.c`:

```c
// The station cards (AprilTag tag16h5, exact reads only) for CaveCAD's Android clip recorder: the same detector settings
// as Capture's CardDetector. Gives 13 floats per detection: id, hamming, decision margin, centre x, y, then the four
// corners x, y in the detector's order, in image pixels.
#include <jni.h>
#include <stdlib.h>
#include "apriltag.h"
#include "tag16h5.h"
#include "common/image_u8.h"

static apriltag_detector_t *td = NULL;
static apriltag_family_t *tf = NULL;

JNIEXPORT jfloatArray JNICALL Java_app_cavecad_clipcamera_CardFinder_detect(JNIEnv *env, jclass cls, jbyteArray grey, jint w, jint h) {
    if (!td) {
        tf = tag16h5_create();
        td = apriltag_detector_create();
        apriltag_detector_add_family_bits(td, tf, 0);
        td->quad_decimate = 1.0f;
        td->nthreads = 2;
        td->refine_edges = 1;
    }
    jbyte *px = (*env)->GetByteArrayElements(env, grey, NULL);
    image_u8_t im = {.width = w, .height = h, .stride = w, .buf = (uint8_t *)px};
    zarray_t *dets = apriltag_detector_detect(td, &im);
    int n = zarray_size(dets);
    float *buf = malloc(sizeof(float) * 13 * (n > 0 ? n : 1));
    for (int i = 0; i < n; i++) {
        apriltag_detection_t *d;
        zarray_get(dets, i, &d);
        float *o = buf + i * 13;
        o[0] = d->id; o[1] = d->hamming; o[2] = d->decision_margin; o[3] = d->c[0]; o[4] = d->c[1];
        for (int k = 0; k < 4; k++) { o[5 + 2 * k] = d->p[k][0]; o[6 + 2 * k] = d->p[k][1]; }
    }
    jfloatArray out = (*env)->NewFloatArray(env, n * 13);
    (*env)->SetFloatArrayRegion(env, out, 0, n * 13, buf);
    free(buf);
    apriltag_detections_destroy(dets);
    (*env)->ReleaseByteArrayElements(env, grey, px, JNI_ABORT);
    return out;
}
```

In `android/build.gradle.kts`, inside `android { }` add:

```kotlin
    ndkVersion = "26.3.11579264" // pinned
    externalNativeBuild { cmake { path = file("src/main/cpp/CMakeLists.txt"); version = "3.22.1" } }
```

`android/src/main/java/CardFinder.kt`:

```kotlin
// Capture's station cards on Android (estimated): the AprilTag detector through the NDK (apriltag_jni.c), each exact
// read with a decision margin of 50 or more accepted as CURRENT, FORWARD or REAR. A card's distance comes from its
// printed glyph (GLYPH_SIDE_M, as Capture's StationCard.glyphSide) and the camera's focal length; its place in ARCore's
// world from the camera's pose. Sightings are summarised as cave_capture's CardSeen (median point, spread), and a card
// is accepted once STEADY_SECONDS of good sightings have gone by (as StationCards' CardSteady).
package app.cavecad.clipcamera

import android.content.Context
import android.graphics.Canvas
import android.graphics.Color
import android.graphics.Paint
import android.view.View
import com.google.ar.core.Coordinates2d
import com.google.ar.core.Frame
import com.google.ar.core.Pose

object CardFinder {
    init { System.loadLibrary("cardfinder") }

    @JvmStatic external fun detect(grey: ByteArray, w: Int, h: Int): FloatArray

    const val CURRENT = 2
    const val FORWARD = 12
    const val REAR = 26
    val WORDS = mapOf(CURRENT to "CURRENT", FORWARD to "FORWARD", REAR to "REAR")
    /** The printed glyph's black square, edge to edge, metres (Capture's StationCard.glyphSide). */
    const val GLYPH_SIDE_M = 0.0762
    /** A read below this decision margin is not a card (Capture's StationCard.minMargin). */
    const val MIN_MARGIN = 50.0
    /** Seconds of good sightings that accept a card (StationCards' CardSteady.seconds). */
    const val STEADY_SECONDS = 0.5

    /** One card seen in one image: its id, image corners and centre, and its place in ARCore's world. */
    class Seen(val id: Int, val corners: FloatArray, val cx: Float, val cy: Float, val point: DoubleArray)

    /** The cards in an 8-bit image, placed by their printed size and the camera's pose (ARCore camera: y up, looking down -z). */
    fun find(grey: ByteArray, w: Int, h: Int, f: FloatArray, c: FloatArray, pose: Pose): List<Seen> {
        val raw = detect(grey, w, h)
        val out = ArrayList<Seen>()
        var i = 0
        while (i + 12 < raw.size) {
            val id = raw[i].toInt()
            if (raw[i + 1].toInt() == 0 && raw[i + 2] >= MIN_MARGIN && WORDS.containsKey(id)) {
                val p = FloatArray(8) { raw[i + 5 + it] }
                var side = 0.0
                for (k in 0 until 4) {
                    side += Math.hypot((p[(2 * k + 2) % 8] - p[2 * k]).toDouble(), (p[(2 * k + 3) % 8] - p[2 * k + 1]).toDouble()) / 4
                }
                if (side > 4) {
                    val range = f[0] * GLYPH_SIDE_M / side
                    val dx = (raw[i + 3] - c[0]) / f[0]
                    val dy = -(raw[i + 4] - c[1]) / f[1]
                    val n = Math.sqrt((dx * dx + dy * dy + 1).toDouble())
                    val local = floatArrayOf((dx / n * range).toFloat(), (dy / n * range).toFloat(), (-1 / n * range).toFloat())
                    val world = pose.transformPoint(local)
                    out.add(Seen(id, p, raw[i + 3], raw[i + 4], doubleArrayOf(world[0].toDouble(), world[1].toDouble(), world[2].toDouble())))
                }
            }
            i += 13
        }
        return out
    }

    /** Every card's sightings during the clip: its CardSeen summary and when it was accepted. */
    class Tracker {
        private val seen = HashMap<Int, ArrayList<Pair<Double, DoubleArray>>>()
        val accepted = HashMap<Int, Double>()

        fun add(s: Seen, t: Double) {
            val list = seen.getOrPut(s.id) { ArrayList() }
            list.add(t to s.point)
            val times = list.map { it.first }
            if (!accepted.containsKey(s.id) && times.size >= 3 && times.max() - times.min() >= STEADY_SECONDS) accepted[s.id] = t
        }

        private fun median(v: List<Double>): Double = v.sorted()[v.size / 2]

        /** The header's `cards`: cave_capture CardSeen JSON (median point, spread), accepted cards only. */
        fun cardsJson(): String = seen.filterKeys { accepted.containsKey(it) }.entries.sortedBy { it.key }.joinToString(",", "[", "]") { (id, list) ->
            val m = DoubleArray(3) { k -> median(list.map { it.second[k] }) }
            val spread = list.maxOf { Math.sqrt((0 until 3).sumOf { k -> (it.second[k] - m[k]) * (it.second[k] - m[k]) }) }
            "{\"id\":$id,\"word\":\"${WORDS[id]}\",\"point\":[${m[0]},${m[1]},${m[2]}],\"corners\":[],\"sightings\":${list.size},\"spread_m\":$spread}"
        }

        /** The header's `card_times`: when each card was accepted. */
        fun timesJson(): String = accepted.entries.sortedBy { it.key }.joinToString(",", "[", "]") { "[${it.key},${it.value}]" }
    }

    /** The recording screen's card outlines (yellow steadying, green ✓ accepted) and the missing-card hint. */
    class Overlay(context: Context) : View(context) {
        private val paint = Paint().apply { style = Paint.Style.STROKE; strokeWidth = 6f }
        private val text = Paint().apply { textSize = 40f; color = Color.WHITE; isAntiAlias = true }
        private var boxes: List<Pair<FloatArray, String>> = emptyList()
        private var hint: List<String> = emptyList()

        fun show(found: List<Seen>, frame: Frame, cards: Tracker, labels: Map<Int, String>) {
            val accepted = cards.accepted.keys
            boxes = found.map { s ->
                val view = FloatArray(8)
                frame.transformCoordinates2d(Coordinates2d.IMAGE_PIXELS, s.corners, Coordinates2d.VIEW, view)
                view to "${WORDS[s.id]} · ${labels[s.id] ?: ""}${if (accepted.contains(s.id)) " ✓" else ""}"
            }
            hint = listOf(CURRENT, FORWARD, REAR).filter { !accepted.contains(it) && !labels[it].isNullOrEmpty() }
                .map { if (it == CURRENT) "CURRENT: show the card on ${labels[it]}" else "${WORDS[it]}: turn toward ${labels[it]}" }
            invalidate()
        }

        override fun onDraw(c: Canvas) {
            for ((v, label) in boxes) {
                paint.color = if (label.endsWith("✓")) Color.GREEN else Color.YELLOW
                for (k in 0 until 4) c.drawLine(v[2 * k], v[2 * k + 1], v[(2 * k + 2) % 8], v[(2 * k + 3) % 8], paint)
                c.drawText(label, v[0], v[1] - 12, text)
            }
            hint.forEachIndexed { i, line -> c.drawText(line, 32f, height - 260f + i * 48, text) }
        }
    }
}
```

The recorder's place for the cards is estimated, like its depth: the clip's header says `source: "estimated"`, and the sheet's words show it.

- [ ] **Step 4: Build.** `cd apps/desktop && npx tauri android build --debug` → builds. If Gradle reports a duplicate class from ARCore and CameraX, keep both (they do not overlap) and check `./gradlew :app:dependencies` for a conflicting `androidx.core`.

- [ ] **Step 5: Commit.**

```bash
git add apps/desktop/src-tauri/plugins/tauri-plugin-clip-camera/android
git commit -m "Android: ARCore depth recorder (Shared Camera, 1280x720, sound, 30 s) writes estimated depth" -m "Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>"
```

---

### Task 12: Depth points in 3D, the Map, the Profile and the Cross Section

**Goal:** Every card-placed clip's depth points show in 3D at rest, like LiDAR shots. They are coloured by distance from the camera (viridis), thinned by default (seeded, so stable) and shown in full when zoomed close.

While a clip plays in the desktop Photos panel:
- its points fill in, in time with the clip, as the camera's view passes over them;
- the camera is drawn as a short wire pyramid and a long faint cone;
- the phone's path (grey line, start dot) shows for that clip only.

Before the first card is accepted, the points are placed by the compass and faint. When the first card is accepted they snap (eased over about 0.6 s) onto the card placement and lock to the survey.

The Profile and the Cross Section show the same points as outline dots. One Map-menu switch, "Clip depth points", hides them all, and everything is screen-only: never printed or exported (Task 4's cave-wasm test).

**Files:**
- Modify: `apps/web/src/lib/depth-view.ts`, `apps/web/tests/depthview.check.ts` (`snapEase`, `zoomKeep`, `profileDots`, `sectionDots`)
- Modify: `crates/cave-wasm/src/photos.rs` (`passage_bearing_at`), `apps/web/src/lib/engine.ts`, `apps/web/src/lib/readonly.ts`
- Create: `apps/web/src/lib/clip-clouds.svelte.ts`
- Modify: `apps/web/src/lib/photos.svelte.ts` (`playing` gains `t`), `apps/web/src/panels/PhotosPanel.svelte` (`onaim` passes the time)
- Modify: `apps/web/src/lib/viewport/cave-view.ts` (`setClipClouds`, `setClipPlayback`, `setShowClipPoints`)
- Modify: `apps/web/src/components/Viewport3D.svelte` (feed them; Map menu switch)
- Modify: `apps/web/src/panels/ProfilePanel.svelte`, `apps/web/src/panels/SectionPanel.svelte` (outline dots)
- Test: `apps/web/tests/depthview.check.ts`, `cargo test -p cave-wasm photos::`

**Acceptance Criteria:**
- [ ] `snapEase` is 0 before the first card, 0.5 halfway through 0.6 s, and 1 after.
- [ ] `zoomKeep` gives 0.15 until the view is close (more than 60 px per metre at the clip), then 1.
- [ ] `profileDots` puts points along the passage bearing (tilt only, straight up and down, at a pitch with no bearing).
- [ ] `sectionDots` keeps a 1 m slice across the passage.
- [ ] In 3D, every card-placed clip's cloud shows at rest in distance colours, thinned, and in full when zoomed close.
- [ ] Playing a clip in the Photos panel shows its points filling in, the wire pyramid and faint cone at the camera, and its path. The cloud is faint until the first card's time, then eases onto the survey in about 0.6 s.
- [ ] The Profile and Cross Section show outline dots for the same clips. Map menu > Survey > "Clip depth points" hides all of it.
- [ ] `npm run test:depthview` passes; `npx svelte-check` 0 errors.

**Verify:** `export PATH=/opt/homebrew/opt/rustup/bin:$PATH && cargo test -p cave-wasm photos:: && cd apps/web && npm run test:depthview && npx svelte-check` → pass, `0 errors`

**Steps:**

- [ ] **Step 1: Failing checks.** Append to `apps/web/tests/depthview.check.ts` before `if (bad)`:

```ts
import { profileDots, sectionDots, snapEase, zoomKeep } from '../src/lib/depth-view.ts';
ok(snapEase(0.5, 1.0) === 0 && snapEase(1.3, 1.0) === 0.5 && snapEase(1.6, 1.0) === 1 && snapEase(3, null) === 1, 'the snap: none before the first card, eased over 0.6 s, done after');
ok(zoomKeep(20) === 0.15 && zoomKeep(80) === 1, 'thinned unless zoomed close');
const pts = new Float32Array([3, 0, -1, 2.5, /* 3 m east, 1 m down */ 0, 2, 0, 1.0 /* 2 m north */]);
const pd = profileDots(pts, 90, 10, 100);
ok(Math.abs(pd[0] - 13) < 1e-6 && Math.abs(pd[1] - 99) < 1e-6 && Math.abs(pd[2] - 10) < 1e-6, `along a passage running east (got ${Array.from(pd)})`);
const pitch = profileDots(pts, null, 10, 100);
ok(pitch[0] === 10 && pitch[2] === 10, 'a pitch: no bearing, the dots straight up and down at the station');
const sd = sectionDots(pts, 90);
ok(sd.length === 2 && Math.abs(sd[0] - -2) < 1e-6 && sd[1] === 0, `a 1 m slice across a passage running east: only the point 2 m to its left (got ${Array.from(sd)})`);
```

`npm run test:depthview` → FAIL.

- [ ] **Step 2: The pure pieces.** Append to `apps/web/src/lib/depth-view.ts`:

```ts
/** How far a clip's cloud has snapped from its compass placement onto its card placement at `t` seconds (0 to 1):
 *  eased over `dur` seconds from the first card's acceptance; 1 when there is no compass stage. */
export function snapEase(t: number, firstCard: number | null, dur = 0.6): number {
  if (firstCard === null) return 1;
  const k = Math.max(0, Math.min(1, (t - firstCard) / dur));
  return k * k * (3 - 2 * k);
}

/** The share of a clip's points to draw: thinned (15 %) until the view is close (60 px a metre at the clip), then all. */
export const zoomKeep = (pxPerMetre: number): number => (pxPerMetre > 60 ? 1 : 0.15);

const RAD = Math.PI / 180;
/** Points (x y z d, relative to the clip's station) as Profile positions (s, z per point): along the passage bearing
 *  `bearing` from the station's `s` and `z`. A station with no bearing (a pitch) puts them straight up and down. */
export function profileDots(xyzd: Float32Array, bearing: number | null, s: number, z: number): Float32Array {
  const n = Math.floor(xyzd.length / 4);
  const out = new Float32Array(n * 2);
  const [fx, fy] = bearing === null ? [0, 0] : [Math.sin(bearing * RAD), Math.cos(bearing * RAD)];
  for (let i = 0; i < n; i++) {
    out[i * 2] = s + xyzd[i * 4] * fx + xyzd[i * 4 + 1] * fy;
    out[i * 2 + 1] = z + xyzd[i * 4 + 2];
  }
  return out;
}

/** Points (x y z d, relative to the station) in the Cross Section at that station (across to the right, up), keeping
 *  only a 1 m slice along the passage. With no bearing, east is "across". */
export function sectionDots(xyzd: Float32Array, bearing: number | null, half = 0.5): Float32Array {
  const b = (bearing ?? 90) * RAD;
  const [fx, fy, rx, ry] = [Math.sin(b), Math.cos(b), Math.cos(b), -Math.sin(b)];
  const out: number[] = [];
  for (let i = 0; i + 3 < xyzd.length; i += 4) {
    const along = xyzd[i] * fx + xyzd[i + 1] * fy;
    if (Math.abs(along) > half) continue;
    out.push(xyzd[i] * rx + xyzd[i + 1] * ry, xyzd[i + 2]);
  }
  return new Float32Array(out);
}
```

Check the numbers. The passage runs east (90°), so forward is (1, 0) and right is (0, −1).
- The point 3 m east gives s = 10 + 3 = 13 and z = 100 − 1 = 99.
- The point 2 m north has along = 0, so it is in the slice. Its across value is 0·0 + 2·(−1) = −2 (to the left), at height 0.
- The east point has along = 3, so it is out of the slice.

Run `npm run test:depthview` → `depthview ok`.

- [ ] **Step 3: The passage bearing door.** In `crates/cave-wasm/src/photos.rs`:

```rust
/// The passage's true bearing at a station (its first leg's azimuth plus the declination), or NaN for a pitch or none.
#[wasm_bindgen]
pub fn passage_bearing_at(station: &str) -> f64 {
    DOC.with(|d| d.borrow().as_ref().zip(parse_id(station)).and_then(|(doc, s)| cave_photo::passage_bearing(doc, s)).unwrap_or(f64::NAN))
}
```

with a test in its tests: `open_pitfall(); let [(a, _), _] = two_stations(); assert!(passage_bearing_at(&a).is_finite() || passage_bearing_at(&a).is_nan()); assert!(passage_bearing_at("nope").is_nan());`.

In `engine.ts`, import it and add `passageBearing: (station: string): number | null => { const b = passage_bearing_at(station); return Number.isFinite(b) ? b : null; },`, then add `'passageBearing'` to `READS`.

- [ ] **Step 4: The playback time travels with the aim.**
  - In `photos.svelte.ts` change `playing` to `null as { id: string; heading: number | null; tilt: number | null; t: number } | null`.
  - In `PhotosPanel.svelte` make the handler `onaim={(h, t) => (photos.playing = { id: current.id, heading: h, tilt: t, t: bigVideo?.currentTime ?? 0 })}`.

- [ ] **Step 5: Which clouds.** Create `apps/web/src/lib/clip-clouds.svelte.ts`:

```ts
// Depth points of clips placed by their cards, for the 3D view and the Profile and Cross Section (screen only, never
// printed). At rest: every card-placed clip, thinned unless zoomed close. While a clip plays in the Photos panel: its
// points up to the playing time (they fill in as the camera's view passes), its path and the camera, and the snap from
// its compass placement (faint) onto its card placement when the first card is accepted.
import { cave } from './cave.svelte';
import { engine } from './engine';
import { photos } from './photos.svelte';
import { cloudColours } from './depth-view';

/** One clip's points, relative to its station (`origin`, survey metres), with colours by distance from the camera. */
export interface ClipCloud {
  id: string;
  station: string;
  label: string;
  origin: [number, number, number];
  points: Float32Array;
  colours: Float32Array;
  faint: boolean;
  firstCard: number | null;
}

const cache = new Map<string, ClipCloud>();

function cloudOf(id: string, upto: number, keep: number): ClipCloud | null {
  const place = photos.place[id];
  const p = photos.list.find((x) => x.id === id);
  if (!place?.origin || !p?.station) return null;
  const key = `${id}|${keep}|${Number.isFinite(upto) ? Math.floor(upto * 4) : 'all'}|${cave.version}`;
  const hit = cache.get(key);
  if (hit) return hit;
  const points = engine.clipCloud(id, upto, keep);
  const c: ClipCloud = { id, station: p.station, label: p.station_label, origin: place.origin, points, colours: cloudColours(points), faint: engine.clipCloudFaint(id), firstCard: place.first_card ?? null };
  if (cache.size > 64) cache.clear();
  cache.set(key, c);
  return c;
}

/** Every card-placed clip's cloud at rest (all of it), thinned to `keep`. */
export function restingClouds(keep: number): ClipCloud[] {
  void cave.version;
  return photos.list.filter((p) => photos.place[p.id]?.by_cards && p.id !== photos.playing?.id).flatMap((p) => cloudOf(p.id, Infinity, keep) ?? []);
}

/** The playing clip: its points so far, its path so far and where the camera is, or null. */
export function playingCloud(keep: number): { cloud: ClipCloud; path: Float32Array; t: number } | null {
  const play = photos.playing;
  if (!play || !photos.place[play.id]) return null;
  const cloud = cloudOf(play.id, play.t, keep);
  return cloud ? { cloud, path: engine.clipPath(play.id, play.t), t: play.t } : null;
}
```

- [ ] **Step 6: Drawing them in 3D.** In `apps/web/src/lib/viewport/cave-view.ts`:
  - Add a group beside `captureGroup`: `private clipGroup = new THREE.Group(); private showClipPoints = true;`.
  - In the constructor, after `this.scene.add(this.captureGroup);` add `this.scene.add(this.clipGroup);`.
  - Add the methods:

```ts
  // ---- depth points of station clips (screen only, never printed) ----

  /** The resting clouds: one THREE.Points each, coloured by distance from the camera, faint when compass-placed. */
  setClipClouds(list: { id: string; at: [number, number, number]; points: Float32Array; colours: Float32Array; faint: boolean }[]) {
    for (const c of [...this.clipGroup.children]) {
      if (c.name.startsWith('rest:')) {
        this.clipGroup.remove(c);
        (c as THREE.Points).geometry.dispose();
        ((c as THREE.Points).material as THREE.Material).dispose();
      }
    }
    for (const r of list) this.clipGroup.add(this.cloudObject(`rest:${r.id}`, r.at, r.points, r.colours, r.faint ? 0.3 : 0.85));
    this.clipGroup.visible = this.showClipPoints;
    this.requestRender();
  }

  private cloudObject(name: string, at: [number, number, number], xyzd: Float32Array, colours: Float32Array, opacity: number): THREE.Points {
    const n = Math.floor(xyzd.length / 4);
    const pos = new Float32Array(n * 3);
    for (let i = 0; i < n; i++) pos.set([xyzd[i * 4], xyzd[i * 4 + 1], xyzd[i * 4 + 2]], i * 3);
    const g = new THREE.BufferGeometry();
    g.setAttribute('position', new THREE.BufferAttribute(pos, 3));
    g.setAttribute('color', new THREE.BufferAttribute(colours, 3));
    g.computeBoundingSphere();
    const p = new THREE.Points(g, new THREE.PointsMaterial({ size: 2.5, sizeAttenuation: false, vertexColors: true, transparent: opacity < 1, opacity, depthWrite: opacity >= 0.8 }));
    p.name = name;
    p.position.set(at[0], at[1], at[2]);
    return p;
  }

  /** The playing clip: its points so far, its path (grey, a start dot), the camera as a short wire pyramid and a long faint
   *  cone along its true heading and tilt (half-widths in degrees), and the snap (0 compass … 1 cards). Null clears it. */
  setClipPlayback(p: null | { id: string; at: [number, number, number]; points: Float32Array; colours: Float32Array; faint: boolean; path: Float32Array; heading: number | null; tilt: number | null; half: [number, number]; snap: { yaw: number; shift: [number, number, number] } | null; k: number }) {
    for (const c of [...this.clipGroup.children]) {
      if (!c.name.startsWith('play:')) continue;
      this.clipGroup.remove(c);
      c.traverse((o) => {
        const m = o as THREE.Mesh;
        m.geometry?.dispose();
        (m.material as THREE.Material | undefined)?.dispose();
      });
    }
    if (p) {
      const holder = new THREE.Group();
      holder.name = 'play:holder';
      holder.position.set(p.at[0], p.at[1], p.at[2]);
      // before the first card: shown where the compass put it; eased onto the cards' place (k: 0 → 1)
      if (p.snap) {
        const u = 1 - p.k;
        holder.rotation.z = -p.snap.yaw * u;
        holder.position.add(new THREE.Vector3(-p.snap.shift[0] * u, -p.snap.shift[1] * u, -p.snap.shift[2] * u));
      }
      holder.add(this.cloudObject('play:points', [0, 0, 0], p.points, p.colours, p.faint || p.k < 1 ? 0.35 : 0.95));
      const n = Math.floor(p.path.length / 3);
      if (n >= 1) {
        const line = new THREE.Line(new THREE.BufferGeometry().setAttribute('position', new THREE.BufferAttribute(p.path, 3)), new THREE.LineBasicMaterial({ color: 0x8a8f98 }));
        holder.add(line);
        const dot = new THREE.Mesh(new THREE.SphereGeometry(0.06, 10, 8), new THREE.MeshBasicMaterial({ color: 0x8a8f98 }));
        dot.position.set(p.path[0], p.path[1], p.path[2]);
        holder.add(dot);
        if (p.heading !== null || p.tilt !== null) {
          const cam = new THREE.Vector3(p.path[(n - 1) * 3], p.path[(n - 1) * 3 + 1], p.path[(n - 1) * 3 + 2]);
          holder.add(this.cameraMarks(cam, p.heading ?? 0, p.tilt ?? 0, p.half));
        }
      }
      this.clipGroup.add(holder);
    }
    this.requestRender();
  }

  /** A short wire pyramid (0.5 m) and a long faint cone (6 m) from `at`, looking along true `heading` and `tilt`. */
  private cameraMarks(at: THREE.Vector3, heading: number, tilt: number, half: [number, number]): THREE.Group {
    const r = Math.PI / 180;
    const dir = (h: number, t: number) => new THREE.Vector3(Math.sin(h * r) * Math.cos(t * r), Math.cos(h * r) * Math.cos(t * r), Math.sin(t * r));
    const corners = [[-1, -1], [1, -1], [1, 1], [-1, 1]].map(([a, b]) => dir(heading + a * half[0], tilt + b * half[1]));
    const g = new THREE.Group();
    g.name = 'play:camera';
    const wire: number[] = [];
    const tip = (d: THREE.Vector3, len: number) => at.clone().addScaledVector(d, len);
    for (let i = 0; i < 4; i++) {
      const a = tip(corners[i], 0.5);
      const b = tip(corners[(i + 1) % 4], 0.5);
      wire.push(at.x, at.y, at.z, a.x, a.y, a.z, a.x, a.y, a.z, b.x, b.y, b.z);
    }
    g.add(new THREE.LineSegments(new THREE.BufferGeometry().setAttribute('position', new THREE.Float32BufferAttribute(wire, 3)), new THREE.LineBasicMaterial({ color: 0xe8590c })));
    const cone: number[] = [];
    for (let i = 0; i < 4; i++) {
      const a = tip(corners[i], 6);
      const b = tip(corners[(i + 1) % 4], 6);
      cone.push(at.x, at.y, at.z, a.x, a.y, a.z, b.x, b.y, b.z);
    }
    g.add(new THREE.Mesh(new THREE.BufferGeometry().setAttribute('position', new THREE.Float32BufferAttribute(cone, 3)), new THREE.MeshBasicMaterial({ color: 0xe8590c, transparent: true, opacity: 0.1, side: THREE.DoubleSide, depthWrite: false })));
    return g;
  }

  /** Map menu > Survey > Clip depth points. */
  setShowClipPoints(on: boolean) {
    this.showClipPoints = on;
    this.clipGroup.visible = on;
    this.requestRender();
  }
```

  The playback points and path come relative to the clip's station in the card placement. While `k < 1`, the holder's inverse snap shows them where the compass put them.

- [ ] **Step 7: Feeding the 3D view.** In `Viewport3D.svelte`:
  - Import `{ playingCloud, restingClouds } from '../lib/clip-clouds.svelte'`, `{ snapEase, zoomKeep } from '../lib/depth-view'` and `{ lens } from '../lib/photo-directions.svelte'`.
  - Add:

```ts
  // Depth points of station clips: every card-placed clip at rest, the playing one filling in with its camera and path.
  // Thinned until zoomed close. Map menu > Survey > Clip depth points hides them (and the Profile's and Section's dots).
  let clipKeep = $state(0.15);
  const snaps = new Map<string, { yaw: number; shift: [number, number, number] } | null>();
  $effect(() => {
    void photos.list;
    void photos.place;
    const on = option('showClipPoints', true);
    const keep = clipKeep;
    const ready = loaded;
    untrack(() => {
      if (!view || !ready) return;
      view.setShowClipPoints(on);
      view.setClipClouds(on ? restingClouds(keep).map((c) => ({ id: c.id, at: c.origin, points: c.points, colours: c.colours, faint: c.faint })) : []);
    });
  });
  $effect(() => {
    const play = photos.playing;
    const on = option('showClipPoints', true);
    const keep = clipKeep;
    untrack(() => {
      if (!view) return;
      const pc = on && play ? playingCloud(keep) : null;
      if (!pc || !play) return view.setClipPlayback(null);
      if (!snaps.has(play.id)) snaps.set(play.id, engine.clipSnap(play.id));
      const half = lens();
      view.setClipPlayback({
        id: play.id, at: pc.cloud.origin, points: pc.cloud.points, colours: pc.cloud.colours, faint: pc.cloud.faint, path: pc.path,
        heading: play.heading, tilt: play.tilt, half: [half.h, half.v], snap: snaps.get(play.id) ?? null, k: snapEase(pc.t, pc.cloud.firstCard),
      });
    });
  });
```

  - In the `v.onRender = (camera, target) => { … }` handler add, after its existing lines: `const near = view?.pixelsPerMetreAt([target.x, target.y, target.z]) ?? 0; const k = zoomKeep(near); if (k !== clipKeep) clipKeep = k;`.
  - In the Map menu's Survey group, after the Photos label, add:

```svelte
                <label title="The depth points of station clips placed by their cards: in 3D, and as dots in the Profile and Cross Section (screen only)"><input type="checkbox" checked={option('showClipPoints', true)} onchange={(e) => setOption('showClipPoints', e.currentTarget.checked)} /> Clip depth points</label>
```

- [ ] **Step 8: Dots in the Profile and the Cross Section.** In `ProfilePanel.svelte`:
  - Import `{ restingClouds, playingCloud } from '../lib/clip-clouds.svelte'` and `{ profileDots } from '../lib/depth-view'`.
  - Add `const clipDots = $derived.by(() => { void photos.playing; return option('showClipPoints', true) ? [...restingClouds(0.15), ...(playingCloud(0.15) ? [playingCloud(0.15)!.cloud] : [])] : []; });` and an effect `$effect(() => { void clipDots; untrack(schedule); });`. Import `photos` and `option` if not already.
  - Before `    psnap.draw(g);` add:

```ts
    // depth points of station clips as outline dots (screen only)
    g.fillStyle = 'rgba(232, 89, 12, 0.45)';
    for (const c of clipDots) {
      const st = band.stations.find((x) => x.label === c.label);
      if (!st) continue;
      const d = profileDots(c.points, engine.passageBearing(c.station), st.s, st.z);
      for (let i = 0; i + 1 < d.length; i += 2) {
        const [x, y] = toScreen(d[i], d[i + 1]);
        g.fillRect(x - 1, y - 1, 2, 2);
      }
    }
```

  In `SectionPanel.svelte`, likewise:
  - Import `sectionDots` and the cloud helpers, and add the same `clipDots` and effect.
  - After `drawStationMarker(g, cx, cy, fixedHere, 9);` (and the direction drawing) add:

```ts
    // depth points of the clips at this station, a 1 m slice across the passage, as outline dots (screen only)
    g.fillStyle = 'rgba(232, 89, 12, 0.45)';
    for (const c of clipDots) {
      if (c.station !== cave.station) continue;
      const d = sectionDots(c.points, engine.passageBearing(c.station));
      for (let i = 0; i + 1 < d.length; i += 2) {
        const [x, y] = toScreen(d[i], d[i + 1]);
        g.fillRect(x - 1, y - 1, 2, 2);
      }
    }
```

- [ ] **Step 9: Checks.** `export PATH=/opt/homebrew/opt/rustup/bin:$PATH && cargo test -p cave-wasm photos:: && cd apps/web && npm run test:depthview && npx svelte-check && npm test` → all pass, `0 errors`. In the dev server with a card-placed clip (from Task 13's phones, or a synthetic depth file as in Task 4's test), check:
  - the 3D cloud at rest;
  - zooming close shows more points;
  - playing in Photos: the points fill in, the camera pyramid and cone, the path, and the faint-then-snap at the first card's time;
  - the Profile and Section dots;
  - the Map menu switch.

- [ ] **Step 10: Commit.**

```bash
git add apps/web/src/lib/depth-view.ts apps/web/tests/depthview.check.ts crates/cave-wasm/src/photos.rs apps/web/src/lib/engine.ts apps/web/src/lib/readonly.ts apps/web/src/lib/clip-clouds.svelte.ts apps/web/src/lib/photos.svelte.ts apps/web/src/panels/PhotosPanel.svelte apps/web/src/lib/viewport/cave-view.ts apps/web/src/components/Viewport3D.svelte apps/web/src/panels/ProfilePanel.svelte apps/web/src/panels/SectionPanel.svelte
git commit -m "Clip depth points in 3D (distance colours, thinned, snap at the first card), Profile and Section dots" -m "Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>"
```

---

### Task 13: By hand on a LiDAR iPhone and an ARCore Android, at Pitfall Cave and Plumbline Pit

**Goal:** Depth clips placed by station cards work end to end on real phones: measurements are believable against a tape, cards place clips on the survey, the 3D and 2D views show the points, and every standing check passes.

**Files:**
- Test: whole repo (no file changes expected; fix forward in the owning task)

**Acceptance Criteria:**
- [ ] Standing checks pass:
  - `cargo fmt --check` per crate, clippy `-D warnings`, `cargo test`;
  - the wasm32 line with `-p cave-depth`;
  - `make_code_index.py --check`;
  - `npm test`, `npx svelte-check`, the server tests;
  - the desktop and plugin tests;
  - `swift test` in `apps/station-cards` and Capture's `xcodebuild test`;
  - the iOS and Android builds.
- [ ] LiDAR iPhone, Pitfall Cave, with the three cards on A3, A4, A5, standing at A4:
  - The recording screen outlines each card yellow, then green "CURRENT · A4 ✓" after about half a second, and the hint names a card not yet seen ("REAR: turn toward A3").
  - The clip is 960×720 with sound, ≤ 30 s, "Depth · LiDAR".
  - The sheet reads "Placed by cards: A4 (CURRENT), A5 (FORWARD), A3 (REAR) · cards agree within … cm".
  - Depth colour is a see-through tint, yellow near and purple far.
  - Two taps across the passage match a tape within the stated uncertainty.
- [ ] The CURRENT card's station wins: standing at A5 with the session still on A4, the sheet says "from the CURRENT card, you were at A4" and the photo lists under A5. Changing the station there keeps the person's choice.
- [ ] No cards: "Placed by compass at A6 (standing station): no station card seen." A card moved 0.6 m off its station is named and not used.
- [ ] Desktop after a sync:
  - The clip's cloud shows in 3D at rest in distance colours, lined up with the survey's walls. It is thinned, and in full when zoomed close.
  - Playing it in Photos fills the points in, with the camera pyramid and cone and the path.
  - Before the first card's time the points are faint and a little off; at it they ease onto the survey.
  - The Profile and Cross Section show the dots; the Map menu switch hides all of it; a printed sheet and a DXF show none.
- [ ] ARCore Android, same scene: "Depth · estimated" and "≈ … (estimated)". The cards (found by the NDK AprilTag) place the clip, with a wider agreement.
- [ ] Plumbline Pit, at a pitch head with CURRENT on the head and FORWARD at the bottom straight below:
  - On iOS (north-aligned) the clip is placed by shift, and a tap on the floor reads near the pitch's length.
  - On Android (no north) the sheet says the cards are straight above each other and it falls back to the compass.
  - No direction mark invents a bearing.
- [ ] A phone without depth records an ordinary clip: no Depth or Measure switch, no badge, no `.depth`.

**Verify:** `export PATH=/opt/homebrew/opt/rustup/bin:$PATH && cargo test && cd apps/web && npm test && npx svelte-check` → all pass, `0 errors`

**Steps:**

- [ ] **Step 1: Standing checks.**

```bash
export PATH=/opt/homebrew/opt/rustup/bin:$PATH
cargo fmt -p cave-doc -p cave-depth -p cave-photo -p cave-wasm --check
cargo clippy --all-targets -- -D warnings
cargo test
cargo build --target wasm32-unknown-unknown -p cave-id -p cave-store -p cave-log -p cave-geom -p cave-doc -p cave-survey -p cave-notebook -p cave-scans -p cave-pattern -p cave-snap -p cave-geo -p cave-oplog -p cave-lidar -p cave-shield -p cave-photo -p cave-depth
python3 tools/make_code_index.py --check
(cd apps/web && npm test && npx svelte-check)
(cd apps/server && npm test)
(cd apps/desktop/src-tauri && cargo test && cargo clippy --all-targets -- -D warnings)
(cd apps/desktop/src-tauri/plugins/tauri-plugin-clip-camera && cargo test)
(cd apps/station-cards && swift test)
(cd apps/capture-ios && ./rust/build-xcframework.sh && xcodegen generate && xcodebuild test -scheme CaveCADCapture -destination 'platform=iOS Simulator,name=iPhone 18 Pro' CODE_SIGNING_ALLOWED=NO)
(cd apps/desktop && npm run build:debug && npx tauri ios build --debug && npx tauri android build --debug)
```

- [ ] **Step 2: LiDAR iPhone, Pitfall Cave.**
  1. `cd apps/desktop && npx tauri ios dev` on a LiDAR iPhone. Open Pitfall Cave (own copy).
  2. Put the CURRENT, FORWARD and REAR cards (`apps/station-cards/cards`) on A4, A5 and A3, in a real passage or a corridor standing in for one.
  3. Stand at A4, Photo > Video. Watch the outlines turn green and the hint; record a 15-second pan.
  4. Check the sheet's placement lines, the badge, depth colour (see-through) and the Direction overlay (from the pose).
  5. Measure the passage width with two taps against a tape.
  6. Save as note "corridor".
  7. Record again at A5 with the session still on A4: check the CURRENT-card note and the station.
  8. Move FORWARD 0.6 m off A5 and record: check the dropped-card line. Remove all cards: check the compass line.

- [ ] **Step 3: ARCore Android.** Same scene, `npx tauri android dev` on an ARCore-depth phone. Check:
  - outlines and hints;
  - "Depth · estimated", "≈ … (estimated)";
  - placement by cards with a wider "agree within";
  - the width within ± of the tape.

- [ ] **Step 4: Plumbline Pit.** At a pitch head, CURRENT on the head station and FORWARD at the bottom straight below.
  - iPhone: placed by cards (shift), the floor tap ≈ the pitch length, Direction shows tilt only.
  - Android: "the cards are straight above each other, so the direction cannot be fixed", compass placement.

- [ ] **Step 5: Desktop.** Sync or Send the cave to the desktop (sync plan). Check:
  - the 3D clouds at rest, lined up with the walls;
  - zoom in for the full cloud;
  - play the A4 clip in Photos: the points fill in, the pyramid, cone and path, the faint-then-snap at the first card's time, and the Map, Profile and Section following;
  - the Profile and Section dots;
  - the Map menu switch hides them;
  - print a sheet and export a DXF: none of it there;
  - the measurement list "corridor width … (0:..)", recomputed; pick it and rename it on the ribbon.

- [ ] **Step 6: A phone without depth.** Record a clip: no Depth or Measure switch, no badge, no `.depth` file.

- [ ] **Step 7: Record the result.** No commit unless a fix was needed (in the owning task's files, message ending `Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>`).

---

## Self-review

| Spec Part G requirement / coordinator item | Task |
| --- | --- |
| Recording by CaveCAD's own Photo > Video, always when the phone can | 10 (iOS ARKit), 11 (Android ARCore) |
| iOS: LiDAR depth frames (~256×192) with the 720p clip, the lens values and per-frame pose (ARSession sceneDepth) | 10 (Deviations 1, 2) |
| Android: ARCore estimated depth during the recording, pinned ARCore, marked estimated | 11 (ARCore 1.44.0; Deviation 3) |
| `.depth` file: compressed 16-bit frames + times + lens header + source (+ poses, cards, card times, north, start camera) | 2 (format section; Deviation 4) |
| Package file checked like the clip; sync carries it; store-key kind `depth` for the sync plan | 5, 6 |
| Reader: depth at (frame, x, y), 3D distance between two picks with an uncertainty model; synthetic-frame tests | 2 (Deviation 10) |
| `Kind::ClipMeasure` with `MeasurePhoto`, `MeasureAt`, the two picks, `MeasureLabel`; convergence test; lock lines | 1, 4 |
| Picks stored, distance recomputed each time | 4, 8 |
| Depth colour: viridis yellow near / purple far, see-through tint, scale via `formatLength`, off by default, remembered per device | 5, 8 |
| Measure: one tap "2.1 m away", two taps "width 3.6 m", uncertainty, "≈ … (estimated)"; Save as note; panel list "chamber width 3.6 m (0:11)" | 5, 8 (Deviation 5) |
| Labels "Depth · LiDAR" / "Depth · estimated" in the sheet, full view and panel | 5, 6 |
| A new kind in the property registry (CLAUDE.md) | 7 (Deviation 6) |
| Placed by station cards: Capture's CardDetector/CardTracking moved into shared code, Capture's tests still passing | 9 (Deviation 8) |
| iOS recorder runs an ARSession (sceneDepth + per-frame pose) and reuses the shared detector | 10 |
| Android AprilTag detector (pinned: the vendored C library through the NDK, NDK pinned) with ARCore pose and the printed card size, marked estimated | 11 (Deviation 8) |
| Clip header lists cards in `cave_capture::CardSeen` form; placement reuses `cave_capture` fits; id-first matching | 2, 3 |
| Placement derived, never stored; a station override stored like LiDAR's (`PhotoStationChosen`) | 1, 3, 4 |
| CURRENT card's station wins, with the sheet note; fallbacks and messages (no card, disagreeing card, no north) | 3, 5, 6 (Deviation 7) |
| Rust tests placing a synthetic clip from cards, incl. Plumbline Pit | 3, 4 |
| Direction from tracked pose when placed; compass track as fallback | 4 (`clip_pose_track`), 6 |
| Card accepted after ~0.5 s of good sightings (yellow → green ✓), a named constant with a test | 9 (`CardSteady`), 10, 11 (`STEADY_SECONDS`) |
| Missing-card hint on the recording screen ("REAR: turn toward A3") | 10, 11 (`station_neighbours`) |
| Playback: Map and 3D fill with depth points as the camera passes, faint until the first card, then locked (eased ~0.6 s) | 4 (`clip_cloud`, `clip_snap`), 12 (`snapEase`; Deviation 9) |
| Points coloured by distance from the camera (viridis) | 2, 5 (`cloudColours`), 12 |
| Every card-placed clip's cloud in 3D at rest; one Map-menu switch hides it and the 2D outline dots | 12 |
| Outline dots in Map, Profile and Cross Section | 12 (`profileDots`, `sectionDots`) |
| Phone path for the selected (playing) clip only | 12 |
| Playback camera: short wire pyramid plus long faint cone | 12 |
| Thinned by default (deterministic, seeded), in full when zoomed close; a thinning test | 2 (`thin_keep` test), 12 (`zoomKeep`) |
| Screen only: never printed, PDF or DXF (export check) | 4 (cave-wasm test) |
| By hand on a LiDAR iPhone and an ARCore Android at Pitfall Cave and Plumbline Pit | 13 |
| Standing checks (fmt, clippy, tests, wasm32 with the new crate, code index, svelte-check, Swift package and Capture tests, desktop and phone builds) | each task; 13 |
