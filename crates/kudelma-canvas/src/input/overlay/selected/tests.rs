//! Tests for the selected cell's mark: where it sits and what it is drawn
//! in.

use super::*;
use crate::data_view::{GridLaneView, LaneForm};
use kudelma_ui_core::{Point, Rect, Size};

/// A shape's box, as uploaded.
fn rect_of(shape: &Shape) -> Rect {
    let [x, y, width, height] = shape.rect();
    Rect::new(Point::new(x, y), Size::new(width, height))
}

/// The mark is a ring in the selection colour just inside the cell's edge,
/// then a band of tile colour inside the ring, both its width in screen
/// pixels at any zoom.
#[test]
fn the_mark_rings_the_cell_inside_its_edge_on_a_band_of_tile() {
    let style = &kudelma_style::DARK;
    let view = GridView {
        layout: Default::default(),
        lanes: vec![GridLaneView {
            label: "Chord".into(),
            form: LaneForm::Chords,
            kind: None,
        }],
        across: 8,
        steps: 8,
        larger: false,
        notes: crate::NoteSet::No,
        names: crate::data_view::LABEL_UNITS,
        scrolls: false,
        picker: true,
        under_face: false,
        adds: false,
    };
    let place = GridPlace::new(Point::ORIGIN, 0);
    let cell = view.cell_rect(place, 0, 3);
    for px in [1.0, 0.5] {
        let [ring, band] = shapes(&view, place, 0, 3, px, style);
        let inner = cell.expand(-style.canvas.controls.cell_inset);
        assert_eq!(rect_of(&ring), inner, "inside the cell's edge");
        let width = style.canvas.selection.edge * px;
        assert_eq!(rect_of(&band), inner.expand(-width));
        let colour = |colour| marks::ring(inner, 0.0, 1.0, colour).border();
        assert_eq!(ring.border(), colour(style.roles.selection), "the selection colour");
        assert_eq!(ring.border_width(), width, "its width on screen");
        assert_eq!(band.border(), colour(style.surfaces.tile), "the band is tile colour");
        assert_eq!(band.border_width(), style.canvas.controls.edge * px);
    }
}
