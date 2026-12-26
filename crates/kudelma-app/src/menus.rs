//! The small menus over the canvas, as plain data: the tile menu, the probe
//! menu, the toolbar's menus, and File's Open recent submenu (ADR-0021). The view, the keys, and the
//! accessibility tree all read [`MenuModel`], so a highlight moved by a key
//! is the one a screen reader hears.
//!
//! The keys work as the question's do: Up and Down move the highlight,
//! wrapping at the ends, Home and End go to the first and last item, Enter
//! picks the highlighted item, and Escape closes the menu
//! (`docs/design/ui-layer.md`, section 6, rule 8). A menu opened by the
//! pointer has no highlight until a key moves it. On Open recent, Right
//! opens its submenu too; in the submenu, Left and Escape close it and go
//! back to Open recent (visual-system.md, Submenus).

use crate::{App, Message, probe_menu, recent};
use kudelma_ui_core::{Key, KeyEvent, UiId};

/// Which menu is open.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum MenuKind {
    /// The menu on a tile, by its module.
    Tile(u32),
    /// The keyboard cable picker.
    Cable,
    /// The menu on an output or a cable.
    Probe,
    /// A menu of the Panel pane.
    Pane,
    /// File's Open recent submenu.
    Recent,
    /// A menu of the toolbar: File or View.
    Bar(crate::toolbar::BarMenu),
}

/// How a checkable menu item is checked (the WAI-ARIA menu pattern).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Check {
    /// One of a group of which one is chosen (`menuitemradio`): whether it
    /// is that one.
    Radio(bool),
    /// On or off by itself (`menuitemcheckbox`), such as a view that is
    /// shown.
    Box(bool),
}

impl Check {
    /// Whether it is checked.
    pub(crate) fn on(self) -> bool {
        match self {
            Self::Radio(on) | Self::Box(on) => on,
        }
    }
}

/// One item of a menu.
#[derive(Debug, Clone)]
pub(crate) struct MenuItem {
    /// Its UI ID: the menu's, then what the item shows.
    pub id: UiId,
    /// What it says.
    pub label: String,
    /// More about it: a Recent file's folder, or that it is missing.
    pub description: Option<String>,
    /// The key that does the same, where it has one.
    pub key: Option<String>,
    /// Whether it is checked, for an item that can be: one of a group of
    /// which one is chosen, or a check box of its own.
    pub checked: Option<Check>,
    /// A line over it parts it from the items before.
    pub parted: bool,
    /// What picking it sends, or `None` for an item that is turned off:
    /// it keeps the focus, as the APG keeps a disabled menu item
    /// focusable, and picks nothing (ui-layer.md, section 6, rule 2).
    pub message: Option<Message>,
}

/// The open menu, as its view, its keys, and the tree see it.
#[derive(Debug, Clone)]
pub(crate) struct MenuModel {
    /// Which menu it is.
    pub kind: MenuKind,
    /// Its UI ID.
    pub id: UiId,
    /// Its name.
    pub label: String,
    /// Its items, in the order shown.
    pub items: Vec<MenuItem>,
    /// The item the keys are on, if a key has moved there.
    pub highlight: Option<usize>,
}

/// The UI ID of the menu on tile `module`.
pub(crate) fn tile_id(module: u32) -> UiId {
    UiId::panel("menu").with("tile").with(module)
}

/// The UI ID of the probe menu.
pub(crate) fn probe_id() -> UiId {
    UiId::panel("menu").with("probe")
}

/// The UI ID of Open recent's submenu: under File's, so a screen reader
/// is given it inside File, the menu that owns the input (ui-layer.md,
/// section 7, rule 27).
pub(crate) fn recent_id() -> UiId {
    crate::toolbar::menu::menu_id(crate::toolbar::BarMenu::File).with("open_recent")
}

/// The UI ID of File's Open recent item, which the submenu opens beside.
pub(crate) fn open_recent_id() -> UiId {
    crate::toolbar::menu::item_id(crate::toolbar::BarMenu::File, "recent")
}

/// The UI ID of the submenu's Clear recent item, after its rows.
pub(crate) fn clear_recent_id() -> UiId {
    recent_list_id().with("clear")
}

/// The UI ID of the submenu's scrolling rows. Every row is keyed under
/// it, since a scroll container keeps its offset by its UI ID (ui-layer.md,
/// section 5, rule 12).
pub(crate) fn recent_list_id() -> UiId {
    recent_id().with("list")
}

/// The UI ID of the Recent row for the file at `path`.
pub(crate) fn recent_row_id(path: &std::path::Path) -> UiId {
    recent_list_id().with(path.display().to_string().as_str())
}

/// The UI ID of a tile menu's item, under the menu's `menu`, from what the
/// item does, not from what it says: rewording an item, or a name in it,
/// keeps its node (section 4).
fn tile_item_id(menu: &UiId, message: &Message) -> UiId {
    use crate::slots::SwapTarget;
    let id = menu.clone();
    match message {
        Message::OpenTile(_) => id.with("open"),
        Message::DissolveSubPatch(_) => id.with("dissolve"),
        Message::SaveToLibrary(_) => id.with("save-to-library"),
        Message::SaveSelectionToLibrary(_) => id.with("save-selection-to-library"),
        Message::Unlink(_) => id.with("unlink"),
        Message::ShowModuleHelp(_) => id.with("help"),
        Message::MakeSubPatch(_) => id.with("make-sub-patch"),
        Message::MakeSlot { role, .. } => id.with("make-slot").with(role.as_str()),
        Message::DissolveSlot(_) => id.with("dissolve-slot"),
        Message::SwapSlot { slot, to } => {
            let (kind, name) = match to {
                SwapTarget::Module(name) => ("module", name),
                SwapTarget::Library(name) => ("library", name),
                SwapTarget::Held(name) => ("held", name),
                SwapTarget::Empty => return id.with("remove-part").with(*slot),
            };
            id.with("swap").with(*slot).with(kind).with(name.as_str())
        }
        // An item this list does not name yet still gets a node of its own;
        // a test checks that every item a tile can show is named here.
        _ => id.with("unnamed"),
    }
}

/// Where a key moves the highlight in a menu of `len` items, from `at`. Up
/// and Down wrap; from no highlight, Down goes to the first item and Up to
/// the last. `None` for a key that moves nothing.
pub(crate) fn step(at: Option<usize>, len: usize, key: &Key) -> Option<usize> {
    let last = len.checked_sub(1)?;
    match key {
        Key::Down => Some(at.map_or(0, |at| if at >= last { 0 } else { at + 1 })),
        Key::Up => Some(at.map_or(last, |at| if at == 0 { last } else { at - 1 })),
        Key::Home => Some(0),
        Key::End => Some(last),
        _ => None,
    }
}

/// True for a key a menu uses: the arrows, Home, End, Enter, and Escape,
/// pressed with no Command, Control, or Alt. Left and Right open and close
/// a submenu, and do nothing elsewhere in a menu.
pub(crate) fn is_menu_key(event: &KeyEvent) -> bool {
    let KeyEvent::Pressed { key, modifiers, .. } = event else {
        return false;
    };
    !modifiers.shortcut()
        && !modifiers.control
        && !modifiers.alt
        && matches!(
            key,
            Key::Up | Key::Down | Key::Left | Key::Right | Key::Home | Key::End | Key::Enter | Key::Escape
        )
}

/// The submenu's last item, which empties the list of recent patches.
pub(crate) const CLEAR_RECENT: &str = "Clear recent";

/// The item on a chord cell's menu that takes its step out of the row.
pub(crate) const REMOVE_STEP: &str = "Remove step";

/// The item on a step grid cell's menu that resets the cell.
pub(crate) const RESET_CELL: &str = "Reset to default";
/// The item on a bar's menu that resets every bar of its slot.
pub(crate) const RESET_ALL: &str = "Reset all to default";
/// The item on a value or both cell's menu that opens the typed field on
/// it.
pub(crate) const SET_CELL: &str = "Set value…";

/// The item that turns a curve's point smooth, or into a corner.
const SMOOTH_ITEM: &str = "Smooth";

/// The item that opens a curve's or a step grid's larger view, the way a
/// keyboard with no function keys reaches it from Alt+Enter (panel-widgets.md,
/// Larger view).
pub(crate) const OPEN_LARGER: &str = "Open larger view";

impl App {
    /// The open menu the keys are in, if one is open: Open recent's
    /// submenu while the focus is in it, otherwise the menu under it.
    pub(crate) fn menu_model(&self) -> Option<MenuModel> {
        if self.in_submenu() {
            return self.recent_model();
        }
        self.parent_menu_model()
    }

    /// True while the focus is in Open recent's submenu.
    pub(crate) fn in_submenu(&self) -> bool {
        self.overlays.submenu().is_some() && self.focus.as_ref().is_some_and(|focus| focus.is_under(&recent_id()))
    }

    /// A cell's own items, first on its menu. On a crossing grid's cell:
    /// Set level…, Mute or Unmute, and Reset to default. On a step grid's
    /// cell, its Set value… and Reset to default; a gate cell has no Set
    /// value…, a chord cell has Remove step alone, and a bar has Reset all
    /// to default after them
    /// (panel-widgets.md, Step grid, Context menu, The bars layout).
    fn cell_menu_items(&self, module: u32, widget: usize, (lane, step): (usize, usize)) -> Vec<MenuItem> {
        if let Some(items) = self.crossing_menu_items(module, widget, (lane, step)) {
            return items;
        }
        if let Some(item) = self.remove_step_item(module, widget, step) {
            return vec![item];
        }
        let id = tile_id(module);
        let mut items = Vec::new();
        // In an attribute view, Chance and Repeat are values on every
        // lane, and Accent is a gate (panel-widgets.md, Step grid,
        // Step attributes).
        let kind = self.grid_lane_kind(module, widget, lane);
        let settable = match self.session.data_widgets.shown(module, widget) {
            kudelma_canvas::GridAttribute::Value => {
                matches!(
                    kind,
                    Some(kudelma_core::LaneKind::Values | kudelma_core::LaneKind::Both)
                )
            }
            kudelma_canvas::GridAttribute::Chance | kudelma_canvas::GridAttribute::Repeat => {
                kind.is_some_and(|kind| kind != kudelma_core::LaneKind::Chords)
            }
            kudelma_canvas::GridAttribute::Accent => false,
        };
        if settable {
            items.push(MenuItem {
                id: id.clone().with("set_cell"),
                label: SET_CELL.to_string(),
                description: None,
                key: None,
                checked: None,
                parted: false,
                message: Some(Message::GridSetValue {
                    tile: module,
                    widget,
                    lane,
                    step,
                }),
            });
        }
        items.push(MenuItem {
            id: id.clone().with("reset_cell"),
            label: RESET_CELL.to_string(),
            description: None,
            key: None,
            checked: None,
            parted: false,
            message: Some(Message::GridReset {
                tile: module,
                widget,
                lane,
                step: Some(step),
            }),
        });
        if self.grid_is_bars(module, widget) {
            items.push(MenuItem {
                id: id.with("reset_all"),
                label: RESET_ALL.to_string(),
                description: None,
                key: None,
                checked: None,
                parted: false,
                message: Some(Message::GridReset {
                    tile: module,
                    widget,
                    lane,
                    step: None,
                }),
            });
        }
        items
    }

    /// The open menu under any submenu, if one is open.
    pub(crate) fn parent_menu_model(&self) -> Option<MenuModel> {
        let highlight = self.overlays.menu_highlight();
        if let Some((module, start)) = self.overlays.cable_menu() {
            return Some(self.cable_menu_model(module, start, highlight));
        }
        if let Some((module, _)) = self.overlays.tile_menu() {
            let id = tile_id(module);
            let title = self
                .ui_snapshot_title(module)
                .unwrap_or_else(|| format!("Module {module}"));
            // On a control or a display, its Expose and Unexpose come first,
            // then a line, then the tile's items (panels.md, Canvas context
            // menu).
            let widget = self.overlays.tile_menu_widget();
            let exposures = widget.map(|widget| (widget, self.widget_exposures(module, widget)));
            let mut items: Vec<MenuItem> = exposures
                .into_iter()
                .flat_map(|(widget, exposures)| exposures.into_iter().map(move |exposure| (widget, exposure)))
                .map(|(widget, exposure)| {
                    let surface = if exposure.own { "own" } else { "enclosing" };
                    let expose = !exposure.unexposes();
                    let verb = if expose { "expose" } else { "unexpose" };
                    let off = exposure.off();
                    MenuItem {
                        id: id.clone().with(verb).with(surface),
                        label: exposure.label(),
                        description: off.map(str::to_string),
                        key: None,
                        checked: None,
                        parted: false,
                        message: off.is_none().then(|| {
                            Message::Inspector(crate::inspector::Message::WidgetExposure {
                                tile: module,
                                widget,
                                own: exposure.own,
                                expose,
                            })
                        }),
                    }
                })
                .collect();
            // On a cell of a step grid or a crossing grid, the cell's own
            // items come first.
            if let Some((cell, widget)) = self.overlays.tile_menu_cell().zip(widget) {
                items.extend(self.cell_menu_items(module, widget, cell));
            }
            // On a curve's point, a Move item for each marker elsewhere
            // (panel-widgets.md, Curve, Context menu).
            if let Some((point, widget)) = self.overlays.tile_menu_point().zip(widget) {
                items.extend(
                    self.marker_items(module, widget, point)
                        .into_iter()
                        .map(|(marker, label, message)| MenuItem {
                            id: id.clone().with("mark").with(marker as u64),
                            label,
                            description: None,
                            key: None,
                            checked: None,
                            parted: false,
                            message: Some(message),
                        }),
                );
            }
            // Then whether the point is smooth (Smooth points).
            if let Some((point, widget)) = self.overlays.tile_menu_point().zip(widget)
                && let Some((smooth, turn)) = self.smooth_item(module, widget, point)
            {
                items.push(MenuItem {
                    id: id.clone().with("smooth"),
                    label: SMOOTH_ITEM.to_string(),
                    description: turn.as_ref().err().map(ToString::to_string),
                    key: None,
                    checked: Some(Check::Box(smooth)),
                    parted: false,
                    message: turn.ok(),
                });
            }
            // Then the pins of an end (Pinned ends).
            if let Some((point, widget)) = self.overlays.tile_menu_point().zip(widget)
                && let Some((label, message)) = self.pin_item(module, widget, point)
            {
                items.push(MenuItem {
                    id: id.clone().with("pin"),
                    label,
                    description: None,
                    key: None,
                    checked: None,
                    parted: false,
                    message: Some(message),
                });
            }
            // On a curve or a step grid outside the larger view, the item
            // that opens it (panel-widgets.md, Larger view).
            if let Some(widget) = widget.filter(|&widget| self.opens_larger(module, widget)) {
                items.push(MenuItem {
                    id: id.clone().with("open_larger"),
                    label: OPEN_LARGER.to_string(),
                    description: None,
                    key: None,
                    checked: None,
                    parted: false,
                    message: Some(Message::OpenLarger { tile: module, widget }),
                });
            }
            let first = items.len();
            items.extend(
                self.tile_menu_items(module)
                    .into_iter()
                    .map(|(label, message)| MenuItem {
                        id: tile_item_id(&id, &message),
                        label,
                        description: None,
                        key: None,
                        checked: None,
                        parted: false,
                        message: Some(message),
                    }),
            );
            if first > 0
                && let Some(item) = items.get_mut(first)
            {
                item.parted = true;
            }
            describe_the_saves(&mut items[first..]);
            return Some(MenuModel {
                kind: MenuKind::Tile(module),
                id,
                label: format!("{title} menu"),
                items,
                highlight,
            });
        }
        if let Some(menu) = self.overlays.pane_menu() {
            return self.pane_menu_model(menu, highlight);
        }
        if let Some(menu) = self.overlays.bar_menu() {
            return Some(self.bar_menu_model(menu, highlight));
        }
        if self.overlays.probe_menu().is_some() {
            let id = probe_id();
            let items = [
                ("scope", "Add scope", probe_menu::Probe::Scope),
                ("meter", "Add meter", probe_menu::Probe::Meter),
            ]
            .into_iter()
            .map(|(key, label, probe)| MenuItem {
                id: id.clone().with(key),
                label: label.to_string(),
                description: None,
                key: None,
                checked: None,
                parted: false,
                message: Some(Message::ProbeMenu(probe_menu::Message::Pick(probe))),
            })
            .collect();
            return Some(MenuModel {
                kind: MenuKind::Probe,
                id,
                label: "Output menu".to_string(),
                items,
                highlight,
            });
        }
        None
    }

    /// Open recent's submenu, while it is open: a row for each recent
    /// patch, its name over its folder, then a line and Clear recent.
    pub(crate) fn recent_model(&self) -> Option<MenuModel> {
        let submenu = self.overlays.submenu()?;
        let mut items: Vec<MenuItem> = submenu
            .rows
            .iter()
            .enumerate()
            .map(|(at, row)| MenuItem {
                id: recent_row_id(&row.path),
                label: row.name.clone(),
                // The row shows the folder; a screen reader hears it, and
                // the hover text shows, the whole path.
                description: Some(row.path.display().to_string()),
                key: None,
                checked: None,
                parted: false,
                message: Some(Message::Recent(recent::Message::Pick(at))),
            })
            .collect();
        items.push(MenuItem {
            id: clear_recent_id(),
            label: CLEAR_RECENT.to_string(),
            description: None,
            key: None,
            checked: None,
            parted: true,
            message: Some(Message::Recent(recent::Message::Clear)),
        });
        Some(MenuModel {
            kind: MenuKind::Recent,
            id: recent_id(),
            label: "Open recent".to_string(),
            items,
            highlight: submenu.highlight,
        })
    }

    /// A key a menu uses ([`is_menu_key`]) while a menu is open. It stops
    /// here, so it reaches neither the canvas nor a window behind the menu.
    pub(crate) fn menu_key(&mut self, event: &KeyEvent) {
        let KeyEvent::Pressed { key, .. } = event else {
            return;
        };
        let Some(menu) = self.menu_model() else {
            return;
        };
        let submenu = menu.kind == MenuKind::Recent;
        match key {
            Key::Escape | Key::Left if submenu => self.recent_message(recent::Message::Back),
            Key::Escape => {
                self.close_menu(menu.kind);
            }
            // Right on Open recent opens its submenu and goes in, as Enter
            // and Space do (the WAI-ARIA menu pattern).
            Key::Right if self.focus.as_ref() == Some(&open_recent_id()) => {
                self.recent_message(recent::Message::Open { by_keys: true });
            }
            // Enter and Space on an item are the runtime's activation
            // (section 3, rule 4), which reaches the app as `App::clicked`.
            // Here Enter only stops at the menu, with no item focused.
            Key::Enter | Key::Left | Key::Right => {}
            _ => {
                if let Some(at) = step(menu.highlight, menu.items.len(), key) {
                    self.menu_move(at);
                }
            }
        }
    }

    /// Moves the open menu's highlight to item `at`. The highlight is the
    /// runtime's focus, with a ring, as the keys put it there (rows 3b and
    /// 3d), and the cable picker's scroll follows it.
    /// A key that moves in File while its submenu is open closes the
    /// submenu, as the keys have left Open recent.
    pub(crate) fn menu_move(&mut self, at: usize) {
        let Some(menu) = self.menu_model() else {
            return;
        };
        let Some(item) = menu.items.into_iter().nth(at) else {
            return;
        };
        match (menu.kind, self.overlays.submenu_mut()) {
            (MenuKind::Recent, Some(submenu)) => submenu.highlight = Some(at),
            _ => {
                self.overlays.close_submenu();
                self.overlays.set_menu_highlight(Some(at));
            }
        }
        self.effect(kudelma_ui::Effects::focus(item.id));
    }

    /// Closes the open menu of kind `kind`.
    pub(crate) fn close_menu(&mut self, kind: MenuKind) {
        match kind {
            MenuKind::Tile(_) | MenuKind::Cable | MenuKind::Pane | MenuKind::Bar(_) => self.overlays.close_tile_menu(),
            MenuKind::Probe => self.overlays.close_probe_menu(),
            MenuKind::Recent => self.overlays.close_submenu(),
        }
    }

    /// The title tile `module` shows, if it is on the canvas.
    fn ui_snapshot_title(&self, module: u32) -> Option<String> {
        self.session.scene.module(module).map(|tile| tile.title.clone())
    }
}

pub(crate) mod panel;

/// Tells Save to library and Save selection to library apart where a
/// sub-patch tile's menu has both: their labels differ by one word, and
/// they save different things (sub-patches.md, Saved groups).
fn describe_the_saves(items: &mut [MenuItem]) {
    let saves = |item: &MenuItem| match item.message {
        Some(Message::SaveToLibrary(_)) => Some("Saves this tile as a sub-patch"),
        Some(Message::SaveSelectionToLibrary(_)) => Some("Saves all selected tiles as a group"),
        _ => None,
    };
    if items.iter().filter(|item| saves(item).is_some()).count() < 2 {
        return;
    }
    for item in items.iter_mut() {
        if let Some(words) = saves(item) {
            item.description = Some(words.to_string());
        }
    }
}

#[cfg(test)]
mod tests;
