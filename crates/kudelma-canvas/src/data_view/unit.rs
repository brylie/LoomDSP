//! What a cell of a step grid is called in the grid's texts: a step, or a
//! partial of a tone (panel-widgets.md, Step grid, What a cell is called).

/// What one cell along a lane of a step grid is. Every text that would say
/// "step" takes its word from here. A keys grid's cells are notes, and keep
/// the default.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum GridUnit {
    /// A step in time.
    #[default]
    Step,
    /// A partial of a tone.
    Partial,
}

impl GridUnit {
    /// One cell inside a sentence: "Pitch, step 3 of 16".
    pub fn one(self) -> &'static str {
        match self {
            Self::Step => "step",
            Self::Partial => "partial",
        }
    }

    /// One cell at the start of a sentence: "Step 3 of 16".
    pub fn one_first(self) -> &'static str {
        match self {
            Self::Step => "Step",
            Self::Partial => "Partial",
        }
    }

    /// Several cells inside a sentence: "7 of 16 steps".
    pub fn many(self) -> &'static str {
        match self {
            Self::Step => "steps",
            Self::Partial => "partials",
        }
    }

    /// Several cells at the start of a sentence: "Steps 17 to 32 of 64".
    pub fn many_first(self) -> &'static str {
        match self {
            Self::Step => "Steps",
            Self::Partial => "Partials",
        }
    }

    /// What the status line says over a grid's scrollbar row and its column
    /// of lane names, on a grid that has somewhere to scroll.
    pub fn scroll_hint(self) -> &'static str {
        match self {
            Self::Step => "Shift and the wheel scrolls the steps.",
            Self::Partial => "Shift and the wheel scrolls the partials.",
        }
    }

    /// The hover text of a scrollbar's thumb.
    pub fn thumb_hover(self) -> &'static str {
        match self {
            Self::Step => "Scroll to see more steps. The arrow keys reach every step.",
            Self::Partial => "Scroll to see more partials. The arrow keys reach every partial.",
        }
    }
}
