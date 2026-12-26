//! Chance's fork among its port rows: it keeps clear of every port's label,
//! jack, and lamp, forks right of the tile's middle, and leaves the labels
//! whole (module-faces.md, The fork form, Where it stands).

use super::*;

/// Chance's tile as the canvas lays it out, and its face widget's index.
fn chance() -> (kudelma_canvas::Scene, u32, usize) {
    let mut parts = kudelma_core::create_engine(kudelma_modules::registry(), kudelma_core::EngineConfig::default());
    let c = &mut parts.controller;
    let id = c.add_module(&kudelma_modules::rand::CHANCE).unwrap();
    c.commit().unwrap();
    let scene = build_flat(c, &BTreeMap::new(), &BTreeMap::new());
    let face = kudelma_modules::rand::CHANCE
        .panel
        .widgets
        .iter()
        .position(|w| w.face_spec().is_some())
        .unwrap();
    (scene, id.0, face)
}

/// The fork stands between the labels: right of Trigger's, left of A's and
/// B's, over Trigger's and Reset's rows, and every label is drawn whole.
#[test]
fn the_fork_keeps_clear_of_every_label() {
    let (scene, id, face) = chance();
    let m = scene.module(id).unwrap();
    let area = m.widget_bounds(face).expect("the fork's area");
    assert!(area.width > 0.0, "{area:?}");
    let fork = area.x + area.width * kudelma_canvas::FORK_AT;
    let mut labels = Vec::new();
    kudelma_canvas::for_each_tile_text(m, &kudelma_style::DARK, |item| {
        if let kudelma_canvas::TextKind::Port(port) = item.kind {
            labels.push((port, item.content.to_string(), item.bounds()));
        }
    });
    assert_eq!(labels.len(), 4, "Trigger, Reset, A, and B");
    for (port, text, bounds) in labels {
        let whole = if port.output {
            &m.outputs[port.index].label
        } else {
            &m.inputs[port.index].label
        };
        assert_eq!(&text, whole, "a label drawn whole");
        if port.output {
            assert!(
                bounds.x >= area.x + area.width,
                "{text} under the fork: {bounds:?}, {area:?}"
            );
        } else if port.index == 0 {
            assert!(
                bounds.x + bounds.width <= area.x,
                "{text} under the trunk: {bounds:?}, {area:?}"
            );
        } else {
            // The curve crosses Reset's row only right of the fork, so it
            // never reads as "Reset goes to B".
            assert!(
                bounds.x + bounds.width < fork,
                "{text} under the curve: {bounds:?}, fork at {fork}"
            );
        }
    }
}

/// It forks right of the tile's middle, and stays clear of every jack's
/// hit disc and of the lamps beside A and B.
#[test]
fn the_fork_keeps_clear_of_the_jacks_and_lamps() {
    let (scene, id, face) = chance();
    let m = scene.module(id).unwrap();
    let area = m.widget_bounds(face).unwrap();
    let middle = m.position.x + m.width() * 0.5;
    assert!(
        area.x + area.width * kudelma_canvas::FORK_AT > middle,
        "{area:?}, middle {middle}"
    );
    let reach = kudelma_canvas::TARGET * 0.5;
    for i in 0..m.inputs.len() {
        assert!(m.input_position(i).x + reach <= area.x, "input {i}'s jack");
    }
    for i in 0..m.outputs.len() {
        assert!(
            m.output_position(i).x - reach >= area.x + area.width,
            "output {i}'s jack"
        );
    }
    let lamps = m
        .panel
        .widgets
        .iter()
        .enumerate()
        .filter(|(_, w)| matches!(w.kind, kudelma_canvas::WidgetViewKind::Light { beside: Some(_), .. }));
    let mut count = 0;
    for (i, _) in lamps {
        let lamp = m.widget_bounds(i).unwrap();
        assert!(
            lamp.x >= area.x + area.width,
            "lamp {i} under the fork: {lamp:?}, {area:?}"
        );
        count += 1;
    }
    assert_eq!(count, 2, "a lamp beside A and one beside B");
}

/// Every port row, which is its pointer target, and every focus box end at
/// the fork's near edge, so neither runs over the path; each row still holds
/// its jack and its label (module-faces.md, The fork form, Where it stands).
#[test]
fn the_rows_and_focus_boxes_stop_at_the_fork() {
    let (scene, id, face) = chance();
    let m = scene.module(id).unwrap();
    let area = m.widget_bounds(face).unwrap();
    let style = &kudelma_style::DARK;
    for (output, count) in [(false, m.inputs.len()), (true, m.outputs.len())] {
        for index in 0..count {
            let row = m.port_row(output, index);
            let jack = if output {
                m.output_position(index)
            } else {
                m.input_position(index)
            };
            // The jack sits on the tile's edge, the row's own edge.
            assert!(
                (row.x..=row.x + row.width).contains(&jack.x) && (row.y..=row.y + row.height).contains(&jack.y),
                "port {output} {index}'s jack in its row: {row:?}, {jack:?}"
            );
            let edge = m.fork_edge(output).expect("a fork");
            let far = if output { area.x + area.width } else { area.x };
            assert_eq!(edge, far, "the edge is the fork's side");
            let shape = if output {
                m.outputs[index].shape
            } else {
                m.inputs[index].shape
            };
            let ring = style.row_box(shape, jack, edge, kudelma_canvas::ROW, 1.0);
            if output {
                assert!(row.x >= far, "output {index}'s target over the fork: {row:?}, {area:?}");
                assert!(ring.x >= far, "output {index}'s focus box over the fork: {ring:?}");
            } else {
                assert!(
                    row.x + row.width <= far,
                    "input {index}'s target over the fork: {row:?}, {area:?}"
                );
                assert!(
                    ring.x + ring.width <= far,
                    "input {index}'s focus box over the fork: {ring:?}"
                );
            }
        }
    }
}
