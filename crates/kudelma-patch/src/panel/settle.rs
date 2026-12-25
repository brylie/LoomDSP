//! Puts a saved panel right, so it always matches what its surface exposes
//! (`docs/design/panels.md`, Saved format).

use super::grid::{Area, Board, Clear, MOST_ROWS};
use super::kinds::{FileKinds, ItemFacts, grows, kind_of, panel_facts, surface_items};
use super::{DesignedPanel, FLOW_WIDTH, MAX_SIDE, MOST_MARKS, PanelFrame, PanelLabel, PanelWidget};
use crate::data::name::shown;
use crate::{LoadWarning, Patch, SubPatch, reachable_keys};
use kudelma_core::{Registry, WidgetKind};
use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

/// An exposed item as a panel needs it: its name and its facts.
pub type PanelItem = (String, ItemFacts);

/// One thing about a saved panel that was put right.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PanelRepair {
    /// An item on the front panel stood for nothing in the patch, so it was
    /// left out.
    Nothing(String),
    /// A second item on the front panel had the name of the first: its name,
    /// and the one it has now.
    Renamed(String, String),
    /// The range of an item on the front panel was none, so it was cleared.
    Range(String),
    /// A widget of an item that is not exposed was removed.
    Gone(String),
    /// A second widget of one item was removed.
    Twice(String),
    /// An exposed item had no widget, so it got one.
    Added(String),
    /// A widget was of a kind its item cannot have, and has its own.
    Kind(String),
    /// A widget's size was not one it can have: from, and to.
    Size(String, (i64, i64), (i64, i64)),
    /// A widget was off the panel or on another, and moved to a free place.
    Moved(String),
    /// A widget's controller slot was not one, or was taken.
    Slot(String),
    /// A label was off the panel.
    Label(String),
    /// A frame was off the panel.
    Frame(String),
    /// A frame was larger than a panel: from, and to.
    FrameSize(String, (i64, i64), (i64, i64)),
    /// A frame with no size, or inside another, was removed.
    FrameGone(String),
    /// The panel had more labels than one can have: this many were removed.
    LabelsCut(usize),
    /// The panel had more frames than one can have: this many were removed.
    FramesCut(usize),
    /// The saved panel size was too large, or too small for what is on it:
    /// from, and to.
    PanelSize((i64, i64), (i64, i64)),
    /// The panel is taller than an edit can make it.
    Tall,
    /// There was no room for an item's widget at all.
    NoRoom(String),
}

impl fmt::Display for PanelRepair {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let resized = |f: &mut fmt::Formatter<'_>, what: &str, (w, h): (i64, i64), to: (i64, i64)| {
            write!(f, "{what} changed from {w} by {h} to {} by {}", to.0, to.1)
        };
        match self {
            Self::Nothing(name) => write!(
                f,
                "\"{}\" stands for nothing in the patch, so it was left out",
                shown(name)
            ),
            Self::Renamed(was, name) => write!(f, "another \"{}\" is now \"{}\"", shown(was), shown(name)),
            Self::Range(name) => write!(f, "\"{}\" had no valid range, so its range was cleared", shown(name)),
            Self::Gone(name) => write!(f, "\"{}\" is not exposed, so its widget was removed", shown(name)),
            Self::Twice(name) => write!(f, "the second widget of \"{}\" was removed", shown(name)),
            Self::Added(name) => write!(f, "\"{}\" was added", shown(name)),
            Self::Kind(name) => {
                let name = shown(name);
                write!(f, "\"{name}\" was shown as a widget it cannot be, and was changed")
            }
            Self::Size(name, from, to) => resized(f, &format!("the size of \"{}\"", shown(name)), *from, *to),
            Self::Moved(name) => write!(f, "\"{}\" moved to a free place", shown(name)),
            Self::Slot(name) => write!(f, "\"{}\" lost its controller slot", shown(name)),
            Self::Label(text) => write!(f, "the label \"{}\" moved", shown(text)),
            Self::Frame(title) => write!(f, "the frame \"{}\" moved", shown(title)),
            Self::FrameSize(title, from, to) => {
                resized(f, &format!("the size of the frame \"{}\"", shown(title)), *from, *to)
            }
            Self::FrameGone(title) => write!(f, "the frame \"{}\" was removed", shown(title)),
            Self::LabelsCut(1) => write!(f, "1 label past the {MOST_MARKS} it can have was removed"),
            Self::LabelsCut(count) => write!(f, "{count} labels past the {MOST_MARKS} it can have were removed"),
            Self::FramesCut(1) => write!(f, "1 frame past the {MOST_MARKS} it can have was removed"),
            Self::FramesCut(count) => write!(f, "{count} frames past the {MOST_MARKS} it can have were removed"),
            Self::PanelSize(from, to) => resized(f, "its size", *from, *to),
            Self::Tall => write!(f, "it is taller than {MAX_SIDE} rows"),
            Self::NoRoom(name) => write!(f, "there was no room for \"{}\"", shown(name)),
        }
    }
}

impl DesignedPanel {
    /// Makes the panel match `items`, what its surface exposes, in order,
    /// and returns what that changed. A panel that matches keeps everything
    /// it holds, listed in reading order, so a second call changes nothing.
    ///
    /// Every item has exactly one widget, of a kind it can have, and no two
    /// widgets overlap. A widget in its place stays there; one that cannot
    /// goes to the nearest free place, and one that is new to the first free
    /// place.
    ///
    /// A file can hold any number of everything, and a sync settles again,
    /// so the work is bounded: a `Board` finds places, and labels and
    /// frames past [`MOST_MARKS`] go.
    pub fn settle(&mut self, items: &[PanelItem]) -> Vec<PanelRepair> {
        self.settle_counted(items).0
    }

    /// [`DesignedPanel::settle`], with how many rows it read to find places.
    fn settle_counted(&mut self, items: &[PanelItem]) -> (Vec<PanelRepair>, u64) {
        let mut repairs = Vec::new();
        let facts = by_name(items);
        self.cut_marks(&mut repairs);
        let shown = self.settle_widgets(&facts, &held(items), &mut repairs);
        self.settle_labels(&mut repairs);
        self.settle_frames(&mut repairs);
        let side = i64::from(MAX_SIDE);
        let saved = self.size;
        self.size = (saved.0.clamp(0, side), saved.1.clamp(0, side));
        let placing = self.settle_places(&shown, &mut repairs);
        let adding = self.add_missing(items, &facts, &mut repairs);
        let (width, height) = self.extent(&facts);
        // A panel that was this tall already is as it was saved.
        if height > side && height > saved.1 {
            repairs.push(PanelRepair::Tall);
        }
        self.size = (self.size.0.max(width), self.size.1.max(height));
        // A panel that grew for what was added or moved says that already.
        let smaller = self.size.0 < saved.0 || self.size.1 < saved.1;
        if self.size != saved && (smaller || repairs.is_empty()) {
            repairs.push(PanelRepair::PanelSize(saved, self.size));
        }
        self.sort(&facts);
        (repairs, placing + adding)
    }

    /// Keeps the first labels and frames of more than a panel can have.
    fn cut_marks(&mut self, repairs: &mut Vec<PanelRepair>) {
        let labels = self.labels.len().saturating_sub(MOST_MARKS);
        if labels > 0 {
            self.labels.truncate(MOST_MARKS);
            repairs.push(PanelRepair::LabelsCut(labels));
        }
        let frames = self.frames.len().saturating_sub(MOST_MARKS);
        if frames > 0 {
            self.frames.truncate(MOST_MARKS);
            repairs.push(PanelRepair::FramesCut(frames));
        }
    }

    /// Keeps the first widget of each item there is, with a kind, a size,
    /// and a slot it can have. A widget of a `held` grid is kept as it is.
    /// Returns each kept widget's size.
    fn settle_widgets(
        &mut self,
        facts: &BTreeMap<&str, &ItemFacts>,
        held: &BTreeSet<&str>,
        repairs: &mut Vec<PanelRepair>,
    ) -> Vec<(u8, u8)> {
        let mut seen = BTreeSet::new();
        let mut slots = BTreeSet::new();
        let mut sizes = Vec::new();
        self.widgets.retain_mut(|widget| {
            let name = widget.bind.clone();
            // A grid that cannot be drawn keeps its widget, with its kind
            // and its place, for when its module is there again. It takes
            // no room, as `placed` gives it.
            if held.contains(name.as_str()) && seen.insert(name.clone()) {
                sizes.push((1, 1));
                return true;
            }
            let Some(facts) = facts.get(name.as_str()) else {
                repairs.push(PanelRepair::Gone(name));
                return false;
            };
            if !seen.insert(name.clone()) {
                repairs.push(PanelRepair::Twice(name));
                return false;
            }
            let kind = match facts.shown_as(widget.kind) {
                Some(kind) => kind,
                None => {
                    widget.kind = kind_of(&facts.own);
                    repairs.push(PanelRepair::Kind(name.clone()));
                    facts.own
                }
            };
            let size = settled_size(widget.size, &kind, facts);
            if size != widget.size {
                let own = facts.size(&kind);
                let own = (i64::from(own.0), i64::from(own.1));
                let (from, to) = (widget.size.unwrap_or(own), size.unwrap_or(own));
                widget.size = size;
                // A size that is the widget's own is only left out.
                if from != to {
                    repairs.push(PanelRepair::Size(name.clone(), from, to));
                }
            }
            if widget.caption.as_ref().is_some_and(String::is_empty) {
                widget.caption = None;
            }
            if let Some(slot) = widget.slot
                && (!(1..=16).contains(&slot) || !slots.insert(slot))
            {
                widget.slot = None;
                repairs.push(PanelRepair::Slot(name));
            }
            sizes.push(widget.size_of(facts));
            true
        });
        sizes
    }

    /// Keeps every label on the panel.
    fn settle_labels(&mut self, repairs: &mut Vec<PanelRepair>) {
        for label in &mut self.labels {
            let at = on_panel(label.at, label.size());
            if at != label.at {
                label.at = at;
                repairs.push(PanelRepair::Label(label.text.clone()));
            }
        }
    }

    /// Keeps every frame that has a size and is in no other, on the panel.
    fn settle_frames(&mut self, repairs: &mut Vec<PanelRepair>) {
        let side = i64::from(MAX_SIDE);
        let mut kept: Vec<PanelFrame> = Vec::new();
        for mut frame in std::mem::take(&mut self.frames) {
            let title = frame.title.clone().unwrap_or_default();
            if frame.size.0 < 1 || frame.size.1 < 1 {
                repairs.push(PanelRepair::FrameGone(title));
                continue;
            }
            let size = (frame.size.0.min(side), frame.size.1.min(MOST_ROWS));
            let at = (
                frame.at.0.clamp(0, side - size.0),
                frame.at.1.clamp(0, MOST_ROWS - size.1),
            );
            if size != frame.size {
                repairs.push(PanelRepair::FrameSize(title, frame.size, size));
            } else if at != frame.at {
                repairs.push(PanelRepair::Frame(title));
            }
            (frame.at, frame.size) = (at, size);
            kept.push(frame);
        }
        // A frame inside another goes, whichever comes first in the file;
        // of two with the same rectangle, the later.
        let areas: Vec<Area> = kept.iter().map(PanelFrame::area).collect();
        for (index, frame) in kept.into_iter().enumerate() {
            let inside = areas.iter().enumerate().any(|(other, area)| {
                other != index && area.holds(&areas[index]) && (*area != areas[index] || other < index)
            });
            if inside {
                repairs.push(PanelRepair::FrameGone(frame.title.unwrap_or_default()));
            } else {
                self.frames.push(frame);
            }
        }
    }

    /// Moves every widget that is off the panel, or on one before it, to the
    /// nearest free place. On a full panel it keeps its place below, or goes
    /// there. Returns how many rows it read.
    fn settle_places(&mut self, sizes: &[(u8, u8)], repairs: &mut Vec<PanelRepair>) -> u64 {
        // Labels are in the way of a widget that looks for a place, and not
        // of one that has one.
        let mut board = Board::new(self.labels.iter().map(PanelLabel::area));
        let mut waiting = Vec::new();
        for (index, widget) in self.widgets.iter().enumerate() {
            let area = Area::new(widget.at, sizes[index]);
            if on_panel(widget.at, sizes[index]) == widget.at && area.fits() && board.is_free(&area) {
                board.take(&area);
            } else {
                waiting.push((index, area));
            }
        }
        let mut dropped = BTreeSet::new();
        for (index, area) in waiting {
            let size = sizes[index];
            let widget = &mut self.widgets[index];
            let place = board
                .nearest_free(size, widget.at, Clear::OfAll)
                .or_else(|| board.nearest_free(size, widget.at, Clear::OfWidgets))
                .or_else(|| (on_panel(widget.at, size) == widget.at && board.is_free(&area)).then_some(area))
                .or_else(|| board.below(size));
            match place {
                Some(place) => {
                    if (place.x, place.y) != widget.at {
                        widget.at = (place.x, place.y);
                        repairs.push(PanelRepair::Moved(widget.bind.clone()));
                    }
                    board.take(&place);
                }
                None => {
                    dropped.insert(index);
                }
            }
        }
        let mut index = 0;
        self.widgets.retain(|widget| {
            let stays = !dropped.contains(&index);
            index += 1;
            if !stays {
                repairs.push(PanelRepair::NoRoom(widget.bind.clone()));
            }
            stays
        });
        board.rows_read
    }

    /// Gives every item with no widget one, at the first free place. Returns
    /// how many rows it read.
    fn add_missing(
        &mut self,
        items: &[PanelItem],
        facts: &BTreeMap<&str, &ItemFacts>,
        repairs: &mut Vec<PanelRepair>,
    ) -> u64 {
        let mut board = self.board(facts);
        let has: BTreeSet<&str> = self.widgets.iter().map(|w| w.bind.as_str()).collect();
        let no_room: BTreeSet<String> = repairs
            .iter()
            .filter_map(|repair| match repair {
                PanelRepair::NoRoom(name) => Some(name.clone()),
                _ => None,
            })
            .collect();
        let mut done = BTreeSet::new();
        let missing: Vec<&PanelItem> = items
            .iter()
            .filter(|(_, facts)| !facts.is_held())
            .filter(|(name, _)| !has.contains(name.as_str()) && !no_room.contains(name) && done.insert(name))
            .collect();
        for (name, _) in missing {
            let facts = facts[name.as_str()];
            let size = facts.size(&facts.own);
            let place = self.place_for(size, &mut board).or_else(|| board.below(size));
            let Some(place) = place else {
                repairs.push(PanelRepair::NoRoom(name.clone()));
                continue;
            };
            board.take(&place);
            self.widgets.push(PanelWidget {
                kind: kind_of(&facts.own),
                at: (place.x, place.y),
                bind: name.clone(),
                caption: None,
                slot: None,
                size: None,
            });
            repairs.push(PanelRepair::Added(name.clone()));
        }
        board.rows_read
    }

    /// What is on the panel, for a widget that looks for a place.
    pub(super) fn board(&self, facts: &BTreeMap<&str, &ItemFacts>) -> Board {
        let labels = self.labels.iter().map(PanelLabel::area);
        let mut board = Board::new(labels.chain(self.frames.iter().map(PanelFrame::area)));
        for area in self.areas(facts) {
            board.take(&area);
        }
        board
    }

    /// The first free place for a widget `size` large: in reading order in
    /// the panel's width (at least [`FLOW_WIDTH`]), then in any column, clear
    /// of labels and frames, because a new widget belongs to no group until
    /// the player puts it in one. With no such place left, the first one
    /// clear of widgets. `None` when the panel is full.
    pub(super) fn place_for(&self, size: (u8, u8), board: &mut Board) -> Option<Area> {
        let width = self.flow_width();
        board
            .first_free(size, width, Clear::OfAll)
            .or_else(|| board.first_free(size, width, Clear::OfWidgets))
    }

    /// How wide a search for a first free place looks first.
    pub(super) fn flow_width(&self) -> i64 {
        self.size.0.max(i64::from(FLOW_WIDTH))
    }

    /// True when there is a place for one more item.
    pub fn has_room(&self, items: &[PanelItem], new: &ItemFacts) -> bool {
        let mut board = self.board(&by_name(items));
        self.place_for(new.size(&new.own), &mut board).is_some()
    }

    /// The rectangle of every widget.
    pub(super) fn areas(&self, facts: &BTreeMap<&str, &ItemFacts>) -> Vec<Area> {
        self.widgets
            .iter()
            .filter_map(|w| Some(Area::new(w.at, w.size_of(facts.get(w.bind.as_str())?))))
            .collect()
    }

    /// The size that holds everything on the panel.
    pub(super) fn extent(&self, facts: &BTreeMap<&str, &ItemFacts>) -> (i64, i64) {
        self.areas(facts)
            .into_iter()
            .chain(self.labels.iter().map(PanelLabel::area))
            .chain(self.frames.iter().map(PanelFrame::area))
            .fold((0, 0), |(w, h), area| (w.max(area.right()), h.max(area.bottom())))
    }
}

impl PanelWidget {
    /// The widget it is, on an item with these facts.
    pub fn shown(&self, facts: &ItemFacts) -> WidgetKind {
        facts.shown_as(self.kind).unwrap_or(facts.own)
    }

    /// How large it is, on an item with these facts.
    pub fn size_of(&self, facts: &ItemFacts) -> (u8, u8) {
        let own = facts.size(&self.shown(facts));
        let narrow = |n: i64, least: u8| u8::try_from(n).unwrap_or(least);
        self.size.map_or(own, |(w, h)| (narrow(w, own.0), narrow(h, own.1)))
    }
}

/// The facts of each item, by its name. Of two items with one name, the
/// first has it. A held grid is left out: it has no widget to draw.
pub(super) fn by_name(items: &[PanelItem]) -> BTreeMap<&str, &ItemFacts> {
    let mut facts = BTreeMap::new();
    for (name, item) in items.iter().filter(|(_, item)| !item.is_held()) {
        facts.entry(name.as_str()).or_insert(item);
    }
    facts
}

/// The names of the held grids among `items` ([`ItemFacts::is_held`]).
fn held(items: &[PanelItem]) -> BTreeSet<&str> {
    (items.iter())
        .filter(|(_, item)| item.is_held())
        .map(|(name, _)| name.as_str())
        .collect()
}

/// The saved size a widget can have: none for one that cannot grow, and none
/// when it is its own size.
fn settled_size(saved: Option<(i64, i64)>, kind: &WidgetKind, facts: &ItemFacts) -> Option<(i64, i64)> {
    let saved = saved.filter(|_| grows(kind))?;
    let (w, h) = facts.size(kind);
    let (w, h) = (i64::from(w), i64::from(h));
    let side = i64::from(MAX_SIDE);
    let size = (saved.0.clamp(w, side), saved.1.clamp(h, side));
    (size != (w, h)).then_some(size)
}

/// The place nearest to `at` where something `size` large is on a panel that
/// is as tall as one can be.
pub(super) fn on_panel(at: (i64, i64), size: (u8, u8)) -> (i64, i64) {
    (
        at.0.clamp(0, (i64::from(MAX_SIDE) - i64::from(size.0)).max(0)),
        at.1.clamp(0, (MOST_ROWS - i64::from(size.1)).max(0)),
    )
}

impl Patch {
    /// Settles every saved panel of the file: the front panel with what it
    /// exposes, and the panel of every definition, one a slot holds included.
    /// Returns a note for each panel that was changed.
    ///
    /// A nested surface's kinds decide the kinds around it, and settling
    /// never changes what a saved kind is shown as, so the order does not
    /// matter; the notes are in table order, the front panel last.
    pub fn settle_panels(&mut self, registry: &Registry) -> Vec<LoadWarning> {
        let keys: Vec<String> = self
            .subpatches
            .iter()
            .filter(|(_, d)| d.panel.is_some())
            .map(|(key, _)| key.clone())
            .collect();
        // Settling never changes what a saved kind is shown as, so every
        // surface is read before any is settled.
        let kinds = FileKinds::new(registry, &self.subpatches);
        let items: Vec<(String, Vec<PanelItem>)> = keys
            .into_iter()
            .filter_map(|key| {
                let definition = self.subpatches.get(&key)?;
                let items = panel_facts(&kinds, &&definition.modules[..], &surface_items(definition));
                Some((key, items))
            })
            .collect();
        let mut notes = Vec::new();
        for (key, items) in items {
            let Some(definition) = self.subpatches.get_mut(&key) else {
                continue;
            };
            let name = definition.metadata.name.clone();
            let repairs = definition.panel.as_mut().map(|p| p.settle(&items)).unwrap_or_default();
            notes.extend(note(Some(name), repairs));
        }
        // What the panel shows first, so a widget never comes or goes for an
        // item that is left out.
        let mut repairs = self.settle_front(registry);
        if let Some(mut panel) = self.panel.take() {
            let kinds = FileKinds::new(registry, &self.subpatches);
            repairs.extend(panel.settle(&panel_facts(&kinds, &&self.modules[..], &self.exposed)));
            self.panel = Some(panel);
        }
        notes.extend(note(None, repairs));
        notes
    }
}

impl SubPatch {
    /// [`Patch::settle_panels`] for a definition on its own, with the
    /// definitions nested in it. Returns a note for each panel that was
    /// changed.
    pub(crate) fn settle_panel(
        &mut self,
        table: &mut BTreeMap<String, SubPatch>,
        registry: &Registry,
    ) -> Vec<LoadWarning> {
        let mut patch = Patch::new("");
        for key in reachable_keys(self, table) {
            if let Some(nested) = table.remove(&key) {
                patch.subpatches.insert(key, nested);
            }
        }
        let mut notes = patch.settle_panels(registry);
        if let Some(mut panel) = self.panel.take() {
            let kinds = FileKinds::new(registry, &patch.subpatches);
            let repairs = panel.settle(&panel_facts(&kinds, &&self.modules[..], &surface_items(self)));
            self.panel = Some(panel);
            notes.extend(note(Some(self.metadata.name.clone()), repairs));
        }
        table.append(&mut patch.subpatches);
        notes
    }
}

/// The note for a panel that was put right, or `None` when nothing changed.
fn note(name: Option<String>, repairs: Vec<PanelRepair>) -> Option<LoadWarning> {
    (!repairs.is_empty()).then_some(LoadWarning::PanelRepaired { name, repairs })
}

#[cfg(test)]
mod tests;
