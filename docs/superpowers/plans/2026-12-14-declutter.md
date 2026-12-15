# Interface Clean-up (Declutter) Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers-extended-cc:subagent-driven-development (recommended) or superpowers-extended-cc:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Build the 18 clean-ups Nathan chose (spec items 0–17): less on screen at once, no helper text, one line-icon style, scan pages whose trips follow their stations.

**Architecture:** Mostly Svelte changes grouped by screen so groups touch disjoint files and can run in parallel; one engine change (scan page trips worked out from matched stations, `crates/cave-scans` + a `cave-wasm` door); the helper-text and icon sweep runs last over everything.

**Tech Stack:** Svelte 5 runes, TypeScript, lucide icons, Rust (cave-scans, cave-wasm), Node checks.

**User decisions (already made):** all in `docs/superpowers/specs/2026-12-14-declutter-design.md` ("Decisions, item by item"); the drawings in `docs/prototypes/declutter-mockup.html` and `docs/prototypes/declutter-round2-mockup.html` are the layout truth. Notably: item 6 "Remove them"; item 5 = 5A with the station inline and its walls on a second line; item 14 "Fold it in now", unplaced → no trip, old links ignored (kept in the file), adding from a trip's notebook does not tie.

Every task: read CLAUDE.md, the spec's item(s) and the mockup card(s) first; keep registry/undo/units/ribbon-height rules; no helper text, lucide icons only; `npx svelte-check --threshold error` 0 errors and `npm test` exit 0 in `apps/web`; stage only your files by name (never `apps/desktop/src-tauri/src/*.rs`); commit with `Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>`. Another task may be editing other files at the same time: a failure in a file you did not touch is theirs — re-run once, then report it.

---

### Task A: Survey screens (items 1, 2, 3, 17)

**Goal:** Phone Survey dock and top bar simplified, one-line Airplane tip, desktop Device Capture without help paragraphs.

**Files:** `apps/web/src/panels/SurveyPanel.svelte`, `apps/web/src/components/AirplaneHint.svelte`, `apps/web/src/components/SettingsSurvey.svelte` (the "Don't show again" switch), `apps/web/src/lib/phone-survey.ts` (+ its check) if labels live there.

**Acceptance Criteria:**
- [ ] Item 1: one row under Take shot: Undo shot, Next station ›, then Photo and Note as icon-only buttons (aria-labels kept); nothing cut off at 375 pt.
- [ ] Item 2: no link pill. Not connected: Connect. Connected: a button with a green dot, the device name and a chevron in Connect's place, opening a menu with Connection settings and Disconnect. Trip name on one line.
- [ ] Item 3: the tip is one line with × ; "Don't show again" is a switch in Settings › Survey (same stored preference).
- [ ] Item 17: Manual/Digital paragraph removed (tooltips on the two buttons); "Or hold DIST+M…" → a labelled select "X1 scan mode checks as"; gimbal paragraph removed, its ⓘ opens the Handbook page.

**Verify:** svelte-check 0 errors; `npm test` exit 0.

---

### Task B: Notebook screens (items 4, 5A, 15)

**Goal:** Read-only station rows; shot rows with the station inline, walls on a second line, swipe-to-delete; desktop Notebook bar summary.

**Files:** `apps/web/src/panels/StationsPanel.svelte`, `apps/web/src/panels/NotebookPanel.svelte`, a small engine-free helper + check if useful (e.g. `apps/web/src/lib/swipe.ts`, `tests/swipe.check.ts`).

**Acceptance Criteria:**
- [ ] Item 4 (phone compact): each station row shows label, depth, a status chip and "who · team note" as text; tap picks the station (setPick) so its slide-up edits them. No inputs in rows.
- [ ] Item 5A (phone compact): each station is one block: the station label inline with its outgoing shot's Tape/Az/Inc (labels inside the boxes, as `LengthField prefix`), the station's L R U D on a second line under it (letters inside). Splays and backsight columns keep working. The trash button is gone; a shot block swiped left (pointer events, ≥ 60 px) reveals a red Delete that removes the shot (same engine call as today, one undo step); swiping back or tapping elsewhere hides it.
- [ ] Item 15 (desktop): the bar keeps Undo/Redo, the trip chip, +, delete trip, Backsights, Scans; Name/Date/Team/Instruments/Decl. fields go; a one-line summary ("11 May 2024 · Decl. — · 3 cavers · instruments") that, clicked, picks the trip (its settings show in the ribbon). The empty-table paragraph goes.

**Verify:** svelte-check 0 errors; `npm test` exit 0.

---

### Task C: Viewers and lists (items 7, 11, 12, 13)

**Files:** `apps/web/src/components/PhotoView.svelte`, `apps/web/src/components/PhotoSheet.svelte`, `apps/web/src/components/VoiceNoteSheet.svelte`, `apps/web/src/components/CaveShelf.svelte`, `apps/web/src/panels/PhotosPanel.svelte` (header only).

**Acceptance Criteria:**
- [ ] Item 7: viewer footer Edit · Share · ⋯ (Remove inside ⋯); no Move to station; Edit's sheet holds Trim (the existing trim handles) and Poster frame for a clip.
- [ ] Item 11: Language + Transcribe again inside a folded "Transcript options".
- [ ] Item 12 (phone): one + button in the Photos/Videos header offering Take photo / Record clip (the existing CameraButton ask flow) and Choose from library (the existing add-files path).
- [ ] Item 13: Samples (N) folded to one row when the shelf has a cave of its own; open when it has none.

**Verify:** svelte-check 0 errors; `npm test` exit 0.

---

### Task D: Phone settings (items 6, 8, 9, 10)

**Files:** `apps/web/src/components/SettingsConnection.svelte`, `apps/web/src/components/SettingsSketch.svelte`, `apps/web/src/components/SettingsCave.svelte`, `apps/web/src/components/SettingsAbout.svelte`, `apps/web/src/components/UserMenu.svelte` (open its feedback tab from outside).

**Acceptance Criteria:**
- [ ] Item 6: Standard, Accuracy and Calibration removed from Settings › Connection (stored values untouched; desktop keeps calibration); Show every device, the Log row, the UUID box and the frame log inside a collapsed `<details>` "Diagnostics".
- [ ] Item 8: tick boxes in a two-column grid first, Symbols standard, then folded "Grid and snap" and "Drawing feel", Clear favorites last.
- [ ] Item 9: one Export… opening a small sheet with DXF and CSV.
- [ ] Item 10: About shows build info and Send feedback… which opens the avatar menu's feedback form; About's own form removed.

**Verify:** svelte-check 0 errors; `npm test` exit 0.

---

### Task E: Scan pages' trips from their stations (item 14)

**Files:** `crates/cave-scans/src/lib.rs` (+ tests), `crates/cave-wasm/src/*` (a door), `apps/web/src/lib/engine.ts`, `apps/web/src/panels/ScansPanel.svelte`, `apps/web/src/lib/scan-props.ts` (+ `tests/scan-props.check.ts`), the Map menu file that holds the other Scans switches (find it).

**Acceptance Criteria:**
- [ ] Rust: `page_trips(doc, path) -> Vec<Id>`: the trips of the stations a page's spots are matched to, across all its placements (map/profile/section), in trip order, deduplicated; none when unmatched; a match to a removed station ignored; old hand links never counted. Tests for each case. Nothing new is stored.
- [ ] The places that listed a trip's scans (Notebook › Scans for a trip, the scan-page registry "Trips" property) use the worked-out trips; the "Trips" property becomes read-only.
- [ ] ScansPanel: no Trip menu, no Link/Unlink; each page row shows its trips as chips or "not placed"; Place in / at / Sketch only while Trim or Align is on; Reopen inside the Add menu; the help line removed; "Show under map" moved to the Map menu's Scans switches.
- [ ] Old links stay in the file untouched (format rule) and unused.
- [ ] `cargo test -p cave-scans`, clippy `-D warnings`, the wasm32 build, the wasm rebuild for the web app, svelte-check, `npm test`, code index regenerated.

**Verify:** `cargo test -p cave-scans && cd apps/web && npx svelte-check --threshold error && npm test`.

---

### Task F: View tab regroup (item 16)

**Files:** `apps/web/src/components/Ribbon.svelte` and wherever the View/Annotation/Draw tab groups are defined (`apps/web/src/lib/commands.ts` or the tab table in Ribbon).

**Acceptance Criteria:**
- [ ] Map style, Rock halo, Frozen → one "Map display" group; Keyboard inside "Layout"; Panels shows Map, Profile, Section + a dropdown for the rest; "Lock view" removed from the tab (the view cube keeps it); Notes and leaders in the Draw tab; Annotation tab removed. Every function stays reachable (aliases/catalogue unchanged).
- [ ] Ribbon height unchanged; fits 900 px with the More button as now.

**Verify:** svelte-check 0 errors; `npm test` exit 0.

---

### Task G (last): No helper text anywhere, one icon style (item 0)

**Files:** every `.svelte` under `apps/web/src` with instruction lines or glyph icons; `CLAUDE.md` (the two standing rules).

**Acceptance Criteria:**
- [ ] No always-visible instruction text remains (search classes `tip`, `hint`, `help`, `howto`, `lead`, `explain`, long `<p>` under controls, empty-state paragraphs); empty states become one action button where there is one; status/warnings that need action stay.
- [ ] ▶ ⚠ ★ ✓ ▸ used as icons replaced with lucide icons; presence reaction emoji untouched.
- [ ] CLAUDE.md gains the two rules (no helper text; flat line icons only).
- [ ] svelte-check, `npm test`, handbook check pass.
