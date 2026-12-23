//! Saved layer states and isolate, both kept in the cave.
//!
//! - **A state** is a `LayerState` entity: `StateName` and `StateRecords`, a map from layer id to
//!   `show;lock;plot;#rrggbb;linetype;weight;opacity` (`1`/`0` for the switches; weight in paper mm). Saving records
//!   every listed layer with its look as it reads then (media layers leave the look fields empty). Applying sets only
//!   what a record holds: an empty field is not touched, a look part already showing that value is not rewritten (so a
//!   default layer's look does not gain a Map Style change it does not need), and records for layers no longer in the
//!   cave are skipped.
//! - **Isolate** keeps, in the Setting [`ISOLATE_KEY`] (JSON `{"isolated": [ids], "before": {id: [show, lock]}}`), the
//!   Show and Lock of every listed layer and of the isolated ones, shows the isolated layers and hides the rest.
//!   Unisolate puts back exactly what was kept and clears the setting. Isolating again first unisolates. Concurrent
//!   edits merge per field like any other; an edit made on another device while the isolate is on is undone by
//!   Unisolate where it touched a layer the isolate kept.

use crate::edit::{set_lock, set_look, set_show, short};
use crate::list::{look_of, switches};
use crate::{Batch, LayerError, list_with, target};
use cave_doc::{Action, Document, Field, Kind, Value};
use cave_id::Id;
use std::collections::BTreeMap;

/// The Setting isolate keeps what it changed in.
pub const ISOLATE_KEY: &str = "layers.isolate";

/// One saved layer state.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StateRow {
    /// The state's id.
    pub id: Id,
    /// Its name.
    pub name: String,
    /// How many layers it records.
    pub layers: usize,
}

/// Every saved state, by name.
pub fn states(doc: &Document) -> Vec<StateRow> {
    let mut out: Vec<StateRow> = doc
        .ids_of(Kind::LayerState)
        .into_iter()
        .filter_map(|id| doc.entity(id).map(|e| (id, e)))
        .map(|(id, e)| StateRow {
            id,
            name: e.text(Field::StateName),
            layers: e.map(Field::StateRecords).len(),
        })
        .collect();
    out.sort_by(|a, b| {
        a.name
            .to_lowercase()
            .cmp(&b.name.to_lowercase())
            .then(a.id.cmp(&b.id))
    });
    out
}

fn name_in_use(doc: &Document, name: &str, except: Option<Id>) -> bool {
    let n = name.to_lowercase();
    states(doc)
        .iter()
        .any(|s| Some(s.id) != except && s.name.trim().to_lowercase() == n)
}

fn bit(b: bool) -> &'static str {
    if b { "1" } else { "0" }
}

/// Actions that save every listed layer's Show, Lock, Plot and look as state `name` with id `new_id`. Refused for an
/// empty name, a name another state has, or an id already in use.
pub fn save_state(doc: &Document, name: &str, new_id: Id) -> Result<Vec<Action>, LayerError> {
    save_state_with(doc, name, new_id, &[])
}

/// [`save_state`] over the layers [`crate::list_with`] lists for `derived` (the drawings the survey makes, from the
/// scene), so a state also records Labels, LRUD and the other layers that have no thing of their own.
pub fn save_state_with(
    doc: &Document,
    name: &str,
    new_id: Id,
    derived: &[String],
) -> Result<Vec<Action>, LayerError> {
    let name = name.trim();
    if name.is_empty() {
        return Err(LayerError::EmptyName);
    }
    if name_in_use(doc, name, None) {
        return Err(LayerError::NameInUse);
    }
    if doc.entity(new_id).is_some() || doc.was_removed(new_id) {
        return Err(LayerError::IdTaken);
    }
    let records: BTreeMap<String, String> = list_with(doc, derived)
        .into_iter()
        .map(|r| {
            let look = r.look.map_or_else(
                || ";;;".to_string(),
                |l| {
                    format!(
                        "{};{};{};{}",
                        l.color.hex(),
                        l.linetype,
                        short(l.weight_mm),
                        short(l.opacity)
                    )
                },
            );
            (
                r.id.to_string(),
                format!("{};{};{};{look}", bit(r.show), bit(r.lock), bit(r.plot)),
            )
        })
        .collect();
    Ok(vec![
        Action::Create {
            id: new_id,
            kind: Kind::LayerState,
        },
        Action::Set {
            id: new_id,
            field: Field::StateName,
            value: Value::Text(name.into()),
        },
        Action::Set {
            id: new_id,
            field: Field::StateRecords,
            value: Value::Map(records),
        },
    ])
}

fn read_bit(s: &str) -> Option<bool> {
    match s.trim() {
        "1" => Some(true),
        "0" => Some(false),
        _ => None,
    }
}

/// Actions that apply saved state `state` (one step): only what its records hold.
pub fn apply_state(doc: &Document, state: Id) -> Result<Vec<Action>, LayerError> {
    let e = doc
        .entity(state)
        .filter(|e| e.kind() == Kind::LayerState)
        .ok_or(LayerError::NoSuchState)?;
    let mut b = Batch::new(doc);
    for (key, rec) in e.map(Field::StateRecords) {
        let Ok(layer) = key.parse::<Id>() else {
            continue;
        };
        let Some(t) = target(b.doc(), layer) else {
            continue;
        };
        let f: Vec<&str> = rec.split(';').collect();
        let at = |i: usize| f.get(i).copied().unwrap_or("").trim();
        if let Some(v) = read_bit(at(0)) {
            b.add(|d| set_show(d, layer, v))?;
        }
        if let Some(v) = read_bit(at(1)) {
            b.add(|d| set_lock(d, layer, v))?;
        }
        if let Some(v) = read_bit(at(2)) {
            b.add(|d| crate::set_plot(d, layer, v))?;
        }
        for (i, part) in [(3, "color"), (4, "linetype"), (5, "weight"), (6, "opacity")] {
            let v = at(i);
            if v.is_empty() {
                continue;
            }
            let o = cave_draw::map_style(b.doc());
            let Some(now) = look_of(b.doc(), layer, &t, &o) else {
                break;
            };
            let same = match part {
                "color" => cave_style::Rgb::parse(v).is_some_and(|c| c == now.color),
                "linetype" => now.linetype == v,
                "weight" => v
                    .parse::<f64>()
                    .is_ok_and(|w| short(w) == short(now.weight_mm)),
                _ => v
                    .parse::<f64>()
                    .is_ok_and(|w| short(w) == short(now.opacity)),
            };
            if same {
                continue;
            }
            // a record value this version cannot take is left alone, as an empty one is
            if let Ok(actions) = set_look(b.doc(), layer, part, v) {
                b.add(|_| Ok(actions))?;
            }
        }
    }
    Ok(b.finish())
}

/// Actions that delete saved state `state`.
pub fn delete_state(doc: &Document, state: Id) -> Result<Vec<Action>, LayerError> {
    doc.entity(state)
        .filter(|e| e.kind() == Kind::LayerState)
        .ok_or(LayerError::NoSuchState)?;
    Ok(vec![Action::Remove {
        id: state,
        kind: Kind::LayerState,
    }])
}

/// Actions that rename saved state `state`. Refused for an empty name or one another state has.
pub fn rename_state(doc: &Document, state: Id, name: &str) -> Result<Vec<Action>, LayerError> {
    let e = doc
        .entity(state)
        .filter(|e| e.kind() == Kind::LayerState)
        .ok_or(LayerError::NoSuchState)?;
    let name = name.trim();
    if name.is_empty() {
        return Err(LayerError::EmptyName);
    }
    if e.text(Field::StateName) == name {
        return Ok(Vec::new());
    }
    if name_in_use(doc, name, Some(state)) {
        return Err(LayerError::NameInUse);
    }
    Ok(vec![Action::Set {
        id: state,
        field: Field::StateName,
        value: Value::Text(name.into()),
    }])
}

/// What isolate kept: the isolated layers and each kept layer's Show and Lock before.
type Kept = (Vec<Id>, BTreeMap<Id, (bool, bool)>);

fn kept(doc: &Document) -> Option<Kept> {
    let text = cave_draw::blobs::get(doc, ISOLATE_KEY)?;
    let v: serde_json::Value = serde_json::from_str(&text).ok()?;
    let isolated = v
        .get("isolated")?
        .as_array()?
        .iter()
        .filter_map(|x| x.as_str()?.parse::<Id>().ok())
        .collect();
    let before = v
        .get("before")?
        .as_object()?
        .iter()
        .filter_map(|(k, x)| {
            let id = k.parse::<Id>().ok()?;
            let a = x.as_array()?;
            Some((id, (a.first()?.as_bool()?, a.get(1)?.as_bool()?)))
        })
        .collect();
    Some((isolated, before))
}

/// The layers isolated now (empty when nothing is).
pub fn isolated(doc: &Document) -> Vec<Id> {
    kept(doc).map(|k| k.0).unwrap_or_default()
}

/// Actions that end an isolate: every kept layer's Show and Lock back as they were, and the setting cleared; nothing
/// when nothing is isolated.
pub fn unisolate(doc: &Document) -> Result<Vec<Action>, LayerError> {
    let had = cave_draw::blobs::get(doc, ISOLATE_KEY).is_some();
    let mut b = Batch::new(doc);
    if let Some((_, before)) = kept(doc) {
        for (layer, (show, lock)) in before {
            if target(b.doc(), layer).is_none() {
                continue;
            }
            b.add(|d| set_show(d, layer, show))?;
            b.add(|d| set_lock(d, layer, lock))?;
        }
    }
    if had {
        b.add(|d| Ok(cave_draw::blobs::remove(d, ISOLATE_KEY)))?;
    }
    Ok(b.finish())
}

/// Actions that isolate `layers`: what Show and Lock were is kept (see the module docs), the isolated layers are shown
/// and every other listed layer is hidden. An isolate already on is ended first. Refused for an empty list or an id
/// that is no layer.
pub fn isolate(doc: &Document, layers: &[Id]) -> Result<Vec<Action>, LayerError> {
    isolate_with(doc, layers, &[])
}

/// [`isolate`] over the layers [`crate::list_with`] lists for `derived` (the drawings the survey makes, from the
/// scene), so isolating hides Labels, LRUD and the other layers that have no thing of their own too.
pub fn isolate_with(
    doc: &Document,
    layers: &[Id],
    derived: &[String],
) -> Result<Vec<Action>, LayerError> {
    if layers.is_empty() {
        return Err(LayerError::NothingPicked);
    }
    for &l in layers {
        target(doc, l).ok_or(LayerError::NoSuchLayer)?;
    }
    let mut b = Batch::new(doc);
    b.add(unisolate)?;
    let mut all: Vec<Id> = list_with(b.doc(), derived)
        .into_iter()
        .map(|r| r.id)
        .collect();
    for &l in layers {
        if !all.contains(&l) {
            all.push(l);
        }
    }
    let mut before = serde_json::Map::new();
    for &l in &all {
        let (show, lock, _) = switches(b.doc(), l);
        before.insert(l.to_string(), serde_json::json!([show, lock]));
    }
    let mut iso: Vec<Id> = layers.to_vec();
    iso.sort();
    iso.dedup();
    let json = serde_json::json!({
        "isolated": iso.iter().map(|l| l.to_string()).collect::<Vec<_>>(),
        "before": before,
    })
    .to_string();
    for &l in &all {
        let show = iso.contains(&l);
        b.add(|d| set_show(d, l, show))?;
    }
    b.add(|d| Ok(cave_draw::blobs::put(d, ISOLATE_KEY, &json)))?;
    Ok(b.finish())
}
