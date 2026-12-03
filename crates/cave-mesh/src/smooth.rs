//! The smooth passage (`LoftMode::Smooth`): every station ring resampled to the same number of
//! points, a drawn section wall used where a station has one, and the surface carried between
//! stations on centripetal Catmull-Rom curves, so it passes exactly through each station ring and
//! bends smoothly through it (centreline and ring offsets C1; the frame's turn rate can change).
//! Unlike `Full` this mode draws between measurements on purpose.

use crate::frame::{Frame, RingPoint, cross, dot, normalize};
use cave_survey::Vec3;

/// Points in every resampled ring.
pub(crate) const RING_POINTS: usize = 64;
/// A sketch at a junction shapes a leg only when the leg runs within this of the sketch's normal.
const JUNCTION_FACING_DEG: f64 = 30.0;

/// A wall drawn on a station's cross section, in the plane it was drawn in.
#[derive(Clone, Debug, PartialEq)]
pub struct SectionWall {
    /// The station's label, for notes.
    pub label: String,
    /// World direction of the sketch's first coordinate (`across`).
    pub across: Vec3,
    /// World direction of its second coordinate (`up`, or north in a shaft).
    pub up: Vec3,
    /// The closed wall, densely sampled from its fit spline, `[across, up]` metres from the station.
    pub points: Vec<[f64; 2]>,
}

/// One station on a smooth run: where it is, the frame its ring is in, and the ring.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Knot {
    /// The station.
    pub(crate) at: Vec3,
    /// The ring's plane (`right`, `up`) and the direction of travel.
    pub(crate) frame: Frame,
    /// [`RING_POINTS`] offsets `[right, up]` from the station, counter-clockwise from straight up.
    pub(crate) ring: Vec<[f64; 2]>,
    /// The ring is the drawn wall, not the measured points.
    pub(crate) drawn: bool,
}

pub(crate) fn scale(a: Vec3, k: f64) -> Vec3 {
    Vec3::new(a.x * k, a.y * k, a.z * k)
}

fn dist(a: [f64; 2], b: [f64; 2]) -> f64 {
    (b[0] - a[0]).hypot(b[1] - a[1])
}

fn signed_area(p: &[[f64; 2]]) -> f64 {
    let n = p.len();
    0.5 * (0..n)
        .map(|i| {
            let (a, b) = (p[i], p[(i + 1) % n]);
            a[0] * b[1] - b[0] * a[1]
        })
        .sum::<f64>()
}

/// Arc-length position (from `p[0]`) where the ring is first met going straight up from the
/// station; when nothing is met, the point nearest that ray.
fn start_at(p: &[[f64; 2]]) -> f64 {
    let n = p.len();
    // (how far off the ray, height, arc position)
    let mut best = (f64::INFINITY, f64::INFINITY, 0.0);
    let mut take = |miss: f64, y: f64, s: f64| {
        if miss < best.0 - 1e-12 || (miss <= best.0 + 1e-12 && y < best.1) {
            best = (miss, y, s);
        }
    };
    let mut s = 0.0;
    for i in 0..n {
        let (a, b) = (p[i], p[(i + 1) % n]);
        let len = dist(a, b);
        if (a[0] <= 0.0) != (b[0] <= 0.0) {
            let t = a[0] / (a[0] - b[0]);
            let y = a[1] + t * (b[1] - a[1]);
            if y >= 0.0 {
                take(0.0, y, s + t * len);
            }
        }
        let miss = if a[1] >= 0.0 {
            a[0].abs()
        } else {
            a[0].hypot(a[1])
        };
        take(miss, a[1], s);
        s += len;
    }
    best.2
}

/// A closed ring resampled to 64 points (`RING_POINTS`) evenly spaced along it, counter-clockwise,
/// starting where it is met straight up from the station. Order follows the ring (never re-sorted
/// by angle), so ledges and overhangs that fold back keep their shape. `None` for fewer than three
/// distinct points, no area, or a non-finite point.
pub fn resample(ring: &[[f64; 2]]) -> Option<Vec<[f64; 2]>> {
    let mut p: Vec<[f64; 2]> = Vec::with_capacity(ring.len());
    for &q in ring {
        if !(q[0].is_finite() && q[1].is_finite()) {
            return None;
        }
        if p.last().is_none_or(|l| dist(*l, q) > 1e-9) {
            p.push(q);
        }
    }
    while p.len() > 1 && dist(p[0], p[p.len() - 1]) <= 1e-9 {
        p.pop();
    }
    if p.len() < 3 {
        return None;
    }
    let area = signed_area(&p);
    if !area.is_finite() || area.abs() < 1e-6 {
        return None;
    }
    if area < 0.0 {
        p.reverse();
    }
    let n = p.len();
    let mut cum = Vec::with_capacity(n + 1);
    cum.push(0.0);
    for i in 0..n {
        cum.push(cum[i] + dist(p[i], p[(i + 1) % n]));
    }
    let total = cum[n];
    let s0 = start_at(&p);
    Some(
        (0..RING_POINTS)
            .map(|k| {
                let s = (s0 + total * k as f64 / RING_POINTS as f64).rem_euclid(total);
                let i = cum
                    .partition_point(|&c| c <= s)
                    .saturating_sub(1)
                    .min(n - 1);
                let (a, b) = (p[i], p[(i + 1) % n]);
                let len = cum[i + 1] - cum[i];
                let t = if len > 0.0 { (s - cum[i]) / len } else { 0.0 };
                [a[0] + t * (b[0] - a[0]), a[1] + t * (b[1] - a[1])]
            })
            .collect(),
    )
}

/// The measured wall points in `frame`'s plane, in angle order; where two share an angle the
/// farther one wins (the wall is at least that far). Angles are read in the plane's own
/// `frame_at` roll, not `frame`'s, so which points share an angle (a point at the station has
/// whatever angle rounding gives it) does not depend on how `frame` is rolled.
fn measured_local(at: Vec3, frame: &Frame, measured: &[RingPoint]) -> Vec<[f64; 2]> {
    let plain = crate::frame::frame_at(frame.forward).unwrap_or(*frame);
    // (angle in the plain roll, point in `frame`)
    let mut pts: Vec<(f64, [f64; 2])> = measured
        .iter()
        .map(|r| {
            let d = r.p.minus(at);
            (
                dot(d, plain.up).atan2(dot(d, plain.right)),
                [dot(d, frame.right), dot(d, frame.up)],
            )
        })
        .filter(|(a, p)| a.is_finite() && p[0].is_finite() && p[1].is_finite())
        .collect();
    pts.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(std::cmp::Ordering::Equal));
    let mut out: Vec<(f64, [f64; 2])> = Vec::with_capacity(pts.len());
    for (a, p) in pts {
        if let Some(last) = out.last_mut()
            && (last.0 - a).abs() < 1e-9
        {
            if p[0].hypot(p[1]) > last.1[0].hypot(last.1[1]) {
                *last = (a, p);
            }
            continue;
        }
        out.push((a, p));
    }
    out.into_iter().map(|(_, p)| p).collect()
}

/// The drawn wall in `frame`'s plane: each point placed in the world by the plane it was drawn in,
/// then read in `frame`.
fn wall_local(frame: &Frame, wall: &SectionWall) -> Vec<[f64; 2]> {
    wall.points
        .iter()
        .map(|p| {
            let w = scale(wall.across, p[0]).plus(scale(wall.up, p[1]));
            [dot(w, frame.right), dot(w, frame.up)]
        })
        .collect()
}

/// The knot at a station: the drawn wall when there is one that makes a ring, else the measured
/// points. `None` when neither makes a ring or the station is not a finite position.
pub(crate) fn knot(
    at: Vec3,
    frame: Frame,
    measured: &[RingPoint],
    wall: Option<&SectionWall>,
) -> Option<Knot> {
    if !(at.x.is_finite() && at.y.is_finite() && at.z.is_finite()) {
        return None;
    }
    if let Some(w) = wall
        && let Some(ring) = resample(&wall_local(&frame, w))
    {
        return Some(Knot {
            at,
            frame,
            ring,
            drawn: true,
        });
    }
    let ring = resample(&measured_local(at, &frame, measured))?;
    Some(Knot {
        at,
        frame,
        ring,
        drawn: false,
    })
}

/// True when a leg heading `dir` runs within 30° of the wall's normal (either way): at a junction
/// only such a leg takes the drawn wall.
pub(crate) fn faces(wall: &SectionWall, dir: Vec3) -> bool {
    match (normalize(cross(wall.across, wall.up)), normalize(dir)) {
        (Some(n), Some(d)) => dot(n, d).abs() >= JUNCTION_FACING_DEG.to_radians().cos(),
        _ => false,
    }
}

fn to_segment(p: [f64; 2], a: [f64; 2], b: [f64; 2]) -> f64 {
    let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
    let len2 = dx * dx + dy * dy;
    let t = if len2 > 0.0 {
        (((p[0] - a[0]) * dx + (p[1] - a[1]) * dy) / len2).clamp(0.0, 1.0)
    } else {
        0.0
    };
    dist(p, [a[0] + t * dx, a[1] + t * dy])
}

/// The largest distance by which the drawn wall misses a measured wall point, counting only misses
/// past `max(0.5 m, 25 % of the point's distance from the station)`; `None` when none is that far,
/// or the wall has fewer than two finite points.
pub(crate) fn worst_miss(
    at: Vec3,
    frame: &Frame,
    measured: &[RingPoint],
    wall: &SectionWall,
) -> Option<f64> {
    let w: Vec<[f64; 2]> = wall_local(frame, wall)
        .into_iter()
        .filter(|p| p[0].is_finite() && p[1].is_finite())
        .collect();
    if w.len() < 2 {
        return None;
    }
    measured_local(at, frame, measured)
        .into_iter()
        .filter_map(|p| {
            let miss = (0..w.len())
                .map(|i| to_segment(p, w[i], w[(i + 1) % w.len()]))
                .fold(f64::INFINITY, f64::min);
            let allowed = (0.25 * p[0].hypot(p[1])).max(0.5);
            (miss > allowed).then_some(miss)
        })
        .fold(None, |m: Option<f64>, x| Some(m.map_or(x, |m| m.max(x))))
}

/// Spacing of the rings added between stations, metres.
const STEP: f64 = 0.5;
const MIN_STEPS: usize = 2;
const MAX_STEPS: usize = 40;

/// Barry-Goldman evaluation of the Catmull-Rom segment between `p[1]` and `p[2]` with knots `k`.
fn bg<const D: usize>(p: [[f64; D]; 4], k: [f64; 4], t: f64) -> [f64; D] {
    let mix = |a: [f64; D], b: [f64; D], ta: f64, tb: f64| -> [f64; D] {
        let (wa, wb) = ((tb - t) / (tb - ta), (t - ta) / (tb - ta));
        std::array::from_fn(|i| a[i] * wa + b[i] * wb)
    };
    let a1 = mix(p[0], p[1], k[0], k[1]);
    let a2 = mix(p[1], p[2], k[1], k[2]);
    let a3 = mix(p[2], p[3], k[2], k[3]);
    let b1 = mix(a1, a2, k[0], k[2]);
    let b2 = mix(a2, a3, k[1], k[3]);
    mix(b1, b2, k[1], k[2])
}

/// The slope at the middle of three values at knots `k`: the three-point (Catmull-Rom) slope,
/// limited Fritsch-Carlson style so a curve through them never overshoots: 0 where the value turns
/// (the two secants differ in sign, or one is flat), and never more than three times the gentler
/// secant. It depends on these three only, so the two segments meeting at the middle agree.
fn limited_slope(y: [f64; 3], k: [f64; 3]) -> f64 {
    let (h0, h1) = (k[1] - k[0], k[2] - k[1]);
    let (d0, d1) = ((y[1] - y[0]) / h0, (y[2] - y[1]) / h1);
    let turn = d0 * d1;
    if turn.is_nan() || turn <= 0.0 {
        return 0.0;
    }
    let m = (d0 * h1 + d1 * h0) / (h0 + h1);
    m.abs().min(3.0 * d0.abs().min(d1.abs())).copysign(d0)
}

/// Cubic Hermite between `y[1]` (knot `k[1]`) and `y[2]` (knot `k[2]`) at `t`, each end's slope
/// from [`limited_slope`] with its neighbours: exact at the ends, C1 through them, and within
/// `[y[1], y[2]]` wherever the four values run one way.
fn monotone(y: [f64; 4], k: [f64; 4], t: f64) -> f64 {
    let h = k[2] - k[1];
    let m1 = limited_slope([y[0], y[1], y[2]], [k[0], k[1], k[2]]);
    let m2 = limited_slope([y[1], y[2], y[3]], [k[1], k[2], k[3]]);
    let s = (t - k[1]) / h;
    let (s2, s3) = (s * s, s * s * s);
    (2.0 * s3 - 3.0 * s2 + 1.0) * y[1]
        + (s3 - 2.0 * s2 + s) * h * m1
        + (-2.0 * s3 + 3.0 * s2) * y[2]
        + (s3 - s2) * h * m2
}

fn arr(v: Vec3) -> [f64; 3] {
    [v.x, v.y, v.z]
}

/// Centripetal knots (alpha 0.5): never loops or overshoots on uneven leg lengths.
fn centripetal(p: [[f64; 3]; 4]) -> [f64; 4] {
    let gap = |a: [f64; 3], b: [f64; 3]| {
        ((b[0] - a[0]).powi(2) + (b[1] - a[1]).powi(2) + (b[2] - a[2]).powi(2))
            .sqrt()
            .sqrt()
            .max(1e-6)
    };
    let k1 = gap(p[0], p[1]);
    let k2 = k1 + gap(p[1], p[2]);
    [0.0, k1, k2, k2 + gap(p[2], p[3])]
}

/// `right`, carried from a point heading `t0` to one `v1` away heading `t1` by one step of
/// rotation-minimising (double reflection) transport: no spin about the axis is added.
fn carry_right(r: Vec3, t0: Vec3, v1: Vec3, t1: Vec3) -> Vec3 {
    let c1 = dot(v1, v1);
    let (rl, tl) = if c1 < 1e-18 {
        (r, t0)
    } else {
        (
            r.minus(scale(v1, 2.0 * dot(v1, r) / c1)),
            t0.minus(scale(v1, 2.0 * dot(v1, t0) / c1)),
        )
    };
    let v2 = t1.minus(tl);
    let c2 = dot(v2, v2);
    if c2 < 1e-18 {
        rl
    } else {
        rl.minus(scale(v2, 2.0 * dot(v2, rl) / c2))
    }
}

/// `from` carried along `chord` to a station heading `forward` (turned to run with the chord) by
/// one rotation-minimising step, so its roll about the passage follows on from `from`'s instead of
/// being chosen afresh. `None` when `forward` has no direction.
pub(crate) fn carry(from: &Frame, chord: Vec3, forward: Vec3) -> Option<Frame> {
    let from = facing(from, chord);
    let forward = normalize(forward)?;
    let forward = if dot(forward, chord) < 0.0 {
        scale(forward, -1.0)
    } else {
        forward
    };
    let r = carry_right(from.right, from.forward, chord, forward);
    let right = normalize(r.minus(scale(forward, dot(r, forward))))
        .or_else(|| crate::frame::frame_at(forward).map(|f| f.right))?;
    Some(Frame {
        forward,
        right,
        up: cross(right, forward),
    })
}

/// `f` turned to face along `travel`: mirrored left to right (forward and right reversed, up kept)
/// when it faces the other way. A ring resampled in the mirrored frame is the same set of world
/// points, numbered the other way round, so every ring of a leg winds the same way.
pub(crate) fn facing(f: &Frame, travel: Vec3) -> Frame {
    if dot(f.forward, travel) < 0.0 {
        Frame {
            forward: scale(f.forward, -1.0),
            right: scale(f.right, -1.0),
            up: f.up,
        }
    } else {
        *f
    }
}

/// Frames along the centreline `c`, from exactly `fa` to exactly `fb`. A station's ring stands
/// across the station's own direction, which need not be the curve's (at a run end the curve leaves
/// along the leg while the station faces the mean of its legs, perhaps a pitch with no ring), so
/// each frame faces along the curve's tangent plus the stations' differences from it, eased out
/// from `a` and in to `b` (smoothstep, flat at both ends) instead of switched in one step. The
/// right axis is carried along these facings by rotation-minimising (double reflection) transport,
/// and the twist left over at the end is spread evenly so the last frame is exactly `fb`.
fn transported(c: &[Vec3], fa: &Frame, fb: &Frame) -> Vec<Frame> {
    let m = c.len() - 1;
    let curve = |i: usize| -> Option<Vec3> {
        match i {
            0 => normalize(scale(c[1], 4.0).minus(scale(c[0], 3.0)).minus(c[2.min(m)]))
                .or_else(|| normalize(c[1].minus(c[0]))),
            i if i == m => normalize(
                scale(c[m], 3.0)
                    .minus(scale(c[m - 1], 4.0))
                    .plus(c[m.saturating_sub(2)]),
            )
            .or_else(|| normalize(c[m].minus(c[m - 1]))),
            _ => normalize(c[i + 1].minus(c[i - 1])),
        }
    };
    let (da, db) = (
        curve(0).map_or(Vec3::ZERO, |t| fa.forward.minus(t)),
        curve(m).map_or(Vec3::ZERO, |t| fb.forward.minus(t)),
    );
    let facing: Vec<Vec3> = (0..=m)
        .map(|i| {
            if i == 0 {
                return fa.forward;
            }
            if i == m {
                return fb.forward;
            }
            let s = i as f64 / m as f64;
            let w = s * s * (3.0 - 2.0 * s);
            let t = curve(i).unwrap_or(fa.forward);
            normalize(t.plus(scale(da, 1.0 - w)).plus(scale(db, w))).unwrap_or(t)
        })
        .collect();
    let mut rights = vec![fa.right];
    for i in 0..m {
        let r = carry_right(rights[i], facing[i], c[i + 1].minus(c[i]), facing[i + 1]);
        rights.push(r);
    }
    let r = rights[m];
    let twist = dot(cross(r, fb.right), fb.forward).atan2(dot(r, fb.right));
    (0..=m)
        .map(|i| {
            if i == 0 {
                return *fa;
            }
            if i == m {
                return *fb;
            }
            let t = facing[i];
            let th = twist * i as f64 / m as f64;
            let r = rights[i];
            let turned = scale(r, th.cos()).plus(scale(cross(t, r), th.sin()));
            let right = normalize(turned.minus(scale(t, dot(turned, t)))).unwrap_or(r);
            Frame {
                forward: t,
                right,
                up: cross(right, t),
            }
        })
        .collect()
}

/// The rings along the leg from `a` to `b` (both included), [`RING_POINTS`] world points each.
/// `prev` is the station before `a` and `next` the one after `b` on the same run; where the run
/// ends, a mirrored ghost stands in. The centreline is a centripetal Catmull-Rom curve in plan,
/// its height a monotone cubic on the same knots (never above or below both ends); each ring
/// offset is a monotone cubic on the same knots, so a narrow crawl between two wide chambers never
/// bulges past either end ring. Exact at `a` and `b`. When the neighbouring legs are built with
/// the same neighbours, the centreline and the ring offsets are C1 through `a` and `b`: the
/// surface bends smoothly there, though its frame's turn rate can change.
pub(crate) fn leg_rings(
    prev: Option<&Knot>,
    a: &Knot,
    b: &Knot,
    next: Option<&Knot>,
) -> Vec<Vec<Vec3>> {
    let ghost = |near: &Knot, far: &Knot| -> ([f64; 3], Vec<[f64; 2]>) {
        (
            arr(near.at.plus(near.at.minus(far.at))),
            near.ring
                .iter()
                .zip(&far.ring)
                .map(|(n, f)| [2.0 * n[0] - f[0], 2.0 * n[1] - f[1]])
                .collect(),
        )
    };
    for k in [prev, Some(a), Some(b), next].into_iter().flatten() {
        debug_assert_eq!(
            k.ring.len(),
            RING_POINTS,
            "a knot ring has RING_POINTS points"
        );
        debug_assert!(
            k.at.x.is_finite() && k.at.y.is_finite() && k.at.z.is_finite(),
            "a knot is at a finite position"
        );
    }
    let (p0, r0) = prev.map_or_else(|| ghost(a, b), |k| (arr(k.at), k.ring.clone()));
    let (p3, r3) = next.map_or_else(|| ghost(b, a), |k| (arr(k.at), k.ring.clone()));
    let pos = [p0, arr(a.at), arr(b.at), p3];
    let k = centripetal(pos);
    let len = b.at.minus(a.at).norm();
    let m = if len.is_finite() {
        ((len / STEP).ceil() as usize).clamp(MIN_STEPS, MAX_STEPS)
    } else {
        MIN_STEPS
    };
    let ts: Vec<f64> = (0..=m)
        .map(|i| k[1] + (k[2] - k[1]) * i as f64 / m as f64)
        .collect();
    let centre: Vec<Vec3> = ts
        .iter()
        .enumerate()
        .map(|(i, &t)| match i {
            0 => a.at,
            i if i == m => b.at,
            _ => {
                // x and y on the Catmull-Rom curve; z on a monotone cubic on the same knots, so
                // a flat leg between a drop and a climb never sags below either end.
                let c = bg(pos, k, t);
                let z = monotone(pos.map(|p| p[2]), k, t);
                Vec3::new(c[0], c[1], z)
            }
        })
        .collect();
    let frames = transported(&centre, &a.frame, &b.frame);
    (0..=m)
        .map(|i| {
            (0..RING_POINTS)
                .map(|j| {
                    let o = match i {
                        0 => a.ring[j],
                        i if i == m => b.ring[j],
                        _ => {
                            let (q, r) = ([r0[j], a.ring[j], b.ring[j], r3[j]], ts[i]);
                            [0, 1].map(|c| monotone([q[0][c], q[1][c], q[2][c], q[3][c]], k, r))
                        }
                    };
                    centre[i]
                        .plus(scale(frames[i].right, o[0]))
                        .plus(scale(frames[i].up, o[1]))
                })
                .collect()
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::frame::frame_at;

    fn square(h: f64) -> Vec<[f64; 2]> {
        vec![[h, -h], [h, h], [-h, h], [-h, -h]]
    }

    fn circle(r: f64, n: usize) -> Vec<[f64; 2]> {
        (0..n)
            .map(|i| {
                let a = std::f64::consts::TAU * i as f64 / n as f64;
                [r * a.cos(), r * a.sin()]
            })
            .collect()
    }

    fn north() -> Frame {
        frame_at(Vec3::new(0.0, 1.0, 0.0)).unwrap()
    }

    fn lrud_ring(at: Vec3, r: f64) -> Vec<RingPoint> {
        // east, up, west, down of a station heading north
        [(r, 0.0), (0.0, r), (-r, 0.0), (0.0, -r)]
            .iter()
            .map(|&(u, v)| RingPoint {
                p: Vec3::new(at.x + u, at.y, at.z + v),
                angle: f64::atan2(v, u),
            })
            .collect()
    }

    #[test]
    fn smooth_square_resamples_to_64_points_from_straight_up_counter_clockwise() {
        let r = resample(&square(1.0)).unwrap();
        assert_eq!(r.len(), RING_POINTS);
        assert!(
            dist(r[0], [0.0, 1.0]) < 1e-9,
            "point 0 is straight up: {:?}",
            r[0]
        );
        assert!(signed_area(&r) > 0.0);
        let per: f64 = (0..r.len()).map(|i| dist(r[i], r[(i + 1) % r.len()])).sum();
        assert!((per - 8.0).abs() < 0.08, "perimeter {per}");
    }

    #[test]
    fn smooth_clockwise_turns_round_and_junk_is_refused() {
        let mut cw = square(1.0);
        cw.reverse();
        assert!(signed_area(&resample(&cw).unwrap()) > 0.0);
        assert!(resample(&[[0.0, 0.0], [1.0, 0.0]]).is_none());
        assert!(
            resample(&[[0.0, 0.0], [1.0, 0.0], [2.0, 0.0]]).is_none(),
            "no area"
        );
        assert!(resample(&[[0.0, 0.0], [f64::NAN, 1.0], [1.0, 1.0]]).is_none());
    }

    #[test]
    fn smooth_an_overhang_keeps_stroke_order() {
        // A box with a slot cut in from the left between heights 0.2 and 1: not star-shaped
        // from the station, so sorting by angle would scramble it.
        let c = [
            [-2.0, -1.0],
            [2.0, -1.0],
            [2.0, 2.0],
            [-2.0, 2.0],
            [-2.0, 1.0],
            [1.0, 1.0],
            [1.0, 0.2],
            [-2.0, 0.2],
        ];
        let r = resample(&c).unwrap();
        let per: f64 = (0..c.len()).map(|i| dist(c[i], c[(i + 1) % c.len()])).sum();
        let step = per / RING_POINTS as f64;
        for i in 0..r.len() {
            assert!(
                dist(r[i], r[(i + 1) % r.len()]) <= step + 1e-9,
                "jump at {i}"
            );
        }
        assert!(
            dist(r[0], [0.0, 0.2]) < 1e-9,
            "first met straight up is the slot floor"
        );
    }

    #[test]
    fn smooth_knot_prefers_the_drawn_wall_and_places_it_by_world_position() {
        let at = Vec3::new(5.0, 5.0, 5.0);
        let measured = lrud_ring(at, 1.0);
        let plain = knot(at, north(), &measured, None).unwrap();
        assert!(!plain.drawn);
        // Drawn in a frame mirrored left-right: across points west.
        let wall = SectionWall {
            label: "A2".into(),
            across: Vec3::new(-1.0, 0.0, 0.0),
            up: Vec3::new(0.0, 0.0, 1.0),
            points: vec![[3.0, 0.0], [0.0, 1.0], [-1.0, 0.0], [0.0, -1.0]],
        };
        let k = knot(at, north(), &measured, Some(&wall)).unwrap();
        assert!(k.drawn);
        let west = k.ring.iter().map(|p| p[0]).fold(f64::INFINITY, f64::min);
        assert!(
            (-3.0 - 1e-9..-2.5).contains(&west),
            "3 m across the mirrored frame is 3 m west: {west}"
        );
    }

    #[test]
    fn smooth_a_junction_sketch_faces_only_legs_near_its_normal() {
        let wall = SectionWall {
            label: "J".into(),
            across: Vec3::new(1.0, 0.0, 0.0),
            up: Vec3::new(0.0, 0.0, 1.0),
            points: circle(1.0, 8),
        };
        assert!(faces(&wall, Vec3::new(0.0, 1.0, 0.0)));
        assert!(faces(&wall, Vec3::new(0.0, -1.0, 0.0)), "either way along");
        assert!(
            faces(&wall, Vec3::new(0.4, 1.0, 0.0)),
            "about 22 degrees off"
        );
        assert!(!faces(&wall, Vec3::new(1.0, 0.0, 0.0)));
    }

    #[test]
    fn smooth_a_wall_far_off_the_ticks_is_reported() {
        let at = Vec3::ZERO;
        let measured = lrud_ring(at, 1.0);
        let wall = |r: f64| SectionWall {
            label: "A2".into(),
            across: Vec3::new(1.0, 0.0, 0.0),
            up: Vec3::new(0.0, 0.0, 1.0),
            points: circle(r, 64),
        };
        assert_eq!(worst_miss(at, &north(), &measured, &wall(1.0)), None);
        let miss = worst_miss(at, &north(), &measured, &wall(2.0)).unwrap();
        assert!((miss - 1.0).abs() < 0.01, "{miss}");
        let nan = SectionWall {
            points: vec![[f64::NAN, 0.0]; 8],
            ..wall(1.0)
        };
        assert_eq!(
            worst_miss(at, &north(), &measured, &nan),
            None,
            "a wall with no finite points says nothing"
        );
        let mut holey = wall(2.0);
        holey.points.push([f64::NAN, f64::NAN]);
        let miss = worst_miss(at, &north(), &measured, &holey).unwrap();
        assert!((miss - 1.0).abs() < 0.01, "a stray NaN is skipped: {miss}");
    }

    #[test]
    fn smooth_the_roll_of_a_frame_does_not_change_what_is_measured() {
        // A 0 m tick is on the station: it has no real angle, only what the signs of zero give,
        // and it must share it with the same point however the frame is rolled (here the east
        // tick, which is farther and wins, so the wall is not said to miss it).
        let at = Vec3::new(3.0, 7.0, 2.0);
        let mut measured = lrud_ring(at, 1.0);
        measured.push(RingPoint { p: at, angle: 0.0 });
        let wall = SectionWall {
            label: "A2".into(),
            across: Vec3::new(1.0, 0.0, 0.0),
            up: Vec3::new(0.0, 0.0, 1.0),
            points: circle(1.0, 64),
        };
        let plain = north();
        let roll = |th: f64| Frame {
            forward: plain.forward,
            right: scale(plain.right, th.cos()).plus(scale(plain.up, th.sin())),
            up: scale(plain.up, th.cos()).minus(scale(plain.right, th.sin())),
        };
        for th in [0.7, 2.0, -1.3] {
            let f = roll(th);
            assert_eq!(
                worst_miss(at, &f, &measured, &wall),
                worst_miss(at, &plain, &measured, &wall),
                "roll {th}"
            );
        }
    }

    fn knot_at(at: Vec3, dir: Vec3, ring: Vec<[f64; 2]>) -> Knot {
        Knot {
            at,
            frame: frame_at(dir).unwrap(),
            ring: resample(&ring).unwrap(),
            drawn: false,
        }
    }

    fn placed(k: &Knot, j: usize) -> Vec3 {
        k.at.plus(scale(k.frame.right, k.ring[j][0]))
            .plus(scale(k.frame.up, k.ring[j][1]))
    }

    #[test]
    fn smooth_a_leg_starts_and_ends_exactly_on_its_station_rings() {
        let n = Vec3::new(0.0, 1.0, 0.0);
        let a = knot_at(Vec3::ZERO, n, square(1.0));
        let b = knot_at(Vec3::new(0.0, 10.0, 0.0), n, circle(2.0, 12));
        let rings = leg_rings(None, &a, &b, None);
        assert_eq!(rings.len(), 21, "10 m at 0.5 m");
        assert_eq!(rings[0].len(), RING_POINTS);
        for (j, p) in rings[0].iter().enumerate() {
            assert!(p.minus(placed(&a, j)).norm() < 1e-9);
        }
        for (j, p) in rings[20].iter().enumerate() {
            assert!(p.minus(placed(&b, j)).norm() < 1e-9);
        }
        assert!(
            rings
                .iter()
                .flatten()
                .all(|p| p.x.is_finite() && p.y.is_finite() && p.z.is_finite())
        );
        let short = knot_at(Vec3::new(0.0, 0.3, 0.0), n, square(1.0));
        assert_eq!(
            leg_rings(None, &a, &short, None).len(),
            3,
            "at least 2 steps"
        );
    }

    #[test]
    fn smooth_the_surface_bends_smoothly_through_a_station() {
        let n = Vec3::new(0.0, 1.0, 0.0);
        let a = knot_at(Vec3::ZERO, n, square(1.0));
        let b = knot_at(Vec3::new(0.0, 10.0, 0.0), n, square(2.0));
        let c = knot_at(Vec3::new(0.0, 20.0, 0.0), n, square(4.0));
        let ab = leg_rings(None, &a, &b, Some(&c));
        let bc = leg_rings(Some(&a), &b, &c, None);
        let m = ab.len() - 1;
        let before = ab[m][0].z - ab[m - 1][0].z;
        let after = bc[1][0].z - bc[0][0].z;
        assert!(
            (before - after).abs() <= 0.10 * before.abs().max(after.abs()),
            "slope jumps at the station: {before} then {after}"
        );
    }

    #[test]
    fn smooth_a_crawl_between_chambers_stays_between_its_end_rings() {
        // A 20 m crawl of radius 1 between two 20 m chambers 1 m beyond each end: the steep
        // chamber walls must not fold the crawl through its own centreline.
        let n = Vec3::new(0.0, 1.0, 0.0);
        let chamber_a = knot_at(Vec3::new(0.0, -1.0, 0.0), n, circle(20.0, 64));
        let a = knot_at(Vec3::ZERO, n, circle(1.0, 64));
        let b = knot_at(Vec3::new(0.0, 20.0, 0.0), n, circle(1.0, 64));
        let chamber_b = knot_at(Vec3::new(0.0, 21.0, 0.0), n, circle(20.0, 64));
        let rings = leg_rings(Some(&chamber_a), &a, &b, Some(&chamber_b));
        for (i, r) in rings.iter().enumerate() {
            for (j, p) in r.iter().enumerate() {
                let (ea, eb) = (placed(&a, j), placed(&b, j));
                for (v, va, vb) in [(p.x, ea.x, eb.x), (p.z, ea.z, eb.z)] {
                    assert!(
                        v >= va.min(vb) - 1e-9 && v <= va.max(vb) + 1e-9,
                        "ring {i} point {j} leaves its stations' range: {v} not in [{va}, {vb}]"
                    );
                }
            }
        }
        let ys: Vec<f64> = rings.iter().map(|r| r[0].y).collect();
        assert!(
            ys.windows(2).all(|w| w[1] > w[0]),
            "the centreline runs forward: {ys:?}"
        );
    }

    #[test]
    fn smooth_a_flat_leg_between_a_drop_and_a_climb_does_not_sag() {
        // Pitfall's D2-D5: a 19.2 m plumb drop, 7.9 m nearly flat (0.41 m down), a 7.3 m plumb
        // climb. A Catmull-Rom centreline swings below both ends of the flat leg.
        let e = Vec3::new(1.0, 0.0, 0.0);
        let d2 = knot_at(Vec3::new(0.0, 0.0, 19.2), e, square(1.0));
        let d3 = knot_at(Vec3::ZERO, e, square(1.0));
        let d4 = knot_at(Vec3::new(7.9, 0.0, -0.41), e, square(1.0));
        let d5 = knot_at(Vec3::new(7.9, 0.0, 6.89), e, square(1.0));
        let rings = leg_rings(Some(&d2), &d3, &d4, Some(&d5));
        let floor = d3.at.z.min(d4.at.z);
        for (i, r) in rings.iter().enumerate() {
            let z = r.iter().map(|p| p.z).sum::<f64>() / r.len() as f64;
            assert!(
                z >= floor - 1e-9,
                "ring {i} centre sags to {z:.3}, below the lower end {floor}"
            );
        }
    }

    #[test]
    fn smooth_a_shaft_does_not_spin() {
        let down = Vec3::new(0.0, 0.0, -1.0);
        let a = knot_at(Vec3::ZERO, down, square(1.0));
        let b = knot_at(Vec3::new(0.0, 0.0, -10.0), down, square(1.5));
        let c = knot_at(Vec3::new(0.0, 0.0, -20.0), down, square(1.0));
        for rings in [
            leg_rings(None, &a, &b, Some(&c)),
            leg_rings(Some(&a), &b, &c, None),
        ] {
            for r in &rings {
                assert!(r[0].y > 0.5, "point 0 stays north: {:?}", r[0]);
            }
        }
    }
}
