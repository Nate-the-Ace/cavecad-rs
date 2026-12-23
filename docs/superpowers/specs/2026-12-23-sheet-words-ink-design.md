# Sheet tools 3 and 4: words, copy look, hand ink, tapered ends

Date: 2026-12-23. Branch `feat/sheet-tools`. Mockup: `docs/prototypes/sheet-words-ink-mockup.html`. Nathan picked
"Labels and fonts" and "Copy look + hand-ink" and was asleep for the detailed design: **every decision below is
Claude's call, for his review.** Map Style rules hold: style only affects sheets (desktop); working views unchanged.

## Tool 3: passage names and fonts

- W1. **Passage name** is a new Words kind `name` and a Draw-tab tool in the Annotation group: draw a curve along a
  passage, type the name. It is drawn content (a feature with `FeatureText` and its path, map view only), so it shows in
  the working views like Text does, drawn along its curve in the app's ordinary text look there; on sheets its look
  comes from Map Style. Letters follow the curve, stay upright (the text runs left to right whichever way the curve was
  drawn), are centred on the curve and spread by the Spacing setting; if the name is longer than the curve it overruns
  evenly at both ends rather than shrinking.
- W2. **Fonts** are the families every computer has: Sans, Serif, Mono, Condensed (CSS generic stacks); no font files
  are added (the app stays offline-safe and small). The PDF export uses the same canvas text, so it prints what the
  screen shows.
- W3. Per Words kind in Map Style (Kind group when a Words kind is picked): **Font**, **Italic**, **Case** (As typed,
  UPPER, Small caps), **Spacing** (0 to 1 em), and **Size** in points on paper. Settings `style.<kind>.font|italic|case|
  spacing|size`. Presets: Classic ink Sans; Blueprint Condensed UPPER spacing 0.15; Field sketch Serif italic.
- W4. A word picked on the sheet can override **Font** and **Italic** in its Look group (fields `FeatureFont` Text,
  `FeatureItalic` Text `1`/`0`/empty = By Kind; new field names go in the lock). The existing note font in the style
  string stays as the working views' font and is read as the sheet fallback.

## Tool 4: copy look, hand ink, tapered ends

- K1. **Copy look** (Picked on sheet tab): a toggle; while on, each click on a line, symbol or word on the sheet gives
  it the picked item's own look (colour, thickness, transparency, mask, mask size; By Kind parts copied as By Kind).
  Escape or the toggle ends it. Each paste is one undo step in `sheets`.
- K2. **Use for kind** (Picked on sheet tab): writes the picked item's own look parts into its kind's Map Style
  settings and clears the item back to By Kind — one transaction, undo in `settings` for the kind parts and `sheets` for
  the item? No: one edit recorded in `settings` (the kind change is the point); the item clear rides in the same
  transaction.
- K3. **Hand ink on sheets** is a Map Style setting `style.ink.on` with `style.ink.wobble|swell|taper` (0 to 1, scaling
  `lib/hand-ink.ts` INK strengths, 0.5 = today's look). An **Ink** group on the Sheets tab. Presets: Field sketch on,
  others off. The device's View > Ink style keeps controlling the working views only; on sheets the Map Style setting
  decides (today the device option also inks sheets — that coupling ends).
- K4. **Taper ends** per line kind (`style.<kind>.taper`, 0 to 10 mm on paper, default 0): open lines thin to a point
  over that length at both ends; closed outlines never taper. Applies with or without hand ink. Field sketch: walls 2 mm.

## Data and engine

- Settings as above through `cave_draw::map_style` (clamp on read; presets carry them; own presets carry them).
- Fields `FeatureFont`, `FeatureItalic` (lock lines).
- `cave_style`: kind look gains font, italic, case, spacing, size (Words) and taper (lines); `SheetLook` gains ink.
- `cave-wasm`: palette entries carry the new parts; doors for copy look (`copy_item_look(from, to_ids)` in `sheets`)
  and use for kind (`item_look_to_kind(id)` in `settings`).
- New kind `name` in `cave_style::PALETTE` and the Draw tab's Annotation group; drawing it on the map uses the existing
  map-line path with text (`with_text`).

## Testing

- Rust: settings round trip/clamp/presets/convergence; copy look and use-for-kind actions; lock lines; name kind in
  palette and draw tools.
- Web: text-on-path layout helper (pure: glyph positions along a polyline, upright rule, overrun) with checks; taper
  width profile; ink settings scaling; fuzz the readers.
- By hand: a passage name on Pitfall Cave in the working view and on a sheet; fonts/case/spacing; copy look; use for
  kind; hand ink sliders; taper ends; PDF.
