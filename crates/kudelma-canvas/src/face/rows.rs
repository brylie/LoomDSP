//! The rows form of the Event lanes face: rows of steps stacked as they
//! grow, the newest at the bottom (module-faces.md, The rows form). Growing
//! Pattern draws it. The rows are the still picture, built when one grows;
//! the step that plays is live, drawn by the overlay.

use super::FaceLayout;
use kudelma_style::{SignalRole, Style};
use kudelma_ui::paint::Shape;
use kudelma_ui_core::{Color, Point, Rect, Size};

/// How many rows the face has room for: the one that plays and ten before
/// it. The room is fixed, so a step keeps its size as rows grow.
pub const ROWS: usize = 11;

/// What a rows face draws, from the module's read-out.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct RowsPicture {
    /// How many steps stand side by side.
    pub steps: usize,
    /// The rows, the newest first: bit `i` is step `i`, 1 when live.
    pub rows: Vec<u32>,
}

impl RowsPicture {
    /// True when step `step`, from 0, of the row that plays is live.
    pub fn plays(&self, step: usize) -> bool {
        self.rows.first().is_some_and(|row| live(*row, step))
    }
}

/// True when step `step` of `row` is live.
fn live(row: u32, step: usize) -> bool {
    step < 32 && row >> step & 1 == 1
}

/// Where step `step` stands in the row that is `age` rows old, 0 for the
/// newest at the bottom.
pub fn cell(layout: &FaceLayout, steps: usize, age: usize, step: usize, style: &Style) -> Rect {
    let rows = &style.faces.rows;
    let plot = layout.plot;
    let across = plot.width / steps.max(1) as f32;
    // A gap as wide as the cell beside it would read as an empty step.
    let gap = if across < rows.gap * 4.0 {
        rows.tight_gap
    } else {
        rows.gap
    };
    let up = plot.height / ROWS as f32;
    let top = plot.y + (ROWS - 1 - age.min(ROWS - 1)) as f32 * up;
    Rect::new(
        Point::new(plot.x + step as f32 * across + gap * 0.5, top + rows.gap * 0.5),
        Size::new((across - gap).max(0.0), (up - rows.gap).max(0.0)),
    )
}

/// One filled step.
fn filled(cell: Rect, colour: Color, style: &Style) -> Shape {
    let radius = style.faces.rows.radius.min(cell.width * 0.5).min(cell.height * 0.5);
    Shape::new(cell, radius, colour, Color::TRANSPARENT, 0.0)
}

/// The still picture: every step of the row that plays, and the live steps
/// of the rows before it, fainter with age. `full` is false at the reduced
/// zoom step, which leaves the empty steps out.
pub(crate) fn build(layout: &FaceLayout, picture: &RowsPicture, full: bool, style: &Style, shapes: &mut Vec<Shape>) {
    let steps = picture.steps;
    for (age, &row) in picture.rows.iter().enumerate().take(ROWS) {
        for step in 0..steps {
            let colour = match (age, live(row, step)) {
                (0, true) => style.signal(SignalRole::Gate),
                (0, false) if full => style.surfaces.slot,
                (_, false) => continue,
                (_, true) => style.grown_row((age - 1) as f32 / (ROWS - 2) as f32),
            };
            shapes.push(filled(cell(layout, steps, age, step, style), colour, style));
        }
    }
}

/// The live mark: the step that plays, counted from 1, white when it is
/// live and dim when it is not, so a rest shows where the playhead is too.
/// Nothing before the first step, or for a step past the row.
pub(crate) fn mark(layout: &FaceLayout, picture: &RowsPicture, step: usize, style: &Style) -> Option<Shape> {
    let step = step.checked_sub(1).filter(|step| *step < picture.steps)?;
    let colour = if picture.plays(step) {
        style.faces.now
    } else {
        style.surfaces.text_dim
    };
    Some(filled(cell(layout, picture.steps, 0, step, style), colour, style))
}

#[cfg(test)]
mod tests;
