//! Where every sketch goes: placed on its own stations, set down on one with a size taken from the page, waiting for
//! stations nobody has typed yet, or still needing something said. Worked out each time and never stored.

use crate::align::{FitMode, Pair, Positions};
use crate::{Fit, Mls, Names, Outline, PinAt, Side, Sketch, SketchKind, Tps, fit, mls, rubber};
use cave_doc::Document;
use cave_id::Id;
use serde::Serialize;
use std::collections::{BTreeMap, HashMap};

/// Sizes on one page that differ by more than this give no estimate.
const AGREE: f64 = 1.2;

/// Two loops sharing more than this much of their ground are one drawing looped twice.
const SAME: f64 = 0.6;

/// Where the survey has everything, in each view's own frame.
#[derive(Clone, Debug, Default)]
pub struct Frames {
    /// East and north.
    pub plan: Positions,
    /// Along and up, for each run by its name.
    pub runs: BTreeMap<String, Positions>,
    /// Left, right, up and down at a station, metres.
    pub walls: HashMap<Id, [Option<f64>; 4]>,
}

/// What a sketch still needs from the person.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Need {
    /// What it is a drawing of.
    Kind,
    /// Stations: two, or one where the page gives a size; a section's one.
    Stations,
    /// A wall on a section.
    Wall,
    /// Another station or a wall, because the sizes on the page disagree.
    Size,
}

/// How a sketch stands.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(tag = "state", content = "of", rename_all = "lowercase")]
pub enum State {
    /// On its own stations.
    Placed,
    /// On one station, with a size taken from the page.
    Estimated,
    /// Everything is said; these stations (as they are to be read) are not in the survey yet. Empty when a section's
    /// wall is not measured yet.
    Waiting(Vec<String>),
    /// Something is still to be said.
    Needs(Need),
}

/// The bend of a placed sketch, when it has one.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(tag = "kind", rename_all = "lowercase")]
pub enum Bend {
    /// The bend sketches take.
    Mls(Mls),
    /// The bend scans placed before sketches keep until the cave is switched.
    Spline(Tps),
}

/// A sketch where it goes.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Spot {
    /// The view it is in: `map`, `profile:<run>` or `section:<station>`.
    pub view: String,
    /// Scan pixel to the view's metres (see [`Fit`]); the bend, when there is one, is used instead.
    pub matrix: [f64; 6],
    /// The bend.
    pub bend: Option<Bend>,
    /// How far its stations are missed, metres (root mean square), before any bend.
    pub rms: f64,
    /// The stations it is placed on.
    pub stations: Vec<Id>,
}

/// How a sketch stands and, once it can be placed, where.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Standing {
    /// The sketch.
    pub id: Id,
    /// How it stands.
    pub state: State,
    /// Enough is said for it to be complete, whether or not the survey is there yet.
    pub ready: bool,
    /// Where it goes.
    pub spot: Option<Spot>,
    /// Another sketch of the same drawing.
    pub twin: Option<Id>,
}

/// A sketch placed on its own stations, as a source of size for the others on its page.
struct Own {
    pairs: Vec<Pair>,
    size: f64,
    turn: f64,
    weight: f64,
}

struct Seen<'a> {
    s: &'a Sketch,
    view: Option<String>,
    /// The spots whose station is in the view, and the stations.
    pairs: Vec<Pair>,
    stations: Vec<Id>,
    own: Option<Own>,
}

/// How every one of `sketches` stands. Give all the sketches of a page together: one may lend another its size.
pub fn stand(doc: &Document, sketches: &[Sketch], frames: &Frames) -> Vec<Standing> {
    let names = Names::of(doc);
    let seen: Vec<Seen> = sketches
        .iter()
        .map(|s| look(doc, &names, s, frames))
        .collect();
    let mut pages: HashMap<&str, Vec<usize>> = HashMap::new();
    for (i, s) in sketches.iter().enumerate() {
        pages.entry(&s.page).or_default().push(i);
    }
    (0..seen.len())
        .map(|i| {
            let page = &pages[sketches[i].page.as_str()];
            let others: Vec<&Seen> = page
                .iter()
                .filter(|j| **j != i)
                .map(|j| &seen[*j])
                .collect();
            one(doc, &names, &seen[i], &others)
        })
        .collect()
}

fn look<'a>(doc: &Document, names: &Names, s: &'a Sketch, frames: &Frames) -> Seen<'a> {
    let pins: Vec<((f64, f64), Id)> = s
        .pins
        .iter()
        .filter_map(|p| Some(((p.x, p.y), names.station(doc, &p.at)?)))
        .collect();
    let mut out = Seen {
        s,
        view: None,
        pairs: Vec::new(),
        stations: Vec::new(),
        own: None,
    };
    let mut take = |at: &Positions| {
        for (spot, id) in &pins {
            if let Some(q) = at.get(id) {
                out.pairs.push((*spot, *q));
                out.stations.push(*id);
            }
        }
    };
    match s.kind {
        None => {}
        Some(SketchKind::Plan) => {
            take(&frames.plan);
            out.view = Some(crate::MAP.into());
        }
        Some(SketchKind::Profile) => {
            let kept = s
                .older
                .as_ref()
                .and_then(|o| o.view.strip_prefix("profile:"));
            // the run most of its stations are in; the first by name of several alike
            let run = kept.map(str::to_string).or_else(|| {
                let count = |at: &Positions| pins.iter().filter(|p| at.contains_key(&p.1)).count();
                let mut best: Option<(usize, &String)> = None;
                for (r, at) in &frames.runs {
                    let n = count(at);
                    if n > best.map_or(0, |b| b.0) {
                        best = Some((n, r));
                    }
                }
                best.map(|b| b.1.clone())
            });
            if let Some(run) = run {
                if let Some(at) = frames.runs.get(&run) {
                    take(at);
                }
                out.view = Some(format!("profile:{run}"));
            }
        }
        Some(SketchKind::Section) => {
            if let Some(o) = &s.older {
                out.view = Some(o.view.clone());
                out.stations.extend(s.older_section());
            } else if let Some((spot, id)) = pins.first() {
                out.view = Some(format!("section:{id}"));
                out.pairs.push((*spot, (0.0, 0.0)));
                out.stations.push(*id);
                if let Some(w) = s.wall
                    && let Some(d) = frames.walls.get(id).and_then(|m| m[side(w.side)])
                    && d > 0.0
                {
                    let far = (w.x - spot.0).hypot(w.y - spot.1);
                    if far > 1e-6 {
                        out.own = Some(Own {
                            size: d / far,
                            pairs: Vec::new(),
                            turn: 0.0,
                            weight: 1.0,
                        });
                    }
                }
            }
        }
    }
    if out.own.is_none() && (s.kind != Some(SketchKind::Section) || s.older.is_some()) {
        let mut pairs = out.pairs.clone();
        // fixed places in the view, on scans placed before sketches
        pairs.extend(s.pins.iter().filter_map(|p| match p.at {
            PinAt::Place(x, y) => Some(((p.x, p.y), (x, y))),
            _ => None,
        }));
        out.own = own(pairs);
    }
    out
}

fn side(s: Side) -> usize {
    match s {
        Side::Left => 0,
        Side::Right => 1,
        Side::Up => 2,
        Side::Down => 3,
    }
}

fn own(pairs: Vec<Pair>) -> Option<Own> {
    let m = fit(&pairs, FitMode::Rigid)?.matrix;
    let size = m[0].hypot(m[3]);
    if !(size.is_finite() && size > 0.0) {
        return None;
    }
    let span = |f: fn(&Pair) -> f64| {
        let (lo, hi) = pairs
            .iter()
            .map(f)
            .fold((f64::MAX, f64::MIN), |r, v| (r.0.min(v), r.1.max(v)));
        hi - lo
    };
    Some(Own {
        size,
        turn: m[3].atan2(m[0]),
        weight: pairs.len() as f64 * span(|p| p.0.0).hypot(span(|p| p.0.1)),
        pairs,
    })
}

/// The sketches of a page one may take its size from, whether or not they are placed yet: a plan another plan (for its
/// turn too), a profile another profile or else a plan, a section only another section.
fn lenders<'a, 'b>(k: SketchKind, others: &'b [&'a Seen<'a>]) -> Vec<&'b Seen<'a>> {
    let of = |want: SketchKind| -> Vec<&'b Seen<'a>> {
        others
            .iter()
            .copied()
            .filter(|o| {
                o.s.kind == Some(want)
                    && if want == SketchKind::Section {
                        o.own.is_some() || o.s.wall.is_some() && !o.s.pins.is_empty()
                    } else {
                        o.s.pins.len() > 1
                    }
            })
            .collect()
    };
    let same = of(k);
    if same.is_empty() && k == SketchKind::Profile {
        of(SketchKind::Plan)
    } else {
        same
    }
}

enum Borrow {
    None,
    Differ,
    Of { size: f64, turn: f64 },
}

fn borrow(k: SketchKind, from: &[&Seen]) -> Borrow {
    let own: Vec<&Own> = from.iter().filter_map(|s| s.own.as_ref()).collect();
    let (lo, hi) = own.iter().fold((f64::MAX, 0.0_f64), |r, o| {
        (r.0.min(o.size), r.1.max(o.size))
    });
    // the one with the most stations over the longest way counts most, and gives the turn
    let Some(best) = own
        .iter()
        .copied()
        .reduce(|a, b| if b.weight > a.weight { b } else { a })
    else {
        return Borrow::None;
    };
    if hi > AGREE * lo {
        return Borrow::Differ;
    }
    let all: f64 = own.iter().map(|o| o.weight).sum();
    Borrow::Of {
        size: own.iter().map(|o| o.size * o.weight).sum::<f64>() / all,
        turn: if k == SketchKind::Plan {
            best.turn
        } else {
            0.0
        },
    }
}

/// The matrix setting a scan down at `size` metres a pixel, turned by `turn`, with the spot `p` at `q`.
fn set_down(size: f64, turn: f64, p: (f64, f64), q: (f64, f64)) -> [f64; 6] {
    let (c, s) = (size * turn.cos(), size * turn.sin());
    // the scan's y goes down and the view's up: (px, py) is (px, -py) turned
    [
        c,
        s,
        q.0 - c * p.0 - s * p.1,
        s,
        -c,
        q.1 - s * p.0 + c * p.1,
    ]
}

fn one(doc: &Document, names: &Names, me: &Seen, others: &[&Seen]) -> Standing {
    let twin = others
        .iter()
        .find(|o| same_drawing(&me.s.outline, &o.s.outline))
        .map(|o| o.s.id);
    let done = |state, ready, spot| Standing {
        id: me.s.id,
        state,
        ready,
        spot,
        twin,
    };
    let Some(kind) = me.s.kind else {
        return done(State::Needs(Need::Kind), false, None);
    };
    let section = kind == SketchKind::Section;
    let from = lenders(kind, others);
    let spot = |matrix, bend, rms| {
        me.view.clone().map(|view| Spot {
            view,
            matrix,
            bend,
            rms,
            stations: me.stations.clone(),
        })
    };
    if let Some(own) = &me.own {
        let placed = if own.pairs.is_empty() {
            let (p, q) = me.pairs[0];
            spot(set_down(own.size, 0.0, p, q), None, 0.0)
        } else {
            let mode = me.s.fit;
            fit(&own.pairs, mode).and_then(|Fit { matrix, rms }| {
                let bend = match (mode, own.pairs.len() > 2, me.s.older.is_some()) {
                    (FitMode::Rubber, true, true) => rubber(&own.pairs).map(Bend::Spline),
                    (FitMode::Rubber, true, false) => mls(&own.pairs).map(Bend::Mls),
                    _ => None,
                };
                spot(matrix, bend, rms)
            })
        };
        if placed.is_some() {
            return done(State::Placed, true, placed);
        }
    }
    let ready = if section {
        !me.s.pins.is_empty() && (me.s.wall.is_some() || !from.is_empty())
    } else {
        me.s.pins.len() > 1 || me.s.pins.len() == 1 && !from.is_empty()
    };
    if !ready {
        let need = if section && !me.s.pins.is_empty() {
            Need::Wall
        } else {
            Need::Stations
        };
        return done(State::Needs(need), false, None);
    }
    if let Some((p, q)) = me.pairs.first() {
        match borrow(kind, &from) {
            Borrow::Of { size, turn } => {
                let by_hand = if kind == SketchKind::Plan {
                    me.s.turn
                } else {
                    0.0
                };
                let at = set_down(size, turn + by_hand, *p, *q);
                return done(State::Estimated, true, spot(at, None, 0.0));
            }
            Borrow::Differ => return done(State::Needs(Need::Size), true, None),
            // two stations straight above each other are one place on the map: nothing more typed will help
            Borrow::None if me.pairs.len() > 1 => {
                return done(State::Needs(Need::Size), false, None);
            }
            Borrow::None => {}
        }
    }
    let missing =
        me.s.pins
            .iter()
            .filter_map(|p| match (&p.at, names.station(doc, &p.at)) {
                (PinAt::Name(n), None) => Some(n.clone()),
                (_, Some(id)) if !me.stations.contains(&id) => doc.entity(id).map(|e| {
                    e.text(cave_doc::Field::StationLabel) // in the cave, but no shot reaches it yet
                }),
                _ => None,
            })
            .collect();
    done(State::Waiting(missing), true, None)
}

fn inside(o: &Outline, x: f64, y: f64) -> bool {
    let mut r = false;
    for i in 0..o.len() {
        let (a, b) = (o[i], o[(i + o.len() - 1) % o.len()]);
        if (a[1] > y) != (b[1] > y) && x < (b[0] - a[0]) * (y - a[1]) / (b[1] - a[1]) + a[0] {
            r = !r;
        }
    }
    r
}

/// True when two loops go round the same drawing: they share over 60% of the ground they cover between them.
pub fn same_drawing(a: &Outline, b: &Outline) -> bool {
    if a.len() < 3 || b.len() < 3 {
        return false;
    }
    let area = |o: &Outline| {
        o.iter()
            .fold([f64::MAX, f64::MAX, f64::MIN, f64::MIN], |r, p| {
                [
                    r[0].min(p[0]),
                    r[1].min(p[1]),
                    r[2].max(p[0]),
                    r[3].max(p[1]),
                ]
            })
    };
    let (p, q) = (area(a), area(b));
    if p[2] < q[0] || q[2] < p[0] || p[3] < q[1] || q[3] < p[1] {
        return false;
    }
    let all = [
        p[0].min(q[0]),
        p[1].min(q[1]),
        p[2].max(q[2]),
        p[3].max(q[3]),
    ];
    const N: usize = 24;
    let (mut both, mut any) = (0, 0);
    for i in 0..N {
        for j in 0..N {
            let x = all[0] + (all[2] - all[0]) * (i as f64 + 0.5) / N as f64;
            let y = all[1] + (all[3] - all[1]) * (j as f64 + 0.5) / N as f64;
            let (m, n) = (inside(a, x, y), inside(b, x, y));
            both += usize::from(m && n);
            any += usize::from(m || n);
        }
    }
    both as f64 > SAME * any as f64
}

/// The stations of the view that should be on this sketch and are not named yet, with where on the scan each is likely
/// to be (`at` is every station of the view it is in). None on a section, or before it is placed.
pub fn predicted(
    doc: &Document,
    s: &Sketch,
    standing: &Standing,
    at: &Positions,
) -> Vec<(Id, f64, f64)> {
    let Some(spot) = standing
        .spot
        .as_ref()
        .filter(|_| s.kind != Some(SketchKind::Section))
    else {
        return Vec::new();
    };
    let names = Names::of(doc);
    let named: Vec<(Id, (f64, f64))> = s
        .pins
        .iter()
        .filter_map(|p| Some((names.station(doc, &p.at)?, (p.x, p.y))))
        .collect();
    let back: Vec<Pair> = named
        .iter()
        .filter_map(|(id, p)| Some((*id, *p, at.get(id)?)))
        // the bend turns y over, so both ends are given with y the other way
        .map(|(_, p, q)| ((q.0, -q.1), (p.0, -p.1)))
        .collect();
    let bent = (back.len() > 2 && s.fit == FitMode::Rubber)
        .then(|| mls(&back))
        .flatten();
    let m = spot.matrix;
    let det = m[0] * m[4] - m[1] * m[3];
    let to_scan = |q: (f64, f64)| -> (f64, f64) {
        if let Some(b) = &bent {
            let p = b.at(q.0, -q.1);
            return (p.0, -p.1);
        }
        let (x, y) = (q.0 - m[2], q.1 - m[5]);
        ((m[4] * x - m[1] * y) / det, (m[0] * y - m[3] * x) / det)
    };
    let mut out: Vec<(Id, f64, f64)> = at
        .iter()
        .filter(|(id, _)| !named.iter().any(|n| n.0 == **id))
        .map(|(id, q)| (*id, to_scan(*q)))
        .filter(|(_, p)| s.outline.is_empty() || inside(&s.outline, p.0, p.1))
        .map(|(id, p)| (id, p.0, p.1))
        .collect();
    out.sort_by_key(|p| p.0);
    out
}
