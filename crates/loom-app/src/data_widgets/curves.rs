//! What each curve widget shows (panel-widgets.md, Curve): its view from the
//! descriptor, and its points and line from the node's curve, read with
//! [`Curve::value_at`] so the canvas draws the bend the module plays.

use loom_canvas::{CurveData, CurveView};
use loom_core::{Curve, CurveWidget, Node, SlotData, Widget};
use std::sync::Arc;

/// Places along each bent segment its line is drawn through: enough that
/// the steepest bend reads as a smooth curve at a larger view's size.
const SAMPLES: usize = 24;

/// The canvas view of a curve widget with `spec`.
pub(crate) fn curve_view(spec: &CurveWidget) -> CurveView {
    CurveView {
        size: spec.size(),
        x_word: spec.x_word.to_owned(),
        y_word: spec.y_word.to_owned(),
    }
}

/// The curve in the slot the curve widget `widget` of `node` edits, or
/// `None` while the slot is at its default.
fn slot_curve(node: &Node, widget: &Widget) -> Option<Arc<Curve>> {
    let index = widget.data_slot().and_then(|name| node.descriptor.data_index(name))?;
    match node.data(index) {
        Some(SlotData::Curve(curve)) => Some(curve.clone()),
        _ => None,
    }
}

/// The curve the slot the curve widget `widget` of `node` edits holds at
/// its default: the descriptor's points, or the straight line a new slot
/// holds. Control thread only, as it allocates.
fn default_curve(node: &Node, widget: &Widget) -> Curve {
    let spec = widget
        .data_slot()
        .and_then(|name| node.descriptor.data_index(name))
        .map(|index| &node.descriptor.data[index]);
    match spec.map(SlotData::played_default) {
        Some(SlotData::Curve(curve)) => (*curve).clone(),
        _ => Curve::straight(),
    }
}

/// What the curve widget `widget` of `node` draws now, from `source`.
pub(super) fn shown(node: &Node, widget: &Widget, source: &CurveSource) -> CurveData {
    match source.curve.as_deref() {
        Some(curve) => curve_data(curve),
        None => curve_data(&default_curve(node, widget)),
    }
}

/// What `curve` draws: its points, and its line, which runs through every
/// point and samples each bent segment at [`SAMPLES`] places between its
/// ends. A straight or flat segment needs only its ends, and a jump is the
/// upright piece between its two points.
pub(crate) fn curve_data(curve: &Curve) -> CurveData {
    let points = curve.points();
    let mut line = Vec::with_capacity(points.len() * 2);
    for (i, point) in points.iter().enumerate() {
        line.push([point.x, point.y]);
        let Some(next) = points.get(i + 1) else {
            break;
        };
        let bent = point.bend != 0.0 && next.y != point.y && next.x > point.x;
        if bent {
            for k in 1..SAMPLES {
                let x = point.x + (next.x - point.x) * k as f32 / SAMPLES as f32;
                // Strictly inside the segment, so the read is this segment's.
                if x > point.x && x < next.x {
                    line.push([x, curve.value_at(x)]);
                }
            }
        }
    }
    CurveData {
        points: points.iter().map(|p| [p.x, p.y]).collect(),
        line,
    }
}

/// What a curve's picture is worked out from: the module, and its slot's
/// curve, held so that it is never freed while kept, or none at the slot's
/// default. A new curve is a new allocation, so an edit is seen by its
/// address alone.
#[derive(Debug, Clone)]
pub(super) struct CurveSource {
    module: u32,
    curve: Option<Arc<Curve>>,
}

impl CurveSource {
    /// What the curve widget `widget` of `node`, module `module`, comes
    /// from now.
    pub(super) fn of(module: u32, node: &Node, widget: &Widget) -> Self {
        Self {
            module,
            curve: slot_curve(node, widget),
        }
    }
}

impl PartialEq for CurveSource {
    fn eq(&self, other: &Self) -> bool {
        let same = match (&self.curve, &other.curve) {
            (Some(a), Some(b)) => Arc::ptr_eq(a, b),
            (None, None) => true,
            _ => false,
        };
        self.module == other.module && same
    }
}

#[cfg(test)]
mod tests;
