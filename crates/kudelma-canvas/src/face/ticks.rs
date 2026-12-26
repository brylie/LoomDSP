//! The ticks under the foot of a response curve's plot, as Formant's peaks
//! (module-faces.md, The curve's points).

use super::FaceLayout;
use kudelma_style::Style;
use kudelma_ui::paint::Shape;
use kudelma_ui_core::{Color, Point, Rect, Size};

/// A tick at each place in `ticks`, hanging just under the foot of the plot,
/// as long as the number line's, in `text_dim`: a mark at 3:1 or more on
/// the well. Under the foot no centre line, grid line, or band crosses it.
/// Ticks closer than two stems of a taps face may be, merge into one bar,
/// from the first to the last: a row of hairs shimmers as it moves
/// (module-faces.md, The curve's points). `ticks` run left to right.
pub(super) fn shapes(layout: &FaceLayout, ticks: &[f32], style: &Style) -> Vec<Shape> {
    let plot = layout.plot;
    let line = &style.faces.line;
    let (length, width) = (line.tick, line.tick_width);
    let top = plot.y + plot.height + line.tick_gap;
    let mut bars: Vec<[f32; 2]> = Vec::new();
    for x in ticks.iter().map(|&place| layout.at(place, 0.0).x) {
        match bars.last_mut() {
            Some([_, last]) if x - *last < style.faces.taps.stem_gap => *last = x,
            _ => bars.push([x, x]),
        }
    }
    bars.into_iter()
        .map(|[first, last]| {
            Shape::new(
                Rect::new(
                    Point::new(first - width * 0.5, top),
                    Size::new(last - first + width, length),
                ),
                0.0,
                style.surfaces.text_dim,
                Color::TRANSPARENT,
                0.0,
            )
        })
        .collect()
}
