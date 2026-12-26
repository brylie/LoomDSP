//! A response curve in its stems form: each tone of a body is a stem as
//! high as it is loud, and under it hangs a bar as long as it rings
//! (module-faces.md, The response curve's stems form). The stems move with
//! the pitch and fall as they ring, so the overlay draws them. The grid,
//! the floor, and the handle stand still while no parameter changes.

use super::{FaceLayout, FaceValue, WELL_PADDING, axis_position};
use kudelma_style::{DARK, SignalRole, Style};
use kudelma_ui::paint::Shape;
use kudelma_ui_core::{Color, Point, Rect, Size};

/// Where the frequency axis starts across the plot: the handle has the room
/// before it. What the picture means, so a behaviour constant, not a token.
pub const START: f32 = 0.08;

/// How high up the plot the stems stand, and the floor under them.
const FOOT: f32 = 0.54;
const FLOOR: f32 = 0.51;

/// How high up the plot the bars hang from. The plot's bottom is the
/// longest ring time.
const HANG: f32 = 0.48;

/// The most tones whose stems are wide.
const WIDE_TONES: usize = 16;

/// The frequencies of the grid's lines, in hertz: each power of ten on the
/// axis.
const DECADES: [f32; 3] = [100.0, 1_000.0, 10_000.0];

/// What a stems face writes beside its readout.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct StemsPicture {
    /// The parameters that set where the first tone stands, as
    /// "Tune 0  Octave 0".
    pub beside: String,
}

/// One tone, as shares of the face's axes from 0 to 1.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct StemTone {
    /// Where it stands on the frequency axis.
    pub at: f32,
    /// How high a strike makes its stem.
    pub strike: f32,
    /// How high it rings now.
    pub now: f32,
    /// How long it rings, on the scale of the handle's knob.
    pub ring: f32,
}

/// What a stems face shows live: its tones, the first one first.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct StemsLive {
    /// The tones on the axis.
    pub tones: Vec<StemTone>,
}

/// How far up the plot a ring time ends, `ring` on its knob's scale: the
/// handle, the dashed line, and every bar's end stand here. Longer is
/// lower.
pub fn ring_height(ring: f32) -> f32 {
    HANG * (1.0 - ring.clamp(0.0, 1.0))
}

/// The plot of a stems face. No handle stands at its top, and its handle
/// moves up and down at its left edge, so it keeps just their room.
pub(super) fn plot(layout: &FaceLayout) -> Rect {
    let area = layout.area;
    let handle = &DARK.faces.handle;
    let [wide, high] = handle.bar;
    let side = WELL_PADDING + handle.gap + wide * 0.5;
    let top = area.y + WELL_PADDING;
    let floor = layout.readouts.map_or(area.y + area.height - WELL_PADDING, |row| row.y);
    let bottom = floor - handle.gap - high * 0.5;
    Rect::new(
        Point::new(area.x + side, top),
        Size::new((area.width - 2.0 * side).max(0.0), (bottom - top).max(0.0)),
    )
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

/// Where `share` of the frequency axis falls across `layout`, in world px.
fn across(layout: &FaceLayout, share: f32) -> f32 {
    layout.at(START + (1.0 - START) * share, 0.0).x
}

/// The still picture: the grid, the floor, the dashed line from the handle,
/// and the handle over it. The Reduced step draws the floor alone.
pub(crate) fn build(
    layout: &FaceLayout,
    value: &FaceValue,
    full: bool,
    style: &Style,
    shapes: &mut Vec<Shape>,
    over: &mut Vec<Shape>,
) {
    let plot = layout.plot;
    let (stems, faces) = (&style.faces.stems, &style.faces);
    let (left, right) = (across(layout, 0.0), plot.x + plot.width);
    let floor = layout.at(0.0, FLOOR).y - stems.line * 0.5;
    shapes.push(block(left, floor, right - left, stems.line, faces.line.axis));
    if !full {
        return;
    }
    let foot = layout.at(0.0, FOOT).y;
    for hz in DECADES {
        let x = across(layout, axis_position(hz)) - faces.grid_width * 0.5;
        shapes.push(block(x, plot.y, faces.grid_width, foot - plot.y, faces.grid));
    }
    for (index, place) in value.handles.iter().enumerate().filter(|(_, place)| place.shown) {
        let point = layout.handle_point(*place);
        let [dash, gap] = stems.dash;
        let mut x = left;
        while dash > 0.0 && x < right {
            let length = dash.min(right - x);
            let y = point.y - stems.line * 0.5;
            shapes.push(block(x, y, length, stems.line, style.surfaces.text_dim));
            x += dash + gap;
        }
        over.extend(super::handle::marks(layout, value, index, style));
    }
}

/// The tones that are drawn, each with its place across: where two stand
/// closer than `faces.stems.apart`, the one a strike makes louder. By the
/// strike, and not by what rings now, so a stem never changes places with
/// its neighbour while both fall.
fn drawn(layout: &FaceLayout, live: &StemsLive, style: &Style) -> Vec<(f32, StemTone)> {
    let mut kept: Vec<(f32, StemTone)> = Vec::with_capacity(live.tones.len());
    for tone in live.tones.iter().filter(|tone| tone.strike > 0.0 || tone.now > 0.0) {
        let x = across(layout, tone.at);
        match kept.last_mut() {
            Some(last) if x - last.0 < style.faces.stems.apart => {
                if tone.strike > last.1.strike {
                    *last = (x, *tone);
                }
            }
            _ => kept.push((x, *tone)),
        }
    }
    kept
}

/// The live marks: for each tone, the faint stem a strike would raise, the
/// bright stem of what rings now, and the bar that hangs as long as it
/// rings.
pub(crate) fn marks(layout: &FaceLayout, live: &StemsLive, style: &Style) -> Vec<Shape> {
    let stems = &style.faces.stems;
    let bright = style.signal(SignalRole::Audio);
    let faint = bright.faded(style.faces.trace.faint_audio);
    let width = if live.tones.len() > WIDE_TONES {
        stems.thin
    } else {
        stems.wide
    };
    let foot = layout.at(0.0, FOOT).y;
    let hang = layout.at(0.0, HANG).y;
    let height = foot - layout.plot.y;
    let mut shapes = Vec::new();
    for (x, tone) in drawn(layout, live, style) {
        let left = x - width * 0.5;
        // The faint stem stops at the bright one's top, so the bright
        // colour is the same on it and past it.
        let (now, strike) = (tone.now.clamp(0.0, 1.0) * height, tone.strike.clamp(0.0, 1.0) * height);
        if strike > now {
            shapes.push(block(left, foot - strike, width, strike - now, faint));
        }
        if now > 0.0 {
            shapes.push(block(left, foot - now, width, now, bright));
        }
        let long = (layout.at(0.0, ring_height(tone.ring)).y - hang).max(stems.bar_min);
        shapes.push(block(left, hang, width, long, style.surfaces.text_dim));
    }
    shapes
}

#[cfg(test)]
mod tests;
