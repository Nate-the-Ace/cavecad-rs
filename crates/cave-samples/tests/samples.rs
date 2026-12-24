//! Sample sections on the synthetic test caves.

use cave_doc::{ActorId, Document};
use cave_id::SeqIds;
use cave_samples::{sample_sections, station_strokes};
use cave_scene::{ViewFilter, section_at, section_stations};
use std::collections::BTreeMap;

fn cave(name: &str) -> Document {
    let path = format!(
        "{}/../cave-survey/tests/golden/{name}.json",
        env!("CARGO_MANIFEST_DIR")
    );
    cave_fixture::from_shot_list(&std::fs::read_to_string(path).unwrap(), ActorId(1)).unwrap()
}

fn with_samples(name: &str) -> Document {
    let mut doc = cave(name);
    let actions = sample_sections(&doc, &mut SeqIds::new(99), 1);
    doc.edit(actions).unwrap();
    doc
}

/// One sketch: kind, points rounded to 0.1 mm, closed.
type Sketch = (String, Vec<[i64; 2]>, bool);

fn round(points: &[[f64; 2]]) -> Vec<[i64; 2]> {
    points
        .iter()
        .map(|p| [(p[0] * 1e4).round() as i64, (p[1] * 1e4).round() as i64])
        .collect()
}

/// label -> sorted sketches
fn sketches(doc: &Document) -> BTreeMap<String, Vec<Sketch>> {
    let f = ViewFilter::default();
    let mut out = BTreeMap::new();
    for s in section_stations(doc, true, false, &f) {
        let sec = section_at(doc, true, &s.id, false, &f).unwrap();
        let mut v: Vec<_> = sec
            .sketches
            .iter()
            .map(|k| (k.kind.clone(), round(&k.points), k.closed))
            .collect();
        v.sort();
        out.insert(sec.label, v);
    }
    out
}

#[test]
fn every_outlined_pitfall_station_gets_a_wall_through_its_measured_outline() {
    let doc = with_samples("PitfallCave");
    let f = ViewFilter::default();
    let mut walls = 0;
    for s in section_stations(&doc, true, false, &f)
        .into_iter()
        .filter(|s| s.outlined)
    {
        let sec = section_at(&doc, true, &s.id, false, &f).unwrap();
        let wall = sec
            .sketches
            .iter()
            .find(|k| k.kind == "wall")
            .unwrap_or_else(|| panic!("{} has no wall", sec.label));
        assert!(wall.closed);
        for v in &sec.outline {
            assert!(
                wall.points
                    .iter()
                    .any(|p| (p[0] - v[0]).abs() < 1e-3 && (p[1] - v[1]).abs() < 1e-3),
                "{}: wall misses {v:?}",
                sec.label
            );
        }
        walls += 1;
    }
    assert!(walls > 20, "only {walls} walls");
}

#[test]
fn pitfall_shows_each_feature_group() {
    let doc = with_samples("PitfallCave");
    let kinds: Vec<String> = sketches(&doc)
        .values()
        .flatten()
        .map(|(k, _, _)| k.clone())
        .collect();
    let any = |ks: &[&str]| ks.iter().any(|k| kinds.iter().any(|x| x == k));
    assert!(any(&["ledge"]), "no ledge");
    assert!(any(&["fill-water"]), "no water");
    assert!(any(&["fill-blocks", "fill-debris"]), "no breakdown");
    assert!(any(&["fill-sand", "fill-clay"]), "no sediment");
    assert!(
        any(&["sym-stalactite", "sym-stalagmite", "flowstone", "dripline"]),
        "no formations"
    );
}

#[test]
fn the_same_cave_gets_the_same_sketches() {
    assert_eq!(
        sketches(&with_samples("PitfallCave")),
        sketches(&with_samples("PitfallCave"))
    );
}

/// Every copy of a sample cave gets fresh ids (`open_demo`), so the drawings must follow the station's name, not its
/// id: two Pitfall Caves on the shelf once showed 2 and 10 sketches at B14.
#[test]
fn copies_with_fresh_ids_get_the_same_sketches() {
    let path = format!(
        "{}/../cave-survey/tests/golden/PitfallCave.json",
        env!("CARGO_MANIFEST_DIR")
    );
    let text = std::fs::read_to_string(path).unwrap();
    let copy = |ns: u64| {
        let mut doc =
            cave_fixture::from_shot_list_with(&text, ActorId(1), &mut SeqIds::new(ns)).unwrap();
        let actions = sample_sections(&doc, &mut SeqIds::new(ns + 1), 1);
        doc.edit(actions).unwrap();
        sketches(&doc)
    };
    let first = copy(0x1000);
    for ns in [0x2000, 0xabcd_ef00, 0x9e37_79b9_7f4a_7c15] {
        assert_eq!(first, copy(ns), "a copy with ids {ns:x}");
    }
}

#[test]
fn a_stations_strokes_depend_only_on_that_station() {
    let plain = cave("PitfallCave");
    let doc = with_samples("PitfallCave");
    let f = ViewFilter::default();
    for s in section_stations(&plain, true, false, &f)
        .into_iter()
        .filter(|s| s.outlined)
    {
        let sec = section_at(&plain, true, &s.id, false, &f).unwrap();
        let mut alone: Vec<_> = station_strokes(&s.label, &sec.outline, 1)
            .into_iter()
            .map(|k| (k.kind, round(&k.points), k.closed))
            .collect();
        let after = section_at(&doc, true, &s.id, false, &f).unwrap();
        let mut stored: Vec<_> = after
            .sketches
            .iter()
            .map(|k| (k.kind.clone(), round(&k.points), k.closed))
            .collect();
        alone.sort();
        stored.sort();
        assert_eq!(alone, stored, "{}", sec.label);
    }
}

#[test]
fn vertical_caves_get_sane_sketches() {
    let f = ViewFilter::default();
    for name in ["PlumblinePit", "StairstepCave"] {
        let doc = with_samples(name);
        let mut walls = 0;
        for s in section_stations(&doc, true, false, &f) {
            let sec = section_at(&doc, true, &s.id, false, &f).unwrap();
            let has_wall = sec.sketches.iter().any(|k| k.kind == "wall");
            assert!(
                has_wall || !s.outlined,
                "{name} {} outlined but no wall",
                sec.label
            );
            walls += usize::from(has_wall);
            for k in &sec.sketches {
                // finite and within a kilometre of the station (a NaN fails is_finite)
                assert!(
                    k.points.iter().all(|p| p[0].is_finite()
                        && p[1].is_finite()
                        && p[0].abs() < 1000.0
                        && p[1].abs() < 1000.0),
                    "{name} {}",
                    sec.label
                );
            }
        }
        assert!(walls > 0, "{name} got no walls");
    }
}
