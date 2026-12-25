//! The survey side of the void: signed distance to the Smooth passage. Each leg is a run of world rings; between two
//! neighbouring rings the wall is the straight blend of the two (point for point), and a point's distance is taken in
//! that blended ring's plane. Legs combine by minimum, so junctions need nothing special.

use crate::Source;
use cave_mesh::LegTube;
use cave_survey::Vec3;

/// The most points a ring may have (the Smooth loft uses 64).
const MAX_RING: usize = 128;

/// What the survey says at a point.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sample {
    /// Signed distance to the passage wall, clamped to ± the band (below zero is void).
    pub d: f64,
    /// Where the nearest wall came from.
    pub source: Source,
    /// Index of the nearest leg in the field's list.
    pub leg: usize,
}

/// One slab: two neighbouring rings of a leg.
struct Slab {
    leg: usize,
    a: Vec<Vec3>,
    b: Vec<Vec3>,
    ca: Vec3,
    cb: Vec3,
    /// Bounding box, padded by the band.
    min: Vec3,
    max: Vec3,
    /// Farthest ring point from its ring's centre, plus the band: nothing farther from the axis is near the wall.
    reach: f64,
    /// Source at `a` and at `b`.
    sa: Source,
    sb: Source,
}

/// The Smooth passage as a signed-distance field.
pub struct SurveyField {
    legs: Vec<LegTube>,
    slabs: Vec<Slab>,
    band: f64,
}

fn add(a: Vec3, b: Vec3) -> Vec3 {
    Vec3 {
        x: a.x + b.x,
        y: a.y + b.y,
        z: a.z + b.z,
    }
}
fn sub(a: Vec3, b: Vec3) -> Vec3 {
    Vec3 {
        x: a.x - b.x,
        y: a.y - b.y,
        z: a.z - b.z,
    }
}
fn scale(a: Vec3, s: f64) -> Vec3 {
    Vec3 {
        x: a.x * s,
        y: a.y * s,
        z: a.z * s,
    }
}
fn dot(a: Vec3, b: Vec3) -> f64 {
    a.x * b.x + a.y * b.y + a.z * b.z
}
fn cross(a: Vec3, b: Vec3) -> Vec3 {
    Vec3 {
        x: a.y * b.z - a.z * b.y,
        y: a.z * b.x - a.x * b.z,
        z: a.x * b.y - a.y * b.x,
    }
}
fn centroid(r: &[Vec3]) -> Vec3 {
    scale(
        r.iter().fold(
            Vec3 {
                x: 0.0,
                y: 0.0,
                z: 0.0,
            },
            |s, p| add(s, *p),
        ),
        1.0 / r.len() as f64,
    )
}

/// Distance from `p` to the segment `a`..`b`.
fn segment_distance(p: Vec3, a: Vec3, b: Vec3) -> f64 {
    let ab = sub(b, a);
    let l2 = dot(ab, ab);
    let t = if l2 > 0.0 {
        (dot(sub(p, a), ab) / l2).clamp(0.0, 1.0)
    } else {
        0.0
    };
    let q = sub(p, add(a, scale(ab, t)));
    dot(q, q).sqrt()
}

/// Signed distance from `p` to the closed polygon `poly` (2D), negative inside.
fn polygon_distance(p: [f64; 2], poly: &[[f64; 2]]) -> f64 {
    let mut best = f64::INFINITY; // squared until the end
    let mut inside = false;
    for i in 0..poly.len() {
        let a = poly[i];
        let b = poly[(i + 1) % poly.len()];
        let (ex, ey) = (b[0] - a[0], b[1] - a[1]);
        let len2 = ex * ex + ey * ey;
        let t = if len2 > 0.0 {
            (((p[0] - a[0]) * ex + (p[1] - a[1]) * ey) / len2).clamp(0.0, 1.0)
        } else {
            0.0
        };
        let (dx, dy) = (p[0] - (a[0] + ex * t), p[1] - (a[1] + ey * t));
        best = best.min(dx * dx + dy * dy);
        if (a[1] > p[1]) != (b[1] > p[1]) && p[0] < a[0] + (p[1] - a[1]) / (b[1] - a[1]) * ex {
            inside = !inside;
        }
    }
    let best = best.sqrt();
    if inside { -best } else { best }
}

impl SurveyField {
    /// The field for these legs, distances clamped to ± `band` metres.
    pub fn new(legs: Vec<LegTube>, band: f64) -> Self {
        let mut slabs = Vec::new();
        for (li, l) in legs.iter().enumerate() {
            let n = l.rings.len();
            for k in 0..n.saturating_sub(1) {
                let (a, b) = (l.rings[k].clone(), l.rings[k + 1].clone());
                let mut min = Vec3 {
                    x: f64::INFINITY,
                    y: f64::INFINITY,
                    z: f64::INFINITY,
                };
                let mut max = Vec3 {
                    x: f64::NEG_INFINITY,
                    y: f64::NEG_INFINITY,
                    z: f64::NEG_INFINITY,
                };
                for p in a.iter().chain(b.iter()) {
                    min = Vec3 {
                        x: min.x.min(p.x),
                        y: min.y.min(p.y),
                        z: min.z.min(p.z),
                    };
                    max = Vec3 {
                        x: max.x.max(p.x),
                        y: max.y.max(p.y),
                        z: max.z.max(p.z),
                    };
                }
                let pad = Vec3 {
                    x: band,
                    y: band,
                    z: band,
                };
                let near_a = (k as f64 + 0.5) / (n - 1) as f64 <= 0.5;
                let (ca, cb) = (centroid(&a), centroid(&b));
                let r = |ring: &[Vec3], c: Vec3| {
                    ring.iter()
                        .map(|p| dot(sub(*p, c), sub(*p, c)).sqrt())
                        .fold(0.0, f64::max)
                };
                let reach = r(&a, ca).max(r(&b, cb)) + band;
                slabs.push(Slab {
                    leg: li,
                    ca,
                    cb,
                    reach,
                    a,
                    b,
                    min: sub(min, pad),
                    max: add(max, pad),
                    sa: if near_a {
                        l.source_from.into()
                    } else {
                        l.source_to.into()
                    },
                    sb: if near_a {
                        l.source_from.into()
                    } else {
                        l.source_to.into()
                    },
                });
            }
        }
        SurveyField { legs, slabs, band }
    }

    /// The legs the field was built from.
    pub fn legs(&self) -> &[LegTube] {
        &self.legs
    }

    /// The bounding box of the whole passage, padded by the band (None for no legs).
    pub fn bounds(&self) -> Option<(Vec3, Vec3)> {
        self.slabs.iter().fold(None, |acc, s| match acc {
            None => Some((s.min, s.max)),
            Some((a, b)) => Some((
                Vec3 {
                    x: a.x.min(s.min.x),
                    y: a.y.min(s.min.y),
                    z: a.z.min(s.min.z),
                },
                Vec3 {
                    x: b.x.max(s.max.x),
                    y: b.y.max(s.max.y),
                    z: b.z.max(s.max.z),
                },
            )),
        })
    }

    /// The boxes of every slab (for picking the chunks the passage touches).
    pub fn slab_boxes(&self) -> impl Iterator<Item = (Vec3, Vec3)> + '_ {
        self.slabs.iter().map(|s| (s.min, s.max))
    }

    /// A stable fingerprint of the slabs touching a box (for chunk reuse after an edit).
    pub fn hash_in(&self, min: Vec3, max: Vec3, h: &mut u64) {
        for s in &self.slabs {
            if s.max.x < min.x
                || s.min.x > max.x
                || s.max.y < min.y
                || s.min.y > max.y
                || s.max.z < min.z
                || s.min.z > max.z
            {
                continue;
            }
            for p in s.a.iter().chain(s.b.iter()) {
                for c in [p.x, p.y, p.z] {
                    *h = (*h ^ c.to_bits()).wrapping_mul(0x100000001b3);
                }
            }
            *h = (*h ^ (s.sa as u64) ^ ((s.sb as u64) << 8) ^ ((s.leg as u64) << 16))
                .wrapping_mul(0x100000001b3);
        }
    }

    /// The slabs whose padded boxes meet the box `min`..`max` (sample a chunk with [`Self::sample_near`] on these).
    pub fn near(&self, min: Vec3, max: Vec3) -> Vec<u32> {
        (0..self.slabs.len() as u32)
            .filter(|i| {
                let s = &self.slabs[*i as usize];
                let boxes = !(s.max.x < min.x
                    || s.min.x > max.x
                    || s.max.y < min.y
                    || s.min.y > max.y
                    || s.max.z < min.z
                    || s.min.z > max.z);
                let c = scale(add(min, max), 0.5);
                let half = scale(sub(max, min), 0.5);
                boxes && segment_distance(c, s.ca, s.cb) <= s.reach + dot(half, half).sqrt()
            })
            .collect()
    }

    /// The signed distance, source and leg at `p`.
    pub fn sample(&self, p: Vec3) -> Sample {
        self.sample_slabs(p, 0..self.slabs.len() as u32)
    }

    /// The same as [`Self::sample`], looking only at the slabs `near` (from [`Self::near`] for a box holding `p`).
    pub fn sample_near(&self, near: &[u32], p: Vec3) -> Sample {
        self.sample_slabs(p, near.iter().copied())
    }

    fn sample_slabs(&self, p: Vec3, slabs: impl Iterator<Item = u32>) -> Sample {
        let mut best = Sample {
            d: self.band,
            source: Source::Lrud,
            leg: 0,
        };
        let mut best_abs = f64::INFINITY;
        for si in slabs {
            let s = &self.slabs[si as usize];
            if p.x < s.min.x
                || p.x > s.max.x
                || p.y < s.min.y
                || p.y > s.max.y
                || p.z < s.min.z
                || p.z > s.max.z
            {
                continue;
            }
            let axis = sub(s.cb, s.ca);
            let len2 = dot(axis, axis);
            if len2 <= 1e-12 {
                continue;
            }
            let t = dot(sub(p, s.ca), axis) / len2;
            if !(-0.01..=1.01).contains(&t) {
                continue;
            }
            let t = t.clamp(0.0, 1.0);
            let on_axis = add(scale(s.ca, 1.0 - t), scale(s.cb, t));
            let off = sub(p, on_axis);
            if dot(off, off) > s.reach * s.reach {
                continue; // farther from the axis than any wall: rock as far as this slab knows
            }
            let at = |j: usize| add(scale(s.a[j], 1.0 - t), scale(s.b[j], t));
            let c = add(scale(s.ca, 1.0 - t), scale(s.cb, t));
            let n = scale(axis, 1.0 / len2.sqrt());
            let u0 = sub(at(0), c);
            let u0 = sub(u0, scale(n, dot(u0, n)));
            let ul = dot(u0, u0).sqrt();
            if ul <= 1e-12 {
                continue;
            }
            let u = scale(u0, 1.0 / ul);
            let w = cross(n, u);
            let to2 = |q: Vec3| {
                let r = sub(q, c);
                [dot(r, u), dot(r, w)]
            };
            let len = s.a.len().min(MAX_RING);
            let mut poly = [[0.0f64; 2]; MAX_RING]; // here, not above: most points are turned away before they need it
            for (j, slot) in poly.iter_mut().enumerate().take(len) {
                *slot = to2(at(j));
            }
            let d = polygon_distance(to2(p), &poly[..len]);
            let better = if (d < 0.0) != (best.d < 0.0) {
                d < best.d
            } else {
                d.abs() < best_abs
            };
            if better || (d < 0.0 && best.d >= 0.0) {
                best = Sample {
                    d,
                    source: if t < 0.5 { s.sa } else { s.sb },
                    leg: s.leg,
                };
                best_abs = d.abs();
            }
        }
        best.d = best.d.clamp(-self.band, self.band);
        best
    }
}
