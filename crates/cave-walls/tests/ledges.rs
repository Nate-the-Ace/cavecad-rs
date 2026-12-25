//! Ledge lines from sides read twice (`2.5/10`): only near readings, only between stations that both have one, and the
//! walls themselves unmoved.

use cave_doc::ActorId;
use cave_id::Id;
use cave_survey::{StationLrud, extract, resolve};
use cave_walls::{WallInput, ledge_marks, ledge_runs, wall_runs};
use std::collections::{BTreeMap, HashMap};

/// Runs `check` on a cave with the given left near reading put at some of its stations.
fn with_near(file: &str, near: impl Fn(usize) -> bool, check: impl Fn(&WallInput, &WallInput)) {
    let dir = format!(
        "{}/../cave-survey/tests/golden/{file}",
        env!("CARGO_MANIFEST_DIR")
    );
    let text = std::fs::read_to_string(dir).unwrap();
    let doc = cave_fixture::from_shot_list(&text, ActorId(1)).unwrap();
    let ex = extract(&doc);
    let r = resolve(&ex.legs, &ex.fixed);
    let stations: BTreeMap<_, _> = r.stations.iter().map(|(id, p)| (*id, p.pos)).collect();
    let order: Vec<Id> = r.legs.iter().map(|l| l.to).collect();
    let mut lruds: HashMap<Id, StationLrud> = ex.lruds.clone();
    for (i, id) in order.iter().enumerate() {
        if let Some(l) = lruds.get_mut(id).filter(|_| near(i)) {
            l.left_near = l.left.filter(|v| *v > 0.0).map(|v| v / 2.0);
        }
    }
    let input = |lruds| WallInput {
        stations: &stations,
        legs: &r.legs,
        readings: &ex.readings,
        lruds,
        start_lruds: &ex.start_lruds,
        splays: &[],
    };
    check(&input(&ex.lruds), &input(&lruds));
}

#[test]
fn ledges_join_neighbours_and_leave_the_walls_alone() {
    for file in ["PitfallCave.json", "PlumblinePit.json"] {
        with_near(
            file,
            |_| true,
            |plain, ledged| {
                assert!(ledge_runs(plain).left.is_empty() && ledge_marks(plain).is_empty());
                assert_eq!(wall_runs(plain), wall_runs(ledged), "{file}: walls moved");
                let l = ledge_runs(ledged);
                assert!(!l.left.is_empty(), "{file}: no ledge line");
                assert!(l.right.is_empty(), "{file}: no right side was read twice");
                for run in &l.left {
                    assert_eq!(run.points.len(), run.stations.len());
                }
            },
        );
    }
}

#[test]
fn a_ledge_stops_at_a_station_that_did_not_read_one() {
    with_near(
        "PitfallCave.json",
        |i| i % 2 == 0,
        |_, ledged| {
            for run in &ledge_runs(ledged).left {
                for id in &run.stations {
                    assert!(ledged.lruds[id].left_near.is_some());
                }
            }
            assert!(!ledge_marks(ledged).is_empty(), "each still has its mark");
        },
    );
}
