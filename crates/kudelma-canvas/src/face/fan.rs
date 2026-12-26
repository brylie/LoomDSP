//! A voice fan: a dot for each voice at the offset its module adds to it, on
//! a straight axis over the amount's range (module-faces.md, The voice fan).
//! The app works the places out from the module's own function.

use super::number_line::{End, head};
use super::{FaceLayout, FaceValue, HANDLE_SIZE, Picture, taps::Side};
use kudelma_style::{DARK, Style};
use kudelma_ui::paint::Shape;
use kudelma_ui_core::{Color, Point, Rect, Size};

/// The axis's height in the plot, from its bottom. Layout: the handle stands
/// over it and the numbers under it.
pub const LEVEL: f32 = DARK.faces.fan.level;

/// What a voice fan draws: places along the axis, from 0 at its left end to 1
/// at its right, each already held inside it.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct FanPicture {
    /// How far the axis goes to each side of 0, in the amount's own unit.
    pub side: f32,
    /// The place of 0.
    pub zero: f32,
    /// The two ends of the fan: every place that a voice can have.
    pub reach: [f32; 2],
    /// The place of the amount.
    pub amount: f32,
    /// The end that the amount is past, if it is.
    pub past: Option<End>,
    /// How far each voice wanders, as the two ends of a line. Empty where the
    /// voices keep their places.
    pub wander: Vec<[f32; 2]>,
    /// Each voice's dot, first to last.
    pub dots: Vec<f32>,
    /// Where the amount is as the module plays now, as one point, while an
    /// assignment moves it: its place, then -1 or 1 where it is past that end
    /// of the axis, or 0. Empty draws none.
    pub live: Vec<[f32; 2]>,
    /// The words under the picture: "4 voices, +0.0003".
    pub readout: String,
    /// The words at the right of that row: how far the axis goes to each
    /// side, "±0.0005".
    pub span: String,
}

/// An upright or a level bar with its centre at `at`.
fn bar(at: Point, [width, height]: [f32; 2], colour: Color) -> Shape {
    Shape::new(
        Rect::new(
            Point::new(at.x - width * 0.5, at.y - height * 0.5),
            Size::new(width, height),
        ),
        0.0,
        colour,
        Color::TRANSPARENT,
        0.0,
    )
}

/// A level bar over the axis from place `from` to place `to`, `width` high.
fn along(layout: &FaceLayout, [from, to]: [f32; 2], width: f32, colour: Color) -> Shape {
    let (left, right) = (layout.at(from.min(to), LEVEL), layout.at(from.max(to), LEVEL));
    let middle = Point::new((left.x + right.x) * 0.5, left.y);
    bar(middle, [right.x - left.x, width], colour)
}

/// The bands of `wander` with those that meet joined, first to last, so no
/// place is painted twice.
fn joined(wander: &[[f32; 2]]) -> Vec<[f32; 2]> {
    let mut bands: Vec<[f32; 2]> = wander.iter().map(|&[a, b]| [a.min(b), a.max(b)]).collect();
    bands.sort_by(|a, b| a[0].total_cmp(&b[0]));
    let mut joined: Vec<[f32; 2]> = Vec::new();
    for [from, to] in bands {
        match joined.last_mut() {
            Some(last) if from <= last[1] => last[1] = last[1].max(to),
            _ => joined.push([from, to]),
        }
    }
    joined
}

/// The still picture, bottom to top: the axis, the wander's bands, the mark at
/// 0, the fan, the tick at the amount, the dots, and the live line; and at the
/// Full step the handle.
pub(crate) fn build(
    layout: &FaceLayout,
    value: &FaceValue,
    picture: &FanPicture,
    full: bool,
    style: &Style,
    pictures: &mut Picture<'_>,
) {
    let fan = &style.faces.fan;
    let colour = style.roles.modulation;
    let shapes = &mut pictures.shapes;
    shapes.push(along(
        layout,
        [0.0, 1.0],
        style.faces.line.axis_width,
        style.faces.line.axis,
    ));
    let faint = style.trace_faint(kudelma_style::SignalRole::Modulation);
    shapes.extend(
        joined(&picture.wander)
            .into_iter()
            .map(|band| along(layout, band, fan.band, faint)),
    );
    shapes.push(bar(
        layout.at(picture.zero, LEVEL),
        [fan.line, fan.zero],
        style.surfaces.text_dim,
    ));
    shapes.push(along(layout, picture.reach, fan.line, colour));
    shapes.push(bar(layout.at(picture.amount, LEVEL), [fan.line, fan.tick], colour));
    for &dot in &picture.dots {
        let at = layout.at(dot, LEVEL);
        shapes.push(Shape::new(
            Rect::new(
                Point::new(at.x - fan.dot * 0.5, at.y - fan.dot * 0.5),
                Size::new(fan.dot, fan.dot),
            ),
            fan.dot * 0.5,
            colour,
            style.surfaces.face_well,
            fan.edge,
        ));
    }
    if let Some(end) = picture.past {
        shapes.extend(past(layout, picture.amount, end, style));
    }
    if let Some(&[at, past]) = picture.live.first() {
        super::notes::live_line(layout, at, style, pictures);
        if past != 0.0 {
            // On the axis, on the line's inner side, where the well has room.
            let at = layout.at(at, LEVEL);
            let clear = DARK.faces.handle.gap + DARK.faces.line.arrow_width;
            let tip = Point::new(at.x - past * clear, at.y);
            head(tip, past, style.roles.assignment, pictures.over);
        }
    }
    if full {
        pictures.over.extend(super::handle_marks(layout, value, style));
    }
}

/// The arrow that says the amount is past the end `end`: beside the handle, on
/// its inner side, where the well has room.
fn past(layout: &FaceLayout, amount: f32, end: End, style: &Style) -> Vec<Shape> {
    let direction = match end {
        End::Low => -1.0,
        End::High => 1.0,
    };
    let at = layout.at(amount, LEVEL);
    let clear = HANDLE_SIZE * 0.5 + DARK.faces.handle.gap + DARK.faces.line.arrow_width;
    let tip = Point::new(at.x - direction * clear, at.y - DARK.faces.handle.lift);
    let mut shapes = Vec::new();
    head(tip, direction, style.roles.modulation, &mut shapes);
    shapes
}

/// Which voices' numbers show, each from 0 with its place across: every one
/// with room beside the numbers already placed, so of two dots that stand
/// close the lower voice keeps its number.
fn numbers(layout: &FaceLayout, picture: &FanPicture) -> Vec<(usize, f32)> {
    let size = crate::tile_text::LABEL_SIZE;
    let half = |voice: usize| crate::scene::text_width(&(voice + 1).to_string(), size) * 0.5;
    let mut placed: Vec<(usize, f32)> = Vec::new();
    for (voice, &dot) in picture.dots.iter().enumerate() {
        let x = layout.at(dot, LEVEL).x;
        let clear = |&(other, at): &(usize, f32)| {
            let apart = (half(voice) + half(other) + DARK.faces.fan.line).max(DARK.faces.fan.apart);
            (at - x).abs() >= apart
        };
        if placed.iter().all(clear) {
            placed.push((voice, x));
        }
    }
    placed
}

/// The picture's words, each with its anchor and its side: the numbers under
/// the dots, and the readout in its own row.
pub(crate) fn labels(layout: &FaceLayout, picture: &FanPicture) -> Vec<(String, Point, Side)> {
    let size = crate::tile_text::LABEL_SIZE;
    let fan = &DARK.faces.fan;
    let row = layout.at(0.0, LEVEL).y + fan.tick * 0.5 + size * 0.6;
    let mut words: Vec<(String, Point, Side)> = numbers(layout, picture)
        .into_iter()
        .map(|(voice, x)| ((voice + 1).to_string(), Point::new(x, row), Side::Centre))
        .collect();
    if let Some(readout) = layout.readouts {
        let y = readout.center_y();
        words.push((picture.readout.clone(), Point::new(readout.x, y), Side::Start));
        words.push((
            picture.span.clone(),
            Point::new(readout.x + readout.width, y),
            Side::End,
        ));
    }
    words
}

#[cfg(test)]
mod tests;
