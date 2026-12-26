//! Where the words of a curve's markers stand (panel-widgets.md, Curve,
//! Markers): beside a flag, over it, or under it, where nothing else is.

use super::{CurveData, CurveLayout, FlagPlace};
use crate::scene::text_width;
use crate::tile_text::{GAP, LABEL_SIZE};
use kudelma_style::Style;
use kudelma_ui_core::{Point, Rect, Size};

/// Where the word of each of `places`' flags stands, in the same order: the
/// first place that is inside the curve's box and clear of the line, the
/// points, every flag, and the words before it. In order: beside the flag on
/// its own side, beside its stem on the other side, then over the flag and
/// under it: lined up with its stem, on its middle, or lined up with its far
/// side. `None` where no place is clear: the flag then stands alone, and the
/// hover text and a screen reader say the word.
pub fn label_places(data: &CurveData, layout: &CurveLayout, places: &[FlagPlace], style: &Style) -> Vec<Option<Rect>> {
    let controls = &style.canvas.controls;
    let plot = layout.plot();
    let high = LABEL_SIZE * style.type_scale.line_height;
    // A line's middle is this far from a word at least, and a point's edge.
    let reach = controls.curve_line * 0.5;
    let point = controls.curve_point * 0.5 + style.faces.handle.gap;
    let line: Vec<Point> = data.line.iter().map(|&at| layout.to_world(at)).collect();
    let marks: Vec<Rect> = data
        .points
        .iter()
        .filter(|_| layout.shows_points(data, style))
        .map(|&at| Rect::new(layout.to_world(at), Size::new(0.0, 0.0)).expand(point))
        .chain(places.iter().flat_map(|place| [place.flag, place.stem]))
        .collect();
    let mut words: Vec<Option<Rect>> = Vec::with_capacity(places.len());
    for place in places {
        let size = Size::new(text_width(&data.flags[place.index].label, LABEL_SIZE), high);
        let (flag, stem) = (place.flag, place.stem);
        let beside = flag.center_y() - high * 0.5;
        let left_of = |x: f32| Point::new(x - GAP - size.width, beside);
        let right_of = |x: f32| Point::new(x + GAP, beside);
        let sides = if place.left {
            [left_of(flag.x), right_of(stem.x + stem.width)]
        } else {
            [right_of(flag.x + flag.width), left_of(stem.x)]
        };
        // Over and under, it is moved in where the box ends. The side at the
        // stem comes first: the live position rests on a curve's last point,
        // and the word then ends beside its line.
        let most = (plot.x + plot.width - size.width).max(plot.x);
        let middle = flag.center_x() - size.width * 0.5;
        let (from, to) = (flag.x, flag.x + flag.width - size.width);
        let (stem_side, far_side) = if place.left { (to, from) } else { (from, to) };
        let stacked = [stem_side, middle, far_side]
            .into_iter()
            .flat_map(|x| [flag.y - high, flag.y + flag.height].map(|y| Point::new(x.clamp(plot.x, most), y)));
        let clear = |word: &Rect| {
            let inside = word.x >= plot.x
                && word.y >= plot.y
                && word.x + word.width <= plot.x + plot.width
                && word.y + word.height <= plot.y + plot.height;
            inside
                && !marks.iter().any(|mark| mark.intersects(*word))
                && !words.iter().flatten().any(|other| other.intersects(*word))
                && !line
                    .windows(2)
                    .any(|piece| crosses(piece[0], piece[1], word.expand(reach)))
        };
        let found = sides
            .into_iter()
            .chain(stacked)
            .map(|at| Rect::new(at, size))
            .find(clear);
        words.push(found);
    }
    words
}

/// True if the straight piece from `from` to `to` meets `area`: the part of it
/// between the area's sides, axis by axis, is not empty.
fn crosses(from: Point, to: Point, area: Rect) -> bool {
    let mut span = (0.0_f32, 1.0_f32);
    for (start, end, low, long) in [(from.x, to.x, area.x, area.width), (from.y, to.y, area.y, area.height)] {
        let along = end - start;
        if along == 0.0 {
            if start < low || start > low + long {
                return false;
            }
            continue;
        }
        let (a, b) = ((low - start) / along, (low + long - start) / along);
        span = (span.0.max(a.min(b)), span.1.min(a.max(b)));
    }
    span.0 <= span.1
}

#[cfg(test)]
mod tests;
