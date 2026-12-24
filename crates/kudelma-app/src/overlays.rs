//! What is open over the canvas.
//!
//! One panel at a time, by construction: [`Overlay`] holds it. Three things can
//! open over a panel, each in its own slot, and the view draws them in this
//! order, so they stack only one way: the licence chooser, help over the dialogs
//! (F1 opens it from them, help-pages.md), and a question over everything
//! (files.md, Asking before losing work). Who has the input follows from the
//! same order ([`Overlays::owner`]).

pub(crate) mod access;

use crate::input_owner::InputOwner;
use crate::{browser, help, licence_chooser, patches, probe_menu, question, recent, settings};
use kudelma_ui_core::Point;

/// The one panel that can be open.
pub(crate) enum Overlay {
    /// The module browser.
    Browser(browser::Browser),
    /// Your patches.
    Patches(patches::PatchBrowser),
    /// The Preferences window.
    Preferences(Box<settings::Window>),
    /// A menu on the canvas.
    Menu(ContextMenu),
}

/// A menu on the canvas.
pub(crate) enum ContextMenu {
    /// A right-clicked tile, the widget of its panel the menu is for (a
    /// control or a display), and where the menu opens.
    Tile {
        module: u32,
        widget: Option<usize>,
        /// The step grid cell the menu is for, as (lane, step).
        cell: Option<(usize, usize)>,
        /// The curve point the menu is for, counted from 0.
        point: Option<usize>,
        at: Point,
    },
    /// The cable picker, before or after its first port is chosen.
    Cable {
        module: u32,
        start: Option<kudelma_canvas::PortRef>,
    },
    /// The menu on an output.
    Probe(probe_menu::ProbeMenu),
    /// The Panel pane's More, or the menu of one of its meters.
    Pane(crate::pane::menu::PaneMenu),
    /// A menu of the toolbar: File or View.
    Bar(crate::toolbar::BarMenu),
}

/// The open panel, and what can open over it.
#[derive(Default)]
pub(crate) struct Overlays {
    panel: Option<Overlay>,
    /// While a menu is open, the item its keys are on (`menus.rs`). A menu
    /// opens with none, and opening any panel clears it.
    menu_highlight: Option<usize>,
    /// File's Open recent submenu, while it is open beside File.
    submenu: Option<recent::Submenu>,
    /// Where the pointer is among File's items and the submenu's, and
    /// since when, for the submenu's delays. Opening any panel clears it.
    hover: Option<(recent::Hover, std::time::Instant)>,
    /// The licence chooser, while it is open.
    pub chooser: Option<licence_chooser::Chooser>,
    /// The text field that had the focus when the chooser opened, given
    /// back when it closes over the main view.
    pub chooser_focus: Option<kudelma_ui_core::UiId>,
    /// Open module help.
    pub help: Option<help::Help>,
    /// The text field whose focus help temporarily took.
    pub help_focus: Option<kudelma_ui_core::UiId>,
    /// The question over everything else, while one is open. While it is,
    /// most messages are dropped (`Message::allowed_during_question`).
    pub question: Option<question::Question>,
    /// How many questions [`Overlays::ask`] has put up, so an update can
    /// tell a new one, even one that replaced another, from one that stayed.
    asked: u64,
}

impl Overlays {
    /// Who has the input: the top layer the view draws.
    pub fn owner(&self) -> InputOwner {
        if self.question.is_some() {
            InputOwner::Question
        } else if self.help.is_some() {
            InputOwner::Help
        } else if self.chooser.is_some() {
            InputOwner::Chooser
        } else {
            match &self.panel {
                Some(Overlay::Patches(_)) => InputOwner::Patches,
                Some(Overlay::Preferences(_)) => InputOwner::Preferences,
                Some(Overlay::Browser(_)) => InputOwner::Browser,
                Some(Overlay::Menu(ContextMenu::Probe(_))) => InputOwner::ProbeMenu,
                Some(Overlay::Menu(
                    ContextMenu::Tile { .. } | ContextMenu::Cable { .. } | ContextMenu::Pane(_) | ContextMenu::Bar(_),
                )) => InputOwner::TileMenu,
                None => InputOwner::Canvas,
            }
        }
    }

    /// Puts up `question`, in place of one that is open.
    pub fn ask(&mut self, question: question::Question) {
        self.question = Some(question);
        self.asked += 1;
    }

    /// How many questions have been put up: it moves with each new one.
    pub fn questions_asked(&self) -> u64 {
        self.asked
    }

    /// Opens a panel in place of the one that is open.
    pub fn open(&mut self, panel: Overlay) {
        self.panel = Some(panel);
        self.menu_highlight = None;
        self.submenu = None;
        self.hover = None;
    }

    /// True while a menu is open: the tile menu, the probe menu, or a
    /// toolbar menu with its submenu.
    pub fn menu_open(&self) -> bool {
        matches!(self.panel, Some(Overlay::Menu(_)))
    }

    /// The open menu's highlighted item, if a key has moved there.
    pub fn menu_highlight(&self) -> Option<usize> {
        self.menu_highlight.filter(|_| self.menu_open())
    }

    /// Moves the open menu's highlight.
    pub fn set_menu_highlight(&mut self, at: Option<usize>) {
        self.menu_highlight = at;
    }

    /// What a new patch leaves open: only the Preferences window, which is
    /// about the machine and not the patch.
    pub fn close_for_new_patch(&mut self) {
        let preferences = matches!(self.panel, Some(Overlay::Preferences(_)));
        *self = Self {
            panel: self.panel.take().filter(|_| preferences),
            chooser: self
                .chooser
                .take()
                .filter(|chooser| preferences && chooser.target() == licence_chooser::Target::Default),
            ..Self::default()
        };
    }

    /// The module browser, if it is open.
    pub fn browser(&self) -> Option<&browser::Browser> {
        match &self.panel {
            Some(Overlay::Browser(browser)) => Some(browser),
            _ => None,
        }
    }

    /// The module browser, to change it.
    pub fn browser_mut(&mut self) -> Option<&mut browser::Browser> {
        match &mut self.panel {
            Some(Overlay::Browser(browser)) => Some(browser),
            _ => None,
        }
    }

    /// Closes the module browser, if it is open.
    pub fn close_browser(&mut self) {
        if self.browser().is_some() {
            self.panel = None;
        }
    }

    /// The rows of Open recent's submenu, if it is open.
    pub fn recent_rows(&self) -> Option<&Vec<recent::Row>> {
        self.submenu().map(|submenu| &submenu.rows)
    }

    /// Open recent's submenu, while it is open beside File.
    pub fn submenu(&self) -> Option<&recent::Submenu> {
        self.submenu
            .as_ref()
            .filter(|_| self.bar_menu() == Some(crate::toolbar::BarMenu::File))
    }

    /// Open recent's submenu, to move its highlight.
    pub fn submenu_mut(&mut self) -> Option<&mut recent::Submenu> {
        let file = self.bar_menu() == Some(crate::toolbar::BarMenu::File);
        self.submenu.as_mut().filter(|_| file)
    }

    /// Opens Open recent's submenu with `rows` beside File, which must be
    /// open. One open already keeps its rows and its highlight, and only
    /// notes when the keys reach it (rules 4 and 6).
    pub fn open_submenu(&mut self, rows: Vec<recent::Row>, by_keys: bool) {
        if self.bar_menu() != Some(crate::toolbar::BarMenu::File) {
            return;
        }
        match &mut self.submenu {
            Some(open) => open.by_keys |= by_keys,
            None => {
                self.submenu = Some(recent::Submenu {
                    rows,
                    highlight: None,
                    by_keys,
                });
            }
        }
    }

    /// Opens File with Open recent's submenu showing `rows`, as a test's
    /// open menu.
    #[cfg(test)]
    pub fn open_file_with_recent(&mut self, rows: Vec<recent::Row>) {
        self.open(Overlay::Menu(ContextMenu::Bar(crate::toolbar::BarMenu::File)));
        self.open_submenu(rows, false);
    }

    /// Closes Open recent's submenu, leaving File open.
    pub fn close_submenu(&mut self) {
        self.submenu = None;
    }

    /// Closes File and its submenu, and hands back the submenu's rows.
    pub fn take_recent_rows(&mut self) -> Option<Vec<recent::Row>> {
        let rows = self.submenu().is_some().then(|| self.submenu.take()).flatten()?.rows;
        self.close_tile_menu();
        Some(rows)
    }

    /// Where the pointer is among File's items and the submenu's, and
    /// since when, while File is open.
    pub fn hover(&self) -> Option<(recent::Hover, std::time::Instant)> {
        self.hover
            .filter(|_| self.bar_menu() == Some(crate::toolbar::BarMenu::File))
    }

    /// Notes that the pointer is at `hover` among File's items and the
    /// submenu's from `now`, unless it was there already.
    pub fn set_hover(&mut self, hover: recent::Hover, now: std::time::Instant) {
        if self.hover.is_none_or(|(was, _)| was != hover) {
            self.hover = Some((hover, now));
        }
    }

    /// Your patches, if it is open.
    pub fn patches(&self) -> Option<&patches::PatchBrowser> {
        match &self.panel {
            Some(Overlay::Patches(browser)) => Some(browser),
            _ => None,
        }
    }

    /// Your patches, to change it.
    pub fn patches_mut(&mut self) -> Option<&mut patches::PatchBrowser> {
        match &mut self.panel {
            Some(Overlay::Patches(browser)) => Some(browser),
            _ => None,
        }
    }

    /// Closes Your patches, if it is open.
    pub fn close_patches(&mut self) {
        if self.patches().is_some() {
            self.panel = None;
        }
    }

    /// The Preferences window, if it is open.
    pub fn preferences(&self) -> Option<&settings::Window> {
        match &self.panel {
            Some(Overlay::Preferences(window)) => Some(window),
            _ => None,
        }
    }

    /// The Preferences window, to change it.
    pub fn preferences_mut(&mut self) -> Option<&mut settings::Window> {
        match &mut self.panel {
            Some(Overlay::Preferences(window)) => Some(window),
            _ => None,
        }
    }

    /// Closes the Preferences window, if it is open.
    pub fn close_preferences(&mut self) {
        if self.preferences().is_some() {
            self.panel = None;
            self.chooser = self
                .chooser
                .take()
                .filter(|chooser| chooser.target() != licence_chooser::Target::Default);
        }
    }

    /// The tile menu's module and position, if it is open.
    pub fn tile_menu(&self) -> Option<(u32, Point)> {
        match self.panel {
            Some(Overlay::Menu(ContextMenu::Tile { module, at, .. })) => Some((module, at)),
            _ => None,
        }
    }

    /// The step grid cell the open tile menu is for, as (lane, step), if
    /// it is for one.
    pub fn tile_menu_cell(&self) -> Option<(usize, usize)> {
        match self.panel {
            Some(Overlay::Menu(ContextMenu::Tile { cell, .. })) => cell,
            _ => None,
        }
    }

    /// The curve point the open tile menu is for, if it is for one.
    pub fn tile_menu_point(&self) -> Option<usize> {
        match self.panel {
            Some(Overlay::Menu(ContextMenu::Tile { point, .. })) => point,
            _ => None,
        }
    }

    /// The widget the open tile menu is for, if it is for one.
    pub fn tile_menu_widget(&self) -> Option<usize> {
        match self.panel {
            Some(Overlay::Menu(ContextMenu::Tile { widget, .. })) => widget,
            _ => None,
        }
    }

    /// The open menu of the Panel pane.
    pub fn pane_menu(&self) -> Option<&crate::pane::menu::PaneMenu> {
        match &self.panel {
            Some(Overlay::Menu(ContextMenu::Pane(menu))) => Some(menu),
            _ => None,
        }
    }

    /// The menu of the Panel pane that is open, to change what it is about.
    pub fn pane_menu_mut(&mut self) -> Option<&mut crate::pane::menu::PaneMenu> {
        match &mut self.panel {
            Some(Overlay::Menu(ContextMenu::Pane(menu))) => Some(menu),
            _ => None,
        }
    }

    /// The toolbar's menu that is open, if one is.
    pub fn bar_menu(&self) -> Option<crate::toolbar::BarMenu> {
        match self.panel {
            Some(Overlay::Menu(ContextMenu::Bar(menu))) => Some(menu),
            _ => None,
        }
    }

    /// Closes the tile menu, the cable picker, a menu of the Panel pane, or
    /// a menu of the toolbar, whichever is open.
    pub fn close_tile_menu(&mut self) {
        if self.tile_menu().is_some()
            || self.cable_menu().is_some()
            || self.pane_menu().is_some()
            || self.bar_menu().is_some()
        {
            self.panel = None;
            self.submenu = None;
            self.hover = None;
        }
    }

    /// The tile the cable picker started on and its chosen first port.
    pub fn cable_menu(&self) -> Option<(u32, Option<kudelma_canvas::PortRef>)> {
        match self.panel {
            Some(Overlay::Menu(ContextMenu::Cable { module, start })) => Some((module, start)),
            _ => None,
        }
    }

    /// The probe menu, if it is open.
    pub fn probe_menu(&self) -> Option<&probe_menu::ProbeMenu> {
        match &self.panel {
            Some(Overlay::Menu(ContextMenu::Probe(menu))) => Some(menu),
            _ => None,
        }
    }

    /// Closes the probe menu and hands it back.
    pub fn take_probe_menu(&mut self) -> Option<probe_menu::ProbeMenu> {
        self.probe_menu()?;
        match self.panel.take() {
            Some(Overlay::Menu(ContextMenu::Probe(menu))) => Some(menu),
            _ => None,
        }
    }

    /// Closes the probe menu, if it is open.
    pub fn close_probe_menu(&mut self) {
        self.take_probe_menu();
    }
}

#[cfg(test)]
mod tests;
