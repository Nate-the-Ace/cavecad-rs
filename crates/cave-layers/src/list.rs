//! The layer list (derived, never stored): every layer with at least one live thing on it, and what each layer is.

use crate::catalogue;
use crate::effective::{kind_and_layer, type_kind};
use crate::plane::{Plane, full_name, kind_plane, own_plane, split_kind};
use crate::{default_layer_id, kind_of, layer_entity};
use cave_doc::{Document, Entity, Field, Kind};
use cave_id::Id;
use cave_style::{
    Case, DEFAULT, Font, KindLook, Overrides, PartLook, Rgb, default_look, family_key,
    preset_or_default, symbol_ink, symbol_look,
};
use std::collections::{BTreeMap, BTreeSet};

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
    THING_KINDS
        .iter()
        .flat_map(|k| doc.ids_of(*k))
        .filter(|id| {
            // a scan's matches, fits and looks are kept as trims with a marked view (`match|map`): not things of their own
            doc.entity(*id).is_none_or(|e| {
                e.kind() != Kind::ScanTrim || !e.text(Field::ScanTrimView).contains('|')
            })
        })
}

/// Every live thing on layer `layer` (drawn things, survey and media), in kind order: what Select objects on layer
/// picks.
pub fn things_on(doc: &Document, layer: Id) -> Vec<Id> {
    things(doc)
        .filter(|id| kind_and_layer(doc, *id).is_some_and(|(_, l)| l == layer))
        .collect()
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
    if let Some(e) = doc.any_entity(layer) {
        if e.kind() != Kind::Layer {
            return None;
        }
        if e.flag(Field::LayerOwn) {
            // a removed own layer's random id names no kind, so it is no layer any more
            return e.is_live().then_some(Target::Own);
        }
    }
    if let Some(k) = catalogue::by_layer(layer) {
        return Some(Target::Default(k.key.clone()));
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
    /// The name people see inside its view's group: a name given to it, else (default layers) the catalogue's name,
    /// else the kind's key (`Wall`).
    pub name: String,
    /// The name people see everywhere else (pickers, menus, the Layer setting, legends): the view and the name for a
    /// default drawn layer (`Profile wall`), the name as given for a layer of your own and for survey and media layers
    /// ([`full_of`]).
    pub full: String,
    /// The view its things are drawn in; `None` for a survey or media layer (shared by every view).
    pub plane: Option<Plane>,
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
    /// The kinds of the live things on it ([`crate::kind_of`]), each once, in order: what its look parts apply to.
    pub kinds: Vec<String>,
}

/// Show, Lock and Plot of `layer` as stored (shown, unlocked and plotted when it has no entity).
pub(crate) fn switches(doc: &Document, layer: Id) -> (bool, bool, bool) {
    layer_entity(doc, layer).map_or((true, false, true), |e| {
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

/// A layer of your own's look as stored: one field per part (a part kept only in the old `LayerLook` map, from before
/// those fields, is read from there).
fn own_parts(e: &Entity) -> PartLook {
    let m = e.map(Field::LayerLook);
    let text = |field: Field, part: &str| {
        let t = e.text(field);
        if t.trim().is_empty() {
            m.get(part).cloned()
        } else {
            Some(t)
        }
    };
    let number = |field: Field, part: &str| {
        e.number(field)
            .filter(|n| n.is_finite())
            .or_else(|| num(m.get(part)))
    };
    let lt = e.text(Field::LayerLinetype);
    PartLook {
        color: Rgb::parse(&e.text(Field::LayerColor)),
        weight_mm: e.number(Field::LayerWeight),
        opacity: e.number(Field::LayerOpacity),
        linetype: (!lt.is_empty()).then_some(lt),
        mask: switch(text(Field::LayerMask, "mask").as_ref()),
        mask_scale: number(Field::LayerMaskScale, "maskscale"),
        font: text(Field::LayerFont, "font").and_then(|f| Font::from_name(&f)),
        italic: switch(text(Field::LayerItalic, "italic").as_ref()),
        case: text(Field::LayerCase, "case").and_then(|c| Case::from_name(&c)),
        spacing_em: number(Field::LayerSpacing, "spacing"),
        size_pt: number(Field::LayerSize, "size"),
        taper_mm: number(Field::LayerTaper, "taper"),
    }
}

/// The look parts set on a drawn default layer (one field per part, as a layer of your own keeps them); all unset when
/// none are.
pub(crate) fn view_parts(doc: &Document, layer: Id) -> PartLook {
    layer_entity(doc, layer).map_or_else(PartLook::default, own_parts)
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
            let e = layer_entity(doc, layer)?;
            let base = p.kind_look(DEFAULT.key, default_look(&DEFAULT), DEFAULT.ink);
            let mine = Overrides {
                kinds: BTreeMap::from([(String::new(), own_parts(e))]),
                ..Overrides::default()
            };
            Some(mine.apply("", base))
        }
        Target::Default(k) => {
            if catalogue::kind_ref(k).is_some_and(|c| !c.has_look) {
                return None;
            }
            // a profile or section kind starts from its base kind's look under the cave's style (exactly as the plan
            // layer of that kind), with the parts set on its own layer laid over it
            let (plane, k) = split_kind(k);
            let base = if let Some(fam) = cave_symbols::categories()
                .into_iter()
                .find(|f| family_key(f) == k)
            {
                o.apply(k, p.look(symbol_look(fam), symbol_ink(fam)))
            } else {
                let s = cave_style::style(k);
                o.apply(k, p.kind_look(k, default_look(s), s.ink))
            };
            // every drawn default layer (plan too) lays its own parts over the shared base; a survey layer has none
            Some(match kind_plane(&crate::plane::plane_kind(plane, k)) {
                Some(_) => view_parts(doc, layer).over(base),
                None => base,
            })
        }
    }
}

/// Where a layer sorts: catalogue kinds in catalogue order, then kinds the catalogue does not know by key, then layers
/// of your own by name.
pub(crate) fn order(t: &Target, name: &str) -> (usize, String) {
    let n = catalogue::all().len();
    match t {
        Target::Default(k) => match catalogue::position(k) {
            Some(i) => (i, String::new()),
            None => (n, k.clone()),
        },
        Target::Own => (n + 1, name.to_lowercase()),
    }
}

/// The name people see for a layer (see [`LayerRow::name`]).
pub(crate) fn name_of(doc: &Document, layer: Id, t: &Target) -> String {
    let given = layer_entity(doc, layer)
        .map(|e| e.text(Field::LayerName))
        .unwrap_or_default();
    if !given.trim().is_empty() {
        return given;
    }
    match t {
        Target::Default(k) => {
            catalogue::kind_ref(k).map_or_else(|| unknown_name(split_kind(k).1), |c| c.name.clone())
        }
        Target::Own => String::new(),
    }
}

/// The view of a layer: a layer of your own's `LayerPlane`, a default layer's kind's view; `None` for survey and media.
pub(crate) fn plane_of_target(doc: &Document, layer: Id, t: &Target) -> Option<Plane> {
    match t {
        Target::Own => Some(own_plane(doc, layer)),
        Target::Default(k) => kind_plane(k),
    }
}

/// The full name of a layer called `name` (see [`LayerRow::full`]): a default drawn layer's view and name (`Profile
/// wall`, also once renamed: `Profile upper walls`), a layer of your own's name as given, a survey or media layer's
/// name.
pub fn full_of(doc: &Document, layer: Id, t: &Target, name: &str) -> String {
    match t {
        Target::Own => name.to_string(),
        Target::Default(_) => full_name(plane_of_target(doc, layer, t), name),
    }
}

/// The name of a kind the catalogue does not know: a symbol key no library has (`sym-odd-thing@2`) reads as words
/// (`Odd thing`); any other type keeps its key.
fn unknown_name(k: &str) -> String {
    if !cave_symbols::is_symbol_key(k) {
        return k.to_string();
    }
    let r = cave_symbols::SymbolRef::parse(k);
    let words = r.name.trim_start_matches("sym-").replace(['-', '_'], " ");
    let words = words.trim();
    let mut c = words.chars();
    match c.next() {
        Some(f) => f.to_uppercase().chain(c).collect(),
        None => "Symbol".to_string(),
    }
}

/// Every layer with at least one live thing on it, with how many, in list order (see the module docs of
/// [`crate::catalogue`] for the default groups).
pub fn list(doc: &Document) -> Vec<LayerRow> {
    list_with(doc, &[])
}

/// [`list`] plus the default layers of the kinds in `derived` that have no thing of their own: the drawings the
/// survey makes (`lrud`, `label`, `passage-wall`, `closure`, `tie`, `closure-note`, ...), which the caller reads from
/// the scene's present types (`Scene::types`). Such a layer is listed with a count of 0; a kind that also has things
/// (`centerline`, `wall`, ...) is listed once, with its own count. Closure and tie legs are counted on Centreline
/// (the cave cannot tell a closing leg without solving the survey), so their rows read 0 too.
/// A drawn type in `derived` adds nothing: drawn things are counted from the cave, each on its own view's layer, so an
/// unused view adds no rows.
pub fn list_with(doc: &Document, derived: &[String]) -> Vec<LayerRow> {
    let mut used: BTreeMap<Id, (usize, Option<String>)> = BTreeMap::new();
    let mut kinds: BTreeMap<Id, BTreeSet<String>> = BTreeMap::new();
    for id in things(doc) {
        let Some((k, layer)) = kind_and_layer(doc, id) else {
            continue;
        };
        kinds.entry(layer).or_default().insert(k.clone());
        let entry = used.entry(layer).or_insert((0, None));
        entry.0 += 1;
        if entry.1.is_none() && layer == default_layer_id(&k) {
            entry.1 = Some(k);
        }
    }
    for k in derived {
        if k.trim().is_empty() {
            continue;
        }
        // the scene lists drawn types as drawn (`sym-stalactite`): a symbol is on its family's layer. Drawn things are
        // counted from the cave itself, view by view, so only the survey's own drawings are taken from here (else a
        // wall drawn only in a profile would list the plan Wall layer too)
        let k = type_kind(k);
        if kind_plane(&k).is_some() {
            continue;
        }
        let entry = used.entry(default_layer_id(&k)).or_insert((0, None));
        if entry.1.is_none() {
            entry.1 = Some(k);
        }
    }
    let o = cave_draw::map_style(doc);
    let all_groups = crate::groups::groups(doc);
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
                full: full_of(doc, id, &t, &name),
                plane: plane_of_target(doc, id, &t),
                kind: match &t {
                    Target::Default(k) => Some(k.clone()),
                    Target::Own => None,
                },
                own: t == Target::Own,
                count,
                show,
                lock,
                plot,
                note: layer_entity(doc, id)
                    .map(|e| e.text(Field::LayerNote))
                    .unwrap_or_default(),
                groups: crate::groups::groups_of(doc, id, &t, &all_groups),
                look: look_of(doc, id, &t, &o),
                kinds: kinds
                    .remove(&id)
                    .map_or_else(Vec::new, |s| s.into_iter().collect()),
                name: name.clone(),
            };
            (order(&t, &name), row)
        })
        .collect();
    rows.sort_by(|a, b| a.0.cmp(&b.0).then(a.1.id.cmp(&b.1.id)));
    rows.into_iter().map(|(_, r)| r).collect()
}
