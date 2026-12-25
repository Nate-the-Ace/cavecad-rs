//! The notebook page on Pitfall Cave (the default test cave) and Plumbline Pit (the vertical guard):
//! what the page shows, and that every edit is one undoable change that does not touch anything else.

use cave_doc::{ActorId, Document, Field, History, Kind};
use cave_draw::Walls;
use cave_id::{Id, SeqIds};
use cave_notebook::{
    Reading, RowKind, add_shot, new_trip, page, remove_shot, rename_station, revise_shot,
    set_reading, set_trip_declination, set_walls, trips,
};

fn load(name: &str) -> Document {
    let path = format!("{}/tests/data/{name}.json", env!("CARGO_MANIFEST_DIR"));
    cave_fixture::from_shot_list(&std::fs::read_to_string(path).unwrap(), ActorId(1)).unwrap()
}

fn apply(doc: &mut Document, h: &mut History, actions: Vec<cave_doc::Action>) {
    let edit = doc.edit(actions).unwrap();
    h.record(&edit);
}

fn first_shot_row(doc: &Document, trip: Id) -> (usize, Id) {
    let p = page(doc, trip).unwrap();
    let i = p.rows.iter().position(|r| r.kind == RowKind::Shot).unwrap();
    (i, p.rows[i].shot.unwrap())
}

#[test]
fn every_shot_of_the_cave_lands_on_exactly_one_page() {
    let doc = load("PitfallCave");
    let choices = trips(&doc);
    assert_eq!(choices.len(), 4);
    let on_pages: usize = choices
        .iter()
        .map(|c| {
            let p = page(&doc, c.id).unwrap();
            p.rows
                .iter()
                .filter(|r| matches!(r.kind, RowKind::Shot | RowKind::Splay))
                .count()
        })
        .sum();
    assert_eq!(on_pages, doc.ids_of(Kind::Shot).len());
    assert_eq!(choices.iter().map(|c| c.shots).sum::<usize>(), on_pages);
}

#[test]
fn a_page_reads_like_notes_station_then_shot_then_station() {
    let doc = load("PitfallCave");
    let p = page(&doc, trips(&doc)[0].id).unwrap();
    assert_eq!(p.rows[0].kind, RowKind::Station);
    assert!(p.rows[0].anchor);
    assert_eq!(p.rows[0].label, "A1");
    assert_eq!(p.rows[1].kind, RowKind::Shot);
    assert_eq!(p.rows[2].kind, RowKind::Station);
    assert_eq!(p.rows[2].label, "A2");
    // Splays are named for the station they start at and have no station line.
    let splay = trips(&doc)
        .iter()
        .flat_map(|c| page(&doc, c.id).unwrap().rows)
        .find(|r| r.kind == RowKind::Splay)
        .unwrap();
    assert!(splay.label.contains('.'), "{}", splay.label);
    assert!(splay.station.is_none());
    // The first station carries the trip's opening walls and they are editable here.
    assert!(p.rows[0].lrud_editable);
    assert_eq!(p.unit, "ft");
    assert_eq!(p.declination, Some(-4.66));
}

#[test]
fn running_total_ends_at_the_page_length() {
    let doc = load("PitfallCave");
    for c in trips(&doc) {
        let p = page(&doc, c.id).unwrap();
        let last = p
            .rows
            .iter()
            .rev()
            .find(|r| r.kind == RowKind::Shot)
            .and_then(|r| r.total)
            .unwrap_or(0.0);
        assert!((last - p.totals.length).abs() < 1e-9);
    }
}

#[test]
fn closures_across_pages_are_all_the_loops_and_ties_of_the_cave() {
    let doc = load("PitfallCave");
    let ex = cave_survey::extract(&doc);
    let r = cave_survey::resolve(&ex.legs, &ex.fixed);
    let shown: usize = trips(&doc)
        .iter()
        .map(|c| page(&doc, c.id).unwrap().closures.len())
        .sum();
    assert_eq!(shown, r.closures.len());
    assert!(shown >= 5, "Pitfall Cave has five loops");
}

#[test]
fn compass_cells_are_magnetic_and_the_survey_keeps_the_true_bearing() {
    let mut doc = load("PitfallCave");
    let mut h = History::new();
    let trip = trips(&doc)[0].id;
    let (row, shot) = first_shot_row(&doc, trip);
    let before = page(&doc, trip).unwrap();
    let actions = set_reading(&doc, shot, Reading::AzimuthFs, Some(100.0)).unwrap();
    apply(&mut doc, &mut h, actions);
    let p = page(&doc, trip).unwrap();
    assert!((p.rows[row].az_fs.unwrap() - 100.0).abs() < 1e-9);
    let stored = doc
        .entity(shot)
        .unwrap()
        .number(Field::ShotAzimuth)
        .unwrap();
    assert!(
        (stored - 95.34).abs() < 1e-9,
        "true = magnetic + declination, got {stored}"
    );
    h.undo(&mut doc).unwrap();
    assert_eq!(
        page(&doc, trip).unwrap(),
        before,
        "undo puts everything back"
    );
}

#[test]
fn tape_is_typed_in_metres_and_kept_in_the_trips_unit() {
    let mut doc = load("PitfallCave");
    let mut h = History::new();
    let trip = trips(&doc)[0].id;
    let (row, shot) = first_shot_row(&doc, trip);
    let actions = set_reading(&doc, shot, Reading::Distance, Some(3.048)).unwrap();
    apply(&mut doc, &mut h, actions);
    assert_eq!(
        doc.entity(shot).unwrap().number(Field::ShotDistance),
        Some(10.0)
    );
    assert!((page(&doc, trip).unwrap().rows[row].distance.unwrap() - 3.048).abs() < 1e-9);
    assert!(set_reading(&doc, shot, Reading::Distance, Some(-1.0)).is_err());
    assert!(set_reading(&doc, shot, Reading::InclinationFs, Some(95.0)).is_err());
}

#[test]
fn backsights_that_disagree_are_flagged() {
    let mut doc = load("PitfallCave");
    let mut h = History::new();
    let trip = trips(&doc)[0].id;
    let (row, shot) = first_shot_row(&doc, trip);
    let fs = page(&doc, trip).unwrap().rows[row].az_fs.unwrap();
    let ok = set_reading(
        &doc,
        shot,
        Reading::AzimuthBs,
        Some((fs + 180.0).rem_euclid(360.0)),
    )
    .unwrap();
    apply(&mut doc, &mut h, ok);
    assert!(!page(&doc, trip).unwrap().rows[row].warn.contains("differ"));
    let bad = set_reading(
        &doc,
        shot,
        Reading::AzimuthBs,
        Some((fs + 200.0).rem_euclid(360.0)),
    )
    .unwrap();
    apply(&mut doc, &mut h, bad);
    assert!(page(&doc, trip).unwrap().rows[row].warn.contains("compass"));
}

#[test]
fn changing_declination_swings_the_survey_and_keeps_what_the_compass_read() {
    let mut doc = load("PitfallCave");
    let mut h = History::new();
    let trip = trips(&doc)[0].id;
    let before = page(&doc, trip).unwrap();
    let (_, shot) = first_shot_row(&doc, trip);
    let true_before = doc
        .entity(shot)
        .unwrap()
        .number(Field::ShotAzimuth)
        .unwrap();
    let a = set_trip_declination(&doc, trip, -2.66).unwrap();
    apply(&mut doc, &mut h, a);
    let after = page(&doc, trip).unwrap();
    assert_eq!(after.declination, Some(-2.66));
    let true_after = doc
        .entity(shot)
        .unwrap()
        .number(Field::ShotAzimuth)
        .unwrap();
    assert!((true_after - true_before - 2.0).abs() < 1e-9);
    for (b, a) in before.rows.iter().zip(&after.rows) {
        match (b.az_fs, a.az_fs) {
            (Some(x), Some(y)) => assert!((x - y).abs() < 1e-9, "compass cells hold what was read"),
            (None, None) => {}
            _ => panic!("a reading appeared or vanished"),
        }
    }
    h.undo(&mut doc).unwrap();
    assert_eq!(page(&doc, trip).unwrap(), before);
}

#[test]
fn walls_edit_on_the_arriving_shot_only() {
    let mut doc = load("PitfallCave");
    let mut h = History::new();
    let trip = trips(&doc)[0].id;
    let (_, shot) = first_shot_row(&doc, trip);
    let p = page(&doc, trip).unwrap();
    let r = p
        .rows
        .iter()
        .find(|r| r.shot == Some(shot) && r.kind == RowKind::Station)
        .unwrap();
    let mut w = r.lrud.clone().unwrap();
    w.left = Some(1.5);
    let walls = Walls {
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
    let a = set_walls(&doc, shot, walls).unwrap();
    assert_eq!(a.len(), 1, "only the changed side is written");
    apply(&mut doc, &mut h, a);
    let p = page(&doc, trip).unwrap();
    let r = p
        .rows
        .iter()
        .find(|r| r.shot == Some(shot) && r.kind == RowKind::Station)
        .unwrap();
    assert!((r.lrud.as_ref().unwrap().left.unwrap() - 1.5).abs() < 1e-9);
}

#[test]
fn adding_a_shot_appends_and_branching_makes_a_gap() {
    let mut doc = load("PitfallCave");
    let mut h = History::new();
    let trip = trips(&doc)[3].id;
    let rows = page(&doc, trip).unwrap().rows.len();
    let mut ids = SeqIds::new(0xfeed);
    let (_, a) = add_shot(&doc, &mut ids, trip, "A1", "NEW1", false).unwrap();
    apply(&mut doc, &mut h, a);
    let p = page(&doc, trip).unwrap();
    // A1 is not where the chain stood, so the page breaks the chain: gap, A1 again, shot, NEW1.
    assert_eq!(p.rows.len(), rows + 4);
    assert_eq!(p.rows[rows].kind, RowKind::Gap);
    assert_eq!(p.rows.last().unwrap().label, "NEW1");
    assert!(add_shot(&doc, &mut ids, trip, "A1", "A1", false).is_err());
    let (id, a) = add_shot(&doc, &mut ids, trip, "NEW1", "", true).unwrap();
    apply(&mut doc, &mut h, a);
    let p = page(&doc, trip).unwrap();
    assert_eq!(p.rows.last().unwrap().label, "NEW1.1");
    let a = remove_shot(&doc, id).unwrap();
    apply(&mut doc, &mut h, a);
    assert_eq!(page(&doc, trip).unwrap().rows.last().unwrap().label, "NEW1");
}

#[test]
fn renaming_a_station_refuses_a_name_already_taken() {
    let doc = load("PitfallCave");
    let trip = trips(&doc)[0].id;
    let p = page(&doc, trip).unwrap();
    let a1 = p.rows[0].station.unwrap();
    assert!(rename_station(&doc, a1, "A2").is_err());
    assert!(rename_station(&doc, a1, " ").is_err());
    assert!(rename_station(&doc, a1, "A1").unwrap().is_empty());
    assert_eq!(rename_station(&doc, a1, "ENT").unwrap().len(), 1);
}

#[test]
fn a_new_trip_starts_with_an_empty_page_in_the_same_unit() {
    let mut doc = load("PitfallCave");
    let mut h = History::new();
    let mut ids = SeqIds::new(0xbee);
    let (id, a) = new_trip(&doc, &mut ids, "SECOND LOOK").unwrap();
    apply(&mut doc, &mut h, a);
    let p = page(&doc, id).unwrap();
    assert!(p.rows.is_empty());
    assert_eq!(p.unit, "ft");
    assert_eq!(trips(&doc).len(), 5);
}

#[test]
fn plumbline_pit_never_gains_a_bearing_it_was_not_given() {
    let doc = load("PlumblinePit");
    for c in trips(&doc) {
        let p = page(&doc, c.id).unwrap();
        for r in p.rows.iter().filter(|r| r.kind == RowKind::Shot) {
            let shot = doc.entity(r.shot.unwrap()).unwrap();
            if shot.number(Field::ShotAzimuth).is_none() {
                assert!(
                    r.az_fs.is_none(),
                    "a pitch has no bearing: nothing may invent one"
                );
            }
        }
    }
}

fn dangling(doc: &Document) -> usize {
    cave_doc::validate(doc)
        .iter()
        .filter(|i| matches!(i, cave_doc::Issue::DanglingReference { .. }))
        .count()
}

fn count_all(doc: &Document) -> usize {
    [
        Kind::Trip,
        Kind::Shot,
        Kind::Station,
        Kind::Feature,
        Kind::Symbol,
        Kind::Text,
    ]
    .into_iter()
    .map(|k| doc.ids_of(k).len())
    .sum()
}

#[test]
fn deleting_a_trip_leaves_nothing_dangling_and_undo_brings_it_back() {
    for name in ["PitfallCave", "PlumblinePit"] {
        let mut doc = load(name);
        let before = (count_all(&doc), dangling(&doc));
        let all = trips(&doc);
        if all.len() < 2 {
            continue;
        }
        let victim = all[all.len() - 1].id;
        let counts = cave_notebook::trip_removal(&doc, victim).unwrap();
        let (shots, stations) = (
            doc.ids_of(Kind::Shot).len(),
            doc.ids_of(Kind::Station).len(),
        );
        let mut h = History::new();
        let actions = cave_notebook::remove_trip(&doc, victim).unwrap();
        apply(&mut doc, &mut h, actions);
        assert!(doc.entity(victim).is_none(), "{name}");
        assert_eq!(doc.ids_of(Kind::Shot).len(), shots - counts.shots, "{name}");
        assert_eq!(
            doc.ids_of(Kind::Station).len(),
            stations - counts.stations,
            "{name}"
        );
        assert_eq!(
            dangling(&doc),
            before.1,
            "{name}: no new dangling reference"
        );
        h.undo(&mut doc).unwrap();
        assert_eq!((count_all(&doc), dangling(&doc)), before, "{name}: undo");
    }
}

#[test]
fn a_station_shared_with_another_trip_survives() {
    let mut doc = load("PitfallCave");
    let mut h = History::new();
    let mut ids = SeqIds::new(0xfee);
    let first = trips(&doc)[0].id;
    let (t2, a) = new_trip(&doc, &mut ids, "TWO").unwrap();
    apply(&mut doc, &mut h, a);
    let (_, a) = add_shot(&doc, &mut ids, t2, "A1", "ZZ9", false).unwrap();
    apply(&mut doc, &mut h, a);
    let a1 = doc
        .ids_of(Kind::Station)
        .into_iter()
        .find(|s| doc.entity(*s).unwrap().text(Field::StationLabel) == "A1")
        .unwrap();
    let zz9 = doc
        .ids_of(Kind::Station)
        .into_iter()
        .find(|s| doc.entity(*s).unwrap().text(Field::StationLabel) == "ZZ9")
        .unwrap();
    let a = cave_notebook::remove_trip(&doc, t2).unwrap();
    apply(&mut doc, &mut h, a);
    assert!(doc.entity(a1).is_some(), "shared station stays");
    assert!(doc.entity(zz9).is_none(), "its own station goes");
    let _ = first;
}

#[test]
fn the_last_trip_cannot_be_deleted() {
    let doc = cave_notebook::new_cave(ActorId(1), &mut SeqIds::new(1), "Test", "T1", "ft").unwrap();
    let only = trips(&doc)[0].id;
    assert!(cave_notebook::remove_trip(&doc, only).is_err());
    assert!(cave_notebook::trip_removal(&doc, only).is_err());
}

#[test]
fn deleting_the_first_trip_hands_the_cave_name_and_unit_on() {
    let mut doc = load("PitfallCave");
    let mut h = History::new();
    let all = trips(&doc);
    let (first, second) = (all[0].id, all[1].id);
    let name = doc.entity(first).unwrap().text(Field::TripCaveName);
    let unit = doc.entity(first).unwrap().text(Field::TripDistanceUnit);
    let a = cave_notebook::remove_trip(&doc, first).unwrap();
    apply(&mut doc, &mut h, a);
    let e = doc.entity(second).unwrap();
    assert_eq!(trips(&doc)[0].id, second);
    assert_eq!(e.text(Field::TripDistanceUnit), unit);
    if !name.is_empty() {
        assert_eq!(e.text(Field::TripCaveName), name);
    }
}

#[test]
fn a_cave_is_renamed_on_the_trip_its_name_is_read_from() {
    use cave_doc::{ActorId, Field};
    use cave_id::SeqIds;
    let mut doc =
        cave_notebook::new_cave(ActorId(1), &mut SeqIds::new(1), "Old Pit", "T1", "m").unwrap();
    let first = cave_notebook::trips(&doc)[0].id;
    assert!(
        cave_notebook::set_cave_name(&doc, "  Old Pit ")
            .unwrap()
            .is_empty(),
        "the same name changes nothing"
    );
    assert!(
        cave_notebook::set_cave_name(&doc, "   ").is_err(),
        "a cave needs a name"
    );
    let actions = cave_notebook::set_cave_name(&doc, " Old Pit (recovered) ").unwrap();
    doc.edit(actions).unwrap();
    assert_eq!(
        doc.entity(first).unwrap().text(Field::TripCaveName),
        "Old Pit (recovered)"
    );
    assert!(
        cave_notebook::set_cave_name(&cave_doc::Document::new(ActorId(1)), "X").is_err(),
        "no trip to keep the name on"
    );
}

use cave_doc::{Action, Value};
use cave_notebook::{EditError, move_shot_to_trip};

/// A trip in metres with its own declination, added after the cave's others.
fn metric_trip(doc: &mut Document, h: &mut History, declination: f64) -> Id {
    let mut ids = SeqIds::new(0xfeed);
    let (trip, a) = new_trip(doc, &mut ids, "METRIC").unwrap();
    apply(doc, h, a);
    apply(
        doc,
        h,
        vec![
            Action::Set {
                id: trip,
                field: Field::TripDistanceUnit,
                value: Value::Text("m".into()),
            },
            Action::Set {
                id: trip,
                field: Field::TripDeclination,
                value: Value::Number(Some(declination)),
            },
        ],
    );
    trip
}

#[test]
fn moving_a_shot_to_another_trip_never_moves_the_cave() {
    let mut doc = load("PitfallCave");
    let mut h = History::new();
    let trip = trips(&doc)[0].id;
    let (row, shot) = first_shot_row(&doc, trip);
    let (tape, compass) = {
        let r = &page(&doc, trip).unwrap().rows[row];
        (r.distance.unwrap(), r.az_fs.unwrap())
    };
    let true_bearing = doc
        .entity(shot)
        .unwrap()
        .number(Field::ShotAzimuth)
        .unwrap();
    let decl = doc
        .entity(trip)
        .unwrap()
        .number(Field::TripDeclination)
        .unwrap();
    let other = metric_trip(&mut doc, &mut h, 10.0);
    let a = move_shot_to_trip(&doc, shot, other).unwrap();
    apply(&mut doc, &mut h, a);
    let e = doc.entity(shot).unwrap();
    assert_eq!(e.reference(Field::ShotTrip), Some(other));
    assert!(
        (e.number(Field::ShotDistance).unwrap() - tape).abs() < 1e-9,
        "kept in the new trip's unit (metres), the same length"
    );
    assert!(
        (e.number(Field::ShotAzimuth).unwrap() - true_bearing).abs() < 1e-9,
        "the true bearing stays"
    );
    assert_eq!(
        e.number(Field::ShotDeclination),
        Some(decl),
        "it keeps the declination it was reduced with"
    );
    let p = page(&doc, other).unwrap();
    let now = p.rows.iter().find(|r| r.shot == Some(shot)).unwrap();
    assert!(
        (now.distance.unwrap() - tape).abs() < 1e-9,
        "the page shows the same tape"
    );
    assert!(
        (now.az_fs.unwrap() - compass).abs() < 1e-9,
        "and the same compass reading"
    );
    h.undo(&mut doc).unwrap();
    assert_eq!(
        doc.entity(shot).unwrap().reference(Field::ShotTrip),
        Some(trip),
        "one undo step puts it back"
    );
}

#[test]
fn a_move_that_would_change_the_cave_or_goes_nowhere_is_refused() {
    let mut doc = load("PitfallCave");
    let mut h = History::new();
    let trip = trips(&doc)[0].id;
    let (_, shot) = first_shot_row(&doc, trip);
    let other = metric_trip(&mut doc, &mut h, 0.0);
    apply(
        &mut doc,
        &mut h,
        vec![Action::Set {
            id: other,
            field: Field::TripTapeMode,
            value: Value::Text("horizontal".into()),
        }],
    );
    assert!(
        matches!(
            move_shot_to_trip(&doc, shot, other),
            Err(EditError::Invalid(_))
        ),
        "a slope tape read as a horizontal one would move the station"
    );
    assert_eq!(
        move_shot_to_trip(&doc, shot, shot),
        Err(EditError::NoSuchTrip)
    );
    assert!(
        move_shot_to_trip(&doc, shot, trip).unwrap().is_empty(),
        "already there: nothing to do"
    );
}

#[test]
fn a_move_and_a_reading_in_either_order_give_the_same_cave() {
    let mut base = load("PitfallCave");
    let mut h = History::new();
    let trip = trips(&base)[0].id;
    let (_, shot) = first_shot_row(&base, trip);
    let other = metric_trip(&mut base, &mut h, 10.0);
    let copy = |actor: u64| {
        let mut d = Document::new(ActorId(actor));
        for op in base.snapshot() {
            d.apply(&op).unwrap();
        }
        d
    };
    let (mut x, mut y) = (copy(2), copy(3));
    let ax = move_shot_to_trip(&x, shot, other).unwrap();
    let ox = x.edit(ax).unwrap().ops;
    let ay = set_reading(&y, shot, Reading::InclinationFs, Some(-12.0)).unwrap();
    let oy = y.edit(ay).unwrap().ops;
    let (mut p, mut q) = (copy(4), copy(5));
    for op in ox.iter().chain(&oy) {
        p.apply(op).unwrap();
    }
    for op in oy.iter().chain(&ox) {
        q.apply(op).unwrap();
    }
    assert_eq!(p, q);
}

/// The walls a station reads now, in metres.
fn station_walls(doc: &Document, station: Id) -> Walls {
    cave_draw::walls_at(doc, cave_draw::walls_source(doc, station).unwrap())
}

#[test]
fn moving_a_stations_first_leg_keeps_the_walls_it_reads_from_its_trip() {
    let mut doc = load("PitfallCave");
    let mut h = History::new();
    let trip = trips(&doc)[0].id;
    let (_, shot) = first_shot_row(&doc, trip);
    let a1 = doc
        .entity(shot)
        .unwrap()
        .reference(Field::ShotFrom)
        .unwrap();
    let src = cave_draw::walls_source(&doc, a1).unwrap();
    assert!(
        src.trip && src.entity == trip,
        "A1 reads its trip's opening row"
    );
    let before = station_walls(&doc, a1);
    assert!(before.left.is_some(), "Pitfall has walls at A1 to keep");
    let other = metric_trip(&mut doc, &mut h, 0.0);
    let a = move_shot_to_trip(&doc, shot, other).unwrap();
    apply(&mut doc, &mut h, a);
    let src = cave_draw::walls_source(&doc, a1).unwrap();
    assert!(
        src.trip && src.entity == other,
        "A1 now reads the metric trip"
    );
    let after = station_walls(&doc, a1);
    for (b, n) in [
        (before.left, after.left),
        (before.right, after.right),
        (before.up, after.up),
        (before.down, after.down),
    ] {
        match (b, n) {
            (Some(b), Some(n)) => assert!((b - n).abs() < 1e-9, "{b} m stays {n} m"),
            (b, n) => assert_eq!(b, n),
        }
    }
    assert_eq!(
        (
            after.left_open,
            after.right_open,
            after.up_open,
            after.down_open
        ),
        (
            before.left_open,
            before.right_open,
            before.up_open,
            before.down_open
        )
    );
    let t = doc.entity(other).unwrap();
    assert!(
        (t.number(Field::TripStartLeft).unwrap() - before.left.unwrap()).abs() < 1e-9,
        "written in the metric trip's unit"
    );
}

#[test]
fn a_move_onto_a_trip_whose_start_walls_differ_is_refused() {
    let mut doc = load("PitfallCave");
    let mut h = History::new();
    let trip = trips(&doc)[0].id;
    let (_, shot) = first_shot_row(&doc, trip);
    let other = metric_trip(&mut doc, &mut h, 0.0);
    apply(
        &mut doc,
        &mut h,
        vec![Action::Set {
            id: other,
            field: Field::TripStartLeft,
            value: Value::Number(Some(99.0)),
        }],
    );
    assert_eq!(
        move_shot_to_trip(&doc, shot, other),
        Err(EditError::StartWallsTaken("METRIC".into()))
    );
}

#[test]
fn a_moved_shot_keeps_the_declination_it_was_reduced_with() {
    let mut doc = load("PitfallCave");
    let mut h = History::new();
    let trip = trips(&doc)[0].id;
    let (row, shot) = first_shot_row(&doc, trip);
    // Pitfall imports a declination on every shot: clear it so the trip's is the one in use.
    apply(
        &mut doc,
        &mut h,
        vec![Action::Set {
            id: shot,
            field: Field::ShotDeclination,
            value: Value::Number(None),
        }],
    );
    let decl = doc
        .entity(trip)
        .unwrap()
        .number(Field::TripDeclination)
        .unwrap();
    assert!((decl - 10.0).abs() > 1e-6, "the trips must differ");
    let compass = page(&doc, trip).unwrap().rows[row].az_fs.unwrap();
    let other = metric_trip(&mut doc, &mut h, 10.0);
    let a = move_shot_to_trip(&doc, shot, other).unwrap();
    apply(&mut doc, &mut h, a);
    assert_eq!(
        doc.entity(shot).unwrap().number(Field::ShotDeclination),
        Some(decl)
    );
    let p = page(&doc, other).unwrap();
    let now = p.rows.iter().find(|r| r.shot == Some(shot)).unwrap();
    assert!(
        (now.az_fs.unwrap() - compass).abs() < 1e-9,
        "the compass reading on the page stays"
    );

    // A source trip with no declination at all reduced the bearing with none: the shot says 0.
    let mut doc = load("PitfallCave");
    let mut h = History::new();
    let (_, shot) = first_shot_row(&doc, trip);
    apply(
        &mut doc,
        &mut h,
        vec![
            Action::Set {
                id: shot,
                field: Field::ShotDeclination,
                value: Value::Number(None),
            },
            Action::Set {
                id: trip,
                field: Field::TripDeclination,
                value: Value::Number(None),
            },
        ],
    );
    let other = metric_trip(&mut doc, &mut h, 10.0);
    let a = move_shot_to_trip(&doc, shot, other).unwrap();
    apply(&mut doc, &mut h, a);
    assert_eq!(
        doc.entity(shot).unwrap().number(Field::ShotDeclination),
        Some(0.0)
    );
}

/// The tape of a shot in metres, read with its trip's unit.
fn tape_metres(doc: &Document, shot: Id) -> f64 {
    let e = doc.entity(shot).unwrap();
    e.number(Field::ShotDistance).unwrap() * cave_draw::factor_of(doc, e.reference(Field::ShotTrip))
}

/// Known limit (spec 2026-12-14-survey-drawn-registry, decision 10): values are stored in the trip's unit, so a move
/// and a concurrent unit-bearing edit (a tape typed on the old trip, or the new trip's unit changed) merge last writer
/// wins in the trip's unit. Both orders agree, but the cave's size can change. This pins today's outcome.
#[test]
fn a_move_and_a_concurrent_unit_bearing_edit_merge_last_writer_wins() {
    let mut base = load("PitfallCave");
    let mut h = History::new();
    let trip = trips(&base)[0].id;
    let (_, shot) = first_shot_row(&base, trip);
    let other = metric_trip(&mut base, &mut h, 10.0);
    let copy = |actor: u64| {
        let mut d = Document::new(ActorId(actor));
        for op in base.snapshot() {
            d.apply(&op).unwrap();
        }
        d
    };
    let merge = |a: &[cave_doc::Op], b: &[cave_doc::Op]| {
        let (mut p, mut q) = (copy(4), copy(5));
        for op in a.iter().chain(b) {
            p.apply(op).unwrap();
        }
        for op in b.iter().chain(a) {
            q.apply(op).unwrap();
        }
        assert_eq!(p, q, "both orders agree");
        p
    };

    // A tape typed as 50 m on the old (feet) trip, while another copy moves the shot to the metric trip.
    let (mut x, mut y) = (copy(2), copy(3));
    let was_tape = tape_metres(&x, shot);
    let ox = x
        .edit(move_shot_to_trip(&x, shot, other).unwrap())
        .unwrap()
        .ops;
    let oy = y
        .edit(set_reading(&y, shot, Reading::Distance, Some(50.0)).unwrap())
        .unwrap()
        .ops;
    let m = merge(&ox, &oy);
    assert_eq!(
        m.entity(shot).unwrap().reference(Field::ShotTrip),
        Some(other)
    );
    let held = m.entity(shot).unwrap().number(Field::ShotDistance).unwrap();
    let moved = ox.iter().any(|op| {
        matches!(
            op.action,
            Action::Set {
                field: Field::ShotDistance,
                ..
            }
        )
    });
    assert!(moved, "the move rewrites the tape in metres");
    // Today the move's later stamp wins: the tape keeps its old length and the typed 50 m is lost. Had the typed tape
    // won instead, 50 m written in feet would be read in metres and the shot would grow.
    assert!(
        (held - was_tape).abs() < 1e-9 && (tape_metres(&m, shot) - was_tape).abs() < 1e-9,
        "the move wins, last writer in the trip's unit ({held})"
    );

    // The new trip's unit turned to feet, while another copy moves the shot onto it in metres.
    let (mut x, mut y) = (copy(2), copy(3));
    let was = tape_metres(&x, shot);
    let ox = x
        .edit(move_shot_to_trip(&x, shot, other).unwrap())
        .unwrap()
        .ops;
    let oy = y
        .edit(vec![Action::Set {
            id: other,
            field: Field::TripDistanceUnit,
            value: Value::Text("ft".into()),
        }])
        .unwrap()
        .ops;
    let m = merge(&ox, &oy);
    assert!(
        (tape_metres(&m, shot) - was * 0.3048).abs() < 1e-9,
        "metres read as feet: the shot shrinks (the known limit)"
    );
}

// ---- a trip's settings for the registry (spec 2026-12-14-trips-scans-registry) ----
use cave_notebook::{TripField, set_trip_field, trip_detail};

#[test]
fn a_trips_detail_reads_its_settings_and_the_pages_totals() {
    let mut doc = load("PitfallCave");
    let mut h = History::new();
    let trip = trips(&doc)[0].id;
    apply(
        &mut doc,
        &mut h,
        vec![
            Action::Set {
                id: trip,
                field: Field::TripDistanceUnit,
                value: Value::Text("ft".into()),
            },
            Action::Set {
                id: trip,
                field: Field::TripTapeMode,
                value: Value::Text("horizontal".into()),
            },
            Action::Set {
                id: trip,
                field: Field::TripDeclinationSource,
                value: Value::Text("file".into()),
            },
        ],
    );
    let d = trip_detail(&doc, trip).unwrap();
    let p = page(&doc, trip).unwrap();
    assert_eq!(
        (
            d.unit.as_str(),
            d.tape_mode.as_str(),
            d.declination_source.as_str()
        ),
        ("ft", "horizontal", "file")
    );
    assert_eq!((d.index, d.count), (0, trips(&doc).len()));
    assert_eq!((d.shots, d.splays), (p.totals.shots, p.totals.splays));
    assert!((d.length - p.totals.length).abs() < 1e-9);
    assert_eq!(
        (&d.name, &d.date, &d.prefix, d.start, d.declination),
        (&p.name, &p.date, &p.prefix, p.start, p.declination)
    );
    assert!(d.bearings > 0 && d.bearings <= d.shots + d.splays);
    assert!(trip_detail(&doc, Id::from_name("no such trip")).is_none());
}

#[test]
fn a_typed_declination_is_recorded_as_typed() {
    let mut doc = load("PitfallCave");
    let mut h = History::new();
    let trip = trips(&doc)[0].id;
    let a = set_trip_declination(&doc, trip, 1.37).unwrap();
    apply(&mut doc, &mut h, a);
    assert_eq!(
        doc.entity(trip).unwrap().text(Field::TripDeclinationSource),
        "user"
    );
    assert_eq!(trip_detail(&doc, trip).unwrap().declination_source, "user");
    assert!(
        set_trip_declination(&doc, trip, 1.37).unwrap().is_empty(),
        "the same value again writes nothing"
    );
    h.undo(&mut doc).unwrap();
    assert_ne!(trip_detail(&doc, trip).unwrap().declination_source, "user");
}

#[test]
fn a_declination_and_a_date_in_either_order_give_the_same_cave() {
    let base = load("PitfallCave");
    let trip = trips(&base)[0].id;
    let copy = |actor: u64| {
        let mut d = Document::new(ActorId(actor));
        for op in base.snapshot() {
            d.apply(&op).unwrap();
        }
        d
    };
    let (mut x, mut y) = (copy(2), copy(3));
    let ax = set_trip_declination(&x, trip, 2.25).unwrap();
    let ox = x.edit(ax).unwrap().ops;
    let ay = set_trip_field(&y, trip, TripField::Date, "2026-11-29").unwrap();
    let oy = y.edit(ay).unwrap().ops;
    let (mut p, mut q) = (copy(4), copy(5));
    for op in ox.iter().chain(&oy) {
        p.apply(op).unwrap();
    }
    for op in oy.iter().chain(&ox) {
        q.apply(op).unwrap();
    }
    assert_eq!(p, q);
    let d = trip_detail(&p, trip).unwrap();
    assert_eq!(
        (
            d.declination,
            d.declination_source.as_str(),
            d.date.as_str()
        ),
        (Some(2.25), "user", "2026-11-29")
    );
}

#[test]
fn deleting_a_trip_hands_its_scan_pages_on_and_undo_puts_them_back() {
    use cave_scans::{
        Look, Target, add_anchor, alignment, holder, look, scans_of, set_look, set_trim, trim,
    };
    let mut doc = load("PitfallCave");
    let mut h = History::new();
    let all = trips(&doc);
    let (first, second) = (all[0].id, all[1].id);
    let stations = doc.ids_of(Kind::Station);
    for (i, s) in stations.iter().take(2).enumerate() {
        let a = add_anchor(
            &doc,
            first,
            "map",
            "book/p.png",
            10.0 + i as f64 * 50.0,
            5.0,
            Target::Station { id: *s },
            None,
        )
        .unwrap();
        apply(&mut doc, &mut h, a);
    }
    let outline = vec![[0.0, 0.0], [40.0, 0.0], [0.0, 40.0]];
    let a = set_trim(&doc, first, "map", "book/p.png", Some(outline.clone())).unwrap();
    apply(&mut doc, &mut h, a);
    let shown = Look {
        clean: true,
        ..Look::default()
    };
    let a = set_look(&doc, first, "map", "book/p.png", shown).unwrap();
    apply(&mut doc, &mut h, a);
    let matches = alignment(&doc, first, "map", "book/p.png");
    assert!(matches.is_some());

    let a = cave_notebook::remove_trip(&doc, first).unwrap();
    apply(&mut doc, &mut h, a);
    assert_eq!(
        alignment(&doc, second, "map", "book/p.png"),
        matches,
        "the matches moved on"
    );
    assert_eq!(
        trim(&doc, second, "map", "book/p.png"),
        Some(outline.clone()),
        "so did the outline"
    );
    assert_eq!(
        look(&doc, second, "map", "book/p.png"),
        shown,
        "and the look"
    );
    assert_eq!(holder(&doc, "book/p.png"), Some(second));
    assert!(
        scans_of(&doc, second).contains(&"book/p.png".to_string()),
        "linked there for older apps"
    );

    h.undo(&mut doc).unwrap();
    assert!(doc.entity(first).is_some());
    assert_eq!(alignment(&doc, first, "map", "book/p.png"), matches);
    assert_eq!(trim(&doc, first, "map", "book/p.png"), Some(outline));
    assert_eq!(
        alignment(&doc, second, "map", "book/p.png"),
        None,
        "undo takes the copy back"
    );
    assert_eq!(trim(&doc, second, "map", "book/p.png"), None);
    assert_eq!(holder(&doc, "book/p.png"), Some(first));
}

#[test]
fn revising_a_shot_moves_its_ends_and_kind_and_keeps_its_readings() {
    let mut doc = load("PitfallCave");
    let mut h = History::new();
    let trip = trips(&doc)[3].id;
    let mut ids = SeqIds::new(0xbeef);
    let (shot, a) = add_shot(&doc, &mut ids, trip, "A1", "NEW1", false).unwrap();
    apply(&mut doc, &mut h, a);
    let a = set_reading(&doc, shot, Reading::Distance, Some(4.5)).unwrap();
    apply(&mut doc, &mut h, a);
    let before = doc.entity(shot).unwrap().number(Field::ShotDistance);
    // renamed To (a new name makes a station), then a splay, then a leg again
    let a = revise_shot(&doc, &mut ids, shot, "A1", "NEW2").unwrap();
    apply(&mut doc, &mut h, a);
    let to = doc.entity(shot).unwrap().reference(Field::ShotTo).unwrap();
    assert_eq!(doc.entity(to).unwrap().text(Field::StationLabel), "NEW2");
    let a = revise_shot(&doc, &mut ids, shot, "A1", "").unwrap();
    apply(&mut doc, &mut h, a);
    let e = doc.entity(shot).unwrap();
    assert!(e.flag(Field::ShotSplay) && e.reference(Field::ShotTo).is_none());
    let a = revise_shot(&doc, &mut ids, shot, "A1", "NEW2").unwrap();
    apply(&mut doc, &mut h, a);
    let e = doc.entity(shot).unwrap();
    assert!(!e.flag(Field::ShotSplay) && e.reference(Field::ShotTo) == Some(to));
    assert_eq!(e.number(Field::ShotDistance), before, "the reading stays");
    assert!(
        revise_shot(&doc, &mut ids, shot, "A1", "NEW2")
            .unwrap()
            .is_empty(),
        "nothing to do"
    );
    assert!(revise_shot(&doc, &mut ids, shot, "", "NEW2").is_err());
    assert!(revise_shot(&doc, &mut ids, shot, "A1", "A1").is_err());
}

#[test]
fn two_phones_revising_one_shot_agree_in_either_order() {
    let mut base = load("PitfallCave");
    let trip = trips(&base)[3].id;
    let mut ids = SeqIds::new(0xcafe);
    let (shot, a) = add_shot(&base, &mut ids, trip, "A1", "NEW1", false).unwrap();
    base.edit(a).unwrap();
    base.take_outbox();
    let mut a = base.clone();
    a.set_actor(ActorId(2));
    let mut b = base.clone();
    b.set_actor(ActorId(3));
    let acts = revise_shot(&a, &mut SeqIds::new(0xa), shot, "A1", "").unwrap();
    a.edit(acts).unwrap();
    let acts = revise_shot(&b, &mut SeqIds::new(0xb), shot, "A1", "NEW9").unwrap();
    b.edit(acts).unwrap();
    let (sa, sb) = (a.take_outbox(), b.take_outbox());
    let mut ab = base.clone();
    for op in sa.iter().chain(&sb) {
        ab.apply(op).unwrap();
    }
    let mut ba = base.clone();
    for op in sb.iter().chain(&sa) {
        ba.apply(op).unwrap();
    }
    assert_eq!(ab, ba, "the same cave in either sync order");
}
