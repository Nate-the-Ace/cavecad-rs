# Phone screen menu: design

Date: 2026-12-14. Status: decided with Nathan (option 5 of the tab dropdowns, then eleven picks). Mockups:
`docs/prototypes/phone-tab-dropdowns-mockup.html` (each tab row as a dropdown, compared) and
`docs/prototypes/phone-screen-menu-mockup.html` (the chosen menu, with every decision folded in).

## Why

The phone has four rows of tabs: the screens along the top (Caves, Survey, Sketch, Notebook, Settings), the Sketch
views (Map | Profile | Section), the Notebook views (five icons) and the Settings sections (seven buttons in two rows).
They take room on every screen, the cave name is cut to "Pitfall…", and the Notebook's trip picker was squeezed to
"1." until it was moved to a row of its own. Nathan liked the compactness of one menu for all of them.

## What a person sees

- **One top bar** on every screen: the **menu button**, then the **cave name** with its unsaved dot, then their avatar
  (`UserMenu`, unchanged).
- The **menu button** is a blue pill reading *screen › view* with the view's icon: "Survey", "Sketch › Profile",
  "Notebook › Shots", "Settings › Connection", "Caves". It carries the **instrument link dot** on every screen (hollow:
  no instrument; green: connected). It always shows its whole text; the cave name beside it is what shortens ("…").
- **Tapping the cave name** opens Caves.
- **Tapping the button** drops the menu down from it, full width, under the top bar, over the screen; the button's
  chevron flips. A tap outside, or picking a row, closes it. It never rises from the bottom.
- **The menu's rows**, top to bottom:
  - Caves — beside it the open cave's name and unsaved dot.
  - Survey — beside it the instrument ("DistoX2", or "no instrument") and the link dot.
  - **Sketch** group: Map, Profile, Section (beside Section, the station it is drawn at, e.g. "A7").
  - **Notebook** group: Shots (the open trip's shot count), Stations, Photos, Notes, Cavers (each with its count).
  - **Settings** group: every section from the settings registry (Connection, Survey, Notebook, Sketch, Cave, Display,
    About today), one row each.
  - The current place is highlighted with a check. With no cave open (the gate), every row but Caves is greyed and does
    nothing (the shell shows only Caves then, as the pills did).
- On a 375 × 812 phone the menu (about 19 rows) scrolls; the top bar stays put.
- **Removed**: the row of five pills; Sketch's Map | Profile | Section switch; the Notebook's five view icons;
  Settings' two rows of section buttons. Each screen's own tools (Photo, Note, undo/redo, the trip picker, More) keep
  their places and move up into the room.
- **Renamed**: the Notebook's shot-list view is called **Shots** (its id stays `notebook`).
- The **Survey screen keeps its own link pill** (connection settings) as today.
- **Not added** (decided): no one-tap "back" chip, no swipe on the button.
- **Phone only**: the iPad and desktop dock, ribbon and panels are unchanged. The phone app is used upright.

## Parts

- **`lib/screen-menu.ts`** (new, engine-free): the menu's model.
  - `menuRows(input)` → the rows in order: `{ id, label, icon, group?: 'Sketch' | 'Notebook' | 'Settings', detail?,
    dot?: 'unsaved' | 'link' | 'link-on', current: boolean, locked: boolean }`. `input` holds the tab and views
    (`phone.tab`, `phone.sketch`, `phone.notebook`, `phone.settings`), the settings sections (id, label), the gate,
    the cave name and unsaved flag, the instrument (status, device name), the section station label, and the counts.
  - `buttonText(input)` → `{ screen, view?, icon }` for the button ("Sketch", "Profile", chart).
  - `go(rowId)` → the `showPhoneTab` id plus, for a Settings row, the section to set (`phone.settings`).
  - Row ids are the existing panel ids `showPhoneTab` already knows (`caves`, `survey`, `map`, `profile`, `section`,
    `notebook`, `stations`, `photos`, `notes`, `cavers`) and `settings:<section id>` for Settings rows.
- **`components/ScreenMenu.svelte`** (new): the button and the dropped menu, drawn from `menuRows` and `buttonText`.
  Counts are read when the menu opens, not on every change: shots from the open trip's page totals, stations from
  `engine.shelfSummary()`, photos `engine.photoList().length`, notes `engine.noteList().length`, cavers
  `engine.caverList().length`. The section station is `cave.station`'s label.
- **`components/PhoneShell.svelte`**: the `.tabs` row becomes the top bar: `ScreenMenu`, the cave-name button
  (`showPhoneTab('caves')`), `UserMenu`. Gates, screens made once and kept, the recording bar: unchanged.
- **`components/PhoneSketch.svelte`**: the segmented switch goes; Photo, Note and undo/redo stay in its bar.
- **`components/PhoneNotebook.svelte`**: the `lead` snippet (five icons) goes; the panels keep their optional `lead`
  prop (the desktop never passes it). `NotebookPanel`'s phone header becomes one row (undo, redo, trip, New trip,
  More) and the summary line below; Stations, Photos, Notes and Cavers lose the icons at the left of their header row.
- **`components/PhoneSettings.svelte`**: the section bar goes; the section showing is `phone.settings` (set by the
  menu); the screen shows that section's component as now.
- **`lib/phone.svelte.ts`**: the header comment describes the menu; the view label "Shots" lives in
  `screen-menu.ts`. Stored tab and views are unchanged (no migration).
- **Docs**: `docs/DESIGN.md` (the phone layout paragraph) and the handbook pages that say "Survey tab", "Sketch tab"
  (`handbook/pages/survey.md`, `cavway-x1.md`) say "the menu" / "Survey screen" instead.

## Rules kept

- Undo stays per panel: Sketch's undo/redo follow the view showing; the Notebook's are `notebook`.
- The settings registry stays the only list of sections (`settingsSectionsFor('phone')`); a new section shows up in
  the menu with no change here.
- Hit targets: each menu row is at least 44 pt tall; the button is a 34 pt pill in a 44 pt hit area.
- Inputs stay 16 px (iOS zoom), screens stay kept-not-destroyed.

## Tests

- `tests/screenmenu.check.ts` (new, `npm run test:screenmenu`, added to `npm test`): row order and groups; the current
  row per tab and view (incl. a Settings section and a stale stored section falling back to the first); locked rows
  under the gate (only Caves open); button text for each screen ("Caves", "Survey", "Sketch › Map", "Notebook › Shots",
  "Settings › About"); details (cave name + unsaved, "no instrument" vs a device, section station, counts, a zero
  count shown, a missing count left blank); `go` for a view row and for a Settings row.
- `npx svelte-check`, `npm test`.
- By hand at 375 × 812 on Pitfall Cave: every row goes where it says; the button and highlight follow; the cave name
  shortens before the button text ("Settings › Connection"); the link dot on the button turns green with the
  simulator connected (`npm run harness`); tap outside closes; the gate (no cave) greys the rows; Sketch keeps its
  camera across menu switches; Notebook's single header row fits; Settings shows the picked section. Plumbline Pit:
  Section row shows its station.

## Out of scope

The iPad and desktop layouts; a back chip or swipe (declined); landscape phone layout changes.
