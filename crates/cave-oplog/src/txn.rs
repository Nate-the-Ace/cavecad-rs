//! Transactions and the people behind them (spec D1, D3): the unit of one user action, who made it, and when it was
//! recorded (display only).

use crate::error::OplogError;
use crate::row::{OpRow, encode};
use cave_doc::Op;

/// A transaction: an atomic, labelled group of ops by one actor. Identified by `(actor, txn)`, where `txn` is the
/// clock of its first op (unique by construction, stable under replay and sync).
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct TxnMeta {
    /// The editor.
    pub actor: u64,
    /// The clock of the first op.
    pub txn: u64,
    /// A stable machine key (`draw-line`, `undo`, `revert`, ...), localised by the UI; empty when not known.
    pub label: String,
    /// Optional short display text ("Wall 12").
    pub detail: String,
    /// The engine's undo scope that made it (`map`, `profile`, ...); empty when not known.
    pub scope: String,
    /// The first clock of the edit group (one gesture) it belongs to.
    pub grp: Option<u64>,
    /// The `(actor, txn)` this undoes, redoes or reverts.
    pub undoes: Option<(u64, u64)>,
    /// How many ops it has: a reader applies it only when all are present.
    pub n_ops: u32,
    /// When this copy stored it, milliseconds since 1970. Display only.
    pub recorded_at: Option<i64>,
}

/// A transaction with its op rows, ready to append in one atomic step.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct TxnBatch {
    /// The transaction.
    pub meta: TxnMeta,
    /// Its ops, in the order they were made.
    pub rows: Vec<OpRow>,
}

impl TxnBatch {
    /// A transaction from the ops of one edit. All ops must be by one actor; `txn` is the smallest clock.
    pub fn from_ops(ops: &[Op], label: &str, scope: &str) -> Result<TxnBatch, OplogError> {
        let first = ops
            .iter()
            .min_by_key(|o| o.stamp.counter)
            .ok_or_else(|| OplogError::Apply("a transaction needs at least one op".into()))?;
        let actor = first.stamp.actor;
        if ops.iter().any(|o| o.stamp.actor != actor) {
            return Err(OplogError::Apply("a transaction is by one actor".into()));
        }
        let txn = first.stamp.counter;
        let rows: Vec<OpRow> = ops
            .iter()
            .map(|o| {
                let mut r = encode(o);
                r.txn = txn;
                r
            })
            .collect();
        Ok(TxnBatch {
            meta: TxnMeta {
                actor: actor.0,
                txn,
                label: label.to_string(),
                detail: String::new(),
                scope: scope.to_string(),
                grp: None,
                undoes: None,
                n_ops: ops.len() as u32,
                recorded_at: None,
            },
            rows,
        })
    }

    /// One op as its own transaction (what an op without a known group is).
    pub fn singleton(op: &Op) -> TxnBatch {
        Self::from_ops(std::slice::from_ref(op), "", "").expect("one op is a transaction")
    }
}

/// How many ops a stored transaction should say it has after a batch for it was appended, or `None` when no
/// transaction row is to be kept. `have` is what the stored row says now, `claimed` what the batch says, `sent` how many
/// rows the batch carried and `held` how many rows this copy now holds under the transaction.
///
/// A reader applies a transaction only once it holds as many rows as the row says (a torn delivery waits for the rest).
/// But an op this copy will never hold under this transaction must not make it wait for ever: one refused into
/// quarantine, or one already held under another grouping (an op that came alone first, from a room, and then inside its
/// transaction). So when the batch carries the whole transaction and speaks for at least as many ops as the stored row,
/// the count becomes what is really held. A partial batch can excuse nothing and only ever raises the count. A batch
/// that left no row under its transaction (every op already held elsewhere) makes no transaction row at all.
pub fn settle_n_ops(have: Option<u32>, claimed: u32, sent: usize, held: u32) -> Option<u32> {
    let whole = sent as u64 == u64::from(claimed);
    match have {
        None if held == 0 => None,
        None if whole => Some(held),
        None => Some(claimed),
        Some(h) if whole && claimed >= h => Some(held.max(1)),
        Some(h) => Some(h.max(claimed)),
    }
}

/// Who an actor id was. Actor ids are random per opened session, so one person has many.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct ActorRow {
    /// The session's actor id.
    pub actor: u64,
    /// The person's backend id (a UUID): the same across sessions and devices of one account, or of one guest.
    pub user_id: String,
    /// Display name for this session.
    pub name: String,
    /// Device label.
    pub device: String,
    /// First time this copy saw the actor (display only).
    pub first_seen: Option<i64>,
    /// Latest time (display only).
    pub seen_at: Option<i64>,
}

/// A person who edited: a signed-in member or a guest. A guest's entered name is kept (`guest_name`) so it can be
/// attached to an invited account later (`member_id`) without losing who the edits were.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct UserRow {
    /// The backend UUID.
    pub user_id: String,
    /// `member` or `guest`.
    pub kind: String,
    /// The name shown now.
    pub name: String,
    /// What the person typed as a guest; never overwritten by a member name.
    pub guest_name: String,
    /// The member account this guest became (empty until then).
    pub member_id: String,
}

/// A saved set-hash of the log up to row `up_to_n`.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Checkpoint {
    /// Rows with `n <= up_to_n` are covered.
    pub up_to_n: u64,
    /// How many ops that is (including ones pruned before).
    pub op_count: u64,
    /// Sum of their op hashes (see `canon::set_add`).
    pub set_hash: [u8; 32],
    /// When it was made (display only).
    pub created_at: Option<i64>,
}

/// An op that was not stored: two different ops under one stamp, or one the file could not hold.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct QuarantineRow {
    /// Why.
    pub reason: String,
    /// The row as text (hash in hex) so a person or a later version can look at it.
    pub raw: String,
}

/// What the app knows that the core does not (no clock access in the core).
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct AppendCtx {
    /// "Now", milliseconds since 1970, or `None`. Stored as `recorded_at`; never used for anything else.
    pub recorded_at: Option<i64>,
}

/// What an append did.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct AppendReport {
    /// Rows that were new.
    pub added: u64,
    /// Rows already held (same op hash).
    pub duplicates: u64,
    /// Rows refused into quarantine.
    pub quarantined: u64,
}

/// Whether `target` is still in effect: true unless an undo of it is itself in effect. `txns` is every transaction
/// of the cave; the chain follows `undoes` (an undo of an undo is a redo).
pub fn effective(txns: &[TxnMeta], target: (u64, u64)) -> bool {
    fn go(txns: &[TxnMeta], t: (u64, u64), depth: usize) -> bool {
        if depth > 1000 {
            return true;
        }
        !txns
            .iter()
            .filter(|u| u.undoes == Some(t))
            .any(|u| go(txns, (u.actor, u.txn), depth + 1))
    }
    go(txns, target, 0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use cave_doc::{Action, ActorId, Field, Kind, Stamp, Value};
    use cave_id::{IdSource, SeqIds};

    fn ops(actor: u64, clocks: &[u64]) -> Vec<Op> {
        let id = SeqIds::new(1).next_id();
        clocks
            .iter()
            .map(|c| Op {
                stamp: Stamp {
                    counter: *c,
                    actor: ActorId(actor),
                },
                action: if *c == clocks[0] {
                    Action::Create {
                        id,
                        kind: Kind::Station,
                    }
                } else {
                    Action::Set {
                        id,
                        field: Field::StationLabel,
                        value: Value::Text(format!("s{c}")),
                    }
                },
            })
            .collect()
    }

    #[test]
    fn a_transaction_is_named_by_its_first_clock_and_counts_its_ops() {
        let b = TxnBatch::from_ops(&ops(5, &[10, 11, 12]), "draw-line", "map").unwrap();
        assert_eq!((b.meta.actor, b.meta.txn, b.meta.n_ops), (5, 10, 3));
        assert!(b.rows.iter().all(|r| r.txn == 10));
        assert_eq!(
            (b.meta.label.as_str(), b.meta.scope.as_str()),
            ("draw-line", "map")
        );
        assert!(TxnBatch::from_ops(&[], "", "").is_err());
        let mut mixed = ops(5, &[1, 2]);
        mixed[1].stamp.actor = ActorId(6);
        assert!(TxnBatch::from_ops(&mixed, "", "").is_err(), "one actor");
        let s = TxnBatch::singleton(&ops(9, &[4])[0]);
        assert_eq!(
            (s.meta.txn, s.meta.n_ops, s.meta.label.as_str()),
            (4, 1, "")
        );
    }

    #[test]
    fn undo_and_redo_chains() {
        let t = |actor, txn, undoes| TxnMeta {
            actor,
            txn,
            label: String::new(),
            detail: String::new(),
            scope: String::new(),
            grp: None,
            undoes,
            n_ops: 1,
            recorded_at: None,
        };
        let a = t(1, 1, None);
        let undo = t(1, 5, Some((1, 1)));
        let redo = t(1, 9, Some((1, 5)));
        assert!(effective(std::slice::from_ref(&a), (1, 1)));
        assert!(!effective(&[a.clone(), undo.clone()], (1, 1)), "undone");
        assert!(effective(&[a, undo, redo], (1, 1)), "redone");
    }
}
