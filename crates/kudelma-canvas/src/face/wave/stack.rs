//! A table's waves on a waveform face, one behind another: the first in
//! front, at the bottom right, each next one left of it and higher, and the
//! wave Position sets bright among them. A rail at the left holds the handle, level with
//! that wave (module-faces.md, A table's waves).

use super::super::{FaceLayout, HandlePlace, Picture};
use crate::trace::Segment;
use kudelma_style::{DARK, SignalRole, Style};
use kudelma_ui::paint::Shape;
use kudelma_ui_core::{Color, Point, Rect, Size};

/// A table's waves and its words. The wave that plays is the face's one
/// curve.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct StackPicture {
    /// The faint waves, first to last, each as points on the plot, as
    /// [`point`] places them.
    pub waves: Vec<Vec<[f32; 2]>>,
    /// The table's name, at the right of the row under the picture.
    pub name: String,
    /// Which wave plays, at the left of the row under the picture.
    pub words: String,
}

/// The height of the middle of the wave at `place` in the table, from 0 for
/// its first wave to 1 for its last: 1 is the plot's top.
fn middle(place: f32) -> f32 {
    let height = DARK.faces.stack.height;
    height + place.clamp(0.0, 1.0) * (1.0 - 2.0 * height)
}

/// Where the point `x` across a cycle, from 0 to 1, at `level`, from -1 to
/// 1, stands on the plot, for the wave at `place` in the table.
pub fn point(place: f32, x: f32, level: f32) -> [f32; 2] {
    let stack = &DARK.faces.stack;
    let across = (1.0 - place.clamp(0.0, 1.0)) * (1.0 - stack.left - stack.wave);
    [
        stack.left + across + x * stack.wave,
        middle(place) + level * stack.height,
    ]
}

/// Where the handle stands for the wave at `place` in the table: on the
/// rail, level with the wave's middle. It rises with the place, as
/// every handle does for more.
pub fn handle(place: f32) -> HandlePlace {
    HandlePlace {
        x: 0.0,
        y: middle(place),
        shown: true,
        lifted: None,
    }
}

/// The words under the waves, each with the point its text stands at: which
/// wave plays, at the row's left, and the table's name, at its
/// right. Under the waves, no wave crosses a word. Empty when the face has no
/// row of words.
pub(crate) fn words_at(layout: &FaceLayout) -> Option<[Point; 2]> {
    let row = layout.readouts?;
    let y = row.center_y();
    Some([Point::new(row.x, y), Point::new(row.x + row.width, y)])
}

/// The faint waves, back to front, and at the Full step the rail that the
/// handle moves on.
pub(super) fn build(
    layout: &FaceLayout,
    picture: &StackPicture,
    signal: SignalRole,
    full: bool,
    style: &Style,
    pictures: &mut Picture<'_>,
) {
    let stack = &style.faces.stack;
    if full {
        let plot = layout.plot;
        let x = layout.handle_centre(handle(0.0)).x;
        pictures.shapes.push(Shape::new(
            Rect::new(
                Point::new(x - stack.rail * 0.5, plot.y),
                Size::new(stack.rail, plot.height),
            ),
            stack.rail * 0.5,
            style.surfaces.slot,
            Color::TRANSPARENT,
            0.0,
        ));
    }
    let colour = style.face_fade(signal, stack.faint);
    let min_px = style.canvas.trace.min_px;
    for wave in picture.waves.iter().rev() {
        for run in super::inside_runs(wave) {
            let points: Vec<Point> = run.iter().map(|&[x, y]| layout.at(x, y)).collect();
            pictures.lines.extend(
                points
                    .windows(2)
                    .map(|pair| Segment::with_width(pair[0], pair[1], colour, layout.area, stack.faint_width, min_px)),
            );
        }
    }
}

#[cfg(test)]
mod tests;
