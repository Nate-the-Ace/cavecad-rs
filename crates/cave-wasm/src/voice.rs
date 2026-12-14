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
    /// The note's id from [`note_new`] (its recording was kept first), or empty for a fresh one.
    #[serde(default)]
    id: String,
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
fn apply(
    scope: &str,
    build: impl FnOnce(&Document) -> Result<Vec<cave_doc::Action>, String>,
) -> Result<(), String> {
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
    let raw: Vec<String> =
        serde_json::from_str(json).map_err(|_| "not a list of voice notes".to_string())?;
    raw.iter()
        .map(|s| parse_id(s).ok_or_else(|| "no such voice note".to_string()))
        .collect()
}

fn one(note: &str) -> Result<Id, String> {
    parse_id(note).ok_or_else(|| "no such voice note".to_string())
}

/// The cave's voice notes, JSON `[NoteInfo]` (see `cave_voice::NoteInfo`): by station in survey order (newest first at
/// each), then waiting ones.
#[wasm_bindgen]
pub fn note_list() -> String {
    DOC.with(|d| {
        let list = d
            .borrow()
            .as_ref()
            .map(|doc| Resolver::new(doc).list())
            .unwrap_or_default();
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
    let id = if w.id.is_empty() {
        random_ids().next_id()
    } else {
        match parse_id(&w.id) {
            Some(id) => id,
            None => return "error: not a voice note id".into(),
        }
    };
    let mut path = String::new();
    let r = apply(scope, |doc| {
        if doc.entity(id).is_some() {
            return Err("that voice note is already in the cave".into());
        }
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
            label: if station.is_some() {
                String::new()
            } else {
                w.label.clone()
            },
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

/// A fresh note id and where its recording goes (JSON `{"id", "path"}`): the app keeps the recording there first, then
/// adds the note with that `id`, so a recording that could not be kept never needs an undo.
#[wasm_bindgen]
pub fn note_new(ext: &str) -> String {
    let id = random_ids().next_id();
    serde_json::json!({ "id": id.to_string(), "path": cave_voice::path_of(id, ext) }).to_string()
}

/// Where a Re-record of note `note` with this recording goes (the path [`note_rerecord`] will set), or `error: ...`: the
/// app keeps the new recording there before the Re-record.
#[wasm_bindgen]
pub fn note_rerecord_path(note: &str, sha: &str, ext: &str) -> String {
    match one(note) {
        Ok(id) => cave_voice::rerecord_path(id, sha, ext),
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
    let n = NewNote {
        ext: w.ext,
        sha: w.sha,
        size: w.size,
        text: w.text,
        seconds: w.seconds,
        recorded_at: w.recorded_at,
        ..NewNote::default()
    };
    let path = cave_voice::rerecord_path(id, &n.sha, &n.ext);
    match apply(scope, |doc| {
        cave_voice::rerecord(doc, id, &n).map_err(|e| e.to_string())
    }) {
        Ok(()) => serde_json::json!({ "path": path }).to_string(),
        Err(e) => format!("error: {e}"),
    }
}

/// Moves notes (JSON list of ids) to a station, one undoable edit in `scope`.
#[wasm_bindgen]
pub fn note_move(notes: &str, station: &str, scope: &str) -> String {
    status(ids(notes).and_then(|list| {
        let s = parse_id(station).ok_or("no such station")?;
        apply(scope, |doc| {
            cave_voice::move_to(doc, &list, s).map_err(|e| e.to_string())
        })
    }))
}

/// Sets a note's title, one undoable edit in `scope`.
#[wasm_bindgen]
pub fn note_set_title(note: &str, text: &str, scope: &str) -> String {
    status(one(note).and_then(|n| {
        apply(scope, |doc| {
            cave_voice::set_title(doc, n, text).map_err(|e| e.to_string())
        })
    }))
}

/// Sets what a note says as text (the transcript, or a person's correction), one undoable edit in `scope`.
#[wasm_bindgen]
pub fn note_set_text(note: &str, text: &str, scope: &str) -> String {
    status(one(note).and_then(|n| {
        apply(scope, |doc| {
            cave_voice::set_text(doc, n, text).map_err(|e| e.to_string())
        })
    }))
}

/// Takes notes (JSON list of ids) out of the cave, one undoable edit in `scope`. Their recordings stay in the package.
#[wasm_bindgen]
pub fn note_remove(notes: &str, scope: &str) -> String {
    status(ids(notes).and_then(|list| {
        apply(scope, |doc| {
            cave_voice::remove(doc, &list).map_err(|e| e.to_string())
        })
    }))
}

/// Moves notes (JSON list of ids) to a trip (empty: none), one undoable edit in `scope`.
#[wasm_bindgen]
pub fn note_set_trip(notes: &str, trip: &str, scope: &str) -> String {
    status(ids(notes).and_then(|list| {
        let t = if trip.is_empty() {
            None
        } else {
            Some(parse_id(trip).ok_or("no such trip")?)
        };
        apply(scope, |doc| {
            cave_voice::set_trip(doc, &list, t).map_err(|e| e.to_string())
        })
    }))
}

/// Sets when a note was recorded (ISO 8601 with its offset; empty clears it), one undoable edit in `scope`.
#[wasm_bindgen]
pub fn note_set_recorded(note: &str, iso: &str, scope: &str) -> String {
    status(one(note).and_then(|n| {
        apply(scope, |doc| {
            cave_voice::set_recorded_at(doc, n, iso).map_err(|e| e.to_string())
        })
    }))
}

/// Sets the language a note's transcript is made in (BCP-47; empty: the device's own), one undoable edit in `scope`.
#[wasm_bindgen]
pub fn note_set_language(note: &str, lang: &str, scope: &str) -> String {
    status(one(note).and_then(|n| {
        apply(scope, |doc| {
            cave_voice::set_language(doc, n, lang).map_err(|e| e.to_string())
        })
    }))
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
                    (!label.is_empty() && r.by_label(&label) == Some(id))
                        .then(|| (id.to_string(), label))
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
        assert_eq!(
            (
                l.len(),
                l[0]["station"].clone(),
                l[0]["waiting"].clone(),
                l[0]["seconds"].clone()
            ),
            (1, json!(id), json!(false), json!(41.0))
        );
        assert!(crate::undo("notebook"));
        assert!(list().is_empty());
    }

    #[test]
    fn a_note_added_after_its_recording_was_kept_takes_the_planned_id_and_path() {
        open_pitfall();
        let [(a, _), _] = two_stations();
        let plan: Value = serde_json::from_str(&note_new("M4A")).unwrap();
        let nid = plan["id"].as_str().unwrap().to_string();
        let add = || {
            note_add(
                &json!({"id": nid, "ext": "M4A", "sha": sha(), "size": 5, "station": a})
                    .to_string(),
                "notebook",
            )
        };
        let r: Value = serde_json::from_str(&add()).unwrap();
        assert_eq!(
            (r["id"].clone(), r["path"].clone()),
            (plan["id"].clone(), plan["path"].clone())
        );
        assert_eq!(
            list()[0]["path"],
            plan["path"],
            "the recording is where it was kept"
        );
        assert!(add().starts_with("error"), "the same id twice is refused");
        assert!(
            note_add(
                &json!({"id": "nope", "ext": "m4a", "sha": sha(), "size": 5, "station": a})
                    .to_string(),
                "notebook"
            )
            .starts_with("error")
        );
        let to = note_rerecord_path(&nid, &"cd".repeat(32), "WEBM");
        let back: Value = serde_json::from_str(&note_rerecord(
            &nid,
            &json!({"ext": "WEBM", "sha": "cd".repeat(32), "size": 9}).to_string(),
            "notebook",
        ))
        .unwrap();
        assert_eq!(
            back["path"], to,
            "a Re-record lands where its recording was kept"
        );
        assert!(note_rerecord_path("nope", &sha(), "m4a").starts_with("error"));
    }

    #[test]
    fn a_note_recorded_before_its_station_waits_for_the_label() {
        open_pitfall();
        let out = note_add(
            &json!({"ext": "webm", "sha": sha(), "size": 10, "station": "", "label": "NEW 99"})
                .to_string(),
            "notebook",
        );
        assert!(!out.starts_with("error"), "{out}");
        let l = list();
        assert_eq!(
            (l[0]["station"].clone(), l[0]["waiting"].clone()),
            (Value::Null, Value::Bool(true))
        );
        assert_eq!(l[0]["station_label"], "NEW 99");
    }

    #[test]
    fn title_text_move_and_remove_are_undone_in_the_notes_panel() {
        open_pitfall();
        let [(a, _), (b, _)] = two_stations();
        let r: Value = serde_json::from_str(&note_add(
            &json!({"ext": "m4a", "sha": sha(), "size": 5, "station": a}).to_string(),
            "notes",
        ))
        .unwrap();
        let nid = r["id"].as_str().unwrap().to_string();
        assert_eq!(note_set_title(&nid, "Bat roost", "notes"), "ok");
        assert_eq!(note_set_text(&nid, "on the ceiling", "notes"), "ok");
        assert_eq!(note_move(&json!([nid]).to_string(), &b, "notes"), "ok");
        assert_eq!(
            (
                list()[0]["title"].clone(),
                list()[0]["text"].clone(),
                list()[0]["station"].clone()
            ),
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
        assert!(
            note_add(
                &json!({"ext": "txt", "sha": sha(), "size": 5, "station": a}).to_string(),
                "notes"
            )
            .starts_with("error")
        );
        assert!(
            note_add(
                &json!({"ext": "m4a", "sha": sha(), "size": 5, "station": "nope"}).to_string(),
                "notes"
            )
            .starts_with("error")
        );
        assert!(note_move(r#"["nope"]"#, &a, "notes").starts_with("error"));
        assert!(note_set_title("nope", "x", "notes").starts_with("error"));
        assert!(
            note_rerecord(
                "nope",
                &json!({"ext": "m4a", "sha": sha(), "size": 5}).to_string(),
                "notes"
            )
            .starts_with("error")
        );
    }

    #[test]
    fn a_note_keeps_its_trip_and_a_rerecord_keeps_the_note() {
        open_pitfall();
        let [(a, _), _] = two_stations();
        let trip = DOC
            .with(|d| d.borrow().as_ref().unwrap().ids_of(cave_doc::Kind::Trip)[0])
            .to_string();
        let r: Value = serde_json::from_str(&note_add(&json!({"ext": "m4a", "sha": sha(), "size": 5, "station": a, "trip": trip, "title": "Lead"}).to_string(), "notes")).unwrap();
        let nid = r["id"].as_str().unwrap().to_string();
        assert_eq!(list()[0]["trip"], trip, "the session's trip");
        let first = list()[0]["path"].clone();
        let back: Value = serde_json::from_str(&note_rerecord(
            &nid,
            &json!({"ext": "m4a", "sha": "cd".repeat(32), "size": 9, "seconds": 3.0}).to_string(),
            "notebook",
        ))
        .unwrap();
        assert_eq!(back["path"], format!("audio/{nid}-cdcdcdcd.m4a"));
        assert_eq!(
            (
                list().len(),
                list()[0]["path"].clone(),
                list()[0]["title"].clone()
            ),
            (1, back["path"].clone(), json!("Lead"))
        );
        assert!(crate::undo("notebook"));
        assert_eq!(
            list()[0]["path"],
            first,
            "undoing the Re-record brings the old recording back"
        );
    }

    #[test]
    fn trip_time_and_language_are_undone_in_notes() {
        open_pitfall();
        let [(a, _), _] = two_stations();
        let r: Value = serde_json::from_str(&note_add(
            &json!({"ext": "m4a", "sha": sha(), "size": 5, "station": a}).to_string(),
            "notes",
        ))
        .unwrap();
        let nid = r["id"].as_str().unwrap().to_string();
        assert_eq!(note_set_language(&nid, "fr-FR", "notes"), "ok");
        assert_eq!(list()[0]["language"], "fr-FR");
        assert!(note_set_language(&nid, "fr FR!", "notes").starts_with("error"));
        assert_eq!(
            note_set_recorded(&nid, "2026-12-13T14:05:00-05:00", "notes"),
            "ok"
        );
        assert_eq!(list()[0]["recorded_at"], "2026-12-13T14:05:00-05:00");
        let before = list()[0]["trip"].clone();
        assert_eq!(note_set_trip(&json!([nid]).to_string(), "", "notes"), "ok");
        assert_eq!(list()[0]["trip"], Value::Null);
        assert!(crate::undo("notes"));
        assert_eq!(list()[0]["trip"], before);
        assert!(crate::undo("notes"));
        assert_eq!(
            list()[0]["recorded_at"],
            "",
            "each change is its own undo step in Notes"
        );
    }
}
