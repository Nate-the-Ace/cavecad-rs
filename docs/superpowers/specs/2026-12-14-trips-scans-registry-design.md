# Trips, trip members and scan pages on the registry: design

Date: 2026-12-14. Status: drafted while Nathan was asleep; he approved going ahead with the recommended choices.
Decisions 1–5 were given with the task; every other decision is **decided by Claude, for review**. Third of four pieces
that put every setting of every object into the property registry (1 media; 2 stations, shots and drawn things; 3 this;
4 sheets, frames, section grids and the rock halo). Mockup: `docs/prototypes/registry-trips-scans-mockup.html` (built by
`docs/prototypes/tools/build_trips_scans.py` from `tools/tmpl_trips_scans.html` and the captured ribbon in
`docs/prototypes/ribbon-registry-snaps/`). Builds on `2026-12-13-ribbon-registry-design.md` (the picked-things tab),
piece 1's `info` control and `shift`/`hint` (`2026-12-14-media-registry-design.md`) and piece 2's `one: true` and Name
group (`2026-12-14-survey-drawn-registry-design.md`).

## Why

A trip's settings can be changed only in the Notebook's header and the Trip sheet, one trip at a time; a member's role
only in a pop-up on a team chip; a scan page's state only through the Scans panel's buttons and menus (Link / Unlink,
Mark complete, Hide, the fit mode inside Align under map). None of them is a registry property, so none can be picked
and changed together with others of its kind, and none shows in the ribbon or the phone strip. The standing rule
(CLAUDE.md, 2026-11-25) says every setting of every object is a registry property.

## What changes for a person

- **Trip** (pick: the Notebook's trip chip and trip list, the Notebook's Trip settings button, the Cave Shelf's trip
  table for the open cave; phone: the trip name in the Survey header, More › Edit trip): **Name** (one trip), **Date**,
  **Instruments**, **Decl.**, **Team** chips, **Prefix** and **Start station** (one trip); read-only **Unit**, **Tape**,
  **Decl. from**, **Order** (one trip), **Shots**, **Length**. Actions: Open page, Scans, Delete trip.
- **Member** (pick: click a team chip): **Role**; read-only Caver, Trips, Other roles. Actions: Cavers, Take off trip.
- **Scan page** (pick: a page in the Scans list; Shift / Ctrl-click for several): **Note**, **Complete**, **Hidden**,
  **Trips** (which trips it goes with), **Fit** (rigid / warp / rubber), **Clean paper**, **Strength**, **Opacity**;
  read-only Placed, Matches, Drift (one page). Actions: Align under map, Trim to outline (one page).
- A placed scan picked under a view gets the same registry tab (Fit is new there too); its own tab goes.

## Decisions

1. **Three new kinds** (given): registry subject kinds `trip`, `member`, `scanpage`. Trip picked from the Notebook's
   trip header, the Trip sheet, or a new trip chip in the Survey / Notebook panel; several with Shift-click in a trip
   list. Member by clicking a team chip. Scan page from the Scans list (several allowed). Each gets the standard
   picked-things tab (What, registry groups, Actions) and the phone strip.
2. **Trip settings** (given): Name, Date (several: same date for all), Team (`team` control reusing TeamField; several:
   add a caver to all / remove from all), Instruments, Declination (`notebook_set_declination`, turns every bearing;
   warned; several: the same value), Station prefix (one trip), Start station (one trip). Read-only: distance unit, tape
   mode, declination source, order, shot count, length. Start-station LRUD and start note stay on the station subject.
3. **Member** (given): Role, a choice of the five roles or typed; several members: the same role.
4. **Scan page** (given): Fit mode, Complete, Hidden, linked Trips (a multi-choice), the existing look (clean,
   strength, opacity), Note. Matches and trim stay actions (Align, Trim).
5. **Retire only what the registry draws the same** (given); otherwise the panel keeps its UI and calls the same
   registry property, so a panel edit and a ribbon edit are one code path.
6. **Ids** (Claude, for review). Trip: the trip id. Member: `<trip>\t<caver>`, not the member record's id, because a
   team only written on an older trip has no member records until its first change (`cave_team::set_role` makes them,
   `import_team`). Scan page: its path with the piece mark stripped (`cave_scans::split_piece`; a second sketch on a page
   is the same page). A placed scan stays the `scan` subject (trip, view, path).
7. **Picked on their own** (Claude, for review). Picking a trip, member or scan page lets go of other kinds; Shift-click
   adds only the same kind (`togglePick`: these three are "multi" only among themselves). A mix would share nothing
   (trips and members have no Note).
8. **Where trips are picked** (Claude, for review). Desktop: the Notebook's trip `<select>` becomes a chip opening a trip
   list (click turns the page and picks; Shift-click picks a run; Ctrl/⌘-click adds or drops one). The Notebook's Trip
   settings button picks the trip instead of opening the sheet. The Cave Shelf's trip table (open cave only) picks the
   same way. Phone: the trip name in the Survey header, and More › Edit trip, pick it and show the strip. The phone
   picks one trip at a time in this piece.
9. **Groups** (Claude, for review). `GROUPS` gains `Team`, `Start`, `Page`, `Fit`. Trip Name uses piece 2's `Name`;
   Date, Instruments, Decl. go in the existing `Trip`; team chips and Role in `Team`; Prefix and Start station in
   `Start`; Complete and Hidden in `Page`; a page's Trips in `Trip`; Fit mode in `Fit`, its own group before `Scan`;
   read-only rows in `Info`. Order with piece 2: Name, Clip, Note, Symbol, Line, Text format, Leader, Dimensions,
   Measured, Flags, Mark, Lead, Trip, Team, Start, Page, Fit, Scan, Photo, Voice note, Aim, By, Caver, Info. At 1440 px
   one trip folds Info and Actions; two pages fold only Actions (Fit apart keeps the look open).
10. **One-trip settings** (Claude, for review): Name, Prefix, Start station, Order use `one: true` (piece 2). Name is
    one-only because the name tells the pages apart. Empty is allowed ("Untitled trip"), as in the Notebook.
11. **Date** (Claude, for review): a new `date` control (date field; empty clears; the engine's `is_date`). Several
    trips: one date for all, no relative shift. A trip without a date keeps the Notebook's amber "no date" hint (a `hint`).
12. **Declination** (Claude, for review): angle field, written with `notebook_set_declination` (±90°). No confirm box:
    a ⚠ with a tooltip says every bearing turns; the message after the change says how many ("Turned 46 bearings by
    +1.5°. Undo turns them back."); several trips: one value for all, each turning by its own difference, one undo step
    (`engine.editGroup`). The engine also records the source as typed (today `set_trip_declination` never writes
    `TripDeclinationSource`, so Info would show "file" or "IGRF" for a typed value).
13. **Team as a setting** (Claude, for review): a new `team` control. `Prop` gets
    `team?: { list(s): {caver, name, role}[]; add(s, who: {caver?: string; name?: string}): string; remove(s, caver): string }`.
    RegistryGroup and CommonProps draw `TeamField`, which takes `trips: string[]` (today one `trip`). One trip: today's
    chips. Several: every caver on any; one on only some is dashed with "2 of 3" and a + (add to the rest); × removes from
    every picked trip that has them; typing adds to all; a role that differs reads "various". Desktop ribbon: the typing
    field opens from a "+ Add" chip (keeps the group to two rows). "+" adds a person to the other trips without a role.
14. **Role's home** (Claude, for review): desktop chip click picks the member (ribbon shows Role); the chip's role
    pop-up is retired from the Notebook header. The Trip sheet (phone, New trip) keeps the pop-up, writing through the
    `member.role` property.
15. **Role field** (Claude, for review): `text` with `options` (new: a text setting with options offers them as you
    type, a `<datalist>`); `canonical_role` keeps "photo" as photographer; empty clears; several members (one or several
    trips): one role for all.
16. **Prefix: warned, not refused** (Claude, for review; departs from the task's "unique"): the engine and the Trip sheet
    allow a prefix another trip uses, with a warning, because a team may carry on another's line. That stays: a `hint`
    names the other trip(s) (`trip_prefix_clashes`) with a fix "Use D" (`trip_next_prefix`). The rule (`check_prefix`:
    letters, digits, - and _, up to 8, not ending in a digit) is enforced: the field goes back with the rule as message.
17. **Start station** (Claude, for review): a choice of the cave's stations plus "Not set"; one trip only; when that trip
    is the open one, the Survey takes it up at once (`syncToTrip`, as the sheet's `follow`). Prefix does the same.
18. **Trip Info** (Claude, for review): Unit (feet / metres), Tape (slope / horizontal), Decl. from (file / typed / IGRF
    / —), Order ("3 of 12", one trip), Shots, Length (View tab unit). Several: Shots and Length are totals ("132 in
    all") through a new `Prop.total?(subjects): string`; the rest shared or VARIOUS.
19. **Histories** (Claude, for review): trip and member edits in `notebook` (the header already writes there); scan pages
    in `scans`. CommonProps' `own` map gains `trip`/`member` → `notebook`, `scanpage` → `scans`.
20. **Notebook header and Trip sheet stay** (Claude, for review): their fields stay (a page is typed there; a trip is
    started there) but write through the registry props (`propById('trip.date').write(...)`), one code path. Phone
    Edit trip opens the strip; the Trip sheet stays for New trip (its "agree letters" advice).
21. **Picking scan pages** (Claude, for review): click shows and picks the page; Shift-click a run; Ctrl/⌘-click toggles;
    phone: a tap picks one. Folder rows still fold; the folder menu's Mark all complete / incomplete and Hide run the
    same props over every page in it.
22. **Fit and look belong to a placement** (Claude, for review): kept per trip, view and page (`TripScanAlign`,
    `cave_scans::look`). A scan page resolves ONE placement: the Scans panel's view (`align.view`) for the trip open in
    the Notebook if the page is linked to it, else its only linked trip; none → no Fit / look rows, Info says "Not
    placed". The same props (`scan.fit`, `scan.clean`, `scan.strength`, `scan.opacity`) apply to the placed `scan`.
23. **Fit** (Claude, for review): segmented Rigid / Warp / Rubber (`look: 'segmented'`); applies only when the placement
    has an alignment (`cave_scans::set_mode` writes nothing otherwise). Warp with fewer than three matches is fitted
    rigid by the engine: a hint says so.
24. **Trips of a page** (Claude, for review): a new `multi` control: a tick box per trip (`notebookTrips`), dashed with
    "1 of 2" when the pages differ. `read` gives the set; ticking runs `scan_link` for every picked page, unticking
    `scan_unlink`, which drops that trip's placements and outlines for the page in every view. No confirm box (today's
    Unlink has none); the message says what went; Undo brings it back.
25. **Complete and Hidden** (Claude, for review): toggles written in ONE call for all picked pages
    (`scan_set_complete` / `scan_set_hidden` take lists). `Prop.writeMany?(subjects, v)`, used by `writeAll` when
    present. A hidden page stays picked (What says "hidden") and leaves the tree as today.
26. **Scan page Info** (Claude, for review): Placed, Matches, Drift (`scanAlignment(...).drift`), one page only.
27. **Note** (Claude, for review): the page's team note, the property placed scans already use (`note-prop`, by path).
28. **ScanTab retires** (Claude, for review): `BY_REGISTRY` gains `scan`; the registry draws the same three settings plus
    Fit and Note; `components/ScanTab.svelte` and its `INSPECTORS` entry go; `PickWhat` names placed scans ("p3.jpg ·
    under the Map").
29. **Actions** (Claude, for review): Trip: Open page, Scans, Delete trip (one trip; the Notebook's, with its
    `notebookTripRemoval` counts). Member: Cavers (shows the caver in the Cavers panel), Take off trip. Scan page: Align
    under map, Trim to outline (one linked page; they open the Scans panel in that mode). Each ends with its history's
    Undo / Redo and Done.
30. **No new fields** (Claude, for review): every setting uses a field that exists (`TripName`, `TripDate`,
    `TripInstruments`, `TripDeclination`, `TripDeclinationSource`, `TripPrefix`, `TripStartStation`, `MemberRole`,
    `TripScans`, `TripScanAlign`, `ScanComplete`, `ScanNote`, the `scan-hidden:` setting). No format change, no museum.

## Parts

### Engine (Rust)

Setters that exist and are used as they are: `cave_notebook::set_trip_field` (Name, Date, Instruments),
`cave_notebook::set_trip_declination`, `cave_team::{add_member, add_caver, remove_member, set_role, set_prefix,
set_start, prefix_clashes, next_free_prefix}`, `cave_scans::{link, unlink, set_mode, set_look, set_complete,
set_hidden, set_note}`. Doors that exist: `notebook_set_trip_field`, `notebook_set_declination` (both `notebook`
scope), `trip_add_member`, `trip_add_caver`, `trip_remove_member`, `trip_set_role`, `trip_set_prefix`, `trip_set_start`
(scope passed in), `trip_team`, `trip_prefix_clashes`, `trip_next_prefix`, `scan_link`, `scan_unlink`, `scan_set_mode`,
`scan_set_look`, `scan_set_complete`, `scan_set_hidden`, `scan_set_note`, `scan_links`, `scan_completed`, `scan_hidden`,
`scan_note`, `scan_alignment`, `scan_look`, `notebook_trips`.

**Missing:**
- `cave_notebook::trip_detail(doc, trip) -> Option<TripDetail>` (in `page.rs`, serde): `id`, `index`, `count`, `name`,
  `date`, `instruments`, `declination: Option<f64>`, `declination_source` (`TripDeclinationSource` text), `unit`,
  `tape_mode` (`TripTapeMode`, empty read as `slope`), `prefix`, `start: Option<Id>`, `start_label`, `shots`, `splays`,
  `length` (metres, the page's `Totals`), `scans` (`cave_scans::scans_of` is in another crate: leave it out; the web
  reads `scan_links`). Door `trip_detail(trip) -> String` (JSON or `null`). Today only `notebook_page` gives these, with
  every row.
- `cave_notebook::set_trip_declination` also writes `TripDeclinationSource = "user"` when it changes the value (only
  import writes it today).
- Nothing else: Fit, links, complete, hidden, note, role, prefix and start all have setters and doors.

Engine tests: `trip_detail` on an imported trip (unit, tape mode, source, totals equal the page's); declination change
writes the source and converges in either order with a date change (`crates/cave-doc/tests/convergence.rs` style).

### Web

- `lib/engine.ts`: `tripDetail(trip): TripDetail | null` and the `TripDetail` type.
- `lib/cave.svelte.ts`: `PickKind` gains `trip`, `member`, `scanpage`; `togglePick` treats them as multi only within
  their own kind (decision 7).
- `lib/properties.ts`: `SubjectType` gains `trip`, `member`, `scanpage`; `Control` gains `date`, `team`, `multi`;
  `GROUPS` order (decision 9); `Prop` gains `team?`, `writeMany?`, `total?`; `writeAll` uses `writeMany`; `commonProps`
  honours piece 2's `one`.
- `lib/trip-props.ts` (new, engine-free factories like `media-props.ts`, so they can be tested): `trip.name`,
  `trip.date`, `trip.instruments`, `trip.declination` (with the turn message and `hint` for "no date"), `trip.team`,
  `trip.prefix` (hint + fix), `trip.start`, `trip.unit`, `trip.tape`, `trip.decl_source`, `trip.order`, `trip.shots`,
  `trip.length` (`info`, the last two with `total`), `member.role`, `member.caver`, `member.trips`, `member.roles`.
- `lib/scan-props.ts` (new): `scanpage.complete`, `scanpage.hidden` (`writeMany`), `scanpage.trips` (`multi`),
  `scan.fit` (segmented; applies to `scan` and to a `scanpage` with a placement), `scanpage.placed`, `.matches`,
  `.drift` (`info`, `one`). `SCAN_PROPERTIES` (look) in `property-defs.ts` widen `applies`/`read`/`write` to a page's
  placement (`ScanRef` from decision 22).
- `lib/property-defs.ts`: `TripSubject`, `MemberSubject`, `ScanPageSubject`; `loadSubjects` gains `trips`, `members`,
  `scanPages` (scan pages read `scanLinks`, `scanCompleted`, `scanHidden` once, then `scanNote`, `scanAlignment`,
  `scanLook` per page); `noteProp`'s `scan` data covers `scanpage`.
- `components/TeamField.svelte`: `trips: string[]` (keeps `trip` as a one-trip shorthand), partial chips, + on a
  partial chip, add/remove across trips inside `engine.editGroup`; on the desktop a chip click calls
  `setPick('member', ...)` (Shift adds) instead of opening the role pop-up; the pop-up stays when `popup` is set (Trip
  sheet).
- `components/RegistryGroup.svelte`, `CommonProps.svelte`: draw `date`, `team` (TeamField), `multi` (tick list),
  `text` + `options` (datalist), `info` with `total`.
- `components/Ribbon.svelte`: `BY_REGISTRY` gains `trip`, `member`, `scanpage`, `scan`; `loadSubjects` call passes the
  new kinds. `components/PickWhat.svelte` names them; `lib/ribbon-groups.ts` and `PickActions.svelte` gain the Actions
  of decision 29.
- `components/PhoneObjectSettings.svelte`: ids of the new kinds into `loadSubjects`; titles ("Trip", "Scan page").
- `panels/NotebookPanel.svelte`: trip chip + trip list (decision 8); header fields write through the registry props;
  Trip settings button picks the trip; desktop team chips pick members.
- `components/TripSheet.svelte`: fields write through the registry props; `phone` Edit trip (`PhoneSurveyMore.svelte`)
  picks the trip instead of opening the sheet.
- `panels/ScansPanel.svelte`: page click picks (Shift / Ctrl); Link / Unlink button, folder menu Mark complete / Hide,
  and the Align mode buttons call the registry props (`scanpage.trips`, `scanpage.complete`, `scanpage.hidden`,
  `scan.fit`).
- `components/CaveShelf.svelte`: for the open cave, a trip row click picks the trip (Shift / Ctrl).
- Remove `components/ScanTab.svelte` and its `lib/inspectors.ts` entry.

## Tests

- `tests/properties.check.ts` (or a new `tests/trip-props.check.ts`): Name, Prefix, Start, Order dropped for two trips;
  Date and Decl. VARIOUS for differing trips and one write sets all (one `editGroup`); Shots / Length totals; Role
  canonical ("photo" → photographer) and VARIOUS for two members; team list union and "k of n" for three trips; add to
  all skips trips that have the caver; remove from all; prefix hint names the clash and offers the free letter;
  `scanpage.trips` tri-state and tick / untick across two pages; Complete and Hidden go through `writeMany` once;
  Fit applies only with a placement; a scan page's placement choice (open trip linked → it; one link → it; several and
  none open → none).
- Rust: `trip_detail`; declination source written; convergence.
- By hand, desktop and phone width, on **Pitfall Cave** and **Plumbline Pit**: pick a trip from the chip, the list
  (Shift / Ctrl), the Cave Shelf; Date and Decl. on three trips (bearings turn; undo in the Notebook's history); team
  add-to-all and remove-from-all; Role via chip pick; prefix clash warning and Use D; Start station follows in the
  Survey; two scan pages: Complete, Hidden, Trips tick / untick (matches gone, Undo back), Fit on a placed page and on a
  placed scan under the Map; folding at 1440 px (one trip folds Info and Actions; two pages fold Actions).
- `npx svelte-check`, `npm test` in `apps/web`; the full check list in CLAUDE.md before a commit.

## Out of scope

Pieces 1, 2 and 4; picking several trips on the phone; changing a trip's distance unit, tape mode or order (stored, but
changing them rewrites readings: a later piece, read-only here); re-deriving an IGRF declination when the date changes;
renaming a caver from the member tab (the caver's own setting, Cavers panel); editing matches or outlines as settings.
