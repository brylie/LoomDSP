//! What holds a label or a frame while a patch is open (`docs/design/panels.md`,
//! Edit). A widget is held by its item's name. A label or a frame has no name
//! of its own, and its place in the list changes with the reading order, so
//! it has a key: a number that no other one of the open patch ever has.

use super::DesignedPanel;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

/// What holds one label or frame, or [`MarkKey::NONE`] for one just read.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub struct MarkKey(u64);

impl MarkKey {
    /// No key yet.
    pub const NONE: Self = Self(0);

    /// The number, for the id of what it stands for. Never 0 in an open
    /// patch.
    pub fn number(self) -> u64 {
        self.0
    }
}

/// The counter that keys of one open patch come from. Copies share it, so
/// what Undo takes back never gives a number twice. Bookkeeping, not state:
/// any two are equal.
#[derive(Debug, Clone, Default)]
pub struct MarkKeys(Arc<AtomicU64>);

impl PartialEq for MarkKeys {
    fn eq(&self, _: &Self) -> bool {
        true
    }
}

impl MarkKeys {
    /// A key nothing else has.
    pub fn next(&self) -> MarkKey {
        MarkKey(self.0.fetch_add(1, Ordering::Relaxed) + 1)
    }
}

impl DesignedPanel {
    /// True when a label or a frame has no key yet.
    pub(crate) fn lacks_keys(&self) -> bool {
        self.labels.iter().any(|l| l.key == MarkKey::NONE) || self.frames.iter().any(|f| f.key == MarkKey::NONE)
    }

    /// Gives a key to each label and frame that has none.
    pub(crate) fn give_keys(&mut self, keys: &MarkKeys) {
        for key in self.keys_mut().filter(|key| **key == MarkKey::NONE) {
            *key = keys.next();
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
