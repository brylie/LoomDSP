//! Pointer and keyboard events: what each press, drag, and key does.

use super::*;

impl CanvasModel<'_> {
    /// The first state for a still image: as if the user had framed the
    /// view, focused a control with Tab, moved the pointer, pinned a badge,
    /// and started a drag, in that order.
    pub(super) fn still_state(&self, still: Still, now: Instant) -> CanvasInput {
        let mut state = CanvasInput {
            camera: still.camera,
            size: still.size,
            // Already framed, so the first redraw keeps this camera.
            framed_key: Some(self.frame_key),
            level_key: Some(self.level_key),
            // Focus as after a Tab press, so the ring and the value show.
            focus: still.focus.map_or(focus::FocusState::None, |(module, widget)| {
                focus::FocusState::at(module, widget, true, focus::FocusMode::Browse)
            }),
            pinned: still.pinned,
            ..CanvasInput::default()
        };
        state
            .focus
            .set_face_handle(still.handle.map(|handle| focus::FaceFocus { handle, grab: false }));
        state
            .focus
            .set_grid_cell(still.cell.map(|(lane, step)| focus::GridFocus {
                lane,
                step,
                grab: false,
            }));
        if let Some(part) = still.curve {
            state
                .focus
                .set_curve_part(Some(focus::CurveFocus { part, grab: false }));
        }
        if still.open
            && let Some((module, widget)) = still.focus
            && matches!(self.widget_kind(module, widget), Some(WidgetViewKind::Select { .. }))
        {
            self.open_select(&mut state, module, widget);
        }
        if let Some(world) = still.pointer {
            state.cursor = Some(world);
            state.hover = Some(self.hit(&state, world));
        }
        state.interaction = match still.drag {
            Some(StillDrag::Wire { from, pulled }) => Interaction::Wiring { from, pulled },
            Some(StillDrag::Depth(module, widget)) => {
                let drag = self.value_drag(module, widget, state.camera.zoom);
                Interaction::Depth {
                    module,
                    widget,
                    part: ControlPart::Main,
                    drag,
                    last: still.pointer.map_or(0.0, |p| drag.along(state.camera.to_screen(p))),
                }
            }
            None => Interaction::Idle,
        };
        if still.hover_text {
            // Start the wait in the past, so the text is due now and shows
            // in the first frame. One frame cannot wait for the delay.
            let choice = self.hover_choice(&state);
            state.hover_text.rest(choice.map(|(target, _)| target), now);
            state
                .hover_text
                .set_from_pointer(choice.is_some_and(|(_, from_pointer)| from_pointer));
            state.hover_text.tick(now + crate::hover::HOVER_DELAY);
        }
        state
    }

    /// True when `event` is a key that something outside the canvas owns:
    /// the cable jump list, the matrix, or a text field (the app's focus
    /// policy). The canvas, in tiles or in icons view, leaves it alone.
    pub(super) fn keys_elsewhere(&self, event: Option<&Event>) -> bool {
        match event {
            Some(Event::Key(KeyEvent::Pressed { key, modifiers, .. })) => {
                (self.focus_policy.jump_keyboard
                    && *modifiers == Modifiers::NONE
                    && matches!(key, Key::Up | Key::Down | Key::Enter | Key::Escape))
                    || (self.focus_policy.matrix_keyboard && !modifiers.shortcut())
                    || (self.focus_policy.text_field_keys
                        && (!matches!(key, Key::Tab)
                            || self.focus_policy.text_field_keeps_tab[usize::from(modifiers.shift)]))
            }
            _ => false,
        }
    }

    /// Handles one event: everything but hover text.
    pub(super) fn handle(
        &self,
        state: &mut CanvasInput,
        event: Option<&Event>,
        pointer: Option<Point>,
        bounds: Rect,
        now: Instant,
        out: &mut Reaction,
    ) {
        let over = pointer.is_some_and(|at| bounds.contains(at));
        let screen = relative(pointer, bounds);
        self.follow_view(state, bounds.size(), out);

        if self.keys_elsewhere(event) {
            self.leave_keys(state, out);
            return;
        }

        if !self.focus_policy.interactive {
            // Modifiers still count, so Shift held while the pop-up closes
            // is known on the next click.
            if let Some(Event::Key(KeyEvent::ModifiersChanged(modifiers))) = event {
                state.set_modifiers(*modifiers, now);
            }
            // A pop-up has the keys. Nothing may stay held or half dragged
            // behind it. This runs on any event, redraws too, because the
            // pop-up takes the pointer and key events before the canvas
            // sees them. Each step does nothing once nothing is held.
            self.release_pointer_hold(state, out);
            self.release_every_key_hold(state, out);
            self.end_gestures(state, out);
            self.end_edit_group(out, false);
            state.interaction = Interaction::Idle;
            state.map_press = None;
            state.focus.close_typing();
            // Only what the window itself reports goes on from here. `None`
            // is most often a window event with no meaning to the canvas,
            // so it goes on as far as the focus check below.
            if !matches!(event, Some(Event::Redraw | Event::WindowUnfocused) | None) {
                return;
            }
        }

        // A list, field, or grab whose control has gone is closed first, so
        // the event still does its normal work.
        self.reconcile_focus(state);
        // Something that means nothing to the canvas ends here.
        let Some(event) = event else {
            return;
        };
        // Escape hides hover text that shows, and does nothing else: the
        // pointer, the focus, and the selection stay. With no text showing
        // it goes where it went before (ui-layer.md, section 5, rule 11;
        // WCAG 2.2, SC 1.4.13, Dismissible).
        if matches!(event, Event::Key(KeyEvent::Pressed { key: Key::Escape, modifiers, .. }) if !modifiers.shortcut())
            && state.hover_text.dismiss()
        {
            out.redraw();
            out.take();
            return;
        }
        if matches!(event, Event::Key(KeyEvent::Pressed { key: Key::Tab, modifiers, .. }) if modifiers.control) {
            return;
        }
        // An open list comes before every other use of the pointer.
        if self.select_popup_event(state, event, pointer, bounds, now, out) {
            return;
        }
        if matches!(event, Event::Redraw) && self.focus_policy.interactive {
            self.edit_typed_request(state, out);
        }
        if self.typed_field_event(state, event, bounds, screen, out) {
            return;
        }
        if self.focus_policy.interactive && self.map_event(state, event, pointer, bounds, out) {
            return;
        }

        match event {
            // Escape during a value drag puts it back (SC 2.5.2).
            Event::Key(KeyEvent::Pressed { key: Key::Escape, .. }) if state.interaction.cancels_back() => {
                self.cancel_drag(state, out);
            }
            Event::Key(KeyEvent::Pressed { key: Key::Escape, .. })
                if matches!(
                    state.interaction,
                    Interaction::Wiring { .. } | Interaction::Expose { .. }
                ) =>
            {
                // Escape is the one cancel the player asked for, so the app
                // says it.
                if let Interaction::Expose { moved: true, .. } = state.interaction {
                    self.emit(out, CanvasEvent::ExposeCancel { escape: true });
                    state.interaction = Interaction::Idle;
                }
                self.end_gestures(state, out);
                self.end_edit_group(out, false);
                out.redraw();
                out.take();
            }
            Event::Redraw => {
                let new_frame = state.framed_key != Some(self.frame_key);
                if let EditGroupView::Open { due } = self.edit_group
                    && now >= due
                {
                    self.emit(out, CanvasEvent::EditGroupDue { at: now });
                }
                if state
                    .browser_key
                    .replace(self.browser_key)
                    .is_some_and(|key| key != self.browser_key)
                {
                    let centre = Point::new(bounds.width / 2.0, bounds.height / 2.0);
                    self.open_browser(
                        BrowserPlacement::Toolbar(state.camera.visible(bounds.size())),
                        centre,
                        bounds,
                        out,
                    );
                }
                // The selection can change from outside the canvas: a
                // screen reader's Click on another tile, say. Focus lives
                // only on the one selected tile, so focus left on another
                // is dropped now, and what the canvas reports as focused
                // stays true. An open list stays with its control, as on a
                // key press, and the new selection is not taken as seen
                // until the list closes, so the first redraw after that
                // drops the focus.
                let same = state
                    .selection_seen
                    .as_ref()
                    .is_some_and(|seen| seen.iter().eq(self.selection.iter()));
                if !same && state.focus.popup().is_none() {
                    let first = state.selection_seen.is_none();
                    state.selection_seen = Some(self.selection.iter().copied().collect());
                    let elsewhere = state
                        .focus
                        .control()
                        .is_some_and(|(module, _)| self.selection.len() != 1 || !self.selection.contains(&module));
                    if !first && elsewhere {
                        state.focus.clear();
                        out.redraw();
                    }
                }
                let new_level = state.level_key != Some(self.level_key);
                if (new_frame || new_level) && bounds.width > 0.0 {
                    // A grid's or a crossing grid's press held on a patch's
                    // canvas ends as a drag cut off, so no edit reaches a
                    // module of the new patch or level with the same ID. A
                    // panel's ends in `leave_panel`.
                    if !self.is_panel()
                        && matches!(state.interaction, Interaction::Grid { .. } | Interaction::Crossing(_))
                    {
                        self.end_gestures(state, out);
                    }
                    self.leave_panel(state, new_frame, out);
                    // A new patch frames as always. A new level takes the
                    // camera it had, and frames on its first visit.
                    match self.level_camera.filter(|_| !new_frame) {
                        Some(camera) => {
                            state.camera = camera;
                            state.fitted = None;
                        }
                        None => {
                            self.frame(state, bounds.size());
                            state.fitted = Some(bounds.size());
                        }
                    }
                    state.framed_key = Some(self.frame_key);
                    state.level_key = Some(self.level_key);
                    state.focus.clear();
                    // A new frame key means a new patch: its lights have to
                    // be reported again, even if the list looks the same.
                    state.reported_lights = None;
                    state.reported_controls = None;
                    state.reported_full_traces = None;
                    state.animation = None;
                    // Module IDs repeat between patches, so an old pin could
                    // land on an unrelated output.
                    state.pinned = None;
                    out.redraw();
                    self.emit(out, CanvasEvent::Camera(state.camera));
                }
                self.relocate_hidden_focus(state);
                // A focus request waits while something else has the
                // input: the app would drop the events it makes, and the
                // request would be used up. It is applied on the first
                // redraw after the canvas has the input again. It comes
                // after a new level or patch is framed, since that clears
                // the focus, and waits while that framing waits for the
                // canvas to have a width.
                let reset_waits = (new_frame || new_level) && bounds.width <= 0.0;
                let (centre_key, centre) = self.centre_request;
                if !reset_waits
                    && state.centre_key.replace(centre_key) != Some(centre_key)
                    && let Some(world) = centre
                {
                    state.animation = None;
                    state.camera.centre(world, bounds.size());
                    self.emit(out, CanvasEvent::Camera(state.camera));
                    out.redraw();
                }
                let (focus_key, focus_control) = self.focus_request;
                if reset_waits {
                    // The first key is noted even so, as the one a later
                    // request is told from. A key already noted is kept,
                    // so a request made while waiting still lands.
                    state.focus_key.get_or_insert(focus_key);
                } else if self.focus_policy.interactive
                    && state
                        .focus_key
                        .replace(focus_key)
                        .map_or(std::mem::take(&mut state.takes_standing_focus), |key| key != focus_key)
                {
                    match focus_control {
                        Some((module, widget)) => {
                            let can_focus = self
                                .scene
                                .module(module)
                                .is_some_and(|tile| super::panel_input::focusable(&tile.panel).contains(&widget));
                            if can_focus {
                                // As a press on the control does: its tile is
                                // the one selected, so the keys reach it and
                                // the inspector follows.
                                self.select_for_edit(module, out);
                                state.focus.set(module, widget, true);
                                // A Focus on a handle's slider picks the
                                // handle inside its face.
                                if let Some(handle) = self.focus_handle {
                                    state
                                        .focus
                                        .set_face_handle(Some(super::focus::FaceFocus { handle, grab: false }));
                                }
                                // A Focus on a cell of a step grid puts
                                // the keys inside on that cell.
                                // A Focus on a curve's point or segment
                                // selects it.
                                if let Some(part) = self.focus_curve {
                                    state
                                        .focus
                                        .set_curve_part(Some(super::focus::CurveFocus { part, grab: false }));
                                }
                                if let Some((lane, step)) = self.focus_cell {
                                    state.focus.set_grid_cell(Some(super::focus::GridFocus {
                                        lane,
                                        step,
                                        grab: false,
                                    }));
                                    // The cell menu's "Set value…" opens
                                    // the field on it.
                                    if self.focus_typing {
                                        self.open_cell_field(state, (module, widget), (lane, step));
                                    }
                                }
                                if self.focus_add_step {
                                    state.focus.set_add_step();
                                }
                                // A Focus on a key of a Keys widget puts
                                // the keyboard on that key.
                                if let Some(key) = self.focus_piano {
                                    state.focus.set_piano_key(key);
                                    state.keys_last.insert((module, widget), key);
                                }
                                // Asked for from outside, as a key moves
                                // it: the camera shows it.
                                state.keyed = true;
                                state.show_cell = true;
                                out.redraw();
                            }
                        }
                        // A request for no control lets go of the keyboard,
                        // selecting nothing, as when the app's other part
                        // takes it (a screen reader focusing the stats bar).
                        None => {
                            if state.focus.control().is_some() {
                                state.focus.clear();
                                out.redraw();
                            }
                        }
                    }
                }
                let (list_key, list) = self.list_request;
                if reset_waits {
                    state.list_key.get_or_insert(list_key);
                } else if self.focus_policy.interactive
                    && state.list_key.replace(list_key).is_some_and(|key| key != list_key)
                    && let Some(request) = list
                {
                    self.list_requested(state, request, out);
                }
                if self.animate {
                    let (start, base) = *state.animation.get_or_insert((now, state.camera));
                    let t = (now - start).as_secs_f32();
                    state.camera = animated(base, bounds.size(), t);
                    out.redraw();
                } else if let Some((_, base)) = state.animation.take() {
                    state.camera = base;
                    out.redraw();
                }
                // While the measuring animation moves the camera, what is on
                // screen is reported once it ends, as `frame` says.
                if !self.animate {
                    let full_tile = state.full_tile(self);
                    let lights = visible_lights(self.scene, &state.camera, bounds.size(), full_tile);
                    if state.reported_lights.as_ref() != Some(&lights) {
                        state.reported_lights = Some(lights.clone());
                        self.emit(out, CanvasEvent::VisibleDisplays(lights));
                    }
                    let controls = visible_controls(self.scene, &state.camera, bounds.size(), full_tile);
                    if state.reported_controls.as_ref() != Some(&controls) {
                        state.reported_controls = Some(controls.clone());
                        self.emit(out, CanvasEvent::VisibleControls(controls));
                    }
                    // Traces come in full while any tile draws at Full: each
                    // tile then draws its own step from them.
                    let full = detail(state.camera.zoom) == Detail::Full || full_tile.is_some();
                    if state.reported_full_traces.replace(full) != Some(full) {
                        self.emit(out, CanvasEvent::TraceDetail(full));
                    }
                }
            }
            Event::Key(KeyEvent::ModifiersChanged(modifiers)) => {
                state.set_modifiers(*modifiers, now);
                // A point's drag shows the snap grid while the key is held.
                if let Interaction::Curve {
                    drag: super::curve_input::CurveDrag::Point { .. },
                    ..
                } = state.interaction
                {
                    out.redraw();
                }
            }
            Event::Key(KeyEvent::Pressed {
                key,
                modifiers,
                repeat,
                text,
                ..
            }) if self.focus_keys(
                state,
                super::panel_input::KeyPress {
                    key,
                    modifiers: *modifiers,
                    text: text.as_deref(),
                    repeat: *repeat,
                },
                now,
                out,
            ) => {}
            Event::Key(KeyEvent::Released { key, .. }) => {
                self.release_key(state, key, now, out);
            }
            // A panel alone takes a paste and does nothing with it, so the
            // key never goes on to the patch's canvas. Every other key is
            // left for the window.
            // A panel alone has no tile menu, except a larger view's menu of
            // the point or cell its keys are on (panel-widgets.md, Larger
            // view), which the arm below opens.
            Event::Key(KeyEvent::Pressed { key, modifiers, .. })
                if self.is_panel() && !(self.larger && key.opens_menu(*modifiers)) =>
            {
                if modifiers.shortcut() && matches!(key, Key::Character(c) if c.eq_ignore_ascii_case(&'v')) {
                    out.take();
                }
            }
            // Paste works with the pointer anywhere in the window. Only the
            // canvas knows where the pointer is in the patch, and where the
            // view's centre is.
            Event::Key(KeyEvent::Pressed {
                key: Key::Character(c),
                modifiers,
                ..
            }) if modifiers.shortcut() && c.eq_ignore_ascii_case(&'v') => {
                let at = screen
                    .filter(|_| over)
                    .unwrap_or(Point::new(bounds.width / 2.0, bounds.height / 2.0));
                self.emit(
                    out,
                    CanvasEvent::Paste {
                        world: state.camera.to_world(at),
                    },
                );
                out.take();
            }
            Event::Key(KeyEvent::Pressed {
                key,
                modifiers,
                repeat: false,
                ..
            }) if *key == crate::shortcuts::ADD.key
                && modifiers.none()
                && let Some(at) = screen.filter(|_| over) =>
            {
                self.open_browser(BrowserPlacement::Pointer(state.camera.to_world(at)), at, bounds, out);
                out.take();
            }
            // The menu key, Shift+F10, or Alt+Enter opens the tile menu, as
            // a right-click on the tile does (ui-layer.md, section 6, rules 8
            // and 13). It acts on the focused control's tile or the selected
            // tile, not on what the pointer is over, so it needs no pointer
            // on the canvas.
            Event::Key(KeyEvent::Pressed { key, modifiers, .. }) if key.opens_menu(*modifiers) => {
                if self.open_tile_menu_by_key(state, bounds, out) {
                    out.take();
                }
            }
            // The zoom keys work while the pointer is over the canvas, and
            // wherever it is while the canvas holds the keys, or a shortcut
            // the focused part left reaches it (visual-system.md, Zoom from
            // the keyboard).
            Event::Key(KeyEvent::Pressed { key, modifiers, .. }) if let Some(zoom) = zoom_key(key, *modifiers) => {
                match zoom {
                    ZoomKey::Frame => {
                        // A patch that does not fit at the Reduced step is
                        // shown in icons view (zoom-to-icons.md).
                        if !self.frame_into_icons(state, bounds, now, out)
                            && let Some(world) = self.scene.bounds()
                        {
                            state.camera.frame(world, bounds.size());
                        }
                    }
                    ZoomKey::Actual | ZoomKey::In | ZoomKey::Out => {
                        let at = self.zoom_anchor(state, screen.filter(|_| over), bounds);
                        match zoom {
                            ZoomKey::Actual => state.camera.zoom_to(at, 1.0),
                            ZoomKey::In => state.camera.zoom_at(at, ZOOM_STEP),
                            _ => state.camera.zoom_at(at, 1.0 / ZOOM_STEP),
                        }
                    }
                }
                out.redraw();
                self.emit(out, CanvasEvent::Camera(state.camera));
                out.take();
            }
            Event::Key(KeyEvent::Pressed { key, modifiers, .. }) if over => match *key {
                Key::Delete | Key::Backspace if !self.selection.is_empty() => {
                    self.emit(out, CanvasEvent::Delete(self.selection.iter().copied().collect()));
                    out.take();
                }
                Key::Character('a') if modifiers.shortcut() => {
                    let all = self.scene.modules().iter().map(|m| m.id).collect();
                    self.emit(out, CanvasEvent::Select(all));
                    out.take();
                }
                _ => {}
            },
            Event::Pointer(PointerEvent::Scrolled(delta)) if over => {
                let Some(screen) = screen else { return };
                // Shift and the wheel over a grid that can scroll scrolls
                // it, on a patch's canvas and in the Panel pane.
                if self.grid_wheel(state, *delta, state.camera.to_world(screen), out) {
                    out.redraw();
                    return;
                }
                if self.is_panel() {
                    self.scroll_panel(state, *delta, screen, bounds.size(), now, out);
                    return;
                }
                match *delta {
                    // A mouse wheel zooms.
                    ScrollDelta::Lines { y, .. } => {
                        state.camera.zoom_at(screen, ZOOM_STEP.powf(y));
                    }
                    // A trackpad pans, or zooms with Ctrl or Cmd held.
                    ScrollDelta::Pixels { x, y } => {
                        if state.modifiers.shortcut() || state.modifiers.control {
                            state.camera.zoom_at(screen, (y * 0.01).exp());
                        } else {
                            state.camera.pan(Vector::new(x, y));
                        }
                    }
                }
                state.cursor = Some(state.camera.to_world(screen));
                // The view moved under the pointer: hover text hides, and
                // shows again only after the pointer rests anew.
                state.hover_text.restart(now);
                state.hover = Some(self.hit(state, state.camera.to_world(screen)));
                // Each wheel event is one step of a zoom or a trackpad pan,
                // and nothing marks its end, so each one reports the view.
                self.emit(out, CanvasEvent::Camera(state.camera));
                out.redraw();
                out.take();
            }
            // A press elsewhere in the window, such as an inspector field,
            // takes the keys from the canvas, so a digit never opens a field
            // on a control the player has left.
            Event::Pointer(PointerEvent::Pressed(_)) if !over => {
                state.focus.clear();
                state.last_grid_click = None;
            }
            Event::Pointer(PointerEvent::Pressed(button)) if over => {
                let Some(screen) = screen else { return };
                if self.focus_policy.matrix_keyboard || self.focus_policy.jump_keyboard {
                    self.emit(out, CanvasEvent::PointerDown);
                }
                // A second button must end a hold. Replacing the interaction
                // without a release would leave a momentary gate high.
                self.release_pointer_hold(state, out);
                self.end_gestures(state, out);
                self.end_edit_group(out, false);
                let world = state.camera.to_world(screen);
                // A press anywhere but on a grid's cell ends a click's
                // double-click window: only a second press with nothing
                // between is a double-click. A press on a grid reads it.
                if *button != PointerButton::Left {
                    state.last_grid_click = None;
                }
                match button {
                    // A panel alone has no drag of the view, and only its
                    // meters have a menu.
                    PointerButton::Middle | PointerButton::Right if self.is_panel() => {
                        state.interaction = Interaction::Idle;
                        if *button == PointerButton::Right {
                            self.open_meter_menu(world, screen, bounds, out);
                        }
                    }
                    PointerButton::Middle => {
                        state.interaction = Interaction::Panning {
                            last: screen,
                            click: None,
                            start: state.camera,
                        };
                    }
                    PointerButton::Right => {
                        state.interaction = Interaction::Panning {
                            last: screen,
                            click: Some(screen),
                            start: state.camera,
                        };
                    }
                    PointerButton::Left => {
                        self.press(state, world, screen, bounds, now, out);
                    }
                    _ => {}
                }
                out.redraw();
                out.take();
            }
            Event::Pointer(PointerEvent::Moved) => {
                state.focus_first = false;
                // A move with no place is the pointer leaving the canvas's
                // view, as into a panel above it: it is over nothing now.
                let Some(screen) = screen else {
                    if state.hover.take().is_some() {
                        out.redraw();
                    }
                    return;
                };
                // A move onto shown hover text, or on the way to it, keeps
                // the hover on the text's target (ui-layer.md, section 5,
                // rule 11).
                if self.keeps_hover_text(state, pointer, bounds) {
                    return;
                }
                let world = state.camera.to_world(screen);
                let before = self.pointed_picture(state);
                state.cursor = Some(world);
                let hover = over.then(|| self.hit(state, world));
                let mut redraw = false;
                match &mut state.interaction {
                    Interaction::Panning { last, click, .. } => {
                        let delta = screen - *last;
                        *last = screen;
                        if click.is_some_and(|start| start.distance(screen) > CLICK_SLOP) {
                            *click = None;
                        }
                        state.camera.pan(delta);
                        redraw = true;
                    }
                    Interaction::Expose {
                        moved: false, frame, ..
                    } if *frame != self.frame_key => {
                        // Pressed in a patch that is gone: no drag starts.
                        state.interaction = Interaction::Idle;
                    }
                    Interaction::Expose {
                        module,
                        widgets,
                        start,
                        moved,
                        ..
                    } => {
                        // The same distance that starts a tile move.
                        let total = world - *start;
                        *moved |= total.x.abs() >= GRID / 2.0 || total.y.abs() >= GRID / 2.0;
                        if *moved {
                            let at =
                                (!state.outside_window).then(|| Point::new(bounds.x + screen.x, bounds.y + screen.y));
                            let (module, widgets) = (*module, widgets.clone());
                            self.emit(out, CanvasEvent::ExposeDrag { module, widgets, at });
                        }
                    }
                    Interaction::Moving {
                        ids, start, applied, ..
                    } => {
                        let total = world - *start;
                        let snapped = Vector::new((total.x / GRID).round() * GRID, (total.y / GRID).round() * GRID);
                        if snapped != *applied {
                            let delta = snapped - *applied;
                            *applied = snapped;
                            let ids = ids.clone();
                            // A drag on a panel alone moves nothing. It still
                            // cancels the click it started from.
                            if !self.is_panel() {
                                self.emit(out, CanvasEvent::Move { ids, delta });
                            }
                        }
                    }
                    Interaction::Resizing {
                        start,
                        original,
                        current,
                        minimum,
                        ..
                    } => {
                        let delta = world - *start;
                        let snap = |value: f32, min: f32| {
                            (value / GRID).round().clamp(min / GRID, (64.0_f32).max(min / GRID)) * GRID
                        };
                        let next = Size::new(
                            snap(original.width + delta.x, minimum.width),
                            snap(original.height + delta.y, minimum.height),
                        );
                        if *current != next {
                            *current = next;
                            redraw = true;
                        }
                    }
                    Interaction::Turning {
                        module,
                        widget,
                        drag,
                        last,
                        position,
                        still,
                    } => {
                        // A click's small shake must not change a number.
                        if still.is_some_and(|start| start.distance(screen) > CLICK_SLOP) {
                            *still = None;
                        }
                        let along = if still.is_some() { *last } else { drag.along(screen) };
                        let next = drag.moved(*position, along - *last, state.modifiers.shift);
                        *last = along;
                        if next != *position {
                            *position = next;
                            let event = CanvasEvent::SetControl {
                                module: *module,
                                widget: *widget,
                                part: ControlPart::Main,
                                position: next,
                            };
                            self.emit(out, event);
                        }
                    }
                    Interaction::Grid { .. } => self.drag_grid(state, screen, now, out),
                    Interaction::Curve { .. } => self.drag_curve(state, screen, out),
                    Interaction::Crossing(_) => self.drag_crossing(state, screen, out),
                    Interaction::GridBar(_) => {
                        let world = state.camera.to_world(screen);
                        self.drag_bar(state, world, out);
                    }
                    Interaction::Handle { .. } => self.move_handle(state, screen, out),
                    Interaction::Pad {
                        module,
                        widget,
                        throw,
                        last,
                        position,
                    } => {
                        let scale = if state.modifiers.shift { 0.1 } else { 1.0 } / *throw;
                        let moved = screen - *last;
                        *last = screen;
                        let next = (
                            (position.0 + moved.x * scale).clamp(0.0, 1.0),
                            (position.1 - moved.y * scale).clamp(0.0, 1.0),
                        );
                        let (module, widget, before) = (*module, *widget, *position);
                        *position = next;
                        self.set_pad(out, module, widget, before, next);
                    }
                    Interaction::Range {
                        module,
                        widget,
                        grab,
                        drag,
                        last,
                        position,
                    } => {
                        let along = drag.along(screen);
                        let delta = drag.delta(along - *last, state.modifiers.shift);
                        *last = along;
                        let (next_grab, low, high) = grab.moved(position.0, position.1, delta);
                        *grab = next_grab;
                        let (module, widget, before) = (*module, *widget, *position);
                        *position = (low, high);
                        self.set_pad(out, module, widget, before, (low, high));
                    }
                    Interaction::Depth {
                        module,
                        widget,
                        part,
                        drag,
                        last,
                    } => {
                        let along = drag.along(screen);
                        let moved = along - *last;
                        *last = along;
                        // The control's own drag scale: the way that raises
                        // the value raises the depth.
                        let delta = drag.delta(moved, state.modifiers.shift);
                        if delta != 0.0 {
                            let event = CanvasEvent::DragDepth {
                                module: *module,
                                widget: *widget,
                                part: *part,
                                pinned: self.pin(state),
                                delta,
                            };
                            self.emit(out, event);
                        }
                    }
                    Interaction::Holding { .. } | Interaction::Scrolling { .. } | Interaction::Idle => {}
                    Interaction::Playing { .. } => {
                        let world = state.camera.to_world(screen);
                        self.drag_key(state, world, out);
                    }
                    Interaction::Wiring { from, pulled } => {
                        if from.output && !*pulled && !state.outside_window {
                            let at = match hover {
                                Some(Hit::Port(target)) if target.output != from.output => self
                                    .scene
                                    .port_position(target)
                                    .map(|world| state.camera.to_screen(world))
                                    .map(|point| Point::new(bounds.x + point.x, bounds.y + point.y)),
                                _ => None,
                            }
                            .unwrap_or(Point::new(bounds.x + screen.x, bounds.y + screen.y));
                            self.assign_drag(*from, Some(at), state.camera, bounds, out);
                        }
                        redraw = true;
                    }
                    Interaction::Selecting { current, .. } => {
                        *current = world;
                        redraw = true;
                    }
                }
                if hover != state.hover {
                    state.hover = hover;
                    redraw = true;
                }
                // Its handles come and go with the pointer.
                redraw |= self.pointed_picture(state) != before;
                if redraw {
                    out.redraw();
                }
            }
            Event::Pointer(PointerEvent::Released(button)) => {
                // The left button is what started a hold or an expose drag.
                // Releasing another button, one that was already down, must
                // not end it.
                if *button != PointerButton::Left
                    && matches!(
                        state.interaction,
                        Interaction::Holding { .. }
                            | Interaction::Playing { .. }
                            | Interaction::Expose { .. }
                            | Interaction::Grid { .. }
                            | Interaction::GridBar(_)
                            | Interaction::Crossing(_)
                    )
                {
                    return;
                }
                // Only the right button's own release ends a right click. A
                // left button let go meanwhile must not open the menu.
                if *button != PointerButton::Right
                    && matches!(state.interaction, Interaction::Panning { click: Some(_), .. })
                {
                    return;
                }
                let interaction = std::mem::take(&mut state.interaction);
                let gesture = matches!(
                    interaction,
                    Interaction::Moving { .. }
                        | Interaction::Resizing { .. }
                        | Interaction::Crossing(_)
                        | Interaction::Turning { .. }
                        | Interaction::Pad { .. }
                        | Interaction::Handle { .. }
                        | Interaction::Range { .. }
                        | Interaction::Wiring { .. }
                        | Interaction::Depth { .. }
                );
                let world = screen.map(|s| state.camera.to_world(s));
                match interaction {
                    Interaction::Expose {
                        module,
                        widgets,
                        moved: true,
                        ..
                    } => {
                        let at = if state.outside_window { None } else { pointer };
                        self.emit(out, CanvasEvent::ExposeDrop { module, widgets, at });
                    }
                    // A press with the key and no drag does nothing.
                    Interaction::Expose { moved: false, .. } => {}
                    // A scrollbar's press ends with its release: a held
                    // arrow stops repeating.
                    Interaction::GridBar(_) => {}
                    grid @ Interaction::Grid { .. } => self.release_grid(state, grid, now, out),
                    curve @ Interaction::Curve { .. } => self.release_curve(state, curve, now, out),
                    Interaction::Crossing(press) => self.release_crossing(press, out),
                    Interaction::Resizing {
                        module,
                        original,
                        current,
                        ..
                    } => {
                        if current != original {
                            self.emit(
                                out,
                                CanvasEvent::Resize {
                                    module,
                                    size: ((current.width / GRID) as u8, (current.height / GRID) as u8),
                                },
                            );
                        }
                    }
                    Interaction::Wiring { from, pulled } => {
                        let mut handled = false;
                        match world.filter(|_| over).map(|w| self.hit(state, w)) {
                            Some(Hit::Port(to)) => {
                                let pair = if from.output { (from, to) } else { (to, from) };
                                if pair.0.output && !pair.1.output {
                                    self.emit(
                                        out,
                                        CanvasEvent::Connect {
                                            from: pair.0,
                                            to: pair.1,
                                        },
                                    );
                                    handled = true;
                                }
                            }
                            Some(Hit::Widget { module, widget })
                                if !pulled
                                    && self.takes_assignment(from, module, widget)
                                    && !world.is_some_and(|w| self.drop_misses(module, widget, w)) =>
                            {
                                self.emit(
                                    out,
                                    CanvasEvent::Assign {
                                        from,
                                        module,
                                        widget,
                                        part: world.map_or(ControlPart::Main, |w| self.drop_part(module, widget, w)),
                                    },
                                );
                                handled = true;
                            }
                            _ => {}
                        }
                        if from.output && !pulled {
                            if handled
                                || screen.is_some_and(|p| bounds.contains(Point::new(bounds.x + p.x, bounds.y + p.y)))
                            {
                                self.emit(out, CanvasEvent::AssignCancel);
                            } else {
                                self.emit(
                                    out,
                                    CanvasEvent::AssignDrop {
                                        from,
                                        at: if state.outside_window { None } else { pointer },
                                    },
                                );
                            }
                        }
                    }
                    Interaction::Selecting { start, current, base } => {
                        let area = Rect::new(
                            Point::new(start.x.min(current.x), start.y.min(current.y)),
                            Size::new((start.x - current.x).abs(), (start.y - current.y).abs()),
                        );
                        let mut selection = base;
                        selection.extend(self.scene.modules_in(area));
                        self.emit(out, CanvasEvent::Select(selection.into_iter().collect()));
                    }
                    Interaction::Moving {
                        applied,
                        click: Some(action),
                        ..
                    } if applied == Vector::ZERO => match action {
                        ChoiceClick::Set(module, widget, position) => self.set_control(out, module, widget, position),
                        ChoiceClick::Open(module, widget) => self.open_select(state, module, widget),
                        ChoiceClick::ClearClip(module, widget) => {
                            self.emit(out, CanvasEvent::ClearClip { module, widget });
                        }
                        ChoiceClick::CurveAdd(module, widget, x) => {
                            self.click_curve_space(state, (module, widget, x), screen, now, out);
                        }
                        ChoiceClick::OpenLarger(module, widget) => {
                            self.emit(out, CanvasEvent::OpenLarger { module, widget });
                        }
                        ChoiceClick::AddStep(module, widget) => {
                            self.emit(out, CanvasEvent::AddStep { module, widget });
                        }
                    },
                    // A number is its own field: a click that did not move
                    // opens it for typing (panel-widgets.md, Number).
                    Interaction::Turning {
                        module,
                        widget,
                        still: Some(_),
                        ..
                    } if *button == PointerButton::Left => self.open_shown_value(state, module, widget),
                    Interaction::Holding { module, widget } => {
                        if !Self::key_holds_button(state, module, widget) {
                            self.emit(out, CanvasEvent::ButtonReleased { module, widget });
                        }
                    }
                    Interaction::Playing { module, widget, key } => {
                        self.emit(out, CanvasEvent::KeyUp { module, widget, key });
                    }
                    // A right-click that did not move: on empty canvas it
                    // opens the module browser there, as a double-click does
                    // (module-browser.md, Opening the browser); on an output,
                    // a cable, or a tile, its menu. A right-drag panned.
                    Interaction::Panning { click: Some(_), .. } => {
                        if let (Some(world), Some(screen)) = (world, screen) {
                            if matches!(self.hit(state, world), Hit::Nothing) {
                                self.open_browser(BrowserPlacement::Pointer(world), screen, bounds, out);
                            } else {
                                self.open_probe_menu(state, world, screen, bounds, out);
                            }
                        }
                    }
                    // The pan is over: the app learns the view once, not on
                    // every move, and not at all if the view is where it was.
                    Interaction::Panning { click: None, start, .. } => {
                        if state.camera != start {
                            self.emit(out, CanvasEvent::Camera(state.camera));
                        }
                    }
                    Interaction::Idle
                    | Interaction::Scrolling { .. }
                    | Interaction::Moving { .. }
                    | Interaction::Turning { .. }
                    | Interaction::Pad { .. }
                    | Interaction::Handle { .. }
                    | Interaction::Range { .. }
                    | Interaction::Depth { .. } => {}
                }
                if gesture {
                    self.emit(out, CanvasEvent::GestureEnd);
                }
                out.redraw();
            }
            Event::Pointer(PointerEvent::LeftWindow) => {
                state.outside_window = true;
                if let Interaction::Wiring { from, pulled: false } = state.interaction
                    && from.output
                {
                    self.assign_drag(from, None, state.camera, bounds, out);
                }
                // An expose drag that has begun has no point now, so the
                // app stops drawing its ghost and outline where the pointer
                // last was. A press not yet dragged reports nothing.
                if let Interaction::Expose {
                    module,
                    widgets,
                    moved: true,
                    ..
                } = &state.interaction
                {
                    let (module, widgets) = (*module, widgets.clone());
                    self.emit(
                        out,
                        CanvasEvent::ExposeDrag {
                            module,
                            widgets,
                            at: None,
                        },
                    );
                }
                self.release_pointer_hold(state, out);
                if state.hover.take().is_some() {
                    out.redraw();
                }
            }
            Event::Pointer(PointerEvent::EnteredWindow) => {
                state.outside_window = false;
                if let Interaction::Wiring { from, pulled: false } = state.interaction
                    && from.output
                {
                    self.assign_drag(from, pointer, state.camera, bounds, out);
                }
            }
            // The pointer was lost with no release, as when the system
            // cancels a touch or a real pointer takes over from a script:
            // a held button lets go and a drag ends, with no click and no
            // drop. Keys held stay held: the keyboard has not left.
            Event::Pointer(PointerEvent::Lost) => {
                self.release_pointer_hold(state, out);
                self.end_gestures(state, out);
                match state.interaction {
                    // A pan ends where it got to, and the app learns that
                    // view, but a right-click opens no menu.
                    Interaction::Panning { start, .. } => {
                        state.interaction = Interaction::Idle;
                        if state.camera != start {
                            self.emit(out, CanvasEvent::Camera(state.camera));
                        }
                    }
                    // A selection rectangle is dropped and selects nothing.
                    Interaction::Selecting { .. } => state.interaction = Interaction::Idle,
                    _ => {}
                }
                state.hover = None;
                out.redraw();
            }
            Event::WindowUnfocused => {
                // A key release never arrives if the window loses focus
                // while Space or Enter is held. End every hold here, the
                // shortcut key's hint too.
                state.expose_hint.release();
                self.release_pointer_hold(state, out);
                self.release_every_key_hold(state, out);
                self.end_gestures(state, out);
                // No key-up follows, so a group this view does not show yet
                // must end too.
                self.end_edit_group(out, true);
                out.redraw();
            }
            _ => {}
        }
    }

    pub(super) fn press(
        &self,
        state: &mut CanvasInput,
        world: Point,
        screen: Point,
        bounds: Rect,
        now: Instant,
        out: &mut Reaction,
    ) {
        if let Some(tile) = self.resize_at(state, world) {
            self.select_for_edit(tile.id, out);
            state.focus.clear();
            self.begin(
                state,
                Interaction::Resizing {
                    module: tile.id,
                    start: world,
                    original: tile.bounds().size(),
                    current: tile.bounds().size(),
                    minimum: tile.minimum_size(),
                },
                out,
            );
            return;
        }
        let shift = state.modifiers.shift;
        let hit = self.hit(state, world);
        if !matches!(hit, Hit::Grid { .. }) {
            state.last_grid_click = None;
        }
        // With the shortcut key a control or a display is dragged to the
        // panel. This comes before a depth ring, a face handle, a
        // double-click, a button, and MIDI learn, and the press touches no
        // value. Like any press it selects the tile and focuses what is
        // under it, so the keys never lose their place (panels.md, Expose
        // by drag).
        if state.modifiers.shortcut()
            && let Some((module, widgets)) = self.expose_target(state, &hit, world)
        {
            state.focus.pressed();
            state.focus_first = false;
            self.select_for_edit(module, out);
            match hit {
                Hit::Handle { module, widget, handle } => {
                    state.focus.set(module, widget, false);
                    state
                        .focus
                        .set_face_handle(Some(focus::FaceFocus { handle, grab: false }));
                }
                _ => {
                    if let [widget] = widgets[..] {
                        state.focus.set(module, widget, false);
                    }
                }
            }
            state.interaction = Interaction::Expose {
                module,
                widgets,
                start: world,
                moved: false,
                frame: self.frame_key,
            };
            return;
        }
        // A press ends the keyboard's inside of a composite widget and any
        // grab (panel-widgets.md, rule 4).
        state.focus.pressed();
        state.focus_first = false;
        // The ring of a modulated knob reaches a little past the knob's
        // cell, so it is found before the hit test's answer is used.
        if let Some((module, widget, part)) = self.depth_drag_at(state, &hit, world) {
            // The selection stays as it is: a selected source module is one
            // way the drag picks its assignment (modulation.md, Arc drag).
            let drag = self.depth_scale(module, widget, part, state.camera.zoom);
            self.begin(
                state,
                Interaction::Depth {
                    module,
                    widget,
                    part,
                    drag,
                    last: drag.along(screen),
                },
                out,
            );
            return;
        }
        if !matches!(
            hit,
            Hit::Widget { .. } | Hit::Handle { .. } | Hit::Grid { .. } | Hit::Key { .. } | Hit::Curve { .. }
        ) {
            self.press_off_cells(state);
            if self.is_panel() {
                self.press_panel(state, world, screen, now, out);
                return;
            }
        }
        match hit {
            Hit::Handle { module, widget, handle } => {
                self.press_handle(state, (module, widget, handle), screen, now, out);
            }
            Hit::Grid { module, widget, cell } => {
                self.press_grid(state, (module, widget, cell), screen, now, out);
            }
            Hit::Key { module, widget, key } => self.press_key(state, (module, widget, key), out),
            Hit::Curve {
                module, widget, part, ..
            } => {
                self.press_curve(state, (module, widget, part), screen, now, out);
            }
            Hit::Widget { module, widget }
                if self.learn.is_some()
                    && self.learns(module, widget)
                    && self.scene.is_live_control(module, widget) =>
            {
                self.select_for_edit(module, out);
                // The clicked control takes the keyboard focus, so Space or
                // Enter acts on it next, not on a control focused earlier.
                state.focus.set(module, widget, false);
                self.emit(out, CanvasEvent::Learn { module, widget });
            }
            Hit::Widget { module, widget } if self.crossings_of(module, widget).is_some() => {
                self.press_crossing(state, (module, widget), screen, now, out);
            }
            Hit::Widget { module, widget } if self.is_cases(module, widget) => {
                self.press_case(state, (module, widget), world, out);
            }
            Hit::Badge(port) => {
                // A click pins this output's lines, or unpins them. Only one
                // output is pinned at a time.
                state.pinned = if state.pinned == Some(port) { None } else { Some(port) };
            }
            Hit::Widget { module, widget } => {
                self.select_for_edit(module, out);
                state.focus.set(module, widget, false);
                // Where a double-click resets, and so what it must land on
                // twice: `low` then `high` is not a double-click.
                let reset = self.reset_part(module, widget, world);
                let double = reset.is_some_and(|part| {
                    state
                        .last_click
                        .is_some_and(|(at, m, w, p)| m == module && w == widget && p == part && now - at < DOUBLE_CLICK)
                });
                // A button's second press is another press, and a two-way
                // box's second click another flip, so a double-click ends
                // where it began (panel-widgets.md, Two-way box). Other
                // controls reset to the default (panels.md, Interaction).
                let button = matches!(self.widget_kind(module, widget), Some(WidgetViewKind::Button));
                let flips = matches!(self.widget_kind(module, widget), Some(WidgetViewKind::TwoWay { .. }));
                if double && !button && !flips {
                    state.last_click = None;
                    self.emit(
                        out,
                        CanvasEvent::ResetControl {
                            module,
                            widget,
                            part: reset.unwrap_or_default(),
                        },
                    );
                    return;
                }
                state.last_click = reset.map(|part| (now, module, widget, part));
                if button {
                    self.press_button(state, module, widget, out);
                    return;
                }
                let position = self.position(module, widget);
                let click = match self.widget_kind(module, widget) {
                    Some(kind @ WidgetViewKind::Range { vertical, .. }) => {
                        let vertical = *vertical;
                        let bounds = self.scene.module(module).and_then(|m| m.widget_bounds(widget));
                        let bounds = bounds.map(|rect| range_cell(kind, rect, self.style));
                        let high = self.part_position(module, widget, ControlPart::Second);
                        let grab = bounds.and_then(|r| RangeGrab::at(r, vertical, position, high, world, self.style));
                        if let (Some(grab), Some(rect)) = (grab, bounds) {
                            let drag = ValueDrag::range(rect, vertical, state.camera.zoom, self.style);
                            self.begin(
                                state,
                                Interaction::Range {
                                    module,
                                    widget,
                                    grab,
                                    drag,
                                    last: drag.along(screen),
                                    position: (position, high),
                                },
                                out,
                            );
                            return;
                        }
                        // A press on the track outside the band moves the tile,
                        // and never jumps a handle (panel-widgets.md, rule 2).
                        None
                    }
                    Some(WidgetViewKind::XyPad { .. }) => {
                        let Some(area) = self
                            .scene
                            .module(module)
                            .and_then(|m| m.widget_bounds(widget))
                            .map(|rect| xy_area(rect, self.style))
                        else {
                            return;
                        };
                        let before = (position, self.part_position(module, widget, ControlPart::Second));
                        // Only with Alt held does a press move the point
                        // (panel-widgets.md, rule 2).
                        let jump = state.modifiers.alt.then(|| xy_position(area, world));
                        self.begin(
                            state,
                            Interaction::Pad {
                                module,
                                widget,
                                throw: xy_throw(area, state.camera.zoom),
                                last: screen,
                                position: jump.unwrap_or(before),
                            },
                            out,
                        );
                        if let Some(jump) = jump {
                            self.set_pad(out, module, widget, before, jump);
                        }
                        return;
                    }
                    Some(kind) if kind.is_one_number() => {
                        let drag = self.value_drag(module, widget, state.camera.zoom);
                        self.begin(
                            state,
                            Interaction::Turning {
                                module,
                                widget,
                                drag,
                                last: drag.along(screen),
                                position,
                                still: matches!(self.widget_kind(module, widget), Some(WidgetViewKind::Number { .. }))
                                    .then_some(screen),
                            },
                            out,
                        );
                        return;
                    }
                    Some(WidgetViewKind::Toggle { .. }) => {
                        Some(ChoiceClick::Set(module, widget, if position > 0.5 { 0.0 } else { 1.0 }))
                    }
                    Some(WidgetViewKind::Select { .. }) => Some(ChoiceClick::Open(module, widget)),
                    // The other choice, with no list (panel-widgets.md,
                    // Two-way box).
                    Some(WidgetViewKind::TwoWay { .. }) => {
                        Some(ChoiceClick::Set(module, widget, if position > 0.5 { 0.0 } else { 1.0 }))
                    }
                    _ => None,
                };
                // Choice controls act on release, so a drag that starts on
                // them still moves the tile.
                self.begin(
                    state,
                    Interaction::Moving {
                        ids: vec![module],
                        start: world,
                        applied: Vector::ZERO,
                        click,
                    },
                    out,
                );
            }
            Hit::Port(port) if !port.output => {
                // Grabbing a connected input picks up its cable, like pulling
                // a patch cable out of a jack.
                let source = self
                    .scene
                    .cables()
                    .iter()
                    .find(|c| c.to == (port.module, port.index))
                    .map(|c| PortRef {
                        module: c.from.0,
                        output: true,
                        index: c.from.1,
                    });
                if let Some(source) = source {
                    // Pulling a cable out and dropping it elsewhere is one
                    // step, so the gesture starts before the disconnect.
                    self.emit(out, CanvasEvent::GestureStart);
                    self.emit(out, CanvasEvent::Disconnect(port));
                    state.interaction = Interaction::Wiring {
                        from: source,
                        pulled: true,
                    };
                } else {
                    self.begin(
                        state,
                        Interaction::Wiring {
                            from: port,
                            pulled: false,
                        },
                        out,
                    );
                }
            }
            Hit::Port(port) => {
                if port.output {
                    state.outside_window = false;
                    self.assign_drag(
                        port,
                        Some(Point::new(bounds.x + screen.x, bounds.y + screen.y)),
                        state.camera,
                        bounds,
                        out,
                    );
                }
                self.begin(
                    state,
                    Interaction::Wiring {
                        from: port,
                        pulled: false,
                    },
                    out,
                );
            }
            Hit::Module(id) => {
                let mut selection = self.selection.clone();
                if shift {
                    if !selection.remove(&id) {
                        selection.insert(id);
                    }
                } else if !selection.contains(&id) {
                    selection = BTreeSet::from([id]);
                }
                if &selection != self.selection {
                    self.emit(out, CanvasEvent::Select(selection.iter().copied().collect()));
                }
                // A second press on the header opens the tile. No move
                // begins, so nothing is left dragging after the release
                // (sub-patches.md, Opening a sub-patch).
                let on_header = self
                    .scene
                    .module(id)
                    .is_some_and(|m| world.y >= m.position.y && world.y < m.position.y + HEADER);
                let last = state.last_header_click.take();
                if on_header {
                    let again =
                        last.is_some_and(|(at, m, point)| m == id && double_click(Some((at, point)), screen, now));
                    if again {
                        self.emit(out, CanvasEvent::OpenTile(id));
                        return;
                    }
                    state.last_header_click = Some((now, id, screen));
                }
                // A meter's clip light clears on release, so a drag from it
                // moves the tile and leaves it lit. A second press on the
                // meter resets it. At the header-and-jacks step neither is
                // drawn, but on the focused tile, so a press only selects
                // (panels.md, Meter widget).
                let module = self
                    .scene
                    .module(id)
                    .filter(|_| tile_detail(state.camera.zoom, id, state.full_tile(self)) != Detail::HeaderAndJacks);
                // A face takes a double-click the same way, away from its
                // handles, which are hits of their own.
                let face = module.and_then(|m| m.face_at(world));
                let meter = module.and_then(|m| m.clip_meter_at(world)).or(face);
                let last = state.last_meter_click.take();
                let again = meter.filter(|&widget| {
                    last.is_some_and(|(at, m, w, point)| {
                        m == id && w == widget && double_click(Some((at, point)), screen, now)
                    })
                });
                let click = if let Some(widget) = again {
                    self.emit(
                        out,
                        if face == Some(widget) {
                            CanvasEvent::FaceDoubleClicked { module: id, widget }
                        } else {
                            CanvasEvent::ResetMeter { module: id, widget }
                        },
                    );
                    None
                } else {
                    state.last_meter_click = meter.map(|widget| (now, id, widget, screen));
                    module
                        .and_then(|m| m.clip_light_at(world))
                        .map(|widget| ChoiceClick::ClearClip(id, widget))
                };
                if selection.contains(&id) {
                    self.begin(
                        state,
                        Interaction::Moving {
                            ids: selection.into_iter().collect(),
                            start: world,
                            applied: Vector::ZERO,
                            click,
                        },
                        out,
                    );
                }
            }
            Hit::Nothing if double_click(state.last_empty_click.take(), screen, now) => {
                self.open_browser(BrowserPlacement::Pointer(world), screen, bounds, out);
            }
            Hit::Cable(_) | Hit::Nothing => {
                if matches!(hit, Hit::Nothing) {
                    state.last_empty_click = Some((now, screen));
                }
                let base = if shift { self.selection.clone() } else { BTreeSet::new() };
                state.interaction = Interaction::Selecting {
                    start: world,
                    current: world,
                    base,
                };
            }
        }
    }

    /// Where a zoom key holds the view still: the point under the pointer
    /// while it is over the canvas, else the centre of the tile that holds
    /// the focus or whose part does, else the view's centre.
    fn zoom_anchor(&self, state: &CanvasInput, pointer: Option<Point>, bounds: Rect) -> Point {
        pointer
            .or_else(|| {
                let tile = self.scene.module(state.full_tile(self)?)?;
                Some(state.camera.to_screen(tile.bounds().center()))
            })
            .unwrap_or(Point::new(bounds.width / 2.0, bounds.height / 2.0))
    }

    /// Frames the whole scene at a readable zoom. A scene with no modules
    /// keeps the camera it has.
    /// Frames the scene again at `size`, for [`CanvasInput::refit`].
    pub(super) fn fit(&self, state: &mut CanvasInput, size: Size) {
        self.frame(state, size);
    }

    fn frame(&self, state: &mut CanvasInput, size: Size) {
        if self.frame_panel(state) {
            return;
        }
        let Some(world) = self.scene.bounds() else {
            return;
        };
        match self.opening {
            Some(Opening::At { zoom, centre }) => {
                let zoom = zoom
                    .unwrap_or(crate::DEFAULT_ZOOM)
                    .clamp(crate::MIN_ZOOM, crate::MAX_ZOOM);
                let centre = centre.unwrap_or(world.center());
                state.camera = Camera {
                    origin: Point::new(
                        centre.x - size.width / (2.0 * zoom),
                        centre.y - size.height / (2.0 * zoom),
                    ),
                    zoom,
                };
            }
            Some(Opening::Fit { tile, least, most }) => state.camera.fit_between(tile, size, least, most),
            None => state.camera.frame_readable(world, size, READABLE_ZOOM),
        }
    }

    /// Opens the menu of the tile the keys are on, at the tile's top-left
    /// corner: the tile of the focused control, or else the one selected
    /// tile. With no such tile it does nothing and returns false, so the
    /// key is left for whatever else may use it.
    pub(super) fn open_tile_menu_by_key(&self, state: &CanvasInput, bounds: Rect, out: &mut Reaction) -> bool {
        let control = state.focus.control();
        let module = control.map(|(module, _)| module).or_else(|| {
            (self.selection.len() == 1)
                .then(|| self.selection.iter().next().copied())
                .flatten()
        });
        let Some(tile) = module.and_then(|module| self.scene.module(module)) else {
            return false;
        };
        // Inside a step grid or a crossing grid, the menu is the focused
        // cell's, at the cell, as a right-click on it gives.
        let cell = control.and_then(|control| self.menu_cell(state, control));
        // Inside a curve, the menu is the selected point's, at the point.
        let point = control
            .zip(state.focus.curve_part())
            .and_then(|((module, widget), focus)| {
                let crate::input::CurvePart::Point(point) = focus.part else {
                    return None;
                };
                let (_, layout, data) = self.curve_parts(module, widget)?;
                Some((point, layout.to_world(*data.points.get(point)?)))
            });
        // A larger view has one widget and no tile: only a point's or a
        // cell's menu opens there.
        if self.larger && cell.is_none() && point.is_none() {
            return false;
        }
        let corner = state.camera.to_screen(
            cell.map(|(_, rect)| rect.position())
                .or(point.map(|(_, at)| at))
                .unwrap_or(tile.position),
        );
        self.emit(
            out,
            CanvasEvent::TileMenu {
                module: tile.id,
                widget: control.map(|(_, widget)| widget),
                at: Point::new(bounds.x + corner.x, bounds.y + corner.y),
                area: bounds,
                cell: cell.map(|(cell, _)| cell),
                point: point.map(|(point, _)| point),
                by_key: true,
            },
        );
        true
    }

    /// Sends [`CanvasEvent::OpenBrowser`] for a point given in world and
    /// canvas-relative screen coordinates.
    pub(super) fn open_browser(&self, placement: BrowserPlacement, screen: Point, bounds: Rect, out: &mut Reaction) {
        self.emit(
            out,
            CanvasEvent::OpenBrowser {
                placement,
                at: Point::new(bounds.x + screen.x, bounds.y + screen.y),
                area: bounds,
            },
        );
    }

    /// Sends [`CanvasEvent::ProbeMenu`] if an output or a cable is at this
    /// point. Anything else opens no menu.
    pub(super) fn open_probe_menu(
        &self,
        state: &CanvasInput,
        world: Point,
        screen: Point,
        bounds: Rect,
        out: &mut Reaction,
    ) {
        let hit = self.hit(state, world);
        let (output, anchor) = match hit {
            Hit::Port(port) if port.output => match self.scene.port_position(port) {
                Some(position) => (port, position),
                None => return,
            },
            Hit::Cable(i) => match self.scene.cables().get(i) {
                Some(cable) => (
                    PortRef {
                        module: cable.from.0,
                        output: true,
                        index: cable.from.1,
                    },
                    world,
                ),
                None => return,
            },
            // On a control, a display (which the tile takes for a drag), or
            // a curve, the menu is for that widget too (panels.md, Canvas
            // context menu).
            Hit::Widget { module, widget } | Hit::Curve { module, widget, .. } => {
                let point = match hit {
                    Hit::Curve {
                        part: crate::input::CurvePart::Point(point),
                        ..
                    } => Some(point),
                    _ => None,
                };
                self.emit(
                    out,
                    CanvasEvent::TileMenu {
                        module,
                        widget: Some(widget),
                        at: Point::new(bounds.x + screen.x, bounds.y + screen.y),
                        area: bounds,
                        cell: self.crossing_menu_cell(module, widget, world),
                        point,
                        by_key: false,
                    },
                );
                return;
            }
            // On a step grid, the menu is for the grid, and for the cell
            // under the pointer, but for a chord only where its step can be
            // taken out.
            Hit::Grid { module, widget, cell } => {
                let cell = cell.filter(|&(lane, _)| {
                    self.grid_parts(module, widget)
                        .and_then(|(view, ..)| Some((view.adds, view.lanes.get(lane)?)))
                        .is_some_and(|(adds, lane)| adds || lane.form != crate::LaneForm::Chords)
                });
                self.emit(
                    out,
                    CanvasEvent::TileMenu {
                        module,
                        widget: Some(widget),
                        at: Point::new(bounds.x + screen.x, bounds.y + screen.y),
                        area: bounds,
                        cell,
                        point: None,
                        by_key: false,
                    },
                );
                return;
            }
            Hit::Module(module) => {
                self.emit(
                    out,
                    CanvasEvent::TileMenu {
                        module,
                        widget: self.scene.widget_under(module, world, self.steps(state)),
                        at: Point::new(bounds.x + screen.x, bounds.y + screen.y),
                        area: bounds,
                        cell: None,
                        point: None,
                        by_key: false,
                    },
                );
                return;
            }
            _ => return,
        };
        self.emit(
            out,
            CanvasEvent::ProbeMenu {
                output,
                world: anchor,
                at: Point::new(bounds.x + screen.x, bounds.y + screen.y),
                area: bounds,
            },
        );
    }
}

/// A key that zooms or frames the canvas.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum ZoomKey {
    /// Cmd+0 (Ctrl+0): 100%.
    Actual,
    /// Cmd+= or Cmd++: one wheel step in.
    In,
    /// Cmd+-: one wheel step out.
    Out,
    /// Home or F, with no Cmd or Ctrl: frame the patch.
    Frame,
}

/// The zoom key `key` is with `modifiers`, if any. Matched by the
/// character typed, so `=` and `+` both zoom in, with or without Shift,
/// and the number pad's `+` and `-` do the same. Home and F frame only
/// with no Cmd or Ctrl held, so Cmd+F stays free.
pub(super) fn zoom_key(key: &Key, modifiers: Modifiers) -> Option<ZoomKey> {
    let command = modifiers.shortcut();
    match key {
        Key::Character('0') if command => Some(ZoomKey::Actual),
        Key::Character('=' | '+') if command => Some(ZoomKey::In),
        Key::Character('-') if command => Some(ZoomKey::Out),
        Key::Home if !command && !modifiers.control => Some(ZoomKey::Frame),
        Key::Character(c) if c.eq_ignore_ascii_case(&'f') && !command && !modifiers.control && !modifiers.alt => {
            Some(ZoomKey::Frame)
        }
        _ => None,
    }
}
