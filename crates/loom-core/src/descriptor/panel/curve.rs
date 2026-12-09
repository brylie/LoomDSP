//! The curve widget on a module's panel: its constructor and its checks
//! (panel-widgets.md, Curve).

use super::{Widget, WidgetKind};
use crate::descriptor::{DataKind, DisplayKind, DisplayRange, ModuleDescriptor};

/// The smallest curve a panel may hold, in grid units: wide enough to tell
/// points apart and tall enough to see a bend (panel-widgets.md, Curve, Size).
pub const CURVE_MIN: (u8, u8) = (9, 6);

/// A curve widget's layout and what it shows besides its points.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CurveWidget {
    /// Width in grid units, at least [`CURVE_MIN`]'s.
    pub width: u8,
    /// Height in grid units, at least [`CURVE_MIN`]'s.
    pub height: u8,
    /// The display value, from 0 to 1, that says where the module reads the
    /// curve, drawn as a line across it (panel-widgets.md, Curve, Live
    /// position). `None` draws no line.
    pub position: Option<&'static str>,
    /// What `x` means, in lowercase plain words, for hover text and a
    /// screen reader: "time" in "point 3 of 7, time 0.25, level 0.80"
    /// (panel-widgets.md, Curve, Screen reader).
    pub x_word: &'static str,
    /// What `y` means, in the same form: "level".
    pub y_word: &'static str,
}

impl CurveWidget {
    /// A curve `width` by `height` grid units with no live position, whose
    /// axes read as `x_word` and `y_word`.
    pub const fn new(width: u8, height: u8, x_word: &'static str, y_word: &'static str) -> Self {
        Self {
            width,
            height,
            position: None,
            x_word,
            y_word,
        }
    }

    /// This curve, drawing a line where the display value `position` says
    /// the module reads it.
    pub const fn position(self, position: &'static str) -> Self {
        Self {
            position: Some(position),
            ..self
        }
    }

    /// Width and height in grid units.
    pub const fn size(&self) -> (u8, u8) {
        (self.width, self.height)
    }
}

impl Widget {
    /// A curve at `x`, `y` editing the curve slot `slot`.
    pub const fn curve(x: u8, y: u8, slot: &'static str, spec: &'static CurveWidget) -> Self {
        Self {
            kind: WidgetKind::Curve { spec },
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
    /// live position that is a display value of this module from 0 to 1 and
    /// no trigger.
    pub(super) fn check_curve(&self, index: usize, spec: &CurveWidget) -> Result<(), &'static str> {
        let (size, position) = (spec.size(), spec.position);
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
        if !plain_word(spec.x_word) || !plain_word(spec.y_word) {
            return Err("a curve's axis words are one or two plain lowercase words, as \"time\" and \"level\"");
        }
        if let Some(position) = position {
            let Some(display) = self.displays.iter().find(|d| d.name == position) else {
                return Err("a curve's live position is a display value of this module");
            };
            // Reading a trigger takes it, so only the watcher may.
            if display.kind == DisplayKind::Trigger {
                return Err("a curve's live position cannot be a trigger, because reading one takes it");
            }
            // The line stands where the module reads the curve, on the
            // curve's own axis from 0 to 1.
            if display.range != DisplayRange::UNIT {
                return Err("a curve's live position is a display value from 0 to 1 (DisplayRange::UNIT)");
            }
        }
        Ok(())
    }
}

/// True for one or two words of lowercase letters, joined by a space or a
/// hyphen, at most 16 characters: text read in the middle of a sentence,
/// never a code (port-and-parameter-text.md).
const fn plain_word(text: &str) -> bool {
    let bytes = text.as_bytes();
    if bytes.is_empty() || bytes.len() > 16 {
        return false;
    }
    let mut breaks = 0;
    let mut i = 0;
    while i < bytes.len() {
        let b = bytes[i];
        if b == b' ' || b == b'-' {
            // A break between two letters only.
            if i == 0 || i + 1 == bytes.len() || !bytes[i - 1].is_ascii_lowercase() {
                return false;
            }
            breaks += 1;
        } else if !b.is_ascii_lowercase() {
            return false;
        }
        i += 1;
    }
    breaks <= 1
}

#[cfg(test)]
mod tests;
