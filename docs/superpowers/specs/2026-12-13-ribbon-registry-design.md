# Ribbon on the registry (desktop): design

Date: 2026-12-13. Status: decided with Nathan (layout A and the four questions, 2026-12-13). Mockup:
`docs/prototypes/ribbon-registry-mockup.html` (real ribbon markup captured from the dev build on Pitfall Cave).

## Why

The desktop ribbon draws a picked station (`components/StationTab.svelte`), a picked leg or splay
(`ShotTab.svelte`) and selected drawn objects (`SelectionTools.svelte`) by hand. The property registry
(`lib/property-defs.ts`) already holds every one of their settings, and the phone draws only from it, but the
desktop does not. So a new setting does not reach the desktop, and one picked thing looks different from
several picked things (`PicksTab.svelte`). The standing rule (CLAUDE.md, 2026-11-25) says to move these
tabs onto the registry.

Found while making the mockup: the several-picked tab (`PicksTab`) cannot draw the `note`, `color` or
`press` controls, so with several things picked, Note, text colour and Flip side are missing.

## Decisions

1. **One layout for one or many (layout A).** A picked thing's contextual tab has three parts:
   - **What** group (first): what is picked. One station: label, elevation, legs, kind (today's info part).
     One leg or splay: from → to, trip, problem. One drawn object: its kind. Several: the counts
     ("2 stations · 1 shot") and the click hint.
   - **Registry groups**: `byGroup(sharedProps(subjects))`, in `GROUPS` order, one ribbon group each.
   - **Actions** group (before Command): only the actions that apply to what is picked.
   One thing picked or twenty, it is the same tab. Values the picked things differ in read VARIOUS.
2. **Station notes keep their list.** When exactly one station with two or more notes is picked, the Note
   group shows today's list of which shot's note to edit, beside the Note field. When several are picked,
   or a station has one note, Note edits each one's first note (the registry's behaviour, as on the phone).
3. **Switches can be buttons.** A `Prop` gets an optional look (`look?: 'button'`, with an icon or a
   letter). B / I / U, alignment L C R and Benchmark keep their button look; pressed when on, half-pressed
   (VARIOUS) when the picked things differ. The phone's `CommonProps` may use the same look later; this
   spec does not change the phone.
4. **Sliders redraw live.** A registry `range` on drawn objects previews on the canvas while dragging and
   writes once, as one undo step, when let go. `liveStyle` (`lib/line-style.svelte.ts`) becomes a map from
   line id to style, so several picked lines preview together; `styleFor` reads the map.
5. **Actions go in one Actions group on the right**, before Command (Delete, Copy, Freeze, Done):
   - Station: Section, panel Undo/Redo (`stations`), Done.
   - Leg or splay: panel Undo/Redo, Done.
   - Drawn: Curve detail (refit; one line only), Station swap, Join (several), Edit pattern… / Make a
     pattern… (one line or area), Reset style, Add arrow / Remove arrow (one leader). Each shows only where
     it applies today; the conditions move unchanged from `SelectionTools`.

## Parts

- **`RegistryGroup.svelte`** (new, from `PicksTab`): draws one registry group for any subjects, every
  control kind: `length` (with its `_open` box as one cell), `angle`, `text`, `note`, `select`, `range`
  (live preview, decision 4), `toggle` (button look, decision 3), `press`, `color`. Fits `--ribbon-body`
  (two short rows); a wider group folds as the ribbon already folds groups. Each change goes through
  `engine.editGroup(() => writeAll(...))`: one undo step.
- **`PickWhat.svelte`** (new): the What group. Takes the subjects; for one station or one shot it shows the
  detail lines that `StationTab`/`ShotTab` show today, otherwise the counts.
- **`PickActions.svelte`** (new): the Actions group. Takes the subjects; holds the actions above. The drawn
  actions and their helpers move here out of `SelectionTools` (`planJoin`, `stationSwaps`, `requestRefit`,
  `openPatternFor`, `arrowOp`).
- **`Ribbon.svelte`**: `pickGroups` and `selectionGroups` become one `subjectGroups`: What, registry
  groups, Actions, then the Command group when drawn objects are among the subjects. A single pick no longer
  goes through `INSPECTORS` for station, leg and splay; the other inspectors (halo, viewframe, section grid,
  scan, photo, voice, measure) stay as they are.
- **Removed from the desktop**: `PicksTab.svelte` and `SelectionTools.svelte` are deleted. `StationTab.svelte`,
  `ShotTab.svelte` and the `station`/`leg`/`splay` entries of `INSPECTORS` stay, because the phone's
  `PhoneObjectSettings` still draws their walls, reading and mark parts (so the CLAUDE.md line "the phone's
  panel is drawn from the registry only" is not quite true yet). Moving the phone off them is a follow-up,
  noted in CLAUDE.md's known gaps by this change.
- **Registry gaps closed in the same change**: an area's kind including "My fill" and which of the caver's
  fills (`fill-custom` + pattern name, the CLAUDE.md known gap). Leader Add/Remove arrow stay actions (not
  settings), per decision 5.

## Rules kept

- Ribbon height never changes: every new group sizes from `--ribbon-body`.
- Lengths through `LengthField`/`formatLength`; no bare number input for a distance.
- Each edit is one undo step in its panel's history (`stations` for survey edits, the line's view for drawn).
- Mixed selections (stations + lines) share one tab; only settings every picked thing has are shown.

## Tests

- A new `tests/ribbon-groups.check.ts` (engine-free `lib/ribbon-groups.ts`): the tab title, the What
  group's name and which actions apply for each kind of pick; how a switch drawn as a button shows
  (`pressState`); the note-list rule (`stationNoteChoices`: one station with several notes vs several
  stations); which style a line is drawn with while a slider is dragged (`pickStyle`).
- `tests/properties.check.ts` keeps passing (the registry's own rules are unchanged).
- By hand, in the dev build on Pitfall Cave and Plumbline Pit: one and several stations (LRUD, open,
  benchmark, note list), one and several legs (readings, flags), a wall, an area with "My fill", text, a
  leader (format buttons, arrows), a mixed station + line pick; slider live preview on two lines; undo of
  each edit in its own panel; a narrow window folds groups without changing the ribbon's height.
- `npx svelte-check`, `npm test` in `apps/web`.

## Out of scope

The phone's properties panel (its remaining StationTab/ShotTab parts are a follow-up), the other inspectors (scan, photo, voice, measure,
halo, viewframe, section grid), and moving the function catalogue into Rust.
