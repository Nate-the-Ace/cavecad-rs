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

/// Every op the log holds: the snapshot's, then the rows after it.
pub async fn ops_of<S: OpStore>(store: &S) -> Result<Vec<Op>, OplogError> {
    let mut ops = match store.snapshot().await? {
        Some(s) => snapshot_ops(&s)?,
        None => Vec::new(),
    };
    for (_, row) in store.read_ops(0).await? {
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

/// Folds every row now in the log into the snapshot and drops them. The cave reads the same after;
/// values that were already replaced are gone. Does nothing on an empty log.
pub async fn compact<S: OpStore>(store: &S) -> Result<(), OplogError> {
    // read the head first: a row added meanwhile has a higher number, so it is kept
    let up_to = store.head().await?;
    let doc = load_rows_up_to(store, up_to).await?;
    if store.snapshot().await?.is_some_and(|s| s.up_to >= up_to) || up_to == 0 {
        return Ok(());
    }
    let payload = crate::ops_to_json(&doc.snapshot());
    store.compact(&Snapshot { up_to, payload }).await
}

async fn load_rows_up_to<S: OpStore>(store: &S, up_to: u64) -> Result<Document, OplogError> {
    let mut doc = Document::new(ActorId(0));
    if let Some(s) = store.snapshot().await? {
        for op in snapshot_ops(&s)? {
            doc.apply(&op)
                .map_err(|e| OplogError::Apply(format!("{e:?}")))?;
        }
    }
    for (n, row) in store.read_ops(0).await? {
        if n <= up_to {
            doc.apply(&decode(&row)?)
                .map_err(|e| OplogError::Apply(format!("{e:?}")))?;
        }
    }
    Ok(doc)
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
        block_on(compact(&s)).unwrap();
        assert!(block_on(s.read_ops(0)).unwrap().is_empty());
        assert_eq!(block_on(s.head()).unwrap(), 3);
        assert_eq!(block_on(load_document(&s, ActorId(2))).unwrap(), d);
        // the superseded "A1" is gone from the snapshot, the state is not
        assert_eq!(block_on(ops_of(&s)).unwrap().len(), 2);
    }
}
