//! The part cells: beside each part's two outputs, a cell with the note it
//! holds (module-faces.md, The part cells). Chord Parts draws them. The
//! sunk slots are the still picture; which hold a note, and its name, are
//! live, drawn by the overlay and the paint list, so a chord builds no tile
//! again.

use super::FaceLayout;
use crate::controls::slot;
use kudelma_style::Style;
use kudelma_ui::paint::Shape;
use kudelma_ui_core::{Color, Point, Rect, Size};

/// How many parts the cells show, top first.
pub const MAX_PART_CELLS: usize = 4;

/// The port rows each cell spans: its part's pitch and gate.
pub const PART_ROWS: usize = 2;

/// The still picture: the empty cells. It never changes, so the tile is
/// built once.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub struct PartsPicture;

/// What the cells show now, which the overlay and the paint list draw.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PartsLive {
    /// Each cell's note name while its part holds a note, top part first:
    /// "Bb4". `None` draws the sunk slot alone.
    pub names: [Option<String>; MAX_PART_CELLS],
}

/// Each cell's place in `layout`'s area, top part first: a cell
/// `faces.parts.width` wide and `faces.parts.height` high, centred on its
/// part's two rows, at most as large as they are.
pub fn cells(layout: &FaceLayout, style: &Style) -> Vec<Rect> {
    cells_in(layout.area, style)
}

/// The cells' places in the face's `area`, the rows beside its parts' outputs.
pub fn cells_in(area: Rect, style: &Style) -> Vec<Rect> {
    let span = area.height / MAX_PART_CELLS as f32;
    let high = style.faces.parts.height.min(span).max(0.0);
    let wide = style.faces.parts.width.min(area.width).max(0.0);
    (0..MAX_PART_CELLS)
        .map(|i| {
            let middle = Point::new(area.x + area.width * 0.5, area.y + span * (i as f32 + 0.5));
            Rect::new(
                Point::new(middle.x - wide * 0.5, middle.y - high * 0.5),
                Size::new(wide, high),
            )
        })
        .collect()
}

/// The corner radius of a cell: a slot's.
fn radius(style: &Style) -> f32 {
    style.canvas.controls.track_radius
}

/// The still picture: every cell as a sunk slot, with no outline
/// (module-faces.md, The part cells, With no note).
pub(crate) fn build(layout: &FaceLayout, style: &Style, shapes: &mut Vec<Shape>) {
    let r = radius(style);
    shapes.extend(cells(layout, style).into_iter().map(|cell| slot(cell, r, style)));
}

/// The live marks: each cell whose part holds a note filled in the pitch
/// colour over its slot.
pub(crate) fn marks(layout: &FaceLayout, live: &PartsLive, style: &Style) -> Vec<Shape> {
    let r = radius(style);
    cells(layout, style)
        .into_iter()
        .zip(&live.names)
        .filter(|(_, name)| name.is_some())
        .map(|(cell, _)| Shape::new(cell, r, style.roles.pitch, Color::TRANSPARENT, 0.0))
        .collect()
}

/// Each held note's name, centred in its cell, dark on the pitch colour.
pub fn names<'a>(layout: &FaceLayout, live: &'a PartsLive, style: &Style) -> Vec<(&'a str, Point, Color)> {
    cells(layout, style)
        .into_iter()
        .zip(&live.names)
        .filter_map(|(cell, name)| Some((name.as_deref()?, cell.center(), style.faces.voices.text)))
        .collect()
}

#[cfg(test)]
mod tests;
