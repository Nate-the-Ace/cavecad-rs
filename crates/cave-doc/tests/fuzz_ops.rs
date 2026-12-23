//! Edits from other devices, fuzzed (spec `docs/superpowers/specs/2026-12-24-fuzz-suite-design.md`, F2).
//!
//! Two to four devices join one cave from a shared snapshot, edit it on their own (every kind of value, multi-action
//! edits, removes, re-creates, undo) and now and then hear part of what the others did. Whatever order the ops then
//! arrive in, duplicated or replayed, every copy ends up the same, and that copy survives its own snapshot and JSON.
//!
//! Junk ops (wrong value types, NaN, wrong kinds, clocks out of range or out of order, references to missing ids,
//! removes of nothing, replays, damaged JSON) are refused or ignored, never a panic, and never leave the document in a
//! state its own checks reject. House pattern: seeded LCG, `FUZZ_SEED` (default 7), `catch_unwind` per case, the
//! failure names the seed and case so it can be replayed.

use cave_doc::{
    Action, ActorId, AnchorPoint, AnchoredPath, ApplyError, Document, Field, Kind, MAX_COUNTER, Op,
    Stamp, Value, ValueType, tie_groups, validate,
};
use cave_geom::{Path, Point, Vertex};
use cave_id::{Id, IdSource, SeqIds};
use std::collections::BTreeMap;
use std::panic::{AssertUnwindSafe, catch_unwind};

struct Rng(u64);
impl Rng {
    fn next(&mut self) -> u64 {
        self.0 = self
            .0
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        self.0 >> 33
    }
    fn below(&mut self, n: usize) -> usize {
        (self.next() as usize) % n.max(1)
    }
    fn wide(&mut self) -> u64 {
        (self.next() << 33) ^ (self.next() << 2) ^ self.next()
    }
    fn pick<T: Copy>(&mut self, xs: &[T]) -> T {
        xs[self.below(xs.len())]
    }
    fn shuffle<T>(&mut self, v: &mut [T]) {
        for i in (1..v.len()).rev() {
            v.swap(i, self.below(i + 1));
        }
    }
}

fn seed() -> u64 {
    std::env::var("FUZZ_SEED")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(7)
}

/// One case's own generator, so a failing case can be replayed from the seed and its number.
fn case_rng(seed: u64, test: u64, case: u64) -> Rng {
    Rng(seed ^ test.wrapping_mul(0xA24B_AED4_963E_E407) ^ case.wrapping_mul(0x9E37_79B9_7F4A_7C15))
}

// ---- what the devices edit

const ALL_KINDS: &[Kind] = &[
    Kind::Trip,
    Kind::Station,
    Kind::Shot,
    Kind::Feature,
    Kind::Symbol,
    Kind::Text,
    Kind::Scan,
    Kind::LidarShot,
    Kind::ScanTrim,
    Kind::Pattern,
    Kind::Setting,
    Kind::Photo,
    Kind::ClipMeasure,
    Kind::VoiceNote,
    Kind::Caver,
    Kind::TripMember,
    Kind::StationTie,
    Kind::CaveFold,
];

const ALL_TYPES: &[ValueType] = &[
    ValueType::Text,
    ValueType::Number,
    ValueType::Flag,
    ValueType::Ref,
    ValueType::Point,
    ValueType::Path,
    ValueType::Map,
    ValueType::Anchored,
];

/// The kinds the devices make and the fields they set: every value type is here.
const SHAPES: &[(Kind, &[Field])] = &[
    (
        Kind::Trip,
        &[
            Field::TripName,
            Field::TripDeclination,
            Field::TripScanAlign,
            Field::TripStartLeftOpen,
            Field::TripStartStation,
        ],
    ),
    (
        Kind::Station,
        &[
            Field::StationLabel,
            Field::StationFixedZ,
            Field::StationBenchmark,
        ],
    ),
    (
        Kind::Shot,
        &[
            Field::ShotFrom,
            Field::ShotTo,
            Field::ShotTrip,
            Field::ShotDistance,
            Field::ShotSplay,
            Field::ShotNote,
        ],
    ),
    (
        Kind::Feature,
        &[
            Field::FeaturePath,
            Field::FeatureAnchored,
            Field::FeatureTags,
            Field::FeatureType,
            Field::FeatureWeight,
            Field::FeatureFlip,
            Field::FeatureStation,
        ],
    ),
    (
        Kind::Symbol,
        &[Field::SymbolAt, Field::SymbolRotation, Field::SymbolTags],
    ),
    (
        Kind::Text,
        &[Field::TextAt, Field::TextBody, Field::TextHeight],
    ),
    (Kind::Setting, &[Field::SettingKey, Field::SettingValue]),
    (Kind::Caver, &[Field::CaverName, Field::CaverMergedInto]),
    (Kind::StationTie, &[Field::TieStation, Field::TieTo]),
    (
        Kind::Photo,
        &[Field::PhotoStation, Field::PhotoHeading, Field::PhotoMute],
    ),
];

fn fields_of(kind: Kind) -> &'static [Field] {
    SHAPES
        .iter()
        .find(|(k, _)| *k == kind)
        .map_or(&[], |(_, f)| f)
}

/// Every field in the shapes, for junk that picks a field of the wrong kind.
fn all_fields() -> Vec<Field> {
    SHAPES.iter().flat_map(|(_, f)| f.iter().copied()).collect()
}

fn missing_id(k: u64) -> Id {
    Id::from_u128(0xDEAD_BEEF_0000_0000 + u128::from(k))
}

fn text(rng: &mut Rng) -> String {
    match rng.below(8) {
        0 => String::new(),
        1 => "ü→洞 \u{1F987}".into(),
        2 => "\0\n\t\"\\".into(),
        3 => "x".repeat(300),
        _ => format!("S{}", rng.below(40)),
    }
}

fn number(rng: &mut Rng) -> Option<f64> {
    match rng.below(9) {
        0 => None,
        1 => Some(0.0),
        2 => Some(-0.0),
        3 => Some(1e300),
        4 => Some(-f64::MIN_POSITIVE),
        5 => Some(f64::MAX),
        _ => Some(rng.next() as f64 / 7.0 - 1e8),
    }
}

fn point(rng: &mut Rng) -> Point {
    Point::new(number(rng).unwrap_or(1.5), rng.next() as f64 / 3.0 - 5e8)
}

fn widths(rng: &mut Rng, n: usize) -> Option<Vec<f64>> {
    (rng.below(3) == 0).then(|| (0..n).map(|k| 0.25 + k as f64 / 4.0).collect())
}

fn path(rng: &mut Rng) -> Path {
    let n = 2 + rng.below(5);
    let closed = rng.below(2) == 0;
    let w = widths(rng, n);
    if rng.below(2) == 0 {
        Path::Polyline {
            vertices: (0..n)
                .map(|_| Vertex {
                    p: point(rng),
                    bulge: rng.next() as f64 / 1e9 - 1.0,
                })
                .collect(),
            closed,
            widths: w,
        }
    } else {
        Path::Spline {
            points: (0..n).map(|_| point(rng)).collect(),
            closed,
            widths: w,
        }
    }
}

fn anchored(rng: &mut Rng, refs: &[Id]) -> AnchoredPath {
    let frames: Vec<(Id, Id)> = (0..1 + rng.below(3))
        .map(|_| (rng.pick(refs), rng.pick(refs)))
        .collect();
    let n = 2 + rng.below(4);
    AnchoredPath {
        points: (0..n)
            .map(|_| AnchorPoint {
                frame: rng.below(frames.len()) as u32,
                u: rng.next() as f64 / 1e9 - 1.0,
                v: number(rng).unwrap_or(0.0),
            })
            .collect(),
        frames,
        widths: widths(rng, n),
        closed: rng.below(2) == 0,
    }
}

/// A valid value of one type (references to anything in `refs`, which includes ids that do not exist).
fn value_of(rng: &mut Rng, vt: ValueType, refs: &[Id]) -> Value {
    match vt {
        ValueType::Text => Value::Text(text(rng)),
        ValueType::Number => Value::Number(number(rng)),
        ValueType::Flag => Value::Flag(rng.below(2) == 0),
        ValueType::Ref => Value::Ref((rng.below(5) != 0).then(|| rng.pick(refs))),
        ValueType::Point => Value::Point((rng.below(5) != 0).then(|| point(rng))),
        ValueType::Path => Value::Path((rng.below(5) != 0).then(|| path(rng))),
        ValueType::Map => Value::Map(
            (0..rng.below(4))
                .map(|_| (text(rng), text(rng)))
                .collect::<BTreeMap<_, _>>(),
        ),
        ValueType::Anchored => Value::Anchored((rng.below(5) != 0).then(|| anchored(rng, refs))),
    }
}

fn sets(rng: &mut Rng, id: Id, kind: Kind, n: usize, refs: &[Id]) -> Vec<Action> {
    let fields = fields_of(kind);
    (0..n)
        .map(|_| {
            let field = rng.pick(fields);
            Action::Set {
                id,
                field,
                value: value_of(rng, field.value_type(), refs),
            }
        })
        .collect()
}

/// A new entity of a random kind; settings and cavers take ids from names, so devices can make the same one.
fn new_entity(rng: &mut Rng, ids: &mut SeqIds, refs: &[Id]) -> (Id, Kind, Vec<Action>) {
    let kind = SHAPES[rng.below(SHAPES.len())].0;
    let id = match kind {
        Kind::Setting => Id::from_name(&format!("setting:{}", rng.below(4))),
        Kind::Caver => Id::from_name(&format!("caver:{}", rng.below(4))),
        _ => ids.next_id(),
    };
    let mut actions = vec![Action::Create { id, kind }];
    let n = rng.below(4);
    actions.extend(sets(rng, id, kind, n, refs));
    (id, kind, actions)
}

fn refs_of(known: &[(Id, Kind)]) -> Vec<Id> {
    known
        .iter()
        .map(|(id, _)| *id)
        .chain((0..3).map(missing_id))
        .collect()
}

fn remember(known: &mut Vec<(Id, Kind)>, id: Id, kind: Kind) {
    if !known.iter().any(|(k, _)| *k == id) {
        known.push((id, kind));
    }
}

fn fresh(actor: u64, ops: &[Op]) -> Document {
    let mut d = Document::new(ActorId(actor));
    for op in ops {
        d.apply(op)
            .unwrap_or_else(|e| panic!("a valid op was refused: {e:?} {op:?}"));
    }
    d
}

/// A shared base, then devices editing on their own and hearing a prefix of the others now and then.
struct Hist {
    base: Document,
    base_ops: Vec<Op>,
    ops: Vec<Op>,
    actors: Vec<Document>,
    known: Vec<(Id, Kind)>,
}

fn history(rng: &mut Rng, devices: usize, steps: usize) -> Hist {
    let mut known = Vec::new();
    let mut base = Document::new(ActorId(1000));
    let mut ids = SeqIds::new(99);
    for _ in 0..1 + rng.below(4) {
        let refs = refs_of(&known);
        let (id, kind, actions) = new_entity(rng, &mut ids, &refs);
        base.edit(actions).unwrap();
        remember(&mut known, id, kind);
    }
    let base_ops = base.snapshot();
    let mut actors: Vec<Document> = (0..devices)
        .map(|a| fresh(a as u64 + 1, &base_ops))
        .collect();
    let mut seqs: Vec<SeqIds> = (0..devices).map(|a| SeqIds::new(100 + a as u64)).collect();
    let mut undo: Vec<Vec<Vec<Action>>> = vec![Vec::new(); devices];
    let mut heard = vec![0usize; devices];
    let mut ops: Vec<Op> = Vec::new();
    for _ in 0..steps {
        let a = rng.below(devices);
        if rng.below(4) == 0 {
            let to = heard[a] + rng.below(ops.len() - heard[a] + 1);
            for op in &ops[heard[a]..to] {
                actors[a].apply(op).unwrap();
            }
            heard[a] = to;
            continue;
        }
        let doc = &actors[a];
        let live: Vec<(Id, Kind)> = known
            .iter()
            .filter(|(id, _)| doc.entity(*id).is_some())
            .copied()
            .collect();
        let dead: Vec<(Id, Kind)> = known
            .iter()
            .filter(|(id, _)| doc.was_removed(*id))
            .copied()
            .collect();
        let refs = refs_of(&known);
        let actions = match rng.below(7) {
            2 | 3 if !live.is_empty() => {
                let (id, kind) = rng.pick(&live);
                let n = 1 + rng.below(3);
                sets(rng, id, kind, n, &refs)
            }
            4 if !live.is_empty() => {
                let (id, kind) = rng.pick(&live);
                vec![Action::Remove { id, kind }]
            }
            5 if !dead.is_empty() => {
                let (id, kind) = rng.pick(&dead);
                let mut v = vec![Action::Create { id, kind }];
                let n = rng.below(2);
                v.extend(sets(rng, id, kind, n, &refs));
                v
            }
            6 if !undo[a].is_empty() => undo[a].pop().unwrap(),
            _ => {
                let (id, kind, actions) = new_entity(rng, &mut seqs[a], &refs);
                remember(&mut known, id, kind);
                actions
            }
        };
        let edit = actors[a]
            .edit(actions.clone())
            .unwrap_or_else(|e| panic!("a valid edit was refused: {e:?} {actions:?}"));
        undo[a].push(edit.inverse);
        ops.extend(edit.ops);
    }
    Hist {
        base,
        base_ops,
        ops,
        actors,
        known,
    }
}

// ---- the document's own consistency, whatever was done to it

fn consistent(doc: &Document) {
    let snap = doc.snapshot();
    let mut kind_of: BTreeMap<Id, Kind> = BTreeMap::new();
    for op in &snap {
        assert!(op.stamp.counter <= MAX_COUNTER, "stored stamp {op:?}");
        let (id, kind) = match &op.action {
            Action::Create { id, kind } | Action::Remove { id, kind } => (*id, *kind),
            Action::Set { id, field, .. } => (*id, field.kind()),
        };
        // ops that named an id as another kind are kept aside; only the shown entity's kind is checked below
        kind_of.entry(id).or_insert(kind);
    }
    for op in &snap {
        if let Action::Set { id, field, value } = &op.action {
            assert_eq!(value.value_type(), field.value_type(), "{op:?}");
            assert!(value.is_valid(), "stored an invalid value: {op:?}");
            if let Some(e) = doc.entity(*id).filter(|e| e.kind() == field.kind()) {
                assert_eq!(&e.get(*field), value);
                assert_eq!(e.stamp(*field), Some(op.stamp));
                let _ = (
                    e.text(*field),
                    e.number(*field),
                    e.flag(*field),
                    e.point(*field),
                    e.path(*field),
                    e.map(*field),
                    e.reference(*field),
                );
            }
        }
    }
    for &kind in ALL_KINDS {
        for id in doc.ids_of(kind) {
            let e = doc.entity(id).expect("a listed id is live");
            assert_eq!(e.kind(), kind);
            for &f in fields_of(kind) {
                assert_eq!(e.get(f).value_type(), f.value_type());
            }
        }
    }
    let mut back = Document::new(ActorId(4242));
    for op in snap.iter().rev() {
        back.apply(op)
            .unwrap_or_else(|e| panic!("the snapshot does not re-apply: {e:?} {op:?}"));
    }
    assert!(back == *doc, "the snapshot rebuilds another document");
    let json = Document::from_json(&doc.to_json(), ActorId(4243)).expect("its own JSON loads");
    assert!(json == *doc, "the JSON round trip changed the document");
    let compact =
        Document::from_json(&doc.to_json_compact(), ActorId(4244)).expect("its compact JSON loads");
    assert!(compact == *doc);
    let _ = validate(doc);
    let _ = tie_groups(doc);
}

// ---- 1: valid edits from 2-4 devices converge in any order

#[test]
fn edits_from_other_devices_converge_in_any_order() {
    let seed = seed();
    for case in 0..300u64 {
        let mut rng = case_rng(seed, 1, case);
        let out = catch_unwind(AssertUnwindSafe(|| {
            let devices = 2 + rng.below(3);
            let steps = 10 + rng.below(30);
            let Hist {
                base,
                base_ops,
                ops,
                mut actors,
                known,
            } = history(&mut rng, devices, steps);
            let all: Vec<Op> = base_ops.iter().chain(&ops).cloned().collect();
            let reference = fresh(500, &all);
            consistent(&reference);

            // shuffled; shuffled with duplicates; reversed then a replayed stretch
            let mut deliveries: Vec<Vec<Op>> = Vec::new();
            let mut v = all.clone();
            rng.shuffle(&mut v);
            deliveries.push(v);
            let mut v: Vec<Op> = all
                .iter()
                .flat_map(|op| std::iter::repeat_n(op.clone(), 1 + rng.below(3)))
                .collect();
            rng.shuffle(&mut v);
            deliveries.push(v);
            let mut v: Vec<Op> = all.iter().rev().cloned().collect();
            let from = rng.below(all.len());
            let to = from + rng.below(all.len() - from + 1);
            v.extend_from_slice(&all[from..to]);
            deliveries.push(v);
            for (k, delivery) in deliveries.iter().enumerate() {
                let d = fresh(600 + k as u64, delivery);
                assert!(d == reference, "delivery {k} diverged");
            }

            // every device, with its own local edits, hears everything (again, in its own order)
            for (a, doc) in actors.iter_mut().enumerate() {
                let mut rest = all.clone();
                rng.shuffle(&mut rest);
                for op in &rest {
                    doc.apply(op).unwrap();
                }
                assert!(*doc == reference, "device {a} diverged");
            }

            // replaying everything changes nothing, not even the revision
            let mut again = reference.clone();
            let rev = again.revision();
            for op in &all {
                again.apply(op).unwrap();
            }
            assert!(again == reference && again.revision() == rev);

            // the journal holds every op applied, duplicates included, and replays to the same document
            let mut j = Document::new(ActorId(700));
            j.start_journal();
            for op in &deliveries[1] {
                j.apply(op).unwrap();
            }
            let journal = j.take_journal();
            assert_eq!(journal.len(), deliveries[1].len());
            assert!(j.journal().is_empty());
            assert!(fresh(701, &journal) == reference);

            // a device that joins late by snapshot, and edits next, wins over every stale op
            let mut late = fresh(800, &reference.snapshot());
            assert!(late == reference);
            late.set_actor(ActorId(801));
            let live: Vec<(Id, Kind)> = known
                .iter()
                .filter(|(id, _)| late.entity(*id).is_some())
                .copied()
                .collect();
            if !live.is_empty() {
                let (id, kind) = rng.pick(&live);
                let field = fields_of(kind)[0];
                let value = value_of(&mut rng, field.value_type(), &refs_of(&known));
                late.edit(vec![Action::Set {
                    id,
                    field,
                    value: value.clone(),
                }])
                .unwrap();
                for op in &all {
                    late.apply(op).unwrap();
                }
                assert_eq!(late.entity(id).unwrap().get(field), value);
            }

            // a restore to the shared base is one edit, and afterwards there is nothing left to restore
            let mut r = reference.clone();
            r.set_actor(ActorId(900));
            let actions = r.actions_to_reach(&base);
            r.edit(actions).expect("a restore is a valid edit");
            assert!(r.actions_to_reach(&base).is_empty());
            consistent(&r);
        }));
        if out.is_err() {
            panic!("case {case} (FUZZ_SEED={seed}) failed: see the panic above");
        }
    }
}

// ---- 2: junk ops are refused or ignored and never corrupt the document

#[derive(Clone, Copy)]
enum Expect {
    Refused(fn(&ApplyError) -> bool),
    Ignored,
    Accepted,
}

/// A junk op and what the document must do with it.
fn junk(rng: &mut Rng, doc: &Document, log: &[Op], known: &[(Id, Kind)]) -> (Op, Expect) {
    let refs = refs_of(known);
    let fields = all_fields();
    let fresh_id = Id::from_u128(0xF00D_0000_0000 + u128::from(rng.next()));
    let stamp = |rng: &mut Rng| {
        let any = rng.wide();
        Stamp {
            counter: 1 + rng.wide() % (MAX_COUNTER / 2),
            actor: ActorId(rng.pick(&[1, 2, 3, 0, u64::MAX, any])),
        }
    };
    // a valid action on a known id of the right kind, or on a new id
    let valid = |rng: &mut Rng| -> Action {
        let (id, kind) = if rng.below(3) == 0 || known.is_empty() {
            let kind = SHAPES[rng.below(SHAPES.len())].0;
            (fresh_id, kind)
        } else {
            rng.pick(known)
        };
        match rng.below(4) {
            0 => Action::Create { id, kind },
            1 => Action::Remove { id, kind },
            _ => sets(rng, id, kind, 1, &refs).remove(0),
        }
    };
    let existing: Vec<(Id, Kind)> = known
        .iter()
        .filter(|(id, _)| doc.entity(*id).is_some() || doc.was_removed(*id))
        .copied()
        .collect();
    match rng.below(9) {
        0 => {
            let field = rng.pick(&fields);
            let wrong: Vec<ValueType> = ALL_TYPES
                .iter()
                .copied()
                .filter(|t| *t != field.value_type())
                .collect();
            let vt = rng.pick(&wrong);
            let id = existing
                .iter()
                .find(|(_, k)| *k == field.kind())
                .map_or(fresh_id, |(id, _)| *id);
            let value = value_of(rng, vt, &refs);
            let op = Op {
                stamp: stamp(rng),
                action: Action::Set { id, field, value },
            };
            (
                op,
                Expect::Refused(|e| matches!(e, ApplyError::TypeMismatch)),
            )
        }
        1 => {
            let bad = [f64::NAN, f64::INFINITY, f64::NEG_INFINITY];
            let x = rng.pick(&bad);
            let (field, value) = match rng.below(9) {
                0 => (Field::ShotDistance, Value::Number(Some(x))),
                1 => (Field::SymbolAt, Value::Point(Some(Point::new(0.0, x)))),
                2 => (
                    Field::FeaturePath,
                    Value::Path(Some(Path::polyline(&[Point::new(1.0, 1.0)], false))),
                ),
                3 => (
                    Field::FeaturePath,
                    Value::Path(Some(Path::Polyline {
                        vertices: vec![
                            Vertex::at(0.0, 0.0),
                            Vertex {
                                p: Point::new(1.0, 1.0),
                                bulge: x,
                            },
                        ],
                        closed: false,
                        widths: None,
                    })),
                ),
                4 => (
                    Field::FeaturePath,
                    Value::Path(Some(Path::Spline {
                        points: vec![Point::new(0.0, 0.0), Point::new(1.0, 1.0)],
                        closed: true,
                        widths: Some(vec![1.0, rng.pick(&[0.0, -1.0, x])]),
                    })),
                ),
                5 => (
                    Field::FeaturePath,
                    Value::Path(Some(Path::Spline {
                        points: vec![Point::new(0.0, 0.0), Point::new(1.0, 1.0)],
                        closed: false,
                        widths: Some(vec![1.0]),
                    })),
                ),
                6 => {
                    let mut a = anchored(rng, &refs);
                    match rng.below(4) {
                        0 => a.frames.clear(),
                        1 => a.points[0].frame = a.frames.len() as u32 + rng.below(9) as u32,
                        2 => a.points[1].u = x,
                        _ => a.points.truncate(1),
                    }
                    (Field::FeatureAnchored, Value::Anchored(Some(a)))
                }
                7 => (Field::TextHeight, Value::Number(Some(x))),
                _ => (Field::MeasureA, Value::Point(Some(Point::new(x, x)))),
            };
            let id = existing
                .iter()
                .find(|(_, k)| *k == field.kind())
                .map_or(fresh_id, |(id, _)| *id);
            let op = Op {
                stamp: stamp(rng),
                action: Action::Set { id, field, value },
            };
            (op, Expect::Refused(|e| matches!(e, ApplyError::NotFinite)))
        }
        2 if !existing.is_empty() => {
            let (id, kind) = rng.pick(&existing);
            let other: Vec<Kind> = ALL_KINDS.iter().copied().filter(|k| *k != kind).collect();
            let wrong = rng.pick(&other);
            let action = match rng.below(3) {
                0 => Action::Create { id, kind: wrong },
                1 => Action::Remove { id, kind: wrong },
                _ => {
                    let theirs: Vec<Field> = fields
                        .iter()
                        .copied()
                        .filter(|f| f.kind() != kind)
                        .collect();
                    let field = rng.pick(&theirs);
                    Action::Set {
                        id,
                        field,
                        value: value_of(rng, field.value_type(), &refs),
                    }
                }
            };
            let op = Op {
                stamp: stamp(rng),
                action,
            };
            // kept aside, not refused: which kind shows is settled the same way on every copy
            (op, Expect::Accepted)
        }
        3 => {
            let counter = match rng.below(3) {
                0 => MAX_COUNTER + 1,
                1 => u64::MAX,
                _ => MAX_COUNTER + 1 + rng.wide() % (u64::MAX - MAX_COUNTER),
            };
            let op = Op {
                stamp: Stamp {
                    counter,
                    actor: ActorId(rng.wide()),
                },
                action: valid(rng),
            };
            (
                op,
                Expect::Refused(|e| matches!(e, ApplyError::ClockOutOfRange)),
            )
        }
        4 => {
            // a reference to an id that does not exist (the document does not check what a Ref points at)
            let field = rng.pick(&[
                Field::ShotFrom,
                Field::ShotTo,
                Field::TieTo,
                Field::CaverMergedInto,
                Field::PhotoStation,
            ]);
            let id = existing
                .iter()
                .find(|(_, k)| *k == field.kind())
                .map_or(fresh_id, |(id, _)| *id);
            let op = Op {
                stamp: stamp(rng),
                action: Action::Set {
                    id,
                    field,
                    value: Value::Ref(Some(missing_id(rng.next()))),
                },
            };
            (op, Expect::Accepted)
        }
        5 => {
            let kind = rng.pick(ALL_KINDS);
            let op = Op {
                stamp: stamp(rng),
                action: Action::Remove { id: fresh_id, kind },
            };
            (op, Expect::Accepted)
        }
        6 if !log.is_empty() => (log[rng.below(log.len())].clone(), Expect::Ignored),
        7 => {
            // out of order: an old clock (never the exact zero stamp, which is refused), or any actor
            let counter = match rng.below(4) {
                0 => 0,
                1 => 1,
                2 => rng.below(10) as u64,
                _ => rng.wide() % (MAX_COUNTER / 2),
            };
            let actor = match rng.below(3) {
                0 => u64::MAX,
                1 => 1 + rng.below(4) as u64,
                _ => 1 + rng.wide() % (u64::MAX - 1),
            };
            let op = Op {
                stamp: Stamp {
                    counter,
                    actor: ActorId(actor),
                },
                action: valid(rng),
            };
            (op, Expect::Accepted)
        }
        _ => {
            // a field for an entity nobody has made: kept out of sight until it is made
            let field = rng.pick(&fields);
            let op = Op {
                stamp: stamp(rng),
                action: Action::Set {
                    id: fresh_id,
                    field,
                    value: value_of(rng, field.value_type(), &refs),
                },
            };
            (op, Expect::Accepted)
        }
    }
}

#[test]
fn junk_ops_are_refused_or_ignored_and_never_corrupt_the_document() {
    let seed = seed();
    let (mut refused, mut ignored, mut accepted) = (0, 0, 0);
    for case in 0..1500u64 {
        let mut rng = case_rng(seed, 2, case);
        let mut trail: Vec<Op> = Vec::new();
        let out = catch_unwind(AssertUnwindSafe(|| {
            let steps = 4 + rng.below(10);
            let h = history(&mut rng, 2, steps);
            let log: Vec<Op> = h.base_ops.iter().chain(&h.ops).cloned().collect();
            let reference = fresh(500, &log);
            let mut doc = reference.clone();
            let mut order_free_refusals = Vec::new();
            let mut tally = (0, 0, 0);
            for _ in 0..1 + rng.below(6) {
                let (op, expect) = junk(&mut rng, &doc, &log, &h.known);
                trail.push(op.clone());
                let before = doc.clone();
                let rev = doc.revision();
                let got = doc.apply(&op);
                match expect {
                    Expect::Refused(want) => {
                        let e = got.expect_err("junk was accepted");
                        assert!(want(&e), "refused for the wrong reason: {e:?}");
                        assert!(
                            doc == before && doc.revision() == rev,
                            "a refusal changed the document"
                        );
                        order_free_refusals.push(op.clone());
                        tally.0 += 1;
                    }
                    Expect::Ignored => {
                        got.expect("a replay is not an error");
                        assert!(
                            doc == before && doc.revision() == rev,
                            "a replay changed the document"
                        );
                        tally.1 += 1;
                    }
                    Expect::Accepted => {
                        got.expect("this junk is harmless and accepted");
                        tally.2 += 1;
                    }
                }
                // the same op again changes nothing
                let once = doc.clone();
                let rev = doc.revision();
                let _ = doc.apply(&op);
                assert!(
                    doc == once && doc.revision() == rev,
                    "a second delivery changed the document"
                );
            }
            consistent(&doc);
            // the log and every junk op, delivered in any order, give the same document
            let settled = doc.clone();
            let mut all: Vec<&Op> = log.iter().chain(&trail).collect();
            rng.shuffle(&mut all);
            let mut any_order = Document::new(ActorId(502));
            for op in all {
                let _ = any_order.apply(op);
            }
            assert!(
                any_order == settled,
                "the order of delivery changed the result"
            );
            // everything the devices did is still there and still idempotent
            for op in &log {
                doc.apply(op).unwrap();
            }
            assert!(doc == settled, "the valid log changed a settled document");
            // local editing still works, and a local edit wins over every stamp the junk brought
            let probe = Id::from_u128(0xC0FFEE);
            doc.edit(vec![
                Action::Create {
                    id: probe,
                    kind: Kind::Station,
                },
                Action::Set {
                    id: probe,
                    field: Field::StationLabel,
                    value: Value::Text("probe".into()),
                },
            ])
            .expect("a local edit after junk");
            assert_eq!(
                doc.entity(probe).unwrap().text(Field::StationLabel),
                "probe"
            );
            let live: Vec<(Id, Kind)> = h
                .known
                .iter()
                .filter(|(id, k)| doc.entity(*id).is_some_and(|e| e.kind() == *k))
                .copied()
                .collect();
            if !live.is_empty() {
                let (id, kind) = rng.pick(&live);
                let field = fields_of(kind)[0];
                let value = value_of(&mut rng, field.value_type(), &refs_of(&h.known));
                doc.edit(vec![Action::Set {
                    id,
                    field,
                    value: value.clone(),
                }])
                .expect("a local edit after junk");
                assert_eq!(doc.entity(id).unwrap().get(field), value);
            }
            consistent(&doc);
            // refusals that do not depend on what is already there, mixed into the log in any order: same document
            let mut mixed: Vec<(&Op, bool)> = log
                .iter()
                .map(|op| (op, false))
                .chain(order_free_refusals.iter().map(|op| (op, true)))
                .collect();
            rng.shuffle(&mut mixed);
            let mut m = Document::new(ActorId(501));
            for (op, refused) in mixed {
                assert_eq!(m.apply(op).is_err(), refused, "{op:?}");
            }
            assert!(
                m == reference,
                "refused junk mixed into the log changed the result"
            );
            tally
        }));
        match out {
            Ok((r, i, a)) => {
                refused += r;
                ignored += i;
                accepted += a;
            }
            Err(_) => panic!("case {case} (FUZZ_SEED={seed}) failed after junk {trail:?}"),
        }
    }
    assert!(
        refused > 500 && ignored > 50 && accepted > 500,
        "every kind of junk was tried: {refused} refused, {ignored} ignored, {accepted} accepted"
    );
}

// ---- 2b: ops damaged on the wire (truncated, flipped, unknown names) never panic

#[test]
fn damaged_serialized_ops_never_panic_or_corrupt() {
    let seed = seed();
    let (mut parsed, mut unparsed) = (0, 0);
    for case in 0..1000u64 {
        let mut rng = case_rng(seed, 3, case);
        let mut damaged = String::new();
        let out = catch_unwind(AssertUnwindSafe(|| {
            let steps = 4 + rng.below(8);
            let h = history(&mut rng, 2, steps);
            let log: Vec<Op> = h.base_ops.iter().chain(&h.ops).cloned().collect();
            let mut doc = fresh(500, &log);
            let op = log[rng.below(log.len())].clone();
            let good = serde_json::to_string(&op).unwrap();
            let whole = rng.below(5) == 0;
            let good = if whole {
                serde_json::to_string(&log).unwrap()
            } else {
                good
            };
            let mut bytes = good.clone().into_bytes();
            let swap = |s: &str, from: &str, to: &str| s.replacen(from, to, 1).into_bytes();
            match rng.below(10) {
                0 => bytes.truncate(rng.below(bytes.len())),
                1 => {
                    for _ in 0..1 + rng.below(3) {
                        let at = rng.below(bytes.len());
                        bytes[at] ^= 1 << rng.below(8);
                    }
                }
                2 => {
                    let at = rng.below(bytes.len());
                    bytes[at] = rng.pick(b"\"{}[],:0-e9.n\\");
                }
                3 => {
                    // a key from a newer version is tolerated: the op reads the same
                    let extended = good.replacen('{', "{\"zz_future\":[1,{\"a\":null}],", 1);
                    if !whole {
                        let back: Op =
                            serde_json::from_str(&extended).expect("an unknown key is tolerated");
                        assert_eq!(back, op);
                    }
                    bytes = extended.into_bytes();
                }
                4 => bytes = swap(&good, "\"field\":\"", "\"field\":\"Future"),
                5 => {
                    let to =
                        rng.pick(&["{\"Merge\":", "{\"Set\":", "{\"Remove\":", "{\"Create\":"]);
                    let from = rng.pick(&["{\"Set\":", "{\"Create\":", "{\"Remove\":"]);
                    bytes = swap(&good, from, to);
                }
                6 => {
                    let to = rng.pick(&[
                        "\"counter\":-1",
                        "\"counter\":1e309",
                        "\"counter\":18446744073709551616",
                        "\"counter\":\"7\"",
                        "\"counter\":9223372036854775808",
                        "\"counter\":4611686018427387905",
                        "\"counter\":0.5",
                        "\"counter\":null",
                    ]);
                    bytes = swap(&good, "\"counter\":", &format!("{to},\"was\":"));
                }
                7 => {
                    let names = [
                        "{\"Text\":",
                        "{\"Number\":",
                        "{\"Flag\":",
                        "{\"Ref\":",
                        "{\"Point\":",
                        "{\"Path\":",
                        "{\"Map\":",
                        "{\"Anchored\":",
                    ];
                    let from = rng.pick(&names);
                    let to = rng.pick(&names);
                    bytes = swap(&good, from, to);
                }
                8 => {
                    bytes = swap(
                        &good,
                        "\"stamp\":",
                        "\"stamp\":{\"counter\":1,\"actor\":1},\"stamp\":",
                    )
                }
                _ => {
                    let at = rng.below(bytes.len());
                    let junk =
                        rng.pick(&["\u{FFFF}", "\\u0000", "1e400", "-0", "[]", "\"\\ud800\""]);
                    bytes.splice(at..at, junk.bytes());
                }
            }
            damaged = String::from_utf8_lossy(&bytes).into_owned();
            let ops: Vec<Op> = if whole {
                serde_json::from_slice::<Vec<Op>>(&bytes).unwrap_or_default()
            } else {
                serde_json::from_slice::<Op>(&bytes).into_iter().collect()
            };
            let any = !ops.is_empty();
            for op in &ops {
                let before = doc.clone();
                let rev = doc.revision();
                if doc.apply(op).is_err() {
                    assert!(
                        doc == before && doc.revision() == rev,
                        "a refusal changed the document"
                    );
                }
            }
            consistent(&doc);
            any
        }));
        match out {
            Ok(true) => parsed += 1,
            Ok(false) => unparsed += 1,
            Err(_) => panic!("case {case} (FUZZ_SEED={seed}) failed on {damaged}"),
        }
    }
    assert!(
        parsed > 100 && unparsed > 100,
        "{parsed} damaged ops parsed, {unparsed} refused"
    );
}

// ---- found by the fuzzer (2026-12-24), fixed: minimal repros

fn station(id: Id, counter: u64, actor: u64) -> Op {
    Op {
        stamp: Stamp {
            counter,
            actor: ActorId(actor),
        },
        action: Action::Create {
            id,
            kind: Kind::Station,
        },
    }
}

/// An op stamped exactly at `MAX_COUNTER` used to drag the clock to the ceiling, so every later local edit was
/// refused. Another editor's op above `FOLLOW_LIMIT` is applied but no longer followed.
#[test]
fn a_clock_at_the_ceiling_still_edits() {
    let mut d = Document::new(ActorId(1));
    d.apply(&station(Id::from_u128(1), MAX_COUNTER, 2))
        .expect("the ceiling itself is allowed");
    let probe = Id::from_u128(2);
    assert!(
        d.edit(vec![Action::Create {
            id: probe,
            kind: Kind::Station
        }])
        .is_ok(),
        "after seeing an op at MAX_COUNTER the document can no longer edit"
    );
}

/// An edit with more actions than the clock has room for used to apply the first and refuse the rest; it is now refused
/// whole. (The editor's own op puts its clock one tick below the ceiling.)
#[test]
fn an_edit_just_below_the_ceiling_is_all_or_nothing() {
    let probe = Id::from_u128(2);
    let mut d = Document::new(ActorId(1));
    d.apply(&station(Id::from_u128(1), MAX_COUNTER - 1, 1))
        .unwrap();
    let before = d.clone();
    let got = d.edit(vec![
        Action::Create {
            id: probe,
            kind: Kind::Station,
        },
        Action::Set {
            id: probe,
            field: Field::StationLabel,
            value: Value::Text("A".into()),
        },
    ]);
    assert_eq!(got.map(|_| ()), Err(ApplyError::ClockOutOfRange));
    assert!(
        d == before,
        "a refused edit must change nothing (all or nothing)"
    );
    // one action still fits
    d.edit(vec![Action::Create {
        id: probe,
        kind: Kind::Station,
    }])
    .expect("the last tick is usable");
}

/// Two ops that disagree about an id's kind used to diverge (the first to arrive claimed the id). Both are kept now and
/// the live one shows (then the lower kind), on every copy.
#[test]
fn ops_that_disagree_about_an_ids_kind_still_converge() {
    let id = Id::from_u128(7);
    let shot = Op {
        stamp: Stamp {
            counter: 1,
            actor: ActorId(1),
        },
        action: Action::Create {
            id,
            kind: Kind::Shot,
        },
    };
    let label = Op {
        stamp: Stamp {
            counter: 2,
            actor: ActorId(2),
        },
        action: Action::Set {
            id,
            field: Field::StationLabel,
            value: Value::Text("A1".into()),
        },
    };
    let (mut a, mut b) = (Document::new(ActorId(8)), Document::new(ActorId(9)));
    let _ = a.apply(&shot);
    let _ = a.apply(&label);
    let _ = b.apply(&label);
    let _ = b.apply(&shot);
    assert!(
        a == b,
        "the order of delivery decided which kind the id has"
    );
    assert_eq!(
        a.entity(id).map(|e| e.kind()),
        Some(Kind::Shot),
        "the live kind shows"
    );
    let back = fresh(3, &a.snapshot());
    assert!(back == a, "the snapshot keeps the ops set aside");
}

/// Two different ops with the same stamp (a forged or damaged op, or two devices sharing an actor) used to keep
/// whichever arrived first; the tie is now settled by content.
#[test]
fn two_different_ops_with_one_stamp_still_converge() {
    let id = Id::from_u128(7);
    let set = |text: &str| Op {
        stamp: Stamp {
            counter: 5,
            actor: ActorId(1),
        },
        action: Action::Set {
            id,
            field: Field::StationLabel,
            value: Value::Text(text.into()),
        },
    };
    let (x, y) = (set("x"), set("y"));
    let (mut a, mut b) = (Document::new(ActorId(8)), Document::new(ActorId(9)));
    a.apply(&x).unwrap();
    a.apply(&y).unwrap();
    b.apply(&y).unwrap();
    b.apply(&x).unwrap();
    assert!(a == b, "the order of delivery decided the label");
}

/// A Create or Remove stamped exactly `Stamp::ZERO` used to leave an invisible entity the snapshot dropped. No editor
/// makes that stamp (it means "never set"), so such an op is refused and the document is unchanged.
#[test]
fn a_zero_stamp_op_is_refused() {
    let mut d = Document::new(ActorId(1));
    let id = Id::from_u128(7);
    for action in [
        Action::Remove {
            id,
            kind: Kind::Shot,
        },
        Action::Create {
            id,
            kind: Kind::Shot,
        },
    ] {
        assert_eq!(
            d.apply(&Op {
                stamp: Stamp::ZERO,
                action
            }),
            Err(ApplyError::ClockOutOfRange)
        );
    }
    assert!(d == Document::new(ActorId(2)) && d.snapshot().is_empty());
}
