//! The bells form of the body face: a bell's body, its tones, and one line of
//! its beat (module-faces.md, The bells form). The app turns the module's
//! tones and display values into a [`BellsPicture`]; this file only places and
//! draws it.

use super::{FaceLayout, HandlePlace};
use kudelma_style::{SignalRole, Style};
use kudelma_ui::paint::Shape;
use kudelma_ui_core::{Color, Point, Rect, Size};

/// The share of the plot's width the body takes, at its left.
const BODY: f32 = 0.32;
/// Where the tones and the beat line run across the plot, as shares of its
/// width.
const ACROSS: [f32; 2] = [0.38, 1.0];
/// The tones' foot line and the top of the tallest stem, as shares of the
/// plot's height from its top. The tallest tone stands low on the axis, so the
/// corner words stay clear of the short high ones.
const TONES: [f32; 2] = [0.6, 0.06];
/// The beat line's swell and its trough, as shares of the plot's height from
/// its top.
const BEAT: [f32; 2] = [0.73, 0.98];
/// How long the beat line is, in seconds.
pub const SECONDS: f32 = 2.0;
/// A pair's gap per hertz of its beat, as a share of the plot's width: wider
/// than to scale, so a gap of a few hertz shows (module-faces.md, The bells
/// form, The tones).
const GAP_PER_HZ: f32 = 0.012;
/// The most of the room to the next tone a pair's gap takes.
const GAP_MOST: f32 = 0.42;
/// How tall a stem is at rest, as a share of its height at the widest swing.
const REST: f32 = 0.35;
/// How strongly the mallet ring shows for the softest mallet, as a share of
/// its colour; the hardest shows it whole.
const MALLET: f32 = 0.45;
/// The slowest beat the line shows one beat of, in hertz: one beat in fits in
/// its seconds.
pub const SLOWEST: f32 = 1.0 / SECONDS;
/// Points along the beat line: enough to look smooth at the largest face.
const POINTS: usize = 160;

/// One tone of a bell: a mode, or a pair of modes that beat.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct BellTone {
    /// Its pitch as a ratio to the note.
    pub ratio: f32,
    /// Its level, from 0 to 1, the loudest tone being 1.
    pub level: f32,
    /// For a pair, how many times a second it beats; `None` for one mode.
    pub beat: Option<f32>,
    /// For a pair, the upper mode's level as a share of the lower's, as the
    /// module mixes them; 0 for one mode.
    pub upper: f32,
}

/// What a bells face draws besides its handle.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct BellsPicture {
    /// A tube that hangs by its cord, or else a bowl on its foot.
    pub tube: bool,
    /// The mallet, from 0, the softest, to 1, the hardest.
    pub hardness: f32,
    /// The tones, lowest first.
    pub tones: Vec<BellTone>,
    /// Whether a tick marks the note: where no tone stands.
    pub tick: bool,
    /// How many times a second the slowest pair beats; 0 for a still line.
    pub beat: f32,
}

/// A place in the plot, from shares of its width and of its height from its
/// top.
fn at(plot: Rect, x: f32, y: f32) -> Point {
    Point::new(plot.x + plot.width * x, plot.y + plot.height * y)
}

/// The place across the plot of a tone at `ratio`, by the square root of the
/// ratio, so the high pairs stay apart, with the highest tone of `tones` a
/// little short of the end.
fn tone_x(tones: &[BellTone], ratio: f32) -> f32 {
    let top = tones.iter().map(|tone| tone.ratio).fold(1.0f32, f32::max) * 1.12;
    let [from, to] = ACROSS;
    from + (to - from) * (ratio / top).max(0.0).sqrt()
}

/// How high the beat line is at `seconds` for a beat of `hz`, as a share of
/// the plot's height from its top: at its swell when the pair is in step.
fn beat_y(hz: f32, seconds: f32) -> f32 {
    let [swell, trough] = BEAT;
    let size = (std::f32::consts::PI * hz * seconds).cos().abs();
    trough - (trough - swell) * size
}

/// Where the Beats handle stands for a slowest pair that beats `hz` times a
/// second: one beat in, at the swell after the first, or at the line's right
/// end for a beat too slow to fit (module-faces.md, The bells form, The
/// handle).
pub fn handle_place(hz: f32, shown: bool) -> HandlePlace {
    let seconds = if hz >= SLOWEST { 1.0 / hz } else { SECONDS };
    let [from, to] = ACROSS;
    HandlePlace {
        x: from + (to - from) * seconds / SECONDS,
        y: 1.0 - beat_y(hz, seconds),
        shown,
        lifted: false,
    }
}

/// The rate of the slowest pair's beat that puts the handle at `x`, a share
/// of the plot's width: the inverse of [`handle_place`]. `None` at the line's
/// right end and past it, where the handle rests and a slower beat is set by
/// the knob and the keys.
pub fn rate_at(x: f32) -> Option<f32> {
    let [from, to] = ACROSS;
    let seconds = (x - from) / (to - from) * SECONDS;
    (seconds < SECONDS).then(|| 1.0 / seconds.max(f32::EPSILON))
}

/// The shapes of a bell at rest: its body and the mallet, the tones' foot
/// line and the tick, and the beat line. The overlay draws the stems. `full`
/// is false at the reduced zoom step, where the mallet and the tick are left
/// out (module-faces.md, The bells form, Reduced zoom).
pub(crate) fn build(layout: &FaceLayout, picture: &BellsPicture, full: bool, style: &Style, shapes: &mut Vec<Shape>) {
    let plot = layout.plot;
    body(plot, picture, full, style, shapes);
    let line = style.faces.body.line;
    let [from, to] = ACROSS;
    let foot = TONES[0];
    shapes.push(super::chain::segment(
        at(plot, from, foot),
        at(plot, to, foot),
        style.faces.body.edge,
        style.surfaces.text_dim,
    ));
    if full && picture.tick {
        let x = tone_x(&picture.tones, 1.0);
        shapes.push(super::chain::segment(
            at(plot, x, foot - 0.1),
            at(plot, x, foot + 0.03),
            line,
            style.surfaces.text_dim,
        ));
    }
    let points = beat_points(plot, picture.beat);
    for pair in points.windows(2) {
        shapes.push(super::chain::segment(pair[0], pair[1], line, style.surfaces.text));
    }
}

/// The beat line of a slowest pair that beats `hz` times a second, as
/// [`POINTS`] segments across the plot.
fn beat_points(plot: Rect, hz: f32) -> Vec<Point> {
    let [from, to] = ACROSS;
    (0..=POINTS)
        .map(|i| {
            let share = i as f32 / POINTS as f32;
            at(plot, from + (to - from) * share, beat_y(hz, share * SECONDS))
        })
        .collect()
}

/// The beat line at the rate the module plays now, while its Beats is
/// modulated: dashed in the assignment colour over the set line, as a
/// contour's modulated shape is, with as many segments. The overlay draws it,
/// so a moving value builds no tile again (module-faces.md, The bells form,
/// The beat).
pub(crate) fn played_line(layout: &FaceLayout, hz: f32, style: &Style) -> Vec<Shape> {
    let points = beat_points(layout.plot, hz);
    let width = style.canvas.controls.live_shape_line;
    crate::controls::live_dashes(&points, style)
        .into_iter()
        .map(|(from, to)| super::chain::segment(from, to, width, style.roles.assignment))
        .collect()
}

/// The body on the left, and the mallet's ring touching its edge: wide and
/// faint for a soft mallet, small and bright for a hard one.
fn body(plot: Rect, picture: &BellsPicture, full: bool, style: &Style, shapes: &mut Vec<Shape>) {
    let line = style.faces.body.line;
    let colour = style.surfaces.text;
    let well = Rect::new(Point::new(plot.x, plot.y), Size::new(plot.width * BODY, plot.height));
    let middle = well.x + well.width * 0.5;
    let hard = picture.hardness.clamp(0.0, 1.0);
    let ring = plot.height * (0.06 + 0.09 * (1.0 - hard));
    let touch = if picture.tube {
        let half = (well.width * 0.12).min(plot.height * 0.1);
        let top = plot.y + plot.height * 0.14;
        let cord = Point::new(middle, plot.y + plot.height * 0.03);
        shapes.push(super::chain::segment(
            cord,
            Point::new(middle, top),
            style.faces.body.edge,
            style.surfaces.text_dim,
        ));
        shapes.push(super::chain::dot(
            cord,
            style.faces.body.hold,
            style.surfaces.text_dim,
            Color::TRANSPARENT,
            0.0,
        ));
        shapes.push(Shape::new(
            Rect::new(
                Point::new(middle - half, top),
                Size::new(2.0 * half, plot.y + plot.height * 0.97 - top),
            ),
            half * 0.5,
            Color::TRANSPARENT,
            colour,
            line,
        ));
        // Struck on its side near the top.
        Point::new(middle + half + ring + line, top + plot.height * 0.1)
    } else {
        let half = well.width * 0.42;
        let rim = plot.y + plot.height * 0.38;
        let depth = plot.height * 0.46;
        let lip = plot.height * 0.07;
        let ellipse = |turn: f32, below: f32| {
            let angle = std::f32::consts::TAU * turn;
            Point::new(middle + half * angle.cos(), rim + below * angle.sin())
        };
        let rim_points: Vec<Point> = (0..=48).map(|i| ellipse(i as f32 / 48.0, lip)).collect();
        let bowl_points: Vec<Point> = (0..=24).map(|i| ellipse(i as f32 / 48.0, depth)).collect();
        for pair in rim_points.windows(2).chain(bowl_points.windows(2)) {
            shapes.push(super::chain::segment(pair[0], pair[1], line, colour));
        }
        let foot = rim + depth * 0.97;
        shapes.push(super::chain::segment(
            Point::new(middle - half * 0.3, foot),
            Point::new(middle + half * 0.3, foot),
            line,
            colour,
        ));
        // Against the rim from above and outside.
        let angle = -0.9f32;
        let reach = ring + line;
        Point::new(middle + half + reach * angle.cos(), rim + reach * angle.sin())
    };
    if full {
        let edge = style.surfaces.text_dim.faded(MALLET + (1.0 - MALLET) * hard);
        shapes.push(super::chain::dot(
            touch,
            ring,
            Color::TRANSPARENT,
            edge,
            style.faces.body.edge,
        ));
    }
}

/// The stems of `picture`'s tones for a bell that swings by `swing`, from 0 at
/// rest to 1: each grows from [`REST`] of its height to all of it, together.
/// The overlay draws them, at rest too, so a ringing note builds no tile
/// again (module-faces.md, The bells form, While it sounds).
pub(crate) fn stems(layout: &FaceLayout, picture: &BellsPicture, swing: f32, style: &Style) -> Vec<Shape> {
    let plot = layout.plot;
    let [foot, top] = TONES;
    let grow = REST + (1.0 - REST) * swing.clamp(0.0, 1.0);
    let line = style.faces.body.line;
    let colour = style.signal(SignalRole::Audio);
    let tones = &picture.tones;
    let mut shapes = Vec::new();
    let mut stem = |x: f32, level: f32| {
        let y = foot - (foot - top) * level.clamp(0.0, 1.0) * grow;
        shapes.push(super::chain::segment(at(plot, x, foot), at(plot, x, y), line, colour));
        shapes.push(super::chain::dot(at(plot, x, y), line, colour, Color::TRANSPARENT, 0.0));
    };
    for (index, tone) in tones.iter().enumerate() {
        let x = tone_x(tones, tone.ratio);
        stem(x, tone.level);
        if let Some(beat) = tone.beat {
            let next = tones.get(index + 1).map_or(ACROSS[1], |next| tone_x(tones, next.ratio));
            let gap = (GAP_PER_HZ * beat).min(GAP_MOST * (next - x));
            stem(x + gap, tone.level * tone.upper);
        }
    }
    shapes
}

#[cfg(test)]
mod tests;
