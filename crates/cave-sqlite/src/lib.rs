//! A cave's SQLite file: the native side of the op-log format (`cave-oplog` holds the core).
//!
//! Not part of the browser build: SQLite is linked here, outside the wasm32-safe core. The file holds the
//! operations (the source of truth), a snapshot cache, and the recorded size and hash of each referenced asset.
//! Scan pages, symbols and other imagery are not in it: they are files in the package folder beside it.
//! The schema text is `cave_oplog::SCHEMA_SQL`, so the browser's SQLite WASM can open the same file.

use cave_oplog::{
    AssetCheck, FORMAT_VERSION, META_GENERATOR, OpRow, OpStore, OplogError, SCHEMA_SQL, Snapshot,
};
use cave_oplog::{OpKind, ops_from_json, ops_of, ops_to_json};
use rusqlite::{Connection, OptionalExtension, params};
use std::path::Path;
use std::sync::Mutex;

/// What kind of file some bytes are, from their first bytes.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum FileKind {
    /// A bare SQLite database (a native cave file as a native build keeps it while editing).
    Sqlite,
    /// The `.cavecad` container: the database, compressed at rest (`cave_oplog::container`).
    Container,
    /// A zip (the old `.cavecad`: `manifest.json`, `cave.json`, `scans/`).
    Zip,
    /// Something else.
    Unknown,
}

/// Tells a native cave file from the old zip form.
pub fn sniff(bytes: &[u8]) -> FileKind {
    if cave_oplog::container::is_container(bytes) {
        FileKind::Container
    } else if bytes.starts_with(b"SQLite format 3\0") {
        FileKind::Sqlite
    } else if bytes.starts_with(b"PK\x03\x04") || bytes.starts_with(b"PK\x05\x06") {
        FileKind::Zip
    } else {
        FileKind::Unknown
    }
}

fn store_err(e: rusqlite::Error) -> OplogError {
    OplogError::Store(e.to_string())
}

/// One open cave file.
pub struct CaveFile {
    conn: Mutex<Connection>,
    cave_id: String,
}

impl CaveFile {
    /// A new empty cave in memory (see [`CaveFile::to_bytes`]). `cave_id` comes from the caller: the core has no entropy.
    pub fn memory(cave_id: &str) -> Result<CaveFile, OplogError> {
        Self::init(Connection::open_in_memory().map_err(store_err)?, cave_id)
    }

    /// Creates a new cave file at `path` (it must not hold a cave already).
    pub fn create(path: &Path, cave_id: &str) -> Result<CaveFile, OplogError> {
        Self::init(Connection::open(path).map_err(store_err)?, cave_id)
    }

    fn init(conn: Connection, cave_id: &str) -> Result<CaveFile, OplogError> {
        conn.execute_batch(SCHEMA_SQL).map_err(store_err)?;
        let f = CaveFile {
            conn: Mutex::new(conn),
            cave_id: cave_id.to_string(),
        };
        f.set_meta_if_absent("format_version", &FORMAT_VERSION.to_string())?;
        f.set_meta_if_absent("cave_id", cave_id)?;
        f.check_version()?;
        Ok(f)
    }

    /// Opens an existing cave file. Refuses a file that is not a cave, or is newer than this build reads.
    pub fn open(path: &Path) -> Result<CaveFile, OplogError> {
        let mut head = [0u8; 8];
        let packed = std::fs::File::open(path)
            .and_then(|mut f| std::io::Read::read_exact(&mut f, &mut head))
            .is_ok()
            && cave_oplog::container::is_container(&head);
        if packed {
            // a compressed cave is opened whole (into memory); [`CaveFile::write_file`] puts it back
            let bytes = std::fs::read(path).map_err(|e| OplogError::Store(e.to_string()))?;
            return Self::from_bytes(&bytes);
        }
        Self::adopt(Connection::open(path).map_err(store_err)?)
    }

    /// Opens a cave file held in memory (the bytes of a `.cavecad`: the container, or a bare database).
    pub fn from_bytes(bytes: &[u8]) -> Result<CaveFile, OplogError> {
        let db = cave_oplog::container::unpack(bytes)?;
        let mut conn = Connection::open_in_memory().map_err(store_err)?;
        conn.deserialize_read_exact("main", db.as_ref(), db.len(), false)
            .map_err(store_err)?;
        Self::adopt(conn)
    }

    fn adopt(conn: Connection) -> Result<CaveFile, OplogError> {
        let has_meta: bool = conn
            .query_row(
                "SELECT count(*) > 0 FROM sqlite_master WHERE type='table' AND name='meta'",
                [],
                |r| r.get(0),
            )
            .map_err(|_| OplogError::Decode("not a CaveCAD cave file".into()))?;
        if !has_meta {
            return Err(OplogError::Decode("not a CaveCAD cave file".into()));
        }
        let cave_id: String = conn
            .query_row("SELECT value FROM meta WHERE key='cave_id'", [], |r| {
                r.get(0)
            })
            .map_err(|_| OplogError::Decode("the file has no cave id".into()))?;
        let f = CaveFile {
            conn: Mutex::new(conn),
            cave_id,
        };
        f.check_version()?;
        // tables a future version may have added are created, never altered
        f.lock().execute_batch(SCHEMA_SQL).map_err(store_err)?;
        Ok(f)
    }

    fn check_version(&self) -> Result<(), OplogError> {
        let found: u32 = self
            .meta("format_version")?
            .and_then(|v| v.parse().ok())
            .ok_or_else(|| OplogError::Decode("the file has no format version".into()))?;
        if found > FORMAT_VERSION {
            return Err(OplogError::NewerFormat {
                found,
                supported: FORMAT_VERSION,
            });
        }
        Ok(())
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, Connection> {
        self.conn.lock().expect("cave file lock")
    }

    /// The `.cavecad` as it is kept at rest: the database in the container, compressed.
    pub fn to_file_bytes(&self) -> Result<Vec<u8>, OplogError> {
        Ok(cave_oplog::container::pack(
            &self.to_bytes()?,
            cave_oplog::container::Codec::Deflate,
        ))
    }

    /// Writes the compressed `.cavecad` to `path` (replacing what is there, through a temporary file so a failed
    /// write never leaves half a cave). Open it again with [`CaveFile::open`].
    pub fn write_file(&self, path: &Path) -> Result<(), OplogError> {
        let bytes = self.to_file_bytes()?;
        let tmp = path.with_extension("cavecad.tmp");
        std::fs::write(&tmp, bytes).map_err(|e| OplogError::Store(e.to_string()))?;
        std::fs::rename(&tmp, path).map_err(|e| OplogError::Store(e.to_string()))
    }

    /// The database as bytes, bare (not compressed): what [`CaveFile::to_file_bytes`] packs.
    pub fn to_bytes(&self) -> Result<Vec<u8>, OplogError> {
        let mut c = self.lock();
        let data = c.serialize("main").map_err(store_err)?;
        Ok(data.to_vec())
    }

    /// This cave's id.
    pub fn cave_id(&self) -> &str {
        &self.cave_id
    }

    /// A value from `meta` (`app`, `name`, ...).
    pub fn meta(&self, key: &str) -> Result<Option<String>, OplogError> {
        self.lock()
            .query_row("SELECT value FROM meta WHERE key=?1", [key], |r| r.get(0))
            .optional()
            .map_err(store_err)
    }

    /// Sets a `meta` value.
    pub fn set_meta(&self, key: &str, value: &str) -> Result<(), OplogError> {
        self.lock()
            .execute(
                "INSERT INTO meta (key, value) VALUES (?1, ?2) ON CONFLICT(key) DO UPDATE SET value=excluded.value",
                [key, value],
            )
            .map(|_| ())
            .map_err(store_err)
    }

    fn set_meta_if_absent(&self, key: &str, value: &str) -> Result<(), OplogError> {
        self.lock()
            .execute(
                "INSERT OR IGNORE INTO meta (key, value) VALUES (?1, ?2)",
                [key, value],
            )
            .map(|_| ())
            .map_err(store_err)
    }

    /// The version of the app that last wrote this cave (its generator rules), if stamped.
    pub fn generator(&self) -> Result<Option<String>, OplogError> {
        self.meta(META_GENERATOR)
    }

    /// Stamps the cave with the app version writing it now.
    pub fn stamp_generator(&self, version: &str) -> Result<(), OplogError> {
        self.set_meta(META_GENERATOR, version)
    }

    /// Records what a referenced file looked like when it was added (a check, not storage).
    pub fn record_asset(&self, check: &AssetCheck) -> Result<(), OplogError> {
        self.lock()
            .execute(
                "INSERT INTO asset_checks (path, size, sha256) VALUES (?1, ?2, ?3) ON CONFLICT(path) DO UPDATE SET size=excluded.size, sha256=excluded.sha256",
                params![check.path, check.size as i64, check.sha256],
            )
            .map(|_| ())
            .map_err(store_err)
    }

    /// What was recorded for a reference, if anything.
    pub fn asset_check(&self, path: &str) -> Result<Option<AssetCheck>, OplogError> {
        self.lock()
            .query_row(
                "SELECT path, size, sha256 FROM asset_checks WHERE path=?1",
                [path],
                |r| {
                    Ok(AssetCheck {
                        path: r.get(0)?,
                        size: r.get::<_, i64>(1)? as u64,
                        sha256: r.get(2)?,
                    })
                },
            )
            .optional()
            .map_err(store_err)
    }

    /// Loads an existing cave in the old form: `cave.json` (the ops). Its scan pages and surface files are not
    /// taken into the file: the caller writes them into the package folder and records them with
    /// [`CaveFile::record_asset`]. A bad file writes nothing.
    pub fn import_legacy(&self, cave_json: &str) -> Result<u64, OplogError> {
        let ops = ops_from_json(cave_json)?;
        let rows: Vec<_> = ops.iter().map(cave_oplog::encode).collect();
        self.append_sync(&rows)
    }

    /// The cave in the old form: the ops as `cave.json` text.
    pub fn export_legacy(&self) -> Result<String, OplogError> {
        Ok(ops_to_json(&block_on(ops_of(self))?))
    }
}

fn row_of(r: &rusqlite::Row<'_>) -> rusqlite::Result<(u64, OpRow)> {
    let kind: String = r.get(3)?;
    Ok((
        r.get::<_, i64>(0)? as u64,
        OpRow {
            actor: r.get::<_, i64>(1)? as u64,
            clock: r.get::<_, i64>(2)? as u64,
            kind: OpKind::parse(&kind).unwrap_or(OpKind::Set),
            field: r.get(4)?,
            target_id: r.get(5)?,
            payload: r.get(6)?,
        },
    ))
}

const COLS: &str = "n, actor, clock, kind, field, target_id, payload";

impl CaveFile {
    fn append_sync(&self, rows: &[OpRow]) -> Result<u64, OplogError> {
        let mut c = self.lock();
        let tx = c.transaction().map_err(store_err)?;
        let mut head: i64 = tx
            .query_row(
                "SELECT max(coalesce((SELECT max(n) FROM cave_ops WHERE cave_id=?1), 0), coalesce((SELECT up_to FROM cave_snapshot WHERE cave_id=?1), 0))",
                [&self.cave_id],
                |r| r.get(0),
            )
            .map_err(store_err)?;
        let mut added = 0;
        {
            let mut st = tx
                .prepare(
                    "INSERT OR IGNORE INTO cave_ops (cave_id, n, actor, clock, kind, field, target_id, payload) VALUES (?1,?2,?3,?4,?5,?6,?7,?8)",
                )
                .map_err(store_err)?;
            for r in rows {
                let n = st
                    .execute(params![
                        self.cave_id,
                        head + 1,
                        r.actor as i64,
                        r.clock as i64,
                        r.kind.as_str(),
                        r.field,
                        r.target_id,
                        r.payload
                    ])
                    .map_err(store_err)?;
                if n > 0 {
                    head += 1;
                    added += 1;
                }
            }
        }
        tx.commit().map_err(store_err)?;
        Ok(added)
    }

    fn query_rows(
        &self,
        sql: &str,
        args: &[&dyn rusqlite::ToSql],
    ) -> Result<Vec<(u64, OpRow)>, OplogError> {
        let c = self.lock();
        let mut st = c.prepare(sql).map_err(store_err)?;
        st.query_map(args, row_of)
            .map_err(store_err)?
            .collect::<Result<_, _>>()
            .map_err(store_err)
    }
}

/// The store methods never wait, so a future from them is ready on its first poll.
fn block_on<T>(fut: impl std::future::Future<Output = T>) -> T {
    use std::task::{Context, Poll, Waker};
    let mut fut = std::pin::pin!(fut);
    match fut.as_mut().poll(&mut Context::from_waker(Waker::noop())) {
        Poll::Ready(v) => v,
        Poll::Pending => unreachable!("a SQLite store never waits"),
    }
}

impl OpStore for CaveFile {
    async fn append(&self, rows: &[OpRow]) -> Result<u64, OplogError> {
        self.append_sync(rows)
    }

    async fn read_ops(&self, after: u64) -> Result<Vec<(u64, OpRow)>, OplogError> {
        self.query_rows(
            &format!("SELECT {COLS} FROM cave_ops WHERE cave_id=?1 AND n>?2 ORDER BY n"),
            &[&self.cave_id, &(after as i64)],
        )
    }

    async fn ops_for_target(
        &self,
        target_id: &str,
        field: Option<&str>,
    ) -> Result<Vec<(u64, OpRow)>, OplogError> {
        match field {
            Some(f) => self.query_rows(
                &format!("SELECT {COLS} FROM cave_ops WHERE cave_id=?1 AND target_id=?2 AND field=?3 ORDER BY n"),
                &[&self.cave_id, &target_id, &f],
            ),
            None => self.query_rows(
                &format!("SELECT {COLS} FROM cave_ops WHERE cave_id=?1 AND target_id=?2 ORDER BY n"),
                &[&self.cave_id, &target_id],
            ),
        }
    }

    async fn snapshot(&self) -> Result<Option<Snapshot>, OplogError> {
        self.lock()
            .query_row(
                "SELECT up_to, payload FROM cave_snapshot WHERE cave_id=?1",
                [&self.cave_id],
                |r| {
                    Ok(Snapshot {
                        up_to: r.get::<_, i64>(0)? as u64,
                        payload: r.get(1)?,
                    })
                },
            )
            .optional()
            .map_err(store_err)
    }

    async fn head(&self) -> Result<u64, OplogError> {
        let c = self.lock();
        c.query_row(
            "SELECT max(coalesce((SELECT max(n) FROM cave_ops WHERE cave_id=?1), 0), coalesce((SELECT up_to FROM cave_snapshot WHERE cave_id=?1), 0))",
            [&self.cave_id],
            |r| r.get::<_, i64>(0),
        )
        .map(|v| v as u64)
        .map_err(store_err)
    }

    async fn put_snapshot(&self, snapshot: &Snapshot) -> Result<(), OplogError> {
        let mut c = self.lock();
        let tx = c.transaction().map_err(store_err)?;
        let have: Option<i64> = tx
            .query_row(
                "SELECT up_to FROM cave_snapshot WHERE cave_id=?1",
                [&self.cave_id],
                |r| r.get(0),
            )
            .optional()
            .map_err(store_err)?;
        if let Some(h) = have
            && snapshot.up_to <= h as u64
        {
            return Err(OplogError::SnapshotBackwards {
                have: h as u64,
                offered: snapshot.up_to,
            });
        }
        tx.execute(
            "INSERT INTO cave_snapshot (cave_id, up_to, payload) VALUES (?1,?2,?3) ON CONFLICT(cave_id) DO UPDATE SET up_to=excluded.up_to, payload=excluded.payload",
            params![self.cave_id, snapshot.up_to as i64, snapshot.payload],
        )
        .map_err(store_err)?;
        tx.commit().map_err(store_err)
    }

    async fn drop_snapshot(&self) -> Result<(), OplogError> {
        let c = self.lock();
        // the log was pruned when rows were numbered but the first is gone
        let pruned: bool = c
            .query_row(
                "SELECT (SELECT count(*) FROM cave_ops WHERE cave_id=?1 AND n=1) = 0 AND (SELECT count(*) FROM cave_snapshot WHERE cave_id=?1 AND up_to>0) > 0",
                [&self.cave_id],
                |r| r.get(0),
            )
            .map_err(store_err)?;
        if pruned {
            return Err(OplogError::Store(
                "the log was pruned; its snapshot is the only record".into(),
            ));
        }
        c.execute(
            "DELETE FROM cave_snapshot WHERE cave_id=?1",
            [&self.cave_id],
        )
        .map(|_| ())
        .map_err(store_err)
    }

    async fn prune(&self, up_to: u64) -> Result<(), OplogError> {
        let mut c = self.lock();
        let tx = c.transaction().map_err(store_err)?;
        let have: Option<i64> = tx
            .query_row(
                "SELECT up_to FROM cave_snapshot WHERE cave_id=?1",
                [&self.cave_id],
                |r| r.get(0),
            )
            .optional()
            .map_err(store_err)?;
        if have.is_none_or(|h| (h as u64) < up_to) {
            return Err(OplogError::Store(
                "rows can only be pruned up to the snapshot".into(),
            ));
        }
        tx.execute(
            "DELETE FROM cave_ops WHERE cave_id=?1 AND n<=?2",
            params![self.cave_id, up_to as i64],
        )
        .map_err(store_err)?;
        tx.commit().map_err(store_err)
    }
}
