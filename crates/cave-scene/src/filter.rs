//! What the canvas shows: the layers and trips stored in the cave (`cave_layers`), read once per build.
//!
//! [`ViewFilter::from_doc`] collects every hidden and locked layer, trip and trip-on-layer pair from the cave; each
//! scene builder then asks, per thing, whether its layer and trip show ([`ViewFilter::thing_shown`]) or, for a drawing
//! the survey makes with no entity of its own (LRUD, survey walls, labels, closures), whether that kind's default
//! layer shows ([`ViewFilter::type_shown`]). Locked things still draw; the scene marks them so picking skips them.
//! The doors build the filter from the cave and merge in the viewer's passed `hidden_trips`
//! ([`ViewFilter::from_doc_with`]): a transient, never-stored trip filter (the survey timeline). An older viewer's
//! `hidden_types` are read but no longer used (Show is the cave's layers).
//!
//! - **One thing, one layer.** A shot is judged on its own layer alone: a leg on Centreline, a splay on its kind's
//!   layer (`cave_layers::splay_kind`: Splays, Sweeps, Feature / Ridge / Generic splays). Closure and tie legs are
//!   roles the solved survey gives a leg (the cave cannot tell them without solving), so they are judged on the
//!   Closures or Ties layer and their trip ([`ViewFilter::shot_shown`]).
//! - **Derived drawings follow trip hides only through their legs.** LRUD, survey walls, labels and closure notes
//!   are judged on their kind's layer by [`ViewFilter::type_shown`], which looks at no trip; a hidden trip takes them
//!   away because its legs and splays are left out before they are built.
//! - **Hiding a layer hides drawings only; the 3D passage and void keep their shape** (Nathan, 2026-12-23). What
//!   shapes the passage tube, the Smooth passage and the cave void (legs, splays, LRUD and the walls drawn on cross
//!   sections) follows trips alone ([`ViewFilter::trips_only`]): a trip's own Show and an older viewer's trip hides,
//!   never a layer or a trip on one layer.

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
        // A default layer's settings are only ever set at its derived id (never created), so they count whether or
        // not the entity is live; a layer of your own counts only while it is live (a removed one is no layer).
        for id in doc.stored_ids_of(Kind::Layer) {
            let Some(e) = doc.any_entity(id) else {
                continue;
            };
            if e.flag(Field::LayerOwn) && !e.is_live() {
                continue;
            }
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
        // A trip on a layer is only ever set, never created: read whether or not it is live.
        for id in doc.stored_ids_of(Kind::TripLayer) {
            let Some(e) = doc.any_entity(id) else {
                continue;
            };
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

    /// [`Self::from_doc`] with the viewer's passed filter merged in: its `hidden_trips` are added to the cave's own
    /// hidden trips (a view-only trip filter, never stored); its `hidden_types` are ignored.
    pub fn from_doc_with(doc: &Document, passed: &ViewFilter) -> ViewFilter {
        let mut f = ViewFilter::from_doc(doc);
        f.hidden_trips.extend(
            passed
                .hidden_trips
                .iter()
                .map(|t| t.trim().to_string())
                .filter(|t| !t.is_empty()),
        );
        f
    }

    /// The viewer's filter JSON (`{"hidden_trips": [...]}`) read leniently: anything unreadable is no filter.
    pub fn from_json(json: &str) -> ViewFilter {
        serde_json::from_str(json).unwrap_or_default()
    }

    /// The part of this filter that may shape the 3D passage and the cave void: the hidden trips alone (a trip's own
    /// Show, an older viewer's trip hides). No layer, trip-on-layer or lock (see the module docs).
    pub fn trips_only(&self) -> ViewFilter {
        ViewFilter {
            hidden_trips: self.hidden_trips.clone(),
            ..ViewFilter::default()
        }
    }

    /// True if shot `shot`, drawn as palette type `key`, shows. A closure or tie leg (`closure`, `tie`) is judged on
    /// that role's layer and its trip ([`Self::key_shown`]); any other leg or splay on its own layer, trip and trip on
    /// that layer ([`Self::thing_shown`]: Centreline, or the splay's kind's layer), and an older viewer's hide of
    /// `key`.
    pub fn shot_shown(&self, doc: &Document, shot: Id, key: &str) -> bool {
        if self.is_empty() {
            return true;
        }
        if is_role(key) {
            return self.key_shown(key, shot_trip(doc, shot));
        }
        !self.hidden_types.contains(key) && self.thing_shown(doc, shot)
    }

    /// True if shot `shot`, drawn as palette type `key`, is locked (judged as [`Self::shot_shown`] judges Show).
    pub fn shot_locked(&self, doc: &Document, shot: Id, key: &str) -> bool {
        if self.nothing_locked() {
            return false;
        }
        if is_role(key) {
            return self.key_locked(key, shot_trip(doc, shot));
        }
        self.thing_locked(doc, shot)
    }

    /// True if layer `layer` has Show on.
    pub fn layer_shown(&self, layer: Id) -> bool {
        !self.hidden_layers.contains(&layer)
    }

    /// True if a drawing of palette type `key` with no trip shows: its kind's default layer is shown (and an older
    /// viewer did not hide the type). For a drawing the survey derives (LRUD, survey walls, labels, closure notes) no
    /// trip is looked at: a hidden trip takes it away only by leaving its legs out of what it is built from.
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

/// A leg role the solved survey gives (`closure`, `tie`): judged on that role's layer, never on the shot's own.
fn is_role(key: &str) -> bool {
    matches!(key, "closure" | "tie")
}

fn shot_trip(doc: &Document, shot: Id) -> Option<Id> {
    doc.entity(shot).and_then(|e| e.reference(Field::ShotTrip))
}

/// A trip the filter can hide.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct TripInfo {
    /// The trip's id as text (what [`ViewFilter::hidden_trips`] holds).
    pub id: String,
    /// Its name.
    pub name: String,
}
