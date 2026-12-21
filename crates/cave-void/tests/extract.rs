//! cave-void: extract tests.
mod common;
use cave_survey::Vec3;
use cave_void::extract::{extract_chunk, sample_chunk};
use cave_void::grid::{ChunkKey, Lattice};
use common::{sphere, topology};

#[test]
fn a_sphere_in_one_chunk_is_closed_with_its_volume() {
    let lat = Lattice { cell: 0.05 };
    let f = sphere(
        Vec3 {
            x: 0.81,
            y: 0.79,
            z: 0.83,
        },
        0.4,
        lat.band(),
    );
    let s = sample_chunk(&lat, ChunkKey([0, 0, 0]), &f);
    let m = extract_chunk(&lat, ChunkKey([0, 0, 0]), &s);
    assert_eq!(topology(std::slice::from_ref(&m)), (0, 2));
    let want = 4.0 / 3.0 * std::f64::consts::PI * 0.4f64.powi(3);
    assert!(
        (s.volume - want).abs() / want < 0.02,
        "volume {} vs {want}",
        s.volume
    );
    for t in &m.tris {
        let [a, b, c] = [
            m.verts[t[0] as usize].p,
            m.verts[t[1] as usize].p,
            m.verts[t[2] as usize].p,
        ];
        let n = cave_void::extract::normal(a, b, c);
        let mid = Vec3 {
            x: (a.x + b.x + c.x) / 3.0 - 0.81,
            y: (a.y + b.y + c.y) / 3.0 - 0.79,
            z: (a.z + b.z + c.z) / 3.0 - 0.83,
        };
        assert!(
            n.x * mid.x + n.y * mid.y + n.z * mid.z < 0.0,
            "normals face the void (the centre)"
        );
    }
}

#[test]
fn a_sphere_across_eight_chunks_is_closed() {
    let lat = Lattice { cell: 0.05 }; // a chunk is 1.6 m
    let f = sphere(
        Vec3 {
            x: 1.6,
            y: 1.6,
            z: 1.6,
        },
        0.4,
        lat.band(),
    );
    let mut meshes = Vec::new();
    for x in 0..2 {
        for y in 0..2 {
            for z in 0..2 {
                let k = ChunkKey([x, y, z]);
                meshes.push(extract_chunk(&lat, k, &sample_chunk(&lat, k, &f)));
            }
        }
    }
    assert_eq!(topology(&meshes), (0, 2));
}
