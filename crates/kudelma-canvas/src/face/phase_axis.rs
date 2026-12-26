//! The phase axis of a response curve: a line at 0, half a cycle, and one
//! cycle, each with its label (`docs/design/module-faces.md`, The phase
//! axis).

use super::taps::Side;
use super::*;

/// The axis's marks: each label, and its height from 0 at the bottom to 1 at
/// the top. The phase falls, so 0 is the top.
const MARKS: [(&str, f32); 3] = [("0", 1.0), ("½ cycle", 0.5), ("1 cycle", 0.0)];

/// How far a label's letters reach over the middle of its row, as a share of
/// its text size: half a capital's height, in the app's font.
const ASCENT: f32 = 0.37;

/// How far they reach under it, the tail of a y included.
const DESCENT: f32 = 0.58;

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
/// world units, and its side. A label stands over its line at the left. Where
/// the curve or a handle is in its way it goes under its line, then to the
/// right end, then as far over the curve as clears it, up to a row's height.
/// The top one, "0", has no room over its line, so it stands and moves under
/// it. One with no free place inside the plot is left out, and its line stays
/// (module-faces.md, The phase axis).
pub(crate) fn labels(layout: &FaceLayout, value: &FaceValue) -> Vec<(&'static str, Point, Side)> {
    let size = crate::tile_text::LABEL_SIZE;
    let clear = DARK.faces.phase_label_clear;
    let inset = DARK.faces.line.tick;
    let plot = layout.plot;
    let (top, bottom) = (plot.y, plot.y + plot.height);
    MARKS
        .iter()
        .filter_map(|&(text, y)| {
            let line = layout.at(0.0, y).y;
            let width = crate::scene::text_width(text, size);
            // Each end's room: from its left to its right edge.
            let room = |side: Side| match side {
                Side::End => (plot.x + plot.width - inset - width, plot.x + plot.width - inset),
                Side::Start | Side::Centre => (plot.x + inset, plot.x + inset + width),
            };
            // A label exactly clear counts, whatever the rounding.
            let slack = 1e-2;
            // The middle of a row whose letters stand clear over or under
            // what lies at `at`, a line or a curve on it.
            let half = DARK.faces.curve.width * 0.5;
            let over = |at: f32| at - half - clear - size * DESCENT;
            let under = |at: f32| at + half + clear + size * ASCENT;
            let is_free = |side: Side, middle: f32| {
                let (upper, lower) = (middle - size * ASCENT, middle + size * DESCENT);
                let (left, right) = room(side);
                let letters = Rect::new(Point::new(left, upper), Size::new(width, lower - upper));
                upper >= top && lower <= bottom && !handle_in(layout, value, letters, clear) && {
                    curve_over(layout, value, (left, right)).is_none_or(|[high, low]| {
                        low + half + clear <= upper + slack || high - half - clear >= lower - slack
                    })
                }
            };
            let sides = [Side::Start, Side::End];
            // The label's own place at its line, over it, or under it for
            // the top one, moved clear of the curve if `most` is enough.
            let line_place = if y < 1.0 { over(line) } else { under(line) };
            let own = |side: Side, most: f32| {
                let place = match curve_over(layout, value, room(side)) {
                    Some([high, _]) if y < 1.0 => over(high.min(line)),
                    Some([_, low]) => under(low.max(line)),
                    None => line_place,
                };
                ((place - line_place).abs() <= most).then_some((side, place))
            };
            let beside = sides
                .into_iter()
                .flat_map(|side| [Some((side, line_place)), own(side, clear), Some((side, under(line)))])
                .flatten();
            let moved = sides.into_iter().filter_map(|side| own(side, size * LINE_HEIGHT));
            let (side, middle) = beside.chain(moved).find(|&(side, middle)| is_free(side, middle))?;
            let (left, right) = room(side);
            let x = if side == Side::End { right } else { left };
            Some((text, Point::new(x, middle), side))
        })
        .collect()
}

/// The highest and the lowest place of the curves between `left` and `right`,
/// down the screen: only the part of each piece in there counts.
fn curve_over(layout: &FaceLayout, value: &FaceValue, (left, right): (f32, f32)) -> Option<[f32; 2]> {
    let pieces = value.curves.iter().flat_map(|curve| curve.points.windows(2));
    pieces
        .filter_map(|pair| {
            let (a, b) = (layout.at(pair[0][0], pair[0][1]), layout.at(pair[1][0], pair[1][1]));
            if a.x > right || b.x < left {
                return None;
            }
            if b.x <= a.x {
                return Some([a.y.min(b.y), a.y.max(b.y)]);
            }
            let slope = (b.y - a.y) / (b.x - a.x);
            let from = a.y + slope * (left.max(a.x) - a.x);
            let to = a.y + slope * (right.min(b.x) - a.x);
            Some([from.min(to), from.max(to)])
        })
        .reduce(|a, b| [a[0].min(b[0]), a[1].max(b[1])])
}

/// Whether a shown handle, or the dotted line through it down the whole plot,
/// comes closer than `clear` to `room`.
fn handle_in(layout: &FaceLayout, value: &FaceValue, room: Rect, clear: f32) -> bool {
    let near = |at: f32, reach: f32, from: f32, length: f32| {
        let reach = reach + clear;
        at + reach > from && at - reach < from + length
    };
    value.handles.iter().filter(|handle| handle.shown).any(|handle| {
        let at = layout.at(handle.x, handle.y);
        let dot =
            near(at.x, HANDLE_SIZE * 0.5, room.x, room.width) && near(at.y, HANDLE_SIZE * 0.5, room.y, room.height);
        dot || near(at.x, DARK.faces.cutoff_line.width * 0.5, room.x, room.width)
    })
}

#[cfg(test)]
mod tests;
