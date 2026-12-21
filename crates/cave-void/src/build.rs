//! Building the void step by step. `new` takes the survey legs, the cell size, each clip's readings and the previous
//! build (whose chunks are reused where their inputs are unchanged). Steps first fuse one clip each, then build chunks
//! in key order: sample → extract → simplify → label. Everything is derived; nothing here is stored in the cave.

use crate::classify::{FaceContext, Registry};
use crate::extract::{ChunkMesh, extract_chunk, normal, sample_chunk};
use crate::fuse::{ClipGrid, Reading};
use crate::grid::{CHUNK, ChunkKey, Lattice};
use crate::join::join;
use crate::simplify::simplify;
use crate::survey::SurveyField;
use cave_mesh::LegTube;
use cave_survey::Vec3;
use std::collections::{BTreeMap, BTreeSet};

/// The finished surface of one chunk, with a label per triangle.
#[derive(Clone, Debug)]
pub struct BuiltChunk {
    /// The chunk's surface.
    pub mesh: ChunkMesh,
    /// Label per triangle (index into `Registry::ids`).
    pub labels: Vec<u8>,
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

/// A void being built.
pub struct VoidBuild {
    lat: Lattice,
    field: SurveyField,
    clips: ClipGrid,
    pending: Vec<Vec<Reading>>,
    planned: bool,
    order: Vec<ChunkKey>,
    next: usize,
    built: BTreeMap<ChunkKey, BuiltChunk>,
    old: BTreeMap<ChunkKey, BuiltChunk>,
    reused: usize,
    registry: Registry,
}

impl VoidBuild {
    /// A new build: survey `legs`, `cell` metres, one list of readings per clip (in clip id order), and the previous
    /// build to reuse chunks from.
    pub fn new(
        legs: Vec<LegTube>,
        cell: f64,
        clips: Vec<Vec<Reading>>,
        prev: Option<VoidBuild>,
    ) -> Self {
        let lat = Lattice { cell };
        let old = prev
            .filter(|p| p.lat == lat)
            .map(|p| p.built)
            .unwrap_or_default();
        VoidBuild {
            field: SurveyField::new(legs, lat.band()),
            clips: ClipGrid::new(lat),
            lat,
            pending: clips.into_iter().rev().collect(),
            planned: false,
            order: Vec::new(),
            next: 0,
            built: BTreeMap::new(),
            old,
            reused: 0,
            registry: Registry::standard(),
        }
    }

    fn plan(&mut self) {
        let mut set = BTreeSet::new();
        for (min, max) in self.field.slab_boxes() {
            set.extend(ChunkKey::touching(&self.lat, min, max));
        }
        set.extend(self.clips.chunks());
        self.order = set.into_iter().collect();
        self.planned = true;
    }

    fn chunk_hash(&self, k: ChunkKey) -> u64 {
        let o = self.lat.point(k.origin());
        let side = CHUNK as f64 * self.lat.cell;
        let pad = self.lat.band() + self.lat.cell;
        let min = Vec3 {
            x: o.x - pad,
            y: o.y - pad,
            z: o.z - pad,
        };
        let max = Vec3 {
            x: o.x + side + pad,
            y: o.y + side + pad,
            z: o.z + side + pad,
        };
        let mut h = 0xcbf29ce484222325u64 ^ self.lat.cell.to_bits();
        self.field.hash_in(min, max, &mut h);
        self.clips.hash_near(k, &mut h);
        h
    }

    fn build_chunk(&self, k: ChunkKey, hash: u64) -> BuiltChunk {
        let o = self.lat.point(k.origin());
        let side = CHUNK as f64 * self.lat.cell;
        let pad = self.lat.cell;
        let near = self.field.near(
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
        );
        let mut clip_near = 0u64;
        self.clips.hash_near(k, &mut clip_near);
        if near.is_empty() && clip_near == 0 {
            // nothing reaches this chunk: rock, no surface, no volume
            return BuiltChunk {
                mesh: ChunkMesh::default(),
                labels: Vec::new(),
                hash,
                volume: 0.0,
                shares: [0.0; 5],
                cut_back: 0.0,
            };
        }
        let f = |p: Vec3| {
            join(
                self.field.sample_near(&near, p),
                self.clips.at(self.lat.nearest(p)),
            )
        };
        let s = sample_chunk(&self.lat, k, &f);
        let mut mesh = extract_chunk(&self.lat, k, &s);
        simplify(&mut mesh, &self.lat, k, self.lat.cell * 0.2);
        let labels = mesh
            .tris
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
            .collect();
        BuiltChunk {
            mesh,
            labels,
            hash,
            volume: s.volume,
            shares: s.shares,
            cut_back: s.cut_back,
        }
    }

    /// Does up to `max` units of work (one clip fused, or one chunk built, per unit). Returns (done, total) units.
    pub fn step(&mut self, max: usize) -> (usize, usize) {
        for _ in 0..max {
            if let Some(r) = self.pending.pop() {
                self.clips.fuse(&r, &self.field);
                continue;
            }
            if !self.planned {
                self.plan();
            }
            let Some(k) = self.order.get(self.next).copied() else {
                break;
            };
            self.next += 1;
            let hash = self.chunk_hash(k);
            let chunk = match self.old.remove(&k).filter(|c| c.hash == hash) {
                Some(c) => {
                    self.reused += 1;
                    c
                }
                None => self.build_chunk(k, hash),
            };
            self.built.insert(k, chunk);
        }
        (self.next, self.order.len())
    }

    /// Whether every clip is fused and every chunk built.
    pub fn finished(&self) -> bool {
        self.pending.is_empty() && self.planned && self.next >= self.order.len()
    }

    /// Chunks that will be built (known once every clip is fused).
    pub fn total_chunks(&self) -> usize {
        self.order.len()
    }

    /// Chunks taken unchanged from the previous build.
    pub fn reused(&self) -> usize {
        self.reused
    }

    /// The finished chunks, in key order.
    pub fn meshes(&self) -> impl Iterator<Item = (&ChunkKey, &BuiltChunk)> {
        self.built.iter()
    }

    /// Whether chunk `k` is finished.
    pub fn is_built(&self, k: &ChunkKey) -> bool {
        self.built.contains_key(k)
    }

    /// The lattice.
    pub fn lattice(&self) -> Lattice {
        self.lat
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
