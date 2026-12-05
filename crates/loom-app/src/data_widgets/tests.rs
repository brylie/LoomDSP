//! Tests for what the step grids show: their lanes from the descriptor and
//! their cells from the node's pattern (panel-widgets.md, Step grid).

use super::*;
use loom_core::{Chord, ChordRoot, ChordShape, EngineConfig, ModuleId, NoteName, Step};
use loom_modules::test_modules::SEQUENCE;
use std::sync::Arc;

/// A controller with one `test.sequence`, and its module ID.
fn sequence() -> (Controller, ModuleId) {
    let parts = loom_core::create_engine(crate::registry(true), EngineConfig::with_sample_rate(48_000.0));
    let mut controller = parts.controller;
    let module = controller.add_module("test.sequence").unwrap();
    controller.commit().unwrap();
    (controller, module)
}

/// The step grid on slot `slot` of `test.sequence`: its widget index, the
/// widget, and its description.
fn grid(slot: &str) -> (usize, &'static Widget, &'static GridSpec) {
    SEQUENCE
        .panel
        .widgets
        .iter()
        .enumerate()
        .find_map(|(index, w)| match w.kind {
            loom_core::WidgetKind::Grid { spec } if w.data_slot() == Some(slot) => Some((index, w, spec)),
            _ => None,
        })
        .expect("a step grid on the slot")
}

/// What the grid on `slot` of `module` shows now.
fn shown(controller: &Controller, module: ModuleId, slot: &str) -> GridData {
    let (_, widget, spec) = grid(slot);
    grid_data(controller.graph().node(module).unwrap(), widget, spec)
}

/// C major.
fn c_major() -> Chord {
    Chord {
        root: ChordRoot::Name(NoteName::parse("C").unwrap()),
        shape: ChordShape::Major,
        inversion: None,
        octave_spread: None,
    }
}

/// A grid's view has a lane for each of its slot's, with its name and what
/// it holds, and is as big on the canvas as the panel description says.
#[test]
fn a_grid_view_follows_its_slot() {
    let (_, widget, spec) = grid("pattern");
    let view = grid_view(&SEQUENCE, widget, spec);
    let lanes: Vec<_> = view.lanes.iter().map(|l| (l.label.as_str(), l.form)).collect();
    assert_eq!(
        lanes,
        [
            ("Gate and value", LaneForm::Both),
            ("Gate", LaneForm::Gates),
            ("Value", LaneForm::Values),
            ("Chord", LaneForm::Chords),
        ]
    );
    assert_eq!((view.across, view.scrolls), (16, false));
    for slot in ["pattern", "scale"] {
        let (_, widget, spec) = grid(slot);
        assert_eq!(
            grid_view(&SEQUENCE, widget, spec).size(),
            SEQUENCE.widget_size(widget),
            "{slot}"
        );
    }
}

/// A grid's cells are its pattern's steps: a gate, a value, and whether a
/// chord lane's step holds a chord. A new module shows its slot's default.
#[test]
fn the_cells_are_the_pattern() {
    let (mut controller, module) = sequence();
    let scale = shown(&controller, module, "scale");
    let on: Vec<bool> = scale.lanes[0].iter().map(|cell| cell.on).collect();
    assert_eq!(on[..4], [true, true, true, false], "the default's first 3 steps");
    let set = Step {
        on: true,
        value: 0.75,
        ..Step::DEFAULT
    };
    let pattern = Pattern::empty()
        .with_step(0, 2, set)
        .and_then(|p| p.with_step(2, 5, Step { on: false, ..set }))
        .and_then(|p| p.with_chord(3, 1, Some(c_major())))
        .unwrap();
    let slot = SEQUENCE.data_index("pattern").unwrap();
    controller
        .set_data_all(vec![(module, slot, SlotData::Pattern(Arc::new(pattern)))])
        .unwrap();
    let data = shown(&controller, module, "pattern");
    assert_eq!(data.lanes.len(), 4);
    assert!(data.lanes.iter().all(|lane| lane.len() == 16), "no length: every step");
    assert_eq!(data.lanes[0][2], GridCell { on: true, value: 0.75 });
    assert_eq!(data.lanes[2][5], GridCell { on: false, value: 0.75 });
    assert_eq!(data.lanes[1][2], GridCell { on: false, value: 0.0 });
    assert!(data.lanes[3][1].on && !data.lanes[3][0].on, "the chord");
}

/// A lane with a length parameter draws as many steps as its base value
/// says, from 1 to the steps its slot holds.
#[test]
fn a_lane_is_as_long_as_its_length() {
    let (mut controller, module) = sequence();
    let length = SEQUENCE.param_index("length").unwrap();
    let drawn = |controller: &Controller| shown(controller, module, "scale").lanes[0].len();
    assert_eq!(drawn(&controller), 12, "the default");
    for (value, expected) in [(5.0, 5), (1.0, 1), (16.0, 16)] {
        controller.set_param(module, length, value).unwrap();
        assert_eq!(drawn(&controller), expected, "{value}");
    }
}

/// The views hold every grid in the graph, by module and widget index; the
/// same data again moves no generation, and a grid whose module is gone is
/// forgotten.
#[test]
fn the_views_follow_the_graph() {
    let (mut controller, module) = sequence();
    let mut views = DataViews::default();
    refresh(&mut views, &controller);
    let (pattern, _, _) = grid("pattern");
    let (scale, _, _) = grid("scale");
    assert!(views.grid(module.0, pattern).is_some() && views.grid(module.0, scale).is_some());
    let generation = views.generation();
    refresh(&mut views, &controller);
    assert_eq!(views.generation(), generation, "nothing changed");
    let length = SEQUENCE.param_index("length").unwrap();
    controller.set_param(module, length, 4.0).unwrap();
    refresh(&mut views, &controller);
    assert_eq!(views.grid(module.0, scale).unwrap().lanes[0].len(), 4);
    assert_ne!(views.generation(), generation);
    controller.remove_module(module).unwrap();
    controller.commit().unwrap();
    refresh(&mut views, &controller);
    assert!(views.grid(module.0, scale).is_none(), "forgotten");
}
