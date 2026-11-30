use crate::error::OplogError;
use crate::row::OpRow;
use crate::store::{OpStore, Snapshot};
use std::collections::BTreeMap;
use std::sync::Mutex;

type Key = (u64, u64, &'static str, String, String);

#[derive(Default)]
struct Inner {
    rows: BTreeMap<u64, OpRow>,
    seen: std::collections::BTreeSet<Key>,
    head: u64,
    snapshot: Option<Snapshot>,
}

/// A log held in memory: for tests and as the scratch store.
#[derive(Default)]
pub struct MemoryOpStore {
    inner: Mutex<Inner>,
}

impl MemoryOpStore {
    /// An empty log.
    pub fn new() -> Self {
        Self::default()
    }
}

fn key(r: &OpRow) -> Key {
    (
        r.actor,
        r.clock,
        r.kind.as_str(),
        r.target_id.clone(),
        r.field.clone(),
    )
}

impl OpStore for MemoryOpStore {
    async fn append(&self, rows: &[OpRow]) -> Result<u64, OplogError> {
        let mut i = self.inner.lock().expect("log lock");
        let mut added = 0;
        for r in rows {
            if i.seen.insert(key(r)) {
                i.head += 1;
                let n = i.head;
                i.rows.insert(n, r.clone());
                added += 1;
            }
        }
        Ok(added)
    }

    async fn read_ops(&self, after: u64) -> Result<Vec<(u64, OpRow)>, OplogError> {
        let i = self.inner.lock().expect("log lock");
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
        let i = self.inner.lock().expect("log lock");
        Ok(i.rows
            .iter()
            .filter(|(_, r)| r.target_id == target_id && field.is_none_or(|f| r.field == f))
            .map(|(n, r)| (*n, r.clone()))
            .collect())
    }

    async fn snapshot(&self) -> Result<Option<Snapshot>, OplogError> {
        Ok(self.inner.lock().expect("log lock").snapshot.clone())
    }

    async fn head(&self) -> Result<u64, OplogError> {
        Ok(self.inner.lock().expect("log lock").head)
    }

    async fn compact(&self, snapshot: &Snapshot) -> Result<(), OplogError> {
        let mut i = self.inner.lock().expect("log lock");
        if let Some(have) = &i.snapshot
            && snapshot.up_to <= have.up_to
        {
            return Err(OplogError::SnapshotBackwards {
                have: have.up_to,
                offered: snapshot.up_to,
            });
        }
        let keep = i.rows.split_off(&snapshot.up_to.saturating_add(1));
        // like the SQL table, a folded row is forgotten: a late repeat of it is stored again, which changes
        // nothing (an older stamp never beats what the snapshot holds)
        i.rows = keep;
        i.seen = i.rows.values().map(key).collect();
        i.head = i.head.max(snapshot.up_to);
        i.snapshot = Some(snapshot.clone());
        Ok(())
    }
}
