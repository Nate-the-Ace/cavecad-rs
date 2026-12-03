//! What a section looks like (its character) and the strokes that show it.

use crate::Stroke;
use crate::shape::{Rng, below, bounds, floor_ceiling_at, span_at};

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

fn area(kind: &str, points: Vec<[f64; 2]>) -> Option<Stroke> {
    (points.len() >= 3).then(|| Stroke {
        kind: kind.into(),
        points,
        closed: true,
    })
}

/// A ledge sticking out of the left (`side < 0`) or right wall at height `y`.
fn ledge(wall: &[[f64; 2]], y: f64, side: f64, rng: &mut Rng) -> Option<Stroke> {
    let (lo, hi) = span_at(wall, y)?;
    let width = hi - lo;
    let reach = width * rng.range(0.18, 0.32);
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
            out.extend(area(
                "fill-blocks",
                below(wall, floor + h * rng.range(0.25, 0.4)),
            ));
            if rng.chance(0.5) {
                out.extend(area("fill-debris", below(wall, floor + h * 0.12)));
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
        if let Some(pool) = area("fill-water", below(wall, level)) {
            out.push(pool);
            if let Some((lo, hi)) = span_at(wall, level) {
                out.push(open("flowline", vec![[lo, level], [hi, level]]));
            }
        }
    } else if rng.chance(0.33) && !out.iter().any(|s| s.kind.starts_with("fill-")) {
        let kind = if rng.chance(0.5) {
            "fill-sand"
        } else {
            "fill-clay"
        };
        out.extend(area(kind, below(wall, floor + h * rng.range(0.06, 0.12))));
    }
    // formations, now and then
    if rng.chance(0.3) {
        for _ in 0..rng.range(1.0, 4.0) as usize {
            let x = b[0] + (b[2] - b[0]) * rng.range(0.25, 0.75);
            if let Some((f, c)) = floor_ceiling_at(wall, x) {
                let len = (c - f) * rng.range(0.08, 0.18);
                out.push(open("sym-stalactite", vec![[x, c], [x, c - len]]));
                if rng.chance(0.5) {
                    out.push(open("sym-stalagmite", vec![[x, f], [x, f + len * 0.8]]));
                }
            }
        }
        if let Some((lo, hi)) = span_at(wall, ceiling - h * 0.08) {
            out.push(open(
                "dripline",
                vec![
                    [lo + (hi - lo) * 0.15, ceiling - h * 0.08],
                    [hi - (hi - lo) * 0.15, ceiling - h * 0.08],
                ],
            ));
        }
        let left: Vec<[f64; 2]> = {
            let mut v: Vec<[f64; 2]> = wall
                .iter()
                .filter(|p| p[0] < 0.0 && p[1] > floor + h * 0.05 && p[1] < floor + h * 0.6)
                .map(|p| [p[0] + 0.05, p[1]])
                .collect();
            v.sort_by(|a, b| b[1].total_cmp(&a[1]));
            v
        };
        if left.len() >= 2 {
            out.push(open("flowstone", left));
        }
    }
    out
}
