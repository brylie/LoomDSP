//! What each curve widget shows (panel-widgets.md, Curve): its view from the
//! descriptor, and its points and line from the node's curve, read with
//! [`Curve::value_at`] so the canvas draws the bend the module plays.

use loom_canvas::{CurveData, CurveView};
use loom_core::{Curve, CurveWidget, Node, SlotData, Widget, WidgetKind};
use std::sync::Arc;

/// How far, as a part of the unit square, the middle of a drawn piece of
/// a bent segment may lie from the curve the module reads: well under a
/// pixel at a larger view's size (panel-widgets.md, Curve, On a tile).
const TOLERANCE: f32 = 0.002;

/// How many times a piece is halved at most, so a segment is drawn in at
/// most 1,024 pieces.
const MOST_SPLITS: u32 = 10;

/// How many points a curve's description lists one by one. A curve with
/// more is read as its summary alone, as a long list is no use by ear
/// (panel-widgets.md, Curve, Screen reader).
const LISTED: usize = 8;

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
    let (x_word, y_word) = match widget.kind {
        WidgetKind::Curve { spec } => (spec.x_word, spec.y_word),
        _ => ("x", "y"),
    };
    match source.curve.as_deref() {
        Some(curve) => curve_data(curve, x_word, y_word),
        None => curve_data(&default_curve(node, widget), x_word, y_word),
    }
}

/// What `curve` draws and says, read in its axis words `x_word` and
/// `y_word`: its points, its words, and its line. The line runs through
/// every point. A straight or flat segment needs only its ends, and a jump
/// is the upright piece between its two points. A bent segment is halved
/// while the middle of a piece lies more than [`TOLERANCE`] from where
/// [`Curve::value_at`] reads it, so the line is the bend the module plays
/// and the bend's rule stays in `loom-core`.
pub(crate) fn curve_data(curve: &Curve, x_word: &str, y_word: &str) -> CurveData {
    let points = curve.points();
    let mut line = Vec::with_capacity(points.len() * 2);
    for (i, point) in points.iter().enumerate() {
        line.push([point.x, point.y]);
        let Some(next) = points.get(i + 1) else {
            break;
        };
        let bent = point.bend != 0.0 && next.y != point.y && next.x > point.x;
        if bent {
            split(curve, [point.x, point.y], [next.x, next.y], MOST_SPLITS, &mut line);
        }
    }
    let points: Vec<[f32; 2]> = points.iter().map(|p| [p.x, p.y]).collect();
    CurveData {
        words: curve_words(x_word, y_word, &points),
        points,
        line,
    }
}

/// Pushes the places strictly between `from` and `to`, left to right, that
/// draw the piece between them within [`TOLERANCE`] of the curve: none
/// when its middle is close enough, or when `left` halvings are spent.
fn split(curve: &Curve, from: [f32; 2], to: [f32; 2], left: u32, line: &mut Vec<[f32; 2]>) {
    let x = (from[0] + to[0]) * 0.5;
    // Strictly inside the piece, so the read is this segment's.
    if left == 0 || x <= from[0] || x >= to[0] {
        return;
    }
    let middle = [x, curve.value_at(x)];
    if (middle[1] - (from[1] + to[1]) * 0.5).abs() <= TOLERANCE {
        return;
    }
    split(curve, from, middle, left - 1, line);
    line.push(middle);
    split(curve, middle, to, left - 1, line);
}

/// What a screen reader and the hover text say of a curve of `points`, in
/// its axis words with two decimals: a summary, "7 points, time 0.00 to
/// 1.00, level 0.00 to 0.80, highest 0.80 at time 0.25", then each point,
/// "point 3 of 7, time 0.25, level 0.80", when there are at most
/// [`LISTED`]. Worked out when the data changes, not on each read.
pub(crate) fn curve_words(x_word: &str, y_word: &str, points: &[[f32; 2]]) -> String {
    let count = points.len();
    let Some(&[first, _]) = points.first() else {
        return "no points".to_owned();
    };
    let last = points.last().map_or(first, |p| p[0]);
    let low = points.iter().map(|p| p[1]).fold(f32::INFINITY, f32::min);
    // The first point at the highest value, left to right.
    let [high_x, high] = points
        .iter()
        .copied()
        .fold(points[0], |best, p| if p[1] > best[1] { p } else { best });
    let noun = if count == 1 { "point" } else { "points" };
    let mut words = format!(
        "{count} {noun}, {x_word} {first:.2} to {last:.2}, {y_word} {low:.2} to {high:.2}, \
         highest {high:.2} at {x_word} {high_x:.2}"
    );
    if count <= LISTED {
        let listed: Vec<String> = (points.iter().enumerate())
            .map(|(i, [x, y])| format!("point {} of {count}, {x_word} {x:.2}, {y_word} {y:.2}", i + 1))
            .collect();
        words.push_str(": ");
        words.push_str(&listed.join("; "));
    }
    words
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
