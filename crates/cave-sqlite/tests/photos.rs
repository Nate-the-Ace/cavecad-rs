//! Station photos go through the v2 cave file as entries, the way LiDAR shots do: the photo is a `Photo` entity whose
//! settings are `set` ops (the format needs no change), the picture is a file in the package's `images/` folder, and a
//! missing or changed picture is a status, never a broken cave.

use cave_doc::{ActorId, Document, Field, Kind};
use cave_id::Id;
use cave_oplog::{
    AppendCtx, AssetCheck, AssetStatus, OpStore, TxnBatch, check_asset, load_report, seal, verify,
};
use cave_photo::{NewPhoto, Resolver, add, path_of};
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

#[test]
fn photos_survive_the_file_and_their_pictures_are_checked_not_stored() {
    let mut doc = cave();
    let stations: Vec<Id> = cave_survey::survey_order(&doc)
        .into_iter()
        .map(|s| s.0)
        .collect();
    let f = CaveFile::memory("c1").unwrap();
    block_on(cave_oplog::save_document(&f, &doc, &AppendCtx::default())).unwrap();
    let package = MemoryStore::new();
    let photos = [
        (Id::from_name("ph-a"), Some(stations[1]), ""),
        (Id::from_name("ph-b"), None, "NOT-YET"),
    ];
    for (i, (id, station, label)) in photos.iter().enumerate() {
        let bytes = format!("JPEG bytes of photo {i}").into_bytes();
        let path = path_of(*id, "jpg");
        block_on(package.write(&StorePath::new(&path).unwrap(), &bytes, Expect::Any)).unwrap();
        let rec = AssetCheck::of(&path, &bytes);
        f.record_asset(&rec).unwrap();
        let p = NewPhoto {
            ext: "jpg".into(),
            sha: rec.sha256.clone(),
            size: rec.size,
            station: *station,
            label: (*label).into(),
            trip: None,
            caption: format!("photo {i}"),
            heading: Some(90.0),
            tilt: Some(-3.0),
            taken_at: "2026-12-11T10:00:00Z".into(),
            seconds: None,
        };
        let e = doc.edit(add(&doc, *id, &p).unwrap()).unwrap();
        let batch = TxnBatch::from_ops(&e.ops, "add-photo", "photos").unwrap();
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

    let again = CaveFile::from_bytes(&f.to_file_bytes().unwrap()).unwrap();
    let (back, rep) = block_on(load_report(&again, ActorId(9))).unwrap();
    assert!(rep.warnings.is_empty());
    assert_eq!(back, doc);
    assert_eq!(back.ids_of(Kind::Photo).len(), 2);
    let r = Resolver::new(&back);
    assert_eq!(r.station_of(photos[0].0), Some(stations[1]));
    assert_eq!(
        r.unplaced(),
        vec![photos[1].0],
        "the photo taken before its station waits"
    );

    let path = path_of(photos[0].0, "jpg");
    let rec = again.asset_check(&path).unwrap();
    assert_eq!(
        block_on(check_asset(&package, &path, rec.as_ref())),
        AssetStatus::Ok
    );
    block_on(package.write(&StorePath::new(&path).unwrap(), b"edited", Expect::Any)).unwrap();
    assert_eq!(
        block_on(check_asset(&package, &path, rec.as_ref())),
        AssetStatus::Changed
    );
    block_on(package.delete(&StorePath::new(&path).unwrap(), Expect::Any)).unwrap();
    assert_eq!(
        block_on(check_asset(&package, &path, rec.as_ref())),
        AssetStatus::Missing
    );
    assert_eq!(
        back.entity(photos[0].0).unwrap().text(Field::PhotoPath),
        path,
        "the entry stays; the panel shows a placeholder"
    );
    let rows = block_on(again.read_ops(0)).unwrap();
    assert!(
        rows.iter().all(|(_, r)| r.payload.len() < 2000),
        "no picture data in the file"
    );
}
