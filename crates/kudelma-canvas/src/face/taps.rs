//! The taps face (module-faces.md, The taps face): stems on a fixed
//! logarithmic time axis, for when a sound comes back and how loud.
//!
//! The app gives what it shows as plain data, as for every face: the axis's
//! end labels, its decade ticks, and the stems, each already placed on the
//! axis from 0 at its start to 1 at its end. The module's own function gives
//! the stems, so the canvas only draws them. They are the still picture, in
//! the control buffer, built on change: a taps face takes no part of the
//! frame budget (module-faces.md, Drawing).

use super::handle::Outline;
use super::number_line::{End, head};
use super::{FaceLayout, HandlePlace};
use crate::trace::Segment;
use kudelma_style::{DARK, FaceLine, FaceTaps, SignalRole, Style};
use kudelma_ui::paint::Shape;
use kudelma_ui_core::{Color, Point, Rect, Size};

/// The axis and its ticks are the number line's: layout, read from `DARK`.
const LINE: FaceLine = DARK.faces.line;
/// The stems' width and the labels' room: layout.
const TAPS: FaceTaps = DARK.faces.taps;

/// The height of the row under the axis that holds its ticks and their
/// labels: layout, so the plot keeps room for them.
pub const LABEL_BAND: f32 = LINE.tick + crate::tile_text::LABEL_SIZE * super::LINE_HEIGHT;

/// The still picture of a taps face, from the module's own function: built
/// on change, never per frame.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct EchoPicture {
    /// The axis's end labels, fixed strings such as "0.1 ms" and "2 s":
    /// what the axis spans, not a knob's text.
    pub ends: [String; 2],
    /// A tick at each power of ten of a second inside the axis.
    pub decades: Vec<Decade>,
    /// The echoes, in time order.
    pub stems: Vec<EchoStem>,
    /// The beat ticks' places along the axis, from the shortest note: each
    /// power of two of the beat from 1/16 to a whole note, and 1 bar, at
    /// the tempo, inside the axis. Empty on a face with no tempo.
    pub beats: Vec<f32>,
    /// The handle drawn as the hollow mark, by its place in the face's
    /// handles: a ring with an empty centre and a dashed guide down to the
    /// axis.
    pub hollow: Option<usize>,
    /// For each handle, in the face's order, the end of the axis its value
    /// is past, if it is: it sits at that end with an arrow pointing out.
    pub past: Vec<Option<End>>,
    /// The index in `stems` of the first echo, the first stem after time
    /// 0: 1 on the All-Pass when it draws its stem at 0, else 0. The
    /// Reduced step keeps it, so a face still says its time.
    pub first_echo: usize,
    /// A falling envelope after the stems, as the Reverb's tail; `None`
    /// on a face of echoes alone.
    pub tail: Option<EchoTail>,
    /// The level at the axis, as "−60 dB", on a face whose heights are in
    /// dB, as the Reverb's: drawn small and dim at the plot's bottom left,
    /// the one sign that its heights are not linear as the Delay's are.
    pub floor: Option<String>,
    /// The tail at the values the module plays now, while a parameter is
    /// modulated: its points, as [`EchoTail::points`], drawn dashed over
    /// the solid tail. Empty draws none (reverb.md, The taps face).
    pub live: Vec<[f32; 2]>,
}

/// A tail on a taps face: its line from full level to -60 dB, and how far
/// along it the high frequencies last (reverb.md, The Taps face for the
/// Reverb).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct EchoTail {
    /// Its points, in time order: each one's place along the axis, from 0
    /// to 1, and its height, from 1 at full level to 0 at -60 dB.
    pub points: Vec<[f32; 2]>,
    /// The share of the tail, from its start, drawn bright: after it the
    /// line fades to the face dim token by its end, as Damping makes the
    /// high frequencies die first. 1 for no damping.
    pub bright: f32,
}

/// Where a taps face's bright edge runs down its tail now: the share of
/// the tail from its start, or `None` while none runs (reverb.md, The
/// running edge). The overlay draws it, so a running edge builds no tile
/// again.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct TapsLive {
    /// The edge's share of the tail, from 0 at its start to 1 at its end.
    pub edge: Option<f32>,
    /// With reduced motion, in place of the edge: true while sound comes
    /// in, when the tail's first tenth is white, on and off at most every
    /// 250 ms as a light holds (reverb.md, The running edge).
    pub glow: bool,
}

impl TapsLive {
    /// True while anything is drawn: at rest the face asks for no frames.
    pub fn shows(&self) -> bool {
        self.edge.is_some() || self.glow
    }
}

/// The share of the tail's drawn length over which its colour turns from
/// the audio colour to the dim token, past the bright share.
const FADE_SPAN: f32 = 0.15;

/// The share of the tail, from its start, that glows with reduced motion.
const GLOW_SHARE: f32 = 0.1;

/// The glow's dots stand this share of their width apart, so they join
/// into one solid segment.
const GLOW_STEP: f32 = 0.4;

/// A colour `share` of the way from `from` to `to`: both style tokens, so
/// every colour between them keeps their contrast on the well.
fn between(from: Color, to: Color, share: f32) -> Color {
    let share = share.clamp(0.0, 1.0);
    let mix = |a: f32, b: f32| a + (b - a) * share;
    Color {
        r: mix(from.r, to.r),
        g: mix(from.g, to.g),
        b: mix(from.b, to.b),
        a: mix(from.a, to.a),
    }
}

/// The tail's colour `along` its drawn length, from 0 to 1: the audio
/// colour up to `bright`, then a short smooth fade, [`FADE_SPAN`] of the
/// length, to the dim token, which holds to the end. So Damping 40% dims
/// the last 40% of the line, and 100% dims all of it (module designer,
/// 2026-12-20).
fn tail_colour(style: &Style, bright: f32, along: f32) -> Color {
    let fade = ((along - bright) / FADE_SPAN).clamp(0.0, 1.0);
    between(style.signal(SignalRole::Audio), style.surfaces.text_dim, fade)
}

/// A tail's point at `x` across and `level` from 0 to 1, placed on the
/// face: full level stands where a handle at full level does, one handle
/// radius under the plot's top, so the Pre-delay handle sits on the tail's
/// first point (reverb.md, The taps face).
fn tail_at(layout: &FaceLayout, x: f32, level: f32) -> Point {
    let top = handle_centre(
        layout,
        HandlePlace {
            x,
            y: 1.0,
            shown: true,
            lifted: false,
        },
    )
    .y;
    let axis = axis_y(layout);
    Point::new(layout.at(x, 0.0).x, axis - (axis - top) * level.clamp(0.0, 1.0))
}

/// The point on `tail` at `share` of its length, by its points' order,
/// placed on the face.
fn tail_point(layout: &FaceLayout, tail: &EchoTail, share: f32) -> Option<Point> {
    let last = tail.points.len().checked_sub(1)?;
    let at = share.clamp(0.0, 1.0) * last as f32;
    let i = (at.floor() as usize).min(last.saturating_sub(1));
    let (a, b) = (tail.points[i], tail.points[(i + 1).min(last)]);
    let t = at - i as f32;
    let x = a[0] + (b[0] - a[0]) * t;
    let y = a[1] + (b[1] - a[1]) * t;
    Some(tail_at(layout, x, y))
}

/// The tail placed on the face, with each point's drawn length from the
/// start, in px: the time axis is a log scale, so a share of the tail's
/// time is not a share of what the player sees.
fn tail_path(layout: &FaceLayout, tail: &EchoTail) -> (Vec<Point>, Vec<f32>) {
    let points: Vec<Point> = tail.points.iter().map(|p| tail_at(layout, p[0], p[1])).collect();
    let mut lengths = Vec::with_capacity(points.len());
    let mut total = 0.0;
    for (i, point) in points.iter().enumerate() {
        if i > 0 {
            total += (point.x - points[i - 1].x).hypot(point.y - points[i - 1].y);
        }
        lengths.push(total);
    }
    (points, lengths)
}

/// The tail as solid pieces, each in its colour by its share of the drawn
/// length, in the line buffer: part of the still picture, built on change.
/// So Damping 40% dims the last 40% of the line the player sees
/// (reverb.md, The taps face).
fn tail_lines(layout: &FaceLayout, tail: &EchoTail, style: &Style, out: &mut super::Picture<'_>) {
    let (points, lengths) = tail_path(layout, tail);
    let total = lengths.last().copied().unwrap_or(0.0).max(f32::EPSILON);
    let (width, min_px) = (TAPS.fall_width, style.canvas.trace.min_px);
    for (i, pair) in points.windows(2).enumerate() {
        let middle = (lengths[i] + lengths[i + 1]) * 0.5 / total;
        let colour = tail_colour(style, tail.bright, middle);
        out.lines.push(Segment::with_width(
            pair[0],
            pair[1],
            colour,
            layout.area,
            width,
            min_px,
        ));
    }
}

/// The tail at the modulated values, `points`, dashed in the assignment
/// colour over the solid tail, as a contour's modulated curve is
/// (reverb.md, The taps face).
fn live_tail(layout: &FaceLayout, points: &[[f32; 2]], style: &Style, out: &mut super::Picture<'_>) {
    let points: Vec<Point> = points.iter().map(|p| tail_at(layout, p[0], p[1])).collect();
    let (colour, width) = (style.roles.assignment, style.canvas.controls.live_shape_line);
    let min_px = style.canvas.trace.min_px;
    out.lines.extend(
        crate::controls::live_dashes(&points, style)
            .into_iter()
            .map(|(from, to)| Segment::with_width(from, to, colour, layout.area, width, min_px)),
    );
}

/// The point at `px` of drawn length from the tail's start.
fn at_length(points: &[Point], lengths: &[f32], px: f32) -> Option<Point> {
    let i = lengths.iter().rposition(|l| *l <= px)?;
    let (a, b) = (points[i], *points.get(i + 1)?);
    let span = (lengths[i + 1] - lengths[i]).max(f32::EPSILON);
    let t = ((px - lengths[i]) / span).clamp(0.0, 1.0);
    Some(Point::new(a.x + (b.x - a.x) * t, a.y + (b.y - a.y) * t))
}

/// The live mark: a white dot where the edge runs on the tail, ringed in
/// the well's colour so it reads over the line, as a contour's voice dot.
pub(crate) fn marks(layout: &FaceLayout, picture: &EchoPicture, live: &TapsLive, style: &Style) -> Vec<Shape> {
    let Some(tail) = &picture.tail else {
        return Vec::new();
    };
    if live.glow {
        // The first tenth of the drawn tail in white, as one solid
        // segment over the line: round dots as wide as the line, set close
        // enough that they join, with nothing moving.
        let size = TAPS.fall_width * 2.0;
        let (points, lengths) = tail_path(layout, tail);
        let reach = lengths.last().copied().unwrap_or(0.0) * GLOW_SHARE;
        let count = (reach / (size * GLOW_STEP)).ceil().max(1.0) as usize;
        return (0..=count)
            .filter_map(|i| at_length(&points, &lengths, reach * i as f32 / count as f32))
            .map(|centre| {
                Shape::new(
                    Rect::new(
                        Point::new(centre.x - size * 0.5, centre.y - size * 0.5),
                        Size::new(size, size),
                    ),
                    size * 0.5,
                    style.faces.now,
                    style.faces.now,
                    0.0,
                )
            })
            .collect();
    }
    let Some(edge) = live.edge else {
        return Vec::new();
    };
    let Some(centre) = tail_point(layout, tail, edge) else {
        return Vec::new();
    };
    let size = style.faces.contour.dot;
    vec![Shape::new(
        Rect::new(
            Point::new(centre.x - size * 0.5, centre.y - size * 0.5),
            Size::new(size, size),
        ),
        size * 0.5,
        style.faces.now,
        style.surfaces.face_well,
        style.faces.contour.dot_edge,
    )]
}

/// A decade tick: its place on the axis and the label it takes where there
/// is room for it.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Decade {
    /// Its place, from 0 at the axis start to 1 at its end.
    pub at: f32,
    /// Its label, such as "10 ms".
    pub label: String,
}

/// One echo, placed on the axis.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct EchoStem {
    /// Its place, from 0 at the axis start to 1 at its end; a time past an
    /// end sits at that end.
    pub at: f32,
    /// Its level, linear, from 0 at the axis to 1 at the plot's top.
    pub level: f32,
    /// True for a later repeat, drawn in `text_dim`.
    pub faded: bool,
    /// True when a handle sits on it: it never merges into the falling
    /// line.
    pub holds_handle: bool,
}

/// The most stems a face draws; the rest are the falling line, so the
/// picture costs the same at every feedback (module-faces.md, Close stems
/// merge): behaviour, not style.
pub const MAX_STEMS: usize = 64;

/// True for a signed taps face, whose stems can hang below its axis.
fn signed(layout: &FaceLayout) -> bool {
    matches!(layout.archetype, super::Archetype::Taps { signed: true, .. })
}

/// The y of the axis: the plot's bottom, or its middle on a signed face,
/// at every setting, so the picture does not jump when a level changes
/// sign. The stems stand on it, and its ticks hang under it.
pub fn axis_y(layout: &FaceLayout) -> f32 {
    let share = if signed(layout) { 0.5 } else { 1.0 };
    layout.plot.y + layout.plot.height * share
}

/// The bottom of the plot, under which the labels hang in [`LABEL_BAND`],
/// whichever place the axis has.
fn plot_bottom(layout: &FaceLayout) -> f32 {
    layout.plot.y + layout.plot.height
}

/// Where a level sits on the plot, from 0 at its bottom to 1 at its top:
/// its size above the axis at the bottom, or, on a signed face, above or
/// below the axis at the middle, with 1 at the top and -1 at the bottom.
fn height(layout: &FaceLayout, level: f32) -> f32 {
    if signed(layout) {
        0.5 + 0.5 * level.clamp(-1.0, 1.0)
    } else {
        level.abs()
    }
}

/// A handle's centre on a taps face: at its place on the axes, kept one
/// handle radius inside the plot's part above the axis, so it stays clear
/// of the axis and its ticks and of the plot's top edge. The stems keep
/// their true heights (module-faces.md, Every handle stays inside the
/// plot).
pub fn handle_centre(layout: &FaceLayout, place: HandlePlace) -> Point {
    let at = layout.at(place.x, height(layout, place.y));
    let radius = super::HANDLE_SIZE * 0.5;
    let (top, bottom) = (layout.plot.y + radius, axis_y(layout) - radius);
    Point::new(
        at.x,
        if top <= bottom {
            at.y.clamp(top, bottom)
        } else {
            (top + bottom) * 0.5
        },
    )
}

/// A beat tick's length: half a decade tick's, so the two time marks
/// below the axis differ by their length, and only a decade has a label.
pub const BEAT_TICK: f32 = TAPS.beat_tick;

/// The x of each beat tick drawn: each at least `beat_gap` from the one
/// drawn before it, so the long notes near the axis end do not crowd
/// (module-faces.md, The taps face, Beat ticks).
pub fn beat_ticks(layout: &FaceLayout, beats: &[f32]) -> Vec<f32> {
    let mut drawn: Vec<f32> = Vec::new();
    for &at in beats {
        let x = layout.at(at, 0.0).x;
        if drawn.last().is_none_or(|last| x - last >= TAPS.beat_gap) {
            drawn.push(x);
        }
    }
    drawn
}

/// A rectangle from `x - width / 2` to `x + width / 2`, `from` down to `to`.
fn upright(x: f32, from: f32, to: f32, width: f32, colour: Color) -> Shape {
    let (top, bottom) = (from.min(to), from.max(to));
    Shape::new(
        Rect::new(Point::new(x - width * 0.5, top), Size::new(width, bottom - top)),
        0.0,
        colour,
        Color::TRANSPARENT,
        0.0,
    )
}

/// Which stems are drawn: each holding a handle, and each other whose
/// neighbours on both sides are at least [`FaceTaps::stem_gap`] away, up
/// to [`MAX_STEMS`]. The rest merge into the falling line. The gaps are in
/// world units, so the same stems merge at every zoom.
pub fn drawn_stems(layout: &FaceLayout, stems: &[EchoStem]) -> Vec<bool> {
    let xs: Vec<f32> = stems.iter().map(|stem| layout.at(stem.at, 0.0).x).collect();
    let mut count = 0;
    (0..stems.len())
        .map(|i| {
            let apart = |j: usize| (xs[i] - xs[j]).abs() >= TAPS.stem_gap;
            let alone = (i == 0 || apart(i - 1)) && (i + 1 == stems.len() || apart(i + 1));
            let drawn = stems[i].holds_handle || (alone && count < MAX_STEMS);
            count += usize::from(drawn);
            drawn
        })
        .collect()
}

/// The still picture, into the control buffer: under the stems, the bands,
/// the axis, and its decade ticks; the stems that stay apart, a negative
/// one hollow and below the axis; each run of merged stems as a dashed
/// falling line through their sizes, above the axis, and a cap at the last
/// echo; and over all, the shown handles. At the Reduced step (`full`
/// false) the axis and the first echo, with the All-Pass's stem at 0
/// before it, which shows the sign (rule 7).
pub(crate) fn build(
    layout: &FaceLayout,
    picture: &EchoPicture,
    handles: &[HandlePlace],
    bands: &[[f32; 2]],
    full: bool,
    style: &Style,
    out: &mut super::Picture<'_>,
) {
    let plot = layout.plot;
    let axis = axis_y(layout);
    let shapes = &mut *out.shapes;
    if full {
        super::band_shapes(layout, bands, style, shapes);
    }
    shapes.push(Shape::new(
        Rect::new(
            Point::new(plot.x, axis - LINE.axis_width * 0.5),
            Size::new(plot.width, LINE.axis_width),
        ),
        0.0,
        style.faces.line.axis,
        Color::TRANSPARENT,
        0.0,
    ));
    for decade in picture.decades.iter().filter(|_| full) {
        let x = layout.at(decade.at, 0.0).x;
        shapes.push(upright(
            x,
            axis,
            axis + LINE.tick,
            LINE.tick_width,
            style.surfaces.text_dim,
        ));
    }
    // The beat ticks hang below the axis beside the decade ticks, half as
    // long: every time mark is below the axis and every echo above it, so
    // a tick never reads as an echo, by its side and not its colour.
    for x in beat_ticks(layout, &picture.beats).into_iter().filter(|_| full) {
        shapes.push(upright(
            x,
            axis,
            axis + BEAT_TICK,
            LINE.tick_width,
            style.surfaces.text_dim,
        ));
    }
    let colour = |stem: &EchoStem| {
        if stem.faded {
            style.surfaces.text_dim
        } else {
            style.signal(SignalRole::Audio)
        }
    };
    let drawn = if full {
        drawn_stems(layout, &picture.stems)
    } else {
        (0..picture.stems.len())
            .map(|i| i == 0 || i == picture.first_echo)
            .collect()
    };
    for (stem, _) in picture.stems.iter().zip(&drawn).filter(|(_, drawn)| **drawn) {
        let top = layout.at(stem.at, height(layout, stem.level));
        if stem.level < 0.0 && signed(layout) {
            let width = TAPS.hollow_width;
            shapes.push(Shape::new(
                Rect::new(Point::new(top.x - width * 0.5, axis), Size::new(width, top.y - axis)),
                0.0,
                Color::TRANSPARENT,
                colour(stem),
                TAPS.hollow_edge,
            ));
        } else {
            shapes.push(upright(top.x, axis, top.y, TAPS.stem_width, colour(stem)));
        }
    }
    if full {
        falling_line(layout, picture, &drawn, style, out);
    }
    // The tail is the main mark, so it shows at the Reduced step too.
    if let Some(tail) = &picture.tail {
        tail_lines(layout, tail, style, out);
    }
    if full {
        live_tail(layout, &picture.live, style, out);
    }
    for (index, place) in handles.iter().enumerate().filter(|(_, place)| full && place.shown) {
        if picture.hollow == Some(index) {
            // A dashed guide in the dim token from the ring down to the
            // axis: the level the next pass comes back at.
            let centre = handle_centre(layout, *place);
            let pieces = [(
                Point::new(centre.x, centre.y + super::HANDLE_SIZE * 0.5),
                Point::new(centre.x, axis),
                true,
            )];
            out.lines.extend(
                super::cut(&pieces, &style.faces.curve.lines.dash, LINE.tick_width)
                    .into_iter()
                    .map(|(from, to)| {
                        Segment::with_width(
                            from,
                            to,
                            style.surfaces.text_dim,
                            layout.area,
                            LINE.tick_width,
                            style.canvas.trace.min_px,
                        )
                    }),
            );
        }
        out.over.extend(handle_mark(layout, picture, index, *place, style));
    }
}

/// Handle `index`'s mark at `place`: the orange disc, or the hollow mark's
/// ring with an empty centre; and the end arrow when its value lies past
/// the axis, on the handle's inner side, pointing out, so it stays inside
/// the plot. The overlay draws the hovered or focused handle's again, on
/// top (module-faces.md, Handles that meet).
pub(crate) fn handle_mark(
    layout: &FaceLayout,
    picture: &EchoPicture,
    index: usize,
    place: HandlePlace,
    style: &Style,
) -> Vec<Shape> {
    let centre = layout.handle_centre(place);
    let side = super::HANDLE_SIZE;
    let dot = Outline::dot(layout.handle_rect(place));
    let mut shapes: Vec<Shape> = super::handle::tie(layout, place, style).into_iter().collect();
    if picture.hollow == Some(index) {
        shapes.push(dot.gap(style.surfaces.face_well, style));
        shapes.push(Shape::new(
            dot.rect,
            dot.radius,
            Color::TRANSPARENT,
            style.roles.value,
            TAPS.ring,
        ));
    } else {
        shapes.extend(dot.mark(style.surfaces.face_well, style));
    }
    if let Some(end) = picture.past.get(index).copied().flatten() {
        let direction = match end {
            End::Low => -1.0,
            End::High => 1.0,
        };
        let tip = Point::new(centre.x - direction * (side * 0.5 + LINE.arrow_width), centre.y);
        head(tip, direction, style.roles.value, &mut shapes);
    }
    shapes
}

/// Each run of merged stems as one dashed line through their tops at
/// their sizes, |level|, so it never crosses the axis, in the colour of the
/// run's first stem; and an upright cap at the last merged echo. On the log
/// axis the line is a curve, since each top is at its true place.
fn falling_line(
    layout: &FaceLayout,
    picture: &EchoPicture,
    drawn: &[bool],
    style: &Style,
    out: &mut super::Picture<'_>,
) {
    let top = |stem: &EchoStem| layout.at(stem.at, height(layout, stem.level.abs()));
    let pattern = &style.faces.curve.lines.dash;
    let (width, min_px) = (TAPS.fall_width, style.canvas.trace.min_px);
    let mut last = None;
    let merged: Vec<usize> = (0..picture.stems.len()).filter(|&i| !drawn[i]).collect();
    for run in merged.chunk_by(|a, b| b - a == 1) {
        let stems = run.iter().map(|&i| &picture.stems[i]);
        let colour = if picture.stems[run[0]].faded {
            style.surfaces.text_dim
        } else {
            style.signal(SignalRole::Audio)
        };
        let points: Vec<Point> = stems.map(top).collect();
        let pieces: Vec<(Point, Point, bool)> = points.windows(2).map(|pair| (pair[0], pair[1], true)).collect();
        out.lines.extend(
            super::cut(&pieces, pattern, width)
                .into_iter()
                .map(|(from, to)| Segment::with_width(from, to, colour, layout.area, width, min_px)),
        );
        last = points.last().map(|&at| (at, colour));
    }
    if let Some((at, colour)) = last {
        out.over.push(upright(
            at.x,
            at.y - TAPS.cap * 0.5,
            at.y + TAPS.cap * 0.5,
            width,
            colour,
        ));
    }
}

/// Where a label sits against its anchor.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Side {
    /// Its left edge at the anchor: the axis's start label.
    Start,
    /// Centred on the anchor: a decade label.
    Centre,
    /// Its right edge at the anchor: the axis's end label.
    End,
}

/// The labels under the axis, in world units, each with its text and its
/// side: the two end labels, always, and each decade label whose box lies
/// at least [`FaceTaps::label_room`] from the end labels' and from every
/// decade label already kept, left to right (module-faces.md, Decade
/// ticks).
pub fn labels<'a>(layout: &FaceLayout, picture: &'a EchoPicture) -> Vec<(&'a str, Point, Side)> {
    let size = crate::tile_text::LABEL_SIZE;
    let y = plot_bottom(layout) + LINE.tick + size * super::LINE_HEIGHT * 0.5;
    let (left, right) = (layout.plot.x, layout.plot.x + layout.plot.width);
    let width = |text: &str| crate::scene::text_width(text, size);
    let mut kept: Vec<[f32; 2]> = vec![
        [left, left + width(&picture.ends[0])],
        [right - width(&picture.ends[1]), right],
    ];
    let mut labels = vec![
        (picture.ends[0].as_str(), Point::new(left, y), Side::Start),
        (picture.ends[1].as_str(), Point::new(right, y), Side::End),
    ];
    if let Some(floor) = &picture.floor {
        // Just above the axis, at the plot's left, where the tail ends;
        // left out where a tap stands under it, so no stem cuts its words.
        let above = plot_bottom(layout) - LINE.tick - size * super::LINE_HEIGHT * 0.5;
        let (from, to) = (left + LINE.tick, left + LINE.tick + width(floor));
        let clear = picture.stems.iter().all(|stem| {
            let x = layout.at(stem.at, 0.0).x;
            stem.level <= 0.0 || x + TAPS.label_room < from || x - TAPS.label_room > to
        });
        if clear {
            labels.push((floor.as_str(), Point::new(from, above), Side::Start));
        }
    }
    for decade in &picture.decades {
        let x = layout.at(decade.at, 0.0).x;
        let half = width(&decade.label) * 0.5;
        let room = TAPS.label_room;
        let clear = kept
            .iter()
            .all(|&[from, to]| x + half + room <= from || x - half - room >= to);
        if clear {
            kept.push([x - half, x + half]);
            labels.push((decade.label.as_str(), Point::new(x, y), Side::Centre));
        }
    }
    labels
}

#[cfg(test)]
mod tests;
