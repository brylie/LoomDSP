//! A string section's six strings, one above another, with the one in use
//! drawn whole (bowed-string.md, Face).
//!
//! The names stand in a column at the left, and every string starts at one
//! bridge just right of them. The strings grow longer and thicker down the
//! column, in order of size, not to scale. The chosen string's row is twice as
//! high as the others, and it carries the bows, the swing band and the handle.

use super::{BodyLive, BodyPicture, BodyShape, PIECES, Station, band, bow_marks, drawn_string};
use crate::face::{FaceLayout, FaceValue};
use kudelma_style::Style;
use kudelma_ui::paint::Shape;
use kudelma_ui_core::{Point, Rect, Size, Vector};

/// The names' column, as a share of the plot's width: the bridge stands at
/// its right.
const NAMES: f32 = 0.26;

/// The shortest string's length, as a share of the longest's: long enough to
/// hold a bow.
const SHORTEST: f32 = 0.55;

/// How many rows there are.
pub(crate) const ROWS: usize = 6;

/// The plot's height in rows: the chosen one counts twice.
const UNITS: f32 = ROWS as f32 + 1.0;

/// How far the chosen string swings at the widest, as a share of its row's
/// height.
const REACH: f32 = 0.45;

/// The top of row `row` and its height, as shares of the plot's height from
/// its top, when row `chosen` is in use.
fn row_span(row: usize, chosen: usize) -> (f32, f32) {
    let top = row as f32 + if row > chosen { 1.0 } else { 0.0 };
    let height = if row == chosen { 2.0 } else { 1.0 };
    (top / UNITS, height / UNITS)
}

/// How long row `row`'s string is, as a share of the room right of the
/// bridge.
fn length(row: usize) -> f32 {
    SHORTEST + (1.0 - SHORTEST) * row.min(ROWS - 1) as f32 / (ROWS - 1) as f32
}

/// Where the handle stands, as shares of the plot from its left and from its
/// bottom, at `share` of the chosen string from its bridge.
pub(super) fn handle_place(chosen: u8, share: f32) -> (f32, f32) {
    let chosen = usize::from(chosen).min(ROWS - 1);
    let (top, height) = row_span(chosen, chosen);
    (
        NAMES + (1.0 - NAMES) * length(chosen) * share.clamp(0.0, 1.0),
        1.0 - (top + height * 0.5),
    )
}

/// Row `row`'s rectangle in `plot`: from the bridge to its string's nut, and
/// its row's height.
fn row_plot(plot: Rect, row: usize, chosen: usize) -> Rect {
    let (top, height) = row_span(row, chosen);
    let bridge = plot.x + plot.width * NAMES;
    Rect::new(
        Point::new(bridge, plot.y + plot.height * top),
        Size::new(plot.width * (1.0 - NAMES) * length(row), plot.height * height),
    )
}

/// Where row `row`'s name starts: at the plot's left, in the middle of its row.
/// The paint list writes it there.
pub(crate) fn name_anchor(layout: &FaceLayout, row: usize, chosen: u8) -> Point {
    let rect = row_plot(layout.plot, row, usize::from(chosen).min(ROWS - 1));
    Point::new(layout.plot.x, rect.y + rect.height * 0.5)
}

/// Each row's name of `shape`, where it starts and its colour: the one in use
/// in the text and the others dim. Nothing for a shape that is not a section.
pub(crate) fn names<'a>(
    layout: &'a FaceLayout,
    shape: BodyShape,
    style: &'a Style,
) -> impl Iterator<Item = (&'static str, Point, kudelma_ui_core::Color)> + 'a {
    let (rows, chosen) = match shape {
        BodyShape::Section { rows, chosen, .. } => (rows, chosen),
        _ => (&[][..], 0),
    };
    rows.iter().enumerate().take(ROWS).map(move |(row, name)| {
        let colour = if row == usize::from(chosen) {
            style.surfaces.text
        } else {
            style.surfaces.text_dim
        };
        (*name, name_anchor(layout, row, chosen), colour)
    })
}

/// How thick row `row`'s string is, from the highest to the lowest.
fn thickness(row: usize, style: &Style) -> f32 {
    let [thin, thick] = style.faces.body.strings;
    thin + (thick - thin) * row.min(ROWS - 1) as f32 / (ROWS - 1) as f32
}

/// The line of row `row`'s string, from its bridge to its nut, in `colour`.
fn string_line(plot: Rect, row: usize, chosen: usize, style: &Style, colour: kudelma_ui_core::Color) -> Shape {
    let rect = row_plot(plot, row, chosen);
    let y = rect.y + rect.height * 0.5;
    super::super::chain::segment(
        Point::new(rect.x, y),
        Point::new(rect.x + rect.width, y),
        thickness(row, style),
        colour,
    )
}

/// The places along the chosen string, the whole of it, for one bowed or
/// plucked at `place`.
fn stations(rect: Rect, place: f32, bowed: bool) -> Vec<Station> {
    let y = rect.y + rect.height * 0.5;
    (0..=PIECES)
        .map(|n| {
            let t = n as f32 / PIECES as f32;
            Station {
                at: Point::new(rect.x + t * rect.width, y),
                out: Vector::new(0.0, -1.0),
                share: drawn_string(t, place, bowed),
            }
        })
        .collect()
}

/// The section at rest: the bridge, the five other strings in
/// `surfaces.text_dim`, and the chosen one in `surfaces.text`. With `full` the
/// bridge is drawn too.
pub(super) fn build(layout: &FaceLayout, picture: &BodyPicture, full: bool, style: &Style, shapes: &mut Vec<Shape>) {
    let BodyShape::Section { chosen, .. } = picture.shape else {
        return;
    };
    let plot = layout.plot;
    let chosen = usize::from(chosen).min(ROWS - 1);
    let dim = style.surfaces.text_dim;
    if full {
        let x = plot.x + plot.width * NAMES;
        shapes.push(super::super::chain::segment(
            Point::new(x, plot.y),
            Point::new(x, plot.y + plot.height),
            style.faces.body.edge,
            dim,
        ));
    }
    for row in (0..ROWS).filter(|&row| row != chosen) {
        shapes.push(string_line(plot, row, chosen, style, dim));
    }
    shapes.push(string_line(plot, chosen, chosen, style, style.surfaces.text));
}

/// The overlay's section: the chosen string's swing band, its line again over
/// it, its bows, and its handle. The bows show at rest too, as there is always
/// one in the hand.
pub(super) fn marks(
    layout: &FaceLayout,
    value: &FaceValue,
    picture: &BodyPicture,
    live: &BodyLive,
    full: bool,
    style: &Style,
) -> Vec<Shape> {
    let BodyShape::Section { chosen, bows, .. } = picture.shape else {
        return Vec::new();
    };
    let chosen = usize::from(chosen).min(ROWS - 1);
    let rect = row_plot(layout.plot, chosen, chosen);
    let reach = rect.height * REACH * live.swing.clamp(0.0, 1.0);
    // A swing thinner than the string's line is hidden by it.
    let hidden = reach.is_nan() || reach < thickness(chosen, style) * 0.5;
    let mut shapes = Vec::new();
    if !hidden {
        band(
            &stations(rect, picture.place, bows > 0),
            reach,
            full,
            style,
            &mut shapes,
        );
        shapes.push(string_line(layout.plot, chosen, chosen, style, style.surfaces.text));
    }
    if bows > 0 {
        shapes.extend(bow_marks(rect, picture, live.moves.unwrap_or(0.5), !hidden, style));
    }
    if full {
        shapes.extend(super::super::handle_marks(layout, value, style));
    }
    shapes
}
