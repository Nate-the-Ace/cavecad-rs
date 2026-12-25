//! The cave void for a program that is not a browser (the desktop app): the same doors the page's worker uses, with the
//! work shared out among the processor's cores. The engine is one per thread here as everywhere (its open cave, its
//! depth files, its builds are thread-local), so call all of these from ONE thread, kept for it.

pub use cave_void::crew::Crew;

/// How far a build has got.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Progress {
    /// Chunks built.
    pub done: usize,
    /// Chunks to build (0 until every clip is fused).
    pub total: usize,
    /// Patches finished: there is something new to draw when this changes.
    pub drawn: usize,
    /// Nothing is left to do.
    pub finished: bool,
}

/// A passage to draw: three numbers a vertex, three vertices a triangle.
#[derive(Clone, Debug, Default)]
pub struct Passage {
    /// Positions, normals and colours.
    pub buffers: [Vec<f32>; 3],
    /// How many unmeasured stations were given an inferred section.
    pub filled: usize,
    /// Notes about the passage, a JSON list.
    pub notes: String,
}

/// Opens the cave these ops make (the page's `syncSnapshot`).
pub fn open(ops: &str) -> Result<(), String> {
    match crate::sync_load(ops).as_str() {
        "ok" => Ok(()),
        e => Err(e.trim_start_matches("error: ").to_string()),
    }
}

/// Takes a clip's depth file; says why when it cannot be read.
pub fn depth_load(key: &str, bytes: &[u8], clip_sha: &str) -> Result<(), String> {
    let said = crate::depth::depth_load(key, bytes, clip_sha);
    match said.strip_prefix("error: ") {
        Some(e) => Err(e.to_string()),
        None => Ok(()),
    }
}

/// Forgets a clip's depth file.
pub fn depth_drop(key: &str) {
    crate::depth::depth_drop(key);
}

/// Starts (or restarts) the `scope` build: see `void_begin`.
pub fn begin(scope: &str, adjusted: bool, filter: &str, cell: f64) {
    crate::void::void_begin(scope, adjusted, filter, cell);
}

/// Does up to `max` units of the `scope` build with `crew`.
pub fn step(scope: &str, max: usize, crew: &dyn Crew) -> Progress {
    let (done, total, drawn, finished) = crate::void::step_with(scope, max, crew);
    Progress {
        done,
        total,
        drawn,
        finished,
    }
}

/// Volume and shares of the finished part (JSON, as the page's worker gets it).
pub fn stats(scope: &str) -> String {
    crate::void::void_stats(scope)
}

/// The passage tube the `scope` build began with: what is drawn until patches are finished.
pub fn tube(scope: &str) -> Passage {
    crate::void::tube(scope)
}

/// What the finished patches of the `scope` build change: a byte per triangle of [`tube`] (1: a patch is drawn there
/// instead) and the patches' own positions, normals and colours, coloured by `mode`.
pub fn patches(scope: &str, mode: &str) -> (Vec<u8>, [Vec<f32>; 3]) {
    crate::void::patches(scope, mode)
}
