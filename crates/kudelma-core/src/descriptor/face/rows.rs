//! The Event lanes archetype in its rows form: rows of steps stacked as they
//! grow, the newest at the bottom (module-faces.md, The rows form).

/// The most rows a rows face draws: the one that plays and ten before it.
pub const FACE_ROWS: usize = 11;

/// The most steps a row has: one bit of a word for each.
pub const ROW_STEPS: usize = 32;

/// What a rows face draws, and where it comes from.
#[derive(Debug, Clone, Copy)]
pub struct RowsDraw {
    /// How many words the module's read-out has (telemetry.md, Module
    /// read-outs).
    pub words: usize,
    /// Turns the read-out's words into the rows the face draws. The module
    /// owns the layout of its words; the face reads only this.
    pub rows: fn(&[u32]) -> RowsState,
    /// The display value of the step that plays, from 1, or 0 before the
    /// first.
    pub step: &'static str,
    /// The parameter that sets how many steps a row has, for a picture
    /// before the module has run.
    pub steps: &'static str,
    /// The face's title band, in grid units, where the controls that say
    /// how the rows grow stand (module-faces.md, The title band).
    pub band: u8,
}

impl PartialEq for RowsDraw {
    /// Equal when all but the function is: two functions have no useful
    /// comparison.
    fn eq(&self, other: &Self) -> bool {
        self.words == other.words && self.step == other.step && self.steps == other.steps && self.band == other.band
    }
}

impl Eq for RowsDraw {}

/// The rows a module has grown, decoded from its read-out: plain data, so
/// the app needs no module's word layout.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct RowsState {
    /// How many steps the playhead passes, 1 to [`ROW_STEPS`]; 0 before the
    /// module has run.
    pub steps: u32,
    /// How many of `rows` are there, at most [`FACE_ROWS`].
    pub count: usize,
    /// The rows, the newest first: bit `i` is step `i + 1`, 1 when live.
    pub rows: [u32; FACE_ROWS],
}
