//! How long a chord grid's row is, and the one undo step that changes it
//! together with its chords: the "+" cell and Remove step.

use super::*;

/// A chord grid's row: the grid on its tile, the slot of its chords, and the
/// parameter of its length.
#[derive(Debug, Clone, Copy)]
pub(super) struct Row {
    /// The tile the grid is on.
    pub(super) tile: u32,
    /// The grid's widget index.
    pub(super) grid: usize,
    /// The data slot of its chords.
    pub(super) slot: usize,
    /// The parameter of its length.
    pub(super) length: usize,
}

impl App {
    /// The parameter that says how many steps the chord grid `grid` of
    /// `module` has.
    pub(super) fn chord_length(&self, module: ModuleId, grid: usize) -> Option<usize> {
        let d = self.session.controller.graph().node(module)?.descriptor;
        match d.panel.widgets.get(grid)?.kind {
            kudelma_core::WidgetKind::Grid { spec } if spec.adds => d.param_index(spec.lanes.first()?.length?),
            _ => None,
        }
    }

    /// Ends what is still open before a row's edit, so the edit is a step of
    /// its own, and sends a pattern that waits, so it builds on it.
    pub(super) fn settle_for_row_edit(&mut self) {
        if self.session.edits.gesture_open() && self.session.edits.click_group() == ClickGroup::Closed {
            self.end_gesture();
        }
        self.close_part_authors_edit();
        self.settle_grid();
    }

    /// Sets the length of `row` to `steps`, and its chords to `pattern` if
    /// there is one, as one undo step on the cell of `step`. Returns false,
    /// with nothing changed, when the length did not move. With no room in
    /// the engine for the chords, they wait, as a cell's edit does.
    pub(super) fn set_row(&mut self, row: Row, step: usize, steps: usize, pattern: Option<Pattern>) -> bool {
        let Row {
            tile,
            grid,
            slot,
            length,
        } = row;
        let module = ModuleId(crate::surface::part_tile(&self.session.hierarchy, tile));
        let cell = GridCell {
            tile,
            widget: grid,
            lane: 0,
            step,
        };
        self.click_event(ClickEvent::Press { cell, again: false });
        self.edit_unsettled(|app| app.set_param(module.0, length, steps as f32));
        let moved = self
            .chord_grid(module, grid, slot, 0)
            .is_some_and(|(_, now)| now == steps);
        if moved && let Some(pattern) = pattern {
            self.set_unsent(Some(Unsent::edit(module, slot, Arc::new(pattern))));
            self.send_grid();
        }
        let waiting = self.session.grid.waiting();
        self.click_event(ClickEvent::Release { hold: None, waiting });
        self.refresh_engine_busy();
        moved
    }
}
