# The in-cave look, written down for the desktop

Draft for review with `../desktop-visual-language-mockup.html` (2026-12-31). Nothing here is approved yet, and nothing in the app has changed.

## Decided

- **Compact is the default; Roomy is a user setting** (Nathan, 2026-12-31).

## What the in-cave screen does

Read from `PadCave.svelte`, `PhoneSurveyCard.svelte` (`strip`), `PadShelf.svelte`, `CaveSwitch.svelte`, `LinkButton.svelte` and
decision 15 of `docs/superpowers/specs/2026-12-31-ipad-cave-switch-design.md`.

| | In the cave |
|---|---|
| Header, strip, tool | 45 px, 48 px, 68 by 52 px |
| Readings, wall numbers | 24 px bold, 20 px semibold, tabular digits |
| Words | 13 to 20 px; symbol tile names 12 px |
| Between controls | `1px solid var(--line)`, no gap |
| Corners | square, except the avatar and the X1 button |
| View tabs | full height of the header, open tab in the canvas's colour with no line under it |
| Picked | `--accent` on `--accent-bg`, `inset 0 0 0 2px var(--accent)` |
| Primary | solid `--accent` with `--on-accent` (Done, Next) |
| Looking back, waiting | `--warn` |
| Danger | `--danger` |
| Not available | 35 to 45% opacity |

It uses the same colour variables as the desktop, so the desktop needs no colour change: the difference is shape, spacing, size and how "on" is shown.

## What is different on the desktop today

- "On" has several looks: solid blue (Snap, snap tiles), grey-blue (Void), a thin outline (chips, Theme).
- Some buttons are the browser's own grey (Undo and Redo, Add shot, Add splay).
- Words go down to 10 px (snap tiles) and 10.5 px (Layers headings).
- Boxes sit inside boxes: rounded, spaced fields in every notebook cell, a floating bar over the profile.

## Proposed desktop rules

1. Controls meet edge to edge with a one-pixel line. No gaps, no boxes inside boxes. No line between a ribbon group's buttons and
   its name (Nathan, 2026-12-31: "too segmented that way").
2. Bars are as thin as their words allow; the room goes to the drawing.
3. No word under 13 px. Numbers are the largest and boldest thing in a panel, with tabular digits.
4. Everything that is on looks the same: tint and a 2 px inset outline.
5. Solid blue only for the one main action of a bar or window.
6. Amber needs attention or looks back; red is Danger, deleting and errors.
7. Square corners on every control and window; only avatar, X1 button, swatches and status dots are round (Nathan, 2026-12-31).
   Tabs join what they open: the open tab has the canvas's or panel's own colour, no line under it, and an accent edge on top.
8. Theme colours stay the ones people choose.

## Cave Shelf (Nathan, 2026-12-31: "needs work to adhere to the updated design paradigm")

- Search, cave rows, title bar buttons, open ends and trips all run edge to edge; the picked cave and open end are lit as everything else.
- The facts line becomes a row of cells, name above and large value below, as in `CaveFacts.svelte` (Get ready). Build one shared piece.
- On touch: bars 46 px, rows 40 px or more, words 15 px and up.
- Where a cave is kept is worded by `inHere()` and `keeper()` in `apps/web/src/lib/where.ts` ("on this iPad" in the app, "in this browser"
  on the web), and the "may clear saved caves" line is hidden in the app. Keep those helpers when restyling. The pictures show the web.
- It is also embedded in the phone's Caves tab (`PhoneShell`) and in Get ready (`PhoneGetReady`): check both, change neither's layout.

## Proposed tokens

| Token | Today | Compact | Roomy |
|---|---|---|---|
| `--row` (new: a control or list row) | 22 to 24 px, by hand | 26 px | 32 px |
| `--fs` (new) | 11 to 13 px, by hand | 13 px | 14 px |
| `--fs-num` (new) | 12 px | 14 px | 16 px |
| `--tabs-h` (new) | 42 px | 38 px | 42 px |
| `--ribbon-body` | 59 px | 53 px (two rows and a line) | 65 px |
| `--ribbon-name` | 20 px | 19 px | 20 px |
| `--ribbon-h` | 98 px | 72 px | 85 px |
| dock tab row | 35 px | 30 px | 36 px |
| `--radius` | 8 px | 0 | 0 |

Measured at 1440 by 900: tabs and ribbon 140 px today, 110 compact, 127 roomy; the Map is 700 px tall today, 735 compact, 710 roomy.

## Watch when building

- `--radius` and `app.css` are shared with the phone and the in-cave screen. The new tokens must be set on the docked shell only, and
  `PadCave`, `PhoneSurveyCard` and the `Phone*` files compared before and after. Menus and the user window are shared components too.
- Blue words on the blue tint have a contrast of 2.9 (dark) and 2.7 (light) in the default theme. The in-cave screen has the same.
- The ribbon's height changes, but stays one fixed height for every tab.
- Not in the pictures, so still to be drawn when building: Cross Section, Sheet, Scans, Stations, Symbols, Patterns, the running
  tool's tab, a picked object's tab, Alias editor, Repair, New cave.

## Making the pictures again

With the dev server running: `node docs/prototypes/tools/desktop-look/capture.mjs http://localhost:5173/ compact` (or `roomy`, `today`),
then `node --experimental-strip-types docs/prototypes/tools/desktop-look/build_page.mjs`. The candidate look is `restyle.css` beside them.
