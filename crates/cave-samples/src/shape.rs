//! Pure 2D helpers for sample sections: points are `[across, up]` metres from the station.

/// A small seeded random stream (splitmix64): the same seed always gives the same numbers.
#[derive(Clone, Debug)]
pub struct Rng(u64);

impl Rng {
    /// A stream starting from `seed`.
    pub fn new(seed: u64) -> Self {
        Rng(seed)
    }
    /// The next number in `[0, 1)`.
    #[allow(clippy::should_implement_trait)]
    pub fn next(&mut self) -> f64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^= z >> 31;
        (z >> 11) as f64 / (1u64 << 53) as f64
    }
    /// A number in `[lo, hi)`.
    pub fn range(&mut self, lo: f64, hi: f64) -> f64 {
        lo + (hi - lo) * self.next()
    }
    /// True with probability `p`.
    pub fn chance(&mut self, p: f64) -> bool {
        self.next() < p
    }
}

/// FNV-1a of some text: turns a station id into a seed without using list position.
pub fn hash(text: &str) -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for b in text.bytes() {
        h ^= u64::from(b);
        h = h.wrapping_mul(0x0100_0000_01b3);
    }
    h
}

/// Twice the signed area of a closed polygon (positive when counter-clockwise).
fn shoelace(poly: &[[f64; 2]]) -> f64 {
    let n = poly.len();
    (0..n)
        .map(|i| {
            let (a, b) = (poly[i], poly[(i + 1) % n]);
            a[0] * b[1] - b[0] * a[1]
        })
        .sum()
}

/// A curvy closed wall through every vertex of `outline` (angle order, closed, the station inside):
/// three points between each pair of vertices, pushed outward by a seeded bulge. The push is capped
/// so a bulge on a concave edge can never reach the station.
pub fn wall(outline: &[[f64; 2]], rng: &mut Rng) -> Vec<[f64; 2]> {
    let n = outline.len();
    let mut out = Vec::with_capacity(n * 4);
    let flip = if shoelace(outline) < 0.0 { -1.0 } else { 1.0 };
    for i in 0..n {
        let a = outline[i];
        let b = outline[(i + 1) % n];
        out.push(a);
        let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
        let len = (dx * dx + dy * dy).sqrt();
        if len < 1e-9 {
            continue;
        }
        // outward normal from the polygon's orientation (counter-clockwise: (dy, -dx))
        let (nx, ny) = (flip * dy / len, -flip * dx / len);
        let mid = [(a[0] + b[0]) / 2.0, (a[1] + b[1]) / 2.0];
        let cap = 0.45 * mid[0].hypot(mid[1]);
        let amp = rng.range(0.08, 0.22) * len;
        let phase = rng.range(0.0, std::f64::consts::TAU);
        for t in [0.25, 0.5, 0.75] {
            let bulge = amp * (std::f64::consts::PI * t).sin();
            let wobble = 0.03 * len * (phase + t * 9.0).sin().abs();
            let (sx, sy) = (a[0] + dx * t, a[1] + dy * t);
            let push = (bulge + wobble).min(cap).min(0.45 * sx.hypot(sy));
            out.push([sx + nx * push, sy + ny * push]);
        }
    }
    out
}

/// Where a horizontal line at height `y` crosses the closed polygon: the leftmost and rightmost crossing.
pub fn span_at(poly: &[[f64; 2]], y: f64) -> Option<(f64, f64)> {
    let mut xs = Vec::new();
    let n = poly.len();
    for i in 0..n {
        let (a, b) = (poly[i], poly[(i + 1) % n]);
        if (a[1] <= y && b[1] > y) || (b[1] <= y && a[1] > y) {
            let t = (y - a[1]) / (b[1] - a[1]);
            xs.push(a[0] + t * (b[0] - a[0]));
        }
    }
    let lo = xs.iter().cloned().fold(f64::INFINITY, f64::min);
    let hi = xs.iter().cloned().fold(f64::NEG_INFINITY, f64::max);
    (xs.len() >= 2).then_some((lo, hi))
}

/// Where a vertical line at `x` crosses the closed polygon: the lowest (floor) and highest (ceiling) crossing.
pub fn floor_ceiling_at(poly: &[[f64; 2]], x: f64) -> Option<(f64, f64)> {
    let swapped: Vec<[f64; 2]> = poly.iter().map(|p| [p[1], p[0]]).collect();
    span_at(&swapped, x)
}

/// The parts of the closed polygon below height `level`: one closed polygon per connected run of the
/// boundary under the line, each shut by the straight segment along `level` between its two crossings.
pub fn below(poly: &[[f64; 2]], level: f64) -> Vec<Vec<[f64; 2]>> {
    let n = poly.len();
    let Some(start) = (0..n).find(|&i| poly[i][1] > level) else {
        return if n >= 3 {
            vec![poly.to_vec()]
        } else {
            Vec::new()
        };
    };
    let mut runs = Vec::new();
    let mut run: Vec<[f64; 2]> = Vec::new();
    for k in 0..n {
        let a = poly[(start + k) % n];
        let b = poly[(start + k + 1) % n];
        let (ina, inb) = (a[1] <= level, b[1] <= level);
        let cross = || {
            let t = (level - a[1]) / (b[1] - a[1]);
            [a[0] + t * (b[0] - a[0]), level]
        };
        match (ina, inb) {
            (false, true) => {
                run = vec![cross(), b];
            }
            (true, true) => run.push(b),
            (true, false) => {
                run.push(cross());
                runs.push(std::mem::take(&mut run));
            }
            (false, false) => {}
        }
    }
    // a run turning against the polygon is rock poking down into the line, not a pool
    let sign = shoelace(poly);
    runs.retain(|r| shoelace(r) * sign > 0.0);
    runs
}

/// The bounding box `[min_x, min_y, max_x, max_y]`.
pub fn bounds(poly: &[[f64; 2]]) -> [f64; 4] {
    poly.iter().fold(
        [
            f64::INFINITY,
            f64::INFINITY,
            f64::NEG_INFINITY,
            f64::NEG_INFINITY,
        ],
        |b, p| {
            [
                b[0].min(p[0]),
                b[1].min(p[1]),
                b[2].max(p[0]),
                b[3].max(p[1]),
            ]
        },
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    const DIAMOND: [[f64; 2]; 4] = [[3.0, 0.0], [0.0, 2.0], [-1.5, 0.0], [0.0, -1.0]];

    #[test]
    fn shape_wall_goes_through_every_measured_point() {
        let w = wall(&DIAMOND, &mut Rng::new(7));
        assert_eq!(w.len(), 16);
        for v in DIAMOND {
            assert!(w.contains(&v), "{v:?} missing");
        }
    }

    #[test]
    fn shape_wall_bulges_outward_never_inward() {
        let w = wall(&DIAMOND, &mut Rng::new(7));
        for i in 0..4 {
            let (a, b) = (DIAMOND[i], DIAMOND[(i + 1) % 4]);
            for (k, t) in [0.25, 0.5, 0.75].iter().enumerate() {
                let p = w[i * 4 + 1 + k];
                let straight = [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t];
                let r = (p[0] * p[0] + p[1] * p[1]).sqrt();
                let r0 = (straight[0] * straight[0] + straight[1] * straight[1]).sqrt();
                assert!(r >= r0 - 1e-9, "edge {i} t {t}: {r} < {r0}");
            }
        }
    }

    #[test]
    fn shape_same_seed_same_wall_other_seed_other_wall() {
        assert_eq!(
            wall(&DIAMOND, &mut Rng::new(1)),
            wall(&DIAMOND, &mut Rng::new(1))
        );
        assert_ne!(
            wall(&DIAMOND, &mut Rng::new(1)),
            wall(&DIAMOND, &mut Rng::new(2))
        );
    }

    #[test]
    fn shape_spans_and_clipping() {
        let sq = [[-1.0, -1.0], [1.0, -1.0], [1.0, 1.0], [-1.0, 1.0]];
        assert_eq!(span_at(&sq, 0.0), Some((-1.0, 1.0)));
        assert_eq!(floor_ceiling_at(&sq, 0.0), Some((-1.0, 1.0)));
        assert_eq!(span_at(&sq, 5.0), None);
        let low = below(&sq, 0.0);
        assert_eq!(low.len(), 1);
        assert_eq!(bounds(&low[0]), [-1.0, -1.0, 1.0, 0.0]);
    }

    #[test]
    fn shape_below_gives_one_polygon_per_pool() {
        // a W-shaped floor: two pits either side of a ridge that stands above the water line
        let w = [
            [-3.0, 3.0],
            [-3.0, 0.0],
            [-1.5, -1.0],
            [0.0, 0.5],
            [1.5, -1.0],
            [3.0, 0.0],
            [3.0, 3.0],
        ];
        let runs = below(&w, 0.25);
        assert_eq!(runs.len(), 2, "{runs:?}");
        for r in &runs {
            assert!(r.len() >= 3);
            assert!(r.first().unwrap()[1] == 0.25 && r.last().unwrap()[1] == 0.25);
        }
        // the two pools never overlap in x across the ridge
        let max0 = runs[0]
            .iter()
            .map(|p| p[0])
            .fold(f64::NEG_INFINITY, f64::max);
        let min1 = runs[1].iter().map(|p| p[0]).fold(f64::INFINITY, f64::min);
        assert!(max0 < min1);
    }

    #[test]
    fn shape_concave_outline_wall_stays_outside_and_finite() {
        // star-shaped about the origin with a notch, in angle order (counter-clockwise)
        let notched = [
            [4.0, 0.0],
            [3.0, 3.0],
            [0.0, 4.0],
            [-0.5, 1.0],
            [-4.0, 0.5],
            [-3.0, -3.0],
            [0.0, -4.0],
            [3.0, -3.0],
        ];
        for outline in [
            notched.to_vec(),
            notched.iter().rev().cloned().collect::<Vec<_>>(),
        ] {
            let n = outline.len();
            let w = wall(&outline, &mut Rng::new(3));
            assert_eq!(w.len(), n * 4);
            assert!(w.iter().all(|p| p[0].is_finite() && p[1].is_finite()));
            for v in &outline {
                assert!(w.contains(v));
            }
            for i in 0..n {
                let (a, b) = (outline[i], outline[(i + 1) % n]);
                for (k, t) in [0.25, 0.5, 0.75].iter().enumerate() {
                    let p = w[i * 4 + 1 + k];
                    let s = [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t];
                    assert!(p[0].hypot(p[1]) >= 0.5 * s[0].hypot(s[1]), "edge {i} t {t}");
                }
            }
        }
    }
}
