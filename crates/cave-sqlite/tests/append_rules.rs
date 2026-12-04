//! What appending to the log must never do, checked on both stores (the in-memory one the browser uses and the SQLite
//! file): leave a transaction waiting for ever, grow by one refused row per save, keep transaction rows that hold
//! nothing, lose the whole cave to one op that cannot be applied, or pile up a checkpoint per save.

use cave_doc::{Action, ActorId, Document, Field, Kind, MAX_COUNTER, Op, Stamp, Value};
use cave_id::{Id, IdSource, SeqIds};
use cave_oplog::{
    AppendCtx, CHECKPOINT_EVERY, MemoryOpStore, OpStore, TxnBatch, encode, init_store, load_report,
    seal, settle_n_ops, verify,
};
use cave_sqlite::CaveFile;
use pollster::block_on;

fn ctx() -> AppendCtx {
    AppendCtx {
        recorded_at: Some(1_700_000_000_000),
    }
}

/// A station made and named (one edit of two ops), then renamed (a second edit): three ops by one editor.
fn three_ops() -> (Document, Vec<Op>) {
    let mut d = Document::new(ActorId(7));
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

/// Runs `check` on an empty log of each kind.
fn on_both(check: impl Fn(&str, &dyn Fn(&TxnBatch) -> cave_oplog::AppendReport, &dyn Probe)) {
    let m = MemoryOpStore::new();
    block_on(init_store(&m, "c", "n", "g")).unwrap();
    check(
        "memory",
        &|b| block_on(m.append_txn(b, &ctx())).unwrap(),
        &m,
    );
    let f = CaveFile::memory("c").unwrap();
    block_on(init_store(&f, "c", "n", "g")).unwrap();
    check(
        "sqlite",
        &|b| block_on(f.append_txn(b, &ctx())).unwrap(),
        &f,
    );
}

/// What the checks read back, the same from either store.
trait Probe {
    fn txns(&self) -> Vec<(u64, u32)>;
    fn quarantined(&self) -> usize;
    fn rows(&self) -> usize;
    fn loaded(&self) -> (Document, cave_oplog::LoadReport);
    fn checkpoints(&self) -> Vec<u64>;
    fn seal_now(&self);
    fn verifies(&self) -> bool;
}

impl<S: OpStore> Probe for S {
    fn txns(&self) -> Vec<(u64, u32)> {
        block_on(OpStore::txns(self))
            .unwrap()
            .iter()
            .map(|t| (t.txn, t.n_ops))
            .collect()
    }
    fn quarantined(&self) -> usize {
        block_on(self.quarantine()).unwrap().len()
    }
    fn rows(&self) -> usize {
        block_on(self.read_ops(0)).unwrap().len()
    }
    fn loaded(&self) -> (Document, cave_oplog::LoadReport) {
        block_on(load_report(self, ActorId(2))).unwrap()
    }
    fn checkpoints(&self) -> Vec<u64> {
        block_on(OpStore::checkpoints(self))
            .unwrap()
            .iter()
            .map(|c| c.op_count)
            .collect()
    }
    fn seal_now(&self) {
        block_on(seal(self, &ctx())).unwrap();
    }
    fn verifies(&self) -> bool {
        block_on(verify(self)).unwrap().ok()
    }
}

#[test]
fn an_op_that_came_alone_first_does_not_hold_its_transaction_back() {
    on_both(|which, append, log| {
        let (authored, ops) = three_ops();
        // the middle op arrives by itself (as from a room, which sends no grouping), then the whole transaction does
        append(&TxnBatch::singleton(&ops[1]));
        let r = append(&TxnBatch::from_ops(&ops, "draw", "map").unwrap());
        assert_eq!((r.added, r.duplicates), (2, 1), "{which}");
        let (doc, report) = log.loaded();
        assert!(
            report.incomplete.is_empty(),
            "{which}: nothing waits: {report:?}"
        );
        assert_eq!(doc, authored, "{which}: every op is applied");
        assert_eq!(
            log.txns(),
            vec![(1, 2), (2, 1)],
            "{which}: the transaction counts what it holds here"
        );
        // offered again, nothing changes
        append(&TxnBatch::from_ops(&ops, "draw", "map").unwrap());
        assert_eq!(log.txns(), vec![(1, 2), (2, 1)], "{which}");
        assert_eq!(log.loaded().0, authored, "{which}");
    });
}

#[test]
fn a_transaction_delivered_in_parts_still_waits_for_the_rest() {
    on_both(|which, append, log| {
        let (authored, ops) = three_ops();
        let whole = TxnBatch::from_ops(&ops, "draw", "map").unwrap();
        let mut first = whole.clone();
        first.rows.truncate(2);
        append(&first);
        let (_, report) = log.loaded();
        assert_eq!(report.incomplete, vec![(7, 1)], "{which}: held until whole");
        // an op of it arriving alone does not release it either
        append(&TxnBatch::singleton(&ops[0]));
        assert_eq!(log.loaded().1.incomplete, vec![(7, 1)], "{which}");
        let mut rest = whole.clone();
        rest.rows.drain(..2);
        append(&rest);
        let (doc, report) = log.loaded();
        assert!(report.incomplete.is_empty(), "{which}");
        assert_eq!(doc, authored, "{which}");
    });
}

#[test]
fn an_op_already_in_its_transaction_offered_alone_leaves_no_empty_transaction() {
    on_both(|which, append, log| {
        let (_, ops) = three_ops();
        append(&TxnBatch::from_ops(&ops, "draw", "map").unwrap());
        // what journaling a merged or room op again does: each op offered as its own transaction
        for op in &ops {
            append(&TxnBatch::singleton(op));
        }
        assert_eq!(
            log.txns(),
            vec![(1, 3)],
            "{which}: one transaction, three ops"
        );
        assert_eq!(log.rows(), 3, "{which}");
    });
}

#[test]
fn a_refused_row_is_kept_once_however_often_it_is_offered() {
    on_both(|which, append, log| {
        let (_, ops) = three_ops();
        let good = TxnBatch::from_ops(&ops, "draw", "map").unwrap();
        append(&good);
        // the same stamp with other content (a clash), and a row whose hash does not match its content
        let mut clash = good.clone();
        clash.rows[2] = {
            let mut other = ops[2].clone();
            other.action = Action::Set {
                id: match &ops[2].action {
                    Action::Set { id, .. } => *id,
                    _ => unreachable!(),
                },
                field: Field::StationLabel,
                value: Value::Text("B9".into()),
            };
            let mut row = encode(&other);
            row.txn = good.meta.txn;
            row
        };
        let mut damaged = TxnBatch::singleton(&Op {
            stamp: Stamp {
                counter: 50,
                actor: ActorId(7),
            },
            action: ops[2].action.clone(),
        });
        damaged.rows[0].payload = damaged.rows[0].payload.replace("A2", "A9");
        for round in 1..=4 {
            let r = append(&clash);
            assert_eq!(r.quarantined, 1, "{which} round {round}");
            let r = append(&damaged);
            assert_eq!(r.quarantined, 1, "{which} round {round}");
            assert_eq!(
                log.quarantined(),
                2,
                "{which} round {round}: each kept once"
            );
        }
        assert_eq!(log.rows(), 3, "{which}");
        // a transaction whose op was refused does not wait for it for ever
        assert!(log.loaded().1.incomplete.is_empty(), "{which}");
    });
}

#[test]
fn a_damaged_row_already_held_is_a_repeat_not_a_new_refusal() {
    // the file holds a row whose content was damaged on disk; every save merges the stored copy back in
    let (_, ops) = three_ops();
    let s = MemoryOpStore::new();
    block_on(init_store(&s, "c", "n", "g")).unwrap();
    block_on(s.append_txn(&TxnBatch::from_ops(&ops, "", "map").unwrap(), &ctx())).unwrap();
    let image = s.to_image().replace("A2", "A9");
    let open = MemoryOpStore::from_image(&image).unwrap();
    for _ in 0..3 {
        let theirs = MemoryOpStore::from_image(&image).unwrap();
        let rows: Vec<_> = block_on(theirs.read_ops(0))
            .unwrap()
            .into_iter()
            .map(|(_, r)| r)
            .collect();
        let meta = block_on(OpStore::txns(&theirs)).unwrap()[0].clone();
        let r = block_on(open.append_txn(&TxnBatch { meta, rows }, &ctx())).unwrap();
        assert_eq!((r.duplicates, r.quarantined), (3, 0));
    }
    assert!(block_on(open.quarantine()).unwrap().is_empty());
    assert!(
        !block_on(verify(&open)).unwrap().ok(),
        "the file check still names the damaged row"
    );
}

#[test]
fn one_op_that_cannot_be_applied_is_left_out_and_the_cave_still_opens() {
    on_both(|which, append, log| {
        let (authored, ops) = three_ops();
        append(&TxnBatch::from_ops(&ops, "draw", "map").unwrap());
        let station: Id = match &ops[0].action {
            Action::Create { id, .. } => *id,
            _ => unreachable!(),
        };
        // the station's id claimed by another kind of thing, and a stamp no editor makes
        append(&TxnBatch::singleton(&Op {
            stamp: Stamp {
                counter: 9,
                actor: ActorId(8),
            },
            action: Action::Create {
                id: station,
                kind: Kind::Trip,
            },
        }));
        append(&TxnBatch::singleton(&Op {
            stamp: Stamp {
                counter: MAX_COUNTER + 1,
                actor: ActorId(8),
            },
            action: Action::Set {
                id: station,
                field: Field::StationLabel,
                value: Value::Text("forged".into()),
            },
        }));
        let (doc, report) = log.loaded();
        assert_eq!(
            doc, authored,
            "{which}: the rest of the cave is as authored"
        );
        assert_eq!(report.rejected.len(), 2, "{which}: {report:?}");
        assert!(
            report
                .warnings
                .iter()
                .any(|w| w.contains("could not be used")),
            "{which}: the person is told"
        );
        // and whoever opened it can still edit: the clock was not pushed to its end
        let mut doc = doc;
        let e = doc
            .edit(vec![Action::Set {
                id: station,
                field: Field::StationLabel,
                value: Value::Text("A3".into()),
            }])
            .unwrap();
        assert!(e.ops[0].stamp.counter < 100, "{which}");
    });
}

#[test]
fn the_checkpoint_at_the_end_moves_and_a_mark_is_kept_every_thousand_ops() {
    on_both(|which, append, log| {
        let mut d = Document::new(ActorId(3));
        let mut ids = SeqIds::new(9);
        let mut saves = 0;
        // a cave saved after every edit, well past two fixed marks
        while (log.rows() as u64) < 2 * CHECKPOINT_EVERY + 40 {
            let id = ids.next_id();
            let step = if saves % 2 == 0 { 1 } else { 30 };
            let mut actions = vec![Action::Create {
                id,
                kind: Kind::Station,
            }];
            for k in 0..step {
                actions.push(Action::Set {
                    id,
                    field: Field::StationLabel,
                    value: Value::Text(format!("s{k}")),
                });
            }
            d.edit(actions).unwrap();
            append(&TxnBatch::from_ops(&d.take_outbox(), "", "map").unwrap());
            log.seal_now();
            saves += 1;
        }
        let marks = log.checkpoints();
        assert!(saves > 100, "{which}: {saves} saves");
        assert_eq!(
            marks.len(),
            3,
            "{which}: two fixed marks and the end, not one per save: {marks:?}"
        );
        assert!(
            marks[0] >= CHECKPOINT_EVERY && marks[1] - marks[0] >= CHECKPOINT_EVERY,
            "{which}: {marks:?}"
        );
        assert_eq!(
            *marks.last().unwrap(),
            log.rows() as u64,
            "{which}: the last covers the whole log"
        );
        assert!(log.verifies(), "{which}");
    });
}

#[test]
fn the_rule_for_how_many_ops_a_transaction_says_it_has() {
    assert_eq!(
        settle_n_ops(None, 1, 1, 0),
        None,
        "nothing held under it: no row"
    );
    assert_eq!(settle_n_ops(None, 3, 3, 3), Some(3));
    assert_eq!(
        settle_n_ops(None, 3, 3, 2),
        Some(2),
        "whole, one op held elsewhere"
    );
    assert_eq!(
        settle_n_ops(None, 5, 2, 2),
        Some(5),
        "a part: the rest is awaited"
    );
    assert_eq!(
        settle_n_ops(Some(5), 1, 1, 3),
        Some(5),
        "one op alone excuses nothing"
    );
    assert_eq!(
        settle_n_ops(Some(5), 5, 5, 4),
        Some(4),
        "the whole again: one will never come"
    );
    assert_eq!(
        settle_n_ops(Some(3), 5, 2, 3),
        Some(5),
        "a part only raises it"
    );
}
