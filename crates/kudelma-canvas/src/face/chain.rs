//! The chain form of the State space face: learned notes on a line, the
//! moves between them as arcs, and the note now (module-faces.md, The chain
//! form). Markov draws it. The app turns the module's read-out into a
//! [`ChainPicture`]; this file only places and draws it.

use super::FaceLayout;
use kudelma_style::{SignalRole, Style};
use kudelma_ui::paint::Shape;
use kudelma_ui_core::{Color, Point, Rect, Size};

/// How many empty slots the line shows while nothing is learned: the room
/// there is (module-faces.md, The chain form, Empty).
pub const EMPTY_SLOTS: usize = 16;

/// Pieces in one arc: enough to look round at the largest face.
const ARC_PIECES: usize = 24;

/// Pieces in the dashed ring round the note just heard.
const RING_PIECES: usize = 16;

/// What a chain face draws, from the module's read-out.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ChainPicture {
    /// The learned notes, lowest pitch first, each spaced evenly along the
    /// line.
    pub dots: Vec<ChainDot>,
    /// The moves between notes, by the notes' places in `dots`.
    pub arcs: Vec<ChainArc>,
    /// The note now's name, written under the line below its dot.
    pub now_name: Option<String>,
    /// The chip at the top left while Learn is on: "Learning".
    pub chip: Option<String>,
    /// The words at the top right: "Take 2", or "16 of 16".
    pub corner: Option<String>,
    /// The two lines of text an empty face shows instead of notes.
    pub empty: Option<[String; 2]>,
}

/// One learned note on the line.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct ChainDot {
    /// True for the note playing now: a filled dot.
    pub now: bool,
    /// True for the note just heard while learning: a dashed ring.
    pub heard: bool,
}

/// One move: from a note to a note, as places in [`ChainPicture::dots`].
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct ChainArc {
    pub from: usize,
    pub to: usize,
    /// Its share of the moves out of `from`, from 0 to 1: the arc's width.
    pub share: f32,
    /// True for a move out of the note now: drawn bright.
    pub bright: bool,
}

/// Where the line runs: across the plot's middle, inside its ends by a
/// note dot's room, so the end dots and their rings stay inside the well.
fn line(layout: &FaceLayout, style: &Style) -> (f32, f32, f32) {
    let plot = layout.plot;
    let room = style.faces.chain.dot_now + style.faces.chain.heard_gap + style.faces.chain.arc_max;
    let left = plot.x + room;
    let right = (plot.x + plot.width - room).max(left);
    (left, right, plot.y + plot.height * 0.5)
}

/// The centre of dot `index` of `count`, spaced evenly; one dot sits in the
/// middle.
pub fn dot_centre(layout: &FaceLayout, style: &Style, index: usize, count: usize) -> Point {
    let (left, right, y) = line(layout, style);
    let x = if count <= 1 {
        (left + right) * 0.5
    } else {
        left + (right - left) * index as f32 / (count - 1) as f32
    };
    Point::new(x, y)
}

/// A straight piece of an arc, `width` wide with round ends.
pub(super) fn segment(from: Point, to: Point, width: f32, colour: Color) -> Shape {
    let delta = to - from;
    let length = delta.x.hypot(delta.y) + width;
    let centre = Point::new((from.x + to.x) * 0.5, (from.y + to.y) * 0.5);
    Shape::new(
        Rect::new(
            Point::new(centre.x - length * 0.5, centre.y - width * 0.5),
            Size::new(length, width),
        ),
        width * 0.5,
        colour,
        Color::TRANSPARENT,
        0.0,
    )
    .turned(delta.y.atan2(delta.x))
}

/// A round dot of radius `radius` at `at`.
pub(super) fn dot(at: Point, radius: f32, fill: Color, edge: Color, edge_width: f32) -> Shape {
    let side = radius * 2.0;
    Shape::new(
        Rect::new(Point::new(at.x - radius, at.y - radius), Size::new(side, side)),
        radius,
        fill,
        edge,
        edge_width,
    )
}

/// The pieces of a half ellipse from `from` to `to`, bulging up when `up`
/// and down otherwise, as high as `height`.
fn arc_points(from: Point, to: Point, height: f32, up: bool) -> Vec<Point> {
    let sign = if up { -1.0 } else { 1.0 };
    (0..=ARC_PIECES)
        .map(|n| {
            let t = n as f32 / ARC_PIECES as f32;
            let angle = t * std::f32::consts::PI;
            let x = from.x + (to.x - from.x) * t;
            Point::new(x, from.y + sign * height * angle.sin())
        })
        .collect()
}

/// How high an arc of `steps` notes rises when the widest move drawn spans
/// `widest` notes, with `room` above or below the line: the square root of
/// its share of the widest, so a step rises clear of the line and of the
/// step beside it, and the widest move takes all the room. Never below
/// `least`.
pub(crate) fn arc_height(steps: usize, widest: usize, room: f32, least: f32) -> f32 {
    let widest = widest.max(1) as f32;
    let share = (steps as f32 / widest).clamp(0.0, 1.0);
    (room * share.sqrt()).max(least)
}

/// An arc's width: from the thinnest to the widest by its share.
fn arc_width(style: &Style, share: f32) -> f32 {
    let chain = &style.faces.chain;
    chain.arc_min + (chain.arc_max - chain.arc_min) * share.clamp(0.0, 1.0)
}

/// The shapes of a chain face: the ticks of an empty line, or the arcs,
/// dim ones first, then the dots on top. `full` is false at the reduced
/// zoom step, where the dim arcs are dropped (module-faces.md, The chain
/// form, Reduced zoom).
pub(crate) fn build(layout: &FaceLayout, picture: &ChainPicture, full: bool, style: &Style, shapes: &mut Vec<Shape>) {
    let chain = &style.faces.chain;
    if picture.dots.is_empty() {
        for slot in 0..EMPTY_SLOTS {
            let at = dot_centre(layout, style, slot, EMPTY_SLOTS);
            let half = chain.tick * 0.5;
            shapes.push(segment(
                Point::new(at.x, at.y - half),
                Point::new(at.x, at.y + half),
                chain.dot_edge,
                chain.web,
            ));
        }
        return;
    }
    let count = picture.dots.len();
    let room = layout.plot.height * 0.5 - chain.dot_now;
    let pitch = style.signal(SignalRole::Pitch);
    let widest = picture
        .arcs
        .iter()
        .filter(|a| a.bright || full)
        .map(|a| a.from.abs_diff(a.to))
        .max()
        .unwrap_or(1);
    let dim = picture.arcs.iter().filter(|a| !a.bright && full);
    let bright = picture.arcs.iter().filter(|a| a.bright);
    for arc in dim.chain(bright) {
        let colour = if arc.bright { pitch } else { chain.web };
        let width = arc_width(style, arc.share);
        let from = dot_centre(layout, style, arc.from, count);
        if arc.from == arc.to {
            // A repeat: a small loop above its dot.
            let r = chain.repeat * 0.5;
            let centre = Point::new(from.x, from.y - chain.dot_now - r);
            let points: Vec<Point> = (0..=ARC_PIECES)
                .map(|n| {
                    let angle = n as f32 / ARC_PIECES as f32 * std::f32::consts::TAU;
                    Point::new(centre.x + r * angle.sin(), centre.y + r * angle.cos())
                })
                .collect();
            for pair in points.windows(2) {
                shapes.push(segment(pair[0], pair[1], width, colour));
            }
            continue;
        }
        let to = dot_centre(layout, style, arc.to, count);
        // Taller for a move that jumps further: its share of the widest
        // move drawn, on a square root so near moves still rise clear of
        // each other, up to the room there is.
        let height = arc_height(arc.from.abs_diff(arc.to), widest, room, chain.repeat);
        let up = arc.to > arc.from;
        for pair in arc_points(from, to, height, up).windows(2) {
            shapes.push(segment(pair[0], pair[1], width, colour));
        }
    }
    for (index, note) in picture.dots.iter().enumerate() {
        let at = dot_centre(layout, style, index, count);
        if note.heard {
            let r = chain.dot_now + chain.heard_gap;
            let circumference = std::f32::consts::TAU * r;
            let [dash, space] = chain.heard_dash;
            let dashes = (circumference / (dash + space)).floor().max(RING_PIECES as f32 / 2.0) as usize;
            for n in 0..dashes {
                let start = n as f32 / dashes as f32 * std::f32::consts::TAU;
                let end = start + std::f32::consts::TAU * dash / circumference;
                let a = Point::new(at.x + r * start.sin(), at.y - r * start.cos());
                let b = Point::new(at.x + r * end.sin(), at.y - r * end.cos());
                shapes.push(segment(a, b, chain.dot_edge, style.faces.now));
            }
        }
        if note.now {
            shapes.push(dot(at, chain.dot_now, style.faces.now, Color::TRANSPARENT, 0.0));
        } else {
            shapes.push(dot(
                at,
                chain.dot,
                style.surfaces.face_well,
                style.surfaces.text_dim,
                chain.dot_edge,
            ));
        }
    }
}

/// Where each of a chain face's words goes: the note now's name under its
/// dot, the chip at the top left, the corner words at the top right, and
/// an empty face's two lines in the middle.
pub fn labels<'a>(layout: &FaceLayout, style: &Style, picture: &'a ChainPicture) -> Vec<(&'a str, Point, Side)> {
    let plot = layout.plot;
    let mut out = Vec::new();
    if let Some(chip) = &picture.chip {
        out.push((chip.as_str(), Point::new(plot.x, plot.y), Side::Start));
    }
    if let Some(corner) = &picture.corner {
        out.push((corner.as_str(), Point::new(plot.x + plot.width, plot.y), Side::End));
    }
    if let Some([first, second]) = &picture.empty {
        let middle = plot.x + plot.width * 0.5;
        let row = style.faces.readout_row;
        let y = plot.y + plot.height * 0.5;
        out.push((first.as_str(), Point::new(middle, y - row), Side::Centre));
        out.push((second.as_str(), Point::new(middle, y + row * 0.5), Side::Centre));
    }
    if let Some(name) = &picture.now_name
        && let Some(index) = picture.dots.iter().position(|d| d.now)
    {
        let at = dot_centre(layout, style, index, picture.dots.len());
        let below = at.y + style.faces.chain.dot_now + style.faces.chain.heard_gap;
        out.push((name.as_str(), Point::new(at.x, below), Side::Centre));
    }
    out
}

/// How a label sits against its point.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Side {
    /// Its start at the point.
    Start,
    /// Its middle at the point.
    Centre,
    /// Its end at the point.
    End,
}

#[cfg(test)]
mod tests;
