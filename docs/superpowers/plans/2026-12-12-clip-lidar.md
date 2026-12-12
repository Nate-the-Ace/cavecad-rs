# Clip LiDAR Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers-extended-cc:subagent-driven-development (recommended) or superpowers-extended-cc:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Station video clips with depth are the cave's LiDAR: shown in the 3D view, Profile and Section (card-placed and compass-placed), with walls taken from all clips at a station on request (snap guides plus Make wall lines, also as guides in the phone sketchpad), and CaveCAD Capture removed everywhere.

**Architecture:** The card-placement code clips need moves from `cave-capture` into `cave-depth`; the rest of `cave-capture`, `cave-lidar` and every Capture link go. A new wasm32-safe core crate, `crates/cave-cloudwalls`, turns a merged station cloud into plan, profile and section polylines (pure, deterministic). `cave-wasm` gets one door per view. The web app draws guides, feeds them to snap, and makes wall lines through the existing per-panel edit doors; the phone sketchpad gets plan guides.

**Tech Stack:** Rust 2024, wasm-bindgen, Svelte 5, three.js, Tauri 2 (iOS/Android), Node server (apps/server).

**User decisions (already made):** see "Decisions" in `docs/superpowers/specs/2026-12-12-clip-lidar-design.md` (Nathan, 2026-12-12): compass clips shown paler; guides + Make wall lines; Plan, Profile, Section; 1.0 m / 0.3 m defaults; all clips at a station merged; phone sketchpad guides too; old Capture data carried silently; server route removed, stored captures kept; Capture app source deleted, cards moved.

Order: 1 → 2 → 3 → 4 → 5 → 6 → 7 → 8 → 9. Task 7 (removal) touches different files from 3–6 and may run beside them once Task 1 is done.

---

### Task 1: Move the card-placement code into cave-depth

**Goal:** Clips no longer depend on `cave-capture`.

**Files:** `crates/cave-capture/src/{frame,chain,stations,thin}.rs` (parts used by clips) → `crates/cave-depth/src/cards/…`; `CardSeen` (`cave-capture/src/bundle.rs:39`) → `cave-depth`; callers `crates/cave-depth/src/lib.rs:68`, `crates/cave-photo/src/place.rs:14-35`, `crates/cave-wasm/src/depth.rs:166-280`; `cave-photo/src/place.rs:18` `CARD_*` constants (from `cave-lidar`) → `cave-depth`.

**Acceptance Criteria:**
- [ ] `cave-depth`, `cave-photo`, `cave-wasm` build without `cave-capture`/`cave-lidar` in their `Cargo.toml`.
- [ ] A depth file written before the move reads the same after it (test with a checked-in `.depth` fixture or one built by the old code in the test): `cards` JSON byte-identical.
- [ ] All existing cave-depth / cave-photo / cave-wasm clip tests pass unchanged.

**Verify:** `cargo test -p cave-depth -p cave-photo -p cave-wasm`; wasm32 build line.

### Task 2: Compass-placed clips show as LiDAR

**Goal:** `clip_cloud` returns points for compass-placed clips too, and the web draws them paler.

**Files:** `crates/cave-wasm/src/depth.rs` (`clip_cloud` ~194, `clip_cloud_faint` ~220); `apps/web/src/lib/clip-clouds.svelte.ts`; `viewport/cave-view.ts` `setClipClouds` (~1385-1515); `lib/depth-view.ts` `profileDots`/`sectionDots`; the clip marker label ("placed by compass").

**Acceptance Criteria:**
- [ ] A compass-only clip's cloud is returned (placed by its compass pose at the station) with `faint: true`; a card-placed one as before.
- [ ] 3D, Profile and Section draw faint clouds at reduced opacity, labelled "placed by compass" where the clip is named.
- [ ] Plumbline Pit: a clip at a pitch station with no heading places without inventing a bearing (heading `None` → no cloud yaw guess; show nothing rather than a made-up direction, and say "no direction measured" on the marker).
- [ ] Tests for the door (Rust) and the web check for the opacity rule.

### Task 3: cave-cloudwalls crate (the cut)

**Goal:** Pure functions that turn station points into guides.

**Files:** create `crates/cave-cloudwalls` (wasm32-safe, `#![warn(missing_docs)]`); add to CLAUDE.md wasm32 line.

**API:**
```rust
pub struct Cut { pub height: f64, pub thickness: f64 }          // metres
pub struct Polyline { pub points: Vec<[f64; 2]>, pub closed: bool }
pub fn plan_walls(points: &[[f64; 3]], station: [f64; 3], cut: &Cut) -> Vec<Polyline>;   // survey x,y
pub fn profile_walls(points: &[[f64; 3]], station: [f64; 3], axis: [f64; 2], step: f64) -> Vec<Polyline>; // (along, z)
pub fn section_outline(points: &[[f64; 3]], station: [f64; 3], normal: [f64; 2], thickness: f64) -> Option<Polyline>; // (across, z)
```

**Acceptance Criteria:**
- [ ] Synthetic tube passage (points on an elliptic tube): plan gives two polylines within 5 cm of the true walls; profile gives floor and ceiling within 5 cm; section gives a closed outline within 5 cm.
- [ ] A vertical shaft (Plumbline Pit-like ring): plan gives one closed ring; nothing needs a bearing.
- [ ] Deterministic: same input order-independent (shuffle points → same output).
- [ ] Sparse/empty input gives empty output, never panics; NaN points ignored.
- [ ] `cargo build --target wasm32-unknown-unknown -p cave-cloudwalls`.

### Task 4: Engine doors for station walls

**Goal:** `cave-wasm` merges every clip at a station and returns guides per view.

**Files:** `crates/cave-wasm/src/depth.rs` (or new `cloudwalls.rs`), `lib.rs` doors, `apps/web/src/lib/engine.ts` wrappers and types, `lib/readonly.ts` (reads).

**Doors:** `station_clip_walls(station_id, height, thickness, views_json) -> {plan: Polyline[], profile: Polyline[], section: Polyline|null, clips: n, faint: n}` — merged cloud of all clips tied to the station (card and compass), in survey coordinates; profile along the profile axis the Profile panel uses for that station (`profile_axes`/`profile_frames`), section across the passage at that station as the Section panel does.

**Acceptance Criteria:** door tests with two clips at one station (merged), a station with no clips (empty), Plumbline Pit pitch station (no bearing invented).

### Task 5: Walls from clips on desktop and web

**Goal:** The contextual ribbon tab, guides in Map/Profile/Section, snap, Make wall lines.

**Files:** `lib/commands.ts` (`optionsFor` the new command `clipWalls`), `lib/function-catalog.ts` + `lib/run-function.ts` (function with a permanent id), `components/` the 3D view's clip context menu (`Viewport3D.svelte`), `viewport/cave-view.ts` (guide drawing, snap candidates through `cave-snap` — guides are "things in view"), `ProfilePanel.svelte`, `SectionPanel.svelte`, `lib/snap-pane.ts`, `LengthField` for the two lengths, `formatLength` for any shown length.

**Acceptance Criteria:**
- [ ] Right-click a clip cloud or marker → "Walls from clips at <station>…" opens the tab; Done and Escape close it.
- [ ] Guides draw dashed in Map (3D and Top), Profile, Section per the toggles; they update when height/thickness change.
- [ ] Every pick in those views snaps to guides while the tab is open or "Snap to guides" is on.
- [ ] Make wall lines: Map lines of kind `wall`, profile and section sketch strokes; each panel one undo step under its own scope; result line counts them.
- [ ] Ribbon height unchanged (fits `--ribbon-body`).
- [ ] Checked in the browser on Pitfall Cave and Plumbline Pit with a clip that has depth (use a fixture depth file or the self-test clip).

### Task 6: Phone sketchpad guides

**Goal:** The in-cave sketchpad shows the standing station's plan guides and snaps to them.

**Files:** `crates/cave-sketch` (guides as snap targets if snapping is there), the phone sketchpad component(s) (`components/Phone*Sketch*`, `lib/snap-pane.ts`), the sketchpad settings sheet (switch + two `LengthField`s, saved per person like other sketch settings).

**Acceptance Criteria:** guides visible and snapped to in the sketchpad on the phone layout; switch off hides them; checked in the iOS simulator app (never Safari).

### Task 7: Remove CaveCAD Capture

**Goal:** Nothing of Capture remains except carried data.

**Files (from the code map):**
- Engine: delete `crates/cave-lidar`; delete capture-only `cave-capture` (bundle, passes, shared, place, slice) and the crate itself once Task 1 moved the rest; `cave-wasm` `capture_stations*` and `profile_axes` if only Capture used it (check Task 4 first — keep if walls use it); `cave-folder` keeps `LIDAR` (carried files); `cave-voice`, `cave-sqlite` tests: take `label_key`/`survey_order` from `cave-survey`; `cave-fold` LidarShot rebinding: keep it working without `cave-lidar` (old data) or drop the rebinding and its test (decide by whether it needs `cave-lidar`; old LidarShots are never shown).
- `cave-doc`: keep `Kind::LidarShot` and the 10 fields; mark docs "retired: CaveCAD Capture, kept so old caves read".
- Web: delete `lib/capture-shots.svelte.ts`, `capture-share.svelte.ts`, `capture-pure.ts`, `tests/captureshots.check.ts`, package.json script; `desktop.ts` capture calls; `engine.ts`/`readonly.ts` entries; `App.svelte`, `Viewport3D.svelte` LiDAR rooms menu and "Link Capture shots…", `ProfilePanel.svelte`/`SectionPanel.svelte` Capture walls; `cave-view.ts` `setCaptureRooms`/`setCaptureWalls` (or reuse for clip guides in Task 5 — coordinate); texts in `Ribbon.svelte:94`, `BringInWindow.svelte:241`, `NewCave.svelte:146`, `handoff.ts:327` KIND_WORDS, handbook `bring-cave-in.md:36`. Keep `handoff.ts:124` and `local-pages.ts:77` acceptance of `lidar/` files (carried).
- Desktop/mobile: delete `src-tauri/src/capture.rs`, its `lib.rs` lines and Cargo deps, `plugins/tauri-plugin-capture-link`; `files.rs`/`cavefolder.rs` `write_lidar` only if nothing writes `lidar/` (sync writes carried files — keep if used); remove the shared keychain group from `project.yml` and the `.entitlements` (note: another session had an uncommitted edit there — check `git status` in `.claude/worktrees/photos-main` and coordinate), `Info.ios.plist` comment. Keep the `cavecad` scheme.
- Apps: delete `apps/capture-ios`; move `apps/capture-ios/cards/` to `apps/station-cards/cards/` and fix references; `hardware/osmo-wedge/make_wedge.py` wording.
- Server: remove `src/captures.ts`, `api.ts` routes, `CAPTURES.md`, `tests/captures.test.ts`; keep the `cave_captures` table and its rows (no migration that drops data); web `account/StorageSection.svelte` "LiDAR captures" line.
- Docs: CLAUDE.md (Capture sentence; wasm line drops `-p cave-lidar`), DESIGN.md mentions, IN-CAVE-ROADMAP, a note at the top of the Capture specs/plans ("Retired 2026-12-12: CaveCAD Capture removed; see 2026-12-12-clip-lidar-design.md"), regenerate CODE-INDEX.

**Acceptance Criteria:**
- [ ] `grep -ri "capture" --include=*.{rs,ts,svelte,swift,kt,json,toml,yml}` finds only: clip/camera capture words unrelated to the app, `capture-build.ts` (handbook recording), LidarShot carried-data docs.
- [ ] A cave holding LidarShot entities and `lidar/*.cvcap` files opens, syncs and saves with them intact (test in `cave-sqlite` or the handoff check).
- [ ] Desktop app and iOS/Android builds compile (`apps/desktop/src-tauri` cargo test + clippy; `tauri ios build` sim).
- [ ] Server tests pass.

### Task 8: Handbook page with its clip

**Goal:** "Walls from station clips" page (process page with animation), and the photos/clips page says clips are the LiDAR; recorded with `tools/handbook-clips.mjs`, page in `FREE_HANDBOOK`.

### Task 9: Index, checks, phone build

**Goal:** All hand checks (CLAUDE.md "CI is switched off" list, plus `apps/desktop/src-tauri` cargo test/clippy since desktop is touched), code index, then build and install on Nathan's iPhone with `tools/ipad-install.sh <team> <udid>`.
