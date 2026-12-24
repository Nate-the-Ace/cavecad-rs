//! Saved layer states and isolate, both kept in the cave.
//!
//! - **A state** is a `LayerState` entity: `StateName` and `StateRecords`, a map from layer id to
//!   `show;lock;plot;#rrggbb;linetype;weight;opacity` (`1`/`0` for the switches; weight in paper mm). Saving records
//!   every listed layer with its look as it reads then (media layers leave the look fields empty). Applying sets only
//!   what a record holds: an empty field is not touched, a look part already showing that value is not rewritten (so a
//!   default layer's look does not gain a Map Style change it does not need), and records for layers no longer in the
//!   cave are skipped.
//! - **Export / Import**: a state travels as a `.cavelayers` file ([`export_state`], [`import_state`]): JSON
//!   `{"format": "cavecad-layer-state", "version": 1, "name", "layers": {id: record}, "names": {id: layer name}}`.
//!   Records are kept verbatim (a newer version's extra record parts survive), keys another version added at the top
//!   are carried in the state under [`EXTRA_KEY`] and written back on export, and `names` is only for people reading
//!   the file. Default layers have the same id in every cave, so a state moves between caves; a layer of your own
//!   that the other cave lacks is skipped when applied.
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

/// The `format` a layer state file says it is.
pub const STATE_FILE_FORMAT: &str = "cavecad-layer-state";

/// The record key (not a layer id) a state keeps an imported file's unknown top-level keys under, as JSON.
const EXTRA_KEY: &str = "extra";

/// The record key (not a layer id) a state keeps an imported file's `layers` entries it cannot use under, as JSON:
/// a key that is no layer id, or a value that is not a record string. Written back into `layers` on export.
const EXTRA_LAYERS_KEY: &str = "extra-layers";

/// The file keys this version reads; any other top-level key is carried.
const FILE_KEYS: [&str; 5] = ["format", "version", "name", "layers", "names"];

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
            layers: e
                .map(Field::StateRecords)
                .keys()
                .filter(|k| k.parse::<Id>().is_ok())
                .count(),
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

/// Saved state `state` as the text of a `.cavelayers` file (see the module docs).
pub fn export_state(doc: &Document, state: Id) -> Result<String, LayerError> {
    let e = doc
        .entity(state)
        .filter(|e| e.kind() == Kind::LayerState)
        .ok_or(LayerError::NoSuchState)?;
    let records = e.map(Field::StateRecords);
    let mut out = serde_json::Map::new();
    if let Some(serde_json::Value::Object(extra)) = records
        .get(EXTRA_KEY)
        .and_then(|t| serde_json::from_str(t).ok())
    {
        for (k, v) in extra {
            if !FILE_KEYS.contains(&k.as_str()) {
                out.insert(k, v);
            }
        }
    }
    let mut layers = serde_json::Map::new();
    if let Some(serde_json::Value::Object(kept)) = records
        .get(EXTRA_LAYERS_KEY)
        .and_then(|t| serde_json::from_str(t).ok())
    {
        layers.extend(kept);
    }
    let mut names = serde_json::Map::new();
    for (key, rec) in &records {
        let Ok(layer) = key.parse::<Id>() else {
            continue;
        };
        layers.insert(key.clone(), rec.clone().into());
        if let Some(t) = target(doc, layer) {
            // a state file is read outside any group, so it names each layer in full ("Profile wall")
            let name = crate::list::name_of(doc, layer, &t);
            names.insert(
                key.clone(),
                crate::list::full_of(doc, layer, &t, &name).into(),
            );
        }
    }
    out.insert("format".into(), STATE_FILE_FORMAT.into());
    out.insert("version".into(), 1.into());
    out.insert("name".into(), e.text(Field::StateName).into());
    out.insert("layers".into(), layers.into());
    out.insert("names".into(), names.into());
    serde_json::to_string_pretty(&serde_json::Value::Object(out))
        .map_err(|e| LayerError::Refused(e.to_string()))
}

/// True for a record this version can read: Show, Lock and Plot each `1`, `0` or empty, a colour that parses or is
/// empty, a weight and an opacity that are numbers or empty, the linetype any text; parts after the seventh (a newer
/// version's) are kept as they are.
fn record_ok(rec: &str) -> bool {
    let f: Vec<&str> = rec.split(';').map(str::trim).collect();
    let at = |i: usize| f.get(i).copied().unwrap_or("");
    let switch = |s: &str| matches!(s, "" | "0" | "1");
    let num = |s: &str| s.is_empty() || s.parse::<f64>().is_ok_and(f64::is_finite);
    switch(at(0))
        && switch(at(1))
        && switch(at(2))
        && (at(3).is_empty() || cave_style::Rgb::parse(at(3)).is_some())
        && num(at(5))
        && num(at(6))
}

/// Actions that make a new saved state with id `new_id` from the text of a `.cavelayers` file: its name (" (2)",
/// " (3)", ... added while another state has it; "Imported" when it has none), its records as written, and any
/// top-level key or `layers` entry this version cannot use carried for export. Refused for text that is no layer
/// state file, and for a record whose settings cannot be read.
pub fn import_state(doc: &Document, text: &str, new_id: Id) -> Result<Vec<Action>, LayerError> {
    let v: serde_json::Value = serde_json::from_str(text).map_err(|_| LayerError::BadStateFile)?;
    let obj = v.as_object().ok_or(LayerError::BadStateFile)?;
    if obj
        .get("format")
        .is_some_and(|f| f.as_str() != Some(STATE_FILE_FORMAT))
    {
        return Err(LayerError::BadStateFile);
    }
    let layers = obj
        .get("layers")
        .and_then(|l| l.as_object())
        .ok_or(LayerError::BadStateFile)?;
    let mut records: BTreeMap<String, String> = BTreeMap::new();
    let mut kept = serde_json::Map::new();
    for (k, r) in layers {
        match (k.parse::<Id>(), r.as_str()) {
            (Ok(_), Some(rec)) => {
                if !record_ok(rec) {
                    return Err(LayerError::BadStateRecord);
                }
                records.insert(k.clone(), rec.to_string());
            }
            // carried, never dropped: written back on export
            _ => {
                kept.insert(k.clone(), r.clone());
            }
        }
    }
    if !kept.is_empty() {
        records.insert(
            EXTRA_LAYERS_KEY.into(),
            serde_json::Value::Object(kept).to_string(),
        );
    }
    let extra: serde_json::Map<String, serde_json::Value> = obj
        .iter()
        .filter(|(k, _)| !FILE_KEYS.contains(&k.as_str()))
        .map(|(k, v)| (k.clone(), v.clone()))
        .collect();
    if !extra.is_empty() {
        records.insert(
            EXTRA_KEY.into(),
            serde_json::Value::Object(extra).to_string(),
        );
    }
    if doc.entity(new_id).is_some() || doc.was_removed(new_id) {
        return Err(LayerError::IdTaken);
    }
    let base = obj
        .get("name")
        .and_then(|n| n.as_str())
        .map(str::trim)
        .filter(|n| !n.is_empty())
        .unwrap_or("Imported")
        .to_string();
    let mut name = base.clone();
    let mut n = 2;
    while name_in_use(doc, &name, None) {
        name = format!("{base} ({n})");
        n += 1;
    }
    Ok(vec![
        Action::Create {
            id: new_id,
            kind: Kind::LayerState,
        },
        Action::Set {
            id: new_id,
            field: Field::StateName,
            value: Value::Text(name),
        },
        Action::Set {
            id: new_id,
            field: Field::StateRecords,
            value: Value::Map(records),
        },
    ])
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
