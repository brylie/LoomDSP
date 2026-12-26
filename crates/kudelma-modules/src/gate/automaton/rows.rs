//! The rows Growing Pattern keeps for its face, and the words of its
//! read-out (module-faces.md, The rows form).

use kudelma_core::{FACE_ROWS, FaceDraw, FaceKind, FaceSpec, ROW_STEPS, RowsDraw, RowsState};

/// Where each part of the read-out sits, in words. [`Grown::write`] writes
/// them and [`rows_state`] reads them, so the two never disagree.
mod words {
    use super::FACE_ROWS;
    /// How many steps the playhead passes.
    pub const STEPS: usize = 0;
    /// How many rows follow.
    pub const COUNT: usize = 1;
    /// The rows, the newest first.
    pub const ROWS: usize = 2;
    /// How many words there are.
    pub const LEN: usize = ROWS + FACE_ROWS;
}

/// The face: the rows as they grow.
pub(super) static FACE: FaceSpec = FaceSpec {
    kind: FaceKind::Rows,
    handles: &[],
    reads: &["step"],
    mode: None,
    draws: FaceDraw::Rows(RowsDraw {
        words: words::LEN,
        rows: rows_state,
        step: "step",
        steps: "steps",
        band: 3,
    }),
};

/// The rows in a read-out's words. Words that are not there read as 0.
fn rows_state(read: &[u32]) -> RowsState {
    let word = |at: usize| read.get(at).copied().unwrap_or(0);
    RowsState {
        steps: word(words::STEPS).min(ROW_STEPS as u32),
        count: (word(words::COUNT) as usize).min(FACE_ROWS),
        rows: std::array::from_fn(|i| word(words::ROWS + i)),
    }
}

/// The last rows a module grew, for its face. It only watches: nothing that
/// plays reads it.
#[derive(Debug, Clone, Default)]
pub(super) struct Grown {
    shown: RowsState,
    /// Changes whenever `shown` does.
    version: u32,
}

impl Grown {
    /// The start row alone: the rows before it belong to a pattern that
    /// ended.
    pub fn start(&mut self, row: u64) {
        self.set(RowsState {
            steps: self.shown.steps,
            count: 1,
            rows: std::array::from_fn(|i| if i == 0 { row as u32 } else { 0 }),
        });
    }

    /// A new row under the others, which each move up by one.
    pub fn push(&mut self, row: u64) {
        let mut next = self.shown;
        next.rows.rotate_right(1);
        next.rows[0] = row as u32;
        next.count = (next.count + 1).min(FACE_ROWS);
        // Counted also when the row is the same as every row before it.
        self.shown = next;
        self.version = self.version.wrapping_add(1);
    }

    /// How many steps the playhead passes now.
    pub fn set_steps(&mut self, steps: u32) {
        self.set(RowsState { steps, ..self.shown });
    }

    fn set(&mut self, next: RowsState) {
        if next != self.shown {
            self.shown = next;
            self.version = self.version.wrapping_add(1);
        }
    }

    /// A number that changes whenever [`Grown::write`] would write something
    /// else.
    pub fn version(&self) -> u32 {
        self.version
    }

    /// Writes the read-out's words.
    pub fn write(&self, out: &mut [u32]) {
        let mut put = |at: usize, value: u32| {
            if let Some(word) = out.get_mut(at) {
                *word = value;
            }
        };
        put(words::STEPS, self.shown.steps);
        put(words::COUNT, self.shown.count as u32);
        for (i, &row) in self.shown.rows.iter().enumerate() {
            put(words::ROWS + i, row);
        }
    }
}

#[cfg(test)]
mod tests;
