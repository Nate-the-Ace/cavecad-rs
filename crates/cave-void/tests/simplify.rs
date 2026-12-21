//! cave-void: simplify tests.
mod common;
use cave_survey::Vec3;
use cave_void::Source;
use cave_void::extract::{extract_chunk, sample_chunk};
use cave_void::grid::{ChunkKey, Lattice};
use cave_void::join::Joined;
use cave_void::simplify::simplify;

#[test]
fn a_box_loses_most_of_its_flat_triangles() {
    let lat = Lattice { cell: 0.05 };
    let (lo, hi) = (
        Vec3 {
            x: 0.33,
            y: 0.31,
            z: 0.32,
        },
        Vec3 {
            x: 1.21,
            y: 1.23,
            z: 0.92,
        },
    );
    let f = move |p: Vec3| {
        let d = [
            lo.x - p.x,
            p.x - hi.x,
            lo.y - p.y,
            p.y - hi.y,
            lo.z - p.z,
            p.z - hi.z,
        ]
        .into_iter()
        .fold(f64::MIN, f64::max);
        let d = d.clamp(-lat.band(), lat.band());
        Joined {
            d,
            source: Source::Lrud,
            leg: 0,
            survey_d: d,
        }
    };
    let k = ChunkKey([0, 0, 0]);
    let mut m = extract_chunk(&lat, k, &sample_chunk(&lat, k, &f));
    let before = m.tris.len();
    simplify(&mut m, &lat, k, 0.01);
    assert!(
        m.tris.len() * 10 < before * 3,
        "{} of {before} left",
        m.tris.len()
    );
    assert_eq!(common::topology(&[m]), (0, 2));
}

#[test]
fn chunk_borders_stay_closed_and_runs_repeat() {
    let lat = Lattice { cell: 0.05 };
    let f = common::sphere(
        Vec3 {
            x: 1.6,
            y: 1.6,
            z: 1.6,
        },
        0.4,
        lat.band(),
    );
    let run = || {
        let mut out = Vec::new();
        for x in 0..2 {
            for y in 0..2 {
                for z in 0..2 {
                    let k = ChunkKey([x, y, z]);
                    let mut m = extract_chunk(&lat, k, &sample_chunk(&lat, k, &f));
                    simplify(&mut m, &lat, k, 0.01);
                    out.push(m);
                }
            }
        }
        out
    };
    let a = run();
    assert_eq!(common::topology(&a), (0, 2));
    let b = run();
    assert!(
        a.iter()
            .zip(&b)
            .all(|(x, y)| x.tris == y.tris && x.verts == y.verts),
        "deterministic"
    );
}

#[test]
fn a_small_clip_speck_goes_and_a_small_survey_void_stays() {
    let lat = Lattice { cell: 0.05 };
    let k = ChunkKey([0, 0, 0]);
    for (source, stays) in [(Source::Lidar, false), (Source::Lrud, true)] {
        let f = move |p: Vec3| {
            let d = (((p.x - 0.8).powi(2) + (p.y - 0.8).powi(2) + (p.z - 0.8).powi(2)).sqrt()
                - 0.08)
                .clamp(-lat.band(), lat.band());
            Joined {
                d,
                source,
                leg: 0,
                survey_d: d,
            }
        };
        let mut m = extract_chunk(&lat, k, &sample_chunk(&lat, k, &f));
        assert!(!m.tris.is_empty());
        simplify(&mut m, &lat, k, 0.01);
        assert_eq!(!m.tris.is_empty(), stays, "{source:?}");
    }
}
