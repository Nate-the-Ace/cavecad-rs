# CaveCAD (Rust)

Cave-survey mapping app, rebuilt from scratch in Rust. Not QCAD, not CADCraft. The QCAD-era app is
frozen at tag `qcad-final-2026-10-11` in the old repo. Direction and decisions: `docs/DESIGN.md`.

## Before you search, read the index

`docs/CODE-INDEX.md` lists every crate, module and public item with `file:line`. Look there first.
After you add, move or rename a public item, run `python3 tools/make_code_index.py` and commit the
result. CI fails if the index is stale. A good one-line `///` doc on every public item is what makes
the index useful; `missing_docs` is a warning for that reason.

## Rules (each one is load-bearing)

- **Modular crates.** One job per crate, `cave-*` names, small public surface. Tools depend on core
  crates, never on each other. No god crates.
- **wasm32-safe core.** Core crates do no file, thread, clock, or OS-entropy access. Anything
  environmental comes in through a trait (`Store`, `IdSource`, a log sink). CI builds the core for
  `wasm32-unknown-unknown` on every commit.
- **No generic CAD commands.** Users act only through our own functions: tool buttons, and the
  aliases and key combinations that run those same functions (see "Aliases and shortcuts"). Do not
  build a command line, coordinate entry, generic draw/modify tools, or dimensions.
- **Stable ids.** Everything a person authors has a `cave_id::Id`. Never reference by list position
  or shared counter. Station labels are display text, not identity.
- **Edits are operations** (serializable, with actor and logical clock, never wall-clock time).
  This is what makes undo, history and later co-editing possible.
- **Source vs derived.** Store only what a person authored. Anything computed (adjustment, shaped
  lines, fills, profile views) is regenerated deterministically, with seeded randomness.
- **Entrance location is not a sharing concern** (Nathan, 2026-10-27): he trusts whoever he invites
  to a cave or hands it to, so coordinates may travel in saved caves, exports, project zips and server
  caves. `cave-log` redaction stays as a plain tidiness net. Do not add stripping or raise it in reviews.
- **Tests with every change.** Convergence (order-independence) tests for anything merged.

## Commands

    cargo test                                   # all crates
    cargo clippy --all-targets
    cargo fmt
    python3 tools/make_code_index.py             # regenerate the index (CI uses --check)

Toolchain: use rustup's, not Homebrew's `rustc` (no wasm32 target). Put it first on PATH:
`export PATH=/opt/homebrew/opt/rustup/bin:$PATH`. Local browser-build check:

    cargo build --target wasm32-unknown-unknown -p cave-id -p cave-store -p cave-log -p cave-geom -p cave-doc -p cave-survey -p cave-notebook -p cave-scans -p cave-pattern -p cave-snap -p cave-geo -p cave-oplog -p cave-shield -p cave-photo -p cave-depth -p cave-voice -p cave-team -p cave-fold -p cave-cloudwalls -p cave-walls -p cave-mesh -p cave-void -p cave-layers

## Web app (apps/web)

    cd apps/web && npm install && npm run dev      # http://localhost:5173

Refresh-is-enough rule: dev and preview send `Cache-Control: no-store`, no service worker is kept
in dev, and the Vite plugin (`apps/web/scripts/vite-plugin-cave-wasm.mjs`) rebuilds the WASM when
any `crates/**/*.rs` changes, holds requests while it builds, then reloads the page. The footer
shows the git hash and build time of what the page runs. Production: hashed assets are immutable,
`index.html` and `build-info.json` are never cached (`public/_headers`). Never add a service worker
that serves files cache-first.

Panels: `apps/web/src/lib/workspace.svelte.ts` (dockview). Add a panel by adding an entry to `PANELS`.
Panels are dockable, resizable, tabbable, floatable, maximizable, minimizable and closable; the
View tab brings closed ones back; layout is remembered in localStorage (a stale layout is dropped).
Dockview styles only ship in its all-in-one bundle, so the import path is deliberate.

## Desktop app (apps/desktop)

The same web app in a native Tauri window (decided 2026-10-11), for what a browser may not do: the real path of a picked folder, pages read straight from it, Reveal in Finder/Explorer. It is NOT in the engine's workspace (own `[workspace]`; the engine must build for the browser). In the web app, `lib/desktop.ts` is the only door (`isDesktop()`); every caller keeps a browser fallback. Commands live in `apps/desktop/src-tauri/src/lib.rs`; the path-safety and folder reading are in `files.rs` with tests.

    cd apps/desktop && npm install && npm run build:debug     # builds apps/web, then the app (target/debug/bundle/macos/CaveCAD.app)
    cd apps/desktop/src-tauri && cargo test && cargo clippy --all-targets -- -D warnings

A local test build needs `VITE_PASS_PUBLIC_KEY` (any value; the real key is a server secret) and, to sign in, `VITE_ACCOUNT_BASE=https://api.cavecad.com`. Also set `VITE_NO_UPDATE=1`, or after sign-in the app downloads the released version and replaces itself on "Restart now". The final updater-signing step fails without `TAURI_SIGNING_PRIVATE_KEY`; the `.app` is already built by then.

Caves folder (Nathan, 2026-12-23; spec `docs/superpowers/specs/2026-12-23-caves-folder-design.md`): on a computer the desktop app keeps every cave in one folder (Settings > Files; `lib/caves-folder.svelte.ts`). New cave goes there without asking (asked for the first time; Elsewhere… for a one-off), every cave folder in it shows on the shelf by itself, and changing it offers to move the caves, never forces it.

The build removes `apps/web/dist/local` (real cave data, never committed) before bundling. Add the two commands above to the checks before a commit that touches `apps/desktop`.

## Reuse the old math, prove it with the old answers

The QCAD-era app already solved the survey math. Port from `~/Documents/github/cavecad-main/cave-survey/scripts/CaveSurvey/Core/` (read the comments: they record hard-won decisions), then prove parity: `tools/golden/gen_survey_golden.mjs` runs the OLD JavaScript on its synthetic test caves and writes answers to `crates/*/tests/golden/`; Rust tests must match them. The old `tests/js_unit.js` has hand-solved numbers worth porting as unit tests.

## CI is switched off

The `ci` workflow is disabled on GitHub (Nathan's call, 2026-10-11: webapp-forward, no more failure emails). The file stays in `.github/workflows/ci.yml`; re-enable with `gh workflow enable ci`. Until then the checks are run by hand before every commit: `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test`, the wasm32 build line above, `python3 tools/make_code_index.py --check`, and `npx svelte-check` in `apps/web`.

## The cave file (op log in SQLite, format 2)

A `.cavecad` is a SQLite database of the cave's operations in a compressed container (`crates/cave-oplog` core, `crates/cave-sqlite` native; spec `docs/superpowers/specs/2026-12-01-oplog-format-v2-design.md`). Each op has a content hash, belongs to a transaction (one undo step in one panel; undo and redo are new transactions that point at what they undo) and is stamped with actor and logical clock; wall-clock time (`recorded_at`) is display metadata and never orders anything. Every person has a backend UUID (`apps/web/src/lib/identity.ts`; a guest keeps theirs and their typed name). Scans, symbols and imagery are files in the package folder, referenced by entries, never stored in the file. The engine journals applied ops and returns the file's tables as an image (`file_image`); the web app moves the image in and out of SQL with sqlite-wasm (`apps/web/src/lib/cavedb.ts`, `cavefile.ts`); the shelf keeps the file bytes in IndexedDB. **Format rules:** field names are permanent (`crates/cave-doc/tests` keep the list: never rename or remove one); unknown data from a newer version is carried, not dropped; a format change adds a folder to the museum (`crates/cave-sqlite/tests/museum`, never edited) in the same commit. A new kind of authored object is an entity with a stable id and its settings are `set` ops: the file needs no change. **Damage and repair** (spec D7): a compressed `.cavecad` ends in a self-repair trailer (`crates/cave-shield`: block CRCs and Reed-Solomon recovery blocks, found from the end of the file, so older readers are unaffected); `container::unpack` mends as it reads and the shelf writes a mended file back. The shelf keeps earlier copies of each cave (10 minutes, a day, a week, a month; a save that fails its check never pushes a good copy out: `replacedCopy` in `storage-guard.ts`) and a change journal of the newest changes apart from the file (`lib/journal.ts`). Repair (`lib/repair.svelte.ts`, `cave_oplog::bench`) looks in all of them and puts back only what its hash proves. `crates/cave-sqlite/tests/fuzz.rs` damages caves at random and holds the rule: nothing sound is lost, nothing is invented. LiDAR comes from station clips: a clip recorded on a LiDAR phone keeps its depth (`crates/cave-depth`, below), placed by the station cards (`apps/station-cards`). CaveCAD Capture was removed 2026-12-12; caves that hold its shots keep them as carried data (`LidarShot` entries referencing `lidar/<shot id>.cvcap`, never shown, never dropped). Station photos attach the same way (`crates/cave-photo`: a `Photo` entity that references `images/<photo id>.<ext>`; by station id, or by a typed label until that station exists). A clip's depth is a package file beside it (`crates/cave-depth`: `images/<photo id>.depth`, measured or estimated); a saved measurement is a `ClipMeasure` that stores only the picks. A clip's trim span, poster frame and mute, and a person's heading and tilt correction (a turn; a typed value for a photo with no reading is kept as given, never as a turn), are fields on its `Photo` (`crates/cave-photo/src/settings.rs`): the file is never cut, and playback, depth points, walls from clips and measuring keep to the span (`cave-wasm/src/depth.rs` `span_of`). Voice notes attach the same way (`crates/cave-voice`: a `VoiceNote` entity that references `audio/<note id>.<ext>`; the transcript, where a phone makes one on the device itself, is its `NoteText`). Cavers and trip teams are entities too (`crates/cave-team`: a caver's id comes from its name with case and spaces ignored, a trip member's from trip and caver, so the same person typed on two devices is one caver).

## Cave void (Nathan, 2026-12-20)

The 3D passage is the cave void (`crates/cave-void`, spec `docs/superpowers/specs/2026-12-20-cave-void-design.md`): the Smooth survey passage (`cave_mesh::smooth_legs`, `cave_scene::passage_legs`) joined with what station clips' LiDAR saw, measured rock winning where a clip saw the wall (compass-placed clips at a third of the weight). Two aligned grids: fine cells (5 cm, 10 cm on the phone) only in chunks holding clip data plus a one-chunk margin, coarse 20 cm cells elsewhere; where they meet, fine samples take the coarse field's straight-line value and coarse vertices are locked, so there is no gap. Derived, never stored; chunks rebuild only where their inputs change. Surface labels come from a classifier registry (`cave_void::classify`): add a kind of object as a classifier before wall, never by special-casing the mesher. The 3D view draws the passage tube as before and replaces it only in patches where clips changed the passage; the rest of the cave is sampled for the volume alone. The build runs in a worker with its own engine (`lib/void.worker.ts`: the page sends the cave's ops and the clips' depth files, gets back progress, numbers and the passage to draw; `lib/void.svelte.ts`), so it never stalls the page; in the desktop app on a computer the app itself builds it as native code on all but two cores (`apps/desktop/src-tauri/src/voidbuild.rs`, one thread that owns its engine through `cave_wasm::native`; page side `lib/void-native.ts`; the worker takes over when the app cannot), and since `cave_void::crew::Crew` only shares jobs out, the result is the same to the last bit (`crates/cave-void/tests/crew.rs`): keep it so, a job may only read what was settled before it; the Map's Passage (Void / Survey tube) and 3D colour (Surface / Source / Trip / Depth) are device settings `passage3d` and `color3d`, in the Map's ribbon tab. Volume and the build's progress: the open cave's Cave Shelf summary only (`formatVolume`; Nathan, 2026-12-23: not on top of the Map, it is not needed all the time).

## Scan matches are one record each (2026-12-31)

A page's matches, fit and look are each a record of their own (`crates/cave-scans/src/records.rs`), never one map on the
trip: a field is last-writer-wins as a whole, so two people placing pages of one trip at once lost each other's work. The
trip's `TripScanAlign` map is read (older caves) and not written. Records are `ScanTrim` entities with a marked view
(`match|map`), so an app that is not updated still takes the edits: a new kind or field makes it drop the whole batch it
arrives in. Never put things two people may edit at once into one map, list or JSON field.

## Scans: sketches on scan pages

Spec `docs/superpowers/specs/2026-12-31-trim-and-place-design.md`. A sketch (`cave_scans::Sketch`) is a loop on a page with
what it is, its stations, a section's wall, fit, turn, look and complete; each part is a `ScanTrim` record of its own with a
marked view (`sketch|plan`, `pin|<sketch>`, ...), never a new kind or field. Scans placed before are listed as sketches and
edited in the form they are kept in. Where a sketch goes is `cave_scans::stand` (placed, estimated from its page, waiting for
stations, or needing something), always worked out, never stored. New sketches bend with `mls`; `rubber` (thin-plate) is only
for old scans until the cave is switched. A waiting name is matched like a photo's and Bring in ties it (`tie_names`).

One panel, Scans (`panels/ScansPanel.svelte`, desktop dock only; plan `docs/superpowers/plans/2026-12-31-one-scans-panel.md`):
the list (`components/ScanList.svelte`, rows from `lib/scan-list.ts`), the page with its loops and card
(`components/PlacePage.svelte`) and the tab (`components/tabs/scans-tab.ts`). State and actions are `lib/place.svelte.ts`,
engine-free words `lib/place-words.ts`, drawing `lib/place-draw.ts`; adding, keeping, hiding and deleting pages stay in
`lib/scans.svelte.ts`. Doors are `cave-wasm/src/sketches.rs`, one Undo step each in scope `scans`; `sketch_try` works out a
drag and writes nothing. A page is listed once: under its first trip once a sketch on it is placed, else in its folder.
A sketch bends with the survey by itself: never ask a person to check or keep its matches (Nathan, 2026-12-31). The panel
opens no other panel and has no small map; the open Map, Profile and Cross Section show the live bend. They get new
sketches with the older scans from `scan_placements` / `scan_profile_placements`; `placedRef` (`lib/scan-ref.ts`) names
either. A sketch's settings are registry subjects `sketch` (`lib/sketch-props.ts`). A saved layout that names a panel this
version does not have opens without it (`lib/known-panels.ts`). Checks: `npm run test:place`, `test:scanlist`,
`test:placetwo` (two engines through the real server; `OLD_WASM=<folder>` adds an older app). Try it by hand: `npm run
harness`, then `?work=pitfall&panel=scans&pages` or `?work=plumbline&panel=scans&pages` (`&pages` draws sample pages).

## In-cave survey and sketchpad

Instruments, the survey session and the sketchpad's geometry are Rust (`cave-instrument`, `cave-session`, `cave-sketch`, doors in `cave-wasm/src/survey.rs`); the web app keeps only the Bluetooth transport and the screen. `npm run harness` in `apps/web` opens the real engine on a fresh cave for tapping through it with the simulator. The golden files in those crates were written by the OLD TypeScript (`tools/golden/gen_instrument_golden.mjs`, `gen_session_golden.mjs`, `gen_sketch_golden.mjs`); to regenerate them run the scripts against commit `6d3ced2`, which still has it. Do not format the whole workspace with `cargo fmt` (other crates are not rustfmt-clean): use `cargo fmt -p <crate>`.

## Object snap

Every point a person picks can snap (`crates/cave-snap`, spec `docs/superpowers/specs/2026-10-14-object-snap-design.md`). The engine is pure Rust: the browser hands it the camera as a matrix, the things in view (each in its own drawing plane), the cursor, the settings and the `Session` of the pick in progress, and gets candidates, guides and what hovering could acquire. In the web app the Map (`viewport/cave-view.ts`) and the flat panes (Profile, Cross Section, sketchpad, through `lib/snap-pane.ts`) call it for every pick; the store is `lib/snap.svelte.ts`, the drawing `lib/snap-draw.ts`. A new tool that asks for a point must pick through it (`pickPoint` on the map, `PaneSnap.pick`/`land` in a pane) so it gets markers, tracking and the Shift+right-click menu for free. F3 switches it, Tab cycles, Escape drops track points.

## Test caves (standing rule from Nathan, 2026-10-11)

**Pitfall Cave is the default test cave** (opens first in the app; the main fixture for every check). **Plumbline Pit is the vertical-cave guard**: every decision about geometry, walls (LRUD), cameras or views must also be checked on Plumbline Pit (and Stairstep) so horizontal and vertical-style caves both keep working. A pitch has no bearing, so nothing may invent one (see the old app's "vertical bearing trap").

## The canvas is 3D

The whole canvas is a 3D view (three.js, `apps/web/src/lib/viewport/`): z is up, y is north. Plan is just the Top view. The view cube snaps to 26 directions; a flat face view switches to orthographic. Dev hook: `window.__view` in dev builds. Scene data (always 3D) comes from `cave-scene` through `cave-wasm`.

## Roadmap items every step must respect

Xrefs and multi-user co-editing are not built yet but are on the road map; `docs/DESIGN.md` ("Standing considerations") lists the gaps and a per-step checklist. Read it before adding a tool or crate.

Pen input is on the road map too (see "Pen and tablet input" in `docs/DESIGN.md`): strokes keep optional `widths`; pressure never moves a coordinate.

## Units (standing rule from Nathan, 2026-10-12)

The View tab's unit setting (metric by default, or imperial) decides what people read AND what they type. Every length a tool shows goes through `formatLength` and every length a tool asks for uses `apps/web/src/components/LengthField.svelte` (parser: `parseLength` in `lib/units.ts`, which also accepts an explicit unit such as `30 cm` or `5'6"`). Never add a bare number input for a distance. Fields hold metres internally; the stored cave and DXF export stay metric. Check the parser with `npm run test:units` in `apps/web`.

## Every panel that can be edited has its own Undo and Redo (standing rule from Nathan, 2026-10-12)

A panel that can be drawn on or otherwise edited (Map, Profile, Cross Section, and any future one: Shaped Lines, Callout, sheets, ...) keeps its own history and must never undo another panel's work. In the engine an edit is recorded with `record_edit(scope, ...)` where `scope` is the panel (`Scope` in `apps/web/src/lib/engine.ts`: add the new panel's name there and in `cave-wasm`); in the panel's toolbar, or in its contextual ribbon tab (the Map's is the Edit group of `components/tabs/map-tab.ts`), put `<PanelUndo scope="..." label="..." />` (`apps/web/src/components/PanelUndo.svelte`) and handle Ctrl/Cmd+Z and Shift+Ctrl/Cmd+Z in its keydown with `engine.undo(scope)` / `engine.redo(scope)`. Never call undo or redo without a scope.

## Settings of a running command go in the contextual ribbon tab (standing rule from Nathan, 2026-10-12)

When a command is running the ribbon shows a tab for it with its common options. Define a command's options in `apps/web/src/lib/commands.ts` (`optionsFor`), read them with `option(id, default)` from `lib/cave.svelte.ts`, and never add per-panel buttons for them. Give the tab a Done path too (the Done button, and Escape).

## The ribbon has one fixed height (standing rule from Nathan, 2026-10-12)

The ribbon never changes height, whatever tab or contextual tab is showing, so the panels below it never move. `--ribbon-h` (the bar), `--ribbon-body` (a group's controls) and `--ribbon-name` (a group's name) in `apps/web/src/app.css` set it, and everything inside is sized from them: the bar clips, each group fills its height, a button is `calc(var(--ribbon-body) - 1px)` tall. New ribbon content (a group, a custom component, a contextual tab) must fit inside `--ribbon-body` (two short rows of controls at most) and use these variables; never rely on content to set the ribbon's height.


## Every setting of every object is in the property registry (standing rule from Nathan, 2026-11-25)

A setting a person can change on a thing in the cave (a station, a leg or splay, a drawn line, area, symbol, text or leader, and any object added later) is a property in `apps/web/src/lib/property-defs.ts`, classified by group (`GROUPS` in `lib/properties.ts`) and by the kinds of object it `applies` to. Never build a setting only into a kind's own panel. The registry is what lets any selection of any objects show the settings they share (a value they hold alike is shown, one they differ in reads VARIOUS, a change goes to all of them), so a setting left out of it cannot be bulk-edited. The phone's properties panel (`PhoneObjectSettings` > `CommonProps`) is drawn from the registry only. To add a setting: add a `Prop` (read, write, `applies`, control, group), add a case to `tests/properties.check.ts` when its logic is new, and it shows up everywhere. A new kind of object: add its subject type to `loadSubjects` and its properties to `PROPERTIES` in the same change. Known gaps to close: the leader Add/Remove arrow actions stay actions (single-object, not settings). The desktop ribbon draws every picked station, leg, splay and drawn object from the registry in one layout (`components/PickWhat.svelte`, `RegistryGroup.svelte`, `PickActions.svelte`; which groups and actions apply is `lib/ribbon-groups.ts`, spec `docs/superpowers/specs/2026-12-13-ribbon-registry-design.md`): never build a kind's own ribbon panel again. A setting that wants a button rather than a tick box or list says so in the registry (`look`, `face`). The phone's `PhoneObjectSettings` draws a picked station, leg, splay, photo, clip or voice note the same way (`PickWhat` in its header, `CommonProps` below); only things with a tab of their own (`lib/inspectors.ts`: measurements) keep one. Media (spec `docs/superpowers/specs/2026-12-14-media-registry-design.md`): Trip, Time, Heading, Tilt, In, Out, Poster, Mute, Length and Depth are in `lib/media-props.ts` (engine-free, `tests/media.check.ts`); a setting that several picked things should change by an amount rather than to one value has `shift` and `several` ("Shift all by", "Turn all by"); a value that must be asked for first has `gate` ("Type one…"); a note about the pick has `hint`. A picked clip's or voice note's player is `components/MediaPlayer.svelte` on one playhead (`lib/media-play.svelte.ts`); a ribbon group with `keep: true` (the Clip and Playback groups) never folds.

Stations, shots and drawn things (spec `docs/superpowers/specs/2026-12-14-survey-drawn-registry-design.md`): a station's Name, Status, Who has it, Team note and read-only Fixed E / N / elev. (`lib/station-props.ts`), a shot's Left out of length, No bearing recorded, Class and read-only Kind, Decl. and Sweep (`lib/shot-props.ts`), a symbol's Symbol and a line's All stretches (`lib/line-props.ts`), and ONE Trip for shots, drawn things, photos, clips and voice notes (`lib/trip-prop.ts`) are registry properties, all engine-free and checked in `tests/properties.check.ts`. A setting only one thing at a time may take says `one: true` (`commonProps` leaves it out when several are picked); one thing that holds some of each reads `MIXED` and shows VARIOUS. The picked station's rename is its own door (`rename_station`: one step in `stations`, a taken name refused in words; the Notebook keeps its own); Status and Who are written one field at a time (`cave_draw::set_station_field`); a shot moved to another trip keeps its length in metres and its true bearing (`cave_notebook::move_shot_to_trip`); No bearing recorded is refused where it would place a shot due north. A Map line over two levels gets Other level in Actions (`lib/line-level.ts`, the same function as the toast after drawing).

Map Style (spec `docs/superpowers/specs/2026-12-22-map-style-design.md`): how lines, areas, symbols and words look on a sheet is kept in the op log, as `style.*` Settings for the paper, preset and each kind (`cave_draw::map_style`) and as an item's own `FeatureColor`, `FeatureWeight` (paper mm), `FeatureOpacity`, `FeatureMask` and `FeatureMaskScale`; `cave_style` resolves it (presets, `Overrides`). Since layers each kind's style is its default layer's look, and a drawn thing's look is resolved by layer: its own look, else a viewframe's override (sheets), else its layer's (`cave_layers::thing_look`, `lib/layer-looks.ts`). It is desktop-only (sheets are made on the desktop; phones do not make sheets and the phone interface is set): sheets always draw it (`looks(_, true)` in `lib/ink.ts`); the working views (Map, Profile, Cross Section) read it ONLY through the device's Layer looks switch (below), and otherwise draw each kind's built-in look (the palette's `base` field) in the app theme. Never make a working view read the cave's style any other way. The Sheet panel's contextual tab has the Style group (`components/MapStyleGroup.svelte`); each kind's look is its layer's, set in the Layers panel or on a picked layer (registry subject `layer`, `lib/layer-props.ts`), never a Kind group again. A line, symbol or word is picked on the sheet itself (`lib/sheet-hit.ts`, `lib/sheet-pick.svelte.ts`, pick kind `sheetlines`); the registry's Look properties apply only to subjects with `source: 'sheet'`, and their edits undo in `sheets`. Masks behind symbols and words are drawn on sheets only (`lib/mask.ts`). A person's own presets are `cavecad.styles`, synced with the account (server pref key `styles`). Sheet tools (specs `2026-12-23-sheet-passage-design.md`, `-sheet-layout-design.md`, `-sheet-words-ink-design.md`): the sheet look is more `style.*` Settings, `style.fill.*` (none/flat/depth/height, colour, opacity, darker near walls), `style.texture`, `style.overlap.*` (gap, dashed, shadow, covers, light, soft) and `style.ink.*` (hand ink on sheets; the device's Ink style keeps the working views only), the page look `style.page.*` (title, north, bar styles), and kind parts for words (font, italic, case, spacing, size) and line taper (open lines only); fill, overlap, texture, sheet, page and ink are reserved kind names. `cave_scene::sheet_passage` gives sheets (only) the floor in plan as triangles (`tri_under`, `tri_covers`: the upper side of a crossing) and the survey walls split over/under. Furniture pieces `key` and `legend` join title, bar and north; on a stored sheet they go on and off through one door, `sheet_set_piece`. Frames may show `profile:<run>` or `inset`. The `name` kind (Passage name, Draw tab) is drawn content, map view only: drawn in the working Map in the app's ordinary text look, never Map Style, and on sheets by Map Style. Copy look (`copy_item_look`) undoes in `sheets`, Use for layer (`item_look_to_layer`: the item's look onto its layer and the item's own parts cleared, one edit) is one step in `layers`, the item's reset included.

Trips, trip members and scan pages (spec `docs/superpowers/specs/2026-12-14-trips-scans-registry-design.md`) are registry subjects `trip`, `member` (id `<trip>\t<caver>`) and `scanpage` (its path, piece mark stripped): a trip's Name, Date, Instruments, Decl., Team, Prefix, Start station and read-only Unit, Tape, Decl. from, Order, Shots, Length, and a member's Role (`lib/trip-props.ts`); a page's Complete, Hidden, Trips and read-only Placed, Matches, Drift, and a placement's Fit and look, shared with a placed scan (`lib/scan-props.ts`; `ScanTab` is gone). They are picked only among their own kind (`lib/pick-run.ts`): the Notebook's trip chip and list, the Survey's trip name, the Cave Shelf's trip rows, a team chip (a member), the Scans list. `Prop` can now say `writeMany` (one engine call for all), `total` (several read-only rows summed), `warn` (⚠), `done` (words after a change), `team` and `has`/`tick` (controls `team`, `multi`; also `date`). A panel's own field writes through the same property with `writeById` / `tickById` (`lib/property-defs.ts`): never call the engine setter beside the registry for a setting it holds. Trip and member edits go to the `notebook` history, scan pages to `scans`; a typed declination is recorded as `user`.

Viewframes, section grids, sheets and the rock halo (spec `docs/superpowers/specs/2026-12-14-sheets-frames-registry-design.md`): a viewframe's Scale, 1:N, Twist, Lock, Label and eight Shows buttons (each switches VP Show on its family's default layers, `cave_layers::frame_families`; a section cell: Lock, LRUD ticks, Station mark, read-only Scale, Twist, Grid), a section grid's Which, Trip, Paper, Scale, Portrait and cell extras, a stored sheet's Name, Paper and Portrait, and ONE property per title block field for sheets and grids are registry properties (`lib/sheet-props.ts`; a typed scale is `parseScale` in `lib/sheet-scale.ts`); the rock halo's Show, Distance and Fade are `lib/halo-props.ts`. Frames are Shift-clicked in the Sheet panel; the panel's list picks sheets and grids; frames, sheets and grids are picked only with their own kind. A setting may be greyed for a reason (`disabled`: greyed when every picked thing gives one), kept under its group's All fields… on the desktop (`more`), show what an empty text field follows (`placeholder`: a linked title field shows the notebook's words), and offer choices that follow the pick (`options(subjects)`: an unlisted scale as "1:N (custom)"). Every sheet change is one Rust door that reads the sheet fresh and changes one thing (`cave-wasm/src/sheets.rs`: `sheet_set_frame`, `sheet_set`, `sheet_set_title`, `sheet_grid_set_title`, `sheet_remove_frames`, `sheet_grid_set`, `sheet_remove_group`; the rules in `cave_sheet::sheetset`), one step in `sheets`; sheet JSON carries keys a newer version wrote (`extra`). The title block, scale bar and north arrow are drawn over the map (no reserved band); `sheet_unband` grows an old banded sheet's main frame to the whole box once, off the undo history. The halo is three Settings (`halo`, `halo-reach`, `halo-fade`, `cave_draw::halo`), one step in `settings`; the first open of an editable cave with none copies the device's old values in once (`halo_adopt`, on no history). The Sheet panel's quick sheet stays a device setting.

## Layers (Nathan, 2026-12-23)

Every thing in a cave is on one layer, and the layer decides whether it shows, is locked, prints and how it looks, in the Map, Profile, Cross Section and on sheets alike (spec `docs/superpowers/specs/2026-12-23-layers-design.md`, AutoCAD's Layer Properties Manager and the old app's Layer Manager). **Plan, Profile and Section drawings are on separate layers** (Nathan, 2026-12-23: "for layers, Sections, Profiles and Plan linework need to be separate"): every drawn kind (lines, areas, symbols, words) has a Plan, a Profile and a Sections default layer; a drawn thing's view is what it is (`FeatureView` map / profile / section; `Symbol` and `Text` entities are plan: `cave_layers::plane_of`, `Plane`), and a profile or section kind is its key behind the view (`profile|wall`, so `layer|profile|wall`; plan keeps `layer|wall`). Survey and media layers stay one shared set. The group says the view: a row reads "Wall" under Plan / Profile / Sections, and its full name ("Profile wall", `full` on rows and move targets) everywhere else (pickers, menus, the Layer setting, Layer of picked, status words; a sheet legend only once it mixes views, else short names). A layer of your own belongs to one view (`LayerPlane`); moves stay within the thing's view; every drawn default layer (Plan included) keeps a look set on it as its own `Layer*` parts over its kind's shared base (preset and `style.<kind>.*`), so a look set in one view never reaches another; survey layers keep `style.<kind>.*`. Viewframes reach the layers of the view they show (plan frames and insets: plan; `profile:<run>`: profile; section cells: sections). The rules are `crates/cave-layers` (wasm32-safe): the catalogue of kinds (`catalogue`: one default layer per palette key, per symbol family `symfam-<family>` and per media kind, drawn kinds once per view, filed in default groups Plan / Profile / Sections › Passage, Floor, Water, Formations, Geology, Notes, Symbols, then Control, Scans & media), each thing's effective layer (its own `FeatureLayer` / `SymbolLayer` / `TextLayer` while that layer is live, else its kind's default; survey and media things stay on their fixed layer), groups, states with `.cavelayers` export / import, isolate, trips and trips-on-a-layer, looks, and what sheet frames ask (`frames`: Shows families, old `hidden` kinds, Plot). Derived ids are the same on every device (`layer|<kind>` through `default_layer_id`, `group_id`, `group_member_id`, `trip_layer_id`) and are only ever `Set`, never created or removed; your own layers, groups and states have random ids. Decisions (Nathan, 2026-12-23): show/hide and lock are part of the cave, not a person's settings, so everyone editing sees the same; a layer is listed only while something in the cave is on it; there is NO current layer (every tool draws on its kind's default layer, the registry's Layer setting `drawn.layer` or a shortcut's Layer option moves things); one Show switch (no separate Freeze; the Freeze function hides the picked things' layers, Thaw all shows every layer and trip); Plot never changes what shows (left out only when a sheet is printed or exported); hiding a layer hides drawings only and never reshapes the passage tube, Smooth passage or void (those follow trips alone); Layers is a regular panel; legacy support is not a concern, so a device's old `hide.<type>` switches are not adopted. Locked = drawn at half strength, snappable, never picked, selected, erased or carried on (still a Trim edge). Every layer edit is one step in undo scope `layers` (moving things: the scope of the panel they were picked in). Doors: `cave-wasm/src/layers.rs`. Web: the panel `panels/LayersPanel.svelte` (filter, table with groups, Trips section, VP columns with an active viewframe, rows driven by the keyboard), its contextual tab `components/tabs/layers-tab.ts` / `LayersTab.svelte` (Edit, New, States, Isolate, Show, Viewframe, Filter) and the Home tab's Layers group (Layers, Layer of picked, Isolate, Unisolate, Hide); store `lib/layers.svelte.ts`, pure logic `lib/layers-view.ts` (`tests/layers.check.ts`). The registry has subject `layer` (a row picked in the panel, every look part: `lib/layer-props.ts`) and the drawn things' `drawn.layer`. The Map's Show list is gone: what shows kind by kind and trip by trip is the Layers panel's (the phone's Map menu switches the same layers in the cave). The survey timeline's held-back trips are a transient view filter (`filter.hiddenTrips` in `lib/cave.svelte.ts`), never stored. Viewframe overrides (VP Show, colour, weight, linetype, transparency per layer; whole trips and trips on a layer) are in the sheet JSON (`layers`, `trips` on a frame, rules in `cave_sheet::sheetset`, `lib/frame-layers.ts`): a shape this version cannot read is carried (`Lenient`, and `~carried` beside the overrides), a layer hidden for the whole cave shows in no frame, and "Hide in all viewframes except current" and "Remove viewport overrides › In all viewframes" reach every sheet of the cave as one step (Nathan: "Every sheet"). An edit undoes in the panel where it was made: viewframe overrides changed from the Layers panel or tab undo in `layers` (`sheet_set_frame_in`, `sheet_hide_except`, `sheet_remove_overrides` take the scope), the Sheet panel's own frame edits in `sheets`. Layer looks (device setting `layerLooks`, off by default; Look group of the Map, Profile and Cross Section tabs and Settings > Display): on, the working views draw each thing in its layer's look, near-black ink in the theme's text colour on a dark view. To add a kind of drawn thing: it gets a default layer per view from its palette key; give it a catalogue row so it is filed in the right group of every view.

## Aliases and shortcuts (Nathan, 2026-12-07)

Every function a person can run is in the function catalogue (`apps/web/src/lib/function-catalog.ts`, provisional home: the drawing functions and their options are to move into the Rust engine) with a permanent id and the options a shortcut may preset; how each runs is `lib/run-function.ts`. A shortcut (`lib/aliases.ts`) is a function, optional preset options ("Line with Type = Wall") and what runs it: typed letters, a key combination, or both. Typed letters show beside the cursor like AutoCAD's Dynamic Input (`components/DynamicInput.svelte`): Enter or Space runs, and with nothing typed and no tool running they repeat the last function. Only the person's changes from the shipped set (`DEFAULTS`) are kept, under `cavecad.aliases`, which follows the account; a function or option a version does not know is carried, never dropped. A function that acts on a selection (Join, Freeze, Copy, Delete) is listed in `NEEDS` (`lib/run-function.ts`): run with nothing it can act on, it waits (`lib/pending.svelte.ts`), clicks add to the selection, and Enter or Space carries it out; with objects already selected it runs at once. A new function: add it to the catalogue and to `RUN`, and give it a default alias if it deserves one; never give a button a key of its own in a panel. The window is View > Aliases (`components/AliasEditor.svelte`). Checks: `npm run test:aliases`, `npm run test:join`.

## Grips (Nathan, 2026-12-07)

A selected line shows grips the way AutoCAD shows a polyline's: a square on each fit point and a flat wide bar on each stretch between; resting the pointer on one opens its menu (Stretch, Extend, Add vertex, Remove vertex). It is three small registries, so more can be plugged in without touching the views: glyph shapes (`apps/web/src/lib/grip-glyphs.ts`, `registerGlyph`), kinds of grip and where they sit (`lib/grips.ts`, `registerGripKind`), and menu actions (`registerGripAction`). The Map (`viewport/cave-view.ts`) and the flat panes (`lib/line-editor.ts`) only ask `gripsOf`, `gripAt`, `gripItems` and `startAction`; the menu is `lib/grip-menu.svelte.ts` and `components/GripMenu.svelte`. Never draw or hit-test a grip by hand in a view. Check: `npm run test:grips`. A stretch of a line can be straight instead of curved (the bar's Make straight / Make curved): `Field::FeatureStraight` holds one `0` or `1` per fit point (`1`: the stretch leaving that point is straight). Everything that turns fit points into a curve must honour it: `cave_geom::spline::smooth_mixed` with `straight_flags` in Rust, `smooth(..., straight)` in `apps/web/src/lib/spline.ts`; never call plain `smooth` on a stroke that has the field. Flags travel with the points: an edit that changes how many points a line has either sets them again in the same edit (`engine.commitLine`) or `edit_stroke` clears them, so stale flags never land on other stretches (the eraser, Trim, Join and a refit clear them). The in-cave sketchpad's own strokes do not have it yet.


## Interface rules (Nathan, 2026-12-14)

- **No always-visible helper or instruction text.** No tips under lists, "Click … for …" lines, paragraphs under switches or empty-state essays. Where a control is not obvious, fix the control: a clearer name or a lucide icon, an empty state that is itself the action button, a `title` tooltip on the desktop (never the only way to learn something essential), the panel's ? Handbook link. Status that needs action ("2 to check", errors, warnings) and data labels stay.
- **Flat line icons (lucide, `@lucide/svelte`) only.** No emoji or text glyphs as icons (▶ ⚠ ★ ✓ ▸ ▾ ‹ › ⋯ × and the like). Reactions people send each other (presence emoji, `lib/presence.svelte.ts`) are messages, not icons, and stay. A menu switch is `checked` on its `MenuEntry`, drawn with a tick icon.

- **Sharp corners, and tabs that join what they open** (Nathan, 2026-12-31). Controls have square corners: buttons, fields,
  menus, chips, switches, sheets, windows (no `border-radius`; the phone's `--p-radius` goes to 0 as its screens are redone).
  Only round things stay round: a person's avatar, the X1's connection button beside it, status dots. A choice between views
  of one canvas (Plan, Profile, Section) is a row of rectangular tabs, never buttons: full height of the bar, the open tab in
  the canvas's own colour with no line between them (`.views` in `components/PadCave.svelte`).

- **Questions go through `ask`** (`apps/web/src/lib/ask.ts`), always awaited: never call `confirm`. In the desktop app Tauri's dialog plugin makes `window.confirm` give a promise, so `if (confirm(...))` is always yes and the thing is done before the person answers. `npm run test:ask` holds this.

## Active panel tabs (Nathan, 2026-12-23)

A panel's settings live in its contextual ribbon tab: `tab` on its entry in `PANELS` (`lib/workspace.svelte.ts`), groups
in `components/tabs/`. The tab shows while the panel is the active panel (last clicked into) and comes to the front then;
leaving goes back to the tab you were on (`lib/panel-tabs.ts`). Contextual tabs: command, pick, active panel. A panel
keeps only what you need with your hands in it (undo, what it shows, previous / next, fit, find). Never give one panel a
fixed ribbon tab, and never open a panel because a tab or group was shown. On the phone (no ribbon) a panel keeps its own
controls. Spec `docs/superpowers/specs/2026-12-23-panel-tabs-design.md`.

## No panel opens another (standing rule from Nathan, 2026-12-31)

A panel never opens another panel or brings it to the front, and nothing (a new cave, a new trip, a pick, an import)
rearranges the panels by itself. Where panels go is the person's own choice, kept in View > Saved layouts. A panel opens
only when the person asks for that panel (its button, a menu item or mark that names it, a saved layout) or starts a
command that can only be done in it (Pick entrance on the Map). A pick may turn
panels that are already open (the Cross Section turns to the picked station), never open them. Every caller of `showPanel`
is listed with its reason in `tests/panels-stay-put.check.ts` (`npm run test:panelsstayput`), which fails on a new one.
The tutorial is the one exception: it uses its own arrangement and puts the person's back.

## Desktop look and the Cave Shelf (Nathan, 2026-12-31)

The desktop's look (spec `docs/superpowers/specs/2026-12-31-desktop-look-design.md`) hangs on classes `App.svelte` puts on `<html>`: `desk` (the docked layout), `roomy` and `nowords` (Settings > Display: Size, Button text). Sizes are tokens on `:root.desk` in `app.css` (`--row`, `--fs`, `--small`, `--sq` ...); shared shapes are in `desk.css` (`strip`, `menu-rows`, `dwin`), the ribbon in `ribbon.css`, the shelf in `shelf.css`. The phone and the in-cave screen must not change with it: write `border-radius: var(--sq, 6px)` and `font-size: var(--small, 11px)`, where the fallback is theirs. `docs/prototypes/tools/desktop-look/guard.mjs` photographs both for comparing.

The Cave Shelf's window is laid out as CaveStudio's shelf: caves as tabs down the left, All caves or one cave's page beside them, and a bar at the foot that acts on what is picked. Its pictures are drawn from `lines` in the cave's summary (`crates/cave-shelf`; derived, whole decimetres from the cave's own corner), from the side when a cave is deeper than it is wide. Groups of caves are the person's own (`lib/cave-groups.ts`, `cavecad.cavegroups`, server pref key `cavegroups`): never written in a cave. `CaveShelf embedded` is the phone's list and keeps its own look.

## Mock up the interface before building it (standing rule from Nathan, 2026-12-11)

Before writing much code for a feature that adds or changes interface, make a mockup of it and have Nathan review the workflow: phone and desktop where both apply, drawn with the app's real tokens and layouts (ribbon tabs and groups, phone sheets, the user popup). Put it in `docs/prototypes/<feature>-mockup.html`, serve that folder locally (`python3 -m http.server` in `docs/prototypes`) and open it in the browser. For anything that moves over time (video, playback overlays, sweeps, a recording flow), make it an animated demo with Play/Pause and a scrubber, not still frames. End the page with its open refinement questions, and always ask those same questions in chat as well (never leave them only on the page; "keep as shown" does not answer them). Fold his answers into the spec and plan before executing them.
