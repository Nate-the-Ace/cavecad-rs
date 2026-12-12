# Station photos, voice notes, phone-desktop sync, trips and cavers, and the BIG page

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
- **It is sync, never a copy.** Labels: Sync to another device / Sync from another device (phone), Sync to phone /
  Sync from phone (desktop). Bringing a sync file in never makes a second cave.
- **Several teams, one cave.** Several phones may sync into one cave in one session (different teams); the result is
  the same whatever order they arrive in.
- **Trips and teams can be set up on the phone or the desktop**, with a station prefix per trip so teams never hand out
  the same station names.
- **Phones sync with each other in the cave**, with no signal: the sync file goes phone to phone by AirDrop (iPhone)
  or Quick Share (Android). Direct in-app phone-to-phone sync is Part C, later.
- **Voice notes** attach to the standing station like photos. Tap to start and stop by default (hold-to-talk is a
  setting); a title sheet after each note; an on-device transcript only where the hardware can do it, otherwise audio
  only and no transcript offered.
- **The cave keeps a list of the cavers who worked on it.** Typing a team member suggests known names: this cave's
  cavers first, then cavers from the other caves on this device.
- **The whole cave travels.** One handoff carries the cave file and every file beside it (scans, photos, LiDAR shots).
- **Photos tie to the current station** (where the surveyor stands) and can be moved to another station later.
- **A photo keeps a caption and the camera's direction** (heading and tilt), when the phone can measure them.
- **Photos show in a Photos panel and as markers on the Map.**
- **Short video clips** are station photos that move (Nathan, 2026-12-11): up to 30 seconds, 720p, with sound; a phone
  may free a clip's file, after asking, once the clip is known to be on another device.
- **A BIG tab in the user popup**, with the grotto's logo at the very top, a short blurb and three links: Donate,
  Grotto website, National Speleological Society. No footer text. Its content lives in one data file so it can grow.
- **Replay tutorial moves into the Options tab** (desktop, web, iPad). It leaves the popup's tab list.
- Free users and members get all of this. None of it is a member feature, so the "member features are invisible" rule
  (`2026-11-29-free-tier-and-oplog-design.md` section 5) is not touched, and nothing here mentions member features.

## Order of work

1. Part A, station photos (the handoff then carries them from the start).
2. Part F, voice notes (same pattern as photos; sync carries them).
3. Part B, sync by file.
4. Part E, trips, teams and cavers (builds on B: teams sync through it).
5. Part D, BIG page and Replay tutorial move (small and independent; may go first if wanted out early).
6. Part G, depth in clips (after Part A's clips).
7. Part C, direct device-to-device sync: a later spec.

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
- **Who took it** is the trip's photographer (Nathan, 2026-12-11): a photo records the trip it was taken on
  (`PhotoTrip`, a Ref, set from the survey session's trip) and, once Part E is in, the caver who took it (`PhotoBy`,
  a Ref to a caver). At capture `PhotoBy` is the trip member tagged photographer; with several, the one picked last on
  this device for that trip; with none, empty. The after-shot sheet has a **By** picker of the trip's team. Shown as
  "by Ana Ruiz" in the sheet, the full view and the Photos panel. Mockup answers: Photo button in the bottom strip,
  the caption sheet after every shot, back to surveying after each photo.
- Caption and station are properties in `lib/property-defs.ts`, so several photos can be edited at once and the phone's
  properties panel shows them without extra code. Photo is added to `loadSubjects` and `PROPERTIES` in the same change.
- The Photos panel has its own Undo and Redo (`Scope` gains `photos`; `<PanelUndo scope="photos" ...>`).
- **Map markers:** a small camera marker beside each station that has photos, with the count when more than one;
  clicking it selects the station and shows the Photos panel. The selected photo's direction is drawn as a dashed line
  from its station when it has a heading (none for a photo without one). A toggle in the Map menu's survey group hides the markers (markers only, as with stations).
- **Removing a photo** removes the entity (a `remove` op). The file stays in the package until the cave is tidied, so
  undo brings the photo back whole.

### Video clips

Mockup: `docs/prototypes/video-clips-mockup.html`. A clip is a `Kind::Photo` whose file is a video; everything above
applies (button, sheet, station, trip, by, heading and tilt at the start, Photos view, Map mark, panel, sync).

- **Fields:** `PhotoSeconds` (Number, the clip's length; `None` for a still) marks a clip. Its file is
  `images/<photo id>.mp4` (or `.mov`, as recorded). No other new field.
- **Capture:** the Photo button's camera offers Photo and Video. Up to **30 seconds** (stops by itself), **720p**, **with
  sound**. 720p and the 30-second stop need the phone apps' own camera code (a Tauri command on iOS and Android); in the
  plain browser the clip is what the camera records, and one longer than 30 seconds or larger than 100 MB is refused
  with a reason.
- **Direction track (Nathan, 2026-12-11):** while a clip records, the phone samples heading (magnetic) and tilt about
  10 times a second and keeps them beside the clip as `images/<photo id>.track.json` (time, heading, tilt; a few KB),
  a package file checked like the clip. Nothing is baked into the video. On playback a compass strip and a tilt bar
  follow the track, drawn over the clip, showing **true** heading (the trip's declination applied when shown); the
  overlay starts **on** and the person's last choice is kept on that device. While a clip plays in the desktop Photos
  panel, its direction line on the Map sweeps with it. The sheet shows the range ("216°–262° true over the clip").
  A clip with no sensor readings has no track and no overlay.
- **Direction in the views (Nathan, 2026-12-11; mockups `media-direction-views-mockup.html` and
  `media-direction-animated.html`):** a photo or clip shows which way it looks in the Map (heading), the Profile (tilt,
  forward or back along the profile) and the Cross Section (the part across the passage, with ⊙ when it looks mostly
  toward the viewer and ⊗ when mostly away). Each shows a direction line and a field-of-view cone (from the lens width);
  a clip also shows the extent of its whole sweep as a light wedge, and while it plays the line and cone move in all
  three views together. At rest, directions are drawn only for the selected station's photos and clips (camera marks
  show everywhere). Direction marks are for the screen and online interactive maps; they are never printed or put in
  PDF or DXF exports. Drawn in one orange, apart from the survey's blue.
- **Sharing a clip outside CaveCAD** (share sheet, export) asks "With direction drawn in?"; only that shared copy is
  re-encoded with the strip and tilt drawn into the picture. The clip in the cave stays clean.
- **Sound:** kept. Where the device can transcribe on the device itself (Part F's rule), the clip's speech is offered as
  its caption text; otherwise nothing about a transcript is shown.
- **Viewing:** clips sit with the photos, marked "▶ 0:24"; tap to play full screen. The sheet after a clip shows its
  length and size ("0:24 · 38 MB").
- **Space on a phone:** Settings > Cave shows what photos, clips and voice notes take of the cave's room in this
  browser. When a clip is known to be on another device (a sync file from that device listed it with the same hash),
  the phone may offer "Free 230 MB of clips already on another device", **asking first**. A freed clip stays listed and
  shows "On Nathan's Mac" instead of playing; this device remembers it freed the file (kept on the device, not in the
  cave), so later syncs do not bring it back unless the person taps **Keep on this phone again**. A clip never synced
  anywhere is never offered for freeing.

### Free-tier note

`cannotAdd()` in `lib/cave-pages.svelte.ts` already lets local caves keep files. Photos follow the same rules, including
the sample-cave case ("Start or open your own cave, then add them").

## Part B: Sync between phone and desktop

Mockup: `docs/prototypes/handoff-mockup.html`. It is sync, never a copy (Nathan, 2026-12-11): a sync file is merged
into the one cave it belongs to, files already kept are skipped, and no second cave is made. User-facing text never
calls it a copy.

### Sync to desktop / Sync to phone (send)

- Phone: Settings > Cave > **Sync to another device**. Desktop and web: **Sync to phone…**, a button of its own in the Home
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

- Phone: Settings > Cave > **Sync from another device** (the phone's file picker). Desktop and web: **Sync from phone…** in the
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
- Afterwards one line says what came in, with a **Details** link to a short list (new and changed stations, trips,
  photos, voice notes, sketches; skipped files; clashes), derived from the ops the merge applied: "Synced: 42 new changes and 3 photos from Nathan's iPhone", or "Already in
  sync". A cave new to this device: "Added Fingerprint Cave to your caves with 3 photos from Nathan's iPhone".
- **Desktop app only:** after a sync that went through, it offers once to delete the sync file (Delete / Keep), so the
  file is not left taking space.
- A photo, voice note or LiDAR file with the same id but different contents (one copy is damaged): this device's file
  is kept and the skipped one is named in the result line. The phone's result line ends "You can delete the sync file in Files."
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
  phone started on its own has another cave id; it is never merged. It is added as its own cave (Nathan,
  2026-12-12), named "<name> (from <device>)" when a cave of that name is already here, and the result line says
  why. The desktop and web app can then bring that cave into the real one ("Bringing one cave into another" below).
- **Clashes are shown, not hidden.** After a sync, problems the merge can leave are listed with `cave_doc::validate`
  (exposed through a `cave-wasm` door): two stations sharing a label (`DuplicateLabel`), or a reference to something
  another team deleted (`DanglingReference`). The result line adds them ("2 stations share a name: A8") and the
  Stations table marks them. Part E's station prefix keeps name clashes from happening in the first place.
- **The device name** in file names and result lines is the person's name from `lib/me.svelte.ts` plus the device kind
  ("Ana's iPhone"), so two phones of the same model are told apart.

### Bringing one cave into another

Mockup: `docs/prototypes/reconcile-caves-mockup.html` (animated; approved by Nathan 2026-12-12, refinement answers
folded in: no Swap, copy removed at once, names with no number left as is). Plan: `docs/superpowers/plans/2026-12-12-bring-cave-in.md`.

It should never be needed, but it can happen: a team's phone started its own cave instead of syncing from the desktop
before the trip, so its sync file came in as "Pitfall Cave (from Ana's iPhone)", another cave id. On the desktop and
web app a person brings that cave ("theirs") into the real one ("yours"). The phone does not offer it; it only gets the
result.

**Where it starts.** The sync result line for a same-name cave gains a button, **Bring it into <name>…**; the copy's
shelf menu has the same item. Both open one window with three steps. Nothing changes until the last button.

1. **What comes in.** Theirs and yours side by side, with counts (stations, legs, splays, trips, cavers, photos, clips,
   voice notes, drawn lines, symbols). The copy always comes into the original; there is no swap.
2. **Tie stations.** A plan view of both surveys. Theirs floats (drawn dashed, beside yours) until one of its stations
   is tied to one of yours. Same-label pairs are suggested, entrance first (the first station of each cave's first trip,
   then any other same-label pair); the person clicks one of theirs, then one of yours, to tie any other pair. With one
   tie their survey moves into place; a second tie closes a loop and the window shows how far apart the two ends were
   and over what length ("0.4 m over 172 m (0.2%)"). A cave with a survey cannot be brought in with no tie (it would
   float); a cave with no legs at all (photos or notes only) needs none.
3. **Clashes.** Each thing the two caves disagree on, with what will happen:
   - **Station names both caves use** (not tied): renamed with a prefix the person picks, by default the next free trip
     prefix in yours (`cave_team::next_free_prefix`): the leading letters of the name are replaced, so A2 becomes N2
     and 14 becomes N14; their trips take that prefix. A name that is not letters then a number ("Entrance") is left
     as is and stays a shared name, marked in the Stations table; the clash card names those. The other choice,
     "Keep both names", leaves every clash as a `DuplicateLabel` issue, marked in the Stations table.
   - **Drawing-wide settings and patterns** (same derived id, different value): yours is kept and theirs is listed.
     These only change how the map prints (the drawing scale sizes text, symbols and line widths); positions are
     always real metres. A
     pattern of theirs with the same name and a different look comes in as "<name> from <device>" (a pattern name allows only letters, digits, spaces, - _ .), and their objects
     that use it use the renamed one.
   - **Photos, clips, voice notes and LiDAR shots tied only by a typed name** are tied to the station that name means in
     theirs, by id, before anything is renamed, so they stay where the surveyor put them.
   - **Cavers in both caves** (same name, same `caver_id`) are one caver: listed, no choice.
   - **Package files at the same path with different bytes** (a scan page) are kept beside yours as
     "name (from <device>).ext", the sync rule.

**What happens.** Their edits come in as they were made: every op with its own actor, clock and hash, their people and
their transactions (who did what, their own undo steps), exactly as a sync merge, except that the cave id check is
replaced by the person's choice. Then one transaction of the person's own, labelled "Bring in <their name>", holds the
ties, the renames, the label-to-id ties, the pattern copies and the "yours is kept" settings (set again, so they are
later than theirs), and a record of the bring-in. Their package files are brought in by the sync file plan.

- **A tie is an equate** (like Survex's `*equate`): a new kind, `StationTie`, with `TieStation` (theirs) and `TieTo`
  (yours). Both stations stay; the survey treats the tie as a rigid zero-length leg, so they share one position and a
  second tie closes a loop that the adjustment spreads. A tied station is shown under your name and does not count as
  a shared name. Because their station stays, later edits from that phone about it still land.
- **The record** is a new kind, `CaveFold`, whose id comes from their cave id (`Id::from_name("fold|<cave id>")`), with
  `FoldCaveId`, `FoldCaveName`, `FoldFromDevice` and `FoldPrefix` (empty when "Keep both names" was chosen); each tie
  points at it (`TieFold`). It travels with the cave, so every device knows the cave holds that other cave.
- **Later sync files of theirs** (the phone kept surveying before it heard) are brought in by themselves: the new ops
  are added the same way and the same rules run again (new clashing names get the prefix, new label-only photos are
  tied by id). The result line says so ("Ana's iPhone sent more of its own Pitfall Cave; it went into Pitfall Cave").
  The device keeps a small index, their cave id to your shelf cave, so this works even after their copy is removed.
  Every device fills that index from the bring-in records of the caves it keeps, so a phone that has the real cave and
  gets the old copy's file from another phone in the cave (no signal) brings it in by itself too. Phones never open the
  bring-in window; this is the only part of bringing in that runs on them (Nathan, 2026-12-12).
- **On this device afterwards:** their copy is moved to the shelf's Trash at once.
- **On their phone:** at its next sync from the desktop the phone gets your cave, which holds a `CaveFold` naming the
  phone's own cave. The phone asks "Replace your <name> with the one from <device>? Everything of yours is in it."; on
  yes it opens yours, brings in anything of its own copy that is not in it yet (the same rules, no window), and moves
  its own copy to the Trash.
- **Undo bring-in:** the shelf keeps an earlier copy of yours taken just before the bring-in. Undo is on the result
  line, and "Undo bring-in of <their name>" is in your cave's shelf menu while nothing else has changed in the cave
  since (afterwards the item is gone and the shelf's earlier copies remain). It puts the earlier copy back, brings
  their copy back from the Trash and forgets the bring-in on this device. It is not in any panel's undo: the bring-in
  is recorded under its own scope, `cave`, which no panel undoes.
- **Convergence:** bringing in then syncing, or syncing then bringing in, in any order and on any device, gives the same
  cave: their ops are the same ops wherever they land, and the bring-in transaction is one set of ops with its own
  stamps.

## Part C: Direct device-to-device sync (later spec)

In the cave there is no signal and no router. Part B already works there: one phone sends its sync file to another by
AirDrop (iPhone to iPhone) or Quick Share (Android to Android), which need no network. What it cannot do is iPhone to
Android, or sync without the share sheet. Part C, specified after Part B ships, adds direct sync in the app:

- **Out of the cave, same Wi-Fi:** the desktop shows a QR code (address, one-time token, certificate fingerprint); the
  phone scans it; the two exchange only the ops each lacks, then the missing files.
- **In the cave, no network:** phone to phone over Bluetooth, ops only (small and quick: a day's survey is a few
  hundred KB); photos and voice notes follow over the share sheet or at the next sync out of the cave. The app's
  Bluetooth stack talks to instruments as a central today; this needs a peripheral role on one phone.
- Both use Part B's merge and file rules, so nothing about the cave changes.
- A phone remembers the devices it synced with directly, for one-tap sync next time.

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

## Part F: Voice notes

Mockup: `docs/prototypes/voice-notes-mockup.html`. Same pattern as station photos (Part A); where nothing is said
here, Part A's rule applies.

- A new kind, `Kind::VoiceNote`, with a stable id. Fields: `NotePath` (`audio/<note id>.m4a`, or the platform's
  recording type), `NoteStation` (Ref), `NoteStationLabel` (Text, waiting label), `NoteTrip` (Ref), `NoteTitle`
  (Text, optional), `NoteText` (Text, the transcript, editable), `NoteSeconds` (Number), `NoteBy` (Ref to a caver,
  once Part E is in: the person using the phone, changeable), `NoteRecordedAt` (Text, display only), `NoteSha` and
  `NoteSize`. The audio is a file in the package's new `audio/` folder (added to `cave-folder`'s subfolders), checked
  by size and hash; missing is a status, not damage.
- **Recording (phone):** a **Note** button beside Photo in the Survey bottom strip and on the Sketch screen.
  - Default: tap to start, tap to stop. A setting (Settings > Survey, kept per person on this device, like other
    phone preferences) switches it to hold-to-talk.
  - While recording, a red bar shows the station, a level meter and the time; surveying keeps working (a shot from the
    instrument still lands). Stops by itself at 5 minutes.
  - When it stops it is saved, then a sheet **Voice note at <station>**: play back, optional title, station
    (changeable), by; **Re-record** and **Done**.
- **Transcript, on the device only:** when the device can turn speech into text on the device itself (iPhone and iPad
  through the phone app; the Mac desktop app through Apple's speech framework from Rust; Android 13 and later; never
  Windows or the plain browser), the sheet shows the
  text as it is made and keeps it in `NoteText`, editable. Where that is not available, nothing about a transcript is
  shown and only the audio is kept. Audio is never sent anywhere to be transcribed.
- **Viewing:** Notebook > Notes on the phone (grouped by station, play inline); a **Notes** panel on the desktop with
  Add audio files…; a microphone mark beside stations with notes on the Map, with a **Notes** toggle in the Map menu's
  Survey group. Title, station and by are properties in the registry. The panel has its own Undo and Redo (`notes`).
- **Free users and sync:** kept in the local store under `audio/` like photos; Part B carries them.

## Part G: Depth in clips

Mockup: `docs/prototypes/depth-clips-mockup.html`. Nathan's answers (2026-12-11): recorded by CaveCAD's own Photo >
Video, always when the phone can; depth colour on playback and tap to measure; LiDAR iPhones and iPads measure depth,
Android phones estimate it (ARCore) and say so; measurements are kept with the clip. Builds on Part A's clips.

- **Recording:** on a LiDAR iPhone or iPad the clip recorder (Part A's native camera) also records the LiDAR depth
  frames (about 256×192 per frame) and the camera's lens values. On an Android phone with ARCore depth it records
  ARCore's estimated depth. Elsewhere a clip has no depth and nothing about depth is shown. Depth is kept beside the
  clip as `images/<photo id>.depth` (compressed 16-bit depth frames with their times, a lens header, and a source:
  `lidar` or `estimated`), a package file checked like the clip; it adds roughly 5–15 MB to a 30-second clip and the
  sync carries it.
- **Depth colour:** a **Depth** switch on playback (phone and desktop) tints the clip by distance, yellow near to purple
  far (viridis), with a distance scale in the chosen units (`formatLength`). Off by default; the last choice is kept per
  device.
- **Measure:** a **Measure** switch; on a paused clip, one tap shows the distance from the camera ("2.1 m away"), a
  second tap the distance between the two points ("width 3.6 m"), each with its uncertainty (LiDAR about ±5 cm near,
  growing with distance; estimated depth wider and marked "≈ … (estimated)"). **Save as note** keeps a measurement on the
  clip: a new authored object `Kind::ClipMeasure` (stable id; `MeasurePhoto` Ref, `MeasureAt` seconds, the two picked
  points in clip pixels, `MeasureLabel` Text), so the panel lists "chamber width 3.6 m (0:11)" and the value is
  recomputed from the depth file each time (source vs derived: the picks are stored, the distance is not).
- **Placed by station cards (Nathan, 2026-12-11; mockup `depth-clips-cards-mockup.html`):** while a depth clip records,
  the recorder looks for Capture's CURRENT, FORWARD and REAR cards (the same AprilTag cards and detector as CaveCAD
  Capture: `apps/capture-ios/Sources/CardDetector.swift`, `CardTracking.swift`, moved into code both apps share), and
  keeps each card's sightings with the phone's tracked pose per frame (ARKit on iPhone and iPad; ARCore on Android,
  where cards are found by their printed size and marked estimated). The clip's header lists the cards seen, in
  `cave_capture`'s `CardSeen` form, so CaveCAD places the clip with the same rules as a LiDAR shot (`cave_capture`
  fits, `cave_lidar` matching: id first). The recording screen outlines each card found with its station and a tick
  ("CURRENT · A4 ✓") and says which card is still missing.
  - **Placed by cards:** the clip's path, its direction (from the tracked pose, not the compass) and its depth points
    follow the survey. The sheet says "Placed by cards: A4 (CURRENT), A5 (FORWARD), A3 (REAR) · cards agree within
    3 cm". The station comes from the CURRENT card; when that differs from the standing station the sheet says so
    ("from the CURRENT card, you were at A4") and it can be changed.
  - **No card, or cards that disagree** (a card farther than the shot rules allow from its station): not used; the clip
    is placed at the standing station by the compass track, its depth points are not placed in the survey, and the
    sheet says why.
  - **Views:** a placed clip's depth points show as a light point cloud in 3D and as outline dots in Map, Profile and
    Cross Section (screen and online interactive maps only, never printed); the phone's path during the clip (grey
    line, start dot) shows on the Map and in 3D for the selected clip only.
  - **Demo answers (Nathan, 2026-12-11; `depth-clips-animated.html`):** a card is accepted after about 0.5 s of good
    sightings (yellow "steadying", then green ✓); the hint naming the missing card shows while recording; when a clip
    plays in CaveCAD, its depth points appear in the Map and 3D as the camera passes over them, faint until the first
    card places the clip and then locked onto the survey; Depth colour is a see-through tint over the picture.
  - **3D answers (Nathan, 2026-12-11; `depth-clips-3d-animated.html`):** a clip's points are coloured by distance from
    the camera (viridis) by default; every card-placed clip's cloud shows in 3D at rest, like LiDAR shots, with a 3D
    menu switch to hide them (the outline dots in Map, Profile and Cross Section follow the same switch); during
    playback the camera is a short wire pyramid plus a long faint view cone; clouds are thinned by default and shown in
    full when zoomed in close.
  - The placement is derived each time from the header and the survey, never stored; a person's override of the
    station is stored, as for LiDAR shots.
- **Labels:** a clip with depth is marked "Depth · LiDAR" or "Depth · estimated" in the sheet, the full view and the
  panel.

## Part E: Trips, teams and cavers

Mockup: `docs/prototypes/trip-team-mockup.html`. Nathan's answers (2026-12-11): the prefix is short text; a new
trip's team starts empty; roles are five buttons (instruments, book, sketch, point, photographer) plus any
typed role; near-duplicate cavers are flagged with a Merge;
every editor shows in the Cavers list, default device names included.

### Cavers in the cave file

- A new kind, `Kind::Caver`: one entity per person who worked on the cave. Fields: `CaverName` (Text, as typed, display
  only) and `CaverNote` (Text, optional). Its id comes from the name with case and spaces ignored
  (`Id::from_name("caver|" + key)`), the way `Pattern` and `Setting` ids come from their names, so two devices that type
  "Ana Ruiz" and "ana ruiz" offline make one caver.
- A new kind, `Kind::TripMember`: one entity per person on a trip. Fields: `MemberTrip` (Ref to the trip), `MemberCaver`
  (Ref to the caver), `MemberRole` (Text, optional: one of the five buttons instruments, book, sketch, point, photographer, or a role
  typed in, such as rigging; "photo" typed in reads as photographer). Its id comes from
  trip and caver, so two devices adding Ana to the same trip agree, and Ana added on one phone and Ben on another are
  both kept. Removing someone from a trip removes that member entity.
- `TripTeam` (free text) stays, unchanged in meaning: survey imports (Compass, Walls, Survex, Therion) fill it as now
  and also make cavers and members from it (split on commas, semicolons and "and"). Exports write the members' names
  when a trip has members, otherwise `TripTeam` as it is.
- Renaming a caver sets `CaverName`; the id does not change. A typo makes a second caver: the Cavers view flags a
  caver whose name is nearly another's ("like Ana Ruiz?") with a one-tap **Merge**, which moves every member of one
  caver onto the other and marks the merged caver as merged into it (`CaverMergedInto`, a Ref), so a member added
  offline under the old caver and synced in later is shown under the surviving one, in any sync order.
- New fields go in the permanent field-name list; rules (name key, import split, merge) in a small core crate
  `crates/cave-team` (wasm32-safe), doors in `cave-wasm`.

### The contributors list

A **Cavers** view (desktop: a panel; phone: a view in the Notebook tab, beside Photos) lists everyone who has been on a
trip in this cave, with their trip count and first and last trip dates, plus everyone who edited the cave (the file's
people table, `UserRow`) marked "edited", default device names included. It is derived each time; nothing extra is stored. Caver name and note are
properties in `lib/property-defs.ts`.

### Typing a team member

- The trip's Team field (phone and desktop) holds names as chips and starts empty on a new trip. Typing suggests known cavers:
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
- The prefix is short text (up to 8 characters, not ending in a digit: `B`, `LS`); the sheet suggests the next free
  letter. With a prefix (say `B`), the next-station suggestion (`suggestNext` in `lib/notebook.ts`) starts at `B1` and counts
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
