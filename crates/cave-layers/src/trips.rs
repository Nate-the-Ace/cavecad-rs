//! Trips' switches and what shows.
//!
//! - **A trip's** Show, Lock and Plot are `TripHidden`, `TripLocked`, `TripNoPlot` on the trip.
//! - **A trip on one layer** is a `TripLayer` entity at [`trip_layer_id`] of (trip, layer), with `TripLayerTrip` and
//!   `TripLayerLayer` and the same three switches, so two devices write one entity. Its fields are only ever set (the
//!   entity is never created or removed) and read whether or not it is live, so undoing a first switch is a plain set
//!   back that keeps what others switched since.
//! - **The trip of a thing** ([`trip_of`]): a shot's `ShotTrip`; a drawn line's `FeatureTrip`, a symbol's `SymbolTrip`,
//!   words' `TextTrip`; a scan trim's `ScanTrimTrip`; a photo or clip's `PhotoTrip`; a voice note's `NoteTrip`.
//!   Stations have none (a station may be reached by legs of several trips), nor have scans: they follow their layer
//!   alone.

use crate::list::{order, switches, things};
use crate::{LayerError, effective_layer, target, trip_layer_id};
use cave_doc::{Action, Document, Field, Kind, Value};
use cave_id::Id;
use std::collections::BTreeMap;

/// The trip thing `id` belongs to (see the module docs), or `None`.
pub fn trip_of(doc: &Document, id: Id) -> Option<Id> {
    let e = doc.entity(id)?;
    let field = match e.kind() {
        Kind::Shot => Field::ShotTrip,
        Kind::Feature => Field::FeatureTrip,
        Kind::Symbol => Field::SymbolTrip,
        Kind::Text => Field::TextTrip,
        Kind::ScanTrim => Field::ScanTrimTrip,
        Kind::Photo => Field::PhotoTrip,
        Kind::VoiceNote => Field::NoteTrip,
        _ => return None,
    };
    e.reference(field)
}

fn trip_flag(doc: &Document, trip: Id, field: Field, on: bool) -> Result<Vec<Action>, LayerError> {
    let e = doc
        .entity(trip)
        .filter(|e| e.kind() == Kind::Trip)
        .ok_or(LayerError::NoSuchTrip)?;
    if e.flag(field) == on {
        return Ok(Vec::new());
    }
    Ok(vec![Action::Set {
        id: trip,
        field,
        value: Value::Flag(on),
    }])
}

/// Actions that switch trip `trip`'s Show.
pub fn set_trip_show(doc: &Document, trip: Id, show: bool) -> Result<Vec<Action>, LayerError> {
    trip_flag(doc, trip, Field::TripHidden, !show)
}

/// Actions that switch trip `trip`'s Lock.
pub fn set_trip_lock(doc: &Document, trip: Id, lock: bool) -> Result<Vec<Action>, LayerError> {
    trip_flag(doc, trip, Field::TripLocked, lock)
}

/// Actions that switch trip `trip`'s Plot.
pub fn set_trip_plot(doc: &Document, trip: Id, plot: bool) -> Result<Vec<Action>, LayerError> {
    trip_flag(doc, trip, Field::TripNoPlot, !plot)
}

fn trip_layer_flag(
    doc: &Document,
    trip: Id,
    layer: Id,
    field: Field,
    on: bool,
) -> Result<Vec<Action>, LayerError> {
    doc.entity(trip)
        .filter(|e| e.kind() == Kind::Trip)
        .ok_or(LayerError::NoSuchTrip)?;
    target(doc, layer).ok_or(LayerError::NoSuchLayer)?;
    let id = trip_layer_id(trip, layer);
    let e = trip_layer(doc, id);
    if e.is_some_and(|e| e.flag(field)) == on {
        return Ok(Vec::new());
    }
    let mut out = Vec::new();
    for (f, v) in [(Field::TripLayerTrip, trip), (Field::TripLayerLayer, layer)] {
        if e.and_then(|e| e.reference(f)) != Some(v) {
            out.push(Action::Set {
                id,
                field: f,
                value: Value::Ref(Some(v)),
            });
        }
    }
    out.push(Action::Set {
        id,
        field,
        value: Value::Flag(on),
    });
    Ok(out)
}

/// The `TripLayer` entity stored at `id`, live or not.
fn trip_layer(doc: &Document, id: Id) -> Option<&cave_doc::Entity> {
    doc.any_entity(id).filter(|e| e.kind() == Kind::TripLayer)
}

/// Actions that switch Show for trip `trip`'s things on layer `layer`.
pub fn set_trip_layer_show(
    doc: &Document,
    trip: Id,
    layer: Id,
    show: bool,
) -> Result<Vec<Action>, LayerError> {
    trip_layer_flag(doc, trip, layer, Field::TripLayerHidden, !show)
}

/// Actions that switch Lock for trip `trip`'s things on layer `layer`.
pub fn set_trip_layer_lock(
    doc: &Document,
    trip: Id,
    layer: Id,
    lock: bool,
) -> Result<Vec<Action>, LayerError> {
    trip_layer_flag(doc, trip, layer, Field::TripLayerLocked, lock)
}

/// Actions that switch Plot for trip `trip`'s things on layer `layer`.
pub fn set_trip_layer_plot(
    doc: &Document,
    trip: Id,
    layer: Id,
    plot: bool,
) -> Result<Vec<Action>, LayerError> {
    trip_layer_flag(doc, trip, layer, Field::TripLayerNoPlot, !plot)
}

/// The layers trip `trip` has live things on, with how many, in layer list order.
pub fn trip_layers(doc: &Document, trip: Id) -> Vec<(Id, usize)> {
    trip_layers_all(doc).remove(&trip).unwrap_or_default()
}

/// For every trip with live things: the layers it has things on, with how many, in layer list order (one pass over
/// the cave).
pub fn trip_layers_all(doc: &Document) -> BTreeMap<Id, Vec<(Id, usize)>> {
    let mut used: BTreeMap<Id, BTreeMap<Id, usize>> = BTreeMap::new();
    for id in things(doc) {
        let Some(trip) = trip_of(doc, id) else {
            continue;
        };
        if let Some(l) = effective_layer(doc, id) {
            *used.entry(trip).or_default().entry(l).or_default() += 1;
        }
    }
    let mut keys: BTreeMap<Id, Option<(usize, String)>> = BTreeMap::new();
    used.into_iter()
        .map(|(trip, layers)| {
            let mut out: Vec<((usize, String), Id, usize)> = layers
                .into_iter()
                .filter_map(|(l, n)| {
                    let key = keys
                        .entry(l)
                        .or_insert_with(|| {
                            let t = target(doc, l)?;
                            let name = crate::list::name_of(doc, l, &t);
                            Some(order(&t, &name))
                        })
                        .clone()?;
                    Some((key, l, n))
                })
                .collect();
            out.sort_by(|a, b| a.0.cmp(&b.0).then(a.1.cmp(&b.1)));
            (trip, out.into_iter().map(|(_, l, n)| (l, n)).collect())
        })
        .collect()
}

/// The (layer, trip, trip-on-layer) switches that bear on thing `id`, as `(hidden, locked)` each.
fn bearing(doc: &Document, id: Id) -> Vec<(bool, bool)> {
    let Some(layer) = effective_layer(doc, id) else {
        return Vec::new();
    };
    let (show, lock, _) = switches(doc, layer);
    let mut out = vec![(!show, lock)];
    if let Some(trip) = trip_of(doc, id) {
        if let Some(t) = doc.entity(trip).filter(|e| e.kind() == Kind::Trip) {
            out.push((t.flag(Field::TripHidden), t.flag(Field::TripLocked)));
        }
        if let Some(tl) = trip_layer(doc, trip_layer_id(trip, layer)) {
            out.push((
                tl.flag(Field::TripLayerHidden),
                tl.flag(Field::TripLayerLocked),
            ));
        }
    }
    out
}

/// True when any layer, trip or trip on a layer has had its Show switch set in this cave, on or off (a layer hidden and
/// shown again still counts): the guard of the once-only adoption of a device's old hide switches.
pub fn any_switch_set(doc: &Document) -> bool {
    [
        (Kind::Layer, Field::LayerHidden),
        (Kind::Trip, Field::TripHidden),
        (Kind::TripLayer, Field::TripLayerHidden),
    ]
    .iter()
    .any(|&(kind, field)| {
        doc.stored_ids_of(kind)
            .into_iter()
            .any(|id| doc.any_entity(id).is_some_and(|e| e.stamp(field).is_some()))
    })
}

/// True when thing `id` shows: its layer, its trip and its trip on that layer all shown (a thing on no layer shows).
pub fn shows(doc: &Document, id: Id) -> bool {
    bearing(doc, id).iter().all(|(hidden, _)| !hidden)
}

/// True when thing `id` is locked: its layer, its trip or its trip on that layer locked.
pub fn locked(doc: &Document, id: Id) -> bool {
    bearing(doc, id).iter().any(|(_, lock)| *lock)
}
