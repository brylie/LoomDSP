//! Tests for the whole tree the runtime builds: the window root, hiding
//! below the input layer, the overlay that owns the input and what nests
//! in it, the focus, and what is sent (ui-layer.md, section 7).

use super::*;
use accesskit::{Node, NodeId, Role};
use std::time::Instant;

/// A table and the node list being made, for one tree.
struct Made {
    ids: IdTable,
    nodes: AccessNodes,
}

impl Made {
    /// An empty tree.
    fn new() -> Self {
        Self {
            ids: IdTable::new(),
            nodes: AccessNodes::default(),
        }
    }

    /// The node ID of `id`.
    fn id(&mut self, id: &str) -> NodeId {
        NodeId(self.ids.number(&id.parse().expect("a UI ID")))
    }

    /// Adds a root panel keyed `key` in `layer`: its own group node, with a
    /// button inside named `key/button`.
    fn root(&mut self, key: &str, layer: Layer) -> (NodeId, NodeId) {
        let top = self.id(key);
        let button = self.id(&format!("{key}/button"));
        let mut group = Node::new(Role::Group);
        group.set_children(vec![button]);
        self.nodes.nodes.push((top, group));
        self.nodes.nodes.push((button, Node::new(Role::Button)));
        self.nodes.roots.push((key.parse().expect("a UI ID"), layer, vec![top]));
        (top, button)
    }

    /// The tree with the window's input at `input` and `owner` owning it.
    fn build(&mut self, input: Layer, owner: Option<&str>) -> (TreeUpdate, Held) {
        let parts = Parts {
            nodes: std::mem::take(&mut self.nodes),
            title: "Window".into(),
            input,
            owner: owner.map(|owner| owner.parse().expect("a UI ID")),
            app_focus: None,
            field_focused: false,
            list: None,
        };
        build(parts, &mut self.ids)
    }
}

/// The node with ID `id` in `tree`.
fn node(tree: &TreeUpdate, id: NodeId) -> Option<&Node> {
    tree.nodes.iter().find(|(node, _)| *node == id).map(|(_, node)| node)
}

/// The window is the root, named by its title, with every base panel
/// under it in order, and the focus on it while nothing has it.
#[test]
fn the_window_holds_the_panels_in_order() {
    let mut made = Made::new();
    let (toolbar, _) = made.root("toolbar", Layer::Panels);
    let (bar, _) = made.root("bar", Layer::Panels);
    let (tree, _) = made.build(Layer::Canvas, None);
    let root = tree.tree.as_ref().expect("a whole tree").root;
    let window = node(&tree, root).expect("the window");
    assert_eq!(window.role(), Role::Window);
    assert_eq!(window.label(), Some("Window"));
    assert_eq!(window.children(), [toolbar, bar]);
    assert_eq!(tree.focus, root);
    assert_eq!(
        tree.nodes.first().map(|(id, _)| *id),
        Some(root),
        "the root comes first"
    );
}

/// A live node whose bounds are cut to nothing, off screen, is kept at
/// the value last sent; one on screen is not held (rule 7).
#[test]
fn a_live_node_off_screen_is_kept() {
    let mut made = Made::new();
    let (_, shown) = made.root("meters", Layer::Panels);
    let off = made.id("meters/off");
    let mut node = Node::new(Role::Meter);
    node.set_bounds(accesskit::Rect::new(10.0, 10.0, 10.0, 20.0));
    made.nodes.nodes.push((off, node));
    if let Some((_, top)) = made
        .nodes
        .nodes
        .iter_mut()
        .find(|(id, _)| *id == made.nodes.roots[0].2[0])
    {
        top.push_child(off);
    }
    if let Some((_, button)) = made.nodes.nodes.iter_mut().find(|(id, _)| *id == shown) {
        button.set_bounds(accesskit::Rect::new(0.0, 0.0, 20.0, 20.0));
    }
    made.nodes.live.extend([off, shown]);
    let (_, held) = made.build(Layer::Canvas, None);
    assert_eq!(held.get(&off), Some(&Hold::Kept));
    assert_eq!(held.get(&shown), None);
}

/// Below the layer that takes the input, every node of a base panel is
/// sent hidden; what is right inside the panel's top is frozen at its last
/// value, and what is deeper is kept (rules 7 and 24).
#[test]
fn panels_below_the_input_layer_are_hidden() {
    let mut made = Made::new();
    let (toolbar, button) = made.root("toolbar", Layer::Panels);
    made.root("menu", Layer::Overlays);
    let (tree, held) = made.build(Layer::Overlays, Some("menu"));
    assert!(node(&tree, toolbar).is_some_and(Node::is_hidden));
    assert!(node(&tree, button).is_some_and(Node::is_hidden));
    assert!(!held.contains_key(&toolbar), "the panel's top is sent, hidden");
    assert_eq!(held.get(&button), Some(&Hold::Frozen), "what is inside is frozen");
    let menu = made.id("menu");
    assert!(
        node(&tree, menu).is_some_and(|node| !node.is_hidden()),
        "the owner shows"
    );
}

/// Only the overlay that owns the input is reported; another drawn
/// overlay is left out, even one drawn after it, as a menu under help is
/// (rule 27).
#[test]
fn only_the_owner_overlay_is_reported() {
    let mut made = Made::new();
    let (help, _) = made.root("help", Layer::Overlays);
    let (menu, menu_button) = made.root("menu", Layer::Overlays);
    let (tree, _) = made.build(Layer::Overlays, Some("help"));
    assert!(node(&tree, help).is_some());
    assert!(node(&tree, menu).is_none(), "the menu under help is left out");
    assert!(node(&tree, menu_button).is_none());
}

/// An overlay whose UI ID is under the owner's goes inside it, in the
/// nearest holder: the one with the longest UI ID it is under, two levels
/// deep here (section 4, rule 6).
#[test]
fn an_overlay_nests_in_its_nearest_holder() {
    let mut made = Made::new();
    let (browser, _) = made.root("browser", Layer::Overlays);
    let (row, _) = made.root("browser/row", Layer::Overlays);
    let (menu, _) = made.root("browser/row/menu", Layer::Overlays);
    let (tree, _) = made.build(Layer::Overlays, Some("browser"));
    let root = tree.tree.as_ref().expect("a whole tree").root;
    assert_eq!(node(&tree, root).expect("the window").children(), [browser]);
    assert!(node(&tree, browser).expect("the browser").children().contains(&row));
    assert!(node(&tree, row).expect("the row").children().contains(&menu));
    assert!(!node(&tree, browser).expect("the browser").children().contains(&menu));
}

/// Within the overlay that owns the input, the focus is on its part with
/// the runtime's focus, else on the overlay; a focus left below it moves
/// to the overlay (rule 27).
#[test]
fn focus_stays_inside_the_owner() {
    let mut made = Made::new();
    let (_, toolbar_button) = made.root("toolbar", Layer::Panels);
    let (menu, menu_button) = made.root("menu", Layer::Overlays);
    made.nodes.focus = Some(toolbar_button);
    let (tree, _) = made.build(Layer::Overlays, Some("menu"));
    assert_eq!(tree.focus, menu, "a focus below the owner goes to the owner");
    made.root("toolbar", Layer::Panels);
    made.root("menu", Layer::Overlays);
    made.nodes.focus = Some(menu_button);
    let (tree, _) = made.build(Layer::Overlays, Some("menu"));
    assert_eq!(tree.focus, menu_button);
}

/// With no overlay, the node the app says the keys act on has the focus
/// ahead of the runtime's, unless a text field has it, and only while the
/// tree holds that node.
#[test]
fn the_apps_focus_comes_before_the_runtimes_but_not_a_fields() {
    let build = |app: Option<&str>, field: bool| {
        let mut made = Made::new();
        let (_, a) = made.root("a", Layer::Panels);
        let (_, b) = made.root("b", Layer::Panels);
        made.nodes.focus = Some(a);
        let parts = Parts {
            nodes: std::mem::take(&mut made.nodes),
            title: "Window".into(),
            input: Layer::Canvas,
            owner: None,
            app_focus: app.map(|id| id.parse().expect("a UI ID")),
            field_focused: field,
            list: None,
        };
        let (tree, _) = build(parts, &mut made.ids);
        (tree.focus, a, b)
    };
    let (focus, _, b) = build(Some("b/button"), false);
    assert_eq!(focus, b);
    let (focus, a, _) = build(Some("b/button"), true);
    assert_eq!(focus, a, "a text field keeps it");
    let (focus, a, _) = build(Some("gone"), false);
    assert_eq!(focus, a, "a node the tree does not hold");
}

/// The first update is the whole tree with its root; a build with nothing
/// changed sends nothing; a changed node goes alone. A frozen node is sent
/// hidden once with the reading it was last sent; a kept one keeps its
/// reading and hidden state, so it is not sent for those.
#[test]
fn only_what_changed_is_sent() {
    let mut sent = Sent::default();
    let mut made = Made::new();
    let (_, button) = made.root("toolbar", Layer::Panels);
    let (tree, _) = made.build(Layer::Canvas, None);
    let first = sent
        .changes(&tree, &Held::new(), &BTreeSet::new())
        .expect("the first update");
    assert!(first.tree.is_some(), "it names the root");
    assert_eq!(first.nodes.len(), tree.nodes.len());
    assert!(
        sent.changes(&tree, &Held::new(), &BTreeSet::new()).is_none(),
        "nothing changed"
    );

    let mut changed = tree.clone();
    if let Some((_, node)) = changed.nodes.iter_mut().find(|(id, _)| *id == button) {
        node.set_label("Open");
    }
    let update = sent
        .changes(&changed, &Held::new(), &BTreeSet::new())
        .expect("the button changed");
    assert!(update.tree.is_none());
    assert_eq!(update.nodes.iter().map(|(id, _)| *id).collect::<Vec<_>>(), [button]);

    let mut again = changed.clone();
    if let Some((_, node)) = again.nodes.iter_mut().find(|(id, _)| *id == button) {
        node.set_label("Close");
    }
    let frozen = Held::from([(button, Hold::Frozen)]);
    let update = sent
        .changes(&again, &frozen, &BTreeSet::new())
        .expect("the button is sent hidden");
    let (_, button_sent) = &update.nodes[0];
    assert!(button_sent.is_hidden());
    assert_eq!(button_sent.label(), Some("Open"), "with what it was last sent");
    assert!(sent.changes(&again, &frozen, &BTreeSet::new()).is_none(), "once");
    assert!(
        sent.changes(&again, &Held::from([(button, Hold::Kept)]), &BTreeSet::new())
            .is_none(),
        "a kept node keeps its reading and its hidden state"
    );
}

/// The table keeps only what the tree holds, so an element gone gets a new
/// ID if its UI ID comes back (section 4, rule 4).
#[test]
fn a_node_gone_gets_a_new_id_when_it_comes_back() {
    let mut made = Made::new();
    let (menu, _) = made.root("menu", Layer::Overlays);
    let _ = made.build(Layer::Overlays, Some("menu"));
    let _ = made.build(Layer::Canvas, None);
    let (again, _) = made.root("menu", Layer::Overlays);
    assert_ne!(again, menu, "a new element, a new ID");
}

/// The parts of a window whose one panel holds a live meter reading
/// `value`, numbered from `ids`.
fn meter_parts(ids: &mut IdTable, value: &str) -> (Parts, NodeId) {
    let top = NodeId(ids.number(&"bar".parse().expect("a UI ID")));
    let meter = NodeId(ids.number(&"bar/load".parse().expect("a UI ID")));
    let mut group = Node::new(Role::Group);
    group.set_children(vec![meter]);
    let mut reading = Node::new(Role::Label);
    reading.set_value(value);
    reading.set_bounds(accesskit::Rect::new(0.0, 0.0, 40.0, 10.0));
    let mut nodes = AccessNodes::default();
    nodes.nodes.push((top, group));
    nodes.nodes.push((meter, reading));
    nodes
        .roots
        .push(("bar".parse().expect("a UI ID"), Layer::Panels, vec![top]));
    nodes.live.insert(meter);
    let parts = Parts {
        nodes,
        title: "Window".into(),
        input: Layer::Canvas,
        owner: None,
        app_focus: None,
        field_focused: false,
        list: None,
    };
    (parts, meter)
}

/// True when `changes` holds a node `id` reading `value`.
fn sends(changes: Option<&TreeUpdate>, id: NodeId, value: &str) -> bool {
    changes.is_some_and(|update| {
        update
            .nodes
            .iter()
            .any(|(node, built)| *node == id && built.value() == Some(value))
    })
}

/// A live node is sent at most every 250 ms: after a quiet spell its
/// change goes at once, one sooner waits until the quarter second ends,
/// when the runtime is due to send it, and nothing waits once it is sent
/// (section 7, rule 7).
#[test]
fn a_live_node_is_sent_at_most_every_quarter_second() {
    let start = Instant::now();
    let at = |ms: u64| start + std::time::Duration::from_millis(ms);
    let mut tree = AccessTree::default();
    tree.activate();
    let mut ids = IdTable::new();
    let mut send = |tree: &mut AccessTree, value: &str, ms: u64| {
        let (parts, meter) = meter_parts(&mut ids, value);
        *tree.ids.get_mut() = std::mem::take(&mut ids);
        let (_, changes) = tree.send(parts, at(ms));
        ids = std::mem::take(tree.ids.get_mut());
        (changes, meter)
    };
    let (changes, meter) = send(&mut tree, "load 0%", 0);
    assert!(sends(changes.as_ref(), meter, "load 0%"), "a new node goes at once");
    let (changes, _) = send(&mut tree, "load 1%", 10);
    assert!(sends(changes.as_ref(), meter, "load 1%"), "and starts no wait");
    let (changes, _) = send(&mut tree, "load 2%", 100);
    assert!(
        !sends(changes.as_ref(), meter, "load 2%"),
        "the next inside the cap waits"
    );
    assert_eq!(tree.live_due, Some(at(260)), "and is due when the cap ends");
    let (changes, _) = send(&mut tree, "load 2%", 260);
    assert!(sends(changes.as_ref(), meter, "load 2%"), "then it goes");
    assert_eq!(tree.live_due, None);
    let (changes, _) = send(&mut tree, "load 2%", 600);
    assert!(changes.is_none(), "nothing more once it stops");
    assert_eq!(tree.live_due, None, "and nothing waits");
}

/// A held node keeps the value it was last sent, but takes its current
/// children, so a child added under it while it is held arrives with its
/// parent in the same update, as AccessKit needs.
#[test]
fn a_held_node_sends_its_new_children() {
    let (root, tile, light) = (NodeId(1), NodeId(2), NodeId(3));
    let tree = |value: &str, children: &[NodeId]| {
        let mut top = Node::new(Role::Window);
        top.set_children(vec![tile]);
        let mut held = Node::new(Role::Group);
        held.set_value(value);
        held.set_children(children.to_vec());
        let mut nodes = vec![(root, top), (tile, held)];
        nodes.extend(children.iter().map(|id| (*id, Node::new(Role::Meter))));
        TreeUpdate {
            nodes,
            tree: Some(accesskit::TreeInfo::new(root)),
            tree_id: accesskit::TreeId::ROOT,
            focus: root,
        }
    };
    for hold in [Hold::Kept, Hold::Frozen] {
        let mut sent_now = Sent::default();
        let _ = sent_now.changes(&tree("old", &[]), &Held::new(), &BTreeSet::new());
        let held = Held::from([(tile, hold)]);
        let update = sent_now
            .changes(&tree("new", &[light]), &held, &BTreeSet::new())
            .expect("an update");
        let parent = update
            .nodes
            .iter()
            .find(|(id, _)| *id == tile)
            .map(|(_, node)| node)
            .expect("the parent is sent with its new child");
        assert_eq!(parent.children(), [light], "{hold:?}");
        assert_eq!(parent.value(), Some("old"), "{hold:?}: the held value");
        assert!(update.nodes.iter().any(|(id, _)| *id == light), "{hold:?}");
    }
}

/// A relation into an overlay the tree leaves out goes with it: the owner's
/// button that controls the covered menu's button names nothing then
/// (section 7, rule 13).
#[test]
fn a_relation_into_an_overlay_left_out_goes() {
    let mut made = Made::new();
    let (_, help_button) = made.root("help", Layer::Overlays);
    let (_, menu_button) = made.root("menu", Layer::Overlays);
    if let Some((_, node)) = made.nodes.nodes.iter_mut().find(|(id, _)| *id == help_button) {
        node.set_controls(vec![menu_button]);
        node.set_active_descendant(menu_button);
    }
    let (tree, _) = made.build(Layer::Overlays, Some("help"));
    let button = node(&tree, help_button).expect("the owner's button");
    assert!(button.controls().is_empty(), "{:?}", button.controls());
    assert_eq!(button.active_descendant(), None);
}

mod replay;

/// A bar whose line is a node with `role`, saying `words`, with a button in
/// it, and whose second status says the message `kept`, its number and
/// words, when it has words. The line says message 1 in the word "one", and
/// 2 in any other.
fn status_parts(ids: &mut IdTable, role: Role, words: &str, kept: (u64, &str), covered: bool) -> Parts {
    let mut id = |name: &str| NodeId(ids.number(&name.parse().expect("a UI ID")));
    let (top, line, close, field) = (id("bar"), id("bar/line"), id("bar/line/close"), id("bar/kept"));
    let mut status = Node::new(role);
    if role == Role::Status {
        status.set_label(words);
        status.set_live(Live::Polite);
    } else {
        status.set_value(words);
    }
    status.set_children(vec![close]);
    let mut group = Node::new(Role::Group);
    group.set_children(vec![line]);
    let mut nodes = AccessNodes::default();
    nodes.nodes.push((line, status));
    nodes.nodes.push((close, Node::new(Role::Button)));
    if role == Role::Status {
        nodes.messages.insert(line, if words == "one" { 1 } else { 2 });
    }
    let (number, kept) = kept;
    if !kept.is_empty() {
        let mut other = Node::new(Role::Status);
        other.set_label(kept);
        other.set_live(Live::Polite);
        group.set_children(vec![line, field]);
        nodes.nodes.push((field, other));
        nodes.messages.insert(field, number);
    }
    nodes.nodes.insert(0, (top, group));
    nodes
        .roots
        .push(("bar".parse().expect("a UI ID"), Layer::Panels, vec![top]));
    Parts {
        nodes,
        title: "Window".into(),
        input: if covered { Layer::Overlays } else { Layer::Canvas },
        owner: None,
        app_focus: None,
        field_focused: false,
        list: None,
    }
}

/// The live settings of the line, its button, and the field after each of a
/// run of sends of (role, words, kept message, covered).
fn settings(steps: &[(Role, &str, (u64, &str), bool)]) -> Vec<[Option<Live>; 3]> {
    let mut tree = AccessTree::default();
    tree.activate();
    let mut ids = IdTable::new();
    steps
        .iter()
        .map(|(role, words, kept, covered)| {
            let parts = status_parts(&mut ids, *role, words, *kept, *covered);
            *tree.ids.get_mut() = std::mem::take(&mut ids);
            let (whole, _) = tree.send(parts, Instant::now());
            ids = std::mem::take(tree.ids.get_mut());
            ["bar/line", "bar/line/close", "bar/kept"].map(|name| {
                let id = NodeId(ids.number(&name.parse().expect("a UI ID")));
                node(&whole, id).and_then(Node::live)
            })
        })
        .collect()
}

/// No message in the field.
const NONE: (u64, &str) = (0, "");

/// A part inside a status is not live, though its parent is.
#[test]
fn a_part_inside_a_status_is_not_live() {
    let sent = settings(&[(Role::Status, "Error: no", NONE, false)]);
    assert_eq!(sent, [[Some(Live::Polite), Some(Live::Off), None]]);
}

/// A status that comes back from under an overlay with the words it has
/// said is quiet until they change. With other words it is live as it comes
/// back.
#[test]
fn a_status_that_was_covered_is_quiet_until_its_words_change() {
    let line = |steps: &[(Role, &str, (u64, &str), bool)]| {
        let sent = settings(steps);
        sent.iter().map(|at| at[0]).collect::<Vec<_>>()
    };
    let status = Role::Status;
    let sent = line(&[
        (status, "one", NONE, false),
        (status, "one", NONE, true),
        (status, "two", NONE, true),
        (status, "one", NONE, true),
        (status, "one", NONE, false),
        (status, "one", NONE, false),
        (status, "two", NONE, false),
    ]);
    let (on, off) = (Some(Live::Polite), Some(Live::Off));
    assert_eq!(sent[0], on);
    assert_eq!(sent[4..], [off, off, on]);
    let sent = line(&[
        (status, "one", NONE, false),
        (status, "one", NONE, true),
        (status, "two", NONE, false),
    ]);
    assert_eq!(sent[2], on);
}

/// A field with the message the line said is quiet, also when another
/// message took its place and it comes back. A new message with the same
/// words is live, and so is one the line never said, and one whose words
/// change.
#[test]
fn a_message_heard_before_is_quiet() {
    let label = Role::Label;
    let sent = settings(&[
        (Role::Status, "one", NONE, false),
        (label, "info", (1, "one"), false),
        (label, "more info", (1, "one"), false),
        (label, "more info", (3, "three"), false),
        (label, "more info", (1, "one"), false),
        (label, "more info", (4, "one"), false),
        (label, "more info", (4, "one and more"), false),
        (label, "more info", NONE, false),
        (label, "more info", (4, "one and more"), false),
    ]);
    let field: Vec<_> = sent.iter().map(|at| at[2]).collect();
    let (on, off) = (Some(Live::Polite), Some(Live::Off));
    assert_eq!(field, [None, off, off, on, off, on, on, None, off]);
}

/// Of the messages that were heard, the newest are kept, and one still on
/// screen however old it is: it stays quiet when its words come back. The
/// count never goes past those.
#[test]
fn only_the_newest_messages_heard_are_kept() {
    let mut tree = AccessTree::default();
    tree.activate();
    let mut ids = IdTable::new();
    let last = 3 * HEARD as u64;
    for number in 3..=last {
        // Message 1 is on the line all the time.
        let parts = status_parts(&mut ids, Role::Status, "one", (number, "words"), false);
        *tree.ids.get_mut() = std::mem::take(&mut ids);
        let _ = tree.send(parts, Instant::now());
        ids = std::mem::take(tree.ids.get_mut());
        assert!(tree.heard.len() <= HEARD + 1, "{} after {number}", tree.heard.len());
        assert!(ids.len() <= 5, "the table keeps no node that is gone");
    }
    let mut kept: Vec<u64> = tree.heard.keys().copied().collect();
    assert_eq!(kept.remove(0), 1, "on screen");
    assert_eq!(kept, (last + 1 - HEARD as u64..=last).collect::<Vec<_>>());
}
