//! The phase ring face (module-faces.md, Which phase ring is which; G18 to
//! G21): a track ring, an arc from 0 to the phase, and a white hand; the
//! input outside and the output inside; event marks on the ring for
//! Euclidean Rhythm.
//!
//! The app gives what it shows as plain data, as for every face: the still
//! picture ([`RingPicture`], on change) and the live phases ([`RingLive`],
//! from probes). The canvas draws the tracks and step marks in the control
//! buffer, and the arcs, hands, and the step it is on in the overlay, so a
//! moving hand rebuilds no tile.
//!
//! A phase runs clockwise from 0 at the top, as a clock's hand does.

use super::handle::Outline;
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
/// The ring's geometry: its widths, radii, and step marks. Layout,
/// read from `DARK`, so the room `frame` keeps for the outer ring and the
/// width drawn there are one source (visual-system.md, Layout, not look).
/// Its colour, `track`, is look and comes from the borrowed style.
const RING: FaceRing = DARK.faces.ring;

/// What a phase ring's face keeps room for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RingRoom {
    /// One ring, as large as the face allows.
    One,
    /// Two rings, the input outside and the output inside.
    Two,
}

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
    /// True for a module that can follow a phase: its own ring is the one
    /// ring, and with a cable the inner one (Phase Generator).
    pub follows: bool,
    /// How many places round the ring the output starts again, from the
    /// top: a dot on each. 0 for none (Phase Ratio).
    pub starts: usize,
    /// How many equal parts the ring has; 0 for none (Phase Split).
    pub parts: usize,
    /// True for a ring that carries a dot for each phase (Coupled Phases).
    pub runners: bool,
    /// The words in the middle of the ring, as "3/2"; empty for none.
    pub centre: String,
}

impl RingPicture {
    /// True when its handles are discs over the live marks: every handle but
    /// Phase Shift's, which is the end of its live arc.
    pub(crate) fn discs(&self) -> bool {
        !self.steps.is_empty() || self.starts > 0 || self.parts > 0
    }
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
    /// Phase Shift's arc, from the input's hand to its far end, the handle,
    /// as phases (module-faces.md, Handles on the number line and the phase
    /// ring).
    pub shift: Option<[f32; 2]>,
    /// The part that plays, from 0, and of how many: modulation can make
    /// them more or fewer than the set parts of the picture (Phase Split).
    pub part: Option<(usize, usize)>,
    /// Each phase on the ring, from 0 to 1 (Coupled Phases).
    pub runners: [Option<f32>; RUNNERS],
    /// Whether each of them has just started a cycle.
    pub fired: [bool; RUNNERS],
    /// The words under the ring, "Fire together", or inside it under the
    /// ratio, "1 of 2".
    pub caption: String,
    /// Its live sentences, after its name and settings: what a face too
    /// small to draw shows as text.
    pub words: Vec<String>,
}

/// How many phases a ring of runners carries.
pub const RUNNERS: usize = 4;

/// The ring's centre and its outer radius in `layout`.
fn frame(layout: &FaceLayout) -> (Point, f32) {
    let plot = layout.plot;
    let half = plot.width.min(plot.height) * 0.5;
    (plot.center(), (half - OUTPUT_WIDTH * 0.5).max(0.0))
}

/// The side of the white ring round a phase that starts a cycle.
fn fired_side() -> f32 {
    RING.phase + 4.0 * RING.fired_width
}

/// The height of words with digits in them at `size`: the digits' own, over
/// and under their middle.
fn digits_height(size: f32) -> f32 {
    use kudelma_style::text::{ABOVE_MIDDLE, DIGITS_BELOW_MIDDLE};
    2.0 * ABOVE_MIDDLE.max(DIGITS_BELOW_MIDDLE) * size
}

/// The height of a phase's number.
fn number_height() -> f32 {
    digits_height(crate::tile_text::LABEL_SIZE)
}

/// How far from the centre a phase's number starts, outside a ring of
/// `radius`: clear of the white ring its dot may have, so the number does
/// not move when one starts.
fn numbers_from(radius: f32) -> f32 {
    radius + fired_side() * 0.5 + RING.fired_width
}

/// The radius of the outer ring as `picture` draws it: the frame's, or less
/// the room the phases' numbers take outside it, or for a ring of steps the
/// room its handle takes outside the cells.
fn radius(layout: &FaceLayout, picture: &RingPicture) -> f32 {
    let (_, outer) = frame(layout);
    if picture.runners {
        // A number at the top or the bottom ends at the well's padding, or
        // at the row of words, which is as far from the centre.
        let half = layout.plot.height * 0.5 + super::HANDLE_MARGIN - super::WELL_PADDING;
        return (half - number_height() - numbers_from(0.0)).max(0.0);
    }
    if picture.steps.is_empty() {
        return outer;
    }
    let room = (RING.step_now + super::HANDLE_SIZE) * 0.5 + RING.step_gap;
    (outer - room).max(0.0)
}

/// Where the handle of a ring of steps stands for step `step` of `steps`:
/// outside its cell (module-faces.md, Handles on the number line and the
/// phase ring).
pub fn step_place(step: usize, steps: usize) -> HandlePlace {
    HandlePlace {
        x: step as f32 / steps.max(1) as f32,
        y: 1.0,
        shown: true,
        lifted: None,
    }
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
        lifted: None,
    }
}

/// The place of a handle on the ring itself, a share `phase` round it.
pub fn ring_place(phase: f32) -> HandlePlace {
    HandlePlace {
        x: phase,
        y: 1.0,
        shown: true,
        lifted: None,
    }
}

/// The phases that lie within `near` of one another round a ring of
/// `radius`, in number order, each group a chain of neighbours. Phases with
/// no reading are in none.
fn groups(phases: &[Option<f32>; RUNNERS], radius: f32, near: f32) -> Vec<Vec<usize>> {
    let mut groups: Vec<Vec<usize>> = Vec::new();
    for (n, phase) in phases.iter().enumerate() {
        let Some(phase) = phase.filter(|p| p.is_finite()) else {
            continue;
        };
        let joins = |group: &Vec<usize>| {
            group.iter().filter_map(|&other| phases[other]).any(|other| {
                // The distance between the two on the ring, straight.
                2.0 * radius * ((phase - other) * std::f32::consts::PI).sin().abs() < near
            })
        };
        let (mut joined, apart): (Vec<_>, Vec<_>) = groups.into_iter().partition(joins);
        let mut group: Vec<usize> = joined.drain(..).flatten().chain([n]).collect();
        group.sort_unstable();
        groups = apart;
        groups.push(group);
    }
    groups.sort_unstable();
    groups
}

/// How near two phases' dots stand on a ring of `radius` when they are one
/// stack: so near that the dots would touch, on the ring or one step in,
/// where the same angle is a shorter way.
fn near(radius: f32) -> f32 {
    RING.phase * radius / (radius - RING.stack).max(RING.phase)
}

/// Each phase's dot: on the ring, or where dots would touch, one step
/// inward for each lower number it stands with.
fn runner_dots(layout: &FaceLayout, picture: &RingPicture, live: &RingLive) -> Vec<(usize, Point)> {
    let (centre, radius) = (frame(layout).0, radius(layout, picture));
    let mut dots = Vec::new();
    for group in groups(&live.runners, radius, near(radius)) {
        for (step, &n) in group.iter().enumerate() {
            if let Some(phase) = live.runners[n] {
                dots.push((n, polar(centre, radius - step as f32 * RING.stack, phase)));
            }
        }
    }
    dots
}

/// The numbers of a group, from 1: "2", "1–4", "1, 3".
fn numbers(group: &[usize]) -> String {
    match group {
        [first, .., last] if last - first + 1 == group.len() => format!("{}\u{2013}{}", first + 1, last + 1),
        _ => {
            let each: Vec<String> = group.iter().map(|n| (n + 1).to_string()).collect();
            each.join(", ")
        }
    }
}

/// The room a group's numbers take outside a ring of `radius`, at the
/// group's middle and as near its dots as they stand clear.
fn number_room(centre: Point, radius: f32, phases: &[Option<f32>; RUNNERS], group: &[usize]) -> Rect {
    let width = crate::text_width(&numbers(group), crate::tile_text::LABEL_SIZE);
    let height = number_height();
    // The middle of the group, as a direction, so a group round the top is
    // not said at the bottom.
    let (x, y) = group
        .iter()
        .filter_map(|&n| phases[n])
        .fold((0.0, 0.0), |(x, y), phase| {
            let angle = phase * std::f32::consts::TAU;
            (x + angle.sin(), y + angle.cos())
        });
    let angle = f32::atan2(x, y);
    // The nearest place on that line where the numbers' nearest point is
    // clear. Farther out is always clearer, so halving finds it.
    let clear = numbers_from(radius);
    let (across, up) = (angle.sin().abs(), angle.cos().abs());
    let away = |far: f32| {
        let x = (far * across - width * 0.5).max(0.0);
        let y = (far * up - height * 0.5).max(0.0);
        x.hypot(y)
    };
    let (mut low, mut far) = (clear, clear + (width + height) * 0.5);
    for _ in 0..12 {
        let middle = (low + far) * 0.5;
        if away(middle) < clear {
            low = middle;
        } else {
            far = middle;
        }
    }
    let at = polar(centre, far, angle / std::f32::consts::TAU);
    Rect::new(
        Point::new(at.x - width * 0.5, at.y - height * 0.5),
        Size::new(width, height),
    )
}

/// The numbers round a ring of `radius`, each with its room: one for each
/// stack of dots, and one for stacks whose numbers would touch.
fn runner_numbers(centre: Point, radius: f32, phases: &[Option<f32>; RUNNERS]) -> Vec<(Vec<usize>, Rect)> {
    let room = |group: Vec<usize>| {
        let rect = number_room(centre, radius, phases, &group);
        (group, rect)
    };
    let mut said: Vec<_> = groups(phases, radius, near(radius)).into_iter().map(room).collect();
    // Each turn joins two, so it ends.
    while let Some((a, b)) = (0..said.len())
        .flat_map(|b| (0..b).map(move |a| (a, b)))
        .find(|&(a, b)| touch(said[a].1, said[b].1))
    {
        let mut group = said.remove(b).0;
        group.extend(said.remove(a).0);
        group.sort_unstable();
        said.push(room(group));
    }
    said.sort_by(|a, b| a.0.cmp(&b.0));
    said
}

/// Whether two numbers' rooms leave less than the gap between them that
/// tells them apart.
fn touch(a: Rect, b: Rect) -> bool {
    let gap = RING.fired_width;
    a.x < b.x + b.width + gap && b.x < a.x + a.width + gap && a.y < b.y + b.height + gap && b.y < a.y + a.height + gap
}

/// Some words a ring writes, centred at their place.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct RingWords {
    /// The words.
    pub(crate) text: String,
    /// Their middle.
    pub(crate) at: Point,
    /// True for the words in the middle of the ring, which are larger and
    /// in the full text colour.
    pub(crate) main: bool,
}

/// How far the ratio and the turn under it stand from the ring's middle, up
/// and down, so the two lines are centred as one. `None` when the turn's
/// words would meet a dot or the handle on a ring of `radius`.
fn turn_lines(radius: f32, turn: &str) -> Option<(f32, f32)> {
    let (ratio, label) = (
        digits_height(crate::tile_text::READOUT_SIZE),
        digits_height(crate::tile_text::LABEL_SIZE),
    );
    let gap = DARK.chrome.space.small;
    let (up, down) = ((label + gap) * 0.5, (ratio + gap) * 0.5);
    let corner = (crate::text_width(turn, crate::tile_text::LABEL_SIZE) * 0.5).hypot(down + label * 0.5);
    (corner <= radius - super::HANDLE_SIZE.max(RING.mark) * 0.5).then_some((up, down))
}

/// The words of a ring: in its middle, the ratio, with the turn it is in
/// under it, or the part that plays; outside it, each phase's number; and in
/// the row under it, its caption. Words with too little room are left to the
/// spoken line.
pub(crate) fn words(layout: &FaceLayout, picture: &RingPicture, live: &RingLive) -> Vec<RingWords> {
    let (centre, radius) = (frame(layout).0, radius(layout, picture));
    let mut words = Vec::new();
    let middle = match live.part {
        Some((part, _)) if picture.parts > 0 => (part + 1).to_string(),
        _ => picture.centre.clone(),
    };
    let lines = (picture.starts > 0 && !live.caption.is_empty())
        .then(|| turn_lines(radius, &live.caption))
        .flatten();
    if !middle.is_empty() {
        words.push(RingWords {
            text: middle,
            at: Point::new(centre.x, centre.y - lines.map_or(0.0, |(up, _)| up)),
            main: true,
        });
    }
    if let Some((_, down)) = lines {
        words.push(RingWords {
            text: live.caption.clone(),
            at: Point::new(centre.x, centre.y + down),
            main: false,
        });
    }
    if picture.runners {
        for (group, text) in runner_numbers(centre, radius, &live.runners) {
            words.push(RingWords {
                text: numbers(&group),
                at: text.center(),
                main: false,
            });
        }
    }
    let width = crate::text_width(&live.caption, crate::tile_text::LABEL_SIZE);
    if let Some(row) = layout
        .readouts
        .filter(|row| !live.caption.is_empty() && width <= row.width)
    {
        words.push(RingWords {
            text: live.caption.clone(),
            at: row.center(),
            main: false,
        });
    }
    words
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
    if picture.runners {
        // Its dots may stand anywhere round it, so the corner is free.
        let plot = layout.plot;
        return Some((Point::new(plot.x, plot.y + crate::tile_text::LABEL_SIZE * 0.5), false));
    }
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

/// A step's cell of side `side` at `at`: a small square with a slot's
/// corners, as the cells of the other pattern faces, with its edge inside.
fn cell(at: Point, side: f32, fill: Color, edge: Color, edge_width: f32, style: &Style) -> Shape {
    Shape::new(
        Rect::new(Point::new(at.x - side * 0.5, at.y - side * 0.5), Size::new(side, side)),
        style.canvas.controls.track_radius.min(side * 0.25),
        fill,
        edge,
        edge_width,
    )
}

/// The side of a step's cell, and of the step it is on, for `steps` round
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
    } else if picture.reads || picture.starts > 0 || picture.runners {
        (ring.input_width, 0.0)
    } else {
        (ring.output_width, 0.0)
    }
}

/// A dot of side `side` at `at`, with an edge in the well's colour, so two
/// that touch stay two.
fn dot(at: Point, side: f32, colour: Color, style: &Style) -> Shape {
    Shape::new(
        Rect::new(Point::new(at.x - side * 0.5, at.y - side * 0.5), Size::new(side, side)),
        side * 0.5,
        colour,
        style.surfaces.face_well,
        RING.rest_edge * 0.5,
    )
}

/// The dots where the output starts again, or the lines between the parts:
/// still, and drawn again over the live arc, which would cover them.
fn places(centre: Point, radius: f32, picture: &RingPicture, style: &Style, shapes: &mut Vec<Shape>) {
    let ring = &RING;
    for n in 0..picture.starts {
        let at = polar(centre, radius, n as f32 / picture.starts as f32);
        shapes.push(dot(at, ring.mark, style.roles.phase_text, style));
    }
    let reach = ring.output_width * 0.5 + ring.part_width;
    for n in 0..picture.parts {
        let phase = n as f32 / picture.parts as f32;
        shapes.push(segment(
            polar(centre, radius - reach, phase),
            polar(centre, radius + reach, phase),
            ring.part_width,
            style.roles.phase_text,
        ));
    }
}

/// The still picture, into the control buffer: each ring's track, and
/// Euclidean Rhythm's step cells. At the Reduced step (`full` false) only
/// the main ring's track: the output's, or the one ring's (rule 7); a ring
/// of steps keeps its cells there, since they are its main mark.
pub(crate) fn build(layout: &FaceLayout, picture: &RingPicture, full: bool, style: &Style, shapes: &mut Vec<Shape>) {
    let ring = &RING;
    let (centre, outer) = (frame(layout).0, radius(layout, picture));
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
    places(centre, outer, picture, style, shapes);
    let count = picture.steps.len();
    let (side, _) = step_sides(outer, count);
    for (step, &hit) in picture.steps.iter().enumerate() {
        let at = polar(centre, outer, step as f32 / count as f32);
        shapes.push(if hit {
            cell(at, side, style.roles.gate, Color::TRANSPARENT, 0.0, style)
        } else {
            // A rest is a dark cell with an edge: a place that could play.
            let edge = ring.rest_edge.min(side * 0.25);
            cell(at, side, style.surfaces.slot, style.surfaces.control_edge, edge, style)
        });
    }
}

/// Where Phase Shift's handle is drawn for `live`. A ring can hold its
/// marks for a while, as with reduced motion, so this can differ from the
/// handle's newest place.
pub(crate) fn drawn_handle(live: &RingLive) -> Option<HandlePlace> {
    live.shift.map(|[_, to]| shift_place(to))
}

/// The live marks, for the overlay: each ring's arc from 0 to its phase in
/// its colour, a white hand across it, the step it is on, and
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
    let (centre, outer) = (frame(layout).0, radius(layout, picture));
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
    // The outer ring: the input of two rings, or the one ring. A ring of
    // steps has its pattern as its main mark, so the hand drops first.
    let outer_main = !picture.two && picture.steps.is_empty();
    if let Some(phase) = live.outer.filter(|_| full || outer_main) {
        let (outer_width, _) = widths(picture);
        let (colour, width) = if picture.two || picture.reads {
            (input, outer_width)
        } else {
            (output, outer_width)
        };
        // What is lit: the part that plays, or the way from the top. An arc
        // would run over the cells it has passed and hide the hits.
        let lit = if picture.parts > 0 {
            live.part
                .map(|(part, parts)| [part, part + 1].map(|end| end as f32 / parts.max(1) as f32))
        } else {
            picture.steps.is_empty().then_some([0.0, phase])
        };
        if let Some(lit) = lit {
            arc(centre, outer, lit, width, colour, &mut shapes);
        }
        places(centre, outer, picture, style, &mut shapes);
        // The hand crosses the ring only where words stand inside it, and
        // on the ring of a phase that is followed, whose hand is not the
        // module's own.
        let from = if picture.starts > 0 || picture.parts > 0 || (picture.two && picture.follows) {
            outer - width
        } else if picture.two {
            outer * ring.inner
        } else {
            0.0
        };
        // Among cells the hand stops short of them, so it never hides one.
        let to = if picture.steps.is_empty() {
            outer + width
        } else {
            (outer - ring.step_now * 0.5 - ring.step_gap).max(0.0)
        };
        hand(&mut shapes, phase, from, to);
    }
    if let Some(phase) = live.inner.filter(|_| picture.two) {
        let inner = outer * ring.inner;
        arc(centre, inner, [0.0, phase], ring.output_width, output, &mut shapes);
        hand(&mut shapes, phase, 0.0, inner + ring.output_width * 0.5);
    }
    if let Some(step) = live.step.filter(|&step| step < picture.steps.len()) {
        // The step it is on is larger with a white edge, and keeps its fill:
        // yellow for a hit, dark for a rest, so colour is never the only cue
        // (WCAG 2.2, SC 1.4.1).
        let count = picture.steps.len();
        let (_, side) = step_sides(outer, count);
        let at = polar(centre, outer, step as f32 / count as f32);
        let fill = if picture.steps[step] {
            style.roles.gate
        } else {
            style.surfaces.slot
        };
        let edge = ring.hand_width.min(side * 0.25);
        shapes.push(cell(at, side, fill, style.faces.now, edge, style));
    }
    if picture.runners {
        let dots = runner_dots(layout, picture, live);
        // The white rings go under the dots, so in a stack no ring crosses
        // the dot beside it.
        for &(n, at) in &dots {
            if live.fired[n] {
                let side = fired_side();
                shapes.push(Shape::new(
                    Rect::new(Point::new(at.x - side * 0.5, at.y - side * 0.5), Size::new(side, side)),
                    side * 0.5,
                    Color::TRANSPARENT,
                    style.faces.now,
                    ring.fired_width,
                ));
            }
        }
        shapes.extend(dots.iter().map(|&(_, at)| dot(at, ring.phase, output, style)));
    }
    if !full {
        return shapes;
    }
    if let Some(([from, to], place)) = live.shift.zip(drawn_handle(live)) {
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
        shapes.extend(Outline::dot(layout.handle_rect(place)).mark(style.surfaces.face_well, style));
    }
    shapes
}

#[cfg(test)]
mod tests;
