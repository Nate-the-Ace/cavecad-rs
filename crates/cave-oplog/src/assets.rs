//! Assets are not in the cave file. A scan or a symbol in the cave is an entry (an object with a stable id and
//! its placement as ops); the picture itself is a file in the cave's package folder, named by a reference.
//! This module is what the references mean: how to tell a good file from a missing or changed one (symbol
//! references are resolved in `cave-symbols`). Nothing here ever makes the cave unreadable: a bad reference is a condition
//! the map shows (a placeholder) and the app can name.

use cave_store::{Store, StoreError, StorePath};
use sha2::{Digest, Sha256};

/// The lowercase hex SHA-256 of `bytes`.
pub fn sha256_hex(bytes: &[u8]) -> String {
    Sha256::digest(bytes)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

/// What the cave recorded about a referenced file when it was added: a check, never the file's storage.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct AssetCheck {
    /// The reference: the file's path inside the package (`scans/page-1.png`).
    pub path: String,
    /// Its size in bytes when recorded.
    pub size: u64,
    /// Its SHA-256 (lowercase hex) when recorded.
    pub sha256: String,
}

impl AssetCheck {
    /// The record for a file as it is now.
    pub fn of(path: &str, bytes: &[u8]) -> AssetCheck {
        AssetCheck {
            path: path.to_string(),
            size: bytes.len() as u64,
            sha256: sha256_hex(bytes),
        }
    }
}

/// How a reference stands against the package.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum AssetStatus {
    /// The file is there and matches what was recorded (or nothing was recorded to compare).
    Ok,
    /// No file at the reference. The entry stays; the map draws a placeholder.
    Missing,
    /// A file is there but is not the one recorded (size or hash differs). It is still used; the app says so.
    Changed,
    /// The reference is not a valid path inside the package (absolute, `..`, empty).
    BadReference,
    /// The store failed reading it (permission, network); try again.
    Unreadable(String),
}

/// Checks one reference against the package `store`. One scan file can hold several sketches, each its own entry
/// with a piece mark on the path (`page.png|#2`); they all refer to the one file, which is what is checked.
pub async fn check_asset<S: Store>(
    store: &S,
    path: &str,
    recorded: Option<&AssetCheck>,
) -> AssetStatus {
    let path = cave_scans::split_piece(path).0;
    let Ok(sp) = StorePath::new(path) else {
        return AssetStatus::BadReference;
    };
    match store.read(&sp).await {
        Err(StoreError::NotFound) => AssetStatus::Missing,
        Err(e) => AssetStatus::Unreadable(format!("{e:?}")),
        Ok((bytes, _)) => match recorded {
            Some(r) if r.size != bytes.len() as u64 || r.sha256 != sha256_hex(&bytes) => {
                AssetStatus::Changed
            }
            _ => AssetStatus::Ok,
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use cave_store::{Expect, MemoryStore};
    use pollster::block_on;

    fn put(s: &MemoryStore, p: &str, d: &[u8]) {
        block_on(s.write(&StorePath::new(p).unwrap(), d, Expect::Any)).unwrap();
    }

    #[test]
    fn sha256_known_answer() {
        assert_eq!(
            sha256_hex(b"abc"),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
    }

    #[test]
    fn references_are_ok_missing_changed_or_bad() {
        let s = MemoryStore::new();
        put(&s, "scans/a.png", b"page");
        let rec = AssetCheck::of("scans/a.png", b"page");
        assert_eq!(
            block_on(check_asset(&s, "scans/a.png", Some(&rec))),
            AssetStatus::Ok
        );
        assert_eq!(
            block_on(check_asset(&s, "scans/a.png", None)),
            AssetStatus::Ok
        );
        assert_eq!(
            block_on(check_asset(&s, "scans/b.png", Some(&rec))),
            AssetStatus::Missing
        );
        put(&s, "scans/a.png", b"edited");
        assert_eq!(
            block_on(check_asset(&s, "scans/a.png", Some(&rec))),
            AssetStatus::Changed
        );
        // a second sketch on the same page is the same file
        assert_eq!(
            block_on(check_asset(
                &s,
                &cave_scans::piece_path("scans/a.png", 2),
                None
            )),
            AssetStatus::Ok
        );
        for bad in ["", "/etc/passwd", "../x", "scans//a"] {
            assert_eq!(
                block_on(check_asset(&s, bad, None)),
                AssetStatus::BadReference,
                "{bad}"
            );
        }
    }
}
