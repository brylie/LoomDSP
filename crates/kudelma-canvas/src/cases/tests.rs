use super::*;
use kudelma_style::DARK;

/// The widget's area as a panel gives it: 16 by 3 grid units of 20 px.
fn area() -> Rect {
    Rect::new(Point::new(40.0, 60.0), Size::new(320.0, 60.0))
}

/// Rule 30 is 00011110 in binary, and its squares read the same from the
/// left (S. Wolfram, Reviews of Modern Physics 55, 1983, page 603).
#[test]
fn the_squares_read_as_the_rules_binary_number() {
    let lit: Vec<bool> = (0..CASES).map(|place| case_live(30, place)).collect();
    assert_eq!(lit, [false, false, false, true, true, true, true, false]);
}

/// A flip changes its own case and no other, and a second one puts the rule
/// back, for every rule and square.
#[test]
fn a_flip_changes_one_case() {
    for rule in 0..=255u8 {
        assert_eq!(rule_at(f32::from(rule)), rule);
        for place in 0..CASES {
            let next = rule_at(case_flipped(rule, place));
            for other in 0..CASES {
                let same = case_live(next, other) == case_live(rule, other);
                assert_eq!(same, other != place, "rule {rule}, square {place}");
            }
            assert_eq!(rule_at(case_flipped(next, place)), rule);
        }
    }
}

/// A square's name says the cells its picture shows, and the rule decides
/// only what it gives.
#[test]
fn a_name_says_the_cells_of_its_case() {
    for place in 0..CASES {
        let words: Vec<bool> = case_name(place)
            .split(", ")
            .map(|part| part.ends_with("live"))
            .collect();
        let cells: Vec<bool> = (0..3).map(|cell| case(place) >> (2 - cell) & 1 == 1).collect();
        assert_eq!(words, cells, "square {place}");
    }
    assert_eq!(case_name(3), "Left live, step empty, right empty");
    assert_eq!(case_gives(30, 3), "Gives a live step");
    assert_eq!(case_gives(30, 0), "Gives an empty step");
}

/// Every square is a 24 by 24 px target (WCAG 2.2, SC 2.5.8) inside its own
/// case, which takes the press on its cells and in the gaps too.
#[test]
fn a_case_takes_every_press_on_it() {
    for place in 0..CASES {
        let square = case_square(area(), place, &DARK);
        assert!(square.width >= 24.0 && square.height >= 24.0);
        assert!(square.y + square.height <= area().y + area().height);
        assert_eq!(case_at(area(), square.center(), &DARK), Some(place));
        for cell in 0..3 {
            let cell = case_cell(area(), place, cell, &DARK);
            assert!(cell.y >= area().y && cell.y + cell.height < square.y);
            assert_eq!(case_at(area(), cell.center(), &DARK), Some(place));
        }
    }
    assert_eq!(case_at(area(), Point::new(39.0, 80.0), &DARK), None);
    assert_eq!(case_at(area(), Point::new(200.0, 121.0), &DARK), None);
}

/// The cases line up with the rows under them: the first cell starts, and
/// the last ends, within a pixel of where the rows do.
#[test]
fn the_cases_line_up_with_the_rows() {
    use crate::face::{Archetype, FaceLayout, FaceView, rows};
    let face = Rect::new(area().position(), Size::new(area().width, 280.0));
    let view = FaceView {
        bars_below: 0,
        archetype: Archetype::Rows { band: 3 },
        width: 16,
        height: 14,
        handles: Vec::new(),
        readout_rows: 0,
        readout_widths: Vec::new(),
        legend: Vec::new(),
        measured: false,
        name: String::new(),
    };
    let layout = FaceLayout::new(face, &view);
    let row = |step| rows::cell(&layout, 16, 0, step, &DARK);
    let first = case_cell(area(), 0, 0, &DARK);
    let last = case_cell(area(), CASES - 1, 2, &DARK);
    assert!((first.x - row(0).x).abs() < 1.0, "{} and {}", first.x, row(0).x);
    let (end, row_end) = (last.x + last.width, row(15).x + row(15).width);
    assert!((end - row_end).abs() < 1.0, "{end} and {row_end}");
}

/// The gap between two groups of cells is at least twice the gap inside
/// one, so each group reads as its own square's.
#[test]
fn a_group_of_cells_stands_apart_from_the_next() {
    let gap = |left: Rect, right: Rect| right.x - (left.x + left.width);
    let inside = gap(case_cell(area(), 0, 0, &DARK), case_cell(area(), 0, 1, &DARK));
    let between = gap(case_cell(area(), 0, 2, &DARK), case_cell(area(), 1, 0, &DARK));
    assert!(between >= inside * 2.0, "{between} and {inside}");
}

/// The reduced zoom step keeps the squares and leaves out the 24 cells.
#[test]
fn the_reduced_step_drops_the_cells() {
    let full = shapes(area(), 30.0, Detail::Full, &DARK).len();
    let reduced = shapes(area(), 30.0, Detail::Reduced, &DARK).len();
    assert_eq!(full - reduced, 24);
    assert!(reduced >= CASES);
}
