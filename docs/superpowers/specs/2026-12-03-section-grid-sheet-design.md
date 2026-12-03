# Section grid sheet — design

Date: 2026-12-03. Status: approved design (mockup reviewed in chat), not built.

## Goal

A sheet that prints cross sections of the whole cave, or of stations a person picks, in a grid,
**all at one common scale**, so passage sizes compare by eye. It is a sheet like the map sheets:
same Sheet panel, same ribbon pattern, frames like viewframes, same title block, scale bar,
export and undo.

To have something to put on it, the demo Pitfall Cave opens with **generated section sketches**:
curvy walls that pass through each station's LRUD, with ledges, water, breakdown and sediment,
and formations.

Two parts, built in this order:

1. Sample section sketches for Pitfall (data).
2. The section grid sheet (model, generator, UI).

## Part 1: sample section sketches

### Where

New crate `crates/cave-samples` ("sample drawings for the demo caves"), public
`sample_sections(doc, ids, seed) -> Vec<Action>`. It depends on `cave-scene` (the section outline
and frame at each station, so walls are in exactly the frame the Cross Section panel uses, shafts
included) and `cave-draw` (to build `section-sketch` features). It is not put in `cave-fixture`
because `cave-scene` dev-depends on `cave-fixture`, which would make a cycle. Pure: no clock, no OS
entropy. Randomness is a small seeded PRNG (splitmix64 or similar) inside the module, seeded from
`seed` and the **station id** (never the label, never list position).

### When it runs

`cave_wasm::open_demo` builds the document as now. When the JSON carries `"sampleSections": true`,
it then applies `sample_sections` as one edit by the same actor. `apps/web/src/lib/demos.ts` sets
that flag for Pitfall only. `PitfallCave.json` (a golden file) is not changed, so every test that
reads it is unaffected. Plumbline Pit and Stairstep do not get sketches in the app, but the
generator's tests run on them (vertical-cave guard).

### Which stations

Every station `cave_scene::section_stations` lists as `outlined` (three or more measured wall
directions: LRUD ticks and splay tips, the ring the Cross Section panel shows dashed). The anchors
of the wall are the vertices of that station's measured outline (`section_at(...).outline`), so
the LRUD points are always among them.

### The wall

Points are `[across, up]` metres in the section frame (as `cave_draw::section_sketch` expects;
LRUD converted from the trip's unit).

1. Anchors: the measured outline's vertices, in angle order (for a plain LRUD station these are
   R `[r, 0]`, U `[0, u]`, L `[-l, 0]`, D `[0, -d]`).
2. Between each pair of anchors, 3 points along the edge pushed outward (away from the station) by
   a seeded bulge (0 at the anchors, 8 to 22 % of the edge length in the middle) plus a small seeded
   wobble.
3. The wall stroke goes through the anchors exactly (tested to 1 mm); the stored spline is a fit
   spline, so the curve passes through every point.
4. One closed `wall` stroke per station. (Open sides, `leftOpen` etc., are not shown differently in
   this step.)

### Character and features

The station's shape picks its character; a seeded draw adds variety. Types are existing palette
types in `cave-style`; nothing new is added to the palette.

| Character | When | Features drawn |
| --- | --- | --- |
| Canyon | `u + d > 2 (l + r)` | 2–3 `ledge` strokes stepping down both walls; a narrow notch in the floor |
| Low and wide | `l + r > 3 (u + d)` | `fill-blocks` boulders and `fill-debris` on the floor |
| Wet | `d` small (under 0.6 m) or seeded 1 in 5 | `fill-water` pool clipped to the floor, a straight water line |
| Plain | otherwise | 1–2 `ledge` or floor-step strokes |
| Any (seeded 1 in 4) | — | formations: `flowstone` stroke down one wall, `sym-stalactite` / `sym-stalagmite` symbols on ceiling and floor, a `dripline` across the ceiling |
| Any (seeded 1 in 3) | — | `fill-sand` or `fill-clay` floor sediment |

Fills are closed strokes of the fill type, kept inside the wall outline (built from the lower part
of the wall polyline plus a floor line). A symbol is stored the way the Cross Section panel stores
one: a `section-sketch` whose kind is the symbol's type key (`sym-stalactite`) and whose two points
are where it sits and which way is up / how big (as `lib/symbol-placement.ts` `placeSymbol` makes
them; the Rust side mirrors that two-point rule). Every feature names the
station and the trip that surveyed it, like a hand-drawn sketch, so the trip filter hides it.

### Properties of the output

- Deterministic: same document and seed give the same actions (ids from the passed `IdSource`).
- Order-independent: each station's strokes depend only on that station's id, LRUD and the seed,
  so applying stations in any order gives the same set (convergence test).
- These are ordinary authored features (a person can erase or redraw them). They are stored
  because the demo cave stands in for a cave someone sketched; the "source vs derived" rule is kept
  because nothing recomputes them later.

## Part 2: the section grid sheet

### Model (`crates/cave-sheet/src/sheetset.rs`)

`Viewframe` gains one field:

```rust
/// What the frame shows: empty for the map, `section:<station id>` for that station's cross section.
#[serde(default)]
pub shows: String,
```

A section frame:

- `center` is `[0, 0]` (the station) in section coordinates; `twist` is always 0.
- `feet_per_inch` is the grid's shared scale (every frame on every sheet of the grid has the same).
- `label` is the station label (display text, refreshed at render time from the id).
- `hidden` can contain `label`, `mark`, `lrud`, `border` to switch off the cell extras.

Older sheets have no `shows`, so they read as map frames (serde default). No file-format change:
sheets are blobs (`sheet:` prefix) and the field is new optional JSON.

### Generator (`sheetset::generate_sections`)

```rust
pub struct SectionGen<'a> {
    pub sections: &'a [SectionBox],   // in survey order: station id, label, extent [l, r, u, d] in feet
    pub paper: &'a str,
    pub turned: bool,
    pub feet_per_inch: Option<f64>,   // None = best fit
    pub group: &'a str,
    pub values: &'a Values,
    pub hidden: &'a [String],         // cell extras switched off for every frame
}
pub fn generate_sections(g: &SectionGen) -> Vec<SheetDef>;
pub fn best_section_scale(sections: &[SectionBox], paper: &Paper, turned: bool) -> f64;
```

- **Cell size** (changed 2026-12-03, Nathan: "size each cell to its own section but they need to
  have the same scale"): each cell is its own section's reach at the shared scale, plus padding and
  the label line (at least 0.6 in wide). The frame is centred on the middle of that section's reach.
  Cells go left to right in rows, a row as tall as its tallest cell, labels on one line at the row's
  bottom; a row that does not fit starts the next sheet. Best fit: every cell fits the sheet and the
  three widest fit side by side.
- **Grid**: as many columns and rows as fit inside the margin box above the footer band; cells
  are filled row by row in survey order; overflow starts a new sheet (`B1`, `B2`... like map tiles,
  ids from `generated_id(group, tile)`).
- **Best fit**: the most detailed scale from `scales()` (units' kind first, as `orderedScales` does)
  at which the largest section's cell still allows at least 3 columns on the paper. If even the
  smallest scale gives fewer than 3, take the scale that gives the most columns.
- **Furniture**: title block on the first sheet; a scale bar on every sheet; **no north arrow**
  (sections are drawn looking along the passage, up is up; in a shaft, north is up the page as the
  Cross Section panel already does, and the sheet's caption says "up is north" for those cells).
- `Auto { group, tile, edited }` is set as for map grids, so `merge` keeps sheets a person has
  changed by hand when the grid is regenerated.

Parameters are stored with the existing `sheetgen:` blob, with `kind: "sections"` and the picked
station ids (ids, never labels), so Regenerate redoes the same grid.

### Rendering

`sheetset::render` already places frames and furniture. For a frame with `shows = section:<id>`
the web side draws, through the frame's transform:

- the station's section sketches (`cave-scene::section_at(...).sketches`), styled by palette type
  exactly as in the Cross Section panel;
- `mark`: a small cross at `[0, 0]`;
- `lrud`: the measured ring points (`measured`) as small open circles;
- `label`: the station label centred under the cell;
- `border`: a thin box round the cell.

New in `cave-wasm/src/sheets.rs`: `sheet_section_boxes(ids_json)` (extents for the generator, from
the sketches' bounds, falling back to LRUD when a station has no sketch) and
`sheet_generate_sections(params)` (thin wrapper, records the edit with scope `sheets`).
`apps/web/src/lib/sheet-draw.ts` gains the section-frame branch; PNG/PDF export goes through the
same drawing, so nothing extra is needed there.

### UI

- **Sheets ribbon tab**: a **New section grid** button next to the existing grid/sheet buttons.
- **Contextual tab "Section grid"** (while a section-grid sheet is the active sheet), options in
  `commands.ts` `optionsFor`, fixed ribbon height respected (two short rows per group at most):
  - Sections: All sketched / By trip (trip dropdown) / Pick (N).
  - Scale: "Best fit: <scale>" plus the scale list (`orderedScales`), with a muted "same scale every
    cell" note.
  - Paper: paper dropdown; muted "C × R cells · S sheets".
  - Cell: checkboxes Label, Station mark, LRUD ticks, Border.
  - Grid: Regenerate, Done (Escape too).
- **Pick mode**: the Sheet panel shows a narrow station checklist (survey order) on its left; a plain
  click on a station in the Map ticks or unticks it while Pick is on. The checklist is stored in the
  `sheetgen:` params, so it is part of the cave and undoable.
- **Undo**: every change is recorded with scope `sheets` (the engine already does this). The Sheet
  panel has no `PanelUndo` yet: this step adds `sheets` to `Scope`, a `PanelUndo` to the panel's bar
  and Ctrl/Cmd+Z handling in its keydown.
- **Units**: all lengths shown go through `formatLength`; no length is typed here (scales are picks).
- **Property registry**: frames and sheets are not cave objects in `property-defs.ts` today (map
  viewframes are edited in `ViewframeTab`); section frames follow the same path. If viewframes move
  onto the registry later, `shows` and the cell-extra toggles move with them.

## Testing

Rust:

- `cave-fixture`: walls pass through L/R/U/D within 1 mm; output identical for the same seed;
  stations processed in shuffled order give the same feature set (convergence); an `*Open` side
  gives an open wall; canyon/low/wet stations get the expected feature types; Pitfall gets a sketch
  at every station with three or more LRUD directions; Plumbline Pit and Stairstep run without
  panics and invent no bearing (the frame comes from `section_frame`).
- `cave-sheet`: every generated frame shares one `feet_per_inch`; cells never overlap and stay
  inside the margin box; overflow makes a second sheet; best fit picks the documented scale for a
  hand-made set of boxes; a sheet JSON without `shows` still parses as a map frame; regenerate keeps
  an `edited` sheet.
- `cave-wasm`: `open_demo` with `sampleSections` adds sketches, without it adds none.

Web: `npx svelte-check`; a browser pass on Pitfall: New section grid, All sketched, change scale,
Pick two stations from the map, toggle each cell extra, undo/redo in the Sheet panel, export PDF.

Before each commit: `cargo fmt -p <crate>` for touched crates, `cargo clippy --all-targets -- -D warnings`,
`cargo test`, the wasm32 build line, `python3 tools/make_code_index.py` (and `--check`).

## Not in this step

- Dragging a single cell to a new place on the sheet (frames can be edited through `ViewframeTab`
  like any frame; a drag tool comes later).
- Sections on the map sheet itself (insets next to the plan), and leader lines from plan to section.
- Generated sketches for caves other than the demo Pitfall.
