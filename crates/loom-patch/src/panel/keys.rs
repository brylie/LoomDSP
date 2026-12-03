//! What holds a label or a frame while a patch is open (`docs/design/panels.md`,
//! Edit). A widget is held by its item's name. A label or a frame has no name
//! of its own, and its place in the list changes with the reading order, so
//! it has a key: a number that no other one ever has, also in a patch that is
//! opened later. The focus can stay on an id when another patch opens.

use super::DesignedPanel;
use std::sync::atomic::{AtomicU64, Ordering};

/// What holds one label or frame, or [`MarkKey::NONE`] for one just read.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub struct MarkKey(u64);

impl MarkKey {
    /// No key yet.
    pub const NONE: Self = Self(0);

    /// A key nothing else has. The counter never goes back, so what Undo
    /// takes back never gives a number twice.
    pub(crate) fn next() -> Self {
        static LAST: AtomicU64 = AtomicU64::new(0);
        Self(LAST.fetch_add(1, Ordering::Relaxed) + 1)
    }

    /// The number, for the id of what it stands for. Never 0 in an open
    /// patch.
    pub fn number(self) -> u64 {
        self.0
    }
}

impl DesignedPanel {
    /// True when a label or a frame has no key yet.
    pub(crate) fn lacks_keys(&self) -> bool {
        self.labels.iter().any(|l| l.key == MarkKey::NONE) || self.frames.iter().any(|f| f.key == MarkKey::NONE)
    }

    /// Gives a key to each label and frame that has none.
    pub(crate) fn give_keys(&mut self) {
        for key in self.keys_mut().filter(|key| **key == MarkKey::NONE) {
            *key = MarkKey::next();
        }
    }

    /// The panel as something new in a patch: what held its labels and
    /// frames elsewhere holds none of them here.
    pub(crate) fn unheld(&self) -> Self {
        let mut panel = self.clone();
        panel.keys_mut().for_each(|key| *key = MarkKey::NONE);
        panel
    }

    /// The key of every label, then of every frame.
    fn keys_mut(&mut self) -> impl Iterator<Item = &mut MarkKey> {
        let labels = self.labels.iter_mut().map(|l| &mut l.key);
        labels.chain(self.frames.iter_mut().map(|f| &mut f.key))
    }
}

#[cfg(test)]
mod tests;
