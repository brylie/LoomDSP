//! The "+" cell of a chord grid: one more step, with the last chord in it,
//! and the keys on the Root list, so the next pick sets it (p2-modules.md,
//! The chord picker).

use super::row_length::Row;
use super::*;
use crate::canvas::View;

impl App {
    /// A press on the "+" cell of the chord grid `grid` on `tile`, in
    /// `view`. The lane is one step longer. The new step gets a copy of the
    /// last chord in the lane, or keeps the entry it held before the lane
    /// was made shorter, and is empty in a lane with no chord. It is the
    /// grid's current cell, in view, and the keys go to the Root list. Steps
    /// and the chord are one undo step.
    pub(crate) fn add_chord_step(&mut self, view: View, tile: u32, grid: usize) {
        let module = ModuleId(crate::surface::part_tile(&self.session.hierarchy, tile));
        let Some((slot, length)) = self.chord_grid_slot(module, grid).zip(self.chord_length(module, grid)) else {
            return;
        };
        self.settle_for_row_edit();
        let Some((pattern, step)) = self.chord_grid(module, grid, slot, 0) else {
            return;
        };
        let row = Row {
            tile,
            grid,
            slot,
            length,
        };
        if !self.set_row(row, step, step + 1, with_last_chord(&pattern, step)) {
            return;
        }
        self.session.grid_cells.moved(tile, grid, 0, step);
        self.refresh_grids();
        self.reveal_chord_cell(tile, grid, step);
        self.fill_chord_lists();
        let root = (self.chord_lists_found().into_iter())
            .find(|found| (found.tile, found.grid, found.field) == (tile, grid, ChordField::Root));
        match root {
            Some(root) => self.request_widget(view, (tile, root.widget), None),
            None => self.request_widget(view, (tile, grid), Some((0, step))),
        }
        if !self.view_has_focus(view) {
            self.effect(kudelma_ui::Effects::focus(view.id()));
        }
    }
}

/// `pattern` with a copy of the last chord of its first `step` steps in
/// step `step`. `None` when nothing changes: that step holds an entry
/// already, or there is no chord to copy.
fn with_last_chord(pattern: &Pattern, step: usize) -> Option<Pattern> {
    if pattern.chord(0, step).is_some() {
        return None;
    }
    let last = (0..step).rev().find_map(|at| {
        let entry = pattern.chord(0, at)?;
        (entry.chord()).filter(|chord| !chord.is_unknown()).map(|_| entry)
    })?;
    pattern.with_chord(0, step, Some(last))
}

#[cfg(test)]
pub(super) mod tests;
