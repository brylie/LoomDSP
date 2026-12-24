//! A custom element's accessibility nodes, and a screen reader's actions
//! on them (ui-layer.md, section 9, rule 3).
//!
//! The element gives a node for each part inside it a user can reach, by a
//! path under its UI ID. A part whose path is under another part's goes
//! inside that one in the tree, as UI IDs nest (section 4). The runtime
//! builds them outside `update`, which holds the app mutably, and keeps
//! them until the next build: after a layout that made or moved the
//! element, after an event or tick that said they changed, or after a turn
//! in which the element's access version moved. A frame builds none, so an
//! element that animates costs the tree nothing. Node IDs are given when
//! the tree is sent, from the app's one table, so none is kept here and
//! none is reused.

use super::{Customs, Out};
use crate::access::{Access, Action};
use crate::app::App;
use crate::draw::Panels;
use kudelma_ui_core::{IdKey, Rect, UiId};

/// The nodes a custom element gives for its parts ([`Custom::access`](super::Custom::access)).
#[derive(Debug, Default)]
pub struct CustomNodes {
    nodes: Vec<CustomNode>,
}

impl CustomNodes {
    /// Adds a node for the part at `path` under the element, with `access`
    /// and `bounds` in window logical pixels. Add a part after the part it
    /// is inside, in the element's own focus order.
    pub fn add(
        &mut self,
        path: impl IntoIterator<Item = impl Into<IdKey>>,
        access: Access,
        bounds: Rect,
    ) -> &mut CustomNode {
        self.nodes.push(CustomNode {
            path: path.into_iter().map(Into::into).collect(),
            access,
            bounds,
            focusable: false,
            text: None,
            stands_in_for: None,
            held_in: None,
        });
        self.nodes.last_mut().expect("a node was just added")
    }

    /// The parts as AccessKit nodes under the element `owner`, numbered
    /// from `ids` as the runtime numbers them, with bounds in physical
    /// pixels at `scale` and cut by no clip, and every relation kept: for
    /// an app's test that checks what its element gives, with no runtime.
    /// Each comes with its children set; the parts no other part holds
    /// come first in the second list, in order.
    pub fn kit_nodes(
        &self,
        owner: &UiId,
        ids: &mut kudelma_ui_core::IdTable,
        scale: f32,
    ) -> (Vec<(accesskit::NodeId, accesskit::Node)>, Vec<accesskit::NodeId>) {
        let parts = crate::window::order::part_nodes(owner, &self.nodes, &[], &|_| true, ids, scale);
        let tops = parts.iter().filter(|part| part.top).map(|part| part.id).collect();
        let nodes = parts
            .into_iter()
            .map(|part| {
                let mut node = part.node;
                if !part.children.is_empty() {
                    node.set_children(part.children);
                }
                (part.id, node)
            })
            .collect();
        (nodes, tops)
    }

    /// Where the part at `path` is, as it was added, in window logical
    /// pixels and not cut by any clip: for an app that finds a part by its
    /// UI ID without a tree, as a control channel's `locate` does. `None`
    /// when no part has that path.
    pub fn bounds_of(&self, path: &[IdKey]) -> Option<Rect> {
        self.nodes.iter().find(|node| node.path == path).map(|node| node.bounds)
    }
}

/// One part's node, as an element gave it.
#[derive(Debug, Clone, PartialEq)]
pub struct CustomNode {
    path: Vec<IdKey>,
    access: Access,
    bounds: Rect,
    focusable: bool,
    text: Option<NodeText>,
    /// The part it takes the place of while it shows, by path.
    stands_in_for: Option<Vec<IdKey>>,
    /// The part that holds it, by path, where its own path does not say.
    held_in: Option<Vec<IdKey>>,
}

/// The text of a part that is a text field, as a screen reader is told
/// it (section 7, rule 10): the text, and its selection, in characters.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct NodeText {
    /// What it holds.
    pub(crate) text: String,
    /// Where the selection starts, in characters.
    pub(crate) anchor: usize,
    /// Where the caret is, in characters.
    pub(crate) caret: usize,
}

impl CustomNode {
    /// Says a user can put the focus on the part, so its node offers
    /// Focus: the element takes it in [`Custom::focus_inner`](super::Custom::focus_inner).
    pub fn focusable(&mut self) -> &mut Self {
        self.focusable = true;
        self
    }

    /// Says the part is a text field holding `text`, with its selection
    /// from `anchor` to `caret`, both in bytes on character boundaries, as
    /// the element's editor keeps them. Its node gets the text as its value
    /// and its text runs, so a screen reader can move through it, with the
    /// selection in them (section 7, rule 10). The runs are a runtime
    /// field's: each at most 255 characters, keyed under the part's path
    /// by `run` and their index, one line long and linked to their
    /// neighbours. A character is one `char`, the unit the element's
    /// editor moves over. A position that is no character boundary counts
    /// from the boundary before it. The element offers the text actions it
    /// takes on its [`Access`]; [`AccessValue::Selection`] then carries a
    /// selection a screen reader sets, in characters of the whole text.
    pub fn text_field(&mut self, text: impl Into<String>, anchor: usize, caret: usize) -> &mut Self {
        let text = text.into();
        let chars = |at: usize| {
            let mut at = at.min(text.len());
            while !text.is_char_boundary(at) {
                at -= 1;
            }
            text[..at].chars().count()
        };
        let (anchor, caret) = (chars(anchor), chars(caret));
        self.text = Some(NodeText { text, anchor, caret });
        self
    }

    /// Says the part takes the place of the part at `path` while it shows,
    /// as a value editor takes its control's: that part keeps its node ID
    /// meanwhile, so the focus and a screen reader's place come back to the
    /// same node when it shows again (section 4, rule 4; section 7,
    /// rule 10).
    pub fn stands_in_for(&mut self, path: impl IntoIterator<Item = impl Into<IdKey>>) -> &mut Self {
        self.stands_in_for = Some(path.into_iter().map(Into::into).collect());
        self
    }

    /// Says the part at `path`, added earlier, holds this one in the tree,
    /// though its own path is not under it: for a group a part can join
    /// and leave while it keeps its UI ID, as a widget does when it moves
    /// between the frames of a panel. An empty path is the element itself.
    /// With no such part, its own path says.
    pub fn held_in(&mut self, path: impl IntoIterator<Item = impl Into<IdKey>>) -> &mut Self {
        self.held_in = Some(path.into_iter().map(Into::into).collect());
        self
    }

    /// The path of the part it said holds it, if it said.
    pub(crate) fn holder(&self) -> Option<&[IdKey]> {
        self.held_in.as_deref()
    }

    /// The path of the part it takes the place of, if it stands in for one.
    pub(crate) fn stand_in_for(&self) -> Option<&[IdKey]> {
        self.stands_in_for.as_deref()
    }

    /// Its text, when it is a text field.
    pub(crate) fn text(&self) -> Option<&NodeText> {
        self.text.as_ref()
    }

    /// Its path under the element's UI ID.
    pub(crate) fn path(&self) -> &[IdKey] {
        &self.path
    }

    /// What it is to a screen reader.
    pub(crate) fn access(&self) -> &Access {
        &self.access
    }

    /// Where it is, in window logical pixels.
    pub(crate) fn bounds(&self) -> Rect {
        self.bounds
    }

    /// True when the focus can go on it: it asked to be focusable and is
    /// not turned off, by the same rule as any element (section 6, rule
    /// 2), so a turned-off part offers no Focus.
    pub(crate) fn is_focusable(&self) -> bool {
        crate::layout::is_stop(self.focusable, false, Some(&self.access))
    }
}

/// A screen reader's request on a custom element's node: what to do, and
/// the value to set, for [`Action::SetValue`].
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub struct AccessRequest {
    /// What to do.
    pub action: Action,
    /// The value to set, when the request carries one.
    pub value: Option<AccessValue>,
}

/// The value a screen reader asks to set.
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub enum AccessValue {
    /// A number, as on a slider.
    Number(f64),
    /// Text.
    Text(String),
    /// A text field's new selection, for [`Action::SetTextSelection`] on a
    /// part given as a [text field](CustomNode::text_field): from `anchor`
    /// to `caret`, in characters of its text.
    Selection {
        /// Where the selection starts.
        anchor: usize,
        /// Where the caret goes.
        caret: usize,
    },
}

impl AccessRequest {
    /// The request for AccessKit's `request` on the part `part`, or `None`
    /// when it is not an element's own to carry out. `id_of` gives a node's
    /// UI ID, so a selection is read only in the runs of the part asked, as
    /// characters of its whole text. A selection in any other node is stale
    /// or foreign, and carries no value.
    pub(crate) fn from_kit(
        request: &accesskit::ActionRequest,
        part: &UiId,
        id_of: impl Fn(accesskit::NodeId) -> Option<UiId>,
    ) -> Option<Self> {
        let action = Action::from_kit(request.action)?;
        let value = match &request.data {
            Some(accesskit::ActionData::NumericValue(number)) => Some(AccessValue::Number(*number)),
            Some(accesskit::ActionData::Value(text)) => Some(AccessValue::Text(text.to_string())),
            Some(accesskit::ActionData::SetTextSelection(selection)) => {
                let at = |position: accesskit::TextPosition| {
                    let run = crate::field::run_index(part, &id_of(position.node)?)?;
                    Some(run * crate::field::RUN_CHARACTERS + position.character_index)
                };
                at(selection.anchor)
                    .zip(at(selection.focus))
                    .map(|(anchor, caret)| AccessValue::Selection { anchor, caret })
            }
            _ => None,
        };
        Some(Self { action, value })
    }
}

impl<A: App> Customs<A> {
    /// The element whose node `id` is, and the path under it: its own node
    /// with an empty path, or a part's.
    fn node_owner<'a>(&self, id: &'a UiId) -> Option<(UiId, &'a [IdKey])> {
        if self.is_custom(id) {
            return Some((id.clone(), &[]));
        }
        let owner = self.owner_of(id)?.clone();
        let rest = &id.keys()[owner.keys().len()..];
        Some((owner, rest))
    }

    /// Asks the element `id` to carry out `request` on its node at `rest`.
    fn access_action(&mut self, app: &A, id: &UiId, rest: &[IdKey], request: &AccessRequest) -> bool {
        let Some(state) = self.elements.get_mut(id).and_then(|hosted| hosted.state.as_deref_mut()) else {
            return false;
        };
        let mut out = Out {
            sent: &mut self.sent,
            redraw: &mut self.redraw,
            nodes_changed: &mut self.nodes_changed,
        };
        state.access_action(app, rest, request, &mut out)
    }

    /// True when a build outside a turn changed the nodes since the last
    /// call, which forgets it.
    pub(crate) fn take_nodes_reported(&mut self) -> bool {
        std::mem::take(&mut self.nodes_reported)
    }

    /// True when a build outside a turn changed the nodes and no turn has
    /// told the app yet.
    pub(crate) fn nodes_reported(&self) -> bool {
        self.nodes_reported
    }
}

impl<A: App> Panels<'_, A> {
    /// Builds the nodes of each custom element that needs it, and drops
    /// those of elements that are gone. Returns true when what the tree
    /// holds changed, so the app hears of it ([`App::access_changed`]).
    ///
    /// An element builds at once when its access version or its bounds
    /// moved, or an event said its nodes changed. When only its live
    /// version moved, it builds when [`LIVE_INTERVAL`](super::LIVE_INTERVAL)
    /// has passed since its last build for live values, at `now`, the
    /// turn's moment; sooner, the change waits, and the element's schedule
    /// wakes the loop when it is due, so the last value is always built. A
    /// build after a layout, with no moment, never builds for live values
    /// alone (section 7, rule 7).
    pub(crate) fn build_custom_nodes(&mut self, now: Option<std::time::Instant>) -> bool {
        let force = std::mem::take(&mut self.customs.nodes_changed);
        let before = self.window.custom_nodes.len();
        let customs = &*self.customs;
        self.window.custom_nodes.retain(|id, _| customs.is_custom(id));
        self.window.custom_generation.retain(|id, _| customs.is_custom(id));
        self.window
            .part_cache
            .borrow_mut()
            .retain(|id, _| customs.is_custom(id));
        let mut changed = self.window.custom_nodes.len() != before;
        let panics = self.window.panics_on_mistakes();
        for (id, hosted) in &mut self.customs.elements {
            let Some(state) = hosted.state.as_deref() else {
                continue;
            };
            let version = state.access_version(self.app);
            let live = state.live_version(self.app);
            let structure = force || hosted.built != Some((version, hosted.bounds));
            let live_moved = hosted.live.map(|(built, _)| built) != Some(live);
            if !structure && live_moved {
                // Only live values moved: build if the cap allows it now,
                // else wait for it (`Customs::schedule`).
                let last = hosted.live.and_then(|(_, at)| at);
                match now {
                    Some(now) if last.is_none_or(|at| now >= at + super::LIVE_INTERVAL) => {}
                    Some(_) => {
                        let at = last.expect("a moment to wait from") + super::LIVE_INTERVAL;
                        hosted.live_due = Some(at);
                        continue;
                    }
                    // A layout's build waits for the next turn.
                    None => continue,
                }
            }
            if !structure && !live_moved {
                // A live value that moved back to what was built needs no
                // build: a wait for it is dropped, so no turn wakes for a
                // deadline that would build nothing (`live_version` need
                // not only grow, as a light's reading does not).
                hosted.live_due = None;
                // A debug build checks the element told the truth: nodes
                // that follow the app's model, with a version that does
                // not, would give a screen reader stale names and values.
                if panics {
                    let mut nodes = CustomNodes::default();
                    state.access(self.app, hosted.bounds, &mut nodes);
                    assert!(
                        self.window
                            .custom_nodes
                            .get(id)
                            .is_some_and(|built| *built == nodes.nodes),
                        "a custom element's nodes changed but access_version did not: return a new version \
                         when the model they read changes, or call out.nodes_changed()"
                    );
                }
                continue;
            }
            hosted.built = Some((version, hosted.bounds));
            // A build after a layout keeps the moment of the last live
            // build, so the cap still counts from it.
            let at = now.or_else(|| hosted.live.and_then(|(_, at)| at));
            hosted.live = Some((live, at));
            hosted.live_due = None;
            self.counts.custom_node_builds += 1;
            let mut nodes = CustomNodes::default();
            state.access(self.app, hosted.bounds, &mut nodes);
            self.window.custom_problems.retain(|(part, _)| !part.is_under(id));
            // An element with parts says what it is, so its parts sit in a
            // node a screen reader can name (section 9, rule 2).
            if !nodes.nodes.is_empty() && self.window.access_of(id).is_none() {
                let problem = crate::access::Problem::PartsWithoutAccess;
                assert!(!panics, "a custom element {id} breaks a rule: {problem}");
                self.window.custom_problems.push((id.clone(), problem));
            }
            for node in &nodes.nodes {
                let part = node.path.iter().cloned().fold(id.clone(), UiId::with);
                let problem = if node.path.is_empty() {
                    Some(crate::access::Problem::NoKey)
                } else {
                    node.access.problem(node.is_focusable())
                };
                if let Some(problem) = problem {
                    assert!(!panics, "a node {part} of a custom element breaks a rule: {problem}");
                    self.window.custom_problems.push((part, problem));
                }
            }
            if self.window.custom_nodes.get(id) != Some(&nodes.nodes) {
                self.window.custom_nodes.insert(id.clone(), nodes.nodes);
                *self.window.custom_generation.entry(id.clone()).or_insert(0) += 1;
                if structure {
                    changed = true;
                } else {
                    // Only live values moved: a live change, which the
                    // tree's cap paces as it does the live value table's,
                    // not a change that builds the tree at once (section
                    // 7, rule 7).
                    self.window.live.touch();
                }
            }
        }
        changed
    }

    /// Builds the custom elements' nodes after a layout, outside a turn: a
    /// change is told to the app on the next turn, which the waker wakes.
    pub(crate) fn build_custom_nodes_later(&mut self) {
        if self.build_custom_nodes(None) {
            self.customs.nodes_reported = true;
        }
    }

    /// Gives a screen reader's `request` on the node with UI ID `id` to the
    /// custom element it belongs to. `None` when `id` is no custom
    /// element's node, or the element does not carry it out, so the
    /// request goes on to the app. `Some(false)` when the element does not
    /// take input now, the element gave no node at that path, or the node
    /// does not offer the action or is off: the request is used up and
    /// changes nothing (section 5, rule 3; section 7, rule 22).
    pub(crate) fn custom_action(&mut self, id: &UiId, request: &AccessRequest) -> Option<bool> {
        let (owner, rest) = self.customs.node_owner(id)?;
        let input = crate::runtime::in_input_layer(self.window, self.app, &owner);
        let access = if rest.is_empty() {
            self.window.access_of(&owner)
        } else {
            // A path under the element that it gave no node for names
            // nothing a screen reader was told of, as a stale request does:
            // it is used up and changes nothing (section 9, rule 3).
            let node = self
                .window
                .custom_nodes
                .get(&owner)
                .and_then(|nodes| nodes.iter().find(|node| node.path == rest))
                .map(CustomNode::access);
            match node {
                Some(access) => Some(access),
                None => return Some(false),
            }
        };
        let offered = access.is_some_and(|access| access.offers(request.action) && !access.is_disabled());
        if !offered || !input {
            return Some(false);
        }
        self.customs
            .access_action(self.app, &owner, rest, request)
            .then_some(false)
    }
}

#[cfg(test)]
mod tests;
