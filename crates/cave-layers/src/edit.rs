//! Layer edits: Show, Lock, Plot, name, description and look of any layer; New layer from picked, moving things, and
//! deleting a layer of your own. A default layer's `Layer` entity is made by its first Show, Lock, Plot, name or
//! description (at its derived id, so two devices make the same one); its look stays in the cave's Map Style
//! (`style.<kind>.<part>`), as before layers. A default layer's id is [`crate::default_layer_id`].

use crate::list::look_of;
use crate::{LayerError, Target, effective_layer, kind, kind_of, target};
use cave_doc::{Action, Document, Field, Kind, Value};
use cave_id::Id;
use cave_style::KindLook;
use std::collections::BTreeMap;

pub(crate) fn short(n: f64) -> String {
    format!("{}", (n * 1000.0).round() / 1000.0)
}

/// Actions that set one field of a layer's entity, making the entity first when it is not there; nothing when the
/// field already holds `value` (a missing entity holds the defaults).
pub(crate) fn layer_field(doc: &Document, layer: Id, field: Field, value: Value) -> Vec<Action> {
    let current = doc
        .entity(layer)
        .map_or_else(|| field.default_value(), |e| e.get(field));
    if current == value {
        return Vec::new();
    }
    let mut out = Vec::new();
    if doc.entity(layer).is_none() {
        out.push(Action::Create {
            id: layer,
            kind: Kind::Layer,
        });
    }
    out.push(Action::Set {
        id: layer,
        field,
        value,
    });
    out
}

fn flag(doc: &Document, layer: Id, field: Field, on: bool) -> Result<Vec<Action>, LayerError> {
    target(doc, layer).ok_or(LayerError::NoSuchLayer)?;
    Ok(layer_field(doc, layer, field, Value::Flag(on)))
}

/// Actions that switch layer `layer`'s Show.
pub fn set_show(doc: &Document, layer: Id, show: bool) -> Result<Vec<Action>, LayerError> {
    flag(doc, layer, Field::LayerHidden, !show)
}

/// Actions that switch layer `layer`'s Lock.
pub fn set_lock(doc: &Document, layer: Id, lock: bool) -> Result<Vec<Action>, LayerError> {
    flag(doc, layer, Field::LayerLocked, lock)
}

/// Actions that switch layer `layer`'s Plot (never what shows: only what a printed or exported sheet leaves out).
pub fn set_plot(doc: &Document, layer: Id, plot: bool) -> Result<Vec<Action>, LayerError> {
    flag(doc, layer, Field::LayerNoPlot, !plot)
}

/// Actions that rename layer `layer` (refused when empty). A default layer keeps its kind; given its catalogue name
/// back, it follows the catalogue again.
pub fn set_name(doc: &Document, layer: Id, name: &str) -> Result<Vec<Action>, LayerError> {
    let t = target(doc, layer).ok_or(LayerError::NoSuchLayer)?;
    let name = name.trim();
    if name.is_empty() {
        return Err(LayerError::EmptyName);
    }
    let stored = match &t {
        Target::Default(k) if kind(k).map_or_else(|| k.clone(), |c| c.name) == name => "",
        _ => name,
    };
    Ok(layer_field(
        doc,
        layer,
        Field::LayerName,
        Value::Text(stored.into()),
    ))
}

/// Actions that set layer `layer`'s description (may be empty).
pub fn set_note(doc: &Document, layer: Id, note: &str) -> Result<Vec<Action>, LayerError> {
    target(doc, layer).ok_or(LayerError::NoSuchLayer)?;
    Ok(layer_field(
        doc,
        layer,
        Field::LayerNote,
        Value::Text(note.trim().into()),
    ))
}

/// Actions that set one look part (`cave_draw::map_style::LOOK_PARTS`: `color`, `weight` mm, `opacity`,
/// `linetype`, `mask`, `maskscale`, `font`, `italic`, `case`, `spacing` em, `size` pt, `taper` mm) of layer `layer`.
/// A default layer's look is its kind's Map Style; a layer of your own keeps colour, weight, linetype and opacity in
/// their fields and the other parts in `LayerLook` (stored whole: two devices changing two of those parts at once
/// keep the later one's map).
pub fn set_look(
    doc: &Document,
    layer: Id,
    part: &str,
    value: &str,
) -> Result<Vec<Action>, LayerError> {
    match target(doc, layer).ok_or(LayerError::NoSuchLayer)? {
        Target::Default(k) => {
            if kind(&k).is_some_and(|c| !c.has_look) {
                return Err(LayerError::NoLook);
            }
            if !cave_draw::map_style::LOOK_PARTS.contains(&part) {
                return Err(LayerError::BadLook);
            }
            cave_draw::map_style::set_kind_look(doc, &k, part, value)
                .map_err(|_| LayerError::BadLook)
        }
        Target::Own => {
            let v = cave_draw::map_style::look_value(part, value).ok_or(LayerError::BadLook)?;
            Ok(own_part(doc, layer, part, &v))
        }
    }
}

/// Actions that store an already checked look part on a layer of your own.
fn own_part(doc: &Document, layer: Id, part: &str, v: &str) -> Vec<Action> {
    let n = || Value::Number(v.parse::<f64>().ok());
    match part {
        "color" => layer_field(doc, layer, Field::LayerColor, Value::Text(v.into())),
        "weight" => layer_field(doc, layer, Field::LayerWeight, n()),
        "opacity" => layer_field(doc, layer, Field::LayerOpacity, n()),
        "linetype" => layer_field(doc, layer, Field::LayerLinetype, Value::Text(v.into())),
        _ => {
            let mut m = doc
                .entity(layer)
                .map(|e| e.map(Field::LayerLook))
                .unwrap_or_default();
            m.insert(part.to_string(), v.to_string());
            layer_field(doc, layer, Field::LayerLook, Value::Map(m))
        }
    }
}

/// The field a drawn thing's layer is kept in, and its kind; refused for survey and media things and for anything on
/// no layer.
fn movable(doc: &Document, id: Id) -> Result<(Field, String), LayerError> {
    let field = match doc.entity(id).map(|e| e.kind()) {
        Some(Kind::Feature) => Field::FeatureLayer,
        Some(Kind::Symbol) => Field::SymbolLayer,
        Some(Kind::Text) => Field::TextLayer,
        _ => return Err(LayerError::NotMovable(id)),
    };
    let k = kind_of(doc, id).ok_or(LayerError::NotMovable(id))?;
    if kind(&k).is_some_and(|c| !c.movable) {
        return Err(LayerError::NotMovable(id));
    }
    Ok((field, k))
}

fn look_actions(layer: Id, look: &KindLook) -> Vec<Action> {
    let set = |field, value| Action::Set {
        id: layer,
        field,
        value,
    };
    let on = |b: bool| if b { "1" } else { "0" }.to_string();
    let parts = BTreeMap::from([
        ("mask".to_string(), on(look.mask)),
        ("maskscale".to_string(), short(look.mask_scale)),
        ("font".to_string(), look.font.name().to_string()),
        ("italic".to_string(), on(look.italic)),
        ("case".to_string(), look.case.name().to_string()),
        ("spacing".to_string(), short(look.spacing_em)),
        ("size".to_string(), short(look.size_pt)),
        ("taper".to_string(), short(look.taper_mm)),
    ]);
    vec![
        set(Field::LayerColor, Value::Text(look.color.hex())),
        set(Field::LayerWeight, Value::Number(Some(look.weight_mm))),
        set(Field::LayerLinetype, Value::Text(look.linetype.clone())),
        set(Field::LayerOpacity, Value::Number(Some(look.opacity))),
        set(Field::LayerLook, Value::Map(parts)),
    ]
}

/// Actions that make a layer of your own called `name` with id `new_id` from the picked things `ids` (New layer from
/// picked): it takes the look of the first thing's layer and the things move onto it. Refused for an empty pick, a
/// survey or media thing, an empty name, or an id already in use.
pub fn new_from(
    doc: &Document,
    ids: &[Id],
    name: &str,
    new_id: Id,
) -> Result<Vec<Action>, LayerError> {
    let first = *ids.first().ok_or(LayerError::NothingPicked)?;
    let mut moves = Vec::new();
    for &id in ids {
        moves.push((id, movable(doc, id)?.0));
    }
    let name = name.trim();
    if name.is_empty() {
        return Err(LayerError::EmptyName);
    }
    if doc.entity(new_id).is_some() || doc.was_removed(new_id) {
        return Err(LayerError::IdTaken);
    }
    let mut out = vec![
        Action::Create {
            id: new_id,
            kind: Kind::Layer,
        },
        Action::Set {
            id: new_id,
            field: Field::LayerName,
            value: Value::Text(name.into()),
        },
        Action::Set {
            id: new_id,
            field: Field::LayerOwn,
            value: Value::Flag(true),
        },
    ];
    let from = effective_layer(doc, first).ok_or(LayerError::NotMovable(first))?;
    let o = cave_draw::map_style(doc);
    if let Some(look) = target(doc, from).and_then(|t| look_of(doc, from, &t, &o)) {
        out.extend(look_actions(new_id, &look));
    }
    moves.sort();
    moves.dedup();
    out.extend(moves.into_iter().map(|(id, field)| Action::Set {
        id,
        field,
        value: Value::Ref(Some(new_id)),
    }));
    Ok(out)
}

/// Actions that move the drawn things `ids` onto layer `layer`: a layer of your own, or back onto their own kind's
/// default layer (which clears their layer field). Refused for survey and media things and for another kind's default
/// layer.
pub fn move_to(doc: &Document, ids: &[Id], layer: Id) -> Result<Vec<Action>, LayerError> {
    let t = target(doc, layer).ok_or(LayerError::NoSuchLayer)?;
    let mut out = Vec::new();
    let mut seen = Vec::new();
    for &id in ids {
        let (field, k) = movable(doc, id)?;
        let want = match &t {
            Target::Own => Some(layer),
            Target::Default(dk) if *dk == k => None,
            Target::Default(_) => return Err(LayerError::NotItsKind(id)),
        };
        if seen.contains(&id) || effective_layer(doc, id) == Some(layer) {
            continue;
        }
        seen.push(id);
        out.push(Action::Set {
            id,
            field,
            value: Value::Ref(want),
        });
    }
    Ok(out)
}

/// Actions that delete layer of your own `layer`: its things go back to their kinds' default layers and the layer is
/// removed. A default layer cannot be deleted.
pub fn delete_own(doc: &Document, layer: Id) -> Result<Vec<Action>, LayerError> {
    match target(doc, layer) {
        None => return Err(LayerError::NoSuchLayer),
        Some(Target::Default(_)) => return Err(LayerError::NotOwn),
        Some(Target::Own) => {}
    }
    let mut out = Vec::new();
    for (kind, field) in [
        (Kind::Feature, Field::FeatureLayer),
        (Kind::Symbol, Field::SymbolLayer),
        (Kind::Text, Field::TextLayer),
    ] {
        for id in doc.ids_of(kind) {
            if doc.entity(id).and_then(|e| e.reference(field)) == Some(layer) {
                out.push(Action::Set {
                    id,
                    field,
                    value: Value::Ref(None),
                });
            }
        }
    }
    out.push(Action::Remove {
        id: layer,
        kind: Kind::Layer,
    });
    Ok(out)
}
