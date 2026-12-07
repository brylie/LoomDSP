//! Each step grid's current cell: the cell the keys were on last, or a
//! press was on, as the canvas reports it (panel-widgets.md, Step grid,
//! The current cell). It is view state of the open patch: not saved, not
//! undone, and gone after New and Open. A generation moves on every move,
//! so a reader of the cell can tell a move back to the same cell from no
//! move at all.

use std::collections::HashMap;

#[cfg(test)]
mod tests;

/// A step grid's current cell, and the generation of its last move.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct GridCurrent {
    /// The cell's lane.
    pub(crate) lane: usize,
    /// The cell's step, from the first.
    pub(crate) step: usize,
    /// Moves on every move of any grid's current cell in this patch.
    pub(crate) generation: u64,
}

/// The current cell of every step grid that has one, by tile and widget:
/// the one source the canvas reads too ([`GridCells::current`]).
#[derive(Debug, Default)]
pub(crate) struct GridCells {
    cells: loom_canvas::CurrentCells,
    generations: HashMap<(u32, usize), u64>,
    generation: u64,
}

impl GridCells {
    /// The current cell of the grid `widget` on `tile`, if it has one.
    #[cfg_attr(
        not(test),
        expect(
            dead_code,
            reason = "the chord lists Chord's panel builds on the app list (G4b-3) read it"
        )
    )]
    pub(crate) fn get(&self, tile: u32, widget: usize) -> Option<GridCurrent> {
        let (lane, step) = self.cells.get(tile, widget)?;
        let generation = *self.generations.get(&(tile, widget))?;
        Some(GridCurrent { lane, step, generation })
    }

    /// Every grid's current cell, as the canvas reads it: Enter goes back
    /// inside a grid there.
    pub(crate) fn current(&self) -> &loom_canvas::CurrentCells {
        &self.cells
    }

    /// Notes that the current cell of the grid `widget` on `tile` moved to
    /// `(lane, step)`, and moves the generation.
    pub(crate) fn moved(&mut self, tile: u32, widget: usize, lane: usize, step: usize) {
        self.generation += 1;
        self.cells.set(tile, widget, lane, step);
        self.generations.insert((tile, widget), self.generation);
    }
}
