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

/// The announcements one update makes, in order, the names of the nodes
/// the focus moved to, and each node shown to the reader whose name or
/// value changed, as "name = value".
#[derive(Default)]
struct Heard(Vec<String>, Vec<String>, Vec<String>);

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
        if included(new) && (old.label() != new.label() || old.value() != new.value()) {
            let (name, value) = (new.label().unwrap_or_default(), new.value().unwrap_or_default());
            self.2.push(format!("{name} = {value}"));
        }
    }

    /// The adapters raise a focus event, and the reader speaks the newly
    /// focused node's name.
    fn focus_moved(&mut self, _old: Option<&NodeRef>, new: Option<&NodeRef>) {
        if let Some(words) = new.filter(|node| included(node)).and_then(NodeRef::label) {
            self.1.push(words);
        }
    }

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

    /// The size of the set that the node named `name` reports, as an adapter
    /// works it out: its own container's. Panics when no node has the name.
    pub(crate) fn size_of_set(&self, name: &str) -> Option<usize> {
        let mut nodes = vec![self.tree.state().root()];
        while let Some(node) = nodes.pop() {
            if node.label().as_deref() == Some(name) {
                return node.size_of_set_from_container(&common_filter);
            }
            nodes.extend(node.filtered_children(common_filter));
        }
        panic!("no node is named {name}");
    }

    /// The name a screen reader speaks for the node whose value is `value`,
    /// as the macOS and Windows adapters work it out: for a role whose
    /// label comes from its value (a label), the value, and otherwise the
    /// label. Panics when no node shown to the reader has that value.
    pub(crate) fn name_of_value(&self, value: &str) -> Option<String> {
        let mut nodes = vec![self.tree.state().root()];
        while let Some(node) = nodes.pop() {
            if node.value().as_deref() == Some(value) {
                return if node.label_comes_from_value() {
                    node.value()
                } else {
                    node.label()
                };
            }
            nodes.extend(node.filtered_children(common_filter));
        }
        panic!("no node has the value {value}");
    }

    /// Whether the node whose value is `value` is read-only, as the adapter
    /// reports it. Panics when no node shown to the reader has that value.
    pub(crate) fn is_read_only(&self, value: &str) -> bool {
        let mut nodes = vec![self.tree.state().root()];
        while let Some(node) = nodes.pop() {
            if node.value().as_deref() == Some(value) {
                return node.is_read_only();
            }
            nodes.extend(node.filtered_children(common_filter));
        }
        panic!("no node has the value {value}");
    }

    /// What the window announces since the last call, oldest first, once
    /// it has drawn what changed.
    pub(crate) fn hears(&mut self, ui: &mut Ui) -> Vec<String> {
        self.listen(ui).0
    }

    /// The names a screen reader speaks as the focus moves, since the last
    /// call, oldest first, once the window has drawn what changed. The
    /// platform adapters raise a focus event for each move.
    pub(crate) fn follows_focus(&mut self, ui: &mut Ui) -> Vec<String> {
        self.listen(ui).1
    }

    /// Everything the window told the reader since the last call, oldest
    /// first: the announcements, the names the focus moved to, and the
    /// nodes whose name or value changed, as "name = value", whether or
    /// not a reader speaks such a change.
    pub(crate) fn told(&mut self, ui: &mut Ui) -> (Vec<String>, Vec<String>, Vec<String>) {
        let Heard(said, focus, changed) = self.listen(ui);
        (said, focus, changed)
    }

    /// Takes the updates the window sent since the last call.
    fn listen(&mut self, ui: &mut Ui) -> Heard {
        let _ = ui.redraw();
        let _ = ui.redraw();
        let mut heard = Heard::default();
        for update in ui.take_sent_changes() {
            self.tree.update_and_process_changes(update, &mut heard);
        }
        heard
    }
}
