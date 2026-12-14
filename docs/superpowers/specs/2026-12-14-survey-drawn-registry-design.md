# Stations, shots and drawn things on the registry: design

Date: 2026-12-14. Status: drafted while Nathan was asleep; he approved going ahead with the recommended choices.
Decisions 1–4 were given with the task; every other decision is **decided by Claude, for review**. Second of four
pieces that put every setting of every object into the property registry (1 media; 2 this; 3 trips, members and scan
pages; 4 sheets, frames, section grids and the rock halo). Mockup: `docs/prototypes/registry-survey-drawn-mockup.html`
(built from the captured ribbon in `docs/prototypes/ribbon-registry-snaps/`). Builds on
`2026-12-13-ribbon-registry-design.md` (the picked-things tab) and uses piece 1's read-only `info` control
(`2026-12-14-media-registry-design.md`).

## Why

Some settings of stations, shots and drawn things are stored in the cave but can be changed in one panel only, or not
at all: a station's status, who has it and the team's note (Stations panel only), its name (Notebook only), which trip a
shot or a drawn line belongs to (nowhere), a shot's length and bearing switches and instrument class (nowhere, only
import), which symbol a symbol is (nowhere: delete and redraw), whether a line's stretches are straight (one stretch at
a time on the grip bar). The standing rule (CLAUDE.md, 2026-11-25) says every setting of every object is a registry
property, so several picked things share it and one change reaches all of them.

## What changes for a person

- **Station** (ribbon tab and phone strip): **Name** (one station only), **Status**, **Who has it**, **Team note**;
  read-only **Fixed E / N / elev.** on a fixed station.
- **Leg or splay**: **Trip**, **Left out of length**, **No bearing recorded**, **Class** (instrument class); read-only
  **Kind** (leg / splay), **Decl.** (its own, or the trip's), **Sweep** (a splay taken in a sweep).
- **Drawn**: **Symbol** (which symbol), **Trip**, **All stretches: Straight / Curved**; the **Other level** action in
  Actions for a Map line that starts where two passages overlap.

## Decisions

1. **Station** (given): Name (text; only when ONE station is picked; renamed through the same engine path as the
   Notebook's rename, so labels stay unique), Status (choice from `lib/station-table.ts` `STATUSES`), Who has it (text),
   Team note (its own text setting, apart from the Note). Fixed X/Y/Z: read-only info rows (coordinate entry is
   forbidden). Section sketch placement: not a setting (dragged).
2. **Shot** (given): Left out of length totals (switch), No bearing recorded (switch; never invents or deletes data),
   Trip (move the shot to another trip), Instrument class (feature / ridge / generic / backsight). Splay or leg, its own
   declination, sweep: read-only info rows.
3. **Drawn** (given): Symbol (symbols only), Trip, straight stretches as a press-style setting that sets every flag
   (mixed reads VARIOUS). A Map line's level stays an action ("Other level"). Tags, pen widths, leader attach points:
   out (tools write them, not people). Line/area colour: see 14.
4. **Read-only rows** (given) reuse piece 1's `control: 'info'`.
5. **Groups** (Claude, for review). `GROUPS` becomes: Name, Note, Symbol, Line, Text format, Leader, Dimensions,
   Measured, Flags, Mark, Lead, Trip, Scan, Photo, Voice note, Caver, Info (piece 1 adds Info; if it adds other
   groups, keep Lead and Trip after Mark and Info last). Lead = Status, Who has it, Team note. Class goes in Flags.
   All stretches goes in Line, after Linetype scale.
6. **One-only settings** (Claude, for review). `Prop` gains `one?: true`; `commonProps` leaves such a prop out when more
   than one subject is picked. Name is the first.
7. **Rename's history** (Claude, for review). The ribbon's and strip's rename is one undo step in the `stations` scope
   (the picked-station tab's Undo), not `notebook`. A name another station has is refused (`EditError::NameTaken`): the
   field goes back and the message names the station that has it. An empty name is refused the same way.
8. **Status, Who, Team note writes** (Claude, for review). Status choices: "—" (none; an unmarked lead reads "open (a
   lead)", as `effectiveStatus` shows in the Stations panel), then `STATUSES`. Each write reads the station fresh at
   write time (as the scan look props do) and changes one field, so a Status set by someone else is never overwritten
   by a Who change. Team note is written with `set_station_team_note`.
9. **The Note keeps its fallback** (Claude, for review). A station no leg arrives at (the start of a disconnected
   series) has no survey note, and the Note already reads and writes its team note (`note-prop.ts`). That stays: for
   such a station Note and Team note show the same text. Removing the fallback would leave those stations with no
   Note at all.
10. **Moving a shot to another trip never moves the cave** (Claude, for review). Distances and walls are stored in the
    trip's unit (`cave_draw::factor_of`), and the bearing is reduced with the shot's or trip's declination
    (`cave_notebook::page::applied_declination`). So the move: converts `ShotDistance` and `ShotLeft/Right/Up/Down` to
    the new trip's unit; when the declination the shot was reduced with differs from the new trip's, sets
    `ShotDeclination` to the old value (true bearing and the notebook's magnetic reading both stay); keeps `ShotOrder`
    (its place in survey order, which is cave-wide); one undo step in `stations`. Several shots move in one edit group.
    When the shot is what makes its from-station read the old trip's opening row (`TripStart*`: nothing arrives at the
    station and this is its first leaving leg), those walls are copied onto the new trip's opening row in its unit when
    that row is empty; a new trip whose opening row holds other walls (or is read by another station) refuses the move
    ("<trip> already has walls for its start station"). Known limit: values are stored in the trip's unit, so a move and
    a concurrent unit-bearing edit (a tape typed on another copy, or the new trip's unit changed) merge last-writer-wins
    in the trip's unit and can change the cave's size (pinned in `cave-notebook/tests/notebook.rs`,
    `a_move_and_a_concurrent_unit_bearing_edit_merge_last_writer_wins`); a future format that stores metres removes it.
11. **No bearing recorded, exactly** (Claude, for review). The switch sets `ShotAzimuthOmitted` only; readings are
    never touched. What the engine does with it today: the loop adjustment weights the leg as a pitch
    (`cave_survey::adjust` `PLUMB_SIGMA_ANGLE_DEG`) and walls are not turned by its bearing (`extract.rs`). A kept
    reading still places the leg (`traverse::offset` uses a reading when present). A leg with the switch on and NO
    reading is placed with bearing 0 only when it is a pitch (`cave_survey::is_plumb`: foresight and backsight
    averaged, at or past `PLUMB_DEG`, 85°); any other such leg is left unplaced and reported as `SkipReason::Unusable`,
    the same as a shot missing a reading, so "due north" is never invented, even when one copy turns the switch on and
    another tips the inclination. Turning it on is also refused at the door for a shot with no bearing that is not a
    pitch by that same rule (foresight -86 with backsight +70 averages -78: refused).
12. **Class** (Claude, for review) applies to legs and splays (both carry `ShotClass`). Choices: None (clears),
    Feature, Ridge, Generic, Backsight. For a splay it decides the splay layer (`cave_scene` `splay-feature` ...); for a
    leg it is kept and shown, nothing else.
13. **Trip is one shared property** (Claude, for review), `id: 'trip'`, for shots and drawn things, and for photos,
    clips and voice notes once piece 1's Trip is folded into it (done in this piece's plan, after piece 1 lands; its
    files are not touched before then), so a mixed pick moves together. Only the cave's trips are offered
    (`notebook_trips`); a drawn thing with no trip reads "(none)" and cannot be set back to none. Texts and the older
    symbol entities (`TextTrip`, `SymbolTrip`, `Kind::Text`, `Kind::Symbol`) are not drawn subjects today
    (`line_info` reads features only), so they are out.
14. **No line or area colour** (Claude, for review). The style text holds a colour, but the renderer draws lines and
    areas in their type's ink: `apps/web/src/lib/ink.ts` `looks()` returns `ink(st.ink)` whatever the style says, and
    the Map (`viewport/cave-view.ts` `strokeLines`), flat panes and sheets (`sheet-draw.ts`) stroke with that. The style
    colour is used only for words (text, a symbol's label, a leader's note: `lib/symbols.ts`). A colour setting would
    change nothing on screen, so it waits until the renderer draws it.
15. **Symbol** (Claude, for review) lists the catalogue's `sym-*` kinds (`cave_symbols::catalogue`, already in the web
    app through `setSymbolCatalogue`), applies to symbols only, and keeps place, size, rotation and label (only
    `FeatureType` changes).
16. **All stretches** (Claude, for review) applies to plain lines and areas, not symbols, texts or leaders. Reads
    Straight when every stretch is straight, Curved when none is (empty flags), VARIOUS otherwise (one line with some of
    each counts). Straight writes `"1"` × point count; Curved writes `""`.
17. **Other level** (Claude, for review) shows in Actions when exactly one Map line is picked and
    `map_line_level(...).other` is set; its tooltip names that leg; pressing it again moves the line back.
18. **Fixed coordinates** (Claude, for review) show only on a fixed station, as Fixed E / Fixed N / Fixed elev., in the
    View tab's unit (`formatLength`), as text, never as fields.
19. **Shot Info** (Claude, for review): Kind (Leg / Splay); Decl. ("+4.0° (own)" or "(trip)"); Sweep ("1 of 24 at
    B23") only for a splay in a sweep.
20. **What folds at 1440 px** (Claude, for review). The ribbon's folding rule is unchanged (fewest groups, right-most).
    The group order is chosen so the most used stay open: one station folds Lead (LRUD stays), one leg folds Flags
    (readings stay), one wall folds Actions (Type and Linetype stay). A wider window folds nothing.
21. **New flags never reset by accident** (Claude, for review). In the `set_shot` door the two new flags are
    `Option<bool>`: a caller that leaves them out leaves them as they are.

## Parts

### Engine (Rust)

No new fields, no format change, no museum folder: every setting uses a field that exists (`StationLabel`,
`StationStatus`, `StationTeamNote`, `StationAssigned`, `StationFixedX/Y/Z`, `ShotTrip`, `ShotExcludeFromLength`,
`ShotAzimuthOmitted`, `ShotClass`, `ShotDeclination`, `ShotSweep`, `FeatureTrip`, `FeatureType`, `FeatureStraight`).

Readers (`crates/cave-scene/src/detail.rs`):
- `StationDetail` gains `status`, `assigned` (`StationStatus`, `StationAssigned`) and `fixed: Option<[f64; 3]>`
  (`StationFixedX/Y/Z`, metres, when all three are set).
- `ShotDetail` gains `trip_id` (the `ShotTrip` id; today it has only the index and name), `exclude_from_length`,
  `azimuth_omitted`, `class` (`ShotClass` text), `declination: Option<f64>` (`ShotDeclination`), `applied_declination`
  (own or the trip's, as `applied_declination`), and `sweep: Option<{ first: String, index: usize, count: usize, at:
  String }>` from `ShotSweep`.
- `line_info` (`crates/cave-wasm/src/lib.rs`) gains `trip` (`FeatureTrip` id or empty) and `points` (fit point count,
  from `FeaturePath` / `FeatureAnchored`).

Setters. Exists: `cave_notebook::rename_station`, `cave_draw::set_station_mark`, `cave_draw::set_station_team_note`,
`cave_draw::set_stroke_kind` (Symbol), `cave_draw::set_stroke_straight`, `cave_draw::reanchor_stroke` (Other level, via
`reanchor_line`). **Do not exist yet:**
- `cave_draw::ShotEdit` + `set_shot`: add `exclude_from_length` and `azimuth_omitted`, written only when changed; the
  azimuth-omitted refusal of decision 11 (a new `DrawError::NoBearing`; today the enum has only `TooShort`, `BadStroke`, `NoStations`, `BadStyle`). `shot_now` reads them.
- `cave_draw::set_shot_class(doc, shot, class)`: validated with `cave_survey::ShotClass::parse`, empty clears.
- `cave_notebook::move_shot_to_trip(doc, shot, trip) -> Result<Vec<Action>, EditError>`: decision 10 (unit conversion
  with `factor_of` of both trips, `ShotDeclination` pin). It lives in `cave-notebook` beside `set_trip_declination`
  because it is about what the page shows.
- `cave_draw::set_stroke_trip(doc, id, trip)`: `FeatureTrip`, the trip must exist (`Kind::Trip`).

Doors (`crates/cave-wasm/src/lib.rs`), each one undo step:
- `rename_station(id, name)`: `scoped_edit("stations", |doc| cave_notebook::rename_station(...))`.
- `set_station_status(id, status)`, `set_station_assigned(id, who)`: through `station_edit`, each writing one field
  (a small `cave_draw::set_station_field` used by both, or `set_station_mark` with the fresh other two).
- `set_shot`: the `E` struct gains `exclude_from_length: Option<bool>`, `azimuth_omitted: Option<bool>`.
- `set_shot_class(id, class)`, `move_shot_to_trip(id, trip)`: `station_edit` / `scoped_edit("stations", ...)`.
- `set_line_trip(id, trip)`: `change_line` (the line's own view history, like every drawn edit).

Engine tests: each new setter's convergence (two orders, same result; `crates/cave-doc/tests/convergence.rs` style);
rename refuses a taken name and an empty one; trip move keeps the leg's length in metres and its true bearing across a
feet↔metres trip and a different declination, and the notebook page's magnetic reading stays; No bearing refused for a
non-vertical reading-less shot and allowed with a kept reading (the leg does not move); class parse and clear;
`set_stroke_trip` refuses an unknown trip.

### Web

- `lib/engine.ts`: the new doors; `StationDetail`, `ShotDetail`, `ShotEdit` and `lineInfo` types gain the new fields.
- `lib/properties.ts`: `GROUPS` order (decision 5); `Prop.one`; `commonProps` honours it.
- `lib/property-defs.ts`, new props:
  - `station.name` (group Name, `text`, `one: true`), `station.status` (Lead, `select`), `station.assigned` (Lead,
    `text`, label "Who has it"), `station.team_note` (Lead, `text`), `station.fixed_e/_n/_z` (Info, `info`, applies when
    `fixed`).
  - `trip` (Trip, `select`, options from `engine.notebookTrips()`; applies to shots and drawn things whose kind can carry
    `FeatureTrip`; writes `moveShotToTrip` or `setLineTrip`).
  - `shot.exclude_from_length`, `shot.azimuth_omitted` (Flags, `toggle`, through `editShot`), `shot.class` (Flags,
    `select`), `shot.kind`, `shot.declination`, `shot.sweep` (Info, `info`).
  - `symbol.kind` (Symbol, `select`, options the catalogue's `sym-*`, writes `setLineKind`).
  - `draw.straight` (Line, `press` look with two faces, Straight / Curved; read from `straight` + `points`; writes
    `setLineStraight`). If `RegistryGroup` cannot draw a two-face press, add a `segmented` look with two choices
    (the alignment buttons already use `look: 'segmented'`).
- `lib/ribbon-groups.ts`: new `ActionId` `'other-level'`, applying to one Map line (a `DrawnFacts.otherLevel` fact
  filled from `engine.mapLineLevel`); `components/PickActions.svelte` draws it and runs `engine.reanchorLine` (the code
  of `Viewport3D.svelte`'s `flipLevel`, moved to a shared helper so the just-drawn toast and the action are one function).
- Stations panel and Notebook keep their own columns and fields (they are tables, not settings of a picked thing) but
  call the same doors, so both histories stay right.
- Phone: nothing to add; `PhoneObjectSettings` › `CommonProps` lists the new rows.

## Tests

- `tests/properties.check.ts`: `one` drops Name for two stations; Status VARIOUS for three differing stations; a write
  of Status leaves Who as stored (fresh read); Trip shared by a shot and a wall; Straight / Curved / VARIOUS reading of
  flags (none, all, some; one line with some of each); Symbol applies only to symbols.
- `tests/ribbon-groups.check.ts`: `other-level` only for one Map line with another level.
- Rust tests above; `cargo test -p cave-draw -p cave-notebook -p cave-scene -p cave-wasm`.
- By hand, desktop and phone width, on **Pitfall Cave** and **Plumbline Pit** (vertical guard): rename (taken name
  refused, undo in the ribbon), status on three stations, move a shot between a feet trip and a metre trip (the cave
  does not move), No bearing on a pitch and refused on a sloping reading-less shot, class on a splay (its layer
  changes), Symbol swap, All stretches on a wall with mixed stretches, Other level on a line over two levels, folding
  at 1440 px.
- `npx svelte-check`, `npm test` in `apps/web`; the full check list in CLAUDE.md before a commit.

## Out of scope

Pieces 1, 3 and 4; line and area colour (decision 14); tags, pen widths, leader attach points; section sketch placement;
`TextTrip` / `SymbolTrip` (no drawn subject reads them); editing coordinates of any kind.
