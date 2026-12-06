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
    grid_data(controller.graph().node(module).unwrap(), widget, spec, None)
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
        .and_then(|p| p.with_chord(3, 1, Some(c_major().into())))
        .unwrap();
    let slot = SEQUENCE.data_index("pattern").unwrap();
    controller
        .set_data_all(vec![(module, slot, SlotData::Pattern(Arc::new(pattern)))])
        .unwrap();
    let data = shown(&controller, module, "pattern");
    assert_eq!(data.lanes.len(), 4);
    assert!(data.lanes.iter().all(|lane| lane.len() == 16), "no length: every step");
    assert_eq!(data.lanes[0][2], GridCell::new(true, 0.75));
    assert_eq!(data.lanes[2][5], GridCell::new(false, 0.75));
    assert_eq!(data.lanes[1][2], GridCell::new(false, 0.0));
    assert!(data.lanes[3][1].on && !data.lanes[3][0].on, "the chord");
    // The chord lane carries its chords in words, for the hover text; the
    // other lanes carry none. Each lane says how many steps its slot holds.
    assert_eq!(data.chords[3][1].as_deref(), Some("C major, module setting"));
    assert_eq!(
        data.chords[3][0].as_deref(),
        Some("continues C major"),
        "an empty cell says what it plays"
    );
    assert!(data.chords[..3].iter().all(Vec::is_empty));
    assert_eq!(data.steps, [16; 4]);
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
/// same graph again works out no cells and moves no generation, a length
/// that moves works out its grid again, and a grid whose module is gone is
/// forgotten.
#[test]
fn the_views_follow_the_graph() {
    let (mut controller, module) = sequence();
    let mut widgets = DataWidgets::new(&controller, &Hierarchy::default());
    let (pattern, _, _) = grid("pattern");
    let (scale, _, _) = grid("scale");
    let views = |widgets: &DataWidgets, widget| widgets.views().grid(module.0, widget).cloned();
    assert!(views(&widgets, pattern).is_some() && views(&widgets, scale).is_some());
    let (generation, builds) = (widgets.views().generation(), widgets.builds());
    widgets.refresh(&controller, &Hierarchy::default(), None);
    assert_eq!(widgets.views().generation(), generation, "nothing changed");
    assert_eq!(widgets.builds(), builds, "no cells worked out");
    let length = SEQUENCE.param_index("length").unwrap();
    controller.set_param(module, length, 4.0).unwrap();
    widgets.refresh(&controller, &Hierarchy::default(), None);
    assert_eq!(views(&widgets, scale).unwrap().lanes[0].len(), 4);
    assert_eq!(widgets.builds(), builds + 1, "only the grid with the length");
    assert_ne!(widgets.views().generation(), generation);
    controller.remove_module(module).unwrap();
    controller.commit().unwrap();
    widgets.refresh(&controller, &Hierarchy::default(), None);
    assert!(views(&widgets, scale).is_none(), "forgotten");
}

/// Two modules at their defaults give two sources, though their patterns
/// and lengths are the same: a slot's tile keeps its ID when the slot takes
/// another part, so a source that did not name its module would keep the
/// old part's cells.
#[test]
fn two_modules_at_their_defaults_are_two_sources() {
    let (mut controller, first) = sequence();
    let second = controller.add_module("test.sequence").unwrap();
    controller.commit().unwrap();
    let (_, widget, spec) = grid("scale");
    let source = |module: ModuleId| {
        GridSource::of(
            module.0,
            controller.graph().node(module).unwrap(),
            (widget, spec),
            None,
            loom_canvas::GridAttribute::Value,
        )
    };
    assert_eq!(source(first), source(first), "the same module, the same source");
    assert_ne!(source(first), source(second));
}

/// New data in a slot works its grid out again, and only its grid.
#[test]
fn new_data_works_its_grid_out_again() {
    let (mut controller, module) = sequence();
    let mut widgets = DataWidgets::new(&controller, &Hierarchy::default());
    let builds = widgets.builds();
    let slot = SEQUENCE.data_index("pattern").unwrap();
    let pattern = Pattern::empty()
        .with_step(
            1,
            0,
            Step {
                on: true,
                ..Step::DEFAULT
            },
        )
        .unwrap();
    controller
        .set_data_all(vec![(module, slot, SlotData::Pattern(Arc::new(pattern)))])
        .unwrap();
    widgets.refresh(&controller, &Hierarchy::default(), None);
    assert_eq!(widgets.builds(), builds + 1);
    let (index, _, _) = grid("pattern");
    assert!(widgets.views().grid(module.0, index).unwrap().lanes[1][0].on);
}

/// The app's meter and light ticks and a knob turn on another module refresh
/// the panel values many times a second, and work out no grid's cells.
#[test]
fn a_tick_or_another_knob_works_out_no_cells() {
    let mut ui = crate::ui_test::Ui::open("subtractive.ron");
    let app = ui.app_mut();
    let (other, _) = app
        .session
        .controller
        .graph()
        .nodes()
        .find(|(_, node)| !node.descriptor.params.is_empty())
        .map(|(id, node)| (id, node.descriptor.id))
        .expect("a module with a parameter");
    let sequence = app.session.controller.add_module("test.sequence").unwrap();
    app.commit();
    assert!(app.session.data_widgets.views().grid(sequence.0, 1).is_some());
    let builds = app.session.data_widgets.builds();
    app.send(crate::Message::Lights(Vec::new().into()));
    app.send(crate::Message::Meters(Vec::new()));
    app.session.controller.set_param(other, 0, 0.5).unwrap();
    app.refresh_values();
    assert_eq!(app.session.data_widgets.builds(), builds);
}

/// A lane's drawn length is its length parameter's base value: an
/// assignment that moves the live value moves no cells.
#[test]
fn a_modulated_length_draws_its_base_value() {
    let mut ui = crate::ui_test::Ui::open("subtractive.ron");
    let app = ui.app_mut();
    let c = &mut app.session.controller;
    let sequence = c.add_module("test.sequence").unwrap();
    let phase = c.add_module("loom.phase.generator").unwrap();
    let sine = c.add_module("loom.osc.sine").unwrap();
    c.connect_named(phase, "phase", sine, "phase").unwrap();
    c.add_assignment_named(sine, "out", sequence, "length", 1.0).unwrap();
    app.commit();
    app.process(4_800);
    let length = SEQUENCE.param_index("length").unwrap();
    let base = app.session.controller.graph().node(sequence).unwrap().params[length];
    let live = app
        .session
        .controller
        .modulated(sequence, length)
        .expect("a live value");
    let at_base = (base - 1.0) / 15.0;
    assert!(
        (live - at_base).abs() > 1.0 / 15.0,
        "the live value moved a whole step or more: {live} from {at_base}"
    );
    app.refresh_values();
    let (scale, _, _) = grid("scale");
    let drawn = app.session.data_widgets.views().grid(sequence.0, scale).unwrap().lanes[0].len();
    assert_eq!(drawn as f32, base, "the base value, not the live one");
    // The length mark's words give the value playing, and moving it
    // rebuilds no grid: the words are a live value.
    let builds = app.session.data_widgets.builds();
    let words = |app: &crate::App| app.session.values.grid_mark(sequence.0, scale, 0).map(str::to_owned);
    let first = words(app).expect("a short lane has a mark");
    let mut moved = false;
    for _ in 0..20 {
        app.process(480);
        app.refresh_values();
        moved |= words(app).as_ref() != Some(&first);
    }
    assert!(moved, "the words follow the live value: {first}");
    assert!(first.contains(", now "), "{first}");
    assert_eq!(app.session.data_widgets.builds(), builds, "no grid rebuilt");
}

/// A lane drawn shorter than its slot has a length mark, whose words name
/// the length, the most, and the knob that sets it; at its full length the
/// lane has no mark and no words.
#[test]
fn a_short_lane_s_mark_names_its_knob() {
    let (mut controller, module) = sequence();
    let hierarchy = Hierarchy::default();
    let mut values = loom_canvas::PanelValues::new();
    let (scale, _, _) = grid("scale");
    let (pattern, _, _) = grid("pattern");
    fill_marks(&mut values, &controller, &hierarchy);
    assert_eq!(
        values.grid_mark(module.0, scale, 0),
        Some("Length: 12 steps. The most is 16. Set it with the Length knob.")
    );
    assert_eq!(values.grid_mark(module.0, pattern, 0), None, "no length parameter");
    let length = SEQUENCE.param_index("length").unwrap();
    controller.set_param(module, length, 16.0).unwrap();
    fill_marks(&mut values, &controller, &hierarchy);
    assert_eq!(values.grid_mark(module.0, scale, 0), None, "the full length");
}

/// A step grid on a slot that shares its name with a display value, as
/// `test.sequence`'s `pattern` does, is no display: it is no tile display,
/// and the only light it has is its lane's playing step, read as a step.
#[test]
fn a_grid_is_no_display_of_its_slots_name() {
    assert!(SEQUENCE.display_index("pattern").is_some(), "the shared name");
    let mut ui = crate::ui_test::Ui::open("subtractive.ron");
    let id = ui.app_mut().session.controller.add_module("test.sequence").unwrap().0;
    ui.app_mut().session.positions.insert(id, (600.0, 0.0));
    ui.app_mut().commit();
    let (pattern, _, _) = grid("pattern");
    let app = ui.app();
    let (graph, hierarchy) = (app.session.controller.graph(), &app.session.hierarchy);
    assert!(crate::surface::tile_display(graph, hierarchy, id, pattern).is_none());
    let tiles = [id];
    assert!(crate::surface::tile_displays(graph, hierarchy, &tiles).all(|shown| shown.key != (id, pattern)));
    ui.send(crate::Message::Canvas(loom_canvas::CanvasEvent::VisibleDisplays(vec![
        id,
    ])));
    let _ = ui.redraw();
    let lights = ui.app().watched_lights().map(|watch| watch.lights).unwrap_or_default();
    let on_grid: Vec<_> = lights.iter().filter(|entry| entry.light == (id, pattern, 0)).collect();
    assert_eq!(on_grid.len(), 1, "the playing step's light");
    assert!(on_grid[0].playing, "read as a step, not as a light");
}

/// Each step grid of every module `registry` holds, with its canvas view.
fn every_grid(registry: &loom_core::Registry) -> Vec<(&'static str, GridView)> {
    registry
        .iter()
        .flat_map(|d| {
            d.panel.widgets.iter().filter_map(move |w| match w.kind {
                loom_core::WidgetKind::Grid { spec } => Some((d.id, grid_view(d, w, spec))),
                _ => None,
            })
        })
        .collect()
}

/// Each lane name of a step grid in `registry` that its column cuts, with
/// its module. A grid of one lane has no column: its name is its caption.
fn cut_lane_names(registry: &loom_core::Registry) -> Vec<(&'static str, String)> {
    every_grid(registry)
        .into_iter()
        .filter(|(_, view)| view.label_units() > 0)
        .flat_map(|(module, view)| {
            (0..view.lanes.len())
                .filter(|&lane| view.lane_name(lane) != view.lanes[lane].label)
                .map(|lane| (module, view.lanes[lane].label.clone()))
                .collect::<Vec<_>>()
        })
        .collect()
}

/// Every lane name of a shipped module's step grid fits its column at the
/// tile's text size, so no shipped module cuts one: "…" is only a safety
/// net (panel-widgets.md, Step grid, Lane names). No shipped module has a
/// step grid yet, so today it checks the test below's control only.
#[test]
fn every_shipped_lane_name_fits_its_column() {
    assert_eq!(cut_lane_names(&loom_modules::registry()), []);
}

/// The fit check finds a cut name: over the test modules too, it finds
/// exactly the one `test.sequence` cuts on purpose.
#[test]
fn the_fit_check_finds_a_cut_lane_name() {
    assert_eq!(
        cut_lane_names(&crate::registry(true)),
        [("test.sequence", "Gate and value".to_owned())]
    );
}

/// No two lanes of one grid read alike in the column, even where a name is
/// cut, on any module, the test modules too: `test.sequence` cuts its first
/// lane's name beside a lane whose name starts the same.
#[test]
fn no_two_lanes_of_a_grid_read_alike() {
    let grids = every_grid(&crate::registry(true));
    assert!(
        grids
            .iter()
            .any(|(_, view)| (0..view.lanes.len()).any(|lane| view.lane_name(lane) != view.lanes[lane].label)),
        "a grid with a cut name is checked"
    );
    for (module, view) in grids.iter().filter(|(_, view)| view.label_units() > 0) {
        let shown: std::collections::HashSet<_> = (0..view.lanes.len()).map(|lane| view.lane_name(lane)).collect();
        assert_eq!(shown.len(), view.lanes.len(), "{module}: two lanes read alike");
    }
}

/// A part in a slot is drawn on its slot's tile, under the slot's ID, so
/// its grids are kept under that ID too: the canvas finds their cells.
#[test]
fn a_grid_in_a_slot_is_kept_by_the_slots_tile() {
    let mut ui = crate::ui_test::Ui::open("subtractive.ron");
    let module = ui.app_mut().session.controller.add_module("test.sequence").unwrap();
    ui.app_mut().commit();
    let _ = ui.app_mut().send(crate::Message::MakeSlot {
        module: module.0,
        role: "loom.role.source".to_string(),
    });
    let app = ui.app_mut();
    let slot = app.session.hierarchy.slot_of_part(module).expect("a slot");
    app.refresh_values();
    let (pattern, _, _) = grid("pattern");
    let views = app.session.data_widgets.views();
    assert!(views.grid(slot.0, pattern).is_some(), "under the slot's tile");
    assert!(views.grid(module.0, pattern).is_none(), "not under the part");
    let tile = app.session.scene.module(slot.0).expect("the slot's tile");
    assert!(
        tile.panel
            .widgets
            .iter()
            .any(|w| matches!(w.kind, loom_canvas::WidgetViewKind::Grid(_))),
        "the slot's tile draws the grid"
    );
}
