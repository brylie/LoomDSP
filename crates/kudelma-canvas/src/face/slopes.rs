//! The slopes face (module-faces.md, The slopes face): a line for each
//! choice of a list, from low frequencies to high, the chosen one bright and
//! the rest faint and dashed behind it. The app gives the chosen line as the
//! face's one curve. It is a still picture, built on change.

use super::taps::Side;
use super::{FaceLayout, FaceValue, Picture};
use crate::trace::Segment;
use kudelma_style::{DARK, SignalRole, Style};
use kudelma_ui_core::Point;

/// The height of a line of the face's words.
const TEXT: f32 = crate::tile_text::LABEL_SIZE * super::LINE_HEIGHT;

/// The row under the plot for the axis's words, with a gap over it, so the
/// steepest line never runs into them.
pub const LABEL_BAND: f32 = DARK.faces.handle.apart + TEXT;

/// What a slopes face draws beyond its curve.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct SlopesPicture {
    /// The lines not chosen, on the curve's axes.
    pub others: Vec<Vec<[f32; 2]>>,
    /// The axis's two ends, low then high, written under them.
    pub ends: [String; 2],
    /// What the chosen line sounds like, written between them.
    pub words: String,
    /// The line of the choice the module plays now, on the same axes, while
    /// a modulation has moved it off the chosen one; empty for none.
    pub live: Vec<[f32; 2]>,
}

/// The still picture: the lines not chosen, faint and dashed, then the
/// chosen one, then the one a modulation plays now, solid in the assignment
/// colour. The words are the tile's labels ([`labels`]).
pub(crate) fn build(
    layout: &FaceLayout,
    value: &FaceValue,
    picture: &SlopesPicture,
    style: &Style,
    out: &mut Picture<'_>,
) {
    let min_px = style.canvas.trace.min_px;
    let place = |line: &[[f32; 2]]| -> Vec<Point> { line.iter().map(|&[x, y]| layout.at(x, y)).collect() };
    let (faint, thin) = (
        style.trace_faint(SignalRole::Audio),
        style.canvas.controls.live_shape_line,
    );
    for line in &picture.others {
        out.lines.extend(
            crate::controls::live_dashes(&place(line), style)
                .into_iter()
                .map(|(from, to)| Segment::with_width(from, to, faint, layout.area, thin, min_px)),
        );
    }
    let (bright, width) = (style.signal(SignalRole::Audio), style.faces.curve.width);
    for curve in &value.curves {
        for pair in place(&curve.points).windows(2) {
            out.lines.push(Segment::with_width(
                pair[0],
                pair[1],
                bright,
                layout.area,
                width,
                min_px,
            ));
        }
    }
    let playing = style.roles.assignment;
    for pair in place(&picture.live).windows(2) {
        out.lines.push(Segment::with_width(
            pair[0],
            pair[1],
            playing,
            layout.area,
            width,
            min_px,
        ));
    }
}

/// The words under the plot, each with its anchor in world units and its
/// side: the axis's ends under its corners, and what the chosen line sounds
/// like between them, left out where it has no room.
pub fn labels<'a>(layout: &FaceLayout, picture: &'a SlopesPicture) -> Vec<(&'a str, Point, Side)> {
    let plot = layout.plot;
    let y = plot.y + plot.height + LABEL_BAND - TEXT * 0.5;
    let width = |text: &str| crate::scene::text_width(text, crate::tile_text::LABEL_SIZE);
    let [low, high] = [picture.ends[0].as_str(), picture.ends[1].as_str()];
    let (left, right) = (plot.x, plot.x + plot.width);
    let mut labels = vec![
        (low, Point::new(left, y), Side::Start),
        (high, Point::new(right, y), Side::End),
    ];
    let words = picture.words.as_str();
    let (middle, half) = (plot.center_x(), width(words) * 0.5 + DARK.faces.taps.label_room);
    if !words.is_empty() && middle - half >= left + width(low) && middle + half <= right - width(high) {
        labels.push((words, Point::new(middle, y), Side::Centre));
    }
    labels
}

#[cfg(test)]
mod tests;
