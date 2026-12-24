//! The pane's Edit mode: arranging the panel of the level shown (panels.md,
//! Edit; Arranging).
//!
//! The canvas draws the marks and says what the pointer did
//! ([`kudelma_canvas::PanelEdit`], [`kudelma_canvas::EditEvent`]). What a change
//! does to a panel is in `kudelma_patch::arrange`. Here is what lies between:
//! whether Edit is on, what is selected, and what has the focus. All three
//! hold an item by its name, never by its place in a list.

use super::{Pane, controls_id, surface_id};
use crate::App;
use crate::alerts::Severity;
use crate::canvas::View;
use crate::snapshot::{EditItemShown, EditShown};
use kudelma_canvas::{CanvasEvent, EditItem, EditKind, PanelEdit, WidgetViewKind};
use kudelma_patch::PanelKind;
use kudelma_patch::arrange::{PanelPart, PlacedPart};
use kudelma_patch::panel::Area;
use kudelma_ui::Effects;
use kudelma_ui_core::{Rect, UiId};
use std::collections::{BTreeSet, HashMap};
use std::sync::atomic::{AtomicU64, Ordering};

pub(crate) mod access;
pub(crate) mod change;
pub(crate) mod choices;
pub(crate) mod expose;
pub(crate) mod inspect;
pub(crate) mod keys;
pub(crate) mod menu;
mod pointer;
mod range;
mod remove;
pub(crate) mod rename;
mod texts;

/// What turning Edit on says.
pub(crate) const ON: &str =
    "Edit mode on. Controls do not change values. Tab goes between items, arrows move them. Escape to leave.";

/// What turning Edit off says.
pub(crate) const OFF: &str = "Play mode.";

/// What input that would change a value says, once for each time Edit is
/// turned on.
const NO_VALUES: &str = "Edit mode: values do not change. Turn Edit off to play.";

/// What a click in MIDI learn says, once for each time Edit is turned on.
const NO_LEARN: &str = "Edit mode: turn Edit off to map controllers.";

/// What the pane's Edit mode asks.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Message {
    /// Turn Edit on or off.
    Toggle,
    /// A key on an item, the grip, or the pane itself.
    Key(keys::Pressed),
    /// An arrow key came up.
    ArrowUp(kudelma_patch::arrange::Way),
    /// Select this item alone, as a click does.
    Select(PanelPart),
    /// Open the menu of this item, or of the panel's grip.
    OpenMenu(Stop),
    /// A command of the Arrange menu, or of the header.
    Command(menu::Command),
    /// A command of an item's menu.
    OnItem(PanelPart, menu::Command),
    /// What happened to the inspector's field of a row of an item.
    Field(inspect::Row, inspect::Field),
    /// Goes to the row of an item that its menu names.
    GoTo(PanelPart, inspect::Row),
    /// A choice in the inspector's list of a row of an item.
    Chose(inspect::Row, usize),
    /// A click on Arrange, by the pointer or the keys, or a screen reader's.
    Arrange {
        /// A screen reader's.
        reader: bool,
    },
    /// Open the Arrange menu, with `by_key` from its first item.
    OpenArrange {
        /// The keys or a screen reader opened it.
        by_key: bool,
    },
}

/// What the panel's grip is called.
const GRIP: &str = "Panel size";

/// What can have the focus in the panel while Edit is on.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Stop {
    /// An item.
    Item(PanelPart),
    /// The panel's grip.
    Size,
}

/// One item of the panel, as Edit shows it.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Item {
    /// What holds it.
    pub(crate) part: PanelPart,
    /// Its UI ID, made from what holds it.
    pub(crate) id: UiId,
    /// The number of a widget's rows in the inspector. It stays through a
    /// rename. 0 for a label and a frame, whose keys never change.
    pub(super) row: u64,
    /// What the player calls it: its caption, its text, or its title. Empty
    /// for a frame with no title.
    pub(crate) name: String,
    /// What it is, in a word: "knob", "label", or "frame".
    pub(crate) word: &'static str,
    /// The title of the frame it is in. Empty for a frame with no title.
    pub(crate) within: Option<String>,
    /// Its place on the grid.
    pub(crate) area: Area,
    /// Where it is, in world units.
    bounds: Rect,
    /// Which of the panel's widgets it is, when it is one.
    widget: Option<usize>,
    /// It can be made larger.
    grows: bool,
    /// It is a meter with a clip light.
    pub(crate) clips: bool,
    /// What a widget can be shown as. Empty where there is one choice.
    kinds: Vec<PanelKind>,
    /// What a widget is shown as.
    kind: Option<PanelKind>,
    /// The controller slot a widget is fixed to.
    slot: Option<i64>,
}

impl Item {
    /// What a screen reader calls it: "Cutoff, knob", "Filter, frame".
    pub(crate) fn said(&self) -> String {
        if self.name.is_empty() {
            "Frame, no title".to_string()
        } else {
            format!("{}, {}", self.name, self.word)
        }
    }

    /// Its name at the start of a line.
    pub(crate) fn called(&self) -> &str {
        if self.name.is_empty() { "Frame" } else { &self.name }
    }

    /// What kind of mark it has.
    fn kind(&self) -> EditKind {
        match self.part {
            PanelPart::Widget(_) => EditKind::Widget,
            PanelPart::Label(_) => EditKind::Label,
            PanelPart::Frame(_) => EditKind::Frame,
        }
    }
}

/// Where the focus goes when the item that has it goes.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
enum After {
    /// To the pane itself.
    #[default]
    Pane,
    /// To the next item in reading order, else to the one before.
    Next,
    /// As [`After::Next`], and to the first item that comes back.
    Returned,
}

/// What Edit holds.
#[derive(Debug, Default)]
pub(crate) struct Edit {
    /// Edit is on.
    on: bool,
    /// What is selected.
    selected: BTreeSet<PanelPart>,
    /// What has the focus, while the pane's element has it. `None` is the
    /// pane itself.
    focus: Option<Stop>,
    /// The items, in reading order. Empty while Edit is off.
    items: Vec<Item>,
    /// The panel's size, in grid units.
    size: (u8, u8),
    /// Where the panel's text is, while Edit is on.
    texts: texts::Texts,
    /// `texts` is as MIDI learn shows it.
    texts_learned: bool,
    /// What the canvas marks.
    marks: PanelEdit,
    /// What [`PanelEdit::reveal`] last showed.
    revealed: Option<Reveal>,
    /// Moves when a node for a screen reader would change.
    version: u64,
    /// The change in progress: a drag, or an arrow key that is down.
    open: Option<change::Open>,
    /// It was said that values do not change.
    said_values: bool,
    /// It was said that nothing is armed.
    said_learn: bool,
    /// Where the focus goes when its item goes.
    after: After,
    /// The canvas's selection at the last look at it, so that a tile that
    /// joins it is seen.
    tiles: BTreeSet<u32>,
    /// The text being typed in the inspector, and whose it is.
    draft: Option<inspect::Draft>,
}

/// What the panel scrolls to: the part, and where it is.
#[derive(Debug, Clone, PartialEq)]
struct Reveal {
    id: UiId,
    bounds: Rect,
}

impl Edit {
    /// The text of `item` itself.
    fn texts_of(&self, item: &Item) -> &[Rect] {
        item.widget.map_or(&[], |at| self.texts.widget(at))
    }

    /// Where `item` is with its text, in world units.
    fn whole(&self, item: &Item) -> Rect {
        self.texts_of(item).iter().copied().fold(item.bounds, Rect::union)
    }

    /// What the canvas marks, where it marks anything.
    pub(crate) fn marks(&self) -> Option<&PanelEdit> {
        (self.on || !self.marks.items.is_empty()).then_some(&self.marks)
    }

    /// True while a text is typed in the inspector that the panel does not
    /// have yet.
    pub(crate) fn has_draft(&self) -> bool {
        self.draft.is_some()
    }

    /// What it shows, for the snapshot.
    pub(super) fn shown(&self) -> Option<EditShown> {
        let item = |item: &Item| EditItemShown {
            id: item.id.clone(),
            said: item.said(),
            area: (item.area.x, item.area.y, item.area.w, item.area.h),
            selected: self.selected.contains(&item.part),
        };
        let focus = self.focus.as_ref().and_then(|stop| match stop {
            Stop::Item(part) => self.item(part).map(Item::said),
            Stop::Size => Some(GRIP.to_string()),
        });
        self.on.then(|| EditShown {
            size: self.size,
            items: self.items.iter().map(item).collect(),
            focus,
        })
    }

    /// True while a plain arrow on the pane scrolls it: nothing has the focus
    /// in the panel, and nothing is selected that it would move.
    pub(super) fn arrows_scroll(&self) -> bool {
        self.focus.is_none() && self.selected.is_empty()
    }

    /// What has the focus in the panel.
    pub(crate) fn focus(&self) -> Option<&Stop> {
        self.focus.as_ref()
    }

    /// A number that moves when a node for a screen reader would change.
    pub(crate) fn version(&self) -> u64 {
        self.version
    }

    /// The item `part` holds.
    pub(crate) fn item(&self, part: &PanelPart) -> Option<&Item> {
        self.items.iter().find(|item| item.part == *part)
    }

    /// What Tab goes through: the items, then the panel's grip.
    pub(super) fn stops(&self) -> Vec<Stop> {
        let items = self.items.iter().map(|item| Stop::Item(item.part.clone()));
        items.chain([Stop::Size]).filter(|_| self.on).collect()
    }

    /// The width the pane keeps while something is dragged.
    pub(super) fn held_width(&self) -> Option<f32> {
        self.open.as_ref().and_then(change::Open::pane_width)
    }
}

/// The pane's Edit toggle.
pub(crate) fn edit_id() -> UiId {
    surface_id().with("edit")
}

/// The Arrange button.
pub(crate) fn arrange_id() -> UiId {
    surface_id().with("arrange")
}

/// The Label button.
pub(crate) fn label_id() -> UiId {
    surface_id().with("label")
}

/// The Frame button.
pub(crate) fn frame_id() -> UiId {
    surface_id().with("frame")
}

/// The list box of the items of the panel of `tile`.
pub(crate) fn items_id(tile: u32) -> UiId {
    controls_id().with(tile).with("items")
}

/// The panel's grip.
pub(crate) fn size_id(tile: u32) -> UiId {
    controls_id().with(tile).with("size")
}

/// The UI ID of `part` of the panel of `tile`: an item's name never changes
/// with its place.
fn item_id(tile: u32, part: &PanelPart) -> UiId {
    let items = items_id(tile);
    match part {
        PanelPart::Widget(name) => items.with("exposed").with(name.as_str()),
        PanelPart::Label(key) => items.with("label").with(key.number()),
        PanelPart::Frame(key) => items.with("frame").with(key.number()),
    }
}

/// A number for the rows of a widget that no other widget's have.
fn next_row() -> u64 {
    static NEXT: AtomicU64 = AtomicU64::new(1);
    NEXT.fetch_add(1, Ordering::Relaxed)
}

/// True for a widget that can be made larger than its own size.
fn grows(kind: &WidgetViewKind) -> bool {
    matches!(kind, WidgetViewKind::Meter { .. } | WidgetViewKind::Scope { .. })
}

/// True for an event of the pane's canvas that Edit takes. The rest would
/// change a value. The camera's changes none: an expose drag follows it.
pub(super) fn takes(event: &CanvasEvent) -> bool {
    matches!(
        event,
        CanvasEvent::PointerDown
            | CanvasEvent::Edit(_)
            | CanvasEvent::GestureEnd
            | CanvasEvent::GridRelease { .. }
            | CanvasEvent::GridCancel { .. }
            | CanvasEvent::ButtonReleased { .. }
            | CanvasEvent::KeyUp { .. }
            | CanvasEvent::EditGroupEnd
            | CanvasEvent::EditGroupDue { .. }
            | CanvasEvent::ArrowReleased { .. }
            | CanvasEvent::FocusChanged(None)
            | CanvasEvent::VisibleDisplays(_)
            | CanvasEvent::VisibleControls(_)
            | CanvasEvent::TraceDetail(_)
            | CanvasEvent::Camera(_)
    )
}

impl Pane {
    /// The UI ID of what has the focus in the panel while Edit is on.
    pub(crate) fn edit_focus_id(&self) -> Option<UiId> {
        let edit = &self.edit;
        match edit.focus.as_ref().filter(|_| edit.on)? {
            Stop::Item(part) => edit.item(part).map(|item| item.id.clone()),
            Stop::Size => Some(size_id(self.tile()?.id)),
        }
    }

    /// What the part `id` of the panel is, while Edit is on and it is there.
    pub(crate) fn edit_stop_of(&self, id: &UiId) -> Option<Stop> {
        let edit = &self.edit;
        if !edit.on {
            return None;
        }
        if self.tile().is_some_and(|tile| *id == size_id(tile.id)) {
            return Some(Stop::Size);
        }
        let item = edit.items.iter().find(|item| item.id == *id)?;
        Some(Stop::Item(item.part.clone()))
    }
}

impl App {
    /// True while the pane's panel is arranged.
    pub(crate) fn panel_edited(&self) -> bool {
        self.pane_open && self.session.pane.edit.on
    }

    /// Carries out a message of Edit.
    pub(crate) fn edit_message(&mut self, message: Message) {
        match message {
            Message::Toggle => self.toggle_edit(),
            // Any of the rest can come after Edit was turned off.
            _ if !self.panel_edited() => {}
            Message::Key(key) => self.edit_key(key),
            Message::ArrowUp(way) => self.edit_arrow_up(way),
            Message::Select(part) => self.select_for_reader(part),
            Message::OpenMenu(stop) => self.open_edit_menu(stop, None, true),
            Message::Command(command) => {
                // A button of the header keeps the keys of a press, also
                // where the command is refused.
                let button = match command {
                    menu::Command::AddLabel => Some(label_id()),
                    menu::Command::AddFrame => Some(frame_id()),
                    _ => None,
                };
                if let Some(button) = button {
                    self.effect(Effects::focus_as_input(button));
                }
                self.edit_command(command);
            }
            Message::OnItem(part, command) => self.item_command(&part, command),
            Message::Arrange { reader } => self.press_arrange(reader),
            Message::OpenArrange { by_key } => self.open_arrange(by_key),
            Message::Field(row, event) => self.edit_field(row, event),
            Message::GoTo(part, row) => self.go_to_row(&part, row),
            Message::Chose(row, index) => self.edit_chose(row, index),
        }
    }

    /// Turns Edit on or off, from its toggle, which keeps the focus.
    fn toggle_edit(&mut self) {
        if !self.pane_open {
            return;
        }
        if self.session.pane.edit.on {
            let refused = self.leaving_edit();
            self.say_with(OFF, refused);
        } else {
            self.enter_edit();
        }
        self.effect(Effects::focus_as_input(edit_id()));
    }

    /// Turns Edit on. What is held in the pane ends.
    fn enter_edit(&mut self) {
        self.end_what_the_pane_holds();
        self.session.pane.edit = Edit {
            on: true,
            version: self.session.pane.edit.version + 1,
            marks: std::mem::take(&mut self.session.pane.edit.marks),
            tiles: self.session.selection.clone(),
            ..Edit::default()
        };
        self.refresh_pane();
        self.alerts.announce(ON);
    }

    /// Turns Edit off, with no word. What is held in the pane ends. Keys
    /// that were on a button that goes are on the pane itself.
    pub(crate) fn leave_edit(&mut self) {
        if !self.session.pane.edit.on {
            return;
        }
        self.end_what_the_pane_holds();
        self.end_field();
        let gone = [arrange_id(), label_id(), frame_id()];
        let keys_go = self.focus.as_ref().is_some_and(|focus| gone.contains(focus));
        let edit = &mut self.session.pane.edit;
        *edit = Edit {
            version: edit.version + 1,
            marks: PanelEdit {
                reveal: edit.marks.reveal,
                ..PanelEdit::default()
            },
            ..Edit::default()
        };
        if keys_go && self.pane_open {
            self.effect(Effects::focus(controls_id()));
        }
    }

    /// [`App::leave_edit`], and why a text that was still typed was refused,
    /// for the words that follow.
    pub(crate) fn leaving_edit(&mut self) -> Option<(String, Severity)> {
        let words = self.words_of(Self::leave_edit);
        words.filter(|(_, severity)| *severity >= Severity::Warning)
    }

    /// Ends a button that is down, a knob that is turned, a typed field, an
    /// open list, a menu, a drag, and a held arrow in the pane.
    fn end_what_the_pane_holds(&mut self) {
        if self.overlays.pane_menu().is_some() {
            self.overlays.close_tile_menu();
        }
        self.close_slider_gesture();
        self.release_view(View::Pane);
        if std::mem::take(&mut self.session.pane.gesture) {
            self.view_event(View::Pane, CanvasEvent::GestureEnd);
        }
        if self.view_has_focus(View::Pane) {
            self.view_event(View::Pane, CanvasEvent::EditGroupEnd);
        }
        if self.a11y.focus_in(View::Pane).is_some() {
            self.view_event(View::Pane, CanvasEvent::FocusChanged(None));
            self.a11y.request_in(View::Pane, None);
        }
    }

    /// Says once that values do not change.
    fn say_no_values(&mut self) {
        if !std::mem::replace(&mut self.session.pane.edit.said_values, true) {
            self.alerts.announce(NO_VALUES);
        }
    }

    /// Puts the focus in the panel on `stop`, or on the pane itself.
    pub(crate) fn focus_edit(&mut self, stop: Option<Stop>) {
        self.session.pane.edit.focus = stop;
        self.session.outline.focus_port = None;
        self.effect(Effects::focus(controls_id()));
    }

    /// Selects `part` alone and focuses it.
    fn select_alone(&mut self, part: PanelPart) {
        if self.session.pane.edit.item(&part).is_some() {
            self.recounting(|edit| edit.selected = [part.clone()].into());
            self.session.pane.edit.focus = Some(Stop::Item(part));
        }
    }

    /// Changes the selection by `change`, which says nothing, unless the
    /// status line still shows how many items there were: then it shows how
    /// many there are.
    fn recounting(&mut self, change: impl FnOnce(&mut Edit)) {
        let before = self.selected_words();
        let shown = self.alerts.status() == before;
        change(&mut self.session.pane.edit);
        if shown && self.selected_words() != before {
            self.say_selected();
        }
    }

    /// Adds `part` to the selection, or removes it, and says how many there
    /// are.
    fn toggle_selected(&mut self, part: &PanelPart) {
        let edit = &mut self.session.pane.edit;
        if edit.item(part).is_none() {
            return;
        }
        if !edit.selected.remove(part) {
            edit.selected.insert(part.clone());
        }
        self.say_selected();
    }

    /// Selects nothing. The focus stays.
    fn clear_selected(&mut self) {
        self.recounting(|edit| edit.selected.clear());
    }

    /// How many items are selected, in words.
    fn selected_words(&self) -> String {
        match self.session.pane.edit.selected.len() {
            0 => "Nothing selected".to_string(),
            count => format!("{} selected", crate::outline::count(count, "item")),
        }
    }

    /// Says how many items are selected.
    fn say_selected(&mut self) {
        let words = self.selected_words();
        self.alerts.announce(words);
    }

    /// A tile that came into the canvas's selection, by any command, leaves
    /// nothing selected in the pane.
    fn follow_the_canvas(&mut self) {
        let edit = &mut self.session.pane.edit;
        if !self.session.selection.is_subset(&edit.tiles) {
            edit.selected.clear();
        }
        edit.tiles.clone_from(&self.session.selection);
    }

    /// A tile was selected on the canvas: nothing is in the pane.
    pub(crate) fn canvas_selected(&mut self) {
        self.session.pane.edit.selected.clear();
    }

    /// The items of the panel shown, in reading order.
    fn edit_items(&self) -> Vec<Item> {
        let session = &self.session;
        let pane = &session.pane;
        let graph = session.controller.graph();
        let arranging = session.hierarchy.arranging(graph, &session.level);
        let (Some(tile), Some(arranging)) = (pane.tile(), arranging) else {
            return Vec::new();
        };
        let panel = arranging.panel();
        let shown_at: HashMap<&str, usize> = (pane.names.iter().enumerate())
            .filter_map(|(at, name)| Some((name.as_deref()?, at)))
            .collect();
        let facts: HashMap<&str, _> = (arranging.items().iter())
            .map(|(name, facts)| (name.as_str(), facts))
            .collect();
        let shown = |placed: PlacedPart| {
            let mut widget = None;
            let mut kinds = Vec::new();
            let mut slot = None;
            let (bounds, word, grows, clips) = match &placed.part {
                PanelPart::Widget(name) => {
                    let at = *shown_at.get(name.as_str())?;
                    let view = tile.panel.widgets.get(at)?;
                    widget = Some(at);
                    kinds = facts
                        .get(name.as_str())
                        .map_or_else(Vec::new, |facts| menu::kinds(facts));
                    slot = panel.widget(name).and_then(|widget| widget.slot);
                    (
                        tile.widget_bounds(at)?,
                        menu::kind_words(placed.kind?).1,
                        grows(&view.kind),
                        super::menu::has_clip_light(view),
                    )
                }
                PanelPart::Label(_) => (tile.label_bounds(placed.at)?, "label", false, false),
                PanelPart::Frame(_) => (tile.frame_bounds(placed.at)?, "frame", true, false),
            };
            let frame = placed.frame.and_then(|frame| panel.frames.get(frame));
            Some(Item {
                id: item_id(tile.id, &placed.part),
                row: 0,
                name: placed.name,
                word,
                within: frame.map(|frame| frame.title.clone().unwrap_or_default()),
                area: placed.area,
                bounds,
                widget,
                grows,
                clips,
                kinds,
                kind: placed.kind,
                slot,
                part: placed.part,
            })
        };
        let placed = panel.placed_parts(arranging.items());
        placed.into_iter().filter_map(shown).collect()
    }

    /// Reads the panel's items again, after the panel changed. What is gone
    /// leaves the selection and the focus.
    pub(super) fn refresh_edit(&mut self) {
        if !self.panel_edited() {
            return;
        }
        let items = self.edit_items();
        self.read_the_texts();
        let pane = &mut self.session.pane;
        let size = pane.tile().map_or((0, 0), |tile| (tile.panel.width, tile.panel.height));
        let edit = &mut pane.edit;
        let before = std::mem::replace(&mut edit.items, items);
        let rows: HashMap<&PanelPart, u64> = before.iter().map(|old| (&old.part, old.row)).collect();
        for item in &mut edit.items {
            if matches!(item.part, PanelPart::Widget(_)) {
                item.row = rows.get(&item.part).copied().unwrap_or_else(next_row);
            }
        }
        edit.size = size;
        let here = |part: &PanelPart| edit.items.iter().any(|item| item.part == *part);
        edit.selected.retain(|part| here(part));
        if edit.after == After::Returned
            && let Some(new) = (edit.items.iter()).find(|item| !before.iter().any(|old| old.part == item.part))
        {
            edit.focus = Some(Stop::Item(new.part.clone()));
            return;
        }
        let Some(Stop::Item(part)) = &edit.focus else { return };
        if here(part) {
            return;
        }
        let place = before.iter().position(|item| item.part == *part);
        let near = place.filter(|_| edit.after != After::Pane).and_then(|place| {
            let (earlier, later) = before.split_at(place);
            let mut beside = later.iter().chain(earlier.iter().rev());
            beside.find(|item| here(&item.part)).map(|item| item.part.clone())
        });
        edit.focus = near.map(Stop::Item);
    }

    /// Reads where the panel's text is.
    fn read_the_texts(&mut self) {
        let learn = self.session.learn.shown();
        let texts = (self.session.pane.tile()).map(|tile| texts::Texts::of(tile, learn));
        let learned = learn.is_some();
        let edit = &mut self.session.pane.edit;
        edit.texts = texts.unwrap_or_default();
        edit.texts_learned = learned;
    }

    /// Runs `change`, after which the focus of an item that goes is on the
    /// next one in reading order. With `returned`, the focus goes to the
    /// first item that comes.
    pub(crate) fn keeping_edit_focus(&mut self, returned: bool, change: impl FnOnce(&mut Self)) {
        self.session.pane.edit.after = if returned { After::Returned } else { After::Next };
        change(self);
        self.session.pane.edit.after = After::default();
    }

    /// Works out what the canvas marks, after an update: the items of a panel
    /// that is edited, or the meter that More's highlighted item names.
    pub(crate) fn mark_the_panel(&mut self) {
        if !self.pane_open {
            return;
        }
        self.follow_the_canvas();
        self.settle_field();
        self.end_the_panes_hint();
        // A mapping changes a caption without a change of the panel.
        if self.session.pane.edit.on && (self.session.learn.is_on() || self.session.pane.edit.texts_learned) {
            self.read_the_texts();
        }
        let ring = self.view_has_focus(View::Pane) && self.focus_by_key;
        let pane = &self.session.pane;
        let edit = &pane.edit;
        let mut reveal = None;
        let mut marks = PanelEdit {
            editing: edit.on,
            reveal: edit.marks.reveal,
            ..PanelEdit::default()
        };
        if edit.on {
            let focus = edit.focus.as_ref().filter(|_| self.view_has_focus(View::Pane));
            let focused = |item: &Item| focus == Some(&Stop::Item(item.part.clone()));
            // While an item's menu is open, the item shows whose menu it is.
            let menu = self.overlays.pane_menu().and_then(super::menu::PaneMenu::stop);
            let asked = |item: &Item| menu == Some(Stop::Item(item.part.clone()));
            marks.items = (edit.items.iter())
                .map(|item| EditItem {
                    id: item.id.clone(),
                    kind: item.kind(),
                    bounds: item.bounds,
                    texts: edit.texts_of(item).to_vec(),
                    selected: edit.selected.contains(&item.part),
                    menu: asked(item),
                    focused: ring && focused(item),
                    grows: item.grows,
                })
                .collect();
            marks.texts.clone_from(&edit.texts.all);
            marks.size_focused = ring && focus == Some(&Stop::Size);
            reveal = match focus {
                Some(Stop::Item(part)) => edit.item(part).map(|item| (item.id.clone(), edit.whole(item))),
                Some(Stop::Size) => pane
                    .edit_focus_id()
                    .zip(kudelma_canvas::panel_grip(&pane.scene, self.pane_zoom())),
                None => None,
            };
            // What is dragged stays under the pointer.
            if edit.held_width().is_some() {
                reveal = edit.revealed.clone().map(|reveal| (reveal.id, reveal.bounds));
            }
        } else if let Some((id, widget, bounds)) = self.meter_named_by_more() {
            let tile = self.session.pane.tile();
            let texts = tile.map(|tile| texts::Texts::of(tile, self.session.learn.shown()));
            let texts = texts.unwrap_or_default();
            let own = texts.widget(widget).to_vec();
            marks.texts.clone_from(&texts.all);
            marks.items.push(EditItem {
                id: id.clone(),
                kind: EditKind::Widget,
                bounds,
                texts: own,
                selected: true,
                menu: false,
                focused: false,
                grows: false,
            });
            reveal = Some((id, bounds));
        }
        let reveal = reveal.map(|(id, bounds)| Reveal { id, bounds });
        let edit = &mut self.session.pane.edit;
        if reveal != edit.revealed {
            marks.reveal = (
                marks.reveal.0 + u64::from(reveal.is_some()),
                reveal.as_ref().map(|reveal| reveal.bounds),
            );
            edit.revealed = reveal;
        }
        if marks != edit.marks {
            edit.marks = marks;
            edit.version += 1;
        }
    }

    /// The rows the header has beyond its first, and the pane's title's end.
    pub(super) fn edit_title(&self) -> &'static str {
        if self.session.pane.edit.on { " (editing)" } else { "" }
    }
}

#[cfg(test)]
mod tests;
