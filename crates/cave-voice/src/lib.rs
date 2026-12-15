//! Voice notes: a voice note is an entry in the cave (a stable id, the path of its recording in the package's `audio/`
//! folder, the recording's size and SHA-256, its length, title and transcript), tied to a station. The sound itself is
//! never in the cave file: a missing or changed recording is a status, not damage. Pure rules, no file or clock access.
//!
//! **Which station a note is at follows the photo rule** (`cave-photo`; the shared matching is in `cave-survey`):
//! - a note with `NoteStation` is matched by that id only, never by a label;
//! - a note with only `NoteStationLabel` (recorded before its station existed) is matched by that label, ignoring case
//!   and spaces, the first station in survey order winning a tie;
//! - that match is derived each time and never written back, so the note lands as soon as the station exists.
//!
//! Moving a note sets `NoteStation` and clears `NoteStationLabel`. `NoteText` is what was said as text: the transcript
//! the phone made on the device itself (the app's job, never this crate's), and a person may edit it.

use cave_doc::{Action, Document, Entity, Field, Kind, Value};
use cave_id::Id;
use cave_survey::{label_key, survey_order};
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
    /// A time that is not ISO 8601 as the app writes it.
    BadTime,
    /// A language that is not a BCP-47 tag (`en-US`).
    BadLanguage,
}

impl std::fmt::Display for VoiceError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            VoiceError::BadType => {
                "that is not a recording (M4A, AAC, MP3, WAV, Ogg, Opus, WebM or FLAC)"
            }
            VoiceError::TooBig => "the recording is over 25 MB",
            VoiceError::BadSha => "the recording's fingerprint is not valid",
            VoiceError::NoStation => "a voice note needs a station",
            VoiceError::NotAStation => "no such station",
            VoiceError::NotANote => "no such voice note",
            VoiceError::NotATrip => "no such trip",
            VoiceError::BadTime => "not a date and time",
            VoiceError::BadLanguage => "not a language",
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
    doc.entity(s)
        .filter(|e| e.kind() == Kind::Station)
        .ok_or(VoiceError::NotAStation)
}

fn note_entity(doc: &Document, n: Id) -> Result<&Entity, VoiceError> {
    doc.entity(n)
        .filter(|e| e.kind() == Kind::VoiceNote)
        .ok_or(VoiceError::NotANote)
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
    if n.sha.len() != 64
        || !n
            .sha
            .chars()
            .all(|c| c.is_ascii_digit() || ('a'..='f').contains(&c))
    {
        return Err(VoiceError::BadSha);
    }
    Ok(ext)
}

/// A length as kept: finite, not below zero, to a tenth of a second.
fn seconds(v: Option<f64>) -> Option<f64> {
    v.filter(|s| s.is_finite() && *s >= 0.0)
        .map(|s| (s * 10.0).round() / 10.0)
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
        doc.entity(trip)
            .filter(|e| e.kind() == Kind::Trip)
            .ok_or(VoiceError::NotATrip)?;
    }
    let label = n.label.trim();
    if n.station.is_none() && label.is_empty() {
        return Err(VoiceError::NoStation);
    }
    let mut out = vec![
        Action::Create {
            id: note,
            kind: Kind::VoiceNote,
        },
        set(note, Field::NotePath, Value::Text(path_of(note, &ext))),
        set(note, Field::NoteSha, Value::Text(n.sha.clone())),
        set(note, Field::NoteSize, Value::Number(Some(n.size as f64))),
    ];
    match n.station {
        Some(s) => out.push(set(note, Field::NoteStation, Value::Ref(Some(s)))),
        None => out.push(set(
            note,
            Field::NoteStationLabel,
            Value::Text(label.into()),
        )),
    }
    if n.trip.is_some() {
        out.push(set(note, Field::NoteTrip, Value::Ref(n.trip)));
    }
    let title = title_of(&n.title);
    if !title.is_empty() {
        out.push(set(note, Field::NoteTitle, Value::Text(title)));
    }
    if !n.text.trim().is_empty() {
        out.push(set(
            note,
            Field::NoteText,
            Value::Text(n.text.trim().into()),
        ));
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
        set(
            note,
            Field::NotePath,
            Value::Text(rerecord_path(note, &n.sha, &ext)),
        ),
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
    Ok(if e.text(Field::NoteTitle) == t {
        Vec::new()
    } else {
        vec![set(note, Field::NoteTitle, Value::Text(t))]
    })
}

/// Sets what a note says as text (the transcript, as made or as a person corrected it; trimmed); nothing when it is
/// already that.
pub fn set_text(doc: &Document, note: Id, text: &str) -> Result<Vec<Action>, VoiceError> {
    let e = note_entity(doc, note)?;
    let t = text.trim();
    Ok(if e.text(Field::NoteText) == t {
        Vec::new()
    } else {
        vec![set(note, Field::NoteText, Value::Text(t.into()))]
    })
}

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

/// Sets when a note was recorded: ISO 8601 with the offset of the zone it was recorded in (`Z` counts; a time with no
/// offset is refused, `cave_photo::is_time`); empty clears it. Display only: it never orders anything.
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

/// A BCP-47 language tag as devices give them (`en`, `en-US`, `zh-Hant-TW`), in its usual case: a primary subtag of 2
/// or 3 letters (lower case), then subtags of 1 to 8 letters or digits separated by single dashes (a 4-letter one is a
/// script, title case; a 2-letter or 3-digit one a region, upper case; the rest, and everything after a one-character
/// extension or private-use subtag such as `x`, lower case). `None` for anything else, an empty subtag included.
pub fn language_tag(s: &str) -> Option<String> {
    let mut parts = s.split('-');
    let primary = parts.next()?;
    if !(2..=3).contains(&primary.len()) || !primary.bytes().all(|c| c.is_ascii_alphabetic()) {
        return None;
    }
    let mut out = primary.to_ascii_lowercase();
    let mut extension = false;
    for p in parts {
        if !(1..=8).contains(&p.len()) || !p.bytes().all(|c| c.is_ascii_alphanumeric()) {
            return None;
        }
        out.push('-');
        extension |= p.len() == 1;
        let letters = p.bytes().all(|c| c.is_ascii_alphabetic());
        if extension {
            out.push_str(&p.to_ascii_lowercase());
        } else if letters && p.len() == 4 {
            out.push_str(&p[..1].to_ascii_uppercase());
            out.push_str(&p[1..].to_ascii_lowercase());
        } else if (letters && p.len() == 2)
            || (p.len() == 3 && p.bytes().all(|c| c.is_ascii_digit()))
        {
            out.push_str(&p.to_ascii_uppercase());
        } else {
            out.push_str(&p.to_ascii_lowercase());
        }
    }
    Some(out)
}

/// True for a language tag [`language_tag`] takes.
pub fn is_language(s: &str) -> bool {
    language_tag(s).is_some()
}

/// Sets the language a note's transcript is made in (`fr-FR`; empty: the device's own), stored in its usual case
/// ([`language_tag`]). The text is not touched: Transcribe again makes it anew.
pub fn set_language(doc: &Document, note: Id, lang: &str) -> Result<Vec<Action>, VoiceError> {
    let e = note_entity(doc, note)?;
    let l = lang.trim();
    let l = if l.is_empty() {
        String::new()
    } else {
        language_tag(l).ok_or(VoiceError::BadLanguage)?
    };
    Ok(if e.text(Field::NoteLanguage) == l {
        Vec::new()
    } else {
        vec![set(note, Field::NoteLanguage, Value::Text(l))]
    })
}

/// Takes notes out of the cave (their recordings stay in the package, so an undo brings them back whole).
pub fn remove(doc: &Document, notes: &[Id]) -> Result<Vec<Action>, VoiceError> {
    notes
        .iter()
        .map(|&n| {
            note_entity(doc, n)?;
            Ok(Action::Remove {
                id: n,
                kind: Kind::VoiceNote,
            })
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
    /// Who recorded it (`NoteBy`, as the caver it stands for now: crates/cave-team `note_by`), or `None`.
    pub by: Option<String>,
    /// Their name, or empty.
    pub by_name: String,
    /// When it was recorded (display only).
    pub recorded_at: String,
    /// The language its transcript is made in (BCP-47), or '' for the device's own.
    pub language: String,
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
        Resolver {
            doc,
            order: survey_order(doc),
        }
    }

    /// The station a label names now: the first in survey order whose label matches, ignoring case and spaces.
    pub fn by_label(&self, label: &str) -> Option<Id> {
        let want = label_key(label);
        if want.is_empty() {
            return None;
        }
        self.order
            .iter()
            .find(|(_, l)| label_key(l) == want)
            .map(|(s, _)| *s)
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
            .map(|n| {
                let at = self
                    .doc
                    .entity(n)
                    .map(|e| e.text(Field::NoteRecordedAt))
                    .unwrap_or_default();
                (at, n)
            })
            .collect();
        v.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)));
        v.into_iter().map(|x| x.1).collect()
    }

    /// Notes with no station: waiting for one, or whose station is gone.
    pub fn unplaced(&self) -> Vec<Id> {
        self.doc
            .ids_of(Kind::VoiceNote)
            .into_iter()
            .filter(|n| self.station_of(*n).is_none())
            .collect()
    }

    /// What the app shows about a note, or `None` when it is not a voice note of this cave.
    pub fn info(&self, note: Id) -> Option<NoteInfo> {
        let e = note_entity(self.doc, note).ok()?;
        let station = self.station_of(note);
        let station_label = match station {
            Some(s) => self
                .doc
                .entity(s)
                .map(|st| st.text(Field::StationLabel))
                .unwrap_or_default(),
            None => e.text(Field::NoteStationLabel),
        };
        let by = cave_team::note_by(self.doc, note);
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
            by: by.map(|c| c.to_string()),
            by_name: by
                .and_then(|c| self.doc.entity(c))
                .map(|c| c.text(Field::CaverName))
                .unwrap_or_default(),
            recorded_at: e.text(Field::NoteRecordedAt),
            language: e.text(Field::NoteLanguage),
            sha: e.text(Field::NoteSha),
            size: e.number(Field::NoteSize).unwrap_or(0.0) as u64,
        })
    }

    /// Every note of the cave: by station in survey order (newest first at each), then the ones with no station.
    pub fn list(&self) -> Vec<NoteInfo> {
        let seq: HashMap<String, usize> = self
            .order
            .iter()
            .enumerate()
            .map(|(i, (s, _))| (s.to_string(), i))
            .collect();
        let rank = |n: &NoteInfo| {
            n.station
                .as_ref()
                .and_then(|s| seq.get(s).copied())
                .unwrap_or(usize::MAX)
        };
        let mut v: Vec<NoteInfo> = self
            .doc
            .ids_of(Kind::VoiceNote)
            .into_iter()
            .filter_map(|n| self.info(n))
            .collect();
        v.sort_by(|a, b| {
            rank(a)
                .cmp(&rank(b))
                .then_with(|| b.recorded_at.cmp(&a.recorded_at))
                .then_with(|| a.id.cmp(&b.id))
        });
        v
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_note_names_who_recorded_it() {
        use cave_doc::{Action, ActorId, Document, Field, Kind, Value};
        let mut doc = Document::new(ActorId(1));
        let note = cave_id::Id::from_name("test-note-by");
        doc.edit(vec![
            Action::Create {
                id: note,
                kind: Kind::VoiceNote,
            },
            Action::Set {
                id: note,
                field: Field::NotePath,
                value: Value::Text("audio/x.m4a".into()),
            },
        ])
        .unwrap();
        assert_eq!(crate::Resolver::new(&doc).info(note).unwrap().by, None);
        let a = cave_team::set_note_by_name(&doc, &[note], "Dana Lee").unwrap();
        doc.edit(a).unwrap();
        let info = crate::Resolver::new(&doc).info(note).unwrap();
        let dana = cave_team::caver_id("Dana Lee").unwrap();
        assert_eq!(
            (info.by, info.by_name.as_str()),
            (Some(dana.to_string()), "Dana Lee")
        );
    }

    use super::*;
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

    fn station(doc: &Document, label: &str) -> Id {
        survey_order(doc)
            .into_iter()
            .find(|(_, l)| l == label)
            .unwrap()
            .0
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
        assert_eq!(
            doc.entity(n).unwrap().text(Field::NoteStationLabel),
            "",
            "a note with a station keeps no label"
        );
        go!(
            doc,
            vec![Action::Set {
                id: a2,
                field: Field::StationLabel,
                value: Value::Text("renamed".into())
            }]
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
        assert_eq!(
            Resolver::new(&doc).unplaced(),
            vec![n],
            "no station ZZ9 yet: waiting"
        );
        let info = Resolver::new(&doc).info(n).unwrap();
        assert!(info.waiting && info.station.is_none());
        assert_eq!(info.station_label, "Z Z 9");
        let a4 = station(&doc, "A4");
        let zz9 = Id::from_name("test-zz9");
        let leg = Id::from_name("test-leg");
        go!(
            doc,
            vec![
                Action::Create {
                    id: zz9,
                    kind: Kind::Station
                },
                Action::Set {
                    id: zz9,
                    field: Field::StationLabel,
                    value: Value::Text("zz9".into())
                },
                Action::Create {
                    id: leg,
                    kind: Kind::Shot
                },
                Action::Set {
                    id: leg,
                    field: Field::ShotFrom,
                    value: Value::Ref(Some(a4))
                },
                Action::Set {
                    id: leg,
                    field: Field::ShotTo,
                    value: Value::Ref(Some(zz9))
                },
                Action::Set {
                    id: leg,
                    field: Field::ShotDistance,
                    value: Value::Number(Some(5.0))
                },
                Action::Set {
                    id: leg,
                    field: Field::ShotAzimuth,
                    value: Value::Number(Some(90.0))
                },
                Action::Set {
                    id: leg,
                    field: Field::ShotInclination,
                    value: Value::Number(Some(0.0))
                },
            ]
        );
        assert_eq!(
            Resolver::new(&doc).station_of(n),
            Some(zz9),
            "case and spaces ignored; derived, nothing written"
        );
        assert_eq!(doc.entity(n).unwrap().reference(Field::NoteStation), None);
    }

    #[test]
    fn an_add_is_checked() {
        let doc = cave();
        let a1 = station(&doc, "A1");
        let id = Id::from_name("note-bad");
        assert_eq!(
            add(
                &doc,
                id,
                &NewNote {
                    ext: "txt".into(),
                    ..at(Some(a1), "")
                }
            )
            .unwrap_err(),
            VoiceError::BadType
        );
        assert_eq!(
            add(
                &doc,
                id,
                &NewNote {
                    size: MAX_BYTES + 1,
                    ..at(Some(a1), "")
                }
            )
            .unwrap_err(),
            VoiceError::TooBig
        );
        assert_eq!(
            add(
                &doc,
                id,
                &NewNote {
                    sha: "XYZ".into(),
                    ..at(Some(a1), "")
                }
            )
            .unwrap_err(),
            VoiceError::BadSha
        );
        assert_eq!(
            add(&doc, id, &at(None, "  ")).unwrap_err(),
            VoiceError::NoStation
        );
        assert_eq!(
            add(&doc, id, &at(Some(id), "")).unwrap_err(),
            VoiceError::NotAStation
        );
        assert_eq!(
            add(
                &doc,
                id,
                &NewNote {
                    trip: Some(a1),
                    ..at(Some(a1), "")
                }
            )
            .unwrap_err(),
            VoiceError::NotATrip
        );
        let ok = add(
            &doc,
            id,
            &NewNote {
                ext: "WEBM".into(),
                seconds: Some(-3.0),
                ..at(Some(a1), "")
            },
        )
        .unwrap();
        let want = format!("audio/{id}.webm");
        assert!(ok.iter().any(|a| matches!(a, Action::Set { field: Field::NotePath, value: Value::Text(p), .. } if *p == want)));
        assert!(
            !ok.iter().any(|a| matches!(
                a,
                Action::Set {
                    field: Field::NoteSeconds,
                    ..
                }
            )),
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
        assert!(
            set_title(&doc, n, "Lead on the right").unwrap().is_empty(),
            "the same title writes nothing"
        );
        go!(
            doc,
            set_text(&doc, n, " needs a rope, maybe 8 metres ").unwrap()
        );
        go!(doc, move_to(&doc, &[n], a3).unwrap());
        let e = doc.entity(n).unwrap();
        assert_eq!(
            (
                e.reference(Field::NoteStation),
                e.text(Field::NoteStationLabel)
            ),
            (Some(a3), String::new())
        );
        assert!(
            move_to(&doc, &[n], a3).unwrap().is_empty(),
            "already there: nothing to do"
        );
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
        go!(
            doc,
            vec![Action::Create {
                id: trip,
                kind: Kind::Trip
            }]
        );
        let n = Id::from_name("note-again");
        go!(
            doc,
            add(
                &doc,
                n,
                &NewNote {
                    title: "Bat roost".into(),
                    text: "old words".into(),
                    trip: Some(trip),
                    ..at(Some(a2), "")
                }
            )
            .unwrap()
        );
        let first = doc.entity(n).unwrap().text(Field::NotePath);
        go!(
            doc,
            rerecord(
                &doc,
                n,
                &NewNote {
                    ext: "webm".into(),
                    sha: "cd".repeat(32),
                    size: 2000,
                    seconds: Some(12.0),
                    ..NewNote::default()
                }
            )
            .unwrap()
        );
        let info = Resolver::new(&doc).info(n).unwrap();
        assert_eq!(info.path, format!("audio/{n}-cdcdcdcd.webm"));
        assert_ne!(info.path, first, "the old recording keeps its own name");
        assert_eq!(
            (
                info.title.as_str(),
                info.text.as_str(),
                info.station,
                info.trip,
                info.seconds,
                info.size
            ),
            (
                "Bat roost",
                "",
                Some(a2.to_string()),
                Some(trip.to_string()),
                Some(12.0),
                2000
            )
        );
        assert_eq!(doc.ids_of(Kind::VoiceNote).len(), 1, "the same note");
        assert_eq!(
            rerecord(&doc, Id::from_name("nope"), &at(None, "x")).unwrap_err(),
            VoiceError::NotANote
        );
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
        let (n1, n2, n3, n4) = (
            Id::from_name("v1"),
            Id::from_name("v2"),
            Id::from_name("v3"),
            Id::from_name("v4"),
        );
        go!(doc, add(&doc, n1, &at(None, "later")).unwrap());
        go!(doc, add(&doc, n2, &at(Some(a3), "")).unwrap());
        go!(
            doc,
            add(
                &doc,
                n3,
                &NewNote {
                    recorded_at: "2026-12-13T10:00:00Z".into(),
                    ..at(Some(a1), "")
                }
            )
            .unwrap()
        );
        go!(
            doc,
            add(
                &doc,
                n4,
                &NewNote {
                    recorded_at: "2026-12-13T11:00:00Z".into(),
                    ..at(Some(a1), "")
                }
            )
            .unwrap()
        );
        let ids: Vec<String> = Resolver::new(&doc)
            .list()
            .into_iter()
            .map(|i| i.id)
            .collect();
        assert_eq!(
            ids,
            vec![
                n4.to_string(),
                n3.to_string(),
                n2.to_string(),
                n1.to_string()
            ]
        );
    }

    #[test]
    fn the_desktop_ties_an_added_note_to_the_trip_that_reached_its_station() {
        let mut doc = cave();
        let a2 = station(&doc, "A2");
        let trip = Id::from_name("trip-reached");
        let mut acts = vec![Action::Create {
            id: trip,
            kind: Kind::Trip,
        }];
        for leg in doc.ids_of(Kind::Shot) {
            if doc.entity(leg).unwrap().reference(Field::ShotTo) == Some(a2) {
                acts.push(Action::Set {
                    id: leg,
                    field: Field::ShotTrip,
                    value: Value::Ref(Some(trip)),
                });
            }
        }
        go!(doc, acts);
        assert_eq!(trip_at(&doc, a2), Some(trip));
        let n = Id::from_name("note-trip");
        go!(
            doc,
            add(
                &doc,
                n,
                &NewNote {
                    trip: trip_at(&doc, a2),
                    ..at(Some(a2), "")
                }
            )
            .unwrap()
        );
        assert_eq!(
            Resolver::new(&doc).info(n).unwrap().trip,
            Some(trip.to_string())
        );
    }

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
        assert_eq!(
            Resolver::new(&doc).info(n).unwrap().trip,
            Some(trip.to_string())
        );
        assert!(set_trip(&doc, &[n], Some(trip)).unwrap().is_empty());
        assert_eq!(set_trip(&doc, &[n], Some(a2)), Err(VoiceError::NotATrip));
        go!(
            doc,
            set_recorded_at(&doc, n, "2026-12-13T14:05:00-05:00").unwrap()
        );
        assert_eq!(
            Resolver::new(&doc).info(n).unwrap().recorded_at,
            "2026-12-13T14:05:00-05:00"
        );
        assert_eq!(
            set_recorded_at(&doc, n, "teatime"),
            Err(VoiceError::BadTime)
        );
        assert_eq!(
            set_recorded_at(&doc, n, "2026-12-13T14:05:00"),
            Err(VoiceError::BadTime),
            "a time with no offset is refused"
        );
        assert_eq!(
            set_recorded_at(&doc, n, "2026-02-30T25:00Z"),
            Err(VoiceError::BadTime)
        );
        go!(doc, set_recorded_at(&doc, n, "2026-12-13T19:05Z").unwrap());
        go!(doc, set_language(&doc, n, " fr-FR ").unwrap());
        assert_eq!(Resolver::new(&doc).info(n).unwrap().language, "fr-FR");
        assert_eq!(
            set_language(&doc, n, "fr FR!"),
            Err(VoiceError::BadLanguage)
        );
        assert!(set_language(&doc, n, "fr-FR").unwrap().is_empty());
        assert!(
            set_language(&doc, n, "FR-fr").unwrap().is_empty(),
            "stored in its usual case, so another case is no change"
        );
        go!(doc, set_language(&doc, n, "ZH-hant-tw").unwrap());
        assert_eq!(Resolver::new(&doc).info(n).unwrap().language, "zh-Hant-TW");
        go!(doc, set_language(&doc, n, "").unwrap());
        assert_eq!(
            Resolver::new(&doc).info(n).unwrap().language,
            "",
            "empty: the device's own language"
        );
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
        assert_eq!(
            Resolver::new(&a).info(n).unwrap().trip,
            Some(trip.to_string())
        );
    }

    #[test]
    fn language_tags_are_checked_and_put_in_their_usual_case() {
        for (raw, tag) in [
            ("en", "en"),
            ("EN-us", "en-US"),
            ("zh-hant-tw", "zh-Hant-TW"),
            ("es-419", "es-419"),
            ("sr-LATN-rs", "sr-Latn-RS"),
            ("de-CH-1996", "de-CH-1996"),
            ("ast", "ast"),
            ("en-x-Cave", "en-x-cave"),
        ] {
            assert_eq!(language_tag(raw).as_deref(), Some(tag), "{raw}");
        }
        for bad in [
            "",
            "e",
            "engl",
            "en-",
            "-en",
            "en--US",
            "en_US",
            "fr FR",
            "en-toolongtag",
            "1en",
            "e1",
            "en-U$",
        ] {
            assert!(!is_language(bad), "{bad}");
        }
    }

    /// Two devices start from `base`, `fa` edits one and `fb` the other; each takes the other's ops and they must agree.
    /// Then the ops of both are applied to fresh copies in 24 seeded random orders: every copy must equal the merge.
    fn merged(
        base: &Document,
        fa: impl FnOnce(&mut Document),
        fb: impl FnOnce(&mut Document),
    ) -> Document {
        let mut a = Document::from_json(&base.to_json(), ActorId(10)).unwrap();
        let mut b = Document::from_json(&base.to_json(), ActorId(20)).unwrap();
        fa(&mut a);
        fb(&mut b);
        let (oa, ob) = (a.take_outbox(), b.take_outbox());
        for op in &ob {
            a.apply(op).unwrap();
        }
        for op in &oa {
            b.apply(op).unwrap();
        }
        assert_eq!(a, b, "the two devices agree");
        let all: Vec<_> = oa.iter().chain(&ob).cloned().collect();
        let mut seed = 0xD1B5_4A32_D192_ED03u64;
        for _ in 0..24 {
            let mut ops = all.clone();
            for i in (1..ops.len()).rev() {
                seed ^= seed << 13;
                seed ^= seed >> 7;
                seed ^= seed << 17;
                ops.swap(i, (seed % (i as u64 + 1)) as usize);
            }
            let mut c = Document::from_json(&base.to_json(), ActorId(30)).unwrap();
            for op in &ops {
                c.apply(op).unwrap();
            }
            assert_eq!(c, a, "any order of the same ops gives the same cave");
        }
        a
    }

    #[test]
    fn a_rerecord_on_one_device_and_settings_on_another_agree() {
        let mut base = cave();
        let a2 = station(&base, "A2");
        let n = Id::from_name("note-conc-rerecord");
        go!(base, add(&base, n, &at(Some(a2), "")).unwrap());
        let trip = Id::from_name("trip-conc-rerecord");
        go!(
            base,
            vec![Action::Create {
                id: trip,
                kind: Kind::Trip
            }]
        );
        let again = NewNote {
            sha: "cd".repeat(32),
            seconds: Some(12.0),
            recorded_at: "2026-12-13T16:00:00-05:00".into(),
            text: "second take".into(),
            ..at(Some(a2), "")
        };
        let m = merged(
            &base,
            |a| go!(a, rerecord(a, n, &again).unwrap()),
            |b| {
                go!(b, set_language(b, n, "fr-fr").unwrap());
                go!(b, set_trip(b, &[n], Some(trip)).unwrap());
                go!(
                    b,
                    set_recorded_at(b, n, "2026-12-13T14:00:00-05:00").unwrap()
                );
            },
        );
        // The outcome: the new sound is kept with the language and trip set on the other device (a re-record does not
        // touch them); the time is whichever was written later (last writer wins).
        let info = Resolver::new(&m).info(n).unwrap();
        assert_eq!(m.entity(n).unwrap().text(Field::NoteSha), "cd".repeat(32));
        assert_eq!(
            (info.language.as_str(), info.trip),
            ("fr-FR", Some(trip.to_string()))
        );
        assert!(
            ["2026-12-13T16:00:00-05:00", "2026-12-13T14:00:00-05:00"]
                .contains(&info.recorded_at.as_str())
        );
    }

    #[test]
    fn settings_from_two_devices_in_any_order_give_one_cave() {
        let mut base = cave();
        let a2 = station(&base, "A2");
        let (n1, n2) = (Id::from_name("note-conc-1"), Id::from_name("note-conc-2"));
        go!(base, add(&base, n1, &at(Some(a2), "")).unwrap());
        go!(base, add(&base, n2, &at(Some(a2), "")).unwrap());
        let (t1, t2) = (Id::from_name("trip-conc-a"), Id::from_name("trip-conc-b"));
        go!(
            base,
            vec![
                Action::Create {
                    id: t1,
                    kind: Kind::Trip
                },
                Action::Create {
                    id: t2,
                    kind: Kind::Trip
                }
            ]
        );
        merged(
            &base,
            |a| {
                go!(a, set_trip(a, &[n1, n2], Some(t1)).unwrap());
                go!(a, set_language(a, n1, "de-DE").unwrap());
                go!(a, set_recorded_at(a, n2, "2026-12-13T10:00Z").unwrap());
                go!(a, set_title(a, n1, "sump").unwrap());
            },
            |b| {
                go!(b, set_trip(b, &[n1], Some(t2)).unwrap());
                go!(b, set_language(b, n2, "en-GB").unwrap());
                go!(
                    b,
                    set_recorded_at(b, n2, "2026-12-13T11:30:00+01:00").unwrap()
                );
                go!(b, set_text(b, n1, "the sump is low").unwrap());
            },
        );
    }
}
