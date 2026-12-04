use crate::error::OplogError;
use crate::row::OpRow;
use crate::txn::{
    ActorRow, AppendCtx, AppendReport, Checkpoint, QuarantineRow, TxnBatch, TxnMeta, UserRow,
};

/// A cache of the folded state of the log up to row `up_to`: the ops of `Document::snapshot()` as a JSON array.
/// It can always be dropped and rebuilt from the rows; only [`OpStore::prune`] makes it the only copy.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Snapshot {
    /// Rows with `n <= up_to` are folded into `payload`.
    pub up_to: u64,
    /// JSON array of ops.
    pub payload: String,
    /// How many ops were pruned away so far (their effect is in the payload; the rows are gone).
    pub pruned_count: u64,
    /// The sum of the hashes of the pruned ops, so checkpoints stay checkable after a prune.
    pub pruned_set_hash: [u8; 32],
}

/// Where one cave's operations live. All methods are async because browser storage is. Rows are numbered
/// `1, 2, 3, ...` in the order they reached this copy (never an identity); a repeat of an op already held (same op
/// hash) is ignored, so appending is safe to retry and to do from two directions.
#[allow(async_fn_in_trait)]
pub trait OpStore {
    /// Adds a transaction (its `txns` row and all its ops) as one step: all or nothing. A repeat of a held op counts as a
    /// duplicate; a different op under a held stamp goes to quarantine and is not stored.
    async fn append_txn(
        &self,
        batch: &TxnBatch,
        ctx: &AppendCtx,
    ) -> Result<AppendReport, OplogError>;
    /// Rows with `n > after`, oldest first.
    async fn read_ops(&self, after: u64) -> Result<Vec<(u64, OpRow)>, OplogError>;
    /// Rows acting on one object (its stable id as text), oldest first. Optionally only one field.
    async fn ops_for_target(
        &self,
        target_id: &str,
        field: Option<&str>,
    ) -> Result<Vec<(u64, OpRow)>, OplogError>;
    /// Every transaction's description.
    async fn txns(&self) -> Result<Vec<TxnMeta>, OplogError>;
    /// The highest row number ever used (a pruned row still counts).
    async fn head(&self) -> Result<u64, OplogError>;
    /// A `meta` value.
    async fn meta(&self, key: &str) -> Result<Option<String>, OplogError>;
    /// Sets a `meta` value.
    async fn set_meta(&self, key: &str, value: &str) -> Result<(), OplogError>;
    /// Adds or updates an actor (the later `seen_at` wins its name and device; `first_seen` keeps the earlier).
    async fn put_actor(&self, actor: &ActorRow) -> Result<(), OplogError>;
    /// Every actor.
    async fn actors(&self) -> Result<Vec<ActorRow>, OplogError>;
    /// Adds or updates a person. A guest's `guest_name` is never cleared.
    async fn put_user(&self, user: &UserRow) -> Result<(), OplogError>;
    /// Every person.
    async fn users(&self) -> Result<Vec<UserRow>, OplogError>;
    /// Every checkpoint, oldest first.
    async fn checkpoints(&self) -> Result<Vec<Checkpoint>, OplogError>;
    /// Adds a checkpoint.
    async fn put_checkpoint(&self, c: &Checkpoint) -> Result<(), OplogError>;
    /// Removes the checkpoint at `up_to_n` (the mark at the end of the log moves forward with each save; see `seal`).
    async fn drop_checkpoint(&self, up_to_n: u64) -> Result<(), OplogError>;
    /// What was refused.
    async fn quarantine(&self) -> Result<Vec<QuarantineRow>, OplogError>;
    /// The snapshot cache, if any.
    async fn snapshot(&self) -> Result<Option<Snapshot>, OplogError>;
    /// Keeps `snapshot` as the cache (rows stay). Its `up_to` must be greater than the one already kept.
    async fn put_snapshot(&self, snapshot: &Snapshot) -> Result<(), OplogError>;
    /// Forgets the snapshot cache. Refused after a prune, when the snapshot is the only record.
    async fn drop_snapshot(&self) -> Result<(), OplogError>;
    /// Deletes rows with `n <= up_to`, which the snapshot kept must cover, recording how many and their hash sum in the
    /// snapshot (`removed_count`, `removed_hash`). The only way rows ever leave the log.
    async fn prune(
        &self,
        up_to: u64,
        removed_count: u64,
        removed_hash: [u8; 32],
    ) -> Result<(), OplogError>;
}
