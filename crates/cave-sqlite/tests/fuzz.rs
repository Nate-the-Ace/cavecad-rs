//! A corruption fuzzer. Starting from the museum's golden files it breaks the file in many ways; whatever it does, opening
//! must never panic, hang or lose what is intact: the outcome is a refusal with a sentence, or a cave plus warnings.

use cave_doc::ActorId;
use cave_oplog::{MemoryOpStore, OpStore, load_report, verify};
use cave_sqlite::CaveFile;
use pollster::block_on;
use std::panic::{AssertUnwindSafe, catch_unwind};

fn golden() -> Vec<u8> {
    std::fs::read(format!(
        "{}/tests/museum/v2/PlumblinePit.cavecad",
        env!("CARGO_MANIFEST_DIR")
    ))
    .unwrap()
}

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
}

#[test]
fn a_damaged_container_never_panics() {
    let seed = std::env::var("FUZZ_SEED")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(7);
    let mut rng = Rng(seed);
    let good = golden();
    let (mut refused, mut opened) = (0, 0);
    for case in 0..1500 {
        let mut bytes = good.clone();
        match rng.below(4) {
            0 => {
                for _ in 0..1 + rng.below(8) {
                    let at = rng.below(bytes.len());
                    bytes[at] ^= 1 << rng.below(8);
                }
            }
            1 => bytes.truncate(rng.below(bytes.len())),
            2 => {
                let at = rng.below(bytes.len().min(64));
                bytes[at] = rng.next() as u8;
            }
            _ => {
                let at = rng.below(bytes.len());
                bytes.splice(at..at, [rng.next() as u8; 3]);
            }
        }
        let out = catch_unwind(AssertUnwindSafe(|| match CaveFile::from_bytes(&bytes) {
            Ok(f) => {
                let _ = block_on(load_report(&f, ActorId(1)));
                let _ = block_on(verify(&f));
                true
            }
            Err(e) => {
                assert!(!e.to_string().is_empty());
                false
            }
        }));
        match out {
            Ok(true) => opened += 1,
            Ok(false) => refused += 1,
            Err(_) => panic!("case {case} (seed {seed}) panicked"),
        }
    }
    assert!(refused > 0, "some damage must be noticed ({opened} opened)");
}

#[test]
fn a_damaged_image_is_refused_or_found_by_verify_never_a_panic() {
    let f = CaveFile::from_bytes(&golden()).unwrap();
    let image = f.to_image().unwrap().to_image();
    let mut rng = Rng(11);
    for case in 0..800 {
        let mut text = image.clone().into_bytes();
        for _ in 0..1 + rng.below(4) {
            let at = rng.below(text.len());
            match rng.below(3) {
                0 => text[at] = b'0' + (rng.next() % 10) as u8,
                1 => text[at] = b'"',
                _ => {
                    text.remove(at);
                }
            }
        }
        let text = String::from_utf8_lossy(&text).into_owned();
        let out = catch_unwind(AssertUnwindSafe(|| {
            if let Ok(m) = MemoryOpStore::from_image(&text) {
                let _ = block_on(verify(&m));
                let _ = block_on(load_report(&m, ActorId(1)));
                let _ = block_on(m.read_ops(0));
            }
        }));
        assert!(out.is_ok(), "case {case} panicked");
    }
}

// ---- damage, then recovery and repair: whatever is done to the file, nothing sound is lost and nothing is invented

mod repair_fuzz {
    use super::Rng;
    use cave_doc::{Action, ActorId, Document, Field, Kind, Op, Value};
    use cave_id::{Id, IdSource, SeqIds};
    use cave_oplog::bench::Bench;
    use cave_oplog::repair::DEFAULT_WORK;
    use cave_oplog::{
        AppendCtx, Keep, MemoryOpStore, OpStore, TxnBatch, init_store, load_report, recover, seal,
        verify,
    };
    use cave_sqlite::CaveFile;
    use pollster::block_on;
    use std::collections::BTreeMap;
    use std::panic::{AssertUnwindSafe, catch_unwind};

    fn ctx() -> AppendCtx {
        AppendCtx {
            recorded_at: Some(1_700_000_000_000),
        }
    }

    /// A cave saved many times: a station and its label each save, and now and then a label changed again.
    fn cave(saves: usize) -> (String, Vec<Id>) {
        let s = MemoryOpStore::new();
        block_on(init_store(&s, "cave-fuzz", "Fuzz", "test")).unwrap();
        let mut d = Document::new(ActorId(7));
        let mut ids = SeqIds::new(1);
        let mut stations = Vec::new();
        for k in 0..saves {
            let id = ids.next_id();
            let mut actions = vec![
                Action::Create {
                    id,
                    kind: Kind::Station,
                },
                Action::Set {
                    id,
                    field: Field::StationLabel,
                    value: Value::Text(format!("STATION-{k}")),
                },
            ];
            if k % 5 == 4 {
                actions.push(Action::Set {
                    id: stations[k - 3],
                    field: Field::StationLabel,
                    value: Value::Text(format!("RENAMED-{k}")),
                });
            }
            d.edit(actions).unwrap();
            let ops: Vec<Op> = d.take_outbox();
            block_on(s.append_txn(&TxnBatch::from_ops(&ops, "draw", "map").unwrap(), &ctx()))
                .unwrap();
            if k % 4 == 3 {
                block_on(seal(&s, &ctx())).unwrap();
            }
            stations.push(id);
        }
        (s.to_image(), stations)
    }

    fn labels(doc: &Document, stations: &[Id]) -> Vec<String> {
        stations
            .iter()
            .map(|id| match doc.entity(*id) {
                None => "(none)".into(),
                Some(e) => e.text(Field::StationLabel),
            })
            .collect()
    }

    /// A row by what it is: who made it, when, and the whole of its content.
    type Sig = (u64, u64, [u8; 32], String, String, String, String);

    fn rows_of<S: OpStore>(store: &S) -> BTreeMap<(u64, u64), Sig> {
        block_on(store.read_ops(0))
            .unwrap()
            .into_iter()
            .map(|(_, r)| {
                (
                    (r.actor, r.clock),
                    (
                        r.actor,
                        r.clock,
                        r.op_hash,
                        r.kind,
                        r.field,
                        r.target_id,
                        r.payload,
                    ),
                )
            })
            .collect()
    }

    /// Damages some rows of an image the ways a failing disk leaves them once the pages are read back: content changed
    /// by one character or by many, a hash changed, a row gone, a row that lost its number or took another's. Returns
    /// the image and the `(actor, clock)` of every row touched.
    fn damage(image: &str, rng: &mut Rng) -> (String, Vec<(u64, u64)>) {
        let mut v: serde_json::Value = serde_json::from_str(image).unwrap();
        let ops = v["ops"].as_array_mut().unwrap();
        let mut touched = Vec::new();
        let key = |r: &serde_json::Value| {
            (
                r[1].as_str().unwrap().parse::<u64>().unwrap(),
                r[2].as_str().unwrap().parse::<u64>().unwrap(),
            )
        };
        for _ in 0..1 + rng.below(6) {
            if ops.is_empty() {
                break;
            }
            let at = rng.below(ops.len());
            let k = key(&ops[at]);
            if touched.contains(&k) {
                continue;
            }
            touched.push(k);
            match rng.below(6) {
                0 => {
                    // one character of the content (the hash search can find it)
                    let mut p = ops[at][8].as_str().unwrap().as_bytes().to_vec();
                    let i = rng.below(p.len());
                    p[i] = if p[i] == b'Z' { b'Y' } else { b'Z' };
                    ops[at][8] = String::from_utf8_lossy(&p).into_owned().into();
                }
                1 => {
                    // a burst of garbage in the content
                    let mut p = ops[at][8].as_str().unwrap().as_bytes().to_vec();
                    let i = rng.below(p.len());
                    for b in p.iter_mut().skip(i).take(2 + rng.below(12)) {
                        *b = 0x21 + (rng.next() % 90) as u8;
                    }
                    ops[at][8] = String::from_utf8_lossy(&p).into_owned().into();
                }
                2 => {
                    // the hash itself
                    let mut h = ops[at][9].as_str().unwrap().as_bytes().to_vec();
                    let i = rng.below(h.len());
                    h[i] = if h[i] == b'0' { b'1' } else { b'0' };
                    ops[at][9] = String::from_utf8(h).unwrap().into();
                }
                3 => {
                    ops.remove(at);
                }
                4 => ops[at][0] = 0.into(), // sound, but its number is lost
                _ => {
                    // sound, but it carries another row's number
                    let other = rng.below(ops.len());
                    ops[at][0] = ops[other][0].clone();
                }
            }
        }
        (v.to_string(), touched)
    }

    fn run<S: OpStore>(which: &str, fresh: impl Fn() -> S, cases: usize, seed: u64) {
        let (image, stations) = cave(40);
        let whole = MemoryOpStore::from_image(&image).unwrap();
        let original = rows_of(&whole);
        let (whole_doc, _) = block_on(load_report(&whole, ActorId(2))).unwrap();
        let want = labels(&whole_doc, &stations);
        let mut rng = Rng(seed);
        let (mut healed_by_hash, mut needed_copy) = (0, 0);
        for case in 0..cases {
            let (hurt_image, touched) = damage(&image, &mut rng);
            let out = catch_unwind(AssertUnwindSafe(|| {
                let hurt = MemoryOpStore::from_image(&hurt_image).unwrap();
                let store = fresh();
                block_on(recover(&hurt, &store, Keep::Readable, &ctx())).unwrap();

                // nothing invented: every row kept is a row of the cave, exactly as it was written
                let kept = rows_of(&store);
                for (k, row) in &kept {
                    assert_eq!(
                        original.get(k),
                        Some(row),
                        "{which} case {case}: a row that was never written was kept"
                    );
                }
                // nothing sound lost: every row the damage did not touch is still there
                for k in original.keys() {
                    assert!(
                        kept.contains_key(k) || touched.contains(k),
                        "{which} case {case}: the sound row {k:?} was lost"
                    );
                }
                assert!(
                    block_on(verify(&store)).unwrap().bad_rows.is_empty(),
                    "{which} case {case}: a damaged row was kept"
                );
                let (mut doc, _) = block_on(load_report(&store, ActorId(2))).unwrap();

                // the hash search proves what it finds: after it, still nothing that was never written
                let mut bench = Bench::new();
                let by_hash = block_on(bench.try_hash(&store, DEFAULT_WORK)).unwrap();
                if by_hash > 0 {
                    block_on(bench.put_back(&store, &mut doc, &ctx())).unwrap();
                    for (k, row) in &rows_of(&store) {
                        assert_eq!(
                            original.get(k),
                            Some(row),
                            "{which} case {case}: the hash search put back a wrong row"
                        );
                    }
                }

                // a whole copy of the cave gives back everything: the same rows, the same cave
                let from_copy = block_on(bench.from_copy(&store, &whole, "a copy")).unwrap();
                if from_copy > 0 {
                    block_on(bench.put_back(&store, &mut doc, &ctx())).unwrap();
                }
                assert_eq!(
                    rows_of(&store),
                    original,
                    "{which} case {case}: the repaired cave's changes are not the original's"
                );
                assert!(
                    block_on(verify(&store)).unwrap().bad_rows.is_empty(),
                    "{which} case {case}"
                );
                assert_eq!(
                    labels(&doc, &stations),
                    want,
                    "{which} case {case}: the open cave"
                );
                let (again, load) = block_on(load_report(&store, ActorId(2))).unwrap();
                assert!(
                    load.incomplete.is_empty() && load.rejected.is_empty(),
                    "{which} case {case}: {load:?}"
                );
                assert_eq!(
                    labels(&again, &stations),
                    want,
                    "{which} case {case}: read back"
                );
                (by_hash, from_copy)
            }));
            match out {
                Ok((h, c)) => {
                    healed_by_hash += h;
                    needed_copy += c;
                }
                Err(e) => std::panic::resume_unwind(Box::new(format!(
                    "{which} case {case} (seed {seed}): {}",
                    e.downcast_ref::<String>()
                        .cloned()
                        .or_else(|| e.downcast_ref::<&str>().map(|s| s.to_string()))
                        .unwrap_or_default()
                ))),
            }
        }
        assert!(
            healed_by_hash > 0 && needed_copy > 0,
            "{which}: both ways were exercised ({healed_by_hash} by hash, {needed_copy} from the copy)"
        );
    }

    fn seed() -> u64 {
        std::env::var("FUZZ_SEED")
            .ok()
            .and_then(|s| s.parse().ok())
            .unwrap_or(23)
    }

    #[test]
    fn damage_then_repair_never_loses_or_invents_memory() {
        run("memory", MemoryOpStore::new, 400, seed());
    }

    #[test]
    fn damage_then_repair_never_loses_or_invents_sqlite() {
        run("sqlite", || CaveFile::memory("x").unwrap(), 120, seed());
    }
}
