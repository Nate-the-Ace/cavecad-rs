//! What a sheet's viewframes ask of layers (spec "Viewframe overrides"): which layers an older sheet's hidden kinds
//! stand for, which layers each of a frame's Shows buttons switches, which things a frame's trip overrides hide, and
//! which things are left out when a sheet is printed (Plot off).
//!
//! - **Old `hidden` kinds** ([`layers_from_hidden`]): a frame saved before layers lists the kinds it does not show
//!   (`wall`, `passage-wall`, `sym-stalactite`, ...). Each stands for its kind's default layer in the frame's view (a
//!   point symbol for its family's, `symfam-<family>`), read as VP Show off. A section cell's own switches ([`CELL_KEYS`]) are not kinds.
//! - **Shows families** ([`frame_families`]): the eight buttons a viewframe has always had, each now switching VP Show
//!   on the default layers of its kinds in the frame's view (a plan frame or an inset: plan layers; a profile frame:
//!   profile layers; a section cell: section layers). The same table the web used (`familyKinds`), kept here so both
//!   sides agree.
//! - **Plot** ([`no_plot`]): a layer, trip or trip on a layer with Plot off is drawn in a sheet's preview and left out
//!   when the sheet is printed.

use crate::catalogue;
use crate::effective::{kind_and_layer, symbol_key, type_kind};
use crate::list::{switches, things};
use crate::plane::{Plane, kind_plane, plane_kind, split_kind};
use crate::{default_layer_id, layer_entity, trip_layer_id, trip_of};
use cave_doc::{Document, Field, Kind};
use cave_id::Id;
use std::collections::{BTreeMap, BTreeSet};

/// A section cell's own switches in a frame's `hidden` (LRUD ticks, station mark, label, border): not kinds, so never
/// read as layers.
pub const CELL_KEYS: [&str; 4] = ["lrud", "mark", "label", "border"];

/// The default layers an older frame's hidden kinds stand for in a frame showing view `plane`, in order, each once: a
/// kind's default layer of that view (a drawn kind's; a survey kind's one shared layer), a point symbol's family
/// layer. [`CELL_KEYS`] and empty keys stand for none.
pub fn layers_from_hidden(hidden: &[String], plane: Plane) -> Vec<Id> {
    let mut out = Vec::new();
    for k in hidden {
        let k = k.trim();
        if k.is_empty() || CELL_KEYS.contains(&k) {
            continue;
        }
        let id = default_layer_id(&in_plane(&type_kind(k), plane));
        if !out.contains(&id) {
            out.push(id);
        }
    }
    out
}

/// Kind `kind` as drawn in view `plane`: a drawn kind behind its view's prefix (`profile|wall`), a survey or media
/// kind as it is (one shared layer).
fn in_plane(kind: &str, plane: Plane) -> String {
    match kind_plane(kind) {
        Some(_) => plane_kind(plane, split_kind(kind).1),
        None => kind.to_string(),
    }
}

/// The Shows families of a viewframe showing view `plane` (plan frames and insets: plan; a profile frame: profile; a
/// section cell: section), by key (`walls`, `centreline`, each `cave_style::TOOL_GROUPS` name, `symbols`, `other`),
/// each with the default layers it switches: the survey walls (Profile walls from survey in a profile frame, Passage
/// walls from survey in any other), the centreline, and that view's layers of a Draw-tab family's kinds, of every
/// symbol family (and any symbol kind the cave holds there that the catalogue lacks), and of every other drawn kind
/// (areas, Other, and any kind the cave holds there that no family names).
pub fn frame_families(doc: &Document, plane: Plane) -> Vec<(String, Vec<Id>)> {
    let walls = match plane {
        Plane::Profile => "profile-wall",
        _ => "passage-wall",
    };
    let mut named: BTreeSet<String> = [walls, "centerline"]
        .iter()
        .map(|s| s.to_string())
        .collect();
    let mut out = vec![
        ("walls".to_string(), vec![default_layer_id(walls)]),
        (
            "centreline".to_string(),
            vec![default_layer_id("centerline")],
        ),
    ];
    for (name, tools) in cave_style::TOOL_GROUPS {
        let mut ids = Vec::new();
        for t in tools.iter() {
            let k = in_plane(&type_kind(t), plane);
            named.insert(k.clone());
            let id = default_layer_id(&k);
            if !ids.contains(&id) {
                ids.push(id);
            }
        }
        out.push((name.to_string(), ids));
    }
    // kinds the cave holds in this view that the catalogue does not know (an unknown symbol or line type)
    let mut unknown: BTreeSet<String> = BTreeSet::new();
    for id in things(doc) {
        if let Some((k, _)) = kind_and_layer(doc, id)
            && catalogue::kind_ref(&k).is_none()
            && kind_plane(&k) == Some(plane)
        {
            unknown.insert(k);
        }
    }
    let is_symbol = |k: &str| {
        let k = split_kind(k).1;
        k.starts_with("symfam-") || cave_symbols::is_symbol_key(k)
    };
    let mut symbols: Vec<Id> = catalogue::all()
        .iter()
        .filter(|k| k.plane == Some(plane) && is_symbol(&k.key))
        .map(|k| default_layer_id(&k.key))
        .collect();
    symbols.extend(
        unknown
            .iter()
            .filter(|k| is_symbol(k))
            .map(|k| default_layer_id(k)),
    );
    out.push(("symbols".to_string(), symbols));
    let mut other: Vec<Id> = catalogue::all()
        .iter()
        .filter(|k| {
            k.movable && k.plane == Some(plane) && !named.contains(&k.key) && !is_symbol(&k.key)
        })
        .map(|k| default_layer_id(&k.key))
        .collect();
    other.extend(
        unknown
            .iter()
            .filter(|k| !named.contains(*k) && !is_symbol(k))
            .map(|k| default_layer_id(k)),
    );
    out.push(("other".to_string(), other));
    out
}

/// The things a frame's trip overrides hide: each thing whose trip is `false` in `trips`, or whose trip on its layer
/// (`<trip>|<layer>`, ids as text) is. Empty when nothing is `false`.
pub fn frame_hides(doc: &Document, trips: &BTreeMap<String, bool>) -> Vec<Id> {
    if trips.values().all(|v| *v) {
        return Vec::new();
    }
    let mut out = Vec::new();
    for id in things(doc) {
        let Some(trip) = trip_of(doc, id) else {
            continue;
        };
        let t = trip.to_string();
        let off = |key: &str| trips.get(key) == Some(&false);
        if off(&t) {
            out.push(id);
            continue;
        }
        if let Some((_, layer)) = kind_and_layer(doc, id)
            && off(&format!("{t}|{layer}"))
        {
            out.push(id);
        }
    }
    out
}

/// The trips whose survey walls of kind `kind` (`passage-wall` in plan, `profile-wall` in a profile) a frame's trip
/// overrides leave out: a trip that is `false` in `trips`, or whose trip on that kind's layer (`<trip>|<layer>`) is.
/// Survey walls (and a sheet's passage floor) have no id of their own and follow trips only through their legs
/// (cave-scene's rule), so a sheet builds them again with these trips left out. Keys that are not ids are skipped.
pub fn frame_survey_drops(trips: &BTreeMap<String, bool>, kind: &str) -> Vec<Id> {
    let walls = default_layer_id(kind);
    let mut out: Vec<Id> = Vec::new();
    for (k, v) in trips {
        if *v {
            continue;
        }
        let trip = match k.split_once('|') {
            None => k.parse::<Id>().ok(),
            Some((t, l)) => match (t.parse::<Id>(), l.parse::<Id>()) {
                (Ok(t), Ok(l)) if l == walls => Some(t),
                _ => None,
            },
        };
        if let Some(t) = trip
            && !out.contains(&t)
        {
            out.push(t);
        }
    }
    out
}

/// What a printed sheet leaves out: layers with Plot off, and every thing that does not plot (its layer, its trip or
/// its trip on that layer with Plot off).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct NoPlot {
    /// Layers with Plot off (a drawing the survey makes with no entity of its own is judged by its kind's layer).
    pub layers: Vec<Id>,
    /// Things that do not plot.
    pub things: Vec<Id>,
    /// Trips whose survey walls in plan do not plot: the trip, or the trip on the Passage walls layer, has Plot off
    /// (see [`frame_survey_drops`]: a printed sheet builds the survey walls again without them).
    pub survey_trips: Vec<Id>,
    /// Trips whose profile walls (ceiling and floor) do not plot: the trip, or the trip on the Profile walls layer,
    /// has Plot off.
    pub profile_trips: Vec<Id>,
}

/// The trips whose survey walls of kind `kind` do not plot: the trip, or the trip on that kind's layer, has Plot off.
fn survey_no_plot(doc: &Document, kind: &str) -> Vec<Id> {
    let walls = default_layer_id(kind);
    doc.ids_of(Kind::Trip)
        .into_iter()
        .filter(|t| {
            doc.entity(*t).is_some_and(|e| e.flag(Field::TripNoPlot))
                || doc
                    .any_entity(trip_layer_id(*t, walls))
                    .is_some_and(|e| e.kind() == Kind::TripLayer && e.flag(Field::TripLayerNoPlot))
        })
        .collect()
}

/// True when thing `id` plots: its layer, its trip and its trip on that layer all have Plot on (a thing on no layer
/// plots).
pub fn plots(doc: &Document, id: Id) -> bool {
    let Some((_, layer)) = kind_and_layer(doc, id) else {
        return true;
    };
    if !switches(doc, layer).2 {
        return false;
    }
    let Some(trip) = trip_of(doc, id) else {
        return true;
    };
    if doc
        .entity(trip)
        .is_some_and(|t| t.kind() == Kind::Trip && t.flag(Field::TripNoPlot))
    {
        return false;
    }
    !doc.any_entity(trip_layer_id(trip, layer))
        .is_some_and(|e| e.kind() == Kind::TripLayer && e.flag(Field::TripLayerNoPlot))
}

/// Every layer with Plot off and every thing that does not plot ([`plots`]). Reads the cave's things only when some
/// layer, trip or trip on a layer has Plot off.
pub fn no_plot(doc: &Document) -> NoPlot {
    let layers: Vec<Id> = doc
        .stored_ids_of(Kind::Layer)
        .into_iter()
        .filter(|id| {
            layer_entity(doc, *id).is_some_and(|e| {
                e.flag(Field::LayerNoPlot) && (e.is_live() || !e.flag(Field::LayerOwn))
            })
        })
        .collect();
    let trips = doc
        .ids_of(Kind::Trip)
        .into_iter()
        .any(|t| doc.entity(t).is_some_and(|e| e.flag(Field::TripNoPlot)));
    let trip_layers = doc.stored_ids_of(Kind::TripLayer).into_iter().any(|t| {
        doc.any_entity(t)
            .is_some_and(|e| e.flag(Field::TripLayerNoPlot))
    });
    let things = if layers.is_empty() && !trips && !trip_layers {
        Vec::new()
    } else {
        things(doc).filter(|id| !plots(doc, *id)).collect()
    };
    let (survey_trips, profile_trips) = if trips || trip_layers {
        (
            survey_no_plot(doc, "passage-wall"),
            survey_no_plot(doc, "profile-wall"),
        )
    } else {
        (Vec::new(), Vec::new())
    };
    NoPlot {
        layers,
        things,
        survey_trips,
        profile_trips,
    }
}

/// Each drawn type key the web may meet (a catalogue symbol's key, and every type a drawn thing in the cave carries)
/// whose default layer is another kind's, with that kind: `sym-stalactite` → `symfam-formations`. The web finds a
/// thing's default layer from its type through this.
pub fn kind_members(doc: &Document) -> BTreeMap<String, String> {
    let mut out = BTreeMap::new();
    let mut add = |ty: String| {
        let k = type_kind(&ty);
        if !ty.is_empty() && k != ty {
            out.insert(ty, k);
        }
    };
    for s in cave_symbols::catalogue() {
        add(s.key.clone());
    }
    for id in doc.ids_of(Kind::Feature) {
        if let Some(e) = doc.entity(id) {
            add(e.text(Field::FeatureType).trim().to_string());
        }
    }
    for id in doc.ids_of(Kind::Symbol) {
        if let Some(e) = doc.entity(id) {
            add(symbol_key(&e.text(Field::SymbolName)));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_frame_drops_survey_walls_of_hidden_trips_and_trips_hidden_on_the_walls_layer() {
        let (t1, t2, t3) = (
            Id::from_name("t1"),
            Id::from_name("t2"),
            Id::from_name("t3"),
        );
        let walls = default_layer_id("passage-wall");
        let centre = default_layer_id("centerline");
        let mut m = BTreeMap::new();
        m.insert(t1.to_string(), false);
        m.insert(format!("{t2}|{walls}"), false);
        m.insert(format!("{t3}|{centre}"), false);
        m.insert("junk".to_string(), false);
        let d = frame_survey_drops(&m, "passage-wall");
        assert_eq!(d.len(), 2);
        assert!(
            d.contains(&t1) && d.contains(&t2),
            "a trip hidden on another layer keeps its walls"
        );
        m.insert(t1.to_string(), true);
        assert_eq!(frame_survey_drops(&m, "passage-wall"), vec![t2]);
        assert!(
            frame_survey_drops(&m, "profile-wall").is_empty(),
            "the plan walls' layer is not the profile's"
        );
    }
}
