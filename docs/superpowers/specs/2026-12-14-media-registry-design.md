# Media on the registry (photos, clips, voice notes): design

Date: 2026-12-14. Status: decided with Nathan (scope, the 7 + 10 mockup questions). First of four pieces that put
every setting of every object into the property registry (the others, in order: stations/shots/drawn gaps; trips,
members and scan pages; sheets, frames, section grids and the rock halo). Mockup:
`docs/prototypes/media-registry-mockup.html`. Builds on `2026-12-13-ribbon-registry-design.md` (the picked-things tab:
What, registry groups, Actions, Command).

## What changes for a person

- A picked clip or voice note gets its player in the ribbon tab (desktop) and the settings strip (phone), with the
  settings beside it. A picked photo gets View. Several picked: no shared player; each item plays on its own.
- New settings people can change, all through the registry (so several picked items share them, VARIOUS where they
  differ):
  - Photo, clip, voice note: **Trip** (move to another trip); **Taken / Recorded time**.
  - Photo and clip: **Heading**, **Tilt**.
  - Clip: **Trim in / out**, **Poster frame**, **Mute**.
  - Voice note: **Transcript language**.
- Read-only rows beside them: a clip's or note's **Length**, a clip's **Depth** (Measured / Estimated).
- Settings already in the registry stay: Note (caption / title), Station, By, voice Text.

## Decisions

1. **Trim** stores In and Out times on the clip; the file is never cut. Playback, the direction overlay, depth (3D
   points, Map/Profile/Section dots, measuring) use only the span. Saved measurements and depth outside the span stay,
   hidden, and come back if the span is widened.
2. **Poster frame** stores a time; unset means the middle of the trim span. Moving a trim handle past the poster pulls
   the poster to the nearest edge of the span.
3. **Mute** stores "play without sound"; playback only. The file, exports and sync copies keep their sound.
4. **Heading** keeps the measured reading and stores a person's correction as a turn (degrees). Shown heading =
   measured + turn (+ declination at the station, as now). On a clip the whole direction track turns by the same
   amount. A clip's Heading and Tilt fields show the value at the trim In. Typing a heading sets the turn so the shown
   value matches. With several picked, Heading becomes **Turn all by ±N°** (differences kept). A photo with no
   reading (a pitch) shows "no bearing"; a "Type one…" press is needed before a heading can be typed, and that typed
   heading is stored as given, never as a turn of a reading that does not exist. Nothing invents a bearing.
5. **Tilt** works the same way: measured + a person's correction; "Type one…" for an item with none.
6. **Times**: one picked takes a typed date and time; several picked show **Shift all by ±h min** (spacing kept).
   Typed times are read in the cave's local time: the time zone offset the item already carries (recorded by the
   capturing device at the cave); an item with no offset uses the device's. When a shift moves an item outside its
   trip's date, the Trip stays and a note says so, with "Move to <trip>" when another trip's date fits.
7. **Transcript language** lists the device's on-device speech languages, default the device language. Changing it
   does not re-transcribe; **Transcribe again** does (one undo step), so a hand-edited transcript is never lost by
   accident. A note set to a language this device cannot transcribe shows it greyed and keeps its text.
8. **Phone clip viewer**: the bar is a plain scrubber; a **Trim** button shows the handles until Done.
9. **Desktop Play** shows the clip in the Photos panel and opens that panel if it is closed.
10. **Ribbon width**: Info (Length, Depth) and By keep their own groups; the ribbon folds groups at the right as
    usual, but the **Clip** group (player, trim, poster, mute) never folds.
11. **Concurrent relative edits**: two "Turn all by" (or "Tilt all by") made at once on two devices each write the
    resulting value, so the later one is kept (last writer wins); the two turns are not added together.
12. **Crossed trim ends**: when two devices trim at once and one's In lands after the other's Out, the two ends are
    swapped when read; a span left narrower than 0.1 s plays the whole clip. A person's own trim with In after Out is
    refused ("the trim's In is after its Out").
13. **Card-placed clips ignore a heading turn**: the station cards place the clip and are authoritative; a heading
    correction turns the compass placement only (north-aligned iPhone frames and start-heading Android frames alike).
14. **A typed heading never places depth**: a heading typed for an item with no reading is shown in the list and on
    the map arrow, but a clip's depth is placed only by its cards, a north-aligned frame or the measured heading plus
    its correction; with none of those it has no direction.
15. **Times carry an offset**: a stored time is `YYYY-MM-DDTHH:MM[:SS[.fraction]]` then `Z` or `±HH:MM`, fields in
    range; a time with no offset is refused. **Measurements** outside the trim span are listed with `in_span: false`
    and a new one outside it is refused.

## Parts

### Engine (Rust)
- `crates/cave-doc` new fields (names permanent; add to the field-name list test): `PhotoTrimIn`, `PhotoTrimOut`,
  `PhotoPoster` (seconds, Number), `PhotoMute` (Bool), `PhotoHeadingTurn`, `PhotoTiltTurn` (degrees, Number),
  `PhotoHeadingGiven`, `PhotoTiltGiven` (degrees, Number, for items with no reading), `NoteLanguage` (Text, BCP-47).
  Old readers carry unknown fields (format rule); no museum folder is needed for new optional fields on an existing
  entity (confirm with `crates/cave-sqlite/tests/museum` rules while planning).
- `crates/cave-photo`: setters for trip, taken time, heading turn / given, tilt turn / given, trim (In ≤ Out within
  0..length; poster pulled into the span), poster, mute; readers return the shown heading/tilt and the effective span.
  `crates/cave-voice`: setters for trip, recorded time, language.
- `crates/cave-wasm`: doors for each (one op, scoped `photos` / `notes`, so undo stays per panel); clip depth / cloud /
  measure doors filter by the span.
- Tests: each setter's convergence (order-independent merge), span clamping, poster pull, turn arithmetic (wrap 0–360),
  no bearing invented when the reading is missing.

### Web
- Registry (`lib/photo-props.ts`, `lib/voice-props.ts`, `lib/property-defs.ts`): props for Trip, Taken/Recorded,
  Heading, Tilt, Trim In, Trim Out, Poster, Mute, Language; read-only Length and Depth (`control: 'info'`, a new
  read-only control). Props that change several items relatively get `shift(s, delta)` and a `several` label ("Shift
  all by", "Turn all by"); `RegistryGroup` and `CommonProps` draw the relative control when more than one is picked.
  New controls: `datetime`, `duration` (± offset), `cliptime` (m:ss.s with a set-from-playhead button).
- Player: `lib/media-play.svelte.ts` (the playhead of the picked clip or note, shared by the ribbon, the Photos
  panel, the Map's aim line and the phone viewer) and `components/MediaPlayer.svelte` (Play/Pause, scrubber, time;
  for a clip also the trim track with handles and poster mark; for a note the waveform). The ribbon's Clip or Playback
  group holds it; `Group` gains `keep: true` so the ribbon never folds it.
- Playback honours span, poster and mute everywhere a clip plays: `PhotoView.svelte`, Photos/Notebook thumbnails,
  `ClipOverlay.svelte` (heading turn), `ClipDepth.svelte` and the 3D/Map clip points (span filter).
- Phone: `PhotoView.svelte` Trim button and handles; the settings strip shows a compact player for one clip or note
  and one play button per item when several are picked.
- Voice: `components/VoiceNoteTab.svelte`/sheet get Language and Transcribe again; `lib/voice.svelte.ts` and the
  native speech plugins (`speech_transcribe` on macOS, iOS, Android) take a language.

## Tests
- Rust: per-setter unit and convergence tests in `cave-photo`, `cave-voice`; wasm door smoke tests.
- Web (Node checks): relative edits (`shift`) on several subjects keep spacing / differences; span math (clamp, poster
  pull, middle default); heading display (measured + turn + declination; none stays none); time-zone reading of typed
  times.
- By hand on Pitfall Cave and Plumbline Pit, desktop and phone width: trim/poster/mute on a clip; heading turn moves the
  overlay and Map aim line; Shift all by on three photos; Turn all by on two; pitch photo "Type one…"; voice language
  and Transcribe again where the device can; Play opens the Photos panel; Clip group never folds at 900 px.

## Out of scope
The other three pieces (stations/shots/drawn, trips/members/scans, sheets/frames/grids/halo); cutting clip files;
editing the direction track sample by sample.
