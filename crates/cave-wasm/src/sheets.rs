//! Sheets for the browser: the stored sheet definitions, drawing one, and generating a grid of them
//! for a big cave. Thin wrappers; the logic is in `cave-sheet` (maths) and `cave-draw::blobs` (storage).

use crate::{DOC, record_edit};
use cave_doc::Document;
use cave_draw::blobs;
use cave_sheet::sheetset::{self, Change, Context, Gen, SectionBox, SectionGen, SheetDef};
use cave_sheet::tile::{self, BBox, TileInput};
use cave_sheet::title::{self, Notebook, Values};
use serde::{Deserialize, Serialize};
use wasm_bindgen::prelude::*;

const PREFIX: &str = "sheet:";
const GEN_PREFIX: &str = "sheetgen:";

fn all(doc: &Document) -> Vec<SheetDef> {
    blobs::list(doc, PREFIX)
        .into_iter()
        .filter_map(|(_, v)| serde_json::from_str::<SheetDef>(&v).ok())
        .collect()
}

fn with_doc<T>(f: impl FnOnce(&mut Document) -> Result<T, String>) -> Result<T, String> {
    DOC.with(|d| {
        let mut slot = d.borrow_mut();
        let doc = slot.as_mut().ok_or("no cave is open")?;
        f(doc)
    })
}

fn apply(doc: &mut Document, actions: Vec<cave_doc::Action>) -> Result<(), String> {
    if actions.is_empty() {
        return Ok(());
    }
    let edit = doc.edit(actions).map_err(|e| format!("{e:?}"))?;
    record_edit("sheets", &edit);
    Ok(())
}

fn status(r: Result<(), String>) -> String {
    match r {
        Ok(()) => "ok".into(),
        Err(e) => format!("error: {e}"),
    }
}

fn feet_text(m: f64, unit: &str) -> String {
    let (v, u) = if unit == "ft" {
        (m / 0.3048, "FT")
    } else {
        (m, "M")
    };
    let n = v.round() as i64;
    let digits = n.abs().to_string();
    let mut out = String::new();
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(c);
    }
    format!("{}{out} {u}", if n < 0 { "-" } else { "" })
}

fn context(doc: &Document) -> Context {
    let s = cave_shelf::summarize(doc);
    let nb = Notebook {
        name: s.name.clone(),
        teams: s.trips.iter().map(|t| t.team.clone()).collect(),
        dates: s.trips.iter().map(|t| t.date.clone()).collect(),
        length: (s.length_m > 0.0).then(|| feet_text(s.length_m, &s.unit)),
        depth: s
            .depth_m
            .filter(|d| *d > 0.0)
            .map(|d| feet_text(d, &s.unit)),
        grade: None,
    };
    Context {
        filled: title::auto_fill(&nb),
        declination: s.trips.iter().rev().find_map(|t| t.declination),
    }
}

/// Every stored sheet, as a JSON array of sheet definitions.
#[wasm_bindgen]
pub fn sheets_list() -> String {
    DOC.with(|d| {
        let v = d.borrow().as_ref().map(all).unwrap_or_default();
        serde_json::to_string(&v).unwrap_or_else(|_| "[]".into())
    })
}

/// Stores one sheet (a JSON sheet definition) as an undoable edit. Returns `ok` or `error: ...`.
#[wasm_bindgen]
pub fn sheet_put(json: &str) -> String {
    status(with_doc(|doc| {
        let def = serde_json::from_str::<SheetDef>(json).map_err(|e| e.to_string())?;
        if def.id.is_empty() || sheetset::paper_size(&def).is_none() {
            return Err("the sheet needs an id and a known paper".into());
        }
        let text = serde_json::to_string(&def).map_err(|e| e.to_string())?;
        let actions = blobs::put(doc, &format!("{PREFIX}{}", def.id), &text);
        apply(doc, actions)
    }))
}

/// Deletes a sheet. Returns `ok` or `error: ...`.
#[wasm_bindgen]
pub fn sheet_remove(id: &str) -> String {
    status(with_doc(|doc| {
        let actions = blobs::remove(doc, &format!("{PREFIX}{id}"));
        apply(doc, actions)
    }))
}

/// A new blank sheet over the cave's middle `(cx, cy)` metres, stored. Returns its id, or `error: ...`.
#[wasm_bindgen]
pub fn sheet_new(
    name: &str,
    paper: &str,
    turned: bool,
    cx: f64,
    cy: f64,
    feet_per_inch: f64,
) -> String {
    let r = with_doc(|doc| {
        let taken: Vec<String> = all(doc).into_iter().map(|s| s.id).collect();
        let id = (1..)
            .map(|n| format!("sheet-{n}"))
            .find(|i| !taken.contains(i))
            .unwrap_or_default();
        let def = sheetset::blank(&id, name, paper, turned, [cx, cy], feet_per_inch)
            .ok_or("unknown paper")?;
        let text = serde_json::to_string(&def).map_err(|e| e.to_string())?;
        let actions = blobs::put(doc, &format!("{PREFIX}{id}"), &text);
        apply(doc, actions)?;
        Ok(id)
    });
    r.unwrap_or_else(|e| format!("error: {e}"))
}

/// A stored sheet drawn: `{w, h, frames, shapes, warnings}` (inches), or `null`. The title block follows the notebook.
#[wasm_bindgen]
pub fn sheet_render(id: &str) -> String {
    DOC.with(|d| {
        let slot = d.borrow();
        let out = slot.as_ref().and_then(|doc| {
            let def = all(doc).into_iter().find(|s| s.id == id)?;
            sheetset::render(&def, &context(doc))
        });
        serde_json::to_string(&out).unwrap_or_else(|_| "null".into())
    })
}

/// What a sheet's title block shows now for each field, as `{field id: text}` (typed words and the notebook's).
#[wasm_bindgen]
pub fn sheet_title_values(id: &str) -> String {
    DOC.with(|d| {
        let slot = d.borrow();
        let out = slot.as_ref().and_then(|doc| {
            let def = all(doc).into_iter().find(|s| s.id == id)?;
            Some(sheetset::effective_values(&def, &context(doc).filled))
        });
        serde_json::to_string(&out).unwrap_or_else(|_| "null".into())
    })
}

/// How a grid of sheets is made; kept in the cave so regenerating repeats it.
#[derive(Clone, Serialize, Deserialize)]
struct GenParams {
    group: String,
    paper: String,
    /// 0 landscape, 1 portrait, 2 whichever needs fewer sheets.
    turned: u8,
    /// Feet of cave per inch; 0 for the most detailed scale that fits one sheet.
    feet_per_inch: f64,
    /// The viewframe slid by hand, inches.
    #[serde(default)]
    shift: [f64; 2],
    title: bool,
    bar: bool,
    north: bool,
    /// A band under the map kept clear, inches.
    #[serde(default)]
    footer: f64,
    #[serde(default)]
    values: Values,
    /// The cave's box in metres, `[minx, miny, maxx, maxy]` (given on every call, not kept).
    #[serde(default, skip_serializing)]
    bounds: [f64; 4],
    /// Boxes the cave is made of (not kept).
    #[serde(default, skip_serializing)]
    occupied: Vec<[f64; 4]>,
    /// Keys a newer version wrote: carried, never dropped.
    #[serde(flatten)]
    extra: serde_json::Map<String, serde_json::Value>,
}

fn bbox(b: [f64; 4]) -> BBox {
    BBox {
        min_x: b[0],
        min_y: b[1],
        max_x: b[2],
        max_y: b[3],
    }
}

/// The settings a group of sheets was last generated with, or `null`.
#[wasm_bindgen]
pub fn sheet_gen_params(group: &str) -> String {
    DOC.with(|d| {
        let v = d
            .borrow()
            .as_ref()
            .and_then(|doc| blobs::get(doc, &format!("{GEN_PREFIX}{group}")));
        v.unwrap_or_else(|| "null".into())
    })
}

/// Lays the cave over sheets and stores them (see `GenParams`, JSON). Sheets a person changed by hand are
/// kept. Returns `{sheets, description, too_many, kept, scale, turned}` or `error: ...`.
#[wasm_bindgen]
pub fn sheet_generate(params: &str) -> String {
    let r = with_doc(|doc| {
        let p = serde_json::from_str::<GenParams>(params).map_err(|e| e.to_string())?;
        let paper = cave_sheet::papers()
            .into_iter()
            .find(|x| x.name == p.paper)
            .ok_or("unknown paper")?;
        let cave = bbox(p.bounds);
        let force = (p.turned < 2).then_some(p.turned == 1);
        let mut fpi = p.feet_per_inch;
        if fpi <= 0.0 {
            fpi = cave_sheet::fit(
                cave.w() * cave_sheet::FT_PER_M,
                cave.h() * cave_sheet::FT_PER_M,
                &paper,
                p.footer,
                force,
            )
            .scale;
        }
        let layout = tile::layout(
            &TileInput {
                cave,
                sheet: (paper.w, paper.h),
                scale: fpi / cave_sheet::FT_PER_M,
                turned: false,
                footer_inches: p.footer,
                overlap_inches: None,
                occupied: p.occupied.iter().map(|b| bbox(*b)).collect(),
                shift_inches: (p.shift[0], p.shift[1]),
            },
            force,
        );
        if layout.too_many {
            return Ok(
                serde_json::json!({"sheets": 0, "description": tile::describe(&layout), "too_many": true, "kept": [], "scale": fpi, "turned": layout.turned}),
            );
        }
        let made = sheetset::generate(&Gen {
            layout: &layout,
            paper: paper.name,
            feet_per_inch: fpi,
            group: &p.group,
            values: &p.values,
            bar: p.bar,
            north: p.north,
            title: p.title,
            footer_inches: p.footer,
        });
        let count = made.len();
        let (changes, kept) = sheetset::merge(&all(doc), made, &p.group);
        let mut actions = Vec::new();
        for c in changes {
            match c {
                Change::Put(s) => {
                    let text = serde_json::to_string(&s).map_err(|e| e.to_string())?;
                    actions.extend(blobs::put(doc, &format!("{PREFIX}{}", s.id), &text));
                }
                Change::Remove(id) => actions.extend(blobs::remove(doc, &format!("{PREFIX}{id}"))),
            }
        }
        let kept_params = serde_json::to_string(&p).map_err(|e| e.to_string())?;
        actions.extend(blobs::put(
            doc,
            &format!("{GEN_PREFIX}{}", p.group),
            &kept_params,
        ));
        apply(doc, actions)?;
        Ok(
            serde_json::json!({"sheets": count, "description": tile::describe(&layout), "too_many": false, "kept": kept, "scale": fpi, "turned": layout.turned}),
        )
    });
    match r {
        Ok(v) => v.to_string(),
        Err(e) => format!("error: {e}"),
    }
}

fn sections_kind() -> String {
    "sections".into()
}

fn yes_flag() -> bool {
    true
}

/// How a grid of sections is made; kept in the cave (under `sheetgen:<group>`) so Regenerate repeats it.
#[derive(Clone, Serialize, Deserialize)]
struct SectionGridParams {
    #[serde(default = "sections_kind")]
    kind: String,
    group: String,
    paper: String,
    #[serde(default)]
    turned: bool,
    /// Feet of cave per inch; 0 for the best fit.
    #[serde(default)]
    feet_per_inch: f64,
    /// Best fit picks among metric scales (the display unit is metric).
    #[serde(default)]
    metric: bool,
    /// `all` (every station with a sketch), `trip` (those of one trip) or `pick`.
    mode: String,
    /// The trip's id for `trip`.
    #[serde(default)]
    trip: String,
    /// Station ids for `pick` (ids, never labels).
    #[serde(default)]
    stations: Vec<String>,
    /// Cell extras switched off: `label`, `mark`, `lrud`, `border`.
    #[serde(default)]
    hidden: Vec<String>,
    #[serde(default = "yes_flag")]
    title: bool,
    #[serde(default)]
    values: Values,
    /// Keys a newer version wrote: carried, never dropped.
    #[serde(flatten)]
    extra: serde_json::Map<String, serde_json::Value>,
}

/// The sections a grid holds, in survey order, with how far each drawing reaches from its station.
fn section_boxes(doc: &Document, p: &SectionGridParams) -> Vec<SectionBox> {
    let f = cave_scene::ViewFilter::default();
    cave_scene::section_stations(doc, true, false, &f)
        .into_iter()
        .filter(|s| match p.mode.as_str() {
            "pick" => p.stations.contains(&s.id),
            "trip" => {
                s.sketches > 0
                    && cave_scene::section_trip(doc, true, &s.id)
                        .is_some_and(|t| t.to_string() == p.trip)
            }
            _ => s.sketches > 0,
        })
        .filter_map(|s| {
            let sec = cave_scene::section_at(doc, true, &s.id, false, &f)?;
            // what is drawn, not just the fit points: walls are smooth curves that bulge past their
            // points, and a symbol reaches round its spot as far as its size point
            let mut pts: Vec<[f64; 2]> = sec.measured.clone();
            for k in &sec.sketches {
                let stamp = k.kind.starts_with("sym-") || k.kind == "text" || k.kind == "callout";
                if stamp && k.points.len() >= 2 {
                    let [a, b] = [k.points[0], k.points[1]];
                    let r = (b[0] - a[0]).hypot(b[1] - a[1]);
                    pts.extend([[a[0] - r, a[1] - r], [a[0] + r, a[1] + r]]);
                    pts.extend_from_slice(&k.points[2..]);
                } else {
                    let flags = cave_geom::spline::straight_flags(&k.straight, k.points.len());
                    pts.extend(cave_geom::spline::smooth_mixed(
                        &k.points, k.closed, 10, &flags,
                    ));
                }
            }
            let mut e = [0.3_f64; 4];
            for q in &pts {
                e[0] = e[0].max(-q[0]);
                e[1] = e[1].max(q[0]);
                e[2] = e[2].max(q[1]);
                e[3] = e[3].max(-q[1]);
            }
            Some(SectionBox {
                station: s.id,
                label: s.label,
                extent: e,
            })
        })
        .collect()
}

/// Lays the chosen cross sections in a grid at one scale over as many sheets as they need and stores
/// them (see `SectionGridParams`, JSON). Sheets a person changed by hand are kept. Returns
/// `{sheets, sections, scale, kept, too_big}` or `error: ...`.
#[wasm_bindgen]
pub fn sheet_generate_sections(params: &str) -> String {
    let r = with_doc(|doc| {
        let mut p = serde_json::from_str::<SectionGridParams>(params).map_err(|e| e.to_string())?;
        p.kind = sections_kind();
        let paper = cave_sheet::papers()
            .into_iter()
            .find(|x| x.name == p.paper)
            .ok_or("unknown paper")?;
        // sheets of this grid a person changed by hand stay as they are: their stations are not
        // laid out again and their sheet numbers are not reused
        let edited: Vec<SheetDef> = all(doc)
            .into_iter()
            .filter(|d| {
                d.auto
                    .as_ref()
                    .is_some_and(|a| a.group == p.group && a.edited)
            })
            .collect();
        let skip: Vec<usize> = edited
            .iter()
            .filter_map(|d| d.auto.as_ref()?.tile.strip_prefix('S')?.parse().ok())
            .collect();
        let on_edited: std::collections::BTreeSet<&str> = edited
            .iter()
            .flat_map(|d| d.frames.iter())
            .filter_map(|f| f.shows.strip_prefix("section:"))
            .collect();
        let mut boxes = section_boxes(doc, &p);
        boxes.retain(|b| !on_edited.contains(b.station.as_str()));
        let filled = context(doc).filled;
        let fpi = if p.feet_per_inch > 0.0 {
            p.feet_per_inch
        } else {
            sheetset::best_section_scale(
                &boxes, paper.name, p.turned, p.metric, p.title, &p.values, &filled,
            )
        };
        let made = sheetset::generate_sections(&SectionGen {
            sections: &boxes,
            paper: paper.name,
            turned: p.turned,
            feet_per_inch: fpi,
            group: &p.group,
            values: &p.values,
            hidden: &p.hidden,
            title: p.title,
            filled: &filled,
            skip: &skip,
        });
        let too_big = made
            .first()
            .is_some_and(|m| sheetset::section_too_big(m, &boxes, fpi, &filled));
        let count = made.len();
        let (changes, kept) = sheetset::merge(&all(doc), made, &p.group);
        let mut actions = Vec::new();
        for c in changes {
            match c {
                Change::Put(s) => {
                    let text = serde_json::to_string(&s).map_err(|e| e.to_string())?;
                    actions.extend(blobs::put(doc, &format!("{PREFIX}{}", s.id), &text));
                }
                Change::Remove(id) => actions.extend(blobs::remove(doc, &format!("{PREFIX}{id}"))),
            }
        }
        let kept_params = serde_json::to_string(&p).map_err(|e| e.to_string())?;
        actions.extend(blobs::put(
            doc,
            &format!("{GEN_PREFIX}{}", p.group),
            &kept_params,
        ));
        apply(doc, actions)?;
        Ok(
            serde_json::json!({"sheets": count, "sections": boxes.len(), "scale": fpi, "kept": kept, "too_big": too_big}),
        )
    });
    match r {
        Ok(v) => v.to_string(),
        Err(e) => format!("error: {e}"),
    }
}

/// Sets the title block's words on every sheet of a group (and in the settings it regenerates from).
/// `values` is `{field id: {text, link}}` as JSON. Returns `ok` or `error: ...`.
#[wasm_bindgen]
pub fn sheet_set_values(group: &str, values: &str) -> String {
    status(with_doc(|doc| {
        let v = serde_json::from_str::<Values>(values).map_err(|e| e.to_string())?;
        let mut actions = Vec::new();
        for mut s in all(doc)
            .into_iter()
            .filter(|s| s.auto.as_ref().is_some_and(|a| a.group == group))
        {
            s.values = v.clone();
            let text = serde_json::to_string(&s).map_err(|e| e.to_string())?;
            actions.extend(blobs::put(doc, &format!("{PREFIX}{}", s.id), &text));
        }
        if let Some(raw) = blobs::get(doc, &format!("{GEN_PREFIX}{group}"))
            && let Ok(mut p) = serde_json::from_str::<serde_json::Value>(&raw)
        {
            p["values"] = serde_json::to_value(&v).map_err(|e| e.to_string())?;
            actions.extend(blobs::put(
                doc,
                &format!("{GEN_PREFIX}{group}"),
                &p.to_string(),
            ));
        }
        apply(doc, actions)
    }))
}

#[cfg(test)]
mod section_grid_tests {
    use super::*;

    fn open_pitfall() {
        let text = include_str!("../../cave-survey/tests/golden/PitfallCave.json");
        let mut v: serde_json::Value = serde_json::from_str(text).unwrap();
        v["sampleSections"] = serde_json::Value::Bool(true);
        assert!(!crate::open_demo(&v.to_string()).starts_with("error"));
    }

    fn params(mode: &str, stations: &[&str]) -> String {
        serde_json::json!({
            "group": "sections-1", "paper": "ANSI B -- 17 x 11", "turned": false, "feet_per_inch": 0.0,
            "metric": false, "mode": mode, "trip": "", "stations": stations, "hidden": [], "title": true, "values": {}
        })
        .to_string()
    }

    fn stored() -> Vec<SheetDef> {
        serde_json::from_str(&sheets_list()).unwrap()
    }

    #[test]
    fn section_boxes_hold_the_drawn_curves_not_just_their_points() {
        open_pitfall();
        DOC.with(|d| {
            let doc = d.borrow();
            let doc = doc.as_ref().unwrap();
            let p: SectionGridParams = serde_json::from_str(&params("all", &[])).unwrap();
            let f = cave_scene::ViewFilter::default();
            for b in section_boxes(doc, &p) {
                let sec = cave_scene::section_at(doc, true, &b.station, false, &f).unwrap();
                for k in sec.sketches.iter().filter(|k| !k.kind.starts_with("sym-")) {
                    for q in cave_geom::spline::smooth(&k.points, k.closed, 10) {
                        let [l, r, u, dn] = b.extent;
                        assert!(
                            -q[0] <= l + 1e-9
                                && q[0] <= r + 1e-9
                                && q[1] <= u + 1e-9
                                && -q[1] <= dn + 1e-9,
                            "{} reaches past its box at {q:?}",
                            b.label
                        );
                    }
                }
            }
        });
    }

    #[test]
    fn section_grid_all_sketched_in_survey_order() {
        open_pitfall();
        let r: serde_json::Value =
            serde_json::from_str(&sheet_generate_sections(&params("all", &[]))).unwrap();
        assert!(r["sheets"].as_u64().unwrap() >= 1);
        assert!(r["scale"].as_f64().unwrap() > 0.0);
        let sheets = stored();
        let frames: Vec<_> = sheets.iter().flat_map(|s| s.frames.clone()).collect();
        assert!(frames.iter().all(|f| f.shows.starts_with("section:")));
        let order: Vec<String> = DOC.with(|d| {
            let doc = d.borrow();
            cave_scene::section_stations(
                doc.as_ref().unwrap(),
                true,
                false,
                &cave_scene::ViewFilter::default(),
            )
            .into_iter()
            .filter(|s| s.sketches > 0)
            .map(|s| s.label)
            .collect()
        });
        let labels: Vec<String> = frames.iter().map(|f| f.label.clone()).collect();
        assert_eq!(labels, order);
        assert!(crate::undo("sheets"));
        assert!(stored().is_empty());
        assert_eq!(sheet_gen_params("sections-1"), "null");
    }

    #[test]
    fn section_grid_pick_keeps_survey_order() {
        open_pitfall();
        let list = DOC.with(|d| {
            cave_scene::section_stations(
                d.borrow().as_ref().unwrap(),
                true,
                false,
                &cave_scene::ViewFilter::default(),
            )
        });
        let (a, b) = (&list[5].id, &list[2].id);
        sheet_generate_sections(&params("pick", &[a, b]));
        let frames: Vec<_> = stored().into_iter().flat_map(|s| s.frames).collect();
        assert_eq!(frames.len(), 2);
        assert_eq!(frames[0].shows, format!("section:{}", list[2].id));
        assert_eq!(frames[1].shows, format!("section:{}", list[5].id));
    }

    #[test]
    fn section_grid_keeps_a_hand_edited_sheet() {
        open_pitfall();
        sheet_generate_sections(&params("all", &[]));
        let mut s = stored().remove(0);
        s.auto.as_mut().unwrap().edited = true;
        s.frames.truncate(1);
        assert_eq!(sheet_put(&serde_json::to_string(&s).unwrap()), "ok");
        let r: serde_json::Value =
            serde_json::from_str(&sheet_generate_sections(&params("all", &[]))).unwrap();
        assert!(
            r["kept"]
                .as_array()
                .unwrap()
                .iter()
                .any(|k| k == &serde_json::Value::String(s.id.clone()))
        );
        assert_eq!(
            stored()
                .into_iter()
                .find(|x| x.id == s.id)
                .unwrap()
                .frames
                .len(),
            1
        );
        // every section is on exactly one sheet: the kept one's station is not laid out again,
        // and the ones taken off it are laid out on the others
        let mut shown: Vec<String> = stored()
            .into_iter()
            .flat_map(|d| d.frames)
            .map(|f| f.shows)
            .collect();
        let n = shown.len();
        shown.sort();
        shown.dedup();
        assert_eq!(shown.len(), n, "a section is on two sheets");
        assert_eq!(n as u64, r["sections"].as_u64().unwrap() + 1);
    }

    #[test]
    fn section_grid_too_big_uses_the_usable_box() {
        open_pitfall();
        let mut p: serde_json::Value = serde_json::from_str(&params("all", &[])).unwrap();
        p["paper"] = "ANSI A -- 11 x 8.5".into();
        p["feet_per_inch"] = 1.0.into();
        let r: serde_json::Value =
            serde_json::from_str(&sheet_generate_sections(&p.to_string())).unwrap();
        assert_eq!(r["too_big"], true);
        p["feet_per_inch"] = 0.0.into();
        let r: serde_json::Value =
            serde_json::from_str(&sheet_generate_sections(&p.to_string())).unwrap();
        assert_eq!(r["too_big"], false);
    }

    #[test]
    fn a_grids_kept_settings_carry_a_newer_versions_keys() {
        let p: SectionGridParams = serde_json::from_str(
            r#"{"group":"g","paper":"ANSI B -- 17 x 11","mode":"all","future":{"x":1}}"#,
        )
        .unwrap();
        assert_eq!(serde_json::to_value(&p).unwrap()["future"]["x"], 1);
        let g: GenParams = serde_json::from_str(
            r#"{"group":"g","paper":"ANSI B -- 17 x 11","turned":0,"feet_per_inch":0,"title":true,"bar":true,"north":true,"later":2}"#,
        )
        .unwrap();
        assert_eq!(serde_json::to_value(&g).unwrap()["later"], 2);
    }
}
