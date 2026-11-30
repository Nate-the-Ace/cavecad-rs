//! LRUD ticks end where the wall lines are drawn, on the horizontal and the vertical test caves.

use cave_doc::ActorId;
use cave_survey::{extract, resolve};
use cave_walls::{TickSide, WallInput, lrud_ticks, wall_runs};
use std::collections::BTreeMap;

fn check(file: &str) {
    let dir = format!(
        "{}/../cave-survey/tests/golden/{file}",
        env!("CARGO_MANIFEST_DIR")
    );
    let text = std::fs::read_to_string(dir).unwrap();
    let doc = cave_fixture::from_shot_list(&text, ActorId(1)).unwrap();
    let ex = extract(&doc);
    let r = resolve(&ex.legs, &ex.fixed);
    let stations: BTreeMap<_, _> = r.stations.iter().map(|(id, p)| (*id, p.pos)).collect();
    let input = WallInput {
        stations: &stations,
        legs: &r.legs,
        readings: &ex.readings,
        lruds: &ex.lruds,
        start_lruds: &ex.start_lruds,
        splays: &[],
    };
    let walls = wall_runs(&input);
    let ticks = lrud_ticks(&input);
    assert!(!ticks.is_empty(), "{file}: no ticks");
    let on = |runs: &[cave_walls::Run], p: cave_survey::Vec3| {
        runs.iter()
            .flat_map(|r| &r.points)
            .any(|q| (q.x - p.x).abs() < 1e-9 && (q.y - p.y).abs() < 1e-9)
    };
    let (mut lr, mut matched) = (0, 0);
    for t in &ticks {
        assert_eq!(
            t.from, stations[&t.station],
            "{file}: tick starts at its station"
        );
        match t.side {
            TickSide::Left | TickSide::Right => {
                assert!((t.to.z - t.from.z).abs() < 1e-9, "{file}: L/R are level");
                lr += 1;
                let runs = if t.side == TickSide::Left {
                    &walls.left
                } else {
                    &walls.right
                };
                if on(runs, t.to) {
                    matched += 1;
                }
            }
            TickSide::Up => assert!(t.to.z > t.from.z && t.to.x == t.from.x && t.to.y == t.from.y),
            TickSide::Down => {
                assert!(t.to.z < t.from.z && t.to.x == t.from.x && t.to.y == t.from.y)
            }
        }
    }
    // A station whose run held only one point draws no wall line but still has its tick.
    assert!(
        matched * 10 >= lr * 9,
        "{file}: {matched} of {lr} L/R ticks on the walls"
    );
}

#[test]
fn pitfall_ticks_end_on_the_walls() {
    check("PitfallCave.json");
}

#[test]
fn plumbline_pit_ticks_end_on_the_walls() {
    check("PlumblinePit.json");
}

#[test]
fn stairstep_ticks_end_on_the_walls() {
    check("StairstepCave.json");
}
