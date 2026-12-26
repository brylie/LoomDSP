//! Tests of the waveform face.

use super::*;

/// A segment that crosses the plot's bottom edge keeps its slope: it is
/// drawn from where it meets the edge, not from a point moved onto it.
#[test]
fn a_wave_past_the_plot_keeps_its_slope_to_the_edge() {
    let runs = inside_runs(&[[0.0, -0.5], [0.5, 0.5], [1.0, 1.5]]);
    assert_eq!(runs.len(), 1, "{runs:?}");
    let run = &runs[0];
    assert_eq!(run.len(), 3, "{run:?}");
    assert!((run[0][0] - 0.25).abs() < 1e-6 && run[0][1] == 0.0, "{run:?}");
    assert_eq!(run[1], [0.5, 0.5]);
    assert!((run[2][0] - 0.75).abs() < 1e-6 && run[2][1] == 1.0, "{run:?}");
}

/// A wave that leaves the plot and comes back is drawn as two runs, with
/// nothing between them, and a wave wholly outside draws nothing.
#[test]
fn a_wave_that_leaves_the_plot_draws_two_runs() {
    let runs = inside_runs(&[[0.0, 0.5], [0.25, 1.5], [0.5, 1.5], [0.75, 0.5]]);
    assert_eq!(runs.len(), 2, "{runs:?}");
    assert_eq!(runs[0][0], [0.0, 0.5]);
    assert_eq!(runs[1][1], [0.75, 0.5]);
    assert!(inside_runs(&[[0.0, 2.0], [1.0, 3.0]]).is_empty());
    // A wave inside is one run of its own points.
    assert_eq!(
        inside_runs(&[[0.0, 0.2], [1.0, 0.8]]),
        vec![vec![[0.0, 0.2], [1.0, 0.8]]]
    );
}

/// An effect's face draws what goes in thin and faint before what comes
/// out, a tick on the plot's floor, and a round handle for one that moves
/// both ways (module-faces.md, Waveform, What goes in).
#[test]
fn what_goes_in_is_thin_and_under_the_wave() {
    let view = crate::face::FaceView {
        bars_below: 0,
        archetype: crate::face::Archetype::Waveform,
        width: 11,
        height: 5,
        handles: Vec::new(),
        readout_rows: 1,
        readout_widths: Vec::new(),
        legend: Vec::new(),
        measured: false,
        name: String::new(),
    };
    let layout = FaceLayout::new(Rect::new(Point::new(0.0, 0.0), Size::new(220.0, 100.0)), &view);
    let style = &kudelma_style::DARK;
    let value = FaceValue {
        curves: vec![crate::face::FaceCurve {
            points: vec![[0.0, 0.5], [0.5, 0.9]],
            ..Default::default()
        }],
        handles: vec![HandlePlace {
            x: 0.5,
            y: 0.5,
            shown: true,
            ..HandlePlace::default()
        }],
        ..FaceValue::default()
    };
    let picture = WavePicture {
        signal: SignalRole::Audio,
        marks: vec![WaveMark::Both],
        under: vec![[0.0, 0.5], [0.25, 0.7], [0.5, 0.5]],
        tick: Some(0.25),
        ..WavePicture::default()
    };
    let value = FaceValue {
        picture: crate::face::FacePicture::Wave(picture.clone()),
        ..value
    };
    let (mut shapes, mut lines, mut over) = (Vec::new(), Vec::new(), Vec::new());
    let mut out = Picture {
        shapes: &mut shapes,
        lines: &mut lines,
        over: &mut over,
    };
    build(&layout, &value, &picture, true, style, &mut out);
    let colour = |colour| kudelma_ui::paint::packed(colour);
    assert_eq!(lines.len(), 3, "two pieces of the input, then one of the wave");
    assert_eq!(lines[0].colour(), colour(style.trace_faint(SignalRole::Audio)));
    assert_eq!(lines[1].colour(), lines[0].colour());
    assert_eq!(lines[2].colour(), colour(style.signal(SignalRole::Audio)));
    // The zero line, then the tick, which stands on the floor at its place.
    assert_eq!(shapes.len(), 2);
    let [x, y, width, height] = shapes[1].rect();
    let foot = layout.at(0.25, 0.0);
    assert!((x + width * 0.5 - foot.x).abs() < 1e-3 && (y + height - foot.y).abs() < 1e-3);
    // The handle is its gap, then its solid part, as wide as it is high.
    assert_eq!(over.len(), 2);
    let [_, _, width, height] = over[1].rect();
    assert_eq!(width, height);
}
