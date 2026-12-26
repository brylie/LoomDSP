//! The module browser: search the registry and add a module where the user
//! opened the browser. Spec: `docs/design/module-browser.md`. It also lists
//! an empty slot for each role a part fills (`docs/design/sub-patches.md`,
//! Empty slots), and the sub-patches in the library folder, inserted as a
//! copy, or linked from the item's menu (Library).

use kudelma_canvas::BrowserPlacement;
pub(crate) use kudelma_canvas::snap;
use kudelma_core::{ModuleDescriptor, RoleDescriptor};
use kudelma_ui::Effects;
use kudelma_ui_core::{Point, Rect, UiId};
use serde::Serialize;
use std::cmp::Reverse;
use std::path::{Path, PathBuf};

mod panel;
mod placement;

/// Empty search results and how to recover.
const NO_MATCHES: &str = "No modules match. Clear the search to see every module.";

/// Width of the browser panel.
pub const WIDTH: f32 = crate::style::PANELS.browser_width;
/// Height of one result row. Fixed, so the list can scroll to a row.
const ROW_HEIGHT: f32 = crate::style::PANELS.browser_row;
/// Height of a heading line over a group of rows (module-browser.md,
/// Headings).
const HEADING_HEIGHT: f32 = crate::style::PANELS.browser_heading;
/// Rows shown before the list scrolls.
const ROWS: usize = 10;
/// Height of the area for the highlighted module's description.
const DESCRIPTION_HEIGHT: f32 = crate::style::PANELS.browser_description;
/// Height of the description inside that area: what the ID line under it
/// and the space between leave. The description clips to it, so the ID
/// always shows, whatever font wraps the description.
const ABOUT_TEXT_HEIGHT: f32 = DESCRIPTION_HEIGHT
    - crate::style::SMALL_TEXT.size * crate::style::SMALL_TEXT.line_height
    - crate::style::SPACE_TIGHT;
/// The room inside the panel, around its parts.
const PADDING: f32 = crate::style::SPACE_ROW;
/// The room between the panel's parts.
const SPACING: f32 = crate::style::SPACE_GAP;
/// Height of the search field.
const INPUT_HEIGHT: f32 = crate::style::PANELS.browser_input;
/// Height of the whole panel, for keeping it inside the canvas: the
/// padding above and below, the field, the list, and the description, with
/// the spacing between the three.
pub const HEIGHT: f32 = PADDING + INPUT_HEIGHT + SPACING + LIST_HEIGHT + SPACING + DESCRIPTION_HEIGHT + PADDING;
const LIST_HEIGHT: f32 = ROWS as f32 * ROW_HEIGHT;

/// The mark a library item's row shows in place of a module's family.
pub(crate) const LIBRARY_MARK: &str = "Sub-patch";
/// The mark a saved group's row shows (sub-patches.md, Saved groups).
pub(crate) const GROUP_MARK: &str = "Group";
/// The mark a built-in abstraction's row shows in place of a module's
/// family.
pub(crate) const BUILTIN_MARK: &str = "Built in";
/// The mark a slot row shows in place of a module's family.
pub(crate) const SLOT_MARK: &str = "Slot";
/// The heading over the slot rows (module-browser.md, Headings).
pub(crate) const SLOTS_HEADING: &str = "Slots";
/// The heading over the library's rows.
pub(crate) const LIBRARY_HEADING: &str = "Your library";
/// The one item on a library item's menu.
pub(crate) const INSERT_LINKED: &str = "Insert linked";

/// What the browser asks of the app.
#[derive(Debug, Clone)]
pub enum Message {
    /// The query changed.
    Query(String),
    /// The pointer moved over a row.
    Hover(usize),
    /// A row was clicked.
    Pick(usize),
    /// A row was right-clicked, or a screen reader asked for its menu
    /// (`by_key`): a library item opens its menu. Opened by a screen reader,
    /// the menu's first item is highlighted, as a menu opened by a key is.
    Menu { row: usize, by_key: bool },
    /// Insert linked, from a library item's menu.
    InsertLinked(usize),
    /// The library folder was read.
    Library(Vec<LibraryItem>),
    /// Enter in the search field.
    Submit,
    /// A press outside a library row's open menu closes only the menu.
    CloseMenu,
    /// A key the browser handles itself: Up, Down, Page Up, Page Down, or
    /// Escape.
    Key(Nav),
    /// A click outside the browser.
    Close,
}

/// Keys that move the highlight, open a library row's menu, or close the
/// browser.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Nav {
    Up,
    Down,
    PageUp,
    PageDown,
    Escape,
    /// The menu key, or Shift+F10: opens the highlighted library row's
    /// menu on its first item, as a menu over the canvas opens from the
    /// keyboard (ui-layer.md, section 6, rule 8). On any other row it does
    /// nothing.
    Menu,
}

/// A patch file in the library folder, as the list shows it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LibraryItem {
    /// The file.
    pub path: PathBuf,
    /// Its path relative to the library folder, with `/` between its
    /// parts: what a linked definition's `library` field writes.
    pub library: String,
    /// The name shown: the patch's name, or its file name when it has none
    /// or does not read.
    pub name: String,
    /// The roles the file declares, as role kinds, so a slot's Swap list
    /// can offer it (sub-patches.md, Slots).
    pub roles: Vec<String>,
    /// True for a saved group, which goes in as loose modules, always as a
    /// copy (sub-patches.md, Saved groups).
    pub group: bool,
}

impl LibraryItem {
    /// The mark its row shows: `Group` for a saved group, else `Sub-patch`.
    pub(crate) fn mark(&self) -> &'static str {
        if self.group { GROUP_MARK } else { LIBRARY_MARK }
    }
}

/// What the app should do after a browser message.
#[derive(Debug)]
pub enum Outcome {
    /// Keep the browser open.
    Stay,
    /// Close it and add nothing.
    Close,
    /// Close it and add this module with this placement.
    Add(&'static ModuleDescriptor, BrowserPlacement),
    /// Close it and add an empty slot for this role with this placement.
    AddSlot(&'static RoleDescriptor, BrowserPlacement),
    /// Close it and insert this built-in abstraction as a copy.
    InsertBuiltin(&'static crate::builtin::Builtin, BrowserPlacement),
    /// Close it and insert this library item as a sub-patch, as a copy or linked.
    Insert {
        item: LibraryItem,
        linked: bool,
        placement: BrowserPlacement,
    },
}

/// One row of the list.
#[derive(Debug, Clone, Copy)]
enum Entry {
    /// A built-in abstraction, by its index in the browser's built-ins.
    Builtin(usize),
    Module(&'static ModuleDescriptor),
    /// An empty slot for a role.
    Role(&'static RoleDescriptor),
    /// A library item, by its index in the browser's list.
    Library(usize),
}

/// What the browser shows, as plain data (ADR-0021). The browser owns it and
/// keeps it up to date in [`Browser::update`], so its view, the
/// accessibility tree, and the UI snapshot read the same thing, and it
/// changes only when what is shown does.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Model {
    /// The search text.
    pub query: String,
    /// Every result, best first: the modules, then the library items.
    pub rows: Vec<BrowserRow>,
    /// The highlighted row, or `None` while no row matches.
    pub highlight: Option<usize>,
    /// What the area under the list says about the highlighted row.
    pub about: Option<About>,
    /// The row whose menu is open, if one is.
    pub menu: Option<usize>,
    /// The item of that menu the keys are on, if a key or a screen reader
    /// has moved there.
    pub menu_highlight: Option<usize>,
    /// The line shown in place of the list while no row matches.
    pub empty: Option<&'static str>,
    /// The headings over the groups of rows, in order, while the search
    /// is empty; none while a query is typed (module-browser.md,
    /// Headings). A heading is a label, never a row.
    pub headings: Vec<Heading>,
}

/// A heading over a group of rows.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Heading {
    /// Its words: `Built in`, a family's label, `Slots`, or `Your library`.
    pub text: &'static str,
    /// The row it stands over, the first of its group.
    pub row: usize,
}

/// One row of the list, as it is shown.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct BrowserRow {
    /// Its UI ID: `browser/list/module/<type id>`, `browser/list/library/<path>`,
    /// and so on by kind. While the search is empty, a module's is
    /// `browser/list/<family icon name>/<type id>`, in its family's group.
    #[serde(serialize_with = "crate::snapshot::display")]
    pub id: UiId,
    /// The module's or the sub-patch's name.
    pub name: String,
    /// The words beside its icon: the family's label, "Sub-patch", "Built
    /// in", or "Slot". Empty where the heading over it says the same, so a
    /// module under its family's heading shows no family word.
    pub mark: &'static str,
    /// The heading over it, while the search is empty: it names the row's
    /// group to a screen reader too. None while a query is typed.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub group: Option<&'static str>,
    /// The icon before its name (`icons.<name>`): its family's, or the
    /// sub-patch's for a library item or a built-in sub-patch. None for a
    /// slot, which has no family (visual-system.md, Family icons).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub icon: Option<&'static str>,
    /// True for a library item, which has a menu.
    pub library: bool,
    /// What a screen reader says about the row, whichever row the keys are
    /// on: a module's one-sentence description, or a library item's path.
    pub description: String,
    /// The UI ID as text, which names the row's container in the window:
    /// worked out once with the row, not on every frame.
    #[serde(skip)]
    pub key: String,
}

/// What the area under the list says about the highlighted row: a module's
/// description and type ID, or a library item's sentence and path.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct About {
    /// The sentence.
    pub text: String,
    /// The line under it, quieter.
    pub detail: String,
}

/// The items of a library row's menu, in order. Only one for now.
pub(crate) const MENU_ITEMS: [&str; 1] = [INSERT_LINKED];

/// The UI ID of the browser.
pub(crate) fn browser_id() -> UiId {
    UiId::panel("browser")
}

/// The UI ID of a row, inside the list and the group of its kind: a module
/// by its type ID, a slot by its role's ID, a library item by its path in
/// the library folder, each one key (ui-layer.md, section 4). While the
/// list is `grouped` under headings, a module is in its family's group,
/// which a screen reader finds by the heading's name.
///
/// A UI ID names one element, so a kind that stands in two places of the
/// list has a second group: `module-mentions` and `builtin-mentions` for
/// the rows that match only by their description or search words, and
/// `library-exact` for an item whose whole name is the query. The group
/// comes from the row and the query alone, so a row keeps its ID, and the
/// highlight, when the library loads.
fn row_id(entry: Entry, builtins: &[crate::builtin::Builtin], library: &[LibraryItem], query: &str) -> UiId {
    let list = list_id();
    match entry {
        Entry::Builtin(i) if is_named(builtin_score(&builtins[i], query)) => {
            list.with("builtin").with(builtins[i].stem)
        }
        Entry::Builtin(i) => list.with("builtin-mentions").with(builtins[i].stem),
        Entry::Module(d) if grouped(query) => list.with(family_key(d.family)).with(d.id),
        Entry::Module(d) if is_named(module_score(d, query)) => list.with("module").with(d.id),
        Entry::Module(d) => list.with("module-mentions").with(d.id),
        Entry::Role(r) => list.with("role").with(r.id),
        Entry::Library(i) if is_exact(&library[i], query) => {
            list.with("library-exact").with(library[i].library.as_str())
        }
        Entry::Library(i) => list.with("library").with(library[i].library.as_str()),
    }
}

/// The key of a family's group in the list: the family's own name in a
/// patch's words, the same as its icon's (`sources`).
fn family_key(family: kudelma_core::Family) -> &'static str {
    family.icon()
}

/// The UI ID of a library row's menu, under its row.
pub(crate) fn menu_id(row: &UiId) -> UiId {
    row.clone().with("menu")
}

/// The UI ID of the menu's Insert linked item.
pub(crate) fn insert_linked_id(row: &UiId) -> UiId {
    menu_id(row).with("insert-linked")
}

/// An open browser.
pub struct Browser {
    modules: Vec<&'static ModuleDescriptor>,
    /// Every registered role, for the slot rows.
    roles: Vec<&'static RoleDescriptor>,
    /// The built-in abstractions, listed first, with their descriptions.
    builtins: &'static [crate::builtin::Builtin],
    /// The library folder's sub-patches, once read.
    library: Vec<LibraryItem>,
    /// What each row of the model is, by the same index.
    results: Vec<Entry>,
    /// What is shown.
    model: Model,
    /// Placement captured at open. A point chosen by the pointer is snapped to the grid.
    placement: BrowserPlacement,
    /// The panel's top-left corner, in window coordinates.
    at: Point,
}

impl Browser {
    /// Opens a browser over `modules` with the placement the canvas supplied. The panel opens at
    /// `at`, moved as needed to stay inside `area` (window coordinates).
    /// The library's items come with [`Message::Library`].
    pub fn open(
        modules: Vec<&'static ModuleDescriptor>,
        placement: impl Into<BrowserPlacement>,
        at: Point,
        area: Rect,
    ) -> Self {
        let mut browser = Self {
            modules,
            roles: Vec::new(),
            builtins: &[],
            library: Vec::new(),
            results: Vec::new(),
            model: Model {
                query: String::new(),
                rows: Vec::new(),
                highlight: None,
                about: None,
                menu: None,
                menu_highlight: None,
                empty: None,
                headings: Vec::new(),
            },
            placement: match placement.into() {
                BrowserPlacement::Pointer(point) => BrowserPlacement::Pointer(snap(point)),
                toolbar => toolbar,
            },
            at: inside(at, area),
        };
        browser.search();
        browser.set_highlight(0);
        browser
    }

    /// Lists `builtins` first (sub-patches.md, Built-in abstractions).
    pub fn with_builtins(mut self, builtins: &'static [crate::builtin::Builtin]) -> Self {
        self.builtins = builtins;
        self.search();
        self.set_highlight(0);
        self
    }

    /// Lists an empty slot for each of `roles` that a module or a library
    /// item fills (sub-patches.md, Empty slots).
    pub fn with_roles(mut self, roles: Vec<&'static RoleDescriptor>) -> Self {
        self.roles = roles;
        self.search();
        self.set_highlight(0);
        self
    }

    /// What the browser shows.
    pub fn model(&self) -> &Model {
        &self.model
    }

    /// The highlighted row's index, 0 while no row matches.
    fn highlight(&self) -> usize {
        self.model.highlight.unwrap_or(0)
    }

    /// Highlights `row`, within the list, and says what it is under it.
    fn set_highlight(&mut self, row: usize) {
        self.model.highlight = (!self.results.is_empty()).then(|| row.min(self.results.len() - 1));
        self.model.about = self
            .model
            .highlight
            .map(|at| about(self.results[at], self.builtins, &self.library));
    }

    /// Opens the menu of `row`, or closes it with `None`.
    fn set_menu(&mut self, row: Option<usize>, highlight: Option<usize>) {
        self.model.menu = row;
        self.model.menu_highlight = row.and(highlight);
    }

    /// Handles a message, and returns what the app should do and the effect
    /// that keeps the highlighted row in view.
    pub fn update(&mut self, message: Message) -> (Outcome, Effects<crate::Message>) {
        // Typing and keys may move the highlight out of view. A pointer is
        // already on a visible row, and must not fight the scroll wheel. A
        // row's menu opened by a screen reader may be on a row out of view:
        // it is shown first, so the menu has a row to hang under, which
        // would otherwise close it at once (ui-layer.md, section 5,
        // rule 13).
        let follow = matches!(
            message,
            Message::Query(_) | Message::Key(_) | Message::Menu { by_key: true, .. }
        );
        let outcome = match message {
            Message::Query(query) => {
                self.model.query = query;
                self.search();
                self.set_highlight(0);
                self.set_menu(None, None);
                Outcome::Stay
            }
            Message::Library(items) => {
                // The highlight stays on the same row, by its UI ID: a slot
                // row a library item fills can appear above it.
                let kept = self
                    .model
                    .highlight
                    .and_then(|at| self.model.rows.get(at))
                    .map(|r| r.id.clone());
                self.library = items;
                self.search();
                let at = kept
                    .and_then(|id| self.model.rows.iter().position(|r| r.id == id))
                    .unwrap_or(self.highlight());
                self.set_highlight(at);
                Outcome::Stay
            }
            Message::Hover(row) => {
                if row < self.results.len() && self.model.highlight != Some(row) {
                    self.set_highlight(row);
                }
                Outcome::Stay
            }
            Message::Pick(row) => {
                self.set_highlight(row);
                self.add(false)
            }
            Message::Menu { row, by_key } => {
                if self.has_menu(row) {
                    self.set_highlight(row);
                    self.set_menu(Some(row), by_key.then_some(0));
                }
                Outcome::Stay
            }
            Message::InsertLinked(row) => {
                self.set_highlight(row);
                self.set_menu(None, None);
                self.add(true)
            }
            // While a library item's menu is open, Enter picks the item the
            // keys are on, as in every menu (module-browser.md), and does
            // nothing before a key has moved there.
            Message::Submit => match (self.model.menu, self.model.menu_highlight) {
                (Some(row), Some(_)) => {
                    self.set_highlight(row);
                    self.set_menu(None, None);
                    self.add(true)
                }
                (Some(_), None) => Outcome::Stay,
                (None, _) => self.add(false),
            },
            Message::CloseMenu => {
                self.set_menu(None, None);
                Outcome::Stay
            }
            // The menu key opens the highlighted row's menu, as a screen
            // reader's ShowContextMenu does, so the keyboard reaches Insert
            // linked too.
            Message::Key(Nav::Menu) => {
                if let Some(row) = self.model.highlight
                    && self.has_menu(row)
                {
                    self.set_menu(Some(row), Some(0));
                }
                Outcome::Stay
            }
            // Escape closes a menu first, then the browser.
            Message::Key(Nav::Escape) if self.model.menu.is_some() => {
                self.set_menu(None, None);
                Outcome::Stay
            }
            Message::Key(Nav::Escape) | Message::Close => Outcome::Close,
            // Up and Down move in an open menu, as in every menu.
            Message::Key(nav @ (Nav::Up | Nav::Down)) if self.model.menu.is_some() => {
                let last = MENU_ITEMS.len() - 1;
                let at = match (self.model.menu_highlight, nav) {
                    (None, Nav::Down) => 0,
                    (None, _) => last,
                    (Some(at), Nav::Down) => {
                        if at >= last {
                            0
                        } else {
                            at + 1
                        }
                    }
                    (Some(at), _) => {
                        if at == 0 {
                            last
                        } else {
                            at - 1
                        }
                    }
                };
                self.model.menu_highlight = Some(at);
                Outcome::Stay
            }
            Message::Key(nav) => {
                self.step(nav);
                self.set_menu(None, None);
                Outcome::Stay
            }
        };
        let effects = if follow { self.reveal() } else { Effects::none() };
        (outcome, effects)
    }

    /// The modules the list shows, best first, with the library items
    /// left out.
    #[cfg(test)]
    pub fn results(&self) -> Vec<&'static ModuleDescriptor> {
        self.results
            .iter()
            .filter_map(|entry| match entry {
                Entry::Module(descriptor) => Some(*descriptor),
                Entry::Builtin(_) | Entry::Role(_) | Entry::Library(_) => None,
            })
            .collect()
    }

    /// The slot rows the list shows, each with its row and role.
    #[cfg(test)]
    pub fn slot_rows(&self) -> Vec<(usize, &'static RoleDescriptor)> {
        self.results
            .iter()
            .enumerate()
            .filter_map(|(row, entry)| match entry {
                Entry::Role(role) => Some((row, *role)),
                Entry::Builtin(_) | Entry::Module(_) | Entry::Library(_) => None,
            })
            .collect()
    }

    /// The library items the list shows, each with its row.
    #[cfg(test)]
    pub fn library_rows(&self) -> Vec<(usize, &LibraryItem)> {
        self.results
            .iter()
            .enumerate()
            .filter_map(|(row, entry)| match entry {
                Entry::Library(i) => self.library.get(*i).map(|item| (row, item)),
                Entry::Builtin(_) | Entry::Module(_) | Entry::Role(_) => None,
            })
            .collect()
    }

    /// The highlighted module, if the highlight is on one.
    pub fn highlighted(&self) -> Option<&'static ModuleDescriptor> {
        match self.model.highlight.and_then(|at| self.results.get(at)) {
            Some(Entry::Module(descriptor)) => Some(descriptor),
            _ => None,
        }
    }

    /// The highlighted library item, if the highlight is on one.
    fn highlighted_item(&self) -> Option<&LibraryItem> {
        match self.model.highlight.and_then(|at| self.results.get(at)) {
            Some(Entry::Library(i)) => self.library.get(*i),
            _ => None,
        }
    }

    /// Fills the list from the query: the modules, then the library items.
    /// The model's rows are built here, once per search, never per frame.
    fn search(&mut self) {
        self.results = results(
            &self.modules,
            &self.roles,
            self.builtins,
            &self.library,
            &self.model.query,
        );
        self.model.rows = rows(&self.results, self.builtins, &self.library, &self.model.query);
        self.model.headings = headings(&self.model.rows);
        self.model.empty = self.results.is_empty().then_some(NO_MATCHES);
        // The menu belongs to a row that may be gone.
        self.set_menu(None, None);
    }

    /// The model worked out from scratch from the browser's own state: its
    /// modules, its library, and the query, highlight, and menu the user
    /// chose. A test compares it with the kept model after every message,
    /// so an update that forgets to change the model fails.
    #[cfg(test)]
    pub(crate) fn fresh_model(&self) -> Model {
        let results = results(
            &self.modules,
            &self.roles,
            self.builtins,
            &self.library,
            &self.model.query,
        );
        let highlight = self.model.highlight.filter(|&at| at < results.len());
        let rows = rows(&results, self.builtins, &self.library, &self.model.query);
        Model {
            query: self.model.query.clone(),
            headings: headings(&rows),
            rows,
            highlight,
            about: highlight.map(|at| about(results[at], self.builtins, &self.library)),
            menu: self.model.menu,
            menu_highlight: self.model.menu_highlight,
            empty: results.is_empty().then_some(NO_MATCHES),
        }
    }

    /// Whether the row at `row` has an item menu: a library sub-patch does,
    /// for Insert linked; a saved group does not (sub-patches.md, Saved groups).
    fn has_menu(&self, row: usize) -> bool {
        match self.results.get(row) {
            Some(Entry::Library(i)) => self.library.get(*i).is_some_and(|item| !item.group),
            _ => false,
        }
    }

    fn add(&self, linked: bool) -> Outcome {
        if let Some(descriptor) = self.highlighted() {
            return Outcome::Add(descriptor, self.placement);
        }
        match self.model.highlight.and_then(|at| self.results.get(at)) {
            Some(Entry::Role(role)) => return Outcome::AddSlot(role, self.placement),
            Some(Entry::Builtin(i)) => return Outcome::InsertBuiltin(&self.builtins[*i], self.placement),
            _ => {}
        }
        match self.highlighted_item() {
            Some(item) => Outcome::Insert {
                item: item.clone(),
                linked,
                placement: self.placement,
            },
            None => Outcome::Stay,
        }
    }

    /// Moves the highlight. It stops at the ends. It moves between rows
    /// only, so it never lands on a heading; a page is the list's visible
    /// height, and lands on the row nearest that far (module-browser.md,
    /// Headings).
    fn step(&mut self, nav: Nav) {
        let Some(last) = self.results.len().checked_sub(1) else {
            return;
        };
        let at = self.highlight();
        self.set_highlight(match nav {
            Nav::Up => at.saturating_sub(1),
            Nav::Down => (at + 1).min(last),
            Nav::PageUp => page(&self.model.headings, last, at, -LIST_HEIGHT),
            Nav::PageDown => page(&self.model.headings, last, at, LIST_HEIGHT),
            Nav::Escape | Nav::Menu => at,
        });
    }

    /// Scrolls the list just enough to show the highlighted row: the
    /// runtime's scroll container moves only as far as it must. On the
    /// first row of a group under a heading, the heading is shown first
    /// and then the row, so both show, from above or from below
    /// (module-browser.md, Headings).
    fn reveal(&self) -> Effects<crate::Message> {
        let at = self.highlight();
        let Some(row) = self.model.rows.get(at) else {
            return Effects::none();
        };
        let row_shown = Effects::scroll_into_view(row.id.clone());
        let first = self.model.headings.iter().any(|heading| heading.row == at);
        match row.id.keys() {
            [.., group, _] if first => Effects::scroll_into_view(heading_id(group.clone())).and(row_shown),
            _ => row_shown,
        }
    }
}

/// Whether the list shows headings: only while the search is empty
/// (module-browser.md, Headings).
fn grouped(query: &str) -> bool {
    query.trim().is_empty()
}

/// The headings over `rows`: one where a row's group differs from the row
/// above it's.
fn headings(rows: &[BrowserRow]) -> Vec<Heading> {
    let mut headings = Vec::new();
    let mut above = None;
    for (row, shown) in rows.iter().enumerate() {
        if let Some(text) = shown.group
            && above != Some(text)
        {
            headings.push(Heading { text, row });
        }
        above = shown.group;
    }
    headings
}

/// How far down the list the top of `row` is, with the headings above it.
/// Each row and each heading line takes its height and the spacing under
/// it, as the list lays them out.
fn top_of(headings: &[Heading], row: usize) -> f32 {
    let step = crate::style::SPACE_SMALL;
    let above = headings.iter().filter(|heading| heading.row <= row).count();
    row as f32 * (ROW_HEIGHT + step) + above as f32 * (HEADING_HEIGHT + step)
}

/// The row a page `by` (negative for up) from `at` lands on: the row whose
/// top is nearest that far, at least one row away while there is one.
fn page(headings: &[Heading], last: usize, at: usize, by: f32) -> usize {
    let goal = top_of(headings, at) + by;
    let candidates: Vec<usize> = if by > 0.0 {
        (at + 1..=last).collect()
    } else {
        (0..at).collect()
    };
    candidates
        .into_iter()
        .min_by(|&a, &b| {
            let far = |row| (top_of(headings, row) - goal).abs();
            far(a).total_cmp(&far(b))
        })
        .unwrap_or(at)
}

/// The browser's message for an edit of its search field, which the
/// runtime holds (`runtime_fields.rs`): the new query. Enter never reaches
/// the field, since the browser takes it first (`panel.rs`), and the focus
/// leaving it means nothing to the browser.
pub(crate) fn field_message(event: &kudelma_ui::FieldEvent) -> Option<crate::Message> {
    match event {
        kudelma_ui::FieldEvent::Edited(query) => Some(crate::Message::Browser(Message::Query(query.clone()))),
        _ => None,
    }
}

/// The UI ID of the browser's search field.
pub(crate) fn search_id() -> UiId {
    browser_id().with("search")
}

/// The UI ID of the heading line over the group keyed `group`. No row
/// has the key `heading`: rows are keyed by type IDs, role IDs, file
/// stems, and library paths, which all differ from it.
pub(crate) fn heading_id(group: kudelma_ui_core::IdKey) -> UiId {
    list_id().with(group).with(HEADING_KEY)
}

/// The key of a heading line inside its group.
pub(crate) const HEADING_KEY: &str = "heading";

/// The UI ID of the browser's list.
pub(crate) fn list_id() -> UiId {
    browser_id().with("list")
}

/// What the list shows for `query`: the modules, then the library items. A
/// module held back is not offered, and neither is a slot whose only part
/// it is (module-browser.md, Modules held back).
fn results(
    modules: &[&'static ModuleDescriptor],
    roles: &[&'static RoleDescriptor],
    builtins: &[crate::builtin::Builtin],
    library: &[LibraryItem],
    query: &str,
) -> Vec<Entry> {
    let modules: Vec<_> = modules.iter().copied().filter(|d| !d.is_held_back()).collect();
    let slots = slot_roles(&modules, roles, library);
    let found = search_builtins(builtins, query);
    let (built_in, mentioned_built_in): (Vec<_>, Vec<_>) = found
        .into_iter()
        .partition(|&i| is_named(builtin_score(&builtins[i], query)));
    let (named, mentioned): (Vec<_>, Vec<_>) = search(&modules, query)
        .into_iter()
        .partition(|d| is_named(module_score(d, query)));
    let (exact, others): (Vec<_>, Vec<_>) = search_library(library, query)
        .into_iter()
        .partition(|&i| is_exact(&library[i], query));
    built_in
        .into_iter()
        .map(Entry::Builtin)
        .chain(named.into_iter().map(Entry::Module))
        .chain(exact.into_iter().map(Entry::Library))
        .chain(mentioned.into_iter().map(Entry::Module))
        .chain(search_roles(&slots, query).into_iter().map(Entry::Role))
        .chain(others.into_iter().map(Entry::Library))
        .chain(mentioned_built_in.into_iter().map(Entry::Builtin))
        .collect()
}

/// The built-in abstractions that match a query, as indices into `all`,
/// best first (module-browser.md, Groups).
fn search_builtins(all: &[crate::builtin::Builtin], query: &str) -> Vec<usize> {
    let mut found: Vec<(Reverse<u8>, usize)> = all
        .iter()
        .enumerate()
        .filter_map(|(i, b)| Some((Reverse(builtin_score(b, query)?), i)))
        .collect();
    found.sort();
    found.into_iter().map(|(_, i)| i).collect()
}

/// How well a built-in fits a query ([`score`]). Its fields are its name,
/// `sub-patch`, and the mark `Built in`.
fn builtin_score(builtin: &crate::builtin::Builtin, query: &str) -> Option<u8> {
    let fields = format!("{} sub-patch {BUILTIN_MARK}", builtin.name);
    score(builtin.name, &fields, builtin.description(), builtin.words, query)
}

/// How well a module fits a query ([`score`]). Its fields are its name, ID,
/// category, and family.
fn module_score(d: &ModuleDescriptor, query: &str) -> Option<u8> {
    let fields = format!("{} {} {} {}", d.name, d.id, d.category, d.family.label());
    score(
        d.name,
        &fields,
        d.description,
        kudelma_modules::search_words(d.id),
        query,
    )
}

/// Whether a [`score`] is a match in the identifying fields alone.
fn is_named(score: Option<u8>) -> bool {
    score.is_some_and(|score| score >= NAMED)
}

/// Whether the query is the item's whole name, ignoring case. Such an item
/// comes before the modules that match only by a mention, so a player who
/// types the full name of a patch and presses Enter gets that patch.
fn is_exact(item: &LibraryItem, query: &str) -> bool {
    item.name.trim().to_lowercase() == query.trim().to_lowercase()
}

/// The roles an empty slot can be added for: each of `roles` that a module
/// in `modules` declares, or that a library item's file declares, once
/// each, by name. A library item's role kind resolves as a file's does: an
/// unknown role, or a version newer than the registry's, adds no row
/// (sub-patches.md, Empty slots).
fn slot_roles(
    modules: &[&'static ModuleDescriptor],
    roles: &[&'static RoleDescriptor],
    library: &[LibraryItem],
) -> Vec<&'static RoleDescriptor> {
    let filled_by_library = |role: &RoleDescriptor| {
        library
            .iter()
            .filter(|item| !item.group)
            .flat_map(|item| &item.roles)
            .any(|kind| {
                let Some((id, version)) = kind.split_once('@') else {
                    return false;
                };
                id == role.id && version.parse::<u32>().is_ok_and(|v| v <= role.version)
            })
    };
    let mut found: Vec<&'static RoleDescriptor> = roles
        .iter()
        .copied()
        .filter(|role| modules.iter().any(|d| d.fills(role.id).is_some()) || filled_by_library(role))
        .collect();
    found.sort_by_key(|role| (role.name, role.id));
    found.dedup_by_key(|role| role.id);
    found
}

/// The slot rows that match a query, best first: every word of the query
/// is in the row's text (`Filter slot`), the mark `Slot`, or the role's
/// kind, ignoring case, ranked by the row's text as modules are.
fn search_roles(roles: &[&'static RoleDescriptor], query: &str) -> Vec<&'static RoleDescriptor> {
    let query = query.trim().to_lowercase();
    let words: Vec<&str> = query.split_whitespace().collect();
    let mut found: Vec<&'static RoleDescriptor> = roles
        .iter()
        .copied()
        .filter(|role| {
            let text = format!("{} slot {} {SLOT_MARK}", role.name, role.kind()).to_lowercase();
            words.iter().all(|w| text.contains(w))
        })
        .collect();
    if !query.is_empty() {
        found.sort_by_key(|role| Reverse(rank(&format!("{} slot", role.name), &query)));
    }
    found
}

/// The rows the model shows for `results`, each with its UI ID, made
/// unique, its text worked out once, and its description. While the list is
/// [`grouped`] under headings, each row names its heading and leaves out the
/// mark its heading says (module-browser.md, Headings).
fn rows(
    results: &[Entry],
    builtins: &[crate::builtin::Builtin],
    library: &[LibraryItem],
    query: &str,
) -> Vec<BrowserRow> {
    let grouped = grouped(query);
    let mut ids = crate::ui_ids::UniqueIds::default();
    results
        .iter()
        .map(|&entry| {
            let id = ids.take(row_id(entry, builtins, library, query));
            let key = id.to_string();
            let mut row = row(entry, id, key, builtins, library);
            if grouped {
                let heading = match entry {
                    Entry::Builtin(_) => BUILTIN_MARK,
                    Entry::Module(d) => d.family.label(),
                    Entry::Role(_) => SLOTS_HEADING,
                    Entry::Library(_) => LIBRARY_HEADING,
                };
                row.group = Some(heading);
                // A library row keeps `Sub-patch` or `Group`, which differ
                // from row to row; the others' marks are the heading's.
                if !matches!(entry, Entry::Library(_)) {
                    row.mark = "";
                }
            }
            row
        })
        .collect()
}

/// One row as a search shows it, with its mark.
fn row(
    entry: Entry,
    id: UiId,
    key: String,
    builtins: &[crate::builtin::Builtin],
    library: &[LibraryItem],
) -> BrowserRow {
    match entry {
        Entry::Builtin(i) => BrowserRow {
            id,
            key,
            name: builtins[i].name.to_string(),
            mark: BUILTIN_MARK,
            icon: Some(crate::scene::SUB_PATCH_ICON),
            library: false,
            group: None,
            description: builtins[i].description().to_string(),
        },
        Entry::Module(d) => BrowserRow {
            id,
            key,
            name: d.name.to_string(),
            mark: d.family.label(),
            icon: Some(d.family.icon()),
            library: false,
            group: None,
            description: d.description.to_string(),
        },
        Entry::Role(r) => BrowserRow {
            id,
            key,
            name: format!("{} slot", r.name),
            mark: SLOT_MARK,
            icon: None,
            library: false,
            group: None,
            description: r.description.to_string(),
        },
        // A group has no Insert linked, so no menu, and not the
        // sub-patch's icon, whose word a screen reader reads
        // (sub-patches.md, Saved groups).
        Entry::Library(i) if library[i].group => BrowserRow {
            id,
            key,
            name: library[i].name.clone(),
            mark: GROUP_MARK,
            icon: None,
            library: false,
            group: None,
            description: format!("Modules to add, from {}", library[i].library),
        },
        Entry::Library(i) => BrowserRow {
            id,
            key,
            name: library[i].name.clone(),
            mark: LIBRARY_MARK,
            icon: Some(crate::scene::SUB_PATCH_ICON),
            library: true,
            group: None,
            description: library[i].library.clone(),
        },
    }
}

/// What the area under the list says about `entry`.
fn about(entry: Entry, builtins: &[crate::builtin::Builtin], library: &[LibraryItem]) -> About {
    match entry {
        Entry::Builtin(i) => About {
            text: builtins[i].description().to_string(),
            detail: "Built in, inserted as a copy".to_string(),
        },
        Entry::Module(d) => About {
            text: d.description.to_string(),
            detail: d.id.to_string(),
        },
        Entry::Role(r) => About {
            text: format!(
                "{} Add an empty slot, then swap a part in from its menu or the inspector.{}",
                r.description,
                if r.thru {
                    " While empty, it passes its input through."
                } else {
                    ""
                }
            ),
            detail: r.kind(),
        },
        Entry::Library(i) if library[i].group => About {
            text: "A group from your library: adds its modules, with the cables and settings they were saved with."
                .to_string(),
            detail: library[i].library.clone(),
        },
        Entry::Library(i) => About {
            text: "A sub-patch from your library, inserted as a copy. Right-click it to insert it linked.".to_string(),
            detail: library[i].library.clone(),
        },
    }
}

/// The modules that match a query, best first.
///
/// Match every query word against the descriptor's text and the module's
/// hidden search words, ranked by [`score`].
pub fn search(modules: &[&'static ModuleDescriptor], query: &str) -> Vec<&'static ModuleDescriptor> {
    let mut found: Vec<_> = modules
        .iter()
        .filter_map(|&d| Some((Reverse(module_score(d, query)?), d)))
        .collect();
    found.sort_by_key(|(rank, d)| (*rank, d.family, d.name, d.id));
    found.into_iter().map(|(_, d)| d).collect()
}

/// The library items that match a query, as indices into `items`, best
/// first: every word of the query is in the name, the library path, or
/// the mark (`Sub-patch` or `Group`), ignoring case, ranked as modules are. Ties keep
/// the folder's order, by path.
pub fn search_library(items: &[LibraryItem], query: &str) -> Vec<usize> {
    let query = query.trim().to_lowercase();
    let words: Vec<&str> = query.split_whitespace().collect();
    let mut found: Vec<usize> = items
        .iter()
        .enumerate()
        .filter(|(_, item)| {
            let text = format!("{} {} {}", item.name, item.library, item.mark()).to_lowercase();
            words.iter().all(|w| text.contains(w))
        })
        .map(|(i, _)| i)
        .collect();
    found.sort_by_key(|&i| (items[i].library.clone(), i));
    if !query.is_empty() {
        found.sort_by_key(|&i| Reverse(rank(&items[i].name, &query)));
    }
    found
}

/// The lowest [`score`] of a match in the identifying fields alone.
const NAMED: u8 = 4;

/// How well a row fits a query, ignoring case, best first, or None when
/// a word of the query is nowhere in it (module-browser.md, Searching):
/// [`NAMED`] or more when the short identifying `fields` hold every word,
/// by [`rank`]; 3 when a search word says the query as whole words, since
/// it was chosen for the module and a description may only mention it; 2
/// when the description says it as whole words; 1 when the fields and the
/// description hold every word; 0 when that also takes the search words.
fn score(name: &str, fields: &str, description: &str, search_words: &[&str], query: &str) -> Option<u8> {
    let query = query.trim().to_lowercase();
    let query = query.as_str();
    let holds = |text: &str| query.split_whitespace().all(|word| text.contains(word));
    let mut text = fields.to_lowercase();
    if holds(&text) {
        return Some(NAMED + rank(name, query));
    }
    let description = description.to_lowercase();
    if search_words
        .iter()
        .any(|word| whole_words(&word.to_lowercase(), query).is_some())
    {
        return Some(3);
    }
    if whole_words(&description, query).is_some() {
        return Some(2);
    }
    text.push(' ');
    text.push_str(&description);
    if holds(&text) {
        return Some(1);
    }
    for word in search_words {
        text.push(' ');
        text.push_str(&word.to_lowercase());
    }
    holds(&text).then_some(0)
}

/// Where `query` stands in `text` as whole words, if it does. Both are
/// lowercase, and the query is not empty.
fn whole_words(text: &str, query: &str) -> Option<usize> {
    let boundary = |c: Option<char>| c.is_none_or(|c| !c.is_alphanumeric());
    text.match_indices(query)
        .map(|(at, _)| at)
        .find(|&at| boundary(text[..at].chars().next_back()) && boundary(text[at + query.len()..].chars().next()))
}

/// How well a name fits the query, best first: 4 if the name begins with
/// the query as whole words ("phase" in "Phase" or "Phase Mirror"), 3 if
/// the query is whole words later in the name, 2 if the name only starts
/// with it ("phase" in "Phaser"), 1 if one of its words starts with it, 0
/// otherwise (module-browser.md).
fn rank(name: &str, query: &str) -> u8 {
    let name = name.to_lowercase();
    if query.is_empty() {
        return 0;
    }
    match whole_words(&name, query) {
        Some(0) => 4,
        Some(_) => 3,
        None if name.starts_with(query) => 2,
        None if name.split(|c: char| !c.is_alphanumeric()).any(|w| w.starts_with(query)) => 1,
        None => 0,
    }
}

/// The library folder's patch files as items, by path. A file that does
/// not read is listed by its file name: inserting it says why.
pub fn library_items(folder: &Path) -> Vec<LibraryItem> {
    let library = crate::patch_file::FolderLibrary {
        root: folder.to_path_buf(),
    };
    let stop = std::sync::atomic::AtomicBool::new(false);
    let mut items: Vec<LibraryItem> = crate::patches::patch_files(folder, &stop)
        .into_iter()
        .filter_map(|path| {
            let row = crate::patches::Row::read(&path);
            let (roles, group) = std::fs::read_to_string(&path)
                .ok()
                .and_then(|text| kudelma_patch::Patch::from_ron(&text).ok())
                .map(|patch| (patch.roles, patch.group))
                .unwrap_or_default();
            Some(LibraryItem {
                library: library.path_of(&path)?,
                name: row.name(),
                path,
                roles,
                group,
            })
        })
        .collect();
    items.sort_by(|a, b| a.library.cmp(&b.library));
    items
}

/// Reads the library folder for the list as background work, so the
/// window never waits for the disk; the items arrive as one
/// [`Message::Library`]. Under test the work runs inline (ui-layer.md,
/// section 2, rule 4).
pub fn read_library(folder: PathBuf) -> kudelma_ui::Effects<crate::Message> {
    kudelma_ui::Effects::work(move || crate::Message::Browser(Message::Library(library_items(&folder))))
}

/// Moves the panel's corner so the whole panel fits inside `area`, where it
/// can. A small area keeps the corner at its top-left.
fn inside(at: Point, area: Rect) -> Point {
    let x = at.x.min(area.x + area.width - WIDTH).max(area.x);
    let y = at.y.min(area.y + area.height - HEIGHT).max(area.y);
    Point::new(x, y)
}

pub(crate) mod access;

#[cfg(test)]
mod tests;
