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

fn patch(at: f64) -> Vec<Reading> {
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
                        z: at,
                    },
                    lidar: true,
                    compass: false,
                });
            }
        }
    }
    readings
}

#[test]
fn fine_cells_only_near_the_clip() {
    let b = done(VoidBuild::new(
        vec![common::tube(
            0.0,
            10.0,
            1.0,
            RingSource::Lrud,
            RingSource::Lrud,
        )],
        0.05,
        vec![patch(0.7)],
        None,
    ));
    assert!(
        b.fine_chunks() > 0 && b.fine_chunks() <= 125,
        "fine chunks {}",
        b.fine_chunks()
    );
}

#[test]
fn where_fine_meets_coarse_there_is_no_gap() {
    let b = done(VoidBuild::new(
        vec![common::tube(
            0.0,
            10.0,
            1.0,
            RingSource::Lrud,
            RingSource::Lrud,
        )],
        0.05,
        vec![patch(0.7)],
        None,
    ));
    // merge every chunk's triangles by position; an open edge may only lie on a fine chunk's face (1.6 m planes),
    // where the fine side has extra vertices along the coarse edge
    let key = |p: Vec3| {
        [
            (p.x * 1e5).round() as i64,
            (p.y * 1e5).round() as i64,
            (p.z * 1e5).round() as i64,
        ]
    };
    let mut edges: std::collections::BTreeMap<([i64; 3], [i64; 3]), usize> = Default::default();
    for (_, c) in b.meshes() {
        for t in &c.mesh.tris {
            let p = t.map(|i| key(c.mesh.verts[i as usize].p));
            for (a, bb) in [(p[0], p[1]), (p[1], p[2]), (p[2], p[0])] {
                *edges
                    .entry(if a <= bb { (a, bb) } else { (bb, a) })
                    .or_default() += 1;
            }
        }
    }
    let plane = 160_000; // 1.6 m in 1e-5 m units
    let stray: Vec<_> = edges
        .iter()
        .filter(|(_, n)| **n % 2 == 1) // a gap leaves an edge used once (an even count is closed)
        .filter(|((a, bb), _)| !(0..3).any(|ax| a[ax] == bb[ax] && a[ax].rem_euclid(plane) == 0))
        .collect();
    assert!(
        stray.is_empty(),
        "{} open edges off the fine faces, e.g. {:?}",
        stray.len(),
        stray.first()
    );
}

#[test]
fn a_clip_that_agrees_with_the_survey_changes_the_volume_little() {
    let tube = || {
        vec![common::tube(
            0.0,
            10.0,
            1.0,
            RingSource::Lrud,
            RingSource::Lrud,
        )]
    };
    let plain = done(VoidBuild::new(tube(), 0.05, Vec::new(), None))
        .stats()
        .void_m3;
    let with = done(VoidBuild::new(tube(), 0.05, vec![patch(1.0)], None))
        .stats()
        .void_m3;
    assert!((with - plain).abs() / plain < 0.01, "{with} vs {plain}");
}

/// A ceiling patch at `at` seen from (5, 0, 0), each reading jittered along its ray by up to ± `noise` metres
/// (deterministic), several readings per spot as frames of a clip give.
fn noisy_patch(at: f64, noise: f64) -> Vec<Reading> {
    let mut seed = 0x9e3779b97f4a7c15u64;
    let mut rnd = || {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        (seed % 10_000) as f64 / 10_000.0 * 2.0 - 1.0
    };
    let mut out = Vec::new();
    for i in -30..=30 {
        for j in -30..=30 {
            for _ in 0..4 {
                let p = Vec3 {
                    x: 5.0 + i as f64 * 0.02,
                    y: j as f64 * 0.02,
                    z: at,
                };
                let len = (((p.x - 5.0).powi(2) + p.y.powi(2) + p.z.powi(2)).sqrt()).max(1e-9);
                let k = 1.0 + rnd() * noise / len;
                out.push(Reading {
                    camera: Vec3 {
                        x: 5.0,
                        y: 0.0,
                        z: 0.0,
                    },
                    point: Vec3 {
                        x: 5.0 + (p.x - 5.0) * k,
                        y: p.y * k,
                        z: p.z * k,
                    },
                    lidar: true,
                    compass: false,
                });
            }
        }
    }
    out
}

#[test]
fn noisy_readings_give_about_as_light_a_surface_as_clean_ones() {
    let tube = || {
        vec![common::tube(
            0.0,
            10.0,
            1.0,
            RingSource::Lrud,
            RingSource::Lrud,
        )]
    };
    let fine_tris = |r: Vec<Reading>| {
        let b = done(VoidBuild::new(tube(), 0.05, vec![r], None));
        b.meshes()
            .filter(|(_, c)| c.fine)
            .map(|(_, c)| c.mesh.tris.len())
            .sum::<usize>()
    };
    let (clean, noisy) = (
        fine_tris(noisy_patch(0.7, 0.0)),
        fine_tris(noisy_patch(0.7, 0.03)),
    );
    assert!(clean > 0);
    assert!(
        (noisy as f64) < clean as f64 * 1.5,
        "noisy {noisy} vs clean {clean} triangles"
    );
}

#[test]
fn only_clip_patches_are_drawn_and_the_whole_cave_counts() {
    let tube = || {
        vec![common::tube(
            0.0,
            30.0,
            1.0,
            RingSource::Lrud,
            RingSource::Lrud,
        )]
    };
    let plain = done(VoidBuild::new(tube(), 0.05, Vec::new(), None));
    assert_eq!(
        plain.meshes().count(),
        0,
        "no clips: the tube is drawn, nothing built for drawing"
    );
    assert!(
        (plain.stats().void_m3 - std::f64::consts::PI * 30.0).abs() / (std::f64::consts::PI * 30.0)
            < 0.03
    );
    let with = done(VoidBuild::new(tube(), 0.05, vec![patch(0.7)], None));
    assert!(with.meshes().count() > 0 && with.drawn_count() == with.meshes().count());
    assert!(
        with.meshes()
            .all(|(_, c)| c.labels.len() == c.mesh.tris.len()),
        "every drawn face is labelled"
    );
    // drawn patches stay near the clip at x = 5 (a 30 m passage)
    for (_, c) in with.meshes() {
        assert!(
            c.mesh.verts.iter().all(|v| v.p.x > -7.0 && v.p.x < 17.0),
            "a patch far from the clip"
        );
    }
    assert!(
        with.is_done_at(Vec3 {
            x: 5.0,
            y: 0.0,
            z: 0.5
        }),
        "the tube is hidden at the clip"
    );
    assert!(
        !with.is_done_at(Vec3 {
            x: 28.0,
            y: 0.0,
            z: 0.0
        }),
        "and shown far from it"
    );
}
