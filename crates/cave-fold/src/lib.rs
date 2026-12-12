//! Bringing one cave into another (a cave a phone started on its own, with another cave id): which stations tie the two
//! surveys, what the person will see before anything changes, and the edits of the bring-in itself. Pure: no file,
//! clock or entropy; the caller supplies both documents.
#![warn(missing_docs)]

mod actions;
mod kept;
mod preview;
mod rename;

pub use actions::{Choices, Tie, again_actions, bring_in_actions, fold_id};
pub use preview::{
    Clash, Counts, Loop, Placed, Preview, SHARED_IDS, preview, shared_ids, suggest_ties,
};
pub use rename::rename_label;
