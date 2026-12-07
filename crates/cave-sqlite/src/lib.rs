//! A cave's SQLite file: the native side of the op-log format (`cave-oplog` holds the core).
//!
//! Not part of the browser build: SQLite is linked here, outside the wasm32-safe core. The file holds the
//! operations (the source of truth) with their transactions, hashes and checkpoints, who made them, a snapshot cache,
//! and the recorded size and hash of each referenced asset. Scan pages, symbols and other imagery are not in it:
//! they are files in the package folder beside it. The schema text is `cave_oplog::SCHEMA_SQL`, so the browser's
//! SQLite WASM opens the same file. At rest the file is the compressed container (`cave_oplog::container`).

use cave_oplog::{
    ActorRow, AppendCtx, AppendReport, AssetCheck, Checkpoint, META_GENERATOR, MemoryOpStore,
    OpRow, OpStore, OplogError, QuarantineRow, SCHEMA_SQL, Snapshot, TxnBatch, TxnMeta, UserRow,
    init_store, ops_from_json, ops_of, ops_to_json,
};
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
    /// A zip (a cave sent with its scans: the package zipped, or a whole exported project).
    Zip,
    /// Something else.
    Unknown,
}

/// Tells a native cave file from a zip.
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

/// u64 stamps are kept as the same bits in SQLite's signed integer.
fn i(v: u64) -> i64 {
    v as i64
}

fn u(v: i64) -> u64 {
    v as u64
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

/// One open cave file.
pub struct CaveFile {
    conn: Mutex<Connection>,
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
        };
        block_on(init_store(&f, cave_id, "", ""))?;
        block_on(cave_oplog::check_levels(&f))?;
        Ok(f)
    }

    /// Opens an existing cave file (a bare database, or the compressed container, which is opened whole into memory).
    /// Refuses a file that is not a cave, was made by an earlier test version, or needs a newer reader.
    pub fn open(path: &Path) -> Result<CaveFile, OplogError> {
        let mut head = [0u8; 8];
        let packed = std::fs::File::open(path)
            .and_then(|mut f| std::io::Read::read_exact(&mut f, &mut head))
            .is_ok()
            && cave_oplog::container::is_container(&head);
        if packed {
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
        let not_cave = || OplogError::Decode("not a CaveCAD cave file".into());
        let has_meta: bool = conn
            .query_row(
                "SELECT count(*) > 0 FROM sqlite_master WHERE type='table' AND name='meta'",
                [],
                |r| r.get(0),
            )
            .map_err(|_| not_cave())?;
        if !has_meta {
            return Err(not_cave());
        }
        let f = CaveFile {
            conn: Mutex::new(conn),
        };
        // the version check comes before anything else touches the file
        block_on(cave_oplog::check_levels(&f))?;
        // tables a later version added are left as they are; ours are created only when missing
        f.lock().execute_batch(SCHEMA_SQL).map_err(store_err)?;
        Ok(f)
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

    /// Writes the compressed `.cavecad` to `path` through a temporary file, so a failed write never leaves half a cave.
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

    /// `PRAGMA integrity_check` (SQLite's own check of the file), as the sentences it returns; `["ok"]` when fine.
    pub fn integrity_check(&self) -> Result<Vec<String>, OplogError> {
        let c = self.lock();
        let mut st = c.prepare("PRAGMA integrity_check").map_err(store_err)?;
        st.query_map([], |r| r.get(0))
            .map_err(store_err)?
            .collect::<Result<_, _>>()
            .map_err(store_err)
    }

    /// A `PRAGMA` number (`application_id`, `user_version`, ...).
    pub fn pragma(&self, name: &str) -> Result<i64, OplogError> {
        self.lock()
            .query_row(&format!("PRAGMA {name}"), [], |r| r.get(0))
            .map_err(store_err)
    }

    /// This cave's id.
    pub fn cave_id(&self) -> String {
        self.meta_get("cave_id").ok().flatten().unwrap_or_default()
    }

    /// A `meta` value.
    pub fn meta_get(&self, key: &str) -> Result<Option<String>, OplogError> {
        self.lock()
            .query_row("SELECT value FROM meta WHERE key=?1", [key], |r| r.get(0))
            .optional()
            .map_err(store_err)
    }

    /// Sets a `meta` value.
    pub fn meta_set(&self, key: &str, value: &str) -> Result<(), OplogError> {
        self.lock()
            .execute(
                "INSERT INTO meta (key, value) VALUES (?1, ?2) ON CONFLICT(key) DO UPDATE SET value=excluded.value",
                [key, value],
            )
            .map(|_| ())
            .map_err(store_err)
    }

    /// The version of the app that last wrote this cave (its generator rules), if stamped.
    pub fn generator(&self) -> Result<Option<String>, OplogError> {
        Ok(self.meta_get(META_GENERATOR)?.filter(|g| !g.is_empty()))
    }

    /// Stamps the cave with the app version writing it now.
    pub fn stamp_generator(&self, version: &str) -> Result<(), OplogError> {
        self.meta_set(META_GENERATOR, version)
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

    /// Loads a cave given as ops JSON (what the engine's `sync_snapshot` gives). A bad file writes nothing.
    pub fn import_ops_json(&self, cave_json: &str, ctx: &AppendCtx) -> Result<u64, OplogError> {
        let ops = ops_from_json(cave_json)?;
        Ok(block_on(cave_oplog::append_ops(self, &ops, ctx))?.added)
    }

    /// The cave as ops JSON.
    pub fn export_ops_json(&self) -> Result<String, OplogError> {
        Ok(ops_to_json(&block_on(ops_of(self))?))
    }

    /// The whole file as an in-memory image (the form the browser reads and writes), for tests and tools.
    pub fn to_image(&self) -> Result<MemoryOpStore, OplogError> {
        let m = MemoryOpStore::new();
        block_on(async {
            for k in [
                "format_version",
                "min_reader",
                "min_writer",
                "cave_id",
                "name",
                "generator",
                "set_hash",
                "op_count",
            ] {
                if let Some(v) = self.meta(k).await? {
                    m.set_meta(k, &v).await?;
                }
            }
            for u in self.users().await? {
                m.put_user(&u).await?;
            }
            for a in self.actors().await? {
                m.put_actor(&a).await?;
            }
            let mut txns = self.txns().await?;
            txns.sort_by_key(|t| (t.actor, t.txn));
            // rows go back in n order, with their transactions
            for (_, r) in self.read_ops(0).await? {
                let meta = txns
                    .iter()
                    .find(|t| t.actor == r.actor && t.txn == r.txn)
                    .cloned()
                    .unwrap_or_else(|| TxnMeta {
                        actor: r.actor,
                        txn: r.txn,
                        label: String::new(),
                        detail: String::new(),
                        scope: String::new(),
                        grp: None,
                        undoes: None,
                        n_ops: 1,
                        recorded_at: None,
                    });
                m.append_txn(
                    &TxnBatch {
                        meta,
                        rows: vec![r],
                    },
                    &AppendCtx::default(),
                )
                .await?;
            }
            for c in self.checkpoints().await? {
                m.put_checkpoint(&c).await?;
            }
            Ok::<(), OplogError>(())
        })?;
        Ok(m)
    }
}

const COLS: &str =
    "n, actor, clock, txn, kind, field, target_id, pv, payload, op_hash, recorded_at";

fn row_of(r: &rusqlite::Row<'_>) -> rusqlite::Result<(u64, OpRow)> {
    let h: Vec<u8> = r.get(9)?;
    let mut op_hash = [0u8; 32];
    if h.len() == 32 {
        op_hash.copy_from_slice(&h);
    }
    Ok((
        u(r.get::<_, i64>(0)?),
        OpRow {
            actor: u(r.get::<_, i64>(1)?),
            clock: u(r.get::<_, i64>(2)?),
            txn: u(r.get::<_, i64>(3)?),
            kind: r.get(4)?,
            field: r.get(5)?,
            target_id: r.get(6)?,
            pv: r.get::<_, i64>(7)? as u32,
            payload: r.get(8)?,
            op_hash,
            recorded_at: r.get(10)?,
        },
    ))
}

impl CaveFile {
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

    fn quarantine_row(
        tx: &rusqlite::Transaction<'_>,
        r: &OpRow,
        why: &str,
    ) -> Result<(), OplogError> {
        let raw = serde_json::json!([
            r.actor.to_string(),
            r.clock.to_string(),
            r.txn.to_string(),
            r.kind,
            r.field,
            r.target_id,
            r.pv,
            r.payload,
            cave_oplog::canon::hex(&r.op_hash)
        ])
        .to_string();
        tx.execute(
            // kept once, however often the same row is offered again
            "INSERT INTO quarantine (reason, raw) SELECT ?1, ?2 WHERE NOT EXISTS (SELECT 1 FROM quarantine WHERE reason = ?1 AND raw = ?2)",
            params![why, raw],
        )
        .map(|_| ())
        .map_err(store_err)
    }
}

impl OpStore for CaveFile {
    async fn append_txn(
        &self,
        batch: &TxnBatch,
        ctx: &AppendCtx,
    ) -> Result<AppendReport, OplogError> {
        let mut c = self.lock();
        let tx = c.transaction().map_err(store_err)?;
        let mut rep = AppendReport::default();
        {
            // the stamp's own key is indexed and decides: the same hash under it is a repeat, another is a clash
            let mut have_key = tx
                .prepare("SELECT op_hash FROM cave_ops WHERE actor=?1 AND clock=?2")
                .map_err(store_err)?;
            let mut ins = tx
                .prepare("INSERT INTO cave_ops (actor, clock, txn, kind, field, target_id, pv, payload, op_hash, recorded_at) VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10)")
                .map_err(store_err)?;
            for r in &batch.rows {
                // the stamp decides first: the row already held under it is a repeat, whatever state it is in
                let held: Option<Vec<u8>> = have_key
                    .query_row(params![i(r.actor), i(r.clock)], |x| x.get(0))
                    .optional()
                    .map_err(store_err)?;
                match held {
                    Some(h) if h == r.op_hash => {
                        rep.duplicates += 1;
                        continue;
                    }
                    Some(_) => {
                        Self::quarantine_row(&tx, r, "a different change under the same stamp")?;
                        rep.quarantined += 1;
                        continue;
                    }
                    None => {}
                }
                if r.compute_hash().ok() != Some(r.op_hash) {
                    Self::quarantine_row(&tx, r, "the hash does not match the content")?;
                    rep.quarantined += 1;
                    continue;
                }
                ins.execute(params![
                    i(r.actor),
                    i(r.clock),
                    i(r.txn),
                    r.kind,
                    r.field,
                    r.target_id,
                    r.pv,
                    r.payload,
                    &r.op_hash[..],
                    r.recorded_at.or(ctx.recorded_at)
                ])
                .map_err(store_err)?;
                rep.added += 1;
            }
        }
        let m = &batch.meta;
        let held: u32 = tx
            .query_row(
                "SELECT count(*) FROM cave_ops WHERE actor=?1 AND txn=?2",
                params![i(m.actor), i(m.txn)],
                |x| x.get(0),
            )
            .map_err(store_err)?;
        let have: Option<u32> = tx
            .query_row(
                "SELECT n_ops FROM txns WHERE actor=?1 AND txn=?2",
                params![i(m.actor), i(m.txn)],
                |x| x.get(0),
            )
            .optional()
            .map_err(store_err)?;
        // how many ops the transaction is said to have: see `settle_n_ops` (a row never held under it must not make it wait for ever)
        if let Some(n_ops) = cave_oplog::settle_n_ops(have, m.n_ops, batch.rows.len(), held) {
            tx.execute(
                "INSERT INTO txns (actor, txn, label, detail, scope, grp, undoes_actor, undoes_txn, n_ops, recorded_at) VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10)
                 ON CONFLICT(actor, txn) DO UPDATE SET n_ops = excluded.n_ops",
                params![
                    i(m.actor), i(m.txn), m.label, m.detail, m.scope, m.grp.map(i),
                    m.undoes.map(|x| i(x.0)), m.undoes.map(|x| i(x.1)), n_ops,
                    m.recorded_at.or(ctx.recorded_at)
                ],
            )
            .map_err(store_err)?;
        }
        tx.commit().map_err(store_err)?;
        Ok(rep)
    }

    async fn read_ops(&self, after: u64) -> Result<Vec<(u64, OpRow)>, OplogError> {
        self.query_rows(
            &format!("SELECT {COLS} FROM cave_ops WHERE n>?1 ORDER BY n"),
            &[&i(after)],
        )
    }

    async fn ops_for_target(
        &self,
        target_id: &str,
        field: Option<&str>,
    ) -> Result<Vec<(u64, OpRow)>, OplogError> {
        match field {
            Some(f) => self.query_rows(
                &format!("SELECT {COLS} FROM cave_ops WHERE target_id=?1 AND field=?2 ORDER BY n"),
                &[&target_id, &f],
            ),
            None => self.query_rows(
                &format!("SELECT {COLS} FROM cave_ops WHERE target_id=?1 ORDER BY n"),
                &[&target_id],
            ),
        }
    }

    async fn txns(&self) -> Result<Vec<TxnMeta>, OplogError> {
        let c = self.lock();
        let mut st = c
            .prepare("SELECT actor, txn, label, detail, scope, grp, undoes_actor, undoes_txn, n_ops, recorded_at FROM txns ORDER BY actor, txn")
            .map_err(store_err)?;
        st.query_map([], |r| {
            let ua: Option<i64> = r.get(6)?;
            let ut: Option<i64> = r.get(7)?;
            Ok(TxnMeta {
                actor: u(r.get::<_, i64>(0)?),
                txn: u(r.get::<_, i64>(1)?),
                label: r.get(2)?,
                detail: r.get(3)?,
                scope: r.get(4)?,
                grp: r.get::<_, Option<i64>>(5)?.map(u),
                undoes: ua.zip(ut).map(|(a, t)| (u(a), u(t))),
                n_ops: r.get::<_, i64>(8)? as u32,
                recorded_at: r.get(9)?,
            })
        })
        .map_err(store_err)?
        .collect::<Result<_, _>>()
        .map_err(store_err)
    }

    async fn head(&self) -> Result<u64, OplogError> {
        let c = self.lock();
        c.query_row(
            "SELECT max(coalesce((SELECT seq FROM sqlite_sequence WHERE name='cave_ops'), 0), coalesce((SELECT up_to FROM cave_snapshot), 0))",
            [],
            |r| r.get::<_, i64>(0),
        )
        .map(u)
        .map_err(store_err)
    }

    async fn meta(&self, key: &str) -> Result<Option<String>, OplogError> {
        self.meta_get(key)
    }

    async fn set_meta(&self, key: &str, value: &str) -> Result<(), OplogError> {
        self.meta_set(key, value)
    }

    async fn put_actor(&self, a: &ActorRow) -> Result<(), OplogError> {
        self.lock()
            .execute(
                "INSERT INTO actors (actor, user_id, name, device, first_seen, seen_at) VALUES (?1,?2,?3,?4,?5,?6)
                 ON CONFLICT(actor) DO UPDATE SET
                   first_seen = CASE WHEN first_seen IS NULL THEN excluded.first_seen WHEN excluded.first_seen IS NULL THEN first_seen ELSE min(first_seen, excluded.first_seen) END,
                   name = CASE WHEN coalesce(excluded.seen_at,0) >= coalesce(seen_at,0) THEN excluded.name ELSE name END,
                   device = CASE WHEN coalesce(excluded.seen_at,0) >= coalesce(seen_at,0) THEN excluded.device ELSE device END,
                   user_id = CASE WHEN coalesce(excluded.seen_at,0) >= coalesce(seen_at,0) AND excluded.user_id <> '' THEN excluded.user_id ELSE user_id END,
                   seen_at = max(coalesce(seen_at,0), coalesce(excluded.seen_at,0))",
                params![i(a.actor), a.user_id, a.name, a.device, a.first_seen, a.seen_at],
            )
            .map(|_| ())
            .map_err(store_err)
    }

    async fn actors(&self) -> Result<Vec<ActorRow>, OplogError> {
        let c = self.lock();
        let mut st = c
            .prepare("SELECT actor, user_id, name, device, first_seen, seen_at FROM actors ORDER BY actor")
            .map_err(store_err)?;
        st.query_map([], |r| {
            Ok(ActorRow {
                actor: u(r.get::<_, i64>(0)?),
                user_id: r.get(1)?,
                name: r.get(2)?,
                device: r.get(3)?,
                first_seen: r.get(4)?,
                seen_at: r.get(5)?,
            })
        })
        .map_err(store_err)?
        .collect::<Result<_, _>>()
        .map_err(store_err)
    }

    async fn put_user(&self, x: &UserRow) -> Result<(), OplogError> {
        self.lock()
            .execute(
                "INSERT INTO users (user_id, kind, name, guest_name, member_id) VALUES (?1,?2,?3,?4,?5)
                 ON CONFLICT(user_id) DO UPDATE SET kind=excluded.kind, name=excluded.name,
                   guest_name = CASE WHEN excluded.guest_name <> '' THEN excluded.guest_name ELSE guest_name END,
                   member_id = CASE WHEN excluded.member_id <> '' THEN excluded.member_id ELSE member_id END",
                params![x.user_id, x.kind, x.name, x.guest_name, x.member_id],
            )
            .map(|_| ())
            .map_err(store_err)
    }

    async fn users(&self) -> Result<Vec<UserRow>, OplogError> {
        let c = self.lock();
        let mut st = c
            .prepare(
                "SELECT user_id, kind, name, guest_name, member_id FROM users ORDER BY user_id",
            )
            .map_err(store_err)?;
        st.query_map([], |r| {
            Ok(UserRow {
                user_id: r.get(0)?,
                kind: r.get(1)?,
                name: r.get(2)?,
                guest_name: r.get(3)?,
                member_id: r.get(4)?,
            })
        })
        .map_err(store_err)?
        .collect::<Result<_, _>>()
        .map_err(store_err)
    }

    async fn checkpoints(&self) -> Result<Vec<Checkpoint>, OplogError> {
        let c = self.lock();
        let mut st = c
            .prepare(
                "SELECT up_to_n, op_count, set_hash, created_at FROM checkpoints ORDER BY up_to_n",
            )
            .map_err(store_err)?;
        st.query_map([], |r| {
            let h: Vec<u8> = r.get(2)?;
            let mut set_hash = [0u8; 32];
            if h.len() == 32 {
                set_hash.copy_from_slice(&h);
            }
            Ok(Checkpoint {
                up_to_n: u(r.get::<_, i64>(0)?),
                op_count: u(r.get::<_, i64>(1)?),
                set_hash,
                created_at: r.get(3)?,
            })
        })
        .map_err(store_err)?
        .collect::<Result<_, _>>()
        .map_err(store_err)
    }

    async fn put_checkpoint(&self, cp: &Checkpoint) -> Result<(), OplogError> {
        self.lock()
            .execute(
                "INSERT OR REPLACE INTO checkpoints (up_to_n, op_count, set_hash, created_at) VALUES (?1,?2,?3,?4)",
                params![i(cp.up_to_n), i(cp.op_count), &cp.set_hash[..], cp.created_at],
            )
            .map(|_| ())
            .map_err(store_err)
    }

    async fn drop_checkpoint(&self, up_to_n: u64) -> Result<(), OplogError> {
        self.lock()
            .execute(
                "DELETE FROM checkpoints WHERE up_to_n = ?1",
                params![i(up_to_n)],
            )
            .map(|_| ())
            .map_err(store_err)
    }

    async fn quarantine(&self) -> Result<Vec<QuarantineRow>, OplogError> {
        let c = self.lock();
        let mut st = c
            .prepare("SELECT reason, raw FROM quarantine ORDER BY n")
            .map_err(store_err)?;
        st.query_map([], |r| {
            Ok(QuarantineRow {
                reason: r.get(0)?,
                raw: r.get(1)?,
            })
        })
        .map_err(store_err)?
        .collect::<Result<_, _>>()
        .map_err(store_err)
    }

    async fn snapshot(&self) -> Result<Option<Snapshot>, OplogError> {
        self.lock()
            .query_row(
                "SELECT up_to, payload, pruned_count, pruned_set_hash FROM cave_snapshot WHERE id=1",
                [],
                |r| {
                    let h: Vec<u8> = r.get(3)?;
                    let mut pruned_set_hash = [0u8; 32];
                    if h.len() == 32 {
                        pruned_set_hash.copy_from_slice(&h);
                    }
                    Ok(Snapshot {
                        up_to: u(r.get::<_, i64>(0)?),
                        payload: r.get(1)?,
                        pruned_count: u(r.get::<_, i64>(2)?),
                        pruned_set_hash,
                    })
                },
            )
            .optional()
            .map_err(store_err)
    }

    async fn put_snapshot(&self, s: &Snapshot) -> Result<(), OplogError> {
        let mut c = self.lock();
        let tx = c.transaction().map_err(store_err)?;
        let have: Option<i64> = tx
            .query_row("SELECT up_to FROM cave_snapshot WHERE id=1", [], |r| {
                r.get(0)
            })
            .optional()
            .map_err(store_err)?;
        if let Some(h) = have
            && s.up_to <= u(h)
        {
            return Err(OplogError::SnapshotBackwards {
                have: u(h),
                offered: s.up_to,
            });
        }
        tx.execute(
            "INSERT INTO cave_snapshot (id, up_to, payload) VALUES (1,?1,?2)
             ON CONFLICT(id) DO UPDATE SET up_to=excluded.up_to, payload=excluded.payload",
            params![i(s.up_to), s.payload],
        )
        .map_err(store_err)?;
        tx.commit().map_err(store_err)
    }

    async fn drop_snapshot(&self) -> Result<(), OplogError> {
        let c = self.lock();
        let pruned: bool = c
            .query_row(
                "SELECT coalesce((SELECT pruned_count FROM cave_snapshot WHERE id=1), 0) > 0",
                [],
                |r| r.get(0),
            )
            .map_err(store_err)?;
        if pruned {
            return Err(OplogError::Store(
                "the log was pruned; its snapshot is the only record".into(),
            ));
        }
        c.execute("DELETE FROM cave_snapshot WHERE id=1", [])
            .map(|_| ())
            .map_err(store_err)
    }

    async fn prune(
        &self,
        up_to: u64,
        removed_count: u64,
        removed_hash: [u8; 32],
    ) -> Result<(), OplogError> {
        let mut c = self.lock();
        let tx = c.transaction().map_err(store_err)?;
        let have: Option<(i64, Vec<u8>, i64)> = tx
            .query_row(
                "SELECT up_to, pruned_set_hash, pruned_count FROM cave_snapshot WHERE id=1",
                [],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
            )
            .optional()
            .map_err(store_err)?;
        let Some((snap_up, old_hash, old_count)) = have else {
            return Err(OplogError::Store(
                "rows can only be pruned up to the snapshot".into(),
            ));
        };
        if u(snap_up) < up_to {
            return Err(OplogError::Store(
                "rows can only be pruned up to the snapshot".into(),
            ));
        }
        let mut sum = [0u8; 32];
        if old_hash.len() == 32 {
            sum.copy_from_slice(&old_hash);
        }
        cave_oplog::canon::set_add(&mut sum, &removed_hash);
        // the one path that may delete rows: the token is set and cleared inside this transaction
        tx.execute(
            "INSERT OR REPLACE INTO meta (key, value) VALUES ('prune_token', '1')",
            [],
        )
        .map_err(store_err)?;
        tx.execute("DELETE FROM cave_ops WHERE n<=?1", params![i(up_to)])
            .map_err(store_err)?;
        tx.execute("DELETE FROM meta WHERE key='prune_token'", [])
            .map_err(store_err)?;
        tx.execute(
            "UPDATE cave_snapshot SET pruned_count=?1, pruned_set_hash=?2 WHERE id=1",
            params![old_count + removed_count as i64, &sum[..]],
        )
        .map_err(store_err)?;
        tx.commit().map_err(store_err)
    }
}
