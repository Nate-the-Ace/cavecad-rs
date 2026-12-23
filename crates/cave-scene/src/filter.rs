//! What the canvas shows: the layers and trips stored in the cave (`cave_layers`), read once per build.
//!
//! [`ViewFilter::from_doc`] collects every hidden and locked layer, trip and trip-on-layer pair from the cave; each
//! scene builder then asks, per thing, whether its layer and trip show ([`ViewFilter::thing_shown`]) or, for a drawing
//! the survey makes with no entity of its own (LRUD, survey walls, labels, closures), whether that kind's default
//! layer shows ([`ViewFilter::type_shown`]). Locked things still draw; the scene marks them so picking skips them.
//! The old view-only fields (`hidden_types`, `hidden_trips`) are still read from JSON an older viewer sends, but the
//! engine's doors build the filter from the cave.

use cave_doc::{Document, Field, Kind};
use cave_id::Id;
use cave_layers::{default_layer_id, effective_layer, trip_of};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

/// What is hidden and locked. The default hides and locks nothing.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
pub struct ViewFilter {
    /// Palette keys (`wall`, `splay`, ...) hidden by an older viewer (read for compatibility).
    #[serde(default)]
    pub hidden_types: BTreeSet<String>,
    /// Trips (ids as text) that are hidden: the cave's hidden trips, or an older viewer's.
    #[serde(default)]
    pub hidden_trips: BTreeSet<String>,
    /// Layers with Show off.
    #[serde(skip)]
    pub hidden_layers: BTreeSet<Id>,
    /// Layers with Lock on.
    #[serde(skip)]
    pub locked_layers: BTreeSet<Id>,
    /// Trips with Lock on.
    #[serde(skip)]
    pub locked_trips: BTreeSet<Id>,
    /// (trip, layer) pairs with Show off: that trip's things on that layer are hidden.
    #[serde(skip)]
    pub hidden_trip_layers: BTreeSet<(Id, Id)>,
    /// (trip, layer) pairs with Lock on.
    #[serde(skip)]
    pub locked_trip_layers: BTreeSet<(Id, Id)>,
}

impl ViewFilter {
    /// The filter the cave's own layers and trips make: every layer, trip and trip-on-layer with Show off or Lock on.
    /// One pass over the cave's layer, trip and trip-layer entities.
    pub fn from_doc(doc: &Document) -> ViewFilter {
        let mut f = ViewFilter::default();
        for id in doc.ids_of(Kind::Layer) {
            let Some(e) = doc.entity(id) else { continue };
            if e.flag(Field::LayerHidden) {
                f.hidden_layers.insert(id);
            }
            if e.flag(Field::LayerLocked) {
                f.locked_layers.insert(id);
            }
        }
        for id in doc.ids_of(Kind::Trip) {
            let Some(e) = doc.entity(id) else { continue };
            if e.flag(Field::TripHidden) {
                f.hidden_trips.insert(id.to_string());
            }
            if e.flag(Field::TripLocked) {
                f.locked_trips.insert(id);
            }
        }
        for id in doc.ids_of(Kind::TripLayer) {
            let Some(e) = doc.entity(id) else { continue };
            let (Some(trip), Some(layer)) = (
                e.reference(Field::TripLayerTrip),
                e.reference(Field::TripLayerLayer),
            ) else {
                continue;
            };
            if e.flag(Field::TripLayerHidden) {
                f.hidden_trip_layers.insert((trip, layer));
            }
            if e.flag(Field::TripLayerLocked) {
                f.locked_trip_layers.insert((trip, layer));
            }
        }
        f
    }

    /// True if layer `layer` has Show on.
    pub fn layer_shown(&self, layer: Id) -> bool {
        !self.hidden_layers.contains(&layer)
    }

    /// True if a drawing of palette type `key` with no trip shows: its kind's default layer is shown (and an older
    /// viewer did not hide the type).
    pub fn type_shown(&self, key: &str) -> bool {
        !self.hidden_types.contains(key)
            && (self.hidden_layers.is_empty() || self.layer_shown(default_layer_id(key)))
    }

    /// True if things from `trip` are shown. Things with no trip are always shown.
    pub fn trip_shown(&self, trip: Option<Id>) -> bool {
        trip.is_none_or(|t| {
            self.hidden_trips.is_empty() || !self.hidden_trips.contains(&t.to_string())
        })
    }

    /// True if a thing on `layer` from `trip` shows: the layer, the trip and the trip on that layer all shown.
    pub fn shows_on(&self, layer: Id, trip: Option<Id>) -> bool {
        self.layer_shown(layer)
            && self.trip_shown(trip)
            && trip.is_none_or(|t| !self.hidden_trip_layers.contains(&(t, layer)))
    }

    /// True if a thing on `layer` from `trip` is locked: the layer, the trip or the trip on that layer locked.
    pub fn locked_on(&self, layer: Id, trip: Option<Id>) -> bool {
        self.locked_layers.contains(&layer)
            || trip.is_some_and(|t| {
                self.locked_trips.contains(&t) || self.locked_trip_layers.contains(&(t, layer))
            })
    }

    /// True if a drawing of palette type `key` from `trip` shows (a leg drawn as `closure`, a splay drawn as
    /// `sweep`, ...): judged on that type's default layer.
    pub fn key_shown(&self, key: &str, trip: Option<Id>) -> bool {
        if self.hidden_types.contains(key) {
            return false;
        }
        if self.is_empty() {
            return true;
        }
        self.shows_on(default_layer_id(key), trip)
    }

    /// True if a drawing of palette type `key` from `trip` is locked.
    pub fn key_locked(&self, key: &str, trip: Option<Id>) -> bool {
        !self.nothing_locked() && self.locked_on(default_layer_id(key), trip)
    }

    /// True if thing `id` (a drawn line, symbol or words, a station, a shot, a scan, a photo, ...) shows: its
    /// effective layer, its trip and its trip on that layer all shown, as `cave_layers::shows` says. A thing on no
    /// layer shows. (An older viewer's `hidden_types` are judged by palette type in [`Self::key_shown`] only.)
    pub fn thing_shown(&self, doc: &Document, id: Id) -> bool {
        if self.is_empty() {
            return true;
        }
        match effective_layer(doc, id) {
            Some(layer) => self.shows_on(layer, trip_of(doc, id)),
            None => true,
        }
    }

    /// True if thing `id` is locked: its layer, its trip or its trip on that layer locked (`cave_layers::locked`).
    pub fn thing_locked(&self, doc: &Document, id: Id) -> bool {
        if self.nothing_locked() {
            return false;
        }
        effective_layer(doc, id).is_some_and(|layer| self.locked_on(layer, trip_of(doc, id)))
    }

    /// True if nothing is hidden.
    pub fn is_empty(&self) -> bool {
        self.hidden_types.is_empty()
            && self.hidden_trips.is_empty()
            && self.hidden_layers.is_empty()
            && self.hidden_trip_layers.is_empty()
    }

    /// True if nothing is locked.
    pub fn nothing_locked(&self) -> bool {
        self.locked_layers.is_empty()
            && self.locked_trips.is_empty()
            && self.locked_trip_layers.is_empty()
    }
}

/// A trip the filter can hide.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct TripInfo {
    /// The trip's id as text (what [`ViewFilter::hidden_trips`] holds).
    pub id: String,
    /// Its name.
    pub name: String,
}
