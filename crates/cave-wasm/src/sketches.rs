//! Doors for Trim & Place: the sketches looped on scan pages (`cave_scans::Sketch`), how each one stands, and where it
//! goes in the working views. Thin wrappers; the rules are in `cave-scans`. Every edit is one undo step in
//! `scans`, with hiding and completing pages: the panel has one Undo.

use crate::{DOC, scoped_edit};
use cave_doc::{Document, Field, Kind};
use cave_id::{Id, IdSource};
use cave_scans::{
    Bend, FitMode, Frames, Look, Names, Outline, Pin, PinAt, ScanError, Side, Sketch, SketchKind,
    Spot, Standing, Wall,
};
use serde::{Deserialize, Serialize};
use std::cell::RefCell;
use std::collections::BTreeMap;
use std::rc::Rc;
use wasm_bindgen::prelude::*;

/// The undo history sketches share with the pages they are on.
const SCOPE: &str = "scans";

/// Which sketch on its page a placed one is told apart by in the views: past any number an older placement has.
const PIECE: usize = 1000;

fn id(text: &str) -> Option<Id> {
    text.trim().parse().ok()
}

fn read<T: Serialize>(empty: &str, f: impl FnOnce(&Document) -> T) -> String {
    DOC.with(|d| match d.borrow().as_ref() {
        Some(doc) => serde_json::to_string(&f(doc)).unwrap_or_else(|_| empty.to_string()),
        None => empty.to_string(),
    })
}

/// What the survey was read from: which cave, how far along, adjusted or not.
type Key = (u32, u64, bool);

/// The survey as measured and as adjusted, each with what it was read from.
type Read = [Option<(Key, Rc<Frames>)>; 2];

thread_local! {
    /// The survey as last read, as measured and adjusted, so a drag that asks on every move works it out once.
    static FRAMES: RefCell<Read> = const { RefCell::new([None, None]) };
}

/// Where the survey has everything now, kept until the cave changes or is replaced.
fn frames(doc: &Document, adjusted: bool) -> Rc<Frames> {
    let key = (crate::doc_serial(), doc.revision(), adjusted);
    FRAMES.with(|c| {
        let slot = usize::from(adjusted);
        if let Some((k, f)) = &c.borrow()[slot]
            && *k == key
        {
            return f.clone();
        }
        let f = Rc::new(survey(doc, adjusted));
        c.borrow_mut()[slot] = Some((key, f.clone()));
        f
    })
}

/// Reads the survey: the plan, every run's profile, and the walls measured at each station.
fn survey(doc: &Document, adjusted: bool) -> Frames {
    let scene = cave_scene::build(doc, adjusted);
    let mut out = Frames {
        plan: scene
            .stations
            .iter()
            .filter_map(|s| Some((s.id.parse().ok()?, (s.at[0], s.at[1]))))
            .collect(),
        ..Frames::default()
    };
    for l in &scene.lrud {
        let (Some(st), Some(i)) = (
            id(&l.station),
            ["left", "right", "up", "down"]
                .iter()
                .position(|s| *s == l.side),
        ) else {
            continue;
        };
        let far = (0..3)
            .map(|k| (l.to[k] - l.from[k]).powi(2))
            .sum::<f64>()
            .sqrt();
        out.walls.entry(st).or_default()[i] = Some(far);
    }
    for run in cave_scene::runs(doc, adjusted) {
        if let Some(axes) = cave_scene::profile_axes(doc, &run.key, adjusted) {
            let at = axes
                .iter()
                .filter_map(|a| Some((a.id.parse().ok()?, (a.s, a.z))))
                .collect();
            out.runs.insert(run.key, at);
        }
    }
    out
}

#[derive(Serialize)]
struct PinOut {
    x: f64,
    y: f64,
    /// The station's name as it is to be read.
    label: String,
    /// The station's id, once it is in the cave.
    station: String,
    /// It is in the survey: drawn as placed, not as waiting.
    known: bool,
}

#[derive(Serialize)]
struct Out<'a> {
    #[serde(flatten)]
    sketch: &'a Sketch,
    #[serde(flatten)]
    standing: Standing,
    names: Vec<PinOut>,
    /// The view it is in, or is to be in once placed; empty while that is not known.
    view: String,
    /// The name of who made it, or empty.
    by_name: String,
    /// How far (metres) the survey has bent under it since its stations were put on it or it was last kept; null while
    /// that is not known.
    moved: Option<f64>,
}

/// Where stations are in a view. A cross section has none here: one station cannot tell that anything moved.
fn seen_in<'a>(f: &'a Frames, view: &str) -> Option<&'a cave_scans::Positions> {
    match view.strip_prefix("profile:") {
        Some(run) => f.runs.get(run),
        None => (view == "map").then_some(&f.plan),
    }
}

/// The view a sketch is in, or would be in as `kind`, from the stations on it.
fn view_as(doc: &Document, s: &Sketch, kind: SketchKind, f: &Frames) -> String {
    let names = Names::of(doc);
    let known: Vec<Id> = s
        .pins
        .iter()
        .filter_map(|p| names.station(doc, &p.at))
        .collect();
    let one = Sketch {
        kind: Some(kind),
        ..s.clone()
    };
    view_of(&one, None, &known, f)
}

fn pin_out(doc: &Document, names: &Names, frames: &Frames, p: &Pin) -> PinOut {
    let st = names.station(doc, &p.at);
    let label = match (&p.at, st) {
        (_, Some(s)) => doc
            .entity(s)
            .map(|e| e.text(Field::StationLabel))
            .unwrap_or_default(),
        (PinAt::Name(n), None) => n.clone(),
        _ => String::new(),
    };
    PinOut {
        x: p.x,
        y: p.y,
        label,
        station: st.map(|s| s.to_string()).unwrap_or_default(),
        known: st.is_some_and(|s| frames.plan.contains_key(&s)),
    }
}

/// The view a sketch belongs in, placed or not: a profile goes to the run that has the most of its stations.
fn view_of(s: &Sketch, spot: Option<&Spot>, known: &[Id], frames: &Frames) -> String {
    match (spot, s.kind) {
        (Some(spot), _) => spot.view.clone(),
        (_, Some(SketchKind::Plan)) => "map".into(),
        (_, Some(SketchKind::Section)) => known
            .first()
            .map(|s| format!("section:{s}"))
            .unwrap_or_default(),
        (_, Some(SketchKind::Profile)) => {
            let has =
                |at: &cave_scans::Positions| known.iter().filter(|s| at.contains_key(s)).count();
            let mut best = (0, "");
            for (run, at) in &frames.runs {
                if has(at) > best.0 {
                    best = (has(at), run);
                }
            }
            if best.0 > 0 {
                format!("profile:{}", best.1)
            } else {
                String::new()
            }
        }
        _ => String::new(),
    }
}

/// Every sketch in the cave with how it stands: JSON `[{id, page, outline, kind, pins, wall, fit, turn, done, by, look,
/// older, state, ready, spot, twin, names, view, by_name, moved}]`.
#[wasm_bindgen]
pub fn sketch_list(adjusted: bool) -> String {
    read("[]", |doc| {
        let all = cave_scans::sketches(doc);
        if all.is_empty() {
            return serde_json::Value::Array(Vec::new());
        }
        let f = frames(doc, adjusted);
        let measured = frames(doc, false);
        let names = Names::of(doc);
        let people = crate::filelog::people();
        let out: Vec<Out> = all
            .iter()
            .zip(cave_scans::stand(doc, &all, &f))
            .map(|(sketch, standing)| {
                let known: Vec<Id> = sketch
                    .pins
                    .iter()
                    .filter_map(|p| names.station(doc, &p.at))
                    .collect();
                let view = view_of(sketch, standing.spot.as_ref(), &known, &f);
                Out {
                    moved: seen_in(&measured, &view)
                        .and_then(|at| cave_scans::moved(doc, sketch, &names, at)),
                    view,
                    by_name: people.get(&sketch.by).cloned().unwrap_or_default(),
                    names: sketch
                        .pins
                        .iter()
                        .map(|p| pin_out(doc, &names, &f, p))
                        .collect(),
                    sketch,
                    standing,
                }
            })
            .collect();
        serde_json::to_value(out).unwrap_or_default()
    })
}

/// A change being made by hand, not written yet.
#[derive(Deserialize, Default)]
struct Trial {
    /// The pin being moved, by its place in the sketch's list.
    pin: Option<(usize, f64, f64)>,
    wall: Option<(f64, f64)>,
    turn: Option<f64>,
}

#[derive(Serialize)]
struct Seen {
    standing: Standing,
    /// Stations that should be on the sketch and are not named yet: `[id, label, px, py]`.
    predicted: Vec<(String, String, f64, f64)>,
}

fn label(doc: &Document, s: Id) -> String {
    doc.entity(s)
        .map(|e| e.text(Field::StationLabel))
        .unwrap_or_default()
}

/// One sketch as it stands with a change tried on it: JSON `{pin: [index, x, y], wall: [x, y], turn}`, each optional
/// (`{}` for as it is). Returns `{standing, predicted}` or `null`. Nothing is written, so a drag can ask on every move.
#[wasm_bindgen]
pub fn sketch_try(sketch: &str, trial: &str, adjusted: bool) -> String {
    let trial: Trial = serde_json::from_str(trial).unwrap_or_default();
    read("null", |doc| {
        let mut one = cave_scans::sketch(doc, id(sketch)?)?;
        if let Some((i, x, y)) = trial.pin
            && let Some(p) = one.pins.get_mut(i)
        {
            (p.x, p.y) = (x, y);
        }
        if let (Some((x, y)), Some(w)) = (trial.wall, one.wall.as_mut()) {
            (w.x, w.y) = (x, y);
        }
        one.turn = trial.turn.unwrap_or(one.turn);
        let mut page = cave_scans::sketches_on(doc, &one.page);
        let at = page.iter().position(|s| s.id == one.id)?;
        page[at] = one;
        let f = frames(doc, adjusted);
        let standing = cave_scans::stand(doc, &page, &f).swap_remove(at);
        let one = &page[at];
        let run = standing.spot.as_ref().map(|s| s.view.as_str());
        let place = match one.kind {
            Some(SketchKind::Profile) => run
                .and_then(|v| v.strip_prefix("profile:"))
                .and_then(|r| f.runs.get(r)),
            Some(SketchKind::Plan) => Some(&f.plan),
            _ => None,
        };
        let predicted = place
            .map(|at| cave_scans::predicted(doc, one, &standing, at))
            .unwrap_or_default()
            .into_iter()
            .map(|(s, x, y)| (s.to_string(), label(doc, s), x, y))
            .collect();
        Some(Seen {
            standing,
            predicted,
        })
    })
}

/// A station of a view: what the panel's own small drawing of the survey shows.
#[derive(Serialize)]
struct At {
    id: String,
    label: String,
    x: f64,
    y: f64,
}

#[derive(Serialize, Default)]
struct View {
    stations: Vec<At>,
    /// Shots between them, as places in `stations`.
    legs: Vec<(usize, usize)>,
    /// Left, right, up and down at a section's station (metres).
    walls: Option<[Option<f64>; 4]>,
}

/// The survey of one view (`map`, `profile:<run>`, `section:<station>`) for the panel's small drawing of it: JSON
/// `{stations: [{id, label, x, y}], legs: [[from, to]], walls}`.
#[wasm_bindgen]
pub fn sketch_view(view: &str, adjusted: bool) -> String {
    read(r#"{"stations":[],"legs":[],"walls":null}"#, |doc| {
        let f = frames(doc, adjusted);
        if let Some(s) = view.strip_prefix("section:").and_then(id) {
            let known = f.plan.contains_key(&s);
            return View {
                stations: known
                    .then(|| At {
                        id: s.to_string(),
                        label: label(doc, s),
                        x: 0.0,
                        y: 0.0,
                    })
                    .into_iter()
                    .collect(),
                legs: Vec::new(),
                walls: f.walls.get(&s).copied(),
            };
        }
        let place = match view.strip_prefix("profile:") {
            Some(run) => f.runs.get(run),
            None => (view == "map").then_some(&f.plan),
        };
        let Some(place) = place else {
            return View::default();
        };
        let order: BTreeMap<Id, (f64, f64)> = place.iter().map(|(k, v)| (*k, *v)).collect();
        let index: BTreeMap<Id, usize> = order.keys().enumerate().map(|(i, k)| (*k, i)).collect();
        let legs = doc
            .ids_of(Kind::Shot)
            .into_iter()
            .filter_map(|s| {
                let e = doc.entity(s)?;
                Some((
                    *index.get(&e.reference(Field::ShotFrom)?)?,
                    *index.get(&e.reference(Field::ShotTo)?)?,
                ))
            })
            .collect();
        View {
            legs,
            walls: None,
            stations: order
                .into_iter()
                .map(|(s, (x, y))| At {
                    id: s.to_string(),
                    label: label(doc, s),
                    x,
                    y,
                })
                .collect(),
        }
    })
}

fn kind_of(word: &str) -> Option<SketchKind> {
    match word {
        "plan" => Some(SketchKind::Plan),
        "profile" => Some(SketchKind::Profile),
        "section" => Some(SketchKind::Section),
        _ => None,
    }
}

/// An edit refused in words a person can act on.
fn words(e: ScanError) -> String {
    match e {
        ScanError::NoSuchSketch => "That sketch is no longer here.",
        ScanError::NoSuchStation => "That is not a station name.",
        ScanError::BadOutline => "Draw a loop round the sketch.",
        ScanError::BadPath => "That page cannot be used.",
        _ => "That cannot be done here.",
    }
    .into()
}

fn edit(build: impl FnOnce(&Document) -> Result<Vec<cave_doc::Action>, ScanError>) -> String {
    let mut why = None;
    let out = scoped_edit(SCOPE, |doc| {
        build(doc).inspect_err(|e| why = Some(e.clone()))
    });
    why.map_or(out, |e| format!("error: {}", words(e)))
}

/// Loops a new sketch on a page (JSON `[[px, py], ...]`, thinned to within `tolerance` pixels). `kind` is `plan`,
/// `profile`, `section` or empty; `by` the person's id. `ok:<its id>` or `error: ...`.
#[wasm_bindgen]
pub fn sketch_add(page: &str, outline: &str, tolerance: f64, kind: &str, by: &str) -> String {
    let Ok(o) = serde_json::from_str::<Outline>(outline) else {
        return format!("error: {}", words(ScanError::BadOutline));
    };
    let o = cave_scans::simplify(&o, tolerance);
    let new = crate::random_ids().next_id();
    let out = edit(|doc| cave_scans::add_sketch(doc, new, page, o, kind_of(kind), by));
    if out == "ok" {
        format!("ok:{new}")
    } else {
        out
    }
}

fn on(
    sketch: &str,
    f: impl FnOnce(&Document, Id) -> Result<Vec<cave_doc::Action>, ScanError>,
) -> String {
    match id(sketch) {
        Some(s) => edit(|doc| f(doc, s)),
        None => format!("error: {}", words(ScanError::NoSuchSketch)),
    }
}

/// Takes a sketch away, with everything on it.
#[wasm_bindgen]
pub fn sketch_remove(sketch: &str) -> String {
    on(sketch, cave_scans::remove_sketch)
}

/// Says what a sketch is: `plan`, `profile` or `section`.
#[wasm_bindgen]
pub fn sketch_set_kind(sketch: &str, kind: &str) -> String {
    let Some(kind) = kind_of(kind) else {
        return format!("error: {}", words(ScanError::BadView));
    };
    on(sketch, |doc, s| {
        let k = cave_scans::sketch(doc, s).ok_or(ScanError::NoSuchSketch)?;
        let f = frames(doc, false);
        let seen = seen_in(&f, &view_as(doc, &k, kind, &f))
            .cloned()
            .unwrap_or_default();
        cave_scans::set_kind(doc, s, kind, &seen)
    })
}

/// Names a spot on a sketch, or moves the one that station has. `name` is what was typed; it may be a station nobody has
/// surveyed yet.
#[wasm_bindgen]
pub fn sketch_set_pin(sketch: &str, name: &str, x: f64, y: f64) -> String {
    on(sketch, |doc, s| {
        let at = PinAt::Name(name.trim().to_string());
        // where its station is now is kept, so that the survey moving under it can be told
        let k = cave_scans::sketch(doc, s).ok_or(ScanError::NoSuchSketch)?;
        let f = frames(doc, false);
        let seen = Names::of(doc)
            .station(doc, &at)
            .and_then(|st| seen_in(&f, &home_view(doc, &k, &f))?.get(&st).copied());
        cave_scans::set_pin(doc, s, Pin { x, y, at, seen })
    })
}

/// The view a sketch's stations are measured in: its own, or for one placed before sketches, the one it was placed in.
fn home_view(doc: &Document, k: &Sketch, f: &Frames) -> String {
    match (&k.older, k.kind) {
        (Some(o), _) => o.view.clone(),
        (None, Some(kind)) => view_as(doc, k, kind, f),
        (None, None) => String::new(),
    }
}

/// Keeps a sketch as right against the survey as it is now ("Still fits"). It stays complete.
#[wasm_bindgen]
pub fn sketch_keep(sketch: &str) -> String {
    on(sketch, |doc, s| {
        let k = cave_scans::sketch(doc, s).ok_or(ScanError::NoSuchSketch)?;
        let f = frames(doc, false);
        match seen_in(&f, &home_view(doc, &k, &f)) {
            Some(at) => cave_scans::keep_sketch(doc, s, at),
            None => Ok(Vec::new()),
        }
    })
}

/// Takes a station (by its name) off a sketch.
#[wasm_bindgen]
pub fn sketch_remove_pin(sketch: &str, name: &str) -> String {
    on(sketch, |doc, s| {
        cave_scans::remove_pin(doc, s, &PinAt::Name(name.to_string()))
    })
}

/// Marks a wall on a section: `left`, `right`, `up` or `down`; anything else takes it off.
#[wasm_bindgen]
pub fn sketch_set_wall(sketch: &str, side: &str, x: f64, y: f64) -> String {
    let side = match side {
        "left" => Some(Side::Left),
        "right" => Some(Side::Right),
        "up" => Some(Side::Up),
        "down" => Some(Side::Down),
        _ => None,
    };
    let wall = side.map(|side| Wall { x, y, side });
    on(sketch, |doc, s| cave_scans::set_wall(doc, s, wall))
}

/// Chooses how a sketch is fitted: `rubber`, `warp` (stretch) or `rigid`.
#[wasm_bindgen]
pub fn sketch_set_fit(sketch: &str, fit: &str) -> String {
    let fit = match fit {
        "rigid" => FitMode::Rigid,
        "warp" => FitMode::Warp,
        _ => FitMode::Rubber,
    };
    on(sketch, |doc, s| cave_scans::set_fit(doc, s, fit))
}

/// Turns a sketch placed on one station, radians on top of what its page gives.
#[wasm_bindgen]
pub fn sketch_set_turn(sketch: &str, turn: f64) -> String {
    on(sketch, |doc, s| cave_scans::set_turn(doc, s, turn))
}

/// Says a sketch is complete, or not.
#[wasm_bindgen]
pub fn sketch_set_done(sketch: &str, done: bool) -> String {
    on(sketch, |doc, s| cave_scans::set_done(doc, s, done))
}

/// Changes how a sketch is drawn: Clean paper, its strength, and the scan's opacity.
#[wasm_bindgen]
pub fn sketch_set_look(sketch: &str, clean: bool, strength: f64, opacity: f64) -> String {
    let look = Look {
        clean,
        strength,
        opacity,
    };
    on(sketch, |doc, s| cave_scans::set_sketch_look(doc, s, look))
}

/// A sketch as the working views draw a placed scan (the shape of `scan_placements`), with its id as `sketch`.
#[derive(Serialize)]
pub(crate) struct Drawn {
    trip: String,
    path: String,
    piece: usize,
    matrix: [f64; 6],
    used: usize,
    rms: f64,
    mode: FitMode,
    warp: Option<Bend>,
    trim: Option<Outline>,
    stations: Vec<Id>,
    look: Look,
    sketch: Id,
}

/// The sketches to draw in the views `want` picks, by view. Scans placed before are left to `scan_placements`.
pub(crate) fn drawn(
    doc: &Document,
    adjusted: bool,
    want: impl Fn(&str) -> bool,
) -> BTreeMap<String, Vec<Drawn>> {
    let mut out: BTreeMap<String, Vec<Drawn>> = BTreeMap::new();
    let all = cave_scans::sketches(doc);
    if all.iter().all(|s| s.older.is_some()) {
        return out; // nothing new to draw, and nothing to work out
    }
    let f = frames(doc, adjusted);
    let trips: BTreeMap<String, Vec<Id>> = cave_scans::all_page_trips(doc)
        .into_iter()
        .map(|p| (p.path, p.trips))
        .collect();
    let standing = cave_scans::stand(doc, &all, &f);
    for (i, (s, st)) in all.iter().zip(standing).enumerate() {
        let Some(spot) = st.spot.filter(|p| s.older.is_none() && want(&p.view)) else {
            continue;
        };
        let trip = trips.get(&s.page).and_then(|t| t.first());
        out.entry(spot.view).or_default().push(Drawn {
            trip: trip.map(|t| t.to_string()).unwrap_or_default(),
            path: s.page.clone(),
            piece: PIECE + i,
            matrix: spot.matrix,
            used: spot.stations.len(),
            rms: spot.rms,
            mode: s.fit,
            warp: spot.bend,
            trim: (!s.outline.is_empty()).then(|| s.outline.clone()),
            stations: spot.stations,
            look: s.look,
            sketch: s.id,
        });
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{open_demo, redo, scan_placements, sync_apply, sync_outbox, undo};

    const CAVE: &str = r#"{"unit":"m","name":"t","shots":[
        {"from":"A1","to":"A2","distance":10,"azimuth":90,"inclination":0},
        {"from":"A2","to":"A3","distance":8,"azimuth":80,"inclination":-5},
        {"from":"A3","to":"A4","distance":9,"azimuth":100,"inclination":0}]}"#;

    fn json(t: &str) -> serde_json::Value {
        serde_json::from_str(t).unwrap()
    }

    /// Types a level five metre shot east.
    fn type_shot(trip: &str, from: &str, to: &str) {
        assert_eq!(crate::notebook_add_shot(trip, from, to, false), "ok");
        let shot = DOC.with(|d| {
            let d = d.borrow();
            let doc = d.as_ref().unwrap();
            let st = Names::of(doc).get(to);
            let to = |s: &Id| doc.entity(*s).unwrap().reference(Field::ShotTo) == st;
            doc.ids_of(Kind::Shot)
                .into_iter()
                .find(to)
                .unwrap()
                .to_string()
        });
        for (which, v) in [("distance", "5"), ("az_fs", "90"), ("inc_fs", "0")] {
            assert_eq!(crate::notebook_set_reading(&shot, which, v), "ok");
        }
    }

    fn page_loop(y: f64) -> String {
        format!("[[0,{y}],[900,{y}],[900,{}],[0,{}]]", y + 300.0, y + 300.0)
    }

    fn add(y: f64) -> String {
        let r = sketch_add("p.png", &page_loop(y), 1.0, "plan", "me");
        r.strip_prefix("ok:").unwrap().to_string()
    }

    #[test]
    fn a_sketch_goes_from_a_loop_to_the_map_and_undoes() {
        open_demo(CAVE);
        assert_eq!(sketch_list(true), "[]");
        let s = add(0.0);
        for (n, x) in [("A1", 100.0), ("a2", 300.0)] {
            assert_eq!(sketch_set_pin(&s, n, x, 100.0), "ok");
        }
        assert_eq!(sketch_set_done(&s, true), "ok");
        let l = json(&sketch_list(true));
        assert_eq!(
            (
                &l[0]["state"]["state"],
                &l[0]["done"],
                &l[0]["names"][1]["label"]
            ),
            (&"placed".into(), &true.into(), &"A2".into())
        );
        let p = json(&scan_placements("map", true));
        assert_eq!(
            (p[0]["sketch"].as_str(), p[0]["path"].as_str()),
            (Some(&*s), Some("p.png"))
        );
        assert!((p[0]["matrix"][0].as_f64().unwrap() - 0.05).abs() < 1e-9);
        let t = json(&sketch_try(&s, "{}", true));
        let v = json(&sketch_view("map", true));
        assert_eq!(v["stations"].as_array().unwrap().len(), 4);
        assert_eq!(v["legs"].as_array().unwrap().len(), 3);
        assert_eq!(t["predicted"].as_array().unwrap().len(), 2);
        // a drag asks without writing
        let d = json(&sketch_try(&s, r#"{"pin":[1,500,100]}"#, true));
        assert!((d["standing"]["spot"]["matrix"][0].as_f64().unwrap() - 0.025).abs() < 1e-9);
        assert_eq!(json(&sketch_list(true)), l);
        assert!(undo("scans"));
        assert_eq!(json(&sketch_list(true))[0]["done"], false);
        assert!(redo("scans"));
        assert_eq!(
            sketch_set_pin(&s, " ", 1.0, 1.0),
            "error: That is not a station name."
        );
        assert_eq!(sketch_remove(&s), "ok");
        assert_eq!(scan_placements("map", true), "[]");
    }

    #[test]
    fn a_changed_shot_is_told_and_still_fits_ends_it() {
        for kind in ["plan", "profile"] {
            open_demo(CAVE);
            let s = add(0.0);
            // named as a plan, then said to be what it is: measured from where it goes
            for (n, x) in [("A1", 100.0), ("A2", 300.0), ("A3", 460.0), ("A4", 640.0)] {
                assert_eq!(sketch_set_pin(&s, n, x, 100.0), "ok");
            }
            sketch_set_kind(&s, kind);
            sketch_set_done(&s, true);
            let one = || json(&sketch_list(true))[0].clone();
            assert!(one()["moved"].as_f64().unwrap() < 1e-6, "{kind}");
            let shot = DOC.with(|d| {
                let d = d.borrow();
                let d = d.as_ref().unwrap();
                let to = Names::of(d).get("A3").unwrap();
                d.ids_of(Kind::Shot)
                    .into_iter()
                    .find(|i| d.entity(*i).unwrap().reference(Field::ShotTo) == Some(to))
                    .unwrap()
            });
            let r = crate::notebook_set_reading(&shot.to_string(), "distance", "14");
            assert!(!r.starts_with("error"), "{r}");
            let bent = one()["moved"].as_f64().unwrap();
            assert!(bent > 0.3, "{kind}: {bent}");
            assert_eq!(sketch_keep(&s), "ok");
            assert!(one()["moved"].as_f64().unwrap() < 1e-6);
            assert_eq!(one()["done"], true, "it stays complete");
            assert!(undo("scans"));
            assert!((one()["moved"].as_f64().unwrap() - bent).abs() < 1e-9);
        }
        assert_eq!(
            sketch_keep("nonsense"),
            format!("error: {}", words(ScanError::NoSuchSketch))
        );
    }

    #[test]
    fn a_profile_and_a_section_are_drawn_in_their_own_views() {
        open_demo(CAVE);
        let s = add(0.0);
        sketch_set_kind(&s, "profile");
        for (n, x) in [("A1", 100.0), ("A2", 300.0), ("A3", 460.0)] {
            sketch_set_pin(&s, n, x, 100.0);
        }
        let all = json(&crate::scan_profile_placements(true));
        assert_eq!(all[0]["scans"][0]["sketch"].as_str(), Some(&*s));
        assert_eq!(all[0]["scans"][0]["warp"]["kind"], "mls");
        let v = json(&sketch_list(true))[0]["view"]
            .as_str()
            .unwrap()
            .to_string();
        assert!(v.starts_with("profile:"), "{v}");
        assert_eq!(
            json(&sketch_view(&v, true))["stations"]
                .as_array()
                .unwrap()
                .len(),
            4
        );
        assert_eq!(scan_placements("map", true), "[]");
    }

    /// A move is one step even when the survey was read before it: nothing old is shown after an edit.
    #[test]
    fn the_kept_survey_follows_the_cave() {
        open_demo(CAVE);
        let n = |v: &str| {
            json(&sketch_view(v, true))["stations"]
                .as_array()
                .unwrap()
                .len()
        };
        assert_eq!(n("map"), 4);
        let trip = json(&crate::notebook_trips())[0]["id"]
            .as_str()
            .unwrap()
            .to_string();
        type_shot(&trip, "A4", "A5");
        assert_eq!(n("map"), 5);
        open_demo(
            r#"{"unit":"m","name":"u","shots":[{"from":"X1","to":"X2","distance":10,"azimuth":90,"inclination":0}]}"#,
        );
        assert_eq!(n("map"), 2);
    }

    /// The web app has the same bend written in TypeScript (`apps/web/src/lib/scan-warp.ts`): `tests/place.check.ts`
    /// holds it to these numbers.
    #[test]
    fn the_bend_is_the_one_the_web_app_draws() {
        let m = cave_scans::Mls {
            src: vec![
                (100.0, 100.0),
                (300.0, 120.0),
                (520.0, 90.0),
                (700.0, 260.0),
            ],
            dst: vec![(0.0, 0.0), (9.0, -1.5), (20.0, 1.0), (27.0, -9.0)],
        };
        let want = BEND;
        for (at, want) in [(50.0, 40.0), (300.0, 120.0), (410.0, 200.0), (900.0, 700.0)]
            .iter()
            .zip(want)
        {
            let got: (f64, f64) = m.at(at.0, at.1);
            assert!(
                (got.0 - want.0).abs() < 1e-6 && (got.1 - want.1).abs() < 1e-6,
                "{at:?} {got:?}"
            );
        }
    }
    const BEND: [(f64, f64); 4] = [
        (-2.220226506613535, 2.8452757103586426),
        (9.0, -1.5),
        (14.476994087860463, -5.00256700585718),
        (34.899500930034876, -29.990535829006497),
    ];

    /// Two people with a copy each: the cave lives on a thread of its own, as it does in a browser.
    #[test]
    fn two_people_through_the_sync_doors() {
        let away = |f: Box<dyn FnOnce() -> String + Send>| std::thread::spawn(f).join().unwrap();
        open_demo(CAVE);
        let s = add(0.0);
        let start = crate::sync_snapshot();
        sync_outbox();
        // the other works ahead, away from this one: a station here, and one not typed yet
        let (from, k) = (start.clone(), s.clone());
        let theirs = away(Box::new(move || {
            crate::sync_load(&from);
            sync_outbox();
            assert_eq!(sketch_set_pin(&k, "A3", 480.0, 100.0), "ok");
            assert_eq!(sketch_set_pin(&k, "B1", 700.0, 120.0), "ok");
            sync_outbox()
        }));
        sketch_set_pin(&s, "A1", 100.0, 100.0);
        sketch_set_pin(&s, "A2", 300.0, 100.0);
        let mine = sync_outbox();
        assert!(sync_apply(&theirs) > 0);
        let here = json(&sketch_list(true));
        assert_eq!(here[0]["pins"].as_array().unwrap().len(), 4);
        let (from, sent) = (start, theirs.clone());
        let there = away(Box::new(move || {
            crate::sync_load(&from);
            sync_apply(&mine);
            sync_apply(&sent);
            sketch_list(true)
        }));
        assert_eq!(json(&there), here, "both see the same");
        // the station is typed: the scan lands on it with nothing done to the scan
        let waits = |l: &serde_json::Value| {
            let n = l[0]["names"].as_array().unwrap();
            n.iter().filter(|p| p["known"] == false).count()
        };
        assert_eq!(waits(&here), 1);
        let trip = json(&crate::notebook_trips())[0]["id"]
            .as_str()
            .unwrap()
            .to_string();
        type_shot(&trip, "A4", "B1");
        assert_eq!(waits(&json(&sketch_list(true))), 0);
    }
}
