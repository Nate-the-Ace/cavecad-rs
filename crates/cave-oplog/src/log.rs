use crate::canon::{hex, set_add};
use crate::error::OplogError;
use crate::row::{Decoded, OpRow, Upcasters, decode_row, encode};
use crate::store::{OpStore, Snapshot};
use crate::txn::{AppendCtx, AppendReport, Checkpoint, TxnBatch, TxnMeta};
use crate::{FORMAT_VERSION, MIN_READER, MIN_WRITER};
use cave_doc::{Action, ActorId, Document, Op};
use std::collections::BTreeMap;

/// What loading a cave found besides the cave.
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct LoadReport {
    /// Rows this version cannot read (a newer kind, field or payload version): kept, not shown.
    pub opaque: Vec<(OpRow, String)>,
    /// Transactions that have fewer ops than they say: held, not applied.
    pub incomplete: Vec<(u64, u64)>,
    /// How many ops are in quarantine.
    pub quarantined: u64,
    /// Plain sentences for the person.
    pub warnings: Vec<String>,
}

/// Whether this version may change the file it opened.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Levels {
    /// `Some(reason)` when the file is to be opened read-only.
    pub read_only: Option<String>,
}

/// Writes the format levels into a new cave and its identity (nothing is overwritten in one that has them).
pub async fn init_store<S: OpStore>(
    store: &S,
    cave_id: &str,
    name: &str,
    generator: &str,
) -> Result<(), OplogError> {
    for (k, v) in [
        ("format_version", FORMAT_VERSION.to_string()),
        ("min_reader", MIN_READER.to_string()),
        ("min_writer", MIN_WRITER.to_string()),
        ("cave_id", cave_id.to_string()),
        ("name", name.to_string()),
        ("generator", generator.to_string()),
    ] {
        if store.meta(k).await?.is_none() {
            store.set_meta(k, &v).await?;
        }
    }
    Ok(())
}

async fn level(store: &impl OpStore, key: &str) -> Result<Option<u32>, OplogError> {
    store
        .meta(key)
        .await?
        .map(|v| {
            v.parse::<u32>()
                .map_err(|_| OplogError::Decode(format!("the file's {key} is not a number")))
        })
        .transpose()
}

/// Checks the file's levels: refuses a file this version cannot read at all, and says when it may only be read.
pub async fn check_levels<S: OpStore>(store: &S) -> Result<Levels, OplogError> {
    let format = level(store, "format_version").await?;
    let Some(format) = format else {
        return Err(OplogError::Decode("the file has no format version".into()));
    };
    let min_reader = level(store, "min_reader")
        .await?
        .unwrap_or(format.min(MIN_READER));
    if min_reader > FORMAT_VERSION {
        return Err(OplogError::NewerFormat {
            found: min_reader,
            supported: FORMAT_VERSION,
        });
    }
    if format < MIN_READER {
        return Err(OplogError::Decode(
            "this cave was made by an earlier test version of CaveCAD and cannot be opened".into(),
        ));
    }
    let min_writer = level(store, "min_writer").await?.unwrap_or(min_reader);
    let read_only = (min_writer > FORMAT_VERSION)
        .then(|| "it was saved by a newer CaveCAD; update the app to change it".to_string());
    Ok(Levels { read_only })
}

/// Adds ops as one transaction each (what an op without a known group is). Returns what was new.
pub async fn append_ops<S: OpStore>(
    store: &S,
    ops: &[Op],
    ctx: &AppendCtx,
) -> Result<AppendReport, OplogError> {
    let mut total = AppendReport::default();
    for op in ops {
        let r = store.append_txn(&TxnBatch::singleton(op), ctx).await?;
        total.added += r.added;
        total.duplicates += r.duplicates;
        total.quarantined += r.quarantined;
    }
    Ok(total)
}

/// Writes a whole document as ops (what loading an existing cave into the log does). Safe to repeat.
pub async fn save_document<S: OpStore>(
    store: &S,
    doc: &Document,
    ctx: &AppendCtx,
) -> Result<AppendReport, OplogError> {
    append_ops(store, &doc.snapshot(), ctx).await
}

fn snapshot_ops(s: &Snapshot) -> Result<Vec<Op>, OplogError> {
    serde_json::from_str(&s.payload).map_err(|e| OplogError::Decode(format!("snapshot: {e}")))
}

/// Everything the log holds that can be replayed: the snapshot's ops, then the rows after it, a transaction only when it is
/// complete. Rows this version cannot read are returned beside, not dropped.
pub async fn read_all<S: OpStore>(
    store: &S,
    up: &Upcasters,
) -> Result<(Vec<Op>, LoadReport), OplogError> {
    let (mut ops, after) = match store.snapshot().await? {
        Some(s) => (snapshot_ops(&s)?, s.up_to),
        None => (Vec::new(), 0),
    };
    let rows = store.read_ops(after).await?;
    let metas: BTreeMap<(u64, u64), TxnMeta> = store
        .txns()
        .await?
        .into_iter()
        .map(|t| ((t.actor, t.txn), t))
        .collect();
    let mut have: BTreeMap<(u64, u64), u32> = BTreeMap::new();
    for (_, r) in &rows {
        *have.entry((r.actor, r.txn)).or_default() += 1;
    }
    let mut rep = LoadReport {
        quarantined: store.quarantine().await?.len() as u64,
        ..LoadReport::default()
    };
    for (key, n) in &have {
        // a transaction row is missing only for ops written without one: they stand alone
        if metas.get(key).is_some_and(|m| *n < m.n_ops) {
            rep.incomplete.push(*key);
        }
    }
    for (_, r) in rows {
        if rep.incomplete.contains(&(r.actor, r.txn)) {
            continue;
        }
        match decode_row(&r, up) {
            Decoded::Known(op) => ops.push(op),
            Decoded::Opaque(row, why) => rep.opaque.push((row, why)),
        }
    }
    if !rep.opaque.is_empty() {
        rep.warnings.push(format!(
            "{} change{} made by a newer CaveCAD {} not shown; update the app to see {}",
            rep.opaque.len(),
            if rep.opaque.len() == 1 { "" } else { "s" },
            if rep.opaque.len() == 1 { "is" } else { "are" },
            if rep.opaque.len() == 1 { "it" } else { "them" },
        ));
    }
    if !rep.incomplete.is_empty() {
        rep.warnings.push(format!(
            "{} edit{} did not arrive whole and {} waiting for the rest",
            rep.incomplete.len(),
            if rep.incomplete.len() == 1 { "" } else { "s" },
            if rep.incomplete.len() == 1 {
                "is"
            } else {
                "are"
            },
        ));
    }
    if rep.quarantined > 0 {
        rep.warnings.push(format!(
            "{} change{} could not be kept (see the file check)",
            rep.quarantined,
            if rep.quarantined == 1 { "" } else { "s" }
        ));
    }
    Ok((ops, rep))
}

/// Every op the log holds, for exporting.
pub async fn ops_of<S: OpStore>(store: &S) -> Result<Vec<Op>, OplogError> {
    Ok(read_all(store, &Upcasters::builtin()).await?.0)
}

/// Replays the log into a document edited by `actor`, with what the load found. Order does not matter, only the stamps.
pub async fn load_report<S: OpStore>(
    store: &S,
    actor: ActorId,
) -> Result<(Document, LoadReport), OplogError> {
    check_levels(store).await?;
    let (ops, rep) = read_all(store, &Upcasters::builtin()).await?;
    let mut doc = Document::new(actor);
    for op in &ops {
        doc.apply(op)
            .map_err(|e| OplogError::Apply(format!("{e:?}")))?;
    }
    Ok((doc, rep))
}

/// Replays the log into a document edited by `actor`.
pub async fn load_document<S: OpStore>(store: &S, actor: ActorId) -> Result<Document, OplogError> {
    Ok(load_report(store, actor).await?.0)
}

/// Brings the snapshot cache up to the end of the log, so the next load replays little. The rows stay: the log
/// is untouched and the cache can be dropped. Does nothing when it is already current.
pub async fn update_snapshot<S: OpStore>(store: &S) -> Result<(), OplogError> {
    let up_to = store.head().await?;
    let have = store.snapshot().await?;
    if up_to == 0 || have.as_ref().is_some_and(|s| s.up_to >= up_to) {
        return Ok(());
    }
    let mut doc = Document::new(ActorId(0));
    let after = match &have {
        Some(s) => {
            for op in snapshot_ops(s)? {
                doc.apply(&op)
                    .map_err(|e| OplogError::Apply(format!("{e:?}")))?;
            }
            s.up_to
        }
        None => 0,
    };
    let up = Upcasters::builtin();
    for (n, row) in store.read_ops(after).await? {
        if n <= up_to
            && let Decoded::Known(op) = decode_row(&row, &up)
        {
            doc.apply(&op)
                .map_err(|e| OplogError::Apply(format!("{e:?}")))?;
        }
    }
    let payload = crate::ops_to_json(&doc.snapshot());
    store
        .put_snapshot(&Snapshot {
            up_to,
            payload,
            pruned_count: 0,
            pruned_set_hash: [0; 32],
        })
        .await
}

/// Forgets the snapshot cache (the log still rebuilds the cave). Refused once the log has been pruned.
pub async fn drop_snapshot<S: OpStore>(store: &S) -> Result<(), OplogError> {
    store.drop_snapshot().await
}

/// Makes the snapshot current and deletes the rows it folded. The cave reads the same after, but replaced values and the
/// history are gone and the snapshot is no longer a cache. Opt-in. Refused when a folded row is one this version cannot
/// read: pruning would destroy changes from a newer version.
pub async fn prune<S: OpStore>(store: &S) -> Result<(), OplogError> {
    update_snapshot(store).await?;
    let Some(s) = store.snapshot().await? else {
        return Ok(());
    };
    let up = Upcasters::builtin();
    let mut count = 0u64;
    let mut sum = [0u8; 32];
    for (n, row) in store.read_ops(0).await? {
        if n > s.up_to {
            break;
        }
        if matches!(decode_row(&row, &up), Decoded::Opaque(..)) {
            return Err(OplogError::Store(
                "changes made by a newer CaveCAD would be lost; update the app before compacting"
                    .into(),
            ));
        }
        count += 1;
        set_add(&mut sum, &row.op_hash);
    }
    store.prune(s.up_to, count, sum).await
}

/// Writes a checkpoint for the whole log now (and `meta.set_hash`, `meta.op_count`). Does nothing when the newest
/// checkpoint already covers the log. Called on save and export.
pub async fn seal<S: OpStore>(store: &S, ctx: &AppendCtx) -> Result<(), OplogError> {
    let head = store.head().await?;
    let cps = store.checkpoints().await?;
    if head == 0 || cps.last().is_some_and(|c| c.up_to_n >= head) {
        return Ok(());
    }
    let (mut count, mut sum) = match store.snapshot().await? {
        Some(s) => (s.pruned_count, s.pruned_set_hash),
        None => (0, [0u8; 32]),
    };
    for (_, r) in store.read_ops(0).await? {
        count += 1;
        set_add(&mut sum, &r.op_hash);
    }
    store
        .put_checkpoint(&Checkpoint {
            up_to_n: head,
            op_count: count,
            set_hash: sum,
            created_at: ctx.recorded_at,
        })
        .await?;
    store.set_meta("set_hash", &hex(&sum)).await?;
    store.set_meta("op_count", &count.to_string()).await
}

/// What a file check found.
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct VerifyReport {
    /// Rows looked at.
    pub rows: u64,
    /// `(n, why)` for each row whose hash does not match its content.
    pub bad_rows: Vec<(u64, String)>,
    /// `up_to_n` of each checkpoint that does not match the rows.
    pub bad_checkpoints: Vec<u64>,
}

impl VerifyReport {
    /// True when nothing was wrong.
    pub fn ok(&self) -> bool {
        self.bad_rows.is_empty() && self.bad_checkpoints.is_empty()
    }
}

/// Checks every row's hash against its content and every checkpoint against the rows.
pub async fn verify<S: OpStore>(store: &S) -> Result<VerifyReport, OplogError> {
    let mut rep = VerifyReport::default();
    let rows = store.read_ops(0).await?;
    let (mut count, mut sum) = match store.snapshot().await? {
        Some(s) => (s.pruned_count, s.pruned_set_hash),
        None => (0, [0u8; 32]),
    };
    let mut running: Vec<(u64, u64, [u8; 32])> = Vec::new(); // (n, count, sum) after each row
    for (n, r) in &rows {
        rep.rows += 1;
        match r.compute_hash() {
            Ok(h) if h == r.op_hash => {}
            Ok(_) => rep
                .bad_rows
                .push((*n, "the hash does not match the content".into())),
            Err(e) => rep.bad_rows.push((*n, e.to_string())),
        }
        count += 1;
        set_add(&mut sum, &r.op_hash);
        running.push((*n, count, sum));
    }
    for c in store.checkpoints().await? {
        // the last row at or before the checkpoint's position decides what it should hold
        let at = running.iter().rev().find(|(n, _, _)| *n <= c.up_to_n);
        let (want_count, want_sum) = match (at, store.snapshot().await?) {
            (Some((_, k, s)), _) => (*k, *s),
            (None, Some(s)) => (s.pruned_count, s.pruned_set_hash),
            (None, None) => (0, [0u8; 32]),
        };
        if c.op_count != want_count || c.set_hash != want_sum {
            rep.bad_checkpoints.push(c.up_to_n);
        }
    }
    Ok(rep)
}

/// What reverting a transaction would do.
#[derive(Clone, PartialEq, Debug, Default)]
pub struct RevertPlan {
    /// The actions that put the transaction's changes back, last change first.
    pub actions: Vec<Action>,
    /// Changes left alone because a later edit has since replaced them (what and by whom), for the person to see.
    pub skipped: Vec<String>,
}

/// The actions that revert transaction `target`, to be applied as a new transaction (`label = revert`,
/// `undoes = target`). A `set` goes back to the value it had before, but only when the transaction's op is still the one
/// in force for that field: a later edit by anyone is never silently overwritten. A `create` becomes a `remove` and a
/// `remove` a `create`. Needs the rows (a pruned log has no history to revert).
pub async fn plan_revert<S: OpStore>(
    store: &S,
    target: (u64, u64),
) -> Result<RevertPlan, OplogError> {
    let up = Upcasters::builtin();
    let mut mine: Vec<Op> = Vec::new();
    for (_, r) in store.read_ops(0).await? {
        if (r.actor, r.txn) == target
            && let Decoded::Known(op) = decode_row(&r, &up)
        {
            mine.push(op);
        }
    }
    let mut plan = RevertPlan::default();
    for op in mine.iter().rev() {
        match &op.action {
            Action::Create { id, kind } => plan.actions.push(Action::Remove {
                id: *id,
                kind: *kind,
            }),
            Action::Remove { id, kind } => plan.actions.push(Action::Create {
                id: *id,
                kind: *kind,
            }),
            Action::Set { id, field, .. } => {
                let name = encode(op).field;
                let mut all: Vec<Op> = Vec::new();
                for (_, r) in store.ops_for_target(&id.to_string(), Some(&name)).await? {
                    if let Decoded::Known(o) = decode_row(&r, &up) {
                        all.push(o);
                    }
                }
                all.sort_by_key(|o| o.stamp);
                let winner = all.last().map(|o| o.stamp);
                if winner != Some(op.stamp) {
                    plan.skipped.push(format!(
                        "{name}: changed since by editor {}",
                        winner.map_or(0, |s| s.actor.0)
                    ));
                    continue;
                }
                let prior = all
                    .iter()
                    .rev()
                    .find(|o| o.stamp < op.stamp)
                    .and_then(|o| match &o.action {
                        Action::Set { value, .. } => Some(value.clone()),
                        _ => None,
                    })
                    .unwrap_or_else(|| field.default_value());
                plan.actions.push(Action::Set {
                    id: *id,
                    field: *field,
                    value: prior,
                });
            }
        }
    }
    Ok(plan)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::MemoryOpStore;
    use cave_doc::{Field, Kind, Value};
    use cave_id::{IdSource, SeqIds};
    use pollster::block_on;

    fn sample() -> (Document, Vec<Op>) {
        let mut d = Document::new(ActorId(1));
        let id = SeqIds::new(1).next_id();
        d.edit(vec![
            Action::Create {
                id,
                kind: Kind::Station,
            },
            Action::Set {
                id,
                field: Field::StationLabel,
                value: Value::Text("A1".into()),
            },
        ])
        .unwrap();
        d.edit(vec![Action::Set {
            id,
            field: Field::StationLabel,
            value: Value::Text("A2".into()),
        }])
        .unwrap();
        let ops = d.take_outbox();
        (d, ops)
    }

    #[test]
    fn memory_log_replays_seals_verifies_and_prunes() {
        let (d, ops) = sample();
        let s = MemoryOpStore::new();
        block_on(init_store(&s, "c", "n", "g")).unwrap();
        let ctx = AppendCtx {
            recorded_at: Some(5),
        };
        assert_eq!(block_on(append_ops(&s, &ops, &ctx)).unwrap().added, 3);
        assert_eq!(block_on(append_ops(&s, &ops, &ctx)).unwrap().duplicates, 3);
        assert_eq!(block_on(load_document(&s, ActorId(2))).unwrap(), d);
        block_on(seal(&s, &ctx)).unwrap();
        assert!(block_on(verify(&s)).unwrap().ok());
        block_on(update_snapshot(&s)).unwrap();
        block_on(drop_snapshot(&s)).unwrap();
        block_on(prune(&s)).unwrap();
        assert!(block_on(s.read_ops(0)).unwrap().is_empty());
        assert_eq!(block_on(load_document(&s, ActorId(2))).unwrap(), d);
        assert!(
            block_on(drop_snapshot(&s)).is_err(),
            "pruned: the snapshot is the record"
        );
        assert!(
            block_on(verify(&s)).unwrap().ok(),
            "checkpoints still check after a prune"
        );
    }

    #[test]
    fn levels_refuse_what_cannot_be_read_and_mark_what_cannot_be_written() {
        let s = MemoryOpStore::new();
        assert!(block_on(check_levels(&s)).is_err(), "no format version");
        block_on(init_store(&s, "c", "n", "g")).unwrap();
        assert_eq!(block_on(check_levels(&s)).unwrap().read_only, None);
        block_on(s.set_meta("min_writer", "3")).unwrap();
        assert!(block_on(check_levels(&s)).unwrap().read_only.is_some());
        block_on(s.set_meta("min_reader", "3")).unwrap();
        assert!(matches!(
            block_on(check_levels(&s)),
            Err(OplogError::NewerFormat { .. })
        ));
        let old = MemoryOpStore::new();
        block_on(old.set_meta("format_version", "1")).unwrap();
        assert!(
            block_on(check_levels(&old))
                .unwrap_err()
                .to_string()
                .contains("earlier test version")
        );
    }
}
