# Sketch-Informed Passage Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers-extended-cc:subagent-driven-development (recommended) or superpowers-extended-cc:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** A new `LoftMode::Smooth` passage surface: drawn section walls replace the station ring where a station has one, and the surface eases between stations on Catmull-Rom curves, exact at every station ring.

**Architecture:** `cave-mesh` gets `src/smooth.rs` (ring resampling to 64 points, knots, spline loft with parallel-transported frames) and a `Smooth` branch in `build.rs`'s leg loop. `cave-scene` collects each station's newest closed `wall` sketch (sampled from its fit spline, in the frame it was drawn in) into `MeshInput.section_walls`, and `passage_mesh` takes the loft mode. `cave-wasm` and the web 3D panel default to Smooth with a "Measured tube" switch.

**Tech Stack:** Rust (workspace crates `cave-mesh`, `cave-scene`, `cave-doc`, `cave-samples`, `cave-wasm`), Svelte 5 + TypeScript (`apps/web`).

**Spec:** `docs/superpowers/specs/2026-12-03-sketch-informed-passage-design.md`

**User decisions (already made):**
- "Sketch replaces ring" at a sketched station; measured points stay a check (notes).
- "interpolate between stations to form a smooth transitioning mesh. stations that don't have a section, you'll interpolate to the LRUD ring".
- "New loft mode, default on" with a "Measured tube" toggle.
- Approach "A: resample + spline loft".
- Sections 1–3 of the design approved as presented.

**Commits:** every commit message below ends with a blank line and `Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>`.

**Toolchain for every command below:** `export PATH=/opt/homebrew/opt/rustup/bin:$PATH` first. Format only touched crates (`cargo fmt -p <crate>`), never the whole workspace.

---

## File map

| File | Change | Responsibility |
|---|---|---|
| `crates/cave-mesh/src/smooth.rs` | create | Ring resampling, `SectionWall`, `Knot`, miss check, spline loft of one leg |
| `crates/cave-mesh/src/build.rs` | modify | `LoftMode::Smooth`, `MeshInput.section_walls`, `Mesh.notes`, run neighbours, Smooth branch |
| `crates/cave-mesh/src/lib.rs` | modify | `mod smooth;` + re-exports |
| `crates/cave-mesh/tests/golden.rs` | modify | new `MeshInput` field |
| `crates/cave-doc/src/entity.rs` | modify | `Entity::stamp(field)` (newest sketch wins) |
| `crates/cave-scene/src/walls3d.rs` | create | `section_walls`: drawn walls ready for the mesh, plus notes |
| `crates/cave-scene/src/section.rs` | modify | `section_frames` (all frames in one ring build), `label` made `pub(crate)`, new `MeshInput` field |
| `crates/cave-scene/src/mesh.rs` | modify | `passage_mesh(..., loft)`; walls + notes; tests |
| `crates/cave-scene/src/lib.rs` | modify | `mod walls3d;`, re-export `LoftMode`, `section_walls` |
| `crates/cave-samples/tests/passage.rs` | create | Pitfall / Plumbline / Stairstep with sample sections, perf guard |
| `crates/cave-wasm/src/lib.rs` | modify | `passage_mesh(..., measured)`, `notes` getter |
| `apps/web/src/lib/engine.ts` | modify | `passageMesh(..., measured)`, `notes` |
| `apps/web/src/components/Viewport3D.svelte` | modify | "Measured tube" checkbox, notes to the log |
| `docs/CODE-INDEX.md` | regenerate | index |

---

### Task 1: Ring resampling and the station knot (`smooth.rs`, part 1)

**Goal:** `resample`, `SectionWall`, `Knot`, `knot`, `faces`, `worst_miss` in a new `cave-mesh` module, unit-tested.

**Files:**
- Create: `crates/cave-mesh/src/smooth.rs`
- Modify: `crates/cave-mesh/src/lib.rs`

**Acceptance Criteria:**
- [ ] A 2 × 2 m square resamples to 64 points, point 0 at `[0, 1]`, counter-clockwise, perimeter within 1 % of 8 m.
- [ ] A clockwise input comes back counter-clockwise; fewer than 3 distinct points, zero area or a NaN gives `None`.
- [ ] A C-shaped (overhanging) ring keeps stroke order: consecutive resampled points are never farther apart than one arc step.
- [ ] `knot` uses the drawn wall when it resamples, else the measured points; a wall drawn in another frame lands in the knot's frame by world position.
- [ ] `faces` accepts a leg within 30° of the wall's normal (either way) and refuses one at 90°.
- [ ] `worst_miss` is `None` for a wall through the ticks and ≈1.0 for a wall 1 m outside a 1 m tick.

**Verify:** `cargo test -p cave-mesh smooth` → all `smooth::tests::*` pass.

**Steps:**

- [ ] **Step 1: Create the module with tests first.** Write `crates/cave-mesh/src/smooth.rs`:

```rust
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
        let miss = if a[1] >= 0.0 { a[0].abs() } else { a[0].hypot(a[1]) };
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
                let i = cum.partition_point(|&c| c <= s).saturating_sub(1).min(n - 1);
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
        assert!(dist(r[0], [0.0, 1.0]) < 1e-9, "point 0 is straight up: {:?}", r[0]);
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
        assert!(resample(&[[0.0, 0.0], [1.0, 0.0], [2.0, 0.0]]).is_none(), "no area");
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
            assert!(dist(r[i], r[(i + 1) % r.len()]) <= step + 1e-9, "jump at {i}");
        }
        assert!(dist(r[0], [0.0, 0.2]) < 1e-9, "first met straight up is the slot floor");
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
            west >= -3.0 - 1e-9 && west < -2.5,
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
        assert!(faces(&wall, Vec3::new(0.4, 1.0, 0.0)), "about 22 degrees off");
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
```

- [ ] **Step 2: Register the module.** In `crates/cave-mesh/src/lib.rs` add `mod smooth;` after `mod frame;` and the re-export:

```rust
pub use smooth::{Knot, RING_POINTS, SectionWall, faces, knot, resample, worst_miss};
```

- [ ] **Step 3: Run.** `cargo test -p cave-mesh smooth` → 6 passed. Fix any failure in the code, not the test, unless the test's arithmetic is wrong (then say so in the commit message).

- [ ] **Step 4: Lint and commit.**

```bash
cargo fmt -p cave-mesh && cargo clippy -p cave-mesh --all-targets -- -D warnings
git add crates/cave-mesh/src/smooth.rs crates/cave-mesh/src/lib.rs
git commit -m "cave-mesh: rings resampled to 64 points, drawn walls as station knots"
```

---

### Task 2: Spline loft of one leg (`smooth.rs`, part 2)

**Goal:** `leg_rings(prev, a, b, next)` returns the rings along a leg: centripetal Catmull-Rom centreline and offsets, rotation-minimising frames that land exactly on each station's frame.

**Files:**
- Modify: `crates/cave-mesh/src/smooth.rs`
- Modify: `crates/cave-mesh/src/lib.rs` (re-export `leg_rings`)

**Acceptance Criteria:**
- [ ] First ring equals `a`'s ring placed in `a`'s frame and last ring equals `b`'s, within 1e-9 m.
- [ ] Ring count per leg is `clamp(ceil(len / 0.5), 2, 40) + 1`.
- [ ] Straight 3-station run with point-0 heights 1, 2, 4: the one-step slope just before the middle station and just after it agree within 5 % (straight strips would differ by 100 %).
- [ ] Vertical run: point 0 of every ring is on the north side (no spin).
- [ ] No NaN in any ring, also with no neighbours.

**Verify:** `cargo test -p cave-mesh smooth` → all pass.

**Steps:**

- [ ] **Step 1: Add the tests** to `smooth::tests`:

```rust
    fn knot_at(at: Vec3, dir: Vec3, ring: Vec<[f64; 2]>) -> Knot {
        Knot {
            at,
            frame: frame_at(dir).unwrap(),
            ring: resample(&ring).unwrap(),
            drawn: false,
        }
    }

    fn placed(k: &Knot, j: usize) -> Vec3 {
        k.at
            .plus(scale(k.frame.right, k.ring[j][0]))
            .plus(scale(k.frame.up, k.ring[j][1]))
    }

    #[test]
    fn smooth_a_leg_starts_and_ends_exactly_on_its_station_rings() {
        let n = Vec3::new(0.0, 1.0, 0.0);
        let a = knot_at(Vec3::ZERO, n, square(1.0));
        let b = knot_at(Vec3::new(0.0, 10.0, 0.0), n, circle(2.0, 12));
        let rings = leg_rings(None, &a, &b, None);
        assert_eq!(rings.len(), 21, "10 m at 0.5 m");
        for j in 0..RING_POINTS {
            assert!(rings[0][j].minus(placed(&a, j)).norm() < 1e-9);
            assert!(rings[20][j].minus(placed(&b, j)).norm() < 1e-9);
        }
        assert!(rings.iter().flatten().all(|p| p.x.is_finite() && p.y.is_finite() && p.z.is_finite()));
        let short = knot_at(Vec3::new(0.0, 0.3, 0.0), n, square(1.0));
        assert_eq!(leg_rings(None, &a, &short, None).len(), 3, "at least 2 steps");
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
            (before - after).abs() <= 0.05 * before.abs().max(after.abs()),
            "slope jumps at the station: {before} then {after}"
        );
    }

    #[test]
    fn smooth_a_shaft_does_not_spin() {
        let down = Vec3::new(0.0, 0.0, -1.0);
        let a = knot_at(Vec3::ZERO, down, square(1.0));
        let b = knot_at(Vec3::new(0.0, 0.0, -10.0), down, square(1.5));
        let c = knot_at(Vec3::new(0.0, 0.0, -20.0), down, square(1.0));
        for rings in [leg_rings(None, &a, &b, Some(&c)), leg_rings(Some(&a), &b, &c, None)] {
            for r in &rings {
                assert!(r[0].y > 0.5, "point 0 stays north: {:?}", r[0]);
            }
        }
    }
```

- [ ] **Step 2: Run, expect a compile failure** (`leg_rings` not found): `cargo test -p cave-mesh smooth`.

- [ ] **Step 3: Implement** in `smooth.rs` (above `#[cfg(test)]`):

```rust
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

/// Frames along the centreline `c`: `fa` at the start, carried by rotation-minimising (double
/// reflection) transport, with the twist left over at the end spread evenly so the last frame is
/// exactly `fb`.
fn transported(c: &[Vec3], fa: &Frame, fb: &Frame) -> Vec<Frame> {
    let m = c.len() - 1;
    let tangent = |i: usize| -> Vec3 {
        if i == 0 {
            fa.forward
        } else if i == m {
            fb.forward
        } else {
            normalize(c[i + 1].minus(c[i - 1])).unwrap_or(fa.forward)
        }
    };
    let mut rights = vec![fa.right];
    for i in 0..m {
        let r = rights[i];
        let (t0, t1) = (tangent(i), tangent(i + 1));
        let v1 = c[i + 1].minus(c[i]);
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
        rights.push(if c2 < 1e-18 {
            rl
        } else {
            rl.minus(scale(v2, 2.0 * dot(v2, rl) / c2))
        });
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
            let t = tangent(i);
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
/// ends, a mirrored ghost stands in. Exact at `a` and `b`; smooth through them when the
/// neighbouring legs are built with the same neighbours.
pub fn leg_rings(prev: Option<&Knot>, a: &Knot, b: &Knot, next: Option<&Knot>) -> Vec<Vec<Vec3>> {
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
                let c = bg(pos, k, t);
                Vec3::new(c[0], c[1], c[2])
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
                        _ => bg([r0[j], a.ring[j], b.ring[j], r3[j]], k, ts[i]),
                    };
                    centre[i]
                        .plus(scale(frames[i].right, o[0]))
                        .plus(scale(frames[i].up, o[1]))
                })
                .collect()
        })
        .collect()
}
```

Add `leg_rings` to the `pub use smooth::{...}` line in `lib.rs`.

- [ ] **Step 4: Run.** `cargo test -p cave-mesh smooth` → 9 passed.

- [ ] **Step 5: Lint and commit.**

```bash
cargo fmt -p cave-mesh && cargo clippy -p cave-mesh --all-targets -- -D warnings
git add crates/cave-mesh/src/smooth.rs crates/cave-mesh/src/lib.rs
git commit -m "cave-mesh: smooth loft of a leg (centripetal Catmull-Rom, transported frames)"
```

---

### Task 3: `LoftMode::Smooth` in the mesh build

**Goal:** `build` draws the smooth surface for `LoftMode::Smooth`, using `MeshInput.section_walls`, run neighbours, the junction facing rule, and miss notes in `Mesh.notes`.

**Files:**
- Modify: `crates/cave-mesh/src/build.rs`
- Modify: `crates/cave-mesh/tests/golden.rs`
- Modify: `crates/cave-scene/src/mesh.rs`, `crates/cave-scene/src/section.rs` (add `section_walls: &HashMap::new()` to their `MeshInput` so the workspace builds; real walls come in Task 4)

**Acceptance Criteria:**
- [ ] `Full` and `Nearest` output and every existing `cave-mesh` test unchanged; `notes` empty for them.
- [ ] A plain LRUD tube in `Smooth` builds triangles, no NaN, bounds finite.
- [ ] T junction with a drawn r = 3 m wall at A2 facing north: the north–south legs' rings at A2 reach ~3 m; the east leg's ring at A2 stays within 1.5 m.
- [ ] A wall 1 m outside the LRUD at a non-junction station gives exactly one note naming the station; a wall through the ticks gives none.
- [ ] A zero-length leg in `Smooth` does not panic.

**Verify:** `cargo test -p cave-mesh && cargo test -p cave-scene` → all pass.

**Steps:**

- [ ] **Step 1: Types.** In `build.rs`:
  - Add the variant to `LoftMode` (after `Full`):

```rust
    /// The drawn section wall where a station has one, else its measured ring, every ring resampled
    /// to the same points and carried smoothly between stations (see `smooth`). Draws between
    /// measurements on purpose.
    Smooth,
```

  - Add to `MeshInput` (after `fill_gaps`):

```rust
    /// Drawn section walls by station, used by [`LoftMode::Smooth`] only.
    pub section_walls: &'a HashMap<Id, SectionWall>,
```

  - Add to `Mesh` (after `bounds`):

```rust
    /// Things a caver should check, in words (a drawn wall that misses its measurements).
    pub notes: Vec<String>,
```

  - Imports: `use crate::smooth::{self, SectionWall};` and add `dot` to the `crate::frame::{...}` import.
  - Change the Full arm of the existing `match input.loft` to `LoftMode::Full | LoftMode::Smooth => loft_full(...)` with the comment `// Smooth legs are drawn above and never reach here.`

- [ ] **Step 2: Fix every `MeshInput { ... }`.** Add `section_walls: &HashMap::new(),` (import `std::collections::HashMap` where missing) in: `build.rs` test helper `mesh_with`, `crates/cave-mesh/tests/golden.rs`, `crates/cave-scene/src/mesh.rs`, `crates/cave-scene/src/section.rs` (`leg_rings`). Run `cargo test -p cave-mesh -p cave-scene` → all existing tests pass.

- [ ] **Step 3: Write the failing tests** in `build.rs` `mod tests`:

```rust
    use crate::frame::frame_at;
    use crate::smooth::SectionWall;
    use cave_doc::{Field, Kind};

    fn walls_mesh(json: &str, walls: &[(&str, SectionWall)]) -> Mesh {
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
        let section_walls: HashMap<Id, SectionWall> =
            walls.iter().map(|(l, w)| (by_label(l), w.clone())).collect();
        build(&MeshInput {
            stations: &stations,
            legs: &r.legs,
            splays: &ex.splays,
            first_arrival_lruds: &ex.first_arrival_lruds,
            start_lruds: &ex.start_lruds,
            station_trip: &ex.station_trip,
            color: ColorMode::Trip,
            loft: LoftMode::Smooth,
            fill_gaps: false,
            section_walls: &section_walls,
        })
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
        assert!(mesh_with(TUBE, ColorMode::Trip, LoftMode::Full, false).notes.is_empty());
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
        assert!(!r.is_empty() && r.iter().all(|d| (d - 2.0).abs() < 0.02), "ring at A2 is the drawn wall");
        assert_eq!(wide.notes.len(), 1, "{:?}", wide.notes);
        assert!(wide.notes[0].starts_with("A2:"));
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
        let facing = v
            .iter()
            .filter(|p| (p.y - 10.0).abs() < 1e-9)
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
    fn smooth_a_zero_length_leg_does_not_panic() {
        let text = r#"{"unit":"m","name":"z","trips":[{"name":"z","startLrud":{"left":1,"right":1,"up":1,"down":1}}],"shots":[
            {"from":"A1","to":"A2","distance":0,"azimuth":0,"inclination":0,"left":1,"right":1,"up":1,"down":1},
            {"from":"A2","to":"A3","distance":10,"azimuth":0,"inclination":0,"left":1,"right":1,"up":1,"down":1}]}"#;
        let m = walls_mesh(text, &[]);
        assert!(m.positions.iter().all(|v| v.is_finite()));
    }
```

Run `cargo test -p cave-mesh smooth_` → the Smooth tests fail (no surface yet: `triangles() > 0` fails).

- [ ] **Step 4: Implement the Smooth branch.** In `build_with_rings`, after `ring_for` is defined and before `for leg in input.legs`, add:

```rust
    // The next station along a run from `s`, coming from `other`: its only other ordinary leg.
    // None at a junction or a dead end, where the run ends.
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
        ways.all(|m| m == n).then_some(n)
    };
    // The direction `s`'s ring faces on its leg toward `other`: its own passage direction, or at a
    // junction that leg's (the same rule the leg loop uses).
    let dir_toward = |s: Id, other: Id| -> Option<Vec3> {
        let leg_dir = || {
            let l = legs_at.get(&s)?.iter().find(|l| {
                l.kind == LegKind::New && (l.from == other || l.to == other)
            })?;
            normalize(input.stations.get(&l.to)?.minus(*input.stations.get(&l.from)?))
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
    let mut notes: Vec<String> = Vec::new();
    let mut checked: HashSet<Id> = HashSet::new();
    // A station's knot on a leg heading `along`: its frame turned to face along the leg, so every
    // ring of the leg winds the same way.
    let mut knot_of = |s: Id,
                       at: Vec3,
                       dir: Vec3,
                       along: Vec3,
                       measured: &[RingPoint],
                       inferred: bool,
                       notes: &mut Vec<String>|
     -> Option<smooth::Knot> {
        let dir = if dot(dir, along) < 0.0 {
            Vec3::ZERO.minus(dir)
        } else {
            dir
        };
        let frame = frame_at(dir)?;
        let junction = branches(s);
        let wall = input
            .section_walls
            .get(&s)
            .filter(|w| !junction || smooth::faces(w, dir));
        let k = smooth::knot(at, frame, measured, wall)?;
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
```

Inside the leg loop, right after the `sink(&LegRings { ... });` call and before `if ring_a.len() >= 3 && ...`, add:

```rust
        if input.loft == LoftMode::Smooth {
            let (mut col_a, mut col_b) = (color_at(leg.from, a), color_at(leg.to, b));
            if inf_a || inf_b {
                (col_a, col_b) = (tint(col_a), tint(col_b));
            }
            let ka = knot_of(leg.from, a, dir_a, along, &ring_a, inf_a, &mut notes);
            let kb = knot_of(leg.to, b, dir_b, along, &ring_b, inf_b, &mut notes);
            let (Some(ka), Some(kb)) = (ka, kb) else {
                continue;
            };
            let mut side = |s: Id, other: Id| -> Option<smooth::Knot> {
                let n = run_neighbour(s, other)?;
                let at = *input.stations.get(&n)?;
                let dir = dir_toward(n, s)?;
                let (ring, inferred) = ring_for(n, at, dir);
                knot_of(n, at, dir, along, &ring, inferred, &mut notes)
            };
            let prev = side(leg.from, leg.to);
            let next = side(leg.to, leg.from);
            let rings = smooth::leg_rings(prev.as_ref(), &ka, &kb, next.as_ref());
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
```

If the borrow checker refuses `side` (it captures `ring_for`, `knot_of` and `notes` mutably), replace the closure with two inline blocks computing `prev` and `next` in turn, same body. After the loop, before `mesh.filled = ...`, add `mesh.notes = notes;`.

- [ ] **Step 5: Run.** `cargo test -p cave-mesh` → all pass (old and new). `cargo test -p cave-scene` → all pass.

- [ ] **Step 6: Lint and commit.**

```bash
cargo fmt -p cave-mesh -p cave-scene && cargo clippy -p cave-mesh -p cave-scene --all-targets -- -D warnings
git add crates/cave-mesh crates/cave-scene/src/mesh.rs crates/cave-scene/src/section.rs
git commit -m "cave-mesh: LoftMode::Smooth draws drawn walls and smooth runs, with miss notes"
```

---

### Task 4: Drawn walls from the document (`cave-scene`)

**Goal:** `section_walls(doc, use_adjustment, filter)` turns each station's newest closed `wall` sketch into a `SectionWall` (with notes), and `passage_mesh` takes the loft mode and feeds them in.

**Files:**
- Modify: `crates/cave-doc/src/entity.rs` (`Entity::stamp`)
- Create: `crates/cave-scene/src/walls3d.rs`
- Modify: `crates/cave-scene/src/section.rs` (`section_frames`, `label` → `pub(crate)`)
- Modify: `crates/cave-scene/src/mesh.rs`, `crates/cave-scene/src/lib.rs`
- Modify: `crates/cave-wasm/src/lib.rs` (pass `LoftMode::Full` for now so it builds; Task 6 changes it)

**Acceptance Criteria:**
- [ ] `Entity::stamp(field)` returns the stamp of the edit that last set that field, `None` if never set.
- [ ] A closed `wall` sketch at A2 of a straight tube shapes the Smooth mesh at A2; an open one, or a `ledge`, does not.
- [ ] Two closed walls on one station: the later-drawn one is used and a note says how many there are.
- [ ] A wall filed under a hidden trip is not used.
- [ ] `passage_mesh(..., LoftMode::Full)` gives the same buffers as before.

**Verify:** `cargo test -p cave-doc && cargo test -p cave-scene` → all pass.

**Steps:**

- [ ] **Step 1: `Entity::stamp`.** In `crates/cave-doc/src/entity.rs`, in `impl Entity` after `path`:

```rust
    /// Stamp of the edit that last set the field, or `None` if it was never set.
    pub fn stamp(&self, f: Field) -> Option<Stamp> {
        self.fields.get(&f).map(|l| l.stamp)
    }
```

(Import `Stamp` from `crate::clock` if `entity.rs` does not already.) Add a test in the same file's tests, or in `crates/cave-doc/tests` if `entity.rs` has none: create an entity, set a text field twice in two edits, assert the second stamp `>` the first and an unset field gives `None`. Follow the setup the crate's existing tests use for `doc.edit`.

- [ ] **Step 2: `section_frames`.** In `section.rs`, make `fn label` `pub(crate) fn label`, and add after `section_frame`:

```rust
/// [`section_frame`] for every station at once, from one build of the rings: the frame each
/// station's section is drawn in.
pub(crate) fn section_frames(doc: &Document, use_adjustment: bool) -> HashMap<Id, Frame> {
    let rings = leg_rings(doc, use_adjustment, false, &ViewFilter::default());
    let mut out: HashMap<Id, Frame> = HashMap::new();
    // The same choice as `pick`: the first leg arriving at a station, else the first leaving it.
    for r in &rings {
        if let Some(f) = frame_at(r.dir_b) {
            out.entry(r.to).or_insert(f);
        }
    }
    for r in &rings {
        if let Some(f) = frame_at(r.dir_a) {
            out.entry(r.from).or_insert(f);
        }
    }
    out
}
```

Import `cave_mesh::Frame` alongside the existing `frame_at` import.

- [ ] **Step 3: Create `crates/cave-scene/src/walls3d.rs`:**

```rust
//! The walls drawn on cross sections, ready to shape the 3D passage (`LoftMode::Smooth`).

use crate::ViewFilter;
use crate::section::{label, section_frames, sketches_by_station};
use cave_doc::{Document, Field, Stamp};
use cave_id::Id;
use cave_mesh::{SectionWall, resample};
use std::collections::HashMap;

/// Largest gap between samples of a drawn wall, metres.
const SAMPLE: f64 = 0.05;

fn stamp(doc: &Document, id: &str) -> Option<Stamp> {
    doc.entity(id.parse().ok()?)?.stamp(Field::FeaturePath)
}

/// Each station's drawn wall (its newest closed `wall` sketch the filter leaves visible), sampled
/// along the same curve the sheet draws and carried in the plane it was drawn in, plus notes for a
/// caver to check (several walls on one section, a wall too small to use).
pub fn section_walls(
    doc: &Document,
    use_adjustment: bool,
    filter: &ViewFilter,
) -> (HashMap<Id, SectionWall>, Vec<String>) {
    let frames = section_frames(doc, use_adjustment);
    let mut walls = HashMap::new();
    let mut notes = Vec::new();
    for (station, sketches) in sketches_by_station(doc, filter) {
        let drawn: Vec<_> = sketches
            .into_iter()
            .filter(|s| s.kind == "wall" && s.closed)
            .collect();
        let Some(frame) = frames.get(&station) else {
            continue;
        };
        let name = label(doc, station);
        if drawn.len() > 1 {
            notes.push(format!(
                "{name}: {} closed walls are drawn on this section; the newest shapes the passage",
                drawn.len()
            ));
        }
        let Some(newest) = drawn.into_iter().max_by_key(|s| stamp(doc, &s.id)) else {
            continue;
        };
        let pts = &newest.points;
        let longest = (0..pts.len())
            .map(|i| {
                let (a, b) = (pts[i], pts[(i + 1) % pts.len()]);
                (b[0] - a[0]).hypot(b[1] - a[1])
            })
            .fold(0.0, f64::max);
        let per = ((longest / SAMPLE).ceil() as usize).clamp(4, 200);
        let points = cave_geom::spline::smooth(pts, true, per);
        if resample(&points).is_none() {
            notes.push(format!(
                "{name}: the drawn wall is too small to shape the passage; the measured walls are used"
            ));
            continue;
        }
        walls.insert(
            station,
            SectionWall {
                label: name,
                across: frame.right,
                up: frame.up,
                points,
            },
        );
    }
    (walls, notes)
}
```

In `lib.rs`: add `mod walls3d;`, change `pub use mesh::{ColorMode, Mesh, passage_mesh};` to `pub use mesh::{ColorMode, LoftMode, Mesh, passage_mesh};` and add `pub use walls3d::section_walls;`.

- [ ] **Step 4: `passage_mesh` takes the mode.** In `mesh.rs` change the import to `pub use cave_mesh::{ColorMode, LoftMode, Mesh};` / `use cave_mesh::{MeshInput, build};`, add a `loft: LoftMode` last parameter (doc line: "`loft` is how rings are joined: `Smooth` uses the drawn section walls"), and replace the body's build call:

```rust
    let (walls, mut notes) = if loft == LoftMode::Smooth {
        crate::section_walls(doc, use_adjustment, filter)
    } else {
        Default::default()
    };
    let mut mesh = build(&MeshInput {
        stations: &s.positions,
        legs: &legs,
        splays: &splays,
        first_arrival_lruds: &s.ex.first_arrival_lruds,
        start_lruds: &s.ex.start_lruds,
        station_trip: &s.ex.station_trip,
        color,
        loft,
        fill_gaps,
        section_walls: &walls,
    });
    notes.append(&mut mesh.notes);
    mesh.notes = notes;
    mesh
```

Update the existing test call to `passage_mesh(&doc, true, ColorMode::Trip, false, &all, LoftMode::Full)` and the wasm call in `crates/cave-wasm/src/lib.rs` to pass `cave_scene::LoftMode::Full` (temporary; Task 6).

- [ ] **Step 5: Tests** in `mesh.rs` `mod tests`:

```rust
    use cave_doc::{Document, Field, Kind};
    use cave_id::{Id, SeqIds};

    const TUBE: &str = r#"{"unit":"m","name":"m","trips":[{"name":"m","startLrud":{"left":1,"right":1,"up":1,"down":1}}],"shots":[
        {"from":"A1","to":"A2","distance":10,"azimuth":0,"inclination":0,"left":1,"right":1,"up":1,"down":1},
        {"from":"A2","to":"A3","distance":10,"azimuth":0,"inclination":0,"left":1,"right":1,"up":1,"down":1}]}"#;

    fn station(doc: &Document, label: &str) -> Id {
        doc.ids_of(Kind::Station)
            .into_iter()
            .find(|&id| doc.entity(id).unwrap().text(Field::StationLabel) == label)
            .unwrap()
    }

    fn draw(doc: &mut Document, kind: &str, r: f64, closed: bool, trip: Option<Id>, seq: u64) {
        let at = station(doc, "A2");
        let pts: Vec<[f64; 2]> = (0..12)
            .map(|i| {
                let a = std::f64::consts::TAU * i as f64 / 12.0;
                [r * a.cos(), r * a.sin()]
            })
            .collect();
        let (_, a) =
            cave_draw::section_sketch(doc, &mut SeqIds::new(seq), kind, at, &pts, None, trip)
                .unwrap();
        doc.edit(cave_draw::with_closed(a, closed).unwrap()).unwrap();
    }

    /// Farthest mesh vertex from A2 in A2's section plane (y = 10).
    fn reach_at_a2(doc: &Document, filter: &ViewFilter) -> f64 {
        let m = passage_mesh(doc, false, ColorMode::Trip, false, filter, LoftMode::Smooth);
        m.positions
            .chunks(3)
            .filter(|c| (c[1] - 10.0).abs() < 1e-9)
            .map(|c| c[0].hypot(c[2]))
            .fold(0.0, f64::max)
    }

    fn tube() -> Document {
        cave_fixture::from_shot_list(TUBE, ActorId(1)).unwrap()
    }

    #[test]
    fn smooth_only_a_closed_wall_shapes_the_passage() {
        let all = ViewFilter::default();
        let plain = reach_at_a2(&tube(), &all);
        assert!(plain <= 1.0 + 1e-9);
        for (kind, closed) in [("wall", false), ("ledge", true)] {
            let mut d = tube();
            draw(&mut d, kind, 1.6, closed, None, 7);
            assert!((reach_at_a2(&d, &all) - plain).abs() < 1e-9, "{kind} closed={closed}");
        }
        let mut d = tube();
        draw(&mut d, "wall", 1.6, true, None, 7);
        assert!(reach_at_a2(&d, &all) > 1.5);
    }

    #[test]
    fn smooth_the_newest_of_two_walls_wins_with_a_note() {
        let all = ViewFilter::default();
        let mut d = tube();
        draw(&mut d, "wall", 1.0, true, None, 7);
        draw(&mut d, "wall", 1.4, true, None, 8);
        assert!((reach_at_a2(&d, &all) - 1.4).abs() < 0.02);
        let m = passage_mesh(&d, false, ColorMode::Trip, false, &all, LoftMode::Smooth);
        assert!(m.notes.iter().any(|n| n.starts_with("A2: 2 closed walls")), "{:?}", m.notes);
    }

    #[test]
    fn smooth_a_wall_of_a_hidden_trip_is_not_used() {
        let mut d = tube();
        let sketch_trip = Id::from_u128(77);
        draw(&mut d, "wall", 1.6, true, Some(sketch_trip), 7);
        let hidden = ViewFilter {
            hidden_trips: [sketch_trip.to_string()].into(),
            ..ViewFilter::default()
        };
        assert!(reach_at_a2(&d, &hidden) <= 1.0 + 1e-9);
        assert!(reach_at_a2(&d, &ViewFilter::default()) > 1.5);
    }
```

Add `cave-draw` to `cave-scene`'s `[dev-dependencies]` only if it is not already a dependency (it is used by `section.rs`, so it should be). If `section_sketch` refuses a trip id with no trip entity, instead create a second trip in the fixture JSON and file the sketch under that trip's id (`section_trip` of a station on it).

- [ ] **Step 6: Run.** `cargo test -p cave-doc -p cave-scene -p cave-mesh` → all pass. `cargo build -p cave-wasm` succeeds.

- [ ] **Step 7: Lint and commit.**

```bash
cargo fmt -p cave-doc -p cave-scene -p cave-wasm && cargo clippy -p cave-doc -p cave-scene -p cave-wasm --all-targets -- -D warnings
git add crates/cave-doc crates/cave-scene crates/cave-wasm/src/lib.rs
git commit -m "cave-scene: drawn section walls feed the smooth passage (newest wins, trip filter)"
```

---

### Task 5: The test caves with sample sections

**Goal:** Prove the smooth passage on Pitfall (exact through every drawn wall, no notes), Plumbline Pit and Stairstep (finite), and guard the build time.

**Files:**
- Create: `crates/cave-samples/tests/passage.rs`

**Acceptance Criteria:**
- [ ] Pitfall with sample sections: Smooth mesh has triangles, no notes, more than 20 drawn walls; every mesh vertex lying in a sketched station's section plane (within 1e-7 m, within 30 m of it) is within 1 mm of that station's drawn wall; at least 60 % of sketched stations have ≥ 64 such vertices (junctions are not traced).
- [ ] Plumbline Pit and Stairstep with sample sections: Smooth mesh positions all finite, bounds finite, triangles > 0.
- [ ] Release build: Pitfall Smooth mesh in under 50 ms (best of 5).

**Verify:** `cargo test -p cave-samples --test passage && cargo test --release -p cave-samples --test passage` → all pass.

**Steps:**

- [ ] **Step 1: Write `crates/cave-samples/tests/passage.rs`:**

```rust
//! The smooth passage on the test caves, shaped by their sample section walls.

use cave_doc::{ActorId, Document};
use cave_id::SeqIds;
use cave_samples::sample_sections;
use cave_scene::{
    ColorMode, LoftMode, ViewFilter, map_sections, passage_mesh, section_frame, section_walls,
};

fn with_samples(name: &str) -> Document {
    let path = format!(
        "{}/../cave-survey/tests/golden/{name}.json",
        env!("CARGO_MANIFEST_DIR")
    );
    let mut doc =
        cave_fixture::from_shot_list(&std::fs::read_to_string(path).unwrap(), ActorId(1)).unwrap();
    let actions = sample_sections(&doc, &mut SeqIds::new(99), 1);
    doc.edit(actions).unwrap();
    doc
}

fn smooth(doc: &Document) -> cave_scene::Mesh {
    passage_mesh(doc, true, ColorMode::Trip, false, &ViewFilter::default(), LoftMode::Smooth)
}

fn to_segment(p: [f64; 2], a: [f64; 2], b: [f64; 2]) -> f64 {
    let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
    let len2 = dx * dx + dy * dy;
    let t = if len2 > 0.0 {
        (((p[0] - a[0]) * dx + (p[1] - a[1]) * dy) / len2).clamp(0.0, 1.0)
    } else {
        0.0
    };
    (p[0] - a[0] - t * dx).hypot(p[1] - a[1] - t * dy)
}

#[test]
fn pitfall_passage_runs_exactly_through_every_drawn_wall() {
    let doc = with_samples("PitfallCave");
    let f = ViewFilter::default();
    let mesh = smooth(&doc);
    assert!(mesh.triangles() > 0);
    assert!(mesh.notes.is_empty(), "{:?}", mesh.notes);
    let (walls, _) = section_walls(&doc, true, &f);
    assert!(walls.len() > 20, "{} walls", walls.len());
    let verts: Vec<[f64; 3]> = mesh.positions.chunks(3).map(|c| [c[0], c[1], c[2]]).collect();
    let dot = |a: [f64; 3], b: [f64; 3]| a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
    let (mut sketched, mut traced) = (0, 0);
    for ms in map_sections(&doc, true, &f) {
        let id: cave_id::Id = ms.id.parse().unwrap();
        let Some(wall) = walls.get(&id) else { continue };
        let (right, up) = section_frame(&doc, true, id).unwrap();
        let forward = [
            up[1] * right[2] - up[2] * right[1],
            up[2] * right[0] - up[0] * right[2],
            up[0] * right[1] - up[1] * right[0],
        ];
        sketched += 1;
        let mut on_plane = 0;
        for v in &verts {
            let d = [v[0] - ms.at[0], v[1] - ms.at[1], v[2] - ms.at[2]];
            if dot(d, forward).abs() > 1e-7 || dot(d, d) > 900.0 {
                continue;
            }
            on_plane += 1;
            let p = [dot(d, right), dot(d, up)];
            let w = &wall.points;
            let miss = (0..w.len())
                .map(|i| to_segment(p, w[i], w[(i + 1) % w.len()]))
                .fold(f64::INFINITY, f64::min);
            assert!(miss < 1e-3, "{}: vertex {miss} m off the drawn wall", ms.label);
        }
        if on_plane >= 64 {
            traced += 1;
        }
    }
    // Junction stations are sketched but their rings stand along each leg, not in the section
    // plane, so they are not traced; most Pitfall stations are not junctions.
    assert!(traced * 5 >= sketched * 3, "{traced} of {sketched} stations traced");
}

#[test]
fn vertical_caves_build_a_finite_smooth_passage() {
    for name in ["PlumblinePit", "StairstepCave"] {
        let mesh = smooth(&with_samples(name));
        assert!(mesh.triangles() > 0, "{name}");
        assert!(mesh.positions.iter().all(|v| v.is_finite()), "{name}");
        let (lo, hi) = mesh.bounds.unwrap();
        assert!([lo.x, lo.y, lo.z, hi.x, hi.y, hi.z].iter().all(|v| v.is_finite()), "{name}");
    }
}

#[cfg(not(debug_assertions))]
#[test]
fn pitfall_smooth_passage_builds_in_under_50_ms() {
    let doc = with_samples("PitfallCave");
    let best = (0..5)
        .map(|_| {
            let t = std::time::Instant::now();
            let m = smooth(&doc);
            assert!(m.triangles() > 0);
            t.elapsed()
        })
        .min()
        .unwrap();
    assert!(best.as_millis() < 50, "{best:?}");
}
```

- [ ] **Step 2: Run debug and release.** `cargo test -p cave-samples --test passage` then `cargo test --release -p cave-samples --test passage`.
  - If the trace test fails on a few stations only, print their labels and check whether they are junctions (the mesh ring there is along a leg, not in the section plane, so no vertices should be counted; a failure means a non-junction ring is off: debug `knot_of`'s frame orientation in `build.rs`, not the test).
  - If notes are not empty, print them; a junction should never produce one (the check skips junctions).
  - If release timing fails, profile with `cargo test --release ... -- --nocapture` and the ring counts; the usual fix is caching knots per `(station, dir sign)` in `build.rs`.

- [ ] **Step 3: Lint and commit.**

```bash
cargo fmt -p cave-samples && cargo clippy -p cave-samples --all-targets -- -D warnings
git add crates/cave-samples/tests/passage.rs
git commit -m "cave-samples: smooth passage traced through Pitfall's drawn walls; vertical caves; time guard"
```

---

### Task 6: Smooth by default in the web 3D panel, with a "Measured tube" switch

**Goal:** The wasm export takes a `measured` flag and returns notes; the 3D panel draws Smooth by default, a "Measured tube" checkbox switches to Full, and notes go to the log.

**Files:**
- Modify: `crates/cave-wasm/src/lib.rs` (`PassageMesh`, `passage_mesh`)
- Modify: `apps/web/src/lib/engine.ts` (`PassageBuffers`, `passageMesh`)
- Modify: `apps/web/src/components/Viewport3D.svelte`

**Acceptance Criteria:**
- [ ] `passage_mesh(adjusted, mode, fill_gaps, filter, measured)`: `measured = false` builds `LoftMode::Smooth`, `true` builds `LoftMode::Full`; `notes` getter returns a JSON array of strings.
- [ ] `engine.passageMesh(adjusted, mode, fillGaps, filter, measured)` returns `notes: string[]`.
- [ ] Viewport3D's show list has "Measured tube" (unchecked by default) under "Fill gaps"; toggling rebuilds the passage; each note is logged as a warning under `passage`.
- [ ] `npx svelte-check` in `apps/web` reports 0 errors.
- [ ] Manual: Pitfall in `npm run dev` shows the rounder, smooth passage; ticking Measured tube shows today's tube.

**Verify:** `cargo test -p cave-wasm && (cd apps/web && npx svelte-check)` → pass, 0 errors.

**Steps:**

- [ ] **Step 1: wasm.** In `crates/cave-wasm/src/lib.rs` add `notes: Vec<String>,` to `PassageMesh`, a getter:

```rust
    /// Things to check about the drawn walls, as a JSON list of sentences.
    #[wasm_bindgen(getter)]
    pub fn notes(&self) -> String {
        serde_json::to_string(&self.notes).unwrap_or_else(|_| "[]".into())
    }
```

and change `passage_mesh`:

```rust
/// Builds the open cave's passage mesh. `mode` is `depth` or `trip`; `fill_gaps` draws a paler
/// inferred section through stations with no measurements; `measured` draws the plain measured
/// tube instead of the smooth passage shaped by the drawn section walls.
#[wasm_bindgen]
pub fn passage_mesh(
    adjusted: bool,
    mode: &str,
    fill_gaps: bool,
    filter: &str,
    measured: bool,
) -> PassageMesh {
    let filter = parse_filter(filter);
    let color = if mode == "depth" {
        cave_scene::ColorMode::Depth
    } else {
        cave_scene::ColorMode::Trip
    };
    let loft = if measured {
        cave_scene::LoftMode::Full
    } else {
        cave_scene::LoftMode::Smooth
    };
    let mesh = DOC.with(|d| {
        d.borrow()
            .as_ref()
            .map(|doc| cave_scene::passage_mesh(doc, adjusted, color, fill_gaps, &filter, loft))
            .unwrap_or_default()
    });
    let f32s = |v: &[f64]| v.iter().map(|x| *x as f32).collect::<Vec<f32>>();
    PassageMesh {
        positions: f32s(&mesh.positions),
        normals: f32s(&mesh.normals),
        colors: f32s(&mesh.colors),
        filled: mesh.filled,
        notes: mesh.notes,
    }
}
```

- [ ] **Step 2: engine.ts.** Add to `PassageBuffers`:

```ts
  /** Things to check about the drawn section walls that shape the passage. */
  notes: string[];
```

and change `passageMesh`:

```ts
  passageMesh: (adjusted: boolean, mode: 'trip' | 'depth', fillGaps: boolean, filter = '{}', measured = false): PassageBuffers => {
    const m = passage_mesh(adjusted, mode, fillGaps, filter, measured);
    const out = { positions: m.positions, normals: m.normals, colors: m.colors, filled: m.filled, notes: JSON.parse(m.notes) as string[] };
    m.free();
    return out;
  },
```

- [ ] **Step 3: Viewport3D.svelte.** Next to `let fillGaps = $state(true);` add `let measuredTube = $state(false);`. In `loadPassage` pass it and log notes:

```ts
    const buffers = engine.passageMesh(cave.adjusted, depthColor ? 'depth' : 'trip', fillGaps, wireFilter(), measuredTube);
    view?.setPassage(buffers);
    if (buffers.filled > 0) {
      engine.log('info', 'passage', `${buffers.filled} unmeasured station${buffers.filled === 1 ? '' : 's'} filled in from the nearest measurements (shown paler)`);
    }
    for (const n of buffers.notes) engine.log('warn', 'passage', n);
```

After the "Fill gaps" `<label>` add:

```svelte
          <label title="Show the plain tube between measured wall points instead of the smooth passage shaped by the drawn cross sections"><input type="checkbox" bind:checked={measuredTube} onchange={loadPassage} /> Measured tube</label>
```

Search for any other `passageMesh(` / `passage_mesh(` caller (`grep -rn "passageMesh(\|passage_mesh(" apps crates --include=*.ts --include=*.svelte --include=*.rs`) and update it.

- [ ] **Step 4: Build and check.** Run `cargo test -p cave-wasm`, then the wasm build line from `CLAUDE.md`, then `cd apps/web && npx svelte-check`. Start `npm run dev`, open Pitfall, look at the 3D view with and without Measured tube, and take a screenshot of each for the PR.

- [ ] **Step 5: Commit.**

```bash
cargo fmt -p cave-wasm && cargo clippy -p cave-wasm --all-targets -- -D warnings
git add crates/cave-wasm/src/lib.rs apps/web/src/lib/engine.ts apps/web/src/components/Viewport3D.svelte
git commit -m "web: smooth passage by default in 3D, Measured tube switch, wall notes in the log"
```

---

### Task 7: Code index and full pre-commit checks

**Goal:** Index regenerated, every hand-run check from `CLAUDE.md` green.

**Files:**
- Modify: `docs/CODE-INDEX.md` (generated)

**Acceptance Criteria:**
- [ ] `python3 tools/make_code_index.py --check` passes after regeneration.
- [ ] `cargo clippy --all-targets -- -D warnings` and `cargo test` pass for the workspace.
- [ ] `cargo fmt --check -p` for each touched crate passes.
- [ ] The `CLAUDE.md` wasm32 build line succeeds.
- [ ] `npx svelte-check` in `apps/web`: 0 errors.

**Verify:** each command above → exit 0.

**Steps:**

- [ ] **Step 1:** `python3 tools/make_code_index.py` then `python3 tools/make_code_index.py --check`.
- [ ] **Step 2:** `cargo fmt --check -p cave-mesh -p cave-scene -p cave-doc -p cave-samples -p cave-wasm`, `cargo clippy --all-targets -- -D warnings`, `cargo test`, the wasm32 build line, `(cd apps/web && npx svelte-check)`.
- [ ] **Step 3: Commit.**

```bash
git add docs/CODE-INDEX.md
git commit -m "docs: code index for the smooth passage"
```
