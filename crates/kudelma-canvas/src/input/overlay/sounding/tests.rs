//! Tests for the sounding marks of a bars grid: where each line is, and how
//! they move down together over full.

use super::*;
use crate::data_view::{GridCell, GridLaneView, GridLayout, LaneForm};
use kudelma_style::DARK;

/// A bars grid of 32 places showing `gains`.
fn grid(gains: &[f32]) -> (GridView, GridData) {
    let view = GridView {
        layout: GridLayout::Bars { width: 22, height: 7 },
        lanes: vec![GridLaneView {
            label: "Partial".into(),
            form: LaneForm::Values,
            kind: None,
        }],
        across: 32,
        steps: 32,
        larger: false,
        notes: crate::NoteSet::No,
        names: crate::data_view::LABEL_UNITS,
        scrolls: false,
        picker: false,
        under_face: false,
        adds: false,
    };
    let cells = gains.iter().map(|&gain| GridCell::new(false, bar_height(gain)));
    let data = GridData {
        lanes: vec![cells.collect()],
        gains: gains.to_vec(),
        ..GridData::default()
    };
    (view, data)
}

/// The tops of the marks at `levels` over bars at `gains`.
fn tops(gains: &[f32], levels: &[f32]) -> Vec<f32> {
    let (view, data) = grid(gains);
    let marks = shapes(&view, &data, GridPlace::new(Point::ORIGIN, 0), levels, &DARK);
    marks.iter().map(|mark| mark.rect()[1]).collect()
}

/// A mark stands at its own level's height, and a bar that sounds at no
/// level has none.
#[test]
fn a_mark_stands_at_the_sounding_level() {
    let (view, _) = grid(&[1.0; 3]);
    let place = view.cell_rect(GridPlace::new(Point::ORIGIN, 0), 0, 1);
    let marks = tops(&[1.0; 3], &[1.0, 0.1, 0.0]);
    assert_eq!(marks.len(), 2);
    assert!((marks[1] - bars::top_of(place, bar_height(0.1))).abs() < 1e-3);
}

/// A level over full moves every mark down by the same decibels, so the
/// loudest is at the top.
#[test]
fn marks_over_full_move_down_together() {
    let over = tops(&[1.0; 2], &[10.0, 1.0]);
    let under = tops(&[1.0; 2], &[1.0, 0.1]);
    assert_eq!(over, under);
}

/// A mark past the length has no bar to stand on, and is not drawn.
#[test]
fn a_mark_past_the_length_is_not_drawn() {
    assert_eq!(tops(&[1.0; 2], &[0.5; 4]).len(), 2);
}
