//! The layer list (derived, never stored): every layer with at least one live thing on it, and what each layer is.

use crate::{default_layer_id, effective_layer, kind, kind_of, kinds};
use cave_doc::{Document, Entity, Field, Kind};
use cave_id::Id;
use cave_style::{
    Case, DEFAULT, Font, KindLook, Overrides, PartLook, Rgb, default_look, family_key,
    preset_or_default, symbol_ink, symbol_look,
};
use std::collections::BTreeMap;

/// The kinds of entity that are on a layer.
const THING_KINDS: [Kind; 9] = [
    Kind::Feature,
    Kind::Symbol,
    Kind::Text,
    Kind::Station,
    Kind::Shot,
    Kind::Scan,
    Kind::ScanTrim,
    Kind::Photo,
    Kind::VoiceNote,
];

/// Every live thing that is on a layer, in kind then id order.
pub(crate) fn things(doc: &Document) -> impl Iterator<Item = Id> + '_ {
    THING_KINDS.iter().flat_map(|k| doc.ids_of(*k))
}

/// What a layer id names.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Target {
    /// A live layer of your own.
    Own,
    /// The default layer of this kind (a catalogue key, or a key the catalogue does not know that a thing in the cave
    /// has).
    Default(String),
}

/// What layer `layer` is: a live layer of your own, the default layer of a catalogue kind, or the default layer of a
/// kind some thing in the cave has; `None` for anything else (a deleted own layer, an id that is not a layer).
pub fn target(doc: &Document, layer: Id) -> Option<Target> {
    // a removed own layer's random id matches no kind below, so it is no layer any more
    if let Some(e) = doc.entity(layer) {
        if e.kind() != Kind::Layer {
            return None;
        }
        if e.flag(Field::LayerOwn) {
            return Some(Target::Own);
        }
    }
    if let Some(k) = kinds()
        .into_iter()
        .find(|k| default_layer_id(&k.key) == layer)
    {
        return Some(Target::Default(k.key));
    }
    things(doc)
        .filter_map(|id| kind_of(doc, id))
        .find(|k| default_layer_id(k) == layer)
        .map(Target::Default)
}

/// One row of the layer list.
#[derive(Clone, Debug, PartialEq)]
pub struct LayerRow {
    /// The layer's id ([`default_layer_id`] for a default layer).
    pub id: Id,
    /// The name people see: a name given to it, else (default layers) the catalogue's name, else the kind's key.
    pub name: String,
    /// The kind key of a default layer; `None` for a layer of your own.
    pub kind: Option<String>,
    /// True for a layer of your own.
    pub own: bool,
    /// How many live things are on it.
    pub count: usize,
    /// Shown (Show on).
    pub show: bool,
    /// Locked.
    pub lock: bool,
    /// Printed and exported with sheets (Plot on).
    pub plot: bool,
    /// The layer's description.
    pub note: String,
    /// The groups it is filed in (see [`crate::layer_groups`]).
    pub groups: Vec<Id>,
    /// Its look, resolved for display (`None` for media layers, which have none).
    pub look: Option<KindLook>,
}

/// Show, Lock and Plot of `layer` as stored (shown, unlocked and plotted when it has no entity).
pub(crate) fn switches(doc: &Document, layer: Id) -> (bool, bool, bool) {
    doc.entity(layer)
        .filter(|e| e.kind() == Kind::Layer)
        .map_or((true, false, true), |e| {
            (
                !e.flag(Field::LayerHidden),
                e.flag(Field::LayerLocked),
                !e.flag(Field::LayerNoPlot),
            )
        })
}

fn switch(text: Option<&String>) -> Option<bool> {
    match text.map(|t| t.trim()) {
        Some("1") => Some(true),
        Some("0") => Some(false),
        _ => None,
    }
}

fn num(text: Option<&String>) -> Option<f64> {
    text.and_then(|t| t.trim().parse::<f64>().ok())
        .filter(|n| n.is_finite())
}

/// A layer of your own's look as stored: its fields and its `LayerLook` map.
fn own_parts(e: &Entity) -> PartLook {
    let m = e.map(Field::LayerLook);
    let lt = e.text(Field::LayerLinetype);
    PartLook {
        color: Rgb::parse(&e.text(Field::LayerColor)),
        weight_mm: e.number(Field::LayerWeight),
        opacity: e.number(Field::LayerOpacity),
        linetype: (!lt.is_empty()).then_some(lt),
        mask: switch(m.get("mask")),
        mask_scale: num(m.get("maskscale")),
        font: m.get("font").and_then(|f| Font::from_name(f)),
        italic: switch(m.get("italic")),
        case: m.get("case").and_then(|c| Case::from_name(c)),
        spacing_em: num(m.get("spacing")),
        size_pt: num(m.get("size")),
        taper_mm: num(m.get("taper")),
    }
}

/// The look of layer `layer` for display: a default layer's kind look under the cave's preset and Map Style, a layer
/// of your own's fields over the plain look; `None` for media layers and for ids that are no layer. The full order
/// (object, viewframe, layer) is resolved elsewhere.
pub fn layer_look(doc: &Document, layer: Id) -> Option<KindLook> {
    let t = target(doc, layer)?;
    look_of(doc, layer, &t, &cave_draw::map_style(doc))
}

pub(crate) fn look_of(doc: &Document, layer: Id, t: &Target, o: &Overrides) -> Option<KindLook> {
    let p = preset_or_default(&o.preset);
    match t {
        Target::Own => {
            let e = doc.entity(layer)?;
            let base = p.kind_look(DEFAULT.key, default_look(&DEFAULT), DEFAULT.ink);
            let mine = Overrides {
                kinds: BTreeMap::from([(String::new(), own_parts(e))]),
                ..Overrides::default()
            };
            Some(mine.apply("", base))
        }
        Target::Default(k) => {
            if kind(k).is_some_and(|c| !c.has_look) {
                return None;
            }
            if let Some(fam) = cave_symbols::categories()
                .into_iter()
                .find(|f| family_key(f) == *k)
            {
                let base = symbol_look(fam);
                return Some(o.apply(k, p.look(base, symbol_ink(fam))));
            }
            let s = cave_style::style(k);
            Some(o.apply(k, p.kind_look(k, default_look(s), s.ink)))
        }
    }
}

/// Where a layer sorts: catalogue kinds in catalogue order, then kinds the catalogue does not know by key, then layers
/// of your own by name.
pub(crate) fn order(t: &Target, name: &str) -> (usize, String) {
    let all = kinds();
    match t {
        Target::Default(k) => match all.iter().position(|c| c.key == *k) {
            Some(i) => (i, String::new()),
            None => (all.len(), k.clone()),
        },
        Target::Own => (all.len() + 1, name.to_lowercase()),
    }
}

/// The name people see for a layer (see [`LayerRow::name`]).
pub(crate) fn name_of(doc: &Document, layer: Id, t: &Target) -> String {
    let given = doc
        .entity(layer)
        .map(|e| e.text(Field::LayerName))
        .unwrap_or_default();
    if !given.trim().is_empty() {
        return given;
    }
    match t {
        Target::Default(k) => kind(k).map_or_else(|| k.clone(), |c| c.name),
        Target::Own => String::new(),
    }
}

/// Every layer with at least one live thing on it, with how many, in list order (see the module docs of
/// [`crate::catalogue`] for the default groups).
pub fn list(doc: &Document) -> Vec<LayerRow> {
    let mut used: BTreeMap<Id, (usize, Option<String>)> = BTreeMap::new();
    for id in things(doc) {
        let Some(layer) = effective_layer(doc, id) else {
            continue;
        };
        let entry = used.entry(layer).or_insert((0, None));
        entry.0 += 1;
        if entry.1.is_none() && layer == default_layer_id(&kind_of(doc, id).unwrap_or_default()) {
            entry.1 = kind_of(doc, id);
        }
    }
    let o = cave_draw::map_style(doc);
    let mut rows: Vec<((usize, String), LayerRow)> = used
        .into_iter()
        .map(|(id, (count, k))| {
            let t = match k {
                Some(k) => Target::Default(k),
                None => Target::Own,
            };
            let (show, lock, plot) = switches(doc, id);
            let name = name_of(doc, id, &t);
            let row = LayerRow {
                id,
                kind: match &t {
                    Target::Default(k) => Some(k.clone()),
                    Target::Own => None,
                },
                own: t == Target::Own,
                count,
                show,
                lock,
                plot,
                note: doc
                    .entity(id)
                    .map(|e| e.text(Field::LayerNote))
                    .unwrap_or_default(),
                groups: crate::groups::groups_of(doc, id, &t),
                look: look_of(doc, id, &t, &o),
                name: name.clone(),
            };
            (order(&t, &name), row)
        })
        .collect();
    rows.sort_by(|a, b| a.0.cmp(&b.0).then(a.1.id.cmp(&b.1.id)));
    rows.into_iter().map(|(_, r)| r).collect()
}
