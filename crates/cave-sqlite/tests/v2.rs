//! The v2 file: transactions, hashes, display metadata, carry-through of unknown data, hardening.

use cave_doc::{Action, ActorId, Document, Field, Kind, Op, Stamp, Value};
use cave_id::{IdSource, SeqIds};
use cave_oplog::{
    ActorRow, AppendCtx, Decoded, MemoryOpStore, OpStore, OplogError, TxnBatch, Upcasters, UserRow,
    append_ops, check_levels, decode_row, effective, load_document, load_report, plan_revert,
    save_document, seal, verify,
};
use cave_sqlite::CaveFile;
use pollster::block_on;

fn ctx(t: i64) -> AppendCtx {
    AppendCtx {
        recorded_at: Some(t),
    }
}

fn cave(name: &str) -> Document {
    let path = format!(
        "{}/../cave-survey/tests/golden/{name}.json",
        env!("CARGO_MANIFEST_DIR")
    );
    cave_fixture::from_shot_list(&std::fs::read_to_string(path).unwrap(), ActorId(1)).unwrap()
}

fn set(actor: u64, clock: u64, id: cave_id::Id, text: &str) -> Op {
    Op {
        stamp: Stamp {
            counter: clock,
            actor: ActorId(actor),
        },
        action: Action::Set {
            id,
            field: Field::StationLabel,
            value: Value::Text(text.into()),
        },
    }
}

fn create(actor: u64, clock: u64, id: cave_id::Id) -> Op {
    Op {
        stamp: Stamp {
            counter: clock,
            actor: ActorId(actor),
        },
        action: Action::Create {
            id,
            kind: Kind::Station,
        },
    }
}

fn file() -> CaveFile {
    CaveFile::memory("cave-v2").unwrap()
}

#[test]
fn the_file_is_hardened() {
    let f = file();
    assert_eq!(f.pragma("application_id").unwrap(), 0x4343_4144);
    assert_eq!(f.pragma("user_version").unwrap(), 2);
    assert_eq!(f.integrity_check().unwrap(), vec!["ok".to_string()]);
    let c = rusqlite::Connection::open_in_memory().unwrap();
    c.execute_batch(cave_oplog::SCHEMA_SQL).unwrap();
    // every table is STRICT
    let loose: i64 = c
        .query_row(
            "SELECT count(*) FROM sqlite_master WHERE type='table' AND name NOT LIKE 'sqlite_%' AND sql NOT LIKE '%STRICT%'",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(loose, 0);
    let ins = |kind: &str, payload: &str| {
        c.execute(
            "INSERT INTO cave_ops (actor, clock, txn, kind, target_id, payload, op_hash) VALUES (1, ?1, 1, ?2, 'x', ?3, zeroblob(32))",
            rusqlite::params![kind.len() as i64 + payload.len() as i64, kind, payload],
        )
    };
    assert!(ins("set", "{").is_err(), "json_valid");
    assert!(ins("Move", "{}").is_err(), "kind shape");
    assert!(
        ins("move", "{}").is_ok(),
        "a kind this version does not know is allowed"
    );
    assert!(
        c.execute("UPDATE cave_ops SET field='x'", []).is_err(),
        "append-only: no update"
    );
    assert!(
        c.execute("DELETE FROM cave_ops", []).is_err(),
        "append-only: no delete"
    );
    c.execute("INSERT INTO meta VALUES ('prune_token','1')", [])
        .unwrap();
    assert!(
        c.execute("DELETE FROM cave_ops", []).is_ok(),
        "only inside the prune transaction"
    );
}

#[test]
fn a_transaction_is_stored_whole_and_an_incomplete_one_is_held() {
    let id = SeqIds::new(1).next_id();
    let ops = [
        create(5, 10, id),
        set(5, 11, id, "A1"),
        set(5, 12, id, "A2"),
    ];
    let f = file();
    let b = TxnBatch::from_ops(&ops, "draw-line", "map").unwrap();
    assert_eq!(block_on(f.append_txn(&b, &ctx(1))).unwrap().added, 3);
    let t = block_on(f.txns()).unwrap();
    assert_eq!(
        (
            t[0].actor,
            t[0].txn,
            t[0].n_ops,
            t[0].label.as_str(),
            t[0].scope.as_str()
        ),
        (5, 10, 3, "draw-line", "map")
    );
    assert_eq!(
        block_on(load_document(&f, ActorId(2)))
            .unwrap()
            .entity(id)
            .unwrap()
            .text(Field::StationLabel),
        "A2"
    );

    // only two of its three ops arrived: the transaction is held, not applied
    let g = file();
    let torn = TxnBatch {
        meta: b.meta.clone(),
        rows: b.rows[..2].to_vec(),
    };
    block_on(g.append_txn(&torn, &ctx(1))).unwrap();
    let (doc, rep) = block_on(load_report(&g, ActorId(2))).unwrap();
    assert!(doc.entity(id).is_none());
    assert_eq!(rep.incomplete, vec![(5, 10)]);
    assert!(rep.warnings[0].contains("did not arrive whole"));
    // the rest arrives: applied
    block_on(g.append_txn(
        &TxnBatch {
            meta: b.meta.clone(),
            rows: b.rows[2..].to_vec(),
        },
        &ctx(2),
    ))
    .unwrap();
    let (doc, rep) = block_on(load_report(&g, ActorId(2))).unwrap();
    assert!(doc.entity(id).is_some() && rep.incomplete.is_empty());
}

#[test]
fn hashes_detect_damage_and_a_clash_under_one_stamp_is_quarantined() {
    let id = SeqIds::new(1).next_id();
    let f = file();
    block_on(append_ops(
        &f,
        &[create(1, 1, id), set(1, 2, id, "A1")],
        &ctx(1),
    ))
    .unwrap();
    block_on(seal(&f, &ctx(2))).unwrap();
    assert!(block_on(verify(&f)).unwrap().ok());
    assert_eq!(block_on(f.checkpoints()).unwrap()[0].op_count, 2);

    // a different change under a stamp already held is not stored and is kept in quarantine
    let rep = block_on(append_ops(&f, &[set(1, 2, id, "SNEAKY")], &ctx(3))).unwrap();
    assert_eq!((rep.added, rep.quarantined), (0, 1));
    assert_eq!(block_on(f.quarantine()).unwrap().len(), 1);
    let (doc, r) = block_on(load_report(&f, ActorId(2))).unwrap();
    assert_eq!(doc.entity(id).unwrap().text(Field::StationLabel), "A1");
    assert!(r.warnings.iter().any(|w| w.contains("could not be kept")));
    // an op whose hash does not match its content is refused too
    let mut bad = TxnBatch::singleton(&set(2, 9, id, "x"));
    bad.rows[0].op_hash[0] ^= 1;
    assert_eq!(
        block_on(f.append_txn(&bad, &ctx(4))).unwrap().quarantined,
        1
    );

    // damage done outside the code (another tool, bit rot) is found by recomputing: verify names the row
    let g = CaveFile::from_bytes(&f.to_bytes().unwrap()).unwrap();
    let image = g.to_image().unwrap().to_image();
    let broken = MemoryOpStore::from_image(&image.replacen("\\\"A1\\\"", "\\\"A9\\\"", 1)).unwrap();
    let rep = block_on(verify(&broken)).unwrap();
    assert_eq!(rep.bad_rows.len(), 1, "{rep:?}");
    assert!(
        rep.bad_checkpoints.is_empty(),
        "the checkpoint sums the stored hashes, which are intact"
    );
    // a stored hash that was changed breaks the row and the checkpoint
    let h = cave_oplog::canon::hex(&block_on(g.read_ops(0)).unwrap()[0].1.op_hash);
    let swapped = MemoryOpStore::from_image(&image.replacen(&h, &"0".repeat(64), 1)).unwrap();
    let rep = block_on(verify(&swapped)).unwrap();
    assert_eq!(
        (rep.bad_rows.len(), rep.bad_checkpoints.len()),
        (1, 1),
        "{rep:?}"
    );
}

#[test]
fn display_metadata_never_changes_the_cave() {
    let doc = cave("PitfallCave");
    let a = file();
    let b = file();
    block_on(save_document(&a, &doc, &ctx(1))).unwrap();
    block_on(save_document(&b, &doc, &AppendCtx { recorded_at: None })).unwrap();
    block_on(seal(&a, &ctx(1))).unwrap();
    block_on(seal(&b, &ctx(99))).unwrap();
    assert_eq!(
        block_on(load_document(&a, ActorId(1))).unwrap(),
        block_on(load_document(&b, ActorId(1))).unwrap()
    );
    assert_eq!(
        a.meta_get("set_hash").unwrap(),
        b.meta_get("set_hash").unwrap()
    );
}

#[test]
fn people_and_actors_keep_a_guests_name_for_a_later_account() {
    let f = file();
    block_on(f.put_user(&UserRow {
        user_id: "u-1".into(),
        kind: "guest".into(),
        name: "Sam".into(),
        guest_name: "Sam".into(),
        member_id: String::new(),
    }))
    .unwrap();
    block_on(f.put_actor(&ActorRow {
        actor: 7,
        user_id: "u-1".into(),
        name: "Sam".into(),
        device: "iPad".into(),
        first_seen: Some(10),
        seen_at: Some(10),
    }))
    .unwrap();
    // the guest is invited and signs in: the same backend id gains the member account, the typed name stays
    block_on(f.put_user(&UserRow {
        user_id: "u-1".into(),
        kind: "member".into(),
        name: "Samantha R.".into(),
        guest_name: String::new(),
        member_id: "m-42".into(),
    }))
    .unwrap();
    let u = block_on(f.users()).unwrap();
    assert_eq!(
        (
            u[0].kind.as_str(),
            u[0].name.as_str(),
            u[0].guest_name.as_str(),
            u[0].member_id.as_str()
        ),
        ("member", "Samantha R.", "Sam", "m-42")
    );
    // a later session of the same person: the earlier first_seen is kept, the newer name wins
    block_on(f.put_actor(&ActorRow {
        actor: 7,
        user_id: "u-1".into(),
        name: "Samantha R.".into(),
        device: "iPad".into(),
        first_seen: Some(5),
        seen_at: Some(20),
    }))
    .unwrap();
    block_on(f.put_actor(&ActorRow {
        actor: 7,
        user_id: "u-1".into(),
        name: "stale".into(),
        device: "x".into(),
        first_seen: Some(30),
        seen_at: Some(15),
    }))
    .unwrap();
    let a = block_on(f.actors()).unwrap();
    assert_eq!(
        (a[0].name.as_str(), a[0].first_seen, a[0].seen_at),
        ("Samantha R.", Some(5), Some(20))
    );
}

#[test]
fn a_newer_files_unknown_data_survives_an_older_app_saving_it() {
    let id = SeqIds::new(1).next_id();
    let f = file();
    block_on(append_ops(
        &f,
        &[create(1, 1, id), set(1, 2, id, "A1")],
        &ctx(1),
    ))
    .unwrap();
    // what a newer version might add: a table, a nullable column, an op kind, a field, a payload version
    let raw = f.to_bytes().unwrap();
    let mut c = rusqlite::Connection::open_in_memory().unwrap();
    c.deserialize_read_exact("main", raw.as_slice(), raw.len(), false)
        .unwrap();
    c.execute_batch(
        "CREATE TABLE future_notes (x TEXT) STRICT; INSERT INTO future_notes VALUES ('keep me');
         ALTER TABLE cave_ops ADD COLUMN extra TEXT;
         INSERT INTO txns (actor, txn) VALUES (3, 5), (3, 6), (3, 7);",
    )
    .unwrap();
    let mk = |clock: i64, kind: &str, field: &str, pv: i64, payload: &str| {
        c.execute(
            "INSERT INTO cave_ops (actor, clock, txn, kind, field, target_id, pv, payload, op_hash, extra) VALUES (3, ?1, ?1, ?2, ?3, ?4, ?5, ?6, zeroblob(32), 'future')",
            rusqlite::params![clock, kind, field, id.to_string(), pv, payload],
        )
        .unwrap();
    };
    mk(5, "move", "", 1, "{\"to\":1}");
    mk(6, "set", "Hologram", 1, "{\"v\":1}");
    mk(7, "set", "StationLabel", 9, "{\"v\":{\"Text\":\"newer\"}}");
    let bytes = c.serialize("main").unwrap().to_vec();
    drop(c);

    // an older app opens it, shows a warning, edits, and saves
    let h = CaveFile::from_bytes(&bytes).unwrap();
    let (doc, rep) = block_on(load_report(&h, ActorId(2))).unwrap();
    assert_eq!(
        doc.entity(id).unwrap().text(Field::StationLabel),
        "A1",
        "what it understands is shown"
    );
    assert_eq!(rep.opaque.len(), 3);
    assert!(rep.warnings[0].contains("3 changes made by a newer CaveCAD are not shown"));
    block_on(append_ops(&h, &[set(2, 9, id, "A2")], &ctx(5))).unwrap();
    let saved = h.to_file_bytes().unwrap();
    let again = CaveFile::from_bytes(&saved).unwrap();
    assert_eq!(again.integrity_check().unwrap(), vec!["ok".to_string()]);
    // the unknown rows, column and table are all still there, untouched
    let rows = block_on(again.read_ops(0)).unwrap();
    assert_eq!(
        rows.iter()
            .filter(|(_, r)| r.kind == "move" || r.field == "Hologram" || r.pv == 9)
            .count(),
        3
    );
    let mut c2 = rusqlite::Connection::open_in_memory().unwrap();
    let packed = cave_oplog::container::unpack(&saved).unwrap().into_owned();
    c2.deserialize_read_exact("main", packed.as_slice(), packed.len(), false)
        .unwrap();
    let kept: String = c2
        .query_row("SELECT x FROM future_notes", [], |r| r.get(0))
        .unwrap();
    let extras: i64 = c2
        .query_row(
            "SELECT count(*) FROM cave_ops WHERE extra = 'future'",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!((kept.as_str(), extras), ("keep me", 3));
    // compacting would destroy them, so it is refused
    assert!(block_on(cave_oplog::prune(&again)).is_err());
    // and an op of an unknown kind decodes as carried, never as an error
    assert!(matches!(
        decode_row(&rows[2].1, &Upcasters::builtin()),
        Decoded::Opaque(..)
    ));
}

#[test]
fn levels_open_read_only_or_refuse_and_the_earlier_test_format_is_refused() {
    let f = file();
    f.meta_set("min_writer", "3").unwrap();
    assert!(block_on(check_levels(&f)).unwrap().read_only.is_some());
    f.meta_set("min_reader", "3").unwrap();
    assert!(matches!(
        CaveFile::from_bytes(&f.to_bytes().unwrap()).err().unwrap(),
        OplogError::NewerFormat { .. }
    ));

    // a file of the earlier test format (version 1, no application id)
    let c = rusqlite::Connection::open_in_memory().unwrap();
    c.execute_batch("CREATE TABLE meta (key TEXT PRIMARY KEY, value TEXT NOT NULL); INSERT INTO meta VALUES ('format_version','1'), ('cave_id','old');").unwrap();
    let mut c = c;
    let old = c.serialize("main").unwrap().to_vec();
    let err = CaveFile::from_bytes(&old).err().unwrap();
    assert!(err.to_string().contains("earlier test version"), "{err}");
}

#[test]
fn an_edit_group_can_be_reverted_without_overwriting_later_work() {
    let id = SeqIds::new(1).next_id();
    let f = file();
    let t1 =
        TxnBatch::from_ops(&[create(1, 1, id), set(1, 2, id, "first")], "draw", "map").unwrap();
    let t2 = TxnBatch::from_ops(&[set(1, 3, id, "second")], "rename", "map").unwrap();
    block_on(f.append_txn(&t1, &ctx(1))).unwrap();
    block_on(f.append_txn(&t2, &ctx(2))).unwrap();
    // revert the rename: the label goes back to "first"
    let plan = block_on(plan_revert(&f, (1, 3))).unwrap();
    assert_eq!(
        plan.actions,
        vec![Action::Set {
            id,
            field: Field::StationLabel,
            value: Value::Text("first".into())
        }]
    );
    // someone else renames meanwhile: reverting the earlier rename must not overwrite theirs
    block_on(append_ops(&f, &[set(2, 4, id, "theirs")], &ctx(3))).unwrap();
    let plan = block_on(plan_revert(&f, (1, 3))).unwrap();
    assert!(
        plan.actions.is_empty() && plan.skipped.len() == 1,
        "{plan:?}"
    );
    // reverting a creation removes the entity
    let plan = block_on(plan_revert(&f, (1, 1))).unwrap();
    assert!(plan.actions.contains(&Action::Remove {
        id,
        kind: Kind::Station
    }));
    // undo and redo chains
    let mut m1 = t2.meta.clone();
    m1.undoes = None;
    let mut undo = m1.clone();
    undo.txn = 8;
    undo.undoes = Some((1, 3));
    assert!(effective(&[m1.clone()], (1, 3)));
    assert!(!effective(&[m1, undo], (1, 3)));
}

#[test]
fn the_in_memory_image_and_the_sql_file_hold_the_same_cave() {
    for name in ["PitfallCave", "PlumblinePit"] {
        let doc = cave(name);
        let f = file();
        block_on(save_document(&f, &doc, &ctx(1))).unwrap();
        block_on(seal(&f, &ctx(1))).unwrap();
        let image = f.to_image().unwrap();
        assert!(block_on(verify(&image)).unwrap().ok());
        let json = image.to_image();
        let back = MemoryOpStore::from_image(&json).unwrap();
        assert_eq!(
            block_on(load_document(&back, ActorId(2))).unwrap(),
            doc,
            "{name}"
        );
        assert_eq!(back.to_image(), json, "{name}: the image is stable");
    }
}

#[test]
fn one_stamp_is_one_op_in_every_sample_cave() {
    // the engine ticks its clock once per action, so a stamp names one op; the file relies on it
    for name in [
        "PitfallCave",
        "FingerprintCave",
        "PlumblinePit",
        "StairstepCave",
    ] {
        let ops = cave(name).snapshot();
        let stamps: std::collections::BTreeSet<_> = ops
            .iter()
            .map(|o| (o.stamp.actor, o.stamp.counter))
            .collect();
        assert_eq!(stamps.len(), ops.len(), "{name}");
    }
}
