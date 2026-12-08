//! The curve widget on a module's panel: its constructor and its checks
//! (panel-widgets.md, Curve).

use super::{Widget, WidgetKind};
use crate::descriptor::{DataKind, DisplayKind, ModuleDescriptor};

/// The smallest curve a panel may hold, in grid units: wide enough to tell
/// points apart and tall enough to see a bend (panel-widgets.md, Curve, Size).
pub const CURVE_MIN: (u8, u8) = (9, 6);

impl Widget {
    /// A curve `width` by `height` grid units at `x`, `y`, editing the curve
    /// slot `slot`. `position` names the display value, from 0 to 1, where
    /// the module reads the curve, if it shows one (panel-widgets.md, Curve,
    /// Live position).
    pub const fn curve(
        x: u8,
        y: u8,
        slot: &'static str,
        width: u8,
        height: u8,
        position: Option<&'static str>,
    ) -> Self {
        Self {
            kind: WidgetKind::Curve {
                width,
                height,
                position,
            },
            x,
            y,
            bind: slot,
            caption: None,
            shown_when: None,
            width: None,
            beside_knobs: false,
        }
    }
}

impl ModuleDescriptor {
    /// Checks the curve at widget `index`: a curve slot of this module, one
    /// curve on it, no caption of its own, at least [`CURVE_MIN`], and a
    /// live position that is a display value of this module and no trigger.
    pub(super) fn check_curve(
        &self,
        index: usize,
        size: (u8, u8),
        position: Option<&'static str>,
    ) -> Result<(), &'static str> {
        let widgets = self.panel.widgets;
        let slot_name = widgets[index].bind;
        let Some(slot) = self.data_index(slot_name).map(|i| &self.data[i]) else {
            return Err("no such data slot");
        };
        if size.0 < CURVE_MIN.0 || size.1 < CURVE_MIN.1 {
            return Err("a curve is at least 9 units wide and 6 high");
        }
        // A slot that makes no sense is the slot check's to report.
        if slot.problem().is_some() {
            return Ok(());
        }
        if !matches!(slot.kind, DataKind::Curve(_)) {
            return Err("a curve needs a curve slot");
        }
        // Text comes from the descriptor: the slot's label names it
        // (panel-widgets.md, rule 5).
        if widgets[index].caption.is_some() {
            return Err("a curve has no caption of its own: its slot's label names it");
        }
        if widgets[..index].iter().any(|w| w.data_slot() == Some(slot_name)) {
            return Err("a slot has one curve on a panel");
        }
        if let Some(position) = position {
            let Some(display) = self.displays.iter().find(|d| d.name == position) else {
                return Err("a curve's live position is a display value of this module");
            };
            // Reading a trigger takes it, so only the watcher may.
            if display.kind == DisplayKind::Trigger {
                return Err("a curve's live position cannot be a trigger, because reading one takes it");
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests;
