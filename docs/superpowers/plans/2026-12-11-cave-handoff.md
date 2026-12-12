# Cave Handoff Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers-extended-cc:subagent-driven-development (recommended) or superpowers-extended-cc:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Phones, the desktop (and web) sync a cave through one file: phone with desktop, and phone with phone in the cave by AirDrop or Quick Share. "Sync to another device" on a phone and "Sync to phone…" on the desktop write the whole open cave as a sync file (`<Cave name> sync (from <device>).zip`); "Sync from another device" / "Sync from phone…", Open, or a drop on the window read one back: a cave already on the shelf is merged with nothing lost, a cave new to the device is added, and the files beside the cave (scans, photos, LiDAR shots, voice notes) come with it under the repair rule. The desktop app then offers to delete the sync file.

**Architecture:** The engine's merge (`cave-wasm/src/filelog.rs`) already refuses a file of another cave (`NOT_THIS_CAVE`, also when the open cave has no `cave_id` yet); a new test proves the round trip on it. A new browser-free module, `apps/web/src/lib/handoff.ts`, holds every rule: the `handoff.json` manifest, the sync file's name, how package paths map to page-store keys (through the photos plan's `scanStoreKey` / `scanPathOfKey` / `storeKind`), reading a sync file's parts out of a zip, the file plan (add / skip the same / keep both for scan pages) and the one result line; it is tested under node like `local-pages.ts`. A browser module, `apps/web/src/lib/handoff-flow.ts`, does the work: it builds the zip from the Project export's entries (no DXF) plus the files the page store keeps, hands it to the share sheet or a Save dialog, and on the way in finds the shelf cave by the file's `cave_id` (`Bundle.caveId`, now also noted on each shelf record), merges, writes the files, reopens the cave and (desktop app) offers to delete the sync file. Open reaches it through a seam in `files.ts`; the desktop app gains Save and Open dialogs for sync files, a safe delete, and writes package files into a cave's folder through the photos plan's `files::write_photo`, the voice notes plan's `files::write_audio` and a new `files::write_lidar`. The whole package is sent every time (incremental send is a later step).

**Tech Stack:** Rust 2024 (`crates/cave-wasm`, wasm-bindgen), Tauri 2 (`apps/desktop/src-tauri`, `tauri-plugin-dialog`), Svelte 5 + TypeScript (`apps/web`), sqlite-wasm through `cavedb.ts`, IndexedDB through `local-pages-idb.ts`, node `--experimental-strip-types` checks.

**Spec:** `docs/superpowers/specs/2026-12-11-photos-handoff-big-design.md`, Part B, Errors, Tests.

**Depends on the voice notes plan** (`docs/superpowers/plans/2026-12-11-voice-notes.md`): its Task 2 (`cave_folder::AUDIO`), Task 7 (the `audio` kind of `storeKind`) before Tasks 2, 6 and 7 here, and Task 8 (`files::write_audio`) before Task 5 here.

**Depends on the station photos plan** (`docs/superpowers/plans/2026-12-11-station-photos.md`): its Task 6 (`storeKind`, `scanStoreKey`, `scanPathOfKey` in `local-pages.ts`) before Tasks 2, 6 and 7 here (and so everything after them), and its Task 8 (`files::write_checked`, `files::write_photo`, `photo_file` in the desktop's `files.rs`) before Task 5 here.

**User decisions (already made):**
- File handoff first; Wi-Fi QR sync comes later, on the same merge.
- Two-way: both apps send and both bring in.
- The whole cave package travels (cave file plus scans, photos, LiDAR, voice notes), the whole of it every time.
- Free users and members both get it; nothing mentions member features.
- It is sync, never "a copy": phone Settings > Cave "Sync to another device" (send) and "Sync from another device" (bring in), for a desktop or another phone (AirDrop / Quick Share); desktop and web: "Sync to phone…" and "Sync from phone…", two buttons of their own in the Home tab's File group after "Save a copy" (not in the Import/Export menus). Dropping a sync file on the window and Open still bring it in. No text the person reads says "copy".
- The sync file is named `<Cave name> sync (from <device>).zip`.
- The result line: `Synced: 42 new changes and 3 photos from Nathan's iPhone`; nothing new: `Already in sync`; a cave new to this device: `Added Fingerprint Cave to your caves with 3 photos from Nathan's iPhone`. On the phone it ends `You can delete the sync file in Files.`
- After a sync: the one result line plus a **Details** link opening a short list of what came in: new, changed and removed stations and trips (with names, capped with "and N more"), shots, photos and clips, voice notes, sketches, the files written, any skipped files and clashes. Worked out from the ops the merge applied; nothing is stored.
- Same id, different contents: this device's file is kept and the skipped one is named (deviation 5).
- Clips count apart from photos ("1 clip"). A phone may free clips another device already holds (same hash, as that device's sync files listed them), asking first; it remembers on the device (not in the cave) what it freed and who holds it, shows "On Nathan's Mac" for a freed clip, never brings a freed clip back by sync until "Keep on this phone again", and its sync files list freed files as `freed` so the receiver neither expects them nor calls them missing.
- Remembering the last device synced with belongs to Part C (Wi-Fi sync), not here.
- Desktop app only: after a sync from a picked file goes through, it offers once to delete that file ("Delete the sync file?" Delete / Keep), using the path from its own open dialog; never offered in a browser.

## Deviations from spec

Read against the code on `feat/photos-handoff-big` rebased onto `origin/main` (commit `8f2a1c4`, on PR #83 `7f0f908`), and the station photos plan:

1. **Shelf records do not say which cave their file is.** A record's id is not the cave's `cave_id` (a cave opened from a file keeps the file's id under a new record id), and nothing on `ShelfRecord` notes the file's id, so "the cave on the shelf with this `cave_id`" cannot be looked up today. Task 3 adds `ShelfRecord.caveId`, noted on every save from `engine.caveId()` and read once from `imageOf(...).caveId` for older records.
2. **The desktop app has no Save or Open dialog for sync files and no way to delete one**, and `write_scan` refuses anything that is not a picture or PDF. Task 5 adds `pick_save_target` / `write_saved`, `pick_sync_file` / `read_sync_file` / `offer_delete_sync_file` (the page never names a path) and `write_package` (scans/, images/ or lidar/ of a cave's folder, never replacing anything, through `files::write`, `files::write_photo` and a new `files::write_lidar`).
3. **Open also brings in a zip that holds a `handoff.json` for a cave not on the shelf** (not only one whose cave is already there): otherwise Open would open the cave but drop its photos and LiDAR files.
4. **A `handoff.json` that cannot be read, is from a newer CaveCAD, or names another cave:** the ops still merge (the `.cavecad` governs) and every file is skipped and named. Nothing unproven is written (repair rule). The spec does not cover this case.
5. **Keep both applies to scan pages only.** (Photos, LiDAR shots and voice notes alike.) The spec keeps both files when a path holds different bytes on each side, the incoming one renamed `name (from <device>).ext`. Under the photos plan's store-key rule a key's kind is its shape, so a renamed photo (`images/<id> (from Phone).jpg`) or LiDAR shot is no longer a photo or LiDAR key and nothing could show it. A photo, LiDAR shot or voice note whose id this device already keeps with different bytes is therefore not written: this device's file stays, and the incoming one is named in the result line (it is still in the sync file). Photos are kept as taken under unique ids, so this only happens to a damaged or hand-edited file.

**Store keys (from the photos plan, Task 6):** photos are kept at `images/<photo id>.<ext>`, LiDAR shots at `lidar/<shot id>.cvcap` and voice notes (spec Part F) at `audio/<note id>.<ext>` in the page store; a key's kind is decided by its shape (`storeKind`); scan pages keep their paths, except that a scan page whose own path has a photo or LiDAR shape is kept under the reserved `scans/` prefix (`scanStoreKey` / `scanPathOfKey`). `storePathOf('scans/x')` here returns `scanStoreKey(x)` and `packagePathOf` uses `scanPathOfKey`; nothing re-implements those rules: photos and clips (the photos plan, Task 6) and voice notes (the voice notes plan, `docs/superpowers/plans/2026-12-11-voice-notes.md`, Task 7) are kinds of `storeKind` there.

---

## File structure

| File | Change | Its one job |
| --- | --- | --- |
| `crates/cave-wasm/src/lib.rs` | modify | `check_issues` door (`cave_doc::validate` as JSON); `handoff_tests` (two devices, three teams in every order, repeats and older files, refusal); the merge itself is unchanged |
| `docs/CODE-INDEX.md` | regenerate | index after the new door |
| `apps/web/src/lib/handoff.ts` | create | pure rules: manifest, sync file name and device name, package path ↔ store key, reading a sync file, file plan, issue sentences, result line |
| `apps/web/tests/handoff.check.ts` | create | node checks of `handoff.ts` |
| `apps/web/package.json` | modify | `test:handoff`, added to `test` |
| `apps/web/src/lib/engine.ts` | modify | `mergeCopy` (count, or why not, and whether it is another cave); `checkIssues` |
| `apps/web/src/lib/readonly.ts` | modify | `mergeCopy`, `checkIssues` listed as reads (like `mergeImage`) |
| `apps/web/src/lib/shelf.svelte.ts` | modify | `ShelfRecord.caveId`, noted on every save; `caveIdOf`, `shelfCaveWithId` |
| `apps/web/src/lib/caves.ts` | modify | `openImageAsNew`: a synced-in cave on screen (through `openImage`), not yet on the shelf |
| `apps/web/src/lib/files.ts` | modify | `projectBase`, `projectZipEntries` (shared with Project export), `adoptSurfaceParts`, the Open seam `setSyncRouter` |
| `apps/desktop/src-tauri/src/files.rs` | modify | `write_lidar`; `delete_sync_file` (only a plain `.zip`/`.cavecad` file, never a link or folder) |
| `apps/desktop/src-tauri/src/cavefolder.rs` | modify | `write_package`: a file into the cave folder's scans/, images/, lidar/ or audio/ |
| `apps/desktop/src-tauri/src/lib.rs` | modify | `SaveTarget`, `SyncFile`; commands `pick_save_target`, `write_saved`, `pick_sync_file`, `read_sync_file`, `offer_delete_sync_file`, `write_package` |
| `apps/web/src/lib/desktop.ts` | modify | doors: `saveAsNative`, `pickSyncFileNative`, `readSyncFileNative`, `offerDeleteSyncFileNative`, `writePackageNative` |
| `apps/web/src/lib/handoff-flow.ts` | create | sync to a file (build, deliver) and sync from one (read, match, merge, files, reopen, result, delete offer), Open routing, window drop |
| `apps/web/src/components/Ribbon.svelte` | modify | Home > File: "Sync to phone…", "Sync from phone…" |
| `apps/web/src/components/SettingsCave.svelte` | modify | phone Settings > Cave: "Sync to another device", "Sync from another device" |
| `apps/web/src/App.svelte` | modify | window drop listener (also loads `handoff-flow.ts`, which plugs into Open); `<SyncDetails />` |
| `apps/web/src/lib/sync-result.svelte.ts` | create | the last sync's line and Details, for the screen |
| `apps/web/src/components/SyncDetails.svelte` | create | the bar with the line and a Details link, and the Details sheet |
| `apps/web/src/lib/sync-holdings.ts` | create | browser-free: what other devices hold (from sync manifests), clips this device may free, freed marks, `freed` manifest entries; device-local storage |
| `apps/web/tests/syncholdings.check.ts` | create | node checks of `sync-holdings.ts` |
| `apps/web/src/lib/station-table.ts` | modify | `sharedLabels`: labels two stations share |
| `apps/web/src/panels/StationsPanel.svelte` | modify | "shared name" badge on those stations |
| `apps/web/tests/stations.check.ts` | modify | check of `sharedLabels` |

**Ground rules for every task** (from `CLAUDE.md`):
- PATH first: `export PATH=/opt/homebrew/opt/rustup/bin:$PATH`.
- Format only touched crates: `cargo fmt -p cave-wasm` (never the whole workspace). The desktop crate is its own workspace: `cd apps/desktop/src-tauri && cargo fmt`.
- After changing a Rust public item: `python3 tools/make_code_index.py`, commit `docs/CODE-INDEX.md` with it.
- Always `git add` explicit paths. Commit messages end with `Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>`.
- Before each commit, the standing checks for what the task touches: Rust (`cargo fmt -p <crate> --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test -p <crate>`, the wasm32 build line, `python3 tools/make_code_index.py --check`), web (`cd apps/web && npx svelte-check` plus the task's `npm run test:*`), desktop (`cd apps/desktop/src-tauri && cargo test && cargo clippy --all-targets -- -D warnings`, and `cd apps/desktop && npm run build:debug`).
- No text the person reads says "copy" for a sync (only "Save a copy", which is another function, keeps it).

---

### Task 1: Sync convergence tests, the check_issues and merge_image_report doors

**Goal:** Tests prove sync on the merge as it is (`filelog::merge` already refuses another `cave_id` with `NOT_THIS_CAVE`, "that copy is a different cave"): two copies edited apart merge to the same cave either way; three copies (desktop, Team A, Team B, each with its own actor id) each edited and synced in every order give the same cave; the same sync file twice, or an older one, changes nothing; another cave's file changes nothing. A new door, `check_issues`, gives `cave_doc::validate`'s issues as JSON so a sync can show clashes (two teams' stations sharing a name, references to something deleted elsewhere). Another, `merge_image_report`, merges as `merge_image` and lists what the applied ops touched (kind, new / changed / removed, a station's or trip's name), for the sync's Details: derived from the ops, nothing stored.

**Files:**
- Read only: `crates/cave-wasm/src/filelog.rs` (`NOT_THIS_CAVE`, line 279), `crates/cave-doc/src/check.rs` (`Issue`, `validate`)
- Modify: `crates/cave-wasm/src/filelog.rs` (`merge`, lines 291-353: becomes `merge_report`, which also returns the ops it applied; `merge` wraps it)
- Modify: `crates/cave-wasm/src/lib.rs` (new `check_issues` and `merge_image_report` doors before `oplog_image_ops`, line 2919; new `handoff_tests` module at the end of the file, after line 4227)
- Regenerate: `docs/CODE-INDEX.md`
- Test: `crates/cave-wasm/src/lib.rs` (`mod handoff_tests`)

**Acceptance Criteria:**
- [ ] `merge_image` of an image with another `cave_id` returns exactly `error: that copy is a different cave` (`filelog::NOT_THIS_CAVE`), and `sync_snapshot()` is unchanged afterwards.
- [ ] Two devices: B into A and A into B give the same `sync_snapshot()` (sorted), `ok:2` and `ok:1`; merging again `ok:0`.
- [ ] Three teams (actors 2, 3, 4): all six orders give the same cave; bringing in a sync file already merged, or Team A's older one, returns `ok:0` and leaves the cave as it was.
- [ ] `check_issues()` reports the station name both teams used (`duplicateLabel`, 2 stations); it is `[]` with no cave open.
- [ ] `merge_image_report` merges as `merge_image` and gives `{"added":2,"touched":[{"kind":"Station","change":"changed","name":"T99",…}]}` for two changes to one station; the same file again gives `added` 0 and no entries; a bad image gives `error: …`.
- [ ] The existing `oplog_door_tests` still pass; `cargo build --target wasm32-unknown-unknown -p cave-wasm` succeeds; the code index is current.

**Verify:** `export PATH=/opt/homebrew/opt/rustup/bin:$PATH && cargo test -p cave-wasm handoff_tests` → `test result: ok. 4 passed`

**Steps:**

- [ ] **Step 1: Write the tests.** Append to the end of `crates/cave-wasm/src/lib.rs`. Native builds give every opened cave actor 1 (`random_actor`), so `on_device` gives each device its own actor, as its random one does in the browser:

```rust
#[cfg(test)]
mod handoff_tests {
    //! A cave synced from one device to another and back, and from several teams at once (spec 2026-12-11, Part B,
    //! "Several teams, one cave"): every order gives the same cave, a repeat or an older sync file changes nothing, and
    //! a sync file of another cave is refused and changes nothing.
    use super::*;

    fn demo() -> String {
        std::fs::read_to_string(format!(
            "{}/../cave-survey/tests/golden/PitfallCave.json",
            env!("CARGO_MANIFEST_DIR")
        ))
        .unwrap()
    }

    /// The open cave's ops, sorted, so two caves can be compared whatever order their ops arrived in.
    fn norm(s: &str) -> Vec<String> {
        let mut v: Vec<String> = serde_json::from_str::<Vec<serde_json::Value>>(s)
            .unwrap()
            .iter()
            .map(|o| o.to_string())
            .collect();
        v.sort();
        v
    }

    /// The open copy is now edited on device `actor`. Native builds give every opened cave actor 1 (`random_actor`), so
    /// two devices must be told apart by hand, as their random actors do in the browser.
    fn on_device(actor: u64) {
        DOC.with(|d| d.borrow_mut().as_mut().unwrap().set_actor(ActorId(actor)));
    }

    /// One edit on the open cave, recorded on `scope`'s history as a panel would.
    fn set(id: cave_id::Id, field: cave_doc::Field, value: cave_doc::Value, scope: &str) {
        DOC.with(|d| {
            let mut slot = d.borrow_mut();
            let doc = slot.as_mut().unwrap();
            let e = doc
                .edit(vec![cave_doc::Action::Set { id, field, value }])
                .unwrap();
            record_edit(scope, &e);
        });
    }

    #[test]
    fn copies_edited_on_two_devices_merge_to_the_same_cave_either_way() {
        open_demo(&demo());
        let stations = DOC.with(|d| d.borrow().as_ref().unwrap().ids_of(cave_doc::Kind::Station));
        let (s1, s2) = (stations[0], stations[1]);
        let base = file_image("cave-1", "Pitfall", "test", 1_700_000_000_000.0);
        assert!(base.starts_with('{'), "{base}");

        // the phone's copy renames a station
        assert!(sync_load_image(&base).contains("true"));
        on_device(2);
        set(
            s1,
            cave_doc::Field::StationLabel,
            cave_doc::Value::Text("phone".into()),
            "map",
        );
        let a = file_image("cave-1", "Pitfall", "test", 1_700_000_000_001.0);

        // the desktop's copy renames the same station and marks another
        assert!(sync_load_image(&base).contains("true"));
        on_device(3);
        set(
            s1,
            cave_doc::Field::StationLabel,
            cave_doc::Value::Text("desktop".into()),
            "stations",
        );
        set(
            s2,
            cave_doc::Field::StationBenchmark,
            cave_doc::Value::Flag(true),
            "stations",
        );
        let b = file_image("cave-1", "Pitfall", "test", 1_700_000_000_002.0);

        // B brought into A, and A brought into B
        assert!(sync_load_image(&a).contains("true"));
        assert_eq!(merge_image(&b), "ok:2");
        let a_with_b = norm(&sync_snapshot());
        assert!(sync_load_image(&b).contains("true"));
        assert_eq!(merge_image(&a), "ok:1");
        let b_with_a = norm(&sync_snapshot());
        assert_eq!(
            a_with_b, b_with_a,
            "the same cave whichever way it was merged"
        );
        assert_eq!(
            merge_image(&a),
            "ok:0",
            "bringing the same copy in again adds nothing"
        );

        // the merged cave goes through its file and back unchanged
        let merged = file_image("cave-1", "Pitfall", "test", 1_700_000_000_003.0);
        assert!(sync_load_image(&merged).contains("true"));
        assert_eq!(norm(&sync_snapshot()), b_with_a);
    }

    #[test]
    fn a_sync_file_of_another_cave_is_refused_and_changes_nothing() {
        open_demo(&demo());
        let other = file_image("cave-2", "Pitfall", "test", 1_700_000_000_000.0);
        open_demo(&demo());
        let mine = file_image("cave-1", "Pitfall", "test", 1_700_000_000_001.0);
        assert!(sync_load_image(&mine).contains("true"));
        let before = norm(&sync_snapshot());
        assert_eq!(
            merge_image(&other),
            format!("error: {}", filelog::NOT_THIS_CAVE)
        );
        assert_eq!(
            norm(&sync_snapshot()),
            before,
            "nothing of the other cave came in"
        );
        let after = file_image("cave-1", "Pitfall", "test", 1_700_000_000_002.0);
        let store = cave_oplog::MemoryOpStore::from_image(&after).unwrap();
        assert_eq!(
            filelog::block_on(cave_oplog::OpStore::meta(&store, "cave_id"))
                .unwrap()
                .as_deref(),
            Some("cave-1")
        );
    }

    /// One device's sync file: the base cave opened on device `actor`, these edits made, the file written.
    fn device_file(
        base: &str,
        actor: u64,
        edits: &[(cave_id::Id, cave_doc::Field, cave_doc::Value)],
        at: f64,
    ) -> String {
        assert!(sync_load_image(base).contains("true"));
        on_device(actor);
        for (id, field, value) in edits {
            set(*id, *field, value.clone(), "stations");
        }
        file_image("cave-1", "Pitfall", "test", at)
    }

    #[test]
    fn three_teams_synced_in_every_order_give_one_cave() {
        use cave_doc::{Field, Value};
        open_demo(&demo());
        let st = DOC.with(|d| d.borrow().as_ref().unwrap().ids_of(cave_doc::Kind::Station));
        let base = file_image("cave-1", "Pitfall", "test", 1_700_000_000_000.0);
        let label = |s: &str| Value::Text(s.into());
        // the desktop, Team A and Team B each edit the same cave; both teams name a station T99 (a name the cave has not used)
        let desktop = device_file(
            &base,
            2,
            &[(st[0], Field::StationLabel, label("desk"))],
            1_700_000_000_001.0,
        );
        let team_a_old = device_file(
            &base,
            3,
            &[(st[1], Field::StationLabel, label("T99"))],
            1_700_000_000_002.0,
        );
        let team_a = {
            assert!(sync_load_image(&team_a_old).contains("true"));
            on_device(3);
            set(
                st[0],
                Field::StationBenchmark,
                Value::Flag(true),
                "stations",
            );
            file_image("cave-1", "Pitfall", "test", 1_700_000_000_003.0)
        };
        let team_b = device_file(
            &base,
            4,
            &[
                (st[2], Field::StationLabel, label("T99")),
                (st[0], Field::StationLabel, label("team b")),
            ],
            1_700_000_000_004.0,
        );
        let files = [&desktop, &team_a, &team_b];
        let orders = [
            [0, 1, 2],
            [0, 2, 1],
            [1, 0, 2],
            [1, 2, 0],
            [2, 0, 1],
            [2, 1, 0],
        ];
        let mut caves = Vec::new();
        for order in orders {
            assert!(sync_load_image(files[order[0]]).contains("true"));
            for &i in &order[1..] {
                assert!(merge_image(files[i]).starts_with("ok:"), "{order:?}");
            }
            caves.push(norm(&sync_snapshot()));
        }
        assert!(
            caves.windows(2).all(|w| w[0] == w[1]),
            "every order gives the same cave"
        );

        // the same sync file again, or Team A's older one, changes nothing
        let merged = caves[5].clone();
        assert_eq!(merge_image(&team_b), "ok:0");
        assert_eq!(merge_image(&team_a), "ok:0");
        assert_eq!(
            merge_image(&team_a_old),
            "ok:0",
            "an older sync file from the same team"
        );
        assert_eq!(norm(&sync_snapshot()), merged);

        // both teams' T99 is shown, not hidden
        let issues: Vec<serde_json::Value> = serde_json::from_str(&check_issues()).unwrap();
        let t99 = issues
            .iter()
            .find(|i| i["kind"] == "duplicateLabel" && i["label"] == "T99")
            .expect("T99 is reported");
        assert_eq!(t99["stations"].as_array().unwrap().len(), 2);
    }

    #[test]
    fn a_sync_says_what_came_in() {
        use cave_doc::{Field, Value};
        open_demo(&demo());
        let st = DOC.with(|d| d.borrow().as_ref().unwrap().ids_of(cave_doc::Kind::Station));
        let base = file_image("cave-1", "Pitfall", "test", 1_700_000_000_000.0);
        let team = device_file(
            &base,
            5,
            &[
                (st[2], Field::StationLabel, Value::Text("T99".into())),
                (st[2], Field::StationBenchmark, Value::Flag(true)),
            ],
            1_700_000_000_001.0,
        );
        assert!(sync_load_image(&base).contains("true"));
        let r: serde_json::Value = serde_json::from_str(&merge_image_report(&team)).unwrap();
        assert_eq!(r["added"], 2);
        let touched = r["touched"].as_array().unwrap();
        assert_eq!(
            touched.len(),
            1,
            "two changes to one station are one entry: {touched:?}"
        );
        assert_eq!(
            (
                &touched[0]["kind"],
                &touched[0]["change"],
                &touched[0]["name"]
            ),
            (&"Station".into(), &"changed".into(), &"T99".into())
        );
        let again: serde_json::Value = serde_json::from_str(&merge_image_report(&team)).unwrap();
        assert_eq!(again["added"], 0);
        assert!(
            again["touched"].as_array().unwrap().is_empty(),
            "nothing new: nothing listed"
        );
        assert!(merge_image_report("nope").starts_with("error:"));
    }
}
```

- [ ] **Step 2: Run them and see the new one fail.**

Run: `export PATH=/opt/homebrew/opt/rustup/bin:$PATH && cargo test -p cave-wasm handoff_tests`
Expected: compile errors `cannot find function check_issues in this scope` and `cannot find function merge_image_report in this scope`. (The two-device tests and the merge part of the three-team test exercise behaviour that is already there; if one of them fails once the door exists, the merge has a bug: stop and use superpowers-extended-cc:systematic-debugging before touching `filelog.rs`.)

- [ ] **Step 3: The doors.** In `crates/cave-wasm/src/filelog.rs`, replace `merge`'s doc comment and first line (lines 291-294, down to `pub(crate) fn merge(doc: &mut Document, image: &str) -> Result<u64, String> {`) with:

```rust
/// Brings another copy of the same cave (a stored file's tables, written by another tab or an earlier session) into this
/// one: its transactions, people and ops are added to the log, and the ops this copy did not have are applied to the
/// open document. Ops commute, so nothing either copy did is lost. Returns how many ops were new.
pub(crate) fn merge(doc: &mut Document, image: &str) -> Result<u64, String> {
    merge_report(doc, image).map(|(added, _)| added)
}

/// [`merge`], also giving back the ops it applied to the open document (what a sync says came in).
pub(crate) fn merge_report(doc: &mut Document, image: &str) -> Result<(u64, Vec<Op>), String> {
```

and at its end replace

```rust
        let up = Upcasters::builtin();
        for (_, r) in block_on(l.store.read_ops(before)).map_err(fail)? {
            if let Decoded::Known(op) = decode_row(&r, &up) {
                let _ = doc.apply(&op); // one that cannot be applied is left out, as on load
            }
        }
        Ok(added)
```

with

```rust
        let up = Upcasters::builtin();
        let mut applied = Vec::new();
        for (_, r) in block_on(l.store.read_ops(before)).map_err(fail)? {
            if let Decoded::Known(op) = decode_row(&r, &up) {
                // one that cannot be applied is left out, as on load
                if doc.apply(&op).is_ok() {
                    applied.push(op);
                }
            }
        }
        Ok((added, applied))
```

In `crates/cave-wasm/src/lib.rs`, before the doc comment of `oplog_image_ops` (line 2919), add:

```rust
/// What the open cave holds that a person should look at after a merge (`cave_doc::validate`), as a JSON array:
/// `{"kind":"duplicateLabel","label","stations":[ids]}`, `{"kind":"danglingReference","entity","entityKind","field",
/// "target"}`, `{"kind":"missingRequired","entity","entityKind","field"}` (ids as text, kinds and fields by their Rust
/// names). `[]` with no cave open.
#[wasm_bindgen]
pub fn check_issues() -> String {
    DOC.with(|d| {
        let slot = d.borrow();
        let Some(doc) = slot.as_ref() else {
            return "[]".into();
        };
        let kind_of = |id: cave_id::Id| {
            doc.entity(id)
                .map(|e| format!("{:?}", e.kind()))
                .unwrap_or_default()
        };
        let out: Vec<serde_json::Value> = cave_doc::validate(doc)
            .into_iter()
            .map(|issue| match issue {
                cave_doc::Issue::DuplicateLabel { label, stations } => serde_json::json!({
                    "kind": "duplicateLabel",
                    "label": label,
                    "stations": stations.iter().map(|s| s.to_string()).collect::<Vec<_>>(),
                }),
                cave_doc::Issue::DanglingReference {
                    entity,
                    field,
                    target,
                } => serde_json::json!({
                    "kind": "danglingReference",
                    "entity": entity.to_string(),
                    "entityKind": kind_of(entity),
                    "field": format!("{field:?}"),
                    "target": target.to_string(),
                }),
                cave_doc::Issue::MissingRequired { entity, field } => serde_json::json!({
                    "kind": "missingRequired",
                    "entity": entity.to_string(),
                    "entityKind": kind_of(entity),
                    "field": format!("{field:?}"),
                }),
            })
            .collect();
        serde_json::Value::Array(out).to_string()
    })
}
/// Merges a sync file's cave (its file's tables) into the open one, as `merge_image`, and says what came in: JSON
/// `{"added":n,"touched":[{"id","kind","change","name"}]}`, one entry per object the applied ops touched, in the order
/// first touched. `change` is `new` (created), `removed`, or `changed`; `name` is a station's label or a trip's name as
/// the cave has it now, else ''. Derived from the ops alone: nothing is stored. `error: ...` as `merge_image`.
#[wasm_bindgen]
pub fn merge_image_report(image: &str) -> String {
    DOC.with(|d| {
        let mut slot = d.borrow_mut();
        let Some(doc) = slot.as_mut() else {
            return "error: no cave is open".into();
        };
        match filelog::merge_report(doc, image) {
            Ok((added, ops)) => {
                serde_json::json!({"added": added, "touched": touched_by(doc, &ops)}).to_string()
            }
            Err(e) => format!("error: {e}"),
        }
    })
}

/// What a list of applied ops touched, one entry per object in the order first touched (see `merge_image_report`). A
/// create or remove says more than a change, so it wins.
fn touched_by(doc: &cave_doc::Document, ops: &[cave_doc::Op]) -> Vec<serde_json::Value> {
    use cave_doc::{Action, Field, Kind};
    let mut order: Vec<cave_id::Id> = Vec::new();
    let mut seen: std::collections::HashMap<cave_id::Id, (Kind, &'static str)> =
        std::collections::HashMap::new();
    for op in ops {
        let (id, kind, change) = match &op.action {
            Action::Create { id, kind } => (*id, *kind, "new"),
            Action::Remove { id, kind } => (*id, *kind, "removed"),
            Action::Set { id, field, .. } => (*id, field.kind(), "changed"),
        };
        match seen.get_mut(&id) {
            None => {
                order.push(id);
                seen.insert(id, (kind, change));
            }
            Some(was) if change != "changed" => was.1 = change,
            Some(_) => {}
        }
    }
    order
        .into_iter()
        .map(|id| {
            let (kind, change) = seen[&id];
            let name = doc
                .entity(id)
                .map(|e| match kind {
                    Kind::Station => e.text(Field::StationLabel),
                    Kind::Trip => e.text(Field::TripName),
                    _ => String::new(),
                })
                .unwrap_or_default();
            serde_json::json!({"id": id.to_string(), "kind": format!("{kind:?}"), "change": change, "name": name})
        })
        .collect()
}
```

- [ ] **Step 4: Run the tests and see them pass.**

Run: `export PATH=/opt/homebrew/opt/rustup/bin:$PATH && cargo test -p cave-wasm handoff_tests`
Expected: `test result: ok. 4 passed`

Run: `cargo test -p cave-wasm oplog_door_tests`
Expected: `test result: ok. 3 passed`

- [ ] **Step 5: Standing checks.**

```bash
export PATH=/opt/homebrew/opt/rustup/bin:$PATH
cargo fmt -p cave-wasm
cargo fmt -p cave-wasm --check
cargo clippy --all-targets -- -D warnings
cargo test -p cave-wasm
cargo build --target wasm32-unknown-unknown -p cave-id -p cave-store -p cave-log -p cave-geom -p cave-doc -p cave-survey -p cave-notebook -p cave-scans -p cave-pattern -p cave-snap -p cave-geo -p cave-oplog -p cave-lidar -p cave-shield
cargo build --target wasm32-unknown-unknown -p cave-wasm
python3 tools/make_code_index.py
python3 tools/make_code_index.py --check
```
Expected: every command exits 0; clippy prints no warnings.

- [ ] **Step 6: Commit.**

```bash
git add crates/cave-wasm/src/filelog.rs crates/cave-wasm/src/lib.rs docs/CODE-INDEX.md
git commit -m "$(cat <<'EOF'
cave-wasm: sync convergence tests (two devices, three teams, repeats); check_issues and merge_image_report doors

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>
EOF
)"
```

---

### Task 2: The sync rules, browser-free

**Goal:** `apps/web/src/lib/handoff.ts` holds every rule of the sync file with no browser in it (manifest build/parse, the file's name and the device's name, package path ↔ page-store key through the photos plan's key helpers, reading a sync file's parts from zip entries, the file plan, counts, what the merge left to look at in words, and the result line, SHA-256), checked under node. Blocked on the station photos plan's Task 6 (`storeKind`, `scanStoreKey`, `scanPathOfKey` in `local-pages.ts`; a clip `images/<id>.mp4`/`.mov` is a photo key there) and the voice notes plan's Task 7 (the `audio` kind of `storeKind`).

**Files:**
- Create: `apps/web/src/lib/handoff.ts`
- Create: `apps/web/tests/handoff.check.ts`
- Modify: `apps/web/package.json` (scripts: line 18 `test`, line 86 `test:passagelog`)
- Uses (from the photos plan, Task 6): `apps/web/src/lib/local-pages.ts` `storeKind`, `scanStoreKey`, `scanPathOfKey`
- Uses (from the voice notes plan, Task 7): the `audio` kind of `storeKind` (`audio/<note id>.<ext>`)
- Test: `apps/web/tests/handoff.check.ts`

**Acceptance Criteria:**
- [ ] `buildHandoff` → `parseHandoff` round-trips; a newer `handoff` version, bad JSON, a path that climbs out and a malformed hash each give `{ error }`.
- [ ] `handoffName('Pitfall Cave', "Nathan's iPhone")` is `Pitfall Cave sync (from Nathan's iPhone).zip`; unsafe characters are replaced.
- [ ] `deviceKind` tells iPhone, iPad (also iPadOS as a Mac with touch), Android, Mac and Windows PC apart; `personOf` drops `me.svelte.ts`'s device guess (`Laptop`, `iPad`, `Phone`); `deviceLabel('Ana', 'iPhone')` is `Ana's iPhone`, and with no name `another device`.
- [ ] `storePathOf('scans/x')` is `scanStoreKey(x)` (a photo-shaped scan page goes under the reserved `scans/` prefix); a photo-shaped `images/` path and a shot-shaped `lidar/` path are their own keys; anything else (an `images/` file that is not a photo key, `..`) is null; `packagePathOf` (through `scanPathOfKey`) is its inverse.
- [ ] A video clip (`images/<photo id>.mp4` or `.mov`) is a photo key; the result line and `fileWords` count clips apart from photos (`Synced: 2 photos and 1 clip from Ana's iPhone`); Details' files line too (`Files: 1 photo, 1 clip and 1 voice note`).
- [ ] A manifest entry may be `freed: true` (built and read back); `planFiles` neither expects a freed listed file nor calls it missing, and a file in `freedHere` stays freed (`stayFreed`).
- [ ] Voice notes travel like photos: `storePathOf(NOTE)` is its own key, a non-note `audio/` file is null, `readPackage` keeps them, `planFiles` adds a new one and names a different one under a kept id as `conflicting`, and `fileWords` / `resultLine` count them (`Synced: 4 new changes, 1 photo and 2 voice notes from Ana's iPhone`).
- [ ] `readPackage` reads a Project export, a sync file (manifest at its folder) and a package zip at the root, and keeps only package files `storePathOf` takes; no `.cavecad` gives `{ error }`.
- [ ] `planFiles`: same bytes → `same`; new path → written as is; a scan page at a kept path with other bytes → written as `name (from <device>).ext` (`… <device> 2` when that is taken by yet another file, `same` when it is already there); a photo or LiDAR shot with other bytes under a kept id → `conflicting`; listed but absent → `missing`; listed with another size/hash or not listed → `unproven`; with no manifest every file is considered.
- [ ] `issueSentences` says `2 stations share a name: A8.` (several: `Stations share names: A8 (2) and B2 (3).`) and `2 shots and 1 drawn line point at something deleted on another device.`; missing-required issues are left to the Check tools.
- [ ] `resultLine` gives `Synced: 42 new changes and 3 photos from Nathan's iPhone`, `Already in sync`, `Added Fingerprint Cave to your caves with 3 photos from Nathan's iPhone`, ends with the phone's `You can delete the sync file in Files.` when given it, names skipped, conflicting and not-kept files, adds the issue sentences before the phone's last sentence, and never says "copy".
- [ ] `syncDetails` lists what came in, one line per kind (`Stations: 2 new (A9, A10), 1 changed (A2), 1 removed`, `Trips: 1 new (Trip 7)`, shots, photos, voice notes, sketches), names for stations and trips capped with `and N more`, then files, skipped files and clashes; `Nothing new.` when empty; never says "copy".
- [ ] `NOT_THIS_CAVE` is the engine's text (`crates/cave-wasm/src/filelog.rs` line 279): `that copy is a different cave` (engine text, never shown as is).
- [ ] `npm run test:handoff` prints `handoff ok`; `npm test` runs it.

**Verify:** `cd apps/web && npm run test:handoff` → last line `handoff ok`, exit 0

**Steps:**

- [ ] **Step 1: Write the failing check.** Create `apps/web/tests/handoff.check.ts`:

```ts
// The sync file's rules (lib/handoff.ts): the manifest, the file's name, where package files are kept, reading a sync
// file, the file plan and the result line. Run: npm run test:handoff
import {
  HANDOFF_FILE,
  NOT_THIS_CAVE,
  buildHandoff,
  deviceKind,
  deviceLabel,
  fileWords,
  fromDeviceName,
  handoffName,
  issueSentences,
  joinAnd,
  packagePathOf,
  parseHandoff,
  personOf,
  planFiles,
  readPackage,
  resultLine,
  capNames,
  sha256Hex,
  storePathOf,
  syncDetails,
  type CaveIssue,
} from '../src/lib/handoff.ts';

let bad = 0;
const ok = (c: boolean, m: string) => { if (!c) { bad++; console.log('FAIL', m); } };
const same = (a: unknown, b: unknown, m: string) => ok(JSON.stringify(a) === JSON.stringify(b), `${m}: ${JSON.stringify(a)} !== ${JSON.stringify(b)}`);
const enc = new TextEncoder();
const H = (c: string) => c.repeat(64);
// photo ids and a LiDAR shot id as the photos plan's store keys take them (local-pages.ts `storeKind`)
const PID = '01J9Z8Q4V6W2X3Y4Z5A6B7C8D9';
const PID2 = '01J9Z8Q4V6W2X3Y4Z5A6B7C8DA';
const PID3 = '01J9Z8Q4V6W2X3Y4Z5A6B7C8DB';
const SHOT = 'lidar/188bed09-3d95-48c0-ae27-27fb48823382.cvcap';
// voice notes (spec Part F): audio/ + note id + the recording's extension
const NOTE = 'audio/01J9Z8Q4V6W2X3Y4Z5A6B7C8DC.m4a';
const NOTE2 = 'audio/01J9Z8Q4V6W2X3Y4Z5A6B7C8DD.m4a';
// a station video clip (spec Part A, "Video clips"): a photo whose file is a video
const CLIP = 'images/01J9Z8Q4V6W2X3Y4Z5A6B7C8DE.mp4';

// ---- manifest -----------------------------------------------------------------------------------------------
const files = [{ path: `images/${PID}.jpg`, size: 3, sha256: H('a') }, { path: 'scans/Trip 1/p.png', size: 2, sha256: H('b') }];
const text = buildHandoff({ caveId: 'c-1', caveName: 'Pitfall Cave', fromDevice: "Nathan's iPhone", files });
same(parseHandoff(text), { handoff: 1, cave_id: 'c-1', cave_name: 'Pitfall Cave', from_device: "Nathan's iPhone", files }, 'a manifest reads back as written');
ok(JSON.parse(text).handoff === 1, 'the manifest says its version');
const err = (t: string) => { const r = parseHandoff(t); return 'error' in r ? r.error : ''; };
ok(/newer CaveCAD/.test(err(JSON.stringify({ handoff: 2, cave_id: 'c', files: [] }))), 'a newer manifest is refused as newer');
ok(/could not be read/.test(err('{not json')), 'bad JSON is refused');
ok(/could not be read/.test(err(JSON.stringify({ handoff: 1, cave_id: 'c', files: [{ path: '../x.jpg', size: 1, sha256: H('a') }] }))), 'a path that climbs out is refused');
ok(/could not be read/.test(err(JSON.stringify({ handoff: 1, cave_id: 'c', files: [{ path: 'images/x.jpg', size: 1, sha256: 'XYZ' }] }))), 'a malformed hash is refused');
ok(HANDOFF_FILE === 'handoff.json', 'the manifest file name');
ok(NOT_THIS_CAVE === 'that copy is a different cave', "the engine's words for another cave (filelog::NOT_THIS_CAVE)");

// ---- names ------------------------------------------------------------------------------------------------
ok(handoffName('Pitfall Cave', "Nathan's iPhone") === "Pitfall Cave sync (from Nathan's iPhone).zip", 'the sync file is named after the cave and the device');
ok(handoffName('A/B: Pit', '') === 'A B Pit sync (from another device).zip', 'unsafe characters go, and a device with no name is "another device"');
ok(fromDeviceName('scans/b.jpg', 'Phone') === 'scans/b (from Phone).jpg', 'the incoming page of a pair is renamed after its device');
ok(fromDeviceName('scans/b.jpg', 'Phone', 2) === 'scans/b (from Phone 2).jpg', 'and numbered when that name is taken');
ok(fromDeviceName('scans/.page', 'Phone') === 'scans/.page (from Phone)', 'a name with no extension keeps the mark at its end');

// ---- the device's name ---------------------------------------------------------------------------------------
ok(deviceKind('Mozilla/5.0 (iPhone; CPU iPhone OS 18_1 like Mac OS X)', 'iPhone', 5) === 'iPhone', 'an iPhone');
ok(deviceKind('Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) Version/18.1 Safari/605.1.15', 'MacIntel', 5) === 'iPad', 'iPadOS calls itself a Mac with touch');
ok(deviceKind('Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) Chrome/131', 'MacIntel', 0) === 'Mac', 'a Mac');
ok(deviceKind('Mozilla/5.0 (Linux; Android 14; Pixel 8) Chrome/131 Mobile', 'Linux armv8l', 5) === 'Android', 'Android');
ok(deviceKind('Mozilla/5.0 (Windows NT 10.0; Win64; x64) Chrome/131', 'Win32', 0) === 'Windows PC', 'Windows');
ok(personOf('Ana') === 'Ana' && personOf('Phone') === '' && personOf('Laptop') === '' && personOf(' ') === '', "the device guess of me.svelte.ts is not a person's name");
ok(deviceLabel('Ana', 'iPhone') === "Ana's iPhone" && deviceLabel('Ana', 'Mac') === "Ana's Mac" && deviceLabel('', 'Android') === 'another device', 'the name in file names and result lines');

// ---- package paths and the store (key kinds by shape) -------------------------------------------------------
ok(storePathOf('scans/Trip 1/p.jpg') === 'Trip 1/p.jpg' && storePathOf('Scans/p.png') === 'p.png', 'a scan page is kept at its path inside scans/');
ok(storePathOf(`scans/images/${PID}.jpg`) === `scans/images/${PID}.jpg`, 'a scan page shaped like a photo key goes under the reserved scans/ prefix');
ok(storePathOf('scans/images/holiday.jpg') === 'images/holiday.jpg', 'a scans images/ folder whose pages are not photo-shaped keeps its paths');
ok(storePathOf(`images/${PID}.jpg`) === `images/${PID}.jpg` && storePathOf(`Images/${PID}.HEIC`) === `images/${PID}.HEIC`, 'a photo is kept at its key');
ok(storePathOf(SHOT) === SHOT, 'a LiDAR shot is kept at its key');
ok(storePathOf(CLIP) === CLIP && storePathOf('images/01J9Z8Q4V6W2X3Y4Z5A6B7C8DE.MOV') === 'images/01J9Z8Q4V6W2X3Y4Z5A6B7C8DE.MOV', 'a clip is kept at its key, as a photo');
ok(storePathOf(NOTE) === NOTE && storePathOf('Audio/01J9Z8Q4V6W2X3Y4Z5A6B7C8DC.M4A') === 'audio/01J9Z8Q4V6W2X3Y4Z5A6B7C8DC.M4A', 'a voice note is kept at its key');
ok(storePathOf('audio/interview.m4a') === null && storePathOf(`audio/${PID}.txt`) === null, 'an audio/ file that is not a voice-note key is not a package file');
ok(storePathOf(`scans/${NOTE}`) === `scans/${NOTE}`, 'a scan page shaped like a voice-note key goes under the reserved scans/ prefix');
ok(storePathOf('images/holiday.jpg') === null && storePathOf('lidar/notes.txt') === null, 'an images/ or lidar/ file that is not a photo or shot key is not a package file');
ok(storePathOf('surface/photo.jpg') === null && storePathOf('x.dxf') === null && storePathOf('scans') === null, 'nothing else is a package file');
ok(storePathOf('scans/../x.png') === null && storePathOf(`../images/${PID}.jpg`) === null, 'nothing that climbs out');
for (const p of ['scans/Trip 1/p.jpg', `scans/images/${PID}.jpg`, 'scans/scans/x.png', `images/${PID}.jpg`, SHOT, NOTE, `scans/${NOTE}`]) {
  ok(packagePathOf(storePathOf(p)!) === p, `store key back to package path: ${p}`);
}

// ---- reading a sync file --------------------------------------------------------------------------------------
const db = enc.encode('SQLite format 3\u0000rest');
{
  const r = readPackage([
    { name: 'Pitfall Cave/Pitfall Cave.cavecad', data: db },
    { name: 'Pitfall Cave/Pitfall Cave.dxf', data: enc.encode('dxf') },
    { name: 'Pitfall Cave/scans/Trip 1/p1.jpg', data: enc.encode('p1') },
  ]);
  ok(!('error' in r) && r.manifest === null && r.caveEntry === 'Pitfall Cave/Pitfall Cave.cavecad', 'a Project export: its cave file, no manifest');
  same(!('error' in r) && r.files.map((f) => f.path), ['scans/Trip 1/p1.jpg'], 'a Project export: its scans, not its DXF');
}
{
  const r = readPackage([
    { name: 'Other/Other.cavecad', data: db },
    { name: 'Pitfall Cave/handoff.json', data: enc.encode('{}') },
    { name: 'Pitfall Cave/Pitfall Cave.cavecad', data: db },
    { name: `Pitfall Cave/images/${PID}.jpg`, data: enc.encode('a') },
    { name: 'Pitfall Cave/images/holiday.jpg', data: enc.encode('h') },
    { name: `Pitfall Cave/${SHOT}`, data: enc.encode('s') },
    { name: `Pitfall Cave/${NOTE}`, data: enc.encode('v') },
    { name: 'Pitfall Cave/audio/interview.m4a', data: enc.encode('i') },
    { name: 'Pitfall Cave/Scans/p.png', data: enc.encode('p') },
    { name: 'Pitfall Cave/notes.txt', data: enc.encode('n') },
    { name: 'Pitfall Cave/scans/../../evil.png', data: enc.encode('e') },
  ]);
  ok(!('error' in r) && r.manifest === '{}' && r.caveEntry === 'Pitfall Cave/Pitfall Cave.cavecad', 'a sync file: the cave file beside its manifest');
  same(!('error' in r) && r.files.map((f) => f.path), [`images/${PID}.jpg`, SHOT, NOTE, 'scans/p.png'], 'a sync file: photos, LiDAR, voice notes and scans, nothing else');
}
{
  const r = readPackage([{ name: 'Pit.cavecad', data: db }, { name: 'scans/p.png', data: enc.encode('p') }]);
  same(!('error' in r) && r.files.map((f) => f.path), ['scans/p.png'], 'a cave file packed with its scans');
}
ok('error' in readPackage([{ name: 'a/b.png', data: enc.encode('x') }]), 'no cave file: said so');

// ---- the file plan -------------------------------------------------------------------------------------------
{
  const kept = [
    { path: `images/${PID}.jpg`, size: 3, sha: H('a') },
    { path: `images/${PID2}.jpg`, size: 3, sha: H('b') },
    { path: NOTE, size: 5, sha: H('n') },
    { path: 'scans/b.png', size: 3, sha: H('b') },
    { path: 'scans/b (from Phone).png', size: 3, sha: H('x') },
    { path: 'scans/c.png', size: 3, sha: H('y') },
    { path: 'scans/c (from Phone).png', size: 3, sha: H('z') },
  ];
  const incoming = [
    { path: `images/${PID}.jpg`, size: 3, sha256: H('a') },
    { path: `images/${PID2}.jpg`, size: 3, sha256: H('c') },
    { path: `images/${PID3}.jpg`, size: 4, sha256: H('d') },
    { path: NOTE, size: 5, sha256: H('o') },
    { path: NOTE2, size: 6, sha256: H('m') },
    { path: 'scans/b.png', size: 3, sha256: H('c') },
    { path: 'scans/c.png', size: 3, sha256: H('z') },
    { path: 'scans/p.png', size: 2, sha256: H('e') },
    { path: SHOT, size: 1, sha256: H('f') },
  ];
  const listed = [
    { path: `images/${PID}.jpg`, size: 3, sha256: H('a') },
    { path: `images/${PID2}.jpg`, size: 3, sha256: H('c') },
    { path: `images/${PID3}.jpg`, size: 4, sha256: H('d') },
    { path: NOTE, size: 5, sha256: H('o') },
    { path: NOTE2, size: 6, sha256: H('m') },
    { path: 'scans/b.png', size: 3, sha256: H('c') },
    { path: 'scans/c.png', size: 3, sha256: H('z') },
    { path: 'scans/p.png', size: 2, sha256: H('9') },
    { path: 'scans/gone.png', size: 1, sha256: H('1') },
  ];
  const plan = planFiles(kept, incoming, listed, 'Phone');
  same(plan.write, [{ from: `images/${PID3}.jpg`, to: `images/${PID3}.jpg` }, { from: NOTE2, to: NOTE2 }, { from: 'scans/b.png', to: 'scans/b (from Phone 2).png' }], 'a new photo and a new voice note are added; a different scan page at a kept path is kept beside it');
  same(plan.same, [`images/${PID}.jpg`, 'scans/c.png'], 'the same file, or a page brought in before under its device name, is skipped');
  same(plan.conflicting, [`images/${PID2}.jpg`, NOTE], "a different photo or voice note under a kept id: this device's is kept");
  same(plan.missing, ['scans/gone.png'], 'listed but not in the sync file');
  same(plan.unproven, ['scans/p.png', SHOT], 'not as listed, or not listed at all: not written');
}
{
  const plan = planFiles([], [{ path: `images/${PID}.jpg`, size: 1, sha256: H('a') }, { path: 'scans/q.png', size: 1, sha256: H('b') }], null, '');
  same(plan.write.map((s) => s.to), [`images/${PID}.jpg`, 'scans/q.png'], 'with no manifest every file is added by its path');
}

// ---- words and the result line -------------------------------------------------------------------------------
ok(joinAnd([]) === '' && joinAnd(['a']) === 'a' && joinAnd(['a', 'b']) === 'a and b' && joinAnd(['a', 'b', 'c']) === 'a, b and c', 'lists in words');
same(fileWords([`images/${PID}.jpg`, NOTE, NOTE2, 'scans/x.png', 'scans/y.png', SHOT]), ['1 photo', '2 voice notes', '2 scan pages', '1 LiDAR shot'], 'files counted by kind');
const none = { changes: 0, written: [] as string[], from: '', newCave: '', missing: [] as string[], unproven: [] as string[], conflicting: [] as string[], notKept: [] as string[], notKeptWhy: '', note: '', issues: [] as CaveIssue[], tail: '' };
ok(resultLine({ ...none, changes: 4, written: [`images/${PID}.jpg`, NOTE, NOTE2], from: "Ana's iPhone" }) === "Synced: 4 new changes, 1 photo and 2 voice notes from Ana's iPhone", 'voice notes are counted');
ok(resultLine({ ...none, written: [`images/${PID}.jpg`, `images/${PID2}.jpg`, CLIP], from: "Ana's iPhone" }) === "Synced: 2 photos and 1 clip from Ana's iPhone", 'clips are counted apart from photos');
const three = [`images/${PID}.jpg`, `images/${PID2}.jpg`, `images/${PID3}.jpg`];
ok(resultLine({ ...none, changes: 42, written: three, from: "Nathan's iPhone" }) === "Synced: 42 new changes and 3 photos from Nathan's iPhone", 'the line after a sync');
ok(resultLine(none) === 'Already in sync', 'nothing new');
ok(resultLine({ ...none, changes: 1, written: ['scans/p.png', SHOT] }) === 'Synced: 1 new change, 1 scan page and 1 LiDAR shot', 'singular words, no device');
ok(resultLine({ ...none, newCave: 'Fingerprint Cave', written: three, from: "Nathan's iPhone" }) === "Added Fingerprint Cave to your caves with 3 photos from Nathan's iPhone", 'a cave new to this device');
ok(resultLine({ ...none, tail: 'You can delete the sync file in Files.' }) === 'Already in sync. You can delete the sync file in Files.', 'the phone says where the sync file can be deleted');
ok(
  resultLine({ ...none, missing: ['scans/gone.png'], unproven: ['scans/p.png', 'scans/q.png'], conflicting: [`images/${PID2}.jpg`], notKept: [`images/${PID3}.jpg`], notKeptWhy: 'This browser has no space left for more scans.', note: 'Its handoff.json is for another cave, so its files were not brought in.' }) ===
    `Already in sync. Its handoff.json is for another cave, so its files were not brought in. Not in the sync file, so skipped: scans/gone.png. Not as the sync file lists them, so skipped: scans/p.png, scans/q.png. A different file is already kept here under the same name, so this device's was kept: images/${PID2}.jpg. This browser has no space left for more scans. Not kept: images/${PID3}.jpg.`,
  'skipped, conflicting and not-kept files are named',
);
// what the merge left to look at
const dupA8: CaveIssue = { kind: 'duplicateLabel', label: 'A8', stations: ['s1', 's2'] };
const dupB2: CaveIssue = { kind: 'duplicateLabel', label: 'B2', stations: ['s3', 's4', 's5'] };
const shotGone: CaveIssue = { kind: 'danglingReference', entity: 'h1', entityKind: 'Shot', field: 'ShotTo', target: 's9' };
const lineGone: CaveIssue = { kind: 'danglingReference', entity: 'f1', entityKind: 'Feature', field: 'FeatureStation', target: 's9' };
const missing: CaveIssue = { kind: 'missingRequired', entity: 'h2', entityKind: 'Shot', field: 'ShotFrom' };
same(issueSentences([dupA8]), ['2 stations share a name: A8.'], 'one shared name');
same(issueSentences([dupA8, dupB2]), ['Stations share names: A8 (2) and B2 (3).'], 'several shared names');
same(issueSentences([shotGone]), ['1 shot points at something deleted on another device.'], 'one dangling reference');
same(issueSentences([shotGone, shotGone, lineGone, missing]), ['2 shots and 1 drawn line point at something deleted on another device.'], 'dangling references by kind; other issues are left to the Check tools');
ok(
  resultLine({ ...none, changes: 3, from: "Ana's iPhone", issues: [dupA8], tail: 'You can delete the sync file in Files.' }) ===
    "Synced: 3 new changes from Ana's iPhone. 2 stations share a name: A8. You can delete the sync file in Files.",
  'the result line says what to look at, before the phone\'s last sentence',
);
for (const s of [resultLine({ ...none, changes: 2 }), resultLine({ ...none, newCave: 'X' })]) ok(!/copy/i.test(s), `no "copy" in what the person reads: ${s}`);

// ---- Details: what came in, from the ops the merge applied --------------------------------------------------------
{
  const t = (kind: string, change: 'new' | 'changed' | 'removed', name = '') => ({ id: `${kind}-${name}-${Math.random()}`, kind, change, name });
  const touched = [
    t('Station', 'new', 'A9'), t('Station', 'new', 'A10'), t('Station', 'changed', 'A2'), t('Station', 'removed'),
    t('Trip', 'new', 'Trip 7'), t('Shot', 'new'), t('Shot', 'new'), t('Photo', 'new'), t('VoiceNote', 'new'), t('VoiceNote', 'changed'),
    t('Feature', 'new'), t('Symbol', 'changed'), t('Setting', 'changed'),
  ];
  same(
    syncDetails(touched, { ...none, written: [`images/${PID}.jpg`, CLIP, NOTE], missing: ['scans/gone.png'], conflicting: [`images/${PID2}.jpg`], issues: [dupA8] }),
    [
      'Stations: 2 new (A9, A10), 1 changed (A2), 1 removed',
      'Trips: 1 new (Trip 7)',
      'Shots: 2 new',
      'Photos and clips: 1 new',
      'Voice notes: 1 new, 1 changed',
      'Sketches: 1 new, 1 changed',
      'Files: 1 photo, 1 clip and 1 voice note',
      'Skipped, not in the sync file: scans/gone.png',
      `Kept this device's file, skipped the one with the same name: images/${PID2}.jpg`,
      '2 stations share a name: A8.',
    ],
    'one line per kind, names for stations and trips, then files, skipped files and clashes',
  );
  const many = Array.from({ length: 8 }, (_, i) => t('Station', 'new', `B${i + 1}`));
  same(syncDetails(many, none), ['Stations: 8 new (B1, B2, B3, B4, B5 and 3 more)'], 'names are capped');
  same(syncDetails([], none), ['Nothing new.'], 'nothing to list');
  ok(capNames(['a', 'b']) === 'a, b' && capNames(['a', 'b', 'c'], 2) === 'a, b and 1 more', 'capped names');
  ok(syncDetails(touched, none).every((l) => !/copy/i.test(l)), 'no "copy" in the details');
}

// ---- hashes -------------------------------------------------------------------------------------------------
ok((await sha256Hex(enc.encode('abc'))) === 'ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad', 'SHA-256 in hex');

console.log(bad ? 'FAILED' : 'handoff ok');
process.exit(bad ? 1 : 0);
```

In `apps/web/package.json`, change line 86 from

```json
    "test:passagelog": "node --experimental-strip-types tests/passagelog.check.ts"
```

to

```json
    "test:passagelog": "node --experimental-strip-types tests/passagelog.check.ts",
    "test:handoff": "node --experimental-strip-types tests/handoff.check.ts"
```

and at the end of the `test` script (line 18) replace `&& npm run test:grips"` with `&& npm run test:grips && npm run test:handoff"`.

- [ ] **Step 2: Run it and see it fail.**

Run: `cd apps/web && npm run test:handoff`
Expected: `Error [ERR_MODULE_NOT_FOUND]: Cannot find module '…/apps/web/src/lib/handoff.ts'`

- [ ] **Step 3: Write the module.** Create `apps/web/src/lib/handoff.ts`:

```ts
// Syncing a cave between devices with one file (spec docs/superpowers/specs/2026-12-11-photos-handoff-big-design.md,
// Part B, "handoff"). This file is the part with no browser in it: the `handoff.json` manifest, the sync file's name, where
// each package file is kept in this browser's page store (local-pages.ts decides a key's kind by its shape), reading a
// sync file's parts out of a zip, the plan for bringing its files in (add, skip the same, keep both) and the one line that
// says what came in. The work (zip, shelf, merge, store) is handoff-flow.ts.

import { cleanPath, mergeAction, scanPathOfKey, scanStoreKey, storeKind } from './local-pages.ts';

/** The manifest version this app writes and reads. */
export const HANDOFF_VERSION = 1;
/** The manifest's file name in a sync file, beside the cave file. */
export const HANDOFF_FILE = 'handoff.json';
/** What the engine says when a sync file of another cave is merged (cave-wasm `filelog::NOT_THIS_CAVE`). */
export const NOT_THIS_CAVE = 'that copy is a different cave';

/** One file a sync file carries, as its manifest lists it (`path` from the cave's folder: `images/…`, `scans/…`, `lidar/…`, `audio/…`). */
export interface HandoffFile {
  path: string;
  size: number;
  /** SHA-256 of the bytes, lowercase hex. */
  sha256: string;
  /**
   * The sending device freed this file (a clip it knows another device holds): it is listed so the receiver knows it is
   * the cave's, but not sent, and the receiver neither expects it nor says it is missing.
   */
  freed?: true;
}

/** A sync file's `handoff.json`. */
export interface Handoff {
  handoff: number;
  cave_id: string;
  cave_name: string;
  from_device: string;
  files: HandoffFile[];
}

/** The manifest's text. */
export function buildHandoff(o: { caveId: string; caveName: string; fromDevice: string; files: HandoffFile[] }): string {
  const m: Handoff = { handoff: HANDOFF_VERSION, cave_id: o.caveId, cave_name: o.caveName, from_device: o.fromDevice, files: o.files.map((f) => ({ path: f.path, size: f.size, sha256: f.sha256, ...(f.freed ? { freed: true as const } : {}) })) };
  return JSON.stringify(m, null, 1);
}

const UNREADABLE = 'Its handoff.json could not be read, so its files were not brought in.';

/** Reads a manifest, or says (as a sentence for the result line) why it is not used. */
export function parseHandoff(text: string): Handoff | { error: string } {
  let v: unknown;
  try {
    v = JSON.parse(text);
  } catch {
    return { error: UNREADABLE };
  }
  if (!v || typeof v !== 'object') return { error: UNREADABLE };
  const o = v as Record<string, unknown>;
  if (typeof o.handoff === 'number' && o.handoff > HANDOFF_VERSION) return { error: 'Its handoff.json is from a newer CaveCAD, so its files were not brought in.' };
  if (o.handoff !== HANDOFF_VERSION || typeof o.cave_id !== 'string' || !Array.isArray(o.files)) return { error: UNREADABLE };
  const files: HandoffFile[] = [];
  for (const f of o.files) {
    if (!f || typeof f !== 'object') return { error: UNREADABLE };
    const { path, size, sha256, freed } = f as Record<string, unknown>;
    const clean = typeof path === 'string' && !path.split(/[\\/]/).includes('..') ? cleanPath(path) : null;
    if (!clean || typeof size !== 'number' || typeof sha256 !== 'string' || !/^[0-9a-f]{64}$/.test(sha256)) return { error: UNREADABLE };
    if (freed !== undefined && freed !== true) return { error: UNREADABLE };
    files.push({ path: clean, size, sha256, ...(freed ? { freed: true as const } : {}) });
  }
  return { handoff: HANDOFF_VERSION, cave_id: o.cave_id, cave_name: typeof o.cave_name === 'string' ? o.cave_name : '', from_device: typeof o.from_device === 'string' ? o.from_device : '', files };
}

/** A name made safe for a file: no characters a file system refuses, one space at a time. */
const safe = (s: string, or: string): string => s.replace(/[\\/:*?"<>|]+/g, ' ').replace(/\s+/g, ' ').trim() || or;

/** The sync file's name: `<Cave name> sync (from <device>).zip`. */
export function handoffName(caveName: string, device: string): string {
  return `${safe(caveName, 'cave')} sync (from ${safe(device, 'another device')}).zip`;
}

/** The names `lib/me.svelte.ts` gives a device before the person has a name of their own (its `deviceName`): not a person. */
const DEVICE_GUESSES = ['Laptop', 'iPad', 'Phone'];

/** The person's name from `me.name`, or '' while it is still only the guess at the device. */
export function personOf(meName: string): string {
  const name = meName.trim();
  return DEVICE_GUESSES.includes(name) ? '' : name;
}

/** What kind of device this is, from what the browser says (iPadOS calls itself a Mac with touch). */
export function deviceKind(userAgent: string, platform: string, maxTouchPoints: number): string {
  if (/iPhone|iPod/.test(userAgent)) return 'iPhone';
  if (/iPad/.test(userAgent) || (/Mac/.test(platform) && maxTouchPoints > 1)) return 'iPad';
  if (/Android/.test(userAgent)) return 'Android';
  if (/Mac/.test(platform) || /Macintosh/.test(userAgent)) return 'Mac';
  if (/Win/.test(platform) || /Windows/.test(userAgent)) return 'Windows PC';
  if (/CrOS/.test(userAgent)) return 'Chromebook';
  if (/Linux/.test(platform) || /Linux/.test(userAgent)) return 'Linux PC';
  return 'device';
}

/** The device's name in sync file names and result lines: `Ana's iPhone`; with no person's name, `another device`. */
export function deviceLabel(person: string, kind: string): string {
  const name = person.trim();
  return name ? `${name}'s ${kind}` : 'another device';
}

/** Where an incoming scan page goes when this device keeps a different file at its path: `name (from <device>).ext` (`<device> n` from the second). */
export function fromDeviceName(path: string, device: string, n = 1): string {
  const slash = path.lastIndexOf('/');
  const dot = path.lastIndexOf('.');
  const mark = ` (from ${safe(device, 'another device')}${n > 1 ? ` ${n}` : ''})`;
  return dot > slash + 1 ? `${path.slice(0, dot)}${mark}${path.slice(dot)}` : `${path}${mark}`;
}

/** The package folders whose files are kept at their own path, with the kind a key there must have (`storeKind`). */
const KIND_OF_FOLDER: Record<string, 'photo' | 'lidar' | 'audio'> = { images: 'photo', lidar: 'lidar', audio: 'audio' };

/**
 * The page-store key of a package file: a scan page by `scanStoreKey` (its path inside `scans/`, under the reserved
 * `scans/` prefix when that path would read as a photo, LiDAR or voice-note key), a photo, LiDAR shot or voice note at its
 * own path when the path has that kind's shape (`storeKind`). Null for anything else (an `images/` file that is not a photo
 * key, a surface file, a path that climbs out).
 */
export function storePathOf(packagePath: string): string | null {
  if (packagePath.split(/[\\/]/).includes('..')) return null;
  const p = cleanPath(packagePath);
  if (!p) return null;
  const slash = p.indexOf('/');
  if (slash < 0) return null;
  const top = p.slice(0, slash).toLowerCase();
  const rest = p.slice(slash + 1);
  if (top === 'scans') return scanStoreKey(rest);
  const kind = KIND_OF_FOLDER[top];
  if (!kind) return null;
  const key = `${top}/${rest}`;
  return storeKind(key) === kind ? key : null;
}

/** The package path of a page-store key (the inverse of `storePathOf`): `scans/<page path>`, or the photo, LiDAR or voice-note key itself. */
export function packagePathOf(key: string): string {
  const scan = scanPathOfKey(key);
  return scan === null ? key : `scans/${scan}`;
}

/** One package file read out of a sync file, at its package path. */
export interface CopyFile {
  path: string;
  data: Uint8Array;
}

/** What a sync file holds: the cave file, its manifest's text when it has one, and the package files beside them. */
export interface CopyParts {
  cave: Uint8Array;
  /** The cave file's name in the zip. */
  caveEntry: string;
  manifest: string | null;
  files: CopyFile[];
}

const dirOf = (name: string): string => (name.includes('/') ? name.slice(0, name.lastIndexOf('/') + 1) : '');
const depth = (name: string): number => name.split('/').length;

/**
 * The parts of a sync file, from the files of its zip. Its folder is where its `handoff.json` is, else where its
 * shallowest `.cavecad` is (a Project export keeps everything in one folder named after the cave; a packed cave file has
 * it at the top). Only the package files `storePathOf` takes in that folder are kept; anything else (a DXF, notes, a path
 * that climbs out) is left out. A sentence when there is no cave file.
 */
export function readPackage(entries: { name: string; data: Uint8Array }[]): CopyParts | { error: string } {
  const manifest = entries.filter((e) => e.name === HANDOFF_FILE || e.name.endsWith(`/${HANDOFF_FILE}`)).sort((a, b) => depth(a.name) - depth(b.name))[0];
  const root = manifest ? dirOf(manifest.name) : null;
  const cave = entries.filter((e) => e.name.toLowerCase().endsWith('.cavecad') && e.data.length > 0 && (root === null || dirOf(e.name) === root)).sort((a, b) => depth(a.name) - depth(b.name))[0];
  if (!cave) return { error: 'There is no CaveCAD file in it.' };
  const base = root ?? dirOf(cave.name);
  const files: CopyFile[] = [];
  for (const e of entries) {
    if (e === cave || e === manifest || !e.name.startsWith(base)) continue;
    const at = storePathOf(e.name.slice(base.length));
    if (at !== null) files.push({ path: packagePathOf(at), data: e.data });
  }
  return { cave: cave.data, caveEntry: cave.name, manifest: manifest ? new TextDecoder().decode(manifest.data) : null, files };
}

/** A clip: a station photo whose file is a video (`images/<photo id>.mp4` or `.mov`; spec Part A, "Video clips"). */
export const isClip = (path: string): boolean => /^images\/[^/]+\.(mp4|mov)$/i.test(path);

/** A file of the sync file, proven by its own bytes (size and SHA-256 worked out here). */
export interface Incoming {
  path: string;
  size: number;
  sha256: string;
}

/** One file to write: the sync file's file `from`, kept at `to`. */
export interface FileStep {
  from: string;
  to: string;
}

/** What bringing a sync file's files in does. */
export interface FilePlan {
  /** Files to write: at their own path, or (a scan page) renamed `name (from <device>).ext` beside a different kept file. */
  write: FileStep[];
  /** Already kept here byte for byte: nothing to do. */
  same: string[];
  /** Listed in the manifest but not in the sync file. */
  missing: string[];
  /** In the sync file, but another size or hash than listed, or not listed at all: not proven, so not written. */
  unproven: string[];
  /**
   * A photo, LiDAR shot or voice note this device keeps different bytes for under the same id: this device's is kept and
   * the incoming one is named. (Renamed, it would no longer be a key of its kind, so nothing could show or play it.)
   */
  conflicting: string[];
  /** Freed on this device (a clip kept on another device): a sync never brings it back until the person asks. */
  stayFreed: string[];
}

/**
 * The plan for a sync file's files against what this device keeps (package paths). With a manifest (`listed`), only a
 * file that is in the sync file exactly as listed is proven; with none (`null`), each file stands for itself. A proven
 * file at a path not kept here is added; the same bytes are skipped; a different scan page is kept beside the kept one,
 * renamed after the device, and whatever points at the kept one is left alone (the person chooses which to use). A file
 * the sender freed is listed but neither expected nor missing; one this device freed (`freedHere`) stays freed.
 */
export function planFiles(kept: { path: string; size: number; sha?: string }[], incoming: Incoming[], listed: HandoffFile[] | null, device: string, freedHere: ReadonlySet<string> = new Set()): FilePlan {
  const plan: FilePlan = { write: [], same: [], missing: [], unproven: [], conflicting: [], stayFreed: [] };
  const have = new Map(kept.map((k) => [k.path, { size: k.size, sha: k.sha }] as const));
  let proven: Incoming[] = incoming;
  if (listed) {
    const inFile = new Map(incoming.map((f) => [f.path, f] as const));
    const named = new Set(listed.map((l) => l.path));
    proven = [];
    for (const l of listed) {
      if (l.freed) continue; // the sender freed it: not sent, not expected
      const f = inFile.get(l.path);
      if (!f) plan.missing.push(l.path);
      else if (f.size !== l.size || f.sha256 !== l.sha256) plan.unproven.push(l.path);
      else proven.push(f);
    }
    for (const f of incoming) if (!named.has(f.path)) plan.unproven.push(f.path);
  }
  for (const f of proven) {
    if (freedHere.has(f.path)) {
      plan.stayFreed.push(f.path);
      continue;
    }
    const mine = { size: f.size, sha: f.sha256 };
    for (let n = 0; ; n++) {
      const to = n === 0 ? f.path : fromDeviceName(f.path, device, n);
      const action = mergeAction(have.get(to), mine);
      if (action === 'same') {
        plan.same.push(f.path);
        break;
      }
      if (action === 'add') {
        plan.write.push({ from: f.path, to });
        have.set(to, mine);
        break;
      }
      if (!f.path.startsWith('scans/')) {
        plan.conflicting.push(f.path);
        break;
      }
    }
  }
  return plan;
}

/** A list in words: `a`, `a and b`, `a, b and c`. */
export function joinAnd(parts: string[]): string {
  return parts.length <= 1 ? parts.join('') : `${parts.slice(0, -1).join(', ')} and ${parts[parts.length - 1]}`;
}

const count = (k: number, one: string): string => `${k} ${one}${k === 1 ? '' : 's'}`;

/** Package files counted by kind, in words: `3 photos`, `1 clip`, `2 voice notes`, `12 scan pages`, `1 LiDAR shot`. */
export function fileWords(paths: string[]): string[] {
  let photos = 0;
  let clips = 0;
  let notes = 0;
  let scans = 0;
  let lidar = 0;
  for (const p of paths) {
    const top = p.split('/')[0];
    if (isClip(p)) clips++;
    else if (top === 'images') photos++;
    else if (top === 'audio') notes++;
    else if (top === 'lidar') lidar++;
    else scans++;
  }
  return [
    ...(photos ? [count(photos, 'photo')] : []),
    ...(clips ? [count(clips, 'clip')] : []),
    ...(notes ? [count(notes, 'voice note')] : []),
    ...(scans ? [count(scans, 'scan page')] : []),
    ...(lidar ? [count(lidar, 'LiDAR shot')] : []),
  ];
}

/** A problem a merge can leave, as the engine's `check_issues` door gives it (`cave_doc::validate`). Ids are text. */
export type CaveIssue =
  | { kind: 'duplicateLabel'; label: string; stations: string[] }
  | { kind: 'danglingReference'; entity: string; entityKind: string; field: string; target: string }
  | { kind: 'missingRequired'; entity: string; entityKind: string; field: string };

/** How an object of a kind (`cave_doc::Kind`) is called in a sentence. */
const KIND_WORDS: Record<string, string> = { Trip: 'trip', Station: 'station', Shot: 'shot', Feature: 'drawn line', Symbol: 'symbol', Text: 'text', Scan: 'scan page', LidarShot: 'LiDAR shot', ScanTrim: 'scan outline', Pattern: 'pattern', Photo: 'photo', VoiceNote: 'voice note' };

/**
 * What a sync left for the person to look at, in plain words: stations that share a name (two teams each made `A8`),
 * and things that point at something another device deleted. Other issues are the Check tools' business.
 */
export function issueSentences(issues: CaveIssue[]): string[] {
  const out: string[] = [];
  const dup = issues.flatMap((i) => (i.kind === 'duplicateLabel' ? [i] : []));
  if (dup.length === 1) out.push(`${dup[0].stations.length} stations share a name: ${dup[0].label}.`);
  else if (dup.length > 1) out.push(`Stations share names: ${joinAnd(dup.slice(0, 5).map((d) => `${d.label} (${d.stations.length})`))}${dup.length > 5 ? ' and more' : ''}.`);
  const by = new Map<string, number>();
  for (const i of issues) if (i.kind === 'danglingReference') by.set(i.entityKind, (by.get(i.entityKind) ?? 0) + 1);
  if (by.size) {
    const total = [...by.values()].reduce((a, b) => a + b, 0);
    const words = [...by].map(([k, n]) => count(n, KIND_WORDS[k] ?? k.toLowerCase()));
    out.push(`${joinAnd(words)} ${total === 1 ? 'points' : 'point'} at something deleted on another device.`);
  }
  return out;
}

const some = (paths: string[]): string => `${paths.slice(0, 3).join(', ')}${paths.length > 3 ? '…' : ''}`;

/** What a sync did, for its one line. */
export interface SyncSummary {
  /** Ops that were new to this cave. */
  changes: number;
  /** Package paths written. */
  written: string[];
  /** The sending device's name ('' when the sync file does not say). */
  from: string;
  /** The cave's name when it was added to the shelf as a new cave, else ''. */
  newCave: string;
  missing: string[];
  unproven: string[];
  conflicting: string[];
  /** Files that did not fit in this device's store, and why (in words). */
  notKept: string[];
  notKeptWhy: string;
  /** Why the sync file's manifest was not used, or ''. */
  note: string;
  /** What the cave holds after the sync that a person should look at (`engine.checkIssues()`). */
  issues: CaveIssue[];
  /** A last sentence (on the phone: where the sync file can be deleted), or ''. */
  tail: string;
}

/**
 * The one line that says what came in: `Synced: 42 new changes and 3 photos from Nathan's iPhone`, `Already in sync`, or
 * `Added <cave> to your caves with …` for a cave new to this device; then what was skipped, by name, and what the
 * merge left to look at (shared station names, references to deleted things).
 */
export function resultLine(s: SyncSummary): string {
  const parts = [...(s.changes ? [count(s.changes, 'new change')] : []), ...fileWords(s.written)];
  const from = s.from ? ` from ${s.from}` : '';
  const line = s.newCave ? `Added ${s.newCave} to your caves${parts.length ? ` with ${joinAnd(parts)}` : ''}${from}` : parts.length ? `Synced: ${joinAnd(parts)}${from}` : 'Already in sync';
  const more: string[] = [];
  if (s.note) more.push(s.note);
  if (s.missing.length) more.push(`Not in the sync file, so skipped: ${some(s.missing)}.`);
  if (s.unproven.length) more.push(`Not as the sync file lists ${s.unproven.length === 1 ? 'it' : 'them'}, so skipped: ${some(s.unproven)}.`);
  if (s.conflicting.length) more.push(`A different file is already kept here under the same name, so this device's was kept: ${some(s.conflicting)}.`);
  if (s.notKept.length) more.push(`${s.notKeptWhy ? `${s.notKeptWhy} ` : ''}Not kept: ${some(s.notKept)}.`);
  more.push(...issueSentences(s.issues));
  if (s.tail) more.push(s.tail);
  return more.length ? `${line}. ${more.join(' ')}` : line;
}

/** One object a sync's applied ops touched, as the engine's `merge_image_report` door lists it. */
export interface Touched {
  id: string;
  /** `cave_doc::Kind` by its Rust name: `Station`, `Trip`, `Shot`, `Photo`, `VoiceNote`, `Feature`, … */
  kind: string;
  change: 'new' | 'changed' | 'removed';
  /** A station's label or a trip's name, else ''. */
  name: string;
}

/** The kinds a sync's Details list names, in order: the title, the engine kinds it gathers, and whether names are shown. */
const DETAIL_GROUPS: { title: string; kinds: string[]; named: boolean }[] = [
  { title: 'Stations', kinds: ['Station'], named: true },
  { title: 'Trips', kinds: ['Trip'], named: true },
  { title: 'Shots', kinds: ['Shot'], named: false },
  { title: 'Photos and clips', kinds: ['Photo'], named: false },
  { title: 'Voice notes', kinds: ['VoiceNote'], named: false },
  { title: 'Sketches', kinds: ['Feature', 'Symbol', 'Text'], named: false },
];

/** Names in a list, the first `max` and then `and N more`. */
export function capNames(names: string[], max = 5): string {
  return names.length <= max ? names.join(', ') : `${names.slice(0, max).join(', ')} and ${names.length - max} more`;
}

/**
 * A sync's Details: what came in, one line per kind (`Stations: 2 new (A9, A10), 1 changed (A2)`; names for stations and
 * trips, capped), the files written, then the files skipped and the clashes, all from what the merge applied and the file
 * plan (nothing is stored). `Nothing new.` when there is nothing to list.
 */
export function syncDetails(touched: Touched[], s: Pick<SyncSummary, 'written' | 'missing' | 'unproven' | 'conflicting' | 'notKept' | 'notKeptWhy' | 'issues'>): string[] {
  const out: string[] = [];
  for (const g of DETAIL_GROUPS) {
    const mine = touched.filter((t) => g.kinds.includes(t.kind));
    const parts = (['new', 'changed', 'removed'] as const).flatMap((change) => {
      const of = mine.filter((t) => t.change === change);
      if (!of.length) return [];
      const names = g.named ? of.map((t) => t.name).filter(Boolean) : [];
      return [`${of.length} ${change}${names.length ? ` (${capNames(names)})` : ''}`];
    });
    if (parts.length) out.push(`${g.title}: ${parts.join(', ')}`);
  }
  const files = fileWords(s.written);
  if (files.length) out.push(`Files: ${joinAnd(files)}`);
  if (s.missing.length) out.push(`Skipped, not in the sync file: ${capNames(s.missing)}`);
  if (s.unproven.length) out.push(`Skipped, not as the sync file lists them: ${capNames(s.unproven)}`);
  if (s.conflicting.length) out.push(`Kept this device's file, skipped the one with the same name: ${capNames(s.conflicting)}`);
  if (s.notKept.length) out.push(`Not kept: ${capNames(s.notKept)}${s.notKeptWhy ? `. ${s.notKeptWhy}` : ''}`);
  out.push(...issueSentences(s.issues));
  return out.length ? out : ['Nothing new.'];
}

/** SHA-256 of the bytes, lowercase hex. */
export async function sha256Hex(bytes: Uint8Array): Promise<string> {
  const d = await crypto.subtle.digest('SHA-256', bytes.slice());
  return Array.from(new Uint8Array(d), (b) => b.toString(16).padStart(2, '0')).join('');
}
```

- [ ] **Step 4: Run the check and see it pass.**

Run: `cd apps/web && npm run test:handoff`
Expected: last line `handoff ok`, exit 0.

Run: `cd apps/web && npm run test:localpages && npx svelte-check`
Expected: `localpages` check passes; svelte-check `found 0 errors`.

- [ ] **Step 5: Commit.**

```bash
git add apps/web/src/lib/handoff.ts apps/web/tests/handoff.check.ts apps/web/package.json
git commit -m "$(cat <<'EOF'
web: the sync file's rules (manifest, name, store keys incl. voice notes, file plan, result line), browser-free and checked

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>
EOF
)"
```

---

### Task 3: Engine doors, cave ids on the shelf, a synced-in cave on screen

**Goal:** The web app can merge a sync file's cave and tell another cave from a failure (`engine.mergeCopy`), read what the merge left to look at (`engine.checkIssues`, Task 1's door), find the shelf cave whose file is a given `cave_id` (`ShelfRecord.caveId`, `caveIdOf`, `shelfCaveWithId`), and put a cave the shelf does not keep yet on screen (`openImageAsNew`).

**Files:**
- Modify: `apps/web/src/lib/engine.ts` (the wasm import list, line 3; after `mergeImage`, lines 932-936; imports at the top, after line 2)
- Modify: `apps/web/src/lib/readonly.ts` (READS list, line 222)
- Modify: `apps/web/src/lib/shelf.svelte.ts` (`ShelfRecord`, lines 25-69; `storeNow`, lines 839-840; new functions before `shelfRoomIds`, line 1113)
- Modify: `apps/web/src/lib/caves.ts` (new `openImageAsNew` after `landed`, lines 27-46)
- Test: `apps/web/tests/readonly.check.ts` (existing: every engine method is a read or a write), `npx svelte-check`

**Acceptance Criteria:**
- [ ] `engine.mergeCopy(image)` merges through Task 1's `merge_image_report` and returns `{ ok: true, added, touched }` or `{ ok: false, error, otherCave }`, `otherCave` true exactly for `NOT_THIS_CAVE`.
- [ ] `engine.checkIssues()` returns the `check_issues` door's array as `CaveIssue[]` (type from `handoff.ts`).
- [ ] `mergeCopy` and `checkIssues` are listed in `READS` beside `mergeImage`; `npm run test:readonly` passes.
- [ ] Every save (`storeNow`) notes the written file's `cave_id` on the record (`rec.caveId`, from `engine.caveId()`).
- [ ] `shelfCaveWithId(id)` finds a record by its `caveId`, reading and remembering it once for a record that has none.
- [ ] `openImageAsNew(file, name)` puts the cave on screen through `openImage` (so a newer file's carry and lock and the file check apply) with no shelf record (`shelf.currentId === ''`), or returns the engine's reason, leaving the cave on screen as it was.
- [ ] `npx svelte-check` finds 0 errors.

**Verify:** `cd apps/web && npm run test:readonly && npx svelte-check` → `readonly` check passes and `svelte-check found 0 errors`

**Steps:**

- [ ] **Step 1: The failing check.** Add the door to `engine.ts` first, without listing it: in `apps/web/src/lib/engine.ts`, after the `mergeImage` entry (ends at line 936), add

```ts
  /** Merges the cave of a sync file from another device into the open one: how many changes were new, or why not (`otherCave`: it is another cave's, and nothing changed). */
  mergeCopy: (image: string): { ok: true; added: number; touched: Touched[] } | { ok: false; error: string; otherCave: boolean } => {
    const r = merge_image_report(image);
    if (!r.startsWith('error:')) {
      const j = JSON.parse(r) as { added: number; touched: Touched[] };
      return { ok: true, added: j.added, touched: j.touched }; // what the applied ops touched: the sync's Details
    }
    const error = r.replace(/^error: /, '');
    return { ok: false, error, otherCave: error === NOT_THIS_CAVE };
  },
  /** What the open cave holds that a person should look at after a sync (`cave_doc::validate`): shared station names, references to deleted things, empty required fields. */
  checkIssues: (): CaveIssue[] => JSON.parse(check_issues()),
```

add `check_issues, merge_image_report` to the `'../wasm/cave_wasm.js'` import list (line 3) after `file_cave_id`, and after the existing imports at the top of the file add `import { NOT_THIS_CAVE, type CaveIssue, type Touched } from './handoff';`.

Run: `cd apps/web && npm run test:readonly`
Expected: `FAIL engine.mergeCopy must be listed as a read or as a write in lib/readonly.ts (reads: false, writes: false)` and the same for `engine.checkIssues`

- [ ] **Step 2: List it.** In `apps/web/src/lib/readonly.ts`, after the line `  'mergeImage', // brings another copy's edits into the open cave`, add:

```ts
  'mergeCopy', // brings a sync file's changes into the open cave, as mergeImage
  'checkIssues',
```

Run: `cd apps/web && npm run test:readonly`
Expected: passes (exit 0).

- [ ] **Step 3: Cave ids on the shelf.** In `apps/web/src/lib/shelf.svelte.ts`, in `ShelfRecord`, after `backupOf?: string;` (line 68), add

```ts
  /**
   * The `cave_id` written in the kept file (not always this record's id: a cave opened from a file keeps the file's id),
   * which a sync file from another device is matched by. Absent on records kept before sync files were matched: read
   * once from the file (`caveIdOf`).
   */
  caveId?: string;
```

In `storeNow` (the body of `storeOpenCave`), replace (lines 839-840)

```ts
    const image = engine.fileImage(rec.id, rec.name, `cavecad-rs ${engine.version()}`);
    if (image.startsWith('error:')) throw new Error(image);
```

with

```ts
    const image = engine.fileImage(rec.id, rec.name, `cavecad-rs ${engine.version()}`);
    if (image.startsWith('error:')) throw new Error(image);
    const caveId = engine.caveId(); // written by the image above at the latest
    if (caveId) rec.caveId = caveId; // what a sync file from another device finds this cave by (handoff-flow.ts)
```

Before the doc comment of `shelfRoomIds` add:

```ts
/**
 * The `cave_id` written in a kept cave's file. A record kept before cave ids were noted is read once from its file and
 * remembered. '' when the file cannot be read (it is tried again next time).
 */
export async function caveIdOf(rec: ShelfRecord): Promise<string> {
  if (rec.caveId !== undefined) return rec.caveId;
  const got = await imageOf(rec.id, true);
  if (!got || !('image' in got)) return '';
  const id = got.caveId;
  const next: ShelfRecord = { ...rec, caveId: id };
  try {
    await put(next, null);
  } catch {
    /* read again next time */
  }
  shelf.records = shelf.records.map((r) => (r.id === rec.id ? next : r));
  return id;
}

/** The kept cave whose file is cave `caveId` (only caves this person may see), or null. */
export async function shelfCaveWithId(caveId: string): Promise<ShelfRecord | null> {
  if (!caveId) return null;
  for (const rec of [...shelf.records]) {
    if ((await caveIdOf(rec)) === caveId) return shelf.records.find((r) => r.id === rec.id) ?? rec;
  }
  return null;
}
```

- [ ] **Step 4: A brought-in cave on screen.** In `apps/web/src/lib/caves.ts`, after the `landed` function (ends at line 46), add (`openImage` is already imported from `./openfile`, line 24):

```ts
/**
 * Puts a cave file's tables on screen as a cave this shelf does not keep yet (synced in from another device), as
 * a recovered cave is landed: through `openImage`, then with no record until the caller keeps it (`storeOpenCave`). A
 * sentence when it could not; the cave on screen is then left as it was.
 */
export function openImageAsNew(file: { image: string; carry: Uint8Array | null }, name: string): string | null {
  const opened = openImage(file);
  if (opened) return opened;
  shelf.currentId = '';
  landed(name);
  return null;
}
```

- [ ] **Step 5: Checks.**

Run: `cd apps/web && npm run test:readonly && npm run test:handoff && npm run test:shelfowner && npx svelte-check`
Expected: the three checks pass; `svelte-check found 0 errors`.

- [ ] **Step 6: Commit.**

```bash
git add apps/web/src/lib/engine.ts apps/web/src/lib/readonly.ts apps/web/src/lib/shelf.svelte.ts apps/web/src/lib/caves.ts
git commit -m "$(cat <<'EOF'
web: mergeCopy and checkIssues doors, cave ids noted on shelf records, a synced-in cave on screen

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>
EOF
)"
```

---

### Task 4: Project export entries shared, the Open seam, surface adoption

**Goal:** `files.ts` exposes the Project export's zip entries (with or without the DXF) for Send to reuse, a way to adopt surface parts that came with a sync file, and a seam through which Open hands a zip to sync before opening it as a new cave.

**Files:**
- Modify: `apps/web/src/lib/files.ts` (imports, line 19; after `setSurfaceAdopter`, line 205; `openPicked`, line 279; `exportProject`, lines 527-540)
- Test: `npm run test:zip`, `npx svelte-check` (behaviour of Open and Project export unchanged; the seam is exercised in Task 7)

**Acceptance Criteria:**
- [ ] `projectZipEntries(base, withDxf)` gives `<base>/<base>.cavecad` first, then `<base>/<base>.dxf` when asked, then `<base>/scans/<path>` for each scan page on show.
- [ ] `exportProject` builds its zip from `projectZipEntries(base, true)` and says the same as before.
- [ ] `setSyncRouter(fn)` sets what Open asks first for a zip that is not a TopoDroid survey and is not read from a cave's folder; a non-null answer is Open's answer.
- [ ] `adoptSurfaceParts(p)` hands surface parts to the surface module's adopter.
- [ ] `npx svelte-check` finds 0 errors; `npm run test:zip` passes.

**Verify:** `cd apps/web && npm run test:zip && npx svelte-check` → zip check passes and `svelte-check found 0 errors`

**Steps:**

- [ ] **Step 1: Imports.** In `apps/web/src/lib/files.ts` change line 19 `import { zip } from './zip';` to

```ts
import { zip, type ZipEntry } from './zip';
```

- [ ] **Step 2: Surface adoption and the Open seam.** After `export function setSurfaceAdopter(…)` (line 205) add:

```ts
/** Adopts surface files that came with a cave synced in from another device (as Open does with a file's own). */
export async function adoptSurfaceParts(p: SurfaceParts): Promise<void> {
  await adoptSurface(p);
}

// The seam sync plugs into (handoff-flow.ts sets it when it loads), so this file never imports it: a sync file of a cave
// this shelf keeps, or any sync file, is synced in instead of opened as a second cave.
let routeSync: (name: string, bytes: Uint8Array) => Promise<{ ok: boolean; message: string } | null> = async () => null;
/** Where Open asks first what to do with a zip (null: open it as before). */
export function setSyncRouter(fn: (name: string, bytes: Uint8Array) => Promise<{ ok: boolean; message: string } | null>): void {
  routeSync = fn;
}
```

In `openPicked`, after the line `const topodroid = picked.bytes[0] === 0x50 && picked.bytes[1] === 0x4b ? topodroidFiles(await unzip(picked.bytes)) : null;` add:

```ts
  if (!topodroid && !home && picked.bytes[0] === 0x50 && picked.bytes[1] === 0x4b) {
    // a sync file of a cave already on the shelf is merged into it: a second cave of one cave is never made by accident
    const routed = await routeSync(picked.name, picked.bytes);
    if (routed) return routed;
  }
```

(A zip the router turns down, a damaged one included, goes on as before: Open's own recovery of a damaged file is untouched.)

- [ ] **Step 3: Shared Project export entries.** Replace the whole `exportProject` function with its doc comment (lines 527-540) with:

```ts
/** The folder name a whole-project zip and a sync file use: the cave's file name without its extension, made safe. */
export const projectBase = (): string => safeName(stem(cave.fileName));

/**
 * The Project export's files, all under `<base>/`: the cave file (without scans: they go beside it), its DXF when asked,
 * and every scan page on show at `scans/<path>`. Sync uses them without the DXF.
 */
export async function projectZipEntries(base: string, withDxf: boolean): Promise<ZipEntry[]> {
  const entries: ZipEntry[] = [{ name: `${base}/${base}${EXT}`, data: await caveBytes(false, option('saveSurface', true)) }];
  if (withDxf) entries.push({ name: `${base}/${base}.dxf`, data: new TextEncoder().encode(engine.saveDxf(cave.adjusted)) });
  for (const path of scans.paths) {
    const f = fileOf(path);
    if (f) entries.push({ name: `${base}/scans/${path}`, data: new Uint8Array(await f.arrayBuffer()) });
  }
  return entries;
}

/** Exports the whole project: the cave, its DXF and everything in the scans folder, as one zip. */
export async function exportProject(): Promise<string | null> {
  if (!cave.hasCave) return 'Nothing to export: no cave is open.';
  const base = projectBase();
  const entries = await projectZipEntries(base, true);
  const name = await writeNew(`${base}-project.zip`, zip(entries), 'application/zip', [{ description: 'Project folder (zip)', accept: { 'application/zip': ['.zip'] } }]);
  return name ? `Exported ${name}: the cave, its DXF and ${entries.length - 2} scan page${entries.length === 3 ? '' : 's'}` : null;
}
```

- [ ] **Step 4: Checks.**

Run: `cd apps/web && npm run test:zip && npm run test:cavefile && npx svelte-check`
Expected: both checks pass; `svelte-check found 0 errors`.

Run by hand: `cd apps/web && npm run dev`, open http://localhost:5173, open Pitfall Cave, Export > Whole project…: the zip holds `Pitfall Cave/Pitfall Cave.cavecad` and `Pitfall Cave/Pitfall Cave.dxf` as before.

- [ ] **Step 5: Commit.**

```bash
git add apps/web/src/lib/files.ts
git commit -m "$(cat <<'EOF'
web: Project export entries shared, a seam for Open to sync files in, surface adoption for synced caves

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>
EOF
)"
```

---

### Task 5: Desktop: sync file dialogs, a safe delete, package files written into a cave's folder

**Goal:** The desktop app saves a sync file where the person chooses (Save dialog), picks one to sync from (Open dialog) and, after a sync that went through, offers once to delete exactly that file ("Delete the sync file?" Delete / Keep); the page never names a path. It also writes a synced scan page, photo, LiDAR shot or voice note into the cave folder's `scans/`, `images/`, `lidar/` or `audio/` without ever replacing a file, reusing the photos plan's `files::write_photo` and the voice notes plan's `files::write_audio`. Blocked on the station photos plan's Task 8 (`write_checked`, `write_photo`, `photo_file` in `files.rs`) and the voice notes plan's Tasks 2 and 8 (`cave_folder::AUDIO`, `files::write_audio`).

**Files:**
- Modify: `apps/desktop/src-tauri/src/files.rs` (after `write_photo` from the photos plan; tests module, line 196)
- Modify: `apps/desktop/src-tauri/src/cavefolder.rs` (after `write_export`, lines 165-178; tests module, line 199)
- Modify: `apps/desktop/src-tauri/src/lib.rs` (imports lines 20-25; new commands after `write_export`, lines 222-229; `run`: `.manage(Links::default())` line 307, `generate_handler!` lines 336-372; new tests module at the end)
- Modify: `apps/web/src/lib/desktop.ts` (after `writeExportNative`, line 63)
- Test: `apps/desktop/src-tauri/src/files.rs`, `cavefolder.rs`, `lib.rs` test modules

**Acceptance Criteria:**
- [ ] `files::write_lidar` writes a `.cvcap` with `write_checked`'s rules (no replacing, `name (2).ext`, same bytes left, nothing outside the root, the folder made only when the cave folder holding it exists) and refuses any other kind.
- [ ] `files::delete_sync_file` deletes only a plain `.zip` or `.cavecad` file: never another kind, a folder, or a link (the link's target stays); a missing file errs.
- [ ] `cavefolder::write_package(folder, sub, rel, bytes)` accepts only `scans`, `images`, `lidar`, `audio`, uses the folder's existing subfolder whatever its case (`Scans`), makes it when missing, writes through `files::write` / `files::write_photo` / `files::write_lidar` / `files::write_audio`, and refuses a missing cave folder.
- [ ] `write_saved_to` writes the chosen target once; a second call errs with `no place was chosen`.
- [ ] Commands `pick_save_target`, `write_saved`, `pick_sync_file`, `read_sync_file`, `offer_delete_sync_file`, `write_package` are registered; `offer_delete_sync_file` acts only on the path `pick_sync_file` returned, once, and only after the person pressed Delete.
- [ ] `saveAsNative`, `pickSyncFileNative`, `readSyncFileNative`, `offerDeleteSyncFileNative`, `writePackageNative` exist in `desktop.ts`.
- [ ] `cargo test` and `cargo clippy --all-targets -- -D warnings` pass in `apps/desktop/src-tauri`; `npm run build:debug` builds the `.app`.

**Verify:** `cd apps/desktop/src-tauri && cargo test` → `test result: ok.` with `lidar_shots_are_written_and_nothing_else`, `only_a_picked_sync_file_is_deleted`, `package_files_go_into_their_subfolder`, `a_save_target_is_written_once` listed as `ok`

**Steps:**

- [ ] **Step 1: Failing tests.** At the end of the `tests` module in `apps/desktop/src-tauri/src/files.rs` add:

```rust
    #[test]
    fn lidar_shots_are_written_and_nothing_else() {
        let root = tree("lidar");
        let lidar = root.join("lidar");
        assert_eq!(write_lidar(&lidar, "s1.cvcap", b"shot").unwrap(), "s1.cvcap");
        assert_eq!(write_lidar(&lidar, "s1.cvcap", b"shot").unwrap(), "s1.cvcap", "the same bytes are left");
        assert_eq!(write_lidar(&lidar, "s1.cvcap", b"other").unwrap(), "s1 (2).cvcap", "never replaced");
        assert_eq!(fs::read(lidar.join("s1.cvcap")).unwrap(), b"shot");
        assert!(write_lidar(&lidar, "notes.txt", b"x").is_err(), "not a LiDAR shot");
        assert!(write_lidar(&lidar, "../s.cvcap", b"x").is_err(), "outside the folder");
        assert!(
            write_lidar(&root.join("gone/lidar"), "s.cvcap", b"x").is_err(),
            "a cave folder that is not there is never made"
        );
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn only_a_picked_sync_file_is_deleted() {
        let root = tree("syncdel");
        let zip = root.join("Pit sync (from Phone).zip");
        fs::write(&zip, b"zip").unwrap();
        delete_sync_file(&zip).unwrap();
        assert!(!zip.exists());
        assert!(delete_sync_file(&root.join("cover.JPG")).is_err(), "only a .zip or .cavecad");
        assert!(root.join("cover.JPG").exists());
        fs::create_dir(root.join("folder.zip")).unwrap();
        assert!(delete_sync_file(&root.join("folder.zip")).is_err(), "never a folder");
        #[cfg(unix)]
        {
            let target = root.join("real.cavecad");
            fs::write(&target, b"cave").unwrap();
            std::os::unix::fs::symlink(&target, root.join("link.cavecad")).unwrap();
            assert!(delete_sync_file(&root.join("link.cavecad")).is_err(), "never through a link");
            assert!(target.exists());
        }
        assert!(delete_sync_file(&root.join("gone.zip")).is_err());
        let _ = fs::remove_dir_all(root);
    }
```

At the end of the `tests` module in `apps/desktop/src-tauri/src/cavefolder.rs` add:

```rust
    #[test]
    fn package_files_go_into_their_subfolder() {
        const PID: &str = "01J9Z8Q4V6W2X3Y4Z5A6B7C8D9";
        let root = temp("package");
        let folder = root.join("Pit");
        fs::create_dir_all(folder.join("Scans")).unwrap();
        let photo = format!("{PID}.heic");
        assert_eq!(write_package(&folder, "images", &photo, b"photo").unwrap(), photo);
        assert_eq!(fs::read(folder.join("images").join(&photo)).unwrap(), b"photo");
        assert_eq!(write_package(&folder, "scans", "Trip 1/p.png", b"page").unwrap(), "Trip 1/p.png");
        assert_eq!(
            fs::read(folder.join("Scans/Trip 1/p.png")).unwrap(),
            b"page",
            "an existing Scans folder is used whatever its case"
        );
        assert_eq!(write_package(&folder, "lidar", "s.cvcap", b"shot").unwrap(), "s.cvcap");
        let note = format!("{PID}.m4a");
        assert_eq!(write_package(&folder, "audio", &note, b"voice").unwrap(), note);
        assert_eq!(fs::read(folder.join("audio").join(&note)).unwrap(), b"voice");
        assert!(write_package(&folder, "images", "notes.txt", b"x").is_err(), "images/ takes photos only");
        assert!(write_package(&folder, "exports", "x.zip", b"x").is_err());
        assert!(write_package(&folder, "images", "../x.jpg", b"x").is_err());
        assert!(write_package(&root.join("missing"), "images", &photo, b"x").is_err());
        let _ = fs::remove_dir_all(root);
    }
```

At the end of `apps/desktop/src-tauri/src/lib.rs` add:

```rust
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_save_target_is_written_once() {
        let dir = std::env::temp_dir().join(format!("cavecad-save-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let target = SaveTarget::default();
        *target.0.lock().unwrap() = Some(dir.join("Pit sync (from Phone).zip"));
        let wrote = write_saved_to(&target, b"zip").unwrap();
        assert!(wrote.ends_with("Pit sync (from Phone).zip"));
        assert_eq!(std::fs::read(dir.join("Pit sync (from Phone).zip")).unwrap(), b"zip");
        assert_eq!(write_saved_to(&target, b"again").unwrap_err(), "no place was chosen");
        let _ = std::fs::remove_dir_all(dir);
    }
}
```

Run: `cd apps/desktop/src-tauri && cargo test`
Expected: compile errors: `cannot find function write_lidar`, `cannot find function delete_sync_file`, `cannot find function write_package`, `cannot find struct SaveTarget`, `cannot find function write_saved_to`.

- [ ] **Step 2: `write_lidar` and `delete_sync_file`.** In `apps/desktop/src-tauri/src/files.rs`, after `write_photo` (photos plan, Task 8) add:

```rust
/// A LiDAR shot from CaveCAD Capture: a `.cvcap` file.
fn lidar_file(name: &str) -> bool {
    Path::new(name)
        .extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| e.eq_ignore_ascii_case("cvcap"))
}

/// Writes a LiDAR shot into a cave's `lidar/` folder `root`, never replacing anything (see [`write_checked`]). `lidar/`
/// is made when the cave folder holding it exists; a cave folder that is not there is never made.
pub fn write_lidar(root: &Path, rel: &str, bytes: &[u8]) -> io::Result<String> {
    if !root.exists() && root.parent().is_some_and(Path::is_dir) {
        fs::create_dir(root)?;
    }
    write_checked(root, rel, bytes, lidar_file, "LiDAR shot")
}

/// Deletes a sync file the person picked in the app's own open dialog, after they said so: only a plain file (not a
/// folder, not a link) named `.zip` or `.cavecad`.
pub fn delete_sync_file(path: &Path) -> io::Result<()> {
    let named = path
        .extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| e.eq_ignore_ascii_case("zip") || e.eq_ignore_ascii_case("cavecad"));
    if !named {
        return Err(io::Error::other("only a .zip or .cavecad sync file is deleted"));
    }
    if !fs::symlink_metadata(path)?.is_file() {
        return Err(io::Error::other("that is not a plain file"));
    }
    fs::remove_file(path)
}
```

- [ ] **Step 3: `write_package`.** In `apps/desktop/src-tauri/src/cavefolder.rs`, after `write_export` add:

```rust
/// Writes a file of the cave's package (a scan page, a photo, a LiDAR shot, a voice note) into the cave folder's `scans/`,
/// `images/`, `lidar/` or `audio/` (`sub`), found whatever its case and made when missing, at `rel` inside it, through the
/// writer for that kind ([`crate::files::write`], [`crate::files::write_photo`], [`crate::files::write_lidar`],
/// [`crate::files::write_audio`]): nothing is ever replaced. Gives back its path from that subfolder.
pub fn write_package(folder: &Path, sub: &str, rel: &str, bytes: &[u8]) -> io::Result<String> {
    let Some(sub) = [cave_folder::SCANS, cave_folder::IMAGES, cave_folder::LIDAR, cave_folder::AUDIO]
        .into_iter()
        .find(|s| *s == sub)
    else {
        return Err(io::Error::other(
            "only scans, images, lidar and audio take package files",
        ));
    };
    if !folder.is_dir() {
        return Err(io::Error::other("the cave's folder is not there"));
    }
    let top = names_in(folder)?.unwrap_or_default();
    let dir = folder.join(cave_folder::find(&refs(&top), sub).unwrap_or(sub));
    fs::create_dir_all(&dir)?;
    match sub {
        cave_folder::IMAGES => crate::files::write_photo(&dir, rel, bytes),
        cave_folder::LIDAR => crate::files::write_lidar(&dir, rel, bytes),
        cave_folder::AUDIO => crate::files::write_audio(&dir, rel, bytes),
        _ => crate::files::write(&dir, rel, bytes),
    }
}
```

- [ ] **Step 4: The commands.** In `apps/desktop/src-tauri/src/lib.rs`, after the `write_export` command add:

```rust
/// Where the last Save dialog said a sync file goes (`pick_save_target` sets it, `write_saved` writes there once). The
/// page never names a path itself.
#[derive(Default)]
struct SaveTarget(Mutex<Option<PathBuf>>);

/// The sync file the person last picked in the app's own open dialog (`pick_sync_file`): the only file
/// `read_sync_file` reads and `offer_delete_sync_file` may delete.
#[derive(Default)]
struct SyncFile(Mutex<Option<PathBuf>>);

/// Shows the system's Save dialog for a sync file named `name` (a zip). True when a place was chosen; the bytes follow
/// with `write_saved`. The iPad has no Save dialog (the page uses the share sheet there): always false.
#[tauri::command]
async fn pick_save_target(
    app: AppHandle,
    target: State<'_, SaveTarget>,
    name: String,
) -> Result<bool, String> {
    let picked = save_from(
        app.dialog()
            .file()
            .set_title("Sync to phone")
            .set_file_name(name)
            .add_filter("CaveCAD sync file", &["zip"]),
    );
    let chosen = picked.is_some();
    *target.0.lock().unwrap() = picked;
    Ok(chosen)
}

#[cfg(desktop)]
fn save_from<R: tauri::Runtime>(
    dialog: tauri_plugin_dialog::FileDialogBuilder<R>,
) -> Option<PathBuf> {
    dialog.blocking_save_file().and_then(|p| p.into_path().ok())
}

#[cfg(mobile)]
fn save_from<R: tauri::Runtime>(
    _dialog: tauri_plugin_dialog::FileDialogBuilder<R>,
) -> Option<PathBuf> {
    None
}

/// Writes `bytes` where the last Save dialog chose, once. Gives back that path.
fn write_saved_to(target: &SaveTarget, bytes: &[u8]) -> Result<String, String> {
    let path = target
        .0
        .lock()
        .unwrap()
        .take()
        .ok_or("no place was chosen")?;
    std::fs::write(&path, bytes).map_err(|e| e.to_string())?;
    Ok(path.to_string_lossy().into_owned())
}

/// Writes the sync file's bytes (the body) where the last Save dialog chose. Gives back where it went.
#[tauri::command]
fn write_saved(target: State<SaveTarget>, request: Request) -> Result<String, String> {
    write_saved_to(&target, body(&request)?)
}

/// Shows the system's open dialog for a sync file (`.zip` or `.cavecad`) and remembers the pick. Its real path, or
/// `None` when cancelled (always on the iPad, where the page uses its own file picker).
#[tauri::command]
async fn pick_sync_file(app: AppHandle, picked: State<'_, SyncFile>) -> Result<Option<String>, String> {
    let path = open_from(
        app.dialog()
            .file()
            .set_title("Sync from phone")
            .add_filter("CaveCAD sync file", &["zip", "cavecad"]),
    );
    *picked.0.lock().unwrap() = path.clone();
    Ok(path.map(|p| p.to_string_lossy().into_owned()))
}

#[cfg(desktop)]
fn open_from<R: tauri::Runtime>(
    dialog: tauri_plugin_dialog::FileDialogBuilder<R>,
) -> Option<PathBuf> {
    dialog.blocking_pick_file().and_then(|p| p.into_path().ok())
}

#[cfg(mobile)]
fn open_from<R: tauri::Runtime>(
    _dialog: tauri_plugin_dialog::FileDialogBuilder<R>,
) -> Option<PathBuf> {
    None
}

/// The bytes of the sync file `pick_sync_file` remembered.
#[tauri::command]
async fn read_sync_file(picked: State<'_, SyncFile>) -> Result<Response, String> {
    let path = picked
        .0
        .lock()
        .unwrap()
        .clone()
        .ok_or("no sync file was chosen")?;
    std::fs::read(path).map(Response::new).map_err(|e| e.to_string())
}

/// After a sync from the picked file went through: asks once "Delete the sync file?" (Delete / Keep) and deletes it on
/// Delete ([`files::delete_sync_file`]). Only that one file, and only once: the pick is forgotten either way. True when
/// it was deleted.
#[tauri::command]
async fn offer_delete_sync_file(app: AppHandle, picked: State<'_, SyncFile>) -> Result<bool, String> {
    let Some(path) = picked.0.lock().unwrap().take() else {
        return Ok(false);
    };
    let name = path
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    if !ask_delete(&app, &name) {
        return Ok(false);
    }
    files::delete_sync_file(&path).map_err(|e| e.to_string())?;
    Ok(true)
}

#[cfg(desktop)]
fn ask_delete(app: &AppHandle, name: &str) -> bool {
    use tauri_plugin_dialog::MessageDialogButtons;
    app.dialog()
        .message(format!("{name} has been synced into CaveCAD. You do not need it any more."))
        .title("Delete the sync file?")
        .buttons(MessageDialogButtons::OkCancelCustom(
            "Delete".into(),
            "Keep".into(),
        ))
        .blocking_show()
}

#[cfg(mobile)]
fn ask_delete(_app: &AppHandle, _name: &str) -> bool {
    false
}

/// Writes a file of the cave's package into its folder (bytes in the body; `x-folder`, `x-sub` (`scans`, `images`,
/// `lidar` or `audio`) and `x-rel` in headers), never replacing anything. Gives back its path from that subfolder.
#[tauri::command]
fn write_package(request: Request) -> Result<String, String> {
    let folder = header(&request, "x-folder")?;
    let sub = header(&request, "x-sub")?;
    let rel = header(&request, "x-rel")?;
    cavefolder::write_package(&PathBuf::from(folder), &sub, &rel, body(&request)?)
        .map_err(|e| e.to_string())
}
```

In `run`, add `.manage(SaveTarget::default())` and `.manage(SyncFile::default())` after `.manage(Links::default())` (line 307), and add to `tauri::generate_handler![…]` after `close_now,` (line 352):

```rust
            pick_save_target,
            write_saved,
            pick_sync_file,
            read_sync_file,
            offer_delete_sync_file,
            write_package,
```

- [ ] **Step 5: The web doors.** In `apps/web/src/lib/desktop.ts`, after `writeExportNative` (line 63) add:

```ts
/** Saves a sync file where the person chooses with the system's Save dialog. Where it went, or `null` if cancelled. */
export async function saveAsNative(name: string, bytes: Uint8Array): Promise<string | null> {
  if (!(await call<boolean>('pick_save_target', { name }))) return null;
  return send<string>('write_saved', bytes, {});
}

/** Asks for a sync file with the system's open dialog. Its real path (the app remembers it), or `null` if cancelled. */
export const pickSyncFileNative = (): Promise<string | null> => call('pick_sync_file');

/** The bytes of the sync file just picked. */
export const readSyncFileNative = (): Promise<ArrayBuffer> => call('read_sync_file');

/** Offers once to delete the sync file just picked ("Delete the sync file?" Delete / Keep). True when it was deleted. */
export const offerDeleteSyncFileNative = (): Promise<boolean> => call('offer_delete_sync_file');

/** Writes a file of the cave's package into its folder's `scans/`, `images/`, `lidar/` or `audio/` (`sub`), never replacing anything. Its path from that subfolder. */
export const writePackageNative = (folder: string, sub: string, rel: string, bytes: Uint8Array): Promise<string> => send('write_package', bytes, { 'x-folder': folder, 'x-sub': sub, 'x-rel': rel });
```

- [ ] **Step 6: Tests pass, desktop checks.**

```bash
export PATH=/opt/homebrew/opt/rustup/bin:$PATH
cd apps/desktop/src-tauri
cargo fmt
cargo test
cargo clippy --all-targets -- -D warnings
cd ../../web && npx svelte-check
cd ../desktop && VITE_PASS_PUBLIC_KEY=test VITE_NO_UPDATE=1 npm run build:debug
```
Expected: `cargo test` → `test result: ok.` including the four new tests; clippy no warnings; `svelte-check found 0 errors`; the build writes `target/debug/bundle/macos/CaveCAD.app` (only the final updater-signing step may fail without `TAURI_SIGNING_PRIVATE_KEY`, after the `.app` is built).

- [ ] **Step 7: Commit.**

```bash
git add apps/desktop/src-tauri/src/files.rs apps/desktop/src-tauri/src/cavefolder.rs apps/desktop/src-tauri/src/lib.rs apps/web/src/lib/desktop.ts
git commit -m "$(cat <<'EOF'
desktop: sync file Save and Open dialogs, a safe delete offer, package files (voice notes too) written into a cave's folder

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>
EOF
)"
```

---

### Task 6: Sync to a file (send)

**Goal:** `syncToFile()` builds the open cave's sync file (the Project export's entries without the DXF, every file the page store keeps for the cave, and `handoff.json`), named `<Cave name> sync (from <device>).zip` where the device is the person's name plus the device kind (`Ana's iPhone`, else `another device`), and hands it to the share sheet on a phone or iPad, the Save dialog in the desktop app, or the browser's save picker / download on the web. A cave with no `cave_id` yet is kept on the shelf (written) first. The whole package goes every time. Blocked on the station photos plan's Task 6 (through `handoff.ts`).

**Files:**
- Create: `apps/web/src/lib/handoff-flow.ts`
- Test: by hand in the dev app (`window.__handoff.buildSyncFile`), `npx svelte-check`

**Acceptance Criteria:**
- [ ] With no cave open, `syncToFile()` returns `No cave is open.`
- [ ] A cave not on the shelf yet (no `shelf.currentId`) is stored first; its `cave_id` is in `handoff.json`.
- [ ] The zip holds `<base>/<base>.cavecad`, `<base>/scans/…` for scan pages (on show, and kept in the page store, under their package paths), `<base>/images/…`, `<base>/lidar/…` and `<base>/audio/…` from the page store, and `<base>/handoff.json` listing every file but the cave file with size and SHA-256; no DXF.
- [ ] The file is named `<Cave name> sync (from <device>).zip`; `syncDeviceName()` gives `<person>'s <kind>` from `me.name` (not its device guess) and `deviceKind`, else `another device`; `handoff.json`'s `from_device` is the same.
- [ ] Phone layout or iOS: `deliverFile` (share sheet); desktop app: `saveAsNative`; web: `showSaveFilePicker` when there is one, else a download. Cancelling returns null. No message says "copy".
- [ ] `npx svelte-check` finds 0 errors.

**Verify:** `cd apps/web && npx svelte-check` → `svelte-check found 0 errors`; then in `npm run dev` with Pitfall Cave open, the console line `await import('/src/lib/handoff-flow.ts'); const c = await __handoff.buildSyncFile(); [c.name, JSON.parse(new TextDecoder().decode((await (await import('/src/lib/unzip.ts')).unzip(c.bytes)).find(f => f.name.endsWith('handoff.json')).data)).cave_id.length > 0]` → `["Pitfall Cave sync (from <device>).zip", true]`

**Steps:**

- [ ] **Step 1: Write the module.** Create `apps/web/src/lib/handoff-flow.ts`:

```ts
// Syncing a cave between devices with one file (spec 2026-12-11, Part B): writing the open cave as a sync file, and
// bringing one in. The rules are in handoff.ts (browser-free, checked by tests/handoff.check.ts); this file does the work:
// the zip, the shelf, the merge, the page store and the cave's folder.
import { cave } from './cave.svelte';
import { me } from './me.svelte';
import { phone } from './phone.svelte';
import { engine } from './engine';
import { flush, shelf, storeOpenCave } from './shelf.svelte';
import { projectBase, projectZipEntries } from './files';
import { zip } from './zip';
import { deliverFile, downloadFile, isIOS } from './deliver-file';
import { isDesktop, saveAsNative } from './desktop';
import { idbPages } from './local-pages-idb';
import type { PageMeta } from './local-pages';
import { HANDOFF_FILE, buildHandoff, deviceKind, deviceLabel, fileWords, handoffName, joinAnd, packagePathOf, personOf, sha256Hex, type HandoffFile } from './handoff';

const msg = (e: unknown): string => (e instanceof Error ? e.message : String(e));

/** This device's name in sync file names and result lines: `Ana's iPhone`, or `another device` before the person has a name. */
export function syncDeviceName(): string {
  return deviceLabel(personOf(me.name), deviceKind(navigator.userAgent, navigator.platform ?? '', navigator.maxTouchPoints ?? 0));
}

/** Every file this device keeps with cave `id` in its page store (scan pages, photos, LiDAR shots, voice notes), at its package path. */
async function keptFiles(id: string): Promise<{ path: string; data: Uint8Array }[]> {
  if (!id) return [];
  const out: { path: string; data: Uint8Array }[] = [];
  for (const meta of await idbPages.list(id).catch((): PageMeta[] => [])) {
    const page = await idbPages.get(id, meta.path).catch(() => null);
    if (page) out.push({ path: packagePathOf(meta.path), data: new Uint8Array(await page.blob.arrayBuffer()) });
  }
  return out;
}

/**
 * The open cave as a sync file for another device: one zip of the cave file, every package file this device holds for it
 * (scans on show and every file the page store keeps with it), and `handoff.json`. The whole package, every time. A cave
 * never written to a file has no `cave_id` yet: it is kept on the shelf first, which writes one. A sentence when no sync
 * file could be made.
 */
export async function buildSyncFile(): Promise<{ name: string; bytes: Uint8Array; files: HandoffFile[] } | string> {
  if (!cave.hasCave) return 'No cave is open.';
  await flush();
  if (!shelf.currentId && !(await storeOpenCave())) return shelf.problem || 'The cave could not be kept on this device, so no sync file was made.';
  const caveId = engine.caveId(); // the id the cave's file records: written by the save above at the latest
  if (!caveId) return 'This cave has not been saved yet, so no sync file was made. Try again in a moment.';
  const base = projectBase();
  const entries = await projectZipEntries(base, false);
  const have = new Set(entries.map((e) => e.name));
  for (const f of await keptFiles(shelf.currentId)) {
    const name = `${base}/${f.path}`;
    if (have.has(name)) continue;
    entries.push({ name, data: f.data });
    have.add(name);
  }
  const files: HandoffFile[] = [];
  for (const e of entries.slice(1)) files.push({ path: e.name.slice(base.length + 1), size: e.data.length, sha256: await sha256Hex(e.data) });
  const from = syncDeviceName();
  const caveName = cave.name || base;
  entries.push({ name: `${base}/${HANDOFF_FILE}`, data: new TextEncoder().encode(buildHandoff({ caveId, caveName, fromDevice: from, files })) });
  return { name: handoffName(caveName, from), bytes: zip(entries), files };
}

/** Hands the sync file over: the share sheet on a phone or iPad, the Save dialog in the desktop app, else the browser's own. Null when cancelled. */
async function deliverSyncFile(name: string, data: Uint8Array): Promise<'Shared' | 'Saved' | 'Downloaded' | null> {
  const type = 'application/zip';
  if (phone.on || isIOS()) {
    const how = await deliverFile(name, data, type);
    return how === null ? null : how === 'shared' ? 'Shared' : 'Downloaded';
  }
  if (isDesktop()) return (await saveAsNative(name, data)) ? 'Saved' : null;
  type Writable = { write(d: Uint8Array): Promise<void>; close(): Promise<void> };
  const pick = (window as unknown as { showSaveFilePicker?: (o: unknown) => Promise<{ createWritable(): Promise<Writable> }> }).showSaveFilePicker;
  if (pick) {
    try {
      const h = await pick({ suggestedName: name, types: [{ description: 'CaveCAD sync file (zip)', accept: { 'application/zip': ['.zip'] } }] });
      const w = await h.createWritable();
      await w.write(data);
      await w.close();
      return 'Saved';
    } catch (e) {
      if (e instanceof DOMException && e.name === 'AbortError') return null;
      throw e;
    }
  }
  downloadFile(name, data, type);
  return 'Downloaded';
}

/** Sync to another device (phone) / Sync to phone… (desktop, web): the open cave as one sync file. What to tell the person, or null if they cancelled. */
export async function syncToFile(): Promise<string | null> {
  let made;
  try {
    made = await buildSyncFile();
  } catch (e) {
    return `No sync file was made: ${msg(e)}`;
  }
  if (typeof made === 'string') return made;
  const how = await deliverSyncFile(made.name, made.bytes);
  if (how === null) return null;
  const words = fileWords(made.files.map((f) => f.path));
  return `${how} ${made.name}: the cave${words.length ? ` with ${joinAnd(words)}` : ''}`;
}

// Dev-only handle for checks in the browser console.
if (import.meta.env.DEV) (window as unknown as { __handoff: unknown }).__handoff = { buildSyncFile };
```

- [ ] **Step 2: Type check.**

Run: `cd apps/web && npx svelte-check`
Expected: `svelte-check found 0 errors`.

- [ ] **Step 3: Check by hand.** Nothing imports `handoff-flow.ts` yet, so load it from the console: run `cd apps/web && npm run dev`, open http://localhost:5173, open Pitfall Cave from the Cave Shelf, and in the console run `await import('/src/lib/handoff-flow.ts')` then:

```js
const c = await __handoff.buildSyncFile();
const files = await (await import('/src/lib/unzip.ts')).unzip(c.bytes);
[c.name, files.map((f) => f.name), JSON.parse(new TextDecoder().decode(files.find((f) => f.name.endsWith('handoff.json')).data))]
```
Expected: the name `Pitfall Cave sync (from <device>).zip` (`another device` until the person has a name; after renaming in the user popup, e.g. `Ana's Mac`); names under `Pitfall Cave/` with the `.cavecad` first, no `.dxf`, `handoff.json` last; the manifest with `handoff: 1`, a non-empty `cave_id`, and one entry per scan page with a 64-hex `sha256`.

- [ ] **Step 4: Commit.**

```bash
git add apps/web/src/lib/handoff-flow.ts
git commit -m "$(cat <<'EOF'
web: sync to a file: one zip of the cave and its files with handoff.json, handed over

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>
EOF
)"
```

---

### Task 7: Sync from a file, Open routing, a dropped sync file, the delete offer

**Goal:** `syncFromBytes(name, bytes)` reads a sync file (or a Project export, or a packed or bare `.cavecad`), merges it into the shelf cave with the same `cave_id` or adds it as a new shelf cave, writes its files by the file plan (into the page store, and the cave's folder in the desktop app), reopens the cave so every view shows them, asks the engine what the merge left to look at (`checkIssues`: shared station names, references to deleted things) and returns the one result line. `syncFromFile()` picks the file: in the desktop app through its own open dialog, and after a sync that went through it offers once to delete that file; on the phone the line ends `You can delete the sync file in Files.` Every error case of the spec leaves the cave unchanged or skips only the files concerned, by name. Open routes such zips here, and a sync file dropped on the window comes here. Blocked on the station photos plan's Task 6 (through `handoff.ts`).

**Files:**
- Modify: `apps/web/src/lib/handoff-flow.ts` (import block; new functions after `syncToFile`; the dev hook line)
- Create: `apps/web/src/lib/sync-result.svelte.ts` (the last sync's line and Details, for Task 8's bar and sheet)
- Test: `npm run test:handoff` (rules), by hand in the dev app with two browser profiles, and the desktop app

**Acceptance Criteria:**
- [ ] A sync file whose `cave_id` matches a shelf cave: that cave opens, `mergeCopy` adds the ops, the cave is stored, the files follow the plan, and the line reads like `Synced: 42 new changes and 3 photos from Nathan's iPhone`; the same file again reads `Already in sync`.
- [ ] A cave new to this device becomes a new shelf cave (with its surface parts) and the line reads `Added <cave> to your caves with …`.
- [ ] A zip with no `handoff.json` uses the `.cavecad`'s own `cave_id`; its files are added by path.
- [ ] A sync that went through returns `details` (`syncDetails` over the merge's `touched` and the file plan; for a cave new to this device, `The whole cave is new on this device.` then files and clashes) and hands the result to `noteSync`.
- [ ] After the merge, `engine.checkIssues()` is read and the line adds shared station names (`2 stations share a name: A8.`) and references to deleted things in plain words.
- [ ] Newer format: refused with the engine's reason (`this cave was saved by a newer CaveCAD …`), nothing changed. A zip that cannot be read or mended: `<file name> could not be read … Nothing was changed.` A file of another cave (the engine's `NOT_THIS_CAVE`): `That sync file is for a different cave. Open it from Import to keep it as its own cave.`
- [ ] Listed-but-missing and hash-mismatched files: ops still merge; the files are skipped and named. A photo, LiDAR shot or voice note that differs from one kept here under the same id: this device's is kept and the incoming one named. A full store (`planAdd` limits or a quota error): ops still merge; the files not kept are named with `storageMessage`'s words.
- [ ] Desktop app: `syncFromFile` picks through `pickSyncFileNative`, reads through `readSyncFileNative`, and only when the sync went through (`ok`) calls `offerDeleteSyncFileNative` once; a browser never offers it. Phone layout: the line ends `You can delete the sync file in Files.`
- [ ] Open given a zip of a shelved cave (or any zip with `handoff.json`) syncs it instead of opening a second cave; a zip of an unknown cave without `handoff.json`, or a damaged one, opens (or is recovered) as before.
- [ ] A `.zip` or `.cavecad` dropped on the window (outside a panel that takes drops) is synced in.
- [ ] No message the person reads says "copy". `npx svelte-check` finds 0 errors; `npm run test:handoff` passes.

**Verify:** `cd apps/web && npm run test:handoff && npx svelte-check` → `handoff ok` and `svelte-check found 0 errors`; then in `npm run dev` with Pitfall Cave open, `await import('/src/lib/handoff-flow.ts'); const c = await __handoff.buildSyncFile(); (await __handoff.syncFromBytes(c.name, c.bytes)).message` → `"Already in sync"` (followed by any shared-name sentence Pitfall Cave already has)

**Steps:**

- [ ] **Step 1: The last sync, kept for the screen.** Create `apps/web/src/lib/sync-result.svelte.ts`:

```ts
// The last sync's one line and its Details (lib/handoff-flow.ts sets them; components/SyncDetails.svelte shows the line
// with a Details link on desktop and web, Settings > Cave on the phone). Only for this session: nothing is stored.
export const lastSync = $state({ message: '', details: [] as string[], shown: false, open: false });

/** A sync went through: its line and Details are shown (the Details sheet stays closed until asked for). */
export function noteSync(r: { message: string; details?: string[] }): void {
  lastSync.message = r.message;
  lastSync.details = r.details ?? [];
  lastSync.shown = true;
  lastSync.open = false;
}
```

Replace the import block at the top of `apps/web/src/lib/handoff-flow.ts` with:

```ts
import { cave, changed } from './cave.svelte';
import { me } from './me.svelte';
import { engine } from './engine';
import { phone } from './phone.svelte';
import { flush, homeOf, shelf, shelfCaveWithId, storeOpenCave } from './shelf.svelte';
import { openImageAsNew, openKept } from './caves';
import { adoptSurfaceParts, confirmDiscard, projectBase, projectZipEntries, setSyncRouter } from './files';
import { unpack, type Bundle } from './cavefile';
import { isCaveFile } from './cavedb';
import { unzip } from './unzip';
import { zip } from './zip';
import { deliverFile, downloadFile, isIOS } from './deliver-file';
import { baseName, isDesktop, offerDeleteSyncFileNative, pickSyncFileNative, readSyncFileNative, saveAsNative, typeOf, writePackageNative } from './desktop';
import { idbPages } from './local-pages-idb';
import { planAdd, storageMessage, type PageMeta } from './local-pages';
import {
  HANDOFF_FILE,
  buildHandoff,
  deviceKind,
  deviceLabel,
  fileWords,
  handoffName,
  joinAnd,
  packagePathOf,
  parseHandoff,
  personOf,
  planFiles,
  readPackage,
  resultLine,
  sha256Hex,
  storePathOf,
  syncDetails,
  type CopyFile,
  type CopyParts,
  type FilePlan,
  type Handoff,
  type HandoffFile,
  type Touched,
} from './handoff';
import { noteSync } from './sync-result.svelte';
```

- [ ] **Step 2: Syncing a file in.** Insert after `syncToFile` (before the dev-only line):

```ts
/** What a sync did: one line for the person, whether it went through, and (when it did) its Details. */
export type SyncResult = { ok: boolean; message: string; details?: string[] };

/** A sync file, read and checked before anything is changed. */
interface SyncPackage {
  bundle: Bundle;
  caveId: string;
  manifest: Handoff | null;
  /** Why the sync file's handoff.json is not used ('' when it is, or there is none): then none of its files are proven. */
  manifestProblem: string;
  files: (CopyFile & { sha256: string })[];
}

/** Said when the sync file is of another cave than the one with its id on this shelf (the engine refused it). */
const OTHER_CAVE = 'That sync file is for a different cave. Open it from Import to keep it as its own cave.';

/** Reads a sync file (or a Project export, or a packed or bare cave file). A sentence naming the file when it cannot be read: nothing is changed then. */
async function readSyncFile(name: string, bytes: Uint8Array): Promise<SyncPackage | { error: string }> {
  let parts: CopyParts;
  if (isCaveFile(bytes)) parts = { cave: bytes, caveEntry: name, manifest: null, files: [] };
  else {
    const entries = await unzip(bytes);
    if (!entries) return { error: `${name} could not be read as a zip or a CaveCAD file (it may be damaged). Nothing was changed.` };
    const got = readPackage(entries);
    if ('error' in got) return { error: `${name}: ${got.error} Nothing was changed.` };
    parts = got;
  }
  let bundle;
  try {
    bundle = await unpack(parts.cave); // a damaged container is mended as it is read, where it can be (cave-shield)
  } catch (e) {
    return { error: `${name}: ${msg(e)} Nothing was changed.` };
  }
  if (!bundle) return { error: `${name} holds no readable CaveCAD file. Nothing was changed.` };
  if ('error' in bundle) return { error: `${name}: ${bundle.error} Nothing was changed. Open it (Home > Open) to recover what can still be read.` };
  const caveId = bundle.caveId;
  if (!caveId) return { error: `${name} holds a cave file with no cave id, so it cannot be matched to a cave. Nothing was changed.` };
  let manifest: Handoff | null = null;
  let manifestProblem = '';
  if (parts.manifest !== null) {
    const m = parseHandoff(parts.manifest);
    if ('error' in m) manifestProblem = m.error;
    else if (m.cave_id !== caveId) manifestProblem = 'Its handoff.json is for another cave, so its files were not brought in.';
    else manifest = m;
  }
  // scan pages packed inside the cave file itself count as the sync file's scans
  const inside = bundle.scans.map((s) => ({ path: `scans/${s.path}`, data: s.data })).filter((i) => !parts.files.some((p) => p.path === i.path));
  const files: SyncPackage['files'] = [];
  for (const f of [...parts.files, ...inside]) files.push({ ...f, sha256: await sha256Hex(f.data) });
  return { bundle, caveId, manifest, manifestProblem, files };
}

/** The real path of cave `id`'s folder in the desktop app, or ''. */
async function desktopFolderOf(id: string): Promise<string> {
  if (!isDesktop()) return '';
  const rec = shelf.records.find((r) => r.id === id);
  const home = rec ? await homeOf(rec) : null;
  return home?.kind === 'path' ? home.path : '';
}

/**
 * Writes a sync file's files for cave `id` by the file plan: into this browser's page store at their store keys (within
 * its 25 MB file and 500 MB cave limits), and into the cave's folder in the desktop app (never replacing a file there).
 * Unproven files are never written.
 */
async function keepFiles(id: string, sync: SyncPackage, from: string): Promise<{ plan: FilePlan; written: string[]; notKept: string[]; why: string }> {
  const keptMeta = await idbPages.list(id).catch((): PageMeta[] => []);
  const listed = sync.manifest ? sync.manifest.files : sync.manifestProblem ? [] : null;
  const plan = planFiles(
    keptMeta.map((m) => ({ path: packagePathOf(m.path), size: m.size, sha: m.sha })),
    sync.files.map((f) => ({ path: f.path, size: f.data.length, sha256: f.sha256 })),
    listed,
    from,
  );
  const data = new Map(sync.files.map((f) => [f.path, f] as const));
  const steps = plan.write.flatMap((s) => {
    const at = storePathOf(s.to);
    return at === null ? [] : [{ ...s, at }];
  });
  const fit = planAdd(keptMeta.map((m) => ({ path: m.path, size: m.size })), steps.map((s) => ({ path: s.at, size: data.get(s.from)!.data.length })));
  const accept = new Set(fit.accept);
  const notKept = steps.filter((s) => !accept.has(s.at)).map((s) => s.to);
  let why = fit.reason;
  const written: string[] = [];
  const folder = await desktopFolderOf(id);
  for (const s of steps) {
    if (!accept.has(s.at)) continue;
    const f = data.get(s.from)!;
    try {
      await idbPages.put(id, s.at, new Blob([f.data as BlobPart], { type: typeOf(s.at) }), { sha: f.sha256, type: typeOf(s.at) });
    } catch (e) {
      notKept.push(s.to);
      why ||= storageMessage(e);
      continue;
    }
    written.push(s.to);
    if (folder) {
      const [sub, ...rest] = s.to.split('/');
      try {
        await writePackageNative(folder, sub, rest.join('/'), f.data);
      } catch (e) {
        engine.log('warn', 'file', `${s.to} is kept in CaveCAD but could not be written to the cave's folder: ${msg(e)}`);
      }
    }
  }
  return { plan, written, notKept, why };
}

/**
 * Syncs a file in. Its cave on the shelf (same `cave_id`): that cave opens and the file is merged (every op either side
 * has is kept). No such cave: it becomes a new cave on the shelf. Then its files are brought in by the file plan, the cave
 * opens again so every view shows them, and what the merge left to look at is read. The one line says what came in;
 * `tail` is a last sentence for it. Null when the person kept the cave on screen.
 */
export async function syncFromBytes(name: string, bytes: Uint8Array, tail = ''): Promise<SyncResult | null> {
  const sync = await readSyncFile(name, bytes);
  if ('error' in sync) return { ok: false, message: sync.error };
  const from = sync.manifest?.from_device ?? '';
  const caveName = sync.manifest?.cave_name || sync.bundle.manifest.name || name.replace(/( sync)?( \(from [^)]*\))?\.(zip|cavecad)$/i, '');
  const rec = await shelfCaveWithId(sync.caveId);
  let changes = 0;
  let touched: Touched[] = [];
  if (rec) {
    if (shelf.currentId !== rec.id) {
      const r = await openKept(rec.id);
      if (r) return { ok: false, message: r };
      if (shelf.currentId !== rec.id) return null; // the person kept the cave on screen
    }
    const merged = engine.mergeCopy(sync.bundle.image);
    if (!merged.ok) return { ok: false, message: merged.otherCave ? OTHER_CAVE : `${name}: ${merged.error}. Nothing was changed.` };
    changes = merged.added;
    touched = merged.touched;
    if (changes) {
      changed();
      if (!(await storeOpenCave())) return { ok: false, message: `${changes} new change${changes === 1 ? '' : 's'} came in, but ${shelf.problem || 'the cave could not be kept'}` };
    }
  } else {
    await flush();
    if (!confirmDiscard()) return null;
    const opened = openImageAsNew(sync.bundle, caveName);
    if (opened) return { ok: false, message: `${name}: ${opened}. Nothing was changed.` };
    if (sync.bundle.surface) await adoptSurfaceParts(sync.bundle.surface);
    if (!(await storeOpenCave(`sync:${sync.caveId}`))) return { ok: false, message: `${caveName} opened, but ${shelf.problem || 'it could not be kept on this device'}` };
  }
  const id = shelf.currentId;
  const kept = await keepFiles(id, sync, from);
  if (kept.written.length) {
    const r = await openKept(id); // opened again: the scans panel, photos, LiDAR and voice-note views read the files that came in
    if (r) engine.log('warn', 'file', r);
  }
  const summary = {
    changes,
    written: kept.written,
    from,
    newCave: rec ? '' : caveName,
    missing: kept.plan.missing,
    unproven: kept.plan.unproven,
    conflicting: kept.plan.conflicting,
    notKept: kept.notKept,
    notKeptWhy: kept.why,
    note: sync.manifestProblem,
    issues: engine.checkIssues(), // clashes are shown, not hidden: two teams' stations sharing a name, references to deleted things
    tail,
  };
  // Details: from what the merge applied (a cave new to this device came in whole) and the file plan; nothing is stored
  const details = rec ? syncDetails(touched, summary) : ['The whole cave is new on this device.', ...syncDetails([], summary).filter((l) => l !== 'Nothing new.')];
  const result: SyncResult = { ok: true, message: resultLine(summary), details };
  noteSync(result); // the line and its Details link (components/SyncDetails.svelte; Settings > Cave on the phone)
  return result;
}

/** Asks for a sync file in a browser (a .zip or a .cavecad). */
function pickInBrowser(): Promise<{ name: string; bytes: Uint8Array } | null> {
  return new Promise((resolve) => {
    const input = document.createElement('input');
    input.type = 'file';
    input.accept = '.zip,.cavecad,application/zip';
    input.onchange = async () => {
      const f = input.files?.[0];
      resolve(f ? { name: f.name, bytes: new Uint8Array(await f.arrayBuffer()) } : null);
    };
    input.oncancel = () => resolve(null);
    input.click();
  });
}

/**
 * Sync from another device (phone) / Sync from phone… (desktop, web): asks for the sync file and syncs it in. In the desktop
 * app the file comes from its own open dialog, and once the sync went through the app offers to delete it (Delete /
 * Keep); on the phone the line says where the file can be deleted. Null when the person cancelled.
 */
export async function syncFromFile(): Promise<SyncResult | null> {
  const native = isDesktop() && !isIOS();
  let picked: { name: string; bytes: Uint8Array } | null;
  try {
    if (native) {
      const path = await pickSyncFileNative();
      picked = path ? { name: baseName(path), bytes: new Uint8Array(await readSyncFileNative()) } : null;
    } else picked = await pickInBrowser();
  } catch (e) {
    return { ok: false, message: `The sync file could not be read: ${msg(e)}` };
  }
  if (!picked) return null;
  let r: SyncResult | null;
  try {
    r = await syncFromBytes(picked.name, picked.bytes, phone.on ? 'You can delete the sync file in Files.' : '');
  } catch (e) {
    return { ok: false, message: `${picked.name} could not be synced: ${msg(e)}` };
  }
  if (r?.ok && native && (await offerDeleteSyncFileNative().catch(() => false))) r = { ...r, message: `${r.message}${/[.…]$/.test(r.message) ? '' : '.'} Deleted ${picked.name}.` };
  return r;
}

/**
 * Open was given a zip: a sync file of a cave this shelf keeps, or any sync file (it has a handoff.json), is synced in
 * rather than opened as a second cave. Null lets Open go on as before (a damaged file included: Open recovers it).
 */
async function routeOpened(name: string, bytes: Uint8Array): Promise<SyncResult | null> {
  const entries = await unzip(bytes);
  if (!entries) return null;
  const parts = readPackage(entries);
  if ('error' in parts) return null;
  const bundle = await unpack(parts.cave).catch(() => null);
  if (!bundle || 'error' in bundle) return null;
  if (parts.manifest === null && !(bundle.caveId && (await shelfCaveWithId(bundle.caveId)))) return null;
  return (await syncFromBytes(name, bytes)) ?? { ok: true, message: 'Nothing was synced.' };
}
setSyncRouter(routeOpened);

/**
 * Syncs in a sync file (a .zip or .cavecad) dropped anywhere on the window. A panel that takes drops of its own (Scans)
 * keeps them: it marks the drop handled first. Returns the function that stops listening.
 */
export function listenForDroppedSyncFiles(tell: (r: SyncResult) => void): () => void {
  const hasFiles = (e: DragEvent) => [...(e.dataTransfer?.items ?? [])].some((i) => i.kind === 'file');
  const over = (e: DragEvent) => {
    if (!e.defaultPrevented && hasFiles(e)) e.preventDefault(); // a file dropped elsewhere never replaces the app's page
  };
  const drop = (e: DragEvent) => {
    if (e.defaultPrevented) return;
    const files = [...(e.dataTransfer?.files ?? [])];
    if (!files.length) return;
    e.preventDefault();
    const f = files.find((x) => /\.(zip|cavecad)$/i.test(x.name));
    if (!f) return;
    void f
      .arrayBuffer()
      .then((b) => syncFromBytes(f.name, new Uint8Array(b)))
      .then(
        (r) => r && tell(r),
        (err) => tell({ ok: false, message: `${f.name} could not be synced: ${msg(err)}` }),
      );
  };
  window.addEventListener('dragover', over);
  window.addEventListener('drop', drop);
  return () => {
    window.removeEventListener('dragover', over);
    window.removeEventListener('drop', drop);
  };
}
```

Replace the dev-only line at the end with:

```ts
// Dev-only handle for checks in the browser console.
if (import.meta.env.DEV) (window as unknown as { __handoff: unknown }).__handoff = { buildSyncFile, syncFromBytes };
```

- [ ] **Step 3: Checks.**

Run: `cd apps/web && npm run test:handoff && npx svelte-check`
Expected: `handoff ok`; `svelte-check found 0 errors`.

- [ ] **Step 4: By hand, one browser.** `cd apps/web && npm run dev`, open http://localhost:5173, open Pitfall Cave, and in the console run `await import('/src/lib/handoff-flow.ts')` then:

```js
const c = await __handoff.buildSyncFile();
(await __handoff.syncFromBytes(c.name, c.bytes)).message
```
Expected: starts with `"Already in sync"`.

Then the error cases, in the same console:

```js
(await __handoff.syncFromBytes('broken.zip', new Uint8Array([80, 75, 3, 4, 1, 2, 3]))).message
```
Expected: `"broken.zip could not be read as a zip or a CaveCAD file (it may be damaged). Nothing was changed."`

```js
const { unzip } = await import('/src/lib/unzip.ts'); const { zip } = await import('/src/lib/zip.ts');
const es = (await unzip(c.bytes)).map((f) => f.name.endsWith('handoff.json') ? { name: f.name, data: new TextEncoder().encode(new TextDecoder().decode(f.data).replace(/"size": \d+/, '"size": 1')) } : f);
(await __handoff.syncFromBytes(c.name, zip(es))).message
```
Expected (when the cave has at least one scan page): `Already in sync. Not as the sync file lists it, so skipped: scans/…` naming that page.

- [ ] **Step 5: By hand, two browser profiles (two devices).** In the normal window, Pitfall Cave open, run `const c = await __handoff.buildSyncFile(); const a = document.createElement('a'); a.href = URL.createObjectURL(new Blob([c.bytes])); a.download = c.name; a.click();`. In a private window (its own IndexedDB) at http://localhost:5173: `(await (await import('/src/lib/handoff-flow.ts')).syncFromFile()).message`, pick the zip → `Added Pitfall Cave to your caves …`. There, rename a station to a name the normal window also gives another station, build a sync file the same way and sync it into the normal window → `Synced: 1 new change from <device>. 2 stations share a name: <name>.`; again → `Already in sync. 2 stations share a name: <name>.`

- [ ] **Step 6: By hand, the desktop app.** Build it (`cd apps/desktop && VITE_PASS_PUBLIC_KEY=test VITE_NO_UPDATE=1 npm run build:debug`), open Pitfall Cave, and in the dev console (or once Task 8's button exists) run Sync from phone… on a sync file from Step 5. Expected: the open dialog lists `.zip` and `.cavecad`; after the line, the app asks "Delete the sync file?" with Delete and Keep; Delete removes that file only, Keep leaves it; cancelling the dialog or a failed sync never asks.

- [ ] **Step 7: Commit.**

```bash
git add apps/web/src/lib/handoff-flow.ts apps/web/src/lib/sync-result.svelte.ts
git commit -m "$(cat <<'EOF'
web: sync from a file (merge or new cave, files by plan, clashes shown, delete offer); Open and a drop route sync files here

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>
EOF
)"
```

---

### Task 8: Sync buttons on the Home tab and the phone, and the window drop

**Goal:** After a sync, the one result line comes with a **Details** link that opens a short sheet of what came in (Task 7's `details`): a small bar at the bottom of the window on desktop and web, and the line plus a Details button in Settings > Cave on the phone. People reach sync: "Sync to phone…" and "Sync from phone…" as two buttons of their own in the Home tab's File group after "Save a copy" (desktop and web), "Sync to another device" and "Sync from another device" in the phone's Settings > Cave, and a sync file dropped on the window. Loading `handoff-flow.ts` at start-up also plugs it into Open. Nothing goes into the Import/Export menus.

**Files:**
- Modify: `apps/web/src/components/Ribbon.svelte` (imports, lines 30 and 61; `own.Home` File group, line 93)
- Modify: `apps/web/src/components/SettingsCave.svelte` (whole file, 43 lines)
- Create: `apps/web/src/components/SyncDetails.svelte` (the bar with the line and Details, and the Details sheet)
- Modify: `apps/web/src/App.svelte` (imports, line 50; `onMount`, lines 223-280: `stopLocalScans` line 239, cleanup lines 263-265)
- Test: `npx svelte-check`, by hand in the dev app (desktop layout and phone layout)

**Acceptance Criteria:**
- [ ] The Home tab's File group shows, after "Save a copy", "Sync to phone…" (greyed out with no cave) and "Sync from phone…"; the ribbon keeps its one height. `components/ProjectFiles.svelte` is unchanged.
- [ ] Phone Settings > Cave shows "Sync to another device" (disabled with no cave) and "Sync from another device"; each shows its result line under the buttons.
- [ ] After a sync that went through, desktop and web show a bar with the line, a **Details** link and a close button; Details opens a sheet listing `lastSync.details` (Escape, Done or a click outside closes it). On the phone, Settings > Cave shows the line and a **Details** button that opens the same sheet.
- [ ] Dropping a sync file on the map syncs it in and the console says the result line; dropping pages on the Scans panel still adds scans.
- [ ] Open (Home > Open) given a sync file of a cave on the shelf merges it instead of making a second shelf cave.
- [ ] No text says "copy" for a sync, and none mentions member features.
- [ ] `npx svelte-check` finds 0 errors; `npm test` passes.

**Verify:** `cd apps/web && npx svelte-check && npm test` → `svelte-check found 0 errors` and every check passes (last line `handoff ok`)

**Steps:**

- [ ] **Step 1: The Home tab.** In `apps/web/src/components/Ribbon.svelte`, after the line `import { caveFolder, openCave, saveCave } from '../lib/files';` (line 30) add:

```ts
  import { syncFromFile, syncToFile } from '../lib/handoff-flow';
```

In the `@lucide/svelte` import (line 61), add `Send, FolderInput` to the list. In `own.Home`, in the File group's `items` (line 93), after the `'Save a copy'` item add:

```ts
{ label: 'Sync to phone…', icon: Send, title: 'The whole cave (its file, scans, photos, LiDAR shots and voice notes) as one sync file, to open on a phone with Sync from another device', run: () => run(syncToFile()), disabled: () => !cave.hasCave },
{ label: 'Sync from phone…', icon: FolderInput, title: 'A sync file made on a phone (Sync to another device): its changes and files go into the same cave here, or it is added as a new cave', run: () => run(syncFromFile()) },
```

(`run` and `tell` at lines 80-87 already log the line, as an error when it did not go through.)

- [ ] **Step 2: The phone's Settings > Cave.** Replace `apps/web/src/components/SettingsCave.svelte` with:

```svelte
<script lang="ts">
  // Settings > Cave (phone): the open cave's name (with the unsaved dot), Surface Data (the same dialog the desktop
  // ribbon opens: App mounts it, this only raises it), syncing with the desktop or another phone through one file (lib/handoff-flow.ts:
  // the share sheet to send it, the file picker to bring one in), and the exports: the drawing as DXF and the station
  // checklist as CSV (lib/phone-export.ts: the share sheet where there is one, otherwise a download).
  import { Download, FolderInput, Mountain, Send, Table } from '@lucide/svelte';
  import { cave, unsaved } from '../lib/cave.svelte';
  import { surface } from '../lib/surface.svelte';
  import { exportCaveDxf, exportStationsCsv } from '../lib/phone-export';
  import { syncFromFile, syncToFile } from '../lib/handoff-flow';
  import { lastSync } from '../lib/sync-result.svelte';
  import './settings.css';

  let message = $state('');
  let busy = $state(false);
  async function run(f: () => Promise<string | null>) {
    if (busy) return;
    busy = true;
    try {
      message = (await f()) ?? '';
    } catch (e) {
      message = e instanceof Error ? e.message : String(e);
    } finally {
      busy = false;
    }
  }
  const syncIn = async () => (await syncFromFile())?.message ?? null;
  const dirty = $derived(cave.hasCave && unsaved());
</script>

<div class="set">
  <div class="name" role="status" aria-label="Open cave{dirty ? ', unsaved changes' : ''}">
    <span class="n">{cave.hasCave ? cave.name || 'Untitled cave' : 'No cave open'}</span>
    {#if dirty}<i class="dot" title="Unsaved changes"></i>{/if}
  </div>
  <button class="big" onclick={() => (surface.dialog = true)} disabled={!cave.hasCave}><Mountain size={18} /> Surface Data</button>
  <button class="big" onclick={() => run(syncToFile)} disabled={!cave.hasCave || busy}><Send size={18} /> Sync to another device</button>
  <button class="big" onclick={() => run(syncIn)} disabled={busy}><FolderInput size={18} /> Sync from another device</button>
  <button class="big" onclick={() => run(exportCaveDxf)} disabled={!cave.hasCave || busy}><Download size={18} /> Export cave (DXF)</button>
  <button class="big" onclick={() => run(exportStationsCsv)} disabled={!cave.hasCave || busy}><Table size={18} /> Export stations (CSV)</button>
  {#if message}<p class="line" role="status">{message}</p>{/if}
  {#if message && lastSync.shown && lastSync.message === message && lastSync.details.length}<button class="big" onclick={() => (lastSync.open = true)}>Details</button>{/if}
</div>

<style>
  .name { display: flex; align-items: center; gap: 8px; min-height: var(--p-hit); flex: none; padding: 0 var(--p-pad); font-size: var(--p-font); font-weight: 600; }
  .name .n { min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .dot { flex: none; width: 8px; height: 8px; border-radius: 50%; background: var(--warn, #f0a020); }
  .set .big { flex: none; min-height: var(--p-hit); justify-content: flex-start; padding: 0 12px; gap: 10px; }
</style>
```

- [ ] **Step 3: The line and its Details.** Create `apps/web/src/components/SyncDetails.svelte`:

```svelte
<script lang="ts">
  // The last sync's one line with a Details link (desktop and web: a small bar at the bottom of the window; the phone
  // shows the line in Settings > Cave, with its own Details button), and the Details sheet: what came in, worked out from
  // what the merge applied (lib/handoff.ts `syncDetails`), nothing stored.
  import { X } from '@lucide/svelte';
  import { lastSync } from '../lib/sync-result.svelte';
  import { phone } from '../lib/phone.svelte';

  const close = () => {
    lastSync.shown = false;
    lastSync.open = false;
  };
  function keys(e: KeyboardEvent) {
    if (lastSync.open && e.key === 'Escape') lastSync.open = false;
  }
</script>

<svelte:window onkeydown={keys} />
{#if lastSync.shown && !phone.on}
  <div class="syncbar" role="status">
    <span class="msg">{lastSync.message}</span>
    {#if lastSync.details.length}<button class="link" onclick={() => (lastSync.open = true)}>Details</button>{/if}
    <button class="x" title="Close" aria-label="Close" onclick={close}><X size={14} /></button>
  </div>
{/if}
{#if lastSync.open}
  <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions: Escape closes it (keys) -->
  <div class="back" onclick={() => (lastSync.open = false)}></div>
  <div class="sheet" class:phone={phone.on} role="dialog" aria-modal="true" aria-label="What came in">
    <h3>What came in</h3>
    <ul>
      {#each lastSync.details as line}<li>{line}</li>{/each}
    </ul>
    <button class="done" onclick={() => (lastSync.open = false)}>Done</button>
  </div>
{/if}

<style>
  .syncbar { position: fixed; left: 50%; bottom: 12px; transform: translateX(-50%); z-index: 70; display: flex; align-items: center; gap: 10px; max-width: min(720px, calc(100vw - 32px)); padding: 6px 8px 6px 12px; background: var(--panel); border: 1px solid var(--line); border-radius: var(--radius); box-shadow: 0 6px 18px rgb(0 0 0 / 0.2); font-size: 13px; color: var(--text); }
  .msg { min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .link { flex: none; background: none; border: 0; padding: 0; color: var(--accent); cursor: pointer; font-size: 13px; text-decoration: underline; }
  .x { flex: none; display: inline-flex; background: none; border: 0; padding: 2px; cursor: pointer; color: var(--muted); }
  .back { position: fixed; inset: 0; z-index: 80; background: rgb(0 0 0 / 0.3); }
  .sheet { position: fixed; z-index: 81; left: 50%; top: 50%; transform: translate(-50%, -50%); width: min(440px, calc(100vw - 32px)); max-height: 70vh; overflow: auto; padding: 14px 16px; background: var(--panel); border: 1px solid var(--line); border-radius: var(--radius); box-shadow: 0 10px 30px rgb(0 0 0 / 0.3); color: var(--text); }
  .sheet.phone { top: auto; bottom: 0; transform: translateX(-50%); width: 100vw; max-height: 80vh; border-radius: var(--radius) var(--radius) 0 0; }
  h3 { margin: 0 0 8px; font-size: 15px; }
  ul { margin: 0 0 12px; padding-left: 18px; font-size: 13px; line-height: 1.5; }
  .done { float: right; }
</style>
```

- [ ] **Step 4: The window drop, and the bar mounted.** In `apps/web/src/App.svelte`, after `import { closeOpenCave } from './lib/caves';` (line 50) add:

```ts
  import { listenForDroppedSyncFiles } from './lib/handoff-flow'; // also plugs sync into Open
  import SyncDetails from './components/SyncDetails.svelte';
```

In the markup, after `<TextEditor />` (line 391) add `<SyncDetails />`.

In `onMount`, after `const stopLocalScans = startLocalScans(); …` (line 239) add:

```ts
    const stopDrops = listenForDroppedSyncFiles((r) => engine.log(r.ok ? 'info' : 'error', 'file', r.message)); // a sync file dropped on the window is synced in
```

and in the returned cleanup, after `stopLocalScans();` (line 265) add `stopDrops();`.

- [ ] **Step 5: Checks.**

Run: `cd apps/web && npx svelte-check && npm test`
Expected: `svelte-check found 0 errors`; every check passes, the last line `handoff ok`.

Run by hand: `npm run dev`, desktop layout: the Home tab's File group ends Caves, New, Open, Save a copy, Sync to phone…, Sync from phone…, Folder, and the ribbon is no taller; Sync to phone… saves `Pitfall Cave sync (from <device>).zip`; drag that zip onto the map → console `Already in sync`; drag a picture onto the Scans panel → it is added as a scan as before; Home > Open the same zip → `Already in sync`, and the Cave Shelf still lists one Pitfall Cave. Narrow the window to phone size (or the browser's iPhone emulation): Settings > Cave shows Sync to another device and Sync from another device and the result line, ending `You can delete the sync file in Files.` after a sync in.

- [ ] **Step 6: Commit.**

```bash
git add apps/web/src/components/Ribbon.svelte apps/web/src/components/SettingsCave.svelte apps/web/src/components/SyncDetails.svelte apps/web/src/App.svelte
git commit -m "$(cat <<'EOF'
web: Sync to/from phone on the Home tab, Sync to/from desktop on the phone, sync files dropped on the window

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>
EOF
)"
```

---

### Task 9: The Stations table marks shared station names

**Goal:** After teams sync into one cave, stations whose label another station shares (`cave_doc::validate`'s `DuplicateLabel`: the same label exactly) are marked in the Stations table and its phone list, so they can be found and renamed. Kept small: one pure helper and a badge.

**Files:**
- Modify: `apps/web/src/lib/station-table.ts` (new `sharedLabels` after `kindCounts`, line 66)
- Modify: `apps/web/src/panels/StationsPanel.svelte` (import, line 15; phone list name, line 107; table name cell, line 153; style, line 199)
- Test: `apps/web/tests/stations.check.ts`

**Acceptance Criteria:**
- [ ] `sharedLabels(rows)` is the set of labels two or more rows share exactly (as `validate` groups them: case and spaces count); an empty label is never in it.
- [ ] Every row whose name is shared shows a "shared name" badge beside it, in the table and the phone list, with a hover title saying to rename one.
- [ ] `npm run test:stations` passes; `npx svelte-check` finds 0 errors.

**Verify:** `cd apps/web && npm run test:stations` → `station table checks ok`

**Steps:**

- [ ] **Step 1: The failing check.** In `apps/web/tests/stations.check.ts`, add `sharedLabels` to the import from `'../src/lib/station-table.ts'`, and before the last line add:

```ts
// two teams syncing into one cave may both name a station A8: the table marks both
const synced = [row('A8', []), row('A8', [], { id: 'other-a8' }), row('a8', []), row('B2', []), row('', []), row('', [], { id: 'x' })];
const shared = sharedLabels(synced);
ok(shared.has('A8') && shared.size === 1, 'a label two stations share is marked; case counts, as in cave_doc::validate; empty labels never');
```

Run: `cd apps/web && npm run test:stations`
Expected: `SyntaxError: The requested module '../src/lib/station-table.ts' does not provide an export named 'sharedLabels'`

- [ ] **Step 2: The helper.** In `apps/web/src/lib/station-table.ts`, after `kindCounts` add:

```ts
/** The station labels two or more stations share exactly (what `cave_doc::validate` reports as `DuplicateLabel`): after a sync, two teams' `A8`. */
export function sharedLabels(rows: Pick<StationRow, 'station'>[]): Set<string> {
  const seen = new Set<string>();
  const shared = new Set<string>();
  for (const r of rows) {
    if (!r.station) continue;
    if (seen.has(r.station)) shared.add(r.station);
    seen.add(r.station);
  }
  return shared;
}
```

Run: `cd apps/web && npm run test:stations`
Expected: `station table checks ok`.

- [ ] **Step 3: The badge.** In `apps/web/src/panels/StationsPanel.svelte`, add `sharedLabels` to the import from `'../lib/station-table'` (line 15), and after the `rows` state add:

```ts
  /** Labels two stations share (two teams' A8 after a sync): marked so one can be renamed. */
  const shared = $derived(sharedLabels(rows));
```

In the phone list, replace `<b class="stn">{r.station}</b>` (line 107) with

```svelte
<b class="stn">{r.station}</b>{#if shared.has(r.station)}<span class="badge shared" title="Another station has this name too. Rename one of them.">shared name</span>{/if}
```

and in the table replace `<td class="st">{r.station}</td>` (line 153) with

```svelte
<td class="st">{r.station}{#if shared.has(r.station)} <span class="badge shared" title="Another station has this name too. Rename one of them.">shared name</span>{/if}</td>
```

In `<style>`, after the `.badge` rule (line 204) add:

```css
  .badge.shared { border-color: var(--warn, #f0a020); color: var(--warn, #f0a020); font-weight: 600; }
```

- [ ] **Step 4: Checks.**

Run: `cd apps/web && npm run test:stations && npx svelte-check`
Expected: `station table checks ok`; `svelte-check found 0 errors`.

Run by hand: in the dev app, rename one station of Pitfall Cave to another station's name: both rows show "shared name"; rename it back: the badge goes.

- [ ] **Step 5: Commit.**

```bash
git add apps/web/src/lib/station-table.ts apps/web/src/panels/StationsPanel.svelte apps/web/tests/stations.check.ts
git commit -m "$(cat <<'EOF'
web: the Stations table marks station names that two stations share (after teams sync)

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>
EOF
)"
```

---

### Task 10: Freeing clips on a phone

**Goal:** A phone may free station video clips that another device already holds byte for byte, asking first. What each other device holds is learnt from the `handoff.json` of every sync file brought in (path, SHA-256, `from_device`) and kept on this device only (localStorage, per cave; never in the cave). Settings > Cave offers "Free 230 MB of clips already on another device" only for clips whose exact hash another device listed; freeing deletes the local file and records it as freed with where it still is; a freed clip shows "On Nathan's Mac" instead of playing (`freedClipLabel`, for the photos plan's clip view); a sync never brings a freed clip back; "Keep on this phone again" clears the mark so the next sync brings it; sending skips freed files and lists them as `freed` so the receiver neither expects them nor reports them missing. The rules are browser-free with checks.

**Files:**
- Create: `apps/web/src/lib/sync-holdings.ts`
- Create: `apps/web/tests/syncholdings.check.ts`
- Modify: `apps/web/package.json` (scripts: `test:syncholdings` after `test:handoff`, and in `test`)
- Modify: `apps/web/src/lib/handoff-flow.ts` (imports; `buildSyncFile`'s manifest; `syncFromBytes` notes holdings; `keepFiles` passes the freed set; new `clipsToFree`, `freeClips`, `keepClipsAgain`, `freedCount`, `freedClipLabel`)
- Modify: `apps/web/src/components/SettingsCave.svelte` (the offer and Keep again buttons)
- Test: `apps/web/tests/syncholdings.check.ts`

**Acceptance Criteria:**
- [ ] `noteHoldings` records what a sync file's device holds (every listed file it sent; a later file from that device replaces the list; a freed entry is not held; no device name teaches nothing).
- [ ] `freeableClips` offers only clips this device keeps whose path and SHA-256 another device (never this one) holds; never a photo, a clip with another hash, one never synced anywhere, or one already freed. `freeOffer` says `Free 200 MB of clips already on another device`; `freeQuestion` asks first and says where they stay.
- [ ] `markFreed`, `keepAgain` (one, or all), `freedLabel` (`On Nathan's Mac`), `freedEntries` (manifest entries with `freed: true`); `readHoldings` / `writeHoldings` / `readFreed` / `writeFreed` keep them per cave in the given storage and read a damaged value as nothing.
- [ ] A sync from another device writes no freed clip (`stayFreed`); a sync file sent from a phone with freed clips lists them as `freed` and the receiver reports nothing missing.
- [ ] Settings > Cave (phone) shows the offer only when `clipsToFree` finds clips, asks before freeing, and shows "Keep freed clips on this phone again" while any are freed.
- [ ] `npm run test:syncholdings` prints `syncholdings ok`; `npm test` runs it; `npx svelte-check` finds 0 errors.

**Verify:** `cd apps/web && npm run test:syncholdings` → last line `syncholdings ok`, exit 0

**Steps:**

- [ ] **Step 1: Write the failing check.** Create `apps/web/tests/syncholdings.check.ts`:

```ts
// What other devices hold of a cave, and freeing clips on a phone (lib/sync-holdings.ts). Run: npm run test:syncholdings
import type { KeyValueStorage } from '../src/lib/local-pages.ts';
import { buildHandoff, parseHandoff, planFiles } from '../src/lib/handoff.ts';
import { freeOffer, freeQuestion, freeableClips, freedEntries, freedLabel, keepAgain, markFreed, noteHoldings, readFreed, readHoldings, writeFreed, writeHoldings } from '../src/lib/sync-holdings.ts';

let bad = 0;
const ok = (c: boolean, m: string) => { if (!c) { bad++; console.log('FAIL', m); } };
const same = (a: unknown, b: unknown, m: string) => ok(JSON.stringify(a) === JSON.stringify(b), `${m}: ${JSON.stringify(a)} !== ${JSON.stringify(b)}`);
const H = (c: string) => c.repeat(64);
const MB = 1024 * 1024;
const CLIP = 'images/01J9Z8Q4V6W2X3Y4Z5A6B7C8D9.mp4';
const CLIP2 = 'images/01J9Z8Q4V6W2X3Y4Z5A6B7C8DA.mov';
const PHOTO = 'images/01J9Z8Q4V6W2X3Y4Z5A6B7C8DB.jpg';
const mem = (): KeyValueStorage => { const m = new Map<string, string>(); return { getItem: (k) => m.get(k) ?? null, setItem: (k, v) => void m.set(k, v), removeItem: (k) => void m.delete(k) }; };

// what other devices hold, from their sync files' manifests
let h = noteHoldings({}, { from_device: "Nathan's Mac", files: [{ path: CLIP, size: 200 * MB, sha256: H('a') }, { path: PHOTO, size: 3, sha256: H('e') }, { path: CLIP2, size: 30 * MB, sha256: H('b'), freed: true }] });
same(h, { "Nathan's Mac": { [CLIP]: H('a'), [PHOTO]: H('e') } }, 'a device holds what it sent; a file it freed it does not hold');
h = noteHoldings(h, { from_device: "Nathan's Mac", files: [{ path: CLIP, size: 200 * MB, sha256: H('a') }] });
same(h, { "Nathan's Mac": { [CLIP]: H('a') } }, 'a later sync file replaces what was known of that device');
same(noteHoldings(h, { from_device: '', files: [{ path: CLIP2, size: 1, sha256: H('b') }] }), h, 'a sync file with no device name teaches nothing');

// what may be freed: only clips another device holds byte for byte
const kept = [
  { path: CLIP, size: 200 * MB, sha: H('a') },
  { path: CLIP2, size: 30 * MB, sha: H('b') },
  { path: PHOTO, size: 3, sha: H('e') },
];
const h2 = noteHoldings(h, { from_device: "Ana's iPhone", files: [{ path: CLIP2, size: 30 * MB, sha256: H('f') }, { path: PHOTO, size: 3, sha256: H('e') }] });
const can = freeableClips(kept, h2, {}, "Ana's iPhone");
same(can, [{ path: CLIP, size: 200 * MB, sha256: H('a'), on: "Nathan's Mac" }], 'a clip held elsewhere with the same hash; not one with another hash, not a photo, never this device itself');
same(freeableClips([{ path: CLIP, size: 1, sha: H('a') }], {}, {}, ''), [], 'a clip never synced anywhere is never offered');
ok(freeOffer(can) === 'Free 200 MB of clips already on another device', 'the offer');
ok(freeOffer([]) === '', 'nothing to free: no offer');
ok(/^Free 200 MB on this phone\? 1 clip stays on Nathan's Mac/.test(freeQuestion(can)), 'asked first, saying where it stays');

// freeing, and keeping again
const freed = markFreed({}, can);
same(freed, { [CLIP]: { sha256: H('a'), size: 200 * MB, on: "Nathan's Mac" } }, 'freed, with where it is');
ok(freedLabel(freed, CLIP) === "On Nathan's Mac" && freedLabel(freed, PHOTO) === '', 'a freed clip shows where it is');
same(freeableClips(kept, h2, freed, "Ana's iPhone"), [], 'a freed clip is not offered again');
same(keepAgain(freed, CLIP), {}, 'keep one on this phone again');
same(keepAgain(markFreed(freed, [{ ...can[0], path: CLIP2 }])), {}, 'keep all on this phone again');

// a sync never brings a freed clip back; one sent while freed is listed, not sent, and not missing on the other side
{
  const plan = planFiles([], [{ path: CLIP, size: 200 * MB, sha256: H('a') }, { path: PHOTO, size: 3, sha256: H('e') }], null, "Nathan's Mac", new Set(Object.keys(freed)));
  same(plan.stayFreed, [CLIP], 'a freed clip stays freed');
  same(plan.write.map((s) => s.to), [PHOTO], 'the rest comes in');
  const fromPhone = parseHandoff(buildHandoff({ caveId: 'c', caveName: 'Pit', fromDevice: "Ana's iPhone", files: [{ path: PHOTO, size: 3, sha256: H('e') }, ...freedEntries(freed)] }));
  ok(!('error' in fromPhone) && fromPhone.files[1].freed === true, 'the manifest marks a freed file');
  const onDesktop = planFiles([], [{ path: PHOTO, size: 3, sha256: H('e') }], 'error' in fromPhone ? [] : fromPhone.files, 'Phone');
  ok(onDesktop.missing.length === 0 && onDesktop.unproven.length === 0 && onDesktop.write.length === 1, 'the receiver neither expects a freed file nor says it is missing');
}

// kept on this device, per cave
{
  const s = mem();
  ok(writeHoldings(s, 'c1', h2) && writeFreed(s, 'c1', freed), 'kept');
  same(readHoldings(s, 'c1'), h2, 'holdings read back');
  same(readFreed(s, 'c1'), freed, 'freed read back');
  same(readFreed(s, 'c2'), {}, 'another cave has its own');
  same(readHoldings(null, 'c1'), {}, 'no storage: nothing known');
  s.setItem('cavecad.sync.freed:c3', 'not json');
  same(readFreed(s, 'c3'), {}, 'a damaged value reads as nothing freed');
}

console.log(bad ? 'FAILED' : 'syncholdings ok');
process.exit(bad ? 1 : 0);
```

In `apps/web/package.json`, change the `test:handoff` script line to

```json
    "test:handoff": "node --experimental-strip-types tests/handoff.check.ts",
    "test:syncholdings": "node --experimental-strip-types tests/syncholdings.check.ts"
```

(it is the last script, so the new one takes no comma), and at the end of the `test` script replace `&& npm run test:handoff"` with `&& npm run test:handoff && npm run test:syncholdings"`.

Run: `cd apps/web && npm run test:syncholdings`
Expected: `Error [ERR_MODULE_NOT_FOUND]: Cannot find module '…/apps/web/src/lib/sync-holdings.ts'`

- [ ] **Step 2: The rules.** Create `apps/web/src/lib/sync-holdings.ts`:

```ts
// What other devices hold of a cave's package files, and which clips this device has freed (spec Part A "Video clips",
// "Space on a phone"). Kept on this device only, never in the cave: learnt from the handoff.json of every sync file
// brought in. Browser-free (the storage is handed in, as local-pages.ts does with `readRoot`), so it runs under node.
import { isClip, type Handoff, type HandoffFile } from './handoff.ts';
import type { KeyValueStorage } from './local-pages.ts';

/** For each other device (by the name its sync files give), the package files it holds: path to SHA-256. */
export type Holdings = Record<string, Record<string, string>>;

/** A file this device freed, with where it still is. */
export interface Freed {
  sha256: string;
  size: number;
  /** The device that holds it (`Nathan's Mac`). */
  on: string;
}

/** The files this device freed, by package path. */
export type FreedMap = Record<string, Freed>;

/** A clip this device may free: it keeps it, and another device holds it byte for byte. */
export interface FreeableClip {
  path: string;
  size: number;
  sha256: string;
  on: string;
}

const holdingsKey = (caveId: string): string => `cavecad.sync.holdings:${caveId}`;
const freedKey = (caveId: string): string => `cavecad.sync.freed:${caveId}`;

function read<T extends object>(storage: KeyValueStorage | null, key: string): T {
  if (!storage) return {} as T;
  try {
    const v = JSON.parse(storage.getItem(key) ?? '{}') as unknown;
    return v && typeof v === 'object' && !Array.isArray(v) ? (v as T) : ({} as T);
  } catch {
    return {} as T;
  }
}

function write(storage: KeyValueStorage | null, key: string, value: object): boolean {
  if (!storage) return false;
  try {
    storage.setItem(key, JSON.stringify(value));
    return true;
  } catch {
    return false;
  }
}

/** What other devices hold of cave `caveId`, as this device last heard. */
export const readHoldings = (storage: KeyValueStorage | null, caveId: string): Holdings => read<Holdings>(storage, holdingsKey(caveId));
/** Keeps what other devices hold of cave `caveId`. False when nothing was kept. */
export const writeHoldings = (storage: KeyValueStorage | null, caveId: string, h: Holdings): boolean => write(storage, holdingsKey(caveId), h);
/** The files of cave `caveId` this device freed. */
export const readFreed = (storage: KeyValueStorage | null, caveId: string): FreedMap => read<FreedMap>(storage, freedKey(caveId));
/** Keeps the files of cave `caveId` this device freed. False when nothing was kept. */
export const writeFreed = (storage: KeyValueStorage | null, caveId: string, f: FreedMap): boolean => write(storage, freedKey(caveId), f);

/**
 * A sync file came in: what its device holds now. A sync file carries the whole package, so its list replaces what was
 * known of that device; a file it freed is one it no longer holds. A sync file with no device name teaches nothing.
 */
export function noteHoldings(h: Holdings, m: Pick<Handoff, 'from_device' | 'files'>): Holdings {
  if (!m.from_device) return h;
  const held: Record<string, string> = {};
  for (const f of m.files) if (!f.freed) held[f.path] = f.sha256;
  return { ...h, [m.from_device]: held };
}

/**
 * The clips this device keeps (package paths, with their hash) that another device holds byte for byte: the only ones it
 * may offer to free. A clip never synced anywhere, one whose hash differs, or one already freed is never offered. `self`
 * is this device's own name, which is never "another device".
 */
export function freeableClips(kept: { path: string; size: number; sha?: string }[], h: Holdings, freed: FreedMap, self: string): FreeableClip[] {
  const out: FreeableClip[] = [];
  for (const k of kept) {
    if (!isClip(k.path) || !k.sha || freed[k.path]) continue;
    const on = Object.keys(h)
      .sort()
      .find((d) => d !== self && h[d][k.path] === k.sha);
    if (on) out.push({ path: k.path, size: k.size, sha256: k.sha, on });
  }
  return out;
}

const mb = (bytes: number): string => `${Math.max(1, Math.round(bytes / (1024 * 1024)))} MB`;

/** The offer for Settings > Cave: `Free 230 MB of clips already on another device`, or '' when there is nothing to free. */
export function freeOffer(clips: FreeableClip[]): string {
  if (!clips.length) return '';
  return `Free ${mb(clips.reduce((n, c) => n + c.size, 0))} of clips already on another device`;
}

/** What is asked before freeing: how much, and where the clips stay. */
export function freeQuestion(clips: FreeableClip[]): string {
  const where = [...new Set(clips.map((c) => c.on))].sort();
  return `Free ${mb(clips.reduce((n, c) => n + c.size, 0))} on this phone? ${clips.length} clip${clips.length === 1 ? '' : 's'} stay${clips.length === 1 ? 's' : ''} on ${where.join(' and ')}, and ${clips.length === 1 ? 'it shows' : 'they show'} where ${clips.length === 1 ? 'it is' : 'they are'} here. Syncing does not bring ${clips.length === 1 ? 'it' : 'them'} back unless you choose Keep on this phone again.`;
}

/** The freed list once these clips are freed. */
export function markFreed(f: FreedMap, clips: FreeableClip[]): FreedMap {
  const next = { ...f };
  for (const c of clips) next[c.path] = { sha256: c.sha256, size: c.size, on: c.on };
  return next;
}

/** Keep on this phone again: the freed mark goes (one clip, or all), so the next sync that carries it brings it back. */
export function keepAgain(f: FreedMap, path?: string): FreedMap {
  if (path === undefined) return {};
  const next = { ...f };
  delete next[path];
  return next;
}

/** Where a freed clip is, for its place in the Photos view (`On Nathan's Mac`), or '' when it is not freed. */
export function freedLabel(f: FreedMap, path: string): string {
  const on = f[path]?.on;
  return on ? `On ${on}` : '';
}

/** The manifest entries of the files this device freed: listed as `freed`, so the receiver neither expects them nor says they are missing. */
export function freedEntries(f: FreedMap): HandoffFile[] {
  return Object.entries(f).map(([path, x]) => ({ path, size: x.size, sha256: x.sha256, freed: true as const }));
}
```

Run: `cd apps/web && npm run test:syncholdings`
Expected: `syncholdings ok`.

- [ ] **Step 3: The flow.** In `apps/web/src/lib/handoff-flow.ts`, add to the imports:

```ts
import type { KeyValueStorage } from './local-pages';
import { freeOffer, freeQuestion, freeableClips, freedEntries, freedLabel, keepAgain, markFreed, noteHoldings, readFreed, readHoldings, writeFreed, writeHoldings, type FreeableClip } from './sync-holdings';
```

After `const msg = …` add:

```ts
/** This device's own storage (what other devices hold, what this one freed: never in the cave), or null where there is none. */
function deviceStore(): KeyValueStorage | null {
  try {
    return typeof localStorage === 'undefined' ? null : localStorage;
  } catch {
    return null;
  }
}
```

In `buildSyncFile`, replace

```ts
  entries.push({ name: `${base}/${HANDOFF_FILE}`, data: new TextEncoder().encode(buildHandoff({ caveId, caveName, fromDevice: from, files })) });
```

with

```ts
  // a clip this device freed is not sent; it is listed as freed, so the receiver neither expects it nor says it is missing
  const listed = [...files, ...freedEntries(readFreed(deviceStore(), caveId))];
  entries.push({ name: `${base}/${HANDOFF_FILE}`, data: new TextEncoder().encode(buildHandoff({ caveId, caveName, fromDevice: from, files: listed })) });
```

In `keepFiles`, replace

```ts
    listed,
    from,
  );
```

with

```ts
    listed,
    from,
    new Set(Object.keys(readFreed(deviceStore(), sync.caveId))), // a clip freed here stays freed
  );
```

In `syncFromBytes`, before `const id = shelf.currentId;` add:

```ts
  // what the sending device holds, for offering to free clips it keeps (kept on this device, never in the cave)
  if (sync.manifest) writeHoldings(deviceStore(), sync.caveId, noteHoldings(readHoldings(deviceStore(), sync.caveId), sync.manifest));
```

After `syncFromFile` add:

```ts
/** The clips of the open cave this device may free (another device holds each one byte for byte), with the offer ('' for none). */
export async function clipsToFree(): Promise<{ clips: FreeableClip[]; offer: string }> {
  const id = shelf.currentId;
  const caveId = engine.caveId();
  if (!id || !caveId) return { clips: [], offer: '' };
  const kept = (await idbPages.list(id).catch((): PageMeta[] => [])).map((m) => ({ path: packagePathOf(m.path), size: m.size, sha: m.sha }));
  const clips = freeableClips(kept, readHoldings(deviceStore(), caveId), readFreed(deviceStore(), caveId), syncDeviceName());
  return { clips, offer: freeOffer(clips) };
}

/**
 * Frees these clips on this device, after asking: each file leaves this browser's store, then is noted as freed with where
 * it still is (on this device only). What to tell the person, or null when they said no.
 */
export async function freeClips(clips: FreeableClip[]): Promise<string | null> {
  if (!clips.length) return 'There are no clips to free.';
  if (!window.confirm(freeQuestion(clips))) return null;
  const id = shelf.currentId;
  const caveId = engine.caveId();
  const done: FreeableClip[] = [];
  for (const c of clips) {
    const key = storePathOf(c.path);
    if (!key) continue;
    try {
      await idbPages.remove(id, key);
      done.push(c);
    } catch {
      /* left as it is: not noted as freed */
    }
  }
  writeFreed(deviceStore(), caveId, markFreed(readFreed(deviceStore(), caveId), done));
  return done.length ? `Freed ${done.length} clip${done.length === 1 ? '' : 's'}. ${done.length === 1 ? 'It shows' : 'They show'} where ${done.length === 1 ? 'it is' : 'they are'}.` : 'No clip could be freed.';
}

/** Keep on this phone again: the freed mark goes (one clip, or every freed clip of the open cave), so the next sync that carries it brings it back. */
export function keepClipsAgain(path?: string): string {
  const caveId = engine.caveId();
  const freed = readFreed(deviceStore(), caveId);
  const n = path === undefined ? Object.keys(freed).length : freed[path] ? 1 : 0;
  if (!n) return 'No clip is freed on this phone.';
  writeFreed(deviceStore(), caveId, keepAgain(freed, path));
  return `The next sync that carries ${n === 1 ? 'it' : `these ${n} clips`} brings ${n === 1 ? 'it' : 'them'} back to this phone.`;
}

/** How many clips of the open cave this device has freed. */
export const freedCount = (): number => Object.keys(readFreed(deviceStore(), engine.caveId())).length;

/** Where a freed clip of the open cave is (`On Nathan's Mac`), shown by the clip view instead of playing it; '' when it is not freed. */
export const freedClipLabel = (path: string): string => freedLabel(readFreed(deviceStore(), engine.caveId()), path);
```

- [ ] **Step 4: Settings > Cave.** In `apps/web/src/components/SettingsCave.svelte`: add `HardDrive, Undo2` to the `@lucide/svelte` import; change the handoff-flow import to `import { clipsToFree, freeClips, freedCount, keepClipsAgain, syncFromFile, syncToFile } from '../lib/handoff-flow';` and add `import type { FreeableClip } from '../lib/sync-holdings';`. After `const dirty = …` add:

```ts
  let free = $state<{ clips: FreeableClip[]; offer: string }>({ clips: [], offer: '' });
  let freed = $state(0);
  async function refresh() {
    free = await clipsToFree();
    freed = freedCount();
  }
  $effect(() => {
    void cave.opened;
    void lastSync.message; // a sync may have taught this device what another one holds
    void refresh();
  });
  const freeUp = async () => {
    const m = await freeClips(free.clips);
    await refresh();
    return m;
  };
  const keepAll = async () => {
    const m = keepClipsAgain();
    await refresh();
    return m;
  };
```

and after the Details button add:

```svelte
  {#if free.offer}<button class="big" onclick={() => run(freeUp)} disabled={busy}><HardDrive size={18} /> {free.offer}</button>{/if}
  {#if freed}<button class="big" onclick={() => run(keepAll)} disabled={busy}><Undo2 size={18} /> Keep freed clips on this phone again</button>{/if}
```

- [ ] **Step 5: Checks.**

Run: `cd apps/web && npm run test:syncholdings && npm run test:handoff && npx svelte-check`
Expected: `syncholdings ok`; `handoff ok`; `svelte-check found 0 errors`.

Run by hand (phone layout in the dev app, with a cave that has a clip, Part A): sync in a sync file from another profile that holds the clip (Task 7 Step 5) → Settings > Cave offers `Free <n> MB of clips already on another device`; press it, answer the question → `Freed 1 clip.`; the offer goes and "Keep freed clips on this phone again" shows; sync the same file in again → the clip is not written back; press Keep again → the next sync brings it back.

- [ ] **Step 6: Commit.**

```bash
git add apps/web/src/lib/sync-holdings.ts apps/web/tests/syncholdings.check.ts apps/web/package.json apps/web/src/lib/handoff-flow.ts apps/web/src/components/SettingsCave.svelte
git commit -m "$(cat <<'EOF'
web: free clips another device already holds (asked first, remembered on the device), never synced back until kept again

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>
EOF
)"
```

---

### Task 11: Full checks and the phone → desktop → phone check

**Goal:** Every standing check passes on the branch, and sync is proven by hand both ways between a real phone and the desktop app on Pitfall Cave and Plumbline Pit, phone to phone by AirDrop / Quick Share, and with two phones as two teams: nothing lost either way or in any order, the files at the same paths, clashes shown, the sync file deleted only when asked.

**Files:**
- Test only (no file changes; a fix found here goes back to the task that owns the file, with its own failing test first).

**Acceptance Criteria:**
- [ ] `cargo fmt -p cave-wasm --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test`, the wasm32 build line, `python3 tools/make_code_index.py --check`, `cd apps/web && npx svelte-check && npm test`, `cd apps/desktop/src-tauri && cargo test && cargo clippy --all-targets -- -D warnings`, `cd apps/desktop && npm run build:debug` all pass.
- [ ] Pitfall Cave: phone edits + photos → Sync to another device → desktop Sync from phone… shows `Synced: N new changes and M photos from <person>'s iPhone` and offers to delete the file; desktop edits → Sync to phone… → phone Sync from another device shows the desktop's changes and ends `You can delete the sync file in Files.`; the same file again says `Already in sync`; both devices show the same stations, shots and drawings.
- [ ] Two teams: two phones, each synced from the desktop first, each name a new station the same; both synced into the desktop in either order give the same cave, the line says `2 stations share a name: …`, and the Stations table marks both.
- [ ] Phone to phone: Sync to another device on one phone, AirDrop (iPhone) or Quick Share (Android) to the other, Sync from another device there: the line names the first phone (`<name>'s iPhone`), photos and voice notes come with it, and the other way round the same.
- [ ] After each sync the line has a Details link (desktop bar; phone Settings > Cave) listing new and changed stations and trips by name, photos and clips, voice notes, sketches, files, skipped files and clashes.
- [ ] A clip (Part A) syncs and is counted apart (`1 clip`); on the phone, Settings > Cave offers to free it once the desktop's sync file has listed it, asks first, then shows it "On <name>'s Mac"; a later sync does not bring it back; "Keep freed clips on this phone again" does; the phone's next sync file lists it as `freed` and the desktop reports nothing missing.
- [ ] Plumbline Pit: the same round trip; the pitches keep no bearing; photos at a pitch station sit at that station on both devices.
- [ ] A scan page changed on one side at the same path as the other side's comes in as `name (from <device>).ext`; a photo file changed under a kept photo id is named and not written.
- [ ] A Pitfall Cave sync file brought into a device that has never had the cave becomes a new shelf cave; a second sync merges into it rather than adding another.

**Verify:** `export PATH=/opt/homebrew/opt/rustup/bin:$PATH && cargo test && (cd apps/web && npm test) && (cd apps/desktop/src-tauri && cargo test)` → every suite `ok`, web last line `handoff ok`

**Steps:**

- [ ] **Step 1: Every standing check.**

```bash
export PATH=/opt/homebrew/opt/rustup/bin:$PATH
cargo fmt -p cave-wasm --check
cargo clippy --all-targets -- -D warnings
cargo test
cargo build --target wasm32-unknown-unknown -p cave-id -p cave-store -p cave-log -p cave-geom -p cave-doc -p cave-survey -p cave-notebook -p cave-scans -p cave-pattern -p cave-snap -p cave-geo -p cave-oplog -p cave-lidar -p cave-shield
python3 tools/make_code_index.py --check
(cd apps/web && npx svelte-check && npm test)
(cd apps/desktop/src-tauri && cargo test && cargo clippy --all-targets -- -D warnings)
(cd apps/desktop && VITE_PASS_PUBLIC_KEY=test VITE_NO_UPDATE=1 npm run build:debug)
```
Expected: every command exits 0 (the desktop build's final updater-signing step may fail without `TAURI_SIGNING_PRIVATE_KEY`, after `CaveCAD.app` is built).

- [ ] **Step 2: Pitfall Cave, phone → desktop.** On the phone (the iPhone app, or the web app on the phone at the dev server's LAN address), give yourself a name in the user popup, open Pitfall Cave, rename one station, add one splay, take two photos at two stations (Part A's camera button) and record one voice note (Part F's Note button). Settings > Cave > Sync to another device → AirDrop (or Files) to the Mac: the file is `Pitfall Cave sync (from <name>'s iPhone).zip`. In the desktop app (`target/debug/bundle/macos/CaveCAD.app`) with Pitfall Cave on its shelf, Home > Sync from phone… → pick the zip. Expected line: `Synced: <n> new changes, 2 photos and 1 voice note from <name>'s iPhone`; then "Delete the sync file?" with Delete and Keep: press Keep (the file stays), and next time Delete (the file goes, nothing else in its folder does). The renamed station, the splay, both photos (at their stations, in the Photos panel and as map markers) and the voice note (in the Notes panel, it plays) are there; the desktop's cave folder has them under `images/` and `audio/`.

- [ ] **Step 3: Pitfall Cave, desktop → phone.** On the desktop, rename a different station and draw one wall line; Home > Sync to phone… → Save dialog → save; send the zip to the phone (AirDrop/Files). On the phone, Settings > Cave > Sync from another device → the zip. Expected: `Synced: <n> new changes from <name>'s Mac. You can delete the sync file in Files.`; the phone has both renames, the splay, the wall line and both photos. Sync the same zip in again → `Already in sync. You can delete the sync file in Files.`

- [ ] **Step 4: Phone to phone.** On the first phone, record one more voice note and take one photo, then Settings > Cave > Sync to another device → AirDrop to a second iPhone (or Quick Share between two Android phones). On the second phone (which has Pitfall Cave from Step 3), Settings > Cave > Sync from another device → the file from Files (or Downloads). Expected: `Synced: <n> new changes, 1 photo and 1 voice note from <name>'s iPhone. You can delete the sync file in Files.`; then sync the second phone back to the first the same way: `Already in sync` there, or its own changes if it made any.

- [ ] **Step 5: Two teams.** Sync Pitfall Cave from the desktop to a second phone (Team B) as in Step 3. On both phones add a shot to a new station named `T1` from different stations. Sync both phones' files into the desktop in one order; on a second desktop profile (or after restoring the shelf), in the other order. Expected: the same cave both ways; the line says `2 stations share a name: T1.`; the Stations table shows "shared name" on both T1 rows. Sync either phone's file in again, or its earlier file from Step 3 → `Already in sync. 2 stations share a name: T1.`

- [ ] **Step 6: Details and clips.** After Step 3, press Details on the phone: `Stations: … changed (…)`, `Sketches: 1 new`, files and any clashes. Record a clip at a station on the desktop's synced phone copy, sync it to the desktop and back (`Synced: … 1 clip …`). On the phone, Settings > Cave now offers `Free <n> MB of clips already on another device`: free it (asked first), see "On <name>'s Mac" in the Photos view, sync from the desktop again (the clip stays freed), sync the phone to the desktop (`Already in sync`, nothing missing), then Keep freed clips on this phone again and sync from the desktop (the clip is back).

- [ ] **Step 7: Keep both, and a changed photo.** On the Mac, take the desktop's last sync file (`sync.zip`), replace one scan page's and one photo's bytes and drop the manifest: `mkdir t && cd t && unzip ../sync.zip && cp ~/Pictures/any.png "Pitfall Cave/scans/<page>" && cp ~/Pictures/any.jpg "Pitfall Cave/images/<photo id>.jpg" && rm "Pitfall Cave/handoff.json" && zip -r "../Pitfall Cave sync (edited).zip" "Pitfall Cave"`. Sync that zip into the phone. Expected: the line counts 1 scan page and ends `A different file is already kept here under the same name, so this device's was kept: images/<photo id>.jpg.`; the phone keeps `scans/<page>` and adds `scans/<page name> (from another device).<ext>` beside it; the photo still shows the phone's own picture.

- [ ] **Step 8: Plumbline Pit.** Repeat Steps 2-3 on Plumbline Pit, with a photo taken at a pitch station (tilt shown, no heading invented). Expected: the same lines; the pitch legs show no bearing on either device; the photo sits at the pitch station on both.

- [ ] **Step 9: A new cave, then a merge.** On a device whose shelf does not have Stairstep, sync in a Stairstep sync file → `Added Stairstep Cave to your caves …`; sync a later one in → it merges into that cave (the Cave Shelf lists Stairstep once).

- [ ] **Step 10: Errors.** Sync in a truncated zip (`head -c 2000 sync.zip > broken.zip`) → `broken.zip could not be read … Nothing was changed.` (and the desktop never offers to delete it). Sync in a file with one photo deleted from the zip (`zip -d sync.zip "Pitfall Cave/images/<file>"`) → the changes merge and the line ends `Not in the sync file, so skipped: images/<file>.`

- [ ] **Step 11: Record.** No commit unless a fix was needed (each fix is committed by its owning task's steps with its test).

---

## Self-review

Every Part B requirement, the "Several teams, one cave" section, the Errors and Tests items, and Nathan's sync decisions, against the task that covers it:

| Requirement | Task |
| --- | --- |
| Phone Settings > Cave: "Sync to another device", "Sync from another device" (a desktop, or another phone by AirDrop / Quick Share) | 8 (buttons), 6 / 7, 10 (phone to phone) |
| Desktop and web: "Sync to phone…", "Sync from phone…" in the Home tab's File group after "Save a copy", not in Import/Export | 8 |
| One zip: `.cavecad`, every package file this device holds (scans/, images/, lidar/, audio/), `handoff.json` with cave_id, cave_name, from_device, files (path, size, sha256); the whole package every time | 6 (build), 2 (manifest) |
| Reuses the Project export zip code without the DXF | 4 (`projectZipEntries`), 6 |
| File name `<Cave name> sync (from <device>).zip`; device = the person's name from `me.svelte.ts` plus the device kind, else "another device" | 2 (`handoffName`, `deviceKind`, `personOf`, `deviceLabel`, tested), 6 (`syncDeviceName`) |
| Phone: share sheet; desktop: Save dialog | 6 (`deliverSyncFile`), 5 (Save dialog commands) |
| A cave with no `cave_id` is written first | 6 (`storeOpenCave` before building) |
| Bring in: the button, Open, and a drop on the window | 8, 7 (`syncFromFile`, `routeOpened`, `listenForDroppedSyncFiles`), 4 (seam) |
| The `.cavecad` inside is opened, a damaged one mended as read | 7 (`readSyncFile` → `unpack`, the engine's container unpack with cave-shield) |
| Same `cave_id` on the shelf: that cave opens and is merged, nothing lost | 3 (`shelfCaveWithId`, `mergeCopy`), 7, 1 (convergence tests on the existing merge) |
| Files: missing added, same hash skipped, different hash kept both as `name (from <device>).ext`, entries left alone | 2 (`planFiles`, tested), 7 (`keepFiles`); photos and LiDAR shots: deviation 5 |
| After a sync: the line plus a Details link listing what came in (per kind, names for stations and trips capped, skipped files, clashes), from the ops the merge applied, nothing stored | 1 (`merge_image_report`), 3 (`mergeCopy` touched), 2 (`syncDetails`, tested), 7 (`noteSync`), 8 (`SyncDetails.svelte`, phone Details button) |
| Clips count apart from photos ("1 clip") | 2 (`isClip`, `fileWords`, tested) |
| Freeing clips on a phone: holdings from sync manifests kept on the device, offered only for exact hashes another device listed, asked first, "On Nathan's Mac", not synced back, Keep on this phone again, `freed` in the manifest | 10 (`sync-holdings.ts`, tested; flow; Settings > Cave), 2 (`planFiles` freed rules, tested) |
| Remembering the last device synced with | Part C, not this plan |
| Voice notes (spec Part F) travel like photos: store keys, manifest, file plan, desktop `audio/`, counted ("2 voice notes") | 2 (`storePathOf` over the voice notes plan's `audio` kind, `fileWords`, tested), 5 (`write_package` through the voice notes plan's `write_audio`), 6, 7, 11 |
| Store keys follow the photos plan (`scanStoreKey` / `scanPathOfKey`, kinds by shape) | 2 (`storePathOf`, `packagePathOf`, tested), blocked on photos Task 6 |
| Desktop folder files through the photos plan's `files::write_photo` | 5 (`write_package`), blocked on photos Task 8 |
| No cave with that id: a new shelf cave with its files | 3 (`openImageAsNew`), 7 |
| No `handoff.json`: the `.cavecad`'s own `cave_id`, files by path | 2, 7 |
| Result line: "Synced: …", "Already in sync", "Added … to your caves with …"; phone: "You can delete the sync file in Files." | 2 (`resultLine`, tested with those strings), 7 |
| Desktop only: offer once to delete the picked sync file (Delete / Keep), real path from its own dialog, never in a browser | 5 (`pick_sync_file`, `offer_delete_sync_file`, `files::delete_sync_file` with tests), 7 (`syncFromFile`) |
| Several teams: every order gives the same cave; a repeat or older file changes nothing | 1 (three-team test, every order, repeats, older file) |
| A different cave is refused with the different-cave message | 1 (engine refusal tested), 7 (`OTHER_CAVE`) |
| Clashes shown: `cave_doc::validate` through a `cave-wasm` door; the result line names shared station names and dangling references | 1 (`check_issues`), 3 (`engine.checkIssues`), 2 (`issueSentences`, `resultLine`, tested), 7 |
| The Stations table marks shared station names | 9 |
| Error: newer format refused with Open's reason | 7 (the engine's `check_levels` reason; nothing changed) |
| Error: damaged zip that cannot be mended: nothing changed, file named | 7 (`readSyncFile`), 11 (Step 10) |
| Error: listed but missing, or hash mismatch: ops merge, file skipped and named | 2, 7, 11 |
| Error: store full: ops merge, files named with `storageMessage` | 7 (`planAdd` + `storageMessage`), 2 |
| Tests: Rust round trip and teams; web file plan; by hand phone → desktop → phone on Pitfall Cave and Plumbline Pit | 1, 2, 9, 10, 11 |
| Standing checks before each commit, plus desktop checks for apps/desktop | 1-11 |
| Free users and members both; nothing mentions member features; no "copy" in what the person reads | 6-9 (no `can(...)` gate; texts checked in Task 2's check and Task 8) |

Gaps found while writing and fixed inline: shelf records did not carry the file's `cave_id` (Task 3); the desktop app had no Save or Open dialog for sync files, no safe delete, and could not write non-picture package files (Task 5); Open would have dropped a sync file's photos for an unknown cave (Task 7 routes any zip with `handoff.json`); a bad or foreign `handoff.json` would have let unproven files in (Tasks 2 and 7 skip them and name them); files written to the store were not shown until the cave reopened (Task 7 reopens it); a renamed photo would not be a photo key under the photos plan's shape rule (deviation 5); native test builds give every device actor 1, which would have hidden two devices' edits as one (Task 1's `on_device`).
