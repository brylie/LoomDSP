//! The whole accessibility tree, as the runtime builds and sends it
//! (ui-layer.md, section 7).
//!
//! The runtime keeps the window's one table of node IDs, builds the tree
//! from every laid-out panel and every custom element's nodes, and hands
//! the driver what changed since it last sent. It builds only while a
//! screen reader listens, and only after something the tree reports may
//! have changed: a panel laid out again, a custom element's nodes, a
//! field, the focus, the scale, or who takes the input. A build that
//! changes nothing sends nothing.
//!
//! The tree's root is the window, named by its title. Under it come the
//! root panels in the order they are drawn, each as its nodes give it:
//! every panel in the window's base layers, sent hidden while a layer
//! above takes the input (section 7, rule 24), then the overlay that owns
//! the input, with any overlay whose UI ID is under its own inside it.
//! Another overlay, drawn but not the owner's, is left out (rule 27).

use crate::custom::LIVE_INTERVAL;
use crate::focus::AccessNodes;
use crate::view::Layer;
use accesskit::{Live, Node, NodeId, Role, TreeId, TreeInfo, TreeUpdate};
use kudelma_ui_core::{IdTable, UiId};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Instant;

/// How many trees this process built, for a measure of what the tree
/// costs (`kudelma-app`'s `--measure-tree`). Process-wide, as a measuring
/// thread reads it.
static BUILDS: AtomicU64 = AtomicU64::new(0);

/// How many accessibility trees the runtimes of this process built.
pub fn tree_builds() -> u64 {
    BUILDS.load(Ordering::Relaxed)
}

/// How many nodes the builds converted afresh: panel elements' nodes and
/// custom elements' parts not reused from the last conversion.
pub(crate) static NODES_CONVERTED: AtomicU64 = AtomicU64::new(0);

/// How many nodes the sends compared with what the screen reader had.
static NODES_DIFFED: AtomicU64 = AtomicU64::new(0);

/// How many nodes this process's tree builds converted afresh, and how
/// many its sends compared with what the screen reader had: what a send
/// costs, beside how many there were (`kudelma-app`'s `--measure-tree`).
pub fn tree_nodes() -> (u64, u64) {
    (
        NODES_CONVERTED.load(Ordering::Relaxed),
        NODES_DIFFED.load(Ordering::Relaxed),
    )
}

/// What a status says: its words, and the message they are, if it names
/// one.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Saying {
    /// The app's number for the message.
    message: Option<u64>,
    /// The words.
    words: String,
}

/// How many of the newest messages that were heard are kept. An older one
/// is kept while a node names it.
const HEARD: usize = 256;

/// What the runtime keeps for the tree between builds.
#[derive(Debug, Default)]
pub(crate) struct AccessTree {
    /// The node ID of every element the tree holds (section 4, rule 4): the
    /// window's one table, lent to `update` through its context.
    pub(crate) ids: std::cell::RefCell<IdTable>,
    /// True while a screen reader listens.
    pub(crate) active: bool,
    /// Something the tree reports may have changed since the last send.
    pub(crate) dirty: bool,
    /// What the screen reader was last sent.
    sent: Sent,
    /// What each status on screen said at the last send.
    saying: BTreeMap<NodeId, Saying>,
    /// What a status must not say again: it was covered since it said it,
    /// or its message was heard before (section 7, rule 33).
    said: BTreeMap<NodeId, Saying>,
    /// The words each message was heard with: the newest [`HEARD`] and those
    /// on screen.
    heard: BTreeMap<u64, String>,
    /// When a change of a live value was last sent.
    live_at: Option<Instant>,
    /// When the live changes held back by the cap are next sent.
    pub(crate) live_due: Option<Instant>,
    /// What the last build read beyond the turn's own changes: how many
    /// panel models had changed, the live value table's version, and the
    /// focused part. A panel changed for
    /// a layout the driver runs outside a turn (`Runtime::parts`), or a
    /// focus move the app was not told of, moves one, and the next send
    /// builds again.
    pub(crate) built_from: Option<(u64, u64, Option<kudelma_ui_core::UiId>)>,
}

impl AccessTree {
    /// When a live value moved now may next be sent, if the window's cap
    /// still holds it (section 7, rule 7): `None` when it may go at once.
    pub(crate) fn live_wait(&self, now: Instant) -> Option<Instant> {
        self.live_at.map(|at| at + LIVE_INTERVAL).filter(|due| now < *due)
    }

    /// A screen reader started listening: it has nothing yet, so the next
    /// send is the whole tree.
    pub(crate) fn activate(&mut self) {
        self.active = true;
        self.dirty = true;
        self.sent = Sent::default();
        self.saying.clear();
        self.said.clear();
        self.heard.clear();
        self.live_at = None;
        self.live_due = None;
    }

    /// The screen reader left: nothing is built until one comes back.
    pub(crate) fn deactivate(&mut self) {
        self.active = false;
        self.dirty = false;
        self.sent = Sent::default();
        self.saying.clear();
        self.said.clear();
        self.heard.clear();
        self.live_at = None;
        self.live_due = None;
    }

    /// The whole tree from `parts`, and what changed since the last send
    /// at `now`, which it then counts as sent. `None` for the changes when
    /// nothing did.
    ///
    /// A node that shows a live value is sent at most every
    /// [`LIVE_INTERVAL`]: a change sooner than that after the last live
    /// change sent waits, and [`AccessTree::live_due`] says when the
    /// runtime sends it, so the last value always goes (section 7,
    /// rule 7). The cap is one for the whole window, shared by every live
    /// node. A live node the screen reader did not have yet goes at once
    /// and starts no wait. Live nodes held for another reason, off screen
    /// or below the input layer, wait for nothing.
    pub(crate) fn send(&mut self, mut parts: Parts, now: Instant) -> (TreeUpdate, Option<TreeUpdate>) {
        let live = parts.nodes.live.clone();
        // A custom element's parts made from what was last sent, with the
        // same input layer and owner, are what the screen reader has: they
        // are left out of the diff, which thousands of canvas parts made the
        // larger part of a send (section 7, rule 7).
        let input = Some((parts.input, parts.owner.clone()));
        let same_input = self.sent.input == input;
        let unchanged: BTreeSet<NodeId> = parts
            .nodes
            .part_keys
            .iter()
            .filter(|(owner, key, _)| same_input && self.sent.parts.get(owner) == Some(key))
            .flat_map(|(_, _, nodes)| nodes.iter().copied())
            .collect();

        let mut part_keys = std::mem::take(&mut parts.nodes.part_keys);
        let messages = std::mem::take(&mut parts.nodes.messages);
        let (mut whole, mut held) = self.whole(parts);
        self.quiet_said(&mut whole, &messages);
        let moved: Vec<NodeId> = whole
            .nodes
            .iter()
            .filter(|(id, node)| live.contains(id) && !held.contains_key(id) && self.sent.changed(*id, node))
            .map(|(id, _)| *id)
            .collect();
        self.live_due = None;
        let mut deferred = BTreeSet::new();
        if !moved.is_empty() {
            match self.live_at.map(|at| at + LIVE_INTERVAL).filter(|due| now < *due) {
                Some(due) => {
                    for id in moved {
                        held.insert(id, Hold::Kept);
                        deferred.insert(id);
                    }
                    self.live_due = Some(due);
                }
                None => self.live_at = Some(now),
            }
        }
        let changes = self.sent.changes(&whole, &held, &unchanged);
        // An element with a live value the cap held back is not what the
        // screen reader has yet: its key is not recorded as sent, so the
        // send when the cap ends compares its parts and sends that value.
        part_keys.retain(|(_, _, nodes)| !nodes.iter().any(|id| deferred.contains(id)));
        self.sent.parts = part_keys.into_iter().map(|(owner, key, _)| (owner, key)).collect();
        self.sent.input = input;
        (whole, changes)
    }

    /// Turns the live setting off for a status whose words a screen reader
    /// has already said, so no message is said twice (section 7, rule 33).
    /// An adapter announces a live node that comes back from under an
    /// overlay, and one new to the tree, as if its words were new. So two
    /// kinds are quiet until what they say changes: a status covered since
    /// it said it, and one whose message, in `messages`, was heard before.
    fn quiet_said(&mut self, whole: &mut TreeUpdate, messages: &BTreeMap<NodeId, u64>) {
        let mut saying = BTreeMap::new();
        let mut said = BTreeMap::new();
        for (id, node) in &mut whole.nodes {
            if node.role() != Role::Status {
                continue;
            }
            let last = self.saying.get(id);
            let quiet = self.said.remove(id);
            if node.is_hidden() {
                // Covered: what it has said is what it was saying.
                said.extend(last.cloned().or(quiet).map(|words| (*id, words)));
                continue;
            }
            let now = Saying {
                message: messages.get(id).copied(),
                words: node.label().unwrap_or_default().to_string(),
            };
            let heard =
                last != Some(&now) && (now.message).is_some_and(|message| self.heard.get(&message) == Some(&now.words));
            if heard || quiet.as_ref() == Some(&now) {
                node.set_live(Live::Off);
                said.insert(*id, now.clone());
            } else if let Some(message) = now.message {
                self.heard.insert(message, now.words.clone());
            }
            saying.insert(*id, now);
        }
        if let Some(oldest) = self.heard.keys().nth_back(HEARD - 1).copied() {
            let on_screen: BTreeSet<u64> = messages.values().copied().collect();
            self.heard
                .retain(|message, _| *message >= oldest || on_screen.contains(message));
        }
        // A covered status whose new message is a label keeps the words it
        // was saying: `Sent` holds them until it shows (rule 24).
        for (id, node) in &whole.nodes {
            if node.role() != Role::Status && node.is_hidden() {
                let words = self.saying.get(id).cloned().or_else(|| self.said.remove(id));
                said.extend(words.map(|words| (*id, words)));
            }
        }
        self.saying = saying;
        self.said = said;
    }

    /// The whole tree from `parts`, and the nodes whose changes are held,
    /// counting nothing as sent.
    pub(crate) fn whole(&mut self, parts: Parts) -> (TreeUpdate, Held) {
        BUILDS.fetch_add(1, Ordering::Relaxed);
        build(parts, &mut self.ids.borrow_mut())
    }
}

/// What a build reads.
pub(crate) struct Parts {
    /// The laid-out panels' nodes, numbered from the table.
    pub(crate) nodes: AccessNodes,
    /// The window's title, the root's name.
    pub(crate) title: String,
    /// The lowest layer that takes input ([`crate::App::input`]).
    pub(crate) input: Layer,
    /// The overlay root that owns the input, when one does
    /// ([`crate::App::access_owner`]).
    pub(crate) owner: Option<UiId>,
    /// The node the keys act on, ahead of the runtime's own focus unless a
    /// text field has it ([`crate::App::access_focus`]).
    pub(crate) app_focus: Option<UiId>,
    /// The runtime's focus is on one of its text fields.
    pub(crate) field_focused: bool,
    /// The root of an open select's list and the select's UI ID. The list
    /// is a root panel of its own in the Overlays layer, but it belongs
    /// where its select is: it is reported when its select is, and inside
    /// the overlay that holds the select (section 7, rules 24 and 32).
    pub(crate) list: Option<(UiId, UiId)>,
}

/// The UI ID of the window, the tree's root.
pub(crate) fn window_id() -> UiId {
    UiId::panel("window")
}

/// How a node below the input layer is held (section 7, rules 7 and 24).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Hold {
    /// Sent hidden, but with what it was last sent: a tile, or a status
    /// line's reading, right under a panel's top.
    Frozen,
    /// Not sent again while the screen reader has it: what is inside a
    /// tile, under a hidden node.
    Kept,
}

/// The nodes whose changes are held, and how.
pub(crate) type Held = BTreeMap<NodeId, Hold>;

/// Builds the whole tree, and gives the nodes whose changes are held:
/// below the input layer, a panel's top nodes are sent hidden, the nodes
/// right inside them are sent hidden with the value last sent, and what is
/// deeper keeps the value last sent (section 7, rules 7 and 24).
fn build(parts: Parts, ids: &mut IdTable) -> (TreeUpdate, Held) {
    let Parts {
        nodes: access,
        title,
        input,
        owner,
        app_focus,
        field_focused,
        list,
    } = parts;
    let mut nodes: BTreeMap<NodeId, Node> = BTreeMap::new();
    let mut order: Vec<NodeId> = Vec::with_capacity(access.nodes.len());
    for (id, node) in access.nodes {
        order.push(id);
        nodes.insert(id, node);
    }
    let within = |id: &UiId, root: &UiId| id == root || id.is_under(root);
    let owned = |root: &UiId| owner.as_ref().is_none_or(|owner| within(root, owner));
    // Where a root belongs: an open select's list where its select is.
    let place = |key: &UiId| match &list {
        Some((root, select)) if root == key => select.clone(),
        _ => key.clone(),
    };
    // The overlays reported: the owner and what is under it, or every one
    // while none owns the input.
    let reported: Vec<&(UiId, Layer, Vec<NodeId>)> = access
        .roots
        .iter()
        .filter(|(key, layer, _)| *layer < Layer::Overlays || owned(&place(key)))
        .collect();
    // An overlay root under another reported one goes inside the nearest,
    // the one with the longest UI ID it is under (section 4, rule 6).
    let mut tops: Vec<NodeId> = Vec::new();
    let mut hidden = BTreeSet::new();
    let mut held = Held::new();
    for (key, layer, root_tops) in &reported {
        let placed = place(key);
        let holder = reported
            .iter()
            .filter(|(other, other_layer, _)| other != key && *other_layer >= Layer::Overlays && placed.is_under(other))
            .max_by_key(|(other, _, _)| other.keys().len());
        match holder.and_then(|(_, _, holder_tops)| holder_tops.first()) {
            Some(holder_top) if *layer >= Layer::Overlays => {
                if let Some(node) = nodes.get_mut(holder_top) {
                    let mut children = node.children().to_vec();
                    children.extend(root_tops.iter().copied());
                    node.set_children(children);
                }
            }
            _ => tops.extend(root_tops.iter().copied()),
        }
        // Below the layer that takes the input: there for no screen reader,
        // and what is inside keeps its last value.
        if *layer < input {
            for top in root_tops {
                hidden.insert(*top);
                mark_inside(&nodes, *top, &mut hidden, &mut held, Hold::Frozen);
            }
        }
    }
    // A live value off screen keeps the value last sent, as one below the
    // input layer does (rule 7): its bounds are cut to nothing.
    for id in &access.live {
        let off = nodes
            .get(id)
            .is_none_or(|node| node.bounds().is_none_or(|b| b.x1 <= b.x0 || b.y1 <= b.y0));
        if off {
            held.entry(*id).or_insert(Hold::Kept);
        }
    }
    // A covered overlay's nodes are left out: drop every node no top
    // reaches.
    let mut reached = BTreeSet::new();
    for top in &tops {
        reach(&nodes, *top, &mut reached);
    }
    for id in &hidden {
        if let Some(node) = nodes.get_mut(id) {
            node.set_hidden();
        }
    }
    // A part inside a status, such as a kept error's ×, would take its live
    // setting and be announced beside it (section 7, rule 33).
    let inside: Vec<NodeId> = nodes
        .values()
        .filter(|node| node.role() == Role::Status)
        .flat_map(|node| node.children().to_vec())
        .collect();
    for id in inside {
        if let Some(node) = nodes.get_mut(&id).filter(|node| node.role() != Role::Status) {
            node.set_live(Live::Off);
        }
    }
    // A relation names only a node the tree holds in the end: one into an
    // overlay that is not reported goes (section 7, rule 13).
    for id in &reached {
        let Some(node) = nodes.get_mut(id) else {
            continue;
        };
        if node.controls().iter().any(|target| !reached.contains(target)) {
            let kept: Vec<NodeId> = node
                .controls()
                .iter()
                .copied()
                .filter(|t| reached.contains(t))
                .collect();
            if kept.is_empty() {
                node.clear_controls();
            } else {
                node.set_controls(kept);
            }
        }
        if node
            .active_descendant()
            .is_some_and(|target| !reached.contains(&target))
        {
            node.clear_active_descendant();
        }
    }
    let root = NodeId(ids.number(&window_id()));
    let mut window = Node::new(Role::Window);
    window.set_label(title);
    window.set_children(tops);
    let shown = |id: &NodeId| reached.contains(id) && !hidden.contains(id);
    let named = |id: &UiId| ids.lookup(id).map(NodeId).filter(shown);
    // Focus: within the overlay that owns the input, on its part with the
    // runtime's focus, else the overlay itself (rule 27). Otherwise a text
    // field with the focus; then the node the app says the keys act on;
    // then the runtime's focus; else the window.
    let runtime = access.focus.filter(shown);
    let focus = match &owner {
        Some(owner) => runtime
            .filter(|node| ids.id(node.0).is_some_and(|id| within(id, owner)))
            .or_else(|| named(owner)),
        None if field_focused => runtime,
        None => app_focus.as_ref().and_then(named).or(runtime),
    }
    .unwrap_or(root);
    let mut list: Vec<(NodeId, Node)> = Vec::with_capacity(reached.len() + 1);
    list.push((root, window));
    for id in order {
        if reached.contains(&id)
            && let Some(node) = nodes.remove(&id)
        {
            list.push((id, node));
        }
    }
    // The table keeps only what this tree holds, so an element gone gets
    // a new ID if its UI ID comes back (section 4, rule 4).
    for (id, _) in &list {
        if let Some(ui) = ids.id(id.0).cloned() {
            ids.number(&ui);
        }
    }
    ids.retain_seen();
    let mut info = TreeInfo::new(root);
    info.toolkit_name = Some("Kudelma".into());
    let whole = TreeUpdate {
        nodes: list,
        tree: Some(info),
        tree_id: TreeId::ROOT,
        focus,
    };
    (whole, held)
}

/// Adds every node inside `id` to `hidden`, and to `held`: the first
/// level as `hold`, what is deeper as kept.
fn mark_inside(nodes: &BTreeMap<NodeId, Node>, id: NodeId, hidden: &mut BTreeSet<NodeId>, held: &mut Held, hold: Hold) {
    let Some(node) = nodes.get(&id) else { return };
    for child in node.children() {
        hidden.insert(*child);
        held.insert(*child, hold);
        mark_inside(nodes, *child, hidden, held, Hold::Kept);
    }
}

/// `node` with the reading of `known`, the node as last sent: what a live
/// value changes and a held node keeps (section 7, rule 7). That is its
/// label (a readout's text), value, number and its range, description,
/// and toggled state (a light or a switch), and whether it is hidden: a
/// node deep inside a panel below the input layer is hidden by its sent
/// hidden ancestor, so it is not sent again for that. Its bounds,
/// actions, relations, and children are `node`'s.
fn with_reading(node: &Node, known: &Node) -> Node {
    let mut held = node.clone();
    match known.label() {
        Some(label) => held.set_label(label),
        None => held.clear_label(),
    }
    match known.value() {
        Some(value) => held.set_value(value),
        None => held.clear_value(),
    }
    match known.numeric_value() {
        Some(number) => held.set_numeric_value(number),
        None => held.clear_numeric_value(),
    }
    match known.min_numeric_value() {
        Some(min) => held.set_min_numeric_value(min),
        None => held.clear_min_numeric_value(),
    }
    match known.max_numeric_value() {
        Some(max) => held.set_max_numeric_value(max),
        None => held.clear_max_numeric_value(),
    }
    match known.description() {
        Some(description) => held.set_description(description),
        None => held.clear_description(),
    }
    match known.toggled() {
        Some(toggled) => held.set_toggled(toggled),
        None => held.clear_toggled(),
    }
    if known.is_hidden() {
        held.set_hidden();
    } else {
        held.clear_hidden();
    }
    held
}

/// Adds `id` and every node inside it to `reached`.
fn reach(nodes: &BTreeMap<NodeId, Node>, id: NodeId, reached: &mut BTreeSet<NodeId>) {
    if !reached.insert(id) {
        return;
    }
    if let Some(node) = nodes.get(&id) {
        for child in node.children() {
            reach(nodes, *child, reached);
        }
    }
}

/// What the screen reader was last sent, so the next update holds only the
/// nodes that changed (section 7, rule 7).
#[derive(Debug, Default)]
struct Sent {
    /// Every node as last sent, by node ID.
    nodes: BTreeMap<NodeId, Node>,
    /// The node that had focus.
    focus: Option<NodeId>,
    /// What each custom element's parts were made from when last sent, and
    /// the input layer and owner then, which decide what is hidden: a send
    /// with both the same leaves those parts out of its diff.
    parts: BTreeMap<UiId, crate::window::order::PartKey>,
    /// The input layer and the owner overlay at the last send.
    input: Option<(Layer, Option<UiId>)>,
}

impl Sent {
    /// True when the screen reader has a node `id` that is not `node`. A
    /// node it never had is new, not changed.
    fn changed(&self, id: NodeId, node: &Node) -> bool {
        self.nodes.get(&id).is_some_and(|known| known != node)
    }

    /// The part of `whole` that differs from what was last sent, or `None`
    /// when nothing does. A node in `held` that the screen reader had keeps
    /// what it was last sent: a frozen one is sent hidden once, a kept one
    /// not at all, so a covered meter's readings wait until it shows. Its
    /// children follow the tree even so, so every node an update adds has
    /// its parent there too. The
    /// first update holds every node and names the root.
    fn changes(&mut self, whole: &TreeUpdate, held: &Held, unchanged: &BTreeSet<NodeId>) -> Option<TreeUpdate> {
        let first = self.nodes.is_empty();
        let mut nodes = Vec::new();
        for (id, node) in &whole.nodes {
            // What the screen reader has already, made from the same parts:
            // nothing to compare (`AccessTree::send`).
            if !first && unchanged.contains(id) && self.nodes.contains_key(id) {
                continue;
            }
            NODES_DIFFED.fetch_add(1, Ordering::Relaxed);
            let known = self.nodes.get(id);
            // A held node keeps only the reading it was last sent: the rest
            // (bounds, actions, relations, children) is the current node's, so a screen reader never meets a place or a relation
            // that is gone (section 7, rule 7).
            let node = match (held.get(id), known) {
                (Some(Hold::Kept), Some(known)) => with_reading(node, known),
                (Some(Hold::Frozen), Some(known)) => {
                    let mut frozen = with_reading(node, known);
                    frozen.set_hidden();
                    frozen
                }
                _ => node.clone(),
            };
            if known == Some(&node) {
                continue;
            }
            self.nodes.insert(*id, node.clone());
            nodes.push((*id, node));
        }
        // A node that is gone leaves with its parent's new list of children.
        let shown: BTreeSet<NodeId> = whole.nodes.iter().map(|(id, _)| *id).collect();
        self.nodes.retain(|id, _| shown.contains(id));
        let moved = self.focus != Some(whole.focus);
        self.focus = Some(whole.focus);
        if nodes.is_empty() && !moved {
            return None;
        }
        Some(TreeUpdate {
            nodes,
            tree: if first { whole.tree.clone() } else { None },
            tree_id: whole.tree_id,
            focus: whole.focus,
        })
    }
}

#[cfg(test)]
mod tests;
