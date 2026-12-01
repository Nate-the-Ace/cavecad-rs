//! LiDAR shots from CaveCAD Capture attach to stations through the v2 file the way image attachments do: an entry in the
//! cave, the bytes in the package's `lidar/` folder, a status when the file is missing or changed.

use cave_doc::{ActorId, Document, Field};
use cave_lidar::{Resolver, attach, entity_id, parse_header, path_of, place, survey_order};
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

fn header(shot: &str, station_id: &str, label: &str, at: u64) -> String {
    format!(
        r#"{{"header":{{"shot_id":"{shot}","cave_id":"c1","station_id":"{station_id}","station_label":"{label}","captured_at_ms":{at},"device":"iPhone"}},"cards":[],"passes":[]}}"#
    )
}

#[test]
fn captured_shots_attach_to_the_right_stations_and_survive_the_file() {
    let mut doc = cave();
    let st: Vec<_> = survey_order(&doc).into_iter().map(|s| s.0).collect();
    let f = CaveFile::memory("c1").unwrap();
    block_on(cave_oplog::save_document(&f, &doc, &AppendCtx::default())).unwrap();
    let package = MemoryStore::new();

    // three shots arrive from Capture: two with the station's id, one taken before it was placed
    let shots = [
        ("shot-a", st[2].to_string(), 1000),
        ("shot-b", st[2].to_string(), 2000),
        ("shot-c", String::new(), 3000),
    ];
    for (i, (shot, station, at)) in shots.iter().enumerate() {
        let label = if station.is_empty() { "NOT-YET" } else { "" };
        let h = parse_header(&header(shot, station, label, *at), Some("c1")).unwrap();
        let bytes = format!("CVCAP bytes of {shot}").into_bytes();
        block_on(package.write(
            &StorePath::new(&path_of(shot)).unwrap(),
            &bytes,
            Expect::Any,
        ))
        .unwrap();
        let rec = AssetCheck::of(&path_of(shot), &bytes);
        f.record_asset(&rec).unwrap();
        let actions = attach(&doc, &h, &rec.sha256, rec.size);
        let e = doc.edit(actions).unwrap();
        // one attach is one transaction, so it can be undone or reverted as one action
        let mut batch = TxnBatch::from_ops(&e.ops, "attach-lidar", "map").unwrap();
        batch.meta.detail = shot.to_string();
        block_on(f.append_txn(
            &batch,
            &AppendCtx {
                recorded_at: Some(i as i64),
            },
        ))
        .unwrap();
    }
    block_on(seal(&f, &AppendCtx::default())).unwrap();
    assert!(block_on(verify(&f)).unwrap().ok());

    // the file, reopened (compressed, as it rests): the same attachments
    let again = CaveFile::from_bytes(&f.to_file_bytes().unwrap()).unwrap();
    let (back, rep) = block_on(load_report(&again, ActorId(9))).unwrap();
    assert!(rep.warnings.is_empty());
    assert_eq!(back, doc);
    assert_eq!(
        Resolver::new(&back).shots_at(st[2]),
        vec![entity_id("shot-a"), entity_id("shot-b")],
        "two shots at one station, oldest first"
    );
    assert_eq!(
        Resolver::new(&back).unplaced(),
        vec![entity_id("shot-c")],
        "the shot with no station waits"
    );
    assert!(
        block_on(again.txns())
            .unwrap()
            .iter()
            .any(|t| t.label == "attach-lidar" && t.detail == "shot-a" && t.n_ops >= 3)
    );

    // a person places the waiting shot: one more set, and it survives the file too
    let more = place(&back, entity_id("shot-c"), Some(st[4])).unwrap();
    let mut b2 = Document::from_json(&back.to_json(), ActorId(5)).unwrap();
    let e = b2.edit(more).unwrap();
    block_on(again.append_txn(
        &TxnBatch::from_ops(&e.ops, "place-lidar", "map").unwrap(),
        &AppendCtx::default(),
    ))
    .unwrap();
    let placed = block_on(load_document(&again, ActorId(9))).unwrap();
    assert_eq!(
        Resolver::new(&placed).shots_at(st[4]),
        vec![entity_id("shot-c")]
    );

    // the file is not in the cave file: only its reference, and a missing or changed file is a status, not a broken cave
    let rec = again.asset_check(&path_of("shot-a")).unwrap();
    assert_eq!(
        block_on(check_asset(&package, &path_of("shot-a"), rec.as_ref())),
        AssetStatus::Ok
    );
    block_on(package.write(
        &StorePath::new(&path_of("shot-a")).unwrap(),
        b"edited",
        Expect::Any,
    ))
    .unwrap();
    assert_eq!(
        block_on(check_asset(&package, &path_of("shot-a"), rec.as_ref())),
        AssetStatus::Changed
    );
    block_on(package.delete(&StorePath::new(&path_of("shot-b")).unwrap(), Expect::Any)).unwrap();
    let rec_b = again.asset_check(&path_of("shot-b")).unwrap();
    assert_eq!(
        block_on(check_asset(&package, &path_of("shot-b"), rec_b.as_ref())),
        AssetStatus::Missing
    );
    assert_eq!(
        placed
            .entity(entity_id("shot-b"))
            .unwrap()
            .text(Field::LidarPath),
        "lidar/shot-b.cvcap",
        "the entry stays; the map shows a placeholder"
    );
    let rows = block_on(again.read_ops(0)).unwrap();
    assert!(
        rows.iter().all(|(_, r)| r.payload.len() < 2000),
        "no point data in the file"
    );
}
