//! cave-void: fuse tests.
mod common;
use cave_mesh::RingSource;
use cave_survey::Vec3;
use cave_void::fuse::{ClipGrid, Reading};
use cave_void::grid::Lattice;
use cave_void::survey::SurveyField;

fn v(x: f64, y: f64, z: f64) -> Vec3 {
    Vec3 { x, y, z }
}

fn wall_readings(at: f64, compass: bool) -> Vec<Reading> {
    // a camera on the axis at x = 5 looking up (+z), a flat ceiling at `at` metres, a 0.4 m patch
    let mut out = Vec::new();
    for i in -4..=4 {
        for j in -4..=4 {
            let p = v(5.0 + i as f64 * 0.05, j as f64 * 0.05, at);
            out.push(Reading {
                camera: v(5.0, 0.0, 0.0),
                point: p,
                lidar: true,
                compass,
            });
        }
    }
    out
}

#[test]
fn a_reading_marks_void_in_front_and_rock_behind() {
    let lat = Lattice { cell: 0.05 };
    let field = SurveyField::new(
        vec![common::tube(
            0.0,
            10.0,
            1.0,
            RingSource::Lrud,
            RingSource::Lrud,
        )],
        lat.band(),
    );
    let mut g = ClipGrid::new(lat);
    g.fuse(&wall_readings(0.7, false), &field);
    let at = |z: f64| g.at(lat.nearest(v(5.0, 0.0, z)));
    let (d_wall, w_wall, _) = at(0.7).expect("the wall is observed");
    assert!(
        d_wall.abs() < 0.08,
        "distance near zero at the wall: {d_wall}"
    );
    assert!(w_wall > 0.0);
    assert!(at(0.4).unwrap().0 < 0.0, "void between camera and wall");
    assert!(
        at(0.9).unwrap().0 > 0.0,
        "rock behind the reading, inside the survey tube"
    );
}

#[test]
fn compass_readings_weigh_a_third() {
    let lat = Lattice { cell: 0.05 };
    let field = SurveyField::new(
        vec![common::tube(
            0.0,
            10.0,
            1.0,
            RingSource::Lrud,
            RingSource::Lrud,
        )],
        lat.band(),
    );
    let mut card = ClipGrid::new(lat);
    card.fuse(&wall_readings(0.7, false), &field);
    let mut compass = ClipGrid::new(lat);
    compass.fuse(&wall_readings(0.7, true), &field);
    let i = lat.nearest(v(5.0, 0.0, 0.7));
    let (wc, wk) = (card.at(i).unwrap().1, compass.at(i).unwrap().1);
    assert!((wc / wk - 3.0).abs() < 1e-6, "card {wc} vs compass {wk}");
    assert!(
        compass.at(i).unwrap().2 > 0.99,
        "all of it from compass clips"
    );
}

#[test]
fn fusion_is_deterministic() {
    let lat = Lattice { cell: 0.05 };
    let field = SurveyField::new(
        vec![common::tube(
            0.0,
            10.0,
            1.0,
            RingSource::Lrud,
            RingSource::Lrud,
        )],
        lat.band(),
    );
    let mut a = ClipGrid::new(lat);
    a.fuse(&wall_readings(0.7, false), &field);
    let mut b = ClipGrid::new(lat);
    b.fuse(&wall_readings(0.7, false), &field);
    assert_eq!(a.fingerprint(), b.fingerprint());
}

#[test]
fn readings_of_the_caver_are_ignored() {
    let lat = Lattice { cell: 0.05 };
    let field = SurveyField::new(
        vec![common::tube(
            0.0,
            10.0,
            1.0,
            RingSource::Lrud,
            RingSource::Lrud,
        )],
        lat.band(),
    );
    let mut g = ClipGrid::new(lat);
    g.fuse(&wall_readings(0.3, false), &field); // a hand 30 cm from the camera
    assert!(
        g.chunks().is_empty(),
        "nothing fused from readings nearer than MIN_RANGE_M"
    );
}

#[test]
fn rock_reaches_the_survey_wall_however_far_behind() {
    // an oversized passage (radius 4 m) where the clip saw the ceiling at 0.7 m: rock all the way out, no sealed pocket
    let lat = Lattice { cell: 0.05 };
    let field = SurveyField::new(
        vec![common::tube(
            0.0,
            10.0,
            4.0,
            RingSource::Lrud,
            RingSource::Lrud,
        )],
        4.0,
    );
    let mut g = ClipGrid::new(lat);
    g.fuse(&wall_readings(0.7, false), &field);
    for z in [1.5, 2.5, 3.5] {
        let (d, _, _) = g.at(lat.nearest(v(5.0, 0.0, z))).expect("seen as rock");
        assert!(d > 0.0, "rock at {z} m: {d}");
    }
}
