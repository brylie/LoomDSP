//! Each step grid's current cell: the cell the keys were on last, or a
//! press was on (panel-widgets.md, Step grid, The current cell). The app
//! keeps it, one per grid, and lends it to the canvas, which reads it when
//! the keys go back inside a grid and reports each move.

use std::collections::HashMap;

/// The current cell of every step grid that has one: its lane and step,
/// by tile and grid widget.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct CurrentCells {
    cells: HashMap<(u32, usize), (usize, usize)>,
}

impl CurrentCells {
    /// The current cell of the grid `widget` on `tile`: its lane and step.
    pub fn get(&self, tile: u32, widget: usize) -> Option<(usize, usize)> {
        self.cells.get(&(tile, widget)).copied()
    }

    /// Makes `(lane, step)` the current cell of the grid `widget` on
    /// `tile`.
    pub fn set(&mut self, tile: u32, widget: usize, lane: usize, step: usize) {
        self.cells.insert((tile, widget), (lane, step));
    }
}
