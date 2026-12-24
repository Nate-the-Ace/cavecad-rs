//! Map Style kept in the cave (spec 2026-12-22-map-style-design): the preset, paper and each kind's changes as
//! `style.*` settings (one per value, so two people changing different values both keep theirs), and a drawn thing's
//! own colour, weight, opacity and mask as fields.

use crate::{DrawError, blobs, drawn_in};
use cave_doc::{Action, Document, Entity, Field, Value};
use cave_id::Id;
use cave_style::{
    BarStyle, Case, FillMode, Font, MASK_SCALE_RANGE, NorthStyle, Overrides, PageParts, PartLook,
    Rgb, SIZE_RANGE_PT, SPACING_RANGE_EM, SheetParts, TAPER_RANGE_MM, Texture, TitleStyle,
    WEIGHT_RANGE_MM, clamp_soft, clamp_unit, known_linetype, preset, snap_light,
};
use std::collections::BTreeMap;

const PREFIX: &str = "style.";
const PRESET_KEY: &str = "style.preset";
const PAPER_KEY: &str = "style.paper";
/// The parts of a kind's look a setting may hold: the line and mask parts, the words parts (`font` `sans`/`serif`/
/// `mono`/`cond`, `italic` on or off, `case` `as`/`upper`/`small`, `spacing` 0 to 1 em, `size` 4 to 40 pt) and the
/// line kinds' `taper` (0 to 10 paper mm). Any kind may hold any part; only words kinds draw the words parts and only
/// line kinds the taper.
pub const LOOK_PARTS: [&str; 12] = [
    "color",
    "weight",
    "opacity",
    "linetype",
    "mask",
    "maskscale",
    "font",
    "italic",
    "case",
    "spacing",
    "size",
    "taper",
];

/// The sheet look's parts (spec 2026-12-23-sheet-passage-design), each stored as `style.<part>`.
pub const SHEET_PARTS: [&str; 15] = [
    "fill.mode",
    "fill.color",
    "fill.opacity",
    "fill.edge",
    "texture",
    "overlap.gap",
    "overlap.dashed",
    "overlap.shadow",
    "overlap.covers",
    "overlap.light",
    "overlap.soft",
    "ink.on",
    "ink.wobble",
    "ink.swell",
    "ink.taper",
];

/// The pseudo-kind an own preset files the sheet look's parts under (`["sheet", "fill.mode", "flat"]`).
pub const SHEET_KIND: &str = "sheet";

/// The page look's parts (spec 2026-12-23-sheet-layout-design): the title block, north arrow and scale bar styles,
/// each stored as `style.page.<part>`.
pub const PAGE_PARTS: [&str; 3] = ["title", "north", "bar"];

/// The pseudo-kind the page look's settings live under (`style.page.title`) and an own preset files its parts under
/// (`["page", "title", "banner"]`).
pub const PAGE_KIND: &str = "page";

/// True for a `style.*` key's tail that belongs to the sheet look (a part this version knows or a newer one), never to
/// a kind.
fn sheet_key(rest: &str) -> bool {
    rest == "texture"
        || rest.starts_with("fill.")
        || rest.starts_with("overlap.")
        || rest.starts_with("ink.")
}

/// Kind names a kind's look may not take: they hold the sheet look (or file it in own presets).
const RESERVED_KINDS: [&str; 6] = ["fill", "overlap", "texture", "ink", SHEET_KIND, PAGE_KIND];

/// Index of a note's old colour in its style text (see `normalize_style`).
const STYLE_COLOR_SLOT: usize = 11;
/// Index of a note's type face in its style text (see `normalize_style`).
const STYLE_FONT_SLOT: usize = 10;
/// Index of a note's switches (`f` the old paper backing) in its style text (see `normalize_style`).
const STYLE_FLAGS_SLOT: usize = 8;

fn number(text: &str) -> Option<f64> {
    text.trim().parse::<f64>().ok().filter(|n| n.is_finite())
}

/// The range a numeric look part (`weight` mm, `opacity`, `maskscale`, `spacing` em, `size` pt, `taper` mm) is held
/// to, `None` for other parts.
fn part_range(part: &str) -> Option<(f64, f64)> {
    match part {
        "weight" => Some(WEIGHT_RANGE_MM),
        "opacity" => Some((0.0, 1.0)),
        "maskscale" => Some(MASK_SCALE_RANGE),
        "spacing" => Some(SPACING_RANGE_EM),
        "size" => Some(SIZE_RANGE_PT),
        "taper" => Some(TAPER_RANGE_MM),
        _ => None,
    }
}

/// A numeric look part read from text, held to its range and rounded to 0.001: the one rule for reading a stored
/// value and for checking one about to be written, so the two cannot drift.
fn part_number(part: &str, text: &str) -> Option<f64> {
    let (lo, hi) = part_range(part)?;
    number(text).map(|n| (n.clamp(lo, hi) * 1000.0).round() / 1000.0)
}

/// A sheet-look part read from stored text into `p`: unreadable values leave it unset.
fn read_sheet_part(p: &mut SheetParts, part: &str, text: &str) {
    let n = || number(text);
    match part {
        "fill.mode" => p.fill_mode = FillMode::from_name(text),
        "fill.color" => p.fill_color = Rgb::parse(text),
        "fill.opacity" => p.fill_opacity = n().and_then(clamp_unit),
        "fill.edge" => p.edge = n().and_then(clamp_unit),
        "texture" => p.texture = Texture::from_name(text),
        "overlap.gap" => p.gap = mask_value(text),
        "overlap.dashed" => p.dashed = mask_value(text),
        "overlap.shadow" => p.shadow = mask_value(text),
        "overlap.covers" => p.covers = mask_value(text),
        "overlap.light" => p.light = n().and_then(snap_light).map(f64::from),
        "overlap.soft" => p.soft = n().and_then(clamp_soft).map(f64::from),
        "ink.on" => p.ink_on = mask_value(text),
        "ink.wobble" => p.ink_wobble = n().and_then(clamp_unit),
        "ink.swell" => p.ink_swell = n().and_then(clamp_unit),
        "ink.taper" => p.ink_taper = n().and_then(clamp_unit),
        _ => {}
    }
}

/// A sheet-look value checked and written the way it is stored, or `None` when it is not a value `part` may take.
/// Numbers are held to range (light snapped to a compass point), as they are when read.
fn sheet_stored(part: &str, value: &str) -> Option<String> {
    let n = || number(value);
    match part {
        "fill.mode" => FillMode::from_name(value).map(|m| m.name().to_string()),
        "fill.color" => Rgb::parse(value).map(Rgb::hex),
        "fill.opacity" | "fill.edge" | "ink.wobble" | "ink.swell" | "ink.taper" => {
            n().and_then(clamp_unit).map(crate::short_number)
        }
        "texture" => Texture::from_name(value).map(|t| t.name().to_string()),
        "overlap.gap" | "overlap.dashed" | "overlap.shadow" | "overlap.covers" | "ink.on" => {
            switch_value(value)
        }
        "overlap.light" => n().and_then(snap_light).map(|l| l.to_string()),
        "overlap.soft" => n().and_then(clamp_soft).map(|s| s.to_string()),
        _ => None,
    }
}

/// A page-look part read from stored text into `p`: unreadable values leave it unset.
fn read_page_part(p: &mut PageParts, part: &str, text: &str) {
    match part {
        "title" => p.title = TitleStyle::from_name(text),
        "north" => p.north = NorthStyle::from_name(text),
        "bar" => p.bar = BarStyle::from_name(text),
        _ => {}
    }
}

/// A page-look value checked and written the way it is stored, or `None` when it is not a value `part` may take.
fn page_stored(part: &str, value: &str) -> Option<String> {
    match part {
        "title" => TitleStyle::from_name(value).map(|s| s.name().to_string()),
        "north" => NorthStyle::from_name(value).map(|s| s.name().to_string()),
        "bar" => BarStyle::from_name(value).map(|s| s.name().to_string()),
        _ => None,
    }
}

/// A switch as stored (`1`/`0`), from `1`/`on`/`true` or `0`/`off`/`false`.
fn switch_value(value: &str) -> Option<String> {
    match value.trim() {
        "1" | "on" | "true" => Some("1".into()),
        "0" | "off" | "false" => Some("0".into()),
        _ => None,
    }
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
        let rest = &key[PREFIX.len()..];
        if sheet_key(rest) {
            read_sheet_part(&mut o.sheet, rest, &value);
            continue;
        }
        if let Some(part) = rest
            .strip_prefix(PAGE_KIND)
            .and_then(|r| r.strip_prefix('.'))
        {
            read_page_part(&mut o.page, part, &value);
            continue;
        }
        let Some((kind, part)) = rest.rsplit_once('.') else {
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
            "font" => p.font = Font::from_name(&value),
            "italic" => p.italic = mask_value(&value),
            "case" => p.case = Case::from_name(&value),
            "spacing" => p.spacing_em = part_number(part, &value),
            "size" => p.size_pt = part_number(part, &value),
            "taper" => p.taper_mm = part_number(part, &value),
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
        "weight" | "opacity" | "maskscale" | "spacing" | "size" | "taper" => {
            part_number(part, value).map(crate::short_number)
        }
        "linetype" => Some(value.trim().to_string()).filter(|l| linetype_ok(l)),
        "mask" | "italic" => switch_value(value),
        "font" => Font::from_name(value).map(|f| f.name().to_string()),
        "case" => Case::from_name(value).map(|c| c.name().to_string()),
        _ => None,
    }
}

/// A look part's value checked and written the way a kind's look stores it (see [`LOOK_PARTS`]), or `None` when it
/// is not a value `part` may take: the one rule a layer of your own keeps its look by too.
pub fn look_value(part: &str, value: &str) -> Option<String> {
    stored(part, value)
}

/// The longest kind name, or pattern name after `pat:`, a Map Style setting takes (characters).
pub const MAX_STYLE_NAME: usize = 64;

/// A line type a kind's look may be set to: a built-in one, or `pat:` and a pattern name of at most
/// [`MAX_STYLE_NAME`] characters.
fn linetype_ok(l: &str) -> bool {
    known_linetype(l)
        && l.strip_prefix("pat:")
            .is_none_or(|n| n.chars().count() <= MAX_STYLE_NAME)
}

fn kind_ok(kind: &str) -> bool {
    !kind.is_empty()
        && kind.len() <= MAX_STYLE_NAME
        && !kind.contains('.')
        && kind.chars().all(|c| c.is_ascii_graphic())
        && !RESERVED_KINDS.contains(&kind)
}

/// Actions that set one part of the sheet look (see [`SHEET_PARTS`]: `fill.mode` `none`/`flat`/`depth`/`height`,
/// `fill.color` `#rrggbb`, `fill.opacity` and `fill.edge` 0 to 1, `texture` `none`/`grain`/`wash`/`parchment`/
/// `linen`/`grid`/`rock`, `overlap.gap`/`.dashed`/`.shadow`/`.covers` on or off, `overlap.light` degrees snapped to a
/// compass point, `overlap.soft` 1 to 12, `ink.on` on or off, `ink.wobble`/`.swell`/`.taper` 0 to 1); nothing when
/// unchanged.
pub fn set_sheet_look(doc: &Document, part: &str, value: &str) -> Result<Vec<Action>, DrawError> {
    if !SHEET_PARTS.contains(&part) {
        return Err(DrawError::BadStyle);
    }
    let v = sheet_stored(part, value).ok_or(DrawError::BadStyle)?;
    Ok(blobs::put(doc, &format!("{PREFIX}{part}"), &v))
}

/// Actions that set one part of the page look (see [`PAGE_PARTS`]: `title` `boxed`/`banner`/`minimal`, `north`
/// `arrow`/`rose`/`minimal`, `bar` `blocks`/`line`/`dual`); nothing when unchanged.
pub fn set_page_look(doc: &Document, part: &str, value: &str) -> Result<Vec<Action>, DrawError> {
    if !PAGE_PARTS.contains(&part) {
        return Err(DrawError::BadStyle);
    }
    let v = page_stored(part, value).ok_or(DrawError::BadStyle)?;
    Ok(blobs::put(doc, &format!("{PREFIX}{PAGE_KIND}.{part}"), &v))
}

/// Actions that set one part (see [`LOOK_PARTS`]: `color`, `weight` mm, `opacity`, `linetype`, `mask`, `maskscale`,
/// `font`, `italic`, `case`, `spacing` em, `size` pt, `taper` mm) of a kind's look; nothing when unchanged.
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

/// Actions that put one part (see [`LOOK_PARTS`]) of a kind's look back to its preset's; nothing when it follows it.
pub fn clear_kind_part(doc: &Document, kind: &str, part: &str) -> Result<Vec<Action>, DrawError> {
    if !kind_ok(kind) || !LOOK_PARTS.contains(&part) {
        return Err(DrawError::BadStyle);
    }
    Ok(blobs::remove(doc, &format!("{PREFIX}{kind}.{part}")))
}

/// Actions that put a kind back to its preset's look (every part); nothing for a name that holds the sheet look.
pub fn clear_kind_look(doc: &Document, kind: &str) -> Vec<Action> {
    if RESERVED_KINDS.contains(&kind) {
        return Vec::new();
    }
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

/// Actions that apply a caver's own preset: the built-in `base`, then `paper` and every `(kind, part, value)` on top
/// (the sheet look's parts as `(`[`SHEET_KIND`]`, part, value)`, the page look's as `(`[`PAGE_KIND`]`, part, value)`);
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
        if kind == SHEET_KIND {
            if let (true, Some(v)) = (
                SHEET_PARTS.contains(&part.as_str()),
                sheet_stored(part, value),
            ) {
                target.insert(format!("{PREFIX}{part}"), v);
            }
            continue;
        }
        if kind == PAGE_KIND {
            if let (true, Some(v)) = (
                PAGE_PARTS.contains(&part.as_str()),
                page_stored(part, value),
            ) {
                target.insert(format!("{PREFIX}{PAGE_KIND}.{part}"), v);
            }
            continue;
        }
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
    style_text_flag(style, 'f')
}

/// True when a note's style text has switch `flag` on.
fn style_text_flag(style: &str, flag: char) -> bool {
    style
        .split(';')
        .nth(STYLE_FLAGS_SLOT)
        .is_some_and(|f| f.contains(flag))
}

/// The type face a note's style text names for the working views (`serif`, `mono`; the usual face is empty, so none).
fn style_text_font(style: &str) -> Option<Font> {
    style
        .split(';')
        .nth(STYLE_FONT_SLOT)
        .and_then(Font::from_name)
        .filter(|f| *f != Font::Sans)
}

/// The parts of a drawn thing's own look, in the order [`item_look_text`] gives them.
pub const ITEM_LOOK_PARTS: [&str; 7] = [
    "color",
    "weight",
    "opacity",
    "mask",
    "maskscale",
    "font",
    "italic",
];

/// Actions that set (or, with `""`, clear back to By Kind) one part of a drawn thing's own look: `color` `#rrggbb`,
/// `weight` paper mm, `opacity` 0 to 1, `mask` on or off, `maskscale` 1 to 3, `font` `sans`/`serif`/`mono`/`cond`,
/// `italic` on or off.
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
        "font" if clear => (Field::FeatureFont, Value::Text(String::new())),
        "font" => (
            Field::FeatureFont,
            Value::Text(stored("font", value).ok_or(DrawError::BadStyle)?),
        ),
        "italic" if clear => (Field::FeatureItalic, Value::Text(String::new())),
        "italic" => (
            Field::FeatureItalic,
            Value::Text(stored("italic", value).ok_or(DrawError::BadStyle)?),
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
    Ok(out)
}

/// A drawn thing's own look as `#rrggbb;mm;opacity;mask;maskscale;font;italic` (mask and italic `1`/`0`), each empty
/// when By Kind (a note's old style colour, a leader's old paper backing, and a note's working-view font and italic
/// count: they are the sheet's fallback).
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
    let font = Font::from_name(&e.text(Field::FeatureFont))
        .or_else(|| style_text_font(&style))
        .map_or("", Font::name);
    let italic = match mask_value(&e.text(Field::FeatureItalic)) {
        Some(true) => "1",
        Some(false) => "0",
        None if style_text_flag(&style, 'i') => "1",
        None => "",
    };
    format!(
        "{color};{};{};{mask};{};{font};{italic}",
        n(Field::FeatureWeight),
        n(Field::FeatureOpacity),
        n(Field::FeatureMaskScale)
    )
}

/// Actions that give each of `to` the own look of `from` (every part of [`ITEM_LOOK_PARTS`], as [`item_look_text`]
/// reads it; a part `from` takes By Kind is cleared to By Kind on the target). `from` itself is skipped. Every target
/// must be a drawn thing.
pub fn copy_item_look(doc: &Document, from: Id, to: &[Id]) -> Result<Vec<Action>, DrawError> {
    drawn_in(doc, from).ok_or(DrawError::NoStations)?;
    let src = doc.entity(from).ok_or(DrawError::NoStations)?;
    let text = item_look_text(src);
    let values: Vec<&str> = text.split(';').collect();
    let mut out = Vec::new();
    for &id in to.iter().filter(|&&id| id != from) {
        // a target that is not words (a wall, a symbol) takes no font or italic: those parts are left as they are
        let words = drawn_in(doc, id).is_some_and(|(_, k)| cave_style::is_words_kind(k.trim()));
        for (part, value) in ITEM_LOOK_PARTS.iter().zip(values.iter()) {
            if !words && matches!(*part, "font" | "italic") {
                continue;
            }
            out.extend(set_item_look(doc, id, part, value)?);
        }
    }
    Ok(out)
}

/// Actions that make a drawn thing's own look its kind's look: each part it sets is written into its kind's Map Style
/// settings (`style.<kind>.<part>`) and cleared on the thing, which goes back to By Kind. Parts it leaves By Kind are
/// untouched. A note's old style colour, backing, font and italic are written to the kind too, but stay in its style
/// text (the working views' look), so they still read as its own afterwards.
pub fn item_look_to_kind(doc: &Document, id: Id) -> Result<Vec<Action>, DrawError> {
    let (_, kind) = drawn_in(doc, id).ok_or(DrawError::NoStations)?;
    let e = doc.entity(id).ok_or(DrawError::NoStations)?;
    let kind = kind.trim();
    if !kind_ok(kind) {
        return Err(DrawError::BadStyle);
    }
    let text = item_look_text(e);
    let mut out = Vec::new();
    for (part, value) in ITEM_LOOK_PARTS.iter().zip(text.split(';')) {
        if value.is_empty() {
            continue;
        }
        out.extend(set_kind_look(doc, kind, part, value)?);
        out.extend(set_item_look(doc, id, part, "")?);
    }
    Ok(out)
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
