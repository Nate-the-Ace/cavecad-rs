//! The in-cave Survey in the browser: thin `wasm-bindgen` doors onto `cave-instrument` (what an instrument
//! sends), `cave-session` (what to write and where the surveyor stands) and `cave-sketch` (the sketchpad's
//! views). The logic is in those crates and tested natively; this holds the one live session, the link to the
//! instrument that is up, and the simulator, and answers every call with one JSON "step": the log lines, the
//! bytes to write back to the instrument, and the session as the screen shows it.

use crate::{DOC, record_edit};
use cave_doc::{Action, Document};
use cave_id::IdSource;
use cave_instrument::calibrate::{Guide, GuideView};
use cave_instrument::identify::{NAMES, identify};
use cave_instrument::link::{BricKind, BricLink, LegLink, LinkOut, Sap5Link, X1Link};
use cave_instrument::sim::{
    DeviceKind, FlagPolicy, SimOptions, Simulator, TraverseOpts, device_of, devices, traverse,
};
use cave_instrument::{Side, bric, caveble, cavway, sap5};
use cave_session::{Host, Mode, Session, Snapshot};
use serde::Serialize;
use std::cell::RefCell;
use wasm_bindgen::prelude::*;

/// The link to the instrument that is up.
enum Link {
    X1(X1Link),
    Sap6(LegLink),
    Sap5(Sap5Link),
    Bric(BricLink),
}

thread_local! {
    static SESSION: RefCell<Session> = RefCell::new(Session::new());
    static LINK: RefCell<Option<Link>> = const { RefCell::new(None) };
    static SIM: RefCell<Option<Simulator>> = const { RefCell::new(None) };
    /// The calibration guide, while it is open.
    static GUIDE: RefCell<Option<Guide>> = const { RefCell::new(None) };
}

#[cfg(target_arch = "wasm32")]
fn fresh_ids() -> Box<dyn IdSource> {
    Box::new(crate::random_ids())
}

/// Native builds (the tests) have no browser random source: a counting sequence will do.
#[cfg(not(target_arch = "wasm32"))]
fn fresh_ids() -> Box<dyn IdSource> {
    thread_local!(static NEXT: RefCell<u64> = const { RefCell::new(1) });
    Box::new(cave_id::SeqIds::new(NEXT.with(|n| {
        let mut n = n.borrow_mut();
        *n += 1;
        *n
    })))
}

/// The open cave as the session sees it: edits go in as one undoable step of the notebook's history.
struct WasmHost<'a> {
    doc: &'a mut Document,
    ids: Box<dyn IdSource>,
}

impl Host for WasmHost<'_> {
    fn doc(&self) -> &Document {
        self.doc
    }

    fn doc_and_ids(&mut self) -> (&Document, &mut dyn IdSource) {
        (self.doc, &mut *self.ids)
    }

    fn commit(&mut self, actions: Vec<Action>) -> Result<(), String> {
        let edit = self.doc.edit(actions).map_err(|e| format!("{e:?}"))?;
        record_edit("notebook", &edit);
        Ok(())
    }
}

#[derive(Serialize)]
struct FrameLine {
    hex: String,
    from: String,
}

/// What every call answers.
#[derive(Serialize, Default)]
struct Step {
    /// Lines for the capture log.
    frames: Vec<FrameLine>,
    /// Bytes to write back to the instrument, in order.
    sends: Vec<Vec<u8>>,
    /// The session as the screen shows it.
    snapshot: Option<Snapshot>,
    /// Why the call could not be made at all (no cave open).
    error: Option<String>,
    /// False when the call was refused (the reason is in the snapshot's message).
    ok: bool,
    /// A shot is waiting for the rest of its indications: flush the link after this many ms.
    settle_ms: Option<u32>,
    /// The simulator has more shots to give.
    sim_left: bool,
    /// What the simulator is pretending, for the panel's note.
    sim_note: Option<String>,
    /// The calibration guide, while it is open.
    calibration: Option<GuideView>,
}

/// Runs `f` on the session and the open cave, and answers with the step it filled in.
fn with_session(f: impl FnOnce(&mut Session, &mut WasmHost, &mut Step)) -> String {
    let mut step = Step {
        ok: true,
        ..Step::default()
    };
    // calibration has nothing to do with the cave: the guide shows with no cave open too
    step.calibration = GUIDE.with(|g| g.borrow().as_ref().map(Guide::view));
    DOC.with(|d| {
        let mut slot = d.borrow_mut();
        let Some(doc) = slot.as_mut() else {
            step.ok = false;
            step.error = Some("Open a cave first.".into());
            return;
        };
        let mut host = WasmHost {
            doc,
            ids: fresh_ids(),
        };
        SESSION.with(|s| {
            let mut session = s.borrow_mut();
            f(&mut session, &mut host, &mut step);
            step.snapshot = Some(session.snapshot(&host));
        });
        LINK.with(|l| {
            if let Some(Link::Bric(b)) = l.borrow().as_ref()
                && b.has_pending()
            {
                step.settle_ms = Some(bric::SETTLE_MS);
            }
        });
        SIM.with(|s| {
            if let Some(sim) = s.borrow().as_ref() {
                step.sim_left = sim.upcoming().is_some();
                if sim.has_pending() {
                    step.settle_ms = Some(bric::SETTLE_MS);
                }
            }
        });
    });
    serde_json::to_string(&step).unwrap_or_else(|_| "{}".into())
}

/// Sends what a link did where it belongs: the log, the instrument, the session.
fn route(outs: Vec<LinkOut>, session: &mut Session, host: &mut WasmHost, step: &mut Step) {
    for out in outs {
        match out {
            LinkOut::Frame { hex, from } => step.frames.push(FrameLine { hex, from }),
            LinkOut::Send { bytes } => step.sends.push(bytes),
            LinkOut::Reading { reading } => session.reading(host, reading),
            LinkOut::Calibration {
                azimuth,
                inclination,
            } => GUIDE.with(|g| {
                if let Some(g) = g.borrow_mut().as_mut() {
                    g.shot(azimuth, inclination);
                }
            }),
        }
    }
}

/// Makes the session ready for this trip (an id): standing at the last station on its page.
#[wasm_bindgen]
pub fn survey_sync_trip(trip: &str) -> String {
    let Ok(trip) = trip.parse() else {
        return with_session(|_, _, step| step.ok = false);
    };
    with_session(|s, host, _| s.sync_to_trip(host, trip))
}

/// The session as the screen shows it.
#[wasm_bindgen]
pub fn survey_snapshot() -> String {
    with_session(|_, _, _| {})
}

#[derive(serde::Deserialize, Default)]
#[serde(default)]
struct SimChoice {
    device: Option<DeviceKind>,
    quirk: String,
}

/// Brings a link up. `kind` is `x1`, `sap6`, `sap5` or `bric` (the instrument has been told apart),
/// `capture` (frames only, nothing is decoded) or `sim`, a pretend instrument; for `sim`, `options` is JSON
/// `{device, quirk}`.
#[wasm_bindgen]
pub fn survey_connect(kind: &str, options: &str) -> String {
    let kind = kind.to_string();
    let choice: SimChoice = serde_json::from_str(options).unwrap_or_default();
    with_session(move |s, host, step| {
        LINK.with(|l| *l.borrow_mut() = None);
        SIM.with(|m| *m.borrow_mut() = None);
        let groups = kind != "capture";
        match kind.as_str() {
            "x1" => LINK.with(|l| {
                let mut link = X1Link::new("x1");
                link.set_tolerance(TOLERANCE.with(|t| *t.borrow()));
                *l.borrow_mut() = Some(Link::X1(link));
            }),
            "sap6" => LINK.with(|l| *l.borrow_mut() = Some(Link::Sap6(LegLink::new("sap6")))),
            "sap5" => LINK.with(|l| *l.borrow_mut() = Some(Link::Sap5(Sap5Link::new("sap5")))),
            "bric" => LINK.with(|l| *l.borrow_mut() = Some(Link::Bric(BricLink::new("bric")))),
            "sim" => {
                let device = choice.device.unwrap_or(DeviceKind::X1);
                // A fresh page starts with the splays at the first station; a survey already under way
                // carries on from where the surveyor stands.
                let fresh = s
                    .trip()
                    .and_then(|t| cave_notebook::page(host.doc(), t))
                    .is_none_or(|p| p.totals.shots == 0);
                let steps = traverse(&TraverseOpts {
                    seed: 7,
                    legs: 40,
                    backsights: true,
                    splays: 4,
                    start_splays: fresh,
                    lrud: true,
                });
                let quirks = if choice.quirk.is_empty() || choice.quirk == "none" {
                    vec![]
                } else {
                    vec![choice.quirk.clone()]
                };
                let dev = device_of(device);
                step.sim_note = Some(
                    match dev
                        .quirks
                        .iter()
                        .find(|q| q.id == choice.quirk && q.id != "none")
                    {
                        Some(q) => format!("{}, {}: {}", dev.label, q.label, q.expect),
                        None => dev.label.to_string(),
                    },
                );
                let mut sim = Simulator::new(SimOptions {
                    kind: device,
                    steps,
                    policy: FlagPolicy::Third,
                    quirks,
                });
                sim.connect();
                SIM.with(|m| *m.borrow_mut() = Some(sim));
            }
            _ => {}
        }
        s.set_leg_flag(
            kind == "x1"
                || (kind == "sim" && choice.device.unwrap_or(DeviceKind::X1) == DeviceKind::X1),
        );
        s.connected(groups);
        if matches!(kind.as_str(), "x1" | "sap6" | "sap5" | "bric") {
            // what arrives first is what the instrument had stored (the screen says when it has gone quiet)
            s.open_memory();
        } else if kind == "sim" && choice.quirk == "memory" {
            // a pretend X1 with four shots left from another day: a leg and a splay
            s.open_memory();
            for (d, a, i) in [
                (4.2, 131.0, -3.0),
                (4.21, 131.2, -3.1),
                (4.19, 130.9, -2.9),
                (1.8, 40.0, 12.0),
            ] {
                let mut r = cave_instrument::Reading::new(d, a, i, "sim");
                r.leg = Some(d > 4.0);
                s.reading(host, r);
            }
        }
    })
}

/// The instrument has gone quiet after connecting (or the surveyor has started shooting): what arrives now is live.
#[wasm_bindgen]
pub fn survey_memory_done() -> String {
    with_session(|s, _, _| s.memory_done())
}

/// The next shot is a feature shot: `symbol` (a palette key) placed where it hits, with `label` beside it; left out of the
/// legs, walls and splays.
#[wasm_bindgen]
pub fn survey_arm_feature(symbol: &str, label: &str) -> String {
    let (symbol, label) = (symbol.to_string(), label.to_string());
    with_session(move |s, _, _| s.arm_feature(&symbol, &label))
}

/// The next shot is an ordinary one again.
#[wasm_bindgen]
pub fn survey_cancel_feature() -> String {
    with_session(|s, _, _| s.cancel_feature())
}

/// Writes the shots from the instrument's memory at the station the surveyor stands at.
#[wasm_bindgen]
pub fn survey_add_stored() -> String {
    with_session(|s, host, _| s.add_stored(host))
}

/// Throws the shots from the instrument's memory away.
#[wasm_bindgen]
pub fn survey_discard_stored() -> String {
    with_session(|s, _, _| s.discard_stored())
}

/// A frame arrived from the instrument. `kind` is `frame` (an X1, SAP6 or SAP5 packet) or, for a BRIC,
/// `primary`, `meta` or `errors`.
#[wasm_bindgen]
pub fn survey_frame(kind: &str, bytes: &[u8]) -> String {
    let kind = kind.to_string();
    let bytes = bytes.to_vec();
    with_session(move |s, host, step| {
        let outs = LINK.with(|l| match l.borrow_mut().as_mut() {
            Some(Link::X1(x)) => x.on_frame(&bytes, "x1"),
            Some(Link::Sap6(x)) => x.on_frame(&bytes, "leg"),
            Some(Link::Sap5(x)) => x.on_frame(&bytes, "sap5"),
            Some(Link::Bric(x)) => BricKind::parse(&kind)
                .map(|k| x.on_frame(k, &bytes))
                .unwrap_or_default(),
            None => Vec::new(),
        });
        route(outs, s, host, step);
    })
}

/// The settling time of a BRIC shot has passed: write what has arrived of it.
#[wasm_bindgen]
pub fn survey_flush_link() -> String {
    with_session(|s, host, step| {
        let outs = LINK.with(|l| match l.borrow_mut().as_mut() {
            Some(Link::Bric(b)) => b.flush(),
            _ => Vec::new(),
        });
        let sim = SIM.with(|m| {
            m.borrow_mut()
                .as_mut()
                .map(Simulator::flush_pending)
                .unwrap_or_default()
        });
        route(outs, s, host, step);
        route(sim, s, host, step);
    })
}

/// Takes the link down: a BRIC shot still waiting for its errors is written first, and what the grouping
/// was waiting on is settled.
#[wasm_bindgen]
pub fn survey_disconnect() -> String {
    with_session(|s, host, step| {
        let outs = LINK.with(|l| match l.borrow_mut().take() {
            Some(Link::Bric(mut b)) => b.reset(),
            _ => Vec::new(),
        });
        let sim = SIM.with(|m| {
            m.borrow_mut()
                .take()
                .map(|mut sim| sim.disconnect())
                .unwrap_or_default()
        });
        route(outs, s, host, step);
        route(sim, s, host, step);
        s.disconnected(host);
    })
}

/// The link went down without being asked: whatever was held is dropped.
#[wasm_bindgen]
pub fn survey_link_down() -> String {
    with_session(|s, _, _| s.link_down())
}

/// The simulator shoots a whole station for one press: the leg, its backsight, the splays and the walls.
/// `walls` says whether the wall shots (LRUD) are taken.
#[wasm_bindgen]
pub fn survey_sim_station(walls: bool) -> String {
    with_session(move |s, host, step| {
        let backsights = s.state().backsights;
        let outs = SIM.with(|m| {
            m.borrow_mut()
                .as_mut()
                .map(|sim| sim.take_station(backsights, walls).1)
                .unwrap_or_default()
        });
        route(outs, s, host, step);
        s.settle_now(host); // the surveyor stops: nothing more is coming, so what is waiting is settled
    })
}

// ---- sweeps ----

/// Starts a sweep from the screen (`lrud` or `room`): every shot until Finish is a sweep shot at the standing station.
#[wasm_bindgen]
pub fn survey_start_sweep(kind: &str) -> String {
    let kind = cave_session::SweepKind::parse(kind).unwrap_or_default();
    with_session(move |s, host, _| s.start_sweep(host, kind))
}

/// Ends the sweep under way.
#[wasm_bindgen]
pub fn survey_finish_sweep() -> String {
    with_session(|s, _, _| s.finish_sweep())
}

/// What a sweep the instrument starts on its own (the X1's scan mode) is checked as: `lrud` or `room`.
#[wasm_bindgen]
pub fn survey_set_sweep_kind(kind: &str) -> String {
    let kind = cave_session::SweepKind::parse(kind).unwrap_or_default();
    with_session(move |s, _, _| s.set_sweep_kind(kind))
}

/// How much a sweep is asked for: `manual` (mostly sketched: the four walls do) or `digital` (the instrument's detail).
#[wasm_bindgen]
pub fn survey_set_standard(standard: &str) -> String {
    let standard = cave_session::Standard::parse(standard).unwrap_or_default();
    with_session(move |s, _, _| s.set_standard(standard))
}

thread_local!(static TOLERANCE: RefCell<cavway::Tolerance> = RefCell::new(cavway::Tolerance::default()));

/// How touchy to be about the X1's accuracy complaints: `strict` (every one), `normal`, `relaxed`.
#[wasm_bindgen]
pub fn survey_set_accuracy(level: &str) -> String {
    let t = cavway::Tolerance::parse(level).unwrap_or_default();
    TOLERANCE.with(|v| *v.borrow_mut() = t);
    LINK.with(|l| {
        if let Some(Link::X1(link)) = l.borrow_mut().as_mut() {
            link.set_tolerance(t);
        }
    });
    with_session(|_, _, _| {})
}

thread_local!(static SIM_SWEEP: RefCell<u32> = const { RefCell::new(0) });

/// One simulated sweep shot (`kind` `lrud`: a ring across a passage 4 m wide and 2 m high, going round; `room`: about
/// level, round a room 5 to 8 m across), so a sweep and its checks can be tried with no instrument. Shots go round
/// in order, so the check has gaps to name until the sweep comes all the way round. `aim` (degrees round the ring,
/// 0 right wall, 90 ceiling, 180 left wall, 270 floor) points a ring shot at one wall, as a surveyor aiming does;
/// negative goes round.
#[wasm_bindgen]
pub fn survey_sim_sweep_shot(kind: &str, aim: f64) -> String {
    let room = kind == "room";
    let n = SIM_SWEEP.with(|c| {
        let mut c = c.borrow_mut();
        *c += 1;
        *c
    });
    with_session(move |s, host, _| {
        let heading = s
            .state()
            .last
            .as_ref()
            .map(|l| l.reading.azimuth)
            .unwrap_or(0.0);
        let wobble = ((n as f64 * 12.9898).sin() * 43758.545).fract(); // 0..1, repeatable
        let (d, az, inc) = if room {
            let a = (n as f64 * 13.0 + wobble * 6.0).rem_euclid(360.0);
            let rad = 5.0 + 3.0 * (0.5 + 0.5 * (a.to_radians() * 2.0).cos());
            (rad, a, (wobble - 0.5) * 10.0)
        } else {
            // round the ring by 14 degrees a shot, looking along the passage: right wall first, then up
            let t = if aim >= 0.0 {
                aim + (wobble - 0.5) * 10.0
            } else {
                n as f64 * 14.0 + wobble * 5.0
            }
            .to_radians();
            let (w, h) = (2.0 + 0.2 * wobble, 1.0 + 0.1 * wobble);
            let (x, z) = (w * t.cos(), h * t.sin());
            let right = (heading + 90.0).to_radians();
            let v = [x * right.sin(), x * right.cos(), z];
            let flat = v[0].hypot(v[1]);
            (
                flat.hypot(v[2]),
                v[0].atan2(v[1]).to_degrees().rem_euclid(360.0),
                v[2].atan2(flat).to_degrees(),
            )
        };
        let mut r = cave_instrument::Reading::new(
            (d * 1000.0).round() / 1000.0,
            (az * 10.0).round() / 10.0,
            (inc * 10.0).round() / 10.0,
            "simulator",
        );
        r.scan = Some(true);
        s.reading(host, r);
    })
}

/// Steps back to the station before the standing one (the Previous station button).
#[wasm_bindgen]
pub fn survey_previous_station() -> String {
    with_session(|s, host, step| step.ok = s.previous_station(host))
}

/// The simulator fires one shot (the next of its script), as one press of a real instrument's button does.
#[wasm_bindgen]
pub fn survey_sim_shot() -> String {
    with_session(|s, host, step| {
        let outs = SIM.with(|m| {
            m.borrow_mut()
                .as_mut()
                .map(|sim| sim.take_shot())
                .unwrap_or_default()
        });
        route(outs, s, host, step);
    })
}

// ---- guided calibration ----

/// Opens the calibration guide (fresh): the instrument's calibration shots are followed from now on.
#[wasm_bindgen]
pub fn survey_calibration_start() -> String {
    GUIDE.with(|g| *g.borrow_mut() = Some(Guide::new()));
    with_session(|_, _, _| {})
}

/// Closes the calibration guide.
#[wasm_bindgen]
pub fn survey_calibration_stop() -> String {
    GUIDE.with(|g| *g.borrow_mut() = None);
    with_session(|_, _, _| {})
}

/// The group being taken was reset on the instrument (the X1's > button): forget its shots.
#[wasm_bindgen]
pub fn survey_calibration_reset_group() -> String {
    GUIDE.with(|g| {
        if let Some(g) = g.borrow_mut().as_mut() {
            g.reset_group();
        }
    });
    with_session(|_, _, _| {})
}

thread_local!(static SIM_CAL: RefCell<u32> = const { RefCell::new(0) });

/// A simulated calibration shot, aimed (as a surveyor following the guide would) at the next direction it asks
/// for, a little off as a hand is, so the guide can be tried with no instrument.
#[wasm_bindgen]
pub fn survey_sim_calibration_shot() -> String {
    let n = SIM_CAL.with(|c| {
        let mut c = c.borrow_mut();
        *c += 1;
        *c
    });
    GUIDE.with(|g| {
        if let Some(g) = g.borrow_mut().as_mut() {
            let v = g.view();
            // a finished group stays aimed until the next target is asked for
            let aim = if v.current_shots > 0 && v.current_shots < 4 {
                v.current.map(|c| (c.azimuth, c.inclination))
            } else {
                v.next.map(|t| (t.azimuth, t.inclination))
            };
            if let Some((az, inc)) = aim.or(Some((n as f64 * 37.0 % 360.0, 10.0))) {
                let wobble = ((n as f64 * 12.9898).sin() * 43758.545).fract() - 0.5;
                g.shot(az + wobble * 1.5, (inc + wobble).clamp(-90.0, 90.0));
            }
        }
    });
    with_session(|_, _, _| {})
}

/// Settle what is waiting as splays now, without waiting for the pause.
#[wasm_bindgen]
pub fn survey_settle_now() -> String {
    with_session(|s, host, _| s.settle_now(host))
}

/// Writes the oldest held thing.
#[wasm_bindgen]
pub fn survey_accept() -> String {
    with_session(|s, host, _| s.accept(host))
}

/// Throws the oldest held thing away.
#[wasm_bindgen]
pub fn survey_discard() -> String {
    with_session(|s, _, _| s.discard())
}

/// Takes back the last thing written.
#[wasm_bindgen]
pub fn survey_undo_last() -> String {
    with_session(|s, host, step| step.ok = s.undo_last(host))
}

/// Chooses what the next shots are: `auto`, `leg`, `splay` or `lrud`.
#[wasm_bindgen]
pub fn survey_set_mode(mode: &str) -> String {
    let mode = match mode {
        "auto" => Mode::Auto,
        "splay" => Mode::Splay,
        "lrud" => Mode::Lrud,
        _ => Mode::Leg,
    };
    with_session(move |s, host, _| s.set_mode(host, mode))
}

/// Takes backsights after each leg, or not.
#[wasm_bindgen]
pub fn survey_set_backsights(on: bool) -> String {
    with_session(move |s, _, _| s.set_backsights(on))
}

/// Writes each thing at once, or holds it for Accept.
#[wasm_bindgen]
pub fn survey_set_auto(auto: bool) -> String {
    with_session(move |s, _, _| s.set_auto(auto))
}

/// Gives up the backsight being waited for.
#[wasm_bindgen]
pub fn survey_skip_backsight() -> String {
    with_session(|s, host, _| s.skip_backsight(host))
}

/// Moves on to the next station without a shot.
#[wasm_bindgen]
pub fn survey_next_station() -> String {
    with_session(|s, host, _| s.next_station(host))
}

/// A shot read on a manual instrument and typed in (`to` empty or `-`: a splay): metres and degrees; the backsights
/// may be empty (not read). Written at once as one step; the names move on after a leg.
#[wasm_bindgen]
pub fn survey_typed_shot(
    from: &str,
    to: &str,
    distance: f64,
    azimuth: f64,
    inclination: f64,
    back_azimuth: &str,
    back_inclination: &str,
) -> String {
    let (from, to) = (from.to_string(), to.to_string());
    let num = |t: &str| t.trim().parse::<f64>().ok().filter(|v| v.is_finite());
    let measured = cave_notebook::Measured {
        distance: Some(distance),
        azimuth: Some(azimuth),
        inclination: Some(inclination),
        back_azimuth: num(back_azimuth),
        back_inclination: num(back_inclination),
    };
    with_session(move |s, host, _| {
        s.typed_shot(host, &from, &to, measured);
    })
}

/// The surveyor typed station names.
#[wasm_bindgen]
pub fn survey_set_names(from: &str, to: &str) -> String {
    let (from, to) = (from.to_string(), to.to_string());
    with_session(move |s, _, _| s.set_names(&from, &to))
}

/// Writes one passage dimension at the standing station (`side`: left, right, up or down; `value` metres, empty to clear).
#[wasm_bindgen]
pub fn survey_set_standing_wall(side: &str, value: &str) -> String {
    let side = match side {
        "left" => Side::Left,
        "right" => Side::Right,
        "up" => Side::Up,
        "down" => Side::Down,
        _ => return with_session(|_, _, step| step.ok = false),
    };
    let value = value.trim().parse::<f64>().ok();
    with_session(move |s, host, step| step.ok = s.set_standing_wall(host, side, value))
}

fn bytes_of(s: &str) -> Vec<u8> {
    s.bytes().map(|b| b & 0x7f).collect()
}

/// Everything the browser's Bluetooth transport needs to know about the instruments, and the simulator's
/// devices and their quirks, as JSON.
#[wasm_bindgen]
pub fn instrument_catalog() -> String {
    let catalog = serde_json::json!({
        "devices": devices(),
        "names": NAMES.iter().map(|n| serde_json::json!({"prefix": n.prefix, "kind": n.kind, "label": n.label})).collect::<Vec<_>>(),
        "x1": {"service": cavway::SERVICE, "write": cavway::WRITE, "notify": cavway::NOTIFY, "takeShot": cavway::command(cavway::CMD_TRIGGER), "laserOn": cavway::command(cavway::CMD_LASER_ON), "laserOff": cavway::command(cavway::CMD_LASER_OFF), "setClock": {"prefix": cavway::clock_frame(0)[..10].to_vec(), "suffix": [0x0d, 0x0a]}},
        "sap5": {"service": sap5::SERVICE, "write": sap5::WRITE, "notify": sap5::NOTIFY},
        "sap6": {"service": caveble::SERVICE, "name": caveble::NAME_CHARACTERISTIC, "command": caveble::COMMAND_CHARACTERISTIC, "leg": caveble::LEG_CHARACTERISTIC, "takeShot": [caveble::CMD_TAKE_SHOT]},
        "bric": {
            "measureService": bric::measure_service(), "primary": bric::primary(), "meta": bric::meta(), "errors": bric::errors(),
            "controlService": bric::control_service(), "control": bric::control(), "takeShot": bytes_of(bric::CMD_SHOT),
            "batteryService": "0000180f-0000-1000-8000-00805f9b34fb", "deviceInfoService": "0000180a-0000-1000-8000-00805f9b34fb",
            "settleMs": bric::SETTLE_MS,
        },
    });
    catalog.to_string()
}

/// Which instrument is this, from its advertised name and the services it offers? JSON `{kind, label, how}` or
/// `null`; the Nordic UART service alone does not say (`"nus"` is answered for it when asked via `has_nordic_uart`).
#[wasm_bindgen]
pub fn instrument_identify(name: &str, services: &str) -> String {
    let services: Vec<String> = serde_json::from_str(services).unwrap_or_default();
    let found = identify(name, &services);
    serde_json::json!({
        "identified": found,
        "nordicUart": cave_instrument::identify::has_nordic_uart(&services),
    })
    .to_string()
}

// ---- the sketchpad ----

/// The shots and passage dimensions of a trip's page, as the sketchpad's views are made of them (JSON), or `null`.
#[wasm_bindgen]
pub fn sketch_source(trip: &str) -> String {
    let Ok(trip) = trip.parse() else {
        return "null".into();
    };
    DOC.with(|d| {
        let src = d
            .borrow()
            .as_ref()
            .and_then(|doc| cave_notebook::page(doc, trip))
            .map(|p| cave_sketch::source(&p));
        serde_json::to_string(&src).unwrap_or_else(|_| "null".into())
    })
}

/// The sketchpad's views of a source (JSON): `{layout, plan, profile, section}`; `section` is for `station`
/// (empty for none).
#[wasm_bindgen]
pub fn sketch_views(source: &str, station: &str) -> String {
    let Ok(src) = serde_json::from_str::<cave_sketch::Source>(source) else {
        return "null".into();
    };
    let l = cave_sketch::layout(&src.shots);
    serde_json::json!({
        "layout": l,
        "plan": cave_sketch::plan_view(&l, &src.dims),
        "profile": cave_sketch::profile_view(&l, &src.dims),
        "section": (!station.is_empty()).then(|| cave_sketch::section_view(&l, &src.dims, station)).flatten(),
    })
    .to_string()
}

/// Hangs a stroke on the nearest station: `stations` is JSON `[{label, p}]`, `pts` JSON `[[x, y]]`, `widths`
/// JSON `[w]` or empty. Answers the stored stroke (JSON) or `null`.
#[wasm_bindgen]
pub fn sketch_anchor(stations: &str, pts: &str, kind: &str, widths: &str) -> String {
    let (Ok(stations), Ok(pts)) = (
        serde_json::from_str::<Vec<cave_sketch::Mark>>(stations),
        serde_json::from_str::<Vec<cave_sketch::Pt>>(pts),
    ) else {
        return "null".into();
    };
    let widths = serde_json::from_str::<Vec<f64>>(widths).ok();
    serde_json::to_string(&cave_sketch::anchor_stroke(&stations, &pts, kind, widths))
        .unwrap_or_else(|_| "null".into())
}

/// Where a stored stroke is now: the stroke's points in the view's metres (JSON), or `null` when its station is gone.
#[wasm_bindgen]
pub fn sketch_place(stations: &str, stroke: &str) -> String {
    let (Ok(stations), Ok(stroke)) = (
        serde_json::from_str::<Vec<cave_sketch::Mark>>(stations),
        serde_json::from_str::<cave_sketch::Anchored>(stroke),
    ) else {
        return "null".into();
    };
    serde_json::to_string(&cave_sketch::place_stroke(&stations, &stroke))
        .unwrap_or_else(|_| "null".into())
}

#[cfg(test)]
mod tests {
    use super::*;
    use cave_doc::ActorId;
    use serde_json::Value;

    fn new_cave() -> String {
        let mut ids = cave_id::SeqIds::new(1);
        let doc = cave_notebook::new_cave(ActorId(1), &mut ids, "Test", "Trip 1", "m").unwrap();
        let trip = cave_notebook::trips(&doc)[0].id.to_string();
        crate::install(doc);
        trip
    }

    fn json(s: String) -> Value {
        serde_json::from_str(&s).unwrap()
    }

    #[test]
    fn nothing_works_without_a_cave() {
        crate::DOC.with(|d| *d.borrow_mut() = None);
        let v = json(survey_snapshot());
        assert_eq!(v["ok"], false);
        assert!(v["error"].as_str().unwrap().contains("Open a cave"));
    }

    #[test]
    fn a_simulated_survey_lands_in_the_notebook_and_the_sketch() {
        let trip = new_cave();
        let v = json(survey_sync_trip(&trip));
        assert_eq!(v["snapshot"]["state"]["from"], "A1");
        let v = json(survey_connect("sim", r#"{"device":"x1","quirk":"none"}"#));
        assert_eq!(v["snapshot"]["groups_legs"], true);
        assert_eq!(v["snapshot"]["state"]["mode"], "auto");
        assert!(v["sim_note"].as_str().unwrap().contains("Cavway X1"));
        json(survey_set_backsights(true));
        let mut v = Value::Null;
        for _ in 0..3 {
            v = json(survey_sim_station(true));
        }
        assert_eq!(v["snapshot"]["message"], "");
        assert_eq!(v["snapshot"]["state"]["from"], "A4");
        assert!(v["snapshot"]["log"].as_array().unwrap().len() > 10);
        assert_eq!(v["sim_left"], true);
        // The notebook has it, as ordinary undoable edits.
        let page = cave_wasm_page(&trip);
        assert!(page["totals"]["shots"].as_u64().unwrap() >= 3, "{page}");
        // The sketchpad reads it straight from the document.
        let src = crate::survey::sketch_source(&trip);
        let views = json(sketch_views(&src, "A3"));
        assert!(views["layout"]["chain"].as_array().unwrap().len() >= 4);
        assert!(
            !views["plan"]["walls"].as_array().unwrap().is_empty(),
            "the walls came from the passage dimensions"
        );
        assert!(views["section"]["outline"].is_array());
        // Undo takes the last thing back.
        let before = v["snapshot"]["log"].as_array().unwrap().len();
        let v = json(survey_undo_last());
        assert_eq!(v["ok"], true);
        assert_eq!(v["snapshot"]["log"].as_array().unwrap().len(), before - 1);
        json(survey_disconnect());
    }

    fn cave_wasm_page(trip: &str) -> Value {
        json(crate::notebook_page(trip))
    }

    #[test]
    fn a_real_packet_is_decoded_acknowledged_and_written() {
        let trip = new_cave();
        json(survey_sync_trip(&trip));
        json(survey_connect("x1", "{}"));
        json(survey_memory_done()); // the instrument had nothing stored: what comes now is live
        let packet = cavway::encode_packet(&cavway::PacketSpec {
            distance: 6.5,
            azimuth: 120.0,
            inclination: -4.0,
            leg: true,
            time: 5,
            ..cavway::PacketSpec::default()
        });
        let v = json(survey_frame("frame", &packet));
        assert_eq!(
            v["sends"].as_array().unwrap().len(),
            1,
            "the packet is acknowledged"
        );
        assert!(!v["frames"].as_array().unwrap().is_empty());
        // A flagged shot is a leg at once.
        assert_eq!(v["snapshot"]["log"][0]["label"], "A1 to A2");
        // The same packet again is acknowledged again but written once.
        let v = json(survey_frame("frame", &packet));
        assert_eq!(v["sends"].as_array().unwrap().len(), 1);
        assert_eq!(v["snapshot"]["log"].as_array().unwrap().len(), 1);
    }

    #[test]
    fn stored_shots_wait_and_a_marked_splay_keeps_its_class() {
        let trip = new_cave();
        json(survey_sync_trip(&trip));
        json(survey_connect("x1", "{}"));
        let packet = |d: f64, mark| {
            cavway::encode_packet(&cavway::PacketSpec {
                distance: d,
                azimuth: 30.0,
                inclination: 2.0,
                mark,
                time: 9,
                ..cavway::PacketSpec::default()
            })
        };
        // sent as it connects: acknowledged but kept aside
        let v = json(survey_frame(
            "frame",
            &packet(2.0, cave_instrument::Mark::None),
        ));
        assert_eq!(v["sends"].as_array().unwrap().len(), 1);
        assert_eq!(v["snapshot"]["stored"].as_array().unwrap().len(), 1);
        assert!(v["snapshot"]["log"].as_array().unwrap().is_empty());
        let v = json(survey_memory_done());
        assert_eq!(v["snapshot"]["reading_memory"], false);
        // live: a splay marked Feature on the X1 is written with its class
        json(survey_frame(
            "frame",
            &packet(3.3, cave_instrument::Mark::Feature),
        ));
        let v = json(survey_settle_now());
        assert_eq!(v["snapshot"]["log"].as_array().unwrap().len(), 1);
        let scene: Value = json(crate::scene(false, "{}"));
        assert!(
            scene["types"].to_string().contains("splay-feature"),
            "{}",
            scene["types"]
        );
        // discarding the stored one writes nothing more
        let v = json(survey_discard_stored());
        assert!(v["snapshot"]["stored"].as_array().unwrap().is_empty());
        assert_eq!(v["snapshot"]["log"].as_array().unwrap().len(), 1);
    }

    #[test]
    fn a_feature_shot_places_a_symbol_and_writes_nothing() {
        let trip = new_cave();
        json(survey_sync_trip(&trip));
        json(survey_connect("x1", "{}"));
        json(survey_memory_done());
        let rows_before = cave_wasm_page(&trip)["rows"].as_array().unwrap().len();
        let v = json(survey_arm_feature("sym-bat", "Bat roost"));
        assert_eq!(v["snapshot"]["feature"]["symbol"], "sym-bat");
        let packet = cavway::encode_packet(&cavway::PacketSpec {
            distance: 4.0,
            azimuth: 90.0,
            inclination: 0.0,
            time: 3,
            ..cavway::PacketSpec::default()
        });
        let v = json(survey_frame("frame", &packet));
        assert!(
            v["snapshot"]["log"].as_array().unwrap().is_empty(),
            "no shot written"
        );
        assert!(v["snapshot"]["feature"].is_null(), "used up");
        let hit = &v["snapshot"]["feature_hits"][0];
        assert_eq!(hit["symbol"], "sym-bat");
        assert_eq!(hit["label"], "Bat roost");
        assert!(
            (hit["offset"][0].as_f64().unwrap() - 4.0).abs() < 1e-6,
            "{hit}"
        );
        assert_eq!(
            cave_wasm_page(&trip)["rows"].as_array().unwrap().len(),
            rows_before,
            "the notebook is untouched"
        );
        // the next shot is an ordinary splay again
        let packet = cavway::encode_packet(&cavway::PacketSpec {
            distance: 2.0,
            azimuth: 200.0,
            inclination: 0.0,
            time: 4,
            ..cavway::PacketSpec::default()
        });
        json(survey_frame("frame", &packet));
        let v = json(survey_settle_now());
        assert_eq!(v["snapshot"]["log"][0]["kind"], "splay");
    }

    #[test]
    fn a_bric_shot_waits_for_its_flush() {
        let trip = new_cave();
        json(survey_sync_trip(&trip));
        json(survey_connect("bric", "{}"));
        json(survey_memory_done());
        let (p, m, _) = bric::encode_shot(&bric::ShotSpec {
            distance: 5.0,
            azimuth: 100.0,
            inclination: 2.0,
            index: 1,
            dip: 60.0,
            time: bric::Time {
                year: 2026,
                month: 10,
                day: 14,
                ..Default::default()
            },
            ..Default::default()
        });
        let v = json(survey_frame("primary", &p));
        assert_eq!(
            v["settle_ms"],
            bric::SETTLE_MS,
            "the transport is asked to flush after the settling time"
        );
        json(survey_frame("meta", &m));
        let v = json(survey_flush_link());
        assert!(v["settle_ms"].is_null());
        assert_eq!(
            v["snapshot"]["log"][0]["kind"], "splay",
            "one shot so far: a splay until two more make it a leg"
        );
    }

    #[test]
    fn the_catalog_names_every_instrument() {
        let c = json(instrument_catalog());
        for k in ["x1", "sap5", "sap6", "bric"] {
            assert!(c[k].is_object(), "{k}");
        }
        assert_eq!(c["devices"].as_array().unwrap().len(), 4);
        assert!(
            c["names"]
                .as_array()
                .unwrap()
                .iter()
                .any(|n| n["prefix"] == "CavwayX1-")
        );
        assert_eq!(
            c["bric"]["takeShot"],
            serde_json::json!([115, 104, 111, 116])
        );
        let id = json(instrument_identify("CavwayX1-0042", "[]"));
        assert_eq!(id["identified"]["kind"], "x1");
        let id = json(instrument_identify(
            "",
            r#"["6E400001-B5A3-F393-E0A9-E50E24DCCA9E"]"#,
        ));
        assert!(id["identified"].is_null() && id["nordicUart"] == true);
    }

    #[test]
    fn strokes_are_anchored_and_placed_through_json() {
        let stations = r#"[{"label":"A","p":[0,0]},{"label":"B","p":[10,0]}]"#;
        let a = sketch_anchor(stations, "[[9,1],[10,2]]", "wall", "[1,1.2]");
        let v = json(a.clone());
        assert_eq!(v["anchor"], "B");
        let moved = r#"[{"label":"A","p":[0,0]},{"label":"B","p":[20,5]}]"#;
        let placed = json(sketch_place(moved, &a));
        assert_eq!(placed[0], serde_json::json!([19.0, 6.0]));
        assert_eq!(sketch_place(r#"[{"label":"A","p":[0,0]}]"#, &a), "null");
    }
}
