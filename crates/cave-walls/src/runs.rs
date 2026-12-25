//! Wall polylines for a resolved survey.
//!
//! Walks the legs in resolution order, collecting each side's wall points. A run breaks at a
//! junction (three or more distinct ways out), at a station with no wall evidence at all, at a
//! closure leg, and where the next leg does not continue from the previous one's arrival. Each
//! break starts a new polyline rather than inventing a connection.
//!
//! What is not a break: a loop tie-in (the closure leg merges with the leg it runs alongside) and
//! a side written "P" (open passage is a reading; the run carries through it). Every point in every
//! run is a measured tick end or a splay tip; only which of them are joined can vary.

use crate::axes::{AXIS_TOLERANCE_DEG, Axes, passage_azimuth_at, stations_axes};
use crate::points::{Side, has_plan_evidence, station_wall_points, tick_azimuth, tick_end};
use cave_id::Id;
use cave_survey::{
    LegKind, LegResult, Reading, Splay, StationLrud, Vec3, effective_azimuth, is_plumb,
};
use std::collections::{BTreeMap, HashMap, HashSet};

/// Everything wall building reads. Positions may be raw or adjusted.
pub struct WallInput<'a> {
    /// Where each station is.
    pub stations: &'a BTreeMap<Id, Vec3>,
    /// The resolved legs in resolution order.
    pub legs: &'a [LegResult],
    /// What was read on each leg, by shot.
    pub readings: &'a HashMap<Id, Reading>,
    /// Walls measured at each station by the last shot arriving there.
    pub lruds: &'a HashMap<Id, StationLrud>,
    /// Walls typed on a trip's opening row, for stations nothing arrives at.
    pub start_lruds: &'a HashMap<Id, StationLrud>,
    /// Splays that may become wall points.
    pub splays: &'a [Splay],
}

/// One continuous wall line and the stations that contributed points to it.
#[derive(Clone, Debug, PartialEq)]
pub struct Run {
    /// The wall points in order (3D).
    pub points: Vec<Vec3>,
    /// Stations that contributed at least one point on this side, in run order, once each.
    pub stations: Vec<Id>,
}

/// Both walls of the passage.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Walls {
    /// Left-hand wall runs.
    pub left: Vec<Run>,
    /// Right-hand wall runs.
    pub right: Vec<Run>,
}

#[derive(Default)]
struct Buf {
    points: Vec<Vec3>,
    names: Vec<Id>,
    seen: HashSet<Id>,
    runs: Vec<Run>,
    /// A station with no point ends the run (a ledge), instead of being passed over (a wall).
    strict: bool,
}

impl Buf {
    fn new(strict: bool) -> Self {
        Buf {
            strict,
            ..Default::default()
        }
    }

    fn append(&mut self, pts: Vec<Vec3>, station: Id) {
        if pts.is_empty() {
            if self.strict {
                self.flush();
            }
            return;
        }
        self.points.extend(pts);
        if self.seen.insert(station) {
            self.names.push(station);
        }
    }

    fn flush(&mut self) {
        if self.points.len() >= 2 {
            self.runs.push(Run {
                points: std::mem::take(&mut self.points),
                stations: std::mem::take(&mut self.names),
            });
        }
        self.points.clear();
        self.names.clear();
        self.seen.clear();
    }
}

/// Builds the wall runs for both sides.
pub fn wall_runs(input: &WallInput) -> Walls {
    walk(input, false)
}

/// Builds the ledge lines: the near readings (`2.5/10`) joined from station to station. They break wherever a wall
/// would, and also at a station with no near reading on that side: a ledge is never carried past where it was seen.
/// Splays take no part (a splay hits the wall or the ledge, and nothing says which).
pub fn ledge_runs(input: &WallInput) -> Walls {
    walk(input, true)
}

fn walk(input: &WallInput, ledges: bool) -> Walls {
    let axes = stations_axes(input.stations, input.legs, AXIS_TOLERANCE_DEG);
    let mut counts: HashMap<Id, usize> = HashMap::new();
    for l in input.legs {
        *counts.entry(l.from).or_default() += 1;
        *counts.entry(l.to).or_default() += 1;
    }
    let mut by_station: HashMap<Id, Vec<&Splay>> = HashMap::new();
    for s in input.splays.iter().filter(|s| !s.exclude_from_plot) {
        by_station.entry(s.from).or_default().push(s);
    }
    // The station the axes never saw (never placed, or every leg a pitch) has no geometry to
    // cluster, so the old leg count is the only evidence left.
    let is_junction = |n: Id| -> bool {
        axes.get(&n).map_or_else(
            || counts.get(&n).copied().unwrap_or(0) > 2,
            Axes::is_junction,
        )
    };
    let arrival_az = |leg: &LegResult| input.readings.get(&leg.shot).and_then(effective_azimuth);

    let (mut left, mut right) = (Buf::new(ledges), Buf::new(ledges));
    let points_for =
        |name: Id, side: Side, lrud: Option<&StationLrud>, passage: Option<f64>| -> Vec<Vec3> {
            match input.stations.get(&name) {
                Some(&st) if ledges => {
                    let near = lrud.and_then(|l| match side {
                        Side::Left => l.left_near,
                        Side::Right => l.right_near,
                    });
                    tick_end(st, tick_azimuth(lrud, passage), side, near)
                        .into_iter()
                        .collect()
                }
                Some(&st) => station_wall_points(
                    st,
                    passage,
                    lrud,
                    by_station.get(&name).map_or(&[][..], |v| v.as_slice()),
                    side,
                ),
                None => Vec::new(),
            }
        };

    // The station a run BEGINS at is never any leg's arrival, so its own walls are seeded here.
    let seed = |leg: &LegResult, left: &mut Buf, right: &mut Buf| {
        let name = leg.from;
        if is_junction(name) {
            return;
        }
        let passage = passage_azimuth_at(&axes, name, arrival_az(leg));
        let mut lrud = input.lruds.get(&name).copied();
        if lrud.is_none()
            && let Some(start) = input.start_lruds.get(&name)
        {
            // The tick swings off the bearing the caver faced; a pitch has none, so a plumb or
            // bearing-less first leg gives no bearing and the passage direction is used instead.
            let plumb = input
                .readings
                .get(&leg.shot)
                .is_some_and(|r| r.azimuth_omitted || is_plumb(r));
            lrud = Some(StationLrud {
                azimuth: if plumb { None } else { arrival_az(leg) },
                ..*start
            });
        }
        left.append(points_for(name, Side::Left, lrud.as_ref(), passage), name);
        right.append(points_for(name, Side::Right, lrud.as_ref(), passage), name);
    };

    let mut prev_to: Option<Id> = None;
    for leg in input.legs {
        if leg.kind == LegKind::Closure {
            left.flush();
            right.flush();
            prev_to = None;
            continue;
        }
        let mut opens_run = prev_to.is_none();
        if prev_to.is_some_and(|p| p != leg.from) {
            // A second branch off a junction placed right after the first: what is buffered is a
            // real run, what is next is not part of it.
            left.flush();
            right.flush();
            opens_run = true;
        }
        if opens_run {
            seed(leg, &mut left, &mut right);
        }
        let name = leg.to;
        let lrud = input.lruds.get(&name);
        let passage = passage_azimuth_at(&axes, name, arrival_az(leg));
        let lp = points_for(name, Side::Left, lrud, passage);
        let rp = points_for(name, Side::Right, lrud, passage);
        if is_junction(name) {
            left.append(lp, name);
            right.append(rp, name);
            left.flush();
            right.flush();
        } else if lp.is_empty() && rp.is_empty() && !has_plan_evidence(lrud) {
            left.flush();
            right.flush();
        } else {
            left.append(lp, name);
            right.append(rp, name);
        }
        prev_to = Some(name);
    }
    left.flush();
    right.flush();
    Walls {
        left: left.runs,
        right: right.runs,
    }
}

/// Which LRUD dimension a tick draws.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TickSide {
    /// Left wall.
    Left,
    /// Right wall.
    Right,
    /// Ceiling.
    Up,
    /// Floor.
    Down,
}

impl TickSide {
    /// The lower-case name (`left`, `right`, `up`, `down`).
    pub fn name(self) -> &'static str {
        match self {
            TickSide::Left => "left",
            TickSide::Right => "right",
            TickSide::Up => "up",
            TickSide::Down => "down",
        }
    }
}

/// One measured LRUD dimension, drawn from its station to the wall it measured.
#[derive(Clone, Debug, PartialEq)]
pub struct LrudTick {
    /// The station the dimension was taken at.
    pub station: Id,
    /// Which dimension.
    pub side: TickSide,
    /// The station.
    pub from: Vec3,
    /// The measured wall, ceiling or floor.
    pub to: Vec3,
}

/// A station's LRUD as it is drawn: where the station is, what was read, and the bearing its sides are drawn along.
struct Faced {
    name: Id,
    at: Vec3,
    lrud: StationLrud,
    bearing: Option<f64>,
}

/// Every station with LRUD, in station order, each with its bearing (the caver's, else the passage's, else none).
fn faced(input: &WallInput) -> Vec<Faced> {
    let axes = stations_axes(input.stations, input.legs, AXIS_TOLERANCE_DEG);
    let arrival_az = |leg: &LegResult| input.readings.get(&leg.shot).and_then(effective_azimuth);
    // The leg the station's walls are faced along: the first one arriving (as `lruds` keeps), else (a trip's opening
    // row) the first one leaving.
    let mut arriving: HashMap<Id, &LegResult> = HashMap::new();
    let mut leaving: HashMap<Id, &LegResult> = HashMap::new();
    for leg in input.legs.iter().filter(|l| l.kind != LegKind::Closure) {
        arriving.entry(leg.to).or_insert(leg);
        leaving.entry(leg.from).or_insert(leg);
    }
    let mut out = Vec::new();
    for (&name, &st) in input.stations {
        let (lrud, leg) = match (input.lruds.get(&name), input.start_lruds.get(&name)) {
            (Some(l), _) => (*l, arriving.get(&name).or(leaving.get(&name)).copied()),
            (None, Some(start)) => {
                let leg = leaving.get(&name).copied();
                let plumb = leg
                    .and_then(|l| input.readings.get(&l.shot))
                    .is_some_and(|r| r.azimuth_omitted || is_plumb(r));
                let az = if plumb {
                    None
                } else {
                    leg.and_then(arrival_az)
                };
                (
                    StationLrud {
                        azimuth: az,
                        ..*start
                    },
                    leg,
                )
            }
            (None, None) => continue,
        };
        let passage = passage_azimuth_at(&axes, name, leg.and_then(arrival_az));
        out.push(Faced {
            name,
            at: st,
            lrud,
            bearing: tick_azimuth(Some(&lrud), passage),
        });
    }
    out
}

/// Every station's measured LRUD dimensions as segments, in station order. Left and right end at
/// the same points the wall lines use (same bearing rules: the caver's, else the passage's, else
/// none, so a pitch gets no invented direction); up and down are plumb. A length of 0 or an open
/// side draws nothing.
pub fn lrud_ticks(input: &WallInput) -> Vec<LrudTick> {
    let mut out = Vec::new();
    for Faced {
        name,
        at: st,
        lrud,
        bearing,
    } in faced(input)
    {
        let mut push = |side: TickSide, to: Option<Vec3>| {
            if let Some(to) = to.filter(|p| *p != st) {
                out.push(LrudTick {
                    station: name,
                    side,
                    from: st,
                    to,
                });
            }
        };
        push(TickSide::Left, tick_end(st, bearing, Side::Left, lrud.left));
        push(
            TickSide::Right,
            tick_end(st, bearing, Side::Right, lrud.right),
        );
        let plumb = |d: Option<f64>| {
            d.filter(|d| d.is_finite())
                .map(|d| Vec3::new(st.x, st.y, st.z + d))
        };
        push(TickSide::Up, plumb(lrud.up));
        push(TickSide::Down, plumb(lrud.down.map(|d| -d)));
    }
    out
}

/// How long the mark across a near reading is, in metres.
pub const LEDGE_MARK: f64 = 0.5;

/// A short mark across each left and right near reading (`2.5/10`: at 2.5), along the passage, in station order. The
/// near reading lies on the full tick, so without a mark a ledge read at one station alone would not show at all. A
/// side with no bearing gets none.
pub fn ledge_marks(input: &WallInput) -> Vec<[Vec3; 2]> {
    let mut out = Vec::new();
    for f in faced(input) {
        let Some(bearing) = f.bearing else { continue };
        let (dx, dy) = (
            bearing.to_radians().sin() * LEDGE_MARK / 2.0,
            bearing.to_radians().cos() * LEDGE_MARK / 2.0,
        );
        for (side, near) in [
            (Side::Left, f.lrud.left_near),
            (Side::Right, f.lrud.right_near),
        ] {
            if let Some(p) = tick_end(f.at, Some(bearing), side, near) {
                out.push([
                    Vec3::new(p.x - dx, p.y - dy, p.z),
                    Vec3::new(p.x + dx, p.y + dy, p.z),
                ]);
            }
        }
    }
    out
}
