//! Tests for the sweep face on the canvas: its axis's labels and its bars.

use super::*;
use crate::face::{Archetype, FaceView, HandlePlace};

/// A sweep face of 15 by 7 units.
fn layout() -> FaceLayout {
    let view = FaceView {
        archetype: Archetype::Sweep,
        width: 15,
        height: 7,
        handles: Vec::new(),
        readout_rows: 1,
        readout_widths: vec![40.0, 40.0],
        legend: Vec::new(),
        measured: false,
        name: String::new(),
    };
    let grid = DARK.canvas.tile.grid;
    let size = Size::new(15.0 * grid, 7.0 * grid);
    FaceLayout::new(Rect::new(Point::new(0.0, 0.0), size), &view)
}

/// The labels stand left of the plot and inside the face, a line's height
/// apart, so none covers the path or another label.
#[test]
fn the_labels_stand_clear_of_the_path_and_of_each_other() {
    let layout = layout();
    let decade = 1.0 / 20_000.0_f32.log10();
    let lines = ["10", "100", "1k", "10k"].iter().zip(1_u8..);
    let picture = SweepPicture {
        lines: lines
            .map(|(text, n)| (text.to_string(), decade * f32::from(n)))
            .collect(),
        ..SweepPicture::default()
    };
    let labels = labels(&layout, &picture);
    assert_eq!(labels.len(), 4);
    for (text, at, _) in &labels {
        assert!(at.x < layout.plot.x, "{text} over the plot");
        let width = crate::scene::text_width(text, crate::tile_text::LABEL_SIZE);
        assert!(at.x - width >= layout.area.x, "{text} past the face");
    }
    for pair in labels.windows(2) {
        assert!(pair[0].1.y - pair[1].1.y >= crate::tile_text::LABEL_SIZE, "{pair:?}");
    }
}

/// Both bars stay whole inside the plot at its corners.
#[test]
fn the_bars_stay_inside_the_plot() {
    let layout = layout();
    for [x, y] in [[0.0, 0.0], [1.0, 1.0]] {
        let centre = layout.handle_centre(HandlePlace {
            x,
            y,
            shown: true,
            lifted: false,
        });
        let half = DARK.faces.handle.bar[0] * 0.5;
        assert!(centre.x - half >= layout.plot.x && centre.x + half <= layout.plot.x + layout.plot.width);
    }
}
