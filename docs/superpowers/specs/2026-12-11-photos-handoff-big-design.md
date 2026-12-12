# Station photos, phone-desktop sync, trips and cavers, and the BIG page

Date: 2026-12-11. Status: design approved by Nathan in chat, spec awaiting his review.

## Why

A free user's field data is stuck on the phone. Server caves (members only) are the only way a cave moves between
devices today; a free user's phone can hand over only a DXF or a station CSV (`apps/web/src/lib/phone-export.ts`).
There is also no way to take a photo in the cave and tie it to a station. And the app has nowhere to point people to
the Bloomington Indiana Grotto (BIG), which supports CaveCAD's development.

## Product decisions (Nathan, 2026-12-11)

- **Sync by file first, Wi-Fi sync later.** Step one is a sync file that works anywhere. Same-Wi-Fi sync with a QR pairing
  comes after, in its own spec, on the same merge.
- **Two-way.** Phone and desktop both send and both bring in. Either side merges the other's work in.
- **It is sync, never a copy.** Labels: Sync to desktop / Sync from desktop (phone), Sync to phone / Sync from phone
  (desktop). Bringing a sync file in never makes a second cave.
- **Several teams, one cave.** Several phones may sync into one cave in one session (different teams); the result is
  the same whatever order they arrive in.
- **Trips and teams can be set up on the phone or the desktop**, with a station prefix per trip so teams never hand out
  the same station names.
- **The cave keeps a list of the cavers who worked on it.** Typing a team member suggests known names: this cave's
  cavers first, then cavers from the other caves on this device.
- **The whole cave travels.** One handoff carries the cave file and every file beside it (scans, photos, LiDAR shots).
- **Photos tie to the current station** (where the surveyor stands) and can be moved to another station later.
- **A photo keeps a caption and the camera's direction** (heading and tilt), when the phone can measure them.
- **Photos show in a Photos panel and as markers on the Map.**
- **A BIG tab in the user popup**, with the grotto's logo at the very top, a short blurb and three links: Donate,
  Grotto website, National Speleological Society. No footer text. Its content lives in one data file so it can grow.
- **Replay tutorial moves into the Options tab** (desktop, web, iPad). It leaves the popup's tab list.
- Free users and members get all of this. None of it is a member feature, so the "member features are invisible" rule
  (`2026-11-29-free-tier-and-oplog-design.md` section 5) is not touched, and nothing here mentions member features.

## Order of work

1. Part A, station photos (the handoff then carries them from the start).
2. Part B, sync by file.
3. Part E, trips, teams and cavers (builds on B: teams sync through it).
4. Part D, BIG page and Replay tutorial move (small and independent; may go first if wanted out early).
5. Part C, Wi-Fi QR sync: a later spec.

## Part A: Station photos

### Data

A photo is a new kind of authored object, `Kind::Photo` in `crates/cave-doc/src/field.rs`, with a stable `cave_id::Id`.
Its settings are `set` ops; the cave file needs no change (a new kind is an entity, per the format rules). New fields
are added to the permanent field-name list in `crates/cave-doc/tests`.

| Field | Type | Meaning |
| --- | --- | --- |
| `PhotoPath` | Text | The file inside the package: `images/<photo id>.jpg` (or `.png`, `.heic`: the extension of the file taken). |
| `PhotoStation` | Ref | The station the photo is tied to, by id. |
| `PhotoStationLabel` | Text | Set only when the photo was taken before its station existed (the surveyor typed a name, no leg yet). |
| `PhotoCaption` | Text | Optional. |
| `PhotoHeading` | Number | Degrees, magnetic, as the phone measured it. `None` when not measured. |
| `PhotoTilt` | Number | Degrees above (+) or below (-) level. `None` when not measured. |
| `PhotoTakenAt` | Text | When it was taken (ISO 8601, from the phone or the file's EXIF). Display only: never orders anything. |

Station matching follows the LiDAR rule (`crates/cave-lidar/src/lib.rs`): a photo with `PhotoStation` is matched by
that id only. A photo that has only `PhotoStationLabel` is matched by label (`label_key`: case and spaces ignored,
first station in survey order wins a tie), and that match is derived each time, never written back, so the photo lands
as soon as the station exists. Moving a photo to another station sets `PhotoStation` and clears `PhotoStationLabel`.

The heading shown to people is the stored magnetic heading plus the trip's declination, worked out when shown. A
photo at a pitch shows its tilt and no invented bearing when the heading is `None`.

The rules (match, display heading) go in a small new core crate, `crates/cave-photo` (wasm32-safe, no file or clock
access), with its doors in `cave-wasm`. It is added to the wasm32 build line in `CLAUDE.md`.

### The picture file

- Never stored in the cave file. It is a file in the package's `images/` folder (`cave-folder`'s `IMAGES`), recorded
  with size and SHA-256 in `asset_checks` when added and checked when read (`cave_oplog::check_asset`).
- Missing or changed is a status, not damage: the panel and the map show a placeholder and name the file.
- The original is kept as taken. Largest file: 25 MB, the same as a scan page (`MAX_PAGE_BYTES`).

### Where files live

- **Local caves (every free user's, and a member's cave with no room):** the browser's local page store
  (`lib/local-pages.ts`, `local-pages-idb.ts`) is widened from scan pages to any package file: the key stays
  `(cave, path)`, photos are kept under `images/` paths beside the scan pages, and `cleanPath` keeps refusing a path
  that climbs out. The store's per-cave soft cap
  (`MAX_TOTAL_BYTES`) covers photos too. `mergeAction` (add, same, replace) is reused as is.
- **Desktop with a cave folder:** photos are written into `<cave>/images/` through the existing desktop file commands.
- **Server caves (members):** photos upload and download the way scan pages do.

### Taking a photo (phone)

Mockup (approved as shown, 2026-12-11): `docs/prototypes/photos-mockup.html`.

- A **Photo** button in the bottom action strip of the Survey screen (beside Shot, Splay, More), and on the Sketch
  screen. It opens the phone's own camera
  (`<input type="file" accept="image/*" capture="environment">`); a second choice picks an existing photo.
- The photo attaches to the session's standing station (`cave_session::rules::standing`). If that station has no
  entity yet, the photo keeps its label (`PhotoStationLabel`).
- Heading and tilt are read from the device's orientation sensors at the moment the shutter screen opens, when the
  platform allows it (iOS asks for permission once). No sensor, no permission: both stay `None`.
- The photo is saved as soon as it is taken. Then a sheet **Photo at <station>** shows the picture, an optional
  caption, the station (changeable) and the heading line ("Facing 216° true (212° magnetic + 4.2°) · tilt +5°").
  **Retake** replaces the picture on the same photo; **Done** goes back to surveying.
- One undo step in the panel that took it (`record_edit` with that panel's scope).

### Adding a photo (desktop)

Photos panel > Add photos: pick files, attached to the selected station. Drag and drop onto the panel does the same.

### Viewing and editing

- A new dockable **Photos** panel (`PANELS` in `lib/workspace.svelte.ts`).
  It lists the selected station's photos, or every photo grouped by station when nothing is selected. On the phone it
  is a view in the Notebook tab (Shots, Photos, Cavers), grouped by station ("A4 · 3 photos"). Tap a photo for a
  full view: swipe between the station's photos ("1 of 3"), with caption, station, heading and tilt, date, and who
  took it, plus Edit, Move to station and Remove.
- **Who took it** is the person behind the op that added the photo (the file's people table), shown by name; it is
  not a stored field.
- Caption and station are properties in `lib/property-defs.ts`, so several photos can be edited at once and the phone's
  properties panel shows them without extra code. Photo is added to `loadSubjects` and `PROPERTIES` in the same change.
- The Photos panel has its own Undo and Redo (`Scope` gains `photos`; `<PanelUndo scope="photos" ...>`).
- **Map markers:** a small camera marker beside each station that has photos, with the count when more than one;
  clicking it selects the station and shows the Photos panel. The selected photo's direction is drawn as a dashed line
  from its station when it has a heading (none for a photo without one). A toggle in the Map menu's survey group hides the markers (markers only, as with stations).
- **Removing a photo** removes the entity (a `remove` op). The file stays in the package until the cave is tidied, so
  undo brings the photo back whole.

### Free-tier note

`cannotAdd()` in `lib/cave-pages.svelte.ts` already lets local caves keep files. Photos follow the same rules, including
the sample-cave case ("Start or open your own cave, then add them").

## Part B: Sync between phone and desktop

Mockup: `docs/prototypes/handoff-mockup.html`. It is sync, never a copy (Nathan, 2026-12-11): a sync file is merged
into the one cave it belongs to, files already kept are skipped, and no second cave is made. User-facing text never
calls it a copy.

### Sync to desktop / Sync to phone (send)

- Phone: Settings > Cave > **Sync to desktop**. Desktop and web: **Sync to phone…**, a button of its own in the Home
  tab's File group (`components/Ribbon.svelte`), beside **Sync from phone…**. Export > Whole project is unchanged.
- Builds one sync file (a zip): the `.cavecad` file, every package file this device holds for the cave (`scans/`, `images/`,
  `lidar/`, ...), and `handoff.json`:

  ```json
  { "handoff": 1, "cave_id": "…", "cave_name": "Pitfall Cave", "from_device": "Nathan's iPhone",
    "files": [ { "path": "images/….jpg", "size": 1234567, "sha256": "…" } ] }
  ```

- It reuses the Project export zip code (`lib/files.ts`) without the DXF. File name: `<Cave name> sync (from <device>).zip`.
- Phone: handed to the share sheet (`lib/deliver-file.ts`: AirDrop, Files, Mail, USB). Desktop: a Save dialog.
- A cave that has never been written to a file (no `cave_id`) is written first, so it has one.

### Sync from desktop / Sync from phone (bring in)

- Phone: Settings > Cave > **Sync from desktop** (the phone's file picker). Desktop and web: **Sync from phone…** in the
  Home tab's File group, and dropping the sync file onto the window.
- The zip is read; the `.cavecad` inside is opened (`container::unpack` mends a damaged one as it reads).
- **Its `cave_id` matches a cave on the shelf:** that cave opens and the sync file's ops are merged (`merge_image` /
  `filelog::merge`): every op either side has is kept, ops commute, nothing is lost. Then each listed file is checked
  against this device's store: missing ones are added; the same path with the same hash is skipped; the same path with
  a different hash keeps both, the incoming one renamed `name (from <device>).ext`, and the photo or scan entries that
  pointed at it are left alone (the person chooses which to use).
- **No cave on the shelf has that id:** it becomes a new cave on the shelf, with its files.
- **The zip has no `handoff.json`** (an ordinary Project export): treated the same, using the
  `.cavecad`'s own `cave_id`; files are added by path.
- Afterwards one line says what came in: "Synced: 42 new changes and 3 photos from Nathan's iPhone", or "Already in
  sync". A cave new to this device: "Added Fingerprint Cave to your caves with 3 photos from Nathan's iPhone".
- **Desktop app only:** after a sync that went through, it offers once to delete the sync file (Delete / Keep), so the
  file is not left taking space. The phone's result line ends "You can delete the sync file in Files."
- Each sync carries the whole package; the receiver skips what it has. Sending only what is new since the last sync
  is a later step.
- **Open** (the existing file picker) does the same when it is given a zip whose cave is already on the shelf, so a
  second cave is never made by accident.

### Errors

- A newer format than this app reads: refused with the reason Open already gives.
- A damaged zip that cannot be mended: nothing is changed; the message names the file.
- A file listed in `handoff.json` but missing from the zip, or whose hash does not match: the ops still merge; the
  file is skipped and named in the result line. Nothing unproven is written (the repair rule).
- The store is full (`MAX_TOTAL_BYTES` or the browser's quota): the ops still merge; the files that did not fit are
  named, using `storageMessage`.

### Several teams, one cave

Several phones (different teams) may sync into one desktop cave in one session, and phones may sync with each other.

- **What makes it safe (exists today):** every device edits under its own random editor id (`install` in
  `crates/cave-wasm/src/lib.rs`), so no two devices stamp an op the same; ops commute, so the order the teams' sync files
  arrive in does not change the result; undo reverses only this device's own edits (`History`).
- **Repeats and old files are harmless:** bringing in a sync file already brought in, or an older one from the same
  team, changes nothing ("Already in sync").
- **Every team starts from the same cave.** Before the trip, the desktop syncs the cave to each team's phone. A cave a
  phone started on its own has another cave id and is refused with the different-cave message.
- **Clashes are shown, not hidden.** After a sync, problems the merge can leave are listed with `cave_doc::validate`
  (exposed through a `cave-wasm` door): two stations sharing a label (`DuplicateLabel`), or a reference to something
  another team deleted (`DanglingReference`). The result line adds them ("2 stations share a name: A8") and the
  Stations table marks them. Part E's station prefix keeps name clashes from happening in the first place.
- **The device name** in file names and result lines is the person's name from `lib/me.svelte.ts` plus the device kind
  ("Ana's iPhone"), so two phones of the same model are told apart.

## Part C: Wi-Fi QR sync (later spec)

Same-network sync with no server and no account: the desktop app listens on the local network and shows a QR code
(address, a one-time token, its certificate fingerprint); the phone scans it, the two exchange only the ops each is
missing, then the missing files, using Part B's merge and file rules. iOS will ask for local-network permission. To be
specified after Part B ships.

## Part D: BIG page in the user popup

Mockup: `docs/prototypes/big-page-mockup.html`.

- `apps/web/src/components/UserMenu.svelte` gets a **BIG** tab after Feedback, on desktop, web, iPad and phone.
- The page, top to bottom: the BIG logo (112 px, round, at the very top), the title "Bloomington Indiana Grotto",
  a short blurb, then three buttons:
  1. **Donate to the grotto** (the one primary button): https://www.bloomingtonindianagrotto.com/pay-dues-one-time-payment/
  2. **Grotto website**: https://www.bloomingtonindianagrotto.com/
  3. **National Speleological Society**: https://caves.org/
- Nothing below the buttons.
- All of it (logo file, title, blurb, links) is in one data file, `apps/web/src/lib/big.ts`. A link with an empty
  address is not shown. Later additions (for example a licensed-distributor line once app store listings are live)
  are added there.
- The logo is bundled with the app (`apps/web/src/assets/big-logo.png`, from the grotto's own logo file) so it shows
  offline; the app never loads it from the grotto's site.
- Links open in the system browser: `openUrlNative` (the desktop `open_url` command, https only) in the desktop and
  phone apps, a new tab with `rel="noopener"` on the web. Donations are therefore collected outside the app, which is
  what Apple's App Store rules require of a free app. Google Play's rule on donation links is to be checked before the
  Android listing goes up.
- The blurb's wording is Nathan's to supply; the mockup's text is a placeholder.

### Replay tutorial moves into Options

- The **Replay tutorial** button leaves the popup's tab list and becomes a section at the end of the Options tab: a
  `SettingsSection` registered for the `dock` layout only (`lib/settings-sections.ts`), titled "Tutorial", with one
  button that calls the existing `replayTutorial`.
- The phone is unchanged: it has no Options tab and never showed Replay tutorial.
- The tour step that points at the user popup, if any, is updated to the new place (`lib/tour.svelte.ts`).

## Part E: Trips, teams and cavers

### Cavers in the cave file

- A new kind, `Kind::Caver`: one entity per person who worked on the cave. Fields: `CaverName` (Text, as typed, display
  only) and `CaverNote` (Text, optional). Its id comes from the name with case and spaces ignored
  (`Id::from_name("caver|" + key)`), the way `Pattern` and `Setting` ids come from their names, so two devices that type
  "Ana Ruiz" and "ana ruiz" offline make one caver.
- A new kind, `Kind::TripMember`: one entity per person on a trip. Fields: `MemberTrip` (Ref to the trip), `MemberCaver`
  (Ref to the caver), `MemberRole` (Text, optional: instruments, book, sketch, point, or free text). Its id comes from
  trip and caver, so two devices adding Ana to the same trip agree, and Ana added on one phone and Ben on another are
  both kept. Removing someone from a trip removes that member entity.
- `TripTeam` (free text) stays, unchanged in meaning: survey imports (Compass, Walls, Survex, Therion) fill it as now
  and also make cavers and members from it (split on commas, semicolons and "and"). Exports write the members' names
  when a trip has members, otherwise `TripTeam` as it is.
- Renaming a caver sets `CaverName`; the id does not change. A typo makes a second caver: the Cavers view's **Merge**
  moves every member of one caver onto the other (new member entities, old ones removed) and removes the merged caver.
- New fields go in the permanent field-name list; rules (name key, import split, merge) in a small core crate
  `crates/cave-team` (wasm32-safe), doors in `cave-wasm`.

### The contributors list

A **Cavers** view (desktop: a panel; phone: a view in the Notebook tab, beside Photos) lists everyone who has been on a
trip in this cave, with their trip count and first and last trip dates, plus everyone who edited the cave (the file's
people table, `UserRow`) marked "edited". It is derived each time; nothing extra is stored. Caver name and note are
properties in `lib/property-defs.ts`.

### Typing a team member

- The trip's Team field (phone and desktop) holds names as chips. Typing suggests known cavers:
  1. this cave's cavers, the ones on recent trips first, skipping those already on this trip;
  2. then cavers from the other caves on this device, each with its cave's name in grey.
- Tap or Enter picks one; Enter on a new name makes a new caver in this cave. Picking a name from another cave makes a
  caver in this cave with the same name (and so the same id, if the other cave was ever synced with this one).
- The other caves' names come from a small device-wide index (`lib/caver-index.ts`, in IndexedDB), updated whenever a
  cave is saved on this device; no other cave is opened to read it. Its contents never go into a cave file or a sync
  file unless picked.

### Trip setup

- A **trip sheet** on the phone (Survey > More > Trip > New trip, and Edit trip) and the desktop (the cave shelf's New
  trip, and a trip's properties): name, date, team (the field above), starting station, and **station prefix**.
- With a prefix (say `B`), the next-station suggestion (`suggestNext` in `lib/notebook.ts`) starts at `B1` and counts
  from there, so teams surveying offline from the same tie-in station never hand out the same names. The prefix is a
  trip setting (`TripPrefix`, Text). The phone warns when another trip it knows already uses the prefix.
- A trip can be planned on the desktop before the trip ("Team B, from A7, prefix B") and synced to that team's phone,
  which then picks it; or a team starts or fixes its trip on the phone in the field.

## Tests

- **Rust (`cave-photo`, `cave-doc`):** photo ops merged in either order give the same document (convergence); a photo
  follows its station's id, not its label; a waiting photo lands when its labelled station appears and the first
  station in survey order wins a tie; the display heading adds the trip's declination and a missing heading stays
  missing. The new field names are added to the permanent list.
- **Rust (`cave-team`, `cave-doc`):** caver name key ignores case and spaces; two devices adding the same caver and
  member offline converge to one of each; different members on two devices are both kept; Merge moves members and is
  order-independent; the import split makes the expected cavers.
- **Rust (`cave-wasm`, several devices):** three copies (desktop, Team A, Team B) synced in every order give the same
  cave; bringing a sync file in twice, or an older one, changes nothing; duplicate labels after a merge are reported.
- **Rust (`cave-wasm`):** a handoff round trip: copy A and copy B each edited, B merged into A equals A merged into B;
  a copy of another cave is refused (`NOT_THIS_CAVE`).
- **Web checks:** `local-pages` accepts `images/` paths and keeps refusing unsafe ones; the bring-in file plan (add,
  skip, keep both) for each case; `big.ts` hides a link with no address; property cases for photo caption and station
  in `tests/properties.check.ts`.
- **By hand:** take photos on the phone at stations of Pitfall Cave and Plumbline Pit (a pitch: tilt shown, no
  invented bearing), send the cave to the desktop, edit there, send it back, and check that nothing is lost either
  way and the photos sit at the right stations. Open the BIG tab on desktop and phone and follow each link.
- The standing checks before each commit (`CLAUDE.md`: fmt, clippy, tests, wasm32 build, code index, svelte-check),
  plus the desktop app's checks for any change under `apps/desktop`.
