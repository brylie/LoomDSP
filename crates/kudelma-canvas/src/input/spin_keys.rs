//! The keys of a number that counts whole steps (panel-widgets.md, Number).

use super::*;

/// How many whole steps Page Up and Page Down move a number that counts
/// (panel-widgets.md, Number).
pub(crate) const PAGE_STEPS: f32 = 4.0;

impl CanvasModel<'_> {
    /// What `key` does to the focused number when it counts whole steps
    /// ([WAI-ARIA APG, Spinbutton](https://www.w3.org/WAI/ARIA/apg/patterns/spinbutton/)):
    /// Page Up and Page Down step by [`PAGE_STEPS`], Home and End go to the
    /// ends, and with the shortcut key held (`command`) Up and Down stand
    /// for the Page keys and Left and Right for Home and End, for a compact
    /// keyboard (panel-widgets.md, Number). The plain arrows are every
    /// number's own. Gives the module, the widget, and the position the key
    /// sets.
    pub(super) fn spin_key(&self, state: &CanvasInput, key: &Key, command: bool) -> Option<(u32, usize, f32)> {
        let (module, widget) = state.focus.control()?;
        let Some(WidgetViewKind::Number { steps, .. }) = self.widget_kind(module, widget) else {
            return None;
        };
        if *steps == 0 {
            return None;
        }
        let steps = *steps as f32;
        let at = (self.position(module, widget) * steps).round();
        let next = match (key, command) {
            (Key::Home, false) | (Key::Left, true) => 0.0,
            (Key::End, false) | (Key::Right, true) => steps,
            (Key::PageUp, false) | (Key::Up, true) => at + PAGE_STEPS,
            (Key::PageDown, false) | (Key::Down, true) => at - PAGE_STEPS,
            _ => return None,
        };
        Some((module, widget, next.clamp(0.0, steps) / steps))
    }
}
