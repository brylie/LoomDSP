//! The Panel pane's menus: **More** in its header, and the menu of one of
//! its meters. Both reset a meter's clip light and its peak (panels.md, The
//! Panel pane).
//!
//! A meter takes no focus, so More is how the keys reset it (WCAG 2.2,
//! SC 2.1.1). More is a menu button (the [WAI-ARIA APG menu
//! button pattern](https://www.w3.org/WAI/ARIA/apg/patterns/menu-button/)),
//! and the open menu is the runtime's, as every other menu is (`menus.rs`).

use super::{View, controls_id, surface_id};
use crate::clip::Hold;
use crate::menus::{MenuItem, MenuKind, MenuModel};
use crate::overlays::{ContextMenu, Overlay};
use crate::{App, style};
use loom_canvas::{CanvasEvent, WidgetView, WidgetViewKind};
use loom_ui::access::{Access, Action, Role, States};
use loom_ui::{Effects, Element, TabStep};
use loom_ui_core::{Key, KeyEvent, Point, UiId};

/// Which menu of the pane is open.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum PaneMenu {
    /// More, under its button.
    More {
        /// The keys were on the button, so they go to the pane itself when
        /// the button goes while its menu is open.
        by_key: bool,
        /// The panel it is about: the pane's tile when it opened.
        tile: u32,
    },
    /// The menu of the meter that shows `item`, where it was right-clicked.
    Meter {
        /// The exposed item it shows.
        item: String,
        /// Where the menu opens, in the window.
        at: Point,
        /// The panel it is on: the pane's tile when it opened.
        tile: u32,
    },
}

impl PaneMenu {
    /// The panel it is about.
    fn tile(&self) -> u32 {
        match self {
            Self::More { tile, .. } | Self::Meter { tile, .. } => *tile,
        }
    }
}

/// What the pane's header and menus ask.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Message {
    /// Open More.
    Open,
    /// Reset the clip light and the peak of the meter that shows this item.
    ResetClip(String),
    /// Tab from More goes to the pane's first control.
    ToControls,
    /// Escape on More goes to the pane itself.
    ToPane,
}

/// A meter of the pane that has a clip light.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Meter {
    /// Its widget on the panel.
    pub(crate) widget: usize,
    /// The exposed item it shows. No two on a panel have one name.
    pub(crate) item: String,
    /// Its name as a menu says it: what the panel calls it, and where two
    /// are called the same, their modules, and then a number.
    pub(crate) name: String,
}

/// The More button.
pub(crate) fn more_id() -> UiId {
    surface_id().with("more")
}

/// Either of the pane's menus: one is open at a time.
pub(crate) fn menu_id() -> UiId {
    UiId::panel("menu").with("pane")
}

/// Makes the names of `meters` differ: where several are called the same,
/// each one's module is added, and where that is the same too, a number.
/// `module` names the module a meter reads.
fn tell_apart(meters: &mut [Meter], module: impl Fn(&Meter) -> Option<String>) {
    let add = |meters: &mut [Meter], more: &dyn Fn(&Meter, usize) -> Option<String>| {
        let names: Vec<String> = meters.iter().map(|meter| meter.name.clone()).collect();
        for (at, meter) in meters.iter_mut().enumerate() {
            if names.iter().filter(|name| **name == names[at]).count() > 1 {
                let before = names[..at].iter().filter(|name| **name == names[at]).count();
                if let Some(more) = more(meter, before + 1) {
                    meter.name = format!("{}, {more}", meter.name);
                }
            }
        }
    };
    add(meters, &|meter, _| module(meter));
    add(meters, &|_, number| Some(number.to_string()));
}

/// True for a meter that has a clip light.
fn has_clip_light(view: &WidgetView) -> bool {
    matches!(view.kind, WidgetViewKind::Meter { clips: true, .. })
}

/// The More button, as its header shows it. `open` while its menu is.
pub(super) fn button(open: bool) -> Element {
    let role = style::Role::Secondary;
    Element::text("More", style::CONTROL_TEXT)
        .padding(style::BUTTON_PADDING)
        .radius(role.tokens().radius)
        .looks(role.looks())
        .key("more")
        .focusable()
        .takes_first([Key::Escape])
        .access(
            Access::new(Role::Button, "More")
                .action(Action::Click)
                .opens_menu()
                .states(States {
                    expanded: Some(open),
                    ..States::default()
                }),
        )
}

impl App {
    /// The tile of the panel shown.
    fn pane_tile(&self) -> Option<u32> {
        self.session.pane.tile().map(|tile| tile.id)
    }

    /// The pane's meters that have a clip light, in panel order.
    pub(crate) fn pane_meters(&self) -> Vec<Meter> {
        let pane = &self.session.pane;
        let Some(tile) = pane.tile().filter(|_| self.pane_open) else {
            return Vec::new();
        };
        let (graph, hierarchy) = (self.session.controller.graph(), &self.session.hierarchy);
        let widgets = tile.panel.widgets.iter().enumerate();
        let mut meters: Vec<Meter> = widgets
            .filter(|(_, view)| has_clip_light(view))
            .filter_map(|(widget, view)| {
                let item = pane.names.get(widget)?.clone()?;
                let name = if view.label.is_empty() {
                    item.clone()
                } else {
                    view.label.clone()
                };
                Some(Meter { widget, item, name })
            })
            .collect();
        let names = crate::modulation::Names::new(graph, hierarchy);
        tell_apart(&mut meters, |meter| {
            let display = crate::surface::tile_display(graph, hierarchy, tile.id, meter.widget)?;
            Some(names.module(display.module))
        });
        meters
    }

    /// True while the header has More: while the pane has a meter whose
    /// clip light can be reset.
    pub(crate) fn more_shown(&self) -> bool {
        self.pane_open && (self.session.pane.tile()).is_some_and(|tile| tile.panel.widgets.iter().any(has_clip_light))
    }

    /// True when More has the keys.
    pub(crate) fn more_has_focus(&self) -> bool {
        self.focus.as_ref() == Some(&more_id())
    }

    /// More as a focus stop, while it shows.
    pub(crate) fn more_stops(&self) -> Vec<UiId> {
        if self.more_shown() { vec![more_id()] } else { Vec::new() }
    }

    /// The message for a click on More.
    pub(crate) fn more_click(&self, id: &UiId) -> Option<crate::Message> {
        (*id == more_id() && self.more_shown()).then_some(crate::Message::PaneMenu(Message::Open))
    }

    /// Escape on More, which takes it as a control of the pane does.
    pub(crate) fn more_key(&self, id: &UiId, key: &KeyEvent) -> Option<crate::Message> {
        let escape = matches!(key, KeyEvent::Pressed { key: Key::Escape, .. });
        (*id == more_id() && escape).then_some(crate::Message::PaneMenu(Message::ToPane))
    }

    /// Where Tab goes from More: to the pane's first control, or past the
    /// pane when it has none, and back out of the pane.
    pub(crate) fn tab_from_more(&self, back: bool) -> TabStep<crate::Message> {
        if back {
            return self.tab_before_pane();
        }
        if self.session.pane.controls().is_empty() {
            return self.tab_after_pane();
        }
        TabStep::Send(crate::Message::PaneMenu(Message::ToControls))
    }

    /// Carries out a message of the pane's header and menus.
    pub(crate) fn pane_menu_message(&mut self, message: Message) {
        match message {
            Message::Open => self.open_more(),
            Message::ResetClip(item) => self.reset_pane_clip(&item),
            Message::ToControls => {
                let first = self.session.pane.controls().first().copied();
                self.focus_pane(first);
            }
            Message::ToPane => self.focus_pane(None),
        }
    }

    /// Opens More. From the keys it starts on its first item, as the menu
    /// button pattern has it: the button had the focus, which a press never
    /// gives it (ui-layer.md, section 6, rule 8).
    fn open_more(&mut self) {
        let Some(tile) = self.pane_tile().filter(|_| self.more_shown()) else {
            return;
        };
        let by_key = self.more_has_focus();
        self.close_slider_gesture();
        let menu = PaneMenu::More { by_key, tile };
        self.overlays.open(Overlay::Menu(ContextMenu::Pane(menu)));
        if by_key {
            self.menu_move(0);
        }
    }

    /// Opens the menu of the pane's meter `widget`, right-clicked at `at`.
    pub(super) fn open_meter_menu(&mut self, widget: usize, at: Point) {
        let meter = self.pane_meters().into_iter().find(|meter| meter.widget == widget);
        let (Some(meter), Some(tile)) = (meter, self.pane_tile()) else {
            return;
        };
        self.close_slider_gesture();
        let menu = PaneMenu::Meter {
            item: meter.item,
            at,
            tile,
        };
        self.overlays.open(Overlay::Menu(ContextMenu::Pane(menu)));
    }

    /// Resets the clip light and the peak of the pane's meter that shows
    /// `item`, as a double-click on it does, and says so, as no light need be
    /// looked at. Every other meter keeps its own. It is no step of Undo.
    fn reset_pane_clip(&mut self, item: &str) {
        self.overlays.close_tile_menu();
        let meter = self.pane_meters().into_iter().find(|meter| meter.item == item);
        let (Some(meter), Some(module)) = (meter, self.pane_tile()) else {
            return;
        };
        self.view_event(
            View::Pane,
            CanvasEvent::ResetMeter {
                module,
                widget: meter.widget,
            },
        );
        self.alerts.announce(format!("Clip reset: {}", meter.name));
    }

    /// True when `view`, a widget of `tile`, is a meter that a screen reader
    /// resets with a Click: one of the pane's with a clip light. A tile's is
    /// reset from the inspector.
    pub(crate) fn meter_takes_click(&self, tile: u32, view: &WidgetView) -> bool {
        has_clip_light(view) && self.view_of_tile(tile) == View::Pane
    }

    /// The message for a screen reader's Click on `widget` of `tile`, when
    /// it is a meter of the pane with its clip light lit or with a peak.
    pub(crate) fn meter_click(&self, tile: u32, widget: usize) -> Option<crate::Message> {
        let hold = self.session.clip_holds.get((tile, widget));
        if hold == Hold::default() || self.view_of_tile(tile) != View::Pane {
            return None;
        }
        let meter = self.pane_meters().into_iter().find(|meter| meter.widget == widget)?;
        Some(crate::Message::PaneMenu(Message::ResetClip(meter.item)))
    }

    /// The open menu of the pane, for `menus.rs`.
    pub(crate) fn pane_menu_model(&self, menu: &PaneMenu, highlight: Option<usize>) -> MenuModel {
        let id = menu_id();
        let item = |meter: Meter, label: String| MenuItem {
            id: id.clone().with("reset-clip").with(meter.item.as_str()),
            label,
            description: None,
            message: Some(crate::Message::PaneMenu(Message::ResetClip(meter.item))),
        };
        let meters = self.pane_meters();
        let (label, items) = match menu {
            PaneMenu::More { .. } => {
                let all = meters.into_iter().map(|meter| {
                    let label = format!("Reset clip: {}", meter.name);
                    item(meter, label)
                });
                ("More".to_string(), all.collect())
            }
            PaneMenu::Meter { item: shown, .. } => {
                let meter = meters.into_iter().find(|meter| meter.item == *shown);
                let name = meter.as_ref().map_or(shown.as_str(), |meter| meter.name.as_str());
                let label = format!("{name} menu");
                let only = meter.map(|meter| item(meter, "Reset clip".to_string()));
                (label, only.into_iter().collect())
            }
        };
        MenuModel {
            kind: MenuKind::Pane,
            id,
            label,
            items,
            highlight,
        }
    }

    /// Keeps the pane's menus true to its panel, after the panel changed: a
    /// menu whose meter is gone closes, and so does every menu when the pane
    /// shows another panel, where the same item may name another meter. The
    /// keys that were on a More that is gone go to the pane itself.
    pub(super) fn pane_menus_follow(&mut self) {
        let open = self.overlays.pane_menu();
        let elsewhere = open.is_some_and(|menu| Some(menu.tile()) != self.pane_tile());
        let gone = match open {
            Some(PaneMenu::More { .. }) => !self.more_shown(),
            Some(PaneMenu::Meter { item, .. }) => !self.pane_meters().iter().any(|meter| meter.item == *item),
            None => false,
        };
        let keys_were_on_more = match open {
            Some(PaneMenu::More { by_key, .. }) => *by_key,
            _ => self.more_has_focus(),
        };
        if elsewhere || gone {
            self.overlays.close_tile_menu();
        }
        if self.pane_open && !self.more_shown() && keys_were_on_more {
            self.effect(Effects::focus(controls_id()));
        }
    }
}

#[cfg(test)]
mod tests;
