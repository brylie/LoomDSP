//! Remove step, the item of a chord cell's menu: it takes the step out of the
//! row, and the later chords move up (p2-modules.md, The chord picker).

use super::row_length::Row;
use super::*;
use crate::menus::{MenuItem, REMOVE_STEP, tile_id};

/// Why the only step of a row cannot be taken out.
const ONLY_STEP: &str = "A row has at least one step.";

impl App {
    /// The menu item that takes step `step` out of the chord grid `widget`
    /// on `tile`, off in a row of one step. `None` on any other grid.
    pub(crate) fn remove_step_item(&self, tile: u32, widget: usize, step: usize) -> Option<MenuItem> {
        let module = ModuleId(crate::surface::part_tile(&self.session.hierarchy, tile));
        let slot = self.chord_grid_slot(module, widget)?;
        self.chord_length(module, widget)?;
        let (_, steps) = self.chord_grid(module, widget, slot, 0)?;
        let can = steps > 1;
        Some(MenuItem {
            id: tile_id(tile).with("remove_step"),
            label: REMOVE_STEP.to_string(),
            description: (!can).then(|| ONLY_STEP.to_string()),
            key: None,
            checked: None,
            parted: false,
            message: can.then_some(crate::Message::GridRemoveStep { tile, widget, step }),
        })
    }

    /// Takes step `step` out of the chord grid `grid` on `tile`: the row is
    /// one step shorter, and every later chord moves one step up, those past
    /// the row's end too, so the "+" cell brings the next one back. The cell
    /// that took its place is the current one. One undo step, and it says
    /// which step went.
    pub(crate) fn remove_chord_step(&mut self, tile: u32, grid: usize, step: usize) {
        self.overlays.close_tile_menu();
        self.close_slider_gesture();
        let module = ModuleId(crate::surface::part_tile(&self.session.hierarchy, tile));
        let Some((slot, length)) = self.chord_grid_slot(module, grid).zip(self.chord_length(module, grid)) else {
            return;
        };
        self.settle_for_row_edit();
        let Some((pattern, steps)) = self.chord_grid(module, grid, slot, 0) else {
            return;
        };
        if steps < 2 || step >= steps {
            return;
        }
        let row = Row {
            tile,
            grid,
            slot,
            length,
        };
        if !self.set_row(row, step, steps - 1, pattern.without_chord_step(0, step)) {
            return;
        }
        self.session.grid_cells.moved(tile, grid, 0, step.min(steps - 2));
        self.refresh_grids();
        self.fill_chord_lists();
        self.alerts.announce(format!("Step {} removed", step + 1));
    }
}

#[cfg(test)]
mod tests;
