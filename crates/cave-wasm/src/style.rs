//! Map Style doors (spec 2026-12-22-map-style-design): the resolved palette and the edits that change the style.

use crate::{DOC, record_edit};
use cave_style::{
    Ink, KindLook, Overrides, PALETTE, PX_PER_MM, default_look, family_key, preset_or_default,
    symbol_look,
};
use wasm_bindgen::prelude::*;

pub(crate) fn overrides() -> Overrides {
    DOC.with(|d| {
        d.borrow()
            .as_ref()
            .map(cave_draw::map_style)
            .unwrap_or_default()
    })
}

/// A linetype's paper pattern in mm (a caver's own pattern has none here: the viewer lays its marks out).
fn pattern_of(linetype: &str) -> Vec<f64> {
    cave_style::linetype_from_name(linetype).map_or_else(Vec::new, |lt| lt.paper_mm().to_vec())
}

fn entry(
    key: &str,
    label: &str,
    ink: Ink,
    look: &KindLook,
    base: &KindLook,
    under: f64,
    layer: &str,
) -> serde_json::Value {
    serde_json::json!({
        "key": key, "label": label, "ink": ink,
        "color": look.color.hex(), "mm": look.mm_rounded(), "weight": look.weight_mm * PX_PER_MM,
        "opacity": look.opacity, "linetype": look.linetype, "pattern": pattern_of(&look.linetype),
        "mask": look.mask, "maskScale": look.mask_scale,
        // words parts (drawn only for words kinds) and the taper (drawn only for line kinds) are on every entry, with
        // their defaults where they do not apply; `words` and `line` say which apply
        "font": look.font.name(), "italic": look.italic, "case": look.case.name(),
        "spacing": look.spacing_em, "sizePt": look.size_pt, "taperMm": look.taper_mm,
        "words": cave_style::is_words_kind(key), "line": cave_style::is_line_kind(key),
        "under_opacity": under, "layer": layer,
        // the built-in look, which no Map Style changes: the working views draw with it, only sheets take the style
        "base": {
            "weight": base.weight_mm * PX_PER_MM, "opacity": base.opacity,
            "pattern": pattern_of(&base.linetype),
        },
    })
}

/// The open cave's resolved palette as JSON: every kind, then every point symbol (its family's look, then its own).
#[wasm_bindgen]
pub fn palette() -> String {
    let o = overrides();
    let p = preset_or_default(&o.preset);
    let mut all: Vec<serde_json::Value> = PALETTE
        .iter()
        .map(|s| {
            let base = default_look(s);
            let look = o.apply(s.key, p.kind_look(s.key, base.clone(), s.ink));
            entry(
                s.key,
                s.label,
                s.ink,
                &look,
                &base,
                s.under_opacity,
                s.layer,
            )
        })
        .collect();
    for sym in cave_symbols::catalogue() {
        let ink = cave_style::symbol_ink_of(&sym.key, &sym.category);
        let base = symbol_look(&sym.category);
        let fam = o.apply(&family_key(&sym.category), p.look(base.clone(), ink));
        let look = o.apply(&sym.key, fam);
        all.push(entry(
            &sym.key, &sym.name, ink, &look, &base, 0.4, &sym.layer,
        ));
    }
    serde_json::to_string(&all).unwrap_or_else(|_| "[]".into())
}

/// A resolved look's parts as the palette sends them (`color`, `mm`, `weight`, `opacity`, `linetype`, `pattern`,
/// `mask`, `maskScale`, `font`, `italic`, `case`, `spacing`, `sizePt`, `taperMm`).
pub(crate) fn look_parts(look: &KindLook) -> serde_json::Map<String, serde_json::Value> {
    let v = serde_json::json!({
        "color": look.color.hex(), "mm": look.mm_rounded(), "weight": look.weight_mm * PX_PER_MM,
        "opacity": look.opacity, "linetype": look.linetype, "pattern": pattern_of(&look.linetype),
        "mask": look.mask, "maskScale": look.mask_scale,
        "font": look.font.name(), "italic": look.italic, "case": look.case.name(),
        "spacing": look.spacing_em, "sizePt": look.size_pt, "taperMm": look.taper_mm,
    });
    match v {
        serde_json::Value::Object(m) => m,
        _ => serde_json::Map::new(),
    }
}

/// The look parts set in `p` only, named as [`look_parts`] names them (a profile or section default layer's own parts).
fn set_parts(p: &cave_style::PartLook) -> serde_json::Map<String, serde_json::Value> {
    let mut m = serde_json::Map::new();
    let mut put = |k: &str, v: serde_json::Value| {
        m.insert(k.into(), v);
    };
    if let Some(c) = p.color {
        put("color", c.hex().into());
    }
    if let Some(w) = p.weight_mm {
        put("mm", ((w * 1000.0).round() / 1000.0).into());
        put("weight", (w * PX_PER_MM).into());
    }
    if let Some(o) = p.opacity {
        put("opacity", o.into());
    }
    if let Some(lt) = &p.linetype {
        put("linetype", lt.clone().into());
        put("pattern", pattern_of(lt).into());
    }
    if let Some(v) = p.mask {
        put("mask", v.into());
    }
    if let Some(v) = p.mask_scale {
        put("maskScale", v.into());
    }
    if let Some(v) = p.font {
        put("font", v.name().into());
    }
    if let Some(v) = p.italic {
        put("italic", v.into());
    }
    if let Some(v) = p.case {
        put("case", v.name().into());
    }
    if let Some(v) = p.spacing_em {
        put("spacing", v.into());
    }
    if let Some(v) = p.size_pt {
        put("sizePt", v.into());
    }
    if let Some(v) = p.taper_mm {
        put("taperMm", v.into());
    }
    m
}

/// Every layer's resolved look as JSON `{"<layer id>": {"kind": "wall" | null, "own": bool, "color", "mm", "weight",
/// "opacity", "linetype", "pattern", "mask", "maskScale", "font", "italic", "case", "spacing", "sizePt", "taperMm"}}`
/// (the look parts as in [`palette`]): each default layer that has a look (exactly its kind's palette look) and every
/// layer of your own (its fields over the preset's plain look). Sheets draw a thing on a layer of your own in that
/// layer's look, then the thing's own look on top; a thing on its default layer keeps its palette entry. A default layer
/// other type keys fall under also lists them as `members` (`symfam-formations`: `["sym-stalactite", ...]`), so the
/// web finds a point symbol's layer (and its viewframe overrides) from its type. `plane` is the view its things are
/// drawn in (`plan`, `profile`, `section`; `null` for a survey layer); a drawn default layer (Plan, Profile or Sections)
/// also gives `parts`, only the look parts set on it, which a sheet lays over the thing's kind look (the scene names a
/// profile or section layer beside each thing drawn there; a plan thing's is its kind's default).
#[wasm_bindgen]
pub fn layer_looks() -> String {
    let (all, members) = DOC.with(|d| {
        d.borrow()
            .as_ref()
            .map(|doc| {
                (
                    cave_layers::layer_looks(doc),
                    cave_layers::kind_members(doc),
                )
            })
            .unwrap_or_default()
    });
    // each kind's other type keys (a point symbol's under its family's layer)
    let mut by_kind: std::collections::BTreeMap<String, Vec<String>> = Default::default();
    for (ty, k) in members {
        by_kind.entry(k).or_default().push(ty);
    }
    let out: serde_json::Map<String, serde_json::Value> = all
        .into_iter()
        .map(|l| {
            let mut m = look_parts(&l.look);
            if let Some(ms) = l.kind.as_ref().and_then(|k| by_kind.get(k)) {
                m.insert("members".into(), ms.clone().into());
            }
            m.insert(
                "kind".into(),
                l.kind.map_or(serde_json::Value::Null, Into::into),
            );
            m.insert("own".into(), l.own.into());
            m.insert(
                "plane".into(),
                l.plane.map_or(serde_json::Value::Null, |p| p.key().into()),
            );
            if !l.own && l.plane.is_some() {
                m.insert("parts".into(), set_parts(&l.parts).into());
            }
            (l.id.to_string(), serde_json::Value::Object(m))
        })
        .collect();
    serde_json::Value::Object(out).to_string()
}

/// The cave's Map Style for the Map Style panel as JSON: preset, whether anything differs from it, paper, and which
/// kinds are changed.
#[wasm_bindgen]
pub fn map_style() -> String {
    let o = overrides();
    let p = preset_or_default(&o.preset);
    let kinds: serde_json::Map<String, serde_json::Value> = o
        .kinds
        .keys()
        .map(|k| (k.clone(), serde_json::json!(true)))
        .collect();
    serde_json::json!({
        "preset": p.name,
        "changed": o.paper.is_some()
            || !o.kinds.is_empty()
            || !o.sheet.is_empty()
            || !o.page.is_empty(),
        "paper": o.paper.unwrap_or(p.paper).hex(),
        "changedKinds": kinds,
        "presets": cave_style::PRESETS.iter().map(|p| p.name).collect::<Vec<_>>(),
    })
    .to_string()
}

/// The cave's own Map Style changes by kind as JSON `{kind: {color?, mm?, opacity?, linetype?, mask?, maskScale?,
/// font?, italic?, case?, spacing?, sizePt?, taperMm?}}`,
/// plus, when the cave changed the sheet look, `sheet: {"fill.mode": "flat", "overlap.gap": "1", ...}` (each part it
/// set, as stored text) and, when it changed the page look, `page: {"title": "banner", ...}`: only the parts the cave set, so they can be saved as the caver's own preset.
#[wasm_bindgen]
pub fn map_style_parts() -> String {
    let o = overrides();
    let mut kinds: serde_json::Map<String, serde_json::Value> = o
        .kinds
        .iter()
        .map(|(k, p)| {
            let mut m = serde_json::Map::new();
            if let Some(c) = p.color {
                m.insert("color".into(), c.hex().into());
            }
            if let Some(w) = p.weight_mm {
                m.insert("mm".into(), w.into());
            }
            if let Some(a) = p.opacity {
                m.insert("opacity".into(), a.into());
            }
            if let Some(l) = &p.linetype {
                m.insert("linetype".into(), l.clone().into());
            }
            if let Some(b) = p.mask {
                m.insert("mask".into(), b.into());
            }
            if let Some(s) = p.mask_scale {
                m.insert("maskScale".into(), s.into());
            }
            if let Some(f) = p.font {
                m.insert("font".into(), f.name().into());
            }
            if let Some(i) = p.italic {
                m.insert("italic".into(), i.into());
            }
            if let Some(c) = p.case {
                m.insert("case".into(), c.name().into());
            }
            if let Some(s) = p.spacing_em {
                m.insert("spacing".into(), s.into());
            }
            if let Some(s) = p.size_pt {
                m.insert("sizePt".into(), s.into());
            }
            if let Some(t) = p.taper_mm {
                m.insert("taperMm".into(), t.into());
            }
            (k.clone(), serde_json::Value::Object(m))
        })
        .collect();
    let sheet = sheet_parts_text(&o.sheet);
    if !sheet.is_empty() {
        kinds.insert(
            cave_draw::SHEET_KIND.into(),
            serde_json::Value::Object(sheet),
        );
    }
    let page: serde_json::Map<String, serde_json::Value> = [
        ("title", o.page.title.map(|s| s.name())),
        ("north", o.page.north.map(|s| s.name())),
        ("bar", o.page.bar.map(|s| s.name())),
    ]
    .into_iter()
    .filter_map(|(k, v)| v.map(|v| (k.to_string(), v.into())))
    .collect();
    if !page.is_empty() {
        kinds.insert(cave_draw::PAGE_KIND.into(), serde_json::Value::Object(page));
    }
    serde_json::Value::Object(kinds).to_string()
}

/// The sheet look's parts a cave set, by part name, as the text they are stored as.
fn sheet_parts_text(p: &cave_style::SheetParts) -> serde_json::Map<String, serde_json::Value> {
    let switch = |b: bool| if b { "1" } else { "0" }.to_string();
    let num = |x: f64| format!("{x}");
    [
        ("fill.mode", p.fill_mode.map(|m| m.name().to_string())),
        ("fill.color", p.fill_color.map(cave_style::Rgb::hex)),
        ("fill.opacity", p.fill_opacity.map(num)),
        ("fill.edge", p.edge.map(num)),
        ("texture", p.texture.map(|t| t.name().to_string())),
        ("overlap.gap", p.gap.map(switch)),
        ("overlap.dashed", p.dashed.map(switch)),
        ("overlap.shadow", p.shadow.map(switch)),
        ("overlap.covers", p.covers.map(switch)),
        ("overlap.light", p.light.map(num)),
        ("overlap.soft", p.soft.map(num)),
        ("ink.on", p.ink_on.map(switch)),
        ("ink.wobble", p.ink_wobble.map(num)),
        ("ink.swell", p.ink_swell.map(num)),
        ("ink.taper", p.ink_taper.map(num)),
    ]
    .into_iter()
    .filter_map(|(k, v)| v.map(|v| (k.to_string(), v.into())))
    .collect()
}

/// The open cave's sheet look as JSON: its preset's, with the cave's own settings on top, each in range.
/// `{fillMode, fillColor, fillOpacity, edge, texture, overlap: {gap, dashed, shadow, covers, light, soft},
/// ink: {on, wobble, swell, taper}}`.
#[wasm_bindgen]
pub fn sheet_look() -> String {
    serde_json::to_string(&cave_style::resolve_sheet_look(&overrides()))
        .unwrap_or_else(|_| "{}".into())
}

/// Applies `make` to the open cave as one edit on the settings history.
fn settings_edit(
    make: impl FnOnce(&cave_doc::Document) -> Result<Vec<cave_doc::Action>, cave_draw::DrawError>,
) -> String {
    let result = DOC.with(|d| {
        let mut slot = d.borrow_mut();
        let doc = slot.as_mut().ok_or("no cave is open")?;
        let actions = make(doc).map_err(|e| format!("{e:?}"))?;
        if actions.is_empty() {
            return Ok(());
        }
        let edit = doc.edit(actions).map_err(|e| format!("{e:?}"))?;
        record_edit("settings", &edit);
        Ok::<(), String>(())
    });
    match result {
        Ok(()) => "ok".into(),
        Err(e) => format!("error: {e}"),
    }
}

/// Sets one part (`color`, `weight` mm, `opacity`, `linetype`, `mask`, `maskscale`, `font` `sans|serif|mono|cond`,
/// `italic` `1`/`0`, `case` `as|upper|small`, `spacing` 0 to 1 em, `size` 4 to 40 pt, `taper` 0 to 10 mm) of a kind's
/// look. One undo step in Settings. Returns `ok` or `error: ...`.
#[wasm_bindgen]
pub fn set_kind_look(kind: &str, part: &str, value: &str) -> String {
    settings_edit(|doc| cave_draw::set_kind_look(doc, kind, part, value))
}

/// Sets one part of the sheet look (`fill.mode`, `fill.color`, `fill.opacity`, `fill.edge`, `texture`,
/// `overlap.gap|dashed|shadow|covers` `1`/`0`, `overlap.light` degrees, `overlap.soft` 1 to 12, `ink.on` `1`/`0`,
/// `ink.wobble|swell|taper` 0 to 1). One undo step in Settings. Returns `ok` or `error: ...`.
#[wasm_bindgen]
pub fn set_sheet_look(part: &str, value: &str) -> String {
    settings_edit(|doc| cave_draw::set_sheet_look(doc, part, value))
}

/// The open cave's page look as JSON: its preset's, with the cave's own settings on top.
/// `{title: "boxed"|"banner"|"minimal", north: "arrow"|"rose"|"minimal", bar: "blocks"|"line"|"dual"}`.
#[wasm_bindgen]
pub fn page_look() -> String {
    serde_json::to_string(&cave_style::resolve_page_look(&overrides()))
        .unwrap_or_else(|_| "{}".into())
}

/// Sets one part of the page look (`title` `boxed|banner|minimal`, `north` `arrow|rose|minimal`, `bar`
/// `blocks|line|dual`). One undo step in Settings. Returns `ok` or `error: ...`.
#[wasm_bindgen]
pub fn set_page_look(part: &str, value: &str) -> String {
    settings_edit(|doc| cave_draw::set_page_look(doc, part, value))
}

/// Puts a kind back to its preset's look. One undo step in Settings.
#[wasm_bindgen]
pub fn clear_kind_look(kind: &str) -> String {
    settings_edit(|doc| Ok(cave_draw::clear_kind_look(doc, kind)))
}

/// Sets the paper colour (`#rrggbb`). One undo step in Settings.
#[wasm_bindgen]
pub fn set_paper(color: &str) -> String {
    settings_edit(|doc| cave_draw::set_paper(doc, color))
}

/// Starts the style afresh from a built-in preset. One undo step in Settings.
#[wasm_bindgen]
pub fn apply_preset(name: &str) -> String {
    settings_edit(|doc| cave_draw::apply_preset(doc, name))
}

/// Applies a caver's own preset given as JSON `{base, paper?, parts:[[kind, part, value], …]}`. One undo step.
#[wasm_bindgen]
pub fn apply_own_preset(json: &str) -> String {
    #[derive(serde::Deserialize)]
    struct Own {
        base: String,
        paper: Option<String>,
        #[serde(default)]
        parts: Vec<(String, String, String)>,
    }
    let Ok(own) = serde_json::from_str::<Own>(json) else {
        return "error: not a preset".into();
    };
    settings_edit(|doc| {
        cave_draw::apply_own_preset(doc, &own.base, own.paper.as_deref(), &own.parts)
    })
}

/// The histories a line's own look may be set in: only the Sheet panel's, since the look shows only on sheets.
const LOOK_SCOPES: &[&str] = &["sheets"];

/// Sets (or with `""` clears to By Kind) one part (`color`, `weight`, `opacity`, `mask`, `maskscale`, `font`,
/// `italic`) of a drawn
/// line's own look, recorded as one undo step in `scope`'s history (only `sheets`): the Sheet panel sets a line's look
/// from what is picked on a sheet, so its Undo takes it back and the Map's does not.
#[wasm_bindgen]
pub fn set_line_look_in(scope: &str, id: &str, part: &str, value: &str) -> String {
    if !LOOK_SCOPES.contains(&scope) {
        return "error: a line's own look is set in the sheets history only".into();
    }
    let Ok(line) = id.parse::<cave_id::Id>() else {
        return "error: no such line".into();
    };
    let result = DOC.with(|d| {
        let mut slot = d.borrow_mut();
        let doc = slot.as_mut().ok_or("no cave is open")?;
        let actions =
            cave_draw::set_item_look(doc, line, part, value).map_err(|e| format!("{e:?}"))?;
        if actions.is_empty() {
            return Ok::<(), String>(());
        }
        let edit = doc.edit(actions).map_err(|e| format!("{e:?}"))?;
        record_edit(scope, &edit);
        Ok::<(), String>(())
    });
    match result {
        Ok(()) => "ok".into(),
        Err(e) => format!("error: {e}"),
    }
}

/// Copy look: gives each drawn thing in `to_ids_json` (a JSON array of ids) the own look of `from_id` (colour, weight,
/// opacity, mask, mask size, font, italic; a part `from_id` takes By Kind is copied as By Kind). One undo step in
/// `sheets`, since the look shows only on sheets. Returns `ok` or `error: ...`; nothing changes on an error.
#[wasm_bindgen]
pub fn copy_item_look(from_id: &str, to_ids_json: &str) -> String {
    let Ok(from) = from_id.parse::<cave_id::Id>() else {
        return "error: no such line".into();
    };
    let Ok(texts) = serde_json::from_str::<Vec<String>>(to_ids_json) else {
        return "error: not a list of ids".into();
    };
    let Ok(to) = texts
        .iter()
        .map(|t| t.parse::<cave_id::Id>())
        .collect::<Result<Vec<_>, _>>()
    else {
        return "error: no such line".into();
    };
    let result = DOC.with(|d| {
        let mut slot = d.borrow_mut();
        let doc = slot.as_mut().ok_or("no cave is open")?;
        let actions = cave_draw::copy_item_look(doc, from, &to).map_err(|e| format!("{e:?}"))?;
        if actions.is_empty() {
            return Ok::<(), String>(());
        }
        let edit = doc.edit(actions).map_err(|e| format!("{e:?}"))?;
        record_edit("sheets", &edit);
        Ok::<(), String>(())
    });
    match result {
        Ok(()) => "ok".into(),
        Err(e) => format!("error: {e}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::layers::item_look_to_layer;
    use crate::{add_map_line, line_info, map_lines, open_demo, undo};

    const CAVE: &str = r#"{"unit":"m","name":"t","shots":[
        {"from":"A","to":"B","distance":10,"azimuth":0,"inclination":0,"left":1,"right":1},
        {"from":"B","to":"C","distance":8,"azimuth":90,"inclination":-5}]}"#;

    fn entry_of(key: &str) -> serde_json::Value {
        let all: Vec<serde_json::Value> = serde_json::from_str(&palette()).unwrap();
        all.into_iter().find(|e| e["key"] == key).unwrap()
    }

    fn style_now() -> serde_json::Value {
        serde_json::from_str(&map_style()).unwrap()
    }

    #[test]
    fn every_palette_entry_says_its_whole_look() {
        open_demo(CAVE);
        let all: Vec<serde_json::Value> = serde_json::from_str(&palette()).unwrap();
        assert_eq!(all.len(), PALETTE.len() + cave_symbols::catalogue().len());
        for e in &all {
            for f in [
                "key",
                "label",
                "ink",
                "color",
                "mm",
                "weight",
                "opacity",
                "linetype",
                "pattern",
                "mask",
                "maskScale",
                "font",
                "italic",
                "case",
                "spacing",
                "sizePt",
                "taperMm",
                "words",
                "line",
                "under_opacity",
                "layer",
            ] {
                assert!(!e[f].is_null(), "{} lacks {f}", e["key"]);
            }
            let c = e["color"].as_str().unwrap();
            assert!(c.starts_with('#') && c.len() == 7, "{c}");
            let mm = e["mm"].as_f64().unwrap();
            let w = e["weight"].as_f64().unwrap();
            assert!((w - mm * PX_PER_MM).abs() < 0.01, "{}", e["key"]);
        }
    }

    #[test]
    fn the_built_in_look_ignores_the_map_style() {
        open_demo(CAVE);
        let before = entry_of("wall")["base"].clone();
        assert!(before["weight"].as_f64().unwrap() > 0.0);
        assert!(before["pattern"].is_array());
        assert_eq!(set_kind_look("wall", "weight", "0.9"), "ok");
        assert_eq!(set_kind_look("wall", "opacity", "0.3"), "ok");
        assert_eq!(apply_preset("Blueprint"), "ok");
        assert_eq!(entry_of("wall")["base"], before);
        assert!(undo("settings") && undo("settings") && undo("settings"));
    }

    #[test]
    fn style_edits_are_settings_steps_and_show_in_the_palette() {
        open_demo(CAVE);
        let s = style_now();
        assert_eq!(s["preset"], "Classic ink");
        assert_eq!(s["changed"], false);
        assert!(s["presets"].as_array().unwrap().len() >= 2);
        assert_eq!(set_kind_look("wall", "color", "#123456"), "ok");
        assert_eq!(entry_of("wall")["color"], "#123456");
        assert_eq!(style_now()["changedKinds"]["wall"], true);
        assert_eq!(style_now()["changed"], true);
        assert!(set_kind_look("wall", "color", "blue").starts_with("error"));
        assert!(undo("settings"));
        assert_eq!(style_now()["changed"], false);

        assert_eq!(set_kind_look("wall", "weight", "0.5"), "ok");
        assert_eq!(entry_of("wall")["mm"], 0.5);
        assert_eq!(clear_kind_look("wall"), "ok");
        assert!(style_now()["changedKinds"].get("wall").is_none());
        assert!(undo("settings"), "clearing is one step");
        assert_eq!(style_now()["changedKinds"]["wall"], true);

        assert_eq!(set_paper("#fafafa"), "ok");
        assert_eq!(style_now()["paper"], "#fafafa");
        assert!(undo("settings"));

        assert_eq!(apply_preset("Blueprint"), "ok");
        assert_eq!(style_now()["preset"], "Blueprint");
        assert!(undo("settings"));
        assert_eq!(
            apply_own_preset(
                r##"{"base":"Classic ink","paper":"#eeeeee","parts":[["ledge","color","#00ff00"]]}"##
            ),
            "ok"
        );
        assert_eq!(entry_of("ledge")["color"], "#00ff00");
        assert_eq!(style_now()["paper"], "#eeeeee");
        assert!(apply_own_preset("nope").starts_with("error"));
    }

    #[test]
    fn the_caves_own_parts_read_back_by_kind() {
        open_demo(CAVE);
        assert_eq!(map_style_parts(), "{}");
        assert_eq!(set_kind_look("wall", "color", "#123456"), "ok");
        assert_eq!(set_kind_look("wall", "weight", "0.5"), "ok");
        assert_eq!(set_kind_look("label", "mask", "1"), "ok");
        let parts: serde_json::Value = serde_json::from_str(&map_style_parts()).unwrap();
        assert_eq!(parts["wall"]["color"], "#123456");
        assert_eq!(parts["wall"]["mm"], 0.5);
        assert!(
            parts["wall"].get("opacity").is_none(),
            "only what the cave set"
        );
        assert_eq!(parts["label"]["mask"], true);
    }

    fn sheet_now() -> serde_json::Value {
        serde_json::from_str(&sheet_look()).unwrap()
    }

    #[test]
    fn the_sheet_look_reads_resolved_and_sets_as_settings_steps() {
        open_demo(CAVE);
        let l = sheet_now();
        assert_eq!(l["fillMode"], "none");
        assert_eq!(l["texture"], "none");
        assert_eq!(l["overlap"]["gap"], true);
        assert_eq!(l["overlap"]["dashed"], true);
        assert_eq!(l["overlap"]["shadow"], false);
        assert_eq!(l["overlap"]["light"], 315);
        assert_eq!(l["overlap"]["soft"], 5);
        for f in ["fillColor", "fillOpacity", "edge"] {
            assert!(!l[f].is_null(), "{f}");
        }
        assert_eq!(style_now()["changed"], false);

        assert_eq!(set_sheet_look("fill.mode", "depth"), "ok");
        assert_eq!(sheet_now()["fillMode"], "depth");
        assert_eq!(style_now()["changed"], true, "a sheet setting is a change");
        assert!(set_sheet_look("fill.mode", "rainbow").starts_with("error"));
        assert!(set_sheet_look("glow", "1").starts_with("error"));
        assert!(undo("settings"), "one step in Settings");
        assert_eq!(sheet_now()["fillMode"], "none");
        assert_eq!(style_now()["changed"], false);

        assert_eq!(apply_preset("Blueprint"), "ok");
        let b = sheet_now();
        assert_eq!(b["fillMode"], "flat");
        assert_eq!(b["fillColor"], "#1d4f80");
        assert_eq!(b["overlap"]["covers"], true);
        assert_eq!(
            style_now()["changed"],
            false,
            "a preset's own look is no change"
        );
    }

    #[test]
    fn the_sheet_look_saves_with_an_own_preset() {
        open_demo(CAVE);
        assert_eq!(set_sheet_look("texture", "grain"), "ok");
        assert_eq!(set_sheet_look("overlap.shadow", "1"), "ok");
        assert_eq!(set_sheet_look("fill.opacity", "0.35"), "ok");
        let parts: serde_json::Value = serde_json::from_str(&map_style_parts()).unwrap();
        let sheet = &parts[cave_draw::SHEET_KIND];
        assert_eq!(sheet["texture"], "grain");
        assert_eq!(sheet["overlap.shadow"], "1");
        assert_eq!(sheet["fill.opacity"], "0.35");
        assert!(sheet.get("fill.mode").is_none(), "only what the cave set");
        // the web saves them as [sheet, part, value] and applies them back
        let triples: Vec<(String, String, String)> = sheet
            .as_object()
            .unwrap()
            .iter()
            .map(|(k, v)| {
                (
                    cave_draw::SHEET_KIND.to_string(),
                    k.clone(),
                    v.as_str().unwrap().to_string(),
                )
            })
            .collect();
        assert_eq!(apply_preset("Classic ink"), "ok");
        assert_eq!(sheet_now()["texture"], "none");
        let own = serde_json::json!({"base": "Classic ink", "parts": triples}).to_string();
        assert_eq!(apply_own_preset(&own), "ok");
        let l = sheet_now();
        assert_eq!(l["texture"], "grain");
        assert_eq!(l["overlap"]["shadow"], true);
        assert_eq!(l["fillOpacity"], 0.35);
    }

    /// Moves the drawn things `ids` onto a new layer of their own called `name`; gives its id.
    fn new_layer_from(ids: &[&str], name: &str) -> String {
        let ids: Vec<cave_id::Id> = ids.iter().map(|i| i.parse().unwrap()).collect();
        let layer = cave_id::Id::from_name(name);
        DOC.with(|d| {
            let mut slot = d.borrow_mut();
            let doc = slot.as_mut().unwrap();
            let actions = cave_layers::new_from(doc, &ids, name, layer).unwrap();
            doc.edit(actions).unwrap();
        });
        layer.to_string()
    }

    fn layer_looks_now() -> serde_json::Map<String, serde_json::Value> {
        match serde_json::from_str(&layer_looks()).unwrap() {
            serde_json::Value::Object(m) => m,
            _ => panic!("an object"),
        }
    }

    #[test]
    fn a_default_layers_look_is_its_kinds_palette_look() {
        open_demo(include_str!(
            "../../cave-survey/tests/golden/PitfallCave.json"
        ));
        assert_eq!(apply_preset("Field sketch"), "ok");
        assert_eq!(set_kind_look("wall", "color", "#335577"), "ok");
        assert_eq!(set_kind_look("text", "font", "serif"), "ok");
        let looks = layer_looks_now();
        let parts = [
            "color",
            "mm",
            "weight",
            "opacity",
            "linetype",
            "pattern",
            "mask",
            "maskScale",
            "font",
            "italic",
            "case",
            "spacing",
            "sizePt",
            "taperMm",
        ];
        let mut compared = 0;
        for s in PALETTE {
            let id = cave_layers::default_layer_id(s.key).to_string();
            let Some(l) = looks.get(&id) else { continue };
            assert_eq!(l["kind"], s.key);
            assert_eq!(l["own"], false);
            let e = entry_of(s.key);
            for p in parts {
                assert_eq!(l[p], e[p], "{}: {p}", s.key);
            }
            compared += 1;
        }
        assert!(compared > 20, "the palette kinds have default layers");
        assert_eq!(
            looks[&cave_layers::default_layer_id("wall").to_string()]["color"],
            "#335577"
        );
    }

    #[test]
    fn a_line_on_a_layer_of_its_own_says_so_and_takes_that_layers_look() {
        open_demo(CAVE);
        assert_eq!(
            add_map_line("wall", "[[0,5],[2,5],[4,5]]", "", false, true, "", ""),
            "ok"
        );
        let lines: Vec<serde_json::Value> = serde_json::from_str(&map_lines(true, "")).unwrap();
        let id = lines[0]["id"].as_str().unwrap().to_string();
        // on its default layer: no `layer` in the scene (unchanged JSON), line info names Walls
        assert!(lines[0].get("layer").is_none());
        let info: serde_json::Value = serde_json::from_str(&line_info(&id)).unwrap();
        assert_eq!(
            info["layer"],
            cave_layers::default_layer_id("wall").to_string()
        );
        let layer = new_layer_from(&[&id], "Upper");
        let lines: Vec<serde_json::Value> = serde_json::from_str(&map_lines(true, "")).unwrap();
        assert_eq!(lines[0]["layer"], layer.as_str());
        let info: serde_json::Value = serde_json::from_str(&line_info(&id)).unwrap();
        assert_eq!(info["layer"], layer.as_str());
        let own = &layer_looks_now()[&layer];
        assert_eq!(own["own"], true);
        assert!(own["kind"].is_null());
        // made from Walls, so it starts in the wall look
        assert_eq!(own["color"], entry_of("wall")["color"]);
    }

    #[test]
    fn a_symbols_own_look_wins_over_its_familys() {
        open_demo(CAVE);
        let cat = cave_symbols::catalogue();
        let (sym, sibling) = cat
            .iter()
            .find_map(|a| {
                cat.iter()
                    .find(|b| b.category == a.category && b.key != a.key)
                    .map(|b| (a, b))
            })
            .expect("a family with two symbols");
        assert_eq!(
            set_kind_look(&family_key(&sym.category), "color", "#0000aa"),
            "ok"
        );
        assert_eq!(set_kind_look(&sym.key, "color", "#bb0000"), "ok");
        assert_eq!(entry_of(&sym.key)["color"], "#bb0000", "its own look");
        assert_eq!(
            entry_of(&sibling.key)["color"],
            "#0000aa",
            "the family's look"
        );
    }

    #[test]
    fn a_line_carries_its_own_look() {
        open_demo(CAVE);
        assert_eq!(
            add_map_line("wall", "[[0,5],[2,5],[4,5]]", "", false, true, "", ""),
            "ok"
        );
        let lines: Vec<serde_json::Value> = serde_json::from_str(&map_lines(true, "")).unwrap();
        let id = lines[0]["id"].as_str().unwrap().to_string();
        assert_eq!(lines[0]["look"], ";;;;;;");
        assert_eq!(set_line_look_in("sheets", &id, "color", "#ff0000"), "ok");
        let info: serde_json::Value = serde_json::from_str(&line_info(&id)).unwrap();
        assert!(info["look"].as_str().unwrap().starts_with("#ff0000;"));
        let lines: Vec<serde_json::Value> = serde_json::from_str(&map_lines(true, "")).unwrap();
        assert!(lines[0]["look"].as_str().unwrap().starts_with("#ff0000;"));
        // only the Sheet panel's history takes a look
        for scope in ["map", "settings", "", "profile"] {
            assert!(
                set_line_look_in(scope, &id, "color", "#00ff00").starts_with("error"),
                "{scope}"
            );
        }
        let info: serde_json::Value = serde_json::from_str(&line_info(&id)).unwrap();
        assert!(info["look"].as_str().unwrap().starts_with("#ff0000;"));
    }

    #[test]
    fn a_look_set_on_a_sheet_undoes_in_the_sheets_history_only() {
        open_demo(CAVE);
        assert_eq!(
            add_map_line("wall", "[[0,5],[2,5],[4,5]]", "", false, true, "", ""),
            "ok"
        );
        let lines: Vec<serde_json::Value> = serde_json::from_str(&map_lines(true, "")).unwrap();
        let id = lines[0]["id"].as_str().unwrap().to_string();
        let look = |id: &str| -> String {
            let info: serde_json::Value = serde_json::from_str(&line_info(id)).unwrap();
            info["look"].as_str().unwrap().to_string()
        };
        assert_eq!(set_line_look_in("sheets", &id, "color", "#00aa00"), "ok");
        assert!(look(&id).starts_with("#00aa00;"));
        // the Map's undo takes back the line it drew, not the sheet's look change: redo it and the look is still there
        assert!(undo("map"), "the map's own step (drawing the line)");
        assert!(crate::redo("map"));
        assert!(
            look(&id).starts_with("#00aa00;"),
            "the map's undo left the sheet's look alone"
        );
        assert!(undo("sheets"), "one step in the sheets' history");
        assert_eq!(look(&id), ";;;;;;");
        assert_eq!(
            set_line_look_in("sheets", "nope", "color", "#00aa00"),
            "error: no such line"
        );
    }

    fn draw_wall(kind: &str, y: f64) -> String {
        let before: Vec<serde_json::Value> = serde_json::from_str(&map_lines(true, "")).unwrap();
        assert_eq!(
            add_map_line(
                kind,
                &format!("[[0,{y}],[2,{y}],[4,{y}]]"),
                "",
                false,
                true,
                "",
                ""
            ),
            "ok"
        );
        let after: Vec<serde_json::Value> = serde_json::from_str(&map_lines(true, "")).unwrap();
        after
            .iter()
            .map(|l| l["id"].as_str().unwrap().to_string())
            .find(|id| !before.iter().any(|b| b["id"] == id.as_str()))
            .expect("the new line")
    }

    fn look_of(id: &str) -> String {
        let info: serde_json::Value = serde_json::from_str(&line_info(id)).unwrap();
        info["look"].as_str().unwrap().to_string()
    }

    #[test]
    fn palette_entries_carry_words_and_taper() {
        open_demo(CAVE);
        let n = entry_of("name");
        assert_eq!(n["label"], "Passage name");
        assert_eq!(n["layer"], "CAVE-NAMES");
        assert_eq!(
            (n["words"].clone(), n["line"].clone()),
            (true.into(), false.into())
        );
        assert_eq!(n["font"], "sans");
        assert_eq!(n["italic"], false);
        assert_eq!(n["case"], "as");
        assert_eq!(n["spacing"], 0.0);
        assert_eq!(n["sizePt"], 12.0);
        let w = entry_of("wall");
        assert_eq!(
            (w["words"].clone(), w["line"].clone()),
            (false.into(), true.into())
        );
        assert_eq!(w["taperMm"], 0.0);
        assert_eq!(set_kind_look("name", "font", "serif"), "ok");
        assert_eq!(set_kind_look("name", "case", "upper"), "ok");
        assert_eq!(set_kind_look("name", "size", "18"), "ok");
        assert_eq!(set_kind_look("wall", "taper", "3"), "ok");
        let n = entry_of("name");
        assert_eq!(
            (n["font"].clone(), n["case"].clone()),
            ("serif".into(), "upper".into())
        );
        assert_eq!(n["sizePt"], 18.0);
        assert_eq!(entry_of("wall")["taperMm"], 3.0);
        let parts: serde_json::Value = serde_json::from_str(&map_style_parts()).unwrap();
        assert_eq!(parts["name"]["font"], "serif");
        assert_eq!(parts["name"]["case"], "upper");
        assert_eq!(parts["name"]["sizePt"], 18.0);
        assert_eq!(parts["wall"]["taperMm"], 3.0);
        assert!(
            parts["name"].get("italic").is_none(),
            "only what the cave set"
        );
        assert_eq!(apply_preset("Field sketch"), "ok");
        let n = entry_of("name");
        assert_eq!(
            (n["font"].clone(), n["italic"].clone()),
            ("serif".into(), true.into())
        );
        assert_eq!(entry_of("wall")["taperMm"], 2.0);
        assert_eq!(apply_preset("Blueprint"), "ok");
        let t = entry_of("text");
        assert_eq!(
            (t["font"].clone(), t["case"].clone()),
            ("cond".into(), "upper".into())
        );
        assert_eq!(t["spacing"], 0.15);
    }

    #[test]
    fn the_sheet_look_carries_hand_ink() {
        open_demo(CAVE);
        let ink = &sheet_now()["ink"];
        assert_eq!(ink["on"], false);
        for f in ["wobble", "swell", "taper"] {
            assert_eq!(ink[f], 0.5, "{f}");
        }
        assert_eq!(set_sheet_look("ink.on", "1"), "ok");
        assert_eq!(set_sheet_look("ink.wobble", "0.9"), "ok");
        let ink = &sheet_now()["ink"];
        assert_eq!(
            (ink["on"].clone(), ink["wobble"].clone()),
            (true.into(), 0.9.into())
        );
        let parts: serde_json::Value = serde_json::from_str(&map_style_parts()).unwrap();
        assert_eq!(parts[cave_draw::SHEET_KIND]["ink.on"], "1");
        assert_eq!(parts[cave_draw::SHEET_KIND]["ink.wobble"], "0.9");
        assert!(undo("settings") && undo("settings"));
        assert_eq!(sheet_now()["ink"]["on"], false);
        assert_eq!(apply_preset("Field sketch"), "ok");
        assert_eq!(sheet_now()["ink"]["on"], true);
    }

    #[test]
    fn copy_look_is_one_step_in_sheets() {
        open_demo(CAVE);
        let from = draw_wall("wall", 5.0);
        let a = draw_wall("wall", 6.0);
        let b = draw_wall("text", 7.0);
        assert_eq!(set_line_look_in("sheets", &from, "color", "#aa0000"), "ok");
        assert_eq!(set_line_look_in("sheets", &from, "font", "mono"), "ok");
        assert_eq!(set_line_look_in("sheets", &a, "opacity", "0.4"), "ok");
        let to = serde_json::json!([a, b]).to_string();
        assert_eq!(copy_item_look(&from, &to), "ok");
        assert_eq!(
            look_of(&a),
            "#aa0000;;;;;;",
            "its own opacity went By Kind; a wall takes no font"
        );
        assert_eq!(look_of(&b), "#aa0000;;;;;mono;");
        assert!(undo("sheets"), "one step takes back the whole paste");
        assert_eq!(look_of(&a), ";;0.4;;;;");
        assert_eq!(look_of(&b), ";;;;;;");
        assert!(copy_item_look(&from, "nope").starts_with("error"));
        assert!(copy_item_look("nope", &to).starts_with("error"));
        assert!(copy_item_look(&from, r#"["nope"]"#).starts_with("error"));
        assert_eq!(look_of(&a), ";;0.4;;;;", "an error changes nothing");
    }

    #[test]
    fn use_for_layer_is_one_step_in_layers() {
        open_demo(CAVE);
        let id = draw_wall("text", 5.0);
        assert_eq!(set_line_look_in("sheets", &id, "color", "#00aa00"), "ok");
        assert_eq!(set_line_look_in("sheets", &id, "italic", "1"), "ok");
        assert_eq!(item_look_to_layer(&id), "ok");
        assert_eq!(look_of(&id), ";;;;;;");
        // onto Plan › Text's own look (the shared kind style is left alone)
        let text = cave_layers::default_layer_id("text").to_string();
        assert_eq!(layer_looks_now()[&text]["color"], "#00aa00");
        assert_eq!(layer_looks_now()[&text]["italic"], true);
        assert_eq!(layer_looks_now()[&text]["parts"]["color"], "#00aa00");
        assert_ne!(entry_of("text")["color"], "#00aa00");
        assert!(undo("layers"), "one Undo in Layers restores both");
        assert_eq!(look_of(&id), "#00aa00;;;;;;1");
        assert_ne!(layer_looks_now()[&text]["color"], "#00aa00");
        assert_eq!(layer_looks_now()[&text]["italic"], false);
        assert_eq!(item_look_to_layer("nope"), "error: This is on no layer.");
        // its look is back, so it can go again; then it follows its layer and says so
        assert_eq!(item_look_to_layer(&id), "ok");
        assert_eq!(
            item_look_to_layer(&id),
            "error: This one already follows its layer."
        );
    }
}
