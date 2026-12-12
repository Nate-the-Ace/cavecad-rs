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
