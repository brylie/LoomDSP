//! A canvas that shows one panel and nothing else (panels.md, The Panel
//! pane).
//!
//! Its scene is a panel scene ([`Scene::panel`]): one tile, whose header and
//! card are not drawn and which holds no port. Its widgets work as they do
//! on a tile, by the code the canvas uses. What is the canvas's own is off:
//! the pointer moves no tile and selects none, opens no menu and no
//! browser, and neither zooms nor drags the view, and a key that acts on a
//! tile or on the patch does nothing.
//!
//! The host sets the zoom ([`CanvasModel::panel_zoom`]). The view starts at
//! the panel's top left corner, with the room round it, and scrolls, both
//! ways, to the end of that room.

use super::*;

/// How far one step of a mouse wheel scrolls a panel, in logical pixels.
const WHEEL_STEP: f32 = 48.0;

impl CanvasModel<'_> {
    /// True when this shows one panel.
    pub(super) fn is_panel(&self) -> bool {
        self.scene.panel_area().is_some()
    }

    /// Brings the camera to the panel's zoom and into its area. Returns
    /// whether it moved. It does nothing on a patch's canvas.
    pub(super) fn hold_panel(&self, state: &mut CanvasInput, size: Size) -> bool {
        let Some(area) = self.panel_room(self.panel_zoom) else {
            return false;
        };
        let before = state.camera;
        let zoom = self.panel_zoom;
        // The room round the panel is in screen pixels, so its corner moves
        // in the world with the zoom, and the view moves with it.
        let corner = self.panel_room(before.zoom).unwrap_or(area).position();
        let origin = before.origin + (area.position() - corner);
        // The last place an axis can start: the panel's far edge at the
        // view's, or its near edge when all of it fits.
        // The larger view's grid keeps its own size, so it stands in the
        // middle of the room it does not fill.
        let centred = self.larger_grid().is_some();
        let hold = |origin: f32, start: f32, length: f32, room: f32| {
            let spare = room / zoom - length;
            if centred && spare > 0.0 {
                // On a whole pixel, so its cells and marks have clean edges.
                return ((start - spare * 0.5) * zoom).round() / zoom;
            }
            origin.clamp(start, start + (-spare).max(0.0))
        };
        state.camera = Camera {
            origin: Point::new(
                hold(origin.x, area.x, area.width, size.width),
                hold(origin.y, area.y, area.height, size.height),
            ),
            zoom,
        };
        state.camera != before
    }

    /// Takes the view's new `size` and keeps the camera at the panel's zoom
    /// and in its area. A panel's host hears when its view moves or changes
    /// size, as when the host set another zoom and the pane grew with it,
    /// so what it places over the panel, such as an expose drag's outline,
    /// follows. Edit and Play both start each event here.
    pub(super) fn follow_view(&self, state: &mut CanvasInput, size: Size, out: &mut Reaction) {
        let resized = state.size != size;
        state.size = size;
        let held = self.hold_panel(state, size);
        if held {
            out.redraw();
        }
        if held || (resized && self.is_panel()) {
            self.emit(out, CanvasEvent::Camera(state.camera));
        }
    }

    /// Shows the panel from its top left corner, with the room round it.
    /// Returns false on a patch's canvas.
    pub(super) fn frame_panel(&self, state: &mut CanvasInput) -> bool {
        let Some(room) = self.panel_room(self.panel_zoom) else {
            return false;
        };
        state.camera = Camera {
            origin: room.position(),
            zoom: self.panel_zoom,
        };
        true
    }

    /// Ends what is held on a panel when another takes its place. On
    /// another level of the patch, a held button, a drag, and an arrow key's
    /// group end, and the host hears it. In another patch the old panel's
    /// modules are gone, so they are only forgotten. It does nothing on a
    /// patch's canvas.
    pub(super) fn leave_panel(&self, state: &mut CanvasInput, another_patch: bool, out: &mut Reaction) {
        if !self.is_panel() || state.level_key.is_none() {
            return;
        }
        if another_patch {
            state.key_holds = Default::default();
        } else {
            self.release_pointer_hold(state, out);
            self.release_every_key_hold(state, out);
            self.end_gestures(state, out);
            self.end_edit_group(out, true);
        }
        state.interaction = Interaction::Idle;
        state.hover = None;
    }

    /// Scrolls the panel by a wheel or a trackpad.
    pub(super) fn scroll_panel(
        &self,
        state: &mut CanvasInput,
        delta: ScrollDelta,
        screen: Point,
        size: Size,
        now: Instant,
        out: &mut Reaction,
    ) {
        let delta = match delta {
            // A wheel with Shift held scrolls sideways.
            ScrollDelta::Lines { x, y } if state.modifiers.shift && x == 0.0 => Vector::new(y, 0.0) * WHEEL_STEP,
            ScrollDelta::Lines { x, y } => Vector::new(x, y) * WHEEL_STEP,
            ScrollDelta::Pixels { x, y } => Vector::new(x, y),
        };
        if self.scroll_panel_by(state, Vector::new(-delta.x, -delta.y), size, out) {
            let world = state.camera.to_world(screen);
            state.cursor = Some(world);
            state.hover_text.restart(now);
            state.hover = Some(self.hit(state, world));
        }
        out.take();
    }

    /// A press on the panel itself, with the left button: a meter's clip
    /// light clears on release, and a second press on a meter resets it, as
    /// on a tile. Anywhere else it does nothing.
    pub(super) fn press_panel(
        &self,
        state: &mut CanvasInput,
        world: Point,
        screen: Point,
        now: Instant,
        out: &mut Reaction,
    ) {
        let last = state.last_meter_click.take();
        let Some((module, widget)) =
            (self.scene.modules().iter()).find_map(|tile| Some((tile, tile.clip_meter_at(world)?)))
        else {
            return;
        };
        let again = last.is_some_and(|(at, id, meter, point)| {
            (id, meter) == (module.id, widget) && double_click(Some((at, point)), screen, now)
        });
        if again {
            self.emit(
                out,
                CanvasEvent::ResetMeter {
                    module: module.id,
                    widget,
                },
            );
            return;
        }
        state.last_meter_click = Some((now, module.id, widget, screen));
        if let Some(widget) = module.clip_light_at(world) {
            self.begin(
                state,
                Interaction::Moving {
                    ids: Vec::new(),
                    start: world,
                    applied: Vector::ZERO,
                    click: Some(ChoiceClick::ClearClip(module.id, widget)),
                },
                out,
            );
        }
    }

    /// A right press on a panel: on a meter with a clip light it asks for the
    /// meter's menu, and elsewhere it does nothing.
    pub(super) fn open_meter_menu(&self, world: Point, screen: Point, bounds: Rect, out: &mut Reaction) {
        let meter = (self.scene.modules().iter()).find_map(|tile| Some((tile.id, tile.clip_meter_at(world)?)));
        if let Some((module, widget)) = meter {
            self.emit(
                out,
                CanvasEvent::MeterMenu {
                    module,
                    widget,
                    at: Point::new(bounds.x + screen.x, bounds.y + screen.y),
                },
            );
        }
    }

    /// Where Tab goes on a panel from its focused control: the first control
    /// from nothing. Past either end, and back from nothing, it leaves the
    /// panel.
    pub(super) fn tab_into_panel(&self, state: &mut CanvasInput, back: bool, out: &mut Reaction) {
        let first = (state.focus.control().is_none() && !back)
            .then(|| self.scene.modules().first())
            .flatten()
            .and_then(|tile| Some((tile.id, super::panel_input::next_focus(&tile.panel, None, false)?)));
        match first {
            Some((module, widget)) => {
                state.focus.set(module, widget, true);
                state.focus_first = true;
            }
            None => {
                state.focus.clear();
                self.emit(out, CanvasEvent::TabOut { back });
            }
        }
    }
}

#[cfg(test)]
pub(super) mod tests;
