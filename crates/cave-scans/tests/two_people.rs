//! Two people placing scans in one cave at once: neither takes the other's matches away, whatever order edits arrive in.

use cave_doc::{Action, ActorId, Document, Field, History, Kind, Op, Value};
use cave_id::Id;
use cave_scans::{
    Alignment, Anchor, FitMode, Look, Target, add_anchor, alignment, hand_on, holder, kept_pages,
    link, look, page_trips, placements, remove_anchor, set_look, set_mode, trip_order, unlink,
};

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

fn pair() -> (Document, Document, Vec<Id>, Vec<Id>) {
    let (doc, trips, stations) = cave();
    (copy(&doc, 11), copy(&doc, 12), trips, stations)
}

/// Each gets what the other did, last edit first when `backwards`.
fn swap(a: &mut Document, b: &mut Document, backwards: bool) {
    let (mut from_a, mut from_b) = (a.take_outbox(), b.take_outbox());
    if backwards {
        from_a.reverse();
        from_b.reverse();
    }
    from_b.iter().for_each(|op| a.apply(op).unwrap());
    from_a.iter().for_each(|op| b.apply(op).unwrap());
}

fn matched(d: &mut Document, trip: Id, page: &str, px: f64, st: Id) {
    let target = Target::Station { id: st };
    let a = add_anchor(d, trip, "map", page, px, 5.0, target, Some((px, 1.0))).unwrap();
    d.edit(a).unwrap();
}

fn stations_on(d: &Document, trip: Id, page: &str) -> Vec<Id> {
    alignment(d, trip, "map", page)
        .map(|a| a.anchors)
        .unwrap_or_default()
        .iter()
        .filter_map(|a| match a.target {
            Target::Station { id } => Some(id),
            Target::Point { .. } => None,
        })
        .collect()
}

/// Matches the way every CaveCAD before this kept them: one value on the trip.
fn old_way(d: &mut Document, trip: Id, page: &str, spots: &[(f64, Id)]) {
    let mut map = d.entity(trip).unwrap().map(Field::TripScanAlign);
    let text = spots.iter().fold("rubber".to_string(), |t, (px, st)| {
        format!("{t};{px},5,{st},{px}:1")
    });
    map.insert(format!("map|{page}"), text);
    d.edit(vec![Action::Set {
        id: trip,
        field: Field::TripScanAlign,
        value: Value::Map(map),
    }])
    .unwrap();
}

#[test]
fn different_pages_of_one_trip_at_once_are_both_kept() {
    for backwards in [false, true] {
        let (mut a, mut b, t, s) = pair();
        matched(&mut a, t[0], "p1.png", 1.0, s[0]);
        matched(&mut b, t[0], "p2.png", 2.0, s[1]);
        swap(&mut a, &mut b, backwards);
        assert_eq!(a, b);
        for d in [&a, &b] {
            assert_eq!(stations_on(d, t[0], "p1.png"), [s[0]]);
            assert_eq!(stations_on(d, t[0], "p2.png"), [s[1]]);
        }
    }
}

#[test]
fn different_stations_on_one_sketch_at_once_are_both_kept() {
    let (mut a, mut b, t, s) = pair();
    matched(&mut a, t[0], "p.png", 1.0, s[0]);
    swap(&mut a, &mut b, false);
    matched(&mut a, t[0], "p.png", 2.0, s[1]);
    matched(&mut b, t[0], "p.png", 3.0, s[2]);
    swap(&mut a, &mut b, true);
    assert_eq!(a, b);
    let on = stations_on(&a, t[0], "p.png");
    assert_eq!(on.len(), 3);
    assert_eq!(on, stations_on(&b, t[0], "p.png"), "in the same order");
}

#[test]
fn a_look_a_fit_and_a_match_at_once_are_all_kept() {
    let (mut a, mut b, t, s) = pair();
    matched(&mut a, t[0], "p.png", 1.0, s[0]);
    matched(&mut a, t[0], "q.png", 1.0, s[0]);
    swap(&mut a, &mut b, false);
    let clean = Look {
        clean: true,
        ..Look::default()
    };
    let e = set_look(&a, t[0], "map", "p.png", clean).unwrap();
    a.edit(e).unwrap();
    let e = set_look(&b, t[0], "map", "q.png", clean).unwrap();
    b.edit(e).unwrap();
    let e = set_mode(&a, t[0], "map", "p.png", FitMode::Rubber).unwrap();
    a.edit(e).unwrap();
    matched(&mut b, t[0], "p.png", 2.0, s[1]);
    swap(&mut a, &mut b, false);
    assert_eq!(a, b);
    assert_eq!(look(&a, t[0], "map", "p.png"), clean);
    assert_eq!(look(&a, t[0], "map", "q.png"), clean);
    let al = alignment(&a, t[0], "map", "p.png").unwrap();
    assert_eq!((al.mode, al.anchors.len()), (FitMode::Rubber, 2));
}

#[test]
fn undo_takes_back_only_your_own_match() {
    let (mut a, mut b, t, s) = pair();
    let mut h = History::new();
    let target = Target::Station { id: s[0] };
    let acts = add_anchor(&a, t[0], "map", "p.png", 1.0, 1.0, target, None).unwrap();
    h.record(&a.edit(acts).unwrap());
    swap(&mut a, &mut b, false);
    matched(&mut b, t[0], "p.png", 2.0, s[1]);
    matched(&mut b, t[0], "q.png", 2.0, s[2]);
    swap(&mut a, &mut b, false);
    h.undo(&mut a).unwrap();
    swap(&mut a, &mut b, false);
    assert_eq!(a, b);
    assert_eq!(stations_on(&a, t[0], "p.png"), [s[1]]);
    assert_eq!(stations_on(&a, t[0], "q.png"), [s[2]]);
    h.redo(&mut a).unwrap();
    assert_eq!(stations_on(&a, t[0], "p.png").len(), 2);
}

#[test]
fn matches_made_before_this_still_read_and_can_be_added_to_and_taken_off() {
    let (mut a, mut b, t, s) = pair();
    old_way(&mut a, t[0], "p.png", &[(1.0, s[0]), (2.0, s[1])]);
    swap(&mut a, &mut b, false);
    let mut h = History::new();
    // one takes a match off while the other adds one
    let acts = remove_anchor(&a, t[0], "map", "p.png", 0).unwrap();
    h.record(&a.edit(acts).unwrap());
    matched(&mut b, t[0], "p.png", 3.0, s[2]);
    swap(&mut a, &mut b, true);
    assert_eq!(a, b);
    assert_eq!(stations_on(&a, t[0], "p.png"), [s[1], s[2]]);
    let al = alignment(&a, t[0], "map", "p.png").unwrap();
    assert_eq!(al.mode, FitMode::Rubber, "the old fit stays");
    h.undo(&mut a).unwrap();
    assert_eq!(stations_on(&a, t[0], "p.png"), [s[0], s[1], s[2]]);
}

#[test]
fn an_older_app_placing_a_page_at_the_same_time_takes_nothing_away() {
    let (mut new, mut old, t, s) = pair();
    old_way(&mut old, t[0], "was.png", &[(1.0, s[0])]);
    swap(&mut new, &mut old, false);
    matched(&mut new, t[0], "mine.png", 1.0, s[1]);
    matched(&mut new, t[0], "was.png", 2.0, s[2]);
    old_way(&mut old, t[0], "theirs.png", &[(4.0, s[3])]);
    swap(&mut new, &mut old, false);
    assert_eq!(new, old);
    assert_eq!(stations_on(&new, t[0], "mine.png"), [s[1]]);
    assert_eq!(stations_on(&new, t[0], "theirs.png"), [s[3]]);
    assert_eq!(stations_on(&new, t[0], "was.png"), [s[0], s[2]]);
}

#[test]
fn only_kinds_and_fields_older_apps_know_are_written() {
    let (mut a, _, t, s) = pair();
    matched(&mut a, t[0], "p.png", 1.0, s[0]);
    let e = set_mode(&a, t[0], "map", "p.png", FitMode::Rigid).unwrap();
    a.edit(e).unwrap();
    for Op { action, .. } in a.take_outbox() {
        match action {
            Action::Create { kind, .. } | Action::Remove { kind, .. } => {
                assert_eq!(kind, Kind::ScanTrim);
            }
            Action::Set { field, .. } => assert!(
                matches!(
                    field,
                    Field::ScanTrimTrip
                        | Field::ScanTrimView
                        | Field::ScanTrimPath
                        | Field::ScanTrimOutline
                        | Field::TripScans
                ),
                "{field:?}"
            ),
        }
    }
}

#[test]
fn a_page_with_every_match_taken_off_is_no_longer_kept() {
    let (mut a, _, t, s) = pair();
    old_way(&mut a, t[0], "old.png", &[(1.0, s[0])]);
    matched(&mut a, t[0], "new.png", 1.0, s[0]);
    for p in ["old.png", "new.png"] {
        assert_eq!(holder(&a, p), Some(t[0]));
        assert!(!page_trips(&a, p).is_empty());
        let e = remove_anchor(&a, t[0], "map", p, 0).unwrap();
        a.edit(e).unwrap();
        assert_eq!(alignment(&a, t[0], "map", p), None);
        assert_eq!(holder(&a, p), None, "{p}");
        assert!(page_trips(&a, p).is_empty());
        // and matching the same spot again works
        matched(&mut a, t[0], p, 1.0, s[0]);
        assert_eq!(stations_on(&a, t[0], p), [s[0]]);
        assert!(kept_pages(&a).contains(&p.to_string()));
    }
}

#[test]
fn unlinking_a_page_and_handing_a_trip_on_carry_both_ways_of_keeping_matches() {
    let (mut a, _, t, s) = pair();
    old_way(&mut a, t[0], "p.png", &[(1.0, s[0])]);
    matched(&mut a, t[0], "p.png", 2.0, s[1]);
    let e = set_mode(&a, t[0], "map", "p.png", FitMode::Rigid).unwrap();
    a.edit(e).unwrap();
    let was = alignment(&a, t[0], "map", "p.png");
    let e = hand_on(&a, t[0], t[1]);
    a.edit(e).unwrap();
    assert_eq!(alignment(&a, t[1], "map", "p.png"), was);
    let e = link(&a, t[1], "p.png").unwrap();
    if !e.is_empty() {
        a.edit(e).unwrap();
    }
    let e = unlink(&a, t[1], "p.png").unwrap();
    a.edit(e).unwrap();
    assert_eq!(alignment(&a, t[1], "map", "p.png"), None);
    assert!(!kept_pages(&a).contains(&"p.png".to_string()) || holder(&a, "p.png") == Some(t[0]));
}

#[test]
fn a_restore_brings_matches_back() {
    let (mut a, _, t, s) = pair();
    matched(&mut a, t[0], "p.png", 1.0, s[0]);
    let then = a.clone();
    let e = remove_anchor(&a, t[0], "map", "p.png", 0).unwrap();
    a.edit(e).unwrap();
    matched(&mut a, t[0], "q.png", 1.0, s[0]);
    let e = a.actions_to_reach(&then);
    a.edit(e).unwrap();
    assert_eq!(stations_on(&a, t[0], "p.png"), [s[0]]);
    assert_eq!(alignment(&a, t[0], "map", "q.png"), None);
}

/// Three copies, random edits by two of them, delivered shuffled and with repeats: all read the same, and every match
/// added and not taken off is there.
#[test]
fn any_order_of_edits_ends_the_same_and_loses_nothing() {
    let (base, t, s) = cave();
    let mut seed = 7u64;
    let mut rnd = |n: usize| {
        seed = seed
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        (seed >> 33) as usize % n
    };
    for _ in 0..60 {
        let mut d = [copy(&base, 21), copy(&base, 22), copy(&base, 23)];
        old_way(&mut d[0], t[0], "0.png", &[(900.0, s[5]), (901.0, s[6])]);
        let first = d[0].take_outbox();
        for op in &first {
            d[1].apply(op).unwrap();
        }
        let mut added = Vec::new();
        for i in 0..14 {
            let (who, page) = (rnd(2), format!("{}.png", rnd(3)));
            if rnd(5) == 0 {
                let e = set_mode(&d[who], t[0], "map", &page, FitMode::Rigid).unwrap();
                if !e.is_empty() {
                    d[who].edit(e).unwrap();
                }
            } else {
                let st = s[rnd(8)];
                matched(&mut d[who], t[0], &page, i as f64, st);
                added.push((page, i as f64));
            }
        }
        let (a, b) = (d[0].take_outbox(), d[1].take_outbox());
        for op in &b {
            d[0].apply(op).unwrap();
        }
        for op in a.iter().rev() {
            d[1].apply(op).unwrap();
        }
        let mut all: Vec<Op> = [first, a, b].concat();
        let again: Vec<Op> = all.iter().step_by(3).cloned().collect();
        all.extend(again);
        for i in (1..all.len()).rev() {
            all.swap(i, rnd(i + 1));
        }
        for op in &all {
            d[2].apply(op).unwrap();
        }
        for p in ["0.png", "1.png", "2.png"] {
            let one: Option<Alignment> = alignment(&d[0], t[0], "map", p);
            assert_eq!(one, alignment(&d[1], t[0], "map", p));
            assert_eq!(one, alignment(&d[2], t[0], "map", p));
            let has: Vec<Anchor> = one.map(|x| x.anchors).unwrap_or_default();
            for (_, px) in added.iter().filter(|x| x.0 == p) {
                assert!(has.iter().any(|x| x.px == *px), "{p} {px} was lost");
            }
        }
        assert_eq!(stations_on(&d[2], t[0], "0.png")[..2], [s[5], s[6]]);
        assert!(placements(&d[2], "map", &Default::default()).is_empty());
    }
}

#[test]
fn matches_fits_and_looks_survive_a_saved_file() {
    let (mut a, _, t, s) = pair();
    matched(&mut a, t[0], "p.png", 1.5, s[0]);
    matched(&mut a, t[0], "p.png", 2.0, s[1]);
    let e = set_mode(&a, t[0], "map", "p.png", FitMode::Rubber).unwrap();
    a.edit(e).unwrap();
    let text = cave_dxf::export(&a, &cave_dxf::ExportOptions::default());
    let back = cave_dxf::import(&text, ActorId(2))
        .unwrap()
        .document
        .unwrap();
    let mut was = alignment(&a, t[0], "map", "p.png").unwrap();
    let mut now = alignment(&back, t[0], "map", "p.png").unwrap();
    for al in [&mut was, &mut now] {
        al.anchors.sort_by(|x, y| x.px.total_cmp(&y.px));
    }
    assert_eq!(now, was);
}

#[test]
fn handing_a_trip_on_leaves_no_record_behind_and_makes_none_twice() {
    let (mut a, _, t, s) = pair();
    matched(&mut a, t[0], "p.png", 1.0, s[0]);
    matched(&mut a, t[0], "p.png", 2.0, s[1]);
    let e = set_mode(&a, t[0], "map", "p.png", FitMode::Rigid).unwrap();
    a.edit(e).unwrap();
    let was = alignment(&a, t[0], "map", "p.png");
    let count = a.ids_of(Kind::ScanTrim).len();
    let mut h = History::new();
    let e = hand_on(&a, t[0], t[1]);
    h.record(&a.edit(e).unwrap());
    let all = a.ids_of(Kind::ScanTrim);
    assert_eq!(all.len(), count);
    for id in all {
        let e = a.entity(id).unwrap();
        assert_eq!(e.reference(Field::ScanTrimTrip), Some(t[1]));
    }
    h.undo(&mut a).unwrap();
    assert_eq!(alignment(&a, t[0], "map", "p.png"), was);
    assert_eq!(alignment(&a, t[1], "map", "p.png"), None);
}
