//! The Smooth passage as per-leg rings (the cave void's survey input).

use cave_doc::ActorId;
use cave_id::Id;
use cave_mesh::{ColorMode, LegTube, LoftMode, MeshInput, RingSource, smooth_legs};
use cave_survey::{Vec3, extract, resolve};
use std::collections::{BTreeMap, HashMap};

fn legs_of(file: &str, fill_gaps: bool) -> Vec<LegTube> {
    let path = format!(
        "{}/../cave-survey/tests/golden/{file}",
        env!("CARGO_MANIFEST_DIR")
    );
    let text = std::fs::read_to_string(path).unwrap();
    let doc = cave_fixture::from_shot_list(&text, ActorId(1)).unwrap();
    let ex = extract(&doc);
    let r = resolve(&ex.legs, &ex.fixed);
    let stations: BTreeMap<Id, Vec3> = r.stations.iter().map(|(id, p)| (*id, p.pos)).collect();
    smooth_legs(&MeshInput {
        stations: &stations,
        legs: &r.legs,
        splays: &ex.splays,
        first_arrival_lruds: &ex.first_arrival_lruds,
        start_lruds: &ex.start_lruds,
        station_trip: &ex.station_trip,
        color: ColorMode::Trip,
        loft: LoftMode::Nearest, // smooth_legs always lofts Smooth, whatever is asked
        fill_gaps,
        section_walls: &HashMap::new(),
    })
}

#[test]
fn every_leg_has_rings_of_64_points() {
    let legs = legs_of("PitfallCave.json", true);
    assert!(legs.len() > 50, "Pitfall has many legs, got {}", legs.len());
    for l in &legs {
        assert!(l.rings.len() >= 2, "a leg has both end rings");
        for r in &l.rings {
            assert_eq!(r.len(), 64);
        }
    }
}

#[test]
fn sources_say_measured_or_filled() {
    let without = legs_of("PitfallCave.json", false);
    assert!(
        without
            .iter()
            .all(|l| l.source_from != RingSource::Filled && l.source_to != RingSource::Filled)
    );
    assert!(
        without.iter().all(|l| l.source_from != RingSource::Section),
        "no sketches given"
    );
    let with = legs_of("PitfallCave.json", true);
    assert!(
        with.len() >= without.len(),
        "filling gaps never loses a leg"
    );
}

#[test]
fn a_vertical_cave_gives_legs_too() {
    let legs = legs_of("PlumblinePit.json", true);
    assert!(!legs.is_empty());
}
