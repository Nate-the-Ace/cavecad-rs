//! A shot's switches and class, one field of a station's lead mark, and a drawn thing's trip (spec
//! 2026-12-14-survey-drawn-registry): only what changes is written, refusals change nothing, and two editors' changes
//! give the same cave in either order.

use cave_doc::{Action, ActorId, Document, Field, Kind, Value};
use cave_draw::{
    DrawError, ShotEdit, set_shot, set_shot_class, set_station_field, set_stroke_trip, shot_now,
};
use cave_id::Id;

#[derive(Clone, Copy)]
struct Ids {
    trip: Id,
    other: Id,
    a: Id,
    b: Id,
    shot: Id,
    line: Id,
}

/// Two trips in metres, stations A1 and A2, a 5 m leg between them with bearing `az` and inclination `inc`, and a
/// wall drawn on the Map.
fn cave(az: Option<f64>, inc: Option<f64>) -> (Document, Ids) {
    let mut doc = Document::new(ActorId(1));
    let ids = Ids {
        trip: Id::from_name("trip"),
        other: Id::from_name("trip2"),
        a: Id::from_name("a"),
        b: Id::from_name("b"),
        shot: Id::from_name("shot"),
        line: Id::from_name("line"),
    };
    let mut acts = vec![
        Action::Create {
            id: ids.trip,
            kind: Kind::Trip,
        },
        Action::Create {
            id: ids.other,
            kind: Kind::Trip,
        },
        Action::Create {
            id: ids.a,
            kind: Kind::Station,
        },
        Action::Create {
            id: ids.b,
            kind: Kind::Station,
        },
        Action::Create {
            id: ids.shot,
            kind: Kind::Shot,
        },
        Action::Create {
            id: ids.line,
            kind: Kind::Feature,
        },
    ];
    let mut set = |id: Id, field: Field, value: Value| acts.push(Action::Set { id, field, value });
    set(ids.a, Field::StationLabel, Value::Text("A1".into()));
    set(ids.b, Field::StationLabel, Value::Text("A2".into()));
    set(ids.shot, Field::ShotTrip, Value::Ref(Some(ids.trip)));
    set(ids.shot, Field::ShotFrom, Value::Ref(Some(ids.a)));
    set(ids.shot, Field::ShotTo, Value::Ref(Some(ids.b)));
    set(ids.shot, Field::ShotDistance, Value::Number(Some(5.0)));
    set(ids.shot, Field::ShotAzimuth, Value::Number(az));
    set(ids.shot, Field::ShotInclination, Value::Number(inc));
    set(ids.line, Field::FeatureView, Value::Text("map".into()));
    set(ids.line, Field::FeatureType, Value::Text("wall".into()));
    doc.edit(acts).unwrap();
    (doc, ids)
}

/// Two editors make their changes on their own copies of `base`; their ops applied in both orders give one cave,
/// which is returned.
fn converges(
    base: &Document,
    a: impl Fn(&Document) -> Vec<Action>,
    b: impl Fn(&Document) -> Vec<Action>,
) -> Document {
    let copy = |actor: u64| {
        let mut d = Document::new(ActorId(actor));
        for op in base.snapshot() {
            d.apply(&op).unwrap();
        }
        d
    };
    let (mut x, mut y) = (copy(2), copy(3));
    let ax = a(&x);
    let ox = x.edit(ax).unwrap().ops;
    let ay = b(&y);
    let oy = y.edit(ay).unwrap().ops;
    let (mut p, mut q) = (copy(4), copy(5));
    for op in ox.iter().chain(&oy) {
        p.apply(op).unwrap();
    }
    for op in oy.iter().chain(&ox) {
        q.apply(op).unwrap();
    }
    assert_eq!(p, q, "either order gives the same cave");
    assert_ne!(p, *base, "the edits did something");
    p
}

#[test]
fn the_two_new_switches_are_written_only_when_asked_and_changed() {
    let (doc, ids) = cave(Some(45.0), Some(10.0));
    let now = shot_now(&doc, ids.shot).unwrap();
    assert_eq!(
        (now.exclude_from_length, now.azimuth_omitted),
        (Some(false), Some(false))
    );
    let left_out = ShotEdit {
        exclude_from_length: None,
        azimuth_omitted: None,
        ..now
    };
    assert!(
        set_shot(&doc, ids.shot, left_out).unwrap().is_empty(),
        "a caller that leaves them out leaves them as they are"
    );
    let on = ShotEdit {
        exclude_from_length: Some(true),
        ..now
    };
    assert_eq!(
        set_shot(&doc, ids.shot, on).unwrap(),
        vec![Action::Set {
            id: ids.shot,
            field: Field::ShotExcludeFromLength,
            value: Value::Flag(true),
        }]
    );
}

#[test]
fn no_bearing_recorded_never_invents_due_north() {
    let omit = |doc: &Document, shot: Id| {
        set_shot(
            doc,
            shot,
            ShotEdit {
                azimuth_omitted: Some(true),
                ..shot_now(doc, shot).unwrap()
            },
        )
    };
    let (doc, ids) = cave(None, Some(10.0));
    assert_eq!(
        omit(&doc, ids.shot),
        Err(DrawError::NoBearing),
        "sloping with no bearing: it would be drawn due north"
    );
    let (doc, ids) = cave(None, None);
    assert_eq!(
        omit(&doc, ids.shot),
        Err(DrawError::NoBearing),
        "no inclination is no evidence of a pitch"
    );
    let (doc, ids) = cave(None, Some(-88.0));
    assert_eq!(
        omit(&doc, ids.shot).unwrap().len(),
        1,
        "a pitch may have no bearing"
    );
    let (doc, ids) = cave(Some(45.0), Some(10.0));
    assert_eq!(
        omit(&doc, ids.shot).unwrap(),
        vec![Action::Set {
            id: ids.shot,
            field: Field::ShotAzimuthOmitted,
            value: Value::Flag(true),
        }],
        "a kept reading: only the switch is written, the reading stays and still places the leg"
    );
}

#[test]
fn a_shots_class_is_one_of_four_and_blank_clears_it() {
    let (mut doc, ids) = cave(Some(45.0), Some(10.0));
    let a = set_shot_class(&doc, ids.shot, " Ridge ").unwrap();
    assert_eq!(
        a,
        vec![Action::Set {
            id: ids.shot,
            field: Field::ShotClass,
            value: Value::Text("ridge".into()),
        }]
    );
    doc.edit(a).unwrap();
    assert!(
        set_shot_class(&doc, ids.shot, "ridge").unwrap().is_empty(),
        "unchanged: nothing"
    );
    assert_eq!(
        set_shot_class(&doc, ids.shot, "bogus"),
        Err(DrawError::BadStroke)
    );
    assert_eq!(
        set_shot_class(&doc, ids.shot, "").unwrap(),
        vec![Action::Set {
            id: ids.shot,
            field: Field::ShotClass,
            value: Value::Text(String::new()),
        }]
    );
    assert_eq!(
        set_shot_class(&doc, ids.a, "feature"),
        Err(DrawError::NoStations),
        "a station is not a shot"
    );
}

#[test]
fn a_station_field_changes_alone_and_only_the_lead_mark() {
    let (mut doc, ids) = cave(Some(45.0), Some(10.0));
    let a = set_station_field(&doc, ids.a, Field::StationStatus, " pushed ").unwrap();
    assert_eq!(a.len(), 1);
    doc.edit(a).unwrap();
    let b = set_station_field(&doc, ids.a, Field::StationAssigned, "Ana").unwrap();
    assert_eq!(
        b,
        vec![Action::Set {
            id: ids.a,
            field: Field::StationAssigned,
            value: Value::Text("Ana".into()),
        }],
        "Who is written alone: the status stays as stored"
    );
    doc.edit(b).unwrap();
    assert_eq!(
        doc.entity(ids.a).unwrap().text(Field::StationStatus),
        "pushed"
    );
    assert!(
        set_station_field(&doc, ids.a, Field::StationAssigned, "Ana")
            .unwrap()
            .is_empty()
    );
    assert_eq!(
        set_station_field(&doc, ids.a, Field::StationLabel, "X"),
        Err(DrawError::BadStroke),
        "the name has its own edit"
    );
    assert_eq!(
        set_station_field(&doc, ids.shot, Field::StationStatus, "open"),
        Err(DrawError::NoStations)
    );
}

#[test]
fn a_drawn_things_trip_must_be_a_trip_of_the_cave() {
    let (mut doc, ids) = cave(Some(45.0), Some(10.0));
    let a = set_stroke_trip(&doc, ids.line, ids.other).unwrap();
    assert_eq!(
        a,
        vec![Action::Set {
            id: ids.line,
            field: Field::FeatureTrip,
            value: Value::Ref(Some(ids.other)),
        }]
    );
    doc.edit(a).unwrap();
    assert!(
        set_stroke_trip(&doc, ids.line, ids.other)
            .unwrap()
            .is_empty()
    );
    assert_eq!(
        set_stroke_trip(&doc, ids.line, ids.a),
        Err(DrawError::NoTrip),
        "a station is not a trip"
    );
    assert_eq!(
        set_stroke_trip(&doc, ids.line, Id::from_name("nowhere")),
        Err(DrawError::NoTrip)
    );
    assert_eq!(
        set_stroke_trip(&doc, ids.shot, ids.trip),
        Err(DrawError::NoStations),
        "a shot is not a drawing"
    );
}

#[test]
fn two_editors_in_either_order_give_the_same_cave() {
    let (base, ids) = cave(Some(45.0), Some(10.0));
    converges(
        &base,
        |d| {
            let mut v = set_shot_class(d, ids.shot, "feature").unwrap();
            v.extend(set_station_field(d, ids.a, Field::StationStatus, "open").unwrap());
            v.extend(
                set_shot(
                    d,
                    ids.shot,
                    ShotEdit {
                        exclude_from_length: Some(true),
                        ..shot_now(d, ids.shot).unwrap()
                    },
                )
                .unwrap(),
            );
            v
        },
        |d| {
            let mut v = set_shot_class(d, ids.shot, "ridge").unwrap();
            v.extend(set_station_field(d, ids.a, Field::StationAssigned, "Ana").unwrap());
            v.extend(set_stroke_trip(d, ids.line, ids.other).unwrap());
            v
        },
    );
}

/// One copy turns No bearing recorded on for a pitch with no bearing while another tips it to -30°: the merged shot has
/// the switch on, no bearing and is not a pitch. The solver leaves it unplaced (as a shot missing a reading) rather
/// than placing it due north.
#[test]
fn a_switch_and_a_tipped_inclination_never_place_a_shot_due_north() {
    let (base, ids) = cave(None, Some(-88.0));
    let merged = converges(
        &base,
        |d| {
            set_shot(
                d,
                ids.shot,
                ShotEdit {
                    azimuth_omitted: Some(true),
                    ..shot_now(d, ids.shot).unwrap()
                },
            )
            .unwrap()
        },
        |d| {
            set_shot(
                d,
                ids.shot,
                ShotEdit {
                    inclination: Some(-30.0),
                    ..shot_now(d, ids.shot).unwrap()
                },
            )
            .unwrap()
        },
    );
    let e = merged.entity(ids.shot).unwrap();
    assert!(e.flag(Field::ShotAzimuthOmitted));
    assert_eq!(e.number(Field::ShotInclination), Some(-30.0));
    let x = cave_survey::extract(&merged);
    assert!(
        x.legs.iter().all(|l| l.shot != ids.shot),
        "not placed at an invented bearing"
    );
    assert!(
        x.skipped
            .iter()
            .any(|s| s.shot == ids.shot && s.reason == cave_survey::SkipReason::Unusable),
        "reported the same way as a shot missing a reading"
    );
}

#[test]
fn no_bearing_recorded_reads_the_pitch_as_the_solver_does() {
    let (doc, ids) = cave(None, None);
    let edit = ShotEdit {
        inclination: Some(-86.0),
        back_inclination: Some(70.0),
        azimuth_omitted: Some(true),
        ..shot_now(&doc, ids.shot).unwrap()
    };
    assert_eq!(
        set_shot(&doc, ids.shot, edit),
        Err(DrawError::NoBearing),
        "-86 and +70 average to -78: not a pitch"
    );
    let edit = ShotEdit {
        back_inclination: Some(88.0),
        ..edit
    };
    assert!(
        set_shot(&doc, ids.shot, edit).is_ok(),
        "-86 and +88 average to -87: a pitch"
    );
}
