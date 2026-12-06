//! The taps face (module-faces.md, The taps face): stems on a fixed
//! logarithmic time axis, for when a sound comes back and how loud.
//!
//! The app gives what it shows as plain data, as for every face: the axis's
//! end labels, its decade ticks, and the stems, each already placed on the
//! axis from 0 at its start to 1 at its end. The module's own function gives
//! the stems, so the canvas only draws them. They are the still picture, in
//! the control buffer, built on change: a taps face takes no part of the
//! frame budget (module-faces.md, Drawing).

use super::{FaceLayout, HandlePlace};
use loom_style::{DARK, FaceLine, FaceTaps, SignalRole, Style};
use loom_ui::paint::Shape;
use loom_ui_core::{Color, Point, Rect, Size};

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
}

/// The y of the axis: the plot's bottom. The stems stand on it, and its
/// ticks and their labels hang under it, in [`LABEL_BAND`].
pub fn axis_y(layout: &FaceLayout) -> f32 {
    layout.plot.y + layout.plot.height
}

/// A handle's centre on a taps face: at its place on the axes, kept one
/// handle radius inside the plot, top and bottom, so it stays clear of the
/// axis and its ticks and of the plot's top edge. The stems keep their true
/// heights (module-faces.md, Every handle stays inside the plot).
pub fn handle_centre(layout: &FaceLayout, place: HandlePlace) -> Point {
    let at = layout.at(place.x, place.y);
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

/// The still picture, into the control buffer: the bands under all, then
/// the axis, its decade ticks, the stems, and the shown handles. At the
/// Reduced step (`full` false) the axis and the first stem only (rule 7).
pub(crate) fn build(
    layout: &FaceLayout,
    picture: &EchoPicture,
    handles: &[HandlePlace],
    bands: &[[f32; 2]],
    full: bool,
    style: &Style,
    shapes: &mut Vec<Shape>,
) {
    let plot = layout.plot;
    let axis = axis_y(layout);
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
    let audio = style.signal(SignalRole::Audio);
    let count = if full { picture.stems.len() } else { 1 };
    for stem in picture.stems.iter().take(count) {
        let top = layout.at(stem.at, stem.level.abs());
        let colour = if stem.faded { style.surfaces.text_dim } else { audio };
        shapes.push(upright(top.x, axis, top.y, TAPS.stem_width, colour));
    }
    for place in handles.iter().filter(|place| full && place.shown) {
        let centre = handle_centre(layout, *place);
        let side = super::HANDLE_SIZE;
        shapes.push(Shape::new(
            Rect::new(
                Point::new(centre.x - side * 0.5, centre.y - side * 0.5),
                Size::new(side, side),
            ),
            side * 0.5,
            style.roles.value,
            style.canvas.controls.handle_edge,
            style.canvas.controls.handle_edge_width,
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
    let y = axis_y(layout) + LINE.tick + size * super::LINE_HEIGHT * 0.5;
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
