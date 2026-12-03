//! What a screen reader announces unasked, as the platform's adapter makes
//! it from the updates the window sends (ui-layer.md, section 7, rule 33).
//!
//! The adapters for macOS, Windows, and Linux each keep AccessKit's tree
//! and announce a node whose live setting is on when it comes into the
//! tree, comes back from hidden, or takes other words, and those words are
//! its label. [`Listener`] keeps the same tree and follows the same rule,
//! so a test hears a message that a role alone would leave silent.

use super::Ui;
use accesskit::Live;
use accesskit_consumer::{FilterResult, NodeRef, Tree, TreeChangeHandler, common_filter};

/// A screen reader that hears what the window announces.
pub(crate) struct Listener {
    /// The adapter's copy of the tree.
    tree: Tree,
}

/// The announcements one update makes, in order.
#[derive(Default)]
struct Heard(Vec<String>);

impl Heard {
    /// Takes `node`'s words, when it is there to be announced.
    fn take(&mut self, node: &NodeRef) {
        if included(node)
            && node.live() != Live::Off
            && let Some(words) = node.label()
        {
            assert_eq!(node.live(), Live::Polite, "no message talks over another: {words}");
            self.0.push(words);
        }
    }
}

/// Whether the adapter shows `node` to the screen reader.
fn included(node: &NodeRef) -> bool {
    common_filter(node) == FilterResult::Include
}

impl TreeChangeHandler for Heard {
    fn node_added(&mut self, node: &NodeRef) {
        self.take(node);
    }

    fn node_updated(&mut self, old: &NodeRef, new: &NodeRef) {
        if old.label() != new.label() || old.live() != new.live() || !included(old) {
            self.take(new);
        }
    }

    fn focus_moved(&mut self, _old: Option<&NodeRef>, _new: Option<&NodeRef>) {}

    fn node_removed(&mut self, _node: &NodeRef) {}
}

impl Listener {
    /// A screen reader starts listening to the window. What the window
    /// shows then is there to be read, and nothing of it is announced.
    pub(crate) fn starts(ui: &mut Ui) -> Self {
        ui.reader_starts();
        let _ = ui.redraw();
        let mut changes = ui.take_sent_changes().into_iter();
        let mut listener = Self {
            tree: Tree::new(changes.next().expect("the whole tree"), true),
        };
        for update in changes {
            listener.tree.update_and_process_changes(update, &mut Heard::default());
        }
        listener
    }

    /// What the window announces since the last call, oldest first, once
    /// it has drawn what changed.
    pub(crate) fn hears(&mut self, ui: &mut Ui) -> Vec<String> {
        let _ = ui.redraw();
        let _ = ui.redraw();
        let mut heard = Heard::default();
        for update in ui.take_sent_changes() {
            self.tree.update_and_process_changes(update, &mut heard);
        }
        heard.0
    }
}
