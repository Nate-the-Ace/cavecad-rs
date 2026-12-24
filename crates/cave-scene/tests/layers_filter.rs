//! What shows follows the layers and trips stored in the cave (`ViewFilter::from_doc`): a hidden layer, trip or
//! trip-on-layer leaves its things out of every scene, a hidden default layer of a derived drawing (LRUD, survey
//! walls, closures) leaves that drawing out, and a locked layer's things are flagged so picking skips them. Checked
//! on a level two-trip cave and on a vertical (pitch) cave.

use cave_doc::{Action, ActorId, Document, Field, Kind, Value};
use cave_id::{Id, SeqIds};
use cave_layers::{
    LayerError, default_layer_id, new_from, set_lock, set_show, set_trip_layer_show, set_trip_lock,
    set_trip_show,
};
use cave_scene::{
    ColorMode, LegStyle, LoftMode, ViewFilter, build, build_filtered, map_frames, map_lines_3d,
    map_lines_3d_filtered, map_sections, passage_legs, passage_mesh, profile_frames,
    profile_scene_filtered, runs, section_at,
};

/// T1 surveys A-B (LRUD, a splay), T2 surveys B-C.
const LEVEL: &str = r#"{"unit":"m","name":"level","trips":[{"name":"T1"},{"name":"T2"}],"shots":[
    {"from":"A","to":"B","distance":10,"azimuth":0,"inclination":0,"left":1,"right":1,"trip":0},
    {"from":"B","to":"","distance":3,"azimuth":225,"inclination":0,"splay":true,"trip":0},
    {"from":"B","to":"C","distance":10,"azimuth":90,"inclination":0,"left":1,"right":1,"trip":1}]}"#;

/// A pitch: T1 drops A-B straight down (no bearing), T2 walks B-C along the floor.
const PITCH: &str = r#"{"unit":"m","name":"pitch","trips":[{"name":"T1"},{"name":"T2"}],"shots":[
    {"from":"A","to":"B","distance":20,"azimuth":0,"inclination":-90,"left":1,"right":1,"up":1,"down":1,"trip":0},
    {"from":"B","to":"","distance":3,"azimuth":225,"inclination":0,"splay":true,"trip":0},
    {"from":"B","to":"C","distance":10,"azimuth":90,"inclination":0,"left":1,"right":1,"trip":1}]}"#;

struct Cave {
    doc: Document,
    t1: Id,
    t2: Id,
    /// A wall drawn on T1, a wall on T2, a ledge on T1.
    wall1: Id,
    wall2: Id,
    ledge1: Id,
    /// A section wall at B on T1.
    section1: Id,
}

fn trip(doc: &Document, name: &str) -> Id {
    doc.ids_of(Kind::Trip)
        .into_iter()
        .find(|&t| doc.entity(t).unwrap().text(Field::TripName) == name)
        .unwrap()
}

fn station(doc: &Document, label: &str) -> Id {
    doc.ids_of(Kind::Station)
        .into_iter()
        .find(|&id| doc.entity(id).unwrap().text(Field::StationLabel) == label)
        .unwrap()
}

fn on_trip(doc: &mut Document, id: Id, trip: Id) {
    doc.edit(vec![Action::Set {
        id,
        field: Field::FeatureTrip,
        value: Value::Ref(Some(trip)),
    }])
    .unwrap();
}

fn line(doc: &mut Document, seq: u64, kind: &str, pts: &[[f64; 2]], trip: Id) -> Id {
    let frames = map_frames(doc, false);
    let (id, a) =
        cave_draw::map_line(doc, &mut SeqIds::new(seq), kind, pts, None, &frames).unwrap();
    doc.edit(a).unwrap();
    on_trip(doc, id, trip);
    id
}

fn cave(text: &str) -> Cave {
    let mut doc = cave_fixture::from_shot_list(text, ActorId(1)).unwrap();
    let (t1, t2) = (trip(&doc, "T1"), trip(&doc, "T2"));
    // Both caves put B-C 10 m east of B on the same level; T1's lines lie by B, T2's along B-C.
    let b = cave_scene::build(&doc, false)
        .stations
        .iter()
        .find(|s| s.label == "B")
        .unwrap()
        .at;
    let wall1 = line(
        &mut doc,
        1000,
        "wall",
        &[[b[0] - 1.0, b[1] - 2.0], [b[0] - 1.0, b[1] - 0.5]],
        t1,
    );
    let wall2 = line(
        &mut doc,
        2000,
        "wall",
        &[[b[0] + 2.0, b[1] + 1.0], [b[0] + 8.0, b[1] + 1.0]],
        t2,
    );
    let ledge1 = line(
        &mut doc,
        3000,
        "ledge",
        &[[b[0] + 1.0, b[1] - 1.5], [b[0] + 1.0, b[1] - 0.5]],
        t1,
    );
    let at = station(&doc, "B");
    let ring: Vec<[f64; 2]> = (0..8)
        .map(|i| {
            let a = std::f64::consts::TAU * i as f64 / 8.0;
            [a.cos(), a.sin()]
        })
        .collect();
    let (section1, a) = cave_draw::section_sketch(
        &doc,
        &mut SeqIds::new(4000),
        "wall",
        at,
        &ring,
        None,
        Some(t1),
    )
    .unwrap();
    doc.edit(a).unwrap();
    Cave {
        doc,
        t1,
        t2,
        wall1,
        wall2,
        ledge1,
        section1,
    }
}

fn run(doc: &mut Document, f: impl FnOnce(&Document) -> Result<Vec<Action>, LayerError>) {
    let a = f(doc).unwrap();
    doc.edit(a).unwrap();
}

fn caves() -> [(&'static str, Cave); 2] {
    [("level", cave(LEVEL)), ("pitch", cave(PITCH))]
}

fn shown_lines(doc: &Document) -> Vec<String> {
    let mut v: Vec<String> = map_lines_3d_filtered(doc, false, &ViewFilter::from_doc(doc))
        .into_iter()
        .map(|l| l.id)
        .collect();
    v.sort();
    v
}

fn shot_trip(doc: &Document, shot: &str) -> Option<Id> {
    doc.ids_of(Kind::Shot)
        .into_iter()
        .find(|s| s.to_string() == shot)
        .and_then(|s| doc.entity(s).unwrap().reference(Field::ShotTrip))
}

/// The scene as JSON without the fields layers added (`locked`), to compare with a build that knows no layers.
fn scene_json(s: &cave_scene::Scene) -> serde_json::Value {
    let mut v = serde_json::to_value(s).unwrap();
    v.as_object_mut().unwrap().remove("locked");
    v
}

fn golden(name: &str) -> Document {
    let path = format!(
        "{}/../cave-survey/tests/golden/{name}.json",
        env!("CARGO_MANIFEST_DIR")
    );
    cave_fixture::from_shot_list(&std::fs::read_to_string(path).unwrap(), ActorId(1)).unwrap()
}

#[test]
fn the_real_test_caves_draw_the_same_whatever_layers_have_nothing_on_them() {
    for name in ["PitfallCave", "PlumblinePit", "StairstepCave"] {
        let mut doc = golden(name);
        let old = build(&doc, true);
        assert!(!old.legs.is_empty(), "{name}");
        let same = build_filtered(&doc, true, &ViewFilter::from_doc(&doc));
        assert_eq!(
            scene_json(&same),
            scene_json(&old),
            "{name}: nothing stored"
        );
        // switches on layers the survey draws nothing on make a filter that is not empty, and change nothing
        run(&mut doc, |d| {
            set_show(d, default_layer_id("fill-sand"), false)
        });
        run(&mut doc, |d| set_lock(d, default_layer_id("wall"), true));
        let f = ViewFilter::from_doc(&doc);
        assert!(!f.is_empty() && !f.nothing_locked(), "{name}");
        let s = build_filtered(&doc, true, &f);
        assert_eq!(scene_json(&s), scene_json(&old), "{name}: unrelated layers");
        assert!(s.locked.is_empty(), "{name}");
    }
}

#[test]
fn nothing_hidden_gives_the_same_scene_as_the_old_empty_filter() {
    for (name, c) in caves() {
        let f = ViewFilter::from_doc(&c.doc);
        assert_eq!(
            build_filtered(&c.doc, false, &f),
            build_filtered(&c.doc, false, &ViewFilter::default()),
            "{name}"
        );
        assert_eq!(
            map_lines_3d_filtered(&c.doc, false, &f),
            map_lines_3d(&c.doc, false),
            "{name}"
        );
        assert_eq!(
            map_sections(&c.doc, false, &f),
            map_sections(&c.doc, false, &ViewFilter::default()),
            "{name}"
        );
        assert_eq!(
            map_lines_3d(&c.doc, false).len(),
            3,
            "{name}: all three lines are placed"
        );
    }
}

#[test]
fn hiding_the_walls_layer_removes_wall_features_only() {
    for (name, mut c) in caves() {
        let before = build_filtered(&c.doc, false, &ViewFilter::from_doc(&c.doc));
        run(&mut c.doc, |d| set_show(d, default_layer_id("wall"), false));
        assert_eq!(shown_lines(&c.doc), vec![c.ledge1.to_string()], "{name}");
        let f = ViewFilter::from_doc(&c.doc);
        assert_eq!(
            build_filtered(&c.doc, false, &f),
            before,
            "{name}: the survey is untouched"
        );
        // Plan, Profile and Section drawings are on separate layers: the section wall stays
        let sec = section_at(&c.doc, false, &station(&c.doc, "B").to_string(), false, &f);
        assert!(
            sec.is_some_and(|s| !s.sketches.is_empty()),
            "{name}: the section wall is on the Sections Wall layer"
        );
        assert!(!map_sections(&c.doc, false, &f).is_empty(), "{name}");
        // hiding the Sections Wall layer hides it, and only it
        run(&mut c.doc, |d| {
            set_show(d, default_layer_id("section|wall"), false)
        });
        let f = ViewFilter::from_doc(&c.doc);
        let sec = section_at(&c.doc, false, &station(&c.doc, "B").to_string(), false, &f);
        assert!(sec.is_none_or(|s| s.sketches.is_empty()), "{name}");
        assert!(map_sections(&c.doc, false, &f).is_empty(), "{name}");
        assert_eq!(shown_lines(&c.doc), vec![c.ledge1.to_string()], "{name}");
    }
}

#[test]
fn hiding_a_trip_removes_its_legs_splays_and_features() {
    for (name, mut c) in caves() {
        let t1 = c.t1;
        run(&mut c.doc, |d| set_trip_show(d, t1, false));
        let f = ViewFilter::from_doc(&c.doc);
        let s = build_filtered(&c.doc, false, &f);
        assert_eq!(s.legs.len(), 1, "{name}: only T2's leg");
        assert_eq!(shot_trip(&c.doc, &s.legs[0].shot), Some(c.t2), "{name}");
        assert!(s.splays.is_empty(), "{name}: the splay was T1's");
        assert_eq!(shown_lines(&c.doc), vec![c.wall2.to_string()], "{name}");
        assert!(
            map_sections(&c.doc, false, &f).is_empty(),
            "{name}: T1's section wall"
        );
    }
}

#[test]
fn hiding_a_trip_on_one_layer_removes_only_that_trips_things_there() {
    for (name, mut c) in caves() {
        let t1 = c.t1;
        let all = build_filtered(&c.doc, false, &ViewFilter::from_doc(&c.doc));
        run(&mut c.doc, |d| {
            set_trip_layer_show(d, t1, default_layer_id("wall"), false)
        });
        let mut want = vec![c.wall2.to_string(), c.ledge1.to_string()];
        want.sort();
        assert_eq!(shown_lines(&c.doc), want, "{name}");
        let f = ViewFilter::from_doc(&c.doc);
        assert_eq!(
            build_filtered(&c.doc, false, &f),
            all,
            "{name}: T1's legs still show"
        );
        // T1 on its centreline: T1's leg goes, T2's stays, the splay (Splays layer) stays
        run(&mut c.doc, |d| {
            set_trip_layer_show(d, t1, default_layer_id("centerline"), false)
        });
        let s = build_filtered(&c.doc, false, &ViewFilter::from_doc(&c.doc));
        assert_eq!(s.legs.len(), 1, "{name}");
        assert_eq!(shot_trip(&c.doc, &s.legs[0].shot), Some(c.t2), "{name}");
        assert_eq!(s.splays.len(), all.splays.len(), "{name}");
    }
}

#[test]
fn hiding_a_derived_drawings_default_layer_removes_that_drawing() {
    for (name, mut c) in caves() {
        let all = build_filtered(&c.doc, false, &ViewFilter::from_doc(&c.doc));
        assert!(
            !all.lrud.is_empty() && !all.walls.is_empty() && !all.splays.is_empty(),
            "{name}"
        );
        assert!(all.station_marks && all.labels, "{name}");
        for key in [
            "lrud",
            "passage-wall",
            "splay",
            "centerline",
            "station",
            "label",
        ] {
            run(&mut c.doc, |d| set_show(d, default_layer_id(key), false));
        }
        let s = build_filtered(&c.doc, false, &ViewFilter::from_doc(&c.doc));
        assert!(s.lrud.is_empty(), "{name}: LRUD");
        assert!(
            s.walls.is_empty()
                && s.shading.walls_over.is_empty()
                && s.shading.walls_under.is_empty(),
            "{name}: survey walls"
        );
        assert!(s.splays.is_empty(), "{name}: splays");
        assert!(
            !s.legs.iter().any(|l| l.style == LegStyle::New),
            "{name}: centreline"
        );
        assert!(!s.station_marks && !s.labels, "{name}: markers and labels");
        assert_eq!(
            s.stations.len(),
            all.stations.len(),
            "{name}: stations stay for picking"
        );
        assert_eq!(
            shown_lines(&c.doc).len(),
            3,
            "{name}: drawn things are on their own layers"
        );
    }
}

#[test]
fn a_locked_layers_things_are_flagged_and_still_drawn() {
    for (name, mut c) in caves() {
        run(&mut c.doc, |d| set_lock(d, default_layer_id("wall"), true));
        let f = ViewFilter::from_doc(&c.doc);
        let lines = map_lines_3d_filtered(&c.doc, false, &f);
        assert_eq!(lines.len(), 3, "{name}: locked things still draw");
        for l in &lines {
            assert_eq!(l.locked, l.kind == "wall", "{name}: {}", l.kind);
        }
        assert!(
            map_sections(&c.doc, false, &f)
                .iter()
                .flat_map(|m| &m.sketches)
                .all(|s| !s.locked),
            "{name}: the section wall is on its own view's layer, not locked"
        );
        run(&mut c.doc, |d| {
            set_lock(d, default_layer_id("section|wall"), true)
        });
        let f = ViewFilter::from_doc(&c.doc);
        assert!(
            map_sections(&c.doc, false, &f)
                .iter()
                .flat_map(|m| &m.sketches)
                .all(|s| s.locked),
            "{name}: the section wall is locked on Sections › Wall"
        );
        let s = build_filtered(&c.doc, false, &f);
        assert!(s.locked.is_empty(), "{name}: no survey thing is locked yet");
        // a locked trip locks its shots and its drawn things
        let t2 = c.t2;
        run(&mut c.doc, |d| set_trip_lock(d, t2, true));
        let f = ViewFilter::from_doc(&c.doc);
        let s = build_filtered(&c.doc, false, &f);
        let t2_leg = s
            .legs
            .iter()
            .find(|l| shot_trip(&c.doc, &l.shot) == Some(t2))
            .unwrap();
        assert!(s.locked.contains(&t2_leg.shot), "{name}");
        assert!(
            s.legs
                .iter()
                .filter(|l| shot_trip(&c.doc, &l.shot) != Some(t2))
                .all(|l| !s.locked.contains(&l.shot)),
            "{name}"
        );
        // locking the Stations layer locks every station
        run(&mut c.doc, |d| {
            set_lock(d, default_layer_id("station"), true)
        });
        let s = build_filtered(&c.doc, false, &ViewFilter::from_doc(&c.doc));
        assert!(
            s.stations.iter().all(|st| s.locked.contains(&st.id)),
            "{name}"
        );
    }
}

#[test]
fn a_layer_of_your_own_hides_and_locks_what_was_moved_onto_it() {
    for (name, mut c) in caves() {
        let own = Id::from_u128(0xABCD);
        let w1 = c.wall1;
        run(&mut c.doc, |d| new_from(d, &[w1], "Upper walls", own));
        run(&mut c.doc, |d| set_lock(d, own, true));
        let lines = map_lines_3d_filtered(&c.doc, false, &ViewFilter::from_doc(&c.doc));
        for l in &lines {
            assert_eq!(l.locked, l.id == w1.to_string(), "{name}");
        }
        run(&mut c.doc, |d| set_show(d, own, false));
        let mut want = vec![c.wall2.to_string(), c.ledge1.to_string()];
        want.sort();
        assert_eq!(shown_lines(&c.doc), want, "{name}");
    }
}

#[test]
fn the_filter_agrees_with_cave_layers_for_every_thing() {
    for (name, mut c) in caves() {
        let (t1, t2) = (c.t1, c.t2);
        run(&mut c.doc, |d| {
            set_trip_layer_show(d, t1, default_layer_id("wall"), false)
        });
        run(&mut c.doc, |d| set_lock(d, default_layer_id("ledge"), true));
        run(&mut c.doc, |d| set_trip_lock(d, t2, true));
        run(&mut c.doc, |d| {
            set_show(d, default_layer_id("splay"), false)
        });
        let f = ViewFilter::from_doc(&c.doc);
        let things: Vec<Id> = [Kind::Feature, Kind::Shot, Kind::Station]
            .iter()
            .flat_map(|k| c.doc.ids_of(*k))
            .collect();
        assert!(things.contains(&c.section1));
        for id in things {
            assert_eq!(
                f.thing_shown(&c.doc, id),
                cave_layers::shows(&c.doc, id),
                "{name} {id}"
            );
            assert_eq!(
                f.thing_locked(&c.doc, id),
                cave_layers::locked(&c.doc, id),
                "{name} {id}"
            );
        }
    }
}

#[test]
fn hides_sent_by_an_older_viewer_are_still_read() {
    let f: ViewFilter =
        serde_json::from_str(r#"{"hidden_types":["wall"],"hidden_trips":["x"]}"#).unwrap();
    assert!(!f.type_shown("wall") && f.type_shown("ledge"));
    assert!(f.hidden_trips.contains("x"));
}

/// The run with the most stations on the band, and its length.
fn longest_run(doc: &Document) -> (String, f64) {
    let r = runs(doc, false)
        .into_iter()
        .max_by_key(|r| r.stations)
        .unwrap();
    assert!(r.stations >= 2 && r.length > 0.0, "{r:?}");
    (r.key, r.length)
}

fn profile_line(doc: &mut Document, seq: u64, kind: &str, trip: Id) -> Id {
    let (key, len) = longest_run(doc);
    let frames = profile_frames(doc, &key, false).unwrap();
    let (id, a) = cave_draw::profile_sketch(
        doc,
        &mut SeqIds::new(seq),
        kind,
        &key,
        &[[len * 0.25, 1.0], [len * 0.75, 1.0]],
        None,
        &frames,
    )
    .unwrap();
    doc.edit(a).unwrap();
    on_trip(doc, id, trip);
    id
}

#[test]
fn a_removed_layer_of_your_own_no_longer_counts() {
    for (name, mut c) in caves() {
        let own = Id::from_u128(0xBEEF);
        let w1 = c.wall1;
        run(&mut c.doc, |d| new_from(d, &[w1], "Gone", own));
        run(&mut c.doc, |d| set_show(d, own, false));
        assert!(
            ViewFilter::from_doc(&c.doc).hidden_layers.contains(&own),
            "{name}"
        );
        run(&mut c.doc, |d| cave_layers::delete_own(d, own));
        let f = ViewFilter::from_doc(&c.doc);
        assert!(!f.hidden_layers.contains(&own), "{name}");
        assert!(f.is_empty(), "{name}: nothing else is hidden");
        assert!(f.thing_shown(&c.doc, w1), "{name}: back on Walls, shown");
    }
}

/// Marks the cave's splay as a sweep shot and adds a classed splay at B.
fn with_sweep_and_feature(doc: &mut Document) -> (Id, Id) {
    let splay = doc
        .ids_of(Kind::Shot)
        .into_iter()
        .find(|s| doc.entity(*s).unwrap().flag(Field::ShotSplay))
        .unwrap();
    let e = doc.entity(splay).unwrap();
    let (from, trip) = (e.reference(Field::ShotFrom), e.reference(Field::ShotTrip));
    let feat = Id::from_u128(0xFEA7);
    doc.edit(vec![
        Action::Set {
            id: splay,
            field: Field::ShotSweep,
            value: Value::Text("ring-1".into()),
        },
        Action::Create {
            id: feat,
            kind: Kind::Shot,
        },
        Action::Set {
            id: feat,
            field: Field::ShotSplay,
            value: Value::Flag(true),
        },
        Action::Set {
            id: feat,
            field: Field::ShotFrom,
            value: Value::Ref(from),
        },
        Action::Set {
            id: feat,
            field: Field::ShotTrip,
            value: Value::Ref(trip),
        },
        Action::Set {
            id: feat,
            field: Field::ShotDistance,
            value: Value::Number(Some(2.0)),
        },
        Action::Set {
            id: feat,
            field: Field::ShotAzimuth,
            value: Value::Number(Some(315.0)),
        },
        Action::Set {
            id: feat,
            field: Field::ShotInclination,
            value: Value::Number(Some(10.0)),
        },
        Action::Set {
            id: feat,
            field: Field::ShotClass,
            value: Value::Text("feature".into()),
        },
    ])
    .unwrap();
    (splay, feat)
}

#[test]
fn a_sweep_and_a_classed_splay_are_each_on_their_own_layer_only() {
    for (name, mut c) in caves() {
        let (sweep, feat) = with_sweep_and_feature(&mut c.doc);
        let all = build_filtered(&c.doc, false, &ViewFilter::from_doc(&c.doc));
        let shots = |s: &cave_scene::Scene| -> Vec<String> {
            let mut v = s.splay_shots.clone();
            v.sort();
            v.dedup();
            v
        };
        let mut want = vec![sweep.to_string(), feat.to_string()];
        want.sort();
        assert_eq!(shots(&all), want, "{name}");
        assert!(all.splay_type.contains(&"sweep".to_string()), "{name}");
        assert!(
            all.splay_type.contains(&"splay-feature".to_string()),
            "{name}"
        );
        // hiding Splays hides neither: each is on its own kind's layer
        run(&mut c.doc, |d| {
            set_show(d, default_layer_id("splay"), false)
        });
        let s = build_filtered(&c.doc, false, &ViewFilter::from_doc(&c.doc));
        assert_eq!(shots(&s), want, "{name}: Splays has nothing of theirs");
        // hiding Sweeps hides the sweep alone, and the filter agrees with cave-layers
        run(&mut c.doc, |d| {
            set_show(d, default_layer_id("sweep"), false)
        });
        let f = ViewFilter::from_doc(&c.doc);
        let s = build_filtered(&c.doc, false, &f);
        assert_eq!(shots(&s), vec![feat.to_string()], "{name}");
        for id in [sweep, feat] {
            assert_eq!(
                f.thing_shown(&c.doc, id),
                cave_layers::shows(&c.doc, id),
                "{name}"
            );
        }
        // locking the feature splays' layer locks it once
        run(&mut c.doc, |d| {
            set_lock(d, default_layer_id("splay-feature"), true)
        });
        let s = build_filtered(&c.doc, false, &ViewFilter::from_doc(&c.doc));
        assert_eq!(s.locked, vec![feat.to_string()], "{name}");
    }
}

#[test]
fn a_closing_leg_follows_the_closures_layer_and_its_trip() {
    // T1 surveys A-B-C, T2 closes C back to A
    const LOOP: &str = r#"{"unit":"m","name":"loop","trips":[{"name":"T1"},{"name":"T2"}],"shots":[
        {"from":"A","to":"B","distance":10,"azimuth":0,"inclination":0,"trip":0},
        {"from":"B","to":"C","distance":10,"azimuth":90,"inclination":0,"trip":0},
        {"from":"C","to":"A","distance":14.2,"azimuth":225,"inclination":0,"trip":1}]}"#;
    let mut doc = cave_fixture::from_shot_list(LOOP, ActorId(1)).unwrap();
    let t2 = trip(&doc, "T2");
    let closures = |doc: &Document| {
        build_filtered(doc, false, &ViewFilter::from_doc(doc))
            .legs
            .iter()
            .filter(|l| l.style == LegStyle::Closure)
            .count()
    };
    let news = |doc: &Document| {
        build_filtered(doc, false, &ViewFilter::from_doc(doc))
            .legs
            .iter()
            .filter(|l| l.style == LegStyle::New)
            .count()
    };
    assert_eq!((closures(&doc), news(&doc)), (1, 2));
    // the Centreline layer holds the ordinary legs only
    run(&mut doc, |d| {
        set_show(d, default_layer_id("centerline"), false)
    });
    assert_eq!((closures(&doc), news(&doc)), (1, 0));
    run(&mut doc, |d| {
        set_show(d, default_layer_id("centerline"), true)
    });
    // the Closures layer, or the closing trip on it, hides the closing leg alone
    run(&mut doc, |d| {
        set_trip_layer_show(d, t2, default_layer_id("closure"), false)
    });
    assert_eq!((closures(&doc), news(&doc)), (0, 2));
    run(&mut doc, |d| {
        set_trip_layer_show(d, t2, default_layer_id("closure"), true)
    });
    run(&mut doc, |d| {
        set_show(d, default_layer_id("closure"), false)
    });
    assert_eq!((closures(&doc), news(&doc)), (0, 2));
    run(&mut doc, |d| set_show(d, default_layer_id("closure"), true));
    // locking Closures locks the closing leg, and each id is listed once
    run(&mut doc, |d| set_lock(d, default_layer_id("closure"), true));
    run(&mut doc, |d| set_trip_lock(d, t2, true));
    let s = build_filtered(&doc, false, &ViewFilter::from_doc(&doc));
    let closing = s
        .legs
        .iter()
        .find(|l| l.style == LegStyle::Closure)
        .unwrap();
    assert_eq!(s.locked, vec![closing.shot.clone()]);
}

#[test]
fn the_profile_follows_layers() {
    for (name, mut c) in caves() {
        let t1 = c.t1;
        let pwall = profile_line(&mut c.doc, 5000, "wall", t1);
        let pledge = profile_line(&mut c.doc, 6000, "ledge", t1);
        let (key, _) = longest_run(&c.doc);
        let band = |doc: &Document| {
            profile_scene_filtered(doc, &key, false, &ViewFilter::from_doc(doc)).unwrap()
        };
        let ids = |p: &cave_scene::ProfileScene| -> Vec<String> {
            let mut v: Vec<String> = p.sketches.iter().map(|s| s.id.clone()).collect();
            v.sort();
            v
        };
        let all = band(&c.doc);
        let mut both = vec![pwall.to_string(), pledge.to_string()];
        both.sort();
        assert_eq!(ids(&all), both, "{name}");
        assert!(!all.legs.is_empty(), "{name}");
        assert_eq!(
            all,
            cave_scene::profile_scene(&c.doc, &key, false).unwrap(),
            "{name}: nothing hidden draws as before"
        );
        // hiding the plan Wall layer leaves the profile's and the cross section's walls
        run(&mut c.doc, |d| set_show(d, default_layer_id("wall"), false));
        assert_eq!(
            ids(&band(&c.doc)),
            both,
            "{name}: Plan › Wall is not the profile's"
        );
        run(&mut c.doc, |d| set_show(d, default_layer_id("wall"), true));
        // hiding Profile › Wall hides the profile wall only, never the band or the cross section's wall
        run(&mut c.doc, |d| {
            set_show(d, default_layer_id("profile|wall"), false)
        });
        let p = band(&c.doc);
        assert_eq!(ids(&p), vec![pledge.to_string()], "{name}");
        assert!(
            p.sections.iter().any(|s| !s.sketches.is_empty()),
            "{name}: the section wall at B stays"
        );
        assert_eq!(
            (&p.stations, &p.legs, &p.ceiling, &p.floor),
            (&all.stations, &all.legs, &all.ceiling, &all.floor),
            "{name}"
        );
        run(&mut c.doc, |d| {
            set_show(d, default_layer_id("profile|wall"), true)
        });
        // a locked layer's sketch is flagged
        run(&mut c.doc, |d| {
            set_lock(d, default_layer_id("profile|ledge"), true)
        });
        let p = band(&c.doc);
        for s in &p.sketches {
            assert_eq!(s.locked, s.id == pledge.to_string(), "{name}");
        }
        // hiding Centreline hides the band's legs; hiding the Profile walls layer its ceiling and floor
        run(&mut c.doc, |d| {
            set_show(d, default_layer_id("centerline"), false)
        });
        run(&mut c.doc, |d| {
            set_show(d, default_layer_id("profile-wall"), false)
        });
        let p = band(&c.doc);
        assert!(p.legs.is_empty(), "{name}");
        assert!(p.ceiling.is_empty() && p.floor.is_empty(), "{name}");
        assert_eq!(p.stations, all.stations, "{name}: the band stays");
        // hiding T1 hides its sketches
        run(&mut c.doc, |d| set_trip_show(d, t1, false));
        assert!(band(&c.doc).sketches.is_empty(), "{name}");
    }
}

fn smooth_mesh(doc: &Document) -> cave_scene::Mesh {
    passage_mesh(
        doc,
        false,
        ColorMode::Trip,
        true,
        &ViewFilter::from_doc(doc),
        LoftMode::Smooth,
    )
}

#[test]
fn hiding_a_layer_never_reshapes_the_passage() {
    for (name, mut c) in caves() {
        // every leg measured up and down, so the Smooth passage has rings everywhere
        let legs_only: Vec<Id> = c
            .doc
            .ids_of(Kind::Shot)
            .into_iter()
            .filter(|s| !c.doc.entity(*s).unwrap().flag(Field::ShotSplay))
            .collect();
        let ud: Vec<Action> = legs_only
            .iter()
            .flat_map(|&id| {
                [Field::ShotUp, Field::ShotDown].map(|field| Action::Set {
                    id,
                    field,
                    value: Value::Number(Some(1.5)),
                })
            })
            .collect();
        c.doc.edit(ud).unwrap();
        // a closed wall drawn on B's section shapes the Smooth passage
        let sec = c.section1;
        run(&mut c.doc, |d| {
            cave_draw::set_stroke_closed(d, sec, true)
                .map_err(|e| LayerError::Refused(format!("{e:?}")))
        });
        assert_eq!(
            cave_scene::section_walls(&c.doc, false, &ViewFilter::default())
                .0
                .len(),
            1,
            "{name}"
        );
        let mesh = smooth_mesh(&c.doc);
        let legs = passage_legs(&c.doc, false, true, &ViewFilter::from_doc(&c.doc));
        assert!(!legs.is_empty(), "{name}");
        // the drawn wall is what the Walls layer would hide
        let mut bare = c.doc.clone();
        bare.edit(vec![Action::Remove {
            id: sec,
            kind: Kind::Feature,
        }])
        .unwrap();
        assert_ne!(
            passage_legs(&bare, false, true, &ViewFilter::default()),
            legs,
            "{name}: the drawn wall shapes the passage"
        );
        let t1 = c.t1;
        for (what, layer) in [
            ("walls", "wall"),
            ("splays", "splay"),
            ("centreline", "centerline"),
            ("lrud", "lrud"),
            ("passage walls", "passage-wall"),
        ] {
            run(&mut c.doc, |d| set_show(d, default_layer_id(layer), false));
            run(&mut c.doc, |d| {
                set_trip_layer_show(d, t1, default_layer_id(layer), false)
            });
            assert_eq!(smooth_mesh(&c.doc), mesh, "{name}: {what}");
            assert_eq!(
                passage_legs(&c.doc, false, true, &ViewFilter::from_doc(&c.doc)),
                legs,
                "{name}: {what}"
            );
        }
        // a hidden trip still takes its passage away
        run(&mut c.doc, |d| set_trip_show(d, t1, false));
        let f = ViewFilter::from_doc(&c.doc);
        assert!(
            passage_legs(&c.doc, false, true, &f).len() < legs.len(),
            "{name}"
        );
        if mesh.triangles() > 0 {
            assert_ne!(smooth_mesh(&c.doc), mesh, "{name}");
        }
    }
}

#[test]
fn which_drawings_exist_is_read_without_the_scene_and_agrees_with_it() {
    for name in ["PitfallCave", "PlumblinePit", "StairstepCave"] {
        let doc = golden(name);
        let types = cave_scene::types_of(&doc);
        assert!(types.iter().any(|t| t == "centerline"), "{name}");
        assert_eq!(types, build(&doc, false).types, "{name}");
        assert_eq!(types, build(&doc, true).types, "{name}: adjusted");
    }
    for (name, c) in caves() {
        assert_eq!(
            cave_scene::types_of(&c.doc),
            build(&c.doc, false).types,
            "{name}"
        );
    }
}

#[test]
fn every_drawing_the_survey_makes_has_a_layer_kind() {
    for key in cave_scene::SURVEY_TYPES {
        assert!(cave_layers::kind(key).is_some(), "{key}");
    }
    for name in ["PitfallCave", "PlumblinePit", "StairstepCave"] {
        let doc = golden(name);
        for key in build(&doc, false).types {
            assert!(cave_layers::kind(&key).is_some(), "{name}: {key}");
        }
    }
}

#[test]
fn a_passed_trip_filter_is_merged_with_the_caves_own_and_never_stored() {
    for (name, mut c) in caves() {
        let rev = c.doc.revision();
        // the viewer hides T1 for a moment (the survey timeline): nothing is written
        let passed = ViewFilter::from_json(&format!(r#"{{"hidden_trips":["{}"]}}"#, c.t1));
        let f = ViewFilter::from_doc_with(&c.doc, &passed);
        assert_eq!(c.doc.revision(), rev, "{name}: no ops");
        let s = build_filtered(&c.doc, false, &f);
        assert_eq!(s.legs.len(), 1, "{name}: only T2's leg");
        assert_eq!(shot_trip(&c.doc, &s.legs[0].shot), Some(c.t2), "{name}");
        let lines: Vec<String> = map_lines_3d_filtered(&c.doc, false, &f)
            .into_iter()
            .map(|l| l.id)
            .collect();
        assert_eq!(lines, vec![c.wall2.to_string()], "{name}");
        // the cave's own hidden trip stays hidden alongside the passed one
        let t2 = c.t2;
        run(&mut c.doc, |d| set_trip_show(d, t2, false));
        let f = ViewFilter::from_doc_with(&c.doc, &passed);
        assert!(build_filtered(&c.doc, false, &f).legs.is_empty(), "{name}");
        // an empty or unreadable filter is just the cave's
        for json in ["{}", "", "junk", r#"{"hidden_types":["wall"]}"#] {
            let f = ViewFilter::from_doc_with(&c.doc, &ViewFilter::from_json(json));
            assert_eq!(f, ViewFilter::from_doc(&c.doc), "{name}: {json}");
        }
    }
}
