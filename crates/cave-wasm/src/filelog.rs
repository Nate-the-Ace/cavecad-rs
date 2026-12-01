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
    mark: usize,
    pending: Vec<Pending>,
    undo: HashMap<String, Vec<(u64, u64)>>,
    redo: HashMap<String, Vec<(u64, u64)>>,
    group_start: Option<u64>,
    identity: Identity,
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
                .find(|p| p.scope == scope && p.undoes.is_none())
        {
            p.clocks.extend(clocks);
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
        });
        l.undo.entry(scope.into()).or_default().push((actor, first));
        l.redo.remove(scope);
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
        let journal: Vec<Op> = doc.journal()[l.mark.min(doc.journal().len())..].to_vec();
        l.mark = doc.journal().len();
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

/// Brings another copy of the same cave (a stored file's tables, written by another tab or an earlier session) into this
/// one: its transactions, people and ops are added to the log, and the ops this copy did not have are applied to the
/// open document. Ops commute, so nothing either copy did is lost. Returns how many ops were new.
pub(crate) fn merge(doc: &mut Document, image: &str) -> Result<u64, String> {
    use cave_oplog::{Decoded, OpRow, Upcasters, decode_row};
    let fail = |e: cave_oplog::OplogError| e.to_string();
    let theirs = MemoryOpStore::from_image(image).map_err(fail)?;
    block_on(cave_oplog::check_levels(&theirs)).map_err(fail)?;
    LOG.with(|l| {
        let l = l.borrow_mut();
        let before = block_on(l.store.head()).map_err(fail)?;
        let metas = block_on(theirs.txns()).map_err(fail)?;
        let rows = block_on(theirs.read_ops(0)).map_err(fail)?;
        let ctx = AppendCtx::default();
        let mut by: std::collections::BTreeMap<(u64, u64), Vec<OpRow>> = Default::default();
        for (_, r) in rows {
            by.entry((r.actor, r.txn)).or_default().push(r);
        }
        let mut added = 0;
        for (key, rows) in by {
            let meta = metas
                .iter()
                .find(|m| (m.actor, m.txn) == key)
                .cloned()
                .unwrap_or_else(|| cave_oplog::TxnMeta {
                    actor: key.0,
                    txn: key.1,
                    label: String::new(),
                    detail: String::new(),
                    scope: String::new(),
                    grp: None,
                    undoes: None,
                    n_ops: rows.len() as u32,
                    recorded_at: None,
                });
            added += block_on(l.store.append_txn(&TxnBatch { meta, rows }, &ctx))
                .map_err(fail)?
                .added;
        }
        for u in block_on(theirs.users()).map_err(fail)? {
            block_on(l.store.put_user(&u)).map_err(fail)?;
        }
        for a in block_on(theirs.actors()).map_err(fail)? {
            block_on(l.store.put_actor(&a)).map_err(fail)?;
        }
        // the new rows are the ones after the old end of the log
        let up = Upcasters::builtin();
        for (_, r) in block_on(l.store.read_ops(before)).map_err(fail)? {
            if let Decoded::Known(op) = decode_row(&r, &up) {
                doc.apply(&op).map_err(|e| format!("{e:?}"))?;
            }
        }
        Ok(added)
    })
}
