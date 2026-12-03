//! The smooth passage (`LoftMode::Smooth`): every station ring resampled to the same number of
//! points, a drawn section wall used where a station has one, and the surface carried between
//! stations on centripetal Catmull-Rom curves, so it passes exactly through each station ring and
//! bends smoothly through it. Unlike `Full` this mode draws between measurements on purpose.

use crate::frame::{Frame, RingPoint, cross, dot, normalize};
use cave_survey::Vec3;

/// Points in every resampled ring.
pub const RING_POINTS: usize = 64;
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
pub struct Knot {
    /// The station.
    pub at: Vec3,
    /// The ring's plane (`right`, `up`) and the direction of travel.
    pub frame: Frame,
    /// [`RING_POINTS`] offsets `[right, up]` from the station, counter-clockwise from straight up.
    pub ring: Vec<[f64; 2]>,
    /// The ring is the drawn wall, not the measured points.
    pub drawn: bool,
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

/// A closed ring resampled to [`RING_POINTS`] points evenly spaced along it, counter-clockwise,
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
/// farther one wins (the wall is at least that far).
fn measured_local(at: Vec3, frame: &Frame, measured: &[RingPoint]) -> Vec<[f64; 2]> {
    let mut pts: Vec<[f64; 2]> = measured
        .iter()
        .map(|r| {
            let d = r.p.minus(at);
            [dot(d, frame.right), dot(d, frame.up)]
        })
        .filter(|p| p[0].is_finite() && p[1].is_finite())
        .collect();
    let angle = |p: &[f64; 2]| p[1].atan2(p[0]);
    pts.sort_by(|a, b| {
        angle(a)
            .partial_cmp(&angle(b))
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    let mut out: Vec<[f64; 2]> = Vec::with_capacity(pts.len());
    for p in pts {
        if let Some(last) = out.last_mut()
            && (angle(last) - angle(&p)).abs() < 1e-9
        {
            if p[0].hypot(p[1]) > last[0].hypot(last[1]) {
                *last = p;
            }
            continue;
        }
        out.push(p);
    }
    out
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
pub fn knot(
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
pub fn faces(wall: &SectionWall, dir: Vec3) -> bool {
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
/// past `max(0.5 m, 25 % of the point's distance from the station)`; `None` when none is that far.
pub fn worst_miss(
    at: Vec3,
    frame: &Frame,
    measured: &[RingPoint],
    wall: &SectionWall,
) -> Option<f64> {
    let w = wall_local(frame, wall);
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
    }
}
