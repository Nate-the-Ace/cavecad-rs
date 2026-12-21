//! cave-void: build tests.
mod common;
use cave_mesh::RingSource;
use cave_survey::Vec3;
use cave_void::build::VoidBuild;
use cave_void::fuse::Reading;

fn done(mut b: VoidBuild) -> VoidBuild {
    while !b.finished() {
        b.step(64);
    }
    b
}

#[test]
fn a_straight_passage_has_its_volume() {
    let b = done(VoidBuild::new(
        vec![common::tube(
            0.0,
            10.0,
            1.0,
            RingSource::Lrud,
            RingSource::Lrud,
        )],
        0.05,
        Vec::new(),
        None,
    ));
    let want = std::f64::consts::PI * 10.0; // the ends are open rings: the void is the tube between them
    let got = b.stats().void_m3;
    assert!((got - want).abs() / want < 0.03, "{got} vs {want}");
    assert!(b.meshes().all(|(_, m)| m.labels.len() == m.mesh.tris.len()));
}

#[test]
fn a_clip_that_saw_a_nearer_wall_cuts_the_void_back() {
    let tube = || {
        vec![common::tube(
            0.0,
            10.0,
            1.0,
            RingSource::Lrud,
            RingSource::Lrud,
        )]
    };
    let plain = done(VoidBuild::new(tube(), 0.05, Vec::new(), None)).stats();
    let mut readings = Vec::new();
    for i in -20..=20 {
        for j in -20..=20 {
            for _ in 0..3 {
                readings.push(Reading {
                    camera: Vec3 {
                        x: 5.0,
                        y: 0.0,
                        z: 0.0,
                    },
                    point: Vec3 {
                        x: 5.0 + i as f64 * 0.02,
                        y: j as f64 * 0.02,
                        z: 0.7,
                    },
                    lidar: true,
                    compass: false,
                });
            }
        }
    }
    let cut = done(VoidBuild::new(tube(), 0.05, vec![readings], None)).stats();
    assert!(cut.cut_back_m3 > 0.0, "clips cut the ceiling back");
    assert!(cut.void_m3 < plain.void_m3);
    assert!(cut.shares[cave_void::Source::Lidar as usize] > 0.0);
}

#[test]
fn an_unchanged_cave_reuses_every_chunk() {
    let tube = || {
        vec![common::tube(
            0.0,
            10.0,
            1.0,
            RingSource::Lrud,
            RingSource::Lrud,
        )]
    };
    let first = done(VoidBuild::new(tube(), 0.1, Vec::new(), None));
    let again = done(VoidBuild::new(tube(), 0.1, Vec::new(), Some(first)));
    assert_eq!(again.reused(), again.total_chunks());
}
