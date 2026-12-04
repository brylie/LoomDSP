//! Changes a player makes to a designed panel (`docs/design/panels.md`,
//! Arranging). Plain functions from one panel to the next: a drag is worked
//! out again from the panel as it was when the drag began, so the path of
//! the pointer never matters.

mod align;
mod group;
mod refusal;
mod resize;
mod shift;

use super::grid::Clear;
use super::kinds::kind_of;
use super::order::Part;
use super::settle::{by_name, on_panel};
use super::{
    Area, DesignedPanel, ItemFacts, MAX_SIDE, MOST_MARKS, MarkKey, PanelFrame, PanelItem, PanelKind, PanelLabel,
    PanelRepair,
};
use crate::hierarchy::clean_name;
use std::collections::{BTreeMap, BTreeSet};

pub use align::{Edge, Line};
pub use refusal::Refusal;
pub use shift::Way;

/// What holds an item of a panel: a widget by the name of its exposed item, a
/// label or a frame by its key. It stays on its item when the reading order
/// changes.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum PanelPart {
    /// A widget.
    Widget(String),
    /// A label.
    Label(MarkKey),
    /// A frame.
    Frame(MarkKey),
}

/// One change to a panel. It acts on a selection where it needs one.
#[derive(Debug, Clone, PartialEq)]
pub enum Change {
    /// Moves the selection by a drag, to the nearest place where it fits.
    Drag((i64, i64)),
    /// Moves the selection that way by so many units, or on to the first
    /// place beyond where it fits.
    Step(Way, i64),
    /// Makes the one item selected larger or smaller by a drag of its grip,
    /// as far as it can go.
    Resize((i64, i64)),
    /// Makes the one item selected one unit larger or smaller: wider for
    /// right, narrower for left, taller for down, and shorter for up.
    Grow(Way),
    /// Makes the panel larger or smaller by a drag of its grip.
    ResizePanel((i64, i64)),
    /// Makes the panel one unit larger or smaller.
    GrowPanel(Way),
    /// Puts the selected items on one line.
    Align(Edge),
    /// Makes the gaps between the selected items equal.
    Distribute(Line),
    /// Draws a frame around the selection.
    Group,
    /// Takes away the selected frames. Their widgets stay.
    Ungroup,
    /// Shows the widget of this item as this kind.
    ShowAs(String, PanelKind),
    /// What the widget of this item is called on this panel. A text with
    /// nothing in it, or the item's name, is no caption.
    Caption(String, String),
    /// The controller slot that the widget of this item is fixed to, 1 to
    /// 16, or `None` for the one it is given. A widget that has the slot
    /// gives it up.
    Slot(String, Option<u8>),
    /// Adds a label.
    AddLabel,
    /// Adds a frame.
    AddFrame,
    /// What a label says.
    Text(MarkKey, String),
    /// What a frame is called.
    Title(MarkKey, String),
}

/// What a change left.
#[derive(Debug, Clone, PartialEq)]
pub struct Arranged {
    /// The panel now. What the patch gets is [`Arranging::to_save`].
    panel: DesignedPanel,
    /// The items that were moved to fit, by the change or by making the
    /// derived panel a designed one.
    pub moved: BTreeSet<String>,
    /// The items of a derived panel that the designed one has no room for.
    pub no_room: BTreeSet<String>,
    /// The item it added.
    pub added: Option<PanelPart>,
    /// What else there is to say.
    pub note: Option<ChangeNote>,
}

impl Arranged {
    /// The panel after the change, to look at. What the patch gets is
    /// [`Arranging::to_save`].
    pub fn panel(&self) -> &DesignedPanel {
        &self.panel
    }
}

/// What else there is to say of a change.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ChangeNote {
    /// A frame that was resized holds this many more widgets.
    TookIn(MarkKey, usize),
    /// Group moved this many widgets down one row, for the title.
    MovedDown(usize),
}

/// A panel to be changed, on a surface with these items. It is settled, and
/// a derived one is written out.
#[derive(Debug, Clone)]
pub struct Arranging {
    panel: DesignedPanel,
    items: Vec<PanelItem>,
    saved: Option<DesignedPanel>,
    moved: BTreeSet<String>,
}

impl Arranging {
    /// The panel `saved`, or the derived one, of a surface with `items`.
    pub(crate) fn new(saved: Option<&DesignedPanel>, items: Vec<PanelItem>) -> Self {
        let mut panel = saved.cloned().unwrap_or_else(|| DesignedPanel::derived(&items));
        let repairs = panel.settle(&items);
        panel.give_keys();
        Self {
            panel,
            items,
            saved: saved.cloned(),
            moved: moved_by(&repairs),
        }
    }

    /// The panel before the change.
    pub fn panel(&self) -> &DesignedPanel {
        &self.panel
    }

    /// The items on its surface.
    pub fn items(&self) -> &[PanelItem] {
        &self.items
    }

    /// True when the surface lays itself out, so a change makes its panel a
    /// designed one.
    pub fn was_derived(&self) -> bool {
        self.saved.is_none()
    }

    /// How many widgets the frame `key` holds on `later` that it does not
    /// hold here. One change notes what a frame took in; a key held down
    /// makes many changes, and this counts again from where it began.
    pub fn took_in(&self, later: &DesignedPanel, key: MarkKey) -> usize {
        let facts = by_name(&self.items);
        let held = |panel: &DesignedPanel| -> BTreeSet<String> {
            let Some(frame) = panel.frames.iter().position(|frame| frame.key == key) else {
                return BTreeSet::new();
            };
            let areas = panel.placed(&facts);
            let widgets = panel.widgets.iter().zip(&areas);
            let inside = widgets.filter(|(_, area)| panel.frame_of(area) == Some(frame));
            inside.map(|(widget, _)| widget.bind.clone()).collect()
        };
        held(later).difference(&held(&self.panel)).count()
    }

    /// The panel the patch has after `arranged`: what it had before where
    /// nothing changed, so a drag back to its start leaves a derived panel
    /// derived and a linked one linked.
    pub fn to_save(&self, arranged: &Arranged) -> Option<DesignedPanel> {
        if arranged.panel == self.panel {
            self.saved.clone()
        } else {
            Some(arranged.panel.clone())
        }
    }

    /// The panel after `change`, or why there is none. `selection` can name
    /// what is gone.
    pub fn change(&self, selection: &[PanelPart], change: &Change) -> Result<Arranged, Refusal> {
        let now = Places::of(&self.panel, &self.items);
        let selected = self.panel.found(selection);
        let mut arranged = self.unchanged();
        match change {
            Change::Drag(by) => shift::drag(&now, &selected, *by)?.write(&mut arranged.panel),
            Change::Step(way, by) => shift::step(&now, &selected, *way, *by)?.write(&mut arranged.panel),
            Change::Resize(by) => self.resize(&now, &selected, *by, &mut arranged)?,
            Change::Grow(way) => self.grow(&now, &selected, *way, &mut arranged)?,
            Change::ResizePanel(by) => self.resize_panel(*by, &mut arranged.panel),
            Change::GrowPanel(way) => self.grow_panel(*way, &mut arranged.panel)?,
            Change::Align(edge) => align::align(&now, &selected, *edge)?.write(&mut arranged.panel),
            Change::Distribute(line) => align::distribute(&now, &selected, *line)?.write(&mut arranged.panel),
            Change::Group => self.group(&now, &selected, &mut arranged)?,
            Change::Ungroup => {
                to_ungroup(&selected)?;
                arranged.panel.remove(&selected, false);
            }
            Change::ShowAs(name, kind) => self.show_as(name, *kind, &mut arranged.panel)?,
            Change::Caption(name, text) => arranged.panel.set_caption(name, text),
            Change::Slot(name, slot) => arranged.panel.set_slot(name, *slot),
            Change::AddLabel => self.add_label(&mut arranged)?,
            Change::AddFrame => self.add_frame(&mut arranged)?,
            Change::Text(key, text) => arranged.panel.set_text(*key, text)?,
            Change::Title(key, title) => arranged.panel.set_title(*key, title),
        }
        let arranged = self.settled(arranged);
        if matches!(
            change,
            Change::Drag(_) | Change::Step(..) | Change::Align(_) | Change::Distribute(_)
        ) {
            self.takes_in_nothing(&selected, arranged.panel())?;
        }
        Ok(arranged)
    }

    /// Refuses a move that leaves a widget in a moved frame that did not
    /// hold it before. Only a resize takes a widget in (Brylie's ruling E10,
    /// panels.md). This catches what the move's own check cannot see: the
    /// settle after it, and frames that overlap, where a widget belongs to
    /// the one placed first.
    fn takes_in_nothing(&self, selected: &BTreeSet<Part>, after: &DesignedPanel) -> Result<(), Refusal> {
        let facts = self.facts();
        let owners = |panel: &DesignedPanel| -> BTreeMap<String, Option<MarkKey>> {
            let areas = panel.placed(&facts);
            let owner = |area: &Area| panel.frame_of(area).map(|index| panel.frames[index].key);
            panel
                .widgets
                .iter()
                .zip(&areas)
                .map(|(widget, area)| (widget.bind.clone(), owner(area)))
                .collect()
        };
        let moved = selected.iter().filter_map(|part| match part {
            Part::Frame(index) => Some(self.panel.frames[*index].key),
            _ => None,
        });
        let moved: BTreeSet<MarkKey> = moved.collect();
        let before = owners(&self.panel);
        for (bind, owner) in owners(after) {
            let taken = owner.is_some_and(|key| moved.contains(&key));
            if taken && before.get(&bind).copied().flatten() != owner {
                let index = after.widgets.iter().position(|widget| widget.bind == bind);
                let name = index.map_or(bind, |index| after.name_of(Part::Widget(index)));
                return Err(Refusal::InTheWay(name));
            }
        }
        Ok(())
    }

    /// Why `change` cannot act on `selection`, for what is selected. It looks
    /// at that alone and makes no panel, so a menu can ask it of every row.
    /// What stands in the way is [`Arranging::change`]'s to say.
    pub fn why_not(&self, selection: &[PanelPart], change: &Change) -> Option<Refusal> {
        let selected = self.panel.found(selection);
        let now = || Places::of(&self.panel, &self.items);
        let able = match change {
            Change::Drag(_) | Change::Step(..) if selected.is_empty() => Err(Refusal::SelectItem),
            Change::Resize(_) | Change::Grow(_) => self.growing(&selected).map(drop),
            Change::Align(_) => align::to_align(&now(), &selected).map(drop),
            Change::Distribute(_) => align::to_distribute(&now(), &selected).map(drop),
            Change::Group => group::to_group(&now(), &selected).map(drop),
            Change::Ungroup => to_ungroup(&selected),
            _ => Ok(()),
        };
        able.err()
    }

    /// The panel without the selected labels and frames. The widgets stay.
    /// What moved to fit as the panel was read counts, where nothing more
    /// changes too: a widget that went before made that room.
    pub(crate) fn without_marks(&self, selection: &[PanelPart]) -> Arranged {
        let mut arranged = self.unchanged();
        arranged.panel.remove(&self.panel.found(selection), true);
        let mut arranged = self.settled(arranged);
        arranged.moved.extend(self.moved.iter().cloned());
        arranged
    }

    /// The panel as it is.
    fn unchanged(&self) -> Arranged {
        Arranged {
            panel: self.panel.clone(),
            moved: BTreeSet::new(),
            no_room: BTreeSet::new(),
            added: None,
            note: None,
        }
    }

    /// Settles what a change left, and notes what that moved. A change that
    /// left the panel as it was has nothing to say.
    fn settled(&self, mut arranged: Arranged) -> Arranged {
        let repairs = arranged.panel.settle(&self.items);
        if arranged.panel == self.panel {
            return arranged;
        }
        arranged.moved = moved_by(&repairs);
        arranged.moved.extend(self.moved.iter().cloned());
        if self.was_derived() {
            arranged.no_room = no_room_by(&repairs);
        }
        arranged
    }

    /// The facts of each item, by its name.
    fn facts(&self) -> BTreeMap<&str, &ItemFacts> {
        by_name(&self.items)
    }

    /// Shows the widget of the item `name` as `kind`, at its corner where
    /// there is room, else at the nearest free place.
    fn show_as(&self, name: &str, kind: PanelKind, panel: &mut DesignedPanel) -> Result<(), Refusal> {
        let facts = self.facts();
        let found = panel.widgets.iter().position(|w| w.bind == name);
        let (Some(index), Some(item)) = (found, facts.get(name)) else {
            return Ok(());
        };
        if item.shown_as(kind).is_none() {
            return Err(Refusal::OtherGroup(panel.name_of(Part::Widget(index))));
        }
        let mut widget = panel.widgets.remove(index);
        if widget.kind != kind {
            // One below the last row an edit can reach stays there.
            let was_below = Area::new(widget.at, widget.size_of(item)).bottom() > i64::from(MAX_SIDE);
            (widget.kind, widget.size) = (kind, None);
            let size = widget.size_of(item);
            let here = Area::new(widget.at, size);
            let mut board = panel.board(&facts);
            let stays = on_panel(widget.at, size) == widget.at && board.is_free(&here);
            if !(stays && (here.fits() || was_below)) {
                let place = board.nearest_free(size, widget.at, Clear::OfWidgets);
                let place = place.ok_or(Refusal::NoRoomThere)?;
                widget.at = (place.x, place.y);
            }
        }
        panel.widgets.insert(index, widget);
        Ok(())
    }

    /// Adds a label that says "Label", at the first free place.
    fn add_label(&self, arranged: &mut Arranged) -> Result<(), Refusal> {
        let panel = &mut arranged.panel;
        if panel.labels.len() >= MOST_MARKS {
            return Err(Refusal::MostLabels);
        }
        let key = MarkKey::next();
        let mut label = PanelLabel {
            at: (0, 0),
            text: "Label".to_string(),
            key,
        };
        let mut board = panel.board(&self.facts());
        let place = panel
            .place_for(label.size(), &mut board)
            .ok_or(Refusal::NoRoomForLabel)?;
        label.at = (place.x, place.y);
        panel.labels.push(label);
        arranged.added = Some(PanelPart::Label(key));
        Ok(())
    }

    /// Adds an empty frame, at the first place clear of everything.
    fn add_frame(&self, arranged: &mut Arranged) -> Result<(), Refusal> {
        let panel = &mut arranged.panel;
        if panel.frames.len() >= MOST_MARKS {
            return Err(Refusal::MostFrames);
        }
        let mut board = panel.board(&self.facts());
        let place = board.first_free(NEW_FRAME, panel.flow_width(), Clear::OfAll);
        let place = place.ok_or(Refusal::NoRoomForFrame)?;
        let key = MarkKey::next();
        panel.frames.push(PanelFrame {
            at: (place.x, place.y),
            size: (place.w, place.h),
            title: Some(NEW_TITLE.to_string()),
            key,
        });
        arranged.added = Some(PanelPart::Frame(key));
        Ok(())
    }
}

/// What Ungroup takes away: a frame at least.
fn to_ungroup(selected: &BTreeSet<Part>) -> Result<(), Refusal> {
    let frame = selected.iter().any(|part| matches!(part, Part::Frame(_)));
    frame.then_some(()).ok_or(Refusal::SelectFrame)
}

/// The size of a frame the palette adds.
const NEW_FRAME: (u8, u8) = (8, 6);

/// What a new frame is called.
const NEW_TITLE: &str = "Group";

/// The items `repairs` moved, or gave a place.
fn moved_by(repairs: &[PanelRepair]) -> BTreeSet<String> {
    repairs
        .iter()
        .filter_map(|repair| match repair {
            PanelRepair::Moved(name) | PanelRepair::Added(name) => Some(name.clone()),
            _ => None,
        })
        .collect()
}

/// The items `repairs` had no room for.
fn no_room_by(repairs: &[PanelRepair]) -> BTreeSet<String> {
    repairs
        .iter()
        .filter_map(|repair| match repair {
            PanelRepair::NoRoom(name) => Some(name.clone()),
            _ => None,
        })
        .collect()
}

impl DesignedPanel {
    /// The number of `part` in its list, or `None` when it is gone.
    pub(super) fn find(&self, part: &PanelPart) -> Option<Part> {
        match part {
            PanelPart::Widget(name) => self.widgets.iter().position(|w| w.bind == *name).map(Part::Widget),
            PanelPart::Label(key) => self.labels.iter().position(|l| l.key == *key).map(Part::Label),
            PanelPart::Frame(key) => self.frames.iter().position(|f| f.key == *key).map(Part::Frame),
        }
    }

    /// Those of `selection` that are on the panel.
    fn found(&self, selection: &[PanelPart]) -> BTreeSet<Part> {
        selection.iter().filter_map(|part| self.find(part)).collect()
    }

    /// True when `part` is on the panel.
    pub fn has(&self, part: &PanelPart) -> bool {
        self.find(part).is_some()
    }

    /// Every item, in reading order. Call it on a panel whose labels and
    /// frames have keys, as [`Arranging::panel`] gives: a panel read from a
    /// file has none yet, so its labels would all have the same one.
    pub fn parts(&self, items: &[PanelItem]) -> Vec<PanelPart> {
        let widgets = self.placed(&by_name(items));
        let part = |part| match part {
            Part::Widget(index) => PanelPart::Widget(self.widgets[index].bind.clone()),
            Part::Label(index) => PanelPart::Label(self.labels[index].key),
            Part::Frame(index) => PanelPart::Frame(self.frames[index].key),
        };
        self.read_order(&widgets).into_iter().map(part).collect()
    }

    /// Every item with where it is, in reading order. It places the widgets
    /// once, however many items there are. Like [`DesignedPanel::parts`],
    /// it needs a panel whose labels and frames have keys.
    pub fn placed_parts(&self, items: &[PanelItem]) -> Vec<PlacedPart> {
        let facts = by_name(items);
        let widgets = self.placed(&facts);
        let placed = |part| {
            let area = self.part_area(part, &widgets);
            let (part_of, at, kind) = match part {
                Part::Widget(at) => {
                    let widget = &self.widgets[at];
                    let kind = facts.get(widget.bind.as_str()).map(|facts| widget.shown(facts));
                    (PanelPart::Widget(widget.bind.clone()), at, kind)
                }
                Part::Label(at) => (PanelPart::Label(self.labels[at].key), at, None),
                Part::Frame(at) => (PanelPart::Frame(self.frames[at].key), at, None),
            };
            PlacedPart {
                part: part_of,
                at,
                area,
                name: self.name_of(part),
                frame: match part {
                    Part::Frame(_) => None,
                    Part::Widget(_) | Part::Label(_) => self.frame_of(&area),
                },
                kind: kind.map(|kind| kind_of(&kind)),
            }
        };
        self.read_order(&widgets).into_iter().map(placed).collect()
    }

    /// The rectangle of `part`.
    pub fn area_of(&self, part: &PanelPart, items: &[PanelItem]) -> Option<Area> {
        Some(self.part_area(self.find(part)?, &self.placed(&by_name(items))))
    }

    /// What the player calls `part`: a widget's caption, else its item's
    /// name, a label's text, and a frame's title. Empty for a frame with no
    /// title.
    pub fn part_name(&self, part: &PanelPart) -> Option<String> {
        self.find(part).map(|part| self.name_of(part))
    }

    /// [`DesignedPanel::part_name`] by number.
    fn name_of(&self, part: Part) -> String {
        match part {
            Part::Widget(index) => {
                let widget = &self.widgets[index];
                widget.caption.clone().unwrap_or_else(|| widget.bind.clone())
            }
            Part::Label(index) => self.labels[index].text.clone(),
            Part::Frame(index) => self.frames[index].title.clone().unwrap_or_default(),
        }
    }

    /// Takes away the selected frames, and with `labels` the selected
    /// labels. What a frame holds stays.
    fn remove(&mut self, selected: &BTreeSet<Part>, labels: bool) {
        let mut index = 0..;
        self.frames.retain(|_| {
            index
                .next()
                .is_some_and(|index| !selected.contains(&Part::Frame(index)))
        });
        if labels {
            let mut index = 0..;
            self.labels.retain(|_| {
                index
                    .next()
                    .is_some_and(|index| !selected.contains(&Part::Label(index)))
            });
        }
    }

    /// Sets what the label `key` says, cleaned as a name is. It needs text.
    fn set_text(&mut self, key: MarkKey, text: &str) -> Result<(), Refusal> {
        let Some(label) = self.labels.iter_mut().find(|l| l.key == key) else {
            return Ok(());
        };
        let text = clean_name(text);
        if text.is_empty() {
            return Err(Refusal::LabelNeedsText(label.text.clone()));
        }
        label.text = text;
        Ok(())
    }

    /// Sets what the widget of the item `name` is called here, or takes its
    /// caption away.
    fn set_caption(&mut self, name: &str, text: &str) {
        let caption = caption_for(name, text);
        if let Some(widget) = self.widgets.iter_mut().find(|w| w.bind == name) {
            widget.caption = caption;
        }
    }

    /// Fixes the widget of the item `name` to a controller slot, or to none.
    fn set_slot(&mut self, name: &str, slot: Option<u8>) {
        if self.widget(name).is_none() {
            return;
        }
        let slot = slot.map(i64::from);
        for widget in &mut self.widgets {
            if widget.bind == name {
                widget.slot = slot;
            } else if slot.is_some() && widget.slot == slot {
                widget.slot = None;
            }
        }
    }

    /// Sets what the frame `key` is called, or takes its title away.
    fn set_title(&mut self, key: MarkKey, title: &str) {
        if let Some(frame) = self.frames.iter_mut().find(|f| f.key == key) {
            frame.title = Some(clean_name(title)).filter(|title| !title.is_empty());
        }
    }
}

/// An item of a panel, and where it is ([`DesignedPanel::placed_parts`]).
#[derive(Debug, Clone, PartialEq)]
pub struct PlacedPart {
    /// What holds it.
    pub part: PanelPart,
    /// Its place in the panel's list of its sort: the widgets, the labels,
    /// or the frames.
    pub at: usize,
    /// Its rectangle.
    pub area: Area,
    /// What the player calls it ([`DesignedPanel::part_name`]).
    pub name: String,
    /// The frame it is in, by its place in the list. A frame is in none.
    pub frame: Option<usize>,
    /// What a widget is shown as. `None` for a label, a frame, and a widget
    /// with no item, which a settled panel never has.
    pub kind: Option<PanelKind>,
}

/// Where everything on a panel is, to work out where it goes.
#[derive(Debug, Clone)]
struct Places<'a> {
    panel: &'a DesignedPanel,
    widgets: Vec<Area>,
    labels: Vec<Area>,
    frames: Vec<Area>,
}

impl<'a> Places<'a> {
    /// The places on `panel`, on a surface with `items`.
    fn of(panel: &'a DesignedPanel, items: &[PanelItem]) -> Self {
        Self {
            panel,
            widgets: panel.placed(&by_name(items)),
            labels: panel.labels.iter().map(PanelLabel::area).collect(),
            frames: panel.frames.iter().map(PanelFrame::area).collect(),
        }
    }

    /// The rectangle of `part`.
    fn area(&self, part: Part) -> Area {
        match part {
            Part::Widget(index) => self.widgets[index],
            Part::Label(index) => self.labels[index],
            Part::Frame(index) => self.frames[index],
        }
    }

    /// Moves `part` by so much.
    fn shift(&mut self, part: Part, by: (i64, i64)) {
        let area = match part {
            Part::Widget(index) => &mut self.widgets[index],
            Part::Label(index) => &mut self.labels[index],
            Part::Frame(index) => &mut self.frames[index],
        };
        (area.x, area.y) = (area.x + by.0, area.y + by.1);
    }

    /// The selection as what moves as one: an item, and with a frame what
    /// belongs to it. In reading order.
    fn units(&self, selected: &BTreeSet<Part>) -> Vec<Unit> {
        let unit = |part: Part| Unit {
            area: self.area(part),
            parts: vec![part],
        };
        let framed = |part: &Part| matches!(part, Part::Frame(_));
        let mut frames: BTreeMap<Part, Unit> = selected
            .iter()
            .filter(|part| framed(part))
            .map(|part| (*part, unit(*part)))
            .collect();
        let widgets = (0..self.widgets.len()).map(Part::Widget);
        let mut units = Vec::new();
        for part in widgets.chain((0..self.labels.len()).map(Part::Label)) {
            // What belongs to no frame, or to one that stays, moves alone.
            let any = !frames.is_empty();
            let frame = any.then(|| self.panel.frame_of(&self.area(part))).flatten();
            let frame = frame.map(Part::Frame);
            match frame.and_then(|frame| frames.get_mut(&frame)) {
                Some(frame) => frame.parts.push(part),
                None if selected.contains(&part) => units.push(unit(part)),
                None => {}
            }
        }
        units.extend(frames.into_values());
        let order = self.panel.read_order(&self.widgets);
        let place: BTreeMap<Part, usize> = order.into_iter().enumerate().map(|(i, part)| (part, i)).collect();
        units.sort_by_key(|unit| place.get(&unit.parts[0]).copied());
        units
    }

    /// What is in the way of these places, and was not before: the two
    /// items, a widget on a widget, a frame on a frame, or a widget a frame
    /// takes in. Looks at what moved, so at nothing else.
    fn conflict(&self, before: &Self, moved: &BTreeSet<Part>) -> Option<(Part, Part)> {
        let new = |a: Part, b: Part, meets: fn(&Area, &Area) -> bool| {
            meets(&self.area(a), &self.area(b)) && !meets(&before.area(a), &before.area(b))
        };
        for part in moved {
            let others = match part {
                Part::Widget(_) => self.widgets.len(),
                Part::Frame(_) => self.frames.len(),
                Part::Label(_) => 0,
            };
            for index in 0..others {
                let other = match part {
                    Part::Widget(_) => Part::Widget(index),
                    _ => Part::Frame(index),
                };
                // A frame that overlaps one in the file must not go inside it.
                let meets = |meets| new(*part, other, meets) || new(other, *part, meets);
                if other != *part && (meets(Area::overlaps) || meets(Area::holds)) {
                    return Some((*part, other));
                }
            }
            match part {
                Part::Widget(_) => {
                    for frame in (0..self.frames.len()).map(Part::Frame) {
                        if new(frame, *part, Area::holds) {
                            return Some((*part, frame));
                        }
                    }
                }
                Part::Frame(_) => {
                    for widget in (0..self.widgets.len()).map(Part::Widget) {
                        if new(*part, widget, Area::holds) {
                            return Some((*part, widget));
                        }
                    }
                }
                Part::Label(_) => {}
            }
        }
        None
    }

    /// Writes the places to `panel`, which has the same items.
    fn write(&self, panel: &mut DesignedPanel) {
        for (widget, area) in panel.widgets.iter_mut().zip(&self.widgets) {
            widget.at = (area.x, area.y);
        }
        for (label, area) in panel.labels.iter_mut().zip(&self.labels) {
            label.at = (area.x, area.y);
        }
        for (frame, area) in panel.frames.iter_mut().zip(&self.frames) {
            frame.at = (area.x, area.y);
        }
    }
}

/// Selected items that move as one.
#[derive(Debug, Clone)]
struct Unit {
    area: Area,
    parts: Vec<Part>,
}

/// The rectangle around `areas`, or `None` for none.
fn around(areas: impl IntoIterator<Item = Area>) -> Option<Area> {
    areas.into_iter().reduce(|a, b| {
        let (x, y) = (a.x.min(b.x), a.y.min(b.y));
        Area::wide((x, y), (a.right().max(b.right()) - x, a.bottom().max(b.bottom()) - y))
    })
}

#[cfg(test)]
mod tests;

/// The caption that `text`, typed for the widget of the item `name`, gives:
/// the text cleaned as a name, or none when that is empty or the name
/// itself. The inspector asks it too, so its Undo hover text agrees with
/// what a commit stores.
pub fn caption_for(name: &str, text: &str) -> Option<String> {
    Some(clean_name(text)).filter(|text| !text.is_empty() && *text != name)
}
