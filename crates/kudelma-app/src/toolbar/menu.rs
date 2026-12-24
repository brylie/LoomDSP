//! The toolbar's File and View menus (visual-system.md, Toolbar): menu
//! buttons on the bar, whose items are the toolbar's commands in that
//! menu's place. They follow the WAI-ARIA menu button pattern: Enter,
//! Space, or Down on the button opens the menu on its first item, a press
//! opens it with no item highlighted, and Escape closes it and gives the
//! focus back to the button. A picked item closes the menu and its command
//! runs on the next turn, as its own update.

use super::Place;
use crate::App;
use crate::menus::{Check, MenuItem, MenuKind, MenuModel};
use crate::overlays::{ContextMenu, Overlay};
use kudelma_ui_core::UiId;

/// A menu of the toolbar.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum BarMenu {
    /// New, Open, Save, and the other file commands.
    File,
    /// What the window shows: the Panel pane and the map.
    View,
}

impl BarMenu {
    /// Its menu button's name on the bar, and its menu's key.
    pub(crate) fn name(self) -> &'static str {
        match self {
            Self::File => "file",
            Self::View => "view",
        }
    }

    /// Where its commands are in the toolbar's model.
    fn place(self) -> Place {
        match self {
            Self::File => Place::File,
            Self::View => Place::View,
        }
    }

    /// Its name, as a screen reader hears the menu.
    fn label(self) -> &'static str {
        match self {
            Self::File => "File",
            Self::View => "View",
        }
    }
}

/// The UI ID of the toolbar's menu `menu`.
pub(crate) fn menu_id(menu: BarMenu) -> UiId {
    UiId::panel("menu").with(menu.name())
}

/// The key of the View menu's group of map items, which a heading names
/// (visual-system.md, Toolbar, the menus).
pub(crate) const MAP_GROUP: &str = "map";

/// The UI ID of the item for the toolbar's button `name` in `menu`. The
/// map items share one key, `map`, so they sit in one group with its
/// heading: `menu/view/map/auto` for `map_auto`.
pub(crate) fn item_id(menu: BarMenu, name: &str) -> UiId {
    let id = menu_id(menu);
    match name.strip_prefix("map_") {
        Some(mode) => id.with(MAP_GROUP).with(mode.to_string()),
        None => id.with(name.to_string()),
    }
}

/// The mark at the right of an item that opens a submenu.
pub(crate) const SUBMENU_MARK: &str = "▸";

/// What the toolbar's menus are told.
#[derive(Debug, Clone)]
pub(crate) enum Message {
    /// Its menu button was pressed: open the menu, or close it while it is
    /// open.
    Open(BarMenu),
    /// An item was picked: close the menu, then send this.
    Pick(Box<crate::Message>),
}

impl App {
    /// Carries out a message of the toolbar's menus.
    pub(crate) fn bar_menu_message(&mut self, message: Message) {
        match message {
            Message::Open(menu) => self.open_bar_menu(menu),
            Message::Pick(message) => {
                self.overlays.close_tile_menu();
                // View's Panel and Sidebar items change the layout around
                // the focus, so a pick of one leaves it on View, as the
                // WAI-ARIA menu button pattern has it; by the input that
                // picked, so a press shows no ring. The same command from
                // its key or a script leaves the focus where it was. Any
                // other pick leaves the focus to the runtime: a press on
                // File › Save must not take it from a field with a draft.
                if matches!(*message, crate::Message::TogglePane | crate::Message::ToggleSidebar) {
                    self.effect(kudelma_ui::Effects::focus_as_input(
                        crate::toolbar::toolbar_id().with(BarMenu::View.name()),
                    ));
                }
                self.post(*message);
            }
        }
    }

    /// Opens `menu`, or closes it when it is open. From the keys it starts
    /// on its first item, as the menu button pattern has it: the button had
    /// the focus, which a press never gives it (ui-layer.md, section 6,
    /// rule 8).
    fn open_bar_menu(&mut self, menu: BarMenu) {
        if self.overlays.bar_menu() == Some(menu) {
            self.overlays.close_tile_menu();
            return;
        }
        // Opened by Enter or Space, it starts on its first item; by a
        // click, on none, even on a button that has the focus (the latest
        // press decides, as for Open recent).
        let by_key = self.window_now.by_key;
        self.overlays.open(Overlay::Menu(ContextMenu::Bar(menu)));
        if by_key {
            self.menu_move(0);
        }
    }

    /// The toolbar's open menu `menu`, for `menus.rs`: the toolbar's
    /// commands in its place, each with its key, and a checked mark on the
    /// View menu's.
    pub(crate) fn bar_menu_model(&self, menu: BarMenu, highlight: Option<usize>) -> MenuModel {
        let id = menu_id(menu);
        let model = self.toolbar_model();
        let items = model
            .placed(menu.place())
            .map(|button| MenuItem {
                id: item_id(menu, button.name),
                label: button.label.clone(),
                // A turned-off item says why, as a turned-off button does.
                description: button.disabled.and(button.hover.clone()),
                // Open recent shows that it opens a submenu where a key
                // would be (visual-system.md, Submenus).
                key: if button.name == "recent" {
                    Some(SUBMENU_MARK.to_string())
                } else {
                    button.key.clone()
                },
                checked: button
                    .on
                    .map(|on| if button.radio { Check::Radio(on) } else { Check::Box(on) }),
                parted: button.parted,
                message: button
                    .press()
                    .map(|message| crate::Message::BarMenu(Message::Pick(Box::new(message)))),
            })
            .collect();
        MenuModel {
            kind: MenuKind::Bar(menu),
            id,
            label: menu.label().to_string(),
            items,
            highlight,
        }
    }
}
