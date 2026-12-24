//! The toolbar as plain data: what each button says, whether it works, and
//! its hover text, and the toolbar's panel, which `kudelma-ui` draws from it.
//! The panel's elements give the toolbar's nodes too, and the UI snapshot
//! reads the same model, so they cannot disagree (`docs/design/ui-layer.md`, section 7, rule 1).

use crate::style::{self, Role as ButtonRole};
use crate::{App, FileAction, Message, learn, settings};
use kudelma_ui::access::{Access, Action, Role, States, Value};
use kudelma_ui::{Align, Element, Layer, Layout, Length, View};
use kudelma_ui_core::{Color, Size, TextMeasure, UiId};
use serde::Serialize;

/// The toolbar's panel. Every button's UI ID is inside it.
pub(crate) fn toolbar_id() -> UiId {
    UiId::panel("toolbar")
}

/// The buttons that sit together on the bar, left to right.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Group {
    /// The File and View menu buttons.
    Menus,
    /// Undo and Redo.
    Edit,
    /// Add module, the bar's one primary button, in its centre.
    Add,
    /// MIDI learn and Hold note: modes, lit while they are on.
    Modes,
    /// Panic, apart from the rest.
    Panic,
    /// The Sidebar toggle, at the right end.
    Sidebar,
    /// A command that is in a menu, not on the bar.
    None,
}

/// Where a command of the toolbar is: on the bar, or in one of its menus
/// (visual-system.md, Toolbar). Every command is in the model wherever it
/// is shown, so a script presses it by its name (`control/resolve.rs`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Place {
    /// A button on the bar.
    Bar,
    /// An item of the File menu.
    File,
    /// An item of the View menu.
    View,
}

/// One command of the toolbar: a button on the bar, or an item of one of
/// its menus.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Button {
    /// Its fixed name, the last key of its UI ID: `undo` in `toolbar/undo`.
    pub name: &'static str,
    /// What it says: its text, or for an icon button its name, such as
    /// "Undo Add Mixer".
    pub label: String,
    /// Where it is.
    pub place: Place,
    /// False while a press would do nothing. The hover text then says why.
    pub enabled: bool,
    /// The hover text, if the button has one.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub hover: Option<String>,
    /// For a button that turns a mode on and off, or a menu item that is
    /// checked: whether it is on.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub on: Option<bool>,
    /// The key that does the same, shown at the right of its menu item.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub key: Option<String>,
    /// The icon it shows, by its name in the style's icons: the icon alone
    /// for Undo and Redo, beside its text for Add module.
    #[serde(skip)]
    pub(crate) icon: Option<&'static str>,
    /// Its UI ID as text, for the container that wraps it in the window.
    #[serde(skip)]
    pub(crate) id: &'static str,
    /// The buttons it sits with on the bar.
    #[serde(skip)]
    pub(crate) group: Group,
    /// For a menu item: it is one of a set of which one is chosen, such as
    /// the map's three choices, not a check box of its own.
    #[serde(skip)]
    pub(crate) radio: bool,
    /// For a menu item: a line over it parts it from the items before.
    #[serde(skip)]
    pub(crate) parted: bool,
    /// The command error, when this button is disabled.
    #[serde(skip)]
    pub(crate) disabled: Option<&'static str>,
}

impl Button {
    /// The message for an enabled button.
    pub(crate) fn press(&self) -> Option<Message> {
        self.enabled.then(|| message(self.name)).flatten()
    }

    /// Applies the same availability rule to the view and commands.
    fn blocked(mut self, reason: Option<&'static str>) -> Self {
        self.enabled = reason.is_none();
        self.disabled = reason;
        self
    }

    /// The same command in `place`'s menu, with `key` at the right of its
    /// item.
    fn in_menu(mut self, place: Place, key: Option<String>) -> Self {
        self.place = place;
        self.group = Group::None;
        self.key = key;
        self
    }

    /// A line over it in its menu.
    fn parted(mut self) -> Self {
        self.parted = true;
        self
    }
}

/// The toolbar's commands: the bar's buttons in the order they are drawn,
/// then the File menu's items, then the View menu's.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Model {
    /// Every command the toolbar has now.
    pub buttons: Vec<Button>,
}

impl Model {
    /// The commands in `place`, in order.
    pub(crate) fn placed(&self, place: Place) -> impl Iterator<Item = &Button> {
        self.buttons.iter().filter(move |button| button.place == place)
    }
}

/// The message a press on the button named `name` sends, or `None` for a
/// name the toolbar does not have.
pub(crate) fn message(name: &str) -> Option<Message> {
    use crate::preferences::MapMode;
    let map = |mode| Message::Preferences(settings::Message::Map(Some(mode)));
    Some(match name {
        "file" => Message::BarMenu(menu::Message::Open(BarMenu::File)),
        "view" => Message::BarMenu(menu::Message::Open(BarMenu::View)),
        "new" => Message::File(FileAction::New),
        "open" => Message::File(FileAction::Open),
        "save" => Message::File(FileAction::Save),
        "save_as" => Message::File(FileAction::SaveAs),
        "save_to_library" => Message::File(FileAction::SaveToLibrary),
        "browse" => Message::File(FileAction::Browse),
        "recent" => Message::OpenRecent,
        "add_module" => Message::OpenBrowser,
        "hold" => Message::HoldNote,
        "panic" => Message::Panic,
        "undo" => Message::Undo,
        "redo" => Message::Redo,
        "midi_learn" => Message::Learn(learn::Message::Toggle),
        "panel" => Message::TogglePane,
        "sidebar" | "view_sidebar" => Message::ToggleSidebar,
        "map_auto" => map(MapMode::Auto),
        "map_always" => map(MapMode::Always),
        "map_hidden" => map(MapMode::Hidden),
        "preferences" => Message::Preferences(settings::Message::Open),
        _ => return None,
    })
}

/// A button on the bar that always works and has no hover text.
fn plain(name: &'static str, id: &'static str, label: &str, group: Group) -> Button {
    Button {
        name,
        label: label.to_string(),
        place: Place::Bar,
        enabled: true,
        hover: None,
        on: None,
        key: None,
        icon: None,
        id,
        group,
        radio: false,
        parted: false,
        disabled: None,
    }
}

/// A key as this computer names it: Cmd on a Mac, Ctrl elsewhere.
fn keys(mac: &str, other: &str) -> Option<String> {
    Some(if cfg!(target_os = "macos") { mac } else { other }.to_string())
}

impl App {
    /// The toolbar as it is now.
    pub(crate) fn toolbar_model(&self) -> Model {
        let mut buttons = vec![
            plain("file", "toolbar/file", "File", Group::Menus),
            plain("view", "toolbar/view", "View", Group::Menus),
        ];
        // Undo and Redo are icons named by what they would do, "Undo Add
        // Mixer", with the key in the hover text; turned off, by what they
        // are, and the hover text says why.
        for (name, id, word, icon, hint, redo, key) in [
            (
                "undo",
                "toolbar/undo",
                "Undo",
                "undo",
                self.undo_hint(),
                false,
                keys("Cmd+Z", "Ctrl+Z"),
            ),
            (
                "redo",
                "toolbar/redo",
                "Redo",
                "redo",
                self.redo_hint(),
                true,
                keys("Cmd+Shift+Z", "Ctrl+Y"),
            ),
        ] {
            let disabled = hint.as_ref().err().map(|block| block.press_error(redo));
            let (label, hover) = match hint {
                Ok(hint) => {
                    let label = hint.replacen(": ", " ", 1);
                    let hover = match &key {
                        Some(key) => format!("{label} ({key})"),
                        None => label.clone(),
                    };
                    (label, hover)
                }
                Err(block) => (word.to_string(), block.hover(redo).to_string()),
            };
            buttons.push(Button {
                label,
                hover: Some(hover),
                icon: Some(icon),
                key,
                ..plain(name, id, word, Group::Edit).blocked(disabled)
            });
        }
        buttons.push(Button {
            hover: Some("Press A or double-click empty canvas".to_string()),
            icon: Some("add"),
            ..plain("add_module", "toolbar/add_module", "Add module", Group::Add)
        });
        buttons.push(Button {
            on: Some(self.session.learn.is_on()),
            ..plain("midi_learn", "toolbar/midi_learn", "MIDI learn", Group::Modes)
        });
        // A toggle keeps its name and says on or off (the WAI-ARIA button
        // pattern); disabled controls say why (visual-system.md, Status
        // messages).
        buttons.push(Button {
            hover: self.hold_hover().map(str::to_string),
            on: Some(self.session.engine.holding),
            ..plain("hold", "toolbar/hold", "Hold note", Group::Modes).blocked(self.hold_hover())
        });
        buttons.push(Button {
            hover: keys("Silence everything: Cmd+.", "Silence everything: Ctrl+."),
            ..plain("panic", "toolbar/panic", "Panic", Group::Panic)
        });
        // The sidebar's toggle, an icon at the right end: lit while the
        // sidebar is open, with its key in the hover text.
        let sidebar_key = keys("Cmd+I", "Ctrl+I");
        buttons.push(Button {
            hover: sidebar_key.as_ref().map(|key| format!("Sidebar ({key})")),
            icon: Some("sidebar"),
            on: Some(self.sidebar_open),
            key: sidebar_key.clone(),
            ..plain("sidebar", "toolbar/sidebar", "Sidebar", Group::Sidebar)
        });
        // The File menu: making and opening, saving, then the machine's
        // settings, each group under a line.
        let file = |name, id, label, key| plain(name, id, label, Group::None).in_menu(Place::File, key);
        buttons.push(file("new", "toolbar/new", "New", keys("Cmd+N", "Ctrl+N")));
        buttons.push(file("open", "toolbar/open", "Open…", keys("Cmd+O", "Ctrl+O")));
        buttons.push(Button {
            hover: Some(self.recent_hover().to_string()),
            ..file("recent", "toolbar/recent", "Open recent", None)
                .blocked(self.rig.recent.files().is_empty().then(|| self.recent_hover()))
        });
        buttons.push(file(
            "browse",
            "toolbar/browse",
            "Browse library",
            keys("Cmd+Shift+O", "Ctrl+Shift+O"),
        ));
        buttons.push(file("save", "toolbar/save", "Save", keys("Cmd+S", "Ctrl+S")).parted());
        buttons.push(file(
            "save_as",
            "toolbar/save_as",
            "Save as…",
            keys("Cmd+Shift+S", "Ctrl+Shift+S"),
        ));
        // Inside a sub-patch, the file commands also save that sub-patch to
        // the library (sub-patches.md, Library).
        if !self.session.level.is_root() {
            buttons.push(file(
                "save_to_library",
                "toolbar/save_to_library",
                "Save to library",
                None,
            ));
        }
        buttons.push(
            file(
                "preferences",
                "toolbar/preferences",
                "Preferences…",
                keys("Cmd+,", "Ctrl+,"),
            )
            .parted(),
        );
        // The View menu: what the window shows. The Panel pane is on or
        // off; the map is one of three, which M cycles.
        buttons.push(Button {
            on: Some(self.pane_open),
            ..plain("panel", "toolbar/panel", "Panel", Group::None).in_menu(Place::View, None)
        });
        buttons.push(Button {
            on: Some(self.sidebar_open),
            ..plain("view_sidebar", "toolbar/view_sidebar", "Sidebar", Group::None).in_menu(Place::View, sidebar_key)
        });
        let shown = self.rig.store.saved().patch_map;
        for (at, (name, id, label, mode)) in [
            (
                "map_auto",
                "toolbar/map_auto",
                "Map when needed",
                crate::preferences::MapMode::Auto,
            ),
            (
                "map_always",
                "toolbar/map_always",
                "Map always",
                crate::preferences::MapMode::Always,
            ),
            (
                "map_hidden",
                "toolbar/map_hidden",
                "No map",
                crate::preferences::MapMode::Hidden,
            ),
        ]
        .into_iter()
        .enumerate()
        {
            let item = Button {
                on: Some(shown == mode),
                radio: true,
                ..plain(name, id, label, Group::None).in_menu(Place::View, None)
            };
            buttons.push(if at == 0 { item.parted() } else { item });
        }
        Model { buttons }
    }
}

#[cfg(test)]
mod tests;

/// What the toolbar's panel is drawn from.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Panel {
    /// The commands.
    pub(crate) model: Model,
    /// The patch name it shows first, with ` •` after it while unsaved.
    pub(crate) title: String,
    /// What a screen reader hears for the name: "not saved" in words.
    pub(crate) title_name: String,
    /// The menu of the bar that is open, if one is.
    pub(crate) open: Option<BarMenu>,
}

impl App {
    /// Adds the toolbar's panel to the runtime's view, for its slot in the
    /// window's root panel (`chrome.rs`).
    pub(crate) fn toolbar_panel(&self, view: &mut View) {
        let name = self.patch_name();
        let unsaved = self.unsaved();
        let panel = Panel {
            model: self.toolbar_model(),
            title: if unsaved {
                format!("{name} •")
            } else {
                name.to_string()
            },
            title_name: if unsaved {
                format!("{name}, not saved")
            } else {
                name.to_string()
            },
            open: self.overlays.bar_menu(),
        };
        view.panel_with(toolbar_id(), Layer::Panels, panel, toolbar);
    }

    /// The toolbar's focus stops in the order Tab meets them: the bar's
    /// turned-on buttons, left to right. A menu's items are its own.
    pub(crate) fn toolbar_stops(&self) -> Vec<UiId> {
        self.toolbar_model()
            .placed(Place::Bar)
            .filter(|button| button.enabled)
            .map(|button| toolbar_id().with(button.name))
            .collect()
    }

    /// The message for a click, from the pointer, Enter or Space, or a
    /// screen reader, on a button of the bar: its press, while it is turned
    /// on.
    pub(crate) fn toolbar_click(&self, id: &UiId) -> Option<Message> {
        let [_, kudelma_ui_core::IdKey::Name(name)] = id.keys() else {
            return None;
        };
        if !id.is_under(&toolbar_id()) {
            return None;
        }
        let model = self.toolbar_model();
        model.placed(Place::Bar).find(|button| button.name == &**name)?.press()
    }
}

/// A button's role: Add module is the bar's one primary, Panic is danger,
/// a mode that is on is lit and pressed in, and the rest are secondary
/// (visual-system.md, Toolbar).
pub(crate) fn role_of(button: &Button) -> ButtonRole {
    match (button.name, button.on) {
        ("add_module", _) => ButtonRole::Primary,
        ("panic", _) => ButtonRole::Danger,
        // A view is a place, not a mode: the Sidebar icon is pressed in
        // while open, never lit (`bar_button`).
        ("sidebar", _) => ButtonRole::Secondary,
        (_, Some(true)) => ButtonRole::Lit,
        _ => ButtonRole::Secondary,
    }
}

/// The toolbar: the patch name, then the buttons in their groups, with
/// wider space between groups than inside them. No rule under it: its fill
/// parts it from the canvas.
fn toolbar(panel: &Panel) -> Element {
    row(panel, Length::FILL)
        .height(Length::FILL)
        .background(style::PANEL_FILL)
        // One stop with arrows inside, the WAI-ARIA toolbar pattern
        // (Brylie's decision, 2026-11-19): horizontal, so a screen reader
        // names Left and Right as its keys.
        .panel_node(Access::new(Role::Toolbar, "Toolbar"))
}

/// The toolbar's row: the name, the menus, Undo and Redo at the left; Add
/// module in the centre; the modes and Panic at the right. `width` is
/// [`Length::FILL`] in the window, where the two sides share what is left
/// equally, so Add module sits in the middle, and [`Length::Shrink`] when
/// the row is measured, so the sides are as narrow as their parts and the
/// name is its least room.
fn row(panel: &Panel, width: Length) -> Element {
    Element::row(parts(panel, width))
        .spacing(style::TOOLBAR_GROUP_GAP)
        .padding(style::TOOLBAR_PADDING)
        .align_y(Align::Center)
        .width(width)
        .height(Length::FILL)
}

/// The row's three parts, left to right: the left side, Add module, and
/// the right side, each sized by `width` as [`row`] says.
fn parts(panel: &Panel, width: Length) -> [Element; 3] {
    let group = |which: Group| {
        Element::row(
            panel
                .model
                .placed(Place::Bar)
                .filter(|button| button.group == which)
                .map(|button| bar_button(button, panel.open)),
        )
        .spacing(style::BUTTON_SPACING)
        .align_y(Align::Center)
    };
    // The patch name gives way first: it shrinks to its least room and is
    // cut, so no name can push a button out of the window, and its hover
    // text and accessible name keep all of it (visual-system.md, Toolbar,
    // the window's minimum size). Measured, it is that least room.
    let title = if width == Length::Shrink {
        Element::space(Length::Fixed(style::TITLE_MIN), Length::Shrink)
    } else {
        Element::row([Element::text(panel.title.clone(), style::HEADING_TEXT)])
            .width(Length::FILL)
            .even()
            .min_width(style::TITLE_MIN)
            .clip()
            .key("title")
            .hover_text(panel.title_name.clone())
            .access(kudelma_ui::access::Access::label(panel.title_name.clone()))
    };
    // The sides share the room evenly whatever their content, so Add
    // module stays in the middle; a side never gets narrower than its
    // buttons and the name's least room.
    let side = |parts: Vec<Element>| {
        Element::row(parts)
            .spacing(style::TOOLBAR_GROUP_GAP)
            .align_y(Align::Center)
            .width(width)
            .even()
    };
    // The name takes what its side leaves, and is cut there: so the side
    // does not ask for the whole name's width, it may be as narrow as the
    // window's least width lets it be (`widest_toolbar`).
    let left = side(vec![title, group(Group::Menus), group(Group::Edit)]).min_width(0.0);
    let right = side(vec![
        Element::space(width, Length::Shrink),
        group(Group::Modes),
        group(Group::Panic),
        group(Group::Sidebar),
    ]);
    [left, group(Group::Add), right]
}

impl App {
    /// The least width the toolbar needs, measured with `text`, the
    /// window's own typesetter: its buttons beside the patch name at its
    /// least room (visual-system.md, Toolbar, the window's minimum size).
    /// The two sides share the room equally, so Add module stays in the
    /// middle: the wider side counts twice. Undo and Redo are icons, so
    /// what they would undo does not widen it.
    pub(crate) fn widest_toolbar(&self, text: &mut dyn TextMeasure) -> f32 {
        let panel = Panel {
            model: self.toolbar_model(),
            title: String::new(),
            title_name: String::new(),
            open: None,
        };
        let [left, add, right] = parts(&panel, Length::Shrink).map(|part| {
            let mut layout = Layout::new(toolbar_id());
            layout.rebuild(part);
            layout.compute(Size::new(f32::INFINITY, style::TOOLBAR_HEIGHT), text);
            layout.size().width
        });
        let ends = style::TOOLBAR_PADDING.left + style::TOOLBAR_PADDING.right;
        2.0 * left.max(right) + add + 2.0 * style::TOOLBAR_GROUP_GAP + ends
    }
}

/// The icon `name` in `colour`, at `size`.
fn icon(name: &str, colour: Color, size: f32) -> Option<Element> {
    style::icon_look(name, colour).map(|look| Element::icon(look, size))
}

/// One button of the bar: its label, its icon, or both, in its role's
/// looks, a focus stop while it is turned on, with its hover text, which
/// is also its description, and a mode's on or off (ui-layer.md, section
/// 7, the toolbar button's row). File and View are menu buttons: a
/// chevron after the word, and pressed in while their menu is open.
fn bar_button(button: &Button, open: Option<BarMenu>) -> Element {
    let role = role_of(button);
    let tokens = role.tokens();
    let colour = if button.enabled {
        tokens.normal.text
    } else {
        tokens.off.text
    };
    let menu = match button.name {
        "file" => Some(BarMenu::File),
        "view" => Some(BarMenu::View),
        _ => None,
    };
    let mut access = Access::new(Role::Button, button.label.clone());
    if let Some(on) = button.on {
        access = access.value(Value::On(on));
    }
    let expanded = menu.map(|menu| open == Some(menu));
    if menu.is_some() {
        access = access.opens_menu();
    }
    access = if button.enabled {
        access.action(Action::Click).states(States {
            expanded,
            ..States::default()
        })
    } else {
        access.states(States {
            disabled: true,
            ..States::default()
        })
    };
    let word = || Element::text(button.label.clone(), style::CONTROL_TEXT);
    let face = match (button.icon, menu) {
        // An icon alone: a 20 px glyph in a 32 px square.
        (Some(name), _) if matches!(button.group, Group::Edit | Group::Sidebar) => {
            Element::row([icon(name, colour, style::ICON_BUTTON).unwrap_or_else(word)])
                .padding(style::ICON_BUTTON_PADDING)
        }
        (Some(name), _) => Element::row(icon(name, colour, style::ICON_BUTTON).into_iter().chain([word()]))
            .spacing(style::SPACE_SMALL)
            .align_y(Align::Center)
            .padding(style::BUTTON_PADDING),
        (None, Some(_)) => Element::row([word()].into_iter().chain(icon("menu", colour, style::ICON_ROW)))
            .spacing(style::SPACE_SMALL)
            .align_y(Align::Center)
            .padding(style::BUTTON_PADDING),
        (None, None) => Element::row([word()]).padding(style::BUTTON_PADDING),
    };
    // Every button of the bar is one height, its label in the middle.
    let face = face.min_height(style::BUTTON_HEIGHT).align_y(Align::Center);
    let mut looks = role.looks();
    // Pressed in while its menu is open, and the Sidebar icon while the
    // sidebar is open: plain, so the orange of a mode that is on stays for
    // what changes the player's hands, MIDI learn and Hold note.
    let held = button.group == Group::Sidebar && button.on == Some(true);
    if expanded == Some(true) || held {
        looks.normal = looks.pressed;
        looks.hovered = looks.pressed;
    }
    let face = face
        .radius(tokens.radius)
        .looks(looks)
        .key(button.name)
        .focusable()
        .access(access);
    match &button.hover {
        Some(hover) => face.hover_text(hover.clone()),
        None => face,
    }
}

pub(crate) mod menu;

pub(crate) use menu::BarMenu;
