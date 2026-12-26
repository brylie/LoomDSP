//! Tests for a step grid's keys (panel-widgets.md, Step grid, Keyboard).

use super::*;
use crate::DataViews;
use crate::camera::Camera;
use crate::data_view::{GridCell, GridData, GridLaneView, GridView};
use crate::scene::{HoverText, ModuleView, PanelView, WidgetView};
use crate::{FocusedCell, LearnView};

/// The tile's ID.
const TILE: u32 = 1;
/// The grid's widget index: a knob comes first.
const GRID_WIDGET: usize = 1;
/// The lanes, top first.
const GATE: usize = 0;
const VALUE: usize = 1;
const BOTH: usize = 2;
const CHORD: usize = 3;

/// A tile with a knob, then a grid of a gate, a value, a both, and a chord
/// lane, 4 steps across.
fn scene() -> Scene {
    scene_hiding(false)
}

/// [`scene`], with the grid hidden by a mode if `hidden`.
fn scene_hiding(hidden: bool) -> Scene {
    scene_laid(hidden, crate::GridLayout::Rows)
}

/// [`scene`], with the grid hidden by a mode if `hidden`, in `layout`.
fn scene_laid(hidden: bool, layout: crate::GridLayout) -> Scene {
    let widget = |kind, y| WidgetView {
        kind,
        x: 0,
        y,
        label: String::new(),
        hover: HoverText::default(),
        hidden: false,
        exposed: false,
        inert: false,
        unused: None,
        given_size: None,
        takes_modulation: false,
        level: false,
        joined: None,
    };
    let lane = |label: &str, form| GridLaneView {
        label: label.into(),
        form,
        kind: None,
    };
    let grid = GridView {
        layout,
        lanes: vec![
            lane("Gate", LaneForm::Gates),
            lane("Level", LaneForm::Values),
            lane("Accent", LaneForm::Both),
            lane("Chord", LaneForm::Chords),
        ],
        across: 4,
        steps: 4,
        larger: false,
        notes: crate::NoteSet::No,
        names: crate::data_view::LABEL_UNITS,
        scrolls: false,
        picker: false,
        under_face: false,
        adds: false,
    };
    let mut tile = ModuleView {
        size: None,
        unknown: false,
        voices: 1,
        id: TILE,
        title: "Steps".into(),
        hover: HoverText::default(),
        choice_icon: None,
        icon: None,
        position: Point::ORIGIN,
        inputs: vec![],
        outputs: vec![],
        panel: PanelView {
            width: 11,
            height: 12,
            widgets: vec![
                widget(WidgetViewKind::Knob { steps: 0 }, 0),
                widget(WidgetViewKind::Grid(Box::new(grid)), 3),
            ],
            ..PanelView::default()
        },
    };
    tile.panel.widgets[GRID_WIDGET].hidden = hidden;
    Scene::new(vec![tile], Vec::new())
}

/// The grid's cells, `lengths` drawn in each lane: the first gate on,
/// values at 0.5, the both lane's first gate on at 0.25, and a chord on the
/// first step.
fn views(lengths: [usize; 4]) -> DataViews {
    let cell = |on, value| GridCell::new(on, value);
    let lane = |length: usize, first: GridCell, rest: GridCell| {
        (0..length)
            .map(|step| if step == 0 { first } else { rest })
            .collect::<Vec<_>>()
    };
    let mut views = DataViews::default();
    views.set(
        TILE,
        GRID_WIDGET,
        GridData {
            lanes: vec![
                lane(lengths[0], cell(true, 0.0), cell(false, 0.0)),
                lane(lengths[1], cell(false, 0.5), cell(false, 0.5)),
                lane(lengths[2], cell(true, 0.25), cell(false, 0.25)),
                lane(lengths[3], cell(true, 0.0), cell(false, 0.0)),
            ],
            ..GridData::default()
        },
    );
    views
}

/// Every lane at its full 4 steps.
const FULL: [usize; 4] = [4; 4];

/// A state at zoom 1, with the grid focused from the keyboard, outside.
fn focused() -> CanvasInput {
    let mut state = CanvasInput {
        camera: Camera {
            origin: Point::ORIGIN,
            zoom: 1.0,
        },
        ..CanvasInput::default()
    };
    state.focus.set(TILE, GRID_WIDGET, true);
    state
}

/// A key press, with the repeat flag.
fn key_event(key: Key, modifiers: Modifiers, repeat: bool) -> Event {
    Event::Key(KeyEvent::Pressed {
        key,
        modifiers,
        text: None,
        repeat,
        code: kudelma_ui_core::Code::Other,
    })
}

/// Sends a key, and what the canvas answered.
fn press(canvas: &CanvasModel<'_>, state: &mut CanvasInput, key: Key, modifiers: Modifiers) -> Reaction {
    send(canvas, state, key, modifiers, false)
}

/// Sends a key, a repeat if `repeat`, and what the canvas answered.
fn send(canvas: &CanvasModel<'_>, state: &mut CanvasInput, key: Key, modifiers: Modifiers, repeat: bool) -> Reaction {
    let bounds = Rect::new(Point::ORIGIN, Size::new(800.0, 600.0));
    let mut out = Reaction::default();
    let event = key_event(key, modifiers, repeat);
    canvas.handle(
        state,
        Some(&event),
        Some(Point::new(700.0, 500.0)),
        bounds,
        Instant::now(),
        &mut out,
    );
    out
}

/// The cell the keyboard is on, as (lane, step, grab).
fn on(state: &CanvasInput) -> Option<(usize, usize, bool)> {
    state.focus.grid_cell().map(|cell| (cell.lane, cell.step, cell.grab))
}

/// Only the grid's edits, in order.
fn edits(out: &Reaction) -> Vec<GridEdit> {
    out.events
        .iter()
        .filter_map(|event| match event {
            CanvasEvent::GridEdit {
                module: TILE,
                widget: GRID_WIDGET,
                edit,
                moving: false,
                ..
            } => Some(edit.clone()),
            CanvasEvent::GridEdit { .. } => panic!("an edit with the wrong grid or moving: {event:?}"),
            _ => None,
        })
        .collect()
}

/// True if the canvas ended the edit group.
fn ends_group(out: &Reaction) -> bool {
    out.events.contains(&CanvasEvent::EditGroupEnd)
}

/// The grid is a focus stop after the knob, though it is no control, so
/// learn mode arms nothing on it.
#[test]
fn the_grid_is_a_focus_stop() {
    let scene = scene();
    let panel = &scene.module(TILE).unwrap().panel;
    assert_eq!(super::super::panel_input::focusable(panel), [0, GRID_WIDGET]);
    assert!(!panel.widgets[GRID_WIDGET].is_control());
}

/// Enter goes inside on the first cell. The arrows move a step or a lane
/// and stop at the ends, Home and End go to a lane's ends, Ctrl or Cmd
/// with them to the grid's first and last cell, and Page Up and Page Down
/// to the first and last lane in the same step.
#[test]
fn the_keys_move_between_cells_and_stop_at_the_ends() {
    let (scene, views, selected) = (scene(), views(FULL), BTreeSet::from([TILE]));
    let canvas = CanvasModel::new(&scene, &selected).data(&views);
    let mut state = focused();
    let out = press(&canvas, &mut state, Key::Enter, Modifiers::NONE);
    assert!(out.taken);
    assert_eq!(on(&state), Some((GATE, 0, false)));
    let command = Modifiers::platform_shortcut();
    for (key, modifiers, expected) in [
        (Key::Left, Modifiers::NONE, (GATE, 0)),
        (Key::Up, Modifiers::NONE, (GATE, 0)),
        (Key::Right, Modifiers::NONE, (GATE, 1)),
        (Key::Right, Modifiers::SHIFT, (GATE, 2)),
        (Key::Down, Modifiers::NONE, (VALUE, 2)),
        (Key::End, Modifiers::NONE, (VALUE, 3)),
        (Key::Right, Modifiers::NONE, (VALUE, 3)),
        (Key::Home, Modifiers::NONE, (VALUE, 0)),
        (Key::PageDown, Modifiers::NONE, (CHORD, 0)),
        (Key::Down, Modifiers::NONE, (CHORD, 0)),
        (Key::End, command, (CHORD, 3)),
        (Key::PageUp, Modifiers::NONE, (GATE, 3)),
        (Key::Home, command, (GATE, 0)),
    ] {
        let out = press(&canvas, &mut state, key, modifiers);
        assert!(out.taken, "{key:?}");
        assert_eq!(
            on(&state).map(|(lane, step, _)| (lane, step)),
            Some(expected),
            "{key:?}"
        );
        assert!(edits(&out).is_empty(), "{key:?}");
    }
}

/// On a keyboard with no Home, End, or Page keys, Ctrl+Left and Ctrl+Right
/// (Cmd on a Mac) do what Home and End do, and Ctrl+Up and Ctrl+Down what
/// Page Up and Page Down do; during a grab, Ctrl+Up and Ctrl+Down page the
/// value (panel-widgets.md, Step grid, Keyboard).
#[test]
fn the_command_arrows_stand_for_home_end_and_the_page_keys() {
    let (scene, views, selected) = (scene(), views(FULL), BTreeSet::from([TILE]));
    let canvas = CanvasModel::new(&scene, &selected).data(&views);
    let mut state = focused();
    press(&canvas, &mut state, Key::Enter, Modifiers::NONE);
    press(&canvas, &mut state, Key::Down, Modifiers::NONE);
    let command = Modifiers::platform_shortcut();
    for (key, expected) in [
        (Key::Right, (VALUE, 3)),
        (Key::Left, (VALUE, 0)),
        (Key::Down, (CHORD, 0)),
        (Key::Up, (GATE, 0)),
    ] {
        let out = press(&canvas, &mut state, key, command);
        assert!(out.taken, "{key:?}");
        assert_eq!(
            on(&state).map(|(lane, step, _)| (lane, step)),
            Some(expected),
            "{key:?}"
        );
        assert!(edits(&out).is_empty(), "{key:?}");
    }
    press(&canvas, &mut state, Key::Down, Modifiers::NONE);
    press(&canvas, &mut state, Key::Enter, Modifiers::NONE);
    assert_eq!(on(&state), Some((VALUE, 0, true)));
    let out = press(&canvas, &mut state, Key::Up, command);
    let [GridEdit::Value { value, .. }] = edits(&out)[..] else {
        panic!("{:?}", edits(&out));
    };
    assert!((value - 0.6).abs() < 1e-6, "a page up from 0.5: {value}");
}

/// A move to a lane that draws fewer steps lands on its last drawn cell.
#[test]
fn a_move_to_a_shorter_lane_lands_on_its_last_cell() {
    let (scene, views, selected) = (scene(), views([4, 2, 4, 4]), BTreeSet::from([TILE]));
    let canvas = CanvasModel::new(&scene, &selected).data(&views);
    let mut state = focused();
    press(&canvas, &mut state, Key::Enter, Modifiers::NONE);
    press(&canvas, &mut state, Key::End, Modifiers::NONE);
    press(&canvas, &mut state, Key::Down, Modifiers::NONE);
    assert_eq!(on(&state), Some((VALUE, 1, false)));
    press(&canvas, &mut state, Key::Down, Modifiers::NONE);
    assert_eq!(on(&state), Some((BOTH, 1, false)), "the step stays where it landed");
}

/// A lane made shorter under the focused cell ends its grab and moves the
/// keyboard to the lane's last drawn cell.
#[test]
fn a_lane_made_shorter_moves_the_focus_to_its_last_cell() {
    let (scene, full, selected) = (scene(), views(FULL), BTreeSet::from([TILE]));
    let mut state = focused();
    {
        let canvas = CanvasModel::new(&scene, &selected).data(&full);
        press(&canvas, &mut state, Key::Enter, Modifiers::NONE);
        press(&canvas, &mut state, Key::Down, Modifiers::NONE);
        press(&canvas, &mut state, Key::End, Modifiers::NONE);
        press(&canvas, &mut state, Key::Space, Modifiers::NONE);
        assert_eq!(on(&state), Some((VALUE, 3, true)));
    }
    let short = self::views([4, 2, 4, 4]);
    let canvas = CanvasModel::new(&scene, &selected).data(&short);
    let out = send(&canvas, &mut state, Key::Up, Modifiers::NONE, false);
    assert!(edits(&out).is_empty(), "the grab ended before the key");
    assert_eq!(on(&state), Some((GATE, 1, false)));
}

/// Space and Enter flip a gate cell, once per press: their repeats are
/// taken and do nothing. Each flip ends the edit group first, so it is a
/// step of its own.
#[test]
fn space_or_enter_flips_a_gate_once_per_press() {
    let (scene, views, selected) = (scene(), views(FULL), BTreeSet::from([TILE]));
    let canvas = CanvasModel::new(&scene, &selected).data(&views);
    let mut state = focused();
    press(&canvas, &mut state, Key::Enter, Modifiers::NONE);
    for key in [Key::Space, Key::Enter] {
        let out = press(&canvas, &mut state, key, Modifiers::NONE);
        assert!(ends_group(&out));
        assert_eq!(
            edits(&out),
            [GridEdit::Set {
                lane: GATE,
                steps: 0..=0,
                on: false,
            }],
            "{key:?}"
        );
        let held = send(&canvas, &mut state, key, Modifiers::NONE, true);
        assert!(held.taken);
        assert!(edits(&held).is_empty(), "{key:?} repeats");
        assert!(!held.events.contains(&CanvasEvent::ToggleRun));
    }
    assert_eq!(on(&state), Some((GATE, 0, false)), "a gate cell is never grabbed");
}

/// On a value cell, Space or Enter grabs it. Up and Right raise it by 1%,
/// Shift by 0.1%, Down and Left lower it, Page Up and Page Down by 10%, each
/// an arrow step of one group; an arrow never moves the focus during a
/// grab. Enter or Escape lets go and ends the group, and then the arrows
/// move again.
#[test]
fn a_grabbed_value_steps_with_the_arrows_and_the_page_keys() {
    let (scene, views, selected) = (scene(), views(FULL), BTreeSet::from([TILE]));
    let canvas = CanvasModel::new(&scene, &selected).data(&views);
    for (grab, release) in [(Key::Space, Key::Enter), (Key::Enter, Key::Escape)] {
        let mut state = focused();
        press(&canvas, &mut state, Key::Enter, Modifiers::NONE);
        press(&canvas, &mut state, Key::Down, Modifiers::NONE);
        press(&canvas, &mut state, Key::Right, Modifiers::NONE);
        let out = press(&canvas, &mut state, grab, Modifiers::NONE);
        assert!(edits(&out).is_empty(), "a grab changes nothing");
        assert_eq!(on(&state), Some((VALUE, 1, true)));
        for (key, modifiers, value) in [
            (Key::Up, Modifiers::NONE, 0.51),
            (Key::Right, Modifiers::NONE, 0.51),
            (Key::Up, Modifiers::SHIFT, 0.501),
            (Key::Down, Modifiers::NONE, 0.49),
            (Key::Left, Modifiers::NONE, 0.49),
            (Key::PageUp, Modifiers::NONE, 0.6),
            (Key::PageDown, Modifiers::NONE, 0.4),
        ] {
            let out = press(&canvas, &mut state, key, modifiers);
            assert!(
                out.events
                    .iter()
                    .any(|event| matches!(event, CanvasEvent::ArrowStep { .. })),
                "{key:?}"
            );
            let [
                GridEdit::Value {
                    lane,
                    step,
                    value: sent,
                },
            ] = edits(&out)[..]
            else {
                panic!("{key:?}: {:?}", edits(&out));
            };
            assert_eq!((lane, step), (VALUE, 1));
            assert!((sent - value).abs() < 1e-6, "{key:?}: {sent}");
            assert_eq!(on(&state), Some((VALUE, 1, true)), "{key:?} moves no focus");
        }
        // Home and End are taken and do nothing during a grab.
        let out = press(&canvas, &mut state, Key::Home, Modifiers::NONE);
        assert!(out.taken && edits(&out).is_empty());
        let out = press(&canvas, &mut state, release, Modifiers::NONE);
        assert!(ends_group(&out), "{release:?}");
        assert_eq!(on(&state), Some((VALUE, 1, false)), "{release:?} lets go");
        press(&canvas, &mut state, Key::Right, Modifiers::NONE);
        assert_eq!(on(&state), Some((VALUE, 2, false)));
    }
}

/// A grabbed value stops at 0 and 1, and an arrow past an end sends
/// nothing.
#[test]
fn a_grabbed_value_stops_at_its_ends() {
    let (scene, selected) = (scene(), BTreeSet::from([TILE]));
    let mut views = views(FULL);
    let mut data = views.grid(TILE, GRID_WIDGET).unwrap().clone();
    data.lanes[VALUE][0].value = 0.995;
    data.lanes[VALUE][1].value = 1.0;
    views.set(TILE, GRID_WIDGET, data);
    let canvas = CanvasModel::new(&scene, &selected).data(&views);
    let mut state = focused();
    press(&canvas, &mut state, Key::Enter, Modifiers::NONE);
    press(&canvas, &mut state, Key::Down, Modifiers::NONE);
    press(&canvas, &mut state, Key::Space, Modifiers::NONE);
    let out = press(&canvas, &mut state, Key::Up, Modifiers::NONE);
    assert_eq!(
        edits(&out),
        [GridEdit::Value {
            lane: VALUE,
            step: 0,
            value: 1.0
        }]
    );
    press(&canvas, &mut state, Key::Enter, Modifiers::NONE);
    press(&canvas, &mut state, Key::Right, Modifiers::NONE);
    press(&canvas, &mut state, Key::Space, Modifiers::NONE);
    assert!(edits(&press(&canvas, &mut state, Key::Up, Modifiers::NONE)).is_empty());
}

/// On a cell of both lanes, Space flips the gate and Enter grabs the
/// value: Space has one meaning on a cell.
#[test]
fn on_a_cell_of_both_space_flips_and_enter_grabs() {
    let (scene, views, selected) = (scene(), views(FULL), BTreeSet::from([TILE]));
    let canvas = CanvasModel::new(&scene, &selected).data(&views);
    let mut state = focused();
    press(&canvas, &mut state, Key::Enter, Modifiers::NONE);
    press(&canvas, &mut state, Key::PageDown, Modifiers::NONE);
    press(&canvas, &mut state, Key::Up, Modifiers::NONE);
    assert_eq!(on(&state), Some((BOTH, 0, false)));
    let out = press(&canvas, &mut state, Key::Space, Modifiers::NONE);
    assert_eq!(
        edits(&out),
        [GridEdit::Set {
            lane: BOTH,
            steps: 0..=0,
            on: false
        }]
    );
    assert_eq!(on(&state), Some((BOTH, 0, false)));
    let out = press(&canvas, &mut state, Key::Enter, Modifiers::NONE);
    assert!(edits(&out).is_empty());
    assert_eq!(on(&state), Some((BOTH, 0, true)));
    let out = press(&canvas, &mut state, Key::Space, Modifiers::NONE);
    assert!(out.taken && edits(&out).is_empty(), "Space during a grab does nothing");
    let out = press(&canvas, &mut state, Key::Up, Modifiers::NONE);
    assert!(matches!(
        edits(&out)[..],
        [GridEdit::Value {
            lane: BOTH,
            step: 0,
            ..
        }]
    ));
}

/// Delete and Backspace reset a cell, once per press, as its own step. A
/// chord cell takes Space, Enter, and Delete and does nothing with them.
#[test]
fn delete_resets_a_cell_and_a_chord_cell_takes_the_keys() {
    let (scene, views, selected) = (scene(), views(FULL), BTreeSet::from([TILE]));
    let canvas = CanvasModel::new(&scene, &selected).data(&views);
    let mut state = focused();
    press(&canvas, &mut state, Key::Enter, Modifiers::NONE);
    press(&canvas, &mut state, Key::Right, Modifiers::NONE);
    for key in [Key::Delete, Key::Backspace] {
        let out = press(&canvas, &mut state, key, Modifiers::NONE);
        assert!(ends_group(&out));
        assert_eq!(edits(&out), [GridEdit::Reset { lane: GATE, step: 1 }], "{key:?}");
        assert!(!out.events.iter().any(|event| matches!(event, CanvasEvent::Delete(_))));
        assert!(edits(&send(&canvas, &mut state, key, Modifiers::NONE, true)).is_empty());
    }
    press(&canvas, &mut state, Key::PageDown, Modifiers::NONE);
    assert_eq!(on(&state), Some((CHORD, 1, false)));
    for key in [Key::Space, Key::Enter, Key::Delete, Key::Backspace] {
        let out = press(&canvas, &mut state, key, Modifiers::NONE);
        assert!(out.taken, "{key:?}");
        assert!(edits(&out).is_empty(), "{key:?}");
        assert_eq!(on(&state), Some((CHORD, 1, false)), "{key:?}");
    }
}

/// Inside, the grid takes `+`, `=`, and G, so they never reach the canvas.
/// With a command key they go on.
#[test]
fn inside_the_grid_takes_plus_equals_and_g() {
    let (scene, views, selected) = (scene(), views(FULL), BTreeSet::from([TILE]));
    let canvas = CanvasModel::new(&scene, &selected).data(&views);
    let mut state = focused();
    press(&canvas, &mut state, Key::Enter, Modifiers::NONE);
    for c in ['+', '=', 'g', 'G'] {
        let out = press(&canvas, &mut state, Key::Character(c), Modifiers::NONE);
        assert!(out.taken, "{c}");
        assert!(
            out.events.iter().all(|event| *event == CanvasEvent::EditGroupEnd),
            "{c}"
        );
    }
    let out = press(&canvas, &mut state, Key::Character('='), Modifiers::platform_shortcut());
    assert!(
        out.events.iter().any(|event| matches!(event, CanvasEvent::Camera(_))),
        "Cmd+= zooms"
    );
}

/// Escape lets go of a grab, then leaves the inside, then leaves the grid:
/// one level each press.
#[test]
fn escape_goes_out_one_level_a_press() {
    let (scene, views, selected) = (scene(), views(FULL), BTreeSet::from([TILE]));
    let canvas = CanvasModel::new(&scene, &selected).data(&views);
    let mut state = focused();
    press(&canvas, &mut state, Key::Enter, Modifiers::NONE);
    press(&canvas, &mut state, Key::Down, Modifiers::NONE);
    press(&canvas, &mut state, Key::Enter, Modifiers::NONE);
    assert_eq!(on(&state), Some((VALUE, 0, true)));
    press(&canvas, &mut state, Key::Escape, Modifiers::NONE);
    assert_eq!(on(&state), Some((VALUE, 0, false)));
    press(&canvas, &mut state, Key::Escape, Modifiers::NONE);
    assert_eq!(on(&state), None);
    assert_eq!(state.focus.control(), Some((TILE, GRID_WIDGET)));
    press(&canvas, &mut state, Key::Escape, Modifiers::NONE);
    assert_eq!(state.focus.control(), None);
}

/// Tab leaves the inside and goes on as the panel's Tab does, and Enter
/// goes back inside on the cell the keyboard left.
#[test]
fn tab_leaves_and_enter_comes_back_to_the_same_cell() {
    let (scene, views, selected) = (scene(), views(FULL), BTreeSet::from([TILE]));
    let canvas = CanvasModel::new(&scene, &selected).data(&views);
    let mut state = focused();
    press(&canvas, &mut state, Key::Enter, Modifiers::NONE);
    press(&canvas, &mut state, Key::PageDown, Modifiers::NONE);
    press(&canvas, &mut state, Key::End, Modifiers::NONE);
    press(&canvas, &mut state, Key::Tab, Modifiers::SHIFT);
    assert_eq!(
        state.focus.control(),
        Some((TILE, 0)),
        "Shift+Tab goes back to the knob"
    );
    assert_eq!(on(&state), None);
    press(&canvas, &mut state, Key::Tab, Modifiers::NONE);
    assert_eq!(state.focus.control(), Some((TILE, GRID_WIDGET)));
    assert_eq!(on(&state), None, "Tab lands outside");
    press(&canvas, &mut state, Key::Enter, Modifiers::NONE);
    assert_eq!(on(&state), Some((CHORD, 3, false)));
}

/// Outside, Space and the arrows are taken and do nothing: they never
/// toggle Run or move the tile.
#[test]
fn outside_space_and_the_arrows_do_nothing() {
    let (scene, views, selected) = (scene(), views(FULL), BTreeSet::from([TILE]));
    let canvas = CanvasModel::new(&scene, &selected).data(&views);
    let mut state = focused();
    for key in [Key::Space, Key::Up, Key::Down, Key::Left, Key::Right] {
        let out = press(&canvas, &mut state, key, Modifiers::NONE);
        assert!(out.taken, "{key:?}");
        assert!(
            !out.events
                .iter()
                .any(|event| matches!(event, CanvasEvent::ToggleRun | CanvasEvent::Move { .. })),
            "{key:?}: {:?}",
            out.events
        );
        assert_eq!(on(&state), None, "{key:?}");
    }
}

/// A move to another cell ends the edit group, so edits on two cells are
/// two undo steps; a key that finds no cell to move to ends nothing.
#[test]
fn a_move_to_another_cell_ends_the_group() {
    let (scene, views, selected) = (scene(), views(FULL), BTreeSet::from([TILE]));
    let canvas = CanvasModel::new(&scene, &selected).data(&views);
    let mut state = focused();
    press(&canvas, &mut state, Key::Enter, Modifiers::NONE);
    assert!(!ends_group(&press(&canvas, &mut state, Key::Left, Modifiers::NONE)));
    assert!(ends_group(&press(&canvas, &mut state, Key::Right, Modifiers::NONE)));
}

/// The canvas tells the app the cell the keyboard is on and its grab, and
/// when it leaves the inside.
#[test]
fn the_app_hears_the_focused_cell() {
    let (scene, views, selected) = (scene(), views(FULL), BTreeSet::from([TILE]));
    let canvas = CanvasModel::new(&scene, &selected).data(&views);
    let mut state = focused();
    let model = |state: &mut CanvasInput, key| {
        let moment = Moment {
            pointer: None,
            bounds: Rect::new(Point::ORIGIN, Size::new(800.0, 600.0)),
            now: Instant::now(),
        };
        state
            .handle(&canvas, &key_event(key, Modifiers::NONE, false), moment)
            .events
            .into_iter()
            .filter(|event| matches!(event, CanvasEvent::CellFocused(_)))
            .collect::<Vec<_>>()
    };
    let cell = |lane, step, grab| {
        CanvasEvent::CellFocused(Some(FocusedCell {
            lane,
            step,
            grab,
            shows: crate::GridAttribute::Value,
            crossing: false,
        }))
    };
    assert_eq!(model(&mut state, Key::Enter), [cell(GATE, 0, false)]);
    assert_eq!(model(&mut state, Key::Down), [cell(VALUE, 0, false)]);
    assert_eq!(model(&mut state, Key::Space), [cell(VALUE, 0, true)]);
    assert_eq!(model(&mut state, Key::Up), []);
    assert_eq!(model(&mut state, Key::Escape), [cell(VALUE, 0, false)]);
    assert_eq!(model(&mut state, Key::Escape), [CanvasEvent::CellFocused(None)]);
}

/// The status line says what the focused cell's keys do, before what the
/// pointer's cell does, and how a grab changes the value.
#[test]
fn the_status_line_says_what_the_keys_do() {
    let (scene, views, selected) = (scene(), views(FULL), BTreeSet::from([TILE]));
    let canvas = CanvasModel::new(&scene, &selected).data(&views);
    let mut state = focused();
    let hint = |state: &mut CanvasInput, key| {
        let moment = Moment {
            pointer: None,
            bounds: Rect::new(Point::ORIGIN, Size::new(800.0, 600.0)),
            now: Instant::now(),
        };
        state
            .handle(&canvas, &key_event(key, Modifiers::NONE, false), moment)
            .events
            .into_iter()
            .find_map(|event| match event {
                CanvasEvent::GridHint(hint) => Some(hint),
                _ => None,
            })
    };
    assert_eq!(hint(&mut state, Key::Enter), Some(Some(GATE_KEYS_HINT)));
    assert_eq!(hint(&mut state, Key::Down), Some(Some(VALUE_KEYS_HINT)));
    assert_eq!(hint(&mut state, Key::Space), Some(Some(GRAB_HINT)));
    assert_eq!(hint(&mut state, Key::Enter), Some(Some(VALUE_KEYS_HINT)));
    assert_eq!(hint(&mut state, Key::Down), Some(Some(BOTH_KEYS_HINT)));
    assert_eq!(
        hint(&mut state, Key::Down),
        Some(Some(super::super::grid_input::CHORD_HINT))
    );
    assert_eq!(hint(&mut state, Key::Escape), Some(None));
}

/// The focus's hover text is the focused cell's, with its lane's whole
/// name.
#[test]
fn the_focused_cell_has_the_focus_s_hover_text() {
    let (scene, views, selected) = (scene(), views(FULL), BTreeSet::from([TILE]));
    let canvas = CanvasModel::new(&scene, &selected).data(&views);
    let mut state = focused();
    press(&canvas, &mut state, Key::Enter, Modifiers::NONE);
    press(&canvas, &mut state, Key::Down, Modifiers::NONE);
    press(&canvas, &mut state, Key::Right, Modifiers::NONE);
    state.focus_first = true;
    assert_eq!(
        canvas.hover_target(&state),
        Some(HoverTarget::Cell(TILE, GRID_WIDGET, VALUE, 1))
    );
}

/// In learn mode the keys act as usual and arm nothing.
#[test]
fn in_learn_mode_the_keys_act_and_arm_nothing() {
    let (scene, views, selected) = (scene(), views(FULL), BTreeSet::from([TILE]));
    let learn = LearnView::default();
    let canvas = CanvasModel::new(&scene, &selected).data(&views).learn(Some(&learn));
    let mut state = focused();
    press(&canvas, &mut state, Key::Enter, Modifiers::NONE);
    let out = press(&canvas, &mut state, Key::Space, Modifiers::NONE);
    assert!(
        !out.events
            .iter()
            .any(|event| matches!(event, CanvasEvent::Learn { .. }))
    );
    assert_eq!(edits(&out).len(), 1);
}

/// The focused cell's ring, at 100% and at the Reduced step's 68%,
/// focused and grabbed: its outer edge is the cell's bound, so tile shows
/// outside it for at least one screen pixel before the neighbour's frame;
/// a tile band one screen pixel wide lies just inside it, so the light ring
/// touches only tile; and the cell's inside keeps the room the plan gives
/// (25 and 22 px of 30 at 100%, 15.4 and 12.4 px of 20.4 at 68%).
#[test]
fn the_cell_ring_touches_only_tile() {
    let (scene, views, selected) = (scene(), views(FULL), BTreeSet::from([TILE]));
    let canvas = CanvasModel::new(&scene, &selected).data(&views);
    let style = canvas.style;
    let (view, origin, _) = canvas.grid_parts(TILE, GRID_WIDGET).unwrap();
    let inset = style.canvas.controls.cell_inset;
    for (zoom, focused, grabbed) in [(1.0_f32, 31.0, 28.0), (0.68, 19.48, 16.48)] {
        let px = 1.0 / zoom;
        for (grab, left) in [(false, focused), (true, grabbed)] {
            let cell = GridFocus {
                lane: VALUE,
                step: 1,
                grab,
            };
            let marks = canvas.cell_focus(TILE, GRID_WIDGET, cell, px).unwrap();
            let (band, ring) = (&marks.shapes[0], &marks.shapes[1]);
            let bound = view.cell_rect(origin, VALUE, 1);
            let width = style.canvas.part_focus_ring_width * px * if grab { 2.0 } else { 1.0 };
            assert_eq!(ring.rect(), [bound.x, bound.y, bound.width, bound.height]);
            assert!((ring.border_width() - width).abs() < 1e-5);
            assert_eq!(
                ring.border(),
                Shape::new(
                    bound,
                    0.0,
                    style.canvas.part_focus_ring,
                    style.canvas.part_focus_ring,
                    0.0
                )
                .border()
            );
            let inner = bound.expand(-width);
            assert_eq!(
                band.rect(),
                [inner.x, inner.y, inner.width, inner.height],
                "{zoom} {grab}"
            );
            assert!((band.border_width() - px).abs() < 1e-5);
            assert_eq!(
                band.border(),
                Shape::new(bound, 0.0, style.surfaces.tile, style.surfaces.tile, 0.0).border()
            );
            // The neighbour's frame starts `inset` past the bound.
            let neighbour = view.cell_rect(origin, VALUE, 2).expand(-inset);
            assert!((neighbour.x - (bound.x + bound.width)) * zoom >= 1.0, "{zoom}");
            let room = (bound.width - 2.0 * (width + px)) * zoom;
            assert!((room - left).abs() < 0.01, "{zoom} {grab}: {room}");
        }
    }
}

/// A grid focused from the keyboard has the focus ring round it, and
/// Enter adds the cell's ring inside.
#[test]
fn the_cell_ring_shows_inside_only() {
    let (scene, views, selected) = (scene(), views(FULL), BTreeSet::from([TILE]));
    let canvas = CanvasModel::new(&scene, &selected).data(&views);
    let mut state = focused();
    let ring = canvas.style.canvas.part_focus_ring;
    let count = |state: &CanvasInput| {
        let target = Shape::new(Rect::default(), 0.0, ring, ring, 0.0).border();
        canvas
            .overlay(state, &LinesCache::default())
            .shapes
            .iter()
            .filter(|shape| shape.border() == target)
            .count()
    };
    let widget_rings = |state: &CanvasInput| {
        let focus = canvas.style.roles.focus;
        let target = Shape::new(Rect::default(), 0.0, focus, focus, 0.0).border();
        canvas
            .overlay(state, &LinesCache::default())
            .shapes
            .iter()
            .filter(|shape| shape.border() == target)
            .count()
    };
    let outside = count(&state);
    let mut unfocused = focused();
    unfocused.focus.clear();
    assert_eq!(
        widget_rings(&state),
        widget_rings(&unfocused) + 1,
        "the ring round the grid"
    );
    press(&canvas, &mut state, Key::Enter, Modifiers::NONE);
    assert_eq!(count(&state), outside + 1);
}

/// At the Reduced step's 68%, a grabbed cell still draws its ring, twice
/// as wide as a focused cell's, so the grab shows at every zoom a tile
/// draws its widgets at (panel-widgets.md, Step grid, Focus).
#[test]
fn the_grab_ring_shows_at_the_reduced_step() {
    let (scene, views, selected) = (scene(), views(FULL), BTreeSet::from([TILE]));
    let canvas = CanvasModel::new(&scene, &selected).data(&views);
    let mut state = focused();
    let zoom = 0.68;
    state.camera.zoom = zoom;
    press(&canvas, &mut state, Key::Enter, Modifiers::NONE);
    while on(&state).is_some_and(|(lane, _, _)| lane != VALUE) {
        press(&canvas, &mut state, Key::Down, Modifiers::NONE);
    }
    press(&canvas, &mut state, Key::Enter, Modifiers::NONE);
    assert_eq!(on(&state).map(|(lane, _, grab)| (lane, grab)), Some((VALUE, true)));
    let ring = canvas.style.canvas.part_focus_ring;
    let target = Shape::new(Rect::default(), 0.0, ring, ring, 0.0).border();
    let width = canvas.style.canvas.part_focus_ring_width * 2.0 / zoom;
    let overlay = canvas.overlay(&state, &LinesCache::default());
    let grabbed = overlay
        .shapes
        .iter()
        .filter(|shape| shape.border() == target)
        .filter(|shape| (shape.border_width() - width).abs() < 1e-4)
        .count();
    assert_eq!(grabbed, 1, "the grabbed cell's ring is drawn");
}

/// Enter goes back to the cell the keyboard left on this grid only: a
/// cell left on another grid gives the first cell.
#[test]
fn enter_comes_back_only_to_this_grid_s_cell() {
    let (scene, views, selected) = (scene(), views(FULL), BTreeSet::from([TILE]));
    let mut current = crate::CurrentCells::default();
    current.set(TILE, GRID_WIDGET + 1, BOTH, 2);
    let mut state = focused();
    press(
        &CanvasModel::new(&scene, &selected).data(&views).current_cells(&current),
        &mut state,
        Key::Enter,
        Modifiers::NONE,
    );
    assert_eq!(on(&state), Some((GATE, 0, false)));
    // The app's current cell on this grid is where Enter goes.
    current.set(TILE, GRID_WIDGET, BOTH, 2);
    let canvas = CanvasModel::new(&scene, &selected).data(&views).current_cells(&current);
    let mut state = focused();
    press(&canvas, &mut state, Key::Enter, Modifiers::NONE);
    assert_eq!(on(&state), Some((BOTH, 2, false)));
}

/// Alt goes on to the tile: inside, Alt with an arrow moves no cell.
#[test]
fn alt_goes_on_to_the_tile() {
    let (scene, views, selected) = (scene(), views(FULL), BTreeSet::from([TILE]));
    let canvas = CanvasModel::new(&scene, &selected).data(&views);
    let mut state = focused();
    press(&canvas, &mut state, Key::Enter, Modifiers::NONE);
    press(&canvas, &mut state, Key::Right, Modifiers::ALT);
    assert_eq!(on(&state), Some((GATE, 0, false)));
}

/// A pointer press on the tile ends the keyboard's inside: the press takes
/// the focus (panel-widgets.md, rule 4).
#[test]
fn a_press_ends_the_inside() {
    let (scene, views, selected) = (scene(), views(FULL), BTreeSet::from([TILE]));
    let canvas = CanvasModel::new(&scene, &selected).data(&views);
    let mut state = focused();
    press(&canvas, &mut state, Key::Enter, Modifiers::NONE);
    let bounds = Rect::new(Point::ORIGIN, Size::new(800.0, 600.0));
    let header = Point::new(20.0, 5.0);
    for event in [
        PointerEvent::Moved,
        PointerEvent::Pressed(PointerButton::Left),
        PointerEvent::Released(PointerButton::Left),
    ] {
        let mut out = Reaction::default();
        canvas.handle(
            &mut state,
            Some(&Event::Pointer(event)),
            Some(header),
            bounds,
            Instant::now(),
            &mut out,
        );
    }
    assert_eq!(on(&state), None);
}

/// The ring round a focused grid stands wholly outside it, its inner edge
/// the focus gap away, at 100% and at 68%, so it never crosses a lane name
/// or a cell.
#[test]
fn the_grid_s_ring_stands_outside_it() {
    let (scene, views, selected) = (scene(), views(FULL), BTreeSet::from([TILE]));
    let canvas = CanvasModel::new(&scene, &selected).data(&views);
    let style = canvas.style;
    let rect = scene.module(TILE).unwrap().widget_bounds(GRID_WIDGET).unwrap();
    for zoom in [1.0_f32, 0.68] {
        let mut state = focused();
        state.camera.zoom = zoom;
        let focus = style.roles.focus;
        let target = Shape::new(Rect::default(), 0.0, focus, focus, 0.0).border();
        let overlay = canvas.overlay(&state, &LinesCache::default());
        let ring = overlay
            .shapes
            .iter()
            .find(|shape| shape.border() == target)
            .expect("the ring");
        let [x, y, width, _] = ring.rect();
        let inner_left = x + ring.border_width();
        let gap = (rect.x - inner_left) * zoom;
        assert!((gap - style.chrome.focus.gap).abs() < 1e-3, "{zoom}: {gap}");
        assert!(y < rect.y && x + width > rect.x + rect.width);
    }
}

/// Sends one redraw to a model, and what the canvas answered.
fn redraw(canvas: &CanvasModel<'_>, state: &mut CanvasInput) -> Reaction {
    let bounds = Rect::new(Point::ORIGIN, Size::new(800.0, 600.0));
    let mut out = Reaction::default();
    canvas.handle(state, Some(&Event::Redraw), None, bounds, Instant::now(), &mut out);
    out
}

/// The cell menu's "Set value…" on cell `(lane, step)`, as the app asks
/// for it: a focus request on the grid with the cell and the field. The
/// first request only notes its key, so a second one acts.
fn set_value(scene: &Scene, views: &DataViews, state: &mut CanvasInput, (lane, step): (usize, usize)) {
    let selected = BTreeSet::from([TILE]);
    for key in [1, 2] {
        let canvas = CanvasModel::new(scene, &selected)
            .data(views)
            .focus_request(key, Some((TILE, GRID_WIDGET)))
            .focus_cell(Some((lane, step)))
            .focus_typing(true);
        let _ = redraw(&canvas, state);
    }
}

/// Types `text` into the canvas, a key press per character.
fn type_text(canvas: &CanvasModel<'_>, state: &mut CanvasInput, text: &str) {
    let bounds = Rect::new(Point::ORIGIN, Size::new(800.0, 600.0));
    for c in text.chars() {
        let typed = c.to_string();
        let event = Event::Key(KeyEvent::Pressed {
            key: Key::Character(c),
            modifiers: Modifiers::NONE,
            text: Some(typed.as_str().into()),
            repeat: false,
            code: kudelma_ui_core::Code::Other,
        });
        let mut out = Reaction::default();
        canvas.handle(state, Some(&event), None, bounds, Instant::now(), &mut out);
    }
}

/// What a test reads of the open field: its text, its anchor and caret,
/// and its cell.
type Field = (String, usize, usize, Option<(usize, usize)>);

/// The open field's text, selection, and cell.
fn field(state: &CanvasInput) -> Option<Field> {
    state
        .focus
        .typed()
        .map(|field| (field.draft.text.clone(), field.anchor, field.caret, field.cell))
}

/// "Set value…" on a value or both cell opens the typed field over the
/// cell, holding its value with two decimals, selected, with the keys
/// inside the grid on it. A gate cell, a chord cell, and a step the lane
/// does not draw get the keys on the cell and no field.
#[test]
fn set_value_opens_a_field_on_a_value_or_both_cell() {
    let (scene, views, selected) = (scene(), views(FULL), BTreeSet::from([TILE]));
    let canvas = CanvasModel::new(&scene, &selected).data(&views);
    let bounds = Rect::new(Point::ORIGIN, Size::new(800.0, 600.0));
    let mut state = CanvasInput::default();
    set_value(&scene, &views, &mut state, (VALUE, 2));
    assert_eq!(field(&state), Some(("0.50".into(), 0, 4, Some((VALUE, 2)))));
    let (view, origin, _) = canvas.grid_parts(TILE, GRID_WIDGET).unwrap();
    let cell = view.cell_rect(origin, VALUE, 2);
    let shown = canvas.typed_field_bounds(&state, bounds).expect("the field is placed");
    let centre = state.camera.to_screen(cell.center());
    assert!(
        (shown.center().x - centre.x).abs() < 1e-3 && (shown.center().y - centre.y).abs() < 1e-3,
        "the field is centred on its cell: {shown:?} {cell:?}"
    );

    let mut state = CanvasInput::default();
    set_value(&scene, &views, &mut state, (BOTH, 1));
    assert_eq!(field(&state), Some(("0.25".into(), 0, 4, Some((BOTH, 1)))));

    for (lane, step) in [(GATE, 1), (CHORD, 0)] {
        let mut state = CanvasInput::default();
        set_value(&scene, &views, &mut state, (lane, step));
        assert_eq!(field(&state), None, "lane {lane}");
        assert_eq!(on(&state), Some((lane, step, false)), "lane {lane}");
    }
    let short = self::views([4, 2, 4, 4]);
    let mut state = CanvasInput::default();
    set_value(&scene, &short, &mut state, (VALUE, 3));
    assert_eq!(field(&state), None, "a step the lane does not draw has no field");
}

/// Enter on a cell's field sets the typed number, with a comma read as a
/// decimal point, rounded to 1% and kept from 0 to 1, as one step: the edit
/// group ends first. The field closes and the keys stay inside on the cell.
/// Text that is not a number keeps the field open with its reason, and
/// Enter on the text it opened with changes nothing.
#[test]
fn enter_on_a_cell_s_field_sets_its_value_as_one_step() {
    let (scene, views, selected) = (scene(), views(FULL), BTreeSet::from([TILE]));
    let canvas = CanvasModel::new(&scene, &selected).data(&views);
    for (typed, value) in [("0,333", 0.33), ("-1", 0.0), ("2", 1.0), (" .5 ", 0.5)] {
        let mut state = CanvasInput::default();
        set_value(&scene, &views, &mut state, (VALUE, 2));
        type_text(&canvas, &mut state, typed);
        let out = press(&canvas, &mut state, Key::Enter, Modifiers::NONE);
        assert_eq!(
            edits(&out),
            [GridEdit::Value {
                lane: VALUE,
                step: 2,
                value
            }],
            "{typed}"
        );
        let group = out.events.iter().position(|e| *e == CanvasEvent::EditGroupEnd);
        let edit = out
            .events
            .iter()
            .position(|e| matches!(e, CanvasEvent::GridEdit { .. }));
        assert!(group < edit && group.is_some(), "the group ends first: {typed}");
        assert_eq!(field(&state), None, "{typed}");
        assert_eq!(on(&state), Some((VALUE, 2, false)), "{typed}");
    }

    for bad in ["abc", "nan", "inf"] {
        let mut state = CanvasInput::default();
        set_value(&scene, &views, &mut state, (VALUE, 2));
        type_text(&canvas, &mut state, bad);
        let out = press(&canvas, &mut state, Key::Enter, Modifiers::NONE);
        assert!(edits(&out).is_empty(), "{bad}");
        assert_eq!(
            state.focus.typed().unwrap().draft.error(),
            Some(super::super::typed_field::CELL_NOT_A_NUMBER),
            "{bad}"
        );
    }

    let mut state = CanvasInput::default();
    set_value(&scene, &views, &mut state, (VALUE, 2));
    let out = press(&canvas, &mut state, Key::Enter, Modifiers::NONE);
    assert!(edits(&out).is_empty(), "the text it opened with changes nothing");
    assert_eq!((field(&state), on(&state)), (None, Some((VALUE, 2, false))));
}

/// In the Repeat view, Set value… opens on a gate cell too, holding its
/// repeat as a whole number. Enter sets the typed number rounded to a
/// whole stop and kept from 1 to 4, made in the Repeat view, and other
/// text gets the repeat's reason.
#[test]
fn set_value_types_a_repeat_as_a_whole_number() {
    let mut views = views(FULL);
    let mut data = views.grid(TILE, GRID_WIDGET).unwrap().clone();
    data.shows = crate::GridAttribute::Repeat;
    data.lanes[GATE][1].repeat = 2;
    views.set(TILE, GRID_WIDGET, data);
    let (scene, selected) = (scene(), BTreeSet::from([TILE]));
    let canvas = CanvasModel::new(&scene, &selected).data(&views);
    let mut state = CanvasInput::default();
    set_value(&scene, &views, &mut state, (GATE, 1));
    assert_eq!(field(&state), Some(("2".into(), 0, 1, Some((GATE, 1)))));

    for (typed, repeat) in [("2,6", 3), ("9", 4), ("0", 1)] {
        let mut state = CanvasInput::default();
        set_value(&scene, &views, &mut state, (GATE, 1));
        type_text(&canvas, &mut state, typed);
        let out = press(&canvas, &mut state, Key::Enter, Modifiers::NONE);
        assert_eq!(
            edits(&out),
            [GridEdit::Value {
                lane: GATE,
                step: 1,
                value: crate::repeat_value(repeat)
            }],
            "{typed}"
        );
        assert!(
            out.events.iter().any(|event| matches!(
                event,
                CanvasEvent::GridEdit {
                    shows: crate::GridAttribute::Repeat,
                    ..
                }
            )),
            "{typed}"
        );
    }

    let mut state = CanvasInput::default();
    set_value(&scene, &views, &mut state, (GATE, 1));
    type_text(&canvas, &mut state, "two");
    let out = press(&canvas, &mut state, Key::Enter, Modifiers::NONE);
    assert!(edits(&out).is_empty());
    assert_eq!(
        state.focus.typed().unwrap().draft.error(),
        Some(super::super::typed_field::REPEAT_NOT_A_NUMBER)
    );
}

/// Escape closes a cell's field with no change, onto its cell, and a second
/// Escape leaves the inside. Tab closes it and leaves the grid as Tab does.
#[test]
fn escape_and_tab_close_a_cell_s_field() {
    let (scene, views, selected) = (scene(), views(FULL), BTreeSet::from([TILE]));
    let canvas = CanvasModel::new(&scene, &selected).data(&views);
    let mut state = CanvasInput::default();
    set_value(&scene, &views, &mut state, (BOTH, 3));
    type_text(&canvas, &mut state, "0.9");
    let out = press(&canvas, &mut state, Key::Escape, Modifiers::NONE);
    assert!(edits(&out).is_empty());
    assert_eq!((field(&state), on(&state)), (None, Some((BOTH, 3, false))));
    let _ = press(&canvas, &mut state, Key::Escape, Modifiers::NONE);
    assert_eq!(on(&state), None);
    assert_eq!(state.focus.control(), Some((TILE, GRID_WIDGET)));

    let mut state = CanvasInput::default();
    set_value(&scene, &views, &mut state, (BOTH, 3));
    let _ = press(&canvas, &mut state, Key::Tab, Modifiers::NONE);
    assert_eq!((field(&state), on(&state)), (None, None));
}

/// `canvas` with the focus request [`set_value`] made last.
fn made(canvas: CanvasModel<'_>) -> CanvasModel<'_> {
    canvas.focus_request(2, Some((TILE, GRID_WIDGET)))
}

/// A cell's field stays open in learn mode, as the grid's keys work there.
/// A lane made shorter under it closes it onto the lane's last drawn cell,
/// and a tile no longer selected closes it and the inside. Each model keeps
/// the request [`set_value`] made, so it asks for nothing new.
#[test]
fn a_cell_s_field_stays_in_learn_mode_and_closes_when_its_cell_goes() {
    let (scene, views, selected) = (scene(), views(FULL), BTreeSet::from([TILE]));
    let learn = LearnView::default();
    let mut state = CanvasInput::default();
    set_value(&scene, &views, &mut state, (VALUE, 3));
    let canvas = made(CanvasModel::new(&scene, &selected).data(&views).learn(Some(&learn)));
    let _ = redraw(&canvas, &mut state);
    assert_eq!(
        field(&state).map(|field| field.3),
        Some(Some((VALUE, 3))),
        "open in learn mode"
    );

    let short = self::views([4, 2, 4, 4]);
    let canvas = made(CanvasModel::new(&scene, &selected).data(&short));
    let _ = redraw(&canvas, &mut state);
    assert_eq!((field(&state), on(&state)), (None, Some((VALUE, 1, false))));

    let mut state = CanvasInput::default();
    set_value(&scene, &views, &mut state, (VALUE, 3));
    let none = BTreeSet::new();
    let canvas = made(CanvasModel::new(&scene, &none).data(&views));
    let _ = redraw(&canvas, &mut state);
    assert_eq!((field(&state), on(&state)), (None, None));

    // A grid hidden by a mode closes the field and the inside.
    let mut state = CanvasInput::default();
    set_value(&scene, &views, &mut state, (VALUE, 3));
    let hidden = scene_hiding(true);
    let canvas = made(CanvasModel::new(&hidden, &selected).data(&views));
    let _ = redraw(&canvas, &mut state);
    assert_eq!((field(&state), on(&state)), (None, None));
}

/// A focused cell that is also the playing cell shows both: the focus ring
/// starts where the playing outline and its band end, so neither covers the
/// other, and the two differ in colour and width.
#[test]
fn a_focused_cell_that_plays_keeps_its_focus_ring() {
    let (scene, views, selected) = (scene(), views(FULL), BTreeSet::from([TILE]));
    let mut values = PanelValues::default();
    values.set_grid_playing(
        TILE,
        GRID_WIDGET,
        Some(crate::GridPlaying {
            steps: vec![Some(0); 4],
            column: false,
        }),
    );
    let canvas = CanvasModel::new(&scene, &selected).data(&views).values(&values);
    let mut state = focused();
    press(&canvas, &mut state, Key::Enter, Modifiers::NONE);
    assert_eq!(on(&state), Some((GATE, 0, false)));
    let style = canvas.style;
    let colour = |c| Shape::new(Rect::default(), 0.0, c, c, 0.0).border();
    let overlay = canvas.overlay(&state, &LinesCache::default());
    let (view, origin, _) = canvas.grid_parts(TILE, GRID_WIDGET).unwrap();
    let cell = view.cell_rect(origin, GATE, 0);
    let on_rect = |shape: &Shape, r: Rect| shape.rect() == [r.x, r.y, r.width, r.height];
    let inside = cell.expand(-(style.canvas.controls.playing_width + style.canvas.controls.edge));
    let playing = overlay
        .shapes
        .iter()
        .position(|s| on_rect(s, cell) && s.border() == colour(style.roles.light_on))
        .expect("the playing outline");
    let focus = overlay
        .shapes
        .iter()
        .position(|s| on_rect(s, inside) && s.border() == colour(style.canvas.part_focus_ring))
        .expect("the focus ring");
    assert!(
        overlay.shapes[playing].border_width() > overlay.shapes[focus].border_width(),
        "a wider stroke than the focus ring's"
    );
}

/// The same key presses land on the same cell in rows and in rings, lanes
/// of different lengths included: a layout changes where the cells are
/// drawn, not how the keys move between them (panel-widgets.md, Step grid,
/// Layouts).
#[test]
fn rows_and_rings_give_the_same_cell_for_the_same_keys() {
    let selected = BTreeSet::from([TILE]);
    let views = views([4, 2, 4, 3]);
    let walk = |layout| {
        let scene = scene_laid(false, layout);
        let canvas = CanvasModel::new(&scene, &selected).data(&views);
        let mut state = focused();
        press(&canvas, &mut state, Key::Enter, Modifiers::NONE);
        let mut cells = vec![on(&state)];
        for key in [
            Key::Right,
            Key::Right,
            Key::Right,
            Key::Right,
            Key::Down,
            Key::Down,
            Key::Left,
            Key::Down,
            Key::Up,
            Key::Home,
            Key::End,
            Key::PageDown,
            Key::PageUp,
            Key::Left,
        ] {
            press(&canvas, &mut state, key, Modifiers::NONE);
            cells.push(on(&state));
        }
        cells
    };
    let rows = walk(crate::GridLayout::Rows);
    assert_eq!(rows, walk(crate::GridLayout::Ring));
    assert_eq!(rows[4], Some((GATE, 3, false)), "Right stops at the lane's end");
    assert_eq!(
        rows[5],
        Some((VALUE, 1, false)),
        "Down lands on a shorter lane's last cell"
    );
}

/// A cell both focused and playing shows both marks, on rows and on a ring:
/// the playing step's outline and band at the cell's edge, then the focus
/// ring and its band, none over another. An empty cell's frame is drawn
/// again inside them, and a cell that holds something has none.
#[test]
fn focus_nests_inside_the_playing_mark() {
    let (views, selected) = (views(FULL), BTreeSet::from([TILE]));
    let (px, grab) = (1.0, false);
    for layout in [crate::GridLayout::Rows, crate::GridLayout::Ring] {
        let scene = scene_laid(false, layout);
        let mut values = PanelValues::default();
        values.set_grid_playing(
            TILE,
            GRID_WIDGET,
            Some(crate::GridPlaying {
                steps: vec![Some(1), None, None, None],
                column: false,
            }),
        );
        let still = CanvasModel::new(&scene, &selected).data(&views);
        let plays = CanvasModel::new(&scene, &selected).data(&views).values(&values);
        let style = plays.style;
        let controls = &style.canvas.controls;
        let mark = controls.playing_width + controls.edge;
        let focus = |canvas: &CanvasModel<'_>, step| {
            let cell = GridFocus { lane: GATE, step, grab };
            canvas.cell_focus(TILE, GRID_WIDGET, cell, px).unwrap()
        };
        let (view, place, _) = plays.grid_parts(TILE, GRID_WIDGET).unwrap();
        if layout == crate::GridLayout::Rows {
            let bound = view.cell_rect(place, GATE, 1);
            let inside = bound.expand(-mark);
            assert_eq!(
                focus(&still, 1).shapes[1].rect(),
                [bound.x, bound.y, bound.width, bound.height]
            );
            assert_eq!(
                focus(&plays, 1).shapes[1].rect(),
                [inside.x, inside.y, inside.width, inside.height]
            );
            assert_eq!(focus(&plays, 1).shapes.len(), 3, "an off gate's frame again");
            assert_eq!(focus(&plays, 0).shapes.len(), 2, "an on gate has its fill");
        } else {
            let cell = view.sector(place.origin, GATE, 1, controls.cell_inset);
            let width = style.canvas.part_focus_ring_width;
            let colour = style.canvas.part_focus_ring;
            let bytes = |arcs: &[crate::gpu::Arc]| bytemuck::cast_slice::<_, u8>(arcs).to_vec();
            assert_eq!(bytes(&focus(&still, 1).arcs[4..8]), bytes(&cell.frame(width, colour)));
            assert_eq!(
                bytes(&focus(&plays, 1).arcs[4..8]),
                bytes(&cell.trim(mark).frame(width, colour))
            );
            assert_eq!(focus(&plays, 1).arcs.len(), 12, "an off gate's frame again");
            assert_eq!(focus(&plays, 0).arcs.len(), 8, "an on gate has its fill");
        }
    }
}
