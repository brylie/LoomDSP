//! Puts a saved panel right, so it always matches what its surface exposes
//! (`docs/design/panels.md`, Saved format).

use super::grid::{self, Area, MOST_ROWS};
use super::kinds::{FileKinds, ItemFacts, grows, kind_of, named_facts, surface_items};
use super::{DesignedPanel, FLOW_WIDTH, MAX_SIDE, PanelFrame, PanelLabel, PanelWidget};
use crate::{LoadWarning, Patch, SubPatch, reachable_keys};
use loom_core::{Registry, WidgetKind};
use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

/// An exposed item as a panel needs it: its name and its facts.
pub type PanelItem = (String, ItemFacts);

/// One thing about a saved panel that was put right.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PanelRepair {
    /// A widget of an item that is not exposed was removed.
    Gone(String),
    /// A second widget of one item was removed.
    Twice(String),
    /// An exposed item had no widget, so it got one.
    Added(String),
    /// A widget was of a kind its item cannot have, and has its own.
    Kind(String),
    /// A widget's size was not one it can have.
    Size(String),
    /// A widget was off the panel or on another, and moved to a free place.
    Moved(String),
    /// A widget's controller slot was not one, or was taken.
    Slot(String),
    /// A label was off the panel.
    Label(String),
    /// A frame was off the panel or larger than it.
    Frame(String),
    /// A frame with no size, or inside another, was removed.
    FrameGone(String),
    /// The saved panel size was too large, or too small for what is on it.
    PanelSize,
    /// The panel is taller than an edit can make it.
    Tall,
    /// There was no room for an item's widget at all.
    NoRoom(String),
}

impl fmt::Display for PanelRepair {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Gone(name) => write!(f, "\"{name}\" is not exposed, so its widget was removed"),
            Self::Twice(name) => write!(f, "the second widget of \"{name}\" was removed"),
            Self::Added(name) => write!(f, "\"{name}\" was added"),
            Self::Kind(name) => write!(f, "\"{name}\" has its own widget again"),
            Self::Size(name) => write!(f, "the size of \"{name}\" changed"),
            Self::Moved(name) => write!(f, "\"{name}\" moved to a free place"),
            Self::Slot(name) => write!(f, "\"{name}\" lost its controller slot"),
            Self::Label(text) => write!(f, "the label \"{text}\" moved"),
            Self::Frame(title) => write!(f, "the frame \"{title}\" changed"),
            Self::FrameGone(title) => write!(f, "the frame \"{title}\" was removed"),
            Self::PanelSize => write!(f, "its size changed"),
            Self::Tall => write!(f, "it is taller than {MAX_SIDE} rows"),
            Self::NoRoom(name) => write!(f, "there was no room for \"{name}\""),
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
    pub fn settle(&mut self, items: &[PanelItem]) -> Vec<PanelRepair> {
        let mut repairs = Vec::new();
        let facts: BTreeMap<&str, &ItemFacts> = items.iter().map(|(name, f)| (name.as_str(), f)).collect();
        let shown = self.settle_widgets(&facts, &mut repairs);
        self.settle_labels(&mut repairs);
        self.settle_frames(&mut repairs);
        let side = i64::from(MAX_SIDE);
        let saved = self.size;
        self.size = (saved.0.clamp(0, side), saved.1.clamp(0, side));
        self.settle_places(&shown, &mut repairs);
        self.add_missing(items, &mut repairs);
        let (width, height) = self.extent(&facts);
        // A panel that was this tall already is as it was saved.
        if height > side && height > saved.1 {
            repairs.push(PanelRepair::Tall);
        }
        self.size = (self.size.0.max(width), self.size.1.max(height));
        if self.size != saved && (self.size.0 < saved.0 || repairs.is_empty()) {
            repairs.push(PanelRepair::PanelSize);
        }
        self.sort(&facts);
        repairs
    }

    /// Keeps the first widget of each item there is, with a kind, a size,
    /// and a slot it can have. Returns each kept widget's size.
    fn settle_widgets(&mut self, facts: &BTreeMap<&str, &ItemFacts>, repairs: &mut Vec<PanelRepair>) -> Vec<(u8, u8)> {
        let mut seen = BTreeSet::new();
        let mut slots = BTreeSet::new();
        let mut sizes = Vec::new();
        self.widgets.retain_mut(|widget| {
            let name = widget.bind.clone();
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
                widget.size = size;
                repairs.push(PanelRepair::Size(name.clone()));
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
            if (at, size) != (frame.at, frame.size) {
                (frame.at, frame.size) = (at, size);
                repairs.push(PanelRepair::Frame(title));
            }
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
    /// there.
    fn settle_places(&mut self, sizes: &[(u8, u8)], repairs: &mut Vec<PanelRepair>) {
        let mut taken: Vec<Area> = Vec::new();
        let mut waiting = Vec::new();
        for (index, widget) in self.widgets.iter().enumerate() {
            let area = Area::new(widget.at, sizes[index]);
            if on_panel(widget.at, sizes[index]) == widget.at && area.fits() && !taken.iter().any(|t| t.overlaps(&area))
            {
                taken.push(area);
            } else {
                waiting.push((index, area));
            }
        }
        let mut dropped = Vec::new();
        for (index, area) in waiting {
            let size = sizes[index];
            let widget = &mut self.widgets[index];
            // Labels are in the way of a widget that looks for a place, and
            // not of one that has one.
            let mut obstacles = taken.clone();
            obstacles.extend(self.labels.iter().map(PanelLabel::area));
            let place = grid::nearest_free(size, widget.at, &obstacles)
                .or_else(|| grid::nearest_free(size, widget.at, &taken))
                .or_else(|| {
                    let stays = on_panel(widget.at, size) == widget.at && !taken.iter().any(|t| t.overlaps(&area));
                    stays.then_some(area)
                })
                .or_else(|| grid::below(size, &taken));
            match place {
                Some(place) => {
                    if (place.x, place.y) != widget.at {
                        widget.at = (place.x, place.y);
                        repairs.push(PanelRepair::Moved(widget.bind.clone()));
                    }
                    taken.push(place);
                }
                None => dropped.push(index),
            }
        }
        for index in dropped.into_iter().rev() {
            let gone = self.widgets.remove(index);
            repairs.push(PanelRepair::NoRoom(gone.bind));
        }
    }

    /// Gives every item with no widget one, at the first free place.
    fn add_missing(&mut self, items: &[PanelItem], repairs: &mut Vec<PanelRepair>) {
        let facts: BTreeMap<&str, &ItemFacts> = items.iter().map(|(name, f)| (name.as_str(), f)).collect();
        let mut taken = self.areas(&facts);
        for (name, facts) in items {
            if self.widget(name).is_some() || repairs.contains(&PanelRepair::NoRoom(name.clone())) {
                continue;
            }
            let size = facts.size(&facts.own);
            let place = self.place_for(size, &taken).or_else(|| grid::below(size, &taken));
            let Some(place) = place else {
                repairs.push(PanelRepair::NoRoom(name.clone()));
                continue;
            };
            taken.push(place);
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
    }

    /// The first free place for a widget `size` large, in reading order in
    /// the panel's width (at least [`FLOW_WIDTH`]) and then in any column.
    /// It is never inside a frame, because a new widget belongs to no group
    /// until the player puts it in one. `None` when the panel is full.
    fn place_for(&self, size: (u8, u8), widgets: &[Area]) -> Option<Area> {
        let mut taken = widgets.to_vec();
        taken.extend(self.labels.iter().map(PanelLabel::area));
        taken.extend(self.frames.iter().map(PanelFrame::area));
        let width = self.size.0.max(i64::from(FLOW_WIDTH));
        grid::first_free(size, width, &taken).or_else(|| grid::first_free(size, width, widgets))
    }

    /// True when there is a place for one more item.
    pub fn has_room(&self, items: &[PanelItem], new: &ItemFacts) -> bool {
        let facts: BTreeMap<&str, &ItemFacts> = items.iter().map(|(name, f)| (name.as_str(), f)).collect();
        self.place_for(new.size(&new.own), &self.areas(&facts)).is_some()
    }

    /// The rectangle of every widget.
    pub(super) fn areas(&self, facts: &BTreeMap<&str, &ItemFacts>) -> Vec<Area> {
        self.widgets
            .iter()
            .filter_map(|w| Some(Area::new(w.at, w.size_of(facts.get(w.bind.as_str())?))))
            .collect()
    }

    /// The size that holds everything on the panel.
    fn extent(&self, facts: &BTreeMap<&str, &ItemFacts>) -> (i64, i64) {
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
fn on_panel(at: (i64, i64), size: (u8, u8)) -> (i64, i64) {
    (
        at.0.clamp(0, (i64::from(MAX_SIDE) - i64::from(size.0)).max(0)),
        at.1.clamp(0, (MOST_ROWS - i64::from(size.1)).max(0)),
    )
}

impl Patch {
    /// Settles every saved panel of the file: the front panel, and the panel
    /// of every definition, one a slot holds included. Returns a note for
    /// each panel that was changed.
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
        let mut notes = Vec::new();
        for key in keys {
            let items = self.item_facts(registry, &key);
            let Some(definition) = self.subpatches.get_mut(&key) else {
                continue;
            };
            let name = definition.metadata.name.clone();
            let repairs = definition.panel.as_mut().map(|p| p.settle(&items)).unwrap_or_default();
            notes.extend(note(Some(name), repairs));
        }
        if let Some(mut panel) = self.panel.take() {
            let kinds = FileKinds {
                registry,
                table: &self.subpatches,
            };
            let repairs = panel.settle(&named_facts(&kinds, &&self.modules[..], &self.exposed));
            self.panel = Some(panel);
            notes.extend(note(None, repairs));
        }
        notes
    }
}

impl SubPatch {
    /// [`Patch::settle_panels`] for a definition on its own, with the
    /// definitions nested in it.
    pub(crate) fn settle_panel(&mut self, table: &mut BTreeMap<String, SubPatch>, registry: &Registry) {
        let mut patch = Patch::new("");
        for key in reachable_keys(self, table) {
            if let Some(nested) = table.remove(&key) {
                patch.subpatches.insert(key, nested);
            }
        }
        patch.settle_panels(registry);
        if let Some(mut panel) = self.panel.take() {
            let kinds = FileKinds {
                registry,
                table: &patch.subpatches,
            };
            panel.settle(&named_facts(&kinds, &&self.modules[..], &surface_items(self)));
            self.panel = Some(panel);
        }
        table.append(&mut patch.subpatches);
    }
}

/// The note for a panel that was put right, or `None` when nothing changed.
fn note(name: Option<String>, repairs: Vec<PanelRepair>) -> Option<LoadWarning> {
    (!repairs.is_empty()).then_some(LoadWarning::PanelRepaired { name, repairs })
}

#[cfg(test)]
mod tests;
