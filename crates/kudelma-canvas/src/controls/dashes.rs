//! Cuts a joined line into dashes.
//!
//! The dashes are measured along the line, not across the screen, so a
//! steep part and a jump are dashed like a flat one, and a dash goes on
//! round a corner.

use kudelma_ui_core::Point;

/// The most dashes a line is cut into. A preview's line has about a thousand
/// at the most, when it jumps from bottom to top at every sample.
const MOST: f32 = 10_000.0;

/// The pieces of the dashes of the line through `points`, each a straight
/// piece from one point to another, in order along it. A dash is `on` long
/// and the space after it `off`. A dash that turns a corner is two pieces
/// that meet there. With a length that is not above 0, or more than [`MOST`]
/// dashes, there are no dashes to see, so the line comes back whole.
pub(crate) fn dashes(points: &[Point], [on, off]: [f32; 2]) -> Vec<(Point, Point)> {
    let mut pieces = Vec::new();
    let whole: f32 = points
        .windows(2)
        .map(|pair| (pair[1].x - pair[0].x).hypot(pair[1].y - pair[0].y))
        .filter(|length| length.is_finite())
        .sum();
    let cut = on > 0.0 && off > 0.0 && (on + off) * MOST >= whole;
    // Which of the two the line is in, and how much of it is left.
    let (mut drawing, mut left) = (true, if cut { on } else { f32::INFINITY });
    for pair in points.windows(2) {
        let (from, to) = (pair[0], pair[1]);
        let length = (to.x - from.x).hypot(to.y - from.y);
        if !length.is_finite() || length <= 0.0 {
            continue;
        }
        let at = |along: f32| {
            let t = along / length;
            Point::new(from.x + (to.x - from.x) * t, from.y + (to.y - from.y) * t)
        };
        let mut along = 0.0;
        while along < length {
            let end = (along + left).min(length);
            if drawing && end > along {
                pieces.push((at(along), if end < length { at(end) } else { to }));
            }
            if along + left > length {
                left = (left - (length - along)).max(0.0);
            } else {
                drawing = !drawing;
                left = if drawing { on } else { off };
            }
            // A dash or a space too short for the line's numbers to tell
            // apart moves nothing, so the other one follows at once. They
            // are not both that short (`MOST`), so the loop ends.
            along = end.max(along);
        }
    }
    pieces
}

#[cfg(test)]
mod tests;
