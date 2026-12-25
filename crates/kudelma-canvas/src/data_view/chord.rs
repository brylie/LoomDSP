//! What a step grid draws and says for a chord lane (panel-widgets.md, Step
//! grid, Cells): each cell's mark, its text, and its shapes.

use super::{CELL_UNITS, empty_cell};
use crate::scene::GRID;
use kudelma_style::Style;
use kudelma_ui::paint::Shape;
use kudelma_ui_core::{Color, Point, Rect, Size};

/// What a grid with chord lists shows while its lane has no entry, in the
/// empty row under its cells, with `step` the selected cell's, from 0: the
/// root comes first (p2-modules.md, The chord picker).
pub fn chord_prompt(step: usize) -> String {
    format!("Pick a root for step {}", step + 1)
}

/// What the description of a grid with chord lists adds while its lane has
/// no entry: where a chord is chosen.
pub const CHORD_LISTS_HINT: &str = "Tab to the lists below, choose a root.";

/// What a cell of a chord lane draws (panel-widgets.md, Step grid, Cells).
#[derive(Debug, Clone, PartialEq)]
pub enum ChordMark {
    /// A chord: filled, with its short symbol ("Am", "G7") where it fits
    /// the cell, else its root alone ("F", "Bb", "4").
    Chord {
        /// The chord's short symbol.
        symbol: String,
        /// Its root alone, which shows where the symbol does not fit.
        root: String,
    },
    /// A Rest: an outline with a short centred bar, so it never looks like
    /// an empty step.
    Rest,
    /// An empty cell that goes on with the chord before it: an outline with
    /// a thin line through its middle, the tie. A chord this build does not
    /// know plays as one, so it draws as one.
    Tie,
    /// An empty cell that plays nothing: the outline alone.
    Empty,
}

impl ChordMark {
    /// The text a chord's cell shows in a cell `room` world units wide at
    /// the cell text's size: the symbol where it fits, else the root alone
    /// where it fits, never cut with "…". `None` for a mark with no text,
    /// and where not even the root fits, as on the focused tile, which
    /// draws at Full below the Full step's zoom.
    pub fn text(&self, room: f32) -> Option<&str> {
        let fits = |text: &str| crate::scene::text_width(text, crate::tile_text::LABEL_SIZE) <= room;
        match self {
            Self::Chord { symbol, .. } if fits(symbol) => Some(symbol.as_str()),
            Self::Chord { root, .. } if fits(root) => Some(root.as_str()),
            _ => None,
        }
    }
}

/// The room a chord cell's text has, in world units, where one screen
/// pixel is `px` world units: the cell's inside, less the selected-cell mark
/// and its band on each side, which keep their width in screen pixels as
/// the mark does (the canvas input's `selected_marks`). So every cell shows
/// the same text whether or not the mark is on it, and the text never
/// touches the mark at any zoom.
pub fn chord_text_room(style: &Style, px: f32) -> f32 {
    let controls = &style.canvas.controls;
    let side = f32::from(CELL_UNITS) * GRID;
    side - 2.0 * (controls.cell_inset + (style.canvas.selection.edge + controls.edge) * px)
}

/// The shapes of one chord cell inside `inner` (panel-widgets.md, Step
/// grid, Cells): a chord filled in `value`; a Rest, a tie, and an empty
/// cell outlined in `control_edge`, the Rest with a short centred bar and
/// the tie with a thin line through its middle, so the three differ by
/// shape. The marks are in `control_edge`, 3:1 on the tile (`Floor::Mark`).
pub(super) fn shapes(mark: &ChordMark, inner: Rect, style: &Style) -> Vec<Shape> {
    let controls = &style.canvas.controls;
    let (value, edge) = (style.roles.value, style.surfaces.control_edge);
    let frame = |fill: Color, border: Color| Shape::new(inner, controls.cell_radius, fill, border, controls.body_edge);
    let centre = inner.center();
    let line = |width: f32, height: f32| {
        let rect = Rect::new(
            Point::new(centre.x - width / 2.0, centre.y - height / 2.0),
            Size::new(width, height),
        );
        Shape::new(rect, 0.0, edge, edge, 0.0)
    };
    match mark {
        ChordMark::Chord { .. } => vec![frame(value, value)],
        ChordMark::Rest => vec![empty_cell(inner, style), line(inner.width / 2.0, controls.cell_strip)],
        ChordMark::Tie => vec![empty_cell(inner, style), line(inner.width, controls.edge)],
        ChordMark::Empty => vec![empty_cell(inner, style)],
    }
}
