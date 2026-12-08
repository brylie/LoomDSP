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

/// The curve in the slot the curve widget `widget` of `node` edits, if the
/// slot holds one.
pub(super) fn slot_curve(node: &Node, widget: &Widget) -> Option<Arc<Curve>> {
    let index = widget.data_slot().and_then(|name| node.descriptor.data_index(name))?;
    match node.data(index) {
        Some(SlotData::Curve(curve)) => Some(curve.clone()),
        _ => None,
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
/// curve, held so that it is never freed while kept. A new curve is a new
/// allocation, so an edit is seen by its address alone.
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

    /// The curve it holds, if the slot holds one.
    pub(super) fn curve(&self) -> Option<&Curve> {
        self.curve.as_deref()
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
