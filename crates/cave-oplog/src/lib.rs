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
pub mod bench;
pub mod canon;
pub mod container;
mod error;
mod legacy;
mod log;
mod memory;
pub mod repair;
mod row;
mod store;
mod txn;

pub use assets::{AssetCheck, AssetStatus, check_asset, sha256_hex};
pub use error::OplogError;
pub use legacy::{ops_from_json, ops_to_json};
pub use log::{
    CHECKPOINT_EVERY, Keep, Levels, LoadReport, Recovery, RevertPlan, VerifyReport, append_ops,
    check_levels, drop_snapshot, init_store, load_document, load_report, ops_of, plan_revert,
    prune, read_all, recover, save_document, seal, update_snapshot, verify,
};
pub use memory::MemoryOpStore;
pub use row::{Decoded, OpKind, OpRow, PAYLOAD_VERSION, Upcasters, decode, decode_row, encode};
pub use store::{OpStore, Snapshot};
pub use txn::{
    ActorRow, AppendCtx, AppendReport, Checkpoint, QuarantineRow, TxnBatch, TxnMeta, UserRow,
    effective, settle_n_ops,
};

/// Version of the stored layout this build writes. A file whose `min_reader` is above it is refused.
pub const FORMAT_VERSION: u32 = 2;

/// The oldest app version that can read a file this build writes (`meta.min_reader`).
pub const MIN_READER: u32 = 2;

/// The oldest app version that may change a file this build writes (`meta.min_writer`).
pub const MIN_WRITER: u32 = 2;

/// `meta` key holding the version of the app (the generator rules) that last wrote the cave, so a later app
/// can tell a map was built with older rules.
pub const META_GENERATOR: &str = "generator";

/// `PRAGMA application_id` of a cave file: "CCAD" (0x43434144), so tools can tell what the file is.
pub const APPLICATION_ID: i64 = 0x4343_4144;

/// The schema of a cave file (format 2), for any SQLite: the same text natively and in the browser. Every table is
/// `STRICT`; `cave_ops` is append-only (the update trigger always aborts; the delete trigger aborts unless
/// `meta.prune_token` is set inside the prune transaction); `kind` has a shape check, not a list, so a newer version's
/// kinds can be carried. Create tables with `IF NOT EXISTS` only: never drop or alter a table of a version you did not make.
pub const SCHEMA_SQL: &str = "
PRAGMA application_id = 1128481092;
PRAGMA user_version = 2;
CREATE TABLE IF NOT EXISTS meta (key TEXT PRIMARY KEY, value TEXT NOT NULL) STRICT;
CREATE TABLE IF NOT EXISTS users (
  user_id TEXT PRIMARY KEY, kind TEXT NOT NULL DEFAULT 'guest', name TEXT NOT NULL DEFAULT '',
  guest_name TEXT NOT NULL DEFAULT '', member_id TEXT NOT NULL DEFAULT '') STRICT;
CREATE TABLE IF NOT EXISTS actors (
  actor INTEGER PRIMARY KEY, user_id TEXT NOT NULL DEFAULT '', name TEXT NOT NULL DEFAULT '',
  device TEXT NOT NULL DEFAULT '', first_seen INTEGER, seen_at INTEGER) STRICT;
CREATE TABLE IF NOT EXISTS txns (
  actor INTEGER NOT NULL, txn INTEGER NOT NULL,
  label TEXT NOT NULL DEFAULT '', detail TEXT NOT NULL DEFAULT '', scope TEXT NOT NULL DEFAULT '',
  grp INTEGER, undoes_actor INTEGER, undoes_txn INTEGER,
  n_ops INTEGER NOT NULL DEFAULT 1, recorded_at INTEGER,
  PRIMARY KEY (actor, txn)) STRICT, WITHOUT ROWID;
CREATE TABLE IF NOT EXISTS cave_ops (
  n INTEGER PRIMARY KEY AUTOINCREMENT,
  actor INTEGER NOT NULL, clock INTEGER NOT NULL, txn INTEGER NOT NULL,
  kind TEXT NOT NULL CHECK (kind GLOB '[a-z]*' AND length(kind) <= 24),
  field TEXT NOT NULL DEFAULT '', target_id TEXT NOT NULL,
  pv INTEGER NOT NULL DEFAULT 1,
  payload TEXT NOT NULL CHECK (json_valid(payload)),
  op_hash BLOB NOT NULL CHECK (length(op_hash) = 32),
  recorded_at INTEGER,
  UNIQUE (actor, clock)) STRICT;
CREATE INDEX IF NOT EXISTS cave_ops_target ON cave_ops (target_id, field);
CREATE INDEX IF NOT EXISTS cave_ops_txn ON cave_ops (actor, txn);
CREATE TABLE IF NOT EXISTS quarantine (n INTEGER PRIMARY KEY AUTOINCREMENT, reason TEXT NOT NULL, raw TEXT NOT NULL) STRICT;
CREATE TABLE IF NOT EXISTS checkpoints (
  up_to_n INTEGER PRIMARY KEY, op_count INTEGER NOT NULL, set_hash BLOB NOT NULL, created_at INTEGER) STRICT;
CREATE TABLE IF NOT EXISTS cave_snapshot (
  id INTEGER PRIMARY KEY CHECK (id = 1), up_to INTEGER NOT NULL,
  payload TEXT NOT NULL CHECK (json_valid(payload)),
  pruned_count INTEGER NOT NULL DEFAULT 0, pruned_set_hash BLOB NOT NULL DEFAULT x'0000000000000000000000000000000000000000000000000000000000000000') STRICT;
CREATE TABLE IF NOT EXISTS asset_checks (path TEXT PRIMARY KEY, size INTEGER NOT NULL, sha256 TEXT NOT NULL) STRICT;
CREATE TRIGGER IF NOT EXISTS cave_ops_no_update BEFORE UPDATE ON cave_ops
  BEGIN SELECT RAISE(ABORT, 'cave_ops is append-only'); END;
CREATE TRIGGER IF NOT EXISTS cave_ops_no_delete BEFORE DELETE ON cave_ops
  WHEN (SELECT value FROM meta WHERE key = 'prune_token') IS NULL
  BEGIN SELECT RAISE(ABORT, 'cave_ops is append-only; use prune'); END;
";
