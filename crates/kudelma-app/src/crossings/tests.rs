//! Tests of the crossing grid's words and values in the app.

use super::whole_decibels;
use crate::ui_test::Ui;
use crate::{Message, learn};
use kudelma_canvas::{CanvasEvent, ControlPart};
use kudelma_core::{ModuleId, ParamKey, param};
use kudelma_modules::route::MATRIX;

/// The number is whole dB with its sign: the true minus sign below 0, a
/// plus above, and none on 0; halves round away from 0.
#[test]
fn the_number_is_whole_decibels_with_its_sign() {
    let gain = |db: f32| 10f32.powf(db / 20.0);
    assert_eq!(whole_decibels(gain(6.0)), "+6");
    assert_eq!(whole_decibels(1.0), "0");
    assert_eq!(whole_decibels(gain(-0.4)), "0");
    assert_eq!(whole_decibels(gain(-6.0)), "\u{2212}6");
    assert_eq!(whole_decibels(gain(-12.5)), "\u{2212}13");
    assert_eq!(whole_decibels(gain(-100.0)), "\u{2212}100");
}

/// The grid's widget index on the Matrix.
pub(super) const GRID: usize = 0;

/// A window on `sine.ron` with a new Matrix, and the Matrix's ID.
pub(super) fn with_matrix() -> (Ui, u32) {
    let mut ui = Ui::open("sine.ron");
    let id = ui
        .app_mut()
        .session
        .controller
        .add_module(&MATRIX)
        .expect("a built-in module");
    ui.app_mut().commit();
    let _ = ui.redraw();
    (ui, id.0)
}

/// The stored value of `key` on the Matrix.
pub(super) fn value(ui: &Ui, module: u32, key: ParamKey) -> f32 {
    ui.app()
        .session
        .controller
        .graph()
        .node(ModuleId(module))
        .unwrap()
        .params[key.index()]
}

/// How many undo steps the app holds.
pub(super) fn steps(ui: &Ui) -> usize {
    ui.app().session.edits.history.len()
}

/// Sends `event` to the app as the canvas would.
fn send(ui: &mut Ui, event: CanvasEvent) {
    ui.send(Message::Canvas(event));
}

/// A reset of a cell puts its level and its mute back to their defaults,
/// as one undo step (panel-widgets.md, Crossing grid, Pointer).
#[test]
fn a_reset_puts_back_the_level_and_the_mute_in_one_step() {
    let (mut ui, matrix) = with_matrix();
    let (level, mute) = (param!(MATRIX, "in1_to_out2"), param!(MATRIX, "mute_in1_to_out2"));
    let set = |part, value| CanvasEvent::SetValue {
        module: matrix,
        widget: GRID,
        value,
        part,
    };
    send(&mut ui, set(ControlPart::Level(1), 0.5));
    send(&mut ui, set(ControlPart::Mute(1), 1.0));
    assert_eq!((value(&ui, matrix, level), value(&ui, matrix, mute)), (0.5, 1.0));
    let before = steps(&ui);
    send(
        &mut ui,
        CanvasEvent::ResetControl {
            module: matrix,
            widget: GRID,
            part: ControlPart::Level(1),
        },
    );
    assert_eq!((value(&ui, matrix, level), value(&ui, matrix, mute)), (0.0, 0.0));
    assert_eq!(steps(&ui), before + 1, "one step");
}

/// A drag is one step, a click's mute is one step, and a drag put back by
/// Escape leaves none.
#[test]
fn a_drag_is_one_step_and_a_drag_put_back_is_none() {
    let (mut ui, matrix) = with_matrix();
    let level = param!(MATRIX, "in2_to_out2");
    let turn = |position| CanvasEvent::SetControl {
        module: matrix,
        widget: GRID,
        position,
        part: ControlPart::Level(5),
    };
    let before = steps(&ui);
    send(&mut ui, CanvasEvent::GestureStart);
    send(&mut ui, turn(0.4));
    send(&mut ui, turn(0.3));
    send(&mut ui, CanvasEvent::GestureEnd);
    assert_eq!(steps(&ui), before + 1, "a drag is one step");
    let start = value(&ui, matrix, level);
    send(&mut ui, CanvasEvent::GestureStart);
    send(&mut ui, turn(0.9));
    send(
        &mut ui,
        CanvasEvent::SetValue {
            module: matrix,
            widget: GRID,
            value: start,
            part: ControlPart::Level(5),
        },
    );
    send(&mut ui, CanvasEvent::GestureEnd);
    assert_eq!(value(&ui, matrix, level), start);
    assert_eq!(steps(&ui), before + 1, "a drag put back leaves no step");
    send(&mut ui, CanvasEvent::GestureStart);
    send(
        &mut ui,
        CanvasEvent::SetControl {
            module: matrix,
            widget: GRID,
            position: 1.0,
            part: ControlPart::Mute(5),
        },
    );
    send(&mut ui, CanvasEvent::GestureEnd);
    assert_eq!(value(&ui, matrix, param!(MATRIX, "mute_in2_to_out2")), 1.0);
    assert_eq!(steps(&ui), before + 2, "a click is one step");
}

/// A gesture meant for one value, such as a typed value, a reset, or a
/// screen reader's set, changes no parameter of the grid: only a cell's
/// part names one.
#[test]
fn a_gesture_for_one_value_changes_nothing_on_the_grid() {
    let (mut ui, matrix) = with_matrix();
    let all = |ui: &Ui| {
        ui.app()
            .session
            .controller
            .graph()
            .node(ModuleId(matrix))
            .unwrap()
            .params
            .clone()
    };
    let before = all(&ui);
    for part in [ControlPart::Main, ControlPart::Second, ControlPart::Both] {
        send(
            &mut ui,
            CanvasEvent::SetControl {
                module: matrix,
                widget: GRID,
                position: 0.2,
                part,
            },
        );
        send(
            &mut ui,
            CanvasEvent::SetValue {
                module: matrix,
                widget: GRID,
                value: 0.2,
                part,
            },
        );
        send(
            &mut ui,
            CanvasEvent::ResetControl {
                module: matrix,
                widget: GRID,
                part,
            },
        );
    }
    send(
        &mut ui,
        CanvasEvent::TypedValue {
            module: matrix,
            widget: GRID,
            text: "-6".into(),
        },
    );
    assert_eq!(all(&ui), before);
}

/// In learn mode a press on the grid arms nothing: each crossing has a
/// level and a mute, which the inspector arms (panel-widgets.md, Crossing
/// grid, MIDI learn).
#[test]
fn learn_on_the_grid_arms_nothing() {
    let (mut ui, matrix) = with_matrix();
    ui.send(Message::Learn(learn::Message::Toggle));
    send(
        &mut ui,
        CanvasEvent::Learn {
            module: matrix,
            widget: GRID,
        },
    );
    assert_eq!(ui.app().session.learn.armed().map(|armed| armed.param), None);
}

/// The grid's own node on the Matrix: it binds the first crossing's level.
pub(super) fn grid_id(matrix: u32) -> kudelma_ui_core::UiId {
    crate::a11y::tree::tile_id(matrix).with("param").with("in1_to_out1")
}

/// A screen reader finds a group for each input, and in each, for each
/// crossing, a slider of its level and a switch of its mute
/// (panel-widgets.md, Crossing grid, Screen reader).
#[test]
fn a_screen_reader_finds_a_row_of_crossings_for_each_input() {
    use accesskit::Role;
    let (mut ui, matrix) = with_matrix();
    let tree = ui.a11y_tree();
    let grid = tree.node_by_id(&grid_id(matrix));
    assert_eq!((grid.role(), grid.name()), (Role::Group, Some("Crossings")));
    let row = tree.node_by_id(&grid_id(matrix).with("row").with(1u64));
    assert_eq!((row.role(), row.name()), (Role::Group, Some("In 2")));
    assert_eq!(row.size_of_set(), Some(4));
    let level = row.node("In 2 to out 3");
    assert_eq!(level.role(), Role::Slider);
    assert!(
        level.description().is_some_and(|words| words.ends_with("dB")),
        "{:?}",
        level.description()
    );
    let mute = row.node("Mute in 2 to out 3");
    assert_eq!(mute.role(), Role::Button);
    let names = row
        .children()
        .iter()
        .filter_map(|node| node.name())
        .map(str::to_owned)
        .collect::<Vec<_>>();
    assert_eq!(names.len(), 8, "{names:?}");
}

/// A screen reader's Click flips a crossing's mute, and Increment and
/// SetValue change its level, each one undo step.
#[test]
fn a_screen_reader_mutes_and_sets_a_crossing() {
    let (mut ui, matrix) = with_matrix();
    let row = grid_id(matrix).with("row").with(1u64);
    let level_key = param!(MATRIX, "in2_to_out3");
    let mute_key = param!(MATRIX, "mute_in2_to_out3");
    ui.a11y_action(&row.clone().with(2u64).with("mute"), accesskit::Action::Click);
    assert_eq!(value(&ui, matrix, mute_key), 1.0);
    let before = value(&ui, matrix, level_key);
    ui.a11y_action(&row.clone().with(2u64).with("level"), accesskit::Action::Increment);
    assert!(value(&ui, matrix, level_key) > before);
    ui.a11y_set_value(&row.with(2u64).with("level"), 0.5);
    assert!((value(&ui, matrix, level_key) - 0.5).abs() < 1e-6);
    assert_eq!(
        value(&ui, matrix, param!(MATRIX, "in2_to_out2")),
        value(&ui, matrix, param!(MATRIX, "in1_to_out1"))
    );
}

/// In learn mode the inspector arms each of the Matrix's 32 parameters,
/// every level and every mute, by a pointer's click on its Learn button
/// and by the keys on it (midi-learn.md, Making a mapping).
#[test]
fn the_inspector_arms_every_crossing_by_pointer_and_by_keys() {
    use crate::inspector::ids;
    let (mut ui, matrix) = with_matrix();
    ui.resize(1400.0, 6000.0);
    ui.send(Message::Canvas(CanvasEvent::Select(vec![matrix])));
    ui.send(Message::Learn(learn::Message::Toggle));
    let _ = ui.redraw();
    // Every level and every mute: the parameters past the crossings, as
    // the rotation, are not the grid's.
    let crossing = |name: &str| name.starts_with("in") || name.starts_with("mute_in");
    let names: Vec<(usize, &str)> = (MATRIX.params.iter().map(|spec| spec.name).enumerate())
        .filter(|(_, name)| crossing(name))
        .collect();
    assert_eq!(names.len(), 32);
    let none = kudelma_ui_core::Modifiers::NONE;
    for &(index, name) in &names {
        let button = ids::part(&ids::row(matrix, ids::Kind::Param, name), "midi/line/learn");
        ui.lay_out_panels();
        let _ = ui.click_at(&button);
        let armed = ui.app().session.learn.armed().map(|armed| armed.param);
        assert_eq!(armed, Some((matrix, index)), "{name} by pointer");
        let _ = ui.click_at(&button);
        assert_eq!(ui.app().session.learn.armed(), None, "{name} again disarms");
    }
    // The keys: Tab walks the inspector, and Space on each Learn button
    // arms its parameter.
    ui.focus(&ids::part(
        &ids::row(matrix, ids::Kind::Param, names[0].1),
        "midi/line/learn",
    ));
    let mut armed_by_keys = Vec::new();
    for _ in 0..400 {
        let focused = ui.runtime().focused().cloned();
        if let Some(&(index, name)) = names.iter().find(|(_, name)| {
            focused.as_ref() == Some(&ids::part(&ids::row(matrix, ids::Kind::Param, name), "midi/line/learn"))
        }) {
            let _ = ui.tap(kudelma_ui_core::Key::Space, none);
            let armed = ui.app().session.learn.armed().map(|armed| armed.param);
            assert_eq!(armed, Some((matrix, index)), "{name} by keys");
            let _ = ui.tap(kudelma_ui_core::Key::Space, none);
            armed_by_keys.push(index);
        }
        let _ = ui.tap(kudelma_ui_core::Key::Tab, none);
        if armed_by_keys.len() == names.len() {
            break;
        }
    }
    let every: Vec<usize> = names.iter().map(|&(index, _)| index).collect();
    assert_eq!(armed_by_keys, every, "Tab reaches every Learn button in order");
}

/// A screen reader's ShowContextMenu on a crossing's level or its mute
/// opens that cell's menu (panel-widgets.md, Crossing grid, Context menu).
#[test]
fn a_screen_reader_opens_a_crossing_s_menu() {
    let (mut ui, matrix) = with_matrix();
    ui.centre_on(matrix);
    let cell = grid_id(matrix).with("row").with(1u64).with(2u64);
    for part in ["level", "mute"] {
        let _ = ui.a11y_tree();
        ui.a11y_action(&cell.clone().with(part), accesskit::Action::ShowContextMenu);
        let _ = ui.redraw();
        assert_eq!(ui.app().overlays.tile_menu_cell(), Some((1, 2)), "{part}");
        let menu = ui.app().menu_model().expect("the tile menu");
        assert!(menu.items.iter().any(|item| item.label == super::SET_LEVEL), "{part}");
        ui.send(Message::CloseTileMenu);
    }
}

/// The inspector exposes one crossing's level or mute by itself, by a
/// pointer's click on its Expose button and by the keys on it. The grid
/// has no Cmd-drag of its own yet (panel-widgets.md, Crossing grid).
#[test]
fn the_inspector_exposes_one_crossing_by_pointer_and_by_keys() {
    use crate::inspector::ids;
    let (mut ui, matrix) = with_matrix();
    ui.resize(1400.0, 6000.0);
    ui.send(Message::Canvas(CanvasEvent::Select(vec![matrix])));
    let _ = ui.redraw();
    let exposed = |ui: &Ui| -> Vec<String> {
        let items = ui
            .app()
            .session
            .hierarchy
            .surface_items(&kudelma_patch::ModulePath::root());
        items
            .iter()
            .map(|item| item.param().unwrap_or_default().to_string())
            .collect()
    };
    let level = ids::expose(&ids::row(matrix, ids::Kind::Param, "in2_to_out3"), false);
    ui.lay_out_panels();
    let _ = ui.click_at(&level);
    let _ = ui.redraw();
    assert_eq!(exposed(&ui), ["in2_to_out3"], "by pointer");
    let mute = ids::expose(&ids::row(matrix, ids::Kind::Param, "mute_in2_to_out3"), false);
    crate::surface::app_tests::press(&mut ui, &mute);
    assert_eq!(exposed(&ui), ["in2_to_out3", "mute_in2_to_out3"], "by keys");
}

/// The bar of what passes a crossing is its input's level times its set
/// gain, on the level's mapping, so a full-scale input at 0 dB meets the
/// line. A muted crossing, a closed one, and an unpatched row show no bar
/// (panel-widgets.md, Crossing grid).
#[test]
fn a_bar_shows_what_passes_an_open_crossing() {
    let (mut ui, id) = with_matrix();
    let kudelma_core::WidgetKind::Crossings { spec } = MATRIX.panel.widgets[GRID].kind else {
        panic!("the Matrix's grid");
    };
    // Only In 1 is patched, at full scale.
    let level = |port: usize| (port == 0).then_some(1.0);
    let passes = |ui: &Ui| {
        let node = ui
            .app()
            .session
            .controller
            .graph()
            .node(ModuleId(id))
            .expect("the Matrix");
        super::passes(&MATRIX, node, spec, &level)
    };
    let shown = passes(&ui);
    let line = ui
        .app()
        .session
        .values
        .get(id, GRID)
        .and_then(|v| v.crossings.clone())
        .expect("cells");
    assert_eq!(
        shown[0],
        Some(line.cells[0].position),
        "full scale at 0 dB meets the line"
    );
    assert_eq!(shown[1], None, "a closed crossing passes nothing");
    assert!(shown[4..].iter().all(Option::is_none), "unpatched rows show no bar");
    ui.app_mut()
        .session
        .controller
        .set(ModuleId(id), param!(MATRIX, "mute_in1_to_out1"), 1.0)
        .expect("the Matrix");
    assert_eq!(passes(&ui)[0], None, "a muted crossing shows no bar");
}

/// The grid takes its turn from the Matrix's rotation, fading, and mix
/// reads, and a refresh of its settings keeps it (panel-widgets.md,
/// Crossing grid, Rotation).
#[test]
fn the_grid_takes_its_turn_from_the_matrix_s_reads() {
    let (mut ui, id) = with_matrix();
    let turn = |ui: &Ui| {
        ui.app()
            .session
            .values
            .get(id, GRID)
            .and_then(|v| v.crossings.clone())
            .expect("cells")
            .turn
    };
    assert_eq!(turn(&ui).rotation, 0);
    let lights = &mut ui.app_mut().session.lights;
    lights.insert((id, GRID, 0), 2.0);
    lights.insert((id, GRID, 1), 1.0);
    lights.insert((id, GRID, 2), 0.5);
    ui.app_mut().fill_crossing_meters();
    assert!(
        ui.app().visible_owners().contains(&id),
        "the grid's tile reports its live values"
    );
    let fading = kudelma_canvas::CrossingTurn {
        rotation: 2,
        fading: 1,
        mix: 0.5,
    };
    assert_eq!(turn(&ui), fading);
    let _ = ui.redraw();
    assert_eq!(turn(&ui), fading, "a redraw keeps it");
}

/// The grid watches its three reads as a lamp column does, so under
/// reduced motion its turn moves at most every 250 ms (panel-widgets.md,
/// Crossing grid, Rotation).
#[test]
fn the_grid_watches_its_turn_as_a_playing_step() {
    let (ui, id) = with_matrix();
    let on_screen = ui.app().watched_lights().expect("lights on screen");
    let reads: Vec<_> = on_screen
        .lights
        .iter()
        .filter(|entry| entry.light.0 == id && entry.light.1 == GRID)
        .collect();
    assert_eq!(reads.len(), 3, "rotation, fading, and mix");
    assert!(reads.iter().all(|entry| entry.playing && entry.readout.is_some()));
}

/// The tile's spoken line names the open crossings by input and the output
/// each feeds now, counts them past six, says when none passes, and says
/// "Turned 1." while turned (panel-widgets.md, Crossing grid, Screen
/// reader).
#[test]
fn the_spoken_line_names_the_open_crossings() {
    let (mut ui, id) = with_matrix();
    let kudelma_core::WidgetKind::Crossings { spec } = MATRIX.panel.widgets[GRID].kind else {
        panic!("the Matrix's grid");
    };
    let line = |ui: &Ui, rotation: usize| {
        let node = ui
            .app()
            .session
            .controller
            .graph()
            .node(ModuleId(id))
            .expect("the Matrix");
        super::spoken_line(MATRIX.name, &MATRIX, node, spec, rotation)
    };
    assert_eq!(
        line(&ui, 0),
        "Matrix. In 1 to out 1, in 2 to out 2, in 3 to out 3, in 4 to out 4."
    );
    assert_eq!(
        line(&ui, 1),
        "Matrix. Turned 1. In 1 to out 2, in 2 to out 3, in 3 to out 4, in 4 to out 1."
    );
    let set = |ui: &mut Ui, key: ParamKey, value: f32| {
        ui.app_mut()
            .session
            .controller
            .set(ModuleId(id), key, value)
            .expect("the Matrix");
    };
    for key in [
        param!(MATRIX, "in1_to_out2"),
        param!(MATRIX, "in1_to_out3"),
        param!(MATRIX, "in2_to_out1"),
        param!(MATRIX, "in3_to_out1"),
        param!(MATRIX, "in4_to_out2"),
    ] {
        set(&mut ui, key, 0.5);
    }
    assert_eq!(line(&ui, 0), "Matrix. 9 open crossings.");
    assert_eq!(line(&ui, 1), "Matrix. Turned 1. 9 open crossings.");
    // A muted crossing and one set to 0 are not open.
    for key in [
        param!(MATRIX, "mute_in1_to_out1"),
        param!(MATRIX, "mute_in2_to_out2"),
        param!(MATRIX, "mute_in3_to_out3"),
        param!(MATRIX, "mute_in4_to_out4"),
    ] {
        set(&mut ui, key, 1.0);
    }
    for key in [
        param!(MATRIX, "in1_to_out2"),
        param!(MATRIX, "in1_to_out3"),
        param!(MATRIX, "in2_to_out1"),
        param!(MATRIX, "in3_to_out1"),
        param!(MATRIX, "in4_to_out2"),
    ] {
        set(&mut ui, key, 0.0);
    }
    assert_eq!(line(&ui, 0), "Matrix. Nothing passes.");
    assert_eq!(line(&ui, 2), "Matrix. Turned 2. Nothing passes.");
}

/// The grid's menu has its Expose for the whole grid, named for it and
/// dimmed with the reason and the way that works. Before this, it exposed
/// In 1 to out 1 alone (sub-patches.md, Exposing a whole crossing grid).
#[test]
fn the_grids_menu_expose_is_dimmed_with_its_reason() {
    let (mut ui, matrix) = with_matrix();
    ui.send(Message::Canvas(CanvasEvent::TileMenu {
        module: matrix,
        widget: Some(GRID),
        at: kudelma_ui_core::Point::new(100.0, 100.0),
        area: kudelma_ui_core::Rect::new(
            kudelma_ui_core::Point::ORIGIN,
            kudelma_ui_core::Size::new(1200.0, 800.0),
        ),
        cell: None,
        point: None,
        by_key: true,
    }));
    let menu = ui.app().menu_model().expect("the tile menu");
    let first = &menu.items[0];
    assert_eq!(first.label, "Expose Crossings on front panel");
    assert!(first.message.is_none(), "dimmed");
    assert_eq!(
        first.description.as_deref(),
        Some(crate::inspector::exposure::GRID_NOT_YET)
    );
    let surface = ui
        .app()
        .session
        .hierarchy
        .surface_items(&kudelma_patch::ModulePath::root());
    assert!(surface.is_empty(), "nothing is exposed");
}

/// With one crossing exposed from its row, the grid is not marked exposed:
/// it is exposed whole or not at all. Before this, In 1 to out 1 marked the
/// whole grid.
#[test]
fn one_exposed_crossing_does_not_mark_the_grid() {
    use crate::inspector::ids;
    let (mut ui, matrix) = with_matrix();
    ui.resize(1400.0, 6000.0);
    ui.send(Message::Canvas(CanvasEvent::Select(vec![matrix])));
    let _ = ui.redraw();
    let level = ids::expose(&ids::row(matrix, ids::Kind::Param, "in1_to_out1"), false);
    ui.lay_out_panels();
    let _ = ui.click_at(&level);
    let _ = ui.redraw();
    let surface = ui
        .app()
        .session
        .hierarchy
        .surface_items(&kudelma_patch::ModulePath::root());
    assert_eq!(surface.len(), 1, "In 1 to out 1 is exposed");
    let snapshot = ui.app().ui_snapshot();
    let tile = snapshot
        .tiles
        .iter()
        .find(|tile| tile.id == matrix)
        .expect("the Matrix tile");
    let grid = (tile.widgets.iter())
        .find(|widget| widget.kind == "crossing_grid")
        .expect("the crossing grid");
    assert!(!grid.exposed, "the grid is not marked exposed");
}
