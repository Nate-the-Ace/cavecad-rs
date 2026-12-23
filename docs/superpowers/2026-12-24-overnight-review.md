# Overnight review: sheet tools (2026-12-23/24)

Branch `feat/sheet-tools`, cut from `feat/map-style` (which still waits for your PR decision). All local commits; nothing
pushed, no PR, nothing merged. Everything is sheets-only and desktop-only: the Map, Profile, Cross Section and
sketchpad draw as before, except the new Passage name kind, which is drawn content and shows in the Map in the
ordinary text look.

## What was built

1. **Passage fill and overlaps** (your answers): Fill (None / Flat tint / Depth wash / Height colours), fill strength,
   darker near walls, paper texture (Paper grain, Watercolour, Parchment, Linen, Grid paper, Rock speckle); Overlaps
   switches Gap, Dashed, Shadow, Covers with light direction and softness; a Key piece (Show > Key, on automatically
   when you pick a wash). Sheets tab groups **Passage** and **Overlaps**.
2. **Page layout**: title block styles (Boxed, Banner, Minimal), north arrow styles (Arrow, Compass rose, Minimal),
   scale bar styles (Blocks, Line, Metres + feet); an automatic **Legend** (Show > Legend; built from what the sheet
   shows, at most 12 entries); **Add profile** and **Add inset** frames (Page group; stored sheets), with a Run property
   for profile frames.
3. **Words**: a **Passage name** drawing tool (Draw tab, Notes and leaders) — draw a curve along a passage, type the
   name, the letters spread along the curve, upright; Map only. Words kinds (Text, Passage name, Leader) get Font
   (Sans/Serif/Mono/Condensed), Italic, Case (As typed/UPPER/Small caps), Spacing and Size on sheets; a word picked on a
   sheet can override Font and Italic.
4. **Copy look, hand ink, tapered ends**: in the Picked on sheet tab, **Copy look** (then click other things) and
   **Use for kind**; an **Ink** group (Hand ink on sheets, Wobble, Swell, Taper — separate from View > Ink style, which
   now only affects the working views); **Taper** (mm) for open line kinds.

Each tool got an independent code review; every Critical/Important finding was fixed (see the `fix(...)` commits).

## Your decisions vs my calls

- Tool 1: your answers are decisions 1-7 in `docs/superpowers/specs/2026-12-23-sheet-passage-design.md`; my calls are
  C1-C7 there (preset defaults, colour ramps, edge darkening, textures procedural, key as a furniture piece, eight light
  directions, overlap rule).
- Tools 2-4 were designed while you slept: **every** decision is my call — L1-L9 in
  `2026-12-23-sheet-layout-design.md`, W1-W4 and K1-K4 in `2026-12-23-sheet-words-ink-design.md`.
- Mockups: `docs/prototypes/sheet-passage-mockup.html`, `sheet-layout-mockup.html`, `sheet-words-ink-mockup.html`.

## Worth your eye first

- **Default overlaps change unstyled sheets** (C1): with no style, Gap + Dashed are on, so where passages cross, the
  lower walls now break and dash. Before tonight every wall printed solid. Easy to flip the default if you prefer solid.
- **Hand ink on sheets** is now a Map Style setting; the View tab's Ink style no longer inks sheets (it used to).
- **Passage name in the Map** is the one intentional working-view addition (it is content, like Text).
- **Overlap shadow** can spill ~1.5 mm onto the upper passage's own floor just past a crossing.
- **Stored sheets' Title block / Scale bar / North** checkboxes still only drive the quick sheet (older gap; Key and
  Legend now work on stored sheets through one Rust door).
- **Size, pt** is true points for passage names; text and leaders scale from their existing size (default 9 pt = as
  before).

## Full check (commit 78a1a048)

`cargo test` whole workspace 1426 passed / 0 failed; fuzz tests on seeds 1 and 987654321 pass; clippy `-D warnings`
clean; wasm32 build line ok; code index current; `svelte-check` 0 errors (8 old warnings); web `npm test` all 106
scripts pass; server tests 186/186. Working views: since Map Style, only Passage-name lines in `cave-view.ts` and a
4-line tool gate in ProfilePanel and SectionPanel ("Passage names are drawn in the Map").

## Checked in the browser

Pitfall Cave quick sheet: Blueprint (blue paper, flat tint, compass rose, line bar, banner title), Field sketch (depth
wash, parchment, minimal title/north, legend, key with a depth ramp in feet); the Passage name tool (words box, name
along the curve). Textures after the tiling fix were checked as rendered PNGs, not in the app.

## Not checked by hand yet

Shadow/Covers at a real crossing (Pitfall has few), profile and inset frames on a stored sheet, Copy look / Use for
kind, the Ink sliders, taper, small caps on screen, PDF export of the new pieces.

## Still to do (queued)

- Whole-app fuzz suite (Playwright UI, engine fuzzers) — queued after the sheet tools, as you set.
- Your decisions on: the PR for `feat/map-style`, and when to merge `feat/sheet-tools` after review.

# Whole-app fuzz suite (branch `feat/fuzz-suite`, cut from `feat/sheet-tools`)

Spec: `docs/superpowers/specs/2026-12-24-fuzz-suite-design.md`. Run everything with `tools/fuzz.sh` (default seed + 4
random seeds, printed for replay) or `tools/fuzz.sh <seed>…`. Last run: **10 fuzz tests × 5 seeds, all pass.**

- **Survey imports** (`crates/cave-formats/tests/fuzz.rs`, ~4,900 cases): damaged real files, junk numbers, random
  survey text, damaged TopoDroid archives and drawings. Found and **fixed** (`39f28602`): a crash on Compass `.mak`
  files that start with a UTF-8 byte-order mark (some editors write one); byte-order marks now stripped for every
  format; infinite/NaN numbers (Compass, Survex, Therion, CSV, `.th2` scales, TopoDroid drawings) are now dropped with a
  `number-not-finite` / `tdr-not-finite` warning instead of vanishing silently. A scan of all 3,934 local test survey
  files showed no new warnings, so valid files import as before.
- **Edits from other devices** (`crates/cave-doc/tests/fuzz_ops.rs`, 2,800 cases): valid edits converge in any order;
  junk is refused or ignored. Found **5 edit-log bugs, NOT fixed** (they change core merge rules; your call). None
  happen in normal use — they need damaged or forged edits. Each has a failing test kept as `#[ignore = "bug: …"]`:
  1. An edit stamped at the clock's ceiling (`MAX_COUNTER`) bricks all further editing of that cave.
     *Suggested fix:* refuse incoming ops with a counter above `MAX_COUNTER - headroom` (e.g. 2^20 ticks).
  2. Just below the ceiling, a multi-action `edit` half-applies and returns an error.
     *Suggested fix:* check the clock has room for every action before applying any.
  3. Two ops disagreeing about an id's kind diverge by arrival order.
     *Suggested fix:* a deterministic tie-break (the earlier stamp's kind wins; the other op is ignored on every copy).
  4. Two different ops with one stamp diverge by arrival order.
     *Suggested fix:* break stamp ties by comparing the op content (or its hash) so every copy picks the same one.
  5. A zero-stamp Remove/Create leaves a blank entity the snapshot drops.
     *Suggested fix:* refuse ops at `Stamp::ZERO` (reserved for "never set").
- **Engine commands** (`crates/cave-wasm/src/fuzz_doors.rs`, ~20,000 calls per seed over 67 commands, Pitfall Cave,
  Plumbline Pit and no cave): junk ids/JSON/numbers/strings and cancelled input (groups never ended, undo mid-edit,
  editing deleted things, switching caves mid-group). **No bugs found.**
- **Interface fuzzer (Playwright): not built** — it needs `npm i -D @playwright/test` plus a browser download, so it
  waits for your go-ahead.
