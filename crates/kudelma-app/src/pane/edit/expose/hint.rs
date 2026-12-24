//! The hint of a held shortcut key (panels.md, Expose by drag, How a player
//! finds it). While the pane is open and the key has been held for half a
//! second over a control or a display, the canvas reports what a drag with
//! the key would take. The app shows the grab pointer and says on the
//! status line what a drop would do. A control that cannot be exposed gets
//! no hint: its drag says why once it begins.

use super::Wanted;
use crate::App;
use kudelma_ui_core::{Cursor, Platform};

/// The hover text's last line on a control that a drag with the key takes
/// to the panel, while the pane is open. It names the key the drag takes,
/// from the same place the key is read.
pub(crate) const EXPOSE_TIP: &str = match Platform::current() {
    Platform::Mac => "Cmd-drag to the panel to expose it.",
    Platform::Other => "Ctrl-drag to the panel to expose it.",
};

impl App {
    /// Sets the status line's hint from what the canvas last reported,
    /// with the words for the patch as it is now. Run after every update,
    /// so an Undo while the key is held never leaves old words.
    pub(crate) fn refresh_expose_hint(&mut self) {
        // A step grid's cell says what a press there does, unless the key
        // is held for a drag to the panel.
        let words = self
            .expose_hint_words()
            .or_else(|| self.session.grid.hint.map(str::to_owned));
        self.alerts.set_expose_hint(words);
    }

    /// True when a drag with the key from `widgets` of tile `module` would
    /// expose something not on the panel yet: the hover text's expose tip
    /// shows only there. A control that cannot be exposed gets no tip, so
    /// the tip never promises a drag that only says no, and one exposed
    /// already keeps its note alone (panels.md, Expose by drag, How a
    /// player finds it).
    pub(crate) fn shows_expose_tip(&self, module: u32, widgets: &[usize]) -> bool {
        matches!(self.wanted(module, widgets), Wanted::Expose { .. })
    }

    /// The grab hand while the expose hint shows, or `None` where the
    /// canvas decides. A step grid's hint shares the status line, not the
    /// hand.
    pub(crate) fn hint_cursor(&self) -> Option<Cursor> {
        self.expose_hint_words().is_some().then_some(Cursor::Grab)
    }

    /// What the status line says while the key is held over a control:
    /// "Drag to the panel to expose Cutoff", or "Cutoff is on the panel
    /// already". `None` with no hint, with the pane closed, or for a control
    /// that cannot be exposed.
    fn expose_hint_words(&self) -> Option<String> {
        let (module, widgets) = self.session.pane.hint.as_ref().filter(|_| self.pane_open)?;
        match self.wanted(*module, widgets) {
            Wanted::Cannot(_) => None,
            Wanted::Already(names) => Some(format!("{} is on the panel already", names.first()?)),
            Wanted::Expose { items, .. } => {
                let labels: Vec<&str> = items.iter().map(|(_, label)| label.as_str()).collect();
                Some(format!("Drag to the panel to expose {}", labels.join(" and ")))
            }
        }
    }
}
