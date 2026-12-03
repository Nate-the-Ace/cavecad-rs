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

/// A curvy closed wall through every vertex of `outline` (angle order, closed, the station inside):
/// three points between each pair of vertices, pushed away from the station by a seeded bulge.
pub fn wall(outline: &[[f64; 2]], rng: &mut Rng) -> Vec<[f64; 2]> {
    let n = outline.len();
    let mut out = Vec::with_capacity(n * 4);
    for i in 0..n {
        let a = outline[i];
        let b = outline[(i + 1) % n];
        out.push(a);
        let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
        let len = (dx * dx + dy * dy).sqrt();
        if len < 1e-9 {
            continue;
        }
        // the edge's normal that points away from the station (the origin)
        let (mut nx, mut ny) = (dy / len, -dx / len);
        let mid = [(a[0] + b[0]) / 2.0, (a[1] + b[1]) / 2.0];
        if nx * mid[0] + ny * mid[1] < 0.0 {
            nx = -nx;
            ny = -ny;
        }
        let amp = rng.range(0.08, 0.22) * len;
        let phase = rng.range(0.0, std::f64::consts::TAU);
        for t in [0.25, 0.5, 0.75] {
            let bulge = amp * (std::f64::consts::PI * t).sin();
            let wobble = 0.03 * len * (phase + t * 9.0).sin().abs();
            let push = bulge + wobble;
            out.push([a[0] + dx * t + nx * push, a[1] + dy * t + ny * push]);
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

/// The part of the closed polygon below height `level` (Sutherland-Hodgman against one line).
pub fn below(poly: &[[f64; 2]], level: f64) -> Vec<[f64; 2]> {
    let mut out = Vec::new();
    let n = poly.len();
    for i in 0..n {
        let (a, b) = (poly[i], poly[(i + 1) % n]);
        let (ina, inb) = (a[1] <= level, b[1] <= level);
        if ina {
            out.push(a);
        }
        if ina != inb {
            let t = (level - a[1]) / (b[1] - a[1]);
            out.push([a[0] + t * (b[0] - a[0]), level]);
        }
    }
    out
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
        assert_eq!(bounds(&low), [-1.0, -1.0, 1.0, 0.0]);
    }
}
