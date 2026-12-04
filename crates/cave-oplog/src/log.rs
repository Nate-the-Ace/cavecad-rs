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
    /// Ops that could be read but not applied (a value of the wrong type, an id that belongs to another kind of thing, a
    /// stamp no editor makes): left out, and the rest of the cave loads. Each is `(actor, clock, why)`.
    pub rejected: Vec<(u64, u64, String)>,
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
    let mut rep = rep;
    let mut doc = Document::new(actor);
    for op in ops {
        // one op that cannot be applied must not take the whole cave with it
        if let Err(e) = doc.apply(&op) {
            rep.rejected
                .push((op.stamp.actor.0, op.stamp.counter, format!("{e:?}")));
        }
    }
    if !rep.rejected.is_empty() {
        let n = rep.rejected.len();
        rep.warnings.push(format!(
            "{n} change{} in this file could not be used and {} left out (see the file check)",
            if n == 1 { "" } else { "s" },
            if n == 1 { "was" } else { "were" },
        ));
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
                let _ = doc.apply(&op); // what cannot be applied is left out, as on load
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
            let _ = doc.apply(&op);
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

/// How many ops lie between the checkpoints that stay in the log for good.
pub const CHECKPOINT_EVERY: u64 = 1024;

/// Writes a checkpoint for the whole log now (and `meta.set_hash`, `meta.op_count`). Does nothing when the newest
/// checkpoint already covers the log. Called on every save and export.
///
/// The checkpoint at the end of the log moves: a save replaces the one before it unless that one has become a fixed mark
/// (it covers at least [`CHECKPOINT_EVERY`] ops more than the mark before it). So a cave saved after every edit keeps one
/// checkpoint per thousand ops, not one per save.
pub async fn seal<S: OpStore>(store: &S, ctx: &AppendCtx) -> Result<(), OplogError> {
    let head = store.head().await?;
    let cps = store.checkpoints().await?;
    if head == 0 || cps.last().is_some_and(|c| c.up_to_n >= head) {
        return Ok(());
    }
    if let Some(last) = cps.last() {
        let mark = cps.len().checked_sub(2).map_or(0, |k| cps[k].op_count);
        if last.op_count.saturating_sub(mark) < CHECKPOINT_EVERY {
            store.drop_checkpoint(last.up_to_n).await?;
        }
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

/// How much of a damaged log a recovery keeps.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Keep {
    /// Every change whose own hash still matches its content, wherever it sits in the log: the most that can be saved.
    /// History may have holes where damaged changes were.
    Readable,
    /// The cave as it was just before the damage: everything up to the last whole edit before the first damaged or
    /// missing change. Everything after that point is left out, sound or not, so the result is a state the cave really
    /// was in, with no holes.
    LastGood,
}

/// What a recovery did.
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct Recovery {
    /// Changes written to the new log.
    pub kept: u64,
    /// `(n, why)` for each change left out because it is damaged.
    pub damaged: Vec<(u64, String)>,
    /// The object each damaged change belonged to (its id as the row has it), for showing where the damage is.
    pub damaged_targets: Vec<String>,
    /// The object each change counted in `after` belonged to.
    pub after_targets: Vec<String>,
    /// Sound changes left out because they come after the point rolled back to ([`Keep::LastGood`] only).
    pub after: u64,
    /// The row the log was rolled back to ([`Keep::LastGood`] only; 0 when nothing before the damage could be kept).
    pub up_to: Option<u64>,
    /// True when a checkpoint of the damaged file sits exactly at the point rolled back to and still matches: the file
    /// itself confirms that state. (False does not mean the state is wrong: checkpoints are a thousand changes apart.)
    pub vouched: bool,
    /// Changes taken from the file's snapshot (a compacted log keeps its oldest changes only there).
    pub from_snapshot: u64,
    /// True when the snapshot of a compacted log could not be read: its changes are lost.
    pub snapshot_lost: bool,
    /// Row numbers the damaged log no longer has at all (rows are numbered without gaps as they are written).
    pub missing: u64,
}

/// Rebuilds a log from a damaged one: reads what `from` still holds, keeps what `keep` says, and writes it to `into`
/// (an empty store) as a sound log with its transactions, people and a fresh checkpoint. `from` is never changed, and
/// nothing is repaired in place: the recovered cave is a new file.
///
/// The new log is deliberately **not** the same cave as the damaged one: it carries no `cave_id` (whoever saves it
/// gives it one) and records the old id as `recovered_from`. A copy of the damaged file must never be merged back into
/// it, or what was rolled back would return.
///
/// A transaction that lost some of its changes keeps the ones that survived and says it has that many, so it is
/// applied (a part of an edit is better than none of it, and the report says changes were lost).
pub async fn recover<S: OpStore, T: OpStore>(
    from: &S,
    into: &T,
    keep: Keep,
    ctx: &AppendCtx,
) -> Result<Recovery, OplogError> {
    let mut rep = Recovery::default();
    let rows = from.read_ops(0).await?;
    let snapshot = from.snapshot().await.ok().flatten();
    let numbered = from
        .head()
        .await
        .unwrap_or(0)
        .max(rows.last().map_or(0, |(n, _)| *n));
    let pruned_to = snapshot
        .as_ref()
        .filter(|s| s.pruned_count > 0)
        .map_or(0, |s| s.up_to);
    rep.missing = numbered
        .saturating_sub(pruned_to)
        .saturating_sub(rows.len() as u64);
    let (mut count, mut sum) = match &snapshot {
        Some(s) => (s.pruned_count, s.pruned_set_hash),
        None => (0, [0u8; 32]),
    };
    // each row: is it sound, and what the log's count and hash sum are after it
    let mut sound: Vec<bool> = Vec::with_capacity(rows.len());
    let mut running: Vec<(u64, u64, [u8; 32])> = Vec::with_capacity(rows.len());
    let mut first_bad: Option<u64> = None;
    for (n, r) in &rows {
        let why = match r.compute_hash() {
            Ok(h) if h == r.op_hash => None,
            Ok(_) => Some("the hash does not match the content".to_string()),
            Err(e) => Some(e.to_string()),
        };
        sound.push(why.is_none());
        if let Some(why) = why {
            first_bad.get_or_insert(*n);
            rep.damaged.push((*n, why));
            rep.damaged_targets.push(r.target_id.clone());
        }
        count += 1;
        set_add(&mut sum, &r.op_hash);
        running.push((*n, count, sum));
    }
    let metas: BTreeMap<(u64, u64), TxnMeta> = from
        .txns()
        .await
        .unwrap_or_default()
        .into_iter()
        .map(|t| ((t.actor, t.txn), t))
        .collect();
    let cut: Option<u64> = match keep {
        Keep::Readable => None,
        Keep::LastGood => {
            // Where the damage starts: the first damaged row, or the first row number that is missing (rows are numbered
            // without gaps as they are written, so a gap is a row that is gone).
            // (a compacted log starts after the rows its snapshot folded away)
            let mut expect = snapshot
                .as_ref()
                .filter(|s| s.pruned_count > 0)
                .map_or(0, |s| s.up_to)
                + 1;
            let mut first_gap: Option<u64> = None;
            for (n, _) in &rows {
                if *n != expect && first_gap.is_none() {
                    first_gap = Some(expect);
                }
                expect = n + 1;
            }
            let damage = match (first_bad, first_gap) {
                (Some(a), Some(b)) => Some(a.min(b)),
                (a, b) => a.or(b),
            };
            // The last row before it at which no transaction is half written: the cave as it was after a whole edit.
            let mut open: BTreeMap<(u64, u64), u32> = BTreeMap::new();
            let mut cut = 0;
            for (n, r) in &rows {
                if damage.is_some_and(|d| *n >= d) {
                    break;
                }
                let key = (r.actor, r.txn);
                let want = metas.get(&key).map_or(1, |m| m.n_ops.max(1));
                let have = open.entry(key).or_default();
                *have += 1;
                if *have >= want {
                    open.remove(&key);
                }
                if open.is_empty() {
                    cut = *n;
                }
            }
            // a checkpoint of the file that still matches the rows up to exactly that point vouches for it
            let cps = from.checkpoints().await.unwrap_or_default();
            rep.vouched = cps.iter().any(|c| {
                c.up_to_n == cut
                    && running
                        .iter()
                        .find(|(n, _, _)| *n == cut)
                        .is_some_and(|(_, k, s)| *k == c.op_count && *s == c.set_hash)
            });
            rep.up_to = Some(cut);
            Some(cut)
        }
    };
    // a compacted log keeps its oldest changes only in the snapshot: they come first
    if let Some(s) = &snapshot
        && s.pruned_count > 0
    {
        match snapshot_ops(s) {
            Ok(ops) => {
                rep.from_snapshot = ops.len() as u64;
                rep.kept += append_ops(into, &ops, ctx).await?.added;
            }
            Err(_) => rep.snapshot_lost = true,
        }
    }
    // the surviving rows of each transaction, transactions in the order their first row was written
    let mut order: Vec<(u64, u64)> = Vec::new();
    let mut groups: BTreeMap<(u64, u64), Vec<OpRow>> = BTreeMap::new();
    let mut aside: Vec<OpRow> = Vec::new();
    for ((n, r), ok) in rows.into_iter().zip(sound) {
        if !ok {
            aside.push(r);
            continue;
        }
        if cut.is_some_and(|c| n > c) {
            rep.after += 1;
            rep.after_targets.push(r.target_id.clone());
            continue;
        }
        let key = (r.actor, r.txn);
        if !groups.contains_key(&key) {
            order.push(key);
        }
        groups.entry(key).or_default().push(r);
    }
    for key in order {
        let rows = groups.remove(&key).unwrap_or_default();
        let mut meta = metas.get(&key).cloned().unwrap_or(TxnMeta {
            actor: key.0,
            txn: key.1,
            label: String::new(),
            detail: String::new(),
            scope: String::new(),
            grp: None,
            undoes: None,
            n_ops: 0,
            recorded_at: None,
        });
        meta.n_ops = rows.len() as u32; // what is left of it is all there will ever be
        rep.kept += into.append_txn(&TxnBatch { meta, rows }, ctx).await?.added;
    }
    // The damaged rows go along, set aside: the new log refuses them (their hash does not match) and keeps them in its
    // quarantine as they were read, where each can be repaired by itself later (`repair`). Not when rolling back: that
    // is a promise of a state the cave was really in, with nothing pending.
    if keep == Keep::Readable {
        for row in aside {
            // (offered as one op by itself, so the transaction it came from is not made to wait for it: what survived
            // of that transaction is already in, and counted)
            let meta = TxnMeta {
                actor: row.actor,
                txn: row.txn,
                label: String::new(),
                detail: String::new(),
                scope: String::new(),
                grp: None,
                undoes: None,
                n_ops: 1,
                recorded_at: None,
            };
            into.append_txn(
                &TxnBatch {
                    meta,
                    rows: vec![row],
                },
                ctx,
            )
            .await?;
        }
        if rep.missing > 0 {
            into.set_meta("recovered_missing", &rep.missing.to_string())
                .await?;
        }
    }
    for u in from.users().await.unwrap_or_default() {
        into.put_user(&u).await?;
    }
    for a in from.actors().await.unwrap_or_default() {
        into.put_actor(&a).await?;
    }
    for (k, v) in [
        ("format_version", FORMAT_VERSION.to_string()),
        ("min_reader", MIN_READER.to_string()),
        ("min_writer", MIN_WRITER.to_string()),
    ] {
        into.set_meta(k, &v).await?;
    }
    for k in ["name", "generator"] {
        if let Ok(Some(v)) = from.meta(k).await {
            into.set_meta(k, &v).await?;
        }
    }
    if let Ok(Some(old)) = from.meta("cave_id").await {
        into.set_meta("recovered_from", &old).await?;
    }
    seal(into, ctx).await?;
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
