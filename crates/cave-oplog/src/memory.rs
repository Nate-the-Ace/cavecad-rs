use crate::canon::{hex, set_add, unhex};
use crate::error::OplogError;
use crate::row::OpRow;
use crate::store::{OpStore, Snapshot};
use crate::txn::{
    ActorRow, AppendCtx, AppendReport, Checkpoint, QuarantineRow, TxnBatch, TxnMeta, UserRow,
};
use serde_json::{Value as J, json};
use std::collections::BTreeMap;
use std::sync::Mutex;

type SemKey = (u64, u64);

#[derive(Default)]
struct Inner {
    rows: BTreeMap<u64, OpRow>,
    by_hash: BTreeMap<[u8; 32], u64>,
    by_key: BTreeMap<SemKey, [u8; 32]>,
    /// How many rows each transaction holds here.
    per_txn: BTreeMap<(u64, u64), u32>,
    txns: BTreeMap<(u64, u64), TxnMeta>,
    meta: BTreeMap<String, String>,
    actors: BTreeMap<u64, ActorRow>,
    users: BTreeMap<String, UserRow>,
    checkpoints: Vec<Checkpoint>,
    quarantine: Vec<QuarantineRow>,
    snapshot: Option<Snapshot>,
    head: u64,
}

/// A log held in memory: for tests, and as the in-memory image of a cave file (the browser reads the SQL tables into one,
/// [`MemoryOpStore::from_image`], and writes it back out with [`MemoryOpStore::to_image`]).
#[derive(Default)]
pub struct MemoryOpStore {
    inner: Mutex<Inner>,
}

fn raw_of(r: &OpRow, why: &str) -> QuarantineRow {
    QuarantineRow {
        reason: why.to_string(),
        raw: json!([
            r.actor.to_string(),
            r.clock.to_string(),
            r.txn.to_string(),
            r.kind,
            r.field,
            r.target_id,
            r.pv,
            r.payload,
            hex(&r.op_hash)
        ])
        .to_string(),
    }
}

impl MemoryOpStore {
    /// An empty log.
    pub fn new() -> Self {
        Self::default()
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, Inner> {
        self.inner.lock().expect("log lock")
    }

    /// The synchronous body of `append_txn`.
    pub fn append_txn_sync(&self, batch: &TxnBatch, ctx: &AppendCtx) -> AppendReport {
        let mut i = self.lock();
        let mut rep = AppendReport::default();
        // a refused row is kept once, however often it is offered again (every save merges the stored copy)
        fn refuse(i: &mut Inner, q: QuarantineRow) {
            if !i.quarantine.contains(&q) {
                i.quarantine.push(q);
            }
        }
        for r in &batch.rows {
            // the stamp decides first: the row already held under it is a repeat, whatever state it is in
            let key = r.semantic_key();
            match i.by_key.get(&key) {
                Some(h) if *h == r.op_hash => {
                    rep.duplicates += 1;
                    continue;
                }
                Some(_) => {
                    refuse(&mut i, raw_of(r, "a different change under the same stamp"));
                    rep.quarantined += 1;
                    continue;
                }
                None => {}
            }
            if r.compute_hash().ok() != Some(r.op_hash) {
                refuse(&mut i, raw_of(r, "the hash does not match the content"));
                rep.quarantined += 1;
                continue;
            }
            i.head += 1;
            let n = i.head;
            let mut row = r.clone();
            row.recorded_at = row.recorded_at.or(ctx.recorded_at);
            i.by_hash.insert(row.op_hash, n);
            i.by_key.insert(key, row.op_hash);
            *i.per_txn.entry((row.actor, row.txn)).or_default() += 1;
            i.rows.insert(n, row);
            rep.added += 1;
        }
        let key = (batch.meta.actor, batch.meta.txn);
        let held = i.per_txn.get(&key).copied().unwrap_or(0);
        let have = i.txns.get(&key).map(|t| t.n_ops);
        match crate::txn::settle_n_ops(have, batch.meta.n_ops, batch.rows.len(), held) {
            None => {}
            Some(n_ops) => match i.txns.get_mut(&key) {
                Some(t) => t.n_ops = n_ops,
                None => {
                    let mut meta = batch.meta.clone();
                    meta.n_ops = n_ops;
                    meta.recorded_at = meta.recorded_at.or(ctx.recorded_at);
                    i.txns.insert(key, meta);
                }
            },
        }
        rep
    }

    /// The whole log as JSON text (the image the browser writes into SQL tables). Numbers that may not fit a JS number are text.
    pub fn to_image(&self) -> String {
        let i = self.lock();
        let opt = |v: Option<u64>| v.map_or(J::Null, |x| J::String(x.to_string()));
        json!({
            "meta": i.meta,
            "users": i.users.values().map(|u| json!([u.user_id, u.kind, u.name, u.guest_name, u.member_id])).collect::<Vec<_>>(),
            "actors": i.actors.values().map(|a| json!([a.actor.to_string(), a.user_id, a.name, a.device, a.first_seen, a.seen_at])).collect::<Vec<_>>(),
            "txns": i.txns.values().map(|t| json!([
                t.actor.to_string(), t.txn.to_string(), t.label, t.detail, t.scope, opt(t.grp),
                opt(t.undoes.map(|u| u.0)), opt(t.undoes.map(|u| u.1)), t.n_ops, t.recorded_at])).collect::<Vec<_>>(),
            "ops": i.rows.iter().map(|(n, r)| json!([
                n, r.actor.to_string(), r.clock.to_string(), r.txn.to_string(), r.kind, r.field, r.target_id,
                r.pv, r.payload, hex(&r.op_hash), r.recorded_at])).collect::<Vec<_>>(),
            "checkpoints": i.checkpoints.iter().map(|c| json!([c.up_to_n, c.op_count, hex(&c.set_hash), c.created_at])).collect::<Vec<_>>(),
            "quarantine": i.quarantine.iter().map(|q| json!([q.reason, q.raw])).collect::<Vec<_>>(),
            "snapshot": i.snapshot.as_ref().map(|s| json!([s.up_to, s.payload, s.pruned_count, hex(&s.pruned_set_hash)])),
            "head": i.head,
        })
        .to_string()
    }

    /// Reads an image written by [`MemoryOpStore::to_image`] (or built from SQL tables the same way). Rows are taken as
    /// they are: nothing is re-hashed here, so a damaged file loads and [`crate::verify`] says what is wrong.
    pub fn from_image(text: &str) -> Result<MemoryOpStore, OplogError> {
        let bad = |what: &str| OplogError::Decode(format!("the cave file's {what} are unreadable"));
        let v: J = serde_json::from_str(text).map_err(|_| bad("tables"))?;
        let s = |x: &J| x.as_str().map(str::to_string);
        let u = |x: &J| x.as_str().and_then(|t| t.parse::<u64>().ok());
        let ou = |x: &J| {
            if x.is_null() {
                Some(None)
            } else {
                u(x).map(Some)
            }
        };
        let mut i = Inner::default();
        for (k, val) in v["meta"].as_object().ok_or_else(|| bad("settings"))? {
            i.meta
                .insert(k.clone(), val.as_str().unwrap_or_default().to_string());
        }
        for r in v["users"].as_array().ok_or_else(|| bad("people"))? {
            let (Some(a), Some(b), Some(c), Some(d), Some(e)) =
                (s(&r[0]), s(&r[1]), s(&r[2]), s(&r[3]), s(&r[4]))
            else {
                return Err(bad("people"));
            };
            i.users.insert(
                a.clone(),
                UserRow {
                    user_id: a,
                    kind: b,
                    name: c,
                    guest_name: d,
                    member_id: e,
                },
            );
        }
        for r in v["actors"].as_array().ok_or_else(|| bad("people"))? {
            let (Some(a), Some(b), Some(c), Some(d)) = (u(&r[0]), s(&r[1]), s(&r[2]), s(&r[3]))
            else {
                return Err(bad("people"));
            };
            i.actors.insert(
                a,
                ActorRow {
                    actor: a,
                    user_id: b,
                    name: c,
                    device: d,
                    first_seen: r[4].as_i64(),
                    seen_at: r[5].as_i64(),
                },
            );
        }
        for r in v["txns"].as_array().ok_or_else(|| bad("transactions"))? {
            let (Some(a), Some(t), Some(l), Some(d), Some(sc), Some(g), Some(ua), Some(ut)) = (
                u(&r[0]),
                u(&r[1]),
                s(&r[2]),
                s(&r[3]),
                s(&r[4]),
                ou(&r[5]),
                ou(&r[6]),
                ou(&r[7]),
            ) else {
                return Err(bad("transactions"));
            };
            let undoes = ua.zip(ut);
            i.txns.insert(
                (a, t),
                TxnMeta {
                    actor: a,
                    txn: t,
                    label: l,
                    detail: d,
                    scope: sc,
                    grp: g,
                    undoes,
                    n_ops: r[8].as_u64().unwrap_or(1) as u32,
                    recorded_at: r[9].as_i64(),
                },
            );
        }
        let mut renumber: Vec<OpRow> = Vec::new();
        for r in v["ops"].as_array().ok_or_else(|| bad("operations"))? {
            let (
                Some(n),
                Some(a),
                Some(c),
                Some(t),
                Some(k),
                Some(f),
                Some(tg),
                Some(pv),
                Some(p),
                Some(h),
            ) = (
                r[0].as_u64(),
                u(&r[1]),
                u(&r[2]),
                u(&r[3]),
                s(&r[4]),
                s(&r[5]),
                s(&r[6]),
                r[7].as_u64(),
                s(&r[8]),
                s(&r[9]).and_then(|h| unhex(&h)),
            )
            else {
                return Err(bad("operations"));
            };
            let row = OpRow {
                actor: a,
                clock: c,
                txn: t,
                kind: k,
                field: f,
                target_id: tg,
                pv: pv as u32,
                payload: p,
                op_hash: h,
                recorded_at: r[10].as_i64(),
            };
            // A row's number is only where it sat in the file, never what it is. Damage can leave rows with no number
            // or with one another row has: such a row is set aside and numbered after the rest, so none is dropped.
            if n == 0 || i.rows.contains_key(&n) {
                renumber.push(row);
                continue;
            }
            i.by_hash.insert(h, n);
            i.by_key.insert(row.semantic_key(), h);
            *i.per_txn.entry((row.actor, row.txn)).or_default() += 1;
            i.head = i.head.max(n);
            i.rows.insert(n, row);
        }
        for r in v["checkpoints"]
            .as_array()
            .ok_or_else(|| bad("checkpoints"))?
        {
            let (Some(n), Some(c), Some(h)) = (
                r[0].as_u64(),
                r[1].as_u64(),
                s(&r[2]).and_then(|h| unhex(&h)),
            ) else {
                return Err(bad("checkpoints"));
            };
            i.checkpoints.push(Checkpoint {
                up_to_n: n,
                op_count: c,
                set_hash: h,
                created_at: r[3].as_i64(),
            });
        }
        for r in v["quarantine"]
            .as_array()
            .ok_or_else(|| bad("quarantine"))?
        {
            i.quarantine.push(QuarantineRow {
                reason: s(&r[0]).unwrap_or_default(),
                raw: s(&r[1]).unwrap_or_default(),
            });
        }
        if let Some(r) = v["snapshot"].as_array() {
            let (Some(up), Some(p), Some(c), Some(h)) = (
                r[0].as_u64(),
                s(&r[1]),
                r[2].as_u64(),
                s(&r[3]).and_then(|h| unhex(&h)),
            ) else {
                return Err(bad("snapshot"));
            };
            i.head = i.head.max(up);
            i.snapshot = Some(Snapshot {
                up_to: up,
                payload: p,
                pruned_count: c,
                pruned_set_hash: h,
            });
        }
        i.head = i.head.max(v["head"].as_u64().unwrap_or(0));
        // they take the numbers the file left free (most likely their own), then the ones after its end, so the count of
        // what is missing stays true
        let mut free = 1u64;
        for row in renumber {
            while i.rows.contains_key(&free) {
                free += 1;
            }
            let n = free;
            i.head = i.head.max(n);
            i.by_hash.insert(row.op_hash, n);
            i.by_key.entry(row.semantic_key()).or_insert(row.op_hash);
            *i.per_txn.entry((row.actor, row.txn)).or_default() += 1;
            i.rows.insert(n, row);
        }
        Ok(MemoryOpStore {
            inner: Mutex::new(i),
        })
    }
}

impl OpStore for MemoryOpStore {
    async fn append_txn(
        &self,
        batch: &TxnBatch,
        ctx: &AppendCtx,
    ) -> Result<AppendReport, OplogError> {
        Ok(self.append_txn_sync(batch, ctx))
    }

    async fn read_ops(&self, after: u64) -> Result<Vec<(u64, OpRow)>, OplogError> {
        let i = self.lock();
        Ok(i.rows
            .range(after.saturating_add(1)..)
            .map(|(n, r)| (*n, r.clone()))
            .collect())
    }

    async fn ops_for_target(
        &self,
        target_id: &str,
        field: Option<&str>,
    ) -> Result<Vec<(u64, OpRow)>, OplogError> {
        let i = self.lock();
        Ok(i.rows
            .iter()
            .filter(|(_, r)| r.target_id == target_id && field.is_none_or(|f| r.field == f))
            .map(|(n, r)| (*n, r.clone()))
            .collect())
    }

    async fn txns(&self) -> Result<Vec<TxnMeta>, OplogError> {
        Ok(self.lock().txns.values().cloned().collect())
    }

    async fn head(&self) -> Result<u64, OplogError> {
        Ok(self.lock().head)
    }

    async fn meta(&self, key: &str) -> Result<Option<String>, OplogError> {
        Ok(self.lock().meta.get(key).cloned())
    }

    async fn set_meta(&self, key: &str, value: &str) -> Result<(), OplogError> {
        self.lock().meta.insert(key.into(), value.into());
        Ok(())
    }

    async fn put_actor(&self, a: &ActorRow) -> Result<(), OplogError> {
        let mut i = self.lock();
        match i.actors.get_mut(&a.actor) {
            Some(have) => {
                have.first_seen = match (have.first_seen, a.first_seen) {
                    (Some(x), Some(y)) => Some(x.min(y)),
                    (x, y) => x.or(y),
                };
                if a.seen_at >= have.seen_at {
                    have.seen_at = a.seen_at;
                    have.name.clone_from(&a.name);
                    have.device.clone_from(&a.device);
                    if !a.user_id.is_empty() {
                        have.user_id.clone_from(&a.user_id);
                    }
                }
            }
            None => {
                i.actors.insert(a.actor, a.clone());
            }
        }
        Ok(())
    }

    async fn actors(&self) -> Result<Vec<ActorRow>, OplogError> {
        Ok(self.lock().actors.values().cloned().collect())
    }

    async fn put_user(&self, u: &UserRow) -> Result<(), OplogError> {
        let mut i = self.lock();
        match i.users.get_mut(&u.user_id) {
            Some(have) => {
                have.kind.clone_from(&u.kind);
                have.name.clone_from(&u.name);
                if !u.guest_name.is_empty() {
                    have.guest_name.clone_from(&u.guest_name);
                }
                if !u.member_id.is_empty() {
                    have.member_id.clone_from(&u.member_id);
                }
            }
            None => {
                i.users.insert(u.user_id.clone(), u.clone());
            }
        }
        Ok(())
    }

    async fn users(&self) -> Result<Vec<UserRow>, OplogError> {
        Ok(self.lock().users.values().cloned().collect())
    }

    async fn checkpoints(&self) -> Result<Vec<Checkpoint>, OplogError> {
        Ok(self.lock().checkpoints.clone())
    }

    async fn put_checkpoint(&self, c: &Checkpoint) -> Result<(), OplogError> {
        self.lock().checkpoints.push(c.clone());
        Ok(())
    }

    async fn drop_checkpoint(&self, up_to_n: u64) -> Result<(), OplogError> {
        self.lock().checkpoints.retain(|c| c.up_to_n != up_to_n);
        Ok(())
    }

    async fn quarantine(&self) -> Result<Vec<QuarantineRow>, OplogError> {
        Ok(self.lock().quarantine.clone())
    }

    async fn snapshot(&self) -> Result<Option<Snapshot>, OplogError> {
        Ok(self.lock().snapshot.clone())
    }

    async fn put_snapshot(&self, snapshot: &Snapshot) -> Result<(), OplogError> {
        let mut i = self.lock();
        if let Some(have) = &i.snapshot
            && snapshot.up_to <= have.up_to
        {
            return Err(OplogError::SnapshotBackwards {
                have: have.up_to,
                offered: snapshot.up_to,
            });
        }
        i.head = i.head.max(snapshot.up_to);
        let mut s = snapshot.clone();
        if let Some(have) = &i.snapshot {
            s.pruned_count = have.pruned_count;
            s.pruned_set_hash = have.pruned_set_hash;
        }
        i.snapshot = Some(s);
        Ok(())
    }

    async fn drop_snapshot(&self) -> Result<(), OplogError> {
        let mut i = self.lock();
        if i.snapshot.as_ref().is_some_and(|s| s.pruned_count > 0) {
            return Err(OplogError::Store(
                "the log was pruned; its snapshot is the only record".into(),
            ));
        }
        i.snapshot = None;
        Ok(())
    }

    async fn prune(
        &self,
        up_to: u64,
        removed_count: u64,
        removed_hash: [u8; 32],
    ) -> Result<(), OplogError> {
        let mut i = self.lock();
        if i.snapshot.as_ref().is_none_or(|s| s.up_to < up_to) {
            return Err(OplogError::Store(
                "rows can only be pruned up to the snapshot".into(),
            ));
        }
        let keep = i.rows.split_off(&up_to.saturating_add(1));
        i.rows = keep;
        i.by_hash = i.rows.iter().map(|(n, r)| (r.op_hash, *n)).collect();
        i.by_key = i
            .rows
            .values()
            .map(|r| (r.semantic_key(), r.op_hash))
            .collect();
        let mut per_txn: BTreeMap<(u64, u64), u32> = BTreeMap::new();
        for r in i.rows.values() {
            *per_txn.entry((r.actor, r.txn)).or_default() += 1;
        }
        i.per_txn = per_txn;
        if let Some(s) = i.snapshot.as_mut() {
            s.pruned_count += removed_count;
            set_add(&mut s.pruned_set_hash, &removed_hash);
        }
        Ok(())
    }
}
