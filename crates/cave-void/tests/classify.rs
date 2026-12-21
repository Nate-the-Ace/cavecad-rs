//! cave-void: classify tests.
use cave_survey::Vec3;
use cave_void::Source;
use cave_void::classify::{Classifier, FaceContext, Registry};
use cave_void::grid::ChunkKey;

fn face(nx: f64, ny: f64, nz: f64) -> FaceContext {
    FaceContext {
        normal: Vec3 {
            x: nx,
            y: ny,
            z: nz,
        },
        centroid: Vec3 {
            x: 0.0,
            y: 0.0,
            z: 0.0,
        },
        source: Source::Lrud,
        chunk: ChunkKey([0, 0, 0]),
    }
}

#[test]
fn floor_ceiling_and_wall() {
    let r = Registry::standard();
    assert_eq!(r.ids(), vec!["floor", "ceiling", "wall"]);
    assert_eq!(r.ids()[r.label(&face(0.0, 0.1, 0.99))], "floor");
    assert_eq!(r.ids()[r.label(&face(0.1, 0.0, -0.99))], "ceiling");
    assert_eq!(r.ids()[r.label(&face(1.0, 0.0, 0.0))], "wall");
    assert_eq!(
        r.ids()[r.label(&face(0.7, 0.0, 0.7))],
        "wall",
        "45 degrees is not floor"
    );
}

struct Water;
impl Classifier for Water {
    fn id(&self) -> &'static str {
        "water"
    }
    fn name(&self) -> &'static str {
        "Water"
    }
    fn classify(&self, f: &FaceContext) -> bool {
        f.centroid.z < -10.0
    }
}

#[test]
fn more_kinds_plug_in_before_wall() {
    let mut r = Registry::standard();
    r.insert_before_wall(Box::new(Water));
    assert_eq!(r.ids(), vec!["floor", "ceiling", "water", "wall"]);
    let mut low = face(1.0, 0.0, 0.0);
    low.centroid.z = -12.0;
    assert_eq!(r.ids()[r.label(&low)], "water");
    assert_eq!(r.ids()[r.label(&face(1.0, 0.0, 0.0))], "wall");
}
