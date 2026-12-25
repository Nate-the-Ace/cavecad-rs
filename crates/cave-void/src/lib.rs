//! The cave void: the Smooth survey passage joined with what the station clips' LiDAR saw, on a sparse grid,
//! extracted as one closed surface with labels and a volume (spec `docs/superpowers/specs/2026-12-20-cave-void-design.md`).
//! A signed distance below zero is void, above zero rock.

pub mod build;
pub mod classify;
pub mod crew;
pub mod extract;
pub mod fuse;
pub mod grid;
pub mod join;
pub mod simplify;
pub mod survey;

/// Where a piece of the void's wall came from.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[repr(u8)]
pub enum Source {
    /// Measured by a card-placed clip.
    Lidar = 0,
    /// Measured by a compass-placed clip.
    LidarCompass = 1,
    /// A drawn cross-section wall.
    Section = 2,
    /// LRUD ticks and splay tips.
    Lrud = 3,
    /// Filled in from neighbouring stations.
    Filled = 4,
}

impl From<cave_mesh::RingSource> for Source {
    fn from(s: cave_mesh::RingSource) -> Self {
        match s {
            cave_mesh::RingSource::Section => Source::Section,
            cave_mesh::RingSource::Lrud => Source::Lrud,
            cave_mesh::RingSource::Filled => Source::Filled,
        }
    }
}
