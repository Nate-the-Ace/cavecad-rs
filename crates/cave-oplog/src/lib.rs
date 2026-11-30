//! The cave as an operation log: the rows a cave file holds, the storage interface they go through,
//! and the code that replays them into a [`cave_doc::Document`].
//!
//! A cave is a package: this file (operations and small settings) plus asset folders beside it (scans,
//! symbols, imagery). Pictures and symbols are never inside the file; see the `assets` module.
//!
//! Operations are the source of truth (with actor and logical clock, never wall time); everything else is
//! rebuilt from them. A log is stored through [`OpStore`], so this crate does no file access and builds for
//! the browser; `cave-sqlite` is the SQLite implementation, and [`SCHEMA_SQL`] is the same schema for any
//! other SQLite (the browser's SQLite WASM). See `docs/superpowers/specs/2026-11-29-free-tier-and-oplog-design.md`.

mod assets;
mod error;
mod legacy;
mod log;
mod memory;
mod row;
mod store;

pub use assets::{
    AssetCheck, AssetStatus, SymbolRef, SymbolResolution, check_asset, resolve_symbol, sha256_hex,
};
pub use error::OplogError;
pub use legacy::{ops_from_json, ops_to_json};
pub use log::{
    append_ops, drop_snapshot, load_document, ops_of, prune, save_document, update_snapshot,
};
pub use memory::MemoryOpStore;
pub use row::{OpKind, OpRow, decode, encode};
pub use store::{OpStore, Snapshot};

/// Version of the stored layout. A reader refuses a file with a newer one.
pub const FORMAT_VERSION: u32 = 1;

/// `meta` key holding the version of the app (the generator rules) that last wrote the cave, so a later app
/// can tell a map was built with older rules.
pub const META_GENERATOR: &str = "generator";

/// The schema of a cave file, for any SQLite. Same text native and in the browser, so moving a cave is copying rows.
pub const SCHEMA_SQL: &str = "
CREATE TABLE IF NOT EXISTS meta (
  key TEXT PRIMARY KEY,
  value TEXT NOT NULL
);
CREATE TABLE IF NOT EXISTS cave_ops (
  cave_id TEXT NOT NULL,
  n INTEGER NOT NULL,
  actor INTEGER NOT NULL,
  clock INTEGER NOT NULL,
  kind TEXT NOT NULL CHECK (kind IN ('create','remove','set')),
  field TEXT NOT NULL DEFAULT '',
  target_id TEXT NOT NULL,
  payload TEXT NOT NULL,
  PRIMARY KEY (cave_id, n),
  UNIQUE (cave_id, actor, clock, kind, target_id, field)
);
CREATE INDEX IF NOT EXISTS cave_ops_target ON cave_ops (cave_id, target_id, field);
CREATE TABLE IF NOT EXISTS cave_snapshot (
  cave_id TEXT PRIMARY KEY,
  up_to INTEGER NOT NULL,
  payload TEXT NOT NULL
);
CREATE TABLE IF NOT EXISTS asset_checks (
  path TEXT PRIMARY KEY,
  size INTEGER NOT NULL,
  sha256 TEXT NOT NULL
);
";
