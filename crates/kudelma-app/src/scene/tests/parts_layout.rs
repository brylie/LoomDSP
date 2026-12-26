//! Chord Parts' cells among its port rows: each part's cell spans its own
//! pitch and gate rows, the bass at the bottom, and every output label
//! ends inside its focus box, short of the cell (module-faces.md, The part
//! cells).

use super::*;

/// Chord Parts' tile as the canvas lays it out, and its face widget's index.
fn chord_parts() -> (kudelma_canvas::Scene, u32, usize) {
    let mut parts = kudelma_core::create_engine(kudelma_modules::registry(), kudelma_core::EngineConfig::default());
    let c = &mut parts.controller;
    let id = c.add_module(&kudelma_modules::voice::PARTS).unwrap();
    c.commit().unwrap();
    let scene = build_flat(c, &BTreeMap::new(), &BTreeMap::new());
    let face = kudelma_modules::voice::PARTS
        .panel
        .widgets
        .iter()
        .position(|w| w.face_spec().is_some())
        .unwrap();
    (scene, id.0, face)
}

/// Each cell lies in the rows of its part's two outputs, found by name, so
/// a build that puts the bass at the top fails.
#[test]
fn each_cell_spans_its_own_parts_rows() {
    let (scene, id, face) = chord_parts();
    let m = scene.module(id).unwrap();
    let area = m.widget_bounds(face).expect("the cells' area");
    let cells = kudelma_canvas::part_cells(area, &kudelma_style::DARK);
    let d = &kudelma_modules::voice::PARTS;
    for (cell, (pitch, gate)) in cells.iter().zip([
        ("part4", "part4_gate"),
        ("part3", "part3_gate"),
        ("part2", "part2_gate"),
        ("bass", "bass_gate"),
    ]) {
        let top = m.port_row(true, d.output_index(pitch).unwrap());
        let bottom = m.port_row(true, d.output_index(gate).unwrap());
        assert!(
            cell.y >= top.y && cell.y + cell.height <= bottom.y + bottom.height,
            "{pitch}'s cell in its rows: {cell:?}, {top:?}, {bottom:?}"
        );
        let middle = cell.y + cell.height * 0.5;
        assert!(
            (middle - (top.y + bottom.y + bottom.height) * 0.5).abs() < 0.5,
            "{pitch}'s cell centred"
        );
    }
}

/// Every output label ends before the cells and starts at least 2 px
/// inside its row, so the cell never runs under a label.
#[test]
fn the_labels_keep_clear_of_the_cells() {
    let (scene, id, face) = chord_parts();
    let m = scene.module(id).unwrap();
    let area = m.widget_bounds(face).unwrap();
    let style = &kudelma_style::DARK;
    let gap = style.chrome.space.gap;
    let mut labels = Vec::new();
    kudelma_canvas::for_each_tile_text(m, style, |item| {
        if let kudelma_canvas::TextKind::Port(port) = item.kind
            && port.output
        {
            labels.push((port.index, item.bounds()));
        }
    });
    assert_eq!(labels.len(), 8, "each output draws its name");
    for (index, label) in labels {
        assert!(
            label.x + label.width <= area.x - gap + 0.5,
            "output {index}'s label over the cells: {label:?}, {area:?}"
        );
        let row = m.port_row(true, index);
        assert!(
            label.x - row.x >= 2.0,
            "output {index}'s label against its row's edge: {label:?}, {row:?}"
        );
    }
}
