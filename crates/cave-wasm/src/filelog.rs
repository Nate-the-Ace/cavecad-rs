//! The open cave's file log: what is kept of an edit besides its effect. Every op applied to the open document is
//! journaled (`Document::journal`); here each is attached to the transaction (one undo step in one panel, with its edit
//! group and what it undid) that made it, and `file_image` turns that into the cave file's tables (spec D1, D3).

use cave_doc::{Document, Edit, Op};
use cave_oplog::{
    ActorRow, AppendCtx, MemoryOpStore, OpStore, TxnBatch, UserRow, init_store, save_document, seal,
};
use std::cell::RefCell;
use std::collections::HashMap;

/// A local transaction not yet written to the log.
struct Pending {
    actor: u64,
    first: u64,
    scope: String,
    label: String,
    grp: Option<u64>,
    undoes: Option<(u64, u64)>,
    clocks: Vec<u64>,
    /// False for a transaction put on no undo history (`record_unhistoried`): no later half of a gesture joins it.
    on_history: bool,
}

/// Who is editing: the account or guest behind this session (set by the app).
#[derive(Default, Clone)]
pub(crate) struct Identity {
    pub user_id: String,
    pub kind: String,
    pub name: String,
    pub guest_name: String,
    pub member_id: String,
    pub device: String,
    /// The id this device used as a guest before signing in (empty if none): kept as its own person, linked to the account.
    pub guest_id: String,
}

#[derive(Default)]
pub(crate) struct FileLog {
    store: MemoryOpStore,
    pending: Vec<Pending>,
    undo: HashMap<String, Vec<(u64, u64)>>,
    redo: HashMap<String, Vec<(u64, u64)>>,
    group_start: Option<u64>,
    identity: Identity,
    /// Repairs staged for this cave's damaged changes (`cave_oplog::bench`). Gone with the cave when another is opened.
    bench: cave_oplog::bench::Bench,
}

thread_local! {
    static LOG: RefCell<FileLog> = RefCell::new(FileLog::default());
}

/// The store methods never wait, so a future from them is ready on its first poll.
pub(crate) fn block_on<T>(fut: impl std::future::Future<Output = T>) -> T {
    use std::task::{Context, Poll, Waker};
    let mut fut = std::pin::pin!(fut);
    match fut.as_mut().poll(&mut Context::from_waker(Waker::noop())) {
        Poll::Ready(v) => v,
        Poll::Pending => unreachable!("an in-memory store never waits"),
    }
}

/// A new cave is open (`install`): the log starts from the document as it is, one transaction per op.
pub(crate) fn reset(doc: &mut Document) {
    let store = MemoryOpStore::new();
    block_on(save_document(&store, doc, &AppendCtx::default())).expect("memory store");
    doc.start_journal();
    LOG.with(|l| {
        let mut l = l.borrow_mut();
        let identity = std::mem::take(&mut l.identity);
        *l = FileLog {
            store,
            identity,
            ..FileLog::default()
        };
    });
}

/// A cave opened from a file: its log is the file's, and the document is what it replays to.
pub(crate) fn adopt(doc: &mut Document, store: MemoryOpStore) {
    doc.start_journal();
    LOG.with(|l| {
        let mut l = l.borrow_mut();
        let identity = std::mem::take(&mut l.identity);
        *l = FileLog {
            store,
            identity,
            ..FileLog::default()
        };
    });
}

pub(crate) fn set_identity(i: Identity) {
    LOG.with(|l| l.borrow_mut().identity = i);
}

pub(crate) fn begin_group() {
    LOG.with(|l| l.borrow_mut().group_start = None);
}

pub(crate) fn end_group() {
    LOG.with(|l| l.borrow_mut().group_start = None);
}

fn clocks_of(edit: &Edit) -> (u64, u64, Vec<u64>) {
    let first = edit.ops.iter().map(|o| o.stamp.counter).min().unwrap_or(0);
    let actor = edit.ops.first().map_or(0, |o| o.stamp.actor.0);
    (
        actor,
        first,
        edit.ops.iter().map(|o| o.stamp.counter).collect(),
    )
}

/// A local edit was put on `scope`'s undo history: one transaction, or (`joins`) more ops added to the scope's last one.
pub(crate) fn record(scope: &str, edit: &Edit, joins: bool, in_group: bool) {
    if edit.ops.is_empty() {
        return;
    }
    LOG.with(|l| {
        let mut l = l.borrow_mut();
        let (actor, first, clocks) = clocks_of(edit);
        if joins
            && let Some(p) = l
                .pending
                .iter_mut()
                .rev()
                .find(|p| p.scope == scope && p.undoes.is_none() && p.on_history)
        {
            p.clocks.extend(clocks);
            return;
        }
        if joins && let Some(step) = l.undo.get(scope).and_then(|u| u.last()).copied() {
            // The step these ops join was already written to the log (a save came between the two halves of one
            // gesture), and a written transaction is never reopened. They become a transaction of their own in that
            // step's group, and stay ONE step of the panel's history: a second entry here would make the next Undo
            // point at the wrong transaction, for good.
            l.pending.push(Pending {
                actor,
                first,
                scope: scope.into(),
                label: String::new(),
                grp: Some(step.1),
                undoes: None,
                clocks,
                on_history: true,
            });
            return;
        }
        if in_group && l.group_start.is_none() {
            l.group_start = Some(first);
        }
        let grp = if in_group { l.group_start } else { None };
        l.pending.push(Pending {
            actor,
            first,
            scope: scope.into(),
            label: String::new(),
            grp,
            undoes: None,
            clocks,
            on_history: true,
        });
        l.undo.entry(scope.into()).or_default().push((actor, first));
        l.redo.remove(scope);
    });
}

/// A local edit put on no undo history (a one-time adoption the person did not make): journalled as a transaction of
/// its own in `scope`, in no group and undoing nothing, while `scope`'s undo and redo links are left as they were, so the
/// next Undo or Redo still names the person's own step.
pub(crate) fn record_unhistoried(scope: &str, edit: &Edit) {
    if edit.ops.is_empty() {
        return;
    }
    LOG.with(|l| {
        let mut l = l.borrow_mut();
        let (actor, first, clocks) = clocks_of(edit);
        l.pending.push(Pending {
            actor,
            first,
            scope: scope.into(),
            label: String::new(),
            grp: None,
            undoes: None,
            clocks,
            on_history: false,
        });
    });
}

/// An undo or redo made `edit` in `scope`: a transaction that undoes the one it reverses.
pub(crate) fn record_undo(scope: &str, edit: &Edit, redo: bool) {
    if edit.ops.is_empty() {
        return;
    }
    LOG.with(|l| {
        let mut l = l.borrow_mut();
        let (actor, first, clocks) = clocks_of(edit);
        let target = if redo {
            l.redo.get_mut(scope).and_then(Vec::pop)
        } else {
            l.undo.get_mut(scope).and_then(Vec::pop)
        };
        l.pending.push(Pending {
            actor,
            first,
            scope: scope.into(),
            label: if redo { "redo" } else { "undo" }.into(),
            grp: None,
            undoes: target,
            clocks,
            on_history: true,
        });
        let key = (actor, first);
        if redo {
            l.undo.entry(scope.into()).or_default().push(key);
        } else {
            l.redo.entry(scope.into()).or_default().push(key);
        }
    });
}

/// Writes everything journaled since last time into the log and returns the cave file's tables as JSON (the image). `now`
/// is the time in milliseconds, for display only (`recorded_at`).
pub(crate) fn image(
    doc: &mut Document,
    cave_id: &str,
    name: &str,
    generator: &str,
    now: i64,
) -> Result<String, String> {
    LOG.with(|l| {
        let mut l = l.borrow_mut();
        let ctx = AppendCtx {
            recorded_at: Some(now),
        };
        let fail = |e: cave_oplog::OplogError| e.to_string();
        block_on(init_store(&l.store, cave_id, name, generator)).map_err(fail)?;
        block_on(l.store.set_meta("name", name)).map_err(fail)?;
        block_on(l.store.set_meta("generator", generator)).map_err(fail)?;
        // what has been applied since the last time; the journal keeps only what is not yet in the log
        let journal: Vec<Op> = doc.take_journal();
        let mut used = vec![false; journal.len()];
        let pending = std::mem::take(&mut l.pending);
        for p in &pending {
            let mut ops = Vec::new();
            for (i, op) in journal.iter().enumerate() {
                if !used[i] && op.stamp.actor.0 == p.actor && p.clocks.contains(&op.stamp.counter) {
                    used[i] = true;
                    ops.push(op.clone());
                }
            }
            if ops.is_empty() {
                continue;
            }
            let mut b = TxnBatch::from_ops(&ops, &p.label, &p.scope).map_err(fail)?;
            b.meta.grp = p.grp;
            b.meta.undoes = p.undoes;
            debug_assert_eq!(b.meta.txn, p.first.min(b.meta.txn));
            block_on(l.store.append_txn(&b, &ctx)).map_err(fail)?;
        }
        // everything else (ops from other editors, edits made without a history step) stands alone
        for (i, op) in journal.iter().enumerate() {
            if !used[i] {
                block_on(l.store.append_txn(&TxnBatch::singleton(op), &ctx)).map_err(fail)?;
            }
        }
        let id = l.identity.clone();
        if !id.user_id.is_empty() {
            block_on(l.store.put_user(&UserRow {
                user_id: id.user_id.clone(),
                kind: id.kind.clone(),
                name: id.name.clone(),
                guest_name: id.guest_name.clone(),
                member_id: id.member_id.clone(),
            }))
            .map_err(fail)?;
        }
        if !id.guest_id.is_empty() && id.kind == "member" {
            // the person was a guest on this device before: that guest stays, with the name they typed, linked to the account
            block_on(l.store.put_user(&UserRow {
                user_id: id.guest_id.clone(),
                kind: "guest".into(),
                name: id.guest_name.clone(),
                guest_name: id.guest_name.clone(),
                member_id: id.member_id.clone(),
            }))
            .map_err(fail)?;
        }
        block_on(l.store.put_actor(&ActorRow {
            actor: doc.actor().0,
            user_id: id.user_id,
            name: id.name,
            device: id.device,
            first_seen: Some(now),
            seen_at: Some(now),
        }))
        .map_err(fail)?;
        block_on(seal(&l.store, &ctx)).map_err(fail)?;
        Ok(l.store.to_image())
    })
}

/// What `merge` answers when the other copy is not this cave (or this cave has never been written to a file).
pub(crate) const NOT_THIS_CAVE: &str = "that copy is a different cave";

/// The open cave's id as its file records it: empty until the cave has been written to a file once (a new cave, an
/// imported survey) or when it was opened from a file that has none.
pub(crate) fn cave_id() -> String {
    LOG.with(|l| {
        block_on(l.borrow().store.meta("cave_id"))
            .ok()
            .flatten()
            .unwrap_or_default()
    })
}

/// The name of each person the open cave knows, by id: the file's people table, and whoever is editing now.
pub(crate) fn people() -> std::collections::BTreeMap<String, String> {
    let named = |id: &str, name: &str, guest: &str| {
        let n = if name.trim().is_empty() { guest } else { name };
        (id.to_string(), n.trim().to_string())
    };
    LOG.with(|l| {
        let l = l.borrow();
        let mut out: std::collections::BTreeMap<String, String> = block_on(l.store.users())
            .unwrap_or_default()
            .into_iter()
            .map(|u| named(&u.user_id, &u.name, &u.guest_name))
            .collect();
        let me = &l.identity;
        out.extend([named(&me.user_id, &me.name, &me.guest_name)]);
        out
    })
}

/// The names of everyone who has edited the open cave: the file's people table, and whoever is editing now (written
/// into the table only when the cave is saved). Only empty names are left out: a guest still called by the device
/// ("Laptop", "Phone") is listed like anyone else (Nathan, 2026-12-11).
pub(crate) fn editor_names() -> Vec<String> {
    let pick = |name: &str, guest: &str| {
        if name.trim().is_empty() {
            guest.to_string()
        } else {
            name.to_string()
        }
    };
    LOG.with(|l| {
        let l = l.borrow();
        let mut out: Vec<String> = block_on(l.store.users())
            .unwrap_or_default()
            .into_iter()
            .map(|u| pick(&u.name, &u.guest_name))
            .collect();
        out.push(pick(&l.identity.name, &l.identity.guest_name));
        out.retain(|n| !n.trim().is_empty());
        out
    })
}

/// Brings another copy of the same cave (a stored file's tables, written by another tab or an earlier session) into this
/// one: its transactions, people and ops are added to the log, and the ops this copy did not have are applied to the
/// open document. Ops commute, so nothing either copy did is lost. Returns how many ops were new.
pub(crate) fn merge(doc: &mut Document, image: &str) -> Result<u64, String> {
    merge_report(doc, image).map(|(added, _)| added)
}

/// [`merge`], also giving back the ops it applied to the open document (what a sync says came in).
pub(crate) fn merge_report(doc: &mut Document, image: &str) -> Result<(u64, Vec<Op>), String> {
    let fail = |e: cave_oplog::OplogError| e.to_string();
    let theirs = MemoryOpStore::from_image(image).map_err(fail)?;
    block_on(cave_oplog::check_levels(&theirs)).map_err(fail)?;
    let their_id = block_on(theirs.meta("cave_id")).map_err(fail)?;
    // Only a copy of this very cave: ops from another cave (a different file of the same name, the survey imported
    // again) would be mixed into this one for good, and an import's stamps would clash with it.
    let our_id = LOG
        .with(|l| block_on(l.borrow().store.meta("cave_id")))
        .map_err(fail)?;
    if our_id.is_none() || our_id != their_id {
        return Err(NOT_THIS_CAVE.into());
    }
    add_their_log(doc, &their_log(&theirs, None)?)
}

/// What `bring_in` answers for a copy of this very cave.
pub(crate) const SAME_CAVE: &str = "that copy is this cave: sync it instead";

/// Reads another cave's file tables for a bring-in: the store and its cave id (empty when it has none). Refuses a copy
/// of this very cave ([`SAME_CAVE`]) and a file this version may not read.
pub(crate) fn their_store(image: &str) -> Result<(MemoryOpStore, String), String> {
    let fail = |e: cave_oplog::OplogError| e.to_string();
    let theirs = MemoryOpStore::from_image(image).map_err(fail)?;
    block_on(cave_oplog::check_levels(&theirs)).map_err(fail)?;
    let their_id = block_on(theirs.meta("cave_id"))
        .map_err(fail)?
        .unwrap_or_default();
    if !their_id.is_empty() && their_id == cave_id() {
        return Err(SAME_CAVE.into());
    }
    Ok((theirs, their_id))
}

/// Brings another cave's log into this one (the person chose to): everything of theirs, as `merge` would add it.
/// Refuses a copy of this very cave ([`SAME_CAVE`]).
pub(crate) fn bring_in_log(
    doc: &mut Document,
    theirs: &MemoryOpStore,
) -> Result<(u64, Vec<Op>), String> {
    let fail = |e: cave_oplog::OplogError| e.to_string();
    let their_id = block_on(theirs.meta("cave_id"))
        .map_err(fail)?
        .unwrap_or_default();
    if !their_id.is_empty() && their_id == cave_id() {
        return Err(SAME_CAVE.into());
    }
    add_their_log(doc, &their_log(theirs, Some(&their_id))?)
}

/// The actor every cave builder stamped a new cave's first ops with before 2026-12-12 (`new_cave`, imports, the demo
/// caves): the same `(actor, clock)` stamps in every such cave, so two of them clash in one log.
pub(crate) const STARTER_ACTOR: u64 = 1;

/// The actor that stands in for [`STARTER_ACTOR`] when the cave `their_id` is brought into another one. Permanent: a
/// later file of the same cave must give the same stamps, or its ops would come in twice.
fn stand_in_actor(their_id: &str) -> u64 {
    // FNV-1a, kept to 53 bits (a JavaScript number) and odd like a session's random actor
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for b in their_id.bytes() {
        h = (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3);
    }
    let a = (h & ((1 << 53) - 1)) | 1;
    if a == STARTER_ACTOR { 3 } else { a }
}

/// Another copy's log, read for adding to this one: its transactions with their rows, its people and its actors.
struct TheirLog {
    batches: Vec<TxnBatch>,
    users: Vec<UserRow>,
    actors: Vec<ActorRow>,
    /// Whether any row's hash does not match its content (this log refuses it into quarantine, as anywhere).
    damaged: bool,
}

/// Reads `theirs` for adding to this cave. For a bring-in (`brought_in`: their cave id) its [`STARTER_ACTOR`] ops,
/// transactions and actor rows move to the cave's own stand-in actor (each op re-hashed), so they never clash with this
/// cave's starter stamps. Everything else is carried as it is: rows this version cannot read, and damaged rows (left
/// with their stamp and hash, for this log to quarantine).
fn their_log(theirs: &MemoryOpStore, brought_in: Option<&str>) -> Result<TheirLog, String> {
    use std::collections::BTreeMap;
    let fail = |e: cave_oplog::OplogError| e.to_string();
    let to = brought_in.map(stand_in_actor);
    let swap = |a: u64| match to {
        Some(to) if a == STARTER_ACTOR => to,
        _ => a,
    };
    let mut damaged = false;
    let mut by: BTreeMap<(u64, u64), Vec<cave_oplog::OpRow>> = BTreeMap::new();
    for (_, mut r) in block_on(theirs.read_ops(0)).map_err(fail)? {
        let sound = r.compute_hash().ok() == Some(r.op_hash);
        damaged |= !sound;
        if sound && swap(r.actor) != r.actor {
            r.actor = swap(r.actor);
            r.op_hash = r.compute_hash().map_err(fail)?;
        }
        by.entry((r.actor, r.txn)).or_default().push(r);
    }
    let mut metas: BTreeMap<(u64, u64), cave_oplog::TxnMeta> = BTreeMap::new();
    for mut m in block_on(theirs.txns()).map_err(fail)? {
        m.actor = swap(m.actor);
        m.undoes = m.undoes.map(|(a, t)| (swap(a), t));
        metas.insert((m.actor, m.txn), m);
    }
    let batches = by
        .into_iter()
        .map(|(key, rows)| TxnBatch {
            meta: metas
                .remove(&key)
                .unwrap_or_else(|| bare_meta(key, rows.len())),
            rows,
        })
        .collect();
    let mut actors = block_on(theirs.actors()).map_err(fail)?;
    for a in &mut actors {
        a.actor = swap(a.actor);
    }
    Ok(TheirLog {
        batches,
        users: block_on(theirs.users()).map_err(fail)?,
        actors,
        damaged,
    })
}

/// The cave `theirs` holds, replayed apart from the open one from the same rows a bring-in adds (`brought_in`: their
/// cave id; see [`their_log`]), so what is decided about it compares the stamps that will be in this cave. A transaction
/// that did not arrive whole is left out, as on load.
pub(crate) fn their_doc(
    theirs: &MemoryOpStore,
    brought_in: Option<&str>,
) -> Result<Document, String> {
    use cave_oplog::{Decoded, Upcasters, decode_row};
    let fail = |e: cave_oplog::OplogError| e.to_string();
    let mut doc = Document::new(cave_doc::ActorId(STARTER_ACTOR));
    // ops pruned into a snapshot are read from it, moved the same way
    if let Some(snap) = block_on(theirs.snapshot()).map_err(fail)? {
        let to = brought_in.map(stand_in_actor);
        let ops: Vec<Op> = serde_json::from_str(&snap.payload)
            .map_err(|e| format!("their snapshot is unreadable: {e}"))?;
        for mut op in ops {
            if let Some(to) = to
                && op.stamp.actor.0 == STARTER_ACTOR
            {
                op.stamp.actor = cave_doc::ActorId(to);
            }
            let _ = doc.apply(&op);
        }
    }
    let up = Upcasters::builtin();
    for b in their_log(theirs, brought_in)?.batches {
        if (b.rows.len() as u64) < u64::from(b.meta.n_ops) {
            continue;
        }
        for r in &b.rows {
            if let Decoded::Known(op) = decode_row(r, &up) {
                // one that cannot be applied is left out, as on load
                let _ = doc.apply(&op);
            }
        }
    }
    Ok(doc)
}

/// Names the scope's newest transaction not yet written (a bring-in's "Bring in Pitfall Cave").
pub(crate) fn label_last(scope: &str, label: &str) {
    LOG.with(|l| {
        if let Some(p) = l
            .borrow_mut()
            .pending
            .iter_mut()
            .rev()
            .find(|p| p.scope == scope && p.undoes.is_none())
        {
            p.label = label.to_string();
        }
    });
}

/// Whether the open cave's log holds every op of `theirs` (by hash), as a bring-in adds them when it is another cave.
/// Never while one of their rows is damaged: that change could not come in.
pub(crate) fn holds_all(theirs: &MemoryOpStore) -> Result<bool, String> {
    let fail = |e: cave_oplog::OplogError| e.to_string();
    let their_id = block_on(theirs.meta("cave_id"))
        .map_err(fail)?
        .unwrap_or_default();
    let other = !their_id.is_empty() && their_id != cave_id();
    let log = their_log(theirs, other.then_some(their_id.as_str()))?;
    if log.damaged {
        return Ok(false);
    }
    LOG.with(|l| {
        let ours: std::collections::HashSet<[u8; 32]> = block_on(l.borrow().store.read_ops(0))
            .map_err(fail)?
            .into_iter()
            .map(|(_, r)| r.op_hash)
            .collect();
        Ok(log
            .batches
            .iter()
            .flat_map(|b| &b.rows)
            .all(|r| ours.contains(&r.op_hash)))
    })
}

/// A bare transaction of `n` ops, for ops written without one.
fn bare_meta(key: (u64, u64), n: usize) -> cave_oplog::TxnMeta {
    cave_oplog::TxnMeta {
        actor: key.0,
        txn: key.1,
        label: String::new(),
        detail: String::new(),
        scope: String::new(),
        grp: None,
        undoes: None,
        n_ops: n as u32,
        recorded_at: None,
    }
}

/// Adds another copy's transactions, people and actors to the open cave's log and applies the ops this cave did not
/// have. The caller has decided the copy may come in (the same cave, or a cave the person is bringing in).
fn add_their_log(doc: &mut Document, theirs: &TheirLog) -> Result<(u64, Vec<Op>), String> {
    use cave_oplog::{Decoded, Upcasters, decode_row};
    let fail = |e: cave_oplog::OplogError| e.to_string();
    LOG.with(|l| {
        let l = l.borrow_mut();
        let before = block_on(l.store.head()).map_err(fail)?;
        let ctx = AppendCtx::default();
        let mut added = 0;
        for b in &theirs.batches {
            added += block_on(l.store.append_txn(b, &ctx)).map_err(fail)?.added;
        }
        for u in &theirs.users {
            block_on(l.store.put_user(u)).map_err(fail)?;
        }
        for a in &theirs.actors {
            block_on(l.store.put_actor(a)).map_err(fail)?;
        }
        // the new rows are the ones after the old end of the log
        let up = Upcasters::builtin();
        let mut applied = Vec::new();
        for (_, r) in block_on(l.store.read_ops(before)).map_err(fail)? {
            if let Decoded::Known(op) = decode_row(&r, &up) {
                // one that cannot be applied is left out, as on load
                if doc.apply(&op).is_ok() {
                    applied.push(op);
                }
            }
        }
        Ok((added, applied))
    })
}

// ---- The repair bench (cave_oplog::bench): the damaged stretch of a recovered cave, worked on apart from it ----

fn oplog_err(e: cave_oplog::OplogError) -> String {
    e.to_string()
}

/// The damaged stretch of the open cave's log, step by step, with what is staged (JSON of `bench::Section`).
pub(crate) fn repair_section(doc: &Document) -> Result<String, String> {
    LOG.with(|l| {
        let l = l.borrow();
        let section = block_on(l.bench.section(&l.store, doc)).map_err(oplog_err)?;
        serde_json::to_string(&section).map_err(|e| e.to_string())
    })
}

/// Tries to find the open damaged changes again from their hashes; stages what it finds. Returns how many.
pub(crate) fn repair_try_hash(work: u64) -> Result<u32, String> {
    LOG.with(|l| {
        let l = &mut *l.borrow_mut();
        block_on(l.bench.try_hash(&l.store, work)).map_err(oplog_err)
    })
}

/// Stages what another copy of this cave (a file's tables) can give back. Refused for a copy of a different cave.
pub(crate) fn repair_from_copy(image: &str, source: &str) -> Result<u32, String> {
    let theirs = MemoryOpStore::from_image(image).map_err(oplog_err)?;
    let their_id = block_on(theirs.meta("cave_id")).map_err(oplog_err)?;
    LOG.with(|l| {
        let l = &mut *l.borrow_mut();
        // the same cave: the one this was recovered from, or (a copy made since) this one itself
        let ours = [
            block_on(l.store.meta("recovered_from")).map_err(oplog_err)?,
            block_on(l.store.meta("cave_id")).map_err(oplog_err)?,
        ];
        if let Some(id) = &their_id
            && !ours.iter().flatten().any(|o| o == id)
        {
            return Err("that is a copy of a different cave".into());
        }
        block_on(l.bench.from_copy(&l.store, &theirs, source)).map_err(oplog_err)
    })
}

/// Stages what a list of changes without hashes (the server's history of the cave, as JSON ops) can give back.
pub(crate) fn repair_from_ops(ops_json: &str, source: &str) -> Result<u32, String> {
    let ops = cave_oplog::ops_from_json(ops_json).map_err(oplog_err)?;
    LOG.with(|l| {
        let l = &mut *l.borrow_mut();
        block_on(l.bench.from_ops(&l.store, &ops, source)).map_err(oplog_err)
    })
}

/// One bench action on the damaged change `key` (`actor:clock`): `accept`, `retype` (with `text`), `leave-out`,
/// `unstage`.
pub(crate) fn repair_act(action: &str, key: &str, text: &str) -> Result<(), String> {
    let key = cave_oplog::bench::parse_key(key).ok_or("no such change")?;
    LOG.with(|l| {
        let l = &mut *l.borrow_mut();
        match action {
            "accept" => block_on(l.bench.accept(&l.store, key)).map_err(oplog_err),
            "retype" => block_on(l.bench.retype(&l.store, key, text)).map_err(oplog_err),
            "leave-out" => block_on(l.bench.leave_out(&l.store, key)).map_err(oplog_err),
            "unstage" => {
                l.bench.unstage(key);
                Ok(())
            }
            other => Err(format!("unknown repair action ({other})")),
        }
    })
}

/// How many damaged changes of the open cave are still open (nothing put back for them). Cheap when there are none.
pub(crate) fn repair_open() -> usize {
    LOG.with(|l| {
        let l = l.borrow();
        if block_on(l.store.quarantine()).map_or(true, |q| q.is_empty()) {
            return 0;
        }
        block_on(cave_oplog::repair::open_parts(&l.store)).map_or(0, |p| p.len())
    })
}

/// Takes everything off the bench.
pub(crate) fn repair_clear() {
    LOG.with(|l| l.borrow_mut().bench.clear());
}

/// The cave as it was at a step (every change up to `clock`), with what is staged counted in.
pub(crate) fn repair_doc_at(clock: u64) -> Result<Document, String> {
    LOG.with(|l| {
        let l = l.borrow();
        block_on(l.bench.doc_at(&l.store, clock)).map_err(oplog_err)
    })
}

/// Puts everything staged back into the open cave and its log (JSON of `bench::PutBack`).
pub(crate) fn repair_put_back(doc: &mut Document, now: i64) -> Result<String, String> {
    LOG.with(|l| {
        let l = &mut *l.borrow_mut();
        let ctx = AppendCtx {
            recorded_at: Some(now),
        };
        let done = block_on(l.bench.put_back(&l.store, doc, &ctx)).map_err(oplog_err)?;
        serde_json::to_string(&done).map_err(|e| e.to_string())
    })
}
