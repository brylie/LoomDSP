//! Data that a patch file holds itself: curves, patterns, and
//! notes (`docs/design/module-data.md`, In the patch file).
//!
//! Reading keeps no more than the limits of a kind, however long the text is,
//! and counts what it left out.

use loom_core::{Cut, SlotData};
use std::sync::Arc;

mod read;
mod write;

/// Longest name in a chord or of a marker, in bytes. An entry with a longer one
/// is kept as text.
pub const MAX_NAME: usize = 256;

/// Data of a known kind that is written in the patch file.
#[derive(Debug, Clone)]
pub struct Inline {
    /// The value, shared with every copy of the module.
    pub value: SlotData,
    /// What was past the limits of its kind when it was read. Not written.
    pub cut: Cut,
    /// Whether the slot is written with the patch. Not written itself.
    pub saved: bool,
    /// The entry as the patch had it, for a module that gets it back as it
    /// was. No part of what the entry says, so it is not compared.
    pub text: Option<Arc<str>>,
}

/// Two entries are equal when they hold the same value.
impl PartialEq for Inline {
    fn eq(&self, other: &Self) -> bool {
        (&self.value, self.saved) == (&other.value, other.saved)
    }
}

impl Inline {
    /// The entry that `text` is, when it is of a kind that is written inline.
    pub(super) fn read(text: &str) -> Option<Self> {
        let (value, cut) = super::parse::<read::Written>(text)?.value();
        Some(Self {
            value,
            cut,
            saved: true,
            text: None,
        })
    }

    /// The entry as the patch writes it: the text it was read from, if it still
    /// has it.
    pub(super) fn written(&self) -> String {
        match &self.text {
            Some(text) => text.to_string(),
            None => write::text_of(&self.value),
        }
    }
}

/// Whether `text` can be put in a patch file that does not turn on any other
/// syntax.
pub(super) fn is_plain(text: &str) -> bool {
    ron::from_str::<read::Written>(text).is_ok()
}

#[cfg(test)]
mod tests;
