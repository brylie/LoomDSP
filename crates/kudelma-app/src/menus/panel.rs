//! The probe menu, the toolbar's menus, and Open recent's submenu as panels of `kudelma-ui`'s Overlays layer
//! (ui-layer.md, section 6, rule 8; plan 3.2, row 3b): placed where they
//! were asked for, closing on a press outside, with the menu shadow. Their
//! items are menu items and focus stops, and the menu's highlight is the
//! runtime's focus on an item. The tile menu is one too (row 3d): placed
//! at the tile's top-left corner from the keyboard, or where the pointer
//! pressed. So is the cable picker: centred in the window, with its name
//! as a heading over a scrolling list, closing on a press outside as
//! the others do.

use super::{MenuKind, MenuModel};
use crate::pane::edit::menu::SHOW_AS;
use crate::pane::menu::PaneMenu;
use crate::style;
use crate::{App, Message};
use kudelma_ui::access::{Access, Action, Role, Value};
use kudelma_ui::{Align, Element, Layer, Length, Placement, View};
use kudelma_ui_core::{Color, IdKey, Key, KeyEvent, UiId};

/// The width of the tile menu, in logical pixels: its items' 200 and the
/// menu's padding.
const TILE_MENU_WIDTH: f32 = crate::style::PANELS.tile_menu_width;

/// The room inside a placed menu, around its rows.
const MENU_PADDING: f32 = crate::style::MENU_PADDING;

/// The word before a missing recent patch's folder, so its state is said
/// in words, not by its dim colour alone.
const NOT_FOUND: &str = "Not found";

/// The width of the cable picker, in logical pixels.
const CABLE_MENU_WIDTH: f32 = crate::style::PANELS.cable_menu_width;

/// The most height the cable picker takes, in logical pixels: a longer
/// list scrolls inside it.
const CABLE_MENU_HEIGHT: f32 = crate::style::PANELS.cable_menu_height;

/// How many rows Page Up and Page Down move in the cable picker: about as
/// many as its box shows, as the module browser's list moves by its own.
const CABLE_PAGE_ROWS: usize = 10;

/// One item as the menu's panel shows it.
#[derive(Debug, Clone, PartialEq)]
struct Item {
    /// Its keys under the menu's UI ID: one for most items, more for
    /// one such as `make-slot/<role>` (ui-layer.md, section 4), so the
    /// element the runtime lays out has the item's own UI ID.
    path: Vec<IdKey>,
    /// Its place in the menu, from 0, in the model's order: a row inside a
    /// column says it, so a screen reader counts it among all the items,
    /// not among the column's.
    position: usize,
    /// What it says.
    label: String,
    /// What a screen reader hears after its name, and its hover text: a
    /// recent patch's whole path, or why it is off.
    description: Option<String>,
    /// The quiet second line under it: its description, or a recent
    /// patch's folder.
    second: Option<String>,
    /// The second line is a folder, on one line in small text, cut in its
    /// middle when it is too long.
    folder: bool,
    /// It opens a submenu: whether that is open (`aria-expanded`).
    opens: Option<bool>,
    /// It tells the app when the pointer comes onto it and leaves, for a
    /// submenu's delays.
    reports: bool,
    /// A line over it parts it from the items before.
    parted: bool,
    /// The key that does the same, at the right of the row.
    key: Option<String>,
    /// Whether it is checked, for an item that can be.
    checked: Option<super::Check>,
    /// Shown dimmed: a recent patch that was not there.
    dim: bool,
    /// Turned off: it picks nothing, and keeps the focus (rule 2).
    off: bool,
    /// The menu's highlighted item, which is its focused one: the weak
    /// fill, whether the pointer or the keys put it there (Brylie's
    /// decision, 2026-11-20), with the focus ring on top from the keys.
    highlighted: bool,
}

/// Everything the menu's panel shows, so the runtime builds it again only
/// when this changes.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Panel {
    /// The menu's name, its node's name.
    label: String,
    /// Its items, in order.
    items: Vec<Item>,
    /// Where it goes: placed, or `None` for centred in the window, with
    /// its heading over a scrolling list (the cable picker).
    placement: Option<Placement>,
    /// Its name over its items, in a centred menu.
    heading: Option<String>,
    /// A placed menu's rows go in a scroll keyed `list`, as Recent's do: a
    /// list long enough to be cut to the window then scrolls (ui-layer.md,
    /// section 5, rule 13).
    scrolls: bool,
    /// The note at its foot, which says more about the highlighted item or
    /// is empty. `None` in a menu with no such words.
    note: Option<String>,
    /// How wide it is.
    width: f32,
    /// The colour of its text.
    text: Color,
    /// Some item can be checked, so every item keeps a column for the
    /// mark before its label, and the labels line up.
    marks: bool,
    /// The least height of a row.
    row_height: f32,
    /// It holds the window: every menu but a submenu, whose menu under it
    /// holds it already.
    modal: bool,
}

impl App {
    /// Adds the open menu to the runtime's view, and Open recent's submenu
    /// beside File while it is open.
    pub(crate) fn menu_panel(&self, view: &mut View) {
        for menu in self.runtime_menus() {
            self.add_menu(view, menu);
        }
    }

    /// Adds `menu` to the runtime's view.
    fn add_menu(&self, view: &mut View, menu: MenuModel) {
        let mut arranges = false;
        let (placement, width) = match menu.kind {
            MenuKind::Probe => match self.overlays.probe_menu() {
                Some(probe) => (Some(Placement::At(probe.at())), crate::probe_menu::WIDTH),
                None => return,
            },
            // Beside File's Open recent item, its first row level with
            // it, or at its left where the window ends.
            MenuKind::Recent => (
                Some(Placement::Beside {
                    of: super::open_recent_id(),
                    inset: MENU_PADDING,
                }),
                crate::recent::LIST_WIDTH,
            ),
            MenuKind::Bar(menu) => (
                Some(Placement::Under(crate::toolbar::toolbar_id().with(menu.name()))),
                crate::recent::LIST_WIDTH,
            ),
            MenuKind::Tile(_) => match self.overlays.tile_menu() {
                Some((_, at)) => (Some(Placement::At(at)), TILE_MENU_WIDTH),
                None => return,
            },
            MenuKind::Pane => match self.overlays.pane_menu() {
                Some(PaneMenu::More { .. }) => (
                    Some(Placement::Under(crate::pane::menu::more_id())),
                    crate::recent::LIST_WIDTH,
                ),
                Some(PaneMenu::Meter { at, .. } | PaneMenu::Item { at, .. } | PaneMenu::Size { at, .. }) => {
                    (Some(Placement::At(*at)), TILE_MENU_WIDTH)
                }
                Some(PaneMenu::Arrange { .. }) => {
                    arranges = true;
                    (
                        Some(Placement::Below {
                            under: crate::pane::edit::arrange_id(),
                            above: crate::stats_bar::stats_id(),
                            gap: crate::style::SPACE_ROW,
                        }),
                        crate::recent::LIST_WIDTH,
                    )
                }
                None => return,
            },
            // Centred, not anchored: it opens from a tile by a key and
            // lists ports from across the level.
            MenuKind::Cable => (None, CABLE_MENU_WIDTH),
        };
        // The cable picker's rows and Recent's are keyed under their list,
        // which keeps the scroll's offset.
        let base = match menu.kind {
            MenuKind::Cable => crate::cable_picker::list_id(),
            MenuKind::Recent => super::recent_list_id(),
            MenuKind::Pane if arranges => crate::pane::edit::menu::arrange_list_id(),
            _ => menu.id.clone(),
        };
        // With rows, which are all menu items and focus stops, the list is
        // never a stop itself, so the menu still holds only its items (the
        // WAI-ARIA menu pattern); with none there is nothing to scroll.
        let scrolls = arranges || (menu.kind == MenuKind::Recent && !menu.items.is_empty());
        let rows = match menu.kind {
            MenuKind::Recent => self.overlays.recent_rows().map(Vec::as_slice).unwrap_or_default(),
            _ => &[],
        };
        let file = menu.kind == MenuKind::Bar(crate::toolbar::BarMenu::File);
        let reports = file || menu.kind == MenuKind::Recent;
        let open_recent = super::open_recent_id();
        let of_pane = menu.kind == MenuKind::Pane;
        let note = (of_pane && menu.items.iter().any(|item| item.description.is_some())).then(|| {
            let item = menu.highlight.and_then(|at| menu.items.get(at));
            item.and_then(|item| item.description.clone()).unwrap_or_default()
        });
        let panel = Panel {
            items: menu
                .items
                .iter()
                .enumerate()
                .map(|(at, item)| Item {
                    path: item.id.keys()[base.keys().len()..].to_vec(),
                    position: at,
                    label: item.label.clone(),
                    description: item.description.clone(),
                    // A recent patch shows its folder; any other item, outside
                    // the Panel pane's menus, its description.
                    second: match rows.get(at) {
                        Some(row) if row.missing => Some(format!("{NOT_FOUND} · {}", row.folder)),
                        Some(row) => Some(row.folder.clone()),
                        None => item.description.clone().filter(|_| !of_pane),
                    },
                    folder: rows.get(at).is_some(),
                    opens: (file && item.id == open_recent).then(|| self.overlays.submenu().is_some()),
                    reports,
                    parted: item.parted,
                    key: item.key.clone(),
                    checked: item.checked,
                    dim: rows.get(at).is_some_and(|row| row.missing),
                    off: item.message.is_none(),
                    // Open recent stays lit while its submenu is open.
                    highlighted: menu.highlight == Some(at)
                        || (file && item.id == open_recent && self.overlays.submenu().is_some()),
                })
                .collect(),
            heading: placement.is_none().then(|| menu.label.clone()),
            label: menu.label.clone(),
            scrolls,
            note,
            placement,
            width,
            text: crate::style::TEXT,
            marks: menu.items.iter().any(|item| item.checked.is_some()),
            row_height: if menu.kind == MenuKind::Recent {
                style::PANELS.recent_item
            } else {
                style::PANELS.menu_item
            },
            modal: menu.kind != MenuKind::Recent,
        };
        view.panel_with(menu.id, Layer::Overlays, panel, build);
    }

    /// The open menus, the runtime's: the one open, and Open recent's
    /// submenu while it is open beside File.
    pub(crate) fn runtime_menus(&self) -> Vec<MenuModel> {
        let Some(parent) = self.runtime_menu().and_then(|_| self.parent_menu_model()) else {
            return Vec::new();
        };
        let mut menus = vec![parent];
        menus.extend(self.recent_model());
        menus
    }

    /// The open menu the keys are in: the tile menu, the probe menu, a
    /// toolbar menu, or Open recent's submenu, each the runtime's.
    pub(crate) fn runtime_menu(&self) -> Option<MenuModel> {
        // Only while it owns the input: under Help or a question it is
        // covered, so it is neither drawn nor reported, and refuses a
        // screen reader's actions (section 7, rule 24).
        let owns = matches!(
            self.overlays.owner(),
            crate::input_owner::InputOwner::ProbeMenu | crate::input_owner::InputOwner::TileMenu
        );
        // The cable picker shares the tile menu's owner.
        self.menu_model().filter(|_| owns)
    }

    /// The message for a click on one of the runtime menu's items, from the
    /// pointer, Enter or Space, or a screen reader: what picking it sends.
    pub(crate) fn menu_click(&self, id: &UiId) -> Option<Message> {
        self.runtime_menus()
            .into_iter()
            .flat_map(|menu| menu.items)
            .find(|item| item.id == *id)
            .and_then(|item| item.message)
    }

    /// The message for a press outside the runtime menu `root`: close it
    /// (section 5, rule 14). Open recent's submenu is told only of a
    /// press outside File too, which closes both: a press in File goes to
    /// File's item (`kudelma-ui`'s `pressed_outside`).
    pub(crate) fn menu_pressed_outside(&self, root: &UiId) -> Option<Message> {
        if *root == super::probe_id() {
            Some(Message::ProbeMenu(crate::probe_menu::Message::Close))
        } else if *root == super::recent_id() {
            Some(Message::Recent(crate::recent::Message::Close))
        } else if *root == crate::cable_picker::cable_id()
            || *root == crate::pane::menu::menu_id()
            || self
                .overlays
                .bar_menu()
                .is_some_and(|menu| *root == crate::toolbar::menu::menu_id(menu))
            || self
                .overlays
                .tile_menu()
                .is_some_and(|(module, _)| *root == super::tile_id(module))
        {
            Some(Message::CloseTileMenu)
        } else {
            None
        }
    }

    /// The message for Up, Down, Home, or End inside the cable picker's
    /// list, Recent's, or Arrange's, or Page Up or Page Down inside the cable picker's,
    /// which take them before their scroll would: the focus moves to the next item, the one before, the
    /// first, or the last, as on any menu, or a page on, stopping at the
    /// ends, as the module browser's list does (section 6, rule 8). `None`
    /// for any other element or key.
    pub(crate) fn menu_panel_key(&self, id: &UiId, key: &KeyEvent) -> Option<Message> {
        let menu = self.runtime_menu()?;
        let list = match menu.kind {
            MenuKind::Cable => crate::cable_picker::list_id(),
            MenuKind::Recent => super::recent_list_id(),
            MenuKind::Pane => crate::pane::edit::menu::arrange_list_id(),
            _ => return None,
        };
        let KeyEvent::Pressed { key, .. } = key else {
            return None;
        };
        if *id != list {
            return None;
        }
        let last = menu.items.len().checked_sub(1)?;
        let at = menu.highlight.unwrap_or(0);
        match key {
            Key::PageUp | Key::PageDown if menu.kind != MenuKind::Cable => return None,
            Key::PageUp => {
                return Some(Message::MenuMove {
                    to: at.saturating_sub(CABLE_PAGE_ROWS),
                });
            }
            Key::PageDown => {
                return Some(Message::MenuMove {
                    to: (at + CABLE_PAGE_ROWS).min(last),
                });
            }
            _ => {}
        }
        let to = super::step(menu.highlight, menu.items.len(), key)?;
        Some(Message::MenuMove { to })
    }

    /// The runtime menus' items as focus stops, in order: File's, then
    /// its submenu's.
    pub(crate) fn menu_stops(&self) -> Vec<UiId> {
        self.runtime_menus()
            .into_iter()
            .flat_map(|menu| menu.items)
            .map(|item| item.id)
            .collect()
    }
}

/// The menu: a column of items in a box with the menu shadow, placed, and
/// closing on a press outside. The cable picker's box is centred, with its
/// heading over its rows in a scroll.
fn build(panel: &Panel) -> Element {
    build_contents(panel).panel_node(
        Access::new(Role::Menu, panel.label.clone())
            .states(kudelma_ui::access::States {
                modal: panel.modal,
                ..kudelma_ui::access::States::default()
            })
            .size_of_set(panel.items.len()),
    )
}

/// What a menu holds, inside its node.
fn build_contents(panel: &Panel) -> Element {
    let items: Vec<&Item> = panel.items.iter().collect();
    debug_assert!(
        keys_grouped(&items),
        "a menu's items keep each shared key together, and no item is a prefix of another"
    );
    let Some(placement) = &panel.placement else {
        return centred(panel, &items);
    };
    // In a scroll, the rows keep the size and place they have without one
    // (Brylie's decision, 2026-11-27): the scroll's ring room takes the
    // place of the menu's padding, and the menu grows by the scrollbar's
    // gutter, which stays when nothing scrolls.
    let (rows, padding, width) = if panel.scrolls {
        let scroll = style::scroll();
        let gutter = style::scroll_gutter();
        (
            vec![list(Element::column(rows(panel, &items, 0)).width(Length::FILL), false)],
            (MENU_PADDING - scroll.ring).max(0.0),
            panel.width + gutter,
        )
    } else {
        (rows(panel, &items, 0), MENU_PADDING, panel.width)
    };
    let rows = match &panel.note {
        Some(note) => vec![
            Element::column(rows).width(Length::FILL).min_height(0.0),
            foot(panel, note),
        ],
        None => rows,
    };
    surface(Element::column(rows).padding(padding).width(Length::Fixed(width)))
        .placed(placement.clone())
        .closes_on_press_outside()
}

/// A menu's raised surface (visual-system.md, Menus): the prototype's
/// gradient, a light top edge, rounded corners, and the menu shadow, with
/// no outline unless increased contrast draws one. The module browser
/// stands on it too.
pub(crate) fn surface(menu: Element) -> Element {
    menu.background(style::MENU_FILL)
        .relief(style::MENU_RELIEF)
        .border(style::MENU_OUTLINE, style::EDGE)
        .radius(style::MENU_RADIUS)
        .shadow(style::MENU_SHADOW)
}

/// The line that parts some of a menu's items from others: the one line
/// a menu keeps, with room above and below it.
fn parting() -> Element {
    let line = Element::space(Length::FILL, Length::Fixed(style::RULE)).background(style::MENU_SEPARATOR);
    Element::column([line])
        .padding(kudelma_ui::Padding::symmetric(style::MENU_SEPARATOR_SPACE, 0.0))
        .width(Length::FILL)
}

/// The note at a menu's foot, in the same place for every item. It keeps its
/// room while it is empty, so that no item moves under the pointer. It gives
/// no node: it is the description of the item it is about.
fn foot(panel: &Panel, note: &str) -> Element {
    let words = Element::text(note, style::BODY_TEXT).quiet().wrap().width(Length::FILL);
    let gutter = if panel.scrolls { style::scroll().ring } else { 0.0 };
    let words = Element::column([words])
        .padding(style::MENU_ROW_PADDING)
        .min_height(style::PANELS.menu_note)
        .width(Length::FILL);
    Element::column([parting(), words])
        .padding(kudelma_ui::Padding::symmetric(0.0, gutter))
        .width(Length::FILL)
}

/// The cable picker: its heading, then its rows in a scroll keyed `list`,
/// in a box centred in the window (ui-layer.md, section 5, rule 13),
/// closing on a press outside it with either button (rule 14). The heading
/// gives no node: the menu is named by the same text, and a menu holds only
/// its items (the WAI-ARIA menu pattern).
fn centred(panel: &Panel, items: &[&Item]) -> Element {
    let heading = panel.heading.clone().unwrap_or_default();
    let list = list(
        Element::column(rows(panel, items, 0))
            .spacing(style::SPACE_TIGHT)
            .width(Length::FILL),
        true,
    )
    .height(Length::FILL);
    let menu = Element::column([Element::text(heading, style::HEADING_TEXT).colour(panel.text), list])
        .spacing(style::SPACE_GAP)
        .padding(style::SPACE_ROW)
        .width(Length::Fixed(panel.width))
        .max_height(CABLE_MENU_HEIGHT)
        .min_height(0.0);
    surface(menu)
        .opaque()
        .placed(Placement::Centred)
        .closes_on_press_outside()
}

/// A menu's rows in a scroll keyed `list`, which shrinks when the menu is
/// cut to the window or to its own most height, and scrolls. With `pages`,
/// Page Up and Page Down move the focus a page, as in the cable picker
/// (section 6, rule 8); without, they scroll the list, as any scroll
/// container's do.
fn list(rows: Element, pages: bool) -> Element {
    let list = Element::scroll(rows, style::scroll()).key("list");
    // Its own arrows would scroll it; in a menu they move the focus among
    // the items, so the list asks the app first (section 6, rule 6, step
    // 2b; the WAI-ARIA menu pattern).
    let list = if pages {
        list.takes_first([Key::Up, Key::Down, Key::Home, Key::End, Key::PageUp, Key::PageDown])
    } else {
        list.takes_first([Key::Up, Key::Down, Key::Home, Key::End])
    };
    list.min_height(0.0).width(Length::FILL)
}

/// True when `rows` can key every row with its whole UI ID and no two
/// columns share one: the items with a shared leading run of keys sit next
/// to each other, and no item's keys begin another's. The menus' own order
/// gives this (the make-slot items, then each slot's swaps, by kind), and
/// a debug build checks it.
fn keys_grouped(items: &[&Item]) -> bool {
    for (at, item) in items.iter().enumerate() {
        for other in &items[at + 1..] {
            let shorter = item.path.len().min(other.path.len());
            if item.path[..shorter] == other.path[..shorter] {
                return false;
            }
        }
        for depth in 1..item.path.len() {
            let prefix = &item.path[..depth];
            let has = |other: &&Item| other.path.len() > depth && other.path[..depth] == *prefix;
            let first = items.iter().position(has).unwrap_or(at);
            let last = items.iter().rposition(has).unwrap_or(at);
            if !items[first..=last].iter().all(has) {
                return false;
            }
        }
    }
    true
}

/// The rows of `items`, in order, keyed by their keys from `depth` on:
/// items next to each other whose IDs share the key at `depth` go in a
/// column keyed by it, so a row's UI ID is its item's whole ID.
fn rows(panel: &Panel, items: &[&Item], depth: usize) -> Vec<Element> {
    let mut out = Vec::new();
    let mut at = 0;
    while at < items.len() {
        let item = items[at];
        // A group's first line goes above the group, over its heading, so
        // inside the group it is not drawn again.
        if item.parted && !(at == 0 && depth > 0) {
            out.push(parting());
        }
        if item.path.len() == depth + 1 {
            out.push(row(panel, item, item.path[depth].clone()));
            at += 1;
            continue;
        }
        let key = &item.path[depth];
        let group = items[at..]
            .iter()
            .take_while(|other| other.path.len() > depth + 1 && other.path[depth] == *key)
            .count();
        let mut held = rows(panel, &items[at..at + group], depth + 1);
        let named = (depth == 0).then(|| group_name(key)).flatten();
        if let Some(name) = named {
            held.insert(0, heading(name));
        }
        let column = Element::column(held).width(Length::FILL).key(key.clone());
        out.push(match named {
            Some(name) => column.access(Access::new(Role::Group, name)),
            None => column,
        });
        at += group;
        // A named group is fenced below too, so the item after it never
        // reads as one more of its choices.
        if named.is_some() && items.get(at).is_some_and(|next| !next.parted) {
            out.push(parting());
        }
    }
    out
}

/// The name of the group of items keyed `key`, which a heading over them
/// and the group's node say: a panel item's Show as, and View's Map.
fn group_name(key: &IdKey) -> Option<&'static str> {
    if *key == IdKey::from(SHOW_AS) {
        Some("Show as")
    } else if *key == IdKey::from(crate::toolbar::menu::MAP_GROUP) {
        Some("Map")
    } else {
        None
    }
}

/// The quiet line over a group of a menu's items. The group's node says it.
fn heading(words: &'static str) -> Element {
    Element::text(words, style::SMALL_TEXT)
        .quiet()
        .padding(style::MENU_ROW_PADDING)
}

/// The first line of an item: its label, after the column for a mark in
/// a menu that has one, and before its key at the right.
fn first_line(panel: &Panel, item: &Item, label: Element) -> Element {
    if item.key.is_none() && !panel.marks {
        return label;
    }
    // Only a state that is on shows: a tick for a checked item, a dot for
    // the chosen radio, in the text's colour, not a value's orange. An off
    // one leaves the column empty, as the row's node still says it.
    let colour = if item.off {
        style::Role::Plain.looks().off.text.unwrap_or(crate::style::QUIET)
    } else {
        panel.text
    };
    let mark = panel.marks.then(|| {
        let (radio, on) = match item.checked {
            Some(super::Check::Radio(on)) => (true, on),
            Some(super::Check::Box(on)) => (false, on),
            None => (false, false),
        };
        Element::menu_mark(radio, on, colour, style::MENU_MARK.size)
    });
    let key = item.key.as_ref().map(|key| {
        // A submenu's mark is drawn at the key text's size, so it reads as
        // "more here" (visual-system.md, Submenus).
        let mark = (key == crate::toolbar::menu::SUBMENU_MARK)
            .then(|| crate::style::icon_look("submenu", if item.off { colour } else { crate::style::QUIET }))
            .flatten()
            .map(|look| Element::icon(look, crate::style::BODY));
        if let Some(mark) = mark {
            return mark;
        }
        let key = Element::text(key.clone(), style::BODY_TEXT);
        // A turned-off item's key takes its off look, as its label does.
        // Otherwise it is quiet, and bright on the highlight (`row`).
        if item.off { key } else { key.quiet() }
    });
    let parts = [mark, Some(label.width(Length::FILL)), key];
    Element::row(parts.into_iter().flatten())
        .spacing(style::MENU_MARK.gap)
        .align_y(Align::Center)
        .width(Length::FILL)
}

/// One item: its label, with its key and its mark where it has them, and a
/// quiet second line where it has one.
fn row(panel: &Panel, item: &Item, key: IdKey) -> Element {
    let label = Element::text(item.label.clone(), style::CONTROL_TEXT);
    // A turned-off item takes its text colour from its off look, the plain
    // role's, as a turned-off control in Preferences does.
    let label = match (item.off, item.dim) {
        (true, _) => label,
        (false, true) => label.quiet(),
        (false, false) => label.colour(panel.text),
    };
    let mut lines = vec![first_line(panel, item, label)];
    let role = match item.checked {
        Some(super::Check::Radio(_)) => Role::MenuItemRadio,
        Some(super::Check::Box(_)) => Role::MenuItemCheckBox,
        None => Role::MenuItem,
    };
    // A missing patch says so in its name too, never by its dim colour
    // alone (visual-system.md, Submenus).
    let name = if item.dim {
        format!("{}, not found", item.label)
    } else {
        item.label.clone()
    };
    let mut access = Access::new(role, name)
        .action(Action::Click)
        .position_in_set(item.position);
    if let Some(checked) = item.checked {
        access = access.value(Value::On(checked.on()));
    }
    access = access.states(kudelma_ui::access::States {
        disabled: item.off,
        expanded: item.opens,
        ..kudelma_ui::access::States::default()
    });
    if item.opens.is_some() {
        access = access.opens_menu();
    }
    if let Some(words) = &item.second {
        // A folder stays on one line, its middle cut to fit
        // (visual-system.md, Submenus). A turned-off item's reason wraps
        // inside the menu. Other second lines stay as they were.
        let line = if item.folder {
            Element::text(words.clone(), style::SMALL_TEXT)
                .cut_middle()
                .width(Length::FILL)
        } else if item.off {
            Element::text(words.clone(), style::BODY_TEXT)
                .wrap()
                .width(Length::FILL)
        } else {
            Element::text(words.clone(), style::BODY_TEXT)
        };
        lines.push(line.quiet());
    }
    if let Some(words) = &item.description {
        access = access.description(words.clone());
    }

    // The row under the pointer or the keys is a raised button, the
    // secondary role's, and sinks while pressed (visual-system.md, Menus).
    // Its quiet text, a key or a second line, takes the row's text colour
    // there: quiet on the raised grey would fall under 4.5:1.
    let button = style::Role::Secondary.looks();
    let lit = |look: kudelma_ui::StateLook| kudelma_ui::StateLook {
        quiet: look.text,
        ..look
    };
    let resting = kudelma_ui::StateLook {
        shadow: None,
        relief: kudelma_ui::paint::Relief::FLAT,
        background: None,
        text: None,
        quiet: None,
    };
    let hovered = lit(button.normal);
    let normal = if item.highlighted { hovered } else { resting };
    // At least one menu row high, so rows with a key or a mark beside the
    // label line up with those without (visual-system.md, Overlays).
    let row = Element::column(lines)
        .padding(style::MENU_ROW_PADDING)
        .width(Length::FILL)
        .min_height(panel.row_height)
        .align_y(Align::Center)
        .radius(style::MENU_ITEM_RADIUS)
        .looks(kudelma_ui::Looks {
            normal,
            hovered,
            pressed: lit(button.pressed),
            off: style::Role::Plain.looks().off,
        })
        .key(key);
    // A turned-off item stays a stop, as the APG keeps a disabled menu
    // item focusable (section 6, rule 2).
    let row = if item.off {
        row.focusable_while_off()
    } else {
        row.focusable()
    };
    let row = row.access(access);
    // The full path of a recent patch shows on hover too.
    let row = match &item.description {
        Some(words) if item.folder => row.hover_text(words.clone()),
        _ => row,
    };
    if item.reports { row.reports_hover() } else { row }
}

#[cfg(test)]
mod tests;
