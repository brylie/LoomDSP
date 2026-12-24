//! The live value table (ui-layer.md, section 3, rule 7): values that move
//! while audio plays, such as the stats bar's load, kept by the runtime by
//! the UI ID of the element that shows each, out of every panel model. The
//! app writes a value with [`Effects::live_text`](crate::Effects::live_text);
//! an element that shows it reads the table when it paints and when its
//! node is built, so a new value repaints it and rebuilds nothing. Text
//! values only so far; numbers can join them under the same keys.

use kudelma_ui_core::UiId;
use std::collections::BTreeMap;

/// The live values, by the UI ID of the element that shows each, and a
/// number that moves whenever one changes.
#[derive(Debug, Default)]
pub(crate) struct LiveValues {
    texts: BTreeMap<UiId, String>,
    version: u64,
}

impl LiveValues {
    /// Sets the text that the element `id` shows. Returns true when it
    /// changed, which moves the version.
    pub(crate) fn set_text(&mut self, id: UiId, text: String) -> bool {
        if self.texts.get(&id) == Some(&text) {
            return false;
        }
        self.texts.insert(id, text);
        self.version += 1;
        true
    }

    /// The text the element `id` shows, when the app wrote one.
    pub(crate) fn text(&self, id: &UiId) -> Option<&str> {
        self.texts.get(id).map(String::as_str)
    }

    /// Notes that a live value shown outside the table moved, as a custom
    /// element's live parts do: the version moves, so the tree's next send
    /// builds again, paced by the cap.
    pub(crate) fn touch(&mut self) {
        self.version += 1;
    }

    /// Keeps only the values of the elements `keep` says are still shown.
    /// Dropping one moves the version, as its node changes.
    pub(crate) fn retain(&mut self, mut keep: impl FnMut(&UiId) -> bool) {
        let before = self.texts.len();
        self.texts.retain(|id, _| keep(id));
        if self.texts.len() != before {
            self.version += 1;
        }
    }

    /// A number that moves whenever a value changes: what the tree's next
    /// send compares, to build again (section 7, rule 7).
    pub(crate) fn version(&self) -> u64 {
        self.version
    }
}

#[cfg(test)]
mod tests;
