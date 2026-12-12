# Voice Notes Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers-extended-cc:subagent-driven-development (recommended) or superpowers-extended-cc:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** A surveyor taps (or holds) **Note** on the phone and talks; the recording is a voice note in the cave, tied to the station they stand at, with a title, a length and, where the phone can make one on the device itself, an editable transcript. Its audio is a file in the package's new `audio/` folder. People play notes in Notebook > Notes on the phone and in a Notes panel on the desktop (which also adds audio files), and see microphone marks on the Map. The same on-device transcript is offered for a video clip's sound.

**Architecture:** This plan runs after the station photos plan (`docs/superpowers/plans/2026-12-11-station-photos.md`) and follows it exactly. `Kind::VoiceNote` and ten `Note*` fields in `cave-doc`; `audio/` joins `cave-folder`'s subfolders; a new wasm32-safe crate `crates/cave-voice` holds the rules (station match by id or waiting label, the checks of an add, Re-record, title, text, move, remove, the list) and a thin `cave-wasm/src/voice.rs` exposes them. In the web app, `lib/voice-files.ts` holds the browser-free rules (paths, recording types, the clock, what a press does in tap or hold mode, the level meter, 16 kHz samples), `lib/voice.svelte.ts` finds and keeps recordings where the cave keeps files (the local page store under the `audio` store-key kind defined here, the desktop cave folder's `audio/` through new `write_audio`/`read_audio` commands, the server's file route), `lib/recorder.svelte.ts` records with the browser's `MediaRecorder` while surveying carries on, and the UI is a Note button, a red recording bar, a "Voice note at <station>" sheet, a Notes panel and microphone marks. The on-device transcript is a new Tauri plugin, `apps/desktop/src-tauri/plugins/tauri-plugin-speech-local` (Swift: `SFSpeechRecognizer` with `requiresOnDeviceRecognition = true`; Kotlin: `SpeechRecognizer.createOnDeviceSpeechRecognizer`, fed from a file), reached through app commands in `src-tauri/src/speech.rs` and the one door `lib/desktop.ts`; on macOS the same commands call Apple's Speech framework directly from Rust (objc2). Where it is not available (the plain browser, Windows, Linux, older phones, a Mac without on-device recognition) nothing about a transcript is shown.

**Tech Stack:** Rust 2024 (cave-doc, cave-folder, cave-voice, cave-wasm, cave-sqlite tests), wasm-bindgen, Svelte 5 runes, TypeScript checks under `node --experimental-strip-types`, Tauri 2 (desktop and mobile commands, a mobile plugin), Swift (Speech framework, iOS 15+), Kotlin (Android `SpeechRecognizer`, API 33+ for file input), objc2-speech 0.3.2 / objc2-foundation 0.3.2 / block2 0.6.2 (macOS Speech framework from Rust), node:test (server).

**User decisions (already made):**
- Note button beside Photo in the Survey bottom strip and on the Sketch screen.
- Tap to start and tap to stop by default; hold-to-talk is a setting in Settings > Survey that follows the person.
- A red recording bar with the station, a level meter and the time.
- Surveying keeps working while recording.
- Recording stops by itself at 5 minutes.
- A title sheet after every note: play back, title, station, Re-record, Done.
- Notebook > Notes view on the phone.
- A Notes panel on the desktop with Add audio files….
- Microphone marks on the Map, with a Notes toggle in the Map menu's Survey group.
- `audio/` is a new package subfolder (`crates/cave-folder`).
- Transcript ONLY by on-device recognition where the hardware and OS support it (iOS/macOS `SFSpeechRecognizer` with `supportsOnDeviceRecognition` and `requiresOnDeviceRecognition = true`; Android `createOnDeviceSpeechRecognizer`), through a Tauri plugin or command in `apps/desktop/src-tauri`.
- Android 13+ for transcripts is fine (Nathan, 2026-12-11).
- The Mac transcribes too: a desktop-only Rust command (macOS) using Apple's on-device recognizer through objc2 bindings, requiring on-device recognition, for a voice note's or a clip's sound; offered only where on-device recognition is available; Windows: none.
- Where on-device recognition is unsupported (including the plain browser) nothing about a transcript is shown and only the audio is kept; audio is never sent off the device.
- `NoteText` is an editable authored field.
- A video clip's sound gets the same on-device transcript, offered in the clip sheet's caption through the photos plan's `clipTranscriptSlot` hook; nothing is shown where recognition is unavailable.

---

## Deviations from spec

1. **`NoteBy` is not added here.** The trips plan (Part E, `docs/superpowers/plans/2026-12-11-trips-cavers.md`) adds `Kind::Caver` and runs after this plan, so it adds `NoteBy` (a Ref to a caver) as it adds `PhotoBy`. This plan keeps `NoteTrip` (the trip the note was recorded on, which is what "the person using the phone on this trip" hangs on) and renders an empty **`note-by` slot** in the sheet, the Notes panel rows and Notebook > Notes: `noteBy()` in `lib/voice-files.ts` returns `''` until the trips plan fills it. One function, three marked places (`data-slot="note-by"`).
2. **Android needs 13 (API 33), not 12.** `createOnDeviceSpeechRecognizer` exists from API 31, but a recognizer can only be fed recorded sound (rather than open the microphone itself) through `RecognizerIntent.EXTRA_AUDIO_SOURCE`, which is API 33. The web view already holds the microphone while recording, so on Android 12 the transcript is unavailable and nothing about it is shown.
3. **The Mac transcribes from Rust, not through the plugin** (Nathan, 2026-12-11): Tauri's plugin system has a Swift bridge on iOS only, so on macOS `src-tauri/src/speech.rs` calls Apple's Speech framework directly through `objc2-speech 0.3.2` / `objc2-foundation 0.3.2` / `block2 0.6.2` (pinned; checked against the crates: `SFSpeechRecognizer::{authorizationStatus, requestAuthorization, init, supportsOnDeviceRecognition, isAvailable, setQueue, recognitionTaskWithRequest_resultHandler}`, `SFSpeechURLRecognitionRequest::{initWithURL, setRequiresOnDeviceRecognition, setShouldReportPartialResults, setAddsPunctuation}`). The Mac makes text for audio files added in Notes and for clips' sound; the Note button stays on the phone only. The sound reaches the recognizer the same way as on the phones: the page decodes the file to 16 kHz samples, the app writes a WAV in its cache, the recognizer reads it with `requiresOnDeviceRecognition = true`, the WAV is deleted. A recording the Mac's web view cannot decode (WebM from Android on an older macOS) gets no text. Windows and Linux: none (`speech_available` false). The iPad runs the iOS code.
4. **The transcript is made just after the note stops, from the recording's own sound**, not live from the microphone: the web view records with `MediaRecorder` and at the same time keeps the sound as 16 kHz samples, which go to the phone's recognizer the moment the note stops. The sheet shows the text growing as the recognizer works ("as it is made"), read-only until it is done, then editable. Writing the finished text is its own undo step in the panel that recorded the note (Undo takes the text off first, then the note).
5. **A voice note's Note (property registry) is its title**, as a photo's Note is its caption (photos plan Deviation 4): every object has exactly one Note (`note-prop.ts`). Station (`voice.station`) and Text (`voice.text`) are in a new `Voice note` group. The Text setting applies only where this device can transcribe or the note already has text, so a device that cannot transcribe shows nothing about a transcript for a note without one.
6. **Recording types:** whatever the platform's `MediaRecorder` writes: `audio/mp4` (`.m4a`) on iPhone and iPad, `audio/webm;codecs=opus` (`.webm`) on Android. The spec's "or the platform's recording type" covers this. A WebM note may not play on an old iPhone (iOS before 17.4); the row says so ("This device cannot play that recording's type").
7. **Picture identity beside the recording:** `NoteSha`/`NoteSize` are in the spec already; like photos, the browser checks a recording against them (the web file image has no `asset_checks`), and native files still record `asset_checks` (Task 4).
8. **Re-record keeps the note, not the file's name:** a re-recorded note goes to `audio/<note id>-<first 8 hex of its SHA-256>.<ext>`, so Undo brings the old recording back (as photos' Retake, Deviation 14 there). Re-record keeps title, station and trip, and replaces the length, time and text.
9. **The red bar sits under the phone's tab row on every screen** (Survey, Sketch, Notebook), not only above the Survey strip as drawn, so a note started on Survey stays visible and stoppable after moving to Sketch. The after-note sheet is shown by the phone shell for the same reason.
10. **Hold-to-talk follows the person** (Nathan): kept under `cavecad.phone.holdToTalk` like the other phone preferences (`lib/phone-prefs.svelte.ts`) and added to the account's settings list (`lib/account-sync.svelte.ts`), so a member's choice reaches their other phones. A free user's stays on the device (only a member's settings go to an account).
11. **Store-key rule for audio (asked for by the sync plan):** this plan defines the `audio` store-key kind in the photos plan's helpers: `storeKind(key)` returns `'audio'` for `audio/` + a 26-character Crockford id (+ an optional `-<8 hex>` Re-record mark) + a recording extension (`m4a aac mp4 caf wav ogg opus webm 3gp amr mp3 flac`); `scanStoreKey`/`scanPathOfKey` cover it unchanged. The desktop file commands are `files::write_audio` / `files::read_audio` (Tauri commands `write_audio` / `read_audio`; web `writeAudioNative` / `readAudioNative`). The sync plan (`2026-12-11-cave-handoff.md`, Task 2) reuses these and must not add its own `AUDIO_KEY`; its regex there lacks the Re-record mark and `mp3`/`flac`. Carrying notes between devices is the sync plan's job, not this one's.
12. **Server caves reuse the scan-file route** (`/api/caves/:cave/scans?path=audio/<id>.<ext>`), as photos do; the server learns the audio types (Task 7) and the client splits the server's list by path shape (`pages.notes`).
13. **A Handbook page `notes`** is added (`tests/handbook.check.ts` requires one per panel; `tests/capabilities.check.ts` requires the panel and page in `FREE_PANELS` / `FREE_HANDBOOK`).
14. **Clip transcript contract** (spec Part A "Video clips"): this plan fills the photos plan's `clipTranscriptSlot` with a function `(clip: Blob, onPartial: (text: string) => void) => Promise<string | null>` when this device can transcribe, and leaves it `null` otherwise (Task 16).

---

## File structure

| File | Job |
| --- | --- |
| Modify `crates/cave-doc/src/field.rs` | `Kind::VoiceNote` and the ten `Note*` fields with kinds and value types. |
| Modify `crates/cave-doc/tests/field-names.lock` | The ten new permanent field names. |
| Modify `crates/cave-doc/tests/convergence.rs` | Voice-note edits merged in any order give one document. |
| Modify `crates/cave-folder/src/lib.rs` | `AUDIO = "audio"`, in `SUBFOLDERS` and `LOCATION_DATA`. |
| Modify `apps/web/tests/newcave.check.ts` | A new cave folder has `audio/`. |
| Create `crates/cave-voice/Cargo.toml` | The new core crate. |
| Create `crates/cave-voice/src/lib.rs` | Voice-note rules: add (checks), Re-record, move, title, text, remove, station match, `NoteInfo` list; unit tests. |
| Modify `CLAUDE.md` | `-p cave-voice` on the wasm32 build line; one sentence on voice notes in the cave-file section. |
| Modify `crates/cave-sqlite/Cargo.toml` | Dev-dependency on `cave-voice`. |
| Create `crates/cave-sqlite/tests/voice.rs` | Voice notes survive the v2 file; recordings are checked, never stored. |
| Modify `crates/cave-wasm/Cargo.toml` | Dependency on `cave-voice`. |
| Create `crates/cave-wasm/src/voice.rs` | Doors `note_list`, `note_add`, `note_rerecord`, `note_move`, `note_set_title`, `note_set_text`, `note_remove`; tests. |
| Modify `crates/cave-wasm/src/lib.rs` | `mod voice;`. |
| Modify `docs/CODE-INDEX.md` | Regenerated. |
| Modify `apps/web/src/lib/engine.ts` | `Scope` gains `notes`; `VoiceNoteInfo`, `NewVoiceNote`; engine methods. |
| Modify `apps/web/src/lib/readonly.ts` | The new methods classified as reads or writes. |
| Create `apps/web/src/lib/voice-files.ts` | Browser-free voice-note rules: paths, types, size, clock, words, groups, counts, recorder type, press rule, level, 16 kHz samples, hold-to-talk parse. |
| Create `apps/web/tests/voice.check.ts` | Checks for `voice-files.ts` (and later `voice-mark.ts`). |
| Modify `apps/web/package.json` | `test:voice` script and chain. |
| Modify `apps/web/src/lib/local-pages.ts` | **The `audio` store-key kind**: `AUDIO_KEY`, `storeKind` returns `'audio'` (reused by the sync plan). |
| Modify `apps/web/tests/localpages.check.ts` | Audio keys accepted, a scan page of that shape goes under `scans/`. |
| Modify `apps/web/src/lib/cave-pages.svelte.ts` | `pages.notes`; the server list split; `putPage` keeps notes in `pages.notes`. |
| Modify `apps/server/src/scans.ts` | Audio types accepted. |
| Modify `apps/server/tests/scans.test.ts` | Audio path accepted. |
| Modify `apps/desktop/src-tauri/src/files.rs` | **`write_audio`, `read_audio`** (recording extensions) with tests (reused by the sync plan's `write_package`). |
| Modify `apps/desktop/src-tauri/src/lib.rs` | `write_audio`, `read_audio`, `speech_*` commands; the speech plugin; `mod speech;`. |
| Modify `apps/web/src/lib/desktop.ts` | `writeAudioNative`, `readAudioNative`, `speechAvailableNative`, `speechTranscribeNative`, `speechProgressNative`. |
| Modify `apps/web/src/lib/cavefolder.svelte.ts` | `homeAudioPath`. |
| Create `apps/desktop/src-tauri/plugins/tauri-plugin-speech-local/Cargo.toml` | The plugin crate (no JS commands). |
| Create `apps/desktop/src-tauri/plugins/tauri-plugin-speech-local/build.rs` | iOS and Android paths. |
| Create `apps/desktop/src-tauri/plugins/tauri-plugin-speech-local/.gitignore` | Generated folders. |
| Create `apps/desktop/src-tauri/plugins/tauri-plugin-speech-local/src/lib.rs` | `SpeechLocal`: `available`, `transcribe`, `progress`; `NOT_HERE` elsewhere; test. |
| Create `apps/desktop/src-tauri/plugins/tauri-plugin-speech-local/ios/Package.swift` | Swift package. |
| Create `apps/desktop/src-tauri/plugins/tauri-plugin-speech-local/ios/Sources/SpeechLocalPlugin.swift` | On-device recognition of a WAV file. |
| Create `apps/desktop/src-tauri/plugins/tauri-plugin-speech-local/android/build.gradle.kts` | Android library. |
| Create `apps/desktop/src-tauri/plugins/tauri-plugin-speech-local/android/settings.gradle` | Tauri API project. |
| Create `apps/desktop/src-tauri/plugins/tauri-plugin-speech-local/android/consumer-rules.pro` | Keep rule file (empty of rules). |
| Create `apps/desktop/src-tauri/plugins/tauri-plugin-speech-local/android/src/main/AndroidManifest.xml` | Recognition-service query. |
| Create `apps/desktop/src-tauri/plugins/tauri-plugin-speech-local/android/src/main/java/SpeechLocalPlugin.kt` | On-device recognition of a raw PCM file (API 33+). |
| Create `apps/desktop/src-tauri/src/speech.rs` | `speech_available`, `speech_progress`, `speech_transcribe` (sound to a cache file, then deleted); `wav`, `check_pcm`; the macOS recognizer (`mod mac`, objc2); tests. |
| Modify `apps/desktop/src-tauri/Cargo.toml` | The plugin dependency; macOS-only `objc2-foundation`, `objc2-speech`, `block2` (pinned). |
| Modify `apps/desktop/src-tauri/Info.ios.plist` | Microphone and speech-recognition usage strings. |
| Modify `apps/desktop/src-tauri/Info.plist` | The macOS speech-recognition usage string. |
| Modify `apps/desktop/src-tauri/gen/android/app/src/main/AndroidManifest.xml` | `RECORD_AUDIO`, `MODIFY_AUDIO_SETTINGS`. |
| Create `apps/web/src/lib/voice.svelte.ts` | The open cave's notes: list, recordings found and checked, add, Re-record, transcript, playback, the sheet. |
| Modify `apps/web/src/App.svelte` | `startVoice()` at start-up. |
| Create `apps/web/src/lib/recorder.svelte.ts` | The microphone: record, level, time, 5-minute stop, 16 kHz samples, save and sheet. |
| Modify `apps/web/src/lib/phone-prefs.svelte.ts` | `holdToTalk`, `setHoldToTalk`, `reloadPhonePrefs`. |
| Modify `apps/web/src/lib/account-sync.svelte.ts` | Hold-to-talk follows the account. |
| Modify `apps/web/src/components/SettingsSurvey.svelte` | The Hold to talk switch. |
| Modify `apps/web/src/lib/properties.ts` | `SubjectType` gains `voice`; `GROUPS` gains `Voice note`. |
| Modify `apps/web/src/lib/note-prop.ts` | A voice note's Note is its title. |
| Create `apps/web/src/lib/voice-props.ts` | `voice.station` and `voice.text` properties (engine-free). |
| Modify `apps/web/src/lib/property-defs.ts` | `VoiceSubject`, `loadSubjects({voiceNotes})`, the properties. |
| Modify `apps/web/tests/properties.check.ts` | Title, station and text cases. |
| Modify `apps/web/src/lib/cave.svelte.ts` | `PickKind` gains `voice` (multi). |
| Create `apps/web/src/components/VoiceNoteTab.svelte` | Ribbon tab for picked voice notes, from the registry. |
| Modify `apps/web/src/lib/inspectors.ts` | `voice` inspector. |
| Modify `apps/web/src/components/Ribbon.svelte` | Voice notes in the several-picks subjects. |
| Modify `apps/web/src/components/PhoneObjectSettings.svelte` | Voice notes in the phone's settings strip. |
| Create `apps/web/src/components/VoiceNoteSheet.svelte` | "Voice note at <station>": player, Title, Station, Text (where it applies), `note-by` slot, Re-record, Done, Remove. |
| Create `apps/web/src/panels/NotesPanel.svelte` | The Notes panel / Notebook > Notes: rows with play, title and meta, by station; Add audio files…; Undo/Redo; drop to add. |
| Modify `apps/web/src/lib/workspace.svelte.ts` | `notes` in `PANELS`. |
| Modify `apps/web/src/lib/capabilities.ts` | `notes` in `FREE_PANELS` and `FREE_HANDBOOK`. |
| Modify `apps/web/src/lib/phone.svelte.ts` | `NotebookView` gains `notes`; `PANEL_TO_TAB.notes`. |
| Modify `apps/web/src/components/PhoneNotebook.svelte` | Fourth segment: Notes. |
| Create `apps/web/src/handbook/pages/notes.md` | Handbook page. |
| Modify `apps/web/src/handbook/index.json` | Page entry. |
| Create `apps/web/src/handbook/shots/notes.png`; Modify `apps/web/src/handbook/shots.json` | Screenshot (tool-made). |
| Create `apps/web/src/components/NoteButton.svelte` | The phone's Note button: tap or hold. |
| Create `apps/web/src/components/RecordingBar.svelte` | The red bar: station, level meter, time, Stop. |
| Modify `apps/web/src/components/PhoneShell.svelte` | The bar under the tabs; the after-note sheet. |
| Modify `apps/web/src/panels/SurveyPanel.svelte` | Note beside Photo in the bottom strip. |
| Modify `apps/web/src/components/PhoneSketch.svelte` | Note beside the camera in the Sketch bar. |
| Create `apps/web/src/lib/viewport/voice-mark.ts` | Microphone mark: offset, hit test, drawing. |
| Modify `apps/web/src/lib/viewport/cave-view.ts` | Draw marks; `setVoiceMarks`, `voiceMarkAt`. |
| Modify `apps/web/src/components/Viewport3D.svelte` | Marks fed from the store; click on a mark; Map menu > Survey > Notes. |
| Modify `apps/web/src/lib/photos.svelte.ts` (photos plan's `clipTranscriptSlot`) | Filled from `voice.svelte.ts` where this device can transcribe. |

---

### Task 1: Kind::VoiceNote and its fields in cave-doc

**Goal:** The cave knows a new kind of authored object, `VoiceNote`, with ten permanent fields, and voice-note edits merge in any order.

**Files:**
- Modify: `crates/cave-doc/src/field.rs` (enum `Kind` after `Photo` (added by the photos plan); enum `Field` after the photos plan's last `Photo*` field (`PhotoSeconds`, from its clip work); `Field::meta` after the `Photo*` arms)
- Modify: `crates/cave-doc/tests/field-names.lock` (append ten lines)
- Modify: `crates/cave-doc/tests/convergence.rs`
- Modify: `docs/CODE-INDEX.md` (regenerated)
- Test: `crates/cave-doc/tests/convergence.rs`, `crates/cave-doc/tests/field_names.rs`

**Acceptance Criteria:**
- [ ] `Kind::VoiceNote` exists; `Field::NoteStation.kind() == Kind::VoiceNote`; `NoteStation` and `NoteTrip` are `Ref`; `NoteSeconds` and `NoteSize` are `Number`.
- [ ] `field-names.lock` ends with the ten `Note*` lines, and `cargo test -p cave-doc --test field_names` passes.
- [ ] `voice_note_edits_in_any_order_give_the_same_document` passes for 40 seeds.
- [ ] `cargo clippy -p cave-doc --all-targets -- -D warnings` and `cargo fmt -p cave-doc --check` are clean.

**Verify:** `export PATH=/opt/homebrew/opt/rustup/bin:$PATH && cargo test -p cave-doc` → all pass, including `voice_note_edits_in_any_order_give_the_same_document`

**Steps:**

- [ ] **Step 1: Write the failing convergence test.** Append to `crates/cave-doc/tests/convergence.rs`:

```rust
/// Three editors edit voice notes on their own copies: create, remove, title, transcript, move to a station, set the
/// trip, clear the waiting label. (Any id stands in for a trip: the document does not check what a Ref points at.)
fn random_voice_ops(seed: u64) -> Vec<Op> {
    let mut rng = Rng(seed);
    let mut ids = SeqIds::new(13);
    let notes: Vec<Id> = (0..4).map(|_| ids.next_id()).collect();
    let stations: Vec<Id> = (0..3).map(|_| ids.next_id()).collect();
    let mut all = Vec::new();
    for actor in 1..=3 {
        let mut d = Document::new(ActorId(actor));
        for _ in 0..25 {
            let id = notes[rng.below(notes.len())];
            let action = match rng.below(7) {
                0 => Action::Create { id, kind: Kind::VoiceNote },
                1 => Action::Remove { id, kind: Kind::VoiceNote },
                2 => Action::Set { id, field: Field::NoteTitle, value: Value::Text(format!("t{}", rng.below(5))) },
                3 => Action::Set { id, field: Field::NoteText, value: Value::Text(format!("said {}", rng.below(5))) },
                4 => Action::Set {
                    id,
                    field: Field::NoteStation,
                    value: Value::Ref(Some(stations[rng.below(stations.len())])),
                },
                5 => Action::Set {
                    id,
                    field: Field::NoteTrip,
                    value: Value::Ref(Some(stations[rng.below(stations.len())])),
                },
                _ => Action::Set { id, field: Field::NoteStationLabel, value: Value::Text(String::new()) },
            };
            all.extend(d.edit(vec![action]).unwrap().ops);
        }
    }
    all
}

#[test]
fn voice_note_edits_in_any_order_give_the_same_document() {
    for seed in 1..=40u64 {
        let ops = random_voice_ops(seed);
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
    assert_eq!(Field::NoteStation.kind(), Kind::VoiceNote);
    assert_eq!(Field::NoteStation.value_type(), cave_doc::ValueType::Ref);
    assert_eq!(Field::NoteTrip.value_type(), cave_doc::ValueType::Ref);
    assert_eq!(Field::NoteSeconds.value_type(), cave_doc::ValueType::Number);
}
```

- [ ] **Step 2: Run it and see it fail.** `export PATH=/opt/homebrew/opt/rustup/bin:$PATH && cargo test -p cave-doc --test convergence` → compile error: `no variant or associated item named 'VoiceNote' found for enum 'Kind'`.

- [ ] **Step 3: Add the kind.** In `crates/cave-doc/src/field.rs`, enum `Kind`, after the `Photo,` variant add:

```rust
    /// A voice note: a recording in the package's `audio/` folder, tied to a station (by id, or by a typed label while
    /// the station does not exist yet). Like a photo it is an entry that references a file: the sound is never in the
    /// cave file.
    VoiceNote,
```

- [ ] **Step 4: Add the fields.** In enum `Field`, after the photos plan's last `Photo*` variant (`PhotoSeconds,`; `PhotoTrip,` if the clip work is not in) add:

```rust
    /// Where the voice note's recording is in the package: `audio/<note id>.<ext>` (the recording's own type: `m4a` on
    /// an iPhone, `webm` on Android, the file's type when added on the desktop).
    NotePath,
    /// The station the voice note is tied to, by id. Empty while it waits for a station that does not exist yet.
    NoteStation,
    /// The station label typed when the note was recorded before its station existed: matched by this label (case and
    /// spaces ignored, first in survey order) until the note is moved, which clears it.
    NoteStationLabel,
    /// The trip the note was recorded on (the survey session's trip on the phone; on the desktop the trip that reached
    /// its station). Who recorded it hangs on this.
    NoteTrip,
    /// The note's title (optional).
    NoteTitle,
    /// What was said, as text: the transcript the phone made on the device itself, where it can; editable. Empty when none.
    NoteText,
    /// How long the recording is, in seconds; `None` when not known.
    NoteSeconds,
    /// When it was recorded (ISO 8601). Display only: never orders anything.
    NoteRecordedAt,
    /// SHA-256 (lowercase hex) of the recording when it was added: what tells the right file from a changed one.
    NoteSha,
    /// The recording's size in bytes when it was added.
    NoteSize,
```

In `Field::meta`, after the photos plan's `Photo*` arms (the last is its `Number` arm, `PhotoHeading | PhotoTilt | PhotoSize | PhotoSeconds => (K::Photo, V::Number),` or as that plan wrote it) add:

```rust
            NotePath | NoteStationLabel | NoteTitle | NoteText | NoteRecordedAt | NoteSha => {
                (K::VoiceNote, V::Text)
            }
            NoteStation | NoteTrip => (K::VoiceNote, V::Ref),
            NoteSeconds | NoteSize => (K::VoiceNote, V::Number),
```

- [ ] **Step 5: See the lock test ask for the names, then add them.** `export PATH=/opt/homebrew/opt/rustup/bin:$PATH && cargo test -p cave-doc --test field_names` → FAIL: `add these lines to crates/cave-doc/tests/field-names.lock`. Then `FIELD_LOCK_ADD=1 cargo test -p cave-doc --test field_names` and confirm the file now ends with exactly:

```
NotePath VoiceNote Text
NoteStation VoiceNote Ref
NoteStationLabel VoiceNote Text
NoteTrip VoiceNote Ref
NoteTitle VoiceNote Text
NoteText VoiceNote Text
NoteSeconds VoiceNote Number
NoteRecordedAt VoiceNote Text
NoteSha VoiceNote Text
NoteSize VoiceNote Number
```

- [ ] **Step 6: Run everything for the crate.** `export PATH=/opt/homebrew/opt/rustup/bin:$PATH && cargo test -p cave-doc && cargo fmt -p cave-doc --check && cargo clippy -p cave-doc --all-targets -- -D warnings && python3 tools/make_code_index.py` → tests pass, fmt and clippy silent, index rewritten. (`cargo fmt -p cave-doc` first if the check complains about the new lines.)

- [ ] **Step 7: Commit.**

```bash
git add crates/cave-doc/src/field.rs crates/cave-doc/tests/field-names.lock crates/cave-doc/tests/convergence.rs docs/CODE-INDEX.md
git commit -m "cave-doc: Kind::VoiceNote and its fields (voice notes)" -m "Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>"
```

---

### Task 2: The package's audio/ folder

**Goal:** Every cave folder gets an `audio/` subfolder for voice notes, made with the others and counted as location data.

**Files:**
- Modify: `crates/cave-folder/src/lib.rs` (`SUBFOLDERS` line 15, constants after `LIDAR` line 25, `LOCATION_DATA` line 43, test `finds_subfolders_in_any_casing_and_the_old_pdf_folder` near line 276)
- Modify: `apps/web/tests/newcave.check.ts` (`SUBS`, line 66)
- Test: `crates/cave-folder/src/lib.rs` (`mod tests`), `apps/desktop/src-tauri/src/cavefolder.rs` (`makes_the_folder_with_every_subfolder`, unchanged: it reads `SUBFOLDERS`), `apps/web/tests/newcave.check.ts`

**Acceptance Criteria:**
- [ ] `cave_folder::AUDIO == "audio"`, in `SUBFOLDERS` right after `IMAGES`, and in `LOCATION_DATA`.
- [ ] `missing(&["Scans", "PDF", "images", "backup", "lidar"])` is `["survey", "audio", "surface", "documents", "trips"]`.
- [ ] `npm run test:newcave` passes with `audio` among the made subfolders; the desktop app's cavefolder test passes.

**Verify:** `export PATH=/opt/homebrew/opt/rustup/bin:$PATH && cargo test -p cave-folder && (cd apps/web && npm run test:newcave)` → all pass

**Steps:**

- [ ] **Step 1: Failing test.** In `crates/cave-folder/src/lib.rs`, test `finds_subfolders_in_any_casing_and_the_old_pdf_folder`, replace

```rust
            ["survey", "surface", "documents", "trips"],
```
with
```rust
            ["survey", "audio", "surface", "documents", "trips"],
```
and add at the end of that test `assert_eq!(AUDIO, "audio");`. In `apps/web/tests/newcave.check.ts` replace the `SUBS` line with

```ts
const SUBS = ['scans', 'survey', 'images', 'audio', 'lidar', 'surface', 'documents', 'trips', 'exports', 'backup', '.cavecad'];
```

`export PATH=/opt/homebrew/opt/rustup/bin:$PATH && cargo test -p cave-folder` → compile error `cannot find value 'AUDIO'`.

- [ ] **Step 2: Implement.** In `crates/cave-folder/src/lib.rs` replace

```rust
pub const SUBFOLDERS: [&str; 9] = [
    SCANS, SURVEY, IMAGES, LIDAR, SURFACE, DOCUMENTS, TRIPS, EXPORTS, BACKUP,
];
```
with
```rust
pub const SUBFOLDERS: [&str; 10] = [
    SCANS, SURVEY, IMAGES, AUDIO, LIDAR, SURFACE, DOCUMENTS, TRIPS, EXPORTS, BACKUP,
];
```
after `pub const IMAGES: &str = "images";` add
```rust
/// Voice notes: recordings made at stations (`crates/cave-voice`), and audio files added to the cave.
pub const AUDIO: &str = "audio";
```
and replace the `LOCATION_DATA` line with
```rust
pub const LOCATION_DATA: [&str; 7] = [SCANS, SURVEY, IMAGES, AUDIO, LIDAR, SURFACE, DOCUMENTS];
```

- [ ] **Step 3: Run.**

```bash
export PATH=/opt/homebrew/opt/rustup/bin:$PATH
cargo test -p cave-folder && cargo test -p cave-wasm && cargo clippy -p cave-folder --all-targets -- -D warnings && cargo fmt -p cave-folder --check
(cd apps/web && npm run build && npm run test:newcave)
(cd apps/desktop/src-tauri && cargo test cavefolder::)
python3 tools/make_code_index.py
```
Expected: all pass (the web build makes the WASM the newcave check reads); index rewritten.

- [ ] **Step 4: Commit.**

```bash
git add crates/cave-folder/src/lib.rs apps/web/tests/newcave.check.ts docs/CODE-INDEX.md
git commit -m "cave-folder: audio/ subfolder for voice notes" -m "Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>"
```

---

### Task 3: cave-voice crate rules with tests

**Goal:** A wasm32-safe crate holds every voice-note rule: what an add writes and refuses, Re-record, title, text, move, remove, which station a note is at (by id; by waiting label in survey order), and the list the app draws.

**Files:**
- Create: `crates/cave-voice/Cargo.toml`
- Create: `crates/cave-voice/src/lib.rs`
- Modify: `CLAUDE.md` (wasm32 build line; cave-file paragraph)
- Modify: `docs/CODE-INDEX.md`
- Test: `crates/cave-voice/src/lib.rs` (`mod tests`)

**Acceptance Criteria:**
- [ ] A note with `NoteStation` follows that station's id through a rename and is never matched by label.
- [ ] A note with only a label waits (`unplaced`) and lands when a station with that label appears, without any write.
- [ ] `add` refuses a bad type, more than 25 MB, a bad SHA-256, no station, an id that is not a station, and an id that is not a trip; a length below zero is not kept; the path is `audio/<id>.<ext>` in lower case.
- [ ] `set_title`/`set_text` trim and write nothing when unchanged; `move_to` sets `NoteStation` and clears the label; `remove` takes the note out.
- [ ] `rerecord` keeps the note, its title, station and trip, points it at `audio/<id>-<8 hex>.<ext>` and replaces length, time and text.
- [ ] Two devices editing one note (title on one, move on the other) agree after exchanging ops.
- [ ] The list goes by station in survey order, newest first at each, then waiting notes.
- [ ] `cargo build --target wasm32-unknown-unknown -p cave-voice` succeeds; fmt and clippy clean.

**Verify:** `export PATH=/opt/homebrew/opt/rustup/bin:$PATH && cargo test -p cave-voice` → `test result: ok. 8 passed`

**Steps:**

- [ ] **Step 1: Read the checklist.** Read "Standing considerations" in `docs/DESIGN.md` (required before adding a crate). The crate keeps to it: stable ids, edits as actions, no clock, no files.

- [ ] **Step 2: Create the crate with its tests first.** `crates/cave-voice/Cargo.toml`:

```toml
[package]
name = "cave-voice"
edition.workspace = true
version.workspace = true
publish.workspace = true

[lints]
workspace = true

[dependencies]
cave-doc = { path = "../cave-doc" }
cave-id = { path = "../cave-id" }
cave-lidar = { path = "../cave-lidar" }
cave-photo = { path = "../cave-photo" }
serde = { version = "1", features = ["derive"] }

[dev-dependencies]
cave-fixture = { path = "../cave-fixture" }
cave-folder = { path = "../cave-folder" }
```

Create `crates/cave-voice/src/lib.rs` with only this first line and the test module below (the functions do not exist yet):

```rust
//! Voice notes (filled in by Step 4).

#[cfg(test)]
mod tests {
    use super::*;
    use cave_doc::ActorId;
    use cave_lidar::survey_order;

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

    fn station(doc: &Document, label: &str) -> Id {
        survey_order(doc).into_iter().find(|(_, l)| l == label).unwrap().0
    }

    fn at(station: Option<Id>, label: &str) -> NewNote {
        NewNote {
            ext: "m4a".into(),
            sha: "ab".repeat(32),
            size: 1000,
            station,
            label: label.into(),
            seconds: Some(41.26),
            recorded_at: "2026-12-13T15:00:00Z".into(),
            ..NewNote::default()
        }
    }

    #[test]
    fn a_note_follows_its_station_by_id_not_its_label() {
        let mut doc = cave();
        let a2 = station(&doc, "A2");
        let n = Id::from_name("note-id");
        go!(doc, add(&doc, n, &at(Some(a2), "ignored")).unwrap());
        assert_eq!(doc.entity(n).unwrap().text(Field::NoteStationLabel), "", "a note with a station keeps no label");
        go!(
            doc,
            vec![Action::Set { id: a2, field: Field::StationLabel, value: Value::Text("renamed".into()) }]
        );
        let r = Resolver::new(&doc);
        assert_eq!(r.station_of(n), Some(a2));
        assert_eq!(r.notes_at(a2), vec![n]);
        let info = r.info(n).unwrap();
        assert_eq!(
            (info.station_label.as_str(), info.path.clone(), info.seconds),
            ("renamed", format!("audio/{n}.m4a"), Some(41.3))
        );
    }

    #[test]
    fn a_waiting_note_lands_when_its_labelled_station_appears() {
        let mut doc = cave();
        let n = Id::from_name("note-wait");
        go!(doc, add(&doc, n, &at(None, " Z Z 9 ")).unwrap());
        assert_eq!(Resolver::new(&doc).unplaced(), vec![n], "no station ZZ9 yet: waiting");
        let info = Resolver::new(&doc).info(n).unwrap();
        assert!(info.waiting && info.station.is_none());
        assert_eq!(info.station_label, "Z Z 9");
        let a4 = station(&doc, "A4");
        let zz9 = Id::from_name("test-zz9");
        let leg = Id::from_name("test-leg");
        go!(
            doc,
            vec![
                Action::Create { id: zz9, kind: Kind::Station },
                Action::Set { id: zz9, field: Field::StationLabel, value: Value::Text("zz9".into()) },
                Action::Create { id: leg, kind: Kind::Shot },
                Action::Set { id: leg, field: Field::ShotFrom, value: Value::Ref(Some(a4)) },
                Action::Set { id: leg, field: Field::ShotTo, value: Value::Ref(Some(zz9)) },
                Action::Set { id: leg, field: Field::ShotDistance, value: Value::Number(Some(5.0)) },
                Action::Set { id: leg, field: Field::ShotAzimuth, value: Value::Number(Some(90.0)) },
                Action::Set { id: leg, field: Field::ShotInclination, value: Value::Number(Some(0.0)) },
            ]
        );
        assert_eq!(Resolver::new(&doc).station_of(n), Some(zz9), "case and spaces ignored; derived, nothing written");
        assert_eq!(doc.entity(n).unwrap().reference(Field::NoteStation), None);
    }

    #[test]
    fn an_add_is_checked() {
        let doc = cave();
        let a1 = station(&doc, "A1");
        let id = Id::from_name("note-bad");
        assert_eq!(add(&doc, id, &NewNote { ext: "txt".into(), ..at(Some(a1), "") }).unwrap_err(), VoiceError::BadType);
        assert_eq!(add(&doc, id, &NewNote { size: MAX_BYTES + 1, ..at(Some(a1), "") }).unwrap_err(), VoiceError::TooBig);
        assert_eq!(add(&doc, id, &NewNote { sha: "XYZ".into(), ..at(Some(a1), "") }).unwrap_err(), VoiceError::BadSha);
        assert_eq!(add(&doc, id, &at(None, "  ")).unwrap_err(), VoiceError::NoStation);
        assert_eq!(add(&doc, id, &at(Some(id), "")).unwrap_err(), VoiceError::NotAStation);
        assert_eq!(add(&doc, id, &NewNote { trip: Some(a1), ..at(Some(a1), "") }).unwrap_err(), VoiceError::NotATrip);
        let ok = add(&doc, id, &NewNote { ext: "WEBM".into(), seconds: Some(-3.0), ..at(Some(a1), "") }).unwrap();
        let want = format!("audio/{id}.webm");
        assert!(ok.iter().any(|a| matches!(a, Action::Set { field: Field::NotePath, value: Value::Text(p), .. } if *p == want)));
        assert!(
            !ok.iter().any(|a| matches!(a, Action::Set { field: Field::NoteSeconds, .. })),
            "a length below zero is not kept"
        );
        assert_eq!(FOLDER, cave_folder::AUDIO);
        assert_eq!(extension_of("Memo 12.M4A").as_deref(), Some("m4a"));
        assert_eq!(extension_of("notes.txt"), None);
    }

    #[test]
    fn title_text_move_and_remove() {
        let mut doc = cave();
        let a3 = station(&doc, "A3");
        let n = Id::from_name("note-edit");
        go!(doc, add(&doc, n, &at(None, "later")).unwrap());
        go!(doc, set_title(&doc, n, "  Lead on the right  ").unwrap());
        assert!(set_title(&doc, n, "Lead on the right").unwrap().is_empty(), "the same title writes nothing");
        go!(doc, set_text(&doc, n, " needs a rope, maybe 8 metres ").unwrap());
        go!(doc, move_to(&doc, &[n], a3).unwrap());
        let e = doc.entity(n).unwrap();
        assert_eq!((e.reference(Field::NoteStation), e.text(Field::NoteStationLabel)), (Some(a3), String::new()));
        assert!(move_to(&doc, &[n], a3).unwrap().is_empty(), "already there: nothing to do");
        let info = Resolver::new(&doc).info(n).unwrap();
        assert_eq!(
            (info.title.as_str(), info.text.as_str()),
            ("Lead on the right", "needs a rope, maybe 8 metres")
        );
        go!(doc, remove(&doc, &[n]).unwrap());
        assert!(doc.entity(n).is_none());
        assert_eq!(move_to(&doc, &[n], a3).unwrap_err(), VoiceError::NotANote);
    }

    #[test]
    fn a_rerecord_keeps_the_note_and_replaces_its_sound() {
        let mut doc = cave();
        let a2 = station(&doc, "A2");
        let trip = Id::from_name("trip-voice");
        go!(doc, vec![Action::Create { id: trip, kind: Kind::Trip }]);
        let n = Id::from_name("note-again");
        go!(
            doc,
            add(&doc, n, &NewNote { title: "Bat roost".into(), text: "old words".into(), trip: Some(trip), ..at(Some(a2), "") }).unwrap()
        );
        let first = doc.entity(n).unwrap().text(Field::NotePath);
        go!(
            doc,
            rerecord(&doc, n, &NewNote { ext: "webm".into(), sha: "cd".repeat(32), size: 2000, seconds: Some(12.0), ..NewNote::default() }).unwrap()
        );
        let info = Resolver::new(&doc).info(n).unwrap();
        assert_eq!(info.path, format!("audio/{n}-cdcdcdcd.webm"));
        assert_ne!(info.path, first, "the old recording keeps its own name");
        assert_eq!(
            (info.title.as_str(), info.text.as_str(), info.station, info.trip, info.seconds, info.size),
            ("Bat roost", "", Some(a2.to_string()), Some(trip.to_string()), Some(12.0), 2000)
        );
        assert_eq!(doc.ids_of(Kind::VoiceNote).len(), 1, "the same note");
        assert_eq!(rerecord(&doc, Id::from_name("nope"), &at(None, "x")).unwrap_err(), VoiceError::NotANote);
    }

    #[test]
    fn two_devices_editing_one_note_agree() {
        let base = cave();
        let (a2, a3) = (station(&base, "A2"), station(&base, "A3"));
        let mut a = Document::from_json(&base.to_json(), ActorId(10)).unwrap();
        let mut b = Document::from_json(&base.to_json(), ActorId(20)).unwrap();
        let n = Id::from_name("note-merge");
        go!(a, add(&a, n, &at(Some(a2), "")).unwrap());
        for op in a.take_outbox() {
            b.apply(&op).unwrap();
        }
        go!(a, set_title(&a, n, "squeeze").unwrap());
        go!(b, move_to(&b, &[n], a3).unwrap());
        let (oa, ob) = (a.take_outbox(), b.take_outbox());
        for op in &ob {
            a.apply(op).unwrap();
        }
        for op in &oa {
            b.apply(op).unwrap();
        }
        assert_eq!(a, b);
        let r = Resolver::new(&a);
        assert_eq!(r.station_of(n), Some(a3));
        assert_eq!(r.info(n).unwrap().title, "squeeze");
    }

    #[test]
    fn the_list_goes_by_station_in_survey_order_newest_first_then_waiting() {
        let mut doc = cave();
        let (a1, a3) = (station(&doc, "A1"), station(&doc, "A3"));
        let (n1, n2, n3, n4) = (Id::from_name("v1"), Id::from_name("v2"), Id::from_name("v3"), Id::from_name("v4"));
        go!(doc, add(&doc, n1, &at(None, "later")).unwrap());
        go!(doc, add(&doc, n2, &at(Some(a3), "")).unwrap());
        go!(doc, add(&doc, n3, &NewNote { recorded_at: "2026-12-13T10:00:00Z".into(), ..at(Some(a1), "") }).unwrap());
        go!(doc, add(&doc, n4, &NewNote { recorded_at: "2026-12-13T11:00:00Z".into(), ..at(Some(a1), "") }).unwrap());
        let ids: Vec<String> = Resolver::new(&doc).list().into_iter().map(|i| i.id).collect();
        assert_eq!(ids, vec![n4.to_string(), n3.to_string(), n2.to_string(), n1.to_string()]);
    }

    #[test]
    fn the_desktop_ties_an_added_note_to_the_trip_that_reached_its_station() {
        let mut doc = cave();
        let a2 = station(&doc, "A2");
        let trip = Id::from_name("trip-reached");
        let mut acts = vec![Action::Create { id: trip, kind: Kind::Trip }];
        for leg in doc.ids_of(Kind::Shot) {
            if doc.entity(leg).unwrap().reference(Field::ShotTo) == Some(a2) {
                acts.push(Action::Set { id: leg, field: Field::ShotTrip, value: Value::Ref(Some(trip)) });
            }
        }
        go!(doc, acts);
        assert_eq!(trip_at(&doc, a2), Some(trip));
        let n = Id::from_name("note-trip");
        go!(doc, add(&doc, n, &NewNote { trip: trip_at(&doc, a2), ..at(Some(a2), "") }).unwrap());
        assert_eq!(Resolver::new(&doc).info(n).unwrap().trip, Some(trip.to_string()));
    }
}
```

- [ ] **Step 3: Run and see it fail.** `export PATH=/opt/homebrew/opt/rustup/bin:$PATH && cargo test -p cave-voice` → compile errors: `cannot find function 'add'`, `cannot find struct 'NewNote'`, ….

- [ ] **Step 4: Write the crate.** Replace the first line of `crates/cave-voice/src/lib.rs` (`//! Voice notes (filled in by Step 4).`) with:

```rust
//! Voice notes: a voice note is an entry in the cave (a stable id, the path of its recording in the package's `audio/`
//! folder, the recording's size and SHA-256, its length, title and transcript), tied to a station. The sound itself is
//! never in the cave file: a missing or changed recording is a status, not damage. Pure rules, no file or clock access.
//!
//! **Which station a note is at follows the photo rule** (`cave-photo`, after `cave-lidar`):
//! - a note with `NoteStation` is matched by that id only, never by a label;
//! - a note with only `NoteStationLabel` (recorded before its station existed) is matched by that label, ignoring case
//!   and spaces, the first station in survey order winning a tie;
//! - that match is derived each time and never written back, so the note lands as soon as the station exists.
//!
//! Moving a note sets `NoteStation` and clears `NoteStationLabel`. `NoteText` is what was said as text: the transcript
//! the phone made on the device itself (the app's job, never this crate's), and a person may edit it.

use cave_doc::{Action, Document, Entity, Field, Kind, Value};
use cave_id::Id;
use cave_lidar::{label_key, survey_order};
use serde::Serialize;
use std::collections::HashMap;

pub use cave_photo::trip_at;

/// The package folder voice notes are kept in (`cave-folder`'s `AUDIO`).
pub const FOLDER: &str = "audio";
/// The largest recording kept, in bytes (the same as a scan page or a photo).
pub const MAX_BYTES: u64 = 25 * 1024 * 1024;
/// The recording types a voice note may be, by extension (lower case): what phones record and common audio files.
pub const EXTENSIONS: [&str; 12] = [
    "m4a", "aac", "mp4", "caf", "wav", "ogg", "opus", "webm", "3gp", "amr", "mp3", "flac",
];
/// The longest title kept, in characters.
const MAX_TITLE: usize = 200;

/// Why a voice-note edit was refused.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum VoiceError {
    /// The recording is not one of [`EXTENSIONS`].
    BadType,
    /// The recording is larger than [`MAX_BYTES`].
    TooBig,
    /// The SHA-256 is not 64 lower-case hex characters.
    BadSha,
    /// Neither a station nor a station label was given.
    NoStation,
    /// No such station in the cave.
    NotAStation,
    /// No such voice note in the cave.
    NotANote,
    /// No such trip in the cave.
    NotATrip,
}

impl std::fmt::Display for VoiceError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            VoiceError::BadType => "that is not a recording (M4A, AAC, MP3, WAV, Ogg, Opus, WebM or FLAC)",
            VoiceError::TooBig => "the recording is over 25 MB",
            VoiceError::BadSha => "the recording's fingerprint is not valid",
            VoiceError::NoStation => "a voice note needs a station",
            VoiceError::NotAStation => "no such station",
            VoiceError::NotANote => "no such voice note",
            VoiceError::NotATrip => "no such trip",
        })
    }
}

impl std::error::Error for VoiceError {}

/// The recording extension a file name or path ends in, lower case (`Memo.M4A` gives `m4a`); `None` for any other file.
pub fn extension_of(name: &str) -> Option<String> {
    let ext = name.rsplit_once('.')?.1.to_ascii_lowercase();
    EXTENSIONS.contains(&ext.as_str()).then_some(ext)
}

/// Where a note's recording is, relative to the package folder: `audio/<note id>.<ext>`.
pub fn path_of(note: Id, ext: &str) -> String {
    format!("{FOLDER}/{note}.{}", ext.to_ascii_lowercase())
}

/// Where a re-recorded note's sound goes: `audio/<note id>-<first 8 hex of its SHA-256>.<ext>`, so the recording it
/// replaces stays in the package and an undo of the Re-record brings it back.
pub fn rerecord_path(note: Id, sha: &str, ext: &str) -> String {
    let mark: String = sha.chars().take(8).collect();
    format!("{FOLDER}/{note}-{mark}.{}", ext.to_ascii_lowercase())
}

/// What is known about a voice note when it is added.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct NewNote {
    /// The recording's extension (`m4a`, `webm`, ...).
    pub ext: String,
    /// SHA-256 of the recording, lower-case hex.
    pub sha: String,
    /// Its size in bytes.
    pub size: u64,
    /// The station it is tied to, when the cave has it.
    pub station: Option<Id>,
    /// The station's label as typed, kept only when `station` is `None` (recorded before the station existed).
    pub label: String,
    /// The trip it was recorded on, when known.
    pub trip: Option<Id>,
    /// The title (may be empty).
    pub title: String,
    /// What was said, as text (may be empty).
    pub text: String,
    /// Its length in seconds, when known.
    pub seconds: Option<f64>,
    /// When it was recorded (ISO 8601); display only.
    pub recorded_at: String,
}

fn station_entity(doc: &Document, s: Id) -> Result<&Entity, VoiceError> {
    doc.entity(s).filter(|e| e.kind() == Kind::Station).ok_or(VoiceError::NotAStation)
}

fn note_entity(doc: &Document, n: Id) -> Result<&Entity, VoiceError> {
    doc.entity(n).filter(|e| e.kind() == Kind::VoiceNote).ok_or(VoiceError::NotANote)
}

fn set(id: Id, field: Field, value: Value) -> Action {
    Action::Set { id, field, value }
}

/// The recording's extension (lower case) when its type, size and SHA-256 are acceptable.
fn check_sound(n: &NewNote) -> Result<String, VoiceError> {
    let ext = n.ext.to_ascii_lowercase();
    if !EXTENSIONS.contains(&ext.as_str()) {
        return Err(VoiceError::BadType);
    }
    if n.size > MAX_BYTES {
        return Err(VoiceError::TooBig);
    }
    if n.sha.len() != 64 || !n.sha.chars().all(|c| c.is_ascii_digit() || ('a'..='f').contains(&c)) {
        return Err(VoiceError::BadSha);
    }
    Ok(ext)
}

/// A length as kept: finite, not below zero, to a tenth of a second.
fn seconds(v: Option<f64>) -> Option<f64> {
    v.filter(|s| s.is_finite() && *s >= 0.0).map(|s| (s * 10.0).round() / 10.0)
}

fn title_of(t: &str) -> String {
    t.trim().chars().take(MAX_TITLE).collect()
}

/// The actions that add the voice note `note` (an id from the app's id source): its object, the path of its recording,
/// the recording's identity, its station (by id, or by the typed label while the cave lacks it), its trip, title,
/// text, length and time.
pub fn add(doc: &Document, note: Id, n: &NewNote) -> Result<Vec<Action>, VoiceError> {
    let ext = check_sound(n)?;
    if let Some(s) = n.station {
        station_entity(doc, s)?;
    }
    if let Some(trip) = n.trip {
        doc.entity(trip).filter(|e| e.kind() == Kind::Trip).ok_or(VoiceError::NotATrip)?;
    }
    let label = n.label.trim();
    if n.station.is_none() && label.is_empty() {
        return Err(VoiceError::NoStation);
    }
    let mut out = vec![
        Action::Create { id: note, kind: Kind::VoiceNote },
        set(note, Field::NotePath, Value::Text(path_of(note, &ext))),
        set(note, Field::NoteSha, Value::Text(n.sha.clone())),
        set(note, Field::NoteSize, Value::Number(Some(n.size as f64))),
    ];
    match n.station {
        Some(s) => out.push(set(note, Field::NoteStation, Value::Ref(Some(s)))),
        None => out.push(set(note, Field::NoteStationLabel, Value::Text(label.into()))),
    }
    if n.trip.is_some() {
        out.push(set(note, Field::NoteTrip, Value::Ref(n.trip)));
    }
    let title = title_of(&n.title);
    if !title.is_empty() {
        out.push(set(note, Field::NoteTitle, Value::Text(title)));
    }
    if !n.text.trim().is_empty() {
        out.push(set(note, Field::NoteText, Value::Text(n.text.trim().into())));
    }
    if let Some(s) = seconds(n.seconds) {
        out.push(set(note, Field::NoteSeconds, Value::Number(Some(s))));
    }
    if !n.recorded_at.is_empty() {
        let at: String = n.recorded_at.chars().take(40).collect();
        out.push(set(note, Field::NoteRecordedAt, Value::Text(at)));
    }
    Ok(out)
}

/// The actions that replace a note's sound (Re-record): the same note, title, station and trip, with the new
/// recording's path ([`rerecord_path`]), identity, length, time and text (the old text described the old sound, so it
/// is replaced, by nothing when the new recording has none). Checked like [`add`].
pub fn rerecord(doc: &Document, note: Id, n: &NewNote) -> Result<Vec<Action>, VoiceError> {
    note_entity(doc, note)?;
    let ext = check_sound(n)?;
    let at: String = n.recorded_at.chars().take(40).collect();
    Ok(vec![
        set(note, Field::NotePath, Value::Text(rerecord_path(note, &n.sha, &ext))),
        set(note, Field::NoteSha, Value::Text(n.sha.clone())),
        set(note, Field::NoteSize, Value::Number(Some(n.size as f64))),
        set(note, Field::NoteSeconds, Value::Number(seconds(n.seconds))),
        set(note, Field::NoteRecordedAt, Value::Text(at)),
        set(note, Field::NoteText, Value::Text(n.text.trim().into())),
    ])
}

/// Moves notes to a station: each gets `NoteStation` and loses any waiting label. A note already there is left.
pub fn move_to(doc: &Document, notes: &[Id], station: Id) -> Result<Vec<Action>, VoiceError> {
    station_entity(doc, station)?;
    let mut out = Vec::new();
    for &n in notes {
        let e = note_entity(doc, n)?;
        if e.reference(Field::NoteStation) != Some(station) {
            out.push(set(n, Field::NoteStation, Value::Ref(Some(station))));
        }
        if !e.text(Field::NoteStationLabel).is_empty() {
            out.push(set(n, Field::NoteStationLabel, Value::Text(String::new())));
        }
    }
    Ok(out)
}

/// Sets a note's title (trimmed); nothing when it is already that.
pub fn set_title(doc: &Document, note: Id, text: &str) -> Result<Vec<Action>, VoiceError> {
    let e = note_entity(doc, note)?;
    let t = title_of(text);
    Ok(if e.text(Field::NoteTitle) == t { Vec::new() } else { vec![set(note, Field::NoteTitle, Value::Text(t))] })
}

/// Sets what a note says as text (the transcript, as made or as a person corrected it; trimmed); nothing when it is
/// already that.
pub fn set_text(doc: &Document, note: Id, text: &str) -> Result<Vec<Action>, VoiceError> {
    let e = note_entity(doc, note)?;
    let t = text.trim();
    Ok(if e.text(Field::NoteText) == t { Vec::new() } else { vec![set(note, Field::NoteText, Value::Text(t.into()))] })
}

/// Takes notes out of the cave (their recordings stay in the package, so an undo brings them back whole).
pub fn remove(doc: &Document, notes: &[Id]) -> Result<Vec<Action>, VoiceError> {
    notes
        .iter()
        .map(|&n| {
            note_entity(doc, n)?;
            Ok(Action::Remove { id: n, kind: Kind::VoiceNote })
        })
        .collect()
}

/// What the app shows about one voice note.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct NoteInfo {
    /// The note's id.
    pub id: String,
    /// Where the recording is in the package: `audio/<id>.<ext>`.
    pub path: String,
    /// The station it is at, or `None` while it waits (or its station is gone).
    pub station: Option<String>,
    /// That station's label, or the label it waits for.
    pub station_label: String,
    /// No station yet.
    pub waiting: bool,
    /// The title ('' when none: the app shows "Voice note").
    pub title: String,
    /// What was said, as text ('' when none).
    pub text: String,
    /// Its length in seconds, when known.
    pub seconds: Option<f64>,
    /// The trip it was recorded on, or `None`.
    pub trip: Option<String>,
    /// When it was recorded (display only).
    pub recorded_at: String,
    /// SHA-256 of the recording when it was added.
    pub sha: String,
    /// Its size in bytes when it was added.
    pub size: u64,
}

/// Answers "which station is this note at" for a cave, with the survey order worked out once.
pub struct Resolver<'a> {
    doc: &'a Document,
    order: Vec<(Id, String)>,
}

impl<'a> Resolver<'a> {
    /// For this cave as it is now.
    pub fn new(doc: &'a Document) -> Self {
        Resolver { doc, order: survey_order(doc) }
    }

    /// The station a label names now: the first in survey order whose label matches, ignoring case and spaces.
    pub fn by_label(&self, label: &str) -> Option<Id> {
        let want = label_key(label);
        if want.is_empty() {
            return None;
        }
        self.order.iter().find(|(_, l)| label_key(l) == want).map(|(s, _)| *s)
    }

    /// The station a note is at: its `NoteStation` when that station is in the cave (by id only), else the station its
    /// waiting label names. `None` while it waits.
    pub fn station_of(&self, note: Id) -> Option<Id> {
        let e = note_entity(self.doc, note).ok()?;
        match e.reference(Field::NoteStation) {
            Some(s) => station_entity(self.doc, s).ok().map(|_| s),
            None => self.by_label(&e.text(Field::NoteStationLabel)),
        }
    }

    /// The notes at a station, newest first.
    pub fn notes_at(&self, station: Id) -> Vec<Id> {
        let mut v: Vec<(String, Id)> = self
            .doc
            .ids_of(Kind::VoiceNote)
            .into_iter()
            .filter(|n| self.station_of(*n) == Some(station))
            .map(|n| (self.doc.entity(n).map(|e| e.text(Field::NoteRecordedAt)).unwrap_or_default(), n))
            .collect();
        v.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)));
        v.into_iter().map(|x| x.1).collect()
    }

    /// Notes with no station: waiting for one, or whose station is gone.
    pub fn unplaced(&self) -> Vec<Id> {
        self.doc.ids_of(Kind::VoiceNote).into_iter().filter(|n| self.station_of(*n).is_none()).collect()
    }

    /// What the app shows about a note, or `None` when it is not a voice note of this cave.
    pub fn info(&self, note: Id) -> Option<NoteInfo> {
        let e = note_entity(self.doc, note).ok()?;
        let station = self.station_of(note);
        let station_label = match station {
            Some(s) => self.doc.entity(s).map(|st| st.text(Field::StationLabel)).unwrap_or_default(),
            None => e.text(Field::NoteStationLabel),
        };
        Some(NoteInfo {
            id: note.to_string(),
            path: e.text(Field::NotePath),
            station: station.map(|s| s.to_string()),
            station_label,
            waiting: station.is_none(),
            title: e.text(Field::NoteTitle),
            text: e.text(Field::NoteText),
            seconds: e.number(Field::NoteSeconds),
            trip: e.reference(Field::NoteTrip).map(|t| t.to_string()),
            recorded_at: e.text(Field::NoteRecordedAt),
            sha: e.text(Field::NoteSha),
            size: e.number(Field::NoteSize).unwrap_or(0.0) as u64,
        })
    }

    /// Every note of the cave: by station in survey order (newest first at each), then the ones with no station.
    pub fn list(&self) -> Vec<NoteInfo> {
        let seq: HashMap<String, usize> =
            self.order.iter().enumerate().map(|(i, (s, _))| (s.to_string(), i)).collect();
        let rank = |n: &NoteInfo| n.station.as_ref().and_then(|s| seq.get(s).copied()).unwrap_or(usize::MAX);
        let mut v: Vec<NoteInfo> =
            self.doc.ids_of(Kind::VoiceNote).into_iter().filter_map(|n| self.info(n)).collect();
        v.sort_by(|a, b| {
            rank(a)
                .cmp(&rank(b))
                .then_with(|| b.recorded_at.cmp(&a.recorded_at))
                .then_with(|| a.id.cmp(&b.id))
        });
        v
    }
}
```

- [ ] **Step 5: Run the tests.** `export PATH=/opt/homebrew/opt/rustup/bin:$PATH && cargo test -p cave-voice` → `test result: ok. 8 passed`.

- [ ] **Step 6: CLAUDE.md.** Append ` -p cave-voice` after `-p cave-photo` in the `cargo build --target wasm32-unknown-unknown ...` line, and after the photos plan's sentence on station photos in "The cave file" section add: `Voice notes attach the same way (`crates/cave-voice`: a `VoiceNote` entity that references `audio/<note id>.<ext>`; the transcript, where a phone makes one on the device itself, is its `NoteText`).`

- [ ] **Step 7: Standing checks.**

```bash
export PATH=/opt/homebrew/opt/rustup/bin:$PATH
cargo fmt -p cave-voice
cargo fmt -p cave-voice --check
cargo clippy -p cave-voice --all-targets -- -D warnings
cargo build --target wasm32-unknown-unknown -p cave-id -p cave-store -p cave-log -p cave-geom -p cave-doc -p cave-survey -p cave-notebook -p cave-scans -p cave-pattern -p cave-snap -p cave-geo -p cave-oplog -p cave-lidar -p cave-shield -p cave-photo -p cave-voice
python3 tools/make_code_index.py
```
Expected: fmt silent, clippy no warnings, wasm build `Finished`, index rewritten.

- [ ] **Step 8: Commit.**

```bash
git add crates/cave-voice Cargo.lock CLAUDE.md docs/CODE-INDEX.md
git commit -m "cave-voice: voice-note rules (match by id or waiting label, checks, Re-record)" -m "Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>"
```

---

### Task 4: Voice notes survive the v2 cave file

**Goal:** Prove the file format needs no change: voice-note ops go through the v2 file and back, and a recording is only referenced (checked by `asset_checks` in a native file, never stored).

**Files:**
- Modify: `crates/cave-sqlite/Cargo.toml` (`[dev-dependencies]`: `cave-voice = { path = "../cave-voice" }`)
- Create: `crates/cave-sqlite/tests/voice.rs`
- Test: `crates/cave-sqlite/tests/voice.rs`

**Acceptance Criteria:**
- [ ] A cave with two notes (one at a station, one waiting) is saved, sealed, verified, reopened from bytes and equals the original; the resolver places them the same way.
- [ ] `check_asset` says `Ok`, then `Changed` after the recording is rewritten, then `Missing` after it is deleted; the entry stays.
- [ ] No op payload in the file is over 2000 bytes.

**Verify:** `export PATH=/opt/homebrew/opt/rustup/bin:$PATH && cargo test -p cave-sqlite --test voice` → `test result: ok. 1 passed`

**Steps:**

- [ ] **Step 1: Write the test** `crates/cave-sqlite/tests/voice.rs`:

```rust
//! Voice notes go through the v2 cave file as entries, the way photos and LiDAR shots do: the note is a `VoiceNote`
//! entity whose settings are `set` ops (the format needs no change), the recording is a file in the package's `audio/`
//! folder, and a missing or changed recording is a status, never a broken cave.

use cave_doc::{ActorId, Document, Field, Kind};
use cave_id::Id;
use cave_oplog::{AppendCtx, AssetCheck, AssetStatus, OpStore, TxnBatch, check_asset, load_report, seal, verify};
use cave_sqlite::CaveFile;
use cave_store::{Expect, MemoryStore, Store, StorePath};
use cave_voice::{NewNote, Resolver, add, path_of};
use pollster::block_on;

fn cave() -> Document {
    let path = format!("{}/../cave-survey/tests/golden/PlumblinePit.json", env!("CARGO_MANIFEST_DIR"));
    cave_fixture::from_shot_list(&std::fs::read_to_string(path).unwrap(), ActorId(1)).unwrap()
}

#[test]
fn voice_notes_survive_the_file_and_their_recordings_are_checked_not_stored() {
    let mut doc = cave();
    let stations: Vec<Id> = cave_lidar::survey_order(&doc).into_iter().map(|s| s.0).collect();
    let f = CaveFile::memory("c1").unwrap();
    block_on(cave_oplog::save_document(&f, &doc, &AppendCtx::default())).unwrap();
    let package = MemoryStore::new();
    let notes = [(Id::from_name("vn-a"), Some(stations[1]), ""), (Id::from_name("vn-b"), None, "NOT-YET")];
    for (i, (id, station, label)) in notes.iter().enumerate() {
        let bytes = format!("m4a bytes of note {i}").into_bytes();
        let path = path_of(*id, "m4a");
        block_on(package.write(&StorePath::new(&path).unwrap(), &bytes, Expect::Any)).unwrap();
        let rec = AssetCheck::of(&path, &bytes);
        f.record_asset(&rec).unwrap();
        let n = NewNote {
            ext: "m4a".into(),
            sha: rec.sha256.clone(),
            size: rec.size,
            station: *station,
            label: (*label).into(),
            trip: None,
            title: format!("note {i}"),
            text: "a lead on the right, needs a rope".into(),
            seconds: Some(41.0),
            recorded_at: "2026-12-13T10:00:00Z".into(),
        };
        let e = doc.edit(add(&doc, *id, &n).unwrap()).unwrap();
        let batch = TxnBatch::from_ops(&e.ops, "add-voice-note", "notebook").unwrap();
        block_on(f.append_txn(&batch, &AppendCtx { recorded_at: Some(i as i64) })).unwrap();
    }
    block_on(seal(&f, &AppendCtx::default())).unwrap();
    assert!(block_on(verify(&f)).unwrap().ok());

    let again = CaveFile::from_bytes(&f.to_file_bytes().unwrap()).unwrap();
    let (back, rep) = block_on(load_report(&again, ActorId(9))).unwrap();
    assert!(rep.warnings.is_empty());
    assert_eq!(back, doc);
    assert_eq!(back.ids_of(Kind::VoiceNote).len(), 2);
    let r = Resolver::new(&back);
    assert_eq!(r.station_of(notes[0].0), Some(stations[1]));
    assert_eq!(r.unplaced(), vec![notes[1].0], "the note recorded before its station waits");

    let path = path_of(notes[0].0, "m4a");
    let rec = again.asset_check(&path).unwrap();
    assert_eq!(block_on(check_asset(&package, &path, rec.as_ref())), AssetStatus::Ok);
    block_on(package.write(&StorePath::new(&path).unwrap(), b"edited", Expect::Any)).unwrap();
    assert_eq!(block_on(check_asset(&package, &path, rec.as_ref())), AssetStatus::Changed);
    block_on(package.delete(&StorePath::new(&path).unwrap(), Expect::Any)).unwrap();
    assert_eq!(block_on(check_asset(&package, &path, rec.as_ref())), AssetStatus::Missing);
    assert_eq!(back.entity(notes[0].0).unwrap().text(Field::NotePath), path, "the entry stays; the panel names the file");
    let rows = block_on(again.read_ops(0)).unwrap();
    assert!(rows.iter().all(|(_, r)| r.payload.len() < 2000), "no sound in the file");
}
```

- [ ] **Step 2: Run it and see it fail.** `export PATH=/opt/homebrew/opt/rustup/bin:$PATH && cargo test -p cave-sqlite --test voice` → `error[E0432]: unresolved import 'cave_voice'`.

- [ ] **Step 3: Add the dev-dependency** `cave-voice = { path = "../cave-voice" }` under `[dev-dependencies]` in `crates/cave-sqlite/Cargo.toml` (after the photos plan's `cave-photo` line).

- [ ] **Step 4: Run it.** Same command → `test result: ok. 1 passed`. The calls are the ones `crates/cave-sqlite/tests/photos.rs` (photos plan, Task 3) uses; if a signature differs, follow that file.

- [ ] **Step 5: Standing checks.** `export PATH=/opt/homebrew/opt/rustup/bin:$PATH && cargo fmt -p cave-sqlite --check && cargo clippy -p cave-sqlite --all-targets -- -D warnings` → clean.

- [ ] **Step 6: Commit.**

```bash
git add crates/cave-sqlite/Cargo.toml crates/cave-sqlite/tests/voice.rs Cargo.lock
git commit -m "cave-sqlite: voice notes survive the v2 file; recordings checked, not stored" -m "Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>"
```

---

### Task 5: Voice-note doors in cave-wasm

**Goal:** The browser can list notes and add (with the trip), Re-record, move, title, set the text of and remove them, each as one undoable edit in the scope it names.

**Files:**
- Modify: `crates/cave-wasm/Cargo.toml` (`cave-voice = { path = "../cave-voice" }` after `cave-photo`)
- Modify: `crates/cave-wasm/src/lib.rs` (`mod voice;` after the photos plan's `mod photos;`)
- Create: `crates/cave-wasm/src/voice.rs`
- Modify: `docs/CODE-INDEX.md`
- Test: `crates/cave-wasm/src/voice.rs` (`mod tests`)

**Acceptance Criteria:**
- [ ] `note_add` with an empty `station` and the standing label returns `{id, path}` with `path == audio/<id>.m4a`, ties the note to that station, and `undo("notebook")` removes it.
- [ ] A label the cave lacks gives a waiting note (`station: null`, `waiting: true`).
- [ ] Title, text, move and remove in `notes` work, and `undo("notes")` brings a removed note back with its title.
- [ ] A bad type, a bad station id and an unknown note each return `error: ...`.
- [ ] `note_add` records `NoteTrip`: the `trip` sent, else the trip that reached its station, else none.
- [ ] `note_rerecord` keeps the note and gives back the new path; `undo` restores the old path.

**Verify:** `export PATH=/opt/homebrew/opt/rustup/bin:$PATH && cargo test -p cave-wasm voice::` → `test result: ok. 5 passed`

**Steps:**

- [ ] **Step 1: Write the module with its tests.** Create `crates/cave-wasm/src/voice.rs`:

```rust
//! Voice notes for the browser: the cave's notes with where each sits, adding one (from the phone's Note button or the
//! Notes panel), Re-record, title, text (the on-device transcript, or a person's correction), moving and removing.
//! Thin wrappers; the rules are in `cave-voice`.

use crate::{DOC, parse_id, random_ids, record_edit};
use cave_doc::Document;
use cave_id::{Id, IdSource};
use cave_voice::{NewNote, Resolver};
use serde::Deserialize;
use wasm_bindgen::prelude::*;

/// What the app sends to add a note: `station` is a station id or empty; `label` is the standing station's label;
/// `trip` the survey session's trip or empty.
#[derive(Deserialize)]
struct Wire {
    ext: String,
    sha: String,
    size: u64,
    #[serde(default)]
    station: String,
    #[serde(default)]
    label: String,
    #[serde(default)]
    trip: String,
    #[serde(default)]
    title: String,
    #[serde(default)]
    text: String,
    #[serde(default)]
    seconds: Option<f64>,
    #[serde(default)]
    recorded_at: String,
}

/// Runs a voice-note edit as one undoable edit in `scope`.
fn apply(scope: &str, build: impl FnOnce(&Document) -> Result<Vec<cave_doc::Action>, String>) -> Result<(), String> {
    DOC.with(|d| {
        let mut slot = d.borrow_mut();
        let doc = slot.as_mut().ok_or("no cave is open")?;
        let actions = build(doc)?;
        if actions.is_empty() {
            return Ok(());
        }
        let edit = doc.edit(actions).map_err(|e| format!("{e:?}"))?;
        record_edit(scope, &edit);
        Ok(())
    })
}

fn status(r: Result<(), String>) -> String {
    match r {
        Ok(()) => "ok".into(),
        Err(e) => format!("error: {e}"),
    }
}

fn ids(json: &str) -> Result<Vec<Id>, String> {
    let raw: Vec<String> = serde_json::from_str(json).map_err(|_| "not a list of voice notes".to_string())?;
    raw.iter().map(|s| parse_id(s).ok_or_else(|| "no such voice note".to_string())).collect()
}

fn one(note: &str) -> Result<Id, String> {
    parse_id(note).ok_or_else(|| "no such voice note".to_string())
}

/// The cave's voice notes, JSON `[NoteInfo]` (see `cave_voice::NoteInfo`): by station in survey order (newest first at
/// each), then waiting ones.
#[wasm_bindgen]
pub fn note_list() -> String {
    DOC.with(|d| {
        let list = d.borrow().as_ref().map(|doc| Resolver::new(doc).list()).unwrap_or_default();
        serde_json::to_string(&list).unwrap_or_else(|_| "[]".into())
    })
}

/// Adds a voice note (JSON: `ext`, `sha`, `size`, `station`, `label`, `trip`, `title`, `text`, `seconds`,
/// `recorded_at`) as one undoable edit in `scope` (the panel it was recorded or added in). Its station is the one with
/// id `station`; else the station named `label` (first in survey order); else it waits for `label`. Its trip is
/// `trip`, else the trip that reached its station. Gives back `{"id", "path"}` (where the recording goes in the
/// package), or `error: ...`.
#[wasm_bindgen]
pub fn note_add(json: &str, scope: &str) -> String {
    let w: Wire = match serde_json::from_str(json) {
        Ok(w) => w,
        Err(e) => return format!("error: {e}"),
    };
    let id = random_ids().next_id();
    let mut path = String::new();
    let r = apply(scope, |doc| {
        let station = if w.station.is_empty() {
            Resolver::new(doc).by_label(&w.label)
        } else {
            Some(parse_id(&w.station).ok_or("no such station")?)
        };
        let trip = if w.trip.is_empty() {
            station.and_then(|s| cave_voice::trip_at(doc, s))
        } else {
            Some(parse_id(&w.trip).ok_or("no such trip")?)
        };
        let n = NewNote {
            ext: w.ext.clone(),
            sha: w.sha.clone(),
            size: w.size,
            station,
            label: if station.is_some() { String::new() } else { w.label.clone() },
            trip,
            title: w.title.clone(),
            text: w.text.clone(),
            seconds: w.seconds,
            recorded_at: w.recorded_at.clone(),
        };
        path = cave_voice::path_of(id, &n.ext);
        cave_voice::add(doc, id, &n).map_err(|e| e.to_string())
    });
    match r {
        Ok(()) => serde_json::json!({ "id": id.to_string(), "path": path }).to_string(),
        Err(e) => format!("error: {e}"),
    }
}

/// Replaces a note's sound (Re-record; JSON as for [`note_add`], station, label, trip and title ignored), one undoable
/// edit in `scope`. Gives back `{"path"}` (where the new recording goes), or `error: ...`.
#[wasm_bindgen]
pub fn note_rerecord(note: &str, json: &str, scope: &str) -> String {
    let w: Wire = match serde_json::from_str(json) {
        Ok(w) => w,
        Err(e) => return format!("error: {e}"),
    };
    let id = match one(note) {
        Ok(id) => id,
        Err(e) => return format!("error: {e}"),
    };
    let n = NewNote { ext: w.ext, sha: w.sha, size: w.size, text: w.text, seconds: w.seconds, recorded_at: w.recorded_at, ..NewNote::default() };
    let path = cave_voice::rerecord_path(id, &n.sha, &n.ext);
    match apply(scope, |doc| cave_voice::rerecord(doc, id, &n).map_err(|e| e.to_string())) {
        Ok(()) => serde_json::json!({ "path": path }).to_string(),
        Err(e) => format!("error: {e}"),
    }
}

/// Moves notes (JSON list of ids) to a station, one undoable edit in `scope`.
#[wasm_bindgen]
pub fn note_move(notes: &str, station: &str, scope: &str) -> String {
    status(ids(notes).and_then(|list| {
        let s = parse_id(station).ok_or("no such station")?;
        apply(scope, |doc| cave_voice::move_to(doc, &list, s).map_err(|e| e.to_string()))
    }))
}

/// Sets a note's title, one undoable edit in `scope`.
#[wasm_bindgen]
pub fn note_set_title(note: &str, text: &str, scope: &str) -> String {
    status(one(note).and_then(|n| apply(scope, |doc| cave_voice::set_title(doc, n, text).map_err(|e| e.to_string()))))
}

/// Sets what a note says as text (the transcript, or a person's correction), one undoable edit in `scope`.
#[wasm_bindgen]
pub fn note_set_text(note: &str, text: &str, scope: &str) -> String {
    status(one(note).and_then(|n| apply(scope, |doc| cave_voice::set_text(doc, n, text).map_err(|e| e.to_string()))))
}

/// Takes notes (JSON list of ids) out of the cave, one undoable edit in `scope`. Their recordings stay in the package.
#[wasm_bindgen]
pub fn note_remove(notes: &str, scope: &str) -> String {
    status(ids(notes).and_then(|list| apply(scope, |doc| cave_voice::remove(doc, &list).map_err(|e| e.to_string()))))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::{Value, json};

    fn open_pitfall() {
        let text = include_str!("../../cave-survey/tests/golden/PitfallCave.json");
        assert!(!crate::open_demo(text).starts_with("error"));
    }

    fn list() -> Vec<Value> {
        serde_json::from_str(&note_list()).unwrap()
    }

    fn sha() -> String {
        "ab".repeat(32)
    }

    /// Two stations whose labels name them (unique in survey order): (id, label) each.
    fn two_stations() -> [(String, String); 2] {
        DOC.with(|d| {
            let slot = d.borrow();
            let doc = slot.as_ref().unwrap();
            let r = Resolver::new(doc);
            let found: Vec<(String, String)> = doc
                .ids_of(cave_doc::Kind::Station)
                .into_iter()
                .filter_map(|id| {
                    let label = doc.entity(id)?.text(cave_doc::Field::StationLabel);
                    (!label.is_empty() && r.by_label(&label) == Some(id)).then(|| (id.to_string(), label))
                })
                .take(2)
                .collect();
            [found[0].clone(), found[1].clone()]
        })
    }

    #[test]
    fn a_note_recorded_at_the_standing_station_is_one_undo_step_in_that_panel() {
        open_pitfall();
        let [(id, label), _] = two_stations();
        let r: Value = serde_json::from_str(&note_add(
            &json!({"ext": "M4A", "sha": sha(), "size": 1234, "station": "", "label": label,
                    "seconds": 41.0, "recorded_at": "2026-12-13T10:00:00Z"})
            .to_string(),
            "notebook",
        ))
        .unwrap();
        let nid = r["id"].as_str().unwrap().to_string();
        assert_eq!(r["path"], format!("audio/{nid}.m4a"));
        let l = list();
        assert_eq!((l.len(), l[0]["station"].clone(), l[0]["waiting"].clone(), l[0]["seconds"].clone()), (1, json!(id), json!(false), json!(41.0)));
        assert!(crate::undo("notebook"));
        assert!(list().is_empty());
    }

    #[test]
    fn a_note_recorded_before_its_station_waits_for_the_label() {
        open_pitfall();
        let out = note_add(&json!({"ext": "webm", "sha": sha(), "size": 10, "station": "", "label": "NEW 99"}).to_string(), "notebook");
        assert!(!out.starts_with("error"), "{out}");
        let l = list();
        assert_eq!((l[0]["station"].clone(), l[0]["waiting"].clone()), (Value::Null, Value::Bool(true)));
        assert_eq!(l[0]["station_label"], "NEW 99");
    }

    #[test]
    fn title_text_move_and_remove_are_undone_in_the_notes_panel() {
        open_pitfall();
        let [(a, _), (b, _)] = two_stations();
        let r: Value = serde_json::from_str(&note_add(&json!({"ext": "m4a", "sha": sha(), "size": 5, "station": a}).to_string(), "notes")).unwrap();
        let nid = r["id"].as_str().unwrap().to_string();
        assert_eq!(note_set_title(&nid, "Bat roost", "notes"), "ok");
        assert_eq!(note_set_text(&nid, "on the ceiling", "notes"), "ok");
        assert_eq!(note_move(&json!([nid]).to_string(), &b, "notes"), "ok");
        assert_eq!(
            (list()[0]["title"].clone(), list()[0]["text"].clone(), list()[0]["station"].clone()),
            (json!("Bat roost"), json!("on the ceiling"), json!(b))
        );
        assert_eq!(note_remove(&json!([nid]).to_string(), "notes"), "ok");
        assert!(list().is_empty());
        assert!(crate::undo("notes"));
        assert_eq!(list()[0]["title"], "Bat roost", "the note comes back whole");
    }

    #[test]
    fn bad_input_is_refused_in_words() {
        open_pitfall();
        let [(a, _), _] = two_stations();
        assert!(note_add(&json!({"ext": "txt", "sha": sha(), "size": 5, "station": a}).to_string(), "notes").starts_with("error"));
        assert!(note_add(&json!({"ext": "m4a", "sha": sha(), "size": 5, "station": "nope"}).to_string(), "notes").starts_with("error"));
        assert!(note_move(r#"["nope"]"#, &a, "notes").starts_with("error"));
        assert!(note_set_title("nope", "x", "notes").starts_with("error"));
        assert!(note_rerecord("nope", &json!({"ext": "m4a", "sha": sha(), "size": 5}).to_string(), "notes").starts_with("error"));
    }

    #[test]
    fn a_note_keeps_its_trip_and_a_rerecord_keeps_the_note() {
        open_pitfall();
        let [(a, _), _] = two_stations();
        let trip = DOC.with(|d| d.borrow().as_ref().unwrap().ids_of(cave_doc::Kind::Trip)[0]).to_string();
        let r: Value = serde_json::from_str(&note_add(&json!({"ext": "m4a", "sha": sha(), "size": 5, "station": a, "trip": trip, "title": "Lead"}).to_string(), "notes")).unwrap();
        let nid = r["id"].as_str().unwrap().to_string();
        assert_eq!(list()[0]["trip"], trip, "the session's trip");
        let first = list()[0]["path"].clone();
        let back: Value = serde_json::from_str(&note_rerecord(&nid, &json!({"ext": "m4a", "sha": "cd".repeat(32), "size": 9, "seconds": 3.0}).to_string(), "notebook")).unwrap();
        assert_eq!(back["path"], format!("audio/{nid}-cdcdcdcd.m4a"));
        assert_eq!((list().len(), list()[0]["path"].clone(), list()[0]["title"].clone()), (1, back["path"].clone(), json!("Lead")));
        assert!(crate::undo("notebook"));
        assert_eq!(list()[0]["path"], first, "undoing the Re-record brings the old recording back");
    }
}
```

- [ ] **Step 2: Wire it and see the tests fail first on the missing dependency.** Add `mod voice;` after `mod photos;` in `crates/cave-wasm/src/lib.rs`. `export PATH=/opt/homebrew/opt/rustup/bin:$PATH && cargo test -p cave-wasm voice::` → `error[E0432]: unresolved import 'cave_voice'`.

- [ ] **Step 3: Add the dependency** `cave-voice = { path = "../cave-voice" }` under `[dependencies]` in `crates/cave-wasm/Cargo.toml` (after `cave-photo`).

- [ ] **Step 4: Run the tests.** Same command → `test result: ok. 5 passed`.

- [ ] **Step 5: Standing checks.**

```bash
export PATH=/opt/homebrew/opt/rustup/bin:$PATH
cargo fmt -p cave-wasm --check
cargo clippy -p cave-wasm --all-targets -- -D warnings
cargo test -p cave-wasm
python3 tools/make_code_index.py
```
Expected: clean; all cave-wasm tests pass; index rewritten.

- [ ] **Step 6: Commit.**

```bash
git add crates/cave-wasm/Cargo.toml crates/cave-wasm/src/lib.rs crates/cave-wasm/src/voice.rs Cargo.lock docs/CODE-INDEX.md
git commit -m "cave-wasm: voice-note doors (list, add with its trip, Re-record, title, text, move, remove)" -m "Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>"
```

---
### Task 6: Engine bindings and the browser-free voice-note rules

**Goal:** The web app can call the voice-note doors (with the `notes` undo scope), and every voice-note rule that needs no browser is in `lib/voice-files.ts` with checks.

**Files:**
- Modify: `apps/web/src/lib/engine.ts` (import list line 3; `Scope` line 60; interfaces after `NewPhoto`; methods after the photos plan's `photoRemove`)
- Modify: `apps/web/src/lib/readonly.ts` (end of `WRITES`; end of `READS`)
- Create: `apps/web/src/lib/voice-files.ts`
- Create: `apps/web/tests/voice.check.ts`
- Modify: `apps/web/package.json` (`test:voice` after `test:photos`; chain)
- Test: `apps/web/tests/voice.check.ts`, `apps/web/tests/readonly.check.ts`

**Acceptance Criteria:**
- [ ] `npm run test:voice` prints `voice ok`.
- [ ] `noteExt('Memo.M4A') === 'm4a'`, `noteExt('blob', 'audio/webm;codecs=opus') === 'webm'`, `noteExt('x.txt') === null`.
- [ ] `isNotePath` accepts `audio/<26-char id>.m4a` and `audio/<id>-<8 hex>.webm`, refuses `audio/interview.m4a` and `audio/../x.m4a`.
- [ ] `clock(41.3) === '0:41'`, `clock(300) === '5:00'`, `clock(null) === ''`; `noteMeta` reads `0:41 · Dec 13`; `noteBy` (the `note-by` slot) is '' until the trips plan fills it; group titles read `A4 · 2 notes` / `A2 · 1 note` / `Waiting for B9 · 1 note`.
- [ ] `recorderType` picks `audio/mp4` (m4a) where it is supported, else WebM/Opus, else null; `pressAction` gives tap and hold behaviour; `downsample` turns 48 kHz into 16 kHz samples.
- [ ] `npm run test:readonly` passes.

**Verify:** `cd apps/web && npm run test:voice && npm run test:readonly` → `voice ok` and the readonly check passes

**Steps:**

- [ ] **Step 1: Write the failing check** `apps/web/tests/voice.check.ts`:

```ts
// Voice notes without a browser (lib/voice-files.ts): which files are recordings, where a note's sound is kept, the clock
// and the words lists show, groups and counts, which type the recorder writes, what a press of the Note button does, the
// level meter and the 16 kHz samples for the on-device transcript.
// Run: npm run test:voice
import { MAX_NOTE_BYTES, MAX_NOTE_SECONDS, MIN_HOLD_MS, clock, downsample, groupNotes, isNotePath, joinPcm, levelOf, noteBy, noteCounts, noteExt, noteFileName, noteMeta, noteMime, noteProblem, noteTitle, parseHoldToTalk, pressAction, recorderType, shortNotePath } from '../src/lib/voice-files.ts';

let bad = 0;
const ok = (c: boolean, m: string) => {
  if (!c) {
    bad++;
    console.log('FAIL', m);
  }
};
const ID = '01J9Z8Q4V6W2X3Y4Z5A6B7C83K';

// files
ok(noteExt('Memo 12.M4A') === 'm4a' && noteExt('a.mp3') === 'mp3' && noteExt('a.webm') === 'webm', 'recording extensions, any case');
ok(noteExt('blob', 'audio/webm;codecs=opus') === 'webm' && noteExt('blob', 'audio/mp4') === 'm4a', 'a recording with no extension goes by its type');
ok(noteExt('notes.txt') === null && noteExt('scan.pdf', 'application/pdf') === null, 'anything else is not a recording');
ok(isNotePath(`audio/${ID}.m4a`) && isNotePath(`audio/${ID}-cdcdcdcd.WEBM`), 'a note path: audio/ + note id (+ a Re-record mark) + recording extension');
ok(!isNotePath('audio/interview.m4a') && !isNotePath(`images/${ID}.m4a`) && !isNotePath(`audio/../${ID}.m4a`), 'any other audio file or an unsafe path is not a note path');
ok(noteFileName(`audio/${ID}.m4a`) === `${ID}.m4a`, 'the name inside audio/');
ok(noteMime(`audio/${ID}.m4a`) === 'audio/mp4' && noteMime(`audio/${ID}.webm`) === 'audio/webm', 'the type a player is told');
ok(MAX_NOTE_BYTES === 25 * 1024 * 1024 && MAX_NOTE_SECONDS === 300, '25 MB, and a recording stops at 5 minutes');
ok(noteProblem('a.m4a', 26 * 1024 * 1024).includes('25 MB') && noteProblem('a.txt', 3).includes('not a recording') && noteProblem('a.m4a', 3) === '', 'what cannot be added says why');

// words
ok(clock(41.3) === '0:41' && clock(59.6) === '0:59' && clock(300) === '5:00' && clock(null) === '', 'the clock: minutes and seconds gone by');
ok(shortNotePath(`audio/${ID}.m4a`) === 'audio/…3K.m4a', 'a missing recording is named short');
const N = { id: 'n1', trip: 't1', title: '', seconds: 41.3, recorded_at: '2026-12-13T15:00:00Z' };
ok(noteTitle(N) === 'Voice note' && noteTitle({ ...N, title: ' Bat roost ' }) === 'Bat roost', 'a note with no title reads Voice note');
ok(noteMeta(N, 'en-US') === '0:41 · Dec 13', `the meta line (got ${noteMeta(N, 'en-US')})`);
ok(noteMeta({ ...N, seconds: null, recorded_at: '' }, 'en-US') === '', 'what is unknown is left out');
ok(noteBy(N) === '', 'the note-by slot is empty until the trips plan (Part E) fills it');

// counts and groups
const L = [
  { station: 'S4', station_label: 'A4', waiting: false },
  { station: 'S4', station_label: 'A4', waiting: false },
  { station: null, station_label: 'B9', waiting: true },
  { station: 'S2', station_label: 'A2', waiting: false },
];
ok(JSON.stringify(noteCounts(L)) === '{"S4":2,"S2":1}', 'counts per station; waiting notes have none');
ok(groupNotes(L).map((g) => g.title).join('|') === 'A4 · 2 notes|Waiting for B9 · 1 note|A2 · 1 note', 'groups in the order given, titled with their counts');

// the recorder
ok(JSON.stringify(recorderType((t) => t === 'audio/mp4' || t === 'audio/webm')) === '{"mime":"audio/mp4","ext":"m4a"}', 'iPhone: m4a');
ok(JSON.stringify(recorderType((t) => t.startsWith('audio/webm'))) === '{"mime":"audio/webm;codecs=opus","ext":"webm"}', 'Android: WebM with Opus');
ok(recorderType(() => false) === null, 'nothing it can record: no recorder');
ok(pressAction(false, 'click', false) === 'start' && pressAction(false, 'click', true) === 'stop', 'tap to start, tap to stop');
ok(pressAction(false, 'down', false) === 'none' && pressAction(false, 'up', true) === 'none', 'in tap mode the press itself does nothing');
ok(pressAction(true, 'down', false) === 'start' && pressAction(true, 'up', true) === 'stop' && pressAction(true, 'click', true) === 'none', 'hold to talk: down starts, up stops');
ok(MIN_HOLD_MS === 600, 'a hold shorter than this is not a note');
ok(parseHoldToTalk('on') && !parseHoldToTalk(null) && !parseHoldToTalk('off'), 'hold to talk is off unless turned on');
ok(levelOf(new Float32Array(128)) === 0 && levelOf(new Float32Array(128).fill(1)) === 1, 'the level meter: silence 0, full scale 1');
const d = downsample(new Float32Array([0.25, 0.25, 0.25, -0.25, -0.25, -0.25]), 48000);
ok(d.length === 2 && d[0] === 8192 && d[1] === -8192, `48 kHz to 16 kHz, averaged (got ${[...d]})`);
ok(downsample(new Float32Array(48000).fill(1), 48000).length === 16000, 'one second is 16000 samples');
ok(downsample(new Float32Array([2, -2]), 16000).join() === '32767,-32767', 'clipped to 16 bits');
ok(joinPcm([new Int16Array([1, 2]), new Int16Array([3])]).join() === '1,2,3', 'the parts joined in order');

if (bad) process.exit(1);
console.log('voice ok');
```

- [ ] **Step 2: Add the script and see it fail.** In `apps/web/package.json` add after the photos plan's `"test:photos"` line: `"test:voice": "node --experimental-strip-types tests/voice.check.ts",` and append ` && npm run test:voice` at the end of the `"test"` chain (just before its closing quote). `cd apps/web && npm run test:voice` → `ERR_MODULE_NOT_FOUND ... voice-files.ts`.

- [ ] **Step 3: Write** `apps/web/src/lib/voice-files.ts`:

```ts
// Voice notes without a browser in them: which files are recordings, where a note's sound is kept, the size rule, the
// clock and the words lists show, grouping and counting notes, the type the recorder writes on this platform, what a
// press of the Note button does (tap or hold), the level meter, and the 16 kHz samples the on-device recognizer is fed.
// `voice.svelte.ts` and `recorder.svelte.ts` do the browser side; the rules that change the cave are in crates/cave-voice.
import { MAX_PAGE_BYTES } from './local-pages.ts';

/** The package folder voice notes are kept in (crates/cave-folder `AUDIO`). */
export const NOTE_DIR = 'audio';
/** The largest recording kept: the same 25 MB as a scan page (crates/cave-voice `MAX_BYTES`). */
export const MAX_NOTE_BYTES = MAX_PAGE_BYTES;
/** A recording stops by itself after this many seconds (Nathan: 5 minutes). */
export const MAX_NOTE_SECONDS = 300;
/** In hold-to-talk, a press shorter than this (ms) is not a note. */
export const MIN_HOLD_MS = 600;
/** The sample rate the on-device recognizer is fed. */
export const SPEECH_RATE = 16000;
/** The recording types a note may be (crates/cave-voice `EXTENSIONS`). */
export const NOTE_EXTS = ['m4a', 'aac', 'mp4', 'caf', 'wav', 'ogg', 'opus', 'webm', '3gp', 'amr', 'mp3', 'flac'] as const;
const BY_TYPE: Record<string, string> = { 'audio/mp4': 'm4a', 'audio/x-m4a': 'm4a', 'audio/m4a': 'm4a', 'audio/aac': 'aac', 'audio/x-caf': 'caf', 'audio/wav': 'wav', 'audio/x-wav': 'wav', 'audio/wave': 'wav', 'audio/ogg': 'ogg', 'audio/opus': 'opus', 'audio/webm': 'webm', 'audio/3gpp': '3gp', 'audio/amr': 'amr', 'audio/mpeg': 'mp3', 'audio/flac': 'flac' };
const MIME: Record<string, string> = { m4a: 'audio/mp4', aac: 'audio/aac', mp4: 'audio/mp4', caf: 'audio/x-caf', wav: 'audio/wav', ogg: 'audio/ogg', opus: 'audio/ogg', webm: 'audio/webm', '3gp': 'audio/3gpp', amr: 'audio/amr', mp3: 'audio/mpeg', flac: 'audio/flac' };

const extOf = (name: string): string => {
  const dot = name.lastIndexOf('.');
  return dot >= 0 ? name.slice(dot + 1).toLowerCase() : '';
};

/** A picked or recorded file's recording extension, from its name, else its type; null when it is not a recording. */
export function noteExt(name: string, type = ''): string | null {
  const ext = extOf(name);
  if ((NOTE_EXTS as readonly string[]).includes(ext)) return ext;
  return BY_TYPE[type.split(';')[0].trim().toLowerCase()] ?? null;
}

/** The type a player is told for a recording at `path`. */
export const noteMime = (path: string): string => MIME[extOf(path)] ?? 'application/octet-stream';

const NOTE_PATH = new RegExp(`^${NOTE_DIR}/[0-7][0-9A-HJKMNP-TV-Z]{25}(-[0-9a-f]{8})?\\.(${NOTE_EXTS.join('|')})$`, 'i');
/** True for a note's recording as the cave names it (`audio/<note id>.<ext>`, or `audio/<note id>-<8 hex>.<ext>` after a Re-record). */
export const isNotePath = (path: string): boolean => NOTE_PATH.test(path);

/** The recording's name inside the `audio/` folder. */
export const noteFileName = (path: string): string => path.slice(path.lastIndexOf('/') + 1);

/** Why a file cannot be added as a voice note, in words, or ''. */
export function noteProblem(name: string, size: number, type = ''): string {
  if (!noteExt(name, type)) return `${name} is not a recording (M4A, AAC, MP3, WAV, Ogg, Opus, WebM or FLAC).`;
  if (size > MAX_NOTE_BYTES) return `${name} is over 25 MB and was not added.`;
  return '';
}

/** Minutes and seconds gone by (`0:41`, `5:00`); '' when unknown. */
export function clock(seconds: number | null): string {
  if (seconds === null || !Number.isFinite(seconds) || seconds < 0) return '';
  const s = Math.floor(seconds);
  return `${Math.floor(s / 60)}:${String(s % 60).padStart(2, '0')}`;
}

/** A recording's path, short, for a missing-file line: `audio/…3K.m4a`. */
export function shortNotePath(path: string): string {
  const name = noteFileName(path);
  const dot = name.lastIndexOf('.');
  return `${NOTE_DIR}/…${name.slice(Math.max(0, (dot < 0 ? name.length : dot) - 2))}`;
}

/** A note's title, or `Voice note` when it has none. */
export const noteTitle = (n: { title: string }): string => n.title.trim() || 'Voice note';

/** The date a note was recorded (`Dec 13`), or '' when unknown. `locale` for tests; the person's own otherwise. */
function noteDate(iso: string, locale?: string): string {
  const t = Date.parse(iso);
  if (!iso || Number.isNaN(t)) return '';
  return new Date(t).toLocaleDateString(locale, { month: 'short', day: 'numeric' });
}

/** What the `note-by` slot shows for a note: who recorded it. Empty in this plan: the trips plan (Part E) makes it the
 *  caver in `NoteBy` (the person using the phone, changeable). Every place that names who recorded a note calls this. */
export function noteBy(_n: { id: string; trip: string | null }): string {
  return '';
}

/** The meta line under a note's title: `0:41 · Dec 13`, then the `note-by` slot when it has something. */
export function noteMeta(n: { id: string; trip: string | null; seconds: number | null; recorded_at: string }, locale?: string): string {
  return [clock(n.seconds), noteDate(n.recorded_at, locale), noteBy(n)].filter(Boolean).join(' · ');
}

/** How many notes each station has (station id to count), for the Map's microphone marks. Waiting notes have none. */
export function noteCounts(list: { station: string | null }[]): Record<string, number> {
  const out: Record<string, number> = {};
  for (const n of list) if (n.station) out[n.station] = (out[n.station] ?? 0) + 1;
  return out;
}

/** Notes grouped for Notebook > Notes and the Notes panel, in the order given (the engine lists them by station in survey order, newest first). */
export function groupNotes<N extends { station: string | null; station_label: string; waiting: boolean }>(list: N[]): { key: string; title: string; notes: N[] }[] {
  const groups = new Map<string, { key: string; title: string; notes: N[] }>();
  for (const n of list) {
    const key = n.station ?? `waiting:${n.station_label}`;
    if (!groups.has(key)) groups.set(key, { key, title: '', notes: [] });
    groups.get(key)!.notes.push(n);
  }
  for (const g of groups.values()) {
    const n = g.notes[0];
    const name = n.station ? n.station_label : n.station_label ? `Waiting for ${n.station_label}` : 'No station';
    g.title = `${name} · ${g.notes.length} note${g.notes.length === 1 ? '' : 's'}`;
  }
  return [...groups.values()];
}

/** The type the recorder writes here (`MediaRecorder.isTypeSupported` passed in): m4a where the platform has it (iPhone, iPad, Safari), else WebM or Ogg with Opus (Android, Chrome). Null when none. */
export function recorderType(supported: (mime: string) => boolean): { mime: string; ext: string } | null {
  const tries: [string, string][] = [['audio/mp4', 'm4a'], ['audio/webm;codecs=opus', 'webm'], ['audio/webm', 'webm'], ['audio/ogg;codecs=opus', 'ogg']];
  for (const [mime, ext] of tries) if (supported(mime)) return { mime, ext };
  return null;
}

/** What one part of a press of the Note button does. Tap mode: a click starts or stops. Hold to talk: the press starts, the release stops. */
export function pressAction(hold: boolean, phase: 'down' | 'up' | 'click', recording: boolean): 'start' | 'stop' | 'none' {
  if (!hold) return phase === 'click' ? (recording ? 'stop' : 'start') : 'none';
  if (phase === 'down') return recording ? 'none' : 'start';
  if (phase === 'up') return recording ? 'stop' : 'none';
  return 'none';
}

/** The stored hold-to-talk switch: off unless turned on. */
export const parseHoldToTalk = (stored: string | null | undefined): boolean => stored === 'on';

/** How loud a block of samples is, 0 to 1, for the level meter. */
export function levelOf(samples: Float32Array): number {
  if (!samples.length) return 0;
  let sum = 0;
  for (const v of samples) sum += v * v;
  return Math.min(1, Math.sqrt(sum / samples.length) * 3);
}

/** Microphone samples (-1 to 1) at `from` Hz as 16-bit samples at `to` Hz (each output the mean of the inputs it covers). */
export function downsample(input: Float32Array, from: number, to = SPEECH_RATE): Int16Array {
  const ratio = from / to;
  const n = Math.floor(input.length / ratio);
  const out = new Int16Array(n);
  for (let i = 0; i < n; i++) {
    const start = Math.min(input.length - 1, Math.floor(i * ratio));
    const end = Math.max(start + 1, Math.min(input.length, Math.floor((i + 1) * ratio)));
    let sum = 0;
    for (let j = start; j < end; j++) sum += input[j];
    const v = Math.max(-1, Math.min(1, sum / (end - start)));
    out[i] = Math.round(v * 32767);
  }
  return out;
}

/** Sample blocks joined in order. */
export function joinPcm(parts: Int16Array[]): Int16Array {
  const out = new Int16Array(parts.reduce((s, p) => s + p.length, 0));
  let at = 0;
  for (const p of parts) {
    out.set(p, at);
    at += p.length;
  }
  return out;
}
```

- [ ] **Step 4: Run.** `cd apps/web && npm run test:voice` → `voice ok`.

- [ ] **Step 5: Engine bindings.** In `apps/web/src/lib/engine.ts`:
  - Line 3: replace `photo_remove } from '../wasm/cave_wasm.js';` (the end of the import list after the photos plan) with `photo_remove, note_list, note_add, note_rerecord, note_move, note_set_title, note_set_text, note_remove } from '../wasm/cave_wasm.js';`.
  - In the `Scope` line, replace `| 'photos';` with `| 'photos' | 'notes';`.
  - After the photos plan's `export interface NewPhoto ...` line add:

```ts
/** One voice note (crates/cave-voice `NoteInfo`). */
export interface VoiceNoteInfo {
  id: string;
  /** Where the recording is in the package: `audio/<id>.<ext>`. */
  path: string;
  /** The station it is at, or null while it waits for one (or its station is gone). */
  station: string | null;
  /** That station's label, or the label it waits for. */
  station_label: string;
  waiting: boolean;
  /** The title ('' when none: shown as "Voice note"). */
  title: string;
  /** What was said, as text: the on-device transcript or a person's correction ('' when none). */
  text: string;
  /** Its length in seconds, or null. */
  seconds: number | null;
  /** The trip it was recorded on, or null. */
  trip: string | null;
  recorded_at: string;
  sha: string;
  size: number;
}
/** What adding a voice note needs (`station`: a station id, or '' to use `label`, the station stood at; `trip`: the session's trip, or '' for the trip that reached the station). */
export interface NewVoiceNote { ext: string; sha: string; size: number; station: string; label: string; trip: string; title: string; text: string; seconds: number | null; recorded_at: string }
```

  - After the photos plan's `photoRemove: ...` method in `rawEngine` add:

```ts
  /** The cave's voice notes, each with its station (or the label it waits for), title, text and length. */
  noteList: (): VoiceNoteInfo[] => JSON.parse(note_list()),
  /** Adds a voice note as one undoable edit in `scope` (the panel it was recorded or added in): its id and where its recording goes, or `error: ...`. */
  noteAdd: (n: NewVoiceNote, scope: Scope): { id: string; path: string } | string => {
    const r = note_add(JSON.stringify(n), scope);
    return r.startsWith('error') ? r : (JSON.parse(r) as { id: string; path: string });
  },
  /** Replaces a note's sound (Re-record), one undoable edit in `scope`: where the new recording goes, or `error: ...`. */
  noteRerecord: (id: string, n: Pick<NewVoiceNote, 'ext' | 'sha' | 'size' | 'text' | 'seconds' | 'recorded_at'>, scope: Scope): { path: string } | string => {
    const r = note_rerecord(id, JSON.stringify(n), scope);
    return r.startsWith('error') ? r : (JSON.parse(r) as { path: string });
  },
  /** Moves voice notes to a station (and out of waiting for a label). */
  noteMove: (ids: string[], station: string, scope: Scope = 'notes'): string => note_move(JSON.stringify(ids), station, scope),
  /** A voice note's title (its Note in the property registry). */
  setNoteTitle: (id: string, text: string, scope: Scope = 'notes'): string => note_set_title(id, text, scope),
  /** What a voice note says as text (the on-device transcript, or a person's correction). */
  setNoteText: (id: string, text: string, scope: Scope = 'notes'): string => note_set_text(id, text, scope),
  /** Takes voice notes out of the cave; their recordings stay in the package, so Undo brings them back whole. */
  noteRemove: (ids: string[], scope: Scope = 'notes'): string => note_remove(JSON.stringify(ids), scope),
```

- [ ] **Step 6: See the readonly audit fail, then classify.** `cd apps/web && npm run test:readonly` → FAIL `engine.noteList must be listed as a read or as a write`. In `apps/web/src/lib/readonly.ts` replace the end of `WRITES` (after the photos plan)

```ts
  'photoRemove',
];
```
with
```ts
  'photoRemove',
  'noteAdd',
  'noteRerecord',
  'noteMove',
  'setNoteTitle',
  'setNoteText',
  'noteRemove',
];
```
and the end of `READS`
```ts
  'photoList',
];
```
with
```ts
  'photoList',
  'noteList',
];
```
Run again → passes.

- [ ] **Step 7: Build the WASM and type-check.** `cd apps/web && npm run build && npx svelte-check` → build succeeds, `0 errors`.

- [ ] **Step 8: Commit.**

```bash
git add apps/web/src/lib/engine.ts apps/web/src/lib/readonly.ts apps/web/src/lib/voice-files.ts apps/web/tests/voice.check.ts apps/web/package.json
git commit -m "web: voice-note engine bindings, notes undo scope, browser-free voice-note rules" -m "Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>"
```

---

### Task 7: The audio store-key kind, server caves and the pages split

**Goal:** The local page store keeps voice notes at `audio/<note id>.<ext>` beside photos and scan pages. This task **defines the `audio` store-key kind** in the photos plan's helpers (the sync plan reuses it). A member's server cave keeps recordings through the scan-file route, and the client keeps them apart from scan pages and photos.

**Files:**
- Modify: `apps/web/src/lib/local-pages.ts` (`PHOTO_KEY`/`LIDAR_KEY` block and `storeKind`, as the photos plan's Task 6 wrote them)
- Modify: `apps/web/tests/localpages.check.ts` (after the photos plan's key-kind checks)
- Modify: `apps/web/src/lib/cave-pages.svelte.ts` (`pages`, `refreshPages`, `putPage`)
- Modify: `apps/server/src/scans.ts` (`TYPES`)
- Modify: `apps/server/tests/scans.test.ts`
- Test: `apps/web/tests/localpages.check.ts`, `apps/server/tests/scans.test.ts`

**Acceptance Criteria:**
- [ ] `storeKind('audio/<id>.m4a') === 'audio'` (any recording extension, with or without the `-<8 hex>` mark); `storeKind('audio/interview.m4a') === 'scan'`.
- [ ] `scanStoreKey('audio/<id>.m4a') === 'scans/audio/<id>.m4a'`; `scanPathOfKey('audio/<id>.m4a') === null`; `scanPathOfKey('scans/audio/<id>.m4a') === 'audio/<id>.m4a'`.
- [ ] The server accepts `audio/<id>.m4a`, `.webm`, `.mp3`, `.wav`; a `.txt` is still `bad-type`.
- [ ] `pages.notes` holds the server's recordings; neither `pages.list` (scans) nor `pages.photos` contains them; `putPage` of an audio path updates `pages.notes`.
- [ ] `npm run test:localpages` passes; `cd apps/server && npm test` passes; `npx svelte-check` 0 errors.

**Verify:** `cd apps/web && npm run test:localpages && cd ../server && node --test tests/scans.test.ts` → both pass

**Steps:**

- [ ] **Step 1: Failing checks.** In `apps/web/tests/localpages.check.ts`, after the photos plan's key-kind checks (they define `PID`), add:

```ts
// voice notes (spec Part F): audio/ + note id (+ a Re-record mark) + a recording extension
ok(storeKind(`audio/${PID}.m4a`) === 'audio' && storeKind(`audio/${PID}.WEBM`) === 'audio' && storeKind(`audio/${PID}-cdcdcdcd.mp3`) === 'audio', 'audio/ + note id + a recording extension is a voice note');
ok(storeKind('audio/interview.m4a') === 'scan' && storeKind(`audio/${PID}.txt`) === 'scan', 'any other audio/ name is a scan page');
ok(scanStoreKey(`audio/${PID}.m4a`) === `scans/audio/${PID}.m4a` && scanPathOfKey(`audio/${PID}.m4a`) === null && scanPathOfKey(`scans/audio/${PID}.m4a`) === `audio/${PID}.m4a`, 'a scan page shaped like a voice note goes under scans/; a voice note is not a scan page');
```

In `apps/server/tests/scans.test.ts` append:

```ts
test('a voice note recording is kept beside the scans', () => {
  for (const ext of ['m4a', 'webm', 'mp3', 'wav', 'ogg', 'aac', 'flac']) assert.equal(scanPath(`audio/01J9Z8Q4V6W2X3Y4Z5A6B7C83K.${ext}`), `audio/01J9Z8Q4V6W2X3Y4Z5A6B7C83K.${ext}`);
  assert.throws(() => scanPath('audio/notes.txt'), /bad-type/);
});
```

`cd apps/web && npm run test:localpages` → `FAIL audio/ + note id + a recording extension is a voice note`. `cd apps/server && node --test tests/scans.test.ts` → FAIL (`bad-type` for `.m4a`).

- [ ] **Step 2: The store-key kind.** In `apps/web/src/lib/local-pages.ts`, after the photos plan's `LIDAR_KEY` line add:

```ts
/** A voice note (crates/cave-voice): `audio/` + its 26-character note id (+ `-<8 hex>` after a Re-record) + the recording's extension. */
const AUDIO_KEY = /^audio\/[0-7][0-9A-HJKMNP-TV-Z]{25}(-[0-9a-f]{8})?\.(m4a|aac|mp4|caf|wav|ogg|opus|webm|3gp|amr|mp3|flac)$/i;
```

and replace the photos plan's `storeKind` with:

```ts
/**
 * What a store key holds, by its shape: `images/<photo id>.<ext>` is a station photo (crates/cave-photo), `lidar/<shot
 * id>.cvcap` a LiDAR shot (crates/cave-lidar), `audio/<note id>.<ext>` a voice note (crates/cave-voice), anything else a
 * scan page (kept at its path inside `scans/`).
 */
export function storeKind(key: string): 'photo' | 'lidar' | 'audio' | 'scan' {
  if (PHOTO_KEY.test(key)) return 'photo';
  if (LIDAR_KEY.test(key)) return 'lidar';
  if (AUDIO_KEY.test(key)) return 'audio';
  return 'scan';
}
```

(`scanStoreKey` and `scanPathOfKey` test `!== 'scan'`, so they cover voice notes as they are.) In `planAdd`'s cap message replace `of scans and photos in this browser` with `of scans, photos and voice notes in this browser`, and in the photos plan's check `/scans and photos/` becomes `/scans, photos and voice notes/` (edit that line of `localpages.check.ts`). Run `npm run test:localpages` → passes.

- [ ] **Step 3: Server.** In `apps/server/src/scans.ts` replace the `TYPES` line (the photos plan's) with:

```ts
const TYPES: Record<string, string> = { png: 'image/png', jpg: 'image/jpeg', jpeg: 'image/jpeg', webp: 'image/webp', gif: 'image/gif', tif: 'image/tiff', tiff: 'image/tiff', pdf: 'application/pdf', heic: 'image/heic', heif: 'image/heif', m4a: 'audio/mp4', aac: 'audio/aac', mp4: 'audio/mp4', caf: 'audio/x-caf', wav: 'audio/wav', ogg: 'audio/ogg', opus: 'audio/ogg', webm: 'audio/webm', '3gp': 'audio/3gpp', amr: 'audio/amr', mp3: 'audio/mpeg', flac: 'audio/flac' };
```
and its doc comment to `/** The kinds of file a page, a station photo or a voice note can be, by extension. */`. `cd apps/server && node --test tests/scans.test.ts && npm test` → all pass.

- [ ] **Step 4: The pages split.** In `apps/web/src/lib/cave-pages.svelte.ts`:
  - Import `isNotePath` from `./voice-files`.
  - In `pages`, after the photos plan's `photos: [] as CavePage[],` add `/** The cave's voice-note recordings on the server (files at `audio/<id>.<ext>`), by path. */ notes: [] as CavePage[],`.
  - In `refreshPages`, in the `if (!cave)` branch add `pages.notes = [];`, and replace the photos plan's two lines

```ts
    pages.list = got.scans.filter((s) => !isPhotoPath(s.path)); // photos share the route, never the Scans list
    pages.photos = got.scans.filter((s) => isPhotoPath(s.path));
```
with
```ts
    pages.list = got.scans.filter((s) => !isPhotoPath(s.path) && !isNotePath(s.path)); // photos and voice notes share the route, never the Scans list
    pages.photos = got.scans.filter((s) => isPhotoPath(s.path));
    pages.notes = got.scans.filter((s) => isNotePath(s.path));
```
  - In `putPage`, replace `pages.photos = [...pages.photos.filter((p) => p.path !== got.scan.path), got.scan];` with

```ts
      if (isNotePath(got.scan.path)) pages.notes = [...pages.notes.filter((p) => p.path !== got.scan.path), got.scan];
      else pages.photos = [...pages.photos.filter((p) => p.path !== got.scan.path), got.scan];
```
  and its doc comment to `/** Keeps one file with the open cave on the server at `path` (a photo under `images/`, a voice note under `audio/`). The kept page, or null. */`.

- [ ] **Step 5: Checks.** `cd apps/web && npm run test:localpages && npm run test:scanroot && npm run test:photos && npx svelte-check` → pass, `0 errors`.

- [ ] **Step 6: Commit.**

```bash
git add apps/web/src/lib/local-pages.ts apps/web/tests/localpages.check.ts apps/web/src/lib/cave-pages.svelte.ts apps/server/src/scans.ts apps/server/tests/scans.test.ts
git commit -m "web, server: the audio store-key kind; voice notes kept beside scans and photos" -m "Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>"
```

---

### Task 8: Desktop audio file commands

**Goal:** The desktop app writes a recording into `<cave>/audio/` (never replacing a different file) and reads it back. These are the commands the sync plan's `write_package` reuses: `files::write_audio` / `files::read_audio`, Tauri `write_audio` / `read_audio`, web `writeAudioNative` / `readAudioNative`.

**Files:**
- Modify: `apps/desktop/src-tauri/src/files.rs` (after the photos plan's `PHOTO_EXTENSIONS`, `photo_file`, `read_photo`, `write_photo`; tests)
- Modify: `apps/desktop/src-tauri/src/lib.rs` (commands after the photos plan's `read_photo`; `generate_handler!`)
- Modify: `apps/web/src/lib/desktop.ts` (after the photos plan's `readPhotoNative`)
- Modify: `apps/web/src/lib/cavefolder.svelte.ts` (after the photos plan's `homeImagesPath`)
- Test: `apps/desktop/src-tauri/src/files.rs`

**Acceptance Criteria:**
- [ ] `write_audio(audio, "<id>.m4a", …)` writes and `read_audio` reads it back; a `.txt` and a path out of the folder are refused; a second different file at the same name is written beside it, never over it.
- [ ] A missing `audio/` inside an existing cave folder is made; a cave folder that is not there is never made.
- [ ] `read(audio, "<id>.m4a")` (the scans reader) refuses a recording.
- [ ] `cargo test` and `cargo clippy --all-targets -- -D warnings` in `apps/desktop/src-tauri` pass; `npx svelte-check` 0 errors.

**Verify:** `cd apps/desktop/src-tauri && cargo test files:: && cargo clippy --all-targets -- -D warnings` → tests pass, no warnings

**Steps:**

- [ ] **Step 1: Failing test.** In the `tests` module of `apps/desktop/src-tauri/src/files.rs` add:

```rust
    #[test]
    fn writes_and_reads_a_voice_note_in_audio() {
        let cave = tree("voice");
        let audio = cave.join("audio");
        let name = "01J9Z8Q4V6W2X3Y4Z5A6B7C83K.m4a";
        assert_eq!(write_audio(&audio, name, b"m4a").unwrap(), name);
        assert_eq!(read_audio(&audio, name).unwrap(), b"m4a");
        assert_eq!(write_audio(&audio, name, b"m4a").unwrap(), name, "the same bytes: left as they are");
        assert_ne!(write_audio(&audio, name, b"other").unwrap(), name, "a different file never replaces it");
        assert!(write_audio(&audio, "notes.txt", b"x").is_err(), "not a recording");
        assert!(write_audio(&audio, "../out.m4a", b"x").is_err(), "outside the folder");
        assert!(write_audio(&cave.join("gone/audio"), "a.m4a", b"x").is_err(), "a cave folder that is not there is never made");
        assert!(!cave.join("gone").exists());
        assert!(read(&audio, name).is_err(), "a recording is not a scan page");
        let _ = fs::remove_dir_all(cave);
    }
```

`cd apps/desktop/src-tauri && cargo test files::` → compile error `cannot find function 'write_audio'`.

- [ ] **Step 2: Implement in `files.rs`.** After the photos plan's `PHOTO_EXTENSIONS` constant add:

```rust
/// Voice notes a cave keeps in its `audio/` folder: what phones record, and audio files added on the desktop.
const AUDIO_EXTENSIONS: &[&str] = &[
    "m4a", "aac", "mp4", "caf", "wav", "ogg", "opus", "webm", "3gp", "amr", "mp3", "flac",
];
```

after `fn photo_file` add:

```rust
fn audio_file(name: &str) -> bool {
    has_extension(name, AUDIO_EXTENSIONS)
}
```

and after `pub fn write_photo` add:

```rust
/// One voice note's recording, from a cave's `audio/` folder.
pub fn read_audio(root: &Path, rel: &str) -> io::Result<Vec<u8>> {
    read_checked(root, rel, audio_file, "recording")
}

/// Writes a voice note's recording into a cave's `audio/` folder `root`, never replacing anything (as `write_checked`).
/// `audio/` is made when the cave folder holding it exists (a cave made before it had one); a cave folder that is not
/// there is never made.
pub fn write_audio(root: &Path, rel: &str, bytes: &[u8]) -> io::Result<String> {
    if !root.exists() && root.parent().is_some_and(Path::is_dir) {
        fs::create_dir(root)?;
    }
    write_checked(root, rel, bytes, audio_file, "recording")
}
```

- [ ] **Step 3: Commands.** In `apps/desktop/src-tauri/src/lib.rs`, after the photos plan's `fn read_photo` add:

```rust
/// Writes a voice note's recording into a cave's `audio/` folder (bytes in the body; `x-root`, the folder, and
/// `x-rel`, the recording's name in it, in headers). Never replaces anything. Gives back the name it is at.
#[tauri::command]
fn write_audio(request: Request) -> Result<String, String> {
    let root = header(&request, "x-root")?;
    let rel = header(&request, "x-rel")?;
    files::write_audio(&PathBuf::from(root), &rel, body(&request)?).map_err(|e| e.to_string())
}

/// One voice note's recording, straight from a cave's `audio/` folder (never from outside it).
#[tauri::command]
async fn read_audio(root: String, rel: String) -> Result<Response, String> {
    files::read_audio(&PathBuf::from(root), &rel).map(Response::new).map_err(|e| e.to_string())
}
```

and in `tauri::generate_handler![` add `write_audio,` and `read_audio,` after `read_photo,`.

- [ ] **Step 4: Web side.** In `apps/web/src/lib/desktop.ts` after `readPhotoNative` add:

```ts
/** Writes a voice note's recording into a cave's `audio/` folder (never replacing a different file). Gives back its name there. */
export const writeAudioNative = (root: string, rel: string, bytes: Uint8Array): Promise<string> => send('write_audio', bytes, { 'x-root': root, 'x-rel': rel });

/** A voice note's recording, straight from a cave's `audio/` folder. */
export const readAudioNative = (root: string, rel: string): Promise<ArrayBuffer> => call('read_audio', { root, rel });
```

In `apps/web/src/lib/cavefolder.svelte.ts` import `NOTE_DIR` from `./voice-files` and after `homeImagesPath` add:

```ts
/** The real path of the cave's `audio/` (desktop app: its voice notes), or '' for a browser folder. */
export const homeAudioPath = (home: Home): string => (home.kind === 'path' ? join(home.path, NOTE_DIR) : '');
```

- [ ] **Step 5: Checks (desktop rule: both desktop commands too).**

```bash
cd apps/desktop/src-tauri && cargo test && cargo clippy --all-targets -- -D warnings
cd ../../web && npx svelte-check
cd ../desktop && npm run build:debug
```
Expected: tests pass, clippy clean, `0 errors`, the `.app` builds (the updater-signing step may fail without `TAURI_SIGNING_PRIVATE_KEY`; the `.app` is built by then).

- [ ] **Step 6: Commit.**

```bash
git add apps/desktop/src-tauri/src/files.rs apps/desktop/src-tauri/src/lib.rs apps/web/src/lib/desktop.ts apps/web/src/lib/cavefolder.svelte.ts
git commit -m "desktop: write and read voice-note recordings in the cave folder's audio/" -m "Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>"
```

---
### Task 9: On-device speech to text (Tauri plugin and app commands)

**Goal:** The apps can turn a note's (or a clip's) sound into text on the device itself, and nothing else can: an iPhone or iPad whose Speech framework supports on-device recognition (`requiresOnDeviceRecognition = true`), an Android 13+ phone with an on-device recognizer, and a Mac whose Speech framework supports on-device recognition (called from Rust through objc2). The page asks `speech_available`, sends 16 kHz samples to `speech_transcribe`, and reads the text so far from `speech_progress`. The sound goes into a file in the app's cache for the recognizer and is deleted after; it never leaves the device. On Windows, Linux, in the plain browser and on unsupported phones and Macs `speech_available` is false.

**Files:**
- Create: `apps/desktop/src-tauri/plugins/tauri-plugin-speech-local/Cargo.toml`, `build.rs`, `.gitignore`, `src/lib.rs`
- Create: `apps/desktop/src-tauri/plugins/tauri-plugin-speech-local/ios/Package.swift`, `ios/Sources/SpeechLocalPlugin.swift`
- Create: `apps/desktop/src-tauri/plugins/tauri-plugin-speech-local/android/build.gradle.kts`, `android/settings.gradle`, `android/consumer-rules.pro`, `android/src/main/AndroidManifest.xml`, `android/src/main/java/SpeechLocalPlugin.kt`
- Create: `apps/desktop/src-tauri/src/speech.rs`
- Modify: `apps/desktop/src-tauri/Cargo.toml` (dependency after `tauri-plugin-capture-link`; three crates in the `cfg(target_os = "macos")` section after `objc2`)
- Modify: `apps/desktop/src-tauri/Info.plist` (macOS usage string)
- Modify: `apps/desktop/src-tauri/src/lib.rs` (`mod speech;` after `mod files;`; `.plugin(tauri_plugin_speech_local::init())` after the capture-link plugin; handler entries)
- Modify: `apps/desktop/src-tauri/Info.ios.plist` (two usage strings)
- Modify: `apps/desktop/src-tauri/gen/android/app/src/main/AndroidManifest.xml` (two permissions)
- Modify: `apps/web/src/lib/desktop.ts` (three doors)
- Test: `apps/desktop/src-tauri/src/speech.rs` (`mod tests`), `apps/desktop/src-tauri/plugins/tauri-plugin-speech-local/src/lib.rs` (`mod tests`)

**Acceptance Criteria:**
- [ ] `wav(pcm, 16000)` is a 44-byte RIFF/WAVE header (PCM, mono, 16 kHz, 16-bit) followed by the samples.
- [ ] `check_pcm` refuses half a sample, nothing, a rate outside 8–48 kHz and more than a little over five minutes at 16 kHz.
- [ ] Off iOS and Android the plugin's `available()` is false and `transcribe` fails with `NOT_HERE`.
- [ ] The Swift side sets `requiresOnDeviceRecognition = true` and only reports available when `supportsOnDeviceRecognition`; the Kotlin side only on API 33+ with `isOnDeviceRecognitionAvailable`, feeding the file through `EXTRA_AUDIO_SOURCE` in a segmented session.
- [ ] On macOS, `speech_available` is true only when speech recognition is not refused and `SFSpeechRecognizer.supportsOnDeviceRecognition && isAvailable`; `speech_transcribe` reads the WAV with `setRequiresOnDeviceRecognition(true)` and `speech_progress` gives the text so far. On Windows and Linux `speech_available` is false.
- [ ] The iOS app has `NSMicrophoneUsageDescription` and `NSSpeechRecognitionUsageDescription`; the macOS app has `NSSpeechRecognitionUsageDescription`; the Android app declares `RECORD_AUDIO` and `MODIFY_AUDIO_SETTINGS`.
- [ ] `cargo test`, `cargo test -p tauri-plugin-speech-local` and `cargo clippy --all-targets -- -D warnings` in `apps/desktop/src-tauri` pass; the desktop `.app` builds; `npx svelte-check` 0 errors.

**Verify:** `cd apps/desktop/src-tauri && cargo test speech:: && cargo test -p tauri-plugin-speech-local && cargo clippy --all-targets -- -D warnings` → tests pass, no warnings

**Steps:**

- [ ] **Step 1: The app module's tests first.** Create `apps/desktop/src-tauri/src/speech.rs` with only its header and tests:

```rust
//! On-device speech to text (filled in by Step 3).

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_wav_holds_the_samples_behind_a_44_byte_header() {
        let pcm = [1u8, 0, 255, 127];
        let w = wav(&pcm, 16_000);
        let n = |at: usize| u32::from_le_bytes(w[at..at + 4].try_into().unwrap());
        let h = |at: usize| u16::from_le_bytes(w[at..at + 2].try_into().unwrap());
        assert_eq!(w.len(), 48);
        assert_eq!((&w[0..4], n(4), &w[8..16]), (&b"RIFF"[..], 40, &b"WAVEfmt "[..]));
        assert_eq!((n(16), h(20), h(22), n(24), n(28), h(32), h(34)), (16, 1, 1, 16_000, 32_000, 2, 16));
        assert_eq!((&w[36..40], n(40)), (&b"data"[..], 4));
        assert_eq!(&w[44..], &pcm);
    }

    #[test]
    fn samples_are_checked_before_anything_is_written() {
        assert!(check_pcm(&[0; 32_000], 16_000).is_ok());
        assert!(check_pcm(&[0; 3], 16_000).is_err(), "half a sample");
        assert!(check_pcm(&[], 16_000).is_err(), "nothing said");
        assert!(check_pcm(&[0; 4], 4_000).is_err(), "a rate no recognizer takes");
        assert!(check_pcm(&vec![0; MAX_PCM_BYTES + 2], 16_000).is_err(), "longer than a note");
    }
}
```

Add `mod speech;` after `mod files;` in `src/lib.rs`. `cd apps/desktop/src-tauri && cargo test speech::` → compile errors: `cannot find function 'wav'`, `check_pcm`, `MAX_PCM_BYTES`.

- [ ] **Step 2: The plugin crate.** Create `apps/desktop/src-tauri/plugins/tauri-plugin-speech-local/Cargo.toml`:

```toml
[package]
name = "tauri-plugin-speech-local"
version = "0.0.1"
edition = "2024"
publish = false
links = "tauri-plugin-speech-local"
description = "CaveCAD on iPhone, iPad and Android: turns a voice note's sound into text on the device itself (never sent anywhere). Unavailable everywhere else."

[dependencies]
tauri = "2"
serde = { version = "1", features = ["derive"] }
serde_json = "1"

[build-dependencies]
tauri-plugin = { version = "2", features = ["build"] }
```

`build.rs`:

```rust
fn main() {
    tauri_plugin::Builder::new(&[]).ios_path("ios").android_path("android").build();
}
```

`.gitignore`:

```
/.tauri
/ios/.build
/ios/.swiftpm
/android/.tauri
/android/build
/permissions/autogenerated
/target
```

`src/lib.rs`:

```rust
//! On-device speech to text for CaveCAD's voice notes: on iPhone and iPad through the Speech framework with on-device
//! recognition REQUIRED, on Android 13 and later through the on-device recognizer fed from a file. The sound is read from
//! a file the app wrote in its own cache; nothing is sent off the device.
//!
//! The Swift side is `ios/Sources/SpeechLocalPlugin.swift`, the Kotlin side `android/src/main/java/SpeechLocalPlugin.kt`.
//! There are no JS commands: the app's own commands (`src/speech.rs`) call [`SpeechLocal`] (from `app.state()`).
//! Everywhere else `available` is false and every other call fails with [`NOT_HERE`], so the desktop builds and the page
//! show nothing about a transcript.

use serde::Deserialize;
use serde::de::DeserializeOwned;
use serde_json::json;
use tauri::plugin::{Builder, TauriPlugin};
use tauri::{Manager, Runtime};

#[cfg(target_os = "ios")]
tauri::ios_plugin_binding!(init_plugin_speech_local);

/// The error every call gives where on-device recognition is not built in.
pub const NOT_HERE: &str = "on-device speech recognition is not available here";

#[derive(Deserialize)]
struct Available {
    available: bool,
}

#[derive(Deserialize)]
struct Text {
    #[serde(default)]
    text: Option<String>,
}

/// The plugin's handle, kept in the app's state.
pub struct SpeechLocal<R: Runtime>(#[allow(dead_code)] Option<tauri::plugin::PluginHandle<R>>);

impl<R: Runtime> SpeechLocal<R> {
    /// True when this device can turn speech into text on the device itself (and the person has not refused it).
    /// Blocks: never call it on the main thread.
    pub fn available(&self) -> bool {
        self.call::<Available>("available", json!({})).map(|a| a.available).unwrap_or(false)
    }

    /// The text of the sound in the file at `path` (a 16-bit mono WAV, or with `raw` the bare samples), at `rate` Hz;
    /// `None` when nothing was recognised. Blocks until the recognizer is done: never call it on the main thread.
    pub fn transcribe(&self, path: &str, rate: u32, raw: bool) -> Result<Option<String>, String> {
        self.call::<Text>("transcribe", json!({ "path": path, "rate": rate, "raw": raw }))
            .map(|t| t.text.filter(|s| !s.trim().is_empty()))
    }

    /// The text so far of the transcript being made ('' when none).
    pub fn progress(&self) -> String {
        self.call::<Text>("progress", json!({})).ok().and_then(|t| t.text).unwrap_or_default()
    }

    fn call<T: DeserializeOwned>(&self, cmd: &str, args: serde_json::Value) -> Result<T, String> {
        match &self.0 {
            #[cfg(any(target_os = "ios", target_os = "android"))]
            Some(h) => h.run_mobile_plugin(cmd, args).map_err(|e| e.to_string()),
            #[cfg(not(any(target_os = "ios", target_os = "android")))]
            Some(_) => {
                let _ = (cmd, args);
                Err(NOT_HERE.into())
            }
            None => {
                let _ = (cmd, args);
                Err(NOT_HERE.into())
            }
        }
    }
}

/// The plugin: registers the Swift side on iOS and the Kotlin side on Android, and puts a [`SpeechLocal`] in the app's
/// state.
pub fn init<R: Runtime>() -> TauriPlugin<R> {
    Builder::new("speech-local")
        .setup(|app, _api| {
            #[cfg(target_os = "ios")]
            let h = Some(_api.register_ios_plugin(init_plugin_speech_local)?);
            #[cfg(target_os = "android")]
            let h = Some(_api.register_android_plugin("app.cavecad.speech", "SpeechLocalPlugin")?);
            #[cfg(not(any(target_os = "ios", target_os = "android")))]
            let h = None;
            app.manage(SpeechLocal::<R>(h));
            Ok(())
        })
        .build()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn off_the_phones_nothing_is_offered() {
        let s: SpeechLocal<tauri::Wry> = SpeechLocal(None);
        assert!(!s.available());
        assert_eq!(s.transcribe("/tmp/x.wav", 16_000, false).unwrap_err(), NOT_HERE);
        assert_eq!(s.progress(), "");
    }
}
```

`ios/Package.swift`:

```swift
// swift-tools-version:5.5
import PackageDescription

let package = Package(
  name: "tauri-plugin-speech-local",
  platforms: [
    .iOS(.v15)
  ],
  products: [
    .library(
      name: "tauri-plugin-speech-local",
      type: .static,
      targets: ["tauri-plugin-speech-local"])
  ],
  dependencies: [
    .package(name: "Tauri", path: "../.tauri/tauri-api")
  ],
  targets: [
    .target(
      name: "tauri-plugin-speech-local",
      dependencies: [
        .byName(name: "Tauri")
      ],
      path: "Sources")
  ]
)
```

`ios/Sources/SpeechLocalPlugin.swift`:

```swift
// On-device speech to text for CaveCAD's voice notes (iPhone and iPad). The app writes a note's sound as a 16-bit mono
// WAV in its cache and asks for its text; the Speech framework reads it with on-device recognition REQUIRED, so the sound
// never leaves the device. Where the device cannot recognise on the device, or the person refused speech recognition,
// `available` is false and the app shows nothing about a transcript.

import Foundation
import Speech
import Tauri

struct TranscribeArgs: Decodable {
  let path: String
  let rate: Double
  let raw: Bool
}

class SpeechLocalPlugin: Plugin {
  private let lock = NSLock()
  private var partial = ""
  private var task: SFSpeechRecognitionTask?

  private func said(_ text: String) {
    lock.lock()
    partial = text
    lock.unlock()
  }

  private func soFar() -> String {
    lock.lock()
    defer { lock.unlock() }
    return partial
  }

  /// The recogniser for the device's language, only when it can work on the device itself.
  private func recognizer() -> SFSpeechRecognizer? {
    guard let r = SFSpeechRecognizer(locale: Locale.current) ?? SFSpeechRecognizer(),
      r.supportsOnDeviceRecognition, r.isAvailable
    else { return nil }
    return r
  }

  @objc public func available(_ invoke: Invoke) {
    let status = SFSpeechRecognizer.authorizationStatus()
    invoke.resolve(["available": recognizer() != nil && status != .denied && status != .restricted])
  }

  @objc public func progress(_ invoke: Invoke) {
    invoke.resolve(["text": soFar()])
  }

  @objc public func transcribe(_ invoke: Invoke) throws {
    let a = try invoke.parseArgs(TranscribeArgs.self)
    said("")
    SFSpeechRecognizer.requestAuthorization { status in
      DispatchQueue.main.async {
        guard status == .authorized, !a.raw, let r = self.recognizer() else {
          invoke.resolve([:])
          return
        }
        let req = SFSpeechURLRecognitionRequest(url: URL(fileURLWithPath: a.path))
        req.requiresOnDeviceRecognition = true  // never sent to a server
        req.shouldReportPartialResults = true
        if #available(iOS 16, *) { req.addsPunctuation = true }
        var finished = false
        self.task?.cancel()
        self.task = r.recognitionTask(with: req) { result, error in
          if finished { return }
          if let result = result {
            self.said(result.bestTranscription.formattedString)
            if !result.isFinal { return }
          } else if error == nil {
            return
          }
          finished = true
          self.task = nil
          let t = self.soFar()
          invoke.resolve(t.isEmpty ? [:] : ["text": t])
        }
      }
    }
  }
}

@_cdecl("init_plugin_speech_local")
func initPlugin() -> Plugin {
  return SpeechLocalPlugin()
}
```

`android/build.gradle.kts`:

```kotlin
import org.jetbrains.kotlin.gradle.dsl.JvmTarget

plugins {
    id("com.android.library")
    id("org.jetbrains.kotlin.android")
}

android {
    namespace = "app.cavecad.speech"
    compileSdk = 36

    defaultConfig {
        minSdk = 24
        consumerProguardFiles("consumer-rules.pro")
    }

    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_1_8
        targetCompatibility = JavaVersion.VERSION_1_8
    }
}

kotlin {
    compilerOptions {
        jvmTarget = JvmTarget.JVM_1_8
    }
}

dependencies {
    implementation("androidx.core:core-ktx:1.9.0")
    implementation("com.fasterxml.jackson.core:jackson-databind:2.15.3")
    implementation(project(":tauri-android"))
}
```

`android/settings.gradle`:

```
include ':tauri-android'
project(':tauri-android').projectDir = new File('./.tauri/tauri-api')
```

`android/consumer-rules.pro`:

```
# Nothing to keep: the plugin class is reached through Tauri's annotations.
```

`android/src/main/AndroidManifest.xml`:

```xml
<?xml version="1.0" encoding="utf-8"?>
<manifest xmlns:android="http://schemas.android.com/apk/res/android">
    <!-- Android 11+: the recognition service must be visible to ask whether it can work on the device. -->
    <queries>
        <intent>
            <action android:name="android.speech.RecognitionService" />
        </intent>
    </queries>
</manifest>
```

`android/src/main/java/SpeechLocalPlugin.kt`:

```kotlin
// On-device speech to text for CaveCAD's voice notes (Android 13 and later). The app writes a note's sound as bare
// 16-bit mono samples in its cache; the on-device recognizer (createOnDeviceSpeechRecognizer) reads that file through
// EXTRA_AUDIO_SOURCE in a segmented session, so a long note is read to its end and the sound never leaves the phone.
// Older Android cannot feed a recognizer a file (the web view already holds the microphone), so there `available` is
// false and the app shows nothing about a transcript.
package app.cavecad.speech

import android.app.Activity
import android.content.Intent
import android.media.AudioFormat
import android.os.Build
import android.os.Bundle
import android.os.Handler
import android.os.ParcelFileDescriptor
import android.speech.RecognitionListener
import android.speech.RecognizerIntent
import android.speech.SpeechRecognizer
import androidx.annotation.RequiresApi
import app.tauri.annotation.Command
import app.tauri.annotation.InvokeArg
import app.tauri.annotation.TauriPlugin
import app.tauri.plugin.Invoke
import app.tauri.plugin.JSObject
import app.tauri.plugin.Plugin
import java.io.File

@InvokeArg
class TranscribeArgs {
  lateinit var path: String
  var rate: Int = 16000
  var raw: Boolean = true
}

@TauriPlugin
class SpeechLocalPlugin(private val activity: Activity) : Plugin(activity) {
  @Volatile private var partial = ""
  private var recognizer: SpeechRecognizer? = null

  private fun text(t: String?): JSObject {
    val o = JSObject()
    if (t != null) o.put("text", t)
    return o
  }

  @Command
  fun available(invoke: Invoke) {
    val o = JSObject()
    o.put("available", Build.VERSION.SDK_INT >= 33 && SpeechRecognizer.isOnDeviceRecognitionAvailable(activity))
    invoke.resolve(o)
  }

  @Command
  fun progress(invoke: Invoke) {
    invoke.resolve(text(partial))
  }

  @Command
  fun transcribe(invoke: Invoke) {
    val a = invoke.parseArgs(TranscribeArgs::class.java)
    if (Build.VERSION.SDK_INT < 33 || !a.raw || !SpeechRecognizer.isOnDeviceRecognitionAvailable(activity)) {
      invoke.resolve(text(null))
      return
    }
    activity.runOnUiThread { start(invoke, a) }
  }

  @RequiresApi(33)
  private fun start(invoke: Invoke, a: TranscribeArgs) {
    val file = File(a.path)
    val pfd = try {
      ParcelFileDescriptor.open(file, ParcelFileDescriptor.MODE_READ_ONLY)
    } catch (e: Exception) {
      invoke.resolve(text(null))
      return
    }
    recognizer?.destroy()
    val r = SpeechRecognizer.createOnDeviceSpeechRecognizer(activity)
    recognizer = r
    partial = ""
    val said = StringBuilder()
    var done = false
    val timer = Handler(activity.mainLooper)
    fun finish() {
      if (done) return
      done = true
      timer.removeCallbacksAndMessages(null)
      r.destroy()
      if (recognizer === r) recognizer = null
      try { pfd.close() } catch (_: Exception) {}
      val t = said.toString().trim().ifEmpty { partial.trim() }
      invoke.resolve(text(t.ifEmpty { null }))
    }
    fun first(b: Bundle?): String = b?.getStringArrayList(SpeechRecognizer.RESULTS_RECOGNITION)?.firstOrNull().orEmpty()
    r.setRecognitionListener(object : RecognitionListener {
      override fun onReadyForSpeech(params: Bundle?) {}
      override fun onBeginningOfSpeech() {}
      override fun onRmsChanged(rmsdB: Float) {}
      override fun onBufferReceived(buffer: ByteArray?) {}
      override fun onEndOfSpeech() {}
      override fun onEvent(eventType: Int, params: Bundle?) {}
      override fun onPartialResults(partialResults: Bundle?) {
        val p = first(partialResults)
        if (p.isNotEmpty()) partial = "$said $p".trim()
      }
      override fun onSegmentResults(segmentResults: Bundle) {
        val s = first(segmentResults)
        if (s.isNotEmpty()) said.append(' ').append(s)
        partial = said.toString().trim()
      }
      override fun onEndOfSegmentedSession() = finish()
      override fun onResults(results: Bundle?) {
        val s = first(results)
        if (s.isNotEmpty()) said.append(' ').append(s)
        finish()
      }
      override fun onError(error: Int) = finish()
    })
    val intent = Intent(RecognizerIntent.ACTION_RECOGNIZE_SPEECH).apply {
      putExtra(RecognizerIntent.EXTRA_LANGUAGE_MODEL, RecognizerIntent.LANGUAGE_MODEL_FREE_FORM)
      putExtra(RecognizerIntent.EXTRA_PARTIAL_RESULTS, true)
      putExtra(RecognizerIntent.EXTRA_PREFER_OFFLINE, true)
      putExtra(RecognizerIntent.EXTRA_AUDIO_SOURCE, pfd)
      putExtra(RecognizerIntent.EXTRA_AUDIO_SOURCE_ENCODING, AudioFormat.ENCODING_PCM_16BIT)
      putExtra(RecognizerIntent.EXTRA_AUDIO_SOURCE_SAMPLING_RATE, a.rate)
      putExtra(RecognizerIntent.EXTRA_AUDIO_SOURCE_CHANNEL_COUNT, 1)
      putExtra(RecognizerIntent.EXTRA_SEGMENTED_SESSION, RecognizerIntent.EXTRA_AUDIO_SOURCE)
    }
    // a recognizer that never ends (one that ignored the file) is stopped: the note's length twice over, plus 20 s
    val ms = 20_000L + file.length() * 2_000L / (a.rate * 2L)
    timer.postDelayed({ r.stopListening(); finish() }, ms)
    r.startListening(intent)
  }
}
```

- [ ] **Step 3: The app commands.** Replace the first line of `apps/desktop/src-tauri/src/speech.rs` (`//! On-device speech to text (filled in by Step 3).`) with:

```rust
//! On-device speech to text for voice notes and clips. The page sends the sound as 16-bit samples; they are written to a
//! file in the app's cache (a WAV on iPhone, iPad and Mac, the bare samples on Android), the device's own recognizer
//! reads it with on-device recognition required, and the file is deleted. Nothing is sent anywhere. Phones go through
//! `tauri-plugin-speech-local`; the Mac calls Apple's Speech framework directly (`mod mac`, objc2), since the plugin
//! system has no Swift bridge on macOS. On Windows and Linux, and on a device that cannot do it on the device,
//! `speech_available` is false and the page shows nothing about a transcript.

use std::fs;
use std::sync::atomic::{AtomicBool, Ordering};
use tauri::ipc::{InvokeBody, Request};
use tauri::{AppHandle, Manager};
#[cfg(not(target_os = "macos"))]
use tauri_plugin_speech_local::SpeechLocal;

/// The most sound taken: a little over five minutes at 16 kHz (a note stops at five).
pub const MAX_PCM_BYTES: usize = 16_000 * 2 * 310;
/// One transcript at a time.
static BUSY: AtomicBool = AtomicBool::new(false);

/// Checks samples sent for a transcript: whole 16-bit samples, some sound, a rate recognizers take, not too long.
pub fn check_pcm(pcm: &[u8], rate: u32) -> Result<(), String> {
    if pcm.is_empty() || pcm.len() % 2 != 0 {
        return Err("expected whole 16-bit samples".into());
    }
    if !(8_000..=48_000).contains(&rate) {
        return Err(format!("{rate} Hz is not a rate a recognizer takes"));
    }
    if pcm.len() > MAX_PCM_BYTES {
        return Err("longer than a voice note".into());
    }
    Ok(())
}

/// A WAV file (16-bit mono PCM) holding `pcm` at `rate` Hz.
pub fn wav(pcm: &[u8], rate: u32) -> Vec<u8> {
    let data = pcm.len() as u32;
    let mut out = Vec::with_capacity(44 + pcm.len());
    out.extend_from_slice(b"RIFF");
    out.extend_from_slice(&(36 + data).to_le_bytes());
    out.extend_from_slice(b"WAVEfmt ");
    out.extend_from_slice(&16u32.to_le_bytes()); // the fmt chunk's size
    out.extend_from_slice(&1u16.to_le_bytes()); // PCM
    out.extend_from_slice(&1u16.to_le_bytes()); // mono
    out.extend_from_slice(&rate.to_le_bytes());
    out.extend_from_slice(&(rate * 2).to_le_bytes()); // bytes a second
    out.extend_from_slice(&2u16.to_le_bytes()); // bytes a sample
    out.extend_from_slice(&16u16.to_le_bytes()); // bits a sample
    out.extend_from_slice(b"data");
    out.extend_from_slice(&data.to_le_bytes());
    out.extend_from_slice(pcm);
    out
}

/// True when this device can make a transcript on the device itself.
fn available_here(app: &AppHandle) -> bool {
    #[cfg(target_os = "macos")]
    {
        let _ = app;
        mac::available()
    }
    #[cfg(not(target_os = "macos"))]
    {
        app.state::<SpeechLocal<tauri::Wry>>().available()
    }
}

/// The text so far of the transcript being made.
fn progress_here(app: &AppHandle) -> String {
    #[cfg(target_os = "macos")]
    {
        let _ = app;
        mac::progress()
    }
    #[cfg(not(target_os = "macos"))]
    {
        app.state::<SpeechLocal<tauri::Wry>>().progress()
    }
}

/// The text of the sound in `file` (a WAV, or with `raw` the bare samples) at `rate` Hz, made on the device.
fn transcribe_here(app: &AppHandle, file: &str, rate: u32, raw: bool) -> Result<Option<String>, String> {
    #[cfg(target_os = "macos")]
    {
        let _ = (app, rate, raw);
        mac::transcribe(file)
    }
    #[cfg(not(target_os = "macos"))]
    {
        app.state::<SpeechLocal<tauri::Wry>>().transcribe(file, rate, raw)
    }
}

/// True when this device can make a transcript on the device itself.
#[tauri::command]
pub async fn speech_available(app: AppHandle) -> bool {
    tauri::async_runtime::spawn_blocking(move || available_here(&app)).await.unwrap_or(false)
}

/// The text so far of the transcript being made ('' when none).
#[tauri::command]
pub async fn speech_progress(app: AppHandle) -> String {
    tauri::async_runtime::spawn_blocking(move || progress_here(&app)).await.unwrap_or_default()
}

/// The text of a note's sound (16-bit little-endian mono samples in the body; `x-rate`, Hz, in a header), made on the
/// device; `None` when nothing was recognised.
#[tauri::command]
pub async fn speech_transcribe(app: AppHandle, request: Request<'_>) -> Result<Option<String>, String> {
    let rate: u32 = request
        .headers()
        .get("x-rate")
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.parse().ok())
        .ok_or("missing x-rate")?;
    let pcm = match request.body() {
        InvokeBody::Raw(b) => b.clone(),
        InvokeBody::Json(_) => return Err("expected the samples".into()),
    };
    check_pcm(&pcm, rate)?;
    if BUSY.swap(true, Ordering::SeqCst) {
        return Err("a transcript is already being made".into());
    }
    let done = tauri::async_runtime::spawn_blocking(move || -> Result<Option<String>, String> {
        let dir = app.path().app_cache_dir().map_err(|e| e.to_string())?.join("speech");
        fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
        let raw = cfg!(target_os = "android");
        let file = dir.join(if raw { "note.pcm" } else { "note.wav" });
        fs::write(&file, if raw { pcm } else { wav(&pcm, rate) }).map_err(|e| e.to_string())?;
        let text = transcribe_here(&app, &file.to_string_lossy(), rate, raw);
        let _ = fs::remove_file(&file); // the sound is not kept here: the note's own recording is in the cave's audio/
        text
    })
    .await
    .map_err(|e| e.to_string());
    BUSY.store(false, Ordering::SeqCst);
    done?
}

/// The Mac: Apple's on-device speech recognizer, called straight from Rust (objc2-speech), since Tauri's plugin system
/// has no Swift bridge on macOS. Recognition is REQUIRED to happen on the Mac (`setRequiresOnDeviceRecognition(true)`),
/// so the sound never leaves it; where the Mac cannot recognise on the device, `available` is false.
#[cfg(target_os = "macos")]
mod mac {
    use block2::RcBlock;
    use objc2::AllocAnyThread;
    use objc2::rc::Retained;
    use objc2_foundation::{NSError, NSOperationQueue, NSString, NSURL};
    use objc2_speech::{
        SFSpeechRecognitionResult, SFSpeechRecognizer, SFSpeechRecognizerAuthorizationStatus as Status,
        SFSpeechURLRecognitionRequest,
    };
    use std::sync::Mutex;
    use std::sync::mpsc;
    use std::time::Duration;

    /// The text so far of the transcript being made.
    static PARTIAL: Mutex<String> = Mutex::new(String::new());

    /// The recognizer for the person's language, only when it can work on the Mac itself.
    fn recognizer() -> Option<Retained<SFSpeechRecognizer>> {
        // SAFETY: Speech framework calls on an object this thread made and owns.
        unsafe {
            let r = SFSpeechRecognizer::init(SFSpeechRecognizer::alloc())?;
            (r.supportsOnDeviceRecognition() && r.isAvailable()).then_some(r)
        }
    }

    /// Whether the person allows speech recognition, asking once with the system's own prompt when not asked yet.
    fn authorized() -> bool {
        // SAFETY: a class method with no arguments.
        let now = unsafe { SFSpeechRecognizer::authorizationStatus() };
        if now != Status::NotDetermined {
            return now == Status::Authorized;
        }
        let (tx, rx) = mpsc::channel();
        let tx = Mutex::new(Some(tx));
        let block = RcBlock::new(move |s: Status| {
            if let Some(t) = tx.lock().unwrap().take() {
                let _ = t.send(s);
            }
        });
        // SAFETY: the block lives until the answer has come (we wait for it below) and only sends on a channel.
        unsafe { SFSpeechRecognizer::requestAuthorization(&block) };
        rx.recv_timeout(Duration::from_secs(120)).is_ok_and(|s| s == Status::Authorized)
    }

    /// True when the Mac can make a transcript on the device and the person has not refused speech recognition.
    pub fn available() -> bool {
        // SAFETY: a class method with no arguments.
        let s = unsafe { SFSpeechRecognizer::authorizationStatus() };
        s != Status::Denied && s != Status::Restricted && recognizer().is_some()
    }

    /// The text so far of the transcript being made.
    pub fn progress() -> String {
        PARTIAL.lock().unwrap().clone()
    }

    /// The text of the WAV at `path`, made on the Mac; `None` when not allowed, not possible or nothing was recognised.
    pub fn transcribe(path: &str) -> Result<Option<String>, String> {
        PARTIAL.lock().unwrap().clear();
        if !authorized() {
            return Ok(None);
        }
        let Some(r) = recognizer() else { return Ok(None) };
        let (tx, rx) = mpsc::channel::<()>();
        let tx = Mutex::new(Some(tx));
        // SAFETY: every object here is made and kept on this thread until the task has ended (or is cancelled); the
        // result handler runs on its own operation queue and only reads the result it is given and sends on a channel.
        unsafe {
            let queue = NSOperationQueue::new();
            r.setQueue(&queue); // results arrive on this queue, never the window's main thread
            let url = NSURL::fileURLWithPath(&NSString::from_str(path));
            let req = SFSpeechURLRecognitionRequest::initWithURL(SFSpeechURLRecognitionRequest::alloc(), &url);
            req.setRequiresOnDeviceRecognition(true); // never sent to a server
            req.setShouldReportPartialResults(true);
            if objc2::available!(macos = 13.0) {
                req.setAddsPunctuation(true);
            }
            let block = RcBlock::new(move |result: *mut SFSpeechRecognitionResult, error: *mut NSError| {
                let done = match result.as_ref() {
                    Some(res) => {
                        *PARTIAL.lock().unwrap() = res.bestTranscription().formattedString().to_string();
                        res.isFinal()
                    }
                    None => !error.is_null(),
                };
                if done {
                    if let Some(t) = tx.lock().unwrap().take() {
                        let _ = t.send(());
                    }
                }
            });
            let task = r.recognitionTaskWithRequest_resultHandler(&req, &block);
            if rx.recv_timeout(Duration::from_secs(600)).is_err() {
                task.cancel(); // a note is at most five minutes: ten is a recognizer that hung
            }
        }
        let text = std::mem::take(&mut *PARTIAL.lock().unwrap());
        Ok(Some(text).filter(|t| !t.trim().is_empty()))
    }
}
```

(Keep the `#[cfg(test)] mod tests` from Step 1 at the end of the file. The `mac` module has no unit test: any call can show the system's speech-recognition prompt, so it is checked by clippy here and by hand in Task 17.)

- [ ] **Step 4: Register.** In `apps/desktop/src-tauri/Cargo.toml` after the capture-link line add:

```toml
# On-device speech to text for voice notes, iPhone/iPad and Android 13+ (src/speech.rs). Unavailable elsewhere.
tauri-plugin-speech-local = { path = "plugins/tauri-plugin-speech-local" }
```

and in the `[target."cfg(target_os = \"macos\")".dependencies]` section, after `objc2 = "0.6"`, add:

```toml
# The Mac's on-device speech to text for voice notes and clips (src/speech.rs, mod mac). Pinned: checked against
# these versions' SFSpeechRecognizer / SFSpeechURLRecognitionRequest bindings.
objc2-foundation = "=0.3.2"
objc2-speech = "=0.3.2"
block2 = "=0.6.2"
```

In `src/lib.rs` add `.plugin(tauri_plugin_speech_local::init())` right after `.plugin(tauri_plugin_capture_link::init())`, and in `generate_handler![` add `speech::speech_available,`, `speech::speech_progress,`, `speech::speech_transcribe,` after `capture::capture_link_available,`.

- [ ] **Step 5: Permissions.** In `apps/desktop/src-tauri/Info.ios.plist`, after the `NSCameraUsageDescription` string add:

```xml
	<key>NSMicrophoneUsageDescription</key>
	<string>CaveCAD records voice notes at the station you stand at when you press Note.</string>
	<key>NSSpeechRecognitionUsageDescription</key>
	<string>CaveCAD turns your voice notes into text on this device. The recording never leaves it.</string>
```

In `apps/desktop/src-tauri/Info.plist` (the Mac app), after the `NSBluetoothAlwaysUsageDescription` string add:

```xml
  <key>NSSpeechRecognitionUsageDescription</key>
  <string>CaveCAD turns voice notes and clips into text on this Mac. The sound never leaves it.</string>
```

In `apps/desktop/src-tauri/gen/android/app/src/main/AndroidManifest.xml`, after the Bluetooth `uses-feature` line add:

```xml
    <!-- Voice notes (Note button): the web view records from the microphone; the on-device recognizer reads the
         recording (tauri-plugin-speech-local). -->
    <uses-permission android:name="android.permission.RECORD_AUDIO" />
    <uses-permission android:name="android.permission.MODIFY_AUDIO_SETTINGS" />
```

- [ ] **Step 6: The page's doors.** In `apps/web/src/lib/desktop.ts` after `readAudioNative` add:

```ts
/** True when this device can turn speech into text on the device itself (the iPhone, iPad, Android 13+ and Mac apps where the OS can). False in a browser, on Windows and on Linux. */
export const speechAvailableNative = async (): Promise<boolean> => isDesktop() && (await call<boolean>('speech_available').catch(() => false));

/** The text of a note's sound (16-bit mono samples at `rate` Hz), made on the device; null when nothing was recognised. */
export const speechTranscribeNative = (pcm: Uint8Array, rate: number): Promise<string | null> => send('speech_transcribe', pcm, { 'x-rate': String(rate) });

/** The text so far of the transcript being made. */
export const speechProgressNative = (): Promise<string> => call('speech_progress');
```

- [ ] **Step 7: Checks.**

```bash
cd apps/desktop/src-tauri && cargo test && cargo test -p tauri-plugin-speech-local && cargo clippy --all-targets -- -D warnings
cd ../../web && npx svelte-check
cd ../desktop && npm run build:debug
```
Expected: tests pass (`speech::` 2, the plugin 1), clippy clean (it compiles `mod mac` on this Mac), `0 errors`, the `.app` builds. Then a first Mac check: run `target/debug/bundle/macos/CaveCAD.app`, open the web inspector console and run `await window.__TAURI_INTERNALS__.invoke('speech_available')`: `true` on a Mac with on-device dictation for its language (System Settings > Keyboard > Dictation languages downloaded), `false` otherwise. The iOS, Android and full Mac checks are by hand in Task 17 (`tools/ipad-install.sh`, `tools/android-install.sh`).

- [ ] **Step 8: Commit.**

```bash
git add apps/desktop/src-tauri/plugins/tauri-plugin-speech-local apps/desktop/src-tauri/src/speech.rs apps/desktop/src-tauri/src/lib.rs apps/desktop/src-tauri/Cargo.toml apps/desktop/src-tauri/Cargo.lock apps/desktop/src-tauri/Info.ios.plist apps/desktop/src-tauri/Info.plist apps/desktop/src-tauri/gen/android/app/src/main/AndroidManifest.xml apps/web/src/lib/desktop.ts
git commit -m "apps: on-device speech to text for voice notes and clips (iOS and macOS Speech, Android 13+), never sent off the device" -m "Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>"
```

---
### Task 10: The voice-notes store in the web app

**Goal:** One module lists the open cave's notes after every change, finds each recording where the cave keeps it and checks it against the recorded size and SHA-256 (ok, changed, missing), keeps new recordings with the cave, Re-records, plays notes, makes the on-device transcript where the device can, and holds which note's sheet is open.

**Files:**
- Create: `apps/web/src/lib/voice.svelte.ts`
- Modify: `apps/web/src/App.svelte` (import after the photos plan's `startPhotos` import; start and stop beside `stopPhotos`)
- Test: `npx svelte-check`; behaviour by hand in Task 17

**Acceptance Criteria:**
- [ ] `voice.list` follows `cave.version`; `voice.status[id]` is `ok`, `changed`, `missing` or `loading`; `voice.urls[id]` is an object URL (typed by `noteMime`) for a found recording.
- [ ] `voice.speech` is true only where `speechAvailableNative()` says so (never in a browser or on the desktop).
- [ ] `saveRecording` and `addNotes` refuse with `cannotAdd('voice notes')` and with no station; refuse non-recordings and files over 25 MB in words; undo the entry when the recording could be kept nowhere; give back the ids saved.
- [ ] Local cave: recording stored in the page store at `audio/<id>.<ext>` (or held until the cave has its shelf id); desktop cave folder: also written to `<cave>/audio/`; server cave: `putPage`.
- [ ] `rerecordNote` keeps the note, keeps the new recording beside the old one and is one undo step.
- [ ] `transcribeNote` does nothing where `voice.speech` is false; elsewhere it shows the text so far in `voice.partial` and writes the finished text with `setNoteText` in the note's scope.
- [ ] `playNote` plays one note at a time; `voice.position` follows playback.
- [ ] `npx svelte-check` 0 errors.

**Verify:** `cd apps/web && npx svelte-check` → `0 errors`

**Steps:**

- [ ] **Step 1: Write** `apps/web/src/lib/voice.svelte.ts`:

```ts
// The open cave's voice notes in this browser: the list from the engine, each recording found where the cave keeps it
// (this browser's page store for a local cave, the cave's own `audio/` folder in the desktop app, the CaveCAD server for
// a member's cave) and checked against the size and SHA-256 the cave recorded; keeping new recordings (the entry is one
// undoable edit in the panel that made it); Re-record; playing one note at a time; and the transcript, made on the
// device itself where the phone can (`speechAvailableNative`), never anywhere else. A missing or changed recording is a
// status (the list names the file), never damage. The rules are in voice-files.ts; the microphone is recorder.svelte.ts.
import { untrack } from 'svelte';
import { engine, type Scope, type VoiceNoteInfo } from './engine';
import { cave, changed } from './cave.svelte';
import { shelf } from './shelf.svelte';
import { idbPages } from './local-pages-idb';
import { planAdd, storageMessage } from './local-pages';
import { cannotAdd, fetchPage, onServer, pages, putPage, refreshPages } from './cave-pages.svelte';
import { isDesktop, readAudioNative, speechAvailableNative, speechProgressNative, speechTranscribeNative, writeAudioNative } from './desktop';
import { currentHome, homeAudioPath } from './cavefolder.svelte';
import { sha256Hex } from './photo-files';
import { SPEECH_RATE, downsample, noteExt, noteFileName, noteMime, noteProblem } from './voice-files';

export type NoteStatus = 'ok' | 'missing' | 'changed' | 'loading';

export const voice = $state({
  list: [] as VoiceNoteInfo[],
  /** Object URLs of the recordings found, by note id. */
  urls: {} as Record<string, string>,
  status: {} as Record<string, NoteStatus>,
  /** What the last add said, or ''. */
  message: '',
  busy: false,
  /** This device can make a transcript on the device itself (the phone apps where the OS can). */
  speech: false,
  /** The note whose transcript is being made ('' for none), and its text so far. */
  transcribing: '',
  partial: '',
  /** The note playing ('' for none) and how far in (seconds). */
  playing: '',
  position: 0,
  /** The note sheet shown by the phone shell after a recording, and the panel it was recorded in. */
  sheet: null as { id: string; scope: Scope } | null,
});

/** Recordings added before a new local cave had its shelf id, by path: held here and stored once it has one. */
const pending = new Map<string, Blob>();
/** Recordings found this session, by path. */
const found = new Map<string, Blob>();

const typed = (blob: Blob, path: string): Blob => (blob.type ? blob : new Blob([blob], { type: noteMime(path) }));

async function findRecording(n: VoiceNoteInfo): Promise<Blob | null> {
  const mem = found.get(n.path) ?? pending.get(n.path);
  if (mem) return mem;
  if (!onServer() && shelf.currentId) {
    try {
      const got = await idbPages.get(shelf.currentId, n.path);
      if (got) return got.blob;
    } catch {
      /* storage blocked: try the folder */
    }
  }
  const home = currentHome();
  if (isDesktop() && home?.kind === 'path') {
    try {
      return new Blob([await readAudioNative(homeAudioPath(home), noteFileName(n.path))], { type: noteMime(n.path) });
    } catch {
      /* not in the folder */
    }
  }
  const page = pages.notes.find((pg) => pg.path === n.path);
  return page ? fetchPage(page) : null;
}

let seq = 0;

/** Reads the notes again and finds (and checks) the recordings not found yet. */
export async function refreshNotes(): Promise<void> {
  const mine = ++seq;
  let list: VoiceNoteInfo[] = [];
  try {
    list = engine.noteList();
  } catch {
    list = []; // the engine has not loaded yet
  }
  voice.list = list;
  const settled = (id: string) => voice.status[id] === 'ok' || voice.status[id] === 'changed';
  if (onServer() && list.some((n) => !settled(n.id) && !pages.notes.some((pg) => pg.path === n.path))) await refreshPages();
  for (const n of list) {
    if (settled(n.id)) continue;
    voice.status[n.id] = 'loading';
    const blob = await findRecording(n);
    if (mine !== seq) return;
    if (!blob) {
      voice.status[n.id] = 'missing';
      continue;
    }
    const sound = typed(blob, n.path);
    found.set(n.path, sound);
    voice.status[n.id] = sound.size === n.size && (await sha256Hex(sound)) === n.sha ? 'ok' : 'changed';
    voice.urls[n.id] ??= URL.createObjectURL(sound);
  }
}

/** Forgets the recordings of the cave that was open. */
function forget() {
  stopPlaying();
  for (const u of Object.values(voice.urls)) URL.revokeObjectURL(u);
  voice.urls = {};
  voice.status = {};
  voice.list = [];
  voice.message = '';
  voice.sheet = null;
  found.clear();
  pending.clear();
}

async function flushPending(key: string): Promise<void> {
  if (!key || onServer() || !pending.size) return;
  const todo = [...pending];
  pending.clear();
  for (const [path, blob] of todo) {
    try {
      await idbPages.put(key, path, blob, { sha: await sha256Hex(blob), type: blob.type });
      found.set(path, blob);
    } catch (e) {
      voice.message = storageMessage(e);
      pending.set(path, blob);
    }
  }
}

/**
 * Follows the open cave: its notes are listed again after every change, and recordings added before a new local cave
 * had its shelf id are kept under it once it has one. Asks once whether this device can make transcripts. Call once,
 * at start-up.
 */
export function startVoice(): () => void {
  void speechAvailableNative().then((on) => (voice.speech = on));
  let opened = -1;
  return $effect.root(() => {
    $effect(() => {
      void cave.version;
      const now = cave.opened;
      untrack(() => {
        if (now !== opened) {
          forget();
          opened = now;
        }
        void refreshNotes();
      });
    });
    $effect(() => {
      const key = shelf.currentId;
      untrack(() => void flushPending(key));
    });
  });
}

/** Keeps a recording where the open cave keeps its files. `kept` false when it is kept nowhere. */
async function keepRecording(path: string, file: Blob, sha: string): Promise<{ kept: boolean; message: string }> {
  found.set(path, file);
  let kept = false;
  let message = '';
  if (onServer()) {
    kept = !!(await putPage(path, file));
    if (!kept) message = 'The voice note could not be uploaded. Add it again to retry.';
  } else if (!shelf.currentId) {
    pending.set(path, file); // a cave just started: stored as soon as it has its shelf id
    kept = true;
  } else {
    try {
      const plan = planAdd(await idbPages.list(shelf.currentId), [{ path, size: file.size }]);
      if (plan.accept.length) {
        await idbPages.put(shelf.currentId, path, file, { sha, type: file.type });
        kept = true;
      } else message = plan.reason;
    } catch (e) {
      message = storageMessage(e);
    }
  }
  const home = currentHome();
  if (isDesktop() && home?.kind === 'path') {
    try {
      const name = noteFileName(path);
      const at = await writeAudioNative(homeAudioPath(home), name, new Uint8Array(await file.arrayBuffer()));
      kept = true;
      if (at !== name) message = `A different file already had this note’s name in the audio folder, so it was written as ${at}.`;
    } catch {
      message ||= 'The voice note could not be written to the cave’s audio folder.';
    }
  }
  return { kept, message };
}

/** Where new notes go: a station id (the Notes panel's picked station), or the label of the station stood at (the
 *  phone), and the trip (the phone: the survey session's trip; '' for the trip that reached the station). */
export interface NoteTarget {
  station: string;
  label: string;
  trip: string;
}

/** One recording to keep as a note: the file, its extension, its length (null: unknown) and when it was made. */
interface Sound {
  file: Blob;
  name: string;
  seconds: number | null;
  at: number;
}

async function keepNotes(sounds: Sound[], to: NoteTarget, scope: Scope): Promise<{ ids: string[]; message: string }> {
  const no = cannotAdd('voice notes');
  if (no) return { ids: [], message: (voice.message = no) };
  if (!to.station && !to.label.trim()) return { ids: [], message: (voice.message = 'Pick a station first: a voice note is kept at a station.') };
  const said: string[] = [];
  const ids: string[] = [];
  voice.busy = true;
  try {
    for (const s of sounds) {
      const problem = noteProblem(s.name, s.file.size, s.file.type);
      if (problem) {
        said.push(problem);
        continue;
      }
      const sha = await sha256Hex(s.file);
      const r = engine.noteAdd(
        { ext: noteExt(s.name, s.file.type)!, sha, size: s.file.size, station: to.station, label: to.label, trip: to.trip, title: '', text: '', seconds: s.seconds, recorded_at: new Date(s.at).toISOString() },
        scope,
      );
      if (typeof r === 'string') {
        said.push(r.replace(/^error: /, ''));
        continue;
      }
      const kept = await keepRecording(r.path, typed(s.file, r.path), sha);
      if (!kept.kept) engine.undo(scope); // the recording is kept nowhere: the entry goes too
      else ids.push(r.id);
      if (kept.message) said.push(kept.message);
    }
  } finally {
    voice.busy = false;
    changed();
  }
  voice.message = said.join(' ');
  await refreshNotes(); // the sheet that opens next shows the new note at once
  return { ids, message: voice.message };
}

/** Keeps what the Note button recorded as a note at `to`, one undoable edit in `scope`. Its id (or '') and what to say. */
export async function saveRecording(blob: Blob, ext: string, seconds: number, to: NoteTarget, scope: Scope): Promise<{ id: string; message: string }> {
  const r = await keepNotes([{ file: blob, name: `note.${ext}`, seconds, at: Date.now() }], to, scope);
  return { id: r.ids[0] ?? '', message: r.message };
}

/** How long a recording is (seconds), from the browser's own player; null when it cannot tell. */
function lengthOf(file: Blob): Promise<number | null> {
  return new Promise((resolve) => {
    const a = new Audio();
    const url = URL.createObjectURL(file);
    const done = (v: number | null) => {
      URL.revokeObjectURL(url);
      clearTimeout(timer);
      resolve(v);
    };
    const timer = setTimeout(() => done(null), 4000);
    a.preload = 'metadata';
    a.onloadedmetadata = () => done(Number.isFinite(a.duration) ? a.duration : null);
    a.onerror = () => done(null);
    a.src = url;
  });
}

/** Adds audio files (the Notes panel's Add audio files…, or a drop) as notes at `to`, each one undoable edit in `scope`;
 *  where this device can, each one's text is made on the device. Gives back what to tell the person, or ''. */
export async function addNotes(files: File[], to: NoteTarget, scope: Scope): Promise<string> {
  const sounds: Sound[] = [];
  for (const f of files) sounds.push({ file: f, name: f.name, seconds: await lengthOf(f), at: f.lastModified || Date.now() });
  const r = await keepNotes(sounds, to, scope);
  if (voice.speech) {
    for (const id of r.ids) {
      const n = voice.list.find((x) => x.id === id);
      const blob = n ? found.get(n.path) : undefined;
      if (blob) await transcribeNote(id, await samplesOf(blob), scope);
    }
  }
  return r.message;
}

/**
 * Re-record: replaces the sound of note `id` with `blob` (same note, title, station and trip), one undoable edit in
 * `scope`. The recording it replaces stays in the package, so an undo brings it back. Gives back what to tell the
 * person, or ''.
 */
export async function rerecordNote(id: string, blob: Blob, ext: string, seconds: number, scope: Scope): Promise<string> {
  const problem = noteProblem(`note.${ext}`, blob.size, blob.type);
  if (problem) return problem;
  const sha = await sha256Hex(blob);
  const r = engine.noteRerecord(id, { ext, sha, size: blob.size, text: '', seconds, recorded_at: new Date().toISOString() }, scope);
  if (typeof r === 'string') return r.replace(/^error: /, '');
  const kept = await keepRecording(r.path, typed(blob, r.path), sha);
  if (!kept.kept) engine.undo(scope);
  if (voice.playing === id) stopPlaying();
  const old = voice.urls[id];
  if (old) URL.revokeObjectURL(old);
  delete voice.urls[id];
  delete voice.status[id]; // found afresh at its new path
  changed();
  await refreshNotes();
  return kept.message;
}

/** A recording's sound as 16 kHz samples (decoded by the browser), for the on-device transcript; empty when it cannot be decoded. */
export async function samplesOf(blob: Blob): Promise<Int16Array> {
  const ctx = new AudioContext();
  try {
    const buf = await ctx.decodeAudioData(await blob.arrayBuffer());
    return downsample(buf.getChannelData(0), buf.sampleRate);
  } catch {
    return new Int16Array(0);
  } finally {
    void ctx.close().catch(() => {});
  }
}

/**
 * The on-device transcript of `pcm` (16 kHz samples), with the text so far in `onPartial` while it is made. Null where
 * this device cannot make one, when nothing was recognised, or when another is being made. Never sends the sound anywhere.
 */
export async function transcribeSamples(pcm: Int16Array, onPartial: (text: string) => void): Promise<string | null> {
  if (!voice.speech || !pcm.length) return null;
  const poll = setInterval(() => void speechProgressNative().then(onPartial, () => {}), 400);
  try {
    return await speechTranscribeNative(new Uint8Array(pcm.buffer, pcm.byteOffset, pcm.byteLength), SPEECH_RATE);
  } catch {
    return null;
  } finally {
    clearInterval(poll);
  }
}

/** Makes note `id`'s text on the device (nothing where it cannot) and writes it, one undoable edit in `scope`; while it
 *  is made the sheet shows `voice.partial`. */
export async function transcribeNote(id: string, pcm: Int16Array, scope: Scope): Promise<void> {
  if (!voice.speech || !pcm.length) return;
  voice.transcribing = id;
  voice.partial = '';
  const text = await transcribeSamples(pcm, (t) => {
    if (voice.transcribing === id) voice.partial = t;
  });
  voice.transcribing = '';
  voice.partial = '';
  if (text?.trim() && voice.list.some((n) => n.id === id)) {
    engine.setNoteText(id, text, scope);
    changed();
    await refreshNotes();
  }
}

let player: HTMLAudioElement | null = null;

/** Plays note `id` (or stops it when it is the one playing). One note plays at a time. */
export function playNote(id: string): void {
  if (voice.playing === id) {
    stopPlaying();
    return;
  }
  const url = voice.urls[id];
  if (!url) return;
  player ??= new Audio();
  player.pause();
  player.ontimeupdate = () => (voice.position = player?.currentTime ?? 0);
  player.onended = () => ((voice.playing = ''), (voice.position = 0));
  player.onerror = () => {
    voice.playing = '';
    voice.message = 'This device cannot play that recording’s type.';
  };
  player.src = url;
  voice.position = 0;
  voice.playing = id;
  void player.play().catch(() => (voice.playing = ''));
}

/** Stops whatever note is playing. */
export function stopPlaying(): void {
  player?.pause();
  voice.playing = '';
  voice.position = 0;
}
```

- [ ] **Step 2: Start it.** In `apps/web/src/App.svelte` add `import { startVoice } from './lib/voice.svelte';` after the photos plan's `startPhotos` import; after `const stopPhotos = startPhotos(); ...` add `const stopVoice = startVoice(); // the open cave's voice notes, their recordings and the on-device transcript`; after `stopPhotos();` add `stopVoice();`.

- [ ] **Step 3: Type-check.** `cd apps/web && npx svelte-check` → `0 errors`.

- [ ] **Step 4: Commit.**

```bash
git add apps/web/src/lib/voice.svelte.ts apps/web/src/App.svelte
git commit -m "web: the open cave's voice notes: recordings found, checked, kept; playback; on-device transcript" -m "Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>"
```

---

### Task 11: The recorder and the hold-to-talk setting

**Goal:** The phone records with the microphone while surveying carries on: the red bar's state (station, level, time), a stop at 5 minutes, keeping what was said when the phone locks, 16 kHz samples for the transcript where the device can make one, then the note saved, its sheet opened and its text made. Settings > Survey has **Hold to talk**, which follows the person.

**Files:**
- Create: `apps/web/src/lib/recorder.svelte.ts`
- Modify: `apps/web/src/lib/phone-prefs.svelte.ts`
- Modify: `apps/web/src/lib/account-sync.svelte.ts` (header comment; import; `SETTINGS`; `settings.write`)
- Modify: `apps/web/src/components/SettingsSurvey.svelte` (header comment; switch after "Write at once")
- Test: `npm run test:voice` (rules), `npx svelte-check`; behaviour by hand in Task 17

**Acceptance Criteria:**
- [ ] `startNote` asks for the microphone; refused, it says so in words and nothing records; `canRecord()` is false where `MediaRecorder` or `getUserMedia` is missing.
- [ ] While recording, `recorder.on`, `recorder.label`, `recorder.seconds` and `recorder.levels` (the last 24 levels) update; nothing modal is shown.
- [ ] At 300 seconds it stops by itself; a microphone track that ends (the phone locked, a call) stops it and keeps what was said.
- [ ] On stop the note is saved (`saveRecording`, or `rerecordNote` for Re-record), `voice.sheet` opens on it, and `transcribeNote` runs with the samples (only kept where `voice.speech`).
- [ ] `cancelNote` discards the recording.
- [ ] Settings > Survey shows **Hold to talk (voice notes)**; it is stored under `cavecad.phone.holdToTalk` and listed in the account's settings.
- [ ] `npm run test:voice` and `npx svelte-check` pass.

**Verify:** `cd apps/web && npm run test:voice && npm run test:account && npx svelte-check` → `voice ok`, account check passes, `0 errors`

**Steps:**

- [ ] **Step 1: Write** `apps/web/src/lib/recorder.svelte.ts`:

```ts
// The phone's voice recorder (the Note button). It records from the microphone with the browser's MediaRecorder in the
// type this platform writes (`recorderType`: m4a on iPhone and iPad, WebM on Android), keeps the level meter and the
// time for the red bar, stops by itself at 5 minutes, and keeps what was said if the phone locks. Where this device can
// make an on-device transcript it also keeps the sound as 16 kHz samples for it. Nothing here blocks the screen: shots
// from the instrument keep landing while it records. When it stops, the note is saved at once (`saveRecording`, or
// `rerecordNote` for Re-record), its sheet opens (the phone shell shows `voice.sheet`) and its text is made.
import type { Scope } from './engine';
import { MAX_NOTE_SECONDS, downsample, joinPcm, levelOf, recorderType } from './voice-files';
import { rerecordNote, saveRecording, stopPlaying, transcribeNote, voice } from './voice.svelte';

export const recorder = $state({
  on: false,
  /** The station it records at (shown in the red bar). */
  label: '',
  /** Seconds gone by. */
  seconds: 0,
  /** The latest levels, 0 to 1, oldest first (the bar's meter). */
  levels: [] as number[],
  /** Why it could not record, or what saving said; ''. */
  message: '',
});

/** What a recording is for: the station stood at, the trip, the panel it is saved in, and the note it replaces ('' for a new one). */
export interface Take {
  label: string;
  trip: string;
  scope: Scope;
  rerecord: string;
}

let take: Take | null = null;
let media: MediaRecorder | null = null;
let stream: MediaStream | null = null;
let ctx: AudioContext | null = null;
let tap: ScriptProcessorNode | null = null;
let chunks: Blob[] = [];
let pcm: Int16Array[] = [];
let kind: { mime: string; ext: string } | null = null;
let started = 0;
let timer: ReturnType<typeof setInterval> | undefined;
let discard = false;

const typeHere = () => (typeof MediaRecorder === 'undefined' ? null : recorderType((t) => MediaRecorder.isTypeSupported(t)));

/** True when this browser can record a voice note. */
export const canRecord = (): boolean => typeof navigator !== 'undefined' && !!navigator.mediaDevices?.getUserMedia && !!typeHere();

function release() {
  clearInterval(timer);
  timer = undefined;
  tap?.disconnect();
  tap = null;
  void ctx?.close().catch(() => {});
  ctx = null;
  for (const t of stream?.getTracks() ?? []) t.stop();
  stream = null;
  media = null;
  recorder.on = false;
  recorder.levels = [];
}

/** Starts recording a note. '' when it started, else why not (also in `recorder.message`). */
export async function startNote(t: Take): Promise<string> {
  if (recorder.on) return '';
  kind = typeHere();
  if (!kind || !canRecord()) return (recorder.message = 'This device cannot record voice notes here.');
  stopPlaying();
  try {
    stream = await navigator.mediaDevices.getUserMedia({ audio: { echoCancellation: true, noiseSuppression: true } });
  } catch {
    return (recorder.message = 'CaveCAD may not use the microphone. Allow it in the phone’s settings, then try again.');
  }
  take = t;
  chunks = [];
  pcm = [];
  discard = false;
  media = new MediaRecorder(stream, { mimeType: kind.mime });
  media.ondataavailable = (e) => {
    if (e.data.size) chunks.push(e.data);
  };
  media.onstop = () => void finished();
  // the phone locked, a call came or another app took the microphone: keep what was said
  for (const track of stream.getAudioTracks()) track.onended = () => stopNote();
  // the level meter, and (where this device makes transcripts) the sound as 16 kHz samples
  ctx = new AudioContext();
  void ctx.resume().catch(() => {});
  const keep = voice.speech;
  const rate = ctx.sampleRate;
  const source = ctx.createMediaStreamSource(stream);
  tap = ctx.createScriptProcessor(4096, 1, 1);
  tap.onaudioprocess = (e) => {
    const s = e.inputBuffer.getChannelData(0);
    recorder.levels = [...recorder.levels.slice(-23), levelOf(s)];
    if (keep) pcm.push(downsample(s, rate));
  };
  source.connect(tap);
  tap.connect(ctx.destination); // a ScriptProcessor only runs while connected; it writes silence
  media.start(1000);
  started = Date.now();
  recorder.on = true;
  recorder.label = t.label;
  recorder.seconds = 0;
  recorder.message = '';
  timer = setInterval(() => {
    recorder.seconds = (Date.now() - started) / 1000;
    if (recorder.seconds >= MAX_NOTE_SECONDS) stopNote(); // 5 minutes: stops by itself
  }, 200);
  return '';
}

/** Stops recording; the note is saved and its sheet opens. */
export function stopNote(): void {
  if (media && media.state !== 'inactive') media.stop();
  else release();
}

/** Stops recording and throws the recording away (a hold too short to be a note). */
export function cancelNote(): void {
  discard = true;
  stopNote();
}

async function finished() {
  const seconds = Math.min(MAX_NOTE_SECONDS, (Date.now() - started) / 1000);
  const t = take;
  const k = kind;
  const blob = new Blob(chunks, { type: k?.mime.split(';')[0] });
  const samples = joinPcm(pcm);
  chunks = [];
  pcm = [];
  take = null;
  release();
  if (discard || !t || !k || !blob.size) return;
  let id = t.rerecord;
  if (id) recorder.message = await rerecordNote(id, blob, k.ext, seconds, t.scope);
  else {
    const r = await saveRecording(blob, k.ext, seconds, { station: '', label: t.label, trip: t.trip }, t.scope);
    recorder.message = r.message;
    id = r.id;
  }
  if (!id) return;
  voice.sheet = { id, scope: t.scope };
  void transcribeNote(id, samples, t.scope);
}

/** The sheet's Re-record: records again for the note on the sheet, keeping its title, station and trip. */
export async function rerecordSheet(): Promise<void> {
  const s = voice.sheet;
  if (!s) return;
  const n = voice.list.find((x) => x.id === s.id);
  voice.sheet = null;
  await startNote({ label: n?.station_label ?? '', trip: n?.trip ?? '', scope: s.scope, rerecord: s.id });
}
```

- [ ] **Step 2: The setting.** In `apps/web/src/lib/phone-prefs.svelte.ts`:
  - Replace the header's first two lines (`// Per-device phone preferences set in Settings > Sketch: ...` through `... shows the live shot strip at all. The strip's`) with:

```ts
// Phone preferences: Settings > Sketch's symbol standard the phone picker shows (the same stored key the desktop Symbols
// panel reads) and whether the Sketch screen shows the live shot strip at all, and Settings > Survey's hold to talk for
// voice notes (which follows the account, lib/account-sync.svelte.ts). The strip's
```
  - Add `import { parseHoldToTalk } from './voice-files';` after the `symbol-palette` import.
  - After `LIVE_STRIP_KEY` add:

```ts
/** Settings > Survey > Hold to talk: the Note button records while held instead of tap to start and stop. Follows the account. */
export const HOLD_TO_TALK_KEY = 'cavecad.phone.holdToTalk';

function loadHoldToTalk(): boolean {
  try {
    return parseHoldToTalk(localStorage.getItem(HOLD_TO_TALK_KEY));
  } catch {
    return false;
  }
}
```

  - Replace the `phonePrefs` line with:

```ts
export const phonePrefs = $state<{ standard: Standard; liveStrip: boolean; holdToTalk: boolean }>({ standard: readStandard(), liveStrip: loadLiveStrip(), holdToTalk: loadHoldToTalk() });
```

  - At the end add:

```ts
export function setHoldToTalk(on: boolean): void {
  phonePrefs.holdToTalk = on;
  try {
    localStorage.setItem(HOLD_TO_TALK_KEY, on ? 'on' : 'off');
  } catch {
    /* just not remembered */
  }
}

/** Reads the kept preferences again (the account sent its copy). */
export function reloadPhonePrefs(): void {
  phonePrefs.standard = readStandard();
  phonePrefs.liveStrip = loadLiveStrip();
  phonePrefs.holdToTalk = loadHoldToTalk();
}
```

- [ ] **Step 3: It follows the person.** In `apps/web/src/lib/account-sync.svelte.ts`:
  - In the header comment replace `survey preferences (standard, accuracy check, backsights, X1 shot and sweep, X1 marks)` with `survey preferences (standard, accuracy check, backsights, X1 shot and sweep, X1 marks, hold to talk for voice notes)`.
  - Add `import { HOLD_TO_TALK_KEY, reloadPhonePrefs } from './phone-prefs.svelte';` after the `x1-marks.svelte` import.
  - In `SETTINGS` after `X1_MARKS_KEY, // what each X1 shot class draws` add `HOLD_TO_TALK_KEY, // the Note button: tap to start and stop, or hold to talk`.
  - In `settings.write`, after `reloadX1Marks();` add `reloadPhonePrefs();`.

- [ ] **Step 4: The switch.** In `apps/web/src/components/SettingsSurvey.svelte`:
  - In the header comment replace `backsights, write at once or on Accept, the units,` with `backsights, write at once or on Accept, how the Note button records (tap to start and stop, or hold to talk), the units,`.
  - Import `{ phonePrefs, setHoldToTalk } from '../lib/phone-prefs.svelte';`.
  - After the `Write at once` label add:

```svelte
  <label class="chk"><input type="checkbox" checked={phonePrefs.holdToTalk} onchange={(e) => setHoldToTalk(e.currentTarget.checked)} /> Hold to talk (voice notes)</label>
```

- [ ] **Step 5: Checks.** `cd apps/web && npm run test:voice && npm run test:account && npm run test:registry && npx svelte-check` → pass, `0 errors`.

- [ ] **Step 6: Commit.**

```bash
git add apps/web/src/lib/recorder.svelte.ts apps/web/src/lib/phone-prefs.svelte.ts apps/web/src/lib/account-sync.svelte.ts apps/web/src/components/SettingsSurvey.svelte
git commit -m "web: voice recorder (level, time, 5-minute stop, samples for the transcript); hold to talk follows the person" -m "Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>"
```

---
### Task 12: Title, station and text in the property registry

**Goal:** A voice note is a subject of the property registry: its Note is its title, its Station moves it, and its Text (the transcript) is editable where it applies, so any selection of notes (alone or with other objects) shows and edits what they share, on the desktop ribbon and the phone's settings strip.

**Files:**
- Modify: `apps/web/src/lib/properties.ts` (`SubjectType`, `GROUPS`)
- Modify: `apps/web/src/lib/note-prop.ts` (header, `NoteIO`, `NoteData`, read/write)
- Create: `apps/web/src/lib/voice-props.ts`
- Modify: `apps/web/src/lib/property-defs.ts` (types, `noteProp` data, `PROPERTIES`, `loadSubjects`)
- Modify: `apps/web/tests/properties.check.ts`
- Modify: `apps/web/src/lib/cave.svelte.ts` (`PickKind` line 44, `multi` line 59)
- Create: `apps/web/src/components/VoiceNoteTab.svelte`
- Modify: `apps/web/src/lib/inspectors.ts`
- Modify: `apps/web/src/components/Ribbon.svelte` (the `loadSubjects` call the photos plan edited, near line 192)
- Modify: `apps/web/src/components/PhoneObjectSettings.svelte`
- Test: `apps/web/tests/properties.check.ts`

**Acceptance Criteria:**
- [ ] A voice note reads its title as its Note; writing the Note to several notes writes only those that differ, through `setNoteTitle`; a voice note and a photo share exactly the Note.
- [ ] Two notes share `voice.station`; different stations read VARIOUS; only the note not already there is moved; a station has no `voice.station`.
- [ ] `voice.text` applies to a note that has text, or to any note on a device that transcribes; never to a note without text on a device that cannot (nothing about a transcript shown).
- [ ] `npm run test:properties` prints `properties ok`; `npm run test:registry` passes; `npx svelte-check` 0 errors.

**Verify:** `cd apps/web && npm run test:properties` → `properties ok`

**Steps:**

- [ ] **Step 1: Failing cases.** In `apps/web/tests/properties.check.ts`, add to the stand-in `io` object (after the photos plan's `setPhotoCaption`) the line `setNoteTitle: (id: string, t: string) => (calls.push(\`noteTitle ${id}=${t}\`), 'ok'),` and before `if (bad) process.exit(1);` add:

```ts
// A voice note: its Note is its title (lib/note-prop.ts); its Station moves it and its Text is the transcript (lib/voice-props.ts)
const voiceN = (id: string, title = ''): N => ({ type: 'voice', id, data: { voice: { title } } });
ok(real.read(voiceN('v1', 'Lead on the right')) === 'Lead on the right', 'a voice note reads its title as its Note');
calls.length = 0;
writeAll([voiceN('v2', 'old'), voiceN('v3', 'new')], real, 'new');
ok(calls.join('|') === 'noteTitle v2=new', `a title change goes to each note that differs (got ${calls.join('|')})`);
ok(commonProps([voiceN('v4'), photoN('p9')], [real]).map((p) => p.id).join() === 'note', 'a voice note and a photo share the Note');

import { voiceStationProp, voiceTextProp, type VoiceData } from '../src/lib/voice-props.ts';
type V = Subject<VoiceData>;
const vcalls: string[] = [];
const vio = {
  noteMove: (ids: string[], st: string) => (vcalls.push(`${ids.join()}>${st}`), 'ok'),
  setNoteText: (id: string, t: string) => (vcalls.push(`text ${id}=${t}`), 'ok'),
};
let transcribes = false;
const vStation = voiceStationProp<V>(vio, (s) => s.data, () => [['A', 'A1'], ['B', 'A2']]);
const vText = voiceTextProp<V>(vio, (s) => s.data, () => transcribes);
const vn = (id: string, at: string | null, text = ''): V => ({ type: 'voice', id, data: { station: at, text } });
ok(commonProps([vn('v1', 'A'), vn('v2', 'B')], [vStation]).length === 1, 'two notes share the Station setting');
ok(sharedValue([vn('v1', 'A'), vn('v2', 'B')], vStation).various, 'notes at different stations read VARIOUS');
writeAll([vn('v1', 'A'), vn('v2', 'B')], vStation, 'B');
ok(vcalls.join('|') === 'v1>B', 'only the note not already there is moved');
ok(vStation.read(vn('v3', null)) === '', 'a waiting note has no station yet');
ok(commonProps([vn('v1', 'A'), { type: 'station', id: 's', data: { station: null, text: '' } }], [vStation]).length === 0, 'a station has no voice-note Station');
ok(!vText.applies(vn('v1', 'A')), 'no transcript on this device and none kept: nothing about a transcript is shown');
ok(vText.applies(vn('v1', 'A', 'bat roost on the ceiling')), 'a transcript made on another phone is shown, and can be corrected');
transcribes = true;
ok(vText.applies(vn('v1', 'A')), 'a device that makes transcripts offers the Text');
vcalls.length = 0;
writeAll([vn('v1', 'A', 'old')], vText, 'corrected');
ok(vcalls.join('|') === 'text v1=corrected', 'the text is written through setNoteText');
```

`cd apps/web && npm run test:properties` → FAIL (`voice-props.ts` not found).

- [ ] **Step 2: Engine-free parts.**
  - `apps/web/src/lib/properties.ts`: `export type SubjectType = 'station' | 'shot' | 'drawn' | 'scan' | 'photo' | 'voice';` and append `'Voice note'` to `GROUPS` (after `'Photo'`).
  - `apps/web/src/lib/note-prop.ts`: add the header line `//  - a voice note: its title` after the photo line; in `NoteIO` add `setNoteTitle(id: string, text: string): string;`; in `NoteData` add `voice?: { title: string };`; in `read` add `if (s.type === 'voice') return d.voice!.title;` before the `scan` line; in `write` add `if (s.type === 'voice') return io.setNoteTitle(s.id, text(v));` before the `scan` line.
  - Create `apps/web/src/lib/voice-props.ts`:

```ts
// The settings of a voice note that are not its Note (a voice note's Note is its title, see note-prop.ts): which station
// it is at, and its Text (what was said: the transcript the phone made on the device itself, editable). The Text applies
// only where this device makes transcripts or the note already has text, so a device that cannot shows nothing about a
// transcript. Engine-free (the engine comes in as `VoiceIO`), so the rules are testable without the browser build.
import type { Prop, Subject } from './properties';

/** The engine calls the writes go through. */
export interface VoiceIO {
  noteMove(ids: string[], station: string): string;
  setNoteText(id: string, text: string): string;
}
/** What the settings read from a voice-note subject. */
export interface VoiceData {
  station: string | null;
  text: string;
}

/** A voice note's Station: a choice of the cave's stations; a change moves the note there (and out of waiting for a label). */
export function voiceStationProp<S extends Subject>(io: VoiceIO, data: (s: S) => VoiceData, stations: () => [string, string][]): Prop<S> {
  return {
    id: 'voice.station',
    label: 'Station',
    group: 'Voice note',
    control: 'select',
    options: stations,
    applies: (s) => s.type === 'voice',
    read: (s) => data(s).station ?? '',
    write: (s, v) => (v ? io.noteMove([s.id], String(v)) : 'error: pick a station'),
  };
}

/** A voice note's Text. `transcribes`: this device makes transcripts on the device itself. */
export function voiceTextProp<S extends Subject>(io: VoiceIO, data: (s: S) => VoiceData, transcribes: () => boolean): Prop<S> {
  return {
    id: 'voice.text',
    label: 'Text',
    group: 'Voice note',
    control: 'note',
    applies: (s) => s.type === 'voice' && (transcribes() || data(s).text !== ''),
    read: (s) => data(s).text,
    write: (s, v) => io.setNoteText(s.id, String(v ?? '')),
  };
}
```

Run `npm run test:properties` → `properties ok`.

- [ ] **Step 3: The registry.** In `apps/web/src/lib/property-defs.ts`:
  - Add `type VoiceNoteInfo` to the engine import; `import { voiceStationProp, voiceTextProp } from './voice-props';` and `import { voice } from './voice.svelte';`.
  - After the photos plan's `PhotoSubject` add `export type VoiceSubject = Subject<VoiceNoteInfo> & { type: 'voice' };` and add `| VoiceSubject` to `AnySubject`.
  - After the photos plan's `photoOf` add `const voiceOf = (s: Subject): VoiceNoteInfo => s.data as VoiceNoteInfo;`.
  - In the `noteProp(` data function add `voice: s.type === 'voice' ? { title: voiceOf(s).title } : undefined,`.
  - In `PROPERTIES` after the photos plan's `photoStationProp(...)` line add:

```ts
  voiceStationProp(engine, (s) => ({ station: voiceOf(s).station, text: voiceOf(s).text }), stationChoices),
  voiceTextProp(engine, (s) => ({ station: voiceOf(s).station, text: voiceOf(s).text }), () => voice.speech),
```

  - `loadSubjects` signature: add `voiceNotes?: string[]` to `sel`, and before `return out;`:

```ts
  if (sel.voiceNotes?.length) {
    const all = engine.noteList();
    for (const id of sel.voiceNotes) {
      const data = all.find((n) => n.id === id);
      if (data) out.push({ type: 'voice', id, data });
    }
  }
```

- [ ] **Step 4: Voice notes can be picked.** In `apps/web/src/lib/cave.svelte.ts` add `| 'voice'` to `PickKind` (after the photos plan's `'photo'`) and `|| k === 'voice'` to `multi`.

- [ ] **Step 5: The ribbon tab.** Create `apps/web/src/components/VoiceNoteTab.svelte`:

```svelte
<script lang="ts">
  // The contextual tab of picked voice notes (in the Notes panel): where each is, its title (its Note) and, where it
  // applies, its text, straight from the property registry (lib/property-defs.ts). Several picked notes show what they
  // share and change together, one undo step in the Notes panel's history.
  import PicksTab from './PicksTab.svelte';
  import { cave } from '../lib/cave.svelte';
  import { loadSubjects } from '../lib/property-defs';
  import { noteTitle } from '../lib/voice-files';

  let { part }: { part: string; kind?: string } = $props();
  const ids = $derived(cave.picks.filter((p) => p.kind === 'voice').map((p) => p.id));
  const subjects = $derived.by(() => {
    void cave.version; // read again after a change
    return loadSubjects({ stations: [], shots: [], drawn: [], voiceNotes: ids });
  });
  const what = $derived.by(() => {
    const s = subjects[0];
    if (subjects.length !== 1 || s?.type !== 'voice') return `${subjects.length} voice notes`;
    return `${noteTitle(s.data)}${s.data.station_label ? ` at ${s.data.station_label}` : ''}`;
  });
</script>

{#if part === 'info'}
  <div class="info" title={what}>{what}</div>
{:else}
  <PicksTab part={part} {subjects} />
{/if}

<style>
  .info { display: flex; align-items: center; height: 100%; max-width: 220px; font-size: 12px; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
</style>
```

In `apps/web/src/lib/inspectors.ts` import `VoiceNoteTab from '../components/VoiceNoteTab.svelte'` and add to `INSPECTORS`:

```ts
  // a voice note: its Station, Text (where it applies) and title (its Note) come from the property registry
  voice: { title: 'Voice note', groups: [{ name: 'Voice note', part: 'info' }, { name: 'Station and text', part: 'Voice note' }, { name: 'Title', part: 'Note' }], component: VoiceNoteTab },
```

- [ ] **Step 6: Several picks, desktop and phone.** In `Ribbon.svelte`, in the `loadSubjects({ ... photos: of('photo') })` call add `, voiceNotes: of('voice')`. In `PhoneObjectSettings.svelte`: after the photos plan's `photoIds` line add `const voiceIds = $derived(picks.filter((p) => p.kind === 'voice').map((p) => p.id));`; add `voiceNotes: voiceIds` to its `loadSubjects` call; in `multiTitle` replace `...count(photoIds.length, 'photo', 'photos')].join(', '));` with `...count(photoIds.length, 'photo', 'photos'), ...count(voiceIds.length, 'voice note', 'voice notes')].join(', '));`.

- [ ] **Step 7: Checks.** `cd apps/web && npm run test:properties && npm run test:registry && npx svelte-check` → `properties ok`, registry passes, `0 errors`.

- [ ] **Step 8: Commit.**

```bash
git add apps/web/src/lib/properties.ts apps/web/src/lib/note-prop.ts apps/web/src/lib/voice-props.ts apps/web/src/lib/property-defs.ts apps/web/tests/properties.check.ts apps/web/src/lib/cave.svelte.ts apps/web/src/components/VoiceNoteTab.svelte apps/web/src/lib/inspectors.ts apps/web/src/components/Ribbon.svelte apps/web/src/components/PhoneObjectSettings.svelte
git commit -m "web: voice-note title, station and text in the property registry; notes can be picked" -m "Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>"
```

---

### Task 13: The voice-note sheet, the Notes panel and Notebook > Notes

**Goal:** Build the approved mockup's viewing and editing screens. The "Voice note at <station>" sheet: play back, Title, Station, Text (growing while the phone makes it, then editable; absent where nothing about a transcript applies), the empty `note-by` slot, Re-record, Done (and Remove when opened from Notes). A dockable Notes panel on the desktop: with a station picked, that station's notes (`Notes  A4 · 2`); otherwise every note grouped by station; each row plays inline (▶/■), shows the title and `0:41 · Dec 13`, and opens the sheet; a missing recording shows a grey ▶ and `audio/…3K.m4a missing`; Add audio files… at the bottom, drop to add, own Undo and Redo. On the phone it is Notebook > Notes. A Handbook page.

**Files:**
- Create: `apps/web/src/components/VoiceNoteSheet.svelte`
- Create: `apps/web/src/panels/NotesPanel.svelte`
- Modify: `apps/web/src/lib/workspace.svelte.ts` (import after `PhotosPanel`; `PANELS` after `photos`)
- Modify: `apps/web/src/lib/capabilities.ts` (`FREE_PANELS`, `FREE_HANDBOOK`)
- Modify: `apps/web/src/lib/phone.svelte.ts` (`NotebookView`, `PANEL_TO_TAB`)
- Modify: `apps/web/src/components/PhoneNotebook.svelte`
- Create: `apps/web/src/handbook/pages/notes.md`
- Modify: `apps/web/src/handbook/index.json`
- Create: `apps/web/src/handbook/shots/notes.png`; Modify: `apps/web/src/handbook/shots.json` (both by `tools/handbook-shots.mjs`)
- Test: `apps/web/tests/capabilities.check.ts`, `apps/web/tests/handbook.check.ts`

**Acceptance Criteria:**
- [ ] View > Notes opens the panel; on the phone, Notebook shows a fourth segment (microphone) that opens Notes.
- [ ] Nothing picked, or on the phone: notes grouped by station with headers such as `A4 · 2 notes`, newest first; each row has ▶ (■ while playing), the title (`Voice note` when none) and `0:41 · Dec 13`; a missing recording shows a grey, disabled ▶ and `audio/…3K.m4a missing`.
- [ ] Desktop with a station picked: the header reads `Notes  A4 · 2`; **Add audio files…** adds recordings to A4 (dropping files on the panel does the same); a non-recording or a file over 25 MB is refused in words.
- [ ] Tapping a row picks the note (its tab on the ribbon) and opens the sheet `Voice note at A4` with player, Title, Station, the Text where it applies, Done and Remove; Remove is undone with the panel's Undo or Ctrl/Cmd+Z in the panel.
- [ ] On a device that cannot transcribe, a note without text shows no Text row anywhere.
- [ ] `npm run test:capabilities` and `npm run test:handbook` pass; `npx svelte-check` 0 errors.

**Verify:** `cd apps/web && npm run test:capabilities && npm run test:handbook && npx svelte-check` → all pass, `0 errors`

**Steps:**

- [ ] **Step 1: Register the panel and see the audits fail.** In `apps/web/src/lib/workspace.svelte.ts` import `NotesPanel from '../panels/NotesPanel.svelte';` and in `PANELS` after the photos plan's `photos` entry add `notes: { title: 'Notes', component: NotesPanel, width: 380, openWithin: 'scans' },`. Write the components of Steps 2–3, then run `cd apps/web && npm run test:capabilities && npm run test:handbook` → FAIL: `panel "notes" is classified …` and `panel "notes" has no Handbook page`.

- [ ] **Step 2: The sheet.** Create `apps/web/src/components/VoiceNoteSheet.svelte`:

```svelte
<script lang="ts">
  // "Voice note at <station>": the sheet shown after a note is recorded (it is already saved) and when a note is opened in
  // Notes. Play it back, an optional Title, the Station (changeable), the Text where this device makes transcripts or the
  // note already has text (growing while the phone makes it, then editable), the note-by slot, Re-record (after a
  // recording) and Done; Remove when opened from Notes. Title, station and text are written as edits in `scope`: the
  // same settings the property registry edits (lib/property-defs.ts), so nothing here is a setting of its own.
  import { Play, Square } from '@lucide/svelte';
  import { cave, changed } from '../lib/cave.svelte';
  import { engine, type Scope } from '../lib/engine';
  import { playNote, stopPlaying, voice } from '../lib/voice.svelte';
  import { clock, noteBy, shortNotePath } from '../lib/voice-files';

  let { id, scope, onrerecord, onremove, onclose }: { id: string; scope: Scope; onrerecord?: () => void; onremove?: () => void; onclose: () => void } = $props();
  /** The player's bars (heights in %), as in the mockup; the part played is drawn darker. */
  const BARS = [30, 60, 90, 50, 75, 35, 80, 55, 25, 65, 85, 40, 20, 70, 45, 60, 30, 75, 50, 35];
  const n = $derived(voice.list.find((x) => x.id === id) ?? null);
  let title = $state('');
  let text = $state('');
  let seeded = '';
  let seededText = '';
  $effect(() => {
    // the boxes start from the note (again when another note is shown, and when a transcript has just been written)
    if (n && seeded !== n.id) {
      seeded = n.id;
      title = n.title;
    }
    if (n && seededText !== `${n.id}|${n.text}`) {
      seededText = `${n.id}|${n.text}`;
      text = n.text;
    }
  });
  const making = $derived(voice.transcribing === id);
  /** Anything about a transcript only where this device makes them, or the note has text already. */
  const showText = $derived(!!n && (voice.speech || !!n.text || making));
  const missing = $derived(!!n && (voice.status[n.id] === 'missing' || !voice.urls[n.id]));
  const played = $derived(n && voice.playing === n.id && n.seconds ? Math.min(1, voice.position / n.seconds) : 0);
  const stations = $derived.by(() => {
    void cave.version;
    try {
      return engine.stationRows(cave.adjusted).map((r) => ({ id: r.id, label: r.station }));
    } catch {
      return [];
    }
  });
  let message = $state('');
  const said = (r: string) => (message = r === 'ok' ? '' : r.replace(/^error: /, ''));

  function saveTitle() {
    if (!n || title.trim() === n.title) return;
    said(engine.setNoteTitle(n.id, title, scope));
    changed();
  }
  function saveText() {
    if (!n || making || text.trim() === n.text) return;
    said(engine.setNoteText(n.id, text, scope));
    changed();
  }
  function move(station: string) {
    if (!n || !station || station === n.station) return;
    said(engine.noteMove([n.id], station, scope));
    changed();
  }
  function leave(then: () => void) {
    saveTitle();
    saveText();
    stopPlaying();
    then();
  }
  function remove() {
    if (!n) return;
    stopPlaying();
    said(engine.noteRemove([n.id], scope));
    changed();
    onremove?.();
  }
</script>

{#if n}
  <div class="veil" role="presentation" onclick={() => leave(onclose)}></div>
  <div class="sheet" role="dialog" aria-label="Voice note at {n.station_label}">
    <header>
      {#if onrerecord}<button class="ghost" onclick={() => leave(onrerecord)}>Re-record</button>{:else}<span></span>{/if}
      <b>Voice note at {n.station_label || 'no station'}</b>
      <button class="done" onclick={() => leave(onclose)}>Done</button>
    </header>
    <div class="player">
      <button class="play" disabled={missing} aria-label={voice.playing === n.id ? 'Stop' : 'Play'} onclick={() => playNote(n.id)}>
        {#if voice.playing === n.id}<Square size={14} />{:else}<Play size={14} />{/if}
      </button>
      <div class="bar" aria-hidden="true">{#each BARS as h, i (i)}<i class:p={i / BARS.length < played} style:height="{h}%"></i>{/each}</div>
      <span class="meta">{missing ? (voice.status[n.id] === 'loading' ? 'Loading…' : `${shortNotePath(n.path)} missing`) : clock(n.seconds)}</span>
    </div>
    <label class="f"><span>Title</span><input bind:value={title} placeholder="Optional" onblur={saveTitle} onkeydown={(e) => e.key === 'Enter' && e.currentTarget.blur()} /></label>
    <label class="f">
      <span>Station</span>
      <select value={n.station ?? ''} onchange={(e) => move(e.currentTarget.value)}>
        {#if !n.station}<option value="">{n.station_label ? `Waiting for ${n.station_label}` : 'Pick a station'}</option>{/if}
        {#each stations as s (s.id)}<option value={s.id}>{s.label}</option>{/each}
      </select>
    </label>
    {#if showText}
      <label class="f">
        <span>Text{#if making} <em>(being made on this device…)</em>{/if}</span>
        {#if making}
          <textarea readonly rows="3" value={voice.partial}></textarea>
        {:else}
          <textarea bind:value={text} rows="3" placeholder="What was said" onblur={saveText}></textarea>
        {/if}
      </label>
    {/if}
    <!-- the note-by slot: empty until the trips plan (Part E) fills noteBy() -->
    {#if noteBy(n)}<p class="meta by" data-slot="note-by">{noteBy(n)}</p>{/if}
    {#if onremove}<button class="rm" onclick={remove}>Remove</button>{/if}
    {#if message}<p class="msg" role="status">{message}</p>{/if}
  </div>
{/if}

<style>
  .veil { position: fixed; inset: 0; background: rgba(0, 0, 0, 0.35); z-index: 40; }
  .sheet { position: fixed; left: 0; right: 0; bottom: 0; z-index: 41; max-height: 88%; overflow: auto; display: flex; flex-direction: column; gap: 10px; padding: 12px 14px calc(16px + env(safe-area-inset-bottom)); background: var(--panel); border-radius: 14px 14px 0 0; box-shadow: 0 -4px 18px rgba(0, 0, 0, 0.2); max-width: 560px; margin: 0 auto; }
  header { display: flex; justify-content: space-between; align-items: center; }
  header button { min-height: 40px; padding: 0 10px; border: 0; background: none; color: var(--accent); font: inherit; cursor: pointer; }
  header .done { font-weight: 700; }
  .player { display: flex; align-items: center; gap: 10px; padding: 8px 10px; border: 1px solid var(--line); border-radius: 10px; background: var(--panel-2); }
  .play { width: 36px; height: 36px; flex: none; display: grid; place-items: center; border: 0; border-radius: 50%; background: var(--accent); color: #fff; cursor: pointer; }
  .play:disabled { background: var(--muted); opacity: 0.6; }
  .bar { flex: 1; height: 26px; display: flex; align-items: center; gap: 2px; }
  .bar i { flex: 1; background: var(--accent); opacity: 0.45; border-radius: 2px; }
  .bar i.p { opacity: 1; }
  .f { display: flex; flex-direction: column; gap: 4px; font-size: 12px; color: var(--muted); }
  .f input, .f select, .f textarea { min-height: 40px; font: inherit; font-size: 15px; color: var(--text); }
  .f em { font-style: normal; }
  .meta { margin: 0; font-size: 12px; color: var(--muted); white-space: nowrap; }
  .rm { align-self: flex-start; min-height: 40px; border: 0; background: none; color: #e5484d; font: inherit; cursor: pointer; }
  .msg { margin: 0; font-size: 12px; }
</style>
```

- [ ] **Step 3: The panel.** Create `apps/web/src/panels/NotesPanel.svelte`:

```svelte
<script lang="ts">
  // The Notes panel, and on the phone Notebook > Notes. On the desktop with a station picked (on the Map, in Stations, or
  // by its microphone mark): that station's voice notes, Add audio files… and the panel's own Undo and Redo; recordings
  // dropped on the panel are added to that station. With nothing picked, and always on the phone: every note grouped by
  // station ("A4 · 2 notes"), newest first. Each row plays inline (one note at a time) and opens the note's sheet
  // (title, station, text where it applies, Remove). A missing recording names its file and cannot play.
  import type { Snippet } from 'svelte';
  import { Play, Plus, Square, Trash2 } from '@lucide/svelte';
  import PanelUndo from '../components/PanelUndo.svelte';
  import VoiceNoteSheet from '../components/VoiceNoteSheet.svelte';
  import { cave, changed, clearPick, setPick } from '../lib/cave.svelte';
  import { engine, type VoiceNoteInfo } from '../lib/engine';
  import { phone } from '../lib/phone.svelte';
  import { addNotes, playNote, voice } from '../lib/voice.svelte';
  import { groupNotes, noteMeta, noteTitle, shortNotePath } from '../lib/voice-files';

  let { compact = false, lead }: { compact?: boolean; lead?: Snippet } = $props();

  /** The station whose notes are shown ('' for every note): follows the picked station, kept while a note is picked. */
  let at = $state('');
  $effect(() => {
    const picks = cave.picks;
    const s = picks.find((p) => p.kind === 'station')?.id;
    if (s) at = s;
    else if (!picks.length) at = '';
  });
  const atLabel = $derived.by(() => {
    void cave.version;
    try {
      return at ? (engine.stationDetail(at, cave.adjusted)?.label ?? '') : '';
    } catch {
      return '';
    }
  });
  const desk = $derived(!compact && !phone.on);
  const one = $derived(desk && !!at);
  const here = $derived(at ? voice.list.filter((n) => n.station === at) : []);
  const groups = $derived(groupNotes(voice.list));
  const picked = $derived(cave.picks.filter((p) => p.kind === 'voice').map((p) => p.id));
  let open = $state('');
  let input: HTMLInputElement;
  let message = $state('');

  async function add(files: FileList | File[] | null | undefined) {
    if (!files?.length) return;
    if (!at) {
      message = 'Pick a station first: a voice note is kept at a station.';
      return;
    }
    message = await addNotes([...files], { station: at, label: '', trip: '' }, 'notes'); // '': the trip that reached the station
  }
  function show(n: VoiceNoteInfo) {
    setPick('voice', n.id); // its Station, Text and title on the ribbon
    open = n.id;
  }
  function remove(ids: string[]) {
    const r = engine.noteRemove(ids);
    message = r === 'ok' ? '' : r.replace(/^error: /, '');
    clearPick();
    changed();
  }
  function onKey(e: KeyboardEvent) {
    if (!(e.ctrlKey || e.metaKey) || e.key.toLowerCase() !== 'z') return;
    e.preventDefault();
    if (e.shiftKey ? engine.redo('notes') : engine.undo('notes')) changed();
  }
  const missing = (n: VoiceNoteInfo) => voice.status[n.id] === 'missing' || !voice.urls[n.id];
</script>

{#snippet row(n: VoiceNoteInfo)}
  <div class="item">
    <button class="play" disabled={missing(n)} aria-label={voice.playing === n.id ? `Stop ${noteTitle(n)}` : `Play ${noteTitle(n)}`} onclick={() => playNote(n.id)}>
      {#if voice.playing === n.id}<Square size={12} />{:else}<Play size={12} />{/if}
    </button>
    <button class="txt" class:on={picked.includes(n.id)} onclick={() => show(n)}>
      <b>{noteTitle(n)}</b>
      <!-- noteMeta ends with the note-by slot (noteBy(), empty until the trips plan) -->
      <small>{missing(n) ? (voice.status[n.id] === 'loading' ? 'Loading…' : `${shortNotePath(n.path)} missing`) : noteMeta(n)}</small>
    </button>
  </div>
{/snippet}

<!-- svelte-ignore a11y_no_noninteractive_element_interactions: the panel takes Ctrl/Cmd+Z for its own history; recordings can be dropped on it -->
<div
  class="panel"
  class:compact
  role="region"
  aria-label="Notes"
  tabindex="-1"
  onkeydown={onKey}
  ondragover={(e) => e.preventDefault()}
  ondrop={(e) => {
    e.preventDefault();
    if (desk) void add(e.dataTransfer?.files);
  }}
>
  <div class="bar">
    {#if lead}{@render lead()}{/if}
    <span class="pt">Notes {#if one}<span>{atLabel} · {here.length}</span>{/if}</span>
    {#if one}<button onclick={() => (at = '')}>All</button>{/if}
    <span class="grow"></span>
    {#if picked.length}<button onclick={() => remove(picked)} title="Take the picked notes out of the cave (Undo brings them back)"><Trash2 size={15} /> Remove</button>{/if}
    <PanelUndo scope="notes" label="in Notes" />
  </div>
  {#if message || voice.message}<p class="msg" role="status">{message || voice.message}</p>{/if}
  <div class="body">
    {#if one}
      {#each here as n (n.id)}{@render row(n)}{:else}<p class="empty">No voice notes at {atLabel} yet.</p>{/each}
    {:else if !voice.list.length}
      <p class="empty">No voice notes yet. Press Note on the phone’s Survey or Sketch screen to record one at the station you stand at{#if desk}, or pick a station and choose Add audio files…{/if}.</p>
    {:else}
      {#each groups as g (g.key)}
        <div class="gh">{g.title}</div>
        {#each g.notes as n (n.id)}{@render row(n)}{/each}
      {/each}
    {/if}
    {#if desk}
      <button class="addf" disabled={voice.busy || !at} onclick={() => input.click()} title={at ? `Add recordings to ${atLabel} (or drop them here)` : 'Pick a station first'}><Plus size={15} /> Add audio files…</button>
      <input bind:this={input} type="file" accept="audio/*,.m4a,.aac,.mp3,.wav,.ogg,.opus,.webm,.flac,.caf,.amr,.3gp" multiple hidden onchange={(e) => { void add(e.currentTarget.files); e.currentTarget.value = ''; }} />
    {/if}
  </div>
</div>
{#if open}<VoiceNoteSheet id={open} scope="notes" onremove={() => (open = '')} onclose={() => (open = '')} />{/if}

<style>
  .panel { position: relative; display: flex; flex-direction: column; height: 100%; min-height: 0; outline: none; }
  .bar { display: flex; align-items: center; gap: 6px; padding: 4px 6px; border-bottom: 1px solid var(--line); flex: none; }
  .bar button { display: inline-flex; align-items: center; gap: 4px; }
  .pt { font-size: 12px; font-weight: 600; white-space: nowrap; }
  .pt span { font-weight: 400; color: var(--muted); }
  .grow { flex: 1; }
  .msg { margin: 4px 8px; font-size: 12px; color: var(--muted); }
  .body { flex: 1; min-height: 0; overflow: auto; display: flex; flex-direction: column; }
  .gh { padding: 8px 12px 2px; font-size: 11px; font-weight: 600; color: var(--muted); }
  .item { display: flex; gap: 10px; align-items: center; padding: 6px 12px; border-bottom: 1px solid var(--line); }
  .play { width: 30px; height: 30px; flex: none; display: grid; place-items: center; border: 0; border-radius: 50%; background: var(--accent); color: #fff; cursor: pointer; }
  .play:disabled { background: var(--muted); opacity: 0.6; cursor: default; }
  .txt { flex: 1; min-width: 0; display: flex; flex-direction: column; align-items: flex-start; padding: 2px 0; border: 0; background: none; color: var(--text); font: inherit; text-align: left; cursor: pointer; }
  .txt.on b { color: var(--accent); }
  .txt b { font-size: 13px; font-weight: 600; max-width: 100%; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .txt small { font-size: 11px; color: var(--muted); }
  .addf { margin: 10px; min-height: 28px; display: inline-flex; align-items: center; justify-content: center; gap: 4px; font-size: 12px; }
  .empty { margin: 10px 12px; font-size: 12px; color: var(--muted); }
  .compact .bar { min-height: var(--p-hit, 40px); }
  .compact .item { min-height: var(--p-row, 44px); }
</style>
```

- [ ] **Step 4: Classify and document.** In `apps/web/src/lib/capabilities.ts` add `'notes'` to the end of `FREE_PANELS` and of `FREE_HANDBOOK`. Create `apps/web/src/handbook/pages/notes.md`:

```markdown
# Notes

The Notes panel holds the voice notes recorded at stations: say what you see instead of writing it with muddy hands. Each note belongs to a station and a trip, and keeps a title and, where your phone can make one on the phone itself, the words you said as text.

## When you reach for it

- You want to say what a lead, a formation or a hazard is like without stopping to write.
- You want to hear what someone said at a station on an earlier trip.
- You have recordings from another recorder to attach to a station on the desktop.

![The Notes panel](notes.png)

## How to use it

1. On the phone, press **Note** at the bottom of the Survey screen (or in the Sketch bar) and talk. Press it again to stop. With **Settings > Survey > Hold to talk** on, hold the button while you talk instead. A red bar shows the station, how loud it hears you and the time. You can keep surveying while it records; a shot from the instrument still lands. A note stops by itself after 5 minutes.
2. When it stops, the note is saved, and a sheet opens: play it back, type a title if you like, change the station if it is wrong, press **Re-record** to say it again, or **Done** to go back to surveying.
3. Where your device can turn speech into text on the device itself (an iPhone, iPad or Mac that supports it, or an Android phone with Android 13 or later), the sheet also shows **Text**: the words appear while the device makes them, and you can correct them. The recording never leaves the device to be transcribed. Where the device cannot do this, only the recording is kept.
4. To hear notes on the phone, open [Notebook](notebook) and choose the microphone button. Notes are grouped by station, newest first. Press ▶ to play one.
5. On the desktop, open **Notes** from the View tab. Pick a station on the [Map](map) or in [Stations](stations) to see its notes. Choose **Add audio files…** (or drop recordings on the panel) to attach recordings to that station. A Mac that can make text on the Mac itself makes it for these too.
6. Tap a note to open it: change its title, station or text, or **Remove** it. **Undo** in the panel brings it back. A picked note's **Station**, **Text** and its **Note** (the title) are also on the ribbon.

On the Map, a small purple microphone beside a station means it has voice notes, with a number when there is more than one. Click it to open them here. Map menu > Survey > **Notes** hides the microphones.

## What can go wrong

- **"… missing"** with a grey ▶: the recording is not where the cave keeps it, for example the cave was copied without its `audio` folder. The note stays. Put the file back and it plays again.
- **"This device cannot play that recording's type"**: a note recorded on Android (WebM) on an older iPhone. Play it on another device.
- **No Text row**: this device cannot make text on the device itself, and the note has none.
- **"CaveCAD may not use the microphone"**: allow the microphone for CaveCAD in the phone's settings.
- **"Waiting for …"**: the note was recorded before its station was surveyed. It moves to the station as soon as one with that name exists.

## Related

- [Photos](photos)
- [Stations](stations)
- [Map](map)
```

In `apps/web/src/handbook/index.json`, after the object whose `"id"` is `"photos"`, insert:

```json
  {
    "id": "notes",
    "group": "Panels",
    "title": "Notes",
    "panel": "notes"
  },
```

- [ ] **Step 5: The phone.** In `apps/web/src/lib/phone.svelte.ts`: `export type NotebookView = 'notebook' | 'stations' | 'photos' | 'notes';` and in `PANEL_TO_TAB` after the photos plan's `photos` entry add `notes: { tab: 'notebook', notebook: 'notes' },`. In `apps/web/src/components/PhoneNotebook.svelte`:
  - Import `Mic` beside `BookOpen, Table2, Images`, and import `NotesPanel from '../panels/NotesPanel.svelte'`.
  - Add `{ id: 'notes', title: 'Notes', panel: NotesPanel },` to `VIEWS` after the photos entry.
  - Set the switch's `aria-label="Notebook, stations, photos or notes"`.
  - Make the icon line `{#if v.id === 'notebook'}<BookOpen size={18} />{:else if v.id === 'stations'}<Table2 size={18} />{:else if v.id === 'photos'}<Images size={18} />{:else}<Mic size={18} />{/if}`.

- [ ] **Step 6: The screenshot.**
  1. Start the dev server: `cd apps/web && npm run dev` (port 5173).
  2. Open Pitfall Cave as your own copy, pick A4 and add two short recordings (any `.m4a` or `.mp3`) with Add audio files…; title one `Lead on the right, needs rope`.
  3. From the repo root, run `node tools/handbook-shots.mjs http://localhost:5173`.
  4. Keep only the new shot: `git checkout -- $(git diff --name-only apps/web/src/handbook/shots | grep -v 'notes.png')`.
  5. Keep `apps/web/src/handbook/shots.json`.

- [ ] **Step 7: Checks.** `cd apps/web && npm run test:capabilities && npm run test:handbook && npm run test:docktidy && npx svelte-check` → all pass, `0 errors`.

- [ ] **Step 8: Commit.**

```bash
git add apps/web/src/components/VoiceNoteSheet.svelte apps/web/src/panels/NotesPanel.svelte apps/web/src/lib/workspace.svelte.ts apps/web/src/lib/capabilities.ts apps/web/src/lib/phone.svelte.ts apps/web/src/components/PhoneNotebook.svelte apps/web/src/handbook/pages/notes.md apps/web/src/handbook/index.json apps/web/src/handbook/shots/notes.png apps/web/src/handbook/shots.json
git commit -m "web: Notes panel, voice-note sheet, Notebook > Notes on the phone" -m "Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>"
```

---

### Task 14: The Note button, the red bar and the after-note sheet

**Goal:** The phone's Survey screen has **Note** beside Photo in its bottom strip, and the Sketch bar has a microphone beside the camera. Tap starts and tap stops (or, with Hold to talk, press and hold). While recording the button is a red **Stop** and a red bar under the tab row shows `Recording at A4`, a level meter and the time, on every screen, so surveying and sketching carry on. When it stops, the "Voice note at A4" sheet opens with Re-record and Done.

**Files:**
- Create: `apps/web/src/components/NoteButton.svelte`
- Create: `apps/web/src/components/RecordingBar.svelte`
- Modify: `apps/web/src/components/PhoneShell.svelte` (imports; the bar after the `.tabs` row; the sheet after `</main>`)
- Modify: `apps/web/src/panels/SurveyPanel.svelte` (after the photos plan's `<CameraButton scope="notebook" strip />`)
- Modify: `apps/web/src/components/PhoneSketch.svelte` (the `.tools` the photos plan filled)
- Test: `npx svelte-check`; behaviour by hand in Task 17

**Acceptance Criteria:**
- [ ] The Survey strip reads Undo last shot · Next station · Photo · Note; the Sketch bar shows the camera and the microphone.
- [ ] Tap mode: one tap starts, the next stops. Hold to talk: press starts, release stops; a hold under 0.6 s is thrown away with "Hold the button while you talk."; releasing before the microphone permission is answered records nothing.
- [ ] While recording, the red bar shows the standing station, a moving level meter and `m:ss`, with Stop; switching to Sketch or Notebook keeps it; a shot taken meanwhile lands in the notebook.
- [ ] After stopping, the sheet titled `Voice note at <station>` opens on any screen; Re-record records again for the same note; Done closes it.
- [ ] With no standing station (and not recording) the button is disabled; where this browser cannot record, it is disabled with a reason in its title.
- [ ] The add is undoable with the Survey bar's Undo (scope `notebook`), or on Sketch with the active view's Undo.

**Verify:** `cd apps/web && npx svelte-check && npm run test:voice && npm run test:phonesurvey` → `0 errors`, `voice ok`, phonesurvey passes

**Steps:**

- [ ] **Step 1: Write** `apps/web/src/components/NoteButton.svelte`:

```svelte
<script lang="ts">
  // The phone's Note button (Survey action strip, beside Photo; Sketch bar). Tap to start and tap again to stop, or,
  // with Settings > Survey > Hold to talk, record while it is held. It records at the station stood at
  // (`survey.standing`) on the session's trip, saved as one undo step in `scope`. While recording it is a red Stop, and
  // the red bar (RecordingBar.svelte, shown by the phone shell) shows the station, the level and the time; surveying
  // keeps working. When it stops the note is saved and its sheet opens (VoiceNoteSheet.svelte, shown by the phone shell).
  import { Mic, Square } from '@lucide/svelte';
  import type { Scope } from '../lib/engine';
  import { survey } from '../lib/survey.svelte';
  import { cave } from '../lib/cave.svelte';
  import { phonePrefs } from '../lib/phone-prefs.svelte';
  import { canRecord, cancelNote, recorder, startNote, stopNote } from '../lib/recorder.svelte';
  import { MIN_HOLD_MS, pressAction } from '../lib/voice-files';

  let { scope, strip = false }: { scope: Scope; strip?: boolean } = $props();
  const able = canRecord();
  let downAt = 0;
  let held = false;
  let hint = $state('');
  let hintTimer: ReturnType<typeof setTimeout> | undefined;
  const say = (m: string) => {
    hint = m;
    clearTimeout(hintTimer);
    hintTimer = setTimeout(() => (hint = ''), 5000);
  };
  $effect(() => () => clearTimeout(hintTimer));

  async function act(phase: 'down' | 'up' | 'click') {
    const hold = phonePrefs.holdToTalk;
    if (phase === 'down') held = true;
    if (phase === 'up') held = false;
    const what = pressAction(hold, phase, recorder.on);
    if (what === 'start') {
      downAt = Date.now();
      const no = await startNote({ label: survey.standing, trip: cave.trip, scope, rerecord: '' });
      if (no) say(no);
      else if (hold && !held) {
        cancelNote(); // let go while the phone asked for the microphone
        say('Hold the button while you talk.');
      }
    } else if (what === 'stop') {
      if (hold && Date.now() - downAt < MIN_HOLD_MS) {
        cancelNote();
        say('Hold the button while you talk.');
      } else stopNote();
    }
  }
</script>

<span class="note" class:strip>
  <button
    class:rec={recorder.on}
    aria-pressed={recorder.on}
    aria-label={recorder.on ? 'Stop recording' : `Record a voice note at ${survey.standing || 'the station'}`}
    title={!able ? 'This browser cannot record voice notes' : phonePrefs.holdToTalk ? 'Hold while you talk' : recorder.on ? 'Stop recording' : 'Record a voice note at the station you stand at'}
    disabled={!able || (!recorder.on && !survey.standing)}
    onclick={() => void act('click')}
    onpointerdown={(e) => {
      if (!phonePrefs.holdToTalk) return;
      e.currentTarget.setPointerCapture(e.pointerId);
      void act('down');
    }}
    onpointerup={() => void act('up')}
    onpointercancel={() => void act('up')}
    oncontextmenu={(e) => e.preventDefault()}
  >
    {#if recorder.on}<Square size={16} />{#if strip}<span>Stop</span>{/if}{:else}<Mic size={18} />{#if strip}<span>Note</span>{/if}{/if}
  </button>
  {#if hint || (recorder.message && !recorder.on)}<span class="msg" role="status">{hint || recorder.message}</span>{/if}
</span>

<style>
  .note { position: relative; display: inline-flex; flex: none; }
  .note.strip { flex: 1 1 0; min-width: 0; }
  .note button { min-width: var(--p-hit, 40px); min-height: var(--p-hit, 40px); display: inline-flex; align-items: center; justify-content: center; gap: 6px; touch-action: manipulation; user-select: none; -webkit-user-select: none; -webkit-touch-callout: none; cursor: pointer; }
  .note:not(.strip) button { padding: 0; border: 0; border-radius: var(--p-radius, 6px); background: none; color: var(--text); }
  .note.strip button { flex: 1; }
  .note button.rec { background: #d92d20; border-color: #d92d20; color: #fff; font-weight: 600; }
  .note button:disabled { opacity: 0.35; }
  .msg { position: absolute; bottom: 100%; right: 0; z-index: 5; width: max-content; max-width: 260px; padding: 4px 8px; border-radius: 6px; background: var(--panel); border: 1px solid var(--line); font-size: 12px; }
</style>
```

- [ ] **Step 2: Write** `apps/web/src/components/RecordingBar.svelte`:

```svelte
<script lang="ts">
  // The red bar shown while a voice note records, under the phone's tab row on every screen (Survey, Sketch, Notebook),
  // so surveying and sketching carry on: the station it records at, a level meter, the time and Stop.
  import { Square } from '@lucide/svelte';
  import { recorder, stopNote } from '../lib/recorder.svelte';
  import { MAX_NOTE_SECONDS, clock } from '../lib/voice-files';
</script>

<div class="recbar" role="status" aria-label="Recording at {recorder.label || 'the station'}">
  <span class="top">
    <span class="dot"></span><b>Recording at {recorder.label || 'the station'}</b>
    <span class="time">{clock(recorder.seconds)}{#if recorder.seconds > MAX_NOTE_SECONDS - 30} of {clock(MAX_NOTE_SECONDS)}{/if}</span>
    <button onclick={stopNote} aria-label="Stop recording"><Square size={14} /> Stop</button>
  </span>
  <span class="wave" aria-hidden="true">{#each recorder.levels as l, i (i)}<i style:height="{Math.max(8, Math.round(l * 100))}%"></i>{/each}</span>
</div>

<style>
  .recbar { flex: none; display: flex; flex-direction: column; gap: 6px; margin: 6px 8px 0; padding: 8px 10px; border-radius: 10px; background: #fdecea; color: #d92d20; }
  .top { display: flex; align-items: center; gap: 8px; font-size: 13px; }
  .top b { flex: 1; min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .dot { width: 10px; height: 10px; flex: none; border-radius: 50%; background: #d92d20; animation: blink 1s steps(2) infinite; }
  .time { font-variant-numeric: tabular-nums; }
  button { min-height: 36px; display: inline-flex; align-items: center; gap: 4px; padding: 0 10px; border: 0; border-radius: 8px; background: #d92d20; color: #fff; font: inherit; font-weight: 600; cursor: pointer; }
  .wave { height: 26px; display: flex; align-items: center; gap: 2px; }
  .wave i { flex: 1; background: #d92d20; opacity: 0.75; border-radius: 2px; }
  @keyframes blink { to { opacity: 0.3; } }
  @media (prefers-reduced-motion: reduce) { .dot { animation: none; } }
</style>
```

- [ ] **Step 3: The phone shell.** In `apps/web/src/components/PhoneShell.svelte`:
  - Add imports: `import RecordingBar from './RecordingBar.svelte';`, `import VoiceNoteSheet from './VoiceNoteSheet.svelte';`, `import { recorder, rerecordSheet } from '../lib/recorder.svelte';`, `import { voice } from '../lib/voice.svelte';`.
  - Between the closing `</div>` of `<div class="tabs" ...>` and `<main class="panes">` add:

```svelte
  <!-- a voice note being recorded: shown on every screen, so surveying and sketching carry on (Note button) -->
  {#if recorder.on}<RecordingBar />{/if}
```

  - After `</main>` add:

```svelte
  <!-- the sheet after a voice note: on every screen, since the note may have been started on another -->
  {#if voice.sheet}
    <VoiceNoteSheet id={voice.sheet.id} scope={voice.sheet.scope} onrerecord={() => void rerecordSheet()} onclose={() => (voice.sheet = null)} />
  {/if}
```

- [ ] **Step 4: Place the button.**
  - In `apps/web/src/panels/SurveyPanel.svelte` import `NoteButton from '../components/NoteButton.svelte'` and put `<NoteButton scope="notebook" strip />` right after the photos plan's `<CameraButton scope="notebook" strip />`. The strip now reads: Undo last shot · Next station · Photo · Note.
  - In `apps/web/src/components/PhoneSketch.svelte` import it and replace `<div class="tools"><CameraButton scope={current.id} /></div>` with `<div class="tools"><CameraButton scope={current.id} /><NoteButton scope={current.id} /></div>`.

- [ ] **Step 5: Checks.** `cd apps/web && npx svelte-check && npm run test:voice && npm run test:phonesurvey` → `0 errors`, both pass. Then in the dev server at phone size (Browser pane, mobile preset; Chrome asks for the microphone):
  - The Survey strip shows Photo and Note, and the four buttons fit at 375 px; the Sketch bar shows the camera and the microphone.
  - Tap Note: the red bar appears under the tabs with `Recording at <station>`, a moving meter and the time. Switch to Sketch: the bar stays. Tap Stop: the sheet opens titled with the station; Done closes it.
  - The top tab row still fits at 375 px.

- [ ] **Step 6: Commit.**

```bash
git add apps/web/src/components/NoteButton.svelte apps/web/src/components/RecordingBar.svelte apps/web/src/components/PhoneShell.svelte apps/web/src/panels/SurveyPanel.svelte apps/web/src/components/PhoneSketch.svelte
git commit -m "web: phone Note button (tap or hold), red recording bar on every screen, the after-note sheet" -m "Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>"
```

---
### Task 15: Microphone marks on the Map and the Notes toggle

**Goal:** The desktop Map draws a purple microphone mark beside each station that has voice notes (to the right of the camera mark when the station has photos), with the count when there is more than one. Clicking a mark picks the station and shows the Notes panel. Map menu > Survey > **Notes**, right after Photos, hides the marks only.

**Files:**
- Create: `apps/web/src/lib/viewport/voice-mark.ts`
- Modify: `apps/web/tests/voice.check.ts` (mark offset and hit test)
- Modify: `apps/web/src/lib/viewport/cave-view.ts` (field beside the photos plan's `photoMarks`; `setVoiceMarks`, `voiceMarkAt` after `photoMarkAt`; drawing after the camera marks)
- Modify: `apps/web/src/components/Viewport3D.svelte` (effect after the photos plan's camera-mark effect; `items` in `onUp`; Survey group of the Map menu)
- Test: `apps/web/tests/voice.check.ts`

**Acceptance Criteria:**
- [ ] `voiceMarkDx(false) === 12`, `voiceMarkDx(true) === 40`; `onVoiceMark` is true on the mark, false on the station and false on the camera mark's place.
- [ ] Pitfall Cave with two notes at A4 and one at A2: the A4 mark shows `2`, A2 has a mark with no number; at a station with photos the microphone sits right of the camera and its count.
- [ ] Clicking a mark picks the station and opens Notes (desktop) or Notebook > Notes (phone).
- [ ] Map menu > Survey lists **Notes** right after **Photos**. Unticking it hides the microphone marks; stations, labels, legs and camera marks stay.
- [ ] `npm run test:voice` passes; `npx svelte-check` 0 errors.

**Verify:** `cd apps/web && npm run test:voice && npx svelte-check` → `voice ok`, `0 errors`

**Steps:**

- [ ] **Step 1: Failing check.** Append to `apps/web/tests/voice.check.ts` before `if (bad) process.exit(1);`:

```ts
import { VOICE_MARK_DY, onVoiceMark, voiceMarkDx } from '../src/lib/viewport/voice-mark.ts';
ok(voiceMarkDx(false) === 12 && voiceMarkDx(true) === 40, 'the microphone sits where the camera would, or right of it');
ok(onVoiceMark(112, 100 + VOICE_MARK_DY, 100, 100, false), 'a click on the microphone mark hits it');
ok(onVoiceMark(140, 100 + VOICE_MARK_DY, 100, 100, true) && !onVoiceMark(112, 100 + VOICE_MARK_DY, 100, 100, true), 'beside a camera mark, the camera place is not the microphone');
ok(!onVoiceMark(100, 100, 100, 100, false), 'a click on the station itself is not the mark');
```

`npm run test:voice` → `ERR_MODULE_NOT_FOUND ... voice-mark.ts`.

- [ ] **Step 2: Write** `apps/web/src/lib/viewport/voice-mark.ts`:

```ts
// The microphone mark the Map draws beside a station that has voice notes (Map menu > Survey > Notes hides them), with
// the count when there is more than one: where it sits from the station (where a camera mark would, or right of the
// camera mark and its count when the station has photos), whether a click is on it, and the drawing. Pixel maths only.

/** The mark's colour (the mockup's purple, apart from the camera mark's accent). */
export const VOICE_COLOR = '#7a3fd0';
/** How far up from its station the mark sits, in screen pixels (level with the camera mark). */
export const VOICE_MARK_DY = -12;
/** How near (pixels) a click must be to the mark's middle. */
export const VOICE_MARK_HIT = 8;

/** How far right of its station the mark sits: right of the camera mark and its count when the station has photos. */
export function voiceMarkDx(hasPhotos: boolean): number {
  return hasPhotos ? 40 : 12;
}

/** True when the screen point (x, y) is on the mark of a station drawn at (sx, sy). */
export function onVoiceMark(x: number, y: number, sx: number, sy: number, hasPhotos: boolean): boolean {
  return Math.hypot(x - (sx + voiceMarkDx(hasPhotos)), y - (sy + VOICE_MARK_DY)) <= VOICE_MARK_HIT;
}

/** A small microphone in a circle centred at (x, y), in the current stroke (and the fill behind it), with `count` beside it when over one. */
export function drawMicMark(g: CanvasRenderingContext2D, x: number, y: number, count: number): void {
  g.beginPath();
  g.arc(x, y, 6.5, 0, Math.PI * 2);
  g.fill();
  g.stroke();
  const fill = g.fillStyle;
  g.fillStyle = g.strokeStyle;
  g.beginPath();
  g.roundRect(x - 1.5, y - 3.5, 3, 5, 1.5);
  g.fill();
  g.beginPath();
  g.arc(x, y, 2.6, 0, Math.PI);
  g.stroke();
  if (count > 1) {
    g.font = '9px system-ui, sans-serif';
    g.fillText(String(count), x + 9, y + 3);
  }
  g.fillStyle = fill;
}
```

Run `npm run test:voice` → `voice ok`.

- [ ] **Step 3: The view.** In `apps/web/src/lib/viewport/cave-view.ts`:
  - Import `{ VOICE_COLOR, VOICE_MARK_DY, drawMicMark, onVoiceMark, voiceMarkDx } from './voice-mark';`.
  - After the photos plan's `photoAim` field add:

```ts
  /** Stations with voice notes and how many: a microphone mark is drawn beside each (empty when Map menu > Notes is off). */
  private voiceMarks = new Map<string, number>();
```

  - After the photos plan's `photoMarkAt` method add:

```ts
  /** The stations with voice notes (station id to count), whose microphone marks are drawn beside them. */
  setVoiceMarks(counts: Record<string, number>) {
    this.voiceMarks = new Map(Object.entries(counts));
    this.requestRender();
  }

  /** The station whose microphone mark is under a screen point, or null. */
  voiceMarkAt(clientX: number, clientY: number): { id: string; label: string } | null {
    const s = this.data;
    if (!s || !this.voiceMarks.size) return null;
    const rect = this.canvas.getBoundingClientRect();
    const x = clientX - rect.left;
    const y = clientY - rect.top;
    for (const st of s.stations) {
      if (!this.voiceMarks.has(st.id)) continue;
      const p = this.project(st.at);
      if (p && onVoiceMark(x, y, p[0], p[1], this.photoMarks.has(st.id))) return { id: st.id, label: st.label };
    }
    return null;
  }
```

  - In the overlay drawing, right after the photos plan's camera-mark block (`if (this.photoMarks.size) { … g.restore(); }`) add:

```ts
    // microphone marks beside stations that have voice notes (right of the camera mark where there is one)
    if (this.voiceMarks.size) {
      g.save();
      g.lineWidth = 1.4;
      g.strokeStyle = VOICE_COLOR;
      g.fillStyle = `#${this.theme.bg.getHexString()}`;
      for (const st of s.stations) {
        const n = this.voiceMarks.get(st.id);
        if (!n) continue;
        const p = this.project(st.at);
        if (!p || p[0] < -20 || p[1] < -20 || p[0] > this.width + 60 || p[1] > this.height + 20) continue;
        drawMicMark(g, p[0] + voiceMarkDx(this.photoMarks.has(st.id)), p[1] + VOICE_MARK_DY, n);
      }
      g.restore();
    }
```

- [ ] **Step 4: The Map.** In `apps/web/src/components/Viewport3D.svelte`:
  - Import `{ noteCounts } from '../lib/voice-files';` and `{ voice } from '../lib/voice.svelte';`.
  - After the photos plan's camera-mark effect add:

```ts
  // Microphone marks (with counts) beside the stations that have voice notes; Map menu > Survey > Notes hides them,
  // never the stations.
  $effect(() => {
    const list = voice.list;
    const on = option('showNotes', true);
    const ready = loaded;
    untrack(() => {
      if (!view || !ready) return;
      view.setVoiceMarks(on ? noteCounts(list) : {});
    });
  });
```

  - In `onUp`, right after the photos plan's camera-mark entry at the start of `const items: (Candidate & { z: number })[] = [`, add:

```ts
      // a station's microphone mark: picks the station and shows its voice notes
      ...(() => {
        const m = view.voiceMarkAt(e.clientX, e.clientY);
        return m ? [{ key: `notes:${m.id}`, label: `Voice notes at ${m.label}`, choose: () => ((cave.station = m.id), pick('station', m.id), showPanel('notes')), z: Infinity }] : [];
      })(),
```

  - In the Map menu's Survey group, replace the photos plan's block

```svelte
              {#if t.key === 'station'}
                <label title="The camera marks beside stations that have photos (the photos stay; only the marks hide)"><input type="checkbox" checked={option('showPhotos', true)} onchange={(e) => setOption('showPhotos', e.currentTarget.checked)} /> Photos</label>
              {/if}
```

with

```svelte
              {#if t.key === 'station'}
                <label title="The camera marks beside stations that have photos (the photos stay; only the marks hide)"><input type="checkbox" checked={option('showPhotos', true)} onchange={(e) => setOption('showPhotos', e.currentTarget.checked)} /> Photos</label>
                <label title="The microphone marks beside stations that have voice notes (the notes stay; only the marks hide)"><input type="checkbox" checked={option('showNotes', true)} onchange={(e) => setOption('showNotes', e.currentTarget.checked)} /> Notes</label>
              {/if}
```

- [ ] **Step 5: Checks.** `cd apps/web && npm run test:voice && npx svelte-check && npm test` → all pass, `0 errors`. In the dev server, open Pitfall Cave (own copy), add two notes at A4 and one at A2 from the Notes panel: A4's mark reads `2`, A2's has none; add a photo at A4: the microphone moves right of the camera. Click A4's microphone: A4 is picked and Notes shows its two notes. Untick Map menu > Survey > Notes: the microphones go; the cameras, stations and labels stay.

- [ ] **Step 6: Commit.**

```bash
git add apps/web/src/lib/viewport/voice-mark.ts apps/web/tests/voice.check.ts apps/web/src/lib/viewport/cave-view.ts apps/web/src/components/Viewport3D.svelte
git commit -m "web: Map microphone marks with counts, Map menu > Survey > Notes" -m "Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>"
```

---

### Task 16: The words heard in a video clip (the photos plan's clipTranscriptSlot)

**Goal:** A station video clip keeps its sound (spec Part A, "Video clips"). Where this device can transcribe on the device itself, the clip sheet's Caption offers the words heard in the clip ("Use the words heard: “…”"), made from the clip's own sound by the same on-device recognizer; elsewhere nothing about a transcript shows. This fills the photos plan's hook `clipTranscriptSlot(p)` in `lib/photo-files.ts` (synchronous, '' by default, read in `PhotoSheet.svelte`'s `$derived`).

**Files:**
- Modify: `apps/web/src/lib/photo-files.ts` (the photos plan's `clipTranscriptSlot`: a provider may be set)
- Modify: `apps/web/src/lib/voice.svelte.ts` (`clipWords`, the provider, set in `startVoice` only where `voice.speech`)
- Modify: `apps/web/tests/voice.check.ts`
- Test: `apps/web/tests/voice.check.ts`, `apps/web/tests/photos.check.ts` (the photos plan's `clipTranscriptSlot … === ''` still holds: no provider is set there)

**Acceptance Criteria:**
- [ ] With no provider set, `clipTranscriptSlot(p)` is '' (the photos plan's check passes unchanged); after `setClipTranscriber(fn)`, it gives `fn(p)`; `setClipTranscriber(null)` restores ''.
- [ ] `startVoice` sets the provider only when `speechAvailableNative()` is true; in the browser, on Windows and Linux, and on a Mac without on-device recognition the clip sheet shows no offer.
- [ ] On a supporting phone, opening a clip's sheet starts one transcript of that clip (never twice for one clip in a session); when it is done, the offer shows the words; a clip with no recognisable speech shows nothing.
- [ ] The clip's sound never leaves the device (it goes through `speechTranscribeNative` only).
- [ ] `npm run test:voice`, `npm run test:photos` and `npx svelte-check` pass.

**Verify:** `cd apps/web && npm run test:voice && npm run test:photos && npx svelte-check` → `voice ok`, `photos ok`, `0 errors`

**Steps:**

- [ ] **Step 1: Failing check.** Append to `apps/web/tests/voice.check.ts` before `if (bad) process.exit(1);`:

```ts
import { clipTranscriptSlot, setClipTranscriber } from '../src/lib/photo-files.ts';
const CLIP = { id: 'c1', seconds: 24 };
ok(clipTranscriptSlot(CLIP) === '', 'no transcriber (a browser, the desktop): nothing about a transcript');
setClipTranscriber((p) => (p.id === 'c1' ? 'a lead on the right' : ''));
ok(clipTranscriptSlot(CLIP) === 'a lead on the right', 'a phone that transcribes offers the words heard in the clip');
setClipTranscriber(null);
ok(clipTranscriptSlot(CLIP) === '', 'and nothing again once it is taken away');
```

`npm run test:voice` → `SyntaxError: The requested module '../src/lib/photo-files.ts' does not provide an export named 'setClipTranscriber'`.

- [ ] **Step 2: The hook takes a provider.** In `apps/web/src/lib/photo-files.ts` replace the photos plan's

```ts
export function clipTranscriptSlot(_p: { id: string; seconds: number | null }): string {
  return '';
}
```

with

```ts
type ClipTranscriber = (p: { id: string; seconds: number | null }) => string;
let clipTranscriber: ClipTranscriber | null = null;

/** Sets who fills the clip transcript slot: the voice notes' on-device transcript (voice.svelte.ts), only where this device can make one; null for nobody. */
export function setClipTranscriber(fn: ClipTranscriber | null): void {
  clipTranscriber = fn;
}

export function clipTranscriptSlot(p: { id: string; seconds: number | null }): string {
  return clipTranscriber ? clipTranscriber(p) : '';
}
```

and change the doc comment's second sentence to `Filled by the voice notes plan (Part F, `setClipTranscriber` in voice.svelte.ts) where the device can transcribe on the device itself; '' everywhere else.` Run `npm run test:voice && npm run test:photos` → both pass.

- [ ] **Step 3: The provider.** In `apps/web/src/lib/voice.svelte.ts`:
  - Add `import { setClipTranscriber } from './photo-files';` (beside the `sha256Hex` import: `import { setClipTranscriber, sha256Hex } from './photo-files';`) and `import { photos } from './photos.svelte';`.
  - In `voice` add `/** Words heard in station video clips, by photo id, made on the device (the clip sheet offers them as the caption). */ clipText: {} as Record<string, string>,`.
  - After `transcribeNote` add:

```ts
/** Clips whose words were asked for this session (each is transcribed once). */
const clipsAsked = new Set<string>();

/** The words heard in clip `p` for the clip sheet's Caption: '' until its on-device transcript is done (it is started the
 *  first time the sheet asks, outside the sheet's reactive read), and '' when nothing was recognised. */
function clipWords(p: { id: string; seconds: number | null }): string {
  if (!clipsAsked.has(p.id)) {
    clipsAsked.add(p.id);
    setTimeout(() => void heardIn(p.id), 0); // never write state while the sheet is reading it
  }
  return voice.clipText[p.id] ?? '';
}

async function heardIn(id: string): Promise<void> {
  const url = photos.urls[id];
  if (!url) {
    clipsAsked.delete(id); // not found yet: asked again when the sheet reads it next
    return;
  }
  const clip = await (await fetch(url)).blob(); // an object URL of this browser: nothing leaves the device
  const text = await transcribeSamples(await samplesOf(clip), () => {});
  if (text?.trim()) voice.clipText[id] = text.trim();
}
```

  - In `startVoice`, replace `void speechAvailableNative().then((on) => (voice.speech = on));` with

```ts
  void speechAvailableNative().then((on) => {
    voice.speech = on;
    setClipTranscriber(on ? clipWords : null); // the clip sheet offers words heard only where this device makes them
  });
```

  - In `forget()` add `voice.clipText = {};` and `clipsAsked.clear();`.

- [ ] **Step 4: Checks.** `cd apps/web && npm run test:voice && npm run test:photos && npx svelte-check` → `voice ok`, `photos ok`, `0 errors`. In the dev server (a browser: no transcriber), open a clip's sheet: no offer under Caption.

- [ ] **Step 5: Commit.**

```bash
git add apps/web/src/lib/photo-files.ts apps/web/src/lib/voice.svelte.ts apps/web/tests/voice.check.ts
git commit -m "web: words heard in a video clip offered as its caption, on-device only (clipTranscriptSlot)" -m "Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>"
```

---

### Task 17: Full checks, and by hand on an iPhone and an Android phone (Pitfall Cave, Plumbline Pit)

**Goal:** Every standing check passes, and voice notes work by hand on real phones: the transcript shows on hardware that supports on-device recognition and is absent everywhere else, on the default test cave and on the vertical guard cave.

**Files:**
- Test: whole repo (no file changes expected; fix forward in the task that owns a failure)

**Acceptance Criteria:**
- [ ] All standing checks pass (below), including the desktop app's.
- [ ] iPhone (iOS 17+, a model with on-device speech, e.g. iPhone 12 or later in English), Pitfall Cave: Note records at the standing station; the red bar shows station, a moving meter and the time on Survey, Sketch and Notebook; a shot taken from the instrument while recording lands in the notebook; Stop opens "Voice note at <station>"; the Text grows while the phone makes it, then is editable; Re-record replaces the sound (one note, title kept); Done returns to surveying.
- [ ] With the iPhone in airplane mode the transcript is still made (proof it is on the device); with Settings > Privacy > Speech Recognition off for CaveCAD, no Text row appears and only audio is kept.
- [ ] Android 13+ phone (e.g. Pixel 6 or later), Pitfall Cave: the same, recordings are `.webm`; the transcript is made in airplane mode. On an Android 12 or older phone (or one without an on-device recognizer) no Text row appears anywhere and the note keeps its audio.
- [ ] Hold to talk (Settings > Survey): press and hold records, release stops; a quick tap records nothing and says "Hold the button while you talk."; signed in as a member, turning it on one phone turns it on the other after a sync of settings.
- [ ] A note left recording stops by itself at 5:00 and is saved; locking the phone mid-note keeps what was said.
- [ ] Plumbline Pit (vertical guard): a note at a pitch station records and plays; a note recorded at a label the cave lacks waits ("Waiting for …"), then lands when the leg to that station is added; the Profile and Map still draw the pitch as before, and the microphone mark sits beside the pitch station.
- [ ] Desktop app (macOS with on-device dictation): Notes with A4 picked shows `Notes  A4 · n`; Add audio files… adds an `.m4a` and an `.mp3` into `<cave folder>/audio/` and each gets its Text made on the Mac (also with Wi-Fi off); a clip's sheet offers the words heard; with System Settings > Privacy & Security > Speech Recognition off for CaveCAD, no Text row for a note without text and no clip offer; a `.txt` is refused in words; a note with text from a phone shows and edits its Text; Map microphone marks and Map menu > Survey > Notes work; Undo in Notes never touches Map or Photos edits and vice versa.
- [ ] Windows desktop app (when a Windows build is at hand): no Text row and no clip offer anywhere.
- [ ] Plain browser (Chrome and Safari on a laptop, phone layout): Note records; no Text row anywhere; a video clip's sheet shows no words offer.
- [ ] A free (signed-out) user can record notes in a local cave; a sample cave says "Sample caves can’t keep voice notes…".

**Verify:** `export PATH=/opt/homebrew/opt/rustup/bin:$PATH && cargo test && (cd apps/web && npm test && npx svelte-check) && (cd apps/desktop/src-tauri && cargo test && cargo clippy --all-targets -- -D warnings)` → all pass, `0 errors`

**Steps:**

- [ ] **Step 1: Standing checks.**

```bash
export PATH=/opt/homebrew/opt/rustup/bin:$PATH
cargo fmt -p cave-doc -p cave-folder -p cave-voice -p cave-wasm -p cave-sqlite --check
cargo clippy --all-targets -- -D warnings
cargo test
cargo build --target wasm32-unknown-unknown -p cave-id -p cave-store -p cave-log -p cave-geom -p cave-doc -p cave-survey -p cave-notebook -p cave-scans -p cave-pattern -p cave-snap -p cave-geo -p cave-oplog -p cave-lidar -p cave-shield -p cave-photo -p cave-voice
python3 tools/make_code_index.py --check
(cd apps/web && npm test && npx svelte-check)
(cd apps/server && npm test)
(cd apps/desktop/src-tauri && cargo test && cargo test -p tauri-plugin-speech-local && cargo clippy --all-targets -- -D warnings)
(cd apps/desktop && npm run build:debug)
```
Expected: every command succeeds.

- [ ] **Step 2: iPhone build.** Connect and unlock the iPhone, find its udid with `xcrun devicectl list devices`, and run `tools/ipad-install.sh <apple-team-id> <iphone-udid>` (it builds with `npx tauri ios build --debug --target aarch64`, installs and launches; an iPhone gets the phone layout; the udid is needed because the script picks an iPad by default; see `docs/IPAD-LOCAL-INSTALL.md`). First launch: allow the microphone when asked, and speech recognition when the first note stops.

- [ ] **Step 3: iPhone, Pitfall Cave.**
  1. Open Pitfall Cave (your own copy; a sample first shows "Sample caves can’t keep voice notes…").
  2. Connect the instrument (or the simulator) and stand at a station. Press **Note**, say "There's a lead on the right going up, needs a rope, maybe eight metres", and while the red bar runs take a shot: the shot lands in the notebook. Switch to Sketch: the bar stays; switch back.
  3. Press **Stop**: the sheet "Voice note at <station>" opens; the Text fills in while it says "(being made on this device…)", then becomes editable. Correct a word and press **Done**.
  4. Notebook > microphone: "<station> · 1 note", the title "Voice note" (or yours), `0:xx · <date>`; ▶ plays it, ■ stops it. Tap the row: the sheet opens with **Remove**; remove it, then press Undo in the panel: it returns with its text.
  5. Open it from the Survey sheet path again: record a second note, press **Re-record** on its sheet, speak again: still one note, title kept, new length and new text.
  6. Turn on airplane mode and record a third note: the Text is still made.
  7. In iOS Settings > Privacy & Security > Speech Recognition, turn CaveCAD off; record a fourth note: no Text row on its sheet, in Notes, or on the phone's settings strip for that note; it plays.
  8. Settings > Survey > **Hold to talk** on: hold Note, talk, release: saved. A quick tap: "Hold the button while you talk." and nothing saved.
  9. Start a note and leave it: at 5:00 it stops by itself and the sheet opens. Start another and lock the phone after a few seconds: after unlocking, the note is saved with what was said.

- [ ] **Step 4: iPhone, Plumbline Pit (vertical guard).** Open Plumbline Pit (own copy). At a pitch station record a note: it plays and shows under that station. Type a new To station name the cave lacks so it becomes the standing station, record a note: Notes shows "Waiting for … · 1 note"; take the leg to that station: the note moves under it with nothing else done. Check the Profile and Map still draw the pitch as before.

- [ ] **Step 5: Android build and checks.** Connect an Android 13+ phone with an on-device recognizer (Pixel 6 or later) and run `tools/android-install.sh`. Allow the microphone when asked. Repeat Step 3 items 2–6 and 8 on Pitfall Cave and Step 4 on Plumbline Pit: recordings are `.webm` (Notes' missing-file line, if forced by deleting the store, reads `audio/…xx.webm missing`), the Text is made in airplane mode. Then install on an Android 12 (or older) phone, or one whose Settings > System > Languages > On-device speech recognition has no language installed: record a note: no Text row appears anywhere and the note plays. If a recognizer ignores the recorded file and the text comes back empty or unrelated on a supported phone, note the phone model: the 20-second-plus timer in `SpeechLocalPlugin.kt` must end it, and the note keeps its audio.

- [ ] **Step 6: Desktop app (Mac).** Make sure the Mac has on-device dictation for its language (System Settings > Keyboard > Dictation, the language downloaded). Run the debug `.app`, open Pitfall Cave with a folder, pick A4, open View > Notes: `Notes  A4 · 0`. Turn Wi-Fi off. Add audio files… with an `.m4a` and an `.mp3` of someone talking: both appear in `<cave folder>/audio/` as `<note id>.m4a/.mp3` and play; the Mac asks once for speech recognition (allow); each sheet's Text fills in while "(being made on this device…)" shows, with Wi-Fi off, then can be corrected. A `.txt` is refused in words. Open a station video clip (photos plan) recorded with speech: its sheet offers "Use the words heard: “…”". Then turn CaveCAD off in System Settings > Privacy & Security > Speech Recognition, restart the app and add another recording: no Text row on its sheet, and the clip sheet offers nothing. Bring a note with text from a phone (the sync plan, once in, or by copying the cave file and its `audio/` folder): its Text shows and can be corrected. Check the Map microphone at A4 and Map menu > Survey > Notes. Make a Map edit and a Notes edit: Undo in Notes undoes only the Notes edit, Undo in Map only the Map edit. Delete one recording from Finder and reopen the cave: its row shows a grey ▶ and `audio/…xx.m4a missing`, and the cave opens normally.

- [ ] **Step 7: Plain browser.** `cd apps/web && npm run dev`, open http://localhost:5173 in Chrome and in Safari at phone size: Note records (the browser asks for the microphone), the sheet has no Text row, Notes rows have no text, and a video clip's sheet (photos plan) shows no "Use the words heard" offer.

- [ ] **Step 8: Record the result.** No commit unless a fix was needed (commit it with the owning task's files and a message ending `Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>`).

---

## Self-review

| Spec Part F requirement | Task |
| --- | --- |
| `Kind::VoiceNote`, stable id, settings as `set` ops, no file change | 1, 4 |
| Fields NotePath, NoteStation, NoteStationLabel, NoteTrip, NoteTitle, NoteText, NoteSeconds, NoteRecordedAt, NoteSha, NoteSize in the permanent list | 1 |
| `NoteBy` (Ref to a caver, once Part E is in) | Deviation 1: the trips plan adds it; this plan leaves the `note-by` slot (`noteBy()`, Tasks 6, 13) |
| Audio in the package's new `audio/` folder, added to `cave-folder`'s subfolders | 2 |
| Checked by size and hash; missing is a status, not damage | 3, 4, 10, 13 (Deviation 7) |
| Station match by id; waiting label by `label_key`, first in survey order, derived never written; moving clears the label (Part A's rule) | 3, 5, 12 |
| `crates/cave-voice` wasm32-safe, doors in cave-wasm, on the CLAUDE.md wasm line | 3, 5 |
| Note button beside Photo in the Survey bottom strip and on the Sketch screen | 14 |
| Tap to start, tap to stop by default; hold-to-talk setting in Settings > Survey, kept per person | 6 (`pressAction`, `parseHoldToTalk`), 11, 14 (Deviation 10) |
| Red bar with station, level meter and time while recording | 11, 14 (Deviation 9) |
| Surveying keeps working while recording (a shot still lands) | 11 (nothing modal), 14, 17 |
| Stops by itself at 5 minutes | 6 (`MAX_NOTE_SECONDS`), 11, 17 |
| Saved when it stops, then the sheet: play back, title, station, by, Re-record, Done | 10, 11, 13, 14 (by: Deviation 1; Re-record: Deviation 8) |
| On-device transcript only: iOS/macOS Speech with on-device support (macOS from Rust through objc2), Android on-device recognizer; text shown as made, kept in `NoteText`, editable; Windows none | 9, 10, 11, 13, 16, 17 (Deviations 2, 3, 4) |
| Where unavailable nothing about a transcript is shown, only audio kept; audio never sent anywhere | 9 (`available` false off-device), 10 (`voice.speech`), 12 (`voice.text` applies), 13, 17 |
| Notebook > Notes on the phone, grouped by station, play inline | 13 |
| Notes panel on the desktop with Add audio files… | 13 |
| Microphone mark beside stations with notes on the Map; Notes toggle in the Map menu's Survey group | 15 |
| Title, station and by are properties in the registry | 12 (title is the Note: Deviation 5; by: Deviation 1) |
| The panel has its own Undo and Redo (`notes`) | 6 (`Scope`), 13 |
| Free users: kept in the local store under `audio/` like photos | 7 (the `audio` store-key kind), 10 |
| Part B carries them | Not here: the sync plan, reusing Task 7's store-key kind and Task 8's `write_audio` (Deviation 11) |
| Video clips' sound: on-device transcript offered as caption text, nothing where unavailable (Part A "Video clips") | 16 (Deviation 14) |
| Tests: convergence, field names, by id not label, waiting lands, local store accepts `audio/`, property cases | 1, 3, 7, 12 |
| By hand on Pitfall Cave and Plumbline Pit, on an iPhone and an Android phone | 17 |
| Standing checks before each commit (fmt, clippy, tests, wasm32, code index, svelte-check, desktop checks) | every task; 17 |

| Approved mockup element (`docs/prototypes/voice-notes-mockup.html`) | Task |
| --- | --- |
| 1. Survey screen: 🎙 Note beside 📷 Photo in the bottom strip (standing at A4) | 14 |
| 2. Recording: red bar "Recording at A4", wave meter, `0:23`; the button turns into a red ■ Stop; shots still land; stops at 5 minutes | 11, 14 |
| 3. After stopping: sheet "Voice note at A4" with Re-record, Done, ▶ player with bars and `0:41`, Title (placeholder), Station ▾, Text (on-device transcript, editable), By ▾ | 13 (`VoiceNoteSheet`), 14 (Re-record via `rerecordSheet`); By: Deviation 1 (`note-by` slot) |
| 4. Notebook > Notes: segment beside Shots/Photos/Cavers; "A4 · 2 notes", newest first; ▶ rows with title and `0:41 · Dec 13 · <by>`; "Voice note" when untitled; a missing file greyed with `audio/…3K.m4a missing` | 13 (Notes segment beside Notebook/Stations/Photos as the code has them; Cavers comes with the trips plan), 6 (`groupNotes`, `noteMeta`, `noteTitle`, `shortNotePath`) |
| 5. Desktop: purple microphone mark next to the camera mark, with count; click plays from the Notes panel (opens it at that station); Notes panel header "Notes  A4 · 2"; rows; Add audio files…; Map menu > Survey Notes beside Photos | 15, 13 |
| Decided 1: tap/tap default, hold-to-talk setting that follows the person (Settings > Survey) | 11 |
| Decided 2: title sheet after every note | 11, 14 |
| Decided 3: transcript only on the device where it can be made; otherwise no transcript offered, audio kept | 9, 10, 12, 13 |
| Decided 4: By is the person using the phone, changeable; longest note 5 minutes | Deviation 1 (trips plan); 6, 11 |
