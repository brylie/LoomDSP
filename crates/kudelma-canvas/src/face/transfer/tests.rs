//! Tests for the transfer face on the canvas: its still picture and its
//! live dot.

use super::*;
use crate::face::{Archetype, FaceView, Picture};
use kudelma_style::DARK;

/// A transfer face's layout in a 280 by 160 px area.
fn layout() -> FaceLayout {
    let view = FaceView {
        archetype: Archetype::Transfer { band: 0, ends: true },
        width: 14,
        height: 8,
        handles: Vec::new(),
        readout_rows: 0,
        readout_widths: Vec::new(),
        legend: Vec::new(),
        measured: false,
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
    let live = TransferLive {
        dot: Some([0.5, 0.4]),
        reach: None,
    };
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
/// slope stands at 45 degrees. It stands at the well's left, and the words'
/// column takes the width at its right (module-faces.md, rule G8 on a
/// transfer face).
#[test]
fn the_plot_is_square_at_the_left_with_the_words_beside_it() {
    let layout = layout();
    assert!(
        (layout.plot.width - layout.plot.height).abs() < 1e-3,
        "{:?}",
        layout.plot
    );
    assert!((layout.plot.x - layout.area.x - crate::face::HANDLE_MARGIN).abs() < 1e-3);
    let column = layout.words.expect("a column for the words");
    assert!((column.x - (layout.plot.x + layout.plot.width) - DARK.faces.curve.words_gap).abs() < 1e-3);
    assert!((column.y - layout.plot.y).abs() < 1e-3, "top-aligned");
    assert!(column.x + column.width <= layout.area.x + layout.area.width);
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

/// With the plot at the well's left there is no margin beside its
/// corners, so the ends stay under them; the axis's name stands under the
/// plot's middle only where it clears them by `faces.taps.label_room`.
#[test]
fn an_axis_name_stands_under_the_plot_only_where_it_clears_the_ends() {
    use crate::face::taps::Side;
    let layout = layout();
    let picture = TransferPicture {
        ends: ["\u{2212}60 dB".to_string(), "0 dB".to_string()],
        across: "Sidechain".to_string(),
        ..TransferPicture::default()
    };
    let labels = labels(&layout, &picture);
    let plot = layout.plot;
    assert_eq!((labels[0].1.x, labels[0].2), (plot.x, Side::Start));
    assert_eq!((labels[1].1.x, labels[1].2), (plot.x + plot.width, Side::End));
    let mut wide = layout;
    wide.plot.width = 400.0;
    wide.area.width = 400.0 + 2.0 * crate::face::HANDLE_MARGIN;
    let named = super::labels(&wide, &picture);
    assert_eq!(named.len(), 3, "room for the name: {named:?}");
    assert_eq!(
        (named[2].0, named[2].1.x, named[2].2),
        ("Sidechain", wide.plot.center_x(), Side::Centre)
    );
    let mut narrow = layout;
    narrow.plot.width = 60.0;
    assert_eq!(super::labels(&narrow, &picture).len(), 2, "no room for the name");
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

/// The part of a curve between two places starts and ends on them, on the
/// line, and a span past the curve draws all of it.
#[test]
fn the_reach_is_cut_on_the_curve() {
    let curve = [[0.0, 0.0], [0.5, 0.5], [1.0, 0.5]];
    let part = between(&curve, [0.25, 0.75]);
    assert_eq!(part, [[0.25, 0.25], [0.5, 0.5], [0.75, 0.5]]);
    assert_eq!(between(&curve, [0.0, 1.0]), curve);
    assert!(between(&curve, [0.5, 0.5]).is_empty());
}

/// The part the sound uses is white, with its span on the floor, and the
/// handle is drawn over it.
#[test]
fn the_reach_is_white_and_under_the_handle() {
    let layout = layout();
    let value = FaceValue {
        curves: vec![crate::face::FaceCurve {
            points: vec![[0.0, 0.0], [0.5, 0.5], [1.0, 1.0]],
            ..Default::default()
        }],
        handles: vec![crate::face::HandlePlace {
            x: 0.65,
            y: 0.65,
            shown: true,
            lifted: None,
        }],
        picture: crate::face::FacePicture::Transfer(TransferPicture::default()),
        ..FaceValue::default()
    };
    let shapes = reach_marks(&layout, &value, [0.25, 0.75], true, &DARK);
    let white = kudelma_ui::paint::packed(DARK.faces.now);
    let handle = crate::face::handle_marks(&layout, &value, &DARK);
    assert_eq!(
        shapes.len(),
        3 + handle.len(),
        "two pieces of curve, the span, and the handle"
    );
    assert!(shapes[..3].iter().all(|shape| shape.fill() == white));
    assert!(
        shapes[3..].iter().all(|shape| shape.fill() != white),
        "the handle is drawn over the white"
    );
}

/// The words stand right of the square plot, top-aligned with it, one fact
/// a line, and a face with no ends writes nothing under the plot
/// (module-faces.md, rule G8 on a transfer face).
#[test]
fn the_words_stand_beside_the_plot_one_a_line() {
    let layout = layout();
    let picture = TransferPicture {
        lines: vec!["Drive +12 dB".to_string(), "Overdrive".to_string()],
        ..TransferPicture::default()
    };
    assert!(labels(&layout, &picture).is_empty());
    let lines = word_lines(&layout, &picture);
    assert_eq!(lines.len(), 2);
    let right = layout.plot.x + layout.plot.width;
    assert!(
        lines
            .iter()
            .all(|(_, at)| at.x >= right + DARK.faces.curve.words_gap - 0.01)
    );
    assert!((lines[1].1.y - lines[0].1.y - DARK.faces.curve.words_line).abs() < 0.01);
    assert!(lines[0].1.y - DARK.faces.curve.words_line * 0.5 >= layout.plot.y - 0.01);
}

/// Turns closer than the turn gap draw as one band, from the stretch's
/// lowest to its highest value, with no lines inside it; lines either side
/// of it stay lines, and a curve with turns far apart is all lines
/// (module-faces.md, The signal form).
#[test]
fn close_turns_are_one_band() {
    let gap = DARK.faces.curve.turn_gap;
    let zigzag: Vec<Point> = (0..12)
        .map(|i| {
            let x = i as f32 * gap * 0.5;
            let y = if (2..10).contains(&i) {
                [10.0, 30.0][i % 2]
            } else {
                20.0
            };
            Point::new(x, y)
        })
        .collect();
    let pieces = turn_pieces(&zigzag, gap);
    let bands: Vec<Rect> = pieces
        .iter()
        .filter_map(|piece| match piece {
            Piece::Band(rect) => Some(*rect),
            Piece::Line(..) => None,
        })
        .collect();
    assert_eq!(bands.len(), 1, "{pieces:?}");
    assert_eq!((bands[0].y, bands[0].height), (10.0, 20.0));
    assert!(matches!(pieces.first(), Some(Piece::Line(..))));
    assert!(matches!(pieces.last(), Some(Piece::Line(..))));
    let wide: Vec<Point> = zigzag.iter().map(|p| Point::new(p.x * 4.0, p.y)).collect();
    let lines = turn_pieces(&wide, gap);
    assert!(lines.iter().all(|piece| matches!(piece, Piece::Line(..))));
    assert_eq!(lines.len(), wide.len() - 1);
}

/// While a setting is modulated, the white part and the cross lie on the
/// live curve, the one the sound plays, not on the curve at the knobs'
/// values (module-faces.md, The signal form).
#[test]
fn the_reach_and_the_cross_follow_the_live_curve() {
    let layout = layout();
    let picture = TransferPicture {
        live: vec![[0.0, 0.0], [1.0, 1.0]],
        cross: Some([0.5, 0.5]),
        live_cross: Some([0.5, 0.9]),
        ..TransferPicture::default()
    };
    let value = FaceValue {
        curves: vec![crate::face::FaceCurve {
            points: vec![[0.0, 0.1], [1.0, 0.1]],
            ..Default::default()
        }],
        picture: crate::face::FacePicture::Transfer(picture),
        ..FaceValue::default()
    };
    let shapes = reach_marks(&layout, &value, [0.25, 0.75], true, &DARK);
    // The white piece runs along the live curve, from (0.25, 0.25) to
    // (0.75, 0.75), so its middle is the live curve's at 0.5, well above
    // the set curve's, at 0.1.
    let [x, y, width, height] = shapes[0].rect();
    let (middle, live, set) = (y + height * 0.5, layout.at(0.5, 0.5), layout.at(0.5, 0.1));
    assert!(
        (x + width * 0.5 - live.x).abs() < 0.01,
        "{x} {width} against {}",
        live.x
    );
    assert!(
        (middle - live.y).abs() < 0.01,
        "the white is at {middle}, not on the live curve at {}; the set curve is at {}",
        live.y,
        set.y
    );
    // The cross's two bars are centred on the live cross.
    let at = layout.at(0.5, 0.9);
    let [x, y, width, height] = shapes[2].rect();
    assert!((x + width * 0.5 - at.x).abs() < 0.01 && (y + height * 0.5 - at.y).abs() < 0.01);
}

/// With no live curve the white part and the cross keep the knobs' curve,
/// so a face with nothing modulated draws as before.
#[test]
fn with_no_live_curve_the_cross_keeps_the_knobs_values() {
    let picture = TransferPicture {
        cross: Some([0.5, 0.5]),
        live_cross: Some([0.5, 0.9]),
        ..TransferPicture::default()
    };
    assert_eq!(picture.cross_now(), Some([0.5, 0.5]));
}
