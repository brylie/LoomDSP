//! Lines on stderr.

use kudelma_patch::data::name::visible;
use std::fmt::Display;

/// Writes one line. It may name things from a file, so no character in it is
/// hidden: one could command the terminal.
pub(crate) fn line(text: &dyn Display) {
    let line = format!("kudelma-app: {}", visible(&text.to_string()));
    #[cfg(test)]
    fake::LINES.with_borrow_mut(|lines| lines.push(line.clone()));
    eprintln!("{line}");
}

#[cfg(test)]
pub(crate) mod fake;
