//! Property tests: random op sequences, shuffled, duplicated and delivered late through two stores, must always give
//! the same cave and the same set hash; and the old JSON path and the SQL path must agree.

use cave_doc::{Action, ActorId, Document, Field, Kind, Op, Stamp, Value};
use cave_id::Id;
use cave_oplog::{
    AppendCtx, MemoryOpStore, OpStore, append_ops, load_document, ops_from_json, ops_to_json, seal,
};
use cave_sqlite::CaveFile;
use pollster::block_on;
use proptest::prelude::*;

fn id_of(n: u8) -> Id {
    Id::from_name(&format!("prop-{n}"))
}

fn op_strategy() -> impl Strategy<Value = Op> {
    (
        1u64..=4,
        1u64..=60,
        0u8..6,
        0u8..4,
        "[a-z]{0,6}",
        any::<bool>(),
    )
        .prop_map(|(actor, clock, who, what, text, flag)| {
            let id = id_of(who);
            let action = match what {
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
                    value: Value::Text(text),
                },
                _ => Action::Set {
                    id,
                    field: Field::StationBenchmark,
                    value: Value::Flag(flag),
                },
            };
            Op {
                stamp: Stamp {
                    counter: clock,
                    actor: ActorId(actor),
                },
                action,
            }
        })
}

/// One op per stamp: the engine ticks its clock once per action, so a stamp names one op (a clash is the quarantined case).
fn unique(ops: Vec<Op>) -> Vec<Op> {
    let mut seen = std::collections::BTreeSet::new();
    ops.into_iter().filter(|o| seen.insert(o.stamp)).collect()
}

fn shuffled(mut v: Vec<Op>, seed: u64) -> Vec<Op> {
    let mut s = seed | 1;
    for i in (1..v.len()).rev() {
        s = s
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        v.swap(i, (s >> 33) as usize % (i + 1));
    }
    v
}

fn mem() -> MemoryOpStore {
    let m = MemoryOpStore::new();
    block_on(cave_oplog::init_store(&m, "prop", "", "")).unwrap();
    m
}

fn ctx() -> AppendCtx {
    AppendCtx::default()
}

fn state(store: &impl OpStore) -> (Document, String) {
    block_on(seal(store, &ctx())).unwrap();
    let h = block_on(store.meta("set_hash"))
        .unwrap()
        .unwrap_or_default();
    (block_on(load_document(store, ActorId(99))).unwrap(), h)
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(300))]

    #[test]
    fn any_order_any_repeats_and_late_delivery_give_the_same_cave(raw in prop::collection::vec(op_strategy(), 1..120), seed in any::<u64>()) {
        let ops = unique(raw);
        let reference = mem();
        block_on(append_ops(&reference, &ops, &ctx())).unwrap();
        let (doc, hash) = state(&reference);

        // shuffled, with duplicates
        let mut messy = shuffled(ops.clone(), seed);
        messy.extend(shuffled(ops.clone(), seed.wrapping_add(1)).into_iter().take(ops.len() / 2));
        let b = mem();
        block_on(append_ops(&b, &messy, &ctx())).unwrap();
        let (doc_b, hash_b) = state(&b);
        prop_assert_eq!(&doc_b, &doc);
        prop_assert_eq!(&hash_b, &hash);

        // two copies that each saw part of the work, exchanging batches in random order until both have it all
        let (a, c) = (mem(), mem());
        let mixed = shuffled(ops.clone(), seed.wrapping_add(2));
        let cut = mixed.len() / 2;
        block_on(append_ops(&a, &mixed[..cut], &ctx())).unwrap();
        block_on(append_ops(&c, &mixed[cut / 2..], &ctx())).unwrap();
        let from_a: Vec<Op> = mixed[..cut].to_vec();
        let from_c: Vec<Op> = mixed[cut / 2..].to_vec();
        for chunk in shuffled(from_c, seed.wrapping_add(3)).chunks(5) {
            block_on(append_ops(&a, chunk, &ctx())).unwrap();
        }
        for chunk in shuffled(from_a, seed.wrapping_add(4)).chunks(7) {
            block_on(append_ops(&c, chunk, &ctx())).unwrap();
        }
        let (doc_a, hash_a) = state(&a);
        let (doc_c, hash_c) = state(&c);
        prop_assert_eq!(&doc_a, &doc);
        prop_assert_eq!(&doc_c, &doc);
        prop_assert_eq!(&hash_a, &hash);
        prop_assert_eq!(&hash_c, &hash);
    }

    #[test]
    fn the_json_path_and_the_sql_path_agree(raw in prop::collection::vec(op_strategy(), 1..120)) {
        let ops = unique(raw);
        // the old path: ops as JSON, applied one by one
        let mut direct = Document::new(ActorId(99));
        for op in ops_from_json(&ops_to_json(&ops)).unwrap() {
            direct.apply(&op).unwrap();
        }
        // the SQL path: into a file, packed, opened again
        let f = CaveFile::memory("prop").unwrap();
        block_on(append_ops(&f, &ops, &ctx())).unwrap();
        let again = CaveFile::from_bytes(&f.to_file_bytes().unwrap()).unwrap();
        let sql = block_on(load_document(&again, ActorId(99))).unwrap();
        prop_assert_eq!(&direct, &sql);
        prop_assert_eq!(sorted(direct.snapshot()), sorted(sql.snapshot()));
    }
}

fn sorted(ops: Vec<Op>) -> Vec<String> {
    let mut v: Vec<String> = ops.iter().map(|o| format!("{o:?}")).collect();
    v.sort();
    v
}
