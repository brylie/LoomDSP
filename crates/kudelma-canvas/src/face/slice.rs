//! A slice face: the last of the sound, a bracket round the slice a module
//! caught, and a white playhead where it reads it (module-faces.md, The
//! slice form). All of it moves while sound plays, so the overlay draws it
//! and a tile is built again only when a parameter changes.

use super::{FaceLayout, FaceValue, HANDLE_SIZE, HandlePlace, number_line};
use kudelma_style::{SignalRole, Style};
use kudelma_ui::paint::Shape;
use kudelma_ui_core::{Color, Point, Rect, Size};

/// Where the slice starts across the plot: the sound before it takes the
/// first quarter. What the picture means, so a behaviour constant, not a
/// token.
pub const START: f32 = 0.25;

/// How many steps the playhead's trail fades in.
const TRAIL_STEPS: usize = 4;

/// Where `share` of the axis after the slice's start falls across the plot,
/// not clamped: past 1 while the axis is held and the slice is longer.
pub fn place(share: f32) -> f32 {
    START + (1.0 - START) * share
}

/// What the module does with the sound, for the bracket and the words.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum SliceStage {
    /// The sound passes: the bracket is grey and empty.
    #[default]
    Listening,
    /// The first pass, while the slice fills.
    Catching,
    /// The slice goes round: the bracket is white and the slice bright.
    Repeating,
}

impl SliceStage {
    /// Its word on the face and in the spoken line.
    pub const fn word(self) -> &'static str {
        match self {
            Self::Listening => "Listening",
            Self::Catching => "Catching",
            Self::Repeating => "Repeating",
        }
    }
}

/// What a slice face shows live.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct SliceLive {
    /// What the module does with the sound.
    pub stage: SliceStage,
    /// The lowest and highest sample of each column, from -1 to 1, in time
    /// order.
    pub columns: Vec<[f32; 2]>,
    /// How many of the columns are before the slice's start.
    pub before: usize,
    /// How wide a column is, as a share of the axis after the start.
    pub step: f32,
    /// Where the slice ends, as a share of the axis after the start. It
    /// passes 1 while the axis is held and the slice is longer.
    pub end: f32,
    /// Where the module reads the slice, as a share of the same axis; none
    /// while it listens and with reduced motion.
    pub head: Option<f32>,
    /// True while the head goes from the slice's end to its start.
    pub backward: bool,
    /// How fast it reads, from 1 down to 0 at a halt: how strong the
    /// playhead's trail is.
    pub speed: f32,
}

/// The live marks: the columns, the bracket, the playhead with its trail,
/// and over them the handle, at the Full step.
pub(crate) fn marks(layout: &FaceLayout, value: &FaceValue, live: &SliceLive, full: bool, style: &Style) -> Vec<Shape> {
    let mut shapes = columns(layout, live, style);
    if let Some(head) = live.head.filter(|head| (0.0..=1.0).contains(head)) {
        shapes.extend(playhead(layout, live, head, style));
    }
    let past = value.handles.iter().find(|place| full && place.shown && place.x > 1.0);
    let tip = past.map(|place| arrow_tip(layout, *place, style));
    shapes.extend(bracket(layout, live, tip, style));
    if !full {
        return shapes;
    }
    // The marks of a handle that is not shown are none.
    for index in 0..value.handles.len() {
        shapes.extend(super::handle::marks(layout, value, index, style));
    }
    // Past the held axis's end the handle waits at it, with the taps face's
    // arrow, which says the slice goes on.
    if let Some(tip) = tip {
        number_line::head(tip, 1.0, style.roles.value, &mut shapes);
    }
    shapes
}

/// Where the arrow of a handle past the axis's end points: just before it,
/// as on a taps face.
fn arrow_tip(layout: &FaceLayout, place: HandlePlace, style: &Style) -> Point {
    let centre = layout.handle_centre(place);
    Point::new(centre.x - HANDLE_SIZE * 0.5 - style.faces.line.arrow_width, centre.y)
}

/// A rectangle with no edge and square corners.
fn block(x: f32, y: f32, width: f32, height: f32, colour: Color) -> Shape {
    Shape::new(
        Rect::new(Point::new(x, y), Size::new(width, height)),
        0.0,
        colour,
        Color::TRANSPARENT,
        0.0,
    )
}

/// The sound as columns round the plot's middle. The slice is bright while
/// it goes round, and all other sound is faint. A silent column draws
/// nothing, and one outside the plot is left out.
fn columns(layout: &FaceLayout, live: &SliceLive, style: &Style) -> Vec<Shape> {
    let plot = layout.plot;
    let slice = &style.faces.slice;
    let bright = style.signal(SignalRole::Audio);
    let faint = bright.faded(style.faces.trace.faint_audio);
    let across = (1.0 - START) * plot.width;
    let step = live.step * across;
    let width = step * (1.0 - slice.gap);
    let half = (plot.height * 0.5 - slice.clear).max(0.0);
    let (middle, start) = (plot.y + plot.height * 0.5, plot.x + START * plot.width);
    live.columns
        .iter()
        .enumerate()
        .filter(|(_, column)| **column != [0.0; 2])
        .filter_map(|(index, &[low, high])| {
            let at = index as f32 - live.before as f32;
            let x = start + at * step;
            if x < plot.x - 0.5 || x + width > plot.x + plot.width + 0.5 {
                return None;
            }
            let inside = at >= 0.0 && (at + 0.5) * live.step <= live.end;
            let lit = inside && live.stage == SliceStage::Repeating;
            // A quiet column keeps a mark as high as it is wide.
            let height = ((high - low) * half).max(width);
            let centre = middle - (low + high) * 0.5 * half;
            let colour = if lit { bright } else { faint };
            Some(block(x, centre - height * 0.5, width, height, colour))
        })
        .collect()
}

/// The box round the slice: a line along the top and one along the floor,
/// each with a short arm at its ends. White while the slice goes round, and
/// grey before. Past the plot's end it has no arm there: it goes on. With
/// an arrow at `tip` the floor's line stops short of it.
fn bracket(layout: &FaceLayout, live: &SliceLive, tip: Option<Point>, style: &Style) -> Vec<Shape> {
    let plot = layout.plot;
    let slice = &style.faces.slice;
    let colour = if live.stage == SliceStage::Repeating {
        style.faces.now
    } else {
        style.surfaces.text_dim
    };
    let from = layout.at(START, 0.0);
    let to = layout.at(place(live.end), 0.0).x;
    let (line, arm) = (slice.line, slice.arm.min(plot.height * 0.5));
    let left = from.x - line * 0.5;
    let width = to - from.x + line;
    let (top, floor) = (plot.y - line * 0.5, from.y - line * 0.5);
    let room = tip.map_or(width, |tip| {
        let arrow = style.faces.line.arrow_head + style.faces.line.arrow_width * 0.5;
        (tip.x - arrow - slice.past_gap - left).max(0.0)
    });
    let mut shapes = vec![
        block(left, top, width, line, colour),
        block(left, floor, width.min(room), line, colour),
        block(left, top, line, arm, colour),
        block(left, floor + line - arm, line, arm, colour),
    ];
    if live.end <= 1.0 {
        let right = to - line * 0.5;
        shapes.push(block(right, top, line, arm, colour));
        if width <= room {
            shapes.push(block(right, floor + line - arm, line, arm, colour));
        }
    }
    shapes
}

/// The playhead at `head`, and the trail behind it, which fades away from
/// it and as the sound slows. The trail stays inside the slice.
fn playhead(layout: &FaceLayout, live: &SliceLive, head: f32, style: &Style) -> Vec<Shape> {
    let plot = layout.plot;
    let slice = &style.faces.slice;
    let at = |share: f32| layout.at(place(share), 0.0).x;
    let x = at(head);
    let (top, height) = (plot.y + slice.arm, (plot.height - 2.0 * slice.arm).max(0.0));
    let room = if live.backward { at(live.end) - x } else { x - at(0.0) };
    let length = slice.trail.min(room.max(0.0));
    let piece = length / TRAIL_STEPS as f32;
    let strength = slice.trail_alpha * live.speed.clamp(0.0, 1.0);
    let mut shapes = Vec::with_capacity(TRAIL_STEPS + 1);
    if piece > 0.0 && strength > 0.0 {
        for step in 0..TRAIL_STEPS {
            let away = step as f32 * piece;
            let left = if live.backward { x + away } else { x - away - piece };
            let share = 1.0 - step as f32 / TRAIL_STEPS as f32;
            let colour = style.faces.now.faded(strength * share);
            shapes.push(block(left, top, piece, height, colour));
        }
    }
    let line = slice.playhead;
    shapes.push(block(x - line * 0.5, top, line, height, style.faces.now));
    shapes
}

#[cfg(test)]
mod tests;
