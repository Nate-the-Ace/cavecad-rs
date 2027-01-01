//! Doors for profiles: which stations each goes through, the ones people make, and the scans under them.

use crate::{DOC, random_ids, record_edit};
use cave_doc::{Action, Document};
use cave_id::Id;
use serde::Serialize;
use wasm_bindgen::prelude::*;

/// Runs an edit of the profiles as one undo step in the Profile panel.
fn edit(build: impl FnOnce(&Document) -> Result<Vec<Action>, String>) -> Result<(), String> {
    DOC.with(|d| {
        let mut slot = d.borrow_mut();
        let doc = slot.as_mut().ok_or("no cave is open")?;
        let actions = build(doc)?;
        if !actions.is_empty() {
            let edit = doc.edit(actions).map_err(|e| format!("{e:?}"))?;
            record_edit("profile", &edit);
        }
        Ok(())
    })
}

fn said(e: cave_draw::DrawError) -> String {
    match e {
        cave_draw::DrawError::BadName => {
            format!(
                "A profile needs a name of up to {} letters.",
                cave_draw::MAX_PROFILE_NAME
            )
        }
        cave_draw::DrawError::NoStations => "A profile needs two different stations.".into(),
        cave_draw::DrawError::NoSuchProfile => "There is no such profile.".into(),
        e => format!("{e:?}"),
    }
}

fn answer(r: Result<(), String>) -> String {
    r.map_or_else(|e| format!("error: {e}"), |()| "ok".into())
}

/// `stops` (JSON array of station ids) as ids that a profile can go through.
fn stops_from(doc: &Document, stops: &str) -> Result<Vec<Id>, String> {
    let stops: Vec<Id> = serde_json::from_str::<Vec<String>>(stops)
        .ok()
        .and_then(|v| v.iter().map(|s| s.parse().ok()).collect())
        .ok_or("unreadable stations")?;
    match cave_scene::profile_refusal(doc, &stops) {
        Some(why) => Err(why),
        None => Ok(stops),
    }
}

/// Sets the stations a profile goes through (`key`: a survey's key, or a made profile's id; `stops`: JSON array of
/// station ids, first to last). An empty list puts a survey's own profile back to finding its ends. One undo step in
/// `profile`. Returns `ok` or `error: ...`.
#[wasm_bindgen]
pub fn profile_set_stops(key: &str, stops: &str) -> String {
    answer(edit(|doc| {
        if cave_scene::profile_frames(doc, key, false).is_none() {
            return Err("There is no such profile.".into());
        }
        cave_draw::set_profile_stops(doc, key, &stops_from(doc, stops)?).map_err(said)
    }))
}

/// Changes where a profile goes: `what` is `first`, `last`, `through` or `without` (with a `station` id), or `turn`. An
/// end moved along the profile shortens it, one moved to the next station on carries it on, any other goes the shortest
/// way. One undo step in `profile`. Returns `ok` or `error: ...`.
#[wasm_bindgen]
pub fn profile_move(key: &str, what: &str, station: &str) -> String {
    answer(edit(|doc| {
        use cave_scene::ProfileMove as M;
        let change = match (what, station.parse::<Id>()) {
            ("turn", _) => M::Turn,
            ("first", Ok(x)) => M::First(x),
            ("last", Ok(x)) => M::Last(x),
            ("through", Ok(x)) => M::Through(x),
            ("without", Ok(x)) => M::Without(x),
            _ => return Err("There is no such station.".into()),
        };
        let stops = cave_scene::profile_moved(doc, key, change)?;
        cave_draw::set_profile_stops(doc, key, &stops).map_err(said)
    }))
}

/// Makes a profile called `name` through `stops` (JSON array of station ids). One undo step in `profile`. Returns its
/// key, or `error: ...`.
#[wasm_bindgen]
pub fn profile_add(name: &str, stops: &str) -> String {
    let mut key = String::new();
    match edit(|doc| {
        let (id, actions) =
            cave_draw::add_profile(doc, &mut random_ids(), name, &stops_from(doc, stops)?)
                .map_err(said)?;
        key = id.to_string();
        Ok(actions)
    }) {
        Ok(()) => key,
        Err(e) => format!("error: {e}"),
    }
}

/// Renames a profile a person made. One undo step in `profile`. Returns `ok` or `error: ...`.
#[wasm_bindgen]
pub fn profile_rename(key: &str, name: &str) -> String {
    answer(edit(|doc| {
        cave_draw::rename_profile(doc, key, name).map_err(said)
    }))
}

/// Deletes a profile a person made; what is drawn along it stays (it belongs to the survey's legs). One undo step in
/// `profile`. Returns `ok` or `error: ...`.
#[wasm_bindgen]
pub fn profile_remove(key: &str) -> String {
    answer(edit(|doc| {
        cave_draw::remove_profile(doc, key).map_err(said)
    }))
}

/// A scan under a profile.
#[derive(Clone, Serialize)]
pub(crate) struct Under {
    /// Where it lies, in this profile's metres.
    #[serde(flatten)]
    placed: cave_scans::Placed,
    /// The view its matches are kept in: this profile, or the survey whose stretch this is.
    view: String,
    /// How far along the profile it shows, from and to (`null`: no limit that side).
    #[serde(skip_serializing_if = "Option::is_none")]
    clip: Option<[Option<f64>; 2]>,
}

/// The places a view's matches are read against on a profile: its stations, then those beyond its ends.
pub(crate) fn places(room: &cave_scene::ScanRoom) -> impl Iterator<Item = (Id, (f64, f64))> + '_ {
    room.stations
        .iter()
        .chain(&room.beyond)
        .map(|(id, p)| (*id, (p[0], p[1])))
}

/// Every scan a profile shows: those placed on it, and on legs none of those cover, the scans placed on the profile of
/// the survey the leg belongs to, cut to that stretch.
pub(crate) fn scans_under(doc: &Document, key: &str, adjusted: bool) -> Vec<Under> {
    let Some(room) = cave_scene::profile_scan_room(doc, key, adjusted) else {
        return Vec::new();
    };
    let index: std::collections::HashMap<Id, usize> = room
        .stations
        .iter()
        .enumerate()
        .map(|(i, (id, _))| (*id, i))
        .collect();
    let view = format!("profile:{key}");
    let cut = (room.cut != [None, None]).then_some(room.cut);
    let mut covered = vec![false; room.stations.len()];
    let mut out: Vec<Under> = Vec::new();
    let span = |p: &cave_scans::Placed| -> Option<(usize, usize)> {
        let on: Vec<usize> = p
            .stations
            .iter()
            .filter_map(|s| index.get(s).copied())
            .collect();
        Some((*on.iter().min()?, *on.iter().max()?))
    };
    for p in cave_scans::placements(doc, &view, &places(&room).collect()) {
        if let Some((a, b)) = span(&p) {
            covered[a..b].fill(true);
        }
        out.push(Under {
            placed: p,
            view: view.clone(),
            clip: cut,
        });
    }
    for share in &room.shares {
        let from = format!("profile:{}", share.run);
        // the survey's own profile may be turned round or start elsewhere: its scans are read on its natural layout
        let there: cave_scans::Positions =
            cave_scene::profile_axes_whole(doc, &share.run, adjusted)
                .unwrap_or_default()
                .iter()
                .filter_map(|a| Some((a.id.parse().ok()?, (a.s, a.z))))
                .collect();
        for p in cave_scans::placements(doc, &from, &there) {
            let mut moved = p.clone();
            moved.along(share.sign, share.shift);
            // the legs of the stretch this page reaches that nothing nearer covers, each run of them on its own
            let Some((a, b)) = span(&p) else { continue };
            let (a, b) = (a.max(share.span.0), b.min(share.span.1));
            let mut k = a;
            while k < b {
                if covered[k] {
                    k += 1;
                    continue;
                }
                let start = k;
                while k < b && !covered[k] {
                    k += 1;
                }
                out.push(Under {
                    placed: moved.clone(),
                    view: from.clone(),
                    clip: Some([Some(room.stations[start].1[0]), Some(room.stations[k].1[0])]),
                });
            }
        }
    }
    out
}

/// Every scan the profile `key` shows, as `scan_placements` gives them with `view` (where its matches are kept) and
/// `clip` (`[from, to]` along the profile, either `null`; absent for all of it).
#[wasm_bindgen]
pub fn profile_scans(key: &str, adjusted: bool) -> String {
    DOC.with(|d| {
        let slot = d.borrow();
        let v = slot
            .as_ref()
            .map(|doc| scans_under(doc, key, adjusted))
            .unwrap_or_default();
        serde_json::to_string(&v).unwrap_or_else(|_| "[]".into())
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::Value;

    const CAVE: &str = r#"{"unit":"m","name":"p","shots":[
        {"from":"A1","to":"A2","distance":10,"azimuth":90,"inclination":0},
        {"from":"A2","to":"A3","distance":10,"azimuth":90,"inclination":-10},
        {"from":"A3","to":"A4","distance":10,"azimuth":90,"inclination":5},
        {"from":"A4","to":"B1","distance":6,"azimuth":90,"inclination":0},
        {"from":"B1","to":"B2","distance":8,"azimuth":90,"inclination":-20},
        {"from":"B2","to":"B3","distance":8,"azimuth":90,"inclination":0}]}"#;

    fn json(s: &str) -> Value {
        serde_json::from_str(s).unwrap_or_else(|e| panic!("{e}: {s}"))
    }

    fn band(key: &str) -> Value {
        json(&crate::profile_band(key, true))
    }

    fn station(label: &str) -> String {
        DOC.with(|d| {
            let slot = d.borrow();
            let doc = slot.as_ref().unwrap();
            doc.ids_of(cave_doc::Kind::Station)
                .into_iter()
                .find(|x| doc.entity(*x).unwrap().text(cave_doc::Field::StationLabel) == label)
                .unwrap()
                .to_string()
        })
    }

    fn names(key: &str) -> String {
        band(key)["stations"]
            .as_array()
            .unwrap()
            .iter()
            .map(|x| x["label"].as_str().unwrap())
            .collect::<Vec<_>>()
            .join(" ")
    }

    fn draw(key: &str, a: &str, b: &str, up: f64) -> String {
        let at = |l: &str| {
            let v = band(key);
            let x = v["stations"]
                .as_array()
                .unwrap()
                .iter()
                .find(|x| x["label"] == l)
                .unwrap()
                .clone();
            [x["s"].as_f64().unwrap(), x["z"].as_f64().unwrap() + up]
        };
        let (p, q) = (at(a), at(b));
        let mid = [(p[0] + q[0]) / 2.0, (p[1] + q[1]) / 2.0 + 0.2];
        let r = crate::add_profile_sketch(
            key,
            "wall",
            &serde_json::to_string(&[p, mid, q]).unwrap(),
            "",
            false,
            true,
            "",
            "",
        );
        assert_eq!(r, "ok");
        crate::last_added_id()
    }

    #[test]
    fn profiles_are_made_moved_and_undone_in_the_profile_panel() {
        crate::open_demo(CAVE);
        assert_eq!(names("A"), "A1 A2 A3 A4 B1");
        assert_eq!(profile_move("A", "last", &station("B3")), "ok");
        assert_eq!(names("A"), "A1 A2 A3 A4 B1 B2 B3");
        assert_eq!(band("A")["auto"], false);
        assert_eq!(profile_move("A", "turn", ""), "ok");
        assert_eq!(names("A"), "B3 B2 B1 A4 A3 A2 A1");
        assert!(crate::undo("profile"));
        assert!(crate::undo("profile"));
        assert_eq!(names("A"), "A1 A2 A3 A4 B1");
        let stops = serde_json::to_string(&[station("A2"), station("B2")]).unwrap();
        let key = profile_add("  Main   passage ", &stops);
        assert!(!key.starts_with("error"), "{key}");
        assert_eq!(names(&key), "A2 A3 A4 B1 B2");
        let list = json(&crate::profile_runs(true));
        assert_eq!(
            list.as_array().unwrap().last().unwrap()["name"],
            "Main passage"
        );
        assert!(profile_rename(&key, "").contains("needs a name"));
        assert_eq!(profile_rename(&key, "Trunk"), "ok");
        assert!(
            profile_add("x", &serde_json::to_string(&[station("A2")]).unwrap()).contains("two")
        );
        assert_eq!(profile_remove(&key), "ok");
        assert_eq!(crate::profile_band(&key, true), "null");
        assert!(crate::undo("profile"));
        assert_eq!(names(&key), "A2 A3 A4 B1 B2");
    }

    #[test]
    fn a_line_moved_on_another_profile_moves_everywhere_and_a_piece_is_never_reshaped() {
        crate::open_demo(CAVE);
        let id = draw("A", "A3", "A4", 2.0);
        let stops = serde_json::to_string(&[station("B3"), station("A2")]).unwrap();
        let key = profile_add("Back", &stops);
        let line = |key: &str| {
            band(key)["sketches"]
                .as_array()
                .unwrap()
                .iter()
                .find(|k| k["id"] == id.as_str())
                .unwrap_or_else(|| panic!("{key}"))
                .clone()
        };
        let up = |v: &Value, d: f64| -> String {
            let p: Vec<[f64; 2]> = serde_json::from_value(v["points"].clone()).unwrap();
            serde_json::to_string(&p.iter().map(|q| [q[0], q[1] + d]).collect::<Vec<_>>()).unwrap()
        };
        let was = line("A");
        assert_eq!(
            crate::edit_line(&id, &up(&line(&key), 1.0), "", true, &key),
            "ok"
        );
        let now = line("A");
        let heights = |v: &Value| -> Vec<f64> {
            serde_json::from_value::<Vec<[f64; 2]>>(v["points"].clone())
                .unwrap()
                .iter()
                .map(|p| p[1])
                .collect()
        };
        for (a, b) in heights(&was).iter().zip(heights(&now)) {
            assert!(
                (b - a - 1.0).abs() < 1e-6,
                "raised by 1 m from the other side"
            );
        }
        // over the end of A
        let long = draw(&key, "A3", "B2", 2.0);
        assert_eq!(profile_move("A", "last", &station("A4")), "ok");
        let v = band("A");
        let piece = v["sketches"]
            .as_array()
            .unwrap()
            .iter()
            .find(|k| k["id"] == long.as_str())
            .unwrap();
        assert_eq!(piece["clipped"], true);
        let r = crate::edit_line(&long, &up(piece, 1.0), "", true, "A");
        assert!(r.contains("past the end"), "{r}");
        let plan = serde_json::json!({"remove": [], "edits": [{"id": long, "points": [[0.0, 0.0], [1.0, 1.0]], "widths": null}], "adds": []});
        let before = crate::profile_band(&key, true);
        crate::erase_lines("profile", "A", true, &plan.to_string());
        assert_eq!(
            crate::profile_band(&key, true),
            before,
            "the eraser leaves it whole"
        );
    }

    #[test]
    fn a_surveys_scan_shows_on_every_profile_over_its_legs() {
        crate::open_demo(CAVE);
        let trip =
            DOC.with(|d| d.borrow().as_ref().unwrap().ids_of(cave_doc::Kind::Trip)[0].to_string());
        let at = |key: &str, l: &str| {
            let v = band(key);
            let x = v["stations"]
                .as_array()
                .unwrap()
                .iter()
                .find(|x| x["label"] == l)
                .unwrap()
                .clone();
            (x["s"].as_f64().unwrap(), x["z"].as_f64().unwrap())
        };
        for l in ["A1", "A2", "A4"] {
            let (s, z) = at("A", l);
            let r = crate::scan_add_anchor(
                &trip,
                "profile:A",
                "a.png",
                100.0 + s * 10.0,
                500.0 - z * 10.0,
                &station(l),
            );
            assert_eq!(r, "ok");
        }
        let stops = serde_json::to_string(&[station("B3"), station("A2")]).unwrap();
        let key = profile_add("Back", &stops);
        let v = json(&profile_scans(&key, true));
        assert_eq!(v.as_array().unwrap().len(), 1, "{v}");
        let p = &v[0];
        assert_eq!(p["view"], "profile:A");
        let clip: Vec<f64> = serde_json::from_value(p["clip"].clone()).unwrap();
        assert!(
            (clip[0] - at(&key, "A4").0).abs() < 1e-6 && (clip[1] - at(&key, "A2").0).abs() < 1e-6
        );
        // the spot matched to A4 lies on A4 here too, and what was above it is above it still
        let m: Vec<f64> = serde_json::from_value(p["matrix"].clone()).unwrap();
        let (s, z) = at("A", "A4");
        let (px, py) = (100.0 + s * 10.0, 500.0 - z * 10.0);
        let put = |px: f64, py: f64| (m[0] * px + m[1] * py + m[2], m[3] * px + m[4] * py + m[5]);
        let (a, b) = (put(px, py), put(px, py - 10.0));
        let want = at(&key, "A4");
        assert!(
            (a.0 - want.0).abs() < 1e-3 && (a.1 - want.1).abs() < 1e-3,
            "{a:?} {want:?}"
        );
        assert!((b.1 - a.1 - 1.0).abs() < 1e-3, "up is up");
        // shortened, A shows its page as far as its end, in the same place
        let whole = json(&profile_scans("A", true))[0].clone();
        assert!(whole.get("clip").is_none());
        assert_eq!(profile_move("A", "last", &station("A3")), "ok");
        let cut = json(&profile_scans("A", true))[0].clone();
        assert_eq!(cut["matrix"], whole["matrix"]);
        assert!(
            cut["clip"][0].is_null()
                && (cut["clip"][1].as_f64().unwrap() - at("A", "A3").0).abs() < 1e-9
        );
    }
}
