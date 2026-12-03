//! Cuts a joined line into dashes.
//!
//! The dashes are measured along the line, not across the screen, so a
//! steep part and a jump are dashed like a flat one, and a dash goes on
//! round a corner.

use loom_ui_core::Point;

/// The pieces of the dashes of the line through `points`, each a straight
/// piece from one point to another, in order along it. A dash is `on` long
/// and the space after it `off`. A dash that turns a corner is two pieces
/// that meet there. With a length that is not above 0 there are no dashes to
/// cut, so the line comes back whole.
pub(super) fn dashes(points: &[Point], [on, off]: [f32; 2]) -> Vec<(Point, Point)> {
    let mut pieces = Vec::new();
    // Which of the two the line is in, and how much of it is left.
    let cut = on > 0.0 && off > 0.0;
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
        let (mut along, mut still) = (0.0, false);
        while along < length {
            let end = (along + left).min(length);
            let moves = end > along;
            if drawing && moves {
                pieces.push((at(along), if end < length { at(end) } else { to }));
            }
            if along + left > length {
                left = (left - (length - along)).max(0.0);
            } else {
                drawing = !drawing;
                left = if drawing { on } else { off };
            }
            // A dash or a space too short for the line's numbers to tell
            // apart moves nothing, so the other one follows at once. Two in
            // a row would go on for ever.
            along = if still && !moves { length } else { end.max(along) };
            still = !moves;
        }
    }
    pieces
}

#[cfg(test)]
mod tests;
