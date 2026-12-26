//! Tests for the slopes face on the canvas: its lines and its words.

use super::*;
use crate::face::{Archetype, FaceCurve, FaceView};
use kudelma_ui_core::{Rect, Size};

/// A face `width` by 6 units.
fn layout(width: u8) -> FaceLayout {
    let view = FaceView {
        bars_below: 0,
        archetype: Archetype::Slopes,
        width,
        height: 6,
        handles: Vec::new(),
        readout_rows: 0,
        readout_widths: Vec::new(),
        legend: Vec::new(),
        measured: false,
        name: String::new(),
    };
    let grid = DARK.canvas.tile.grid;
    let size = Size::new(f32::from(width) * grid, 6.0 * grid);
    FaceLayout::new(Rect::new(Point::new(0.0, 0.0), size), &view)
}

/// Pink chosen, with a flat line and a steep one behind it.
fn picture() -> SlopesPicture {
    SlopesPicture {
        others: vec![vec![[0.0, 1.0], [1.0, 1.0]], vec![[0.0, 1.0], [1.0, 0.0]]],
        ends: ["Low", "High"].map(String::from),
        words: "softer highs".to_string(),
        live: Vec::new(),
    }
}

/// The chosen line is one solid piece drawn last, over the others' dashes.
#[test]
fn the_chosen_line_is_solid_over_dashes() {
    let layout = layout(11);
    let value = FaceValue {
        curves: vec![FaceCurve {
            name: String::new(),
            output: 0,
            points: vec![[0.0, 1.0], [1.0, 0.5]],
            columns: Vec::new(),
        }],
        ..FaceValue::default()
    };
    let (mut shapes, mut lines, mut over) = (Vec::new(), Vec::new(), Vec::new());
    let mut out = Picture {
        shapes: &mut shapes,
        lines: &mut lines,
        over: &mut over,
    };
    build(&layout, &value, &picture(), &DARK, &mut out);
    assert!(lines.len() > 9, "dashes, then the line: {}", lines.len());
    let chosen = Segment::with_width(
        layout.at(0.0, 1.0),
        layout.at(1.0, 0.5),
        DARK.signal(SignalRole::Audio),
        layout.area,
        DARK.faces.curve.width,
        DARK.canvas.trace.min_px,
    );
    assert_eq!(lines.last(), Some(&chosen));
}

/// The line a modulation plays now is one solid piece in the assignment
/// colour, and the chosen line stays.
#[test]
fn the_playing_line_is_solid_over_the_rest() {
    let layout = layout(11);
    let value = FaceValue {
        curves: vec![FaceCurve {
            name: String::new(),
            output: 0,
            points: vec![[0.0, 1.0], [1.0, 0.5]],
            columns: Vec::new(),
        }],
        ..FaceValue::default()
    };
    let count = |live: Vec<[f32; 2]>| {
        let (mut shapes, mut lines, mut over) = (Vec::new(), Vec::new(), Vec::new());
        let mut out = Picture {
            shapes: &mut shapes,
            lines: &mut lines,
            over: &mut over,
        };
        build(&layout, &value, &SlopesPicture { live, ..picture() }, &DARK, &mut out);
        (lines.len(), lines.last().copied())
    };
    let (still, _) = count(Vec::new());
    let (moved, last) = count(vec![[0.0, 1.0], [1.0, 0.0]]);
    assert_eq!(moved, still + 1);
    let playing = Segment::with_width(
        layout.at(0.0, 1.0),
        layout.at(1.0, 0.0),
        DARK.roles.assignment,
        layout.area,
        DARK.faces.curve.width,
        DARK.canvas.trace.min_px,
    );
    assert_eq!(last, Some(playing));
}

/// The words stand under the plot, inside the face, and the middle one is
/// left out where it has no room.
#[test]
fn the_words_stand_under_the_plot() {
    let wide = layout(11);
    let picture = picture();
    let words = |layout: &FaceLayout| -> Vec<String> {
        labels(layout, &picture)
            .into_iter()
            .map(|(text, ..)| text.to_string())
            .collect()
    };
    assert_eq!(words(&wide), ["Low", "High", "softer highs"]);
    for (text, at, _) in labels(&wide, &picture) {
        assert!(
            at.y - TEXT * 0.5 >= wide.plot.y + wide.plot.height,
            "{text} over the plot"
        );
        assert!(
            at.y + TEXT * 0.5 <= wide.area.y + wide.area.height,
            "{text} under the face"
        );
    }
    assert_eq!(words(&layout(6)), ["Low", "High"]);
}
