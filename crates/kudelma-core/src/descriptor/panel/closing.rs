//! How a panel closes up around its hidden widgets (ADR-0030,
//! `docs/design/panels.md`, Panel layout, principle 5), and the size that
//! leaves it.

use super::{ModuleDescriptor, Widget, WidgetKind};
use crate::descriptor::FaceDraw;

/// What one widget covers along one side of a panel.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PanelSpan {
    /// The first grid line it covers.
    pub start: u8,
    /// How many lines it covers.
    pub len: u8,
    /// True for a widget the panel hides.
    pub hidden: bool,
}

impl PanelSpan {
    /// Whether the widget covers `line`.
    fn covers(&self, line: u8) -> bool {
        self.start <= line && line - self.start < self.len
    }
}

/// True for a lamp column on the outputs whose ports keep their names.
fn named_lamps(widget: &Widget) -> bool {
    let WidgetKind::Face { face, .. } = widget.kind else {
        return false;
    };
    matches!(face.draws, FaceDraw::Lamps(lamps) if lamps.outputs && lamps.names)
}

/// The grid lines, rows or columns, a panel `count` lines long loses: those
/// a hidden widget covers and no shown one does, in order. A line nothing
/// covers is the panel's own spacing, so it stays.
pub fn closed_lines(count: u8, spans: &[PanelSpan]) -> Vec<u8> {
    let covered = |line, hidden| spans.iter().any(|s| s.hidden == hidden && s.covers(line));
    (0..count)
        .filter(|&line| covered(line, true) && !covered(line, false))
        .collect()
}

impl ModuleDescriptor {
    /// Whether the module's tile can be resized at these parameter values:
    /// its panel shows a display that can grow. A meter in a port row keeps
    /// its size. Values that are missing count as the defaults.
    pub fn is_growable(&self, values: &[f32]) -> bool {
        let widgets = self.panel.widgets.iter();
        widgets
            .filter(|w| w.kind.is_growable() && w.beside.is_none())
            .any(|w| self.is_widget_shown(w, values))
    }

    /// True when a light shown for these parameter values stands beside an
    /// output's jack, which widens an output column beside the panel
    /// (module-faces.md, A lamp beside one jack). So does a lamp column on
    /// the outputs whose ports keep their names, since those stand inward of
    /// its cells. A hidden lamp counts for nothing, as the canvas draws no
    /// lamp cell for it. Values that are missing count as the defaults.
    pub fn has_port_lamp(&self, values: &[f32]) -> bool {
        let widgets = self.panel.widgets.iter();
        widgets
            .filter(|w| (w.kind == WidgetKind::Light && w.beside.is_some()) || named_lamps(w))
            .any(|w| self.is_widget_shown(w, values))
    }

    /// Width and height of the module's panel for these parameter values, in
    /// grid units: the declared size, less the columns only hidden displays
    /// used and, when a control, a step grid, or a curve is hidden, the rows
    /// only hidden widgets used. Values that are missing count as the
    /// defaults.
    pub fn panel_size(&self, values: &[f32]) -> (u8, u8) {
        let panel = &self.panel;
        let hidden = |w: &Widget| !self.is_widget_shown(w, values);
        // A hidden control, step grid, or curve takes its rows and keeps the
        // panel's width. A hidden display takes its columns.
        let keeps_width = |w: &Widget| w.is_control() || w.data_slot().is_some();
        let columns: Vec<PanelSpan> = panel
            .widgets
            .iter()
            .map(|w| PanelSpan {
                start: w.x,
                len: self.widget_size(w).0,
                hidden: !keeps_width(w) && hidden(w),
            })
            .collect();
        let width = panel.width - closed_lines(panel.width, &columns).len() as u8;
        if !panel.widgets.iter().any(|w| keeps_width(w) && hidden(w)) {
            return (width, panel.height);
        }
        let rows: Vec<PanelSpan> = panel
            .widgets
            .iter()
            .map(|w| PanelSpan {
                start: w.y,
                len: self.widget_size(w).1,
                hidden: hidden(w),
            })
            .collect();
        (width, panel.height - closed_lines(panel.height, &rows).len() as u8)
    }
}

#[cfg(test)]
mod tests;
