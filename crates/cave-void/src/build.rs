//! Building the void step by step, on two aligned grids (Nathan, 2026-12-20): **fine** cells (5 cm, 10 cm on the
//! phone) in the chunks that hold clip LiDAR plus a one-chunk margin, **coarse** cells ([`COARSE_CELL`]) everywhere
//! else, where only the survey shapes the passage. A fine chunk is exactly a whole number of coarse cells on a side, so
//! the coarse chunks simply leave out the cubes a fine chunk covers. Where a fine chunk meets coarse cubes, its samples
//! on that face take the coarse field's own straight-line value (through the same tetrahedra the coarse cubes are cut
//! into), and the coarse vertices there are never simplified: both sides trace the same surface on the shared face,
//! with no gap (the fine side has more vertices along it).
//!
//! `new` takes the survey legs, the fine cell, each clip's readings and the previous build (whose chunks are reused
//! where their inputs are unchanged). Steps first fuse one clip each, then build the fine chunks, then the coarse ones:
//! sample → extract → simplify → label. A native program may share the steps out among cores ([`crate::crew`]). Everything is derived; nothing here is stored in the cave.

use crate::classify::{FaceContext, Registry};
use crate::crew::{Alone, Crew, gather};
use crate::extract::{ChunkMesh, extract_chunk_skip, normal, sample_chunk_skip};
use crate::fuse::{ClipGrid, Reading};
use crate::grid::{CHUNK, ChunkKey, Lattice};
use crate::join::{Joined, join};
use crate::simplify::simplify_locked;
use crate::survey::SurveyField;
use cave_mesh::LegTube;
use cave_survey::Vec3;
use std::collections::{BTreeMap, BTreeSet, HashMap};

/// Readings fused per step (a step should take a few milliseconds).
const FUSE_BATCH: usize = 2000;

/// Cell size where only the survey shapes the passage, metres.
pub const COARSE_CELL: f64 = 0.20;

/// The finished surface of one chunk, with a label per triangle.
#[derive(Clone, Debug)]
pub struct BuiltChunk {
    /// The chunk's surface.
    pub mesh: ChunkMesh,
    /// Label per triangle (index into `Registry::ids`).
    pub labels: Vec<u8>,
    /// Whether this is a fine chunk.
    pub fine: bool,
    /// Whether it is drawn (a patch where clips changed the passage); the others only add to the volume, and the
    /// passage tube is drawn there instead.
    pub drawn: bool,
    hash: u64,
    volume: f64,
    shares: [f64; 5],
    cut_back: f64,
}

/// What the void adds up to.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Stats {
    /// Void volume, m³.
    pub void_m3: f64,
    /// Void volume by source (`Source as usize`), m³.
    pub shares: [f64; 5],
    /// Volume the survey called void that clips showed to be rock, m³.
    pub cut_back_m3: f64,
}

/// A chunk of either grid: `(fine, key)`.
type Slot = (bool, ChunkKey);

/// A void being built.
pub struct VoidBuild {
    fine: Lattice,
    coarse: Lattice,
    /// Coarse cell / fine cell (a whole number).
    ratio: i64,
    field: SurveyField,
    clips: ClipGrid,
    pending: Vec<Vec<Reading>>,
    /// The clip being fused and how far it has got (fused a batch per step, so a page keeps responding).
    fusing: Option<(Vec<Reading>, usize)>,
    /// Chunks of clip data still to smooth (once every clip is fused); None until then.
    to_smooth: Option<Vec<ChunkKey>>,
    planned: bool,
    /// The fine chunks.
    fine_set: BTreeSet<ChunkKey>,
    order: Vec<Slot>,
    next: usize,
    built: BTreeMap<Slot, BuiltChunk>,
    old: BTreeMap<Slot, BuiltChunk>,
    reused: usize,
    /// Drawn patches finished so far (the page redraws only when this changes).
    drawn_count: usize,
    registry: Registry,
}

fn bbox(lat: &Lattice, k: ChunkKey, pad: f64) -> (Vec3, Vec3) {
    let o = lat.point(k.origin());
    let side = CHUNK as f64 * lat.cell;
    (
        Vec3 {
            x: o.x - pad,
            y: o.y - pad,
            z: o.z - pad,
        },
        Vec3 {
            x: o.x + side + pad,
            y: o.y + side + pad,
            z: o.z + side + pad,
        },
    )
}

/// Every chunk whose closed box holds lattice point `i` (one, or up to 8 on borders).
fn chunks_at(i: [i64; 3]) -> Vec<ChunkKey> {
    let k = ChunkKey::of_index(i).0;
    let mut out = vec![ChunkKey(k)];
    for ax in 0..3 {
        if i[ax].rem_euclid(CHUNK) == 0 {
            let more: Vec<ChunkKey> = out
                .iter()
                .map(|c| {
                    let mut c = c.0;
                    c[ax] -= 1;
                    ChunkKey(c)
                })
                .collect();
            out.extend(more);
        }
    }
    out
}

impl VoidBuild {
    /// A new build: survey `legs`, `fine_cell` metres near clips ([`COARSE_CELL`] elsewhere; `COARSE_CELL / fine_cell`
    /// must be a whole number), one list of readings per clip (in clip id order), and the previous build to reuse
    /// chunks from.
    pub fn new(
        legs: Vec<LegTube>,
        fine_cell: f64,
        clips: Vec<Vec<Reading>>,
        prev: Option<VoidBuild>,
    ) -> Self {
        let fine = Lattice { cell: fine_cell };
        let ratio = (COARSE_CELL / fine_cell).round().max(1.0) as i64;
        let coarse = Lattice {
            cell: fine_cell * ratio as f64,
        };
        let old = prev
            .filter(|p| p.fine == fine)
            .map(|p| p.built)
            .unwrap_or_default();
        VoidBuild {
            field: SurveyField::new(legs, coarse.band()),
            clips: ClipGrid::new(fine),
            fine,
            coarse,
            ratio,
            pending: clips.into_iter().rev().collect(),
            fusing: None,
            to_smooth: None,
            planned: false,
            fine_set: BTreeSet::new(),
            order: Vec::new(),
            next: 0,
            built: BTreeMap::new(),
            old,
            reused: 0,
            drawn_count: 0,
            registry: Registry::standard(),
        }
    }

    fn plan(&mut self) {
        // fine cells only where readings landed on a wall: void and rock marks behind them are plain inside/outside,
        // which the coarse cells hold as well
        for k in self.clips.hit_chunks() {
            for dx in -1..=1 {
                for dy in -1..=1 {
                    for dz in -1..=1 {
                        self.fine_set
                            .insert(ChunkKey([k.0[0] + dx, k.0[1] + dy, k.0[2] + dz]));
                    }
                }
            }
        }
        let mut coarse = BTreeSet::new();
        for (min, max) in self.field.slab_boxes() {
            coarse.extend(ChunkKey::touching(&self.coarse, min, max));
        }
        // and wherever clips marked anything, which may be void the survey never reached
        let r = self.ratio;
        coarse.extend(self.clips.chunks().iter().map(|k| {
            ChunkKey([
                k.0[0].div_euclid(r),
                k.0[1].div_euclid(r),
                k.0[2].div_euclid(r),
            ])
        }));
        // patches first (fine chunks, then coarse ones holding clip votes), so they are drawn soonest; then the rest of
        // the cave, which only adds to the volume
        let with_clips: BTreeSet<ChunkKey> = self
            .clips
            .chunks()
            .iter()
            .map(|k| {
                ChunkKey([
                    k.0[0].div_euclid(r),
                    k.0[1].div_euclid(r),
                    k.0[2].div_euclid(r),
                ])
            })
            .collect();
        let (patch, rest): (Vec<ChunkKey>, Vec<ChunkKey>) =
            coarse.into_iter().partition(|k| with_clips.contains(k));
        self.order = self
            .fine_set
            .iter()
            .map(|k| (true, *k))
            .chain(patch.into_iter().map(|k| (false, k)))
            .chain(rest.into_iter().map(|k| (false, k)))
            .collect();
        self.planned = true;
    }

    /// Whether the fine lattice point `i` is inside the fine region (in a fine chunk's closed box).
    fn in_fine(&self, i: [i64; 3]) -> bool {
        chunks_at(i).iter().any(|k| self.fine_set.contains(k))
    }

    /// Whether the fine lattice point `i` touches a coarse cube (a fine chunk's box holding it is not fine).
    fn meets_coarse(&self, i: [i64; 3]) -> bool {
        chunks_at(i).iter().any(|k| !self.fine_set.contains(k))
    }

    fn chunk_hash(&self, slot: Slot) -> u64 {
        let (fine, k) = slot;
        let lat = if fine { self.fine } else { self.coarse };
        let (min, max) = bbox(&lat, k, lat.band() + self.coarse.cell);
        let mut h = 0xcbf29ce484222325u64 ^ self.fine.cell.to_bits() ^ (fine as u64);
        self.field.hash_in(min, max, &mut h);
        if fine {
            self.clips.hash_near(k, &mut h);
        } else {
            let r = self.ratio;
            self.clips.hash_range(
                [k.0[0] * r - 1, k.0[1] * r - 1, k.0[2] * r - 1],
                [k.0[0] * r + r, k.0[1] * r + r, k.0[2] * r + r],
                &mut h,
            );
        }
        // which fine chunks are around changes borders (fine) and skipped cubes (coarse)
        let r = if fine { 1 } else { self.ratio };
        for f in &self.fine_set {
            let near = (0..3).all(|ax| {
                let lo = if fine { k.0[ax] - 1 } else { k.0[ax] * r - 1 };
                let hi = if fine { k.0[ax] + 1 } else { k.0[ax] * r + r };
                f.0[ax] >= lo && f.0[ax] <= hi
            });
            if near {
                for x in f.0 {
                    h = (h ^ x as u64).wrapping_mul(0x100000001b3);
                }
            }
        }
        h
    }

    fn label(&self, mesh: &ChunkMesh, k: ChunkKey) -> Vec<u8> {
        mesh.tris
            .iter()
            .map(|t| {
                let (a, b, c) = (
                    mesh.verts[t[0] as usize].p,
                    mesh.verts[t[1] as usize].p,
                    mesh.verts[t[2] as usize].p,
                );
                let ctx = FaceContext {
                    normal: normal(a, b, c),
                    centroid: Vec3 {
                        x: (a.x + b.x + c.x) / 3.0,
                        y: (a.y + b.y + c.y) / 3.0,
                        z: (a.z + b.z + c.z) / 3.0,
                    },
                    source: mesh.verts[t[0] as usize].source,
                    chunk: k,
                };
                self.registry.label(&ctx) as u8
            })
            .collect()
    }

    fn empty(hash: u64, fine: bool) -> BuiltChunk {
        BuiltChunk {
            mesh: ChunkMesh::default(),
            labels: Vec::new(),
            fine,
            hash,
            volume: 0.0,
            shares: [0.0; 5],
            cut_back: 0.0,
            drawn: false,
        }
    }

    fn build_coarse(&self, k: ChunkKey, hash: u64) -> BuiltChunk {
        let (min, max) = bbox(&self.coarse, k, self.coarse.cell);
        let near = self.field.near(min, max);
        let r = self.ratio;
        let mut clip_here = 0u64;
        self.clips.hash_range(
            [k.0[0] * r - 1, k.0[1] * r - 1, k.0[2] * r - 1],
            [k.0[0] * r + r, k.0[1] * r + r, k.0[2] * r + r],
            &mut clip_here,
        );
        if near.is_empty() && clip_here == 0 {
            return Self::empty(hash, false);
        }
        let covered_r = r;
        if clip_here == 0 {
            // no clip reaches here: the passage tube is drawn as it is; only the volume is wanted (no surface built)
            let f = |p: Vec3| join(self.field.sample_near(&near, p), None);
            let covered = |c: [i64; 3]| {
                self.fine_set.contains(&ChunkKey::of_index([
                    c[0] * covered_r,
                    c[1] * covered_r,
                    c[2] * covered_r,
                ]))
            };
            let s = sample_chunk_skip(&self.coarse, k, &f, &covered);
            return BuiltChunk {
                volume: s.volume,
                shares: s.shares,
                cut_back: s.cut_back,
                ..Self::empty(hash, false)
            };
        }
        // clips count here too (their void and rock marks), read at the fine lattice point nearest each coarse one
        let f = |p: Vec3| {
            join(
                self.field.sample_near(&near, p),
                self.clips.at(self.fine.nearest(p)),
            )
        };
        // a coarse point or cube that lies in a fine chunk is the fine chunk's
        let covered = |c: [i64; 3]| {
            self.fine_set
                .contains(&ChunkKey::of_index([c[0] * r, c[1] * r, c[2] * r]))
        };
        let s = sample_chunk_skip(&self.coarse, k, &f, &covered);
        let mut mesh = extract_chunk_skip(&self.coarse, k, &s, &covered);
        let fine_side = CHUNK / r; // coarse cells along a fine chunk
        let lock = |e: ([i64; 3], [i64; 3])| {
            (0..3).any(|ax| e.0[ax] == e.1[ax] && e.0[ax].rem_euclid(fine_side) == 0)
                && (self.in_fine([e.0[0] * r, e.0[1] * r, e.0[2] * r])
                    || self.in_fine([e.1[0] * r, e.1[1] * r, e.1[2] * r]))
        };
        simplify_locked(&mut mesh, &self.coarse, k, self.coarse.cell * 0.2, &lock);
        let labels = self.label(&mesh, k);
        BuiltChunk {
            mesh,
            labels,
            drawn: true,
            fine: false,
            hash,
            volume: s.volume,
            shares: s.shares,
            cut_back: s.cut_back,
        }
    }

    /// The coarse field's straight-line value at fine point `i`, through the tetrahedron of its coarse cube that holds it
    /// (the same split marching tetrahedra uses), so a fine face that meets coarse cubes traces the coarse surface.
    fn coarse_at(&self, i: [i64; 3], near: &[u32], memo: &mut HashMap<[i64; 3], Joined>) -> Joined {
        let r = self.ratio;
        let c0 = [i[0].div_euclid(r), i[1].div_euclid(r), i[2].div_euclid(r)];
        let fr = [0, 1, 2].map(|ax| (i[ax] - c0[ax] * r) as f64 / r as f64);
        let mut corner = |bits: usize| -> Joined {
            let c = [
                c0[0] + (bits & 1) as i64,
                c0[1] + ((bits >> 1) & 1) as i64,
                c0[2] + ((bits >> 2) & 1) as i64,
            ];
            *memo.entry(c).or_insert_with(|| {
                let p = self.coarse.point(c);
                join(
                    self.field.sample_near(near, p),
                    self.clips.at(self.fine.nearest(p)),
                )
            })
        };
        let mut axes = [0usize, 1, 2];
        axes.sort_by(|a, b| {
            fr[*b]
                .partial_cmp(&fr[*a])
                .unwrap_or(std::cmp::Ordering::Equal)
                .then(a.cmp(b))
        });
        let (fa, fb, fc) = (fr[axes[0]], fr[axes[1]], fr[axes[2]]);
        let b1 = 1usize << axes[0];
        let b2 = b1 | (1usize << axes[1]);
        let (v0, v1, v2, v3) = (corner(0), corner(b1), corner(b2), corner(7));
        let w = [1.0 - fa, fa - fb, fb - fc, fc];
        let d = w[0] * v0.d + w[1] * v1.d + w[2] * v2.d + w[3] * v3.d;
        let sd = w[0] * v0.survey_d + w[1] * v1.survey_d + w[2] * v2.survey_d + w[3] * v3.survey_d;
        let nearest = [v0, v1, v2, v3][(0..4)
            .max_by(|a, b| {
                w[*a]
                    .partial_cmp(&w[*b])
                    .unwrap_or(std::cmp::Ordering::Equal)
            })
            .unwrap_or(0)];
        Joined {
            d,
            source: nearest.source,
            leg: nearest.leg,
            survey_d: sd,
        }
    }

    fn build_fine(&self, k: ChunkKey, hash: u64) -> BuiltChunk {
        let (min, max) = bbox(&self.fine, k, self.coarse.cell + self.coarse.band());
        let near = self.field.near(min, max);
        let memo = std::cell::RefCell::new(HashMap::new());
        let f = |p: Vec3| {
            let i = self.fine.nearest(p);
            if self.meets_coarse(i) {
                self.coarse_at(i, &near, &mut memo.borrow_mut())
            } else {
                join(self.field.sample_near(&near, p), self.clips.at(i))
            }
        };
        let s = sample_chunk_skip(&self.fine, k, &f, &|_| false);
        let mut mesh = extract_chunk_skip(&self.fine, k, &s, &|_| false);
        // LiDAR is noisy (σ about 3 cm): simplify to about that, or the fine surface keeps every speck of noise
        simplify_locked(&mut mesh, &self.fine, k, self.fine.cell * 0.5, &|_| false);
        let labels = self.label(&mesh, k);
        BuiltChunk {
            mesh,
            labels,
            drawn: true,
            fine: true,
            hash,
            volume: s.volume,
            shares: s.shares,
            cut_back: s.cut_back,
        }
    }

    /// Does up to `max` units of work (a batch of readings fused, or one chunk smoothed or built, per unit). Returns
    /// (done, total) chunks.
    pub fn step(&mut self, max: usize) -> (usize, usize) {
        self.step_with(max, &Alone)
    }

    /// [`Self::step`] with the units shared out among `crew`. The build is the same whoever does it.
    pub fn step_with(&mut self, max: usize, crew: &dyn Crew) -> (usize, usize) {
        let mut left = max;
        while left > 0 {
            if self.fusing.is_none() {
                self.fusing = self.pending.pop().map(|r| (r, 0));
            }
            if let Some((r, at)) = &mut self.fusing {
                // a batch each at a time: the marks of a batch are held until they are added
                let batches: Vec<&[Reading]> = r[*at..]
                    .chunks(FUSE_BATCH)
                    .take(left.min(crew.hands()))
                    .collect();
                self.clips.fuse_with(&batches, &self.field, crew);
                left -= batches.len().max(1);
                *at += batches.iter().map(|b| b.len()).sum::<usize>();
                if *at >= r.len() {
                    self.fusing = None;
                }
                continue;
            }
            if !self.planned {
                let list = self
                    .to_smooth
                    .get_or_insert_with(|| self.clips.chunks().into_iter().rev().collect());
                let keys = list.split_off(list.len() - left.min(list.len()));
                if !keys.is_empty() {
                    self.clips.smooth_with(&keys, crew);
                    left -= keys.len();
                    continue;
                }
                self.plan();
            }
            let end = (self.next + left).min(self.order.len());
            let slots = &self.order[self.next..end];
            if slots.is_empty() {
                break;
            }
            // each chunk reads only what is settled: the survey, the fused clips and the plan
            let made = gather(crew, slots.len(), |n| {
                let slot = slots[n];
                let hash = self.chunk_hash(slot);
                if self.old.get(&slot).is_some_and(|c| c.hash == hash) {
                    None // unchanged: taken from the last build
                } else if slot.0 {
                    Some(self.build_fine(slot.1, hash))
                } else {
                    Some(self.build_coarse(slot.1, hash))
                }
            });
            left -= made.len();
            for made in made {
                let slot = self.order[self.next];
                self.next += 1;
                let old = self.old.remove(&slot);
                let chunk = match (made, old) {
                    (Some(c), _) => c,
                    (None, Some(c)) => {
                        self.reused += 1;
                        c
                    }
                    (None, None) => continue,
                };
                if chunk.drawn {
                    self.drawn_count += 1;
                }
                self.built.insert(slot, chunk);
            }
        }
        (self.next, self.order.len())
    }

    /// Whether every clip is fused and every chunk built.
    pub fn finished(&self) -> bool {
        self.pending.is_empty()
            && self.fusing.is_none()
            && self.planned
            && self.next >= self.order.len()
    }

    /// Chunks that will be built, fine and coarse (known once every clip is fused).
    pub fn total_chunks(&self) -> usize {
        self.order.len()
    }

    /// Fine chunks (those near clip LiDAR).
    pub fn fine_chunks(&self) -> usize {
        self.fine_set.len()
    }

    /// Chunks taken unchanged from the previous build.
    pub fn reused(&self) -> usize {
        self.reused
    }

    /// The finished, drawn patches, fine first, each in key order.
    pub fn meshes(&self) -> impl Iterator<Item = (&ChunkKey, &BuiltChunk)> {
        self.built
            .iter()
            .rev()
            .filter(|(_, c)| c.drawn)
            .map(|((_, k), c)| (k, c))
    }

    /// Whether a finished patch is drawn at `p` (so the passage tube is hidden there): the fine chunk holding `p`, or
    /// its coarse chunk, is built and drawn.
    pub fn is_done_at(&self, p: Vec3) -> bool {
        let fine = self
            .built
            .get(&(true, ChunkKey::of_index(self.fine.floor(p))));
        let coarse = self
            .built
            .get(&(false, ChunkKey::of_index(self.coarse.floor(p))));
        fine.is_some_and(|c| c.drawn) || coarse.is_some_and(|c| c.drawn)
    }

    /// How many drawn patches are finished (changes only when there is something new to draw).
    pub fn drawn_count(&self) -> usize {
        self.drawn_count
    }

    /// The fine and coarse lattices.
    pub fn lattices(&self) -> (Lattice, Lattice) {
        (self.fine, self.coarse)
    }

    /// The survey legs (for colouring by trip).
    pub fn legs(&self) -> &[LegTube] {
        self.field.legs()
    }

    /// Label ids, in label order.
    pub fn label_ids(&self) -> Vec<&'static str> {
        self.registry.ids()
    }

    /// Volume, shares and cut-back of the finished chunks.
    pub fn stats(&self) -> Stats {
        self.built.values().fold(Stats::default(), |mut s, c| {
            s.void_m3 += c.volume;
            s.cut_back_m3 += c.cut_back;
            for (a, b) in s.shares.iter_mut().zip(c.shares) {
                *a += b;
            }
            s
        })
    }
}
