//! Map Style kept in the cave (spec 2026-12-22-map-style-design): the preset, paper and each kind's changes as
//! `style.*` settings (one per value, so two people changing different values both keep theirs), and a drawn thing's
//! own colour, weight, opacity and mask as fields.

use crate::{DrawError, blobs, drawn_in, normalize_style};
use cave_doc::{Action, Document, Entity, Field, Value};
use cave_id::Id;
use cave_style::{
    MASK_SCALE_RANGE, Overrides, PartLook, Rgb, WEIGHT_RANGE_MM, known_linetype, preset,
};
use std::collections::BTreeMap;

const PREFIX: &str = "style.";
const PRESET_KEY: &str = "style.preset";
const PAPER_KEY: &str = "style.paper";
/// The parts of a kind's look a setting may hold.
pub const LOOK_PARTS: [&str; 6] = [
    "color",
    "weight",
    "opacity",
    "linetype",
    "mask",
    "maskscale",
];

/// Index of a note's old colour in its style text (see `normalize_style`).
const STYLE_COLOR_SLOT: usize = 11;
/// Index of a note's switches (`f` the old paper backing) in its style text (see `normalize_style`).
const STYLE_FLAGS_SLOT: usize = 8;

fn number(text: &str) -> Option<f64> {
    text.trim().parse::<f64>().ok().filter(|n| n.is_finite())
}

/// The range a numeric look part (`weight` mm, `opacity`, `maskscale`) is held to, `None` for other parts.
fn part_range(part: &str) -> Option<(f64, f64)> {
    match part {
        "weight" => Some(WEIGHT_RANGE_MM),
        "opacity" => Some((0.0, 1.0)),
        "maskscale" => Some(MASK_SCALE_RANGE),
        _ => None,
    }
}

/// A numeric look part read from text, held to its range and rounded to 0.001: the one rule for reading a stored
/// value and for checking one about to be written, so the two cannot drift.
fn part_number(part: &str, text: &str) -> Option<f64> {
    let (lo, hi) = part_range(part)?;
    number(text).map(|n| (n.clamp(lo, hi) * 1000.0).round() / 1000.0)
}

fn mask_value(text: &str) -> Option<bool> {
    match text.trim() {
        "1" => Some(true),
        "0" => Some(false),
        _ => None,
    }
}

/// The cave's Map Style as stored: unreadable values read as unset.
pub fn map_style(doc: &Document) -> Overrides {
    let mut o = Overrides {
        preset: blobs::get(doc, PRESET_KEY).unwrap_or_default(),
        paper: blobs::get(doc, PAPER_KEY).and_then(|t| Rgb::parse(&t)),
        ..Overrides::default()
    };
    for (key, value) in blobs::list(doc, PREFIX) {
        let Some((kind, part)) = key[PREFIX.len()..].rsplit_once('.') else {
            continue;
        };
        let p: &mut PartLook = o.kinds.entry(kind.to_string()).or_default();
        match part {
            "color" => p.color = Rgb::parse(&value),
            "weight" => p.weight_mm = part_number(part, &value),
            "opacity" => p.opacity = part_number(part, &value),
            "linetype" => p.linetype = Some(value.trim().to_string()).filter(|l| known_linetype(l)),
            "mask" => p.mask = mask_value(&value),
            "maskscale" => p.mask_scale = part_number(part, &value),
            _ => {}
        }
    }
    o.kinds.retain(|_, p| !p.is_empty());
    o
}

/// A value checked and written the way it is stored, or `None` when it is not a value `part` may take.
fn stored(part: &str, value: &str) -> Option<String> {
    match part {
        "color" => Rgb::parse(value).map(Rgb::hex),
        "weight" | "opacity" | "maskscale" => part_number(part, value).map(crate::short_number),
        "linetype" => Some(value.trim().to_string()).filter(|l| known_linetype(l)),
        "mask" => match value.trim() {
            "1" | "on" | "true" => Some("1".into()),
            "0" | "off" | "false" => Some("0".into()),
            _ => None,
        },
        _ => None,
    }
}

fn kind_ok(kind: &str) -> bool {
    !kind.is_empty() && !kind.contains('.') && kind.chars().all(|c| c.is_ascii_graphic())
}

/// Actions that set one part (`color`, `weight` mm, `opacity`, `linetype`, `mask`, `maskscale`) of a kind's look;
/// nothing when unchanged.
pub fn set_kind_look(
    doc: &Document,
    kind: &str,
    part: &str,
    value: &str,
) -> Result<Vec<Action>, DrawError> {
    if !kind_ok(kind) {
        return Err(DrawError::BadStyle);
    }
    let v = stored(part, value).ok_or(DrawError::BadStyle)?;
    Ok(blobs::put(doc, &format!("{PREFIX}{kind}.{part}"), &v))
}

/// Actions that put a kind back to its preset's look (every part).
pub fn clear_kind_look(doc: &Document, kind: &str) -> Vec<Action> {
    LOOK_PARTS
        .iter()
        .flat_map(|p| blobs::remove(doc, &format!("{PREFIX}{kind}.{p}")))
        .collect()
}

/// Actions that set the paper colour (`#rrggbb`).
pub fn set_paper(doc: &Document, color: &str) -> Result<Vec<Action>, DrawError> {
    let c = Rgb::parse(color).ok_or(DrawError::BadStyle)?;
    Ok(blobs::put(doc, PAPER_KEY, &c.hex()))
}

/// Actions that make the cave's `style.*` settings exactly `target` (key to stored value): keys not in it are removed,
/// the rest written. Built in one pass against `doc`, so a key that stays is written, never removed and set.
fn replace_style(doc: &Document, target: &BTreeMap<String, String>) -> Vec<Action> {
    let mut out: Vec<Action> = blobs::list(doc, PREFIX)
        .into_iter()
        .filter(|(k, _)| !target.contains_key(k))
        .flat_map(|(k, _)| blobs::remove(doc, &k))
        .collect();
    for (k, v) in target {
        out.extend(blobs::put(doc, k, v));
    }
    out
}

/// Actions that start the cave's style afresh from the built-in preset `name`: every other `style.*` setting is removed.
pub fn apply_preset(doc: &Document, name: &str) -> Result<Vec<Action>, DrawError> {
    apply_own_preset(doc, name, None, &[])
}

/// Actions that apply a caver's own preset: the built-in `base`, then `paper` and every `(kind, part, value)` on top;
/// every other `style.*` setting is removed.
pub fn apply_own_preset(
    doc: &Document,
    base: &str,
    paper: Option<&str>,
    parts: &[(String, String, String)],
) -> Result<Vec<Action>, DrawError> {
    preset(base).ok_or(DrawError::BadStyle)?;
    let mut target = BTreeMap::new();
    target.insert(PRESET_KEY.to_string(), base.to_string());
    if let Some(p) = paper {
        let c = Rgb::parse(p).ok_or(DrawError::BadStyle)?;
        target.insert(PAPER_KEY.to_string(), c.hex());
    }
    for (kind, part, value) in parts {
        // a part this version does not know is skipped, not refused, so a newer preset still applies
        if let (true, Some(v)) = (kind_ok(kind), stored(part, value)) {
            target.insert(format!("{PREFIX}{kind}.{part}"), v);
        }
    }
    Ok(replace_style(doc, &target))
}

/// The colour a note kept in its style text before Map Style, if any.
fn style_text_color(style: &str) -> Option<Rgb> {
    style.split(';').nth(STYLE_COLOR_SLOT).and_then(Rgb::parse)
}

/// True when a leader's style text has its old paper backing switched on (flag `f`).
fn style_text_backing(style: &str) -> bool {
    style
        .split(';')
        .nth(STYLE_FLAGS_SLOT)
        .is_some_and(|f| f.contains('f'))
}

/// `style` with slot `index` rewritten by `change`, put back in its normal form.
fn with_slot(style: &str, index: usize, change: impl Fn(&str) -> String) -> String {
    let mut parts: Vec<String> = style.split(';').map(String::from).collect();
    if let Some(p) = parts.get_mut(index) {
        *p = change(p);
    }
    let joined = parts.join(";");
    normalize_style(&joined).unwrap_or(joined)
}

/// Actions that set (or, with `""`, clear back to By Kind) one part of a drawn thing's own look: `color` `#rrggbb`,
/// `weight` paper mm, `opacity` 0 to 1, `mask` on or off, `maskscale` 1 to 3.
pub fn set_item_look(
    doc: &Document,
    id: Id,
    part: &str,
    value: &str,
) -> Result<Vec<Action>, DrawError> {
    drawn_in(doc, id).ok_or(DrawError::NoStations)?;
    let clear = value.trim().is_empty();
    // held and rounded as kind values are, so writing back a shown value changes nothing
    let clamped = || -> Result<Value, DrawError> {
        Ok(Value::Number(Some(
            part_number(part, value).ok_or(DrawError::BadStyle)?,
        )))
    };
    let (field, v) = match part {
        "color" if clear => (Field::FeatureColor, Value::Text(String::new())),
        "color" => (
            Field::FeatureColor,
            Value::Text(Rgb::parse(value).ok_or(DrawError::BadStyle)?.hex()),
        ),
        "weight" if clear => (Field::FeatureWeight, Value::Number(None)),
        "weight" => (Field::FeatureWeight, clamped()?),
        "opacity" if clear => (Field::FeatureOpacity, Value::Number(None)),
        "opacity" => (Field::FeatureOpacity, clamped()?),
        "maskscale" if clear => (Field::FeatureMaskScale, Value::Number(None)),
        "maskscale" => (Field::FeatureMaskScale, clamped()?),
        "mask" if clear => (Field::FeatureMask, Value::Text(String::new())),
        "mask" => (
            Field::FeatureMask,
            Value::Text(stored("mask", value).ok_or(DrawError::BadStyle)?),
        ),
        _ => return Err(DrawError::BadStyle),
    };
    let e = doc.entity(id).ok_or(DrawError::NoStations)?;
    let mut out = Vec::new();
    if e.get(field) != v {
        out.push(Action::Set {
            id,
            field,
            value: v,
        });
    }
    let style = e.text(Field::FeatureStyle);
    if field == Field::FeatureColor && style_text_color(&style).is_some() {
        // a note's old colour gives way to the new field
        out.push(Action::Set {
            id,
            field: Field::FeatureStyle,
            value: Value::Text(with_slot(&style, STYLE_COLOR_SLOT, |_| String::new())),
        });
    }
    if field == Field::FeatureMask && style_text_backing(&style) {
        // a leader's old paper backing (flag `f`) moves to the mask field
        out.push(Action::Set {
            id,
            field: Field::FeatureStyle,
            value: Value::Text(with_slot(&style, STYLE_FLAGS_SLOT, |f| f.replace('f', ""))),
        });
    }
    Ok(out)
}

/// A drawn thing's own look as `#rrggbb;mm;opacity;mask;maskscale` (mask `1`/`0`), each empty when By Kind (a note's
/// old style colour and a leader's old paper backing count).
pub fn item_look_text(e: &Entity) -> String {
    let style = e.text(Field::FeatureStyle);
    let color = Rgb::parse(&e.text(Field::FeatureColor))
        .or_else(|| style_text_color(&style))
        .map(Rgb::hex)
        .unwrap_or_default();
    let n = |f: Field| match e.get(f) {
        Value::Number(Some(x)) => crate::short_number(x),
        _ => String::new(),
    };
    let mask = match mask_value(&e.text(Field::FeatureMask)) {
        Some(true) => "1",
        Some(false) => "0",
        None if style_text_backing(&style) => "1",
        None => "",
    };
    format!(
        "{color};{};{};{mask};{}",
        n(Field::FeatureWeight),
        n(Field::FeatureOpacity),
        n(Field::FeatureMaskScale)
    )
}

/// Helpers for tests: a small surveyed cave to draw on.
#[cfg(feature = "test-support")]
#[doc(hidden)]
pub mod test_support {
    use cave_doc::{Action, ActorId, Document, Field, Frame, Kind, Value};
    use cave_id::Id;

    const A: &str = "st:a";
    const B: &str = "st:b";

    /// A document with stations A1 and A2.
    pub fn two_station_cave() -> Document {
        let mut doc = Document::new(ActorId(1));
        let mut actions = Vec::new();
        for (name, label) in [(A, "A1"), (B, "A2")] {
            let id = Id::from_name(name);
            actions.push(Action::Create {
                id,
                kind: Kind::Station,
            });
            actions.push(Action::Set {
                id,
                field: Field::StationLabel,
                value: Value::Text(label.into()),
            });
        }
        doc.edit(actions).unwrap();
        doc
    }

    /// The plan frame between A1 (at the origin) and A2 (10 m east) of `two_station_cave`.
    pub fn frames() -> Vec<Frame> {
        vec![Frame {
            a: Id::from_name(A),
            b: Id::from_name(B),
            pa: [0.0, 0.0],
            pb: [10.0, 0.0],
            za: 0.0,
            zb: 0.0,
        }]
    }

    /// The last live feature id in id order (the only one, in a cave with one drawn thing).
    pub fn last_feature(doc: &Document) -> Id {
        *doc.ids_of(Kind::Feature).iter().max().expect("a feature")
    }
}
