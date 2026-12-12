# Station photos, phone-desktop handoff, and the BIG page

Date: 2026-12-11. Status: design approved by Nathan in chat, spec awaiting his review.

## Why

A free user's field data is stuck on the phone. Server caves (members only) are the only way a cave moves between
devices today; a free user's phone can hand over only a DXF or a station CSV (`apps/web/src/lib/phone-export.ts`).
There is also no way to take a photo in the cave and tie it to a station. And the app has nowhere to point people to
the Bloomington Indiana Grotto (BIG), which supports CaveCAD's development.

## Product decisions (Nathan, 2026-12-11)

- **Handoff first, Wi-Fi sync later.** Step one is a file handoff that works anywhere. Same-Wi-Fi sync with a QR pairing
  comes after, in its own spec, on the same merge.
- **Two-way.** Phone and desktop both send and both bring in. Either side merges the other's copy.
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
2. Part B, handoff.
3. Part D, BIG page and Replay tutorial move (small and independent; may go first if wanted out early).
4. Part C, Wi-Fi QR sync: a later spec.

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

- A camera button in the survey and sketch screens. It opens the phone's own camera
  (`<input type="file" accept="image/*" capture="environment">`); a second choice picks an existing photo.
- The photo attaches to the session's standing station (`cave_session::rules::standing`). If that station has no
  entity yet, the photo keeps its label (`PhotoStationLabel`).
- Heading and tilt are read from the device's orientation sensors at the moment the shutter screen opens, when the
  platform allows it (iOS asks for permission once). No sensor, no permission: both stay `None`.
- One undo step in the panel that took it (`record_edit` with that panel's scope).

### Adding a photo (desktop)

Photos panel > Add photos: pick files, attached to the selected station. Drag and drop onto the panel does the same.

### Viewing and editing

- A new dockable **Photos** panel (`PANELS` in `lib/workspace.svelte.ts`; on the phone, a tab beside the others).
  It lists the selected station's photos, or every photo grouped by station when nothing is selected. Tap a photo for
  a full-size view with caption, station, heading and tilt.
- Caption and station are properties in `lib/property-defs.ts`, so several photos can be edited at once and the phone's
  properties panel shows them without extra code. Photo is added to `loadSubjects` and `PROPERTIES` in the same change.
- The Photos panel has its own Undo and Redo (`Scope` gains `photos`; `<PanelUndo scope="photos" ...>`).
- **Map markers:** a small camera marker beside each station that has photos; clicking it selects the station and
  shows the Photos panel. A toggle in the Map menu's survey group hides the markers (markers only, as with stations).
- **Removing a photo** removes the entity (a `remove` op). The file stays in the package until the cave is tidied, so
  undo brings the photo back whole.

### Free-tier note

`cannotAdd()` in `lib/cave-pages.svelte.ts` already lets local caves keep files. Photos follow the same rules, including
the sample-cave case ("Start or open your own cave, then add them").

## Part B: Handoff between phone and desktop

### Send cave

- Phone: Settings > Cave > **Send cave**. Desktop and web: the project files menu (`components/ProjectFiles.svelte`, beside Project export) > **Send cave**.
- Builds one zip: the `.cavecad` file, every package file this device holds for the cave (`scans/`, `images/`,
  `lidar/`, ...), and `handoff.json`:

  ```json
  { "handoff": 1, "cave_id": "…", "cave_name": "Pitfall Cave", "from_device": "Nathan's iPhone",
    "files": [ { "path": "images/….jpg", "size": 1234567, "sha256": "…" } ] }
  ```

- It reuses the Project export zip code (`lib/files.ts`) without the DXF. File name: `<Cave name> (from <device>).zip`.
- Phone: handed to the share sheet (`lib/deliver-file.ts`: AirDrop, Files, Mail, USB). Desktop: a Save dialog.
- A cave that has never been written to a file (no `cave_id`) is written first, so it has one.

### Bring in a copy

- Phone: Settings > Cave > **Bring in a copy**. Desktop and web: the same project files menu > **Bring in a copy**, and dropping
  the zip onto the window.
- The zip is read; the `.cavecad` inside is opened (`container::unpack` mends a damaged one as it reads).
- **Its `cave_id` matches a cave on the shelf:** that cave opens and the copy is merged (`merge_image` /
  `filelog::merge`): every op either side has is kept, ops commute, nothing is lost. Then each listed file is checked
  against this device's store: missing ones are added; the same path with the same hash is skipped; the same path with
  a different hash keeps both, the incoming one renamed `name (from <device>).ext`, and the photo or scan entries that
  pointed at it are left alone (the person chooses which to use).
- **No cave on the shelf has that id:** it becomes a new cave on the shelf, with its files.
- **The zip has no `handoff.json`** (an ordinary Project export, or an old copy): treated the same, using the
  `.cavecad`'s own `cave_id`; files are added by path.
- Afterwards one line says what came in: "42 new changes and 3 photos from Nathan's iPhone", or "Already up to date".
- **Open** (the existing file picker) does the same when it is given a zip whose cave is already on the shelf, so a
  second copy of the same cave is never made by accident.

### Errors

- A newer format than this app reads: refused with the reason Open already gives.
- A damaged zip that cannot be mended: nothing is changed; the message names the file.
- A file listed in `handoff.json` but missing from the zip, or whose hash does not match: the ops still merge; the
  file is skipped and named in the result line. Nothing unproven is written (the repair rule).
- The store is full (`MAX_TOTAL_BYTES` or the browser's quota): the ops still merge; the files that did not fit are
  named, using `storageMessage`.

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

## Tests

- **Rust (`cave-photo`, `cave-doc`):** photo ops merged in either order give the same document (convergence); a photo
  follows its station's id, not its label; a waiting photo lands when its labelled station appears and the first
  station in survey order wins a tie; the display heading adds the trip's declination and a missing heading stays
  missing. The new field names are added to the permanent list.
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
