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
    LegStyle, ViewFilter, build_filtered, map_frames, map_lines_3d, map_lines_3d_filtered,
    map_sections, section_at,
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
        let sec = section_at(&c.doc, false, &station(&c.doc, "B").to_string(), false, &f);
        assert!(
            sec.is_none_or(|s| s.sketches.is_empty()),
            "{name}: the section wall is on the Walls layer too"
        );
        assert!(map_sections(&c.doc, false, &f).is_empty(), "{name}");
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
                .all(|s| s.locked),
            "{name}: the section wall is locked"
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
