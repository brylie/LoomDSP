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
    /// The name of the sound at time 0, beside its stem; `None` on a face
    /// that draws none.
    pub direct: Option<&'static str>,
    /// The band a delay sweeps through; `None` on a face whose delay stands
    /// still.
    pub sweep: Option<EchoSweep>,
    /// The names of a reverb's parts; `None` on a face with no tail.
    pub names: Option<&'static EchoNames>,
    /// For each handle, in the face's order, true for one that only moves
    /// up and down, drawn as a short bar.
    pub bars: Vec<bool>,
}

/// The band a delay sweeps through, placed on the axis (module-faces.md, A
/// sweep on the taps face).
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct EchoSweep {
    /// Its ends, from 0 at the axis start to 1 at its end.
    pub band: [f32; 2],
    /// The level of each copy, which its white stem now stands at.
    pub level: f32,
}

/// What a reverb's parts are called (reverb.md, The names).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EchoNames {
    /// The gap before the first sound comes back.
    pub gap: &'static str,
    /// The stems.
    pub early: &'static str,
    /// The falling line.
    pub tail: &'static str,
    /// The falling line's grey end.
    pub damping: &'static str,
}

/// What a stem is, told by its shape (module-faces.md, The taps face, The
/// stems).
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub enum EchoKind {
    /// A clean copy, and the sound at time 0: a line with a dot on top.
    #[default]
    Plain,
    /// A copy off its even place by this share, from -1 to 1, of the most
    /// the face draws, with a tick below the axis at the even place.
    Adrift(f32),
    /// A smeared copy: a bar, from a stem's width at 0 to the widest at 1.
    Smeared(f32),
    /// A copy that lost its high sounds: its dot is this share of a plain
    /// one's.
    Dulled(f32),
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
    /// Where each copy of a sweep is now, from 0 at the axis start to 1 at
    /// its end; 0 for none. All 0 with reduced motion, when the band stands
    /// for the sweep.
    pub copies: [f32; MAX_COPIES],
}

/// The most copies a sweep draws, the Modulated Delay's in Ensemble:
/// behaviour, not style.
pub const MAX_COPIES: usize = 6;

impl TapsLive {
    /// True while anything is drawn: at rest the face asks for no frames.
    pub fn shows(&self) -> bool {
        self.edge.is_some() || self.glow || self.copies.iter().any(|at| *at > 0.0)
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
            lifted: None,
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

/// The live marks: a white stem for each copy of a sweep where it is now;
/// and a white dot where the edge runs on the tail, ringed in the well's
/// colour so it reads over the line, as a contour's voice dot.
pub(crate) fn marks(layout: &FaceLayout, picture: &EchoPicture, live: &TapsLive, style: &Style) -> Vec<Shape> {
    if let Some(sweep) = picture.sweep {
        let axis = axis_y(layout);
        return live
            .copies
            .iter()
            .filter(|at| **at > 0.0)
            .flat_map(|at| {
                let top = layout.at(*at, height(layout, sweep.level));
                [
                    upright(top.x, axis, top.y, TAPS.stem_width, style.faces.now),
                    stem_head(layout, top, 1.0, style.faces.now),
                ]
            })
            .collect();
    }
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
    /// What it is, which its shape says.
    pub kind: EchoKind,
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

/// Where a sound at time 0 stands on a signed face: in a column of its own,
/// before the axis, since a log axis has no 0 (module-faces.md, The taps
/// face, The direct sound's column).
pub const BEFORE_AXIS: f32 = -1.0;

/// The x of `at`, from 0 at the axis start to 1 at its end, or of the
/// direct sound's column for [`BEFORE_AXIS`] on a signed face.
fn along(layout: &FaceLayout, at: f32) -> f32 {
    if at < 0.0 && signed(layout) {
        layout.well().x + TAPS.direct[0]
    } else {
        layout.at(at, 0.0).x
    }
}

/// The point at `at` along the axis, at `level` of the face's height.
fn spot(layout: &FaceLayout, at: f32, level: f32) -> Point {
    Point::new(along(layout, at), layout.at(0.0, height(layout, level)).y)
}

/// The room a signed face keeps left of its plot, for the direct sound's
/// column; none on another.
pub(super) fn direct_room(layout: &FaceLayout) -> f32 {
    if signed(layout) {
        (layout.well().x + TAPS.direct[1] - layout.plot.x).clamp(0.0, layout.plot.width)
    } else {
        0.0
    }
}

/// A handle's centre on a taps face: at its place on the axes, kept one
/// handle radius inside the plot's part on its side of the axis, so it stays clear
/// of the axis and its ticks and of the plot's top edge. The stems keep
/// their true heights (module-faces.md, Every handle stays inside the
/// plot).
pub fn handle_centre(layout: &FaceLayout, place: HandlePlace) -> Point {
    let at = spot(layout, place.x, place.y);
    let radius = super::HANDLE_SIZE * 0.5;
    // On a signed face a handle on a negative stem stays below the axis, as
    // its stem does. A level of -0 is a level going down from none.
    let (top, bottom) = if signed(layout) && place.y.is_sign_negative() {
        (axis_y(layout) + radius, plot_bottom(layout) - radius)
    } else {
        (layout.plot.y + radius, axis_y(layout) - radius)
    };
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
        let x = along(layout, at);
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

/// The dot on a stem's top at `top`, `share` of a plain one's size, kept
/// inside the plot.
fn stem_head(layout: &FaceLayout, top: Point, share: f32, colour: Color) -> Shape {
    let size = TAPS.stem_head * share;
    let y = top.y.max(layout.plot.y + size * 0.5);
    let dot = Outline::centred(Point::new(top.x, y), [size; 2], size * 0.5);
    Shape::new(dot.rect, dot.radius, colour, Color::TRANSPARENT, 0.0)
}

/// How far a stem at index `i` may reach to a side, in world units: a third
/// of the way to its nearest neighbour, so an early or late copy never
/// passes the next one and two smeared ones never touch.
fn reach(xs: &[f32], i: usize) -> f32 {
    let before = i.checked_sub(1).map(|j| xs[i] - xs[j]);
    let after = xs.get(i + 1).map(|next| next - xs[i]);
    before.into_iter().chain(after).fold(f32::INFINITY, f32::min) / 3.0
}

/// One solid stem from the axis to `top`, as its kind draws it, with at most
/// `reach` to each side.
fn solid_stem(layout: &FaceLayout, stem: &EchoStem, top: Point, reach: f32, colour: Color, shapes: &mut Vec<Shape>) {
    let axis = axis_y(layout);
    let (offset, width, dot) = match stem.kind {
        EchoKind::Plain => (0.0, TAPS.stem_width, 1.0),
        EchoKind::Adrift(share) => {
            let most = TAPS.adrift.min(reach);
            (share.clamp(-1.0, 1.0) * most, TAPS.stem_width, 1.0)
        }
        EchoKind::Smeared(share) => {
            let wide = TAPS.stem_width + (TAPS.smear - TAPS.stem_width) * share.clamp(0.0, 1.0);
            // A bar is its own mark: a dot would hide how wide it is.
            let dot = if share > 0.0 { 0.0 } else { 1.0 };
            (0.0, wide.min(reach * 2.0).max(TAPS.stem_width), dot)
        }
        EchoKind::Dulled(share) => (0.0, TAPS.stem_width, share.clamp(0.0, 1.0)),
    };
    let x = top.x + offset;
    shapes.push(upright(x, axis, top.y, width, colour));
    if dot > 0.0 {
        shapes.push(stem_head(layout, Point::new(x, top.y), dot, colour));
    }
}

/// Which stems are drawn: each holding a handle, and each other whose
/// neighbours on both sides are at least [`FaceTaps::stem_gap`] away, up
/// to [`MAX_STEMS`]. The rest merge into the falling line. The gaps are in
/// world units, so the same stems merge at every zoom.
pub fn drawn_stems(layout: &FaceLayout, stems: &[EchoStem]) -> Vec<bool> {
    let xs: Vec<f32> = stems.iter().map(|stem| along(layout, stem.at)).collect();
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
        if let Some(sweep) = picture.sweep {
            let [from, to] = sweep.band.map(|at| along(layout, at));
            shapes.push(Shape::new(
                Rect::new(Point::new(from, plot.y), Size::new(to - from, axis - plot.y)),
                0.0,
                style.faces.taps.sweep,
                style.surfaces.text_dim,
                TAPS.sweep_edge,
            ));
        }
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
    let xs: Vec<f32> = picture.stems.iter().map(|stem| along(layout, stem.at)).collect();
    for (i, stem) in picture.stems.iter().enumerate().filter(|(i, _)| drawn[*i]) {
        let top = spot(layout, stem.at, stem.level);
        // A copy off its even place keeps a tick there, below the axis with
        // the other time marks; a merged one has no place to be off.
        if let EchoKind::Adrift(share) = stem.kind
            && full
            && share != 0.0
        {
            let colour = style.surfaces.text_dim;
            shapes.push(upright(top.x, axis, axis + LINE.tick, LINE.tick_width, colour));
        }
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
            solid_stem(layout, stem, top, reach(&xs, i), colour(stem), shapes);
        }
    }
    // A delay's crowd is many repeats of one sound, so it merges into one
    // falling line. A reverb's is separate echoes, and stays thin stems.
    if full && picture.tail.is_none() {
        falling_line(layout, picture, &drawn, style, out);
    } else if full {
        for i in crowd(layout, &picture.stems, &drawn) {
            let stem = &picture.stems[i];
            let top = spot(layout, stem.at, stem.level);
            out.shapes
                .push(upright(top.x, axis, top.y, TAPS.crowd_width, colour(stem)));
        }
        out.shapes.extend(damping_line(layout, picture, style));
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

/// Handle `index`'s shape at `place`: a short bar for one that only moves
/// up and down, else a dot. The hollow mark is a ring, so it is round.
pub(crate) fn handle_shape(
    layout: &FaceLayout,
    picture: &EchoPicture,
    index: usize,
    place: HandlePlace,
    style: &Style,
) -> Outline {
    let bar = picture.bars.get(index).copied().unwrap_or(false) && picture.hollow != Some(index);
    if bar {
        let radius = style.canvas.controls.handle_radius;
        Outline::centred(layout.handle_centre(place), style.faces.handle.bar, radius)
    } else {
        Outline::dot(layout.handle_rect(place))
    }
}

/// Handle `index`'s mark at `place`: the orange disc or bar, or the hollow mark's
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
    let dot = handle_shape(layout, picture, index, place, style);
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

/// The stems of a reverb's crowd that are drawn, thin and with no dot:
/// each not already `drawn`, but where two would touch, only the louder.
fn crowd(layout: &FaceLayout, stems: &[EchoStem], drawn: &[bool]) -> Vec<usize> {
    let mut kept: Vec<usize> = Vec::new();
    for i in (0..stems.len()).filter(|&i| !drawn[i]) {
        let x = |i: usize| along(layout, stems[i].at);
        match kept.last().copied() {
            Some(last) if x(i) - x(last) <= TAPS.crowd_width => {
                if stems[i].level.abs() > stems[last].level.abs() {
                    kept.pop();
                    kept.push(i);
                }
            }
            _ => kept.push(i),
        }
    }
    kept
}

/// The drawn tail at `x`: its y there, or `None` before its start or past
/// its end.
fn tail_y(points: &[Point], x: f32) -> Option<f32> {
    let pair = points.windows(2).find(|pair| pair[0].x <= x && x <= pair[1].x)?;
    let share = (x - pair[0].x) / (pair[1].x - pair[0].x).max(f32::EPSILON);
    Some(pair[0].y + (pair[1].y - pair[0].y) * share)
}

/// The x where the tail turns grey and the x of its end; `None` with no
/// damping, when nothing is grey.
fn grey_end(layout: &FaceLayout, tail: &EchoTail) -> Option<[f32; 2]> {
    if tail.bright >= 1.0 {
        return None;
    }
    let (points, lengths) = tail_path(layout, tail);
    let total = lengths.last().copied()?;
    let start = at_length(&points, &lengths, total * tail.bright.max(0.0))?;
    Some([start.x, points.last()?.x])
}

/// The room a name keeps from every mark round it.
const NAME_ROOM: f32 = LINE.tick * 0.5;

/// The x that the grey end's word and line stay left of: clear of the
/// handle at the tail's end, `end`, and of its arrow when the tail runs
/// past the axis.
fn grey_limit(picture: &EchoPicture, end: f32) -> f32 {
    let arrow = if picture.past.contains(&Some(End::High)) {
        LINE.arrow_width * 1.5 + LINE.arrow_head
    } else {
        0.0
    };
    end - super::HANDLE_SIZE * 0.5 - arrow - NAME_ROOM
}

/// Where the word "Damping" stands, as its right end and its middle: under
/// the grey end of the tail, as far right as the falling line leaves room,
/// and clear of the last early reflection. `None` where it does not fit.
fn damping_place(layout: &FaceLayout, picture: &EchoPicture) -> Option<Point> {
    let tail = picture.tail.as_ref()?;
    let [grey, end] = grey_end(layout, tail)?;
    let size = crate::tile_text::LABEL_SIZE;
    let high = size * super::LINE_HEIGHT;
    // Clear of the line it stands on, so the tails of its letters do not
    // cross it.
    let middle = axis_y(layout) - LINE.tick - TAPS.name_lift - high * 0.5;
    let (points, _) = tail_path(layout, tail);
    // The word's top right corner is under the line there, by its room.
    let clear = |x: f32| tail_y(&points, x).is_some_and(|y| y + NAME_ROOM <= middle - high * 0.5);
    let far = if picture.past.contains(&Some(End::High)) {
        grey_limit(picture, end)
    } else {
        end
    };
    let right = (grey as i32..=far as i32).rev().map(|x| x as f32).find(|&x| clear(x))?;
    let left = right - crate::scene::text_width(picture.names?.damping, size) - NAME_ROOM;
    let stems = picture.stems.iter().map(|stem| along(layout, stem.at));
    let start = points.first()?.x;
    stems
        .chain([start])
        .all(|x| x + TAPS.stem_head * 0.5 <= left)
        .then_some(Point::new(right, middle))
}

/// The thin line under the grey end of the tail, over the axis, which the
/// word "Damping" stands on. Drawn only with its word.
fn damping_line(layout: &FaceLayout, picture: &EchoPicture, style: &Style) -> Option<Shape> {
    damping_place(layout, picture)?;
    let [grey, end] = grey_end(layout, picture.tail.as_ref()?)?;
    let end = grey_limit(picture, end);
    (end > grey).then(|| {
        Shape::new(
            Rect::new(
                Point::new(grey, axis_y(layout) - LINE.tick),
                Size::new(end - grey, LINE.tick_width),
            ),
            0.0,
            style.surfaces.text_dim,
            Color::TRANSPARENT,
            0.0,
        )
    })
}

/// The names of a reverb's parts that fit, each clear of every stem, the
/// tail, and the handle at its start: at the plot's top, over the part.
/// The rest are in the face's hover text (reverb.md, The names).
fn part_names(layout: &FaceLayout, picture: &EchoPicture) -> Vec<(&'static str, Point, Side)> {
    let (Some(names), Some(tail)) = (picture.names, &picture.tail) else {
        return Vec::new();
    };
    let (points, _) = tail_path(layout, tail);
    let (Some(start), Some(end)) = (points.first(), points.last()) else {
        return Vec::new();
    };
    let size = crate::tile_text::LABEL_SIZE;
    let half = size * super::LINE_HEIGHT * 0.5;
    let middle = layout.plot.y + half;
    let width = |name: &str| crate::scene::text_width(name, size);
    let radius = super::HANDLE_SIZE * 0.5;
    let mut labels = Vec::new();
    // The gap runs from the axis start to the tail's first point.
    let gap = layout.plot.x + LINE.tick;
    if gap + width(names.gap) + NAME_ROOM <= start.x - radius {
        labels.push((names.gap, Point::new(gap, middle), Side::Start));
    }
    let bottom = middle + half + NAME_ROOM;
    // The tops of the stems that stand under a name from `from` to `to`.
    let clear = |from: f32, to: f32| {
        let stems = picture.stems.iter().all(|stem| {
            let top = spot(layout, stem.at, stem.level);
            top.x + TAPS.stem_head * 0.5 <= from
                || top.x - TAPS.stem_head * 0.5 >= to
                || top.y - TAPS.stem_head * 0.5 >= bottom
        });
        // The line falls, so its place at the name's left is its highest.
        let line = from >= start.x && tail_y(&points, from).is_none_or(|y| y >= bottom);
        stems && line && to <= layout.plot.x + layout.plot.width
    };
    let mut over = |name: &'static str, from: f32| {
        let to = from + width(name) + NAME_ROOM;
        if clear(from, to) {
            labels.push((name, Point::new(from, middle), Side::Start));
        }
    };
    if let Some(first) = picture.stems.first() {
        over(names.early, layout.at(first.at, 0.0).x + radius + NAME_ROOM);
    }
    // The tail's own name starts where the line has fallen under it.
    if let Some(from) = (start.x as i32..=end.x as i32)
        .map(|x| x as f32)
        .find(|&x| tail_y(&points, x).is_some_and(|y| y >= bottom))
    {
        over(names.tail, from);
    }
    if let Some(place) = damping_place(layout, picture) {
        labels.push((names.damping, place, Side::End));
    }
    labels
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
/// side: the two end labels, but for the first where a narrow signed face has
/// no room for both, and each decade label whose box lies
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
    let mut labels = Vec::new();
    // The direct sound's column can leave a narrow face no room for both.
    if !signed(layout) || kept[0][1] + TAPS.label_room <= kept[1][0] {
        labels.push((picture.ends[0].as_str(), Point::new(left, y), Side::Start));
    }
    labels.push((picture.ends[1].as_str(), Point::new(right, y), Side::End));
    if let Some(floor) = &picture.floor {
        // Just above the axis, at the plot's left, where the tail ends;
        // left out where a tap stands under it, so no stem cuts its words.
        let above = plot_bottom(layout) - LINE.tick - size * super::LINE_HEIGHT * 0.5;
        let (from, to) = (left + LINE.tick, left + LINE.tick + width(floor));
        let clear = picture.stems.iter().all(|stem| {
            let x = along(layout, stem.at);
            stem.level <= 0.0 || x + TAPS.label_room < from || x - TAPS.label_room > to
        });
        if clear {
            labels.push((floor.as_str(), Point::new(from, above), Side::Start));
        }
    }
    labels.extend(direct_label(layout, picture));
    labels.extend(part_names(layout, picture));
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

/// The name of the sound at time 0. On a signed face it is in the row of
/// the axis's labels, under its column. On another it is to the right of its
/// stem's tip, left out where another stem, or a sweep's band, comes under
/// it, so nothing cuts its words; and with no stem at 0.
fn direct_label<'a>(layout: &FaceLayout, picture: &'a EchoPicture) -> Option<(&'a str, Point, Side)> {
    let name = picture.direct?;
    if signed(layout) {
        let y = plot_bottom(layout) + LINE.tick + crate::tile_text::LABEL_SIZE * super::LINE_HEIGHT * 0.5;
        return Some((name, Point::new(along(layout, BEFORE_AXIS), y), Side::Centre));
    }
    let (stem, others) = picture.stems.split_first().filter(|(stem, _)| stem.at <= 0.0)?;
    let size = crate::tile_text::LABEL_SIZE;
    let from = layout.at(0.0, 0.0).x + super::HANDLE_SIZE * 0.5 + LINE.tick;
    let end = from + crate::scene::text_width(name, size) + LINE.tick;
    let first = others.iter().map(|other| other.at);
    let band = picture.sweep.map(|sweep| sweep.band[0]);
    if first
        .chain(band)
        .any(|at| along(layout, at) - TAPS.stem_head * 0.5 < end)
    {
        return None;
    }
    let half = size * super::LINE_HEIGHT * 0.5;
    let tip = layout.at(0.0, height(layout, stem.level)).y;
    let y = tip.min(axis_y(layout) - half).max(layout.plot.y + half);
    Some((name, Point::new(from, y), Side::Start))
}

#[cfg(test)]
mod tests;
