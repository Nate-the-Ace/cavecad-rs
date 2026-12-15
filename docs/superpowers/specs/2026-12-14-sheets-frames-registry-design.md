# Viewframes, section grids, sheets and the rock halo on the registry: design

Date: 2026-12-14. Status: drafted while Nathan was asleep; he approved going ahead with the recommended choices.
Decisions 1–6 were given with the task; every other decision is **decided by Claude, for review**. Fourth of four
pieces that put every setting of every object into the property registry (1 media; 2 stations, shots and drawn things;
3 trips, members and scan pages; 4 this). Mockup: `docs/prototypes/registry-sheets-mockup.html` (generator
`docs/prototypes/tools/build_sheets.py` with `tools/tmpl_sheets.html`, styled by `ribbon-registry-snaps/app.css`).
Builds on `2026-12-13-ribbon-registry-design.md` (the picked-things tab), piece 1's `info` control and piece 2's `Name`
group and `Prop.one`.

## Why

Viewframes, section grids and the rock halo each have a ribbon tab of their own (`components/ViewframeTab.svelte`,
`SectionGridTab.svelte`, `HaloTab.svelte`, registered in `lib/inspectors.ts`), so none of their settings can be changed
on several at once, and the phone has no strip for them. A stored sheet has no settings tab at all: its name, paper and
band are fixed when it is made, and its title block words cannot be typed (`engine.sheetSetValues` exists; nothing calls
it). A viewframe's Twist, Label and hidden kinds are stored (`cave_sheet::sheetset::Viewframe`) but have no control. The
rock halo is kept per device (`cave.options` in localStorage: `halo`, `haloReach`, `haloFade`), so two people looking at
the same cave see different halos. The standing rule (CLAUDE.md, 2026-11-25) says every setting of every object is a
registry property.

## What changes for a person

- **Viewframe** (click a frame in the Sheet panel; Shift-click more): **Frame** group (Scale, 1:N typed, Twist, Lock,
  Label), **Shows** group (Walls, Centreline, Linework, Passage lines, Geology, Annotation, Symbols, Other), Actions
  (Focus inside, Delete, Undo/Redo, Done). A section cell shows Lock, its own Shows (LRUD ticks, Station mark) and Info
  (its grid's scale).
- **Section grid** (choose it in the Sheet panel's list; Shift-click more): **Sections** (Which, Trip), **Paper**
  (Paper, Scale, Portrait), **Shows** (Label, LRUD ticks, Station mark, Border, Title block), **Title block** (the
  words), Actions (Pick stations, Regenerate, Delete grid, Undo/Redo, Done).
- **Sheet** (choose it in the list, or click its empty paper): **Name**, **Paper** (Paper, Portrait, Band for the
  title), **Title block**, Actions (Add viewframe, Delete sheet, Undo/Redo, Done).
- **Rock halo** (View tab › Rock halo › Settings): **Halo** (Show, Distance, Fade), now kept in the cave.

## Decisions

1. **New kinds** (given): registry subject types `viewframe`, `sectiongrid`, `sheet`, `halo`. Viewframes and section
   grids are multi-pickable (Shift-click in the Sheet panel); a sheet is picked from the Sheet panel's sheet list. Each
   gets the standard picked-things tab and the phone strip. `HaloTab`, `ViewframeTab`, `SectionGridTab` retire once the
   registry draws all they did; their actions move to Actions.
2. **Viewframe** (given): Scale (list + typed 1:N; several: one value on all), Locked, Twist, Label (one only), hidden
   kinds as toggles per drawn-kind family. Box and map centre stay geometry. A section cell's scale and turn are its
   grid's (read-only Info).
3. **Section grid** (given): Which (all / trip / picked), Trip, Scale (0 = best fit), Paper, Turned, Title block on,
   cell extras (label, LRUD, mark, border), title values. Picked stations stay the checklist / map-pick action.
4. **Sheet** (given): Name (one only), Paper, Turned, Band, title values. Furniture pieces stay generated.
5. **Rock halo** (given): moves from device localStorage into the cave as Setting entities; the first open of a cave
   copies the device's values in once. See 25–27.
6. **Out** (given): cave-wide preferences (units, grid, snap, view options, drawing scale). Also (Claude) the Sheets
   tab's quick sheet (`lib/sheet.svelte.ts`, `cavecad.sheet` in localStorage): a print set-up, not a thing in the cave.
7. **Groups** (Claude, for review). New `GROUPS` entries `Frame`, `Sections`, `Paper`, `Shows`, `Title block`,
   `Halo`, inserted after `Leader` and before `Dimensions` (no kind has both these and the survey groups, so only their
   order among themselves matters). Sheet Name uses piece 2's `Name` group; read-only rows use `Info`.
8. **Subjects and ids** (Claude, for review). `SubjectType` gains `'viewframe' | 'sectiongrid' | 'sheet' | 'halo'`.
   Ids: a viewframe `<sheet id>|<frame id>` (as `pickFrame` uses today), a grid its group (`sections-1`), a sheet its id,
   the halo `halo`. `PickKind` gains `'sheet'`.
9. **Picking** (Claude, for review). Frames are Shift-clicked on the shown sheet; showing another sheet lets go of
   them. Frames, sheets and grids never mix with each other or with Map picks (picking one kind lets go of the others):
   `togglePick` gets a "same family" rule, so no tab offers a setting half the pick lacks. The halo is always alone. The
   Sheet panel's `<select>` becomes a list (button + popup): your sheets, then one row per section grid with its sheets
   under it; click shows and picks, Shift-click adds a row of the same kind. Clicking a sheet's empty paper picks that
   sheet (today it lets go); Escape lets go.
10. **A grid's sheets pick the grid** (Claude, for review), as today: no Sheet tab of their own (name and paper are the
    grid's). A hand-changed grid sheet still picks its grid.
11. **Section cells** (Claude, for review): Scale and Twist as `info`; no Label (the grid writes it); Lock kept; Shows
    = LRUD ticks and Station mark (the frame keys `lrud`, `mark` that `lib/sheet-draw.ts` already reads); survey and
    drawn families do not apply. A change sets `auto.edited` as `editFrame` does today, and a hint says Regenerate will
    keep that sheet.
12. **Locked frames** (Claude, for review): Scale, 1:N and Twist are greyed with "Locked: unlock to change". Several
    picked and only some locked: the change skips locked frames and a `hint` says how many kept theirs. `Prop` gains
    `disabled?(s): string | null`; `RegistryGroup` and `CommonProps` grey a control when every subject gives a reason.
13. **Scale** (Claude, for review): today's list (`orderedScales`, the View tab's units first) plus "1:N (custom)" for an
    unlisted value; typed `1:240`, `240` or `1" = 20 ft` (parsed in one helper, `parseScale` in `lib/sheet-scale.ts`,
    with a Node check); N within 10–100 000 (`cave_draw::SCALE_RANGE`). Several: one value set on all, no relative shift.
14. **Twist** (Claude, for review): degrees counter-clockwise as stored, wrapped to −180…180, turning about the frame's
    middle (the map point there stays, which is what `center` already means). Several: one value on all, VARIOUS when
    they differ.
15. **Shows** (Claude, for review): eight buttons (`look: 'button'`, pressed = shown): Walls (`passage-wall`),
    Centreline (`centerline`), one per Draw-tab family (`cave_style::TOOL_GROUPS`: Linework, Passage lines, Geology and
    relief, Annotation, Other) and Symbols (every `sym-*`). A family button adds or removes all its kinds in `hidden`; a
    family partly hidden in one frame, or differing between frames, reads VARIOUS. Stored per kind, as today, so older
    versions read it; a kind added to a family later shows until the button is pressed again (accepted).
16. **Label** (Claude, for review): text, `one: true`, map frames only; empty = no label.
17. **Viewframe actions** (Claude, for review): Focus inside (one map frame), Delete (one or several; never the last
    frame of a sheet, today's rule), Undo/Redo (`sheets`), Done.
18. **Which and Trip** (Claude, for review): a `segmented` select (All sketched / By trip / Picked). Trip is greyed
    unless By trip; By trip with no trip takes the first, as today. Choosing Picked starts from the stations shown now
    (`startPicking`). Several grids share Which and Trip; Pick stations needs one grid.
19. **Grid writes** (Claude, for review): every change lays the grid out again in one undo step (`sheets`), as `regrid`
    does, and reports the sheets kept because they were changed by hand.
20. **Title block words** (Claude, for review): one property per field of `cave_sheet::title::FIELDS` except
    `sheetNumber` (it is the sheet's Name): twelve. The ribbon shows Cave name, Location, Surveyed by, Date; the rest
    have `more: true` and sit under the group's **All fields…** fold-out; the phone lists all. A linked field that
    follows the notebook reads empty with the notebook's words as its placeholder (blue); typing makes it the person's
    (`title::edit`), clearing follows the notebook again (`title::relink`). A grid's write goes to the grid (all its
    sheets and its kept settings); a sheet's to that sheet. One field per write, so two people typing different fields
    both keep theirs.
21. **Sheet Name** (Claude, for review): `one: true`; empty refused; a name another sheet has refused (the chooser would
    list two alike and the Sheet line would print twice). The field goes back and says why.
22. **Paper, Portrait, Band** (Claude, for review): a frame whose box equals the old usable box (`default_rect`) is
    fitted to the new one; other frames keep their size in inches and are moved back inside the margin if they would
    fall off; no frame's `center` changes. Engine `sheetset::repaper`.
23. **Sheet actions** (Claude, for review): Add viewframe (also stays on the panel's bar), Delete sheet (new, one undo
    step), Undo/Redo, Done. **Grid actions**: Pick stations, Regenerate, Delete grid (new: its sheets and its
    `sheetgen:` settings, one undo step), Undo/Redo, Done.
24. **Undo scopes** (Claude, for review): viewframes, sheets and grids on `sheets` (the Sheet panel's history); the
    halo on `settings`.
25. **The halo is three Settings** (Claude, for review): keys `halo` (Show, `1`/`0`), `halo-reach` (metres, 1–60) and
    `halo-fade` (0–1), each its own Setting entity (`setting_id(key)`), so two devices changing Distance and Fade at the
    same time both keep theirs. Missing keys read as today's defaults (on, 6 m, 0.5). The View tab's Rock halo button
    (`Ribbon.svelte`) and the `view.halo` function (`lib/run-function.ts`) write the cave too.
26. **Copying the device's halo in** (Claude, for review): once, on open, only when the cave has none of the three keys,
    the cave can be edited (`lib/readonly.ts`), and the device's stored values differ from the defaults. It is a real
    edit (it syncs) but is put on no undo history, so the person's first Undo never undoes something they did not do.
    The device keys stay as they are (other caves may still need copying). A read-only cave shows its own values or the
    defaults. Known limit: a copy made before this device has synced may override a halo another device already set
    in the same cave, since the check only sees the keys this device holds.
27. **File format** (Claude, for review): no new field, no new kind, no new sheet JSON key. Setting entities and
    `SettingKey`/`SettingValue` exist; a new key is plain data every reader carries. **No museum folder.** But the sheet
    JSON (`SheetDef`, `Viewframe`, `PieceDef`, `Auto`, `MatchEdge`, the grid's `SectionGridParams` and `GenParams`) is
    read into fixed structs and written back whole, so a key from a newer version is dropped on the next save. This
    piece adds `#[serde(flatten)] extra: serde_json::Map<String, Value>` to each so unknown keys are carried (format rule:
    "unknown data from a newer version is carried, not dropped"), with a round-trip test.
28. **Ribbon height and folding** (Claude, for review): every new group is two short rows; Shows 4 × 2 small buttons;
    Title block 2 × 2 fields plus All fields…. At 1440 px all fit except a section grid, whose Title block folds into
    its button (rule unchanged).
29. **Phone** (Claude, for review): the phone has no Sheet screen today. The strip needs nothing of its own
    (`PhoneObjectSettings` › `CommonProps` lists the registry rows), so it works wherever the Sheet panel shows at phone
    width; a phone Sheet screen is separate work.

## Parts

### Engine (Rust)

Sheets are JSON blobs in Setting entities (`cave_draw::blobs`, keys `sheet:<id>` and `sheetgen:<group>`); today the
web app edits a sheet by reading it, changing it in JavaScript and calling `sheet_put` with the whole JSON
(`lib/viewframe.svelte.ts` `editFrame`). The new doors move each change into Rust, reading the sheet fresh at write time
and changing one thing.

`crates/cave-sheet/src/sheetset.rs` (pure). **Do not exist yet:**
- `FrameEdit { feet_per_inch: Option<f64>, twist: Option<f64>, locked: Option<bool>, label: Option<String>, hidden:
  Option<Vec<String>> }` and `edit_frame(def: &mut SheetDef, frame: &str, e: &FrameEdit) -> Result<(), SheetError>`:
  scale within the range, twist wrapped, a locked frame refuses scale and twist (`SheetError::Locked`), a section frame
  refuses scale, twist and label (`SheetError::FromGrid`); sets `auto.edited` on a generated sheet. A new
  `SheetError` enum (`NoFrame`, `Locked`, `FromGrid`, `BadScale`, `UnknownPaper`, `NameTaken`, `EmptyName`, `LastFrame`).
- `SheetEdit { name, paper, turned, band }` (all `Option`) and `edit_sheet(def, others: &[SheetDef], e, filled) ->
  Result<(), SheetError>` (name rules of decision 21; paper/turned/band through `repaper`).
- `repaper(def: &mut SheetDef, filled: &BTreeMap<String, String>)`: decision 22, called after paper, turned or band
  changed (compares with the old `default_rect`).
- `remove_frames(def, ids) -> Result<(), SheetError>` (never the last frame).
- `set_title(values: &mut Values, field: &str, text: Option<&str>)`: `Some` → `title::edit`, `None`/empty →
  `title::relink`; refuses `sheetNumber` and unknown ids.
- `extra` catch-all fields (decision 27) on `SheetDef`, `Viewframe`, `PieceDef`, `Auto`, `MatchEdge`.

`crates/cave-wasm/src/sheets.rs` doors, each one edit recorded on `sheets` (`apply`). Exist: `sheets_list`,
`sheet_put`, `sheet_remove`, `sheet_new`, `sheet_render`, `sheet_title_values`, `sheet_gen_params`, `sheet_generate`,
`sheet_generate_sections`, `sheet_set_values`. **Do not exist yet:**
- `sheet_set_frame(sheet, frame, edit_json)` → `edit_frame`.
- `sheet_set(sheet, edit_json)` → `edit_sheet` (with every other stored sheet for the name check).
- `sheet_set_title(sheet, field, text)` and `sheet_grid_set_title(group, field, text)` (one field; the grid version
  writes every sheet of the group and `values` in its `sheetgen:` settings, like `sheet_set_values` does for the whole
  map today). Empty text relinks.
- `sheet_remove_frames(sheet, ids_json)`.
- `sheet_grid_set(group, patch_json)`: reads the grid's kept settings fresh, applies a partial `SectionGridParams`
  (any of mode, trip, feet_per_inch, paper, turned, hidden, title), then runs today's `sheet_generate_sections` body
  (factored into a private `generate_sections_now(doc, p)`), so the read-change-lay-out is one engine call.
- `sheet_remove_group(group)`: removes the group's sheets (`sheet:` keys whose `auto.group` matches, hand-changed ones
  too: the person asked to delete the grid) and its `sheetgen:` key.
- `SectionGridParams` and `GenParams` gain the `extra` catch-all.

`crates/cave-draw/src/lib.rs` (beside `drawing_scale` / `set_drawing_scale`). **Do not exist yet:**
- `pub struct Halo { show: bool, reach: f64, fade: f64 }`, `HALO_DEFAULT`, `HALO_REACH_RANGE: (f64, f64) = (1.0, 60.0)`.
- `halo(doc) -> Halo` (missing or unreadable keys → default).
- `set_halo_show(doc, bool)`, `set_halo_reach(doc, f64)`, `set_halo_fade(doc, f64) -> Result<Vec<Action>, DrawError>`
  (clamped; nothing when unchanged), each through `blobs::put` (keys `halo`, `halo-reach`, `halo-fade`).
- `halo_is_set(doc) -> bool` (any of the three keys present).

`crates/cave-wasm/src/lib.rs` doors: `halo() -> json`; `set_halo(field, value)` recorded on `settings`;
`halo_adopt(json)`: applies all three in one edit when `!halo_is_set`, recorded on **no** history (decision 26; it still
journals and syncs like any op).

### Web

- `lib/engine.ts`: the new doors (`sheetSetFrame`, `sheetSet`, `sheetSetTitle`, `sheetGridSetTitle`,
  `sheetRemoveFrames`, `sheetGridSet`, `sheetRemoveGroup`, `halo`, `setHalo`, `haloAdopt`); write doors listed in
  `lib/readonly.ts`.
- `lib/properties.ts`: `SubjectType` (decision 8); `GROUPS` (decision 7); `Prop.disabled?(s)`; `Prop.more?: true`.
- `lib/sheet-props.ts` (new, engine passed in like `media-props.ts`, so `tests/properties.check.ts` can run it):
  - viewframe: `frame.scale` (Frame, `select`, options from `sheetOptions` + custom), `frame.ratio` (Frame, `text`,
    parsed by `parseScale`), `frame.twist` (Frame, `angle`), `frame.locked` (Frame, `toggle`, `look: 'button'`, face
    `lock`), `frame.label` (Frame, `text`, `one`), `frame.shows.<family>` × 8 (Shows, `toggle`, `look: 'button'`),
    `cell.lrud`, `cell.mark` (Shows, section frames only), `cell.scale`, `cell.grid` (Info). Writes `sheetSetFrame`.
  - section grid: `grid.mode` (Sections, `select`, `look: 'segmented'`), `grid.trip` (Sections, `select`, disabled
    unless trip), `grid.paper`, `grid.scale` (Best fit = 0), `grid.turned` (Paper), `grid.show.label|lrud|mark|border`,
    `grid.title` (Shows), `title.<field>` (Title block). Writes `sheetGridSet` / `sheetGridSetTitle`.
  - sheet: `sheet.name` (Name, `text`, `one`), `sheet.paper`, `sheet.turned`, `sheet.band` (Paper), `title.<field>`.
    Writes `sheetSet` / `sheetSetTitle`. `title.<field>` is ONE property per field for sheets and grids (reads from
    `sheetTitleValues` and the stored link).
  - halo: `halo.show` (Halo, `toggle`), `halo.reach` (Halo, `range` 1–60, format through `formatLength`),
    `halo.fade` (Halo, `range` 0–1, format "holds, then drops" / "even" / "quick, long tail" as `HaloTab` does).
- `lib/property-defs.ts`: `PROPERTIES` spreads the sheet props; `loadSubjects` takes `frames`, `grids`, `sheets`,
  `halo` and reads `sheetsList` / `sheetGenParams` / `halo` once per load.
- `lib/cave.svelte.ts`: `PickKind` adds `sheet`; `togglePick` multi-pick for `viewframe`, `sectiongrid`, `sheet` with the
  family rule (decision 9); `haloReach`, `haloFade` and a new `haloOn` read the cave (`engine.halo()`, re-read on
  `cave.version`) instead of `option`. On cave open (where `cave.version` resets), call `haloAdopt` with the device's
  `halo`, `haloReach`, `haloFade` options when they differ from the defaults.
- `lib/ribbon-groups.ts`: `PickFacts` gains `frames`, `cells`, `grids`, `sheets`, `halo`; `tabTitle` / `whatName`
  ("Viewframe", "Viewframes (2)", "Section cell", "Section grid", "Sheet", "Rock halo"); `ActionId` adds
  `focus-inside`, `delete-frames`, `pick-stations`, `regenerate`, `delete-grid`, `add-viewframe`, `delete-sheet`,
  `undo-sheets`. `components/PickActions.svelte` draws and runs them (code moved from `ViewframeTab`,
  `SectionGridTab` and `SheetPanel`'s `addViewframe`).
- `components/RegistryGroup.svelte`, `CommonProps.svelte`: `disabled` (greyed with the reason as tooltip), `more`
  (desktop: an All fields… fold-out under the group; phone: listed), the linked placeholder for title fields.
- `panels/SheetPanel.svelte`: the sheet/grid list (decision 9); Shift-click adds frames; empty paper picks the sheet.
- `lib/viewframe.svelte.ts`: keeps `vf` (`inside`) and `pickFrame`; `editFrame` goes (its callers use the doors).
  `lib/section-grid.svelte.ts`: `regrid` calls `sheetGridSet`.
- Retire `components/HaloTab.svelte`, `ViewframeTab.svelte`, `SectionGridTab.svelte` and their `INSPECTORS` entries;
  `InspectorKind` is then scans and measurements only. Update the CLAUDE.md registry paragraph's list of kinds with a
  tab of their own.
- `Viewport3D.svelte`, `ProfilePanel.svelte`, `SectionPanel.svelte`, `Ribbon.svelte`, `lib/run-function.ts`: read and
  write the halo through the new helpers.

## Tests

- Rust `cave-sheet`: `edit_frame` (twist wraps; scale out of range refused; locked refuses scale and twist; section
  frame refuses scale, twist, label; `auto.edited` set); `repaper` (default-box frame refits, a detail frame moved back
  inside, centres unchanged; band off/on); `edit_sheet` (empty and taken names refused); `remove_frames` refuses the
  last; `set_title` edit then relink follows the notebook again; **unknown keys round-trip** through load, edit, save for
  `SheetDef` and `Viewframe`.
- Rust `cave-wasm`: `sheet_set_frame` is one undo step on `sheets`; `sheet_grid_set` with only `paper` keeps the
  stations of a Picked grid; `sheet_grid_set_title` changes one field on every sheet of the group and the kept settings;
  `sheet_remove_group` leaves other groups and hand sheets.
- Rust `cave-draw`: `halo` defaults; clamping; **convergence**: two documents set reach and fade concurrently, merged
  both ways, both values kept; `halo_adopt` writes only when unset and records no history.
- `tests/properties.check.ts`: two frames with different scales read VARIOUS and one write sets both; Label dropped for
  two; a locked frame's Scale disabled, a mixed pick's write skips the locked one; a family partly hidden reads VARIOUS
  and pressing it shows all its kinds; a linked title field reads empty with the notebook placeholder and an empty write
  relinks; grid Trip disabled unless By trip; halo reach formats in feet and metres.
- `tests/ribbon-groups.check.ts`: titles and actions for one frame, two frames, a cell, a grid, a sheet, the halo.
- `npm run test:units`-style check for `parseScale` (`1:240`, `240`, `1" = 20 ft`, `1 in = 20 ft`, junk).
- By hand, desktop and phone width, on **Pitfall Cave** and **Plumbline Pit**: a sheet with Main + Detail (VARIOUS
  scale, lock one and change both, Shows Symbols in one), Twist on a detail, section grid By trip → Picked → All with the
  title words typed and relinked, Delete grid then Undo, a sheet's paper ANSI B → A4 portrait (frames stay on paper),
  rename refused when taken, the halo changed on one browser and seen on another after sync, the copy-in on a fresh cave
  with non-default device values (and no Undo entry), folding at 1440 px.
- `npx svelte-check`, `npm test` in `apps/web`, and the full check list in CLAUDE.md before a commit.

## Out of scope

The other three pieces; the quick sheet's device settings; moving the box or map centre by typing (geometry, dragged);
furniture placement (generated); drawing the rock halo on sheets (now possible, not done); making sheets real entities
with field-level merging (today a sheet is one JSON text: two people editing the same sheet at the same moment can lose
one change); a phone Sheet screen; map-grid sheet generation (`sheet_generate`, unused by the web app).

## Open points for Nathan

1. Whole-sheet JSON writes can lose one of two simultaneous edits to the same sheet: accept for now, or plan sheets as
   entities?
2. Should sheets draw the rock halo now that it is cave-wide?
3. A phone Sheet screen: wanted, and when?
4. "Shows" for the hidden-kinds group, or "Layers" / "Draw"?
5. Halo as three keys (`halo`, `halo-reach`, `halo-fade`) rather than one key `halo`: fine?
