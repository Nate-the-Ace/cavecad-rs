//! Who does the work of a build. The core never starts a thread: a native program may hand it a [`Crew`] that spreads
//! jobs over the processor's cores; everything else works [`Alone`]. The result is the same to the last bit either way,
//! because jobs only read what is there already and their answers are put together in order.

use std::sync::OnceLock;

/// Runs independent jobs, on one core or several.
pub trait Crew {
    /// How many jobs run at the same time.
    fn hands(&self) -> usize;
    /// Runs `job(0)` to `job(count - 1)`, in any order, and returns when all are done.
    fn run(&self, count: usize, job: &(dyn Fn(usize) + Sync));
}

/// One job after another, on the caller's own thread.
pub struct Alone;

impl Crew for Alone {
    fn hands(&self) -> usize {
        1
    }
    fn run(&self, count: usize, job: &(dyn Fn(usize) + Sync)) {
        (0..count).for_each(job);
    }
}

/// What `f` gives for each of `0..count`, in order.
pub(crate) fn gather<T: Send + Sync>(
    crew: &dyn Crew,
    count: usize,
    f: impl Fn(usize) -> T + Sync,
) -> Vec<T> {
    let slots: Vec<OnceLock<T>> = (0..count).map(|_| OnceLock::new()).collect();
    crew.run(count, &|i| {
        let _ = slots[i].set(f(i));
    });
    slots
        .into_iter()
        .map(|s| s.into_inner().expect("a crew runs every job"))
        .collect()
}
