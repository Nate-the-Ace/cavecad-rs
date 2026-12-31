# The desktop in the in-cave look

Nathan, 2026-12-31: "i really like the apps visual language, let's start a branch of the web/desktop app to match it."
Mockup: `docs/prototypes/desktop-visual-language-mockup.html`. Rules and measurements: `docs/prototypes/desktop-look/LOOK.md`.

Only the look changes. No function, wording, order of controls or stored data changes, except the two device settings below and the
Cave Shelf (step 5).

## Decided (Nathan, 2026-12-31)

1. Compact is the default size; Roomy is a user setting.
2. A button, cell, tile or chip that is on is solid blue. (A picked row in a list keeps the blue tint and outline: our reading, shown
   in the mockup, so that a long list never turns into a block of blue.)
3. The ribbon's Show switches are lit cells without tick boxes. They stay real check boxes underneath, for the keyboard and screen readers.
4. Ribbon group names stay, with no line between them and their buttons.
5. A setting hides the button words. "When hidden, the buttons shrink to fit the icons, do not grow the icons." A control without an icon
   keeps its word; every icon-only button has its name as `title` and `aria-label`.
6. The Cave Shelf fills the screen on an iPad held upright.
7. Square corners on every control and window; round only for the avatar, the X1 button, colour swatches and status dots. Tabs take the
   colour of what they open, with no line between.

## Settings (Settings > Display, on this device)

| Setting | Values | Default |
|---|---|---|
| Size | Compact, Roomy | Compact |
| Button text | on, off | on |

Both sit beside the existing "Button text in the cave", which stays its own setting. They set classes on the docked shell and nothing else.

## Tokens

Set on `.shell.docked`, and on the windows and menus opened from it, never on `:root`: `app.css` and `--radius` are shared with the phone
and the in-cave screen, which must not change. `--on-accent` is used in 28 places and defined nowhere; `theme.ts` defines it.

| Token | Compact | Roomy |
|---|---|---|
| `--row` | 26 px | 32 px |
| `--fs`, `--fs-num` | 13, 14 px | 14, 16 px |
| `--tabs-h` | 38 px | 42 px |
| `--ribbon-body` | 53 px | 65 px |
| `--ribbon-name` | 19 px | 20 px |
| `--ribbon-h` | 72 px | 85 px |
| dock tab row | 30 px | 36 px |
| `--radius` | 0 | 0 |

The ribbon stays one fixed height for every tab, at either size and with words on or off.

## Order of work

Each step is one commit that leaves the app whole.

1. **Tokens and settings**: the table above, `--on-accent`, the two settings.
2. **Ribbon**: tab strip, groups, tools, lit cells, names, words off. All tabs, contextual ones included.
3. **Dock**: panel tabs, panel bars, the panel action buttons, the footer, the banners.
4. **Shared pieces**: menus, windows and dialogs, `LengthField`, segmented choices, snap tiles, the user window and Settings.
5. **Cave Shelf**: laid out as CaveStudio's shelf (`docs/prototypes/cave-shelf-mockup.html`), facts as cells (one component shared with
   `CaveFacts.svelte`). Layout and flow change here, at Nathan's request. The pictures need each
   trip's lines in the cave's summary (`crates/cave-shelf`), derived and never stored in the cave file.
6. **Panels**, one at a time: Notebook, Layers, Profile, Cross Section, Stations, Symbols, Sheet, then the rest of `PANELS`.
   Not Scans or Trim & Place: branch `feat/trim-place-engine` redraws them as one panel in this look
   (`docs/prototypes/one-scans-panel-mockup.html` there, under review). That branch also checks every caller of `showPanel`
   (`npm run test:panelsstayput`): add none here.

The mockup's stylesheet (`docs/prototypes/tools/desktop-look/restyle.css`) is a sketch laid over the app with `!important`. It is a
reference for sizes, not code to paste in: the rules go into each component's own styles, replacing what is there.

## Cave Shelf (step 5)

Nathan's picks on the mockup, 2026-12-31:

- A cave's page shows its trips, as tiles or as today's table; no sheets. Pictures the first time, then the last choice (device setting).
- The shelf comes up on All caves. "Open this window at startup" stays as it is.
- The order list reads Last saved, Name, Length (the shelf knows when a cave was saved, not when it was opened).
- **Groups of caves**: a person names them. New group is in the top bar on All caves; a group's name is changed in place (pencil, Enter or
  clicking away keeps it, Escape does not); a cave moves by dragging its tile or row, or by the Group list in the bottom bar; an empty
  group can be removed; New cave in a group puts the cave there; caves in none come last, under No group. With no groups there are no
  headings. Samples are never in a group.
- Groups are the person's own (Nathan, 2026-12-31: "Mine only"): `cavecad.cavegroups`, following the account like `cavecad.styles`. The
  cave file is not touched, and someone a cave is shared with keeps their own groups.

Everything the shelf does today stays: search, the caves of other devices and shared caves (mixed in, with a sign), Trash, Repair and its
notes, backups, an earlier version, bring-in, removal, the right-click menus, picking several trips for their settings.

## Limits

- `PadCave.svelte`, `PhoneSurveyCard.svelte` and the `Phone*.svelte` files are not edited; nor is `crates/cave-scans`.
- `CaveShelf.svelte` is also embedded in the phone's Caves tab and in Get ready, and `UserMenu.svelte` in the in-cave screen. The new
  look applies to them only in the docked shell; the embedded forms are compared before and after.
- `CaveShelf` keeps `inHere()` and `keeper()` from `lib/where.ts` for its words.

## Checks

- `npx svelte-check`, `npm run test:units`, `test:aliases`, `test:join`, `test:grips`, `test:ask` in `apps/web`, and the by-hand list in
  `CLAUDE.md` (cargo, clippy, wasm32, index).
- Pictures of every panel and ribbon tab at both sizes, both themes and words on and off, with Pitfall Cave, Plumbline Pit and Stairstep.
- The ribbon's height measured on every tab: one number per size.
- Phone and in-cave screens photographed before step 1 and after the last step: no difference.
- Keyboard: focus is visible on square controls and lit cells.
