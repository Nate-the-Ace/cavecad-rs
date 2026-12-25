//! Clip depth into a sparse grid, keeping two kinds of evidence apart (Nathan, 2026-12-20: the earlier single blended
//! value made the wall jitter where clips and survey met). Each reading is a camera position and the point it saw, in
//! survey coordinates. Along its ray:
//! - **surface evidence**: lattice points within the band of the reading get the signed distance to it (positive beyond
//!   it), weighted; after fusing, [`ClipGrid::finish`] smooths it over each point's 3×3×3 neighbours, since LiDAR noise
//!   (σ about 3 cm) is close to the cell size;
//! - **space votes**: points between the camera and the band vote void; points behind the band vote rock, out to the
//!   survey wall along that ray (at most [`BEHIND_M`]), which lets measured rock cut back an oversized passage. Votes
//!   decide inside or outside only (see `join`), never a distance.
//!
//! Readings nearer than [`MIN_RANGE_M`] are skipped. Weights: `(σ(2 m) / σ(d))²` capped at 1, times 1 for a card-placed
//! clip, [`COMPASS_WEIGHT`] for a compass one.

use crate::crew::{Crew, gather};
use crate::grid::{CHUNK, ChunkKey, Lattice};
use crate::survey::SurveyField;
use cave_depth::{Source as DepthSource, sigma};
use cave_survey::Vec3;
use std::collections::{BTreeMap, BTreeSet};

/// A compass-placed clip's weight against a card-placed one's.
pub const COMPASS_WEIGHT: f64 = 1.0 / 3.0;
/// How far behind a reading rock is marked at most, metres: in practice it stops at the survey wall (so no sealed pocket
/// of survey void is left behind a measured wall); this only bounds the walk where the survey says nothing.
pub const BEHIND_M: f64 = 8.0;
/// Readings nearer the camera than this are the caver (a hand, the station card), not the cave, metres.
pub const MIN_RANGE_M: f64 = 0.5;
/// A void or rock vote weighs this share of a reading's weight.
const SPACE_SHARE: f64 = 0.5;
/// Smoothed surface weight is the 3×3×3 sum divided by this (about the cells a wall crosses in a neighbourhood).
const SMOOTH_SPREAD: f64 = 9.0;
/// Smoothed votes are the 3×3×3 sum divided by this: the neighbourhood's mean vote, so a lone stray vote among empty
/// neighbours falls below the join's threshold.
const VOTE_SPREAD: f64 = 27.0;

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

/// What the clips say at one lattice point.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ClipSample {
    /// Smoothed signed distance to a measured wall and its weight, where a reading landed nearby.
    pub surface: Option<(f64, f64)>,
    /// Weight of the votes for void (seen through).
    pub void_w: f64,
    /// Weight of the votes for rock (behind a measured wall).
    pub rock_w: f64,
    /// Share of all the clip weight here that came from compass-placed clips.
    pub compass: f64,
}

const N: usize = (CHUNK * CHUNK * CHUNK) as usize;

/// One chunk of fused clip data, per owned lattice point.
#[derive(Clone)]
struct Cells {
    /// Surface evidence: weighted distance sum and weight.
    sw: Vec<f32>,
    ws: Vec<f32>,
    /// Votes.
    wv: Vec<f32>,
    wr: Vec<f32>,
    /// Compass part of all the weight.
    wc: Vec<f32>,
    /// Smoothed surface evidence (filled by `finish`; empty before, or where there is none).
    bsw: Vec<f32>,
    bws: Vec<f32>,
    bwv: Vec<f32>,
    bwr: Vec<f32>,
}

/// The fused clip grid.
#[derive(Clone)]
pub struct ClipGrid {
    lat: Lattice,
    chunks: BTreeMap<ChunkKey, Cells>,
    /// Chunks where a reading itself landed (a measured wall), not only votes.
    hits: BTreeSet<ChunkKey>,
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

enum Mark {
    /// Distance to the reading.
    Surface(f64),
    /// The same, already multiplied by its weight.
    Weighted(f32),
    Void,
    Rock,
}

/// Follows each of `readings`' rays, in order, and hands every mark it makes to `put` (point, mark, weight, compass).
fn trace(
    lat: Lattice,
    readings: &[Reading],
    survey: &SurveyField,
    put: &mut dyn FnMut([i64; 3], Mark, f64, bool),
) {
    let band = lat.band();
    let step = lat.cell;
    // only the survey slabs near these rays (out to the farthest a rock vote may reach) are ever asked
    let reach = band + BEHIND_M;
    let (mut lo, mut hi) = (
        Vec3 {
            x: f64::INFINITY,
            y: f64::INFINITY,
            z: f64::INFINITY,
        },
        Vec3 {
            x: f64::NEG_INFINITY,
            y: f64::NEG_INFINITY,
            z: f64::NEG_INFINITY,
        },
    );
    for r in readings {
        for p in [r.camera, r.point] {
            lo = Vec3 {
                x: lo.x.min(p.x),
                y: lo.y.min(p.y),
                z: lo.z.min(p.z),
            };
            hi = Vec3 {
                x: hi.x.max(p.x),
                y: hi.y.max(p.y),
                z: hi.z.max(p.z),
            };
        }
    }
    let near = if readings.is_empty() {
        Vec::new()
    } else {
        survey.near(
            Vec3 {
                x: lo.x - reach,
                y: lo.y - reach,
                z: lo.z - reach,
            },
            Vec3 {
                x: hi.x + reach,
                y: hi.y + reach,
                z: hi.z + reach,
            },
        )
    };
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
        let mut seen = BTreeSet::new();
        let mut s = 0.0;
        while s <= dist + band + BEHIND_M {
            let p = Vec3 {
                x: r.camera.x + dir.x * s,
                y: r.camera.y + dir.y * s,
                z: r.camera.z + dir.z * s,
            };
            s += step * 0.5;
            let i = lat.nearest(p);
            if !seen.insert(i) {
                continue;
            }
            let q = lat.point(i);
            let along = (q.x - r.camera.x) * dir.x
                + (q.y - r.camera.y) * dir.y
                + (q.z - r.camera.z) * dir.z;
            let d = along - dist; // below zero: in front of the reading (void side)
            if d.abs() <= band {
                put(i, Mark::Surface(d), w, r.compass);
            } else if d < -band {
                put(i, Mark::Void, w * SPACE_SHARE, r.compass);
            } else {
                if d > band + BEHIND_M || survey.sample_near(&near, q).d >= 0.0 {
                    break; // the survey already says rock here, or far enough
                }
                put(i, Mark::Rock, w * SPACE_SHARE, r.compass);
            }
        }
    }
}

impl ClipGrid {
    /// An empty grid on lattice `lat`.
    pub fn new(lat: Lattice) -> Self {
        ClipGrid {
            lat,
            chunks: BTreeMap::new(),
            hits: BTreeSet::new(),
        }
    }

    fn add(&mut self, i: [i64; 3], mark: Mark, w: f64, compass: bool) {
        let (k, at) = index_in(i);
        let c = self.chunks.entry(k).or_insert_with(|| Cells {
            sw: vec![0.0; N],
            ws: vec![0.0; N],
            wv: vec![0.0; N],
            wr: vec![0.0; N],
            wc: vec![0.0; N],
            bsw: Vec::new(),
            bws: Vec::new(),
            bwv: Vec::new(),
            bwr: Vec::new(),
        });
        match mark {
            Mark::Surface(_) | Mark::Weighted(_) => {
                c.sw[at] += match mark {
                    Mark::Surface(d) => (d * w) as f32,
                    Mark::Weighted(dw) => dw,
                    _ => 0.0,
                };
                c.ws[at] += w as f32;
                self.hits.insert(k);
            }
            Mark::Void => c.wv[at] += w as f32,
            Mark::Rock => c.wr[at] += w as f32,
        }
        if compass {
            c.wc[at] += w as f32;
        }
    }

    /// Fuses `readings`, in order, using `survey` to know where rock behind a reading stops. Call [`Self::finish`] after
    /// the last clip.
    pub fn fuse(&mut self, readings: &[Reading], survey: &SurveyField) {
        trace(self.lat, readings, survey, &mut |i, mark, w, compass| {
            self.add(i, mark, w, compass)
        });
    }

    /// The same as fusing each of `batches` in turn, the rays followed by `crew` at once and their marks added in order.
    pub(crate) fn fuse_with(
        &mut self,
        batches: &[&[Reading]],
        survey: &SurveyField,
        crew: &dyn Crew,
    ) {
        if crew.hands() <= 1 || batches.len() <= 1 {
            for b in batches {
                self.fuse(b, survey);
            }
            return;
        }
        let lat = self.lat;
        let marks = gather(crew, batches.len(), |n| {
            let mut out: Vec<([i32; 3], Mark, f32, bool)> = Vec::new();
            trace(lat, batches[n], survey, &mut |i, mark, w, compass| {
                // held as it will be added (weighted, single precision), so the sums are the same to the last bit
                let mark = match mark {
                    Mark::Surface(d) => Mark::Weighted((d * w) as f32),
                    m => m,
                };
                out.push((i.map(|x| x as i32), mark, w as f32, compass));
            });
            out
        });
        for (i, mark, w, compass) in marks.into_iter().flatten() {
            self.add(i.map(i64::from), mark, w as f64, compass);
        }
    }

    /// Smooths the surface evidence over each point's 3×3×3 neighbours (across chunk borders). Call once, after the last
    /// clip is fused and before reading the grid.
    pub fn finish(&mut self) {
        for k in self.chunks() {
            self.smooth_one(k);
        }
    }

    /// Smooths one chunk's surface evidence and votes (each chunk reads only the raw values, so the order chunks are
    /// smoothed in never changes the result): [`Self::finish`] a chunk at a time, so a page can keep responding.
    pub fn smooth_one(&mut self, k: ChunkKey) {
        let b = self.smoothed(k);
        self.keep_smoothed(k, b);
    }

    /// [`Self::smooth_one`] for each of `keys`, worked out by `crew` at once.
    pub(crate) fn smooth_with(&mut self, keys: &[ChunkKey], crew: &dyn Crew) {
        let all = gather(crew, keys.len(), |n| self.smoothed(keys[n]));
        for (k, b) in keys.iter().zip(all) {
            self.keep_smoothed(*k, b);
        }
    }

    fn keep_smoothed(&mut self, k: ChunkKey, b: [Vec<f32>; 4]) {
        let [bsw, bws, bwv, bwr] = b;
        if let Some(cc) = self.chunks.get_mut(&k) {
            cc.bsw = bsw;
            cc.bws = bws;
            cc.bwv = bwv;
            cc.bwr = bwr;
        }
    }

    /// One chunk's surface evidence and votes, smoothed (`bsw`, `bws`, `bwv`, `bwr`).
    fn smoothed(&self, k: ChunkKey) -> [Vec<f32>; 4] {
        let c = CHUNK;
        let near: Vec<Option<&Cells>> = (0..27)
            .map(|n| {
                let off = [n % 3 - 1, (n / 3) % 3 - 1, n / 9 - 1];
                self.chunks.get(&ChunkKey([
                    k.0[0] + off[0] as i64,
                    k.0[1] + off[1] as i64,
                    k.0[2] + off[2] as i64,
                ]))
            })
            .collect();
        let cell_at = |x: i64, y: i64, z: i64| -> [f32; 4] {
            let (cx, cy, cz) = (x.div_euclid(c), y.div_euclid(c), z.div_euclid(c));
            let n = ((cz + 1) * 9 + (cy + 1) * 3 + (cx + 1)) as usize;
            match near[n] {
                Some(cc) => {
                    let a =
                        ((z.rem_euclid(c) * c + y.rem_euclid(c)) * c + x.rem_euclid(c)) as usize;
                    [cc.sw[a], cc.ws[a], cc.wv[a], cc.wr[a]]
                }
                None => [0.0; 4],
            }
        };
        let mut b = [
            vec![0.0f32; N],
            vec![0.0f32; N],
            vec![0.0f32; N],
            vec![0.0f32; N],
        ];
        for z in 0..c {
            for y in 0..c {
                for x in 0..c {
                    let mut sum = [0.0f32; 4];
                    for dz in -1..=1 {
                        for dy in -1..=1 {
                            for dx in -1..=1 {
                                for (s, v) in sum.iter_mut().zip(cell_at(x + dx, y + dy, z + dz)) {
                                    *s += v;
                                }
                            }
                        }
                    }
                    let at = ((z * c + y) * c + x) as usize;
                    for (bb, s) in b.iter_mut().zip(sum) {
                        bb[at] = s;
                    }
                }
            }
        }
        b
    }

    /// What the clips say at lattice point `i`, or None when no clip saw it.
    pub fn at(&self, i: [i64; 3]) -> Option<ClipSample> {
        let (k, at) = index_in(i);
        let c = self.chunks.get(&k)?;
        let surface = (!c.bws.is_empty() && c.bws[at] > 0.0).then(|| {
            (
                c.bsw[at] as f64 / c.bws[at] as f64,
                c.bws[at] as f64 / SMOOTH_SPREAD,
            )
        });
        // votes are read smoothed too: far from the camera the rays thin out, and a lone vote must not flip a point
        let (void_w, rock_w) = if c.bwv.is_empty() {
            (c.wv[at] as f64, c.wr[at] as f64)
        } else {
            (
                c.bwv[at] as f64 / VOTE_SPREAD,
                c.bwr[at] as f64 / VOTE_SPREAD,
            )
        };
        let total = c.ws[at] as f64 + void_w + rock_w;
        if surface.is_none() && total <= 0.0 {
            return None;
        }
        let compass = if total > 0.0 {
            c.wc[at] as f64 / total
        } else {
            0.0
        };
        Some(ClipSample {
            surface,
            void_w,
            rock_w,
            compass,
        })
    }

    /// The chunks that hold clip data, sorted.
    pub fn chunks(&self) -> Vec<ChunkKey> {
        self.chunks.keys().copied().collect()
    }

    /// The chunks where readings landed (measured walls), sorted: where fine cells are worth their cost.
    pub fn hit_chunks(&self) -> Vec<ChunkKey> {
        self.hits.iter().copied().collect()
    }

    fn hash_cells(key: &ChunkKey, c: &Cells, h: &mut u64) {
        for x in key.0 {
            *h = (*h ^ x as u64).wrapping_mul(0x100000001b3);
        }
        for v in
            c.sw.iter()
                .chain(&c.ws)
                .chain(&c.wv)
                .chain(&c.wr)
                .chain(&c.wc)
                .chain(&c.bsw)
                .chain(&c.bws)
                .chain(&c.bwv)
                .chain(&c.bwr)
        {
            *h = (*h ^ v.to_bits() as u64).wrapping_mul(0x100000001b3);
        }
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
            Self::hash_cells(key, c, h);
        }
    }

    /// A stable fingerprint of the chunks within one chunk of `k` (clip data near a chunk changes its surface).
    pub fn hash_near(&self, k: ChunkKey, h: &mut u64) {
        self.hash_range(
            [k.0[0] - 1, k.0[1] - 1, k.0[2] - 1],
            [k.0[0] + 1, k.0[1] + 1, k.0[2] + 1],
            h,
        );
    }

    /// A fingerprint of the whole grid (tests).
    pub fn fingerprint(&self) -> u64 {
        let mut h = 0xcbf29ce484222325u64;
        for (k, c) in &self.chunks {
            Self::hash_cells(k, c, &mut h);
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
