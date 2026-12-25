//! Labels for the void's faces, from a registry of classifiers asked in order (first yes wins). The built-ins are
//! floor and ceiling (by which way the face points; faces point into the void) and wall, which answers for everything
//! and stays last. Later kinds (formations, water, breakdown) are classifiers inserted before wall. Ids are permanent.

use crate::Source;
use crate::grid::ChunkKey;
use cave_survey::Vec3;

/// What a classifier knows about a face.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FaceContext {
    /// Unit normal, pointing into the void.
    pub normal: Vec3,
    /// The face's centre, survey metres.
    pub centroid: Vec3,
    /// Where the wall came from.
    pub source: Source,
    /// The chunk it is in (later classifiers may look at neighbourhoods).
    pub chunk: ChunkKey,
}

/// One kind of face.
pub trait Classifier: Send + Sync {
    /// Permanent id (stored nowhere today, but shown and later keyed on).
    fn id(&self) -> &'static str;
    /// Name for people.
    fn name(&self) -> &'static str;
    /// Whether this face is of this kind.
    fn classify(&self, f: &FaceContext) -> bool;
}

/// Cosine of the 35° a floor or ceiling may lean.
const FLAT: f64 = 0.819_152_044_288_991_8;

struct Floor;
impl Classifier for Floor {
    fn id(&self) -> &'static str {
        "floor"
    }
    fn name(&self) -> &'static str {
        "Floor"
    }
    fn classify(&self, f: &FaceContext) -> bool {
        f.normal.z >= FLAT
    }
}

struct Ceiling;
impl Classifier for Ceiling {
    fn id(&self) -> &'static str {
        "ceiling"
    }
    fn name(&self) -> &'static str {
        "Ceiling"
    }
    fn classify(&self, f: &FaceContext) -> bool {
        f.normal.z <= -FLAT
    }
}

struct Wall;
impl Classifier for Wall {
    fn id(&self) -> &'static str {
        "wall"
    }
    fn name(&self) -> &'static str {
        "Wall"
    }
    fn classify(&self, _: &FaceContext) -> bool {
        true
    }
}

/// The classifiers, in the order they are asked; the last is always wall.
pub struct Registry {
    list: Vec<Box<dyn Classifier>>,
}

impl Registry {
    /// Floor, ceiling, wall.
    pub fn standard() -> Self {
        Registry {
            list: vec![Box::new(Floor), Box::new(Ceiling), Box::new(Wall)],
        }
    }

    /// Adds a classifier just before wall.
    pub fn insert_before_wall(&mut self, c: Box<dyn Classifier>) {
        let at = self.list.len() - 1;
        self.list.insert(at, c);
    }

    /// Ids in order (a label is an index into this).
    pub fn ids(&self) -> Vec<&'static str> {
        self.list.iter().map(|c| c.id()).collect()
    }

    /// Names in order.
    pub fn names(&self) -> Vec<&'static str> {
        self.list.iter().map(|c| c.name()).collect()
    }

    /// The label (index into `ids`) of a face.
    pub fn label(&self, f: &FaceContext) -> usize {
        self.list
            .iter()
            .position(|c| c.classify(f))
            .unwrap_or(self.list.len() - 1)
    }
}
