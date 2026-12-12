# Station clips are the LiDAR (and CaveCAD Capture goes)

Mockup: `docs/prototypes/clip-lidar-walls-mockup.html` (animated). Decisions: Nathan, 2026-12-12 (listed at the end of
the mockup and in "Decisions" below). Plan: `docs/superpowers/plans/2026-12-12-clip-lidar.md`.

## Why

Station video clips with depth (Part A and Part G of `2026-12-11-photos-handoff-big-design.md`) already record what
the separate CaveCAD Capture app did: a phone's LiDAR (or estimated) depth, tied to a station by the station cards or
the compass. Nathan prefers the clips, so Capture is dropped and every reference to it goes. LiDAR in the cave now comes
from station clips, and a clip's depth can, on request, help draw walls in plan, Profile and Cross Section.

## Decisions

1. A clip with depth shows in the 3D view as a point cloud at its station (the LiDAR layer), and as dots in Profile and
   Cross Section (as `depth-view.ts` does now). Card-placed clips are drawn full strength; **compass-placed clips are
   shown too, paler, marked "placed by compass"** (today `clip_cloud` returns nothing for them, which is why a clip
   placed without a card did not appear).
2. **Walls from clips** is asked for, never automatic: right-click a clip's cloud or marker, "Walls from clips at
   <station>…". It opens a contextual ribbon tab (`commands.ts` `optionsFor`, Done and Escape) with:
   - Views: Plan, Profile, Section toggles, all on.
   - Cut: height above the station (default 1.0 m) and slice thickness (default 0.3 m), `LengthField`s in the person's
     units, stored in metres.
   - Use: Snap to guides (on), **Make wall lines**.
3. **All clips at that station are cut together** into one set of walls (one cloud merged from every clip tied to the
   station, card-placed and compass-placed alike; compass points weigh the same, the guides are only a help).
4. Guides are derived: worked out from the clips each time, never stored (source vs derived). They draw dashed in the
   guide colour and are snap candidates for every pick in that view (`cave-snap`).
5. **Make wall lines** turns the current guides into authored wall lines: map lines of kind `wall` on the Map, profile
   sketch strokes in Profile, section sketch strokes in Cross Section. One undo step in each panel's own history
   (`record_edit(scope, …)` with `map`, `profile`, `section`). The result line counts them.
6. What the cut gives:
   - Plan: the points between height h ± t/2 above the station, projected to plan, turned into the two (or more) wall
     polylines along the passage.
   - Profile: floor and ceiling polylines along the profile axis through the station (lowest and highest points per
     step along the axis).
   - Section: the outline of points within the slice thickness of the section plane at that station, ordered round
     its centre.
   A pitch (Plumbline Pit) has no bearing: nothing invents one; the plan cut of a vertical clip may give a ring, which
   is drawn as a closed guide.
7. **Phone:** the in-cave sketchpad shows the station's plan guides and snaps to them (no ribbon on the phone: a
   "Wall guides from clips" switch and the two lengths in the sketchpad's settings sheet; Make wall lines is
   desktop/web only).
8. **CaveCAD Capture is removed:** the iOS app's source (`apps/capture-ios`), the desktop/mobile Capture link
   (`src-tauri/src/capture.rs`, `plugins/tauri-plugin-capture-link`, the shared keychain group), the web's Capture
   rooms and walls (`capture-shots`, `capture-share`, `capture-pure`, the 3D view's LiDAR rooms menu, Profile and
   Section Capture walls), `crates/cave-lidar`, the capture-only parts of `crates/cave-capture`, the server's LiDAR
   captures route and the Account page's "LiDAR captures" line, and the docs. Kept:
   - the `cavecad://` scheme (sign-in, old join links, self-test);
   - `apps/station-cards` (clips use its AprilTag detector); the printable cards move from `apps/capture-ios/cards`
     to `apps/station-cards/cards`;
   - the card-placement code clips use (frame, rigid fit, misfit, station positions, thinning, `CardSeen`) moves into
     `crates/cave-depth` (or a small shared crate), with the depth header's `cards` JSON byte-for-byte unchanged.
9. **Old Capture data is carried, silently:** `Kind::LidarShot` and its ten `Lidar*` fields stay in `cave-doc` (field
   names are permanent; marked retired in their docs), and `lidar/*.cvcap` package files keep riding sync, handoff and
   the local page store as opaque files. Nothing shows them and nothing mentions them.
10. **Server:** captures already uploaded stay untouched until the person removes their account; nothing is deleted
    by this change.

## Not in this change

- Using clip depth for the 3D passage mesh or LRUD.
- Make wall lines on the phone.
