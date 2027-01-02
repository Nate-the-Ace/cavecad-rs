# The iPad app: the shelf as springboard

Status: decisions from Nathan, 2026-12-31. Mockup: `docs/prototypes/ipad-app-scope-mockup.html`. Built 2026-12-31 (a cross section keeps the automatic side from the tap, as on the desktop; the Handbook clip is not recorded).
Replaces the out-of-cave half of `2026-12-31-ipad-cave-switch-design.md`. The phone, the desktop app and the website do not change.

## Decisions

- The desktop interface (ribbon, dock, movable panels, saved layouts) leaves the iPad app.
- The shelf is the springboard: pick a cave, then a job. No trip is needed to get into a cave.
- Jobs: **Draw**, **Scans**, **Notebook**, **Start Trip**. Each fills the screen.
- Changing jobs goes through the shelf, which keeps the same cave picked.
- The iPad can start a new cave (the phone still cannot).
- The Notebook has its own number pad, beside the table. The system keyboard shows only for words.
- The In cave / Out of cave switch goes.

## Screens

**Shelf.** The same Cave Shelf as the desktop and website, in the same look (Nathan: "let's have the shelf still in the look like
the desktop and website"): search, order, pictures or list, New group, New cave, account; the caves with stars, groups and Samples
at the left; tiles at the right. Import file and the close cross go. Only the bottom row changes: in place of Open it names the picked cave and its sync state, then the four jobs. Scans
shows how many pages are left to finish, Notebook how many trips. A cave with no survey offers Scans and Start Trip.
New cave asks for a name and feet or metres; it is kept on the iPad.

**Draw.** The in-cave canvas without readings, media buttons or Next: Caves, cave name, Plan / Profile / Section, undo, tools.
Caves goes back with one tap.

**Start Trip.** Opens the trip sheet, then the in-cave screen as it is now, without the switch. Hold the mountain to come out.

**Scans.** The one Scans panel of `2026-12-31-trim-and-place-design.md`, full screen: page list at the left, the page beside it,
Turn, Page complete, Previous, Next and undo in the bar.
Pages come two ways (Nathan: "sometimes it would be scans saved to an account, but could also be photos straight from the ipad
camera"). Pages kept with the cave in the account are listed by themselves, in their folders (`lib/cave-pages.svelte.ts` does this
already). Today a page is fetched only when first shown; the iPad should fetch a cave's unfinished pages while it is online, so
they are there without a signal. Pages added on the iPad are kept with the cave in the account the same way, once online.
Adding: **Camera** takes one page after another, finding the paper's edges and straightening each;
**Photos** picks one or more. They land under New pages, not on a trip, and move to a trip when their stations are named. Adding is
one step in `scans` undo. A cave with no survey can take pages: they wait for the survey as they do now. An empty Scans screen is
the two buttons. The camera is Apple's document scanner
(`VNDocumentCameraViewController`, iOS 13 and later; Nathan likes keeping only the page), opened from a small Swift plugin the way
`tauri-plugin-clip-camera` opens its recorder. The screen is Apple's, so it will not match the mockup's camera exactly. Photos uses
Apple's picker. First build step: try the scanner on the real iPad with real survey notes (wet, curled, held in a hand).

**Trimming on the iPad.** The rules of `2026-12-31-trim-and-place-design.md`, unchanged, by hand: loop a sketch, tap to name a station.
**A Pencil is never required** (Nathan; they will use one most of the time). One finger loops, taps and drags, and two fingers move
and zoom the page. While a Pencil is in use it does the looping, and one finger moves the page, so a resting hand draws nothing.
The same holds in Draw and on a trip. The card at the bottom says Plan, Profile or Section, and holds delete and Complete.
A tap opens the name pad in the margin away from the tap, so the drawing stays clear: suggested names first (never for a section), then
the letters this cave uses, the numbers, and abc for the system keyboard. After two stations the others show as rings where they should
be, the farthest one largest; tapping a ring fills in its name. A section asks for its station, then a wall and which side it is.
Placed points drag. A name not surveyed yet is amber and waits. Complete greys the area.

**Notebook.** The table at the left. At the right the plan with the picked shot lit, and the number pad under it. A corrected
number moves the plan at once. The check key goes to the next reading.

## Stays and goes

| iPad | Desktop or website only |
|---|---|
| Shelf, new cave, sync, trips, repair | Import, export, bringing one cave into another, Surface |
| Draw: Plan, Profile, Section, symbols | Sheets, map style, layers, patterns, 3D view |
| Shots, photos, video with depth, voice, notes at a station | Photos, Videos, Notes and Cavers list panels |
| Scans (adding pages too), Notebook | Ribbon, docks, saved layouts, Console, aliases, Rooms, Chat |

Only the interface goes. Everything in a cave is still kept, synced and carried, including what the iPad cannot show.

## Rules it keeps

- Undo stays per panel. Settings of picked things still come from the property registry.
- Lengths go through `formatLength` and `parseLength`, so the number pad works in feet or metres.
- Opening a job grows the cave's picture into it, as in `2026-12-31-app-motion-design.md`.
- Checked on Pitfall Cave and Plumbline Pit, in the compiled iOS app only.

## Open

- Whether a camera page is also kept in the iPad's Photos. Drawn as no.
- Which trip a line drawn in Draw belongs to, since no trip is running. To settle in the build plan.
