# Sheet tools 2: page layout

Date: 2026-12-23. Branch `feat/sheet-tools`. Sheets only, desktop only, Sheets tab; working views untouched.
Mockup: `docs/prototypes/sheet-layout-mockup.html`. Nathan asked for "page layout: title block styles, north arrow
choices, auto legend, inset map, profile beside plan" and was asleep for the detailed design: **every decision below is
Claude's call, for his review.**

## Decisions (Claude's calls)

- L1. **Legend** is a furniture piece (`kind: legend`) with a **Legend** checkbox in the Show group, packed with title,
  scale bar, north arrow and key, drawn over the map on a paper backing, draggable (`PieceDef.at`) like the others.
  Its entries are built from what the sheet's frames actually show: each line/area kind present (drawn in its resolved
  Map Style look: colour, weight, pattern), each symbol family present (one sample symbol), survey line; the survey
  walls are keyed as `wall` with the sketched walls; no stations (sheets draw no station marks). At most 12 entries,
  most-used first; two columns. On a stored sheet the Legend and Key checkboxes put that piece on or take it off
  through one door (`sheet_set_piece`, one step in `sheets`); the web passes the legend's cached entry count to
  `sheet_render`, so drawing and dragging never recount it. A profile frame's Run is a registry property; another
  run re-centres the frame on that run's band.
- L2. **Title block style** `boxed` (today), `banner` (full-width dark strip along the bottom with the name and the
  title lines on one row; in B&W it stays dark ink with paper text), `minimal` (words only, serif name, no box).
- L3. **North arrow style** `arrow` (today, with the magnetic arm when declination is known), `rose` (eight-point
  compass rose with N), `minimal` (one line and N).
- L4. **Scale bar style** `blocks` (today), `line` (line with ticks and numbers), `dual` (metric and imperial bars).
- L5. The three styles are part of the cave's Map Style (settings `style.page.title|north|bar`, presets carry them:
  Classic ink and Print B&W boxed/arrow/blocks; Blueprint banner/rose/line; Field sketch minimal/minimal/line). They
  sit in a new **Page** group on the Sheets tab with two buttons.
- L6. **Add profile** adds a viewframe with `shows: "profile:<run>"` (the main run by default, chosen in the frame's
  settings like other frame settings), drawn from the extended profile (survey legs, profile walls, profile sketches) in
  the sheet's Map Style, at the sheet's scale, placed in the largest empty rectangle of the page not covered by other
  frames or furniture (fallback: lower right quarter). A sheet may hold several.
- L7. **Add inset** adds a small viewframe (`shows: "inset"`, about 1/5 of the page width) showing the whole cave
  (survey line and walls only, thin) with the main frame's extent outlined in the accent ink (dashed), placed in a free
  top corner. It follows the main frame when that moves.
- L8. Profile and inset frames are ordinary viewframes for picking, moving, resizing, locking and labels (`label`
  defaults "PROFILE" / "WHOLE CAVE"). They are not section cells; section grids are unchanged. Picking lines on the sheet
  (Map Style R4) works in plan frames only.
- L9. Buttons are toggles in the mockup for illustration; in the app they **add** a frame (one step in `sheets`),
  and the frame is removed like any frame.

## Data

- Settings `style.page.title` (`boxed|banner|minimal`), `style.page.north` (`arrow|rose|minimal`), `style.page.bar`
  (`blocks|line|dual`) via `cave_draw::map_style` with clamp/fallback on read; resolved in `cave_style` with preset
  values; own presets carry them.
- `SheetDef.pieces` gains kind `legend`; quick-sheet wants gain `legend` (serde default false). Viewframe `shows` gains
  `profile:<run key>` and `inset`. Old sheets unchanged; newer data carried.

## Engine

- `cave-sheet`: furniture packing for `legend` (size from its entry count, up to 12, two columns); title/north/bar
  shapes per style (new shape variants only where needed, serde backward-compatible); `largest_free_rect(sheet)`
  helper for placing a new frame; `add_profile_frame` / `add_inset_frame` rules in `sheetset` (one step each).
- `cave-wasm`: doors to add profile/inset frames (one step in `sheets`), the legend's entries for a sheet
  (`sheet_legend(sheet)`: kinds and symbol families present in its frames, counted), the profile band data for a
  profile frame (reuse `profile_band`).
- Web: sheet-draw draws profile frames (band geometry → sheet), inset frames, the legend from entries + palette, and the
  three style variants; Page group (`MapStyleGroup` part `page`) and the Legend checkbox (SheetGroup Show).

## Testing

- cave-sheet: packing with legend, each style's shapes, largest free rect on empty/busy pages, add profile/inset rules,
  serde tolerance, convergence of adding frames on two devices.
- cave-wasm: legend entries on Pitfall Cave; profile frame data on Pitfall and Plumbline Pit (vertical cave).
- Web: svelte-check, sheet scale tests; by hand: each style, legend contents, profile and inset placement, PDF.
