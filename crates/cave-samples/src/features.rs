//! What a section looks like (its character) and the strokes that show it.

use crate::Stroke;
use crate::shape::{Rng, below, bounds, floor_ceiling_at};

/// The look of a passage at a station, from its proportions and a seeded draw.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Character {
    /// Much taller than wide.
    Canyon,
    /// Much wider than tall.
    LowWide,
    /// Anything else.
    Plain,
}

/// The character of a wall outline: canyon when taller than twice its width, low and wide when wider
/// than three times its height.
pub fn character(wall: &[[f64; 2]]) -> Character {
    let b = bounds(wall);
    let (w, h) = (b[2] - b[0], b[3] - b[1]);
    if h > 2.0 * w {
        Character::Canyon
    } else if w > 3.0 * h {
        Character::LowWide
    } else {
        Character::Plain
    }
}

fn open(kind: &str, points: Vec<[f64; 2]>) -> Stroke {
    Stroke {
        kind: kind.into(),
        points,
        closed: false,
    }
}

fn area(kind: &str, mut points: Vec<[f64; 2]>) -> Option<Stroke> {
    // repeated neighbours (a vertex that sits on the line) would be dropped when stored
    points.dedup();
    while points.len() > 1 && points.first() == points.last() {
        points.pop();
    }
    let n = points.len();
    let twice: f64 = (0..n)
        .map(|i| {
            let (a, b) = (points[i], points[(i + 1) % n]);
            a[0] * b[1] - b[0] * a[1]
        })
        .sum();
    (n >= 3 && twice.abs() / 2.0 > 1e-6).then(|| Stroke {
        kind: kind.into(),
        points,
        closed: true,
    })
}

/// The intervals of the line at height `y` that lie inside the closed polygon, left to right.
fn runs_at(poly: &[[f64; 2]], y: f64) -> Vec<(f64, f64)> {
    let mut xs = Vec::new();
    let n = poly.len();
    for i in 0..n {
        let (a, b) = (poly[i], poly[(i + 1) % n]);
        if (a[1] <= y && b[1] > y) || (b[1] <= y && a[1] > y) {
            let t = (y - a[1]) / (b[1] - a[1]);
            xs.push(a[0] + t * (b[0] - a[0]));
        }
    }
    xs.sort_by(f64::total_cmp);
    xs.as_chunks::<2>().0.iter().map(|c| (c[0], c[1])).collect()
}

/// The vertical intervals at `x` inside the polygon, bottom to top.
fn vruns_at(poly: &[[f64; 2]], x: f64) -> Vec<(f64, f64)> {
    let swapped: Vec<[f64; 2]> = poly.iter().map(|p| [p[1], p[0]]).collect();
    runs_at(&swapped, x)
}

fn widest(runs: &[(f64, f64)]) -> Option<(f64, f64)> {
    runs.iter()
        .copied()
        .max_by(|a, b| (a.1 - a.0).total_cmp(&(b.1 - b.0)))
}

/// A ledge sticking out of the left (`side < 0`) or right wall at height `y`.
fn ledge(wall: &[[f64; 2]], y: f64, side: f64, rng: &mut Rng) -> Option<Stroke> {
    let runs = runs_at(wall, y);
    let (lo, hi) = if side < 0.0 {
        *runs.first()?
    } else {
        *runs.last()?
    };
    let width = hi - lo;
    let reach = (width * rng.range(0.18, 0.32)).min(0.8 * width);
    let x0 = if side < 0.0 { lo } else { hi };
    let dir = if side < 0.0 { 1.0 } else { -1.0 };
    let drop = width * 0.04;
    Some(open(
        "ledge",
        vec![
            [x0, y],
            [x0 + dir * reach * 0.6, y - drop],
            [x0 + dir * reach, y - drop * 1.5],
        ],
    ))
}

/// Every feature stroke for a section whose wall is `wall` (the wall itself not included).
pub fn features(wall: &[[f64; 2]], rng: &mut Rng) -> Vec<Stroke> {
    let b = bounds(wall);
    let (floor, ceiling, h) = (b[1], b[3], b[3] - b[1]);
    let mut out = Vec::new();
    match character(wall) {
        Character::Canyon => {
            for (k, t) in [0.3, 0.55, 0.8].iter().enumerate() {
                let side = if k % 2 == 0 { -1.0 } else { 1.0 };
                out.extend(ledge(wall, floor + h * t, side, rng));
            }
        }
        Character::LowWide => {
            // breakdown: blocks heaped on the floor, debris between
            let level = floor + h * rng.range(0.25, 0.4);
            for r in below(wall, level) {
                out.extend(area("fill-blocks", r));
            }
            if rng.chance(0.5) {
                for r in below(wall, floor + h * 0.12) {
                    out.extend(area("fill-debris", r));
                }
            }
        }
        Character::Plain => {
            let n = if rng.chance(0.5) { 1 } else { 2 };
            for k in 0..n {
                let side = if k == 0 { -1.0 } else { 1.0 };
                out.extend(ledge(wall, floor + h * rng.range(0.25, 0.6), side, rng));
            }
        }
    }
    // water: a pool in a low floor, or now and then anywhere
    let wet = -floor < 0.6 || rng.chance(0.2);
    if wet && !out.iter().any(|s| s.kind.starts_with("fill-")) {
        let level = floor + h * rng.range(0.08, 0.2);
        for run in below(wall, level) {
            let (first, last) = (run[0], run[run.len() - 1]);
            if let Some(pool) = area("fill-water", run) {
                out.push(pool);
                out.push(open("flowline", vec![first, last]));
            }
        }
    } else if rng.chance(0.33) && !out.iter().any(|s| s.kind.starts_with("fill-")) {
        let kind = if rng.chance(0.5) {
            "fill-sand"
        } else {
            "fill-clay"
        };
        let level = floor + h * rng.range(0.06, 0.12);
        for r in below(wall, level) {
            out.extend(area(kind, r));
        }
    }
    // formations, now and then
    if rng.chance(0.3) {
        for _ in 0..rng.range(1.0, 4.0) as usize {
            let x = b[0] + (b[2] - b[0]) * rng.range(0.25, 0.75);
            if let Some((f0, c0)) = floor_ceiling_at(wall, x) {
                let runs = vruns_at(wall, x);
                let mid = (f0 + c0) / 2.0;
                let pick = runs
                    .iter()
                    .copied()
                    .find(|r| r.0 <= mid && mid <= r.1)
                    .or_else(|| widest(&runs));
                let Some((f, c)) = pick else { continue };
                let len = ((c - f) * rng.range(0.08, 0.18)).min(0.4 * (c - f));
                out.push(open("sym-stalactite", vec![[x, c], [x, c - len]]));
                if rng.chance(0.5) {
                    out.push(open("sym-stalagmite", vec![[x, f], [x, f + len * 0.8]]));
                }
            }
        }
        let dy = ceiling - h * 0.08;
        if let Some((lo, hi)) = widest(&runs_at(wall, dy)) {
            let inset = (hi - lo) * 0.15;
            out.push(open("dripline", vec![[lo + inset, dy], [hi - inset, dy]]));
        }
        // the longest stretch of the wall's own contour on the left, nudged into the passage
        let ok = |p: &[f64; 2]| p[0] < 0.0 && p[1] > floor + h * 0.05 && p[1] < floor + h * 0.6;
        let (mut best, mut cur): (Vec<[f64; 2]>, Vec<[f64; 2]>) = (Vec::new(), Vec::new());
        for p in wall {
            if ok(p) {
                cur.push(*p);
            } else {
                if cur.len() > best.len() {
                    best = std::mem::take(&mut cur);
                }
                cur.clear();
            }
        }
        if cur.len() > best.len() {
            best = cur;
        }
        if best.len() >= 2 {
            let nudged = best
                .iter()
                .map(|p| {
                    let d = p[0].hypot(p[1]);
                    let s = (0.1 * d).min(0.05);
                    [p[0] - p[0] / d * s, p[1] - p[1] / d * s]
                })
                .collect();
            out.push(open("flowstone", nudged));
        }
    }
    out
}
