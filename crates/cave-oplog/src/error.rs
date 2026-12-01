/// Why a log could not be read or written.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum OplogError {
    /// The storage failed (disk, database, quota).
    Store(String),
    /// A row or a legacy file could not be understood.
    Decode(String),
    /// The file was written by a newer version than this one understands.
    NewerFormat {
        /// Version found in the file.
        found: u32,
        /// Newest version this build can read.
        supported: u32,
    },
    /// An op did not fit the document (wrong kind for an id, a value of the wrong type).
    Apply(String),
    /// The file may be read but not changed by this version (a newer version marked it so), or something else keeps it
    /// from being written. The text says why.
    ReadOnly(String),
    /// A snapshot would not move forward.
    SnapshotBackwards {
        /// The snapshot already kept.
        have: u64,
        /// The one offered.
        offered: u64,
    },
}

impl std::fmt::Display for OplogError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            OplogError::Store(e) => write!(f, "the cave file could not be read or written: {e}"),
            OplogError::Decode(e) => write!(f, "the cave file is damaged: {e}"),
            OplogError::NewerFormat { found, supported } => write!(
                f,
                "this cave was saved by a newer CaveCAD (file version {found}, this one reads up to {supported}); update the app to open it"
            ),
            OplogError::Apply(e) => write!(f, "the cave does not fit this version of CaveCAD: {e}"),
            OplogError::ReadOnly(why) => write!(f, "this cave is read-only here: {why}"),
            OplogError::SnapshotBackwards { have, offered } => {
                write!(
                    f,
                    "a snapshot up to {offered} is not newer than the one up to {have}"
                )
            }
        }
    }
}

impl std::error::Error for OplogError {}
