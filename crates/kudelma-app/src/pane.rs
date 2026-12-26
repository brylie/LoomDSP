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
use kudelma_canvas::{CanvasEvent, Scene};
use kudelma_ui::access::{Access, Role};
use kudelma_ui::{Align, Effects, Element, Layer, Length, TabStep};
use kudelma_ui_core::UiId;
use std::collections::BTreeSet;

pub(crate) mod edit;
pub(crate) mod menu;

/// What an empty panel says inside a sub-patch.
const EMPTY_INSIDE: &str = "Nothing exposed yet. Select a module and press a pin in the inspector.";

/// What the empty front panel says.
const EMPTY_FRONT: &str = "Nothing on the front panel yet. Select a module and press a pin in the inspector.";

/// The pane's panel.
pub(crate) fn surface_id() -> UiId {
    UiId::panel("surface")
}

/// The pane's controls: the UI ID of the canvas in it.
pub(crate) fn controls_id() -> UiId {
    surface_id().with("controls")
}

/// The toolbar's View button, whose Panel item opens and closes the pane:
/// the focus is on it after, as a menu gives the focus back to its button
/// when an item is picked (the WAI-ARIA menu button pattern).
pub(crate) fn button_id() -> UiId {
    crate::toolbar::toolbar_id().with("view")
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
    /// Its Edit mode.
    pub(crate) edit: edit::Edit,
    /// A control or a display being dragged onto it from a tile
    /// (panels.md, Expose by drag).
    pub(crate) expose: Option<edit::expose::ExposeDrag>,
    /// What a drag with the held shortcut key would take from under the
    /// pointer on the canvas, as the canvas last reported it (panels.md,
    /// Expose by drag, How a player finds it).
    pub(crate) hint: Option<(u32, Vec<usize>)>,
    /// A line said as the app moved the keys to a control: the control and
    /// the line. The report of that one focus move shows no key help over
    /// the line, so the player sees it and a screen reader hears it.
    pub(crate) said_with_focus: Option<((u32, usize), String)>,
}

impl Default for Pane {
    fn default() -> Self {
        Self {
            scene: Scene::new(Vec::new(), Vec::new()),
            selection: BTreeSet::new(),
            gesture: false,
            last: None,
            names: Vec::new(),
            edit: edit::Edit::default(),
            expose: None,
            hint: None,
            said_with_focus: None,
        }
    }
}

impl Pane {
    /// The pane's one tile.
    fn tile(&self) -> Option<&kudelma_canvas::ModuleView> {
        self.scene.modules().first()
    }

    /// Another level's panel is shown: the control last focused was on the
    /// one before.
    pub(crate) fn level_changed(&mut self) {
        self.last = None;
        // Another level cancels an expose drag (panels.md, Expose by drag).
        if let Some(drag) = &mut self.expose {
            drag.end();
        }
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
pub(crate) fn window_message(app: &App, event: &kudelma_ui::WindowEvent) -> Option<Message> {
    (app.pane_open && matches!(event, kudelma_ui::WindowEvent::Resized(_))).then_some(Message::WindowRescaled)
}

/// What can have the focus inside the pane's panel.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Stop {
    /// A control, in Play.
    Control((u32, usize)),
    /// An item or the panel's grip, in Edit.
    Edit(edit::Stop),
}

/// What the pane's panel is drawn from.
#[derive(Debug, Clone, PartialEq)]
struct Model {
    title: String,
    header: menu::Header,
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
        format!("Panel: {level}{}", self.edit_title())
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
            edit: self.session.pane.edit.shown(),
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
            self.refresh_larger();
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
        self.refresh_edit();
        self.pane_menus_follow();
        // The larger view follows the tile it shows, in either view.
        self.refresh_larger();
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

    /// Opens the pane, or closes it: View › Panel, or a script. The focus
    /// stays where it was, unless it was in the pane that closes: then it
    /// goes to the View button, so the keys never stay on a part that is
    /// gone. A pick from the View menu puts it on View itself, as the menu
    /// button pattern has it (`toolbar/menu.rs`).
    pub(crate) fn toggle_pane(&mut self) {
        if self.pane_open {
            let inside = self.view_has_focus(View::Pane) || self.header_has_focus();
            self.close_pane();
            if inside {
                self.effect(Effects::focus_as_input(button_id()));
            }
        } else {
            self.open_pane();
        }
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
        // A closed pane ends a drag onto it (panels.md, Expose by drag).
        self.end_expose_drag();
        self.leave_edit();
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
        if !self.pane_open || (self.panel_edited() && !edit::takes(&event)) {
            return;
        }
        match event {
            CanvasEvent::EditGroupEnd => self.end_arrow_presses(None),
            CanvasEvent::EditGroupDue { at } => self.end_arrow_presses(Some(at)),
            _ => {}
        }
        match event {
            CanvasEvent::PointerDown => {
                self.session.outline.active = false;
                self.session.outline.inspector_action = None;
                self.session.outline.close_jump();
                self.matrix_drop_depth_edit();
                self.session.matrix.add = None;
                if !self.view_has_focus(View::Pane) {
                    self.effect(Effects::focus_as_input(controls_id()));
                }
            }
            CanvasEvent::GestureStart | CanvasEvent::GridPress { .. } | CanvasEvent::CurvePress { .. } => {
                self.session.pane.gesture = true;
                self.view_event(View::Pane, event);
            }
            CanvasEvent::GestureEnd
            | CanvasEvent::GridRelease { .. }
            | CanvasEvent::GridCancel { .. }
            | CanvasEvent::CurveRelease { .. }
            | CanvasEvent::CurveCancel { .. } => {
                self.session.pane.gesture = false;
                self.view_event(View::Pane, event);
            }
            CanvasEvent::FocusChanged(control) => {
                self.session.pane.last = control.or(self.session.pane.last);
                self.view_event(View::Pane, event);
            }
            // The cell the keys are on in a step grid, for the screen
            // reader, as on the canvas.
            CanvasEvent::CellFocused(_)
            | CanvasEvent::AddStepFocused(_)
            | CanvasEvent::KeyFocused(_)
            | CanvasEvent::CurveFocused(_) => self.view_event(View::Pane, event),
            // The pane shows the tile's grids at the canvas's scroll.
            CanvasEvent::GridScrolled { .. }
            | CanvasEvent::GridLetGo
            | CanvasEvent::AddStep { .. }
            | CanvasEvent::AppListPicked { .. }
            | CanvasEvent::GridCurrent { .. }
            | CanvasEvent::OpenLarger { .. } => self.view_event(View::Pane, event),
            CanvasEvent::Edit(event) => self.edit_event(event),
            // The pane's camera moved, as its zoom follows the canvas's. The
            // pointer may be over another cell now, so an expose drag works
            // out its marks again, and the outline, the pointer, and the drop
            // stay on one place (panels.md, Expose by drag).
            CanvasEvent::Camera(_) => {
                if self.session.pane.expose.is_some() {
                    self.drop_change(Self::show_drop);
                }
            }
            CanvasEvent::MeterMenu { widget, at, .. } => self.open_meter_menu(widget, at),
            CanvasEvent::TabOut { .. }
            | CanvasEvent::ButtonPressed { .. }
            | CanvasEvent::ButtonReleased { .. }
            | CanvasEvent::KeyDown { .. }
            | CanvasEvent::KeyUp { .. }
            | CanvasEvent::KeyLatch { .. }
            | CanvasEvent::KeysUnlatch { .. }
            | CanvasEvent::KeysOctave { .. }
            | CanvasEvent::SetControl { .. }
            | CanvasEvent::HoldAxis { .. }
            | CanvasEvent::SetValue { .. }
            | CanvasEvent::GridEdit { .. }
            | CanvasEvent::CurveEdit { .. }
            | CanvasEvent::TypedValue { .. }
            | CanvasEvent::TypedPart { .. }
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
            | CanvasEvent::ExposeDrag { .. }
            | CanvasEvent::ExposeDrop { .. }
            | CanvasEvent::ExposeCancel { .. }
            | CanvasEvent::ExposeHint(_)
            | CanvasEvent::GridHint(_)
            | CanvasEvent::Delete(_)
            | CanvasEvent::OpenBrowser { .. }
            | CanvasEvent::ProbeMenu { .. }
            | CanvasEvent::OpenTile(_)
            | CanvasEvent::TileMenu { .. }
            | CanvasEvent::Paste { .. }
            | CanvasEvent::ToggleRun
            | CanvasEvent::ReadFace { .. }
            | CanvasEvent::HandleFocused(_)
            | CanvasEvent::FaceDoubleClicked { .. }
            | CanvasEvent::FacesSimplified(_)
            | CanvasEvent::IconsView(_) => {}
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
        if let Some(width) = self.session.pane.edit.held_width() {
            return width;
        }
        let pane = &self.session.pane;
        let room = kudelma_canvas::panel_room(
            &pane.scene,
            crate::canvas::canvas_style(),
            self.panel_edited(),
            self.pane_zoom(),
        );
        let panel = room.map_or(0.0, |area| {
            (area.width * self.pane_zoom()).ceil() + style::scroll_gutter()
        });
        let window = self.window_now.size.width.max(style::WINDOW_MIN.width);
        // The pane's one rule, and the sidebar while it is open: it has no
        // rule of its own (visual-system.md, The sidebar).
        let column = if self.sidebar_open {
            style::RIGHT_COLUMN_WIDTH
        } else {
            0.0
        };
        let beside = window - column - style::RULE - style::CANVAS_MIN;
        panel.min((window / 2.0).floor()).min(beside).max(style::PANE_MIN)
    }

    /// Says in the status line what the arrow keys do when they reach the
    /// pane itself: they scroll the panel, where there is more of it than
    /// fits, and in Edit they move what is selected. Takes that back when the
    /// keys leave (panels.md, The Panel pane, Scrolling).
    pub(crate) fn hint_at_the_pane(&mut self) {
        let hint = if self.arrows_scroll_the_pane() && self.pane_scrolls() {
            Some(CanvasHint::Panel)
        } else if self.arrows_move_the_selection() {
            Some(CanvasHint::Selected)
        } else {
            None
        };
        let ours = [Some(CanvasHint::Panel), Some(CanvasHint::Selected)];
        if hint.is_some() || ours.contains(&self.alerts.canvas_hint) {
            self.alerts.canvas_hint = hint;
        }
    }

    /// Takes the line back once the arrow keys do something else.
    pub(super) fn end_the_panes_hint(&mut self) {
        let holds = match self.alerts.canvas_hint {
            Some(CanvasHint::Panel) => self.arrows_scroll_the_pane(),
            Some(CanvasHint::Selected) => self.arrows_move_the_selection(),
            Some(CanvasHint::Module | CanvasHint::Control) | None => return,
        };
        if !holds {
            self.alerts.canvas_hint = None;
        }
    }

    /// True while the pane itself has the keys: no control, and in Edit no
    /// item, has them, and none is selected that the arrows would move.
    fn arrows_scroll_the_pane(&self) -> bool {
        let edit = &self.session.pane.edit;
        let bare = self.a11y.focus_in(View::Pane).is_none() && edit.arrows_scroll();
        bare && self.pane_open && self.view_has_focus(View::Pane)
    }

    /// True while the pane itself has the keys in Edit, and items are
    /// selected, which the arrows move.
    fn arrows_move_the_selection(&self) -> bool {
        let bare = self.panel_edited() && self.session.pane.edit.focus().is_none();
        bare && !self.session.pane.edit.arrows_scroll() && self.view_has_focus(View::Pane)
    }

    /// True while the panel is larger than the part of the pane it shows in.
    fn pane_scrolls(&self) -> bool {
        let Some(pane) = self.window_now.pane else { return false };
        let (zoom, gutter) = (pane.camera.zoom, style::scroll_gutter());
        let style = crate::canvas::canvas_style();
        let room = kudelma_canvas::panel_room(&self.session.pane.scene, style, self.panel_edited(), zoom);
        let Some(area) = room else { return false };
        area.width * zoom > pane.bounds.width - gutter || area.height * zoom > pane.bounds.height - gutter
    }

    /// Adds the pane's panel, while it is open, for its slot in the window's
    /// root panel (`chrome.rs`).
    pub(crate) fn pane_panel(&self, view: &mut kudelma_ui::View) {
        if !self.pane_open {
            return;
        }
        let model = Model {
            title: self.pane_title(),
            header: self.header_model(),
            empty: self.pane_empty(),
        };
        view.panel_with(surface_id(), Layer::Panels, model, build);
    }

    /// Tab into the pane from a part outside it: on its first stop, or its
    /// last when `back`. `None` while the pane is closed.
    pub(crate) fn tab_to_pane(&self, back: bool) -> Option<TabStep<Message>> {
        self.pane_open.then_some(TabStep::Send(Message::EnterPane { back }))
    }

    /// Carries out [`Message::EnterPane`]: the pane's first stop, its Edit
    /// toggle, takes the keys, or its last when `back`.
    pub(crate) fn enter_pane(&mut self, back: bool) -> bool {
        if !self.pane_open {
            return false;
        }
        match self.pane_stops().last().filter(|_| back) {
            Some(last) => self.focus_pane(Some(last.clone())),
            None => {
                let header = self.header_stops();
                let stop = if back { header.last() } else { header.first() };
                self.note_the_canvas_left();
                self.effect(Effects::focus(stop.cloned().unwrap_or_else(edit::edit_id)));
            }
        }
        true
    }

    /// What Tab goes through inside the pane's panel: its controls, or in
    /// Edit its items and its grip.
    fn pane_stops(&self) -> Vec<Stop> {
        let pane = &self.session.pane;
        if self.panel_edited() {
            pane.edit.stops().into_iter().map(Stop::Edit).collect()
        } else {
            pane.controls().into_iter().map(Stop::Control).collect()
        }
    }

    /// What has the focus inside the pane's panel. `None` for the pane
    /// itself.
    fn pane_stop(&self) -> Option<Stop> {
        if self.panel_edited() {
            self.session.pane.edit.focus().cloned().map(Stop::Edit)
        } else {
            self.a11y.focus_in(View::Pane).map(Stop::Control)
        }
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

    /// Gives the pane the keys: `stop`, or with none the pane itself. The
    /// canvas is left as it was, for Escape to go back to.
    fn focus_pane(&mut self, stop: Option<Stop>) {
        self.note_the_canvas_left();
        self.session.outline.focus_port = None;
        let control = match stop {
            Some(Stop::Edit(stop)) => return self.focus_edit(Some(stop)),
            None if self.panel_edited() => return self.focus_edit(None),
            Some(Stop::Control(control)) => Some(control),
            None => None,
        };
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

    /// Ctrl+Tab into the pane: on what it last had the keys on, on its first
    /// control or item, or on the pane itself while it has none.
    pub(crate) fn focus_pane_region(&mut self) {
        let stops = self.pane_stops();
        let last = if self.panel_edited() {
            self.pane_stop()
        } else {
            self.session.pane.last.map(Stop::Control)
        };
        let last = last.filter(|last| stops.contains(last));
        self.focus_pane(last.or_else(|| stops.first().cloned()));
    }

    /// Tab from what the pane's keys are on, as its own Tab goes: to the next
    /// control or item, and past either end out of the panel.
    pub(crate) fn tab_in_pane(&mut self, back: bool) {
        let stops = self.pane_stops();
        let focused = self.pane_stop();
        let at = stops.iter().position(|stop| Some(stop) == focused.as_ref());
        let next = match (at, back) {
            (None, false) => stops.first(),
            (None, true) => None,
            (Some(at), false) => stops.get(at + 1),
            (Some(at), true) => at.checked_sub(1).and_then(|at| stops.get(at)),
        };
        match next {
            Some(stop) => self.focus_pane(Some(stop.clone())),
            None => self.tab_out_of_pane(back),
        }
    }

    /// Tab past the pane's last stop, to the right column's tab list, or
    /// Shift+Tab (`back`) past its panel's first, to the header's last
    /// button.
    pub(crate) fn tab_out_of_pane(&mut self, back: bool) {
        if back && let Some(button) = self.header_stops().last() {
            self.effect(Effects::focus(button.clone()));
            return;
        }
        match self.tab_after_pane() {
            TabStep::To(stop) => self.effect(Effects::focus(stop)),
            TabStep::Leave => self.effect(Effects::unfocus()),
            TabStep::Send(message) => self.post(message),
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
    let mut first = vec![title];
    first.extend(menu::first_row(&model.header));
    let first = Element::row(first)
        .spacing(style::SPACE_GAP)
        .align_y(Align::Center)
        .width(Length::FILL);
    let mut rows = vec![first];
    if model.header.editing {
        let second = Element::row(menu::second_row(&model.header))
            .spacing(style::SPACE_GAP)
            .wrap()
            .width(Length::FILL);
        rows.push(second);
    }
    let header = Element::column(rows)
        .spacing(style::SPACE_GAP)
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
