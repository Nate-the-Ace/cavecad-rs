# Trim & Place Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers-extended-cc:subagent-driven-development (recommended) or superpowers-extended-cc:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Build Trim & Place from the approved mockup, safe for two people working at once.

**Architecture:** Sketches and their parts are `ScanTrim` records in `cave-scans` (no new kind or field), read through one
index per call. Placement, estimates and the new bend are pure Rust; `cave-wasm` adds thin doors; the web app adds a panel
and its ribbon tab. Old trims and matches are shown as sketches until first changed.

**Tech Stack:** Rust (`cave-scans`, `cave-wasm`), Svelte 5, dockview, the existing room sync and presence.

**User decisions (already made):** the table in `specs/2026-12-31-trim-and-place-design.md`, "Decided".

**Before starting:** pull request 93 merged; Nathan has read the spec. Every task ends with the hand checks in `CLAUDE.md`
and its own commit. Tests are written first and seen to fail. Four pull requests, in order: A (1 to 4), B (5 to 7), C (8), D (9).

---

## A. Engine

### Task 1: The new bend
**Files:** create `crates/cave-scans/src/mls.rs`; modify `align.rs` (`fit`, `rubber` at line 481), `lib.rs`.
- [x] Tests: passes through every pick to 1e-6 m; two picks equal the rigid fit; three nearly straight picks do not fold (Jacobian positive on a 40 by 40 grid); same answer whatever the pick order; Pitfall Cave and Plumbline Pit profiles.
- [x] `pub fn mls(pairs: &[Pair]) -> Option<Mls>` with `at(x, y)`, weight `1 / d^3`, exact at a pick; port of `rubber` in the mockup's script.
- [x] Keep the thin-plate `rubber` for caves not switched yet (task 8). New sketches use `mls`.

**Verify:** `cargo test -p cave-scans mls`

### Task 2: Try the bend on real scans
**Files:** none kept; results in `docs/prototypes/trim-and-place-bend/README.md`, without cave names or places.
**So far (2026-12-31):** two scans with four stations each, the only ones on Nathan's Mac with three or more. The new bend is better on both; three more are wanted. No rubber-sheeted scan was found in any cave there, so task 8 may have little or nothing to move.

- [ ] Fit at least five of Nathan's placed scans with both bends; record folds and the distance traced lines would move.
- [ ] Stop and show Nathan before going on if the new bend looks worse on any of them.

### Task 3: Sketch records
**Files:** create `crates/cave-scans/src/sketch.rs`, `crates/cave-scans/tests/sketches.rs`; modify `records.rs` (`is_record` already skips marked views; keep its own marks apart), `trips.rs`, `lib.rs`.
- [x] Types: `Sketch { id, page, outline, kind, pins, wall, fit, turn, done, by }`, `Pin { x, y, at: PinAt }`, `PinAt::{Station(Id), Name(String)}`.
- [x] Doors, each returning actions for only what changed: `add_sketch`, `remove_sketch`, `set_kind`, `set_pin`, `remove_pin`, `set_wall`, `set_fit`, `set_turn`, `set_done`. Any change but `set_done` clears done.
- [x] `sketches(doc) -> Vec<Sketch>` in one pass, old trims and matches included; old ones are edited in the form they are kept in, and become new sketches only when their kind changes.
- [x] Tests: two people on one page, on one sketch, on one pin (last wins, one pin); offline then back; Undo of one's own only; 300 shuffled orders with repeats; no unknown kind or field; restore; saved file; deleting a trip keeps its sketches.
- [x] Speed test by hand: 300 pages and 20,000 drawn items, no slower than the present `placements` (about 3 ms).

**Verify:** `cargo test -p cave-scans --test sketches`

### Task 4: Placing, waiting and renames
**Files:** create `crates/cave-scans/src/place.rs`; modify `align.rs` (`placements`, `profile_runs`), `crates/cave-notebook/src/edit.rs` (`rename_station`), `crates/cave-fold/src/actions.rs`.
- [x] `state(sketch) -> Placed | Estimated | Waiting(names) | Needs(what)`, `predicted(sketch)`, `ready(sketch)`, `twin(page)` (loops sharing over 60% of their ground).
- [x] Borrowed size and turn exactly as the spec's rules; `placements` gains `estimated`, and finds a trip from the stations.
- [x] A waiting name resolves without a write; a pick made on a known station stores its id.
- [x] Bring in renames waiting names with their stations.
- [x] Tests: each rule; 20% disagreement; section sized when LRUD is typed later; a rename keeps the scan; Plumbline Pit (a pitch has no bearing).

**Verify:** `cargo test -p cave-scans -p cave-notebook -p cave-fold`

## B. The panel

### Task 5: Doors
**Files:** create `crates/cave-wasm/src/sketches.rs`; modify `apps/web/src/lib/engine.ts`.
- [x] One JSON door per task 3 function plus `sketch_list`, `sketch_states`, `sketch_preview` (a bend for a pin being dragged, nothing written). One Undo step each, scope `place` (add it to `Scope` in both places).
- [x] Port `twopeople.check.ts` to the real doors as `apps/web/tests/place-two.check.ts`: every case that passed in the proof, plus an un-updated engine taking the edits.

### Task 6: The panel
**Files:** create `apps/web/src/panels/PlacePanel.svelte`, `lib/place.svelte.ts`, `lib/place-draw.ts`, `components/tabs/place-tab.ts`; modify `lib/workspace.svelte.ts` (`PANELS`), `lib/function-catalog.ts`, `lib/run-function.ts`, `lib/property-defs.ts` (subject `sketch`: kind, fit, turn, done).
- [x] Build to the mockup: list, page, loop, card, name box, Complete, dragging, section wall, handle to turn, double warning, `PanelUndo`.
- [x] Ribbon tab: Pages, Sketch, List groups inside the fixed height. No helper text; lucide icons.
- [x] A drag bends a coarse grid, a fine one on release; under 16 ms a frame on a 6,000 pixel page.
- [x] Check in the browser on Pitfall Cave and Plumbline Pit, with the mockup beside it.

### Task 7: Working together, and Scans hands over
**Files:** modify `lib/presence.svelte.ts`, `lib/presence-draw.ts`, `apps/server/src/presence.ts`, `panels/NotebookPanel.svelte`, `panels/ScansPanel.svelte`, the handbook.
- [ ] Presence view `place`: page, pointer, loop being drawn, open sketch. An older server or app must ignore it.
- [ ] Waiting count beside the Notebook's next station.
- [ ] One panel called Scans replaces Trim & Place and the old Scans panel on the dock (spec, What leaves Scans; its own plan once the mockup is approved).
- [ ] Two real browsers over the internet: story of the mockup end to end, page pictures arriving, one side offline. This was never covered by the proof.

## C. Old scans

### Task 8: Switch to the new bend
**Files:** create `crates/cave-scans/src/switch.rs`; modify `crates/cave-wasm/src/sketches.rs`, `apps/web/src/lib/scans.svelte.ts`.
- [ ] `switch_actions(doc) -> { actions, scans, moved, left }`: the `bend|` mark plus moved points by the spec's 80% rule. Straight stretches, widths and point counts are kept.
- [ ] Tests: a traced line keeps its place on the drawing to 1 cm; a line over two scans; a line half off is left; two people at once end the same and nothing moves twice; Undo restores the lines and the old bend; a cave with no such scans writes only the mark; restoring an earlier version brings back lines and bend together; a line reshaped offline before the switch is moved once when it arrives.
- [ ] Run once on first open by someone who may edit, after the shelf keeps a copy; message with counts and Undo.
- [ ] Try on copies of Nathan's real caves and show the result before release.

## D. Finish

### Task 9: Release
- [ ] Full hand checks, code index, `CLAUDE.md` section, handbook page, museum folder if the file format test asks for one.
- [ ] Nathan tries it on a real data set before it is released.

## Risks
- **Real scans may bend differently from the simulation.** Task 2 comes early for that reason.
- **Moving drawn lines is the only step that changes finished work.** It is last, alone in its pull request, and undoable.
- **Teammates on old versions** see neither new placements nor the new bend until they update.
