//! What each curve widget shows (panel-widgets.md, Curve): its view from the
//! descriptor, and its points and line from the node's curve, read with
//! [`Curve::value_at`] so the canvas draws the bend the module plays.

#![expect(
    clippy::disallowed_methods,
    reason = "edge: reads names from a descriptor's own panel, face, and data specs (ADR-0080)"
)]

use kudelma_canvas::{CurveData, CurveFlag, CurveView, FlagShape, PointKind};
use kudelma_core::{Curve, CurveSpec, CurveWidget, DataKind, MarkerFlag, Node, SlotData, Widget, WidgetKind};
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

/// The canvas view of a curve widget with `spec`, on a module whose
/// outputs are `outputs`: its colour is the signal of the output it names.
pub(crate) fn curve_view(spec: &CurveWidget, outputs: &[kudelma_core::PortSpec]) -> CurveView {
    CurveView {
        expands: true,
        quarters: false,
        signal: spec
            .signal_of
            .and_then(|name| outputs.iter().find(|port| port.name == name))
            .map(|port| crate::scene::signal_role(port.signal)),
        size: spec.size(),
        x_word: spec.x_word.to_owned(),
        y_word: spec.y_word.to_owned(),
        snap: snap_steps(spec.snap, kudelma_core::TimeSignature::FOUR_FOUR),
    }
}

/// How many steps a dragged point snaps to, across and up, for `snap` in a
/// patch whose bar is `signature` (panel-widgets.md, Curve, Snap).
pub(crate) fn snap_steps(snap: kudelma_core::CurveSnap, signature: kudelma_core::TimeSignature) -> [u16; 2] {
    let even = u16::from(kudelma_core::CURVE_SNAP);
    match snap {
        kudelma_core::CurveSnap::Even(steps) => [u16::from(steps); 2],
        kudelma_core::CurveSnap::Beats => {
            let beats = u16::try_from(signature.numerator).unwrap_or(u16::MAX);
            [beats.saturating_mul(4), even]
        }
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
    let default;
    let curve = match source.curve.as_deref() {
        Some(curve) => curve,
        None => {
            default = default_curve(node, widget);
            &default
        }
    };
    let spec = widget
        .data_slot()
        .and_then(|name| node.descriptor.data_index(name))
        .and_then(|index| match &node.descriptor.data[index].kind {
            DataKind::Curve(spec) => Some(spec),
            _ => None,
        });
    CurveData {
        flags: spec.map_or_else(Vec::new, |spec| flags_of(curve, spec)),
        pinned: spec.is_some_and(|spec| curve.is_pinned(spec)),
        kinds: spec.map_or_else(Vec::new, |spec| {
            (0..curve.points().len())
                .map(|point| point_kind(curve, spec, point))
                .collect()
        }),
        ..curve_data(curve, x_word, y_word)
    }
}

/// How `curve`'s line passes through point `point` in a slot with `spec`, or
/// why the point is always a corner there.
pub(crate) fn point_kind(curve: &Curve, spec: &CurveSpec, point: usize) -> PointKind {
    let end = point == 0 || point + 1 == curve.points().len();
    if curve.is_smooth(point) {
        PointKind::Smooth
    } else if curve.can_be_smooth(point, spec) {
        PointKind::Corner
    } else if end && !spec.wrap {
        PointKind::End
    } else {
        PointKind::Jump
    }
}

/// The flags of `curve`'s markers, in the order the slot `spec` declares
/// them, each with its label and its shape (panel-widgets.md, Curve,
/// Markers). A marker the curve does not hold has no flag.
pub(crate) fn flags_of(curve: &Curve, spec: &CurveSpec) -> Vec<CurveFlag> {
    spec.markers
        .iter()
        .enumerate()
        .filter_map(|(index, marker)| {
            Some(CurveFlag {
                marker: index,
                label: marker.label.to_owned(),
                point: curve.marker(marker.id)?,
                shape: match marker.flag {
                    MarkerFlag::Point => FlagShape::Point,
                    MarkerFlag::Starts => FlagShape::Starts,
                    MarkerFlag::Ends => FlagShape::Ends,
                },
            })
        })
        .collect()
}

/// What `curve` draws and says, read in its axis words `x_word` and
/// `y_word`: its points, its words, and its line. The line runs through
/// every point. A straight or flat segment needs only its ends, and a jump
/// is the upright piece between its two points. A bent segment is halved
/// while the middle of a piece lies more than [`TOLERANCE`] from where
/// [`Curve::value_at`] reads it, so the line is the bend the module plays
/// and the bend's rule stays in `kudelma-core`.
pub(crate) fn curve_data(curve: &Curve, x_word: &str, y_word: &str) -> CurveData {
    let points = curve.points();
    let mut line = Vec::with_capacity(points.len() * 2);
    for (i, point) in points.iter().enumerate() {
        line.push([point.x, point.y]);
        let Some(next) = points.get(i + 1) else {
            break;
        };
        let (from, to) = ([point.x, point.y], [next.x, next.y]);
        if curve.is_smooth(i) || curve.is_smooth(i + 1) {
            split_smooth(curve, from, to, &mut line);
        } else if point.bend != 0.0 && curve.bends_at(i) {
            split(curve, from, to, MOST_SPLITS, &mut line);
        }
    }
    let bends = points.iter().map(|p| p.bend).collect();
    let kinds = (0..points.len())
        .map(|point| {
            if curve.is_smooth(point) {
                PointKind::Smooth
            } else {
                PointKind::Corner
            }
        })
        .collect();
    let points: Vec<[f32; 2]> = points.iter().map(|p| [p.x, p.y]).collect();
    CurveData {
        bends,
        kinds,
        pinned: false,
        words: curve_words(x_word, y_word, &points),
        points,
        line,
        flags: Vec::new(),
    }
}

/// Pushes the places strictly between `from` and `to` that draw a segment
/// with a smooth end. It can bend one way and then the other, so that its
/// middle lies on the straight line and [`split`] alone would see no bend.
/// So it starts from quarters: in a quarter of such a cubic, a turn that the
/// middle hides stays within [`TOLERANCE`].
fn split_smooth(curve: &Curve, from: [f32; 2], to: [f32; 2], line: &mut Vec<[f32; 2]>) {
    if from[1] == to[1] {
        return;
    }
    let mut left = from;
    for quarter in [0.25, 0.5, 0.75] {
        let x = from[0] + (to[0] - from[0]) * quarter;
        if x <= left[0] || x >= to[0] {
            continue;
        }
        let place = [x, curve.value_at(x)];
        split(curve, left, place, MOST_SPLITS - 2, line);
        line.push(place);
        left = place;
    }
    split(curve, left, to, MOST_SPLITS - 2, line);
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

/// What a screen reader says of point `index` of `count`, at `at`, in the
/// curve's axis words: "point 3 of 7, time 0.25, level 0.80". The larger
/// view's readout says the same.
pub(crate) fn point_words(index: usize, count: usize, x_word: &str, y_word: &str, at: [f32; 2]) -> String {
    let [x, y] = at;
    format!("point {} of {count}, {x_word} {x:.2}, {y_word} {y:.2}", index + 1)
}

/// What a screen reader and the hover text say of a curve of `points`, in
/// its axis words with two decimals: a summary, "7 points, time 0.00 to
/// 1.00, level 0.00 to 0.80, highest at time 0.25", then each point,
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
         highest at {x_word} {high_x:.2}"
    );
    if count <= LISTED {
        let listed: Vec<String> = (points.iter().enumerate())
            .map(|(i, &at)| point_words(i, count, x_word, y_word, at))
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
    /// from now: `newest`, an edit the engine does not have yet, which the
    /// curve shows at once, or the slot's own curve.
    pub(super) fn of(module: u32, node: &Node, widget: &Widget, newest: Option<&Arc<Curve>>) -> Self {
        Self {
            module,
            curve: newest.cloned().or_else(|| slot_curve(node, widget)),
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
