//! Tests for the phase axis: its lines, and labels the curve never crosses.

use super::*;
use crate::face::FacePicture;
use kudelma_style::DARK;

/// A phase face's layout, 240 by 120 px with one row of readouts.
fn layout() -> FaceLayout {
    FaceLayout::curve(Rect::new(Point::ORIGIN, Size::new(240.0, 120.0)), 1)
}

/// A face with one line through `points` and a handle at `handle`.
fn phase(points: &[[f32; 2]], handle: [f32; 2]) -> FaceValue {
    FaceValue {
        curves: vec![FaceCurve {
            points: points.to_vec(),
            ..FaceCurve::default()
        }],
        handles: vec![HandlePlace {
            x: handle[0],
            y: handle[1],
            shown: true,
            ..HandlePlace::default()
        }],
        picture: FacePicture::Phase,
        ..FaceValue::default()
    }
}

/// The labels' texts and sides.
fn places(value: &FaceValue) -> Vec<(&'static str, Side)> {
    labels(&layout(), value)
        .into_iter()
        .map(|(text, _, side)| (text, side))
        .collect()
}

/// A line at 0, half a cycle, and one cycle, evenly down the plot.
#[test]
fn a_line_marks_each_half_cycle() {
    let layout = layout();
    let middles: Vec<f32> = lines(&layout, &DARK)
        .iter()
        .map(|shape| shape.rect()[1] + shape.rect()[3] * 0.5)
        .collect();
    let plot = layout.plot;
    let wanted = [plot.y, plot.center_y(), plot.y + plot.height];
    assert_eq!(middles.len(), wanted.len());
    for (at, want) in middles.iter().zip(wanted) {
        assert!((at - want).abs() < 1e-3, "{at} for {want}");
    }
}

/// With the turn in the middle every label is at the left; where the curve
/// runs down the left end, the labels in its way go to the right.
#[test]
fn a_label_moves_out_of_the_curves_way() {
    let middle = phase(&[[0.0, 1.0], [0.4, 0.95], [0.6, 0.55], [1.0, 0.5]], [0.5, 0.75]);
    assert_eq!(
        places(&middle),
        [("0", Side::Start), ("½ cycle", Side::Start), ("1 cycle", Side::Start)]
    );
    let low = phase(&[[0.0, 0.75], [0.1, 0.55], [1.0, 0.5]], [0.1, 0.55]);
    assert_eq!(
        places(&low),
        [("0", Side::Start), ("½ cycle", Side::End), ("1 cycle", Side::End)],
        "the handle's line runs through the two wide ones, and past the 0"
    );
}

/// A label is raised where the curve lies on its line at both ends, so the
/// axis's end keeps its name, and its letters, the tail of the y included,
/// stay clear of the curve and the line. "0" goes down the same way.
#[test]
fn a_label_is_raised_off_a_curve_on_its_line() {
    let layout = layout();
    let clear = DARK.faces.phase_label_clear + DARK.faces.curve.width * 0.5 - 0.02;
    let size = crate::tile_text::LABEL_SIZE;
    for (y, name) in [(0.0, "1 cycle"), (0.05, "1 cycle"), (1.0, "0"), (0.95, "0")] {
        let value = phase(&[[0.0, y], [1.0, y]], [0.5, y]);
        let labels = labels(&layout, &value);
        assert_eq!(labels.len(), 3, "{name} has a place at {y}");
        let (_, at, _) = labels.iter().find(|(text, ..)| *text == name).unwrap();
        let curve = layout.at(0.0, y).y;
        let gap = if y < 0.5 {
            curve - (at.y + size * DESCENT)
        } else {
            (at.y - size * ASCENT) - curve
        };
        assert!(gap >= clear, "{name}: {gap} px from the curve at {y}");
    }
}

/// A label with a handle's line at one end and a curve over the whole height
/// at the other has no free place, so it is left out.
#[test]
fn a_label_with_no_free_place_is_left_out() {
    let blocked = phase(
        &[
            [0.0, 0.5],
            [0.8, 0.0],
            [0.955, 0.0],
            [0.965, 1.0],
            [0.975, 0.0],
            [0.985, 1.0],
        ],
        [0.05, 0.0],
    );
    assert_eq!(places(&blocked), []);
}

/// A label keeps its clearance from the edge of a handle's dotted line, not
/// from the middle of it.
#[test]
fn a_label_stands_clear_of_the_dotted_lines_edge() {
    let layout = layout();
    let clear = DARK.faces.phase_label_clear + DARK.faces.cutoff_line.width * 0.5;
    let side = |gap: f32| {
        let x = (DARK.faces.line.tick - clear - gap) / layout.plot.width;
        places(&phase(&[[0.0, 0.5], [1.0, 0.5]], [x, 0.0]))[0]
    };
    assert_eq!(side(0.1), ("0", Side::Start));
    assert_eq!(side(-0.1), ("0", Side::End), "a little too near");
}
