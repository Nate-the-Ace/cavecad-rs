//! Round trips, convergence and compaction of the op-log file, on the four synthetic test caves.
//! Pitfall Cave is the default; Plumbline Pit and Stairstep guard the vertical caves.

use cave_doc::{Action, ActorId, Document, Field, Op, Value};
use cave_oplog::{OpStore, OplogError, append_ops, compact, load_document, ops_of, save_document};
use cave_oplog::{decode, encode, ops_from_json, ops_to_json};
use cave_sqlite::{CaveFile, FileKind, sniff};
use pollster::block_on;

const CAVES: [&str; 4] = [
    "PitfallCave",
    "FingerprintCave",
    "PlumblinePit",
    "StairstepCave",
];

fn cave(name: &str) -> Document {
    let path = format!(
        "{}/../cave-survey/tests/golden/{name}.json",
        env!("CARGO_MANIFEST_DIR")
    );
    cave_fixture::from_shot_list(&std::fs::read_to_string(path).unwrap(), ActorId(1)).unwrap()
}

fn sorted(mut ops: Vec<Op>) -> Vec<String> {
    let mut v: Vec<String> = ops.drain(..).map(|o| format!("{o:?}")).collect();
    v.sort();
    v
}

/// A repeatable shuffle (no entropy in tests either).
fn shuffled(mut ops: Vec<Op>, seed: u64) -> Vec<Op> {
    let mut s = seed | 1;
    for i in (1..ops.len()).rev() {
        s = s
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        ops.swap(i, (s >> 33) as usize % (i + 1));
    }
    ops
}

fn new_file() -> CaveFile {
    CaveFile::memory("cave-test").unwrap()
}

#[test]
fn every_sample_cave_round_trips_through_the_file() {
    for name in CAVES {
        let doc = cave(name);
        assert!(!doc.snapshot().is_empty(), "{name}");
        let f = new_file();
        let added = block_on(save_document(&f, &doc)).unwrap();
        assert_eq!(added as usize, doc.snapshot().len(), "{name}");
        // reload from the rows, and from the file's own bytes
        let back = block_on(load_document(&f, ActorId(2))).unwrap();
        assert_eq!(back, doc, "{name}");
        let reopened = CaveFile::from_bytes(&f.to_bytes().unwrap()).unwrap();
        assert_eq!(reopened.cave_id(), "cave-test");
        assert_eq!(
            block_on(load_document(&reopened, ActorId(3))).unwrap(),
            doc,
            "{name}"
        );
        // and the ops are exactly the document's, stamps intact
        assert_eq!(
            sorted(block_on(ops_of(&f)).unwrap()),
            sorted(doc.snapshot()),
            "{name}"
        );
    }
}

#[test]
fn legacy_cave_json_loads_and_comes_back_unchanged() {
    for name in CAVES {
        let doc = cave(name);
        let legacy = ops_to_json(&doc.snapshot()); // what sync_snapshot() hands the old save
        let atts = vec![
            ("scans/page-1.png".to_string(), vec![0u8, 1, 2, 255]),
            ("surface/dem.bin".to_string(), vec![9u8; 10]),
        ];
        let f = new_file();
        f.import_legacy(&legacy, &atts).unwrap();
        let (json, back_atts) = f.export_legacy().unwrap();
        assert_eq!(
            sorted(ops_from_json(&json).unwrap()),
            sorted(doc.snapshot()),
            "{name}"
        );
        assert_eq!(back_atts, atts, "{name}");
        assert_eq!(
            block_on(load_document(&f, ActorId(2))).unwrap(),
            doc,
            "{name}"
        );
    }
}

#[test]
fn a_bad_legacy_file_writes_nothing() {
    let f = new_file();
    assert!(matches!(
        f.import_legacy("{not ops", &[("a".into(), vec![1])]),
        Err(OplogError::Decode(_))
    ));
    assert_eq!(block_on(f.head()).unwrap(), 0);
    assert!(f.attachment_paths().unwrap().is_empty());
}

#[test]
fn order_does_not_matter_and_repeats_are_ignored() {
    for name in CAVES {
        let doc = cave(name);
        for seed in [1, 2, 3] {
            let f = new_file();
            let ops = shuffled(doc.snapshot(), seed);
            // in uneven batches, with the whole log sent twice
            for chunk in ops.chunks(7) {
                block_on(append_ops(&f, chunk)).unwrap();
            }
            assert_eq!(
                block_on(append_ops(&f, &ops)).unwrap(),
                0,
                "{name}: repeats add nothing"
            );
            assert_eq!(
                block_on(load_document(&f, ActorId(2))).unwrap(),
                doc,
                "{name} seed {seed}"
            );
        }
    }
}

#[test]
fn two_editors_merge_whatever_order_their_edits_arrive() {
    let base = cave("PitfallCave");
    let station = base.ids_of(cave_doc::Kind::Station)[0];
    let mut a = Document::from_json(&base.to_json(), ActorId(10)).unwrap();
    let mut b = Document::from_json(&base.to_json(), ActorId(20)).unwrap();
    let rename = |d: &mut Document, to: &str| {
        d.edit(vec![Action::Set {
            id: station,
            field: Field::StationLabel,
            value: Value::Text(to.into()),
        }])
        .unwrap()
    };
    rename(&mut a, "from-a");
    rename(&mut b, "from-b");
    let mut all = base.snapshot();
    all.extend(a.take_outbox());
    all.extend(b.take_outbox());
    let one = new_file();
    let two = new_file();
    block_on(append_ops(&one, &all)).unwrap();
    block_on(append_ops(&two, &shuffled(all, 9))).unwrap();
    let x = block_on(load_document(&one, ActorId(1))).unwrap();
    let y = block_on(load_document(&two, ActorId(1))).unwrap();
    assert_eq!(x, y);
    // same counter, so the higher actor wins: one agreed winner
    assert_eq!(
        x.entity(station).unwrap().text(Field::StationLabel),
        "from-b"
    );
}

#[test]
fn compaction_keeps_the_cave_and_only_moves_forward() {
    for name in CAVES {
        let doc = cave(name);
        let f = new_file();
        block_on(save_document(&f, &doc)).unwrap();
        let head = block_on(f.head()).unwrap();
        block_on(compact(&f)).unwrap();
        assert!(
            block_on(f.read_ops(0)).unwrap().is_empty(),
            "{name}: rows folded away"
        );
        assert_eq!(block_on(f.snapshot()).unwrap().unwrap().up_to, head);
        assert_eq!(
            block_on(load_document(&f, ActorId(2))).unwrap(),
            doc,
            "{name}"
        );

        // new edits go after the snapshot and numbering continues
        let mut edited = Document::from_json(&doc.to_json(), ActorId(5)).unwrap();
        let id = doc.ids_of(cave_doc::Kind::Station)[0];
        edited
            .edit(vec![Action::Set {
                id,
                field: Field::StationLabel,
                value: Value::Text("after".into()),
            }])
            .unwrap();
        block_on(append_ops(&f, &edited.take_outbox())).unwrap();
        assert_eq!(block_on(f.head()).unwrap(), head + 1);
        assert_eq!(
            block_on(load_document(&f, ActorId(2))).unwrap(),
            edited,
            "{name}"
        );

        // compacting again folds the new row; an old snapshot cannot be offered again
        block_on(compact(&f)).unwrap();
        assert_eq!(
            block_on(load_document(&f, ActorId(2))).unwrap(),
            edited,
            "{name}"
        );
        let stale = block_on(f.snapshot()).unwrap().unwrap();
        let back = cave_oplog::Snapshot {
            up_to: 1,
            payload: stale.payload,
        };
        assert!(matches!(
            block_on(f.compact(&back)),
            Err(OplogError::SnapshotBackwards { .. })
        ));
        // compacting with nothing new does nothing
        block_on(compact(&f)).unwrap();
    }
}

#[test]
fn a_late_repeat_of_a_folded_op_changes_nothing() {
    let doc = cave("PitfallCave");
    let f = new_file();
    block_on(save_document(&f, &doc)).unwrap();
    block_on(compact(&f)).unwrap();
    block_on(append_ops(&f, &doc.snapshot())).unwrap(); // a device syncs its old copy
    assert_eq!(block_on(load_document(&f, ActorId(2))).unwrap(), doc);
}

#[test]
fn one_object_s_ops_can_be_read_alone() {
    // a note per object will be a `set` of one more field on the object's id: found by target and field
    let doc = cave("PlumblinePit");
    let f = new_file();
    block_on(save_document(&f, &doc)).unwrap();
    let id = doc.ids_of(cave_doc::Kind::Station)[0];
    let mine = block_on(f.ops_for_target(&id.to_string(), None)).unwrap();
    assert!(!mine.is_empty());
    assert!(mine.iter().all(|(_, r)| r.target_id == id.to_string()));
    let label = block_on(f.ops_for_target(&id.to_string(), Some("StationLabel"))).unwrap();
    assert_eq!(label.len(), 1);
    assert_eq!(
        decode(&label[0].1).unwrap().action,
        Action::Set {
            id,
            field: Field::StationLabel,
            value: Value::Text(doc.entity(id).unwrap().text(Field::StationLabel)),
        }
    );
    assert_eq!(encode(&decode(&label[0].1).unwrap()), label[0].1);
}

#[test]
fn files_are_told_apart_and_bad_ones_refused_with_a_reason() {
    let f = new_file();
    let bytes = f.to_bytes().unwrap();
    assert_eq!(sniff(&bytes), FileKind::Sqlite);
    assert_eq!(sniff(b"PK\x03\x04rest"), FileKind::Zip);
    assert_eq!(sniff(b"hello"), FileKind::Unknown);
    assert!(matches!(
        CaveFile::from_bytes(b"PK\x03\x04rest"),
        Err(OplogError::Decode(_))
    ));

    // newer than this build
    f.set_meta("format_version", "99").unwrap();
    let err = CaveFile::from_bytes(&f.to_bytes().unwrap()).err().unwrap();
    assert_eq!(
        err,
        OplogError::NewerFormat {
            found: 99,
            supported: 1
        }
    );
    assert!(err.to_string().contains("newer CaveCAD"));

    // some other SQLite database
    let other = rusqlite::Connection::open_in_memory().unwrap();
    other.execute_batch("CREATE TABLE t (x)").unwrap();
    let mut other = other;
    let data = other.serialize("main").unwrap().to_vec();
    assert!(matches!(
        CaveFile::from_bytes(&data),
        Err(OplogError::Decode(_))
    ));
}

#[test]
fn a_cave_file_on_disk_keeps_everything_across_reopen() {
    let dir = std::env::temp_dir().join(format!("cave-sqlite-test-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("pitfall.cavecad");
    let _ = std::fs::remove_file(&path);
    let doc = cave("PitfallCave");
    {
        let f = CaveFile::create(&path, "disk-cave").unwrap();
        f.set_meta("name", "Pitfall Cave").unwrap();
        block_on(save_document(&f, &doc)).unwrap();
        f.put_attachment("scans/a.png", b"png").unwrap();
    }
    let f = CaveFile::open(&path).unwrap();
    assert_eq!(f.cave_id(), "disk-cave");
    assert_eq!(f.meta("name").unwrap().as_deref(), Some("Pitfall Cave"));
    assert_eq!(f.attachment("scans/a.png").unwrap().unwrap(), b"png");
    assert_eq!(block_on(load_document(&f, ActorId(2))).unwrap(), doc);
    std::fs::remove_dir_all(&dir).unwrap();
}

/// Golden: how many rows each sample cave makes. A change here means the op vocabulary or the sample caves changed.
#[test]
fn row_counts_match_the_golden_file() {
    let mut out = String::new();
    for name in CAVES {
        let f = new_file();
        block_on(save_document(&f, &cave(name))).unwrap();
        let rows = block_on(f.read_ops(0)).unwrap();
        let count = |k: &str| rows.iter().filter(|(_, r)| r.kind.as_str() == k).count();
        out.push_str(&format!(
            "{name} rows={} create={} remove={} set={}\n",
            rows.len(),
            count("create"),
            count("remove"),
            count("set")
        ));
    }
    let path = format!("{}/tests/golden/row-counts.txt", env!("CARGO_MANIFEST_DIR"));
    if std::env::var("UPDATE_GOLDEN").is_ok() {
        std::fs::create_dir_all(std::path::Path::new(&path).parent().unwrap()).unwrap();
        std::fs::write(&path, &out).unwrap();
    }
    assert_eq!(
        out,
        std::fs::read_to_string(&path).expect("run with UPDATE_GOLDEN=1 once")
    );
}
