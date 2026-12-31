//! The sketches looped on scan pages: what each one is, the stations on it, and who made it. This is what Trim & Place
//! edits (spec `docs/superpowers/specs/2026-12-31-trim-and-place-design.md`).
//!
//! A sketch is a [`Kind::ScanTrim`] entity with an id of its own, a page and a loop, and a marked view
//! (`sketch|plan`). Every other part of it (each station on it, its wall, fit, turn, look, and whether it is complete)
//! is a small record of its own, so two people working on one sketch keep both their edits. A marked view is never a
//! view, so a CaveCAD that does not know sketches passes over them, and it drops nothing: no new kind or field is used.
//!
//! Scans placed before this (an outline and matches kept on a trip) are listed as sketches too. Editing one goes on
//! writing it the way it is kept, so an older CaveCAD still sees the edit; only what the old way cannot say (a name
//! still waiting for its station, a turn, being complete) is added as records beside it. Saying it is something else
//! than it was makes it a sketch of the new sort.

use crate::align::{Alignment, Anchor, FitMode, Positions, Target};
use crate::{LOOK_MARK, Look, Outline, ScanError, clean_path, split_key, split_piece};
use cave_doc::{Action, Document, Entity, Field, Kind, Stamp, Value};
use cave_id::Id;
use cave_survey::label_key;
use serde::Serialize;
use std::collections::{BTreeMap, HashMap, HashSet};

const SKETCH: &str = "sketch";
const PIN: &str = "pin";
const WALL: &str = "wall";
const FIT: &str = "sketchfit";
const LOOK: &str = "sketchlook";
const TURN: &str = "turn";
const DONE: &str = "done";
const BY: &str = "by";

/// Longest station name a pin may wait for.
pub const MAX_NAME: usize = 60;

/// What a sketch is a drawing of.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum SketchKind {
    /// Seen from above.
    Plan,
    /// Seen from the side, along the passage.
    Profile,
    /// Across the passage at one station.
    Section,
}

impl SketchKind {
    fn word(self) -> &'static str {
        match self {
            SketchKind::Plan => "plan",
            SketchKind::Profile => "profile",
            SketchKind::Section => "section",
        }
    }

    fn named(word: &str) -> Option<SketchKind> {
        [SketchKind::Plan, SketchKind::Profile, SketchKind::Section]
            .into_iter()
            .find(|k| k.word() == word)
    }
}

/// What a spot on a sketch is.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(tag = "kind", content = "is", rename_all = "lowercase")]
pub enum PinAt {
    /// A station of the cave.
    Station(Id),
    /// A station that was not in the cave yet when it was named: it is the station of that name once there is one.
    Name(String),
    /// A fixed place in the view, metres (only on scans placed before this).
    Place(f64, f64),
}

/// A spot on a sketch and what it is.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Pin {
    /// Scan pixels from the left edge.
    pub x: f64,
    /// Scan pixels from the top edge.
    pub y: f64,
    /// What it is.
    pub at: PinAt,
    /// Where the station was in the view when this was made (see [`Anchor::seen`]).
    pub seen: Option<(f64, f64)>,
}

/// The way from the station to the wall marked on a section.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Side {
    /// The left wall.
    Left,
    /// The right wall.
    Right,
    /// The ceiling.
    Up,
    /// The floor.
    Down,
}

impl Side {
    const ALL: [(Side, &'static str); 4] = [
        (Side::Left, "left"),
        (Side::Right, "right"),
        (Side::Up, "up"),
        (Side::Down, "down"),
    ];
}

/// A wall marked on a section.
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct Wall {
    /// Scan pixels from the left edge.
    pub x: f64,
    /// Scan pixels from the top edge.
    pub y: f64,
    /// Which wall.
    pub side: Side,
}

/// Where a scan placed before sketches is kept.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Older {
    /// The trip its matches are on.
    pub trip: Id,
    /// The view (`map`, `profile:<run>`, `section:<station>`).
    pub view: String,
    /// The page and which sketch on it (see [`split_piece`]).
    pub path: String,
}

/// One sketch on a page.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Sketch {
    /// Its id.
    pub id: Id,
    /// The page it is on.
    pub page: String,
    /// The loop round it, scan pixels; empty for the whole page.
    pub outline: Outline,
    /// What it is, once said.
    pub kind: Option<SketchKind>,
    /// The spots named on it; a section has one at most.
    pub pins: Vec<Pin>,
    /// The wall marked on a section.
    pub wall: Option<Wall>,
    /// How it is fitted from the third station on.
    pub fit: FitMode,
    /// A turn by hand, radians, used only while the sketch is placed on one station.
    pub turn: f64,
    /// Said to be complete.
    pub done: bool,
    /// Who made it (a person's id), when known.
    pub by: String,
    /// How it is drawn.
    pub look: Look,
    /// Set when it was placed before sketches and is still kept that way.
    pub older: Option<Older>,
}

fn part_id(sketch: Id, mark: &str, sub: &str) -> Id {
    Id::from_name(&format!("scan-sketch|{sketch}|{mark}|{sub}"))
}

fn older_id(view: &str, path: &str) -> Id {
    Id::from_name(&format!("scan-older|{view}|{path}"))
}

fn finite(s: &str) -> Option<f64> {
    s.parse::<f64>().ok().filter(|v| v.is_finite())
}

impl Pin {
    /// `x,y,<seen or ->,<what it is>`; a name comes last and may hold anything.
    fn encode(&self) -> String {
        let seen = match self.seen {
            Some((x, y)) => format!("{x}:{y}"),
            None => "-".into(),
        };
        format!("{},{},{seen},{}", self.x, self.y, self.at.key())
    }

    fn decode(text: &str) -> Option<Pin> {
        let mut f = text.splitn(4, ',');
        let (x, y, seen, at) = (finite(f.next()?)?, finite(f.next()?)?, f.next()?, f.next()?);
        let pair = |s: &str| {
            let (a, b) = s.split_once(':')?;
            Some((finite(a)?, finite(b)?))
        };
        let at = if let Some(name) = at.strip_prefix('=') {
            PinAt::Name(name.to_string())
        } else if let Some(place) = at.strip_prefix('@') {
            let (a, b) = pair(place)?;
            PinAt::Place(a, b)
        } else {
            PinAt::Station(at.parse().ok()?)
        };
        Some(Pin {
            x,
            y,
            at,
            seen: pair(seen),
        })
    }
}

impl Wall {
    /// `x,y,<side>`.
    fn encode(&self) -> String {
        let side = Side::ALL
            .iter()
            .find(|a| a.0 == self.side)
            .map_or("", |a| a.1);
        format!("{},{},{side}", self.x, self.y)
    }

    fn decode(text: &str) -> Option<Wall> {
        let mut f = text.split(',');
        let (x, y, word) = (finite(f.next()?)?, finite(f.next()?)?, f.next()?);
        let side = Side::ALL.iter().find(|a| a.1 == word)?.0;
        Some(Wall { x, y, side })
    }
}

impl PinAt {
    fn key(&self) -> String {
        match self {
            PinAt::Station(id) => id.to_string(),
            PinAt::Name(n) => format!("={n}"),
            PinAt::Place(x, y) => format!("@{x}:{y}"),
        }
    }

    /// What a pin's record is called after: a name is the same name however it is typed.
    fn slot(&self) -> String {
        match self {
            PinAt::Name(n) => format!("={}", label_key(n)),
            other => other.key(),
        }
    }
}

impl Sketch {
    /// The record a pin of this sketch is kept in: one per station, and one in all on a section.
    fn slot(&self, p: &Pin) -> String {
        if self.kind == Some(SketchKind::Section) && !matches!(p.at, PinAt::Place(..)) {
            "at".into()
        } else {
            p.at.slot()
        }
    }

    /// The station a section is at, on a scan placed before sketches.
    pub(crate) fn older_section(&self) -> Option<Id> {
        let o = self.older.as_ref()?;
        o.view.strip_prefix("section:")?.parse().ok()
    }
}

/// The station names of a cave, looked up the way a waiting photo's is (case and spaces ignored; of two stations with
/// one name, the first by id).
pub struct Names(HashMap<String, Id>);

impl Names {
    /// Reads the cave's station names.
    pub fn of(doc: &Document) -> Names {
        let mut all: Vec<(String, Id)> = doc
            .ids_of(Kind::Station)
            .into_iter()
            .filter_map(|id| Some((label_key(doc.entity(id)?.text_ref(Field::StationLabel)), id)))
            .filter(|(k, _)| !k.is_empty())
            .collect();
        all.sort();
        all.dedup_by(|b, a| a.0 == b.0);
        Names(all.into_iter().collect())
    }

    /// The station a name means, when there is one.
    pub fn get(&self, name: &str) -> Option<Id> {
        self.0.get(&label_key(name)).copied()
    }

    /// The station a pin is on, when it is in the cave.
    pub fn station(&self, doc: &Document, at: &PinAt) -> Option<Id> {
        match at {
            PinAt::Station(id) => doc
                .entity(*id)
                .is_some_and(|e| e.kind() == Kind::Station)
                .then_some(*id),
            PinAt::Name(n) => self.get(n),
            PinAt::Place(..) => None,
        }
    }
}

struct Part<'a> {
    mark: &'a str,
    text: &'a str,
    made: Option<Stamp>,
    changed: Option<Stamp>,
    id: Id,
}

fn mark_of(e: &Entity) -> Option<(&str, &str)> {
    e.text_ref(Field::ScanTrimView).split_once('|')
}

/// Every sketch in the cave, page by page, each page's in the order they were made (scans placed before sketches
/// first). One pass over the cave.
pub fn sketches(doc: &Document) -> Vec<Sketch> {
    read(doc, None)
}

/// The sketches on one page.
pub fn sketches_on(doc: &Document, page: &str) -> Vec<Sketch> {
    read(doc, Some(split_piece(page).0))
}

/// One sketch by its id.
pub fn sketch(doc: &Document, id: Id) -> Option<Sketch> {
    if doc.entity(id).is_some_and(|e| e.kind() == Kind::ScanTrim) {
        let e = doc.entity(id)?;
        return read(doc, Some(e.text_ref(Field::ScanTrimPath)))
            .into_iter()
            .find(|s| s.id == id);
    }
    read(doc, None).into_iter().find(|s| s.id == id)
}

fn read(doc: &Document, page: Option<&str>) -> Vec<Sketch> {
    let mut made: Vec<(Option<Stamp>, Sketch)> = Vec::new();
    let mut parts: HashMap<Id, Vec<Part>> = HashMap::new();
    let mut outlines: HashMap<(Id, &str, &str), Outline> = HashMap::new();
    for id in doc.ids_of(Kind::ScanTrim) {
        let Some(e) = doc.entity(id) else { continue };
        let path = e.text_ref(Field::ScanTrimPath);
        let text = e.text_ref(Field::ScanTrimOutline);
        match mark_of(e) {
            Some((SKETCH, kind)) => {
                if page.is_some_and(|p| p != path) || path.is_empty() {
                    continue;
                }
                let blank = Sketch {
                    id,
                    page: path.to_string(),
                    outline: crate::trim::decode(text).unwrap_or_default(),
                    kind: SketchKind::named(kind),
                    pins: Vec::new(),
                    wall: None,
                    fit: FitMode::Rubber,
                    turn: 0.0,
                    done: false,
                    by: String::new(),
                    look: Look::default(),
                    older: None,
                };
                made.push((e.stamp(Field::ScanTrimPath), blank));
            }
            Some((mark, of)) => {
                if let Ok(of) = of.parse::<Id>() {
                    parts.entry(of).or_default().push(Part {
                        mark,
                        text,
                        made: e.stamp(Field::ScanTrimView),
                        changed: e.stamp(Field::ScanTrimOutline),
                        id,
                    });
                }
            }
            None => {
                if let Some(t) = e.reference(Field::ScanTrimTrip)
                    && page.is_none_or(|p| p == split_piece(path).0)
                    && let Some(o) = crate::trim::decode(text)
                {
                    outlines.insert((t, e.text_ref(Field::ScanTrimView), path), o);
                }
            }
        }
    }
    made.sort_by(|a, b| a.0.cmp(&b.0).then(a.1.id.cmp(&b.1.id)));
    let mut out = older(doc, page, &outlines);
    let sorted: HashSet<Id> = made.iter().map(|m| m.1.id).collect();
    out.retain(|s| !sorted.contains(&s.id));
    out.extend(made.into_iter().map(|m| m.1));
    let names = (!parts.is_empty()).then(|| Names::of(doc));
    for s in &mut out {
        if let (Some(p), Some(names)) = (parts.remove(&s.id), &names) {
            lay(doc, names, s, p);
        }
    }
    out.sort_by(|a, b| a.page.cmp(&b.page)); // stable: the order made holds on a page
    out
}

/// The scans placed before sketches: one for each view, page and sketch number, from the first trip that keeps it.
fn older(
    doc: &Document,
    page: Option<&str>,
    outlines: &HashMap<(Id, &str, &str), Outline>,
) -> Vec<Sketch> {
    let mut out: Vec<Sketch> = Vec::new();
    let mut at: HashMap<Id, usize> = HashMap::new();
    let trips = crate::trip_order(doc);
    let mut trimmed: HashMap<Id, BTreeMap<String, &Outline>> = HashMap::new();
    for ((t, view, path), o) in outlines {
        trimmed
            .entry(*t)
            .or_default()
            .insert(format!("{view}|{path}"), o);
    }
    for (trip, kept) in crate::records::kept_all(doc, trips) {
        let trims = trimmed.remove(&trip).unwrap_or_default();
        let keys: std::collections::BTreeSet<&str> = kept
            .keys()
            .filter(|k| !k.starts_with(&format!("{LOOK_MARK}|")))
            .map(String::as_str)
            .chain(trims.keys().map(String::as_str))
            .collect();
        for k in keys {
            let Some((view, path)) = split_key(k) else {
                continue;
            };
            let plain = split_piece(path).0;
            if page.is_some_and(|p| p != plain) || crate::clean_view(view).is_none() {
                continue;
            }
            let al = kept.get(k).and_then(|t| Alignment::decode(t));
            let trim = trims.get(k);
            if al.is_none() && trim.is_none() {
                continue;
            }
            let id = older_id(view, path);
            // the first trip that matches it wins, as it is drawn (`placements`); one that only outlines it gives way
            if let Some(i) = at.get(&id) {
                if !(out[*i].pins.is_empty() && al.is_some()) {
                    continue;
                }
            } else {
                at.insert(id, out.len());
            }
            let kind = match view.split(':').next() {
                Some("profile") => SketchKind::Profile,
                Some("section") => SketchKind::Section,
                _ => SketchKind::Plan,
            };
            let mut pins: Vec<Pin> = Vec::new();
            for a in al.iter().flat_map(|a| &a.anchors) {
                let p = Pin {
                    x: a.px,
                    y: a.py,
                    at: match a.target {
                        Target::Station { id } => PinAt::Station(id),
                        Target::Point { x, y } => PinAt::Place(x, y),
                    },
                    seen: a.seen,
                };
                // two people who moved one match at once made two of it: the later one is it
                let same = pins
                    .iter()
                    .position(|q| q.at == p.at && matches!(p.at, PinAt::Station(_)));
                match same {
                    Some(i) => pins[i] = p,
                    None => pins.push(p),
                }
            }
            let s = Sketch {
                id,
                page: plain.to_string(),
                outline: trim.map(|o| (*o).clone()).unwrap_or_default(),
                kind: Some(kind),
                pins,
                wall: None,
                fit: al.map_or(FitMode::Rubber, |a| a.mode),
                turn: 0.0,
                done: false,
                by: String::new(),
                look: crate::look::look_in(&kept, view, path),
                older: Some(Older {
                    trip,
                    view: view.to_string(),
                    path: path.to_string(),
                }),
            };
            let i = at[&id];
            if i == out.len() {
                out.push(s);
            } else {
                out[i] = s;
            }
        }
    }
    out
}

/// Lays a sketch's records over it.
fn lay(doc: &Document, names: &Names, s: &mut Sketch, mut parts: Vec<Part>) {
    parts.sort_by(|a, b| a.made.cmp(&b.made).then(a.id.cmp(&b.id)));
    let mut when: Vec<Option<Stamp>> = vec![None; s.pins.len()];
    for p in parts {
        match p.mark {
            PIN => {
                let Some(pin) = Pin::decode(p.text) else {
                    continue;
                };
                // a station named before it was typed, and picked after, is one station: the later pin is it
                let st = names.station(doc, &pin.at);
                let same = s.pins.iter().position(|q| {
                    s.kind == Some(SketchKind::Section) && s.older.is_none()
                        || q.at.slot() == pin.at.slot()
                        || st.is_some() && names.station(doc, &q.at) == st
                });
                match same {
                    Some(i) if when[i] <= p.changed => (s.pins[i], when[i]) = (pin, p.changed),
                    Some(_) => {}
                    None => {
                        s.pins.push(pin);
                        when.push(p.changed);
                    }
                }
            }
            WALL => s.wall = Wall::decode(p.text),
            FIT => s.fit = FitMode::named(p.text).unwrap_or(s.fit),
            LOOK => s.look = Look::decode(p.text),
            TURN => s.turn = finite(p.text).unwrap_or(0.0),
            DONE => s.done = p.text == "1",
            BY => s.by = p.text.to_string(),
            _ => {} // a newer version's record
        }
    }
}

/// Loops a new sketch on a page. `id` is a fresh one from the caller; `by` is the person's id, or empty.
pub fn add_sketch(
    doc: &Document,
    id: Id,
    page: &str,
    outline: Outline,
    kind: Option<SketchKind>,
    by: &str,
) -> Result<Vec<Action>, ScanError> {
    let page = clean_path(split_piece(page).0).ok_or(ScanError::BadPath)?;
    if !crate::trim::sound(&outline) {
        return Err(ScanError::BadOutline);
    }
    let want = Sketch {
        id,
        page,
        outline,
        kind,
        pins: Vec::new(),
        wall: None,
        fit: FitMode::Rubber,
        turn: 0.0,
        done: false,
        by: by.to_string(),
        look: Look::default(),
        older: None,
    };
    Ok(write_new(doc, None, &want))
}

/// Takes a sketch away, with everything on it.
pub fn remove_sketch(doc: &Document, id: Id) -> Result<Vec<Action>, ScanError> {
    let s = sketch(doc, id).ok_or(ScanError::NoSuchSketch)?;
    let mut out = parts_of(doc, id);
    if s.older.is_some() {
        out.extend(remove_older(doc, &s)?);
    } else {
        out.push(gone(id));
    }
    Ok(out)
}

/// Changes one sketch: `f` changes a copy of it, and what differs is written, each part to its own record. Anything
/// but a look, `done` itself or where the stations were seen makes the sketch no longer complete.
fn edit(
    doc: &Document,
    id: Id,
    f: impl FnOnce(&mut Sketch) -> Result<(), ScanError>,
) -> Result<Vec<Action>, ScanError> {
    let have = sketch(doc, id).ok_or(ScanError::NoSuchSketch)?;
    let mut want = have.clone();
    f(&mut want)?;
    if want == have {
        return Ok(Vec::new());
    }
    let mut quiet = Sketch {
        done: have.done,
        look: have.look,
        ..want.clone()
    };
    // where its station was seen says nothing about the drawing
    for (q, h) in quiet.pins.iter_mut().zip(&have.pins) {
        if (q.x, q.y) == (h.x, h.y) && q.at == h.at {
            q.seen = h.seen;
        }
    }
    if quiet != have {
        want.done = false;
    }
    write(doc, &have, &want)
}

/// Draws the loop again.
pub fn set_outline(doc: &Document, id: Id, outline: Outline) -> Result<Vec<Action>, ScanError> {
    if !crate::trim::sound(&outline) {
        return Err(ScanError::BadOutline);
    }
    edit(doc, id, |s| {
        s.outline = outline;
        Ok(())
    })
}

/// How far (in the view's units) the survey has bent under a sketch since its stations were put on it or it was last
/// kept, as [`Alignment::drift`]: `None` with fewer than three stations whose places then are known.
pub fn moved(doc: &Document, s: &Sketch, names: &Names, positions: &Positions) -> Option<f64> {
    let anchors = s
        .pins
        .iter()
        .filter_map(|p| {
            let id = names.station(doc, &p.at)?;
            Some(Anchor {
                px: p.x,
                py: p.y,
                target: Target::Station { id },
                seen: p.seen,
            })
        })
        .collect();
    Alignment {
        mode: s.fit,
        anchors,
    }
    .drift(positions)
}

/// Keeps a sketch as right against the survey as it is now (`positions`, as measured in its view). It stays complete.
pub fn keep_sketch(
    doc: &Document,
    id: Id,
    positions: &Positions,
) -> Result<Vec<Action>, ScanError> {
    let names = Names::of(doc);
    edit(doc, id, |s| {
        for p in &mut s.pins {
            if let Some(at) = names.station(doc, &p.at).and_then(|st| positions.get(&st)) {
                p.seen = Some(*at);
            }
        }
        Ok(())
    })
}

/// Says what the sketch is. Stations stay when a plan is made a profile or back; a section starts afresh.
/// `seen` is where the stations are, as measured, in the view it goes to.
pub fn set_kind(
    doc: &Document,
    id: Id,
    kind: SketchKind,
    seen: &Positions,
) -> Result<Vec<Action>, ScanError> {
    let names = Names::of(doc);
    edit(doc, id, |s| {
        let section = Some(SketchKind::Section);
        if s.kind != Some(kind) && (Some(kind) == section || s.kind == section) {
            s.pins.clear();
        }
        if s.kind != Some(kind) {
            for p in &mut s.pins {
                p.seen = names
                    .station(doc, &p.at)
                    .and_then(|st| seen.get(&st).copied());
            }
            s.wall = None;
            s.turn = 0.0;
        }
        s.kind = Some(kind);
        Ok(())
    })
}

/// Names a spot, or moves the one that station already has. A name that is a station of the cave is kept as that
/// station. On a section this replaces its one spot.
pub fn set_pin(doc: &Document, id: Id, pin: Pin) -> Result<Vec<Action>, ScanError> {
    let mut pin = pin;
    if !pin.x.is_finite() || !pin.y.is_finite() {
        return Err(ScanError::BadOutline);
    }
    let names = Names::of(doc);
    match &pin.at {
        PinAt::Station(s) => {
            doc.entity(*s)
                .filter(|e| e.kind() == Kind::Station)
                .ok_or(ScanError::NoSuchStation)?;
        }
        PinAt::Name(n) => {
            let n = n.trim();
            let bad = n.is_empty() || n.chars().count() > MAX_NAME;
            if bad || n.chars().any(char::is_control) {
                return Err(ScanError::NoSuchStation);
            }
            pin.at = names
                .get(n)
                .map_or_else(|| PinAt::Name(n.to_string()), PinAt::Station);
        }
        PinAt::Place(..) => return Err(ScanError::NoSuchStation),
    }
    edit(doc, id, |s| {
        if s.kind == Some(SketchKind::Section) {
            s.pins = vec![pin];
            return Ok(());
        }
        let st = names.station(doc, &pin.at);
        let same = s.pins.iter().position(|q| {
            q.at.slot() == pin.at.slot() || st.is_some() && names.station(doc, &q.at) == st
        });
        match same {
            Some(i) => s.pins[i] = pin,
            None => s.pins.push(pin),
        }
        Ok(())
    })
}

/// Takes a station off a sketch.
pub fn remove_pin(doc: &Document, id: Id, at: &PinAt) -> Result<Vec<Action>, ScanError> {
    let names = Names::of(doc);
    let st = names.station(doc, at);
    edit(doc, id, |s| {
        s.pins.retain(|q| {
            q.at.slot() != at.slot() && (st.is_none() || names.station(doc, &q.at) != st)
        });
        Ok(())
    })
}

/// Marks a wall on a section, or takes it off.
pub fn set_wall(doc: &Document, id: Id, wall: Option<Wall>) -> Result<Vec<Action>, ScanError> {
    if wall.is_some_and(|w| !w.x.is_finite() || !w.y.is_finite()) {
        return Err(ScanError::BadOutline);
    }
    edit(doc, id, |s| {
        if wall.is_some() && s.kind != Some(SketchKind::Section) {
            return Err(ScanError::BadView);
        }
        s.wall = wall;
        Ok(())
    })
}

/// Chooses how it is fitted from the third station on.
pub fn set_fit(doc: &Document, id: Id, fit: FitMode) -> Result<Vec<Action>, ScanError> {
    edit(doc, id, |s| {
        s.fit = fit;
        Ok(())
    })
}

/// Turns a sketch placed on one station, radians on top of what its page gives.
pub fn set_turn(doc: &Document, id: Id, turn: f64) -> Result<Vec<Action>, ScanError> {
    if !turn.is_finite() {
        return Err(ScanError::BadLook);
    }
    edit(doc, id, |s| {
        s.turn = turn;
        Ok(())
    })
}

/// Says it is complete, or not.
pub fn set_done(doc: &Document, id: Id, done: bool) -> Result<Vec<Action>, ScanError> {
    edit(doc, id, |s| {
        s.done = done;
        Ok(())
    })
}

/// Changes how it is drawn. A complete sketch stays complete.
pub fn set_sketch_look(doc: &Document, id: Id, look: Look) -> Result<Vec<Action>, ScanError> {
    if !look.sound() {
        return Err(ScanError::BadLook);
    }
    edit(doc, id, |s| {
        s.look = Look::decode(&look.encode());
        Ok(())
    })
}

/// Ties the names still waiting on `theirs`' sketches to the stations they mean in `theirs`, by id, for a cave being
/// joined with another that may have a station of the same name. `current` is the joined cave: only what still waits
/// there is tied, and nothing else of the sketch is touched.
pub fn tie_names(theirs: &Document, current: &Document) -> Vec<Action> {
    let names = Names::of(theirs);
    let waits = |p: &Pin| match &p.at {
        PinAt::Name(n) => names.get(n),
        _ => None,
    };
    let waiting: HashSet<Id> = sketches(theirs)
        .into_iter()
        .filter(|s| s.pins.iter().any(|p| waits(p).is_some()))
        .map(|s| s.id)
        .collect();
    if waiting.is_empty() {
        return Vec::new();
    }
    let mut out = Vec::new();
    for s in sketches(current) {
        if !waiting.contains(&s.id) {
            continue;
        }
        let mut want = s.clone();
        for p in &mut want.pins {
            if let Some(st) = waits(p).filter(|st| current.entity(*st).is_some()) {
                p.at = PinAt::Station(st);
            }
        }
        if want != s {
            out.extend(write(current, &s, &want).unwrap_or_default());
        }
    }
    out
}

fn gone(id: Id) -> Action {
    Action::Remove {
        id,
        kind: Kind::ScanTrim,
    }
}

fn parts_of(doc: &Document, sketch: Id) -> Vec<Action> {
    let of = sketch.to_string();
    doc.ids_of(Kind::ScanTrim)
        .into_iter()
        .filter(|id| {
            let mark = doc.entity(*id).and_then(mark_of);
            mark.is_some_and(|(m, s)| m != SKETCH && s == of)
        })
        .map(gone)
        .collect()
}

/// Takes a scan placed before sketches off every trip that keeps it, so another trip's does not show in its place.
fn remove_older(doc: &Document, s: &Sketch) -> Result<Vec<Action>, ScanError> {
    let Some(o) = &s.older else {
        return Ok(Vec::new());
    };
    let mut out = Vec::new();
    for t in crate::trip_order(doc) {
        out.extend(crate::set_alignment(doc, t, &o.view, &o.path, None)?);
        out.extend(crate::set_look(doc, t, &o.view, &o.path, Look::default())?);
        out.extend(crate::set_trim(doc, t, &o.view, &o.path, None)?);
    }
    Ok(out)
}

fn write(doc: &Document, have: &Sketch, want: &Sketch) -> Result<Vec<Action>, ScanError> {
    let Some(o) = &have.older else {
        return Ok(write_new(doc, Some(have), want));
    };
    let section = have.kind == Some(SketchKind::Section);
    if want.kind != have.kind || section && (want.pins != have.pins || want.wall != have.wall) {
        let mut out = parts_of(doc, have.id);
        out.extend(remove_older(doc, have)?);
        let fresh = Sketch {
            older: None,
            ..want.clone()
        };
        // records just taken away are made again, so nothing of them may be taken as there already
        out.extend(write_new(&Document::new(doc.actor()), None, &fresh));
        return Ok(out);
    }
    let mut out = Vec::new();
    // matches the old way can say go the old way; a name still waiting is a record beside them
    let anchors = |s: &Sketch| -> Vec<Anchor> {
        let one = |p: &Pin| {
            let target = match p.at {
                PinAt::Station(id) => Target::Station { id },
                PinAt::Place(x, y) => Target::Point { x, y },
                PinAt::Name(_) => return None,
            };
            Some(Anchor {
                px: p.x,
                py: p.y,
                target,
                seen: p.seen,
            })
        };
        s.pins.iter().filter_map(one).collect()
    };
    let (was, now) = (anchors(have), anchors(want));
    if was != now || have.fit != want.fit {
        let al = Alignment {
            mode: want.fit,
            anchors: now,
        };
        out.extend(crate::set_alignment(
            doc,
            o.trip,
            &o.view,
            &o.path,
            Some(al),
        )?);
    }
    if have.outline != want.outline {
        let trim = Some(want.outline.clone());
        out.extend(crate::set_trim(doc, o.trip, &o.view, &o.path, trim)?);
    }
    if have.look != want.look {
        out.extend(crate::set_look(doc, o.trip, &o.view, &o.path, want.look)?);
    }
    let mut w = Writer { doc, out };
    w.pins(have, want, |p| matches!(p.at, PinAt::Name(_)));
    w.small(Some(have), want);
    Ok(w.out)
}

fn write_new(doc: &Document, have: Option<&Sketch>, want: &Sketch) -> Vec<Action> {
    let mut w = Writer {
        doc,
        out: Vec::new(),
    };
    let set = |field, v: String| Action::Set {
        id: want.id,
        field,
        value: Value::Text(v),
    };
    let view = |s: &Sketch| format!("{SKETCH}|{}", s.kind.map_or("", SketchKind::word));
    if have.is_none() {
        w.out.push(Action::Create {
            id: want.id,
            kind: Kind::ScanTrim,
        });
        w.out.push(set(Field::ScanTrimPath, want.page.clone()));
    }
    if have.is_none_or(|h| h.kind != want.kind) {
        w.out.push(set(Field::ScanTrimView, view(want)));
    }
    if have.is_none_or(|h| h.outline != want.outline) {
        let o = crate::trim::encode(&want.outline);
        w.out.push(set(Field::ScanTrimOutline, o));
    }
    let blank = Sketch {
        pins: Vec::new(),
        ..want.clone()
    };
    w.pins(have.unwrap_or(&blank), want, |_| true);
    w.small(have, want);
    if have.map_or(want.fit != FitMode::Rubber, |h| h.fit != want.fit) {
        w.part(want.id, FIT, "", Some(want.fit.name().into()));
    }
    if have.map_or(want.look != Look::default(), |h| h.look != want.look) {
        w.part(want.id, LOOK, "", Some(want.look.encode()));
    }
    w.out
}

struct Writer<'a> {
    doc: &'a Document,
    out: Vec<Action>,
}

impl Writer<'_> {
    fn part(&mut self, sketch: Id, mark: &str, sub: &str, text: Option<String>) {
        let id = part_id(sketch, mark, sub);
        let there = self.doc.entity(id).is_some();
        let Some(text) = text else {
            if there {
                self.out.push(gone(id));
            }
            return;
        };
        let set = |field, v: String| Action::Set {
            id,
            field,
            value: Value::Text(v),
        };
        if !there {
            self.out.push(Action::Create {
                id,
                kind: Kind::ScanTrim,
            });
            let view = format!("{mark}|{sketch}");
            self.out.push(set(Field::ScanTrimView, view));
        }
        self.out.push(set(Field::ScanTrimOutline, text));
    }

    /// The pins `mine` says are kept as records.
    fn pins(&mut self, have: &Sketch, want: &Sketch, mine: impl Fn(&Pin) -> bool) {
        let stays: HashSet<String> = want
            .pins
            .iter()
            .filter(|p| mine(p))
            .map(|p| want.slot(p))
            .collect();
        // every record of a pin that is gone, a hidden twin (named, then picked) too
        let of = have.id.to_string();
        let names = Names::of(self.doc);
        let kept: HashSet<Id> = want
            .pins
            .iter()
            .filter_map(|p| names.station(self.doc, &p.at))
            .collect();
        for id in self.doc.ids_of(Kind::ScanTrim) {
            let Some(e) = self.doc.entity(id) else {
                continue;
            };
            if mark_of(e) != Some((PIN, &of)) {
                continue;
            }
            let Some(p) = Pin::decode(e.text_ref(Field::ScanTrimOutline)) else {
                continue;
            };
            let slot = have.slot(&p);
            let was = have.pins.iter().any(|q| q.at == p.at);
            let twin = names
                .station(self.doc, &p.at)
                .is_some_and(|s| !kept.contains(&s));
            if !stays.contains(&slot) && (was || twin) {
                self.out.push(gone(id));
            }
        }
        for p in want.pins.iter().filter(|p| mine(p)) {
            if !have.pins.contains(p) {
                self.part(want.id, PIN, &want.slot(p), Some(p.encode()));
            }
        }
    }

    fn small(&mut self, have: Option<&Sketch>, want: &Sketch) {
        let id = want.id;
        if have.map_or(want.wall.is_some(), |h| h.wall != want.wall) {
            self.part(id, WALL, "", want.wall.map(|w| w.encode()));
        }
        if have.map_or(want.turn != 0.0, |h| h.turn != want.turn) {
            let text = (want.turn != 0.0).then(|| want.turn.to_string());
            self.part(id, TURN, "", text);
        }
        if have.map_or(want.done, |h| h.done != want.done) {
            self.part(id, DONE, "", want.done.then(|| "1".into()));
        }
        if have.map_or(!want.by.is_empty(), |h| h.by != want.by) {
            self.part(id, BY, "", (!want.by.is_empty()).then(|| want.by.clone()));
        }
    }
}
