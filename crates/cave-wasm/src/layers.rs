//! Doors for layers (`cave-layers`, spec `docs/superpowers/specs/2026-12-23-layers-design.md`): the layer list, a
//! layer's switches, name, note and look, New layer from picked, moving things, groups, saved states, isolate and
//! trips' switches. Thin wrappers; the rules are in `cave-layers`. Each door answers `ok`, JSON, a new id, or
//! `error: <words>`. Every edit is one undo step in the `layers` history, except moving things onto a layer
//! ([`layer_move`]), which goes to the history of the panel they were picked in.

use crate::style::look_parts;
use crate::{DOC, record_edit};
use cave_doc::{Action, Document, Field, Kind};
use cave_id::{Id, IdSource};
use cave_layers::LayerError;
use serde_json::{Value, json};
use wasm_bindgen::prelude::*;

/// The undo history layer edits go to.
pub(crate) const SCOPE: &str = "layers";

/// The panel histories a move may be recorded in (the web app's `Scope` in `engine.ts`, less the bring-in's `cave`).
const PANELS: &[&str] = &[
    "map", "profile", "section", "stations", "notebook", "scans", "settings", "sheets", "photos",
    "notes", "cavers", "place", SCOPE,
];

fn id(text: &str) -> Option<Id> {
    text.trim().parse().ok()
}

/// A JSON array of ids; `None` for anything else (not JSON, not an array, an entry that is not an id).
fn ids(json: &str) -> Option<Vec<Id>> {
    let v: Vec<String> = serde_json::from_str(json).ok()?;
    v.iter().map(|s| id(s)).collect()
}

/// `1`/`true`/`on` or `0`/`false`/`off`.
fn switch(text: &str) -> Option<bool> {
    match text.trim().to_lowercase().as_str() {
        "1" | "true" | "on" => Some(true),
        "0" | "false" | "off" => Some(false),
        _ => None,
    }
}

fn new_id() -> Id {
    crate::random_ids().next_id()
}

/// The kinds of drawing the survey makes that the cave's scene has (`lrud`, `label`, `passage-wall`, ...): their
/// layers are listed, saved in states and isolated though no thing of their own is on them.
/// Read without building the scene ([`cave_scene::types_of`]) and kept until the cave changes or is replaced.
fn derived(doc: &Document) -> Vec<String> {
    let key = (crate::doc_serial(), doc.revision());
    DERIVED.with(|c| {
        let mut c = c.borrow_mut();
        match c.as_ref() {
            Some((k, types)) if *k == key => types.clone(),
            _ => {
                let types = cave_scene::types_of(doc);
                *c = Some((key, types.clone()));
                types
            }
        }
    })
}

/// [`derived`]'s last answer, keyed on the open cave ([`crate::doc_serial`]) and its revision.
type DerivedCache = Option<((u32, u64), Vec<String>)>;

thread_local! {
    static DERIVED: std::cell::RefCell<DerivedCache> = const { std::cell::RefCell::new(None) };
}

/// Runs a layer edit as one undo step in `scope`: `ok` (also when nothing changed) or `error: ...`.
fn layers_edit(
    scope: &str,
    build: impl FnOnce(&Document) -> Result<Vec<Action>, LayerError>,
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
            Err(e) => {
                tracing::warn!(source = "edit", "layer edit refused: {e:?}");
                "error: That change could not be made.".to_string()
            }
        }
    })
}

/// [`layers_edit`] for an edit that makes something with a fresh id: the id, or `error: ...`.
fn layers_make(build: impl FnOnce(&Document, Id) -> Result<Vec<Action>, LayerError>) -> String {
    let made = new_id();
    let r = layers_edit(SCOPE, |doc| build(doc, made));
    if r == "ok" { made.to_string() } else { r }
}

/// JSON of what `f` reads from the open cave, or `empty` with no cave open.
fn read(empty: &str, f: impl FnOnce(&Document) -> Value) -> String {
    DOC.with(|d| match d.borrow().as_ref() {
        Some(doc) => f(doc).to_string(),
        None => empty.to_string(),
    })
}

fn opt_id(i: Option<Id>) -> Value {
    i.map_or(Value::Null, |i| i.to_string().into())
}

fn id_list(v: &[Id]) -> Value {
    v.iter().map(|i| Value::from(i.to_string())).collect()
}

/// Every layer with something on it, in list order (JSON array of `{id, name, full, plane: "plan" | "profile" |
/// "section" | null, kind: "wall" | "profile|wall" | null, own, count, show,
/// lock, plot, note, groups: [group id], isolated, look: {color, mm, weight, opacity, linetype, pattern, mask,
/// maskScale, font, italic, case, spacing, sizePt, taperMm} | null}`). The drawings the survey makes (`lrud`, `label`,
/// `passage-wall`, ...) are listed while the cave's scene has them, with a count of 0; `isolated` is true for the
/// layers an isolate keeps. `name` is what a row reads inside its view's group (`Wall`), `full` what it reads
/// everywhere else (`Profile wall`; a survey or media layer's and a layer of your own's are its name).
#[wasm_bindgen]
pub fn layers_list() -> String {
    read("[]", |doc| {
        let derived = derived(doc);
        let isolated = cave_layers::isolated(doc);
        cave_layers::list_with(doc, &derived)
            .into_iter()
            .map(|r| {
                json!({
                    "id": r.id.to_string(), "name": r.name, "full": r.full,
                    "plane": r.plane.map(|p| p.key()), "kind": r.kind, "own": r.own, "count": r.count,
                    "show": r.show, "lock": r.lock, "plot": r.plot, "note": r.note, "groups": id_list(&r.groups),
                    "isolated": isolated.contains(&r.id),
                    "look": r.look.as_ref().map_or(Value::Null, |l| Value::Object(look_parts(l))),
                    "kinds": r.kinds,
                })
            })
            .collect()
    })
}

/// Sets one thing about layer `id`: `show`, `lock` or `plot` (`1`/`0`), `name`, `note`, or a look part (`color`,
/// `weight` mm, `linetype`, `opacity`, `mask`, `maskscale`, `font`, `italic`, `case`, `spacing`, `size`, `taper`;
/// empty clears a layer of your own's part).
#[wasm_bindgen]
pub fn layer_set(id_text: &str, part: &str, value: &str) -> String {
    let Some(layer) = id(id_text) else {
        return format!("error: {}", LayerError::NoSuchLayer);
    };
    let part = part.trim();
    match part {
        "show" | "lock" | "plot" => {
            let Some(on) = switch(value) else {
                return "error: Say on or off.".into();
            };
            layers_edit(SCOPE, |doc| match part {
                "show" => cave_layers::set_show(doc, layer, on),
                "lock" => cave_layers::set_lock(doc, layer, on),
                _ => cave_layers::set_plot(doc, layer, on),
            })
        }
        "name" => layers_edit(SCOPE, |doc| cave_layers::set_name(doc, layer, value)),
        "note" => layers_edit(SCOPE, |doc| cave_layers::set_note(doc, layer, value)),
        _ => layers_edit(SCOPE, |doc| cave_layers::set_look(doc, layer, part, value)),
    }
}

/// New layer from picked: makes a layer of your own called `name` from the picked drawn things (`ids_json`, a JSON
/// array of ids), in the look of the first thing's layer, and moves them onto it. Gives the new layer's id.
#[wasm_bindgen]
pub fn layer_new_from(ids_json: &str, name: &str) -> String {
    let Some(picked) = ids(ids_json) else {
        return format!("error: {}", LayerError::NothingPicked);
    };
    layers_make(|doc, made| cave_layers::new_from(doc, &picked, name, made))
}

/// Moves the picked drawn things (`ids_json`) onto layer `layer`, as one undo step in `scope`: the panel they were
/// picked in.
#[wasm_bindgen]
pub fn layer_move(ids_json: &str, layer: &str, scope: &str) -> String {
    let Some(picked) = ids(ids_json) else {
        return format!("error: {}", LayerError::NothingPicked);
    };
    let Some(layer) = id(layer) else {
        return format!("error: {}", LayerError::NoSuchLayer);
    };
    if !PANELS.contains(&scope) {
        return "error: Say which panel the things were picked in.".into();
    }
    layers_edit(scope, |doc| cave_layers::move_to(doc, &picked, layer))
}

/// Use for layer: drawn thing `id`'s own look becomes its layer's look and the thing follows its layer again, as one
/// edit recorded in the `layers` history (one Undo there restores both). `ok`, or `error: ...` in words (on no layer,
/// not drawn, no look of its own).
#[wasm_bindgen]
pub fn item_look_to_layer(id_text: &str) -> String {
    let Some(item) = id(id_text) else {
        return format!("error: {}", LayerError::NoLayer);
    };
    layers_edit(SCOPE, |doc| cave_layers::item_look_to_layer(doc, item))
}

/// Deletes a layer of your own; its things go back to their kinds' default layers.
#[wasm_bindgen]
pub fn layer_delete(id_text: &str) -> String {
    let Some(layer) = id(id_text) else {
        return format!("error: {}", LayerError::NoSuchLayer);
    };
    layers_edit(SCOPE, |doc| cave_layers::delete_own(doc, layer))
}

/// Every layer group (JSON array of `{id, name, parent: id | null, default, plane}`), top-level groups before their
/// children. `plane` is the view a default view group and its default groups hold (`plan`, `profile`, `section`; the
/// Plan, Profile and Sections groups): inside them a layer of that view reads by its short name. `null` for any other.
#[wasm_bindgen]
pub fn layer_groups() -> String {
    read("[]", |doc| {
        let all = cave_layers::groups(doc);
        let view_of = |id: Id| {
            cave_layers::Plane::ALL
                .into_iter()
                .find(|p| cave_layers::group_id(p.group()) == id)
        };
        all.iter()
            .map(|g| {
                let plane = if g.default {
                    view_of(g.id).or_else(|| g.parent.and_then(view_of))
                } else {
                    None
                };
                json!({
                    "id": g.id.to_string(), "name": g.name, "parent": opt_id(g.parent), "default": g.default,
                    "plane": plane.map(|p| p.key()),
                })
            })
            .collect()
    })
}

/// Makes group `name`, inside top-level group `parent` (empty: at the top). Gives the new group's id.
#[wasm_bindgen]
pub fn layer_group_new(name: &str, parent: &str) -> String {
    let parent = if parent.trim().is_empty() {
        None
    } else {
        match id(parent) {
            Some(p) => Some(p),
            None => return format!("error: {}", LayerError::NoSuchGroup),
        }
    };
    layers_make(|doc, made| cave_layers::new_group(doc, name, parent, made))
}

/// Renames group `id`.
#[wasm_bindgen]
pub fn layer_group_rename(id_text: &str, name: &str) -> String {
    let Some(group) = id(id_text) else {
        return format!("error: {}", LayerError::NoSuchGroup);
    };
    layers_edit(SCOPE, |doc| cave_layers::rename_group(doc, group, name))
}

/// Deletes group `id`: its child groups move up, its layers stay.
#[wasm_bindgen]
pub fn layer_group_delete(id_text: &str) -> String {
    let Some(group) = id(id_text) else {
        return format!("error: {}", LayerError::NoSuchGroup);
    };
    layers_edit(SCOPE, |doc| cave_layers::delete_group(doc, group))
}

/// Files layer `layer` in group `group` (`on`) or takes it out.
#[wasm_bindgen]
pub fn layer_file(layer: &str, group: &str, on: bool) -> String {
    let Some(layer) = id(layer) else {
        return format!("error: {}", LayerError::NoSuchLayer);
    };
    let Some(group) = id(group) else {
        return format!("error: {}", LayerError::NoSuchGroup);
    };
    layers_edit(SCOPE, |doc| {
        if on {
            cave_layers::file(doc, layer, group)
        } else {
            cave_layers::unfile(doc, layer, group)
        }
    })
}

/// Every saved layer state, by name (JSON array of `{id, name, layers}`: `layers` is how many layers it records).
#[wasm_bindgen]
pub fn layer_states() -> String {
    read("[]", |doc| {
        cave_layers::states(doc)
            .into_iter()
            .map(|s| json!({"id": s.id.to_string(), "name": s.name, "layers": s.layers}))
            .collect()
    })
}

/// Saves every listed layer's switches and look as state `name`. Gives the new state's id.
#[wasm_bindgen]
pub fn layer_state_save(name: &str) -> String {
    layers_make(|doc, made| cave_layers::save_state_with(doc, name, made, &derived(doc)))
}

/// Puts back what saved state `id` records.
#[wasm_bindgen]
pub fn layer_state_apply(id_text: &str) -> String {
    let Some(state) = id(id_text) else {
        return format!("error: {}", LayerError::NoSuchState);
    };
    layers_edit(SCOPE, |doc| cave_layers::apply_state(doc, state))
}

/// Deletes saved state `id`.
#[wasm_bindgen]
pub fn layer_state_delete(id_text: &str) -> String {
    let Some(state) = id(id_text) else {
        return format!("error: {}", LayerError::NoSuchState);
    };
    layers_edit(SCOPE, |doc| cave_layers::delete_state(doc, state))
}

/// Renames saved state `id`.
#[wasm_bindgen]
pub fn layer_state_rename(id_text: &str, name: &str) -> String {
    let Some(state) = id(id_text) else {
        return format!("error: {}", LayerError::NoSuchState);
    };
    layers_edit(SCOPE, |doc| cave_layers::rename_state(doc, state, name))
}

/// Saved state `id` as the text of a `.cavelayers` file (JSON), or `error: ...`.
#[wasm_bindgen]
pub fn layer_state_export(id_text: &str) -> String {
    let Some(state) = id(id_text) else {
        return format!("error: {}", LayerError::NoSuchState);
    };
    DOC.with(|d| match d.borrow().as_ref() {
        Some(doc) => {
            cave_layers::export_state(doc, state).unwrap_or_else(|e| format!("error: {e}"))
        }
        None => "error: no cave is open".to_string(),
    })
}

/// Makes a new saved state from the text of a `.cavelayers` file (a name another state has gets " (2)"). Gives the
/// new state's id, or `error: ...`.
#[wasm_bindgen]
pub fn layer_state_import(text: &str) -> String {
    layers_make(|doc, made| cave_layers::import_state(doc, text, made))
}

/// Shows only the layers `ids_json` (a JSON array of ids) and hides the rest, keeping how each was.
#[wasm_bindgen]
pub fn layer_isolate(ids_json: &str) -> String {
    let Some(layers) = ids(ids_json) else {
        return format!("error: {}", LayerError::NothingPicked);
    };
    layers_edit(SCOPE, |doc| {
        cave_layers::isolate_with(doc, &layers, &derived(doc))
    })
}

/// Ends an isolate: every layer back as it was.
#[wasm_bindgen]
pub fn layer_unisolate() -> String {
    layers_edit(SCOPE, cave_layers::unisolate)
}

/// Trip `trip`'s switches and the layers it has things on, as [`trip_layers`] gives them; `names` is each listed
/// layer's name.
fn trip_json(
    doc: &Document,
    trip: Id,
    t: &cave_doc::Entity,
    names: &std::collections::BTreeMap<Id, String>,
) -> Value {
    let layers: Vec<Value> = cave_layers::trip_layers(doc, trip)
        .into_iter()
        .map(|(layer, count)| {
            let tl = doc
                .any_entity(cave_layers::trip_layer_id(trip, layer))
                .filter(|e| e.kind() == Kind::TripLayer);
            let flag = |f: Field| tl.is_some_and(|e| e.flag(f));
            json!({
                "layer": layer.to_string(), "name": names.get(&layer).cloned().unwrap_or_default(),
                "count": count, "show": !flag(Field::TripLayerHidden), "lock": flag(Field::TripLayerLocked),
                "plot": !flag(Field::TripLayerNoPlot),
            })
        })
        .collect();
    json!({
        "show": !t.flag(Field::TripHidden), "lock": t.flag(Field::TripLocked), "plot": !t.flag(Field::TripNoPlot),
        "layers": layers,
    })
}

/// Each listed layer's full name (a trip's layers are listed under the trip, not under their view's group).
fn layer_names(doc: &Document) -> std::collections::BTreeMap<Id, String> {
    cave_layers::list(doc)
        .into_iter()
        .map(|r| (r.id, r.full))
        .collect()
}

/// Trip `trip`'s switches and the layers it has things on (JSON `{show, lock, plot, layers: [{layer, name, count,
/// show, lock, plot}]}`, layers in list order; the switches of the trip on that layer). `error: ...` for no such trip.
#[wasm_bindgen]
pub fn trip_layers(trip: &str) -> String {
    let no_trip = format!("error: {}", LayerError::NoSuchTrip);
    let Some(trip) = id(trip) else {
        return no_trip;
    };
    DOC.with(|d| {
        let slot = d.borrow();
        let Some(doc) = slot.as_ref() else {
            return "error: no cave is open".to_string();
        };
        let Some(t) = doc.entity(trip).filter(|e| e.kind() == Kind::Trip) else {
            return no_trip;
        };
        trip_json(doc, trip, t, &layer_names(doc)).to_string()
    })
}

/// Every trip in survey order with its switches and the layers it has things on, in one read (JSON array of `{id,
/// name, date, show, lock, plot, layers}`, each as [`trip_layers`] gives it): the Layers panel's Trips section.
#[wasm_bindgen]
pub fn layers_trips() -> String {
    read("[]", |doc| {
        let names = layer_names(doc);
        cave_notebook::trips(doc)
            .into_iter()
            .filter_map(|c| {
                let t = doc.entity(c.id).filter(|e| e.kind() == Kind::Trip)?;
                let mut v = trip_json(doc, c.id, t, &names);
                v["id"] = c.id.to_string().into();
                v["name"] = c.name.into();
                v["date"] = c.date.into();
                Some(v)
            })
            .collect()
    })
}

/// Switches trip `trip`'s `show`, `lock` or `plot`.
#[wasm_bindgen]
pub fn trip_switch(trip: &str, part: &str, on: bool) -> String {
    let Some(trip) = id(trip) else {
        return format!("error: {}", LayerError::NoSuchTrip);
    };
    let f = match part.trim() {
        "show" => cave_layers::set_trip_show,
        "lock" => cave_layers::set_trip_lock,
        "plot" => cave_layers::set_trip_plot,
        _ => return "error: Say show, lock or plot.".into(),
    };
    layers_edit(SCOPE, |doc| f(doc, trip, on))
}

/// Switches `show`, `lock` or `plot` for trip `trip`'s things on layer `layer`.
#[wasm_bindgen]
pub fn trip_layer_switch(trip: &str, layer: &str, part: &str, on: bool) -> String {
    let Some(trip) = id(trip) else {
        return format!("error: {}", LayerError::NoSuchTrip);
    };
    let Some(layer) = id(layer) else {
        return format!("error: {}", LayerError::NoSuchLayer);
    };
    let f = match part.trim() {
        "show" => cave_layers::set_trip_layer_show,
        "lock" => cave_layers::set_trip_layer_lock,
        "plot" => cave_layers::set_trip_layer_plot,
        _ => return "error: Say show, lock or plot.".into(),
    };
    layers_edit(SCOPE, |doc| f(doc, trip, layer, on))
}

/// The layer each of `ids_json`'s things is on (a JSON array of layer ids in the same order, `null` for an id that
/// names no thing on a layer): what Freeze hides and what the Home tab's Layer of picked shows.
#[wasm_bindgen]
pub fn layers_of(ids_json: &str) -> String {
    let wanted: Vec<String> = serde_json::from_str(ids_json).unwrap_or_default();
    read("[]", |doc| {
        wanted
            .iter()
            .map(|t| opt_id(id(t).and_then(|i| cave_layers::effective_layer(doc, i))))
            .collect()
    })
}

/// The layers the things `ids_json` may all be moved onto (JSON array of `{id, name, full}`): your own layers of the
/// view they were drawn in, then their kind's default layer of that view when they share one; empty when any is a
/// survey or media thing. What Layer of picked lists (by `full`, `Profile wall`; `name` is the short `Wall`).
#[wasm_bindgen]
pub fn layer_move_targets(ids_json: &str) -> String {
    let wanted = ids(ids_json).unwrap_or_default();
    read("[]", |doc| {
        cave_layers::move_targets(doc, &wanted)
            .into_iter()
            .map(|(l, name)| {
                let full = cave_layers::target(doc, l)
                    .map_or_else(|| name.clone(), |t| cave_layers::full_of(doc, l, &t, &name));
                json!({"id": l.to_string(), "name": name, "full": full})
            })
            .collect()
    })
}

/// Every live thing on layer `layer` (a JSON array of ids): Select objects on layer.
#[wasm_bindgen]
pub fn layer_things(layer: &str) -> String {
    read("[]", |doc| match id(layer) {
        Some(l) => id_list(&cave_layers::things_on(doc, l)),
        None => json!([]),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{add_map_line, map_lines, open_demo, redo, scene, undo};

    const PITFALL: &str = include_str!("../../cave-survey/tests/golden/PitfallCave.json");

    fn rows() -> Vec<Value> {
        serde_json::from_str(&layers_list()).unwrap()
    }

    fn row(layer: &str) -> Value {
        rows()
            .into_iter()
            .find(|r| r["id"] == layer)
            .unwrap_or(Value::Null)
    }

    fn kind_layer(kind: &str) -> String {
        cave_layers::default_layer_id(kind).to_string()
    }

    fn draw_wall(y: f64) -> String {
        let pts = format!("[[0,{y}],[2,{y}],[4,{y}]]");
        assert_eq!(add_map_line("wall", &pts, "", false, true, "", ""), "ok");
        crate::last_added_id()
    }

    fn lines() -> Vec<Value> {
        serde_json::from_str(&map_lines(true, "")).unwrap()
    }

    fn scene_now() -> Value {
        serde_json::from_str(&scene(true, "{}")).unwrap()
    }

    fn a_trip() -> String {
        scene_now()["trips"][0]["id"].as_str().unwrap().to_string()
    }

    #[test]
    fn layers_of_and_layer_things_name_what_is_on_a_layer() {
        open_demo(PITFALL);
        let a = draw_wall(5.0);
        let b = draw_wall(9.0);
        let wall = kind_layer("wall");
        let got: Vec<Value> =
            serde_json::from_str(&layers_of(&json!([a, "junk", b]).to_string())).unwrap();
        assert_eq!(got, vec![json!(wall), Value::Null, json!(wall)]);
        let mut on: Vec<String> = serde_json::from_str(&layer_things(&wall)).unwrap();
        on.sort();
        let mut want = vec![a.clone(), b.clone()];
        want.sort();
        assert_eq!(on, want);
        let made = layer_new_from(&json!([a]).to_string(), "Upper");
        assert_eq!(layer_things(&made), json!([a]).to_string());
        assert_eq!(layers_of("not json"), "[]");
        assert_eq!(layer_things("junk"), "[]");
    }

    /// The lines (ids) on layer `layer` now.
    fn on_layer(layer: &str) -> Vec<String> {
        serde_json::from_str(&layer_things(layer)).unwrap()
    }

    #[test]
    fn eraser_and_trim_pieces_keep_their_layer_of_your_own() {
        open_demo(PITFALL);
        let a = draw_wall(5.0);
        let mine = layer_new_from(&json!([a]).to_string(), "Upper");
        // an eraser cut: the line is reshaped and a piece is added
        let erase =
            json!({"remove": [], "edits": [{"id": a, "points": [[0,5],[1,5]], "widths": null}],
            "adds": [{"from": a, "points": [[3,5],[4,5]], "widths": null}]})
            .to_string();
        let r: Value = serde_json::from_str(&crate::erase_lines("map", "", true, &erase)).unwrap();
        assert_eq!(r["cut"], 2);
        assert_eq!(
            on_layer(&mine).len(),
            2,
            "the piece stays on the layer of your own"
        );
        // a Trim between two edges: the piece is shortened and what is past the far edge is added
        let b = on_layer(&mine).into_iter().find(|i| *i != a).unwrap();
        let trim =
            json!({"remove": [], "edits": [{"id": b, "points": [[3,5],[3.2,5]], "widths": null}],
            "adds": [{"from": b, "points": [[3.6,5],[4,5]], "widths": null}]})
            .to_string();
        let r: Value = serde_json::from_str(&crate::erase_lines("map", "", true, &trim)).unwrap();
        assert_eq!(r["ok"], true, "{r}");
        assert_eq!(on_layer(&mine).len(), 3);
        assert!(
            on_layer(&kind_layer("wall")).is_empty(),
            "nothing fell back to Wall"
        );
    }

    #[test]
    fn a_paste_keeps_a_layer_of_your_own_in_its_view_only() {
        open_demo(PITFALL);
        let a = draw_wall(5.0);
        let mine = layer_new_from(&json!([a]).to_string(), "Upper");
        let item = |layer: &str| {
            json!([{"kind": "wall", "points": [[0,7],[2,7],[4,7]], "closed": false, "text": "", "style": "", "layer": layer}])
                .to_string()
        };
        let pasted = |r: String| -> String {
            let v: Value = serde_json::from_str(&r).unwrap_or_else(|_| panic!("{r}"));
            v["ids"][0].as_str().unwrap().to_string()
        };
        let p = pasted(crate::paste_lines("map", "", true, &item(&mine)));
        assert!(
            on_layer(&mine).contains(&p),
            "a paste in the same view keeps the layer"
        );
        // into a profile: a plan layer of your own does not take it; it goes on Profile wall
        let runs: Value = serde_json::from_str(&crate::profile_runs(true)).unwrap();
        let run = runs[0]["key"].as_str().unwrap().to_string();
        let band: Value = serde_json::from_str(&crate::profile_band(&run, true)).unwrap();
        let (s0, z0) = (
            band["stations"][0]["s"].as_f64().unwrap(),
            band["stations"][0]["z"].as_f64().unwrap(),
        );
        let prof = json!([{"kind": "wall", "points": [[s0, z0 + 1.0], [s0 + 1.0, z0 + 1.0]], "layer": mine}]).to_string();
        let q = pasted(crate::paste_lines("profile", &run, true, &prof));
        assert!(!on_layer(&mine).contains(&q));
        assert!(on_layer(&kind_layer("profile|wall")).contains(&q));
        // an id that is no layer here (another cave's, a deleted one) is left out
        let r = pasted(crate::paste_lines(
            "map",
            "",
            true,
            &item("00000000000000000000000000"),
        ));
        assert!(on_layer(&kind_layer("wall")).contains(&r));
        assert_eq!(layer_delete(&mine), "ok");
        let t = pasted(crate::paste_lines("map", "", true, &item(&mine)));
        assert!(on_layer(&kind_layer("wall")).contains(&t));
    }

    #[test]
    fn a_layer_state_exports_and_imports_with_a_new_name_and_carries_unknown_fields() {
        open_demo(PITFALL);
        let s = layer_state_save("Survey only");
        let text = layer_state_export(&s);
        let file: Value = serde_json::from_str(&text).unwrap();
        assert_eq!(file["format"], "cavecad-layer-state");
        assert_eq!(file["name"], "Survey only");
        let centre = kind_layer("centerline");
        assert!(file["layers"][&centre].is_string(), "{text}");
        assert_eq!(file["names"][&centre], "Survey line");
        // a newer version's extra key and record part come along
        let mut newer = file.clone();
        newer["colourScheme"] = json!({"a": 1});
        let rec = format!("{};later", newer["layers"][&centre].as_str().unwrap());
        newer["layers"][&centre] = rec.clone().into();
        let made = layer_state_import(&newer.to_string());
        assert!(!made.starts_with("error"), "{made}");
        let states: Vec<Value> = serde_json::from_str(&layer_states()).unwrap();
        let names: Vec<&str> = states.iter().map(|s| s["name"].as_str().unwrap()).collect();
        assert_eq!(names, vec!["Survey only", "Survey only (2)"]);
        let again = layer_state_import(&newer.to_string());
        assert!(!again.starts_with("error"));
        let states: Vec<Value> = serde_json::from_str(&layer_states()).unwrap();
        assert!(states.iter().any(|s| s["name"] == "Survey only (3)"));
        assert_eq!(
            states[0]["layers"], states[1]["layers"],
            "the carried key is no layer"
        );
        let back: Value = serde_json::from_str(&layer_state_export(&made)).unwrap();
        assert_eq!(back["colourScheme"], json!({"a": 1}));
        assert_eq!(back["layers"][&centre], rec.as_str());
        assert_eq!(layer_state_apply(&made), "ok");
        // undo takes an import back like any layer edit
        assert!(undo("layers"));
        for bad in ["", "junk", "[]", "{}", r#"{"format":"other","layers":{}}"#] {
            assert!(layer_state_import(bad).starts_with("error: "), "{bad}");
        }
        assert!(layer_state_export("junk").starts_with("error: "));
    }

    #[test]
    fn the_profiles_view_band_leaves_out_held_back_trips_and_sheets_keep_the_caves() {
        open_demo(PITFALL);
        let runs: Vec<Value> = serde_json::from_str(&crate::profile_runs(true)).unwrap();
        let run = runs[0]["key"].as_str().unwrap().to_string();
        let plain = crate::profile_band(&run, true);
        assert_eq!(crate::profile_band_view(&run, true, "{}"), plain);
        let trips: Vec<Value> = serde_json::from_str(&layers_trips()).unwrap();
        let all: Vec<&str> = trips.iter().map(|t| t["id"].as_str().unwrap()).collect();
        let held = json!({"hidden_trips": all}).to_string();
        let rev = crate::revision();
        let view = crate::profile_band_view(&run, true, &held);
        assert_ne!(view, plain, "every trip held back changes the band");
        assert_eq!(crate::revision(), rev, "nothing is written");
        assert_eq!(
            crate::profile_band(&run, true),
            plain,
            "sheets keep the cave's band"
        );
    }

    #[test]
    fn layers_trips_reads_every_trip_as_trip_layers_does() {
        open_demo(PITFALL);
        let all: Vec<Value> = serde_json::from_str(&layers_trips()).unwrap();
        assert!(!all.is_empty());
        for t in &all {
            let one: Value = serde_json::from_str(&trip_layers(t["id"].as_str().unwrap())).unwrap();
            for k in ["show", "lock", "plot", "layers"] {
                assert_eq!(t[k], one[k], "{k}");
            }
            assert!(t["name"].is_string() && t["date"].is_string());
        }
    }

    #[test]
    fn a_placed_stalactite_lists_formations_under_symbols_and_no_sym_layer() {
        open_demo(PITFALL);
        let pts = "[[0,5],[1,5]]";
        assert_eq!(
            add_map_line("sym-stalactite", pts, "", false, true, "", ""),
            "ok"
        );
        let r = rows();
        let names: Vec<&str> = r.iter().filter_map(|x| x["name"].as_str()).collect();
        assert!(
            r.iter().all(|x| {
                !x["name"].as_str().unwrap_or("").starts_with("sym-")
                    && !x["kind"].as_str().unwrap_or("").starts_with("sym-")
            }),
            "{names:?}"
        );
        let fam = row(&kind_layer("symfam-formations"));
        assert_eq!(fam["name"], "Formations", "{names:?}");
        assert_eq!(fam["count"], 1);
    }

    #[test]
    fn the_list_shows_used_layers_and_the_drawings_the_survey_makes() {
        open_demo(PITFALL);
        let r = rows();
        let kinds: Vec<&str> = r.iter().filter_map(|x| x["kind"].as_str()).collect();
        for k in ["centerline", "station", "lrud", "label", "passage-wall"] {
            assert!(kinds.contains(&k), "{k} in {kinds:?}");
        }
        assert_eq!(
            row(&kind_layer("lrud"))["count"],
            0,
            "derived: none of its own"
        );
        assert!(row(&kind_layer("wall")).is_null(), "no wall drawn yet");
        draw_wall(5.0);
        let w = row(&kind_layer("wall"));
        assert_eq!(w["count"], 1);
        assert_eq!(w["show"], true);
        assert!(w["look"]["color"].is_string());
        assert_eq!(w["isolated"], false);
    }

    #[test]
    fn hiding_a_layer_hides_its_things_and_undo_in_layers_brings_them_back() {
        open_demo(PITFALL);
        draw_wall(5.0);
        assert_eq!(lines().len(), 1);
        assert!(!scene_now()["walls"].as_array().unwrap().is_empty());
        assert_eq!(layer_set(&kind_layer("wall"), "show", "0"), "ok");
        assert!(lines().is_empty(), "the drawn wall is hidden");
        assert_eq!(row(&kind_layer("wall"))["show"], false);
        assert_eq!(layer_set(&kind_layer("passage-wall"), "show", "off"), "ok");
        assert!(scene_now()["walls"].as_array().unwrap().is_empty());
        // map undo does not touch the layers history
        assert!(undo("layers"));
        assert!(!scene_now()["walls"].as_array().unwrap().is_empty());
        assert!(undo("layers"));
        assert_eq!(lines().len(), 1);
        assert!(!undo("layers"));
        assert!(redo("layers"));
        assert!(lines().is_empty());
    }

    #[test]
    fn name_note_and_look_are_set_and_refused_in_words() {
        open_demo(PITFALL);
        draw_wall(5.0);
        let wall = kind_layer("wall");
        assert_eq!(layer_set(&wall, "name", "Rock walls"), "ok");
        assert_eq!(layer_set(&wall, "note", "drawn in the field"), "ok");
        assert_eq!(layer_set(&wall, "color", "#336699"), "ok");
        let w = row(&wall);
        assert_eq!(w["name"], "Rock walls");
        assert_eq!(w["note"], "drawn in the field");
        assert_eq!(w["look"]["color"], "#336699");
        assert_eq!(layer_set(&wall, "name", "  "), "error: Give it a name.");
        assert!(layer_set(&wall, "color", "purple-ish").starts_with("error: "));
        assert!(layer_set(&wall, "nonsense", "1").starts_with("error: "));
        assert!(layer_set(&wall, "show", "maybe").starts_with("error: "));
        assert_eq!(
            layer_set(&kind_layer("photo"), "color", "#ffffff"),
            "error: Scans and media have no look to change."
        );
    }

    #[test]
    fn new_layer_from_picked_moves_the_lines_and_delete_puts_them_back() {
        open_demo(PITFALL);
        let a = draw_wall(5.0);
        let b = draw_wall(9.0);
        let made = layer_new_from(&json!([a]).to_string(), "Upper");
        assert!(id(&made).is_some(), "{made}");
        let own = row(&made);
        assert_eq!(own["own"], true);
        assert_eq!(own["count"], 1);
        assert_eq!(own["name"], "Upper");
        assert_eq!(row(&kind_layer("wall"))["count"], 1);
        // moved in the map's history
        assert_eq!(layer_move(&json!([b]).to_string(), &made, "map"), "ok");
        assert_eq!(row(&made)["count"], 2);
        assert!(undo("map"));
        assert_eq!(row(&made)["count"], 1);
        assert_eq!(layer_set(&made, "show", "0"), "ok");
        let shown: Vec<String> = lines()
            .iter()
            .map(|l| l["id"].as_str().unwrap().to_string())
            .collect();
        assert_eq!(shown, vec![b.clone()]);
        assert_eq!(layer_delete(&made), "ok");
        assert!(row(&made).is_null());
        assert_eq!(row(&kind_layer("wall"))["count"], 2);
        assert_eq!(
            layer_delete(&kind_layer("wall")),
            "error: A default layer cannot be deleted."
        );
        assert_eq!(
            layer_new_from("[]", "Empty"),
            "error: Pick something first."
        );
        let station = scene_now()["stations"][0]["id"]
            .as_str()
            .unwrap()
            .to_string();
        assert_eq!(
            layer_new_from(&json!([station]).to_string(), "Stations"),
            "error: Survey and media things stay on their own layers."
        );
    }

    #[test]
    fn groups_round_trip() {
        open_demo(PITFALL);
        draw_wall(5.0);
        let g = layer_group_new("Sketch", "");
        assert!(id(&g).is_some(), "{g}");
        let child = layer_group_new("Walls only", &g);
        assert!(id(&child).is_some(), "{child}");
        assert_eq!(
            layer_group_new("Too deep", &child),
            "error: Groups go only one level deep."
        );
        assert_eq!(
            layer_group_new("Sketch", ""),
            "error: That name is already used."
        );
        let groups: Vec<Value> = serde_json::from_str(&layer_groups()).unwrap();
        let c = groups.iter().find(|x| x["id"] == child.as_str()).unwrap();
        assert_eq!(c["parent"], g.as_str());
        assert_eq!(c["default"], false);
        let wall = kind_layer("wall");
        assert_eq!(layer_file(&wall, &g, true), "ok");
        assert!(
            row(&wall)["groups"]
                .as_array()
                .unwrap()
                .contains(&g.as_str().into())
        );
        assert_eq!(layer_file(&wall, &g, false), "ok");
        assert!(
            !row(&wall)["groups"]
                .as_array()
                .unwrap()
                .contains(&g.as_str().into())
        );
        assert_eq!(layer_group_rename(&g, "Field"), "ok");
        assert_eq!(layer_group_delete(&g), "ok");
        let groups: Vec<Value> = serde_json::from_str(&layer_groups()).unwrap();
        assert!(!groups.iter().any(|x| x["id"] == g.as_str()));
        assert!(groups.iter().find(|x| x["id"] == child.as_str()).unwrap()["parent"].is_null());
        assert!(undo("layers"));
        let groups: Vec<Value> = serde_json::from_str(&layer_groups()).unwrap();
        assert!(
            groups
                .iter()
                .any(|x| x["id"] == g.as_str() && x["name"] == "Field")
        );
    }

    #[test]
    fn states_and_isolate_round_trip() {
        open_demo(PITFALL);
        draw_wall(5.0);
        let wall = kind_layer("wall");
        let lrud = kind_layer("lrud");
        let s = layer_state_save("All on");
        assert!(id(&s).is_some(), "{s}");
        let states: Vec<Value> = serde_json::from_str(&layer_states()).unwrap();
        assert_eq!(states.len(), 1);
        assert_eq!(states[0]["name"], "All on");
        assert!(states[0]["layers"].as_u64().unwrap() > 0);
        assert_eq!(layer_set(&wall, "show", "0"), "ok");
        assert_eq!(layer_state_apply(&s), "ok");
        assert_eq!(row(&wall)["show"], true);
        assert_eq!(layer_state_rename(&s, "Everything"), "ok");
        assert_eq!(
            layer_state_save("everything"),
            "error: That name is already used."
        );
        assert_eq!(layer_state_delete(&s), "ok");
        assert_eq!(layer_states(), "[]");

        assert_eq!(layer_isolate(&json!([wall]).to_string()), "ok");
        assert_eq!(row(&wall)["isolated"], true);
        assert_eq!(row(&lrud)["show"], false);
        assert_eq!(layer_unisolate(), "ok");
        assert_eq!(row(&lrud)["show"], true);
        assert_eq!(row(&wall)["isolated"], false);
        assert_eq!(layer_unisolate(), "ok", "nothing isolated: no change");
    }

    #[test]
    fn trip_switches_hide_a_trip_and_a_trip_on_one_layer() {
        open_demo(PITFALL);
        let trip = a_trip();
        let legs = scene_now()["legs"].as_array().unwrap().len();
        let t: Value = serde_json::from_str(&trip_layers(&trip)).unwrap();
        assert_eq!(t["show"], true);
        let centre = kind_layer("centerline");
        let on = t["layers"]
            .as_array()
            .unwrap()
            .iter()
            .find(|l| l["layer"] == centre.as_str())
            .expect("the trip has legs on Centreline");
        assert!(on["count"].as_u64().unwrap() > 0);
        assert_eq!(on["show"], true);
        assert_eq!(trip_switch(&trip, "show", false), "ok");
        assert!(scene_now()["legs"].as_array().unwrap().len() < legs);
        assert!(undo("layers"));
        assert_eq!(scene_now()["legs"].as_array().unwrap().len(), legs);
        assert_eq!(trip_layer_switch(&trip, &centre, "show", false), "ok");
        let t: Value = serde_json::from_str(&trip_layers(&trip)).unwrap();
        let on = t["layers"]
            .as_array()
            .unwrap()
            .iter()
            .find(|l| l["layer"] == centre.as_str())
            .unwrap();
        assert_eq!(on["show"], false);
        assert!(scene_now()["legs"].as_array().unwrap().len() < legs);
        assert_eq!(trip_switch(&trip, "lock", true), "ok");
        let t: Value = serde_json::from_str(&trip_layers(&trip)).unwrap();
        assert_eq!(t["lock"], true);
    }

    #[test]
    fn junk_input_is_refused_in_words() {
        open_demo(PITFALL);
        let junk = [
            "",
            "x",
            "{",
            "null",
            "[1,2]",
            "[\"nope\"]",
            "🦇",
            "01ARZ3NDEKTSV4RRFFQ69G5FAV",
        ];
        let err = |s: String| assert!(s.starts_with("error: "), "{s}");
        for j in junk {
            err(layer_set(j, "show", "1"));
            err(layer_delete(j));
            err(layer_group_rename(j, "a"));
            err(layer_group_delete(j));
            err(layer_file(j, j, true));
            err(layer_state_apply(j));
            err(layer_state_delete(j));
            err(layer_state_rename(j, "a"));
            err(trip_layers(j));
            err(trip_switch(j, "show", true));
            err(trip_layer_switch(j, j, "show", true));
            err(layer_new_from(j, "a"));
            err(layer_move(j, j, "map"));
            let r = layer_isolate(j);
            assert!(r == "ok" || r.starts_with("error: "), "{r}");
        }
        err(trip_switch(&a_trip(), "colour", true));
        err(layer_group_new("x", "not an id"));
        err(layer_move("[]", &kind_layer("wall"), ""));
        err(layer_move("[]", &kind_layer("wall"), "cave"));
        err(layer_move("[]", &kind_layer("wall"), "junk"));
        // no cave open
        DOC.with(|d| *d.borrow_mut() = None);
        assert_eq!(layers_list(), "[]");
        assert_eq!(layer_groups(), "[]");
        assert_eq!(layer_states(), "[]");
        err(layer_unisolate());
        err(layer_state_save("a"));
    }
}
