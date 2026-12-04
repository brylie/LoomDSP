//! The menus of Edit: Arrange, an item's menu, and the panel's (panels.md,
//! The Arrange menu; An item's menu).

use super::change::What;
use super::inspect::Row;
use super::{Stop, arrange_id};
use crate::App;
use crate::menus::{MenuItem, MenuKind, MenuModel};
use crate::overlays::{ContextMenu, Overlay};
use crate::pane::menu::{Message as PaneMessage, PaneMenu, menu_id};
use loom_patch::PanelKind;
use loom_patch::arrange::{Arranging, Change, Edge, Line, PanelPart, PlacedPart, Way};
use loom_ui_core::{Point, UiId};

/// A command of Edit.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Command {
    /// Puts the selection on one line.
    Align(Edge),
    /// Makes the gaps equal.
    Distribute(Line),
    /// Moves the selection by one unit.
    Move(Way),
    /// Makes the selected item, or with none selected the panel, larger or
    /// smaller by one unit.
    Grow(Way),
    /// Makes the panel larger or smaller by one unit.
    GrowPanel(Way),
    /// Draws a frame around the selection.
    Group,
    /// Takes away the selected frames.
    Ungroup,
    /// Makes the panel lay itself out again.
    Reset,
    /// Selects every item.
    SelectAll,
    /// Selects nothing.
    ClearSelection,
    /// Adds the item to the selection, or removes it.
    Toggle,
    /// Shows the widget as this.
    ShowAs(PanelKind),
    /// Takes the widget off the panel.
    Unexpose,
    /// Removes the selection.
    Delete,
    /// Goes to the field of the label's text, of the frame's title, or of
    /// the widget's caption.
    EditText,
    /// Goes to the list of the widget's controller slot.
    Slot,
    /// Adds a label.
    AddLabel,
    /// Adds a frame.
    AddFrame,
}

/// The kinds that a widget can be shown as, as the menu lists them.
const KINDS: [PanelKind; 13] = [
    PanelKind::Knob,
    PanelKind::Fader,
    PanelKind::HorizontalFader,
    PanelKind::Number,
    PanelKind::Toggle,
    PanelKind::Segmented,
    PanelKind::Radio,
    PanelKind::Select,
    PanelKind::Button,
    PanelKind::Light,
    PanelKind::Readout,
    PanelKind::Meter,
    PanelKind::Scope,
];

/// What a kind of widget is called, in a menu and in a line.
pub(super) fn kind_words(kind: PanelKind) -> (&'static str, &'static str) {
    match kind {
        PanelKind::Knob => ("Knob", "knob"),
        PanelKind::Fader => ("Fader", "fader"),
        PanelKind::HorizontalFader => ("Horizontal fader", "horizontal fader"),
        PanelKind::Number => ("Number", "number"),
        PanelKind::Toggle => ("Toggle", "toggle"),
        PanelKind::Radio => ("Radio buttons", "radio buttons"),
        PanelKind::Select => ("Select list", "select list"),
        PanelKind::Segmented => ("Segmented control", "segmented control"),
        PanelKind::Button => ("Button", "button"),
        PanelKind::Light => ("Light", "light"),
        PanelKind::Readout => ("Readout", "readout"),
        PanelKind::Meter => ("Meter", "meter"),
        PanelKind::Scope => ("Scope", "scope"),
        PanelKind::Unknown => ("Control", "control"),
    }
}

/// The key of a kind in a UI ID.
fn kind_key(kind: PanelKind) -> String {
    kind_words(kind).1.replace(' ', "-")
}

/// How the Alt key is named.
const ALT: &str = if cfg!(target_os = "macos") { "Option" } else { "Alt" };

/// How the key for shortcuts is named.
const SHORTCUT: &str = if cfg!(target_os = "macos") { "Cmd" } else { "Ctrl" };

/// What a way is called in a menu, and the arrow key's name.
fn way_word(way: Way) -> &'static str {
    match way {
        Way::Left => "left",
        Way::Right => "right",
        Way::Up => "up",
        Way::Down => "down",
    }
}

/// The name of an arrow key.
fn arrow_key(way: Way) -> &'static str {
    match way {
        Way::Left => "Left",
        Way::Right => "Right",
        Way::Up => "Up",
        Way::Down => "Down",
    }
}

/// What growing that way is called: its label, and its word in a line.
fn grow_words(way: Way) -> (&'static str, &'static str) {
    match way {
        Way::Right => ("Wider", "wider"),
        Way::Left => ("Narrower", "narrower"),
        Way::Down => ("Taller", "taller"),
        Way::Up => ("Shorter", "shorter"),
    }
}

/// The ways of growing, as a menu lists them.
const GROW: [Way; 4] = [Way::Right, Way::Left, Way::Down, Way::Up];

/// The ways of moving, as a menu lists them.
const MOVE: [Way; 4] = [Way::Left, Way::Right, Way::Up, Way::Down];

/// The edges of Align, as the menu lists them: the key, the name, and what
/// it takes.
const EDGES: [(&str, &str, Edge); 6] = [
    ("align-left", "Align left", Edge::Left),
    ("align-right", "Align right", Edge::Right),
    ("align-top", "Align top", Edge::Top),
    ("align-bottom", "Align bottom", Edge::Bottom),
    ("align-centre", "Align centre", Edge::Centre),
    ("align-middle", "Align middle", Edge::Middle),
];

/// The lines of Distribute, as the menu lists them.
const LINES: [(&str, &str, Line); 2] = [
    ("distribute-horizontally", "Distribute horizontally", Line::Horizontal),
    ("distribute-vertically", "Distribute vertically", Line::Vertical),
];

/// An item of one of the menus.
fn item(id: UiId, label: impl Into<String>, message: crate::Message) -> MenuItem {
    MenuItem {
        id,
        label: label.into(),
        description: None,
        key: None,
        checked: None,
        parted: false,
        message: Some(message),
    }
}

/// `item`, with a line over it where it is the `first` of its kind.
fn parted(first: bool, item: MenuItem) -> MenuItem {
    MenuItem { parted: first, ..item }
}

/// Why `change` cannot act on `parts`, which are selected, in words.
fn why_not(arranging: &Arranging, parts: &[PanelPart], change: &Change) -> Option<String> {
    (arranging.why_not(parts, change)).map(|refusal| refusal.to_string())
}

/// A message of Edit, for the app.
fn message(message: super::Message) -> crate::Message {
    crate::Message::PanelEdit(message)
}

impl MenuItem {
    /// Dimmed, as `why` says.
    fn off(mut self, why: Option<String>) -> Self {
        if why.is_some() {
            self.message = None;
            self.description = why;
        }
        self
    }

    /// With the key that does the same.
    fn with_key(mut self, key: impl Into<String>) -> Self {
        self.key = Some(key.into());
        self
    }
}

/// Where the rows of the Arrange menu are keyed: it can scroll.
pub(crate) fn arrange_list_id() -> UiId {
    menu_id().with("list")
}

impl App {
    /// The parts selected, in order.
    pub(super) fn selected_parts(&self) -> Vec<PanelPart> {
        self.session.pane.edit.selected.iter().cloned().collect()
    }

    /// A click on Arrange gives it the keys, and then, on the next turn, the
    /// menu opens over it, so a menu that closes gives them back to it.
    pub(super) fn press_arrange(&mut self, reader: bool) {
        let by_key = reader || self.window_now.by_key;
        self.effect(loom_ui::Effects::focus_as_input(arrange_id()));
        self.post(crate::Message::PanelEdit(super::Message::OpenArrange { by_key }));
    }

    /// Opens the Arrange menu, from the keys on its first item.
    pub(super) fn open_arrange(&mut self, by_key: bool) {
        let Some(tile) = self.pane_tile() else { return };
        self.close_slider_gesture();
        let menu = PaneMenu::Arrange { tile };
        self.overlays.open(Overlay::Menu(ContextMenu::Pane(menu)));
        if by_key {
            self.menu_move(0);
        }
    }

    /// Opens the menu of an item, or of the panel's grip: at `at` in the
    /// window, or with `by_key` at the part, with its first item taken.
    pub(super) fn open_edit_menu(&mut self, stop: Stop, at: Option<Point>, by_key: bool) {
        self.close_slider_gesture();
        let Some(tile) = self.pane_tile() else { return };
        let at = at.unwrap_or_else(|| self.menu_place(&stop));
        let menu = match stop {
            Stop::Item(part) => PaneMenu::Item { part, at, tile },
            Stop::Size => PaneMenu::Size { at, tile },
        };
        self.session.pane.edit.focus = Some(menu.stop().unwrap_or(Stop::Size));
        self.overlays.open(Overlay::Menu(ContextMenu::Pane(menu)));
        if by_key {
            self.menu_move(0);
        }
    }

    /// Where the menu of `stop` opens from the keys: at its bottom-left
    /// corner, inside the pane.
    fn menu_place(&self, stop: &Stop) -> Point {
        let pane = &self.session.pane;
        let bounds = match stop {
            Stop::Item(part) => pane.edit.item(part).map(|item| item.bounds),
            Stop::Size => loom_canvas::panel_grip(&pane.scene, self.pane_zoom()),
        };
        let (Some(view), Some(bounds)) = (self.window_now.pane, bounds) else {
            return Point::ORIGIN;
        };
        let corner = Point::new(bounds.x, bounds.y + bounds.height);
        let at = view.camera.to_screen(corner);
        Point::new(
            view.bounds.x + at.x.clamp(0.0, view.bounds.width),
            view.bounds.y + at.y.clamp(0.0, view.bounds.height),
        )
    }

    /// A command of the menu of `part`. It acts on the selection when `part`
    /// is in one of several, and otherwise selects `part` alone first.
    pub(super) fn item_command(&mut self, part: &PanelPart, command: Command) {
        let edit = &self.session.pane.edit;
        if command == Command::Toggle {
            self.overlays.close_tile_menu();
            return self.toggle_selected(part);
        }
        let several = edit.selected.len() > 1 && edit.selected.contains(part);
        if !several {
            self.select_alone(part.clone());
        }
        self.edit_command(command);
    }

    /// Carries out a command on the selection.
    pub(super) fn edit_command(&mut self, command: Command) {
        self.overlays.close_tile_menu();
        let parts = self.selected_parts();
        let called = self.parts_called(&parts);
        match command {
            Command::Align(edge) => self.arrange("align", &parts, &Change::Align(edge), What::Place),
            Command::Distribute(line) => self.arrange("distribute", &parts, &Change::Distribute(line), What::Place),
            Command::Move(way) => self.arrange(&format!("move {called}"), &parts, &Change::Step(way, 1), What::Place),
            Command::GrowPanel(way) => self.arrange("resize panel", &[], &Change::GrowPanel(way), What::Panel),
            Command::Grow(way) if parts.is_empty() => self.edit_command(Command::GrowPanel(way)),
            Command::Grow(way) => self.arrange(&format!("resize {called}"), &parts, &Change::Grow(way), What::Size),
            Command::Group => self.group(&parts),
            Command::Ungroup => self.ungroup(&parts),
            Command::Reset => self.reset_panel(),
            Command::SelectAll => {
                let edit = &mut self.session.pane.edit;
                edit.selected = edit.items.iter().map(|item| item.part.clone()).collect();
                self.say_selected();
            }
            Command::ClearSelection => {
                self.clear_selected();
                self.say_selected();
            }
            Command::ShowAs(kind) => {
                if let [part @ PanelPart::Widget(name)] = parts.as_slice() {
                    self.show_as(part, name, kind);
                }
            }
            Command::Delete | Command::Unexpose => self.remove_selected(),
            Command::EditText => {
                if let [part] = parts.as_slice() {
                    self.menu_goes_to(part.clone(), Row::first(part));
                }
            }
            Command::Slot => {
                if let [part] = parts.as_slice() {
                    self.menu_goes_to(part.clone(), Row::Slot);
                }
            }
            Command::AddLabel => self.add_mark(&Change::AddLabel, "add label", "Label added. Type its text."),
            Command::AddFrame => self.add_mark(&Change::AddFrame, "add frame", "Frame added. Type its title."),
            // A command of one item: `item_command`.
            Command::Toggle => {}
        }
    }

    /// Runs a change whose words are where the items are, or how large.
    fn arrange(&mut self, name: &str, parts: &[PanelPart], change: &Change, what: What) {
        self.change_panel(name.to_string(), parts, change, |app, _| match what {
            What::Place => app.place_text(parts),
            What::Size => app.size_text(parts),
            What::Panel => app.panel_size_text(),
        });
    }

    /// Draws a frame around `parts`, which is selected then, and focused.
    fn group(&mut self, parts: &[PanelPart]) {
        let made = self.change_panel("group".to_string(), parts, &Change::Group, |app, arranged| {
            app.place_text(arranged.added.as_slice())
        });
        if let Some(frame) = made.and_then(|arranged| arranged.added) {
            self.select_alone(frame.clone());
            self.focus_edit(Some(Stop::Item(frame)));
        }
    }

    /// Takes away the selected frames. The focus goes to the first widget
    /// that the first of them held, else to the next item.
    fn ungroup(&mut self, parts: &[PanelPart]) {
        let Some(arranging) = self.arranging() else { return };
        let (panel, items) = (arranging.panel(), arranging.items());
        let frames: Vec<usize> = (panel.frames.iter().enumerate())
            .filter(|(_, frame)| parts.contains(&PanelPart::Frame(frame.key)))
            .map(|(at, _)| at)
            .collect();
        let held = |placed: &PlacedPart| placed.frame.is_some_and(|frame| frames.contains(&frame));
        let first = (panel.placed_parts(items).into_iter())
            .find(|placed| matches!(placed.part, PanelPart::Widget(_)) && held(placed))
            .map(|placed| placed.part);
        let kept = match (&first, frames.len()) {
            (None, _) => "",
            (Some(_), 1) => ", its controls kept",
            (Some(_), _) => ", their controls kept",
        };
        let removed = format!(
            "Ungrouped: {} removed{kept}.",
            crate::outline::count(frames.len(), "frame")
        );
        let mut done = None;
        self.keeping_edit_focus(false, |app| {
            done = app.change_panel("ungroup".to_string(), parts, &Change::Ungroup, |_, _| removed);
        });
        if done.is_some() {
            let stop = first.map(Stop::Item).or(self.session.pane.edit.focus.clone());
            self.focus_edit(stop);
        }
    }

    /// Shows the widget `part` as `kind`.
    pub(super) fn show_as(&mut self, part: &PanelPart, name: &str, kind: PanelKind) {
        let called = self.parts_called(std::slice::from_ref(part));
        let word = kind_words(kind).1;
        let one = if kind == PanelKind::Radio { "" } else { "a " };
        let step = format!("show {called} as {word}");
        let change = Change::ShowAs(name.to_string(), kind);
        self.change_panel(step, &[], &change, |_, _| format!("{called} is now {one}{word}."));
    }

    /// Goes to the `row` of `part` on the next turn: a menu that closes gives
    /// the keys back to what it opened over first.
    fn menu_goes_to(&mut self, part: PanelPart, row: Row) {
        self.post(message(super::Message::GoTo(part, row)));
    }

    /// Adds a label or a frame. It is selected, and its field has the focus.
    fn add_mark(&mut self, change: &Change, step: &str, text: &str) {
        let made = self.change_panel(step.to_string(), &[], change, |_, _| text.to_string());
        if let Some(part) = made.and_then(|arranged| arranged.added) {
            self.select_alone(part.clone());
            self.go_to_field(&part);
        }
    }

    /// The open menu of Edit, as plain data.
    pub(crate) fn edit_menu_model(&self, menu: &PaneMenu, highlight: Option<usize>) -> Option<MenuModel> {
        // Once for the whole menu, as it reads every item of the panel.
        let arranging = self.arranging()?;
        let (id, label, items) = match menu {
            PaneMenu::Arrange { .. } => (menu_id(), "Arrange".to_string(), self.arrange_items(&arranging)),
            PaneMenu::Size { .. } => (menu_id(), "Panel size menu".to_string(), self.size_items()),
            PaneMenu::Item { part, .. } => {
                let item = self.session.pane.edit.item(part)?;
                (
                    menu_id(),
                    format!("{} menu", item.called()),
                    self.item_items(part, &arranging),
                )
            }
            PaneMenu::More { .. } | PaneMenu::Meter { .. } => return None,
        };
        Some(MenuModel {
            kind: MenuKind::Pane,
            id,
            label,
            items,
            highlight,
        })
    }

    /// The items of the Arrange menu.
    fn arrange_items(&self, arranging: &Arranging) -> Vec<MenuItem> {
        let parts = self.selected_parts();
        let needs = |change: &Change| why_not(arranging, &parts, change);
        let list = arrange_list_id();
        let command = |key: &str, label: &str, command: Command| {
            item(list.clone().with(key), label, message(super::Message::Command(command)))
        };
        let mut items = Vec::new();
        for (key, label, edge) in EDGES {
            let why = needs(&Change::Align(edge));
            items.push(command(key, label, Command::Align(edge)).off(why));
        }
        for (key, label, line) in LINES {
            let why = needs(&Change::Distribute(line));
            items.push(parted(
                line == LINES[0].2,
                command(key, label, Command::Distribute(line)).off(why),
            ));
        }
        for way in MOVE {
            let (key, label) = (format!("move-{}", way_word(way)), format!("Move {}", way_word(way)));
            let row = command(&key, &label, Command::Move(way)).with_key(arrow_key(way));
            items.push(parted(way == MOVE[0], row.off(needs(&Change::Step(way, 1)))));
        }
        for way in GROW {
            let (label, word) = grow_words(way);
            let mut grow = command(word, label, Command::Grow(way)).with_key(format!("{ALT}+{}", arrow_key(way)));
            if parts.is_empty() {
                grow.description = Some(format!("Makes the panel {word}"));
            } else {
                grow = grow.off(needs(&Change::Grow(way)));
            }
            items.push(grow);
        }
        let group = command("group", "Group", Command::Group).off(needs(&Change::Group));
        items.push(parted(true, group));
        items.push(command("ungroup", "Ungroup", Command::Ungroup).off(needs(&Change::Ungroup)));
        let mut reset = command("reset", "Reset to automatic layout", Command::Reset);
        reset.description = Some(if self.session.level.is_root() {
            "Removes frames, labels, captions, chosen widgets, and controller slots".to_string()
        } else {
            "Removes frames, labels, captions, and chosen widgets".to_string()
        });
        let derived = arranging.was_derived();
        let reset = reset.off(derived.then(|| "The panel is already automatic.".to_string()));
        items.push(parted(true, reset));
        let empty = (self.session.pane.edit.items.is_empty()).then(|| "The panel has no items".to_string());
        let all = command("select-all", "Select all", Command::SelectAll).with_key(format!("{SHORTCUT}+A"));
        items.push(parted(true, all.off(empty)));
        let clear = command("clear", "Clear selection", Command::ClearSelection);
        items.push(
            clear
                .off(parts.is_empty().then(|| "Nothing selected".to_string()))
                .with_key("Escape"),
        );
        items
    }

    /// The items of the menu of the panel's grip.
    fn size_items(&self) -> Vec<MenuItem> {
        let row = |way: Way| {
            let (label, word) = grow_words(way);
            let grow = message(super::Message::Command(Command::GrowPanel(way)));
            item(menu_id().with(word), label, grow).with_key(format!("{ALT}+{}", arrow_key(way)))
        };
        GROW.into_iter().map(row).collect()
    }

    /// The items of the menu of `part`.
    fn item_items(&self, part: &PanelPart, arranging: &Arranging) -> Vec<MenuItem> {
        let edit = &self.session.pane.edit;
        let command = |key: &str, label: &str, command: Command| {
            let sent = super::Message::OnItem(part.clone(), command);
            item(menu_id().with(key), label, message(sent))
        };
        let selected = edit.selected.contains(part);
        let toggle = if selected {
            "Remove from selection"
        } else {
            "Add to selection"
        };
        let toggle = command("toggle", toggle, Command::Toggle).with_key("Space");
        if selected && edit.selected.len() > 1 {
            let why = why_not(arranging, &self.selected_parts(), &Change::Group);
            return vec![
                command("group", "Group", Command::Group).off(why),
                command("delete", "Delete", Command::Delete).with_key("Delete"),
                toggle,
            ];
        }
        let mut items = Vec::new();
        match part {
            PanelPart::Widget(name) => {
                items.extend(kind_items(part, name, arranging));
                if edit.item(part).is_some_and(|item| item.clips) {
                    let reset = crate::Message::PaneMenu(PaneMessage::ResetClip(name.clone()));
                    items.push(item(menu_id().with("reset-clip"), "Reset clip", reset));
                }
                items.push(command("caption", "Caption…", Command::EditText).with_key("Enter"));
                if self.has_slot(name) {
                    items.push(command("slot", "Controller slot…", Command::Slot));
                }
                items.push(command("unexpose", "Unexpose", Command::Unexpose).with_key("Delete"));
            }
            PanelPart::Label(_) => {
                items.push(command("edit-text", "Edit text…", Command::EditText).with_key("Enter"));
                items.push(command("delete", "Delete", Command::Delete).with_key("Delete"));
            }
            PanelPart::Frame(_) => {
                items.push(command("rename", "Rename…", Command::EditText).with_key("Enter"));
                items.push(command("ungroup", "Ungroup", Command::Ungroup));
            }
        }
        items.push(toggle);
        items
    }
}

/// The radio items of Show as, for a widget with more than one choice.
fn kind_items(part: &PanelPart, name: &str, arranging: &Arranging) -> Vec<MenuItem> {
    let facts = (arranging.items().iter())
        .find(|(item, _)| item == name)
        .map(|(_, facts)| facts);
    let (Some(facts), Some(widget)) = (facts, arranging.panel().widget(name)) else {
        return Vec::new();
    };
    let now = loom_patch::panel::kinds::kind_of(&widget.shown(facts));
    let row = |kind: PanelKind| {
        let sent = super::Message::OnItem(part.clone(), Command::ShowAs(kind));
        let id = menu_id().with(SHOW_AS).with(kind_key(kind));
        MenuItem {
            checked: Some(kind == now),
            ..item(id, kind_words(kind).0, message(sent))
        }
    };
    kinds(name, arranging).into_iter().map(row).collect()
}

/// What the widget of the item `name` can be shown as. Empty where there is
/// one choice.
pub(super) fn kinds(name: &str, arranging: &Arranging) -> Vec<PanelKind> {
    let item = arranging.items().iter().find(|(item, _)| item == name);
    let Some((_, facts)) = item else { return Vec::new() };
    let kinds: Vec<PanelKind> = (KINDS.into_iter())
        .filter(|kind| facts.shown_as(*kind).is_some())
        .collect();
    if kinds.len() < 2 { Vec::new() } else { kinds }
}

/// The key of the group of Show as.
pub(crate) const SHOW_AS: &str = "show-as";

impl PaneMenu {
    /// What of Edit it is the menu of.
    pub(super) fn stop(&self) -> Option<Stop> {
        match self {
            Self::Item { part, .. } => Some(Stop::Item(part.clone())),
            Self::Size { .. } => Some(Stop::Size),
            Self::More { .. } | Self::Meter { .. } | Self::Arrange { .. } => None,
        }
    }
}
