//! Lofting the station rings into triangle strips.

use crate::frame::{Frame, RingPoint, cross, frame_at, normalize, ring_at};
use crate::smooth::{self, SectionWall};
use cave_id::Id;
use cave_survey::{LegKind, LegResult, Splay, StationLrud, Vec3};
use cave_walls::{AXIS_TOLERANCE_DEG, Axes, plan_bearing, stations_axes};
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet, VecDeque};
use std::f64::consts::PI;

/// A leg no longer than this (metres) has no direction: an equate, not a passage.
const ZERO_LEG: f64 = 1e-9;

/// How the passage is coloured.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ColorMode {
    /// One colour per survey trip.
    Trip,
    /// Shallow to deep.
    Depth,
}

/// The tube's colour for each trip, by trip index (repeating).
pub const TRIP_COLORS: [[f64; 3]; 6] = [
    [0.85, 0.84, 0.78],
    [0.90, 0.55, 0.30],
    [0.40, 0.70, 0.90],
    [0.60, 0.85, 0.45],
    [0.88, 0.48, 0.62],
    [0.75, 0.70, 0.35],
];

/// The tube's depth colour at height share `t` (0 the lowest point of the cave, 1 the highest).
pub fn depth_color(t: f64) -> [f64; 3] {
    let t = if t.is_finite() {
        t.clamp(0.0, 1.0)
    } else {
        0.5
    };
    [0.25 + 0.60 * t, 0.45 + 0.40 * t, 0.70 + 0.25 * (1.0 - t)]
}

/// How two neighbouring rings are joined.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LoftMode {
    /// The old app's rule: sample `max(len)` evenly spaced angles and take each ring's nearest
    /// measured point. Clustered measurements merge, so some measured points never appear. Kept for
    /// parity checks against the old output.
    Nearest,
    /// Every measured point of both rings becomes a vertex: strips run between the union of both
    /// rings' angles, each ring read by straight interpolation between its neighbouring points.
    Full,
    /// The drawn section wall where a station has one, else its measured ring, every ring resampled
    /// to the same points and carried smoothly between stations (see `smooth`). Draws between
    /// measurements on purpose.
    Smooth,
}

/// Everything the mesh is built from. Positions may be raw or adjusted.
pub struct MeshInput<'a> {
    /// Where each station is.
    pub stations: &'a BTreeMap<Id, Vec3>,
    /// The resolved legs in resolution order.
    pub legs: &'a [LegResult],
    /// Splays that may become wall points.
    pub splays: &'a [Splay],
    /// The walls on the first shot arriving at each station.
    pub first_arrival_lruds: &'a HashMap<Id, StationLrud>,
    /// Walls typed on a trip's opening row, for stations nothing arrives at.
    pub start_lruds: &'a HashMap<Id, StationLrud>,
    /// Trip index of each station.
    pub station_trip: &'a HashMap<Id, usize>,
    /// Colouring.
    pub color: ColorMode,
    /// How rings are joined.
    pub loft: LoftMode,
    /// Draw a section through a station with no measurements, blended from its nearest measured
    /// neighbours and drawn paler. An inference, never a measurement, so it is optional.
    pub fill_gaps: bool,
    /// Drawn section walls by station, used by [`LoftMode::Smooth`] only.
    pub section_walls: &'a HashMap<Id, SectionWall>,
}

/// Flat triangle buffers: every triangle has its own three vertices and a flat normal.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Mesh {
    /// x, y, z per vertex.
    pub positions: Vec<f64>,
    /// Unit normal per vertex.
    pub normals: Vec<f64>,
    /// Red, green, blue per vertex.
    pub colors: Vec<f64>,
    /// Triangle indices (`0, 1, 2, 3, 4, 5, ...`).
    pub indices: Vec<u32>,
    /// How many unmeasured stations were given an inferred section.
    pub filled: usize,
    /// `(min, max)` around the stations, rings and all, or `None` when empty.
    pub bounds: Option<(Vec3, Vec3)>,
    /// Things a caver should check, in words (a drawn wall that misses its measurements, or that
    /// could not be used).
    pub notes: Vec<String>,
}

impl Mesh {
    /// Number of triangles.
    pub fn triangles(&self) -> usize {
        self.indices.len() / 3
    }

    fn quad(&mut self, p: [Vec3; 4], col_a: [f64; 3], col_b: [f64; 3]) {
        for (a, b, c, col) in [(p[0], p[1], p[2], col_b), (p[0], p[2], p[3], col_a)] {
            let Some(n) = normalize(cross(b.minus(a), c.minus(a))) else {
                continue;
            };
            let base = (self.positions.len() / 3) as u32;
            for v in [a, b, c] {
                self.positions.extend([v.x, v.y, v.z]);
                self.normals.extend([n.x, n.y, n.z]);
                self.colors.extend(col);
            }
            self.indices.extend([base, base + 1, base + 2]);
        }
    }

    fn grow(&mut self, p: Vec3) {
        self.bounds = Some(match self.bounds {
            None => (p, p),
            Some((lo, hi)) => (
                Vec3::new(lo.x.min(p.x), lo.y.min(p.y), lo.z.min(p.z)),
                Vec3::new(hi.x.max(p.x), hi.y.max(p.y), hi.z.max(p.z)),
            ),
        });
    }
}

fn nearest_by_angle(ring: &[RingPoint], angle: f64) -> RingPoint {
    let mut best = ring[0];
    let mut best_gap = f64::INFINITY;
    for r in ring {
        let mut gap = (r.angle - angle).abs();
        if gap > PI {
            gap = 2.0 * PI - gap;
        }
        if gap < best_gap {
            best_gap = gap;
            best = *r;
        }
    }
    best
}

/// Strips between two rings, sampled at `max(len)` evenly spaced angles; each strip takes the
/// nearest measured point of each ring.
fn loft(mesh: &mut Mesh, a: &[RingPoint], b: &[RingPoint], col_a: [f64; 3], col_b: [f64; 3]) {
    let n = a.len().max(b.len());
    if n < 3 || a.is_empty() || b.is_empty() {
        return;
    }
    let angle_of = |i: usize| -PI + 2.0 * PI * ((i % n) as f64 / n as f64);
    for i in 0..n {
        let (a0, a1) = (
            nearest_by_angle(a, angle_of(i)),
            nearest_by_angle(a, angle_of(i + 1)),
        );
        let (b0, b1) = (
            nearest_by_angle(b, angle_of(i)),
            nearest_by_angle(b, angle_of(i + 1)),
        );
        mesh.quad([a0.p, a1.p, b1.p, b0.p], col_a, col_b);
    }
}

fn lerp3(a: Vec3, b: Vec3, t: f64) -> Vec3 {
    Vec3::new(
        a.x + (b.x - a.x) * t,
        a.y + (b.y - a.y) * t,
        a.z + (b.z - a.z) * t,
    )
}

/// Reads a cyclic, angle-sorted list at `theta` by straight interpolation between neighbours.
fn cyclic_interp<T: Copy>(
    angles: &[f64],
    vals: &[T],
    theta: f64,
    lerp: impl Fn(T, T, f64) -> T,
) -> T {
    let n = angles.len();
    if n == 1 {
        return vals[0];
    }
    let (i0, i1, a0, a1) = match angles.iter().position(|&a| a > theta) {
        Some(0) => (n - 1, 0, angles[n - 1] - 2.0 * PI, angles[0]),
        Some(h) => (h - 1, h, angles[h - 1], angles[h]),
        None => (n - 1, 0, angles[n - 1], angles[0] + 2.0 * PI),
    };
    let t = if (a1 - a0).abs() < 1e-12 {
        0.0
    } else {
        (theta - a0) / (a1 - a0)
    };
    lerp(vals[i0], vals[i1], t)
}

/// A ring reduced to one point per angle: where two measurements share an angle the farther one
/// wins (the wall is at least that far), as the old sketched-section rings did.
struct Envelope {
    angles: Vec<f64>,
    points: Vec<Vec3>,
    radii: Vec<f64>,
}

fn envelope(ring: &[RingPoint], center: Vec3) -> Envelope {
    let mut e = Envelope {
        angles: Vec::new(),
        points: Vec::new(),
        radii: Vec::new(),
    };
    for r in ring {
        let radius = r.p.minus(center).norm();
        if let Some(last) = e.angles.last()
            && (r.angle - last).abs() < 1e-9
        {
            let k = e.angles.len() - 1;
            if radius > e.radii[k] {
                e.points[k] = r.p;
                e.radii[k] = radius;
            }
            continue;
        }
        e.angles.push(r.angle);
        e.points.push(r.p);
        e.radii.push(radius);
    }
    e
}

/// Strips through EVERY measured point of both rings.
fn loft_full(mesh: &mut Mesh, a: &Envelope, b: &Envelope, col_a: [f64; 3], col_b: [f64; 3]) {
    if a.angles.len() < 3 || b.angles.len() < 3 {
        return;
    }
    let mut angles: Vec<f64> = a.angles.iter().chain(&b.angles).copied().collect();
    angles.sort_by(|x, y| x.partial_cmp(y).unwrap_or(std::cmp::Ordering::Equal));
    angles.dedup_by(|x, y| (*x - *y).abs() < 1e-9);
    let m = angles.len();
    for k in 0..m {
        let (t0, t1) = (
            angles[k],
            if k + 1 == m {
                angles[0] + 2.0 * PI
            } else {
                angles[k + 1]
            },
        );
        let at = |e: &Envelope, t: f64| cyclic_interp(&e.angles, &e.points, t, lerp3);
        mesh.quad([at(a, t0), at(a, t1), at(b, t1), at(b, t0)], col_a, col_b);
    }
}

fn tint(c: [f64; 3]) -> [f64; 3] {
    [c[0] * 0.5 + 0.225, c[1] * 0.5 + 0.275, c[2] * 0.5 + 0.31]
}

/// The direction of travel through a station: the mean of the unit vectors of the legs touching it,
/// with legs that leave the same way folded to one so a tie-in does not tilt the ring.
fn direction_at(
    name: Id,
    legs_at: &[&LegResult],
    stations: &BTreeMap<Id, Vec3>,
    axes: &HashMap<Id, Axes>,
) -> Option<Vec3> {
    let mut sum = Vec3::ZERO;
    let mut n = 0;
    let mut seen: HashSet<usize> = HashSet::new();
    for leg in legs_at {
        let (Some(&a), Some(&b)) = (stations.get(&leg.from), stations.get(&leg.to)) else {
            continue;
        };
        let Some(v) = normalize(b.minus(a)) else {
            continue;
        };
        let outward = if leg.from == name {
            plan_bearing(a, b)
        } else {
            plan_bearing(b, a)
        };
        if let Some(way) = axes.get(&name).and_then(|ax| ax.nearest_cluster(outward))
            && !seen.insert(way)
        {
            continue;
        }
        sum = sum.plus(v);
        n += 1;
    }
    (n > 0).then(|| normalize(sum)).flatten()
}

/// The two end rings of one ordinary leg, as the mesh used them.
#[derive(Clone, Debug)]
pub struct LegRings {
    /// The leg's shot.
    pub shot: Id,
    /// Start station.
    pub from: Id,
    /// End station.
    pub to: Id,
    /// Direction of travel used for the start ring's plane.
    pub dir_a: Vec3,
    /// Direction of travel used for the end ring's plane.
    pub dir_b: Vec3,
    /// Start position.
    pub a: Vec3,
    /// End position.
    pub b: Vec3,
    /// Ring at the start (measured points, or an inferred section when `inferred_a`).
    pub ring_a: Vec<RingPoint>,
    /// Ring at the end.
    pub ring_b: Vec<RingPoint>,
    /// The start ring is an inference from neighbours, not a measurement.
    pub inferred_a: bool,
    /// The end ring is an inference from neighbours, not a measurement.
    pub inferred_b: bool,
}

/// A cut across a passage between two rings, `t` of the way from the first to the second
/// (0 = at the start station, 1 = at the end): `(angle, world point)` around the axis, using every
/// measured point of both rings (the same rule as the tube's full lofting, so a cut at a station is
/// the tube's own ring there). `None` when a ring the cut needs has fewer than three points.
pub fn cut_outline(rings: &LegRings, t: f64) -> Option<Vec<(f64, Vec3)>> {
    const AT_END: f64 = 1e-6;
    let (need_a, need_b) = (t < 1.0 - AT_END, t > AT_END);
    if (need_a && rings.ring_a.len() < 3) || (need_b && rings.ring_b.len() < 3) {
        return None;
    }
    // At a station the cut is that station's own ring, with no extra vertices from the far end.
    if !need_b || !need_a {
        let (ring, centre) = if need_a {
            (&rings.ring_a, rings.a)
        } else {
            (&rings.ring_b, rings.b)
        };
        let e = envelope(ring, centre);
        return (e.angles.len() >= 3).then(|| e.angles.into_iter().zip(e.points).collect());
    }
    let (ea, eb) = (
        envelope(&rings.ring_a, rings.a),
        envelope(&rings.ring_b, rings.b),
    );
    if ea.angles.len() < 3 || eb.angles.len() < 3 {
        return None;
    }
    let mut angles: Vec<f64> = ea.angles.iter().chain(&eb.angles).copied().collect();
    angles.sort_by(|x, y| x.partial_cmp(y).unwrap_or(std::cmp::Ordering::Equal));
    angles.dedup_by(|x, y| (*x - *y).abs() < 1e-9);
    let at = |e: &Envelope, th: f64| cyclic_interp(&e.angles, &e.points, th, lerp3);
    Some(
        angles
            .into_iter()
            .map(|th| (th, lerp3(at(&ea, th), at(&eb, th), t)))
            .collect(),
    )
}

/// Builds the passage surface. Only ordinary ("new") legs are lofted; closures and ties draw no
/// surface of their own.
pub fn build(input: &MeshInput) -> Mesh {
    build_with_rings(input, &mut |_| {})
}

/// [`build`], also handing each ordinary leg's two end rings to `sink` (whether or not they are
/// complete enough to draw), so a cross-section can be cut from the very same rings.
pub fn build_with_rings(input: &MeshInput, sink: &mut dyn FnMut(&LegRings)) -> Mesh {
    build_all(input, sink, &mut |_, _, _, _, _, _| {})
}

/// Where [`build_all`] hands each smooth leg.
type SmoothSink<'a> = dyn FnMut(Id, Id, [Option<&smooth::Knot>; 4], &[Vec<Vec3>], bool, bool) + 'a;

/// Where the passage wall at a ring came from.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum RingSource {
    /// A drawn cross-section wall.
    Section,
    /// The measured LRUD ticks and splay tips.
    Lrud,
    /// Filled in from neighbouring stations (fill gaps).
    Filled,
}

/// One leg of the Smooth passage as world rings from its `from` station to its `to` station.
#[derive(Clone, Debug, PartialEq)]
pub struct LegTube {
    /// The leg's from station.
    pub from: Id,
    /// The leg's to station.
    pub to: Id,
    /// World rings along the leg, both ends included, each with the Smooth loft's ring count.
    pub rings: Vec<Vec<Vec3>>,
    /// Where the ring at `from` came from.
    pub source_from: RingSource,
    /// Where the ring at `to` came from.
    pub source_to: RingSource,
    /// The trip index the leg's from station belongs to (`station_trip`), 0 when unknown.
    pub trip: usize,
}

/// The Smooth passage as per-leg world rings (whatever `input.loft` says): the shape the cave void's survey side uses.
pub fn smooth_legs(input: &MeshInput) -> Vec<LegTube> {
    let smooth = MeshInput {
        loft: LoftMode::Smooth,
        ..*input
    };
    let source =
        |k: Option<&smooth::Knot>, inferred: bool| match (k.is_some_and(|k| k.drawn), inferred) {
            (true, _) => RingSource::Section,
            (false, true) => RingSource::Filled,
            (false, false) => RingSource::Lrud,
        };
    let mut out = Vec::new();
    build_all(
        &smooth,
        &mut |_| {},
        &mut |from, to, knots, rings, inf_a, inf_b| {
            out.push(LegTube {
                from,
                to,
                rings: rings.to_vec(),
                source_from: source(knots[1], inf_a),
                source_to: source(knots[2], inf_b),
                trip: input.station_trip.get(&from).copied().unwrap_or(0),
            });
        },
    );
    out
}

/// [`build_with_rings`], also handing each smooth leg to `smooth_sink`: `from`, `to`, the knots its
/// curve runs through (before `from`, `from`, `to`, after `to`) and its rings from `from` to `to`.
fn build_all(
    input: &MeshInput,
    sink: &mut dyn FnMut(&LegRings),
    smooth_sink: &mut SmoothSink,
) -> Mesh {
    let mut mesh = Mesh::default();
    let axes = stations_axes(input.stations, input.legs, AXIS_TOLERANCE_DEG);
    let mut counts: HashMap<Id, usize> = HashMap::new();
    let mut legs_at: HashMap<Id, Vec<&LegResult>> = HashMap::new();
    for l in input.legs {
        for s in [l.from, l.to] {
            *counts.entry(s).or_default() += 1;
            legs_at.entry(s).or_default().push(l);
        }
    }
    let mut by_station: HashMap<Id, Vec<&Splay>> = HashMap::new();
    for s in input.splays.iter().filter(|s| !s.exclude_from_plot) {
        by_station.entry(s.from).or_default().push(s);
    }
    let branches = |n: Id| {
        axes.get(&n).map_or_else(
            || counts.get(&n).copied().unwrap_or(0) >= 3,
            Axes::is_junction,
        )
    };

    let (z_low, z_high) = input
        .stations
        .values()
        .fold((f64::INFINITY, f64::NEG_INFINITY), |(lo, hi), p| {
            (lo.min(p.z), hi.max(p.z))
        });
    let z_span = z_high - z_low;
    let color_at = |s: Id, p: Vec3| -> [f64; 3] {
        match input.color {
            ColorMode::Depth => depth_color(if z_span > 1e-9 {
                (p.z - z_low) / z_span
            } else {
                0.5
            }),
            ColorMode::Trip => {
                TRIP_COLORS[input.station_trip.get(&s).copied().unwrap_or(0) % TRIP_COLORS.len()]
            }
        }
    };

    let natural_dir = |s: Id| -> Option<Vec3> {
        if branches(s) {
            // A junction has no single direction; any leg's own direction will do for a section.
            legs_at.get(&s).and_then(|ls| {
                ls.iter().find_map(|l| {
                    let (a, b) = (input.stations.get(&l.from)?, input.stations.get(&l.to)?);
                    normalize(b.minus(*a))
                })
            })
        } else {
            direction_at(
                s,
                legs_at.get(&s).map_or(&[][..], |v| v.as_slice()),
                input.stations,
                &axes,
            )
        }
    };
    let raw_ring = |name: Id, st: Vec3, dir: Vec3| -> Vec<RingPoint> {
        let lrud = input
            .first_arrival_lruds
            .get(&name)
            .or_else(|| input.start_lruds.get(&name));
        ring_at(
            st,
            dir,
            lrud,
            by_station.get(&name).map_or(&[][..], |v| v.as_slice()),
        )
    };

    // Walkable neighbours (closures out) with leg lengths, for finding the nearest measured sections.
    let mut walk: HashMap<Id, Vec<(Id, f64)>> = HashMap::new();
    for l in input.legs.iter().filter(|l| l.kind != LegKind::Closure) {
        if let (Some(&a), Some(&b)) = (input.stations.get(&l.from), input.stations.get(&l.to)) {
            let d = b.minus(a).norm();
            walk.entry(l.from).or_default().push((l.to, d));
            walk.entry(l.to).or_default().push((l.from, d));
        }
    }
    let measured_ring = |s: Id| -> Option<Vec<RingPoint>> {
        let st = *input.stations.get(&s)?;
        let ring = raw_ring(s, st, natural_dir(s)?);
        (ring.len() >= 3).then_some(ring)
    };

    // An unmeasured station's section: blended from the nearest measured stations reached by
    // walking only through other unmeasured stations (up to two, weighted by walking distance).
    let infer = |name: Id, st: Vec3, dir: Vec3| -> Option<Vec<RingPoint>> {
        let mut best: Vec<(f64, Id)> = Vec::new();
        let mut dist: HashMap<Id, f64> = HashMap::from([(name, 0.0)]);
        let mut frontier = vec![name];
        while !frontier.is_empty() {
            frontier.sort_by(|a, b| {
                dist[b]
                    .partial_cmp(&dist[a])
                    .unwrap_or(std::cmp::Ordering::Equal)
            });
            let cur = frontier.pop()?;
            for &(next, d) in walk.get(&cur).map_or(&[][..], |v| v.as_slice()) {
                let nd = dist[&cur] + d;
                if dist.get(&next).is_some_and(|&old| old <= nd) {
                    continue;
                }
                dist.insert(next, nd);
                if measured_ring(next).is_some() {
                    best.push((nd, next));
                } else {
                    frontier.push(next);
                }
            }
        }
        best.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(std::cmp::Ordering::Equal));
        best.dedup_by_key(|b| b.1);
        best.truncate(2);
        if best.is_empty() {
            return None;
        }
        let total: f64 = best.iter().map(|b| b.0).sum();
        let weights: Vec<f64> = if best.len() == 1 || total <= 1e-12 {
            vec![1.0; 1]
        } else {
            vec![best[1].0 / total, best[0].0 / total]
        };
        let envs: Vec<Envelope> = best
            .iter()
            .take(weights.len())
            .filter_map(|&(_, id)| Some(envelope(&measured_ring(id)?, *input.stations.get(&id)?)))
            .collect();
        if envs.len() != weights.len() {
            return None;
        }
        let mut angles: Vec<f64> = envs.iter().flat_map(|e| e.angles.iter().copied()).collect();
        angles.sort_by(|x, y| x.partial_cmp(y).unwrap_or(std::cmp::Ordering::Equal));
        angles.dedup_by(|x, y| (*x - *y).abs() < 1e-9);
        let frame = frame_at(dir)?;
        Some(
            angles
                .iter()
                .map(|&t| {
                    let r: f64 = envs
                        .iter()
                        .zip(&weights)
                        .map(|(e, w)| {
                            w * cyclic_interp(&e.angles, &e.radii, t, |a, b, x| a + (b - a) * x)
                        })
                        .sum();
                    let (u, v) = (r * t.cos(), r * t.sin());
                    RingPoint {
                        p: Vec3::new(
                            st.x + u * frame.right.x + v * frame.up.x,
                            st.y + u * frame.right.y + v * frame.up.y,
                            st.z + u * frame.right.z + v * frame.up.z,
                        ),
                        angle: t,
                    }
                })
                .collect(),
        )
    };

    let mut cache: HashMap<Id, (Vec<RingPoint>, bool)> = HashMap::new();
    let mut filled: HashSet<Id> = HashSet::new();
    let mut ring_for = |name: Id, st: Vec3, dir: Vec3| -> (Vec<RingPoint>, bool) {
        let junction = branches(name);
        if !junction && let Some(r) = cache.get(&name) {
            return r.clone();
        }
        let mut ring = raw_ring(name, st, dir);
        let mut inferred = false;
        if ring.len() < 3
            && input.fill_gaps
            && let Some(r) = infer(name, st, dir)
        {
            ring = r;
            inferred = true;
        }
        if !junction {
            cache.insert(name, (ring.clone(), inferred));
        }
        (ring, inferred)
    };

    // The next station along a run from `s`, coming from `other`: its only other ordinary leg.
    // None at a junction or a dead end, where the run ends, and across a leg of no length (an
    // equate), whose far station is in the same place and so gives the curve no direction.
    let run_neighbour = |s: Id, other: Id| -> Option<Id> {
        if branches(s) {
            return None;
        }
        let mut ways = legs_at
            .get(&s)?
            .iter()
            .filter(|l| l.kind == LegKind::New)
            .map(|l| if l.from == s { l.to } else { l.from })
            .filter(|&n| n != other && n != s);
        let n = ways.next()?;
        if !ways.all(|m| m == n) {
            return None;
        }
        let gap = input
            .stations
            .get(&n)?
            .minus(*input.stations.get(&s)?)
            .norm();
        (gap > ZERO_LEG).then_some(n)
    };
    // The direction `s`'s ring faces on its leg toward `other`: its own passage direction, or at a
    // junction that leg's (the same rule the leg loop uses).
    let dir_toward = |s: Id, other: Id| -> Option<Vec3> {
        let leg_dir = || {
            let l = legs_at
                .get(&s)?
                .iter()
                .find(|l| l.kind == LegKind::New && (l.from == other || l.to == other))?;
            normalize(
                input
                    .stations
                    .get(&l.to)?
                    .minus(*input.stations.get(&l.from)?),
            )
        };
        if branches(s) {
            leg_dir()
        } else {
            direction_at(
                s,
                legs_at.get(&s).map_or(&[][..], |v| v.as_slice()),
                input.stations,
                &axes,
            )
            .or_else(leg_dir)
        }
    };
    // Smooth only: each station's ring frame, its roll carried station to station along the runs
    // by rotation-minimising transport (stations and their neighbours taken in id order, each
    // group's first station in its plain `frame_at` frame). Plain frames spin about a near-plumb
    // axis with the way it leans, and the leg between two of them would twist the passage by the
    // difference. Carried frames still differ a little from what the curve between them carries
    // (they are carried along the straight chord, the rings along the curve); that leftover twist
    // is spread over the leg.
    let mut station_frames: HashMap<Id, Frame> = HashMap::new();
    if input.loft == LoftMode::Smooth {
        let natural: BTreeMap<Id, Vec3> = input
            .stations
            .keys()
            .filter(|&&s| !branches(s))
            .filter_map(|&s| {
                let legs = legs_at.get(&s).map_or(&[][..], |v| v.as_slice());
                Some((s, direction_at(s, legs, input.stations, &axes)?))
            })
            .collect();
        let mut next_to: BTreeMap<Id, BTreeSet<Id>> = BTreeMap::new();
        for l in input.legs.iter().filter(|l| l.kind == LegKind::New) {
            let (Some(a), Some(b)) = (input.stations.get(&l.from), input.stations.get(&l.to))
            else {
                continue;
            };
            if natural.contains_key(&l.from)
                && natural.contains_key(&l.to)
                && b.minus(*a).norm() > ZERO_LEG
            {
                next_to.entry(l.from).or_default().insert(l.to);
                next_to.entry(l.to).or_default().insert(l.from);
            }
        }
        for (&root, &dir) in &natural {
            if station_frames.contains_key(&root) {
                continue;
            }
            let Some(f) = frame_at(dir) else { continue };
            station_frames.insert(root, f);
            let mut queue = VecDeque::from([root]);
            while let Some(s) = queue.pop_front() {
                let (from, at) = (station_frames[&s], input.stations[&s]);
                for &n in next_to.get(&s).into_iter().flatten() {
                    if station_frames.contains_key(&n) {
                        continue;
                    }
                    if let Some(f) = smooth::carry(&from, input.stations[&n].minus(at), natural[&n])
                    {
                        station_frames.insert(n, f);
                        queue.push_back(n);
                    }
                }
            }
        }
    }
    // The frame of `s`'s ring on its leg to `other`, faced along `travel` (that leg's direction of
    // travel on the leg being built). A station on a run has one frame for every leg; a junction
    // (or a station with no direction of its own) stands its ring across this leg, its roll
    // carried over from `other`.
    let frame_of = |s: Id, other: Id, travel: Vec3| -> Option<Frame> {
        if let Some(f) = station_frames.get(&s) {
            return Some(smooth::facing(f, travel));
        }
        let chord = input.stations.get(&s)?.minus(*input.stations.get(&other)?);
        let base = match station_frames.get(&other) {
            Some(fo) => smooth::carry(fo, chord, chord)?,
            None => frame_at(chord)?,
        };
        Some(smooth::facing(&base, travel))
    };
    let mut notes: Vec<String> = Vec::new();
    let mut checked: HashSet<Id> = HashSet::new();
    let mut dropped: HashSet<Id> = HashSet::new();
    // A station's knot in `frame` (already faced along the leg, so every ring of the leg winds the
    // same way).
    let mut knot_of = |s: Id,
                       at: Vec3,
                       frame: Frame,
                       measured: &[RingPoint],
                       inferred: bool,
                       notes: &mut Vec<String>|
     -> Option<smooth::Knot> {
        let junction = branches(s);
        let wall = input
            .section_walls
            .get(&s)
            .filter(|w| !junction || smooth::faces(w, frame.forward));
        let k = smooth::knot(at, frame, measured, wall)?;
        // A wall that makes no ring in this frame (it lies along the passage, or is degenerate)
        // gives way to the measured walls: say so, once per station.
        if !k.drawn
            && let Some(w) = wall
            && dropped.insert(s)
        {
            notes.push(format!(
                "{}: the drawn wall could not be used for this passage; the measured walls are used",
                w.label
            ));
        }
        // Measured points are checked against the wall in the wall's own station frame only.
        if k.drawn
            && !inferred
            && !junction
            && checked.insert(s)
            && let Some(w) = wall
            && let Some(miss) = smooth::worst_miss(at, &frame, measured, w)
        {
            notes.push(format!(
                "{}: the drawn wall misses a measured wall point by {miss:.1} m",
                w.label
            ));
        }
        Some(k)
    };

    for leg in input.legs {
        let (Some(&a), Some(&b)) = (input.stations.get(&leg.from), input.stations.get(&leg.to))
        else {
            continue;
        };
        mesh.grow(a);
        mesh.grow(b);
        if leg.kind != LegKind::New {
            continue;
        }
        let Some(along) = normalize(b.minus(a)) else {
            continue;
        };
        let dir_of = |s: Id| -> Vec3 {
            if branches(s) {
                along
            } else {
                direction_at(
                    s,
                    legs_at.get(&s).map_or(&[][..], |v| v.as_slice()),
                    input.stations,
                    &axes,
                )
                .unwrap_or(along)
            }
        };
        let (dir_a, dir_b) = (dir_of(leg.from), dir_of(leg.to));
        let ((ring_a, inf_a), (ring_b, inf_b)) =
            (ring_for(leg.from, a, dir_a), ring_for(leg.to, b, dir_b));
        // Smooth counts a station as filled only where its knot uses the inferred section (a
        // drawn wall wins over it), below.
        if input.loft != LoftMode::Smooth {
            filled.extend(
                [(leg.from, inf_a), (leg.to, inf_b)]
                    .into_iter()
                    .filter(|s| s.1)
                    .map(|s| s.0),
            );
        }
        sink(&LegRings {
            shot: leg.shot,
            from: leg.from,
            to: leg.to,
            dir_a,
            dir_b,
            a,
            b,
            ring_a: ring_a.clone(),
            ring_b: ring_b.clone(),
            inferred_a: inf_a,
            inferred_b: inf_b,
        });
        if input.loft == LoftMode::Smooth {
            let ka = frame_of(leg.from, leg.to, along)
                .and_then(|f| knot_of(leg.from, a, f, &ring_a, inf_a, &mut notes));
            let kb = frame_of(leg.to, leg.from, along)
                .and_then(|f| knot_of(leg.to, b, f, &ring_b, inf_b, &mut notes));
            let (Some(ka), Some(kb)) = (ka, kb) else {
                continue;
            };
            // A station whose knot is its drawn wall is not inferred, whatever its measurements.
            let (inf_a, inf_b) = (inf_a && !ka.drawn, inf_b && !kb.drawn);
            filled.extend(
                [(leg.from, inf_a), (leg.to, inf_b)]
                    .into_iter()
                    .filter(|s| s.1)
                    .map(|s| s.0),
            );
            let (mut col_a, mut col_b) = (color_at(leg.from, a), color_at(leg.to, b));
            if inf_a || inf_b {
                (col_a, col_b) = (tint(col_a), tint(col_b));
            }
            // The station beyond `s` on the run, faced along its own leg to `s` in this leg's
            // sense of travel (the way that leg faces it when it is built itself).
            let mut side = |s: Id, other: Id| -> Option<smooth::Knot> {
                let n = run_neighbour(s, other)?;
                let (at, at_s) = (*input.stations.get(&n)?, *input.stations.get(&s)?);
                let travel = if s == leg.from {
                    at_s.minus(at)
                } else {
                    at.minus(at_s)
                };
                let frame = frame_of(n, s, travel)?;
                let (ring, inferred) = ring_for(n, at, dir_toward(n, s)?);
                knot_of(n, at, frame, &ring, inferred, &mut notes)
            };
            let prev = side(leg.from, leg.to);
            let next = side(leg.to, leg.from);
            let rings = smooth::leg_rings(prev.as_ref(), &ka, &kb, next.as_ref());
            smooth_sink(
                leg.from,
                leg.to,
                [prev.as_ref(), Some(&ka), Some(&kb), next.as_ref()],
                &rings,
                inf_a,
                inf_b,
            );
            let m = rings.len() - 1;
            for (i, pair) in rings.windows(2).enumerate() {
                let c = if 2 * i + 1 < m { col_a } else { col_b };
                let (r0, r1) = (&pair[0], &pair[1]);
                for j in 0..r0.len() {
                    let k = (j + 1) % r0.len();
                    mesh.quad([r0[j], r0[k], r1[k], r1[j]], c, c);
                }
            }
            for p in rings.iter().flatten() {
                mesh.grow(*p);
            }
            continue;
        }
        if ring_a.len() >= 3 && ring_b.len() >= 3 {
            let (mut col_a, mut col_b) = (color_at(leg.from, a), color_at(leg.to, b));
            if inf_a || inf_b {
                (col_a, col_b) = (tint(col_a), tint(col_b));
            }
            match input.loft {
                LoftMode::Nearest => loft(&mut mesh, &ring_a, &ring_b, col_a, col_b),
                // Smooth legs are drawn above and never reach here.
                LoftMode::Full | LoftMode::Smooth => loft_full(
                    &mut mesh,
                    &envelope(&ring_a, a),
                    &envelope(&ring_b, b),
                    col_a,
                    col_b,
                ),
            }
            for r in ring_a.iter().chain(&ring_b) {
                mesh.grow(r.p);
            }
        }
    }
    mesh.notes = notes;
    mesh.filled = filled.len();
    mesh
}

#[cfg(test)]
mod tests {
    use super::*;
    use cave_doc::ActorId;
    use cave_survey::{extract, resolve};

    fn mesh_with(json: &str, color: ColorMode, loft: LoftMode, fill_gaps: bool) -> Mesh {
        let doc = cave_fixture::from_shot_list(json, ActorId(1)).unwrap();
        let ex = extract(&doc);
        let r = resolve(&ex.legs, &ex.fixed);
        let stations: BTreeMap<Id, Vec3> = r.stations.iter().map(|(id, p)| (*id, p.pos)).collect();
        build(&MeshInput {
            stations: &stations,
            legs: &r.legs,
            splays: &ex.splays,
            first_arrival_lruds: &ex.first_arrival_lruds,
            start_lruds: &ex.start_lruds,
            station_trip: &ex.station_trip,
            color,
            loft,
            fill_gaps,
            section_walls: &HashMap::new(),
        })
    }

    fn mesh_of(json: &str, color: ColorMode) -> Mesh {
        mesh_with(json, color, LoftMode::Nearest, false)
    }

    const TUBE: &str = r#"{"unit":"m","name":"t","trips":[{"name":"t","startLrud":{"left":1,"right":1,"up":1,"down":1}}],"shots":[
        {"from":"A1","to":"A2","distance":10,"azimuth":0,"inclination":0,"left":1,"right":1,"up":1,"down":1},
        {"from":"A2","to":"A3","distance":10,"azimuth":0,"inclination":0,"left":1,"right":1,"up":1,"down":1}]}"#;

    #[test]
    fn a_passage_with_four_walls_measured_is_a_closed_tube() {
        let m = mesh_of(TUBE, ColorMode::Trip);
        assert_eq!(
            m.triangles(),
            2 * 4 * 2,
            "two legs, four strips each, two triangles per strip"
        );
        assert!(
            m.positions.iter().all(|v| v.is_finite()) && m.normals.iter().all(|v| v.is_finite())
        );
        let (lo, hi) = m.bounds.unwrap();
        assert!(
            (lo.x + 1.0).abs() < 1e-9 && (hi.x - 1.0).abs() < 1e-9,
            "one metre either side"
        );
        assert!((lo.z + 1.0).abs() < 1e-9 && (hi.z - 1.0).abs() < 1e-9);
    }

    #[test]
    fn a_leg_without_enough_measurements_draws_no_surface() {
        let text = r#"{"unit":"m","name":"t","shots":[{"from":"A1","to":"A2","distance":10,"azimuth":0,"inclination":0,"left":1,"right":1}]}"#;
        assert_eq!(
            mesh_of(text, ColorMode::Trip).triangles(),
            0,
            "two points do not make a ring"
        );
    }

    #[test]
    fn a_splay_into_a_dome_adds_a_wall_point() {
        let plain = mesh_of(TUBE, ColorMode::Trip);
        let dome = TUBE.replace("\"shots\":[", "\"shots\":[{\"from\":\"A2\",\"to\":\"\",\"distance\":4,\"azimuth\":90,\"inclination\":60,\"splay\":true},");
        let with_splay = mesh_of(&dome, ColorMode::Trip);
        assert!(
            with_splay.triangles() > plain.triangles(),
            "the splay tip became part of the ring"
        );
        assert!(
            with_splay.bounds.unwrap().1.z > 3.0,
            "the dome shows as height"
        );
    }

    #[test]
    fn a_vertical_shaft_builds_finite_geometry() {
        let text = r#"{"unit":"m","name":"shaft","shots":[
            {"from":"P1","to":"P2","distance":20,"inclination":-90,"azimuthOmitted":true,"left":2,"right":2,"up":2,"down":2},
            {"from":"P2","to":"P3","distance":20,"inclination":-90,"azimuthOmitted":true,"left":2,"right":2,"up":2,"down":2},
            {"from":"P1","to":"","distance":1,"azimuth":0,"inclination":0,"splay":true}]}"#;
        let m = mesh_of(text, ColorMode::Depth);
        assert!(m.triangles() > 0);
        assert!(
            m.positions
                .iter()
                .chain(&m.normals)
                .chain(&m.colors)
                .all(|v| v.is_finite())
        );
    }

    #[test]
    fn depth_colours_run_from_deep_to_shallow() {
        let text = r#"{"unit":"m","name":"d","trips":[{"name":"d","startLrud":{"left":1,"right":1,"up":1,"down":1}}],"shots":[
            {"from":"A1","to":"A2","distance":10,"azimuth":0,"inclination":-45,"left":1,"right":1,"up":1,"down":1},
            {"from":"A2","to":"A3","distance":10,"azimuth":0,"inclination":-45,"left":1,"right":1,"up":1,"down":1}]}"#;
        let m = mesh_of(text, ColorMode::Depth);
        let reds: Vec<f64> = m.colors.chunks(3).map(|c| c[0]).collect();
        assert!(
            reds.iter().cloned().fold(f64::MAX, f64::min) < 0.5
                && reds.iter().cloned().fold(0.0, f64::max) > 0.8
        );
    }

    fn has_vertex(m: &Mesh, x: f64, y: f64, z: f64) -> bool {
        m.positions
            .chunks(3)
            .any(|v| (v[0] - x).abs() < 1e-9 && (v[1] - y).abs() < 1e-9 && (v[2] - z).abs() < 1e-9)
    }

    /// A station with clustered splays: the old sampling loses some, full lofting keeps all.
    const CLUSTERED: &str = r#"{"unit":"m","name":"c","trips":[{"name":"c","startLrud":{"left":2,"right":2,"up":2,"down":2}}],"shots":[
        {"from":"A1","to":"A2","distance":10,"azimuth":0,"inclination":0,"left":2,"right":2,"up":2,"down":2},
        {"from":"A2","to":"A3","distance":10,"azimuth":0,"inclination":0,"left":2,"right":2,"up":2,"down":2},
        {"from":"A2","to":"","distance":3,"azimuth":90,"inclination":10,"splay":true},
        {"from":"A2","to":"","distance":3.5,"azimuth":90,"inclination":22,"splay":true},
        {"from":"A2","to":"","distance":4,"azimuth":90,"inclination":31,"splay":true},
        {"from":"A2","to":"","distance":2.5,"azimuth":270,"inclination":-15,"splay":true}]}"#;

    #[test]
    fn full_lofting_keeps_every_measured_point() {
        let doc = cave_fixture::from_shot_list(CLUSTERED, ActorId(1)).unwrap();
        let ex = extract(&doc);
        let r = resolve(&ex.legs, &ex.fixed);
        let id = *ex
            .first_arrival_lruds
            .keys()
            .find(|k| r.stations[*k].pos.y == 10.0)
            .unwrap();
        let by: Vec<&cave_survey::Splay> = ex.splays.iter().filter(|s| s.from == id).collect();
        let ring = crate::frame::ring_at(
            r.stations[&id].pos,
            Vec3::new(0.0, 1.0, 0.0),
            ex.first_arrival_lruds.get(&id),
            &by,
        );
        assert!(ring.len() >= 8, "four ticks and four splays");
        let full = mesh_with(CLUSTERED, ColorMode::Trip, LoftMode::Full, false);
        for p in &ring {
            assert!(
                has_vertex(&full, p.p.x, p.p.y, p.p.z),
                "measured point at angle {:.2} is a vertex",
                p.angle
            );
        }
        let old = mesh_with(CLUSTERED, ColorMode::Trip, LoftMode::Nearest, false);
        let lost = ring
            .iter()
            .filter(|p| !has_vertex(&old, p.p.x, p.p.y, p.p.z))
            .count();
        assert!(
            lost > 0,
            "the old sampling drops some of these ({lost}), which is what full lofting fixes"
        );
    }

    const GAP: &str = r#"{"unit":"m","name":"g","trips":[{"name":"g","startLrud":{"left":1,"right":3,"up":1,"down":1}}],"shots":[
        {"from":"A1","to":"A2","distance":10,"azimuth":0,"inclination":0,"left":1,"right":3,"up":1,"down":1},
        {"from":"A2","to":"A3","distance":10,"azimuth":0,"inclination":0},
        {"from":"A3","to":"A4","distance":10,"azimuth":0,"inclination":0,"left":3,"right":1,"up":1,"down":1}]}"#;

    #[test]
    fn an_unmeasured_station_breaks_the_tube_unless_gaps_are_filled() {
        // A3 has no LRUD: it is the unmeasured one, sitting between A2 and A4 (both measured).
        let broken = mesh_with(GAP, ColorMode::Trip, LoftMode::Full, false);
        assert_eq!(
            broken.triangles(),
            8,
            "only A1-A2 has a measured section at both ends"
        );
        assert_eq!(broken.filled, 0);

        let filled = mesh_with(GAP, ColorMode::Trip, LoftMode::Full, true);
        assert_eq!(filled.filled, 1, "A3 got an inferred section");
        assert_eq!(filled.triangles(), 24, "all three legs now have a tube");
    }

    #[test]
    fn the_inferred_section_is_halfway_between_its_neighbours_and_paler() {
        let filled = mesh_with(GAP, ColorMode::Trip, LoftMode::Full, true);
        // A3 is at y = 20. A2 has left 1 / right 3, A4 has left 3 / right 1: halfway is 2 and 2.
        assert!(has_vertex(&filled, -2.0, 20.0, 0.0) && has_vertex(&filled, 2.0, 20.0, 0.0));
        let plain = mesh_with(GAP, ColorMode::Trip, LoftMode::Full, false);
        let trip0 = &plain.colors[0..3];
        // Triangles that touch the inferred section are tinted toward grey-blue, the measured one is not.
        let tinted = filled
            .colors
            .chunks(9)
            .filter(|c| (c[0] - trip0[0]).abs() > 1e-6 || (c[1] - trip0[1]).abs() > 1e-6)
            .count();
        assert!(
            tinted > 0 && tinted < filled.triangles(),
            "{tinted} of {} triangles are inferred",
            filled.triangles()
        );
    }

    #[test]
    fn a_dead_end_with_no_measurements_copies_its_nearest_section() {
        let text = r#"{"unit":"m","name":"e","trips":[{"name":"e","startLrud":{"left":2,"right":2,"up":2,"down":2}}],"shots":[
            {"from":"A1","to":"A2","distance":10,"azimuth":0,"inclination":0,"left":2,"right":2,"up":2,"down":2},
            {"from":"A2","to":"A3","distance":5,"azimuth":0,"inclination":0}]}"#;
        let m = mesh_with(text, ColorMode::Trip, LoftMode::Full, true);
        assert_eq!(m.filled, 1);
        assert!(
            has_vertex(&m, -2.0, 15.0, 0.0) && has_vertex(&m, 0.0, 15.0, 2.0),
            "the last section is carried forward"
        );
    }

    #[test]
    fn filling_never_changes_measured_geometry() {
        let (plain, filled) = (
            mesh_with(TUBE, ColorMode::Trip, LoftMode::Full, false),
            mesh_with(TUBE, ColorMode::Trip, LoftMode::Full, true),
        );
        assert_eq!(plain.positions, filled.positions);
        assert_eq!(filled.filled, 0);
    }

    use crate::frame::{dot, frame_at};
    use crate::smooth::{SectionWall, scale};
    use cave_doc::{Field, Kind};

    /// Each smooth leg's rings, by its stations' labels.
    type SmoothLegs = Vec<(String, String, [Option<smooth::Knot>; 4], Vec<Vec<Vec3>>)>;

    fn walls_rings(json: &str, walls: &[(&str, SectionWall)]) -> (Mesh, SmoothLegs) {
        walls_rings_filled(json, walls, false)
    }

    fn walls_rings_filled(
        json: &str,
        walls: &[(&str, SectionWall)],
        fill_gaps: bool,
    ) -> (Mesh, SmoothLegs) {
        let doc = cave_fixture::from_shot_list(json, ActorId(1)).unwrap();
        let ex = extract(&doc);
        let r = resolve(&ex.legs, &ex.fixed);
        let stations: BTreeMap<Id, Vec3> = r.stations.iter().map(|(id, p)| (*id, p.pos)).collect();
        let by_label = |l: &str| {
            doc.ids_of(Kind::Station)
                .into_iter()
                .find(|&id| doc.entity(id).unwrap().text(Field::StationLabel) == l)
                .unwrap()
        };
        let label = |id: Id| {
            doc.entity(id)
                .unwrap()
                .text(Field::StationLabel)
                .to_string()
        };
        let section_walls: HashMap<Id, SectionWall> = walls
            .iter()
            .map(|(l, w)| (by_label(l), w.clone()))
            .collect();
        let mut legs: SmoothLegs = Vec::new();
        let mesh = build_all(
            &MeshInput {
                stations: &stations,
                legs: &r.legs,
                splays: &ex.splays,
                first_arrival_lruds: &ex.first_arrival_lruds,
                start_lruds: &ex.start_lruds,
                station_trip: &ex.station_trip,
                color: ColorMode::Trip,
                loft: LoftMode::Smooth,
                fill_gaps,
                section_walls: &section_walls,
            },
            &mut |_| {},
            &mut |a, b, knots, rings, _, _| {
                legs.push((
                    label(a),
                    label(b),
                    knots.map(|k| k.cloned()),
                    rings.to_vec(),
                ))
            },
        );
        (mesh, legs)
    }

    fn walls_mesh(json: &str, walls: &[(&str, SectionWall)]) -> Mesh {
        walls_rings(json, walls).0
    }

    fn leg_of<'a>(
        legs: &'a SmoothLegs,
        from: &str,
        to: &str,
    ) -> &'a (String, String, [Option<smooth::Knot>; 4], Vec<Vec<Vec3>>) {
        legs.iter()
            .find(|(a, b, _, _)| a == from && b == to)
            .unwrap_or_else(|| panic!("no smooth leg {from}-{to}"))
    }

    fn rings_of<'a>(legs: &'a SmoothLegs, from: &str, to: &str) -> &'a [Vec<Vec3>] {
        &leg_of(legs, from, to).3
    }

    fn round_wall(r: f64) -> SectionWall {
        let f = frame_at(Vec3::new(0.0, 1.0, 0.0)).unwrap();
        SectionWall {
            label: "A2".into(),
            across: f.right,
            up: f.up,
            points: (0..32)
                .map(|i| {
                    let a = std::f64::consts::TAU * i as f64 / 32.0;
                    [r * a.cos(), r * a.sin()]
                })
                .collect(),
        }
    }

    fn vertices(m: &Mesh) -> Vec<Vec3> {
        m.positions
            .chunks(3)
            .map(|c| Vec3::new(c[0], c[1], c[2]))
            .collect()
    }

    #[test]
    fn smooth_a_plain_tube_builds_clean() {
        let m = walls_mesh(TUBE, &[]);
        assert!(m.triangles() > 0);
        assert!(m.positions.iter().all(|v| v.is_finite()));
        assert!(m.notes.is_empty());
        assert!(
            mesh_with(TUBE, ColorMode::Trip, LoftMode::Full, false)
                .notes
                .is_empty()
        );
    }

    #[test]
    fn smooth_a_drawn_wall_shapes_its_station_and_a_far_miss_is_noted() {
        let at_a2 = |m: &Mesh| -> Vec<f64> {
            vertices(m)
                .into_iter()
                .filter(|v| (v.y - 10.0).abs() < 1e-9)
                .map(|v| v.minus(Vec3::new(0.0, 10.0, 0.0)).norm())
                .collect()
        };
        let through = walls_mesh(TUBE, &[("A2", round_wall(1.0))]);
        assert!(through.notes.is_empty(), "{:?}", through.notes);
        let wide = walls_mesh(TUBE, &[("A2", round_wall(2.0))]);
        let r = at_a2(&wide);
        // A 32-gon of radius 2 sags up to ~0.01 m between its corners.
        assert!(
            !r.is_empty() && r.iter().all(|d| (d - 2.0).abs() < 0.02),
            "ring at A2 is the drawn wall"
        );
        assert_eq!(wide.notes.len(), 1, "{:?}", wide.notes);
        assert!(wide.notes[0].starts_with("A2:"));
    }

    #[test]
    fn smooth_a_drawn_wall_at_an_unmeasured_station_is_not_inferred() {
        // GAP's A3 has no LRUD and no splays. Filled, it is inferred and paler; with a drawn wall
        // the wall is its section, measured by the caver's hand, so neither.
        let tinted = |m: &Mesh| {
            m.colors
                .chunks(3)
                .filter(|c| {
                    c.iter()
                        .zip(TRIP_COLORS[0])
                        .any(|(a, b)| (a - b).abs() > 1e-9)
                })
                .count()
        };
        let inferred = walls_rings_filled(GAP, &[], true).0;
        assert_eq!(inferred.filled, 1);
        assert!(tinted(&inferred) > 0);
        let wall = SectionWall {
            label: "A3".into(),
            ..round_wall(2.0)
        };
        let drawn = walls_rings_filled(GAP, &[("A3", wall)], true).0;
        assert!(drawn.triangles() > 0);
        assert_eq!(drawn.filled, 0, "the drawn wall is not an inferred section");
        assert_eq!(tinted(&drawn), 0, "no leg is drawn paler");
    }

    #[test]
    fn smooth_a_drawn_wall_that_cannot_be_used_is_noted() {
        // Drawn in the vertical plane along the passage (north-south): seen across the passage it
        // has no area, so A2 falls back to its LRUD.
        let along = SectionWall {
            across: Vec3::new(0.0, 1.0, 0.0),
            up: Vec3::new(0.0, 0.0, 1.0),
            ..round_wall(2.0)
        };
        let (m, legs) = walls_rings(TUBE, &[("A2", along)]);
        assert!(m.triangles() > 0);
        assert!(
            leg_of(&legs, "A1", "A2").2[2]
                .as_ref()
                .is_some_and(|k| !k.drawn)
        );
        assert_eq!(
            m.notes,
            vec![
                "A2: the drawn wall could not be used for this passage; the measured walls are used"
                    .to_string()
            ],
            "noted once, though A2 is on two legs"
        );
    }

    const TEE: &str = r#"{"unit":"m","name":"t","trips":[{"name":"t","startLrud":{"left":1,"right":1,"up":1,"down":1}}],"shots":[
        {"from":"A1","to":"A2","distance":10,"azimuth":0,"inclination":0,"left":1,"right":1,"up":1,"down":1},
        {"from":"A2","to":"A3","distance":10,"azimuth":0,"inclination":0,"left":1,"right":1,"up":1,"down":1},
        {"from":"A2","to":"B1","distance":10,"azimuth":90,"inclination":0,"left":1,"right":1,"up":1,"down":1}]}"#;

    #[test]
    fn smooth_a_junction_sketch_shapes_only_the_legs_it_faces() {
        let m = walls_mesh(TEE, &[("A2", round_wall(3.0))]);
        let a2 = Vec3::new(0.0, 10.0, 0.0);
        let v = vertices(&m);
        // Points in the plane y = 10 higher or lower than 1.5 m: only the north-south rings at A2
        // can reach there (the east leg's points in that plane are its 1 m up and down ticks, and
        // B1's ring, 10 m east, would otherwise pass on distance alone).
        let facing = v
            .iter()
            .filter(|p| (p.y - 10.0).abs() < 1e-9 && p.z.abs() > 1.5)
            .map(|p| p.minus(a2).norm())
            .fold(0.0, f64::max);
        assert!(facing > 2.9, "north-south legs take the wall: {facing}");
        // The east leg's ring at A2 stands in the plane x = 0; its side points are at z = 0 (the
        // north-south rings also touch x = 0, but only at their top and bottom, z != 0).
        let east: Vec<f64> = v
            .iter()
            .filter(|p| p.x.abs() < 1e-9 && p.z.abs() < 1e-9 && (p.y - 10.0).abs() > 1e-6)
            .map(|p| p.minus(a2).norm())
            .collect();
        assert!(!east.is_empty());
        assert!(
            east.iter().all(|d| *d > 0.5 && *d < 1.5),
            "east leg keeps its measured ring: {east:?}"
        );
    }

    #[test]
    fn smooth_a_zero_length_leg_ends_the_run() {
        // A1 and A2 are one place (an equate): neither may stand in as the other's neighbour.
        let text = r#"{"unit":"m","name":"z","trips":[{"name":"z","startLrud":{"left":1,"right":1,"up":1,"down":1}}],"shots":[
            {"from":"A0","to":"A1","distance":10,"azimuth":0,"inclination":0,"left":1,"right":1,"up":1,"down":1},
            {"from":"A1","to":"A2","distance":0,"azimuth":0,"inclination":0,"left":4,"right":0.5,"up":2,"down":0.5},
            {"from":"A2","to":"A3","distance":10,"azimuth":0,"inclination":0,"left":1,"right":1,"up":1,"down":1}]}"#;
        let m = walls_mesh(text, &[]);
        assert!(m.triangles() > 0);
        assert!(m.positions.iter().all(|v| v.is_finite()));
        // The survey line runs from (0, 0, 0) to (0, 20, 0); the widest wall is 4 m from it.
        let far = vertices(&m)
            .iter()
            .map(|v| Vec3::new(v.x, v.y - v.y.clamp(0.0, 20.0), v.z).norm())
            .fold(0.0, f64::max);
        assert!(far < 5.0, "a vertex is {far} m from the survey line");
    }

    /// A rift 4 m east-west by 1 m north-south, drawn looking down a pitch.
    fn rift(label: &str) -> SectionWall {
        SectionWall {
            label: label.into(),
            across: Vec3::new(1.0, 0.0, 0.0),
            up: Vec3::new(0.0, 1.0, 0.0),
            points: (0..64)
                .map(|i| {
                    let a = std::f64::consts::TAU * i as f64 / 64.0;
                    [2.0 * a.cos(), 0.5 * a.sin()]
                })
                .collect(),
        }
    }

    /// A 10 m pitch P1-P2 between legs `in_leg` (into P1) and `out_leg` (out of P2).
    fn pitch(in_leg: &str, out_leg: &str) -> String {
        format!(
            r#"{{"unit":"m","name":"p","trips":[{{"name":"p","startLrud":{{"left":1,"right":1,"up":1,"down":1}}}}],"shots":[
            {{"from":"P0","to":"P1","distance":5,{in_leg},"left":1,"right":1,"up":1,"down":1}},
            {{"from":"P1","to":"P2","distance":10,"inclination":-90,"azimuthOmitted":true,"left":1,"right":1,"up":1,"down":1}},
            {{"from":"P2","to":"P3","distance":5,{out_leg},"left":1,"right":1,"up":1,"down":1}}]}}"#
        )
    }

    #[test]
    fn smooth_a_rift_down_a_leaning_pitch_does_not_turn() {
        let east = r#""azimuth":90,"inclination":-78"#;
        let west = r#""azimuth":270,"inclination":-78"#;
        let down = r#""inclination":-90,"azimuthOmitted":true"#;
        // Ends leaning opposite ways (their plain frames are rolled half a turn apart), one end
        // plumb and one leaning (a quarter turn), and a plumb shaft (Plumbline Pit's case).
        for (name, json) in [
            ("opposite leans", pitch(east, west)),
            ("one plumb end", pitch(down, west)),
            ("plumb shaft", pitch(down, down)),
        ] {
            let (_, legs) = walls_rings(&json, &[("P1", rift("P1")), ("P2", rift("P2"))]);
            for (i, ring) in rings_of(&legs, "P1", "P2").iter().enumerate() {
                let span = |f: fn(&Vec3) -> f64| {
                    let (lo, hi) = ring
                        .iter()
                        .map(f)
                        .fold((f64::INFINITY, f64::NEG_INFINITY), |(l, h), v| {
                            (l.min(v), h.max(v))
                        });
                    hi - lo
                };
                let (ew, ns) = (span(|p| p.x), span(|p| p.y));
                assert!(
                    ew >= 3.5 && ns <= 1.5,
                    "{name}: ring {i} turned: east-west {ew:.2} m, north-south {ns:.2} m"
                );
            }
        }
    }

    /// A hairpin: north, then back south-east. The passage widens to the left (1, 2, 3 m) and
    /// keeps 0.5 m on the right.
    const HAIRPIN: &str = r#"{"unit":"m","name":"h","trips":[{"name":"h","startLrud":{"left":1,"right":0.5,"up":1,"down":1}}],"shots":[
        {"from":"A1","to":"A2","distance":20,"azimuth":0,"inclination":0,"left":2,"right":0.5,"up":1,"down":1},
        {"from":"A2","to":"A3","distance":20,"azimuth":135,"inclination":0,"left":3,"right":0.5,"up":1,"down":1}]}"#;

    #[test]
    fn smooth_a_hairpin_bends_smoothly_through_its_station() {
        let (_, legs) = walls_rings(HAIRPIN, &[]);
        let (into, out) = (leg_of(&legs, "A1", "A2"), leg_of(&legs, "A2", "A3"));
        // Both legs run their curves through the same three knots, A1, A2 and A3, faced and
        // numbered alike, so the slope at A2 (which depends on these three only) is the same.
        for (k, (i, o)) in ["A1", "A2", "A3"].iter().zip([(1, 0), (2, 1), (3, 2)]) {
            assert_eq!(into.2[i], out.2[o], "{k} is not the same knot in both legs");
            assert!(into.2[i].is_some());
        }
        let (into, out) = (&into.3, &out.3);
        let m = into.len() - 1;
        assert_eq!(m, out.len() - 1, "equal legs, equal steps");
        // Slopes at A2 from each side by second-order one-sided differences (the hairpin bends
        // hard, so plain one-step chords differ by the curvature alone).
        let (mut gap, mut size): (f64, f64) = (0.0, 0.0);
        for j in 0..smooth::RING_POINTS {
            assert!(
                into[m][j].minus(out[0][j]).norm() < 1e-9,
                "both legs number A2's ring alike"
            );
            // Third-order one-sided differences, times 6 steps.
            let d = |p: [Vec3; 4]| {
                scale(p[0], 11.0)
                    .minus(scale(p[1], 18.0))
                    .plus(scale(p[2], 9.0))
                    .minus(scale(p[3], 2.0))
            };
            let before = d([into[m][j], into[m - 1][j], into[m - 2][j], into[m - 3][j]]);
            let after = scale(d([out[0][j], out[1][j], out[2][j], out[3][j]]), -1.0);
            gap = gap.max(before.minus(after).norm());
            size = size.max(before.norm()).max(after.norm());
        }
        assert!(
            gap < 0.02 * size,
            "the surface kinks at A2: slopes differ by {gap:.3} (largest {size:.3})"
        );
        // The wide side is on the left of travel all along both legs. Ring point 0 is 1 m
        // straight above the centreline at every station, so it marks the centre.
        for rings in [into, out] {
            let centre = |r: &[Vec3]| r[0].minus(Vec3::new(0.0, 0.0, 1.0));
            for (i, w) in rings.windows(3).enumerate() {
                let (c, t) = (centre(&w[1]), centre(&w[2]).minus(centre(&w[0])));
                let lateral: Vec<f64> = w[1]
                    .iter()
                    .map(|p| cross(t, p.minus(c)).z / t.norm())
                    .collect();
                let left = lateral.iter().copied().fold(f64::NEG_INFINITY, f64::max);
                let right = -lateral.iter().copied().fold(f64::INFINITY, f64::min);
                assert!(
                    left > 0.9 && right < 0.6 && left > right,
                    "ring {}: {left:.2} m to the left, {right:.2} m to the right",
                    i + 1
                );
            }
        }
    }

    /// A shaft dropping 20 m into a big chamber that runs on north. The shaft's top has nothing
    /// measured (each shot's walls are its far station's), so it has no ring and the smooth run
    /// starts at its foot, P1, whose ring stands across the mean of the shaft and the passage:
    /// tilted 45 degrees to the passage leg the run starts with (Plumbline Pit's A5).
    const SHAFT_FOOT: &str = r#"{"unit":"m","name":"s","trips":[{"name":"s","startLrud":null}],"shots":[
        {"from":"P0","to":"P1","distance":20,"inclination":-90,"azimuthOmitted":true,"left":8,"right":8,"up":8,"down":1},
        {"from":"P1","to":"P2","distance":12,"azimuth":0,"inclination":0,"left":3,"right":3,"up":3,"down":1},
        {"from":"P2","to":"P3","distance":12,"azimuth":0,"inclination":0,"left":3,"right":3,"up":3,"down":1}]}"#;

    #[test]
    fn smooth_a_run_starting_on_a_tilted_ring_does_not_fold_back() {
        let (_, legs) = walls_rings(SHAFT_FOOT, &[]);
        let (_, _, knots, rings) = leg_of(&legs, "P1", "P2");
        let [prev, Some(a), Some(b), _] = knots else {
            panic!("P1-P2 has both end knots")
        };
        assert!(prev.is_none(), "the run starts at P1");
        let along = normalize(b.at.minus(a.at)).unwrap();
        let tilt = dot(a.frame.forward, along).acos().to_degrees();
        assert!(
            tilt > 30.0,
            "P1's ring is tilted to the leg: {tilt:.0} degrees"
        );
        let m = rings.len() - 1;
        let step = b.at.minus(a.at).norm() / m as f64;
        let change = a
            .ring
            .iter()
            .zip(&b.ring)
            .map(|(p, q)| (p[0] - q[0]).hypot(p[1] - q[1]))
            .fold(0.0, f64::max);
        let (mut jump, mut back): (f64, f64) = (0.0, 0.0);
        for w in rings.windows(2) {
            for (p, q) in w[0].iter().zip(&w[1]) {
                let d = q.minus(*p);
                jump = jump.max(d.norm());
                back = back.max(-dot(d, along));
            }
        }
        // Spread evenly over the leg's steps, a point moves at most: the centreline's step (twice,
        // for the curve), its offset change (a monotone cubic's slope is at most 3 times the
        // secant) and the ring's turn from P1's facing to the leg's (smoothstep's slope peaks at
        // 1.5) at its radius. Switching the facing in the first step moved points 5.6 m here.
        let radius = a
            .ring
            .iter()
            .chain(&b.ring)
            .map(|p| p[0].hypot(p[1]))
            .fold(0.0, f64::max);
        let bound = 2.0 * step + (3.0 * change + 1.5 * tilt.to_radians() * radius) / m as f64;
        assert!(
            back <= 0.25,
            "a ring point moves {back:.2} m backwards along the leg"
        );
        assert!(
            jump <= bound,
            "a ring point jumps {jump:.2} m in one step (at most {bound:.2})"
        );
    }
}
