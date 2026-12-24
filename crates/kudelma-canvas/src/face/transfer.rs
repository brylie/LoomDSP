//! A transfer face in its level form: the input level across and the
//! output level up, the static curve the parameters set, handles on its
//! knee and its slope, and a white dot where the input lands now
//! (module-faces.md, The level form). The app lays the curve out and gives
//! its points as the face's one curve; the dot is live, drawn by the
//! overlay, so a playing signal builds no tile again.

use super::{FaceLayout, FaceValue, Picture};
use crate::trace::Segment;
use kudelma_style::{DARK, SignalRole, Style};
use kudelma_ui::paint::Shape;
use kudelma_ui_core::{Point, Rect, Size};

/// What a transfer face draws beyond its curve.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct TransferPicture {
    /// The curve at the values the module plays now, while a parameter is
    /// modulated, on the same axes: drawn dashed over the solid line. Empty
    /// draws none.
    pub live: Vec<[f32; 2]>,
    /// True when the face draws the 1:1 line, which a curve of the level
    /// that leaves bends away from; a curve of the gain has none.
    pub unity: bool,
    /// The axis's two ends, low then high, written under them: "−60 dB"
    /// and "0 dB" (module-faces.md, The level form).
    pub ends: [String; 2],
    /// What the axis across reads, written under its middle where it is
    /// not the input: "Sidechain". Empty for none.
    pub across: String,
}

/// Where the input lands now, which the overlay draws.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct TransferLive {
    /// The dot, `[x, y]` on the axes from 0 to 1: the input level across,
    /// the level that leaves up. `None` while the input is below the axis.
    pub dot: Option<[f32; 2]>,
}

/// The still picture: the 1:1 diagonal in the grid colour where it has
/// one, so the bend reads against it; the curve in the audio colour; the modulated curve
/// dashed; and the handles over them at the Full step.
pub(crate) fn build(
    layout: &FaceLayout,
    value: &FaceValue,
    picture: &TransferPicture,
    full: bool,
    style: &Style,
    out: &mut Picture<'_>,
) {
    let min_px = style.canvas.trace.min_px;
    if picture.unity {
        out.lines.push(Segment::with_width(
            layout.at(0.0, 0.0),
            layout.at(1.0, 1.0),
            style.faces.grid,
            layout.area,
            style.faces.grid_width,
            min_px,
        ));
    }
    let (colour, line) = (style.signal(SignalRole::Audio), style.faces.curve.width);
    for curve in &value.curves {
        let points: Vec<Point> = curve.points.iter().map(|&[x, y]| layout.at(x, y)).collect();
        for pair in points.windows(2) {
            out.lines
                .push(Segment::with_width(pair[0], pair[1], colour, layout.area, line, min_px));
        }
    }
    if !picture.live.is_empty() {
        let points: Vec<Point> = picture.live.iter().map(|&[x, y]| layout.at(x, y)).collect();
        let controls = &style.canvas.controls;
        let (colour, width) = (style.roles.assignment, controls.live_shape_line);
        out.lines.extend(
            crate::controls::live_dashes(&points, style)
                .into_iter()
                .map(|(from, to)| Segment::with_width(from, to, colour, layout.area, width, min_px)),
        );
    }
    if full {
        out.over.extend(super::handle_marks(layout, value, style));
    }
}

/// The live mark: a white dot where the input lands, ringed in the well's
/// colour so it reads over the line, as a contour's voice dot.
pub(crate) fn marks(layout: &FaceLayout, live: &TransferLive, style: &Style) -> Vec<Shape> {
    let Some([x, y]) = live.dot else {
        return Vec::new();
    };
    let size = style.faces.contour.dot;
    let centre = layout.at(x, y);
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

/// The row under a transfer plot for its axis's labels: half a handle,
/// since a handle on the floor hangs half below it, the gap two handles
/// keep, `faces.handle.apart` (4 px), then a line of `SMALL` text. So a
/// label never meets a handle at -60 dB (module-faces.md, The level form).
pub const LABEL_BAND: f32 =
    super::HANDLE_SIZE * 0.5 + DARK.faces.handle.apart + crate::tile_text::LABEL_SIZE * super::LINE_HEIGHT;

/// The labels round the plot's foot, each with its text, its anchor in
/// world units, and its side: the axis's two ends under its corners, and
/// what the axis reads under its middle where the picture names it. With
/// a name, the ends move out beside the corners where the margins hold
/// them, so the name has the room under the plot; where they do not, the
/// name is left out unless it clears the ends by `faces.taps.label_room`
/// (module-faces.md, The level form).
pub fn labels<'a>(layout: &FaceLayout, picture: &'a TransferPicture) -> Vec<(&'a str, Point, super::taps::Side)> {
    use super::taps::Side;
    let size = crate::tile_text::LABEL_SIZE;
    let tick = DARK.faces.line.tick;
    let plot = layout.plot;
    let (left, right, bottom) = (plot.x, plot.x + plot.width, plot.y + plot.height);
    let under = bottom + LABEL_BAND - size * super::LINE_HEIGHT * 0.5;
    let width = |text: &str| crate::scene::text_width(text, size);
    let [low, high] = [picture.ends[0].as_str(), picture.ends[1].as_str()];
    let across = picture.across.as_str();
    let beside = !across.is_empty()
        && left - layout.area.x >= width(low) + tick
        && layout.area.x + layout.area.width - right >= width(high) + tick;
    if beside {
        let level = bottom - size * super::LINE_HEIGHT * 0.5;
        return vec![
            (low, Point::new(left - tick, level), Side::End),
            (high, Point::new(right + tick, level), Side::Start),
            (across, Point::new(plot.center_x(), under), Side::Centre),
        ];
    }
    let mut labels = vec![
        (low, Point::new(left, under), Side::Start),
        (high, Point::new(right, under), Side::End),
    ];
    let half = width(across) * 0.5;
    let room = DARK.faces.taps.label_room;
    let clear =
        plot.center_x() - half - room >= left + width(low) && plot.center_x() + half + room <= right - width(high);
    if !across.is_empty() && clear {
        labels.push((across, Point::new(plot.center_x(), under), Side::Centre));
    }
    labels
}

#[cfg(test)]
mod tests;
