//! A face's keys and handles (module-faces.md, A face as a focus stop, A
//! face as a panel widget).
//!
//! A face is one focus stop. With one handle the arrows move it; with several
//! it has an inside, as every composite widget does (panel-widgets.md, rule
//! 4). Every arrow on a handle's axis is an arrow on its knob twin: the
//! twin's `arrow_step`, and the twin's value event, so the handle and the
//! knob cannot step apart (ADR-0055). Home, End, Page Up, and Page Down are
//! not the handle's: they go on to the canvas. S reads the face's whole
//! state into the status line, once per press.

use super::focus::FaceFocus;
use super::panel_input::KeyPress;
use super::*;
use crate::face::{FaceLayout, FaceValue, FaceView};

/// Which way an arrow moves a handle: along its main axis, or across it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Axis {
    /// Left and Right: the `along` parameter.
    Along,
    /// Up and Down: the `across` parameter, or `along` on a handle with
    /// none, as on a knob.
    Across,
}

/// A drag on a handle whose twin is a choice: it snaps to the choice
/// whose true place is nearest the pointer along the axis, and a tie goes
/// to the lower index. The pointer's place is not stopped at the axis's
/// ends (module-faces.md, A choice as a handle's twin). A whole number's
/// handle snaps the same way, to the nearest of its stops, wherever they
/// stand on the face (A whole number's handle). It keeps only which
/// handle it holds: each move reads the face's places and the camera as
/// they are then, so a tempo change or a pan during the drag counts.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct ChoiceDrag {
    /// The face's widget on the tile.
    widget: usize,
    /// The handle on the face.
    handle: usize,
}

/// A drag of a handle that has a track: it keeps where the handle and the
/// pointer were along the handles' axis at the press, as shares of it
/// ([`FaceLayout::handle_share`]), so
/// the handle moves as far as the pointer does and a press alone changes
/// nothing (module-faces.md, The bells form, The handle).
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct TrackDrag {
    /// The face's widget on the tile.
    widget: usize,
    /// The handle on the face.
    handle: usize,
    /// Where the handle was at the press.
    from: f32,
    /// Where the pointer was at the press.
    pointer: f32,
    /// The knob twin's position at the press, which a drag back to the
    /// press's place sets again, bit for bit.
    value: f32,
    /// Whether the track runs up the plot, as an upright handle's does,
    /// rather than across it.
    upright: bool,
}

/// The position `track` gives at `at` across the plot, between its two
/// nearest entries; `None` where the track leaves the value as it is, or
/// next to such a place.
pub(super) fn along_track(track: &[f32], at: f32) -> Option<f32> {
    let last = track.len().checked_sub(1)?;
    let place = at.clamp(0.0, 1.0) * last as f32;
    let low = (place.floor() as usize).min(last);
    let high = (low + 1).min(last);
    let between = place - low as f32;
    let position = if between == 0.0 {
        track[low]
    } else {
        track[low] + (track[high] - track[low]) * between
    };
    position.is_finite().then_some(position)
}

/// The index of the place in `places` nearest `at`; a tie goes to the
/// lower one.
fn nearest(places: &[f32], at: f32) -> Option<usize> {
    let mut best: Option<(usize, f32)> = None;
    for (index, place) in places.iter().enumerate() {
        let distance = (place - at).abs();
        if best.is_none_or(|(_, nearest)| distance < nearest) {
            best = Some((index, distance));
        }
    }
    best.map(|(index, _)| index)
}

/// The pointer for a handle that moves sideways, up and down, or both.
pub(super) fn axes_cursor(axes: [bool; 2]) -> Cursor {
    match axes {
        [true, false] => Cursor::ResizeHorizontal,
        [false, true] => Cursor::ResizeVertical,
        _ => Cursor::Crosshair,
    }
}

impl CanvasModel<'_> {
    /// The face at widget `widget` of `module`, with its layout and its
    /// values, if the widget is a face and is drawn.
    pub(crate) fn face_parts(&self, module: u32, widget: usize) -> Option<(&FaceView, FaceLayout, &FaceValue)> {
        let tile = self.scene.module(module)?;
        let face = tile.panel.widgets.get(widget)?.face()?;
        let rect = tile.widget_bounds(widget)?;
        let value = self.values?.get(module, widget)?.face.as_ref()?;
        Some((face, FaceLayout::new(rect, face), value))
    }

    /// True when handle `handle` of the face at `widget` has an axis shown:
    /// a handle's axis shows exactly while its knob twin does, on a face
    /// that shows (module-faces.md, Its place on a tile). A handle whose
    /// value says it has nowhere to stand is not shown either, as the Filter
    /// Bank's Spacing with one band.
    pub(crate) fn handle_shown(&self, module: u32, widget: usize, handle: usize) -> bool {
        let Some(tile) = self.scene.module(module) else {
            return false;
        };
        let shown = tile.panel.widgets.get(widget).filter(|view| !view.hidden);
        let Some(face) = shown.and_then(WidgetView::face) else {
            return false;
        };
        let stands = self
            .face_parts(module, widget)
            .and_then(|(_, _, value)| value.handles.get(handle))
            .is_none_or(|place| place.shown);
        let twin = (face.handles.get(handle))
            .is_some_and(|view| view.axes.iter().any(|axis| self.twin_shown(module, axis.twin)));
        stands && twin
    }

    /// Whether widget `twin` on tile `module` shows now: a face handle's
    /// axis moves only while its twin does.
    pub(super) fn twin_shown(&self, module: u32, twin: usize) -> bool {
        self.scene
            .module(module)
            .and_then(|tile| tile.panel.widgets.get(twin))
            .is_some_and(|widget| !widget.hidden)
    }

    /// The axis a handle moves up and down: its second, or the one that
    /// takes its place where a mode hides it; else its only one.
    fn across<'v>(&self, module: u32, view: &'v crate::face::HandleView) -> Option<&'v crate::face::AxisView> {
        let mut second = view.axes.iter().skip(1);
        second
            .clone()
            .find(|axis| self.twin_shown(module, axis.twin))
            .or_else(|| second.next())
            .or(view.axes.first())
    }

    /// The face handle whose target holds `world` on tile `module`: the
    /// widget and the handle. Where targets overlap, the handle whose
    /// centre is nearest wins, and a tie goes to the later one in the
    /// face's order, so the hit test and the hover agree whichever is drawn
    /// on top. On a tie, a handle in [`crate::face::FaceValue::yields`] gives
    /// way to one that is not (module-faces.md, Handles that overlap).
    pub(super) fn handle_at(&self, module: u32, world: Point) -> Option<(usize, usize)> {
        let tile = self.scene.module(module)?;
        (0..tile.panel.widgets.len()).find_map(|widget| {
            let (_, layout, value) = self.face_parts(module, widget)?;
            if !layout.fits {
                return None;
            }
            let mut best: Option<(usize, f32, bool)> = None;
            for (handle, place) in value.handles.iter().enumerate() {
                if !(place.shown
                    && self.handle_shown(module, widget, handle)
                    && layout.handle_target(*place).contains(world))
                {
                    continue;
                }
                let distance = layout.handle_centre(*place).distance(world);
                let yields = value.yields.contains(&handle);
                let wins = best.is_none_or(|(_, nearest, best_yields)| {
                    distance < nearest || (distance == nearest && (best_yields || !yields))
                });
                if wins {
                    best = Some((handle, distance, yields));
                }
            }
            best.map(|(handle, ..)| (widget, handle))
        })
    }

    /// The shown handles of the face at `widget`, in order.
    fn shown_handles(&self, module: u32, widget: usize) -> Vec<usize> {
        let count = self
            .scene
            .module(module)
            .and_then(|tile| tile.panel.widgets.get(widget))
            .and_then(WidgetView::face)
            .map_or(0, |face| face.handles.len());
        (0..count).filter(|&h| self.handle_shown(module, widget, h)).collect()
    }

    /// The knob twin an arrow on `axis` of handle `handle` moves, if that
    /// axis is shown, and which piece of it: `Second` for a range's high.
    fn axis_part(&self, module: u32, widget: usize, handle: usize, axis: Axis) -> Option<(usize, ControlPart)> {
        let twin = self.axis_twin(module, widget, handle, axis)?;
        let view = self
            .scene
            .module(module)?
            .panel
            .widgets
            .get(widget)?
            .face()?
            .handles
            .get(handle)?;
        let pick = match axis {
            Axis::Along => view.axes.first(),
            Axis::Across => self.across(module, view),
        }?;
        Some((
            twin,
            if pick.second {
                ControlPart::Second
            } else {
                ControlPart::Main
            },
        ))
    }

    /// The knob twin an arrow on `axis` of handle `handle` moves, if that
    /// axis is shown.
    fn axis_twin(&self, module: u32, widget: usize, handle: usize, axis: Axis) -> Option<usize> {
        let tile = self.scene.module(module)?;
        let view = tile.panel.widgets.get(widget)?.face()?.handles.get(handle)?;
        let pick = match axis {
            Axis::Along => view.axes.first(),
            Axis::Across => self.across(module, view),
        }?;
        // An axis that sets nothing now does not move, as Frequency with a
        // cable in Modulator (module-faces.md, The split face).
        if matches!(axis, Axis::Along) && self.is_still(module, widget, handle) {
            return None;
        }
        self.twin_shown(module, pick.twin).then_some(pick.twin)
    }

    /// True while handle `handle`'s axis across the face sets nothing.
    fn is_still(&self, module: u32, widget: usize, handle: usize) -> bool {
        let value = self.values.and_then(|values| values.get(module, widget)?.face.as_ref());
        value.is_some_and(|face| face.still.contains(&handle))
    }

    /// Moves a handle's axis as an arrow on its knob twin does: the twin's
    /// own step, Shift finer, and the twin's value event.
    fn step_handle(
        &self,
        (module, widget): (u32, usize),
        handle: usize,
        key: Key,
        shift: bool,
        now: Instant,
        out: &mut Reaction,
    ) {
        let axis = if matches!(key, Key::Left | Key::Right) {
            Axis::Along
        } else {
            Axis::Across
        };
        let Some((twin, part)) = self.axis_part(module, widget, handle, axis) else {
            return;
        };
        let Some(kind) = self.widget_kind(module, twin) else {
            return;
        };
        let up = matches!(key, Key::Up | Key::Right);
        let (low, high) = (
            self.part_position(module, twin, ControlPart::Main),
            self.part_position(module, twin, ControlPart::Second),
        );
        // An arrow on the twin: a range's piece steps as the range's own
        // arrow moves that piece, stopping at the other.
        let next = if let WidgetViewKind::Range { .. } = kind {
            Some(crate::controls::range_piece_step(part, low, high, up, shift))
        } else {
            arrow_step(kind, ControlPart::Main, low, 0.0, up, shift)
        };
        let Some((next_low, next_high)) = next else {
            return;
        };
        self.arrow_step(now, out);
        let (before, after) = if part == ControlPart::Second {
            (high, next_high)
        } else {
            (low, next_low)
        };
        if after != before {
            self.set_part(out, module, twin, part, after);
        }
    }

    /// A key on a focused face. True if the face used it. Tab leaves the face
    /// from any state and goes on to the panel's Tab; Home, End, and the
    /// Page keys go on to the canvas.
    pub(super) fn face_keys(
        &self,
        state: &mut CanvasInput,
        press: KeyPress<'_>,
        now: Instant,
        out: &mut Reaction,
    ) -> bool {
        let KeyPress {
            key,
            modifiers,
            text,
            repeat,
        } = press;
        let Some((module, widget)) = state.focus.control() else {
            return false;
        };
        if self.face_parts(module, widget).is_none() || self.learn.is_some() {
            return false;
        }
        if modifiers.shortcut() || modifiers.alt {
            return false;
        }
        // S reads the face's whole state, once per press: key repeat posts
        // nothing (module-faces.md, Reading a face's whole state).
        if text.is_some_and(|t| t.eq_ignore_ascii_case("s")) {
            if !repeat {
                self.emit(out, CanvasEvent::ReadFace { module, widget });
            }
            return true;
        }
        let handles = self.shown_handles(module, widget);
        let inside = state.focus.face_handle();
        match *key {
            Key::Tab => {
                state.focus.set_face_handle(None);
                false
            }
            named @ (Key::Up | Key::Down | Key::Left | Key::Right) => {
                match (handles.as_slice(), inside) {
                    // No handle: the arrows do nothing, and the face keeps
                    // its focus.
                    ([], _) => {}
                    // One handle moves, picked by a press or not: a face
                    // with one handle has no inside. A grabbed one moves.
                    ([only], _) => self.step_handle((module, widget), *only, named, modifiers.shift, now, out),
                    (_, Some(FaceFocus { handle, grab: true })) => {
                        self.step_handle((module, widget), handle, named, modifiers.shift, now, out)
                    }
                    // Inside, the arrows move between handles and stop at
                    // the ends.
                    (_, Some(FaceFocus { handle, grab: false })) => {
                        let at = handles.iter().position(|&h| h == handle).unwrap_or(0);
                        let next = if matches!(named, Key::Right | Key::Down) {
                            (at + 1).min(handles.len() - 1)
                        } else {
                            at.saturating_sub(1)
                        };
                        state.focus.set_face_handle(Some(FaceFocus {
                            handle: handles[next],
                            grab: false,
                        }));
                    }
                    // Several handles, outside: nothing moves until Enter.
                    (_, None) => {}
                }
                true
            }
            Key::Enter | Key::Space if handles.len() > 1 => {
                if !repeat {
                    match inside {
                        None if *key == Key::Enter => state.focus.set_face_handle(Some(FaceFocus {
                            handle: handles[0],
                            grab: false,
                        })),
                        Some(face) => state.focus.set_face_handle(Some(FaceFocus {
                            grab: !face.grab,
                            ..face
                        })),
                        None => {}
                    }
                }
                true
            }
            // An accidental Space or Enter on a face never reaches Run.
            Key::Enter | Key::Space => true,
            Key::Escape => match inside {
                Some(face) if face.grab => {
                    state.focus.set_face_handle(Some(FaceFocus { grab: false, ..face }));
                    true
                }
                Some(_) if handles.len() > 1 => {
                    state.focus.set_face_handle(None);
                    true
                }
                _ => false,
            },
            _ => false,
        }
    }

    /// The controls a face's handle moves, its knob twins: one, or two
    /// where each axis moves its own. An axis that moves the same control
    /// as the other counts once.
    pub(super) fn handle_twins(&self, module: u32, widget: usize, handle: usize) -> Vec<usize> {
        [Axis::Along, Axis::Across]
            .into_iter()
            .filter_map(|axis| self.axis_twin(module, widget, handle, axis))
            .fold(Vec::new(), |mut twins, twin| {
                if !twins.contains(&twin) {
                    twins.push(twin);
                }
                twins
            })
    }

    /// Whether a handle moves only up and down: a level handle, whose one axis
    /// follows the pointer as an across axis does.
    fn is_upright(&self, module: u32, widget: usize, handle: usize) -> bool {
        self.scene
            .module(module)
            .and_then(|tile| tile.panel.widgets.get(widget)?.face()?.handles.get(handle))
            .is_some_and(|view| view.upright)
    }

    /// The twins that a drag of handle `handle` moves now: the one that
    /// follows the pointer sideways, and the one that follows it up and down.
    fn handle_axes(&self, module: u32, widget: usize, handle: usize) -> [Option<(usize, ControlPart)>; 2] {
        let along = self.axis_part(module, widget, handle, Axis::Along);
        if self.is_upright(module, widget, handle) {
            return [None, along];
        }
        let across = self.axis_part(module, widget, handle, Axis::Across);
        [along, across.filter(|twin| Some(*twin) != along)]
    }

    /// The pointer over handle `handle`: the ways a drag moves it now.
    pub(super) fn handle_cursor(&self, module: u32, widget: usize, handle: usize) -> Cursor {
        axes_cursor(self.handle_axes(module, widget, handle).map(|axis| axis.is_some()))
    }

    /// A press on a face's handle: the tile is selected, the face takes the
    /// focus with no ring, as a press on the twin does, and a drag moves
    /// the handle's parameters through their twins. A second press soon
    /// after resets them (panel-widgets.md, Face).
    pub(super) fn press_handle(
        &self,
        state: &mut CanvasInput,
        (module, widget, handle): (u32, usize, usize),
        screen: Point,
        now: Instant,
        out: &mut Reaction,
    ) {
        self.select_for_edit(module, out);
        state.focus.set(module, widget, false);
        state.focus.set_face_handle(Some(FaceFocus { handle, grab: false }));
        let twins = self.handle_twins(module, widget, handle);
        // A double-click is two presses on the same handle: two handles of
        // one face are two targets.
        let double = state
            .last_handle_click
            .is_some_and(|(at, m, w, h, _)| (m, w, h) == (module, widget, handle) && now - at < DOUBLE_CLICK);
        if double {
            state.last_handle_click = None;
            for twin in twins {
                self.emit(
                    out,
                    CanvasEvent::ResetControl {
                        module,
                        widget: twin,
                        part: ControlPart::Main,
                    },
                );
            }
            return;
        }
        state.last_handle_click = Some((now, module, widget, handle, screen));
        let axes = self.handle_axes(module, widget, handle);
        let axes = axes.map(|twin| twin.map(|(twin, part)| (twin, part, self.part_position(module, twin, part))));
        let upright = self.is_upright(module, widget, handle);
        // Which way the handle goes as its value rises is the face's now,
        // taken at the press (module-faces.md, The level form).
        let falls = self
            .face_parts(module, widget)
            .is_some_and(|(_, _, value)| value.falls.get(handle).copied().unwrap_or(false));
        // A handle on a choice the face places, or on a whole number with
        // stops, snaps from where the pointer is.
        let snaps = self.face_parts(module, widget).is_some_and(|(_, _, value)| {
            value.choices.get(handle).is_some_and(|places| !places.is_empty())
                || value.stops.get(handle).is_some_and(|stops| !stops.is_empty())
        });
        let choice = snaps.then_some(ChoiceDrag { widget, handle });
        // A handle with a track keeps its place and the pointer's, so the
        // drag moves it as far as the pointer moves.
        let world = state.camera.to_world(screen);
        let track = self.face_parts(module, widget).and_then(|(_, layout, value)| {
            value.tracks.get(handle).filter(|track| !track.is_empty())?;
            let place = value.handles.get(handle)?;
            let (twin, part) = axes.into_iter().flatten().next().map(|(twin, part, _)| (twin, part))?;
            Some(TrackDrag {
                widget,
                handle,
                from: if upright { place.y } else { place.x },
                pointer: if upright {
                    layout.handle_share_up(world.y)
                } else {
                    layout.handle_share(world.x)
                },
                value: self.part_position(module, twin, part),
                upright,
            })
        });
        self.begin(
            state,
            Interaction::Handle {
                module,
                widget,
                handle,
                last: screen,
                axes,
                falls,
                choice,
                track,
            },
            out,
        );
    }

    /// The twin's position for the choice or the stop nearest the pointer
    /// at `world` on the drag's face, from the places the face gives now
    /// and its plot now: a choice's index, or a stop's position.
    fn nearest_position(&self, module: u32, drag: ChoiceDrag, world: Point) -> Option<f32> {
        let (_, layout, value) = self.face_parts(module, drag.widget)?;
        if let Some(stops) = value.stops.get(drag.handle).filter(|stops| !stops.is_empty()) {
            let away: Vec<f32> = stops
                .iter()
                .map(|stop| layout.handle_centre(stop.place).distance(world))
                .collect();
            return nearest(&away, 0.0).map(|index| stops[index].position);
        }
        let places = value.choices.get(drag.handle)?;
        nearest(places, (world.x - layout.plot.x) / layout.plot.width.max(f32::EPSILON)).map(|index| index as f32)
    }

    /// Moves the face handle held by the pointer, now at `screen`, by how
    /// far the pointer moved since the last move. A falling handle's value
    /// rises as the pointer moves down, or left for a sideways handle, so
    /// that axis of its drag turns over (module-faces.md, The level form).
    pub(super) fn move_handle(&self, state: &mut CanvasInput, screen: Point, out: &mut Reaction) {
        let pointer = state.camera.to_world(screen);
        let fine = state.modifiers.shift;
        let zoom = state.camera.zoom;
        let Interaction::Handle {
            module,
            widget,
            handle,
            last,
            axes,
            falls,
            choice,
            track,
            ..
        } = &mut state.interaction
        else {
            return;
        };
        let moved = screen - *last;
        *last = screen;
        // A drag is no click: a quick next press must not reset the value. A
        // hand that shakes a little on a double-click drags nothing.
        let shaken = |(.., at): &(Instant, u32, usize, usize, Point)| at.distance(screen) <= CLICK_SLOP;
        state.last_handle_click = state.last_handle_click.filter(shaken);
        if let Some(drag) = *track {
            self.drag_track(*module, axes, drag, pointer, out);
            return;
        }
        // A level handle has no axis across, so its up and down turn over; a
        // sideways handle's left and right do.
        let moved = match (*falls, axes[0].is_some()) {
            (false, _) => moved,
            (true, false) => Vector::new(moved.x, -moved.y),
            (true, true) => Vector::new(-moved.x, moved.y),
        };
        if choice.is_none()
            && let Some(axis) = axes[0].as_mut()
            && let Some((_, layout, value)) = self.face_parts(*module, *widget)
            && let Some(ends) = value.travel.get(*handle).copied().flatten()
        {
            self.drag_along(*module, axis, (moved.x, layout.plot.width * zoom, ends), fine, out);
            return;
        }
        self.drag_handle(*module, (axes, choice), (moved, pointer), fine, out);
    }

    /// A handle dragged by `moved` screen pixels along a plot `wide` pixels
    /// wide, whose ends are the positions `ends` of its twin: it follows the
    /// pointer and stops at the ends, Shift 10 times finer. The face's axis is
    /// held first, so the ends stay until the release (module-faces.md, The
    /// voice fan).
    fn drag_along(
        &self,
        module: u32,
        (twin, part, position): &mut (usize, ControlPart, f32),
        (moved, wide, [low, high]): (f32, f32, [f32; 2]),
        fine: bool,
        out: &mut Reaction,
    ) {
        if !self.twin_shown(module, *twin) {
            return;
        }
        let share = moved / wide.max(f32::EPSILON) * if fine { 0.1 } else { 1.0 };
        let next = (*position + share * (high - low)).clamp(low, high);
        if next == *position {
            return;
        }
        *position = next;
        let (widget, part) = (*twin, *part);
        self.emit(out, CanvasEvent::HoldAxis { module, widget, part });
        self.emit(
            out,
            CanvasEvent::SetControl {
                module,
                widget,
                part,
                position: next,
            },
        );
    }

    /// A handle with a track dragged to `pointer`, the pointer's place in
    /// the world now: its twin takes the position the track gives where the
    /// handle is now, as far from its place at the press as the pointer is
    /// from its own. Past the track's end the value stays (module-faces.md,
    /// The bells form, The handle).
    fn drag_track(
        &self,
        module: u32,
        axes: &mut super::HandleAxes,
        drag: TrackDrag,
        pointer: Point,
        out: &mut Reaction,
    ) {
        // An upright handle's one axis is its second.
        let Some((twin, part, position)) = axes.iter_mut().find_map(Option::as_mut) else {
            return;
        };
        if !self.twin_shown(module, *twin) {
            return;
        }
        let Some((_, layout, value)) = self.face_parts(module, drag.widget) else {
            return;
        };
        let Some(track) = value.tracks.get(drag.handle) else {
            return;
        };
        let now = if drag.upright {
            layout.handle_share_up(pointer.y)
        } else {
            layout.handle_share(pointer.x)
        };
        // At the press's place, by a move straight up or down or a drag
        // back, the value is the press's: the track is read between its
        // places, so that place may read a hair off it.
        let next = if now == drag.pointer {
            drag.value
        } else {
            let Some(next) = along_track(track, drag.from + now - drag.pointer) else {
                return;
            };
            next
        };
        if next != *position {
            *position = next;
            self.set_part(out, module, *twin, *part, next);
        }
    }

    /// A handle dragged by `moved` screen pixels: across moves `along`,
    /// up moves `across`, or a level handle's one axis, each through its
    /// knob twin's throw, Shift 10 times finer (module-faces.md, How a
    /// handle moves). A choice handle snaps to the choice nearest
    /// `pointer`, the pointer's place in the world now.
    pub(super) fn drag_handle(
        &self,
        module: u32,
        (axes, choice): (&mut super::HandleAxes, &Option<ChoiceDrag>),
        (moved, pointer): (Vector, Point),
        fine: bool,
        out: &mut Reaction,
    ) {
        // A choice moves along x to the nearest choice's place: its select
        // has no finer step, so Shift changes nothing. A mode that hides the
        // handle during the drag, as Seconds hides Note, stops it writing:
        // a hidden parameter never changes under the pointer. It compares
        // with the select's value now, not the press's, so a change made
        // elsewhere during the drag is put back to the pointer's choice.
        if let (Some(drag), Some((twin, part, position))) = (choice, axes[0].as_mut()) {
            if !self.handle_shown(module, drag.widget, drag.handle) {
                return;
            }
            // Two whole numbers of the widest range stand further apart than
            // this, so it only takes up the rounding of a position.
            const SAME: f32 = 1e-4;
            if let Some(next) = self.nearest_position(module, *drag, pointer)
                && (next - self.part_position(module, *twin, *part)).abs() > SAME
            {
                *position = next;
                self.set_part(out, module, *twin, *part, *position);
            }
            return;
        }
        for (index, axis) in axes.iter_mut().enumerate() {
            let Some((twin, part, position)) = axis else {
                continue;
            };
            // An axis shows while its knob twin does. A mode that hides the
            // twin during the drag, as Notes hides Time, stops that axis
            // writing, as for a choice above.
            if !self.twin_shown(module, *twin) {
                continue;
            }
            let delta = if index == 0 { moved.x } else { -moved.y };
            let next = ValueDrag::KNOB.moved(*position, delta, fine);
            if next != *position {
                *position = next;
                self.emit(
                    out,
                    CanvasEvent::SetControl {
                        module,
                        widget: *twin,
                        part: *part,
                        position: next,
                    },
                );
            }
        }
    }
}

#[cfg(test)]
mod tests;
