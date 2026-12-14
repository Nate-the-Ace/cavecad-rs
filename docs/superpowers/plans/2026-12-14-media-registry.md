# Media on the Registry Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers-extended-cc:subagent-driven-development (recommended) or superpowers-extended-cc:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Every setting of a photo, clip and voice note is a property in the registry (Trip, Time, Heading, Tilt, Trim In/Out, Poster, Mute, Language, plus read-only Length and Depth), a picked clip or voice note gets its player in the ribbon and on the phone's settings strip, and everything that plays or draws a clip honours its trim span, poster frame, mute and heading correction.

**Architecture:** The engine stores a person's settings as new optional fields on the existing `Photo` and `VoiceNote` entities (`cave-doc`), with setters and readers in `cave-photo` (`settings.rs`) and `cave-voice`, doors in `cave-wasm`, and depth/cloud/path doors that keep to the trim span. The web app keeps the rules engine-free (`lib/media-span.ts`, `lib/media-time.ts`, `lib/media-props.ts`, tested in Node), wires them into the registry (`lib/property-defs.ts`) with new controls (`info`, `datetime`, `cliptime`, relative "Shift all by"/"Turn all by") drawn by `RegistryGroup` and `CommonProps`, and shares one playhead (`lib/media-play.svelte.ts`) between `MediaPlayer.svelte`, the Photos panel, the phone viewer and the Map. Photos and voice notes leave `lib/inspectors.ts`: one or several are drawn from the registry on the desktop ribbon and the phone strip alike.

**Tech Stack:** Rust 2024 (cave-doc, cave-photo, cave-voice, cave-depth, cave-wasm, the Tauri app and its speech plugin: Swift, Kotlin), Svelte 5 runes, TypeScript, Node `--experimental-strip-types` check scripts.

**Spec:** `docs/superpowers/specs/2026-12-14-media-registry-design.md`. **Mockup:** `docs/prototypes/media-registry-mockup.html` (where it differs from the spec, the spec wins).

**User decisions (already made):**
- "Trim stores In and Out on the clip; the file is never cut; depth and measurements outside the span stay, hidden."
- "Poster frame stores a time; unset is the middle of the trim span; a trim handle past the poster pulls it to the nearest edge."
- "Mute is playback only: the file, exports and sync copies keep their sound."
- "Heading keeps the reading and stores a turn; a clip's whole track turns; the field shows the value at the trim In; several picked: Turn all by ±N°; no reading: Type one…, stored as given, never a turn."
- "Tilt works the same way: measured plus a correction; Type one… for an item with none."
- "Times: one picked takes a typed date and time; several: Shift all by ±h min; typed in the item's own offset, else the device's; off its trip's date: the Trip stays and a note offers Move to <trip>."
- "Transcript language lists the device's on-device languages, default the device language; changing it does not re-transcribe; Transcribe again does (one undo step); a language this device lacks shows greyed and keeps its text."
- "Phone clip viewer: the bar is a plain scrubber; a Trim button shows the handles until Done."
- "Desktop Play shows the clip in the Photos panel and opens that panel if it is closed."
- "Ribbon width: Info and By keep their own groups; groups fold at the right as usual, but the Clip group never folds."
- "Four pieces, media first" (this plan is piece one; stations/shots/drawn gaps, trips/members/scans, sheets/frames/grids/halo come later).
- "Stay on branch feat/clip-lidar; no new branch."

**Ground rules for every task** (from `CLAUDE.md`):
- Toolchain first on PATH: `export PATH=/opt/homebrew/opt/rustup/bin:$PATH`.
- Rust checks before a Rust commit: `cargo fmt -p <crate>` (never the whole workspace), `cargo clippy --all-targets -- -D warnings`, `cargo test -p <crate>`, the wasm32 line, `python3 tools/make_code_index.py` then `--check`.
- Web checks before a web commit: `cd apps/web && npx svelte-check` (0 errors) and the task's check script.
- A task touching `apps/desktop` also runs `cd apps/desktop/src-tauri && cargo test && cargo clippy --all-targets -- -D warnings`.
- Field names are permanent: new ones go in `crates/cave-doc/tests/field-names.lock` in the same commit. New optional fields on an existing entity are not a format change (`FORMAT_VERSION` stays 2, unknown fields are carried: `cave-oplog/src/row.rs` `unknown_rows_are_carried_not_refused`), so no museum folder is added; `cargo test -p cave-sqlite --test museum` must still pass.
- Each edit is one undo step in its panel: photo edits in `photos`, voice-note edits in `notes`.
- Ribbon content fits `--ribbon-body` (two short rows); the ribbon never changes height.

The wasm32 line (used as "the wasm32 build" below):

```bash
cargo build --target wasm32-unknown-unknown -p cave-id -p cave-store -p cave-log -p cave-geom -p cave-doc -p cave-survey -p cave-notebook -p cave-scans -p cave-pattern -p cave-snap -p cave-geo -p cave-oplog -p cave-shield -p cave-photo -p cave-depth -p cave-voice -p cave-team -p cave-fold -p cave-cloudwalls
```

---

## File map

| File | Status | Job |
|---|---|---|
| `crates/cave-doc/src/field.rs` | modify | 9 new fields (`PhotoTrimIn` … `NoteLanguage`) and their kinds/types |
| `crates/cave-doc/tests/field-names.lock` | modify | the 9 names |
| `crates/cave-doc/tests/convergence.rs` | modify | the new fields merge in any order |
| `crates/cave-photo/src/settings.rs` | create | trip, time, heading/tilt turn and given, trim, poster, mute; `span_of`, `poster_of`, `heading_of`, `tilt_of` |
| `crates/cave-photo/src/lib.rs` | modify | `pub mod settings`; new `PhotoError`s; `PhotoInfo` gains the settings; retake clears what belonged to the old picture |
| `crates/cave-voice/src/lib.rs` | modify | `set_trip`, `set_recorded_at`, `set_language`; `NoteInfo.language` |
| `crates/cave-depth/src/lib.rs` | modify | `DepthFile::cloud_between` |
| `crates/cave-wasm/src/photos.rs`, `voice.rs`, `depth.rs` | modify | doors; depth points and path keep to the span |
| `apps/web/src/lib/engine.ts` | modify | wrappers, `PhotoInfo`/`VoiceNoteInfo` fields |
| `apps/web/src/lib/media-span.ts` | create | engine-free: span, poster, trim drag, clip times, turned aim, shown track |
| `apps/web/src/lib/media-time.ts` | create | engine-free: offsets, typed times, shifts, trip-date note |
| `apps/web/src/lib/media-props.ts` | create | engine-free registry props for media |
| `apps/web/tests/media.check.ts` | create | Node tests for the three files above (and language choices) |
| `apps/web/src/lib/properties.ts` | modify | new controls, groups, `shift`/`several`/`gate`/`hint`, `shiftAll`, `relative` |
| `apps/web/src/lib/property-defs.ts` | modify | the media props wired to the engine |
| `apps/web/src/lib/caver-props.ts`, `voice-props.ts` | modify | By in its own group; Language and its choices |
| `apps/web/src/components/RegistryGroup.svelte`, `CommonProps.svelte` | modify | draw the new controls |
| `apps/web/src/lib/clip-play.ts` | create | keeps a video to its span, poster and mute |
| `apps/web/src/lib/media-play.svelte.ts` | create | the shared playhead |
| `apps/web/src/components/MediaPlayer.svelte` | create | Play/Pause, scrubber, trim track, waveform |
| `apps/web/src/components/Ribbon.svelte` | modify | `keep: true` groups never fold; photo/voice by the registry; Playback group |
| `apps/web/src/lib/ribbon-groups.ts`, `lib/pick-facts.ts` | modify | photos, clips, voice notes in the facts, titles, View and Transcribe again |
| `apps/web/src/components/PickWhat.svelte`, `PickActions.svelte` | modify | what a picked photo or note is; View, Transcribe again |
| `apps/web/src/lib/inspectors.ts` | modify | photo and voice entries removed |
| `apps/web/src/components/PhotoTab.svelte`, `VoiceNoteTab.svelte` | delete | replaced by the registry |
| `apps/web/src/panels/PhotosPanel.svelte`, `components/PhotoView.svelte`, `PhotoSheet.svelte` | modify | span, poster, mute, turn; Play opens the panel; phone Trim |
| `apps/web/src/lib/photo-directions.svelte.ts`, `lib/photo-files.ts` | modify | the Map's aim and sweep use the turn and span; meta line uses the corrected tilt |
| `apps/web/src/components/PhoneObjectSettings.svelte` | modify | media by the registry, compact player, one play per item, View |
| `apps/web/src/lib/voice.svelte.ts`, `lib/desktop.ts`, `components/VoiceNoteSheet.svelte` | modify | languages, seek, Transcribe again |
| `apps/web/src/lib/photos.svelte.ts` | modify | captures write the local offset |
| `apps/desktop/src-tauri/src/speech.rs`, `src/lib.rs` | modify | `speech_languages`; transcribe in a language (Mac) |
| `apps/desktop/src-tauri/plugins/tauri-plugin-speech-local/src/lib.rs`, `ios/Sources/SpeechLocalPlugin.swift`, `android/src/main/java/SpeechLocalPlugin.kt` | modify | languages; transcribe in a language (iPhone, Android) |
| `apps/web/package.json` | modify | `test:media` in `test` |
| `CLAUDE.md`, `apps/web/src/handbook/pages/photos.md`, `notes.md`, `docs/CODE-INDEX.md` | modify | docs |

---

### Task 1: The new fields in cave-doc

**Goal:** The nine fields the spec names exist with their kinds and value types, are locked as permanent names, and merge in any order.

**Files:**
- Modify: `crates/cave-doc/src/field.rs` (end of `enum Field`; `fn meta`)
- Modify: `crates/cave-doc/tests/field-names.lock` (append)
- Modify: `crates/cave-doc/tests/convergence.rs` (append)

**Acceptance Criteria:**
- [ ] `cargo test -p cave-doc` passes, including `field_names` (every field in the lock) and the new `media_settings_in_any_order_give_the_same_document`.
- [ ] `Field::PhotoMute` is `(Kind::Photo, ValueType::Flag)` and `Field::NoteLanguage` is `(Kind::VoiceNote, ValueType::Text)`; the other seven are `(Kind::Photo, ValueType::Number)`.
- [ ] `cargo test -p cave-sqlite --test museum` still passes (no format change).

**Verify:** `export PATH=/opt/homebrew/opt/rustup/bin:$PATH && cargo test -p cave-doc && cargo test -p cave-sqlite --test museum` → all `ok`, 0 failed.

**Steps:**

- [ ] **Step 1: Write the failing convergence test.** Append to `crates/cave-doc/tests/convergence.rs`:

```rust
/// Three editors trim, poster, mute and correct the direction of one clip, and set a voice note's language, on their
/// own copies (spec 2026-12-14-media-registry).
fn random_media_setting_ops(seed: u64) -> Vec<Op> {
    let mut rng = Rng(seed);
    let mut ids = SeqIds::new(17);
    let clip = ids.next_id();
    let note = ids.next_id();
    let mut all = Vec::new();
    for actor in 1..=3 {
        let mut d = Document::new(ActorId(actor));
        all.extend(
            d.edit(vec![
                Action::Create {
                    id: clip,
                    kind: Kind::Photo,
                },
                Action::Create {
                    id: note,
                    kind: Kind::VoiceNote,
                },
            ])
            .unwrap()
            .ops,
        );
        for _ in 0..25 {
            let field = [
                Field::PhotoTrimIn,
                Field::PhotoTrimOut,
                Field::PhotoPoster,
                Field::PhotoHeadingTurn,
                Field::PhotoTiltTurn,
                Field::PhotoHeadingGiven,
                Field::PhotoTiltGiven,
            ][rng.below(7)];
            let action = match rng.below(4) {
                0 => Action::Set {
                    id: clip,
                    field: Field::PhotoMute,
                    value: Value::Flag(rng.below(2) == 1),
                },
                1 => Action::Set {
                    id: note,
                    field: Field::NoteLanguage,
                    value: Value::Text(["en-US", "fr-FR", "de-DE"][rng.below(3)].into()),
                },
                2 => Action::Set {
                    id: clip,
                    field,
                    value: Value::Number(None),
                },
                _ => Action::Set {
                    id: clip,
                    field,
                    value: Value::Number(Some(rng.below(30) as f64)),
                },
            };
            all.extend(d.edit(vec![action]).unwrap().ops);
        }
    }
    all
}

#[test]
fn media_settings_in_any_order_give_the_same_document() {
    for seed in 1..=40u64 {
        let ops = random_media_setting_ops(seed);
        let mut rng = Rng(seed * 7_919);
        let mut reference = Document::new(ActorId(99));
        for op in &ops {
            reference.apply(op).unwrap();
        }
        for _ in 0..10 {
            let mut d = Document::new(ActorId(98));
            for op in shuffled(&ops, &mut rng) {
                d.apply(&op).unwrap();
            }
            assert_eq!(d, reference, "seed {seed}");
        }
    }
    assert_eq!(
        (Field::PhotoMute.kind(), Field::PhotoMute.value_type()),
        (Kind::Photo, cave_doc::ValueType::Flag)
    );
    assert_eq!(
        (Field::NoteLanguage.kind(), Field::NoteLanguage.value_type()),
        (Kind::VoiceNote, cave_doc::ValueType::Text)
    );
    for f in [
        Field::PhotoTrimIn,
        Field::PhotoTrimOut,
        Field::PhotoPoster,
        Field::PhotoHeadingTurn,
        Field::PhotoTiltTurn,
        Field::PhotoHeadingGiven,
        Field::PhotoTiltGiven,
    ] {
        assert_eq!(
            (f.kind(), f.value_type()),
            (Kind::Photo, cave_doc::ValueType::Number),
            "{f:?}"
        );
    }
}
```

- [ ] **Step 2: Run it to see it fail.**

Run: `export PATH=/opt/homebrew/opt/rustup/bin:$PATH && cargo test -p cave-doc --test convergence media_settings`
Expected: compile error, `no variant or associated item named PhotoTrimIn found for enum Field`.

- [ ] **Step 3: Add the fields.** In `crates/cave-doc/src/field.rs`, replace

```rust
    /// The prefix its clashing station names were given; empty when both names were kept.
    FoldPrefix,
}
```

with

```rust
    /// The prefix its clashing station names were given; empty when both names were kept.
    FoldPrefix,
    /// Where a clip starts playing, seconds into its file (a person's trim: the file is never cut). `None`: its start.
    PhotoTrimIn,
    /// Where a clip stops playing, seconds into its file. `None`: its end. Depth points and saved measurements outside
    /// the span stay in the cave, unseen, and come back when the span is widened.
    PhotoTrimOut,
    /// The clip's poster frame, seconds into its file. `None`: the middle of the trim span.
    PhotoPoster,
    /// The clip plays without sound. Playback only: the file, exports and sync copies keep their sound.
    PhotoMute,
    /// A person's correction of the measured heading, degrees (within ±180). `PhotoHeading` keeps the reading; a clip's
    /// whole direction track turns by this.
    PhotoHeadingTurn,
    /// A person's correction of the measured tilt, degrees.
    PhotoTiltTurn,
    /// A heading a person typed for a photo with no reading, degrees magnetic. Never a turn of a reading that does not
    /// exist; ignored while `PhotoHeading` holds a reading.
    PhotoHeadingGiven,
    /// A tilt a person typed for a photo with no reading, degrees. Ignored while `PhotoTilt` holds a reading.
    PhotoTiltGiven,
    /// The language the voice note's transcript is made in (BCP-47, `en-US`); empty: the device's own language.
    NoteLanguage,
}
```

and in `fn meta`, replace

```rust
            FoldCaveId | FoldCaveName | FoldFromDevice | FoldPrefix => (K::CaveFold, V::Text),
```

with

```rust
            FoldCaveId | FoldCaveName | FoldFromDevice | FoldPrefix => (K::CaveFold, V::Text),
            PhotoTrimIn | PhotoTrimOut | PhotoPoster => (K::Photo, V::Number),
            PhotoMute => (K::Photo, V::Flag),
            PhotoHeadingTurn | PhotoTiltTurn | PhotoHeadingGiven | PhotoTiltGiven => {
                (K::Photo, V::Number)
            }
            NoteLanguage => (K::VoiceNote, V::Text),
```

- [ ] **Step 4: Lock the names.** Run `FIELD_LOCK_ADD=1 cargo test -p cave-doc --test field_names`, then check that `crates/cave-doc/tests/field-names.lock` ends with exactly these lines (the script appends; never edit older lines):

```
PhotoTrimIn Photo Number
PhotoTrimOut Photo Number
PhotoPoster Photo Number
PhotoMute Photo Flag
PhotoHeadingTurn Photo Number
PhotoTiltTurn Photo Number
PhotoHeadingGiven Photo Number
PhotoTiltGiven Photo Number
NoteLanguage VoiceNote Text
```

- [ ] **Step 5: Run the tests.**

```bash
export PATH=/opt/homebrew/opt/rustup/bin:$PATH
cargo fmt -p cave-doc
cargo test -p cave-doc
cargo test -p cave-sqlite --test museum
cargo clippy -p cave-doc --all-targets -- -D warnings
python3 tools/make_code_index.py && python3 tools/make_code_index.py --check
```

Expected: all pass; clippy clean; the index check prints nothing wrong.

- [ ] **Step 6: Commit**

```bash
git add crates/cave-doc/src/field.rs crates/cave-doc/tests/field-names.lock crates/cave-doc/tests/convergence.rs docs/CODE-INDEX.md
git commit -m "feat(doc): photo trim, poster, mute, heading and tilt corrections; voice note language

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>"
```

---

### Task 2: cave-photo settings (trip, time, heading and tilt, trim, poster, mute)

**Goal:** `crates/cave-photo/src/settings.rs` holds every new setter and reader with the spec's rules, `PhotoInfo` carries them, and the rules are proven by unit and two-device tests.

**Files:**
- Create: `crates/cave-photo/src/settings.rs`
- Modify: `crates/cave-photo/src/lib.rs` (module and re-exports near `pub mod place;`, `PhotoError` and its `Display`, `PhotoInfo`, `Resolver::info`, `retake`)

**Acceptance Criteria:**
- [ ] `cargo test -p cave-photo` passes, including the new tests in `settings.rs`.
- [ ] A turn wraps to ±180 and the reading stays in `PhotoHeading`; `PhotoInfo.shown_heading` is measured + turn + declination.
- [ ] A photo with no reading: `turn_heading` writes nothing, `set_heading_turn` is refused (`NoReading`), `set_heading_given` stores the typed heading; a photo with a reading refuses a given heading (`HasReading`).
- [ ] `set_trim` keeps In ≤ Out within 0..length, refuses a span under 0.1 s (`BadTrim`) and pulls a poster outside the span to its nearest end in the same edit; `poster_of` is the middle when unset.
- [ ] Two devices trimming and postering at once end with the same document, and the shown poster lies in the shown span.
- [ ] `cargo test -p cave-photo`, `cargo test -p cave-wasm` (unchanged doors still compile) and the wasm32 build pass.

**Verify:** `export PATH=/opt/homebrew/opt/rustup/bin:$PATH && cargo test -p cave-photo && cargo test -p cave-wasm` → 0 failed.

**Steps:**

- [ ] **Step 1: Write `crates/cave-photo/src/settings.rs` with its tests first** (the functions below the tests are written in Step 3; this step creates the file with the module doc, the `use`s and the test module only):

```rust
//! A person's settings on a photo or clip after it was taken (spec 2026-12-14-media-registry): the trip it was on, when
//! it was taken, a correction of the measured heading and tilt (kept as a turn: the reading never changes), a heading or
//! tilt typed for a photo with no reading (kept as given, never as a turn of a reading that does not exist), and a
//! clip's trim span, poster frame and mute. The clip file is never cut: playback, depth and measuring use the span.

use crate::{PhotoError, photo_entity, set};
use cave_doc::{Action, Document, Entity, Field, Kind, Value};
use cave_id::Id;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{NewPhoto, Resolver, add, display_heading};
    use cave_doc::ActorId;
    use cave_survey::survey_order;

    fn cave() -> Document {
        let path = format!(
            "{}/../cave-survey/tests/golden/PlumblinePit.json",
            env!("CARGO_MANIFEST_DIR")
        );
        cave_fixture::from_shot_list(&std::fs::read_to_string(path).unwrap(), ActorId(1)).unwrap()
    }

    /// Applies actions as one edit (nothing when there are none).
    macro_rules! go {
        ($doc:ident, $actions:expr $(,)?) => {{
            let actions: Vec<Action> = $actions;
            if !actions.is_empty() {
                $doc.edit(actions).unwrap();
            }
        }};
    }

    fn a2(doc: &Document) -> Id {
        survey_order(doc)
            .into_iter()
            .find(|(_, l)| l == "A2")
            .unwrap()
            .0
    }

    /// Adds a photo at A2 (a clip when `seconds` is given) and gives its id.
    fn photo(
        doc: &mut Document,
        name: &str,
        heading: Option<f64>,
        tilt: Option<f64>,
        seconds: Option<f64>,
    ) -> Id {
        let id = Id::from_name(name);
        let p = NewPhoto {
            ext: if seconds.is_some() { "mov" } else { "jpg" }.into(),
            sha: "ab".repeat(32),
            size: 1000,
            station: Some(a2(doc)),
            heading,
            tilt,
            seconds,
            ..NewPhoto::default()
        };
        go!(doc, add(doc, id, &p).unwrap());
        id
    }

    #[test]
    fn turns_wrap_and_times_are_checked() {
        assert_eq!(wrap_turn(190.0), -170.0);
        assert_eq!(wrap_turn(-190.0), 170.0);
        assert_eq!(wrap_turn(-180.0), 180.0);
        assert_eq!(wrap_turn(540.0), 180.0);
        assert!(is_time("2026-12-13T14:05:00-05:00"));
        assert!(is_time("2026-12-13T15:00:00Z"));
        assert!(is_time("2026-12-13T14:05"));
        assert!(!is_time("yesterday"));
        assert!(!is_time("2026-12-13"));
    }

    #[test]
    fn a_correction_turns_the_reading_and_keeps_it() {
        let mut doc = cave();
        let p = photo(&mut doc, "turn-1", Some(350.0), Some(5.0), None);
        go!(doc, set_heading_turn(&doc, p, Some(20.0)).unwrap());
        assert_eq!(heading_of(doc.entity(p).unwrap()), Some(10.0));
        go!(doc, turn_heading(&doc, &[p], 200.0).unwrap());
        let e = doc.entity(p).unwrap();
        assert_eq!(e.number(Field::PhotoHeadingTurn), Some(-140.0), "220 wraps to -140");
        assert_eq!(heading_of(e), Some(210.0));
        let info = Resolver::new(&doc).info(p).unwrap();
        assert_eq!(info.heading, Some(350.0), "the reading is kept");
        assert_eq!(info.heading_turn, -140.0);
        assert_eq!(info.shown_heading, display_heading(Some(210.0), info.declination));
        go!(doc, set_heading_turn(&doc, p, None).unwrap());
        assert_eq!(heading_of(doc.entity(p).unwrap()), Some(350.0), "cleared: the reading again");
        assert!(set_heading_turn(&doc, p, Some(0.0)).unwrap().is_empty(), "no turn is no turn");
        go!(doc, set_tilt_turn(&doc, p, Some(90.0)).unwrap());
        assert_eq!(tilt_of(doc.entity(p).unwrap()), Some(90.0), "a tilt stays within ±90");
        go!(doc, turn_tilt(&doc, &[p], -100.0).unwrap());
        assert_eq!(tilt_of(doc.entity(p).unwrap()), Some(-5.0));
        assert_eq!(
            set_heading_given(&doc, p, Some(12.0)),
            Err(PhotoError::HasReading),
            "a photo with a reading takes a turn, never a given heading"
        );
    }

    #[test]
    fn a_photo_with_no_bearing_never_gets_one_invented() {
        let mut doc = cave();
        let p = photo(&mut doc, "pitch-1", None, Some(-84.0), None);
        assert!(turn_heading(&doc, &[p], 15.0).unwrap().is_empty(), "nothing to turn");
        assert_eq!(set_heading_turn(&doc, p, Some(5.0)), Err(PhotoError::NoReading));
        assert_eq!(heading_of(doc.entity(p).unwrap()), None);
        assert_eq!(Resolver::new(&doc).info(p).unwrap().shown_heading, None);
        go!(doc, set_heading_given(&doc, p, Some(-30.0)).unwrap());
        assert_eq!(heading_of(doc.entity(p).unwrap()), Some(330.0), "typed: stored as given");
        assert_eq!(doc.entity(p).unwrap().number(Field::PhotoHeadingTurn), None);
        go!(doc, turn_heading(&doc, &[p], 40.0).unwrap());
        assert_eq!(heading_of(doc.entity(p).unwrap()), Some(10.0), "a given heading turns with the rest");
        go!(doc, set_heading_given(&doc, p, None).unwrap());
        assert_eq!(heading_of(doc.entity(p).unwrap()), None);
        let q = photo(&mut doc, "no-tilt", None, None, None);
        assert!(turn_tilt(&doc, &[q], 3.0).unwrap().is_empty());
        go!(doc, set_tilt_given(&doc, q, Some(-120.0)).unwrap());
        assert_eq!(tilt_of(doc.entity(q).unwrap()), Some(-90.0));
    }

    #[test]
    fn a_trim_keeps_its_span_and_pulls_the_poster_in() {
        let mut doc = cave();
        let c = photo(&mut doc, "clip-trim", Some(200.0), Some(0.0), Some(24.0));
        let e = |doc: &Document| doc.entity(c).unwrap().clone();
        assert_eq!(span_of(&e(&doc)), Some([0.0, 24.0]));
        assert_eq!(poster_of(&e(&doc)), Some(12.0), "unset: the middle");
        go!(doc, set_trim(&doc, c, Some(2.0), Some(10.0)).unwrap());
        assert_eq!(span_of(&e(&doc)), Some([2.0, 10.0]));
        assert_eq!(poster_of(&e(&doc)), Some(6.0));
        go!(doc, set_poster(&doc, c, Some(8.0)).unwrap());
        let acts = set_trim(&doc, c, Some(9.0), None).unwrap();
        assert!(
            acts.iter().any(|a| matches!(a, Action::Set { field: Field::PhotoPoster, value: Value::Number(Some(p)), .. } if *p == 9.0)),
            "the poster is pulled to the new In in the same edit"
        );
        go!(doc, acts);
        assert_eq!(span_of(&e(&doc)), Some([9.0, 24.0]));
        assert_eq!(e(&doc).number(Field::PhotoTrimOut), None, "an end at the clip's end is stored as unset");
        assert_eq!(set_trim(&doc, c, Some(5.0), Some(5.05)), Err(PhotoError::BadTrim));
        go!(doc, set_trim(&doc, c, Some(-3.0), Some(99.0)).unwrap());
        assert_eq!(span_of(&e(&doc)), Some([0.0, 24.0]), "kept within the clip");
        go!(doc, set_poster(&doc, c, Some(30.0)).unwrap());
        assert_eq!(poster_of(&e(&doc)), Some(24.0));
        go!(doc, set_mute(&doc, &[c], true).unwrap());
        let info = Resolver::new(&doc).info(c).unwrap();
        assert!(info.mute);
        assert_eq!((info.span, info.poster_at), (Some([0.0, 24.0]), Some(24.0)));
        let still = photo(&mut doc, "still-trim", None, None, None);
        assert_eq!(set_trim(&doc, still, Some(1.0), None), Err(PhotoError::NotAClip));
        assert_eq!(set_mute(&doc, &[still], true), Err(PhotoError::NotAClip));
        assert_eq!(span_of(doc.entity(still).unwrap()), None);
    }

    #[test]
    fn two_devices_trimming_at_once_agree_and_the_poster_stays_in_the_span() {
        let mut base = cave();
        let c = photo(&mut base, "clip-merge", Some(10.0), None, Some(24.0));
        let mut a = Document::from_json(&base.to_json(), ActorId(10)).unwrap();
        let mut b = Document::from_json(&base.to_json(), ActorId(20)).unwrap();
        go!(a, set_trim(&a, c, Some(12.0), None).unwrap());
        go!(b, set_trim(&b, c, None, Some(6.0)).unwrap());
        go!(b, set_poster(&b, c, Some(3.0)).unwrap());
        let (oa, ob) = (a.take_outbox(), b.take_outbox());
        for op in &ob {
            a.apply(op).unwrap();
        }
        for op in &oa {
            b.apply(op).unwrap();
        }
        assert_eq!(a, b);
        let e = a.entity(c).unwrap();
        assert_eq!(span_of(e), Some([6.0, 12.0]), "ends set past each other are taken in order");
        assert_eq!(poster_of(e), Some(6.0), "the poster is shown inside the span");
    }

    #[test]
    fn trip_and_time() {
        let mut doc = cave();
        let p = photo(&mut doc, "trip-time", None, None, None);
        let trip = Id::from_name("trip-media");
        go!(
            doc,
            vec![Action::Create {
                id: trip,
                kind: Kind::Trip
            }]
        );
        go!(doc, set_trip(&doc, &[p], Some(trip)).unwrap());
        assert_eq!(doc.entity(p).unwrap().reference(Field::PhotoTrip), Some(trip));
        assert!(set_trip(&doc, &[p], Some(trip)).unwrap().is_empty(), "already on it");
        assert_eq!(set_trip(&doc, &[p], Some(a2(&doc))), Err(PhotoError::NotATrip));
        go!(doc, set_trip(&doc, &[p], None).unwrap());
        assert_eq!(doc.entity(p).unwrap().reference(Field::PhotoTrip), None);
        go!(doc, set_taken_at(&doc, p, " 2026-12-13T14:05:00-05:00 ").unwrap());
        assert_eq!(Resolver::new(&doc).info(p).unwrap().taken_at, "2026-12-13T14:05:00-05:00");
        assert_eq!(set_taken_at(&doc, p, "soon"), Err(PhotoError::BadTime));
    }
}
```

- [ ] **Step 2: Wire the module and run to see it fail.** In `crates/cave-photo/src/lib.rs` replace `pub mod place;` with:

```rust
pub mod place;
pub mod settings;

pub use settings::{
    MIN_SPAN, heading_of, is_time, poster_of, set_heading_given, set_heading_turn, set_mute,
    set_poster, set_taken_at, set_tilt_given, set_tilt_turn, set_trim, set_trip, span_of,
    tilt_of, turn_heading, turn_tilt, wrap_turn,
};
```

Run: `export PATH=/opt/homebrew/opt/rustup/bin:$PATH && cargo test -p cave-photo settings`
Expected: compile errors (`unresolved imports settings::MIN_SPAN`, …).

- [ ] **Step 3: Write the functions.** In `crates/cave-photo/src/settings.rs`, insert between the `use` lines and `#[cfg(test)]`:

```rust
/// The shortest trim span kept, seconds: a narrower one (two devices trimmed past each other) plays the whole clip.
pub const MIN_SPAN: f64 = 0.1;

/// An angle as a turn: above -180, up to 180 degrees.
pub fn wrap_turn(deg: f64) -> f64 {
    let d = (deg + 180.0).rem_euclid(360.0) - 180.0;
    if d == -180.0 { 180.0 } else { d }
}

/// True for a time as the app writes it: `YYYY-MM-DDTHH:MM`, then optional seconds and offset, at most 40 characters.
pub fn is_time(s: &str) -> bool {
    let b = s.as_bytes();
    if b.len() < 16 || b.len() > 40 {
        return false;
    }
    let digits = |r: std::ops::Range<usize>| b[r].iter().all(u8::is_ascii_digit);
    digits(0..4)
        && b[4] == b'-'
        && digits(5..7)
        && b[7] == b'-'
        && digits(8..10)
        && b[10] == b'T'
        && digits(11..13)
        && b[13] == b':'
        && digits(14..16)
}

fn trip_ok(doc: &Document, trip: Option<Id>) -> Result<(), PhotoError> {
    if let Some(t) = trip {
        doc.entity(t)
            .filter(|e| e.kind() == Kind::Trip)
            .ok_or(PhotoError::NotATrip)?;
    }
    Ok(())
}

/// Moves photos to another trip (`None`: no trip). A photo already on it is left.
pub fn set_trip(doc: &Document, photos: &[Id], trip: Option<Id>) -> Result<Vec<Action>, PhotoError> {
    trip_ok(doc, trip)?;
    let mut out = Vec::new();
    for &p in photos {
        if photo_entity(doc, p)?.reference(Field::PhotoTrip) != trip {
            out.push(set(p, Field::PhotoTrip, Value::Ref(trip)));
        }
    }
    Ok(out)
}

/// Sets when a photo was taken: ISO 8601 as the app writes it, with the offset of the zone it was taken in ([`is_time`]);
/// empty clears it. Display only: it never orders anything.
pub fn set_taken_at(doc: &Document, photo: Id, iso: &str) -> Result<Vec<Action>, PhotoError> {
    let e = photo_entity(doc, photo)?;
    let t = iso.trim();
    if !t.is_empty() && !is_time(t) {
        return Err(PhotoError::BadTime);
    }
    Ok(if e.text(Field::PhotoTakenAt) == t {
        Vec::new()
    } else {
        vec![set(photo, Field::PhotoTakenAt, Value::Text(t.into()))]
    })
}

/// The heading a photo is shown with, degrees magnetic before the declination: the reading turned by a person's
/// correction, or the heading a person typed for a photo with no reading. `None`: no bearing (nothing invents one).
pub fn heading_of(e: &Entity) -> Option<f64> {
    match e.number(Field::PhotoHeading) {
        Some(h) => Some((h + e.number(Field::PhotoHeadingTurn).unwrap_or(0.0)).rem_euclid(360.0)),
        None => e.number(Field::PhotoHeadingGiven).map(|g| g.rem_euclid(360.0)),
    }
}

/// The tilt a photo is shown with: the reading with a person's correction, or the tilt typed for a photo with none; within ±90.
pub fn tilt_of(e: &Entity) -> Option<f64> {
    match e.number(Field::PhotoTilt) {
        Some(t) => Some((t + e.number(Field::PhotoTiltTurn).unwrap_or(0.0)).clamp(-90.0, 90.0)),
        None => e.number(Field::PhotoTiltGiven).map(|g| g.clamp(-90.0, 90.0)),
    }
}

/// Sets the correction of a photo's measured heading (degrees, kept within ±180; `None` or 0 removes it). Refused for a
/// photo with no reading: a correction of nothing would invent a bearing.
pub fn set_heading_turn(doc: &Document, photo: Id, turn: Option<f64>) -> Result<Vec<Action>, PhotoError> {
    let e = photo_entity(doc, photo)?;
    if e.number(Field::PhotoHeading).is_none() {
        return Err(PhotoError::NoReading);
    }
    let t = turn
        .filter(|t| t.is_finite())
        .map(wrap_turn)
        .filter(|t| t.abs() > 1e-9);
    Ok(if e.number(Field::PhotoHeadingTurn) == t {
        Vec::new()
    } else {
        vec![set(photo, Field::PhotoHeadingTurn, Value::Number(t))]
    })
}

/// Turns photos by `delta` degrees ("Turn all by"): a reading's correction grows by it, a given heading turns by it, a
/// photo with neither is left with none. Their differences are kept.
pub fn turn_heading(doc: &Document, photos: &[Id], delta: f64) -> Result<Vec<Action>, PhotoError> {
    if !delta.is_finite() {
        return Err(PhotoError::BadAngle);
    }
    let mut out = Vec::new();
    for &p in photos {
        let e = photo_entity(doc, p)?;
        if e.number(Field::PhotoHeading).is_some() {
            let now = e.number(Field::PhotoHeadingTurn).unwrap_or(0.0);
            out.extend(set_heading_turn(doc, p, Some(now + delta))?);
        } else if let Some(g) = e.number(Field::PhotoHeadingGiven) {
            out.push(set(p, Field::PhotoHeadingGiven, Value::Number(Some((g + delta).rem_euclid(360.0)))));
        }
    }
    Ok(out)
}

/// Sets the heading of a photo that has no reading (degrees magnetic; `None` clears it): stored as given. Refused for a
/// photo with a reading, which takes a correction instead ([`set_heading_turn`]).
pub fn set_heading_given(doc: &Document, photo: Id, magnetic: Option<f64>) -> Result<Vec<Action>, PhotoError> {
    let e = photo_entity(doc, photo)?;
    if e.number(Field::PhotoHeading).is_some() {
        return Err(PhotoError::HasReading);
    }
    let g = magnetic.filter(|h| h.is_finite()).map(|h| h.rem_euclid(360.0));
    Ok(if e.number(Field::PhotoHeadingGiven) == g {
        Vec::new()
    } else {
        vec![set(photo, Field::PhotoHeadingGiven, Value::Number(g))]
    })
}

/// Sets the correction of a photo's measured tilt (degrees; `None` or 0 removes it). Refused for a photo with no reading.
pub fn set_tilt_turn(doc: &Document, photo: Id, turn: Option<f64>) -> Result<Vec<Action>, PhotoError> {
    let e = photo_entity(doc, photo)?;
    if e.number(Field::PhotoTilt).is_none() {
        return Err(PhotoError::NoReading);
    }
    let t = turn
        .filter(|t| t.is_finite())
        .map(|t| t.clamp(-180.0, 180.0))
        .filter(|t| t.abs() > 1e-9);
    Ok(if e.number(Field::PhotoTiltTurn) == t {
        Vec::new()
    } else {
        vec![set(photo, Field::PhotoTiltTurn, Value::Number(t))]
    })
}

/// Tilts photos by `delta` degrees ("Tilt all by"): a reading's correction grows by it, a given tilt moves by it (within
/// ±90), a photo with neither is left with none.
pub fn turn_tilt(doc: &Document, photos: &[Id], delta: f64) -> Result<Vec<Action>, PhotoError> {
    if !delta.is_finite() {
        return Err(PhotoError::BadAngle);
    }
    let mut out = Vec::new();
    for &p in photos {
        let e = photo_entity(doc, p)?;
        if e.number(Field::PhotoTilt).is_some() {
            let now = e.number(Field::PhotoTiltTurn).unwrap_or(0.0);
            out.extend(set_tilt_turn(doc, p, Some(now + delta))?);
        } else if let Some(g) = e.number(Field::PhotoTiltGiven) {
            out.push(set(p, Field::PhotoTiltGiven, Value::Number(Some((g + delta).clamp(-90.0, 90.0)))));
        }
    }
    Ok(out)
}

/// Sets the tilt of a photo that has no reading (degrees, within ±90; `None` clears it). Refused for a photo with a reading.
pub fn set_tilt_given(doc: &Document, photo: Id, tilt: Option<f64>) -> Result<Vec<Action>, PhotoError> {
    let e = photo_entity(doc, photo)?;
    if e.number(Field::PhotoTilt).is_some() {
        return Err(PhotoError::HasReading);
    }
    let g = tilt.filter(|t| t.is_finite()).map(|t| t.clamp(-90.0, 90.0));
    Ok(if e.number(Field::PhotoTiltGiven) == g {
        Vec::new()
    } else {
        vec![set(photo, Field::PhotoTiltGiven, Value::Number(g))]
    })
}

/// A clip's length in seconds, or `NotAClip` for a still.
fn clip_len(e: &Entity) -> Result<f64, PhotoError> {
    e.number(Field::PhotoSeconds)
        .filter(|s| *s > 0.0)
        .ok_or(PhotoError::NotAClip)
}

/// The part of a clip that plays, `[in, out]` seconds: unset ends are the clip's ends; ends set past each other (two
/// devices trimmed at once) are taken in order; a span narrower than [`MIN_SPAN`] plays the whole clip. `None` for a still.
pub fn span_of(e: &Entity) -> Option<[f64; 2]> {
    let len = e.number(Field::PhotoSeconds).filter(|s| *s > 0.0)?;
    let a = e.number(Field::PhotoTrimIn).unwrap_or(0.0).clamp(0.0, len);
    let b = e.number(Field::PhotoTrimOut).unwrap_or(len).clamp(0.0, len);
    let (lo, hi) = if a <= b { (a, b) } else { (b, a) };
    Some(if hi - lo < MIN_SPAN { [0.0, len] } else { [lo, hi] })
}

/// The poster frame shown, seconds: the one set, pulled into the span, else the middle of the span. `None` for a still.
pub fn poster_of(e: &Entity) -> Option<f64> {
    let [a, b] = span_of(e)?;
    Some(e.number(Field::PhotoPoster).map_or((a + b) / 2.0, |p| p.clamp(a, b)))
}

/// Trims a clip to `[start, end]` seconds (`None`: that end of the clip). Both are kept within the clip and a span under
/// [`MIN_SPAN`] is refused. An end at the clip's own end is stored as unset. A poster frame left outside the new span is
/// pulled to its nearest end in the same edit. The file is never cut.
pub fn set_trim(doc: &Document, photo: Id, start: Option<f64>, end: Option<f64>) -> Result<Vec<Action>, PhotoError> {
    let e = photo_entity(doc, photo)?;
    let len = clip_len(e)?;
    let fin = |v: Option<f64>| v.filter(|x| x.is_finite()).map(|x| x.clamp(0.0, len));
    let (a, b) = (fin(start), fin(end));
    let (lo, hi) = (a.unwrap_or(0.0), b.unwrap_or(len));
    if hi - lo < MIN_SPAN {
        return Err(PhotoError::BadTrim);
    }
    let a = a.filter(|x| *x > 0.0);
    let b = b.filter(|x| *x < len);
    let mut out = Vec::new();
    if e.number(Field::PhotoTrimIn) != a {
        out.push(set(photo, Field::PhotoTrimIn, Value::Number(a)));
    }
    if e.number(Field::PhotoTrimOut) != b {
        out.push(set(photo, Field::PhotoTrimOut, Value::Number(b)));
    }
    if let Some(p) = e.number(Field::PhotoPoster)
        && !(lo..=hi).contains(&p)
    {
        out.push(set(photo, Field::PhotoPoster, Value::Number(Some(p.clamp(lo, hi)))));
    }
    Ok(out)
}

/// Sets a clip's poster frame (seconds, pulled into its span; `None`: the middle of the span).
pub fn set_poster(doc: &Document, photo: Id, at: Option<f64>) -> Result<Vec<Action>, PhotoError> {
    let e = photo_entity(doc, photo)?;
    clip_len(e)?;
    let [a, b] = span_of(e).ok_or(PhotoError::NotAClip)?;
    let p = at.filter(|x| x.is_finite()).map(|x| x.clamp(a, b));
    Ok(if e.number(Field::PhotoPoster) == p {
        Vec::new()
    } else {
        vec![set(photo, Field::PhotoPoster, Value::Number(p))]
    })
}

/// Makes clips play without sound, or with it again. Playback only: the files keep their sound.
pub fn set_mute(doc: &Document, photos: &[Id], on: bool) -> Result<Vec<Action>, PhotoError> {
    let mut out = Vec::new();
    for &p in photos {
        let e = photo_entity(doc, p)?;
        clip_len(e)?;
        if e.flag(Field::PhotoMute) != on {
            out.push(set(p, Field::PhotoMute, Value::Flag(on)));
        }
    }
    Ok(out)
}
```

- [ ] **Step 4: New errors.** In `crates/cave-photo/src/lib.rs`, in `pub enum PhotoError`, replace

```rust
    /// A measurement outside its clip's time, or with a pick that is not a number.
    BadMeasure,
}
```

with

```rust
    /// A measurement outside its clip's time, or with a pick that is not a number.
    BadMeasure,
    /// A correction of a heading or tilt the photo has no reading of (that would invent one).
    NoReading,
    /// A heading or tilt typed as given for a photo that has a reading (it takes a correction instead).
    HasReading,
    /// A time that is not ISO 8601 as the app writes it.
    BadTime,
    /// A trim span shorter than [`MIN_SPAN`].
    BadTrim,
    /// A turn that is not a number.
    BadAngle,
}
```

and in `impl std::fmt::Display for PhotoError` replace

```rust
            PhotoError::BadMeasure => "that measurement is outside the clip",
```

with

```rust
            PhotoError::BadMeasure => "that measurement is outside the clip",
            PhotoError::NoReading => "it has no reading to correct: press Type one… first",
            PhotoError::HasReading => "it has a reading: a typed value corrects it",
            PhotoError::BadTime => "not a date and time",
            PhotoError::BadTrim => "the trimmed clip must last at least a tenth of a second",
            PhotoError::BadAngle => "not a number of degrees",
```

- [ ] **Step 5: `PhotoInfo` carries the settings.** In `crates/cave-photo/src/lib.rs` replace

```rust
    /// Its size in bytes when it was added.
    pub size: u64,
}

/// Answers "which station is this photo at" for a cave, with the survey order worked out once.
```

with

```rust
    /// Its size in bytes when it was added.
    pub size: u64,
    /// A person's correction of the measured heading, degrees (0: none).
    pub heading_turn: f64,
    /// The heading a person typed for a photo with no reading, degrees magnetic, or `None`.
    pub heading_given: Option<f64>,
    /// A person's correction of the measured tilt, degrees (0: none).
    pub tilt_turn: f64,
    /// The tilt a person typed for a photo with no reading, or `None`.
    pub tilt_given: Option<f64>,
    /// The tilt shown: the reading with its correction, or the one typed ([`tilt_of`]).
    pub shown_tilt: Option<f64>,
    /// A clip's trim start as set, seconds (`None`: its start).
    pub trim_in: Option<f64>,
    /// A clip's trim end as set, seconds (`None`: its end).
    pub trim_out: Option<f64>,
    /// A clip's poster frame as set, seconds (`None`: the middle of the span).
    pub poster: Option<f64>,
    /// The part of a clip that plays, `[in, out]` seconds ([`span_of`]); `None` for a still.
    pub span: Option<[f64; 2]>,
    /// The poster frame shown ([`poster_of`]); `None` for a still.
    pub poster_at: Option<f64>,
    /// The clip plays without sound.
    pub mute: bool,
}

/// Answers "which station is this photo at" for a cave, with the survey order worked out once.
```

and in `Resolver::info` replace

```rust
            shown_heading: display_heading(heading, declination),
```

with

```rust
            shown_heading: display_heading(heading_of(e), declination),
```

and replace

```rust
            size: e.number(Field::PhotoSize).unwrap_or(0.0) as u64,
        })
    }

    /// Every photo of the cave: by station in survey order
```

with

```rust
            size: e.number(Field::PhotoSize).unwrap_or(0.0) as u64,
            heading_turn: e.number(Field::PhotoHeadingTurn).unwrap_or(0.0),
            heading_given: e.number(Field::PhotoHeadingGiven),
            tilt_turn: e.number(Field::PhotoTiltTurn).unwrap_or(0.0),
            tilt_given: e.number(Field::PhotoTiltGiven),
            shown_tilt: tilt_of(e),
            trim_in: e.number(Field::PhotoTrimIn),
            trim_out: e.number(Field::PhotoTrimOut),
            poster: e.number(Field::PhotoPoster),
            span: span_of(e),
            poster_at: poster_of(e),
            mute: e.flag(Field::PhotoMute),
        })
    }

    /// Every photo of the cave: by station in survey order
```

(The `heading` local stays: `PhotoInfo.heading` is still the reading as measured.)

- [ ] **Step 6: A retake clears what belonged to the old picture.** In `retake`, replace

```rust
        set(photo, Field::PhotoSeconds, Value::Number(p.seconds)),
    ]);
    Ok(out)
```

with

```rust
        set(photo, Field::PhotoSeconds, Value::Number(p.seconds)),
    ]);
    // the trim, poster and corrections were for the old picture's time and readings (mute, a preference, stays)
    let e = photo_entity(doc, photo)?;
    for f in [
        Field::PhotoTrimIn,
        Field::PhotoTrimOut,
        Field::PhotoPoster,
        Field::PhotoHeadingTurn,
        Field::PhotoTiltTurn,
        Field::PhotoHeadingGiven,
        Field::PhotoTiltGiven,
    ] {
        if e.number(f).is_some() {
            out.push(set(photo, f, Value::Number(None)));
        }
    }
    Ok(out)
```

and append this test to `settings.rs`'s test module:

```rust
    #[test]
    fn a_retake_drops_the_old_pictures_trim_and_corrections() {
        let mut doc = cave();
        let c = photo(&mut doc, "clip-retake", Some(100.0), Some(2.0), Some(20.0));
        go!(doc, set_trim(&doc, c, Some(3.0), Some(9.0)).unwrap());
        go!(doc, set_heading_turn(&doc, c, Some(12.0)).unwrap());
        go!(doc, set_mute(&doc, &[c], true).unwrap());
        let again = NewPhoto {
            ext: "mov".into(),
            sha: "cd".repeat(32),
            size: 9,
            heading: Some(50.0),
            seconds: Some(8.0),
            ..NewPhoto::default()
        };
        go!(doc, crate::retake(&doc, c, &again).unwrap());
        let info = Resolver::new(&doc).info(c).unwrap();
        assert_eq!((info.span, info.heading_turn, info.mute), (Some([0.0, 8.0]), 0.0, true));
    }
```

- [ ] **Step 7: Run the tests and checks.**

```bash
export PATH=/opt/homebrew/opt/rustup/bin:$PATH
cargo fmt -p cave-photo
cargo test -p cave-photo
cargo test -p cave-wasm
cargo clippy -p cave-photo -p cave-wasm --all-targets -- -D warnings
cargo build --target wasm32-unknown-unknown -p cave-id -p cave-store -p cave-log -p cave-geom -p cave-doc -p cave-survey -p cave-notebook -p cave-scans -p cave-pattern -p cave-snap -p cave-geo -p cave-oplog -p cave-shield -p cave-photo -p cave-depth -p cave-voice -p cave-team -p cave-fold -p cave-cloudwalls
python3 tools/make_code_index.py && python3 tools/make_code_index.py --check
```

Expected: 0 failed; clippy clean; the wasm build finishes.

- [ ] **Step 8: Commit**

```bash
git add crates/cave-photo/src/settings.rs crates/cave-photo/src/lib.rs docs/CODE-INDEX.md
git commit -m "feat(photo): trip, time, heading and tilt corrections, trim, poster and mute

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>"
```

---

### Task 3: cave-voice settings (trip, recorded time, language)

**Goal:** A voice note can be moved to another trip, given a recorded time and a transcript language, each with its rules and a two-device test.

**Files:**
- Modify: `crates/cave-voice/src/lib.rs` (`VoiceError` and `Display`, new setters after `set_text`, `NoteInfo`, `Resolver::info`, tests)

**Acceptance Criteria:**
- [ ] `set_trip` refuses a non-trip (`NotATrip`) and writes nothing when the note is already on it.
- [ ] `set_recorded_at` refuses a time that is not ISO 8601 as the app writes it (`BadTime`).
- [ ] `set_language` takes a BCP-47 tag (`fr-FR`), empty for the device's own, refuses anything else (`BadLanguage`); `NoteInfo.language` reads it.
- [ ] Two devices setting the language and the trip at once end with the same document.
- [ ] `cargo test -p cave-voice` passes.

**Verify:** `export PATH=/opt/homebrew/opt/rustup/bin:$PATH && cargo test -p cave-voice` → 0 failed.

**Steps:**

- [ ] **Step 1: Write the failing tests.** Append inside `mod tests` of `crates/cave-voice/src/lib.rs` (it already has `cave()`, `go!`, `station()` and `at()`):

```rust
    #[test]
    fn trip_time_and_language() {
        let mut doc = cave();
        let a2 = station(&doc, "A2");
        let n = Id::from_name("note-settings");
        go!(doc, add(&doc, n, &at(Some(a2), "")).unwrap());
        let trip = Id::from_name("trip-note");
        go!(
            doc,
            vec![Action::Create {
                id: trip,
                kind: Kind::Trip
            }]
        );
        go!(doc, set_trip(&doc, &[n], Some(trip)).unwrap());
        assert_eq!(Resolver::new(&doc).info(n).unwrap().trip, Some(trip.to_string()));
        assert!(set_trip(&doc, &[n], Some(trip)).unwrap().is_empty());
        assert_eq!(set_trip(&doc, &[n], Some(a2)), Err(VoiceError::NotATrip));
        go!(doc, set_recorded_at(&doc, n, "2026-12-13T14:05:00-05:00").unwrap());
        assert_eq!(Resolver::new(&doc).info(n).unwrap().recorded_at, "2026-12-13T14:05:00-05:00");
        assert_eq!(set_recorded_at(&doc, n, "teatime"), Err(VoiceError::BadTime));
        go!(doc, set_language(&doc, n, " fr-FR ").unwrap());
        assert_eq!(Resolver::new(&doc).info(n).unwrap().language, "fr-FR");
        assert_eq!(set_language(&doc, n, "fr FR!"), Err(VoiceError::BadLanguage));
        assert!(set_language(&doc, n, "fr-FR").unwrap().is_empty());
        go!(doc, set_language(&doc, n, "").unwrap());
        assert_eq!(Resolver::new(&doc).info(n).unwrap().language, "", "empty: the device's own language");
    }

    #[test]
    fn two_devices_setting_language_and_trip_agree() {
        let mut base = cave();
        let a2 = station(&base, "A2");
        let n = Id::from_name("note-merge-lang");
        let trip = Id::from_name("trip-merge-lang");
        go!(base, add(&base, n, &at(Some(a2), "")).unwrap());
        go!(
            base,
            vec![Action::Create {
                id: trip,
                kind: Kind::Trip
            }]
        );
        let mut a = Document::from_json(&base.to_json(), ActorId(10)).unwrap();
        let mut b = Document::from_json(&base.to_json(), ActorId(20)).unwrap();
        go!(a, set_language(&a, n, "de-DE").unwrap());
        go!(b, set_language(&b, n, "fr-FR").unwrap());
        go!(b, set_trip(&b, &[n], Some(trip)).unwrap());
        let (oa, ob) = (a.take_outbox(), b.take_outbox());
        for op in &ob {
            a.apply(op).unwrap();
        }
        for op in &oa {
            b.apply(op).unwrap();
        }
        assert_eq!(a, b);
        assert_eq!(Resolver::new(&a).info(n).unwrap().trip, Some(trip.to_string()));
    }
```

Run: `export PATH=/opt/homebrew/opt/rustup/bin:$PATH && cargo test -p cave-voice trip_time`
Expected: compile errors (`cannot find function set_trip`, no field `language`).

- [ ] **Step 2: Errors.** In `pub enum VoiceError` replace

```rust
    /// No such trip in the cave.
    NotATrip,
}
```

with

```rust
    /// No such trip in the cave.
    NotATrip,
    /// A time that is not ISO 8601 as the app writes it.
    BadTime,
    /// A language that is not a BCP-47 tag (`en-US`).
    BadLanguage,
}
```

and in its `Display` replace

```rust
            VoiceError::NotATrip => "no such trip",
```

with

```rust
            VoiceError::NotATrip => "no such trip",
            VoiceError::BadTime => "not a date and time",
            VoiceError::BadLanguage => "not a language",
```

- [ ] **Step 3: The setters.** Insert after `set_text` (before `/// Takes notes out of the cave`):

```rust
/// Moves notes to another trip (`None`: no trip). A note already on it is left.
pub fn set_trip(doc: &Document, notes: &[Id], trip: Option<Id>) -> Result<Vec<Action>, VoiceError> {
    if let Some(t) = trip {
        doc.entity(t)
            .filter(|e| e.kind() == Kind::Trip)
            .ok_or(VoiceError::NotATrip)?;
    }
    let mut out = Vec::new();
    for &n in notes {
        if note_entity(doc, n)?.reference(Field::NoteTrip) != trip {
            out.push(set(n, Field::NoteTrip, Value::Ref(trip)));
        }
    }
    Ok(out)
}

/// Sets when a note was recorded: ISO 8601 with the offset of the zone it was recorded in (`cave_photo::is_time`);
/// empty clears it. Display only: it never orders anything.
pub fn set_recorded_at(doc: &Document, note: Id, iso: &str) -> Result<Vec<Action>, VoiceError> {
    let e = note_entity(doc, note)?;
    let t = iso.trim();
    if !t.is_empty() && !cave_photo::is_time(t) {
        return Err(VoiceError::BadTime);
    }
    Ok(if e.text(Field::NoteRecordedAt) == t {
        Vec::new()
    } else {
        vec![set(note, Field::NoteRecordedAt, Value::Text(t.into()))]
    })
}

/// True for a BCP-47 language tag as devices give them (`en`, `en-US`, `zh-Hant-TW`): a letter first, then letters,
/// digits and dashes, at most 35 characters.
pub fn is_language(s: &str) -> bool {
    s.len() <= 35
        && s.chars().next().is_some_and(|c| c.is_ascii_alphabetic())
        && s.chars().all(|c| c.is_ascii_alphanumeric() || c == '-')
}

/// Sets the language a note's transcript is made in (`fr-FR`; empty: the device's own). The text is not touched:
/// Transcribe again makes it anew.
pub fn set_language(doc: &Document, note: Id, lang: &str) -> Result<Vec<Action>, VoiceError> {
    let e = note_entity(doc, note)?;
    let l = lang.trim();
    if !l.is_empty() && !is_language(l) {
        return Err(VoiceError::BadLanguage);
    }
    Ok(if e.text(Field::NoteLanguage) == l {
        Vec::new()
    } else {
        vec![set(note, Field::NoteLanguage, Value::Text(l.into()))]
    })
}
```

- [ ] **Step 4: `NoteInfo.language`.** Replace

```rust
    /// When it was recorded (display only).
    pub recorded_at: String,
```

with

```rust
    /// When it was recorded (display only).
    pub recorded_at: String,
    /// The language its transcript is made in (BCP-47), or '' for the device's own.
    pub language: String,
```

and in `Resolver::info` replace `            recorded_at: e.text(Field::NoteRecordedAt),` with

```rust
            recorded_at: e.text(Field::NoteRecordedAt),
            language: e.text(Field::NoteLanguage),
```

- [ ] **Step 5: Run the tests and checks.**

```bash
export PATH=/opt/homebrew/opt/rustup/bin:$PATH
cargo fmt -p cave-voice
cargo test -p cave-voice
cargo clippy -p cave-voice --all-targets -- -D warnings
python3 tools/make_code_index.py && python3 tools/make_code_index.py --check
```

Expected: 0 failed; clippy clean.

- [ ] **Step 6: Commit**

```bash
git add crates/cave-voice/src/lib.rs docs/CODE-INDEX.md
git commit -m "feat(voice): a note's trip, recorded time and transcript language

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>"
```

---

### Task 4: Doors in cave-wasm, depth that keeps to the span, engine.ts wrappers

**Goal:** Every new setter is one undoable door in its panel's scope, the clip depth points, the camera path and the walls-from-clips cloud come only from the trim span, and `lib/engine.ts` exposes all of it with the new `PhotoInfo`/`VoiceNoteInfo` fields.

**Files:**
- Modify: `crates/cave-depth/src/lib.rs` (`DepthFile::cloud`, new `cloud_between`; a test)
- Modify: `crates/cave-wasm/src/photos.rs` (doors after `photo_remove`; a test)
- Modify: `crates/cave-wasm/src/voice.rs` (doors after `note_remove`; a test)
- Modify: `crates/cave-wasm/src/depth.rs` (`span_of`; `clip_cloud`, `clip_path`, `station_cloud`; a test)
- Modify: `apps/web/src/lib/engine.ts` (wasm import line, `PhotoInfo`, `VoiceNoteInfo`, wrappers after `photoRemove` and `noteRemove`)

**Acceptance Criteria:**
- [ ] `cargo test -p cave-depth -p cave-wasm` passes, including `a_cloud_between_keeps_to_its_times`, `media_settings_are_undone_in_photos`, `trip_time_and_language_are_undone_in_notes` and `a_trimmed_clip_shows_only_the_depth_inside_its_span`.
- [ ] After `photo_set_trim(id, 1, 2)` on a 3 s LiDAR clip, `clip_path` holds the 11 frames from 1.0 to 2.0 s and `clip_cloud` fewer points than before; Undo in `photos` brings them back.
- [ ] `npx svelte-check` in `apps/web` reports 0 errors with the new wrappers.

**Verify:** `export PATH=/opt/homebrew/opt/rustup/bin:$PATH && cargo test -p cave-depth -p cave-wasm && (cd apps/web && npx svelte-check)` → 0 failed; `svelte-check found 0 errors`.

**Steps:**

- [ ] **Step 1: Failing test for `cloud_between`.** Append to the test module of `crates/cave-depth/src/lib.rs`:

```rust
    #[test]
    fn a_cloud_between_keeps_to_its_times() {
        let h = Header {
            posed: true,
            ..header(Source::Lidar)
        };
        let pose: [f32; 12] = [1.0, 0.0, 0.0, 2.0, 0.0, 1.0, 0.0, 1.0, 0.0, 0.0, 1.0, 0.0];
        let f = read(
            &write_posed(&h, &[(0.0, pose, wall(2000)), (1.0, pose, wall(3000))]),
            None,
        )
        .unwrap();
        let late = f.cloud_between(0.5, f64::INFINITY, 1, 32, 1.0, 7).unwrap();
        assert!(!late.is_empty());
        assert!(
            late.iter().all(|(p, _)| (p[2] + 3.0).abs() < 1e-6),
            "only the frame at 1 s: depth before the trim stays in the file, unseen"
        );
        assert_eq!(
            f.cloud(f64::INFINITY, 1, 32, 1.0, 7).unwrap().len(),
            f.cloud_between(f64::NEG_INFINITY, f64::INFINITY, 1, 32, 1.0, 7).unwrap().len()
        );
    }
```

Run: `export PATH=/opt/homebrew/opt/rustup/bin:$PATH && cargo test -p cave-depth cloud_between`
Expected: compile error, `no method named cloud_between`.

- [ ] **Step 2: `cloud_between`.** In `crates/cave-depth/src/lib.rs`, rename the existing `pub fn cloud(` to `pub fn cloud_between(` and give it the `from` parameter, and put a new `cloud` above it. Replace

```rust
    pub fn cloud(
        &self,
        upto: f64,
        every: usize,
        stride: usize,
        keep: f64,
        seed: u64,
    ) -> Result<Vec<([f64; 3], f64)>, DepthError> {
```

with

```rust
    pub fn cloud(
        &self,
        upto: f64,
        every: usize,
        stride: usize,
        keep: f64,
        seed: u64,
    ) -> Result<Vec<([f64; 3], f64)>, DepthError> {
        self.cloud_between(f64::NEG_INFINITY, upto, every, stride, keep, seed)
    }

    /// [`DepthFile::cloud`] from the frames at `from` seconds and later only (a clip's trim span: the depth outside it
    /// stays in the file, unseen, and comes back when the span is widened).
    pub fn cloud_between(
        &self,
        from: f64,
        upto: f64,
        every: usize,
        stride: usize,
        keep: f64,
        seed: u64,
    ) -> Result<Vec<([f64; 3], f64)>, DepthError> {
```

and inside it replace

```rust
            let Some(p) = self.frames[i].pose.filter(|_| self.frames[i].t <= upto) else {
```

with

```rust
            let t = self.frames[i].t;
            let Some(p) = self.frames[i].pose.filter(|_| t >= from && t <= upto) else {
```

(The doc comment that was on `cloud` stays on `cloud`.)

- [ ] **Step 3: Failing door tests.** Append inside `mod tests` of `crates/cave-wasm/src/photos.rs`:

```rust
    #[test]
    fn media_settings_are_undone_in_photos() {
        open_pitfall();
        let [(a, _), _] = two_stations();
        let r: Value = serde_json::from_str(&photo_add(
            &json!({"ext": "mov", "sha": sha(), "size": 5, "station": a, "seconds": 24.0, "heading": 200.0, "tilt": 3.0}).to_string(),
            "photos",
        ))
        .unwrap();
        let pid = r["id"].as_str().unwrap().to_string();
        let one = || list().into_iter().find(|p| p["id"] == pid.as_str()).unwrap();
        let ids = json!([pid]).to_string();
        assert_eq!(photo_set_trim(&pid, 2.0, 10.0, "photos"), "ok");
        assert_eq!((one()["span"].clone(), one()["poster_at"].clone()), (json!([2.0, 10.0]), json!(6.0)));
        assert_eq!(photo_set_poster(&pid, 8.0, "photos"), "ok");
        assert_eq!(photo_set_mute(&ids, true, "photos"), "ok");
        assert_eq!(photo_turn_heading(&ids, 10.0, "photos"), "ok");
        assert_eq!((one()["heading"].clone(), one()["heading_turn"].clone()), (json!(200.0), json!(10.0)), "the reading is kept");
        assert_eq!(photo_set_tilt_turn(&pid, -2.0, "photos"), "ok");
        assert_eq!(one()["shown_tilt"], json!(1.0));
        assert_eq!(photo_set_heading_turn(&pid, f64::NAN, "photos"), "ok");
        assert_eq!(one()["heading_turn"], json!(0.0));
        assert!(photo_set_heading_given(&pid, 90.0, "photos").starts_with("error"), "a reading takes a turn, not a given heading");
        assert!(photo_set_trim(&pid, 5.0, 5.05, "photos").starts_with("error"));
        assert_eq!(photo_set_taken(&pid, "2026-12-13T14:05:00-05:00", "photos"), "ok");
        assert!(photo_set_taken(&pid, "soon", "photos").starts_with("error"));
        let before = one()["trip"].clone();
        assert_eq!(photo_set_trip(&ids, "", "photos"), "ok");
        assert_eq!(one()["trip"], Value::Null);
        assert!(photo_set_trip(&ids, "not-an-id", "photos").starts_with("error"));
        assert!(crate::undo("photos"));
        assert_eq!(one()["trip"], before, "each change is one undo step in Photos");
    }

    #[test]
    fn a_photo_with_no_reading_takes_a_given_heading_and_tilt() {
        open_pitfall();
        let [(a, _), _] = two_stations();
        let r: Value = serde_json::from_str(&photo_add(&json!({"ext": "jpg", "sha": sha(), "size": 5, "station": a}).to_string(), "photos")).unwrap();
        let pid = r["id"].as_str().unwrap().to_string();
        let one = || list().into_iter().find(|p| p["id"] == pid.as_str()).unwrap();
        assert!(photo_turn_heading(&json!([pid]).to_string(), 5.0, "photos") == "ok" && one()["shown_heading"].is_null(), "no bearing is invented");
        assert_eq!(photo_set_heading_given(&pid, 123.0, "photos"), "ok");
        assert_eq!(one()["heading_given"], json!(123.0));
        assert_eq!(photo_set_tilt_given(&pid, -40.0, "photos"), "ok");
        assert_eq!(one()["shown_tilt"], json!(-40.0));
        assert!(photo_turn_tilt(&json!([pid]).to_string(), 5.0, "photos") == "ok" && one()["shown_tilt"] == json!(-35.0));
        assert!(photo_set_tilt_turn(&pid, 3.0, "photos").starts_with("error"), "no reading to correct");
    }
```

Append inside `mod tests` of `crates/cave-wasm/src/voice.rs`:

```rust
    #[test]
    fn trip_time_and_language_are_undone_in_notes() {
        open_pitfall();
        let [(a, _), _] = two_stations();
        let r: Value = serde_json::from_str(&note_add(&json!({"ext": "m4a", "sha": sha(), "size": 5, "station": a}).to_string(), "notes")).unwrap();
        let nid = r["id"].as_str().unwrap().to_string();
        assert_eq!(note_set_language(&nid, "fr-FR", "notes"), "ok");
        assert_eq!(list()[0]["language"], "fr-FR");
        assert!(note_set_language(&nid, "fr FR!", "notes").starts_with("error"));
        assert_eq!(note_set_recorded(&nid, "2026-12-13T14:05:00-05:00", "notes"), "ok");
        assert_eq!(list()[0]["recorded_at"], "2026-12-13T14:05:00-05:00");
        let before = list()[0]["trip"].clone();
        assert_eq!(note_set_trip(&json!([nid]).to_string(), "", "notes"), "ok");
        assert_eq!(list()[0]["trip"], Value::Null);
        assert!(crate::undo("notes"));
        assert_eq!(list()[0]["trip"], before);
        assert!(crate::undo("notes"));
        assert_eq!(list()[0]["recorded_at"], "", "each change is its own undo step in Notes");
    }
```

Append inside `mod tests` of `crates/cave-wasm/src/depth.rs`:

```rust
    #[test]
    fn a_trimmed_clip_shows_only_the_depth_inside_its_span() {
        let sha = "cd".repeat(32);
        let (pid, bytes) = lidar_clip(30, &sha);
        assert!(!depth_load(&pid, &bytes, &sha).starts_with("error"));
        let all = clip_cloud(&pid, f64::INFINITY, 1, 8, 1.0).len();
        assert!(all > 0);
        assert_eq!(clip_path(&pid, f64::INFINITY).len(), 30 * 3);
        assert_eq!(crate::photos::photo_set_trim(&pid, 1.0, 2.0, "photos"), "ok");
        let some = clip_cloud(&pid, f64::INFINITY, 1, 8, 1.0).len();
        assert!(some > 0 && some < all, "{some} of {all}");
        assert_eq!(clip_path(&pid, f64::INFINITY).len(), 11 * 3, "the frames from 1.0 to 2.0 s");
        assert!(crate::undo("photos"));
        assert_eq!(clip_cloud(&pid, f64::INFINITY, 1, 8, 1.0).len(), all, "widened again: the points come back");
        depth_drop(&pid);
    }
```

Run: `export PATH=/opt/homebrew/opt/rustup/bin:$PATH && cargo test -p cave-wasm media_settings`
Expected: compile errors (`cannot find function photo_set_trim`, …).

- [ ] **Step 4: Photo doors.** In `crates/cave-wasm/src/photos.rs`, insert after `photo_remove`:

```rust
/// A number from the page, or `None` for NaN (the page's "unset").
fn opt(x: f64) -> Option<f64> {
    x.is_finite().then_some(x)
}

/// A trip id from the page, or `None` for empty.
fn trip_of(trip: &str) -> Result<Option<Id>, String> {
    if trip.is_empty() {
        Ok(None)
    } else {
        parse_id(trip).map(Some).ok_or_else(|| "no such trip".to_string())
    }
}

fn photo_of(photo: &str) -> Result<Id, String> {
    parse_id(photo).ok_or_else(|| "no such photo".to_string())
}

/// Moves photos (JSON list of ids) to a trip (empty: none), one undoable edit in `scope`.
#[wasm_bindgen]
pub fn photo_set_trip(photos: &str, trip: &str, scope: &str) -> String {
    status(ids(photos).and_then(|list| {
        let t = trip_of(trip)?;
        apply(scope, |doc| cave_photo::set_trip(doc, &list, t).map_err(|e| e.to_string()))
    }))
}

/// Sets when a photo was taken (ISO 8601 with its offset; empty clears it), one undoable edit in `scope`.
#[wasm_bindgen]
pub fn photo_set_taken(photo: &str, iso: &str, scope: &str) -> String {
    status(photo_of(photo).and_then(|p| {
        apply(scope, |doc| cave_photo::set_taken_at(doc, p, iso).map_err(|e| e.to_string()))
    }))
}

/// Turns photos (JSON list of ids) by `delta` degrees ("Turn all by"), one undoable edit in `scope`.
#[wasm_bindgen]
pub fn photo_turn_heading(photos: &str, delta: f64, scope: &str) -> String {
    status(ids(photos).and_then(|list| {
        apply(scope, |doc| cave_photo::turn_heading(doc, &list, delta).map_err(|e| e.to_string()))
    }))
}

/// Sets the correction of a photo's measured heading (degrees; NaN removes it), one undoable edit in `scope`.
#[wasm_bindgen]
pub fn photo_set_heading_turn(photo: &str, turn: f64, scope: &str) -> String {
    status(photo_of(photo).and_then(|p| {
        apply(scope, |doc| cave_photo::set_heading_turn(doc, p, opt(turn)).map_err(|e| e.to_string()))
    }))
}

/// Sets the heading of a photo with no reading (degrees magnetic; NaN clears it), one undoable edit in `scope`.
#[wasm_bindgen]
pub fn photo_set_heading_given(photo: &str, magnetic: f64, scope: &str) -> String {
    status(photo_of(photo).and_then(|p| {
        apply(scope, |doc| cave_photo::set_heading_given(doc, p, opt(magnetic)).map_err(|e| e.to_string()))
    }))
}

/// Tilts photos (JSON list of ids) by `delta` degrees ("Tilt all by"), one undoable edit in `scope`.
#[wasm_bindgen]
pub fn photo_turn_tilt(photos: &str, delta: f64, scope: &str) -> String {
    status(ids(photos).and_then(|list| {
        apply(scope, |doc| cave_photo::turn_tilt(doc, &list, delta).map_err(|e| e.to_string()))
    }))
}

/// Sets the correction of a photo's measured tilt (degrees; NaN removes it), one undoable edit in `scope`.
#[wasm_bindgen]
pub fn photo_set_tilt_turn(photo: &str, turn: f64, scope: &str) -> String {
    status(photo_of(photo).and_then(|p| {
        apply(scope, |doc| cave_photo::set_tilt_turn(doc, p, opt(turn)).map_err(|e| e.to_string()))
    }))
}

/// Sets the tilt of a photo with no reading (degrees; NaN clears it), one undoable edit in `scope`.
#[wasm_bindgen]
pub fn photo_set_tilt_given(photo: &str, tilt: f64, scope: &str) -> String {
    status(photo_of(photo).and_then(|p| {
        apply(scope, |doc| cave_photo::set_tilt_given(doc, p, opt(tilt)).map_err(|e| e.to_string()))
    }))
}

/// Trims a clip to `[start, end]` seconds (NaN: that end of the clip), one undoable edit in `scope`; a poster outside
/// the new span is pulled in with it.
#[wasm_bindgen]
pub fn photo_set_trim(photo: &str, start: f64, end: f64, scope: &str) -> String {
    status(photo_of(photo).and_then(|p| {
        apply(scope, |doc| cave_photo::set_trim(doc, p, opt(start), opt(end)).map_err(|e| e.to_string()))
    }))
}

/// Sets a clip's poster frame (seconds; NaN: the middle of its span), one undoable edit in `scope`.
#[wasm_bindgen]
pub fn photo_set_poster(photo: &str, at: f64, scope: &str) -> String {
    status(photo_of(photo).and_then(|p| {
        apply(scope, |doc| cave_photo::set_poster(doc, p, opt(at)).map_err(|e| e.to_string()))
    }))
}

/// Makes clips (JSON list of ids) play without sound, or with it, one undoable edit in `scope`.
#[wasm_bindgen]
pub fn photo_set_mute(photos: &str, on: bool, scope: &str) -> String {
    status(ids(photos).and_then(|list| {
        apply(scope, |doc| cave_photo::set_mute(doc, &list, on).map_err(|e| e.to_string()))
    }))
}
```

- [ ] **Step 5: Voice-note doors.** In `crates/cave-wasm/src/voice.rs`, insert after `note_remove`:

```rust
/// Moves notes (JSON list of ids) to a trip (empty: none), one undoable edit in `scope`.
#[wasm_bindgen]
pub fn note_set_trip(notes: &str, trip: &str, scope: &str) -> String {
    status(ids(notes).and_then(|list| {
        let t = if trip.is_empty() {
            None
        } else {
            Some(parse_id(trip).ok_or("no such trip")?)
        };
        apply(scope, |doc| cave_voice::set_trip(doc, &list, t).map_err(|e| e.to_string()))
    }))
}

/// Sets when a note was recorded (ISO 8601 with its offset; empty clears it), one undoable edit in `scope`.
#[wasm_bindgen]
pub fn note_set_recorded(note: &str, iso: &str, scope: &str) -> String {
    status(one(note).and_then(|n| {
        apply(scope, |doc| cave_voice::set_recorded_at(doc, n, iso).map_err(|e| e.to_string()))
    }))
}

/// Sets the language a note's transcript is made in (BCP-47; empty: the device's own), one undoable edit in `scope`.
#[wasm_bindgen]
pub fn note_set_language(note: &str, lang: &str, scope: &str) -> String {
    status(one(note).and_then(|n| {
        apply(scope, |doc| cave_voice::set_language(doc, n, lang).map_err(|e| e.to_string()))
    }))
}
```

- [ ] **Step 6: Depth keeps to the span.** In `crates/cave-wasm/src/depth.rs`, add after `fn seed_of`:

```rust
/// The part of clip `key` that plays (its trim span, `cave_photo::span_of`), seconds; everything when it has none or is
/// not in the cave. Depth outside it stays in the file and comes back when the span is widened.
fn span_of(key: &str) -> (f64, f64) {
    DOC.with(|d| {
        let slot = d.borrow();
        slot.as_ref()
            .and_then(|doc| doc.entity(key.parse().ok()?))
            .and_then(cave_photo::span_of)
            .map_or((f64::NEG_INFINITY, f64::INFINITY), |[a, b]| (a, b))
    })
}
```

In `station_cloud` replace

```rust
                    .and_then(|f| f.cloud(f64::INFINITY, 2, 4, 1.0, seed_of(&key)).ok())
```

with

```rust
                    .and_then(|f| {
                        let (a, b) = span_of(&key);
                        f.cloud_between(a, b, 2, 4, 1.0, seed_of(&key)).ok()
                    })
```

In `clip_cloud` replace

```rust
                .and_then(|f| f.cloud(upto, every, stride, keep, seed_of(key)).ok())
```

with

```rust
                .and_then(|f| {
                    let (a, b) = span_of(key);
                    f.cloud_between(a, upto.min(b), every, stride, keep, seed_of(key))
                        .ok()
                })
```

In `clip_path` replace

```rust
    path.into_iter()
        .filter(|(t, _)| *t <= upto)
```

with

```rust
    let (a, b) = span_of(key);
    path.into_iter()
        .filter(|(t, _)| *t >= a && *t <= upto.min(b))
```

and add to the doc comments of `clip_cloud` and `clip_path` the sentence: `Only the clip's trim span counts (`span_of`).`

`span_of` borrows `DOC` while `FILES` is borrowed in `station_cloud` and `clip_cloud`: these are two different thread-locals, so the nested borrow is fine; `DOC` is only read.

- [ ] **Step 7: Run the Rust tests and checks.**

```bash
export PATH=/opt/homebrew/opt/rustup/bin:$PATH
cargo fmt -p cave-depth -p cave-wasm
cargo test -p cave-depth -p cave-wasm
cargo clippy -p cave-depth -p cave-wasm --all-targets -- -D warnings
cargo build --target wasm32-unknown-unknown -p cave-id -p cave-store -p cave-log -p cave-geom -p cave-doc -p cave-survey -p cave-notebook -p cave-scans -p cave-pattern -p cave-snap -p cave-geo -p cave-oplog -p cave-shield -p cave-photo -p cave-depth -p cave-voice -p cave-team -p cave-fold -p cave-cloudwalls
python3 tools/make_code_index.py && python3 tools/make_code_index.py --check
```

Expected: 0 failed; clippy clean.

- [ ] **Step 8: engine.ts.** In `apps/web/src/lib/engine.ts`:

Replace the end of the wasm import line

```ts
note_move, note_set_title, note_set_text, note_remove } from '../wasm/cave_wasm.js';
```

with

```ts
note_move, note_set_title, note_set_text, note_remove, photo_set_trip, photo_set_taken, photo_turn_heading, photo_set_heading_turn, photo_set_heading_given, photo_turn_tilt, photo_set_tilt_turn, photo_set_tilt_given, photo_set_trim, photo_set_poster, photo_set_mute, note_set_trip, note_set_recorded, note_set_language } from '../wasm/cave_wasm.js';
```

In `export interface PhotoInfo`, replace

```ts
  tilt: number | null;
  taken_at: string;
  sha: string;
  size: number;
}
```

with

```ts
  tilt: number | null;
  taken_at: string;
  sha: string;
  size: number;
  /** A person's correction of the measured heading, degrees (0: none). */
  heading_turn: number;
  /** A heading typed for a photo with no reading, degrees magnetic, or null. */
  heading_given: number | null;
  /** A person's correction of the measured tilt, degrees (0: none). */
  tilt_turn: number;
  /** A tilt typed for a photo with no reading, or null. */
  tilt_given: number | null;
  /** The tilt shown: the reading with its correction, or the one typed. */
  shown_tilt: number | null;
  /** A clip's trim start and end as set (null: the clip's own), and its poster frame as set (null: the middle). */
  trim_in: number | null;
  trim_out: number | null;
  poster: number | null;
  /** The part of a clip that plays, [in, out] seconds; null for a still. */
  span: [number, number] | null;
  /** The poster frame shown; null for a still. */
  poster_at: number | null;
  /** The clip plays without sound (playback only). */
  mute: boolean;
}
```

In `export interface VoiceNoteInfo`, replace

```ts
  recorded_at: string;
  sha: string;
  size: number;
}
```

with

```ts
  recorded_at: string;
  sha: string;
  size: number;
  /** The language its transcript is made in (BCP-47), or '' for the device's own. */
  language: string;
}
```

After the `photoRemove` wrapper add:

```ts
  /** Moves photos to a trip ('' for none). */
  photoSetTrip: (ids: string[], trip: string, scope: Scope = 'photos'): string => photo_set_trip(JSON.stringify(ids), trip, scope),
  /** When a photo was taken: ISO 8601 with its offset ('' clears it). */
  photoSetTaken: (id: string, iso: string, scope: Scope = 'photos'): string => photo_set_taken(id, iso, scope),
  /** Turns photos by `delta` degrees (Turn all by): the correction of a reading, or a given heading; none stays none. */
  photoTurnHeading: (ids: string[], delta: number, scope: Scope = 'photos'): string => photo_turn_heading(JSON.stringify(ids), delta, scope),
  /** The correction of a photo's measured heading (null removes it). */
  photoSetHeadingTurn: (id: string, turn: number | null, scope: Scope = 'photos'): string => photo_set_heading_turn(id, turn ?? NaN, scope),
  /** The heading of a photo with no reading, degrees magnetic (null clears it). */
  photoSetHeadingGiven: (id: string, magnetic: number | null, scope: Scope = 'photos'): string => photo_set_heading_given(id, magnetic ?? NaN, scope),
  /** Tilts photos by `delta` degrees (Tilt all by). */
  photoTurnTilt: (ids: string[], delta: number, scope: Scope = 'photos'): string => photo_turn_tilt(JSON.stringify(ids), delta, scope),
  /** The correction of a photo's measured tilt (null removes it). */
  photoSetTiltTurn: (id: string, turn: number | null, scope: Scope = 'photos'): string => photo_set_tilt_turn(id, turn ?? NaN, scope),
  /** The tilt of a photo with no reading (null clears it). */
  photoSetTiltGiven: (id: string, tilt: number | null, scope: Scope = 'photos'): string => photo_set_tilt_given(id, tilt ?? NaN, scope),
  /** Trims a clip to [start, end] seconds (null: that end of the clip); the file is never cut. */
  photoSetTrim: (id: string, start: number | null, end: number | null, scope: Scope = 'photos'): string => photo_set_trim(id, start ?? NaN, end ?? NaN, scope),
  /** A clip's poster frame, seconds (null: the middle of its span). */
  photoSetPoster: (id: string, at: number | null, scope: Scope = 'photos'): string => photo_set_poster(id, at ?? NaN, scope),
  /** Clips play without sound, or with it again (playback only). */
  photoSetMute: (ids: string[], on: boolean, scope: Scope = 'photos'): string => photo_set_mute(JSON.stringify(ids), on, scope),
```

After the `noteRemove` wrapper add:

```ts
  /** Moves voice notes to a trip ('' for none). */
  noteSetTrip: (ids: string[], trip: string, scope: Scope = 'notes'): string => note_set_trip(JSON.stringify(ids), trip, scope),
  /** When a note was recorded: ISO 8601 with its offset ('' clears it). */
  noteSetRecorded: (id: string, iso: string, scope: Scope = 'notes'): string => note_set_recorded(id, iso, scope),
  /** The language a note's transcript is made in (BCP-47; '' for the device's own). */
  setNoteLanguage: (id: string, lang: string, scope: Scope = 'notes'): string => note_set_language(id, lang, scope),
```

- [ ] **Step 9: Check the web build.** Rebuild the browser engine the way the Vite plugin does (`scripts/vite-plugin-cave-wasm.mjs`), then type-check:

```bash
export PATH=/opt/homebrew/opt/rustup/bin:$PATH
wasm-pack build crates/cave-wasm --target web --out-dir "$PWD/apps/web/src/wasm" --out-name cave_wasm --dev
cd apps/web && npx svelte-check
```

Expected: `svelte-check found 0 errors` (the new imports resolve against `src/wasm/cave_wasm.d.ts`).

- [ ] **Step 10: Commit**

```bash
git add crates/cave-depth/src/lib.rs crates/cave-wasm/src/photos.rs crates/cave-wasm/src/voice.rs crates/cave-wasm/src/depth.rs apps/web/src/lib/engine.ts docs/CODE-INDEX.md
git commit -m "feat(wasm): doors for media settings; clip depth, path and walls keep to the trim span

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>"
```

---

### Task 5: Engine-free media rules in the web app, with Node tests

**Goal:** The span, poster, trim-drag, clip-time, turned-aim and shown-track rules (`lib/media-span.ts`) and the time-zone, typed-time, shift and trip-date rules (`lib/media-time.ts`) exist without the engine and are proven by `tests/media.check.ts`; captures write the device's offset so later typed times are read in the cave's zone.

**Files:**
- Create: `apps/web/src/lib/media-span.ts`
- Create: `apps/web/src/lib/media-time.ts`
- Create: `apps/web/tests/media.check.ts`
- Modify: `apps/web/package.json` (scripts)
- Modify: `apps/web/src/lib/photos.svelte.ts` (the two `taken_at:` lines), `apps/web/src/lib/voice.svelte.ts` (the two `recorded_at:` lines)

**Acceptance Criteria:**
- [ ] `npm run test:media` prints `media ok` and exits 0; `npm test` runs it.
- [ ] `offsetOf('…Z')` is null (an older capture carries no cave offset) and `offsetOf('…-05:00')` is -300.
- [ ] A typed `datetime-local` value is stored in the zone of the time it replaces; shifting three times by +65 min keeps their spacing.
- [ ] `shownTrack` keeps the samples inside the span and turns each by the correction; a missing heading stays missing.
- [ ] `npx svelte-check` 0 errors.

**Verify:** `cd apps/web && npm run test:media && npx svelte-check` → `media ok`; `svelte-check found 0 errors`.

**Steps:**

- [ ] **Step 1: Write the failing test** `apps/web/tests/media.check.ts`:

```ts
// Media on the registry without a browser (spec 2026-12-14-media-registry): a clip's trim span and poster, the trim
// handles, clip times, a heading correction on stills and on a clip's track, typed times in the cave's own zone, shifts
// that keep spacing, and the note when a shift moves an item off its trip's date.
// Run: npm run test:media
import { MIN_SPAN, clipTimeText, dragTrim, inSpan, lengthText, nextTime, parseClipTime, posterIn, shownHeadingAt, shownTiltAt, shownTrack, turnToShow, turnedAim, wrapTurn } from '../src/lib/media-span.ts';
import { dateOf, fromLocalInput, isoAt, localInput, offsetOf, parseShift, shiftIso, tripNote } from '../src/lib/media-time.ts';

let bad = false;
const ok = (c: boolean, m: string) => {
  if (!c) {
    bad = true;
    console.error('FAIL:', m);
  }
};
const near = (a: number | null, b: number) => a !== null && Math.abs(a - b) < 1e-9;

// turns
ok(wrapTurn(190) === -170 && wrapTurn(-190) === 170 && wrapTurn(-180) === 180 && wrapTurn(540) === 180, 'a turn is kept within ±180');
ok(turnToShow(350, 10) === 20 && turnToShow(10, 350) === -20, 'the turn that shows a typed heading goes the short way');
const t1 = turnedAim({ heading: 350, tilt: 85 }, 20, 10);
ok(t1.heading === 10 && t1.tilt === 90, 'a turned aim wraps the heading and keeps the tilt within ±90');
const t2 = turnedAim({ heading: null, tilt: null }, 5, 5);
ok(t2.heading === null && t2.tilt === null, 'a missing reading stays missing: nothing invents a bearing');

// span and poster
ok(posterIn([2, 10], null) === 6, 'no poster set: the middle of the span');
ok(posterIn([9, 24], 8) === 9, 'a poster before the span is pulled to In');
ok(!inSpan(1, [2, 10]) && inSpan(2, [2, 10]) && inSpan(10, [2, 10]) && inSpan(99, null), 'in the span (a still has none)');
ok(nextTime(10, [2, 10]) === 2 && nextTime(1, [2, 10]) === 2 && nextTime(5, [2, 10]) === 5, 'playback loops within the span');
const d1 = dragTrim([2, 10], 'in', 9.99, 24);
ok(near(d1[0], 10 - MIN_SPAN) && d1[1] === 10, 'In cannot pass Out');
ok(dragTrim([2, 10], 'out', 30, 24).join() === '2,24' && dragTrim([2, 10], 'in', -3, 24).join() === '0,10', 'handles stay within the clip');

// clip times
ok(clipTimeText(62.5) === '1:02.5' && clipTimeText(59.96) === '1:00.0' && clipTimeText(0) === '0:00.0', 'm:ss.s');
ok(parseClipTime('1:02.5') === 62.5 && parseClipTime('62.5') === 62.5 && parseClipTime('0:07') === 7, 'typed clip times');
ok(parseClipTime('0:75') === null && parseClipTime('x') === null && parseClipTime('') === null, 'not a clip time');
ok(lengthText(41.26) === '0:41' && lengthText(62) === '1:02', 'a length in m:ss');

// what Heading and Tilt show
const still = { shown_heading: 216, shown_tilt: 5, declination: 4, heading_turn: 0, tilt_turn: 0, span: null };
ok(shownHeadingAt(still, null) === 216 && shownTiltAt(still, null) === 5, 'a still shows what the engine shows');
const at = (t: number) => ({ heading: t < 5 ? 200 : 250, tilt: 3 });
const clip = { shown_heading: 216, shown_tilt: 3, declination: 4, heading_turn: 12, tilt_turn: -1, span: [6, 20] as [number, number] };
ok(shownHeadingAt(clip, at) === 266, 'a clip shows its heading at the trim In: track + turn + declination');
ok(shownTiltAt(clip, at) === 2, 'and its tilt at the trim In, corrected');

// the track as shown
const track = { version: 1, clip_sha: 'x', samples: [[0, 200, 0], [5, 210, 1], [10, 220, 2], [15, 230, 3]] as [number, number | null, number | null][] };
const s1 = shownTrack(track, { span: [4, 12], heading_turn: 10, tilt_turn: 0 });
ok(JSON.stringify(s1.samples) === JSON.stringify([[5, 220, 1], [10, 230, 2]]), `the samples inside the span, turned (got ${JSON.stringify(s1.samples)})`);
ok(shownTrack(track, { span: null, heading_turn: 0, tilt_turn: 0 }) === track, 'nothing to change: the same track');
const s2 = shownTrack(track, { span: [1, 4], heading_turn: 0, tilt_turn: 0 });
ok(s2.samples.length === 4, 'fewer than two samples inside: the whole track is kept (its ends hold)');
const s3 = shownTrack({ ...track, samples: [[0, null, -80], [1, null, -82]] }, { span: null, heading_turn: 30, tilt_turn: 0 });
ok(s3.samples.every(([, h]) => h === null), 'a pitch track gets no heading from a turn');

// times in the cave's own zone
ok(offsetOf('2026-12-13T14:05:00-05:00') === -300 && offsetOf('2026-12-13T14:05:00+0530') === 330, 'the offset a time carries');
ok(offsetOf('2026-12-13T15:00:00Z') === null && offsetOf('') === null && offsetOf('2026-12-13') === null, 'UTC or no time: no cave offset');
ok(isoAt(Date.UTC(2026, 11, 13, 19, 5, 0), -300) === '2026-12-13T14:05:00-05:00', 'an instant written at an offset');
ok(localInput('2026-12-13T14:05:00-05:00', 60) === '2026-12-13T14:05', 'shown in its own zone, not the device’s');
ok(localInput('2026-12-13T15:00:00Z', -300) === '2026-12-13T10:00', 'no offset: the device’s zone');
ok(fromLocalInput('2026-12-13T16:30', '2026-12-13T14:05:00-05:00', 60) === '2026-12-13T16:30:00-05:00', 'typed in the zone of the time it replaces');
ok(fromLocalInput('2026-12-13T10:00', '', -300) === '2026-12-13T10:00:00-05:00', 'no time before: the device’s zone');
ok(fromLocalInput('nope', '', 0) === null, 'not a time');
ok(shiftIso('2026-12-13T23:30:00-05:00', 65, 0) === '2026-12-14T00:35:00-05:00', 'a shift crosses midnight in its own zone');
const three = ['2026-12-13T09:00:00-05:00', '2026-12-13T09:08:00-05:00', '2026-12-13T09:29:00-05:00'];
const moved = three.map((x) => shiftIso(x, 65, 0));
const gaps = (xs: string[]) => xs.slice(1).map((x, i) => Date.parse(x) - Date.parse(xs[i])).join();
ok(gaps(moved) === gaps(three) && moved[0] === '2026-12-13T10:05:00-05:00', 'Shift all by keeps their spacing');
ok(parseShift('+1 h 05 min') === 65 && parseShift('-20 min') === -20 && parseShift('−20 min') === -20, 'a typed shift');
ok(parseShift('+1:05') === 65 && parseShift('90') === 90 && parseShift('-2 h') === -120, 'other ways to type it');
ok(parseShift('soon') === null && parseShift('') === null, 'not a shift');
ok(dateOf('2026-12-14T00:35:00-05:00', 0) === '2026-12-14', 'the date in its own zone');

// off its trip's date
const trips = [{ id: 't1', name: 'Trip 1', date: '2026-12-13' }, { id: 't2', name: 'Trip 2', date: '2026-12-14' }];
const note = tripNote([{ id: 'a', time: '2026-12-14T00:35:00-05:00', trip: 't1' }, { id: 'b', time: '2026-12-13T20:00:00-05:00', trip: 't1' }, { id: 'c', time: '', trip: 't1' }], trips, 0);
ok(note !== null && note.ids.join() === 'a' && note.moveTo?.id === 't2', 'one item left its trip’s date; Trip 2 fits it');
ok(tripNote([{ id: 'b', time: '2026-12-13T20:00:00-05:00', trip: 't1' }], trips, 0) === null, 'on its date: no note');
ok(tripNote([{ id: 'a', time: '2026-12-20T10:00:00-05:00', trip: 't1' }], trips, 0)?.moveTo === null, 'no trip fits: no Move to');

if (bad) process.exit(1);
console.log('media ok');
```

- [ ] **Step 2: Add the script and see it fail.** In `apps/web/package.json` add next to `"test:properties"`:

```json
    "test:media": "node --experimental-strip-types --import ./tests/ts-resolve.mjs tests/media.check.ts",
```

and append ` && npm run test:media` to the end of the `"test"` chain (after `npm run test:ribbongroups`).

Run: `cd apps/web && npm run test:media`
Expected: FAIL, cannot find module `../src/lib/media-span.ts`.

- [ ] **Step 3: Create `apps/web/src/lib/media-span.ts`:**

```ts
// A clip's trim span, poster frame and corrected direction, without the engine (spec 2026-12-14-media-registry,
// decisions 1, 2 and 4). The engine keeps the same rules (crates/cave-photo `settings.rs`); these are what the views need
// between edits: where playback goes, where a dragged handle may go, how a time reads, and the direction a clip shows
// once a person's heading and tilt correction is added (its whole track turns by the same amount). Nothing invents a
// bearing: a missing heading stays missing.
import type { ClipTrack, TrackSample } from './clip-track';

/** The part of a clip that plays, [in, out] seconds. */
export type Span = [number, number];
/** The shortest span the trim handles leave (crates/cave-photo `MIN_SPAN`). */
export const MIN_SPAN = 0.1;

const norm = (v: number) => ((v % 360) + 360) % 360;
const clampTilt = (v: number) => Math.max(-90, Math.min(90, v));

/** True when `t` is inside the span (a still has none: everything is). */
export const inSpan = (t: number, span: Span | null): boolean => !span || (t >= span[0] - 1e-6 && t <= span[1] + 1e-6);

/** Where playback goes at time `t`: to In when before it, back to In (a loop) once it reaches Out, else stays. */
export function nextTime(t: number, span: Span): number {
  return t < span[0] - 0.05 || t >= span[1] ? span[0] : t;
}

/** A trim handle dragged to `t` seconds: the new span, within the clip and at least MIN_SPAN wide. */
export function dragTrim(span: Span, which: 'in' | 'out', t: number, seconds: number): Span {
  const x = Math.max(0, Math.min(seconds, t));
  return which === 'in' ? [Math.min(x, span[1] - MIN_SPAN), span[1]] : [span[0], Math.max(x, span[0] + MIN_SPAN)];
}

/** The poster frame for a span: the one set, pulled into the span, else the middle (crates/cave-photo `poster_of`). */
export function posterIn(span: Span, poster: number | null): number {
  return poster === null ? (span[0] + span[1]) / 2 : Math.max(span[0], Math.min(span[1], poster));
}

/** A time in a clip as `m:ss.s`. */
export function clipTimeText(t: number): string {
  const s = Math.round(Math.max(0, t) * 10) / 10;
  const m = Math.floor(s / 60);
  return `${m}:${(s - m * 60).toFixed(1).padStart(4, '0')}`;
}

/** A typed clip time (`1:02.5`, `62.5`, `0:07`) in seconds, or null. */
export function parseClipTime(text: string): number | null {
  const m = text.trim().match(/^(?:(\d+):)?(\d+(?:\.\d+)?)$/);
  if (!m) return null;
  const sec = Number(m[2]);
  if (m[1] !== undefined && sec >= 60) return null;
  return Number(m[1] ?? 0) * 60 + sec;
}

/** A length as `m:ss`. */
export function lengthText(seconds: number): string {
  const s = Math.round(seconds);
  return `${Math.floor(s / 60)}:${String(s % 60).padStart(2, '0')}`;
}

/** A turn kept above -180, up to 180 degrees. */
export function wrapTurn(deg: number): number {
  const d = norm(deg + 180) - 180;
  return d === -180 ? 180 : d;
}

/** The turn that makes a heading shown as `now` read `want`: the difference, the short way round. */
export const turnToShow = (now: number, want: number): number => wrapTurn(want - now);

/** A direction sample (heading magnetic or true, tilt) with a person's correction: turned, tilt within ±90; missing stays missing. */
export function turnedAim(a: { heading: number | null; tilt: number | null }, turn: number, tiltTurn: number): { heading: number | null; tilt: number | null } {
  return { heading: a.heading === null ? null : norm(a.heading + turn), tilt: a.tilt === null ? null : clampTilt(a.tilt + tiltTurn) };
}

/** What a photo's Heading and Tilt are shown from (the engine's `PhotoInfo` has all of these). */
export interface AimFacts {
  shown_heading: number | null;
  shown_tilt: number | null;
  declination: number | null;
  heading_turn: number;
  tilt_turn: number;
  span: Span | null;
}
/** A clip's track read at a time (lib/clip-track.ts `trackAt` bound to one track), or null when it has none. */
export type TrackAt = (t: number) => { heading: number | null; tilt: number | null };

/** The heading a photo's Heading field shows (true): a clip's at its trim In from its track, turned; else the engine's. */
export function shownHeadingAt(p: AimFacts, at: TrackAt | null): number | null {
  if (!p.span || !at) return p.shown_heading;
  const a = turnedAim(at(p.span[0]), p.heading_turn, p.tilt_turn);
  return a.heading === null ? null : norm(a.heading + (p.declination ?? 0));
}

/** The tilt a photo's Tilt field shows: a clip's at its trim In from its track, corrected; else the engine's. */
export function shownTiltAt(p: AimFacts, at: TrackAt | null): number | null {
  if (!p.span || !at) return p.shown_tilt;
  return turnedAim(at(p.span[0]), p.heading_turn, p.tilt_turn).tilt;
}

/** A clip's track as people see it: the samples inside its trim span (all of them when fewer than two are inside: the
 *  ends hold), each turned by the heading and tilt correction. The track itself when nothing changes. */
export function shownTrack(track: ClipTrack, p: { span: Span | null; heading_turn: number; tilt_turn: number }): ClipTrack {
  const inside = p.span ? track.samples.filter(([t]) => inSpan(t, p.span)) : track.samples;
  const kept = inside.length >= 2 ? inside : track.samples;
  if (!p.heading_turn && !p.tilt_turn && kept === track.samples) return track;
  return {
    ...track,
    samples: kept.map(([t, h, a]): TrackSample => {
      const x = turnedAim({ heading: h, tilt: a }, p.heading_turn, p.tilt_turn);
      return [t, x.heading, x.tilt];
    }),
  };
}

/** The magnetic heading a photo is shown with (its true heading less the declination), or null. */
export const correctedMagnetic = (p: { shown_heading: number | null; declination: number | null }): number | null =>
  p.shown_heading === null ? null : norm(p.shown_heading - (p.declination ?? 0));
```

- [ ] **Step 4: Create `apps/web/src/lib/media-time.ts`:**

```ts
// The times of photos, clips and voice notes as a person types and shifts them (spec 2026-12-14-media-registry,
// decision 6). A time is stored as ISO 8601 with the offset the capturing device had at the cave
// (`2026-12-13T14:05:00-05:00`), so it is typed and shown in the cave's zone wherever it is edited. One written in UTC
// (`…Z`, as captures did before this) carries no cave offset and is read in this device's zone. Engine-free.

/** Minutes east of UTC that a time carries, or null when it carries none (`Z`, no offset, or no time of day). */
export function offsetOf(iso: string): number | null {
  if (!/T\d{2}:\d{2}/.test(iso)) return null;
  const m = iso.trim().match(/([+-])(\d{2}):?(\d{2})$/);
  if (!m) return null;
  return (m[1] === '-' ? -1 : 1) * (Number(m[2]) * 60 + Number(m[3]));
}

/** This device's offset from UTC at `d`, minutes east. */
export const deviceOffset = (d: Date = new Date()): number => -d.getTimezoneOffset();

const pad = (n: number) => String(Math.trunc(Math.abs(n))).padStart(2, '0');
const offsetText = (min: number) => `${min < 0 ? '-' : '+'}${pad(Math.floor(Math.abs(min) / 60))}:${pad(Math.abs(min) % 60)}`;

/** An instant (ms since 1970) written at `offset` minutes east: `2026-12-13T14:05:00-05:00`. */
export function isoAt(ms: number, offset: number): string {
  const d = new Date(ms + offset * 60000);
  return `${d.getUTCFullYear()}-${pad(d.getUTCMonth() + 1)}-${pad(d.getUTCDate())}T${pad(d.getUTCHours())}:${pad(d.getUTCMinutes())}:${pad(d.getUTCSeconds())}${offsetText(offset)}`;
}

/** `date` at this device's offset: what a capture writes, so its time keeps the zone it was taken in. */
export const isoLocal = (date: Date = new Date()): string => isoAt(date.getTime(), deviceOffset(date));

/** The zone a time is shown and typed in: its own offset, else the device's (`device`, minutes east). */
export const zoneOf = (iso: string, device: number): number => offsetOf(iso) ?? device;

/** What a `datetime-local` box shows for a stored time (`2026-12-13T14:05`), in its own zone; '' for none. */
export function localInput(iso: string, device: number): string {
  const ms = Date.parse(iso);
  if (!iso || Number.isNaN(ms)) return '';
  return isoAt(ms, zoneOf(iso, device)).slice(0, 16);
}

/** A typed `datetime-local` value as a stored time, in the zone of the time it replaces (`before`), else the device's. Null when it is not a date and time. */
export function fromLocalInput(text: string, before: string, device: number): string | null {
  const m = text.trim().match(/^(\d{4})-(\d{2})-(\d{2})T(\d{2}):(\d{2})(?::(\d{2}))?$/);
  if (!m) return null;
  const off = zoneOf(before, device);
  const utc = Date.UTC(+m[1], +m[2] - 1, +m[3], +m[4], +m[5], +(m[6] ?? 0)) - off * 60000;
  return Number.isNaN(utc) ? null : isoAt(utc, off);
}

/** A time moved by `minutes`, written in its own zone (one with no offset is written in the device's). '' stays ''. */
export function shiftIso(iso: string, minutes: number, device: number): string {
  const ms = Date.parse(iso);
  if (!iso || Number.isNaN(ms)) return iso;
  return isoAt(ms + minutes * 60000, zoneOf(iso, device));
}

/** A typed shift in minutes (`+1 h 05 min`, `-20 min`, `+1:05`, `90`, `-2 h`), or null when it is not one. */
export function parseShift(text: string): number | null {
  const t = text.trim().replace(/\s+/g, ' ').replace('−', '-');
  const sign = (s: string | undefined) => (s === '-' ? -1 : 1);
  let m = t.match(/^([+-])? ?(\d+):(\d{2})$/);
  if (m) return sign(m[1]) * (Number(m[2]) * 60 + Number(m[3]));
  m = t.match(/^([+-])? ?(?:(\d+(?:\.\d+)?) ?h)? ?(?:(\d+) ?min)?$/);
  if (m && (m[2] || m[3])) return sign(m[1]) * Math.round(Number(m[2] ?? 0) * 60 + Number(m[3] ?? 0));
  m = t.match(/^([+-])? ?(\d+)$/);
  return m ? sign(m[1]) * Number(m[2]) : null;
}

/** The calendar date (`YYYY-MM-DD`) of a time in its own zone, or ''. */
export const dateOf = (iso: string, device: number): string => localInput(iso, device).slice(0, 10);

/** A trip as far as its date goes. */
export interface TripDay {
  id: string;
  name: string;
  /** `YYYY-MM-DD`, or '' when not known. */
  date: string;
}

/** The items whose time is no longer on their trip's date (a trip with no date is never "off"), and the one other trip
 *  whose date fits them all, if exactly one does. Null when every item is on its trip's date. */
export function tripNote(items: { id: string; time: string; trip: string | null }[], trips: TripDay[], device: number): { ids: string[]; moveTo: TripDay | null } | null {
  const byId = new Map(trips.map((t) => [t.id, t]));
  const off = items.filter((i) => {
    const t = i.trip ? byId.get(i.trip) : undefined;
    const d = dateOf(i.time, device);
    return !!t && !!t.date && !!d && d !== t.date;
  });
  if (!off.length) return null;
  const days = new Set(off.map((i) => dateOf(i.time, device)));
  const fits = days.size === 1 ? trips.filter((t) => t.date === [...days][0]) : [];
  return { ids: off.map((i) => i.id), moveTo: fits.length === 1 ? fits[0] : null };
}
```

- [ ] **Step 5: Run the test.**

Run: `cd apps/web && npm run test:media`
Expected: `media ok`.

- [ ] **Step 6: Captures keep their zone.** In `apps/web/src/lib/photos.svelte.ts` add `import { isoLocal } from './media-time';` to the imports and replace both occurrences of

```ts
taken_at: new Date(f.lastModified || Date.now()).toISOString()
```

```ts
taken_at: new Date(file.lastModified || Date.now()).toISOString()
```

with `taken_at: isoLocal(new Date(f.lastModified || Date.now()))` and `taken_at: isoLocal(new Date(file.lastModified || Date.now()))` respectively. In `apps/web/src/lib/voice.svelte.ts` add `import { isoLocal } from './media-time';` and replace `recorded_at: new Date(s.at).toISOString()` with `recorded_at: isoLocal(new Date(s.at))` and `recorded_at: new Date().toISOString()` with `recorded_at: isoLocal()`.

- [ ] **Step 7: Checks.**

```bash
cd apps/web && npm run test:media && npm run test:photos && npm run test:voice && npx svelte-check
```

Expected: `media ok`, the photo and voice checks pass, 0 errors.

- [ ] **Step 8: Commit**

```bash
git add apps/web/src/lib/media-span.ts apps/web/src/lib/media-time.ts apps/web/tests/media.check.ts apps/web/package.json apps/web/src/lib/photos.svelte.ts apps/web/src/lib/voice.svelte.ts
git commit -m "feat(web): engine-free rules for clip spans, corrected aim and times in the cave's zone

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>"
```

---

### Task 6: The media settings in the registry, and the controls that draw them

**Goal:** Trip, Time, Heading, Tilt, In, Out, Poster, Mute, Length and Depth are registry properties (photos and voice notes share Trip and Time), By has its own group, and `RegistryGroup` (desktop) and `CommonProps` (phone) draw the new controls: read-only `info`, `datetime`, `cliptime`, "Type one…" for an item with no reading, the relative "Shift all by"/"Turn all by"/"Tilt all by" when several are picked, and the trip-date note with "Move to <trip>".

**Files:**
- Modify: `apps/web/src/lib/properties.ts` (`Control`, `GROUPS`, `Prop`; add `shiftAll`, `relative`)
- Create: `apps/web/src/lib/media-props.ts`
- Modify: `apps/web/src/lib/caver-props.ts` (photo and voice By: group `By`)
- Modify: `apps/web/src/lib/property-defs.ts` (imports, `mediaOf`, `tripDays`, `trackOf`, `PROPERTIES`)
- Modify: `apps/web/src/components/RegistryGroup.svelte`
- Modify: `apps/web/src/components/CommonProps.svelte`
- Modify: `apps/web/tests/media.check.ts` (append)

**Acceptance Criteria:**
- [ ] `npm run test:media` prints `media ok` with the new cases: a typed time is written in the item's own zone; Shift all by on three photos writes each shifted by the same minutes; a photo and a voice note share Trip and Time; a typed heading on a photo with a reading turns it by the difference; one with no reading is written as given and its gate shows "Type one…"; Turn all by turns each; In keeps Out as stored.
- [ ] `npm run test:properties` still passes.
- [ ] `npx svelte-check` 0 errors.

**Verify:** `cd apps/web && npm run test:media && npm run test:properties && npx svelte-check` → `media ok`, `properties ok`, 0 errors.

**Steps:**

- [ ] **Step 1: Write the failing tests.** In `apps/web/tests/media.check.ts`, insert before the line `if (bad) process.exit(1);`:

```ts
// ---- the registry props (lib/media-props.ts) with a stand-in engine ----
import { clipProps, mediaInfoProps, mediaTimeProp, mediaTripProp, photoHeadingProp, photoTiltProp, NO_CLIP, type MediaData } from '../src/lib/media-props.ts';
import { commonProps, relative, sharedValue, shiftAll, type Subject } from '../src/lib/properties.ts';

type M = Subject<MediaData>;
const calls: string[] = [];
const io = {
  photoSetTrip: (ids: string[], t: string) => (calls.push(`trip ${ids}=${t}`), 'ok'),
  noteSetTrip: (ids: string[], t: string) => (calls.push(`ntrip ${ids}=${t}`), 'ok'),
  photoSetTaken: (id: string, iso: string) => (calls.push(`taken ${id}=${iso}`), 'ok'),
  noteSetRecorded: (id: string, iso: string) => (calls.push(`recorded ${id}=${iso}`), 'ok'),
  photoTurnHeading: (ids: string[], d: number) => (calls.push(`turn ${ids}=${d}`), 'ok'),
  photoSetHeadingTurn: (id: string, t: number | null) => (calls.push(`hturn ${id}=${t}`), 'ok'),
  photoSetHeadingGiven: (id: string, h: number | null) => (calls.push(`hgiven ${id}=${h}`), 'ok'),
  photoTurnTilt: (ids: string[], d: number) => (calls.push(`tilt ${ids}=${d}`), 'ok'),
  photoSetTiltTurn: (id: string, t: number | null) => (calls.push(`tturn ${id}=${t}`), 'ok'),
  photoSetTiltGiven: (id: string, t: number | null) => (calls.push(`tgiven ${id}=${t}`), 'ok'),
  photoSetTrim: (id: string, a: number | null, b: number | null) => (calls.push(`trim ${id}=${a},${b}`), 'ok'),
  photoSetPoster: (id: string, t: number | null) => (calls.push(`poster ${id}=${t}`), 'ok'),
  photoSetMute: (ids: string[], on: boolean) => (calls.push(`mute ${ids}=${on}`), 'ok'),
};
const data = (s: M) => s.data;
const pic = (id: string, o: Partial<MediaData> = {}): M => ({ type: 'photo', id, data: { ...NO_CLIP, trip: 't1', time: '2026-12-13T09:00:00-05:00', seconds: null, clip: false, depth: null, ...o } });
const vn = (id: string, o: Partial<MediaData> = {}): M => ({ type: 'voice', id, data: { ...NO_CLIP, trip: 't1', time: '2026-12-13T09:00:00-05:00', seconds: 18, clip: false, depth: null, ...o } });
const tripsP = () => [{ id: 't1', name: 'Trip 1', date: '2026-12-13' }, { id: 't2', name: 'Trip 2', date: '2026-12-14' }];
const timeP = mediaTimeProp<M>(io, data, tripsP, () => 0);
const tripP = mediaTripProp<M>(io, data, tripsP);
const headP = photoHeadingProp<M>(io, data, () => null);
const tiltP = photoTiltProp<M>(io, data, () => null);
const [inP, outP, posterP, muteP] = clipProps<M>(io, data);
const [lenP, depthP] = mediaInfoProps<M>(data);

ok(commonProps([pic('p1'), vn('v1')], [timeP, tripP, headP]).map((p) => p.id).join() === 'media.time,media.trip', 'a photo and a voice note share Time and Trip, not Heading');
calls.length = 0;
timeP.write(pic('p1'), '2026-12-13T16:30');
ok(calls.join() === 'taken p1=2026-12-13T16:30:00-05:00', `a typed time is written in its own zone (got ${calls.join()})`);
calls.length = 0;
const three = [pic('a', { time: '2026-12-13T09:00:00-05:00' }), pic('b', { time: '2026-12-13T09:08:00-05:00' }), vn('c', { time: '2026-12-13T09:29:00-05:00' })];
ok(relative(three, timeP) && !relative([three[0]], timeP), 'several picked: Shift all by');
ok(shiftAll(three, timeP, 65) === 'ok' && calls.join('|') === 'taken a=2026-12-13T10:05:00-05:00|taken b=2026-12-13T10:13:00-05:00|recorded c=2026-12-13T10:34:00-05:00', `each moved by the same minutes (got ${calls.join('|')})`);
const off = timeP.hint!([pic('x', { time: '2026-12-14T00:35:00-05:00' }), pic('y')]);
ok(!!off && off.text.includes('1 of 2') && off.fix?.label === 'Move to Trip 2', `off its trip's date: a note and Move to (got ${off?.text} / ${off?.fix?.label})`);
calls.length = 0;
off!.fix!.run();
ok(calls.join() === 'trip x=t2', 'Move to changes only the one off its date');
ok(timeP.hint!([pic('y')]) === null, 'on its date: no note');

calls.length = 0;
const withReading = pic('h', { heading: 200, shown_heading: 204, declination: 4 });
headP.write(withReading, 210);
ok(calls.join() === 'turn h=6', `a typed heading turns the reading by the difference (got ${calls.join()})`);
calls.length = 0;
headP.write(withReading, null);
ok(calls.join() === 'hturn h=null', 'emptied: the correction goes, the reading stays');
const pitch = pic('n', { heading: null, shown_heading: null, declination: 4 });
ok(headP.gate!.when(pitch) && !headP.gate!.when(withReading) && headP.gate!.press === 'Type one…', 'no reading: Type one… first');
calls.length = 0;
headP.write(pitch, 100);
ok(calls.join() === 'hgiven n=96', 'typed for a photo with no reading: given, magnetic');
calls.length = 0;
ok(shiftAll([withReading, pitch], headP, 5) === 'ok' && calls.join('|') === 'turn h=5|turn n=5', 'Turn all by turns each (the engine leaves one with nothing)');
ok(headP.several === 'Turn all by' && tiltP.several === 'Tilt all by', 'the relative words');
calls.length = 0;
tiltP.write(pic('t', { tilt: 5, shown_tilt: 5 }), 9);
ok(calls.join() === 'tilt t=4', 'a typed tilt corrects by the difference');

const clipS = pic('c1', { clip: true, seconds: 24, span: [2, 10], trim_in: 2, trim_out: 10, poster_at: 6, depth: 'lidar' });
ok(inP.applies(clipS) && !inP.applies(pic('s1')), 'trim settings only on a clip');
calls.length = 0;
inP.write(clipS, 3);
outP.write(clipS, null);
posterP.write(clipS, 7);
muteP.write(clipS, true);
ok(calls.join('|') === 'trim c1=3,10|trim c1=2,null|poster c1=7|mute c1=true', `In keeps Out, Out keeps In (got ${calls.join('|')})`);
ok(sharedValue([clipS], posterP).value === 6, 'the poster shown');
ok(lenP.read(clipS) === '0:24' && lenP.read(vn('v9')) === '0:18' && depthP.read(clipS) === 'Measured', 'Length and Depth read');
ok(!depthP.applies(vn('v9')) && lenP.write(clipS, 'x').startsWith('error'), 'read only');
```

Run: `cd apps/web && npm run test:media`
Expected: FAIL, cannot find module `../src/lib/media-props.ts`.

- [ ] **Step 2: properties.ts.** In `apps/web/src/lib/properties.ts`:

Replace

```ts
/** How a property is edited. `press` is a switch shown as a button that changes it each press (Flip side). */
export type Control = 'length' | 'angle' | 'toggle' | 'press' | 'text' | 'note' | 'select' | 'range' | 'color';
```

with

```ts
/** How a property is edited. `press` is a switch shown as a button that changes it each press (Flip side). `info` is
 * read-only words; `datetime` a date and time typed in the item's own zone; `cliptime` a time in a clip (`m:ss.s`). */
export type Control = 'length' | 'angle' | 'toggle' | 'press' | 'text' | 'note' | 'select' | 'range' | 'color' | 'info' | 'datetime' | 'cliptime';
```

Replace

```ts
export const GROUPS = ['Note', 'Symbol', 'Line', 'Text format', 'Leader', 'Dimensions', 'Measured', 'Flags', 'Mark', 'Scan', 'Photo', 'Voice note', 'Caver'] as const;
```

with

```ts
export const GROUPS = ['Clip', 'Note', 'Symbol', 'Line', 'Text format', 'Leader', 'Dimensions', 'Measured', 'Flags', 'Mark', 'Scan', 'Photo', 'Voice note', 'Aim', 'Trip', 'By', 'Info', 'Caver'] as const;
```

Replace

```ts
  /** Whether this setting exists for that object. */
  applies(s: S): boolean;
```

with

```ts
  /** Several picked: change each by an amount instead of setting one value on all (times move by minutes, headings turn
   * by degrees), so their differences are kept. Gives `ok` or `error: ...`. */
  shift?(s: S, delta: number): string;
  /** The words for that change (`Shift all by`, `Turn all by`). */
  several?: string;
  /** A value a person must ask for before it can be typed (a photo with no bearing): the words shown, the button that
   * opens the field, and which objects it holds for. */
  gate?: { text: string; press: string; when(s: S): boolean };
  /** A note under the setting about the picked things as they are now (a time off its trip's date), with a fix to offer. */
  hint?(subjects: S[]): { text: string; fix?: { label: string; run(): string } } | null;
  /** Whether this setting exists for that object. */
  applies(s: S): boolean;
```

Append at the end of the file:

```ts
/** True when the property shows its relative change: several things picked and it has one. */
export const relative = <S extends Subject>(subjects: S[], p: Prop<S>): boolean => subjects.length > 1 && !!p.shift;

/** Changes every subject by `delta` through the property's relative change. Returns `ok`, or the last error. */
export function shiftAll<S extends Subject>(subjects: S[], p: Prop<S>, delta: number): string {
  if (!p.shift) return 'error: this setting cannot be changed by an amount';
  let out = 'ok';
  for (const s of subjects) {
    const r = p.shift(s, delta);
    if (r !== 'ok') out = r;
  }
  return out;
}
```

- [ ] **Step 3: Create `apps/web/src/lib/media-props.ts`:**

```ts
// The settings of photos, clips and voice notes added by putting media on the registry (spec
// 2026-12-14-media-registry): Trip and Time (one property each for photos and voice notes, so a mixed pick changes them
// together), a photo's Heading and Tilt (a correction kept as a turn; "Type one…" for one with no reading), a clip's
// In, Out, Poster and Mute, and the read-only Length and Depth. Several picked: Time shifts all by minutes and Heading and
// Tilt turn all by degrees, so their differences are kept. Engine-free (the engine comes in as `MediaIO`).
import type { Prop, Subject, Value } from './properties';
import { lengthText, shownHeadingAt, shownTiltAt, turnToShow, type Span, type TrackAt } from './media-span';
import { fromLocalInput, shiftIso, tripNote, type TripDay } from './media-time';

/** The engine calls the media settings write through (lib/engine.ts). */
export interface MediaIO {
  photoSetTrip(ids: string[], trip: string): string;
  noteSetTrip(ids: string[], trip: string): string;
  photoSetTaken(id: string, iso: string): string;
  noteSetRecorded(id: string, iso: string): string;
  photoTurnHeading(ids: string[], delta: number): string;
  photoSetHeadingTurn(id: string, turn: number | null): string;
  photoSetHeadingGiven(id: string, magnetic: number | null): string;
  photoTurnTilt(ids: string[], delta: number): string;
  photoSetTiltTurn(id: string, turn: number | null): string;
  photoSetTiltGiven(id: string, tilt: number | null): string;
  photoSetTrim(id: string, start: number | null, end: number | null): string;
  photoSetPoster(id: string, at: number | null): string;
  photoSetMute(ids: string[], on: boolean): string;
}

/** What the media settings read from a photo or voice-note subject (a voice note has no aim and no clip parts). */
export interface MediaData {
  trip: string | null;
  /** When it was taken or recorded (ISO 8601 with its offset), or ''. */
  time: string;
  /** A clip's or a voice note's length in seconds; null for a still. */
  seconds: number | null;
  /** A photo that is a clip. */
  clip: boolean;
  heading: number | null;
  heading_given: number | null;
  heading_turn: number;
  tilt: number | null;
  tilt_given: number | null;
  tilt_turn: number;
  shown_heading: number | null;
  shown_tilt: number | null;
  declination: number | null;
  trim_in: number | null;
  trim_out: number | null;
  poster_at: number | null;
  span: Span | null;
  mute: boolean;
  /** The clip's depth as loaded (`lidar` measured, `estimated`), or null. */
  depth: 'lidar' | 'estimated' | null;
}

/** The aim and clip parts of something that has neither (a voice note). */
export const NO_CLIP = {
  heading: null,
  heading_given: null,
  heading_turn: 0,
  tilt: null,
  tilt_given: null,
  tilt_turn: 0,
  shown_heading: null,
  shown_tilt: null,
  declination: null,
  trim_in: null,
  trim_out: null,
  poster_at: null,
  span: null,
  mute: false,
} satisfies Omit<MediaData, 'trip' | 'time' | 'seconds' | 'clip' | 'depth'>;

const isMedia = (s: Subject): boolean => s.type === 'photo' || s.type === 'voice';
const num = (v: Value): number | null => (typeof v === 'number' && Number.isFinite(v) ? v : null);
const round1 = (v: number | null): number | null => (v === null ? null : Math.round(v * 10) / 10);

/** Which trip a photo or voice note was on: a choice of the cave's trips ('' for none). */
export function mediaTripProp<S extends Subject>(io: MediaIO, data: (s: S) => MediaData, trips: () => TripDay[]): Prop<S> {
  return {
    id: 'media.trip',
    label: 'Trip',
    group: 'Trip',
    control: 'select',
    options: () => [['', 'No trip'], ...trips().map((t): [string, string] => [t.id, t.name || t.date || 'Trip'])],
    applies: isMedia,
    read: (s) => data(s).trip ?? '',
    write: (s, v) => (s.type === 'photo' ? io.photoSetTrip([s.id], String(v ?? '')) : io.noteSetTrip([s.id], String(v ?? ''))),
  };
}

/** When a photo was taken or a voice note recorded: typed in its own zone; several picked, shifted all by minutes. */
export function mediaTimeProp<S extends Subject>(io: MediaIO, data: (s: S) => MediaData, trips: () => TripDay[], device: () => number): Prop<S> {
  const put = (s: S, iso: string) => (s.type === 'photo' ? io.photoSetTaken(s.id, iso) : io.noteSetRecorded(s.id, iso));
  const moveTrip = (s: S, trip: string) => (s.type === 'photo' ? io.photoSetTrip([s.id], trip) : io.noteSetTrip([s.id], trip));
  return {
    id: 'media.time',
    label: 'Time',
    group: 'Trip',
    control: 'datetime',
    several: 'Shift all by',
    applies: isMedia,
    read: (s) => data(s).time || null,
    write: (s, v) => {
      if (v === null || v === '') return put(s, '');
      const iso = fromLocalInput(String(v), data(s).time, device());
      return iso === null ? 'error: not a date and time' : put(s, iso);
    },
    shift: (s, minutes) => (data(s).time ? put(s, shiftIso(data(s).time, minutes, device())) : 'ok'),
    hint: (subjects) => {
      const note = tripNote(subjects.map((s) => ({ id: s.id, time: data(s).time, trip: data(s).trip })), trips(), device());
      if (!note) return null;
      const text = subjects.length === 1 ? "Not on its trip's date" : `${note.ids.length} of ${subjects.length} are no longer on their trip's date`;
      const to = note.moveTo;
      if (!to) return { text };
      return {
        text,
        fix: {
          label: `Move to ${to.name || to.date}`,
          run: () => {
            let r = 'ok';
            for (const s of subjects) {
              if (!note.ids.includes(s.id)) continue;
              const x = moveTrip(s, to.id);
              if (x !== 'ok') r = x;
            }
            return r;
          },
        },
      };
    },
  };
}

/** A photo's Heading (true): a correction of the reading; typed for one with no reading after Type one…; several picked, turned all by. */
export function photoHeadingProp<S extends Subject>(io: MediaIO, data: (s: S) => MediaData, track: (id: string) => TrackAt | null): Prop<S> {
  const shown = (s: S) => shownHeadingAt(data(s), track(s.id));
  return {
    id: 'photo.heading',
    label: 'Heading',
    group: 'Aim',
    control: 'angle',
    several: 'Turn all by',
    applies: (s) => s.type === 'photo',
    read: (s) => round1(shown(s)),
    write: (s, v) => {
      const d = data(s);
      const want = num(v);
      if (d.heading !== null) {
        if (want === null) return io.photoSetHeadingTurn(s.id, null);
        const now = shown(s);
        return now === null ? 'error: no heading to turn' : io.photoTurnHeading([s.id], turnToShow(now, want));
      }
      return io.photoSetHeadingGiven(s.id, want === null ? null : want - (d.declination ?? 0));
    },
    shift: (s, delta) => io.photoTurnHeading([s.id], delta),
    gate: { text: 'no bearing', press: 'Type one…', when: (s) => data(s).heading === null && data(s).heading_given === null },
  };
}

/** A photo's Tilt: a correction of the reading; typed for one with none after Type one…; several picked, tilted all by. */
export function photoTiltProp<S extends Subject>(io: MediaIO, data: (s: S) => MediaData, track: (id: string) => TrackAt | null): Prop<S> {
  const shown = (s: S) => shownTiltAt(data(s), track(s.id));
  const clamp = (v: number) => Math.max(-90, Math.min(90, v));
  return {
    id: 'photo.tilt',
    label: 'Tilt',
    group: 'Aim',
    control: 'angle',
    several: 'Tilt all by',
    applies: (s) => s.type === 'photo',
    read: (s) => round1(shown(s)),
    write: (s, v) => {
      const d = data(s);
      const want = num(v);
      if (d.tilt !== null) {
        if (want === null) return io.photoSetTiltTurn(s.id, null);
        const now = shown(s);
        return now === null ? 'error: no tilt to correct' : io.photoTurnTilt([s.id], clamp(want) - now);
      }
      return io.photoSetTiltGiven(s.id, want === null ? null : clamp(want));
    },
    shift: (s, delta) => io.photoTurnTilt([s.id], delta),
    gate: { text: 'not measured', press: 'Type one…', when: (s) => data(s).tilt === null && data(s).tilt_given === null },
  };
}

/** A clip's In, Out and Poster (times in the clip; emptied: the clip's own end, or the middle) and Mute. */
export function clipProps<S extends Subject>(io: MediaIO, data: (s: S) => MediaData): Prop<S>[] {
  const isClip = (s: S) => s.type === 'photo' && data(s).clip;
  return [
    { id: 'clip.in', label: 'In', group: 'Clip', control: 'cliptime', applies: isClip, read: (s) => data(s).span?.[0] ?? null, write: (s, v) => io.photoSetTrim(s.id, num(v), data(s).trim_out) },
    { id: 'clip.out', label: 'Out', group: 'Clip', control: 'cliptime', applies: isClip, read: (s) => data(s).span?.[1] ?? null, write: (s, v) => io.photoSetTrim(s.id, data(s).trim_in, num(v)) },
    { id: 'clip.poster', label: 'Poster', group: 'Clip', control: 'cliptime', applies: isClip, read: (s) => data(s).poster_at, write: (s, v) => io.photoSetPoster(s.id, num(v)) },
    { id: 'clip.mute', label: 'Mute', group: 'Clip', control: 'toggle', look: 'button', face: 'mute', applies: isClip, read: (s) => data(s).mute, write: (s, v) => io.photoSetMute([s.id], !!v) },
  ];
}

/** Read-only facts: a clip's or note's Length, and a clip's Depth (Measured by LiDAR, or Estimated). */
export function mediaInfoProps<S extends Subject>(data: (s: S) => MediaData): Prop<S>[] {
  const readOnly = () => 'error: this is read only';
  return [
    {
      id: 'media.length',
      label: 'Length',
      group: 'Info',
      control: 'info',
      applies: (s) => (s.type === 'photo' && data(s).clip) || s.type === 'voice',
      read: (s) => {
        const n = data(s).seconds;
        return n === null ? null : lengthText(n);
      },
      write: readOnly,
    },
    {
      id: 'clip.depth',
      label: 'Depth',
      group: 'Info',
      control: 'info',
      applies: (s) => s.type === 'photo' && data(s).depth !== null,
      read: (s) => (data(s).depth === 'lidar' ? 'Measured' : 'Estimated'),
      write: readOnly,
    },
  ];
}
```

- [ ] **Step 4: Run the test.** `cd apps/web && npm run test:media` → `media ok`.

- [ ] **Step 5: By gets its own group** (decision 10). In `apps/web/src/lib/caver-props.ts`, in `photoByProp` replace `group: 'Photo',` with `group: 'By',` and in `noteByProp` replace `group: 'Voice note',` with `group: 'By',`.

- [ ] **Step 6: Wire them in `property-defs.ts`.** Add imports below `import { voiceStationProp, voiceTextProp } from './voice-props';`:

```ts
import { clipProps, mediaInfoProps, mediaTimeProp, mediaTripProp, photoHeadingProp, photoTiltProp, NO_CLIP, type MediaData } from './media-props';
import { photos } from './photos.svelte';
import { trackAt } from './clip-track';
import { deviceOffset, type TripDay } from './media-time';
import type { TrackAt } from './media-span';
```

After `const voiceOf = (s: Subject): VoiceNoteInfo => s.data as VoiceNoteInfo;` add:

```ts
/** What the media settings read (lib/media-props.ts) from a photo or voice note. */
const mediaOf = (s: Subject): MediaData => {
  if (s.type === 'voice') {
    const n = voiceOf(s);
    return { ...NO_CLIP, trip: n.trip, time: n.recorded_at, seconds: n.seconds, clip: false, depth: null };
  }
  const p = photoOf(s);
  return {
    trip: p.trip,
    time: p.taken_at,
    seconds: p.seconds,
    clip: p.seconds !== null,
    heading: p.heading,
    heading_given: p.heading_given,
    heading_turn: p.heading_turn,
    tilt: p.tilt,
    tilt_given: p.tilt_given,
    tilt_turn: p.tilt_turn,
    shown_heading: p.shown_heading,
    shown_tilt: p.shown_tilt,
    declination: p.declination,
    trim_in: p.trim_in,
    trim_out: p.trim_out,
    poster_at: p.poster_at,
    span: p.span,
    mute: p.mute,
    depth: photos.depth[s.id]?.source ?? null,
  };
};
/** The cave's trips with their dates, for Trip and the trip-date note. */
const tripDays = (): TripDay[] => {
  try {
    return engine.notebookTrips().map((t) => ({ id: t.id, name: t.name, date: t.date }));
  } catch {
    return [];
  }
};
/** A clip's direction track read at a time, or null when it has none loaded. */
const trackOf = (id: string): TrackAt | null => {
  const t = photos.tracks[id];
  return t ? (x: number) => trackAt(t, x) : null;
};
```

In `PROPERTIES`, replace

```ts
  photoStationProp(engine, (s) => ({ station: photoOf(s).station }), stationChoices),
```

with

```ts
  ...clipProps(engine, mediaOf),
  photoStationProp(engine, (s) => ({ station: photoOf(s).station }), stationChoices),
  photoHeadingProp(engine, mediaOf, trackOf),
  photoTiltProp(engine, mediaOf, trackOf),
  mediaTripProp(engine, mediaOf, tripDays),
  mediaTimeProp(engine, mediaOf, tripDays, () => deviceOffset()),
  ...mediaInfoProps(mediaOf),
```

`engine` satisfies `MediaIO`: its wrappers (Task 4) take the same first arguments and an optional `scope`.

- [ ] **Step 7: RegistryGroup draws the new controls.** In `apps/web/src/components/RegistryGroup.svelte`:

Replace `  import { FlipHorizontal2, Landmark } from '@lucide/svelte';` with `  import { FlipHorizontal2, Landmark, VolumeX } from '@lucide/svelte';`.

Replace `  import { pressState, sharedValue, writeAll, type Prop, type Value } from '../lib/properties';` with

```ts
  import { pressState, relative, sharedValue, shiftAll, writeAll, type Prop, type Value } from '../lib/properties';
  import { deviceOffset, localInput, parseShift } from '../lib/media-time';
  import { clipTimeText, parseClipTime } from '../lib/media-span';
```

Replace `  const ICONS: Record<string, Component<any>> = { landmark: Landmark, flip: FlipHorizontal2 };` with `  const ICONS: Record<string, Component<any>> = { landmark: Landmark, flip: FlipHorizontal2, mute: VolumeX };`.

Replace `  let noteAt = $state(0);` with

```ts
  let noteAt = $state(0);
  /** Settings whose Type one… was pressed (their field is open). */
  let opened = $state<Record<string, boolean>>({});
```

and in the pick-change effect replace `      noteAt = 0;` with

```ts
      noteAt = 0;
      opened = {};
```

Insert before `  function stationNote(text: string) {`:

```ts
  /** Several picked: each is changed by the typed amount (minutes for a time, degrees for an angle), one undo step. */
  function shiftBy(p: Prop, input: HTMLInputElement) {
    const t = input.value.trim();
    if (!t) return;
    const d = p.control === 'datetime' ? parseShift(t) : Number(t.replace('°', '').replace('−', '-'));
    if (d === null || !Number.isFinite(d)) {
      message = p.control === 'datetime' ? 'Type a shift like +1 h 05 min' : 'Not a number of degrees';
      return;
    }
    input.value = '';
    report(engine.editGroup(() => shiftAll(subjects, p, d)));
  }
  /** A typed time in the clip (`m:ss.s`; empty: the clip's own end or the middle). */
  function clipTime(p: Prop, input: HTMLInputElement) {
    const t = input.value.trim();
    if (t === '') return write(p, null);
    const v = parseClipTime(t);
    if (v === null) {
      message = 'Type a time like 0:12.5';
      return;
    }
    write(p, v);
  }
  /** Shown as words and a Type one… button until pressed: one thing picked that has no reading. */
  const gated = (p: Prop): boolean => subjects.length === 1 && !!p.gate?.when(subjects[0]) && !opened[p.id];
  const hints = $derived(
    list.flatMap((p) => {
      const h = p.hint?.(subjects);
      return h ? [{ id: p.id, ...h }] : [];
    }),
  );
```

In the markup, replace

```svelte
            {#if p.control === 'toggle'}
              <label class="chk"><input type="checkbox" checked={sv.value === true} indeterminate={sv.various} onchange={(e) => write(p, e.currentTarget.checked)} />{p.label}</label>
            {:else if p.control === 'length'}
```

with

```svelte
            {#if relative(subjects, p)}
              <label class="num"><span>{p.several ?? p.label}</span><input type="text" placeholder={p.control === 'datetime' ? '+1 h 05 min' : '±°'} aria-label={p.several ?? p.label} onchange={(e) => shiftBy(p, e.currentTarget)} onkeydown={(e) => e.key === 'Enter' && e.currentTarget.blur()} /></label>
            {:else if gated(p)}
              <span class="num"><span>{p.label}</span><i class="none">{p.gate?.text}</i><button class="small" onclick={() => (opened = { ...opened, [p.id]: true })}>{p.gate?.press}</button></span>
            {:else if p.control === 'info'}
              <span class="num"><span>{p.label}</span><b>{sv.various ? 'VARIOUS' : String(sv.value ?? '—')}</b></span>
            {:else if p.control === 'datetime'}
              <label class="num"><span>{p.label}</span><input class="when" type="datetime-local" value={sv.various ? '' : localInput(String(sv.value ?? ''), deviceOffset())} aria-label={p.label} onchange={(e) => write(p, e.currentTarget.value)} /></label>
            {:else if p.control === 'cliptime'}
              <label class="num"><span>{p.label}</span><input type="text" inputmode="decimal" value={sv.various || sv.value === null ? '' : clipTimeText(sv.value as number)} placeholder={sv.various ? 'VARIOUS' : 'm:ss.s'} aria-label={p.label} onchange={(e) => clipTime(p, e.currentTarget)} onkeydown={(e) => e.key === 'Enter' && e.currentTarget.blur()} /></label>
            {:else if p.control === 'toggle'}
              <label class="chk"><input type="checkbox" checked={sv.value === true} indeterminate={sv.various} onchange={(e) => write(p, e.currentTarget.checked)} />{p.label}</label>
            {:else if p.control === 'length'}
```

Replace `  {#if message}<span class="msg" role="alert">{message}</span>{/if}` with

```svelte
  {#each hints as h (h.id)}
    <span class="hint" role="status">{h.text}{#if h.fix}{@const fix = h.fix}<button class="small" onclick={() => report(engine.editGroup(() => fix.run()))}>{fix.label}</button>{/if}</span>
  {/each}
  {#if message}<span class="msg" role="alert">{message}</span>{/if}
```

Add to the `<style>`:

```css
  .num input.when { width: 13em; text-align: left; }
  .none { color: var(--muted); font-style: normal; }
  .hint { display: inline-flex; flex-direction: column; align-items: flex-start; gap: 2px; max-width: 170px; color: var(--muted); font-size: 11px; white-space: normal; }
```

- [ ] **Step 8: CommonProps (the phone) draws them too.** In `apps/web/src/components/CommonProps.svelte`:

Replace `  import { FlipHorizontal2, Landmark } from '@lucide/svelte';` with `  import { FlipHorizontal2, Landmark, VolumeX } from '@lucide/svelte';`; replace the properties import line with

```ts
  import { byGroup, pressState, relative, sharedValue, shiftAll, writeAll, type Prop, type Value } from '../lib/properties';
  import { deviceOffset, localInput, parseShift } from '../lib/media-time';
  import { clipTimeText, parseClipTime } from '../lib/media-span';
```

Replace `  const ICONS: Record<string, Component<any>> = { landmark: Landmark };` with `  const ICONS: Record<string, Component<any>> = { landmark: Landmark, mute: VolumeX };`.

Insert before `  /** The Dimensions group shows each edge's distance with its open box beside it. */`:

```ts
  /** Settings whose Type one… was pressed, for the picked things now. */
  let opened = $state<Record<string, boolean>>({});
  const pickKey = $derived(subjects.map((s) => `${s.type}:${s.id}`).join('|'));
  $effect(() => {
    void pickKey;
    untrack(() => (opened = {}));
  });
  /** Several picked: each is changed by the typed amount, one undo step. */
  function shiftBy(p: Prop, text: string) {
    const t = text.trim();
    if (!t) return;
    const d = p.control === 'datetime' ? parseShift(t) : Number(t.replace('°', '').replace('−', '-'));
    if (d === null || !Number.isFinite(d)) {
      message = p.control === 'datetime' ? 'Type a shift like +1 h 05 min' : 'Not a number of degrees';
      return;
    }
    const r = engine.editGroup(() => shiftAll(subjects, p, d));
    message = r === 'ok' ? '' : r.replace(/^error: /, '');
    changed();
    onwrite?.(scopes);
  }
  function clipTime(p: Prop, text: string) {
    const t = text.trim();
    if (t === '') return write(p, null);
    const v = parseClipTime(t);
    if (v === null) message = 'Type a time like 0:12.5';
    else write(p, v);
  }
  const gated = (p: Prop): boolean => subjects.length === 1 && !!p.gate?.when(subjects[0]) && !opened[p.id];
  const hints = $derived(
    shared.flatMap((p) => {
      const h = p.hint?.(subjects);
      return h ? [{ id: p.id, ...h }] : [];
    }),
  );
```

In `scopes`, replace

```ts
    const names: Record<string, string> = { stations: 'the survey', map: 'the map', profile: 'the profile', section: 'the cross section', scans: 'the scans', cavers: 'the Cavers list' };
    const seen = new Set<string>();
    for (const s of subjects) seen.add(s.type === 'drawn' ? (s.data as { view: string }).view : s.type === 'scan' ? 'scans' : s.type === 'caver' ? 'cavers' : 'stations');
```

with

```ts
    const names: Record<string, string> = { stations: 'the survey', map: 'the map', profile: 'the profile', section: 'the cross section', scans: 'the scans', cavers: 'the Cavers list', photos: 'Photos', notes: 'Notes' };
    const seen = new Set<string>();
    const own: Record<string, string> = { scan: 'scans', caver: 'cavers', photo: 'photos', voice: 'notes', measure: 'photos' };
    for (const s of subjects) seen.add(s.type === 'drawn' ? (s.data as { view: string }).view : (own[s.type] ?? 'stations'));
```

In the items markup, replace

```svelte
              {#if p.control === 'press'}
```

with

```svelte
              {#if relative(subjects, p)}
                <label class="txt"><span>{p.several ?? p.label}</span><input type="text" placeholder={p.control === 'datetime' ? '+1 h 05 min' : '±°'} aria-label={p.several ?? p.label} onchange={(e) => shiftBy(p, e.currentTarget.value)} /></label>
              {:else if gated(p)}
                <span class="num"><span>{p.label}</span><i class="none">{p.gate?.text}</i><button type="button" class="small" onclick={() => (opened = { ...opened, [p.id]: true })}>{p.gate?.press}</button></span>
              {:else if p.control === 'info'}
                <span class="num"><span>{p.label}</span><b>{sv.various ? 'VARIOUS' : String(sv.value ?? '—')}</b></span>
              {:else if p.control === 'datetime'}
                <label class="txt"><span>{p.label}</span><input type="datetime-local" value={sv.various ? '' : localInput(String(sv.value ?? ''), deviceOffset())} aria-label={p.label} onchange={(e) => write(p, e.currentTarget.value)} /></label>
              {:else if p.control === 'cliptime'}
                <label class="num"><span>{p.label}</span><input type="text" inputmode="decimal" value={sv.various || sv.value === null ? '' : clipTimeText(sv.value as number)} placeholder={sv.various ? 'VARIOUS' : 'm:ss.s'} aria-label={p.label} onchange={(e) => clipTime(p, e.currentTarget.value)} /></label>
              {:else if p.control === 'press'}
```

Replace `  {#if message}<div class="msg" role="alert">{message}</div>{/if}` with

```svelte
  {#each hints as h (h.id)}
    <div class="hint" role="status">{h.text}{#if h.fix}{@const fix = h.fix}<button type="button" class="small" onclick={() => { const r = engine.editGroup(() => fix.run()); message = r === 'ok' ? '' : r.replace(/^error: /, ''); changed(); }}>{fix.label}</button>{/if}</div>
  {/each}
  {#if message}<div class="msg" role="alert">{message}</div>{/if}
```

Add to the `<style>`:

```css
  .none { color: var(--muted); font-style: normal; }
  .num b { color: var(--text); font-weight: 600; }
  .hint { display: flex; align-items: center; gap: 8px; flex-wrap: wrap; color: var(--muted); font-size: 12px; }
```

- [ ] **Step 9: Checks.**

```bash
cd apps/web && npm run test:media && npm run test:properties && npm run test:ribbongroups && npx svelte-check
```

Expected: `media ok`, `properties ok`, `ribbon groups: ok`, 0 errors.

- [ ] **Step 10: Commit**

```bash
git add apps/web/src/lib/properties.ts apps/web/src/lib/media-props.ts apps/web/src/lib/caver-props.ts apps/web/src/lib/property-defs.ts apps/web/src/components/RegistryGroup.svelte apps/web/src/components/CommonProps.svelte apps/web/tests/media.check.ts
git commit -m "feat(web): media settings in the property registry; info, date-time, clip-time and shift-all controls

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>"
```

---

### Task 7: One playhead, the MediaPlayer, and the ribbon's Clip and Playback groups

**Goal:** A picked clip or voice note gets its player in the ribbon (desktop): the Clip registry group starts with the player and the trim track, a voice note gets a Playback group, neither ever folds; Play on a clip shows it in the Photos panel (opening the panel when closed); photos and voice notes, one or several, are drawn from the registry (What, registry groups, Actions with View), and their own inspector tabs are gone.

**Files:**
- Create: `apps/web/src/lib/clip-play.ts`
- Create: `apps/web/src/lib/media-play.svelte.ts`
- Create: `apps/web/src/components/MediaPlayer.svelte`
- Modify: `apps/web/src/lib/voice.svelte.ts` (`seekNote`; `playNote` applies a waiting seek)
- Modify: `apps/web/src/lib/ribbon-groups.ts`, `apps/web/src/lib/pick-facts.ts`, `apps/web/tests/ribbon-groups.check.ts`
- Modify: `apps/web/src/components/Ribbon.svelte` (`Group.keep`, `collapsed`, `BY_REGISTRY`, `pickGroups`)
- Modify: `apps/web/src/components/RegistryGroup.svelte` (player in the Clip group; Set from playhead)
- Modify: `apps/web/src/components/PickWhat.svelte`, `apps/web/src/components/PickActions.svelte`
- Modify: `apps/web/src/lib/inspectors.ts`; Delete: `apps/web/src/components/PhotoTab.svelte`, `apps/web/src/components/VoiceNoteTab.svelte`
- Modify: `apps/web/src/components/PhoneObjectSettings.svelte` (`REGISTRY_NAMES`)
- Modify: `apps/web/src/panels/PhotosPanel.svelte` (shows what Play asks for; its large clip follows the span and drives the playhead)

**Acceptance Criteria:**
- [ ] `npm run test:ribbongroups` prints `ribbon groups: ok` with the new cases: one photo is `Photo` with View and Done; one clip is `Clip`; one voice note is `Voice note`; two clips are `Selection (2)` with Done only.
- [ ] In the dev build on Pitfall Cave with a clip: picking it shows the tab `Clip` with What, Clip (player, In, Out, Poster, Mute), Note, Photo, Aim, Trip, By, Info, Actions; Play with the Photos panel closed opens it and plays the clip from its span; at 900 px wide every group but What and Clip may fold, Clip never does, and the ribbon's height does not change.
- [ ] Picking a voice note shows a Playback group that plays and scrubs it.
- [ ] `npx svelte-check` 0 errors; `npm test` passes.

**Verify:** `cd apps/web && npm run test:ribbongroups && npx svelte-check && npm test` → `ribbon groups: ok`, 0 errors, all pass.

**Steps:**

- [ ] **Step 1: Failing ribbon-groups cases.** In `apps/web/tests/ribbon-groups.check.ts` replace

```ts
const none: PickFacts = { stations: 0, legs: 0, splays: 0, drawn: [], others: 0 };
```

with

```ts
const none: PickFacts = { stations: 0, legs: 0, splays: 0, drawn: [], photos: 0, clips: 0, voices: 0, others: 0 };
```

and insert before `// a switch drawn as a button`:

```ts
// photos, clips and voice notes (spec 2026-12-14-media-registry)
ok(tabTitle({ ...none, photos: 1 }) === 'Photo' && tabTitle({ ...none, clips: 1 }) === 'Clip' && tabTitle({ ...none, voices: 1 }) === 'Voice note', 'one photo, clip or voice note names itself');
ok(whatName({ ...none, clips: 1 }) === 'Clip' && whatName({ ...none, voices: 1 }) === 'Voice note', 'What: one clip or note');
ok(tabTitle({ ...none, clips: 2 }) === 'Selection (2)' && tabTitle({ ...none, photos: 1, voices: 1 }) === 'Selection (2)', 'several media: Selection');
ok(ids({ ...none, photos: 1 }) === 'view,done' && ids({ ...none, clips: 1 }) === 'view,done', 'one photo or clip: View, Done');
ok(ids({ ...none, clips: 2 }) === 'done' && ids({ ...none, voices: 1 }) === 'done', 'several, or a voice note: Done');
```

Run: `cd apps/web && npm run test:ribbongroups` → FAIL lines for the new cases.

- [ ] **Step 2: ribbon-groups.ts.** In `apps/web/src/lib/ribbon-groups.ts`:

Replace

```ts
/** What is picked: counts of survey things and the drawn objects, and anything else (photos, voice notes ...). */
export interface PickFacts {
  stations: number;
  legs: number;
  splays: number;
  drawn: DrawnFacts[];
  others: number;
}
```

with

```ts
/** What is picked: counts of survey things, the drawn objects, stills, clips and voice notes, and anything else (scans, measurements ...). */
export interface PickFacts {
  stations: number;
  legs: number;
  splays: number;
  drawn: DrawnFacts[];
  photos: number;
  clips: number;
  voices: number;
  others: number;
}
```

Replace `export type ActionId = 'section' | 'undo-stations' | 'refit' | 'station-swap' | 'join' | 'edit-pattern' | 'reset-style' | 'add-arrow' | 'remove-arrow' | 'done';` with

```ts
export type ActionId = 'section' | 'undo-stations' | 'refit' | 'station-swap' | 'join' | 'edit-pattern' | 'reset-style' | 'add-arrow' | 'remove-arrow' | 'view' | 'done';
```

Replace `const total = (f: PickFacts): number => f.stations + f.legs + f.splays + f.drawn.length + f.others;` with

```ts
const total = (f: PickFacts): number => f.stations + f.legs + f.splays + f.drawn.length + f.photos + f.clips + f.voices + f.others;
/** The name of one picked photo, clip or voice note, or ''. */
const mediaName = (f: PickFacts): string => (f.photos ? 'Photo' : f.clips ? 'Clip' : f.voices ? 'Voice note' : '');
```

In `tabTitle`, after its line `    if (f.drawn.length) return` (the one returning `Edit` and the drawn label), add the line:

```ts
    if (mediaName(f)) return mediaName(f);
```

In `whatName`, replace `  return f.drawn[0]?.label ?? 'Selection';` with `  return f.drawn[0]?.label ?? (mediaName(f) || 'Selection');`.

In `actionsFor`, replace the last two lines

```ts
  out.push('done');
  return out;
```

with

```ts
  if (one && f.photos + f.clips === 1) out.push('view');
  out.push('done');
  return out;
```

- [ ] **Step 3: pick-facts.ts.** In `apps/web/src/lib/pick-facts.ts` replace `import type { ShotDetail } from './engine';` with `import type { PhotoInfo, ShotDetail } from './engine';`, replace `  const f: PickFacts = { stations: 0, legs: 0, splays: 0, drawn: [], others: 0 };` with `  const f: PickFacts = { stations: 0, legs: 0, splays: 0, drawn: [], photos: 0, clips: 0, voices: 0, others: 0 };` and replace `    } else f.others += 1;` with

```ts
    } else if (s.type === 'photo') {
      if ((s.data as PhotoInfo).seconds !== null) f.clips += 1;
      else f.photos += 1;
    } else if (s.type === 'voice') f.voices += 1;
    else f.others += 1;
```

Run: `npm run test:ribbongroups` → `ribbon groups: ok`.

- [ ] **Step 4: Create `apps/web/src/lib/clip-play.ts`:**

```ts
// Keeps a video showing a clip to the clip's trim span, poster frame and mute (spec 2026-12-14-media-registry,
// decisions 1 to 3): it opens on the poster frame, plays only from In to Out and loops there, is silent when muted, and
// a seek outside the span lands back inside it. Every place a clip plays uses this (the Photos panel, the phone's
// viewer, the clip sheet, the settings strip); a thumbnail shows the poster frame (`posterFrame`). The file is never
// changed: exports and sync copies keep all of it, sound included.
import { inSpan, nextTime, type Span } from './media-span';

/** How a clip plays: its span, poster frame and mute (from the engine's PhotoInfo). */
export interface ClipLook {
  span: Span | null;
  poster: number | null;
  mute: boolean;
}

/** A photo's look; a photo not found plays whole, with its sound. */
export function clipLook(p: { span: Span | null; poster_at: number | null; mute: boolean } | undefined): ClipLook {
  return { span: p?.span ?? null, poster: p?.poster_at ?? null, mute: !!p?.mute };
}

/** Keeps `video` to the look `look()` gives now (read at each step, so an edit applies at once); `onTime` hears the
 *  playhead (seconds, playing). Gives the function that stops it. */
export function followSpan(video: HTMLVideoElement, look: () => ClipLook, onTime?: (t: number, playing: boolean) => void): () => void {
  let frame = 0;
  const tell = () => onTime?.(video.currentTime, !video.paused && !video.ended);
  const tick = () => {
    const l = look();
    video.muted = l.mute;
    if (l.span) {
      const n = nextTime(video.currentTime, l.span);
      if (n !== video.currentTime) video.currentTime = n;
    }
    tell();
    if (!video.paused && !video.ended) frame = requestAnimationFrame(tick);
  };
  const loaded = () => {
    const l = look();
    video.muted = l.mute;
    if (video.paused && l.poster !== null) video.currentTime = l.poster;
    tell();
  };
  const play = () => {
    cancelAnimationFrame(frame);
    const l = look();
    if (l.span && (video.currentTime < l.span[0] || video.currentTime >= l.span[1] - 0.05)) video.currentTime = l.span[0];
    tick();
  };
  const pause = () => {
    cancelAnimationFrame(frame);
    tell();
  };
  const ended = () => {
    const l = look();
    if (!l.span) return tell();
    video.currentTime = l.span[0];
    void video.play().catch(() => {});
  };
  const seeked = () => {
    const l = look();
    if (l.span && !inSpan(video.currentTime, l.span)) video.currentTime = Math.max(l.span[0], Math.min(l.span[1], video.currentTime));
    tell();
  };
  const on: [string, () => void][] = [['loadedmetadata', loaded], ['play', play], ['pause', pause], ['ended', ended], ['seeked', seeked]];
  for (const [k, f] of on) video.addEventListener(k, f);
  if (video.readyState >= 1) loaded();
  if (!video.paused) play();
  return () => {
    cancelAnimationFrame(frame);
    for (const [k, f] of on) video.removeEventListener(k, f);
  };
}

/** For a thumbnail's `{@attach}`: the video shows the poster frame `at` (null: its first frame). */
export function posterFrame(at: number | null) {
  return (video: HTMLVideoElement) => {
    const go = () => {
      if (at !== null && video.readyState >= 1) video.currentTime = at;
    };
    video.addEventListener('loadedmetadata', go);
    go();
    return () => video.removeEventListener('loadedmetadata', go);
  };
}
```

- [ ] **Step 5: Create `apps/web/src/lib/media-play.svelte.ts`:**

```ts
// The playhead of the picked clip (spec 2026-12-14-media-registry): one state the ribbon's player, the Photos panel's
// large picture, the phone's viewer and the settings strip share. A view that shows a clip registers its video
// (`attachClip`), which keeps it to the clip's span, poster and mute (lib/clip-play.ts) and reports where it is. Play
// on a clip no view shows asks the Photos panel to show it and opens that panel (decision 9); it plays once its picture
// is up. A voice note plays in lib/voice.svelte.ts's one player (`voice.playing`, `voice.position`). The Map's aim line
// follows `photos.playing`, which the clip overlay sets as the picture plays.
import { showPanel } from './workspace.svelte';
import { followSpan, type ClipLook } from './clip-play';

export const media = $state({
  /** The photo or clip the Photos panel is asked to show ('' when none is waiting). */
  show: '',
  /** The clip to play as soon as a view shows it (''). */
  autoplay: '',
  /** The clip whose video last reported, where it is (seconds) and whether it plays. */
  clip: '',
  t: 0,
  playing: false,
});

/** The video showing each clip, by photo id (the newest view to register wins). */
const players = new Map<string, HTMLVideoElement>();

/** Registers a video showing clip `id`; gives the function that lets it go. */
export function attachClip(id: string, video: HTMLVideoElement, look: () => ClipLook): () => void {
  players.set(id, video);
  const stop = followSpan(video, look, (t, playing) => {
    if (players.get(id) !== video) return;
    media.clip = id;
    media.t = t;
    media.playing = playing;
  });
  if (media.autoplay === id) {
    media.autoplay = '';
    void video.play().catch(() => {});
  }
  return () => {
    stop();
    if (players.get(id) !== video) return;
    players.delete(id);
    if (media.clip === id) media.playing = false;
  };
}

/** Asks the Photos panel to show photo or clip `id` large, opening the panel if it is closed. */
export function showClip(id: string): void {
  media.show = id;
  showPanel('photos');
}

/** Plays or pauses clip `id` where it is shown; shown nowhere, the Photos panel shows it and it plays there. */
export function toggleClip(id: string): void {
  const v = players.get(id);
  if (v) {
    if (v.paused) void v.play().catch(() => {});
    else v.pause();
    return;
  }
  media.autoplay = id;
  showClip(id);
}

/** Moves clip `id`'s playhead to `t` seconds (where it is shown). */
export function seekClip(id: string, t: number): void {
  const v = players.get(id);
  if (!v) return;
  v.currentTime = t;
  media.clip = id;
  media.t = t;
}
```

- [ ] **Step 6: Seek a voice note.** In `apps/web/src/lib/voice.svelte.ts` replace

```ts
let player: HTMLAudioElement | null = null;
```

with

```ts
let player: HTMLAudioElement | null = null;
/** Where to start the note being loaded (a scrub on a note that was not playing), or null. */
let pendingSeek: number | null = null;

/** Moves note `id`'s playhead to `t` seconds, starting it when it is not the one playing. */
export function seekNote(id: string, t: number): void {
  if (voice.playing !== id) {
    pendingSeek = t;
    playNote(id);
    return;
  }
  if (player) player.currentTime = t;
  voice.position = t;
}
```

and in `playNote` replace

```ts
  player.ontimeupdate = () => (voice.position = player?.currentTime ?? 0);
```

with

```ts
  player.ontimeupdate = () => (voice.position = player?.currentTime ?? 0);
  player.onloadedmetadata = () => {
    if (pendingSeek !== null && player) player.currentTime = pendingSeek;
    pendingSeek = null;
  };
```

- [ ] **Step 7: Create `apps/web/src/components/MediaPlayer.svelte`:**

```svelte
<script lang="ts">
  // The player of a picked clip or voice note (spec 2026-12-14-media-registry): Play/Pause, a scrubber and the time; for a
  // clip the trim track (the span lit, the poster frame marked) with In and Out handles when `handles` is on, for a voice
  // note its waveform. A clip plays where it is shown (lib/media-play.svelte.ts: the Photos panel on the desktop, the
  // viewer or `picture` here on the phone); a voice note in lib/voice.svelte.ts's player. A handle let go writes the trim
  // as one undo step in the Photos panel's history. `mini` is just the Play button. Fits the ribbon's two short rows.
  import { Pause, Play } from '@lucide/svelte';
  import { changed } from '../lib/cave.svelte';
  import { engine, type PhotoInfo, type VoiceNoteInfo } from '../lib/engine';
  import { attachClip, media, seekClip, toggleClip } from '../lib/media-play.svelte';
  import { clipLook } from '../lib/clip-play';
  import { clipTimeText, dragTrim, type Span } from '../lib/media-span';
  import { photos } from '../lib/photos.svelte';
  import { playNote, seekNote, voice } from '../lib/voice.svelte';
  import type { PhotoSubject, VoiceSubject } from '../lib/property-defs';

  let { subject, handles = false, picture = false, mini = false }: { subject: PhotoSubject | VoiceSubject; handles?: boolean; picture?: boolean; mini?: boolean; part?: string; measure?: boolean } = $props();

  /** The waveform's bars (heights in %), as the voice-note sheet draws them. */
  const BARS = [30, 60, 90, 50, 75, 35, 80, 55, 25, 65, 85, 40, 20, 70, 45, 60, 30, 75, 50, 35];
  const clip = $derived(subject.type === 'photo' ? (subject.data as PhotoInfo) : null);
  const note = $derived(subject.type === 'voice' ? (subject.data as VoiceNoteInfo) : null);
  const len = $derived((clip ? clip.seconds : note?.seconds) ?? 0);
  const span = $derived<Span>(clip?.span ?? [0, len]);
  const playing = $derived(clip ? media.clip === clip.id && media.playing : voice.playing === subject.id);
  const t = $derived(clip ? (media.clip === clip.id ? media.t : (clip.poster_at ?? span[0])) : voice.playing === subject.id ? voice.position : 0);
  let drag = $state<{ which: 'in' | 'out'; span: Span } | null>(null);
  const shown = $derived(drag?.span ?? span);
  const pct = (x: number) => `${len > 0 ? (x / len) * 100 : 0}%`;
  let track = $state<HTMLDivElement>();
  let message = $state('');

  function toggle() {
    if (clip) toggleClip(clip.id);
    else playNote(subject.id);
  }
  const timeAt = (e: PointerEvent) => {
    const r = track!.getBoundingClientRect();
    return ((e.clientX - r.left) / Math.max(1, r.width)) * len;
  };
  function seek(x: number) {
    const at = Math.max(span[0], Math.min(span[1], x));
    if (clip) seekClip(clip.id, at);
    else seekNote(subject.id, at);
  }
  function scrub(e: PointerEvent) {
    e.stopPropagation(); // the phone's viewer swipes between photos: a scrub is not a swipe
    seek(timeAt(e));
  }
  function keys(e: KeyboardEvent) {
    if (e.key === 'ArrowLeft' || e.key === 'ArrowRight') {
      e.preventDefault();
      seek(t + (e.key === 'ArrowLeft' ? -1 : 1));
    }
  }
  function grab(which: 'in' | 'out', e: PointerEvent) {
    e.stopPropagation();
    (e.currentTarget as HTMLElement).setPointerCapture(e.pointerId);
    drag = { which, span };
  }
  function move(e: PointerEvent) {
    if (!drag || !clip) return;
    e.stopPropagation();
    drag = { which: drag.which, span: dragTrim(drag.span, drag.which, timeAt(e), len) };
  }
  function letGo(e: PointerEvent) {
    if (!drag || !clip) return;
    e.stopPropagation();
    const [a, b] = drag.span;
    drag = null;
    const r = engine.photoSetTrim(clip.id, a <= 0 ? null : a, b >= len ? null : b);
    message = r === 'ok' ? '' : r.replace(/^error: /, '');
    changed();
  }
  /** The small picture on the phone's strip: registered like any view of the clip. */
  const attachPicture = (id: string) => (v: HTMLVideoElement) => attachClip(id, v, () => clipLook(photos.list.find((p) => p.id === id)));
</script>

<div class="mp" class:mini>
  {#if picture && clip && photos.urls[clip.id]}
    <!-- svelte-ignore a11y_media_has_caption: the surveyor's own recording -->
    <video class="pic" src={photos.urls[clip.id]} playsinline preload="metadata" {@attach attachPicture(clip.id)}></video>
  {/if}
  <div class="row">
    <button class="play" aria-label={playing ? 'Pause' : 'Play'} title={clip && !picture ? 'Play in the Photos panel' : ''} onclick={toggle}>
      {#if playing}<Pause size={16} />{:else}<Play size={16} />{/if}
    </button>
    {#if !mini}
      <div class="track" bind:this={track} role="slider" tabindex="0" aria-label="Playhead" aria-valuemin={span[0]} aria-valuemax={span[1]} aria-valuenow={t} onpointerdown={scrub} onpointermove={move} onpointerup={letGo} onkeydown={keys}>
        {#if note}
          <span class="wave">{#each BARS as h, i (i)}<i style:height="{h}%" class:on={len > 0 && (i + 0.5) / BARS.length <= t / len}></i>{/each}</span>
        {/if}
        {#if clip}
          <span class="lit" style:left={pct(shown[0])} style:width={pct(shown[1] - shown[0])}></span>
          {#if clip.poster_at !== null}<span class="poster" style:left={pct(clip.poster_at)} title="Poster frame"></span>{/if}
          {#if handles}
            <span class="h" style:left={pct(shown[0])} role="slider" tabindex="-1" aria-label="Trim In" aria-valuenow={shown[0]} onpointerdown={(e) => grab('in', e)}></span>
            <span class="h" style:left={pct(shown[1])} role="slider" tabindex="-1" aria-label="Trim Out" aria-valuenow={shown[1]} onpointerdown={(e) => grab('out', e)}></span>
          {/if}
        {/if}
        <span class="head" style:left={pct(t)}></span>
      </div>
      <span class="time">{clipTimeText(t)} / {clipTimeText(len)}</span>
    {/if}
  </div>
  {#if message}<span class="msg" role="alert">{message}</span>{/if}
</div>

<style>
  .mp { display: flex; flex-direction: column; justify-content: center; gap: 4px; height: 100%; font-size: 12px; }
  .row { display: flex; align-items: center; gap: 8px; }
  .play { width: 30px; height: 30px; flex: none; display: grid; place-items: center; border: 0; border-radius: 50%; background: var(--accent); color: #fff; cursor: pointer; }
  .track { position: relative; width: 220px; height: 26px; border-radius: 6px; background: var(--panel-2); border: 1px solid var(--line); cursor: pointer; touch-action: none; }
  .wave { position: absolute; inset: 3px; display: flex; align-items: center; gap: 2px; }
  .wave i { flex: 1; background: var(--accent); opacity: 0.4; border-radius: 2px; }
  .wave i.on { opacity: 1; }
  .lit { position: absolute; top: 0; bottom: 0; background: var(--accent-bg); border-left: 2px solid #f5c542; border-right: 2px solid #f5c542; box-sizing: border-box; }
  .poster { position: absolute; top: 2px; bottom: 2px; width: 3px; margin-left: -1px; background: #3b82f6; border-radius: 2px; }
  .h { position: absolute; top: -3px; bottom: -3px; width: 12px; margin-left: -6px; background: #f5c542; border-radius: 3px; cursor: ew-resize; }
  .head { position: absolute; top: -2px; bottom: -2px; width: 2px; margin-left: -1px; background: var(--text); pointer-events: none; }
  .time { color: var(--muted); white-space: nowrap; font-variant-numeric: tabular-nums; }
  .pic { width: 100%; max-height: 28vh; object-fit: contain; border-radius: 8px; background: #111; }
  .mini .row { gap: 0; }
  .msg { color: var(--danger); font-size: 11px; }
</style>
```

- [ ] **Step 8: The player in the Clip group, and Set from playhead.** In `apps/web/src/components/RegistryGroup.svelte` add the imports

```ts
  import MediaPlayer from './MediaPlayer.svelte';
  import { media } from '../lib/media-play.svelte';
```

Replace `<div class="reg">` with

```svelte
<div class="reg">
  {#if part === 'Clip' && subjects.length === 1}
    {@const one = subjects[0]}
    {#if one.type === 'photo'}<MediaPlayer subject={one} handles />{/if}
  {/if}
```

and replace the cliptime line written in Task 6

```svelte
              <label class="num"><span>{p.label}</span><input type="text" inputmode="decimal" value={sv.various || sv.value === null ? '' : clipTimeText(sv.value as number)} placeholder={sv.various ? 'VARIOUS' : 'm:ss.s'} aria-label={p.label} onchange={(e) => clipTime(p, e.currentTarget)} onkeydown={(e) => e.key === 'Enter' && e.currentTarget.blur()} /></label>
```

with

```svelte
              <label class="num"><span>{p.label}</span><input type="text" inputmode="decimal" value={sv.various || sv.value === null ? '' : clipTimeText(sv.value as number)} placeholder={sv.various ? 'VARIOUS' : 'm:ss.s'} aria-label={p.label} onchange={(e) => clipTime(p, e.currentTarget)} onkeydown={(e) => e.key === 'Enter' && e.currentTarget.blur()} /></label>
              {#if subjects.length === 1 && media.clip === subjects[0].id}<button class="small" title="Set from the playhead" aria-label={`${p.label} from the playhead`} onclick={() => write(p, media.t)}>⤓</button>{/if}
```

- [ ] **Step 9: The ribbon.** In `apps/web/src/components/Ribbon.svelte`:

In `export interface Group`, replace

```ts
    /** What the custom component is given. */
    props?: Record<string, unknown>;
  }
```

with

```ts
    /** What the custom component is given. */
    props?: Record<string, unknown>;
    /** Never folded when the ribbon is too narrow (a picked clip's or voice note's player). */
    keep?: boolean;
  }
```

Add the import `  import MediaPlayer from './MediaPlayer.svelte';` after `  import PickActions from './PickActions.svelte';`.

Replace `  const BY_REGISTRY = new Set(['station', 'leg', 'splay']);` with `  const BY_REGISTRY = new Set(['station', 'leg', 'splay', 'photo', 'voice']);` and the comment above `const lineIds` (the lines starting `// Picked things (stations, legs, splays, drawn lines, and several photos`) with:

```ts
  // Picked things (stations, legs, splays, drawn lines, photos, clips and voice notes, in any mix) share one tab drawn
  // from the property registry: What, a voice note's Playback, one group per registry group they share (a clip's Clip
  // group holds its player), Actions, and Command when lines are among them (specs 2026-12-13-ribbon-registry and
  // 2026-12-14-media-registry). One measurement, scan (or only scans), halo, viewframe or section grid keeps its own tab.
```

After `  const facts = $derived(factsOf(pickSubjects, kindName));` add:

```ts
  /** One picked voice note: its Playback group. */
  const oneVoice = $derived(pickSubjects.length === 1 && pickSubjects[0].type === 'voice' ? pickSubjects[0] : null);
```

In `pickGroups`, replace

```ts
          ...byGroup(sharedProps(pickSubjects)).map((g) => ({ name: g.group, items: [], custom: RegistryGroup, props: { part: g.group, subjects: pickSubjects } })),
```

with

```ts
          ...(oneVoice ? [{ name: 'Playback', key: 'pick:play', items: [], custom: MediaPlayer, props: { subject: oneVoice }, keep: true }] : []),
          ...byGroup(sharedProps(pickSubjects)).map((g) => ({ name: g.group, items: [], custom: RegistryGroup, props: { part: g.group, subjects: pickSubjects }, keep: g.group === 'Clip' })),
```

In `collapsed`, replace `    const foldable = (i: number) => !out.has(i) && w(i) > FOLDED;` with

```ts
    const foldable = (i: number) => !out.has(i) && !shownGroups[i].keep && w(i) > FOLDED;
```

- [ ] **Step 10: What a picked photo or note is.** In `apps/web/src/components/PickWhat.svelte`:

Replace `  import type { ShotDetail, StationDetail } from '../lib/engine';` with

```ts
  import type { PhotoInfo, ShotDetail, StationDetail, VoiceNoteInfo } from '../lib/engine';
  import { photoMeta } from '../lib/photo-files';
  import { noteMeta, noteTitle } from '../lib/voice-files';
```

Replace

```ts
  const counts = $derived.by(() => {
    const n = { station: 0, shot: 0, drawn: 0, other: 0 };
    for (const s of subjects) n[s.type === 'station' || s.type === 'shot' || s.type === 'drawn' ? s.type : 'other'] += 1;
    return n;
  });
  const plural = (n: number, w: string) => `${n} ${w}${n === 1 ? '' : 's'}`;
  const what = $derived([counts.station && plural(counts.station, 'station'), counts.shot && plural(counts.shot, 'shot'), counts.drawn && `${counts.drawn} drawn`, counts.other && `${counts.other} other`].filter(Boolean).join(' · '));
```

with

```ts
  const counts = $derived.by(() => {
    const n = { station: 0, shot: 0, drawn: 0, photo: 0, clip: 0, voice: 0, other: 0 };
    for (const s of subjects) {
      if (s.type === 'photo') n[(s.data as PhotoInfo).seconds !== null ? 'clip' : 'photo'] += 1;
      else n[s.type === 'station' || s.type === 'shot' || s.type === 'drawn' || s.type === 'voice' ? s.type : 'other'] += 1;
    }
    return n;
  });
  const plural = (n: number, w: string) => `${n} ${w}${n === 1 ? '' : 's'}`;
  const what = $derived(
    [counts.station && plural(counts.station, 'station'), counts.shot && plural(counts.shot, 'shot'), counts.drawn && `${counts.drawn} drawn`, counts.photo && plural(counts.photo, 'photo'), counts.clip && plural(counts.clip, 'clip'), counts.voice && plural(counts.voice, 'voice note'), counts.other && `${counts.other} other`].filter(Boolean).join(' · '),
  );
```

Replace

```svelte
  {:else}
    <div class="row">{what}</div>
```

with

```svelte
  {:else if one?.type === 'photo'}
    {@const d = one.data as PhotoInfo}
    <div class="row"><strong class="label">{d.seconds !== null ? 'Clip' : 'Photo'} at {d.station_label || 'no station yet'}</strong></div>
    <div class="row muted">{photoMeta(d)}</div>
  {:else if one?.type === 'voice'}
    {@const d = one.data as VoiceNoteInfo}
    <div class="row"><strong class="label">{noteTitle(d)}</strong>{#if d.station_label}<span class="muted">at {d.station_label}</span>{/if}</div>
    <div class="row muted">{noteMeta(d)}</div>
  {:else}
    <div class="row">{what}</div>
```

- [ ] **Step 11: View in Actions.** In `apps/web/src/components/PickActions.svelte`:

Replace `  import { Check, Merge, ArrowUpDown, Scissors } from '@lucide/svelte';` with `  import { Check, Merge, ArrowUpDown, Scissors, Image as ImageIcon } from '@lucide/svelte';`, add `  import { showClip } from '../lib/media-play.svelte';` after the `showPanel` import, and after `  const station = $derived(subjects.find((s) => s.type === 'station')?.id ?? '');` add:

```ts
  const photoId = $derived(subjects.find((s) => s.type === 'photo')?.id ?? '');
```

In the markup, replace

```svelte
  {#if !facts.drawn.length}<button class="tool" onclick={done}><Check size={22} strokeWidth={1.6} /><span>Done</span></button>{/if}
```

with

```svelte
  {#if acts.has('view')}
    <button class="tool" title="Show it large in the Photos panel (opens the panel)" onclick={() => showClip(photoId)}><ImageIcon size={22} strokeWidth={1.6} /><span>View</span></button>
  {/if}
  {#if !facts.drawn.length}<button class="tool" onclick={done}><Check size={22} strokeWidth={1.6} /><span>Done</span></button>{/if}
```

- [ ] **Step 12: Photos and voice notes leave the inspectors.** In `apps/web/src/lib/inspectors.ts` delete the two imports `import PhotoTab from '../components/PhotoTab.svelte';` and `import VoiceNoteTab from '../components/VoiceNoteTab.svelte';`, delete the two entries (with their comments) `photo: { … PhotoTab }` and `voice: { … VoiceNoteTab }`, replace

```ts
export type InspectorKind = Exclude<PickKind, '' | 'station' | 'leg' | 'splay'>;
```

with

```ts
export type InspectorKind = Exclude<PickKind, '' | 'station' | 'leg' | 'splay' | 'photo' | 'voice'>;
```

and in the header comment replace the words `Stations, legs and splays have none:` with `Stations, legs, splays, photos and voice notes have none:`. Then delete the files:

```bash
git rm apps/web/src/components/PhotoTab.svelte apps/web/src/components/VoiceNoteTab.svelte
```

In `apps/web/src/components/PhoneObjectSettings.svelte` replace

```ts
  const REGISTRY_NAMES: Record<string, string> = { station: 'Station', leg: 'Survey leg', splay: 'Splay' };
```

with

```ts
  const REGISTRY_NAMES: Record<string, string> = { station: 'Station', leg: 'Survey leg', splay: 'Splay', photo: 'Photo', voice: 'Voice note' };
```

- [ ] **Step 13: The Photos panel shows what Play asks for, and its clip drives the playhead.** In `apps/web/src/panels/PhotosPanel.svelte`:

Replace `  import type { Snippet } from 'svelte';` with `  import { untrack, type Snippet } from 'svelte';` and add after the `photo-files` import:

```ts
  import { attachClip, media } from '../lib/media-play.svelte';
  import { clipLook } from '../lib/clip-play';
```

After

```ts
  $effect(() => {
    void current?.id;
    return () => (photos.playing = null); // the sweep ends when another photo (or none) is shown
  });
```

add

```ts
  // the ribbon's Play or View asked for a photo or clip: show its station large with it first (a photo with no station
  // opens in the full view)
  $effect(() => {
    const id = media.show;
    const p = id ? photos.list.find((x) => x.id === id) : undefined;
    if (!p) return;
    untrack(() => {
      if (p.station && !compact && !phone.on) {
        at = p.station;
        sel = p.id;
      } else view = { ids: [p.id], start: p.id };
      media.show = '';
    });
  });
  // the large clip keeps to its span, poster and mute, and is the playhead the ribbon's player shows
  $effect(() => {
    const v = bigVideo;
    const c = current;
    if (!v || !c || !clipOf(c)) return;
    return attachClip(c.id, v, () => clipLook(photos.list.find((x) => x.id === c.id)));
  });
```

- [ ] **Step 14: Checks.**

```bash
cd apps/web && npm run test:ribbongroups && npx svelte-check && npm test
```

Expected: `ribbon groups: ok`; 0 errors; all pass.

- [ ] **Step 15: By hand in the dev build** (`npm run dev`, Pitfall Cave; add a clip with `window.__cave` dev tools or the Photos panel's Add photos… with any short `.mp4`): pick the clip on the Map; the tab is `Clip`; close the Photos panel; press Play in the Clip group: the panel opens and the clip plays from In, loops at Out; drag the In handle: one undo step in Photos (`Ctrl/Cmd+Z` in the Photos panel brings it back); narrow the window to 900 px: Clip stays unfolded, the ribbon keeps its height. Pick a voice note in Notes: the Playback group plays it and a click on the waveform moves the playhead.

- [ ] **Step 16: Commit**

```bash
git add apps/web/src/lib/clip-play.ts apps/web/src/lib/media-play.svelte.ts apps/web/src/components/MediaPlayer.svelte apps/web/src/lib/voice.svelte.ts apps/web/src/lib/ribbon-groups.ts apps/web/src/lib/pick-facts.ts apps/web/tests/ribbon-groups.check.ts apps/web/src/components/Ribbon.svelte apps/web/src/components/RegistryGroup.svelte apps/web/src/components/PickWhat.svelte apps/web/src/components/PickActions.svelte apps/web/src/lib/inspectors.ts apps/web/src/components/PhoneObjectSettings.svelte apps/web/src/panels/PhotosPanel.svelte
git commit -m "feat(web): a picked clip or voice note plays from the ribbon; photos and notes drawn from the registry

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>"
```

---

### Task 8: Everywhere a clip plays or points honours its span, poster, mute and heading correction

**Goal:** The Photos panel's thumbnails show the poster frame, every player keeps to the span and mute, the direction overlay, the Map's aim line and sweep, the sheet's range line and a shared copy with direction drawn in all use the corrected, span-limited track, saved measurements outside the span are hidden, and the meta lines show the corrected tilt.

**Files:**
- Modify: `apps/web/src/panels/PhotosPanel.svelte` (thumbnails, overlay, range line, measurement list)
- Modify: `apps/web/src/components/PhotoView.svelte` (each kept player registered; overlay; share; facing line)
- Modify: `apps/web/src/components/PhotoSheet.svelte` (its video; its range or facing line)
- Modify: `apps/web/src/lib/photo-directions.svelte.ts` (aim and sweep)
- Modify: `apps/web/src/lib/photo-files.ts` (`photoMeta`), `apps/web/tests/photos.check.ts` (one case)

**Acceptance Criteria:**
- [ ] `npm run test:photos` passes with the new case: the meta line shows the corrected tilt when the photo has one.
- [ ] In the dev build: a clip trimmed to 0:02–0:10 with poster 0:08 shows the 0:08 frame on its thumbnail and in the strip, plays only 0:02–0:10 in the Photos panel, the full view and the sheet, and is silent when muted (the downloaded/shared clip still has its sound).
- [ ] Turning the clip's heading by +12° moves the compass strip over the picture, the Map's dashed aim line while it plays, and the sweep at rest by 12°; a pitch photo still shows no heading.
- [ ] A saved measurement at 0:15 is not listed while the span ends at 0:10, and is listed again when Out goes back to the end.
- [ ] `npx svelte-check` 0 errors; `npm test` passes.

**Verify:** `cd apps/web && npm run test:photos && npx svelte-check && npm test` → pass, 0 errors.

**Steps:**

- [ ] **Step 1: Failing meta-line case.** In `apps/web/tests/photos.check.ts`, after the line `ok(photoMeta({ ...P, by_name: 'Ana Ruiz' }, 'en-US').endsWith(' · by Ana Ruiz'), 'the meta line ends with who took it');` add:

```ts
ok(photoMeta({ ...P, shown_tilt: 9 }, 'en-US') === 'facing 216° · tilt +9° · Dec 13', 'the meta line shows the corrected tilt (spec 2026-12-14-media-registry)');
```

Run: `cd apps/web && npm run test:photos` → `FAIL the meta line shows the corrected tilt`.

- [ ] **Step 2: photoMeta.** In `apps/web/src/lib/photo-files.ts` replace

```ts
export function photoMeta(p: { id: string; trip: string | null; by_name?: string; shown_heading: number | null; tilt: number | null; taken_at: string }, locale?: string): string {
  return [facingShort(p.shown_heading, p.tilt), photoDate(p.taken_at, locale, false), photoBy(p)].filter(Boolean).join(' · ');
```

with

```ts
export function photoMeta(p: { id: string; trip: string | null; by_name?: string; shown_heading: number | null; tilt: number | null; shown_tilt?: number | null; taken_at: string }, locale?: string): string {
  return [facingShort(p.shown_heading, p.shown_tilt === undefined ? p.tilt : p.shown_tilt), photoDate(p.taken_at, locale, false), photoBy(p)].filter(Boolean).join(' · ');
```

Run: `npm run test:photos` → passes.

- [ ] **Step 3: The Photos panel.** In `apps/web/src/panels/PhotosPanel.svelte`:

Replace `  import { clipLook } from '../lib/clip-play';` (added in Task 7) with

```ts
  import { clipLook, posterFrame } from '../lib/clip-play';
  import { inSpan, shownTrack } from '../lib/media-span';
```

Replace both occurrences (the tile and the strip) of

```svelte
<video src={photos.urls[p.id]} muted playsinline preload="metadata"></video>
```

with

```svelte
<video src={photos.urls[p.id]} muted playsinline preload="metadata" {@attach posterFrame(p.poster_at)}></video>
```

In the large clip, replace `track={photos.tracks[current.id]!}` with `track={shownTrack(photos.tracks[current.id]!, current)}`.

Replace

```svelte
        {#if clipOf(current) && photos.tracks[current.id]}<p class="meta">{rangeText(photos.tracks[current.id]!, current.declination)}</p>{/if}
```

with

```svelte
        {#if clipOf(current) && photos.tracks[current.id]}<p class="meta">{rangeText(shownTrack(photos.tracks[current.id]!, current), current.declination)}</p>{/if}
```

Replace

```svelte
            {@const measures = (void cave.version, engine.measureList(current.id))}
```

with

```svelte
            <!-- a measurement outside the trim span stays in the cave, unseen, until the span is widened again -->
            {@const measures = (void cave.version, engine.measureList(current.id).filter((m) => inSpan(m.at, current.span)))}
```

- [ ] **Step 4: The full view.** In `apps/web/src/components/PhotoView.svelte` add imports after `import { giveBackWarm, takeWarm } from '../lib/clip-warm';`:

```ts
  import { attachClip } from '../lib/media-play.svelte';
  import { clipLook } from '../lib/clip-play';
  import { shownTrack } from '../lib/media-span';
```

In `mount`, replace

```ts
    box.appendChild(v);
    players[id] = v;
    return () => {
      v.removeEventListener('loadedmetadata', sized);
```

with

```ts
    box.appendChild(v);
    players[id] = v;
    // span, poster and mute, and the shared playhead (the ribbon's or strip's player shows where it is)
    const unfollow = attachClip(id, v, () => clipLook(photos.list.find((x) => x.id === id)));
    return () => {
      unfollow();
      v.removeEventListener('loadedmetadata', sized);
```

Replace `{#if photos.tracks[id]}<ClipOverlay video={players[id] ?? null} track={photos.tracks[id]!} declination={p.declination} />{/if}` with

```svelte
{#if photos.tracks[id]}<ClipOverlay video={players[id] ?? null} track={shownTrack(photos.tracks[id]!, p)} declination={p.declination} />{/if}
```

In `share`, replace `burnDirection(clip, photos.tracks[p.id]!, p.declination,` with `burnDirection(clip, shownTrack(photos.tracks[p.id]!, p), p.declination,`.

Replace `{p.station_label || 'No station'} · {facingShort(p.shown_heading, p.tilt)}<br />` with `{p.station_label || 'No station'} · {facingShort(p.shown_heading, p.shown_tilt)}<br />`.

- [ ] **Step 5: The clip sheet.** In `apps/web/src/components/PhotoSheet.svelte` add imports after `import { rangeText } from '../lib/clip-track';`:

```ts
  import { clipLook, followSpan } from '../lib/clip-play';
  import { correctedMagnetic, shownTrack } from '../lib/media-span';
```

After the `$props()` line add:

```ts
  /** The sheet's clip keeps to its span, poster and mute. */
  const follow = (pid: string) => (v: HTMLVideoElement) => followSpan(v, () => clipLook(photos.list.find((x) => x.id === pid)));
```

Replace `      <video src={photos.urls[p.id]} controls playsinline preload="metadata"></video>` with

```svelte
      <video src={photos.urls[p.id]} controls playsinline preload="metadata" {@attach follow(p.id)}></video>
```

Replace

```svelte
    <p class="meta">{clip && photos.tracks[p.id] ? rangeText(photos.tracks[p.id]!, p.declination) : facingLine(p.heading, p.declination, p.tilt, clip)}</p>
```

with

```svelte
    <p class="meta">{clip && photos.tracks[p.id] ? rangeText(shownTrack(photos.tracks[p.id]!, p), p.declination) : facingLine(correctedMagnetic(p), p.declination, p.shown_tilt, clip)}</p>
```

- [ ] **Step 6: The Map's aim line and sweep.** In `apps/web/src/lib/photo-directions.svelte.ts` add `import { shownTrack } from './media-span';` after the `clip-track` import, and replace

```ts
    const aims: [number | null, number | null][] = [playing ? [play!.heading, play!.tilt] : [p.shown_heading, p.tilt]];
    const track = p.seconds !== null ? photos.tracks[p.id] : null;
```

with

```ts
    const aims: [number | null, number | null][] = [playing ? [play!.heading, play!.tilt] : [p.shown_heading, p.shown_tilt]];
    // the sweep: the samples inside the trim span, turned by the heading and tilt correction
    const raw = p.seconds !== null ? photos.tracks[p.id] : null;
    const track = raw ? shownTrack(raw, p) : null;
```

(While a clip plays, `photos.playing` comes from `ClipOverlay`, which now draws from the turned track, so the aim line turns with it.)

- [ ] **Step 7: Checks.**

```bash
cd apps/web && npm run test:photos && npm run test:media && npx svelte-check && npm test
```

Expected: all pass; 0 errors.

- [ ] **Step 8: By hand** (dev build, Pitfall Cave and Plumbline Pit; a clip with depth if one is in the test caves, else any short clip): trim 0:02–0:10, poster 0:08, Mute on; check each criterion above in the Photos panel, the full view (double-click) and the clip sheet; on Plumbline Pit, a photo down a pitch still says "no heading" everywhere and the Turn all by on it changes nothing.

- [ ] **Step 9: Commit**

```bash
git add apps/web/src/panels/PhotosPanel.svelte apps/web/src/components/PhotoView.svelte apps/web/src/components/PhotoSheet.svelte apps/web/src/lib/photo-directions.svelte.ts apps/web/src/lib/photo-files.ts apps/web/tests/photos.check.ts
git commit -m "feat(web): clips play their trim span and poster, muted when asked; the direction turns with its correction

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>"
```

---

### Task 9: The phone: Trim in the clip viewer, players on the settings strip

**Goal:** On the phone the full clip viewer has a plain scrubber and a Trim button that shows the In/Out handles until Done (decision 8), and the settings strip shows a compact player with the picture for one picked clip, the player for one voice note, View for a still, and one play button per item when several are picked.

**Files:**
- Modify: `apps/web/src/components/PhotoView.svelte` (native controls off, the MediaPlayer bar, Trim)
- Modify: `apps/web/src/components/PhoneObjectSettings.svelte` (media section, viewer)

**Acceptance Criteria:**
- [ ] In the viewer (phone width 375 px, dev build): the clip has no native controls, a scrubber under it moves the playhead without changing photo; the trim handles are not there until Trim is pressed; dragging them and Done leaves one undo step in Photos.
- [ ] Picking one clip on the Sketch canvas: the strip shows the small picture, Play, the trim track and the time, then the settings; one voice note: Play and the waveform; one still: View, which opens the viewer; three picked (two clips, one note): one row each with its own play button and name, then the shared settings with Shift all by.
- [ ] `npx svelte-check` 0 errors.

**Verify:** `cd apps/web && npx svelte-check && npm test` → 0 errors, all pass; then the by-hand list in Step 4.

**Steps:**

- [ ] **Step 1: The viewer's bar and Trim.** In `apps/web/src/components/PhotoView.svelte`:

Add the import `  import MediaPlayer from './MediaPlayer.svelte';` after `import ClipDepth from './ClipDepth.svelte';`.

In `mount`, replace `    v.controls = true;` with `    v.controls = false; // the bar under the picture is the scrubber (and the trim track after Trim)`.

After `  let message = $state('');` add:

```ts
  /** The trim handles are shown (Trim pressed) until Done, so a scrub never moves them by accident. */
  let trimming = $state(false);
  $effect(() => {
    void p?.id;
    trimming = false;
  });
```

Replace

```svelte
    <div class="text">
```

with

```svelte
    {#if shownClip}
      <div class="clipbar">
        <MediaPlayer subject={{ type: 'photo', id: p.id, data: p }} handles={trimming} />
        {#if trimming}<button class="trimdone" onclick={() => (trimming = false)}>Done</button>{/if}
      </div>
    {/if}
    <div class="text">
```

Replace

```svelte
      {#if clipNow}<button onclick={askShare}>Share</button>{/if}
```

with

```svelte
      {#if clipNow}<button onclick={askShare}>Share</button>{/if}
      {#if shownClip && !trimming}<button onclick={() => (trimming = true)}>Trim</button>{/if}
```

Add to the `<style>`:

```css
  .clipbar { display: flex; align-items: center; gap: 10px; padding: 8px 12px 0; }
  .clipbar :global(.track) { flex: 1; width: auto; }
  .clipbar :global(.mp) { flex: 1; }
  .clipbar :global(.time) { color: #aaa; }
  .trimdone { min-height: 40px; padding: 0 14px; border: 0; border-radius: 20px; background: #f5c542; color: #111; font: inherit; font-weight: 600; }
```

- [ ] **Step 2: The strip's players.** In `apps/web/src/components/PhoneObjectSettings.svelte`:

Replace `  import { ArrowUpDown, Scissors } from '@lucide/svelte';` with `  import { ArrowUpDown, Play, Scissors } from '@lucide/svelte';` and add after `import PickWhat from './PickWhat.svelte';`:

```ts
  import MediaPlayer from './MediaPlayer.svelte';
  import PhotoView from './PhotoView.svelte';
  import { noteTitle } from '../lib/voice-files';
  import type { PhotoSubject, VoiceSubject } from '../lib/property-defs';
```

After the `subjects` derived add:

```ts
  /** The picked photos, clips and voice notes: one gets its player (a clip with its picture) or View; several get a row each. */
  const mediaSubs = $derived(subjects.filter((s): s is PhotoSubject | VoiceSubject => s.type === 'photo' || s.type === 'voice'));
  const isClipS = (s: PhotoSubject | VoiceSubject): boolean => s.type === 'photo' && s.data.seconds !== null;
  const mediaName = (s: PhotoSubject | VoiceSubject): string => (s.type === 'voice' ? noteTitle(s.data) : `${s.data.seconds !== null ? 'Clip' : 'Photo'} at ${s.data.station_label || 'no station yet'}`);
  /** The full viewer opened from the strip (View, or a clip's play button when several are picked). */
  let viewer = $state<{ ids: string[]; start: string } | null>(null);
  const photoIds = (): string[] => mediaSubs.filter((m) => m.type === 'photo').map((m) => m.id);
```

Replace

```svelte
    <div class="body" class:pick={mode === 'pick'}>
```

with

```svelte
    <div class="body" class:pick={mode === 'pick'}>
      {#if (registryPick || mode === 'multi') && mediaSubs.length === 1}
        {@const m = mediaSubs[0]}
        <section class="media">
          {#if m.type === 'voice' || isClipS(m)}<MediaPlayer subject={m} picture={m.type === 'photo'} />{/if}
          {#if m.type === 'photo'}<button class="tool" onclick={() => (viewer = { ids: [m.id], start: m.id })}>View</button>{/if}
        </section>
      {:else if (registryPick || mode === 'multi') && mediaSubs.length > 1}
        <section class="media">
          {#each mediaSubs as m (m.id)}
            <div class="mrow">
              {#if m.type === 'voice'}<MediaPlayer subject={m} mini />
              {:else}<button class="tool one" aria-label={`Play ${mediaName(m)}`} onclick={() => (viewer = { ids: photoIds(), start: m.id })}><Play size={16} /></button>{/if}
              <span class="mname">{mediaName(m)}</span>
            </div>
          {/each}
        </section>
      {/if}
```

After the closing `{/if}` of the `{#if mode && !phone.objectSettings && saved.length}` block, add:

```svelte
{#if viewer}
  <!-- above the strip (z-index 31): the viewer is opened from it -->
  <div class="viewer"><PhotoView ids={viewer.ids} start={viewer.start} onclose={() => (viewer = null)} /></div>
{/if}
```

Add to the `<style>`:

```css
  .media { display: flex; flex-direction: column; gap: 6px; }
  .media :global(.mp) { height: auto; }
  .media :global(.track) { flex: 1; width: auto; }
  .mrow { display: flex; align-items: center; gap: var(--p-gap); min-height: var(--p-row); }
  .mrow .one { min-width: var(--p-hit); }
  .mname { flex: 1; min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .viewer { position: relative; z-index: 41; }
```

- [ ] **Step 3: Checks.** `cd apps/web && npx svelte-check && npm test` → 0 errors; all pass.

- [ ] **Step 4: By hand at phone width** (dev build, browser pane `resize_window` preset `mobile`, Pitfall Cave; then the iPhone app if one is at hand — device-only check): each acceptance criterion above; in the viewer, a sideways drag on the scrubber does not flip to the next photo; Trim → drag Out to 0:05 → Done → Undo in Notes > Photos brings the old Out back.

- [ ] **Step 5: Commit**

```bash
git add apps/web/src/components/PhotoView.svelte apps/web/src/components/PhoneObjectSettings.svelte
git commit -m "feat(web): phone clip viewer scrubs and trims after Trim; the settings strip plays picked media

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>"
```

---

### Task 10: Transcript language and Transcribe again, through the native speech recognizers

**Goal:** A voice note's Language is a registry setting listing the device's on-device speech languages (default the device's own; a language this device lacks is named "not on this device" and keeps its text); changing it never re-transcribes; Transcribe again (ribbon Actions, the note sheet) makes the transcript anew in that language as one undo step. The Mac, iPhone/iPad and Android recognizers take the language and list what they can do on the device.

**Files:**
- Modify: `apps/web/src/lib/voice-props.ts` (`languageName`, `languageChoices`, `voiceLanguageProp`)
- Modify: `apps/web/src/lib/property-defs.ts` (the Language prop)
- Modify: `apps/web/src/lib/voice.svelte.ts` (`languages`, language through `transcribeSamples`/`transcribeNote`, `transcribeAgain`)
- Modify: `apps/web/src/lib/desktop.ts` (`speechLanguagesNative`; `speechTranscribeNative` takes a language)
- Modify: `apps/web/src/lib/ribbon-groups.ts`, `apps/web/tests/ribbon-groups.check.ts`, `apps/web/src/components/PickActions.svelte` (Transcribe again)
- Modify: `apps/web/src/components/VoiceNoteSheet.svelte` (Language, Transcribe again)
- Modify: `apps/web/tests/media.check.ts` (language choices)
- Modify: `apps/desktop/src-tauri/src/speech.rs`, `apps/desktop/src-tauri/src/lib.rs`
- Modify: `apps/desktop/src-tauri/plugins/tauri-plugin-speech-local/src/lib.rs`
- Modify: `apps/desktop/src-tauri/plugins/tauri-plugin-speech-local/ios/Sources/SpeechLocalPlugin.swift` (verified on a device only)
- Modify: `apps/desktop/src-tauri/plugins/tauri-plugin-speech-local/android/src/main/java/SpeechLocalPlugin.kt` (verified on a device only)

**Acceptance Criteria:**
- [ ] `npm run test:media` and `npm run test:ribbongroups` pass with the new cases (choices: the device's own first, then the device's languages, then used ones it lacks marked "not on this device"; one voice note: Transcribe again, Done).
- [ ] `cd apps/desktop/src-tauri && cargo test && cargo clippy --all-targets -- -D warnings` pass, including `a_language_is_a_tag_or_nothing` and the plugin's `off_the_phones_nothing_is_offered` (now also: no languages).
- [ ] Mac app (device check, by hand): Language lists the Mac's on-device languages; set a note to French and press Transcribe again on a French recording: French text arrives, Undo in Notes brings the old text back.
- [ ] iPhone/iPad and Android 13+ (device checks, by hand, only possible on a device): the same; on Android the list is the installed on-device languages.
- [ ] `npx svelte-check` 0 errors; `npm test` passes.

**Verify:** `cd apps/web && npm run test:media && npm run test:ribbongroups && npx svelte-check && cd ../desktop/src-tauri && cargo test && cargo test -p tauri-plugin-speech-local && cargo clippy --all-targets -- -D warnings` → all pass, 0 errors; then the device checks in Step 11.

**Steps:**

- [ ] **Step 1: Failing web tests.** In `apps/web/tests/media.check.ts`, insert before `if (bad) process.exit(1);`:

```ts
// ---- transcript language (lib/voice-props.ts) ----
import { languageChoices, voiceLanguageProp } from '../src/lib/voice-props.ts';
const choices = languageChoices('en-US', ['en-US', 'fr-FR'], ['de-DE', 'fr-FR', ''], 'en');
ok(choices.map(([v]) => v).join() === ',en-US,fr-FR,de-DE', `the device's own, its languages, then used ones it lacks (got ${choices.map(([v]) => v).join()})`);
ok(choices[3][1].endsWith('(not on this device)') && !choices[2][1].includes('not on'), 'a language this device lacks says so');
const langCalls: string[] = [];
const langP = voiceLanguageProp<Subject<{ language: string }>>({ setNoteLanguage: (id, l) => (langCalls.push(`${id}=${l}`), 'ok') }, (s) => s.data, () => false, () => choices);
ok(!langP.applies({ type: 'voice', id: 'v', data: { language: '' } }) && langP.applies({ type: 'voice', id: 'v', data: { language: 'fr-FR' } }), 'shown where the device transcribes, or the note has a language');
langP.write({ type: 'voice', id: 'v', data: { language: '' } }, 'fr-FR');
ok(langCalls.join() === 'v=fr-FR', 'a change only sets the language (the text is not touched)');
```

In `apps/web/tests/ribbon-groups.check.ts` replace

```ts
ok(ids({ ...none, clips: 2 }) === 'done' && ids({ ...none, voices: 1 }) === 'done', 'several, or a voice note: Done');
```

with

```ts
ok(ids({ ...none, clips: 2 }) === 'done' && ids({ ...none, voices: 1 }) === 'transcribe,done', 'several: Done; one voice note: Transcribe again, Done');
```

Run: `cd apps/web && npm run test:media; npm run test:ribbongroups` → both FAIL.

- [ ] **Step 2: voice-props.ts.** Append to `apps/web/src/lib/voice-props.ts`:

```ts
/** The engine call the Language write goes through. */
export interface LanguageIO {
  setNoteLanguage(id: string, lang: string): string;
}

/** A language tag in words (`fr-FR` → `French (France)`), or the tag itself where this device cannot name it. */
export function languageName(tag: string, locale?: string): string {
  try {
    return new Intl.DisplayNames(locale ? [locale] : undefined, { type: 'language' }).of(tag) ?? tag;
  } catch {
    return tag;
  }
}

/** The Language choices: the device's own first (''), then the languages this device transcribes in on the device, then
 *  any the cave's notes use that it cannot (named "not on this device": such a note keeps its text). */
export function languageChoices(device: string, here: string[], used: string[], locale?: string): [string, string][] {
  const out: [string, string][] = [['', `This device's (${languageName(device, locale)})`]];
  for (const l of here) out.push([l, languageName(l, locale)]);
  for (const l of [...new Set(used)].sort()) if (l && !here.includes(l)) out.push([l, `${languageName(l, locale)} (not on this device)`]);
  return out;
}

/** A voice note's transcript Language. A change does not touch the text: Transcribe again makes it anew. Shown where this
 *  device makes transcripts or the note already has a language. */
export function voiceLanguageProp<S extends Subject>(io: LanguageIO, data: (s: S) => { language: string }, transcribes: () => boolean, choices: () => [string, string][]): Prop<S> {
  return {
    id: 'voice.language',
    label: 'Language',
    group: 'Voice note',
    control: 'select',
    options: choices,
    applies: (s) => s.type === 'voice' && (transcribes() || data(s).language !== ''),
    read: (s) => data(s).language,
    write: (s, v) => io.setNoteLanguage(s.id, String(v ?? '')),
  };
}
```

Run: `npm run test:media` → `media ok`.

- [ ] **Step 3: ribbon-groups.ts.** Replace `| 'view' | 'done';` in `ActionId` with `| 'view' | 'transcribe' | 'done';`, and in `actionsFor` replace

```ts
  if (one && f.photos + f.clips === 1) out.push('view');
```

with

```ts
  if (one && f.photos + f.clips === 1) out.push('view');
  if (one && f.voices === 1) out.push('transcribe');
```

Run: `npm run test:ribbongroups` → `ribbon groups: ok`.

- [ ] **Step 4: desktop.ts.** In `apps/web/src/lib/desktop.ts` replace

```ts
/** The text of a note's sound (16-bit mono samples at `rate` Hz), made on the device; null when nothing was recognised. */
export const speechTranscribeNative = (pcm: Uint8Array, rate: number): Promise<string | null> => send('speech_transcribe', pcm, { 'x-rate': String(rate) });
```

with

```ts
/** The text of a note's sound (16-bit mono samples at `rate` Hz) in `lang` (BCP-47; '' for the device's own), made on
 *  the device; null when nothing was recognised. */
export const speechTranscribeNative = (pcm: Uint8Array, rate: number, lang = ''): Promise<string | null> => send('speech_transcribe', pcm, { 'x-rate': String(rate), 'x-lang': lang });

/** The languages this device turns speech into text in on the device itself (BCP-47, sorted); none in a browser. */
export const speechLanguagesNative = async (): Promise<string[]> => (isDesktop() ? await call<string[]>('speech_languages').catch(() => []) : []);
```

- [ ] **Step 5: voice.svelte.ts.** In `apps/web/src/lib/voice.svelte.ts`:

Replace the `./desktop` import with

```ts
import { isDesktop, readAudioNative, speechAvailableNative, speechLanguagesNative, speechProgressNative, speechTranscribeNative, writeAudioNative } from './desktop';
```

In the `voice` state, replace

```ts
  /** This device can make a transcript on the device itself (the phone apps where the OS can). */
  speech: false,
```

with

```ts
  /** This device can make a transcript on the device itself (the phone apps where the OS can). */
  speech: false,
  /** The languages it can make one in (BCP-47), for a note's Language. */
  languages: [] as string[],
```

In `startVoice` replace

```ts
    voice.speech = on;
```

with

```ts
    voice.speech = on;
    if (on) void speechLanguagesNative().then((l) => (voice.languages = l));
```

Replace

```ts
export function transcribeSamples(pcm: Int16Array, onPartial: (text: string) => void): Promise<string | null> {
```

with

```ts
export function transcribeSamples(pcm: Int16Array, onPartial: (text: string) => void, lang = ''): Promise<string | null> {
```

and inside it replace `      return await speechTranscribeNative(new Uint8Array(pcm.buffer, pcm.byteOffset, pcm.byteLength), SPEECH_RATE);` with

```ts
      return await speechTranscribeNative(new Uint8Array(pcm.buffer, pcm.byteOffset, pcm.byteLength), SPEECH_RATE, lang);
```

Replace

```ts
export async function transcribeNote(id: string, pcm: Int16Array, scope: Scope): Promise<void> {
```

with

```ts
export async function transcribeNote(id: string, pcm: Int16Array, scope: Scope, lang = ''): Promise<void> {
```

and inside it replace

```ts
  const text = await transcribeSamples(pcm, (t) => {
    if (voice.transcribing === id) voice.partial = t;
  });
```

with

```ts
  const text = await transcribeSamples(
    pcm,
    (t) => {
      if (voice.transcribing === id) voice.partial = t;
    },
    lang,
  );
```

After `transcribeNote` add:

```ts
/** Transcribe again: note `id`'s text made anew on the device in its Language (one undo step in `scope`; a hand-edited
 *  text is only replaced when a person asks for this). Gives what to tell them, or '' when it was done. */
export async function transcribeAgain(id: string, scope: Scope = 'notes'): Promise<string> {
  const n = voice.list.find((x) => x.id === id);
  const url = voice.urls[id];
  if (!voice.speech) return 'This device cannot make transcripts.';
  if (!n || !url) return 'The recording is not on this device.';
  if (n.language && !voice.languages.includes(n.language)) return 'This device cannot make text in that language.';
  const pcm = await samplesOf(await (await fetch(url)).blob()); // an object URL of this browser: nothing leaves the device
  if (!pcm.length) return 'This device cannot read that recording.';
  await transcribeNote(id, pcm, scope, n.language);
  return '';
}
```

- [ ] **Step 6: Registry, Actions and sheet.** In `apps/web/src/lib/property-defs.ts` replace `import { voiceStationProp, voiceTextProp } from './voice-props';` with `import { languageChoices, voiceLanguageProp, voiceStationProp, voiceTextProp } from './voice-props';` and after the `voiceTextProp(...)` entry in `PROPERTIES` add:

```ts
  voiceLanguageProp(
    engine,
    (s) => ({ language: voiceOf(s).language }),
    () => voice.speech,
    () => languageChoices(typeof navigator === 'undefined' ? 'en' : navigator.language, voice.languages, voice.list.map((n) => n.language)),
  ),
```

In `apps/web/src/components/PickActions.svelte` replace the lucide import with `  import { Check, Merge, ArrowUpDown, Scissors, RefreshCw, Image as ImageIcon } from '@lucide/svelte';`, add `  import { transcribeAgain, voice } from '../lib/voice.svelte';`, add after `photoId`:

```ts
  const voiceId = $derived(subjects.find((s) => s.type === 'voice')?.id ?? '');
```

and before `  {#if !facts.drawn.length}<button class="tool" onclick={done}>` add:

```svelte
  {#if acts.has('transcribe') && voice.speech}
    <button class="tool" disabled={voice.transcribing === voiceId} title="Make the text again in the note's language, on this device (one undo step in Notes)" onclick={async () => (message = await transcribeAgain(voiceId))}><RefreshCw size={22} strokeWidth={1.6} /><span>{voice.transcribing === voiceId ? 'Transcribing…' : 'Transcribe again'}</span></button>
  {/if}
```

In `apps/web/src/components/VoiceNoteSheet.svelte` replace `  import { playNote, stopPlaying, voice } from '../lib/voice.svelte';` with

```ts
  import { playNote, stopPlaying, transcribeAgain, voice } from '../lib/voice.svelte';
  import { languageChoices } from '../lib/voice-props';
```

and replace

```svelte
          <textarea bind:value={text} rows="3" placeholder="What was said" onblur={saveText}></textarea>
        {/if}
      </label>
    {/if}
```

with

```svelte
          <textarea bind:value={text} rows="3" placeholder="What was said" onblur={saveText}></textarea>
        {/if}
      </label>
      <label class="f">
        <span>Language</span>
        <select value={n.language} onchange={(e) => { said(engine.setNoteLanguage(n.id, e.currentTarget.value, scope)); changed(); }}>
          {#each languageChoices(navigator.language, voice.languages, [n.language]) as [v, label] (v)}<option value={v}>{label}</option>{/each}
        </select>
      </label>
      {#if voice.speech}<button class="again" disabled={making} onclick={async () => (message = await transcribeAgain(n.id, scope))}>Transcribe again</button>{/if}
    {/if}
```

and add to its `<style>`: `  .again { align-self: flex-start; min-height: 40px; padding: 0 12px; border: 1px solid var(--line); border-radius: 10px; background: var(--panel-2); color: var(--text); font: inherit; cursor: pointer; }`.

Run: `cd apps/web && npx svelte-check && npm test` → 0 errors, all pass.

- [ ] **Step 7: The app's speech commands take a language (Mac in Rust).** In `apps/desktop/src-tauri/src/speech.rs`:

After `pub fn check_pcm` add:

```rust
/// Checks a language asked for: a BCP-47 tag (`fr-FR`; `_` as Apple writes some) or empty for the device's own.
pub fn check_lang(lang: &str) -> Result<(), String> {
    if lang.len() <= 35
        && lang
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
    {
        Ok(())
    } else {
        Err(format!("{lang:?} is not a language"))
    }
}
```

Replace `fn transcribe_here(` through its end with:

```rust
/// The text of the sound in `file` (a WAV, or with `raw` the bare samples) at `rate` Hz in `lang` ('' for the device's
/// own), made on the device.
fn transcribe_here(
    app: &AppHandle,
    file: &str,
    rate: u32,
    raw: bool,
    lang: &str,
) -> Result<Option<String>, String> {
    #[cfg(target_os = "macos")]
    {
        let _ = (app, rate, raw);
        mac::transcribe(file, lang)
    }
    #[cfg(not(target_os = "macos"))]
    {
        app.state::<SpeechLocal<tauri::Wry>>()
            .transcribe(file, rate, raw, lang)
    }
}

/// The languages this device makes transcripts in on the device itself (BCP-47, sorted).
fn languages_here(app: &AppHandle) -> Vec<String> {
    #[cfg(target_os = "macos")]
    {
        let _ = app;
        mac::languages()
    }
    #[cfg(not(target_os = "macos"))]
    {
        app.state::<SpeechLocal<tauri::Wry>>().languages()
    }
}

/// The languages this device makes transcripts in on the device itself (BCP-47, sorted); empty where it cannot.
#[tauri::command]
pub async fn speech_languages(app: AppHandle) -> Vec<String> {
    tauri::async_runtime::spawn_blocking(move || languages_here(&app))
        .await
        .unwrap_or_default()
}
```

In `speech_transcribe`, replace

```rust
    check_pcm(&pcm, rate)?;
```

with

```rust
    let lang = request
        .headers()
        .get("x-lang")
        .and_then(|v| v.to_str().ok())
        .unwrap_or("")
        .to_string();
    check_lang(&lang)?;
    check_pcm(&pcm, rate)?;
```

and `        let text = transcribe_here(&app, &file.to_string_lossy(), rate, raw);` with `        let text = transcribe_here(&app, &file.to_string_lossy(), rate, raw, &lang);`. Update the doc comment of `speech_transcribe` to: `/// The text of a note's sound (16-bit little-endian mono samples in the body; `x-rate`, Hz, and `x-lang`, a BCP-47 tag or empty for the device's own language, in headers), made on the device; `None` when nothing was recognised.`

In `mod mac`: replace `    use objc2_foundation::{NSError, NSOperationQueue, NSString, NSURL};` with `    use objc2_foundation::{NSError, NSLocale, NSOperationQueue, NSString, NSURL};`, replace `fn recognizer()` with:

```rust
    /// The recognizer for `lang` (BCP-47; '' for the person's own language), only when it can work on the Mac itself.
    fn recognizer(lang: &str) -> Option<Retained<SFSpeechRecognizer>> {
        // SAFETY: Speech framework calls on objects this thread made and owns.
        unsafe {
            let r = if lang.is_empty() {
                SFSpeechRecognizer::init(SFSpeechRecognizer::alloc())?
            } else {
                let locale = NSLocale::localeWithLocaleIdentifier(&NSString::from_str(lang));
                SFSpeechRecognizer::initWithLocale(SFSpeechRecognizer::alloc(), &locale)?
            };
            (r.supportsOnDeviceRecognition() && r.isAvailable()).then_some(r)
        }
    }

    /// The languages the Mac recognises on the Mac itself (BCP-47, sorted).
    pub fn languages() -> Vec<String> {
        // SAFETY: a class method with no arguments.
        let all = unsafe { SFSpeechRecognizer::supportedLocales() };
        let mut out: Vec<String> = all
            .allObjects()
            .iter()
            .map(|l| l.localeIdentifier().to_string().replace('_', "-"))
            .filter(|id| recognizer(id).is_some())
            .collect();
        out.sort();
        out.dedup();
        out
    }
```

In `available()` replace `recognizer().is_some()` with `recognizer("").is_some()`; replace `    pub fn transcribe(path: &str) -> Result<Option<String>, String> {` with `    pub fn transcribe(path: &str, lang: &str) -> Result<Option<String>, String> {` and in it `        let Some(r) = recognizer() else {` with `        let Some(r) = recognizer(lang) else {`.

Append to `mod tests` in `speech.rs`:

```rust
    #[test]
    fn a_language_is_a_tag_or_nothing() {
        assert!(check_lang("").is_ok());
        assert!(check_lang("fr-FR").is_ok() && check_lang("zh-Hant-TW").is_ok() && check_lang("en_US").is_ok());
        assert!(check_lang("fr FR").is_err(), "no spaces");
        assert!(check_lang("../x").is_err(), "nothing that could be a path");
        assert!(check_lang(&"a".repeat(36)).is_err(), "not too long");
    }
```

In `apps/desktop/src-tauri/src/lib.rs` replace

```rust
            speech::speech_transcribe
        ])
```

with

```rust
            speech::speech_transcribe,
            speech::speech_languages
        ])
```

- [ ] **Step 8: The phone plugin's Rust side.** In `apps/desktop/src-tauri/plugins/tauri-plugin-speech-local/src/lib.rs`:

After `struct Text { … }` add:

```rust
#[derive(Deserialize)]
struct Languages {
    #[serde(default)]
    languages: Vec<String>,
}
```

Replace the `transcribe` method with:

```rust
    /// The text of the sound in the file at `path` (a 16-bit mono WAV, or with `raw` the bare samples), at `rate` Hz, in
    /// `lang` (BCP-47; empty for the device's own); `None` when nothing was recognised. Blocks until the recognizer is
    /// done: never call it on the main thread.
    pub fn transcribe(&self, path: &str, rate: u32, raw: bool, lang: &str) -> Result<Option<String>, String> {
        self.call::<Text>(
            "transcribe",
            json!({ "path": path, "rate": rate, "raw": raw, "lang": lang }),
        )
        .map(|t| t.text.filter(|s| !s.trim().is_empty()))
    }

    /// The languages this device recognises on the device itself (BCP-47, sorted); empty where it cannot. Blocks.
    pub fn languages(&self) -> Vec<String> {
        self.call::<Languages>("languages", json!({}))
            .map(|l| l.languages)
            .unwrap_or_default()
    }
```

and in its test replace

```rust
        assert_eq!(
            s.transcribe("/tmp/x.wav", 16_000, false).unwrap_err(),
            NOT_HERE
        );
```

with

```rust
        assert_eq!(
            s.transcribe("/tmp/x.wav", 16_000, false, "fr-FR").unwrap_err(),
            NOT_HERE
        );
        assert!(s.languages().is_empty());
```

- [ ] **Step 9: iPhone and iPad (Swift; verified only on a device).** In `apps/desktop/src-tauri/plugins/tauri-plugin-speech-local/ios/Sources/SpeechLocalPlugin.swift`:

Replace

```swift
struct TranscribeArgs: Decodable {
  let path: String
  let rate: Double
  let raw: Bool
}
```

with

```swift
struct TranscribeArgs: Decodable {
  let path: String
  let rate: Double
  let raw: Bool
  /// BCP-47 (`fr-FR`); empty or missing for the device's own language.
  let lang: String?
}
```

Replace the `recognizer()` function with:

```swift
  /// The recogniser for `lang` (empty: the device's language), only when it can work on the device itself.
  private func recognizer(_ lang: String = "") -> SFSpeechRecognizer? {
    let made = lang.isEmpty ? (SFSpeechRecognizer(locale: Locale.current) ?? SFSpeechRecognizer()) : SFSpeechRecognizer(locale: Locale(identifier: lang))
    guard let r = made, r.supportsOnDeviceRecognition, r.isAvailable else { return nil }
    return r
  }

  @objc public func languages(_ invoke: Invoke) {
    let ids = SFSpeechRecognizer.supportedLocales()
      .filter { SFSpeechRecognizer(locale: $0)?.supportsOnDeviceRecognition == true }
      .map { $0.identifier.replacingOccurrences(of: "_", with: "-") }
    invoke.resolve(["languages": Array(Set(ids)).sorted()])
  }
```

In `transcribe`, replace `        guard status == .authorized, !a.raw, let r = self.recognizer() else {` with `        guard status == .authorized, !a.raw, let r = self.recognizer(a.lang ?? "") else {`.

- [ ] **Step 10: Android 13+ (Kotlin; verified only on a device).** In `apps/desktop/src-tauri/plugins/tauri-plugin-speech-local/android/src/main/java/SpeechLocalPlugin.kt`:

Add the imports `import android.speech.RecognitionSupport`, `import android.speech.RecognitionSupportCallback` and `import org.json.JSONArray` after `import android.speech.RecognizerIntent`.

Replace

```kotlin
  var raw: Boolean = true
}
```

with

```kotlin
  var raw: Boolean = true
  /** BCP-47 (`fr-FR`); null or empty for the device's own language. */
  var lang: String? = null
}
```

After the `progress` command add:

```kotlin
  @Command
  fun languages(invoke: Invoke) {
    if (Build.VERSION.SDK_INT < 33 || !SpeechRecognizer.isOnDeviceRecognitionAvailable(activity)) {
      invoke.resolve(langs(emptyList()))
      return
    }
    activity.runOnUiThread { listLanguages(invoke) }
  }

  private fun langs(list: List<String>): JSObject {
    val o = JSObject()
    o.put("languages", JSONArray(list.distinct().sorted()))
    return o
  }

  @RequiresApi(33)
  private fun listLanguages(invoke: Invoke) {
    val r = SpeechRecognizer.createOnDeviceSpeechRecognizer(activity)
    val intent = Intent(RecognizerIntent.ACTION_RECOGNIZE_SPEECH).apply {
      putExtra(RecognizerIntent.EXTRA_LANGUAGE_MODEL, RecognizerIntent.LANGUAGE_MODEL_FREE_FORM)
    }
    r.checkRecognitionSupport(intent, activity.mainExecutor, object : RecognitionSupportCallback {
      override fun onSupportResult(support: RecognitionSupport) {
        r.destroy()
        invoke.resolve(langs(support.installedOnDeviceLanguages))
      }
      override fun onError(error: Int) {
        r.destroy()
        invoke.resolve(langs(emptyList()))
      }
    })
  }
```

In `start`, inside the `Intent(...).apply { … }` block, after `putExtra(RecognizerIntent.EXTRA_SEGMENTED_SESSION, RecognizerIntent.EXTRA_AUDIO_SOURCE)` add:

```kotlin
      a.lang?.takeIf { it.isNotEmpty() }?.let { putExtra(RecognizerIntent.EXTRA_LANGUAGE, it) }
```

- [ ] **Step 11: Checks.**

```bash
cd apps/web && npm run test:media && npm run test:ribbongroups && npx svelte-check && npm test
cd ../desktop/src-tauri && cargo test && cargo test -p tauri-plugin-speech-local && cargo clippy --all-targets -- -D warnings
cd .. && npm run build:debug
```

Expected: all pass; clippy clean; the debug `.app` is built (`VITE_PASS_PUBLIC_KEY=x VITE_NO_UPDATE=1`; the last updater-signing step may fail without `TAURI_SIGNING_PRIVATE_KEY`, the `.app` is built by then).

Device-only checks (cannot run on the build machine; note in the report which were done):
- Mac (`target/debug/bundle/macos/CaveCAD.app`): Language lists the Mac's on-device languages; a French note transcribed again in French; Undo in Notes restores the old text; a note set to a language the Mac lacks shows "(not on this device)" and Transcribe again says so.
- iPhone/iPad (`npm run tauri ios dev` or the Xcode build, then the device): the same.
- Android 13+ (`npm run tauri android dev` on a phone): the same; the list is the installed on-device languages; Android 12 or older shows no Language row and no Transcribe again.

- [ ] **Step 12: Commit**

```bash
git add apps/web/src/lib/voice-props.ts apps/web/src/lib/property-defs.ts apps/web/src/lib/voice.svelte.ts apps/web/src/lib/desktop.ts apps/web/src/lib/ribbon-groups.ts apps/web/tests/ribbon-groups.check.ts apps/web/src/components/PickActions.svelte apps/web/src/components/VoiceNoteSheet.svelte apps/web/tests/media.check.ts apps/desktop/src-tauri/src/speech.rs apps/desktop/src-tauri/src/lib.rs apps/desktop/src-tauri/plugins/tauri-plugin-speech-local/src/lib.rs apps/desktop/src-tauri/plugins/tauri-plugin-speech-local/ios/Sources/SpeechLocalPlugin.swift apps/desktop/src-tauri/plugins/tauri-plugin-speech-local/android/src/main/java/SpeechLocalPlugin.kt
git commit -m "feat: a voice note's transcript language and Transcribe again, on the Mac, iPhone and Android recognizers

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>"
```

---

### Task 11: Docs, full checks, and the walk-through

**Goal:** CLAUDE.md and the handbook say what is now true; every check passes; every case in the spec's "By hand" list is seen working on Pitfall Cave and Plumbline Pit at desktop and phone width.

**Files:**
- Modify: `CLAUDE.md` (the property-registry paragraph; the cave-file paragraph)
- Modify: `apps/web/src/handbook/pages/photos.md`, `apps/web/src/handbook/pages/notes.md`
- Modify: `docs/CODE-INDEX.md` (only if the index script changes it)

**Acceptance Criteria:**
- [ ] CLAUDE.md says photos and voice notes are drawn from the registry on the desktop and the phone (no longer in `lib/inspectors.ts`), names `media-props.ts`, `MediaPlayer.svelte` and `keep: true`, and says a clip's trim, poster, mute and corrections are `Photo` fields (the file is never cut).
- [ ] The handbook's Photos and Notes pages describe trimming, the poster frame, Mute, correcting Heading and Tilt (Type one…), Shift all by, Turn all by, Language and Transcribe again; `npm run test:handbook` passes.
- [ ] All checks in Step 3 pass; each walk-through item in Step 4 was seen working (or the failing case is written in the report).

**Verify:** `export PATH=/opt/homebrew/opt/rustup/bin:$PATH && cargo test && cargo clippy --all-targets -- -D warnings && python3 tools/make_code_index.py --check && (cd apps/web && npx svelte-check && npm test)` → all pass, 0 errors.

**Steps:**

- [ ] **Step 1: CLAUDE.md.** In the "Every setting of every object is in the property registry" section replace

```markdown
The phone's `PhoneObjectSettings` draws a picked station, leg or splay the same way (`PickWhat` in its header, `CommonProps` below); only things with a tab of their own (`lib/inspectors.ts`: scans, photos, voice notes, measurements, halos, viewframes, section grids) keep one.
```

with

```markdown
The phone's `PhoneObjectSettings` draws a picked station, leg, splay, photo, clip or voice note the same way (`PickWhat` in its header, `CommonProps` below); only things with a tab of their own (`lib/inspectors.ts`: scans, measurements, halos, viewframes, section grids) keep one. Media (spec `docs/superpowers/specs/2026-12-14-media-registry-design.md`): Trip, Time, Heading, Tilt, In, Out, Poster, Mute, Length and Depth are in `lib/media-props.ts` (engine-free, `tests/media.check.ts`); a setting that several picked things should change by an amount rather than to one value has `shift` and `several` ("Shift all by", "Turn all by"); a value that must be asked for first has `gate` ("Type one…"); a note about the pick has `hint`. A picked clip's or voice note's player is `components/MediaPlayer.svelte` on one playhead (`lib/media-play.svelte.ts`); a ribbon group with `keep: true` (the Clip and Playback groups) never folds.
```

In the cave-file paragraph, replace

```markdown
a saved measurement is a `ClipMeasure` that stores only the picks.
```

with

```markdown
a saved measurement is a `ClipMeasure` that stores only the picks. A clip's trim span, poster frame and mute, and a person's heading and tilt correction (a turn; a typed value for a photo with no reading is kept as given, never as a turn), are fields on its `Photo` (`crates/cave-photo/src/settings.rs`): the file is never cut, and playback, depth points, walls from clips and measuring keep to the span (`cave-wasm/src/depth.rs` `span_of`).
```

- [ ] **Step 2: Handbook.** In `apps/web/src/handbook/pages/photos.md` replace step 6 of "How to use it" (the line starting `6. A picked photo's **Station**`) with:

```markdown
6. A picked photo or clip has its settings on the ribbon (and on the phone's settings strip): **Station**, **Note** (the caption), **Trip**, **Time**, **Heading** and **Tilt**, and **By**. Pick several to change them together: **Time** then reads **Shift all by** (type `+1 h 05 min`, and each moves by that, keeping their spacing) and **Heading** reads **Turn all by**. A time is typed in the zone the photo was taken in. When a time no longer falls on its trip's date, a note says so and offers **Move to** the trip that fits.
7. A heading you type corrects the compass reading; the reading itself is kept. On a clip the whole direction turns with it, over the picture and on the Map. A photo with no reading (one down a pitch) says **no bearing**: press **Type one…** to give it one.
8. A picked clip shows its player in the **Clip** group: **Play** shows it in this panel (and opens the panel). Drag the yellow handles, or type **In** and **Out**, to trim it: only that part plays, and only its depth points show. The file is never cut, so widening the trim brings everything back. **Poster** is the frame its thumbnail shows (the middle of the trim when not set; ⤓ sets it from where the clip is), and **Mute** plays it silent (shared and synced copies keep their sound). On the phone, open the clip and press **Trim** to show the handles, then **Done**.
```

In the same page's "What can go wrong" add:

```markdown
- **A measurement is gone from the list**: it lies outside the clip's trim. It is kept; widen the trim and it comes back.
```

In `apps/web/src/handbook/pages/notes.md` replace step 6 (the line starting `6. Tap a note to open it:`) with:

```markdown
6. Tap a note to open it: change its title, station or text, or **Remove** it. **Undo** in the panel brings it back. A picked note's settings are also on the ribbon (and the phone's settings strip): **Station**, **Text**, its **Note** (the title), **Trip**, **Time**, **By** and **Language**, with a **Playback** group to play it. Pick several to change them together (**Time** then reads **Shift all by**).
7. **Language** is the language its text is made in (your device's own unless you choose another the device knows). Changing it does not change the text; **Transcribe again** makes the text anew in that language, on the device, as one step **Undo** can take back.
```

and in "What can go wrong" add:

```markdown
- **"… (not on this device)"** in Language: the note was set to a language this device cannot make text in. Its text is kept; Transcribe again on a device that has the language.
```

Run: `cd apps/web && npm run test:handbook` → passes.

- [ ] **Step 3: All checks.**

```bash
export PATH=/opt/homebrew/opt/rustup/bin:$PATH
cargo fmt -p cave-doc -p cave-photo -p cave-voice -p cave-depth -p cave-wasm --check
cargo clippy --all-targets -- -D warnings
cargo test
cargo build --target wasm32-unknown-unknown -p cave-id -p cave-store -p cave-log -p cave-geom -p cave-doc -p cave-survey -p cave-notebook -p cave-scans -p cave-pattern -p cave-snap -p cave-geo -p cave-oplog -p cave-shield -p cave-photo -p cave-depth -p cave-voice -p cave-team -p cave-fold -p cave-cloudwalls
python3 tools/make_code_index.py --check || python3 tools/make_code_index.py
(cd apps/web && npx svelte-check && npm test)
(cd apps/desktop/src-tauri && cargo test && cargo clippy --all-targets -- -D warnings)
```

Expected: everything passes; the museum test still passes (no format change); commit the index if the script rewrote it.

- [ ] **Step 4: Walk-through** (dev build `npm run dev`; Pitfall Cave, then Plumbline Pit; desktop width, then the `mobile` preset), ticking each:
  - one clip: trim 0:02–0:10 with the handles, poster 0:08 with ⤓, Mute; thumbnail shows 0:08; plays 0:02–0:10 in the Photos panel, the full view and the sheet; silent; one undo step each in Photos;
  - the clip's depth points in 3D, the Map/Profile/Section dots and Walls from clips come only from 0:02–0:10; a measurement saved at 0:15 is hidden, back when Out is cleared;
  - heading turn on a clip: type a heading 12° more than shown: the compass strip, the Map's aim line while playing and the sweep at rest all move 12°; Tilt likewise;
  - Shift all by +1 h 05 min on three photos: spacing kept; one ends past midnight: "1 of 3 are no longer on their trip's date" with Move to <trip> when one fits;
  - Turn all by +5° on two photos: each turns 5°, differences kept;
  - Plumbline Pit pitch photo: Heading reads "no bearing"; Type one… opens the field; a typed heading is stored as given; Turn all by on it alone changes nothing before that;
  - voice note: Playback plays and scrubs; Language lists the device's languages (in the browser: only "This device's"); Transcribe again where the device can (Mac app);
  - Play on a clip with the Photos panel closed opens it and plays;
  - 900 px wide: the Clip group never folds, others fold at the right, the ribbon's height does not change;
  - phone width: viewer Trim → handles → Done; strip with one clip (picture, player), one note, one still (View), and two clips + one note (a play button per row, Shift all by below);
  - mixed photo + voice note: Trip, Time (Shift all by), Note shared; Heading and Mute not shown.

- [ ] **Step 5: Commit**

```bash
git add CLAUDE.md apps/web/src/handbook/pages/photos.md apps/web/src/handbook/pages/notes.md docs/CODE-INDEX.md
git commit -m "docs: photos, clips and voice notes on the property registry

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>"
```

---

## Self-review against the spec

**Coverage.**
- What changes: player in the ribbon (Task 7) and on the strip (Task 9); View for a photo (Task 7 Actions, Task 9 strip); several picked: no shared player, each plays on its own (Task 7 ribbon has no player for several; Task 9 one row per item). New settings Trip, Taken/Recorded time (Tasks 2, 3, 6), Heading, Tilt (2, 6), Trim In/Out, Poster, Mute (2, 6, 7), Transcript language (3, 10); read-only Length and Depth (6). Existing Note, Station, By, Text kept (By moved to its own group, Task 6).
- Decision 1 (trim, file never cut, playback/overlay/depth/measuring use the span, hidden data comes back): Tasks 2, 4 (Rust doors filter cloud, path, walls), 7 (`followSpan`), 8 (overlay, sweep, measurement list).
- Decision 2 (poster; unset middle; pulled by trim): Task 2 `set_trim`/`poster_of`, Task 5 `posterIn`, Task 8 thumbnails.
- Decision 3 (mute playback only): Task 2 field, Task 7 `followSpan` sets `muted`; share and sync use the file as stored (Task 8 by hand).
- Decision 4 (turn; whole track; value at In; Type one…; given never a turn; Turn all by; no invented bearing): Tasks 2, 5 (`shownHeadingAt`, `shownTrack`), 6 (`photoHeadingProp`, `gate`, `shift`), 8.
- Decision 5 (tilt the same): Tasks 2, 6.
- Decision 6 (typed time in the item's offset else the device's; Shift all by; trip note with Move to): Tasks 5 (`media-time.ts`, captures write the offset), 6 (`mediaTimeProp`, `hint`).
- Decision 7 (device languages, default device language, Transcribe again one undo step, greyed language keeps text): Task 10.
- Decision 8 (phone viewer scrubber; Trim button until Done): Task 9.
- Decision 9 (Play opens the Photos panel): Task 7 `toggleClip`/`showClip` and the PhotosPanel effect.
- Decision 10 (Info and By own groups; Clip never folds): Task 6 groups, Task 7 `keep`.
- Tests: Rust per-setter and convergence (Tasks 1–3), door smoke tests (Task 4); Node: relative edits, span math, heading display, time zones (Tasks 5, 6, 10); by hand (Tasks 7–11).

**Placeholders.** None: every code step has its code; the only steps without code are the by-hand and device checks, which list what to look at.

**Names and types checked across tasks.** Rust: `set_trip`, `set_taken_at`, `turn_heading`, `set_heading_turn`, `set_heading_given`, `turn_tilt`, `set_tilt_turn`, `set_tilt_given`, `set_trim`, `set_poster`, `set_mute`, `span_of`, `poster_of`, `heading_of`, `tilt_of`, `is_time`, `wrap_turn`, `MIN_SPAN` (Task 2) are the names the doors call (Task 4); `cave_voice::{set_trip, set_recorded_at, set_language, is_language}` (Task 3) likewise; `DepthFile::cloud_between` (Task 4) is used by `clip_cloud` and `station_cloud`. Web: engine wrappers `photoSetTrip … photoSetMute`, `noteSetTrip`, `noteSetRecorded`, `setNoteLanguage` (Task 4) match `MediaIO` (Task 6) and `LanguageIO` (Task 10); `PhotoInfo` fields `heading_turn`, `heading_given`, `tilt_turn`, `tilt_given`, `shown_tilt`, `trim_in`, `trim_out`, `poster`, `span`, `poster_at`, `mute` match `PhotoInfo` in Rust (Task 2) and `mediaOf` (Task 6); `media-span.ts` exports used later: `shownTrack`, `inSpan`, `correctedMagnetic`, `clipTimeText`, `parseClipTime`, `dragTrim`, `nextTime`; `clip-play.ts` `followSpan`, `clipLook`, `posterFrame`; `media-play.svelte.ts` `media`, `attachClip`, `toggleClip`, `showClip`, `seekClip`; `voice.svelte.ts` `seekNote` (Task 7), `transcribeAgain` and `languages` (Task 10). `PickFacts` gains `photos`, `clips`, `voices` (Task 7) and every place that builds one is updated (`pick-facts.ts`, the test's `none`).

**Spec points planned with a judgement call** (see the report): a retake clears the old picture's trim, poster and corrections (the spec does not say); `…Z` times count as carrying no cave offset; "greyed" language is shown in words in the select; clips loop between In and Out (as the mockup drew); on the phone a clip's play button in a several-picked row opens the viewer, where it plays.
