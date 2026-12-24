//! Which layer each thing is on.

use crate::default_layer_id;
use crate::plane::{entity_plane, plane_kind};
use cave_doc::{Document, Entity, Field, Kind};
use cave_id::Id;

/// The layer kind of thing `id` (the palette or catalogue key its default layer is made from): a drawn line's
/// `FeatureType` (a placed symbol's `symfam-<family>`), behind its view's prefix when it was drawn in a profile or a
/// cross section (`profile|wall`, `section|symfam-formations`: see [`crate::plane`]), `text` for words, `station`, `centerline` or a splay's own kind
/// ([`splay_kind`]: `splay`, `sweep`, `splay-feature`, ...) for the survey, `scan`, `photo`, `clip` or `voice` for media. `None` for an id the cave does not have or a thing that is on
/// no layer (a trip, a setting, a layer itself, ...).
pub fn kind_of(doc: &Document, id: Id) -> Option<String> {
    let e = doc.entity(id)?;
    let k = match e.kind() {
        Kind::Feature => plane_kind(entity_plane(e)?, &type_kind(&e.text(Field::FeatureType))),
        Kind::Symbol => type_kind(&symbol_key(&e.text(Field::SymbolName))),
        Kind::Text => "text".into(),
        Kind::Station => "station".into(),
        Kind::Shot if e.flag(Field::ShotSplay) => {
            splay_kind(&e.text(Field::ShotClass), &e.text(Field::ShotSweep)).into()
        }
        Kind::Shot => "centerline".into(),
        Kind::Scan | Kind::ScanTrim => "scan".into(),
        Kind::Photo if is_clip(e) => "clip".into(),
        Kind::Photo => "photo".into(),
        Kind::VoiceNote => "voice".into(),
        _ => return None,
    };
    Some(k)
}

/// The layer kind of a splay shot from its stored `ShotClass` and `ShotSweep` (the same rule the scene draws it by):
/// `sweep` for a sweep shot (any `ShotSweep`), else `splay-feature`, `splay-ridge` or `splay-generic` for a splay the
/// surveyor classed on the instrument, else `splay` (no class, `backsight`, or a class this version does not know).
/// One thing, one layer: a sweep or a classed splay is on its own kind's layer only, not on Splays as well.
pub fn splay_kind(class: &str, sweep: &str) -> &'static str {
    if !sweep.is_empty() {
        return "sweep";
    }
    match class {
        "feature" => "splay-feature",
        "ridge" => "splay-ridge",
        "generic" => "splay-generic",
        _ => "splay",
    }
}

/// The layer thing `id` is on: a drawn thing's own layer (`FeatureLayer`, `SymbolLayer`, `TextLayer`) while that layer
/// is live, else its kind's default layer; a survey or media thing's fixed default layer. `None` where [`kind_of`]
/// is `None`, which includes a removed thing (its layer field is kept, so an undo that brings it back puts it back on
/// the layer it was on).
pub fn effective_layer(doc: &Document, id: Id) -> Option<Id> {
    kind_and_layer(doc, id).map(|(_, l)| l)
}

/// Thing `id`'s layer kind ([`kind_of`]) and its layer ([`effective_layer`]), read once.
pub(crate) fn kind_and_layer(doc: &Document, id: Id) -> Option<(String, Id)> {
    let kind = kind_of(doc, id)?;
    let e = doc.entity(id)?;
    let own = match e.kind() {
        Kind::Feature => e.reference(Field::FeatureLayer),
        Kind::Symbol => e.reference(Field::SymbolLayer),
        Kind::Text => e.reference(Field::TextLayer),
        _ => None,
    };
    let live = own.filter(|l| {
        doc.entity(*l)
            .is_some_and(|le| le.kind() == Kind::Layer && le.is_live())
    });
    let layer = live.unwrap_or_else(|| default_layer_id(&kind));
    Some((kind, layer))
}

/// A Symbol entity's name as a type key: `sym-` added when the name lacks it.
pub(crate) fn symbol_key(name: &str) -> String {
    let name = name.trim();
    if name.is_empty() || cave_symbols::is_symbol_key(name) {
        name.to_string()
    } else {
        format!("sym-{name}")
    }
}

/// The layer kind of a drawn type: a known symbol's family key, else the type itself (`default`, the palette's
/// fallback kind, when empty). An unknown symbol keeps its own key, as the sheet legend keys it.
pub(crate) fn type_kind(ty: &str) -> String {
    let ty = ty.trim();
    if ty.is_empty() {
        return cave_style::DEFAULT.key.to_string();
    }
    if cave_symbols::is_symbol_key(ty) {
        let r = cave_symbols::SymbolRef::parse(ty);
        if let Some(sym) = cave_symbols::symbol(&r.name) {
            return cave_style::family_key(&sym.category);
        }
    }
    ty.to_string()
}

fn is_clip(e: &Entity) -> bool {
    cave_photo::extension_of(&e.text(Field::PhotoPath)).is_some_and(|x| cave_photo::is_clip_ext(&x))
}
