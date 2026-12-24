//! Teams merge like every other edit: the same person typed on two devices is one caver with one place on the trip,
//! different people added on different devices are all kept, and Merge gives the same cave whatever order the edits
//! arrive in, including a place given on another device to a caver merged away meanwhile, and two cavers merged into
//! each other.

use cave_doc::{Action, ActorId, Document, Field, Kind, Value};
use cave_id::Id;
use cave_team::{
    add_member, caver_id, contributors, merge, note_by, photo_by, resolve, set_draws, set_note_by,
    set_photo_by, set_role, team,
};

/// A cave with two dated trips, its outbox empty (so each device's outbox is only its own edits).
fn cave() -> (Document, Vec<Id>) {
    let mut d = Document::new(ActorId(1));
    let trips: Vec<Id> = (0..2)
        .map(|i| Id::from_name(&format!("test-trip-{i}")))
        .collect();
    for (i, &t) in trips.iter().enumerate() {
        d.edit(vec![
            Action::Create {
                id: t,
                kind: Kind::Trip,
            },
            Action::Set {
                id: t,
                field: Field::TripName,
                value: Value::Text(format!("Trip {}", i + 1)),
            },
            Action::Set {
                id: t,
                field: Field::TripDate,
                value: Value::Text(format!("2026-0{}-01", i + 1)),
            },
        ])
        .unwrap();
    }
    d.take_outbox();
    (d, trips)
}

fn device(base: &Document, actor: u64) -> Document {
    let mut d = base.clone();
    d.set_actor(ActorId(actor));
    d
}

fn run(d: &mut Document, f: impl FnOnce(&Document) -> Result<Vec<Action>, cave_team::TeamError>) {
    let actions = f(d).unwrap();
    d.edit(actions).unwrap();
}

fn exchange(a: &mut Document, b: &mut Document) {
    let (to_b, to_a) = (a.take_outbox(), b.take_outbox());
    for op in &to_b {
        b.apply(op).unwrap();
    }
    for op in &to_a {
        a.apply(op).unwrap();
    }
}

#[test]
fn the_same_caver_typed_on_two_devices_is_one_caver_and_one_place() {
    let (base, trips) = cave();
    let (mut a, mut b) = (device(&base, 2), device(&base, 3));
    run(&mut a, |d| add_member(d, trips[0], "Ana Ruiz"));
    run(&mut b, |d| add_member(d, trips[0], "ana  ruiz"));
    exchange(&mut a, &mut b);
    assert_eq!(a, b);
    assert_eq!(a.ids_of(Kind::Caver), vec![caver_id("Ana Ruiz").unwrap()]);
    assert_eq!(a.ids_of(Kind::TripMember).len(), 1);
    assert_eq!(team(&a, trips[0]).len(), 1);
}

#[test]
fn different_people_added_on_two_devices_are_both_kept() {
    let (base, trips) = cave();
    let (mut a, mut b) = (device(&base, 2), device(&base, 3));
    run(&mut a, |d| add_member(d, trips[0], "Ana Ruiz"));
    run(&mut b, |d| add_member(d, trips[0], "Ben Ott"));
    exchange(&mut a, &mut b);
    assert_eq!(a, b);
    let mut names: Vec<String> = team(&a, trips[0]).into_iter().map(|m| m.name).collect();
    names.sort();
    assert_eq!(names, ["Ana Ruiz", "Ben Ott"]);
}

#[test]
fn merge_and_an_add_elsewhere_give_one_cave_in_either_order() {
    let (mut base, trips) = cave();
    run(&mut base, |d| add_member(d, trips[0], "Ana Ruis"));
    run(&mut base, |d| add_member(d, trips[1], "Ana Ruiz"));
    let (typo, ana) = (caver_id("Ana Ruis").unwrap(), caver_id("Ana Ruiz").unwrap());
    run(&mut base, |d| set_role(d, trips[0], typo, "book"));
    base.take_outbox();
    let (mut a, mut b) = (device(&base, 2), device(&base, 3));
    run(&mut a, |d| merge(d, typo, ana));
    run(&mut b, |d| add_member(d, trips[1], "Ben Ott"));
    let (sa, sb) = (a.take_outbox(), b.take_outbox());
    let mut ab = base.clone();
    for op in sa.iter().chain(&sb) {
        ab.apply(op).unwrap();
    }
    let mut ba = base.clone();
    for op in sb.iter().chain(&sa) {
        ba.apply(op).unwrap();
    }
    assert_eq!(ab, ba);
    assert_eq!(resolve(&ab, typo), ana, "the misspelt caver stands for Ana");
    let rows = contributors(&ab, &[]);
    assert!(
        !rows.iter().any(|r| r.id == Some(typo)),
        "and is not listed"
    );
    assert_eq!(rows.iter().find(|r| r.id == Some(ana)).unwrap().trips, 2);
    assert_eq!(
        team(&ab, trips[0])[0].role,
        "book",
        "the role moved with the place"
    );
    assert!(team(&ab, trips[1]).iter().any(|m| m.name == "Ben Ott"));
}

#[test]
fn the_same_merge_on_two_devices_makes_one_place_per_trip() {
    let (mut base, trips) = cave();
    run(&mut base, |d| add_member(d, trips[0], "Ana Ruis"));
    run(&mut base, |d| add_member(d, trips[1], "Ana Ruiz"));
    base.take_outbox();
    let (typo, ana) = (caver_id("Ana Ruis").unwrap(), caver_id("Ana Ruiz").unwrap());
    let (mut a, mut b) = (device(&base, 2), device(&base, 3));
    run(&mut a, |d| merge(d, typo, ana));
    run(&mut b, |d| merge(d, typo, ana));
    exchange(&mut a, &mut b);
    assert_eq!(a, b);
    assert_eq!(a.ids_of(Kind::TripMember).len(), 2);
    let listed: Vec<Option<Id>> = contributors(&a, &[]).into_iter().map(|r| r.id).collect();
    assert_eq!(listed, vec![Some(ana)]);
}

#[test]
fn a_place_given_to_a_merged_away_caver_before_the_sync_shows_under_the_survivor() {
    let (mut base, trips) = cave();
    run(&mut base, |d| add_member(d, trips[0], "Ana Ruis"));
    run(&mut base, |d| add_member(d, trips[1], "Ana Ruiz"));
    base.take_outbox();
    let (typo, ana) = (caver_id("Ana Ruis").unwrap(), caver_id("Ana Ruiz").unwrap());
    let (mut a, mut b) = (device(&base, 2), device(&base, 3));
    run(&mut a, |d| merge(d, typo, ana));
    // the other phone has not seen the merge: it puts the misspelt name on trip 2 too, as the book
    run(&mut b, |d| add_member(d, trips[1], "Ana Ruis"));
    run(&mut b, |d| set_role(d, trips[1], typo, "book"));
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
    let place = team(&ab, trips[1]);
    assert_eq!(place.len(), 1, "one place for Ana on trip 2, not two");
    assert_eq!(
        (
            place[0].caver,
            place[0].name.as_str(),
            place[0].role.as_str()
        ),
        (ana, "Ana Ruiz", "book")
    );
    let rows = contributors(&ab, &[]);
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].trips, 2);
    assert!(cave_doc::validate(&ab).is_empty(), "nothing points nowhere");
}

#[test]
fn who_took_a_photo_converges_and_follows_a_merge_made_meanwhile() {
    let (mut base, trips) = cave();
    run(&mut base, |d| add_member(d, trips[0], "Ana Ruis"));
    run(&mut base, |d| add_member(d, trips[0], "Ana Ruiz"));
    run(&mut base, |d| add_member(d, trips[0], "Ben Ott"));
    let (p1, p2) = (Id::from_name("test-photo-1"), Id::from_name("test-photo-2"));
    base.edit(vec![
        Action::Create {
            id: p1,
            kind: Kind::Photo,
        },
        Action::Create {
            id: p2,
            kind: Kind::Photo,
        },
    ])
    .unwrap();
    base.take_outbox();
    let (typo, ana, ben) = (
        caver_id("Ana Ruis").unwrap(),
        caver_id("Ana Ruiz").unwrap(),
        caver_id("Ben Ott").unwrap(),
    );
    let (mut a, mut b) = (device(&base, 2), device(&base, 3));
    // the desktop merges the typo and credits photo 1 to Ben; the phone, offline, credits both photos to the typo
    run(&mut a, |d| merge(d, typo, ana));
    run(&mut a, |d| set_photo_by(d, &[p1], Some(ben)));
    run(&mut b, |d| set_photo_by(d, &[p1, p2], Some(typo)));
    let (sa, sb) = (a.take_outbox(), b.take_outbox());
    let mut ab = base.clone();
    for op in sa.iter().chain(&sb) {
        ab.apply(op).unwrap();
    }
    let mut ba = base.clone();
    for op in sb.iter().chain(&sa) {
        ba.apply(op).unwrap();
    }
    assert_eq!(ab, ba, "the same credits in either sync order");
    assert_eq!(
        photo_by(&ab, p2),
        Some(ana),
        "a credit to the merged-away name shows the survivor"
    );
    assert!(
        photo_by(&ab, p1) == Some(ben) || photo_by(&ab, p1) == Some(ana),
        "photo 1 has one credit, the later edit's"
    );
}

#[test]
fn two_cavers_merged_into_each_other_on_two_devices_agree_on_one() {
    let (mut base, trips) = cave();
    run(&mut base, |d| add_member(d, trips[0], "Ana Ruis"));
    run(&mut base, |d| add_member(d, trips[1], "Ana Ruiz"));
    base.take_outbox();
    let (typo, ana) = (caver_id("Ana Ruis").unwrap(), caver_id("Ana Ruiz").unwrap());
    let (mut a, mut b) = (device(&base, 2), device(&base, 3));
    run(&mut a, |d| merge(d, typo, ana));
    run(&mut b, |d| merge(d, ana, typo));
    exchange(&mut a, &mut b);
    assert_eq!(a, b);
    assert_eq!(resolve(&a, typo), resolve(&a, ana));
    let rows = contributors(&a, &[]);
    assert_eq!(rows.len(), 1, "one of the two stands for both");
    assert_eq!(rows[0].trips, 2);
}

#[test]
fn who_recorded_a_note_follows_a_merge_made_meanwhile_in_either_order() {
    let (mut base, trips) = cave();
    run(&mut base, |d| add_member(d, trips[0], "Ana Ruis"));
    run(&mut base, |d| add_member(d, trips[0], "Ana Ruiz"));
    let note = Id::from_name("test-note-1");
    base.edit(vec![Action::Create {
        id: note,
        kind: Kind::VoiceNote,
    }])
    .unwrap();
    base.take_outbox();
    let (typo, ana) = (caver_id("Ana Ruis").unwrap(), caver_id("Ana Ruiz").unwrap());
    let (mut a, mut b) = (device(&base, 2), device(&base, 3));
    run(&mut a, |d| merge(d, typo, ana));
    run(&mut b, |d| set_note_by(d, &[note], Some(typo)));
    let (sa, sb) = (a.take_outbox(), b.take_outbox());
    let mut ab = base.clone();
    for op in sa.iter().chain(&sb) {
        ab.apply(op).unwrap();
    }
    let mut ba = base.clone();
    for op in sb.iter().chain(&sa) {
        ba.apply(op).unwrap();
    }
    assert_eq!(ab, ba);
    assert_eq!(note_by(&ab, note), Some(ana));
}

#[test]
fn what_a_member_draws_converges_and_keeps_their_role() {
    let (base, trips) = cave();
    let mut base = device(&base, 1);
    run(&mut base, |d| add_member(d, trips[0], "Ana Ruiz"));
    run(&mut base, |d| {
        set_role(d, trips[0], caver_id("Ana Ruiz").unwrap(), "instruments")
    });
    base.take_outbox();
    let ana = caver_id("Ana Ruiz").unwrap();
    let (mut a, mut b) = (device(&base, 2), device(&base, 3));
    run(&mut a, |d| set_draws(d, trips[0], ana, "profile, plan"));
    run(&mut b, |d| set_draws(d, trips[0], ana, "section"));
    exchange(&mut a, &mut b);
    assert_eq!(a, b);
    let m = team(&a, trips[0])
        .into_iter()
        .find(|m| m.caver == ana)
        .unwrap();
    assert_eq!(m.role, "instruments");
    assert!(
        m.draws == "plan,profile" || m.draws == "section",
        "one device's draws win whole: {}",
        m.draws
    );
}

#[test]
fn draws_given_to_a_caver_merged_away_meanwhile_show_under_the_survivor() {
    let (mut base, trips) = cave();
    run(&mut base, |d| add_member(d, trips[0], "Ana Ruis"));
    run(&mut base, |d| add_member(d, trips[1], "Ana Ruiz"));
    base.take_outbox();
    let (typo, ana) = (caver_id("Ana Ruis").unwrap(), caver_id("Ana Ruiz").unwrap());
    let (mut a, mut b) = (device(&base, 2), device(&base, 3));
    run(&mut a, |d| merge(d, typo, ana));
    // the other phone has not seen the merge: it puts the misspelt name on trip 2 to draw sections
    run(&mut b, |d| add_member(d, trips[1], "Ana Ruis"));
    run(&mut b, |d| set_draws(d, trips[1], typo, "section"));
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
    let t = team(&ab, trips[1]);
    assert_eq!(t.len(), 1);
    assert_eq!((t[0].caver, t[0].draws.as_str()), (ana, "section"));
}
