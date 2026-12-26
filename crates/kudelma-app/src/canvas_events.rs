//! What a canvas event does to the patch: the canvas reports
//! `CanvasEvent`s and never edits the graph itself (ADR-0010).

use crate::alerts::CanvasHint;
use crate::canvas::View;
use crate::edits::ArrowEvent;
use crate::overlays::{ContextMenu, Overlay};
use crate::{App, browser, gestures, probe_menu, scene, undo};
use kudelma_canvas::{CanvasEvent, ControlPart};
use kudelma_core::{InputRef, ModuleId, OutputRef};
use kudelma_ui_core::Point;

impl App {
    /// Puts a control back to its default: both values of an XY pad or a
    /// range, or a crossing's level and mute together (panel-widgets.md,
    /// Crossing grid).
    pub(crate) fn reset_control(&mut self, module: u32, widget: usize, part: ControlPart) {
        let parts = match part {
            ControlPart::Both => vec![ControlPart::Main, ControlPart::Second],
            ControlPart::Level(cell) | ControlPart::Mute(cell) => {
                vec![ControlPart::Level(cell), ControlPart::Mute(cell)]
            }
            part => vec![part],
        };
        for part in parts {
            if let Some(target) = self.control_target(module, crate::surface::WidgetIndex(widget), part) {
                self.set_param(target.module.0, target.index, target.spec.default);
            }
        }
    }

    /// Sets the parameter of `part` of a control from text typed on it, as
    /// one undo step. The canvas checked the text before it sent it.
    fn typed_value(&mut self, module: u32, widget: usize, part: ControlPart, text: &str) {
        if let Some((target, typed)) = self.typed_part_target(module, widget, part)
            && let Err(why) = self.apply_typed_value(target.module.0, target.index, &typed, text)
        {
            self.alerts.warn(why);
        }
    }

    /// A press on a control in learn mode arms its parameter. One press
    /// cannot say which of two values the player means, or which of a
    /// crossing grid's, so those are armed in the inspector (midi-learn.md,
    /// Making a mapping).
    fn learn_press(&mut self, module: u32, widget: usize) {
        let index = crate::surface::WidgetIndex(widget);
        let target = self.control_target(module, index, ControlPart::Main);
        if target.as_ref().is_some_and(|t| t.kind.is_two_numbers()) {
            self.alerts
                .say("This control has two values. Arm each one in the inspector.".to_string());
        } else if self.control_target(module, index, ControlPart::Level(0)).is_some() {
            self.alerts.say(kudelma_canvas::CROSSING_LEARN_HINT.to_string());
        } else if let Some(target) = target {
            self.arm((target.module.0, target.index));
        }
    }

    /// Carries out an event of the canvas.
    pub(crate) fn canvas_event(&mut self, event: CanvasEvent) {
        if event == CanvasEvent::PointerDown {
            self.session.outline.active = false;
            if self.toolbar_has_focus() {
                self.effect(kudelma_ui::Effects::unfocus());
            }
            self.session.outline.inspector_action = None;
            self.session.outline.close_jump();
            self.session.outline.focus_port = None;
            // A press on the canvas takes the keys from the matrix too.
            if self.focus_in_matrix() {
                self.effect(kudelma_ui::Effects::unfocus());
            }
            self.matrix_drop_depth_edit();
            self.session.matrix.add = None;
            return;
        }
        let is_unknown = |id: u32| {
            self.session
                .controller
                .graph()
                .node(ModuleId(id))
                .is_some_and(|node| node.unknown.is_some())
        };
        let forbidden = match &event {
            CanvasEvent::Connect { from, to } => is_unknown(from.module) || is_unknown(to.module),
            CanvasEvent::Assign { from, module, .. } => is_unknown(from.module) || is_unknown(*module),
            CanvasEvent::AssignDrop { from, .. } => is_unknown(from.module),
            _ => false,
        };
        if forbidden {
            self.alerts.warn("Cannot connect to an unknown module");
            self.session.gestures.cancel_drag();
            return;
        }
        self.view_event(View::Canvas, event);
    }

    /// Carries out `event` of `view`, as an edit when it is one.
    pub(crate) fn view_event(&mut self, view: View, event: CanvasEvent) {
        let edits = undo::is_edit(&self.session.controller, &self.session.hierarchy, &event);
        if edits {
            self.close_slider_gesture();
            self.edit(|app| app.apply_canvas_event(view, event));
        } else {
            self.apply_canvas_event(view, event);
        }
    }

    /// Does what `event` of `view` says.
    pub(crate) fn apply_canvas_event(&mut self, view: View, event: CanvasEvent) {
        match event {
            // The pane's own (`pane.rs`).
            CanvasEvent::PointerDown | CanvasEvent::Edit(_) => {}
            CanvasEvent::IconsView(icons) => self.icons_view_changed(icons),
            CanvasEvent::ReadFace { module, widget } => self.read_face(module, widget),
            CanvasEvent::TypedFieldChanged => {}
            CanvasEvent::AssignDrag { from, start, at, zoom } => {
                self.session
                    .gestures
                    .drag(gestures::AssignDrag { from, start, at, zoom });
            }
            CanvasEvent::AssignDrop { from, at } => {
                let landed = at.is_some() && !self.session.learn.is_on();
                if let Some((module, index)) = self.session.gestures.finish_drag(from, landed) {
                    let source = OutputRef {
                        module: ModuleId(from.module),
                        port: from.index,
                    };
                    self.assign(source, ModuleId(module), index);
                    self.note_param_edit(module, index);
                }
            }
            CanvasEvent::AssignCancel => self.session.gestures.cancel_drag(),
            // Expose by drag (panels.md; `pane/edit/expose.rs`).
            CanvasEvent::ExposeDrag { module, widgets, at } => {
                self.drop_change(|app| app.expose_drag(module, widgets, at));
            }
            CanvasEvent::ExposeDrop { module, widgets, at } => {
                self.drop_change(|app| app.expose_drop(module, widgets, at));
            }
            CanvasEvent::ExposeCancel { escape } => self.drop_change(|app| app.expose_cancel(escape)),
            // The status line and the pointer follow it after the update.
            CanvasEvent::ExposeHint(hint) => self.session.pane.hint = hint,
            CanvasEvent::GridHint(hint) => self.session.grid.hint = hint,
            CanvasEvent::HandleFocused(handle) => self.a11y.handle = handle,
            CanvasEvent::GridScrolled { module, widget, first } => self.scroll_grid(module, widget, first),
            CanvasEvent::AppListPicked {
                module,
                widget,
                choice,
                generation,
            } => self.pick_app_list(module, widget, choice, generation),
            CanvasEvent::GridCurrent {
                module,
                widget,
                lane,
                step,
            } => {
                self.session.grid_cells.moved(module, widget, lane, step);
                // A grid's chord lists edit its current cell.
                self.fill_chord_lists();
            }
            // A pointer's scroll took a grabbed cell out of view: the grab
            // lets go, and that is said, as Escape's let-go is
            // (panel-widgets.md, Step grid, Scrolling).
            CanvasEvent::GridLetGo => self.alerts.announce(crate::canvas::access::LET_GO_SAID),
            CanvasEvent::CellFocused(cell) => {
                // A grab and its let-go on the same cell are spoken, since a
                // reader says no change of description (ui-layer.md,
                // section 7, rule 33; WCAG 2.2, SC 4.1.3).
                // The canvas reports a cell only when it or its grab
                // changed. A move of the keys that says nothing gives the
                // line back to the keys' hint, also when its words are the
                // same as before "Let go.", but only from the grid's own
                // words: a refusal keeps the line.
                use crate::canvas::access::{LET_GO_SAID, cell_grab_words, grab_said, grab_words};
                match grab_said(self.a11y.cell, cell) {
                    Some(said) => self.alerts.announce(said),
                    None => {
                        // With the keys gone from the grid, the words to
                        // take back are those of the view they left.
                        let said = (cell.or(self.a11y.cell))
                            .map_or_else(|| grab_words(kudelma_canvas::GridAttribute::Value), cell_grab_words);
                        self.alerts.uncover_hint_from(&[LET_GO_SAID, &said]);
                    }
                }
                self.a11y.cell = cell;
            }
            CanvasEvent::AddStepFocused(on) => self.a11y.on_add_step = on,
            CanvasEvent::KeyFocused(key) => self.a11y.piano = key,
            CanvasEvent::CurveFocused(curve) => {
                // A grab and its let-go on the same part are spoken, as on
                // a step grid's cell (ui-layer.md, section 7, rule 33). A
                // move that says nothing gives the line back to the keys'
                // hint.
                use crate::canvas::access::{curve_grab_said, curve_said};
                match curve_grab_said(self.a11y.curve, curve) {
                    Some(said) => self.alerts.announce(said),
                    None => self
                        .alerts
                        .uncover_hint_from(&curve_said().each_ref().map(String::as_str)),
                }
                // Keys that move from one part to another report the new
                // part's first slider.
                if let (Some(before), Some(after)) = (self.a11y.curve, curve)
                    && before.part != after.part
                {
                    self.a11y.curve_level = None;
                    self.alerts.release_result();
                }
                self.a11y.curve = curve;
            }
            // The status line says once that faces are simplified, and the
            // note goes when the last steps back up, if it still shows
            // (module-faces.md, rule 5).
            CanvasEvent::FacesSimplified(true) => self.alerts.say(crate::faces::SIMPLIFIED_NOTE),
            CanvasEvent::FacesSimplified(false) => {
                if self.alerts.status() == crate::faces::SIMPLIFIED_NOTE {
                    self.alerts.say("");
                }
            }
            CanvasEvent::FocusChanged(control) => {
                // One view lets go as the other takes the keys: what the
                // first says after that changes nothing.
                let held = self.a11y.focus_in(view).is_some();
                if !self.a11y.set_focus(view, control) {
                    return;
                }
                // A handle or a cell picked in the new focus follows as its
                // own event.
                self.a11y.handle = None;
                self.a11y.piano = None;
                self.a11y.on_add_step = false;
                // Keys that leave a curve take back its grab's line too.
                if self.a11y.curve.take().is_some() {
                    self.alerts.release_result();
                    let said = crate::canvas::access::curve_said();
                    self.alerts.uncover_hint_from(&said.each_ref().map(String::as_str));
                }
                // Keys that leave a grid's cell take back the line its grab
                // or let-go said, in the words of the view they left.
                if let Some(left) = self.a11y.cell.take() {
                    use crate::canvas::access::{LET_GO_SAID, cell_grab_words};
                    self.alerts.uncover_hint_from(&[LET_GO_SAID, &cell_grab_words(left)]);
                }
                if control.is_some() {
                    self.session.outline.focus_port = None;
                }
                // Focus on another control ends a screen reader's undo
                // group (ui-layer.md, section 7, rule 6), and the tree
                // reports the new focus.
                self.reader_event(crate::edits::ReaderEvent::Close);
                // The line said as the app moved the keys here stays.
                let said = self.session.pane.said_with_focus.take();
                let keeps = said.is_some_and(|(asked, line)| control == Some(asked) && self.alerts.status() == line);
                if let Some((id, index)) = control.filter(|_| !keeps) {
                    let editable = !self.session.learn.is_on()
                        && self
                            .shown_tile(id)
                            .and_then(|m| m.panel.widgets.get(index))
                            .is_some_and(|w| w.accepts_typed_value());
                    self.alerts.canvas_hint = editable.then_some(CanvasHint::Control);
                } else if self.alerts.canvas_hint == Some(CanvasHint::Control) {
                    self.alerts.canvas_hint = None;
                }
                // A control that an edit took off the panel let go of the
                // keys with the edit: the status line keeps saying what the
                // edit did.
                if held || control.is_some() {
                    self.hint_at_the_pane();
                }
            }
            // A step grid's press is a step of its own, held through the
            // double-click window (`grid_edits.rs`). Its release does not
            // end the step: the click group's end does, after it sends the
            // last value.
            CanvasEvent::GridPress {
                module,
                widget,
                lane,
                step,
                again,
            } => self.grid_press(
                crate::edits::GridCell {
                    tile: module,
                    widget,
                    lane,
                    step,
                },
                again,
            ),
            CanvasEvent::GridEdit {
                module,
                widget,
                edit,
                moving,
                shows,
            } => self.grid_edit(module, widget, &edit, moving, shows),
            CanvasEvent::GridRelease { moved, hold_for, .. } => self.grid_release(moved, hold_for),
            CanvasEvent::GridCancel { .. } => self.grid_cancel(),
            // A curve's press is a step of its own, as a step grid's is,
            // and ends at its release (`curve_edits.rs`).
            CanvasEvent::CurvePress { module, widget } => self.curve_press(module, widget),
            CanvasEvent::CurveEdit {
                module,
                widget,
                edit,
                moving,
            } => self.curve_edit(module, widget, &edit, moving),
            CanvasEvent::CurveRelease { .. } => self.grid_release(true, std::time::Duration::ZERO),
            CanvasEvent::CurveCancel { .. } => self.grid_cancel(),
            CanvasEvent::GestureStart => {
                // An arrow key still held in another view has a step of its
                // own.
                self.arrow_event(ArrowEvent::End);
                self.close_slider_gesture();
                self.session.edits.start_gesture();
                self.begin_edit();
            }
            CanvasEvent::GestureEnd => {
                // A contour's or a split face's axis rescales when the drag ends
                // (module-faces.md, The contour form), and an upright handle
                // takes the side with room.
                let axes = self.session.gestures.end_axes();
                let sides = self.session.values.release_sides();
                if self.session.gestures.end_depth() || axes || sides {
                    self.refresh_values();
                }
                self.end_gesture();
            }
            CanvasEvent::ArrowStep { at } => {
                // An arrow on a chord list whose grid's edit waits for room
                // joins that edit's step, as its pick does.
                let focus = self.a11y.focus_in(view);
                let joins = focus.is_some_and(|(tile, widget)| self.chord_arrow_joins_waiting(tile, widget));
                if !joins {
                    self.arrow_event(ArrowEvent::Step(at));
                }
            }
            CanvasEvent::ArrowPressed { at } => {
                // A key press ends a screen reader's group, which the
                // canvas was shown as an open edit group.
                self.reader_event(crate::edits::ReaderEvent::Close);
                self.arrow_event(ArrowEvent::Pressed(at));
            }
            CanvasEvent::ArrowReleased { at } => self.arrow_event(ArrowEvent::Released(at)),
            CanvasEvent::EditGroupEnd => {
                self.reader_event(crate::edits::ReaderEvent::Close);
                self.arrow_event(ArrowEvent::End);
            }
            CanvasEvent::EditGroupDue { at } => {
                self.reader_event(crate::edits::ReaderEvent::Due(at));
                self.arrow_event(ArrowEvent::Due(at));
                let waiting = self.session.grid.waiting();
                self.click_event(crate::edits::ClickEvent::Due { at, waiting });
                // A drag's wait shows once it has lasted long enough.
                self.refresh_engine_busy();
            }
            CanvasEvent::Select(ids) => {
                self.session.outline.focus_port = None;
                self.alerts.canvas_hint = None;
                if !ids.is_empty() {
                    self.canvas_selected();
                }
                self.session.selection = ids.into_iter().collect();
            }
            CanvasEvent::TabOut { back } => match view {
                View::Canvas => self.tab_out_of_canvas(back),
                View::Pane => self.tab_out_of_pane(back),
                View::Larger => self.tab_out_of_larger(back),
            },
            CanvasEvent::AddStep { module, widget } => self.add_chord_step(view, module, widget),
            CanvasEvent::OpenLarger { module, widget } => self.open_larger(view, module, widget),
            CanvasEvent::SelectByKey(id) => {
                self.session.outline.focus_port = None;
                self.canvas_selected();
                self.session.selection = [id].into();
                self.focus_by_key = true;
                let has_controls = self
                    .session
                    .scene
                    .module(id)
                    .is_some_and(|m| m.panel.widgets.iter().any(|w| w.is_control() && !w.hidden));
                self.alerts.canvas_hint = has_controls.then_some(CanvasHint::Module);
            }
            CanvasEvent::Move { ids, delta } => {
                for id in &ids {
                    if let Some(p) = self.session.positions.get_mut(id) {
                        p.0 += delta.x;
                        p.1 += delta.y;
                    }
                }
                self.session.scene.move_modules(&ids, delta);
            }
            CanvasEvent::Resize { module, size } => {
                if let Some(tile) = self.session.scene.module(module).filter(|tile| tile.is_growable()) {
                    let min = tile.minimum_size();
                    let min_w = (min.width / kudelma_canvas::GRID).ceil() as u8;
                    let min_h = (min.height / kudelma_canvas::GRID).ceil() as u8;
                    let size = (size.0.clamp(min_w, min_w.max(64)), size.1.clamp(min_h, min_h.max(64)));
                    let unit = kudelma_canvas::GRID;
                    let wished = kudelma_ui_core::Size::new(f32::from(size.0) * unit, f32::from(size.1) * unit);
                    let free = self.session.scene.free_tile_size(module, wished);
                    let size = ((free.width / unit) as u8, (free.height / unit) as u8);
                    let current = (
                        (tile.width() / kudelma_canvas::GRID) as u8,
                        (tile.height() / kudelma_canvas::GRID) as u8,
                    );
                    if size != current {
                        if size == (min_w, min_h) {
                            self.session.sizes.remove(&module);
                        } else {
                            self.session.sizes.insert(module, size);
                        }
                        self.refresh_scene();
                    }
                }
            }
            CanvasEvent::Connect { from, to } => {
                // A layer or select level holds only its members, unwired.
                if let Some(why) = self.session.hierarchy.level_refusal(&self.session.level) {
                    self.alerts.warn(why);
                    return;
                }
                let graph = self.session.controller.graph();
                let both_modules =
                    graph.node(ModuleId(from.module)).is_some() && graph.node(ModuleId(to.module)).is_some();
                if !both_modules {
                    // A port or sub-patch tile at one end: a boundary record.
                    if self.connect_through_hierarchy(from, to) {
                        self.note_patched(to.module, to.index);
                    }
                    return;
                }
                let output = OutputRef {
                    module: ModuleId(from.module),
                    port: from.index,
                };
                let input = InputRef {
                    module: ModuleId(to.module),
                    port: to.index,
                };
                let through_port = self.link_into_shown(to);
                match self.session.controller.connect(output, input) {
                    Ok(_) => {
                        // The record that held the old cable goes with it,
                        // after the connect, so a refusal changes nothing.
                        if through_port && let Some(to_end) = self.level_end(to) {
                            let level = self.session.level.clone();
                            self.change_hierarchy("connect", |h, graph| {
                                h.disconnect(&level, &to_end);
                                h.keep_direct_cable(graph, output, input);
                                Ok(())
                            });
                        }
                        if self.commit() {
                            self.note_patched(to.module, to.index);
                        }
                    }
                    Err(e) => self.alerts.warn(e.to_string()),
                }
            }
            CanvasEvent::Assign {
                from,
                module,
                widget,
                part,
            } => {
                if let Some(target) = self.control_target(module, crate::surface::WidgetIndex(widget), part) {
                    let source = OutputRef {
                        module: ModuleId(from.module),
                        port: from.index,
                    };
                    self.assign(source, target.module, target.index);
                }
            }
            CanvasEvent::DragDepth {
                module,
                widget,
                part,
                pinned,
                delta,
            } => self.drag_depth(module, widget, part, pinned, delta),
            CanvasEvent::Disconnect(port) => {
                let input = InputRef {
                    module: ModuleId(port.module),
                    port: port.index,
                };
                if self.session.controller.graph().node(input.module).is_none() || self.link_into_shown(port) {
                    // The cable is a boundary record: on a port or sub-patch
                    // tile, or into a module from a port.
                    self.disconnect_through_hierarchy(port);
                } else if self.session.controller.disconnect(input).is_ok() {
                    self.commit();
                }
            }
            CanvasEvent::HoldAxis { module, widget, part } => {
                if let Some(target) = self.control_target(module, crate::surface::WidgetIndex(widget), part) {
                    self.hold_fan_axis(target.module);
                }
            }
            CanvasEvent::SetControl {
                module,
                widget,
                part,
                position,
            } => {
                if let Some(target) = self.control_target(module, crate::surface::WidgetIndex(widget), part) {
                    let known = self.known_values(target.module, target.index, &target.spec);
                    let value = scene::control_value(target.kind, &target.spec, position, &known);
                    if self.session.edits.gesture_open() {
                        self.hold_face_axes(target.module, target.index);
                        self.hold_handle_sides(module);
                    }
                    self.set_param(target.module.0, target.index, value);
                }
            }
            CanvasEvent::SetValue {
                module,
                widget,
                part,
                value,
            } => {
                if let Some(target) = self.control_target(module, crate::surface::WidgetIndex(widget), part) {
                    // As sent, kept in range (ui-layer.md, section 7, rule 5).
                    self.set_param(target.module.0, target.index, target.spec.clamp(value));
                }
            }
            CanvasEvent::TypedValue { module, widget, text } => {
                self.typed_value(module, widget, ControlPart::Main, &text)
            }
            CanvasEvent::TypedPart {
                module,
                widget,
                part,
                text,
            } => self.typed_value(module, widget, part, &text),
            CanvasEvent::ButtonPressed { module, widget } => {
                self.press_button(view, module, widget);
            }
            CanvasEvent::ButtonReleased { module, widget } => {
                self.release_button(view, module, widget);
            }
            CanvasEvent::KeyDown { module, widget, key } => self.press_key(view, module, widget, key),
            CanvasEvent::KeyUp { module, widget, key } => self.release_key(view, module, widget, key),
            CanvasEvent::KeyLatch { module, widget, key } => self.latch_key(view, module, widget, key),
            CanvasEvent::KeysUnlatch { module, widget } => self.unlatch_keys(module, widget),
            CanvasEvent::KeysOctave { module, widget, up } => {
                if let Some((module, _, octave)) = self.keys_target(module, widget) {
                    let node = self.session.controller.graph().node(module);
                    if let Some((now, spec)) = node.map(|n| (n.params[octave], n.descriptor.params[octave])) {
                        let next = spec.clamp(now + if up { 1.0 } else { -1.0 });
                        self.set_param(module.0, octave, next);
                    }
                }
            }
            CanvasEvent::ButtonArrow { module, widget, high } => {
                self.apply_button(module, widget, |mode, current| mode.arrow(current, high));
            }
            CanvasEvent::ResetControl { module, widget, part } => self.reset_control(module, widget, part),
            CanvasEvent::Learn { module, widget } => self.learn_press(module, widget),
            CanvasEvent::ProbeMenu {
                output,
                world,
                at,
                area,
            } => {
                self.close_slider_gesture();
                self.overlays
                    .open(Overlay::Menu(ContextMenu::Probe(probe_menu::ProbeMenu::open(
                        output,
                        world,
                        at,
                        area,
                    ))));
            }
            CanvasEvent::TileMenu {
                module,
                widget,
                at,
                area,
                cell,
                point,
                by_key,
            } => {
                self.overlays.open(Overlay::Menu(ContextMenu::Tile {
                    module,
                    widget,
                    cell,
                    point,
                    at: Point::new(
                        at.x.min(area.x + area.width - 140.0).max(area.x),
                        at.y.min(area.y + area.height - 36.0).max(area.y),
                    ),
                }));
                // Opened from the keyboard, it starts on its first item, so
                // Enter picks at once; opened by the pointer, on none
                // (ui-layer.md, section 6, rule 8).
                if by_key {
                    self.overlays.set_menu_highlight(Some(0));
                    // The highlight is the runtime's focus, with a ring as
                    // the keys put it there (row 3d).
                    if let Some(first) = self.menu_model().and_then(|menu| menu.items.into_iter().next()) {
                        self.effect(kudelma_ui::Effects::focus(first.id));
                    }
                }
            }
            CanvasEvent::OpenBrowser { placement, at, area } => {
                self.close_slider_gesture();
                let roles = self.session.controller.registry().roles().collect();
                // The list leaves out what the patch would refuse, asked of
                // the same function adding asks (module-browser.md, Rows
                // that cannot be added).
                let modules = self
                    .modules
                    .iter()
                    .copied()
                    .filter(|d| self.refuses(d).is_none())
                    .collect();
                self.overlays.open(Overlay::Browser(
                    browser::Browser::open(modules, placement, at, area)
                        .with_builtins(&crate::builtin::ALL)
                        .with_roles(roles),
                ));
            }
            CanvasEvent::ClearClip { module, widget } => {
                let module = crate::surface::part_tile(&self.session.hierarchy, module);
                self.reset_clip((module, widget), false);
            }
            CanvasEvent::ResetMeter { module, widget } => {
                let module = crate::surface::part_tile(&self.session.hierarchy, module);
                self.reset_clip((module, widget), true);
            }
            // A tile's meter has no menu of its own: the tile has one.
            CanvasEvent::MeterMenu { .. } => {}
            // Only a face whose archetype gives a double-click acts on it:
            // Divide's resets its counts.
            CanvasEvent::FaceDoubleClicked { module, widget } => {
                if self.counts_face(module, widget).is_some() {
                    self.reset_counts(module);
                }
            }
            CanvasEvent::VisibleDisplays(ids) => {
                self.set_visible_displays(view, ids);
                self.sync_probes();
                self.refresh_values();
            }
            CanvasEvent::VisibleControls(ids) => {
                self.session.seen.of_mut(view).controls = Some(ids.into_iter().collect());
                // A control that comes on screen shows its live dot where it
                // is now, not where it was when it left.
                self.update_live_values(self.clock.now());
            }
            CanvasEvent::TraceDetail(full) => {
                self.session.seen.of_mut(view).full_traces = full;
                self.publish_watch();
            }
            CanvasEvent::ToggleRun => self.toggle_run(),
            CanvasEvent::Delete(ids) => {
                self.delete_modules(&ids);
            }
            // The app reads the clipboard first, in `update`.
            CanvasEvent::Paste { .. } => {}
            CanvasEvent::OpenTile(id) => self.open_tile(id),
            // Each level keeps its camera for the session.
            CanvasEvent::Camera(camera) => {
                self.session.cameras.insert(self.session.level.clone(), camera);
                // Icons view's map is worked out once the zoom nears the
                // Reduced step's edge (zoom-to-icons.md).
                self.refresh_icons();
                // A scope's drawn size follows the zoom. The list is updated
                // in place, so no thread restarts.
                self.publish_watch();
            }
        }
    }
}
