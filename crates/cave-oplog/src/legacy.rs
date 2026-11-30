use crate::error::OplogError;
use cave_doc::Op;

/// The old `cave.json` (the ops array `sync_snapshot()` gives) as ops.
pub fn ops_from_json(text: &str) -> Result<Vec<Op>, OplogError> {
    serde_json::from_str(text).map_err(|e| OplogError::Decode(e.to_string()))
}

/// Ops as the old `cave.json` text, so a cave can go back to the old form and to rooms.
pub fn ops_to_json(ops: &[Op]) -> String {
    serde_json::to_string(ops).expect("ops are always serializable")
}
