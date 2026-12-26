//! A face's strokes: the line style of each output, a line cut into marks
//! and spaces, and where a piece crosses the plot's floor and top
//! (module-faces.md, H2).

use kudelma_style::Style;
use kudelma_ui_core::Point;

/// The line style of output `output`'s curve, by its place in the module's
/// output list: the marks and spaces along it, empty for a solid line (H2).
/// A face draws at most four responses, so each style means one output.
pub(crate) fn line_style(output: usize, style: &Style) -> &[f32] {
    let lines = &style.faces.curve.lines;
    match output {
        1 => &lines.dash,
        2 => &lines.dot,
        3 => &lines.dash_dot,
        _ => &[],
    }
}

/// A joined line's pieces (each with whether it is drawn) cut by `pattern`,
/// marks and spaces in turn, along the line's length from its start. An
/// undrawn piece still has its length, so a pattern keeps its place.
///
/// A piece draws as a capsule, which reaches half of `width` past each end,
/// so a mark is shortened by `width` and shows at its own length. A mark no
/// longer than `width` is a dot.
pub(crate) fn cut(pieces: &[(Point, Point, bool)], pattern: &[f32], width: f32) -> Vec<(Point, Point)> {
    let period: f32 = pattern.iter().sum();
    // A pattern shorter than the line is wide shows no space.
    if pattern.is_empty() || !period.is_finite() || period < width {
        return pieces
            .iter()
            .filter(|(.., drawn)| *drawn)
            .map(|&(from, to, _)| (from, to))
            .collect();
    }
    // Where each mark's capsule starts and ends in one period.
    let mut at = 0.0;
    let marks: Vec<(f32, f32)> = pattern
        .chunks(2)
        .map(|pair| {
            let (start, end) = (at, at + pair[0]);
            at += pair.iter().sum::<f32>();
            if pair[0] > width {
                (start + width * 0.5, end - width * 0.5)
            } else {
                let middle = (start + end) * 0.5;
                (middle, middle)
            }
        })
        .collect();
    let mut out = Vec::new();
    let mut start = 0.0;
    for &(from, to, drawn) in pieces {
        let delta = to - from;
        let length = delta.x.hypot(delta.y);
        let end = start + length;
        if drawn && length > 0.0 {
            let along = |at: f32| {
                let t = (at - start) / length;
                Point::new(from.x + delta.x * t, from.y + delta.y * t)
            };
            let mut base = (start / period).floor() * period;
            while base < end {
                for &(a, b) in &marks {
                    let (a, b) = (base + a, base + b);
                    if a == b {
                        // A dot belongs to the one piece its centre is on.
                        if start <= a && a < end {
                            out.push((along(a), along(a)));
                        }
                    } else if a.max(start) < b.min(end) {
                        out.push((along(a.max(start)), along(b.min(end))));
                    }
                }
                base += period;
            }
        }
        start = end;
    }
    out
}

/// Where a piece from height `y0` to height `y1` crosses the floor and the
/// top, in order, from 0 at the piece's start to 1 at its end. An edge it
/// does not cross is at one of its ends.
pub(super) fn crossings(y0: f32, y1: f32) -> [f32; 2] {
    let at = |edge: f32| {
        if y0 == y1 {
            0.0
        } else {
            ((edge - y0) / (y1 - y0)).clamp(0.0, 1.0)
        }
    };
    let (floor, top) = (at(0.0), at(1.0));
    [floor.min(top), floor.max(top)]
}
