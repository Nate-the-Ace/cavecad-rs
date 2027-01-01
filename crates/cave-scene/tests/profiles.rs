//! Profiles that go where they are told: ends found and set, and drawings that stay on their legs whatever shows them.

use cave_doc::{ActorId, Document, Field, Kind, Value};
use cave_draw::{add_profile, profile_sketch, remove_profile, set_profile_stops};
use cave_id::{Id, SeqIds};
use cave_scene::{
    ProfileMove, ProfileScene, Sketch, profile_axes, profile_moved, profile_refusal,
    profile_scan_room, profile_scene, profile_sketches_3d, profile_space, profiles, runs,
    survey_scene,
};

fn shot(a: &str, b: &str, d: f64, az: f64, inc: f64) -> String {
    format!(
        r#"{{"from":"{a}","to":"{b}","distance":{d},"azimuth":{az},"inclination":{inc},"up":2,"down":1}}"#
    )
}

fn cave(shots: &[String]) -> Document {
    cave_fixture::from_shot_list(
        &format!(r#"{{"unit":"m","name":"p","shots":[{}]}}"#, shots.join(",")),
        ActorId(1),
    )
    .unwrap()
}

/// A runs A1 to A4 and leads into B; C leaves A2; B5 closes back onto C2.
fn network() -> Document {
    cave(&[
        shot("A1", "A2", 10.0, 90.0, 0.0),
        shot("A2", "A3", 10.0, 90.0, -10.0),
        shot("A3", "A4", 10.0, 80.0, 5.0),
        shot("A4", "B1", 6.0, 90.0, 0.0),
        shot("B1", "B2", 8.0, 100.0, -20.0),
        shot("B2", "B3", 8.0, 90.0, 0.0),
        shot("A2", "C1", 5.0, 0.0, 0.0),
        shot("C1", "C2", 5.0, 0.0, 10.0),
    ])
}

fn st(doc: &Document, label: &str) -> Id {
    doc.ids_of(Kind::Station)
        .into_iter()
        .find(|x| doc.entity(*x).unwrap().text(Field::StationLabel) == label)
        .unwrap_or_else(|| panic!("station {label}"))
}

fn names(p: &ProfileScene) -> String {
    p.stations
        .iter()
        .map(|x| x.label.as_str())
        .collect::<Vec<_>>()
        .join(" ")
}

fn show(doc: &Document, key: &str) -> ProfileScene {
    profile_scene(doc, key, false).unwrap()
}

fn set(doc: &mut Document, key: &str, stops: &[&str]) {
    let stops: Vec<Id> = stops.iter().map(|l| st(doc, l)).collect();
    let a = set_profile_stops(doc, key, &stops).unwrap();
    doc.edit(a).unwrap();
}

fn make(doc: &mut Document, name: &str, stops: &[&str]) -> String {
    let stops: Vec<Id> = stops.iter().map(|l| st(doc, l)).collect();
    let (id, a) = add_profile(doc, &mut SeqIds::new(900), name, &stops).unwrap();
    doc.edit(a).unwrap();
    id.to_string()
}

fn at(p: &ProfileScene, label: &str) -> [f64; 2] {
    let x = p.stations.iter().find(|x| x.label == label).unwrap();
    [x.s, x.z]
}

/// Draws a line on a profile, as the app does.
fn draw(doc: &mut Document, key: &str, kind: &str, pts: &[[f64; 2]], n: u64) -> String {
    let (home, frames) = {
        let sp = profile_space(doc, key, false).unwrap();
        (sp.home(pts), sp.frames.clone())
    };
    let (id, a) =
        profile_sketch(doc, &mut SeqIds::new(n), kind, &home, pts, None, &frames).unwrap();
    doc.edit(a).unwrap();
    id.to_string()
}

fn line<'a>(p: &'a ProfileScene, id: &str) -> Option<&'a Sketch> {
    p.sketches.iter().find(|k| k.id == id)
}

/// Where points are against the station nearest along the band: what "stays on its station" means.
fn off(p: &ProfileScene, label: &str, q: [f64; 2]) -> [f64; 2] {
    let a = at(p, label);
    [q[0] - a[0], q[1] - a[1]]
}

fn near(a: [f64; 2], b: [f64; 2]) -> bool {
    (a[0] - b[0]).abs() < 1e-6 && (a[1] - b[1]).abs() < 1e-6
}

#[test]
fn a_profile_reaches_the_survey_it_leads_into_and_the_one_it_came_from() {
    let doc = network();
    assert_eq!(names(&show(&doc, "A")), "A1 A2 A3 A4 B1");
    assert_eq!(names(&show(&doc, "B")), "A4 B1 B2 B3");
    assert!(show(&doc, "A").auto);
    // stations keep the places the survey's own band has always given them
    assert_eq!(
        at(&show(&doc, "A"), "A1"),
        [0.0, at(&show(&doc, "A"), "A1")[1]]
    );
}

#[test]
fn a_fork_takes_the_shortest_leg() {
    let doc = cave(&[
        shot("A1", "A2", 10.0, 90.0, 0.0),
        shot("A2", "B1", 9.0, 90.0, 0.0),
        shot("A2", "C1", 3.0, 0.0, 80.0),
        shot("B1", "B2", 4.0, 90.0, 0.0),
        shot("C1", "C2", 4.0, 90.0, 0.0),
    ]);
    assert_eq!(names(&show(&doc, "A")), "A1 A2 C1", "by tape, not by plan");
}

#[test]
fn a_later_survey_entered_first_still_ties_in() {
    // B is in the notebook before A: B used to lose A4
    let doc = cave(&[
        shot("B1", "B2", 8.0, 100.0, 0.0),
        shot("B2", "B3", 8.0, 90.0, 0.0),
        shot("A4", "B1", 6.0, 90.0, 0.0),
        shot("A3", "A4", 10.0, 80.0, 0.0),
        shot("A2", "A3", 10.0, 80.0, 0.0),
    ]);
    let b = show(&doc, "B");
    assert_eq!(names(&b), "A4 B1 B2 B3");
    assert!(at(&b, "B1")[0].abs() < 1e-9, "B1 keeps its place");
    assert!((at(&b, "A4")[0] + 6.0).abs() < 1e-9);
}

#[test]
fn a_second_connection_at_the_far_end_shows() {
    let mut s = vec![
        shot("A1", "A2", 10.0, 90.0, 0.0),
        shot("A2", "A3", 10.0, 90.0, 0.0),
        shot("A1", "B1", 5.0, 0.0, 0.0),
        shot("B1", "B2", 20.0, 90.0, 0.0),
    ];
    s.push(shot("B2", "A3", 5.0, 180.0, 0.0));
    assert_eq!(names(&show(&cave(&s), "B")), "A1 B1 B2 A3");
}

#[test]
fn ends_go_where_they_are_set_and_back_again() {
    let mut doc = network();
    let before = show(&doc, "A");
    set(&mut doc, "A", &["A2", "B2"]);
    let p = show(&doc, "A");
    assert_eq!(names(&p), "A2 A3 A4 B1 B2");
    assert!(!p.auto);
    for l in ["A2", "A3", "A4", "B1"] {
        assert!(near(at(&p, l), at(&before, l)), "{l} keeps its place");
    }
    set(&mut doc, "A", &["C2", "A1"]);
    assert_eq!(names(&show(&doc, "A")), "C2 C1 A2 A1");
    set(&mut doc, "A", &["B1", "A1"]);
    let p = show(&doc, "A");
    assert_eq!(names(&p), "B1 A4 A3 A2 A1");
    assert_eq!(at(&p, "B1")[0], 0.0);
    set(&mut doc, "A", &[]);
    assert_eq!(show(&doc, "A"), before);
}

#[test]
fn a_named_profile_goes_anywhere_that_is_joined() {
    let mut doc = network();
    let key = make(&mut doc, "Trunk", &["C2", "B3"]);
    let p = show(&doc, &key);
    assert_eq!(names(&p), "C2 C1 A2 A3 A4 B1 B2 B3");
    assert_eq!((p.name.as_str(), p.auto), ("Trunk", false));
    let all = profiles(&doc, false);
    assert_eq!(all.last().unwrap().name, "Trunk");
    assert_eq!(runs(&doc, false).len(), 3, "surveys only");
    let a = remove_profile(&doc, &key).unwrap();
    doc.edit(a).unwrap();
    assert!(profile_scene(&doc, &key, false).is_none());
}

#[test]
fn a_way_that_is_not_there_is_refused_in_words() {
    let doc = network();
    let s = |l: &[&str]| l.iter().map(|x| st(&doc, x)).collect::<Vec<_>>();
    assert_eq!(profile_refusal(&doc, &s(&["A1", "B3"])), None);
    let r = profile_refusal(&doc, &s(&["A1", "C2", "B1"])).unwrap();
    assert!(r.contains("A1, C2, B1"), "{r}");
}

#[test]
fn a_line_stays_on_its_stations_wherever_the_ends_go() {
    let mut doc = network();
    let p = show(&doc, "A");
    let (a3, a4) = (at(&p, "A3"), at(&p, "A4"));
    let pts = [
        [a3[0] + 2.0, a3[1] + 1.5],
        [a3[0] + 5.0, a3[1] + 2.0],
        [a4[0] - 1.0, a4[1] + 1.2],
    ];
    let id = draw(&mut doc, "A", "wall", &pts, 50);
    let same = |doc: &Document, key: &str| {
        let p = show(doc, key);
        let k = line(&p, &id)
            .unwrap_or_else(|| panic!("{key} shows it"))
            .clone();
        assert!(!k.clipped);
        for (q, w) in k.points.iter().zip(&pts) {
            assert!(near(off(&p, "A3", *q), [w[0] - a3[0], w[1] - a3[1]]));
        }
    };
    same(&doc, "A");
    for ends in [
        ["A2", "B3"],
        ["A3", "A4"],
        ["A3", "B1"],
        ["C2", "B2"],
        ["A1", "A4"],
    ] {
        set(&mut doc, "A", &ends);
        same(&doc, "A");
    }
    let key = make(&mut doc, "Trunk", &["C2", "B3"]);
    same(&doc, &key);
    set(&mut doc, "A", &["A1", "A2"]);
    let p = show(&doc, "A");
    assert!(line(&p, &id).is_none());
    assert_eq!((p.outside, p.unplaced), (1, 0), "left out, and said so");
    set(&mut doc, "A", &[]);
    same(&doc, "A");
}

#[test]
fn walked_the_other_way_a_drawing_is_a_mirror_image_and_never_upside_down() {
    // a level leg, a slope and a pitch: the pitch's two walls must change sides with it
    let mut doc = cave(&[
        shot("A1", "A2", 10.0, 90.0, -15.0),
        shot("A2", "A3", 20.0, 0.0, -90.0),
        shot("A3", "A4", 10.0, 90.0, 0.0),
    ]);
    let p = show(&doc, "A");
    let a2 = at(&p, "A2");
    let ceiling = draw(
        &mut doc,
        "A",
        "wall",
        &[[2.0, a2[1] + 5.0], [8.0, a2[1] + 4.0]],
        50,
    );
    let left = draw(
        &mut doc,
        "A",
        "wall",
        &[[a2[0] - 1.5, a2[1] - 5.0], [a2[0] - 1.0, a2[1] - 15.0]],
        60,
    );
    let was = show(&doc, "A");
    set(&mut doc, "A", &["A4", "A1"]);
    let p = show(&doc, "A");
    let pivot = at(&was, "A2")[0] + at(&p, "A2")[0];
    for id in [&ceiling, &left] {
        for (q, w) in line(&p, id)
            .unwrap()
            .points
            .iter()
            .zip(&line(&was, id).unwrap().points)
        {
            assert!(near(*q, [pivot - w[0], w[1]]), "{q:?} mirrors {w:?}");
        }
    }
    // a line drawn while it is turned round is right again the usual way
    let q = [[1.0, at(&p, "A4")[1] + 3.0], [6.0, at(&p, "A4")[1] + 2.0]];
    let id = draw(&mut doc, "A", "wall", &q, 70);
    set(&mut doc, "A", &[]);
    let p = show(&doc, "A");
    let z = at(&p, "A4")[1];
    let got = &line(&p, &id).unwrap().points;
    assert!((got[0][1] - z - 3.0).abs() < 1e-6 && (got[1][1] - z - 2.0).abs() < 1e-6);
    assert!((at(&p, "A4")[0] - got[0][0] - 1.0).abs() < 1e-6);
}

#[test]
fn a_line_over_an_end_is_cut_at_the_end_station_and_is_whole_elsewhere() {
    let mut doc = network();
    let p = show(&doc, "A");
    let (a2, a4) = (at(&p, "A2"), at(&p, "A4"));
    let pts: Vec<[f64; 2]> = (0..8)
        .map(|i| {
            let f = i as f64 / 7.0;
            [
                a2[0] + 3.0 + f * (a4[0] - a2[0] - 4.0),
                a2[1] + 2.0 + (f * 9.0).sin(),
            ]
        })
        .collect();
    let id = draw(&mut doc, "A", "wall", &pts, 50);
    set(&mut doc, "A", &["A1", "A3"]);
    let p = show(&doc, "A");
    let k = line(&p, &id).unwrap();
    assert!(k.clipped);
    let end = k.points.last().unwrap();
    let a3 = at(&p, "A3");
    // on the line square to the last leg through its last station
    let a2n = at(&p, "A2");
    let d = [a3[0] - a2n[0], a3[1] - a2n[1]];
    let along = ((end[0] - a3[0]) * d[0] + (end[1] - a3[1]) * d[1]) / d[0].hypot(d[1]);
    assert!(along.abs() < 1e-6, "cut {along} m from the end");
    assert_eq!(p.outside, 1);
    // the other side of it, from A3 on
    set(&mut doc, "A", &["A3", "B1"]);
    let p = show(&doc, "A");
    let k = line(&p, &id).unwrap();
    assert!(k.clipped && near(*k.points.last().unwrap(), *pts.last().unwrap()));
    set(&mut doc, "A", &[]);
    let p = show(&doc, "A");
    for (q, w) in line(&p, &id).unwrap().points.iter().zip(&pts) {
        assert!(near(*q, *w), "nothing stored changed");
    }
}

#[test]
fn a_line_over_two_surveys_is_drawn_once_and_shows_on_both() {
    let mut doc = network();
    let key = make(&mut doc, "Trunk", &["A1", "B3"]);
    let p = show(&doc, &key);
    let (a3, b2) = (at(&p, "A3"), at(&p, "B2"));
    let n = 12;
    let pts: Vec<[f64; 2]> = (0..=n)
        .map(|i| {
            let f = i as f64 / n as f64;
            [
                a3[0] + f * (b2[0] - a3[0]),
                a3[1] + 2.5 + f * (b2[1] - a3[1]),
            ]
        })
        .collect();
    let id = draw(&mut doc, &key, "wall", &pts, 50);
    assert_eq!(
        line(&show(&doc, &key), &id).unwrap().points.len(),
        pts.len()
    );
    for k in ["A", "B"] {
        assert!(line(&show(&doc, k), &id).unwrap().clipped, "{k}");
    }
    let d3 = profile_sketches_3d(&doc, false);
    assert_eq!(d3.iter().filter(|x| x.id == id).count(), 1);
    assert_eq!(
        d3.iter().find(|x| x.id == id).unwrap().points.len(),
        pts.len()
    );
    // exported band by band, its length comes out once
    let len = |p: &[[f64; 2]]| -> f64 {
        p.windows(2)
            .map(|w| (w[1][0] - w[0][0]).hypot(w[1][1] - w[0][1]))
            .sum()
    };
    let out: f64 = ["A", "B", "C"]
        .iter()
        .flat_map(|k| survey_scene(&doc, k, false).unwrap().sketches)
        .map(|k| len(&k.points))
        .sum();
    assert!((out - len(&pts)).abs() < 0.6, "{out} of {}", len(&pts));
}

#[test]
fn symbols_and_words_are_never_cut_and_loops_stay_loops() {
    let mut doc = network();
    let p = show(&doc, "A");
    let a3 = at(&p, "A3");
    let sym = draw(
        &mut doc,
        "A",
        "sym-stalactite",
        &[[a3[0] - 0.4, a3[1] + 1.0], [a3[0] + 3.0, a3[1] + 1.0]],
        50,
    );
    let ring: Vec<[f64; 2]> = (0..10)
        .map(|i| {
            let t = i as f64 * std::f64::consts::TAU / 10.0;
            [a3[0] + 4.0 * t.cos(), a3[1] + 1.5 * t.sin()]
        })
        .collect();
    let sp = profile_space(&doc, "A", false).unwrap();
    let (frames, home) = (sp.frames.clone(), sp.home(&ring));
    let (id, a) = profile_sketch(
        &doc,
        &mut SeqIds::new(80),
        "fill-sand",
        &home,
        &ring,
        None,
        &frames,
    )
    .unwrap();
    let a = cave_draw::with_closed(a, true).unwrap();
    doc.edit(a).unwrap();
    set(&mut doc, "A", &["A1", "A3"]);
    let p = show(&doc, "A");
    let k = line(&p, &sym).unwrap();
    assert!(k.points.len() == 2 && (k.points[1][0] - k.points[0][0] - 3.4).abs() < 1e-6);
    let f: Vec<&Sketch> = p
        .sketches
        .iter()
        .filter(|k| k.id == id.to_string())
        .collect();
    assert_eq!(f.len(), 1);
    assert!(f[0].closed && f[0].clipped);
    assert!(
        f[0].points.iter().all(|q| q[0] <= a3[0] + 1.0),
        "{:?}",
        f[0].points
    );
}

#[test]
fn a_line_is_kept_with_the_survey_its_leg_belongs_to() {
    let mut doc = network();
    let key = make(&mut doc, "Trunk", &["C2", "B3"]);
    let p = show(&doc, &key);
    let over = |p: &ProfileScene, a: &str, b: &str| {
        let (x, y) = (at(p, a), at(p, b));
        [
            [x[0] + 0.3 * (y[0] - x[0]), x[1] + 1.0],
            [x[0] + 0.7 * (y[0] - x[0]), y[1] + 1.0],
        ]
    };
    let sp = profile_space(&doc, &key, false).unwrap();
    assert_eq!(sp.home(&over(&p, "C2", "C1")), "C");
    assert_eq!(sp.home(&over(&p, "A2", "A3")), "A");
    assert_eq!(sp.home(&over(&p, "A4", "B1")), "B");
    drop(sp);
    let pts = over(&show(&doc, "A"), "A4", "B1");
    let id = draw(&mut doc, "A", "wall", &pts, 50);
    for k in ["A", "B", key.as_str()] {
        assert!(line(&show(&doc, k), &id).is_some(), "{k}");
    }
}

#[test]
fn scans_keep_their_places_when_the_ends_move() {
    let mut doc = network();
    let whole = profile_scan_room(&doc, "A", false).unwrap();
    assert_eq!(whole.cut, [None, None]);
    set(&mut doc, "A", &["A2", "A3"]);
    let r = profile_scan_room(&doc, "A", false).unwrap();
    for (id, p) in &whole.stations {
        let now = r.stations.iter().chain(&r.beyond).find(|(x, _)| x == id);
        if doc.entity(*id).unwrap().text(Field::StationLabel) != "B1" {
            assert!(near(now.unwrap().1, *p));
        }
    }
    assert!(r.cut[0].is_some() && r.cut[1].is_some());
    // a profile over three surveys, one of them walked backwards
    let key = make(&mut doc, "Trunk", &["C2", "B3"]);
    let r = profile_scan_room(&doc, &key, false).unwrap();
    let p = show(&doc, &key);
    for s in &r.shares {
        let own = show(&doc, &s.run);
        for x in &p.stations[s.span.0..=s.span.1] {
            if own.stations.iter().any(|y| y.label == x.label) && s.run != "A" {
                assert!((at(&own, &x.label)[0] * s.sign + s.shift - x.s).abs() < 1e-6);
            }
        }
    }
    let c = r.shares.iter().find(|s| s.run == "C").unwrap();
    assert_eq!((c.sign, c.span), (-1.0, (0, 2)));
}

#[test]
fn a_deleted_station_never_breaks_a_profile() {
    let mut doc = network();
    let key = make(&mut doc, "Trunk", &["A1", "B2", "B3"]);
    let b3 = st(&doc, "B3");
    let shots: Vec<_> = doc
        .ids_of(Kind::Shot)
        .into_iter()
        .filter(|s| {
            let e = doc.entity(*s).unwrap();
            [Field::ShotFrom, Field::ShotTo]
                .iter()
                .any(|f| e.get(*f) == Value::Ref(Some(b3)))
        })
        .map(|id| cave_doc::Action::Remove {
            id,
            kind: Kind::Shot,
        })
        .collect();
    doc.edit(shots).unwrap();
    doc.edit(vec![cave_doc::Action::Remove {
        id: b3,
        kind: Kind::Station,
    }])
    .unwrap();
    assert_eq!(names(&show(&doc, &key)), "A1 A2 A3 A4 B1 B2");
}

#[test]
fn ends_and_stations_between_move_as_a_person_would_expect() {
    // a ring A1 A2 A3 A4 A5 (closing A5 to A1, the short way), and B leaving A4
    let mut doc = cave(&[
        shot("A1", "A2", 20.0, 0.0, 0.0),
        shot("A2", "A3", 20.0, 90.0, 0.0),
        shot("A3", "A4", 20.0, 180.0, 0.0),
        shot("A4", "A5", 10.0, 270.0, 0.0),
        shot("A5", "A1", 10.0, 270.0, 0.0),
        shot("A4", "B1", 5.0, 90.0, 0.0),
        shot("B1", "B2", 5.0, 90.0, 0.0),
    ]);
    let step = |doc: &mut Document, m: ProfileMove| {
        let stops = profile_moved(doc, "A", m)?;
        let a = set_profile_stops(doc, "A", &stops).unwrap();
        doc.edit(a).unwrap();
        Ok::<String, String>(names(&show(doc, "A")))
    };
    let s = |doc: &Document, l: &str| st(doc, l);
    assert_eq!(
        names(&show(&doc, "A")),
        "A1 A2 A3 A4 A5",
        "the ring opened where it closes"
    );
    let (a4, b1, b2, a5, a2) = (
        s(&doc, "A4"),
        s(&doc, "B1"),
        s(&doc, "B2"),
        s(&doc, "A5"),
        s(&doc, "A2"),
    );
    // shortened, it keeps the way it went, though the ends alone would now go the other way round
    assert_eq!(
        step(&mut doc, ProfileMove::Last(a4)).unwrap(),
        "A1 A2 A3 A4"
    );
    assert_eq!(
        step(&mut doc, ProfileMove::Last(b1)).unwrap(),
        "A1 A2 A3 A4 B1",
        "carried on one leg"
    );
    let p = show(&doc, "A");
    assert_eq!(
        p.next[1]
            .iter()
            .map(|x| x.label.as_str())
            .collect::<Vec<_>>(),
        ["B2"]
    );
    assert_eq!(step(&mut doc, ProfileMove::Turn).unwrap(), "B1 A4 A3 A2 A1");
    assert_eq!(step(&mut doc, ProfileMove::Turn).unwrap(), "A1 A2 A3 A4 B1");
    let held: Vec<Id> = show(&doc, "A").stops[1..]
        .iter()
        .map(|x| x.id.parse().unwrap())
        .collect();
    assert!(held.len() >= 2, "held to the long way");
    assert_eq!(
        step(&mut doc, ProfileMove::Without(held[0])).unwrap(),
        "A1 A5 A4 B1"
    );
    assert_eq!(
        step(&mut doc, ProfileMove::Through(a2)).unwrap(),
        "A1 A2 A3 A4 B1"
    );
    assert_eq!(
        step(&mut doc, ProfileMove::Last(b2)).unwrap(),
        "A1 A2 A3 A4 B1 B2"
    );
    let was = names(&show(&doc, "A"));
    assert!(
        step(&mut doc, ProfileMove::First(b2)).is_err(),
        "one station is no profile"
    );
    assert_eq!(names(&show(&doc, "A")), was);
    assert_eq!(
        step(&mut doc, ProfileMove::First(a5)).unwrap(),
        "A5 A1 A2 A3 A4 B1 B2"
    );
}

/// On the real test caves: every survey's own stations keep the places they had, lines drawn on them come back as
/// drawn under any ends, turned round and in a named profile over the whole way.
#[test]
fn the_test_caves_keep_their_drawings() {
    for name in [
        "PitfallCave.json",
        "PlumblinePit.json",
        "StairstepCave.json",
    ] {
        let path = format!(
            "{}/../cave-survey/tests/golden/{name}",
            env!("CARGO_MANIFEST_DIR")
        );
        let mut doc =
            cave_fixture::from_shot_list(&std::fs::read_to_string(path).unwrap(), ActorId(1))
                .unwrap();
        let keys: Vec<String> = runs(&doc, true).into_iter().map(|r| r.key).collect();
        let mut checked = 0;
        for (i, key) in keys.iter().enumerate() {
            let own = survey_scene(&doc, key, true).unwrap();
            let p = profile_scene(&doc, key, true).unwrap();
            for x in &own.stations {
                let y = p.stations.iter().find(|y| y.id == x.id).unwrap();
                assert!(near([x.s, x.z], [y.s, y.z]), "{name} {key} {}", x.label);
            }
            if own.stations.len() < 3 {
                continue;
            }
            let pts: Vec<[f64; 2]> = own
                .stations
                .iter()
                .map(|x| [x.s + 0.3, x.z + 1.1])
                .collect();
            let (home, frames) = {
                let sp = profile_space(&doc, key, true).unwrap();
                (sp.home(&pts), sp.frames.clone())
            };
            let (id, a) = profile_sketch(
                &doc,
                &mut SeqIds::new(5000 + i as u64),
                "wall",
                &home,
                &pts,
                None,
                &frames,
            )
            .unwrap();
            doc.edit(a).unwrap();
            let id = id.to_string();
            let was = profile_scene(&doc, key, true).unwrap();
            let k = line(&was, &id).unwrap();
            assert!(
                !k.clipped && k.points.iter().zip(&pts).all(|(a, b)| near(*a, *b)),
                "{name} {key}"
            );
            let ids: Vec<Id> = was
                .stations
                .iter()
                .rev()
                .map(|x| x.id.parse().unwrap())
                .collect();
            let turned = profile_moved(&doc, key, ProfileMove::Turn).unwrap();
            assert!(turned.len() <= was.stations.len());
            let a = set_profile_stops(&doc, key, &turned).unwrap();
            doc.edit(a).unwrap();
            let p = profile_scene(&doc, key, true).unwrap();
            let now: Vec<Id> = p.stations.iter().map(|x| x.id.parse().unwrap()).collect();
            assert_eq!(now, ids, "{name} {key}: the same way, turned round");
            {
                let k = line(&p, &id).unwrap();
                let pivot = p.stations[0].s + was.stations.last().unwrap().s;
                for (q, w) in k.points.iter().zip(&pts) {
                    assert!(
                        (q[1] - w[1]).abs() < 1e-6 && (q[0] - (pivot - w[0])).abs() < 1e-6,
                        "{name} {key}: {q:?} mirrors {w:?}"
                    );
                }
                checked += 1;
            }
            let a = set_profile_stops(&doc, key, &[]).unwrap();
            doc.edit(a).unwrap();
            assert!(
                profile_axes(&doc, key, true)
                    .unwrap()
                    .iter()
                    .all(|a| a.along[0].hypot(a.along[1]) > 0.99)
            );
        }
        assert!(checked > 0, "{name}");
    }
}
