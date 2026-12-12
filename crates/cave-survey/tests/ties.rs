//! Station ties (a cave brought into this one): each is a rigid leg of no length, so tied stations are one place, a
//! second tie closes a loop, and a tie never gives a station a bearing.

use cave_doc::{Action, ActorId, Document, Field, Kind, Value};
use cave_id::{Id, IdSource, SeqIds};
use cave_survey::{Params, adjust, effective_azimuth, extract, resolve};

struct Cave {
    doc: Document,
    ids: SeqIds,
    trip: Id,
    order: f64,
}

impl Cave {
    fn new() -> Self {
        let mut ids = SeqIds::new(9);
        let mut doc = Document::new(ActorId(1));
        let trip = ids.next_id();
        doc.edit(vec![Action::Create {
            id: trip,
            kind: Kind::Trip,
        }])
        .unwrap();
        Cave {
            doc,
            ids,
            trip,
            order: 0.0,
        }
    }

    fn station(&mut self, label: &str) -> Id {
        let id = self.ids.next_id();
        self.doc
            .edit(vec![
                Action::Create {
                    id,
                    kind: Kind::Station,
                },
                Action::Set {
                    id,
                    field: Field::StationLabel,
                    value: Value::Text(label.into()),
                },
            ])
            .unwrap();
        id
    }

    /// A shot; `az` of `None` is a plumbed pitch (bearing omitted).
    fn shot(&mut self, from: Id, to: Id, d: f64, az: Option<f64>, inc: f64) -> Id {
        self.order += 1.0;
        let id = self.ids.next_id();
        let n = |v| Value::Number(Some(v));
        let set = |field, value| Action::Set { id, field, value };
        let mut actions = vec![
            Action::Create {
                id,
                kind: Kind::Shot,
            },
            set(Field::ShotTrip, Value::Ref(Some(self.trip))),
            set(Field::ShotFrom, Value::Ref(Some(from))),
            set(Field::ShotTo, Value::Ref(Some(to))),
            set(Field::ShotDistance, n(d)),
            set(Field::ShotInclination, n(inc)),
            set(Field::ShotOrder, n(self.order)),
        ];
        match az {
            Some(a) => actions.push(set(Field::ShotAzimuth, n(a))),
            None => actions.push(set(Field::ShotAzimuthOmitted, Value::Flag(true))),
        }
        self.doc.edit(actions).unwrap();
        id
    }

    /// Ties their station `theirs` to your station `yours`.
    fn tie(&mut self, theirs: Id, yours: Id) -> Id {
        let id = self.ids.next_id();
        self.doc
            .edit(vec![
                Action::Create {
                    id,
                    kind: Kind::StationTie,
                },
                Action::Set {
                    id,
                    field: Field::TieStation,
                    value: Value::Ref(Some(theirs)),
                },
                Action::Set {
                    id,
                    field: Field::TieTo,
                    value: Value::Ref(Some(yours)),
                },
            ])
            .unwrap();
        id
    }
}

#[test]
fn a_tie_puts_two_stations_in_one_place() {
    // Yours: Y1 -> Y2 10 m north. Theirs: T1 -> T2 10 m east. Tie T1 = Y1.
    let mut c = Cave::new();
    let (y1, y2, t1, t2) = (
        c.station("Y1"),
        c.station("Y2"),
        c.station("T1"),
        c.station("T2"),
    );
    c.shot(y1, y2, 10.0, Some(0.0), 0.0);
    c.shot(t1, t2, 10.0, Some(90.0), 0.0);
    let tie = c.tie(t1, y1);
    let ex = extract(&c.doc);
    let leg = ex.legs.iter().find(|l| l.shot == tie).expect("a tie leg");
    assert!(leg.distance == 0.0 && leg.no_adjust && leg.azimuth_omitted);
    assert!(ex.ties.contains(&tie));
    let r = resolve(&ex.legs, &ex.fixed);
    let adj = adjust(&ex.legs, &r, &Params::default());
    let d = adj.stations[&t1].minus(adj.stations[&y1]);
    assert!(d.norm() < 1e-9);
    // Their survey hangs off the tie: T2 is 10 m east of Y1.
    let t2p = adj.stations[&t2].minus(adj.stations[&y1]);
    assert!((t2p.x - 10.0).abs() < 1e-9 && t2p.y.abs() < 1e-9);
    assert_eq!(r.anchors.len(), 1, "one network, one anchor");
}

#[test]
fn a_second_tie_closes_a_loop() {
    // Yours: Y1 -> Y2 10 m north. Theirs: T1 -> T2 10 m north, T2 -> T3 0.4 m east. Ties T1 = Y1, T3 = Y2.
    let mut c = Cave::new();
    let (y1, y2, t1, t2, t3) = (
        c.station("Y1"),
        c.station("Y2"),
        c.station("T1"),
        c.station("T2"),
        c.station("T3"),
    );
    c.shot(y1, y2, 10.0, Some(0.0), 0.0);
    c.shot(t1, t2, 10.0, Some(0.0), 0.0);
    c.shot(t2, t3, 0.4, Some(90.0), 0.0);
    c.tie(t1, y1);
    c.tie(t3, y2);
    let ex = extract(&c.doc);
    let r = resolve(&ex.legs, &ex.fixed);
    let loops: Vec<_> = r.loops().collect();
    assert_eq!(loops.len(), 1);
    assert_eq!(r.ties().count(), 0);
    let l = loops[0];
    assert!((l.distance - 0.4).abs() < 1e-6, "misfit {}", l.distance);
    for s in [y1, y2, t1, t3] {
        assert!(l.path.contains(&s), "the ring runs through the ties");
    }
    // The adjustment spreads it over the surveyed legs; the ties stay rigid.
    let adj = adjust(&ex.legs, &r, &Params::default());
    assert!(adj.adjusted);
    assert!(adj.stations[&t1].minus(adj.stations[&y1]).norm() < 1e-6);
    assert!(adj.stations[&t3].minus(adj.stations[&y2]).norm() < 1e-6);
}

#[test]
fn a_tie_to_a_missing_station_makes_no_leg() {
    let mut c = Cave::new();
    let (y1, y2, t1) = (c.station("Y1"), c.station("Y2"), c.station("T1"));
    c.shot(y1, y2, 10.0, Some(0.0), 0.0);
    let tie = c.tie(t1, y1);
    c.doc
        .edit(vec![Action::Remove {
            id: t1,
            kind: Kind::Station,
        }])
        .unwrap();
    let ex = extract(&c.doc);
    assert!(ex.legs.iter().all(|l| l.shot != tie));
    assert!(ex.ties.is_empty());
}

#[test]
fn a_tie_at_a_pitch_invents_no_bearing() {
    // Yours: a plumbed pitch P1 -> P2, 20 m straight down, no bearing. Theirs: T1, tied to the pitch foot,
    // with one shot T1 -> T2 down another plumbed drop.
    let mut c = Cave::new();
    let (p1, p2, t1, t2) = (
        c.station("P1"),
        c.station("P2"),
        c.station("T1"),
        c.station("T2"),
    );
    c.shot(p1, p2, 20.0, None, -90.0);
    c.shot(t1, t2, 5.0, None, -90.0);
    let tie = c.tie(t1, p2);
    let ex = extract(&c.doc);
    let leg = ex.legs.iter().find(|l| l.shot == tie).unwrap();
    assert!(leg.azimuth_omitted && leg.offset.norm() == 0.0);
    // The tie has no reading, so nothing that asks a leg's bearing can get one from it.
    assert!(!ex.readings.contains_key(&tie));
    for l in ex
        .legs
        .iter()
        .filter(|l| [p2, t1].contains(&l.from) || [p2, t1].contains(&l.to))
    {
        assert_eq!(ex.readings.get(&l.shot).and_then(effective_azimuth), None);
    }
    for s in [p2, t1] {
        assert_eq!(ex.lruds.get(&s).and_then(|l| l.azimuth), None);
    }
    let r = resolve(&ex.legs, &ex.fixed);
    let adj = adjust(&ex.legs, &r, &Params::default());
    let (a, b) = (adj.stations[&p1], adj.stations[&t2]);
    assert!(a.minus(b).horizontal() < 1e-9, "both drops stay plumb");
    assert!((a.z - b.z - 25.0).abs() < 1e-9);
}
