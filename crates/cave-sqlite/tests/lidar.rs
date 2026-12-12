//! LiDAR shots from CaveCAD Capture (retired 2026-12-12) are carried data: a cave that holds `LidarShot` entries and
//! their `lidar/*.cvcap` package files keeps them intact through the v2 file, though nothing shows or makes them now.

use cave_doc::{Action, ActorId, Document, Field, Kind, Value};
use cave_id::Id;
use cave_oplog::{
    AppendCtx, AssetCheck, AssetStatus, OpStore, TxnBatch, check_asset, load_document, load_report,
    seal, verify,
};
use cave_sqlite::CaveFile;
use cave_store::{Expect, MemoryStore, Store, StorePath};
use pollster::block_on;

fn cave() -> Document {
    let path = format!(
        "{}/../cave-survey/tests/golden/PlumblinePit.json",
        env!("CARGO_MANIFEST_DIR")
    );
    cave_fixture::from_shot_list(&std::fs::read_to_string(path).unwrap(), ActorId(1)).unwrap()
}

fn set(id: Id, field: Field, value: Value) -> Action {
    Action::Set { id, field, value }
}

fn text(v: &str) -> Value {
    Value::Text(v.into())
}

/// The entry an old Capture shot made (the ids and fields Capture wrote).
fn shot_actions(
    shot: &str,
    station: Option<Id>,
    label: &str,
    at: f64,
    sha: &str,
    size: u64,
) -> (Id, Vec<Action>) {
    let id = Id::from_name(&format!("lidar-shot|{shot}"));
    let mut v = vec![
        Action::Create {
            id,
            kind: Kind::LidarShot,
        },
        set(id, Field::LidarShotId, text(shot)),
        set(id, Field::LidarPath, text(&format!("lidar/{shot}.cvcap"))),
        set(id, Field::LidarSha, text(sha)),
        set(id, Field::LidarSize, Value::Number(Some(size as f64))),
        set(
            id,
            Field::LidarHeaderStation,
            text(&station.map(|s| s.to_string()).unwrap_or_default()),
        ),
        set(id, Field::LidarStationLabel, text(label)),
        set(id, Field::LidarCapturedAt, Value::Number(Some(at))),
        set(id, Field::LidarDevice, text("iPhone")),
    ];
    if let Some(s) = station {
        v.push(set(id, Field::LidarStation, Value::Ref(Some(s))));
    }
    (id, v)
}

#[test]
fn old_capture_shots_and_their_files_are_carried_intact() {
    let mut doc = cave();
    let st: Vec<Id> = cave_survey::survey_order(&doc)
        .into_iter()
        .map(|s| s.0)
        .collect();
    let f = CaveFile::memory("c1").unwrap();
    block_on(cave_oplog::save_document(&f, &doc, &AppendCtx::default())).unwrap();
    let package = MemoryStore::new();

    let shots = [
        ("shot-a", Some(st[2]), "", 1000.0),
        ("shot-b", Some(st[2]), "", 2000.0),
        ("shot-c", None, "NOT-YET", 3000.0),
    ];
    let mut ids = vec![];
    for (i, (shot, station, label, at)) in shots.iter().enumerate() {
        let path = format!("lidar/{shot}.cvcap");
        let bytes = format!("CVCAP bytes of {shot}").into_bytes();
        block_on(package.write(&StorePath::new(&path).unwrap(), &bytes, Expect::Any)).unwrap();
        let rec = AssetCheck::of(&path, &bytes);
        f.record_asset(&rec).unwrap();
        let (id, actions) = shot_actions(shot, *station, label, *at, &rec.sha256, rec.size);
        ids.push(id);
        let e = doc.edit(actions).unwrap();
        block_on(f.append_txn(
            &TxnBatch::from_ops(&e.ops, "attach-lidar", "map").unwrap(),
            &AppendCtx {
                recorded_at: Some(i as i64),
            },
        ))
        .unwrap();
    }
    block_on(seal(&f, &AppendCtx::default())).unwrap();
    assert!(block_on(verify(&f)).unwrap().ok());

    // the file, reopened (compressed, as it rests): every shot and every field as it was
    let again = CaveFile::from_bytes(&f.to_file_bytes().unwrap()).unwrap();
    let (back, rep) = block_on(load_report(&again, ActorId(9))).unwrap();
    assert!(rep.warnings.is_empty());
    assert_eq!(back, doc);
    let mut kept = back.ids_of(Kind::LidarShot);
    kept.sort();
    let mut want = ids.clone();
    want.sort();
    assert_eq!(kept, want);
    let c = back.entity(ids[2]).unwrap();
    assert_eq!(c.text(Field::LidarStationLabel), "NOT-YET");
    assert_eq!(c.reference(Field::LidarStation), None);
    assert_eq!(
        back.entity(ids[0]).unwrap().reference(Field::LidarStation),
        Some(st[2])
    );

    // saved again after another edit, still intact
    let mut b2 = Document::from_json(&back.to_json(), ActorId(5)).unwrap();
    let e = b2
        .edit(vec![set(ids[2], Field::LidarStationLabel, text("LATER"))])
        .unwrap();
    block_on(again.append_txn(
        &TxnBatch::from_ops(&e.ops, "edit", "map").unwrap(),
        &AppendCtx::default(),
    ))
    .unwrap();
    let reread = block_on(load_document(&again, ActorId(9))).unwrap();
    assert_eq!(reread.ids_of(Kind::LidarShot).len(), 3);
    assert_eq!(
        reread
            .entity(ids[2])
            .unwrap()
            .text(Field::LidarStationLabel),
        "LATER"
    );
    assert_eq!(
        reread.entity(ids[1]).unwrap().text(Field::LidarPath),
        "lidar/shot-b.cvcap"
    );

    // the package files are referenced, not stored: each checks out, a changed or missing one is a status
    for shot in ["shot-a", "shot-b", "shot-c"] {
        let path = format!("lidar/{shot}.cvcap");
        let rec = again.asset_check(&path).unwrap();
        assert_eq!(
            block_on(check_asset(&package, &path, rec.as_ref())),
            AssetStatus::Ok
        );
    }
    block_on(package.delete(&StorePath::new("lidar/shot-b.cvcap").unwrap(), Expect::Any)).unwrap();
    let rec_b = again.asset_check("lidar/shot-b.cvcap").unwrap();
    assert_eq!(
        block_on(check_asset(&package, "lidar/shot-b.cvcap", rec_b.as_ref())),
        AssetStatus::Missing
    );
    let rows = block_on(again.read_ops(0)).unwrap();
    assert!(
        rows.iter().all(|(_, r)| r.payload.len() < 2000),
        "no point data in the file"
    );
}
