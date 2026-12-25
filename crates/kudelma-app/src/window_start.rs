//! How the app's window starts, apart from the window itself, so that a
//! test can read it.

use crate::{Message, WINDOW};
use kudelma_ui::shell::Options;

/// The app's ID on a Linux desktop: the name of its menu entry,
/// `packaging/linux/io.github.brylie.kudelma.desktop`, and of its icon.
/// `scripts/tests/test_linux_install.py` holds them equal.
const APP_ID: &str = "io.github.brylie.kudelma";

/// How the app's window starts. `measure_tree` (`--measure-tree`) builds the
/// accessibility tree as if a screen reader listened.
pub fn options(measure_tree: bool) -> Options<Message> {
    Options {
        size: WINDOW,
        app_id: Some(APP_ID),
        // The window is open: the watchers start on the first turn.
        first: vec![Message::StartWatching],
        reader: measure_tree,
    }
}

#[cfg(test)]
mod tests;
