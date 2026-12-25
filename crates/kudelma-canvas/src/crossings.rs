//! The crossing grid's look (panel-widgets.md, Crossing grid): rows of
//! inputs, columns of outputs, and in each cell a crossing's level line,
//! its level in whole dB, and its mute.

use crate::scene::GRID;
use kudelma_style::Style;
use kudelma_ui::paint::Shape;
use kudelma_ui_core::{Color, Point, Rect, Size};

/// Grid units of the row headings' column, on the left.
pub const HEADING_COLUMNS: u8 = 3;

/// Grid units of the column headings' row, on top.
pub const HEADING_ROWS: u8 = 1;

/// What a crossing grid shows that does not change while it plays: its
/// size, its headings, and the name of each crossing.
#[derive(Debug, Clone, PartialEq)]
pub struct CrossingsView {
    /// Width and height in grid units.
    pub size: (u8, u8),
    /// The row headings, the inputs' labels, from the top.
    pub rows: Vec<String>,
    /// The column headings, the outputs' labels, from the left.
    pub columns: Vec<String>,
    /// Each crossing's name, row by row, as "In 1 to out 2": its level's
    /// label.
    pub names: Vec<String>,
    /// True for a grid exposed on a surface, which has no module header
    /// over it: its turn's mark, "↻ r", goes in its own empty top left
    /// corner (panel-widgets.md, Crossing grid, Exposed on a surface).
    pub on_surface: bool,
}

impl CrossingsView {
    /// How many cells it has.
    pub fn cells(&self) -> usize {
        self.rows.len() * self.columns.len()
    }

    /// The row and the column of cell `cell`, both from 0.
    pub fn place(&self, cell: usize) -> (usize, usize) {
        let across = self.columns.len().max(1);
        (cell / across, cell % across)
    }

    /// The cell at row `row` and column `column`.
    pub fn cell(&self, row: usize, column: usize) -> usize {
        row * self.columns.len() + column
    }
}

/// One crossing's state, as the cell draws it.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct CrossingCell {
    /// The level's place on its own mapping, from 0 (its floor) to 1.
    pub position: f32,
    /// The level in whole dB, signed: "+6", "0", "−13".
    pub number: String,
    /// The level's own text, as its knob says it: "−12.5 dB".
    pub text: String,
    /// The level's value, in its parameter's units.
    pub value: f32,
    /// True while the crossing is muted.
    pub muted: bool,
    /// True for a level of exactly 0, silence: an empty cell.
    pub silent: bool,
    /// True while an assignment that is on moves the level.
    pub modulated: bool,
    /// True while the level has assignments and every one is off: a
    /// hollow ring in place of the bar (panel-widgets.md, rule 3).
    pub assignments_off: bool,
    /// The lowest and the highest places on the level's mapping that the
    /// assignments that are on reach, low first. `None` while they reach
    /// no range: the modulation bar then runs the whole level area.
    pub reach: Option<(f32, f32)>,
    /// The live level, as a place on its mapping, while an assignment
    /// that is on moves it: a mark across the modulation bar.
    pub live: Option<f32>,
    /// What passes the crossing now: the input's level times the
    /// crossing's gain at its set value, as a place on the level's own
    /// mapping. `None` draws no bar: an unpatched input, a muted crossing,
    /// or silence below the meter's floor.
    pub pass: Option<f32>,
}

/// The state of every crossing of a grid, row by row.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct CrossingsValue {
    /// One for each crossing, in the order of its parameters.
    pub cells: Vec<CrossingCell>,
    /// How the grid is turned now (panel-widgets.md, Crossing grid,
    /// Rotation).
    pub turn: Turn,
}

/// How a turning grid is turned: every column of settings moves `rotation`
/// places to the right, wrapping, so a crossing draws under the output it
/// feeds now. A fade draws the layout it leaves, at `fading`, by `1 − mix`,
/// and the one it reaches by `mix`.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Turn {
    /// Places every column has moved right, from 0.
    pub rotation: usize,
    /// The rotation a fade leaves; `rotation` when no fade runs.
    pub fading: usize,
    /// How far the fade has gone, from 0 to 1.
    pub mix: f32,
}

impl Turn {
    /// The layouts to draw, each a rotation and its share: the one a fade
    /// leaves first, so the one it reaches draws over it. With no fade, the
    /// rotation alone, whole.
    pub fn layouts(&self) -> Vec<(usize, f32)> {
        if self.fading == self.rotation || self.mix >= 1.0 {
            return vec![(self.rotation, 1.0)];
        }
        let mix = self.mix.clamp(0.0, 1.0);
        vec![(self.fading, 1.0 - mix), (self.rotation, mix)]
    }
}

impl CrossingsView {
    /// The cell where crossing `crossing` draws at rotation `rotation`: its
    /// own row, its column moved `rotation` places right, wrapping.
    pub fn turned(&self, crossing: usize, rotation: usize) -> usize {
        let (row, column) = self.place(crossing);
        let across = self.columns.len().max(1);
        self.cell(row, (column + rotation) % across)
    }
}

/// The area of the place `place` of a grid drawn in `rect`, a cell index
/// on screen: `crossing_cell` square, `crossing_gap` from the next, centred
/// in the room right of the row headings and under the column headings.
pub fn place_rect(rect: Rect, view: &CrossingsView, place: usize, style: &Style) -> Rect {
    let controls = &style.canvas.controls;
    let (row, column) = view.place(place);
    let pitch = controls.crossing_cell + controls.crossing_gap;
    let room = Rect::new(
        Point::new(
            rect.x + f32::from(HEADING_COLUMNS) * GRID,
            rect.y + f32::from(HEADING_ROWS) * GRID,
        ),
        Size::new(
            rect.width - f32::from(HEADING_COLUMNS) * GRID,
            rect.height - f32::from(HEADING_ROWS) * GRID,
        ),
    );
    let span = |count: usize| count as f32 * pitch - controls.crossing_gap;
    let left = room.x + (room.width - span(view.columns.len())) / 2.0;
    let top = room.y + (room.height - span(view.rows.len())) / 2.0;
    Rect::new(
        Point::new(left + column as f32 * pitch, top + row as f32 * pitch),
        Size::new(controls.crossing_cell, controls.crossing_cell),
    )
}

/// The area where crossing `crossing` draws at rotation `rotation`
/// (panel-widgets.md, Crossing grid, Rotation).
pub fn cell_rect(rect: Rect, view: &CrossingsView, crossing: usize, rotation: usize, style: &Style) -> Rect {
    place_rect(rect, view, view.turned(crossing, rotation), style)
}

/// The crossing drawn under `point` at rotation `rotation`, if any: a
/// press between cells hits none.
pub fn cell_at(rect: Rect, view: &CrossingsView, point: Point, rotation: usize, style: &Style) -> Option<usize> {
    (0..view.cells()).find(|&crossing| cell_rect(rect, view, crossing, rotation, style).contains(point))
}

/// The words a turned crossing adds to its hover text and its slider's
/// description: "Now feeds out 2", naming the output it feeds now. `None`
/// while the grid is not turned (panel-widgets.md, Crossing grid,
/// Rotation).
pub fn feeds_now(view: &CrossingsView, crossing: usize, rotation: usize) -> Option<String> {
    let across = view.columns.len().max(1);
    if rotation.is_multiple_of(across) {
        return None;
    }
    let (_, column) = view.place(view.turned(crossing, rotation));
    let heading = view.columns.get(column)?;
    let mut letters = heading.chars();
    let first: String = letters.next()?.to_lowercase().collect();
    Some(format!("Now feeds {first}{}", letters.as_str()))
}

/// The rotation a grid's value draws its crossings at, and its pointer and
/// keys go by: the one a fade reaches (panel-widgets.md, Crossing grid,
/// Rotation). 0 with no value.
pub fn rotation(value: Option<&crate::WidgetValue>) -> usize {
    value
        .and_then(|value| value.crossings.as_ref())
        .map_or(0, |value| value.turn.rotation)
}

/// The strip along the foot of a cell that holds its number.
pub fn strip(cell: Rect, style: &Style) -> Rect {
    let height = style.canvas.controls.crossing_strip;
    Rect::new(
        Point::new(cell.x, cell.y + cell.height - height),
        Size::new(cell.width, height),
    )
}

/// How far in from each side of a cell its level line stands, and its
/// number's room ends.
pub fn inset(style: &Style) -> f32 {
    style.canvas.controls.crossing_inset
}

/// The level line's centre height in a cell, for a level at `position` on
/// its mapping: the floor at the foot of the level area, over the strip,
/// and the top of the mapping `crossing_inset` under the cell's top, so the
/// line never reads as the cell's edge.
pub fn line_y(cell: Rect, position: f32, style: &Style) -> f32 {
    let half = style.canvas.controls.crossing_line / 2.0;
    let top = cell.y + inset(style) + half;
    let bottom = strip(cell, style).y - half;
    bottom - position.clamp(0.0, 1.0) * (bottom - top)
}

/// The shapes of a crossing grid drawn in `rect`: a sunk slot for each
/// cell, then each crossing's darkening, bar, level line (dashed and dim
/// while muted) or empty dot, and modulation bar, in the cell its
/// rotation puts it in. A fade draws the layout it leaves and the one it
/// reaches, each by its share. Its words are text in the paint list, and a
/// pressed cell's mark is in the overlay.
pub fn shapes(rect: Rect, view: &CrossingsView, value: Option<&crate::WidgetValue>, style: &Style) -> Vec<Shape> {
    let controls = &style.canvas.controls;
    let value = value.and_then(|value| value.crossings.as_ref());
    let mut shapes: Vec<Shape> = (0..view.cells())
        .map(|index| crate::controls::slot(place_rect(rect, view, index, style), controls.cell_radius, style))
        .collect();
    let Some(value) = value else {
        // No value yet: every cell is empty.
        shapes.extend((0..view.cells()).map(|index| dot(place_rect(rect, view, index, style), 1.0, style)));
        return shapes;
    };
    // A place shows the empty dot only when every layout drawn leaves it
    // empty: over another layout's line, a dot would say "nothing here".
    let mut lit = vec![false; view.cells()];
    for (rotation, share) in value.turn.layouts() {
        for (crossing, state) in value.cells.iter().enumerate().take(view.cells()) {
            let cell = cell_rect(rect, view, crossing, rotation, style);
            shapes.extend(crossing_shapes(cell, state, share, style));
            if !state.silent
                && let Some(place) = lit.get_mut(view.turned(crossing, rotation))
            {
                *place = true;
            }
        }
    }
    shapes.extend(
        (0..view.cells())
            .filter(|&place| !lit[place])
            .map(|place| dot(place_rect(rect, view, place, style), 1.0, style)),
    );
    shapes
}

/// One crossing's shapes in `cell`, each colour's alpha times `share`.
fn crossing_shapes(cell: Rect, state: &CrossingCell, share: f32, style: &Style) -> Vec<Shape> {
    let controls = &style.canvas.controls;
    let mut shapes = Vec::new();
    // Muted shows on a silent cell too, so a mute is never unseen.
    if state.muted {
        shapes.push(Shape::new(
            cell,
            controls.cell_radius,
            style.slot_silenced().faded(share),
            Color::TRANSPARENT,
            0.0,
        ));
    }
    if let Some(pass) = state.pass {
        shapes.push(pass_bar(cell, pass, share, style));
    }
    if !state.silent {
        shapes.extend(level_line(cell, state, share, style));
    }
    if state.modulated {
        shapes.extend(modulation_bar(cell, state, share, style));
    } else if state.assignments_off {
        shapes.push(off_ring(cell, share, style));
    }
    shapes
}

/// The faint dot of an empty cell (ADR-0096), by `share`.
fn dot(cell: Rect, share: f32, style: &Style) -> Shape {
    let side = style.canvas.controls.cell_dot;
    let centre = cell.center();
    let colour = style.surfaces.control_edge.faded(share);
    Shape::new(
        Rect::new(
            Point::new(centre.x - side / 2.0, centre.y - side / 2.0),
            Size::new(side, side),
        ),
        side / 2.0,
        colour,
        colour,
        0.0,
    )
}

/// The bar of what passes a crossing now: in the audio colour at the slot
/// meter's alpha, rising from the top of the strip to `pass` on the level's
/// mapping, so it meets the line where the input is at full scale. It is
/// never lower than `crossing_pass_least`, and never enters the strip
/// (panel-widgets.md, Crossing grid).
fn pass_bar(cell: Rect, pass: f32, share: f32, style: &Style) -> Shape {
    let controls = &style.canvas.controls;
    let bottom = strip(cell, style).y;
    let top = line_y(cell, pass, style).min(bottom - controls.crossing_pass_least);
    Shape::new(
        Rect::new(
            Point::new(cell.x + controls.crossing_pass_inset, top),
            Size::new(cell.width - 2.0 * controls.crossing_pass_inset, bottom - top),
        ),
        0.0,
        style.slot_meter().faded(share),
        Color::TRANSPARENT,
        0.0,
    )
}

/// A modulated crossing's mark, as a fader's bar (panel-widgets.md, rule
/// 3): a bar in the assignment colour up the left edge of its level area,
/// above the strip, from the lowest to the highest level the assignments
/// reach, or the whole area with no range, and a mark across it at the
/// live level (panel-widgets.md, Crossing grid).
fn modulation_bar(cell: Rect, state: &CrossingCell, share: f32, style: &Style) -> Vec<Shape> {
    let controls = &style.canvas.controls;
    let left = cell.x + controls.crossing_modulation_inset;
    let (top, bottom) = match state.reach {
        Some((low, high)) => (line_y(cell, high, style), line_y(cell, low, style)),
        None => (
            cell.y + controls.crossing_modulation_inset,
            cell.y + cell.height - controls.crossing_strip,
        ),
    };
    let bar = |x: f32, y: f32, width: f32, height: f32| {
        Shape::new(
            Rect::new(Point::new(x, y), Size::new(width, height.max(0.0))),
            0.0,
            style.roles.assignment.faded(share),
            Color::TRANSPARENT,
            0.0,
        )
    };
    let mut shapes = vec![bar(left, top, controls.crossing_modulation, bottom - top)];
    if let Some(live) = state.live {
        let thick = controls.crossing_line;
        let y = line_y(cell, live, style) - thick / 2.0;
        shapes.push(bar(left, y, controls.crossing_modulation_mark, thick));
    }
    shapes
}

/// The hollow ring of a level whose assignments are all off, as on every
/// control (panel-widgets.md, rule 3): the modulation dot's size, in the
/// cell's top left corner, where the bar starts.
fn off_ring(cell: Rect, share: f32, style: &Style) -> Shape {
    let controls = &style.canvas.controls;
    let radius = controls.modulation_dot;
    let inset = controls.crossing_modulation_inset;
    Shape::new(
        Rect::new(
            Point::new(cell.x + inset, cell.y + inset),
            Size::new(radius * 2.0, radius * 2.0),
        ),
        radius,
        Color::TRANSPARENT,
        style.roles.assignment.faded(share),
        style.canvas.knob.ring,
    )
}

/// A cell's level line: one bar across, or dashes (`crossing_dash`) in dim
/// text while the crossing is muted.
fn level_line(cell: Rect, state: &CrossingCell, share: f32, style: &Style) -> Vec<Shape> {
    let [dash, space] = style.canvas.controls.crossing_dash;
    let thick = style.canvas.controls.crossing_line;
    let y = line_y(cell, state.position, style) - thick / 2.0;
    let (left, right) = (cell.x + inset(style), cell.x + cell.width - inset(style));
    let piece = |from: f32, to: f32, colour: Color| {
        Shape::new(
            Rect::new(Point::new(from, y), Size::new(to - from, thick)),
            0.0,
            colour,
            Color::TRANSPARENT,
            0.0,
        )
    };
    if !state.muted {
        return vec![piece(left, right, style.surfaces.text.faded(share))];
    }
    let mut dashes = Vec::new();
    let mut from = left;
    while from < right {
        dashes.push(piece(
            from,
            (from + dash).min(right),
            style.surfaces.text_dim.faded(share),
        ));
        from += dash + space;
    }
    dashes
}

#[cfg(test)]
mod tests;
