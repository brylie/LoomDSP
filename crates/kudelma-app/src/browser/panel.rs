//! The module browser as panels of `kudelma-ui`'s Overlays layer (plan 3.2,
//! row 5; module-browser.md, Focus and Tab): the browser at its corner,
//! closing on a press outside it, and a library row's menu under its row.
//!
//! The browser is a modal dialog holding a combobox and its list box, by
//! the WAI-ARIA patterns. The search field is its one focus stop and keeps
//! the focus, even while a row's menu is open: it takes the list's keys
//! before it edits (`Element::takes_first`), and its active descendant is
//! the highlighted row, or the menu's highlighted item. The list scrolls
//! from the field's unused scroll keys (`keys_from`) and the wheel.
//! Hovering a row moves the highlight, and a right press or a screen
//! reader's ShowContextMenu opens a library row's menu (ui-layer.md,
//! section 5, rule 19).

use super::{
    ABOUT_TEXT_HEIGHT, About, Browser, DESCRIPTION_HEIGHT, HEADING_HEIGHT, INPUT_HEIGHT, INSERT_LINKED, LIST_HEIGHT,
    Message, Nav, PADDING, ROW_HEIGHT, SPACING, WIDTH, browser_id, insert_linked_id, menu_id, search_id,
};
use crate::App;
use crate::style;
use crate::style::SunkField;
use kudelma_ui::access::{Access, Action, Role, States};
use kudelma_ui::{Align, Element, Layer, Length, Placement, View};
use kudelma_ui_core::{Color, IdKey, Key, KeyEvent, Point, UiId};

/// The keys the search field leaves to the browser, before it edits: the
/// list's, the menu's, and the keys that open a row's menu. Tab is never
/// taken this way; the field is the dialog's only stop, so Tab stays.
const KEYS: [Key; 8] = [
    Key::Up,
    Key::Down,
    Key::PageUp,
    Key::PageDown,
    Key::Enter,
    Key::Escape,
    Key::ContextMenu,
    Key::F10,
];

/// Width of a library item's menu.
const MENU_WIDTH: f32 = crate::style::PANELS.browser_menu;

/// The colours the browser is painted in, from the style tokens. It stands
/// on a menu's raised surface (`menus::panel::surface`).
#[derive(Debug, Clone, Copy, PartialEq)]
struct Looks {
    text: Color,
    quiet: Color,
}

/// One row as the list shows it.
#[derive(Debug, Clone, PartialEq)]
struct Row {
    /// The key of the group it is in: its kind (`module`, `library`, ...),
    /// or, for a module while the search is empty, its family's icon name
    /// (`browser/list/<family icon name>/<type id>`).
    group: IdKey,
    /// Its own key in the group.
    key: IdKey,
    /// Its name.
    name: String,
    /// The words beside its icon.
    mark: &'static str,
    /// The icon before its name, if it has one.
    icon: Option<&'static str>,
    /// What a screen reader names it: its name, then its mark.
    label: String,
    /// What a screen reader says about it.
    description: String,
    /// A library item, which has a menu.
    library: bool,
    /// The highlighted row.
    highlighted: bool,
    /// The heading over its group, while the search is empty.
    heading: Option<&'static str>,
}

/// Everything the browser's panel shows, so the runtime builds it again
/// only when this changes.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Panel {
    at: Point,
    query: String,
    rows: Vec<Row>,
    empty: Option<&'static str>,
    about: Option<About>,
    /// The field's active descendant: the menu's highlighted item, or the
    /// highlighted row.
    active: Option<UiId>,
    looks: Looks,
}

/// A library row's open menu, as its panel shows it.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct MenuPanel {
    /// The row it hangs under.
    row: UiId,
    /// The row's name, which names the menu.
    name: String,
    /// Its one item is highlighted by the keys.
    highlighted: bool,
    /// The outline of the highlighted item, so the highlight never rests
    /// on its fill alone.
    outline: Color,
    fill: Color,
    hover: Color,
    text: Color,
}

impl App {
    /// Adds the open module browser, and its row's menu while one is open,
    /// to the runtime's view.
    pub(crate) fn browser_panel(&self, view: &mut View) {
        let Some(browser) = self.overlays.browser() else {
            return;
        };
        let looks = Looks {
            text: crate::style::TEXT,
            quiet: crate::style::QUIET,
        };
        let panel = browser.panel(looks);
        view.panel_with(browser_id(), Layer::Overlays, panel, build);
        if let Some(menu) = browser.menu_panel() {
            view.panel_with(menu_id(&menu.row), Layer::Overlays, menu, build_menu);
        }
    }

    /// The browser's message for a click on one of its parts: a row adds
    /// it, and Insert linked inserts its row linked. From the pointer, or a
    /// screen reader's Click.
    pub(crate) fn browser_click(&self, id: &UiId) -> Option<crate::Message> {
        let model = self.overlays.browser()?.model();
        let message = if let Some(at) = model.rows.iter().position(|row| row.id == *id) {
            Message::Pick(at)
        } else {
            let at = model.menu?;
            (*id == insert_linked_id(&model.rows.get(at)?.id)).then_some(Message::InsertLinked(at))?
        };
        Some(crate::Message::Browser(message))
    }

    /// The pointer came onto a row: it is highlighted, as the keys would
    /// highlight it (module-browser.md). Only the highlight moves; nothing
    /// is chosen.
    pub(crate) fn browser_hovered(&self, id: &UiId) -> Option<crate::Message> {
        let model = self.overlays.browser()?.model();
        let at = model.rows.iter().position(|row| row.id == *id)?;
        Some(crate::Message::Browser(Message::Hover(at)))
    }

    /// A row's context menu: a library row opens its menu.
    pub(crate) fn browser_context_menu(&self, id: &UiId, by_key: bool) -> Option<crate::Message> {
        let model = self.overlays.browser()?.model();
        let row = model.rows.iter().position(|row| row.id == *id)?;
        Some(crate::Message::Browser(Message::Menu { row, by_key }))
    }

    /// A press outside the browser closes it; one outside a row's menu only
    /// closes the menu.
    pub(crate) fn browser_pressed_outside(&self, root: &UiId) -> Option<crate::Message> {
        let model = self.overlays.browser()?.model();
        if *root == browser_id() {
            return Some(crate::Message::Browser(Message::Close));
        }
        let open = model.rows.get(model.menu?)?;
        (*root == menu_id(&open.id)).then_some(crate::Message::Browser(Message::CloseMenu))
    }

    /// A row's menu whose row scrolled out of view, or was cut away, closes
    /// with no choice, as a select's list does when its select scrolls
    /// away (ui-layer.md, section 5, rules 13 and 18). The focus never left
    /// the search field, so it has the keys again at once.
    pub(crate) fn browser_anchor_hidden(&self, root: &UiId) -> Option<crate::Message> {
        let model = self.overlays.browser()?.model();
        let open = model.rows.get(model.menu?)?;
        (*root == menu_id(&open.id)).then_some(crate::Message::Browser(Message::CloseMenu))
    }

    /// The browser's message for a key the search field leaves to it
    /// (`KEYS`), or `None` to let the field have it: the menu key,
    /// Shift+F10, or Alt+Enter opens a row's menu, and F10 alone goes on.
    pub(crate) fn browser_panel_key(&self, id: &UiId, key: &KeyEvent) -> Option<crate::Message> {
        self.overlays.browser()?;
        let KeyEvent::Pressed { key, modifiers, .. } = key else {
            return None;
        };
        if *id != search_id() {
            return None;
        }
        let message = match key {
            // Before Enter: Alt+Enter opens the row's menu, never adds.
            _ if key.opens_menu(*modifiers) => Message::Key(Nav::Menu),
            Key::Up => Message::Key(Nav::Up),
            Key::Down => Message::Key(Nav::Down),
            Key::PageUp => Message::Key(Nav::PageUp),
            Key::PageDown => Message::Key(Nav::PageDown),
            Key::Escape => Message::Key(Nav::Escape),
            Key::Enter => Message::Submit,
            _ => return None,
        };
        Some(crate::Message::Browser(message))
    }

    /// The browser's focus stops: its search field, while it is open and
    /// owns the input.
    pub(crate) fn browser_stops(&self) -> Vec<UiId> {
        let owns = self.overlays.owner() == crate::input_owner::InputOwner::Browser;
        if owns && self.overlays.browser().is_some() {
            vec![search_id()]
        } else {
            Vec::new()
        }
    }
}

impl Browser {
    /// The browser's panel model, in `looks`.
    fn panel(&self, looks: Looks) -> Panel {
        let model = &self.model;
        let rows = model
            .rows
            .iter()
            .enumerate()
            .map(|(at, row)| {
                let keys = row.id.keys();
                let (key, group) = match keys {
                    [.., group, key] => (key.clone(), group.clone()),
                    _ => unreachable!("a row's UI ID is browser/list/<kind>/<name>"),
                };
                Row {
                    group,
                    key,
                    name: row.name.clone(),
                    mark: row.mark,
                    icon: row.icon,
                    label: super::access::label(row),
                    description: row.description.clone(),
                    library: row.library,
                    highlighted: model.highlight == Some(at),
                    heading: row.group,
                }
            })
            .collect();
        let highlighted = model.highlight.and_then(|at| model.rows.get(at));
        let active = match (model.menu, model.menu_highlight) {
            (Some(open), Some(_)) => model.rows.get(open).map(|row| insert_linked_id(&row.id)),
            _ => highlighted.map(|row| row.id.clone()),
        };
        Panel {
            at: self.at,
            query: model.query.clone(),
            rows,
            empty: model.empty,
            about: model.about.clone(),
            active,
            looks,
        }
    }

    /// The open row menu's panel model, if a menu is open.
    fn menu_panel(&self) -> Option<MenuPanel> {
        let row = self.model.rows.get(self.model.menu?)?;
        Some(MenuPanel {
            row: row.id.clone(),
            name: row.name.clone(),
            highlighted: self.model.menu_highlight.is_some(),
            outline: crate::style::ACCENT,
            fill: crate::style::PANEL_FILL,
            hover: crate::style::RAISED,
            text: crate::style::TEXT,
        })
    }
}

/// The browser: its search field, the list or the line in its place, and
/// what the highlighted row is, in a floating box at its corner.
fn build(panel: &Panel) -> Element {
    build_contents(panel).panel_node(
        Access::new(Role::Dialog, "Add module").states(kudelma_ui::access::States {
            modal: true,
            ..kudelma_ui::access::States::default()
        }),
    )
}

/// What the module browser holds, inside its node.
fn build_contents(panel: &Panel) -> Element {
    let looks = panel.looks;
    let mut access = Access::new(Role::TextInput, "Search modules");
    if let Some(active) = &panel.active {
        access = access.active_descendant(active.clone());
    }
    let search = Element::field(panel.query.clone(), style::CONTROL_TEXT, style::CARET_MARGIN)
        .placeholder("Search modules", looks.quiet)
        .padding(style::SPACE_GAP)
        .width(Length::FILL)
        .height(Length::Fixed(INPUT_HEIGHT))
        .sunk_field()
        .key("search")
        .takes_first(KEYS)
        .access(access);
    let list = match panel.empty {
        Some(line) => Element::column([Element::text(line, style::CONTROL_TEXT)
            .colour(looks.quiet)
            .wrap()
            .key("empty")
            .access(Access::label(line))])
        .padding(style::SPACE_ROW)
        .width(Length::FILL)
        .height(Length::Fixed(LIST_HEIGHT))
        .key("list"),
        None => list(panel),
    };
    let about = match &panel.about {
        // A long description clips, and the ID line under it stays: the
        // description gets a fixed height, the room the ID line leaves, so
        // a font that wraps it to one more line never pushes the ID out.
        Some(about) => Element::column([
            Element::column([Element::text(about.text.clone(), style::BODY_TEXT)
                .colour(looks.text)
                .wrap()])
            .width(Length::FILL)
            .height(Length::Fixed(ABOUT_TEXT_HEIGHT))
            .clip(),
            Element::text(about.detail.clone(), style::SMALL_TEXT).colour(looks.quiet),
        ])
        .spacing(style::SPACE_TIGHT)
        .key("about")
        .access(Access::label(format!("{} {}", about.text, about.detail))),
        None => Element::column([]),
    };
    let about = Element::column([about])
        .width(Length::FILL)
        .height(Length::Fixed(DESCRIPTION_HEIGHT))
        .clip();
    // A menu's raised surface, with no outline (visual-system.md, The
    // module browser). The panel stays `WIDTH` by `HEIGHT`, which the
    // canvas keeps it inside by.
    crate::menus::panel::surface(
        Element::column([search, list, about])
            .spacing(SPACING)
            .padding(PADDING)
            .width(Length::Fixed(WIDTH)),
    )
    .placed(Placement::At(panel.at))
    .closes_on_press_outside()
    .opaque()
}

/// The list box: the rows, in a group per kind so each row's UI ID is
/// `browser/list/<kind>/<name>` (`browser/list/<family icon name>/<type
/// id>` for a module while the search is empty), scrolling under the
/// field's keys. While
/// the search is empty each group has a heading, on a line of its own,
/// and is a group a screen reader finds by the heading's name, as the
/// grouped options of the WAI-ARIA Listbox pattern are
/// (<https://www.w3.org/WAI/ARIA/apg/patterns/listbox/>). A heading is no
/// option, so the keys and a screen reader never select it
/// (module-browser.md, Headings).
fn list(panel: &Panel) -> Element {
    let size = panel.rows.len();
    let mut groups: Vec<(IdKey, Option<&'static str>, Vec<Element>)> = Vec::new();
    for (at, row) in panel.rows.iter().enumerate() {
        let element = row_element(row, at, panel.looks);
        match groups.last_mut() {
            Some((group, _, rows)) if *group == row.group => rows.push(element),
            _ => groups.push((row.group.clone(), row.heading, vec![element])),
        }
    }
    let looks = panel.looks;
    let column = Element::column(groups.into_iter().map(|(group, heading, rows)| {
        let Some(heading) = heading else {
            return Element::column(rows)
                .spacing(style::SPACE_SMALL)
                .width(Length::FILL)
                .key(group);
        };
        let line = Element::text(heading, style::SMALL_TEXT)
            .colour(looks.quiet)
            .padding(kudelma_ui::Padding::symmetric(0.0, style::SPACE_ROW))
            .width(Length::FILL)
            .height(Length::Fixed(HEADING_HEIGHT))
            .key(super::HEADING_KEY);
        Element::column(std::iter::once(line).chain(rows))
            .spacing(style::SPACE_SMALL)
            .width(Length::FILL)
            .key(group)
            .access(Access::new(Role::Group, heading))
    }))
    .spacing(style::SPACE_SMALL)
    .width(Length::FILL);
    Element::scroll(column, style::scroll())
        .key("list")
        .keys_from(search_id())
        .width(Length::FILL)
        .height(Length::Fixed(LIST_HEIGHT))
        .access(Access::new(Role::ListBox, "Modules").size_of_set(size))
}

/// One row: its family's icon, its name, and its mark, the family word, so
/// the icon is never the only cue (visual-system.md, Family icons); under
/// a heading that says the family, the heading is that cue. The
/// icon has no node; the row's name holds the family word. A row with no
/// icon keeps its room, so the names line up.
fn row_element(row: &Row, at: usize, looks: Looks) -> Element {
    let icon = match row.icon.and_then(|name| style::icon_look(name, style::ICON_COLOUR)) {
        Some(look) => Element::icon(look, style::ICON_ROW),
        None => Element::space(Length::Fixed(style::ICON_ROW), Length::Fixed(style::ICON_ROW)),
    };
    // The highlighted row is a raised button, the secondary role's, as a
    // menu's is, never an orange outline; its mark takes the row's text
    // colour there, since the quiet colour on the raised grey would fall
    // under 4.5:1 (visual-system.md, The module browser).
    let mark = if row.highlighted { looks.text } else { looks.quiet };
    let mut element = Element::row([
        icon,
        Element::text(row.name.clone(), style::CONTROL_TEXT).colour(looks.text),
        Element::text(row.mark, style::SMALL_TEXT).colour(mark),
    ])
    .spacing(style::SPACE_ROW)
    .align_y(Align::Center)
    .padding(kudelma_ui::Padding::symmetric(0.0, style::SPACE_ROW))
    .width(Length::FILL)
    .height(Length::Fixed(ROW_HEIGHT));
    if row.highlighted {
        let raised = style::Role::Secondary.looks().normal;
        element = element
            .background(raised.background.unwrap_or(style::RAISED))
            .relief(raised.relief)
            .radius(style::MENU_ITEM_RADIUS);
    }
    let access = Access::new(Role::ListBoxOption, row.label.clone())
        .description(row.description.clone())
        .states(States {
            selected: row.highlighted,
            ..States::default()
        })
        .position_in_set(at)
        .action(Action::Click);
    let element = element.key(row.key.clone()).reports_hover().access(access);
    if row.library { element.context_menu() } else { element }
}

/// A library row's menu: Insert linked, under its row, closing on a press
/// outside. Its item is no focus stop: the field keeps the focus.
fn build_menu(menu: &MenuPanel) -> Element {
    build_menu_contents(menu).panel_node(Access::new(Role::Menu, menu.name.clone()))
}

/// What a library row's menu holds, inside its node.
fn build_menu_contents(menu: &MenuPanel) -> Element {
    let hovered = kudelma_ui::StateLook {
        shadow: None,
        relief: Default::default(),
        background: Some(menu.hover),
        text: None,
        quiet: None,
    };
    let normal = kudelma_ui::StateLook {
        shadow: None,
        relief: Default::default(),
        background: menu.highlighted.then_some(menu.hover),
        text: None,
        quiet: None,
    };
    let item = Element::text(INSERT_LINKED, style::CONTROL_TEXT)
        .colour(menu.text)
        .padding(style::BUTTON_PADDING)
        .width(Length::FILL)
        // The same width either way, so the highlight moves nothing.
        .border(
            style::MENU_BORDER,
            if menu.highlighted {
                menu.outline
            } else {
                crate::style::QUIET
            },
        )
        .radius(style::MENU_ITEM_RADIUS)
        .looks(kudelma_ui::Looks {
            normal,
            hovered,
            pressed: hovered,
            off: kudelma_ui::StateLook::default(),
        })
        .key("insert-linked")
        .access(Access::new(Role::MenuItem, INSERT_LINKED).action(Action::Click));
    Element::column([item])
        .padding(style::SPACE_SMALL)
        .width(Length::Fixed(MENU_WIDTH))
        .background(menu.fill)
        .border(style::MENU_BORDER, crate::style::QUIET)
        .radius(style::MENU_RADIUS)
        .shadow(style::MENU_SHADOW)
        .placed(Placement::Under(menu.row.clone()))
        .closes_on_press_outside()
}

#[cfg(test)]
mod tests;
