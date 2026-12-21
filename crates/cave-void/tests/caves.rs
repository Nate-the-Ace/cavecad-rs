//! cave-void: caves tests.
use cave_doc::ActorId;
use cave_id::Id;
use cave_mesh::{ColorMode, LoftMode, MeshInput, smooth_legs};
use cave_survey::{Vec3, extract, resolve};
use cave_void::build::VoidBuild;
use std::collections::{BTreeMap, HashMap};

fn void_of(file: &str) -> f64 {
    let path = format!(
        "{}/../cave-survey/tests/golden/{file}",
        env!("CARGO_MANIFEST_DIR")
    );
    let doc =
        cave_fixture::from_shot_list(&std::fs::read_to_string(path).unwrap(), ActorId(1)).unwrap();
    let ex = extract(&doc);
    let r = resolve(&ex.legs, &ex.fixed);
    let stations: BTreeMap<Id, Vec3> = r.stations.iter().map(|(id, p)| (*id, p.pos)).collect();
    let legs = smooth_legs(&MeshInput {
        stations: &stations,
        legs: &r.legs,
        splays: &ex.splays,
        first_arrival_lruds: &ex.first_arrival_lruds,
        start_lruds: &ex.start_lruds,
        station_trip: &ex.station_trip,
        color: ColorMode::Trip,
        loft: LoftMode::Smooth,
        fill_gaps: true,
        section_walls: &HashMap::new(),
    });
    let mut b = VoidBuild::new(legs, 0.10, Vec::new(), None);
    while !b.finished() {
        b.step(256);
    }
    b.stats().void_m3
}

#[test]
fn the_test_caves_build() {
    for f in [
        "PitfallCave.json",
        "PlumblinePit.json",
        "StairstepCave.json",
    ] {
        let v = void_of(f);
        assert!(v > 1.0, "{f}: void {v} m³");
    }
}

#[test]
fn an_empty_cave_has_no_void() {
    let mut b = VoidBuild::new(Vec::new(), 0.05, Vec::new(), None);
    while !b.finished() {
        b.step(16);
    }
    assert_eq!(b.stats().void_m3, 0.0);
    assert_eq!(b.total_chunks(), 0);
}
