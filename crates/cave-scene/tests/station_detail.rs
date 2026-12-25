//! The station tab's data and edits, on Pitfall Cave: walls and notes are read from, and written back to,
//! the shot (or trip row) that holds them; benchmark is a station flag; each is one undoable edit that
//! changes only what differs.

use cave_doc::{ActorId, Document, Field, History, Kind};
use cave_draw::{
    Walls, set_note, set_station_benchmark, set_station_walls, walls_at, walls_source,
};
use cave_id::Id;
use cave_scene::station_detail;

fn pitfall() -> Document {
    let path = format!(
        "{}/../cave-survey/tests/golden/PitfallCave.json",
        env!("CARGO_MANIFEST_DIR")
    );
    cave_fixture::from_shot_list(&std::fs::read_to_string(path).unwrap(), ActorId(1)).unwrap()
}

fn station(doc: &Document, label: &str) -> Id {
    doc.ids_of(Kind::Station)
        .into_iter()
        .find(|id| doc.entity(*id).unwrap().text(Field::StationLabel) == label)
        .unwrap()
}

#[test]
fn walls_edit_in_metres_go_to_the_shot_that_holds_them_and_undo() {
    let mut doc = pitfall();
    let a5 = station(&doc, "A5");
    let d = station_detail(&doc, true, a5).unwrap();
    let w = d.walls.expect("A5 has walls");
    assert!(w.on.starts_with("shot "), "kept on {}", w.on);
    let mut want = Walls {
        left: w.left,
        right: w.right,
        up: w.up,
        down: w.down,
        left_open: w.left_open,
        right_open: w.right_open,
        up_open: w.up_open,
        down_open: w.down_open,
        left_near: w.left_near,
        right_near: w.right_near,
        up_near: w.up_near,
        down_near: w.down_near,
    };
    assert!(
        set_station_walls(&doc, a5, want).unwrap().is_empty(),
        "nothing changed, nothing written"
    );
    want.left = Some(2.5);
    want.up_open = true;
    let actions = set_station_walls(&doc, a5, want).unwrap();
    assert_eq!(actions.len(), 2);
    let mut h = History::new();
    h.record(&doc.edit(actions).unwrap());
    let src = walls_source(&doc, a5).unwrap();
    let now = walls_at(&doc, src);
    assert!((now.left.unwrap() - 2.5).abs() < 1e-9 && now.up_open);
    assert!(
        (station_detail(&doc, true, a5)
            .unwrap()
            .walls
            .unwrap()
            .left
            .unwrap()
            - 2.5)
            .abs()
            < 1e-9
    );
    h.undo(&mut doc).unwrap();
    assert!((walls_at(&doc, src).left.unwrap() - 2.5).abs() > 1e-6);
    want.left = Some(-1.0);
    assert!(
        set_station_walls(&doc, a5, want).is_err(),
        "no negative distance"
    );
}

#[test]
fn the_first_station_keeps_its_walls_on_the_trips_opening_row() {
    let mut doc = pitfall();
    let a1 = station(&doc, "A1");
    let src = walls_source(&doc, a1).expect("a shot leaves A1");
    assert!(src.trip, "nothing arrives at the first station");
    let mut w = walls_at(&doc, src);
    w.left = Some(1.25);
    doc.edit(set_station_walls(&doc, a1, w).unwrap()).unwrap();
    let d = station_detail(&doc, true, a1).unwrap();
    assert_eq!(d.walls.as_ref().unwrap().on, "trip opening row");
    assert!((d.walls.unwrap().left.unwrap() - 1.25).abs() < 1e-9);
}

#[test]
fn notes_and_benchmark_edit_where_they_live() {
    let mut doc = pitfall();
    let a5 = station(&doc, "A5");
    let d = station_detail(&doc, true, a5).unwrap();
    let (source, _) = cave_draw::note_sources(&doc, a5)
        .pop()
        .expect("a shot arrives at A5");
    doc.edit(set_note(&doc, source, "  low crawl, LEAD east  ").unwrap())
        .unwrap();
    let d2 = station_detail(&doc, true, a5).unwrap();
    assert_eq!(d2.notes.last().unwrap().text, "low crawl, LEAD east");
    assert!(
        d2.kinds.contains(&"lead"),
        "a note that says LEAD makes it a lead"
    );
    assert!(
        set_note(&doc, source, "low crawl, LEAD east")
            .unwrap()
            .is_empty()
    );
    assert!(!d.benchmark);
    doc.edit(set_station_benchmark(&doc, a5, true).unwrap())
        .unwrap();
    assert!(station_detail(&doc, true, a5).unwrap().benchmark);
    assert!(set_station_benchmark(&doc, a5, true).unwrap().is_empty());
    assert!(
        set_note(&doc, a5, "x").is_err(),
        "a station holds no note itself"
    );
}

#[test]
fn a_shot_edits_in_metres_and_degrees_and_undoes() {
    let mut doc = pitfall();
    let a5 = station(&doc, "A5");
    let (shot, _) = cave_draw::note_sources(&doc, a5).pop().unwrap();
    let d = cave_scene::shot_detail(&doc, shot).unwrap();
    assert_eq!(
        (d.from.as_str(), d.to.as_str(), d.splay),
        ("A4", "A5", false)
    );
    let now = cave_draw::shot_now(&doc, shot).unwrap();
    assert!(
        cave_draw::set_shot(&doc, shot, now).unwrap().is_empty(),
        "no change, no edit"
    );
    let mut edit = now;
    edit.azimuth = Some(now.azimuth.unwrap() + 10.0);
    edit.distance = Some(now.distance.unwrap() + 1.0);
    edit.exclude_from_plot = true;
    let actions = cave_draw::set_shot(&doc, shot, edit).unwrap();
    assert_eq!(actions.len(), 3);
    let mut h = History::new();
    h.record(&doc.edit(actions).unwrap());
    let after = cave_scene::shot_detail(&doc, shot).unwrap();
    assert!(
        (after.distance.unwrap() - now.distance.unwrap() - 1.0).abs() < 1e-9,
        "metres in, metres out"
    );
    assert!(after.exclude_from_plot);
    h.undo(&mut doc).unwrap();
    assert!(
        !cave_scene::shot_detail(&doc, shot)
            .unwrap()
            .exclude_from_plot
    );
    let mut bad = now;
    bad.inclination = Some(120.0);
    assert!(cave_draw::set_shot(&doc, shot, bad).is_err());
    assert!(
        cave_scene::shot_detail(&doc, a5).is_none(),
        "a station is not a shot"
    );
}
use cave_doc::{Action, Value};

fn shots(doc: &Document, splay: bool) -> Vec<Id> {
    let mut v: Vec<Id> = doc
        .ids_of(Kind::Shot)
        .into_iter()
        .filter(|id| doc.entity(*id).unwrap().flag(Field::ShotSplay) == splay)
        .collect();
    v.sort();
    v
}

#[test]
fn a_station_shows_its_lead_mark_and_where_a_fixed_one_is_fixed() {
    let mut doc = pitfall();
    let a1 = station(&doc, "A1");
    let set = |field: Field, value: Value| Action::Set {
        id: a1,
        field,
        value,
    };
    doc.edit(vec![
        set(Field::StationStatus, Value::Text("pushed".into())),
        set(Field::StationAssigned, Value::Text("Ana".into())),
        set(Field::StationFixedX, Value::Number(Some(100.0))),
        set(Field::StationFixedY, Value::Number(Some(200.0))),
    ])
    .unwrap();
    let d = station_detail(&doc, true, a1).unwrap();
    assert_eq!((d.status.as_str(), d.assigned.as_str()), ("pushed", "Ana"));
    assert_eq!(d.fixed, None, "two of three numbers is not a fixed point");
    doc.edit(vec![set(Field::StationFixedZ, Value::Number(Some(-3.0)))])
        .unwrap();
    assert_eq!(
        station_detail(&doc, true, a1).unwrap().fixed,
        Some([100.0, 200.0, -3.0])
    );
}

#[test]
fn a_shot_shows_its_trip_switches_class_declination_and_sweep() {
    let mut doc = pitfall();
    let leg = shots(&doc, false)[0];
    let trip = doc.entity(leg).unwrap().reference(Field::ShotTrip).unwrap();
    let d = cave_scene::shot_detail(&doc, leg).unwrap();
    assert_eq!(d.trip_id, trip.to_string());
    assert!(!d.exclude_from_length && !d.azimuth_omitted && d.class.is_empty());
    assert_eq!((d.declination, d.sweep.is_none()), (None, true));
    assert_eq!(
        d.applied_declination,
        doc.entity(trip).unwrap().number(Field::TripDeclination),
        "the trip's, when it has none of its own"
    );
    let set = |id: Id, field: Field, value: Value| Action::Set { id, field, value };
    doc.edit(vec![
        set(leg, Field::ShotExcludeFromLength, Value::Flag(true)),
        set(leg, Field::ShotAzimuthOmitted, Value::Flag(true)),
        set(leg, Field::ShotClass, Value::Text("ridge".into())),
        set(leg, Field::ShotDeclination, Value::Number(Some(4.0))),
    ])
    .unwrap();
    let d = cave_scene::shot_detail(&doc, leg).unwrap();
    assert!(d.exclude_from_length && d.azimuth_omitted);
    assert_eq!(
        (d.class.as_str(), d.declination, d.applied_declination),
        ("ridge", Some(4.0), Some(4.0))
    );
    let splays = shots(&doc, true);
    let first = splays[0].to_string();
    doc.edit(
        splays[..3]
            .iter()
            .map(|s| set(*s, Field::ShotSweep, Value::Text(first.clone())))
            .collect(),
    )
    .unwrap();
    let sweep = cave_scene::shot_detail(&doc, splays[2])
        .unwrap()
        .sweep
        .expect("a splay in a sweep");
    assert_eq!((sweep.first.as_str(), sweep.count), (first.as_str(), 3));
    assert!((1..=3).contains(&sweep.index));
    let from = doc
        .entity(splays[2])
        .unwrap()
        .reference(Field::ShotFrom)
        .unwrap();
    assert_eq!(
        sweep.at,
        doc.entity(from).unwrap().text(Field::StationLabel)
    );
    assert!(
        cave_scene::shot_detail(&doc, splays[3])
            .unwrap()
            .sweep
            .is_none()
    );
    let mut asked: Vec<Id> = splays[..4].to_vec();
    asked.push(leg);
    asked.push(Id::from_name("no such shot"));
    let many = cave_scene::shot_details(&doc, &asked);
    let one: Vec<_> = asked
        .iter()
        .map(|s| cave_scene::shot_detail(&doc, *s))
        .collect();
    assert_eq!(
        many, one,
        "a selection reads the same as one shot at a time"
    );
    let mut places: Vec<usize> = many[..3]
        .iter()
        .map(|d| d.as_ref().unwrap().sweep.as_ref().unwrap().index)
        .collect();
    places.sort();
    assert_eq!(
        places,
        vec![1, 2, 3],
        "each splay has its own place in the sweep"
    );
}

#[test]
fn a_ledge_is_kept_beside_the_full_extent_and_clears_with_it() {
    let mut doc = pitfall();
    let a5 = station(&doc, "A5");
    let src = walls_source(&doc, a5).unwrap();
    let walls = |doc: &Document| walls_at(doc, walls_source(doc, a5).unwrap());
    let set = |doc: &mut Document, w: Walls| {
        let actions = set_station_walls(doc, a5, w).unwrap();
        doc.edit(actions).unwrap();
    };
    let start = walls_at(&doc, src);
    set(
        &mut doc,
        Walls {
            left: Some(10.0),
            left_near: Some(2.5),
            right: Some(8.3),
            right_near: Some(0.0),
            ..start
        },
    );
    let w = walls(&doc);
    assert!((w.left.unwrap() - 10.0).abs() < 1e-9 && (w.left_near.unwrap() - 2.5).abs() < 1e-9);
    assert_eq!(w.right_near, Some(0.0), "0 is a real near reading");
    assert!(set_station_walls(&doc, a5, w).unwrap().is_empty());
    // the wall line still goes to the full extent; the ledge is a mark of its own
    let scene = cave_scene::build(&doc, true);
    assert_eq!(scene.ledge_marks.len(), 2);

    set(
        &mut doc,
        Walls {
            left: Some(2.0),
            ..w
        },
    );
    assert_eq!(
        walls(&doc).left_near,
        None,
        "no ledge at or past the extent"
    );
    let id = walls_source(&doc, a5).unwrap().entity;
    assert_eq!(
        doc.entity(id).unwrap().number(Field::ShotLeftNear),
        None,
        "cleared, not left behind"
    );
    let bad = Walls {
        left_near: Some(-1.0),
        ..w
    };
    assert!(set_station_walls(&doc, a5, bad).is_err());
}

#[test]
fn a_ledge_with_open_passage_past_it_is_marked_where_the_rock_was_read() {
    let mut doc = pitfall();
    let a5 = station(&doc, "A5");
    let start = walls_at(&doc, walls_source(&doc, a5).unwrap());
    let before = cave_scene::build(&doc, true);
    let w = Walls {
        left_open: true,
        down_open: true,
        ..start
    };
    let actions = set_station_walls(&doc, a5, w).unwrap();
    assert_eq!(
        actions.len(),
        2,
        "2.5/P is the length and the P, no new number"
    );
    doc.edit(actions).unwrap();
    let scene = cave_scene::build(&doc, true);
    assert_eq!(before.ledge_marks.len(), 0);
    assert_eq!(scene.ledge_marks.len(), 1, "left; down is the Profile's");
    assert_eq!(scene.walls, before.walls, "the wall stays at the last rock");
    let all = cave_scene::ViewFilter::default();
    let sec = cave_scene::section_at(&doc, true, &a5.to_string(), false, &all).unwrap();
    assert_eq!(sec.ledges.len(), 2);
    assert!(sec.stepped.is_empty(), "no far wall, so no step is drawn");
}
