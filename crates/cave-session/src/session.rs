//! The live Survey session: ties what an instrument sends to the notebook. Readings come in (single shots
//! from a manual instrument, or the X1-style grouping done by [`LegAssembler`]); [`crate::rules`] decides
//! what each is; this writes it to the notebook as ONE undoable edit per shot, keeps the log, the held
//! readings and the walls waiting for a station to get its line, and says where the surveyor stands.
//!
//! Nothing here is stored in the cave: the session (where the surveyor stands, the mode, the log) is view
//! state rebuilt from the notebook page when a trip is opened. The notebook is reached only through
//! [`Host`], so the whole session runs natively in tests.

use crate::rules::{
    self, Decision, Mode, Plan, PlanKind, SessionState, advance, applied, decide, decide_event,
    next_step, skip_back, standing, start, with_mode,
};
use cave_doc::{Action, Document, Field};
use cave_id::{Id, IdSource};
use cave_instrument::legs::{LegAssembler, LegEvent};
use cave_instrument::{Mark, Reading, Side};
use cave_notebook::{
    EditError, Measured, Reading as Cell, add_measured_shot, remove_shot, set_readings,
    set_station_wall, set_station_walls, station_named, station_walls, stations_in_use,
    suggest_next_prefixed,
};
use cave_sweep::{Check, Kind as SweepKind, Standard, splay_vector};
use serde::Serialize;
use std::collections::{BTreeMap, HashSet};

/// What the session needs of the open cave. The wasm layer fills it with the live document and its undo
/// history; tests fill it with a plain document.
pub trait Host {
    /// The open cave.
    fn doc(&self) -> &Document;
    /// The open cave and where new ids come from, together (the borrow checker will not lend them apart).
    fn doc_and_ids(&mut self) -> (&Document, &mut dyn IdSource);
    /// Applies `actions` as one undoable edit.
    fn commit(&mut self, actions: Vec<Action>) -> Result<(), String>;
}

/// Something to write: a single reading (the surveyor says what it is) or an event from the grouping.
#[derive(Clone, Debug, PartialEq)]
pub enum Incoming {
    /// One shot from a manual instrument.
    Single(Reading),
    /// What the leg grouping settled.
    Event(LegEvent),
}

/// Where a written thing is, so it can be taken back or refined.
#[derive(Clone, Debug, PartialEq)]
pub enum Target {
    /// A shot on the page (a leg or splay it made, or the foresight a backsight completed).
    Shot(Id),
    /// A wall dimension of a station.
    Wall {
        /// The station.
        station: String,
        /// The wall.
        side: Side,
    },
}

/// What the session keeps about each thing written: enough to show it, to take it back, and to update it.
#[derive(Clone, Debug)]
pub struct Entry {
    /// A counter, for list keys.
    pub n: u32,
    /// What sort of thing.
    pub kind: PlanKind,
    /// Where it was written, as a surveyor would say it (`A3 to A4`, `splay at A4`, `backsight A4 to A3`).
    pub label: String,
    /// The reading written.
    pub reading: Reading,
    /// Where.
    pub target: Target,
    /// Worth a look.
    pub warnings: Vec<String>,
    /// Where the surveyor stood before it, so undoing it puts them back.
    pub before: SessionState,
    /// The instrument's group, for a leg that may still gain shots.
    pub group: Option<u32>,
}

/// An [`Entry`] as the screen shows it.
#[derive(Clone, Debug, Serialize)]
pub struct EntryView {
    /// List key.
    pub n: u32,
    /// What sort of thing.
    pub kind: PlanKind,
    /// Where it was written.
    pub label: String,
    /// The reading written.
    pub reading: Reading,
    /// Worth a look.
    pub warnings: Vec<String>,
    /// The shot written (an id), when it made one: for the screen to find it on the map.
    pub shot: Option<String>,
}

/// A feature shot waiting for its shot.
#[derive(Clone, Debug, Serialize)]
pub struct FeatureArm {
    /// The symbol (a palette key, `sym-…`).
    pub symbol: String,
    /// The words beside it.
    pub label: String,
}

/// Where a feature shot hit, for the screen to place its symbol.
#[derive(Clone, Debug, Serialize)]
pub struct FeatureHit {
    /// A counter: each hit is placed once.
    pub n: u32,
    /// The station it was shot from.
    pub station: String,
    /// From the station to the hit, metres: east, north, up (true north).
    pub offset: [f64; 3],
    /// The symbol (a palette key, `sym-…`).
    pub symbol: String,
    /// The words beside it.
    pub label: String,
}

/// Why a shot is held when no trip is open.
const NO_TRIP_HELD: &str = "No trip is open: the shots wait here.";

/// A held thing as the screen shows it, for the Accept card.
#[derive(Clone, Debug, Serialize)]
pub struct HeldView {
    /// What accepting it would do.
    pub text: String,
    /// Worth a look.
    pub warnings: Vec<String>,
    /// Why it cannot be written at all.
    pub reject: Option<String>,
    /// The reading.
    pub reading: Option<Reading>,
}

/// The passage dimensions at the station the surveyor stands at.
#[derive(Clone, Debug, Serialize)]
pub struct StandingWalls {
    /// The station.
    pub station: String,
    /// Left, metres.
    pub left: Option<f64>,
    /// Right, metres.
    pub right: Option<f64>,
    /// Up, metres.
    pub up: Option<f64>,
    /// Down, metres.
    pub down: Option<f64>,
}

/// Everything the screen shows of the session.
#[derive(Clone, Debug, Serialize)]
pub struct Snapshot {
    /// The trip this session was set up for (an id), if any.
    pub trip: Option<Id>,
    /// Where the surveyor stands and what they are doing.
    pub state: SessionState,
    /// What to do next, in plain words.
    pub instruction: String,
    /// The station the surveyor is physically at (the new one while a backsight is awaited).
    pub standing: String,
    /// The id of the standing station once it is in the cave (the station the notebook writes to under that label);
    /// `None` before its first shot. A photo taken there goes to this id, never to another station with the label.
    pub standing_station: Option<Id>,
    /// Write each thing at once (default, as TopoDroid does) or hold it for an Accept.
    pub auto: bool,
    /// The instrument sends single shots that must be grouped (an X1).
    pub groups_legs: bool,
    /// Things waiting for Accept (only when `auto` is off), oldest first.
    pub held: Vec<HeldView>,
    /// Close shots the grouping is holding while it waits to see if they become a leg (0, 1 or 2).
    pub waiting: usize,
    /// The latest reading, written or not, for the big display.
    pub last: Option<Reading>,
    /// The next shot will be a feature shot: its symbol and label.
    pub feature: Option<FeatureArm>,
    /// Feature shots taken lately (the last 20), newest last: each places its symbol once.
    pub feature_hits: Vec<FeatureHit>,
    /// Shots the instrument had stored and sent as it connected (taken before this link, maybe days ago): kept
    /// out of the notebook until the surveyor adds them at a station or discards them. Oldest first.
    pub stored: Vec<Reading>,
    /// The instrument has just connected and may still be sending what it had stored.
    pub reading_memory: bool,
    /// The last 50 things written, oldest first.
    pub log: Vec<EntryView>,
    /// Why the last thing was refused (or the last edit failed). Empty when all is well.
    pub message: String,
    /// Worth a look about the last thing written.
    pub warnings: Vec<String>,
    /// The passage dimensions at the standing station, once the page has a line for it.
    pub standing_walls: Option<StandingWalls>,
    /// How many edits the session has made to the cave: the screen refreshes when it grows.
    pub edits: u64,
    /// The sweep being taken, with its live check.
    pub sweep: Option<SweepView>,
    /// The sweep finished last, with how it ended up.
    pub last_sweep: Option<SweepView>,
    /// What a sweep the instrument starts on its own is checked as (the surveyor's choice).
    pub sweep_kind: SweepKind,
    /// How much a sweep is asked for: Manual (mostly sketched, four walls do) or Digital (the instrument's detail).
    pub standard: Standard,
}

/// A sweep as the screen shows it.
#[derive(Clone, Debug, Serialize)]
pub struct SweepView {
    /// The station it is shot at.
    pub station: String,
    /// Started from the screen (every shot until Finish is a sweep shot), not by the instrument's scan mode.
    pub armed: bool,
    /// How it stands.
    pub check: Check,
}

/// A sweep being taken.
#[derive(Clone, Debug)]
struct SweepPlan {
    kind: SweepKind,
    station: String,
    armed: bool,
    /// The shots so far, as vectors from the station (metres; compass as the instrument gave it).
    vectors: Vec<[f64; 3]>,
}

fn describe(e: EditError) -> String {
    match e {
        EditError::NoSuchTrip => "There is no such trip.".into(),
        EditError::NoSuchShot => "That shot is no longer on the page.".into(),
        EditError::NoSuchStation => "There is no such station.".into(),
        EditError::Invalid(why) => {
            let mut s = why.to_string();
            if let Some(c) = s.get_mut(0..1) {
                c.make_ascii_uppercase();
            }
            s
        }
        EditError::NameTaken => "Another station already has that name.".into(),
        EditError::StartWallsTaken(trip) => {
            format!("{trip} already has walls for its start station.")
        }
    }
}

fn nb_side(s: Side) -> cave_notebook::Side {
    match s {
        Side::Left => cave_notebook::Side::Left,
        Side::Right => cave_notebook::Side::Right,
        Side::Up => cave_notebook::Side::Up,
        Side::Down => cave_notebook::Side::Down,
    }
}

fn side_index(s: Side) -> usize {
    match s {
        Side::Left => 0,
        Side::Right => 1,
        Side::Up => 2,
        Side::Down => 3,
    }
}

const SIDES: [Side; 4] = [Side::Left, Side::Right, Side::Up, Side::Down];

/// How many things the log keeps.
const LOG_LIMIT: usize = 50;

/// The live session.
pub struct Session {
    trip: Option<Id>,
    state: SessionState,
    auto: bool,
    groups_legs: bool,
    /// The instrument says itself which shots are a leg: only its word makes one.
    leg_flag: bool,
    held: Vec<Incoming>,
    assembler: LegAssembler,
    /// The shots each leg not written yet was made of, by its group: they were written or held as splays.
    parts: BTreeMap<u32, Vec<Reading>>,
    /// Goes into the next edit with what that writes (a leg takes its splays off the page in one step).
    with_next: Vec<Action>,
    last: Option<Reading>,
    log: Vec<Entry>,
    counter: u32,
    message: String,
    warnings: Vec<String>,
    /// Wall dimensions shot at a station that has no line on the page yet (before its first leg), by station
    /// name: written once it has one. `None` inside is untouched, `Some(None)` a clear.
    pending: BTreeMap<(Id, String), [Option<Option<f64>>; 4]>,
    edits: u64,
    /// The sweep being taken (an instrument's scan mode): its id (its first shot's) and the station it is at.
    sweep: Option<(String, String)>,
    /// The sweep being checked, if one is under way.
    plan: Option<SweepPlan>,
    /// The sweep finished last.
    last_sweep: Option<SweepView>,
    /// What a sweep the instrument starts is checked as.
    sweep_kind: SweepKind,
    /// How much a sweep is asked for.
    standard: Standard,
    /// The last leg written: the station it arrives at and its direction (for which way the passage runs there).
    passage: Option<(String, [f64; 3])>,
    /// Shots from the instrument's memory, waiting for the surveyor (see [`Snapshot::stored`]).
    stored: Vec<Reading>,
    /// What arrives now is from the instrument's memory, not a shot just taken.
    memory_open: bool,
    /// The next shot is a feature shot: its symbol and label.
    feature: Option<(String, String)>,
    /// The feature shots taken lately, for the screen to place their symbols.
    feature_hits: Vec<FeatureHit>,
}

impl Default for Session {
    fn default() -> Self {
        Self::new()
    }
}

struct Written {
    target: Target,
    label: String,
}

impl Session {
    /// A session with no trip yet.
    pub fn new() -> Self {
        Session {
            trip: None,
            state: start("", &HashSet::new(), None),
            auto: true,
            groups_legs: false,
            leg_flag: false,
            parts: BTreeMap::new(),
            with_next: Vec::new(),
            held: Vec::new(),
            assembler: LegAssembler::new(),
            last: None,
            log: Vec::new(),
            counter: 0,
            message: String::new(),
            warnings: Vec::new(),
            pending: BTreeMap::new(),
            edits: 0,
            sweep: None,
            plan: None,
            last_sweep: None,
            sweep_kind: SweepKind::Lrud,
            standard: Standard::Digital,
            passage: None,
            stored: Vec::new(),
            memory_open: false,
            feature: None,
            feature_hits: Vec::new(),
        }
    }

    /// Where the surveyor stands and what they are doing.
    pub fn state(&self) -> &SessionState {
        &self.state
    }

    /// The trip this session was set up for.
    pub fn trip(&self) -> Option<Id> {
        self.trip
    }

    /// Sets the session up for `trip`: standing at the last station on its page, or on an empty page at the trip's
    /// start station (else `A1`, or `<prefix>1` with a prefix), keeping the surveyor's mode and backsight choice. The next
    /// name follows the trip's station prefix. Called again for the same trip it only takes up a changed prefix.
    pub fn sync_to_trip(&mut self, host: &dyn Host, trip: Id) {
        let doc = host.doc();
        let prefix = doc
            .entity(trip)
            .map(|t| t.text(Field::TripPrefix))
            .unwrap_or_default();
        if self.trip == Some(trip) {
            // the trip sheet changed the start station of a trip with nothing on its page yet: stand there
            let page = cave_notebook::page(doc, trip);
            let empty = page.as_ref().is_some_and(|p| {
                !p.rows
                    .iter()
                    .any(|r| r.kind == cave_notebook::RowKind::Station)
            });
            let begin = page.map(|p| p.start_label).unwrap_or_default();
            let moved = empty
                && self.state.awaiting.is_none()
                && !begin.is_empty()
                && begin != self.state.from;
            if moved {
                self.state.from = begin;
            }
            // the trip sheet changed the prefix: the next name follows it from now on
            if prefix != self.state.prefix || moved {
                self.state.prefix = prefix;
                if self.state.awaiting.is_none() {
                    let mut names = stations_in_use(doc);
                    names.insert(self.state.from.trim().to_string());
                    self.state.to =
                        suggest_next_prefixed(&self.state.from, &self.state.prefix, &names);
                }
            }
            return;
        }
        // shots that came before any trip was open wait for Accept on this one
        let waiting = self.trip.is_none();
        self.trip = Some(trip);
        let page = cave_notebook::page(doc, trip);
        let last = page.as_ref().and_then(|p| {
            p.rows
                .iter()
                .rev()
                .find(|r| r.kind == cave_notebook::RowKind::Station)
                .map(|r| r.label.clone())
        });
        let begin = page
            .as_ref()
            .map(|p| p.start_label.clone())
            .filter(|l| !l.is_empty());
        let first = last.or(begin).unwrap_or_else(|| {
            if prefix.is_empty() {
                "A1".to_string()
            } else {
                format!("{prefix}1")
            }
        });
        let taken = stations_in_use(doc);
        self.state = start(
            &first,
            &taken,
            Some((self.state.mode, self.state.backsights)),
        );
        let mut names = taken;
        names.insert(first.clone());
        self.state.to = suggest_next_prefixed(&first, &prefix, &names);
        self.state.prefix = prefix;
        self.log.clear();
        self.message.clear();
        self.warnings.clear();
        if !waiting {
            self.held.clear();
            self.parts.clear();
            self.assembler.reset();
        }
    }

    /// The surveyor typed new station names: where they stand and where the next leg goes.
    pub fn set_names(&mut self, from: &str, to: &str) {
        self.state.from = from.to_string();
        self.state.to = to.to_string();
    }

    /// Chooses between writing each thing at once and holding it for Accept.
    pub fn set_auto(&mut self, auto: bool) {
        self.auto = auto;
    }

    /// A link came up. An instrument that groups its own legs (an X1) says what each shot is; any other is
    /// told by the surveyor.
    pub fn connected(&mut self, groups_legs: bool) {
        self.pending.clear();
        self.groups_legs = groups_legs;
        self.state.mode = if groups_legs {
            Mode::Auto
        } else if self.state.mode == Mode::Auto {
            Mode::Leg
        } else {
            self.state.mode
        };
        self.assembler.reset_waiting();
    }

    /// Whether the instrument flags its legs (the X1). Then only its flag makes a leg; otherwise three close shots do.
    pub fn set_leg_flag(&mut self, on: bool) {
        self.leg_flag = on;
    }

    /// The next shot (from the screen or the instrument's own button) is a feature shot: it points at something worth
    /// a symbol, and places it: it is not written to the notebook, so it is no leg, wall or splay.
    pub fn arm_feature(&mut self, symbol: &str, label: &str) {
        self.feature = Some((symbol.trim().to_string(), label.trim().to_string()));
    }

    /// The next shot is an ordinary one again.
    pub fn cancel_feature(&mut self) {
        self.feature = None;
    }

    /// A feature shot places a symbol, nothing more: no shot is written to the notebook, so no survey format ever sees
    /// it. Where it hit is worked out here (true bearing: the trip's declination applied) and handed to the screen.
    fn write_feature(&mut self, host: &mut dyn Host, r: &Reading, symbol: &str, label: &str) {
        let from = standing(&self.state);
        if from.trim().is_empty() {
            self.fail("Name the station you are at first.");
            return;
        }
        let declination = self
            .trip
            .and_then(|t| cave_notebook::page(host.doc(), t))
            .and_then(|p| p.declination)
            .unwrap_or(0.0);
        let v = splay_vector(r.distance, r.azimuth + declination, r.inclination);
        self.counter += 1;
        self.feature_hits.push(FeatureHit {
            n: self.counter,
            station: from.trim().to_string(),
            offset: v,
            symbol: symbol.to_string(),
            label: label.to_string(),
        });
        if self.feature_hits.len() > 20 {
            self.feature_hits.remove(0);
        }
        self.message.clear();
        self.warnings.clear();
    }

    /// A real instrument connected: what it sends before [`Session::memory_done`] is what it had stored (shots
    /// taken while nothing was connected, perhaps another day), so it is kept aside, not written at the station
    /// the surveyor happens to stand at now. Stored shots kept from an earlier connection stay.
    pub fn open_memory(&mut self) {
        self.memory_open = true;
    }

    /// The instrument has gone quiet after connecting, or the surveyor has started shooting: what arrives from
    /// now on is live.
    pub fn memory_done(&mut self) {
        self.memory_open = false;
    }

    /// Writes the stored shots at the station the surveyor stands at, in the order they were taken, as if they
    /// had just been shot (three close ones still make a leg).
    pub fn add_stored(&mut self, host: &mut dyn Host) {
        self.memory_open = false;
        let stored = std::mem::take(&mut self.stored);
        if stored.is_empty() {
            return;
        }
        for r in stored {
            self.reading(host, r);
        }
        if self.groups_legs {
            self.settle_now(host);
        }
    }

    /// Throws the stored shots away (they stay in the instrument's own memory).
    pub fn discard_stored(&mut self) {
        self.stored.clear();
    }

    /// The link went down (idle, error, unsupported): nothing held survives it.
    /// (except what waits for a trip to be opened: it is nowhere else).
    pub fn link_down(&mut self) {
        if self.trip.is_some() {
            self.held.clear();
        }
    }

    /// Disconnecting: what the grouping was waiting on is settled first.
    pub fn disconnected(&mut self, host: &mut dyn Host) {
        if self.groups_legs {
            self.settle_now(host);
        }
        if self.trip.is_some() {
            self.held.clear();
        }
    }

    fn fail(&mut self, m: &str) -> bool {
        if !m.is_empty() {
            self.message = m.to_string();
        }
        false
    }

    fn names(host: &dyn Host) -> HashSet<String> {
        stations_in_use(host.doc())
    }

    fn commit_actions(
        &mut self,
        host: &mut dyn Host,
        mut actions: Vec<Action>,
    ) -> Result<(), String> {
        actions.append(&mut self.with_next);
        if actions.is_empty() {
            return Ok(());
        }
        host.commit(actions)?;
        self.edits += 1;
        Ok(())
    }

    /// Sets one wall dimension of a station. At a station with no line yet it waits ([`Self::flush_walls`]).
    fn set_wall(
        &mut self,
        host: &mut dyn Host,
        trip: Id,
        station: &str,
        side: Side,
        value: Option<f64>,
    ) -> Result<(), String> {
        match set_station_wall(host.doc(), trip, station, nb_side(side), value).map_err(describe)? {
            Some(actions) => self.commit_actions(host, actions),
            None => {
                self.pending.entry((trip, station.to_string())).or_default()[side_index(side)] =
                    Some(value);
                Ok(())
            }
        }
    }

    /// Writes the dimensions that were waiting for a station to get its line, all of a station's in one edit.
    fn flush_walls(&mut self, host: &mut dyn Host, trip: Id) {
        let waiting: Vec<(String, [Option<Option<f64>>; 4])> = self
            .pending
            .iter()
            .filter(|((t, _), _)| *t == trip)
            .map(|((_, s), p)| (s.clone(), *p))
            .collect();
        for (station, patch) in waiting {
            let changes: Vec<(cave_notebook::Side, Option<f64>)> = SIDES
                .iter()
                .filter_map(|s| patch[side_index(*s)].map(|v| (nb_side(*s), v)))
                .collect();
            let Ok(Some(actions)) = set_station_walls(host.doc(), trip, &station, &changes) else {
                continue; // still no line for it
            };
            if self.commit_actions(host, actions).is_ok() {
                self.pending.remove(&(trip, station));
            }
        }
    }

    fn write(
        &mut self,
        host: &mut dyn Host,
        trip: Id,
        plan: &Plan,
        base: &SessionState,
    ) -> Result<Written, String> {
        match plan {
            Plan::Back { shot, reading } => {
                let actions = set_readings(
                    host.doc(),
                    *shot,
                    &[
                        (Cell::AzimuthBs, Some(reading.azimuth)),
                        (Cell::InclinationBs, Some(reading.inclination)),
                    ],
                )
                .map_err(describe)?;
                self.commit_actions(host, actions)?;
                Ok(Written {
                    target: Target::Shot(*shot),
                    label: format!("backsight {} to {}", base.to.trim(), base.from.trim()),
                })
            }
            Plan::Lrud {
                station,
                side,
                reading,
            } => {
                self.set_wall(host, trip, station, *side, Some(reading.distance))?;
                Ok(Written {
                    target: Target::Wall {
                        station: station.clone(),
                        side: *side,
                    },
                    label: format!("{} wall at {station}", side_name(*side)),
                })
            }
            Plan::Leg { from, to, reading } => self.add_shot(host, trip, from, to, false, reading),
            Plan::Splay { from, reading } => self.add_shot(host, trip, from, "", true, reading),
        }
    }

    fn add_shot(
        &mut self,
        host: &mut dyn Host,
        trip: Id,
        from: &str,
        to: &str,
        splay: bool,
        r: &Reading,
    ) -> Result<Written, String> {
        let measured = Measured {
            distance: Some(r.distance),
            azimuth: Some(r.azimuth),
            inclination: Some(r.inclination),
            ..Measured::default()
        };
        let (doc, ids) = host.doc_and_ids();
        let (shot, mut actions) =
            add_measured_shot(doc, ids, trip, from, to, splay, measured).map_err(describe)?;
        // A sweep's splays carry the sweep's id: a new sweep at its first shot, at another station, or after any
        // other shot; one sweep otherwise.
        if splay && r.scan == Some(true) {
            let same = self.sweep.as_ref().is_some_and(|(_, at)| at == from)
                && r.sweep_start != Some(true);
            if !same {
                self.sweep = Some((shot.to_string(), from.to_string()));
            }
            if let Some((id, _)) = &self.sweep {
                actions.push(Action::Set {
                    id: shot,
                    field: cave_doc::Field::ShotSweep,
                    value: cave_doc::Value::Text(id.clone()),
                });
            }
        } else {
            self.sweep = None;
        }
        // the class the surveyor gave the shot on the instrument (its M button while the laser is on)
        if let Some(class) = match r.mark {
            Some(Mark::Feature) => Some("feature"),
            Some(Mark::Ridge) => Some("ridge"),
            Some(Mark::Generic) => Some("generic"),
            Some(Mark::Backsight) if splay => Some("backsight"),
            _ => None,
        } {
            actions.push(Action::Set {
                id: shot,
                field: cave_doc::Field::ShotClass,
                value: cave_doc::Value::Text(class.into()),
            });
        }
        self.commit_actions(host, actions)?;
        if !splay {
            self.passage = Some((
                to.to_string(),
                splay_vector(r.distance, r.azimuth, r.inclination),
            ));
        }
        Ok(Written {
            target: Target::Shot(shot),
            label: if splay {
                format!("splay at {from}")
            } else {
                format!("{from} to {to}")
            },
        })
    }

    /// Writes one thing to the notebook. Returns true when it was written (or an earlier leg was refined).
    pub fn commit(&mut self, host: &mut dyn Host, incoming: &Incoming) -> bool {
        let Some(trip) = self.trip else {
            return self.fail("No trip to write to: choose one in the Notebook.");
        };
        if let Incoming::Event(LegEvent::LegUpdate { group, reading, .. }) = incoming {
            return self.refine(host, trip, *group, reading);
        }
        let group = match incoming {
            Incoming::Event(LegEvent::Leg { group, .. }) => Some(*group),
            _ => None,
        };
        let stood = self.state.clone();
        let splays = group.map_or_else(Vec::new, |g| self.gather(host, g));
        let taken = Self::names(host);
        let (base, decision) = match incoming {
            Incoming::Single(r) => (self.state.clone(), decide(&self.state, r)),
            Incoming::Event(e) => decide_event(&self.state, e, &taken),
        };
        let Decision {
            plan,
            reject,
            warnings,
        } = decision;
        let Some(plan) = plan else {
            self.with_next.clear();
            self.state = stood;
            return self.fail(&reject.unwrap_or_else(|| "That reading cannot be used.".into()));
        };
        let written = match self.write(host, trip, &plan, &base) {
            Ok(w) => w,
            Err(e) => {
                self.with_next.clear();
                self.state = stood;
                return self.fail(&e);
            }
        };
        self.log.retain(|e| !splays.contains(&e.n));
        if let Some(g) = group {
            self.parts.remove(&g);
        }
        self.counter += 1;
        let entry = Entry {
            n: self.counter,
            kind: plan.kind(),
            label: written.label,
            reading: plan.reading().clone(),
            target: written.target.clone(),
            warnings: warnings.clone(),
            before: self.state.clone(),
            group,
        };
        let shot = match &written.target {
            Target::Shot(id) => Some(*id),
            Target::Wall { .. } => None,
        };
        self.state = applied(&base, &plan, shot, &Self::names(host));
        self.log.push(entry);
        if self.log.len() > LOG_LIMIT {
            self.log.remove(0);
        }
        self.warnings = warnings;
        self.message.clear();
        self.flush_walls(host, trip);
        true
    }

    /// The splays a leg was written as, shot by shot, until it was confirmed: their removal goes into the leg's own edit.
    /// Returns their numbers in the log. If the first of them moved the surveyor on (a backsight was awaited), they
    /// stand where they stood before it, so the leg is judged from there.
    fn gather(&mut self, host: &dyn Host, group: u32) -> Vec<u32> {
        let parts = self.parts.get(&group).cloned().unwrap_or_default();
        let mut found: Vec<usize> = Vec::new();
        for r in parts.iter().rev() {
            let at = (0..self.log.len()).rev().find(|i| {
                let e = &self.log[*i];
                !found.contains(i) && e.kind == PlanKind::Splay && e.reading == *r
            });
            found.extend(at);
        }
        for i in &found {
            if let Target::Shot(id) = &self.log[*i].target
                && let Ok(actions) = remove_shot(host.doc(), *id)
            {
                self.with_next.extend(actions); // one deleted by hand since is gone already
            }
        }
        if let Some(first) = found.iter().min()
            && self.log[*first].before.awaiting.is_some()
            && self.state.awaiting.is_none()
        {
            self.state = self.log[*first].before.clone();
        }
        found.iter().map(|i| self.log[*i].n).collect()
    }

    /// A leg gained a close shot: its average moved, so the readings already written are replaced.
    fn refine(&mut self, host: &mut dyn Host, trip: Id, group: u32, reading: &Reading) -> bool {
        let Some(i) = self.log.iter().position(|e| e.group == Some(group)) else {
            return false; // taken back since: nothing to update
        };
        let Target::Shot(shot) = self.log[i].target.clone() else {
            return false;
        };
        let cells = if self.log[i].kind == PlanKind::Back {
            vec![
                (Cell::AzimuthBs, Some(reading.azimuth)),
                (Cell::InclinationBs, Some(reading.inclination)),
            ]
        } else {
            vec![
                (Cell::Distance, Some(reading.distance)),
                (Cell::AzimuthFs, Some(reading.azimuth)),
                (Cell::InclinationFs, Some(reading.inclination)),
            ]
        };
        let result = set_readings(host.doc(), shot, &cells)
            .map_err(describe)
            .and_then(|a| self.commit_actions(host, a));
        if let Err(e) = result {
            return self.fail(&e);
        }
        self.log[i].reading = reading.clone();
        let same = |a: &Option<rules::Awaiting>| a.as_ref().is_some_and(|a| a.shot == shot);
        if same(&self.state.last)
            && let Some(l) = self.state.last.as_mut()
        {
            l.reading = reading.clone();
        }
        if same(&self.state.awaiting)
            && let Some(a) = self.state.awaiting.as_mut()
        {
            a.reading = reading.clone();
        }
        self.message.clear();
        self.flush_walls(host, trip);
        true
    }

    /// What to do with something that has arrived: write it, or hold it for Accept.
    fn handle(&mut self, host: &mut dyn Host, incoming: Incoming) {
        // with no trip open there is nowhere to write it: it is held, never dropped (the instrument thinks it arrived)
        if self.auto && self.trip.is_some() {
            self.commit(host, &incoming);
            return;
        }
        if let Incoming::Event(LegEvent::LegUpdate {
            group,
            reading,
            shots,
            mark,
            spread,
            flagged,
        }) = &incoming
        {
            // A held leg gained a shot: the held one is replaced. One already written is refined without asking.
            let held = self.held.iter().position(
                |h| matches!(h, Incoming::Event(LegEvent::Leg { group: g, .. }) if g == group),
            );
            match held {
                Some(i) => {
                    self.held[i] = Incoming::Event(LegEvent::Leg {
                        group: *group,
                        reading: reading.clone(),
                        shots: *shots,
                        mark: *mark,
                        spread: *spread,
                        flagged: *flagged,
                    })
                }
                None => {
                    self.commit(host, &incoming);
                }
            }
            return;
        }
        self.held.push(incoming);
        if self.trip.is_none() {
            self.fail(NO_TRIP_HELD);
        } else {
            self.message.clear();
        }
    }

    /// A shot arrived from the instrument.
    pub fn reading(&mut self, host: &mut dyn Host, mut reading: Reading) {
        if self.memory_open {
            self.stored.push(reading);
            return;
        }
        if reading.scan != Some(true)
            && reading.lrud.is_none()
            && let Some((symbol, label)) = self.feature.take()
        {
            // shots the grouping was waiting on are what they were before this one
            self.settle_now(host);
            self.write_feature(host, &reading, &symbol, &label);
            self.last = Some(reading);
            return;
        }
        self.tag_sweep(&mut reading);
        self.last = Some(reading.clone());
        if !self.groups_legs {
            self.handle(host, Incoming::Single(reading));
            return;
        }
        // each shot is shown as it comes, a splay until the leg is confirmed; where splays are walls (LRUD) they wait
        // until it is known that they are no leg, or a leg would overwrite the walls
        let events = if self.state.mode == Mode::Lrud {
            self.assembler.push(reading)
        } else {
            self.assembler.push_live(reading, self.leg_flag)
        };
        for e in events {
            if let LegEvent::Leg { group, .. } = &e {
                let parts = self.assembler.merged().to_vec();
                // those still held for Accept become the held leg
                for r in &parts {
                    let at = self.held.iter().rposition(
                        |h| matches!(h, Incoming::Event(LegEvent::Splay { reading }) if reading == r),
                    );
                    if let Some(i) = at {
                        self.held.remove(i);
                    }
                }
                self.parts.insert(*group, parts);
            }
            self.handle(host, Incoming::Event(e));
        }
    }

    /// Settle what is waiting as splays now, without waiting for the pause (the surveyor means them to be splays).
    pub fn settle_now(&mut self, host: &mut dyn Host) {
        for e in self.assembler.flush() {
            self.handle(host, Incoming::Event(e));
        }
    }

    /// Writes the oldest held thing (the Accept button).
    pub fn accept(&mut self, host: &mut dyn Host) {
        if self.held.is_empty() {
            return;
        }
        if self.trip.is_none() {
            self.fail(NO_TRIP_HELD);
            return;
        }
        let next = self.held.remove(0);
        self.commit(host, &next);
    }

    /// Throws the oldest held thing away (the Discard button).
    pub fn discard(&mut self) {
        if !self.held.is_empty() {
            self.held.remove(0);
        }
    }

    /// Takes back the last thing written: the shot is removed (or its backsight cleared) and the surveyor
    /// stands where they did.
    pub fn undo_last(&mut self, host: &mut dyn Host) -> bool {
        let Some(entry) = self.log.last().cloned() else {
            return false;
        };
        let trip = self.trip;
        let result: Result<(), String> = match &entry.target {
            Target::Wall { station, side } => match trip {
                Some(t) => self.set_wall(host, t, station, *side, None),
                None => Err("No trip to write to: choose one in the Notebook.".into()),
            },
            Target::Shot(shot) if entry.kind == PlanKind::Back => set_readings(
                host.doc(),
                *shot,
                &[(Cell::AzimuthBs, None), (Cell::InclinationBs, None)],
            )
            .map_err(describe)
            .and_then(|a| self.commit_actions(host, a)),
            Target::Shot(shot) => remove_shot(host.doc(), *shot)
                .map_err(describe)
                .and_then(|a| self.commit_actions(host, a)),
        };
        if let Err(e) = result {
            return self.fail(&e);
        }
        self.log.pop();
        self.state = entry.before;
        self.message.clear();
        self.warnings.clear();
        // So that shooting the same leg again right away is a new leg, not a refinement of the one just taken back.
        self.assembler.reset();
        true
    }

    /// Switches between the modes.
    pub fn set_mode(&mut self, host: &dyn Host, mode: Mode) {
        self.state = with_mode(&self.state, mode, &Self::names(host));
    }

    /// Takes backsights, or not.
    pub fn set_backsights(&mut self, on: bool) {
        self.state.backsights = on;
        if !on {
            self.state.awaiting = None;
        }
    }

    /// Gives up the backsight being waited for and moves on to the next station.
    pub fn skip_backsight(&mut self, host: &dyn Host) {
        self.state = skip_back(&self.state, &Self::names(host));
    }

    /// Moves on to the next station without a shot (a station reached some other way).
    pub fn next_station(&mut self, host: &dyn Host) {
        let to = if self.state.to.is_empty() {
            self.state.from.clone()
        } else {
            self.state.to.clone()
        };
        self.state = advance(
            &SessionState {
                to,
                ..self.state.clone()
            },
            &Self::names(host),
        );
    }

    // ---- sweeps ----

    /// Starts a sweep from the screen: every shot from now until [`Self::finish_sweep`] is a sweep shot at the
    /// standing station (a splay, never part of a leg), checked as `kind`. Whatever the grouping was holding is
    /// settled first.
    pub fn start_sweep(&mut self, host: &mut dyn Host, kind: SweepKind) {
        self.settle_now(host);
        self.close_sweep();
        self.sweep_kind = kind;
        self.plan = Some(SweepPlan {
            kind,
            station: standing(&self.state),
            armed: true,
            vectors: Vec::new(),
        });
    }

    /// Ends the sweep under way (it is kept as the last sweep, with its check).
    pub fn finish_sweep(&mut self) {
        self.close_sweep();
    }

    /// What a sweep the instrument starts on its own (the X1's scan mode) is checked as.
    pub fn set_sweep_kind(&mut self, kind: SweepKind) {
        self.sweep_kind = kind;
        if let Some(p) = self.plan.as_mut().filter(|p| p.vectors.is_empty()) {
            p.kind = kind;
        }
    }

    /// How much a sweep is asked for (the Manual / Digital switch). Applies to the sweep under way too.
    pub fn set_standard(&mut self, standard: Standard) {
        self.standard = standard;
    }

    fn close_sweep(&mut self) {
        if let Some(p) = self.plan.take()
            && !p.vectors.is_empty()
        {
            self.last_sweep = Some(self.view(&p));
        }
    }

    fn view(&self, p: &SweepPlan) -> SweepView {
        let passage = self
            .passage
            .as_ref()
            .filter(|(at, _)| *at == p.station)
            .map(|(_, v)| *v);
        SweepView {
            station: p.station.clone(),
            armed: p.armed,
            check: cave_sweep::check(p.kind, self.standard, &p.vectors, passage),
        }
    }

    /// Follows sweeps as readings come in: a sweep started from the screen marks every shot as a sweep shot; the
    /// instrument's own scan shots start one (or a new one at another station, or at its sweep-start flag); any
    /// other shot ends one the instrument started.
    fn tag_sweep(&mut self, r: &mut Reading) {
        if r.lrud.is_some() {
            return;
        }
        let here = standing(&self.state);
        // Manual LRUD: four aimed shots, called left, right, up, down; each is written as that wall's dimension at
        // the station (what a hand-sketched survey uses), not as a splay
        if let Some(p) = self
            .plan
            .as_ref()
            .filter(|p| p.armed && p.kind == SweepKind::Lrud && self.standard == Standard::Manual)
            && let Some(aim) = self.view(p).check.aim
        {
            r.lrud = Some(side_at(aim.angle));
            let v = splay_vector(r.distance, r.azimuth, r.inclination);
            if let Some(p) = self.plan.as_mut() {
                p.vectors.push(v);
            }
            return;
        }
        if let Some(p) = self.plan.as_ref().filter(|p| p.armed) {
            let first = p.vectors.is_empty();
            r.scan = Some(true);
            if first {
                r.sweep_start = Some(true);
            } else {
                r.sweep_start = None; // one sweep until Finish, whatever the instrument says
            }
        } else if r.scan == Some(true) {
            let fresh = match &self.plan {
                None => true,
                Some(p) => {
                    p.station != here || (r.sweep_start == Some(true) && !p.vectors.is_empty())
                }
            };
            if fresh {
                self.close_sweep();
                self.plan = Some(SweepPlan {
                    kind: self.sweep_kind,
                    station: here,
                    armed: false,
                    vectors: Vec::new(),
                });
            }
        } else {
            self.close_sweep();
            return;
        }
        if let Some(p) = self.plan.as_mut() {
            p.vectors
                .push(splay_vector(r.distance, r.azimuth, r.inclination));
        }
    }

    /// Steps back to the station before the one the surveyor stands at, in the order of the page (the Previous
    /// station button): standing there, with the next leg going to the station that was being stood at. From a
    /// station not on the page yet (the next one, before its leg is shot) it goes back to the last one that is.
    /// False when there is nothing before it.
    pub fn previous_station(&mut self, host: &dyn Host) -> bool {
        let Some(trip) = self.trip else {
            return false;
        };
        let Some(page) = cave_notebook::page(host.doc(), trip) else {
            return false;
        };
        let mut order: Vec<String> = Vec::new();
        for r in &page.rows {
            if r.kind == cave_notebook::RowKind::Station
                && !r.label.is_empty()
                && order.last() != Some(&r.label)
            {
                order.push(r.label.clone());
            }
        }
        let here = self.state.from.trim().to_string();
        let back = match order.iter().position(|l| *l == here) {
            Some(0) => None,
            Some(i) => Some(order[i - 1].clone()),
            None => order.last().filter(|l| **l != here).cloned(),
        };
        let Some(back) = back else {
            return false;
        };
        self.state = SessionState {
            to: if order.contains(&here) {
                here
            } else {
                self.state.to.clone()
            },
            from: back,
            awaiting: None,
            ..self.state.clone()
        };
        true
    }

    /// The passage dimensions at the standing station, or `None` before the page has a line for it.
    pub fn standing_walls(&self, host: &dyn Host) -> Option<StandingWalls> {
        let trip = self.trip?;
        let station = standing(&self.state);
        let w = station_walls(host.doc(), trip, &station)?;
        Some(StandingWalls {
            station,
            left: w.left,
            right: w.right,
            up: w.up,
            down: w.down,
        })
    }

    /// A shot read on a manual instrument and typed in on the phone: written at once as one step, with its backsights
    /// when they were read. A `to` left empty or `-` makes it a splay (the naming scheme says so). It goes in the
    /// session's log like an instrument's shot, and after a leg the names move on as they do after an instrument's leg.
    /// False with the reason in `message` when it cannot be written.
    pub fn typed_shot(
        &mut self,
        host: &mut dyn Host,
        from: &str,
        to: &str,
        measured: Measured,
    ) -> bool {
        let Some(trip) = self.trip else {
            return self.fail("No trip to write to: choose one in the Notebook.");
        };
        let (from, to) = (from.trim().to_string(), to.trim().to_string());
        let splay = to.is_empty() || to == "-";
        let (Some(distance), Some(azimuth), Some(inclination)) =
            (measured.distance, measured.azimuth, measured.inclination)
        else {
            return self.fail("Type the tape, compass and clino.");
        };
        let reading = Reading {
            distance,
            azimuth,
            inclination,
            source: "typed".into(),
            leg: Some(!splay),
            ..Reading::default()
        };
        let base = SessionState {
            from: from.clone(),
            to: if splay {
                self.state.to.clone()
            } else {
                to.clone()
            },
            ..self.state.clone()
        };
        let plan = if splay {
            Plan::Splay {
                from: from.clone(),
                reading: reading.clone(),
            }
        } else {
            Plan::Leg {
                from: from.clone(),
                to: to.clone(),
                reading: reading.clone(),
            }
        };
        let (doc, ids) = host.doc_and_ids();
        let made = add_measured_shot(
            doc,
            ids,
            trip,
            &from,
            if splay { "" } else { &to },
            splay,
            measured,
        );
        let (shot, actions) = match made {
            Ok(m) => m,
            Err(e) => return self.fail(&describe(e)),
        };
        if let Err(e) = self.commit_actions(host, actions) {
            return self.fail(&e);
        }
        if !splay {
            self.passage = Some((to.clone(), splay_vector(distance, azimuth, inclination)));
        }
        self.counter += 1;
        self.log.push(Entry {
            n: self.counter,
            kind: plan.kind(),
            label: if splay {
                format!("splay at {from}")
            } else {
                format!("{from} to {to}")
            },
            reading: reading.clone(),
            target: Target::Shot(shot),
            warnings: Vec::new(),
            before: self.state.clone(),
            group: None,
        });
        if self.log.len() > LOG_LIMIT {
            self.log.remove(0);
        }
        self.state = applied(&base, &plan, Some(shot), &Self::names(host));
        self.last = Some(reading);
        self.message.clear();
        true
    }

    /// Writes one dimension at the standing station.
    pub fn set_standing_wall(
        &mut self,
        host: &mut dyn Host,
        side: Side,
        value: Option<f64>,
    ) -> bool {
        let Some(trip) = self.trip else {
            return self.fail("No trip to write to: choose one in the Notebook.");
        };
        let station = standing(&self.state);
        let planned = match set_station_wall(host.doc(), trip, &station, nb_side(side), value) {
            Ok(Some(a)) => a,
            Ok(None) => {
                return self.fail("This station has no line on the page yet: take its shot first.");
            }
            Err(e) => return self.fail(&describe(e)),
        };
        if let Err(e) = self.commit_actions(host, planned) {
            return self.fail(&e);
        }
        self.message.clear();
        true
    }

    /// What a held thing would do when accepted, for the preview card.
    fn preview(&self, host: &dyn Host, incoming: &Incoming) -> HeldView {
        let taken = Self::names(host);
        let decision = match incoming {
            Incoming::Single(r) => decide(&self.state, r),
            Incoming::Event(LegEvent::LegUpdate { .. }) => {
                return HeldView {
                    text: "a refined leg".into(),
                    warnings: Vec::new(),
                    reject: None,
                    reading: None,
                };
            }
            Incoming::Event(e) => decide_event(&self.state, e, &taken).1,
        };
        let text = match &decision.plan {
            None => String::new(),
            Some(Plan::Leg { from, to, .. }) => format!("{from} to {to}"),
            Some(Plan::Splay { from, .. }) => format!("a splay at {from}"),
            Some(Plan::Lrud { side, station, .. }) => {
                format!("the {} wall at {station}", side_name(*side))
            }
            Some(Plan::Back { .. }) => "the backsight".into(),
        };
        let reading = match incoming {
            Incoming::Single(r) => Some(r.clone()),
            Incoming::Event(
                LegEvent::Leg { reading, .. }
                | LegEvent::Splay { reading }
                | LegEvent::Lrud { reading }
                | LegEvent::LegUpdate { reading, .. },
            ) => Some(reading.clone()),
        };
        HeldView {
            text,
            warnings: decision.warnings,
            reject: decision.reject,
            reading,
        }
    }

    /// Everything the screen shows.
    pub fn snapshot(&self, host: &dyn Host) -> Snapshot {
        Snapshot {
            trip: self.trip,
            state: self.state.clone(),
            instruction: next_step(&self.state),
            standing: standing(&self.state),
            standing_station: station_named(host.doc(), &standing(&self.state)),
            auto: self.auto,
            groups_legs: self.groups_legs,
            held: self.held.iter().map(|h| self.preview(host, h)).collect(),
            waiting: self.assembler.waiting(),
            last: self.last.clone(),
            stored: self.stored.clone(),
            reading_memory: self.memory_open,
            feature: self.feature.as_ref().map(|(symbol, label)| FeatureArm {
                symbol: symbol.clone(),
                label: label.clone(),
            }),
            feature_hits: self.feature_hits.clone(),
            log: self
                .log
                .iter()
                .map(|e| EntryView {
                    n: e.n,
                    kind: e.kind,
                    label: e.label.clone(),
                    reading: e.reading.clone(),
                    warnings: e.warnings.clone(),
                    shot: match &e.target {
                        Target::Shot(id) => Some(id.to_string()),
                        Target::Wall { .. } => None,
                    },
                })
                .collect(),
            message: self.message.clone(),
            warnings: self.warnings.clone(),
            standing_walls: self.standing_walls(host),
            edits: self.edits,
            sweep: self.plan.as_ref().map(|p| self.view(p)),
            last_sweep: self.last_sweep.clone(),
            sweep_kind: self.sweep_kind,
            standard: self.standard,
        }
    }
}

/// The wall at a place round an LRUD ring (0 right, 90 ceiling, 180 left, 270 floor).
fn side_at(angle: f64) -> Side {
    match ((angle.rem_euclid(360.0) + 45.0) / 90.0) as u32 % 4 {
        0 => Side::Right,
        1 => Side::Up,
        2 => Side::Left,
        _ => Side::Down,
    }
}

fn side_name(s: Side) -> &'static str {
    match s {
        Side::Left => "left",
        Side::Right => "right",
        Side::Up => "up",
        Side::Down => "down",
    }
}
