//! A step grid's keys (panel-widgets.md, Step grid, Keyboard), as the
//! WAI-ARIA APG's grid pattern gives them: Enter goes inside, one cell holds
//! the focus at a time, and Tab leaves. The arrows, Home, End, and the Page
//! keys move between cells and stop at the ends. Space and Enter flip a gate
//! or grab a value, and Delete resets the cell. The canvas sends the same
//! [`GridEdit`] a press sends; the app edits the pattern and owns the undo
//! step.

use super::focus::GridFocus;
use super::overlay::playing::Marks;
use super::panel_input::KeyPress;
use super::*;
use crate::data_view::{GridCell, LaneForm};
use event::GridEdit;

/// What the status line says on a focused gate cell (panel-widgets.md,
/// Step grid, Status line).
pub const GATE_KEYS_HINT: &str = "Space or Enter flips. Delete resets.";
/// What the status line says on a focused value cell.
pub const VALUE_KEYS_HINT: &str = "Enter to change. Delete resets.";
/// What the status line says on a focused cell of both lanes.
pub const BOTH_KEYS_HINT: &str = "Space flips. Enter to change the value. Delete resets.";
/// What the status line says for a focused chord cell of a grid with chord
/// lists (p2-modules.md, The chord picker).
pub const CHORD_PICK_KEYS_HINT: &str = "Delete clears. The lists below set its chord.";
/// [`CHORD_PICK_KEYS_HINT`] in the larger view, which holds no lists.
pub const CHORD_LARGER_KEYS_HINT: &str = "Delete clears. The lists on its panel set its chord.";
/// What the status line says while a value cell is grabbed.
pub const GRAB_HINT: &str = "Up and Down change it. Page Up and Page Down by 10%. Enter or Escape lets go.";
/// What the status line says while a cell is grabbed in the Repeat view,
/// where a repeat moves by whole stops.
pub const REPEAT_GRAB_HINT: &str =
    "Up and Down change it by one. Page Up goes to 4, Page Down to 1. Enter or Escape lets go.";

/// What the status line says while a cell is grabbed in the view `shows`.
pub fn grab_hint(shows: crate::GridAttribute) -> &'static str {
    match shows {
        crate::GridAttribute::Repeat => REPEAT_GRAB_HINT,
        _ => GRAB_HINT,
    }
}

/// What an arrow adds to a grabbed value: 1%.
pub(crate) const VALUE_STEP: f32 = 0.01;
/// What an arrow adds with Shift held: 0.1%.
const FINE_STEP: f32 = 0.001;
/// What Page Up and Page Down add during a grab: 10%, which is 6 dB of a
/// bar's 60.
const PAGE_STEP: f32 = 0.1;

/// A cell's value one step up or down: 1%, as an arrow moves a grabbed
/// value, stopped at 0 and 1. A screen reader's Increment and Decrement on
/// a cell take this step, so the reader and the keys cannot differ.
pub fn grid_value_step(value: f32, up: bool) -> f32 {
    let by = if up { VALUE_STEP } else { -VALUE_STEP };
    (value + by).clamp(0.0, 1.0)
}

impl CanvasModel<'_> {
    /// How many cells lane `lane` of the grid at `widget` draws: its
    /// length, with the steps scrolled out of view, which the keys reach
    /// too. 0 before the app has given the grid's data, or for a lane it
    /// does not have.
    pub(super) fn grid_drawn(&self, module: u32, widget: usize, lane: usize) -> usize {
        self.grid_parts(module, widget)
            .map(|(_, _, data)| data.drawn(lane))
            .unwrap_or(0)
    }

    /// The form lane `lane` of the grid at `widget` takes in the view its
    /// attribute picker shows: a value lane for Chance and Repeat, a gate
    /// lane for Accent, and its own form in the Value view and for chords.
    pub(super) fn lane_form(&self, module: u32, widget: usize, lane: usize) -> Option<LaneForm> {
        let (view, _, data) = self.grid_parts(module, widget)?;
        Some(data.shows.form(view.lanes.get(lane)?.form))
    }

    /// The cell at `(lane, step)` of the grid at `widget` as its view's
    /// keys and gestures read it ([`crate::GridAttribute::cell`]).
    pub(super) fn shown_cell(&self, module: u32, widget: usize, lane: usize, step: usize) -> Option<GridCell> {
        let (view, _, data) = self.grid_parts(module, widget)?;
        let cell = *data.lanes.get(lane)?.get(step)?;
        Some(data.shows.cell(view.lanes.get(lane)?.form, cell))
    }

    /// What the grid at `widget` of `module` shows: Value before the app
    /// has given its data.
    pub(super) fn grid_shows(&self, module: u32, widget: usize) -> crate::GridAttribute {
        self.grid_parts(module, widget)
            .map_or(crate::GridAttribute::Value, |(_, _, data)| data.shows)
    }

    /// The cell at `(lane, step)`, with the step brought inside what the
    /// lane draws, so a move between lanes of two lengths lands on a drawn
    /// cell. `None` for a lane that draws none.
    fn drawn_cell(&self, module: u32, widget: usize, lane: usize, step: usize) -> Option<GridFocus> {
        let drawn = self.grid_drawn(module, widget, lane);
        (drawn > 0).then(|| GridFocus {
            lane,
            step: step.min(drawn - 1),
            grab: false,
        })
    }

    /// How much an arrow changes the grabbed cell of `widget`, or a finer
    /// step with Shift held: what its view shows, or a bar's decibels.
    fn arrow_size(&self, module: u32, widget: usize, fine: bool) -> f32 {
        if self.grid_bars(module, widget) {
            super::grid_input::arrow_by(fine)
        } else {
            let step = if fine { FINE_STEP } else { VALUE_STEP };
            self.grid_shows(module, widget).arrow_step(step)
        }
    }

    /// The cell the arrow `key` goes to from `cell`, on the grid `view`.
    /// `None` at the grid's edge.
    fn arrow_cell(
        &self,
        (module, widget): (u32, usize),
        view: &crate::data_view::GridView,
        cell: GridFocus,
        key: &Key,
    ) -> Option<GridFocus> {
        let (lane, step, lanes) = (cell.lane, cell.step, view.lanes.len());
        // With one lane in blocks, the cell over or under this one is a
        // block's steps away.
        let block = (lanes == 1 && view.blocks() > 1).then(|| view.columns());
        let (lane, step) = match (key, block) {
            (Key::Up, Some(by)) => (lane, step.checked_sub(by)?),
            (Key::Down, Some(by)) => {
                let under = step + by;
                (lane, (under < self.grid_drawn(module, widget, lane)).then_some(under)?)
            }
            (Key::Up, None) => (lane.checked_sub(1)?, step),
            (Key::Down, None) => ((lane + 1 < lanes).then_some(lane + 1)?, step),
            (Key::Left, _) => (lane, step.checked_sub(1)?),
            _ => (lane, step + 1),
        };
        self.drawn_cell(module, widget, lane, step)
    }

    /// A key on a focused step grid. True if the grid used it.
    ///
    /// Outside, Enter goes inside, and the arrows are taken and do nothing,
    /// so they never move the tile. Inside, the grid
    /// takes the keys it acts on and also `+`, `=`, and G, so a key meant
    /// for a cell never reaches the canvas; Tab leaves and goes on to the
    /// panel's Tab, and Escape lets go of a grab, then leaves. Alt and the
    /// command keys go on, except Ctrl+Home and Ctrl+End (Cmd on a Mac)
    /// and, for a keyboard with no Home, End, or Page keys, Ctrl+Left and
    /// Ctrl+Right, which do what Home and End do, and Ctrl+Up and
    /// Ctrl+Down, which do what Page Up and Page Down do. On a grid of one
    /// lane, Page Up and Page Down move a page of steps, the steps across.
    /// The keys work in learn mode too, where they arm nothing.
    pub(super) fn grid_keys(
        &self,
        state: &mut CanvasInput,
        press: KeyPress<'_>,
        now: Instant,
        out: &mut Reaction,
    ) -> bool {
        let KeyPress {
            key, modifiers, repeat, ..
        } = press;
        let Some((module, widget)) = state.focus.control() else {
            return false;
        };
        let Some((view, _, _)) = self.grid_parts(module, widget) else {
            return false;
        };
        let lanes = view.lanes.len();
        let shows = self.grid_shows(module, widget);
        let command = modifiers.shortcut();
        // A press in the larger view leaves the keys on its cell. They wait
        // for the release, so no key edits in the middle of a drag; Escape,
        // which cancels the drag, never gets here.
        if self.larger && matches!(state.interaction, Interaction::Grid { .. }) {
            return true;
        }
        if modifiers.alt {
            return false;
        }
        if let Some(taken) = self.add_step_keys(state, (key, command, repeat), out) {
            return taken;
        }
        let Some(cell) = state.focus.grid_cell() else {
            return match *key {
                Key::Enter if !command => {
                    if !repeat {
                        self.enter_grid(state, module, widget);
                    }
                    true
                }
                // An arrow on the grid never moves the tile. Space goes on,
                // where a focused widget keeps it from Run.
                Key::Up | Key::Down | Key::Left | Key::Right if !command => true,
                _ => false,
            };
        };
        let Some(form) = self.lane_form(module, widget, cell.lane) else {
            return false;
        };
        let held = self.shown_cell(module, widget, cell.lane, cell.step);
        let go = |state: &mut CanvasInput, out: &mut Reaction, next: Option<GridFocus>| {
            if let Some(next) = next
                && (next.lane, next.step) != (cell.lane, cell.step)
            {
                // Edits on two cells are two undo steps.
                self.end_edit_group(out, true);
                state.focus.set_grid_cell(Some(next));
                state.grid_moved = Some((module, widget, next.lane, next.step));
            }
        };
        let edit = |out: &mut Reaction, edit: GridEdit| {
            self.emit(
                out,
                CanvasEvent::GridEdit {
                    module,
                    widget,
                    edit,
                    moving: false,
                    shows,
                },
            );
        };
        let (lane, step) = (cell.lane, cell.step);
        // The compact keyboard's Home, End, and Page keys (Cmd on a Mac).
        let (key, command) = match *key {
            Key::Left if command => (&Key::Home, false),
            Key::Right if command => (&Key::End, false),
            Key::Up if command => (&Key::PageUp, false),
            Key::Down if command => (&Key::PageDown, false),
            _ => (key, command),
        };
        match *key {
            Key::Tab => {
                state.focus.set_grid_cell(None);
                false
            }
            Key::Escape if command => false,
            // The larger view opens inside its grid, so Escape there has
            // only a grab to let go of, and then closes the view.
            Key::Escape if self.larger && !cell.grab => false,
            Key::Escape => {
                if cell.grab {
                    self.end_edit_group(out, true);
                    state.focus.set_grid_cell(Some(GridFocus { grab: false, ..cell }));
                } else {
                    state.focus.set_grid_cell(None);
                }
                true
            }
            Key::Enter if command => false,
            named @ (Key::Up | Key::Down | Key::Left | Key::Right) if !command => {
                if cell.grab {
                    let up = matches!(named, Key::Up | Key::Right);
                    let size = self.arrow_size(module, widget, modifiers.shift);
                    let by = if up { size } else { -size };
                    self.step_value((module, widget), cell, held.map(|c| c.value), by, now, out);
                } else if !(named == Key::Right && self.go_to_add_step(state, cell)) {
                    go(state, out, self.arrow_cell((module, widget), view, cell, key));
                }
                true
            }
            named @ (Key::Home | Key::End) => {
                if !cell.grab {
                    let next = match (named, command) {
                        (Key::Home, false) => self.drawn_cell(module, widget, lane, 0),
                        (Key::Home, true) => self.drawn_cell(module, widget, 0, 0),
                        (_, false) => self.drawn_cell(module, widget, lane, usize::MAX),
                        (_, true) => self.drawn_cell(module, widget, lanes - 1, usize::MAX),
                    };
                    go(state, out, next);
                }
                true
            }
            named @ (Key::PageUp | Key::PageDown) if !command => {
                let up = named == Key::PageUp;
                if cell.grab {
                    let page = shows.page_step(PAGE_STEP);
                    let size = if up { page } else { -page };
                    self.step_value((module, widget), cell, held.map(|c| c.value), size, now, out);
                } else if lanes == 1 {
                    // One lane has no lanes to page through: a page is
                    // the steps across, as the scrollbar's track pages, or
                    // a block in the larger view.
                    let across = view.columns();
                    let next = if up {
                        step.saturating_sub(across)
                    } else {
                        step.saturating_add(across)
                    };
                    go(state, out, self.drawn_cell(module, widget, lane, next));
                } else {
                    let target = if up { 0 } else { lanes - 1 };
                    go(state, out, self.drawn_cell(module, widget, target, step));
                }
                true
            }
            Key::Space | Key::Enter if !command => {
                // Space and Enter act once per press: their repeats are
                // taken and do nothing.
                if repeat || form == LaneForm::Chords {
                    return true;
                }
                if cell.grab {
                    if *key == Key::Enter {
                        self.end_edit_group(out, true);
                        state.focus.set_grid_cell(Some(GridFocus { grab: false, ..cell }));
                    }
                    return true;
                }
                // Space has one meaning on a cell: it flips a gate where
                // there is one, and grabs a value cell. Enter flips a gate
                // cell and grabs a value.
                let flips = match form {
                    LaneForm::Gates => true,
                    LaneForm::Both => *key == Key::Space,
                    LaneForm::Values | LaneForm::Chords => false,
                };
                if flips {
                    if let Some(held) = held {
                        self.end_edit_group(out, true);
                        edit(
                            out,
                            GridEdit::Set {
                                lane,
                                steps: step..=step,
                                on: !held.on,
                            },
                        );
                    }
                } else {
                    self.end_edit_group(out, true);
                    state.focus.set_grid_cell(Some(GridFocus { grab: true, ..cell }));
                }
                true
            }
            Key::Delete | Key::Backspace if !command => {
                // A chord cell clears where chord lists edit it.
                if !repeat && (form != LaneForm::Chords || self.grid_picks(module, widget)) {
                    self.end_edit_group(out, true);
                    edit(out, GridEdit::Reset { lane, step });
                }
                true
            }
            // Taken while inside, so they never reach the canvas.
            Key::Character(c) if !command && matches!(c.to_ascii_lowercase(), '+' | '=' | 'g') => true,
            _ => false,
        }
    }

    /// Goes inside the focused grid, on its current cell, as the app keeps
    /// it, or else the first, and shows the focus.
    fn enter_grid(&self, state: &mut CanvasInput, module: u32, widget: usize) {
        let (lane, step) = state
            .grid_moved
            .filter(|(m, w, ..)| (*m, *w) == (module, widget))
            .map(|(_, _, lane, step)| (lane, step))
            .or_else(|| self.current_cell(module, widget))
            .unwrap_or((0, 0));
        let lanes = self
            .grid_parts(module, widget)
            .map_or(0, |(view, _, _)| view.lanes.len());
        let Some(cell) = (lanes > 0)
            .then(|| self.drawn_cell(module, widget, lane.min(lanes - 1), step))
            .flatten()
        else {
            return;
        };
        state.focus.set(module, widget, true);
        state.focus.set_grid_cell(Some(cell));
        state.grid_moved = Some((module, widget, cell.lane, cell.step));
    }

    /// Changes a grabbed cell's value by `by`, from 0 to 1, as an arrow
    /// does on a knob: every press joins the arrow group, which makes one
    /// undo step, and a value at its end sends nothing.
    fn step_value(
        &self,
        (module, widget): (u32, usize),
        cell: GridFocus,
        value: Option<f32>,
        by: f32,
        now: Instant,
        out: &mut Reaction,
    ) {
        let Some(value) = value else {
            return;
        };
        self.arrow_step(now, out);
        let next = (value + by).clamp(0.0, 1.0);
        if next != value {
            self.emit(
                out,
                CanvasEvent::GridEdit {
                    module,
                    widget,
                    edit: GridEdit::Value {
                        lane: cell.lane,
                        step: cell.step,
                        value: next,
                    },
                    moving: false,
                    shows: self.grid_shows(module, widget),
                },
            );
        }
    }

    /// The focused cell's ring, inside a step grid: `part_focus_ring_width`
    /// screen pixels wide and twice that during a grab, with a band of tile
    /// colour one screen pixel wide inside it, over the cell's frame. So the
    /// ring touches only tile colour, on both sides, whatever the cell
    /// holds, and a grab shows by width, not colour. Its outer edge is the
    /// cell's bound, or on a playing cell, the inner edge of the playing
    /// step's mark, so both show. An empty cell's frame is drawn again
    /// inside the band, so focus on it is a double line (panel-widgets.md,
    /// Step grid, Keyboard). `px` is one screen pixel in world units. `None`
    /// before the grid has data.
    pub(super) fn cell_focus(&self, module: u32, widget: usize, cell: GridFocus, px: f32) -> Option<Marks> {
        if let Some((view, rect)) = self.crossings_of(module, widget) {
            return Some(self.crossing_focus((view, rect, self.crossing_rotation(module, widget)), cell, px));
        }
        let (view, place, data) = self.grid_parts(module, widget)?;
        let p = self.style;
        let controls = &p.canvas.controls;
        let width = p.canvas.part_focus_ring_width * px * if cell.grab { 2.0 } else { 1.0 };
        let (tile, colour, edge) = (p.surfaces.tile, p.canvas.part_focus_ring, p.surfaces.control_edge);
        let within = if self.cell_plays(module, widget, cell.lane, cell.step) {
            // A playing key has its outline on its own edge, as a ring's
            // cell has, and a rows cell on its square's.
            let inset = if matches!(view.layout, crate::GridLayout::Keys | crate::GridLayout::NoteRow) {
                controls.cell_inset
            } else {
                0.0
            };
            inset + super::overlay::playing::depth(px, p)
        } else {
            0.0
        };
        let form = view.lanes.get(cell.lane)?.form;
        let held = data
            .lanes
            .get(cell.lane)
            .and_then(|cells| cells.get(cell.step))
            .copied();
        let empty = held.is_some_and(|held| held.is_empty(form, data.shows));
        let mut marks = Marks::default();
        if view.layout == crate::GridLayout::Ring {
            let whole = view.sector(place.origin, cell.lane, cell.step, controls.cell_inset);
            let bound = whole.trim(within);
            marks.arcs.extend(bound.frame(width + px, tile));
            marks.arcs.extend(bound.frame(width, colour));
            if empty {
                marks
                    .arcs
                    .extend(bound.trim(width + px).frame(controls.body_edge, edge));
            }
            return Some(marks);
        }
        let bound = view.cell_rect(place, cell.lane, cell.step).expand(-within);
        // A bar's ring lies on the well, in the gaps beside the bar, so it
        // needs no band to part it from a cell's frame.
        if data.is_bars() {
            let bound = crate::data_view::bars::focus_ring(bound, p);
            let ring = super::overlay::marks::ring(bound, controls.cell_radius, width, colour);
            marks.shapes.push(ring);
            return Some(marks);
        }
        let radius = (controls.cell_radius + controls.cell_inset - within).max(0.0);
        let round = |by: f32| (radius - by).max(0.0);
        marks.shapes = vec![
            super::overlay::marks::ring(bound.expand(-width), round(width), px, tile),
            super::overlay::marks::ring(bound, radius, width, colour),
        ];
        if empty {
            let inside = width + px;
            marks.shapes.push(super::overlay::marks::ring(
                bound.expand(-inside),
                round(inside),
                controls.body_edge,
                edge,
            ));
        }
        Some(marks)
    }

    /// What the status line says for the focused cell, inside a step grid:
    /// what its keys do, or how a grab changes it. `None` outside a grid.
    pub(super) fn focused_grid_hint(&self, state: &CanvasInput) -> Option<&'static str> {
        if state.focus.on_add_step() {
            return Some(super::add_step::ADD_STEP_KEYS_HINT);
        }
        let cell = state.focus.grid_cell()?;
        let (module, widget) = state.focus.control()?;
        if self.crossings_of(module, widget).is_some() {
            return Some(super::crossing_keys::keys_hint(cell.grab, self.learn.is_some()));
        }
        if cell.grab && self.grid_bars(module, widget) {
            return Some(super::BARS_GRAB_HINT);
        }
        if cell.grab {
            return Some(grab_hint(self.grid_shows(module, widget)));
        }
        Some(match self.lane_form(module, widget, cell.lane)? {
            LaneForm::Gates => GATE_KEYS_HINT,
            LaneForm::Values => VALUE_KEYS_HINT,
            LaneForm::Both => BOTH_KEYS_HINT,
            LaneForm::Chords if self.grid_picks(module, widget) && self.larger => CHORD_LARGER_KEYS_HINT,
            LaneForm::Chords if self.grid_picks(module, widget) => CHORD_PICK_KEYS_HINT,
            LaneForm::Chords => super::grid_input::CHORD_HINT,
        })
    }
}

#[cfg(test)]
mod tests;
