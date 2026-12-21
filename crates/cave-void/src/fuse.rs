//! Clip depth into a sparse grid (a truncated signed-distance fusion). Each reading is a camera position and the point
//! it saw, in survey coordinates. Along the ray: lattice points within the band of the reading get the distance to it
//! (positive beyond it), points between the camera and the band are void, and points behind the band are rock out to
//! the survey wall along that ray (at most [`BEHIND_M`]) — that is what lets measured rock cut back an oversized
//! passage; readings nearer than [`MIN_RANGE_M`] are skipped. Weights: `(σ(2 m) / σ(d))²` capped at 1, times 1 for a card-placed clip, [`COMPASS_WEIGHT`] for a compass one.

use crate::grid::{CHUNK, ChunkKey, Lattice};
use crate::survey::SurveyField;
use cave_depth::{Source as DepthSource, sigma};
use cave_survey::Vec3;
use std::collections::BTreeMap;

/// A compass-placed clip's weight against a card-placed one's.
pub const COMPASS_WEIGHT: f64 = 1.0 / 3.0;
/// How far behind a reading rock is marked at most, metres: in practice it stops at the survey wall (so no sealed pocket
/// of survey void is left behind a measured wall); this only bounds the walk where the survey says nothing.
pub const BEHIND_M: f64 = 8.0;
/// Readings nearer the camera than this are the caver (a hand, the station card), not the cave, metres.
pub const MIN_RANGE_M: f64 = 0.5;
/// Free-space and behind marks weigh this share of a reading's weight.
const SPACE_SHARE: f64 = 0.5;

/// One depth reading placed in survey coordinates.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Reading {
    /// The camera's position.
    pub camera: Vec3,
    /// The point it saw.
    pub point: Vec3,
    /// Measured by LiDAR (false: estimated depth).
    pub lidar: bool,
    /// The clip was placed by compass, not by cards.
    pub compass: bool,
}

const N: usize = (CHUNK * CHUNK * CHUNK) as usize;

/// One chunk of fused clip data: weighted distance sum, total weight and compass weight per owned lattice point.
#[derive(Clone)]
struct Cells {
    dw: Vec<f32>,
    w: Vec<f32>,
    wc: Vec<f32>,
}

/// The fused clip grid.
#[derive(Clone)]
pub struct ClipGrid {
    lat: Lattice,
    chunks: BTreeMap<ChunkKey, Cells>,
    /// Chunks where a reading itself landed (a measured wall), not only void or rock marks.
    hits: std::collections::BTreeSet<ChunkKey>,
}

fn index_in(i: [i64; 3]) -> (ChunkKey, usize) {
    let k = ChunkKey::of_index(i);
    let o = k.origin();
    let (x, y, z) = (
        (i[0] - o[0]) as usize,
        (i[1] - o[1]) as usize,
        (i[2] - o[2]) as usize,
    );
    (k, (z * CHUNK as usize + y) * CHUNK as usize + x)
}

impl ClipGrid {
    /// An empty grid on lattice `lat`.
    pub fn new(lat: Lattice) -> Self {
        ClipGrid {
            lat,
            chunks: BTreeMap::new(),
            hits: std::collections::BTreeSet::new(),
        }
    }

    fn add(&mut self, i: [i64; 3], d: f64, w: f64, compass: bool) {
        let (k, at) = index_in(i);
        let c = self.chunks.entry(k).or_insert_with(|| Cells {
            dw: vec![0.0; N],
            w: vec![0.0; N],
            wc: vec![0.0; N],
        });
        c.dw[at] += (d * w) as f32;
        c.w[at] += w as f32;
        if compass {
            c.wc[at] += w as f32;
        }
    }

    /// Fuses `readings`, in order, using `survey` to know where rock behind a reading stops.
    pub fn fuse(&mut self, readings: &[Reading], survey: &SurveyField) {
        let band = self.lat.band();
        let step = self.lat.cell;
        for r in readings {
            let ray = Vec3 {
                x: r.point.x - r.camera.x,
                y: r.point.y - r.camera.y,
                z: r.point.z - r.camera.z,
            };
            let dist = (ray.x * ray.x + ray.y * ray.y + ray.z * ray.z).sqrt();
            if dist < MIN_RANGE_M {
                continue; // the caver, not the cave
            }
            let dir = Vec3 {
                x: ray.x / dist,
                y: ray.y / dist,
                z: ray.z / dist,
            };
            let src = if r.lidar {
                DepthSource::Lidar
            } else {
                DepthSource::Estimated
            };
            let w = ((sigma(src, 2.0) / sigma(src, dist)).powi(2)).min(1.0)
                * if r.compass { COMPASS_WEIGHT } else { 1.0 };
            let mut seen = std::collections::BTreeSet::new();
            let mut s = 0.0;
            while s <= dist + band + BEHIND_M {
                let p = Vec3 {
                    x: r.camera.x + dir.x * s,
                    y: r.camera.y + dir.y * s,
                    z: r.camera.z + dir.z * s,
                };
                s += step * 0.5;
                let i = self.lat.floor(Vec3 {
                    x: p.x + step * 0.5,
                    y: p.y + step * 0.5,
                    z: p.z + step * 0.5,
                });
                if !seen.insert(i) {
                    continue;
                }
                let q = self.lat.point(i);
                let along = (q.x - r.camera.x) * dir.x
                    + (q.y - r.camera.y) * dir.y
                    + (q.z - r.camera.z) * dir.z;
                let d = along - dist; // below zero: in front of the reading (void side)
                if d.abs() <= band {
                    self.add(i, d, w, r.compass);
                    self.hits.insert(ChunkKey::of_index(i));
                } else if d < -band {
                    self.add(i, -band, w * SPACE_SHARE, r.compass);
                } else {
                    if d > band + BEHIND_M || survey.sample(q).d >= 0.0 {
                        break; // the survey already says rock here, or far enough
                    }
                    self.add(i, band, w * SPACE_SHARE, r.compass);
                }
            }
        }
    }

    /// At lattice point `i`: (weighted mean distance, total weight, compass share of the weight), or None when unseen.
    pub fn at(&self, i: [i64; 3]) -> Option<(f64, f64, f64)> {
        let (k, at) = index_in(i);
        let c = self.chunks.get(&k)?;
        let w = c.w[at] as f64;
        (w > 0.0).then(|| (c.dw[at] as f64 / w, w, c.wc[at] as f64 / w))
    }

    /// The chunks that hold clip data, sorted.
    pub fn chunks(&self) -> Vec<ChunkKey> {
        self.chunks.keys().copied().collect()
    }

    /// The chunks where readings landed (measured walls), sorted: where fine cells are worth their cost.
    pub fn hit_chunks(&self) -> Vec<ChunkKey> {
        self.hits.iter().copied().collect()
    }

    /// A stable fingerprint of the clip data in chunks `lo`..=`hi` (inclusive on every axis).
    pub fn hash_range(&self, lo: [i64; 3], hi: [i64; 3], h: &mut u64) {
        for (key, c) in self
            .chunks
            .range(ChunkKey([lo[0], i64::MIN, i64::MIN])..=ChunkKey([hi[0], i64::MAX, i64::MAX]))
        {
            if (1..3).any(|ax| key.0[ax] < lo[ax] || key.0[ax] > hi[ax]) {
                continue;
            }
            for x in key.0 {
                *h = (*h ^ x as u64).wrapping_mul(0x100000001b3);
            }
            for v in c.dw.iter().chain(&c.w).chain(&c.wc) {
                *h = (*h ^ v.to_bits() as u64).wrapping_mul(0x100000001b3);
            }
        }
    }

    /// A stable fingerprint of the chunks within one chunk of `k` (clip data near a chunk changes its surface).
    pub fn hash_near(&self, k: ChunkKey, h: &mut u64) {
        for (key, c) in self.chunks.range(
            ChunkKey([k.0[0] - 1, i64::MIN, i64::MIN])..=ChunkKey([k.0[0] + 1, i64::MAX, i64::MAX]),
        ) {
            if (key.0[1] - k.0[1]).abs() > 1 || (key.0[2] - k.0[2]).abs() > 1 {
                continue;
            }
            for x in key.0 {
                *h = (*h ^ x as u64).wrapping_mul(0x100000001b3);
            }
            for v in c.dw.iter().chain(&c.w).chain(&c.wc) {
                *h = (*h ^ v.to_bits() as u64).wrapping_mul(0x100000001b3);
            }
        }
    }

    /// A fingerprint of the whole grid (tests).
    pub fn fingerprint(&self) -> u64 {
        let mut h = 0xcbf29ce484222325u64;
        for k in self.chunks.keys() {
            self.hash_near(*k, &mut h);
        }
        h
    }
}

/// Readings from a clip's depth file, placed in survey coordinates by `rigid` (the same placement the 3D view uses for
/// its point cloud): every `every`-th frame inside `span` (seconds), every `stride`-th pixel, thinned by `seed`.
pub fn readings_of(
    file: &cave_depth::DepthFile,
    rigid: &cave_depth::cards::Rigid,
    span: (f64, f64),
    every: usize,
    stride: usize,
    seed: u64,
    compass: bool,
) -> Vec<Reading> {
    use cave_depth::cards::capture_to_survey;
    let lidar = file.header.source == DepthSource::Lidar;
    let mut out = Vec::new();
    for i in (0..file.len()).step_by(every.max(1)) {
        let t = file.time_of(i);
        if t < span.0 || t > span.1 {
            continue;
        }
        let Some(cam) = file.position(i) else {
            continue;
        };
        let camera = rigid.apply(capture_to_survey(cam));
        let Ok(pts) = file.cloud_between(t - 1e-6, t + 1e-6, 1, stride, 1.0, seed) else {
            continue;
        };
        for (p, _) in pts {
            out.push(Reading {
                camera,
                point: rigid.apply(capture_to_survey(p)),
                lidar,
                compass,
            });
        }
    }
    out
}
