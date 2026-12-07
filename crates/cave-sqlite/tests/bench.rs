//! The repair bench (`cave_oplog::bench`): the damaged stretch of a recovered cave shown step by step, repairs staged
//! apart from the cave, the cave previewed at a step, and everything put back at once. On both stores.

use cave_doc::{Action, ActorId, Document, Field, Kind, Op, Value};
use cave_id::{Id, IdSource, SeqIds};
use cave_oplog::bench::{Bench, How, PutBack, parse_key};
use cave_oplog::repair::{DEFAULT_WORK, open_parts};
use cave_oplog::{
    AppendCtx, Keep, MemoryOpStore, OpStore, TxnBatch, append_ops, init_store, load_report,
    recover, seal, verify,
};
use cave_sqlite::CaveFile;
use pollster::block_on;

fn ctx() -> AppendCtx {
    AppendCtx {
        recorded_at: Some(1_700_000_000_000),
    }
}

/// A cave saved six times (a station and its label each time): its image, the stations, the document after each save.
fn saved_six_times() -> (String, Vec<Id>, Vec<Document>) {
    let s = MemoryOpStore::new();
    block_on(init_store(&s, "cave-1", "Pitfall", "test")).unwrap();
    let mut d = Document::new(ActorId(7));
    let mut ids = SeqIds::new(1);
    let (mut stations, mut states) = (Vec::new(), Vec::new());
    for k in 0..6 {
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

fn labels(doc: &Document, stations: &[Id]) -> Vec<String> {
    stations
        .iter()
        .map(|id| match doc.entity(*id) {
            None => "(none)".into(),
            Some(e) => e.text(Field::StationLabel),
        })
        .collect()
}

/// The damaged file: the third save's label off by one byte (the hash can find it), the fifth's off by two (it
/// cannot), and the fourth save's two rows gone altogether.
fn damaged(image: &str) -> MemoryOpStore {
    let mut v: serde_json::Value = serde_json::from_str(
        &image
            .replace("STATION-2", "STATION-X")
            .replace("STATION-4", "STAT!ON-?"),
    )
    .unwrap();
    v["ops"]
        .as_array_mut()
        .unwrap()
        .retain(|r| !matches!(r[0].as_u64(), Some(7 | 8)));
    MemoryOpStore::from_image(&v.to_string()).unwrap()
}

/// An earlier copy of the cave: its first four saves, sound.
fn earlier_copy(image: &str) -> MemoryOpStore {
    let mut v: serde_json::Value = serde_json::from_str(image).unwrap();
    v["ops"]
        .as_array_mut()
        .unwrap()
        .retain(|r| r[0].as_u64().unwrap() <= 8);
    MemoryOpStore::from_image(&v.to_string()).unwrap()
}

/// Runs the whole of a repair on one kind of store.
fn whole_repair<S: OpStore>(which: &str, store: &S) {
    let (image, stations, states) = saved_six_times();
    block_on(recover(&damaged(&image), store, Keep::Readable, &ctx())).unwrap();
    let (mut doc, _) = block_on(load_report(store, ActorId(2))).unwrap();
    let mut bench = Bench::new();

    // ---- the section, as recovered: two damaged steps, with the cave building cleanly before and after
    let s = block_on(bench.section(store, &doc)).unwrap();
    assert_eq!(
        (s.before, s.after, s.open, s.staged, s.missing),
        (2, 1, 2, 0, 2),
        "{which}"
    );
    assert_eq!(
        s.steps.len(),
        2,
        "{which}: the fourth save is gone from the file, so it is no step yet"
    );
    let third = &s.steps[0];
    assert_eq!(
        (third.txn.as_str(), third.state, third.scope.as_str()),
        ("5", "damaged", "map"),
        "{which}"
    );
    assert_eq!(
        third.changes.len(),
        2,
        "{which}: the station's create, sound, and its label, damaged"
    );
    assert_eq!(third.changes[0].state, "sound", "{which}");
    let hurt = &third.changes[1];
    assert_eq!(
        (hurt.state, hurt.kind.as_str(), hurt.field.as_str()),
        ("damaged", "set", "label"),
        "{which}"
    );
    assert_eq!(hurt.value, "STATION-X", "{which}: what is left of it");
    assert_eq!(hurt.what, "A station with no name", "{which}");
    assert!(hurt.reads && hurt.retype == Some("text"), "{which}");
    let third_key = parse_key(&hurt.key).unwrap();
    let fifth_key = parse_key(&s.steps[1].changes[1].key).unwrap();
    assert_eq!((third_key, fifth_key), ((7, 6), (7, 10)), "{which}");

    // ---- route 2: the hash finds the one-byte damage, not the two-byte one. Staged, not applied.
    assert_eq!(
        block_on(bench.try_hash(store, DEFAULT_WORK)).unwrap(),
        1,
        "{which}"
    );
    let s = block_on(bench.section(store, &doc)).unwrap();
    assert_eq!((s.open, s.staged), (1, 1), "{which}");
    let fixed = &s.steps[0].changes[1];
    assert_eq!(
        (s.steps[0].state, fixed.state, fixed.how),
        ("staged", "staged", Some(How::Hash)),
        "{which}"
    );
    assert_eq!(
        (fixed.value.as_str(), fixed.proposed.as_deref()),
        ("STATION-X", Some("STATION-2")),
        "{which}"
    );
    assert_eq!(
        labels(&doc, &stations)[2],
        "",
        "{which}: the cave itself is not touched yet"
    );
    assert_eq!(
        block_on(open_parts(store)).unwrap().len(),
        2,
        "{which}: nor its log"
    );

    // ---- the cave at a step, with what is staged counted in
    let at_third = block_on(bench.doc_at(store, 6)).unwrap();
    assert_eq!(
        labels(&at_third, &stations),
        [
            "STATION-0",
            "STATION-1",
            "STATION-2",
            "(none)",
            "(none)",
            "(none)"
        ],
        "{which}: as it was after the third save, repaired"
    );

    // ---- route 1: an earlier copy has the fourth save, which this file lost altogether
    assert_eq!(
        block_on(bench.from_copy(store, &earlier_copy(&image), "the copy kept before")).unwrap(),
        2,
        "{which}: its two rows (the third save's label is already staged from its hash)"
    );
    let s = block_on(bench.section(store, &doc)).unwrap();
    assert_eq!(
        (s.steps.len(), s.open, s.staged),
        (3, 1, 3),
        "{which}: the fourth save is a step again"
    );
    assert_eq!(
        (
            s.steps[1].txn.as_str(),
            s.steps[1].state,
            s.steps[1].label.as_str()
        ),
        ("7", "staged", "draw"),
        "{which}: with its own description, from the copy"
    );
    assert!(
        s.steps[1]
            .changes
            .iter()
            .all(|c| c.how == Some(How::Copy) && c.source == "the copy kept before"),
        "{which}"
    );
    // the same copy again adds nothing
    assert_eq!(
        block_on(bench.from_copy(store, &earlier_copy(&image), "again")).unwrap(),
        0,
        "{which}"
    );

    // ---- route 3 and route 4 on the last open one: accepted as it reads, then typed again instead
    block_on(bench.accept(store, fifth_key)).unwrap();
    let s = block_on(bench.section(store, &doc)).unwrap();
    assert_eq!(
        (
            s.open,
            s.steps[2].changes[1].how,
            s.steps[2].changes[1].proposed.as_deref()
        ),
        (0, Some(How::Accepted), Some("STAT!ON-?")),
        "{which}"
    );
    block_on(bench.retype(store, fifth_key, "STATION-4")).unwrap();
    let s = block_on(bench.section(store, &doc)).unwrap();
    let typed = &s.steps[2].changes[1];
    assert_eq!(
        (typed.how, typed.value.as_str(), typed.proposed.as_deref()),
        (Some(How::Retyped), "STAT!ON-?", Some("STATION-4")),
        "{which}"
    );
    assert_eq!(s.staged, 4, "{which}: one repair per change");
    assert_eq!(
        labels(&block_on(bench.doc_at(store, 12)).unwrap(), &stations)[4],
        "STATION-4",
        "{which}: the preview shows the typed value"
    );
    // taking one off the bench and putting it on again
    assert!(
        bench.unstage(fifth_key) && !bench.unstage(fifth_key),
        "{which}"
    );
    assert_eq!(
        block_on(bench.section(store, &doc)).unwrap().open,
        1,
        "{which}"
    );
    block_on(bench.retype(store, fifth_key, "STATION-4")).unwrap();
    assert!(
        block_on(bench.retype(store, third_key, "x")).is_ok(),
        "{which}: a typed value may replace a staged repair"
    );
    assert_eq!(
        block_on(bench.try_hash(store, DEFAULT_WORK)).unwrap(),
        1,
        "{which}: and the exact one replaces it again"
    );

    // ---- put back: everything at once
    let done = block_on(bench.put_back(store, &mut doc, &ctx())).unwrap();
    assert_eq!(
        done,
        PutBack {
            restored: 3,
            accepted: 0,
            retyped: 1,
            left_out: 0
        },
        "{which}"
    );
    assert_eq!(bench.staged(), 0, "{which}");
    assert_eq!(
        labels(&doc, &stations),
        [
            "STATION-0",
            "STATION-1",
            "STATION-2",
            "STATION-3",
            "STATION-4",
            "STATION-5"
        ],
        "{which}: the cave is whole"
    );
    // the typed value is a new edit of the open cave: whoever holds the cave writes it to the log, as any edit
    let typed_ops = doc.take_outbox();
    assert_eq!(typed_ops.len(), 1, "{which}");
    block_on(append_ops(store, &typed_ops, &ctx())).unwrap();
    assert!(
        block_on(open_parts(store)).unwrap().is_empty(),
        "{which}: nothing is open"
    );
    let s = block_on(bench.section(store, &doc)).unwrap();
    assert!(
        s.steps.is_empty() && s.open == 0,
        "{which}: no section left: {s:?}"
    );
    // and the file reads back as that cave
    let (again, load) = block_on(load_report(store, ActorId(2))).unwrap();
    assert!(
        load.incomplete.is_empty() && load.rejected.is_empty(),
        "{which}: {load:?}"
    );
    assert_eq!(
        labels(&again, &stations),
        labels(&states[5], &stations),
        "{which}"
    );
    assert!(
        block_on(verify(store)).unwrap().bad_rows.is_empty(),
        "{which}"
    );
}

#[test]
fn a_damaged_section_is_repaired_step_by_step_and_put_back_memory() {
    whole_repair("memory", &MemoryOpStore::new());
}

#[test]
fn a_damaged_section_is_repaired_step_by_step_and_put_back_sqlite() {
    whole_repair("sqlite", &CaveFile::memory("x").unwrap());
}

#[test]
fn accepted_and_left_out_changes_are_recorded_as_such() {
    let (image, stations, _) = saved_six_times();
    let hurt = MemoryOpStore::from_image(
        &image
            .replace("STATION-1", "STAT!ON-?")
            .replace("STATION-3", "STAT!ON-#"),
    )
    .unwrap();
    let store = MemoryOpStore::new();
    block_on(recover(&hurt, &store, Keep::Readable, &ctx())).unwrap();
    let (mut doc, _) = block_on(load_report(&store, ActorId(2))).unwrap();
    let mut bench = Bench::new();
    assert_eq!(
        block_on(bench.try_hash(&store, DEFAULT_WORK)).unwrap(),
        0,
        "two bytes each: nothing proven"
    );
    block_on(bench.accept(&store, (7, 4))).unwrap();
    block_on(bench.leave_out(&store, (7, 8))).unwrap();
    let s = block_on(bench.section(&store, &doc)).unwrap();
    assert_eq!((s.open, s.staged), (0, 2));
    assert_eq!(s.steps.last().unwrap().changes[1].how, Some(How::LeftOut));
    let done = block_on(bench.put_back(&store, &mut doc, &ctx())).unwrap();
    assert_eq!(
        done,
        PutBack {
            restored: 0,
            accepted: 1,
            retyped: 0,
            left_out: 1
        }
    );
    assert_eq!(
        labels(&doc, &stations)[1],
        "STAT!ON-?",
        "accepted as it reads"
    );
    assert_eq!(labels(&doc, &stations)[3], "", "left out");
    assert_eq!(
        block_on(store.meta(cave_oplog::bench::ACCEPTED_KEY))
            .unwrap()
            .as_deref(),
        Some("[\"7:4\"]"),
        "history can say which change was not proven"
    );
    assert!(
        block_on(open_parts(&store)).unwrap().is_empty(),
        "both are dealt with"
    );
    // a change that is not open cannot be worked on
    assert!(block_on(bench.accept(&store, (7, 4))).is_err());
    assert!(block_on(bench.retype(&store, (9, 9), "x")).is_err());
}

#[test]
fn the_servers_history_gives_changes_back_too() {
    let (image, stations, states) = saved_six_times();
    let store = MemoryOpStore::new();
    block_on(recover(&damaged(&image), &store, Keep::Readable, &ctx())).unwrap();
    let (mut doc, _) = block_on(load_report(&store, ActorId(2))).unwrap();
    let mut bench = Bench::new();
    // the server sends changes without hashes: every change of the whole cave
    let all: Vec<Op> = states[5].snapshot();
    let n = block_on(bench.from_ops(&store, &all, "the server")).unwrap();
    assert!(
        n >= 4,
        "the two damaged labels and the two missing rows, at least: {n}"
    );
    block_on(bench.put_back(&store, &mut doc, &ctx())).unwrap();
    assert_eq!(labels(&doc, &stations), labels(&states[5], &stations));
    assert!(block_on(open_parts(&store)).unwrap().is_empty());
}

#[test]
fn only_a_text_or_a_number_can_be_typed_again() {
    let s = MemoryOpStore::new();
    block_on(init_store(&s, "c", "n", "g")).unwrap();
    let mut d = Document::new(ActorId(7));
    let id = SeqIds::new(1).next_id();
    d.edit(vec![
        Action::Create {
            id,
            kind: Kind::Station,
        },
        Action::Set {
            id,
            field: Field::StationFixedX,
            value: Value::Number(Some(12.5)),
        },
        Action::Set {
            id,
            field: Field::StationBenchmark,
            value: Value::Flag(true),
        },
    ])
    .unwrap();
    block_on(s.append_txn(
        &TxnBatch::from_ops(&d.take_outbox(), "", "map").unwrap(),
        &ctx(),
    ))
    .unwrap();
    let hurt =
        MemoryOpStore::from_image(&s.to_image().replace("12.5", "92.7").replace("true", "truf"))
            .unwrap();
    let store = MemoryOpStore::new();
    block_on(recover(&hurt, &store, Keep::Readable, &ctx())).unwrap();
    let (mut doc, _) = block_on(load_report(&store, ActorId(2))).unwrap();
    let mut bench = Bench::new();
    let sec = block_on(bench.section(&store, &doc)).unwrap();
    let kinds: Vec<_> = sec.steps[0]
        .changes
        .iter()
        .map(|c| (c.field.as_str(), c.retype, c.reads))
        .collect();
    assert_eq!(
        kinds,
        [
            ("", None, true),
            ("fixed x", Some("number"), true),
            ("benchmark", None, false)
        ]
    );
    assert!(
        block_on(bench.retype(&store, (7, 2), "twelve")).is_err(),
        "not a number"
    );
    assert!(
        block_on(bench.retype(&store, (7, 3), "yes")).is_err(),
        "a yes/no is not typed"
    );
    assert!(
        block_on(bench.accept(&store, (7, 3))).is_err(),
        "and what is left of it does not read"
    );
    block_on(bench.retype(&store, (7, 2), " 12.5 ")).unwrap();
    block_on(bench.put_back(&store, &mut doc, &ctx())).unwrap();
    assert_eq!(
        doc.entity(id).unwrap().number(Field::StationFixedX),
        Some(12.5)
    );
}

#[test]
fn the_bench_says_whether_a_change_was_damaged_or_missing_and_shows_garbage_readably() {
    let (image, _, _) = saved_six_times();
    let store = MemoryOpStore::new();
    block_on(recover(&damaged(&image), &store, Keep::Readable, &ctx())).unwrap();
    let (doc, _) = block_on(load_report(&store, ActorId(2))).unwrap();
    let mut bench = Bench::new();
    let s = block_on(bench.section(&store, &doc)).unwrap();
    assert_eq!(
        (s.steps[0].changes[0].lost, s.steps[0].changes[1].lost),
        ("", "damaged"),
        "a sound change, and one whose content no longer matched"
    );
    // the copy gives back the damaged label and the two rows the file had lost altogether
    block_on(bench.from_copy(&store, &earlier_copy(&image), "a copy")).unwrap();
    let s = block_on(bench.section(&store, &doc)).unwrap();
    let third = &s.steps[0].changes[1];
    assert_eq!(
        (third.state, third.lost, third.how),
        ("staged", "damaged", Some(How::Copy)),
        "restored from a copy, it is still a change that was damaged"
    );
    assert_eq!(
        (third.value.as_str(), third.proposed.as_deref()),
        ("STATION-X", Some("STATION-2"))
    );
    assert!(
        s.steps[1].changes.iter().all(|c| c.lost == "missing"),
        "the fourth save was not in the file at all"
    );

    // bytes that are not text, and control characters, are one dot per run
    let garbage =
        MemoryOpStore::from_image(&image.replace("STATION-2", "ST\\u0001\\u0002\\ufffd\\ufffdN-2"))
            .unwrap();
    let store = MemoryOpStore::new();
    block_on(recover(&garbage, &store, Keep::Readable, &ctx())).unwrap();
    let (doc, _) = block_on(load_report(&store, ActorId(2))).unwrap();
    let s = block_on(Bench::new().section(&store, &doc)).unwrap();
    assert_eq!(s.steps[0].changes[1].value, "ST·N-2");
}

#[test]
fn changes_a_copy_gives_back_are_no_longer_counted_as_missing() {
    let (image, _, _) = saved_six_times();
    for which in ["memory", "sqlite"] {
        let m = MemoryOpStore::new();
        let f = CaveFile::memory("x").unwrap();
        let run = |copy: &MemoryOpStore| -> (u64, u64) {
            // (the same steps on either store)
            macro_rules! go {
                ($store:expr) => {{
                    block_on(recover(&damaged(&image), $store, Keep::Readable, &ctx())).unwrap();
                    let (mut doc, _) = block_on(load_report($store, ActorId(2))).unwrap();
                    let mut bench = Bench::new();
                    let before = block_on(bench.section($store, &doc)).unwrap().missing;
                    block_on(bench.from_copy($store, copy, "a copy")).unwrap();
                    block_on(bench.put_back($store, &mut doc, &ctx())).unwrap();
                    (
                        before,
                        block_on(bench.section($store, &doc)).unwrap().missing,
                    )
                }};
            }
            if which == "memory" { go!(&m) } else { go!(&f) }
        };
        // the earlier copy has the two rows the file lost (and one of the two damaged labels)
        assert_eq!(
            run(&earlier_copy(&image)),
            (2, 0),
            "{which}: both were found, so nothing is missing any more"
        );
    }
}

/// The change journal (apps/web `journal.ts`) keeps the newest changes of a cave as a small image of their own: only
/// those rows and the edits they belong to. Such an image must give back what a damaged file lost after its last good
/// copy, the same way a whole copy does.
#[test]
fn a_journal_of_the_newest_changes_gives_back_what_no_copy_has() {
    let (image, stations, states) = saved_six_times();
    // the file lost its last save altogether (rows 11 and 12), which was made after the copy kept before
    let mut v: serde_json::Value = serde_json::from_str(&image).unwrap();
    v["ops"]
        .as_array_mut()
        .unwrap()
        .retain(|r| r[0].as_u64().unwrap() <= 10);
    let hurt = MemoryOpStore::from_image(&v.to_string()).unwrap();
    // the journal: the last two saves only, with their edits, and none of the file's other tables
    let mut j: serde_json::Value = serde_json::from_str(&image).unwrap();
    j["ops"]
        .as_array_mut()
        .unwrap()
        .retain(|r| r[0].as_u64().unwrap() > 8);
    let edits: Vec<String> = j["ops"]
        .as_array()
        .unwrap()
        .iter()
        .map(|r| format!("{}:{}", r[1].as_str().unwrap(), r[3].as_str().unwrap()))
        .collect();
    j["txns"].as_array_mut().unwrap().retain(|t| {
        edits.contains(&format!(
            "{}:{}",
            t[0].as_str().unwrap(),
            t[1].as_str().unwrap()
        ))
    });
    j["checkpoints"] = serde_json::json!([]);
    j["quarantine"] = serde_json::json!([]);
    j["snapshot"] = serde_json::Value::Null;
    let journal = MemoryOpStore::from_image(&j.to_string()).unwrap();

    let store = MemoryOpStore::new();
    block_on(recover(&hurt, &store, Keep::Readable, &ctx())).unwrap();
    let (mut doc, _) = block_on(load_report(&store, ActorId(2))).unwrap();
    assert_eq!(
        labels(&doc, &stations)[5],
        "(none)",
        "the last save is gone"
    );
    let mut bench = Bench::new();
    assert_eq!(
        block_on(bench.from_copy(&store, &earlier_copy(&image), "the copy kept before")).unwrap(),
        0,
        "the copy is older than what was lost"
    );
    assert_eq!(
        block_on(bench.from_copy(&store, &journal, "the change journal")).unwrap(),
        2,
        "the journal has it"
    );
    block_on(bench.put_back(&store, &mut doc, &ctx())).unwrap();
    assert_eq!(labels(&doc, &stations), labels(&states[5], &stations));
    assert!(block_on(verify(&store)).unwrap().ok());
    let s = block_on(bench.section(&store, &doc)).unwrap();
    assert_eq!((s.open, s.missing), (0, 0), "nothing is left to repair");
}
