# Map Style: By Kind looks, per-item overrides, paper and presets

Date: 2026-12-22. Decisions by Nathan in conversation; mockup `docs/prototypes/map-style-mockup.html`.

## Why

Every kind of thing on the map (wall, ledge, pit, centreline, symbol, label, ...) takes its colour, weight,
linetype and opacity from `cave_style::PALETTE`, a const table. Nobody can change it, and one line cannot
be thicker or a different colour than its kind. The map looks fixed. `docs/DESIGN.md` (Type palette,
2026-10-12) already promised a user-editable palette.

## Decisions

1. **The style lives with the cave.** Saved in the `.cavecad` as settings, undoable, merged in co-editing.
   The map views and sheets all read the same resolved style.
2. **By Kind, like AutoCAD's ByLayer.** Each kind sets the default look. A line, area, symbol or text set
   to its own colour, thickness or transparency keeps that value until set back to By Kind.
3. **Real colours.** Colour is an RGB value, no longer a theme role. The map is drawn on the cave's paper
   colour, whatever the app theme; the dark or light theme only changes the chrome around it.
4. **A cave with no style is white paper, Classic ink**, drawn as the printed page so the map previews the
   print. Classic ink's colours are today's paper-theme colours (`PAPER_THEME` in `apps/web/src/lib/ink.ts`),
   so a printed sheet of an unstyled cave looks as it does today.
5. **Thickness is paper millimetres.** A kind's weight is mm on paper at the drawing's scale; on screen it
   follows zoom, as linetype patterns already do. A single item's own thickness is an **absolute** mm value.
6. **Presets:** Classic ink, Field sketch, Blueprint, Print B&W. A person can save the cave's style as their
   own preset; own presets follow the account.
7. **All kinds in v1:** lines, areas, point symbols, labels and notes.
8. **Map Style opens from the Sheets tab.**
9. **Background mask for symbols and words** (Nathan, 2026-12-22): a paper-coloured padded box behind a symbol,
   label, text or callout that hides the lines beneath. By Kind default (`style.<kind>.mask`), and per item On, Off
   or By Kind (`FeatureMask`). A leader's existing paper backing (style flag `f`) reads as mask on and becomes the
   same setting.
10. **Mask size is a scale** (Nathan, 2026-12-22): 1.0 is exactly the thing's own border, 1.1 is ten percent larger,
   scaled about its centre. By Kind default 1.1 (`style.<kind>.maskscale`), per item `FeatureMaskScale`, range 1.0 to 3.0.

Out of scope (next steps on the same base): floor tint inside the passage, tapered walls, cut-outs where
passages overlap, sliders for hand-ink.

## Data

### Storage: the op log

Everything here is stored in the cave's SQLite op log (format 2, spec
`docs/superpowers/specs/2026-12-01-oplog-format-v2-design.md`; `cave-oplog`, `cave-sqlite`). Every style
change is a `set` op with a content hash, actor and logical clock, inside a transaction that is one undo
step in one panel's history:

- a kind, paper or preset change: one transaction in the `settings` history;
- applying a preset: one transaction holding every `style.*` op it sets or clears;
- a per-item colour, thickness or transparency: one transaction in the history of the panel it was made in
  (Map, Profile, Cross Section, ...), applied to every picked item at once.

Nothing is stored that can be computed: the resolved palette is derived from these ops each time. No new
table, entity kind or format version is needed, so there is no museum folder; new field names join the
permanent list. A version that does not know a `style.*` key or a new field carries it, never drops it.
Repair, the shelf's earlier copies and the change journal cover style ops like any other op.

### Kind defaults: cave settings

One setting per value, the way the rock halo is stored (`cave_draw::halo`):

| Setting key | Value |
|---|---|
| `style.paper` | `#rrggbb` |
| `style.<kind>.color` | `#rrggbb` |
| `style.<kind>.weight` | mm, 0.05 to 3 |
| `style.<kind>.opacity` | 0 to 1 |
| `style.<kind>.mask` | `1` or `0` |
| `style.<kind>.maskscale` | 1.0 to 3.0 |
| `style.<kind>.linetype` | a `Linetype` name or a caver's own pattern (`pat:Name`) |
| `style.preset` | name of the built-in preset the style starts from (Classic ink when unset); the other settings are changes on top of it |

A missing setting reads as the built-in default; an unreadable one reads as the default; one out of range
is held to its range (same rules as `halo`). One value per setting means two people changing a kind's
colour and its weight at once both keep their change.

### Per-item overrides: new fields

| Field | Value |
|---|---|
| `FeatureColor` | Text `#rrggbb`, empty = By Kind |
| `FeatureWeight` | Number, paper mm, empty = By Kind |
| `FeatureOpacity` | Number 0 to 1, empty = By Kind |
| `FeatureMask` | Text `1` on, `0` off, empty = By Kind |
| `FeatureMaskScale` | Number 1.0 to 3.0 (1.0 the border), empty = By Kind |

Lines, areas, point symbols, labels and notes on the map are all drawn features (`Kind::Feature`; the
`Symbol*` and `Text*` entity fields are not used by the map), so these fields cover every kind.

**Symbols by family.** There are hundreds of point symbols, so the style sheet styles them by their family
(`cave_symbols` category: Survey, Floor, Water, Formations, Geology, Biology, Archaeology, Rigging, Hazards,
Annotation), the same grouping that colours them today (`cave_style::symbol_ink`). Settings key
`style.symfam-<Family>.*`. A single symbol can still be set apart with the per-item fields.

New fields are new `set` ops; the file format does not change (CLAUDE.md, "a new kind of authored object
... the file needs no change"). Field names are added to the permanent list in `crates/cave-doc/tests`.
A per-line linetype already exists in `FeatureStyle` and stays there.

**Notes' existing colour.** A note's style string already carries a `color` (`line-style-text.ts`). It is
read as the note's own colour when `FeatureColor` is empty, so old caves keep their note colours. Setting a
colour through the new property writes `FeatureColor` and clears the style string's colour in the same edit.

`copy_stroke_fields` copies the new fields too.

## Rust

- **`cave-style`** (stays pure, no doc access): `Rgb`, `KindLook { color, weight_mm, opacity, linetype, mask,
  mask_scale }`, `default_look` / `symbol_look` (built-in looks), `PRESETS` (each a paper, ink-role colour remaps
  and a weight factor; `Preset::look` turns a built-in look into the preset's), and `Overrides` (the cave's preset
  name, paper and a map of kind to `PartLook`; `Overrides::apply` lays a kind's changes over the preset's look).
  A kind resolves as `overrides.apply(key, preset.look(default_look(style), ink))`. `Style.weight` becomes the default `weight_mm`; `Style.ink` and `Style.layer` are left as they are.
- **`cave-draw`**: `map_style(doc) -> Overrides` (reads the settings, like `halo`), `set_kind_look(kind,
  part, value)`, `clear_kind_look(kind)` (back to the preset's look), `set_paper`, `apply_preset(name)` (one transaction: sets `style.preset`, removes every other `style.*` setting), `apply_own_preset`, and setters for the per-item fields that
  return nothing when unchanged.
- **`cave-wasm`**: `palette()` returns the resolved style of the open cave; doors for the setters above,
  recorded with `record_edit("settings", ...)` for kind/paper/preset changes and the object's own panel
  scope for per-item changes.

## Web

- **`lib/ink.ts`**: `looks()` reads the resolved palette (paper, colour, weight in mm, opacity, linetype),
  then the item's own values on top. Weight converts mm to pixels with the same paper-px factor the dash
  patterns already use. The Map, Profile, Cross Section and sheets all draw through it already.
- **Paper**: the map views' background is the cave's paper colour (three.js clear colour on the Map, canvas
  fill on the flat panes). The halo's tint takes the paper colour into account.
- **Map Style panel** (`PANELS` in `workspace.svelte.ts`), opened from a Map Style button on the Sheets tab:
  preset list with Save as preset, paper swatch, kinds in their Draw-tab groups (plus Symbols and Words),
  each row a live sample, colour, thickness (mm, through a small mm field, not `LengthField`, since this is
  paper not ground) and a reset button when it differs from the preset. Selecting a row shows transparency
  and pattern below. Lucide icons; no helper text.
- **Phone**: the same panel as a sheet from the screen menu.
- **Property registry** (`lib/property-defs.ts`): Colour, Thickness and Transparency for lines, areas,
  symbols and texts, group Look, each with a By Kind choice. Bulk edits, VARIOUS and the phone's
  `CommonProps` come for free. The CLAUDE.md note "Line and area colour is not a setting until the renderer
  draws it" is satisfied by this change and is updated.
- **Own presets**: stored under `cavecad.styles`, following the account like `cavecad.aliases`; a preset
  with values a version does not know is carried, not dropped.

## Testing

- `cave-style`: resolve with no overrides equals today's palette (weights converted), partial overrides,
  ranges held, every preset resolves every kind.
- `cave-draw`: settings round trip; unreadable values read as default; `apply_preset` is one transaction;
  **convergence**: concurrent style edits from two actors applied in either order resolve the same.
- `cave-doc`: new field names in the permanent list.
- Web: `tests/properties.check.ts` cases for the three properties (By Kind, a value, VARIOUS, note colour
  fallback); `npx svelte-check`.
- By hand: Pitfall Cave and Plumbline Pit, each preset, a sheet printed to PDF matching the screen.
