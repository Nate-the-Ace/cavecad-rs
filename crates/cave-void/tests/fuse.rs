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
fn a_reading_gives_surface_near_it_void_in_front_and_rock_behind() {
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
    g.finish();
    let at = |z: f64| g.at(lat.nearest(v(5.0, 0.0, z)));
    let (d, w) = at(0.7).expect("seen").surface.expect("a measured wall");
    assert!(d.abs() < 0.03, "distance near zero at the wall: {d}");
    assert!(w > 0.0);
    let front = at(0.4).expect("seen through");
    assert!(
        front.surface.is_none() && front.void_w > 0.0 && front.rock_w == 0.0,
        "{front:?}"
    );
    let behind = at(0.95).expect("behind the wall"); // a cell past where smoothing spreads the measured wall
    assert!(
        behind.surface.is_none() && behind.rock_w > 0.0 && behind.void_w == 0.0,
        "{behind:?}"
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
    let weigh = |compass: bool| {
        let mut g = ClipGrid::new(lat);
        g.fuse(&wall_readings(0.7, compass), &field);
        g.finish();
        g.at(lat.nearest(v(5.0, 0.0, 0.7))).unwrap()
    };
    let (card, compass) = (weigh(false), weigh(true));
    let ratio = card.surface.unwrap().1 / compass.surface.unwrap().1;
    assert!((ratio - 3.0).abs() < 1e-4, "card / compass weight {ratio}");
    assert!(compass.compass > 0.99 && card.compass == 0.0);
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
    let run = || {
        let mut g = ClipGrid::new(lat);
        g.fuse(&wall_readings(0.7, false), &field);
        g.finish();
        g.fingerprint()
    };
    assert_eq!(run(), run());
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
    // an oversized passage (radius 4 m) where the clip saw the ceiling at 0.7 m: rock votes all the way out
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
    g.finish();
    for z in [1.5, 2.5, 3.5] {
        let c = g.at(lat.nearest(v(5.0, 0.0, z))).expect("seen as rock");
        assert!(c.rock_w > 0.0 && c.void_w == 0.0, "rock at {z} m: {c:?}");
    }
}
