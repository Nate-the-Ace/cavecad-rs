//! Round trips, convergence and compaction of the op-log file, on the four synthetic test caves.
//! Pitfall Cave is the default; Plumbline Pit and Stairstep guard the vertical caves.

use cave_doc::{Action, ActorId, Document, Field, Op, Value};
use cave_oplog::{
    AppendCtx, OpStore, OplogError, append_ops, drop_snapshot, load_document, ops_of, prune,
    save_document, update_snapshot,
};
use cave_oplog::{AssetCheck, AssetStatus, check_asset};
use cave_oplog::{decode, encode, ops_from_json, ops_to_json};

fn ctx() -> AppendCtx {
    AppendCtx {
        recorded_at: Some(1_700_000_000_000),
    }
}
use cave_sqlite::{CaveFile, FileKind, sniff};
use cave_store::{Expect, MemoryStore, Store, StorePath};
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
        let added = block_on(save_document(&f, &doc, &ctx())).unwrap();
        assert_eq!(added.added as usize, doc.snapshot().len(), "{name}");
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
        let f = new_file();
        f.import_ops_json(&legacy, &ctx()).unwrap();
        let json = f.export_ops_json().unwrap();
        assert_eq!(
            sorted(ops_from_json(&json).unwrap()),
            sorted(doc.snapshot()),
            "{name}"
        );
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
        f.import_ops_json("{not ops", &ctx()),
        Err(OplogError::Decode(_))
    ));
    assert_eq!(block_on(f.head()).unwrap(), 0);
}

/// A scan in the cave is an entry (an id, a reference path, a placement): moving it is an op, the picture is a
/// file in the package, and a missing or changed file is a condition, not a corrupt cave.
#[test]
fn scans_are_references_into_the_package() {
    use cave_doc::Kind;
    let package = MemoryStore::new();
    let page = StorePath::new("scans/page-1.png").unwrap();
    block_on(package.write(&page, b"not really a png", Expect::Any)).unwrap();

    let mut doc = cave("PitfallCave");
    let scan = cave_id::SeqIds::new(77);
    let id = {
        use cave_id::IdSource;
        let mut s = scan;
        s.next_id()
    };
    doc.edit(vec![
        Action::Create {
            id,
            kind: Kind::Scan,
        },
        Action::Set {
            id,
            field: Field::ScanPath,
            value: Value::Text("scans/page-1.png".into()),
        },
    ])
    .unwrap();
    let f = new_file();
    block_on(save_document(&f, &doc, &ctx())).unwrap();
    f.record_asset(&AssetCheck::of("scans/page-1.png", b"not really a png"))
        .unwrap();

    // no picture bytes anywhere in the file: only the reference
    let rows = block_on(f.read_ops(0)).unwrap();
    assert!(rows.iter().all(|(_, r)| r.payload.len() < 2000));
    let mine = block_on(f.ops_for_target(&id.to_string(), Some("ScanPath"))).unwrap();
    assert!(mine[0].1.payload.contains("scans/page-1.png"));

    let rec = f.asset_check("scans/page-1.png").unwrap();
    assert_eq!(
        block_on(check_asset(&package, "scans/page-1.png", rec.as_ref())),
        AssetStatus::Ok
    );
    // the file is replaced: changed; the file goes: missing. The cave still loads and keeps the entry.
    block_on(package.write(&page, b"edited", Expect::Any)).unwrap();
    assert_eq!(
        block_on(check_asset(&package, "scans/page-1.png", rec.as_ref())),
        AssetStatus::Changed
    );
    block_on(package.delete(&page, Expect::Any)).unwrap();
    assert_eq!(
        block_on(check_asset(&package, "scans/page-1.png", rec.as_ref())),
        AssetStatus::Missing
    );
    let back = block_on(load_document(&f, ActorId(2))).unwrap();
    assert_eq!(
        back.entity(id).unwrap().text(Field::ScanPath),
        "scans/page-1.png"
    );
    assert_eq!(back, doc);
}

/// Replaying the log into an empty engine gives the identical map: the derived scene (adjusted and not) of the
/// replayed cave equals the original's, byte for byte.
#[test]
fn replaying_the_ops_alone_rebuilds_the_same_map() {
    for name in CAVES {
        let doc = cave(name);
        let f = new_file();
        block_on(save_document(&f, &doc, &ctx())).unwrap();
        for through_cache in [false, true] {
            if through_cache {
                block_on(update_snapshot(&f)).unwrap();
            }
            let back = block_on(load_document(&f, ActorId(9))).unwrap();
            for adjusted in [false, true] {
                let a = serde_json::to_string(&cave_scene::build(&doc, adjusted)).unwrap();
                let b = serde_json::to_string(&cave_scene::build(&back, adjusted)).unwrap();
                assert!(a.len() > 100, "{name}: a real scene");
                assert_eq!(a, b, "{name} adjusted={adjusted} cache={through_cache}");
            }
        }
    }
}

#[test]
fn the_cave_is_stamped_with_the_generator_that_wrote_it() {
    let f = new_file();
    assert_eq!(f.generator().unwrap(), None);
    f.stamp_generator("0.2.0").unwrap();
    let again = CaveFile::from_bytes(&f.to_bytes().unwrap()).unwrap();
    assert_eq!(again.generator().unwrap().as_deref(), Some("0.2.0"));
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
                block_on(append_ops(&f, chunk, &ctx())).unwrap();
            }
            assert_eq!(
                block_on(append_ops(&f, &ops, &ctx())).unwrap().added,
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
    block_on(append_ops(&one, &all, &ctx())).unwrap();
    block_on(append_ops(&two, &shuffled(all, 9), &ctx())).unwrap();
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
fn the_snapshot_is_a_cache_until_pruned() {
    for name in CAVES {
        let doc = cave(name);
        let f = new_file();
        block_on(save_document(&f, &doc, &ctx())).unwrap();
        let head = block_on(f.head()).unwrap();
        block_on(update_snapshot(&f)).unwrap();
        assert_eq!(block_on(f.snapshot()).unwrap().unwrap().up_to, head);
        assert_eq!(
            block_on(f.read_ops(0)).unwrap().len() as u64,
            head,
            "{name}: the log is untouched"
        );
        assert_eq!(
            block_on(load_document(&f, ActorId(2))).unwrap(),
            doc,
            "{name}"
        );

        // dropping the cache loses nothing: the log rebuilds the cave, and the cache can be made again
        block_on(drop_snapshot(&f)).unwrap();
        assert!(block_on(f.snapshot()).unwrap().is_none());
        assert_eq!(
            block_on(load_document(&f, ActorId(2))).unwrap(),
            doc,
            "{name}"
        );
        block_on(update_snapshot(&f)).unwrap();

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
        block_on(append_ops(&f, &edited.take_outbox(), &ctx())).unwrap();
        assert_eq!(block_on(f.head()).unwrap(), head + 1);
        assert_eq!(
            block_on(load_document(&f, ActorId(2))).unwrap(),
            edited,
            "{name}"
        );

        // pruning (opt-in) folds the rows away: same cave, no way back to the cache-only state
        block_on(prune(&f)).unwrap();
        assert!(block_on(f.read_ops(0)).unwrap().is_empty(), "{name}");
        assert_eq!(
            block_on(load_document(&f, ActorId(2))).unwrap(),
            edited,
            "{name}"
        );
        assert!(
            block_on(drop_snapshot(&f)).is_err(),
            "{name}: the snapshot is the record now"
        );
        let old = cave_oplog::Snapshot {
            up_to: 1,
            payload: "[]".into(),
            pruned_count: 0,
            pruned_set_hash: [0; 32],
        };
        assert!(matches!(
            block_on(f.put_snapshot(&old)),
            Err(OplogError::SnapshotBackwards { .. })
        ));
        assert!(
            block_on(f.prune(head + 99, 0, [0; 32])).is_err(),
            "cannot prune past the snapshot"
        );
    }
}

#[test]
fn a_late_repeat_of_a_pruned_op_changes_nothing() {
    let doc = cave("PitfallCave");
    let f = new_file();
    block_on(save_document(&f, &doc, &ctx())).unwrap();
    block_on(prune(&f)).unwrap();
    block_on(append_ops(&f, &doc.snapshot(), &ctx())).unwrap(); // a device syncs its old copy
    assert_eq!(block_on(load_document(&f, ActorId(2))).unwrap(), doc);
}

#[test]
fn one_object_s_ops_can_be_read_alone() {
    // a note per object will be a `set` of one more field on the object's id: found by target and field
    let doc = cave("PlumblinePit");
    let f = new_file();
    block_on(save_document(&f, &doc, &ctx())).unwrap();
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
    let mut row = label[0].1.clone();
    assert_eq!(
        row.recorded_at,
        ctx().recorded_at,
        "the time is kept as display metadata"
    );
    row.recorded_at = None;
    assert_eq!(encode(&decode(&row).unwrap()), row);
}

#[test]
fn files_are_told_apart_and_bad_ones_refused_with_a_reason() {
    let f = new_file();
    let bytes = f.to_bytes().unwrap();
    assert_eq!(sniff(&bytes), FileKind::Sqlite);
    let packed = f.to_file_bytes().unwrap();
    assert_eq!(sniff(&packed), FileKind::Container);
    assert_eq!(sniff(b"PK\x03\x04rest"), FileKind::Zip);
    assert_eq!(sniff(b"hello"), FileKind::Unknown);
    assert!(matches!(
        CaveFile::from_bytes(b"PK\x03\x04rest"),
        Err(OplogError::Decode(_))
    ));

    // newer than this build
    f.meta_set("min_reader", "99").unwrap();
    let err = CaveFile::from_bytes(&f.to_bytes().unwrap()).err().unwrap();
    assert_eq!(
        err,
        OplogError::NewerFormat {
            found: 99,
            supported: 2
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
        f.meta_set("name", "Pitfall Cave").unwrap();
        block_on(save_document(&f, &doc, &ctx())).unwrap();
        f.record_asset(&AssetCheck::of("scans/a.png", b"png"))
            .unwrap();
    }
    let f = CaveFile::open(&path).unwrap();
    assert_eq!(f.cave_id(), "disk-cave");
    assert_eq!(f.meta_get("name").unwrap().as_deref(), Some("Pitfall Cave"));
    assert_eq!(
        f.asset_check("scans/a.png").unwrap().unwrap(),
        AssetCheck::of("scans/a.png", b"png")
    );
    assert_eq!(block_on(load_document(&f, ActorId(2))).unwrap(), doc);
    std::fs::remove_dir_all(&dir).unwrap();
}

/// Golden: how many rows each sample cave makes. A change here means the op vocabulary or the sample caves changed.
#[test]
fn row_counts_match_the_golden_file() {
    let mut out = String::new();
    for name in CAVES {
        let f = new_file();
        block_on(save_document(&f, &cave(name), &ctx())).unwrap();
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

#[test]
fn the_file_at_rest_is_compressed_and_opens_back_to_the_same_cave() {
    let dir = std::env::temp_dir().join(format!("cave-sqlite-packed-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    for name in CAVES {
        let doc = cave(name);
        let f = new_file();
        block_on(save_document(&f, &doc, &ctx())).unwrap();
        let bare = f.to_bytes().unwrap();
        let packed = f.to_file_bytes().unwrap();
        // (the self-repair trailer adds about a sixth to the compressed file: still well under half the database)
        assert!(
            packed.len() * 5 < bare.len() * 2,
            "{name}: {} bytes packed, {} bare",
            packed.len(),
            bare.len()
        );
        // from bytes, and through a file on disk
        let a = CaveFile::from_bytes(&packed).unwrap();
        assert_eq!(
            block_on(load_document(&a, ActorId(2))).unwrap(),
            doc,
            "{name}"
        );
        let path = dir.join(format!("{name}.cavecad"));
        f.write_file(&path).unwrap();
        assert!(!path.with_extension("cavecad.tmp").exists());
        let b = CaveFile::open(&path).unwrap();
        assert_eq!(b.cave_id(), "cave-test");
        assert_eq!(
            block_on(load_document(&b, ActorId(3))).unwrap(),
            doc,
            "{name}"
        );
        // a bare database is still a cave file
        let c = CaveFile::from_bytes(&bare).unwrap();
        assert_eq!(
            block_on(load_document(&c, ActorId(4))).unwrap(),
            doc,
            "{name}"
        );
    }
    // damage is refused with a reason, not a crash
    let f = new_file();
    let whole = f.to_file_bytes().unwrap();
    let mut packed = whole.clone();
    packed.truncate(40); // cut inside the compressed database
    assert!(matches!(
        CaveFile::from_bytes(&packed),
        Err(OplogError::Decode(_))
    ));
    // the end of the file is its self-repair trailer: losing some of that loses nothing of the cave
    let mut tail = whole.clone();
    tail.truncate(whole.len() - 10);
    assert!(CaveFile::from_bytes(&tail).is_ok());
    // and a lost sector in the compressed database is rebuilt as the file opens
    let mut hurt = whole.clone();
    hurt[20..60].fill(0);
    assert!(CaveFile::from_bytes(&hurt).is_ok());
    std::fs::remove_dir_all(&dir).unwrap();
}
