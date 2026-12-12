//! Voice notes go through the v2 cave file as entries, the way photos and LiDAR shots do: the note is a `VoiceNote`
//! entity whose settings are `set` ops (the format needs no change), the recording is a file in the package's `audio/`
//! folder, and a missing or changed recording is a status, never a broken cave.

use cave_doc::{ActorId, Document, Field, Kind};
use cave_id::Id;
use cave_oplog::{
    AppendCtx, AssetCheck, AssetStatus, OpStore, TxnBatch, check_asset, load_report, seal, verify,
};
use cave_sqlite::CaveFile;
use cave_store::{Expect, MemoryStore, Store, StorePath};
use cave_voice::{NewNote, Resolver, add, path_of};
use pollster::block_on;

fn cave() -> Document {
    let path = format!(
        "{}/../cave-survey/tests/golden/PlumblinePit.json",
        env!("CARGO_MANIFEST_DIR")
    );
    cave_fixture::from_shot_list(&std::fs::read_to_string(path).unwrap(), ActorId(1)).unwrap()
}

#[test]
fn voice_notes_survive_the_file_and_their_recordings_are_checked_not_stored() {
    let mut doc = cave();
    let stations: Vec<Id> = cave_survey::survey_order(&doc)
        .into_iter()
        .map(|s| s.0)
        .collect();
    let f = CaveFile::memory("c1").unwrap();
    block_on(cave_oplog::save_document(&f, &doc, &AppendCtx::default())).unwrap();
    let package = MemoryStore::new();
    let notes = [
        (Id::from_name("vn-a"), Some(stations[1]), ""),
        (Id::from_name("vn-b"), None, "NOT-YET"),
    ];
    for (i, (id, station, label)) in notes.iter().enumerate() {
        let bytes = format!("m4a bytes of note {i}").into_bytes();
        let path = path_of(*id, "m4a");
        block_on(package.write(&StorePath::new(&path).unwrap(), &bytes, Expect::Any)).unwrap();
        let rec = AssetCheck::of(&path, &bytes);
        f.record_asset(&rec).unwrap();
        let n = NewNote {
            ext: "m4a".into(),
            sha: rec.sha256.clone(),
            size: rec.size,
            station: *station,
            label: (*label).into(),
            trip: None,
            title: format!("note {i}"),
            text: "a lead on the right, needs a rope".into(),
            seconds: Some(41.0),
            recorded_at: "2026-12-13T10:00:00Z".into(),
        };
        let e = doc.edit(add(&doc, *id, &n).unwrap()).unwrap();
        let batch = TxnBatch::from_ops(&e.ops, "add-voice-note", "notebook").unwrap();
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
    assert_eq!(back.ids_of(Kind::VoiceNote).len(), 2);
    let r = Resolver::new(&back);
    assert_eq!(r.station_of(notes[0].0), Some(stations[1]));
    assert_eq!(
        r.unplaced(),
        vec![notes[1].0],
        "the note recorded before its station waits"
    );

    let path = path_of(notes[0].0, "m4a");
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
        back.entity(notes[0].0).unwrap().text(Field::NotePath),
        path,
        "the entry stays; the panel names the file"
    );
    let rows = block_on(again.read_ops(0)).unwrap();
    assert!(
        rows.iter().all(|(_, r)| r.payload.len() < 2000),
        "no sound in the file"
    );
}
