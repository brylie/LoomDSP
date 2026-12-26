//! A step grid takes the pointer (panel-widgets.md, Step grid, Pointer): a
//! gate cell flips on press and a drag paints, a value cell's drag changes
//! it as a fader does, Alt draws, a cell of both lanes flips on release,
//! and a second press on the same cell resets it. The canvas sends what
//! the pointer did; the app edits the pattern and owns the undo step.

mod bars;
pub(super) use bars::arrow_by;
pub use bars::{BARS_GRAB_HINT, BARS_HINT, bar_step};

use super::*;
use crate::data_view::{GridData, GridPlace, GridView, LaneForm};
use crate::scene::WidgetViewKind;
use event::GridEdit;
use focus::GridFocus;

/// What the status line says over a gate cell (panel-widgets.md, Step
/// grid, Status line).
pub const GATE_HINT: &str = "Click to flip. Drag to paint a run.";

/// The status line over the Keys widget in learn mode: a press there does
/// nothing, as the keys hold transient parameters that cannot be learned.
pub const KEYS_LEARN_HINT: &str = "The keys cannot be learned.";
/// What the status line says over a value cell.
pub const VALUE_HINT: &str = "Drag up or down to change. Alt-drag to draw. Double-click to reset.";
/// What the status line says over a cell of both lanes.
pub const BOTH_HINT: &str = "Click to flip. Drag up or down to change the value. Alt-drag to draw.";
/// What the status line says over a chord cell, which takes no press.
pub const CHORD_HINT: &str = "Chords are set by the module.";
/// [`GATE_HINT`] on a grid that has somewhere to scroll.
pub const GATE_SCROLL_HINT: &str = "Click to flip. Drag to paint a run. Shift and the wheel scrolls.";
/// [`VALUE_HINT`] on a grid that has somewhere to scroll.
pub const VALUE_SCROLL_HINT: &str =
    "Drag up or down to change. Alt-drag to draw. Double-click to reset. Shift and the wheel scrolls.";
/// [`BOTH_HINT`] on a grid that has somewhere to scroll.
pub const BOTH_SCROLL_HINT: &str =
    "Click to flip. Drag up or down to change the value. Alt-drag to draw. Shift and the wheel scrolls.";
/// [`CHORD_HINT`] on a grid that has somewhere to scroll.
pub const CHORD_SCROLL_HINT: &str = "Chords are set by the module. Shift and the wheel scrolls.";
/// What the status line says over a chord cell of a grid with chord lists
/// (p2-modules.md, The chord picker): a click selects it, and the lists set
/// its chord.
pub const CHORD_PICK_HINT: &str = "Click to select. The lists below set its chord.";
/// The same in a lane whose steps can be added and taken out.
pub const CHORD_ROW_HINT: &str = "Click to select. Right-click to remove.";
/// [`CHORD_ROW_HINT`] on a grid that has somewhere to scroll.
pub const CHORD_ROW_SCROLL_HINT: &str = "Click to select. Right-click to remove. Shift and the wheel scrolls.";
/// [`CHORD_PICK_HINT`] in the larger view, which holds no lists.
pub const CHORD_LARGER_HINT: &str = "Click to select. The lists on its panel set its chord.";
/// [`CHORD_PICK_HINT`] on a grid that has somewhere to scroll.
pub const CHORD_PICK_SCROLL_HINT: &str = "Click to select. The lists below set its chord. Shift and the wheel scrolls.";

/// How a press on a step grid's cell goes on while the pointer is down.
#[derive(Debug, Clone, PartialEq)]
pub(super) enum GridDrag {
    /// A gate lane: each cell the pointer passes takes `on`, the state the
    /// pressed cell took. `last` is the step it passed last, and `at` where
    /// the pointer was then, for a layout whose cells are in no line.
    Paint { on: bool, last: usize, at: Point },
    /// A value cell, changed relatively as a fader: `last` is where the
    /// pointer was along the drag, and `value` the value last sent.
    Value { drag: ValueDrag, last: f32, value: f32 },
    /// A cell of both lanes: the gate `on` flips at release if the pointer
    /// stayed within the click slop; past it, the drag changes the value,
    /// as [`GridDrag::Value`] does.
    Both {
        drag: ValueDrag,
        last: f32,
        value: f32,
        on: bool,
    },
    /// Alt held, or a plain drag on bars: each cell the pointer passes takes
    /// the value of its height in the lane. `last` is the step and value sent last.
    Draw { last: (usize, f32) },
    /// The second press of a double-click reset the cell: the rest of the
    /// drag changes nothing.
    Done,
}

/// A click on a step grid's cell, kept until the next press: a press on the
/// same cell, near it and soon enough, is a double-click.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct GridClick {
    /// When the click let go.
    pub at: Instant,
    /// The tile and the grid.
    pub module: u32,
    pub widget: usize,
    /// The cell, as (lane, step).
    pub cell: (usize, usize),
    /// Where the click pressed, on screen.
    pub screen: Point,
}

impl CanvasModel<'_> {
    /// The step grid at `world` on tile `module`, and the drawn cell under
    /// it, if any: the grid's index and the cell as (lane, step).
    pub(super) fn grid_at(&self, module: u32, world: Point) -> Option<(usize, Option<(usize, usize)>)> {
        let tile = self.scene.module(module)?;
        tile.panel.widgets.iter().enumerate().find_map(|(index, widget)| {
            let WidgetViewKind::Grid(view) = &widget.kind else {
                return None;
            };
            let rect = tile.widget_bounds(index)?;
            // The expand mark's target reaches a little past the grid.
            if widget.hidden || !(rect.contains(world) || self.expands_at(module, index, world)) {
                return None;
            }
            let cell = self
                .grid_parts(module, index)
                .and_then(|(_, origin, data)| view.cell_at(origin, data, world));
            Some((index, cell))
        })
    }

    /// True when `world` is in the square that takes a press of the expand
    /// mark of the grid at `widget`. A cell it overlaps wins, as
    /// [`Self::grid_at`] finds the cell too (panel-widgets.md, Larger view).
    pub(super) fn expands_at(&self, module: u32, widget: usize, world: Point) -> bool {
        let target = self.scene.module(module).and_then(|tile| {
            let WidgetViewKind::Grid(view) = &tile.panel.widgets.get(widget)?.kind else {
                return None;
            };
            view.expand_target(tile.widget_bounds(widget)?, self.style)
        });
        // The mark's press area reaches a little past its row: a scrollbar
        // there wins, as a cell does.
        target.is_some_and(|target| target.contains(world)) && self.bar_part_at(module, widget, world).is_none()
    }

    /// True when chord lists edit the chord cells of the grid at `widget`
    /// ([`GridView::picker`]).
    pub(super) fn grid_picks(&self, module: u32, widget: usize) -> bool {
        self.scene
            .module(module)
            .and_then(|tile| tile.panel.widgets.get(widget))
            .is_some_and(|view| matches!(&view.kind, WidgetViewKind::Grid(grid) if grid.picker))
    }

    /// The grid at widget `widget` of tile `module`, where it is and how
    /// far it is scrolled, and the data it shows. `None` before the app has
    /// given its data.
    pub(super) fn grid_parts(&self, module: u32, widget: usize) -> Option<(&GridView, GridPlace, &GridData)> {
        let tile = self.scene.module(module)?;
        let WidgetViewKind::Grid(view) = &tile.panel.widgets.get(widget)?.kind else {
            return None;
        };
        let rect = tile.widget_bounds(widget)?;
        let views = self.data?;
        let data = views.grid(module, widget)?;
        Some((view, GridPlace::new(rect.position(), views.first(module, widget)), data))
    }

    /// The pressed look of a cell of both lanes while its press may still
    /// be a click: a fill in `cell_pressed`, a strip high at the top of the
    /// cell's inside, over a band of tile colour one screen pixel high, so
    /// the fill never touches the bar. Where the bar reaches higher, the two
    /// cover its top. `px` is one screen pixel in world units. None once
    /// the pointer passed the click slop, so a value drag shows the true
    /// bar (panel-widgets.md, Step grid, Pointer).
    pub(super) fn pressed_fill(&self, state: &CanvasInput, px: f32) -> Option<[Shape; 2]> {
        let Interaction::Grid {
            module,
            widget,
            lane,
            step,
            moved: false,
            drag: GridDrag::Both { .. },
            ..
        } = &state.interaction
        else {
            return None;
        };
        let (view, origin, data) = self.grid_parts(*module, *widget)?;
        // A length that shrank under the press leaves no cell to mark.
        if *step >= data.drawn(*lane) {
            return None;
        }
        let controls = &self.style.canvas.controls;
        let inner = view.cell_rect(origin, *lane, *step).expand(-controls.cell_inset);
        let strip = controls.cell_strip.min(inner.height);
        let tile = self.style.surfaces.tile;
        let band = Rect::new(
            Point::new(inner.x, inner.y + strip),
            Size::new(inner.width, px.min(inner.height - strip).max(0.0)),
        );
        let fill = Rect::new(inner.position(), Size::new(inner.width, strip));
        let radius = controls.cell_radius.min(strip * 0.5);
        Some([
            Shape::new(band, 0.0, tile, tile, 0.0),
            Shape::new(fill, radius, controls.cell_pressed, controls.cell_pressed, 0.0),
        ])
    }

    /// Reports what the status line says over the step grid cell under the
    /// pointer, when it changed: what a press there does. The focused cell,
    /// inside a grid, comes first, with what its keys do. Nothing during a
    /// gesture, where the value shows instead, or while a pop-up has the
    /// keys.
    pub(super) fn sync_grid_hint(&self, state: &mut CanvasInput, out: &mut Reaction) {
        let idle = self.focus_policy.interactive
            && matches!(state.interaction, Interaction::Idle)
            && !state.focus.has_overlay();
        let focused = self
            .focused_grid_hint(state)
            .or_else(|| self.focused_curve_hint(state))
            .filter(|_| idle);
        let hint = focused.or(match state.hover {
            Some(Hit::Grid {
                module,
                widget,
                cell: Some((lane, _)),
            }) if idle => {
                let scrolls = self.grid_can_scroll(module, widget);
                let picks = self.grid_picks(module, widget);
                let bars = self.grid_bars(module, widget);
                let adds = (self.grid_parts(module, widget)).is_some_and(|(view, ..)| view.adds);
                self.lane_form(module, widget, lane).map(|form| match (form, scrolls) {
                    _ if bars => BARS_HINT,
                    (LaneForm::Chords, _) if picks && self.larger => CHORD_LARGER_HINT,
                    (LaneForm::Chords, false) if adds => CHORD_ROW_HINT,
                    (LaneForm::Chords, true) if adds => CHORD_ROW_SCROLL_HINT,
                    (LaneForm::Chords, false) if picks => CHORD_PICK_HINT,
                    (LaneForm::Chords, true) if picks => CHORD_PICK_SCROLL_HINT,
                    (LaneForm::Gates, false) => GATE_HINT,
                    (LaneForm::Values, false) => VALUE_HINT,
                    (LaneForm::Both, false) => BOTH_HINT,
                    (LaneForm::Chords, false) => CHORD_HINT,
                    (LaneForm::Gates, true) => GATE_SCROLL_HINT,
                    (LaneForm::Values, true) => VALUE_SCROLL_HINT,
                    (LaneForm::Both, true) => BOTH_SCROLL_HINT,
                    (LaneForm::Chords, true) => CHORD_SCROLL_HINT,
                })
            }
            Some(Hit::Widget { module, widget }) if idle && self.crossings_of(module, widget).is_some() => {
                Some(super::crossing_keys::pointer_hint(self.learn.is_some()))
            }
            Some(Hit::Widget { module, widget }) if idle && self.learn.is_none() && self.is_cases(module, widget) => {
                Some(super::case_input::CASE_HINT)
            }
            // In learn mode a press on the keys does nothing, and the
            // line says why (panel-widgets.md, Keys).
            Some(Hit::Key { .. }) if idle && self.learn.is_some() => Some(KEYS_LEARN_HINT),
            // Over the scrollbar's row or the lane names of a grid that
            // can scroll, the line says how.
            Some(Hit::Grid {
                module,
                widget,
                cell: None,
            }) if idle => state.cursor.and_then(|world| {
                if self.adds_at(module, widget, world) {
                    return Some(super::add_step::ADD_STEP_HINT);
                }
                self.scroll_hint_at(module, widget, world)
            }),
            _ => None,
        });
        if state.grid_hint != hint {
            state.grid_hint = hint;
            out.emit(CanvasEvent::GridHint(hint));
        }
    }

    /// A press that is on no cell yet: the keys leave the control they are
    /// on. In the larger view of a step grid, which has nothing else to give
    /// them to, they stay on their cell, and only its grab ends
    /// (panel-widgets.md, Step grid, In the larger view).
    pub(super) fn press_off_cells(&self, state: &mut CanvasInput) {
        match state.focus.grid_cell().filter(|_| self.larger) {
            Some(cell) => {
                state.focus.pressed();
                state.focus.set_grid_cell(Some(GridFocus { grab: false, ..cell }));
            }
            None => state.focus.clear(),
        }
    }

    /// A press on a step grid. It selects the tile and never moves it. On a
    /// drawn cell that is no chord, the grid's gesture starts: a gate flips
    /// at once, Alt draws the cell, and a second press on a clicked cell
    /// resets it.
    pub(super) fn press_grid(
        &self,
        state: &mut CanvasInput,
        (module, widget, cell): (u32, usize, Option<(usize, usize)>),
        screen: Point,
        now: Instant,
        out: &mut Reaction,
    ) {
        self.select_for_edit(module, out);
        self.press_off_cells(state);
        let click = state.last_grid_click.take();
        let Some((lane, step)) = cell else {
            let world = state.camera.to_world(screen);
            let click = if self.expands_at(module, widget, world) {
                Some(ChoiceClick::OpenLarger(module, widget))
            } else {
                (self.adds_at(module, widget, world)).then_some(ChoiceClick::AddStep(module, widget))
            };
            if click.is_some() {
                // The expand mark and the "+" act on release, as a button
                // does; a drag from one moves the tile, as from a curve's.
                state.focus.set(module, widget, false);
                let moving = Interaction::Moving {
                    ids: vec![module],
                    start: world,
                    applied: Vector::ZERO,
                    click,
                };
                self.begin(state, moving, out);
                return;
            }
            self.press_grid_bar(state, (module, widget), world, now, out);
            return;
        };
        let Some((view, origin, data)) = self.grid_parts(module, widget) else {
            return;
        };
        let shows = data.shows;
        let form = shows.form(view.lanes[lane].form);
        let Some(current) = self.shown_cell(module, widget, lane, step) else {
            return;
        };
        // A press on a drawn cell makes it the grid's current cell, a chord
        // too, so Enter goes inside there.
        state.grid_moved = Some((module, widget, lane, step));
        // The larger view is one grid, so the keys go to the pressed cell,
        // with no focus ring until a key is used.
        if self.larger {
            state.focus.set(module, widget, false);
            state.focus.set_grid_cell(Some(GridFocus {
                lane,
                step,
                grab: false,
            }));
        }
        // Chords are set by the module: a press, a drag, and a double-click
        // do nothing.
        if form == LaneForm::Chords {
            return;
        }
        let again = click.is_some_and(|click| {
            (click.module, click.widget, click.cell) == (module, widget, (lane, step))
                && now.saturating_duration_since(click.at) < DOUBLE_CLICK
                && click.screen.distance(screen) <= DOUBLE_CLICK_SLOP
        });
        self.emit(
            out,
            CanvasEvent::GridPress {
                module,
                widget,
                lane,
                step,
                again,
            },
        );
        let edit = |out: &mut Reaction, edit| {
            out.emit(CanvasEvent::GridEdit {
                module,
                widget,
                edit,
                moving: false,
                shows,
            });
        };
        // A bar draws with no key held, and Shift at the press makes a fine
        // change of it alone (panel-widgets.md, The bars layout).
        let drawing = if data.is_bars() {
            !state.modifiers.shift
        } else {
            state.modifiers.alt && matches!(form, LaneForm::Values | LaneForm::Both)
        };
        let drag = if again {
            edit(out, GridEdit::Reset { lane, step });
            GridDrag::Done
        } else if drawing {
            let world = state.camera.to_world(screen);
            let value = view.value_at(origin, (lane, step), world.y, self.style.canvas.controls.cell_inset);
            edit(out, GridEdit::Value { lane, step, value });
            GridDrag::Draw { last: (step, value) }
        } else {
            let drag = ValueDrag::KNOB;
            match form {
                LaneForm::Gates => {
                    let on = !current.on;
                    edit(
                        out,
                        GridEdit::Set {
                            lane,
                            steps: step..=step,
                            on,
                        },
                    );
                    GridDrag::Paint {
                        on,
                        last: step,
                        at: state.camera.to_world(screen),
                    }
                }
                LaneForm::Values => GridDrag::Value {
                    drag,
                    last: drag.along(screen),
                    value: current.value,
                },
                LaneForm::Both | LaneForm::Chords => GridDrag::Both {
                    drag,
                    last: drag.along(screen),
                    value: current.value,
                    on: current.on,
                },
            }
        };
        state.interaction = Interaction::Grid {
            module,
            widget,
            lane,
            step,
            start: screen,
            moved: false,
            drag,
            shows,
            due: None,
        };
    }

    /// The pointer moved to `screen` while a step grid's press is held. A
    /// paint or a draw past the cells starts autoscroll, and coming back
    /// stops it.
    pub(super) fn drag_grid(&self, state: &mut CanvasInput, screen: Point, now: Instant, out: &mut Reaction) {
        self.drag_grid_cells(state, screen, out);
        self.arm_autoscroll(state, now);
    }

    /// The cells a move to `screen` reaches while a step grid's press is
    /// held.
    fn drag_grid_cells(&self, state: &mut CanvasInput, screen: Point, out: &mut Reaction) {
        let fine = state.modifiers.shift;
        let world = state.camera.to_world(screen);
        let inset = self.style.canvas.controls.cell_inset;
        let Interaction::Grid {
            module,
            widget,
            lane,
            step,
            start,
            moved,
            drag,
            shows,
            ..
        } = &mut state.interaction
        else {
            return;
        };
        let (module, widget, lane, step, shows) = (*module, *widget, *lane, *step, *shows);
        if !*moved && start.distance(screen) > CLICK_SLOP {
            *moved = true;
            // A pressed cell's fill ends here.
            out.redraw();
        }
        let Some((view, origin, data)) = self.grid_parts(module, widget) else {
            return;
        };
        let mut send = |edit| {
            out.emit(CanvasEvent::GridEdit {
                module,
                widget,
                edit,
                moving: true,
                shows,
            });
        };
        // A step the drag reached may be past the lane's end now, if its
        // length moved during the drag: the run never goes past the cells
        // the lane draws.
        let drawn = data.drawn(lane);
        let Some(end) = drawn.checked_sub(1) else {
            return;
        };
        match drag {
            GridDrag::Paint { on, last, at } if view.layout == crate::GridLayout::Keys => {
                // Each key the pointer passes, and none between two keys in
                // pitch that it did not pass.
                for now in crate::data_view::keys::passed(view, origin, *at, world) {
                    if now != *last && now <= end {
                        send(GridEdit::Set {
                            lane,
                            steps: now..=now,
                            on: *on,
                        });
                        *last = now;
                    }
                }
                *at = world;
            }
            GridDrag::Paint { on, last, .. } => {
                *last = (*last).min(end);
                if let Some(now) = view.step_along(origin, data, (lane, *last), world)
                    && now != *last
                {
                    let (low, high) = (now.min(*last), now.max(*last));
                    if view.layout == crate::GridLayout::Ring && high - low > drawn / 2 {
                        // On a ring the shorter way round crosses the top:
                        // the run is the end of the lane and its start.
                        send(GridEdit::Set {
                            lane,
                            steps: high..=end,
                            on: *on,
                        });
                        send(GridEdit::Set {
                            lane,
                            steps: 0..=low,
                            on: *on,
                        });
                    } else {
                        send(GridEdit::Set {
                            lane,
                            steps: low..=high,
                            on: *on,
                        });
                    }
                    *last = now;
                }
            }
            GridDrag::Both { drag, last, .. } if !*moved => {
                // Within the click slop the press may still be a click, so
                // the value waits; the drag counts from here once it is one.
                *last = drag.along(screen);
            }
            GridDrag::Value { drag, last, value } | GridDrag::Both { drag, last, value, .. } => {
                let along = drag.along(screen);
                // Only a fine change moves a bar this way, so letting go of
                // Shift in the middle never makes it jump.
                let next = drag.moved(*value, along - *last, fine || data.is_bars());
                *last = along;
                if next != *value {
                    *value = next;
                    send(GridEdit::Value {
                        lane,
                        step,
                        value: next,
                    });
                }
            }
            GridDrag::Draw { last } => {
                last.0 = last.0.min(end);
                let reached = if data.is_bars() {
                    bars::reached(view, origin, data, *last, world)
                } else {
                    view.step_along(origin, data, (lane, last.0), world)
                        .map(|now| (now, view.value_at(origin, (lane, now), world.y, inset)))
                };
                let Some(next) = reached else {
                    return;
                };
                if next != *last {
                    send(GridEdit::Draw {
                        lane,
                        from: *last,
                        to: next,
                    });
                    *last = next;
                }
            }
            GridDrag::Done => {}
        }
    }

    /// The press on a step grid let go. A cell of both lanes that was
    /// clicked flips its gate now, inside the gesture; a click is kept, so
    /// a second press on its cell is a double-click; and the gesture ends.
    pub(super) fn release_grid(&self, state: &mut CanvasInput, grid: Interaction, now: Instant, out: &mut Reaction) {
        let Interaction::Grid {
            module,
            widget,
            lane,
            step,
            start,
            moved,
            drag,
            shows,
            ..
        } = grid
        else {
            return;
        };
        if let GridDrag::Both { on, .. } = drag
            && !moved
        {
            self.emit(
                out,
                CanvasEvent::GridEdit {
                    module,
                    widget,
                    edit: GridEdit::Set {
                        lane,
                        steps: step..=step,
                        on: !on,
                    },
                    moving: false,
                    shows,
                },
            );
        }
        if !moved && drag != GridDrag::Done {
            state.last_grid_click = Some(GridClick {
                at: now,
                module,
                widget,
                cell: (lane, step),
                screen: start,
            });
        }
        self.emit(
            out,
            CanvasEvent::GridRelease {
                module,
                widget,
                moved,
                hold_for: DOUBLE_CLICK,
            },
        );
    }
}

#[cfg(test)]
mod tests;
