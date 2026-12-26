//! A split picture: the values a system settles on, at every setting of one
//! control. An upright line stands at the control's value, with its handle
//! at the foot (module-faces.md, The split picture).

use super::{FaceLayout, FaceValue, Picture};
use crate::trace::Segment;
use kudelma_style::{SignalRole, Style};
use kudelma_ui::paint::Shape;
use kudelma_ui_core::{Color, Point, Rect, Size};

/// The dots, and the control's value now.
#[derive(Debug, Clone, PartialEq)]
pub struct SplitsPicture {
    /// The signal colour of the output the dots are values of.
    pub signal: SignalRole,
    /// Each dot, from 0 to 1 on both axes. The module keeps them, so a
    /// picture built again copies none.
    pub dots: &'static [[f32; 2]],
    /// The upright line at the modulated value, from its foot to its top;
    /// empty while the control stands at its set value.
    pub live: Vec<[f32; 2]>,
}

/// The dots; and at the Full step the line at the set value, solid in the
/// value colour, the line at the modulated value, dashed in the assignment
/// colour, and the handle. The dots alone at the Reduced step.
pub(crate) fn build(
    layout: &FaceLayout,
    value: &FaceValue,
    picture: &SplitsPicture,
    full: bool,
    style: &Style,
    out: &mut Picture<'_>,
) {
    let splits = &style.faces.splits;
    let min_px = style.canvas.trace.min_px;
    let colour = style.face_fade(picture.signal, splits.shade);
    out.lines.extend(picture.dots.iter().map(|&[x, y]| {
        let at = layout.at(x, y);
        Segment::with_width(at, at, colour, layout.area, splits.dot, min_px)
    }));
    if !full {
        return;
    }
    for place in value.handles.iter().filter(|place| place.shown) {
        out.over.push(line(layout, *place, style.surfaces.text_dim, style));
    }
    let (colour, width) = (style.roles.assignment, style.canvas.controls.live_shape_line);
    let points: Vec<Point> = picture.live.iter().map(|&[x, y]| layout.at(x, y)).collect();
    out.lines.extend(
        crate::controls::live_dashes(&points, style)
            .into_iter()
            .map(|(from, to)| Segment::with_width(from, to, colour, layout.area, width, min_px)),
    );
}

/// The upright line at a split, the plot's height: part of the picture, since
/// it is where one part ends and the next begins. The overlay draws it again
/// in its handle's colour while the handle shows.
pub(super) fn line(layout: &FaceLayout, place: super::HandlePlace, colour: Color, style: &Style) -> Shape {
    let (plot, width) = (layout.plot, style.faces.splits.line);
    let x = layout.at(place.x, 0.0).x;
    Shape::new(
        Rect::new(Point::new(x - width * 0.5, plot.y), Size::new(width, plot.height)),
        0.0,
        colour,
        Color::TRANSPARENT,
        0.0,
    )
}

#[cfg(test)]
mod tests;
