//! What a step grid in the bars layout does differently from the rows
//! (panel-widgets.md, Step grid, The bars layout): a plain press draws, with
//! no key held, and a level moves in decibels.

use super::*;
use crate::data_view::{BAR_STEP, GridData, GridPlace, GridView};

/// What the status line says over a bar.
pub const BARS_HINT: &str = "Drag to draw. Shift-drag for a fine change. Double-click to reset.";

/// What the status line says while a bar is grabbed.
pub const BARS_GRAB_HINT: &str =
    "Up and Down change it by 1 dB. Page Up and Page Down by 6 dB. Enter or Escape lets go.";

/// What an arrow adds to a grabbed bar's height: one decibel, or a tenth of
/// one while `fine`.
pub(in crate::input) fn arrow_by(fine: bool) -> f32 {
    if fine { BAR_STEP * 0.1 } else { BAR_STEP }
}

/// A bar's height one step up or down, one decibel, as an arrow moves a
/// grabbed bar. A screen reader's Increment and Decrement take this step.
pub fn bar_step(height: f32, up: bool) -> f32 {
    (height + if up { BAR_STEP } else { -BAR_STEP }).clamp(0.0, 1.0)
}

/// Where a stroke is now, on the grid `view` at `place` that shows `data`:
/// the bar and the height the pointer at `world` draws to, coming from the
/// bar and height `last`. A pointer past the first or the last bar of its
/// row draws up to that bar, at the height the line from `last` has there,
/// and then nothing more: a bar follows the pointer only while the pointer
/// is in its place. `None` when nothing is drawn.
pub(super) fn reached(
    view: &GridView,
    place: GridPlace,
    data: &GridData,
    last: (usize, f32),
    world: Point,
) -> Option<(usize, f32)> {
    let bar = view.step_along(place, data, (0, last.0), world)?;
    let own = view.cell_rect(place, 0, bar);
    let height = view.value_at(place, (0, bar), world.y, 0.0);
    if world.x >= own.x && world.x < own.x + own.width {
        return Some((bar, height));
    }
    if bar == last.0 {
        return None;
    }
    let from = view.cell_rect(place, 0, last.0).center_x();
    let along = (own.center_x() - from) / (world.x - from);
    Some((bar, last.1 + (height - last.1) * along.clamp(0.0, 1.0)))
}

impl CanvasModel<'_> {
    /// True when the grid at `widget` of `module` draws bars and has data.
    pub(in crate::input) fn grid_bars(&self, module: u32, widget: usize) -> bool {
        self.grid_parts(module, widget).is_some_and(|(.., data)| data.is_bars())
    }
}

#[cfg(test)]
mod tests;
