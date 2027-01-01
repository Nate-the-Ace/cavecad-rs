//! Which stations each profile passes, and what of the drawings it shows.
//!
//! A survey (run) has a *natural* band: its longest chain with the station it ties in at in front. Its own profile
//! shows that and carries on one leg into the survey it leads to (its *automatic* band), or, once a person has set its
//! ends, the way through the stations they chose. A profile a person made is the way through its stations.
//!
//! A drawn line hangs on legs, not on a profile, so every profile passing a leg shows what is drawn there: turned to
//! read the way that profile walks the leg, and cut (for display only) where the line goes on to legs it does not pass.

use crate::profile::leg_infos;
use crate::solved::{Solved, solve};
use cave_doc::{AnchorPoint, AnchoredPath, Document, Frame};
use cave_geom::spline::{smooth_mixed, straight_flags};
use cave_id::Id;
use cave_profile::{
    Band, Graph, Run, Runs, StopReason, Ways, group_runs_linked, hierarchy, lay_out, unroll_band,
};
use serde::Serialize;
use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;

/// Samples per stretch where a line is cut at a profile's end.
const CUT_SAMPLES: usize = 8;

/// A survey solved once, with every way of laying its profiles out.
pub(crate) struct Bands<'a> {
    doc: &'a Document,
    pub s: Solved,
    pub graph: Graph,
    ways: Ways,
    pub grouped: Runs,
    ties: HashMap<String, Id>,
    run_of: HashMap<Id, usize>,
    natural: RefCell<HashMap<String, Option<Rc<Band>>>>,
}

/// A profile laid out, and how its ends came about.
pub(crate) struct Shown {
    pub band: Band,
    /// The name of a profile a person made; `None` for a survey's own.
    pub name: Option<String>,
    /// The stations it was told to go through (the ends found, while they are automatic).
    pub stops: Vec<Id>,
    /// True for a survey's own profile whose ends were found, not set.
    pub auto: bool,
}

/// A line, or the piece of it a profile passes, placed on a band.
pub(crate) struct Piece {
    pub points: Vec<[f64; 2]>,
    pub widths: Option<Vec<f64>>,
    pub closed: bool,
    pub straight: String,
    /// True when the line goes on past what is shown.
    pub clipped: bool,
}

/// Where stations are on a band: place in its order, and position.
pub(crate) type Spots = HashMap<Id, (usize, [f64; 2])>;

pub(crate) fn spots(band: &Band) -> Spots {
    band.stations
        .iter()
        .enumerate()
        .map(|(i, x)| (x.id, (i, [x.s, x.z])))
        .collect()
}

/// One leg as a frame on a band. A line keeps its distance off the leg on the side that is up when the leg is walked
/// `a` to `b` with the band; a band walking it the other way is a mirror image, so the side is turned over with it.
#[derive(Clone, Copy)]
struct Basis {
    a: [f64; 2],
    d: [f64; 2],
    len: f64,
    side: f64,
}

impl Basis {
    fn on(at: &Spots, (a, b): (Id, Id)) -> Option<Basis> {
        let ((ia, pa), (ib, pb)) = (*at.get(&a)?, *at.get(&b)?);
        let d = [pb[0] - pa[0], pb[1] - pa[1]];
        let len = d[0].hypot(d[1]);
        (len > 1e-9 && len.is_finite()).then_some(Basis {
            a: pa,
            d,
            len,
            side: if ia <= ib { 1.0 } else { -1.0 },
        })
    }
    fn place(&self, u: f64, v: f64) -> [f64; 2] {
        let v = v * self.side / self.len;
        [
            self.a[0] + u * self.d[0] - v * self.d[1],
            self.a[1] + u * self.d[1] + v * self.d[0],
        ]
    }
    fn read(&self, p: [f64; 2]) -> (f64, f64) {
        let r = [p[0] - self.a[0], p[1] - self.a[1]];
        (
            (r[0] * self.d[0] + r[1] * self.d[1]) / (self.len * self.len),
            self.side * (r[1] * self.d[0] - r[0] * self.d[1]) / self.len,
        )
    }
}

/// Drawings that go with one spot and are never cut: symbols, words and leaders.
fn is_stamp(kind: &str) -> bool {
    kind.starts_with("sym-") || matches!(kind, "text" | "callout" | "name")
}

/// Drawings that are nothing unless they are a loop: a cut one is closed straight across the cut.
fn is_loop(kind: &str) -> bool {
    kind.starts_with("fill-") || kind == "stone"
}

impl<'a> Bands<'a> {
    pub fn new(doc: &'a Document, use_adjustment: bool) -> Self {
        let s = solve(doc, use_adjustment);
        let infos = leg_infos(&s);
        let length: HashMap<Id, f64> =
            s.ex.legs
                .iter()
                .map(|l| {
                    let o = l.offset;
                    (l.shot, (o.x * o.x + o.y * o.y + o.z * o.z).sqrt())
                })
                .collect();
        let graph = Graph::new(&infos);
        let ways = Ways::new(&infos, &|shot| length.get(&shot).copied().unwrap_or(0.0));
        let grouped = group_runs_linked(&s.labels, &s.order, &infos);
        // The station each run ties in at, decided by the shot graph (the station on the parent's side of the leg that
        // placed the run), as the old app does. Only stations with a position count.
        let seq: HashMap<Id, usize> = s.order.iter().enumerate().map(|(i, id)| (*id, i)).collect();
        let ties = hierarchy(&grouped, &infos, &seq)
            .ties
            .into_iter()
            .filter_map(|(k, t)| t.filter(|t| s.positions.contains_key(t)).map(|t| (k, t)))
            .collect();
        let run_of = grouped
            .runs
            .iter()
            .enumerate()
            .flat_map(|(i, r)| r.stations.iter().map(move |x| (*x, i)))
            .collect();
        Bands {
            doc,
            s,
            graph,
            ways,
            grouped,
            ties,
            run_of,
            natural: RefCell::default(),
        }
    }

    fn z_of(&self, id: Id) -> Option<f64> {
        self.s.positions.get(&id).map(|p| p.z)
    }

    fn run(&self, key: &str) -> Option<&Run> {
        self.grouped.runs.iter().find(|r| r.key == key)
    }

    fn lay(&self, key: &str, chain: &[Id]) -> Band {
        lay_out(
            key,
            chain,
            &self.graph,
            &self.s.labels,
            &|id| self.z_of(id),
            &self.s.ex.lruds,
        )
    }

    /// A survey's own stations in a line, from the station it ties in at.
    pub fn natural(&self, key: &str) -> Option<Rc<Band>> {
        if let Some(b) = self.natural.borrow().get(key) {
            return b.clone();
        }
        let band = self.run(key).map(|run| {
            Rc::new(unroll_band(
                run,
                self.ties.get(key).copied(),
                &self.graph,
                &self.s.labels,
                &|id| self.z_of(id),
                &self.s.ex.lruds,
            ))
        });
        self.natural
            .borrow_mut()
            .insert(key.to_string(), band.clone());
        band
    }

    /// A survey's own profile while nobody has set its ends: its natural band, on to the survey it leads into (the
    /// shortest leg from its last station to another survey), and back to the one it came from where the notebook's
    /// order left that out. Stations keep the place the natural band gives them.
    pub fn automatic(&self, key: &str) -> Option<Band> {
        let natural = self.natural(key)?;
        let mut band = (*natural).clone();
        if band.stopped.is_some() || band.stations.is_empty() {
            return Some(band);
        }
        let on: HashSet<Id> = band.stations.iter().map(|x| x.id).collect();
        let mine = self.grouped.runs.iter().position(|r| r.key == key);
        let next = |at: Id| {
            self.ways.nearest(at, &|x| {
                !on.contains(&x)
                    && self.s.positions.contains_key(&x)
                    && self.run_of.get(&x).copied() != mine
            })
        };
        let mut chain: Vec<Id> = band.stations.iter().map(|x| x.id).collect();
        let (first, last) = (chain[0], chain[chain.len() - 1]);
        let end = next(last);
        let start = if band.tie.is_none() {
            next(first)
        } else {
            None
        };
        if let Some(e) = end {
            chain.push(e);
        }
        let start = start.filter(|s| Some(*s) != end);
        if let Some(s) = start {
            chain.insert(0, s);
        }
        if end.is_none() && start.is_none() {
            return Some(band);
        }
        let mut laid = self.lay(key, &chain);
        if start.is_some() {
            let by = laid.stations.get(1).map_or(0.0, |x| x.s);
            laid = laid.shifted(-by);
        }
        laid.tie = band.tie;
        laid.omitted = std::mem::take(&mut band.omitted);
        Some(laid)
    }

    /// The profile of this key as it shows, or `None` when there is none.
    pub fn shown(&self, key: &str) -> Option<Shown> {
        if let Some(p) = cave_draw::named_profile(self.doc, key) {
            let stops: Vec<Id> = p
                .stops
                .iter()
                .copied()
                .filter(|x| self.s.positions.contains_key(x))
                .collect();
            // a survey changed since may have parted its stations: show as far as it is joined, and say so
            let reach = (1..=stops.len())
                .rev()
                .find_map(|n| self.ways.through(&stops[..n]).map(|c| (n, c)));
            let (n, chain) = reach.unwrap_or_default();
            let mut band = self.lay(key, &chain);
            if n < stops.len() && band.stopped.is_none() {
                band.stopped = Some((stops[n], StopReason::NoLeg));
            }
            return Some(Shown {
                band,
                name: Some(p.name),
                stops,
                auto: false,
            });
        }
        let natural = self.natural(key)?;
        let stops: Vec<Id> = cave_draw::run_stops(self.doc, key)
            .into_iter()
            .filter(|x| self.s.positions.contains_key(x))
            .collect();
        if stops.len() >= 2
            && let Some(chain) = self.ways.through(&stops)
        {
            let mut band = self.lay(key, &chain);
            let at = spots(&natural);
            // Walked the natural way, stations keep their places, so what is laid out from them (a sheet's frame) stays put.
            let same = band.stations.windows(2).find_map(|w| {
                let ((i, p), (j, _)) = (at.get(&w[0].id)?, at.get(&w[1].id)?);
                (i.abs_diff(*j) == 1).then_some((i < j, p[0] - w[0].s))
            });
            if let Some((true, by)) = same {
                band = band.shifted(by);
            }
            band.tie = natural
                .tie
                .filter(|t| band.stations.first().is_some_and(|x| x.id == *t));
            return Some(Shown {
                band,
                name: None,
                stops,
                auto: false,
            });
        }
        let band = self.automatic(key)?;
        let way: Vec<Id> = band.stations.iter().map(|x| x.id).collect();
        let stops = self.fewest(&way);
        Some(Shown {
            band,
            name: None,
            stops,
            auto: true,
        })
    }

    /// The fewest stations that hold a profile to this way: its ends, and those between that keep it from taking a
    /// shorter way round a loop.
    pub fn fewest(&self, way: &[Id]) -> Vec<Id> {
        let (Some(first), Some(last)) = (way.first(), way.last()) else {
            return Vec::new();
        };
        let mut stops = vec![*first];
        if last != first {
            stops.push(*last);
        }
        while let Some(got) = self.ways.through(&stops).filter(|got| got != way) {
            let missed = way
                .iter()
                .find(|x| !got.contains(x))
                .or_else(|| way.iter().find(|x| !stops.contains(x)));
            let Some(missed) = missed else { break };
            stops.push(*missed);
            stops.sort_by_key(|x| way.iter().position(|w| w == x));
        }
        stops
    }

    /// The stations one leg on from an end of the band, nearest first: where the profile can be carried on to.
    pub fn next(&self, band: &Band, at_end: bool) -> Vec<Id> {
        let end = if at_end {
            band.stations.last()
        } else {
            band.stations.first()
        };
        end.map(|e| {
            self.ways
                .next(e.id)
                .into_iter()
                .filter(|x| {
                    self.s.positions.contains_key(x) && band.stations.iter().all(|y| y.id != *x)
                })
                .collect()
        })
        .unwrap_or_default()
    }

    /// True when the band walks this leg. `whole` accepts any two stations on it (a survey's own lines on its own
    /// band, as they have always been placed); otherwise they must be next to each other, or have lost the leg that
    /// joined them (a station was put in between).
    fn passes(&self, at: &Spots, (a, b): (Id, Id), whole: bool) -> bool {
        match (at.get(&a), at.get(&b)) {
            (Some((i, _)), Some((j, _))) => whole || i.abs_diff(*j) == 1 || !self.ways.joined(a, b),
            _ => false,
        }
    }

    /// Where the stations a line hangs on are as it was drawn: on its survey's own band, or, for a line that runs over
    /// more than one survey, on the way it follows itself.
    fn drawn_on(&self, home: &str, path: &AnchoredPath) -> Option<Spots> {
        if let Some(n) = self.natural(home) {
            let at = spots(&n);
            if path.stations().all(|x| at.contains_key(&x)) {
                return Some(at);
            }
        }
        let mut chain: Vec<Id> = Vec::new();
        for &(a, b) in &path.frames {
            if chain.is_empty() {
                chain = vec![a, b];
                continue;
            }
            if chain.windows(2).any(|w| (w[0], w[1]) == (a, b)) {
                continue;
            }
            let (first, last) = (chain[0], chain[chain.len() - 1]);
            let on: HashSet<Id> = chain.iter().copied().collect();
            let clear =
                |keep: Id| -> HashSet<Id> { on.iter().copied().filter(|x| *x != keep).collect() };
            let after = self.ways.shortest(last, a, &clear(last));
            let before = self.ways.shortest(b, first, &clear(first));
            let take_after = match (&after, &before) {
                (Some(x), Some(y)) => x.len() <= y.len(),
                (x, _) => x.is_some(),
            };
            if take_after {
                chain.extend(after?.into_iter().skip(1));
                if chain.last() != Some(&b) {
                    chain.push(b);
                }
            } else {
                let mut front = vec![a];
                front.extend(before?);
                front.dedup();
                front.extend(chain.into_iter().skip(1));
                chain = front;
            }
        }
        let distinct: HashSet<&Id> = chain.iter().collect();
        (distinct.len() == chain.len()).then(|| spots(&self.lay("", &chain)))
    }

    /// What of a line this band shows, oldest end first: all of it in one piece, the pieces on the legs it passes, or
    /// nothing. `home` is the survey the line is kept with; `own` is true on that survey's own natural layout.
    pub fn place(
        &self,
        at: &Spots,
        path: &AnchoredPath,
        home: &str,
        kind: &str,
        straight: &str,
        own: bool,
    ) -> Vec<Piece> {
        let on: Vec<Option<Basis>> = path
            .frames
            .iter()
            .map(|f| {
                self.passes(at, *f, own)
                    .then(|| Basis::on(at, *f))
                    .flatten()
            })
            .collect();
        if !path.is_valid() || on.iter().all(Option::is_none) {
            return Vec::new();
        }
        let basis = |p: &AnchorPoint| on[p.frame as usize];
        if on.iter().all(Option::is_some) {
            let points = path
                .points
                .iter()
                .filter_map(|p| Some(basis(p)?.place(p.u, p.v)))
                .collect();
            return vec![Piece {
                points,
                widths: path.widths.clone(),
                closed: path.closed,
                straight: straight.to_string(),
                clipped: false,
            }];
        }
        // the line as it was drawn, to follow it past its last point on a leg this band passes
        let Some(home_at) = self.drawn_on(home, path) else {
            return Vec::new();
        };
        let drawn: Vec<Option<Basis>> = path
            .frames
            .iter()
            .map(|f| Basis::on(&home_at, *f))
            .collect();
        let Some(whole) = path
            .points
            .iter()
            .map(|p| Some(drawn[p.frame as usize]?.place(p.u, p.v)))
            .collect::<Option<Vec<[f64; 2]>>>()
        else {
            return Vec::new();
        };
        if is_stamp(kind) {
            // it goes with the spot it marks: there or not, never cut
            let f = path.points[0].frame as usize;
            let (Some(to), Some(from)) = (on[f], drawn[f]) else {
                return Vec::new();
            };
            return vec![Piece {
                points: whole
                    .iter()
                    .map(|p| {
                        let (u, v) = from.read(*p);
                        to.place(u, v)
                    })
                    .collect(),
                widths: path.widths.clone(),
                closed: path.closed,
                straight: straight.to_string(),
                clipped: true,
            }];
        }
        let n = path.points.len();
        let flags = straight_flags(straight, n);
        let is_straight = |i: usize| flags.get(i).copied().unwrap_or(false);
        let curve = if n < 3 {
            let (a, b) = (whole[0], whole[n - 1]);
            (0..=CUT_SAMPLES)
                .map(|k| {
                    let f = k as f64 / CUT_SAMPLES as f64;
                    [a[0] + (b[0] - a[0]) * f, a[1] + (b[1] - a[1]) * f]
                })
                .collect()
        } else {
            smooth_mixed(&whole, path.closed, CUT_SAMPLES, &flags)
        };
        let weight = |i: usize| path.widths.as_ref().map_or(1.0, |w| w[i]);
        // the rest of a stretch from a point on the band, as far as its leg's end
        let follow = |i: usize, forward: bool| -> Vec<([f64; 2], f64)> {
            let f = path.points[i].frame as usize;
            let (Some(to), Some(from)) = (on[f], drawn[f]) else {
                return Vec::new();
            };
            let inside = |u: f64| (0.0..=1.0).contains(&u);
            let mut was = (path.points[i].u, path.points[i].v);
            if !inside(was.0) {
                return Vec::new();
            }
            let other = if forward {
                (i + 1) % n
            } else {
                (i + n - 1) % n
            };
            let base = if forward {
                i * CUT_SAMPLES
            } else {
                other * CUT_SAMPLES
            };
            let mut out = Vec::new();
            for k in 1..=CUT_SAMPLES {
                let j = if forward {
                    base + k
                } else {
                    base + CUT_SAMPLES - k
                };
                let Some(p) = curve.get(j) else { break };
                let now = from.read(*p);
                let part = k as f64 / CUT_SAMPLES as f64;
                let w = weight(i) + (weight(other) - weight(i)) * part;
                if inside(now.0) {
                    out.push((to.place(now.0, now.1), w));
                    was = now;
                    continue;
                }
                let edge = if now.0 > 1.0 { 1.0 } else { 0.0 };
                let t = (edge - was.0) / (now.0 - was.0);
                out.push((to.place(edge, was.1 + (now.1 - was.1) * t), w));
                break;
            }
            out
        };
        let shows = |i: usize| basis(&path.points[i]).is_some();
        // a loop is read from just after a point that does not show, so no piece runs over its start
        let start = if path.closed {
            (0..n).find(|i| !shows(*i)).map_or(0, |i| i + 1)
        } else {
            0
        };
        let mut out: Vec<Piece> = Vec::new();
        let mut cur: Vec<([f64; 2], f64, bool)> = Vec::new();
        for step in 0..n {
            let i = (start + step) % n;
            let Some(b) = basis(&path.points[i]) else {
                continue;
            };
            if cur.is_empty() && (path.closed || i > 0) {
                let before = (i + n - 1) % n;
                let lead = follow(i, false);
                cur.extend(
                    lead.into_iter()
                        .rev()
                        .map(|(p, w)| (p, w, is_straight(before))),
                );
            }
            let p = &path.points[i];
            cur.push((b.place(p.u, p.v), weight(i), is_straight(i)));
            let ends = !path.closed && i + 1 == n;
            if ends || !shows((i + 1) % n) {
                if !ends {
                    cur.extend(
                        follow(i, true)
                            .into_iter()
                            .map(|(p, w)| (p, w, is_straight(i))),
                    );
                }
                let mut got = std::mem::take(&mut cur);
                got.dedup_by(|x, y| (x.0[0] - y.0[0]).hypot(x.0[1] - y.0[1]) < 1e-6);
                if got.len() < 2 {
                    continue;
                }
                let closed = path.closed && is_loop(kind) && got.len() >= 3;
                if closed && let Some(l) = got.last_mut() {
                    l.2 = true;
                }
                let any = got.iter().any(|x| x.2);
                out.push(Piece {
                    points: got.iter().map(|x| x.0).collect(),
                    widths: path
                        .widths
                        .as_ref()
                        .map(|_| got.iter().map(|x| x.1).collect()),
                    closed,
                    straight: if any {
                        got.iter().map(|x| if x.2 { '1' } else { '0' }).collect()
                    } else {
                        String::new()
                    },
                    clipped: true,
                });
            }
        }
        out
    }

    /// A leg laid flat as it was drawn, for a line on a leg no survey's own band passes: across by its plan length, up
    /// by its rise.
    pub fn flat(&self, a: Id, b: Id) -> Option<([f64; 2], [f64; 2])> {
        let leg = self
            .graph
            .leg_between(a, b)
            .or_else(|| self.graph.tie_leg_between(a, b))?;
        Some(([0.0, self.z_of(a)?], [leg.plan.abs(), self.z_of(b)?]))
    }

    /// The survey a leg is drawn with: the one shown when its own band passes the leg, else the first whose does.
    fn survey_of(&self, shown: &str, a: Id, b: Id) -> Option<String> {
        let passes = |key: &str| {
            self.natural(key).is_some_and(|n| {
                let at = spots(&n);
                matches!((at.get(&a), at.get(&b)), (Some((i, _)), Some((j, _))) if i.abs_diff(*j) == 1)
            })
        };
        if passes(shown) {
            return Some(shown.to_string());
        }
        let near: HashSet<usize> = [a, b]
            .iter()
            .filter_map(|x| self.run_of.get(x).copied())
            .collect();
        let of = |i: &usize| self.grouped.runs[*i].key.clone();
        let mut near: Vec<usize> = near.into_iter().collect();
        near.sort_unstable();
        near.iter()
            .map(of)
            .find(|k| passes(k))
            .or_else(|| self.run(shown).map(|r| r.key.clone()))
            .or_else(|| near.first().map(of))
    }

    /// The survey a line drawn at `points` on this profile is kept with: that of the leg most of it hangs on. Every
    /// profile passing the leg then shows it, and no leg is ever drawn twice over.
    pub fn home(&self, key: &str, band: &Band, points: &[[f64; 2]]) -> String {
        let frames = frames_of(band);
        let leg = cave_doc::anchor_stroke(points, &frames, None)
            .ok()
            .and_then(|p| {
                let mut count = vec![0_usize; p.frames.len()];
                for x in &p.points {
                    count[x.frame as usize] += 1;
                }
                let most = count.iter().copied().max()?;
                Some(p.frames[count.iter().position(|c| *c == most)?])
            });
        leg.and_then(|(a, b)| self.survey_of(key, a, b))
            .unwrap_or_else(|| key.to_string())
    }
}

/// A band's legs as frames a new line hangs on.
pub(crate) fn frames_of(band: &Band) -> Vec<Frame> {
    band.stations
        .windows(2)
        .map(|w| Frame {
            a: w[0].id,
            b: w[1].id,
            pa: [w[0].s, w[0].z],
            pb: [w[1].s, w[1].z],
            za: 0.0,
            zb: 0.0,
        })
        .collect()
}

/// What a line drawn on a profile hangs on, and which survey it is kept with.
pub struct ProfileSpace<'a> {
    bands: Bands<'a>,
    key: String,
    band: Band,
    /// The profile's legs, in its order.
    pub frames: Vec<Frame>,
}

impl ProfileSpace<'_> {
    /// The survey a line drawn at `points` (this profile's metres) is kept with (`Field::FeatureRun`).
    pub fn home(&self, points: &[[f64; 2]]) -> String {
        self.bands.home(&self.key, &self.band, points)
    }

    /// True when some of the line goes on to legs this profile does not pass: it cannot be reshaped here.
    pub fn goes_past(&self, path: &AnchoredPath, home: &str) -> bool {
        let at = spots(&self.band);
        let own = home == self.key;
        !path.frames.iter().all(|f| self.bands.passes(&at, *f, own))
    }
}

/// The space lines are drawn in on the profile of this key, or `None` when there is none.
pub fn profile_space<'a>(
    doc: &'a Document,
    key: &str,
    use_adjustment: bool,
) -> Option<ProfileSpace<'a>> {
    let bands = Bands::new(doc, use_adjustment);
    let band = bands.shown(key)?.band;
    let frames = frames_of(&band);
    Some(ProfileSpace {
        bands,
        key: key.to_string(),
        band,
        frames,
    })
}

/// Why a profile cannot go through these stations, in words; `None` when it can.
pub fn profile_refusal(doc: &Document, stops: &[Id]) -> Option<String> {
    let b = Bands::new(doc, false);
    let name = |x: &Id| b.s.labels.get(x).cloned().unwrap_or_default();
    if let Some(x) = stops.iter().find(|x| !b.s.positions.contains_key(x)) {
        let label = doc
            .entity(*x)
            .map(|e| e.text(cave_doc::Field::StationLabel))
            .unwrap_or_default();
        return Some(format!("{label} is not joined to the survey."));
    }
    if stops.len() < 2 || b.ways.through(stops).is_some() {
        return None;
    }
    let none = HashSet::new();
    for w in stops.windows(2) {
        if b.ways.shortest(w[0], w[1], &none).is_none() {
            return Some(format!(
                "No survey joins {} and {}.",
                name(&w[0]),
                name(&w[1])
            ));
        }
    }
    let list: Vec<String> = stops.iter().map(name).collect();
    Some(format!(
        "A profile cannot go through {} without coming back over itself.",
        list.join(", ")
    ))
}

/// A change to where a profile goes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ProfileMove {
    /// Start it at this station.
    First(Id),
    /// End it at this station.
    Last(Id),
    /// Have it pass this station.
    Through(Id),
    /// No longer hold it to this station.
    Without(Id),
    /// The same way from its other end.
    Turn,
}

/// The stations that make the profile of this key go where `change` says, or why it cannot, in words. An end moved along
/// the profile shortens it and one moved to the next station on carries it on; any other goes by the shortest way.
pub fn profile_moved(doc: &Document, key: &str, change: ProfileMove) -> Result<Vec<Id>, String> {
    let b = Bands::new(doc, false);
    let shown = b.shown(key).ok_or("There is no such profile.")?;
    let mut way: Vec<Id> = shown.band.stations.iter().map(|x| x.id).collect();
    if way.is_empty() {
        return Err("This profile has no stations left in the survey.".into());
    }
    let place = |x: Id| way.iter().position(|w| *w == x);
    let settled = |stops: Vec<Id>| -> Result<Vec<Id>, String> {
        if stops.len() < 2 {
            return Err("A profile needs two different stations.".into());
        }
        profile_refusal(doc, &stops).map_or(Ok(stops), Err)
    };
    match change {
        ProfileMove::Turn => {
            way.reverse();
            settled(b.fewest(&way))
        }
        ProfileMove::First(x) | ProfileMove::Last(x) => {
            let last = matches!(change, ProfileMove::Last(_));
            let end = if last { way[way.len() - 1] } else { way[0] };
            if let Some(i) = place(x) {
                let kept = if last { &way[..=i] } else { &way[i..] };
                return settled(b.fewest(kept));
            }
            if b.ways.joined(end, x) {
                way.insert(if last { way.len() } else { 0 }, x);
                return settled(b.fewest(&way));
            }
            // the other end stays, and what it was told to pass while there is still a way through them
            let mut stops = shown.stops.clone();
            let n = stops.len();
            if n < 2 {
                stops = vec![way[0], way[way.len() - 1]];
            }
            let n = stops.len().max(n);
            stops[if last { n - 1 } else { 0 }] = x;
            if b.ways.through(&stops).is_none() {
                stops = vec![stops[0], stops[n - 1]];
            }
            settled(stops)
        }
        ProfileMove::Through(x) => {
            if place(x).is_some() {
                return settled(shown.stops);
            }
            let stops = shown.stops;
            let best = (1..stops.len())
                .filter_map(|i| {
                    let mut with = stops.clone();
                    with.insert(i, x);
                    let way = b.ways.through(&with)?;
                    Some((b.ways.length(&way), i, with))
                })
                .min_by_key(|(n, i, _)| (*n, *i));
            match best {
                Some((_, _, with)) => Ok(with),
                None => {
                    let mut with = stops;
                    with.insert(with.len().saturating_sub(1), x);
                    settled(with)
                }
            }
        }
        ProfileMove::Without(x) => settled(shown.stops.into_iter().filter(|s| *s != x).collect()),
    }
}

/// A stretch of a profile that is also on a survey's own band: where that survey's scans go. A place `s` on the survey's
/// band is at `sign * s + shift` here.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Share {
    /// The survey.
    pub run: String,
    /// `1`, or `-1` where this profile walks it the other way.
    pub sign: f64,
    /// See above.
    pub shift: f64,
    /// The first and last of this profile's stations on the stretch, by place in its order.
    pub span: (usize, usize),
}

/// Where a profile's scans go (see [`profile_scan_room`]).
#[derive(Clone, Debug, Default)]
pub struct ScanRoom {
    /// The profile's stations in order with their places.
    pub stations: Vec<(Id, [f64; 2])>,
    /// Places of stations beyond the profile's ends, on the same line: a page matched to them stays where it was when
    /// the ends move.
    pub beyond: Vec<(Id, [f64; 2])>,
    /// Where the profile was cut short of its survey (at its start, at its end): its own scans show no further.
    pub cut: [Option<f64>; 2],
    /// Stretches that lie on surveys' own bands (this profile's own survey left out).
    pub shares: Vec<Share>,
}

/// Where scans go on the profile of this key, or `None` when there is none.
pub fn profile_scan_room(doc: &Document, key: &str, use_adjustment: bool) -> Option<ScanRoom> {
    let b = Bands::new(doc, use_adjustment);
    let shown = b.shown(key)?;
    let st = &shown.band.stations;
    let mut room = ScanRoom {
        stations: st.iter().map(|x| (x.id, [x.s, x.z])).collect(),
        ..Default::default()
    };
    let mut runs: Vec<usize> = st
        .iter()
        .filter_map(|x| b.run_of.get(&x.id).copied())
        .collect();
    runs.sort_unstable();
    runs.dedup();
    let on: HashSet<Id> = st.iter().map(|x| x.id).collect();
    let (lo, hi) = (
        st.first().map_or(0.0, |x| x.s),
        st.last().map_or(0.0, |x| x.s),
    );
    let mut beyond: Vec<(Id, [f64; 2])> = Vec::new();
    for i in runs {
        let run = &b.grouped.runs[i].key;
        let Some(natural) = b.natural(run) else {
            continue;
        };
        let at = spots(&natural);
        let mut shares: Vec<Share> = Vec::new();
        for k in 1..st.len() {
            let (Some((i, p)), Some((j, _))) = (at.get(&st[k - 1].id), at.get(&st[k].id)) else {
                continue;
            };
            if i.abs_diff(*j) != 1 {
                continue;
            }
            let sign = if i < j { 1.0 } else { -1.0 };
            match shares.last_mut() {
                Some(s) if s.span.1 == k - 1 && s.sign == sign => s.span.1 = k,
                _ => shares.push(Share {
                    run: run.clone(),
                    sign,
                    shift: st[k - 1].s - sign * p[0],
                    span: (k - 1, k),
                }),
            }
        }
        for s in &shares {
            let own = run == key;
            for x in &natural.stations {
                let there = s.sign * x.s + s.shift;
                // past an end this stretch reaches, never beside the way
                let past =
                    (s.span.0 == 0 && there < lo) || (s.span.1 + 1 == st.len() && there > hi);
                if on.contains(&x.id) || !(past || own) || beyond.iter().any(|(id, _)| *id == x.id)
                {
                    continue;
                }
                if own && !shown.auto {
                    let side = usize::from(there > hi);
                    if there < lo || there > hi {
                        room.cut[side] = Some([lo, hi][side]);
                    }
                }
                beyond.push((x.id, [there, x.z]));
            }
        }
        if run != key {
            room.shares.extend(shares);
        }
    }
    room.beyond = beyond;
    Some(room)
}
