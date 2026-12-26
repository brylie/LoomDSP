//! Escape during a drag that edits values: a curve's, a step grid's, or a
//! crossing grid's, and during a drag of tiles. The edits go back as they were at the press, as WCAG
//! 2.2's SC 2.5.2 (Pointer Cancellation) asks.

use super::*;

impl Interaction {
    /// True for a drag that Escape puts back.
    pub(super) fn cancels_back(&self) -> bool {
        matches!(
            self,
            Self::Curve { .. } | Self::Grid { .. } | Self::Crossing(_) | Self::Moving { .. }
        )
    }
}

impl CanvasModel<'_> {
    /// Cancels the drag of a curve, a step grid, a crossing grid, or tiles, and
    /// takes the key. The app puts a curve or a grid's cells back; a
    /// crossing's level goes back from here.
    pub(super) fn cancel_drag(&self, state: &mut CanvasInput, out: &mut Reaction) {
        match &state.interaction {
            Interaction::Curve { .. } => {
                if let Interaction::Curve {
                    module,
                    widget,
                    pressed: true,
                    ..
                } = std::mem::take(&mut state.interaction)
                {
                    self.emit(out, CanvasEvent::CurveCancel { module, widget });
                }
                state.last_curve_click = None;
            }
            Interaction::Grid { .. } => {
                if let Interaction::Grid { module, widget, .. } = std::mem::take(&mut state.interaction) {
                    self.emit(out, CanvasEvent::GridCancel { module, widget });
                }
                state.last_grid_click = None;
            }
            Interaction::Crossing(_) => self.cancel_crossing(state, out),
            Interaction::Moving { .. } => self.cancel_move(state, out),
            _ => return,
        }
        out.redraw();
        out.take();
    }
}
