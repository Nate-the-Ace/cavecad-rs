//! Repairing damaged changes one at a time (`cave_oplog::repair`): what a recovery sets aside, and each way of getting
//! a change back, from the surest to the least sure. Run against both stores where a store is involved.

use cave_doc::{Action, ActorId, Document, Field, Kind, Op, Value};
use cave_id::{IdSource, SeqIds};
use cave_oplog::repair::{
    DEFAULT_WORK, accept_as_read, open_parts, repair_by_hash, settle, sound_rows_missing_from,
};
use cave_oplog::{
    AppendCtx, Decoded, Keep, MemoryOpStore, OpRow, OpStore, TxnBatch, Upcasters, decode_row,
    encode, init_store, load_report, recover, seal, verify,
};
use cave_sqlite::CaveFile;
use pollster::block_on;

fn ctx() -> AppendCtx {
    AppendCtx {
        recorded_at: Some(1_700_000_000_000),
    }
}

/// A cave saved four times (a station and its label each time), as an image, with the document it holds.
fn saved_four_times() -> (String, Document) {
    let s = MemoryOpStore::new();
    block_on(init_store(&s, "cave-1", "Pitfall", "test")).unwrap();
    let mut d = Document::new(ActorId(7));
    let mut ids = SeqIds::new(1);
    for k in 0..4 {
        let id = ids.next_id();
        d.edit(vec![
            Action::Create {
                id,
                kind: Kind::Station,
            },
            Action::Set {
                id,
                field: Field::StationLabel,
                value: Value::Text(format!("STATION-{k}")),
            },
        ])
        .unwrap();
        let ops: Vec<Op> = d.take_outbox();
        block_on(s.append_txn(&TxnBatch::from_ops(&ops, "draw", "map").unwrap(), &ctx())).unwrap();
        block_on(seal(&s, &ctx())).unwrap();
    }
    (s.to_image(), d)
}

/// The same document read back by another editor (what a load gives).
fn as_loaded(d: &Document) -> Document {
    let mut want = Document::new(ActorId(2));
    for op in d.snapshot() {
        want.apply(&op).unwrap();
    }
    want
}

fn a_row() -> OpRow {
    let mut d = Document::new(ActorId(0x1F_2E3D_4C5B));
    let id = SeqIds::new(3).next_id();
    d.edit(vec![
        Action::Create {
            id,
            kind: Kind::Station,
        },
        Action::Set {
            id,
            field: Field::StationLabel,
            value: Value::Text("Stream crawl – côté nord".into()),
        },
    ])
    .unwrap();
    encode(&d.take_outbox()[1])
}

#[test]
fn a_recovery_sets_the_damaged_changes_aside_where_they_can_be_worked_on() {
    let (image, _) = saved_four_times();
    let hurt = MemoryOpStore::from_image(&image.replace("STATION-2", "STATION-X")).unwrap();
    // into each kind of store
    let m = MemoryOpStore::new();
    block_on(recover(&hurt, &m, Keep::Readable, &ctx())).unwrap();
    let f = CaveFile::memory("x").unwrap();
    block_on(recover(&hurt, &f, Keep::Readable, &ctx())).unwrap();
    for (which, parts) in [
        ("memory", block_on(open_parts(&m)).unwrap()),
        ("sqlite", block_on(open_parts(&f)).unwrap()),
    ] {
        assert_eq!(parts.len(), 1, "{which}");
        assert_eq!(
            (parts[0].actor, parts[0].clock),
            (7, 6),
            "{which}: the stamp of the damaged change"
        );
        assert!(
            parts[0].payload.contains("STATION-X"),
            "{which}: as it was read"
        );
        assert_eq!(parts[0].field, "StationLabel", "{which}");
    }
    assert!(
        block_on(verify(&m)).unwrap().ok(),
        "what is in the log itself is sound"
    );
    // rolling back promises a state the cave was in: nothing is left pending
    let back = MemoryOpStore::new();
    block_on(recover(&hurt, &back, Keep::LastGood, &ctx())).unwrap();
    assert!(block_on(open_parts(&back)).unwrap().is_empty());
}

#[test]
fn a_change_is_found_again_from_its_hash_when_the_damage_is_small() {
    let good = a_row();
    let hurt = |f: &dyn Fn(&mut OpRow)| {
        let mut r = good.clone();
        f(&mut r);
        assert_ne!(r.compute_hash().ok(), Some(r.op_hash), "the damage shows");
        r
    };
    // one flipped bit in the text
    let r = hurt(&|r| {
        let mut b = r.payload.clone().into_bytes();
        let at = r.payload.find("Stream").unwrap();
        b[at] ^= 0x04;
        r.payload = String::from_utf8(b).unwrap();
    });
    assert_eq!(
        repair_by_hash(&r, DEFAULT_WORK),
        Some(good.clone()),
        "a flipped bit"
    );
    // one byte replaced by another (S -> X is three bits)
    let r = hurt(&|r| r.payload = r.payload.replace("Stream", "Xtream"));
    assert_eq!(
        repair_by_hash(&r, DEFAULT_WORK),
        Some(good.clone()),
        "a replaced byte"
    );
    // a byte that no longer reads as text
    let r = hurt(&|r| r.payload = r.payload.replace("crawl", "cra\u{fffd}l"));
    assert_eq!(
        repair_by_hash(&r, DEFAULT_WORK),
        Some(good.clone()),
        "a lost character"
    );
    // the stamp, the field name, the object id
    let r = hurt(&|r| r.clock ^= 1 << 9);
    assert_eq!(
        repair_by_hash(&r, DEFAULT_WORK),
        Some(good.clone()),
        "the clock"
    );
    let r = hurt(&|r| r.actor ^= 1 << 33);
    assert_eq!(
        repair_by_hash(&r, DEFAULT_WORK),
        Some(good.clone()),
        "the editor"
    );
    let r = hurt(&|r| r.field = r.field.replace("Label", "Labem"));
    assert_eq!(
        repair_by_hash(&r, DEFAULT_WORK),
        Some(good.clone()),
        "the field name"
    );
    let r = hurt(&|r| {
        let mut b = r.target_id.clone().into_bytes();
        b[5] = if b[5] == b'0' { b'1' } else { b'0' };
        r.target_id = String::from_utf8(b).unwrap();
    });
    assert_eq!(
        repair_by_hash(&r, DEFAULT_WORK),
        Some(good.clone()),
        "the object id"
    );
    // which transaction it was grouped in is not part of what the hash covers, and is kept as read
    let mut regrouped = good.clone();
    regrouped.txn = 99;
    regrouped.payload = regrouped.payload.replace("Stream", "Xtream");
    assert_eq!(
        repair_by_hash(&regrouped, DEFAULT_WORK).map(|r| r.txn),
        Some(99)
    );
}

#[test]
fn what_the_hash_cannot_prove_is_not_guessed() {
    let good = a_row();
    // two separate bytes
    let mut two = good.clone();
    two.payload = two
        .payload
        .replace("Stream", "Xtream")
        .replace("crawl", "crewl");
    assert_eq!(
        repair_by_hash(&two, DEFAULT_WORK),
        None,
        "more than one byte"
    );
    // the hash itself: the content is fine, nothing can show it
    let mut hash = good.clone();
    hash.op_hash[3] ^= 0x10;
    assert_eq!(repair_by_hash(&hash, DEFAULT_WORK), None, "the hash");
    // out of work before the answer: no answer, not a wrong one
    let mut far = good.clone();
    far.payload = far.payload.replace("nord", "norD");
    assert_eq!(repair_by_hash(&far, 2_000), None, "not enough work allowed");
    assert_eq!(repair_by_hash(&far, DEFAULT_WORK), Some(good.clone()));
    // a sound row is given back as it is
    assert_eq!(repair_by_hash(&good, DEFAULT_WORK), Some(good));
}

#[test]
fn another_copy_gives_back_damaged_and_missing_changes_but_only_sound_ones() {
    let (image, authored) = saved_four_times();
    // this copy: one change damaged, and the fourth save's two rows gone altogether
    let mut v: serde_json::Value =
        serde_json::from_str(&image.replace("STATION-1", "STATION-X")).unwrap();
    v["ops"]
        .as_array_mut()
        .unwrap()
        .retain(|r| !matches!(r[0].as_u64(), Some(7 | 8)));
    let hurt = MemoryOpStore::from_image(&v.to_string()).unwrap();
    let ours = MemoryOpStore::new();
    let r = block_on(recover(&hurt, &ours, Keep::Readable, &ctx())).unwrap();
    assert_eq!((r.kept, r.damaged.len(), r.missing), (5, 1, 2));
    assert_eq!(
        block_on(ours.meta("recovered_missing")).unwrap().as_deref(),
        Some("2")
    );
    assert_eq!(block_on(open_parts(&ours)).unwrap().len(), 1);

    // an older copy (the first three saves), itself damaged elsewhere: it gives the row we lack, not its own bad one
    let mut old: serde_json::Value =
        serde_json::from_str(&image.replace("STATION-0", "STATION-Z")).unwrap();
    old["ops"]
        .as_array_mut()
        .unwrap()
        .retain(|r| r[0].as_u64().unwrap() <= 6);
    for (which, other) in [("memory", true), ("sqlite", false)] {
        let copy = MemoryOpStore::from_image(&old.to_string()).unwrap();
        let rows = if other {
            block_on(sound_rows_missing_from(&ours, &copy)).unwrap()
        } else {
            // the same copy as a SQLite file (which never took in its own damaged row)
            let file = CaveFile::memory("cave-1").unwrap();
            for t in block_on(OpStore::txns(&copy)).unwrap() {
                let rows = block_on(copy.read_ops(0))
                    .unwrap()
                    .into_iter()
                    .map(|(_, r)| r)
                    .filter(|r| (r.actor, r.txn) == (t.actor, t.txn))
                    .collect();
                block_on(file.append_txn(&TxnBatch { meta: t, rows }, &ctx())).unwrap();
            }
            block_on(sound_rows_missing_from(&ours, &file)).unwrap()
        };
        assert_eq!(rows.len(), 1, "{which}: only the change we lack");
        assert!(
            rows[0].payload.contains("STATION-1"),
            "{which}: whole again"
        );
    }

    // a newer whole copy gives everything back; put in, the cave is as authored and nothing is open
    let whole = MemoryOpStore::from_image(&image).unwrap();
    let rows = block_on(sound_rows_missing_from(&ours, &whole)).unwrap();
    assert_eq!(
        rows.len(),
        3,
        "the damaged change and the two that were gone"
    );
    for row in rows {
        block_on(
            ours.append_txn(
                &TxnBatch {
                    meta: block_on(OpStore::txns(&whole))
                        .unwrap()
                        .into_iter()
                        .find(|t| (t.actor, t.txn) == (row.actor, row.txn))
                        .unwrap(),
                    rows: vec![row],
                },
                &ctx(),
            ),
        )
        .unwrap();
    }
    assert!(
        block_on(open_parts(&ours)).unwrap().is_empty(),
        "restored: no longer open"
    );
    let (doc, load) = block_on(load_report(&ours, ActorId(2))).unwrap();
    assert!(load.incomplete.is_empty(), "{load:?}");
    assert_eq!(doc, as_loaded(&authored));
}

#[test]
fn a_damaged_change_repaired_by_its_hash_goes_back_where_it_belonged() {
    let (image, authored) = saved_four_times();
    // the second save's label, damaged; two more saves were made after it
    let hurt = MemoryOpStore::from_image(&image.replace("STATION-1", "STATION-!")).unwrap();
    for which in ["memory", "sqlite"] {
        let m = MemoryOpStore::new();
        let f = CaveFile::memory("x").unwrap();
        if which == "memory" {
            block_on(recover(&hurt, &m, Keep::Readable, &ctx())).unwrap();
        } else {
            block_on(recover(&hurt, &f, Keep::Readable, &ctx())).unwrap();
        }
        let parts = if which == "memory" {
            block_on(open_parts(&m)).unwrap()
        } else {
            block_on(open_parts(&f)).unwrap()
        };
        let fixed = repair_by_hash(&parts[0], DEFAULT_WORK).expect("one byte");
        assert!(fixed.payload.contains("STATION-1"), "{which}");
        let batch = TxnBatch {
            meta: cave_oplog::TxnMeta {
                actor: fixed.actor,
                txn: fixed.txn,
                label: String::new(),
                detail: String::new(),
                scope: String::new(),
                grp: None,
                undoes: None,
                n_ops: 1,
                recorded_at: None,
            },
            rows: vec![fixed],
        };
        let (doc, open, sound) = if which == "memory" {
            block_on(m.append_txn(&batch, &ctx())).unwrap();
            (
                block_on(load_report(&m, ActorId(2))).unwrap(),
                block_on(open_parts(&m)).unwrap().len(),
                block_on(verify(&m)).unwrap().bad_rows.len(),
            )
        } else {
            block_on(f.append_txn(&batch, &ctx())).unwrap();
            (
                block_on(load_report(&f, ActorId(2))).unwrap(),
                block_on(open_parts(&f)).unwrap().len(),
                block_on(verify(&f)).unwrap().bad_rows.len(),
            )
        };
        assert!(doc.1.incomplete.is_empty(), "{which}: {:?}", doc.1);
        assert_eq!(
            doc.0,
            as_loaded(&authored),
            "{which}: the cave is exactly as it was authored, later saves included"
        );
        assert_eq!((open, sound), (0, 0), "{which}: nothing open, nothing bad");
    }
}

#[test]
fn content_that_still_reads_can_be_accepted_and_what_does_not_cannot() {
    let good = a_row();
    // damaged beyond what the hash can find, but still a change
    let mut reads = good.clone();
    reads.payload = reads.payload.replace("Stream crawl", "Xtream crewl");
    let taken = accept_as_read(&reads).expect("it still reads as a change");
    assert_eq!(
        taken.compute_hash().ok(),
        Some(taken.op_hash),
        "it carries the hash of what it now says"
    );
    assert_ne!(taken.op_hash, good.op_hash, "which is not the original's");
    assert!(matches!(
        decode_row(&taken, &Upcasters::builtin()),
        Decoded::Known(_)
    ));
    assert_eq!(
        (taken.actor, taken.clock),
        (good.actor, good.clock),
        "under the same stamp"
    );
    // no longer a change at all
    let mut broken = good.clone();
    broken.payload = broken.payload.replace("{\"v\"", "{\"q\"");
    assert_eq!(accept_as_read(&broken), None);
    let mut cut = good.clone();
    cut.payload.truncate(9);
    assert_eq!(accept_as_read(&cut), None);
    let mut field = good;
    field.field = "NoSuchField".into();
    assert_eq!(accept_as_read(&field), None);
}

#[test]
fn a_change_dealt_with_by_hand_is_no_longer_open() {
    let (image, _) = saved_four_times();
    let hurt = MemoryOpStore::from_image(
        &image
            .replace("STATION-1", "STATION-X")
            .replace("STATION-3", "STATION-Y"),
    )
    .unwrap();
    for which in ["memory", "sqlite"] {
        let m = MemoryOpStore::new();
        let f = CaveFile::memory("x").unwrap();
        let run = |keys: Option<(u64, u64)>| -> Vec<(u64, u64)> {
            if which == "memory" {
                if let Some(k) = keys {
                    block_on(settle(&m, k)).unwrap();
                }
                block_on(open_parts(&m)).unwrap()
            } else {
                if let Some(k) = keys {
                    block_on(settle(&f, k)).unwrap();
                }
                block_on(open_parts(&f)).unwrap()
            }
            .iter()
            .map(|r| (r.actor, r.clock))
            .collect()
        };
        if which == "memory" {
            block_on(recover(&hurt, &m, Keep::Readable, &ctx())).unwrap();
        } else {
            block_on(recover(&hurt, &f, Keep::Readable, &ctx())).unwrap();
        }
        assert_eq!(
            run(None),
            vec![(7, 4), (7, 8)],
            "{which}: both open, oldest first"
        );
        assert_eq!(run(Some((7, 4))), vec![(7, 8)], "{which}");
        assert_eq!(
            run(Some((7, 4))),
            vec![(7, 8)],
            "{which}: settling twice changes nothing"
        );
        assert_eq!(run(Some((7, 8))), vec![], "{which}");
    }
}

#[test]
fn rows_that_lost_their_number_are_all_kept() {
    // Damage can zero a row's number, or leave two rows with the same one, while their content is whole. A row's number
    // is only where it sat in the file: none of them may be dropped for it.
    let (image, authored) = saved_four_times();
    let mut v: serde_json::Value = serde_json::from_str(&image).unwrap();
    {
        let ops = v["ops"].as_array_mut().unwrap();
        // rows 5, 6 and 7 all read back as number 0; row 8 reads as number 2 (which another row has)
        for (i, n) in [(4, 0), (5, 0), (6, 0), (7, 2)] {
            ops[i][0] = serde_json::json!(n);
        }
    }
    let hurt = MemoryOpStore::from_image(&v.to_string()).unwrap();
    assert_eq!(
        block_on(hurt.read_ops(0)).unwrap().len(),
        8,
        "every row is still there"
    );
    for keep in [Keep::Readable, Keep::LastGood] {
        let into = MemoryOpStore::new();
        let r = block_on(recover(&hurt, &into, keep, &ctx())).unwrap();
        assert_eq!(
            (r.kept, r.damaged.len(), r.missing, r.after),
            (8, 0, 0, 0),
            "{keep:?}: nothing is lost, and nothing is called missing"
        );
        let (doc, load) = block_on(load_report(&into, ActorId(2))).unwrap();
        assert!(load.incomplete.is_empty(), "{load:?}");
        assert_eq!(doc, as_loaded(&authored), "{keep:?}: the cave is whole");
    }
}
