//! Sampling a chunk and extracting its surface with marching tetrahedra: each cube is split into 6 tetrahedra around
//! its main diagonal (the same split in every cube), so faces between cubes and between chunks always match and the
//! surface is closed without an ambiguity table. A vertex is keyed by its lattice edge, so chunks that share a border
//! produce the same vertex there.

use crate::Source;
use crate::grid::{CHUNK, ChunkKey, Lattice};
use crate::join::Joined;
use cave_survey::Vec3;
use std::collections::HashMap;

/// Lattice points along a chunk's side (its own `CHUNK` plus the shared last layer).
pub const SIDE: usize = CHUNK as usize + 1;

/// A chunk's samples.
#[derive(Clone, Debug)]
pub struct ChunkSamples {
    /// Joined distance at each of the `SIDE`³ points, x fastest.
    pub d: Vec<f32>,
    /// Source at each point.
    pub source: Vec<Source>,
    /// Nearest survey leg at each point.
    pub leg: Vec<u32>,
    /// Void volume of the points the chunk owns (m³).
    pub volume: f64,
    /// Void volume by source (indexed by `Source as usize`), owned points only.
    pub shares: [f64; 5],
    /// Volume the survey called void that the join made rock (clips cut it back), owned points only.
    pub cut_back: f64,
}

/// One vertex of a chunk's surface.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Vertex {
    /// Position, survey metres.
    pub p: Vec3,
    /// The lattice edge it sits on (its two end points, smaller first): equal across neighbouring chunks.
    pub key: ([i64; 3], [i64; 3]),
    /// Source of the nearer end point.
    pub source: Source,
    /// Survey leg of the nearer end point.
    pub leg: u32,
}

/// A chunk's surface.
#[derive(Clone, Debug, Default)]
pub struct ChunkMesh {
    /// Vertices.
    pub verts: Vec<Vertex>,
    /// Triangles (indices into `verts`), each facing the void.
    pub tris: Vec<[u32; 3]>,
}

fn at(i: usize, j: usize, k: usize) -> usize {
    (k * SIDE + j) * SIDE + i
}

/// Samples chunk `k` from `f` (called once per lattice point, in a fixed order).
pub fn sample_chunk(lat: &Lattice, k: ChunkKey, f: &dyn Fn(Vec3) -> Joined) -> ChunkSamples {
    sample_chunk_skip(lat, k, f, &|_| false)
}

/// [`sample_chunk`], leaving out of the volume every point `skip` names (by its global lattice index): those are counted
/// by a finer chunk.
pub fn sample_chunk_skip(
    lat: &Lattice,
    k: ChunkKey,
    f: &dyn Fn(Vec3) -> Joined,
    skip: &dyn Fn([i64; 3]) -> bool,
) -> ChunkSamples {
    let o = k.origin();
    let n = SIDE * SIDE * SIDE;
    let mut s = ChunkSamples {
        d: vec![0.0; n],
        source: vec![Source::Lrud; n],
        leg: vec![0; n],
        volume: 0.0,
        shares: [0.0; 5],
        cut_back: 0.0,
    };
    let cell3 = lat.cell.powi(3);
    for kz in 0..SIDE {
        for jy in 0..SIDE {
            for ix in 0..SIDE {
                let j = f(lat.point([o[0] + ix as i64, o[1] + jy as i64, o[2] + kz as i64]));
                let a = at(ix, jy, kz);
                s.d[a] = j.d as f32;
                s.source[a] = j.source;
                s.leg[a] = j.leg as u32;
                if ix < CHUNK as usize
                    && jy < CHUNK as usize
                    && kz < CHUNK as usize
                    && !skip([o[0] + ix as i64, o[1] + jy as i64, o[2] + kz as i64])
                {
                    let share = (0.5 - j.d / lat.cell).clamp(0.0, 1.0) * cell3;
                    s.volume += share;
                    s.shares[j.source as usize] += share;
                    if j.survey_d < 0.0 && j.d > 0.0 {
                        s.cut_back += cell3;
                    }
                }
            }
        }
    }
    s
}

/// Cube corners by bit (x = 1, y = 2, z = 4); the 6 tetrahedra around the diagonal 0–7.
const TETS: [[usize; 4]; 6] = [
    [0, 1, 3, 7],
    [0, 1, 5, 7],
    [0, 2, 3, 7],
    [0, 2, 6, 7],
    [0, 4, 5, 7],
    [0, 4, 6, 7],
];

fn sub(a: Vec3, b: Vec3) -> Vec3 {
    Vec3 {
        x: a.x - b.x,
        y: a.y - b.y,
        z: a.z - b.z,
    }
}

/// The unit normal of triangle a, b, c (right-handed), or zero for a degenerate one.
pub fn normal(a: Vec3, b: Vec3, c: Vec3) -> Vec3 {
    let (u, v) = (sub(b, a), sub(c, a));
    let n = Vec3 {
        x: u.y * v.z - u.z * v.y,
        y: u.z * v.x - u.x * v.z,
        z: u.x * v.y - u.y * v.x,
    };
    let l = (n.x * n.x + n.y * n.y + n.z * n.z).sqrt();
    if l > 0.0 {
        Vec3 {
            x: n.x / l,
            y: n.y / l,
            z: n.z / l,
        }
    } else {
        n
    }
}

/// Extracts chunk `k`'s surface from its samples.
pub fn extract_chunk(lat: &Lattice, k: ChunkKey, s: &ChunkSamples) -> ChunkMesh {
    extract_chunk_skip(lat, k, s, &|_| false)
}

/// [`extract_chunk`], leaving out every cube whose lowest corner (global lattice index) `skip` names: a finer chunk
/// draws the surface there.
pub fn extract_chunk_skip(
    lat: &Lattice,
    k: ChunkKey,
    s: &ChunkSamples,
    skip: &dyn Fn([i64; 3]) -> bool,
) -> ChunkMesh {
    let o = k.origin();
    let mut m = ChunkMesh::default();
    let mut index: HashMap<([i64; 3], [i64; 3]), u32> = HashMap::new();
    let c = CHUNK as usize;
    for kz in 0..c {
        for jy in 0..c {
            for ix in 0..c {
                let corner = |b: usize| [ix + (b & 1), jy + ((b >> 1) & 1), kz + ((b >> 2) & 1)];
                // a cube with every corner on one side has no surface in any of its tetrahedra
                let voids = (0..8)
                    .filter(|b| {
                        let p = corner(*b);
                        s.d[at(p[0], p[1], p[2])] < 0.0
                    })
                    .count();
                if voids == 0
                    || voids == 8
                    || skip([o[0] + ix as i64, o[1] + jy as i64, o[2] + kz as i64])
                {
                    continue;
                }
                for tet in TETS {
                    let pts: Vec<[usize; 3]> = tet.iter().map(|b| corner(*b)).collect();
                    let d: Vec<f64> = pts
                        .iter()
                        .map(|p| s.d[at(p[0], p[1], p[2])] as f64)
                        .collect();
                    let inside: Vec<usize> = (0..4).filter(|i| d[*i] < 0.0).collect();
                    if inside.is_empty() || inside.len() == 4 {
                        continue;
                    }
                    let outside: Vec<usize> = (0..4).filter(|i| d[*i] >= 0.0).collect();
                    let mut vert = |a: usize, b: usize| -> u32 {
                        let ga = [
                            o[0] + pts[a][0] as i64,
                            o[1] + pts[a][1] as i64,
                            o[2] + pts[a][2] as i64,
                        ];
                        let gb = [
                            o[0] + pts[b][0] as i64,
                            o[1] + pts[b][1] as i64,
                            o[2] + pts[b][2] as i64,
                        ];
                        let key = if ga <= gb { (ga, gb) } else { (gb, ga) };
                        *index.entry(key).or_insert_with(|| {
                            // interpolate from the key's own end points, so both chunks compute the same position
                            let (ka, kb) = key;
                            let la = [
                                (ka[0] - o[0]) as usize,
                                (ka[1] - o[1]) as usize,
                                (ka[2] - o[2]) as usize,
                            ];
                            let lb = [
                                (kb[0] - o[0]) as usize,
                                (kb[1] - o[1]) as usize,
                                (kb[2] - o[2]) as usize,
                            ];
                            let (da, db) = (
                                s.d[at(la[0], la[1], la[2])] as f64,
                                s.d[at(lb[0], lb[1], lb[2])] as f64,
                            );
                            let t = (da / (da - db)).clamp(0.0, 1.0);
                            let (pa, pb) = (lat.point(ka), lat.point(kb));
                            let near = if t < 0.5 {
                                at(la[0], la[1], la[2])
                            } else {
                                at(lb[0], lb[1], lb[2])
                            };
                            m.verts.push(Vertex {
                                p: Vec3 {
                                    x: pa.x + (pb.x - pa.x) * t,
                                    y: pa.y + (pb.y - pa.y) * t,
                                    z: pa.z + (pb.z - pa.z) * t,
                                },
                                key,
                                source: s.source[near],
                                leg: s.leg[near],
                            });
                            (m.verts.len() - 1) as u32
                        })
                    };
                    let mut tris: Vec<[u32; 3]> = Vec::new();
                    match inside.len() {
                        1 => tris.push([
                            vert(inside[0], outside[0]),
                            vert(inside[0], outside[1]),
                            vert(inside[0], outside[2]),
                        ]),
                        3 => tris.push([
                            vert(inside[0], outside[0]),
                            vert(inside[1], outside[0]),
                            vert(inside[2], outside[0]),
                        ]),
                        _ => {
                            let (a, b, c2, e) = (inside[0], inside[1], outside[0], outside[1]);
                            let q = [vert(a, c2), vert(a, e), vert(b, e), vert(b, c2)];
                            tris.push([q[0], q[1], q[2]]);
                            tris.push([q[0], q[2], q[3]]);
                        }
                    }
                    // face the void: toward the centroid of the inside points
                    let void_c = inside.iter().fold(
                        Vec3 {
                            x: 0.0,
                            y: 0.0,
                            z: 0.0,
                        },
                        |acc, i| {
                            let p = lat.point([
                                o[0] + pts[*i][0] as i64,
                                o[1] + pts[*i][1] as i64,
                                o[2] + pts[*i][2] as i64,
                            ]);
                            Vec3 {
                                x: acc.x + p.x / inside.len() as f64,
                                y: acc.y + p.y / inside.len() as f64,
                                z: acc.z + p.z / inside.len() as f64,
                            }
                        },
                    );
                    for mut t in tris {
                        let (a, b, cc) = (
                            m.verts[t[0] as usize].p,
                            m.verts[t[1] as usize].p,
                            m.verts[t[2] as usize].p,
                        );
                        let n = normal(a, b, cc);
                        let to_void = sub(void_c, a);
                        if n.x * to_void.x + n.y * to_void.y + n.z * to_void.z < 0.0 {
                            t.swap(1, 2);
                        }
                        if t[0] != t[1] && t[1] != t[2] && t[0] != t[2] {
                            m.tris.push(t);
                        }
                    }
                }
            }
        }
    }
    m
}
