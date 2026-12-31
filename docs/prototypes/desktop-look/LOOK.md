# The in-cave look, written down for the desktop

Goes with `../desktop-visual-language-mockup.html` (2026-12-31). Nothing in the app has changed yet.

## Decided

Nathan, 2026-12-31, in chat (the first) and on the mockup page (the rest):

- **Compact is the default; Roomy is a user setting.**
- **On is solid blue** everywhere on the desktop, not the in-cave tint and outline.
- **The ribbon's Show switches are lit cells**, without tick boxes.
- **Group names stay**, with no line above them.
- **A setting hides the button words**: "when hidden, the buttons shrink to fit the icons, do not grow the icons."
  A control with no icon keeps its word.
- **The Cave Shelf fills the screen on an iPad held upright**, and by the CaveStudio layout below, everywhere but the phone.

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
4. Every button, cell, tile or chip that is on is solid blue. A picked row in a list keeps the tint and a 2 px inset outline, so a long
   list never turns into a block of blue.
5. The one main action of a bar or window (Open, Add shot) is solid blue too.
6. Amber needs attention or looks back; red is Danger, deleting and errors.
7. Square corners on every control and window; only avatar, X1 button, swatches and status dots are round (Nathan, 2026-12-31).
   Tabs join what they open: the open tab has the canvas's or panel's own colour, no line under it, and an accent edge on top.
8. Theme colours stay the ones people choose.

## Cave Shelf

Nathan, 2026-12-31: "i quite liked the shelf interface we made for CaveStudio, can you look at it and redesign the layout and flow to
match but keep our CaveCAD style". Mockup: `../cave-shelf-mockup.html` (built by `../tools/cave-shelf/`); source looked at:
`cavestudio/app/ui/shelf.js`. Reviewed and built, 2026-12-31.

- From CaveStudio: the whole window; caves as tabs down the left with a drawing of each; tiles on the page; click picks, double-click
  opens; one bar at the bottom that acts on what is picked; New as the last tile; search, sort, pictures or list along the top.
- A tile is a trip where CaveStudio has a sheet. A cave deeper than it is wide is drawn from the side.
- Kept from CaveCAD: the facts, the open ends, samples, Repair, favourites, the cave's menu, the words from `lib/where.ts`.
- His picks on the page: a cave's page shows its trips only, no sheets; pictures the first time, then the last choice; the shelf comes up
  on All caves; groups of caves that a person names (New group, rename, drag or pick to move, an empty group can be removed).
- The phone's Caves tab (`PhoneShell`) and Get ready (`PhoneGetReady`) embed the same component: neither changes.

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
- White on the default accent has a contrast of 3.4: words on it are 600 weight. `--on-accent` is never defined; define it in `theme.ts`.
- The ribbon's height changes, but stays one fixed height for every tab.
- Not in the pictures, so still to be drawn when building: Cross Section, Sheet, Scans, Stations, Symbols, Patterns, the running
  tool's tab, a picked object's tab, Alias editor, Repair, New cave.

## Making the pictures again

With the dev server running: `node docs/prototypes/tools/desktop-look/capture.mjs http://localhost:5173/ compact` (or `roomy`, `today`),
then `node --experimental-strip-types docs/prototypes/tools/desktop-look/build_page.mjs`. The candidate look is `restyle.css` beside them.
