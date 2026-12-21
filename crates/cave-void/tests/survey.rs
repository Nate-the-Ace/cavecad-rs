//! cave-void: survey tests.
mod common;
use cave_mesh::RingSource;
use cave_survey::Vec3;
use cave_void::Source;
use cave_void::survey::SurveyField;
use common::tube;

fn v(x: f64, y: f64, z: f64) -> Vec3 {
    Vec3 { x, y, z }
}

#[test]
fn distance_inside_and_outside_a_round_passage() {
    let f = SurveyField::new(
        vec![tube(0.0, 10.0, 1.0, RingSource::Lrud, RingSource::Section)],
        0.15,
    );
    let axis = f.sample(v(5.0, 0.0, 0.0));
    assert!(
        (axis.d + 0.15).abs() < 1e-9,
        "deep inside is clamped to -band: {}",
        axis.d
    );
    let out = f.sample(v(5.0, 1.5, 0.0));
    assert!(
        (out.d - 0.15).abs() < 1e-9,
        "well outside is clamped to +band: {}",
        out.d
    );
    let near = f.sample(v(5.0, 0.0, 0.98));
    assert!(
        (near.d + 0.02).abs() < 0.005,
        "just inside the wall: {}",
        near.d
    );
}

#[test]
fn sources_follow_the_nearer_end() {
    let f = SurveyField::new(
        vec![tube(0.0, 10.0, 1.0, RingSource::Lrud, RingSource::Section)],
        0.15,
    );
    assert_eq!(f.sample(v(1.0, 0.0, 0.95)).source, Source::Lrud);
    assert_eq!(f.sample(v(9.0, 0.0, 0.95)).source, Source::Section);
}

#[test]
fn two_legs_are_a_union() {
    let mut cross = tube(-3.0, 3.0, 0.5, RingSource::Lrud, RingSource::Lrud);
    for r in &mut cross.rings {
        for p in r.iter_mut() {
            *p = v(5.0 + p.y, p.x, p.z); // turn it to run along y through x = 5
        }
    }
    let f = SurveyField::new(
        vec![
            tube(0.0, 10.0, 0.5, RingSource::Lrud, RingSource::Lrud),
            cross,
        ],
        0.15,
    );
    assert!(f.sample(v(2.0, 0.0, 0.0)).d < 0.0, "inside the first leg");
    assert!(
        f.sample(v(5.0, 2.0, 0.0)).d < 0.0,
        "inside the crossing leg"
    );
    assert!(f.sample(v(2.0, 2.0, 0.0)).d > 0.0, "rock between them");
    assert_eq!(f.sample(v(5.0, 2.0, 0.0)).leg, 1);
}
