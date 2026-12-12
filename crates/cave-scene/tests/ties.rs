//! A station tie (a cave brought into this one) places the brought-in stations but is no passage: no leg, wall,
//! tube or profile segment is drawn for it. Checked on Plumbline Pit (the vertical-cave guard), tied mid-pitch.

use cave_doc::{Action, ActorId, Document, Field, Kind, Value};
use cave_id::Id;
use cave_scene::{ColorMode, LoftMode, ViewFilter, build, passage_mesh, runs};

/// Plumbline Pit plus a short brought-in survey T1 -> T2 -> T3 (with walls), not tied to anything.
fn plumbline_with_theirs() -> Document {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../cave-survey/tests/golden/PlumblinePit.json"
    );
    let mut json: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
    let shots = json["shots"].as_array_mut().unwrap();
    for (from, to, az) in [("T1", "T2", 90.0), ("T2", "T3", 120.0)] {
        shots.push(
            serde_json::json!({"from": from, "to": to, "distance": 30, "azimuth": az,
            "inclination": -5, "left": 3, "right": 3, "up": 4, "down": 1, "trip": 0}),
        );
    }
    cave_fixture::from_shot_list(&json.to_string(), ActorId(1)).unwrap()
}

fn station(doc: &Document, label: &str) -> Id {
    doc.ids_of(Kind::Station)
        .into_iter()
        .find(|s| doc.entity(*s).unwrap().text(Field::StationLabel) == label)
        .unwrap()
}

fn tie(doc: &mut Document, theirs: &str, yours: &str) -> Id {
    let (t, y, id) = (
        station(doc, theirs),
        station(doc, yours),
        Id::from_name("tie:test"),
    );
    doc.edit(vec![
        Action::Create {
            id,
            kind: Kind::StationTie,
        },
        Action::Set {
            id,
            field: Field::TieStation,
            value: Value::Ref(Some(t)),
        },
        Action::Set {
            id,
            field: Field::TieTo,
            value: Value::Ref(Some(y)),
        },
    ])
    .unwrap();
    id
}

#[test]
fn a_tie_mid_pitch_places_their_cave_and_draws_nothing_of_its_own() {
    let apart = plumbline_with_theirs();
    let mut tied = apart.clone();
    let t = tie(&mut tied, "T1", "A4");
    for adjust in [false, true] {
        let (a, b) = (build(&apart, adjust), build(&tied, adjust));
        let at = |s: &cave_scene::Scene, label: &str| {
            s.stations.iter().find(|x| x.label == label).unwrap().at
        };
        let (t1, a4) = (at(&b, "T1"), at(&b, "A4"));
        for k in 0..3 {
            assert!((t1[k] - a4[k]).abs() < 1e-6, "T1 sits on A4");
        }
        assert_eq!(a.legs.len(), b.legs.len(), "the tie draws no leg");
        assert!(b.legs.iter().all(|l| l.shot != t.to_string()));
        assert_eq!(a.walls.len(), b.walls.len(), "the tie makes no wall");
        assert!(b.walls.iter().flatten().flatten().all(|v| v.is_finite()));
        let mesh = |d: &Document| {
            passage_mesh(
                d,
                adjust,
                ColorMode::Trip,
                false,
                &ViewFilter::default(),
                LoftMode::Full,
            )
        };
        let (ma, mb) = (mesh(&apart), mesh(&tied));
        assert_eq!(ma.indices.len(), mb.indices.len(), "the tie makes no tube");
        assert!(mb.positions.iter().all(|v| v.is_finite()));
        let keys = |d: &Document| {
            let mut r: Vec<_> = runs(d, adjust)
                .into_iter()
                .map(|r| (r.key, r.stations))
                .collect();
            r.sort();
            r
        };
        assert_eq!(keys(&apart), keys(&tied), "the tie adds no profile segment");
    }
}
