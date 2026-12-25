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
    let low = phase(&[[0.0, 0.75], [0.1, 0.55], [1.0, 0.5]], [0.0, 0.75]);
    let low = places(&low);
    assert_eq!(low[0], ("0", Side::End), "the handle's line is at the left");
    assert_eq!(low.len(), 3, "{low:?}");
}

/// A label with the curve through both its ends is left out, and none ever
/// stands on the curve.
#[test]
fn a_label_with_no_free_place_is_left_out() {
    let flat = phase(&[[0.0, 0.03], [1.0, 0.03]], [0.5, 0.03]);
    assert_eq!(places(&flat), [("0", Side::Start), ("½ cycle", Side::Start)]);
}
