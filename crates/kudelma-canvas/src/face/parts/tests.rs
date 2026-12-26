//! Tests for the part cells' places, fills, and names.

use super::*;

/// An area of eight 28 px rows, as Chord Parts' outputs stand.
fn area() -> Rect {
    Rect::new(Point::new(100.0, 40.0), Size::new(44.0, 8.0 * 28.0))
}

/// Four cells, top first, each centred on its pair of rows and as large as
/// the tokens say.
#[test]
fn four_cells_each_on_its_two_rows() {
    let style = &kudelma_style::DARK;
    let cells = cells_in(area(), style);
    assert_eq!(cells.len(), MAX_PART_CELLS);
    for (i, cell) in cells.iter().enumerate() {
        let middle = 40.0 + 56.0 * (i as f32 + 0.5);
        assert!((cell.center().y - middle).abs() < 1e-3, "cell {i}: {cell:?}");
        assert_eq!(
            (cell.width, cell.height),
            (style.faces.parts.width, style.faces.parts.height)
        );
    }
    assert!(cells[0].y + cells[0].height < cells[1].y, "a gap between cells");
}

/// Only a part with a note is filled, and its name stands in its own cell.
#[test]
fn a_part_with_no_note_is_not_filled() {
    let style = &kudelma_style::DARK;
    let view = crate::face::FaceView {
        archetype: crate::face::Archetype::Parts { first: 0 },
        width: 0,
        height: 0,
        handles: Vec::new(),
        readout_rows: 0,
        readout_widths: Vec::new(),
        legend: Vec::new(),
        measured: false,
        bars_below: 0,
        name: String::new(),
    };
    let layout = FaceLayout::new(area(), &view);
    assert_eq!(layout.area, area(), "the cells' area is the whole face");
    let live = PartsLive {
        names: [None, Some("G4".into()), None, Some("C4".into())],
    };
    let fills = marks(&layout, &live, style);
    assert_eq!(fills.len(), 2);
    let cells = cells_in(area(), style);
    let names = names(&layout, &live, style);
    assert_eq!(
        names,
        [
            ("G4", cells[1].center(), style.faces.voices.text),
            ("C4", cells[3].center(), style.faces.voices.text)
        ]
    );
}
