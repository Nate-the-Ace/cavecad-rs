//! Assets are not in the cave file. A scan or a symbol in the cave is an entry (an object with a stable id and
//! its placement as ops); the picture itself is a file in the cave's package folder, named by a reference.
//! This module is what the references mean: how to tell a good file from a missing or changed one, and how a
//! symbol reference is resolved. Nothing here ever makes the cave unreadable: a bad reference is a condition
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

/// Checks one reference against the package `store`.
pub async fn check_asset<S: Store>(
    store: &S,
    path: &str,
    recorded: Option<&AssetCheck>,
) -> AssetStatus {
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

/// A symbol reference: a library entry's name and, when the map pinned one, its version (`wall-bat@2`).
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct SymbolRef {
    /// The entry's name.
    pub name: String,
    /// The version the map was drawn with; `None` for a reference made before versions existed.
    pub version: Option<String>,
}

impl SymbolRef {
    /// Reads `name` or `name@version`.
    pub fn parse(text: &str) -> SymbolRef {
        match text.rsplit_once('@') {
            Some((n, v)) if !n.is_empty() && !v.is_empty() => SymbolRef {
                name: n.to_string(),
                version: Some(v.to_string()),
            },
            _ => SymbolRef {
                name: text.to_string(),
                version: None,
            },
        }
    }

    /// The reference as text.
    pub fn text(&self) -> String {
        match &self.version {
            Some(v) => format!("{}@{v}", self.name),
            None => self.name.clone(),
        }
    }
}

/// Where a symbol reference was found.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum SymbolResolution {
    /// The package's own `symbols/` folder has it (at the pinned version, or any when unpinned).
    Package,
    /// The app's built-in set has it (at the pinned version, or any when unpinned).
    Builtin,
    /// The name exists but only at another version. Not substituted: the map shows a placeholder and offers
    /// to use `found`, so an old map never silently changes when a library does.
    VersionMismatch {
        /// The version the map pinned.
        pinned: String,
        /// The version that was found.
        found: String,
    },
    /// No library has the name.
    Missing,
}

/// Resolves a symbol reference. Lookup order: the package's `symbols/` folder first (a caver's own or a copy
/// kept with the map), then the app's built-in set. `package` and `builtin` answer with the version they hold
/// for a name, or `None`. An exact pinned version found anywhere wins over a mismatch elsewhere.
pub fn resolve_symbol(
    r: &SymbolRef,
    package: impl Fn(&str) -> Option<String>,
    builtin: impl Fn(&str) -> Option<String>,
) -> SymbolResolution {
    let held = [
        (package(&r.name), SymbolResolution::Package),
        (builtin(&r.name), SymbolResolution::Builtin),
    ];
    let mut mismatch = None;
    for (version, place) in held {
        match (version, &r.version) {
            (Some(_), None) => return place,
            (Some(v), Some(p)) if &v == p => return place,
            (Some(v), Some(p)) => {
                mismatch.get_or_insert(SymbolResolution::VersionMismatch {
                    pinned: p.clone(),
                    found: v,
                });
            }
            (None, _) => {}
        }
    }
    mismatch.unwrap_or(SymbolResolution::Missing)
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
        for bad in ["", "/etc/passwd", "../x", "scans//a"] {
            assert_eq!(
                block_on(check_asset(&s, bad, None)),
                AssetStatus::BadReference,
                "{bad}"
            );
        }
    }

    #[test]
    fn symbol_lookup_order_and_version_pin() {
        let pkg = |n: &str| (n == "mine").then(|| "1".to_string());
        let built = |n: &str| match n {
            "bat" => Some("2".to_string()),
            "mine" => Some("9".to_string()),
            _ => None,
        };
        let r = |t| resolve_symbol(&SymbolRef::parse(t), pkg, built);
        assert_eq!(r("mine@1"), SymbolResolution::Package);
        assert_eq!(
            r("mine"),
            SymbolResolution::Package,
            "package before built-in"
        );
        assert_eq!(
            r("bat"),
            SymbolResolution::Builtin,
            "unpinned takes what is there"
        );
        assert_eq!(r("bat@2"), SymbolResolution::Builtin);
        assert_eq!(
            r("bat@1"),
            SymbolResolution::VersionMismatch {
                pinned: "1".into(),
                found: "2".into()
            }
        );
        // pinned to the built-in's version while the package holds another: the exact one wins
        assert_eq!(r("mine@9"), SymbolResolution::Builtin);
        assert_eq!(r("nope@1"), SymbolResolution::Missing);
        assert_eq!(SymbolRef::parse("a@b@3").text(), "a@b@3");
        assert_eq!(SymbolRef::parse("plain").version, None);
    }
}
