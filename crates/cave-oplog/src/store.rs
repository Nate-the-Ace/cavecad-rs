use crate::error::OplogError;
use crate::row::OpRow;

/// A cache of the folded state of the log up to row `up_to`: the ops of `Document::snapshot()` as a JSON array.
/// It can always be dropped and rebuilt from the rows; only [`OpStore::prune`] makes it the only copy.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Snapshot {
    /// Rows with `n <= up_to` are folded into `payload`.
    pub up_to: u64,
    /// JSON array of ops.
    pub payload: String,
}

/// Where one cave's operations live. All methods are async because browser storage is. Rows are numbered
/// `1, 2, 3, ...` in the order they were added; a repeat of an op already held (same actor, clock, kind,
/// target and field) is ignored, so appending is safe to retry and to do from two directions.
#[allow(async_fn_in_trait)]
pub trait OpStore {
    /// Adds rows. Returns how many were new.
    async fn append(&self, rows: &[OpRow]) -> Result<u64, OplogError>;
    /// Rows with `n > after`, oldest first.
    async fn read_ops(&self, after: u64) -> Result<Vec<(u64, OpRow)>, OplogError>;
    /// Rows acting on one object (its stable id as text), oldest first. Optionally only one field.
    async fn ops_for_target(
        &self,
        target_id: &str,
        field: Option<&str>,
    ) -> Result<Vec<(u64, OpRow)>, OplogError>;
    /// The snapshot, if the log has been compacted.
    async fn snapshot(&self) -> Result<Option<Snapshot>, OplogError>;
    /// The highest row number ever used (a compacted row still counts).
    async fn head(&self) -> Result<u64, OplogError>;
    /// Keeps `snapshot` as the cache (rows stay). Its `up_to` must be greater than the one already kept.
    async fn put_snapshot(&self, snapshot: &Snapshot) -> Result<(), OplogError>;
    /// Forgets the snapshot cache. Nothing is lost while the rows it folded are still there.
    async fn drop_snapshot(&self) -> Result<(), OplogError>;
    /// Deletes rows with `n <= up_to`, which must be covered by the snapshot kept: afterwards the snapshot is
    /// the only record of them (superseded values are gone for good). Together with nothing else, or not at all.
    async fn prune(&self, up_to: u64) -> Result<(), OplogError>;
}
