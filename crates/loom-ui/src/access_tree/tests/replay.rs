//! The updates a screen reader is sent, replayed in order, give the whole
//! tree, except for a held node's reading (ui-layer.md, section 7, rule
//! 7): across a pan, a modal that opens, a peer removed under it, and the
//! modal closing.

use super::super::*;
use accesskit::{Node, NodeId, Role};
use std::collections::BTreeMap;
use std::time::{Duration, Instant};

/// What one step of the window shows.
struct Step {
    /// The meter's reading.
    value: &'static str,
    /// The meter's left edge.
    x: f64,
    /// The peer the button controls is there.
    peer: bool,
    /// The modal dialog is open and owns the input.
    modal: bool,
}

/// The parts of a window with a panel `bar` (a live meter, a button that
/// controls the peer or, with no peer, the meter, and the peer), and a
/// modal `dialog` over it when open.
fn parts(ids: &mut IdTable, step: &Step) -> Parts {
    let mut id = |key: &str| NodeId(ids.number(&key.parse().expect("a UI ID")));
    let (top, meter, go, peer) = (id("bar"), id("bar/load"), id("bar/go"), id("bar/peer"));
    let mut nodes = AccessNodes::default();
    let mut group = Node::new(Role::Group);
    let mut children = vec![meter, go];
    if step.peer {
        children.push(peer);
    }
    group.set_children(children);
    nodes.nodes.push((top, group));
    let mut reading = Node::new(Role::Label);
    reading.set_value(step.value);
    reading.set_bounds(accesskit::Rect::new(step.x, 0.0, step.x + 40.0, 10.0));
    nodes.nodes.push((meter, reading));
    nodes.live.insert(meter);
    let mut button = Node::new(Role::Button);
    button.set_label("Go");
    button.set_controls(vec![if step.peer { peer } else { meter }]);
    nodes.nodes.push((go, button));
    if step.peer {
        nodes.nodes.push((peer, Node::new(Role::Label)));
    }
    nodes
        .roots
        .push(("bar".parse().expect("a UI ID"), Layer::Panels, vec![top]));
    if step.modal {
        let (dialog, close) = (id("dialog"), id("dialog/close"));
        let mut root = Node::new(Role::Dialog);
        root.set_children(vec![close]);
        nodes.nodes.push((dialog, root));
        nodes.nodes.push((close, Node::new(Role::Button)));
        nodes
            .roots
            .push(("dialog".parse().expect("a UI ID"), Layer::Overlays, vec![dialog]));
    }
    Parts {
        nodes,
        title: "Window".into(),
        input: if step.modal { Layer::Overlays } else { Layer::Canvas },
        owner: step.modal.then(|| "dialog".parse().expect("a UI ID")),
        app_focus: None,
        field_focused: false,
        list: None,
    }
}

/// A screen reader's copy of the tree: every node an update sends, less
/// those no node from the root reaches any more, as AccessKit drops them.
#[derive(Default)]
struct Reader {
    root: Option<NodeId>,
    nodes: BTreeMap<NodeId, Node>,
}

impl Reader {
    /// Applies one update.
    fn apply(&mut self, update: &TreeUpdate) {
        if let Some(info) = &update.tree {
            self.root = Some(info.root);
        }
        for (id, node) in &update.nodes {
            self.nodes.insert(*id, node.clone());
        }
        let mut reached = BTreeSet::new();
        if let Some(root) = self.root {
            let mut stack = vec![root];
            while let Some(id) = stack.pop() {
                if reached.insert(id)
                    && let Some(node) = self.nodes.get(&id)
                {
                    stack.extend(node.children().iter().copied());
                }
            }
        }
        self.nodes.retain(|id, _| reached.contains(id));
    }
}

/// Each update is applied to a reader's copy, which then holds the same
/// nodes as the whole tree, each the same but for its reading, and the
/// last reading arrives once the live cap ends.
#[test]
fn replayed_updates_give_the_whole_tree_but_held_readings() {
    let start = Instant::now();
    let mut tree = AccessTree::default();
    tree.activate();
    let mut ids = IdTable::new();
    let mut reader = Reader::default();
    let steps = [
        (
            0,
            Step {
                value: "0",
                x: 0.0,
                peer: true,
                modal: false,
            },
        ),
        (
            10,
            Step {
                value: "1",
                x: 0.0,
                peer: true,
                modal: false,
            },
        ),
        // A pan inside the live cap: the reading waits, the bounds move.
        (
            100,
            Step {
                value: "2",
                x: 50.0,
                peer: true,
                modal: false,
            },
        ),
        (
            200,
            Step {
                value: "3",
                x: 80.0,
                peer: true,
                modal: true,
            },
        ),
        (
            300,
            Step {
                value: "3",
                x: 80.0,
                peer: false,
                modal: true,
            },
        ),
        (
            400,
            Step {
                value: "4",
                x: 90.0,
                peer: false,
                modal: false,
            },
        ),
        (
            900,
            Step {
                value: "4",
                x: 90.0,
                peer: false,
                modal: false,
            },
        ),
    ];
    for (ms, step) in &steps {
        let parts = parts(&mut ids, step);
        *tree.ids.get_mut() = std::mem::take(&mut ids);
        let (whole, changes) = tree.send(parts, start + Duration::from_millis(*ms));
        ids = std::mem::take(tree.ids.get_mut());
        if let Some(changes) = &changes {
            reader.apply(changes);
        }
        let shown: BTreeSet<NodeId> = whole.nodes.iter().map(|(id, _)| *id).collect();
        let had: BTreeSet<NodeId> = reader.nodes.keys().copied().collect();
        assert_eq!(had, shown, "at {ms} ms: the reader holds the tree's nodes");
        for (id, node) in &whole.nodes {
            let got = &reader.nodes[id];
            assert_eq!(
                &with_reading(got, node),
                node,
                "at {ms} ms: node {id:?} differs from the tree in more than its reading"
            );
        }
    }
    let meter = reader
        .nodes
        .values()
        .find(|node| node.role() == Role::Label && node.value().is_some())
        .expect("the meter");
    assert_eq!(meter.value(), Some("4"), "the last reading arrives");
}
