//! How panels compose into a window (ui-layer.md, section 5, rule 8).
//!
//! The window is laid out first, then each panel inside the place it gets.
//! A panel's elements may hold a slot ([`Element::slot`]) naming another
//! panel of the same layer, its child. A panel no slot names is a root of
//! its layer, laid out at the window's size.
//!
//! Each panel keeps its own [`Layout`] across rebuilds, with bounds relative
//! to its own origin; the slot's place is added when a bound is read. So:
//!
//! - when only a parent rebuilds and the slot keeps its size, the child is
//!   not laid out again;
//! - when a slot's size changes, the child is laid out again, with no
//!   rebuild;
//! - when only a child rebuilds, its parent is laid out again only if the
//!   child is in a shrink slot and its measured size changed.
//!
//! A slot that fills or is fixed is sized by its parent alone, so the
//! child is never asked. A shrink slot asks its child: the parent's record
//! is taken out of the table while it is laid out, and the child is laid
//! out in its own tree, so no tree is ever laid out from inside itself.
//!
//! Panels are drawn layer by layer: each root in view order, then the
//! panels in its slots, in slot order, each after all of its parent's
//! elements. Hit-testing tries them in the reverse of that order.
//!
//! Each panel is cut to its slot, and to every clipping element around the
//! slot: it is drawn and hit only inside that. A root is cut to the window.
//!
//! [`Element::slot`]: crate::Element::slot

use crate::element::Element;
use crate::hit::Hit;
use crate::layout::{Constraint, Layout, Measure, cut};
use crate::view::Layer;
use kudelma_ui_core::{Point, Rect, Size, TextMeasure, UiId, Vector};
pub(crate) use scroll::ThumbDrag;
use std::collections::HashMap;

/// How many sizes a panel in a shrink slot keeps, by the space offered.
/// Laying a slot out asks for up to nine: as narrow as it can be, as wide
/// as it wants, or a set size, along each axis. Keeping all nine means a
/// parent's rebuild asks the child nothing new (`taffy` keeps nine for the
/// same reason).
const MEASURED_SIZES: usize = 9;

/// The window's panels and their layouts.
pub(crate) struct Window {
    /// Each panel that has elements, by its key.
    records: HashMap<UiId, Record>,
    /// Their keys, in view order.
    order: Vec<UiId>,
    /// Their keys in draw order, after the last [`Window::lay_out`].
    drawn: Vec<UiId>,
    /// The hover text showing, laid out after the panels.
    hint: Option<crate::hint::Shown>,
    /// The roots placed under an element that does not show, as the last
    /// settled layout found them, so each is told to the app once
    /// ([`crate::App::anchor_hidden`]).
    pub(crate) anchors_hidden: Vec<UiId>,
    /// The window's size at the last [`Window::lay_out`].
    laid_out_at: Option<Size>,
    /// Panic on a slot mistake. On in a debug build; a test turns it off to
    /// check what a release build does.
    panic_on_mistake: bool,
    /// The text fields' editing state, by UI ID, after the last
    /// [`Window::lay_out`] (`field.rs`).
    pub(crate) fields: crate::field::Fields,
    /// The focus stops in focus order, after the last [`Window::lay_out`]
    /// (`order.rs`).
    stops: Vec<UiId>,
    /// The roots in reading order when the focus stops were built. Cleared
    /// when the stops or the slots in a panel change.
    focus_roots: Option<Vec<UiId>>,
    /// The stops Tab passes over ([`crate::Element::focus_target`]), in
    /// focus order: still stops, for a press, a focus effect, or a screen
    /// reader's Focus (`order.rs`).
    skipped_by_tab: Vec<UiId>,
    /// An element to bring into view once the layout is current: the one a
    /// keyboard focus move or a scroll effect named (section 5, rule 12).
    pub(crate) reveal: Option<UiId>,
    /// A multi-line field, and what of it to bring into view once the
    /// layout is current (section 8, rule 7): its caret after an edit or a
    /// caret move, or its start or end after Home or End on a Mac. The last
    /// request wins.
    pub(crate) caret_reveal: Option<(UiId, FieldShow)>,
    /// A scroll container moved since the runtime last asked
    /// ([`Window::take_scrolled`]), so what the tree reports changed.
    scrolled: bool,
    /// The select whose list is open, and its highlight (section 5, rule
    /// 18; `select.rs`).
    pub(crate) select: Option<crate::select::Open>,
    /// The text typed into a select's type-ahead (section 6, rule 12).
    pub(crate) typed: crate::select::Typed,
    /// The open list opened, closed, or moved its highlight since the
    /// runtime last asked, so the view must be built again.
    pub(crate) select_changed: bool,
    /// The same, for what the tree reports: kept apart, since a layout that
    /// closes the list builds the view at once but the app hears of it in
    /// the next turn (`App::access_changed`).
    pub(crate) select_reported: bool,
    /// The custom elements' nodes, by the element's UI ID, as each last
    /// built them (section 9, rule 3). Built outside `update`, which holds
    /// the app mutably, and kept until the next build, so the tree read
    /// inside `update` is this copy.
    pub(crate) custom_nodes: std::collections::BTreeMap<UiId, Vec<crate::custom::CustomNode>>,
    /// The live value table (`live.rs`; section 3, rule 7), which the app
    /// writes and live text elements read when they paint and when their
    /// nodes are built.
    pub(crate) live: crate::live::LiveValues,
    /// Each custom element's node build, as a number that moves whenever
    /// [`Window::custom_nodes`] gets a new list for it: its bounds follow
    /// a pan or a zoom, and its live readings, so a new build is what
    /// changes its converted parts (`order.rs`, [`Window::part_cache`]).
    pub(crate) custom_generation: std::collections::BTreeMap<UiId, u64>,
    /// The custom elements' parts as tree nodes, by the element's UI ID,
    /// from the last conversion, with what it was made from: a send with
    /// the same element build, clips, and scale reuses them (`order.rs`).
    pub(crate) part_cache: std::cell::RefCell<std::collections::BTreeMap<UiId, order::PartCache>>,
    /// The keys and node IDs of the parts converted for the nodes being
    /// gathered now ([`crate::AccessNodes`]'s `part_keys`).
    pub(crate) part_keys: std::cell::RefCell<Vec<(UiId, order::PartKey, Vec<accesskit::NodeId>)>>,
    /// The custom elements' nodes that break section 7, rule 2, as a
    /// release build reports them: the element's UI ID with the node's
    /// path, and the problem.
    pub(crate) custom_problems: Vec<(UiId, crate::access::Problem)>,
}

/// What painting shows of the live state: which element has the focus,
/// which is hovered and which pressed, and the window's scale.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Shown<'a> {
    /// The element with focus.
    pub(crate) focus: Option<&'a UiId>,
    /// The element under the pointer.
    pub(crate) hovered: Option<&'a UiId>,
    /// The element that shows as pressed.
    pub(crate) pressed: Option<&'a UiId>,
    /// Physical pixels per logical pixel.
    pub(crate) scale: f32,
}

impl Shown<'_> {
    /// Nothing focused, hovered, or pressed, at scale 1: a still picture.
    pub(crate) const STILL: Shown<'static> = Shown {
        focus: None,
        hovered: None,
        pressed: None,
        scale: 1.0,
    };
}

/// One panel, as the window keeps it.
struct Record {
    layout: Layout,
    layer: Layer,
    /// The panel whose slot holds it, and that slot's number among its
    /// slots: only that one slot holds it, even if another names it too.
    parent: Option<(UiId, usize)>,
    /// Where its slot is in the window, or the window's corner for a root.
    origin: Point,
    /// What of it shows, in the window: its slot cut by every clip around
    /// the slot, or the whole window for a root. It is drawn and hit only
    /// inside this.
    clip: Rect,
    /// The size it was last laid out in.
    slot: Option<Size>,
    /// Rebuilt since it was last laid out.
    dirty: bool,
    /// Laid out since then to measure it, so not at its slot's size.
    stale: bool,
    /// Rebuilt with sizes measured before: measure it again, and tell the
    /// parent if they changed.
    remeasure: bool,
    /// Its sizes in a shrink slot, by the space offered, oldest first.
    measured: [Option<(Constraint, Size)>; MEASURED_SIZES],
    /// How many times it was laid out, for tests.
    computes: u64,
}

/// What one [`Window::sync`] did.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) struct Synced {
    /// Keys the rebuilds dropped ([`Layout::duplicate_keys`]).
    pub(crate) dropped: u64,
    /// The panels' order, or which slot holds which panel, changed: what is
    /// drawn changed even if no panel's model did.
    pub(crate) composition: bool,
}

/// What one [`Window::lay_out`] did.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) struct Laid {
    /// Panels laid out.
    pub(crate) panels: u64,
    /// Elements in them.
    pub(crate) elements: u64,
}

/// The measure a panel is laid out with: text from the driver, and the
/// panels in its shrink slots from the window's table.
struct Panels<'a> {
    records: &'a mut HashMap<UiId, Record>,
    text: &'a mut dyn TextMeasure,
    laid: &'a mut Laid,
}

impl Measure for Panels<'_> {
    fn text(&mut self) -> &mut dyn TextMeasure {
        self.text
    }

    fn slot(&mut self, owner: &UiId, panel: &UiId, index: usize, constraint: Constraint) -> Size {
        // Only the slot that holds the panel asks it; a panel another slot
        // holds, or one taken out of the table because it is being laid out
        // (an ancestor), has no size here.
        let Some(mut record) = self.records.remove(panel) else {
            return Size::ZERO;
        };
        let size = if !record.held_by(owner, index) {
            Size::ZERO
        } else if let Some((_, size)) = record.measured.iter().flatten().find(|(kept, _)| *kept == constraint) {
            *size
        } else {
            let size = measure(&mut record, constraint, self);
            record.measured.rotate_left(1);
            record.measured[MEASURED_SIZES - 1] = Some((constraint, size));
            size
        };
        self.records.insert(panel.clone(), record);
        size
    }
}

/// Lays `record` out in `constraint` to learn its size. It is then not at
/// its slot's size, so it is laid out again when placed.
fn measure(record: &mut Record, constraint: Constraint, panels: &mut Panels<'_>) -> Size {
    record.layout.compute_in(constraint, panels);
    record.computes += 1;
    record.stale = true;
    panels.laid.panels += 1;
    panels.laid.elements += record.layout.element_count() as u64;
    record.layout.size()
}

impl Record {
    /// True when slot number `index` of the panel keyed `owner` holds it.
    fn held_by(&self, owner: &UiId, index: usize) -> bool {
        self.parent
            .as_ref()
            .is_some_and(|(key, at)| key == owner && *at == index)
    }

    /// The key of the panel whose slot holds it.
    fn parent_key(&self) -> Option<&UiId> {
        self.parent.as_ref().map(|(key, _)| key)
    }
}

impl Default for Window {
    fn default() -> Self {
        Self {
            records: HashMap::new(),
            order: Vec::new(),
            drawn: Vec::new(),
            hint: None,
            anchors_hidden: Vec::new(),
            laid_out_at: None,
            panic_on_mistake: cfg!(debug_assertions),
            stops: Vec::new(),
            focus_roots: None,
            skipped_by_tab: Vec::new(),
            fields: crate::field::Fields::default(),
            scrolled: false,
            select: None,
            typed: crate::select::Typed::default(),
            select_changed: false,
            select_reported: false,
            reveal: None,
            caret_reveal: None,
            custom_nodes: std::collections::BTreeMap::new(),
            live: crate::live::LiveValues::default(),
            custom_generation: std::collections::BTreeMap::new(),
            part_cache: std::cell::RefCell::new(std::collections::BTreeMap::new()),
            part_keys: std::cell::RefCell::new(Vec::new()),
            custom_problems: Vec::new(),
        }
    }
}

impl Window {
    /// Takes the panels of a new view, `built` as [`View::built`] gives
    /// them: an element tree for each panel that is new or changed. Drops
    /// the panels the view no longer has, and works out again which panel
    /// is in which slot.
    ///
    /// A panel that comes into a slot or leaves one changes its parent's
    /// layout even when the parent did not rebuild, so the parent's slot is
    /// laid out again. A change of order or of slots also means the last
    /// layout no longer matches, so reads wait for the next
    /// [`Window::lay_out`].
    ///
    /// [`View::built`]: crate::view::View::built
    pub(crate) fn sync(&mut self, built: Vec<(UiId, Layer, Option<Element>)>) -> Synced {
        let before: Vec<(UiId, Option<(UiId, usize)>)> = self
            .records
            .iter()
            .map(|(key, record)| (key.clone(), record.parent.clone()))
            .collect();
        let old_order = std::mem::take(&mut self.order);
        self.records
            .retain(|key, _| built.iter().any(|(kept, _, _)| kept == key));
        // What was drawn last is read before the next layout (a pointer
        // routed between a turn and its frame), so a removed panel leaves
        // it now, not at that layout.
        let records = &self.records;
        self.drawn.retain(|key| records.contains_key(key));
        let mut dropped = 0;
        for (key, layer, element) in built {
            let record = self.records.entry(key.clone()).or_insert_with(|| Record {
                layout: Layout::new(key.clone()),
                layer,
                parent: None,
                origin: Point::ORIGIN,
                clip: Rect::new(Point::ORIGIN, Size::ZERO),
                slot: None,
                dirty: true,
                stale: false,
                remeasure: false,
                measured: [None; MEASURED_SIZES],
                computes: 0,
            });
            if record.layer != layer {
                record.layer = layer;
                record.dirty = true;
            }
            if let Some(element) = element {
                if !self.panic_on_mistake {
                    record.layout.allow_duplicates();
                }
                let old_stops = order::focus_parts(&record.layout);
                record.layout.rebuild(element);
                if old_stops != order::focus_parts(&record.layout) {
                    self.focus_roots = None;
                }
                dropped += record.layout.duplicate_keys() as u64;
                record.dirty = true;
                record.remeasure = record.measured.iter().any(Option::is_some);
            }
            self.order.push(key);
        }
        self.link();

        let mut composition = self.order != old_order;
        let new: Vec<(UiId, Option<(UiId, usize)>)> = self
            .records
            .iter()
            .map(|(key, record)| (key.clone(), record.parent.clone()))
            .collect();
        for (key, old) in &before {
            let now = new
                .iter()
                .find(|(kept, _)| kept == key)
                .and_then(|(_, parent)| parent.clone());
            if *old != now {
                composition = true;
                self.moved(key, old.as_ref(), now.as_ref());
            }
        }
        for (key, now) in &new {
            if now.is_some() && !before.iter().any(|(kept, _)| kept == key) {
                composition = true;
                self.moved(key, None, now.as_ref());
            }
        }
        if composition {
            self.laid_out_at = None;
            self.focus_roots = None;
        }
        Synced { dropped, composition }
    }

    /// Applies the panel models' text entries after any new trees are in place.
    pub(crate) fn update_texts(&mut self, view: &crate::View) -> bool {
        let mut changed = false;
        for (key, texts) in view.texts() {
            if let Some(record) = self.records.get_mut(key)
                && record.layout.update_texts(texts)
            {
                record.dirty = true;
                record.remeasure = record.measured.iter().any(Option::is_some);
                changed = true;
            }
        }
        changed
    }

    /// The panel keyed `key` left the slot `from`, if any, and came into
    /// `to`, if any. Each parent lays that slot out again, and measures
    /// itself again if it is in a shrink slot; the panel forgets the sizes
    /// it measured in its old place.
    fn moved(&mut self, key: &UiId, from: Option<&(UiId, usize)>, to: Option<&(UiId, usize)>) {
        for (owner, _) in [from, to].into_iter().flatten() {
            if let Some(parent) = self.records.get_mut(owner) {
                parent.layout.slot_changed(key);
                parent.dirty = true;
                parent.remeasure |= parent.measured.iter().any(Option::is_some);
            }
        }
        if let Some(record) = self.records.get_mut(key) {
            record.measured = [None; MEASURED_SIZES];
            record.remeasure = false;
            record.slot = None;
        }
    }

    /// Works out each panel's parent from the slots, in view order.
    fn link(&mut self) {
        let mut parents: HashMap<UiId, (UiId, usize)> = HashMap::new();
        for owner in &self.order {
            let record = &self.records[owner];
            for (index, (child, _)) in record.layout.slots().enumerate() {
                let Some(held) = self.records.get(child) else {
                    continue;
                };
                if held.layer != record.layer {
                    self.mistake(&format!(
                        "panel {owner} has a slot for {child}, which is in another layer"
                    ));
                } else if parents.contains_key(child) {
                    self.mistake(&format!("panel {child} is in two slots"));
                } else {
                    parents.insert(child.clone(), (owner.clone(), index));
                }
            }
        }
        // A slot that holds its own ancestor makes a loop with no root.
        // The first panel in view order found in one becomes a root.
        for key in &self.order {
            let mut at = parents.get(key);
            for _ in 0..self.order.len() {
                match at {
                    Some((parent, _)) if parent == key => {
                        self.mistake(&format!("the slots of panel {key} hold its own ancestor"));
                        parents.remove(key);
                        break;
                    }
                    Some((parent, _)) => at = parents.get(parent),
                    None => break,
                }
            }
        }
        for key in &self.order {
            let record = self.records.get_mut(key).expect("every key in the order has a record");
            record.parent = parents.get(key).cloned();
        }
    }

    /// Panics on a slot mistake in a debug build; in a release build, the
    /// first slot in view order has already won.
    fn mistake(&self, what: &str) {
        assert!(!self.panic_on_mistake, "{what}");
    }

    /// Lays out what changed in a window of `size`, from the roots down,
    /// with `text` for text, and gives what it did.
    pub(crate) fn lay_out(&mut self, size: Size, text: &mut dyn TextMeasure) -> Laid {
        let mut laid = Laid::default();
        self.remeasure(text, &mut laid);
        let mut roots: Vec<(Layer, UiId)> = self
            .order
            .iter()
            .filter(|key| self.records[*key].parent.is_none())
            .map(|key| (self.records[key].layer, key.clone()))
            .collect();
        // Stable: within a layer, the roots stay in view order.
        roots.sort_by_key(|(layer, _)| *layer);
        self.drawn.clear();
        for (_, root) in roots {
            let window = Rect::new(Point::ORIGIN, size);
            let placement = self
                .records
                .get(&root)
                .and_then(|record| record.layout.placement().cloned());
            let Some(placement) = placement else {
                self.place(&root, Point::ORIGIN, size, window, text, &mut laid);
                continue;
            };
            // Section 5, rule 13: at its content size, where it asks,
            // moved in to stay inside the window. An anchor in a lower
            // layer was placed earlier in this pass.
            let anchor = match &placement {
                crate::element::Placement::At(point) => Some(*point),
                crate::element::Placement::Under(id) | crate::element::Placement::Below { under: id, .. } => {
                    self.bounds(id).map(|at| Point::new(at.x, at.y + at.height))
                }
                crate::element::Placement::Beside { of, inset } => self
                    .bounds(of)
                    .map(|at| Point::new(at.x + at.width + inset, at.y - inset)),
                // Its corner waits for its size, just below.
                crate::element::Placement::Centred => Some(Point::ORIGIN),
            };
            let Some(anchor) = anchor else {
                // Under an element that is gone: not placed, so nothing
                // of it is drawn or hit until the element comes back. It
                // is still laid out, panels in its slots too, so the window
                // settles.
                self.compute_hidden(&root, size, text, &mut laid);
                continue;
            };
            let size = match &placement {
                crate::element::Placement::Below { above, gap, .. } => {
                    let end = self.bounds(above).map_or(size.height, |at| at.y - gap);
                    Size::new(size.width, (end - anchor.y).max(0.0))
                }
                _ => size,
            };
            self.compute(&root, size, text, &mut laid);
            let content = self
                .records
                .get(&root)
                .map_or(Size::ZERO, |record| record.layout.size());
            let anchor = match &placement {
                // On whole logical pixels, as every edge is.
                crate::element::Placement::Centred => Point::new(
                    ((size.width - content.width) / 2.0).round(),
                    ((size.height - content.height) / 2.0).round(),
                ),
                // Past the window's right edge, it goes to the element's left.
                crate::element::Placement::Beside { of, inset } if anchor.x + content.width > size.width => self
                    .bounds(of)
                    .map_or(anchor, |at| Point::new(at.x - inset - content.width, anchor.y)),
                _ => anchor,
            };
            let origin = Point::new(
                anchor.x.min(size.width - content.width).max(0.0),
                anchor.y.min(window.height - content.height).max(0.0),
            );
            // Cut only by the window, so its shadow shows (rule 15).
            self.place(&root, origin, size, window, text, &mut laid);
        }
        self.laid_out_at = Some(size);
        self.order_stops();
        self.sync_fields();
        self.sweep_live();
        laid
    }

    /// Drops each live value whose element this layout no longer holds, as
    /// the node ID table sweeps the IDs no build asked for: the table stays
    /// the size of the window, and an element that comes back shows no old
    /// reading before the app writes a new one (section 3, rule 7).
    fn sweep_live(&mut self) {
        let mut shown = std::collections::BTreeSet::new();
        for key in &self.order {
            let layout = &self.records[key].layout;
            shown.extend(layout.live_labels());
        }
        self.live.retain(|id| shown.contains(id));
    }

    /// Gives the fields what this layout found: each field's text, style,
    /// and width. A field whose element went loses its state.
    fn sync_fields(&mut self) {
        let mut seen = Vec::new();
        for key in &self.order {
            let layout = &self.records[key].layout;
            for (element, text) in layout.fields() {
                if let Some(id) = &element.id {
                    // A multi-line field wraps at the width its text was
                    // measured at, before rounding, so it breaks its lines
                    // where the layout did.
                    let lines = if text.wrap {
                        crate::field::Lines::Many
                    } else {
                        crate::field::Lines::One
                    };
                    seen.push(crate::field::Seen {
                        id,
                        text: text.text,
                        style: text.style,
                        width: if text.wrap {
                            element.wrap_width
                        } else {
                            element.content.width
                        },
                        lines,
                        caret_margin: text.caret_margin,
                    });
                }
            }
        }
        self.fields.sync(seen);
    }

    /// Measures each rebuilt panel again in the spaces its shrink slot
    /// offered before, deepest first, and tells its parent to lay out again
    /// where a size changed. A parent that is itself in a shrink slot is
    /// then measured again too, so a change moves up through every
    /// enclosing shrink slot.
    fn remeasure(&mut self, text: &mut dyn TextMeasure, laid: &mut Laid) {
        while let Some(key) = self
            .order
            .iter()
            .filter(|key| self.records[*key].remeasure)
            .max_by_key(|key| self.depth(key))
            .cloned()
        {
            let mut record = self.records.remove(&key).expect("a waiting panel has a record");
            let before = std::mem::replace(&mut record.measured, [None; MEASURED_SIZES]);
            let mut changed = false;
            let mut panels = Panels {
                records: &mut self.records,
                text: &mut *text,
                laid: &mut *laid,
            };
            for (index, entry) in before.iter().enumerate() {
                let Some((constraint, old)) = *entry else {
                    continue;
                };
                let size = measure(&mut record, constraint, &mut panels);
                record.measured[index] = Some((constraint, size));
                changed |= size != old;
            }
            record.remeasure = false;
            let parent = record.parent_key().cloned();
            self.records.insert(key.clone(), record);
            if changed && let Some(parent) = parent.and_then(|parent| self.records.get_mut(&parent)) {
                parent.layout.slot_changed(&key);
                parent.dirty = true;
                parent.remeasure |= parent.measured.iter().any(Option::is_some);
            }
        }
    }

    /// How many panels are around the one keyed `key`.
    fn depth(&self, key: &UiId) -> usize {
        let mut depth = 0;
        let mut at = self.records[key].parent_key();
        while let Some(parent) = at {
            depth += 1;
            at = self.records[parent].parent_key();
        }
        depth
    }

    /// Lays the panel keyed `key` out within `size`, if it changed since
    /// it was last laid out there.
    fn compute(&mut self, key: &UiId, size: Size, text: &mut dyn TextMeasure, laid: &mut Laid) {
        let Some(mut record) = self.records.remove(key) else {
            return;
        };
        if record.dirty || record.stale || record.slot != Some(size) {
            let mut panels = Panels {
                records: &mut self.records,
                text: &mut *text,
                laid: &mut *laid,
            };
            record.layout.compute_in(Constraint::within(size), &mut panels);
            record.computes += 1;
            laid.panels += 1;
            laid.elements += record.layout.element_count() as u64;
            record.dirty = false;
            record.stale = false;
            record.slot = Some(size);
        }
        self.records.insert(key.clone(), record);
    }

    /// Lays the panel keyed `key` out at `size`, if it needs it, and the
    /// panels in its slots at their slot sizes, as [`Window::place`] does,
    /// but places none of them and adds none to what is drawn: for a root
    /// placed under an element that is gone.
    fn compute_hidden(&mut self, key: &UiId, size: Size, text: &mut dyn TextMeasure, laid: &mut Laid) {
        self.compute(key, size, text, laid);
        let Some(record) = self.records.get(key) else {
            return;
        };
        let slots: Vec<(UiId, Size)> = record
            .layout
            .slots()
            .map(|(child, at)| (child.clone(), at.size()))
            .collect();
        for (index, (child, at)) in slots.into_iter().enumerate() {
            if self.records.get(&child).is_some_and(|held| held.held_by(key, index)) {
                self.compute_hidden(&child, at, text, laid);
            }
        }
    }

    /// Lays the panel keyed `key` out at `size`, if it needs it, places it
    /// at `origin`, and then places the panels in its slots.
    fn place(
        &mut self,
        key: &UiId,
        origin: Point,
        size: Size,
        clip: Rect,
        text: &mut dyn TextMeasure,
        laid: &mut Laid,
    ) {
        self.compute(key, size, text, laid);
        let Some(mut record) = self.records.remove(key) else {
            return;
        };
        record.origin = origin;
        record.clip = clip;
        let offset = Vector::new(origin.x, origin.y);
        let slots: Vec<(UiId, Rect, Rect)> = record
            .layout
            .slots()
            .zip(record.layout.slot_clips())
            .map(|((child, at), shows)| {
                let shows = Rect::new(shows.position() + offset, shows.size());
                (child.clone(), at, cut(clip, shows))
            })
            .collect();
        self.records.insert(key.clone(), record);
        self.drawn.push(key.clone());
        for (index, (child, at, shows)) in slots.into_iter().enumerate() {
            if self.records.get(&child).is_some_and(|held| held.held_by(key, index)) {
                let place = Point::new(origin.x + at.x, origin.y + at.y);
                self.place(&child, place, at.size(), shows, text, laid);
            }
        }
    }

    /// The focus moves from `from` to `to`. When it leaves a field whose
    /// caret is still waiting to be shown, that request is forgotten, so
    /// the next layout scrolls to what has the focus now and not back to
    /// the old caret. A request for any other field is kept: a screen
    /// reader can move the caret of a field that never had the focus.
    pub(crate) fn forget_caret_request(&mut self, from: Option<&UiId>, to: Option<&UiId>) {
        let left = from.filter(|&field| to != Some(field));
        if left.is_some() && self.caret_reveal.as_ref().map(|(field, _)| field) == left {
            self.caret_reveal = None;
        }
    }

    /// True when nothing changed since the last [`Window::lay_out`] in a
    /// window of `size`, so bounds and hits are current.
    pub(crate) fn is_settled(&self, size: Size) -> bool {
        (self.records.is_empty() || self.laid_out_at == Some(size))
            && self.records.values().all(|record| !record.dirty && !record.remeasure)
    }

    /// Where the element with UI ID `id` is in the window: its panel is the
    /// one whose key starts the ID, the longest such key if several do.
    pub(crate) fn bounds(&self, id: &UiId) -> Option<Rect> {
        let (key, record) = self
            .records
            .iter()
            .filter(|(key, _)| id == *key || id.is_under(key))
            .max_by_key(|(key, _)| key.keys().len())?;
        // A panel not drawn in the last layout is nowhere: a placed panel
        // whose anchor was gone, and every panel in its slots, which have
        // no placement of their own (section 5, rule 13). A panel placed
        // earlier in the layout under way counts, as an anchor must.
        if !self.drawn.contains(key) {
            return None;
        }
        // A panel's own key gives its place: its slot, the window, or, for
        // a placed root, its root element's box, which is all of it that
        // shows (section 5, rule 13).
        let bounds = if id.keys().len() == record.layout.panel().keys().len() {
            match record.layout.records().first() {
                Some(root) if record.layout.placement().is_some() => root.bounds,
                _ => Rect::new(Point::ORIGIN, record.slot.unwrap_or_else(|| record.layout.size())),
            }
        } else {
            record.layout.bounds(id)?
        };
        Some(Rect::new(
            Point::new(record.origin.x + bounds.x, record.origin.y + bounds.y),
            bounds.size(),
        ))
    }

    /// What of the element with UI ID `id` shows in the window: its bounds
    /// cut by every clipping element around it and by its panel's clip, as
    /// painting and hit-testing cut it. `None` for an element the window
    /// does not have, and for one cut away entirely, as one scrolled out of
    /// view is: a point there would land on something else.
    pub(crate) fn shown_bounds(&self, id: &UiId) -> Option<Rect> {
        let mut bounds = self.bounds(id)?;
        let (_, record) = self
            .records
            .iter()
            .filter(|(key, _)| id == *key || id.is_under(key))
            .max_by_key(|(key, _)| key.keys().len())?;
        // A keyless custom root takes its panel's UI ID (section 4, rule 6):
        // what shows of it is its own box, which can be smaller than the
        // slot the panel's ID gives.
        if let Some(root) = record.layout.records().first()
            && root.id.as_ref() == Some(id)
        {
            let own = Rect::new(
                Point::new(record.origin.x + root.bounds.x, record.origin.y + root.bounds.y),
                root.bounds.size(),
            );
            bounds = bounds.intersection(own)?;
        }
        let shown = match record.layout.clip_of(id).flatten() {
            Some(clip) => bounds.intersection(Rect::new(
                Point::new(record.origin.x + clip.x, record.origin.y + clip.y),
                clip.size(),
            ))?,
            None => bounds,
        };
        shown.intersection(record.clip)
    }

    /// Where the words of the link with UI ID `id` are in the window, one
    /// rectangle per line, or nothing for an element that is not a link
    /// inside a rich text.
    pub(crate) fn pieces(&self, id: &UiId) -> Vec<Rect> {
        let Some((_, record)) = self
            .records
            .iter()
            .filter(|(key, _)| id.is_under(key))
            .max_by_key(|(key, _)| key.keys().len())
        else {
            return Vec::new();
        };
        let by = Vector::new(record.origin.x, record.origin.y);
        record
            .layout
            .pieces(id)
            .iter()
            .map(|piece| Rect::new(piece.position() + by, piece.size()))
            .collect()
    }

    /// What is under `point` in the window: the panels are tried in the
    /// reverse of draw order, and the first that takes the point answers.
    pub(crate) fn hit(&self, point: Point) -> Option<(Layer, Hit<'_>)> {
        self.first_taker(point, |record, inside| {
            record.layout.hit(inside).map(|hit| (record.layer, hit))
        })
    }

    /// What is under `point` in the panels of the layers `keep` allows,
    /// tried as [`Window::hit`] tries them. A panel in another layer is
    /// passed over, as if it were not there.
    pub(crate) fn hit_in(&self, point: Point, keep: impl Fn(Layer) -> bool) -> Option<(Layer, Hit<'_>)> {
        self.first_taker(point, |record, inside| {
            keep(record.layer)
                .then(|| record.layout.hit(inside).map(|hit| (record.layer, hit)))
                .flatten()
        })
    }

    /// The first answer `ask` gives, trying each panel in the reverse of
    /// draw order with `point` in that panel's own coordinates. Every
    /// question about what is under a point (a hit, the stop a press
    /// focuses) walks the panels here, so they all find the same panel.
    fn first_taker<'a, R>(&'a self, point: Point, ask: impl Fn(&'a Record, Point) -> Option<R>) -> Option<R> {
        self.drawn.iter().rev().find_map(|key| {
            let record = &self.records[key];
            // A panel is cut to its slot and every clip around it, for
            // every question, as it is when drawn.
            if !record.clip.contains(point) {
                return None;
            }
            ask(record, point - Vector::new(record.origin.x, record.origin.y))
        })
    }

    /// The root panels in `layer` that close on a press outside them, as
    /// last laid out, each with the box its elements take (section 5, rule
    /// 13).
    pub(crate) fn closing_roots(&self, layer: Layer) -> Vec<(UiId, Rect)> {
        self.drawn
            .iter()
            .filter(|key| {
                let record = &self.records[*key];
                record.parent.is_none() && record.layer == layer && record.layout.closes_outside()
            })
            // The panel's own box: its laid-out size where it is, not the
            // window it was laid out in.
            .map(|key| {
                let record = &self.records[key];
                (key.clone(), Rect::new(record.origin, record.layout.size()))
            })
            .collect()
    }

    /// The corner radius of the element with UI ID `id`, as last laid out,
    /// or 0 when no laid-out element has the ID.
    pub(crate) fn radius_of(&self, id: &UiId) -> f32 {
        self.records
            .iter()
            .filter(|(key, _)| id == *key || id.is_under(key))
            .max_by_key(|(key, _)| key.keys().len())
            .and_then(|(_, record)| {
                record
                    .layout
                    .records()
                    .iter()
                    .find(|element| element.id.as_ref() == Some(id))
                    .map(|element| element.look.radius)
            })
            .unwrap_or(0.0)
    }

    /// Paints the panels of `layer` in draw order, each inside a layer cut
    /// to the part of it that shows.
    pub(crate) fn paint(
        &self,
        layer: Layer,
        painter: &mut dyn crate::paint::TextPainter,
        style: &crate::paint::PanelStyle,
        shown: Shown<'_>,
        customs: &mut dyn crate::custom::PaintCustoms,
    ) -> crate::draw::Painted {
        let Shown {
            focus,
            hovered,
            pressed,
            scale,
        } = shown;
        let mut painted = crate::draw::Painted::default();
        for key in &self.drawn {
            let record = &self.records[key];
            if record.layer != layer {
                continue;
            }
            painter.begin_layer(record.clip);
            let fields = crate::draw::PaintState {
                fields: &self.fields,
                focus,
                hovered,
                pressed,
                scale,
                live: &self.live,
            };
            painted.elements += record
                .layout
                .paint(record.origin, record.clip, painter, style, Some(&fields), customs);
            painted.panels += 1;
            painter.end_layer();
        }
        if let Some(hint) = &self.hint
            && hint.layer == layer
        {
            painter.begin_layer(hint.rect);
            painted.elements += hint.layout.paint(
                hint.rect.position(),
                hint.rect,
                painter,
                style,
                None,
                &mut crate::custom::NoCustoms,
            );
            painter.end_layer();
        }
        painted
    }

    /// Where the first text element that reads `text` shows in the window,
    /// in draw order, as last laid out: what `locate` finds for text the
    /// window shows (ui-layer.md, section 10, rule 6). Only the part that
    /// shows: its bounds cut by every clipping element around it and by its
    /// panel's clip, as painting and hit-testing cut it. Text cut away
    /// entirely is not found, so a point `locate` gives is always on text
    /// a user can see.
    pub(crate) fn text_bounds(&self, text: &str) -> Option<Rect> {
        self.drawn.iter().find_map(|key| {
            let record = &self.records[key];
            let records = record.layout.records();
            (0..records.len()).find_map(|index| {
                let paint = record.layout.text(index)?;
                let element = &records[index];
                // A live text shows the table's words, not its sample.
                let shows = if paint.live {
                    element.id.as_ref().and_then(|id| self.live.text(id)).unwrap_or("")
                } else {
                    paint.text
                };
                if shows != text {
                    return None;
                }
                // The text sits in the content box, inside any padding.
                let inside = match element.clip {
                    Some(clip) => element.content.intersection(clip)?,
                    None => element.content,
                };
                let at = Rect::new(
                    Point::new(record.origin.x + inside.x, record.origin.y + inside.y),
                    inside.size(),
                );
                at.intersection(record.clip)
            })
        })
    }

    /// The hover text of the element with UI ID `id`, as last laid out.
    pub(crate) fn hover_text_of(&self, id: &UiId) -> Option<&str> {
        let panel = self.panel_of(id)?;
        self.records[panel]
            .layout
            .records()
            .iter()
            .find(|element| element.id.as_ref() == Some(id))?
            .hover
            .as_deref()
    }

    /// Whether the element with UI ID `id` tells the app when the pointer
    /// moves onto it ([`crate::Element::reports_hover`]).
    pub(crate) fn reports_hover(&self, id: &UiId) -> bool {
        self.record_of(id).is_some_and(|record| record.reports_hover)
    }

    /// Whether the element with UI ID `id` is a drag source
    /// ([`crate::Element::drag_source`]).
    pub(crate) fn is_drag_source(&self, id: &UiId) -> bool {
        self.record_of(id).is_some_and(|record| record.drag_source)
    }

    /// Whether the element with UI ID `id` is laid out now.
    pub(crate) fn is_laid_out(&self, id: &UiId) -> bool {
        self.record_of(id).is_some()
    }

    /// Whether the element with UI ID `id` has a context menu the app opens
    /// ([`crate::Element::context_menu`]).
    pub(crate) fn has_context_menu(&self, id: &UiId) -> bool {
        self.record_of(id).is_some_and(|record| record.context_menu)
    }

    /// Whether something of the element with UI ID `id` shows: it is laid
    /// out, and not all cut away by the clips around it, in its panel and
    /// in the window (`order::shows_through`).
    pub(crate) fn shows(&self, id: &UiId) -> bool {
        let Some(panel) = self.panel_of(id) else {
            return false;
        };
        let record = &self.records[panel];
        record
            .layout
            .records()
            .iter()
            .find(|element| element.id.as_ref() == Some(id))
            .is_some_and(|element| order::shows_through(element.bounds, element.clip, record.origin, record.clip))
    }

    /// The box of the root drawn beside the element with UI ID `of`, its
    /// submenu ([`Placement::Beside`](crate::element::Placement::Beside)),
    /// as last laid out, if one is drawn.
    pub(crate) fn beside_root(&self, of: &UiId) -> Option<Rect> {
        self.drawn.iter().find_map(|key| {
            let record = &self.records[key];
            match record.layout.placement() {
                Some(crate::element::Placement::Beside { of: anchor, .. }) if anchor == of => {
                    Some(Rect::new(record.origin, record.layout.size()))
                }
                _ => None,
            }
        })
    }

    /// The element the root `root` is drawn beside, when it is a submenu
    /// ([`Placement::Beside`](crate::element::Placement::Beside)).
    pub(crate) fn beside_of(&self, root: &UiId) -> Option<&UiId> {
        match self.records.get(root)?.layout.placement() {
            Some(crate::element::Placement::Beside { of, .. }) => Some(of),
            _ => None,
        }
    }

    /// The roots placed under an element that does not show: gone,
    /// scrolled out of view, or cut away (section 5, rule 13).
    pub(crate) fn hidden_anchors(&self) -> Vec<UiId> {
        // In the window's order, so the app hears them in the same order
        // on every run.
        self.order
            .iter()
            .filter_map(|root| Some((root, self.records.get(root)?)))
            .filter_map(|(root, record)| match record.layout.placement() {
                Some(
                    crate::element::Placement::Under(anchor)
                    | crate::element::Placement::Below { under: anchor, .. }
                    | crate::element::Placement::Beside { of: anchor, .. },
                ) if !self.shows(anchor) => Some(root.clone()),
                _ => None,
            })
            .collect()
    }

    /// Whether `point` is inside a container whose keys come from the stop
    /// `stop` ([`crate::Element::keys_from`]): a combobox's list, which
    /// the field owns.
    pub(crate) fn in_keys_of(&self, point: Point, stop: &UiId) -> bool {
        self.drawn.iter().any(|key| {
            self.records[key].layout.records().iter().any(|element| {
                element.keys_from.as_ref() == Some(stop)
                    && element
                        .id
                        .as_ref()
                        .and_then(|id| self.bounds(id))
                        .is_some_and(|at| at.contains(point))
            })
        })
    }

    /// Whether the element with UI ID `id` is a focus stop.
    pub(crate) fn is_stop(&self, id: &UiId) -> bool {
        self.record_of(id).is_some_and(|record| record.focusable)
    }

    /// The custom elements in every panel, in view order: each one's UI ID,
    /// kind, and bounds in the window. A placed panel whose anchor was gone
    /// at the last layout still holds its elements, so their state lasts
    /// while it is hidden.
    pub(crate) fn customs(&self) -> Vec<(UiId, crate::CustomKind, Rect)> {
        self.order
            .iter()
            .filter_map(|key| self.records.get(key))
            .flat_map(|record| {
                let origin = record.origin;
                record.layout.customs().map(move |(id, kind, bounds)| {
                    let at = Point::new(origin.x + bounds.x, origin.y + bounds.y);
                    (id.clone(), kind, Rect::new(at, bounds.size()))
                })
            })
            .collect()
    }

    /// The laid-out record of the element with UI ID `id`, in its panel.
    fn record_of(&self, id: &UiId) -> Option<&crate::layout::Record> {
        let panel = self.panel_of(id)?;
        self.records[panel]
            .layout
            .records()
            .iter()
            .find(|element| element.id.as_ref() == Some(id))
    }

    /// Shows `hint`, or none.
    pub(crate) fn set_hint(&mut self, hint: Option<crate::hint::Shown>) {
        self.hint = hint;
    }

    /// The hover text showing, if any.
    pub(crate) fn hint(&self) -> Option<&crate::hint::Shown> {
        self.hint.as_ref()
    }

    /// How many times the panel keyed `key` was laid out.
    #[cfg(test)]
    pub(crate) fn computes(&self, key: &UiId) -> u64 {
        self.records.get(key).map_or(0, |record| record.computes)
    }

    /// True when a mistake panics, as in a debug build, rather than being
    /// reported.
    pub(crate) fn panics_on_mistakes(&self) -> bool {
        self.panic_on_mistake
    }

    /// The panel that holds the element with UI ID `id`, when that panel
    /// is drawn: hidden panels give no nodes.
    pub(crate) fn drawn_holds(&self, id: &UiId) -> bool {
        self.panel_of(id).is_some_and(|panel| self.drawn.contains(panel))
    }

    /// Turns off the panics on slot mistakes and duplicate keys, as in a
    /// release build.
    #[cfg(test)]
    pub(crate) fn allow_mistakes(&mut self) {
        self.panic_on_mistake = false;
    }
}

pub(crate) mod order;
pub(crate) mod scroll;
/// What of a multi-line field the containers around it bring into view.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum FieldShow {
    /// Its caret.
    Caret,
    /// Its start or its end.
    Edge(crate::field::Edge),
}

#[cfg(test)]
mod tests;
