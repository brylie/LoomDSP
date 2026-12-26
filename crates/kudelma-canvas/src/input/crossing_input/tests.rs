//! Tests for a crossing grid's pointer input (panel-widgets.md, Crossing
//! grid, Pointer).

use super::*;
use crate::camera::Camera;
use crate::input::curve_input::tests::{drag, press, release};
use crate::scene::{HoverText, ModuleView, PanelView, WidgetView};
use crate::{CrossingCell, CrossingsValue, CrossingsView};
use std::collections::BTreeSet;
use std::time::Duration;

/// The tile's ID.
pub(in crate::input) const TILE: u32 = 1;
/// The grid's widget index.
pub(in crate::input) const GRID_WIDGET: usize = 0;

/// The grid: one row of two cells.
fn view() -> CrossingsView {
    CrossingsView {
        size: (6, 4),
        rows: vec!["In".into()],
        columns: vec!["Low".into(), "High".into()],
        names: vec!["In to low".into(), "In to high".into()],
        on_surface: false,
    }
}

/// A tile holding the grid alone.
pub(in crate::input) fn scene() -> Scene {
    let widget = WidgetView {
        kind: WidgetViewKind::Crossings(Box::new(view())),
        x: 0,
        y: 0,
        label: String::new(),
        hover: HoverText::default(),
        hidden: false,
        exposed: false,
        inert: false,
        unused: None,
        given_size: None,
        takes_modulation: true,
        level: false,
        joined: None,
    };
    let tile = ModuleView {
        size: None,
        unknown: false,
        voices: 1,
        id: TILE,
        title: "Matrix".into(),
        hover: HoverText::default(),
        choice_icon: None,
        icon: None,
        position: Point::ORIGIN,
        inputs: vec![],
        outputs: vec![],
        panel: PanelView {
            width: 6,
            height: 4,
            widgets: vec![widget],
            ..PanelView::default()
        },
    };
    Scene::new(vec![tile], Vec::new())
}

/// The first cell at 0 dB and half way up, the second silent and muted.
pub(in crate::input) fn values() -> PanelValues {
    let cell = |position, value, muted| CrossingCell {
        position,
        number: "0".into(),
        text: "0.0 dB".into(),
        value,
        muted,
        silent: value == 0.0,
        ..CrossingCell::default()
    };
    let mut values = PanelValues::default();
    let crossings = CrossingsValue {
        cells: vec![cell(0.5, 1.0, false), cell(0.0, 0.0, true)],
        ..CrossingsValue::default()
    };
    let value = crate::WidgetValue {
        crossings: Some(crossings),
        ..crate::WidgetValue::default()
    };
    values.set(TILE, GRID_WIDGET, value);
    values
}

/// A state at zoom 1, so a screen point is the world point.
pub(in crate::input) fn state() -> CanvasInput {
    CanvasInput {
        camera: Camera {
            origin: Point::ORIGIN,
            zoom: 1.0,
        },
        ..CanvasInput::default()
    }
}

/// The centre of cell `cell`, on screen.
pub(in crate::input) fn centre(canvas: &CanvasModel<'_>, cell: usize) -> Point {
    let (view, rect) = canvas.crossings_of(TILE, GRID_WIDGET).expect("the grid");
    crate::crossings::cell_rect(rect, view, cell, 0, canvas.style).center()
}

/// Only the edits the grid sends, in order.
pub(in crate::input) fn edits(events: Vec<CanvasEvent>) -> Vec<CanvasEvent> {
    events
        .into_iter()
        .filter(|event| {
            matches!(
                event,
                CanvasEvent::SetControl { .. } | CanvasEvent::SetValue { .. } | CanvasEvent::ResetControl { .. }
            )
        })
        .collect()
}

/// A click flips the mute at the release, of the cell it pressed, and
/// shows the cell pressed until then.
#[test]
fn a_click_flips_the_mute_at_the_release() {
    let (scene, values, selected) = (scene(), values(), BTreeSet::new());
    let canvas = CanvasModel::new(&scene, &selected).values(&values);
    let mut state = state();
    let now = Instant::now();
    let at = centre(&canvas, 0);
    assert!(
        edits(press(&canvas, &mut state, at, now)).is_empty(),
        "nothing at the press"
    );
    assert!(canvas.crossing_pressed_fill(&state).is_some(), "pressed");
    let events = edits(release(&canvas, &mut state, at, now));
    let mute = CanvasEvent::SetControl {
        module: TILE,
        widget: GRID_WIDGET,
        position: 1.0,
        part: ControlPart::Mute(0),
    };
    assert_eq!(events, [mute]);
    assert!(canvas.crossing_pressed_fill(&state).is_none(), "gone at the release");
    // The second cell is muted, so a click there lets it sound.
    let later = now + Duration::from_secs(1);
    let at = centre(&canvas, 1);
    press(&canvas, &mut state, at, later);
    let events = edits(release(&canvas, &mut state, at, later));
    assert!(matches!(
        events.as_slice(),
        [CanvasEvent::SetControl {
            position: 0.0,
            part: ControlPart::Mute(1),
            ..
        }]
    ));
}

/// A drag past the slop moves the level, 200 px over the whole mapping,
/// up to raise it, counted from the press, and flips no mute at the
/// release.
#[test]
fn a_drag_moves_the_level_and_mutes_nothing() {
    let (scene, values, selected) = (scene(), values(), BTreeSet::new());
    let canvas = CanvasModel::new(&scene, &selected).values(&values);
    let mut state = state();
    let now = Instant::now();
    let at = centre(&canvas, 0);
    press(&canvas, &mut state, at, now);
    assert!(
        edits(drag(&canvas, &mut state, at + Vector::new(0.0, -3.0), now)).is_empty(),
        "inside the slop"
    );
    let events = edits(drag(&canvas, &mut state, at + Vector::new(0.0, -23.0), now));
    let [
        CanvasEvent::SetControl {
            position,
            part: ControlPart::Level(0),
            ..
        },
    ] = events.as_slice()
    else {
        panic!("{events:?}");
    };
    assert!((position - (0.5 + 23.0 / 200.0)).abs() < 1e-5, "{position}");
    assert!(canvas.crossing_pressed_fill(&state).is_none(), "a drag shows no press");
    assert!(
        edits(release(&canvas, &mut state, at, now)).is_empty(),
        "no mute after a drag"
    );
}

/// Escape during a drag puts the exact level back and ends the gesture,
/// and Escape on a click flips nothing.
#[test]
fn escape_puts_a_drag_back() {
    let (scene, values, selected) = (scene(), values(), BTreeSet::new());
    let canvas = CanvasModel::new(&scene, &selected).values(&values);
    let mut state = state();
    let now = Instant::now();
    let at = centre(&canvas, 0);
    press(&canvas, &mut state, at, now);
    drag(&canvas, &mut state, at + Vector::new(0.0, -40.0), now);
    let mut out = Reaction::default();
    let escape = Event::Key(KeyEvent::Pressed {
        key: Key::Escape,
        code: kudelma_ui_core::Code::Other,
        modifiers: Modifiers::default(),
        repeat: false,
        text: None,
    });
    let bounds = Rect::new(Point::ORIGIN, Size::new(800.0, 600.0));
    canvas.handle(&mut state, Some(&escape), Some(at), bounds, now, &mut out);
    let back = CanvasEvent::SetValue {
        module: TILE,
        widget: GRID_WIDGET,
        value: 1.0,
        part: ControlPart::Level(0),
    };
    assert_eq!(edits(out.events.clone()), [back]);
    assert!(out.events.contains(&CanvasEvent::GestureEnd));
    assert!(matches!(state.interaction, Interaction::Idle));
    assert!(
        edits(release(&canvas, &mut state, at, now)).is_empty(),
        "the release flips nothing"
    );
}

/// A double-click on a cell resets it; on two cells it is two clicks.
#[test]
fn a_double_click_resets_the_cell() {
    let (scene, values, selected) = (scene(), values(), BTreeSet::new());
    let canvas = CanvasModel::new(&scene, &selected).values(&values);
    let mut state = state();
    let now = Instant::now();
    let at = centre(&canvas, 0);
    press(&canvas, &mut state, at, now);
    release(&canvas, &mut state, at, now);
    let soon = now + Duration::from_millis(100);
    let events = edits(press(&canvas, &mut state, at, soon));
    let reset = CanvasEvent::ResetControl {
        module: TILE,
        widget: GRID_WIDGET,
        part: ControlPart::Level(0),
    };
    assert_eq!(events, [reset]);
    // A first click on one cell and a second on the other: no reset.
    let later = soon + Duration::from_secs(1);
    press(&canvas, &mut state, at, later);
    release(&canvas, &mut state, at, later);
    let other = centre(&canvas, 1);
    let events = edits(press(&canvas, &mut state, other, later + Duration::from_millis(100)));
    assert!(events.is_empty(), "{events:?}");
}

/// A cable or assignment dropped on a cell lands on that cell's level
/// (panel-widgets.md, Crossing grid).
#[test]
fn a_drop_lands_on_the_cell_s_level() {
    let (scene, values, selected) = (scene(), values(), BTreeSet::new());
    let canvas = CanvasModel::new(&scene, &selected).values(&values);
    let state = state();
    for cell in 0..2 {
        let world = state.camera.to_world(centre(&canvas, cell));
        let part = canvas.drop_part(TILE, GRID_WIDGET, world);
        assert_eq!(part, ControlPart::Level(u16::try_from(cell).unwrap()));
    }
}

/// A crossing's hover text never covers a heading: a cell of the last row
/// places it against the whole grid, above the column headings.
#[test]
fn the_last_row_s_hover_goes_above_the_grid() {
    let (scene, values, selected) = (scene(), values(), BTreeSet::new());
    let canvas = CanvasModel::new(&scene, &selected).values(&values);
    let state = state();
    let bounds = Rect::new(Point::ORIGIN, Size::new(800.0, 600.0));
    let target = crate::hover::HoverTarget::Cell(TILE, GRID_WIDGET, 0, 1);
    let (rect, below) = canvas.crossing_hover_place(&state, target, bounds).expect("a crossing");
    assert!(!below, "the grid's one row is its last");
    let (_, grid) = canvas.crossings_of(TILE, GRID_WIDGET).expect("the grid");
    assert_eq!(rect.size(), grid.size(), "the whole grid at zoom 1");
}

/// A modulation line to a crossing ends at its cell's left edge, by the
/// modulation bar, not at the grid's centre.
#[test]
fn a_modulation_line_ends_at_its_cell() {
    let scene = scene().with_modulations(vec![crate::scene::ModulationView {
        id: 1,
        from: (TILE, 0),
        to: TILE,
        widget: Some(GRID_WIDGET),
        cell: Some(1),
        enabled: true,
    }]);
    let style = &kudelma_style::DARK;
    let end = scene
        .modulation_end(&scene.modulations()[0], None, style)
        .expect("an end");
    let grid = scene
        .module(TILE)
        .and_then(|m| m.widget_bounds(GRID_WIDGET))
        .expect("the grid");
    let WidgetViewKind::Crossings(view) = &scene.module(TILE).expect("tile").panel.widgets[GRID_WIDGET].kind else {
        panic!("a crossing grid");
    };
    let cell = crate::crossings::cell_rect(grid, view, 1, 0, style);
    assert_eq!(end, Point::new(cell.x, cell.center_y()));
}

/// A press held while another patch opens ends as a drag cut off: it holds
/// no click for a double-click, and a move after it edits nothing in the
/// new patch, whose modules may have the same IDs.
#[test]
fn a_new_patch_ends_a_held_crossing_press() {
    let (scene, values, selected) = (scene(), values(), BTreeSet::new());
    let canvas = CanvasModel::new(&scene, &selected).values(&values);
    let now = Instant::now();
    let mut state = CanvasInput {
        framed_key: Some(0),
        level_key: Some(0),
        ..state()
    };
    let at = centre(&canvas, 0);
    press(&canvas, &mut state, at, now);
    let next = CanvasModel::new(&scene, &selected).values(&values).frame_key(1);
    let bounds = Rect::new(Point::ORIGIN, Size::new(800.0, 600.0));
    let mut out = Reaction::default();
    next.handle(&mut state, Some(&Event::Redraw), Some(at), bounds, now, &mut out);
    assert!(edits(out.events).is_empty());
    assert!(matches!(state.interaction, Interaction::Idle));
    assert_eq!(state.last_click, None, "no click held");
    let moved = drag(&next, &mut state, at + Vector::new(0.0, -100.0), now);
    assert!(edits(moved).is_empty());
}

/// Another button let go during a press does not end it: the left
/// button's own release still mutes.
#[test]
fn another_button_s_release_keeps_a_crossing_press() {
    let (scene, values, selected) = (scene(), values(), BTreeSet::new());
    let canvas = CanvasModel::new(&scene, &selected).values(&values);
    let mut state = state();
    let now = Instant::now();
    let at = centre(&canvas, 0);
    press(&canvas, &mut state, at, now);
    let bounds = Rect::new(Point::ORIGIN, Size::new(800.0, 600.0));
    let mut out = Reaction::default();
    let right = Event::Pointer(PointerEvent::Released(PointerButton::Right));
    canvas.handle(&mut state, Some(&right), Some(at), bounds, now, &mut out);
    assert!(edits(out.events).is_empty());
    assert!(matches!(state.interaction, Interaction::Crossing(_)), "still held");
    let events = edits(release(&canvas, &mut state, at, now));
    assert!(
        matches!(
            events.as_slice(),
            [CanvasEvent::SetControl {
                part: ControlPart::Mute(0),
                ..
            }]
        ),
        "{events:?}"
    );
}

/// A turned grid says "↻ 1" at the tile's top right, and draws each
/// number in the cell its rotation puts it in; at rotation 0 it says
/// nothing (panel-widgets.md, Crossing grid, Rotation).
#[test]
fn a_turned_grid_shows_its_mark_and_moves_its_numbers() {
    use kudelma_ui::paint::testing::{Painted, Recorder};
    let scene = scene();
    let selected = BTreeSet::new();
    let painted = |rotation: usize| {
        let mut values = values();
        let mut value = values.get(TILE, GRID_WIDGET).expect("the grid").clone();
        if let Some(crossings) = value.crossings.as_mut() {
            crossings.turn = crate::CrossingTurn {
                rotation,
                fading: rotation,
                mix: 1.0,
            };
        }
        values.set(TILE, GRID_WIDGET, value);
        let canvas = CanvasModel::new(&scene, &selected).values(&values);
        let mut recorder = Recorder::default();
        canvas.paint_tile_text_for_tests(
            &state(),
            &values,
            Rect::new(Point::ORIGIN, Size::new(800.0, 600.0)),
            &mut recorder,
        );
        recorder.painted
    };
    let text = |painted: &[Painted], name: &str| {
        painted.iter().find_map(|p| match p {
            Painted::Text { text, run } if text == name => Some(run.anchor),
            _ => None,
        })
    };
    let still = painted(0);
    assert!(text(&still, "\u{21BB} 1").is_none(), "no mark at rotation 0");
    let turned = painted(1);
    let mark = text(&turned, "\u{21BB} 1").expect("the mark");
    let tile = scene.module(TILE).expect("the tile").bounds();
    assert!(mark.x > tile.x + tile.width * 0.5, "at the top right");
    assert!(mark.y < tile.y + crate::scene::HEADER, "in the header");
    // The first crossing's number, "0", moves one column right.
    let (moved, home) = (
        text(&turned, "0").expect("a number"),
        text(&still, "0").expect("a number"),
    );
    assert!(moved.x > home.x, "its number moved right");
}

/// On a surface, which has no module header over the grid, a turned grid
/// says "↻ 1" in its own empty top left corner, against the row headings'
/// column and level with the column headings (panel-widgets.md, Crossing
/// grid, Exposed on a surface).
#[test]
fn a_turned_grid_on_a_surface_shows_its_mark_in_its_corner() {
    use kudelma_ui::paint::testing::{Painted, Recorder};
    let mut tile = scene().module(TILE).expect("the tile").clone();
    if let WidgetViewKind::Crossings(view) = &mut tile.panel.widgets[GRID_WIDGET].kind {
        view.on_surface = true;
    }
    let scene = Scene::new(vec![tile], Vec::new());
    let selected = BTreeSet::new();
    let mut values = values();
    let mut value = values.get(TILE, GRID_WIDGET).expect("the grid").clone();
    if let Some(crossings) = value.crossings.as_mut() {
        crossings.turn = crate::CrossingTurn {
            rotation: 1,
            fading: 1,
            mix: 1.0,
        };
    }
    values.set(TILE, GRID_WIDGET, value);
    let canvas = CanvasModel::new(&scene, &selected).values(&values);
    let mut recorder = Recorder::default();
    canvas.paint_tile_text_for_tests(
        &state(),
        &values,
        Rect::new(Point::ORIGIN, Size::new(800.0, 600.0)),
        &mut recorder,
    );
    let mark = (recorder.painted.iter())
        .find_map(|p| match p {
            Painted::Text { text, run } if text == "\u{21BB} 1" => Some(run.anchor),
            _ => None,
        })
        .expect("the mark");
    let grid = (scene.module(TILE).expect("the tile"))
        .widget_bounds(GRID_WIDGET)
        .expect("the grid's bounds");
    let corner = f32::from(crate::crossings::HEADING_COLUMNS) * crate::scene::GRID;
    assert!(
        mark.x > grid.x && mark.x <= grid.x + corner,
        "in the corner: {mark:?}, {grid:?}"
    );
    assert!(
        mark.y >= grid.y && mark.y < grid.y + crate::scene::GRID,
        "level with the column headings"
    );
}
