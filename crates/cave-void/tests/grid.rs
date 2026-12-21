//! cave-void: grid tests.
use cave_survey::Vec3;
use cave_void::grid::{CHUNK, ChunkKey, Lattice};

#[test]
fn points_and_chunks_round_trip() {
    let l = Lattice { cell: 0.05 };
    let p = l.point([10, -3, 64]);
    assert!((p.x - 0.5).abs() < 1e-12 && (p.y + 0.15).abs() < 1e-12 && (p.z - 3.2).abs() < 1e-12);
    assert_eq!(ChunkKey::of_index([0, 0, 0]), ChunkKey([0, 0, 0]));
    assert_eq!(ChunkKey::of_index([31, 32, -1]), ChunkKey([0, 1, -1]));
    assert_eq!(ChunkKey::of_index([-32, -33, 63]), ChunkKey([-1, -2, 1]));
    assert_eq!(ChunkKey([1, 0, -1]).origin(), [CHUNK, 0, -CHUNK]);
}

#[test]
fn a_box_touches_its_chunks_in_order() {
    let l = Lattice { cell: 0.1 };
    // chunk side = 3.2 m at 10 cm
    let got = ChunkKey::touching(
        &l,
        Vec3 {
            x: -0.1,
            y: 0.0,
            z: 0.0,
        },
        Vec3 {
            x: 3.3,
            y: 0.5,
            z: 0.5,
        },
    );
    assert_eq!(
        got,
        vec![
            ChunkKey([-1, 0, 0]),
            ChunkKey([0, 0, 0]),
            ChunkKey([1, 0, 0])
        ]
    );
}
