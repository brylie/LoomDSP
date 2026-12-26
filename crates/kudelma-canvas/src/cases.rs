//! Where the squares of a Rule squares widget lie, what they draw, and what
//! each one says (panel-widgets.md, Rule squares). Eight cases stand side by
//! side, case 7 at the left and case 0 at the right, so the squares read as
//! the rule's binary number. Each case is the three cells it is for, and
//! under them the square that a press flips.

use crate::Detail;
use kudelma_style::Style;
use kudelma_ui::paint::Shape;
use kudelma_ui_core::{Color, Point, Rect, Size};

/// How many cases a rule has.
pub const CASES: usize = 8;

/// Each square's name, by its place from the left: the three cells of its
/// case. It does not say what the case gives, so it stays the same when the
/// square flips.
const NAMES: [&str; CASES] = [
    "Left live, step live, right live",
    "Left live, step live, right empty",
    "Left live, step empty, right live",
    "Left live, step empty, right empty",
    "Left empty, step live, right live",
    "Left empty, step live, right empty",
    "Left empty, step empty, right live",
    "Left empty, step empty, right empty",
];

/// The case the square at `place`, from the left, is for: the three cells
/// (left, step, right) read as a binary number.
fn case(place: usize) -> usize {
    CASES - 1 - place.min(CASES - 1)
}

/// The name of the square at `place` from the left.
pub fn case_name(place: usize) -> &'static str {
    NAMES[place.min(CASES - 1)]
}

/// What the square at `place` gives now, in words.
pub fn case_gives(rule: u8, place: usize) -> &'static str {
    if case_live(rule, place) {
        "Gives a live step"
    } else {
        "Gives an empty step"
    }
}

/// The rule a control at `position` is set to. The position is the rule
/// itself, as a choice's is its index.
pub fn rule_at(position: f32) -> u8 {
    // A cast from a float holds at the ends, and NaN gives 0.
    position.round() as u8
}

/// True when the case of the square at `place` gives a live step.
pub fn case_live(rule: u8, place: usize) -> bool {
    rule >> case(place) & 1 == 1
}

/// The position of `rule` with the square at `place` flipped.
pub fn case_flipped(rule: u8, place: usize) -> f32 {
    f32::from(rule ^ (1 << case(place)))
}

/// One case's share of the widget, which takes its press: its cells, its
/// square, and the room round them. The cases keep clear of the widget's
/// sides, so they line up with the rows under them.
fn case_area(rect: Rect, place: usize, style: &Style) -> Rect {
    let side = style.canvas.controls.case_side;
    let wide = (rect.width - 2.0 * side) / CASES as f32;
    Rect::new(
        Point::new(rect.x + side + place as f32 * wide, rect.y),
        Size::new(wide, rect.height),
    )
}

/// The square at `place` from the left.
pub fn case_square(rect: Rect, place: usize, style: &Style) -> Rect {
    let size = style.canvas.controls.case_square;
    let area = case_area(rect, place, style);
    let foot = area.y + area.height - style.canvas.controls.case_foot;
    Rect::new(
        Point::new(area.center_x() - size * 0.5, foot - size),
        Size::new(size, size),
    )
}

/// Cell `cell` of the case at `place`: 0 is the left neighbour, 1 the step
/// itself, and 2 the right neighbour.
fn case_cell(rect: Rect, place: usize, cell: usize, style: &Style) -> Rect {
    let controls = &style.canvas.controls;
    let square = case_square(rect, place, style);
    let (size, gap) = (controls.case_cell, controls.case_cell_gap);
    let left = square.center_x() - size * 1.5 - gap;
    Rect::new(
        Point::new(left + cell as f32 * (size + gap), square.y - controls.case_gap - size),
        Size::new(size, size),
    )
}

/// The case under `at`, by its place from the left, or `None` off the
/// widget. The whole case takes the press, so none falls between two.
pub fn case_at(rect: Rect, at: Point, style: &Style) -> Option<usize> {
    (0..CASES).find(|&place| {
        let area = case_area(rect, place, style);
        at.x >= area.x && at.x < area.x + area.width && at.y >= area.y && at.y < area.y + area.height
    })
}

/// The next square from `place`, one step `forward` or back, stopping at
/// the ends.
pub(crate) fn step(place: usize, forward: bool) -> usize {
    if forward {
        (place + 1).min(CASES - 1)
    } else {
        place.saturating_sub(1)
    }
}

/// The squares, lit where their case gives a live step, and over each the
/// three cells of its case, live ones in the colour of the rows already
/// grown. The reduced zoom step leaves the cells out.
pub(crate) fn shapes(rect: Rect, position: f32, detail: Detail, style: &Style) -> Vec<Shape> {
    let rule = rule_at(position);
    let mut shapes = Vec::with_capacity(CASES * 6);
    for place in 0..CASES {
        shapes.extend(crate::controls::button(
            case_square(rect, place, style),
            case_live(rule, place),
            style,
        ));
        if detail != Detail::Full {
            continue;
        }
        for cell in 0..3 {
            let colour = if case(place) >> (2 - cell) & 1 == 1 {
                style.grown_row(0.0)
            } else {
                style.surfaces.slot
            };
            shapes.push(Shape::new(
                case_cell(rect, place, cell, style),
                style.faces.rows.radius,
                colour,
                Color::TRANSPARENT,
                0.0,
            ));
        }
    }
    shapes
}

#[cfg(test)]
mod tests;
