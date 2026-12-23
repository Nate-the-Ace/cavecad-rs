//! Station photos for the browser: the cave's photos with where each sits, adding one (from the phone's camera or the
//! Photos panel), moving, captioning and removing them. Thin wrappers; the rules are in `cave-photo`.

use crate::{DOC, parse_id, random_ids, record_edit};
use cave_doc::Document;
use cave_id::{Id, IdSource};
use cave_photo::{NewPhoto, Resolver};
use serde::Deserialize;
use wasm_bindgen::prelude::*;

/// What the app sends to add a photo: `station` is a station id or empty; `label` is the standing station's label;
/// `trip` the survey session's trip or empty.
#[derive(Deserialize)]
struct Wire {
    /// The photo's id from [`photo_new`] (its picture was kept first), or empty for a fresh one.
    #[serde(default)]
    id: String,
    ext: String,
    sha: String,
    size: u64,
    #[serde(default)]
    station: String,
    #[serde(default)]
    label: String,
    /// The trip it was taken on (an id), or empty: then the trip that reached its station, if any.
    #[serde(default)]
    trip: String,
    #[serde(default)]
    caption: String,
    #[serde(default)]
    heading: Option<f64>,
    #[serde(default)]
    tilt: Option<f64>,
    #[serde(default)]
    taken_at: String,
    /// A clip's length in seconds (read from the file by the app); absent for a still.
    #[serde(default)]
    seconds: Option<f64>,
}

/// Runs a photo edit as one undoable edit in `scope`.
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
        serde_json::from_str(json).map_err(|_| "not a list of photos".to_string())?;
    raw.iter()
        .map(|s| parse_id(s).ok_or_else(|| "no such photo".to_string()))
        .collect()
}

/// The cave's photos, JSON `[PhotoInfo]` (see `cave_photo::PhotoInfo`): by station in survey order, then waiting ones.
#[wasm_bindgen]
pub fn photo_list() -> String {
    DOC.with(|d| {
        let list = d
            .borrow()
            .as_ref()
            .map(|doc| {
                Resolver::new(doc)
                    .list()
                    .into_iter()
                    .map(|mut p| {
                        // a clip placed by its cards is at the CURRENT card's station (derived, unless a person chose one)
                        if let Some((sid, label)) = crate::depth::placed_station(&p.id)
                            .filter(|(s, _)| p.station.as_deref() != Some(s))
                        {
                            p.station = Some(sid);
                            p.station_label = label;
                            p.waiting = false;
                        }
                        p
                    })
                    .collect::<Vec<_>>()
            })
            .unwrap_or_default();
        serde_json::to_string(&list).unwrap_or_else(|_| "[]".into())
    })
}

/// Replaces a photo's picture (Retake; JSON as for [`photo_add`], station, label and caption ignored), one undoable edit
/// in `scope`. Gives back `{"path"}` (where the new picture goes), or `error: ...`.
#[wasm_bindgen]
pub fn photo_retake(photo: &str, json: &str, scope: &str) -> String {
    let w: Wire = match serde_json::from_str(json) {
        Ok(w) => w,
        Err(e) => return format!("error: {e}"),
    };
    let Some(id) = parse_id(photo) else {
        return "error: no such photo".into();
    };
    let p = NewPhoto {
        ext: w.ext,
        sha: w.sha,
        size: w.size,
        heading: w.heading,
        tilt: w.tilt,
        taken_at: w.taken_at,
        seconds: w.seconds,
        ..NewPhoto::default()
    };
    let path = cave_photo::retake_path(id, &p.sha, &p.ext);
    match apply(scope, |doc| {
        cave_photo::retake(doc, id, &p).map_err(|e| e.to_string())
    }) {
        Ok(()) => serde_json::json!({ "path": path }).to_string(),
        Err(e) => format!("error: {e}"),
    }
}

/// A fresh photo id and where its picture goes (JSON `{"id", "path"}`): the app keeps the picture there first, then adds
/// the photo with that `id`, so a picture that could not be kept never needs an undo.
#[wasm_bindgen]
pub fn photo_new(ext: &str) -> String {
    let id = random_ids().next_id();
    serde_json::json!({ "id": id.to_string(), "path": cave_photo::path_of(id, ext) }).to_string()
}

/// Where a retake of photo `photo` with this picture goes (the path [`photo_retake`] will set), or `error: ...`: the app
/// keeps the new picture there before the retake.
#[wasm_bindgen]
pub fn photo_retake_path(photo: &str, sha: &str, ext: &str) -> String {
    match parse_id(photo) {
        Some(id) => cave_photo::retake_path(id, sha, ext),
        None => "error: no such photo".into(),
    }
}

/// Adds a photo (JSON: `id` (from [`photo_new`], or empty), `ext`, `sha`, `size`, `station`, `label`, `trip`, `caption`, `heading`, `tilt`, `taken_at`) as
/// one undoable edit in `scope` (the panel it was taken or added in). Its station is the one with id `station`; else the
/// station named `label` (first in survey order); else it waits for `label`. Its trip is `trip`, else the trip that
/// reached its station. Gives back `{"id", "path"}` (where the
/// picture goes in the package), or `error: ...`.
#[wasm_bindgen]
pub fn photo_add(json: &str, scope: &str) -> String {
    let w: Wire = match serde_json::from_str(json) {
        Ok(w) => w,
        Err(e) => return format!("error: {e}"),
    };
    let id = if w.id.is_empty() {
        random_ids().next_id()
    } else {
        match parse_id(&w.id) {
            Some(id) => id,
            None => return "error: not a photo id".into(),
        }
    };
    let mut path = String::new();
    let r = apply(scope, |doc| {
        if doc.entity(id).is_some() {
            return Err("that photo is already in the cave".into());
        }
        let station = if w.station.is_empty() {
            Resolver::new(doc).by_label(&w.label)
        } else {
            Some(parse_id(&w.station).ok_or("no such station")?)
        };
        let trip = if w.trip.is_empty() {
            station.and_then(|s| cave_photo::trip_at(doc, s))
        } else {
            Some(parse_id(&w.trip).ok_or("no such trip")?)
        };
        let p = NewPhoto {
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
            caption: w.caption.clone(),
            heading: w.heading,
            tilt: w.tilt,
            taken_at: w.taken_at.clone(),
            seconds: w.seconds,
        };
        path = cave_photo::path_of(id, &p.ext);
        cave_photo::add(doc, id, &p).map_err(|e| e.to_string())
    });
    match r {
        Ok(()) => serde_json::json!({ "id": id.to_string(), "path": path }).to_string(),
        Err(e) => format!("error: {e}"),
    }
}

/// Moves photos (JSON list of ids) to a station, one undoable edit in `scope`.
#[wasm_bindgen]
pub fn photo_move(photos: &str, station: &str, scope: &str) -> String {
    status(ids(photos).and_then(|list| {
        let s = parse_id(station).ok_or("no such station")?;
        apply(scope, |doc| {
            cave_photo::move_to(doc, &list, s).map_err(|e| e.to_string())
        })
    }))
}

/// Sets a photo's caption, one undoable edit in `scope`.
#[wasm_bindgen]
pub fn photo_set_caption(photo: &str, text: &str, scope: &str) -> String {
    status(
        parse_id(photo)
            .ok_or_else(|| "no such photo".to_string())
            .and_then(|p| {
                apply(scope, |doc| {
                    cave_photo::set_caption(doc, p, text).map_err(|e| e.to_string())
                })
            }),
    )
}

/// Takes photos (JSON list of ids) out of the cave, one undoable edit in `scope`. Their pictures stay in the package.
#[wasm_bindgen]
pub fn photo_remove(photos: &str, scope: &str) -> String {
    status(ids(photos).and_then(|list| {
        apply(scope, |doc| {
            cave_photo::remove(doc, &list).map_err(|e| e.to_string())
        })
    }))
}

/// A number from the page, or `None` for NaN (the page's "unset").
fn opt(x: f64) -> Option<f64> {
    x.is_finite().then_some(x)
}

/// A trip id from the page, or `None` for empty.
fn trip_of(trip: &str) -> Result<Option<Id>, String> {
    if trip.is_empty() {
        Ok(None)
    } else {
        parse_id(trip)
            .map(Some)
            .ok_or_else(|| "no such trip".to_string())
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
        apply(scope, |doc| {
            cave_photo::set_trip(doc, &list, t).map_err(|e| e.to_string())
        })
    }))
}

/// Sets when a photo was taken (ISO 8601 with its offset; empty clears it), one undoable edit in `scope`.
#[wasm_bindgen]
pub fn photo_set_taken(photo: &str, iso: &str, scope: &str) -> String {
    status(photo_of(photo).and_then(|p| {
        apply(scope, |doc| {
            cave_photo::set_taken_at(doc, p, iso).map_err(|e| e.to_string())
        })
    }))
}

/// Turns photos (JSON list of ids) by `delta` degrees ("Turn all by"), one undoable edit in `scope`.
#[wasm_bindgen]
pub fn photo_turn_heading(photos: &str, delta: f64, scope: &str) -> String {
    status(ids(photos).and_then(|list| {
        apply(scope, |doc| {
            cave_photo::turn_heading(doc, &list, delta).map_err(|e| e.to_string())
        })
    }))
}

/// Sets the correction of a photo's measured heading (degrees; NaN removes it), one undoable edit in `scope`.
#[wasm_bindgen]
pub fn photo_set_heading_turn(photo: &str, turn: f64, scope: &str) -> String {
    status(photo_of(photo).and_then(|p| {
        apply(scope, |doc| {
            cave_photo::set_heading_turn(doc, p, opt(turn)).map_err(|e| e.to_string())
        })
    }))
}

/// Sets the heading of a photo with no reading (degrees magnetic; NaN clears it), one undoable edit in `scope`.
#[wasm_bindgen]
pub fn photo_set_heading_given(photo: &str, magnetic: f64, scope: &str) -> String {
    status(photo_of(photo).and_then(|p| {
        apply(scope, |doc| {
            cave_photo::set_heading_given(doc, p, opt(magnetic)).map_err(|e| e.to_string())
        })
    }))
}

/// Tilts photos (JSON list of ids) by `delta` degrees ("Tilt all by"), one undoable edit in `scope`.
#[wasm_bindgen]
pub fn photo_turn_tilt(photos: &str, delta: f64, scope: &str) -> String {
    status(ids(photos).and_then(|list| {
        apply(scope, |doc| {
            cave_photo::turn_tilt(doc, &list, delta).map_err(|e| e.to_string())
        })
    }))
}

/// Sets the correction of a photo's measured tilt (degrees; NaN removes it), one undoable edit in `scope`.
#[wasm_bindgen]
pub fn photo_set_tilt_turn(photo: &str, turn: f64, scope: &str) -> String {
    status(photo_of(photo).and_then(|p| {
        apply(scope, |doc| {
            cave_photo::set_tilt_turn(doc, p, opt(turn)).map_err(|e| e.to_string())
        })
    }))
}

/// Sets the tilt of a photo with no reading (degrees; NaN clears it), one undoable edit in `scope`.
#[wasm_bindgen]
pub fn photo_set_tilt_given(photo: &str, tilt: f64, scope: &str) -> String {
    status(photo_of(photo).and_then(|p| {
        apply(scope, |doc| {
            cave_photo::set_tilt_given(doc, p, opt(tilt)).map_err(|e| e.to_string())
        })
    }))
}

/// Trims a clip to `[start, end]` seconds (NaN: that end of the clip), one undoable edit in `scope`; a poster outside
/// the new span is pulled in with it.
#[wasm_bindgen]
pub fn photo_set_trim(photo: &str, start: f64, end: f64, scope: &str) -> String {
    status(photo_of(photo).and_then(|p| {
        apply(scope, |doc| {
            cave_photo::set_trim(doc, p, opt(start), opt(end)).map_err(|e| e.to_string())
        })
    }))
}

/// Sets a clip's poster frame (seconds; NaN: the middle of its span), one undoable edit in `scope`.
#[wasm_bindgen]
pub fn photo_set_poster(photo: &str, at: f64, scope: &str) -> String {
    status(photo_of(photo).and_then(|p| {
        apply(scope, |doc| {
            cave_photo::set_poster(doc, p, opt(at)).map_err(|e| e.to_string())
        })
    }))
}

/// Makes clips (JSON list of ids) play without sound, or with it, one undoable edit in `scope`.
#[wasm_bindgen]
pub fn photo_set_mute(photos: &str, on: bool, scope: &str) -> String {
    status(ids(photos).and_then(|list| {
        apply(scope, |doc| {
            cave_photo::set_mute(doc, &list, on).map_err(|e| e.to_string())
        })
    }))
}

/// Which way the given aims look in the Map, Profile and Cross Section at `station` (JSON `[[heading|null, tilt|null], …]`,
/// true headings): JSON `[ViewDirection]` (see `cave_photo::view_direction_on_band`), with the passage bearing at the
/// station. `along`: JSON `[east, north]`, the way the Profile's band runs there (its `BandAxis::along`), or empty when
/// no band is drawn: then the Profile part is forward along the first leg.
#[wasm_bindgen]
pub fn photo_view_directions(station: &str, aims: &str, along: &str) -> String {
    let aims: Vec<(Option<f64>, Option<f64>)> = serde_json::from_str(aims).unwrap_or_default();
    let along: Option<[f64; 2]> = serde_json::from_str(along).ok();
    DOC.with(|d| {
        let slot = d.borrow();
        let passage = slot
            .as_ref()
            .zip(parse_id(station))
            .and_then(|(doc, s)| cave_photo::passage_bearing(doc, s));
        let out: Vec<_> = aims
            .into_iter()
            .map(|(h, t)| cave_photo::view_direction_on_band(h, t, passage, along))
            .collect();
        serde_json::to_string(&out).unwrap_or_else(|_| "[]".into())
    })
}

#[derive(Deserialize)]
struct MeasureWire {
    photo: String,
    at: f64,
    a: [f64; 2],
    #[serde(default)]
    b: Option<[f64; 2]>,
    #[serde(default)]
    label: String,
}

/// Saves a measurement on a clip (JSON `{photo, at, a: [x, y], b: [x, y] | null, label}`, clip pixels), one undoable
/// edit in `scope`. Gives back `{"id"}`, or `error: ...` (a time outside the clip's trim span is refused).
#[wasm_bindgen]
pub fn measure_add(json: &str, scope: &str) -> String {
    let w: MeasureWire = match serde_json::from_str(json) {
        Ok(w) => w,
        Err(e) => return format!("error: {e}"),
    };
    let Some(photo) = parse_id(&w.photo) else {
        return "error: no such photo".into();
    };
    let id = random_ids().next_id();
    let pt = |p: [f64; 2]| cave_geom::Point::new(p[0], p[1]);
    match apply(scope, |doc| {
        cave_photo::add_measure(doc, id, photo, w.at, pt(w.a), w.b.map(pt), &w.label)
            .map_err(|e| e.to_string())
    }) {
        Ok(()) => serde_json::json!({ "id": id.to_string() }).to_string(),
        Err(e) => format!("error: {e}"),
    }
}

/// A clip's saved measurements, JSON `[MeasureInfo]` by time, each with `in_span` (its time is inside the clip's trim
/// span; one outside is kept but not shown).
#[wasm_bindgen]
pub fn measure_list(photo: &str) -> String {
    DOC.with(|d| {
        let list = d
            .borrow()
            .as_ref()
            .zip(parse_id(photo))
            .map(|(doc, p)| cave_photo::measures_of(doc, p))
            .unwrap_or_default();
        serde_json::to_string(&list).unwrap_or_else(|_| "[]".into())
    })
}

/// Sets a measurement's words, one undoable edit in `scope`.
#[wasm_bindgen]
pub fn measure_set_label(id: &str, label: &str, scope: &str) -> String {
    status(
        parse_id(id)
            .ok_or_else(|| "no such measurement".to_string())
            .and_then(|m| {
                apply(scope, |doc| {
                    cave_photo::set_measure_label(doc, m, label).map_err(|e| e.to_string())
                })
            }),
    )
}

/// Takes measurements (JSON list of ids) out of the cave, one undoable edit in `scope`.
#[wasm_bindgen]
pub fn measure_remove(ids_json: &str, scope: &str) -> String {
    status(ids(ids_json).and_then(|list| {
        apply(scope, |doc| {
            cave_photo::remove_measures(doc, &list).map_err(|e| e.to_string())
        })
    }))
}

/// The stations next to the one labelled `label` along the survey, for the recorder's card outlines and hints: JSON
/// `{forward, rear}` labels (the first leg leaving it, the first leg arriving; '' when none).
#[wasm_bindgen]
pub fn station_neighbours(label: &str) -> String {
    DOC.with(|d| {
        let slot = d.borrow();
        let found = slot.as_ref().and_then(|doc| {
            let s = Resolver::new(doc).by_label(label)?;
            let (stations, legs) = cave_photo::place::survey_stations(doc);
            let name = |id: Id| {
                stations
                    .iter()
                    .find(|x| x.id == id)
                    .map(|x| x.label.clone())
                    .unwrap_or_default()
            };
            let forward = legs
                .iter()
                .find(|l| l.0 == s)
                .map(|l| name(l.1))
                .unwrap_or_default();
            let rear = legs
                .iter()
                .find(|l| l.1 == s)
                .map(|l| name(l.0))
                .unwrap_or_default();
            Some((forward, rear))
        });
        let (forward, rear) = found.unwrap_or_default();
        serde_json::json!({ "forward": forward, "rear": rear }).to_string()
    })
}

/// The passage's true bearing at a station (its first leg's azimuth plus the declination), or NaN for a pitch or none.
#[wasm_bindgen]
pub fn passage_bearing_at(station: &str) -> f64 {
    DOC.with(|d| {
        d.borrow()
            .as_ref()
            .zip(parse_id(station))
            .and_then(|(doc, s)| cave_photo::passage_bearing(doc, s))
            .unwrap_or(f64::NAN)
    })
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
        serde_json::from_str(&photo_list()).unwrap()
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
    fn a_photo_taken_at_the_standing_station_is_one_undo_step_in_that_panel() {
        open_pitfall();
        let [(id, label), _] = two_stations();
        let r: Value = serde_json::from_str(&photo_add(
            &json!({"ext": "JPG", "sha": sha(), "size": 1234, "station": "", "label": label,
                    "heading": 90.0, "tilt": -10.0, "taken_at": "2026-12-11T10:00:00Z"})
            .to_string(),
            "notebook",
        ))
        .unwrap();
        let pid = r["id"].as_str().unwrap().to_string();
        assert_eq!(r["path"], format!("images/{pid}.jpg"));
        let l = list();
        assert_eq!(l.len(), 1);
        assert_eq!(l[0]["station"], id);
        assert_eq!(l[0]["waiting"], false);
        assert_eq!(l[0]["tilt"], -10.0);
        assert!(crate::undo("notebook"));
        assert!(list().is_empty());
    }

    #[test]
    fn a_photo_added_after_its_picture_was_kept_takes_the_planned_id_and_path() {
        open_pitfall();
        let [(a, _), _] = two_stations();
        let plan: Value = serde_json::from_str(&photo_new("JPG")).unwrap();
        let pid = plan["id"].as_str().unwrap().to_string();
        let add = || {
            photo_add(
                &json!({"id": pid, "ext": "JPG", "sha": sha(), "size": 5, "station": a})
                    .to_string(),
                "photos",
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
            "the picture is where it was kept"
        );
        assert!(add().starts_with("error"), "the same id twice is refused");
        assert!(
            photo_add(
                &json!({"id": "nope", "ext": "jpg", "sha": sha(), "size": 5, "station": a})
                    .to_string(),
                "photos"
            )
            .starts_with("error")
        );
        let to = photo_retake_path(&pid, &"cd".repeat(32), "HEIC");
        let back: Value = serde_json::from_str(&photo_retake(
            &pid,
            &json!({"ext": "HEIC", "sha": "cd".repeat(32), "size": 9}).to_string(),
            "photos",
        ))
        .unwrap();
        assert_eq!(
            back["path"], to,
            "a retake lands where its picture was kept"
        );
        assert!(photo_retake_path("nope", &sha(), "jpg").starts_with("error"));
    }

    #[test]
    fn a_photo_taken_before_its_station_waits_for_the_label() {
        open_pitfall();
        let out = photo_add(
            &json!({"ext": "heic", "sha": sha(), "size": 10, "station": "", "label": "NEW 99"})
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
    fn caption_move_and_remove_are_undone_in_the_photos_panel() {
        open_pitfall();
        let [(a, _), (b, _)] = two_stations();
        let r: Value = serde_json::from_str(&photo_add(
            &json!({"ext": "png", "sha": sha(), "size": 5, "station": a}).to_string(),
            "photos",
        ))
        .unwrap();
        let pid = r["id"].as_str().unwrap().to_string();
        assert_eq!(photo_set_caption(&pid, "Squeeze", "photos"), "ok");
        assert_eq!(photo_move(&json!([pid]).to_string(), &b, "photos"), "ok");
        assert_eq!(
            (list()[0]["caption"].clone(), list()[0]["station"].clone()),
            (json!("Squeeze"), json!(b))
        );
        assert_eq!(photo_remove(&json!([pid]).to_string(), "photos"), "ok");
        assert!(list().is_empty());
        assert!(crate::undo("photos"));
        assert_eq!(
            list()[0]["caption"],
            "Squeeze",
            "the photo comes back whole"
        );
    }

    #[test]
    fn bad_input_is_refused_in_words() {
        open_pitfall();
        let [(a, _), _] = two_stations();
        assert!(
            photo_add(
                &json!({"ext": "gif", "sha": sha(), "size": 5, "station": a}).to_string(),
                "photos"
            )
            .starts_with("error")
        );
        assert!(
            photo_add(
                &json!({"ext": "jpg", "sha": sha(), "size": 5, "station": "nope"}).to_string(),
                "photos"
            )
            .starts_with("error")
        );
        assert!(photo_move(r#"["nope"]"#, &a, "photos").starts_with("error"));
        assert!(photo_set_caption("nope", "x", "photos").starts_with("error"));
        assert!(
            photo_add(
                &json!({"ext": "mp4", "sha": sha(), "size": 5, "station": a}).to_string(),
                "photos"
            )
            .starts_with("error"),
            "a clip needs its length"
        );
        assert!(
            !photo_add(
                &json!({"ext": "mp4", "sha": sha(), "size": 5, "station": a, "seconds": 24.0})
                    .to_string(),
                "photos"
            )
            .starts_with("error")
        );
        assert!(
            photo_retake(
                "nope",
                &json!({"ext": "jpg", "sha": sha(), "size": 5}).to_string(),
                "photos"
            )
            .starts_with("error")
        );
    }

    #[test]
    fn direction_marks_are_never_printed_or_exported() {
        open_pitfall();
        let [(a, _), _] = two_stations();
        let sheet = crate::sheets::sheet_new("check", "ANSI B -- 17 x 11", false, 0.0, 0.0, 0.0);
        assert!(!sheet.starts_with("error"), "{sheet}");
        let layers = |dxf: &str| dxf.matches("\nLAYER\n").count();
        let (sheet_before, layers_before) = (
            crate::sheets::sheet_render(&sheet, -1),
            layers(&crate::save_dxf(true)),
        );
        let r = photo_add(&json!({"ext": "jpg", "sha": sha(), "size": 5, "station": a, "heading": 231.0, "tilt": 12.0}).to_string(), "photos");
        assert!(!r.starts_with("error"), "{r}");
        let dirs: Vec<Value> =
            serde_json::from_str(&photo_view_directions(&a, "[[231.0, 12.0]]", "")).unwrap();
        assert_eq!(dirs[0]["map"], 231.0, "the screen gets a direction");
        assert_eq!(
            crate::sheets::sheet_render(&sheet, -1),
            sheet_before,
            "a sheet (print, PDF) draws no direction"
        );
        let dxf = crate::save_dxf(true);
        assert_eq!(layers(&dxf), layers_before, "the DXF gains no layer");
        assert!(
            !dxf.contains("photo-direction"),
            "no direction entities in the DXF"
        );
    }

    #[test]
    fn a_photo_keeps_its_trip_and_a_retake_keeps_the_photo() {
        open_pitfall();
        let [(a, _), _] = two_stations();
        let trip = DOC
            .with(|d| d.borrow().as_ref().unwrap().ids_of(cave_doc::Kind::Trip)[0])
            .to_string();
        let r: Value = serde_json::from_str(&photo_add(
            &json!({"ext": "jpg", "sha": sha(), "size": 5, "station": a, "trip": trip}).to_string(),
            "photos",
        ))
        .unwrap();
        let pid = r["id"].as_str().unwrap().to_string();
        assert_eq!(list()[0]["trip"], trip, "the session's trip");
        assert!(
            photo_add(
                &json!({"ext": "jpg", "sha": sha(), "size": 5, "station": a, "trip": "nope"})
                    .to_string(),
                "photos"
            )
            .starts_with("error")
        );
        let first = list()[0]["path"].clone();
        let back: Value = serde_json::from_str(&photo_retake(
            &pid,
            &json!({"ext": "heic", "sha": "cd".repeat(32), "size": 9, "tilt": 5.0}).to_string(),
            "notebook",
        ))
        .unwrap();
        assert_eq!(back["path"], format!("images/{pid}-cdcdcdcd.heic"));
        assert_eq!(
            (list().len(), list()[0]["path"].clone()),
            (1, back["path"].clone())
        );
        assert!(crate::undo("notebook"));
        assert_eq!(
            list()[0]["path"],
            first,
            "undoing the retake brings the old picture back"
        );
    }
    #[test]
    fn measurements_are_saved_relabelled_and_undone_in_photos() {
        open_pitfall();
        let [(a, _), _] = two_stations();
        let clip: Value = serde_json::from_str(&photo_add(
            &json!({"ext": "mov", "sha": sha(), "size": 5, "station": a, "seconds": 24.0})
                .to_string(),
            "photos",
        ))
        .unwrap();
        let pid = clip["id"].as_str().unwrap().to_string();
        let r: Value = serde_json::from_str(&measure_add(&json!({"photo": pid, "at": 11.0, "a": [105.0, 360.0], "b": [855.0, 360.0], "label": "chamber"}).to_string(), "photos")).unwrap();
        let mid = r["id"].as_str().unwrap().to_string();
        let list = || serde_json::from_str::<Vec<Value>>(&measure_list(&pid)).unwrap();
        assert_eq!(
            (list()[0]["label"].clone(), list()[0]["at"].clone()),
            (json!("chamber"), json!(11.0))
        );
        assert_eq!(measure_set_label(&mid, "hall", "photos"), "ok");
        assert_eq!(list()[0]["label"], "hall");
        assert_eq!(measure_remove(&json!([mid]).to_string(), "photos"), "ok");
        assert!(list().is_empty());
        assert!(crate::undo("photos"));
        assert_eq!(list()[0]["label"], "hall");
        // a retake drops the old picture's measurements in the same edit; one undo brings both back
        let first = serde_json::from_str::<Vec<Value>>(&photo_list()).unwrap()[0]["path"].clone();
        assert!(
            !photo_retake(
                &pid,
                &json!({"ext": "mov", "sha": "cd".repeat(32), "size": 9, "seconds": 20.0})
                    .to_string(),
                "photos"
            )
            .starts_with("error")
        );
        assert!(list().is_empty(), "the picks were on the old picture");
        assert!(crate::undo("photos"));
        assert_eq!(
            (
                list()[0]["label"].clone(),
                serde_json::from_str::<Vec<Value>>(&photo_list()).unwrap()[0]["path"].clone()
            ),
            (json!("hall"), first),
            "the old picture and its measurements come back together"
        );
        assert!(
            measure_add(
                &json!({"photo": pid, "at": 99.0, "a": [1.0, 1.0]}).to_string(),
                "photos"
            )
            .starts_with("error")
        );
    }

    #[test]
    fn a_stations_neighbours_name_the_forward_and_rear_cards() {
        open_pitfall();
        let [(_, label), _] = two_stations();
        let n: Value = serde_json::from_str(&station_neighbours(&label)).unwrap();
        assert!(n["forward"].is_string() && n["rear"].is_string(), "{n}");
        assert!(
            !n["forward"].as_str().unwrap().is_empty() || !n["rear"].as_str().unwrap().is_empty(),
            "a surveyed station has a neighbour: {n}"
        );
        assert_eq!(
            station_neighbours("no such station"),
            r#"{"forward":"","rear":""}"#
        );
    }

    #[test]
    fn the_passage_bearing_at_a_station() {
        open_pitfall();
        let [(a, _), _] = two_stations();
        let b = passage_bearing_at(&a);
        assert!(b.is_nan() || (0.0..360.0).contains(&b), "{b}");
        assert!(passage_bearing_at("nope").is_nan());
    }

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
        let one = || {
            list()
                .into_iter()
                .find(|p| p["id"] == pid.as_str())
                .unwrap()
        };
        let ids = json!([pid]).to_string();
        assert_eq!(photo_set_trim(&pid, 2.0, 10.0, "photos"), "ok");
        assert_eq!(
            (one()["span"].clone(), one()["poster_at"].clone()),
            (json!([2.0, 10.0]), json!(6.0))
        );
        assert_eq!(photo_set_poster(&pid, 8.0, "photos"), "ok");
        assert_eq!(photo_set_mute(&ids, true, "photos"), "ok");
        assert_eq!(photo_turn_heading(&ids, 10.0, "photos"), "ok");
        assert_eq!(
            (one()["heading"].clone(), one()["heading_turn"].clone()),
            (json!(200.0), json!(10.0)),
            "the reading is kept"
        );
        assert_eq!(photo_set_tilt_turn(&pid, -2.0, "photos"), "ok");
        assert_eq!(one()["shown_tilt"], json!(1.0));
        assert_eq!(photo_set_heading_turn(&pid, f64::NAN, "photos"), "ok");
        assert_eq!(one()["heading_turn"], json!(0.0));
        assert!(
            photo_set_heading_given(&pid, 90.0, "photos").starts_with("error"),
            "a reading takes a turn, not a given heading"
        );
        assert!(photo_set_trim(&pid, 5.0, 5.05, "photos").starts_with("error"));
        assert_eq!(
            photo_set_taken(&pid, "2026-12-13T14:05:00-05:00", "photos"),
            "ok"
        );
        assert!(photo_set_taken(&pid, "soon", "photos").starts_with("error"));
        let before = one()["trip"].clone();
        assert_eq!(photo_set_trip(&ids, "", "photos"), "ok");
        assert_eq!(one()["trip"], Value::Null);
        assert!(photo_set_trip(&ids, "not-an-id", "photos").starts_with("error"));
        assert!(crate::undo("photos"));
        assert_eq!(
            one()["trip"],
            before,
            "each change is one undo step in Photos"
        );
    }

    #[test]
    fn a_photo_with_no_reading_takes_a_given_heading_and_tilt() {
        open_pitfall();
        let [(a, _), _] = two_stations();
        let r: Value = serde_json::from_str(&photo_add(
            &json!({"ext": "jpg", "sha": sha(), "size": 5, "station": a}).to_string(),
            "photos",
        ))
        .unwrap();
        let pid = r["id"].as_str().unwrap().to_string();
        let one = || {
            list()
                .into_iter()
                .find(|p| p["id"] == pid.as_str())
                .unwrap()
        };
        assert!(
            photo_turn_heading(&json!([pid]).to_string(), 5.0, "photos") == "ok"
                && one()["shown_heading"].is_null(),
            "no bearing is invented"
        );
        assert_eq!(photo_set_heading_given(&pid, 123.0, "photos"), "ok");
        assert_eq!(one()["heading_given"], json!(123.0));
        assert_eq!(photo_set_tilt_given(&pid, -40.0, "photos"), "ok");
        assert_eq!(one()["shown_tilt"], json!(-40.0));
        assert!(
            photo_turn_tilt(&json!([pid]).to_string(), 5.0, "photos") == "ok"
                && one()["shown_tilt"] == json!(-35.0)
        );
        assert!(
            photo_set_tilt_turn(&pid, 3.0, "photos").starts_with("error"),
            "no reading to correct"
        );
    }
}
