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
    /// A chord: filled, with its root ("Bb", "4") and under it the short
    /// sign of its shape ("m", "maj7").
    Chord {
        /// The chord's root.
        root: String,
        /// The sign of its shape, and nothing for a major chord, whose root
        /// stands alone.
        shape: String,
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
    /// The two lines a chord's cell shows where one screen pixel is `px`
    /// world units: its root, and the sign of its shape, which is empty for
    /// a major chord. `None` for a mark with no text, and where one of the
    /// two does not fit, as on the focused tile, which draws at Full below
    /// the Full step's zoom: a root without its shape would name another
    /// chord, so the cell then shows neither, and nothing is ever cut.
    pub fn lines(&self, style: &Style, px: f32) -> Option<(&str, &str)> {
        let Self::Chord { root, shape } = self else {
            return None;
        };
        let text = &style.canvas.text;
        let fits = |line: &str, size: f32| crate::scene::text_width(line, size) <= chord_text_room(style, px);
        (fits(root, text.label) && fits(shape, text.badge)).then_some((root.as_str(), shape.as_str()))
    }
}

/// The room each line of a chord cell's text has, in world units, where one
/// screen pixel is `px` world units: the cell's inside, less the
/// selected-cell mark on each side, which keeps its width in screen pixels
/// (the canvas input's `selected_marks`). So every cell shows the same text
/// whether or not the mark is on it, and the text never goes under the mark
/// at any zoom. The longest signs reach into the band inside the mark.
pub fn chord_text_room(style: &Style, px: f32) -> f32 {
    let side = f32::from(CELL_UNITS) * GRID;
    side - 2.0 * (style.canvas.controls.cell_inset + style.canvas.selection.edge * px)
}

/// How far the middle of a chord cell's root is above the cell's middle, and
/// the middle of its shape under it, in world units: the two lines stand on
/// each other, centred as one block. They are set solid, a line as high as
/// its text and no more, since no sign goes far below its line: so the
/// shape stays clear of the selected-cell mark.
pub(crate) fn chord_line_offsets(style: &Style) -> (f32, f32) {
    let text = &style.canvas.text;
    let half = |size: f32| size * 0.5;
    (half(text.badge), half(text.label))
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
