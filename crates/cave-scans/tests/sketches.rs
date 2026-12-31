//! Sketches looped on scan pages (Trim & Place): kept by two people at once, over scans placed before, and placed by the
//! rules of the spec.

use cave_doc::{Action, ActorId, Document, Field, History, Kind, Op, Value};
use cave_id::Id;
use cave_scans::*;

fn cave() -> (Document, Vec<Id>, Vec<Id>) {
    let path = format!(
        "{}/../cave-notebook/tests/data/PitfallCave.json",
        env!("CARGO_MANIFEST_DIR")
    );
    let doc =
        cave_fixture::from_shot_list(&std::fs::read_to_string(path).unwrap(), ActorId(1)).unwrap();
    let (trips, stations) = (trip_order(&doc), doc.ids_of(Kind::Station));
    (doc, trips, stations)
}

fn copy(doc: &Document, actor: u64) -> Document {
    let mut d = Document::new(ActorId(actor));
    for op in doc.snapshot() {
        d.apply(&op).unwrap();
    }
    d.take_outbox();
    d
}

fn swap(a: &mut Document, b: &mut Document, backwards: bool) {
    let (mut from_a, mut from_b) = (a.take_outbox(), b.take_outbox());
    if backwards {
        from_a.reverse();
        from_b.reverse();
    }
    from_b.iter().for_each(|op| a.apply(op).unwrap());
    from_a.iter().for_each(|op| b.apply(op).unwrap());
}

fn act(d: &mut Document, a: Result<Vec<Action>, ScanError>) {
    d.edit(a.unwrap()).unwrap();
}

fn at(x: f64, y: f64, w: f64, h: f64) -> Outline {
    vec![[x, y], [x + w, y], [x + w, y + h], [x, y + h]]
}

fn id(n: &str) -> Id {
    Id::from_name(n)
}

fn new(d: &mut Document, name: &str, page: &str, o: Outline, k: SketchKind) -> Id {
    let a = add_sketch(d, id(name), page, o, Some(k), "maya");
    act(d, a);
    id(name)
}

fn pin(x: f64, y: f64, at: PinAt) -> Pin {
    Pin {
        x,
        y,
        at,
        seen: None,
    }
}

fn put(d: &mut Document, s: Id, x: f64, y: f64, at: PinAt) {
    let a = set_pin(d, s, pin(x, y, at));
    act(d, a);
}

fn name(n: &str) -> PinAt {
    PinAt::Name(n.into())
}

fn add_station(d: &mut Document, n: &str) -> Id {
    let s = id(&format!("station {n}"));
    d.edit(vec![
        Action::Create {
            id: s,
            kind: Kind::Station,
        },
        Action::Set {
            id: s,
            field: Field::StationLabel,
            value: Value::Text(n.into()),
        },
    ])
    .unwrap();
    s
}

/// An old scan: three rubber-sheeted matches and an outline on a trip.
fn old_scan(d: &mut Document, trip: Id, st: &[Id]) -> Id {
    for (i, s) in st.iter().enumerate() {
        let t = Target::Station { id: *s };
        let a = add_anchor(
            d,
            trip,
            "map",
            "old.png",
            i as f64 * 90.0 + 10.0,
            20.0,
            t,
            None,
        );
        act(d, a);
    }
    let a = set_mode(d, trip, "map", "old.png", FitMode::Rubber);
    act(d, a);
    let a = set_trim(d, trip, "map", "old.png", Some(at(0.0, 0.0, 300.0, 200.0)));
    act(d, a);
    let s = sketches_on(d, "old.png");
    assert_eq!(s.len(), 1);
    s[0].id
}

#[test]
fn a_sketch_is_kept_read_back_and_saved() {
    let (mut d, _, st) = cave();
    let s = new(
        &mut d,
        "a",
        "b/p1.png",
        at(10.0, 10.0, 200.0, 100.0),
        SketchKind::Plan,
    );
    put(&mut d, s, 20.0, 30.0, PinAt::Station(st[0]));
    put(&mut d, s, 120.0, 40.0, name("ZZ9, by the pool"));
    act_turn(&mut d, s);
    let a = set_done(&d, s, true);
    act(&mut d, a);
    let got = sketch(&d, s).unwrap();
    assert_eq!(
        (got.page.as_str(), got.kind),
        ("b/p1.png", Some(SketchKind::Plan))
    );
    assert_eq!(
        (got.turn, got.done, got.by.as_str(), got.fit),
        (0.25, true, "maya", FitMode::Rubber)
    );
    assert_eq!(got.pins.len(), 2);
    assert_eq!(got.pins[1].at, name("ZZ9, by the pool"));
    // through the file's own form, and into another cave
    let ops: Vec<Op> =
        serde_json::from_str(&serde_json::to_string(&d.snapshot()).unwrap()).unwrap();
    let mut e = Document::new(ActorId(9));
    ops.iter().for_each(|o| e.apply(o).unwrap());
    assert_eq!(sketches(&e), sketches(&d));
    assert!(kept_pages(&d).contains(&"b/p1.png".to_string()));
    assert!(!page_trips(&d, "b/p1.png").is_empty());
}

fn act_turn(d: &mut Document, s: Id) {
    let a = set_turn(d, s, 0.25);
    act(d, a);
}

#[test]
fn any_change_but_a_look_asks_for_complete_again() {
    let (mut d, _, st) = cave();
    let s = new(
        &mut d,
        "a",
        "p.png",
        at(0.0, 0.0, 200.0, 100.0),
        SketchKind::Plan,
    );
    let done = |d: &Document| sketch(d, s).unwrap().done;
    let a = set_done(&d, s, true);
    act(&mut d, a);
    let look = Look {
        clean: true,
        ..Look::default()
    };
    let a = set_sketch_look(&d, s, look);
    act(&mut d, a);
    assert!(done(&d));
    put(&mut d, s, 1.0, 1.0, PinAt::Station(st[0]));
    assert!(!done(&d));
}

#[test]
fn two_people_on_one_sketch_both_keep_their_stations() {
    let (mut d, _, st) = cave();
    let s = new(
        &mut d,
        "a",
        "p.png",
        at(0.0, 0.0, 200.0, 100.0),
        SketchKind::Plan,
    );
    for backwards in [false, true] {
        let (mut a, mut b) = (copy(&d, 11), copy(&d, 12));
        put(&mut a, s, 5.0, 5.0, PinAt::Station(st[0]));
        put(&mut a, s, 9.0, 9.0, PinAt::Station(st[2]));
        put(&mut b, s, 6.0, 6.0, PinAt::Station(st[1]));
        put(&mut b, s, 8.0, 8.0, PinAt::Station(st[2])); // the same station: one pin, the later one
        new(
            &mut b,
            "b",
            "p.png",
            at(300.0, 0.0, 50.0, 50.0),
            SketchKind::Section,
        );
        swap(&mut a, &mut b, backwards);
        assert_eq!(a, b);
        assert_eq!(sketches(&a), sketches(&b));
        let got = sketch(&a, s).unwrap();
        assert_eq!(got.pins.len(), 3);
        assert_eq!(
            got.pins
                .iter()
                .find(|p| p.at == PinAt::Station(st[2]))
                .unwrap()
                .x,
            8.0
        );
        assert_eq!(sketches_on(&a, "p.png").len(), 2);
    }
}

#[test]
fn undo_takes_back_only_ones_own() {
    let (mut d, _, st) = cave();
    let s = new(
        &mut d,
        "a",
        "p.png",
        at(0.0, 0.0, 200.0, 100.0),
        SketchKind::Plan,
    );
    let (mut a, mut b) = (copy(&d, 11), copy(&d, 12));
    let mut h = History::new();
    let e = a
        .edit(set_pin(&a, s, pin(5.0, 5.0, PinAt::Station(st[0]))).unwrap())
        .unwrap();
    h.record(&e);
    put(&mut b, s, 6.0, 6.0, PinAt::Station(st[1]));
    swap(&mut a, &mut b, false);
    h.undo(&mut a).unwrap();
    swap(&mut a, &mut b, false);
    assert_eq!(a, b);
    let left = sketch(&b, s).unwrap().pins;
    assert_eq!(
        left.iter().map(|p| p.at.clone()).collect::<Vec<_>>(),
        [PinAt::Station(st[1])]
    );
}

#[test]
fn a_name_waits_then_is_its_station_and_a_rename_keeps_it() {
    let (mut d, _, _) = cave();
    let s = new(
        &mut d,
        "a",
        "p.png",
        at(0.0, 0.0, 200.0, 100.0),
        SketchKind::Plan,
    );
    put(&mut d, s, 5.0, 5.0, name("QX1"));
    put(&mut d, s, 7.0, 5.0, name("qx 1")); // the same name typed another way
    assert_eq!(sketch(&d, s).unwrap().pins.len(), 1);
    let st = add_station(&mut d, "QX1");
    assert_eq!(
        Names::of(&d).station(&d, &sketch(&d, s).unwrap().pins[0].at),
        Some(st)
    );
    // moved after the station came: tied to it, and still one pin
    put(&mut d, s, 9.0, 9.0, PinAt::Station(st));
    let pins = sketch(&d, s).unwrap().pins;
    assert_eq!((pins.len(), &pins[0].at), (1, &PinAt::Station(st)));
    d.edit(vec![Action::Set {
        id: st,
        field: Field::StationLabel,
        value: Value::Text("QX77".into()),
    }])
    .unwrap();
    assert_eq!(
        Names::of(&d).station(&d, &sketch(&d, s).unwrap().pins[0].at),
        Some(st)
    );
    let a = remove_pin(&d, s, &PinAt::Station(st));
    act(&mut d, a);
    assert!(sketch(&d, s).unwrap().pins.is_empty());
}

#[test]
fn one_names_a_station_while_the_other_picks_it_and_it_is_one_pin() {
    let (mut d, _, _) = cave();
    let s = new(
        &mut d,
        "a",
        "p.png",
        at(0.0, 0.0, 200.0, 100.0),
        SketchKind::Plan,
    );
    let (mut a, mut b) = (copy(&d, 11), copy(&d, 12));
    put(&mut a, s, 5.0, 5.0, name("QX1"));
    let st = add_station(&mut b, "QX1");
    put(&mut b, s, 6.0, 6.0, PinAt::Station(st));
    swap(&mut a, &mut b, true);
    assert_eq!(sketch(&a, s), sketch(&b, s));
    assert_eq!(sketch(&a, s).unwrap().pins.len(), 1);
    // taking it off takes both records, so the hidden one does not come back
    let r = remove_pin(&a, s, &PinAt::Station(st));
    act(&mut a, r);
    assert!(sketch(&a, s).unwrap().pins.is_empty());
}

#[test]
fn of_two_records_for_one_station_the_later_edit_holds() {
    let (mut d, _, _) = cave();
    let s = new(
        &mut d,
        "a",
        "p.png",
        at(0.0, 0.0, 200.0, 100.0),
        SketchKind::Plan,
    );
    let (mut a, mut b) = (copy(&d, 11), copy(&d, 12));
    let st = add_station(&mut b, "QX1");
    put(&mut a, s, 5.0, 5.0, name("QX1"));
    put(&mut b, s, 6.0, 6.0, PinAt::Station(st));
    // the one still without the station goes on moving the name: made first, changed last
    for x in [20.0, 30.0, 40.0, 50.0, 60.0, 70.0] {
        put(&mut a, s, x, 7.0, name("QX1"));
    }
    swap(&mut a, &mut b, false);
    assert_eq!(sketch(&a, s), sketch(&b, s));
    let pins = sketch(&a, s).unwrap().pins;
    assert_eq!((pins.len(), pins[0].x), (1, 70.0));
}

#[test]
fn an_old_scan_is_a_sketch_and_stays_in_its_old_form() {
    let (mut d, t, st) = cave();
    let s = old_scan(&mut d, t[0], &st[..3]);
    let got = sketch(&d, s).unwrap();
    assert_eq!(
        (got.kind, got.pins.len(), got.fit),
        (Some(SketchKind::Plan), 3, FitMode::Rubber)
    );
    // moving a match is seen by the old way of reading it, which is what an older CaveCAD does
    put(&mut d, s, 99.0, 98.0, PinAt::Station(st[1]));
    let al = alignment(&d, t[0], "map", "old.png").unwrap();
    assert_eq!(al.anchors.len(), 3);
    assert!(al.anchors.iter().any(|a| (a.px, a.py) == (99.0, 98.0)));
    put(&mut d, s, 50.0, 50.0, name("QX5"));
    let a = set_done(&d, s, true);
    act(&mut d, a);
    let got = sketch(&d, s).unwrap();
    assert_eq!((got.pins.len(), got.done), (4, true));
    assert_eq!(
        alignment(&d, t[0], "map", "old.png").unwrap().anchors.len(),
        3
    );
    let a = remove_sketch(&d, s);
    act(&mut d, a);
    assert!(sketches_on(&d, "old.png").is_empty());
    assert_eq!(alignment(&d, t[0], "map", "old.png"), None);
}

#[test]
fn two_people_on_one_old_scan_offline_both_keep_their_work() {
    let (mut d, t, st) = cave();
    let s = old_scan(&mut d, t[0], &st[..3]);
    for backwards in [false, true] {
        let (mut a, mut b) = (copy(&d, 11), copy(&d, 12));
        put(&mut a, s, 41.0, 42.0, PinAt::Station(st[0]));
        put(&mut b, s, 70.0, 71.0, PinAt::Station(st[4]));
        put(&mut b, s, 80.0, 81.0, PinAt::Station(st[1]));
        swap(&mut a, &mut b, backwards);
        assert_eq!(a, b);
        let pins = sketch(&a, s).unwrap().pins;
        let x = |k: usize| {
            pins.iter()
                .find(|p| p.at == PinAt::Station(st[k]))
                .unwrap()
                .x
        };
        assert_eq!((pins.len(), x(0), x(1), x(4)), (4, 41.0, 80.0, 70.0));
    }
}

#[test]
fn an_old_scan_kept_on_two_trips_goes_whole_when_it_becomes_something_else() {
    let (mut d, t, st) = cave();
    let s = old_scan(&mut d, t[0], &st[..3]);
    let a = add_anchor(
        &d,
        t[1],
        "map",
        "old.png",
        1.0,
        1.0,
        Target::Station { id: st[9] },
        None,
    );
    act(&mut d, a);
    let mut h = History::new();
    let e = d
        .edit(set_kind(&d, s, SketchKind::Profile, &Positions::default()).unwrap())
        .unwrap();
    h.record(&e);
    let all = sketches_on(&d, "old.png");
    assert_eq!(
        all.len(),
        1,
        "the other trip's does not come up in its place"
    );
    assert_eq!(
        (all[0].id, all[0].kind, all[0].pins.len()),
        (s, Some(SketchKind::Profile), 3)
    );
    assert!(all[0].older.is_none());
    h.undo(&mut d).unwrap();
    let back = sketch(&d, s).unwrap();
    assert!(back.older.is_some() && back.kind == Some(SketchKind::Plan) && back.pins.len() == 3);
}

#[test]
fn a_trip_deleted_leaves_the_sketches_and_an_older_version_restores_them() {
    let (mut d, t, st) = cave();
    let s = new(
        &mut d,
        "a",
        "p.png",
        at(0.0, 0.0, 200.0, 100.0),
        SketchKind::Plan,
    );
    put(&mut d, s, 5.0, 5.0, PinAt::Station(st[0]));
    let before = copy(&d, 5);
    let want = sketches(&d);
    let a = remove_sketch(&d, s);
    act(&mut d, a);
    assert!(sketches(&d).is_empty());
    d.edit(d.actions_to_reach(&before)).unwrap();
    assert_eq!(sketches(&d), want);
    d.edit(vec![Action::Remove {
        id: t[0],
        kind: Kind::Trip,
    }])
    .unwrap();
    assert_eq!(sketches(&d).len(), 1);
}

#[test]
fn what_makes_no_sense_is_refused() {
    let (mut d, _, st) = cave();
    let line = vec![[0.0, 0.0], [5.0, 5.0], [9.0, 9.0]];
    let refused = |p: &str, o| add_sketch(&d, id("x"), p, o, None, "").unwrap_err();
    assert_eq!(refused("p.png", line), ScanError::BadOutline);
    assert_eq!(
        refused("../p.png", at(0.0, 0.0, 9.0, 9.0)),
        ScanError::BadPath
    );
    assert_eq!(set_done(&d, id("no"), true), Err(ScanError::NoSuchSketch));
    let s = new(
        &mut d,
        "a",
        "p.png",
        at(0.0, 0.0, 200.0, 100.0),
        SketchKind::Plan,
    );
    for bad in [name("  "), PinAt::Station(id("no")), PinAt::Place(1.0, 1.0)] {
        assert_eq!(
            set_pin(&d, s, pin(1.0, 1.0, bad)),
            Err(ScanError::NoSuchStation)
        );
    }
    assert!(set_pin(&d, s, pin(f64::NAN, 1.0, PinAt::Station(st[0]))).is_err());
    let w = Wall {
        x: 1.0,
        y: 1.0,
        side: Side::Up,
    };
    assert_eq!(set_wall(&d, s, Some(w)), Err(ScanError::BadView));
}

#[test]
fn a_section_has_one_spot_and_keeps_nothing_of_the_plan_it_was() {
    let (mut d, _, st) = cave();
    let s = new(
        &mut d,
        "a",
        "p.png",
        at(0.0, 0.0, 200.0, 100.0),
        SketchKind::Plan,
    );
    put(&mut d, s, 5.0, 5.0, PinAt::Station(st[0]));
    put(&mut d, s, 6.0, 5.0, PinAt::Station(st[1]));
    let a = set_kind(&d, s, SketchKind::Section, &Positions::default());
    act(&mut d, a);
    assert!(sketch(&d, s).unwrap().pins.is_empty());
    let (mut a, mut b) = (copy(&d, 11), copy(&d, 12));
    put(&mut a, s, 5.0, 5.0, PinAt::Station(st[0]));
    put(&mut b, s, 6.0, 5.0, PinAt::Station(st[1]));
    swap(&mut a, &mut b, false);
    assert_eq!(a, b);
    assert_eq!(sketch(&a, s).unwrap().pins.len(), 1);
}

/// Random edits by two people, seen in any order, end alike and keep every sketch.
#[test]
fn any_order_ends_the_same() {
    let (base, t, st) = cave();
    let mut seed = 7_u64;
    let mut rnd = move |n: usize| {
        seed = seed
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        (seed >> 33) as usize % n
    };
    for round in 0..60 {
        let mut d = copy(&base, 3);
        let mut ids = vec![old_scan(&mut d, t[0], &st[..3])];
        ids.push(new(
            &mut d,
            "a",
            "p.png",
            at(0.0, 0.0, 200.0, 100.0),
            SketchKind::Plan,
        ));
        let (mut a, mut b) = (copy(&d, 11), copy(&d, 12));
        for step in 0..14 {
            let who = if rnd(2) == 0 { &mut a } else { &mut b };
            let s = ids[rnd(ids.len())];
            if sketch(who, s).is_none() {
                continue;
            }
            let (x, y) = (rnd(200) as f64, rnd(100) as f64);
            let r = match rnd(8) {
                0 => set_done(who, s, true),
                1 => set_turn(who, s, x / 100.0),
                2 => remove_pin(who, s, &PinAt::Station(st[rnd(5)])),
                3 => set_pin(who, s, pin(x, y, name(["QX1", "QX2"][rnd(2)]))),
                4 => set_outline(who, s, at(x, y, 60.0, 60.0)),
                5 => {
                    let n = id(&format!("{round} {step}"));
                    ids.push(n);
                    add_sketch(
                        who,
                        n,
                        "p.png",
                        at(x, y, 40.0, 40.0),
                        Some(SketchKind::Profile),
                        "",
                    )
                }
                _ => set_pin(who, s, pin(x, y, PinAt::Station(st[rnd(5)]))),
            };
            act(who, r);
        }
        let mut ops: Vec<Op> = a.take_outbox();
        ops.extend(b.take_outbox());
        for op in ops.clone() {
            a.apply(&op).unwrap();
            b.apply(&op).unwrap();
        }
        for i in (1..ops.len()).rev() {
            ops.swap(i, rnd(i + 1));
        }
        ops.extend(ops.clone()); // some arrive twice
        let mut c = copy(&d, 13);
        ops.iter().for_each(|o| c.apply(o).unwrap());
        assert_eq!(a, b);
        assert_eq!(a, c);
        let want = sketches(&a);
        assert_eq!(want, sketches(&c));
        assert_eq!(want.len(), ids.len());
    }
}

// ---- placing ----

/// A survey made up for the placing rules: B1 to B5 in plan and in run B, with walls at B2.
fn survey(d: &mut Document) -> (Vec<Id>, Frames) {
    let b: Vec<Id> = (1..=5).map(|i| add_station(d, &format!("QB{i}"))).collect();
    let mut f = Frames::default();
    let plan = [
        (0.0, 0.0),
        (10.0, 1.0),
        (20.0, -1.0),
        (30.0, 2.0),
        (40.0, 0.0),
    ];
    f.plan = b.iter().copied().zip(plan).collect();
    let run = [
        (0.0, 100.0),
        (10.0, 98.0),
        (20.0, 97.0),
        (30.0, 97.0),
        (40.0, 95.0),
    ];
    f.runs
        .insert("QB".into(), b.iter().copied().zip(run).collect());
    f.walls
        .insert(b[1], [Some(2.0), Some(3.0), Some(1.0), Some(1.0)]);
    (b, f)
}

fn standing(d: &Document, f: &Frames, s: Id) -> Standing {
    let all = sketches(d);
    stand(d, &all, f).into_iter().find(|x| x.id == s).unwrap()
}

fn goes(s: &Spot, x: f64, y: f64) -> (f64, f64) {
    match &s.bend {
        Some(Bend::Mls(m)) => m.at(x, y),
        Some(Bend::Spline(t)) => t.at(x, y),
        None => (
            s.matrix[0] * x + s.matrix[1] * y + s.matrix[2],
            s.matrix[3] * x + s.matrix[4] * y + s.matrix[5],
        ),
    }
}

fn near(a: (f64, f64), b: (f64, f64)) {
    assert!((a.0 - b.0).hypot(a.1 - b.1) < 1e-6, "{a:?} is not {b:?}");
}

#[test]
fn a_plan_needs_two_stations_then_bends_through_them_all() {
    let (mut d, _, _) = cave();
    let (b, f) = survey(&mut d);
    let s = id("a");
    let a = add_sketch(&d, s, "p.png", at(0.0, 0.0, 900.0, 300.0), None, "");
    act(&mut d, a);
    assert_eq!(standing(&d, &f, s).state, State::Needs(Need::Kind));
    let a = set_kind(&d, s, SketchKind::Plan, &Positions::default());
    act(&mut d, a);
    put(&mut d, s, 100.0, 100.0, PinAt::Station(b[0]));
    let got = standing(&d, &f, s);
    assert_eq!(
        (got.state, got.ready, got.spot),
        (State::Needs(Need::Stations), false, None)
    );
    put(&mut d, s, 300.0, 80.0, PinAt::Station(b[1]));
    let got = standing(&d, &f, s);
    assert_eq!((got.state, got.ready), (State::Placed, true));
    let spot = got.spot.unwrap();
    assert!(spot.bend.is_none() && spot.view == "map");
    near(goes(&spot, 300.0, 80.0), (10.0, 1.0));
    put(&mut d, s, 880.0, 90.0, PinAt::Station(b[4]));
    let all = sketches(&d);
    let st = &stand(&d, &all, &f)[0];
    let spot = st.spot.as_ref().unwrap();
    assert!(matches!(spot.bend, Some(Bend::Mls(_))));
    near(goes(spot, 880.0, 90.0), (40.0, 0.0));
    // the two between are guessed about where the bend puts them
    let p = predicted(&d, &all[0], st, &f.plan);
    assert_eq!(p.len(), 2);
    for (st, x, y) in p {
        let (want, got) = (f.plan[&st], goes(spot, x, y));
        assert!(
            (want.0 - got.0).hypot(want.1 - got.1) < 1.0,
            "{got:?} is not near {want:?}"
        );
    }
}

#[test]
fn it_waits_for_names_not_typed_yet_and_can_be_complete() {
    let (mut d, _, _) = cave();
    let (b, mut f) = survey(&mut d);
    let s = new(
        &mut d,
        "a",
        "p.png",
        at(0.0, 0.0, 900.0, 300.0),
        SketchKind::Plan,
    );
    put(&mut d, s, 100.0, 100.0, name("QC1"));
    put(&mut d, s, 300.0, 80.0, name("QC2"));
    let got = standing(&d, &f, s);
    assert_eq!(got.state, State::Waiting(vec!["QC1".into(), "QC2".into()]));
    assert!(got.ready);
    for (n, p) in [("QC1", (50.0, 5.0)), ("QC2", (60.0, 5.0))] {
        let st = add_station(&mut d, n);
        assert!(
            matches!(standing(&d, &f, s).state, State::Waiting(w) if w.contains(&n.to_string())),
            "in the notebook but not reached by a shot"
        );
        f.plan.insert(st, p);
    }
    let got = standing(&d, &f, s);
    assert_eq!(got.state, State::Placed);
    near(goes(&got.spot.unwrap(), 300.0, 80.0), (60.0, 5.0));
    let _ = b;
}

#[test]
fn one_station_takes_size_and_turn_from_the_page_and_a_hand_turn_until_a_second() {
    let (mut d, _, _) = cave();
    let (b, f) = survey(&mut d);
    let lend = new(
        &mut d,
        "a",
        "p.png",
        at(0.0, 0.0, 900.0, 300.0),
        SketchKind::Plan,
    );
    let s = new(
        &mut d,
        "b",
        "p.png",
        at(0.0, 400.0, 900.0, 300.0),
        SketchKind::Plan,
    );
    put(&mut d, s, 500.0, 500.0, PinAt::Station(b[2]));
    assert_eq!(standing(&d, &f, s).state, State::Needs(Need::Stations));
    // the page is lying on its side: north is to the right, 0.05 m a pixel
    put(&mut d, lend, 100.0, 100.0, PinAt::Station(b[0]));
    put(&mut d, lend, 120.0, 300.0, PinAt::Station(b[1]));
    let got = standing(&d, &f, s);
    assert_eq!((got.state, got.ready), (State::Estimated, true));
    let spot = got.spot.unwrap();
    let l = standing(&d, &f, lend).spot.unwrap();
    for i in [0, 1, 3, 4] {
        assert!(
            (spot.matrix[i] - l.matrix[i]).abs() < 1e-9,
            "the same size and turn"
        );
    }
    near(goes(&spot, 500.0, 500.0), f.plan[&b[2]]);
    let a = set_turn(&d, s, std::f64::consts::FRAC_PI_2);
    act(&mut d, a);
    let t = standing(&d, &f, s).spot.unwrap();
    near(goes(&t, 500.0, 500.0), f.plan[&b[2]]);
    near(
        (t.matrix[0], t.matrix[3]),
        (-spot.matrix[3], spot.matrix[0]),
    );
    put(&mut d, s, 700.0, 500.0, PinAt::Station(b[3]));
    let got = standing(&d, &f, s);
    assert_eq!(got.state, State::Placed);
    near(goes(&got.spot.unwrap(), 700.0, 500.0), f.plan[&b[3]]);
}

#[test]
fn sizes_that_disagree_are_not_guessed_from() {
    let (mut d, _, _) = cave();
    let (b, f) = survey(&mut d);
    for (n, y, far) in [("a", 0.0, 200.0), ("b", 200.0, 260.0)] {
        let l = new(
            &mut d,
            n,
            "p.png",
            at(0.0, y, 900.0, 150.0),
            SketchKind::Plan,
        );
        put(&mut d, l, 100.0, y, PinAt::Station(b[0]));
        put(&mut d, l, 100.0 + far, y, PinAt::Station(b[1]));
    }
    let s = new(
        &mut d,
        "c",
        "p.png",
        at(0.0, 400.0, 900.0, 300.0),
        SketchKind::Plan,
    );
    put(&mut d, s, 500.0, 500.0, PinAt::Station(b[2]));
    assert_eq!(standing(&d, &f, s).state, State::Needs(Need::Size));
}

#[test]
fn a_profile_lies_level_and_a_section_takes_its_wall_from_the_readings() {
    let (mut d, _, _) = cave();
    let (b, mut f) = survey(&mut d);
    let plan = new(
        &mut d,
        "a",
        "p.png",
        at(0.0, 0.0, 900.0, 300.0),
        SketchKind::Plan,
    );
    put(&mut d, plan, 100.0, 100.0, PinAt::Station(b[0]));
    put(&mut d, plan, 120.0, 300.0, PinAt::Station(b[1]));
    let s = new(
        &mut d,
        "b",
        "p.png",
        at(0.0, 400.0, 900.0, 300.0),
        SketchKind::Profile,
    );
    put(&mut d, s, 500.0, 500.0, PinAt::Station(b[2]));
    let got = standing(&d, &f, s);
    assert_eq!(got.state, State::Estimated);
    let spot = got.spot.unwrap();
    assert_eq!(spot.view, "profile:QB");
    assert!(
        spot.matrix[3].abs() < 1e-12 && spot.matrix[0] > 0.0,
        "a plan lends its size, not its turn"
    );

    let c = new(
        &mut d,
        "c",
        "p.png",
        at(1000.0, 0.0, 100.0, 100.0),
        SketchKind::Section,
    );
    put(&mut d, c, 1050.0, 50.0, PinAt::Station(b[1]));
    assert_eq!(standing(&d, &f, c).state, State::Needs(Need::Wall));
    let w = Wall {
        x: 1010.0,
        y: 50.0,
        side: Side::Left,
    };
    let a = set_wall(&d, c, Some(w));
    act(&mut d, a);
    let got = standing(&d, &f, c);
    assert_eq!(got.state, State::Placed);
    near(goes(&got.spot.unwrap(), 1010.0, 50.0), (-2.0, 0.0));
    // another section on the page needs no wall; it is a size only a section may take
    let e = new(
        &mut d,
        "e",
        "p.png",
        at(1000.0, 200.0, 100.0, 100.0),
        SketchKind::Section,
    );
    put(&mut d, e, 1050.0, 250.0, PinAt::Station(b[3]));
    let got = standing(&d, &f, e);
    assert_eq!(got.state, State::Estimated);
    near(goes(&got.spot.unwrap(), 1050.0, 210.0), (0.0, 2.0));
    // a wall nobody has read yet waits, and lands when it is typed
    let walls = f.walls.remove(&b[1]).unwrap();
    assert_eq!(standing(&d, &f, c).state, State::Waiting(vec![]));
    assert_eq!(standing(&d, &f, e).state, State::Waiting(vec![]));
    f.walls.insert(b[1], walls);
    assert_eq!(standing(&d, &f, e).state, State::Estimated);
}

#[test]
fn a_pitch_has_no_plan_size_so_nothing_is_made_up() {
    // straight down: the two stations are one place on the map
    let (mut d, _, _) = cave();
    let (b, mut f) = survey(&mut d);
    f.plan.insert(b[1], f.plan[&b[0]]);
    let s = new(
        &mut d,
        "a",
        "p.png",
        at(0.0, 0.0, 900.0, 300.0),
        SketchKind::Plan,
    );
    put(&mut d, s, 100.0, 100.0, PinAt::Station(b[0]));
    put(&mut d, s, 130.0, 100.0, PinAt::Station(b[1]));
    let got = standing(&d, &f, s);
    assert_eq!(
        (got.state, got.ready, got.spot),
        (State::Needs(Need::Size), false, None)
    );
}

#[test]
fn an_old_scan_keeps_the_bend_it_has() {
    let (mut d, t, _) = cave();
    let (b, f) = survey(&mut d);
    for (i, x) in [(0, 100.0), (1, 300.0), (2, 500.0)] {
        let a = add_anchor(
            &d,
            t[0],
            "map",
            "o.png",
            x,
            if i == 1 { 80.0 } else { 100.0 },
            Target::Station { id: b[i] },
            None,
        );
        act(&mut d, a);
    }
    let a = set_mode(&d, t[0], "map", "o.png", FitMode::Rubber);
    act(&mut d, a);
    let all = sketches(&d);
    let spot = stand(&d, &all, &f)[0].spot.clone().unwrap();
    let now = &placements(&d, "map", &f.plan)[0];
    assert_eq!(spot.bend, now.warp.clone().map(Bend::Spline));
    assert_eq!(spot.matrix, now.matrix);
}

#[test]
fn one_drawing_looped_twice_is_noticed() {
    let (mut d, _, _) = cave();
    let f = Frames::default();
    let a = new(
        &mut d,
        "a",
        "p.png",
        at(0.0, 0.0, 200.0, 100.0),
        SketchKind::Plan,
    );
    let b = new(
        &mut d,
        "b",
        "p.png",
        at(10.0, 5.0, 200.0, 100.0),
        SketchKind::Plan,
    );
    let c = new(
        &mut d,
        "c",
        "p.png",
        at(150.0, 0.0, 200.0, 100.0),
        SketchKind::Plan,
    );
    assert_eq!(standing(&d, &f, a).twin, Some(b));
    assert_eq!(standing(&d, &f, b).twin, Some(a));
    assert_eq!(standing(&d, &f, c).twin, None);
}

#[test]
fn a_sketch_tells_when_the_survey_moved_under_it_and_still_fits_ends_that() {
    let (mut d, _, st) = cave();
    let s = new(
        &mut d,
        "s",
        "p.png",
        at(0.0, 0.0, 500.0, 300.0),
        SketchKind::Plan,
    );
    let was = [(0.0, 0.0), (10.0, 0.0), (20.0, 5.0)];
    for (i, p) in was.iter().enumerate() {
        let mut q = pin(i as f64 * 100.0, 50.0, PinAt::Station(st[i]));
        q.seen = Some(*p);
        let a = set_pin(&d, s, q);
        act(&mut d, a);
    }
    let a = set_done(&d, s, true);
    act(&mut d, a);
    let now = |bend: f64| -> Positions {
        (0..3)
            .map(|i| {
                (
                    st[i],
                    (was[i].0 + 7.0 + if i == 2 { bend } else { 0.0 }, was[i].1),
                )
            })
            .collect()
    };
    let moved = |d: &Document, p: &Positions| {
        cave_scans::moved(d, &sketch(d, s).unwrap(), &Names::of(d), p)
    };
    assert!(
        moved(&d, &now(0.0)).unwrap() < 1e-6,
        "all of it moved: nothing to look at"
    );
    assert!(moved(&d, &now(3.0)).unwrap() > 0.5);
    let a = keep_sketch(&d, s, &now(3.0));
    act(&mut d, a);
    assert!(moved(&d, &now(3.0)).unwrap() < 1e-6);
    assert!(sketch(&d, s).unwrap().done, "still complete");
}

#[test]
fn one_says_it_still_fits_while_the_other_moves_a_station() {
    for backwards in [false, true] {
        let (mut a, _, st) = cave();
        let s = new(
            &mut a,
            "s",
            "p.png",
            at(0.0, 0.0, 500.0, 300.0),
            SketchKind::Plan,
        );
        for (i, x) in [100.0, 200.0, 300.0].into_iter().enumerate() {
            put(&mut a, s, x, 50.0, PinAt::Station(st[i]));
        }
        let mut b = copy(&a, 2);
        let now: Positions = (0..3).map(|i| (st[i], (i as f64, 0.0))).collect();
        let e = keep_sketch(&a, s, &now);
        act(&mut a, e);
        put(&mut b, s, 222.0, 60.0, PinAt::Station(st[1]));
        swap(&mut a, &mut b, backwards);
        assert_eq!(sketch(&a, s), sketch(&b, s), "the same on both");
        assert_eq!(sketch(&a, s).unwrap().pins.len(), 3);
    }
}

#[test]
fn a_plan_made_a_profile_is_measured_from_there() {
    let (mut d, _, st) = cave();
    let s = new(
        &mut d,
        "s",
        "p.png",
        at(0.0, 0.0, 500.0, 300.0),
        SketchKind::Plan,
    );
    put(&mut d, s, 100.0, 50.0, PinAt::Station(st[0]));
    let there: Positions = [(st[0], (4.0, -2.0))].into_iter().collect();
    let a = set_kind(&d, s, SketchKind::Profile, &there);
    act(&mut d, a);
    assert_eq!(sketch(&d, s).unwrap().pins[0].seen, Some((4.0, -2.0)));
}
