//! The pointer and the keys on a step grid's "+" cell, which adds a step
//! after the last one (panel-widgets.md, Step grid, The + cell).

use super::focus::GridFocus;
use super::overlay::marks;
use super::{CanvasEvent, CanvasInput, CanvasModel, Reaction};
use kudelma_ui::paint::Shape;
use kudelma_ui_core::{Key, Point, Rect};

/// What the status line says over the "+" cell.
pub(super) const ADD_STEP_HINT: &str = "Click to add a chord.";

/// What the status line says while the keys are on the "+" cell.
pub(super) const ADD_STEP_KEYS_HINT: &str = "Enter adds a chord.";

impl CanvasModel<'_> {
    /// The key a focus request puts on a step grid's "+" cell, when `on`: a
    /// screen reader's Focus on it.
    pub fn focus_add_step(mut self, on: bool) -> Self {
        self.focus_add_step = on;
        self
    }

    /// The square of the "+" cell of the grid at `widget`, while it has one.
    pub(super) fn add_step_at(&self, module: u32, widget: usize) -> Option<Rect> {
        let (view, place, data) = self.grid_parts(module, widget)?;
        view.add_step(place.origin, data)
    }

    /// True when `world` is on the "+" cell of the grid at `widget`.
    pub(super) fn adds_at(&self, module: u32, widget: usize, world: Point) -> bool {
        self.add_step_at(module, widget)
            .is_some_and(|rect| rect.contains(world))
    }

    /// The ring round the "+" cell while the keys are on it, as a cell's.
    pub(super) fn add_step_focus(&self, module: u32, widget: usize, px: f32) -> Option<Shape> {
        let rect = self.add_step_at(module, widget)?;
        let (canvas, controls) = (&self.style.canvas, &self.style.canvas.controls);
        Some(marks::ring(
            rect,
            controls.cell_radius + controls.cell_inset,
            canvas.part_focus_ring_width * px,
            canvas.part_focus_ring,
        ))
    }

    /// A key while the keys are on the "+" cell of the focused grid: Enter
    /// and Space press it, Left and Home go back into the cells, Escape goes
    /// back to the grid, and Tab leaves. The other arrows are taken, so none
    /// moves the tile. `None` when the keys are not there.
    pub(super) fn add_step_keys(
        &self,
        state: &mut CanvasInput,
        (key, command, repeat): (&Key, bool, bool),
        out: &mut Reaction,
    ) -> Option<bool> {
        let (module, widget) = state.focus.control().filter(|_| state.focus.on_add_step())?;
        let back = |state: &mut CanvasInput, step: usize| {
            state.focus.set_grid_cell(Some(GridFocus {
                lane: 0,
                step,
                grab: false,
            }));
            state.grid_moved = Some((module, widget, 0, step));
        };
        Some(match key {
            Key::Tab => {
                state.focus.set_grid_cell(None);
                false
            }
            _ if command => false,
            Key::Enter | Key::Space => {
                if !repeat {
                    self.emit(out, CanvasEvent::AddStep { module, widget });
                }
                true
            }
            Key::Left => {
                back(state, self.grid_drawn(module, widget, 0).saturating_sub(1));
                true
            }
            Key::Home => {
                back(state, 0);
                true
            }
            Key::Escape => {
                state.focus.set_grid_cell(None);
                true
            }
            Key::Right | Key::Up | Key::Down | Key::End | Key::PageUp | Key::PageDown => true,
            _ => false,
        })
    }

    /// Moves the keys from the last cell of a grid onto its "+" cell, when
    /// it has one and `cell` is the last.
    pub(super) fn go_to_add_step(&self, state: &mut CanvasInput, cell: GridFocus) -> bool {
        let Some((module, widget)) = state.focus.control() else {
            return false;
        };
        let last = cell.step + 1 == self.grid_drawn(module, widget, cell.lane);
        let goes = last && self.add_step_at(module, widget).is_some();
        if goes {
            state.focus.set_add_step();
        }
        goes
    }
}

#[cfg(test)]
mod tests;
