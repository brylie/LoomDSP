//! The number line face (module-faces.md, the number line; G22 to G26): an
//! axis in the ports' units, or two rulers, with dots for the inputs and
//! the output, arrows for adding, and brackets for limits.
//!
//! The app gives what it shows as plain data, as for every face: the still
//! picture ([`LinePicture`], on change) and the live marks ([`LineMark`],
//! from probes). The canvas draws the picture in the control buffer and
//! the marks in the overlay, so a moving dot rebuilds no tile.
//!
//! Places along a ruler run from 0 at its left end to 1 at its right. A
//! value past an end sits at that end with an arrow pointing out (G23).

use super::handle::Outline;
use super::{FaceLayout, HANDLE_MARGIN, HANDLE_SIZE, HandlePlace, Lift};
use kudelma_style::{DARK, FaceLine, SignalRole, Style};
use kudelma_ui::paint::Shape;
use kudelma_ui_core::{Color, Point, Rect, Size};

/// The height of a single axis in the plot, from its bottom: layout, so a
/// handle sits on it.
pub const LEVEL_ONE: f32 = DARK.faces.line.level_one;
/// The heights of two rulers, input above and output below (G26).
pub const LEVELS_TWO: [f32; 2] = DARK.faces.line.levels_two;
/// The heights of two rulers on one scale, labelled once under the lower
/// (Scale, G26).
pub const LEVELS_SHARED: [f32; 2] = DARK.faces.line.levels_shared;
/// The heights of two rulers with a band on each.
pub const LEVELS_BANDS: [f32; 2] = DARK.faces.line.levels_bands;
/// A tick's length below its ruler: layout, since its label sits under it.
pub const TICK: f32 = DARK.faces.line.tick;
/// How far over its ruler a raised dot sits: the lane of a second input's
/// arrow.
const RAISED: f32 = DARK.faces.line.raised;
/// The line's geometry: its widths, dots, arrows, brackets, and dashes.
/// Layout, read from `DARK`, so the room the labels keep and the marks it
/// keeps room for are one source (visual-system.md, Layout, not look). Its
/// colour, `axis`, is look and comes from the borrowed style.
const LINE: FaceLine = DARK.faces.line;

/// The label on a face's one dot while more than one voice arrives: a face
/// shows voice 1 only until displays carry each voice (module-faces.md,
/// One voice).
pub const VOICE_ONE: &str = "voice 1";

/// How high two rulers stand in the plot.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Levels {
    /// Each with its own scale and labels: [`LEVELS_TWO`].
    #[default]
    Two,
    /// On one scale that only the lower labels (Scale, G26):
    /// [`LEVELS_SHARED`].
    Shared,
    /// With a band on each (Remap): [`LEVELS_BANDS`].
    Bands,
}

/// The still part of a number line, from the parameters and the patch:
/// built on change, never per frame.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct LinePicture {
    /// Each ruler, top to bottom: one axis, or two rulers (G26).
    pub rulers: Vec<RulerView>,
    /// Phase Wrap and Fold's 0 to 1 zone, as places on the first ruler
    /// (G22).
    pub zone: Option<[f32; 2]>,
    /// What happens to a value past an end of the zone, drawn at both ends
    /// (Phase Wrap and Fold).
    pub ends: Option<ZoneEnds>,
    /// Divide's guard line at zero, as a place on the first ruler (G25).
    pub zero: Option<f32>,
    /// True when the output's dot is the handle, as on a constant: at the
    /// Full step the handle shows it, so the live dot is not drawn over it.
    pub dot_is_handle: bool,
    /// The offset as the orange arrow it adds, from 0 to the offset along a
    /// ruler, with the handle at its head: the ruler, and the two places
    /// (module-faces.md, the number line's handles table; Add and Scale).
    pub offset: Option<(u8, [f32; 2])>,
    /// How high its rulers stand.
    pub levels: Levels,
    /// The octave of the C in the middle of a pitch line's axis, counted
    /// from middle C's, which the next refresh starts from.
    pub octave: Option<i32>,
    /// The band along each ruler, as its first end's place and its second's,
    /// with a dashed line from each end to the same end of the band below
    /// (Remap). A flipped band's lines cross.
    pub bands: Vec<[f32; 2]>,
    /// Each ruler's name, in the column at its left, or empty.
    pub names: Vec<&'static str>,
}

/// The width of the column for the rulers' names, "Out" the widest.
pub(crate) fn name_column() -> f32 {
    crate::scene::text_width("Out", crate::tile_text::LABEL_SIZE) + DARK.canvas.tile.grid
}

/// The plot of two named rulers with a handle on each band end, from the
/// face's `plot` and the `well` it is drawn in:
///
/// - It keeps a column at its left for the names, so a handle at a low end
///   covers no word.
/// - It ends a handle's margin inside the well, so a focused handle at the
///   high end keeps its whole ring in it.
pub(crate) fn band_plot(plot: Rect, well: Rect) -> Rect {
    let left = plot.x + name_column().min(plot.width);
    let right = (plot.x + plot.width).min(well.x + well.width - HANDLE_MARGIN);
    Rect::new(
        Point::new(left, plot.y),
        Size::new((right - left).max(0.0), plot.height),
    )
}

/// Each ruler's name and where it starts: at the face's left, level with its
/// ruler.
pub fn names<'a>(layout: &'a FaceLayout, picture: &'a LinePicture) -> impl Iterator<Item = (&'a str, Point)> + 'a {
    let left = layout.plot.x - name_column();
    let rulers = picture.names.iter().enumerate();
    rulers.map(move |(index, name)| (*name, Point::new(left, point(layout, picture, index, 0.0).y)))
}

/// What a zone does with a value past one of its ends.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ZoneEnds {
    /// It jumps to the other end: an arc from one end to the other.
    Jump,
    /// It turns back: an arrow that walks out to the end and comes back.
    TurnBack,
}

/// What a number line shows live: its marks, and lines of text under its
/// rulers, such as Divide's counts, every digit one width.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct LineLive {
    /// Its dots, arrows, and links.
    pub marks: Vec<LineMark>,
    /// Its notes, one per line.
    pub notes: Vec<String>,
    /// Its live sentences, after its name and settings: what a face too
    /// small to draw shows as text (module-faces.md, A face on a tile).
    pub words: Vec<String>,
}

/// One ruler: its ticks.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct RulerView {
    /// Its ticks, left to right.
    pub ticks: Vec<Tick>,
}

/// A tick on a ruler, and its label, which may be empty.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Tick {
    /// Its place, from 0 to 1.
    pub at: f32,
    /// Its label: the value in its ruler's unit, such as "0" or "1 kHz".
    pub label: String,
}

/// A live mark on a number line: a dot, an arrow, or the line from an
/// input's dot to the output's on two rulers.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LineMark {
    /// The ruler it is on, from the top.
    pub ruler: u8,
    /// What it is.
    pub kind: MarkKind,
    /// Its place, or its head's, from 0 to 1.
    pub at: f32,
    /// Set when the value is past an end of the ruler: the mark sits at
    /// that end with an arrow pointing out (G23).
    pub past: Option<End>,
    /// The signal it shows, for its colour.
    pub role: SignalRole,
    /// True for a second input of one role, drawn in its tint and dashed,
    /// so A and B differ by line, never by hue (G24).
    pub second: bool,
    /// True for the output's dot: the face's main mark, the one it draws at
    /// the Reduced step (rule 7).
    pub main: bool,
}

/// What a live mark is.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum MarkKind {
    /// A dot at its place.
    Dot,
    /// An arrow from `from` to its place: adding is walking.
    Arrow {
        /// Where its tail is.
        from: f32,
    },
    /// A line from `from` on the first ruler to its place on its own: a
    /// scaled value's input to its output (G26).
    Link {
        /// Where it starts on the first ruler.
        from: f32,
    },
    /// A hollow dot over its place: a pitch before it is snapped.
    Raised,
    /// A line from over `from`, where a raised dot is, to its place on the
    /// ruler.
    Drop {
        /// Where it starts, over the ruler.
        from: f32,
    },
    /// A small, dim tick over the ruler, where the output moves on. It is
    /// left out where it would touch a tick.
    Threshold,
    /// A small dot beside the result.
    Small,
}

/// An end of a ruler.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum End {
    /// The left end.
    Low,
    /// The right end.
    High,
}

/// A value's place on a ruler from `low` to `high`, clamped to 0 to 1, and
/// the end it is past, if it is.
pub fn place(value: f32, [low, high]: [f32; 2]) -> (f32, Option<End>) {
    let span = high - low;
    if !value.is_finite() || !span.is_finite() || span == 0.0 {
        return (0.0, None);
    }
    let at = (value - low) / span;
    if at < 0.0 {
        (0.0, Some(End::Low))
    } else if at > 1.0 {
        (1.0, Some(End::High))
    } else {
        (at, None)
    }
}

/// The height of ruler `ruler` of `rulers` in the plot, from its bottom (0)
/// to its top (1): where a handle on it sits. `levels` is
/// [`LinePicture::levels`].
pub fn level(ruler: usize, rulers: usize, levels: Levels) -> f32 {
    if rulers > 1 {
        let heights = match levels {
            Levels::Two => LEVELS_TWO,
            Levels::Shared => LEVELS_SHARED,
            Levels::Bands => LEVELS_BANDS,
        };
        heights[ruler.min(1)]
    } else {
        LEVEL_ONE
    }
}

/// A handle's place on ruler `ruler` of `rulers`, at `at` along it, with
/// `levels` as [`LinePicture::levels`]. It hangs under its point, in the
/// row of the tick labels, so it stays in view under the output's dot and at
/// its true place across (module-faces.md, The number line).
pub fn handle_place(at: f32, ruler: usize, rulers: usize, levels: Levels) -> HandlePlace {
    HandlePlace {
        x: at,
        y: level(ruler, rulers, levels),
        shown: true,
        lifted: Some(Lift::Below),
    }
}

/// The world point at `at` along ruler `ruler`.
fn point(layout: &FaceLayout, picture: &LinePicture, ruler: usize, at: f32) -> Point {
    layout.at(at, level(ruler, picture.rulers.len().max(1), picture.levels))
}

/// A line from `from` to `to`, `width` wide, as one turned capsule.
fn segment(from: Point, to: Point, width: f32, colour: Color) -> Shape {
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

/// An arrow head at `tip` pointing along `direction` (+1 right, -1 left):
/// two short arms.
pub(super) fn head(tip: Point, direction: f32, colour: Color, shapes: &mut Vec<Shape>) {
    let arm = LINE.arrow_head;
    let width = LINE.arrow_width;
    for side in [-1.0, 1.0] {
        let back = Point::new(tip.x - direction * arm, tip.y + side * arm);
        shapes.push(segment(back, tip, width, colour));
    }
}

/// The still picture, into the control buffer: the zone, each ruler and
/// its ticks, the guard line, and the handles (brackets or round). At the
/// Reduced step (`full` false) only the axis: the main mark is the
/// output's dot, in the overlay (rule 7).
pub(crate) fn build(
    layout: &FaceLayout,
    picture: &LinePicture,
    handles: &[HandlePlace],
    full: bool,
    style: &Style,
    shapes: &mut Vec<Shape>,
) {
    let plot = layout.plot;
    let line = &LINE;
    if let Some([from, to]) = picture.zone.filter(|_| full) {
        let (left, right) = (layout.at(from, 0.0).x, layout.at(to, 0.0).x);
        shapes.push(Shape::new(
            Rect::new(Point::new(left, plot.y), Size::new(right - left, plot.height)),
            0.0,
            style.face_zone(),
            Color::TRANSPARENT,
            0.0,
        ));
    }
    for (index, ruler) in picture.rulers.iter().enumerate() {
        let (left, right) = (point(layout, picture, index, 0.0), point(layout, picture, index, 1.0));
        shapes.push(Shape::new(
            Rect::new(
                Point::new(left.x, left.y - line.axis_width * 0.5),
                Size::new(right.x - left.x, line.axis_width),
            ),
            0.0,
            style.faces.line.axis,
            Color::TRANSPARENT,
            0.0,
        ));
        for tick in ruler.ticks.iter().filter(|_| full) {
            let at = point(layout, picture, index, tick.at);
            shapes.push(Shape::new(
                Rect::new(
                    Point::new(at.x - line.tick_width * 0.5, at.y),
                    Size::new(line.tick_width, TICK),
                ),
                0.0,
                style.surfaces.text_dim,
                Color::TRANSPARENT,
                0.0,
            ));
        }
    }
    if let (Some(zone), Some(ends)) = (picture.zone, picture.ends.filter(|_| full)) {
        zone_ends(layout, picture, zone, ends, style, shapes);
    }
    // Each band over its ruler, and the lines that join their ends.
    let ends = |index: usize, band: [f32; 2]| band.map(|at| point(layout, picture, index, at));
    for (index, band) in picture.bands.iter().enumerate() {
        let [from, to] = ends(index, *band);
        shapes.push(segment(from, to, line.dot, style.trace_faint(SignalRole::Modulation)));
    }
    if let [above, below] = picture.bands[..]
        && full
    {
        // Shorter by the round ends, so the gaps stay open.
        let dash = [line.dash[0] - line.tick_width, line.dash[1] + line.tick_width];
        for (from, to) in ends(0, above).into_iter().zip(ends(1, below)) {
            dashed(from, to, dash, line.tick_width, style.surfaces.text_dim, shapes);
        }
    }
    // Divide's guard line is part of its main mark, so it draws at the
    // Reduced step too (#947 fixes, item 8). It stops over its tick's label.
    if let Some(zero) = picture.zero {
        let x = layout.at(zero, 0.0).x;
        shapes.push(Shape::new(
            Rect::new(
                Point::new(x - line.guard_width * 0.5, plot.y),
                Size::new(line.guard_width, floor(layout, picture) - plot.y),
            ),
            0.0,
            style.roles.warning,
            Color::TRANSPARENT,
            0.0,
        ));
    }
    // The offset's own arrow, along its ruler, its head at the handle.
    if let Some((ruler, [from, to])) = picture.offset.filter(|_| full) {
        let (tail, tip) = (
            point(layout, picture, usize::from(ruler), from),
            point(layout, picture, usize::from(ruler), to),
        );
        if (tip.x - tail.x).abs() > line.arrow_head {
            shapes.push(segment(tail, tip, line.arrow_width, style.roles.value));
            head(tip, (tip.x - tail.x).signum(), style.roles.value, shapes);
        }
    }
    for place in handles.iter().filter(|place| full && place.shown) {
        shapes.extend(super::handle::tie(layout, *place, style));
        shapes.extend(Outline::dot(layout.handle_rect(*place)).mark(style.surfaces.face_well, style));
    }
}

/// How far from the axis a zone's end marks start: clear of the output's
/// ring on it.
const ENDS_LANE: f32 = LINE.output_dot * 0.5 + LINE.tick_width * 2.0;
/// How far an end mark reaches past its lane.
const ENDS_REACH: f32 = LINE.dot + LINE.arrow_width;

/// The marks at a zone's two ends: over the axis what happens past its high
/// end, and under it, turned half round, what happens past its low end. Both
/// are solid: a dash on a face means a live value.
fn zone_ends(
    layout: &FaceLayout,
    picture: &LinePicture,
    [low, high]: [f32; 2],
    ends: ZoneEnds,
    style: &Style,
    shapes: &mut Vec<Shape>,
) {
    let colour = style.roles.phase_text;
    let width = LINE.tick_width;
    let (low, high) = (point(layout, picture, 0, low), point(layout, picture, 0, high));
    // `out` is the way out of the zone, and `side` the side of the axis: up
    // for the high end, down for the low one.
    for (from, to, out, side) in [(high, low, 1.0, -1.0), (low, high, -1.0, 1.0)] {
        let lane = from.y + side * ENDS_LANE;
        match ends {
            ZoneEnds::Jump => {
                const PIECES: usize = 24;
                let (middle, half) = ((from.x + to.x) * 0.5, (to.x - from.x) * 0.5);
                let along = |i: usize| {
                    let turn = std::f32::consts::PI * i as f32 / PIECES as f32;
                    Point::new(middle - half * turn.cos(), lane + side * ENDS_REACH * turn.sin())
                };
                shapes.extend((0..PIECES).map(|i| segment(along(i), along(i + 1), width, colour)));
                // It lands on the axis, so its head points there.
                for arm in [-1.0, 1.0] {
                    let back = Point::new(to.x + arm * LINE.arrow_head * 0.6, lane + side * LINE.arrow_head * 0.6);
                    shapes.push(segment(back, Point::new(to.x, lane), width, colour));
                }
            }
            ZoneEnds::TurnBack => {
                let far = lane + side * ENDS_REACH * 0.7;
                let start = from.x + (to.x - from.x) * 0.7;
                let turn = from.x + out * width * 2.0;
                let corners = [
                    Point::new(start, lane),
                    Point::new(turn, lane),
                    Point::new(turn, far),
                    Point::new(start, far),
                ];
                shapes.extend(corners.windows(2).map(|pair| segment(pair[0], pair[1], width, colour)));
                for arm in [-1.0, 1.0] {
                    let back = Point::new(start + out * LINE.arrow_head * 0.6, far + arm * LINE.arrow_head * 0.6);
                    shapes.push(segment(back, corners[3], width, colour));
                }
            }
        }
    }
}

/// The live marks, for the overlay: each arrow, link, and dot, and the
/// marker a value past a ruler's end draws there. At the Reduced step
/// (`full` false) only the main mark, the output's dot (rule 7).
///
/// Marks read apart by form as well as colour (WCAG 2.2, SC 1.4.1; #947
/// fixes, items 3, 6, 7, and 21): a second input's dot is a hollow ring,
/// drawn under the first input's, so a shared place stays legible; the
/// output's dot is larger and ringed; B's arrow walks one lane above A's,
/// so a B that walks back is never hidden under A; a value past an end
/// draws its marker below the axis, apart from a walk's head above it; and
/// an arrow shorter than its head keeps a stub, so it never vanishes.
pub(crate) fn marks(
    layout: &FaceLayout,
    picture: &LinePicture,
    marks: &[LineMark],
    full: bool,
    style: &Style,
) -> Vec<Shape> {
    let line = &LINE;
    let mut shapes = Vec::new();
    // Arrows walk just above the axis, so they never hide a dot on it; a
    // second input's one lane higher.
    let lane = line.dot;
    let shown = |mark: &&LineMark| {
        mark.at.is_finite()
            && if full {
                !(mark.main && picture.dot_is_handle)
            } else {
                mark.main
            }
    };
    // The second input first, so the first draws over it.
    let mut order: Vec<&LineMark> = marks.iter().filter(shown).collect();
    order.sort_by_key(|mark| !mark.second);
    for mark in order {
        let ruler = usize::from(mark.ruler);
        let colour = if picture.ends.is_some() && !mark.main {
            // What comes in is quiet beside the phase that goes out.
            style.surfaces.text_dim
        } else if mark.second && mark.role == SignalRole::Modulation {
            style.roles.modulation_text
        } else {
            style.signal(mark.role)
        };
        let at = point(layout, picture, ruler, mark.at);
        match mark.kind {
            MarkKind::Dot if mark.main => {
                // The result: a ring in its colour round a filled dot.
                let ring = line.output_dot;
                shapes.push(round(at, ring, style.surfaces.face_well, colour, line.tick_width));
                shapes.push(round(at, line.dot, colour, Color::TRANSPARENT, 0.0));
            }
            MarkKind::Dot if mark.second => {
                shapes.push(round(at, line.dot, style.surfaces.face_well, colour, line.tick_width));
            }
            MarkKind::Dot => shapes.push(round(at, line.dot, colour, Color::TRANSPARENT, 0.0)),
            MarkKind::Arrow { from } => {
                let lift = if mark.second { 2.0 * lane } else { lane };
                let tail = point(layout, picture, ruler, from);
                let (tail, tip) = (Point::new(tail.x, tail.y - lift), Point::new(at.x, at.y - lift));
                if (tip.x - tail.x).abs() > line.arrow_head {
                    if mark.second {
                        dashed(tail, tip, line.dash, line.arrow_width, colour, &mut shapes);
                    } else {
                        shapes.push(segment(tail, tip, line.arrow_width, colour));
                    }
                    head(tip, (tip.x - tail.x).signum(), colour, &mut shapes);
                } else {
                    // Too short for its head: a stub across its lane.
                    let half = line.arrow_head * 0.5;
                    shapes.push(segment(
                        Point::new(tip.x, tip.y - half),
                        Point::new(tip.x, tip.y + half),
                        line.arrow_width,
                        colour,
                    ));
                }
            }
            MarkKind::Raised => {
                let over = Point::new(at.x, at.y - RAISED);
                shapes.push(round(over, line.dot, style.surfaces.face_well, colour, line.tick_width));
            }
            MarkKind::Drop { from } => {
                let start = point(layout, picture, ruler, from);
                let over = Point::new(start.x, start.y - RAISED);
                shapes.push(segment(over, at, line.tick_width, colour));
            }
            MarkKind::Threshold => {
                let ticks = picture.rulers.get(ruler).into_iter().flat_map(|ruler| &ruler.ticks);
                let clear = |tick: &Tick| (point(layout, picture, ruler, tick.at).x - at.x).abs() > line.threshold_gap;
                if ticks.into_iter().all(clear) {
                    let size = Size::new(line.tick_width, TICK);
                    let from = Point::new(at.x - size.width * 0.5, at.y - size.height);
                    let bar = Rect::new(from, size);
                    shapes.push(Shape::new(bar, 0.0, style.surfaces.text_dim, Color::TRANSPARENT, 0.0));
                }
            }
            MarkKind::Small => {
                shapes.push(round(at, line.small_dot, colour, Color::TRANSPARENT, 0.0));
            }
            MarkKind::Link { from } => {
                let start = point(layout, picture, 0, from);
                shapes.push(segment(start, at, line.tick_width, colour));
            }
        }
        if let Some(end) = mark.past {
            let direction = match end {
                End::Low => -1.0,
                End::High => 1.0,
            };
            // Below the axis, past the end: apart from a walk's head, and
            // clear of the edge of the well as it is drawn.
            let (well, inset) = (layout.well(), line.arrow_width * 0.5 + line.tick_width);
            let out = at.x + direction * line.arrow_head * 2.0;
            let mut x = out.clamp(well.x + inset, (well.x + well.width - inset).max(well.x + inset));
            // A handle that hangs there keeps its place: the arrow stands
            // on its inner side.
            let room = HANDLE_SIZE * 0.5 + style.faces.handle.gap + inset;
            let raised = mark.kind == MarkKind::Raised;
            if !raised
                && let Some(handle) =
                    hanging(layout, picture, ruler).find(|handle| (handle - x).abs() < room + line.arrow_head)
            {
                x = handle - direction * room;
            }
            // Under the output's ring, or as low as the well has room.
            let under = at.y + line.output_dot * 0.5 + inset + line.arrow_head;
            let lowest = well.y + well.height - inset - line.arrow_head;
            let tip = if raised {
                // A raised dot stands over the end itself, so its arrow is
                // beside it on the inner side, as for a handle.
                let beside = line.dot * 0.5 + style.faces.handle.gap + line.arrow_width * 0.5;
                Point::new(at.x - direction * beside, at.y - RAISED)
            } else {
                Point::new(x, under.min(lowest))
            };
            head(tip, direction, colour, &mut shapes);
        }
    }
    shapes
}

/// A round mark of side `side` at `at`, filled, with an edge.
fn round(at: Point, side: f32, fill: Color, edge: Color, edge_width: f32) -> Shape {
    Shape::new(
        Rect::new(Point::new(at.x - side * 0.5, at.y - side * 0.5), Size::new(side, side)),
        side * 0.5,
        fill,
        edge,
        edge_width,
    )
}

/// Where the "voice 1" label sits: its centre, in the tick labels' row
/// under the axis, beside the output's dot, a label gap from it. It takes
/// the side away from the nearest handle first, or with no handle the side
/// with more room, if the label fits there inside the ruler and clear of
/// both end labels. With neither side free it sits at the place nearest the
/// dot that is, and with no such place it is not drawn. Below the axis it
/// meets no arrow, which walks above it. An inner tick label it would cover
/// is hidden; an end label, the range, never is ([`shown_tick_labels`];
/// module-faces.md, One voice; #947 Checkpoint B review, item 6).
pub fn voice_label(layout: &FaceLayout, picture: &LinePicture, marks: &[LineMark]) -> Option<Point> {
    let out = marks.iter().find(|mark| mark.main && mark.at.is_finite())?;
    let ruler = usize::from(out.ruler);
    let at = point(layout, picture, ruler, out.at);
    let size = crate::tile_text::LABEL_SIZE;
    let half = crate::scene::text_width(VOICE_ONE, size) * 0.5;
    let reach = LINE.output_dot * 0.5 + label_gap() + half;
    // Where the label's centre may be: inside the ruler, and a label gap
    // clear of each end label.
    let (start, finish) = (
        point(layout, picture, ruler, 0.0).x,
        point(layout, picture, ruler, 1.0).x,
    );
    let (mut low, mut high) = (start + half, finish - half);
    for (text, anchor, end) in labels(layout, picture) {
        if !end || (anchor.y - label_row(picture, at)).abs() >= size {
            continue;
        }
        let clear = crate::scene::text_width(text, size) * 0.5 + label_gap() + half;
        if anchor.x < (start + finish) * 0.5 {
            low = low.max(anchor.x + clear);
        } else {
            high = high.min(anchor.x - clear);
        }
    }
    if low > high {
        return None;
    }
    let nearest_handle = hanging(layout, picture, ruler).min_by(|a, b| (a - at.x).abs().total_cmp(&(b - at.x).abs()));
    let right_first = match nearest_handle {
        Some(handle) => handle <= at.x,
        None => out.at <= 0.5,
    };
    let sides = if right_first {
        [at.x + reach, at.x - reach]
    } else {
        [at.x - reach, at.x + reach]
    };
    // The handles hang in the same row, so the label keeps clear of them
    // too: with no room beside the dot, on the other side of a handle.
    let apart = half + label_gap() + HANDLE_SIZE * 0.5;
    let clear = |x: &f32| {
        (low..=high).contains(x) && hanging(layout, picture, ruler).all(|handle| (handle - x).abs() >= apart - 1e-3)
    };
    let nearest = at.x.clamp(low, high);
    let past = hanging(layout, picture, ruler).flat_map(|handle| [handle - apart, handle + apart]);
    let x = sides.into_iter().chain([nearest]).chain(past).find(clear)?;
    Some(Point::new(x, label_row(picture, at)))
}

/// Where across the handles hang in the label row of ruler `ruler`: the
/// offset's, or the two ends of its band.
fn hanging(layout: &FaceLayout, picture: &LinePicture, ruler: usize) -> impl Iterator<Item = f32> {
    let offset = picture.offset.filter(|(on, _)| usize::from(*on) == ruler);
    let band = picture.bands.get(ruler).copied();
    offset
        .map(|(_, [_, to])| to)
        .into_iter()
        .chain(band.into_iter().flatten())
        .map(move |at| point(layout, picture, ruler, at).x)
}

/// Whether a handle hangs over the tick label `width` wide centred at
/// `anchor`, or closer to it than a label gap.
fn under_handle(layout: &FaceLayout, picture: &LinePicture, anchor: Point, width: f32) -> bool {
    let reach = (width + HANDLE_SIZE) * 0.5 + label_gap();
    (0..picture.rulers.len()).any(|ruler| {
        let row = label_row(picture, point(layout, picture, ruler, 0.0));
        (anchor.y - row).abs() < crate::tile_text::LABEL_SIZE
            && hanging(layout, picture, ruler).any(|x| (anchor.x - x).abs() < reach)
    })
}

/// The least room between two labels in a row: half the label size, about
/// a space, so "voice 1" and a number never read as one word.
fn label_gap() -> f32 {
    crate::tile_text::LABEL_SIZE * 0.5
}

/// The tick labels that show: all of them, but
///
/// - an inner one that would come closer than a label gap to the "voice 1"
///   label at `voice` (navigator, #947 Checkpoint B: "voice 1 0" read as
///   "voice 10"); an end label, the range, never gives way to it;
/// - any one, an end label too, that a dot of `marks` or the link from the
///   input's dot covers: its centre within one label width of the dot's,
///   or of where the link crosses its row, or the mark's round closer than
///   a label gap to its box. The dot's place stands for it
///   (D3a look review, navigator, 2026-12-06). With marks
///   at a zone's ends the row is below them, clear of every dot, so there
///   each label stands still;
/// - any one a handle hangs over, in the same way: the offset's, or a
///   band's end. The handle's place stands for it.
pub fn shown_tick_labels<'a>(
    layout: &'a FaceLayout,
    picture: &'a LinePicture,
    voice: Option<Point>,
    marks: &'a [LineMark],
) -> impl Iterator<Item = (&'a str, Point)> + 'a {
    let size = crate::tile_text::LABEL_SIZE;
    let half = crate::scene::text_width(VOICE_ONE, size) * 0.5;
    labels(layout, picture)
        .filter(move |(text, anchor, end)| {
            *end || voice.is_none_or(|voice| {
                let apart = (anchor.x - voice.x).abs() - crate::scene::text_width(text, size) * 0.5 - half;
                (anchor.y - voice.y).abs() >= size || apart >= label_gap()
            })
        })
        .filter(move |(text, anchor, _)| {
            let width = crate::scene::text_width(text, size);
            !covers(layout, picture, marks, *anchor, width) && !under_handle(layout, picture, *anchor, width)
        })
        .map(|(text, anchor, _)| (text, anchor))
}

/// Whether a dot of `marks`, or a link's line, lies on the tick label
/// `width` wide centred at `anchor`: in its row, its centre within one
/// label width of the label's, or the mark's round (the output's ring, an
/// input's dot) closer than a label gap to the label's box.
fn covers(layout: &FaceLayout, picture: &LinePicture, marks: &[LineMark], anchor: Point, width: f32) -> bool {
    if picture.ends.is_some() {
        return false;
    }
    let size = crate::tile_text::LABEL_SIZE;
    // One label width, or a label gap clear of the mark's round: a short
    // end label such as "1" moves in from the end by more than its width.
    // The output's round is its ring; an input's, its dot; a link's line
    // has the dot's width.
    let reach = |side: f32| width.max(width * 0.5 + side * 0.5 + label_gap());
    marks.iter().filter(|mark| mark.at.is_finite()).any(|mark| {
        let at = point(layout, picture, usize::from(mark.ruler), mark.at);
        let side = if mark.main { LINE.output_dot } else { LINE.dot };
        let near = |x: f32, row: f32| (anchor.y - row).abs() < size && (anchor.x - x).abs() < reach(side);
        match mark.kind {
            MarkKind::Dot => near(at.x, label_row(picture, at)),
            MarkKind::Link { from } if from.is_finite() => {
                // The input's end, and where the line crosses the row of
                // labels under the input's ruler.
                let start = point(layout, picture, 0, from);
                let row = label_row(picture, start);
                let crossing = if at.y > start.y {
                    let along = ((row - start.y) / (at.y - start.y)).clamp(0.0, 1.0);
                    start.x + (at.x - start.x) * along
                } else {
                    start.x
                };
                near(start.x, row) || near(crossing, row)
            }
            _ => false,
        }
    })
}

/// The lowest a still mark of the plot may reach: the end of the lowest
/// ruler's ticks, over their labels.
fn floor(layout: &FaceLayout, picture: &LinePicture) -> f32 {
    let last = picture.rulers.len().saturating_sub(1);
    point(layout, picture, last, 0.0).y + TICK
}

/// The y of the tick labels' row under an axis point `at`: under the ticks,
/// or under the marks at a zone's low end.
fn label_row(picture: &LinePicture, at: Point) -> f32 {
    let marks = if picture.ends.is_some() {
        ENDS_LANE + ENDS_REACH
    } else {
        TICK
    };
    at.y + marks + crate::tile_text::LABEL_SIZE * 0.6
}

/// A dashed line from `from` to `to`, `width` wide: a second input's arrow
/// (G24), and the lines between two bands. Each dash's round ends reach half
/// the width past it.
fn dashed(from: Point, to: Point, [dash, gap]: [f32; 2], width: f32, colour: Color, shapes: &mut Vec<Shape>) {
    let delta = to - from;
    let length = delta.x.hypot(delta.y);
    if length <= 0.0 || dash <= 0.0 {
        return;
    }
    let step = (delta.x / length, delta.y / length);
    let mut along = 0.0;
    while along < length {
        let end = (along + dash).min(length);
        let a = Point::new(from.x + step.0 * along, from.y + step.1 * along);
        let b = Point::new(from.x + step.0 * end, from.y + step.1 * end);
        shapes.push(segment(a, b, width, colour));
        along += dash + gap;
    }
}

/// Where each tick's label sits: under its tick, centred, in world units,
/// with its text, for the paint list. A label near an end moves in until
/// its box lies an arrow's width inside the ruler's span, so it never meets
/// the arrow a value past that end draws there, nor a link line at the end
/// (navigator, #947 Checkpoint A; Checkpoint B review, item 16).
pub fn tick_labels<'a>(
    layout: &'a FaceLayout,
    picture: &'a LinePicture,
) -> impl Iterator<Item = (&'a str, Point)> + 'a {
    labels(layout, picture).map(|(text, anchor, _)| (text, anchor))
}

/// Each tick label's text and place, as [`tick_labels`] gives them, and
/// whether it is at an end of its ruler: one of the two that say its range.
fn labels<'a>(layout: &'a FaceLayout, picture: &'a LinePicture) -> impl Iterator<Item = (&'a str, Point, bool)> + 'a {
    picture.rulers.iter().enumerate().flat_map(move |(index, ruler)| {
        let (left, right) = (
            point(layout, picture, index, 0.0).x,
            point(layout, picture, index, 1.0).x,
        );
        let ticks = &ruler.ticks;
        // A ruler whose two ends are one value says it once, centred (D3a
        // look review, navigator, 2026-12-06): its first and last labels
        // read the same. Any other label a ruler repeats is dropped where
        // it comes again, and the first stays in its place.
        let mut labelled = ticks.iter().filter(|tick| !tick.label.is_empty());
        let first = labelled.next().map(|tick| tick.label.as_str());
        let last = labelled.next_back().map(|tick| tick.label.as_str());
        let equal_ends = first.is_some() && first == last;
        ticks
            .iter()
            .enumerate()
            .filter(|(_, tick)| !tick.label.is_empty())
            .filter(|(n, tick)| !ticks[..*n].iter().any(|before| before.label == tick.label))
            .map(move |(_, tick)| {
                let at = point(layout, picture, index, tick.at);
                let half = crate::scene::text_width(&tick.label, crate::tile_text::LABEL_SIZE) * 0.5;
                // Room at each end for a link line or an end arrow there.
                let inset = LINE.arrow_width;
                let once = equal_ends && Some(tick.label.as_str()) == first;
                let x = if !once && right - left > 2.0 * (half + inset) {
                    at.x.clamp(left + half + inset, right - half - inset)
                } else {
                    (left + right) * 0.5
                };
                let end = tick.at <= 0.0 || tick.at >= 1.0;
                (tick.label.as_str(), Point::new(x, label_row(picture, at)), end)
            })
    })
}

#[cfg(test)]
mod tests;
