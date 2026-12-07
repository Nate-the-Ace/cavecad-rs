//! The museum: one golden file per format version per sample cave, never changed. Every file must always load,
//! verify, and replay to the document it was made from. A format change adds a folder here in the same commit.
//!
//! Add a version: `MUSEUM_ADD=v3 cargo test -p cave-sqlite --test museum generate -- --ignored`, add "v3" to VERSIONS.

use cave_doc::{ActorId, Document};
use cave_oplog::canon::{hex, set_add};
use cave_oplog::{AppendCtx, encode, load_document, save_document, seal, verify};
use cave_sqlite::CaveFile;
use pollster::block_on;
use sha2::{Digest, Sha256};
use std::path::PathBuf;

/// Every format version that has shipped. Append only; never remove.
// "v2-shield": format 2 with the self-repair trailer after the container (crates/cave-shield). The tables are the same;
// the bytes of the file are not, so it has its own folder.
// "v2-shield2": the trailer's second layout (its copies kept apart, a group's recovery blocks spread out).
const VERSIONS: &[&str] = &["v2", "v2-shield", "v2-shield2"];
const CAVES: [&str; 4] = [
    "PitfallCave",
    "FingerprintCave",
    "PlumblinePit",
    "StairstepCave",
];

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/museum")
}

fn sample(name: &str) -> Document {
    let path = format!(
        "{}/../cave-survey/tests/golden/{name}.json",
        env!("CARGO_MANIFEST_DIR")
    );
    cave_fixture::from_shot_list(&std::fs::read_to_string(path).unwrap(), ActorId(1)).unwrap()
}

/// The identity of a cave's state: the set hash of its snapshot ops (order independent, as canonical as the format).
fn digest_of(doc: &Document) -> String {
    let mut sum = [0u8; 32];
    for op in doc.snapshot() {
        set_add(&mut sum, &encode(&op).op_hash);
    }
    hex(&sum)
}

fn manifest() -> Vec<(String, String)> {
    std::fs::read_to_string(root().join("MANIFEST.sha256"))
        .unwrap_or_default()
        .lines()
        .filter_map(|l| {
            l.split_once("  ")
                .map(|(h, p)| (h.to_string(), p.to_string()))
        })
        .collect()
}

fn files(version: &str) -> Vec<PathBuf> {
    let mut v: Vec<PathBuf> = std::fs::read_dir(root().join(version))
        .unwrap()
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|e| e == "cavecad"))
        .collect();
    v.sort();
    v
}

#[test]
fn every_golden_file_loads_verifies_and_replays_to_its_digest() {
    for v in VERSIONS {
        let list = files(v);
        assert_eq!(list.len(), CAVES.len(), "{v}: one file per sample cave");
        for path in list {
            let bytes = std::fs::read(&path).unwrap();
            let want = std::fs::read_to_string(path.with_extension("expected")).unwrap();
            let f = CaveFile::from_bytes(&bytes).unwrap_or_else(|e| panic!("{path:?}: {e}"));
            assert!(block_on(verify(&f)).unwrap().ok(), "{path:?}");
            let doc = block_on(load_document(&f, ActorId(9))).unwrap();
            assert_eq!(digest_of(&doc), want.trim(), "{path:?}");
            // saved again by the current code and reopened: the same cave
            let again = CaveFile::from_bytes(&f.to_file_bytes().unwrap()).unwrap();
            assert_eq!(
                digest_of(&block_on(load_document(&again, ActorId(9))).unwrap()),
                want.trim()
            );
        }
    }
}

#[test]
fn the_museum_was_not_changed_and_every_format_version_has_a_folder() {
    let m = manifest();
    for v in VERSIONS {
        for p in files(v) {
            let rel = format!("{v}/{}", p.file_name().unwrap().to_string_lossy());
            let want = m
                .iter()
                .find(|(_, q)| *q == rel)
                .unwrap_or_else(|| panic!("{rel} is not in MANIFEST.sha256"));
            assert_eq!(
                hex(&Sha256::digest(std::fs::read(&p).unwrap())),
                want.0,
                "{rel} was changed"
            );
        }
    }
    for (_, p) in &m {
        assert!(root().join(p).exists(), "{p} is listed but missing");
    }
    let newest = format!("v{}", cave_oplog::FORMAT_VERSION);
    assert!(
        VERSIONS.contains(&newest.as_str()),
        "FORMAT_VERSION is {newest} but the museum has no such folder"
    );
}

#[test]
#[ignore = "writes the golden files for a new version; run by hand with MUSEUM_ADD=<version>"]
fn generate() {
    let v = std::env::var("MUSEUM_ADD").expect("set MUSEUM_ADD=<version>");
    std::fs::create_dir_all(root().join(&v)).unwrap();
    let mut lines = manifest();
    for name in CAVES {
        let path = root().join(&v).join(format!("{name}.cavecad"));
        assert!(
            !path.exists(),
            "{path:?} exists: the museum is never overwritten"
        );
        let doc = sample(name);
        let f = CaveFile::memory(&format!("museum-{name}")).unwrap();
        let ctx = AppendCtx {
            recorded_at: Some(1_764_000_000_000),
        };
        block_on(save_document(&f, &doc, &ctx)).unwrap();
        block_on(seal(&f, &ctx)).unwrap();
        f.meta_set("name", name).unwrap();
        let bytes = f.to_file_bytes().unwrap();
        std::fs::write(&path, &bytes).unwrap();
        std::fs::write(
            path.with_extension("expected"),
            format!("{}\n", digest_of(&doc)),
        )
        .unwrap();
        lines.push((hex(&Sha256::digest(&bytes)), format!("{v}/{name}.cavecad")));
    }
    let text: String = lines.iter().map(|(h, p)| format!("{h}  {p}\n")).collect();
    std::fs::write(root().join("MANIFEST.sha256"), text).unwrap();
}
