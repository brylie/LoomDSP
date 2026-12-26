use crate::scene::{ModuleView, PanelView, PortShape, PortView, Scene};
use crate::{CanvasInput, CanvasModel, FrameCache};
use kudelma_ui_core::{Point, Size};
use std::collections::BTreeSet;

/// One tile with an audio input and output.
fn tile(id: u32, x: f32) -> ModuleView {
    let port = || PortView {
        label: "p".into(),
        hover: crate::scene::HoverText::default(),
        signal: kudelma_style::SignalRole::Audio,
        shape: PortShape::Circle,
        badge: 0,
        follows_transport: None,
        unused: false,
    };
    ModuleView {
        size: None,
        unknown: false,
        voices: 1,
        id,
        title: "Tile".into(),
        hover: crate::scene::HoverText::default(),
        choice_icon: None,
        icon: None,
        position: Point::new(x, 0.0),
        inputs: vec![port()],
        outputs: vec![port()],
        panel: PanelView::default(),
    }
}

/// A frame records its scene's shapes, its overlay, and its grid as plain
/// numbers, each item a whole number of quads, its colours where its list
/// says; a moved tile moves its record, and the same frame records the same
/// twice (visual-system.md, How CI compares the gallery).
#[test]
fn a_frame_records_its_instances_as_plain_numbers() {
    let record_of = |x: f32| {
        let scene = Scene::new(vec![tile(1, x)], Vec::new());
        let none = BTreeSet::new();
        let model = CanvasModel::new(&scene, &none);
        let state = CanvasInput::default();
        state
            .frame(&model, Size::new(800.0, 600.0), &FrameCache::default())
            .record()
    };
    let record = record_of(0.0);
    let names: Vec<&str> = record.lists.iter().map(|list| list.name).collect();
    for name in ["scene.cables", "scene.shapes", "scene.bars", "overlay.shapes", "grid"] {
        assert!(names.contains(&name), "{name}: {names:?}");
    }
    let shapes = record.lists.iter().find(|l| l.name == "scene.shapes").unwrap();
    assert!(!shapes.items.is_empty(), "the tile and its jacks");
    for list in &record.lists {
        for item in &list.items {
            if !list.colours.is_empty() {
                assert_eq!(item.len() % 4, 0, "{}: whole quads", list.name);
            }
            for &quad in list.colours {
                assert!(
                    item[quad * 4..quad * 4 + 4].iter().all(|c| (0.0..=1.0).contains(c)),
                    "{}",
                    list.name
                );
            }
        }
    }
    assert_eq!(record_of(0.0), record, "the same frame, the same record");
    assert_ne!(record_of(1.0), record, "a tile moved by 1 moves the record");
}
