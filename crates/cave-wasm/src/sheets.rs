//! Sheets for the browser: the stored sheet definitions, drawing one, and generating a grid of them
//! for a big cave. Thin wrappers; the logic is in `cave-sheet` (maths) and `cave-draw::blobs` (storage).

use crate::{DOC, record_edit};
use cave_doc::Document;
use cave_draw::blobs;
use cave_sheet::sheetset::{
    self, Change, Context, FrameEdit, Gen, SectionBox, SectionGen, SheetDef, SheetEdit, SheetError,
};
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

/// The id of every stored sheet, read or not: a sheet this version cannot read still holds its id.
fn taken_ids(doc: &Document) -> Vec<String> {
    blobs::list(doc, PREFIX)
        .into_iter()
        .filter_map(|(k, _)| k.strip_prefix(PREFIX).map(str::to_string))
        .collect()
}

/// The ids of stored sheets this version cannot read: never overwritten.
fn unreadable_ids(doc: &Document) -> Vec<String> {
    blobs::list(doc, PREFIX)
        .into_iter()
        .filter(|(_, v)| serde_json::from_str::<SheetDef>(v).is_err())
        .filter_map(|(k, _)| k.strip_prefix(PREFIX).map(str::to_string))
        .collect()
}

/// Actions that carry out a grid's changes; a sheet this version cannot read is left alone and added to `kept`.
fn grid_actions(
    doc: &Document,
    changes: Vec<Change>,
    kept: &mut Vec<String>,
) -> Result<Vec<cave_doc::Action>, String> {
    let unreadable = unreadable_ids(doc);
    let mut actions = Vec::new();
    for c in changes {
        match c {
            Change::Put(s) if unreadable.contains(&s.id) => kept.push(s.id.clone()),
            Change::Put(s) => actions.extend(put_def(doc, &s)?),
            Change::Remove(id) => actions.extend(blobs::remove(doc, &format!("{PREFIX}{id}"))),
        }
    }
    Ok(actions)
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

/// A refused sheet change, in words.
fn said(e: SheetError) -> String {
    match e {
        SheetError::NoFrame => "no such viewframe".into(),
        SheetError::UnknownLabelPosition => "not a place for a frame's label".into(),
        SheetError::Locked => {
            "this viewframe is locked: unlock it to change its scale or twist".into()
        }
        SheetError::FromGrid => {
            "a section cell takes its scale, twist and label from its grid".into()
        }
        SheetError::BadScale => "a scale must be between 1:10 and 1:100000".into(),
        SheetError::BadNumber => "that is not a number".into(),
        SheetError::UnknownPaper => "unknown paper".into(),
        SheetError::NameTaken(n) => format!("another sheet is already called {n}"),
        SheetError::EmptyName => "a sheet needs a name".into(),
        SheetError::LastFrame => "a sheet keeps at least one viewframe".into(),
        SheetError::UnknownField => "no such title block field".into(),
        SheetError::NotProfile => "only a profile frame shows a run, and it needs one".into(),
        SheetError::UnknownPiece => "no such piece of furniture".into(),
    }
}

/// The stored sheet `id`, read fresh.
fn one(doc: &Document, id: &str) -> Result<SheetDef, String> {
    all(doc)
        .into_iter()
        .find(|s| s.id == id)
        .ok_or_else(|| "no such sheet".to_string())
}

/// Actions that store `def`.
fn put_def(doc: &Document, def: &SheetDef) -> Result<Vec<cave_doc::Action>, String> {
    let text = serde_json::to_string(def).map_err(|e| e.to_string())?;
    Ok(blobs::put(doc, &format!("{PREFIX}{}", def.id), &text))
}

/// Reads sheet `id` fresh, changes it with `change` and stores it as one step in `sheets` (nothing when unchanged).
fn change_sheet(
    id: &str,
    change: impl FnOnce(&Document, &mut SheetDef) -> Result<(), String>,
) -> String {
    status(with_doc(|doc| {
        let mut def = one(doc, id)?;
        let before = def.clone();
        change(doc, &mut def)?;
        if def == before {
            return Ok(());
        }
        let actions = put_def(doc, &def)?;
        apply(doc, actions)
    }))
}

/// A title field's typed words, or `None` to clear it.
fn words(text: &str) -> Option<&str> {
    (!text.trim().is_empty()).then_some(text)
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
        page: cave_style::resolve_page_look(&cave_draw::map_style(doc)),
        legend_entries: 0,
    }
}

/// [`context`] with the legend's entry count when `def` has a legend: `known` when the caller has it (the web
/// keeps each sheet's legend until the cave changes), else worked out here (that reads the whole map).
fn context_for(doc: &Document, def: &SheetDef, known: Option<u8>) -> Context {
    let mut ctx = context(doc);
    if def.pieces.iter().any(|p| p.kind == "legend") {
        ctx.legend_entries = known.unwrap_or_else(|| legend(doc, Some(def)).len() as u8);
    }
    ctx
}

/// Which positions sheet placement and the legend read: the adjusted survey, as sheets are drawn.
const ADJUSTED: bool = true;

/// Kinds a legend never lists: words, not linework.
const NOT_IN_LEGEND: [&str; 5] = ["text", "callout", "label", "closure-note", "name"];

/// One line of a sheet's legend.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct LegendEntry {
    /// The palette key it is drawn with (`wall`, `symfam-formations`, `centerline`, ...).
    pub kind: String,
    /// The words beside its sample.
    pub label: String,
    /// How many of it the sheet shows (lines, symbols or legs).
    pub count: usize,
    /// For a symbol family, its most used symbol (the sample to draw).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sample: Option<String>,
}

/// A viewframe as placed on its sheet.
fn placed(f: &sheetset::Viewframe) -> sheetset::Placed {
    sheetset::Placed {
        id: f.id.clone(),
        rect: f.rect,
        clip: f.clip.clone(),
        center: f.center,
        k: cave_sheet::FT_PER_M / f.feet_per_inch,
        twist: f.twist,
        hidden: f.hidden.clone(),
        label: f.label.clone(),
        shows: f.shows.clone(),
    }
}

/// The legend of sheet `def` (`None`: the whole map, as the quick sheet shows it): every line kind and symbol family
/// with something inside one of its plan frames that does not hide it, and the survey line likewise; the survey's
/// walls count as `wall`, with the sketched walls (both are drawn as the cave's walls). No stations: sheets draw no
/// station marks. Most used first (then by key), at most [`cave_sheet::LEGEND_MAX`].
fn legend(doc: &Document, def: Option<&SheetDef>) -> Vec<LegendEntry> {
    let plans: Vec<sheetset::Placed> = def
        .map(|d| {
            d.frames
                .iter()
                .filter(|f| sheetset::is_plan(f))
                .map(placed)
                .collect()
        })
        .unwrap_or_default();
    // true when a map point shows in some plan frame that does not hide any of `kinds`
    let shows = |p: [f64; 2], kinds: &[&str]| {
        def.is_none()
            || plans.iter().any(|f| {
                let q = f.to_paper(p[0], p[1]);
                !kinds.iter().any(|k| f.hidden.iter().any(|h| h == k))
                    && q[0] >= f.rect[0]
                    && q[0] <= f.rect[2]
                    && q[1] >= f.rect[1]
                    && q[1] <= f.rect[3]
            })
    };
    let mut counts: std::collections::BTreeMap<
        String,
        (usize, String, std::collections::BTreeMap<String, usize>),
    > = std::collections::BTreeMap::new();
    let mut count = |key: &str, label: &str, sample: Option<&str>| {
        let e = counts
            .entry(key.to_string())
            .or_insert_with(|| (0, label.to_string(), Default::default()));
        e.0 += 1;
        if let Some(s) = sample {
            *e.2.entry(s.to_string()).or_default() += 1;
        }
    };
    let label_of = |key: &str| {
        let s = cave_style::style(key);
        if s.key == key {
            s.label.to_string()
        } else {
            key.to_string()
        }
    };
    for line in cave_scene::map_lines_3d(doc, ADJUSTED) {
        if NOT_IN_LEGEND.contains(&line.kind.as_str()) || line.kind.is_empty() {
            continue;
        }
        let symbol = cave_symbols::is_symbol_key(&line.kind)
            .then(|| cave_symbols::symbol(&line.kind))
            .flatten();
        let (key, label) = match symbol {
            Some(sym) => (cave_style::family_key(&sym.category), sym.category.clone()),
            None => (line.kind.clone(), label_of(&line.kind)),
        };
        let kinds = [line.kind.as_str(), key.as_str()];
        if line.points.iter().any(|p| shows([p[0], p[1]], &kinds)) {
            count(&key, &label, symbol.map(|s| s.key.as_str()));
        }
    }
    let scene = cave_scene::build(doc, ADJUSTED);
    for leg in &scene.legs {
        if shows([leg.from[0], leg.from[1]], &["centerline"])
            || shows([leg.to[0], leg.to[1]], &["centerline"])
        {
            count("centerline", &label_of("centerline"), None);
        }
    }
    for wall in &scene.walls {
        if wall.iter().any(|p| shows([p[0], p[1]], &["passage-wall"])) {
            count("wall", &label_of("wall"), None);
        }
    }
    let mut out: Vec<LegendEntry> = counts
        .into_iter()
        .map(|(kind, (count, label, samples))| LegendEntry {
            kind,
            label,
            count,
            sample: samples
                .into_iter()
                .max_by(|a, b| a.1.cmp(&b.1).then(b.0.cmp(&a.0)))
                .map(|(k, _)| k),
        })
        .collect();
    out.sort_by(|a, b| b.count.cmp(&a.count).then(a.kind.cmp(&b.kind)));
    out.truncate(usize::from(cave_sheet::LEGEND_MAX));
    out
}

/// The paper the map's drawing takes in `def`'s plan frames, as small boxes round points along the survey legs and
/// walls (inches): what a new frame keeps clear of.
fn drawn_boxes(doc: &Document, def: &SheetDef) -> Vec<[f64; 4]> {
    let scene = cave_scene::build(doc, ADJUSTED);
    let step = sheetset::FREE_STEP;
    let mut out = Vec::new();
    for f in def
        .frames
        .iter()
        .filter(|f| sheetset::is_plan(f))
        .map(placed)
    {
        let mut mark = |a: [f64; 2], b: [f64; 2]| {
            let (pa, pb) = (f.to_paper(a[0], a[1]), f.to_paper(b[0], b[1]));
            let n = ((pb[0] - pa[0]).hypot(pb[1] - pa[1]) / step)
                .ceil()
                .clamp(1.0, 10_000.0) as usize;
            for i in 0..=n {
                let t = i as f64 / n as f64;
                let p = [pa[0] + (pb[0] - pa[0]) * t, pa[1] + (pb[1] - pa[1]) * t];
                if p[0] >= f.rect[0] && p[0] <= f.rect[2] && p[1] >= f.rect[1] && p[1] <= f.rect[3]
                {
                    out.push([
                        p[0] - step / 2.0,
                        p[1] - step / 2.0,
                        p[0] + step / 2.0,
                        p[1] + step / 2.0,
                    ]);
                }
            }
        };
        for leg in &scene.legs {
            mark([leg.from[0], leg.from[1]], [leg.to[0], leg.to[1]]);
        }
        for wall in &scene.walls {
            for w in wall.windows(2) {
                mark([w[0][0], w[0][1]], [w[1][0], w[1][1]]);
            }
        }
    }
    out
}

/// What a new frame on `def` keeps clear of: its furniture where it is drawn, and the map's drawing.
fn blocked(doc: &Document, def: &SheetDef) -> Vec<[f64; 4]> {
    let mut b = sheetset::furniture_boxes_in(def, &context_for(doc, def, None));
    b.extend(drawn_boxes(doc, def));
    b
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
        let taken = taken_ids(doc);
        let id = (1..)
            .map(|n| format!("sheet-{n}"))
            .find(|i| !taken.contains(i))
            .unwrap_or_default();
        // the main frame fills the whole margin box; the furniture sits over the map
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
/// `legend_entries` is how many entries the sheet's legend lists, as `sheet_legend` gave them (the web keeps them
/// until the cave changes, so drawing and dragging never read the whole map again); negative: work it out here.
#[wasm_bindgen]
pub fn sheet_render(id: &str, legend_entries: i32) -> String {
    let max = i32::from(cave_sheet::LEGEND_MAX);
    let known = (legend_entries >= 0).then(|| legend_entries.min(max) as u8);
    DOC.with(|d| {
        let slot = d.borrow();
        let out = slot.as_ref().and_then(|doc| {
            let def = all(doc).into_iter().find(|s| s.id == id)?;
            sheetset::render(&def, &context_for(doc, &def, known))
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
    /// A key to the passage fill on every sheet (absent in older settings: none).
    #[serde(default)]
    key: bool,
    /// Kept from an older version that kept a band under the map clear, inches; no longer read (the furniture sits
    /// over the map).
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
                0.0,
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
                footer_inches: 0.0,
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
            key: p.key,
            title: p.title,
        });
        let count = made.len();
        let (changes, mut kept) = sheetset::merge(&all(doc), made, &p.group);
        let mut actions = grid_actions(doc, changes, &mut kept)?;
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
        let p = serde_json::from_str::<SectionGridParams>(params).map_err(|e| e.to_string())?;
        generate_sections_now(doc, p)
    });
    match r {
        Ok(v) => v.to_string(),
        Err(e) => format!("error: {e}"),
    }
}

/// Lays a section grid out with settings `p` and stores its sheets and settings as one step in `sheets`
/// (sheets a person changed by hand are kept). Gives `{sheets, sections, scale, kept, too_big}`.
fn generate_sections_now(
    doc: &mut Document,
    mut p: SectionGridParams,
) -> Result<serde_json::Value, String> {
    {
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
            .is_some_and(|m| sheetset::section_too_big(m, &boxes, fpi));
        let count = made.len();
        let (changes, mut kept) = sheetset::merge(&all(doc), made, &p.group);
        let mut actions = grid_actions(doc, changes, &mut kept)?;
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

/// Changes one viewframe of a stored sheet (`edit` is JSON: any of `feet_per_inch`, `twist`, `locked`, `label`,
/// `hidden`, `run`). A profile frame given another `run` is centred on that run's band. One undo step in `sheets`.
/// Returns `ok` or `error: ...` in words.
#[wasm_bindgen]
pub fn sheet_set_frame(sheet: &str, frame: &str, edit: &str) -> String {
    change_sheet(sheet, |doc, def| {
        let mut e: FrameEdit = serde_json::from_str(edit).map_err(|e| e.to_string())?;
        if let Some(run) = e.run.as_deref().map(str::trim).filter(|r| !r.is_empty()) {
            e.run_band = cave_scene::profile_scene(doc, run, ADJUSTED).and_then(|b| b.bounds);
        }
        sheetset::edit_frame(def, frame, &e).map_err(said)
    })
}

/// Puts a piece of furniture (`title`, `bar`, `key`, `legend` or `north`) on a stored sheet at its packed place, or
/// takes it off ([`sheetset::set_piece`]). Nothing when it is already so. One undo step in `sheets`. Returns `ok` or
/// `error: ...` in words.
#[wasm_bindgen]
pub fn sheet_set_piece(sheet: &str, kind: &str, on: bool) -> String {
    change_sheet(sheet, |_, def| {
        sheetset::set_piece(def, kind, on).map_err(said)
    })
}

/// Changes a stored sheet's name, paper or way up (`edit` is JSON). A name another sheet has is refused.
/// One undo step in `sheets`. Returns `ok` or `error: ...` in words.
#[wasm_bindgen]
pub fn sheet_set(sheet: &str, edit: &str) -> String {
    change_sheet(sheet, |doc, def| {
        let e: SheetEdit = serde_json::from_str(edit).map_err(|e| e.to_string())?;
        let others: Vec<SheetDef> = all(doc).into_iter().filter(|s| s.id != def.id).collect();
        sheetset::edit_sheet(def, &others, &e).map_err(said)
    })
}

/// Brings a stored sheet an older version kept a furniture band on to the overlay layout, once
/// ([`sheetset::unband`]): its band flag is cleared and a main frame still at the old banded default box grows to
/// the whole margin box. Journalled and synced like any change but put on no undo history, so a person's first Undo
/// never takes back what they did not do. Nothing when the sheet has no band. Returns `ok` or `error: ...`.
#[wasm_bindgen]
pub fn sheet_unband(sheet: &str) -> String {
    status(with_doc(|doc| {
        let def = one(doc, sheet)?;
        if !def.band {
            return Ok(()); // the usual case: nothing to bring over, so the notebook is not read
        }
        let Some(new) = sheetset::unband(&def, &context(doc).filled) else {
            return Ok(());
        };
        let actions = put_def(doc, &new)?;
        if actions.is_empty() {
            return Ok(());
        }
        let edit = doc.edit(actions).map_err(|e| format!("{e:?}"))?;
        crate::filelog::record_unhistoried("sheets", &edit); // journalled, on no history
        Ok(())
    }))
}

/// Types one title block field of a stored sheet (empty text: it follows the notebook again, or is empty).
/// One undo step in `sheets`. Returns `ok` or `error: ...`.
#[wasm_bindgen]
pub fn sheet_set_title(sheet: &str, field: &str, text: &str) -> String {
    change_sheet(sheet, |_, def| {
        sheetset::set_sheet_title(def, field, words(text)).map_err(said)
    })
}

/// Types one title block field on every sheet of a grid and in the settings it is laid out from (empty text: it
/// follows the notebook again, or is empty). One field per call, so two people typing different fields both keep
/// theirs. One undo step in `sheets`. Returns `ok` or `error: ...`.
#[wasm_bindgen]
pub fn sheet_grid_set_title(group: &str, field: &str, text: &str) -> String {
    status(with_doc(|doc| {
        let key = format!("{GEN_PREFIX}{group}");
        let mut actions = Vec::new();
        let mut found = false;
        for mut s in all(doc)
            .into_iter()
            .filter(|s| s.auto.as_ref().is_some_and(|a| a.group == group))
        {
            found = true;
            let before = s.clone();
            sheetset::set_title(&mut s.values, field, words(text)).map_err(said)?;
            if s != before {
                actions.extend(put_def(doc, &s)?);
            }
        }
        if let Some(raw) = blobs::get(doc, &key)
            && let Ok(mut p) = serde_json::from_str::<serde_json::Value>(&raw)
        {
            found = true;
            let mut v: Values = serde_json::from_value(p["values"].take()).unwrap_or_default();
            sheetset::set_title(&mut v, field, words(text)).map_err(said)?;
            p["values"] = serde_json::to_value(&v).map_err(|e| e.to_string())?;
            actions.extend(blobs::put(doc, &key, &p.to_string()));
        }
        if !found {
            return Err("no such section grid".into());
        }
        apply(doc, actions)
    }))
}

/// Takes viewframes (`ids`, a JSON array) off a stored sheet, never its last one. One undo step in `sheets`.
#[wasm_bindgen]
pub fn sheet_remove_frames(sheet: &str, ids: &str) -> String {
    change_sheet(sheet, |_, def| {
        let ids: Vec<String> = serde_json::from_str(ids).map_err(|e| e.to_string())?;
        sheetset::remove_frames(def, &ids).map_err(said)
    })
}

/// A partial change to a section grid's kept settings.
#[derive(Default, Deserialize)]
#[serde(default)]
struct GridPatch {
    mode: Option<String>,
    trip: Option<String>,
    stations: Option<Vec<String>>,
    feet_per_inch: Option<f64>,
    paper: Option<String>,
    turned: Option<bool>,
    hidden: Option<Vec<String>>,
    title: Option<bool>,
}

/// Changes a section grid's settings (`patch`: any of `mode`, `trip`, `stations`, `feet_per_inch`, `paper`,
/// `turned`, `hidden`, `title`) read fresh, and lays the grid out again in the same undo step in `sheets` (sheets
/// changed by hand are kept). Returns `{sheets, sections, scale, kept, too_big}` or `error: ...`.
#[wasm_bindgen]
pub fn sheet_grid_set(group: &str, patch: &str) -> String {
    let r = with_doc(|doc| {
        let raw = blobs::get(doc, &format!("{GEN_PREFIX}{group}")).ok_or("no such section grid")?;
        let v: serde_json::Value = serde_json::from_str(&raw).map_err(|e| e.to_string())?;
        if v["kind"] != "sections" {
            return Err("no such section grid".into());
        }
        let mut p: SectionGridParams = serde_json::from_value(v).map_err(|e| e.to_string())?;
        let q: GridPatch = serde_json::from_str(patch).map_err(|e| e.to_string())?;
        if let Some(m) = q.mode {
            if !["all", "trip", "pick"].contains(&m.as_str()) {
                return Err(format!("no way of choosing sections called {m}"));
            }
            p.mode = m;
        }
        if let Some(t) = q.trip {
            p.trip = t;
        }
        if let Some(s) = q.stations {
            p.stations = s;
        }
        if let Some(f) = q.feet_per_inch {
            let (lo, hi) = sheetset::RATIO_RANGE;
            let n = f * 12.0;
            if !f.is_finite() || f < 0.0 || (f > 0.0 && (n < lo - 1e-9 || n > hi + 1e-9)) {
                return Err(
                    "a grid's scale must be between 1:10 and 1:100000 (or 0 for the best fit)"
                        .into(),
                );
            }
            p.feet_per_inch = f;
        }
        if let Some(x) = q.paper {
            p.paper = x;
        }
        if let Some(t) = q.turned {
            p.turned = t;
        }
        if let Some(h) = q.hidden {
            p.hidden = h;
        }
        if let Some(t) = q.title {
            p.title = t;
        }
        generate_sections_now(doc, p)
    });
    match r {
        Ok(v) => v.to_string(),
        Err(e) => format!("error: {e}"),
    }
}

/// Deletes a section grid: every sheet it made (changed by hand or not: the person asked to delete the grid) and
/// its kept settings, as one undo step in `sheets`. Other grids and hand-made sheets stay.
#[wasm_bindgen]
pub fn sheet_remove_group(group: &str) -> String {
    status(with_doc(|doc| {
        let key = format!("{GEN_PREFIX}{group}");
        let ids: Vec<String> = all(doc)
            .into_iter()
            .filter(|s| s.auto.as_ref().is_some_and(|a| a.group == group))
            .map(|s| s.id)
            .collect();
        if ids.is_empty() && blobs::get(doc, &key).is_none() {
            return Err("no such section grid".into());
        }
        let mut actions: Vec<cave_doc::Action> = ids
            .iter()
            .flat_map(|id| blobs::remove(doc, &format!("{PREFIX}{id}")))
            .collect();
        actions.extend(blobs::remove(doc, &key));
        apply(doc, actions)
    }))
}

/// Adds a frame showing run `run`'s extended profile to a stored sheet (empty `run`: the cave's longest run), at the
/// main frame's scale in the page's largest free room ([`sheetset::add_profile_frame`]; the furniture and the map's
/// drawing are kept clear of). The web draws it from `profile_band(run, adjusted)`: the frame's `center` is
/// `[along, up]` metres on that band. One undo step in `sheets`. Returns the new frame's id, or `error: ...`.
#[wasm_bindgen]
pub fn sheet_add_profile(sheet: &str, run: &str) -> String {
    let r = with_doc(|doc| {
        let mut def = one(doc, sheet)?;
        let key = if run.trim().is_empty() {
            cave_scene::runs(doc, ADJUSTED)
                .into_iter()
                .fold(None::<cave_scene::RunInfo>, |best, r| match best {
                    Some(b) if b.length >= r.length => Some(b),
                    _ => Some(r),
                })
                .map(|r| r.key)
                .ok_or("this cave has no run to show in profile")?
        } else {
            run.trim().to_string()
        };
        let band = cave_scene::profile_scene(doc, &key, ADJUSTED).ok_or("no such run")?;
        let bounds = band.bounds.unwrap_or([0.0, 0.0, 0.0, 0.0]);
        let avoid = blocked(doc, &def);
        let id = sheetset::add_profile_frame(&mut def, &key, bounds, &avoid).map_err(said)?;
        let actions = put_def(doc, &def)?;
        apply(doc, actions)?;
        Ok(id)
    });
    r.unwrap_or_else(|e| format!("error: {e}"))
}

/// Adds a small frame showing the whole cave to a stored sheet, in a free top corner
/// ([`sheetset::add_inset_frame`]). The web draws the survey line and walls thin in it and outlines the main frame's
/// extent. One undo step in `sheets`. Returns the new frame's id, or `error: ...`.
#[wasm_bindgen]
pub fn sheet_add_inset(sheet: &str) -> String {
    let r = with_doc(|doc| {
        let mut def = one(doc, sheet)?;
        let scene = cave_scene::build(doc, ADJUSTED);
        let b = scene.bounds.ok_or("this cave has nothing to show")?;
        let avoid = blocked(doc, &def);
        let id =
            sheetset::add_inset_frame(&mut def, [b[0], b[1], b[3], b[4]], &avoid).map_err(said)?;
        let actions = put_def(doc, &def)?;
        apply(doc, actions)?;
        Ok(id)
    });
    r.unwrap_or_else(|e| format!("error: {e}"))
}

/// The legend of a stored sheet (empty `sheet`: the whole map, for the quick sheet), as JSON
/// `[{kind, label, count, sample?}]`: each line kind and symbol family (`symfam-…`, with its most used symbol as
/// `sample`) with something in the sheet's plan frames that they do not hide, and `centerline` likewise; the survey's
/// walls count as `wall`; most used first, at most 12. `[]` for no cave or no such sheet.
#[wasm_bindgen]
pub fn sheet_legend(sheet: &str) -> String {
    DOC.with(|d| {
        let slot = d.borrow();
        let out = slot
            .as_ref()
            .and_then(|doc| {
                if sheet.is_empty() {
                    return Some(legend(doc, None));
                }
                let def = all(doc).into_iter().find(|s| s.id == sheet)?;
                Some(legend(doc, Some(&def)))
            })
            .unwrap_or_default();
        serde_json::to_string(&out).unwrap_or_else(|_| "[]".into())
    })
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

#[cfg(test)]
mod registry_door_tests {
    use super::*;
    use crate::undo;

    const B: &str = "ANSI B -- 17 x 11";

    fn open() {
        let text = include_str!("../../cave-survey/tests/golden/PitfallCave.json");
        let mut v: serde_json::Value = serde_json::from_str(text).unwrap();
        v["sampleSections"] = serde_json::Value::Bool(true);
        assert!(!crate::open_demo(&v.to_string()).starts_with("error"));
    }

    fn stored() -> Vec<SheetDef> {
        serde_json::from_str(&sheets_list()).unwrap()
    }

    fn sheet(id: &str) -> SheetDef {
        stored().into_iter().find(|s| s.id == id).unwrap()
    }

    fn grid(group: &str, mode: &str, stations: &[&str]) -> String {
        serde_json::json!({
            "group": group, "paper": B, "turned": false, "feet_per_inch": 0.0, "metric": false,
            "mode": mode, "trip": "", "stations": stations, "hidden": [], "title": true, "values": {}
        })
        .to_string()
    }

    fn sections() -> Vec<cave_scene::SectionStation> {
        DOC.with(|d| {
            cave_scene::section_stations(
                d.borrow().as_ref().unwrap(),
                true,
                false,
                &cave_scene::ViewFilter::default(),
            )
        })
    }

    #[test]
    fn a_frame_change_is_one_undo_step_and_a_locked_frame_says_so() {
        open();
        let id = sheet_new("Sheet 1", B, false, 0.0, 0.0, 50.0);
        assert_eq!(
            sheet_set_frame(&id, "main", r#"{"feet_per_inch":20,"twist":370}"#),
            "ok"
        );
        let f = &sheet(&id).frames[0];
        assert_eq!((f.feet_per_inch, f.twist), (20.0, 10.0));
        assert!(undo("sheets"));
        let f = &sheet(&id).frames[0];
        assert_eq!(
            (f.feet_per_inch, f.twist),
            (50.0, 0.0),
            "scale and twist were one step"
        );
        assert_eq!(sheet_set_frame(&id, "main", r#"{"locked":true}"#), "ok");
        assert_eq!(
            sheet_set_frame(&id, "main", r#"{"feet_per_inch":10}"#),
            "error: this viewframe is locked: unlock it to change its scale or twist"
        );
        assert_eq!(
            sheet_set_frame(&id, "nope", "{}"),
            "error: no such viewframe"
        );
        assert_eq!(
            sheet_remove_frames(&id, r#"["main"]"#),
            "error: a sheet keeps at least one viewframe"
        );
    }

    #[test]
    fn a_sheet_rename_refuses_a_taken_name_and_a_new_paper_keeps_frames_on_it() {
        open();
        let _a = sheet_new("Sheet 1", B, false, 0.0, 0.0, 50.0);
        let b = sheet_new("Sheet 2", B, false, 0.0, 0.0, 50.0);
        assert_eq!(
            sheet_set(&b, r#"{"name":"sheet 1"}"#),
            "error: another sheet is already called sheet 1"
        );
        assert_eq!(
            sheet_set(&b, r#"{"name":"  "}"#),
            "error: a sheet needs a name"
        );
        assert_eq!(
            sheet_set(&b, r#"{"paper":"ISO A4 -- 297 x 210 mm","turned":true}"#),
            "ok"
        );
        let s = sheet(&b);
        let (w, h) = sheetset::paper_size(&s).unwrap();
        assert!(s.frames.iter().all(|f| f.rect[2] <= w && f.rect[3] <= h));
    }

    #[test]
    fn a_paper_change_keeps_the_stations_of_a_picked_grid_and_its_newer_keys() {
        open();
        let list = sections();
        let (a, b) = (list[5].id.clone(), list[2].id.clone());
        sheet_generate_sections(&grid("sections-1", "pick", &[&a, &b]));
        // a key a newer version wrote in the grid's kept settings
        DOC.with(|d| {
            let mut slot = d.borrow_mut();
            let doc = slot.as_mut().unwrap();
            let mut p: serde_json::Value =
                serde_json::from_str(&blobs::get(doc, "sheetgen:sections-1").unwrap()).unwrap();
            p["future"] = 7.into();
            let acts = blobs::put(doc, "sheetgen:sections-1", &p.to_string());
            doc.edit(acts).unwrap();
        });
        let r = sheet_grid_set("sections-1", r#"{"paper":"ISO A3 -- 420 x 297 mm"}"#);
        assert!(!r.starts_with("error"), "{r}");
        let shown: Vec<String> = stored()
            .into_iter()
            .flat_map(|s| s.frames)
            .map(|f| f.shows)
            .collect();
        assert_eq!(shown, vec![format!("section:{b}"), format!("section:{a}")]);
        assert!(stored().iter().all(|s| s.paper.starts_with("ISO A3")));
        let p: serde_json::Value = serde_json::from_str(&sheet_gen_params("sections-1")).unwrap();
        assert_eq!(
            (p["mode"].as_str(), p["future"].as_i64()),
            (Some("pick"), Some(7))
        );
        assert!(undo("sheets"));
        assert!(
            stored().iter().all(|s| s.paper.starts_with("ANSI B")),
            "one undo step"
        );
        assert!(sheet_grid_set("sections-1", r#"{"mode":"some"}"#).starts_with("error"));
        assert_eq!(sheet_grid_set("nope", "{}"), "error: no such section grid");
    }

    #[test]
    fn a_grid_title_field_changes_every_sheet_and_the_kept_settings() {
        open();
        sheet_generate_sections(&grid("sections-1", "all", &[]));
        assert_eq!(
            sheet_grid_set_title("sections-1", "location", "Big Hollow"),
            "ok"
        );
        let all = stored();
        assert!(!all.is_empty());
        assert!(
            all.iter()
                .all(|s| s.values["location"].text == "Big Hollow")
        );
        let p: serde_json::Value = serde_json::from_str(&sheet_gen_params("sections-1")).unwrap();
        assert_eq!(p["values"]["location"]["text"], "Big Hollow");
        assert!(undo("sheets"));
        assert!(
            stored().iter().all(|s| !s.values.contains_key("location")),
            "one undo step"
        );
        assert!(sheet_grid_set_title("sections-1", "sheetNumber", "2").starts_with("error"));
    }

    #[test]
    fn a_sheets_own_title_field_is_typed_and_given_back() {
        open();
        let id = sheet_new("Sheet 1", B, false, 0.0, 0.0, 50.0);
        assert_eq!(sheet_set_title(&id, "caveName", "Pitfall"), "ok");
        assert_eq!(sheet(&id).values["caveName"].text, "Pitfall");
        assert_eq!(sheet_set_title(&id, "caveName", ""), "ok");
        assert!(
            !sheet(&id).values.contains_key("caveName"),
            "it follows the notebook again"
        );
    }

    #[test]
    fn an_old_banded_sheet_grows_to_the_whole_box_once_and_off_the_undo_history() {
        open();
        let id = sheet_new("Sheet 1", B, false, 0.0, 0.0, 50.0);
        // the sheet as an older version stored it: the band on, the main frame above the furniture
        let mut old = sheet(&id);
        old.band = true;
        let filled = with_doc(|doc| Ok(context(doc).filled)).unwrap();
        old.frames[0].rect =
            sheetset::banded_rect(&old, &sheetset::effective_values(&old, &filled)).unwrap();
        store_raw(
            &format!("{PREFIX}{id}"),
            &serde_json::to_string(&old).unwrap(),
        );
        assert_eq!(sheet_unband(&id), "ok");
        let now = sheet(&id);
        assert!(!now.band);
        let (w, h) = sheetset::paper_size(&now).unwrap();
        let m = cave_sheet::MARGIN_INCHES;
        assert_eq!(now.frames[0].rect, [m, m, w - m, h - m]);
        assert_eq!(sheet_unband(&id), "ok", "nothing more to do");
        // the history holds the new sheet and the raw store, nothing for the adoption
        assert!(undo("sheets") && undo("sheets"));
        assert!(!undo("sheets"), "the adoption is on no undo history");
    }

    #[test]
    fn an_adoption_between_an_edit_and_its_undo_keeps_the_journals_undo_links() {
        use cave_oplog::OpStore;
        open();
        let id = sheet_new("Sheet 1", B, false, 0.0, 0.0, 50.0);
        let mut old = sheet(&id);
        old.band = true;
        let filled = with_doc(|doc| Ok(context(doc).filled)).unwrap();
        old.frames[0].rect =
            sheetset::banded_rect(&old, &sheetset::effective_values(&old, &filled)).unwrap();
        store_raw(
            &format!("{PREFIX}{id}"),
            &serde_json::to_string(&old).unwrap(),
        );
        // the person's own edit, then the one-time adoption, then their Undo and Redo
        assert_eq!(sheet_set(&id, r#"{"name":"Entrance"}"#), "ok");
        assert_eq!(sheet_unband(&id), "ok");
        assert!(!sheet(&id).band);
        assert!(undo("sheets"));
        assert_eq!(sheet(&id).name, "Sheet 1", "the Undo takes back the rename");
        assert!(crate::redo("sheets"));
        assert_eq!(sheet(&id).name, "Entrance", "Redo puts the rename back");
        let image = crate::file_image("cave-1", "Pitfall", "test", 1.0);
        let store = cave_oplog::MemoryOpStore::from_image(&image).unwrap();
        let mut txns: Vec<_> = crate::filelog::block_on(store.txns())
            .unwrap()
            .into_iter()
            .filter(|t| t.scope == "sheets")
            .collect();
        txns.sort_by_key(|t| t.txn);
        let plain: Vec<_> = txns.iter().filter(|t| t.label.is_empty()).collect();
        // the new sheet, the raw store, the rename, the adoption
        assert_eq!(plain.len(), 4, "{txns:?}");
        let (rename, adoption) = (plain[2], plain[3]);
        assert!(adoption.grp.is_none() && adoption.undoes.is_none());
        let u = txns.iter().find(|t| t.label == "undo").unwrap();
        assert_eq!(
            u.undoes,
            Some((rename.actor, rename.txn)),
            "the Undo names the rename, not the adoption"
        );
        let r = txns.iter().find(|t| t.label == "redo").unwrap();
        assert_eq!(r.undoes, Some((u.actor, u.txn)), "the Redo names the Undo");
    }

    #[test]
    fn removing_a_grid_leaves_other_groups_and_hand_sheets() {
        open();
        sheet_generate_sections(&grid("sections-1", "all", &[]));
        sheet_generate_sections(&grid("sections-2", "all", &[]));
        let hand = sheet_new("Hand", B, false, 0.0, 0.0, 50.0);
        assert_eq!(sheet_remove_group("sections-1"), "ok");
        let left = stored();
        let group = |s: &SheetDef, g: &str| s.auto.as_ref().is_some_and(|a| a.group == g);
        assert!(!left.iter().any(|s| group(s, "sections-1")));
        assert!(left.iter().any(|s| group(s, "sections-2")));
        assert!(left.iter().any(|s| s.id == hand));
        assert_eq!(sheet_gen_params("sections-1"), "null");
        assert!(undo("sheets"));
        assert!(
            stored().iter().any(|s| group(s, "sections-1")),
            "one undo step brings it back"
        );
        assert_eq!(sheet_remove_group("nope"), "error: no such section grid");
    }

    fn store_raw(key: &str, text: &str) {
        with_doc(|doc| {
            let acts = blobs::put(doc, key, text);
            apply(doc, acts)
        })
        .unwrap();
    }

    fn raw(key: &str) -> Option<String> {
        DOC.with(|d| blobs::get(d.borrow().as_ref().unwrap(), key))
    }

    #[test]
    fn a_sheet_this_version_cannot_read_keeps_its_id_and_is_never_overwritten() {
        open();
        store_raw("sheet:sheet-1", r#"{"id":"sheet-1","name":7}"#);
        let id = sheet_new("Sheet 1", B, false, 0.0, 0.0, 50.0);
        assert_eq!(id, "sheet-2", "an unreadable sheet's id is not reused");
        sheet_generate_sections(&grid("sections-1", "all", &[]));
        let first = stored()
            .into_iter()
            .find(|s| s.auto.as_ref().is_some_and(|a| a.group == "sections-1"))
            .unwrap()
            .id;
        let key = format!("sheet:{first}");
        store_raw(&key, "{damaged");
        let r: serde_json::Value =
            serde_json::from_str(&sheet_generate_sections(&grid("sections-1", "all", &[])))
                .unwrap();
        assert_eq!(
            raw(&key).as_deref(),
            Some("{damaged"),
            "laid out again: left alone"
        );
        assert!(r["kept"].as_array().unwrap().iter().any(|k| k == &first));
        assert_eq!(
            raw("sheet:sheet-1").as_deref(),
            Some(r#"{"id":"sheet-1","name":7}"#)
        );
    }

    #[test]
    fn a_grid_scale_outside_the_range_is_refused_in_words() {
        open();
        sheet_generate_sections(&grid("sections-1", "all", &[]));
        let bad = "error: a grid's scale must be between 1:10 and 1:100000 (or 0 for the best fit)";
        assert_eq!(
            sheet_grid_set("sections-1", r#"{"feet_per_inch":0.5}"#),
            bad
        );
        assert_eq!(
            sheet_grid_set("sections-1", r#"{"feet_per_inch":10000}"#),
            bad
        );
        assert_eq!(sheet_grid_set("sections-1", r#"{"feet_per_inch":-1}"#), bad);
        assert!(!sheet_grid_set("sections-1", r#"{"feet_per_inch":0}"#).starts_with("error"));
        assert!(
            !sheet_grid_set("sections-1", r#"{"feet_per_inch":0.8333333333}"#).starts_with("error")
        );
    }
}

#[cfg(test)]
mod layout_tests {
    use super::*;
    use crate::undo;

    const B: &str = "ANSI B -- 17 x 11";

    fn open(json: &str) {
        assert!(!crate::open_demo(json).starts_with("error"));
    }

    fn pitfall() {
        open(include_str!(
            "../../cave-survey/tests/golden/PitfallCave.json"
        ));
    }

    fn plumbline() {
        open(include_str!(
            "../../cave-survey/tests/golden/PlumblinePit.json"
        ));
    }

    fn sheet(id: &str) -> SheetDef {
        DOC.with(|d| one(d.borrow().as_ref().unwrap(), id).unwrap())
    }

    /// The open cave's plan box, metres.
    fn bounds() -> [f64; 6] {
        DOC.with(|d| {
            cave_scene::build(d.borrow().as_ref().unwrap(), ADJUSTED)
                .bounds
                .unwrap()
        })
    }

    /// A sheet over the whole cave at a scale that fits it.
    fn whole_cave_sheet() -> String {
        let b = bounds();
        let paper = cave_sheet::papers()
            .into_iter()
            .find(|p| p.name == B)
            .unwrap();
        let fit = cave_sheet::fit(
            (b[3] - b[0]) * cave_sheet::FT_PER_M,
            (b[4] - b[1]) * cave_sheet::FT_PER_M,
            &paper,
            0.0,
            Some(false),
        );
        let id = sheet_new(
            "Sheet 1",
            B,
            false,
            (b[0] + b[3]) / 2.0,
            (b[1] + b[4]) / 2.0,
            fit.scale,
        );
        assert!(!id.starts_with("error"), "{id}");
        id
    }

    fn entries(sheet: &str) -> Vec<serde_json::Value> {
        serde_json::from_str(&sheet_legend(sheet)).unwrap()
    }

    fn sorted_and_short(list: &[serde_json::Value]) {
        assert!(!list.is_empty());
        assert!(list.len() <= 12, "{}", list.len());
        let counts: Vec<u64> = list.iter().map(|e| e["count"].as_u64().unwrap()).collect();
        assert!(
            counts.windows(2).all(|w| w[0] >= w[1]),
            "most used first: {counts:?}"
        );
        for e in list {
            assert!(
                !e["kind"].as_str().unwrap().is_empty() && !e["label"].as_str().unwrap().is_empty()
            );
        }
    }

    #[test]
    fn the_legend_of_pitfall_cave_lists_what_its_sheet_shows() {
        pitfall();
        let whole = entries("");
        sorted_and_short(&whole);
        let kinds: Vec<&str> = whole.iter().map(|e| e["kind"].as_str().unwrap()).collect();
        assert!(
            kinds.contains(&"centerline") && kinds.contains(&"wall"),
            "{kinds:?}"
        );
        assert!(
            !kinds.contains(&"station") && !kinds.contains(&"passage-wall"),
            "no station marks on a sheet, and the survey walls key as walls: {kinds:?}"
        );
        // a symbol put on the map shows as its family, with itself as the sample
        let b = bounds();
        let sym = cave_symbols::catalogue().first().unwrap();
        let (cx, cy) = ((b[0] + b[3]) / 2.0, (b[1] + b[4]) / 2.0);
        let at = format!("[[{cx},{cy}],[{},{cy}]]", cx + 1.0);
        assert_eq!(
            crate::add_map_line(&sym.key, &at, "", false, ADJUSTED, "", ""),
            "ok"
        );
        let fam = cave_style::family_key(&sym.category);
        let whole = entries("");
        let e = whole
            .iter()
            .find(|e| e["kind"] == fam.as_str())
            .expect("the symbol's family");
        assert_eq!(e["sample"], sym.key.as_str());
        assert_eq!(e["label"], sym.category.as_str());
        // a stored sheet lists what its frames show and not what they hide
        let id = whole_cave_sheet();
        let on_sheet = entries(&id);
        sorted_and_short(&on_sheet);
        assert!(on_sheet.iter().any(|e| e["kind"] == "centerline"));
        assert_eq!(
            sheet_set_frame(&id, "main", r#"{"hidden":["centerline"]}"#),
            "ok"
        );
        assert!(!entries(&id).iter().any(|e| e["kind"] == "centerline"));
        assert_eq!(sheet_legend("no-such-sheet"), "[]");
    }

    #[test]
    fn a_passage_name_is_words_and_stays_out_of_the_legend() {
        pitfall();
        let b = bounds();
        let (cx, cy) = ((b[0] + b[3]) / 2.0, (b[1] + b[4]) / 2.0);
        let at = format!(
            "[[{cx},{cy}],[{},{}],[{},{cy}]]",
            cx + 1.0,
            cy + 0.5,
            cx + 2.0
        );
        assert_eq!(
            crate::add_map_line("name", &at, "", false, ADJUSTED, "Main Drag", ""),
            "ok"
        );
        let whole = entries("");
        assert!(
            !whole.iter().any(|e| e["kind"] == "name"),
            "a name is words on the map, not a kind to key: {whole:?}"
        );
        let id = whole_cave_sheet();
        assert!(!entries(&id).iter().any(|e| e["kind"] == "name"));
    }

    #[test]
    fn a_sheet_with_a_legend_draws_its_placeholder_sized_by_the_entries() {
        pitfall();
        let id = whole_cave_sheet();
        let mut def = sheet(&id);
        def.pieces.push(sheetset::PieceDef {
            kind: "legend".into(),
            frame: String::new(),
            at: None,
            extra: Default::default(),
        });
        assert_eq!(sheet_put(&serde_json::to_string(&def).unwrap()), "ok");
        let r: serde_json::Value = serde_json::from_str(&sheet_render(&id, -1)).unwrap();
        let l = r["shapes"]
            .as_array()
            .unwrap()
            .iter()
            .find(|s| s["t"] == "legend")
            .expect("a legend");
        let n = entries(&id).len() as u64;
        assert_eq!(l["rows"].as_u64().unwrap(), n.div_ceil(2).max(1));
        assert!(
            r["warnings"].as_array().unwrap().is_empty(),
            "{}",
            r["warnings"]
        );
        // the count the web already has is used as given (held to 12), so drawing never reads the map again
        let rows = |n: i32| {
            let r: serde_json::Value = serde_json::from_str(&sheet_render(&id, n)).unwrap();
            let l = r["shapes"]
                .as_array()
                .unwrap()
                .iter()
                .find(|s| s["t"] == "legend")
                .cloned()
                .unwrap();
            l["rows"].as_u64().unwrap()
        };
        assert_eq!(rows(3), 2);
        assert_eq!(rows(500), 6);
    }

    #[test]
    fn pieces_go_on_and_off_through_one_door() {
        pitfall();
        let id = whole_cave_sheet();
        let count = |k: &str| sheet(&id).pieces.iter().filter(|p| p.kind == k).count();
        let has_shape = |t: &str| {
            let r: serde_json::Value = serde_json::from_str(&sheet_render(&id, -1)).unwrap();
            r["shapes"].as_array().unwrap().iter().any(|s| s["t"] == t)
        };
        for (k, shape) in [("legend", "legend"), ("key", "keyramp")] {
            assert_eq!(sheet_set_piece(&id, k, true), "ok");
            assert_eq!(count(k), 1);
            assert!(has_shape(shape), "{k} drawn");
            let before = sheet(&id);
            assert_eq!(sheet_set_piece(&id, k, true), "ok");
            assert_eq!(sheet(&id), before, "on twice changes nothing");
            assert_eq!(sheet_set_piece(&id, k, false), "ok");
            assert_eq!(count(k), 0);
            assert!(!has_shape(shape));
            assert_eq!(sheet_set_piece(&id, k, false), "ok");
            assert_eq!(count(k), 0);
        }
        assert!(sheet_set_piece(&id, "station", true).starts_with("error"));
        assert!(sheet_set_piece("no-such-sheet", "key", true).starts_with("error"));
    }

    #[test]
    fn the_page_look_reaches_stored_and_quick_sheets() {
        pitfall();
        let id = whole_cave_sheet();
        let styled = |r: &serde_json::Value| {
            r["shapes"]
                .as_array()
                .unwrap()
                .iter()
                .any(|s| s["t"] == "styled")
        };
        let render = || serde_json::from_str::<serde_json::Value>(&sheet_render(&id, -1)).unwrap();
        assert!(!styled(&render()));
        assert_eq!(crate::style::set_page_look("title", "banner"), "ok");
        assert!(styled(&render()));
        let look: serde_json::Value = serde_json::from_str(&crate::style::page_look()).unwrap();
        assert_eq!(
            look,
            serde_json::json!({"title": "banner", "north": "arrow", "bar": "blocks"})
        );
        let plan: serde_json::Value = serde_json::from_str(&crate::sheet_plan(
            100.0, 60.0, 1, 0, 0.0, "Pitfall", "[]", true, true, true, false, 5,
        ))
        .unwrap();
        let shapes = plan["shapes"].as_array().unwrap();
        assert!(shapes.iter().any(|s| s["t"] == "styled"));
        assert!(shapes.iter().any(|s| s["t"] == "legend" && s["rows"] == 3));
        assert!(crate::style::set_page_look("title", "fancy").starts_with("error"));
        // an own preset saves the page look under `page`
        let parts: serde_json::Value =
            serde_json::from_str(&crate::style::map_style_parts()).unwrap();
        assert_eq!(parts[cave_draw::PAGE_KIND]["title"], "banner");
        let style: serde_json::Value = serde_json::from_str(&crate::style::map_style()).unwrap();
        assert_eq!(style["changed"], true);
    }

    fn check_new_frame(id: &str, frame: &str) {
        let def = sheet(id);
        let f = def.frames.iter().find(|f| f.id == frame).unwrap();
        let m = sheetset::default_rect(&def).unwrap();
        assert!(
            f.rect[0] >= m[0] - 1e-9
                && f.rect[1] >= m[1] - 1e-9
                && f.rect[2] <= m[2] + 1e-9
                && f.rect[3] <= m[3] + 1e-9,
            "{frame} inside the margin: {:?}",
            f.rect
        );
        assert!(f.rect[2] > f.rect[0] && f.rect[3] > f.rect[1]);
        assert!(f.feet_per_inch.is_finite() && f.feet_per_inch > 0.0);
    }

    fn adds_a_profile_and_an_inset() {
        let id = whole_cave_sheet();
        let p = sheet_add_profile(&id, "");
        assert!(p.starts_with("profile-"), "{p}");
        check_new_frame(&id, &p);
        let def = sheet(&id);
        let f = def.frames.iter().find(|f| f.id == p).unwrap();
        let run = sheetset::profile_run(f).unwrap().to_string();
        assert!(
            crate::profile_band(&run, ADJUSTED) != "null",
            "the web draws it from the band"
        );
        assert_eq!(f.label, sheetset::PROFILE_LABEL);
        let i = sheet_add_inset(&id);
        assert_eq!(i, "inset-1");
        check_new_frame(&id, &i);
        let def = sheet(&id);
        let (a, b) = (
            def.frames.iter().find(|f| f.id == p).unwrap().rect,
            def.frames.iter().find(|f| f.id == i).unwrap().rect,
        );
        let overlap = a[0] < b[2] && a[2] > b[0] && a[1] < b[3] && a[3] > b[1];
        assert!(!overlap, "profile {a:?} and inset {b:?}");
        // each add is one step in the sheet's history
        assert!(undo("sheets"));
        assert!(!sheet(&id).frames.iter().any(|f| f.id == i));
        assert!(sheet(&id).frames.iter().any(|f| f.id == p));
        assert_eq!(sheet_add_profile(&id, "no-such-run"), "error: no such run");
        assert_eq!(sheet_add_inset("nope"), "error: no such sheet");
    }

    #[test]
    fn a_profile_frame_given_another_run_shows_that_runs_middle() {
        pitfall();
        let id = whole_cave_sheet();
        let p = sheet_add_profile(&id, "");
        let first = sheetset::profile_run(sheet(&id).frames.iter().find(|f| f.id == p).unwrap())
            .unwrap()
            .to_string();
        let runs: Vec<serde_json::Value> =
            serde_json::from_str(&crate::profile_runs(ADJUSTED)).unwrap();
        let other = runs
            .iter()
            .map(|r| r["key"].as_str().unwrap().to_string())
            .find(|k| *k != first)
            .expect("Pitfall Cave has more than one run");
        let band: serde_json::Value =
            serde_json::from_str(&crate::profile_band(&other, ADJUSTED)).unwrap();
        let b: Vec<f64> = band["bounds"]
            .as_array()
            .unwrap()
            .iter()
            .map(|v| v.as_f64().unwrap())
            .collect();
        let edit = serde_json::json!({ "run": other }).to_string();
        assert_eq!(sheet_set_frame(&id, &p, &edit), "ok");
        let f = sheet(&id).frames.into_iter().find(|f| f.id == p).unwrap();
        assert_eq!(f.shows, format!("profile:{other}"));
        let mid = [(b[0] + b[2]) / 2.0, (b[1] + b[3]) / 2.0];
        assert!((f.center[0] - mid[0]).abs() < 1e-9 && (f.center[1] - mid[1]).abs() < 1e-9);
        // one step in the sheet's history
        assert!(undo("sheets"));
        let f = sheet(&id).frames.into_iter().find(|f| f.id == p).unwrap();
        assert_eq!(f.shows, format!("profile:{first}"));
    }

    #[test]
    fn profile_and_inset_frames_go_on_pitfall_cave() {
        pitfall();
        adds_a_profile_and_an_inset();
    }

    #[test]
    fn profile_and_inset_frames_go_on_plumbline_pit() {
        plumbline();
        adds_a_profile_and_an_inset();
    }

    #[test]
    fn two_devices_adding_frames_to_one_sheet_end_up_the_same() {
        pitfall();
        let id = whole_cave_sheet();
        let base = DOC.with(|d| d.borrow().as_ref().unwrap().clone());
        let copy = |actor: u64| {
            let mut d = Document::new(cave_doc::ActorId(actor));
            for op in base.snapshot() {
                d.apply(&op).unwrap();
            }
            d
        };
        let (mut x, mut y) = (copy(2), copy(3));
        let mut dx = one(&x, &id).unwrap();
        sheetset::add_profile_frame(&mut dx, "A", [0.0, -10.0, 50.0, 0.0], &[]).unwrap();
        let ox = x.edit(put_def(&x, &dx).unwrap()).unwrap().ops;
        let mut dy = one(&y, &id).unwrap();
        sheetset::add_inset_frame(&mut dy, [0.0, 0.0, 50.0, 30.0], &[]).unwrap();
        let oy = y.edit(put_def(&y, &dy).unwrap()).unwrap().ops;
        let (mut p, mut q) = (copy(4), copy(5));
        for op in ox.iter().chain(&oy) {
            p.apply(op).unwrap();
        }
        for op in oy.iter().chain(&ox) {
            q.apply(op).unwrap();
        }
        assert_eq!(p, q, "either order gives the same cave");
        assert_eq!(one(&p, &id).unwrap(), one(&q, &id).unwrap());
    }
}
