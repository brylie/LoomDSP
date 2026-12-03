//! The lines that a test wrote.

use std::cell::RefCell;

thread_local! {
    /// Each line, oldest first.
    pub(super) static LINES: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
}

/// Takes the lines that this thread wrote.
pub(crate) fn take() -> Vec<String> {
    LINES.take()
}
