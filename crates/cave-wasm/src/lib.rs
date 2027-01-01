//! The browser's door into the Rust engine: thin `wasm-bindgen` wrappers, no logic of their own.
//!
//! Each function here forwards to a core crate. Keep it that way: behaviour belongs in the
//! `cave-*` crates where it is tested natively; this crate only adapts types for JavaScript.

use cave_doc::{ActorId, Document, History};
use cave_log::{BufferLayer, LogBuffer};
use serde::Serialize;
use std::cell::RefCell;
use std::collections::HashMap;
use std::sync::OnceLock;
use tracing_subscriber::layer::SubscriberExt;
use wasm_bindgen::prelude::*;

static CONSOLE: OnceLock<LogBuffer> = OnceLock::new();

mod cloudwalls;
mod depth;
mod filelog;
mod fold;
mod formats;
#[cfg(test)]
mod fuzz_doors;
mod geo;
mod layers;
#[cfg(not(target_arch = "wasm32"))]
pub mod native;
mod photos;
mod profiles;
mod sheet_passage;
mod sheets;
mod snap;
mod style;
mod survey;
mod team;
mod voice;
mod void;
mod x1fw;

thread_local! {
    /// The cave currently open. The browser is single-threaded, so this is the one document.
    pub(crate) static DOC: RefCell<Option<Document>> = const { RefCell::new(None) };
    /// Undo and redo for the person at this browser.
    /// One undo history per panel (`profile`, `section`, `map`), so a panel's Undo and Redo only
    /// touch what was done in that panel.
    static HISTORY: RefCell<HashMap<String, History>> = RefCell::new(HashMap::new());
    /// The line most recently added with `add_map_line`, `add_profile_sketch` or `add_section_sketch`.
    static LAST_ADDED: RefCell<String> = const { RefCell::new(String::new()) };
    /// Counts every time the open cave is replaced (`install` is the only door), so work that began
    /// against one cave can tell it landed in another.
    static DOC_SERIAL: std::cell::Cell<u32> = const { std::cell::Cell::new(0) };
}

/// Changes whenever the open cave is replaced (opening, syncing, starting a new one). Compare two
/// readings to know whether the cave under a long-running job is still the one it began with.
#[wasm_bindgen]
pub fn doc_serial() -> u32 {
    DOC_SERIAL.with(|s| s.get())
}

fn console() -> &'static LogBuffer {
    CONSOLE.get_or_init(|| {
        let buf = LogBuffer::new(10_000);
        let sub = tracing_subscriber::registry().with(BufferLayer::new(buf.clone()));
        // Already set only if a host installed its own subscriber first; the buffer still works.
        let _ = tracing::subscriber::set_global_default(sub);
        buf
    })
}

#[derive(Serialize)]
struct EventJs<'a> {
    seq: u64,
    level: &'a str,
    source: &'a str,
    message: &'a str,
}

/// Version of the engine this page is running, shown in the footer so a stale tab is obvious.
#[wasm_bindgen]
pub fn engine_version() -> String {
    format!("cave-wasm {}", env!("CARGO_PKG_VERSION"))
}

/// What the engine said when it stopped (the first panic's message), or empty while it is running.
static PANIC: std::sync::Mutex<String> = std::sync::Mutex::new(String::new());

/// In the browser a panic ends the call with a trap and leaves the engine unusable (a borrow of the open cave may never be
/// released). The hook keeps what it said, for `engine_panic` and the browser's own console, so the app can tell the
/// person instead of failing silently. Native builds keep the standard hook (test output).
#[cfg(target_arch = "wasm32")]
fn install_panic_hook() {
    static ONCE: std::sync::Once = std::sync::Once::new();
    ONCE.call_once(|| {
        std::panic::set_hook(Box::new(|info| {
            let text = info.to_string();
            let console = js_sys::Reflect::get(&js_sys::global(), &"console".into()).ok();
            if let Some(c) = console
                && let Ok(f) = js_sys::Reflect::get(&c, &"error".into())
                && let Ok(f) = f.dyn_into::<js_sys::Function>()
            {
                let _ = f.call1(&c, &format!("CaveCAD engine stopped: {text}").into());
            }
            if let Ok(mut p) = PANIC.lock()
                && p.is_empty()
            {
                *p = text; // the first one is the cause; later ones are its consequences
            }
        }));
    });
}

#[cfg(not(target_arch = "wasm32"))]
fn install_panic_hook() {}

/// Why the engine stopped (the message of the panic that ended a call), or empty while it is running. Once this is set
/// the open cave can no longer be relied on: the app stops saving it and asks for a reload.
#[wasm_bindgen]
pub fn engine_panic() -> String {
    PANIC.lock().map(|p| p.clone()).unwrap_or_default()
}

/// Starts the console and logs the first line. Safe to call more than once.
#[wasm_bindgen]
pub fn start() {
    install_panic_hook();
    let _ = console();
    tracing::info!(source = "app", "engine ready");
}

/// Writes one line to the console from the UI (`level`: debug, detail, info, warn, error).
#[wasm_bindgen]
pub fn log(level: &str, source: &str, message: &str) {
    let _ = console();
    match level {
        "error" => tracing::error!(source = source, "{message}"),
        "warn" => tracing::warn!(source = source, "{message}"),
        "detail" => tracing::debug!(source = source, "{message}"),
        "debug" => tracing::trace!(source = source, "{message}"),
        _ => tracing::info!(source = source, "{message}"),
    }
}

/// Console events with `seq >= since`, as a JSON array the panel appends to its view.
#[wasm_bindgen]
pub fn console_events(since: u64) -> String {
    let events = console().snapshot(since);
    let rows: Vec<EventJs> = events
        .iter()
        .map(|e| EventJs {
            seq: e.seq,
            level: match e.level {
                cave_log::Level::Debug => "debug",
                cave_log::Level::Detail => "detail",
                cave_log::Level::Info => "info",
                cave_log::Level::Warn => "warn",
                cave_log::Level::Error => "error",
            },
            source: &e.source,
            message: &e.message,
        })
        .collect();
    serde_json::to_string(&rows).unwrap_or_else(|_| "[]".to_string())
}

/// Empties the console.
#[wasm_bindgen]
pub fn console_clear() {
    console().clear();
}

/// Makes `doc` the open cave. This device edits it under its own actor (so edits made on two
/// devices never carry the same stamp), and what loading it did is not sent anywhere.
fn install(doc: Document) {
    install_as(doc, random_actor());
}

/// Opens a cave this device has just made (a new cave, an import) and edits it as `actor`, the actor that stamped its
/// first ops: a session's own random actor, so no two new caves share a stamp (see `filelog::STARTER_ACTOR`).
fn install_as(mut doc: Document, actor: ActorId) {
    doc.set_actor(actor);
    doc.take_outbox();
    filelog::reset(&mut doc);
    DOC.with(|d| *d.borrow_mut() = Some(doc));
    DOC_SERIAL.with(|s| s.set(s.get().wrapping_add(1)));
    HISTORY.with(|h| h.borrow_mut().clear());
}

/// A new editor identity for this device (53 bits, so it survives a trip through JavaScript).
#[cfg(target_arch = "wasm32")]
fn random_actor() -> ActorId {
    let hi = (js_sys::Math::random() * 2_097_152.0) as u64;
    let lo = (js_sys::Math::random() * 4_294_967_296.0) as u64;
    ActorId((hi << 32) | lo | 1)
}

/// Native builds (the tests) have no browser random source and edit alone.
#[cfg(not(target_arch = "wasm32"))]
fn random_actor() -> ActorId {
    ActorId(1)
}

/// Opens a demo cave from shot-list JSON (the synthetic test caves). Returns a one-line summary,
/// or an error message starting with `error:`.
#[wasm_bindgen]
pub fn open_demo(json: &str) -> String {
    let _ = console();
    let actor = random_actor();
    // fresh ids, as an import's: two samples (or a sample and a cave imported from a file) never share one
    match cave_fixture::from_shot_list_with(json, actor, &mut random_ids()) {
        Ok(doc) => {
            let scene = cave_scene::build(&doc, true);
            let summary = format!(
                "{} stations, {} legs, {} loop closures",
                scene.stations.len(),
                scene.legs.len(),
                scene.closures.len()
            );
            tracing::info!(source = "import", "opened demo cave: {summary}");
            install_as(doc, actor);
            let wants_samples = serde_json::from_str::<serde_json::Value>(json)
                .is_ok_and(|v| v["sampleSections"].as_bool() == Some(true));
            if wants_samples {
                DOC.with(|d| {
                    let mut slot = d.borrow_mut();
                    if let Some(doc) = slot.as_mut() {
                        let actions = cave_samples::sample_sections(doc, &mut random_ids(), 1);
                        match doc.edit(actions) {
                            Ok(edit) => record_edit("section", &edit),
                            Err(e) => tracing::warn!(
                                source = "import",
                                "sample sections not added: {e:?}"
                            ),
                        }
                    }
                });
            }
            summary
        }
        Err(e) => {
            tracing::error!(source = "import", "could not open demo cave: {e}");
            format!("error: {e}")
        }
    }
}

#[derive(Serialize)]
struct OpenResult {
    ok: bool,
    /// One line for the status bar, or the reason nothing was opened.
    message: String,
    /// Notes about the file the person should see.
    warnings: Vec<String>,
}

/// Opens a cave from the text of a DXF file saved by CaveCAD. Nothing changes unless it opens
/// completely. Returns JSON `{ok, message, warnings}`.
#[wasm_bindgen]
pub fn open_dxf(text: &str) -> String {
    let _ = console();
    let actor = random_actor();
    let result = match cave_dxf::import(text, actor) {
        Ok(imp) => {
            let warnings: Vec<String> = imp
                .warnings
                .iter()
                .map(|w| match w {
                    cave_dxf::Warning::NoCaveData => "This drawing has no cave inside it (it was made in another program), so nothing was loaded.".to_string(),
                    cave_dxf::Warning::SavedElsewhere => "This file was saved by another program. The cave inside was used; changes made to the drawing itself are not applied.".to_string(),
                })
                .collect();
            match imp.document {
                Some(doc) => {
                    let scene = cave_scene::build(&doc, true);
                    let message = format!(
                        "{} stations, {} legs, {} loop closures",
                        scene.stations.len(),
                        scene.legs.len(),
                        scene.closures.len()
                    );
                    tracing::info!(source = "file", "opened a DXF: {message}");
                    install_as(doc, actor);
                    OpenResult {
                        ok: true,
                        message,
                        warnings,
                    }
                }
                None => OpenResult {
                    ok: false,
                    message: warnings.first().cloned().unwrap_or_default(),
                    warnings,
                },
            }
        }
        Err(e) => {
            let message = match e {
                cave_dxf::ImportError::NotDxf => "This file is not a DXF drawing.".to_string(),
                cave_dxf::ImportError::Binary => {
                    "This is a binary DXF; only the text kind can be opened.".to_string()
                }
                cave_dxf::ImportError::Corrupt(why) => {
                    format!("The cave inside this file is damaged ({why}); nothing was opened.")
                }
                cave_dxf::ImportError::NewerVersion { .. } => {
                    "This file was saved by a newer version of CaveCAD; refresh the page to get it."
                        .to_string()
                }
            };
            OpenResult {
                ok: false,
                message,
                warnings: Vec::new(),
            }
        }
    };
    if !result.ok {
        tracing::warn!(
            source = "file",
            "could not open the DXF: {}",
            result.message
        );
    }
    serde_json::to_string(&result).unwrap_or_else(|_| "{}".to_string())
}

/// The open cave as DXF text (the whole cave is inside), or empty when nothing is open.
#[wasm_bindgen]
pub fn save_dxf(adjusted: bool) -> String {
    DOC.with(|d| match d.borrow().as_ref() {
        Some(doc) => {
            let text = cave_dxf::export(doc, &cave_dxf::ExportOptions { adjusted });
            tracing::info!(source = "file", "saved a DXF ({} KB)", text.len() / 1024);
            text
        }
        None => String::new(),
    })
}

/// The stations a cross section can be cut at (JSON array), in survey order.
#[wasm_bindgen]
pub fn section_stations(adjusted: bool, fill_gaps: bool, filter: &str) -> String {
    DOC.with(|d| {
        let list = match d.borrow().as_ref() {
            Some(doc) => {
                cave_scene::section_stations(doc, adjusted, fill_gaps, &view_filter(doc, filter))
            }
            None => Vec::new(),
        };
        serde_json::to_string(&list).unwrap_or_else(|_| "[]".to_string())
    })
}

/// The cross section at one station (an id as text) with its sketches (JSON), or `null`.
#[wasm_bindgen]
pub fn section_at(adjusted: bool, station: &str, fill_gaps: bool, filter: &str) -> String {
    DOC.with(|d| {
        let section = d.borrow().as_ref().and_then(|doc| {
            cave_scene::section_at(doc, adjusted, station, fill_gaps, &view_filter(doc, filter))
        });
        serde_json::to_string(&section).unwrap_or_else(|_| "null".to_string())
    })
}

/// The cross-section sketches to show on the map, next to their stations (JSON array).
#[wasm_bindgen]
pub fn map_sections(adjusted: bool, filter: &str) -> String {
    DOC.with(|d| {
        let list = match d.borrow().as_ref() {
            Some(doc) => cave_scene::map_sections(doc, adjusted, &view_filter(doc, filter)),
            None => Vec::new(),
        };
        serde_json::to_string(&list).unwrap_or_else(|_| "[]".to_string())
    })
}

/// The profile sketches placed along their runs in 3D, for the map (JSON array).
#[wasm_bindgen]
pub fn map_profile_sketches(adjusted: bool, filter: &str) -> String {
    DOC.with(|d| {
        let list = match d.borrow().as_ref() {
            Some(doc) => {
                cave_scene::profile_sketches_3d_filtered(doc, adjusted, &view_filter(doc, filter))
            }
            None => Vec::new(),
        };
        serde_json::to_string(&list).unwrap_or_else(|_| "[]".to_string())
    })
}

/// Adds a stroke of `kind` drawn in plan on the map. `points` are `[east, north]` metres. It is
/// anchored to the survey's legs, goes through the one edit path and is undoable. Returns `ok` or
/// `error: ...`.
#[wasm_bindgen]
#[allow(clippy::too_many_arguments)]
pub fn add_map_line(
    kind: &str,
    points: &str,
    widths: &str,
    closed: bool,
    adjusted: bool,
    text: &str,
    style: &str,
) -> String {
    let Ok(points) = serde_json::from_str::<Vec<[f64; 2]>>(points) else {
        return "error: unreadable stroke".into();
    };
    let widths: Option<Vec<f64>> = if widths.is_empty() {
        None
    } else {
        serde_json::from_str(widths).ok()
    };
    let result = DOC.with(|d| {
        let mut slot = d.borrow_mut();
        let doc = slot.as_mut().ok_or("no cave is open")?;
        let frames = cave_scene::map_frames(doc, adjusted);
        let (id, actions) =
            cave_draw::map_line(doc, &mut random_ids(), kind, &points, widths, &frames)
                .map_err(|e| format!("{e:?}"))?;
        let actions = cave_draw::with_closed(actions, closed).map_err(|e| format!("{e:?}"))?;
        let actions = cave_draw::with_text(actions, id, text);
        let actions = cave_draw::with_style(actions, id, style).map_err(|e| format!("{e:?}"))?;
        let edit = doc.edit(actions).map_err(|e| format!("{e:?}"))?;
        record_edit("map", &edit);
        LAST_ADDED.with(|l| *l.borrow_mut() = id.to_string());
        Ok::<(), String>(())
    });
    match result {
        Ok(()) => {
            tracing::info!(source = "sketch", "added a {kind} line to the map");
            "ok".into()
        }
        Err(e) => format!("error: {e}"),
    }
}

/// Moves the fit points of a line already drawn (`points` in the space it was drawn in: band
/// metres, plan metres or section metres). Profile and map lines are re-anchored to the survey; `run` is the profile it was
/// moved on (empty: its own survey's), and a line that goes on past that profile is refused, since only a piece of it shows.
/// One undoable edit. Returns `ok` or `error: ...`.
#[wasm_bindgen]
pub fn edit_line(id: &str, points: &str, widths: &str, adjusted: bool, run: &str) -> String {
    edit_line_with(id, points, widths, adjusted, run, None, None)
}

/// Moves a line's points and sets its words as one undoable edit: a symbol whose label is cleared drops its label's note
/// point with it, so the note's grip goes and a label added later starts beside the symbol again. Returns `ok` or `error: ...`.
#[wasm_bindgen]
pub fn edit_line_text(
    id: &str,
    points: &str,
    text: &str,
    adjusted: bool,
    run: &str,
) -> String {
    edit_line_with(id, points, "", adjusted, run, None, Some(text))
}

/// Moves a leader's points and sets its style (where its arrows are fastened) as one undoable edit. Returns `ok` or `error: ...`.
#[wasm_bindgen]
pub fn edit_leader(
    id: &str,
    points: &str,
    style: &str,
    adjusted: bool,
    run: &str,
) -> String {
    edit_line_with(id, points, "", adjusted, run, Some(style), None)
}

/// Why a line that runs on past a profile's end is not reshaped there.
const PAST_THE_END: &str = "This line goes on past the end of this profile.";

#[allow(clippy::too_many_arguments)]
fn edit_line_with(
    id: &str,
    points: &str,
    widths: &str,
    adjusted: bool,
    run: &str,
    style: Option<&str>,
    text: Option<&str>,
) -> String {
    let Ok(points) = serde_json::from_str::<Vec<[f64; 2]>>(points) else {
        return "error: unreadable stroke".into();
    };
    let widths: Option<Vec<f64>> = if widths.is_empty() {
        None
    } else {
        serde_json::from_str(widths).ok()
    };
    let Ok(line) = id.parse::<cave_id::Id>() else {
        return "error: no such line".into();
    };
    let result = DOC.with(|d| {
        let mut slot = d.borrow_mut();
        let doc = slot.as_mut().ok_or("no cave is open")?;
        let e = doc.entity(line).ok_or("no such line")?;
        let scope = e.text(cave_doc::Field::FeatureView);
        let frames = match scope.as_str() {
            "profile" => {
                let home = e.text(cave_doc::Field::FeatureRun);
                let on = if run.is_empty() { &home } else { run };
                let space = cave_scene::profile_space(doc, on, adjusted).ok_or("no such profile")?;
                if let cave_doc::Value::Anchored(Some(a)) = e.get(cave_doc::Field::FeatureAnchored)
                    && space.goes_past(&a, &home)
                {
                    return Err(PAST_THE_END.to_string());
                }
                space.frames
            }
            "map" => cave_scene::map_frames(doc, adjusted),
            _ => Vec::new(),
        };
        let mut actions = cave_draw::edit_stroke(doc, line, &points, widths, &frames)
            .map_err(|e| format!("{e:?}"))?;
        if let Some(style) = style {
            actions.extend(
                cave_draw::set_stroke_style(doc, line, style).map_err(|e| format!("{e:?}"))?,
            );
        }
        if let Some(text) = text {
            actions
                .extend(cave_draw::set_stroke_text(doc, line, text).map_err(|e| format!("{e:?}"))?);
        }
        let edit = doc.edit(actions).map_err(|e| format!("{e:?}"))?;
        record_edit(&scope, &edit);
        Ok::<(), String>(())
    });
    match result {
        Ok(()) => "ok".into(),
        Err(e) => format!("error: {e}"),
    }
}

/// Closes or opens a line already drawn (a closed one loops back to its first point). One
/// undoable edit. Returns `ok` or `error: ...`.
#[wasm_bindgen]
pub fn set_line_closed(id: &str, closed: bool) -> String {
    change_line(id, |doc, line| {
        cave_draw::set_stroke_closed(doc, line, closed)
    })
}

/// Which side of a shaped line its ornament lies on. One undoable edit. Returns `ok` or `error: ...`.
#[wasm_bindgen]
pub fn set_line_flip(id: &str, flip: bool) -> String {
    change_line(id, |doc, line| cave_draw::set_stroke_flip(doc, line, flip))
}

/// Which stretches of a line are straight instead of curved: `flags` is one `0` or `1` per fit point (`1`: the stretch
/// leaving that point is straight), or empty for all curved. One undoable edit. Returns `ok` or `error: ...`.
#[wasm_bindgen]
pub fn set_line_straight(id: &str, flags: &str) -> String {
    change_line(id, |doc, line| {
        cave_draw::set_stroke_straight(doc, line, flags)
    })
}

/// The ornament of a shaped line: `curve` is `[[x, y], ...]` (the smooth curve, in metres), `flip`
/// puts it on the other side, `id` seeds anything random (wall glyphs) and `survey` is the survey's
/// stations in the curve's own coordinates (wall glyphs go on the side away from them). Returns
/// `{spine, lines}` as JSON: whether the curve itself is drawn, and the ornament polylines (none for
/// a type with no shape).
#[wasm_bindgen]
pub fn ornament(
    kind: &str,
    curve: &str,
    closed: bool,
    flip: bool,
    id: &str,
    survey: &str,
) -> String {
    let pts = serde_json::from_str::<Vec<[f64; 2]>>(curve).unwrap_or_default();
    let survey = serde_json::from_str::<Vec<[f64; 2]>>(survey).unwrap_or_default();
    let spine = cave_shape::shape(kind).is_none_or(|s| !s.hide_spine);
    let dress = cave_shape::Dress {
        flip,
        seed: cave_fill::seed_of(id),
        survey: &survey,
    };
    let lines = cave_shape::ornament(kind, &pts, closed, dress);
    serde_json::json!({"spine": spine, "lines": lines}).to_string()
}

/// The drawing of a leader: a note of `chars` characters at (`at_x`, `at_y`) with an arrow to each of `tips` (`[[x, y], ...]`).
/// `shape` is `elbow`, `straight` or `curved`; `height` is the text height in the same units as the points (0 for a third of
/// the way to the first tip). Returns `{height, side, note, branches, heads}` as JSON.
#[wasm_bindgen]
pub fn callout(tips: &str, at_x: f64, at_y: f64, chars: usize, shape: &str, height: f64) -> String {
    let tips = serde_json::from_str::<Vec<[f64; 2]>>(tips).unwrap_or_default();
    let l = cave_shape::callout::layout_many(
        &tips,
        [at_x, at_y],
        chars,
        shape == "curved",
        (height > 0.0).then_some(height),
        shape == "straight",
    );
    serde_json::to_string(&l).unwrap_or_default()
}

/// The papers and plot scales a sheet offers: `{papers:[{name,w,h}], scales:[{label,feet_per_inch,metric}]}`
/// as JSON (inches, feet per inch).
#[wasm_bindgen]
pub fn sheet_options() -> String {
    serde_json::json!({"papers": cave_sheet::papers(), "scales": cave_sheet::scales()}).to_string()
}

/// A sheet laid out for a cave `width` x `height` metres: `paper` is an index into the papers,
/// `turned` 0 landscape / 1 portrait / 2 whichever fits, `feet_per_inch` 0 for the most detailed scale
/// that fits. `lines` is a JSON array of title block lines; `key` adds the passage fill's key; `legend` is the
/// legend's entry count (0: no legend; see `sheet_legend("")`). The furniture is drawn in the open cave's page look
/// (`page_look`). Returns `{w, h, map, feet_per_inch, shapes, turned, fits}` as JSON (inches from the paper's lower
/// left corner).
#[wasm_bindgen]
#[allow(clippy::too_many_arguments)]
pub fn sheet_plan(
    width: f64,
    height: f64,
    paper: usize,
    turned: u8,
    feet_per_inch: f64,
    name: &str,
    lines: &str,
    title: bool,
    bar: bool,
    north: bool,
    key: bool,
    legend: u8,
) -> String {
    let papers = cave_sheet::papers();
    let Some(paper) = papers.get(paper).or(papers.first()) else {
        return String::new();
    };
    let lines = serde_json::from_str::<Vec<String>>(lines).unwrap_or_default();
    let words = cave_sheet::Title {
        name,
        lines: &lines,
    };
    let wants = cave_sheet::Wants {
        title,
        bar,
        north,
        key,
        legend: legend > 0,
        legend_entries: legend,
    };
    let (w_ft, h_ft) = (width * cave_sheet::FT_PER_M, height * cave_sheet::FT_PER_M);
    let (mut is_turned, mut fits) = (turned == 1, true);
    let mut scale = feet_per_inch;
    if feet_per_inch <= 0.0 || turned == 2 {
        let land = cave_sheet::fit(w_ft, h_ft, paper, 0.0, Some(false));
        let port = cave_sheet::fit(w_ft, h_ft, paper, 0.0, Some(true));
        let best = if turned == 0 || (turned == 2 && !land.fits && !port.fits) {
            land.clone()
        } else if turned == 1 {
            port.clone()
        } else if land.fits && (!port.fits || land.scale <= port.scale) {
            land.clone()
        } else {
            port.clone()
        };
        if turned == 2 {
            is_turned = best.turned;
        }
        if feet_per_inch <= 0.0 {
            scale = best.scale;
            fits = best.fits;
        }
    }
    let page = cave_style::resolve_page_look(&style::overrides());
    let sheet = cave_sheet::layout_styled(paper, is_turned, scale, wants, &words, &page);
    let mut v = serde_json::to_value(&sheet).unwrap_or_default();
    v["turned"] = is_turned.into();
    v["fits"] = fits.into();
    v.to_string()
}

/// Ids of the shaped lines whose ornament is flipped to the left of travel (JSON array).
#[wasm_bindgen]
pub fn flipped_lines() -> String {
    DOC.with(|d| {
        let ids: Vec<String> = d
            .borrow()
            .as_ref()
            .map(|doc| {
                doc.ids_of(cave_doc::Kind::Feature)
                    .into_iter()
                    .filter(|id| {
                        doc.entity(*id)
                            .is_some_and(|e| e.flag(cave_doc::Field::FeatureFlip))
                    })
                    .map(|id| id.to_string())
                    .collect()
            })
            .unwrap_or_default();
        serde_json::to_string(&ids).unwrap_or_else(|_| "[]".into())
    })
}

/// Which passage a map line hangs on (legs to glow) and the other level it could be on, as JSON
/// (`{"legs": [[[e,n,u],[e,n,u]], ...], "other": ["a","b"] | null}`), or `null`.
#[wasm_bindgen]
pub fn map_line_level(id: &str, adjusted: bool) -> String {
    let Ok(line) = id.parse::<cave_id::Id>() else {
        return "null".into();
    };
    DOC.with(|d| {
        d.borrow()
            .as_ref()
            .and_then(|doc| cave_scene::line_level(doc, line, adjusted))
            .and_then(|l| serde_json::to_string(&l).ok())
            .unwrap_or_else(|| "null".into())
    })
}

/// Moves a map line onto another level: re-anchors it where it is drawn now, its first point on
/// the leg between stations `a` and `b`. One undoable edit. Returns `ok` or `error: ...`.
#[wasm_bindgen]
pub fn reanchor_line(id: &str, a: &str, b: &str, adjusted: bool) -> String {
    let (Ok(a), Ok(b)) = (a.parse::<cave_id::Id>(), b.parse::<cave_id::Id>()) else {
        return "error: no such leg".into();
    };
    change_line(id, |doc, line| {
        let frames = cave_scene::map_frames(doc, adjusted);
        let pin = cave_doc::frame_index(&frames, (a, b)).ok_or(cave_draw::DrawError::NoStations)?;
        let (pts, widths) =
            cave_scene::placed_line(doc, line, adjusted).ok_or(cave_draw::DrawError::NoStations)?;
        cave_draw::reanchor_stroke(doc, line, &pts, widths, &frames, pin)
    })
}

/// Map lines that hop between passages on different levels (JSON array of ids).
#[wasm_bindgen]
pub fn hopped_lines(adjusted: bool) -> String {
    DOC.with(|d| {
        let ids: Vec<String> = d
            .borrow()
            .as_ref()
            .map(|doc| cave_scene::hopped_lines(doc, adjusted))
            .unwrap_or_default()
            .into_iter()
            .map(|id| id.to_string())
            .collect();
        serde_json::to_string(&ids).unwrap_or_else(|_| "[]".into())
    })
}

/// Drawings nothing can show because a station they hang on is gone (JSON array of ids).
#[wasm_bindgen]
pub fn hidden_drawings(adjusted: bool) -> String {
    DOC.with(|d| {
        let ids: Vec<String> = d
            .borrow()
            .as_ref()
            .map(|doc| cave_scene::hidden_drawings(doc, adjusted))
            .unwrap_or_default()
            .into_iter()
            .map(|id| id.to_string())
            .collect();
        serde_json::to_string(&ids).unwrap_or_else(|_| "[]".into())
    })
}

/// Deletes the drawings that are hidden because their stations are gone: one undoable edit per view
/// they were drawn in, kept in that view's history. Returns `ok <how many>` or `error: ...`.
#[wasm_bindgen]
pub fn delete_hidden_drawings(adjusted: bool) -> String {
    let result = DOC.with(|d| {
        let mut slot = d.borrow_mut();
        let doc = slot.as_mut().ok_or("no cave is open")?;
        let mut by_view: std::collections::BTreeMap<String, Vec<cave_doc::Action>> =
            Default::default();
        let mut n = 0;
        for line in cave_scene::hidden_drawings(doc, adjusted) {
            let view = doc
                .entity(line)
                .map(|e| e.text(cave_doc::Field::FeatureView))
                .unwrap_or_default();
            let actions = cave_draw::remove_stroke(doc, line).map_err(|e| format!("{e:?}"))?;
            by_view.entry(view).or_default().extend(actions);
            n += 1;
        }
        for (view, actions) in by_view {
            let edit = doc.edit(actions).map_err(|e| format!("{e:?}"))?;
            record_edit(&view, &edit);
        }
        Ok::<usize, String>(n)
    });
    match result {
        Ok(n) => format!("ok {n}"),
        Err(e) => format!("error: {e}"),
    }
}

/// The edit that re-attaches one map line to the level its first point is on (where it was drawn now), or
/// `None` when it has no anchoring or its first leg is gone.
fn reattach_actions(
    doc: &Document,
    line: cave_id::Id,
    frames: &[cave_doc::Frame],
    adjusted: bool,
) -> Option<Result<Vec<cave_doc::Action>, cave_draw::DrawError>> {
    let (pts, widths) = cave_scene::placed_line(doc, line, adjusted)?;
    let Some(cave_doc::Value::Anchored(Some(path))) = doc
        .entity(line)
        .map(|e| e.get(cave_doc::Field::FeatureAnchored))
    else {
        return None;
    };
    let first = path.frames[path.points.first()?.frame as usize];
    let pin = cave_doc::frame_index(frames, first)?;
    Some(cave_draw::reanchor_stroke(
        doc, line, &pts, widths, frames, pin,
    ))
}

/// Re-attaches one map line to the passage it starts on (a line that hops onto another level part way along
/// comes back to the level of its first point). One undoable edit in its view. Returns `ok` or `error: ...`.
#[wasm_bindgen]
pub fn reattach_line(id: &str, adjusted: bool) -> String {
    change_line(id, |doc, line| {
        let frames = cave_scene::map_frames(doc, adjusted);
        reattach_actions(doc, line, &frames, adjusted)
            .unwrap_or(Err(cave_draw::DrawError::NoStations))
    })
}

/// Re-attaches every map line that hops levels to the level its first point is on. One
/// undoable edit. Returns `ok <how many>` or `error: ...`.
#[wasm_bindgen]
pub fn fix_hopped_lines(adjusted: bool) -> String {
    let result = DOC.with(|d| {
        let mut slot = d.borrow_mut();
        let doc = slot.as_mut().ok_or("no cave is open")?;
        let frames = cave_scene::map_frames(doc, adjusted);
        let mut actions = Vec::new();
        let mut fixed = 0;
        for line in cave_scene::hopped_lines(doc, adjusted) {
            let Some(made) = reattach_actions(doc, line, &frames, adjusted) else {
                continue;
            };
            actions.extend(made.map_err(|e| format!("{e:?}"))?);
            fixed += 1;
        }
        if actions.is_empty() {
            return Ok(0);
        }
        let edit = doc.edit(actions).map_err(|e| format!("{e:?}"))?;
        record_edit("map", &edit);
        Ok::<usize, String>(fixed)
    });
    match result {
        Ok(n) => format!("ok {n}"),
        Err(e) => format!("error: {e}"),
    }
}

/// Changes the words of a line already drawn (a symbol's label, or a text stroke's text). One
/// undoable edit. Returns `ok` or `error: ...`.
#[wasm_bindgen]
pub fn set_line_text(id: &str, text: &str) -> String {
    change_line(id, |doc, line| cave_draw::set_stroke_text(doc, line, text))
}

/// Sets the caver's note on a drawn line or area (empty clears it). One undoable edit. Returns `ok` or `error: ...`.
#[wasm_bindgen]
pub fn set_line_note(id: &str, text: &str) -> String {
    change_line(id, |doc, line| cave_draw::set_stroke_note(doc, line, text))
}

/// The drawing's scale, the N of 1:N.
#[wasm_bindgen]
pub fn drawing_scale() -> f64 {
    DOC.with(|d| {
        d.borrow()
            .as_ref()
            .map_or(cave_draw::DEFAULT_SCALE, cave_draw::drawing_scale)
    })
}

/// Sets the drawing's scale to 1:`n`. One undoable edit in the settings history. Returns `ok` or `error: ...`.
#[wasm_bindgen]
pub fn set_drawing_scale(n: f64) -> String {
    let result = DOC.with(|d| {
        let mut slot = d.borrow_mut();
        let doc = slot.as_mut().ok_or("no cave is open")?;
        let actions = cave_draw::set_drawing_scale(doc, n).map_err(|e| format!("{e:?}"))?;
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

/// The rock halo as JSON `{show, reach, fade}` (reach in metres); the defaults when the cave has none.
#[wasm_bindgen]
pub fn halo() -> String {
    let h = DOC.with(|d| {
        d.borrow()
            .as_ref()
            .map_or(cave_draw::HALO_DEFAULT, cave_draw::halo)
    });
    serde_json::json!({"show": h.show, "reach": h.reach, "fade": h.fade}).to_string()
}

/// Sets one of the halo's settings (`show`: 0 or 1; `reach`: metres; `fade`: 0 to 1). One undoable edit in the
/// settings history. Returns `ok` or `error: ...`.
#[wasm_bindgen]
pub fn set_halo(field: &str, value: f64) -> String {
    let result = DOC.with(|d| {
        let mut slot = d.borrow_mut();
        let doc = slot.as_mut().ok_or("no cave is open")?;
        let actions = match field {
            "show" => cave_draw::set_halo_show(doc, value != 0.0),
            "reach" => cave_draw::set_halo_reach(doc, value),
            "fade" => cave_draw::set_halo_fade(doc, value),
            _ => return Err(format!("no halo setting called {field}")),
        }
        .map_err(|e| format!("{e:?}"))?;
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

/// Copies a device's own halo (`{show, reach, fade}`) into a cave that has none (spec 2026-12-14-sheets-frames-registry
/// decision 26): all three in one edit, journalled and synced like any change but put on no undo history, so a
/// person's first Undo never takes back what they did not do. Nothing when the cave already has a halo.
#[wasm_bindgen]
pub fn halo_adopt(json: &str) -> String {
    #[derive(serde::Deserialize)]
    struct Given {
        show: bool,
        reach: f64,
        fade: f64,
    }
    let result = DOC.with(|d| {
        let mut slot = d.borrow_mut();
        let doc = slot.as_mut().ok_or("no cave is open")?;
        let g: Given = serde_json::from_str(json).map_err(|e| e.to_string())?;
        if cave_draw::halo_is_set(doc) {
            return Ok(());
        }
        let mut actions = cave_draw::set_halo_show(doc, g.show).map_err(|e| format!("{e:?}"))?;
        actions.extend(cave_draw::set_halo_reach(doc, g.reach).map_err(|e| format!("{e:?}"))?);
        actions.extend(cave_draw::set_halo_fade(doc, g.fade).map_err(|e| format!("{e:?}"))?);
        let edit = doc.edit(actions).map_err(|e| format!("{e:?}"))?;
        filelog::record_unhistoried("settings", &edit); // journalled, on no history
        Ok::<(), String>(())
    });
    match result {
        Ok(()) => "ok".into(),
        Err(e) => format!("error: {e}"),
    }
}

/// The open cave's room id on the CaveCAD server, or "" when it has none.
#[wasm_bindgen]
pub fn room_id() -> String {
    DOC.with(|d| {
        d.borrow()
            .as_ref()
            .map(cave_draw::room_id)
            .unwrap_or_default()
    })
}

/// Sets the open cave's room id. One edit in the settings history. Returns `ok` or `error: ...`.
#[wasm_bindgen]
pub fn set_room_id(id: &str) -> String {
    let result = DOC.with(|d| {
        let mut slot = d.borrow_mut();
        let doc = slot.as_mut().ok_or("no cave is open")?;
        let actions = cave_draw::set_room_id(doc, id).map_err(|e| format!("{e:?}"))?;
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

/// Sets how one line is drawn, apart from its type's look: `linetype;scale;density` (`dashed;1.50;1.00`; empty for the
/// type's own). One undoable edit. Returns `ok` or `error: ...`.
#[wasm_bindgen]
pub fn set_line_style(id: &str, style: &str) -> String {
    change_line(id, |doc, line| {
        cave_draw::set_stroke_style(doc, line, style)
    })
}

/// Changes what a line already drawn is (`wall`, `ledge`, ...). One undoable edit. Returns `ok`
/// or `error: ...`.
#[wasm_bindgen]
pub fn set_line_kind(id: &str, kind: &str) -> String {
    change_line(id, |doc, line| cave_draw::set_stroke_kind(doc, line, kind))
}

/// Applies `make` to a drawn line as one edit on the history of the view it was drawn in.
pub(crate) fn change_line(
    id: &str,
    make: impl FnOnce(&Document, cave_id::Id) -> Result<Vec<cave_doc::Action>, cave_draw::DrawError>,
) -> String {
    let Ok(line) = id.parse::<cave_id::Id>() else {
        return "error: no such line".into();
    };
    let result = DOC.with(|d| {
        let mut slot = d.borrow_mut();
        let doc = slot.as_mut().ok_or("no cave is open")?;
        let scope = doc
            .entity(line)
            .map(|e| e.text(cave_doc::Field::FeatureView))
            .unwrap_or_default();
        let actions = make(doc, line).map_err(|e| format!("{e:?}"))?;
        if actions.is_empty() {
            return Ok::<(), String>(());
        }
        let edit = doc.edit(actions).map_err(|e| format!("{e:?}"))?;
        record_edit(&scope, &edit);
        Ok::<(), String>(())
    });
    match result {
        Ok(()) => "ok".into(),
        Err(e) => format!("error: {e}"),
    }
}

/// What a drawn line is: JSON `{"kind","view","closed","flip","text","note","style","look","straight","trip","points",
/// "layer"}` (`trip` the `FeatureTrip` id or empty, `points` how many fit points it has, `layer` the id of the layer it
/// is on: a layer of your own or its kind's default layer), or `null` when `id` is not a drawn line.
#[wasm_bindgen]
pub fn line_info(id: &str) -> String {
    let Ok(line) = id.parse::<cave_id::Id>() else {
        return "null".into();
    };
    DOC.with(|d| {
        let slot = d.borrow();
        let info = slot.as_ref().and_then(|doc| {
            let e = doc.entity(line).filter(|e| e.kind() == cave_doc::Kind::Feature)?;
            let view = e.text(cave_doc::Field::FeatureView);
            if !["profile", "section", "map"].contains(&view.as_str()) {
                return None;
            }
            let (closed, points) = match (
                e.get(cave_doc::Field::FeaturePath),
                e.get(cave_doc::Field::FeatureAnchored),
            ) {
                (
                    cave_doc::Value::Path(Some(cave_geom::Path::Spline { closed, points, .. })),
                    _,
                ) => (closed, points.len()),
                (cave_doc::Value::Path(Some(cave_geom::Path::Polyline { vertices, .. })), _) => {
                    (false, vertices.len())
                }
                (_, cave_doc::Value::Anchored(Some(a))) => (a.closed, a.points.len()),
                _ => (false, 0),
            };
            let trip = e
                .reference(cave_doc::Field::FeatureTrip)
                .map(|t| t.to_string())
                .unwrap_or_default();
            Some(serde_json::json!({"kind": e.text(cave_doc::Field::FeatureType), "view": view, "closed": closed, "flip": e.flag(cave_doc::Field::FeatureFlip), "text": e.text(cave_doc::Field::FeatureText), "note": e.text(cave_doc::Field::FeatureNote), "style": e.text(cave_doc::Field::FeatureStyle), "look": cave_draw::item_look_text(e), "straight": e.text(cave_doc::Field::FeatureStraight), "trip": trip, "points": points, "layer": cave_layers::effective_layer(doc, line).map(|l| l.to_string()).unwrap_or_default()}))
        });
        info.map_or_else(|| "null".to_string(), |v| v.to_string())
    })
}

/// Deletes a line drawn in a view. One undoable edit. Returns `ok` or `error: ...`.
#[wasm_bindgen]
pub fn delete_line(id: &str) -> String {
    let Ok(line) = id.parse::<cave_id::Id>() else {
        return "error: no such line".into();
    };
    let result = DOC.with(|d| {
        let mut slot = d.borrow_mut();
        let doc = slot.as_mut().ok_or("no cave is open")?;
        let scope = doc
            .entity(line)
            .map(|e| e.text(cave_doc::Field::FeatureView))
            .unwrap_or_default();
        let actions = cave_draw::remove_stroke(doc, line).map_err(|e| format!("{e:?}"))?;
        let edit = doc.edit(actions).map_err(|e| format!("{e:?}"))?;
        record_edit(&scope, &edit);
        Ok::<(), String>(())
    });
    match result {
        Ok(()) => "ok".into(),
        Err(e) => format!("error: {e}"),
    }
}

/// The linework drawn in plan on the map, lifted to the passage's elevation (JSON array).
#[wasm_bindgen]
pub fn map_lines(adjusted: bool, filter: &str) -> String {
    DOC.with(|d| {
        let list = match d.borrow().as_ref() {
            Some(doc) => {
                cave_scene::map_lines_3d_filtered(doc, adjusted, &view_filter(doc, filter))
            }
            None => Vec::new(),
        };
        serde_json::to_string(&list).unwrap_or_else(|_| "[]".to_string())
    })
}

/// The station table (JSON array of rows): one per station, with what kind of place it is, its
/// notes, elevation (never a position) and the team's mark. `keyword` is the word a note must contain
/// to be a lead (empty: "lead").
#[wasm_bindgen]
pub fn station_rows(adjusted: bool, keyword: &str) -> String {
    DOC.with(|d| {
        let rows = d
            .borrow()
            .as_ref()
            .map(|doc| cave_scene::station_rows(doc, adjusted, keyword))
            .unwrap_or_default();
        serde_json::to_string(&rows).unwrap_or_else(|_| "[]".into())
    })
}

/// Puts the team's mark on a station: its status, the team's note and who has it (one undoable edit
/// in the Stations panel's own history). Returns `ok` or `error: ...`.
#[wasm_bindgen]
pub fn set_station_mark(id: &str, status: &str, team: &str, who: &str) -> String {
    let Ok(station) = id.parse::<cave_id::Id>() else {
        return "error: no such station".into();
    };
    let result = DOC.with(|d| {
        let mut slot = d.borrow_mut();
        let doc = slot.as_mut().ok_or("no cave is open")?;
        let actions = cave_draw::set_station_mark(doc, station, status, team, who)
            .map_err(|e| format!("{e:?}"))?;
        if actions.is_empty() {
            return Ok::<(), String>(());
        }
        let edit = doc.edit(actions).map_err(|e| format!("{e:?}"))?;
        record_edit("stations", &edit);
        Ok(())
    });
    match result {
        Ok(()) => "ok".into(),
        Err(e) => format!("error: {e}"),
    }
}

/// Everything the station tab shows about one station (an id as text), as JSON, or `null`.
#[wasm_bindgen]
pub fn station_detail(id: &str, adjusted: bool) -> String {
    let Ok(station) = id.parse::<cave_id::Id>() else {
        return "null".into();
    };
    DOC.with(|d| {
        let detail = d
            .borrow()
            .as_ref()
            .and_then(|doc| cave_scene::station_detail(doc, adjusted, station));
        serde_json::to_string(&detail).unwrap_or_else(|_| "null".into())
    })
}

/// An error already in plain words: `scoped_edit` shows an error with `{:?}`, which would quote a `String`.
struct Said(String);

impl std::fmt::Debug for Said {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

/// Runs an edit as one undoable edit in the history of `scope`: `build` makes the actions.
fn scoped_edit<E: std::fmt::Debug>(
    scope: &str,
    build: impl FnOnce(&cave_doc::Document) -> Result<Vec<cave_doc::Action>, E>,
) -> String {
    let result = DOC.with(|d| {
        let mut slot = d.borrow_mut();
        let doc = slot.as_mut().ok_or("no cave is open")?;
        let actions = build(doc).map_err(|e| format!("{e:?}"))?;
        if actions.is_empty() {
            return Ok::<(), String>(());
        }
        let edit = doc.edit(actions).map_err(|e| format!("{e:?}"))?;
        record_edit(scope, &edit);
        Ok(())
    });
    match result {
        Ok(()) => "ok".into(),
        Err(e) => format!("error: {e}"),
    }
}

/// Runs a station edit as one undoable edit in the Stations scope: `build` makes the actions.
fn station_edit(
    build: impl FnOnce(&cave_doc::Document) -> Result<Vec<cave_doc::Action>, cave_draw::DrawError>,
) -> String {
    scoped_edit("stations", build)
}

/// Everything the shot tab shows about one shot (an id as text), as JSON, or `null`.
#[wasm_bindgen]
pub fn shot_detail(id: &str) -> String {
    let Ok(shot) = id.parse::<cave_id::Id>() else {
        return "null".into();
    };
    DOC.with(|d| {
        let detail = d
            .borrow()
            .as_ref()
            .and_then(|doc| cave_scene::shot_detail(doc, shot));
        serde_json::to_string(&detail).unwrap_or_else(|_| "null".into())
    })
}

/// Everything the shot tab shows about several shots (`ids`: a JSON array of ids as text), as a JSON array in the same
/// order (`null` for one that is not a shot). Sweeps are gathered once for the lot (`cave_scene::shot_details`).
#[wasm_bindgen]
pub fn shot_details(ids: &str) -> String {
    let ids: Vec<String> = serde_json::from_str(ids).unwrap_or_default();
    let parsed: Vec<Option<cave_id::Id>> = ids.iter().map(|s| s.parse().ok()).collect();
    let shots: Vec<cave_id::Id> = parsed.iter().flatten().copied().collect();
    DOC.with(|d| {
        let doc = d.borrow();
        let mut found = match doc.as_ref() {
            Some(doc) => cave_scene::shot_details(doc, &shots).into_iter(),
            None => vec![None; shots.len()].into_iter(),
        };
        let out: Vec<Option<cave_scene::ShotDetail>> = parsed
            .iter()
            .map(|p| p.and_then(|_| found.next().flatten()))
            .collect();
        serde_json::to_string(&out).unwrap_or_else(|_| "[]".into())
    })
}

/// Changes what is measured on a shot. `edit` is JSON `{distance, azimuth, inclination, back_azimuth,
/// back_inclination, exclude_from_plot, exclude_from_all, no_adjust, exclude_from_length?, azimuth_omitted?}` (metres,
/// degrees, null for not measured; a switch left out stays as it is). Writes only what changed, as one undoable edit in
/// `stations`. No bearing recorded on a shot it would place due north is refused in words.
#[wasm_bindgen]
pub fn set_shot(id: &str, edit: &str) -> String {
    #[derive(serde::Deserialize)]
    struct E {
        distance: Option<f64>,
        azimuth: Option<f64>,
        inclination: Option<f64>,
        back_azimuth: Option<f64>,
        back_inclination: Option<f64>,
        #[serde(default)]
        exclude_from_plot: bool,
        #[serde(default)]
        exclude_from_all: bool,
        #[serde(default)]
        no_adjust: bool,
        #[serde(default)]
        exclude_from_length: Option<bool>,
        #[serde(default)]
        azimuth_omitted: Option<bool>,
    }
    let (Ok(shot), Ok(e)) = (id.parse::<cave_id::Id>(), serde_json::from_str::<E>(edit)) else {
        return "error: bad shot or values".into();
    };
    let edit = cave_draw::ShotEdit {
        distance: e.distance,
        azimuth: e.azimuth,
        inclination: e.inclination,
        back_azimuth: e.back_azimuth,
        back_inclination: e.back_inclination,
        exclude_from_plot: e.exclude_from_plot,
        exclude_from_all: e.exclude_from_all,
        no_adjust: e.no_adjust,
        exclude_from_length: e.exclude_from_length,
        azimuth_omitted: e.azimuth_omitted,
    };
    scoped_edit("stations", |doc| {
        cave_draw::set_shot(doc, shot, edit).map_err(|e| {
            Said(match e {
                cave_draw::DrawError::NoBearing => "this shot has no bearing and is not a pitch: with No bearing recorded it would be drawn due north".into(),
                e => format!("{e:?}"),
            })
        })
    })
}

/// Sets a station's passage dimensions (metres; a negative or missing number is not measured unless
/// the open flag is set). `walls` is JSON `{left, right, up, down, left_open, right_open, up_open,
/// down_open, left_near, right_near, up_near, down_near}` (near: the ledge of a `2.5/10` reading, whose side holds the
/// 10). Writes only what changed.
#[wasm_bindgen]
pub fn set_station_walls(id: &str, walls: &str) -> String {
    #[derive(serde::Deserialize)]
    struct W {
        left: Option<f64>,
        right: Option<f64>,
        up: Option<f64>,
        down: Option<f64>,
        #[serde(default)]
        left_open: bool,
        #[serde(default)]
        right_open: bool,
        #[serde(default)]
        up_open: bool,
        #[serde(default)]
        down_open: bool,
        #[serde(default)]
        left_near: Option<f64>,
        #[serde(default)]
        right_near: Option<f64>,
        #[serde(default)]
        up_near: Option<f64>,
        #[serde(default)]
        down_near: Option<f64>,
    }
    let (Ok(station), Ok(w)) = (id.parse::<cave_id::Id>(), serde_json::from_str::<W>(walls)) else {
        return "error: bad station or walls".into();
    };
    let walls = cave_draw::Walls {
        left: w.left,
        right: w.right,
        up: w.up,
        down: w.down,
        left_open: w.left_open,
        right_open: w.right_open,
        up_open: w.up_open,
        down_open: w.down_open,
        left_near: w.left_near,
        right_near: w.right_near,
        up_near: w.up_near,
        down_near: w.down_near,
    };
    station_edit(|doc| cave_draw::set_station_walls(doc, station, walls))
}

/// Changes a note written at a station: `source` is the id the station detail gave for it.
#[wasm_bindgen]
pub fn set_station_note(source: &str, text: &str) -> String {
    let Ok(source) = source.parse::<cave_id::Id>() else {
        return "error: no such note".into();
    };
    station_edit(|doc| cave_draw::set_note(doc, source, text))
}

/// Changes the team's own note on a station (for a station with no survey note written on it).
#[wasm_bindgen]
pub fn set_station_team_note(id: &str, text: &str) -> String {
    let Ok(station) = id.parse::<cave_id::Id>() else {
        return "error: no such station".into();
    };
    station_edit(|doc| cave_draw::set_station_team_note(doc, station, text))
}

/// Marks a station as an agreed benchmark, or not.
#[wasm_bindgen]
pub fn set_station_benchmark(id: &str, on: bool) -> String {
    let Ok(station) = id.parse::<cave_id::Id>() else {
        return "error: no such station".into();
    };
    station_edit(|doc| cave_draw::set_station_benchmark(doc, station, on))
}

/// A notebook refusal in words (`NameTaken` names the name; `Invalid` says why; `StartWallsTaken` names the trip).
fn edit_words(e: cave_notebook::EditError, name: &str) -> Said {
    Said(match e {
        cave_notebook::EditError::NameTaken => format!("another station is already called {name}"),
        cave_notebook::EditError::Invalid(why) => why.to_string(),
        cave_notebook::EditError::StartWallsTaken(trip) => {
            format!("{trip} already has walls for its start station")
        }
        e => format!("{e:?}"),
    })
}

/// Renames a station from the picked-things tab or the phone's strip: one undoable edit in the Stations history (the
/// Notebook's own rename stays in its history). A name another station has, or no name, is refused in words.
#[wasm_bindgen]
pub fn rename_station(id: &str, name: &str) -> String {
    let Some(station) = parse_id(id) else {
        return "error: no such station".into();
    };
    let wanted = name.trim().to_string();
    scoped_edit("stations", |doc| {
        cave_notebook::rename_station(doc, station, name).map_err(|e| edit_words(e, &wanted))
    })
}

/// A station's status (`open`, `assigned`, `pushed`, `closed`, `not a lead`; empty for none). Only the status is
/// written, compared with the station as it is now. One undoable edit in Stations.
#[wasm_bindgen]
pub fn set_station_status(id: &str, status: &str) -> String {
    let Some(station) = parse_id(id) else {
        return "error: no such station".into();
    };
    station_edit(|doc| {
        cave_draw::set_station_field(doc, station, cave_doc::Field::StationStatus, status)
    })
}

/// Who has a station's lead (empty for nobody). Only that is written. One undoable edit in Stations.
#[wasm_bindgen]
pub fn set_station_assigned(id: &str, who: &str) -> String {
    let Some(station) = parse_id(id) else {
        return "error: no such station".into();
    };
    station_edit(|doc| {
        cave_draw::set_station_field(doc, station, cave_doc::Field::StationAssigned, who)
    })
}

/// A shot's instrument class (`feature`, `ridge`, `generic`, `backsight`; empty clears it). One undoable edit in Stations.
#[wasm_bindgen]
pub fn set_shot_class(id: &str, class: &str) -> String {
    let Some(shot) = parse_id(id) else {
        return "error: no such shot".into();
    };
    station_edit(|doc| cave_draw::set_shot_class(doc, shot, class))
}

/// Moves a shot to another trip without moving the cave (`cave_notebook::move_shot_to_trip`). One undoable edit in
/// Stations; a refusal is said in words.
#[wasm_bindgen]
pub fn move_shot_to_trip(id: &str, trip: &str) -> String {
    let (Some(shot), Some(trip)) = (parse_id(id), parse_id(trip)) else {
        return "error: no such shot or trip".into();
    };
    scoped_edit("stations", |doc| {
        cave_notebook::move_shot_to_trip(doc, shot, trip).map_err(|e| edit_words(e, ""))
    })
}

/// Which trip a drawn thing goes with (it must be a trip of the cave). One undoable edit in the history of the view it
/// was drawn in.
#[wasm_bindgen]
pub fn set_line_trip(id: &str, trip: &str) -> String {
    let Some(trip) = parse_id(trip) else {
        return "error: no such trip".into();
    };
    change_line(id, |doc, line| cave_draw::set_stroke_trip(doc, line, trip))
}

/// Every point symbol the palette offers, with its drawing (JSON array).
#[wasm_bindgen]
pub fn symbols() -> String {
    serde_json::to_string(cave_symbols::catalogue()).unwrap_or_else(|_| "[]".to_string())
}

/// The outlines a round brush of `radius` metres swept along `stroke` (JSON `[[x, y], ...]`, plan
/// metres), stopped at `walls` (JSON array of polylines): JSON array of closed outlines, largest
/// first. The breakdown brush stores each one as an area fill.
#[wasm_bindgen]
pub fn brush_outlines(stroke: &str, radius: f64, walls: &str) -> String {
    let stroke: Vec<[f64; 2]> = serde_json::from_str(stroke).unwrap_or_default();
    let walls: Vec<Vec<[f64; 2]>> = serde_json::from_str(walls).unwrap_or_default();
    serde_json::to_string(&cave_brush::swept_outlines(&stroke, radius, &walls))
        .unwrap_or_else(|_| "[]".to_string())
}

/// The kinds of area fill, with what each means (JSON array of `{key, label, help}`).
#[wasm_bindgen]
pub fn fills() -> String {
    let list: Vec<serde_json::Value> = cave_fill::FILLS
        .iter()
        .map(|f| serde_json::json!({"key": f.key, "label": f.label, "help": f.help}))
        .collect();
    serde_json::Value::Array(list).to_string()
}

/// The marks that fill an outline: `kind` is a fill type, `curve` the outline as `[[x, y], ...]` in
/// metres, `id` the stroke's id (it seeds the scatter, so every device draws the same marks).
/// `amount` is how dense (1 as authored, 2 twice as many marks); `length` is the drawing scale over 500 (1 at 1:500), so marks keep
/// their size on paper at any scale. Returns `{lines, circles, tint}` as JSON.
#[wasm_bindgen]
pub fn fill_marks(
    kind: &str,
    curve: &str,
    id: &str,
    amount: f64,
    length: f64,
    angle: f64,
) -> String {
    let pts = serde_json::from_str::<Vec<[f64; 2]>>(curve).unwrap_or_default();
    let marks = cave_pattern::rotated(&pts, angle, |o| {
        cave_fill::marks_at(kind, o, cave_fill::seed_of(id), amount, length)
    });
    serde_json::to_string(&marks).unwrap_or_else(|_| "{}".into())
}

/// How the Draw tab groups the drawing tools (JSON array of `{name, tools}`, each tool a palette style).
#[wasm_bindgen]
pub fn draw_tool_groups() -> String {
    let groups: Vec<serde_json::Value> = cave_style::TOOL_GROUPS
        .iter()
        .map(|(name, tools)| {
            let styles: Vec<&cave_style::Style> =
                tools.iter().map(|k| cave_style::style(k)).collect();
            serde_json::json!({"name": name, "tools": styles})
        })
        .collect();
    serde_json::Value::Array(groups).to_string()
}

/// The drawing tools the Draw tab offers (JSON array of palette styles).
#[wasm_bindgen]
pub fn draw_tools() -> String {
    serde_json::to_string(&cave_style::draw_tools()).unwrap_or_else(|_| "[]".to_string())
}

/// Places a station's section sketches by hand in a view (`map` or `profile`), as an offset from
/// the station in that view's metres. One undoable edit. Returns `ok` or `error: ...`.
#[wasm_bindgen]
pub fn place_section(station: &str, view: &str, a: f64, b: f64, c: f64) -> String {
    let Ok(station_id) = station.parse::<cave_id::Id>() else {
        return "error: no such station".into();
    };
    let result = DOC.with(|d| {
        let mut slot = d.borrow_mut();
        let doc = slot.as_mut().ok_or("no cave is open")?;
        let (_, actions) =
            cave_draw::place_section(doc, &mut random_ids(), station_id, view, [a, b, c])
                .map_err(|e| format!("{e:?}"))?;
        let edit = doc.edit(actions).map_err(|e| format!("{e:?}"))?;
        record_edit(view, &edit);
        Ok::<(), String>(())
    });
    match result {
        Ok(()) => "ok".into(),
        Err(e) => format!("error: {e}"),
    }
}

/// Adds a stroke sketched on the cross section at `station` (an id as text). `points` are
/// `[across, up]` metres in the section's plane; `widths` is pen weight per point or empty. Goes
/// through the one edit path and is undoable. Returns `ok` or `error: ...`.
#[wasm_bindgen]
#[allow(clippy::too_many_arguments)]
pub fn add_section_sketch(
    station: &str,
    kind: &str,
    points: &str,
    widths: &str,
    closed: bool,
    adjusted: bool,
    text: &str,
    style: &str,
) -> String {
    let Ok(points) = serde_json::from_str::<Vec<[f64; 2]>>(points) else {
        return "error: unreadable stroke".into();
    };
    let widths: Option<Vec<f64>> = if widths.is_empty() {
        None
    } else {
        serde_json::from_str(widths).ok()
    };
    // a station the survey has not reached (`ahead:A14`): the sketch keeps the name until a station of it exists
    let ahead = station.strip_prefix(cave_draw::AHEAD).map(str::to_string);
    let result = DOC.with(|d| {
        let mut slot = d.borrow_mut();
        let doc = slot.as_mut().ok_or("no cave is open")?;
        let real = match &ahead {
            Some(label) => cave_draw::station_by_label(doc, label),
            None => Some(
                station
                    .parse::<cave_id::Id>()
                    .map_err(|_| "no such station".to_string())?,
            ),
        };
        let (id, actions) = match real {
            Some(station_id) => {
                let trip = cave_scene::section_trip(doc, adjusted, &station_id.to_string());
                cave_draw::section_sketch(
                    doc,
                    &mut random_ids(),
                    kind,
                    station_id,
                    &points,
                    widths,
                    trip,
                )
            }
            None => cave_draw::section_sketch_ahead(
                &mut random_ids(),
                kind,
                ahead.as_deref().unwrap_or_default(),
                &points,
                widths,
            ),
        }
        .map_err(|e| format!("{e:?}"))?;
        let actions = cave_draw::with_closed(actions, closed).map_err(|e| format!("{e:?}"))?;
        let actions = cave_draw::with_text(actions, id, text);
        let actions = cave_draw::with_style(actions, id, style).map_err(|e| format!("{e:?}"))?;
        let edit = doc.edit(actions).map_err(|e| format!("{e:?}"))?;
        record_edit("section", &edit);
        LAST_ADDED.with(|l| *l.borrow_mut() = id.to_string());
        Ok::<(), String>(())
    });
    match result {
        Ok(()) => {
            tracing::info!(source = "sketch", "added a stroke to a cross section");
            "ok".into()
        }
        Err(e) => format!("error: {e}"),
    }
}

/// The id of the line most recently added by `add_map_line`, `add_profile_sketch` or `add_section_sketch` (empty before any).
#[wasm_bindgen]
pub fn last_added_id() -> String {
    LAST_ADDED.with(|l| l.borrow().clone())
}

/// Pastes several drawn lines into one view as ONE undoable edit. `view` is `map`, `profile` or `section`;
/// `target` is the run (profile) or the station (section) they go on, empty for the map. `items` is JSON:
/// `[{kind, points: [[x, y], ...], widths?: [...], closed?: bool, text?: string, style?: string, straight?: string,
/// layer?: string}]` in that view's own space (`straight`: which stretches are straight, one `0` or `1` per point;
/// ignored unless it fits; `layer`: the layer it was copied from, kept when that is a live layer of your own of this
/// view, else the line goes on its kind's layer of this view). Returns `{"ids": [...]}` (the new lines, in order) or
/// `error: ...`.
#[wasm_bindgen]
pub fn paste_lines(view: &str, target: &str, adjusted: bool, items: &str) -> String {
    #[derive(serde::Deserialize)]
    struct Item {
        kind: String,
        points: Vec<[f64; 2]>,
        #[serde(default)]
        widths: Option<Vec<f64>>,
        #[serde(default)]
        closed: bool,
        #[serde(default)]
        text: String,
        #[serde(default)]
        style: String,
        #[serde(default)]
        straight: String,
        #[serde(default)]
        layer: String,
    }
    let Ok(items) = serde_json::from_str::<Vec<Item>>(items) else {
        return "error: unreadable lines".into();
    };
    if items.is_empty() || items.len() > 2000 {
        return "error: nothing to paste".into();
    }
    let result = DOC.with(|d| {
        let mut slot = d.borrow_mut();
        let doc = slot.as_mut().ok_or("no cave is open")?;
        enum Space {
            Map(Vec<cave_doc::Frame>),
            Profile(Vec<cave_doc::Frame>, Vec<String>),
            Section(cave_id::Id, Option<cave_id::Id>),
        }
        let space = match view {
            "map" => Space::Map(cave_scene::map_frames(doc, adjusted)),
            "profile" => {
                let space = cave_scene::profile_space(doc, target, adjusted).ok_or("no such run")?;
                let homes = items.iter().map(|it| space.home(&it.points)).collect();
                Space::Profile(space.frames, homes)
            }
            "section" => Space::Section(
                target
                    .parse::<cave_id::Id>()
                    .map_err(|_| "no such station")?,
                cave_scene::section_trip(doc, adjusted, target),
            ),
            _ => return Err("no such view".to_string()),
        };
        let mut ids = random_ids();
        let mut all = Vec::new();
        let mut made = Vec::new();
        for (i, it) in items.into_iter().enumerate() {
            let widths = it.widths.filter(|w| w.len() == it.points.len());
            let (id, actions) = match &space {
                Space::Map(frames) => {
                    cave_draw::map_line(doc, &mut ids, &it.kind, &it.points, widths, frames)
                }
                Space::Profile(frames, homes) => cave_draw::profile_sketch(
                    doc, &mut ids, &it.kind, &homes[i], &it.points, widths, frames,
                ),
                Space::Section(station, trip) => cave_draw::section_sketch(
                    doc, &mut ids, &it.kind, *station, &it.points, widths, *trip,
                ),
            }
            .map_err(|e| format!("{e:?}"))?;
            let actions =
                cave_draw::with_closed(actions, it.closed).map_err(|e| format!("{e:?}"))?;
            let actions = cave_draw::with_text(actions, id, &it.text);
            let actions =
                cave_draw::with_style(actions, id, &it.style).map_err(|e| format!("{e:?}"))?;
            let actions = cave_draw::with_straight(actions, id, &it.straight, it.points.len());
            all.extend(actions);
            // a line copied from a layer of your own keeps it when pasted into that layer's view (AutoCAD keeps a
            // pasted object's layer); into another view, or once that layer is gone, it goes on its kind's layer
            if let Some(layer) = it.layer.trim().parse::<cave_id::Id>().ok().filter(|l| {
                cave_layers::target(doc, *l) == Some(cave_layers::Target::Own)
                    && cave_layers::layer_plane(doc, *l) == cave_layers::Plane::from_view(view)
            }) {
                all.push(cave_doc::Action::Set {
                    id,
                    field: cave_doc::Field::FeatureLayer,
                    value: cave_doc::Value::Ref(Some(layer)),
                });
            }
            made.push(id.to_string());
        }
        let edit = doc.edit(all).map_err(|e| format!("{e:?}"))?;
        record_edit(view, &edit);
        Ok::<Vec<String>, String>(made)
    });
    match result {
        Ok(made) => serde_json::json!({ "ids": made }).to_string(),
        Err(e) => format!("error: {e}"),
    }
}

/// Applies one eraser drag as ONE undoable edit. `view` is `map`, `profile` or `section`; `target` is the
/// run (profile) or station (section) as a fallback when a line does not say. `plan` is JSON:
/// `{remove: [id], edits: [{id, points, widths}], adds: [{from, points, widths}]}` in the view's own space.
/// An edit reshapes a line (and opens it if it was closed); an add makes a new line like `from` (same kind,
/// run or station, style, flip, tags and trip). Ids that are not features drawn in `view`, and lines on a locked
/// layer or trip, are ignored.
/// Returns `{"ok":true,"removed":n,"cut":m}` or `error: ...`.
#[wasm_bindgen]
pub fn erase_lines(view: &str, target: &str, adjusted: bool, plan: &str) -> String {
    #[derive(serde::Deserialize)]
    struct Edit {
        id: String,
        points: Vec<[f64; 2]>,
        #[serde(default)]
        widths: Option<Vec<f64>>,
    }
    #[derive(serde::Deserialize)]
    struct Add {
        from: String,
        points: Vec<[f64; 2]>,
        #[serde(default)]
        widths: Option<Vec<f64>>,
    }
    #[derive(serde::Deserialize, Default)]
    struct Plan {
        #[serde(default)]
        remove: Vec<String>,
        #[serde(default)]
        edits: Vec<Edit>,
        #[serde(default)]
        adds: Vec<Add>,
    }
    let Ok(plan) = serde_json::from_str::<Plan>(plan) else {
        return "error: unreadable eraser plan".into();
    };
    if !matches!(view, "map" | "profile" | "section") {
        return "error: no such view".into();
    }
    let result = DOC.with(|d| {
        let mut slot = d.borrow_mut();
        let doc = slot.as_mut().ok_or("no cave is open")?;
        // A feature drawn in this view, by id text; never one on a locked layer or trip (the views skip those too).
        let drawn = |doc: &cave_doc::Document, id: &str| -> Option<cave_id::Id> {
            let id = id.parse::<cave_id::Id>().ok()?;
            let e = doc.entity(id)?;
            (e.kind() == cave_doc::Kind::Feature
                && e.is_live()
                && e.text(cave_doc::Field::FeatureView) == view
                && !cave_layers::locked(doc, id))
            .then_some(id)
        };
        // what the lines are drawn on: a profile's lines on the profile on screen, whichever survey each is kept with
        let on = |home: &str| if target.is_empty() { home } else { target }.to_string();
        let mut spaces: std::collections::HashMap<String, Option<cave_scene::ProfileSpace>> =
            Default::default();
        if view == "profile" {
            for id in plan
                .edits
                .iter()
                .map(|x| &x.id)
                .chain(plan.adds.iter().map(|x| &x.from))
            {
                let Some(id) = drawn(doc, id) else { continue };
                let key = on(&doc
                    .entity(id)
                    .map(|e| e.text(cave_doc::Field::FeatureRun))
                    .unwrap_or_default());
                spaces
                    .entry(key)
                    .or_insert_with_key(|k| cave_scene::profile_space(doc, k, adjusted));
            }
        }
        let map_frames = if view == "map" {
            cave_scene::map_frames(doc, adjusted)
        } else {
            Vec::new()
        };
        let frames_for = |home: &str| -> &[cave_doc::Frame] {
            match view {
                "profile" => spaces
                    .get(&on(home))
                    .and_then(|s| s.as_ref())
                    .map_or(&[], |s| &s.frames),
                _ => &map_frames,
            }
        };
        // a line that goes on past this profile shows only in part: it is taken away whole or left, never cut to the piece
        let past = |doc: &cave_doc::Document, id: cave_id::Id| -> bool {
            view == "profile"
                && doc.entity(id).is_some_and(|e| {
                    let home = e.text(cave_doc::Field::FeatureRun);
                    match e.get(cave_doc::Field::FeatureAnchored) {
                        cave_doc::Value::Anchored(Some(a)) => spaces
                            .get(&on(&home))
                            .and_then(|s| s.as_ref())
                            .is_none_or(|s| s.goes_past(&a, &home)),
                        _ => false,
                    }
                })
        };
        let mut all = Vec::new();
        let (mut removed, mut cut) = (0usize, 0usize);
        let mut gone = std::collections::HashSet::new();
        for id in &plan.remove {
            let Some(id) = drawn(doc, id) else { continue };
            if gone.insert(id) {
                all.extend(cave_draw::remove_stroke(doc, id).map_err(|e| format!("{e:?}"))?);
                removed += 1;
            }
        }
        for ed in plan.edits {
            let Some(id) = drawn(doc, &ed.id) else {
                continue;
            };
            if gone.contains(&id) || past(doc, id) {
                continue;
            }
            let e = doc.entity(id).ok_or("no such line")?;
            let frames = frames_for(&e.text(cave_doc::Field::FeatureRun));
            let widths = ed.widths.filter(|w| w.len() == ed.points.len());
            all.extend(
                cave_draw::edit_stroke(doc, id, &ed.points, widths, frames)
                    .map_err(|e| format!("{e:?}"))?,
            );
            let was_closed = match e.get(cave_doc::Field::FeatureAnchored) {
                cave_doc::Value::Anchored(Some(a)) => a.closed,
                _ => matches!(
                    e.get(cave_doc::Field::FeaturePath),
                    cave_doc::Value::Path(Some(cave_geom::Path::Spline { closed: true, .. }))
                ),
            };
            if was_closed {
                // The edit above wrote the whole path; open it in the same edit by patching its value.
                for a in &mut all {
                    if let cave_doc::Action::Set { id: aid, value, .. } = a
                        && *aid == id
                    {
                        match value {
                            cave_doc::Value::Anchored(Some(an)) => an.closed = false,
                            cave_doc::Value::Path(Some(cave_geom::Path::Spline {
                                closed, ..
                            })) => *closed = false,
                            _ => {}
                        }
                    }
                }
            }
            cut += 1;
        }
        let mut ids = random_ids();
        for add in plan.adds {
            let Some(from) = drawn(doc, &add.from) else {
                continue;
            };
            if gone.contains(&from) || past(doc, from) {
                continue;
            }
            let e = doc.entity(from).ok_or("no such line")?;
            let kind = e.text(cave_doc::Field::FeatureType);
            let widths = add.widths.filter(|w| w.len() == add.points.len());
            let (id, actions) = match view {
                "map" => cave_draw::map_line(
                    doc,
                    &mut ids,
                    &kind,
                    &add.points,
                    widths,
                    &map_frames,
                ),
                "profile" => {
                    let mut run = e.text(cave_doc::Field::FeatureRun);
                    if run.is_empty() {
                        run = target.to_string();
                    }
                    let frames = frames_for(&run);
                    cave_draw::profile_sketch(
                        doc,
                        &mut ids,
                        &kind,
                        &run,
                        &add.points,
                        widths,
                        frames,
                    )
                }
                _ => {
                    let station = match e.get(cave_doc::Field::FeatureStation) {
                        cave_doc::Value::Ref(Some(s)) => s,
                        _ => target
                            .parse::<cave_id::Id>()
                            .map_err(|_| "no such station")?,
                    };
                    cave_draw::section_sketch(
                        doc,
                        &mut ids,
                        &kind,
                        station,
                        &add.points,
                        widths,
                        cave_scene::section_trip(doc, adjusted, &station.to_string()),
                    )
                }
            }
            .map_err(|e| format!("{e:?}"))?;
            all.extend(cave_draw::with_closed(actions, false).map_err(|e| format!("{e:?}"))?);
            all.extend(cave_draw::copy_stroke_fields(doc, from, id).map_err(|e| format!("{e:?}"))?);
            cut += 1;
        }
        if all.is_empty() {
            return Ok::<(usize, usize), String>((0, 0));
        }
        let edit = doc.edit(all).map_err(|e| format!("{e:?}"))?;
        record_edit(view, &edit);
        Ok((removed, cut))
    });
    match result {
        Ok((removed, cut)) => {
            serde_json::json!({"ok": true, "removed": removed, "cut": cut}).to_string()
        }
        Err(e) => format!("error: {e}"),
    }
}

/// What shows and what is locked: the layers, trips and trips on layers stored in the cave, read once per build.
/// Sheets and exports use this; the working views use [`view_filter`].
pub(crate) fn cave_filter(doc: &cave_doc::Document) -> cave_scene::ViewFilter {
    cave_scene::ViewFilter::from_doc(doc)
}

/// [`cave_filter`] with the viewer's filter JSON merged in: its `hidden_trips` (the survey timeline's transient trip
/// filter, never stored) are hidden as well.
pub(crate) fn view_filter(doc: &cave_doc::Document, filter: &str) -> cave_scene::ViewFilter {
    cave_scene::ViewFilter::from_doc_with(doc, &cave_scene::ViewFilter::from_json(filter))
}

/// The open cave as a scene for the map canvas (JSON). Empty scene when nothing is open.
#[wasm_bindgen]
pub fn scene(adjusted: bool, filter: &str) -> String {
    DOC.with(|d| {
        let scene = match d.borrow().as_ref() {
            Some(doc) => cave_scene::build_filtered(doc, adjusted, &view_filter(doc, filter)),
            None => cave_scene::Scene::default(),
        };
        serde_json::to_string(&scene).unwrap_or_else(|_| "{}".to_string())
    })
}

/// The line patterns a line can be given, on paper in millimetres: `[{key, pattern}]` (`solid` has none). A positive length
/// is a dash, a negative one a gap, zero a dot (`dot_mm` long).
#[wasm_bindgen]
pub fn linetypes() -> String {
    let mut list = vec![serde_json::json!({"key": "solid", "pattern": []})];
    for l in cave_style::LINETYPES {
        list.push(
            serde_json::json!({"key": format!("{l:?}").to_lowercase(), "pattern": l.paper_mm()}),
        );
    }
    serde_json::json!({"dot_mm": cave_style::DOT_MM, "types": list}).to_string()
}

// ---- Patterns the caver authors: motifs, linetypes and fills ----

/// The patterns the cave can pick from: JSON `{motifs, lines, fills}`, the built-in ones and the cave's own, each with `own` true for
/// the cave's own (those can be changed and removed).
#[wasm_bindgen]
pub fn pattern_library() -> String {
    DOC.with(|d| {
        let slot = d.borrow();
        let own = slot
            .as_ref()
            .map(cave_draw::patterns::own_library)
            .unwrap_or_default();
        let lib = match slot.as_ref() {
            Some(doc) => cave_draw::patterns::library(doc),
            None => cave_pattern::builtin_library(),
        };
        let tag = |v: serde_json::Value, mine: bool| {
            let mut v = v;
            v["own"] = serde_json::Value::Bool(mine);
            v
        };
        let list = |items: Vec<(serde_json::Value, bool)>| -> Vec<serde_json::Value> {
            items.into_iter().map(|(v, m)| tag(v, m)).collect()
        };
        let motifs = list(
            lib.motifs
                .iter()
                .map(|m| (serde_json::json!(m), own.motif(&m.name).is_some()))
                .collect(),
        );
        let lines = list(
            lib.lines
                .iter()
                .map(|l| (serde_json::json!(l), own.line(&l.name).is_some()))
                .collect(),
        );
        let fills = list(
            lib.fills
                .iter()
                .map(|f| (serde_json::json!(f), own.fill(&f.name).is_some()))
                .collect(),
        );
        serde_json::json!({"motifs": motifs, "lines": lines, "fills": fills}).to_string()
    })
}

/// Turns a drawing (JSON list of `cave-symbols` prims at any size and place) into a motif called `name`: centred, longest side 1.
/// Returns the motif as JSON, or `error: ...`. Nothing is saved.
#[wasm_bindgen]
pub fn motif_from_drawing(name: &str, prims: &str) -> String {
    let Ok(prims) = serde_json::from_str::<Vec<cave_symbols::Prim>>(prims) else {
        return "error: that is not a drawing".into();
    };
    match cave_pattern::Motif::from_drawing(name, prims) {
        Ok(m) => {
            serde_json::to_string(&m).unwrap_or_else(|_| "error: could not write the motif".into())
        }
        Err(e) => format!("error: {e}"),
    }
}

/// Saves a pattern (`kind` is `motif`, `line` or `fill`; `json` its definition) as one undoable edit. Returns `ok` or `error: ...`.
#[wasm_bindgen]
pub fn save_pattern(kind: &str, json: &str) -> String {
    use cave_draw::patterns as p;
    let result = DOC.with(|d| {
        let mut slot = d.borrow_mut();
        let doc = slot.as_mut().ok_or("no cave is open")?;
        let actions = match kind {
            p::MOTIF => p::save_motif(
                doc,
                &serde_json::from_str(json).map_err(|_| "that is not a motif")?,
            ),
            p::LINE => p::save_line(
                doc,
                &serde_json::from_str(json).map_err(|_| "that is not a linetype")?,
            ),
            p::FILL => p::save_fill(
                doc,
                &serde_json::from_str(json).map_err(|_| "that is not a fill")?,
            ),
            _ => return Err("unknown kind of pattern".to_string()),
        }
        .map_err(|e| e.to_string())?;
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

/// Removes one of the cave's own patterns as one undoable edit. Returns `ok` or `error: ...`.
#[wasm_bindgen]
pub fn remove_pattern(kind: &str, name: &str) -> String {
    let result = DOC.with(|d| {
        let mut slot = d.borrow_mut();
        let doc = slot.as_mut().ok_or("no cave is open")?;
        let actions =
            cave_draw::patterns::remove_pattern(doc, kind, name).map_err(|e| e.to_string())?;
        let edit = doc.edit(actions).map_err(|e| format!("{e:?}"))?;
        record_edit("settings", &edit);
        Ok::<(), String>(())
    });
    match result {
        Ok(()) => "ok".into(),
        Err(e) => format!("error: {e}"),
    }
}

/// The library to lay a definition out with: the cave's, or the built-in one with no cave open.
fn pattern_lib() -> cave_pattern::Library {
    DOC.with(|d| match d.borrow().as_ref() {
        Some(doc) => cave_draw::patterns::library(doc),
        None => cave_pattern::builtin_library(),
    })
}

/// Reads an AutoCAD `.pat` file into fills (not saved): `{"fills":[...]}`, or `error: ...` in plain words. `scale` multiplies
/// every length (1 for patterns drawn at paper size, smaller for real-size architectural ones).
#[wasm_bindgen]
pub fn read_pat(text: &str, scale: f64) -> String {
    match cave_pattern::parse_pat(
        text,
        if scale.is_finite() && scale > 0.0 {
            scale
        } else {
            1.0
        },
    ) {
        Ok(fills) => serde_json::json!({ "fills": fills }).to_string(),
        Err(e) => format!("error: {e}"),
    }
}

/// Checks a linetype or fill definition without saving it: `ok`, or `error: ...` in plain words.
#[wasm_bindgen]
pub fn check_pattern(kind: &str, json: &str) -> String {
    let lib = pattern_lib();
    let r = match kind {
        "line" => serde_json::from_str::<cave_pattern::LineDef>(json)
            .map_err(|_| cave_pattern::PatternError::BadJson)
            .and_then(|d| lib.check_line(&d)),
        "fill" => serde_json::from_str::<cave_pattern::FillDef>(json)
            .map_err(|_| cave_pattern::PatternError::BadJson)
            .and_then(|d| lib.check_fill(&d)),
        _ => Err(cave_pattern::PatternError::BadJson),
    };
    match r {
        Ok(()) => "ok".into(),
        Err(e) => format!("error: {e}"),
    }
}

/// The marks of a linetype definition laid along a path (JSON points, metres) at a drawing scale (the N of 1:N): `{lines, circles}`.
/// An unusable definition draws nothing.
#[wasm_bindgen]
pub fn line_pattern_marks(def: &str, path: &str, scale: f64) -> String {
    let lib = pattern_lib();
    let (Ok(def), Ok(path)) = (
        serde_json::from_str::<cave_pattern::LineDef>(def),
        serde_json::from_str::<Vec<[f64; 2]>>(path),
    ) else {
        return "{}".into();
    };
    if lib.check_line(&def).is_err() {
        return "{}".into();
    }
    let m = cave_pattern::line_marks(
        &def,
        &|n| lib.motif(n).cloned(),
        &path,
        scale / 1000.0,
        cave_style::DOT_MM,
    );
    serde_json::to_string(&m).unwrap_or_else(|_| "{}".into())
}

/// The marks of a fill definition inside an outline (JSON points, metres), seeded by `id`, at a drawing scale: `{lines, circles, tint}`.
#[wasm_bindgen]
pub fn fill_pattern_marks(def: &str, outline: &str, id: &str, amount: f64, scale: f64) -> String {
    let lib = pattern_lib();
    let (Ok(def), Ok(outline)) = (
        serde_json::from_str::<cave_pattern::FillDef>(def),
        serde_json::from_str::<Vec<[f64; 2]>>(outline),
    ) else {
        return "{}".into();
    };
    if lib.check_fill(&def).is_err() {
        return "{}".into();
    }
    let m = cave_pattern::fill_marks(
        &def,
        &|n| lib.motif(n).cloned(),
        &outline,
        cave_fill::seed_of(id),
        scale / 1000.0,
        amount,
    );
    serde_json::to_string(&m).unwrap_or_else(|_| "{}".into())
}

/// The marks of the library's linetype called `name` along a path (JSON points) at a drawing scale: `{lines, circles}`. Nothing for a
/// name that is not there (the viewer then draws the line plainly).
#[wasm_bindgen]
pub fn line_pattern_marks_named(name: &str, path: &str, scale: f64) -> String {
    let lib = pattern_lib();
    let (Some(def), Ok(path)) = (lib.line(name), serde_json::from_str::<Vec<[f64; 2]>>(path))
    else {
        return "{}".into();
    };
    let m = cave_pattern::line_marks(
        def,
        &|n| lib.motif(n).cloned(),
        &path,
        scale / 1000.0,
        cave_style::DOT_MM,
    );
    serde_json::to_string(&m).unwrap_or_else(|_| "{}".into())
}

/// The marks of the library's fill called `name` inside an outline (JSON points), seeded by `id`, at a drawing scale: `{lines, circles, tint}`.
#[wasm_bindgen]
pub fn fill_pattern_marks_named(
    name: &str,
    outline: &str,
    id: &str,
    amount: f64,
    scale: f64,
    angle: f64,
) -> String {
    let lib = pattern_lib();
    let (Some(def), Ok(outline)) = (
        lib.fill(name),
        serde_json::from_str::<Vec<[f64; 2]>>(outline),
    ) else {
        return "{}".into();
    };
    let m = cave_pattern::rotated(&outline, angle, |o| {
        cave_pattern::fill_marks(
            def,
            &|n| lib.motif(n).cloned(),
            o,
            cave_fill::seed_of(id),
            scale / 1000.0,
            amount,
        )
    });
    serde_json::to_string(&m).unwrap_or_else(|_| "{}".into())
}

/// The over/under split of the drawn lines for a camera looking from `(x, y, z)` toward the cave
/// (z up); for a perspective camera `(x, y, z)` is the eye's position instead. Asked again whenever the camera settles, so dashes follow the view.
#[wasm_bindgen]
pub fn shading(adjusted: bool, x: f64, y: f64, z: f64, perspective: bool, filter: &str) -> String {
    DOC.with(|d| {
        let sh = match d.borrow().as_ref() {
            Some(doc) => cave_scene::shading(
                doc,
                adjusted,
                [x, y, z],
                perspective.then_some([x, y, z]),
                &view_filter(doc, filter),
            ),
            None => cave_scene::Shading::default(),
        };
        serde_json::to_string(&sh).unwrap_or_else(|_| "{}".to_string())
    })
}

/// Random ids for new things, from the browser's own random source.
fn random_ids() -> cave_id::EntropyIds<impl FnMut() -> u64> {
    cave_id::EntropyIds::new(|| {
        #[cfg(target_arch = "wasm32")]
        {
            let word = || (js_sys::Math::random() * 4_294_967_296.0) as u64;
            (word() << 32) | word()
        }
        // Natively (the tests) there is no JS to ask: a counter run through splitmix64 is unique enough.
        #[cfg(not(target_arch = "wasm32"))]
        {
            static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);
            let mut z = NEXT
                .fetch_add(0x9E37_79B9_7F4A_7C15, std::sync::atomic::Ordering::Relaxed)
                .wrapping_add(0x9E37_79B9_7F4A_7C15);
            z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
            z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
            z ^ (z >> 31)
        }
    })
}

/// The open cave's profiles for the Profile panel's list (JSON array): each survey's own, then the ones people made (with
/// a `name`).
#[wasm_bindgen]
pub fn profile_runs(adjusted: bool) -> String {
    DOC.with(|d| {
        let runs = d
            .borrow()
            .as_ref()
            .map(|doc| cave_scene::profiles(doc, adjusted))
            .unwrap_or_default();
        serde_json::to_string(&runs).unwrap_or_else(|_| "[]".to_string())
    })
}

/// The band of one run with its sketches (JSON), or `null` if there is no such run.
#[wasm_bindgen]
pub fn profile_band(run: &str, adjusted: bool) -> String {
    DOC.with(|d| {
        let band = d.borrow().as_ref().and_then(|doc| {
            cave_scene::profile_scene_filtered(doc, run, adjusted, &cave_filter(doc))
        });
        serde_json::to_string(&band).unwrap_or_else(|_| "null".to_string())
    })
}

/// [`profile_band`] for the Profile panel: what `filter` holds back for now (the survey timeline's trips) is left out
/// too. Sheets keep [`profile_band`], which follows only the cave.
#[wasm_bindgen]
pub fn profile_band_view(run: &str, adjusted: bool, filter: &str) -> String {
    DOC.with(|d| {
        let band = d.borrow().as_ref().and_then(|doc| {
            cave_scene::profile_scene_filtered(doc, run, adjusted, &view_filter(doc, filter))
        });
        serde_json::to_string(&band).unwrap_or_else(|_| "null".to_string())
    })
}

/// Every station of a run's band with its band position and ground direction (JSON
/// `[{id, label, s, z, along}]`), or `null` if there is no such run: where LiDAR profile walls land.
#[wasm_bindgen]
pub fn profile_axes(run: &str, adjusted: bool) -> String {
    DOC.with(|d| {
        let axes = d
            .borrow()
            .as_ref()
            .and_then(|doc| cave_scene::profile_axes(doc, run, adjusted));
        serde_json::to_string(&axes).unwrap_or_else(|_| "null".to_string())
    })
}

/// Adds a stroke sketched on a run's band. `points` is JSON `[[s, z], ...]`; `widths` is JSON
/// `[w, ...]` (pen pressure) or an empty string; `adjusted` says which positions the band was
/// drawn from. The stroke is anchored to the band's stations. Goes through the document's one edit path and
/// is undoable. Returns `ok` or `error: ...`.
#[wasm_bindgen]
#[allow(clippy::too_many_arguments)]
pub fn add_profile_sketch(
    run: &str,
    kind: &str,
    points: &str,
    widths: &str,
    closed: bool,
    adjusted: bool,
    text: &str,
    style: &str,
) -> String {
    let Ok(points) = serde_json::from_str::<Vec<[f64; 2]>>(points) else {
        return "error: unreadable stroke".into();
    };
    let widths: Option<Vec<f64>> = if widths.is_empty() {
        None
    } else {
        serde_json::from_str(widths).ok()
    };
    let result = DOC.with(|d| {
        let mut slot = d.borrow_mut();
        let doc = slot.as_mut().ok_or("no cave is open")?;
        let (home, frames) = {
            let space = cave_scene::profile_space(doc, run, adjusted).ok_or("no such run")?;
            (space.home(&points), space.frames)
        };
        let (id, actions) =
            cave_draw::profile_sketch(doc, &mut random_ids(), kind, &home, &points, widths, &frames)
                .map_err(|e| format!("{e:?}"))?;
        let actions = cave_draw::with_closed(actions, closed).map_err(|e| format!("{e:?}"))?;
        let actions = cave_draw::with_text(actions, id, text);
        let actions = cave_draw::with_style(actions, id, style).map_err(|e| format!("{e:?}"))?;
        let edit = doc.edit(actions).map_err(|e| format!("{e:?}"))?;
        record_edit("profile", &edit);
        LAST_ADDED.with(|l| *l.borrow_mut() = id.to_string());
        Ok::<(), String>(())
    });
    match result {
        Ok(()) => {
            tracing::info!(source = "sketch", "added a stroke to run {run}");
            "ok".into()
        }
        Err(e) => format!("error: {e}"),
    }
}

thread_local! {
    /// While a group of edits is being made (a change to several things at once): the panels that already have
    /// a step for it. The first edit in a panel starts that panel's step; the rest join it.
    static GROUP: std::cell::RefCell<Option<std::collections::HashSet<String>>> =
        const { std::cell::RefCell::new(None) };
}

/// Starts a group of edits: until `end_edit_group`, all the edits made in one panel are one undo step in it.
#[wasm_bindgen]
pub fn begin_edit_group() {
    GROUP.with(|g| *g.borrow_mut() = Some(Default::default()));
    filelog::begin_group();
}

/// Ends the group started by `begin_edit_group`.
#[wasm_bindgen]
pub fn end_edit_group() {
    GROUP.with(|g| *g.borrow_mut() = None);
    filelog::end_group();
}

/// Puts an edit on a panel's undo history (`profile`, `section` or `map`).
pub(crate) fn record_edit(scope: &str, edit: &cave_doc::Edit) {
    let in_group = GROUP.with(|g| g.borrow().is_some());
    let joins = GROUP.with(|g| {
        g.borrow_mut()
            .as_mut()
            .is_some_and(|started| !started.insert(scope.to_string()))
    });
    filelog::record(scope, edit, joins, in_group);
    HISTORY.with(|h| {
        let mut h = h.borrow_mut();
        let history = h.entry(scope.to_string()).or_default();
        if joins {
            history.record_merged(edit);
        } else {
            history.record(edit);
        }
    });
}

/// Undoes this person's last edit in a panel (`profile`, `section` or `map`). Returns whether
/// anything changed. Never in `cave`: a bring-in is taken back only by the shelf's earlier copy.
#[wasm_bindgen]
pub fn undo(scope: &str) -> bool {
    if scope == fold::SCOPE {
        return false; // a bring-in is taken back only by the shelf's earlier copy
    }
    DOC.with(|d| {
        let mut slot = d.borrow_mut();
        let Some(doc) = slot.as_mut() else {
            return false;
        };
        let made = HISTORY
            .with(|h| {
                h.borrow_mut()
                    .entry(scope.to_string())
                    .or_default()
                    .undo(doc)
            })
            .ok()
            .flatten();
        let done = made.is_some();
        if let Some(edit) = &made {
            filelog::record_undo(scope, edit, false);
        }
        if done {
            tracing::info!(source = "edit", "undo in {scope}");
        }
        done
    })
}

/// Redoes the last undone edit in a panel. Returns whether anything changed. Never in `cave`.
#[wasm_bindgen]
pub fn redo(scope: &str) -> bool {
    if scope == fold::SCOPE {
        return false;
    }
    DOC.with(|d| {
        let mut slot = d.borrow_mut();
        let Some(doc) = slot.as_mut() else {
            return false;
        };
        let made = HISTORY
            .with(|h| {
                h.borrow_mut()
                    .entry(scope.to_string())
                    .or_default()
                    .redo(doc)
            })
            .ok()
            .flatten();
        let done = made.is_some();
        if let Some(edit) = &made {
            filelog::record_undo(scope, edit, true);
        }
        if done {
            tracing::info!(source = "edit", "redo in {scope}");
        }
        done
    })
}

/// Whether a panel's undo and redo have anything to do, as JSON `{"undo":bool,"redo":bool}`.
#[wasm_bindgen]
pub fn edit_state(scope: &str) -> String {
    HISTORY.with(|h| {
        let h = h.borrow();
        let (undo, redo) = h
            .get(scope)
            .map_or((false, false), |h| (h.can_undo(), h.can_redo()));
        format!("{{\"undo\":{undo},\"redo\":{redo}}}")
    })
}

/// The passage surface as flat triangle buffers for the 3D view. Every triangle has its own three
/// vertices, so no index buffer is needed (vertices are drawn in order).
#[wasm_bindgen]
pub struct PassageMesh {
    pub(crate) positions: Vec<f32>,
    pub(crate) normals: Vec<f32>,
    pub(crate) colors: Vec<f32>,
    pub(crate) filled: usize,
    pub(crate) notes: Vec<String>,
}

#[wasm_bindgen]
impl PassageMesh {
    /// x, y, z per vertex.
    #[wasm_bindgen(getter)]
    pub fn positions(&self) -> Vec<f32> {
        self.positions.clone()
    }

    /// Unit normal per vertex.
    #[wasm_bindgen(getter)]
    pub fn normals(&self) -> Vec<f32> {
        self.normals.clone()
    }

    /// Red, green, blue per vertex.
    #[wasm_bindgen(getter)]
    pub fn colors(&self) -> Vec<f32> {
        self.colors.clone()
    }

    /// How many unmeasured stations were given an inferred (paler) section.
    #[wasm_bindgen(getter)]
    pub fn filled(&self) -> usize {
        self.filled
    }

    /// Things to check about the drawn walls, as a JSON list of sentences.
    #[wasm_bindgen(getter)]
    pub fn notes(&self) -> String {
        serde_json::to_string(&self.notes).unwrap_or_else(|_| "[]".into())
    }
}

/// Builds the open cave's passage mesh. `mode` is `depth` or `trip`; `fill_gaps` draws a paler
/// inferred section through stations with no measurements; `measured` draws the plain measured
/// tube instead of the smooth passage shaped by the drawn section walls.
#[wasm_bindgen]
pub fn passage_mesh(
    adjusted: bool,
    mode: &str,
    fill_gaps: bool,
    filter: &str,
    measured: bool,
) -> PassageMesh {
    let color = if mode == "depth" {
        cave_scene::ColorMode::Depth
    } else {
        cave_scene::ColorMode::Trip
    };
    let loft = if measured {
        cave_scene::LoftMode::Full
    } else {
        cave_scene::LoftMode::Smooth
    };
    let mesh = DOC.with(|d| {
        d.borrow()
            .as_ref()
            .map(|doc| {
                cave_scene::passage_mesh(
                    doc,
                    adjusted,
                    color,
                    fill_gaps,
                    &view_filter(doc, filter),
                    loft,
                )
            })
            .unwrap_or_default()
    });
    let f32s = |v: &[f64]| v.iter().map(|x| *x as f32).collect::<Vec<f32>>();
    PassageMesh {
        positions: f32s(&mesh.positions),
        normals: f32s(&mesh.normals),
        colors: f32s(&mesh.colors),
        filled: mesh.filled,
        notes: mesh.notes,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pitfall_json(samples: bool) -> String {
        let text = include_str!("../../cave-survey/tests/golden/PitfallCave.json");
        let mut v: serde_json::Value = serde_json::from_str(text).unwrap();
        v["sampleSections"] = serde_json::Value::Bool(samples);
        v.to_string()
    }

    fn section_sketch_count() -> usize {
        let list: Vec<serde_json::Value> =
            serde_json::from_str(&section_stations(true, false, "{}")).unwrap();
        list.iter()
            .map(|s| s["sketches"].as_u64().unwrap_or(0) as usize)
            .sum()
    }

    #[test]
    fn demo_with_sample_sections_has_sketches() {
        assert!(!open_demo(&pitfall_json(true)).starts_with("error"));
        assert!(section_sketch_count() > 20);
        assert!(undo("section"));
        assert_eq!(section_sketch_count(), 0);
    }

    #[test]
    fn void_builds_on_pitfall_and_draws_with_the_tube_until_done() {
        assert!(!open_demo(&pitfall_json(true)).starts_with("error"));
        crate::void::void_begin("all", false, "{}", 0.10);
        let tube_only = crate::void::void_mesh("all", "surface");
        assert!(
            !tube_only.positions.is_empty(),
            "the tube shows before any step"
        );
        loop {
            let s: serde_json::Value =
                serde_json::from_str(&crate::void::void_step("all", 64)).unwrap();
            if s["finished"].as_bool().unwrap() {
                break;
            }
        }
        let stats: serde_json::Value =
            serde_json::from_str(&crate::void::void_stats("all")).unwrap();
        assert!(stats["void_m3"].as_f64().unwrap() > 1.0, "{stats}");
        let m = crate::void::void_mesh("all", "surface");
        let (p, n, c) = (&m.positions, &m.normals, &m.colors);
        assert!(p.len() == n.len() && p.len() == c.len() && p.len() % 9 == 0 && !p.is_empty());
        for mode in ["source", "trip", "depth"] {
            assert_eq!(crate::void::void_mesh("all", mode).colors.len(), c.len());
        }
    }

    #[test]
    fn demo_without_the_flag_has_none() {
        assert!(!open_demo(&pitfall_json(false)).starts_with("error"));
        assert_eq!(section_sketch_count(), 0);
    }

    fn map_wall_list() -> Vec<serde_json::Value> {
        serde_json::from_str(&map_lines(true, "")).unwrap()
    }

    /// Upper passage U0-U4 east at z 0; lower L0-L4 north at z -8 crossing under U2; joined through J (cave-scene's test cave).
    fn two_levels_json() -> String {
        let leg = |from: &str, to: &str, dx: f64, dy: f64, dz: f64| {
            let h = dx.hypot(dy);
            format!(
                r#"{{"from":"{from}","to":"{to}","distance":{},"azimuth":{},"inclination":{}}}"#,
                h.hypot(dz),
                dx.atan2(dy).to_degrees().rem_euclid(360.0),
                dz.atan2(h).to_degrees()
            )
        };
        let mut shots: Vec<String> = (0..4)
            .map(|k| leg(&format!("U{k}"), &format!("U{}", k + 1), 10.0, 0.0, 0.0))
            .collect();
        shots.push(leg("U4", "J", 10.0, -30.0, -4.0));
        shots.push(leg("J", "L0", -30.0, 10.0, -4.0));
        shots.extend((0..4).map(|k| leg(&format!("L{k}"), &format!("L{}", k + 1), 0.0, 10.0, 0.0)));
        format!(r#"{{"unit":"m","name":"x","shots":[{}]}}"#, shots.join(","))
    }

    /// A loop station measured from both sides: the Station tab edits the walls that are drawn (the
    /// first arrival's), so a change shows on the map, in the walls and the LRUD ticks.
    #[test]
    fn station_walls_edit_the_walls_that_are_drawn_at_a_loop_station() {
        open_demo(
            r#"{"unit":"m","name":"loop","shots":[
            {"from":"A","to":"B","distance":10,"azimuth":0,"inclination":0,"left":1,"right":1,"up":1,"down":1},
            {"from":"A","to":"C","distance":10,"azimuth":90,"inclination":0},
            {"from":"C","to":"B","distance":14.14,"azimuth":315,"inclination":0,"left":2,"right":2,"up":2,"down":2}]}"#,
        );
        let sc: serde_json::Value = serde_json::from_str(&scene(false, "{}")).unwrap();
        let b = sc["stations"]
            .as_array()
            .unwrap()
            .iter()
            .find(|s| s["label"] == "B")
            .unwrap()["id"]
            .as_str()
            .unwrap()
            .to_string();
        let up_drawn = || {
            let sc: serde_json::Value = serde_json::from_str(&scene(false, "{}")).unwrap();
            let t = sc["lrud"]
                .as_array()
                .unwrap()
                .iter()
                .find(|t| t["station"] == b.as_str() && t["side"] == "up")
                .unwrap()
                .clone();
            t["to"][2].as_f64().unwrap() - t["from"][2].as_f64().unwrap()
        };
        let d: serde_json::Value = serde_json::from_str(&station_detail(&b, false)).unwrap();
        assert!(
            (d["walls"]["up"].as_f64().unwrap() - up_drawn()).abs() < 1e-9,
            "the tab shows what is drawn"
        );
        let mut w = d["walls"].clone();
        w.as_object_mut().unwrap().remove("on");
        w["up"] = 5.0.into();
        assert_eq!(set_station_walls(&b, &w.to_string()), "ok");
        assert!((up_drawn() - 5.0).abs() < 1e-9, "the edit is drawn");
    }

    #[test]
    fn station_swap_brings_a_line_that_hops_levels_back_to_the_level_it_starts_on() {
        open_demo(&two_levels_json());
        // a wall along the upper passage whose anchoring hops down to the lower one where they cross
        let wall: Vec<[f64; 2]> = (0..13).map(|k| [5.0 + 2.5 * k as f64, 2.0]).collect();
        let id = DOC.with(|d| {
            let mut slot = d.borrow_mut();
            let doc = slot.as_mut().unwrap();
            let frames = cave_scene::map_frames(doc, false);
            let (id, mut actions) = cave_draw::map_line(
                doc,
                &mut cave_id::SeqIds::new(800),
                "wall",
                &wall,
                None,
                &frames,
            )
            .unwrap();
            let hopped = cave_doc::anchor_stroke(&wall, &frames, None).unwrap();
            actions.push(cave_doc::Action::Set {
                id,
                field: cave_doc::Field::FeatureAnchored,
                value: cave_doc::Value::Anchored(Some(hopped)),
            });
            doc.edit(actions).unwrap();
            id.to_string()
        });
        let hops = || {
            serde_json::from_str::<Vec<String>>(&hopped_lines(false))
                .unwrap()
                .contains(&id)
        };
        assert!(hops(), "the test line hops levels");
        assert_eq!(reattach_line(&id, false), "ok");
        assert!(!hops(), "re-attached, it stays on one level");
        assert!(undo("map"), "one undo in the map's history");
        assert!(hops(), "and undo brings the old anchoring back");
        assert!(reattach_line("not-an-id", false).starts_with("error"));
    }

    #[test]
    fn erase_lines_applies_one_drag_as_one_edit() {
        open_demo(CAVE);
        assert_eq!(
            add_map_line(
                "wall",
                "[[0,5],[2,5],[4,5],[6,5]]",
                "",
                false,
                true,
                "",
                "dashed"
            ),
            "ok"
        );
        let before = map_wall_list();
        assert_eq!(before.len(), 1);
        let id = before[0]["id"].as_str().unwrap().to_string();
        let plan = serde_json::json!({
            "remove": [],
            "edits": [{"id": id, "points": [[0,5],[2,5]], "widths": null}],
            "adds": [{"from": id, "points": [[4,5],[6,5]], "widths": null}],
        })
        .to_string();
        let r: serde_json::Value =
            serde_json::from_str(&erase_lines("map", "", true, &plan)).unwrap();
        assert_eq!(r, serde_json::json!({"ok": true, "removed": 0, "cut": 2}));
        let after = map_wall_list();
        assert_eq!(after.len(), 2);
        for l in &after {
            assert_eq!(l["kind"], "wall");
            assert_eq!(l["style"], before[0]["style"]);
            assert!(l["style"].as_str().unwrap().starts_with("dashed"));
        }
        assert!(undo("map"));
        let back = map_wall_list();
        assert_eq!(back, before, "one undo restores the single wall");
    }

    #[test]
    fn scans_placed_in_a_profile_come_with_the_runs_way_through_the_cave() {
        open_demo(
            r#"{"unit":"m","name":"t","shots":[
            {"from":"A1","to":"A2","distance":10,"azimuth":0,"inclination":0},
            {"from":"A2","to":"A3","distance":8,"azimuth":90,"inclination":-5}]}"#,
        );
        assert_eq!(scan_profile_placements(true), "[]");
        let runs: Vec<serde_json::Value> = serde_json::from_str(&profile_runs(true)).unwrap();
        let run = runs[0]["key"].as_str().unwrap();
        let view = format!("profile:{run}");
        let st: Vec<serde_json::Value> =
            serde_json::from_str(&scan_view_stations(&view, true)).unwrap();
        let trip = scan_holder("book/p1.png", "");
        for (i, px) in [(0, 10.0), (1, 200.0)] {
            let id = st[i]["id"].as_str().unwrap();
            assert_eq!(
                scan_add_anchor(&trip, &view, "book/p1.png", px, 50.0, id),
                "ok"
            );
        }
        let got: Vec<serde_json::Value> =
            serde_json::from_str(&scan_profile_placements(true)).unwrap();
        assert_eq!(got.len(), 1, "only the run that has a scan");
        assert_eq!(got[0]["run"], run);
        let same: serde_json::Value = serde_json::from_str(&scan_placements(&view, true)).unwrap();
        assert_eq!(got[0]["scans"], same, "placed as the Profile places it");
        assert!(got[0]["axes"][0]["at"].as_array().unwrap().len() == 3);
        assert_eq!(scan_placements("map", true), "[]", "it is not a Map scan");
    }

    #[test]
    fn hiding_a_page_is_one_scans_edit_that_keeps_its_matches_and_undoes() {
        open_demo(CAVE);
        let trip = scan_holder("book/p1.png", "");
        assert!(
            !trip.is_empty(),
            "a cave with trips has somewhere to keep matches"
        );
        let station: Vec<serde_json::Value> =
            serde_json::from_str(&scan_view_stations("map", false)).unwrap();
        let station = station[0]["id"].as_str().unwrap();
        assert_eq!(
            scan_add_anchor(&trip, "map", "book/p1.png", 1.0, 1.0, station),
            "ok"
        );
        let trips: Vec<serde_json::Value> = serde_json::from_str(&scan_page_trips()).unwrap();
        assert_eq!(trips[0]["path"], "book/p1.png");
        assert!(
            !trips[0]["trips"].as_array().unwrap().is_empty(),
            "its trips follow the station it is matched to"
        );
        assert_eq!(scan_kept_pages(), r#"["book/p1.png"]"#);
        assert_eq!(scan_hidden(), "[]");
        assert_eq!(
            scan_set_hidden(r#"["book/p1.png","book/p2.png"]"#, true),
            "ok"
        );
        assert_eq!(scan_hidden(), r#"["book/p1.png","book/p2.png"]"#);
        assert!(
            scan_page_trips().contains("book/p1.png"),
            "the page keeps its matches"
        );
        assert!(!undo("map"), "not the map's edit");
        assert!(undo("scans"));
        assert_eq!(scan_hidden(), "[]", "both pages come back with one undo");
        assert!(redo("scans"));
        assert_eq!(scan_set_hidden(r#"["book/p1.png"]"#, false), "ok");
        assert_eq!(scan_hidden(), r#"["book/p2.png"]"#);
        assert!(scan_set_hidden("nope", true).starts_with("error"));
        assert_eq!(scan_set_folders_off(r#"["book"]"#, true), "ok");
        assert_eq!(scan_folders_off(), r#"["book"]"#);
        assert_eq!(scan_set_folders_off(r#"["book"]"#, false), "ok");
        assert_eq!(scan_folders_off(), "[]");
        assert!(scan_set_folders_off("nope", true).starts_with("error"));
        assert!(scan_set_hidden(r#"["../x.png"]"#, true).starts_with("error"));
    }

    #[test]
    fn erase_lines_removes_and_ignores_what_it_cannot_erase() {
        open_demo(CAVE);
        add_map_line("wall", "[[0,5],[3,5],[6,5]]", "", false, true, "", "");
        let id = map_wall_list()[0]["id"].as_str().unwrap().to_string();
        let none = erase_lines("map", "", true, r#"{"remove":[],"edits":[],"adds":[]}"#);
        assert_eq!(none, r#"{"cut":0,"ok":true,"removed":0}"#);
        assert_eq!(map_wall_list().len(), 1);
        let plan = serde_json::json!({"remove": [id, "nonsense"]}).to_string();
        // Not drawn in the profile view: ignored.
        let r: serde_json::Value =
            serde_json::from_str(&erase_lines("profile", "", true, &plan)).unwrap();
        assert_eq!(r["removed"], 0);
        assert_eq!(map_wall_list().len(), 1);
        let r: serde_json::Value =
            serde_json::from_str(&erase_lines("map", "", true, &plan)).unwrap();
        assert_eq!(r["removed"], 1);
        assert!(map_wall_list().is_empty());
        assert!(undo("map"));
        assert_eq!(map_wall_list().len(), 1);
    }

    #[test]
    fn erase_lines_leaves_a_locked_layers_lines_alone() {
        open_demo(CAVE);
        add_map_line("wall", "[[0,5],[3,5],[6,5]]", "", false, true, "", "");
        let id = map_wall_list()[0]["id"].as_str().unwrap().to_string();
        let wall = cave_layers::default_layer_id("wall").to_string();
        assert_eq!(crate::layers::layer_set(&wall, "lock", "1"), "ok");
        let plan =
            serde_json::json!({"remove": [id], "edits": [{"id": id, "points": [[0,5],[1,5]]}],
            "adds": [{"from": id, "points": [[4,5],[6,5]]}]})
            .to_string();
        let r: serde_json::Value =
            serde_json::from_str(&erase_lines("map", "", true, &plan)).unwrap();
        assert_eq!(
            (r["removed"].as_u64(), r["cut"].as_u64()),
            (Some(0), Some(0))
        );
        assert_eq!(
            map_wall_list().len(),
            1,
            "locked: nothing removed, cut or added"
        );
        assert_eq!(crate::layers::layer_set(&wall, "lock", "0"), "ok");
        let plan = serde_json::json!({"remove": [id]}).to_string();
        let r: serde_json::Value =
            serde_json::from_str(&erase_lines("map", "", true, &plan)).unwrap();
        assert_eq!(r["removed"], 1, "unlocked: erased");
    }

    const CAVE: &str = r#"{"unit":"m","name":"t","shots":[
        {"from":"A","to":"B","distance":10,"azimuth":0,"inclination":0,"left":1,"right":1},
        {"from":"B","to":"C","distance":8,"azimuth":90,"inclination":-5}]}"#;

    fn open_result(text: &str) -> serde_json::Value {
        serde_json::from_str(&open_dxf(text)).unwrap()
    }

    #[test]
    fn the_document_serial_changes_whenever_the_cave_is_replaced() {
        let a = doc_serial();
        open_demo(CAVE);
        let b = doc_serial();
        assert_ne!(a, b);
        assert_eq!(sync_load("[]"), "ok");
        let c = doc_serial();
        assert_ne!(b, c);
        assert_eq!(doc_serial(), c, "reading it changes nothing");
    }

    #[test]
    fn a_saved_dxf_opens_as_the_same_cave() {
        assert!(!open_demo(CAVE).starts_with("error"));
        let before = scene(false, "{}");
        let file = save_dxf(true);
        assert!(file.contains("SECTION"), "it is a DXF");
        assert!(open_demo(r#"{"unit":"m","name":"other","shots":[]}"#).contains("0 stations"));
        let r = open_result(&file);
        assert_eq!(r["ok"], true, "{r}");
        assert_eq!(scene(false, "{}"), before);
    }

    #[test]
    fn a_kept_caves_room_id_is_read_without_opening_it() {
        open_demo(CAVE);
        assert_eq!(room_id_of_native(&sync_snapshot()), "");
        assert_eq!(set_room_id("cave_0123456789abcdef01234567"), "ok");
        let kept = sync_snapshot();
        open_demo(CAVE);
        assert_eq!(room_id_of_native(&kept), "cave_0123456789abcdef01234567");
        assert_eq!(room_id(), "", "the open cave is untouched");
        assert_eq!(room_id_of_native("not a cave"), "");
    }

    #[test]
    fn a_bad_file_changes_nothing() {
        open_demo(CAVE);
        let before = scene(false, "{}");
        for junk in [
            "",
            "not a dxf at all",
            "0\nSECTION\n2\nENTITIES\n0\nENDSEC\n0\nEOF\n",
        ] {
            let r = open_result(junk);
            assert_eq!(r["ok"], false, "{junk:?}");
            assert!(!r["message"].as_str().unwrap().is_empty());
        }
        assert_eq!(scene(false, "{}"), before, "the open cave is untouched");
    }

    #[test]
    fn stations_and_sections_come_back_as_json() {
        // (Adding a sketch draws ids from the browser's random source, so it is tested in the
        // crates under it; here only the reading side.)
        open_demo(CAVE);
        let list: serde_json::Value =
            serde_json::from_str(&section_stations(false, true, "{}")).unwrap();
        let b = list
            .as_array()
            .unwrap()
            .iter()
            .find(|s| s["label"] == "B")
            .unwrap();
        let id = b["id"].as_str().unwrap().to_string();
        let sec: serde_json::Value =
            serde_json::from_str(&section_at(false, &id, true, "{}")).unwrap();
        assert_eq!(sec["label"], "B");
        assert!(sec["sketches"].as_array().unwrap().is_empty());
        assert_eq!(section_at(false, "nope", true, "{}"), "null");
        assert!(
            add_section_sketch("nope", "wall", "[[0,0],[1,1]]", "", false, false, "", "")
                .starts_with("error")
        );
        assert!(
            add_section_sketch(&id, "wall", "garbage", "", false, false, "", "")
                .starts_with("error")
        );
    }
}

/// A number that goes up whenever the open cave really changes (an edit, undo, or an op from
/// another device that was news). The app compares it with its value at the last open or save to
/// know whether anything is unsaved. Zero when no cave is open.
#[wasm_bindgen]
pub fn revision() -> f64 {
    DOC.with(|d| d.borrow().as_ref().map_or(0.0, |doc| doc.revision() as f64))
}

/// Local edits made since the last call, as JSON ops (`[]` when there are none). Includes undo
/// and redo. A sync layer sends these to the other devices.
#[wasm_bindgen]
pub fn sync_outbox() -> String {
    DOC.with(|d| {
        let ops = d
            .borrow_mut()
            .as_mut()
            .map(Document::take_outbox)
            .unwrap_or_default();
        serde_json::to_string(&ops).unwrap_or_else(|_| "[]".into())
    })
}

/// Applies ops made on another device. Returns how many changed anything it could apply; ones
/// that make no sense are skipped, never half-applied.
#[wasm_bindgen]
pub fn sync_apply(ops: &str) -> u32 {
    let Ok(ops) = serde_json::from_str::<Vec<cave_doc::Op>>(ops) else {
        return 0;
    };
    DOC.with(|d| {
        let mut slot = d.borrow_mut();
        let Some(doc) = slot.as_mut() else {
            return 0;
        };
        ops.iter().filter(|op| doc.apply(op).is_ok()).count() as u32
    })
}

/// Puts the open cave back to an EARLIER version of itself, as one new edit: `target` (JSON ops) is that version, a room's
/// snapshot and the entries up to the point to go back to; `current` (JSON ops) is the room as it is now. The open cave is
/// first brought up to `current` (what the room already holds; safe to repeat), so the restore is worked out against the
/// cave as it really is, even when this copy has not heard of the latest edits yet and they are newer than anything here.
/// What the version had is then created or set back, and what was added since is removed (the drawing-wide settings, the
/// room id among them, are left alone). Nothing is forgotten: the restore is an edit like any other, so it goes to the room
/// and every device, the cave's whole history stays, and the restore can be undone on `scope`'s history. Returns
/// `ok:<number of changes>` or `error: ...`.
#[wasm_bindgen]
pub fn restore_to_ops(target: &str, current: &str, scope: &str) -> String {
    let (Ok(target_ops), Ok(current_ops)) = (
        serde_json::from_str::<Vec<cave_doc::Op>>(target),
        serde_json::from_str::<Vec<cave_doc::Op>>(current),
    ) else {
        return "error: unreadable version of the cave".into();
    };
    let mut version = Document::new(ActorId(1));
    if target_ops.iter().any(|op| version.apply(op).is_err()) {
        return "error: that version does not fit this version of CaveCAD".into();
    }
    DOC.with(|d| {
        let mut slot = d.borrow_mut();
        let Some(doc) = slot.as_mut() else {
            return "error: no cave is open".into();
        };
        if current_ops.iter().any(|op| doc.apply(op).is_err()) {
            return "error: the room's cave does not fit this version of CaveCAD".into();
        }
        let actions = doc.actions_to_reach(&version);
        let n = actions.len();
        if n == 0 {
            return "ok:0".into();
        }
        match doc.edit(actions) {
            Ok(edit) => {
                record_edit(scope, &edit);
                tracing::info!(source = "edit", "restored an earlier version ({n} changes)");
                format!("ok:{n}")
            }
            Err(e) => format!("error: {e:?}"),
        }
    })
}

/// A plan picture of a cave version, without opening it: `ops` (JSON) are that version. Everything in the survey and the
/// drawing as flat numbers, in metres (east, north): `legs` `[x1,y1,x2,y2]`, `walls` and `lines` (each `[x,y,x,y,...]`, a
/// drawn line also with its `kind`), `stations` `[x,y]`, and the `bounds` `[minx,miny,maxx,maxy]` (null when empty).
/// The open cave is not touched.
#[wasm_bindgen]
pub fn preview_of_ops(ops: &str) -> String {
    let Ok(ops) = serde_json::from_str::<Vec<cave_doc::Op>>(ops) else {
        return "null".into();
    };
    let mut doc = Document::new(ActorId(1));
    if ops.iter().any(|op| doc.apply(op).is_err()) {
        return "null".into();
    }
    let scene = cave_scene::build(&doc, false);
    let flat = |pts: &[[f64; 3]]| -> Vec<f64> { pts.iter().flat_map(|p| [p[0], p[1]]).collect() };
    let lines = cave_scene::map_lines_3d(&doc, false);
    let mut xs: Vec<f64> = Vec::new();
    let mut ys: Vec<f64> = Vec::new();
    let mut note = |x: f64, y: f64| {
        xs.push(x);
        ys.push(y);
    };
    for s in &scene.stations {
        note(s.at[0], s.at[1]);
    }
    for w in &scene.walls {
        for p in w {
            note(p[0], p[1]);
        }
    }
    for l in &lines {
        for p in &l.points {
            note(p[0], p[1]);
        }
    }
    let bounds = (!xs.is_empty()).then(|| {
        let fold = |v: &[f64], f: fn(f64, f64) -> f64, init: f64| v.iter().copied().fold(init, f);
        [
            fold(&xs, f64::min, f64::INFINITY),
            fold(&ys, f64::min, f64::INFINITY),
            fold(&xs, f64::max, f64::NEG_INFINITY),
            fold(&ys, f64::max, f64::NEG_INFINITY),
        ]
    });
    serde_json::json!({
        "legs": scene.legs.iter().map(|l| [l.from[0], l.from[1], l.to[0], l.to[1]]).collect::<Vec<_>>(),
        "walls": scene.walls.iter().map(|w| flat(w)).collect::<Vec<_>>(),
        "lines": lines.iter().map(|l| serde_json::json!({"kind": l.kind, "pts": flat(&l.points), "closed": l.closed})).collect::<Vec<_>>(),
        "stations": scene.stations.iter().map(|s| [s.at[0], s.at[1]]).collect::<Vec<_>>(),
        "bounds": bounds,
    })
    .to_string()
}

/// The whole open cave as JSON ops, to hand to a device that is joining.
#[wasm_bindgen]
pub fn sync_snapshot() -> String {
    DOC.with(|d| {
        let ops = d
            .borrow()
            .as_ref()
            .map(Document::snapshot)
            .unwrap_or_default();
        serde_json::to_string(&ops).unwrap_or_else(|_| "[]".into())
    })
}

/// Replaces the open cave with one rebuilt from a snapshot (or a room's whole log). Returns
/// `ok` or `error: ...`; on an error the open cave is left alone.
#[wasm_bindgen]
pub fn sync_load(ops: &str) -> String {
    let Ok(ops) = serde_json::from_str::<Vec<cave_doc::Op>>(ops) else {
        return "error: unreadable cave from the room".into();
    };
    let mut doc = Document::new(ActorId(1));
    for op in &ops {
        if doc.apply(op).is_err() {
            return "error: the room's cave does not fit this version of CaveCAD".into();
        }
    }
    install(doc);
    "ok".into()
}

// ---- The cave file (op log in SQLite; the browser runs SQLite, the rows are made here) ----------------

/// The schema of a cave file, for the browser's SQLite.
#[wasm_bindgen]
pub fn oplog_schema() -> String {
    cave_oplog::SCHEMA_SQL.to_string()
}

/// The version of the cave file layout this build writes and reads.
#[wasm_bindgen]
pub fn oplog_format_version() -> u32 {
    cave_oplog::FORMAT_VERSION
}

/// A SQLite database as the `.cavecad` container, compressed (see `cave_oplog::container`).
#[wasm_bindgen]
pub fn oplog_pack(sqlite: &[u8]) -> Vec<u8> {
    cave_oplog::container::pack(sqlite, cave_oplog::container::Codec::Deflate)
}

/// The database inside a `.cavecad` (a container, or a bare database). Throws with the reason when it is damaged,
/// too new or not a cave file.
#[wasm_bindgen]
pub fn oplog_unpack(bytes: &[u8]) -> Result<Vec<u8>, JsError> {
    cave_oplog::container::unpack(bytes)
        .map(|d| d.into_owned())
        .map_err(|e| JsError::new(&e.to_string()))
}

/// What a cave file's self-repair trailer says about it (`cave_oplog::container::health`): `unguarded` (it has none),
/// `sound`, `mended:<blocks rebuilt>` (it reads whole; write it again with `oplog_heal`) or `beyond:<blocks damaged>`.
#[wasm_bindgen]
pub fn oplog_health(bytes: &[u8]) -> String {
    use cave_oplog::container::Health;
    match cave_oplog::container::health(bytes) {
        Health::Unguarded => "unguarded".into(),
        Health::Sound => "sound".into(),
        Health::Mended(n) => format!("mended:{n}"),
        Health::Beyond(n) => format!("beyond:{n}"),
    }
}

/// The cave file whole again, to write back in its place, when its self-repair trailer rebuilt damaged parts (or was
/// itself damaged). Empty when there is nothing to do or nothing that can be done.
#[wasm_bindgen]
pub fn oplog_heal(bytes: &[u8]) -> Vec<u8> {
    cave_oplog::container::heal(bytes).unwrap_or_default()
}

/// Says who is editing, for the cave file's history: the person's backend id (a UUID; a guest keeps theirs), whether they
/// are a `member` or a `guest`, the name to show, the name a guest typed (kept for when the guest is invited), the member
/// account id once there is one, the device's label, and the guest id this device used before signing in.
#[wasm_bindgen]
pub fn set_identity(
    user_id: &str,
    kind: &str,
    name: &str,
    guest_name: &str,
    member_id: &str,
    device: &str,
    guest_id: &str,
) {
    filelog::set_identity(filelog::Identity {
        guest_id: guest_id.into(),
        user_id: user_id.into(),
        kind: kind.into(),
        name: name.into(),
        guest_name: guest_name.into(),
        member_id: member_id.into(),
        device: device.into(),
    });
}

/// Writes everything done since last time into the open cave's log and returns the cave file's tables as JSON (the
/// image the app stores in SQL). `now` is milliseconds since 1970, kept for display only. `error: ...` on failure.
#[wasm_bindgen]
pub fn file_image(cave_id: &str, name: &str, generator: &str, now: f64) -> String {
    DOC.with(|d| {
        let mut slot = d.borrow_mut();
        let Some(doc) = slot.as_mut() else {
            return "error: no cave is open".into();
        };
        filelog::image(doc, cave_id, name, generator, now as i64)
            .unwrap_or_else(|e| format!("error: {e}"))
    })
}

/// Opens a cave from the tables of a cave file (the image). Returns JSON
/// `{"ok":true,"readOnly":null or a sentence,"warnings":[sentences]}`, or `error: ...` (the open cave is left alone).
#[wasm_bindgen]
pub fn sync_load_image(image: &str) -> String {
    let store = match cave_oplog::MemoryOpStore::from_image(image) {
        Ok(s) => s,
        Err(e) => return format!("error: {e}"),
    };
    let levels = match filelog::block_on(cave_oplog::check_levels(&store)) {
        Ok(l) => l,
        Err(e) => return format!("error: {e}"),
    };
    let (mut doc, report) = match filelog::block_on(cave_oplog::load_report(&store, ActorId(1))) {
        Ok(r) => r,
        Err(e) => return format!("error: {e}"),
    };
    doc.set_actor(random_actor());
    doc.take_outbox();
    filelog::adopt(&mut doc, store);
    DOC.with(|d| *d.borrow_mut() = Some(doc));
    DOC_SERIAL.with(|s| s.set(s.get().wrapping_add(1)));
    HISTORY.with(|h| h.borrow_mut().clear());
    serde_json::json!({"ok": true, "readOnly": levels.read_only, "warnings": report.warnings})
        .to_string()
}

/// The open cave's id as its file records it (`meta.cave_id`): empty for a cave that has never been written to a file (a
/// new cave, an imported survey). Two files are copies of one cave only when their ids are equal.
#[wasm_bindgen]
pub fn file_cave_id() -> String {
    filelog::cave_id()
}

/// Merges another copy of the same cave (the tables of a stored file) into the open one: what the other copy has and this one
/// lacks is added and applied, so two tabs (or a tab and an earlier session) never lose each other's edits. A copy of a
/// different cave (another `cave_id`, or an open cave that has none yet) is refused and nothing changes. Returns
/// `ok:<how many ops were new>` or `error: ...`.
#[wasm_bindgen]
pub fn merge_image(image: &str) -> String {
    DOC.with(|d| {
        let mut slot = d.borrow_mut();
        let Some(doc) = slot.as_mut() else {
            return "error: no cave is open".into();
        };
        match filelog::merge(doc, image) {
            Ok(n) => format!("ok:{n}"),
            Err(e) => format!("error: {e}"),
        }
    })
}

/// What the open cave holds that a person should look at after a merge (`cave_doc::validate`), as a JSON array:
/// `{"kind":"duplicateLabel","label","stations":[ids]}`, `{"kind":"danglingReference","entity","entityKind","field",
/// "target"}`, `{"kind":"missingRequired","entity","entityKind","field"}` (ids as text, kinds and fields by their Rust
/// names). `[]` with no cave open.
#[wasm_bindgen]
pub fn check_issues() -> String {
    DOC.with(|d| {
        let slot = d.borrow();
        let Some(doc) = slot.as_ref() else {
            return "[]".into();
        };
        let kind_of = |id: cave_id::Id| {
            doc.entity(id)
                .map(|e| format!("{:?}", e.kind()))
                .unwrap_or_default()
        };
        let out: Vec<serde_json::Value> = cave_doc::validate(doc)
            .into_iter()
            .map(|issue| match issue {
                cave_doc::Issue::DuplicateLabel { label, stations } => serde_json::json!({
                    "kind": "duplicateLabel",
                    "label": label,
                    "stations": stations.iter().map(|s| s.to_string()).collect::<Vec<_>>(),
                }),
                cave_doc::Issue::DanglingReference {
                    entity,
                    field,
                    target,
                } => serde_json::json!({
                    "kind": "danglingReference",
                    "entity": entity.to_string(),
                    "entityKind": kind_of(entity),
                    "field": format!("{field:?}"),
                    "target": target.to_string(),
                }),
                cave_doc::Issue::MissingRequired { entity, field } => serde_json::json!({
                    "kind": "missingRequired",
                    "entity": entity.to_string(),
                    "entityKind": kind_of(entity),
                    "field": format!("{field:?}"),
                }),
            })
            .collect();
        serde_json::Value::Array(out).to_string()
    })
}
/// Merges a sync file's cave (its file's tables) into the open one, as `merge_image`, and says what came in: JSON
/// `{"added":n,"touched":[{"id","kind","change","name"}]}`, one entry per object the applied ops touched, in the order
/// first touched. `change` is `new` (created), `removed`, or `changed`; `name` is a station's label or a trip's name as
/// the cave has it now, else ''. Derived from the ops alone: nothing is stored. `error: ...` as `merge_image`.
#[wasm_bindgen]
pub fn merge_image_report(image: &str) -> String {
    DOC.with(|d| {
        let mut slot = d.borrow_mut();
        let Some(doc) = slot.as_mut() else {
            return "error: no cave is open".into();
        };
        match filelog::merge_report(doc, image) {
            Ok((added, ops)) => {
                serde_json::json!({"added": added, "touched": touched_by(doc, &ops)}).to_string()
            }
            Err(e) => format!("error: {e}"),
        }
    })
}

/// What a list of applied ops touched, one entry per object in the order first touched (see `merge_image_report`). A
/// create or remove says more than a change, so it wins.
fn touched_by(doc: &cave_doc::Document, ops: &[cave_doc::Op]) -> Vec<serde_json::Value> {
    use cave_doc::{Action, Field, Kind};
    let mut order: Vec<cave_id::Id> = Vec::new();
    let mut seen: std::collections::HashMap<cave_id::Id, (Kind, &'static str)> =
        std::collections::HashMap::new();
    for op in ops {
        let (id, kind, change) = match &op.action {
            Action::Create { id, kind } => (*id, *kind, "new"),
            Action::Remove { id, kind } => (*id, *kind, "removed"),
            Action::Set { id, field, .. } => (*id, field.kind(), "changed"),
        };
        match seen.get_mut(&id) {
            None => {
                order.push(id);
                seen.insert(id, (kind, change));
            }
            Some(was) if change != "changed" => was.1 = change,
            Some(_) => {}
        }
    }
    order
        .into_iter()
        .map(|id| {
            let (kind, change) = seen[&id];
            let name = doc
                .entity(id)
                .map(|e| match kind {
                    Kind::Station => e.text(Field::StationLabel),
                    Kind::Trip => e.text(Field::TripName),
                    _ => String::new(),
                })
                .unwrap_or_default();
            serde_json::json!({"id": id.to_string(), "kind": format!("{kind:?}"), "change": change, "name": name})
        })
        .collect()
}

/// What bringing the cave in `image` into the open cave would do, with the ties given (JSON `[{"theirs","yours"}]`) and
/// the prefix for clashing names (JSON string: `""` keeps both names; an empty argument means the offered prefix). JSON of
/// `cave_fold::Preview`, or `error: ...`. Changes nothing.
#[wasm_bindgen]
pub fn bring_in_preview(image: &str, ties: &str, prefix: &str) -> String {
    let ties: Vec<cave_fold::Tie> =
        match serde_json::from_str(if ties.trim().is_empty() { "[]" } else { ties }) {
            Ok(t) => t,
            Err(e) => return format!("error: bad ties: {e}"),
        };
    let prefix: Option<String> = if prefix.trim().is_empty() {
        None
    } else {
        match serde_json::from_str(prefix) {
            Ok(p) => p,
            Err(e) => return format!("error: bad prefix: {e}"),
        }
    };
    DOC.with(|d| {
        let slot = d.borrow();
        let Some(doc) = slot.as_ref() else {
            return "error: no cave is open".into();
        };
        match fold::preview(doc, image, &ties, prefix.as_deref()) {
            Ok(p) => serde_json::to_string(&p).unwrap_or_else(|e| format!("error: {e}")),
            Err(e) => format!("error: {e}"),
        }
    })
}

/// Runs a bring-in door on the open cave: JSON `{"added":n,"touched":[...]}` as `merge_image_report`, with
/// `"problem": why` when their changes came in but the bring-in's own step could not be recorded; or `error: ...` when
/// nothing changed.
fn bring_in_door(
    run: impl FnOnce(&mut cave_doc::Document) -> Result<fold::Brought, String>,
) -> String {
    DOC.with(|d| {
        let mut slot = d.borrow_mut();
        let Some(doc) = slot.as_mut() else {
            return "error: no cave is open".into();
        };
        match run(doc) {
            Ok((added, ops, problem)) => {
                let mut out = serde_json::json!({"added": added, "touched": touched_by(doc, &ops)});
                if let Some(p) = problem {
                    out["problem"] = p.into();
                }
                out.to_string()
            }
            Err(e) => format!("error: {e}"),
        }
    })
}

/// Brings the cave in `image` into the open cave with the person's choices (JSON `cave_fold::Choices`): all their
/// changes, then one step "Bring in <their name>" that no panel undoes. JSON `{"added","touched"}` as
/// `merge_image_report`, or `error: ...` (a copy of this very cave, or a cave that needs a tie and has none).
#[wasm_bindgen]
pub fn bring_in(image: &str, choices: &str) -> String {
    let choices: cave_fold::Choices = match serde_json::from_str(choices) {
        Ok(c) => c,
        Err(e) => return format!("error: bad choices: {e}"),
    };
    bring_in_door(|doc| fold::bring_in(doc, image, &choices))
}

/// Brings a later file of a cave already brought in into the open cave: their new changes, then the renames and ties
/// they call for (when any). JSON `{"added","touched"}` as `merge_image_report`, or `error: ...`.
#[wasm_bindgen]
pub fn bring_in_again(image: &str) -> String {
    bring_in_door(|doc| fold::bring_in_again(doc, image))
}

/// The ids of the caves the cave in `image` holds (its bring-in records), as a JSON array of strings, without opening
/// it. `[]` when the image is unreadable.
#[wasm_bindgen]
pub fn fold_ids_of_image(image: &str) -> String {
    let ids = fold::fold_ids_of_image(image).unwrap_or_default();
    serde_json::to_string(&ids).unwrap_or_else(|_| "[]".into())
}

/// Whether the open cave holds every change of the cave in `image` (every op hash of it is in the open cave's log).
/// False when the image is unreadable.
#[wasm_bindgen]
pub fn holds_all_of_image(image: &str) -> bool {
    fold::holds_all_of_image(image).unwrap_or(false)
}

/// The ops a cave file's image holds that this version can read, as the JSON array `sync_snapshot` gives (for the shelf's
/// summaries and the server). `error: ...` when the image is unreadable.
#[wasm_bindgen]
pub fn oplog_image_ops(image: &str) -> String {
    let store = match cave_oplog::MemoryOpStore::from_image(image) {
        Ok(s) => s,
        Err(e) => return format!("error: {e}"),
    };
    match filelog::block_on(cave_oplog::ops_of(&store)) {
        Ok(ops) => cave_oplog::ops_to_json(&ops),
        Err(e) => format!("error: {e}"),
    }
}

/// Checks an image: every op's hash against its content, every checkpoint against the ops. JSON
/// `{"rows":n,"bad":[[n,why]],"badCheckpoints":[n]}`, or `error: ...`.
#[wasm_bindgen]
pub fn oplog_verify_image(image: &str) -> String {
    let store = match cave_oplog::MemoryOpStore::from_image(image) {
        Ok(s) => s,
        Err(e) => return format!("error: {e}"),
    };
    match filelog::block_on(cave_oplog::verify(&store)) {
        Ok(r) => serde_json::json!({"rows": r.rows, "bad": r.bad_rows, "badCheckpoints": r.bad_checkpoints}).to_string(),
        Err(e) => format!("error: {e}"),
    }
}

/// Rebuilds a cave file's tables from damaged ones (`cave_oplog::recover`). `keep` is `readable` (every change whose own
/// hash still matches, the most that can be saved) or `last-good` (the cave as it was at the newest checkpoint the file
/// can still vouch for). The damaged image is not changed and nothing is opened: the answer is JSON
/// `{"image": the new tables, "kept": n, "damaged": n, "missing": n, "after": n, "upTo": n or null, "vouched": bool, "snapshotLost": bool}`
/// for the app to open as a new cave, or `error: ...`. `now` is milliseconds since 1970, for display only.
#[wasm_bindgen]
pub fn recover_image(image: &str, keep: &str, now: f64) -> String {
    let keep = match keep {
        "readable" => cave_oplog::Keep::Readable,
        "last-good" => cave_oplog::Keep::LastGood,
        other => return format!("error: unknown way to recover ({other})"),
    };
    let from = match cave_oplog::MemoryOpStore::from_image(image) {
        Ok(s) => s,
        Err(e) => return format!("error: {e}"),
    };
    let into = cave_oplog::MemoryOpStore::new();
    let ctx = cave_oplog::AppendCtx {
        recorded_at: Some(now as i64),
    };
    match filelog::block_on(cave_oplog::recover(&from, &into, keep, &ctx)) {
        Ok(r) => serde_json::json!({
            "image": into.to_image(),
            "kept": r.kept,
            "damaged": r.damaged.len(),
            "after": r.after,
            "upTo": r.up_to,
            "vouched": r.vouched,
            "snapshotLost": r.snapshot_lost,
            "missing": r.missing,
        })
        .to_string(),
        Err(e) => format!("error: {e}"),
    }
}

/// A plan of a damaged cave for the Cave Shelf: the survey as far as the file's tables (`image`) can still be read, with
/// what the damaged changes belonged to marked on it, and what the sound changes made after the damage belonged to (what
/// going back to before the damage gives up). JSON of `cave_scene::DamagePlan` plus `"damagedCount"`, `"afterCount"`,
/// `"readable"` (changes that can be recovered), `"missingCount"` (changes the file no longer has) and `"missing"`
/// (true when changes are gone from the file altogether, which no plan can place), or `error: ...`.
#[wasm_bindgen]
pub fn damage_plan(image: &str) -> String {
    let from = match cave_oplog::MemoryOpStore::from_image(image) {
        Ok(s) => s,
        Err(e) => return format!("error: {e}"),
    };
    let ctx = cave_oplog::AppendCtx::default();
    // the cave as far as it can be read, and where the damage starts
    let readable = cave_oplog::MemoryOpStore::new();
    let back = cave_oplog::MemoryOpStore::new();
    let (all, cut) = match (
        filelog::block_on(cave_oplog::recover(
            &from,
            &readable,
            cave_oplog::Keep::Readable,
            &ctx,
        )),
        filelog::block_on(cave_oplog::recover(
            &from,
            &back,
            cave_oplog::Keep::LastGood,
            &ctx,
        )),
    ) {
        (Ok(a), Ok(b)) => (a, b),
        (Err(e), _) | (_, Err(e)) => return format!("error: {e}"),
    };
    let doc = match filelog::block_on(cave_oplog::load_document(&readable, ActorId(1))) {
        Ok(d) => d,
        Err(e) => return format!("error: {e}"),
    };
    let ids =
        |v: &[String]| -> Vec<cave_id::Id> { v.iter().filter_map(|t| t.parse().ok()).collect() };
    let plan = cave_scene::damage_plan(&doc, &ids(&all.damaged_targets), &ids(&cut.after_targets));
    let mut out = serde_json::to_value(&plan).unwrap_or_default();
    out["damagedCount"] = all.damaged.len().into();
    out["afterCount"] = cut.after.into();
    // how much of the cave can be recovered, and how many changes the file no longer has at all
    out["readable"] = all.kept.into();
    out["missingCount"] = all.missing.into();
    // changes gone altogether: the rollback point is short of the rows, yet no row is damaged before it
    out["missing"] = (cut.after > 0 && all.damaged.is_empty()).into();
    out.to_string()
}

// ---- Repairing a recovered cave (cave_oplog::bench) ----
//
// A cave recovered with "keep everything readable" carries its damaged changes set aside. These doors are the repair
// bench for the open cave: the damaged stretch of its log step by step, repairs staged apart from the cave, the cave
// previewed at a step, and everything put back at once. Only `repair_put_back` changes the cave.

fn or_error<T: ToString>(r: Result<T, String>) -> String {
    match r {
        Ok(v) => v.to_string(),
        Err(e) => format!("error: {e}"),
    }
}

/// The damaged stretch of the open cave's log, step by step (JSON of `cave_oplog::bench::Section`), or `error: ...`.
#[wasm_bindgen]
pub fn repair_section() -> String {
    DOC.with(|d| match d.borrow().as_ref() {
        Some(doc) => or_error(filelog::repair_section(doc)),
        None => "error: no cave is open".into(),
    })
}

/// Tries to find the open damaged changes again from their hashes (`work` is about how many bytes may be hashed; 0 for
/// the default) and stages the ones found. `ok:<how many>` or `error: ...`.
#[wasm_bindgen]
pub fn repair_try_hash(work: f64) -> String {
    let work = if work > 0.0 {
        work as u64
    } else {
        cave_oplog::repair::DEFAULT_WORK
    };
    or_error(filelog::repair_try_hash(work).map(|n| format!("ok:{n}")))
}

/// Stages what another copy of this cave (the tables of a file, as read or salvaged) can give back: damaged changes and
/// ones that went missing. `source` says where the copy is from, for the person. `ok:<how many>` or `error: ...` (a copy
/// of a different cave is refused).
#[wasm_bindgen]
pub fn repair_from_copy(image: &str, source: &str) -> String {
    or_error(filelog::repair_from_copy(image, source).map(|n| format!("ok:{n}")))
}

/// Stages what the server's history of this cave (JSON ops, which carry no hashes) can give back. `ok:<how many>` or
/// `error: ...`.
#[wasm_bindgen]
pub fn repair_from_ops(ops: &str, source: &str) -> String {
    or_error(filelog::repair_from_ops(ops, source).map(|n| format!("ok:{n}")))
}

/// One action on a damaged change (`key` is its `actor:clock` from `repair_section`): `accept` it as it reads, `retype`
/// its value as `text`, `leave-out` for good, or `unstage` what is staged for it. `ok` or `error: ...`.
#[wasm_bindgen]
pub fn repair_act(action: &str, key: &str, text: &str) -> String {
    or_error(filelog::repair_act(action, key, text).map(|()| "ok"))
}

/// How many damaged changes the open cave still has set aside with nothing put back for them (0 for an ordinary cave).
#[wasm_bindgen]
pub fn repair_open() -> u32 {
    filelog::repair_open() as u32
}

/// Takes everything off the repair bench (nothing was applied, so nothing changes).
#[wasm_bindgen]
pub fn repair_clear() {
    filelog::repair_clear();
}

/// A plan of the cave as it was at a step of the section: every change up to clock `until` (as text), with what is
/// staged counted in. `marked` and `also` are JSON arrays of object ids to mark on it (the step's damaged or repaired
/// changes, and its sound ones). JSON of `cave_scene::DamagePlan` (`damaged` holds `marked`, `after` holds `also`), or
/// `error: ...`.
#[wasm_bindgen]
pub fn repair_plan(until: &str, marked: &str, also: &str) -> String {
    let Ok(clock) = until.parse::<u64>() else {
        return "error: no such step".into();
    };
    let ids = |json: &str| -> Vec<cave_id::Id> {
        serde_json::from_str::<Vec<String>>(json)
            .unwrap_or_default()
            .iter()
            .filter_map(|t| t.parse().ok())
            .collect()
    };
    match filelog::repair_doc_at(clock) {
        Ok(doc) => serde_json::to_string(&cave_scene::damage_plan(&doc, &ids(marked), &ids(also)))
            .unwrap_or_else(|e| format!("error: {e}")),
        Err(e) => format!("error: {e}"),
    }
}

/// Puts everything staged back into the open cave: restored and accepted changes go into its log where they belonged, a
/// retyped value is made as a new edit. JSON `{"restored":n,"accepted":n,"retyped":n,"left_out":n}` or `error: ...`.
#[wasm_bindgen]
pub fn repair_put_back(now: f64) -> String {
    DOC.with(|d| match d.borrow_mut().as_mut() {
        Some(doc) => or_error(filelog::repair_put_back(doc, now as i64)),
        None => "error: no cave is open".into(),
    })
}

// ---- Survey Notebook ------------------------------------------------------------------------

fn parse_id(id: &str) -> Option<cave_id::Id> {
    id.parse().ok()
}

/// The trips, for the notebook's page chooser (JSON array).
#[wasm_bindgen]
pub fn notebook_trips() -> String {
    DOC.with(|d| {
        let v = d
            .borrow()
            .as_ref()
            .map(cave_notebook::trips)
            .unwrap_or_default();
        serde_json::to_string(&v).unwrap_or_else(|_| "[]".into())
    })
}

/// One trip's notebook page (JSON), or `null` when there is no such trip.
#[wasm_bindgen]
pub fn notebook_page(trip: &str) -> String {
    DOC.with(|d| {
        let p = parse_id(trip)
            .zip(d.borrow().as_ref())
            .and_then(|(t, doc)| cave_notebook::page(doc, t));
        serde_json::to_string(&p).unwrap_or_else(|_| "null".into())
    })
}

/// Sets one reading of a shot. `which` is `distance`, `az_fs`, `az_bs`, `inc_fs` or `inc_bs`;
/// `value` is metres or degrees (compass cells are magnetic), empty for not measured.
#[wasm_bindgen]
pub fn notebook_set_reading(shot: &str, which: &str, value: &str) -> String {
    use cave_notebook::Reading;
    let which = match which {
        "distance" => Reading::Distance,
        "az_fs" => Reading::AzimuthFs,
        "az_bs" => Reading::AzimuthBs,
        "inc_fs" => Reading::InclinationFs,
        "inc_bs" => Reading::InclinationBs,
        _ => return "error: unknown reading".into(),
    };
    let value = if value.trim().is_empty() {
        None
    } else {
        match value.trim().parse::<f64>() {
            Ok(v) => Some(v),
            Err(_) => return "error: not a number".into(),
        }
    };
    let Some(shot) = parse_id(shot) else {
        return "error: no such shot".into();
    };
    scoped_edit("notebook", |doc| {
        cave_notebook::set_reading(doc, shot, which, value)
    })
}

/// Sets the dimensions beside a station line: `target` is the arriving shot or the station;
/// `walls` is JSON as for `set_station_walls`.
#[wasm_bindgen]
pub fn notebook_set_walls(target: &str, walls: &str) -> String {
    #[derive(serde::Deserialize)]
    struct W {
        left: Option<f64>,
        right: Option<f64>,
        up: Option<f64>,
        down: Option<f64>,
        #[serde(default)]
        left_open: bool,
        #[serde(default)]
        right_open: bool,
        #[serde(default)]
        up_open: bool,
        #[serde(default)]
        down_open: bool,
        #[serde(default)]
        left_near: Option<f64>,
        #[serde(default)]
        right_near: Option<f64>,
        #[serde(default)]
        up_near: Option<f64>,
        #[serde(default)]
        down_near: Option<f64>,
    }
    let (Some(target), Ok(w)) = (parse_id(target), serde_json::from_str::<W>(walls)) else {
        return "error: bad target or walls".into();
    };
    let walls = cave_draw::Walls {
        left: w.left,
        right: w.right,
        up: w.up,
        down: w.down,
        left_open: w.left_open,
        right_open: w.right_open,
        up_open: w.up_open,
        down_open: w.down_open,
        left_near: w.left_near,
        right_near: w.right_near,
        up_near: w.up_near,
        down_near: w.down_near,
    };
    scoped_edit("notebook", |doc| {
        cave_notebook::set_walls(doc, target, walls)
    })
}

/// Sets the note on a notebook line (`source` is the id the page gave for it).
#[wasm_bindgen]
pub fn notebook_set_note(source: &str, text: &str) -> String {
    let Some(source) = parse_id(source) else {
        return "error: no such note".into();
    };
    scoped_edit("notebook", |doc| {
        cave_notebook::set_notes(doc, source, text)
    })
}

/// Renames the open cave (the name its shelf card, window title and files carry). `ok` or `error: ...`.
#[wasm_bindgen]
pub fn set_cave_name(name: &str) -> String {
    scoped_edit("notebook", |doc| cave_notebook::set_cave_name(doc, name))
}

/// Sets a header field of a trip: `name`, `date`, `team` or `instruments`.
#[wasm_bindgen]
pub fn notebook_set_trip_field(trip: &str, field: &str, text: &str) -> String {
    use cave_notebook::TripField;
    let field = match field {
        "name" => TripField::Name,
        "date" => TripField::Date,
        "team" => TripField::Team,
        "instruments" => TripField::Instruments,
        _ => return "error: unknown field".into(),
    };
    let Some(trip) = parse_id(trip) else {
        return "error: no such trip".into();
    };
    scoped_edit("notebook", |doc| {
        cave_notebook::set_trip_field(doc, trip, field, text)
    })
}

/// Changes a trip's declination; every bearing in the trip turns by the difference.
#[wasm_bindgen]
pub fn notebook_set_declination(trip: &str, degrees: f64) -> String {
    let Some(trip) = parse_id(trip) else {
        return "error: no such trip".into();
    };
    scoped_edit("notebook", |doc| {
        cave_notebook::set_trip_declination(doc, trip, degrees)
    })
}

/// Adds a shot at the end of a trip's page; `to` is empty for a splay. Returns `ok` or `error: ...`.
#[wasm_bindgen]
pub fn notebook_add_shot(trip: &str, from: &str, to: &str, splay: bool) -> String {
    let Some(trip) = parse_id(trip) else {
        return "error: no such trip".into();
    };
    scoped_edit("notebook", |doc| {
        cave_notebook::add_shot(doc, &mut random_ids(), trip, from, to, splay).map(|r| r.1)
    })
}

/// Revises which stations a shot joins and whether it is a leg or a splay (an empty `to`): the phone's Previous shot.
#[wasm_bindgen]
pub fn notebook_revise_shot(shot: &str, from: &str, to: &str) -> String {
    let Some(shot) = parse_id(shot) else {
        return "error: no such shot".into();
    };
    scoped_edit("notebook", |doc| {
        cave_notebook::revise_shot(doc, &mut random_ids(), shot, from, to)
    })
}

/// Takes a shot off the page.
#[wasm_bindgen]
pub fn notebook_remove_shot(shot: &str) -> String {
    let Some(shot) = parse_id(shot) else {
        return "error: no such shot".into();
    };
    scoped_edit("notebook", |doc| cave_notebook::remove_shot(doc, shot))
}

/// Renames a station.
#[wasm_bindgen]
pub fn notebook_rename_station(station: &str, name: &str) -> String {
    let Some(station) = parse_id(station) else {
        return "error: no such station".into();
    };
    scoped_edit("notebook", |doc| {
        cave_notebook::rename_station(doc, station, name)
    })
}

/// Starts a new trip. Returns its id, or `error: ...`.
#[wasm_bindgen]
pub fn notebook_new_trip(name: &str) -> String {
    let mut made = None;
    let r = scoped_edit("notebook", |doc| {
        cave_notebook::new_trip(doc, &mut random_ids(), name).map(|(id, a)| {
            made = Some(id);
            a
        })
    });
    match (r.as_str(), made) {
        ("ok", Some(id)) => id.to_string(),
        _ => r,
    }
}

/// Deletes a trip with its shots, the stations only it uses and everything drawn on them: one undo
/// step. Returns `ok` or `error: ...` (the last trip cannot go).
#[wasm_bindgen]
pub fn notebook_remove_trip(trip: &str) -> String {
    match parse_id(trip) {
        Some(id) => scoped_edit("notebook", |doc| cave_notebook::remove_trip(doc, id)),
        None => "error: not a trip id".into(),
    }
}

/// What deleting a trip would take, as JSON `{shots, stations, drawn}`, or `error: ...`.
#[wasm_bindgen]
pub fn notebook_trip_removal(trip: &str) -> String {
    let Some(id) = parse_id(trip) else {
        return "error: not a trip id".into();
    };
    DOC.with(|d| match d.borrow().as_ref() {
        Some(doc) => match cave_notebook::trip_removal(doc, id) {
            Ok(r) => format!(
                "{{\"shots\":{},\"stations\":{},\"drawn\":{}}}",
                r.shots, r.stations, r.drawn
            ),
            Err(e) => format!("error: {e:?}"),
        },
        None => "error: no cave is open".into(),
    })
}

/// One trip's settings and totals (JSON, crates/cave-notebook `TripDetail`), or `null` when there is no such trip.
#[wasm_bindgen]
pub fn trip_detail(trip: &str) -> String {
    DOC.with(|d| {
        let t = parse_id(trip)
            .zip(d.borrow().as_ref())
            .and_then(|(t, doc)| cave_notebook::trip_detail(doc, t));
        serde_json::to_string(&t).unwrap_or_else(|_| "null".into())
    })
}

// ---- Scans -----------------------------------------------------------------------------------

/// Every page with matches and the trips it goes with, as JSON `[{path, trips}]` (pages in path order,
/// trips in trip order): the trips of the stations its spots are matched to, worked out, never stored.
#[wasm_bindgen]
pub fn scan_page_trips() -> String {
    DOC.with(|d| {
        let v = d
            .borrow()
            .as_ref()
            .map(cave_scans::all_page_trips)
            .unwrap_or_default();
        serde_json::to_string(&v).unwrap_or_else(|_| "[]".into())
    })
}

/// The trip a page's matches, outlines and looks are kept on (or go to, for a page with none yet:
/// the first trip of `station` when one is named, else the cave's first trip). Empty in a cave with
/// no trips. Where they are kept, not which trips the page goes with.
#[wasm_bindgen]
pub fn scan_holder(path: &str, station: &str) -> String {
    DOC.with(|d| {
        d.borrow()
            .as_ref()
            .and_then(|doc| cave_scans::holder_for(doc, path, parse_id(station)))
            .map(|t| t.to_string())
            .unwrap_or_default()
    })
}

/// Every page the cave keeps something for (matches, an outline, a look, or an old link), as JSON
/// `[path]`: the pages that travel inside the cave file.
#[wasm_bindgen]
pub fn scan_kept_pages() -> String {
    DOC.with(|d| {
        let v = d
            .borrow()
            .as_ref()
            .map(cave_scans::kept_pages)
            .unwrap_or_default();
        serde_json::to_string(&v).unwrap_or_else(|_| "[]".into())
    })
}

/// The stations a view shows, with where each is in that view's own frame (`map`: east, north;
/// `profile:<run>`: along the run, elevation; `section:<station id>`: the station at the origin).
fn view_positions(
    doc: &cave_doc::Document,
    view: &str,
    adjusted: bool,
) -> Vec<(cave_id::Id, String, (f64, f64))> {
    if let Some(run) = view.strip_prefix("profile:") {
        return cave_scene::profile_scan_room(doc, run, adjusted)
            .map(|room| {
                profiles::places(&room)
                    .filter_map(|(id, at)| {
                        Some((id, doc.entity(id)?.text(cave_doc::Field::StationLabel), at))
                    })
                    .collect()
            })
            .unwrap_or_default();
    }
    if let Some(station) = view.strip_prefix("section:") {
        return station
            .parse::<cave_id::Id>()
            .ok()
            .and_then(|id| {
                Some((
                    id,
                    doc.entity(id)?.text(cave_doc::Field::StationLabel),
                    (0.0, 0.0),
                ))
            })
            .into_iter()
            .collect();
    }
    cave_scene::build(doc, adjusted)
        .stations
        .iter()
        .filter_map(|s| Some((s.id.parse().ok()?, s.label.clone(), (s.at[0], s.at[1]))))
        .collect()
}

/// Where each scan placed in `view` sits now (JSON `[{trip, path, matrix, used, rms, mode, trim}]`),
/// from the stations' positions in that view (adjusted when asked).
#[wasm_bindgen]
pub fn scan_placements(view: &str, adjusted: bool) -> String {
    DOC.with(|d| {
        let slot = d.borrow();
        let Some(doc) = slot.as_ref() else {
            return "[]".into();
        };
        let positions: cave_scans::Positions = view_positions(doc, view, adjusted)
            .into_iter()
            .map(|(id, _, at)| (id, at))
            .collect();
        serde_json::to_string(&cave_scans::placements(doc, view, &positions))
            .unwrap_or_else(|_| "[]".into())
    })
}

/// Every scan placed in a Profile, with what it takes to stand it up in the cave: JSON `[{run, axes, scans}]`, one entry per
/// run that has any. `axes` is `profile_axes` of the run and `scans` what `scan_placements` gives for `profile:<run>`.
#[wasm_bindgen]
pub fn scan_profile_placements(adjusted: bool) -> String {
    #[derive(Serialize)]
    struct Out {
        run: String,
        axes: Vec<cave_scene::BandAxis>,
        scans: Vec<cave_scans::Placed>,
    }
    DOC.with(|d| {
        let slot = d.borrow();
        let Some(doc) = slot.as_ref() else {
            return "[]".into();
        };
        let v: Vec<Out> = cave_scans::profile_runs(doc)
            .into_iter()
            .filter_map(|run| {
                let axes = cave_scene::profile_axes_whole(doc, &run, adjusted)?;
                let positions: cave_scans::Positions = axes
                    .iter()
                    .filter_map(|a| Some((a.id.parse().ok()?, (a.s, a.z))))
                    .collect();
                let scans = cave_scans::placements(doc, &format!("profile:{run}"), &positions);
                (!scans.is_empty()).then_some(Out { run, axes, scans })
            })
            .collect();
        serde_json::to_string(&v).unwrap_or_else(|_| "[]".into())
    })
}

/// The stations a view shows, as JSON `[{id, label}]`: what a spot on a scan can be matched to there.
#[wasm_bindgen]
pub fn scan_view_stations(view: &str, adjusted: bool) -> String {
    #[derive(Serialize)]
    struct S {
        id: String,
        label: String,
    }
    DOC.with(|d| {
        let v: Vec<S> = d
            .borrow()
            .as_ref()
            .map(|doc| {
                view_positions(doc, view, adjusted)
                    .into_iter()
                    .map(|(id, label, _)| S {
                        id: id.to_string(),
                        label,
                    })
                    .collect()
            })
            .unwrap_or_default();
        serde_json::to_string(&v).unwrap_or_else(|_| "[]".into())
    })
}

/// A scan's matches on a trip in a view: JSON `{mode, drift, anchors: [{px, py, station, label, x, y}]}`,
/// or `null`. A match to a station has its `station` id and `label`; a match to a point has `x`, `y`.
#[wasm_bindgen]
pub fn scan_alignment(trip: &str, view: &str, path: &str) -> String {
    #[derive(Serialize)]
    struct A {
        px: f64,
        py: f64,
        station: String,
        label: String,
        x: Option<f64>,
        y: Option<f64>,
    }
    #[derive(Serialize)]
    struct Out {
        mode: cave_scans::FitMode,
        anchors: Vec<A>,
        /// How far the survey has bent under the scan since its matches were made or kept (metres), if known.
        drift: Option<f64>,
    }
    DOC.with(|d| {
        let slot = d.borrow();
        let out = parse_id(trip).zip(slot.as_ref()).and_then(|(t, doc)| {
            cave_scans::alignment(doc, t, view, path).map(|al| Out {
                drift: al.drift(&al.read_on(view, &raw_positions(doc, view))),
                mode: al.mode,
                anchors: al
                    .anchors
                    .iter()
                    .map(|a| match a.target {
                        cave_scans::Target::Station { id } => A {
                            px: a.px,
                            py: a.py,
                            station: id.to_string(),
                            label: doc
                                .entity(id)
                                .map(|e| e.text(cave_doc::Field::StationLabel))
                                .unwrap_or_default(),
                            x: None,
                            y: None,
                        },
                        cave_scans::Target::Point { x, y } => A {
                            px: a.px,
                            py: a.py,
                            station: String::new(),
                            label: String::new(),
                            x: Some(x),
                            y: Some(y),
                        },
                    })
                    .collect(),
            })
        });
        serde_json::to_string(&out).unwrap_or_else(|_| "null".into())
    })
}

/// Matches a spot on a scan (pixels from its top left) with what it is in `view`: a station id, or a
/// point written `x:y` (metres in the view's frame).
#[wasm_bindgen]
pub fn scan_add_anchor(
    trip: &str,
    view: &str,
    path: &str,
    px: f64,
    py: f64,
    target: &str,
) -> String {
    let Some(trip) = parse_id(trip) else {
        return "error: no such trip".into();
    };
    let target = match target.split_once(':') {
        Some((x, y)) => match (x.parse::<f64>(), y.parse::<f64>()) {
            (Ok(x), Ok(y)) => cave_scans::Target::Point { x, y },
            _ => return "error: not a point".into(),
        },
        None => match parse_id(target) {
            Some(id) => cave_scans::Target::Station { id },
            None => return "error: no such station".into(),
        },
    };
    scoped_edit("scans", |doc| {
        // a station match remembers where the station is now, as measured, so a later survey change shows
        let seen = match target {
            cave_scans::Target::Station { id } => raw_positions(doc, view).get(&id).copied(),
            cave_scans::Target::Point { .. } => None,
        };
        cave_scans::add_anchor(doc, trip, view, path, px, py, target, seen)
    })
}

/// Where each station is in `view` as measured (not adjusted): what a match remembers, and what its drift is
/// measured against, so adjusting the survey is not drift and editing a shot is.
fn raw_positions(doc: &cave_doc::Document, view: &str) -> cave_scans::Positions {
    view_positions(doc, view, false)
        .into_iter()
        .map(|(id, _, at)| (id, at))
        .collect()
}

/// Keeps a scan's matches as right against the survey as it is now (its drift starts again from zero).
#[wasm_bindgen]
pub fn scan_keep_matches(trip: &str, view: &str, path: &str) -> String {
    let Some(trip) = parse_id(trip) else {
        return "error: no such trip".into();
    };
    scoped_edit("scans", |doc| {
        let positions = raw_positions(doc, view);
        cave_scans::keep_matches(doc, trip, view, path, &positions)
    })
}

/// Takes away a scan's match (by its place in the list).
#[wasm_bindgen]
pub fn scan_remove_anchor(trip: &str, view: &str, path: &str, index: usize) -> String {
    let Some(trip) = parse_id(trip) else {
        return "error: no such trip".into();
    };
    scoped_edit("scans", |doc| {
        cave_scans::remove_anchor(doc, trip, view, path, index)
    })
}

/// Chooses how a scan's matches are fitted: `rigid`, `warp` (stretch and skew) or `rubber` (a rubber sheet).
#[wasm_bindgen]
pub fn scan_set_mode(trip: &str, view: &str, path: &str, mode: &str) -> String {
    let Some(trip) = parse_id(trip) else {
        return "error: no such trip".into();
    };
    let mode = match mode {
        "rigid" => cave_scans::FitMode::Rigid,
        "rubber" => cave_scans::FitMode::Rubber,
        _ => cave_scans::FitMode::Warp,
    };
    scoped_edit("scans", |doc| {
        cave_scans::set_mode(doc, trip, view, path, mode)
    })
}

/// The outline a scan is trimmed to on a trip in a view: JSON `[[px, py], ...]`, or `null`.
#[wasm_bindgen]
pub fn scan_trim(trip: &str, view: &str, path: &str) -> String {
    DOC.with(|d| {
        let out = parse_id(trip)
            .zip(d.borrow().as_ref())
            .and_then(|(t, doc)| cave_scans::trim(doc, t, view, path));
        serde_json::to_string(&out).unwrap_or_else(|_| "null".into())
    })
}

/// Trims a scan to an outline in a view (JSON `[[px, py], ...]`, scan pixels), thinned first so a
/// hand-traced loop stays within `tolerance` pixels of what was drawn. An empty outline takes the trim off.
#[wasm_bindgen]
pub fn scan_set_trim(trip: &str, view: &str, path: &str, outline: &str, tolerance: f64) -> String {
    let (Some(trip), Ok(points)) = (
        parse_id(trip),
        serde_json::from_str::<Vec<[f64; 2]>>(outline),
    ) else {
        return "error: bad trip or outline".into();
    };
    let want = (!points.is_empty()).then(|| cave_scans::simplify(&points, tolerance));
    scoped_edit("scans", |doc| {
        cave_scans::set_trim(doc, trip, view, path, want)
    })
}

/// How a scan is drawn on a trip in a view: JSON `{clean, strength, opacity}` (the defaults when nothing is set,
/// or for a trip that is not there).
#[wasm_bindgen]
pub fn scan_look(trip: &str, view: &str, path: &str) -> String {
    let Some(trip) = parse_id(trip) else {
        return serde_json::to_string(&cave_scans::Look::default()).unwrap_or_default();
    };
    DOC.with(|d| {
        let look = d
            .borrow()
            .as_ref()
            .map(|doc| cave_scans::look(doc, trip, view, path))
            .unwrap_or_default();
        serde_json::to_string(&look).unwrap_or_default()
    })
}

/// Sets how a scan is drawn on a trip in a view: "Clean paper" on or off, its strength (0 to 1) and the scan's
/// opacity (0.05 to 1). Kept in the cave, undone in the scans' own history. Returns `ok` or `error: ...`.
#[wasm_bindgen]
pub fn scan_set_look(
    trip: &str,
    view: &str,
    path: &str,
    clean: bool,
    strength: f64,
    opacity: f64,
) -> String {
    let Some(trip) = parse_id(trip) else {
        return "error: bad trip".into();
    };
    let want = cave_scans::Look {
        clean,
        strength,
        opacity,
    };
    scoped_edit("scans", |doc| {
        cave_scans::set_look(doc, trip, view, path, want)
    })
}

/// Starts a brand new cave: one empty trip called `trip`, written in `unit` (`ft` or `m`), with the
/// cave's `name`. Replaces the open cave. Returns `ok` or `error: ...`.
#[wasm_bindgen]
pub fn new_cave(name: &str, trip: &str, unit: &str) -> String {
    let _ = console();
    let actor = random_actor();
    match cave_notebook::new_cave(actor, &mut random_ids(), name, trip, unit) {
        Ok(doc) => {
            tracing::info!(source = "import", "started a new cave: {name}");
            install_as(doc, actor);
            "ok".into()
        }
        Err(e) => format!("error: {e:?}"),
    }
}

/// Every scanned page marked complete (JSON array of paths).
#[wasm_bindgen]
pub fn scan_completed() -> String {
    DOC.with(|d| {
        let v = d
            .borrow()
            .as_ref()
            .map(cave_scans::completed)
            .unwrap_or_default();
        serde_json::to_string(&v).unwrap_or_else(|_| "[]".into())
    })
}

/// Marks pages (JSON array of paths) complete or incomplete: one undoable edit in the Scans history.
#[wasm_bindgen]
pub fn scan_set_complete(paths: &str, complete: bool) -> String {
    let Ok(paths) = serde_json::from_str::<Vec<String>>(paths) else {
        return "error: unreadable list of pages".into();
    };
    scoped_edit("scans", |doc| {
        cave_scans::set_complete(doc, &paths, complete)
    })
}

/// The team's note on a scanned page (empty when none).
#[wasm_bindgen]
pub fn scan_note(path: &str) -> String {
    DOC.with(|d| {
        d.borrow()
            .as_ref()
            .map(|doc| cave_scans::note(doc, path))
            .unwrap_or_default()
    })
}

/// Sets the team's note on a scanned page (empty clears it): one undoable edit in the Scans history.
#[wasm_bindgen]
pub fn scan_set_note(path: &str, text: &str) -> String {
    scoped_edit("scans", |doc| cave_scans::set_note(doc, path, text))
}

/// Every page hidden in CaveCAD (JSON array of paths). A hidden page is only out of sight: nothing of it is deleted.
#[wasm_bindgen]
pub fn scan_hidden() -> String {
    DOC.with(|d| {
        let v = d
            .borrow()
            .as_ref()
            .map(cave_scans::hidden)
            .unwrap_or_default();
        serde_json::to_string(&v).unwrap_or_else(|_| "[]".into())
    })
}

/// Hides pages (JSON array of paths) in CaveCAD, or shows them again: one undoable edit in the Scans history. The
/// pages themselves, their trip links, matches, outlines and looks are not touched. Returns `ok` or `error: ...`.
#[wasm_bindgen]
pub fn scan_set_hidden(paths: &str, hidden: bool) -> String {
    let Ok(paths) = serde_json::from_str::<Vec<String>>(paths) else {
        return "error: unreadable list of pages".into();
    };
    scoped_edit("scans", |doc| cave_scans::set_hidden(doc, &paths, hidden))
}

/// Every folder taken out of Scans (JSON array of paths). Its pages, and any that turn up in it later, are out of sight.
#[wasm_bindgen]
pub fn scan_folders_off() -> String {
    DOC.with(|d| {
        let v = d
            .borrow()
            .as_ref()
            .map(cave_scans::folders_off)
            .unwrap_or_default();
        serde_json::to_string(&v).unwrap_or_else(|_| "[]".into())
    })
}

/// Takes folders (JSON array of paths) out of Scans, or puts them back: one undoable edit in the Scans history. No page
/// or file is touched. Returns `ok` or `error: ...`.
#[wasm_bindgen]
pub fn scan_set_folders_off(paths: &str, off: bool) -> String {
    let Ok(paths) = serde_json::from_str::<Vec<String>>(paths) else {
        return "error: unreadable list of folders".into();
    };
    scoped_edit("scans", |doc| {
        cave_scans::set_folders_off(doc, &paths, off)
    })
}

// ---- Cave Shelf -----------------------------------------------------------------------------

/// What the shelf shows about the open cave (JSON), or `null` when none is open.
#[wasm_bindgen]
pub fn shelf_summary() -> String {
    DOC.with(|d| {
        let v = d.borrow().as_ref().map(cave_shelf::summarize);
        serde_json::to_string(&v).unwrap_or_else(|_| "null".into())
    })
}

/// What the shelf shows about a cave kept as DXF text, without opening it (the open cave is not
/// touched). `null` when the text is not a cave.
#[wasm_bindgen]
pub fn shelf_summarize(dxf: &str) -> String {
    let doc = cave_dxf::import(dxf, ActorId(1))
        .ok()
        .and_then(|i| i.document);
    serde_json::to_string(&doc.as_ref().map(cave_shelf::summarize))
        .unwrap_or_else(|_| "null".into())
}

/// What the shelf shows about a cave kept in CaveCAD's own format (its ops as JSON), without opening it.
#[wasm_bindgen]
pub fn shelf_summarize_native(ops: &str) -> String {
    let doc = serde_json::from_str::<Vec<cave_doc::Op>>(ops)
        .ok()
        .and_then(|ops| {
            let mut doc = Document::new(ActorId(1));
            ops.iter().all(|op| doc.apply(op).is_ok()).then_some(doc)
        });
    serde_json::to_string(&doc.as_ref().map(cave_shelf::summarize))
        .unwrap_or_else(|_| "null".into())
}

/// The room id of a cave kept in CaveCAD's own format (its ops as JSON), without opening it; "" when it has none
/// or the text is not a cave.
#[wasm_bindgen]
pub fn room_id_of_native(ops: &str) -> String {
    serde_json::from_str::<Vec<cave_doc::Op>>(ops)
        .ok()
        .and_then(|ops| {
            let mut doc = Document::new(ActorId(1));
            ops.iter().all(|op| doc.apply(op).is_ok()).then_some(doc)
        })
        .map(|doc| cave_draw::room_id(&doc))
        .unwrap_or_default()
}

/// What the shelf shows about a sample cave given as shot-list JSON, without opening it.
#[wasm_bindgen]
pub fn shelf_summarize_demo(json: &str) -> String {
    let doc = cave_fixture::from_shot_list(json, ActorId(1)).ok();
    serde_json::to_string(&doc.as_ref().map(cave_shelf::summarize))
        .unwrap_or_else(|_| "null".into())
}

/// The folder a cave's name becomes (see `cave_folder::folder_name`).
#[wasm_bindgen]
pub fn folder_name(name: &str) -> String {
    cave_folder::folder_name(name)
}

/// The project folder's rules for the browser, which reads and writes the folder itself: given the
/// names directly inside the cave's folder (`inside`, a JSON array, or `null` when there is no
/// folder) and in its `backup/` (`backups`), and the person's local time as `yyyy-mm-dd hhmm`, says
/// what New cave finds there, which subfolders to make, where exports go, whether this save takes a
/// backup, what it is called, and which old backups to delete. `stem` is the cave file's name
/// without `.cavecad`.
#[wasm_bindgen]
pub fn folder_plan(inside: &str, backups: &str, stem: &str, now: &str) -> String {
    let inside: Option<Vec<String>> = serde_json::from_str(inside).unwrap_or(None);
    let backups: Vec<String> = serde_json::from_str(backups).unwrap_or_default();
    let names: Vec<&str> = inside.iter().flatten().map(String::as_str).collect();
    let backups: Vec<&str> = backups.iter().map(String::as_str).collect();
    let now = cave_folder::Stamp::parse(now);
    let due = now.is_some_and(|n| cave_folder::backup_due(stem, &backups, n));
    let backup_name = now.map(|n| cave_folder::backup_name(stem, n));
    let mut subfolders: Vec<&str> = cave_folder::missing(&names);
    if cave_folder::find(&names, cave_folder::CACHE).is_none() {
        subfolders.push(cave_folder::CACHE);
    }
    let backup = cave_folder::find(&names, cave_folder::BACKUP).unwrap_or(cave_folder::BACKUP);
    serde_json::json!({
        "place": cave_folder::place(inside.as_ref().map(|_| names.as_slice())),
        "missing": subfolders,
        "exports": cave_folder::exports_folder(&names),
        "scans": cave_folder::find(&names, cave_folder::SCANS).unwrap_or(cave_folder::SCANS),
        "backupFolder": backup,
        "backupDue": due,
        "backupName": backup_name,
        "prune": cave_folder::prune(stem, &backups),
    })
    .to_string()
}

#[cfg(test)]
mod palette_colour_tests {
    #[test]
    fn every_symbol_has_a_palette_colour_by_its_category() {
        let all: Vec<serde_json::Value> = serde_json::from_str(&crate::style::palette()).unwrap();
        for sym in cave_symbols::catalogue() {
            let e = all
                .iter()
                .find(|p| p["key"] == sym.key.as_str())
                .unwrap_or_else(|| panic!("{} has no palette entry", sym.key));
            assert_eq!(
                e["ink"],
                serde_json::to_value(cave_style::symbol_ink_of(&sym.key, &sym.category)).unwrap(),
                "{}",
                sym.key
            );
        }
        let pit = all.iter().find(|p| p["key"] == "pit").unwrap();
        assert_eq!(pit["ink"], "relief", "pit lines are relief");
        let water = all.iter().find(|p| p["key"] == "sym-drip-seep").unwrap();
        assert_eq!(water["ink"], "water", "a water symbol is water-coloured");
    }
}

#[cfg(test)]
mod oplog_door_tests {
    use super::*;
    use cave_oplog::OpStore;

    fn demo() -> String {
        std::fs::read_to_string(format!(
            "{}/../cave-survey/tests/golden/PitfallCave.json",
            env!("CARGO_MANIFEST_DIR")
        ))
        .unwrap()
    }

    #[test]
    fn the_open_cave_goes_into_an_image_and_comes_back_with_its_history() {
        open_demo(&demo());
        set_identity("u-1", "guest", "Sam", "Sam", "", "test device", "");
        let station = DOC.with(|d| d.borrow().as_ref().unwrap().ids_of(cave_doc::Kind::Station)[0]);
        // one gesture across two panels, then an undo
        begin_edit_group();
        DOC.with(|d| {
            let mut slot = d.borrow_mut();
            let doc = slot.as_mut().unwrap();
            let e = doc
                .edit(vec![cave_doc::Action::Set {
                    id: station,
                    field: cave_doc::Field::StationLabel,
                    value: cave_doc::Value::Text("renamed".into()),
                }])
                .unwrap();
            record_edit("map", &e);
            let e = doc
                .edit(vec![cave_doc::Action::Set {
                    id: station,
                    field: cave_doc::Field::StationBenchmark,
                    value: cave_doc::Value::Flag(true),
                }])
                .unwrap();
            record_edit("stations", &e);
        });
        end_edit_group();
        assert!(undo("map"));
        let before = sync_snapshot();
        let image = file_image("cave-1", "Pitfall", "test", 1_700_000_000_000.0);
        assert!(image.starts_with('{'), "{image}");
        let check: serde_json::Value = serde_json::from_str(&oplog_verify_image(&image)).unwrap();
        assert_eq!(check["bad"].as_array().unwrap().len(), 0, "{check}");

        // the image holds the transactions: two with one group, then the undo pointing at the first
        let store = cave_oplog::MemoryOpStore::from_image(&image).unwrap();
        let txns = filelog::block_on(store.txns()).unwrap();
        let mine: Vec<_> = txns.iter().filter(|t| !t.scope.is_empty()).collect();
        assert_eq!(mine.len(), 3, "{mine:?}");
        assert_eq!(
            (mine[0].scope.as_str(), mine[1].scope.as_str()),
            ("map", "stations")
        );
        assert!(
            mine[0].grp.is_some() && mine[0].grp == mine[1].grp,
            "one gesture, one group"
        );
        assert_eq!(
            (mine[2].label.as_str(), mine[2].undoes),
            ("undo", Some((mine[0].actor, mine[0].txn)))
        );
        assert_eq!(
            filelog::block_on(store.users()).unwrap()[0].guest_name,
            "Sam"
        );

        // and it opens again as the same cave
        let r: serde_json::Value = serde_json::from_str(&sync_load_image(&image)).unwrap();
        assert_eq!(r["ok"], true);
        assert!(r["warnings"].as_array().unwrap().is_empty());
        let norm = |s: &str| {
            let mut v: Vec<String> = serde_json::from_str::<Vec<serde_json::Value>>(s)
                .unwrap()
                .iter()
                .map(|o| o.to_string())
                .collect();
            v.sort();
            v
        };
        assert_eq!(norm(&sync_snapshot()), norm(&before));
        assert!(oplog_image_ops(&image).starts_with('['));

        // two copies of one cave: this one gets an edit the stored copy lacks, the stored copy has one this lacks
        let stored = image.clone();
        DOC.with(|d| {
            let mut slot = d.borrow_mut();
            let doc = slot.as_mut().unwrap();
            let e = doc
                .edit(vec![cave_doc::Action::Set {
                    id: station,
                    field: cave_doc::Field::StationLabel,
                    value: cave_doc::Value::Text("mine".into()),
                }])
                .unwrap();
            record_edit("map", &e);
        });
        // (the "other tab" wrote an edit of its own into the stored copy after the one above: simulate by loading, editing, saving)
        assert!(sync_load_image(&stored).contains("true"));
        DOC.with(|d| {
            let mut slot = d.borrow_mut();
            let doc = slot.as_mut().unwrap();
            let e = doc
                .edit(vec![cave_doc::Action::Set {
                    id: station,
                    field: cave_doc::Field::StationBenchmark,
                    value: cave_doc::Value::Flag(false),
                }])
                .unwrap();
            record_edit("stations", &e);
        });
        let other_tab = file_image("cave-1", "Pitfall", "test", 1_700_000_000_001.0);
        assert!(sync_load_image(&stored).contains("true"));
        assert_eq!(merge_image(&other_tab), "ok:1");
        assert_eq!(
            merge_image(&other_tab),
            "ok:0",
            "merging again adds nothing"
        );
        let merged = file_image("cave-1", "Pitfall", "test", 1_700_000_000_002.0);
        let m = cave_oplog::MemoryOpStore::from_image(&merged).unwrap();
        assert_eq!(
            filelog::block_on(m.txns())
                .unwrap()
                .iter()
                .filter(|t| t.scope == "stations")
                .count(),
            2,
            "the other tab's transaction keeps its scope"
        );
        assert!(merge_image("nope").starts_with("error:"));
        assert!(sync_load_image("nope").starts_with("error:"));

        // another cave is never merged in: not into a cave with another id, not into one that has no file yet
        assert_eq!(file_cave_id(), "cave-1");
        open_demo(&demo());
        assert_eq!(
            file_cave_id(),
            "",
            "a cave not yet written to a file has no id"
        );
        let fresh = sync_snapshot();
        assert!(
            merge_image(&merged).starts_with("error:"),
            "a survey opened again is not a copy of the stored cave"
        );
        assert_eq!(sync_snapshot(), fresh, "and it is left as it was");
        let other = file_image("cave-2", "Pitfall", "test", 1_700_000_000_003.0);
        assert_eq!(file_cave_id(), "cave-2");
        assert!(
            merge_image(&merged).starts_with("error:"),
            "another cave's file"
        );
        assert_eq!(
            cave_oplog::MemoryOpStore::from_image(&file_image(
                "cave-2",
                "Pitfall",
                "test",
                1_700_000_000_004.0
            ))
            .map(|s| filelog::block_on(s.read_ops(0)).unwrap().len())
            .ok(),
            cave_oplog::MemoryOpStore::from_image(&other)
                .map(|s| filelog::block_on(s.read_ops(0)).unwrap().len())
                .ok(),
            "nothing of the other cave reached this one's file"
        );
        assert_eq!(oplog_format_version(), 2);
        assert!(oplog_schema().contains("cave_ops"));
        let mut db = b"SQLite format 3\0".to_vec();
        db.extend(std::iter::repeat_n(7u8, 100_000));
        let packed = oplog_pack(&db);
        assert!(packed.len() < db.len() / 4);
        assert_eq!(oplog_health(&packed), "sound");
        assert!(
            oplog_heal(&packed).is_empty(),
            "a sound file needs no healing"
        );
        // a damaged file reads whole, says so, and heals to the file as first written
        let mut hurt = packed.clone();
        hurt[40..80].fill(0);
        assert!(oplog_health(&hurt).starts_with("mended:"));
        assert_eq!(oplog_heal(&hurt), packed);
        assert_eq!(oplog_unpack(&hurt).ok(), Some(db.clone()));
        assert_eq!(oplog_health(&db), "unguarded");
        assert_eq!(oplog_unpack(&packed).ok(), Some(db));
    }

    #[test]
    fn a_save_in_the_middle_of_a_gesture_keeps_one_undo_step_and_what_was_written_once() {
        open_demo(&demo());
        let station = DOC.with(|d| d.borrow().as_ref().unwrap().ids_of(cave_doc::Kind::Station)[0]);
        let rename = |to: &str| {
            DOC.with(|d| {
                let mut slot = d.borrow_mut();
                let e = slot
                    .as_mut()
                    .unwrap()
                    .edit(vec![cave_doc::Action::Set {
                        id: station,
                        field: cave_doc::Field::StationLabel,
                        value: cave_doc::Value::Text(to.into()),
                    }])
                    .unwrap();
                record_edit("map", &e);
            });
        };
        let txns = |image: &str| {
            let store = cave_oplog::MemoryOpStore::from_image(image).unwrap();
            let mut t: Vec<_> = filelog::block_on(store.txns())
                .unwrap()
                .into_iter()
                .filter(|t| t.scope == "map")
                .collect();
            t.sort_by_key(|t| t.txn);
            t
        };
        begin_edit_group();
        rename("first half");
        let early = file_image("cave-1", "Pitfall", "test", 1.0);
        rename("second half");
        end_edit_group();
        let whole = file_image("cave-1", "Pitfall", "test", 2.0);
        let (a, b) = (txns(&early), txns(&whole));
        assert_eq!(a.len(), 1);
        assert_eq!(b.len(), 2, "the second half is its own transaction");
        assert_eq!(b[1].grp, Some(b[0].txn), "in the first one's group");
        // the journal was handed over: nothing written twice, nothing left behind
        let rows = |image: &str| {
            filelog::block_on(
                cave_oplog::MemoryOpStore::from_image(image)
                    .unwrap()
                    .read_ops(0),
            )
            .unwrap()
            .len()
        };
        assert_eq!(rows(&whole), rows(&early) + 1);
        assert_eq!(
            DOC.with(|d| d.borrow().as_ref().unwrap().journal().len()),
            0
        );
        // still ONE step of the panel's history, and its undo names the step, not the half written later
        assert!(undo("map"));
        assert!(!undo("map"), "one gesture, one undo");
        let after = txns(&file_image("cave-1", "Pitfall", "test", 3.0));
        let u = after.iter().find(|t| t.label == "undo").unwrap();
        assert_eq!(u.undoes, Some((b[0].actor, b[0].txn)));
    }

    #[test]
    fn a_recovered_cave_is_repaired_through_the_doors() {
        open_demo(&demo());
        let station = DOC.with(|d| d.borrow().as_ref().unwrap().ids_of(cave_doc::Kind::Station)[0]);
        let note = |text: &str| {
            DOC.with(|d| {
                let mut slot = d.borrow_mut();
                let e = slot
                    .as_mut()
                    .unwrap()
                    .edit(vec![cave_doc::Action::Set {
                        id: station,
                        field: cave_doc::Field::StationTeamNote,
                        value: cave_doc::Value::Text(text.into()),
                    }])
                    .unwrap();
                record_edit("stations", &e);
            });
        };
        note("NOTE-ONE");
        let early = file_image("cave-1", "Pitfall", "test", 1.0);
        note("NOTE-TWO");
        let whole = file_image("cave-1", "Pitfall", "test", 2.0);
        // the second note is damaged on disk by one byte
        let hurt = whole.replace("NOTE-TWO", "NOTE-TWX");
        let r: serde_json::Value =
            serde_json::from_str(&recover_image(&hurt, "readable", 3.0)).unwrap();
        assert_eq!(r["damaged"], 1, "{r}");
        assert!(sync_load_image(r["image"].as_str().unwrap()).contains("true"));
        let read = || {
            DOC.with(|d| {
                d.borrow()
                    .as_ref()
                    .unwrap()
                    .entity(station)
                    .unwrap()
                    .text(cave_doc::Field::StationTeamNote)
            })
        };
        assert_eq!(read(), "NOTE-ONE", "the damaged change is not in the cave");
        let section = || serde_json::from_str::<serde_json::Value>(&repair_section()).unwrap();
        let s = section();
        assert_eq!(
            (s["open"].as_u64(), s["steps"].as_array().unwrap().len()),
            (Some(1), 1),
            "{s}"
        );
        let change = s["steps"][0]["changes"][0].clone();
        assert_eq!(change["value"], "NOTE-TWX");
        assert_eq!(change["field"], "team note");
        // a copy of another cave is refused; the earlier copy of this one does not have the change
        let other = file_image_of_another_cave();
        assert!(repair_from_copy(&other, "another").starts_with("error:"));
        assert_eq!(repair_from_copy(&early, "the copy before"), "ok:0");
        // its hash finds it; staged, the cave unchanged; the preview at that step shows it
        assert_eq!(repair_try_hash(0.0), "ok:1");
        assert_eq!(read(), "NOTE-ONE");
        let s = section();
        assert_eq!(
            (s["open"].as_u64(), s["staged"].as_u64()),
            (Some(0), Some(1))
        );
        assert_eq!(s["steps"][0]["changes"][0]["proposed"], "NOTE-TWO");
        let until = s["steps"][0]["until"].as_str().unwrap().to_string();
        let plan: serde_json::Value =
            serde_json::from_str(&repair_plan(&until, &format!("[\"{station}\"]"), "[]")).unwrap();
        assert_eq!(
            plan["damaged"]["dots"].as_array().unwrap().len(),
            1,
            "the station is marked on the plan"
        );
        // taken off and put on again, then put back
        let key = change["key"].as_str().unwrap().to_string();
        assert_eq!(repair_act("unstage", &key, ""), "ok");
        assert_eq!(section()["open"], 1);
        assert_eq!(repair_try_hash(0.0), "ok:1");
        let done: serde_json::Value = serde_json::from_str(&repair_put_back(4.0)).unwrap();
        assert_eq!(done["restored"], 1, "{done}");
        assert_eq!(read(), "NOTE-TWO");
        assert!(section()["steps"].as_array().unwrap().is_empty());
        // and the saved file is sound and holds it
        let saved = file_image("cave-2", "Pitfall", "test", 5.0);
        let check: serde_json::Value = serde_json::from_str(&oplog_verify_image(&saved)).unwrap();
        assert_eq!(check["bad"].as_array().unwrap().len(), 0);
        assert!(sync_load_image(&saved).contains("true"));
        assert_eq!(read(), "NOTE-TWO");
    }

    fn file_image_of_another_cave() -> String {
        let s = cave_oplog::MemoryOpStore::new();
        filelog::block_on(cave_oplog::init_store(
            &s,
            "some-other-cave",
            "Other",
            "test",
        ))
        .unwrap();
        s.to_image()
    }
}

#[cfg(test)]
mod handoff_tests {
    //! A cave synced from one device to another and back, and from several teams at once (spec 2026-12-11, Part B,
    //! "Several teams, one cave"): every order gives the same cave, a repeat or an older sync file changes nothing, and
    //! a sync file of another cave is refused and changes nothing.
    use super::*;

    fn demo() -> String {
        std::fs::read_to_string(format!(
            "{}/../cave-survey/tests/golden/PitfallCave.json",
            env!("CARGO_MANIFEST_DIR")
        ))
        .unwrap()
    }

    /// The open cave's ops, sorted, so two caves can be compared whatever order their ops arrived in.
    fn norm(s: &str) -> Vec<String> {
        let mut v: Vec<String> = serde_json::from_str::<Vec<serde_json::Value>>(s)
            .unwrap()
            .iter()
            .map(|o| o.to_string())
            .collect();
        v.sort();
        v
    }

    /// The open copy is now edited on device `actor`. Native builds give every opened cave actor 1 (`random_actor`), so
    /// two devices must be told apart by hand, as their random actors do in the browser.
    fn on_device(actor: u64) {
        DOC.with(|d| d.borrow_mut().as_mut().unwrap().set_actor(ActorId(actor)));
    }

    /// One edit on the open cave, recorded on `scope`'s history as a panel would.
    fn set(id: cave_id::Id, field: cave_doc::Field, value: cave_doc::Value, scope: &str) {
        DOC.with(|d| {
            let mut slot = d.borrow_mut();
            let doc = slot.as_mut().unwrap();
            let e = doc
                .edit(vec![cave_doc::Action::Set { id, field, value }])
                .unwrap();
            record_edit(scope, &e);
        });
    }

    #[test]
    fn copies_edited_on_two_devices_merge_to_the_same_cave_either_way() {
        open_demo(&demo());
        let stations = DOC.with(|d| d.borrow().as_ref().unwrap().ids_of(cave_doc::Kind::Station));
        let (s1, s2) = (stations[0], stations[1]);
        let base = file_image("cave-1", "Pitfall", "test", 1_700_000_000_000.0);
        assert!(base.starts_with('{'), "{base}");

        // the phone's copy renames a station
        assert!(sync_load_image(&base).contains("true"));
        on_device(2);
        set(
            s1,
            cave_doc::Field::StationLabel,
            cave_doc::Value::Text("phone".into()),
            "map",
        );
        let a = file_image("cave-1", "Pitfall", "test", 1_700_000_000_001.0);

        // the desktop's copy renames the same station and marks another
        assert!(sync_load_image(&base).contains("true"));
        on_device(3);
        set(
            s1,
            cave_doc::Field::StationLabel,
            cave_doc::Value::Text("desktop".into()),
            "stations",
        );
        set(
            s2,
            cave_doc::Field::StationBenchmark,
            cave_doc::Value::Flag(true),
            "stations",
        );
        let b = file_image("cave-1", "Pitfall", "test", 1_700_000_000_002.0);

        // B brought into A, and A brought into B
        assert!(sync_load_image(&a).contains("true"));
        assert_eq!(merge_image(&b), "ok:2");
        let a_with_b = norm(&sync_snapshot());
        assert!(sync_load_image(&b).contains("true"));
        assert_eq!(merge_image(&a), "ok:1");
        let b_with_a = norm(&sync_snapshot());
        assert_eq!(
            a_with_b, b_with_a,
            "the same cave whichever way it was merged"
        );
        assert_eq!(
            merge_image(&a),
            "ok:0",
            "bringing the same copy in again adds nothing"
        );

        // the merged cave goes through its file and back unchanged
        let merged = file_image("cave-1", "Pitfall", "test", 1_700_000_000_003.0);
        assert!(sync_load_image(&merged).contains("true"));
        assert_eq!(norm(&sync_snapshot()), b_with_a);
    }

    #[test]
    fn a_sync_file_of_another_cave_is_refused_and_changes_nothing() {
        open_demo(&demo());
        let other = file_image("cave-2", "Pitfall", "test", 1_700_000_000_000.0);
        open_demo(&demo());
        let mine = file_image("cave-1", "Pitfall", "test", 1_700_000_000_001.0);
        assert!(sync_load_image(&mine).contains("true"));
        let before = norm(&sync_snapshot());
        assert_eq!(
            merge_image(&other),
            format!("error: {}", filelog::NOT_THIS_CAVE)
        );
        assert_eq!(
            norm(&sync_snapshot()),
            before,
            "nothing of the other cave came in"
        );
        let after = file_image("cave-1", "Pitfall", "test", 1_700_000_000_002.0);
        let store = cave_oplog::MemoryOpStore::from_image(&after).unwrap();
        assert_eq!(
            filelog::block_on(cave_oplog::OpStore::meta(&store, "cave_id"))
                .unwrap()
                .as_deref(),
            Some("cave-1")
        );
    }

    /// One device's sync file: the base cave opened on device `actor`, these edits made, the file written.
    fn device_file(
        base: &str,
        actor: u64,
        edits: &[(cave_id::Id, cave_doc::Field, cave_doc::Value)],
        at: f64,
    ) -> String {
        assert!(sync_load_image(base).contains("true"));
        on_device(actor);
        for (id, field, value) in edits {
            set(*id, *field, value.clone(), "stations");
        }
        file_image("cave-1", "Pitfall", "test", at)
    }

    #[test]
    fn three_teams_synced_in_every_order_give_one_cave() {
        use cave_doc::{Field, Value};
        open_demo(&demo());
        let st = DOC.with(|d| d.borrow().as_ref().unwrap().ids_of(cave_doc::Kind::Station));
        let base = file_image("cave-1", "Pitfall", "test", 1_700_000_000_000.0);
        let label = |s: &str| Value::Text(s.into());
        // the desktop, Team A and Team B each edit the same cave; both teams name a station T99 (a name the cave has not used)
        let desktop = device_file(
            &base,
            2,
            &[(st[0], Field::StationLabel, label("desk"))],
            1_700_000_000_001.0,
        );
        let team_a_old = device_file(
            &base,
            3,
            &[(st[1], Field::StationLabel, label("T99"))],
            1_700_000_000_002.0,
        );
        let team_a = {
            assert!(sync_load_image(&team_a_old).contains("true"));
            on_device(3);
            set(
                st[0],
                Field::StationBenchmark,
                Value::Flag(true),
                "stations",
            );
            file_image("cave-1", "Pitfall", "test", 1_700_000_000_003.0)
        };
        let team_b = device_file(
            &base,
            4,
            &[
                (st[2], Field::StationLabel, label("T99")),
                (st[0], Field::StationLabel, label("team b")),
            ],
            1_700_000_000_004.0,
        );
        let files = [&desktop, &team_a, &team_b];
        let orders = [
            [0, 1, 2],
            [0, 2, 1],
            [1, 0, 2],
            [1, 2, 0],
            [2, 0, 1],
            [2, 1, 0],
        ];
        let mut caves = Vec::new();
        for order in orders {
            assert!(sync_load_image(files[order[0]]).contains("true"));
            for &i in &order[1..] {
                assert!(merge_image(files[i]).starts_with("ok:"), "{order:?}");
            }
            caves.push(norm(&sync_snapshot()));
        }
        assert!(
            caves.windows(2).all(|w| w[0] == w[1]),
            "every order gives the same cave"
        );

        // the same sync file again, or Team A's older one, changes nothing
        let merged = caves[5].clone();
        assert_eq!(merge_image(&team_b), "ok:0");
        assert_eq!(merge_image(&team_a), "ok:0");
        assert_eq!(
            merge_image(&team_a_old),
            "ok:0",
            "an older sync file from the same team"
        );
        assert_eq!(norm(&sync_snapshot()), merged);

        // both teams' T99 is shown, not hidden
        let issues: Vec<serde_json::Value> = serde_json::from_str(&check_issues()).unwrap();
        let t99 = issues
            .iter()
            .find(|i| i["kind"] == "duplicateLabel" && i["label"] == "T99")
            .expect("T99 is reported");
        assert_eq!(t99["stations"].as_array().unwrap().len(), 2);
    }

    #[test]
    fn three_teams_with_cavers_and_a_merge_synced_in_every_order_give_one_cave() {
        use crate::team::{caver_list, caver_merge, trip_add_member, trip_set_role, trip_team};
        open_demo(&demo());
        let trips: serde_json::Value = serde_json::from_str(&notebook_trips()).unwrap();
        let t1 = trips[0]["id"].as_str().unwrap().to_string();
        let t2 = notebook_new_trip("Trip 2");
        assert_eq!(trip_add_member(&t1, "Ana Ruis", "notebook"), "ok");
        assert_eq!(trip_add_member(&t2, "Ana Ruiz", "notebook"), "ok");
        let id_of = |name: &str| cave_team::caver_id(name).unwrap().to_string();
        let (typo, ana, ben) = (id_of("Ana Ruis"), id_of("Ana Ruiz"), id_of("Ben Ott"));
        let base = file_image("cave-1", "Pitfall", "test", 1_700_000_000_000.0);
        let on = |actor: u64, at: f64, work: &dyn Fn()| {
            assert!(sync_load_image(&base).contains("true"));
            on_device(actor);
            work();
            file_image("cave-1", "Pitfall", "test", at)
        };
        // the desktop merges the misspelt name into Ana
        let desktop = on(2, 1_700_000_000_001.0, &|| {
            assert_eq!(caver_merge(&typo, &ana, "cavers"), "ok");
        });
        // Team A, offline, puts the misspelt name on trip 2 as the book, and Ben
        let team_a = on(3, 1_700_000_000_002.0, &|| {
            assert_eq!(trip_add_member(&t2, "Ana Ruis", "notebook"), "ok");
            assert_eq!(trip_set_role(&t2, &typo, "book", "notebook"), "ok");
            assert_eq!(trip_add_member(&t2, "Ben Ott", "notebook"), "ok");
        });
        // Team B, offline, types Ana and Ben on trip 1
        let team_b = on(4, 1_700_000_000_003.0, &|| {
            assert_eq!(trip_add_member(&t1, "ana ruiz", "notebook"), "ok");
            assert_eq!(trip_add_member(&t1, "ben ott", "notebook"), "ok");
        });
        let files = [&desktop, &team_a, &team_b];
        let orders = [
            [0, 1, 2],
            [0, 2, 1],
            [1, 0, 2],
            [1, 2, 0],
            [2, 0, 1],
            [2, 1, 0],
        ];
        let mut caves = Vec::new();
        for order in orders {
            assert!(sync_load_image(files[order[0]]).contains("true"));
            for &i in &order[1..] {
                assert!(merge_image(files[i]).starts_with("ok:"), "{order:?}");
            }
            caves.push(norm(&sync_snapshot()));
            // whatever the order, one Ana (two trips) and one Ben (two trips); the misspelt name is not listed
            let rows: Vec<serde_json::Value> = serde_json::from_str(&caver_list()).unwrap();
            let cavers: Vec<(String, u64)> = rows
                .iter()
                .filter(|r| r["id"].is_string())
                .map(|r| {
                    (
                        r["id"].as_str().unwrap().to_string(),
                        r["trips"].as_u64().unwrap(),
                    )
                })
                .collect();
            assert_eq!(cavers, [(ana.clone(), 2), (ben.clone(), 2)], "{order:?}");
            let team2: Vec<serde_json::Value> = serde_json::from_str(&trip_team(&t2)).unwrap();
            let anas: Vec<&serde_json::Value> = team2
                .iter()
                .filter(|m| m["caver"] == ana.as_str())
                .collect();
            assert_eq!(anas.len(), 1, "one place for Ana on trip 2: {order:?}");
            assert_eq!(anas[0]["role"], "book", "{order:?}");
        }
        assert!(
            caves.windows(2).all(|w| w[0] == w[1]),
            "every order gives the same cave"
        );
    }

    #[test]
    fn a_sync_says_what_came_in() {
        use cave_doc::{Field, Value};
        open_demo(&demo());
        let st = DOC.with(|d| d.borrow().as_ref().unwrap().ids_of(cave_doc::Kind::Station));
        let base = file_image("cave-1", "Pitfall", "test", 1_700_000_000_000.0);
        let team = device_file(
            &base,
            5,
            &[
                (st[2], Field::StationLabel, Value::Text("T99".into())),
                (st[2], Field::StationBenchmark, Value::Flag(true)),
            ],
            1_700_000_000_001.0,
        );
        assert!(sync_load_image(&base).contains("true"));
        let r: serde_json::Value = serde_json::from_str(&merge_image_report(&team)).unwrap();
        assert_eq!(r["added"], 2);
        let touched = r["touched"].as_array().unwrap();
        assert_eq!(
            touched.len(),
            1,
            "two changes to one station are one entry: {touched:?}"
        );
        assert_eq!(
            (
                &touched[0]["kind"],
                &touched[0]["change"],
                &touched[0]["name"]
            ),
            (&"Station".into(), &"changed".into(), &"T99".into())
        );
        let again: serde_json::Value = serde_json::from_str(&merge_image_report(&team)).unwrap();
        assert_eq!(again["added"], 0);
        assert!(
            again["touched"].as_array().unwrap().is_empty(),
            "nothing new: nothing listed"
        );
        assert!(merge_image_report("nope").starts_with("error:"));
    }
}

#[cfg(test)]
mod registry_door_tests {
    use super::*;

    fn open_pitfall() {
        let json = std::fs::read_to_string(format!(
            "{}/../cave-survey/tests/golden/PitfallCave.json",
            env!("CARGO_MANIFEST_DIR")
        ))
        .unwrap();
        assert!(!open_demo(&json).starts_with("error"));
    }

    fn station_id(label: &str) -> String {
        DOC.with(|d| {
            let slot = d.borrow();
            let doc = slot.as_ref().unwrap();
            doc.ids_of(cave_doc::Kind::Station)
                .into_iter()
                .find(|id| doc.entity(*id).unwrap().text(cave_doc::Field::StationLabel) == label)
                .unwrap()
                .to_string()
        })
    }

    /// The first leg in survey order (Pitfall's A1 -> A2).
    fn first_leg() -> String {
        DOC.with(|d| {
            let slot = d.borrow();
            let doc = slot.as_ref().unwrap();
            let mut legs: Vec<(f64, cave_id::Id)> = doc
                .ids_of(cave_doc::Kind::Shot)
                .into_iter()
                .filter(|id| !doc.entity(*id).unwrap().flag(cave_doc::Field::ShotSplay))
                .map(|id| {
                    (
                        doc.entity(id)
                            .unwrap()
                            .number(cave_doc::Field::ShotOrder)
                            .unwrap_or(f64::MAX),
                        id,
                    )
                })
                .collect();
            legs.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
            legs[0].1.to_string()
        })
    }

    fn station(id: &str) -> serde_json::Value {
        serde_json::from_str(&station_detail(id, false)).unwrap()
    }

    fn shot(id: &str) -> serde_json::Value {
        serde_json::from_str(&shot_detail(id)).unwrap()
    }

    #[test]
    fn a_rename_from_the_ribbon_is_one_step_in_stations_and_a_taken_name_is_refused_in_words() {
        open_pitfall();
        let a1 = station_id("A1");
        assert_eq!(
            rename_station(&a1, "A2"),
            "error: another station is already called A2"
        );
        assert_eq!(rename_station(&a1, "  "), "error: a station needs a name");
        assert_eq!(rename_station(&a1, "ENT"), "ok");
        assert_eq!(station(&a1)["label"], "ENT");
        assert!(undo("stations"));
        assert_eq!(station(&a1)["label"], "A1");
    }

    #[test]
    fn status_and_who_are_written_one_at_a_time() {
        open_pitfall();
        let a5 = station_id("A5");
        assert_eq!(set_station_status(&a5, "pushed"), "ok");
        assert_eq!(set_station_assigned(&a5, "Ana"), "ok");
        let d = station(&a5);
        assert_eq!(
            (d["status"].as_str(), d["assigned"].as_str()),
            (Some("pushed"), Some("Ana"))
        );
        assert!(undo("stations"));
        assert_eq!(
            station(&a5)["status"],
            "pushed",
            "undoing Who leaves the Status"
        );
        assert_eq!(station(&a5)["assigned"], "");
    }

    #[test]
    fn a_shot_moves_trip_and_takes_a_class_as_steps_in_stations() {
        open_pitfall();
        let leg = first_leg();
        let trips: Vec<serde_json::Value> = serde_json::from_str(&notebook_trips()).unwrap();
        let from = shot(&leg)["trip_id"].as_str().unwrap().to_string();
        let to = trips
            .iter()
            .map(|t| t["id"].as_str().unwrap().to_string())
            .find(|t| *t != from)
            .unwrap();
        assert_eq!(move_shot_to_trip(&leg, &to), "ok");
        assert_eq!(shot(&leg)["trip_id"], to.as_str());
        assert_eq!(set_shot_class(&leg, "feature"), "ok");
        assert_eq!(shot(&leg)["class"], "feature");
        assert!(set_shot_class(&leg, "bogus").starts_with("error"));
        assert!(undo("stations") && undo("stations"));
        assert_eq!(shot(&leg)["trip_id"], from.as_str());
    }

    #[test]
    fn no_bearing_is_refused_in_words_where_it_would_invent_one() {
        open_pitfall();
        let leg = first_leg();
        let d = shot(&leg);
        let edit = |azimuth: serde_json::Value, inclination: serde_json::Value| {
            serde_json::json!({
                "distance": d["distance"], "azimuth": azimuth, "inclination": inclination,
                "back_azimuth": null, "back_inclination": null,
                "exclude_from_plot": d["exclude_from_plot"], "exclude_from_all": d["exclude_from_all"],
                "no_adjust": d["no_adjust"], "azimuth_omitted": true
            })
            .to_string()
        };
        assert!(
            set_shot(
                &leg,
                &edit(serde_json::Value::Null, serde_json::json!(10.0))
            )
            .starts_with("error: this shot has no bearing")
        );
        assert_eq!(shot(&leg)["azimuth"], d["azimuth"], "nothing changed");
        assert_eq!(
            set_shot(&leg, &edit(d["azimuth"].clone(), d["inclination"].clone())),
            "ok"
        );
        let after = shot(&leg);
        assert_eq!(after["azimuth_omitted"], true);
        assert_eq!(after["azimuth"], d["azimuth"], "the kept reading stays");
    }
}

#[cfg(test)]
mod trip_door_tests {
    use super::*;

    fn open_pitfall() {
        let json = std::fs::read_to_string(format!(
            "{}/../cave-survey/tests/golden/PitfallCave.json",
            env!("CARGO_MANIFEST_DIR")
        ))
        .unwrap();
        assert!(!open_demo(&json).starts_with("error"));
    }

    fn first_trip() -> String {
        let v: serde_json::Value = serde_json::from_str(&notebook_trips()).unwrap();
        v[0]["id"].as_str().unwrap().to_string()
    }

    fn detail(trip: &str) -> serde_json::Value {
        serde_json::from_str(&trip_detail(trip)).unwrap()
    }

    #[test]
    fn a_trips_detail_matches_its_page() {
        open_pitfall();
        let t = first_trip();
        let d = detail(&t);
        let p: serde_json::Value = serde_json::from_str(&notebook_page(&t)).unwrap();
        assert_eq!(d["shots"], p["totals"]["shots"]);
        assert_eq!(d["length"], p["totals"]["length"]);
        assert_eq!(d["index"], 0);
        assert_eq!(d["tape_mode"], "slope");
        assert_eq!(trip_detail("not an id"), "null");
    }

    #[test]
    fn a_declination_typed_in_the_notebook_reads_typed_and_one_undo_takes_it_back() {
        open_pitfall();
        let t = first_trip();
        let before = detail(&t);
        assert_eq!(notebook_set_declination(&t, 1.37), "ok");
        assert_eq!(detail(&t)["declination_source"], "user");
        assert!(undo("notebook"));
        assert_eq!(detail(&t), before);
    }
}

#[cfg(test)]
mod halo_door_tests {
    use super::*;

    fn open() {
        let text = include_str!("../../cave-survey/tests/golden/PitfallCave.json");
        assert!(!open_demo(text).starts_with("error"));
    }

    fn now() -> serde_json::Value {
        serde_json::from_str(&halo()).unwrap()
    }

    #[test]
    fn the_halo_is_kept_in_the_cave_on_the_settings_history() {
        open();
        assert_eq!(
            now(),
            serde_json::json!({"show": true, "reach": 6.0, "fade": 0.5})
        );
        assert_eq!(set_halo("reach", 99.0), "ok");
        assert_eq!(now()["reach"], 60.0, "held to 60 m");
        assert!(set_halo("glow", 1.0).starts_with("error"));
        assert!(undo("settings"));
        assert_eq!(now()["reach"], 6.0);
    }

    #[test]
    fn a_devices_halo_is_copied_in_once_and_is_not_undone() {
        open();
        assert_eq!(halo_adopt(r#"{"show":false,"reach":12,"fade":0.2}"#), "ok");
        assert_eq!(
            now(),
            serde_json::json!({"show": false, "reach": 12.0, "fade": 0.2})
        );
        assert!(!undo("settings"), "the copy-in is on no history");
        assert_eq!(halo_adopt(r#"{"show":true,"reach":30,"fade":0.9}"#), "ok");
        assert_eq!(now()["reach"], 12.0, "a cave that has a halo keeps it");
    }
}
