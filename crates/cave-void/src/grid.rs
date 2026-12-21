//! Lattice points and chunks. Lattice point `(i, j, k)` sits at `(i, j, k) · cell` in survey metres. A chunk owns
//! [`CHUNK`]³ lattice points and evaluates (`CHUNK` + 1)³ so its last layer is shared with the next chunk.

use cave_survey::Vec3;

/// Cubes along a chunk's side.
pub const CHUNK: i64 = 32;

/// The lattice: its cell size in metres.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Lattice {
    /// Distance between neighbouring lattice points, metres.
    pub cell: f64,
}

impl Lattice {
    /// The survey position of lattice point `i`.
    pub fn point(&self, i: [i64; 3]) -> Vec3 {
        Vec3 {
            x: i[0] as f64 * self.cell,
            y: i[1] as f64 * self.cell,
            z: i[2] as f64 * self.cell,
        }
    }

    /// The lattice index at or below `p` on every axis.
    pub fn floor(&self, p: Vec3) -> [i64; 3] {
        [
            (p.x / self.cell).floor() as i64,
            (p.y / self.cell).floor() as i64,
            (p.z / self.cell).floor() as i64,
        ]
    }

    /// The lattice point nearest `p`.
    pub fn nearest(&self, p: Vec3) -> [i64; 3] {
        let h = self.cell * 0.5;
        self.floor(Vec3 {
            x: p.x + h,
            y: p.y + h,
            z: p.z + h,
        })
    }

    /// The truncation band: distances are kept to ± this many metres (3 cells).
    pub fn band(&self) -> f64 {
        3.0 * self.cell
    }
}

/// A chunk's integer coordinates.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct ChunkKey(pub [i64; 3]);

impl ChunkKey {
    /// The chunk that owns lattice point `i`.
    pub fn of_index(i: [i64; 3]) -> Self {
        ChunkKey([
            i[0].div_euclid(CHUNK),
            i[1].div_euclid(CHUNK),
            i[2].div_euclid(CHUNK),
        ])
    }

    /// The first lattice index the chunk owns.
    pub fn origin(&self) -> [i64; 3] {
        [self.0[0] * CHUNK, self.0[1] * CHUNK, self.0[2] * CHUNK]
    }

    /// Every chunk a box (survey metres) touches, sorted.
    pub fn touching(l: &Lattice, min: Vec3, max: Vec3) -> Vec<ChunkKey> {
        let a = ChunkKey::of_index(l.floor(min)).0;
        let b = ChunkKey::of_index(l.floor(max)).0;
        let mut out = Vec::new();
        for x in a[0]..=b[0] {
            for y in a[1]..=b[1] {
                for z in a[2]..=b[2] {
                    out.push(ChunkKey([x, y, z]));
                }
            }
        }
        out.sort();
        out
    }
}
