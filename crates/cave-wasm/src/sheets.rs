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
    let scope = SCOPE_NOW.with(|s| *s.borrow());
    record_edit(scope, &edit);
    Ok(())
}

thread_local! {
    /// The undo history a sheet edit goes to: `sheets`, or the panel a viewframe override was changed from
    /// ([`in_scope`]).
    static SCOPE_NOW: std::cell::RefCell<&'static str> = const { std::cell::RefCell::new("sheets") };
}

/// The histories a viewframe override may undo in: the Sheet panel's (`sheets`) or the Layers panel's (`layers`). An
/// edit undoes in the panel where it was made (CLAUDE.md: every panel keeps its own history).
fn scope_of(scope: &str) -> Option<&'static str> {
    match scope.trim() {
        "" | "sheets" => Some("sheets"),
        "layers" => Some("layers"),
        _ => None,
    }
}

/// Runs `f` with sheet edits recorded in `scope` (see [`scope_of`]); `error: ...` for a history no viewframe edit
/// goes to.
fn in_scope(scope: &str, f: impl FnOnce() -> String) -> String {
    let Some(scope) = scope_of(scope) else {
        return "error: Say which panel the change was made in.".into();
    };
    let before = SCOPE_NOW.with(|s| std::mem::replace(&mut *s.borrow_mut(), scope));
    let r = f();
    SCOPE_NOW.with(|s| *s.borrow_mut() = before);
    r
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
        SheetError::BadOverride(part) => format!("not a {part} a layer can take in a viewframe"),
        SheetError::BadKey(key) => format!("not a layer or trip: {key}"),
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

/// One line of a sheet's legend: one layer.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct LegendEntry {
    /// The palette key it is drawn with (`wall`, `symfam-formations`, `centerline`, ...).
    pub kind: String,
    /// The words beside its sample: its layer's name (`Wall`; `Plan wall` in a legend that mixes views; `Survey line`;
    /// a layer of your own's name).
    pub label: String,
    /// The layer it lists (id as text).
    pub layer: String,
    /// How many of it the sheet shows (lines, symbols or legs).
    pub count: usize,
    /// For a symbol family, its most used symbol (the sample to draw).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sample: Option<String>,
}

/// The view a frame shows, whose layers its overrides and Shows buttons reach: a profile frame's profile, a section
/// cell's sections, any other (plan frames, insets) plan.
fn frame_plane(f: &sheetset::Viewframe) -> cave_layers::Plane {
    shows_plane(&f.shows)
}

/// The view a frame whose `shows` is `shows` shows (see [`frame_plane`]).
fn shows_plane(shows: &str) -> cave_layers::Plane {
    let shows = shows.trim();
    if shows.starts_with(sheetset::PROFILE_SHOWS) {
        cave_layers::Plane::Profile
    } else if shows.starts_with("section:") {
        cave_layers::Plane::Section
    } else {
        cave_layers::Plane::Plan
    }
}

/// The layer ids (as text) an older frame's hidden kind stands for in a frame showing `plane`
/// ([`cave_layers::layers_from_hidden`]).
fn layers_in(plane: cave_layers::Plane) -> impl Fn(&str) -> Vec<String> {
    move |kind: &str| {
        cave_layers::layers_from_hidden(&[kind.to_string()], plane)
            .into_iter()
            .map(|id| id.to_string())
            .collect()
    }
}

/// A viewframe as placed on its sheet, an older frame's hidden kinds read as VP Show off on their layers (`hidden`
/// keeps only a section cell's own switches). Its trip overrides are not read here (see [`frame_hides`]).
fn placed(f: &sheetset::Viewframe) -> sheetset::Placed {
    sheetset::Placed {
        id: f.id.clone(),
        rect: f.rect,
        clip: f.clip.clone(),
        center: f.center,
        k: cave_sheet::FT_PER_M / f.feet_per_inch,
        twist: f.twist,
        hidden: cell_keys(&f.hidden),
        label: f.label.clone(),
        shows: f.shows.clone(),
        layers: sheetset::effective_layers(f, &layers_in(frame_plane(f))),
        hide: Vec::new(),
        drop: Vec::new(),
    }
}

/// A frame's hidden list with only a section cell's own switches.
fn cell_keys(hidden: &[String]) -> Vec<String> {
    hidden
        .iter()
        .filter(|k| sheetset::CELL_KEYS.contains(&k.as_str()))
        .cloned()
        .collect()
}

/// The things (ids as text) frame `f`'s trip overrides hide.
fn frame_hides(doc: &Document, f: &sheetset::Viewframe) -> Vec<String> {
    cave_layers::frame_hides(doc, &f.trips)
        .into_iter()
        .map(|id| id.to_string())
        .collect()
}

/// The trips (ids as text) whose survey walls and passage frame `f`'s trip overrides leave out: on the Profile walls
/// layer for a profile frame, the Passage walls layer for any other ([`cave_layers::frames::frame_survey_drops`]).
fn frame_drops(f: &sheetset::Viewframe) -> Vec<String> {
    let kind = if sheetset::is_profile(f) {
        "profile-wall"
    } else {
        "passage-wall"
    };
    cave_layers::frames::frame_survey_drops(&f.trips, kind)
        .into_iter()
        .map(|id| id.to_string())
        .collect()
}

/// Sheet `def` as the web reads it: each older frame's hidden kinds as VP Show off on their layers
/// ([`sheetset::convert_hidden`]). What is stored changes only on that frame's next edit.
fn normalized(mut def: SheetDef) -> SheetDef {
    for f in &mut def.frames {
        sheetset::convert_hidden(f, &layers_in(frame_plane(f)));
    }
    def
}

/// True when a VP override list (`layers`, ids as text) hides layer `layer` (VP Show off).
fn vp_hidden(
    layers: &std::collections::BTreeMap<String, sheetset::FrameLayer>,
    layer: &str,
) -> bool {
    layers.get(layer).is_some_and(|l| l.show == Some(false))
}

/// The legend of sheet `def` (`None`: the whole map, as the quick sheet shows it): every layer with something inside
/// one of its plan frames that does not hide it (a line kind's, a symbol family's, a layer of your own), and the survey
/// line likewise, each labelled with its layer's name: the short name while every drawn entry is of one view ("Wall"),
/// the full name when they mix views ("Plan wall", "Profile wall"); the survey's walls count with the plan Wall layer (both
/// are drawn as the cave's walls). No stations: sheets draw no station marks. Most used first (then by kind), at most
/// [`cave_sheet::LEGEND_MAX`].
fn legend(doc: &Document, def: Option<&SheetDef>) -> Vec<LegendEntry> {
    let plans: Vec<sheetset::Placed> = def
        .map(|d| {
            d.frames
                .iter()
                .filter(|f| sheetset::is_plan(f))
                .map(|f| sheetset::Placed {
                    hide: frame_hides(doc, f),
                    ..placed(f)
                })
                .collect()
        })
        .unwrap_or_default();
    // true when a map point of thing `id` (none for the survey's walls) on layer `layer` shows in some plan frame
    // whose VP Show and trip overrides let it through (what the cave hides is left out before this)
    let shows = |p: [f64; 2], layer: &str, id: Option<&str>| {
        def.is_none()
            || plans.iter().any(|f| {
                let q = f.to_paper(p[0], p[1]);
                !vp_hidden(&f.layers, layer)
                    && !id.is_some_and(|id| f.hide.iter().any(|h| h == id))
                    && q[0] >= f.rect[0]
                    && q[0] <= f.rect[2]
                    && q[1] >= f.rect[1]
                    && q[1] <= f.rect[3]
            })
    };
    // one line per layer (legends list entries by layer): its name (see below for short or full), the
    // kind its sample is drawn as, how many, and the most used symbol of a family
    type Count = (
        usize,
        String,
        String,
        std::collections::BTreeMap<String, usize>,
    );
    let mut counts: std::collections::BTreeMap<String, Count> = std::collections::BTreeMap::new();
    let rows = cave_layers::list(doc);
    let fulls: std::collections::BTreeMap<String, String> = rows
        .iter()
        .map(|r| (r.id.to_string(), r.full.clone()))
        .collect();
    let shorts: std::collections::BTreeMap<String, String> = rows
        .iter()
        .map(|r| (r.id.to_string(), r.name.clone()))
        .collect();
    let label_of = |key: &str| {
        let s = cave_style::style(key);
        if s.key == key {
            s.label.to_string()
        } else {
            key.to_string()
        }
    };
    let full_of = |layer: &str, kind: &str, fallback: &str| {
        fulls
            .get(layer)
            .cloned()
            .or_else(|| cave_layers::kind(kind).map(|k| k.full))
            .unwrap_or_else(|| fallback.to_string())
    };
    let mut count = |layer: &str, kind: &str, label: String, sample: Option<&str>| {
        let e = counts
            .entry(layer.to_string())
            .or_insert_with(|| (0, label, kind.to_string(), Default::default()));
        e.0 += 1;
        if let Some(s) = sample {
            *e.3.entry(s.to_string()).or_default() += 1;
        }
    };
    let filter = crate::cave_filter(doc);
    let layer_of = |id: &str| {
        id.parse::<cave_id::Id>()
            .ok()
            .and_then(|i| cave_layers::effective_layer(doc, i))
            .map(|l| l.to_string())
            .unwrap_or_default()
    };
    for line in cave_scene::map_lines_3d_filtered(doc, ADJUSTED, &filter) {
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
        let layer = layer_of(&line.id);
        if line
            .points
            .iter()
            .any(|p| shows([p[0], p[1]], &layer, Some(&line.id)))
        {
            let label = full_of(&layer, &key, &label);
            count(&layer, &key, label, symbol.map(|s| s.key.as_str()));
        }
    }
    let scene = cave_scene::build_filtered(doc, ADJUSTED, &filter);
    let centre = cave_layers::default_layer_id("centerline").to_string();
    // the survey line: plain legs (closure and tie legs are drawn as their own kinds, judged by their role's layer
    // and trip, and are not listed)
    for leg in scene
        .legs
        .iter()
        .filter(|l| l.style == cave_scene::LegStyle::New)
    {
        let id = Some(leg.shot.as_str());
        if shows([leg.from[0], leg.from[1]], &centre, id)
            || shows([leg.to[0], leg.to[1]], &centre, id)
        {
            let label = full_of(&centre, "centerline", &label_of("centerline"));
            count(&centre, "centerline", label, None);
        }
    }
    // the survey's walls are drawn as the cave's walls: listed with the plan Wall layer
    let walls = cave_layers::default_layer_id("passage-wall").to_string();
    let wall = cave_layers::default_layer_id("wall").to_string();
    for w in &scene.walls {
        if w.iter().any(|p| shows([p[0], p[1]], &walls, None)) {
            let label = full_of(&wall, "wall", &label_of("wall"));
            count(&wall, "wall", label, None);
        }
    }
    let mut out: Vec<LegendEntry> = counts
        .into_iter()
        .map(|(layer, (count, label, kind, samples))| LegendEntry {
            label,
            kind,
            count,
            layer,
            sample: samples
                .into_iter()
                .max_by(|a, b| a.1.cmp(&b.1).then(b.0.cmp(&a.0)))
                .map(|(k, _)| k),
        })
        .collect();
    out.sort_by(|a, b| {
        b.count
            .cmp(&a.count)
            .then(a.kind.cmp(&b.kind))
            .then(a.label.cmp(&b.label))
    });
    out.truncate(usize::from(cave_sheet::LEGEND_MAX));
    name_by_view(doc, &mut out, &shorts);
    out
}

/// Gives legend entries (labelled with their layers' full names) their short names when every drawn entry is of one
/// view: the full name says the view only where nothing else does ("Wall" in a plan legend; "Plan wall" and "Profile
/// wall" once a legend mixes views). `shorts` is each listed layer's short name; a survey layer has one name.
fn name_by_view(
    doc: &Document,
    entries: &mut [LegendEntry],
    shorts: &std::collections::BTreeMap<String, String>,
) {
    let plane_of = |layer: &str| {
        layer
            .parse::<cave_id::Id>()
            .ok()
            .and_then(|l| cave_layers::layer_plane(doc, l))
    };
    let planes: std::collections::BTreeSet<cave_layers::Plane> =
        entries.iter().filter_map(|e| plane_of(&e.layer)).collect();
    if planes.len() > 1 {
        return;
    }
    for e in entries.iter_mut() {
        if plane_of(&e.layer).is_none() {
            continue;
        }
        if let Some(short) = shorts
            .get(&e.layer)
            .cloned()
            .or_else(|| cave_layers::kind(&e.kind).map(|k| k.name))
        {
            e.label = short;
        }
    }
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

/// Every stored sheet, as a JSON array of sheet definitions; an older frame's hidden kinds read as VP Show off on
/// their layers (`layers`), as they are stored on that frame's next edit.
#[wasm_bindgen]
pub fn sheets_list() -> String {
    DOC.with(|d| {
        let v: Vec<SheetDef> = d
            .borrow()
            .as_ref()
            .map(all)
            .unwrap_or_default()
            .into_iter()
            .map(normalized)
            .collect();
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
/// Each frame carries its layer overrides (`layers`: layer id → `{show, color, weight, linetype, opacity}`, an older
/// frame's hidden kinds read as VP Show off), only a section cell's own switches in `hidden`, and `hide`: the things
/// its trip overrides hide.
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
            let mut r = sheetset::render(&def, &context_for(doc, &def, known))?;
            for (p, f) in r.frames.iter_mut().zip(&def.frames) {
                p.layers = sheetset::effective_layers(f, &layers_in(frame_plane(f)));
                p.hidden = cell_keys(&f.hidden);
                p.hide = frame_hides(doc, f);
                p.drop = frame_drops(f);
            }
            Some(r)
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
/// `hidden`, `run`, `layers`, `trips`). A profile frame given another `run` is centred on that run's band. `layers`
/// merges VP overrides (`{"<layer id>": {"show": false, "color": "#rrggbb", "weight": mm, "linetype": name,
/// "opacity": 0..1}}`; a part `null` clears it, a layer `null` or `{}` clears its override); `trips` merges trip
/// overrides (`{"<trip>" or "<trip>|<layer>": false}`; `true` or `null` clears). An older frame's hidden kinds are
/// rewritten as VP Show off in the same step. One undo step in `sheets`.
/// Returns `ok` or `error: ...` in words.
#[wasm_bindgen]
pub fn sheet_set_frame(sheet: &str, frame: &str, edit: &str) -> String {
    sheet_set_frame_in(sheet, frame, edit, "sheets")
}

/// [`sheet_set_frame`] as one undo step in `scope`: the panel the change was made in (`sheets`, or `layers` for a
/// viewframe override changed in the Layers panel or tab).
#[wasm_bindgen]
pub fn sheet_set_frame_in(sheet: &str, frame: &str, edit: &str, scope: &str) -> String {
    in_scope(scope, || set_frame(sheet, frame, edit))
}

fn set_frame(sheet: &str, frame: &str, edit: &str) -> String {
    change_sheet(sheet, |doc, def| {
        let mut e: FrameEdit = serde_json::from_str(edit).map_err(|e| e.to_string())?;
        let old: Vec<String> = def
            .frames
            .iter()
            .find(|f| f.id == frame)
            .map(|f| f.hidden.clone())
            .unwrap_or_default();
        if e.hidden.is_none()
            && let Some(f) = def.frames.iter_mut().find(|f| f.id == frame)
        {
            sheetset::convert_hidden(f, &layers_in(frame_plane(f)));
        }
        if let Some(run) = e.run.as_deref().map(str::trim).filter(|r| !r.is_empty()) {
            e.run_band = cave_scene::profile_scene(doc, run, ADJUSTED).and_then(|b| b.bounds);
        }
        sheetset::edit_frame(def, frame, &e).map_err(said)?;
        // an older caller's `hidden` is its whole list of kinds not shown: the old list's kinds are dropped without
        // being converted, a kind it no longer lists is shown again (VP Show back to the layer), and the new list's
        // kinds are stored as VP Show off
        if e.hidden.is_some()
            && let Some(f) = def.frames.iter_mut().find(|f| f.id == frame)
        {
            let gone: Vec<String> = old
                .iter()
                .filter(|k| !sheetset::CELL_KEYS.contains(&k.as_str()) && !f.hidden.contains(k))
                .flat_map(|k| layers_in(frame_plane(f))(k))
                .collect();
            sheetset::clear_vp_show(f, &gone);
            sheetset::convert_hidden(f, &layers_in(frame_plane(f)));
        }
        Ok(())
    })
}

/// The layer ids of a JSON array (`["<id>", ...]`), trimmed, empty ones left out.
fn layer_list(json: &str) -> Result<Vec<String>, String> {
    let v: Vec<String> = serde_json::from_str(json).map_err(|e| e.to_string())?;
    Ok(v.into_iter()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .collect())
}

/// Reads every stored sheet fresh, changes them with `change` and stores those it changed as ONE step in `sheets`
/// (nothing when none changed).
fn change_all_sheets(change: impl FnOnce(&mut [SheetDef]) -> Result<(), String>) -> String {
    status(with_doc(|doc| {
        let mut defs = all(doc);
        let before = defs.clone();
        change(&mut defs)?;
        let mut actions = Vec::new();
        for (d, b) in defs.iter().zip(&before) {
            if d != b {
                actions.extend(put_def(doc, d)?);
            }
        }
        if actions.is_empty() {
            return Ok(());
        }
        apply(doc, actions)
    }))
}

/// "Hide in all viewframes except current": VP Show off for the layers `layers` (JSON array of layer ids) in every
/// viewframe of EVERY stored sheet of the cave but `frame` of sheet `sheet` (Nathan, 2026-12-23: "Every sheet";
/// [`sheetset::hide_except`]); older frames' hidden kinds are rewritten as layers in the same step. One undo step in
/// `scope`, the panel it was chosen in (`layers` from the Layers panel; `sheets`). Returns `ok` or `error: ...` in
/// words.
#[wasm_bindgen]
pub fn sheet_hide_except(sheet: &str, frame: &str, layers: &str, scope: &str) -> String {
    in_scope(scope, || hide_except(sheet, frame, layers))
}

fn hide_except(sheet: &str, frame: &str, layers: &str) -> String {
    change_all_sheets(|defs| {
        let ids = layer_list(layers)?;
        if ids.is_empty() {
            return Err("choose a layer".into());
        }
        if !defs
            .iter()
            .any(|d| d.id == sheet && d.frames.iter().any(|f| f.id == frame))
        {
            return Err(said(SheetError::NoFrame));
        }
        // the current frame is left as it is (its old hidden kinds too)
        for d in defs.iter_mut() {
            let here = d.id == sheet;
            for f in d.frames.iter_mut().filter(|f| !(here && f.id == frame)) {
                sheetset::convert_hidden(f, &layers_in(frame_plane(f)));
            }
        }
        sheetset::hide_except(defs, sheet, frame, &ids).map_err(said)
    })
}

/// "Remove viewport overrides": drops every VP override (Show and look) of the layers `layers` (JSON array of layer
/// ids; `[]` every layer), and the trip overrides on those layers (with `[]`, the frame's whole trip map), in viewframe
/// `frame` of sheet `sheet` ("here"), or in every viewframe of EVERY stored sheet of the cave when `frame` is empty
/// ("everywhere": Nathan, 2026-12-23; [`sheetset::remove_overrides`]). Older frames' hidden kinds are rewritten as
/// layers first, so an old hide is removed too. One undo step in `scope`, the panel it was chosen in (`layers` from
/// the Layers panel; `sheets`). Returns `ok` or `error: ...` in words.
#[wasm_bindgen]
pub fn sheet_remove_overrides(sheet: &str, frame: &str, layers: &str, scope: &str) -> String {
    in_scope(scope, || remove_overrides(sheet, frame, layers))
}

fn remove_overrides(sheet: &str, frame: &str, layers: &str) -> String {
    change_all_sheets(|defs| {
        let ids = layer_list(layers)?;
        let at = (!frame.is_empty()).then_some((sheet, frame));
        if at.is_some() && !defs.iter().any(|d| d.id == sheet) {
            return Err("no such sheet".into());
        }
        for d in defs.iter_mut() {
            let here = d.id == sheet;
            for f in d
                .frames
                .iter_mut()
                .filter(|f| at.is_none_or(|(_, fr)| here && f.id == fr))
            {
                sheetset::convert_hidden(f, &layers_in(frame_plane(f)));
            }
        }
        sheetset::remove_overrides(defs, at, &ids).map_err(said)
    })
}

/// What a printed sheet leaves out (Plot off), as JSON `{"layers": [layer id, ...], "things": [thing id, ...], "trips":
/// [trip id, ...], "profile_trips": [trip id, ...]}`: every layer with Plot off, every thing whose layer, trip or trip
/// on that layer has Plot off, and the trips whose survey walls in plan (`trips`) or in profile (`profile_trips`) do
/// not plot (they have no id: print builds them again without those trips, through [`sheet_survey_without`]). The sheet preview draws
/// them all; print and PDF leave these out.
#[wasm_bindgen]
pub fn sheet_noplot() -> String {
    let np = DOC.with(|d| {
        d.borrow()
            .as_ref()
            .map(cave_layers::no_plot)
            .unwrap_or_default()
    });
    let ids = |v: Vec<cave_id::Id>| v.into_iter().map(|i| i.to_string()).collect::<Vec<_>>();
    serde_json::json!({
        "layers": ids(np.layers),
        "things": ids(np.things),
        "trips": ids(np.survey_trips),
        "profile_trips": ids(np.profile_trips),
    })
    .to_string()
}

/// The cave's filter with the trips of JSON array `trips` (ids) hidden as well: what a sheet builds the survey's
/// drawings that have no id of their own (survey walls, the passage floor, profile walls) from, for a frame whose trip
/// overrides or a print whose Plot off leave those trips out.
fn filter_without(doc: &Document, trips: &str) -> Result<cave_scene::ViewFilter, String> {
    let ids: Vec<String> = serde_json::from_str(trips).map_err(|e| e.to_string())?;
    let mut f = crate::cave_filter(doc);
    for t in ids {
        let id: cave_id::Id = t.trim().parse().map_err(|_| format!("not a trip: {t}"))?;
        f.hidden_trips.insert(id.to_string());
    }
    Ok(f)
}

/// The survey walls in plan without the trips `trips` (JSON array of trip ids), as JSON `[[[x, y, z], ...], ...]`
/// (the scene's `walls`): what a frame or a print that leaves those trips out draws. `[]` with no cave or bad input.
#[wasm_bindgen]
pub fn sheet_survey_without(adjusted: bool, trips: &str) -> String {
    DOC.with(|d| {
        let walls = d
            .borrow()
            .as_ref()
            .and_then(|doc| filter_without(doc, trips).ok().map(|f| (doc, f)))
            .map(|(doc, f)| cave_scene::build_filtered(doc, adjusted, &f).walls)
            .unwrap_or_default();
        serde_json::to_string(&walls).unwrap_or_else(|_| "[]".into())
    })
}

/// The sheet passage (as `sheet_passage` gives it) without the trips `trips` (JSON array of trip ids). Empty lists
/// with no cave or bad input.
#[wasm_bindgen]
pub fn sheet_passage_without(adjusted: bool, trips: &str) -> String {
    DOC.with(|d| {
        let p = d
            .borrow()
            .as_ref()
            .and_then(|doc| filter_without(doc, trips).ok().map(|f| (doc, f)))
            .map(|(doc, f)| cave_scene::sheet_passage(doc, adjusted, &f))
            .unwrap_or_default();
        serde_json::to_string(&p).unwrap_or_else(|_| "{}".into())
    })
}

/// Run `run`'s profile band (as `profile_band` gives it) without the trips `trips` (JSON array of trip ids), or
/// `null`: a profile frame draws its ceiling and floor from it when its trip overrides or a print leave trips out.
#[wasm_bindgen]
pub fn sheet_band_without(run: &str, adjusted: bool, trips: &str) -> String {
    DOC.with(|d| {
        let band = d.borrow().as_ref().and_then(|doc| {
            let f = filter_without(doc, trips).ok()?;
            cave_scene::profile_scene_filtered(doc, run, adjusted, &f)
        });
        serde_json::to_string(&band).unwrap_or_else(|_| "null".into())
    })
}

/// A viewframe's Shows families as JSON `[{"key", "layers": [layer id, ...]}]` (`walls`, `centreline`, each Draw-tab
/// family, `symbols`, `other`): the default layers each Shows button switches VP Show on
/// ([`cave_layers::frame_families`]), for a frame whose `shows` is `shows` (empty or `inset`: plan layers;
/// `profile:<run>`: profile layers; `section:<station>`: section layers).
#[wasm_bindgen]
pub fn sheet_frame_families(shows: &str) -> String {
    let plane = shows_plane(shows);
    let fams = DOC.with(|d| {
        d.borrow()
            .as_ref()
            .map(|doc| cave_layers::frame_families(doc, plane))
            .unwrap_or_default()
    });
    let out: Vec<serde_json::Value> = fams
        .into_iter()
        .map(|(key, ids)| {
            serde_json::json!({"key": key, "layers": ids.iter().map(|i| i.to_string()).collect::<Vec<_>>()})
        })
        .collect();
    serde_json::Value::Array(out).to_string()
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
        // each line is a layer; all its drawn entries are plan, so they read their short names
        assert_eq!(e["label"], sym.category.as_str());
        assert_eq!(
            e["layer"],
            cave_layers::default_layer_id(&fam).to_string().as_str()
        );
        let walls = whole.iter().find(|e| e["kind"] == "wall").unwrap();
        assert_eq!(walls["label"], "Wall", "one view: the short name");
        let centre = whole.iter().find(|e| e["kind"] == "centerline").unwrap();
        assert_eq!(
            centre["label"], "Survey line",
            "a survey layer has one name"
        );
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

#[cfg(test)]
mod frame_layer_tests {
    use super::*;
    use crate::undo;

    const B: &str = "ANSI B -- 17 x 11";

    fn pitfall() {
        let text = include_str!("../../cave-survey/tests/golden/PitfallCave.json");
        assert!(!crate::open_demo(text).starts_with("error"));
    }

    fn layer(kind: &str) -> String {
        cave_layers::default_layer_id(kind).to_string()
    }

    fn stored_raw(id: &str) -> serde_json::Value {
        DOC.with(|d| {
            let slot = d.borrow();
            let doc = slot.as_ref().unwrap();
            let text = blobs::list(doc, PREFIX)
                .into_iter()
                .find(|(k, _)| k == &format!("{PREFIX}{id}"))
                .unwrap()
                .1;
            serde_json::from_str(&text).unwrap()
        })
    }

    fn rendered(id: &str) -> serde_json::Value {
        serde_json::from_str(&sheet_render(id, -1)).unwrap()
    }

    /// A sheet whose main frame shows the whole cave, with a second plan frame over the same place.
    fn two_frames() -> String {
        let b = DOC.with(|d| {
            cave_scene::build(d.borrow().as_ref().unwrap(), ADJUSTED)
                .bounds
                .unwrap()
        });
        let id = sheet_new(
            "Sheet 1",
            B,
            false,
            (b[0] + b[3]) / 2.0,
            (b[1] + b[4]) / 2.0,
            500.0,
        );
        let mut def: SheetDef =
            serde_json::from_str::<Vec<SheetDef>>(&sheets_list()).unwrap()[0].clone();
        let mut d = def.frames[0].clone();
        d.id = "d".into();
        def.frames.push(d);
        assert_eq!(sheet_put(&serde_json::to_string(&def).unwrap()), "ok");
        id
    }

    fn json(text: &str) -> serde_json::Value {
        serde_json::from_str(text).unwrap_or_else(|_| panic!("not JSON: {text}"))
    }

    /// Walls drawn in the Map, on the first run's Profile band and on a Cross Section: their ids.
    fn wall_in_every_view() -> (String, String, String, String, String) {
        let b = DOC.with(|d| {
            cave_scene::build(d.borrow().as_ref().unwrap(), ADJUSTED)
                .bounds
                .unwrap()
        });
        let (cx, cy) = ((b[0] + b[3]) / 2.0, (b[1] + b[4]) / 2.0);
        let at = format!("[[{cx},{cy}],[{},{cy}],[{},{cy}]]", cx + 1.0, cx + 2.0);
        assert_eq!(
            crate::add_map_line("wall", &at, "", false, ADJUSTED, "", ""),
            "ok"
        );
        let plan = crate::last_added_id();
        let runs = json(&crate::profile_runs(ADJUSTED));
        let run = runs[0]["key"].as_str().unwrap().to_string();
        let band = json(&crate::profile_band(&run, ADJUSTED));
        let st = &band["stations"][0];
        let (s0, z0) = (st["s"].as_f64().unwrap(), st["z"].as_f64().unwrap());
        let pts = format!(
            "[[{s0},{}],[{},{}],[{},{}]]",
            z0 + 1.0,
            s0 + 1.0,
            z0 + 1.2,
            s0 + 2.0,
            z0 + 1.0
        );
        assert_eq!(
            crate::add_profile_sketch(&run, "wall", &pts, "", false, ADJUSTED, "", ""),
            "ok"
        );
        let profile = crate::last_added_id();
        let stations = json(&crate::section_stations(ADJUSTED, true, "{}"));
        let station = stations[0]["id"].as_str().unwrap().to_string();
        let r = crate::add_section_sketch(
            &station,
            "wall",
            "[[-1,0],[0,1],[1,0]]",
            "",
            false,
            ADJUSTED,
            "",
            "",
        );
        assert_eq!(r, "ok");
        let section = crate::last_added_id();
        (plan, profile, section, run, station)
    }

    fn sketch_ids(v: &serde_json::Value) -> Vec<String> {
        v["sketches"]
            .as_array()
            .map(|a| {
                a.iter()
                    .map(|s| s["id"].as_str().unwrap().to_string())
                    .collect()
            })
            .unwrap_or_default()
    }

    #[test]
    fn plan_profile_and_section_walls_are_three_layers_under_three_groups() {
        for (name, text) in [
            (
                "Pitfall Cave",
                include_str!("../../cave-survey/tests/golden/PitfallCave.json"),
            ),
            (
                "Plumbline Pit",
                include_str!("../../cave-survey/tests/golden/PlumblinePit.json"),
            ),
        ] {
            assert!(!crate::open_demo(text).starts_with("error"), "{name}");
            let (plan, profile, section, run, station) = wall_in_every_view();
            let rows = json(&crate::layers::layers_list());
            let groups = json(&crate::layers::layer_groups());
            let group = |id: &str| {
                groups
                    .as_array()
                    .unwrap()
                    .iter()
                    .find(|g| g["id"] == id)
                    .cloned()
                    .unwrap()
            };
            for (kind, full, top, thing) in [
                ("wall", "Plan wall", "Plan", &plan),
                ("profile|wall", "Profile wall", "Profile", &profile),
                ("section|wall", "Section wall", "Sections", &section),
            ] {
                let id = layer(kind);
                let r = rows
                    .as_array()
                    .unwrap()
                    .iter()
                    .find(|r| r["id"] == id.as_str())
                    .unwrap_or_else(|| panic!("{name}: {kind} listed"));
                assert_eq!(r["name"], "Wall", "{name}");
                assert_eq!(r["full"], full, "{name}");
                assert_eq!(r["count"], 1, "{name}: {kind}");
                let g = group(r["groups"][0].as_str().unwrap());
                assert_eq!(g["name"], "Passage", "{name}");
                assert_eq!(group(g["parent"].as_str().unwrap())["name"], top, "{name}");
                let on = json(&crate::layers::layers_of(
                    &serde_json::json!([thing]).to_string(),
                ));
                assert_eq!(on[0], id.as_str(), "{name}: {kind}");
                // Layer of picked offers that view's layers only, with full names
                let targets = json(&crate::layers::layer_move_targets(
                    &serde_json::json!([thing]).to_string(),
                ));
                assert_eq!(targets.as_array().unwrap().len(), 1, "{name}");
                assert_eq!(targets[0]["full"], full, "{name}");
            }
            // hiding Profile › Wall hides only the profile wall, in the Profile panel
            assert_eq!(
                crate::layers::layer_set(&layer("profile|wall"), "show", "0"),
                "ok"
            );
            let band = json(&crate::profile_band(&run, ADJUSTED));
            assert!(
                !sketch_ids(&band).contains(&profile),
                "{name}: the profile wall is hidden"
            );
            let lines = json(&crate::map_lines(ADJUSTED, ""));
            assert!(
                lines
                    .as_array()
                    .unwrap()
                    .iter()
                    .any(|l| l["id"] == plan.as_str()),
                "{name}: the plan wall stays"
            );
            let sec = json(&crate::section_at(ADJUSTED, &station, true, "{}"));
            assert!(
                sketch_ids(&sec).contains(&section),
                "{name}: the section wall stays"
            );
            assert!(undo("layers"));
            let band = json(&crate::profile_band(&run, ADJUSTED));
            assert!(sketch_ids(&band).contains(&profile), "{name}");
            // the band names the profile layer beside its wall, so a sheet finds its look and its overrides
            let sk = band["sketches"]
                .as_array()
                .unwrap()
                .iter()
                .find(|s| s["id"] == profile.as_str())
                .unwrap()
                .clone();
            assert_eq!(sk["layer"], layer("profile|wall").as_str(), "{name}");
            // a sheet's profile frame: VP Show off on Profile wall hides it there only
            let b = DOC.with(|d| {
                cave_scene::build(d.borrow().as_ref().unwrap(), ADJUSTED)
                    .bounds
                    .unwrap()
            });
            let id = sheet_new(
                "Sheet 1",
                B,
                false,
                (b[0] + b[3]) / 2.0,
                (b[1] + b[4]) / 2.0,
                500.0,
            );
            let pf = sheet_add_profile(&id, &run);
            assert!(!pf.starts_with("error"), "{name}: {pf}");
            let pw = layer("profile|wall");
            let e = format!(r#"{{"layers":{{"{pw}":{{"show":false}}}}}}"#);
            assert_eq!(sheet_set_frame(&id, &pf, &e), "ok");
            let r = rendered(&id);
            let frames = r["frames"].as_array().unwrap();
            let def = sheet_of(&id);
            for (f, d) in frames.iter().zip(&def.frames) {
                let hidden = f["layers"][&pw]["show"] == false;
                assert_eq!(
                    hidden,
                    d.id == pf,
                    "{name}: only the profile frame hides Profile wall"
                );
                assert!(
                    f["layers"].get(layer("wall")).is_none(),
                    "{name}: Plan wall is untouched"
                );
            }
            // its Shows buttons switch the profile's layers
            let fams = json(&sheet_frame_families(&format!("profile:{run}")));
            let other = fams
                .as_array()
                .unwrap()
                .iter()
                .find(|f| f["key"] == "other")
                .unwrap();
            let all: Vec<&serde_json::Value> = fams
                .as_array()
                .unwrap()
                .iter()
                .flat_map(|f| f["layers"].as_array().unwrap())
                .collect();
            assert!(
                all.iter().any(|l| *l == pw.as_str()),
                "{name}: Profile wall is a Shows family's"
            );
            assert!(
                !all.iter().any(|l| *l == layer("wall").as_str()),
                "{name}: never Plan wall"
            );
            assert!(!other["layers"].as_array().unwrap().is_empty(), "{name}");
        }
    }

    #[test]
    fn a_legend_reads_short_names_in_one_view_and_full_names_when_views_mix() {
        pitfall();
        wall_in_every_view();
        let entry = |kind: &str, label: &str| LegendEntry {
            kind: kind.split('|').next_back().unwrap().to_string(),
            label: label.to_string(),
            count: 1,
            layer: layer(kind),
            sample: None,
        };
        let shorts: std::collections::BTreeMap<String, String> =
            cave_layers::list(&DOC.with(|d| d.borrow().as_ref().unwrap().clone()))
                .into_iter()
                .map(|r| (r.id.to_string(), r.name))
                .collect();
        let labels = |mut v: Vec<LegendEntry>| {
            DOC.with(|d| name_by_view(d.borrow().as_ref().unwrap(), &mut v, &shorts));
            v.into_iter().map(|e| e.label).collect::<Vec<_>>()
        };
        assert_eq!(
            labels(vec![
                entry("wall", "Plan wall"),
                entry("centerline", "Survey line")
            ]),
            vec!["Wall", "Survey line"],
            "one view: short names"
        );
        assert_eq!(
            labels(vec![
                entry("wall", "Plan wall"),
                entry("profile|wall", "Profile wall"),
                entry("centerline", "Survey line")
            ]),
            vec!["Plan wall", "Profile wall", "Survey line"],
            "views mixed: full names"
        );
    }

    fn sheet_of(id: &str) -> SheetDef {
        DOC.with(|d| one(d.borrow().as_ref().unwrap(), id).unwrap())
    }

    fn legend_kinds(id: &str) -> Vec<String> {
        let v: Vec<serde_json::Value> = serde_json::from_str(&sheet_legend(id)).unwrap();
        v.iter()
            .map(|e| e["kind"].as_str().unwrap().to_string())
            .collect()
    }

    #[test]
    fn vp_show_is_one_undo_step_in_one_frame() {
        pitfall();
        let id = two_frames();
        let pw = layer("passage-wall");
        let e = format!(r#"{{"layers":{{"{pw}":{{"show":false}}}}}}"#);
        assert_eq!(sheet_set_frame(&id, "d", &e), "ok");
        let r = rendered(&id);
        assert_eq!(r["frames"][1]["layers"][&pw]["show"], false);
        assert!(
            r["frames"][0].get("layers").is_none(),
            "the main frame is untouched"
        );
        assert!(undo("sheets"));
        assert!(rendered(&id)["frames"][1].get("layers").is_none());
        assert!(
            sheet_set_frame(
                &id,
                "d",
                &format!(r#"{{"layers":{{"{pw}":{{"color":"red"}}}}}}"#)
            )
            .starts_with("error: not a color")
        );
    }

    #[test]
    fn a_vp_override_made_in_the_layers_panel_undoes_there() {
        pitfall();
        let id = two_frames();
        let pw = layer("passage-wall");
        let e = format!(r#"{{"layers":{{"{pw}":{{"show":false}}}}}}"#);
        assert_eq!(sheet_set_frame_in(&id, "d", &e, "layers"), "ok");
        assert_eq!(rendered(&id)["frames"][1]["layers"][&pw]["show"], false);
        // the cave was just opened, so the Layers history holds only this step
        assert!(undo("layers"), "it is the Layers panel's step");
        assert!(rendered(&id)["frames"][1].get("layers").is_none());
        // Hide in all viewframes except current and Remove viewport overrides, from the Layers panel
        let list = format!(r#"["{pw}"]"#);
        assert_eq!(sheet_hide_except(&id, "main", &list, "layers"), "ok");
        assert_eq!(rendered(&id)["frames"][1]["layers"][&pw]["show"], false);
        assert_eq!(sheet_remove_overrides(&id, "", &list, "layers"), "ok");
        assert!(rendered(&id)["frames"][1].get("layers").is_none());
        assert!(undo("layers"));
        assert_eq!(rendered(&id)["frames"][1]["layers"][&pw]["show"], false);
        // the Sheet panel's own frame edits keep `sheets`; a history no frame edit goes to is refused
        assert_eq!(sheet_set_frame(&id, "d", r#"{"label":"X"}"#), "ok");
        assert!(undo("sheets"));
        assert!(sheet_set_frame_in(&id, "d", &e, "map").starts_with("error"));
    }

    #[test]
    fn an_old_hidden_family_reads_as_vp_show_and_is_rewritten_on_edit() {
        pitfall();
        let id = two_frames();
        let mut def: SheetDef = serde_json::from_str(&stored_raw(&id).to_string()).unwrap();
        def.frames[1].hidden = vec![
            "passage-wall".into(),
            "sym-stalactite".into(),
            "lrud".into(),
        ];
        assert_eq!(sheet_put(&serde_json::to_string(&def).unwrap()), "ok");
        let (pw, fam) = (layer("passage-wall"), layer("symfam-speleothems"));
        let r = rendered(&id);
        let f = &r["frames"][1];
        assert_eq!(f["layers"][&pw]["show"], false, "{f}");
        assert_eq!(f["hidden"], serde_json::json!(["lrud"]));
        // a symbol's old hide stands for its family's layer
        let sym = cave_layers::layers_from_hidden(
            &["sym-stalactite".to_string()],
            cave_layers::Plane::Plan,
        )[0]
        .to_string();
        assert_eq!(f["layers"][&sym]["show"], false);
        let _ = fam;
        // the sheet list reads it the same; the stored sheet changes only on the frame's next edit
        let listed: Vec<SheetDef> = serde_json::from_str(&sheets_list()).unwrap();
        assert_eq!(listed[0].frames[1].layers[&pw].show, Some(false));
        assert_eq!(
            stored_raw(&id)["frames"][1]["hidden"]
                .as_array()
                .unwrap()
                .len(),
            3
        );
        assert_eq!(sheet_set_frame(&id, "d", r#"{"twist":10}"#), "ok");
        let raw = stored_raw(&id);
        assert_eq!(raw["frames"][1]["hidden"], serde_json::json!(["lrud"]));
        assert_eq!(raw["frames"][1]["layers"][&pw]["show"], false);
        // an older caller's hidden kinds are stored as layers too
        assert_eq!(
            sheet_set_frame(&id, "main", r#"{"hidden":["centerline"]}"#),
            "ok"
        );
        let raw = stored_raw(&id);
        assert!(raw["frames"][0]["hidden"].as_array().unwrap().is_empty());
        assert_eq!(
            raw["frames"][0]["layers"][&layer("centerline")]["show"],
            false
        );
    }

    #[test]
    fn hide_except_and_remove_overrides_are_one_step_each() {
        pitfall();
        let id = two_frames();
        let c = layer("centerline");
        let list = format!(r#"["{c}"]"#);
        assert_eq!(sheet_hide_except(&id, "d", &list, "sheets"), "ok");
        let r = rendered(&id);
        assert_eq!(r["frames"][0]["layers"][&c]["show"], false);
        assert!(r["frames"][1].get("layers").is_none());
        assert!(undo("sheets"));
        assert!(rendered(&id)["frames"][0].get("layers").is_none());
        assert_eq!(sheet_hide_except(&id, "d", &list, "sheets"), "ok");
        assert_eq!(
            sheet_hide_except(&id, "nope", &list, "sheets"),
            "error: no such viewframe"
        );
        assert_eq!(
            sheet_hide_except(&id, "d", "[]", "sheets"),
            "error: choose a layer"
        );
        assert!(sheet_hide_except(&id, "d", "junk", "sheets").starts_with("error"));
        // here: the main frame only had one; everywhere: all frames
        let e = format!(r#"{{"layers":{{"{c}":{{"show":false}}}}}}"#);
        assert_eq!(sheet_set_frame(&id, "d", &e), "ok");
        assert_eq!(sheet_remove_overrides(&id, "d", &list, "sheets"), "ok");
        let r = rendered(&id);
        assert!(r["frames"][1].get("layers").is_none());
        assert_eq!(r["frames"][0]["layers"][&c]["show"], false);
        assert_eq!(sheet_remove_overrides(&id, "", &list, "sheets"), "ok");
        assert!(rendered(&id)["frames"][0].get("layers").is_none());
        assert!(undo("sheets"));
        assert_eq!(rendered(&id)["frames"][0]["layers"][&c]["show"], false);
    }

    #[test]
    fn the_legend_follows_the_cave_and_vp_show() {
        pitfall();
        let id = two_frames();
        assert!(legend_kinds(&id).contains(&"centerline".to_string()));
        let c = layer("centerline");
        // hidden in one frame: the other still shows it
        let e = format!(r#"{{"layers":{{"{c}":{{"show":false}}}}}}"#);
        assert_eq!(sheet_set_frame(&id, "d", &e), "ok");
        assert!(legend_kinds(&id).contains(&"centerline".to_string()));
        // hidden in both: gone
        assert_eq!(sheet_set_frame(&id, "main", &e), "ok");
        assert!(!legend_kinds(&id).contains(&"centerline".to_string()));
        assert_eq!(sheet_remove_overrides(&id, "", "[]", "sheets"), "ok");
        assert!(legend_kinds(&id).contains(&"centerline".to_string()));
        // hidden for the whole cave: gone from every frame whatever VP Show says
        assert_eq!(crate::layers::layer_set(&c, "show", "0"), "ok");
        assert!(!legend_kinds(&id).contains(&"centerline".to_string()));
        let on = format!(r#"{{"layers":{{"{c}":{{"show":true}}}}}}"#);
        assert_eq!(sheet_set_frame(&id, "main", &on), "ok");
        assert!(!legend_kinds(&id).contains(&"centerline".to_string()));
    }

    #[test]
    fn trip_overrides_hide_a_trips_things_in_that_frame() {
        pitfall();
        let id = two_frames();
        let trip = DOC.with(|d| d.borrow().as_ref().unwrap().ids_of(cave_doc::Kind::Trip)[0]);
        let e = format!(r#"{{"trips":{{"{trip}":false}}}}"#);
        assert_eq!(sheet_set_frame(&id, "d", &e), "ok");
        let r = rendered(&id);
        let hide = r["frames"][1]["hide"].as_array().unwrap();
        assert!(!hide.is_empty(), "the trip's shots are hidden there");
        assert!(r["frames"][0].get("hide").is_none());
    }

    /// The cave's first trip.
    fn first_trip() -> cave_id::Id {
        DOC.with(|d| d.borrow().as_ref().unwrap().ids_of(cave_doc::Kind::Trip)[0])
    }

    /// How many points the survey walls hold (the full scene, or without `trips`).
    fn wall_points(trips: &[cave_id::Id]) -> usize {
        let t: Vec<String> = trips.iter().map(|t| t.to_string()).collect();
        let w: Vec<Vec<[f64; 3]>> = serde_json::from_str(&sheet_survey_without(
            ADJUSTED,
            &serde_json::to_string(&t).unwrap(),
        ))
        .unwrap();
        w.iter().map(Vec::len).sum()
    }

    #[test]
    fn a_frame_trip_override_drops_that_trips_survey_walls_there() {
        pitfall();
        let id = two_frames();
        let trip = first_trip();
        let e = format!(r#"{{"trips":{{"{trip}":false}}}}"#);
        assert_eq!(sheet_set_frame(&id, "d", &e), "ok");
        let r = rendered(&id);
        assert_eq!(
            r["frames"][1]["drop"],
            serde_json::json!([trip.to_string()])
        );
        assert!(
            r["frames"][0].get("drop").is_none(),
            "the other frame keeps them"
        );
        let all = wall_points(&[]);
        assert!(all > 0);
        assert!(
            wall_points(&[trip]) < all,
            "the walls are built again without the trip"
        );
        let p: serde_json::Value =
            serde_json::from_str(&sheet_passage_without(ADJUSTED, &format!(r#"["{trip}"]"#)))
                .unwrap();
        assert!(p["walls"].is_array());
        // the trip hidden only on another layer keeps its walls; on the walls layer it drops them
        let c = layer("centerline");
        let e = format!(r#"{{"trips":{{"{trip}":null,"{trip}|{c}":false}}}}"#);
        assert_eq!(sheet_set_frame(&id, "d", &e), "ok");
        assert!(rendered(&id)["frames"][1].get("drop").is_none());
        let pw = layer("passage-wall");
        let e = format!(r#"{{"trips":{{"{trip}|{pw}":false}}}}"#);
        assert_eq!(sheet_set_frame(&id, "d", &e), "ok");
        assert_eq!(
            rendered(&id)["frames"][1]["drop"],
            serde_json::json!([trip.to_string()])
        );
        assert_eq!(sheet_survey_without(ADJUSTED, r#"["junk"]"#), "[]");
    }

    #[test]
    fn a_trip_with_plot_off_leaves_out_its_survey_walls_and_profile_legs_in_print() {
        pitfall();
        let trip = first_trip();
        assert_eq!(
            crate::layers::trip_switch(&trip.to_string(), "plot", false),
            "ok"
        );
        let v: serde_json::Value = serde_json::from_str(&sheet_noplot()).unwrap();
        assert_eq!(v["trips"], serde_json::json!([trip.to_string()]));
        assert_eq!(v["profile_trips"], serde_json::json!([trip.to_string()]));
        // print builds the walls without it
        assert!(wall_points(&[trip]) < wall_points(&[]));
        // a profile band's legs carry their shots, so print leaves the trip's out by id
        let things: Vec<String> = v["things"]
            .as_array()
            .unwrap()
            .iter()
            .filter_map(|t| t.as_str().map(str::to_string))
            .collect();
        let runs: Vec<serde_json::Value> =
            serde_json::from_str(&crate::profile_runs(ADJUSTED)).unwrap();
        let (run, band) = runs
            .iter()
            .map(|r| r["key"].as_str().unwrap().to_string())
            .map(|run| {
                let b: serde_json::Value =
                    serde_json::from_str(&crate::profile_band(&run, ADJUSTED)).unwrap();
                (run, b)
            })
            .find(|(_, b)| {
                b["leg_shots"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .any(|s| things.iter().any(|t| t == s.as_str().unwrap()))
            })
            .expect("a run holding some of the trip's legs, which do not plot");
        let shots = band["leg_shots"].as_array().unwrap();
        assert_eq!(shots.len(), band["legs"].as_array().unwrap().len());
        assert_eq!(shots.len(), band["leg_kinds"].as_array().unwrap().len());
        // and the band built without the trip has fewer legs and fewer ceiling and floor points (the profile
        // walls follow the dropped trip too)
        let without: serde_json::Value = serde_json::from_str(&sheet_band_without(
            &run,
            ADJUSTED,
            &format!(r#"["{trip}"]"#),
        ))
        .unwrap();
        // a band of nothing (null) counts as no legs and no walls
        let legs = |b: &serde_json::Value| b["legs"].as_array().map_or(0, Vec::len);
        let wall_pts = |b: &serde_json::Value| -> usize {
            ["ceiling", "floor"]
                .iter()
                .filter_map(|k| b[*k].as_array())
                .flatten()
                .map(|r| r.as_array().map_or(0, Vec::len))
                .sum()
        };
        // with no trip left out it is the ordinary band
        let none: serde_json::Value =
            serde_json::from_str(&sheet_band_without(&run, ADJUSTED, "[]")).unwrap();
        assert_eq!(none, band, "nothing left out: the band as it is");
        assert!(
            wall_pts(&band) > 0,
            "the band has profile walls to begin with"
        );
        assert!(legs(&without) < legs(&band), "the trip's legs go");
        assert!(
            wall_pts(&without) < wall_pts(&band),
            "the trip's profile walls go: {} -> {}",
            wall_pts(&band),
            wall_pts(&without)
        );
    }

    /// A second stored sheet holding a copy of sheet `id`'s frames.
    fn another_sheet(id: &str) -> String {
        let mut def = sheet_def(id);
        let other = sheet_new("Sheet 2", B, false, 0.0, 0.0, 500.0);
        def.id = other.clone();
        def.name = "Sheet 2".into();
        assert_eq!(sheet_put(&serde_json::to_string(&def).unwrap()), "ok");
        other
    }

    fn sheet_def(id: &str) -> SheetDef {
        serde_json::from_str::<Vec<SheetDef>>(&sheets_list())
            .unwrap()
            .into_iter()
            .find(|s| s.id == id)
            .unwrap()
    }

    #[test]
    fn hide_except_leaves_the_current_frame_as_it_is() {
        pitfall();
        let id = two_frames();
        let mut def = sheet_def(&id);
        def.frames[1].hidden = vec!["passage-wall".into()];
        assert_eq!(sheet_put(&serde_json::to_string(&def).unwrap()), "ok");
        let c = layer("centerline");
        assert_eq!(
            sheet_hide_except(&id, "d", &format!(r#"["{c}"]"#), "sheets"),
            "ok"
        );
        let raw = stored_raw(&id);
        assert_eq!(
            raw["frames"][1]["hidden"],
            serde_json::json!(["passage-wall"]),
            "not rewritten"
        );
        assert!(raw["frames"][1].get("layers").is_none());
        assert_eq!(raw["frames"][0]["layers"][&c]["show"], false);
    }

    #[test]
    fn hide_except_and_remove_everywhere_reach_every_sheet_in_one_step() {
        pitfall();
        let a = two_frames();
        let b = another_sheet(&a);
        let c = layer("centerline");
        let list = format!(r#"["{c}"]"#);
        assert_eq!(sheet_hide_except(&a, "d", &list, "sheets"), "ok");
        assert!(
            rendered(&a)["frames"][1].get("layers").is_none(),
            "the current frame"
        );
        assert_eq!(rendered(&a)["frames"][0]["layers"][&c]["show"], false);
        for f in rendered(&b)["frames"].as_array().unwrap() {
            assert_eq!(
                f["layers"][&c]["show"], false,
                "every frame of the other sheet"
            );
        }
        // one undo takes back both sheets
        assert!(undo("sheets"));
        assert!(rendered(&a)["frames"][0].get("layers").is_none());
        assert!(rendered(&b)["frames"][0].get("layers").is_none());
        assert_eq!(sheet_hide_except(&a, "d", &list, "sheets"), "ok");
        // here: only that frame
        assert_eq!(sheet_remove_overrides(&b, "d", &list, "sheets"), "ok");
        assert!(rendered(&b)["frames"][1].get("layers").is_none());
        assert_eq!(rendered(&b)["frames"][0]["layers"][&c]["show"], false);
        assert_eq!(rendered(&a)["frames"][0]["layers"][&c]["show"], false);
        // everywhere: every sheet, one step
        assert_eq!(sheet_remove_overrides(&a, "", &list, "sheets"), "ok");
        assert!(rendered(&a)["frames"][0].get("layers").is_none());
        assert!(rendered(&b)["frames"][0].get("layers").is_none());
        assert!(undo("sheets"));
        assert_eq!(rendered(&a)["frames"][0]["layers"][&c]["show"], false);
        assert_eq!(rendered(&b)["frames"][0]["layers"][&c]["show"], false);
        // bad layer ids are refused in words
        assert!(
            sheet_hide_except(&a, "d", r#"["wall"]"#, "sheets").starts_with("error: not a layer")
        );
        assert!(
            sheet_remove_overrides(&a, "", r#"["wall"]"#, "sheets")
                .starts_with("error: not a layer")
        );
        assert!(
            sheet_set_frame(&a, "d", r#"{"trips":{"nope":false}}"#)
                .starts_with("error: not a layer or trip")
        );
    }

    #[test]
    fn remove_overrides_takes_trip_overrides_on_those_layers() {
        pitfall();
        let id = two_frames();
        let trip = first_trip();
        let pw = layer("passage-wall");
        let e =
            format!(r#"{{"layers":{{"{pw}":{{"show":false}}}},"trips":{{"{trip}|{pw}":false}}}}"#);
        assert_eq!(sheet_set_frame(&id, "d", &e), "ok");
        assert_eq!(
            sheet_remove_overrides(&id, "d", &format!(r#"["{pw}"]"#), "sheets"),
            "ok"
        );
        let raw = stored_raw(&id);
        assert!(raw["frames"][1].get("trips").is_none());
        let e = format!(r#"{{"trips":{{"{trip}":false}}}}"#);
        assert_eq!(sheet_set_frame(&id, "d", &e), "ok");
        assert_eq!(sheet_remove_overrides(&id, "d", "[]", "sheets"), "ok");
        assert!(
            stored_raw(&id)["frames"][1].get("trips").is_none(),
            "all: the trip map too"
        );
    }

    #[test]
    fn an_older_callers_hidden_list_is_the_whole_list() {
        pitfall();
        let id = two_frames();
        // an older sheet: the frame stored kinds, never converted
        let mut def = sheet_def(&id);
        def.frames[1].hidden = vec!["passage-wall".into(), "centerline".into(), "lrud".into()];
        assert_eq!(sheet_put(&serde_json::to_string(&def).unwrap()), "ok");
        let (pw, c) = (layer("passage-wall"), layer("centerline"));
        // the older caller now lists only the walls (and a cell switch)
        assert_eq!(
            sheet_set_frame(&id, "d", r#"{"hidden":["passage-wall","lrud"]}"#),
            "ok"
        );
        let raw = stored_raw(&id);
        assert_eq!(raw["frames"][1]["hidden"], serde_json::json!(["lrud"]));
        assert_eq!(raw["frames"][1]["layers"][&pw]["show"], false);
        assert!(
            raw["frames"][1]["layers"].get(&c).is_none(),
            "the centreline it no longer lists shows"
        );
        // a kind it drops from its list comes back even when the hide was already stored as a layer
        let e = format!(r#"{{"layers":{{"{c}":{{"show":false}}}}}}"#);
        assert_eq!(sheet_set_frame(&id, "d", &e), "ok");
        let mut def = sheet_def(&id);
        def.frames[1].hidden = vec!["centerline".into()];
        assert_eq!(sheet_put(&serde_json::to_string(&def).unwrap()), "ok");
        assert_eq!(sheet_set_frame(&id, "d", r#"{"hidden":[]}"#), "ok");
        let raw = stored_raw(&id);
        assert!(raw["frames"][1]["layers"].get(&c).is_none());
        assert_eq!(
            raw["frames"][1]["layers"][&pw]["show"], false,
            "the walls' override is its own"
        );
    }

    #[test]
    fn noplot_lists_layers_and_things() {
        pitfall();
        let empty: serde_json::Value = serde_json::from_str(&sheet_noplot()).unwrap();
        assert_eq!(
            empty,
            serde_json::json!({"layers": [], "things": [], "trips": [], "profile_trips": []})
        );
        let c = layer("centerline");
        assert_eq!(crate::layers::layer_set(&c, "plot", "0"), "ok");
        let v: serde_json::Value = serde_json::from_str(&sheet_noplot()).unwrap();
        assert_eq!(v["layers"], serde_json::json!([c]));
        assert!(
            !v["things"].as_array().unwrap().is_empty(),
            "the legs on it do not plot"
        );
        assert!(undo("layers"));
        let trip = DOC.with(|d| d.borrow().as_ref().unwrap().ids_of(cave_doc::Kind::Trip)[0]);
        assert_eq!(
            crate::layers::trip_switch(&trip.to_string(), "plot", false),
            "ok"
        );
        let v: serde_json::Value = serde_json::from_str(&sheet_noplot()).unwrap();
        assert_eq!(v["layers"], serde_json::json!([]));
        assert!(
            !v["things"].as_array().unwrap().is_empty(),
            "the trip's shots do not plot"
        );
    }

    #[test]
    fn frame_families_and_symbol_members() {
        pitfall();
        let fams: Vec<serde_json::Value> = serde_json::from_str(&sheet_frame_families("")).unwrap();
        let of = |k: &str| -> Vec<String> {
            fams.iter().find(|f| f["key"] == k).unwrap()["layers"]
                .as_array()
                .unwrap()
                .iter()
                .map(|v| v.as_str().unwrap().to_string())
                .collect()
        };
        assert_eq!(of("walls"), vec![layer("passage-wall")]);
        assert_eq!(of("centreline"), vec![layer("centerline")]);
        assert!(of("Linework").contains(&layer("wall")));
        assert!(of("symbols").iter().all(|l| {
            cave_layers::kinds()
                .iter()
                .any(|k| k.key.starts_with("symfam-") && layer(&k.key) == *l)
        }));
        assert!(!of("symbols").is_empty());
        assert!(of("other").contains(&layer("fill-sand")));
        assert!(!of("other").contains(&layer("wall")));
        // a point symbol's type is listed under its family's layer, so the web finds its frame overrides
        let looks: serde_json::Value = serde_json::from_str(&crate::style::layer_looks()).unwrap();
        let sym = cave_layers::layers_from_hidden(
            &["sym-stalactite".to_string()],
            cave_layers::Plane::Plan,
        )[0]
        .to_string();
        assert!(
            looks[&sym]["members"]
                .as_array()
                .unwrap()
                .iter()
                .any(|m| m == "sym-stalactite"),
            "{}",
            looks[&sym]
        );
    }
}
