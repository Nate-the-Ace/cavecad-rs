# Map Style: By Kind looks, per-item overrides, paper and presets

Date: 2026-12-22. Decisions by Nathan in conversation; mockup `docs/prototypes/map-style-mockup.html`.

## Why

Every kind of thing on the map (wall, ledge, pit, centreline, symbol, label, ...) takes its colour, weight,
linetype and opacity from `cave_style::PALETTE`, a const table. Nobody can change it, and one line cannot
be thicker or a different colour than its kind. The map looks fixed. `docs/DESIGN.md` (Type palette,
2026-10-12) already promised a user-editable palette.

## Decisions

1. **The style lives with the cave.** Saved in the `.cavecad` as settings, undoable, merged in co-editing.
   Sheets (the Sheet panel, printing, PDF) read the resolved style.
2. **By Kind, like AutoCAD's ByLayer.** Each kind sets the default look. A line, area, symbol or text set
   to its own colour, thickness or transparency keeps that value until set back to By Kind.
3. **Real colours.** Colour is an RGB value, no longer a theme role. Sheets are drawn on the cave's paper
   colour (in Colour printing) whatever the app theme.
4. **A cave with no style is white paper, Classic ink.** Classic ink's colours are today's paper-theme colours (`PAPER_THEME` in `apps/web/src/lib/ink.ts`),
   so a printed sheet of an unstyled cave looks as it does today.
5. **Thickness is paper millimetres.** A kind's weight is mm on the printed sheet. A single item's own thickness is an **absolute** mm value.
6. **Presets:** Classic ink, Field sketch, Blueprint, Print B&W. A person can save the cave's style as their
   own preset; own presets follow the account.
7. **All kinds in v1:** lines, areas, point symbols, labels and notes.
8. **Map Style is for sheets only; it lives in the Sheets tab and the Sheet panel** (Nathan, 2026-12-23,
   superseding the first design). The working views (3D Map, Profile, Cross Section, sketchpad) draw exactly as
   they always did, in the app theme, and never show the cave's style or per-item looks. The Sheets ribbon tab
   gets two groups (fixed ribbon height, two rows each): **Style** (preset with "(changed)", Save as preset, paper
   colour, the Colour / B&W printing switch moved here from Paper and scale) and **Kind** (a kind dropdown grouped
   like the Draw tab, then Survey, Symbols by family, Words; its colour, thickness mm, transparency, pattern, and
   for symbols and words mask and mask size; reset to the preset). The sheet in the Sheet panel is the live preview.
   **Per item:** plain click on the sheet picks a line, symbol or word, Ctrl/Cmd-click adds, frames keep
   Shift-click; a contextual tab "Picked on sheet" shows the registry's Look group (Colour, Thickness,
   Transparency, Mask, Mask size, each By Kind). No Alt-click. Desktop only: phones do not make sheets (Nathan,
   2026-12-23). Mockup: `docs/prototypes/map-style-mockup.html`.
9. **Background mask for symbols and words** (Nathan, 2026-12-22): a paper-coloured padded box behind a symbol,
   label, text or callout that hides the lines beneath. By Kind default (`style.<kind>.mask`), and per item On, Off
   or By Kind (`FeatureMask`). On a sheet, a leader's existing paper backing (style flag `f`) reads as mask on and a
   note's old style colour as its own colour, until `FeatureMask` / `FeatureColor` are set; setting them never
   rewrites the style text, so the working views keep the note colour and paper backing they always had (and their
   Text format Colour and Leader Paper backing settings).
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

- **`lib/ink.ts`**: `looks(paper, onWhite)` has two paths. Sheets (`onWhite`) get the resolved Map Style
  (colour, mm, opacity, mask, mask scale) with the item's own look on top, weight at true paper size. Screen
  views get the built-in look in the app theme (`base` weight/opacity/pattern from the palette, ink role colour)
  and ignore the cave style and item looks.
- **Sheets**: a colour sheet fills with the cave's paper and draws its furniture in paper ink; B&W stays white
  with black ink. Masks are painted on sheets only.
- **Sheets tab** (`components/Ribbon.svelte`, `components/SheetGroup.svelte`): Style and Kind groups as decision 8.
- **Sheet panel** (`panels/SheetPanel.svelte`): picking lines, symbols and words on the sheet; the contextual
  tab draws the Look group from the registry for subjects picked on the sheet only.
- **Property registry** (`lib/style-props.ts`, `lib/property-defs.ts`): Colour, Thickness, Transparency, Mask,
  Mask size, group Look, each By Kind; they apply to things picked on the sheet.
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
