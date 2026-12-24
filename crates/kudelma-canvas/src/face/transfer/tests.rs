//! Tests for the transfer face on the canvas: its still picture and its
//! live dot.

use super::*;
use crate::face::{Archetype, FaceView, Picture};
use kudelma_style::DARK;

/// A transfer face's layout in a 280 by 160 px area.
fn layout() -> FaceLayout {
    let view = FaceView {
        archetype: Archetype::Transfer { band: 0 },
        width: 14,
        height: 8,
        handles: Vec::new(),
        readout_rows: 0,
        readout_widths: Vec::new(),
        legend: Vec::new(),
        measured: false,
        bars_below: 0,
        name: String::new(),
    };
    FaceLayout::new(Rect::new(Point::new(0.0, 0.0), Size::new(280.0, 160.0)), &view)
}

/// With no input there is no dot; with input there is one, white, as big
/// as its token, centred on its place.
#[test]
fn the_dot_is_white_and_only_while_input_comes() {
    let layout = layout();
    assert!(marks(&layout, &TransferLive::default(), &DARK).is_empty());
    let live = TransferLive { dot: Some([0.5, 0.4]) };
    let shapes = marks(&layout, &live, &DARK);
    assert_eq!(shapes.len(), 1);
    let [x, y, width, height] = shapes[0].rect();
    assert_eq!(width, DARK.faces.contour.dot);
    let centre = layout.at(0.5, 0.4);
    assert!((x + width * 0.5 - centre.x).abs() < 1e-3);
    assert!((y + height * 0.5 - centre.y).abs() < 1e-3);
    assert_eq!(shapes[0].fill(), kudelma_ui::paint::packed(DARK.faces.now));
}

/// The still picture draws the 1:1 diagonal first, in the grid colour,
/// then the curve's pieces in the audio colour.
#[test]
fn the_picture_draws_the_diagonal_then_the_curve() {
    let layout = layout();
    let value = FaceValue {
        curves: vec![crate::face::FaceCurve {
            points: vec![[0.0, 0.0], [0.5, 0.5], [1.0, 0.7]],
            ..Default::default()
        }],
        ..FaceValue::default()
    };
    let (mut shapes, mut lines, mut over) = (Vec::new(), Vec::new(), Vec::new());
    let mut out = Picture {
        shapes: &mut shapes,
        lines: &mut lines,
        over: &mut over,
    };
    let picture = TransferPicture {
        unity: true,
        ..TransferPicture::default()
    };
    build(&layout, &value, &picture, true, &DARK, &mut out);
    assert_eq!(lines.len(), 3, "the diagonal and two pieces of curve");
    assert_eq!(lines[0].colour(), kudelma_ui::paint::packed(DARK.faces.grid));
    assert_eq!(
        lines[1].colour(),
        kudelma_ui::paint::packed(DARK.signal(kudelma_style::SignalRole::Audio))
    );
}

/// The plot is square, so one dB is as many px across as up and a 1:1
/// slope stands at 45 degrees; the width left over is shared as margins.
#[test]
fn the_plot_is_square_and_centred() {
    let layout = layout();
    assert!(
        (layout.plot.width - layout.plot.height).abs() < 1e-3,
        "{:?}",
        layout.plot
    );
    let left = layout.plot.x - layout.area.x;
    let right = layout.area.x + layout.area.width - (layout.plot.x + layout.plot.width);
    assert!((left - right).abs() < 1e-3, "{left} {right}");
}

/// A curve of the gain, as Duck's, has no 1:1 line: only the curve's
/// pieces are drawn.
#[test]
fn a_gain_curve_has_no_diagonal() {
    let layout = layout();
    let value = FaceValue {
        curves: vec![crate::face::FaceCurve {
            points: vec![[0.0, 1.0], [0.5, 1.0], [0.5, 0.0]],
            ..Default::default()
        }],
        ..FaceValue::default()
    };
    let (mut shapes, mut lines, mut over) = (Vec::new(), Vec::new(), Vec::new());
    let mut out = Picture {
        shapes: &mut shapes,
        lines: &mut lines,
        over: &mut over,
    };
    build(&layout, &value, &TransferPicture::default(), true, &DARK, &mut out);
    assert_eq!(lines.len(), 2, "two pieces of curve, no diagonal");
    let grid = kudelma_ui::paint::packed(DARK.faces.grid);
    assert!(lines.iter().all(|line| line.colour() != grid));
}

/// The axis's ends are written under the plot at its two edges where it
/// names nothing more (module-faces.md, The level form).
#[test]
fn the_ends_sit_under_the_plots_corners() {
    use crate::face::taps::Side;
    let layout = layout();
    let picture = TransferPicture {
        ends: ["\u{2212}60 dB".to_string(), "0 dB".to_string()],
        ..TransferPicture::default()
    };
    let labels = labels(&layout, &picture);
    let plot = layout.plot;
    let bottom = plot.y + plot.height;
    assert_eq!(labels.len(), 2);
    assert_eq!(
        (labels[0].0, labels[0].1.x, labels[0].2),
        ("\u{2212}60 dB", plot.x, Side::Start)
    );
    assert_eq!(
        (labels[1].0, labels[1].1.x, labels[1].2),
        ("0 dB", plot.x + plot.width, Side::End)
    );
    for (_, at, _) in &labels {
        assert!(at.y > bottom && at.y < layout.area.y + layout.area.height, "{at:?}");
    }
}

/// With an axis name, the ends move out beside the plot's corners where
/// the margins hold them, and the name stands under the plot's middle; in
/// a face with no margins the name is left out where it would touch them.
#[test]
fn an_axis_name_takes_the_room_under_the_plot() {
    use crate::face::taps::Side;
    let layout = layout();
    let picture = TransferPicture {
        ends: ["\u{2212}60 dB".to_string(), "0 dB".to_string()],
        across: "Sidechain".to_string(),
        ..TransferPicture::default()
    };
    let labels = labels(&layout, &picture);
    let plot = layout.plot;
    assert_eq!(labels.len(), 3);
    assert_eq!(labels[0].2, Side::End);
    assert!(labels[0].1.x < plot.x);
    assert_eq!(labels[1].2, Side::Start);
    assert!(labels[1].1.x > plot.x + plot.width);
    assert_eq!(
        (labels[2].0, labels[2].1.x, labels[2].2),
        ("Sidechain", plot.center_x(), Side::Centre)
    );
    assert!(labels[2].1.y > plot.y + plot.height);
    let mut narrow = layout;
    narrow.area = narrow.plot;
    narrow.plot.width = 60.0;
    let names = super::labels(&narrow, &picture);
    assert_eq!(names.len(), 2, "no room for the name: {names:?}");
}

/// The ends' labels stand under the plot clear of a handle on its floor:
/// their text's top is at least half a handle and `faces.handle.apart`
/// below the plot's bottom (module designer, 2026-12-21).
#[test]
fn the_ends_clear_a_handle_on_the_floor() {
    let layout = layout();
    let picture = TransferPicture {
        ends: ["\u{2212}60 dB".to_string(), "0 dB".to_string()],
        ..TransferPicture::default()
    };
    let size = crate::tile_text::LABEL_SIZE;
    let text_top = labels(&layout, &picture)[0].1.y - size * crate::face::LINE_HEIGHT * 0.5;
    let handle_bottom = layout.plot.y + layout.plot.height + crate::face::HANDLE_SIZE * 0.5;
    assert!(
        text_top - handle_bottom >= DARK.faces.handle.apart - 1e-3,
        "{text_top} {handle_bottom}"
    );
    assert!(text_top + size * crate::face::LINE_HEIGHT <= layout.area.y + layout.area.height + 1e-3);
}
