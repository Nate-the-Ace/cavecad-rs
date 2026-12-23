//! The passage for a sheet: floor triangles in plan and survey walls split over and under, on the
//! test caves (Pitfall Cave, Plumbline Pit and Stairstep Cave) and on a made-up crossing.

use cave_doc::{ActorId, Document};
use cave_scene::{SheetPassage, ViewFilter, sheet_passage};

fn load(name: &str) -> Document {
    let path = format!(
        "{}/../cave-survey/tests/golden/{name}",
        env!("CARGO_MANIFEST_DIR")
    );
    cave_fixture::from_shot_list(&std::fs::read_to_string(path).unwrap(), ActorId(1)).unwrap()
}

/// Everything finite, one height and one flag per triangle, the range around every height.
fn sane(p: &SheetPassage) {
    assert_eq!(p.tris.len(), p.tri_z.len());
    assert_eq!(p.tris.len(), p.tri_under.len());
    assert_eq!(p.tris.len(), p.tri_covers.len());
    assert!(p.tris.iter().flatten().flatten().all(|v| v.is_finite()));
    assert!(p.tri_z.iter().all(|z| z.is_finite()));
    let (lo, hi) = p.z_range;
    assert!(lo <= hi && lo.is_finite() && hi.is_finite());
    assert!(p.tri_z.iter().all(|z| *z >= lo && *z <= hi));
    for w in &p.walls {
        assert!(w.pts.len() >= 2, "a wall piece is a line");
        assert!(w.pts.iter().flatten().all(|v| v.is_finite()));
    }
}

fn plan_area(p: &SheetPassage) -> f64 {
    p.tris
        .iter()
        .map(|t| {
            ((t[1][0] - t[0][0]) * (t[2][1] - t[0][1]) - (t[2][0] - t[0][0]) * (t[1][1] - t[0][1]))
                .abs()
                / 2.0
        })
        .sum()
}

#[test]
fn pitfall_cave_gives_a_floor_and_walls_quickly() {
    let doc = load("PitfallCave.json");
    let all = ViewFilter::default();
    let _ = sheet_passage(&doc, true, &all); // the adjustment is cached after the first ask
    let t = std::time::Instant::now();
    let p = sheet_passage(&doc, true, &all);
    let took = t.elapsed();
    eprintln!(
        "Pitfall: {} triangles, {} wall pieces ({} under), floor {:.1}..{:.1} m, area {:.0} m², {:?}",
        p.tris.len(),
        p.walls.len(),
        p.walls.iter().filter(|w| w.under).count(),
        p.z_range.0,
        p.z_range.1,
        plan_area(&p),
        took
    );
    sane(&p);
    assert!(p.tris.len() > 100 && !p.walls.is_empty());
    assert!(p.z_range.1 > p.z_range.0, "Pitfall's floor is not flat");
    assert!(took.as_secs_f64() < 2.0, "took {took:?}");
}

#[test]
fn vertical_caves_open_without_inventing_anything() {
    for name in ["PlumblinePit.json", "StairstepCave.json"] {
        let doc = load(name);
        for adjusted in [false, true] {
            let p = sheet_passage(&doc, adjusted, &ViewFilter::default());
            sane(&p);
            assert!(!p.walls.is_empty(), "{name} has walls");
        }
    }
}

#[test]
fn a_pitch_adds_no_width_in_plan() {
    // One level passage, then the same with a 30 m pitch hung off its end: the pitch's upright
    // walls add (almost) nothing to the floor seen from above, and give it no bearing.
    let level = r#"{"unit":"m","name":"p","trips":[{"name":"t"}],"shots":[
        {"from":"A1","to":"A2","distance":10,"azimuth":0,"inclination":0,"left":1,"right":1,"up":1,"down":1}]}"#;
    let pitched = r#"{"unit":"m","name":"p","trips":[{"name":"t"}],"shots":[
        {"from":"A1","to":"A2","distance":10,"azimuth":0,"inclination":0,"left":1,"right":1,"up":1,"down":1},
        {"from":"A2","to":"A3","distance":30,"azimuth":0,"inclination":-90,"left":1,"right":1,"up":0,"down":0}]}"#;
    let a = sheet_passage(
        &cave_fixture::from_shot_list(level, ActorId(1)).unwrap(),
        false,
        &ViewFilter::default(),
    );
    let b = sheet_passage(
        &cave_fixture::from_shot_list(pitched, ActorId(1)).unwrap(),
        false,
        &ViewFilter::default(),
    );
    sane(&a);
    sane(&b);
    // at most the shaft's own bottom (a 2 m by 2 m ring) beyond the level floor
    assert!(
        plan_area(&b) <= plan_area(&a) + 4.5,
        "{} vs {}",
        plan_area(&b),
        plan_area(&a)
    );
    for t in &b.tris {
        for p in t {
            assert!(
                p[0].abs() <= 1.0 + 1e-6,
                "no width east-west beyond the walls: {p:?}"
            );
        }
    }
}

/// A low passage east along y = 0 (z = 0), and, reached by a 10 m climb at its west end, a high
/// passage running north from the top of the climb, then back south across the low one at x = 10
/// (z = 10). The high passage also starts right over the low one at the climb (x = 0).
const CROSSING: &str = r#"{"unit":"m","name":"x","trips":[{"name":"t","startLrud":{"left":1,"right":1,"up":1,"down":1}}],"shots":[
    {"from":"L0","to":"L1","distance":10,"azimuth":90,"inclination":0,"left":1,"right":1,"up":1,"down":1},
    {"from":"L1","to":"L2","distance":10,"azimuth":90,"inclination":0,"left":1,"right":1,"up":1,"down":1},
    {"from":"L2","to":"L3","distance":10,"azimuth":90,"inclination":0,"left":1,"right":1,"up":1,"down":1},
    {"from":"L0","to":"U0","distance":10,"azimuth":0,"inclination":90,"left":1,"right":1,"up":1,"down":1},
    {"from":"U0","to":"U1","distance":30,"azimuth":0,"inclination":0,"left":1,"right":1,"up":1,"down":1},
    {"from":"U1","to":"U2","distance":10,"azimuth":90,"inclination":0,"left":1,"right":1,"up":1,"down":1},
    {"from":"U2","to":"U3","distance":30,"azimuth":180,"inclination":0,"left":1,"right":1,"up":1,"down":1},
    {"from":"U3","to":"U4","distance":30,"azimuth":180,"inclination":0,"left":1,"right":1,"up":1,"down":1}]}"#;

/// Near the crossing in plan (within the high passage's 1.5 m tube of x = 10, on the low passage).
fn at_crossing(p: [f64; 2]) -> bool {
    (p[0] - 10.0).abs() < 1.2 && p[1].abs() < 1.2
}

#[test]
fn the_lower_passage_runs_under_the_upper_where_they_cross() {
    let doc = cave_fixture::from_shot_list(CROSSING, ActorId(1)).unwrap();
    let p = sheet_passage(&doc, false, &ViewFilter::default());
    sane(&p);
    // walls: the low passage's walls (y = ±1) are under at the crossing and where the high
    // passage sets off north over them at the climb; nothing else is
    let under: Vec<_> = p
        .walls
        .iter()
        .filter(|w| w.under && w.pts.iter().all(|q| q[0] > 5.0))
        .collect();
    assert!(!under.is_empty(), "some wall runs under the high passage");
    for w in p.walls.iter().filter(|w| w.under) {
        for q in &w.pts {
            let crossing = (q[0] - 10.0).abs() <= 1.6;
            let climb = q[0].abs() <= 1.6;
            assert!(
                (crossing || climb) && (q[1].abs() - 1.0).abs() < 0.2,
                "only the low walls inside the high tube are under: {q:?}"
            );
        }
    }
    let under_len: f64 = under
        .iter()
        .flat_map(|w| w.pts.windows(2))
        .map(|s| (s[1][0] - s[0][0]).hypot(s[1][1] - s[0][1]))
        .sum();
    assert!(
        under_len > 2.0,
        "both low walls cross the 3 m tube: {under_len}"
    );
    // the high passage's walls (x = 9 and 11 near y = 0) are in the open
    assert!(
        p.walls
            .iter()
            .filter(|w| !w.under)
            .any(|w| w.pts.iter().any(
                |q| ((q[0] - 9.0).abs() < 0.2 || (q[0] - 11.0).abs() < 0.2) && q[1].abs() < 1.0
            )),
        "the high walls over the crossing are drawn in the open"
    );
    // floor: the low floor at the crossing is under, the high floor there is not
    let mut low_under = 0;
    for ((t, z), u) in p.tris.iter().zip(&p.tri_z).zip(&p.tri_under) {
        let mid = [
            (t[0][0] + t[1][0] + t[2][0]) / 3.0,
            (t[0][1] + t[1][1] + t[2][1]) / 3.0,
        ];
        if *z > 5.0 {
            assert!(!u, "the high floor is never under: {mid:?}");
        } else if at_crossing(mid) && (mid[0] - 10.0).abs() < 1.0 {
            assert!(u, "the low floor under the high passage: {mid:?} z {z}");
            low_under += 1;
        } else if (mid[0] - 10.0).abs() > 3.0 && mid[0] > 3.0 {
            assert!(!u, "the low floor away from the crossing is open: {mid:?}");
        }
    }
    assert!(low_under > 0);
    assert!(p.z_range.0 < 0.0 && p.z_range.1 > 8.0, "{:?}", p.z_range);
}

#[test]
fn the_same_cave_gives_the_same_passage() {
    for doc in [
        load("PitfallCave.json"),
        cave_fixture::from_shot_list(CROSSING, ActorId(1)).unwrap(),
    ] {
        let a = sheet_passage(&doc, true, &ViewFilter::default());
        let b = sheet_passage(&doc, true, &ViewFilter::default());
        assert_eq!(a, b);
        assert_eq!(
            serde_json::to_string(&a).unwrap(),
            serde_json::to_string(&b).unwrap()
        );
    }
}

#[test]
fn hidden_walls_and_trips_leave_nothing() {
    let doc = cave_fixture::from_shot_list(CROSSING, ActorId(1)).unwrap();
    let no_walls = ViewFilter {
        hidden_types: ["passage-wall".to_string()].into(),
        ..ViewFilter::default()
    };
    let p = sheet_passage(&doc, false, &no_walls);
    assert!(p.walls.is_empty() && !p.tris.is_empty());
    let trip = doc.ids_of(cave_doc::Kind::Trip)[0].to_string();
    let none = ViewFilter {
        hidden_trips: [trip].into(),
        ..ViewFilter::default()
    };
    let p = sheet_passage(&doc, false, &none);
    assert!(p.walls.is_empty() && p.tris.is_empty());
    assert_eq!(p.z_range, (0.0, 0.0));
    assert!(
        sheet_passage(&Document::new(ActorId(1)), true, &ViewFilter::default())
            == SheetPassage::default()
    );
}
