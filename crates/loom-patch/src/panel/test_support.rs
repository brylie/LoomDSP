//! Counts the work on a panel that is arranged, for the tests that bound it.

use std::cell::Cell;
use std::thread::LocalKey;

thread_local! {
    static PLACED: Cell<usize> = const { Cell::new(0) };
    static ARRANGINGS: Cell<usize> = const { Cell::new(0) };
}

/// What a piece of work did on this thread.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Work {
    /// How often it placed a panel's widgets.
    pub placed: usize,
    /// How often it read a panel and its items, to change it.
    pub arrangings: usize,
}

/// Runs `run`, and says what it did.
pub fn work<T>(run: impl FnOnce() -> T) -> (T, Work) {
    let before = (PLACED.get(), ARRANGINGS.get());
    let result = run();
    let work = Work {
        placed: PLACED.get() - before.0,
        arrangings: ARRANGINGS.get() - before.1,
    };
    (result, work)
}

/// Counts one more in `counter`.
fn count(counter: &'static LocalKey<Cell<usize>>) {
    counter.set(counter.get() + 1);
}

/// Counts that a panel's widgets are placed.
pub(crate) fn place() {
    count(&PLACED);
}

/// Counts that a panel and its items are read.
pub(crate) fn arranging() {
    count(&ARRANGINGS);
}
