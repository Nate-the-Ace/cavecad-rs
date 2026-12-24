//! How things look on sheets, through their layer (spec 2026-12-23-layers-design, "Engine"): a drawn thing's own look
//! wins, then a viewframe's override for its layer (sheets, Task 7), then its layer's look. A default layer's look is
//! exactly the kind look the Map Style has always resolved (built-in, then preset, then `style.<kind>.*`), so a cave
//! with no layer of its own looks as it did; a layer of your own's look is its stored fields over the preset's plain
//! look (New layer from picked writes every part, copied from the layer its first thing was on).

use crate::effective::kind_and_layer;
use crate::list::{Target, look_of, things};
use crate::{catalogue, default_layer_id, layer_entity};
use cave_doc::{Document, Field, Kind};
use cave_id::Id;
use cave_style::{KindLook, Overrides, PartLook, default_look, preset_or_default};
use std::collections::BTreeMap;

/// One layer's look, fully resolved.
#[derive(Clone, Debug, PartialEq)]
pub struct LayerLook {
    /// The layer's id ([`default_layer_id`] for a default layer).
    pub id: Id,
    /// The kind key of a default layer; `None` for a layer of your own.
    pub kind: Option<String>,
    /// True for a layer of your own.
    pub own: bool,
    /// Its look.
    pub look: KindLook,
    /// The view its things are drawn in; `None` for a survey layer (shared by every view).
    pub plane: Option<crate::Plane>,
    /// On a profile or section default layer, only the look parts set on that layer (what a sheet lays over a thing's
    /// own kind look there); all unset on any other layer.
    pub parts: PartLook,
}

/// The resolved look of every layer that has one: each catalogue kind's default layer and the default layer of any
/// other kind a thing in the cave has (media layers have no look and are left out), then every live layer of your own.
/// Default layers come first in catalogue order, own layers by id.
pub fn layer_looks(doc: &Document) -> Vec<LayerLook> {
    let o = cave_draw::map_style(doc);
    let mut kinds: Vec<String> = catalogue::all()
        .iter()
        .filter(|k| k.has_look)
        .map(|k| k.key.clone())
        .collect();
    let mut seen: std::collections::BTreeSet<String> = kinds.iter().cloned().collect();
    let mut own: BTreeMap<Id, ()> = BTreeMap::new();
    for id in things(doc) {
        let Some((k, layer)) = kind_and_layer(doc, id) else {
            continue;
        };
        if layer != default_layer_id(&k) {
            own.insert(layer, ());
        }
        if catalogue::kind_ref(&k).is_none() && seen.insert(k.clone()) {
            kinds.push(k);
        }
    }
    for id in doc.ids_of(Kind::Layer) {
        if layer_entity(doc, id).is_some_and(|e| e.flag(Field::LayerOwn)) {
            own.insert(id, ());
        }
    }
    let mut out = Vec::new();
    for k in kinds {
        let id = default_layer_id(&k);
        let t = Target::Default(k.clone());
        if let Some(look) = look_of(doc, id, &t, &o) {
            let plane = crate::kind_plane(&k);
            let parts = match plane {
                Some(p) if p != crate::Plane::Plan => crate::list::view_parts(doc, id),
                _ => PartLook::default(),
            };
            out.push(LayerLook {
                id,
                kind: Some(k),
                own: false,
                look,
                plane,
                parts,
            });
        }
    }
    for id in own.into_keys() {
        if let Some(look) = look_of(doc, id, &Target::Own, &o) {
            out.push(LayerLook {
                id,
                kind: None,
                own: true,
                look,
                plane: Some(crate::plane::own_plane(doc, id)),
                parts: PartLook::default(),
            });
        }
    }
    out
}

/// The layer of your own thing `id` is on; `None` when it is on its kind's default layer (or is on no layer).
pub fn own_layer(doc: &Document, id: Id) -> Option<Id> {
    let (k, layer) = kind_and_layer(doc, id)?;
    (layer != default_layer_id(&k)).then_some(layer)
}

/// The layer thing `id` is on unless that is the plan default layer of its kind: a layer of your own, or the profile
/// or section default layer of a thing drawn there. What a scene tells the web beside a drawn thing (`layer`), so a
/// sheet finds the thing's layer look and a viewframe's overrides for it; `None` for a plan thing on its default
/// layer, which the web finds from its kind alone.
pub fn view_layer(doc: &Document, id: Id) -> Option<Id> {
    let (k, layer) = kind_and_layer(doc, id)?;
    (layer != default_layer_id(crate::plane::split_kind(&k).1)).then_some(layer)
}

/// The look of palette key `key` (a drawn thing's `FeatureType`) under the cave's style, exactly as the palette
/// resolves it: a point symbol takes its family's look, then the family's Map Style, then its own; a kind its
/// built-in look under the preset, then its Map Style.
pub fn kind_look(o: &Overrides, key: &str) -> KindLook {
    let p = preset_or_default(&o.preset);
    if cave_symbols::is_symbol_key(key) {
        let r = cave_symbols::SymbolRef::parse(key);
        if let Some(sym) = cave_symbols::symbol(&r.name) {
            let base = cave_style::symbol_look(&sym.category);
            let fam = o.apply(
                &cave_style::family_key(&sym.category),
                p.look(base, cave_style::symbol_ink(&sym.category)),
            );
            return o.apply(&sym.key, fam);
        }
    }
    let s = cave_style::style(key);
    o.apply(s.key, p.kind_look(s.key, default_look(s), s.ink))
}

/// How drawn thing `id` looks on a sheet: its own look (`Feature*` look fields) over `frame` (a viewframe's override
/// for its layer; `None` outside a viewframe or when it has none) over its layer's look: a layer of your own's look,
/// else its kind's look ([`kind_look`], unchanged from before layers) with, on a profile or section default layer,
/// the parts set on that layer over it. `None` for an id the cave does not have.
pub fn thing_look(doc: &Document, id: Id, frame: Option<&PartLook>) -> Option<KindLook> {
    let e = doc.entity(id)?;
    let o = cave_draw::map_style(doc);
    let layer = match own_layer(doc, id) {
        Some(l) => look_of(doc, l, &Target::Own, &o),
        None => None,
    };
    let base = layer.unwrap_or_else(|| {
        let key = match e.kind() {
            Kind::Feature => e.text(Field::FeatureType),
            Kind::Text => "text".into(),
            _ => crate::kind_of(doc, id).unwrap_or_default(),
        };
        let look = kind_look(&o, key.trim());
        match kind_and_layer(doc, id) {
            Some((k, l)) if crate::plane::split_kind(&k).0 != crate::Plane::Plan => {
                crate::list::view_parts(doc, l).over(look)
            }
            _ => look,
        }
    });
    let framed = match frame {
        Some(f) => f.over(base),
        None => base,
    };
    Some(PartLook::from_item_text(&cave_draw::item_look_text(e)).over(framed))
}
