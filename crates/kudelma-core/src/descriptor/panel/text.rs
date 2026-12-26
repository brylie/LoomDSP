//! The words a module forms itself for its panel, a readout's text and its
//! status line, and what it reads to form them.

/// Text a module forms itself for its panel: a readout's own text, or the
/// tile's spoken line while its face is not built yet. It runs on the UI
/// thread, never in audio processing.
pub type PanelText = fn(&PanelRead<'_>) -> String;

/// What a readout's status line says, and in which tone
/// ([`Widget::with_status`](super::Widget::with_status)).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct StatusLine {
    /// The words, or "" for an empty line.
    pub text: String,
    /// True for a problem, drawn in the warning text style; false for a
    /// confirmation, drawn in muted text.
    pub warning: bool,
}

impl StatusLine {
    /// A problem, such as "No Send with this name".
    pub fn warning(text: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            warning: true,
        }
    }

    /// A confirmation, such as "2 Receives".
    pub fn note(text: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            warning: false,
        }
    }
}

/// Forms a readout's status line from the same reading as its text.
pub type PanelStatus = fn(&PanelRead<'_>) -> StatusLine;

/// What a [`PanelText`] reads.
#[derive(Debug, Clone, Copy)]
pub struct PanelRead<'a> {
    /// The module's display values, in the order the descriptor lists them.
    /// A trigger reads 0, because reading one takes it.
    pub displays: &'a [f32],
    /// The module's parameter values, in the descriptor's order.
    pub params: &'a [f32],
    /// The tempo now, in quarter notes per minute.
    pub tempo: f64,
    /// Quarter notes in a bar of the time signature now.
    pub quarters_per_bar: f64,
    /// Which inputs have a cable: bit `i` for input `i` (a module has at
    /// most 64). A line that speaks of a cable reads it, such as the Ring
    /// Modulator's "Modulated by a cable." (shapers.md, rule 34).
    pub inputs_cabled: u64,
    /// The module's data, one value per data slot in the descriptor's order,
    /// such as a Send's name. Empty where the reader has none.
    pub data: &'a [crate::SlotData],
    /// What a Send or a Receive is joined to (ADR-0083), which only the
    /// graph knows. `None` for another module, or where the reader has no
    /// graph.
    pub link: Option<crate::LinkState>,
}

impl PanelRead<'_> {
    /// True when input `index` has a cable.
    pub fn is_cabled(&self, index: usize) -> bool {
        index < 64 && self.inputs_cabled & (1 << index) != 0
    }
}
