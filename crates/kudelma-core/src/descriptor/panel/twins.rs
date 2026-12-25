//! Which widgets twin a parameter a face's handle moves (module-faces.md,
//! rule 1).

use super::{Widget, WidgetKind};

impl Widget {
    /// True for a widget that is a knob twin of `param`: a knob, fader,
    /// number, or select bound to it, or one piece of a range
    /// (module-faces.md, rule 1).
    pub fn is_twin_of(&self, param: &str) -> bool {
        match self.kind {
            // A select twins a handle on a choice, which only a face that
            // places each choice may have (module-faces.md, A choice as a
            // handle's twin).
            WidgetKind::Knob
            | WidgetKind::Fader { .. }
            | WidgetKind::Number { .. }
            | WidgetKind::Select
            | WidgetKind::TwoWay => self.bind == param,
            WidgetKind::Range { .. } => self.binds(param),
            _ => false,
        }
    }

    /// True when `param` is a range's second piece, its high value, which
    /// a handle on it moves as that piece.
    pub fn is_second_piece(&self, param: &str) -> bool {
        matches!(self.kind, WidgetKind::Range { high, .. } if high == param)
    }
}
