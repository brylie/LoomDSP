//! The window's focus order and its accessibility nodes (ui-layer.md,
//! section 6, rule 2, and section 7).
//!
//! **The focus order** is the reading order:
//!
//! 1. by layer, from the top: the question, then the overlays, the panels,
//!    and the canvas;
//! 2. inside a layer, root panel by root panel in the order a reader meets
//!    them, by where each one's first focus stop is: the higher first, and
//!    where two are level (their first stops overlap from top to bottom),
//!    the one further left, then the view's order. Draw order is not used,
//!    because what is drawn on top is not what is read first;
//! 3. inside a panel, its elements in the order it builds them, with the
//!    panel in a slot at the slot's place in that order.
//!
//! Every radio is a focus stop, so a press or an arrow can focus any of
//! them, but **Tab meets a radio group once** (section 6, rule 9): on the
//! focused radio while the focus is in the group, otherwise on the chosen
//! one, or the first when none is chosen ([`Window::tab_stops`]).
//!
//! **The nodes** nest as the elements do: an element's node holds the
//! nodes of the accessed elements inside it, and a slot's panel's nodes go
//! in the node around the slot.

use super::Window;
use crate::field::run_id;
use crate::focus::AccessNodes;
use crate::radio::{RadioPart, group_around};
use crate::view::Layer;
use crate::widget::Widget;
use accesskit::{Node, NodeId};
use loom_ui_core::{IdTable, Point, Rect, UiId};

/// A panel's contributions to reading order. A rebuilt status label can
/// change without dropping the order of a different panel's thousands of stops.
#[derive(PartialEq, Eq)]
pub(super) enum FocusPart {
    Stop(UiId, bool, Option<(RadioPart, Option<usize>)>),
    Slot(UiId),
}

/// The stops and slots a layout contributes, in reading order.
pub(super) fn focus_parts(layout: &crate::Layout) -> Vec<FocusPart> {
    let mut parts = Vec::new();
    for record in layout.records() {
        if record.focusable
            && let Some(id) = &record.id
        {
            let radio = match &record.widget {
                Some(Widget::Radio(part)) => Some((*part, group_around(layout.records(), record.parent))),
                _ => None,
            };
            parts.push(FocusPart::Stop(id.clone(), record.skipped_by_tab, radio));
        }
        if let Some(slot) = &record.slot {
            parts.push(FocusPart::Slot(slot.clone()));
        }
    }
    parts
}

impl Window {
    /// Works the focus order out again, after a layout.
    pub(super) fn order_stops(&mut self) {
        let mut roots: Vec<(Layer, Option<Rect>, usize, &UiId)> = self
            .order
            .iter()
            .enumerate()
            // A root this layout did not place, such as one under an
            // element that is gone, shows nothing, so it has no stops and
            // focus inside it falls back (section 6, rule 4).
            .filter(|(_, key)| self.records[*key].parent.is_none() && self.drawn.contains(key))
            .map(|(place, key)| {
                // A stop Tab passes over does not place its panel in the
                // order Tab follows.
                let first = self.first_tab_stop(key).and_then(|stop| self.bounds(stop));
                (self.records[key].layer, first, place, key)
            })
            .collect();
        // The top layer first, then by the top of each first stop, then the
        // view's order. A panel with no stops adds nothing, wherever it sorts.
        roots.sort_by(|a, b| {
            let top = |first: Option<Rect>| first.map_or(f32::MAX, |first| first.y);
            b.0.cmp(&a.0).then(top(a.1).total_cmp(&top(b.1))).then(a.2.cmp(&b.2))
        });
        // Then each line of level panels, left to right: a panel is level
        // with the first of the line when their first stops overlap from
        // top to bottom, so a stop one pixel lower does not read first.
        let mut start = 0;
        while start < roots.len() {
            let (layer, first) = (roots[start].0, roots[start].1);
            let end = start
                + roots[start..]
                    .iter()
                    .take_while(|root| root.0 == layer && level(first, root.1))
                    .count();
            roots[start..end].sort_by(|a, b| {
                let left = |first: Option<Rect>| first.map_or(f32::MAX, |first| first.x);
                left(a.1).total_cmp(&left(b.1)).then(a.2.cmp(&b.2))
            });
            start = end.max(start + 1);
        }
        let keys: Vec<UiId> = roots.into_iter().map(|(_, _, _, key)| key.clone()).collect();
        // Geometry can change the roots' order. Within each root the stops
        // follow element and slot order, which only change on a rebuild.
        if self.focus_roots.as_ref() == Some(&keys) {
            return;
        }
        let mut stops = Vec::new();
        for key in &keys {
            self.panel_stops(key, &mut stops);
        }
        self.groups = stops
            .iter()
            .map(|stop| {
                let panel = self.panel_of(stop)?;
                let layout = &self.records[panel].layout;
                let record = &layout.records()[layout.index_of(stop)?];
                match &record.widget {
                    Some(Widget::Radio(RadioPart::Radio { selected })) => {
                        let group = group_around(layout.records(), record.parent)?;
                        Some((panel.clone(), group, *selected))
                    }
                    _ => None,
                }
            })
            .collect();
        self.skipped_by_tab = stops.iter().filter(|stop| self.tab_skips(stop)).cloned().collect();
        self.stops = stops;
        self.focus_roots = Some(keys);
    }

    /// Whether Tab passes over the stop `id`, as last laid out
    /// ([`crate::Element::focus_target`]).
    pub(crate) fn skipped_by_tab(&self, id: &UiId) -> bool {
        self.skipped_by_tab.contains(id)
    }

    /// Whether the stop `id` is one Tab passes over, by its record
    /// ([`crate::Element::focus_target`]).
    fn tab_skips(&self, id: &UiId) -> bool {
        self.panel_of(id).is_some_and(|panel| {
            let layout = &self.records[panel].layout;
            layout
                .index_of(id)
                .is_some_and(|at| layout.records()[at].skipped_by_tab)
        })
    }

    /// The stops Tab moves among, in focus order, with `focus` the element
    /// that has it: every stop, with each radio group's radios but one
    /// left out (section 6, rule 9). That one is the focused radio while
    /// the focus is in the group, else the chosen one, else the first.
    pub(crate) fn tab_stops(&self, focus: Option<&UiId>) -> Vec<&UiId> {
        let group_of = |at: usize| self.groups.get(at).cloned().flatten();
        let focused = focus.and_then(|focus| self.stops.iter().position(|stop| stop == focus));
        let focused_group = focused.and_then(group_of).map(|(panel, group, _)| (panel, group));
        self.stops
            .iter()
            .enumerate()
            // A stop Tab passes over is left out, unless it has the focus,
            // so a step from it goes on to the stop after it.
            .filter(|(_, stop)| focus == Some(*stop) || !self.skipped_by_tab.contains(stop))
            .filter(|(at, _)| {
                let Some((panel, group, selected)) = group_of(*at) else {
                    return true;
                };
                let same = |other: usize| group_of(other).is_some_and(|(p, g, _)| p == panel && g == group);
                if focused_group.as_ref() == Some(&(panel.clone(), group)) {
                    return Some(*at) == focused;
                }
                let any_chosen = (0..self.stops.len()).any(|other| same(other) && group_of(other).is_some_and(|g| g.2));
                if any_chosen {
                    selected
                } else {
                    (0..*at).all(|other| !same(other))
                }
            })
            .map(|(_, stop)| stop)
            .collect()
    }

    /// The radio after the one with UI ID `id` in its group, or before it
    /// when `back` is set, wrapping at the ends, among the radios that are
    /// stops (a turned-off one is passed over). `None` when `id` is no
    /// radio in a group.
    pub(crate) fn radio_step(&self, id: &UiId, back: bool) -> Option<UiId> {
        let at = self.stops.iter().position(|stop| stop == id)?;
        let (panel, group, _) = self.groups.get(at).cloned().flatten()?;
        let radios: Vec<&UiId> = self
            .stops
            .iter()
            .enumerate()
            .filter(|(other, _)| {
                self.groups
                    .get(*other)
                    .cloned()
                    .flatten()
                    .is_some_and(|(p, g, _)| p == panel && g == group)
            })
            .map(|(_, stop)| stop)
            .collect();
        let here = radios.iter().position(|radio| *radio == id)?;
        let count = radios.len();
        let next = if back {
            (here + count - 1) % count
        } else {
            (here + 1) % count
        };
        Some(radios[next].clone())
    }

    /// Adds the focus stops of the panel keyed `key` to `stops`, in build
    /// order, with each slot's panel at the slot's place.
    fn panel_stops(&self, key: &UiId, stops: &mut Vec<UiId>) {
        let Some(record) = self.records.get(key) else {
            return;
        };
        let mut slot = 0;
        for element in record.layout.records() {
            if element.focusable
                && let Some(id) = &element.id
            {
                stops.push(id.clone());
            }
            if let Some(child) = &element.slot {
                if self.records.get(child).is_some_and(|held| held.held_by(key, slot)) {
                    self.panel_stops(child, stops);
                }
                slot += 1;
            }
        }
    }

    /// The focus stops in focus order, as last laid out.
    pub(crate) fn stops(&self) -> &[UiId] {
        &self.stops
    }

    /// The focus stop a press at `point` focuses, among the panels of the
    /// layers `keep` allows, tried as [`Window::hit_in`] tries them. `None`
    /// when no panel takes the point; `Some(None)` when one takes it and no
    /// stop is there.
    pub(crate) fn focus_at_in(&self, point: Point, keep: impl Fn(Layer) -> bool) -> Option<Option<&UiId>> {
        self.first_taker(point, |record, inside| {
            keep(record.layer).then(|| record.layout.focus_at(inside)).flatten()
        })
    }

    /// The panel that holds the element with UI ID `id`: the one whose key
    /// starts the ID, the longest such key if several do.
    pub(crate) fn panel_of(&self, id: &UiId) -> Option<&UiId> {
        self.records
            .keys()
            .filter(|key| id == *key || id.is_under(key))
            .max_by_key(|key| key.keys().len())
    }

    /// The element that takes `key` before the element with UI ID `id`:
    /// the nearest on or around it that names the key
    /// ([`Element::takes_first`](crate::Element::takes_first)), in its panel.
    pub(crate) fn takes_first(&self, id: &UiId, key: loom_ui_core::Key) -> Option<&UiId> {
        let panel = self.panel_of(id)?;
        self.records[panel].layout.takes_first(id, key)
    }

    /// What the element with UI ID `id` is to a screen reader, as last
    /// laid out.
    pub(crate) fn access_of(&self, id: &UiId) -> Option<&crate::access::Access> {
        let panel = self.panel_of(id)?;
        self.records[panel]
            .layout
            .records()
            .iter()
            .find(|element| element.id.as_ref() == Some(id))?
            .access
            .as_ref()
    }

    /// The widget with UI ID `id`, one of the runtime's own kinds, and
    /// where it is in the window, as last laid out: `None` for any other
    /// element.
    pub(crate) fn widget_of(&self, id: &UiId) -> Option<(crate::widget::Widget, loom_ui_core::Rect)> {
        let panel = self.panel_of(id)?;
        let widget = self.records[panel]
            .layout
            .records()
            .iter()
            .find(|element| element.id.as_ref() == Some(id))?
            .widget
            .clone()?;
        Some((widget, self.bounds(id)?))
    }

    /// What the select with UI ID `id` shows, where it is in the window,
    /// and what of it shows, as last laid out: `None` for any other
    /// element.
    pub(crate) fn select_of(&self, id: &UiId) -> Option<(crate::select::Select, loom_ui_core::Rect, bool)> {
        let panel = self.panel_of(id)?;
        let record = &self.records[panel];
        let element = record
            .layout
            .records()
            .iter()
            .find(|element| element.id.as_ref() == Some(id))?;
        let crate::widget::Widget::Select(select) = element.widget.as_ref()? else {
            return None;
        };
        let select = (**select).clone();
        // Scrolled out of view: nothing of it is left once it is cut by the
        // clip around it in its panel, then by its panel's own clip in the
        // window, as in a slot a container scrolled away. Both cuts go on one
        // rectangle, so two clips that each overlap it but not each other
        // leave nothing.
        let bounds = self.bounds(id)?;
        let shows = shows_through(element.bounds, element.clip, record.origin, record.clip);
        Some((select, bounds, shows))
    }

    /// Whether the panel that holds the element with UI ID `id` has it in
    /// its current layout, with a node: false for an element a rebuild
    /// removed before the next layout drops what the window keeps for it.
    pub(crate) fn has_node(&self, id: &UiId) -> bool {
        self.panel_of(id)
            .is_some_and(|panel| self.records[panel].layout.has_node(id))
    }

    /// The content box of the element with UI ID `id`, in the window: its
    /// panel's place added to the box inside its border and padding.
    pub(crate) fn content_of(&self, id: &UiId) -> Option<loom_ui_core::Rect> {
        let panel = self.panel_of(id)?;
        let record = &self.records[panel];
        let element = record
            .layout
            .records()
            .iter()
            .find(|element| element.id.as_ref() == Some(id))?;
        let content = element.content;
        Some(loom_ui_core::Rect::new(
            loom_ui_core::Point::new(record.origin.x + content.x, record.origin.y + content.y),
            loom_ui_core::Size::new(content.width, content.height),
        ))
    }

    /// The layer of the panel that holds the element with UI ID `id`.
    pub(crate) fn layer_of(&self, id: &UiId) -> Option<Layer> {
        self.panel_of(id).map(|panel| self.records[panel].layer)
    }

    /// The first focus stop of the panel keyed `panel`, or of the panels in
    /// its slots, in focus order.
    pub(crate) fn first_stop_in(&self, panel: &UiId) -> Option<UiId> {
        let mut stops = Vec::new();
        self.panel_stops(panel, &mut stops);
        // Only a stop in the window's order: a panel that is not drawn has
        // none to give.
        stops
            .into_iter()
            .find(|stop| self.stops.contains(stop) && !self.skipped_by_tab.contains(stop))
    }

    /// Finds the first stop Tab can reach in build order, descending into
    /// a slot before visiting the elements after it.
    fn first_tab_stop(&self, panel: &UiId) -> Option<&UiId> {
        let record = self.records.get(panel)?;
        let mut slot = 0;
        for element in record.layout.records() {
            if element.focusable
                && !element.skipped_by_tab
                && let Some(id) = &element.id
            {
                return Some(id);
            }
            if let Some(child) = &element.slot {
                if self.records.get(child).is_some_and(|held| held.held_by(panel, slot))
                    && let Some(stop) = self.first_tab_stop(child)
                {
                    return Some(stop);
                }
                slot += 1;
            }
        }
        None
    }

    /// The nodes of every laid-out panel, with node IDs from `ids`, bounds
    /// in physical pixels at `scale` (section 7, rule 8), and `focused` as
    /// the focus.
    pub(crate) fn access_nodes(&self, ids: &mut IdTable, scale: f32, focused: Option<&UiId>) -> AccessNodes {
        let mut out = AccessNodes::default();
        self.part_keys.borrow_mut().clear();
        for key in &self.drawn {
            let record = &self.records[key];
            if record.parent.is_some() {
                continue;
            }
            let tops = self.panel_nodes(key, ids, scale, &mut out.nodes, &mut out.live, &mut out.messages);
            out.roots.push((key.clone(), record.layer, tops));
        }
        // Only a node that was made: a tree whose focus names no node is
        // refused by the screen reader's side.
        // A part inside a custom element can have it too (section 9, rule 6).
        out.focus = focused
            .and_then(|id| self.focus_node(id))
            .map(|id| NodeId(ids.number(id)));
        out.part_keys = std::mem::take(&mut *self.part_keys.borrow_mut());
        // A cached element this build did not reach had its IDs swept by
        // the table after it, so its parts' node IDs may name nothing now:
        // it is converted again when it is next reached.
        self.part_cache
            .borrow_mut()
            .retain(|owner, _| out.part_keys.iter().any(|(used, _, _)| used == owner));
        out
    }

    /// Adds the nodes of the panel keyed `key`, and of the panels in its
    /// slots, to `nodes`, those that show a live value to `live` too and the
    /// message each status says to `messages`, and gives the ones no
    /// other of its nodes holds.
    fn panel_nodes(
        &self,
        key: &UiId,
        ids: &mut IdTable,
        scale: f32,
        nodes: &mut Vec<(NodeId, Node)>,
        live: &mut std::collections::BTreeSet<NodeId>,
        messages: &mut std::collections::BTreeMap<NodeId, u64>,
    ) -> Vec<NodeId> {
        let record = &self.records[key];
        let elements = record.layout.records();
        // Where this panel's nodes start, for its own node, which goes
        // before them, as a parent does.
        let start = nodes.len();
        // Each element's node, as its place in `made`.
        let mut node_of: Vec<Option<usize>> = vec![None; elements.len()];
        let mut made: Vec<(NodeId, Node, Vec<NodeId>)> = Vec::new();
        let mut tops = Vec::new();
        // The nodes of the panels in its slots. They go after this panel's,
        // so a parent always comes before its children.
        let mut later = Vec::new();
        let mut slot = 0;
        for (index, element) in elements.iter().enumerate() {
            // The nearest node around it: parents come before children, so
            // theirs are made already.
            let mut holder = element.parent;
            while let Some(at) = holder {
                if node_of[at].is_some() {
                    break;
                }
                holder = elements[at].parent;
            }
            let holder = holder.and_then(|at| node_of[at]);
            let mut add = |child: NodeId, made: &mut Vec<(NodeId, Node, Vec<NodeId>)>| match holder {
                Some(at) => made[at].2.push(child),
                None => tops.push(child),
            };
            if let (Some(access), Some(id)) = (&element.access, &element.id) {
                // An open select says so, and points to its list and
                // highlight (section 7, rule 32).
                let opened = match (&self.select, element.id.as_ref()) {
                    (Some(open), Some(id)) if &open.id == id => Some(
                        access
                            .clone()
                            .opened(crate::select::option_id(open.highlight), crate::select::list_id()),
                    ),
                    _ => None,
                };
                let access = opened.as_ref().unwrap_or(access);
                let mut node = access.node(element.focusable);
                // A live text's words are the live value table's, read
                // now, as its paint reads them (section 3, rule 7). Before
                // the app writes one it has none, never its sample.
                if record.layout.text(index).is_some_and(|text| text.live) {
                    let value = self.live.text(id).unwrap_or("");
                    match access.suffix() {
                        Some(words) if !value.is_empty() => node.set_value(format!("{value}{words}")),
                        _ => node.set_value(value),
                    }
                }
                // Only a node the tree holds (section 7, rule 13's rule
                // for relations).
                let held = |id: &&UiId| self.emits(id);
                if let Some(active) = access.active().filter(held) {
                    node.set_active_descendant(NodeId(ids.number(active)));
                }
                let controlled: Vec<NodeId> = access
                    .controls()
                    .iter()
                    .filter(held)
                    .map(|id| NodeId(ids.number(id)))
                    .collect();
                if !controlled.is_empty() {
                    node.set_controls(controlled);
                }
                // What a scroll container cuts away is not where the part
                // is for a screen reader either (section 7, rule 28).
                let bounds = match element.clip {
                    Some(clip) if !record.layout.containers_around(index).is_empty() => {
                        crate::layout::cut(element.bounds, clip)
                    }
                    _ => element.bounds,
                };
                // A live value the panel's own clip cuts away, as in a slot
                // scrolled out of its parent's view, is off screen, and held
                // (section 7, rule 7).
                let bounds = if access.is_live() {
                    let panel_clip = Rect::new(
                        loom_ui_core::Point::new(record.clip.x - record.origin.x, record.clip.y - record.origin.y),
                        record.clip.size(),
                    );
                    crate::layout::cut(bounds, panel_clip)
                } else {
                    bounds
                };
                if let Some(scroll) = element.scroll {
                    node.set_scroll_y(f64::from(scroll.offset));
                    node.set_scroll_y_min(0.0);
                    node.set_scroll_y_max(f64::from(scroll.most));
                    node.add_action(accesskit::Action::ScrollUp);
                    node.add_action(accesskit::Action::ScrollDown);
                    node.add_action(accesskit::Action::SetScrollOffset);
                }
                let origin = record.origin;
                let scale = f64::from(scale);
                node.set_bounds(accesskit::Rect {
                    x0: f64::from(origin.x + bounds.x) * scale,
                    y0: f64::from(origin.y + bounds.y) * scale,
                    x1: f64::from(origin.x + bounds.x + bounds.width) * scale,
                    y1: f64::from(origin.y + bounds.y + bounds.height) * scale,
                });
                let node_id = NodeId(ids.number(id));
                if access.is_live() {
                    live.insert(node_id);
                }
                if let Some(message) = access.said_message() {
                    messages.insert(node_id, message);
                }
                add(node_id, &mut made);
                node_of[index] = Some(made.len());
                // A text field: its text as it is now, which may be ahead
                // of the app's by this turn's edits, its runs, and its
                // selection in them (section 7, rule 10).
                let placeholder = record.layout.text(index).and_then(|text| text.placeholder);
                let runs = self.fields.get(id).map(|field| {
                    node.set_value(field.text().to_owned());
                    // A hint of what to type, read after the name; never
                    // the value (WAI-ARIA's `aria-placeholder`).
                    if let Some((hint, _)) = placeholder {
                        node.set_placeholder(hint.to_owned());
                    }
                    if !access.is_disabled() {
                        node.add_action(accesskit::Action::SetValue);
                        node.add_action(accesskit::Action::SetTextSelection);
                        node.add_action(accesskit::Action::ReplaceSelectedText);
                    }
                    let content = element.content;
                    let left = origin.x + content.x - field.scroll();
                    let top = origin.y + content.y;
                    let many = field.lines() == crate::field::Lines::Many;
                    // A multi-line field is a multi-line text input to a
                    // screen reader (section 7, rule 10; section 8, rule 7).
                    if many {
                        node.set_role(accesskit::Role::MultilineTextInput);
                    }
                    let mut runs: Vec<(NodeId, Node, usize)> = field
                        .runs()
                        .into_iter()
                        .enumerate()
                        .map(|(at, run)| {
                            let mut node = Node::new(accesskit::Role::TextRun);
                            // One line's runs sit on it; a single-line
                            // field's run spans its content box.
                            let (y, height) = if many {
                                (top + run.y, run.height)
                            } else {
                                (top, content.height)
                            };
                            node.set_bounds(accesskit::Rect {
                                x0: f64::from(left + run.x) * scale,
                                y0: f64::from(y) * scale,
                                x1: f64::from(left + run.x + run.width) * scale,
                                y1: f64::from(y + height) * scale,
                            });
                            let physical = |values: &[f32]| -> Vec<f32> {
                                values.iter().map(|value| value * scale as f32).collect()
                            };
                            node.set_character_positions(physical(&run.positions));
                            node.set_character_widths(physical(&run.widths));
                            node.set_character_lengths(run.lengths);
                            node.set_word_starts(run.word_starts);
                            node.set_text_direction(accesskit::TextDirection::LeftToRight);
                            node.set_value(run.text);
                            (NodeId(ids.number(&run_id(id, at))), node, run.line)
                        })
                        .collect();
                    // The runs on one visual line link to their neighbours
                    // on it, or a screen reader would read 255 characters
                    // as a whole line; a run never links across lines.
                    let ids: Vec<(NodeId, usize)> = runs.iter().map(|(id, _, line)| (*id, *line)).collect();
                    for (at, (_, run, line)) in runs.iter_mut().enumerate() {
                        if at > 0 && ids[at - 1].1 == *line {
                            run.set_previous_on_line(ids[at - 1].0);
                        }
                        if let Some(&(next, next_line)) = ids.get(at + 1)
                            && next_line == *line
                        {
                            run.set_next_on_line(next);
                        }
                    }
                    let runs: Vec<(NodeId, Node)> = runs.into_iter().map(|(id, node, _)| (id, node)).collect();
                    let ((anchor_run, anchor), (focus_run, focus)) = field.reader_selection();
                    node.set_text_selection(accesskit::TextSelection {
                        anchor: accesskit::TextPosition {
                            node: runs[anchor_run].0,
                            character_index: anchor,
                        },
                        focus: accesskit::TextPosition {
                            node: runs[focus_run].0,
                            character_index: focus,
                        },
                    });
                    runs
                });
                let children = runs
                    .as_ref()
                    .map_or_else(Vec::new, |runs| runs.iter().map(|(id, _)| *id).collect());
                crate::access_tree::NODES_CONVERTED.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                made.push((node_id, node, children));
                for (run, node) in runs.into_iter().flatten() {
                    made.push((run, node, Vec::new()));
                }
            }
            // A custom element's parts go inside its own node, or where
            // its node would be when it has none (section 9, rule 3).
            if let (Some(_), Some(id)) = (element.custom, &element.id)
                && let Some(parts) = self.custom_nodes.get(id)
            {
                let clip = element.clip.map(|clip| {
                    Rect::new(
                        loom_ui_core::Point::new(record.origin.x + clip.x, record.origin.y + clip.y),
                        clip.size(),
                    )
                });
                let built = self.part_nodes(id, parts, clip, record.clip, ids, scale);
                let tops: Vec<NodeId> = built.iter().filter(|part| part.top).map(|part| part.id).collect();
                match node_of[index] {
                    Some(own) => made[own].2.extend(tops),
                    None => {
                        for top in tops {
                            add(top, &mut made);
                        }
                    }
                }
                for part in built {
                    if part.live {
                        live.insert(part.id);
                    }
                    made.push((part.id, part.node, part.children));
                }
            }
            if let Some(child) = &element.slot {
                if self.records.get(child).is_some_and(|held| held.held_by(key, slot)) {
                    for id in self.panel_nodes(child, ids, scale, &mut later, live, messages) {
                        add(id, &mut made);
                    }
                }
                slot += 1;
            }
        }
        for (id, mut node, children) in made {
            if !children.is_empty() {
                node.set_children(children);
            }
            nodes.push((id, node));
        }
        nodes.append(&mut later);
        // A panel that says what it is holds its nodes in one of its own,
        // with its UI ID and its bounds (`Element::panel_node`).
        // The window's root node is the runtime's, by the root panel's key:
        // a panel with that key gives no node of its own, so the two never
        // share a node ID.
        if let Some(access) = record
            .layout
            .panel_access()
            .filter(|_| *key != crate::access_tree::window_id())
        {
            let mut node = access.node(false);
            let size = record.layout.size();
            let scale = f64::from(scale);
            node.set_bounds(accesskit::Rect {
                x0: f64::from(record.origin.x) * scale,
                y0: f64::from(record.origin.y) * scale,
                x1: f64::from(record.origin.x + size.width) * scale,
                y1: f64::from(record.origin.y + size.height) * scale,
            });
            if !tops.is_empty() {
                node.set_children(std::mem::take(&mut tops));
            }
            let id = NodeId(ids.number(key));
            nodes.insert(start, (id, node));
            tops.push(id);
        }
        tops
    }
}

/// One part's node, as [`part_nodes`] makes it.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Part {
    pub(crate) id: NodeId,
    pub(crate) node: Node,
    pub(crate) children: Vec<NodeId>,
    /// True when no other part holds it, so it goes under the element.
    pub(crate) top: bool,
    /// It shows a live value ([`Access::live`](crate::access::Access::live)).
    pub(crate) live: bool,
}

/// What a custom element's converted parts are made from: its node build,
/// its clips, the scale as bits, and whether its panel is drawn, which
/// decides what its relations may name.
pub(crate) type PartKey = (u64, Vec<Rect>, u32, bool);

/// A custom element's parts as tree nodes, from one conversion, with what
/// it was made from ([`Window::part_cache`]). A send whose key is the same
/// reuses them: converting a canvas's thousands of parts on every send of
/// the tree cost more than the rest of the build (ui-layer.md, section 7,
/// rule 7).
#[derive(Debug)]
pub(crate) struct PartCache {
    /// What the parts were made from ([`PartKey`]).
    key: PartKey,
    /// The converted parts.
    parts: Vec<Part>,
    /// Every UI ID the conversion numbered: the parts', their text runs',
    /// and those of the parts a part stands in for. A reuse marks each
    /// seen, so the table's sweep keeps their node IDs.
    seen: Vec<UiId>,
}

impl Window {
    /// The nodes of the parts of the custom element `owner`, from what it
    /// last built: each numbered from `ids` by the element's UI ID and its
    /// path, inside the earlier part whose path its own is under, with its
    /// bounds cut by the element's clip and the panel's (`panel_clip`), in
    /// physical pixels at `scale`. A relation names only a node this tree
    /// holds (section 7, rule 13).
    fn part_nodes(
        &self,
        owner: &UiId,
        parts: &[crate::custom::CustomNode],
        clip: Option<Rect>,
        panel_clip: Rect,
        ids: &mut IdTable,
        scale: f32,
    ) -> Vec<Part> {
        let clips: Vec<Rect> = std::iter::once(panel_clip).chain(clip).collect();
        let generation = self.custom_generation.get(owner).copied().unwrap_or(0);
        let own_drawn = self.drawn_holds(owner);
        let key: PartKey = (generation, clips.clone(), scale.to_bits(), own_drawn);
        // The same build, clips, and scale give the same parts: reuse them,
        // and keep their IDs seen, so the table renumbers none.
        if let Some(cached) = self.part_cache.borrow().get(owner)
            && cached.key == key
        {
            for id in &cached.seen {
                ids.number(id);
            }
            // A debug build checks the reuse against a fresh conversion, so
            // a field the key misses is found the first time it matters.
            if cfg!(debug_assertions) {
                let (fresh, _, _) = self.convert_parts(owner, parts, &clips, ids, scale);
                if let Some((was, now)) = cached.parts.iter().zip(&fresh).find(|(was, now)| was != now) {
                    panic!(
                        "the cached parts of {owner} differ from a fresh conversion at {:?}: {was:?} against {now:?}",
                        ids.id(now.id.0)
                    );
                }
                assert_eq!(
                    cached.parts.len(),
                    fresh.len(),
                    "the cached parts of {owner} differ in number"
                );
            }
            self.part_keys
                .borrow_mut()
                .push((owner.clone(), key, cached.parts.iter().map(|part| part.id).collect()));
            return cached.parts.clone();
        }
        let (built, mut seen, external) = self.convert_parts(owner, parts, &clips, ids, scale);
        // An element whose relations name nodes outside it depends on other
        // panels: it is converted every time, and kept nowhere.
        if external {
            self.part_cache.borrow_mut().remove(owner);
            return built;
        }
        seen.extend(built.iter().filter_map(|part| ids.id(part.id.0).cloned()));
        self.part_keys
            .borrow_mut()
            .push((owner.clone(), key.clone(), built.iter().map(|part| part.id).collect()));
        self.part_cache.borrow_mut().insert(
            owner.clone(),
            PartCache {
                key,
                parts: built.clone(),
                seen,
            },
        );
        built
    }

    /// Converts the parts of `owner` afresh, as [`Window::part_nodes`]
    /// does when nothing it keeps fits: the parts, the UI IDs numbered for
    /// the parts they stand in for, and whether a relation (`controls`, an
    /// active descendant) named a node outside the element. None of the
    /// canvas's does today: its ports' `controls` name other ports of the
    /// canvas, so it is kept between sends; an element that does is
    /// converted every time.
    fn convert_parts(
        &self,
        owner: &UiId,
        parts: &[crate::custom::CustomNode],
        clips: &[Rect],
        ids: &mut IdTable,
        scale: f32,
    ) -> (Vec<Part>, Vec<UiId>, bool) {
        // A relation to another part of this element is looked up in a set
        // of its paths, not by a search through every part for each one.
        let own: std::collections::HashSet<&[loom_ui_core::IdKey]> =
            parts.iter().map(crate::custom::CustomNode::path).collect();
        let own_drawn = self.drawn_holds(owner);
        let external = std::cell::Cell::new(false);
        let held = |id: &UiId| {
            let own_part = id.is_under(owner)
                && id.keys().len() > owner.keys().len()
                && own.contains(&id.keys()[owner.keys().len()..]);
            if !own_part {
                external.set(true);
            }
            (own_drawn && own_part) || self.emits(id)
        };
        let built = part_nodes(owner, parts, clips, &held, ids, scale);
        crate::access_tree::NODES_CONVERTED.fetch_add(built.len() as u64, std::sync::atomic::Ordering::Relaxed);
        let stand_ins = parts
            .iter()
            .filter_map(|part| part.stand_in_for())
            .map(|path| path.iter().cloned().fold(owner.clone(), UiId::with))
            .collect();
        (built, stand_ins, external.get())
    }

    /// True when the tree sent now holds a node for `id`: an element with
    /// a node in a drawn panel, or a part of a custom element in a drawn
    /// panel. A panel kept but not drawn, as one placed under an element
    /// that is gone, gives no nodes. A relation to anything else is left
    /// out (section 7, rule 13).
    pub(crate) fn emits(&self, id: &UiId) -> bool {
        let element = self
            .panel_of(id)
            .is_some_and(|panel| self.drawn.contains(panel) && self.records[panel].layout.has_node(id));
        element || self.emits_part(id)
    }

    /// True when `id` names a part of a custom element in a drawn panel,
    /// whose last build has a node for it.
    fn emits_part(&self, id: &UiId) -> bool {
        self.part_owner(id).is_some()
    }

    /// True when `id` names a part of a custom element whose last build
    /// gave it a node that is no focus stop, as a turned-off part's is
    /// (section 6, rule 2). A part with no node of its own is not known
    /// here, and its element decides.
    pub(crate) fn part_is_no_stop(&self, id: &UiId) -> bool {
        self.custom_nodes
            .iter()
            .find(|(owner, _)| id.is_under(owner) && id.keys().len() > owner.keys().len())
            .and_then(|(owner, parts)| {
                let rest = &id.keys()[owner.keys().len()..];
                parts.iter().find(|part| part.path() == rest)
            })
            .is_some_and(|part| !part.is_focusable())
    }

    /// The custom element whose part `id` names, when its panel is drawn
    /// and its last build has a node for that part.
    fn part_owner(&self, id: &UiId) -> Option<&UiId> {
        let (owner, parts) = self
            .custom_nodes
            .iter()
            .find(|(owner, _)| id.is_under(owner) && id.keys().len() > owner.keys().len())?;
        let rest = &id.keys()[owner.keys().len()..];
        (self.drawn_holds(owner) && parts.iter().any(|part| part.path() == rest)).then_some(owner)
    }

    /// The node the focus is on, for `focused`: a stop with a node, or a
    /// part of a custom element that is a stop, or that element itself
    /// when its last build has no node for the part.
    fn focus_node<'a>(&'a self, focused: &'a UiId) -> Option<&'a UiId> {
        let stop_with_node = |id: &UiId| {
            self.stops.contains(id)
                && self
                    .panel_of(id)
                    .is_some_and(|panel| self.records[panel].layout.has_node(id))
        };
        if stop_with_node(focused) {
            return Some(focused);
        }
        let owner = self
            .custom_nodes
            .keys()
            .find(|owner| focused.is_under(owner) && focused.keys().len() > owner.keys().len())?;
        if !self.stops.contains(owner) {
            return None;
        }
        if self.part_owner(focused).is_some() {
            Some(focused)
        } else {
            stop_with_node(owner).then_some(owner)
        }
    }
}

/// The nodes of the parts `parts` of the custom element `owner`: each
/// numbered from `ids` by the element's UI ID and its path, inside the
/// earlier part whose path its own is under, with its bounds cut by each of
/// `clips`, in physical pixels at `scale`. A relation is kept only to a UI
/// ID `held` says the tree holds.
pub(crate) fn part_nodes(
    owner: &UiId,
    parts: &[crate::custom::CustomNode],
    clips: &[Rect],
    held: &dyn Fn(&UiId) -> bool,
    ids: &mut IdTable,
    scale: f32,
) -> Vec<Part> {
    let mut built: Vec<Part> = Vec::with_capacity(parts.len());
    let mut runs: Vec<Part> = Vec::new();
    // The latest part with each path so far, so a part's holder is found
    // among its own path's prefixes, not by a search back through every
    // earlier part: a canvas has thousands.
    let mut latest: std::collections::HashMap<&[loom_ui_core::IdKey], usize> =
        std::collections::HashMap::with_capacity(parts.len());
    for (at, part) in parts.iter().enumerate() {
        let access = part.access();
        let mut node = access.node(part.is_focusable());
        if let Some(active) = access.active().filter(|id| held(id)) {
            node.set_active_descendant(NodeId(ids.number(active)));
        }
        let controlled: Vec<NodeId> = access
            .controls()
            .iter()
            .filter(|id| held(id))
            .map(|id| NodeId(ids.number(id)))
            .collect();
        if !controlled.is_empty() {
            node.set_controls(controlled);
        }
        let mut bounds = part.bounds();
        for clip in clips {
            bounds = crate::layout::cut(bounds, *clip);
        }
        let scale = f64::from(scale);
        node.set_bounds(accesskit::Rect {
            x0: f64::from(bounds.x) * scale,
            y0: f64::from(bounds.y) * scale,
            x1: f64::from(bounds.x + bounds.width) * scale,
            y1: f64::from(bounds.y + bounds.height) * scale,
        });
        let id = part.path().iter().cloned().fold(owner.clone(), UiId::with);
        let node_id = NodeId(ids.number(&id));
        // The part it stands in for keeps its ID meanwhile.
        if let Some(path) = part.stand_in_for() {
            ids.number(&path.iter().cloned().fold(owner.clone(), UiId::with));
        }
        let mut children = Vec::new();
        // A text field gives its text as runs, with the selection in
        // them (section 7, rule 10).
        if let Some(text) = part.text() {
            let made = text_runs(&id, text, node.bounds(), ids);
            // A place in the whole text, as a run and a character in it.
            // The end of a run is the start of the next, which names the
            // later run, except at the end of the text.
            let position = |at: usize| {
                let run = (at / crate::field::RUN_CHARACTERS).min(made.len() - 1);
                accesskit::TextPosition {
                    node: made[run].0,
                    character_index: at - run * crate::field::RUN_CHARACTERS,
                }
            };
            node.set_value(text.text.clone());
            node.set_text_selection(accesskit::TextSelection {
                anchor: position(text.anchor),
                focus: position(text.caret),
            });
            for (run_id, run) in made {
                children.push(run_id);
                runs.push(Part {
                    id: run_id,
                    node: run,
                    children: Vec::new(),
                    top: false,
                    live: false,
                });
            }
        }
        // The part it names holds it, or the element itself, or else the
        // nearest earlier part it is under: the latest of the parts whose
        // paths are its own path's proper prefixes.
        let path = part.path();
        let named = part.holder().and_then(|path| latest.get(path).copied());
        let holder = match part.holder() {
            Some([]) => None,
            _ => named.or_else(|| {
                (0..path.len())
                    .filter_map(|len| latest.get(&path[..len]).copied())
                    .max()
            }),
        };
        latest.insert(path, at);
        if let Some(holder) = holder {
            built[holder].children.push(node_id);
        }
        built.push(Part {
            id: node_id,
            node,
            children,
            top: holder.is_none(),
            live: access.is_live(),
        });
    }
    // The runs go after every part, so a part's place in `built` stays
    // its place in `parts`, which finding a holder reads.
    built.append(&mut runs);
    built
}

/// The text runs of a custom element's text field part `id` holding
/// `text`, numbered from `ids` as a runtime field's runs are (`run/0`,
/// `run/1`, ...), each at most [`RUN_CHARACTERS`](crate::field::RUN_CHARACTERS)
/// characters, on one line and linked to their neighbours there, with the
/// field's `bounds`: the element gives no place for each character. An
/// empty text still has one empty run, for the caret.
fn text_runs(
    id: &UiId,
    text: &crate::custom::NodeText,
    bounds: Option<accesskit::Rect>,
    ids: &mut IdTable,
) -> Vec<(NodeId, Node)> {
    let characters: Vec<char> = text.text.chars().collect();
    let mut chunks: Vec<&[char]> = characters.chunks(crate::field::RUN_CHARACTERS).collect();
    if chunks.is_empty() {
        chunks.push(&[]);
    }
    let numbers: Vec<NodeId> = (0..chunks.len())
        .map(|at| NodeId(ids.number(&crate::field::run_id(id, at))))
        .collect();
    chunks
        .iter()
        .enumerate()
        .map(|(at, chunk)| {
            let mut run = Node::new(accesskit::Role::TextRun);
            if let Some(bounds) = bounds {
                run.set_bounds(bounds);
            }
            run.set_value(chunk.iter().collect::<String>());
            // A `char` is at most 4 bytes, so its length fits AccessKit's
            // one byte.
            run.set_character_lengths(
                chunk
                    .iter()
                    .map(|c| u8::try_from(c.len_utf8()).unwrap_or(u8::MAX))
                    .collect::<Vec<_>>(),
            );
            run.set_text_direction(accesskit::TextDirection::LeftToRight);
            if at > 0 {
                run.set_previous_on_line(numbers[at - 1]);
            }
            if let Some(next) = numbers.get(at + 1) {
                run.set_next_on_line(*next);
            }
            (numbers[at], run)
        })
        .collect()
}

/// True when two first stops are level: their spans from top to bottom
/// overlap. Two panels with no stop are level with each other.
fn level(a: Option<Rect>, b: Option<Rect>) -> bool {
    match (a, b) {
        (Some(a), Some(b)) => a.y < b.y + b.height && b.y < a.y + a.height,
        (None, None) => true,
        _ => false,
    }
}

/// True when something of `bounds`, in its panel, is left once it is cut
/// by `clip`, the clip around it in its panel, then moved by `origin` into
/// the window and cut by `panel_clip`, the panel's own clip there. Both cuts
/// go on one rectangle, so two clips that each overlap it but not each
/// other leave nothing.
pub(crate) fn shows_through(
    bounds: loom_ui_core::Rect,
    clip: Option<loom_ui_core::Rect>,
    origin: loom_ui_core::Point,
    panel_clip: loom_ui_core::Rect,
) -> bool {
    let inside = clip.map_or(bounds, |clip| crate::layout::cut(bounds, clip));
    let in_window = loom_ui_core::Rect::new(
        loom_ui_core::Point::new(inside.x + origin.x, inside.y + origin.y),
        inside.size(),
    );
    let left = crate::layout::cut(in_window, panel_clip);
    left.width > 0.0 && left.height > 0.0
}

#[cfg(test)]
mod tests;
