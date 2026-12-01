use crate::error::OplogError;
use crate::row::{decode, encode};
use crate::store::{OpStore, Snapshot};
use cave_doc::{ActorId, Document, Op};

/// Adds ops to the log. Returns how many were new (a repeat is ignored).
pub async fn append_ops<S: OpStore>(store: &S, ops: &[Op]) -> Result<u64, OplogError> {
    let rows: Vec<_> = ops.iter().map(encode).collect();
    store.append(&rows).await
}

/// Writes a whole document as ops (what loading an existing cave into the log does). Safe to repeat.
pub async fn save_document<S: OpStore>(store: &S, doc: &Document) -> Result<u64, OplogError> {
    append_ops(store, &doc.snapshot()).await
}

fn snapshot_ops(s: &Snapshot) -> Result<Vec<Op>, OplogError> {
    serde_json::from_str(&s.payload).map_err(|e| OplogError::Decode(format!("snapshot: {e}")))
}

/// Every op the log holds: the snapshot's, then the rows after it (the rows it folded are not repeated).
pub async fn ops_of<S: OpStore>(store: &S) -> Result<Vec<Op>, OplogError> {
    let (mut ops, after) = match store.snapshot().await? {
        Some(s) => (snapshot_ops(&s)?, s.up_to),
        None => (Vec::new(), 0),
    };
    for (_, row) in store.read_ops(after).await? {
        ops.push(decode(&row)?);
    }
    Ok(ops)
}

/// Replays the log into a document edited by `actor`. Order does not matter, only the stamps.
pub async fn load_document<S: OpStore>(store: &S, actor: ActorId) -> Result<Document, OplogError> {
    let mut doc = Document::new(actor);
    for op in ops_of(store).await? {
        doc.apply(&op)
            .map_err(|e| OplogError::Apply(format!("{e:?}")))?;
    }
    Ok(doc)
}

/// Brings the snapshot cache up to the end of the log, so the next load replays little. The rows stay: the log
/// is untouched and the cache can be dropped. Does nothing when it is already current.
pub async fn update_snapshot<S: OpStore>(store: &S) -> Result<(), OplogError> {
    // read the head first: a row added meanwhile has a higher number and is replayed after the snapshot
    let up_to = store.head().await?;
    if up_to == 0 || store.snapshot().await?.is_some_and(|s| s.up_to >= up_to) {
        return Ok(());
    }
    let mut doc = Document::new(ActorId(0));
    let after = match store.snapshot().await? {
        Some(s) => {
            for op in snapshot_ops(&s)? {
                doc.apply(&op)
                    .map_err(|e| OplogError::Apply(format!("{e:?}")))?;
            }
            s.up_to
        }
        None => 0,
    };
    for (n, row) in store.read_ops(after).await? {
        if n <= up_to {
            doc.apply(&decode(&row)?)
                .map_err(|e| OplogError::Apply(format!("{e:?}")))?;
        }
    }
    let payload = crate::ops_to_json(&doc.snapshot());
    store.put_snapshot(&Snapshot { up_to, payload }).await
}

/// Forgets the snapshot cache (the log still rebuilds the cave). Refused once the log has been pruned.
pub async fn drop_snapshot<S: OpStore>(store: &S) -> Result<(), OplogError> {
    store.drop_snapshot().await
}

/// Makes the snapshot current and deletes the rows it folded. The cave reads the same after, but replaced
/// values and the history of how it got there are gone, and the snapshot is no longer a cache. Opt-in.
pub async fn prune<S: OpStore>(store: &S) -> Result<(), OplogError> {
    update_snapshot(store).await?;
    match store.snapshot().await? {
        Some(s) => store.prune(s.up_to).await,
        None => Ok(()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::MemoryOpStore;
    use cave_doc::{Action, Field, Kind, Value};
    use cave_id::{IdSource, SeqIds};
    use pollster::block_on;

    #[test]
    fn memory_log_replays_compacts_and_ignores_repeats() {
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
        let s = MemoryOpStore::new();
        let ops = d.take_outbox();
        assert_eq!(block_on(append_ops(&s, &ops)).unwrap(), 3);
        assert_eq!(block_on(append_ops(&s, &ops)).unwrap(), 0);
        assert_eq!(block_on(load_document(&s, ActorId(2))).unwrap(), d);
        block_on(update_snapshot(&s)).unwrap();
        assert_eq!(
            block_on(s.read_ops(0)).unwrap().len(),
            3,
            "the log is untouched"
        );
        block_on(drop_snapshot(&s)).unwrap();
        assert_eq!(block_on(load_document(&s, ActorId(2))).unwrap(), d);
        block_on(prune(&s)).unwrap();
        assert!(block_on(s.read_ops(0)).unwrap().is_empty());
        assert!(
            block_on(drop_snapshot(&s)).is_err(),
            "pruned: the snapshot is the record"
        );
        assert_eq!(block_on(s.head()).unwrap(), 3);
        assert_eq!(block_on(load_document(&s, ActorId(2))).unwrap(), d);
        // the superseded "A1" is gone from the snapshot, the state is not
        assert_eq!(block_on(ops_of(&s)).unwrap().len(), 2);
    }
}
