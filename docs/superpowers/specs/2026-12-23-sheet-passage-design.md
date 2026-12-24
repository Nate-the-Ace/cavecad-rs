# Sheet tools 1: passage fill and overlaps

Date: 2026-12-23. Branch `feat/sheet-tools`. Builds on Map Style
(`docs/superpowers/specs/2026-12-22-map-style-design.md`): sheets only, desktop only, set from the Sheets tab, saved with
the cave as part of its style; the working views never change. Mockup: `docs/prototypes/sheet-passage-mockup.html`.

## Decisions

Nathan's (2026-12-23):
1. **Fill per style:** None, Flat tint, Depth wash, Height colours; presets pick defaults.
2. **Overlaps, each its own switch:** Gap (lower walls break where the upper passage crosses), Dashed (lower walls
   dashed and lighter under the upper passage), Shadow (soft shadow under the upper passage over the lower one), Covers
   (the upper fill hides the lower fill and lines).
3. **Extras:** darker near walls; paper texture.
4. **Key:** a Key checkbox in the Show group (with Title block, Scale bar, North), on by default when a wash is picked.
5. **Shadow:** light direction and softness are settings.
6. **Upper passage:** from the survey only (higher floor where they cross); no manual override.
7. **Textures:** Paper grain, Watercolour, Parchment, Linen, Grid paper, Rock speckle (rock speckle only outside the
   passage).

Claude's calls (for review, Nathan was away):
- C1. Defaults: fill None in Classic ink and Print B&W (Gap + Dashed on); Field sketch: Flat tint `#e7dcc3` at 60%,
  walls 0.3, Paper grain, Gap; Blueprint: Flat tint `#1d4f80` at 70%, Covers + Shadow (light top left, softness 5).
  A cave with no style: fill None, overlaps Gap + Dashed (closest to how a sheet looks today).
- C2. Depth wash: grey ramp pale (high) to dark (deep) over the cave's floor range, so it prints in B&W. Height
  colours: blue (low) to warm (high), the same hues as the working views' elevation colours. In B&W printing every fill
  becomes a grey of the same lightness.
- C3. Darker near walls is one value 0 to 1 (strength of an inner shade along the passage edge, width a third of the
  passage at that point).
- C4. Textures are drawn procedurally from a seed (no image files), so the same cave prints the same texture every time
  and nothing is added to the package.
- C5. The key is a furniture piece (kind `key`) packed with title, scale bar and north arrow and drawn over the map on a
  paper backing like them; it shows the range in the units setting (metres/feet).
- C6. Light direction is one of eight compass points (default top left); softness 1 to 12 (default 5).
- C7. Overlaps are judged on the plan as seen from above, reusing `cave_scene` under-passage logic with the camera
  looking straight down; a wall piece is "under" when another passage's tube covers it in plan and is at least 2 m
  higher (the working views' rule).

## Data (op log, as Map Style)

Settings (one per value, merge-safe, read with clamp/fallback like `cave_draw::map_style`):

| Key | Value |
|---|---|
| `style.fill.mode` | `none`, `flat`, `depth`, `height` |
| `style.fill.color` | `#rrggbb` (flat tint) |
| `style.fill.opacity` | 0 to 1 |
| `style.fill.edge` | 0 to 1 (darker near walls) |
| `style.texture` | `none`, `grain`, `wash`, `parchment`, `linen`, `grid`, `rock` |
| `style.overlap.gap` / `.dashed` / `.shadow` / `.covers` | `1` / `0` |
| `style.overlap.light` | 0, 45, ... 315 (degrees, where the light comes from; 315 = top left) |
| `style.overlap.soft` | 1 to 12 |

Presets carry defaults for these (C1); `apply_preset`/`apply_own_preset` handle them like the kind parts. Sheet piece
kind `key` joins `title`, `bar`, `north` in `SheetDef.pieces` (stored sheets) and the quick sheet's wants; the furniture
packer sizes it.

## Engine

- `cave_style`: `SheetLook { fill_mode, fill_color, fill_opacity, edge, texture, overlap: {gap, dashed, shadow,
  covers, light, soft} }` with defaults and preset values; resolved with the cave's settings on top.
- `cave_draw::map_style`: read/write the new settings (setters `set_sheet_look(part, value)`), clamped on read.
- `cave_scene`: `sheet_passage(doc, adjusted, filter)` → the passage floor in plan as triangles with their floor height
  (from the existing passage mesh, measured/footprint version), the floor range, and the survey walls split into pieces
  `over` / `under` (C7), plus, per under-piece, which upper passage covers it (for the gap and shadow clip).
  Each floor triangle is judged at its own leg's centreline height with the stations of that leg's wall run(s)
  exempt (the walls' own rule), and carries `tri_under` (beneath another passage) and `tri_covers` (over another
  passage's floor: the upper side of a crossing). A lone passage, however tall or steep, has neither.
- `cave-wasm`: doors `sheet_look()` / `set_sheet_look(part, value)` (one undo step in Settings) and
  `sheet_passage(adjusted, filter)`.

## Web (sheets only)

- `lib/sheet-draw.ts` draws, in order: paper, texture over the whole paper inside the margins (again over each
  frame's paper backing and each furniture backing, lined up with the sheet's, rock never on furniture; rock speckle
  masked to outside the passage in plan frames; parchment's and wash's blotches and parchment's darker edges are one
  seeded value-noise layer the size of the margin box, so they never repeat, under a small repeating fine-grain
  tile), lower-level fill (every triangle
  not `tri_covers`), lower walls (dashed/lighter under the upper passage when Dashed; broken by a paper band along the
  upper walls when Gap), shadow (cast from the `tri_covers` floor, offset by the light direction, blurred by softness,
  landing only on the lower floor outside the upper floor), Covers (paper under the `tri_covers` floor), upper fill,
  walls and everything else as today, masks, stamps, furniture (with the key). Darker-near-walls shades the lower
  layer along every wall and the upper layer only along the open (over) walls.
- Sheets tab: two groups in `MapStyleGroup.svelte` (parts `passage` and `overlaps`) laid out as the mockup, inside
  `--ribbon-body`; the Key checkbox in the Show group (`SheetGroup.svelte`).
- Working views untouched (`git diff` on cave-view.ts, ProfilePanel, SectionPanel, SketchPane stays empty).

## Testing

- Rust: settings round trip, clamp on read, presets, convergence of two people's edits; `sheet_passage` on Pitfall Cave
  and Plumbline Pit (a vertical cave: pitches have no plan width — no fill, no crash) and a synthetic crossing with a
  known upper passage; furniture packing with the key.
- Web: pure helpers (colour ramps, B&W grey, texture seeding, light offset) with checks; fuzz the settings readers.
- By hand: Pitfall Cave sheet with each fill mode, each overlap switch and each texture, Colour and B&W, and a PDF.
