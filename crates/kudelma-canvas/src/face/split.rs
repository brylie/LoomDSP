//! The split face (module-faces.md, The split face): an example tone and
//! the difference and the sum it splits into, as stems on a linear
//! frequency axis. The app places each stem from 0 at the axis start to 1 at
//! its end; the canvas draws them and finds the words that have room. It is
//! a still picture, built on change.

use super::taps::Side;
use super::{FaceLayout, FaceValue, Picture};
use crate::trace::Segment;
use kudelma_style::{DARK, FaceLine, SignalRole, Style};
use kudelma_ui::paint::Shape;
use kudelma_ui_core::{Color, Point, Rect, Size};

/// The axis is the number line's: layout.
const LINE: FaceLine = DARK.faces.line;
/// A stem's width, the taps face's: layout.
const STEM: f32 = DARK.faces.taps.stem_width;
/// The height of a line of the face's words.
const TEXT: f32 = crate::tile_text::LABEL_SIZE * super::LINE_HEIGHT;

/// The row over the plot for the tone's name.
pub const TOP_BAND: f32 = TEXT;
/// The row under the plot for the words on the spacing: a transfer face's,
/// since a handle on the axis hangs half below it here too.
pub const LABEL_BAND: f32 = super::transfer::LABEL_BAND;

/// What a split face draws, from the module's own levels.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct SplitPicture {
    /// The axis's end in Hz: it starts at 0 Hz.
    pub end: f32,
    /// The example tone's place along the axis, from 0 to 1.
    pub tone: f32,
    /// How much of the tone is left, from 0 to 1.
    pub kept: f32,
    /// The places of the difference and of the sum, past 1 for one past
    /// the axis's end: the difference is then not drawn, and the sum stands
    /// at the end with an arrow.
    pub sides: [f32; 2],
    /// How loud each of them is, from 0 to 1.
    pub level: f32,
    /// True when the difference passed 0 Hz and turned back, so it is
    /// drawn faint where it sounds.
    pub folded: bool,
    /// True when the spacing is not known, as with a cable in the
    /// modulator: the side stems are dashed.
    pub unknown: bool,
    /// The names over the tone, the difference, and the sum.
    pub names: [String; 3],
    /// What the row under the axis says; empty for nothing.
    pub under: String,
    /// The sum at the values the module plays now, while Frequency or Mix is
    /// modulated: its stem's foot and top, each in Hz and by its level.
    /// Empty draws none.
    pub live: Vec<[f32; 2]>,
}

/// The x of the tone's stem, the difference's, and the sum's.
fn stems(layout: &FaceLayout, picture: &SplitPicture) -> [f32; 3] {
    let [difference, sum] = picture.sides;
    [picture.tone, difference, sum].map(|place| layout.at(place, 0.0).x)
}

/// The arrow of a part past the axis's right end, its tip half a handle and
/// a gap inside the end at height `level`, pointing out: the number line's,
/// as a taps face's handle past its axis has.
fn past_end(layout: &FaceLayout, level: f32, colour: Color, shapes: &mut Vec<Shape>) {
    let end = layout.at(1.0, level);
    let tip = Point::new(end.x - super::HANDLE_SIZE * 0.5 - LINE.arrow_width, end.y);
    super::number_line::head(tip, 1.0, colour, shapes);
}

/// An upright rectangle round `x`, from `top` to `bottom`.
fn upright(x: f32, top: f32, bottom: f32, colour: Color) -> Shape {
    Shape::new(
        Rect::new(
            Point::new(x - STEM * 0.5, top),
            Size::new(STEM, (bottom - top).max(0.0)),
        ),
        0.0,
        colour,
        Color::TRANSPARENT,
        0.0,
    )
}

/// The still picture: the axis; the tone's stem faint at the level it goes
/// in at, and what is left of it bright; the difference and the sum; and
/// the handle over them. At the Reduced step (`full` false) no handle.
pub(crate) fn build(
    layout: &FaceLayout,
    value: &FaceValue,
    picture: &SplitPicture,
    full: bool,
    style: &Style,
    out: &mut Picture<'_>,
) {
    let plot = layout.plot;
    let axis = plot.y + plot.height;
    out.shapes.push(Shape::new(
        Rect::new(
            Point::new(plot.x, axis - LINE.axis_width * 0.5),
            Size::new(plot.width, LINE.axis_width),
        ),
        0.0,
        style.faces.line.axis,
        Color::TRANSPARENT,
        0.0,
    ));
    let (bright, faint) = (style.signal(SignalRole::Audio), style.trace_faint(SignalRole::Audio));
    let top = |level: f32| layout.at(0.0, level).y;
    let [tone, difference, sum] = stems(layout, picture);
    out.shapes.push(upright(tone, top(1.0), axis, faint));
    let mut stem = |x: f32, level: f32, colour: Color, dashed: bool| {
        if level <= 0.0 {
            return;
        }
        if !dashed {
            out.shapes.push(upright(x, top(level), axis, colour));
            return;
        }
        // Dashes from the axis up, the last one cut at the stem's top.
        let [dash, gap] = LINE.dash;
        let mut from = axis;
        while from > top(level) && dash > 0.0 {
            out.shapes.push(upright(x, (from - dash).max(top(level)), from, colour));
            from -= dash + gap;
        }
    };
    stem(tone, picture.kept, bright, false);
    let turned = if picture.folded { faint } else { bright };
    if picture.sides[0] <= 1.0 {
        stem(difference, picture.level, turned, picture.unknown);
    }
    stem(sum, picture.level, bright, picture.unknown);
    if !full {
        return;
    }
    if let &[foot, tip] = &picture.live[..] {
        // A cable's frequency is not known, so the sum stays in its place.
        let place = |hz: f32| {
            if picture.unknown {
                picture.sides[1]
            } else {
                hz / picture.end
            }
        };
        let (controls, colour) = (&style.canvas.controls, style.roles.assignment);
        let points = [foot, tip].map(|[hz, level]| layout.at(place(hz), level));
        out.lines.extend(
            crate::controls::live_dashes(&points, style)
                .into_iter()
                .map(|(from, to)| {
                    Segment::with_width(
                        from,
                        to,
                        colour,
                        layout.area,
                        controls.live_shape_line,
                        style.canvas.trace.min_px,
                    )
                }),
        );
        if place(tip[0]) > 1.0 {
            past_end(layout, tip[1], colour, out.shapes);
        }
    }
    out.over.extend(super::handle_marks(layout, value, style));
    if picture.sides[1] > 1.0 {
        past_end(layout, picture.level, style.roles.value, out.over);
    }
}

/// The words on the face, each with its anchor in world units and its side:
/// the tone's name over its stem; the difference's and the sum's beside
/// their tops, away from the tone where there is room, else on the other
/// side; and the row under the axis. A name that would cross a stem, a
/// handle, or another name is left out: the spoken line says it.
pub fn labels<'a>(layout: &FaceLayout, picture: &'a SplitPicture) -> Vec<(&'a str, Point, Side)> {
    let plot = layout.plot;
    let (left, right) = (layout.area.x, layout.area.x + layout.area.width);
    let axis = plot.y + plot.height;
    let width = |text: &str| crate::scene::text_width(text, crate::tile_text::LABEL_SIZE);
    let [tone, difference, sum] = stems(layout, picture);
    let [tone_name, difference_name, sum_name] = &picture.names;
    let half = width(tone_name) * 0.5;
    let over = tone.clamp(plot.x + half, (plot.x + plot.width - half).max(plot.x + half));
    let mut labels = vec![(tone_name.as_str(), Point::new(over, plot.y - TEXT * 0.5), Side::Centre)];
    if !picture.under.is_empty() {
        labels.push((
            picture.under.as_str(),
            Point::new(plot.center_x(), axis + LABEL_BAND - TEXT * 0.5),
            Side::Centre,
        ));
    }
    if picture.level <= 0.0 {
        return labels;
    }
    let height = layout.at(0.0, picture.level).y.min(axis - TEXT * 0.5 - LINE.axis_width);
    // Room beside a stem: a handle's half and the gap handles keep.
    let apart = DARK.faces.handle.apart;
    let room = super::HANDLE_SIZE * 0.5 + apart;
    // A name keeps the same gap from a stem, and from the arrow of a sum
    // past the end.
    let mut taken: Vec<[f32; 2]> = [tone, difference, sum].map(|x| [x - apart, x + apart]).to_vec();
    let arrow = if picture.sides[1] > 1.0 {
        LINE.arrow_width * 1.5 + LINE.arrow_head + apart
    } else {
        0.0
    };
    let sides = [(sum_name, sum, false), (difference_name, difference, true)];
    // The sum first, then the difference: at a fold it gives way.
    for (name, x, leftward) in sides {
        if leftward && picture.sides[0] > 1.0 {
            continue;
        }
        let place = [leftward, !leftward].into_iter().find_map(|to_left| {
            let from = if to_left {
                x - room - if leftward { 0.0 } else { arrow } - width(name)
            } else {
                x + room
            };
            let span = [from, from + width(name)];
            let clear = span[0] >= left && span[1] <= right && taken.iter().all(|&[a, b]| span[1] <= a || span[0] >= b);
            clear.then_some((to_left, span))
        });
        if let Some((to_left, span)) = place {
            taken.push(span);
            labels.push(if to_left {
                (name.as_str(), Point::new(span[1], height), Side::End)
            } else {
                (name.as_str(), Point::new(span[0], height), Side::Start)
            });
        }
    }
    labels
}

#[cfg(test)]
mod tests;
