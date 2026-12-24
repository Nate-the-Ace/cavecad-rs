//! Sample drawings for the demo caves: seeded, realistic cross-section sketches built from each
//! station's measured outline, so sheets and views have something real-looking to show. Pure (no
//! clock, no OS entropy); the same document and seed always give the same drawings.

pub mod features;
pub mod shape;

use cave_doc::{Action, Document};
use cave_id::{Id, IdSource};
use cave_scene::{ViewFilter, section_at, section_stations, section_trip};
use shape::{Rng, hash, wall};

/// One stroke of a sample section, `[across, up]` metres from the station.
#[derive(Clone, Debug, PartialEq)]
pub struct Stroke {
    /// The palette type (`wall`, `ledge`, `fill-water`, `sym-stalactite`, ...).
    pub kind: String,
    /// Fit points (a symbol has two: where it sits and its aim).
    pub points: Vec<[f64; 2]>,
    /// The curve loops back to its first point.
    pub closed: bool,
}

/// Every stroke of the sample section at one station: the wall through `outline` and its features.
/// Depends only on the station's name (its label, not its id: every copy of a sample cave gets fresh ids, and
/// must still get the same drawings), its outline and `seed`, never on other stations.
pub fn station_strokes(name: &str, outline: &[[f64; 2]], seed: u64) -> Vec<Stroke> {
    if outline.len() < 3 {
        return Vec::new();
    }
    let mut rng = Rng::new(hash(name.trim()) ^ seed);
    let w = wall(outline, &mut rng);
    let mut out = vec![Stroke {
        kind: "wall".into(),
        points: w.clone(),
        closed: true,
    }];
    out.extend(features::features(&w, &mut rng));
    out
}

/// Actions that add a sample section sketch at every station with a measured outline, each filed under
/// the trip that surveyed the station. Apply them with `doc.edit` as one edit.
pub fn sample_sections(doc: &Document, ids: &mut impl IdSource, seed: u64) -> Vec<Action> {
    let filter = ViewFilter::default();
    let mut actions = Vec::new();
    for s in section_stations(doc, true, false, &filter)
        .into_iter()
        .filter(|s| s.outlined)
    {
        let Some(sec) = section_at(doc, true, &s.id, false, &filter) else {
            continue;
        };
        let Ok(station) = s.id.parse::<Id>() else {
            continue;
        };
        let trip = section_trip(doc, true, &s.id);
        for k in station_strokes(&s.label, &sec.outline, seed) {
            let Ok((_, a)) =
                cave_draw::section_sketch(doc, ids, &k.kind, station, &k.points, None, trip)
            else {
                continue;
            };
            if let Ok(a) = cave_draw::with_closed(a, k.closed) {
                actions.extend(a);
            }
        }
    }
    actions
}
