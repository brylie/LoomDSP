//! The Panel pane: the panel of the level shown, docked between the canvas
//! and the right column (panels.md, The Panel pane; ADR-0059).
//!
//! The pane is a panel of the runtime's, `surface`: a header, and under it
//! one custom element, `surface/controls`, which is a canvas on a scene of
//! one panel ([`View::Pane`]). The scene and what the pane holds live in the
//! session ([`Pane`]); whether it is open is the app's, so a new patch opens
//! with the pane as it was.

use crate::alerts::CanvasHint;
use crate::canvas::{CANVAS, View};
use crate::snapshot::PaneShown;
use crate::{App, Message, style};
use loom_canvas::{CanvasEvent, Scene};
use loom_ui::access::{Access, Role};
use loom_ui::{Align, Effects, Element, Layer, Length, TabStep};
use loom_ui_core::UiId;
use std::collections::BTreeSet;

pub(crate) mod menu;

/// What an empty panel says inside a sub-patch.
const EMPTY_INSIDE: &str = "Nothing exposed yet. Select a module and use Expose in the inspector.";

/// What the empty front panel says.
const EMPTY_FRONT: &str =
    "Nothing on the front panel yet. Select a module and use Expose on front panel in the inspector.";

/// The pane's panel.
pub(crate) fn surface_id() -> UiId {
    UiId::panel("surface")
}

/// The pane's controls: the UI ID of the canvas in it.
pub(crate) fn controls_id() -> UiId {
    surface_id().with("controls")
}

/// The toolbar's Panel button.
pub(crate) fn button_id() -> UiId {
    crate::toolbar::toolbar_id().with("panel")
}

/// What the pane shows of the open patch, and what is held in it.
#[derive(Debug)]
pub(crate) struct Pane {
    /// The panel of the level shown, as a scene of its own. Empty while the
    /// pane is closed.
    pub(crate) scene: Scene,
    /// The scene's one tile, always selected, so its controls take the
    /// keys.
    pub(crate) selection: BTreeSet<u32>,
    /// A control of the pane is being turned now.
    gesture: bool,
    /// The control the pane last had the keys on, where Ctrl+Tab returns.
    last: Option<(u32, usize)>,
    /// The name of the item each of the panel's widgets shows, in widget
    /// order. A caption may be empty or on two widgets, and a name is
    /// neither.
    names: Vec<Option<String>>,
}

impl Default for Pane {
    fn default() -> Self {
        Self {
            scene: Scene::new(Vec::new(), Vec::new()),
            selection: BTreeSet::new(),
            gesture: false,
            last: None,
            names: Vec::new(),
        }
    }
}

impl Pane {
    /// The pane's one tile.
    fn tile(&self) -> Option<&loom_canvas::ModuleView> {
        self.scene.modules().first()
    }

    /// Another level's panel is shown: the control last focused was on the
    /// one before.
    pub(crate) fn level_changed(&mut self) {
        self.last = None;
    }

    /// The controls the keys reach, in the order Tab takes them.
    fn controls(&self) -> Vec<(u32, usize)> {
        let Some(tile) = self.tile() else { return Vec::new() };
        let widgets = tile.panel.widgets.iter().enumerate();
        widgets
            .filter(|(_, widget)| widget.is_focus_stop())
            .map(|(index, _)| (tile.id, index))
            .collect()
    }
}

/// The message for an event of the window that changes how wide the pane
/// may be.
pub(crate) fn window_message(app: &App, event: &loom_ui::WindowEvent) -> Option<Message> {
    (app.pane_open && matches!(event, loom_ui::WindowEvent::Resized(_))).then_some(Message::WindowRescaled)
}

/// What the pane's panel is drawn from.
#[derive(Debug, Clone, PartialEq)]
struct Model {
    title: String,
    /// The header has More, and whether its menu is open.
    more: Option<bool>,
    empty: Option<&'static str>,
}

impl App {
    /// What the pane's header says: the level whose panel it shows.
    pub(crate) fn pane_title(&self) -> String {
        let session = &self.session;
        let level = session
            .hierarchy
            .path_names(&session.level)
            .pop()
            .unwrap_or_else(|| self.patch_name());
        format!("Panel: {level}")
    }

    /// What the pane says in place of controls, while its panel is empty.
    fn pane_empty(&self) -> Option<&'static str> {
        let panel = &self.session.pane.tile()?.panel;
        (panel.widgets.is_empty() && panel.frames.is_empty() && panel.labels.is_empty()).then(|| {
            if self.session.level.is_root() {
                EMPTY_FRONT
            } else {
                EMPTY_INSIDE
            }
        })
    }

    /// The pane for the snapshot.
    pub(crate) fn pane_shown(&self) -> Option<PaneShown> {
        Some(PaneShown {
            title: self.pane_title(),
            empty: self.pane_empty(),
            tile: self.tile_shown(self.session.pane.tile()?),
        })
    }

    /// Builds the pane's scene again, while it is open: the panel of the
    /// level shown.
    pub(crate) fn refresh_pane(&mut self) {
        let session = &mut self.session;
        let tile = session
            .hierarchy
            .surface_tile(&session.level)
            .filter(|_| self.pane_open);
        let Some(tile) = tile else {
            session.pane.scene = Scene::new(Vec::new(), Vec::new());
            session.pane.selection.clear();
            session.pane.names.clear();
            self.pane_menus_follow();
            return;
        };
        let title = session.hierarchy.tile_name(tile).unwrap_or_default();
        let before = std::mem::replace(
            &mut session.pane.scene,
            crate::scene::panel_scene(&session.controller, &session.hierarchy, tile, title),
        );
        session.pane.selection = [tile.0].into();
        let widgets = session.pane.tile().map_or(0, |tile| tile.panel.widgets.len());
        let graph = session.controller.graph();
        let names = (0..widgets)
            .map(|widget| crate::surface::widget_name(graph, &session.hierarchy, tile.0, widget))
            .collect();
        let names = std::mem::replace(&mut session.pane.names, names);
        self.pane_keys_follow(&before, &names);
        self.pane_menus_follow();
    }

    /// Moves the pane's keys with their control after its panel changed from
    /// `before`, whose widgets showed the items `names`: an item added or
    /// taken off moves the others along. When the control itself is gone, or
    /// takes no keys now, the pane has the keys, with its ring.
    fn pane_keys_follow(&mut self, before: &Scene, names: &[Option<String>]) {
        let pane = &self.session.pane;
        let (Some(old), Some(new)) = (before.modules().first(), pane.tile()) else {
            return;
        };
        if old.id != new.id {
            return;
        }
        let follow = |(tile, index): (u32, usize)| {
            let name = names.get(index)?;
            let named = pane.names.iter().position(|now| now == name);
            // A control that only has a new name is where it was.
            let renamed = || {
                let fresh = pane.names.len() == names.len() && !names.contains(pane.names.get(index)?);
                fresh.then_some(index)
            };
            let there = named.or_else(renamed)?;
            new.panel.widgets.get(there)?.is_focus_stop().then_some((tile, there))
        };
        let last = pane.last.and_then(follow);
        let focus = self.a11y.focus_in(View::Pane);
        let followed = focus.and_then(follow);
        self.session.pane.last = last;
        if followed != focus {
            self.a11y.request_in(View::Pane, followed);
        }
    }

    /// Opens the pane, or closes it: the Panel button. The focus is on the
    /// button after, also when it was in the pane.
    pub(crate) fn toggle_pane(&mut self) {
        if self.pane_open {
            self.close_pane();
        } else {
            self.open_pane();
        }
        self.effect(Effects::focus_as_input(button_id()));
    }

    /// Opens the pane, and says how many items it has.
    fn open_pane(&mut self) {
        self.pane_open = true;
        self.session.seen.pane = Some(crate::seen::Seen::default());
        self.refresh_pane();
        self.refresh_values();
        let items = self.session.pane.tile().map_or(0, |tile| tile.panel.widgets.len());
        self.alerts
            .say(format!("Panel, {}", crate::outline::count(items, "item")));
    }

    /// Closes the pane. What is held in it ends first, as its element goes
    /// with no word of its own, and what only it showed stops.
    fn close_pane(&mut self) {
        self.release_view(View::Pane);
        if std::mem::take(&mut self.session.pane.gesture) {
            self.view_event(View::Pane, CanvasEvent::GestureEnd);
        }
        if self.view_has_focus(View::Pane) {
            self.view_event(View::Pane, CanvasEvent::EditGroupEnd);
        }
        self.view_event(View::Pane, CanvasEvent::FocusChanged(None));
        self.a11y.view_gone(View::Pane);
        self.pane_open = false;
        // An index into a panel that may be another one when it opens again.
        self.session.pane.last = None;
        self.session.seen.pane = None;
        self.refresh_pane();
        self.darken_new_triggers();
        self.sync_probes();
        self.refresh_values();
    }

    /// Carries out an event of the pane's canvas. What acts on a tile, a
    /// cable, or the view of the patch does nothing here: the pane has none
    /// (panels.md, The Panel pane, What the pane does not have).
    pub(crate) fn pane_event(&mut self, event: CanvasEvent) {
        if !self.pane_open {
            return;
        }
        match event {
            CanvasEvent::PointerDown => {
                self.session.outline.active = false;
                self.session.outline.inspector_action = None;
                self.session.outline.close_jump();
                self.session.matrix.edit = None;
                self.session.matrix.add = None;
                if !self.view_has_focus(View::Pane) {
                    self.effect(Effects::focus_as_input(controls_id()));
                }
            }
            CanvasEvent::GestureStart => {
                self.session.pane.gesture = true;
                self.view_event(View::Pane, event);
            }
            CanvasEvent::GestureEnd => {
                self.session.pane.gesture = false;
                self.view_event(View::Pane, event);
            }
            CanvasEvent::FocusChanged(control) => {
                self.session.pane.last = control.or(self.session.pane.last);
                self.view_event(View::Pane, event);
            }
            CanvasEvent::MeterMenu { widget, at, .. } => self.open_meter_menu(widget, at),
            CanvasEvent::TabOut { .. }
            | CanvasEvent::ButtonPressed { .. }
            | CanvasEvent::ButtonReleased { .. }
            | CanvasEvent::SetControl { .. }
            | CanvasEvent::SetValue { .. }
            | CanvasEvent::TypedValue { .. }
            | CanvasEvent::TypedFieldChanged
            | CanvasEvent::ButtonArrow { .. }
            | CanvasEvent::ResetControl { .. }
            | CanvasEvent::ClearClip { .. }
            | CanvasEvent::ResetMeter { .. }
            | CanvasEvent::DragDepth { .. }
            | CanvasEvent::Learn { .. }
            | CanvasEvent::ArrowStep { .. }
            | CanvasEvent::ArrowPressed { .. }
            | CanvasEvent::ArrowReleased { .. }
            | CanvasEvent::EditGroupEnd
            | CanvasEvent::EditGroupDue { .. }
            | CanvasEvent::VisibleDisplays(_)
            | CanvasEvent::VisibleControls(_)
            | CanvasEvent::TraceDetail(_) => self.view_event(View::Pane, event),
            CanvasEvent::Select(_)
            | CanvasEvent::SelectByKey(_)
            | CanvasEvent::Move { .. }
            | CanvasEvent::Resize { .. }
            | CanvasEvent::Connect { .. }
            | CanvasEvent::Disconnect(_)
            | CanvasEvent::Assign { .. }
            | CanvasEvent::AssignDrag { .. }
            | CanvasEvent::AssignDrop { .. }
            | CanvasEvent::AssignCancel
            | CanvasEvent::Delete(_)
            | CanvasEvent::OpenBrowser { .. }
            | CanvasEvent::ProbeMenu { .. }
            | CanvasEvent::OpenTile(_)
            | CanvasEvent::Camera(_)
            | CanvasEvent::TileMenu { .. }
            | CanvasEvent::Paste { .. }
            | CanvasEvent::ToggleRun
            | CanvasEvent::ReadFace { .. }
            | CanvasEvent::HandleFocused(_)
            | CanvasEvent::FaceDoubleClicked { .. }
            | CanvasEvent::FacesSimplified(_) => {}
        }
    }

    /// The zoom the pane draws its panel at: the canvas's, and never below
    /// 100% (panels.md, The Panel pane, Zoom).
    pub(crate) fn pane_zoom(&self) -> f32 {
        let least = style::PANE_ZOOM_MIN;
        let canvas = self.session.cameras.get(&self.session.level);
        canvas.map_or(least, |camera| camera.zoom.max(least))
    }

    /// How wide the pane is: as wide as its panel and the gutter of its
    /// scrollbar, up to half the window,
    /// leaving the canvas its least room, and at least its own least
    /// (panels.md, The Panel pane, Width).
    pub(crate) fn pane_width(&self) -> f32 {
        let panel = self.session.pane.scene.panel_area();
        let panel = panel.map_or(0.0, |area| {
            (area.width * self.pane_zoom()).ceil() + style::scroll_gutter()
        });
        let window = self.window_now.size.width.max(style::WINDOW_MIN.width);
        let beside = window - style::RIGHT_COLUMN_WIDTH - 2.0 * style::RULE - style::CANVAS_MIN;
        panel.min((window / 2.0).floor()).min(beside).max(style::PANE_MIN)
    }

    /// Says in the status line that the arrow keys scroll the panel, when
    /// the keys reach the pane itself and there is more panel than fits, and
    /// takes that back when they leave (panels.md, The Panel pane,
    /// Scrolling).
    pub(crate) fn hint_at_the_pane(&mut self) {
        let bare = self.pane_open && self.view_has_focus(View::Pane) && self.a11y.focus_in(View::Pane).is_none();
        if bare && self.pane_scrolls() {
            self.alerts.canvas_hint = Some(CanvasHint::Panel);
        } else if self.alerts.canvas_hint == Some(CanvasHint::Panel) {
            self.alerts.canvas_hint = None;
        }
    }

    /// True while the panel is larger than the part of the pane it shows in.
    fn pane_scrolls(&self) -> bool {
        let (Some(area), Some(pane)) = (self.session.pane.scene.panel_area(), self.window_now.pane) else {
            return false;
        };
        let (zoom, gutter) = (pane.camera.zoom, style::scroll_gutter());
        area.width * zoom > pane.bounds.width - gutter || area.height * zoom > pane.bounds.height - gutter
    }

    /// Adds the pane's panel, while it is open, for its slot in the window's
    /// root panel (`chrome.rs`).
    pub(crate) fn pane_panel(&self, view: &mut loom_ui::View) {
        if !self.pane_open {
            return;
        }
        let model = Model {
            title: self.pane_title(),
            more: self
                .more_shown()
                .then(|| matches!(self.overlays.pane_menu(), Some(menu::PaneMenu::More { .. }))),
            empty: self.pane_empty(),
        };
        view.panel_with(surface_id(), Layer::Panels, model, build);
    }

    /// True while the pane is open and Tab finds a stop in it.
    fn pane_takes_tab(&self) -> bool {
        self.pane_open && (self.more_shown() || !self.session.pane.controls().is_empty())
    }

    /// Tab into the pane from a part outside it: on its first stop, or its
    /// last when `back`. `None` when Tab passes it by.
    pub(crate) fn tab_to_pane(&self, back: bool) -> Option<TabStep<Message>> {
        self.pane_takes_tab()
            .then_some(TabStep::Send(Message::EnterPane { back }))
    }

    /// Carries out [`Message::EnterPane`]: the pane's first stop takes the
    /// keys, or its last when `back`. More, while the header has it, comes
    /// before the controls.
    pub(crate) fn enter_pane(&mut self, back: bool) -> bool {
        if !self.pane_takes_tab() {
            return false;
        }
        let controls = self.session.pane.controls();
        match controls.last().filter(|_| back) {
            Some(&last) => self.focus_pane(Some(last)),
            None if self.more_shown() => {
                self.note_the_canvas_left();
                self.effect(Effects::focus(menu::more_id()));
            }
            None => self.focus_pane(controls.first().copied()),
        }
        true
    }

    /// The stop before the pane in Tab's order: the canvas's last tile, or
    /// with none the top run's last stop.
    fn tab_before_pane(&self) -> TabStep<Message> {
        let (top, bar) = (self.top_stops(), self.bar_stops());
        let stop = top.last().or(bar.last()).cloned();
        self.enter_canvas(true)
            .or_else(|| stop.map(TabStep::To))
            .unwrap_or(TabStep::Leave)
    }

    /// The stop after the pane in Tab's order: the right column's tab list.
    fn tab_after_pane(&self) -> TabStep<Message> {
        let (top, bar) = (self.top_stops(), self.bar_stops());
        let tabs = self.tabs_stops();
        let stop = tabs.first().or(bar.first()).or(top.first()).cloned();
        stop.map_or(TabStep::Leave, TabStep::To)
    }

    /// Gives the pane the keys: `control`, or with none the pane itself.
    /// The canvas is left as it was, for Escape to go back to.
    fn focus_pane(&mut self, control: Option<(u32, usize)>) {
        self.note_the_canvas_left();
        self.session.outline.focus_port = None;
        self.a11y.request_in(View::Pane, control);
        self.effect(Effects::focus(controls_id()));
    }

    /// Notes the control the keys are on as they leave the canvas, for Escape
    /// to go back to.
    fn note_the_canvas_left(&mut self) {
        if self.view_has_focus(View::Canvas) {
            let left = self.a11y.focus_in(View::Canvas);
            self.session.outline.leave_canvas(left);
        }
    }

    /// Ctrl+Tab into the pane: on the control it last had, on its first
    /// control, or on the pane itself while it has none.
    pub(crate) fn focus_pane_region(&mut self) {
        let controls = self.session.pane.controls();
        let last = self.session.pane.last.filter(|last| controls.contains(last));
        self.focus_pane(last.or_else(|| controls.first().copied()));
    }

    /// Tab from what the pane's keys are on, as its own Tab goes: to the next
    /// control, and past either end out of the pane.
    pub(crate) fn tab_in_pane(&mut self, back: bool) {
        let controls = self.session.pane.controls();
        let focused = self.a11y.focus_in(View::Pane);
        let at = controls.iter().position(|control| Some(*control) == focused);
        let next = match (at, back) {
            (None, false) => controls.first(),
            (None, true) => None,
            (Some(at), false) => controls.get(at + 1),
            (Some(at), true) => at.checked_sub(1).and_then(|at| controls.get(at)),
        };
        match next {
            Some(&control) => self.focus_pane(Some(control)),
            None => self.tab_out_of_pane(back),
        }
    }

    /// Tab past the pane's last control, to the right column's tab list, or
    /// Shift+Tab (`back`) past its first, to More. With no More, to the
    /// canvas's last tile, and with no tile, to the top run's last stop.
    pub(crate) fn tab_out_of_pane(&mut self, back: bool) {
        if back && self.more_shown() {
            self.effect(Effects::focus(menu::more_id()));
            return;
        }
        if back && let Some(tile) = self.session.scene.reading_order().last().map(|tile| tile.id) {
            self.canvas_event(CanvasEvent::SelectByKey(tile));
            self.effect(Effects::focus(crate::canvas::canvas_id()));
            return;
        }
        let (top, bar) = (self.top_stops(), self.bar_stops());
        let stop = if back {
            top.last().or(bar.last()).cloned()
        } else {
            self.tabs_stops().first().or(bar.first()).or(top.first()).cloned()
        };
        if let Some(stop) = stop {
            self.effect(Effects::focus(stop));
        }
    }

    /// Carries out [`Message::LeavePane`]: the focus goes from the pane to
    /// the canvas, on the control it last had there, or on its tile. The
    /// pane stays open.
    pub(crate) fn leave_pane(&mut self) {
        if !self.view_has_focus(View::Pane) {
            return;
        }
        let control = self.session.outline.last_canvas();
        let control = control.filter(|(module, _)| self.session.selection.contains(module));
        self.a11y.request_control(control);
        if self.canvas_has_a_part() {
            self.effect(Effects::focus(crate::canvas::canvas_id()));
        } else {
            self.effect(Effects::unfocus());
        }
    }
}

/// The pane: its header, then its controls, or what an empty panel says.
/// The controls are there also while the panel is empty, so the pane itself
/// can hold the keys.
fn build(model: &Model) -> Element {
    let title = Element::text(model.title.clone(), style::HEADING_TEXT)
        .wrap()
        .width(Length::FILL);
    let mut header = vec![title];
    header.extend(model.more.map(menu::button));
    let header = Element::row(header)
        .spacing(style::SPACE_GAP)
        .align_y(Align::Center)
        .padding(style::PANE_PADDING)
        .width(Length::FILL);
    let mut parts = vec![header];
    parts.extend(model.empty.map(|text| {
        Element::text(text, style::BODY_TEXT)
            .wrap()
            .padding(style::PANE_PADDING)
            .width(Length::FILL)
            .key("empty")
            .access(Access::label(text))
    }));
    parts.push(
        Element::custom(CANVAS)
            .width(Length::FILL)
            .height(Length::FILL)
            .min_height(0.0)
            .focus_target()
            .key("controls")
            .access(Access::new(Role::Group, "Controls")),
    );
    Element::column(parts)
        .width(Length::FILL)
        .height(Length::FILL)
        .panel_node(Access::new(Role::Region, model.title.clone()))
}

#[cfg(test)]
pub(crate) mod tests;
