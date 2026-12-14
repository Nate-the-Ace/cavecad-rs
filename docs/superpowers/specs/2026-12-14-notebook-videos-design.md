# Notebook Videos and station capture: design

Date: 2026-12-14. Status: decided with Nathan (eight picks). Mockup: `docs/prototypes/notebook-videos-mockup.html`.
Builds on the phone screen menu (`2026-12-14-phone-screen-menu-design.md`).

## Why

Station clips and still photos share one Photos view, so a clip is a tile with ▶ among stills. Nathan: "Videos need their
own category in Notebook." He also wants to take a photo, clip or voice note for a station he picks (not only the one he
stands at), and to take photos and clips from the Notebook views and choose the station after.

## What a person sees

### Videos, its own view
- **Phone**: the screen menu's Notebook group gains **Videos** (film icon) between Photos and Notes: Shots, Stations,
  Photos, Videos, Notes, Cavers. Its count is the number of clips; the Photos count counts stills only.
- **Notebook › Videos** (phone) lists every clip as a **row**, grouped by station ("A4 · 2 clips"): the poster frame with
  its length, the caption (or "Not placed yet"), when it was taken, its facing, and tags: **LiDAR** (measured depth),
  **Estimated depth**, **Trimmed m:ss–m:ss**. Header: "Videos", "N clips · total length", and **Record clip**. A row
  opens the same full viewer as today (swipe between the clips listed).
- **Notebook › Photos** (phone) shows **stills only**; header gains **Take photo** beside Add….
- **Desktop**: a **Videos** panel in the dock (View tab brings it back, opens beside Photos). With a station picked: that
  station's clips large with the player, overlays and measurements (what Photos does for clips today), and a strip of
  that station's clips. Nothing picked: the rows. The desktop **Photos** panel shows stills only. Playing a clip from the
  ribbon ("Play" for a clip no view shows) opens the Videos panel instead of Photos.

### Taking things for a station
- **Sketch bar** (Map, Profile, Section): its Photo and Note buttons are removed (Nathan, 14 Dec: "there are now duplicate camera and mic buttons. remove the ones on the top"); take them from a picked station's slide-up. The Survey screen keeps its own for the station you stand at.
- **A picked station's slide-up** on Sketch › Map, Profile or Section: a row of three buttons under its title,
  **Photo**, **Clip**, **Note**, which take that thing **for the picked station** (one undo step in the view showing).
  The Clip's recorder guides by the picked station's neighbours.
- **Notebook › Photos › Take photo**: the camera; after the shot, a sheet asks **"Which station is this at?"** with
  nothing chosen: chips for the station you stand at, its neighbours, and **Other…** (any station by name). **Keep** is
  greyed until a station is tapped; then the photo is saved there and the usual photo sheet follows (caption, Retake).
  Closing the sheet without choosing keeps the picture held (as an unsaved picture is today) with **Choose station**.
- **Notebook › Videos › Record clip**: the enhanced recorder (direction track and depth), then the same station sheet
  ("Which station is this clip at?"), nothing chosen. While recording, the guidance ("turn toward A3") follows the
  station you stand at, if any; the clip is placed at the station chosen after.
- In the plain browser (no native recorder) Record clip opens the system chooser for a video, as the camera does today.

### The slide-up of a picked station, leg or splay (phone): essentials, the rest behind ⋯
Mockup: `docs/prototypes/station-slideup-mockup.html` (option B, chosen).
- The slide-up shows only what is changed often. **Station**: Photo · Clip · Note (on Sketch screens), the four walls in
  one row with the letter inside each box at the left (`L 3`, `R 4`, `U 7`, `D 1`), and the Note. **Leg / splay**:
  Tape, Az, Inc in one row, letters inside the boxes, and the Note.
- A **⋯** button beside Done opens a **full-screen sheet** of every setting the registry has for the pick, grouped as
  today (Name, Note, Walls with their "open" ticks, Mark, Lead; for a shot the back readings, flags, Class, Trip, Info),
  with its own Done. The undo/redo pair and actions (Section) are in the sheet.
- Several things picked, or any other kind: the slide-up is unchanged.
- Labels inside number boxes: the letter (or short word) at the left of the box, the number at the right; no label row
  above, to save height.

## Decisions (Nathan, 2026-12-14)

1. Name: Videos. 2. Layout: list rows. 3. Photos: stills only. 4. Desktop: a Videos panel too, like Photos.
5. Capture from a picked station's slide-up on Sketch (first both places, then the Sketch bar's buttons were removed as duplicates); the Survey screen keeps its own. 6. Slide-up on Map, Profile and
Section. 7. Take photo: always ask the station, nothing chosen. 8. Record clip: record first, then choose. 9. The slide-up: option B (essentials; ⋯ opens a full sheet). 10. Station essentials: Photo · Clip · Note, walls, Note. 11. Legs and splays too: readings and Note. 12. Wall and reading labels inside their boxes, left.

## Parts

- **`lib/photo-files.ts`**: `isStill(p)` / `isClipInfo(p)` (a clip: `seconds !== null` and a video path) shared by
  every view; `stationChoices(standing, neighbours)` → the chips' order (engine-free, checked).
- **`lib/phone.svelte.ts`**: `NotebookView` gains `'videos'`; `PANEL_TO_TAB.videos = { tab: 'notebook', notebook:
  'videos' }`.
- **`lib/screen-menu.ts`**: a Videos row (`icon: 'film'`, count key `videos`) after Photos; checks updated.
- **`components/ScreenMenu.svelte`**: the film icon; counts: photos = stills, videos = clips.
- **`panels/PhotosPanel.svelte`** gains a prop `kind: 'stills' | 'clips'` (default `'stills'`): it lists only that kind;
  for `clips` the "every clip" layout is the rows above; Add/Take photo for stills, Record clip for clips; `media.show`
  is handled only by the panel of the shown item's kind.
- **`panels/VideosPanel.svelte`** (new): `<PhotosPanel kind="clips" {compact} {lead} />`. `lib/workspace.svelte.ts`
  `PANELS.videos = { title: 'Videos', component: VideosPanel, width: 420, openWithin: 'photos' }`.
- **`lib/media-play.svelte.ts`** `showClip(id)`: opens `videos` for a clip, `photos` for a still.
  `Viewport3D`'s "Photos at A4" menu entry stays (stills); a "Videos at A4" entry is added where the station has clips.
- **`components/PhoneNotebook.svelte`**: `VIEWS` gains `{ id: 'videos', title: 'Videos', panel: VideosPanel }`.
- **`components/CameraButton.svelte`** gains props: `station?: { id: string; label: string }` (take for this station
  instead of the standing one), `mode?: 'both' | 'photo' | 'clip'` (default both: today's Photo/Video choice), and
  `ask?: boolean` (hold the shot and ask the station before saving). Labels follow the station given.
- **`components/NoteButton.svelte`** gains `station?: { id: string; label: string }`.
- **`components/StationAsk.svelte`** (new): the "Which station is this at?" sheet: chips from `stationChoices`, Other…
  (a station list with a search), Keep greyed until one is chosen, Cancel holds the picture.
- **`components/PhoneObjectSettings.svelte`**: when the pick is one station and the phone is on Sketch, a row of
  `CameraButton mode="photo"`, `CameraButton mode="clip"` and `NoteButton`, each with that station, scope the Sketch
  view showing.

## Rules kept

- Each capture is one undo step in the panel it was taken from (`photos`, `notes`, or the Sketch view's scope).
- A picture is never lost: one waiting for its station is held like an unkept picture today (Retry/Choose station).
- Nothing invents a bearing; a clip recorded with no standing station has no neighbour guidance, not a made-up one.
- Phone hit targets ≥ 44 pt; desktop panels follow the dock rules (closable, View tab brings back).

## Tests

- `tests/photofiles` additions or a new `tests/videos.check.ts`: `isStill`/`isClipInfo` split; `stationChoices` order
  (standing first, neighbours, no duplicates, none when nothing is stood at).
- `tests/screenmenu.check.ts`: the Videos row, its place and count; Photos counts stills.
- `npx svelte-check`, `npm test`.
- By hand: phone (simulator) Notebook › Videos lists the clip; Photos lists stills only; a picked station's slide-up on
  Map/Profile/Section shows Photo/Clip/Note; Take photo and Record clip ask the station (Keep greyed until chosen);
  desktop Videos panel with and without a station picked; Play from the ribbon opens Videos.

## Out of scope

Moving existing clips' files; editing several clips at once from the Videos rows (the registry already does that through
picking); landscape phone layout.
