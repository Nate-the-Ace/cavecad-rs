//! Versions and custom additions. Every symbol has a version; a map may pin the version it was drawn with
//! (`sym-stalactite@2`), and a cave's package can carry its own libraries (JSON files in its `symbols/` folder)
//! next to the built-in set. Resolution never substitutes silently: see [`resolve_symbol`].

use crate::{Prim, Symbol, catalogue, is_symbol_key};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

/// A symbol reference: a key and, when the map pinned one, its version (`sym-bat@2`).
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct SymbolRef {
    /// The symbol's key (`sym-bat`).
    pub name: String,
    /// The version the map was drawn with; `None` for a reference made before versions existed.
    pub version: Option<String>,
}

impl SymbolRef {
    /// Reads `key` or `key@version`.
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
    /// The package's own libraries have it (at the pinned version, or any when unpinned).
    Package,
    /// The app's built-in set has it (at the pinned version, or any when unpinned).
    Builtin,
    /// The key exists but only at another version. Not substituted: the map shows a placeholder and offers to
    /// use `found`, so an old map never silently changes when a library does.
    VersionMismatch {
        /// The version the map pinned.
        pinned: String,
        /// The version that was found.
        found: String,
    },
    /// No library has the key.
    Missing,
}

/// Resolves a reference. Lookup order: the package's libraries first (a caver's own, or a copy kept with the
/// map), then the built-in set. `package` and `builtin` answer with the version they hold for a key, or `None`.
/// An exact pinned version found anywhere wins over a mismatch elsewhere.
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

/// A caver's own symbols: one JSON file in a package's `symbols/` folder, `{"name": "...", "symbols": [...]}`
/// with each symbol in the same shape as the built-in data. Keys must start `sym-`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Library {
    /// The library's name (shown to people).
    pub name: String,
    /// Its symbols.
    pub symbols: Vec<Symbol>,
}

impl Library {
    /// Reads and checks a library file: every key a symbol key, no repeats, every drawing finite and non-empty.
    /// A bad file is refused whole with the reason.
    pub fn from_json(text: &str) -> Result<Library, String> {
        let lib: Library = serde_json::from_str(text).map_err(|e| e.to_string())?;
        let mut seen = BTreeSet::new();
        for s in &lib.symbols {
            if !is_symbol_key(&s.key) {
                return Err(format!(
                    "{:?} is not a symbol key (it must start with sym-)",
                    s.key
                ));
            }
            if !seen.insert((s.key.as_str(), s.version)) {
                return Err(format!("{} version {} appears twice", s.key, s.version));
            }
            let ok = !s.prims.is_empty()
                && s.prims.iter().all(|p| match p {
                    Prim::Circle { c, r, .. } => {
                        c.iter().all(|x| x.is_finite()) && r.is_finite() && *r > 0.0
                    }
                    Prim::Poly { pts, .. } => {
                        pts.len() >= 2 && pts.iter().flatten().all(|x| x.is_finite())
                    }
                });
            if !ok {
                return Err(format!("{} has no usable drawing", s.key));
            }
        }
        Ok(lib)
    }
}

/// The symbols a cave can use: the built-in set plus the libraries of its package.
#[derive(Clone, Debug, Default)]
pub struct SymbolSet {
    libraries: Vec<Library>,
}

impl SymbolSet {
    /// Just the built-in set.
    pub fn new() -> SymbolSet {
        SymbolSet::default()
    }

    /// Adds a package library. An earlier library wins over a later one for the same key and version.
    pub fn with_library(mut self, lib: Library) -> SymbolSet {
        self.libraries.push(lib);
        self
    }

    fn package_version(&self, key: &str, want: Option<&str>) -> Option<&Symbol> {
        self.libraries
            .iter()
            .flat_map(|l| &l.symbols)
            .filter(|s| s.key == key)
            .filter(|s| want.is_none_or(|w| s.version.to_string() == w))
            .max_by_key(|s| s.version)
    }

    fn builtin_version(key: &str, want: Option<&str>) -> Option<&'static Symbol> {
        catalogue()
            .iter()
            .find(|s| s.key == key && want.is_none_or(|w| s.version.to_string() == w))
    }

    /// Finds the symbol a reference means, and says how: package, built-in, wrong version, or missing. Only
    /// `Package` and `Builtin` give a symbol; a mismatch gives none, so the caller shows a placeholder.
    pub fn find(&self, reference: &str) -> (Option<&Symbol>, SymbolResolution) {
        let r = SymbolRef::parse(reference);
        let want = r.version.as_deref();
        // the version a place holds for a key: the pinned one if it has it, else its newest
        let held = |key: &str| {
            self.package_version(key, want)
                .or_else(|| self.package_version(key, None))
                .map(|s| s.version.to_string())
        };
        let built = |key: &str| {
            Self::builtin_version(key, want)
                .or_else(|| Self::builtin_version(key, None))
                .map(|s| s.version.to_string())
        };
        let res = resolve_symbol(&r, held, built);
        let symbol = match res {
            SymbolResolution::Package => self.package_version(&r.name, want),
            SymbolResolution::Builtin => Self::builtin_version(&r.name, want),
            _ => None,
        };
        (symbol, res)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn arrow(key: &str, version: u32) -> String {
        format!(
            r#"{{"key":"{key}","block":"","set":"mine","name":"Mine","uis":"","category":"Mine","layer":"MINE","version":{version},"prims":[{{"t":"poly","pts":[[0,0],[0,1]]}}]}}"#
        )
    }

    fn lib(symbols: &[String]) -> Library {
        Library::from_json(&format!(
            r#"{{"name":"Mine","symbols":[{}]}}"#,
            symbols.join(",")
        ))
        .unwrap()
    }

    #[test]
    fn every_built_in_is_version_one_and_old_data_still_reads() {
        assert!(catalogue().iter().all(|s| s.version == 1));
    }

    #[test]
    fn lookup_order_and_version_pin() {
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
        assert_eq!(r("mine@9"), SymbolResolution::Builtin, "the exact pin wins");
        assert_eq!(r("nope@1"), SymbolResolution::Missing);
        assert_eq!(SymbolRef::parse("a@b@3").text(), "a@b@3");
        assert_eq!(SymbolRef::parse("plain").version, None);
    }

    #[test]
    fn built_ins_resolve_pinned_unpinned_and_never_silently_change() {
        let set = SymbolSet::new();
        let (s, how) = set.find("sym-stalactite");
        assert!(s.is_some() && how == SymbolResolution::Builtin);
        assert!(set.find("sym-stalactite@1").0.is_some());
        // a map pinned to a version this app does not have gets a placeholder, not another drawing
        let (s, how) = set.find("sym-stalactite@7");
        assert!(s.is_none());
        assert_eq!(
            how,
            SymbolResolution::VersionMismatch {
                pinned: "7".into(),
                found: "1".into()
            }
        );
        assert_eq!(set.find("sym-nothing").1, SymbolResolution::Missing);
    }

    #[test]
    fn a_package_library_adds_symbols_and_versions_without_touching_built_ins() {
        let set = SymbolSet::new().with_library(lib(&[
            arrow("sym-my-marker", 1),
            arrow("sym-my-marker", 2),
            arrow("sym-stalactite", 5), // the caver's own take on a built-in name
        ]));
        assert_eq!(
            set.find("sym-my-marker").0.unwrap().version,
            2,
            "unpinned: newest"
        );
        assert_eq!(
            set.find("sym-my-marker@1").0.unwrap().version,
            1,
            "an old map keeps its drawing"
        );
        assert_eq!(set.find("sym-my-marker@2").1, SymbolResolution::Package);
        assert_eq!(
            set.find("sym-my-marker@3").1,
            SymbolResolution::VersionMismatch {
                pinned: "3".into(),
                found: "2".into()
            }
        );
        // package first for an unpinned reference; a pin to the built-in version still gets the built-in
        assert_eq!(set.find("sym-stalactite").0.unwrap().set, "mine");
        let (s, how) = set.find("sym-stalactite@1");
        assert_eq!(
            (s.unwrap().set.as_str(), how),
            ("nss", SymbolResolution::Builtin)
        );
        // without the library the custom key is missing, and the built-ins are as before
        assert_eq!(
            SymbolSet::new().find("sym-my-marker").1,
            SymbolResolution::Missing
        );
    }

    #[test]
    fn bad_library_files_are_refused_with_a_reason() {
        for (text, why) in [
            ("not json".to_string(), ""),
            (format!(r#"{{"name":"x","symbols":[{}]}}"#, arrow("stalactite", 1)), "sym-"),
            (format!(r#"{{"name":"x","symbols":[{},{}]}}"#, arrow("sym-a", 1), arrow("sym-a", 1)), "twice"),
            (r#"{"name":"x","symbols":[{"key":"sym-a","block":"","set":"x","name":"","uis":"","category":"","layer":"","prims":[]}]}"#.into(), "drawing"),
        ] {
            let err = Library::from_json(&text).unwrap_err();
            assert!(err.contains(why), "{err}");
        }
    }
}
