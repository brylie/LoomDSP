//! The phase ring face (module-faces.md, Which phase ring is which; G18 to
//! G21): a track ring, an arc from 0 to the phase, and a white hand; the
//! input outside and the output inside; event marks on the ring for Phase
//! Trigger and Euclidean Rhythm.
//!
//! The app gives what it shows as plain data, as for every face: the still
//! picture ([`RingPicture`], on change) and the live phases ([`RingLive`],
//! from probes). The canvas draws the tracks, step marks, and fire mark in
//! the control buffer, and the arcs, hands, the step it is on, and the lamp
//! in the overlay, so a moving hand rebuilds no tile.
//!
//! A phase runs clockwise from 0 at the top, as a clock's hand does.

use super::{FaceLayout, HandlePlace};
use kudelma_style::{DARK, FaceRing, Style};
use kudelma_ui::paint::Shape;
use kudelma_ui_core::{Color, Point, Rect, Size};

/// The inner ring's radius as a share of the outer's: layout.
pub const INNER: f32 = DARK.faces.ring.inner;
/// The input ring's width.
pub const INPUT_WIDTH: f32 = DARK.faces.ring.input_width;
/// The output ring's width.
pub const OUTPUT_WIDTH: f32 = DARK.faces.ring.output_width;
/// The ring's geometry: its widths, radii, step marks, and lamp. Layout,
/// read from `DARK`, so the room `frame` keeps for the outer ring and the
/// width drawn there are one source (visual-system.md, Layout, not look).
/// Its colour, `track`, is look and comes from the borrowed style.
const RING: FaceRing = DARK.faces.ring;

/// The still part of a phase ring, from the parameters and the patch:
/// built on change, never per frame.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct RingPicture {
    /// True for two rings, the input outside and the output inside.
    pub two: bool,
    /// True when the one ring is a phase the module reads, drawn as an
    /// input; false when it is one it makes, drawn as an output (G18).
    pub reads: bool,
    /// Euclidean Rhythm's steps, true for a hit, in order from the top.
    pub steps: Vec<bool>,
    /// True for Phase Trigger: a fire mark at the wrap and a lamp (G20).
    pub trigger: bool,
}

/// What a phase ring shows live.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct RingLive {
    /// The outer ring's phase, from 0 to 1: the input, or the one ring.
    pub outer: Option<f32>,
    /// The inner ring's phase: the output of a two-ring face.
    pub inner: Option<f32>,
    /// The step it is on, from 0 (Euclidean Rhythm).
    pub step: Option<usize>,
    /// The lamp's brightness, from 0 to 1 (Phase Trigger).
    pub lamp: f32,
    /// Phase Shift's arc, from the input's hand to its far end, the handle,
    /// as phases (module-faces.md, Handles on the number line and the phase
    /// ring).
    pub shift: Option<[f32; 2]>,
    /// Its live sentences, after its name and settings: what a face too
    /// small to draw shows as text.
    pub words: Vec<String>,
}

/// The ring's centre and its outer radius in `layout`.
fn frame(layout: &FaceLayout) -> (Point, f32) {
    let plot = layout.plot;
    let half = plot.width.min(plot.height) * 0.5;
    (plot.center(), (half - OUTPUT_WIDTH * 0.5).max(0.0))
}

/// The point at `phase` round the ring of `radius`: 0 at the top,
/// clockwise.
pub fn polar(centre: Point, radius: f32, phase: f32) -> Point {
    let angle = phase * std::f32::consts::TAU;
    Point::new(centre.x + radius * angle.sin(), centre.y - radius * angle.cos())
}

/// A handle's centre on a phase ring: `place.x` is its phase, `place.y`
/// its radius as a share of the outer ring's.
pub fn handle_centre(layout: &FaceLayout, place: HandlePlace) -> Point {
    let (centre, outer) = frame(layout);
    polar(centre, outer * place.y, place.x)
}

/// Phase Shift's handle place: at `phase`, between the two rings.
pub fn shift_place(phase: f32) -> HandlePlace {
    HandlePlace {
        x: phase,
        y: (1.0 + INNER) * 0.5,
        shown: true,
    }
}

/// Where a ring's "voice 1" label sits, and whether its text runs left
/// from there: beside the output's hand (the one ring's, or the inner
/// output ring's on a two-ring face), on the hand's side, a label gap
/// outside the outer ring at the label's height, so it meets no ring. It
/// sits level with the hand's tip as far as the plot allows, or where the
/// ring is too wide there, at the plot's edge nearer the tip, where the
/// ring is narrowest (module-faces.md, One voice; #947 Checkpoint B review,
/// item 7). `None` when the plot has no room beside the ring.
pub fn voice_label(layout: &FaceLayout, picture: &RingPicture, live: &RingLive) -> Option<(Point, bool)> {
    let (centre, outer) = frame(layout);
    let phase = if picture.two { live.inner } else { live.outer }.unwrap_or(0.0);
    let tip = polar(centre, outer, phase);
    let left = tip.x < centre.x;
    let size = crate::tile_text::LABEL_SIZE;
    let width = crate::scene::text_width(crate::face::number_line::VOICE_ONE, size);
    let gap = size * 0.5;
    let plot = layout.plot;
    let (top, bottom) = (plot.y + size * 0.5, plot.y + plot.height - size * 0.5);
    let edge = outer + OUTPUT_WIDTH * 0.5;
    // How far from the centre the ring reaches across a row of text at `y`.
    let across = |y: f32| {
        let dy = ((y - centre.y).abs() - size * 0.5).max(0.0);
        (edge * edge - dy * dy).max(0.0).sqrt()
    };
    let fits = |y: f32| plot.width * 0.5 - across(y) - gap >= width;
    let level = tip.y.clamp(top, bottom);
    let nearer = if tip.y < centre.y { top } else { bottom };
    let y = [level, nearer].into_iter().find(|&y| fits(y))?;
    let reach = across(y) + gap;
    let x = if left { centre.x - reach } else { centre.x + reach };
    Some((Point::new(x, y), left))
}

/// A line from `from` to `to`, `width` wide, as one turned capsule.
pub(crate) fn segment(from: Point, to: Point, width: f32, colour: Color) -> Shape {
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

/// An arc of `radius` from phase `from` to `to`, clockwise, as short
/// capsules: one each 1/48 of a turn, which reads as a curve at any face's
/// size. A span that is not finite draws nothing, and one over a turn draws
/// one turn.
fn arc(centre: Point, radius: f32, [from, to]: [f32; 2], width: f32, colour: Color, shapes: &mut Vec<Shape>) {
    let span = to - from;
    if !span.is_finite() || span <= 0.0 || radius.is_nan() || radius <= 0.0 {
        return;
    }
    let span = span.min(1.0);
    let pieces = (span * 48.0).ceil().max(1.0) as usize;
    let mut last = polar(centre, radius, from);
    for n in 1..=pieces {
        let next = polar(centre, radius, from + span * n as f32 / pieces as f32);
        shapes.push(segment(last, next, width, colour));
        last = next;
    }
}

/// A round mark of side `side` at `at`, filled or with an edge only.
fn mark(at: Point, side: f32, fill: Color, edge: Color, edge_width: f32) -> Shape {
    Shape::new(
        Rect::new(Point::new(at.x - side * 0.5, at.y - side * 0.5), Size::new(side, side)),
        side * 0.5,
        fill,
        edge,
        edge_width,
    )
}

/// The side of a step's mark, and of the step it is on, for `steps` round
/// a ring of `radius`. Each is the token's, or smaller when the steps would
/// touch. The step it is on stays at least `step_floor` times the others,
/// with `step_gap` left to each neighbour, so the others shrink first when
/// room runs short (G21; #947 Checkpoint B review, item 4).
fn step_sides(radius: f32, steps: usize) -> (f32, f32) {
    let ring = &RING;
    // The distance between two neighbours' centres: the chord.
    let room = if steps < 2 {
        f32::INFINITY
    } else {
        2.0 * radius * (std::f32::consts::PI / steps as f32).sin()
    };
    let fit = ((room - ring.step_gap) * 2.0 / (1.0 + ring.step_floor)).max(0.0);
    let side = ring.step.min(room * 0.8).min(fit);
    let now = ring.step_now.min(2.0 * (room - ring.step_gap) - side).max(0.0);
    (side, now)
}

/// Each ring's width: the outer ring's and the inner's, 0 with no inner
/// ring.
fn widths(picture: &RingPicture) -> (f32, f32) {
    let ring = &RING;
    if picture.two {
        (ring.input_width, ring.output_width)
    } else if picture.reads {
        (ring.input_width, 0.0)
    } else {
        (ring.output_width, 0.0)
    }
}

/// The lamp's radius: the token's, or at most `lamp_share` of the ring's
/// inner edge, so at the smallest size it leaves the track, arc, and hand
/// in view (#947 Checkpoint B review, item 3).
pub(crate) fn lamp_radius(layout: &FaceLayout, picture: &RingPicture) -> f32 {
    let (_, outer) = frame(layout);
    let edge = (outer - widths(picture).0 * 0.5).max(0.0);
    RING.lamp.min(edge * RING.lamp_share)
}

/// The still picture, into the control buffer: each ring's track, and
/// Euclidean Rhythm's step marks or Phase Trigger's fire mark. At the
/// Reduced step (`full` false) only the main ring's track: the output's,
/// or the one ring's (rule 7).
pub(crate) fn build(layout: &FaceLayout, picture: &RingPicture, full: bool, style: &Style, shapes: &mut Vec<Shape>) {
    let ring = &RING;
    let (centre, outer) = frame(layout);
    let (outer_width, inner_width) = widths(picture);
    if full || !picture.two {
        arc(centre, outer, [0.0, 1.0], outer_width, style.faces.ring.track, shapes);
    }
    if picture.two {
        arc(
            centre,
            outer * ring.inner,
            [0.0, 1.0],
            inner_width,
            style.faces.ring.track,
            shapes,
        );
    }
    if !full {
        return;
    }
    let count = picture.steps.len();
    let (side, _) = step_sides(outer, count);
    // The hits joined, so a rhythm is a shape at a glance: an even one is a
    // regular figure, and turning it turns the figure.
    let hits: Vec<Point> = (0..count)
        .filter(|&step| picture.steps[step])
        .map(|step| polar(centre, outer, step as f32 / count as f32))
        .collect();
    if hits.len() > 1 {
        let sides = if hits.len() == 2 { 1 } else { hits.len() };
        shapes.extend((0..sides).map(|i| {
            let next = hits[(i + 1) % hits.len()];
            segment(hits[i], next, ring.shape_width, style.roles.gate)
        }));
    }
    for (step, &hit) in picture.steps.iter().enumerate() {
        let at = polar(centre, outer, step as f32 / count as f32);
        shapes.push(if hit {
            mark(at, side, style.roles.gate, Color::TRANSPARENT, 0.0)
        } else {
            // A rest is a small dot: the shape is what plays.
            mark(at, side * 0.5, style.surfaces.control_edge, Color::TRANSPARENT, 0.0)
        });
    }
    if picture.trigger {
        // The fire mark: a Gate-yellow bar across the ring at the wrap.
        let reach = outer_width * 1.5;
        shapes.push(segment(
            polar(centre, outer - reach, 0.0),
            polar(centre, outer + reach, 0.0),
            ring.fire_mark,
            style.roles.gate,
        ));
    }
}

/// The live marks, for the overlay: each ring's arc from 0 to its phase in
/// its colour, a white hand across it, the step it is on, the lamp, and
/// Phase Shift's orange arc and its handle. At the Reduced step only the
/// main ring's arc and hand (rule 7).
pub(crate) fn marks(
    layout: &FaceLayout,
    picture: &RingPicture,
    live: &RingLive,
    full: bool,
    style: &Style,
) -> Vec<Shape> {
    let ring = &RING;
    let (centre, outer) = frame(layout);
    let mut shapes = Vec::new();
    let hand = |shapes: &mut Vec<Shape>, phase: f32, from: f32, to: f32| {
        shapes.push(segment(
            polar(centre, from, phase),
            polar(centre, to, phase),
            ring.hand_width,
            style.faces.now,
        ));
    };
    let input = style.roles.phase_text;
    let output = style.roles.phase;
    // The outer ring: the input of two rings, or the one ring.
    let outer_main = !picture.two;
    if let Some(phase) = live.outer.filter(|_| full || outer_main) {
        let (colour, width) = if picture.two || picture.reads {
            (input, ring.input_width)
        } else {
            (output, ring.output_width)
        };
        arc(centre, outer, [0.0, phase], width, colour, &mut shapes);
        let from = if picture.two { outer * ring.inner } else { 0.0 };
        hand(&mut shapes, phase, from, outer + width);
    }
    if let Some(phase) = live.inner.filter(|_| picture.two) {
        let inner = outer * ring.inner;
        arc(centre, inner, [0.0, phase], ring.output_width, output, &mut shapes);
        hand(&mut shapes, phase, 0.0, inner + ring.output_width * 0.5);
    }
    if !full {
        return shapes;
    }
    if let Some(step) = live.step.filter(|&step| step < picture.steps.len()) {
        // The step it is on in white, keeping its form: a hit white with a
        // Gate-yellow centre, a rest a white ring round a well-coloured
        // centre, so colour is never the only cue (WCAG 2.2, SC 1.4.1).
        let count = picture.steps.len();
        let (_, side) = step_sides(outer, count);
        let at = polar(centre, outer, step as f32 / count as f32);
        let middle = side * ring.step_centre;
        if picture.steps[step] {
            shapes.push(mark(at, side, style.faces.now, Color::TRANSPARENT, 0.0));
            shapes.push(mark(at, middle, style.roles.gate, Color::TRANSPARENT, 0.0));
        } else {
            shapes.push(mark(
                at,
                side,
                style.surfaces.face_well,
                style.faces.now,
                (side - middle) * 0.5,
            ));
        }
    }
    if picture.trigger {
        shapes.push(mark(
            centre,
            lamp_radius(layout, picture) * 2.0,
            style.light(live.lamp),
            Color::TRANSPARENT,
            0.0,
        ));
    }
    if let Some([from, to]) = live.shift {
        let middle = outer * (1.0 + ring.inner) * 0.5;
        let (low, high) = if to >= from { (from, to) } else { (to, from) };
        arc(
            centre,
            middle,
            [low, high],
            ring.hand_width,
            style.roles.value,
            &mut shapes,
        );
        let handle = layout.handle_rect(shift_place(to));
        shapes.push(Shape::new(
            handle,
            handle.width * 0.5,
            style.roles.value,
            style.canvas.controls.handle_edge,
            style.canvas.controls.handle_edge_width,
        ));
    }
    shapes
}

#[cfg(test)]
mod tests;
