//! A toggle that an input decides over while a cable is in it
//! (panel-widgets.md, A toggle a cable drives).

use crate::descriptor::{DisplayKind, ModuleDescriptor, Widget, WidgetKind};

/// A switched input that decides over a toggle, as Mute's gate does over its
/// button (ADR-0043; panel-widgets.md, A toggle a cable drives).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DrivenBy {
    /// The input's name.
    pub input: &'static str,
    /// The level display value of the state now: on from 0.5.
    pub shows: &'static str,
}

impl Widget {
    /// This toggle, decided by input `input` while a cable is in it. The
    /// toggle then shows the state now, from the level display value `shows`,
    /// and takes no press. The registry refuses it on another kind, with an
    /// input that is not one, or with a display value that is not a level
    /// (panel-widgets.md, A toggle a cable drives).
    pub const fn driven_by(mut self, input: &'static str, shows: &'static str) -> Self {
        self.driven = Some(DrivenBy { input, shows });
        self
    }
}

impl ModuleDescriptor {
    /// Checks a toggle an input decides over: it is a toggle, its input is
    /// one of the module's, and its display value is a level, which any part
    /// of the app may read (panel-widgets.md, A toggle a cable drives).
    pub(crate) fn check_driven(&self, widget: &Widget, driven: DrivenBy) -> Result<(), String> {
        if widget.kind != WidgetKind::Toggle {
            return Err("only a toggle shows the state an input sets".to_string());
        }
        if self.input_index(driven.input).is_none() {
            return Err(format!("driven by `{}`: no such input", driven.input));
        }
        let level = self
            .display_index(driven.shows)
            .is_some_and(|i| self.displays[i].kind == DisplayKind::Level);
        if !level {
            return Err(format!("shows `{}` while driven: not a level display", driven.shows));
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests;
