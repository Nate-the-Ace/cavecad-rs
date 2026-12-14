//! The property that makes merging and later co-editing safe: any order, same result.

use cave_doc::{Action, ActorId, Document, Field, Kind, Op, Value};
use cave_id::{Id, IdSource, SeqIds};

struct Rng(u64);
impl Rng {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }
    fn below(&mut self, n: usize) -> usize {
        (self.next() % n as u64) as usize
    }
}

/// Three editors make random edits on their own copies, then everything is exchanged.
fn random_ops(seed: u64) -> Vec<Op> {
    let mut rng = Rng(seed);
    let mut ids = SeqIds::new(7);
    let pool: Vec<Id> = (0..6).map(|_| ids.next_id()).collect();
    let mut all = Vec::new();
    for actor in 1..=3 {
        let mut d = Document::new(ActorId(actor));
        for _ in 0..25 {
            let id = pool[rng.below(pool.len())];
            let action = match rng.below(4) {
                0 => Action::Create {
                    id,
                    kind: Kind::Station,
                },
                1 => Action::Remove {
                    id,
                    kind: Kind::Station,
                },
                2 => Action::Set {
                    id,
                    field: Field::StationLabel,
                    value: Value::Text(format!("S{}", rng.below(5))),
                },
                _ => Action::Set {
                    id,
                    field: Field::StationFixedZ,
                    value: Value::Number(Some(rng.below(100) as f64)),
                },
            };
            all.extend(d.edit(vec![action]).unwrap().ops);
        }
    }
    all
}

fn shuffled(ops: &[Op], rng: &mut Rng) -> Vec<Op> {
    let mut v = ops.to_vec();
    for i in (1..v.len()).rev() {
        v.swap(i, rng.below(i + 1));
    }
    v
}

#[test]
fn any_order_gives_the_same_document() {
    for seed in 1..=40u64 {
        let ops = random_ops(seed);
        let mut rng = Rng(seed * 7919);
        let mut reference = Document::new(ActorId(99));
        for op in &ops {
            reference.apply(op).unwrap();
        }
        for _ in 0..10 {
            let mut d = Document::new(ActorId(98));
            for op in shuffled(&ops, &mut rng) {
                d.apply(&op).unwrap();
            }
            assert_eq!(d, reference, "seed {seed}");
        }
    }
}

#[test]
fn replaying_everything_twice_changes_nothing() {
    let ops = random_ops(5);
    let mut d = Document::new(ActorId(99));
    for op in &ops {
        d.apply(op).unwrap();
    }
    let once = d.clone();
    for op in &ops {
        d.apply(op).unwrap();
    }
    assert_eq!(d, once);
}

/// Three editors edit photos on their own copies: create, remove, caption, move to a station, set the trip, clear the
/// waiting label, set the heading. (Any id stands in for a trip: the document does not check what a Ref points at.)
fn random_photo_ops(seed: u64) -> Vec<Op> {
    let mut rng = Rng(seed);
    let mut ids = SeqIds::new(11);
    let photos: Vec<Id> = (0..4).map(|_| ids.next_id()).collect();
    let stations: Vec<Id> = (0..3).map(|_| ids.next_id()).collect();
    let mut all = Vec::new();
    for actor in 1..=3 {
        let mut d = Document::new(ActorId(actor));
        for _ in 0..25 {
            let id = photos[rng.below(photos.len())];
            let action = match rng.below(8) {
                0 => Action::Create {
                    id,
                    kind: Kind::Photo,
                },
                1 => Action::Remove {
                    id,
                    kind: Kind::Photo,
                },
                2 => Action::Set {
                    id,
                    field: Field::PhotoCaption,
                    value: Value::Text(format!("c{}", rng.below(5))),
                },
                3 => Action::Set {
                    id,
                    field: Field::PhotoStation,
                    value: Value::Ref(Some(stations[rng.below(stations.len())])),
                },
                4 => Action::Set {
                    id,
                    field: Field::PhotoTrip,
                    value: Value::Ref(Some(stations[rng.below(stations.len())])),
                },
                5 => Action::Set {
                    id,
                    field: Field::PhotoStationLabel,
                    value: Value::Text(String::new()),
                },
                6 => Action::Set {
                    id,
                    field: Field::PhotoSeconds,
                    value: Value::Number(Some((1 + rng.below(30)) as f64)),
                },
                _ => Action::Set {
                    id,
                    field: Field::PhotoHeading,
                    value: Value::Number(Some(rng.below(360) as f64)),
                },
            };
            all.extend(d.edit(vec![action]).unwrap().ops);
        }
    }
    all
}

#[test]
fn photo_edits_in_any_order_give_the_same_document() {
    for seed in 1..=40u64 {
        let ops = random_photo_ops(seed);
        let mut rng = Rng(seed * 104_729);
        let mut reference = Document::new(ActorId(99));
        for op in &ops {
            reference.apply(op).unwrap();
        }
        for _ in 0..10 {
            let mut d = Document::new(ActorId(98));
            for op in shuffled(&ops, &mut rng) {
                d.apply(&op).unwrap();
            }
            assert_eq!(d, reference, "seed {seed}");
        }
    }
    assert_eq!(Field::PhotoStation.kind(), Kind::Photo);
    assert_eq!(Field::PhotoStation.value_type(), cave_doc::ValueType::Ref);
    assert_eq!(Field::PhotoTrip.value_type(), cave_doc::ValueType::Ref);
    assert_eq!(
        Field::PhotoSeconds.value_type(),
        cave_doc::ValueType::Number
    );
}

/// Three editors save, relabel, move and remove clip measurements on their own copies.
fn random_measure_ops(seed: u64) -> Vec<Op> {
    let mut rng = Rng(seed);
    let mut ids = SeqIds::new(13);
    let measures: Vec<Id> = (0..4).map(|_| ids.next_id()).collect();
    let clip = ids.next_id();
    let mut all = Vec::new();
    for actor in 1..=3 {
        let mut d = Document::new(ActorId(actor));
        for _ in 0..25 {
            let id = measures[rng.below(measures.len())];
            let action = match rng.below(7) {
                0 => Action::Create {
                    id,
                    kind: Kind::ClipMeasure,
                },
                1 => Action::Remove {
                    id,
                    kind: Kind::ClipMeasure,
                },
                2 => Action::Set {
                    id,
                    field: Field::MeasureLabel,
                    value: Value::Text(format!("m{}", rng.below(5))),
                },
                3 => Action::Set {
                    id,
                    field: Field::MeasurePhoto,
                    value: Value::Ref(Some(clip)),
                },
                4 => Action::Set {
                    id,
                    field: Field::MeasureAt,
                    value: Value::Number(Some(rng.below(30) as f64)),
                },
                5 => Action::Set {
                    id,
                    field: Field::MeasureB,
                    value: Value::Point(None),
                },
                _ => Action::Set {
                    id,
                    field: Field::MeasureA,
                    value: Value::Point(Some(cave_geom::Point::new(
                        rng.below(960) as f64,
                        rng.below(720) as f64,
                    ))),
                },
            };
            all.extend(d.edit(vec![action]).unwrap().ops);
        }
    }
    all
}

#[test]
fn measure_edits_in_any_order_give_the_same_document() {
    for seed in 1..=40u64 {
        let ops = random_measure_ops(seed);
        let mut rng = Rng(seed * 15_485_863);
        let mut reference = Document::new(ActorId(99));
        for op in &ops {
            reference.apply(op).unwrap();
        }
        for _ in 0..10 {
            let mut d = Document::new(ActorId(98));
            for op in shuffled(&ops, &mut rng) {
                d.apply(&op).unwrap();
            }
            assert_eq!(d, reference, "seed {seed}");
        }
    }
    assert_eq!(Field::MeasureB.value_type(), cave_doc::ValueType::Point);
    assert_eq!(Field::MeasurePhoto.kind(), Kind::ClipMeasure);
    assert_eq!(
        (
            Field::PhotoStationChosen.kind(),
            Field::PhotoStationChosen.value_type()
        ),
        (Kind::Photo, cave_doc::ValueType::Flag)
    );
}

/// Three editors edit voice notes on their own copies: create, remove, title, transcript, move to a station, set the
/// trip, clear the waiting label. (Any id stands in for a trip: the document does not check what a Ref points at.)
fn random_voice_ops(seed: u64) -> Vec<Op> {
    let mut rng = Rng(seed);
    let mut ids = SeqIds::new(13);
    let notes: Vec<Id> = (0..4).map(|_| ids.next_id()).collect();
    let stations: Vec<Id> = (0..3).map(|_| ids.next_id()).collect();
    let mut all = Vec::new();
    for actor in 1..=3 {
        let mut d = Document::new(ActorId(actor));
        for _ in 0..25 {
            let id = notes[rng.below(notes.len())];
            let action = match rng.below(7) {
                0 => Action::Create {
                    id,
                    kind: Kind::VoiceNote,
                },
                1 => Action::Remove {
                    id,
                    kind: Kind::VoiceNote,
                },
                2 => Action::Set {
                    id,
                    field: Field::NoteTitle,
                    value: Value::Text(format!("t{}", rng.below(5))),
                },
                3 => Action::Set {
                    id,
                    field: Field::NoteText,
                    value: Value::Text(format!("said {}", rng.below(5))),
                },
                4 => Action::Set {
                    id,
                    field: Field::NoteStation,
                    value: Value::Ref(Some(stations[rng.below(stations.len())])),
                },
                5 => Action::Set {
                    id,
                    field: Field::NoteTrip,
                    value: Value::Ref(Some(stations[rng.below(stations.len())])),
                },
                _ => Action::Set {
                    id,
                    field: Field::NoteStationLabel,
                    value: Value::Text(String::new()),
                },
            };
            all.extend(d.edit(vec![action]).unwrap().ops);
        }
    }
    all
}

#[test]
fn voice_note_edits_in_any_order_give_the_same_document() {
    for seed in 1..=40u64 {
        let ops = random_voice_ops(seed);
        let mut rng = Rng(seed * 7_919);
        let mut reference = Document::new(ActorId(99));
        for op in &ops {
            reference.apply(op).unwrap();
        }
        for _ in 0..10 {
            let mut d = Document::new(ActorId(98));
            for op in shuffled(&ops, &mut rng) {
                d.apply(&op).unwrap();
            }
            assert_eq!(d, reference, "seed {seed}");
        }
    }
    assert_eq!(Field::NoteStation.kind(), Kind::VoiceNote);
    assert_eq!(Field::NoteStation.value_type(), cave_doc::ValueType::Ref);
    assert_eq!(Field::NoteTrip.value_type(), cave_doc::ValueType::Ref);
    assert_eq!(Field::NoteSeconds.value_type(), cave_doc::ValueType::Number);
}

/// Three editors edit cavers and trip members on their own copies: make a caver (the same person typed two ways gives
/// one id), put someone on a trip, take them off, set a role, merge a caver into another, remove a caver.
fn random_team_ops(seed: u64) -> Vec<Op> {
    let mut rng = Rng(seed);
    let names = ["Ana Ruiz", "ana ruiz", "Ben Ott", "C. Hale"];
    let trips: Vec<Id> = (0..2)
        .map(|i| Id::from_name(&format!("test-trip-{i}")))
        .collect();
    let key = |n: &str| -> String {
        n.chars()
            .filter(|c| !c.is_whitespace())
            .flat_map(char::to_lowercase)
            .collect()
    };
    let caver = |n: &str| Id::from_name(&format!("caver|{}", key(n)));
    let member = |t: Id, c: Id| Id::from_name(&format!("trip-member|{t}|{c}"));
    let mut all = Vec::new();
    for actor in 1..=3 {
        let mut d = Document::new(ActorId(actor));
        for _ in 0..25 {
            let name = names[rng.below(names.len())];
            let c = caver(name);
            let t = trips[rng.below(trips.len())];
            let m = member(t, c);
            let actions = match rng.below(6) {
                0 => vec![
                    Action::Create {
                        id: c,
                        kind: Kind::Caver,
                    },
                    Action::Set {
                        id: c,
                        field: Field::CaverName,
                        value: Value::Text(name.into()),
                    },
                ],
                1 => vec![
                    Action::Create {
                        id: m,
                        kind: Kind::TripMember,
                    },
                    Action::Set {
                        id: m,
                        field: Field::MemberTrip,
                        value: Value::Ref(Some(t)),
                    },
                    Action::Set {
                        id: m,
                        field: Field::MemberCaver,
                        value: Value::Ref(Some(c)),
                    },
                ],
                2 => vec![Action::Remove {
                    id: m,
                    kind: Kind::TripMember,
                }],
                3 => {
                    let role = ["book", "sketch", "instruments"][rng.below(3)];
                    vec![Action::Set {
                        id: m,
                        field: Field::MemberRole,
                        value: Value::Text(role.into()),
                    }]
                }
                4 => vec![Action::Set {
                    id: c,
                    field: Field::CaverMergedInto,
                    value: Value::Ref(Some(caver(names[rng.below(names.len())]))),
                }],
                _ => vec![Action::Remove {
                    id: c,
                    kind: Kind::Caver,
                }],
            };
            all.extend(d.edit(actions).unwrap().ops);
        }
    }
    all
}

#[test]
fn team_edits_in_any_order_give_the_same_document() {
    for seed in 1..=40u64 {
        let ops = random_team_ops(seed);
        let mut rng = Rng(seed * 7_919);
        let mut reference = Document::new(ActorId(99));
        for op in &ops {
            reference.apply(op).unwrap();
        }
        for _ in 0..10 {
            let mut d = Document::new(ActorId(98));
            for op in shuffled(&ops, &mut rng) {
                d.apply(&op).unwrap();
            }
            assert_eq!(d, reference, "seed {seed}");
        }
    }
    assert_eq!(Field::MemberCaver.kind(), Kind::TripMember);
    assert_eq!(Field::MemberCaver.value_type(), cave_doc::ValueType::Ref);
    assert_eq!(Field::TripPrefix.kind(), Kind::Trip);
    assert_eq!(
        Field::TripStartStation.value_type(),
        cave_doc::ValueType::Ref
    );
    assert_eq!(Field::CaverMergedInto.kind(), Kind::Caver);
    assert_eq!(Field::PhotoBy.kind(), Kind::Photo);
    assert_eq!(Field::PhotoBy.value_type(), cave_doc::ValueType::Ref);
    assert_eq!(Field::NoteBy.kind(), Kind::VoiceNote);
    assert_eq!(Field::NoteBy.value_type(), cave_doc::ValueType::Ref);
}

#[test]
fn a_trip_place_of_a_removed_caver_is_reported() {
    let mut d = Document::new(ActorId(1));
    let (t, c, m) = (
        Id::from_name("test-trip"),
        Id::from_name("caver|ana"),
        Id::from_name("test-member"),
    );
    d.edit(vec![
        Action::Create {
            id: t,
            kind: Kind::Trip,
        },
        Action::Create {
            id: c,
            kind: Kind::Caver,
        },
        Action::Create {
            id: m,
            kind: Kind::TripMember,
        },
        Action::Set {
            id: m,
            field: Field::MemberTrip,
            value: Value::Ref(Some(t)),
        },
        Action::Set {
            id: m,
            field: Field::MemberCaver,
            value: Value::Ref(Some(c)),
        },
    ])
    .unwrap();
    assert!(cave_doc::validate(&d).is_empty());
    d.edit(vec![Action::Remove {
        id: c,
        kind: Kind::Caver,
    }])
    .unwrap();
    assert_eq!(
        cave_doc::validate(&d),
        vec![cave_doc::Issue::DanglingReference {
            entity: m,
            field: Field::MemberCaver,
            target: c,
        }]
    );
}

/// One copy brings a cave in (a tie and the bring-in record) while the other relabels a tied station; the two
/// copies, each receiving the other's edits, end up the same.
#[test]
fn a_tie_and_a_bring_in_record_converge_with_a_relabel() {
    let (a, b) = (Id::from_name("station-a"), Id::from_name("station-b"));
    let (tie, fold) = (Id::from_name("tie"), Id::from_name("fold|cave-2"));
    let station = |id: Id, label: &str| {
        vec![
            Action::Create {
                id,
                kind: Kind::Station,
            },
            Action::Set {
                id,
                field: Field::StationLabel,
                value: Value::Text(label.into()),
            },
        ]
    };
    let mut base = Document::new(ActorId(1));
    let mut shared = base.edit(station(a, "A1")).unwrap().ops;
    shared.extend(base.edit(station(b, "A1")).unwrap().ops);

    let mut one = Document::new(ActorId(2));
    let mut two = Document::new(ActorId(3));
    for op in &shared {
        one.apply(op).unwrap();
        two.apply(op).unwrap();
    }
    let text = |id: Id, field: Field, s: &str| Action::Set {
        id,
        field,
        value: Value::Text(s.into()),
    };
    let from_one = one
        .edit(vec![
            Action::Create {
                id: fold,
                kind: Kind::CaveFold,
            },
            text(fold, Field::FoldCaveId, "cave-2"),
            text(fold, Field::FoldCaveName, "Pitfall (phone)"),
            text(fold, Field::FoldFromDevice, "Ana's iPhone"),
            text(fold, Field::FoldPrefix, "P"),
            Action::Create {
                id: tie,
                kind: Kind::StationTie,
            },
            Action::Set {
                id: tie,
                field: Field::TieStation,
                value: Value::Ref(Some(b)),
            },
            Action::Set {
                id: tie,
                field: Field::TieTo,
                value: Value::Ref(Some(a)),
            },
            Action::Set {
                id: tie,
                field: Field::TieFold,
                value: Value::Ref(Some(fold)),
            },
        ])
        .unwrap()
        .ops;
    let from_two = two
        .edit(vec![text(b, Field::StationLabel, "P1")])
        .unwrap()
        .ops;
    for op in &from_two {
        one.apply(op).unwrap();
    }
    for op in &from_one {
        two.apply(op).unwrap();
    }
    assert_eq!(one, two);
    assert!(cave_doc::validate(&one).is_empty());
    assert_eq!(cave_doc::tie_groups(&one).get(&b), Some(&a.min(b)));
    assert_eq!(Field::TieFold.kind(), Kind::StationTie);
    assert_eq!(Field::FoldPrefix.kind(), Kind::CaveFold);
    assert_eq!(Field::FoldPrefix.value_type(), cave_doc::ValueType::Text);
}

/// Three editors trim, poster, mute and correct the direction of one clip, and set a voice note's language, on their
/// own copies (spec 2026-12-14-media-registry).
fn random_media_setting_ops(seed: u64) -> Vec<Op> {
    let mut rng = Rng(seed);
    let mut ids = SeqIds::new(17);
    let clip = ids.next_id();
    let note = ids.next_id();
    let mut all = Vec::new();
    for actor in 1..=3 {
        let mut d = Document::new(ActorId(actor));
        all.extend(
            d.edit(vec![
                Action::Create {
                    id: clip,
                    kind: Kind::Photo,
                },
                Action::Create {
                    id: note,
                    kind: Kind::VoiceNote,
                },
            ])
            .unwrap()
            .ops,
        );
        for _ in 0..25 {
            let field = [
                Field::PhotoTrimIn,
                Field::PhotoTrimOut,
                Field::PhotoPoster,
                Field::PhotoHeadingTurn,
                Field::PhotoTiltTurn,
                Field::PhotoHeadingGiven,
                Field::PhotoTiltGiven,
            ][rng.below(7)];
            let action = match rng.below(4) {
                0 => Action::Set {
                    id: clip,
                    field: Field::PhotoMute,
                    value: Value::Flag(rng.below(2) == 1),
                },
                1 => Action::Set {
                    id: note,
                    field: Field::NoteLanguage,
                    value: Value::Text(["en-US", "fr-FR", "de-DE"][rng.below(3)].into()),
                },
                2 => Action::Set {
                    id: clip,
                    field,
                    value: Value::Number(None),
                },
                _ => Action::Set {
                    id: clip,
                    field,
                    value: Value::Number(Some(rng.below(30) as f64)),
                },
            };
            all.extend(d.edit(vec![action]).unwrap().ops);
        }
    }
    all
}

#[test]
fn media_settings_in_any_order_give_the_same_document() {
    for seed in 1..=40u64 {
        let ops = random_media_setting_ops(seed);
        let mut rng = Rng(seed * 7_919);
        let mut reference = Document::new(ActorId(99));
        for op in &ops {
            reference.apply(op).unwrap();
        }
        for _ in 0..10 {
            let mut d = Document::new(ActorId(98));
            for op in shuffled(&ops, &mut rng) {
                d.apply(&op).unwrap();
            }
            assert_eq!(d, reference, "seed {seed}");
        }
    }
    assert_eq!(
        (Field::PhotoMute.kind(), Field::PhotoMute.value_type()),
        (Kind::Photo, cave_doc::ValueType::Flag)
    );
    assert_eq!(
        (Field::NoteLanguage.kind(), Field::NoteLanguage.value_type()),
        (Kind::VoiceNote, cave_doc::ValueType::Text)
    );
    for f in [
        Field::PhotoTrimIn,
        Field::PhotoTrimOut,
        Field::PhotoPoster,
        Field::PhotoHeadingTurn,
        Field::PhotoTiltTurn,
        Field::PhotoHeadingGiven,
        Field::PhotoTiltGiven,
    ] {
        assert_eq!(
            (f.kind(), f.value_type()),
            (Kind::Photo, cave_doc::ValueType::Number),
            "{f:?}"
        );
    }
}
