//! Trips with teams, start stations and station prefixes on the notebook page, and several teams surveying from one
//! tie-in on their own phones, synced into one cave in every order.

use cave_doc::{Action, ActorId, Document, Field, Issue, Kind, validate};
use cave_id::{Id, SeqIds};
use cave_notebook::{
    add_shot, new_cave, new_trip, page, remove_trip, stations_in_use, suggest_next_prefixed, trips,
};

fn commit(doc: &mut Document, actions: Vec<Action>) {
    doc.edit(actions).unwrap();
}

fn station(doc: &Document, label: &str) -> Id {
    doc.ids_of(Kind::Station)
        .into_iter()
        .find(|id| {
            doc.entity(*id)
                .is_some_and(|e| e.text(Field::StationLabel) == label)
        })
        .unwrap()
}

/// A trip planned on the desktop: a name, a station prefix and the station it starts from.
fn plan_trip(doc: &mut Document, ids: &mut SeqIds, name: &str, prefix: &str, from: &str) -> Id {
    let (t, a) = new_trip(doc, ids, name).unwrap();
    commit(doc, a);
    let a = cave_team::set_prefix(doc, t, prefix).unwrap();
    commit(doc, a);
    let s = station(doc, from);
    let a = cave_team::set_start(doc, t, Some(s)).unwrap();
    commit(doc, a);
    t
}

/// Surveys a leg from `from` to the next name the trip's prefix gives; returns that name.
fn survey_on(doc: &mut Document, ids: &mut SeqIds, trip: Id, from: &str) -> String {
    let prefix = page(doc, trip).unwrap().prefix;
    let to = suggest_next_prefixed(from, &prefix, &stations_in_use(doc));
    let (_, a) = add_shot(doc, ids, trip, from, &to, false).unwrap();
    commit(doc, a);
    to
}

fn add(doc: &mut Document, trip: Id, name: &str) {
    let a = cave_team::add_member(doc, trip, name).unwrap();
    commit(doc, a);
}

#[test]
fn the_page_shows_the_prefix_the_start_and_the_team() {
    let mut ids = SeqIds::new(31);
    let mut doc = new_cave(ActorId(1), &mut ids, "T", "Trip 1", "m").unwrap();
    let t = trips(&doc)[0].id;
    let (_, a) = add_shot(&doc, &mut ids, t, "A1", "A2", false).unwrap();
    commit(&mut doc, a);
    let a1 = station(&doc, "A1");
    let a = cave_team::set_prefix(&doc, t, "B").unwrap();
    commit(&mut doc, a);
    let a = cave_team::set_start(&doc, t, Some(a1)).unwrap();
    commit(&mut doc, a);
    add(&mut doc, t, "Ana Ruiz");
    let p = page(&doc, t).unwrap();
    assert_eq!(
        (
            p.prefix.as_str(),
            p.start,
            p.start_label.as_str(),
            p.team.as_str()
        ),
        ("B", Some(a1), "A1", "Ana Ruiz")
    );
}

#[test]
fn a_new_trip_starts_with_an_empty_team() {
    // Nathan, 2026-12-11: the Team field of a new trip starts empty; nothing is copied from the trip before it
    let mut ids = SeqIds::new(51);
    let mut doc = new_cave(ActorId(1), &mut ids, "T", "Trip 1", "m").unwrap();
    let t1 = trips(&doc)[0].id;
    add(&mut doc, t1, "Ana Ruiz");
    let (t2, a) = new_trip(&doc, &mut ids, "Trip 2").unwrap();
    commit(&mut doc, a);
    assert_eq!(page(&doc, t2).unwrap().team, "");
    assert!(cave_team::team(&doc, t2).is_empty());
    assert_eq!(page(&doc, t2).unwrap().prefix, "", "nor the prefix");
}

#[test]
fn removing_a_trip_takes_its_team_and_keeps_the_cavers() {
    let mut ids = SeqIds::new(41);
    let mut doc = new_cave(ActorId(1), &mut ids, "T", "Trip 1", "m").unwrap();
    let (t2, a) = new_trip(&doc, &mut ids, "Trip 2").unwrap();
    commit(&mut doc, a);
    add(&mut doc, t2, "Ana Ruiz");
    let a = remove_trip(&doc, t2).unwrap();
    commit(&mut doc, a);
    assert!(doc.ids_of(Kind::TripMember).is_empty());
    assert_eq!(doc.ids_of(Kind::Caver).len(), 1);
    assert!(
        !validate(&doc)
            .iter()
            .any(|i| matches!(i, Issue::DanglingReference { .. }))
    );
}

#[test]
fn removing_a_trip_takes_every_place_on_it_even_one_under_a_merged_away_caver() {
    let mut ids = SeqIds::new(43);
    let mut doc = new_cave(ActorId(1), &mut ids, "T", "Trip 1", "m").unwrap();
    let (t2, a) = new_trip(&doc, &mut ids, "Trip 2").unwrap();
    commit(&mut doc, a);
    add(&mut doc, t2, "Ana Ruiz");
    add(&mut doc, t2, "Ana Ruis");
    // the typo was merged into Ana Ruiz on another device before this place reached it: two places, one person
    let (typo, ana) = (
        cave_team::caver_id("Ana Ruis").unwrap(),
        cave_team::caver_id("Ana Ruiz").unwrap(),
    );
    commit(
        &mut doc,
        vec![Action::Set {
            id: typo,
            field: Field::CaverMergedInto,
            value: cave_doc::Value::Ref(Some(ana)),
        }],
    );
    assert_eq!(cave_team::members(&doc, t2).len(), 1);
    assert_eq!(doc.ids_of(Kind::TripMember).len(), 2);
    let a = remove_trip(&doc, t2).unwrap();
    commit(&mut doc, a);
    assert!(doc.ids_of(Kind::TripMember).is_empty());
}

#[test]
fn removing_a_trip_clears_another_trips_start_at_its_stations() {
    let mut ids = SeqIds::new(47);
    let mut doc = new_cave(ActorId(1), &mut ids, "T", "Trip 1", "m").unwrap();
    let t1 = trips(&doc)[0].id;
    let (_, a) = add_shot(&doc, &mut ids, t1, "A1", "A2", false).unwrap();
    commit(&mut doc, a);
    let t2 = plan_trip(&mut doc, &mut ids, "Team B", "B", "A2");
    let b1 = survey_on(&mut doc, &mut ids, t2, "A2");
    let t3 = plan_trip(&mut doc, &mut ids, "Team C", "C", &b1);
    let a = remove_trip(&doc, t2).unwrap();
    commit(&mut doc, a);
    let p = page(&doc, t3).unwrap();
    assert_eq!((p.start, p.start_label.as_str()), (None, ""));
    assert!(
        !validate(&doc)
            .iter()
            .any(|i| matches!(i, Issue::DanglingReference { .. }))
    );
    // a start removed on another device (no clearing set reached here) reads as no start, too
    let t4 = plan_trip(&mut doc, &mut ids, "Team D", "D", "A2");
    let a2 = station(&doc, "A2");
    commit(
        &mut doc,
        vec![Action::Remove {
            id: a2,
            kind: Kind::Station,
        }],
    );
    assert_eq!(page(&doc, t4).unwrap().start, None);
}

#[test]
fn two_teams_from_one_tie_in_never_share_a_name_and_merge_in_any_order() {
    let mut ids = SeqIds::new(21);
    let mut desk = new_cave(ActorId(1), &mut ids, "Pitfall", "Trip 1", "m").unwrap();
    let t1 = trips(&desk)[0].id;
    let (_, a) = add_shot(&desk, &mut ids, t1, "A1", "A2", false).unwrap();
    commit(&mut desk, a);
    // the desktop plans both teams' trips before they go: both from A2, prefixes B and C
    let tb = plan_trip(&mut desk, &mut ids, "Team B", "B", "A2");
    let tc = plan_trip(&mut desk, &mut ids, "Team C", "C", "A2");
    desk.take_outbox();
    let base = desk.clone();

    // each team's phone gets the cave (a sync), surveys offline from A2 and writes its team
    let mut phone_b = base.clone();
    phone_b.set_actor(ActorId(2));
    let mut ids_b = SeqIds::new(2002);
    let mut at = "A2".to_string();
    for _ in 0..2 {
        at = survey_on(&mut phone_b, &mut ids_b, tb, &at);
    }
    add(&mut phone_b, tb, "Dana Lee");
    add(&mut phone_b, tb, "Ana Ruiz");

    let mut phone_c = base.clone();
    phone_c.set_actor(ActorId(3));
    let mut ids_c = SeqIds::new(3003);
    let mut at = "A2".to_string();
    for _ in 0..2 {
        at = survey_on(&mut phone_c, &mut ids_c, tc, &at);
    }
    add(&mut phone_c, tc, "ana ruiz");
    add(&mut phone_c, tc, "Eli Park");

    // the desktop carries on meanwhile
    add(&mut desk, t1, "Nathan Schonegg");

    let sends = [
        desk.take_outbox(),
        phone_b.take_outbox(),
        phone_c.take_outbox(),
    ];
    let orders = [
        [0, 1, 2],
        [0, 2, 1],
        [1, 0, 2],
        [1, 2, 0],
        [2, 0, 1],
        [2, 1, 0],
    ];
    let mut results = Vec::new();
    for order in orders {
        let mut d = base.clone();
        for i in order {
            for op in &sends[i] {
                d.apply(op).unwrap();
            }
        }
        // a sync file brought in twice changes nothing
        for op in &sends[order[0]] {
            d.apply(op).unwrap();
        }
        results.push(d);
    }
    assert!(
        results.iter().all(|d| *d == results[0]),
        "every order gives the same cave"
    );
    let d = &results[0];
    let names = stations_in_use(d);
    for n in ["A1", "A2", "B1", "B2", "C1", "C2"] {
        assert!(names.contains(n), "{n} is in the cave");
    }
    assert!(
        !validate(d)
            .iter()
            .any(|i| matches!(i, Issue::DuplicateLabel { .. }))
    );
    let team_b: Vec<String> = cave_team::team(d, tb).into_iter().map(|m| m.name).collect();
    assert_eq!(team_b, ["Dana Lee", "Ana Ruiz"]);
    let anas = d
        .ids_of(Kind::Caver)
        .into_iter()
        .filter(|id| {
            cave_team::name_key(&d.entity(*id).unwrap().text(Field::CaverName)) == "anaruiz"
        })
        .count();
    assert_eq!(anas, 1, "Ana typed on both phones is one caver");
}
