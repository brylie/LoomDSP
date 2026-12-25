//! The phase axis of a response curve: a line at 0, half a cycle, and one
//! cycle, each with its label (`docs/design/module-faces.md`, The phase
//! axis).

use super::taps::Side;
use super::*;

/// The axis's marks: each label, and its height from 0 at the bottom to 1 at
/// the top. The phase falls, so 0 is the top.
const MARKS: [(&str, f32); 3] = [("0", 1.0), ("½ cycle", 0.5), ("1 cycle", 0.0)];

/// The height of a label's letters as a share of its text size: a capital's,
/// in the app's font.
const LETTERS: f32 = 0.73;

/// The line at each mark, drawn as the octave grid is.
pub(crate) fn lines(layout: &FaceLayout, style: &Style) -> Vec<Shape> {
    let width = style.faces.grid_width;
    MARKS
        .iter()
        .map(|&(_, y)| {
            let at = layout.at(0.0, y);
            Shape::new(
                Rect::new(
                    Point::new(at.x, at.y - width * 0.5),
                    Size::new(layout.plot.width, width),
                ),
                0.0,
                style.faces.grid,
                Color::TRANSPARENT,
                0.0,
            )
        })
        .collect()
}

/// Each mark's label with its anchor, on the vertical middle of its text, in
/// world units, and its side. A label stands on its line at the left; where
/// the curve or a handle is in its way it goes under its line, then to the
/// right end. One with no free place inside the plot is left out, and its
/// line stays.
pub(crate) fn labels(layout: &FaceLayout, value: &FaceValue) -> Vec<(&'static str, Point, Side)> {
    let size = crate::tile_text::LABEL_SIZE;
    let height = size * LINE_HEIGHT;
    let inset = DARK.faces.line.tick;
    let plot = layout.plot;
    let (top, bottom) = (plot.y, plot.y + plot.height);
    MARKS
        .iter()
        .filter_map(|&(text, y)| {
            let line = layout.at(0.0, y).y;
            let width = crate::scene::text_width(text, size);
            [Side::Start, Side::End].into_iter().find_map(|side| {
                [line - height, line].into_iter().find_map(|upper| {
                    let left = match side {
                        Side::End => plot.x + plot.width - inset - width,
                        Side::Start | Side::Centre => plot.x + inset,
                    };
                    // The letters fill the middle of the row, so a curve in
                    // the space over or under them is not in their way.
                    let letters = Rect::new(
                        Point::new(left, upper + (height - size * LETTERS) * 0.5),
                        Size::new(width, size * LETTERS),
                    );
                    // Half a unit for the rounding of the plot's own ends.
                    let inside = upper >= top - 0.5 && upper + height <= bottom + 0.5;
                    (inside && is_free(layout, value, letters)).then(|| {
                        let x = if side == Side::End { left + width } else { left };
                        (text, Point::new(x, upper + height * 0.5), side)
                    })
                })
            })
        })
        .collect()
}

/// Whether no curve and no handle, with the dotted line above it, runs
/// through `room`.
fn is_free(layout: &FaceLayout, value: &FaceValue, room: Rect) -> bool {
    let (left, right) = (room.x, room.x + room.width);
    let (upper, lower) = (room.y, room.y + room.height);
    let reach = DARK.faces.curve.width * 0.5;
    let curve = value.curves.iter().any(|curve| {
        curve.points.windows(2).any(|pair| {
            let (a, b) = (layout.at(pair[0][0], pair[0][1]), layout.at(pair[1][0], pair[1][1]));
            if a.x > right || b.x < left {
                return false;
            }
            // Only the part of the piece over the room counts.
            let (from, to) = if b.x > a.x {
                let slope = (b.y - a.y) / (b.x - a.x);
                (
                    a.y + slope * (left.max(a.x) - a.x),
                    a.y + slope * (right.min(b.x) - a.x),
                )
            } else {
                (a.y, b.y)
            };
            from.min(to) - reach < lower && from.max(to) + reach > upper
        })
    });
    let handle = value.handles.iter().filter(|handle| handle.shown).any(|handle| {
        let at = layout.at(handle.x, handle.y);
        let half = HANDLE_SIZE * 0.5;
        at.x - half < right && at.x + half > left && at.y + half > upper
    });
    !curve && !handle
}

#[cfg(test)]
mod tests;
