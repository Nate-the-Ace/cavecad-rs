//! Recovering a damaged log: what can still be read is rebuilt into a new, sound log, either as much as possible or
//! rolled back to the last state the file can vouch for. Checked from both stores into both stores.

use cave_doc::{Action, ActorId, Document, Field, Kind, Op, Value};
use cave_id::{Id, IdSource, SeqIds};
use cave_oplog::{
    AppendCtx, Keep, MemoryOpStore, OpStore, TxnBatch, init_store, load_report, recover, seal,
    verify,
};
use cave_sqlite::CaveFile;
use pollster::block_on;

fn ctx() -> AppendCtx {
    AppendCtx {
        recorded_at: Some(1_700_000_000_000),
    }
}

/// A cave saved four times: each save adds a station and its label (one transaction of two ops) and a checkpoint.
/// Returns the log's image, the station ids, and the document after each save.
fn saved_four_times() -> (String, Vec<Id>, Vec<Document>) {
    let s = MemoryOpStore::new();
    block_on(init_store(&s, "cave-1", "Pitfall", "test")).unwrap();
    let mut d = Document::new(ActorId(7));
    let mut ids = SeqIds::new(1);
    let (mut stations, mut states) = (Vec::new(), Vec::new());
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
        stations.push(id);
        states.push(d.clone());
    }
    (s.to_image(), stations, states)
}

fn labels(doc: &Document, stations: &[Id]) -> Vec<Option<String>> {
    stations
        .iter()
        .map(|id| {
            doc.entity(*id)
                .map(|e| e.text(Field::StationLabel))
                .filter(|t| !t.is_empty())
        })
        .collect()
}

/// Recovers `image` with `keep` into each kind of store and hands the result to `check`.
fn into_both(image: &str, keep: Keep, check: impl Fn(&str, cave_oplog::Recovery, Document, bool)) {
    let from = MemoryOpStore::from_image(image).unwrap();
    let m = MemoryOpStore::new();
    let r = block_on(recover(&from, &m, keep, &ctx())).unwrap();
    let (doc, load) = block_on(load_report(&m, ActorId(2))).unwrap();
    assert!(
        load.incomplete.is_empty() && load.rejected.is_empty(),
        "memory: {load:?}"
    );
    assert_eq!(
        block_on(m.meta("cave_id")).unwrap(),
        None,
        "not the same cave any more"
    );
    assert_eq!(
        block_on(m.meta("recovered_from")).unwrap().as_deref(),
        Some("cave-1")
    );
    assert_eq!(
        block_on(m.meta("name")).unwrap().as_deref(),
        Some("Pitfall")
    );
    check("memory", r, doc, block_on(verify(&m)).unwrap().ok());

    let f = CaveFile::memory("x").unwrap();
    let r = block_on(recover(&from, &f, keep, &ctx())).unwrap();
    let (doc, load) = block_on(load_report(&f, ActorId(2))).unwrap();
    assert!(load.incomplete.is_empty(), "sqlite: {load:?}");
    check("sqlite", r, doc, block_on(verify(&f)).unwrap().ok());
}

#[test]
fn a_sound_log_recovers_whole_either_way() {
    let (image, stations, states) = saved_four_times();
    for keep in [Keep::Readable, Keep::LastGood] {
        into_both(&image, keep, |which, r, doc, sound| {
            assert_eq!(
                (r.kept, r.damaged.len(), r.after),
                (8, 0, 0),
                "{which} {keep:?}"
            );
            assert_eq!(
                labels(&doc, &stations),
                labels(&states[3], &stations),
                "{which}"
            );
            assert!(sound, "{which}: the new log checks out");
            if keep == Keep::LastGood {
                assert!(r.vouched, "{which}");
            }
        });
    }
}

#[test]
fn a_damaged_change_is_left_out_and_everything_else_readable_is_kept() {
    let (image, stations, _) = saved_four_times();
    // the third save's label was damaged on disk
    let hurt = image.replace("STATION-2", "STATION-X");
    assert!(
        !block_on(verify(&MemoryOpStore::from_image(&hurt).unwrap()))
            .unwrap()
            .ok()
    );
    into_both(&hurt, Keep::Readable, |which, r, doc, sound| {
        assert_eq!((r.kept, r.damaged.len(), r.after), (7, 1, 0), "{which}");
        assert_eq!(
            labels(&doc, &stations),
            vec![
                Some("STATION-0".into()),
                Some("STATION-1".into()),
                None, // the station is there (its create survived, and its transaction is applied), the label is lost
                Some("STATION-3".into()),
            ],
            "{which}"
        );
        assert!(doc.entity(stations[2]).is_some(), "{which}");
        assert!(sound, "{which}");
    });
}

#[test]
fn rolling_back_gives_the_cave_as_it_was_at_the_last_save_before_the_damage() {
    let (image, stations, states) = saved_four_times();
    let hurt = image.replace("STATION-2", "STATION-X");
    into_both(&hurt, Keep::LastGood, |which, r, doc, sound| {
        assert_eq!(
            r.up_to,
            Some(4),
            "{which}: the end of the second save's edit"
        );
        assert_eq!((r.kept, r.damaged.len()), (4, 1), "{which}");
        assert_eq!(
            r.after, 3,
            "{which}: sound changes after that point are left out, and counted"
        );
        assert_eq!(
            doc,
            {
                // (the same cave, read by another editor)
                let mut want = Document::new(ActorId(2));
                for op in states[1].snapshot() {
                    want.apply(&op).unwrap();
                }
                want
            },
            "{which}: exactly the cave after the second save"
        );
        assert_eq!(labels(&doc, &stations)[2..], [None, None], "{which}");
        assert!(sound, "{which}");
    });
}

#[test]
fn changes_that_went_missing_are_noticed_by_the_gap_in_the_numbering() {
    let (image, stations, _) = saved_four_times();
    // rows 5 and 6 (the third save) are gone from the table: every row left is sound, but the log is not whole
    let mut v: serde_json::Value = serde_json::from_str(&image).unwrap();
    v["ops"]
        .as_array_mut()
        .unwrap()
        .retain(|r| !matches!(r[0].as_u64(), Some(5 | 6)));
    let holed = v.to_string();
    into_both(&holed, Keep::LastGood, |which, r, doc, sound| {
        assert_eq!((r.up_to, r.kept, r.after), (Some(4), 4, 2), "{which}");
        assert_eq!(labels(&doc, &stations)[2..], [None, None], "{which}");
        assert!(sound, "{which}");
    });
    into_both(&holed, Keep::Readable, |which, r, doc, _| {
        assert_eq!((r.kept, r.damaged.len()), (6, 0), "{which}");
        assert_eq!(
            labels(&doc, &stations)[3],
            Some("STATION-3".into()),
            "{which}: what is left is all kept"
        );
    });
}

#[test]
fn rolling_back_never_stops_in_the_middle_of_an_edit() {
    let (image, stations, _) = saved_four_times();
    let mut v: serde_json::Value =
        serde_json::from_str(&image.replace("STATION-1", "STATION-X")).unwrap();
    v["checkpoints"] = serde_json::json!([]);
    into_both(&v.to_string(), Keep::LastGood, |which, r, doc, sound| {
        // row 4 is damaged; row 3 is the other half of the same edit and goes with it
        assert_eq!((r.up_to, r.vouched, r.kept), (Some(2), false, 2), "{which}");
        assert!(doc.entity(stations[1]).is_none(), "{which}");
        assert_eq!(
            labels(&doc, &stations),
            vec![Some("STATION-0".into()), None, None, None],
            "{which}"
        );
        assert!(sound, "{which}");
    });
}

#[test]
fn recovering_from_a_sqlite_file_reads_the_same() {
    let (image, stations, _) = saved_four_times();
    let hurt = MemoryOpStore::from_image(&image.replace("STATION-3", "STATION-X")).unwrap();
    // the damaged log as a SQLite file (rows are taken as they are; the file check is what names them)
    let file = CaveFile::memory("cave-1").unwrap();
    for t in block_on(OpStore::txns(&hurt)).unwrap() {
        let rows = block_on(hurt.read_ops(0))
            .unwrap()
            .into_iter()
            .map(|(_, r)| r)
            .filter(|r| (r.actor, r.txn) == (t.actor, t.txn))
            .collect();
        block_on(file.append_txn(&TxnBatch { meta: t, rows }, &ctx())).unwrap();
    }
    let into = MemoryOpStore::new();
    let r = block_on(recover(&file, &into, Keep::Readable, &ctx())).unwrap();
    // (the SQLite store refuses a row whose hash is wrong when it is appended, so the damaged one never got in)
    assert_eq!((r.kept, r.damaged.len()), (7, 0));
    let (doc, _) = block_on(load_report(&into, ActorId(2))).unwrap();
    assert_eq!(labels(&doc, &stations)[3], None);
}

#[test]
fn a_checkpoint_at_the_point_rolled_back_to_vouches_for_it() {
    let (image, _, _) = saved_four_times();
    // the file still has the checkpoint written by its second save (older builds wrote one at every save)
    let whole = MemoryOpStore::from_image(&image).unwrap();
    let rows = block_on(whole.read_ops(0)).unwrap();
    let mut sum = [0u8; 32];
    for (_, r) in rows.iter().take(4) {
        cave_oplog::canon::set_add(&mut sum, &r.op_hash);
    }
    let mut v: serde_json::Value =
        serde_json::from_str(&image.replace("STATION-2", "STATION-X")).unwrap();
    v["checkpoints"].as_array_mut().unwrap().insert(
        0,
        serde_json::json!([4, 4, cave_oplog::canon::hex(&sum), null]),
    );
    into_both(&v.to_string(), Keep::LastGood, |which, r, _, sound| {
        assert_eq!((r.up_to, r.vouched), (Some(4), true), "{which}");
        assert!(sound, "{which}");
    });
}
