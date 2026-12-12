//! Wall guides cut from a station's merged depth point cloud (spec
//! `docs/superpowers/specs/2026-12-12-clip-lidar-design.md`, decisions 2-6).
//!
//! Input points are in survey coordinates (metres, x east, y north, z up), the merged cloud of every
//! clip tied to one station. The output is derived, never stored: plan wall polylines at a cut
//! height, profile floor and ceiling along an axis, and a cross-section outline.
//!
//! The method leans on how the points were taken: every clip is shot from the station, so what the
//! camera saw is (nearly) star-shaped round it. The plan cut is ordered by angle round the station
//! (angular bins, a radius fitted per bin at the cut height) and broken where the ordering jumps (a gap in the data or
//! an occlusion edge), so a passage gives its two sides and a shaft gives one closed ring. Nothing
//! here needs or invents a bearing. Everything is deterministic: the input is put in a canonical
//! order first, so the same points in any order give the same answer; non-finite points are
//! ignored, and too few points give an empty answer, never a panic.

#![warn(missing_docs)]

use serde::{Deserialize, Serialize};
use std::cmp::Ordering;
use std::collections::BTreeMap;
use std::f64::consts::{PI, TAU};

/// A plan cut: a horizontal slice at `height` above the station, `thickness` thick (metres).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Cut {
    /// Height of the slice's middle above the station, metres.
    pub height: f64,
    /// Thickness of the slice, metres (points within half of it above or below are used).
    pub thickness: f64,
}

impl Default for Cut {
    /// The spec's defaults: 1.0 m above the station, 0.3 m thick.
    fn default() -> Self {
        Cut {
            height: 1.0,
            thickness: 0.3,
        }
    }
}

/// A wall guide: a polyline in the view's own 2D coordinates.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Polyline {
    /// The vertices, in order.
    pub points: Vec<[f64; 2]>,
    /// True when the last vertex joins back to the first (a ring).
    pub closed: bool,
}

/// Neighbouring wall points farther apart than this (metres) may be a gap in the wall.
pub const GAP: f64 = 0.5;
/// Douglas-Peucker tolerance for simplifying guides (metres).
pub const TOLERANCE: f64 = 0.02;
/// Fewest points a cut needs before it yields anything.
pub const MIN_POINTS: usize = 8;

/// Fewest points in an angular bin for a fitted (rather than median) wall radius.
const FIT_POINTS: usize = 6;
/// Neighbours farther apart than this (metres) are always broken apart.
const HARD_GAP: f64 = 3.0;
/// A jump that runs within this angle of the line of sight is an occlusion edge, not a wall.
const EDGE_ANGLE_DEG: f64 = 6.0;
/// More than this much empty angle between neighbours breaks the wall.
const EMPTY_ANGLE_DEG: f64 = 6.0;
/// More than this much empty angle round a section's centre breaks its outline.
const SECTION_EMPTY_DEG: f64 = 15.0;
/// Section neighbours farther apart than this (metres) are not one stretch of outline.
const SECTION_GAP: f64 = 1.0;
/// Profile bins farther than this many steps from the station are ignored (absurd input).
const MAX_BIN: f64 = 1.0e7;

/// Plan wall guides (survey x, y) from the points within `cut` of `station.z + cut.height`.
///
/// Typically two open polylines (the two sides of a passage); a shaft seen all round gives one
/// closed ring. Empty when the station or cut is not finite or too few points fall in the slice.
pub fn plan_walls(points: &[[f64; 3]], station: [f64; 3], cut: &Cut) -> Vec<Polyline> {
    if !finite(&station)
        || !cut.height.is_finite()
        || !(cut.thickness.is_finite() && cut.thickness > 0.0)
    {
        return Vec::new();
    }
    let mid = station[2] + cut.height;
    let half = cut.thickness / 2.0;
    let rel: Vec<[f64; 3]> = canonical(points, |p| (p[2] - mid).abs() <= half)
        .into_iter()
        .map(|p| [p[0] - station[0], p[1] - station[1], p[2] - mid])
        .collect();
    walls_round(&rel)
        .into_iter()
        .map(|mut line| {
            for p in &mut line.points {
                p[0] += station[0];
                p[1] += station[1];
            }
            simplify(line)
        })
        .collect()
}

/// Profile floor and ceiling guides in (distance along `axis` from the station, z above it).
///
/// The points are binned every `step` metres along the horizontal `axis`; each bin gives its lowest
/// point to the floor and its highest to the ceiling (a 1% trim drops lone strays). Empty bins, and
/// bins with under a tenth of the usual count, break the lines. Floor polylines come first, then ceiling ones, each ordered along the axis. Empty when
/// the axis has no length, the step is not positive or there are too few points.
pub fn profile_walls(
    points: &[[f64; 3]],
    station: [f64; 3],
    axis: [f64; 2],
    step: f64,
) -> Vec<Polyline> {
    let Some(axis) = unit(axis) else {
        return Vec::new();
    };
    if !finite(&station) || !(step.is_finite() && step > 0.0) {
        return Vec::new();
    }
    // No global sort: a point's bin does not depend on order, and each bin is sorted on its own.
    let mut bins: BTreeMap<i64, Vec<[f64; 2]>> = BTreeMap::new();
    let mut used = 0usize;
    for p in points.iter().filter(|p| finite(&p[..])) {
        let along = (p[0] - station[0]) * axis[0] + (p[1] - station[1]) * axis[1];
        let at = (along / step).floor();
        if !(at.is_finite() && at.abs() <= MAX_BIN) {
            continue;
        }
        used += 1;
        bins.entry(at as i64)
            .or_default()
            .push([along, p[2] - station[2]]);
    }
    if used < MIN_POINTS {
        return Vec::new();
    }
    // A bin with a tenth of the usual count (a ragged end, a stray) says too little to trust.
    let mut counts: Vec<usize> = bins.values().map(Vec::len).collect();
    counts.sort_unstable();
    let least = (counts[counts.len() / 2] / 10).max(3);
    bins.retain(|_, list| list.len() >= least);
    let mut floor = Vec::new();
    let mut ceiling = Vec::new();
    for (&key, list) in &mut bins {
        list.sort_by(|a, b| a[1].total_cmp(&b[1]).then(a[0].total_cmp(&b[0])));
        let trim = list.len() / 100;
        floor.push((key, list[trim]));
        ceiling.push((key, list[list.len() - 1 - trim]));
    }
    let mut out = runs_by_key(&floor);
    out.extend(runs_by_key(&ceiling));
    out.into_iter().map(simplify).collect()
}

/// Cross-section outline in (across, z above the station) on the vertical plane through the station
/// whose horizontal normal is `normal`.
///
/// Uses the points within `thickness / 2` of that plane; "across" is positive to the right when
/// facing along `normal`. The outline is ordered round the points' centroid (angular bins, median
/// radius). It is closed when the
/// points go all the way round; where part was not seen (an empty stretch of angle, or neighbours
/// more than 1 m apart) it is never closed across the gap: the longest open arc is returned.
/// `None` when the normal has no length, the thickness is not positive or too
/// few points fall in the slab.
pub fn section_outline(
    points: &[[f64; 3]],
    station: [f64; 3],
    normal: [f64; 2],
    thickness: f64,
) -> Option<Polyline> {
    let n = unit(normal)?;
    if !finite(&station) || !(thickness.is_finite() && thickness > 0.0) {
        return None;
    }
    let across = [n[1], -n[0]];
    let half = thickness / 2.0;
    let near =
        |p: &[f64; 3]| ((p[0] - station[0]) * n[0] + (p[1] - station[1]) * n[1]).abs() <= half;
    let slab: Vec<[f64; 2]> = canonical(points, near)
        .into_iter()
        .map(|p| {
            let d = [p[0] - station[0], p[1] - station[1]];
            [d[0] * across[0] + d[1] * across[1], p[2] - station[2]]
        })
        .collect();
    if slab.len() < MIN_POINTS {
        return None;
    }
    let count = slab.len() as f64;
    let c = slab
        .iter()
        .fold([0.0, 0.0], |s, p| [s[0] + p[0], s[1] + p[1]]);
    let c = [c[0] / count, c[1] / count];
    let rel: Vec<[f64; 2]> = slab.iter().map(|p| [p[0] - c[0], p[1] - c[1]]).collect();
    let bins = (rel.len() / 4).clamp(24, 360);
    let filled: Vec<(usize, [f64; 2])> = medians(&rel, bins)
        .into_iter()
        .enumerate()
        .filter_map(|(i, p)| p.map(|p| (i, p)))
        .collect();
    // An outline seen only in part is never closed across what was not seen: keep the longest arc.
    let best = split_round(&filled, bins, SECTION_EMPTY_DEG, |a, b| {
        (b[0] - a[0]).hypot(b[1] - a[1]) > SECTION_GAP
    })
    .into_iter()
    .filter(|l| l.points.len() >= 6)
    .fold(None::<Polyline>, |best, l| match best {
        Some(b) if length(&b) >= length(&l) => Some(b),
        _ => Some(l),
    })?;
    let mut line = best;
    for p in &mut line.points {
        p[0] += c[0];
        p[1] += c[1];
    }
    Some(simplify(line))
}

/// True when every coordinate is finite.
fn finite(p: &[f64]) -> bool {
    p.iter().all(|v| v.is_finite())
}

/// The vector scaled to length one, or `None` if it has no usable length.
fn unit(v: [f64; 2]) -> Option<[f64; 2]> {
    let len = v[0].hypot(v[1]);
    (len.is_finite() && len > 1e-12).then(|| [v[0] / len, v[1] / len])
}

/// The finite points that `keep` accepts, in one canonical order, so sums and ties never depend on
/// input order. Filtering comes first, so only the slice is copied and sorted, never the cloud.
fn canonical(points: &[[f64; 3]], keep: impl Fn(&[f64; 3]) -> bool) -> Vec<[f64; 3]> {
    let mut out: Vec<[f64; 3]> = points
        .iter()
        .filter(|p| finite(&p[..]) && keep(p))
        .copied()
        .collect();
    out.sort_by(cmp3);
    out
}

/// Length of a polyline (closing stretch included for a ring).
fn length(l: &Polyline) -> f64 {
    let mut total: f64 = l
        .points
        .windows(2)
        .map(|w| (w[1][0] - w[0][0]).hypot(w[1][1] - w[0][1]))
        .sum();
    if l.closed && l.points.len() > 2 {
        let (a, b) = (l.points[l.points.len() - 1], l.points[0]);
        total += (b[0] - a[0]).hypot(b[1] - a[1]);
    }
    total
}

fn cmp3(a: &[f64; 3], b: &[f64; 3]) -> Ordering {
    a[0].total_cmp(&b[0])
        .then(a[1].total_cmp(&b[1]))
        .then(a[2].total_cmp(&b[2]))
}

/// The points sorted into angular bins round the origin, each bin sorted by radius (canonically).
fn polar_bins(pts: &[[f64; 2]], bins: usize) -> Vec<Vec<(f64, [f64; 2])>> {
    let mut buckets: Vec<Vec<(f64, [f64; 2])>> = vec![Vec::new(); bins];
    for p in pts {
        let r = p[0].hypot(p[1]);
        if r < 1e-9 {
            continue;
        }
        let a = p[1].atan2(p[0]) + PI;
        let i = ((a / TAU * bins as f64) as usize).min(bins - 1);
        buckets[i].push((r, *p));
    }
    for b in &mut buckets {
        b.sort_by(|x, y| {
            x.0.total_cmp(&y.0)
                .then(x.1[0].total_cmp(&y.1[0]))
                .then(x.1[1].total_cmp(&y.1[1]))
        });
    }
    buckets
}

/// One point per angular bin round the origin: the bin's point of median radius (a real point).
fn medians(pts: &[[f64; 2]], bins: usize) -> Vec<Option<[f64; 2]>> {
    polar_bins(pts, bins)
        .into_iter()
        .map(|b| b.get(b.len() / 2).map(|m| m.1))
        .collect()
}

/// One wall point per angular bin round the origin (the station) from slice points `[x, y, dz]`.
///
/// A sloping wall spreads across the slice, and inside one bin the radius also changes with angle,
/// so each bin fits `r = a + b dz + c (angle - bin middle)` by least squares and reads it at the cut
/// height and the points' mean angle. A bin too thin to fit takes its median point.
fn fitted(pts: &[[f64; 3]], bins: usize) -> Vec<Option<[f64; 2]>> {
    let width = TAU / bins as f64;
    let mut buckets: Vec<Vec<[f64; 3]>> = vec![Vec::new(); bins];
    for p in pts {
        let r = p[0].hypot(p[1]);
        if r < 1e-9 {
            continue;
        }
        let a = p[1].atan2(p[0]) + PI;
        let i = ((a / width) as usize).min(bins - 1);
        // (radius, dz, angle from the bin's middle)
        buckets[i].push([r, p[2], a - (i as f64 + 0.5) * width]);
    }
    buckets
        .into_iter()
        .enumerate()
        .map(|(i, mut b)| {
            if b.is_empty() {
                return None;
            }
            b.sort_by(|x, y| {
                x[0].total_cmp(&y[0])
                    .then(x[1].total_cmp(&y[1]))
                    .then(x[2].total_cmp(&y[2]))
            });
            let (lo, hi) = (b[0][0], b[b.len() - 1][0]);
            let mut r = b[b.len() / 2][0];
            let mut angle = b[b.len() / 2][2];
            // Evaluate at the points' mean angle, inside what was seen: at the ragged end of the
            // data a bin is only partly filled, and its middle would be an extrapolation.
            let mean = b.iter().map(|q| q[2]).sum::<f64>() / b.len() as f64;
            if b.len() >= FIT_POINTS
                && let Some((a0, _, c)) = fit_radius(&b)
                && (a0 + c * mean).is_finite()
            {
                r = (a0 + c * mean).clamp(lo, hi);
                angle = mean;
            }
            let a = (i as f64 + 0.5) * width + angle - PI;
            Some([r * a.cos(), r * a.sin()])
        })
        .collect()
}

/// Least-squares `r = a + b dz + c da` over `[r, dz, da]` rows; `(a, b, c)`, or `None` if singular.
fn fit_radius(rows: &[[f64; 3]]) -> Option<(f64, f64, f64)> {
    // Normal equations M x = v with columns [1, dz, da].
    let mut m = [[0.0; 3]; 3];
    let mut v = [0.0; 3];
    for row in rows {
        let x = [1.0, row[1], row[2]];
        for j in 0..3 {
            v[j] += x[j] * row[0];
            for k in 0..3 {
                m[j][k] += x[j] * x[k];
            }
        }
    }
    let det = |m: &[[f64; 3]; 3]| {
        m[0][0] * (m[1][1] * m[2][2] - m[1][2] * m[2][1])
            - m[0][1] * (m[1][0] * m[2][2] - m[1][2] * m[2][0])
            + m[0][2] * (m[1][0] * m[2][1] - m[1][1] * m[2][0])
    };
    let d = det(&m);
    // Scale-aware singularity test: compare with the product of the diagonal.
    if d.abs() <= 1e-12 * (m[0][0] * m[1][1] * m[2][2]).abs() || d == 0.0 {
        return None;
    }
    // Cramer's rule.
    let solve = |col: usize| {
        let mut mc = m;
        for (row, val) in mc.iter_mut().zip(v) {
            row[col] = val;
        }
        det(&mc) / d
    };
    Some((solve(0), solve(1), solve(2)))
}

/// Wall runs round the origin (the station): angular medians, broken at gaps and occlusion edges.
fn walls_round(pts: &[[f64; 3]]) -> Vec<Polyline> {
    if pts.len() < MIN_POINTS {
        return Vec::new();
    }
    let bins = (pts.len() / 80).clamp(36, 720);
    let filled: Vec<(usize, [f64; 2])> = fitted(pts, bins)
        .into_iter()
        .enumerate()
        .filter_map(|(i, p)| p.map(|p| (i, p)))
        .collect();
    split_round(&filled, bins, EMPTY_ANGLE_DEG, broken)
}

/// Bin points `(bin, point)` in angular order, cut into runs where more than `empty_deg` of angle
/// is empty or `gap` says two neighbours are apart. One closed ring when nothing breaks.
fn split_round(
    filled: &[(usize, [f64; 2])],
    bins: usize,
    empty_deg: f64,
    gap: impl Fn([f64; 2], [f64; 2]) -> bool,
) -> Vec<Polyline> {
    let k = filled.len();
    if k < 3 {
        return Vec::new();
    }
    let max_empty = (bins as f64 * empty_deg / 360.0).floor() as usize;
    let breaks: Vec<bool> = (0..k)
        .map(|i| {
            let (ia, a) = filled[i];
            let (ib, b) = filled[(i + 1) % k];
            let empty = (ib + bins - ia - 1) % bins;
            empty > max_empty || gap(a, b)
        })
        .collect();
    let Some(first) = breaks.iter().position(|&b| b) else {
        return vec![Polyline {
            points: filled.iter().map(|&(_, p)| p).collect(),
            closed: true,
        }];
    };
    let mut out = Vec::new();
    let mut run = Vec::new();
    for step in 0..k {
        let i = (first + 1 + step) % k;
        run.push(filled[i].1);
        if breaks[i] {
            if run.len() >= 3 {
                out.push(Polyline {
                    points: std::mem::take(&mut run),
                    closed: false,
                });
            }
            run.clear();
        }
    }
    out
}

/// True when neighbours `a` and `b` (relative to the station) are not the same stretch of wall.
fn broken(a: [f64; 2], b: [f64; 2]) -> bool {
    let d = [b[0] - a[0], b[1] - a[1]];
    let len = d[0].hypot(d[1]);
    if len <= GAP {
        return false;
    }
    if len > HARD_GAP {
        return true;
    }
    // Angle between the jump and the line of sight to the nearer point: a near-radial jump is
    // the edge of something hiding what lies behind it.
    let near = if a[0].hypot(a[1]) <= b[0].hypot(b[1]) {
        a
    } else {
        b
    };
    let r = near[0].hypot(near[1]);
    let cross = (near[0] * d[1] - near[1] * d[0]).abs() / (r * len);
    cross < EDGE_ANGLE_DEG.to_radians().sin()
}

/// Runs of consecutive bin keys, each at least two points long.
fn runs_by_key(points: &[(i64, [f64; 2])]) -> Vec<Polyline> {
    let mut out = Vec::new();
    let mut run: Vec<[f64; 2]> = Vec::new();
    let mut last: Option<i64> = None;
    for &(key, p) in points {
        if last.is_some_and(|l| l.checked_add(1) != Some(key)) {
            if run.len() >= 2 {
                out.push(Polyline {
                    points: std::mem::take(&mut run),
                    closed: false,
                });
            }
            run.clear();
        }
        run.push(p);
        last = Some(key);
    }
    if run.len() >= 2 {
        out.push(Polyline {
            points: run,
            closed: false,
        });
    }
    out
}

/// Douglas-Peucker simplification to [`TOLERANCE`]; a ring keeps its first vertex.
fn simplify(line: Polyline) -> Polyline {
    let mut pts = line.points;
    if line.closed && pts.len() > 3 {
        pts.push(pts[0]);
    }
    let mut keep = vec![false; pts.len()];
    if !pts.is_empty() {
        keep[0] = true;
        let last = pts.len() - 1;
        keep[last] = true;
        dp(&pts, 0, last, &mut keep);
    }
    let mut out: Vec<[f64; 2]> = pts
        .iter()
        .zip(&keep)
        .filter_map(|(p, &k)| k.then_some(*p))
        .collect();
    if line.closed && out.len() > 3 {
        out.pop();
    }
    Polyline {
        points: out,
        closed: line.closed,
    }
}

fn dp(pts: &[[f64; 2]], lo: usize, hi: usize, keep: &mut [bool]) {
    // An explicit stack keeps deep lines from overflowing the call stack.
    let mut stack = vec![(lo, hi)];
    while let Some((lo, hi)) = stack.pop() {
        if hi <= lo + 1 {
            continue;
        }
        let (a, b) = (pts[lo], pts[hi]);
        let mut worst = (0.0, lo);
        for (i, p) in pts.iter().enumerate().take(hi).skip(lo + 1) {
            let d = seg_dist(*p, a, b);
            if d > worst.0 {
                worst = (d, i);
            }
        }
        if worst.0 > TOLERANCE {
            keep[worst.1] = true;
            stack.push((lo, worst.1));
            stack.push((worst.1, hi));
        }
    }
}

/// Distance from `p` to the segment `a`-`b`.
fn seg_dist(p: [f64; 2], a: [f64; 2], b: [f64; 2]) -> f64 {
    let d = [b[0] - a[0], b[1] - a[1]];
    let len2 = d[0] * d[0] + d[1] * d[1];
    let t = if len2 > 0.0 {
        (((p[0] - a[0]) * d[0] + (p[1] - a[1]) * d[1]) / len2).clamp(0.0, 1.0)
    } else {
        0.0
    };
    (p[0] - a[0] - t * d[0]).hypot(p[1] - a[1] - t * d[1])
}
