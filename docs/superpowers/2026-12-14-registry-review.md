# Every setting on the property registry: what was built overnight (2026-12-14), for review

Branch `feat/clip-lidar`, 81 commits after `2b27d64`, nothing pushed. Each piece has a spec, a mockup and a plan; decisions
marked "decided by Claude, for review" are the ones to read first.

| Piece | Spec | Mockup | Plan |
|---|---|---|---|
| Ribbon on the registry (stations, legs, lines; phone too) | `specs/2026-12-13-ribbon-registry-design.md` | `prototypes/ribbon-registry-mockup.html` | `plans/2026-12-13-ribbon-registry.md` |
| 1. Photos, clips, voice notes | `specs/2026-12-14-media-registry-design.md` | `prototypes/media-registry-mockup.html` | `plans/2026-12-14-media-registry.md` |
| 2. Stations, shots, drawn objects | `specs/2026-12-14-survey-drawn-registry-design.md` | `prototypes/registry-survey-drawn-mockup.html` | `plans/2026-12-14-survey-drawn-registry.md` |
| 3. Trips, members, scan pages | `specs/2026-12-14-trips-scans-registry-design.md` | `prototypes/registry-trips-scans-mockup.html` | `plans/2026-12-14-trips-scans-registry.md` |
| 4. Viewframes, section grids, sheets, rock halo | `specs/2026-12-14-sheets-frames-registry-design.md` | `prototypes/registry-sheets-mockup.html` | `plans/2026-12-14-sheets-frames-registry.md` |

## What a person now gets

- Pick anything (one or many, one kind or a mix) and the desktop ribbon tab and the phone strip show the same registry
  settings: shared values, VARIOUS where they differ, one undo step per change. Only measurements keep a tab of their own.
- Media: a player in the ribbon (Clip group never folds); trim, poster, mute; heading/tilt corrections kept apart from
  the reading; Shift all by / Turn all by; trip and time editable; voice-note language with Transcribe again (native
  macOS / iOS / Android speech). Phone: Trim button in the clip viewer.
- Stations: Name, lead Status / Who / Team note, fixed point (read-only). Shots: Left out of length, No bearing recorded,
  Class, Trip (moving a shot never moves the cave). Drawn: Symbol, Trip, All straight / curved; Other level action.
- Trips (Name, Date, Team for several trips, Instruments, Declination, Prefix, Start), members (Role), scan pages (Fit,
  look, Complete, Hidden, linked trips). The Notebook trip chip/list, Trip sheet, Scans list and shelf rows pick them.
- Viewframes (Scale incl. typed 1:N, Lock, Twist, Label, Shows), section grids, sheets (Name, Paper, Turned, Band, title
  words). The rock halo is now kept in the cave (copied in once from the device).
- The ribbon puts groups that still don't fit behind one **More** button (fits the 900 px window minimum).

## Checked

- Every commit: `cargo test`, clippy `-D warnings`, the wasm32 build, the code index, `svelte-check` (0 errors) and
  `npm test`; desktop crate tests for the speech change.
- Each piece was reviewed by a separate agent; every Important finding was fixed (incl. a moved shot changing its start
  station's walls, a non-plumb "no bearing" shot placed due north by the solver, a crash with a leader's group names,
  grid regeneration dropping a newer version's keys, a viewframe lost on the next grid change).
- By hand in the dev build (Pitfall Cave, Plumbline Pit): ribbon tabs for stations / legs / lines / leaders / mixes;
  notes on two stations; slider live preview; clip trim, mute, heading turn, Shift all by; Clip group + More at 900 px;
  station rename refusal, lead status + undo; phone strip for a station and a leg; trip, two-trip and halo tabs.

## Not done, or only checked by reading

- No by-hand walk-through yet of: piece 3's Notebook trip list / Trip sheet / Scans list picking, piece 4's Sheet panel
  (incl. its first-mount sheet choice), the phone Survey strip for trips, and anything on a real phone or Mac build
  (speech languages, depth, the desktop app). Swift and Kotlin speech code is unbuilt.
- `apps/desktop/src-tauri/src/{ble,ble_android,bridge}.rs` hold formatting-only changes made by `cargo fmt` by mistake;
  they are not committed. Discard with `git checkout -- apps/desktop/src-tauri/src/ble.rs apps/desktop/src-tauri/src/ble_android.rs apps/desktop/src-tauri/src/bridge.rs`.
- `crates/cave-wasm/src/x1fw.rs` and `sheets.rs` had rustfmt drift before this work; `cargo fmt --check` still fails there.
- Known limits written into the specs: concurrent unit-bearing edits during a shot move are last-writer-wins; two
  "Turn all by" at once keep the later one; sheets are still one JSON text each (two people editing one sheet can lose a
  change); the halo copy-in can override a halo set on another device before sync.

## Open points the specs list for you

- Piece 2: Lead group folding at 1440 px; whether Kind is worth an Info row; the Note / Team note overlap.
- Piece 3: prefix is warned, not refused; the phone picks one trip at a time; no confirm before unticking a linked trip
  (Undo brings it back); which placement a scan page's Fit and look follow.
- Piece 4: should sheets draw the halo; a phone Sheet screen; "Shows" as the group name.
- Media: times typed are read in the offset the item carries (not a location time-zone lookup).
