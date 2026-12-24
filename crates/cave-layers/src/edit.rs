//! Layer edits: Show, Lock, Plot, name, description and look of any layer; New layer from picked, moving things, and
//! deleting a layer of your own. A default layer's settings are set at its derived id ([`crate::default_layer_id`]),
//! so two devices write one entity; that entity is never created or removed, so undoing a first change is a plain set
//! back. Its look stays in the cave's Map Style (`style.<kind>.<part>`), as before layers.

use crate::list::look_of;
use crate::plane::{Plane, kind_plane, own_plane};
use crate::{LayerError, Target, effective_layer, kind, kind_of, layer_entity, target};
use cave_doc::{Action, Document, Field, Kind, Value};
use cave_id::Id;
use cave_style::KindLook;
use std::collections::BTreeSet;

pub(crate) fn short(n: f64) -> String {
    format!("{}", (n * 1000.0).round() / 1000.0)
}

/// The action that sets one field of a layer's entity; nothing when the field already holds `value` (an entity never
/// set holds the defaults). Never creates the entity: a layer of your own is live already, and a default layer's
/// settings are only set.
pub(crate) fn layer_field(doc: &Document, layer: Id, field: Field, value: Value) -> Vec<Action> {
    let current = layer_entity(doc, layer).map_or_else(|| field.default_value(), |e| e.get(field));
    if current == value {
        return Vec::new();
    }
    vec![Action::Set {
        id: layer,
        field,
        value,
    }]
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
/// A layer of your own and every drawn default layer (Plan, Profile and Sections alike) keep each part in a field of
/// their own (so two devices changing two parts at once keep both, and a look set on Plan › Wall never reaches
/// Profile › Wall: Nathan, "Sections, Profiles and Plan linework need to be separate"); an empty `value` clears that
/// part, and a default layer then follows its kind's shared base again (preset and any stored `style.<kind>.*`). A
/// survey layer (one shared set) keeps its look in its kind's Map Style, as before (an empty `value` puts that part
/// back to the preset's).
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
            if kind_plane(&k).is_some() {
                return parts_field(doc, layer, part, value);
            }
            if value.trim().is_empty() {
                return cave_draw::map_style::clear_kind_part(doc, &k, part)
                    .map_err(|_| LayerError::BadLook);
            }
            cave_draw::map_style::set_kind_look(doc, &k, part, value)
                .map_err(|_| LayerError::BadLook)
        }
        Target::Own => parts_field(doc, layer, part, value),
    }
}

/// The action that sets look part `part` in its own field on `layer` (a layer of your own, or a drawn default layer);
/// empty `value` clears it.
fn parts_field(
    doc: &Document,
    layer: Id,
    part: &str,
    value: &str,
) -> Result<Vec<Action>, LayerError> {
    let field = part_field(part).ok_or(LayerError::BadLook)?;
    let v = if value.trim().is_empty() {
        field.default_value()
    } else {
        let v = cave_draw::map_style::look_value(part, value).ok_or(LayerError::BadLook)?;
        part_value(field, &v)
    };
    Ok(layer_field(doc, layer, field, v))
}

/// Use for layer: actions that make drawn thing `id`'s own look its layer's look (each part it sets, as
/// `cave_draw::item_look_text` reads it, written with [`set_look`]) and clear those parts on the thing, which follows
/// its layer again. Everything is checked before any action is given, so the edit is whole or nothing. Refused for a
/// thing on no layer, one that is not drawn, and one with no look of its own.
pub fn item_look_to_layer(doc: &Document, id: Id) -> Result<Vec<Action>, LayerError> {
    let layer = effective_layer(doc, id).ok_or(LayerError::NoLayer)?;
    let e = doc.entity(id).ok_or(LayerError::NoLayer)?;
    // only drawn things have a look of their own (survey and media things are refused here)
    cave_draw::map_style::set_item_look(doc, id, "color", "")
        .map_err(|_| LayerError::NotMovable(id))?;
    let text = cave_draw::map_style::item_look_text(e);
    let mut out = Vec::new();
    let mut any = false;
    for (part, value) in cave_draw::map_style::ITEM_LOOK_PARTS
        .iter()
        .zip(text.split(';'))
    {
        if value.is_empty() {
            continue;
        }
        any = true;
        out.extend(set_look(doc, layer, part, value)?);
        out.extend(
            cave_draw::map_style::set_item_look(doc, id, part, "")
                .map_err(|_| LayerError::BadLook)?,
        );
    }
    if !any {
        return Err(LayerError::FollowsLayer);
    }
    Ok(out)
}

/// The field a layer of your own keeps look part `part` in.
pub(crate) fn part_field(part: &str) -> Option<Field> {
    Some(match part {
        "color" => Field::LayerColor,
        "weight" => Field::LayerWeight,
        "opacity" => Field::LayerOpacity,
        "linetype" => Field::LayerLinetype,
        "mask" => Field::LayerMask,
        "maskscale" => Field::LayerMaskScale,
        "font" => Field::LayerFont,
        "italic" => Field::LayerItalic,
        "case" => Field::LayerCase,
        "spacing" => Field::LayerSpacing,
        "size" => Field::LayerSize,
        "taper" => Field::LayerTaper,
        _ => return None,
    })
}

/// An already checked look part's text as the value its field takes.
fn part_value(field: Field, v: &str) -> Value {
    match field.default_value() {
        Value::Number(_) => Value::Number(v.parse::<f64>().ok()),
        _ => Value::Text(v.into()),
    }
}

/// The field a drawn thing's layer is kept in, its kind and the view it was drawn in; refused for survey and media
/// things and for anything on no layer.
fn movable(doc: &Document, id: Id) -> Result<(Field, String, Plane), LayerError> {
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
    let plane = kind_plane(&k).ok_or(LayerError::NotMovable(id))?;
    Ok((field, k, plane))
}

fn look_actions(layer: Id, look: &KindLook) -> Vec<Action> {
    let on = |b: bool| if b { "1" } else { "0" }.to_string();
    let parts = [
        ("color", look.color.hex()),
        ("weight", short(look.weight_mm)),
        ("linetype", look.linetype.clone()),
        ("opacity", short(look.opacity)),
        ("mask", on(look.mask)),
        ("maskscale", short(look.mask_scale)),
        ("font", look.font.name().to_string()),
        ("italic", on(look.italic)),
        ("case", look.case.name().to_string()),
        ("spacing", short(look.spacing_em)),
        ("size", short(look.size_pt)),
        ("taper", short(look.taper_mm)),
    ];
    parts
        .into_iter()
        .filter_map(|(part, v)| {
            let field = part_field(part)?;
            Some(Action::Set {
                id: layer,
                field,
                value: part_value(field, &v),
            })
        })
        .collect()
}

/// Actions that make a layer of your own called `name` with id `new_id` from the picked things `ids` (New layer from
/// picked): it belongs to the view they were drawn in, takes the look of the first thing's layer and the things move
/// onto it. Refused for an empty pick, a survey or media thing, things drawn in more than one view, an empty name, or
/// an id already in use.
pub fn new_from(
    doc: &Document,
    ids: &[Id],
    name: &str,
    new_id: Id,
) -> Result<Vec<Action>, LayerError> {
    let first = *ids.first().ok_or(LayerError::NothingPicked)?;
    let mut moves = Vec::new();
    let mut planes = BTreeSet::new();
    for &id in ids {
        let (field, _, plane) = movable(doc, id)?;
        planes.insert(plane);
        moves.push((id, field));
    }
    if planes.len() > 1 {
        return Err(LayerError::MixedPlanes);
    }
    let plane = planes.into_iter().next().unwrap_or(Plane::Plan);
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
        Action::Set {
            id: new_id,
            field: Field::LayerPlane,
            value: Value::Text(plane.key().into()),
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
/// default layer (which clears their layer field, also where it still names a layer of your own since deleted).
/// Refused for survey and media things, for another kind's default layer (another view's default layer of the same
/// kind included) and for a layer of your own that holds another view's drawings.
pub fn move_to(doc: &Document, ids: &[Id], layer: Id) -> Result<Vec<Action>, LayerError> {
    let t = target(doc, layer).ok_or(LayerError::NoSuchLayer)?;
    let mut out = Vec::new();
    let mut seen = BTreeSet::new();
    for &id in ids {
        let (field, k, plane) = movable(doc, id)?;
        let want = match &t {
            Target::Own if own_plane(doc, layer) != plane => {
                return Err(LayerError::OtherPlane(id));
            }
            Target::Own => Some(layer),
            Target::Default(dk) if *dk == k => None,
            Target::Default(_) => return Err(LayerError::NotItsKind(id)),
        };
        // compared with what is stored, so moving back to the default also clears a layer of your own since deleted
        let stored = doc.entity(id).and_then(|e| e.reference(field));
        if !seen.insert(id) || stored == want {
            continue;
        }
        out.push(Action::Set {
            id,
            field,
            value: Value::Ref(want),
        });
    }
    Ok(out)
}

/// The layers [`move_to`] accepts for all of `ids`, as `(layer, name)`: every live layer of your own of the view they
/// were all drawn in (by name), then the default layer of the kind they share, when they all share one. Empty when
/// nothing is picked or any of them is a survey or media thing (those stay on their fixed layers); no layer of your
/// own when they were drawn in more than one view.
pub fn move_targets(doc: &Document, ids: &[Id]) -> Vec<(Id, String)> {
    if ids.is_empty() {
        return Vec::new();
    }
    let mut kinds = BTreeSet::new();
    let mut planes = BTreeSet::new();
    for &id in ids {
        match movable(doc, id) {
            Ok((_, k, p)) => {
                kinds.insert(k);
                planes.insert(p);
            }
            Err(_) => return Vec::new(),
        };
    }
    let plane = (planes.len() == 1)
        .then(|| planes.into_iter().next())
        .flatten();
    let mut own: Vec<(Id, String)> = doc
        .ids_of(Kind::Layer)
        .into_iter()
        .filter(|l| doc.entity(*l).is_some_and(|e| e.flag(Field::LayerOwn)))
        .filter(|l| Some(own_plane(doc, *l)) == plane)
        .map(|l| (l, crate::list::name_of(doc, l, &Target::Own)))
        .collect();
    own.sort_by(|a, b| {
        a.1.to_lowercase()
            .cmp(&b.1.to_lowercase())
            .then(a.0.cmp(&b.0))
    });
    if kinds.len() == 1 {
        let k = kinds.into_iter().next().unwrap_or_default();
        let layer = crate::default_layer_id(&k);
        let t = Target::Default(k);
        own.push((layer, crate::list::name_of(doc, layer, &t)));
    }
    own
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
