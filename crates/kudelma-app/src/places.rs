//! Where the canvas and the Panel pane are, for the accessibility tree and
//! the control channel.
//!
//! Every other part of the window is placed by the runtime's layout, by
//! its UI ID (`Context::bounds`); the place and the camera of each of these
//! two come from its own element (`canvas.rs`).

use kudelma_canvas::{CanvasTyped, CanvasView};

/// What the window holds of the canvas and the Panel pane: their places and
/// cameras, and the open typed field.
#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct Places {
    /// The patch canvas and its camera.
    pub canvas: Option<CanvasView>,
    /// The Panel pane's controls and how they are placed, while it is open.
    pub pane: Option<CanvasView>,
    /// The larger view's body and how its widget is placed, while it is
    /// open.
    pub larger: Option<CanvasView>,
    /// The value editor drawn over a tile, if open.
    pub typed: Option<CanvasTyped>,
    /// The part a search looked for by its UI ID is in the layout but
    /// scrolled out of view: a pointer sent there would land on something
    /// else, so `locate` refuses it.
    pub(crate) scrolled_out: bool,
}

impl Places {
    /// The canvas, the Panel pane, and the open typed field, read from their
    /// elements.
    pub(crate) fn live(
        canvas: Option<CanvasView>,
        pane: Option<CanvasView>,
        larger: Option<CanvasView>,
        typed: Option<CanvasTyped>,
    ) -> Self {
        Self {
            canvas,
            pane,
            larger,
            typed,
            scrolled_out: false,
        }
    }

    /// Where `view` is.
    pub(crate) fn of(&self, view: crate::canvas::View) -> Option<CanvasView> {
        match view {
            crate::canvas::View::Canvas => self.canvas,
            crate::canvas::View::Pane => self.pane,
            crate::canvas::View::Larger => self.larger,
        }
    }
}
