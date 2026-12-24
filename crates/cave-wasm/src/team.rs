//! Doors for trips' teams and the cave's cavers (`cave-team`): a trip's team as chips, adding and removing people and
//! their roles, the Cavers list with who edited the cave (and look-alike names), rename, note and Merge, and a trip's
//! station prefix (with the next free letter) and start station. Thin wrappers; the rules are in `cave-team`. Every edit is one undo step in the history of the panel that
//! made it (`scope`: `notebook` for the trip sheet and the Notebook, `cavers` for the Cavers panel).

use crate::{DOC, filelog, record_edit};
use cave_doc::{Action, Document};
use cave_id::Id;
use cave_team::TeamError;
use wasm_bindgen::prelude::*;

fn id(text: &str) -> Option<Id> {
    text.trim().parse().ok()
}

/// Runs a team edit as one undo step in `scope`. `ok` or `error: ...`.
fn team_edit(
    scope: &str,
    build: impl FnOnce(&Document) -> Result<Vec<Action>, TeamError>,
) -> String {
    DOC.with(|d| {
        let mut slot = d.borrow_mut();
        let Some(doc) = slot.as_mut() else {
            return "error: no cave is open".to_string();
        };
        let actions = match build(doc) {
            Ok(a) => a,
            Err(e) => return format!("error: {e}"),
        };
        if actions.is_empty() {
            return "ok".to_string();
        }
        match doc.edit(actions) {
            Ok(edit) => {
                record_edit(scope, &edit);
                "ok".to_string()
            }
            Err(e) => format!("error: {e:?}"),
        }
    })
}

/// JSON of what `f` reads from the open cave, or `empty` with no cave open.
fn read<T: serde::Serialize>(empty: &str, f: impl FnOnce(&Document) -> T) -> String {
    DOC.with(|d| match d.borrow().as_ref() {
        Some(doc) => serde_json::to_string(&f(doc)).unwrap_or_else(|_| empty.to_string()),
        None => empty.to_string(),
    })
}

/// A trip's team as its chips show it (JSON array of `{id, caver, name, role, written}`).
#[wasm_bindgen]
pub fn trip_team(trip: &str) -> String {
    let Some(trip) = id(trip) else {
        return "[]".into();
    };
    read("[]", |doc| cave_team::team(doc, trip))
}

/// Everyone who worked on the open cave (JSON array of `{id, name, note, trips, first, last, edited}`).
#[wasm_bindgen]
pub fn caver_list() -> String {
    let editors = filelog::editor_names();
    read("[]", |doc| cave_team::contributors(doc, &editors))
}

/// Puts the caver called `name` on the trip (making the caver if the cave has none of that name).
#[wasm_bindgen]
pub fn trip_add_member(trip: &str, name: &str, scope: &str) -> String {
    let Some(trip) = id(trip) else {
        return "error: there is no such trip".into();
    };
    team_edit(scope, |doc| cave_team::add_member(doc, trip, name))
}

/// Puts one of the cave's cavers on the trip by id (a pick from this cave's own list: no name is matched).
#[wasm_bindgen]
pub fn trip_add_caver(trip: &str, caver: &str, scope: &str) -> String {
    let (Some(trip), Some(caver)) = (id(trip), id(caver)) else {
        return "error: there is no such trip or caver".into();
    };
    team_edit(scope, |doc| cave_team::add_caver(doc, trip, caver))
}

/// Takes a caver off a trip.
#[wasm_bindgen]
pub fn trip_remove_member(trip: &str, caver: &str, scope: &str) -> String {
    let (Some(trip), Some(caver)) = (id(trip), id(caver)) else {
        return "error: there is no such trip or caver".into();
    };
    team_edit(scope, |doc| cave_team::remove_member(doc, trip, caver))
}

/// Sets what a caver did on a trip.
#[wasm_bindgen]
pub fn trip_set_role(trip: &str, caver: &str, role: &str, scope: &str) -> String {
    let (Some(trip), Some(caver)) = (id(trip), id(caver)) else {
        return "error: there is no such trip or caver".into();
    };
    team_edit(scope, |doc| cave_team::set_role(doc, trip, caver, role))
}

/// Sets the views a trip member draws on the trip's phones (cave mode): `plan`, `profile`, `section`, comma-separated.
#[wasm_bindgen]
pub fn trip_set_draws(trip: &str, caver: &str, draws: &str, scope: &str) -> String {
    let (Some(trip), Some(caver)) = (id(trip), id(caver)) else {
        return "error: there is no such trip or caver".into();
    };
    team_edit(scope, |doc| cave_team::set_draws(doc, trip, caver, draws))
}

/// Renames a caver (the id stays).
#[wasm_bindgen]
pub fn caver_rename(caver: &str, name: &str, scope: &str) -> String {
    let Some(caver) = id(caver) else {
        return "error: there is no such caver".into();
    };
    team_edit(scope, |doc| cave_team::rename(doc, caver, name))
}

/// Sets the note kept about a caver.
#[wasm_bindgen]
pub fn caver_set_note(caver: &str, note: &str, scope: &str) -> String {
    let Some(caver) = id(caver) else {
        return "error: there is no such caver".into();
    };
    team_edit(scope, |doc| cave_team::set_note(doc, caver, note))
}

/// Folds caver `from` into caver `into`: every trip of `from` moves to `into`, and `from` is kept as a record that it
/// is `into` now (`CaverMergedInto`).
#[wasm_bindgen]
pub fn caver_merge(from: &str, into: &str, scope: &str) -> String {
    let (Some(from), Some(into)) = (id(from), id(into)) else {
        return "error: there is no such caver".into();
    };
    team_edit(scope, |doc| cave_team::merge(doc, from, into))
}

/// Sets a trip's station prefix (empty clears it).
#[wasm_bindgen]
pub fn trip_set_prefix(trip: &str, prefix: &str, scope: &str) -> String {
    let Some(trip) = id(trip) else {
        return "error: there is no such trip".into();
    };
    team_edit(scope, |doc| cave_team::set_prefix(doc, trip, prefix))
}

/// Sets the station a trip starts from (`station` empty clears it).
#[wasm_bindgen]
pub fn trip_set_start(trip: &str, station: &str, scope: &str) -> String {
    let Some(trip) = id(trip) else {
        return "error: there is no such trip".into();
    };
    let station = if station.trim().is_empty() {
        None
    } else {
        match id(station) {
            Some(s) => Some(s),
            None => return "error: there is no such station".into(),
        }
    };
    team_edit(scope, |doc| cave_team::set_start(doc, trip, station))
}

/// The prefix the trip sheet suggests for a trip: the first free letter (crates/cave-team `next_free_prefix`).
#[wasm_bindgen]
pub fn trip_next_prefix(trip: &str) -> String {
    let Some(trip) = id(trip) else {
        return String::new();
    };
    DOC.with(|d| {
        d.borrow()
            .as_ref()
            .map(|doc| cave_team::next_free_prefix(doc, trip))
            .unwrap_or_default()
    })
}

/// Who took each photo of the cave (JSON array of `{photo, caver, name}`; photos with no credit left out).
#[wasm_bindgen]
pub fn photo_by_list() -> String {
    read("[]", |doc| {
        doc.ids_of(cave_doc::Kind::Photo)
            .into_iter()
            .filter_map(|photo| {
                let caver = cave_team::photo_by(doc, photo)?;
                let name = doc.entity(caver)?.text(cave_doc::Field::CaverName);
                Some(serde_json::json!({ "photo": photo, "caver": caver, "name": name }))
            })
            .collect::<Vec<_>>()
    })
}

/// Credits photos (`ids`: JSON array of photo ids) to a caver (`caver` empty: not known). One undo step in `scope`.
#[wasm_bindgen]
pub fn photo_set_by(ids: &str, caver: &str, scope: &str) -> String {
    let Ok(ids) = serde_json::from_str::<Vec<Id>>(ids) else {
        return "error: bad photo ids".into();
    };
    let caver = if caver.trim().is_empty() {
        None
    } else {
        match id(caver) {
            Some(c) => Some(c),
            None => return "error: there is no such caver".into(),
        }
    };
    team_edit(scope, |doc| cave_team::set_photo_by(doc, &ids, caver))
}

/// Who a photo taken now on `trip` is credited to (a caver id, or empty): its one photographer, or of several the one
/// in `remembered` (picked last on this device for the trip).
#[wasm_bindgen]
pub fn trip_photographer(trip: &str, remembered: &str) -> String {
    let Some(trip) = id(trip) else {
        return String::new();
    };
    DOC.with(|d| {
        d.borrow()
            .as_ref()
            .and_then(|doc| cave_team::capture_photographer(doc, trip, id(remembered)))
            .map(|c| c.to_string())
            .unwrap_or_default()
    })
}

/// Who recorded each voice note of the cave (JSON array of `{note, caver, name}`; notes with no one recorded left out).
#[wasm_bindgen]
pub fn note_by_list() -> String {
    read("[]", |doc| {
        doc.ids_of(cave_doc::Kind::VoiceNote)
            .into_iter()
            .filter_map(|note| {
                let caver = cave_team::note_by(doc, note)?;
                let name = doc.entity(caver)?.text(cave_doc::Field::CaverName);
                Some(serde_json::json!({ "note": note, "caver": caver, "name": name }))
            })
            .collect::<Vec<_>>()
    })
}

/// Says voice notes (`ids`: JSON array of note ids) were recorded by a caver (`caver` empty: not known). One undo step
/// in `scope`.
#[wasm_bindgen]
pub fn note_set_by(ids: &str, caver: &str, scope: &str) -> String {
    let Ok(ids) = serde_json::from_str::<Vec<Id>>(ids) else {
        return "error: bad note ids".into();
    };
    let caver = if caver.trim().is_empty() {
        None
    } else {
        match id(caver) {
            Some(c) => Some(c),
            None => return "error: there is no such caver".into(),
        }
    };
    team_edit(scope, |doc| cave_team::set_note_by(doc, &ids, caver))
}

/// Says voice notes (`ids`) were recorded by the caver called `name` (the person using the phone), making that caver
/// when the cave has none. One undo step in `scope`.
#[wasm_bindgen]
pub fn note_set_by_name(ids: &str, name: &str, scope: &str) -> String {
    let Ok(ids) = serde_json::from_str::<Vec<Id>>(ids) else {
        return "error: bad note ids".into();
    };
    team_edit(scope, |doc| cave_team::set_note_by_name(doc, &ids, name))
}

/// The other trips that already use `prefix` (JSON array of trip names).
#[wasm_bindgen]
pub fn trip_prefix_clashes(trip: &str, prefix: &str) -> String {
    let Some(trip) = id(trip) else {
        return "[]".into();
    };
    read("[]", |doc| cave_team::prefix_clashes(doc, trip, prefix))
}

#[cfg(test)]
mod tests {
    use super::*;

    const CAVE: &str = r#"{"unit":"m","name":"t","shots":[
        {"from":"A1","to":"A2","distance":10,"azimuth":0,"inclination":0}]}"#;

    fn first_trip() -> String {
        let v: serde_json::Value = serde_json::from_str(&crate::notebook_trips()).unwrap();
        v[0]["id"].as_str().unwrap().to_string()
    }

    fn team_names(trip: &str) -> Vec<String> {
        let v: serde_json::Value = serde_json::from_str(&trip_team(trip)).unwrap();
        v.as_array()
            .unwrap()
            .iter()
            .map(|m| m["name"].as_str().unwrap().to_string())
            .collect()
    }

    fn cavers() -> Vec<serde_json::Value> {
        let v: serde_json::Value = serde_json::from_str(&caver_list()).unwrap();
        v.as_array()
            .unwrap()
            .iter()
            .filter(|c| c["id"].is_string())
            .cloned()
            .collect()
    }

    fn caver(name: &str) -> String {
        cavers().into_iter().find(|c| c["name"] == name).unwrap()["id"]
            .as_str()
            .unwrap()
            .to_string()
    }

    #[test]
    fn a_team_member_is_added_once_and_undone_in_its_own_panel() {
        crate::open_demo(CAVE);
        let t = first_trip();
        assert_eq!(trip_add_member(&t, "Ana Ruiz", "notebook"), "ok");
        assert_eq!(trip_add_member(&t, "ana ruiz", "notebook"), "ok");
        assert_eq!(team_names(&t), ["Ana Ruiz"]);
        assert_eq!(cavers().len(), 1);
        assert!(
            !crate::undo("cavers"),
            "the Cavers panel did nothing to undo"
        );
        assert!(crate::undo("notebook"));
        assert!(team_names(&t).is_empty());
    }

    #[test]
    fn merge_rename_and_prefix_go_through_their_doors() {
        crate::open_demo(CAVE);
        let t1 = first_trip();
        let t2 = crate::notebook_new_trip("Trip 2");
        assert_eq!(trip_add_member(&t1, "Ana Ruis", "notebook"), "ok");
        assert_eq!(trip_add_member(&t2, "Ana Ruiz", "notebook"), "ok");
        let (typo, ana) = (caver("Ana Ruis"), caver("Ana Ruiz"));
        assert_eq!(caver_merge(&typo, &ana, "cavers"), "ok");
        assert_eq!(team_names(&t1), ["Ana Ruiz"]);
        assert_eq!(cavers().len(), 1);
        assert!(crate::undo("cavers"));
        assert_eq!(cavers().len(), 2, "undo brings the merged caver back");
        assert_eq!(caver_rename(&ana, "Ana R. Ruiz", "cavers"), "ok");
        assert_eq!(caver_set_note(&ana, "rigs the drop", "cavers"), "ok");
        assert!(trip_set_prefix(&t1, "B2", "notebook").starts_with("error:"));
        assert_eq!(trip_set_prefix(&t2, "B", "notebook"), "ok");
        assert_eq!(trip_prefix_clashes(&t1, "b"), r#"["Trip 2"]"#);
        assert_eq!(
            trip_next_prefix(&t1),
            "C",
            "A is in the station names, B is Trip 2's"
        );
        assert!(trip_set_start(&t2, "not-an-id", "notebook").starts_with("error:"));
    }

    #[test]
    fn a_photo_is_credited_through_the_doors() {
        crate::open_demo(CAVE);
        let t = first_trip();
        assert_eq!(trip_add_member(&t, "Ana Ruiz", "notebook"), "ok");
        let ana = caver("Ana Ruiz");
        assert_eq!(trip_photographer(&t, ""), "", "no photographer yet");
        assert_eq!(trip_set_role(&t, &ana, "photo", "notebook"), "ok");
        assert_eq!(trip_photographer(&t, ""), ana);
        let photo = Id::from_name("test-photo");
        DOC.with(|d| {
            d.borrow_mut()
                .as_mut()
                .unwrap()
                .edit(vec![Action::Create {
                    id: photo,
                    kind: cave_doc::Kind::Photo,
                }])
                .unwrap();
        });
        assert_eq!(
            photo_set_by(&format!("[\"{photo}\"]"), &ana, "photos"),
            "ok"
        );
        let list: serde_json::Value = serde_json::from_str(&photo_by_list()).unwrap();
        assert_eq!(list[0]["name"], "Ana Ruiz");
        assert!(crate::undo("photos"));
        assert_eq!(photo_by_list(), "[]");
    }

    #[test]
    fn who_recorded_a_note_is_set_through_the_doors_and_undone_in_its_scope() {
        crate::open_demo(CAVE);
        let note = Id::from_name("test-note");
        DOC.with(|d| {
            d.borrow_mut()
                .as_mut()
                .unwrap()
                .edit(vec![Action::Create {
                    id: note,
                    kind: cave_doc::Kind::VoiceNote,
                }])
                .unwrap();
        });
        let ids = format!("[\"{note}\"]");
        assert_eq!(note_set_by_name(&ids, "Dana Lee", "notes"), "ok");
        let list: serde_json::Value = serde_json::from_str(&note_by_list()).unwrap();
        assert_eq!(list[0]["name"], "Dana Lee");
        let dana = caver("Dana Lee");
        assert_eq!(note_set_by(&ids, "", "notes"), "ok");
        assert_eq!(note_by_list(), "[]");
        assert!(crate::undo("notes"));
        assert_eq!(
            note_by_list(),
            format!(r#"[{{"caver":"{dana}","name":"Dana Lee","note":"{note}"}}]"#)
        );
        assert!(crate::undo("notes"));
        assert_eq!(note_by_list(), "[]");
    }
}
