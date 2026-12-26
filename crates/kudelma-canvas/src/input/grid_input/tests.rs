//! Tests for a step grid's pointer input (panel-widgets.md, Step grid,
//! Pointer).

use super::*;
use crate::DataViews;
use crate::camera::Camera;
use crate::data_view::{GridCell, GridLaneView};
use crate::scene::{HoverText, ModuleView, PanelView, WidgetView};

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
        layout: Default::default(),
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
    let tile = ModuleView {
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
    Scene::new(vec![tile], Vec::new())
}

/// The grid's cells: 4 steps a lane, the first gate on, values at 0.5,
/// the both lane's first gate on at 0.25, and a chord on the first step.
fn views() -> DataViews {
    let cell = |on, value| GridCell::new(on, value);
    let mut views = DataViews::default();
    views.set(
        TILE,
        GRID_WIDGET,
        GridData {
            lanes: vec![
                vec![cell(true, 0.0), cell(false, 0.0), cell(false, 0.0), cell(false, 0.0)],
                vec![cell(false, 0.5); 4],
                vec![
                    cell(true, 0.25),
                    cell(false, 0.25),
                    cell(false, 0.25),
                    cell(false, 0.25),
                ],
                vec![cell(true, 0.0), cell(false, 0.0), cell(false, 0.0), cell(false, 0.0)],
            ],
            ..GridData::default()
        },
    );
    views
}

/// A state at zoom 1, so a screen point is the world point.
fn state() -> CanvasInput {
    CanvasInput {
        camera: Camera {
            origin: Point::ORIGIN,
            zoom: 1.0,
        },
        ..CanvasInput::default()
    }
}

/// The screen point at the centre of a cell, moved by `by`.
fn cell(canvas: &CanvasModel<'_>, lane: usize, step: usize, by: Vector) -> Point {
    let (view, place, _) = canvas.grid_parts(TILE, GRID_WIDGET).unwrap();
    view.cell_rect(place, lane, step).center() + by
}

/// Sends one pointer event at `at`, and what the canvas reported.
fn pointer(
    canvas: &CanvasModel<'_>,
    state: &mut CanvasInput,
    event: PointerEvent,
    at: Point,
    now: Instant,
) -> Vec<CanvasEvent> {
    let bounds = Rect::new(Point::ORIGIN, Size::new(800.0, 600.0));
    let mut out = Reaction::default();
    canvas.handle(state, Some(&Event::Pointer(event)), Some(at), bounds, now, &mut out);
    out.events
}

/// A press at `at`: the pointer moves there first.
fn press(canvas: &CanvasModel<'_>, state: &mut CanvasInput, at: Point, now: Instant) -> Vec<CanvasEvent> {
    pointer(canvas, state, PointerEvent::Moved, at, now);
    pointer(canvas, state, PointerEvent::Pressed(PointerButton::Left), at, now)
}

/// A move to `at` with the button held.
fn drag(canvas: &CanvasModel<'_>, state: &mut CanvasInput, at: Point, now: Instant) -> Vec<CanvasEvent> {
    pointer(canvas, state, PointerEvent::Moved, at, now)
}

/// A release at `at`.
fn release(canvas: &CanvasModel<'_>, state: &mut CanvasInput, at: Point, now: Instant) -> Vec<CanvasEvent> {
    pointer(canvas, state, PointerEvent::Released(PointerButton::Left), at, now)
}

/// Only the grid's own events, in order.
fn grid_events(events: Vec<CanvasEvent>) -> Vec<CanvasEvent> {
    events
        .into_iter()
        .filter(|event| {
            matches!(
                event,
                CanvasEvent::GridPress { .. }
                    | CanvasEvent::GridEdit { .. }
                    | CanvasEvent::GridRelease { .. }
                    | CanvasEvent::GridCancel { .. }
                    | CanvasEvent::GestureStart
                    | CanvasEvent::GestureEnd
                    | CanvasEvent::Move { .. }
            )
        })
        .collect()
}

fn pressed(lane: usize, step: usize, again: bool) -> CanvasEvent {
    CanvasEvent::GridPress {
        module: TILE,
        widget: GRID_WIDGET,
        lane,
        step,
        again,
    }
}

fn edit(edit: GridEdit, moving: bool) -> CanvasEvent {
    CanvasEvent::GridEdit {
        module: TILE,
        widget: GRID_WIDGET,
        edit,
        moving,
        shows: crate::GridAttribute::Value,
    }
}

fn released(moved: bool) -> CanvasEvent {
    CanvasEvent::GridRelease {
        module: TILE,
        widget: GRID_WIDGET,
        moved,
        hold_for: DOUBLE_CLICK,
    }
}

const STILL: Vector = Vector::new(0.0, 0.0);

/// A press on a gate cell flips it at once, a drag paints each cell it
/// passes with that state, a fast drag leaves no gap, and the drag stays
/// in its lane.
#[test]
fn a_gate_flips_on_press_and_a_drag_paints_a_run() {
    let (scene, views, selected) = (scene(), views(), BTreeSet::new());
    let canvas = CanvasModel::new(&scene, &selected).data(&views);
    let mut state = state();
    let now = Instant::now();
    let first = press(&canvas, &mut state, cell(&canvas, GATE, 1, STILL), now);
    assert_eq!(
        grid_events(first),
        [
            pressed(GATE, 1, false),
            edit(
                GridEdit::Set {
                    lane: GATE,
                    steps: 1..=1,
                    on: true
                },
                false
            ),
        ]
    );
    // Straight to the last step, below the lane: the steps between fill in.
    let to = cell(&canvas, VALUE, 3, STILL);
    assert_eq!(
        grid_events(drag(&canvas, &mut state, to, now)),
        [edit(
            GridEdit::Set {
                lane: GATE,
                steps: 1..=3,
                on: true
            },
            true
        )]
    );
    assert!(grid_events(drag(&canvas, &mut state, to + Vector::new(1.0, 0.0), now)).is_empty());
    let back = cell(&canvas, GATE, 0, STILL);
    assert_eq!(
        grid_events(drag(&canvas, &mut state, back, now)),
        [edit(
            GridEdit::Set {
                lane: GATE,
                steps: 0..=3,
                on: true
            },
            true
        )]
    );
    assert_eq!(grid_events(release(&canvas, &mut state, back, now)), [released(true)]);
}

/// A press on a value cell changes nothing; the drag changes the value
/// relatively, 200 px for the range, Shift ten times finer, and stays on its
/// cell.
#[test]
fn a_value_drag_is_relative_and_stays_on_its_cell() {
    let (scene, views, selected) = (scene(), views(), BTreeSet::new());
    let canvas = CanvasModel::new(&scene, &selected).data(&views);
    let mut state = state();
    let now = Instant::now();
    let at = cell(&canvas, VALUE, 2, STILL);
    assert_eq!(
        grid_events(press(&canvas, &mut state, at, now)),
        [pressed(VALUE, 2, false)]
    );
    let value = |value| {
        edit(
            GridEdit::Value {
                lane: VALUE,
                step: 2,
                value,
            },
            true,
        )
    };
    let up = at + Vector::new(40.0, -40.0);
    assert_eq!(grid_events(drag(&canvas, &mut state, up, now)), [value(0.7)]);
    state.modifiers.shift = true;
    let finer = up + Vector::new(0.0, -100.0);
    assert_eq!(grid_events(drag(&canvas, &mut state, finer, now)), [value(0.75)]);
    assert_eq!(grid_events(release(&canvas, &mut state, finer, now)), [released(true)]);
}

/// With Alt, a press draws the cell at the pointer's height, and a drag
/// draws a straight line between where it was and where it is, either way
/// along the lane.
#[test]
fn alt_draws_a_line_across_the_lane() {
    let (scene, views, selected) = (scene(), views(), BTreeSet::new());
    let canvas = CanvasModel::new(&scene, &selected).data(&views);
    let mut state = state();
    state.modifiers.alt = true;
    let now = Instant::now();
    let (view, place, _) = canvas.grid_parts(TILE, GRID_WIDGET).unwrap();
    let inset = canvas.style.canvas.controls.cell_inset;
    let height = |at: Point| view.value_at(place, (BOTH, 0), at.y, inset);
    let start = cell(&canvas, BOTH, 3, Vector::new(0.0, -6.0));
    assert_eq!(
        grid_events(press(&canvas, &mut state, start, now)),
        [
            pressed(BOTH, 3, false),
            edit(
                GridEdit::Value {
                    lane: BOTH,
                    step: 3,
                    value: height(start)
                },
                false
            ),
        ]
    );
    let end = cell(&canvas, BOTH, 0, Vector::new(0.0, 8.0));
    assert_eq!(
        grid_events(drag(&canvas, &mut state, end, now)),
        [edit(
            GridEdit::Draw {
                lane: BOTH,
                from: (3, height(start)),
                to: (0, height(end)),
            },
            true
        )]
    );
    // Alt on a gate lane flips, as a plain press does.
    let mut state = self::state();
    state.modifiers.alt = true;
    let gate = grid_events(press(&canvas, &mut state, cell(&canvas, GATE, 2, STILL), now));
    assert!(matches!(
        gate[1],
        CanvasEvent::GridEdit {
            edit: GridEdit::Set { .. },
            ..
        }
    ));
}

/// A cell of both lanes flips its gate at release, inside the gesture, only
/// when the pointer stayed within the click slop; a drag past it changes
/// only the value, counted from where it left the slop.
#[test]
fn a_cell_of_both_lanes_flips_on_release_and_drags_its_value() {
    let (scene, views, selected) = (scene(), views(), BTreeSet::new());
    let canvas = CanvasModel::new(&scene, &selected).data(&views);
    let now = Instant::now();
    let mut state = state();
    let at = cell(&canvas, BOTH, 0, STILL);
    assert_eq!(
        grid_events(press(&canvas, &mut state, at, now)),
        [pressed(BOTH, 0, false)]
    );
    let near = at + Vector::new(0.0, -CLICK_SLOP);
    assert!(
        grid_events(drag(&canvas, &mut state, near, now)).is_empty(),
        "within the slop"
    );
    assert_eq!(
        grid_events(release(&canvas, &mut state, near, now)),
        [
            edit(
                GridEdit::Set {
                    lane: BOTH,
                    steps: 0..=0,
                    on: false
                },
                false
            ),
            released(false),
        ]
    );
    let mut state = self::state();
    press(&canvas, &mut state, at, now);
    drag(&canvas, &mut state, near, now);
    let up = near + Vector::new(0.0, -50.0);
    assert_eq!(
        grid_events(drag(&canvas, &mut state, up, now)),
        [edit(
            GridEdit::Value {
                lane: BOTH,
                step: 0,
                value: 0.5
            },
            true
        )]
    );
    assert_eq!(grid_events(release(&canvas, &mut state, up, now)), [released(true)]);
}

/// A second press on a clicked cell, near the first and within the
/// double-click time of its release, resets it; a press on the next cell,
/// or after the time, is a new click.
#[test]
fn a_second_press_on_the_same_cell_resets_it() {
    let (scene, views, selected) = (scene(), views(), BTreeSet::new());
    let canvas = CanvasModel::new(&scene, &selected).data(&views);
    let now = Instant::now();
    let soon = now + DOUBLE_CLICK / 2;
    let at = cell(&canvas, VALUE, 1, STILL);
    let click = |state: &mut CanvasInput, at, when| {
        let events = grid_events(press(&canvas, state, at, when));
        release(&canvas, state, at, when);
        events
    };
    let mut state = state();
    click(&mut state, at, now);
    assert_eq!(
        click(&mut state, at + Vector::new(DOUBLE_CLICK_SLOP, 0.0), soon),
        [
            pressed(VALUE, 1, true),
            edit(GridEdit::Reset { lane: VALUE, step: 1 }, false)
        ]
    );
    assert_eq!(
        click(&mut state, at, soon),
        [pressed(VALUE, 1, false)],
        "a reset's release holds no click"
    );
    let mut state = self::state();
    click(&mut state, at, now);
    assert_eq!(
        click(&mut state, cell(&canvas, VALUE, 2, STILL), soon),
        [pressed(VALUE, 2, false)]
    );
    let mut state = self::state();
    click(&mut state, at, now);
    assert_eq!(click(&mut state, at, now + DOUBLE_CLICK), [pressed(VALUE, 1, false)]);
    let mut state = self::state();
    click(&mut state, at, now);
    let far = at + Vector::new(DOUBLE_CLICK_SLOP + 1.0, 0.0);
    assert_eq!(click(&mut state, far, soon), [pressed(VALUE, 1, false)]);
}

/// A chord cell, the column of lane names, and the room past the steps take
/// a press and do nothing, and a drag from them never moves the tile.
#[test]
fn a_press_on_a_chord_or_off_the_cells_does_nothing() {
    let (scene, views, selected) = (scene(), views(), BTreeSet::new());
    let canvas = CanvasModel::new(&scene, &selected).data(&views);
    let now = Instant::now();
    let (view, place, _) = canvas.grid_parts(TILE, GRID_WIDGET).unwrap();
    let over = view.cell_rect(place, GATE, 0);
    let off = Point::new(over.center_x(), place.origin.y + 2.0);
    for at in [cell(&canvas, CHORD, 0, STILL), off] {
        let mut state = state();
        let mut events = press(&canvas, &mut state, at, now);
        events.extend(drag(&canvas, &mut state, at + Vector::new(60.0, 60.0), now));
        events.extend(release(&canvas, &mut state, at + Vector::new(60.0, 60.0), now));
        assert_eq!(grid_events(events), [], "{at:?}");
    }
}

/// Escape during a drag cancels it: the canvas says so, and sends no
/// release.
#[test]
fn escape_cancels_a_drag() {
    let (scene, views, selected) = (scene(), views(), BTreeSet::new());
    let canvas = CanvasModel::new(&scene, &selected).data(&views);
    let now = Instant::now();
    let mut state = state();
    let at = cell(&canvas, GATE, 1, STILL);
    press(&canvas, &mut state, at, now);
    let escape = Event::Key(KeyEvent::Pressed {
        key: Key::Escape,
        modifiers: Modifiers::NONE,
        text: None,
        repeat: false,
        code: kudelma_ui_core::Code::Other,
    });
    let bounds = Rect::new(Point::ORIGIN, Size::new(800.0, 600.0));
    let mut out = Reaction::default();
    canvas.handle(&mut state, Some(&escape), Some(at), bounds, now, &mut out);
    assert_eq!(
        out.events,
        [CanvasEvent::GridCancel {
            module: TILE,
            widget: GRID_WIDGET
        }]
    );
    assert!(grid_events(release(&canvas, &mut state, at, now)).is_empty());
}

/// What the hover text says over a step grid's part at `at`, with the
/// canvas's data, as the pointer resting there finds it.
fn hover_words(canvas: &CanvasModel<'_>, at: Point) -> Option<(String, Option<String>, HoverTarget)> {
    let mut state = state();
    state.hover = Some(canvas.hit(&state, at));
    state.cursor = Some(at);
    let target = canvas.hover_target(&state)?;
    let (label, _, value, _) = canvas.hover_content(&state, target)?;
    Some((label.into_owned(), value.map(String::from), target))
}

/// A cell hovers with its lane, its step, and what it holds: a gate's
/// state, a value, both, or a chord in the words the app wrote.
#[test]
fn a_cell_hovers_with_what_it_holds() {
    let scene = scene();
    let selected = BTreeSet::new();
    let mut data = views().grid(TILE, GRID_WIDGET).unwrap().clone();
    data.chords = vec![vec![], vec![], vec![], vec![Some("C major".into()), None, None, None]];
    let mut views = DataViews::default();
    views.set(TILE, GRID_WIDGET, data);
    let canvas = CanvasModel::new(&scene, &selected).data(&views);
    let at = |lane, step| cell(&canvas, lane, step, Vector::ZERO);
    let words = |lane, step| {
        let (label, value, _) = hover_words(&canvas, at(lane, step)).unwrap();
        format!("{label}: {}", value.unwrap())
    };
    assert_eq!(words(GATE, 0), "Gate: Step 1 of 4, on");
    assert_eq!(words(GATE, 1), "Gate: Step 2 of 4, off");
    assert_eq!(words(VALUE, 2), "Level: Step 3 of 4, 0.50");
    assert_eq!(words(BOTH, 0), "Accent: Step 1 of 4, on, 0.25");
    assert_eq!(words(CHORD, 0), "Chord: Step 1 of 4, C major");
    assert_eq!(words(CHORD, 1), "Chord: Step 2 of 4, no chord");
    assert_eq!(
        hover_words(&canvas, at(GATE, 3)).unwrap().2,
        HoverTarget::Cell(TILE, GRID_WIDGET, GATE, 3)
    );
}

/// On a grid whose cells are partials, a cell hovers as one.
#[test]
fn a_partials_cell_hovers_as_a_partial() {
    let scene = scene();
    let selected = BTreeSet::new();
    let mut views = views();
    let mut data = views.grid(TILE, GRID_WIDGET).unwrap().clone();
    data.unit = crate::GridUnit::Partial;
    views.set(TILE, GRID_WIDGET, data);
    let canvas = CanvasModel::new(&scene, &selected).data(&views);
    let words = hover_words(&canvas, cell(&canvas, VALUE, 2, Vector::ZERO)).unwrap().1;
    assert_eq!(words.as_deref(), Some("Partial 3 of 4, 0.50"));
}

/// The hints the canvas reported among `events`.
fn hints(events: &[CanvasEvent]) -> Vec<Option<&'static str>> {
    events
        .iter()
        .filter_map(|event| match event {
            CanvasEvent::GridHint(hint) => Some(*hint),
            _ => None,
        })
        .collect()
}

/// Over a cell the canvas reports what a press there does, by its lane,
/// once for each change; off the cells, and while a press is held, it
/// reports none.
#[test]
fn a_cell_says_what_a_press_does() {
    let (scene, views, selected) = (scene(), views(), BTreeSet::new());
    let canvas = CanvasModel::new(&scene, &selected).data(&views);
    let mut state = state();
    let now = Instant::now();
    // As the host sends it: the event, then the steps after every event.
    let event = |state: &mut CanvasInput, event: PointerEvent, at: Point| {
        let bounds = Rect::new(Point::ORIGIN, Size::new(800.0, 600.0));
        let mut out = Reaction::default();
        canvas.on_event(state, Some(&Event::Pointer(event)), Some(at), bounds, now, &mut out);
        hints(&out.events)
    };
    let over = |state: &mut CanvasInput, lane, step| {
        let at = cell(&canvas, lane, step, Vector::ZERO);
        event(state, PointerEvent::Moved, at)
    };
    assert_eq!(over(&mut state, GATE, 0), [Some(GATE_HINT)]);
    assert_eq!(over(&mut state, GATE, 1), [], "the same words are not reported again");
    assert_eq!(over(&mut state, VALUE, 0), [Some(VALUE_HINT)]);
    assert_eq!(over(&mut state, BOTH, 2), [Some(BOTH_HINT)]);
    assert_eq!(over(&mut state, CHORD, 3), [Some(CHORD_HINT)]);
    let (view, place, _) = canvas.grid_parts(TILE, GRID_WIDGET).unwrap();
    let over_cells = view.cell_rect(place, GATE, 0);
    let beside = Point::new(over_cells.center_x(), place.origin.y + 2.0);
    assert_eq!(event(&mut state, PointerEvent::Moved, beside), [None]);
    assert_eq!(over(&mut state, GATE, 0), [Some(GATE_HINT)]);
    let at = cell(&canvas, GATE, 0, Vector::ZERO);
    let pressed = event(&mut state, PointerEvent::Pressed(PointerButton::Left), at);
    assert_eq!(pressed, [None], "a press shows its value instead");
}

/// A right-click on a cell opens the tile's menu for the grid and the
/// cell; on a chord cell, which a press never changes, for the grid alone.
#[test]
fn a_right_click_on_a_cell_opens_its_menu() {
    let (scene, views, selected) = (scene(), views(), BTreeSet::new());
    let canvas = CanvasModel::new(&scene, &selected).data(&views);
    let now = Instant::now();
    let menu = |lane, step| {
        let mut state = state();
        let at = cell(&canvas, lane, step, Vector::ZERO);
        pointer(&canvas, &mut state, PointerEvent::Moved, at, now);
        let mut events = pointer(
            &canvas,
            &mut state,
            PointerEvent::Pressed(PointerButton::Right),
            at,
            now,
        );
        events.extend(pointer(
            &canvas,
            &mut state,
            PointerEvent::Released(PointerButton::Right),
            at,
            now,
        ));
        events.into_iter().find_map(|event| match event {
            CanvasEvent::TileMenu {
                module: TILE,
                widget,
                cell,
                ..
            } => Some((widget, cell)),
            _ => None,
        })
    };
    assert_eq!(menu(BOTH, 2), Some((Some(GRID_WIDGET), Some((BOTH, 2)))));
    assert_eq!(menu(GATE, 0), Some((Some(GRID_WIDGET), Some((GATE, 0)))));
    assert_eq!(menu(CHORD, 1), Some((Some(GRID_WIDGET), None)));
}

/// The pressed fill's boxes, as [x, y, width, height], when the overlay
/// draws them.
fn pressed_fill(canvas: &CanvasModel<'_>, state: &CanvasInput) -> Option<[[f32; 4]; 2]> {
    let [band, fill] = canvas.pressed_fill(state, 1.0)?;
    let drawn = canvas.overlay(state, &crate::input::LinesCache::default()).shapes;
    let boxes = [band.rect(), fill.rect()];
    assert!(
        boxes.iter().all(|b| drawn.iter().any(|shape| shape.rect() == *b)),
        "the overlay draws them"
    );
    Some(boxes)
}

/// A cell of both lanes shows that it is pressed while the press may still
/// be a click: a fill a strip high at the top of its inside, over a band
/// of tile colour one screen pixel high. It stays within the click slop,
/// ends past it and at the release, and a gate or value cell has none
/// (panel-widgets.md, Step grid, Pointer).
#[test]
fn a_pressed_cell_of_both_shows_until_it_is_a_drag() {
    let (scene, views, selected) = (scene(), views(), BTreeSet::new());
    let canvas = CanvasModel::new(&scene, &selected).data(&views);
    let now = Instant::now();
    let controls = &canvas.style.canvas.controls;
    let mut state = state();
    let at = cell(&canvas, BOTH, 1, Vector::ZERO);
    press(&canvas, &mut state, at, now);
    let [band, fill] = pressed_fill(&canvas, &state).expect("pressed");
    let (view, place, _) = canvas.grid_parts(TILE, GRID_WIDGET).unwrap();
    let inner = view.cell_rect(place, BOTH, 1).expand(-controls.cell_inset);
    let strip = controls.cell_strip;
    assert_eq!(fill, [inner.x, inner.y, inner.width, strip], "a strip high at the top");
    assert_eq!(band, [inner.x, inner.y + strip, inner.width, 1.0], "one pixel under it");
    drag(&canvas, &mut state, at + Vector::new(0.0, 2.0), now);
    assert!(pressed_fill(&canvas, &state).is_some(), "within the slop");
    drag(&canvas, &mut state, at + Vector::new(0.0, -20.0), now);
    assert!(pressed_fill(&canvas, &state).is_none(), "a drag shows the true bar");
    release(&canvas, &mut state, at, now);
    let later = now + Duration::from_secs(2);
    let mut state = self::state();
    press(&canvas, &mut state, at, later);
    release(&canvas, &mut state, at, later);
    assert!(pressed_fill(&canvas, &state).is_none(), "gone at the release");
    for lane in [GATE, VALUE] {
        let mut state = self::state();
        press(&canvas, &mut state, cell(&canvas, lane, 1, Vector::ZERO), now);
        assert!(pressed_fill(&canvas, &state).is_none(), "lane {lane}");
    }
}

/// Whether one pointer event at `at` asked for a redraw.
fn redraws(canvas: &CanvasModel<'_>, state: &mut CanvasInput, event: PointerEvent, at: Point, now: Instant) -> bool {
    let bounds = Rect::new(Point::ORIGIN, Size::new(800.0, 600.0));
    let mut out = Reaction::default();
    canvas.handle(state, Some(&Event::Pointer(event)), Some(at), bounds, now, &mut out);
    out.redraw
}

/// Each change of the pressed fill asks for a frame: the press that shows
/// it, the move past the click slop that ends it, and a release that never
/// moved (every release redraws). The overlay is built per frame, so
/// without the frame the fill would stay or never show.
#[test]
fn the_pressed_fill_asks_for_a_frame_when_it_changes() {
    let (scene, views, selected) = (scene(), views(), BTreeSet::new());
    let canvas = CanvasModel::new(&scene, &selected).data(&views);
    let now = Instant::now();
    let at = cell(&canvas, BOTH, 1, Vector::ZERO);
    let left = PointerButton::Left;
    let mut state = state();
    pointer(&canvas, &mut state, PointerEvent::Moved, at, now);
    assert!(
        redraws(&canvas, &mut state, PointerEvent::Pressed(left), at, now),
        "the press"
    );
    // Past the slop and still on the cell, so the hover does not change.
    let away = at + Vector::new(0.0, -6.0);
    assert!(
        redraws(&canvas, &mut state, PointerEvent::Moved, away, now),
        "past the slop"
    );
    let later = now + Duration::from_secs(2);
    let mut state = self::state();
    press(&canvas, &mut state, at, later);
    assert!(
        redraws(&canvas, &mut state, PointerEvent::Released(left), at, later),
        "a click's release"
    );
}

/// A press on a grid selects its tile and never moves it, on a cell that
/// takes the press and on one that does not. In learn mode a press acts as
/// usual and arms nothing (panel-widgets.md, Step grid, Pointer).
#[test]
fn a_press_selects_the_tile_never_moves_it_and_arms_nothing() {
    let (scene, views, selected) = (scene(), views(), BTreeSet::new());
    let learn = crate::input::LearnView::default();
    for learning in [None, Some(&learn)] {
        let canvas = CanvasModel::new(&scene, &selected).data(&views).learn(learning);
        let now = Instant::now();
        for (lane, takes) in [(GATE, true), (CHORD, false)] {
            let mut state = state();
            let at = cell(&canvas, lane, 1, STILL);
            let mut events = press(&canvas, &mut state, at, now);
            events.extend(drag(&canvas, &mut state, at + Vector::new(60.0, 60.0), now));
            events.extend(release(&canvas, &mut state, at + Vector::new(60.0, 60.0), now));
            let case = format!("lane {lane}, learning {}", learning.is_some());
            assert!(events.contains(&CanvasEvent::Select(vec![TILE])), "{case}");
            assert_eq!(events.contains(&pressed(lane, 1, false)), takes, "{case}");
            assert!(
                !events
                    .iter()
                    .any(|event| matches!(event, CanvasEvent::Move { .. } | CanvasEvent::Learn { .. })),
                "{case}: {events:?}"
            );
        }
    }
}

/// A pop-up that takes the keys clears the cell's hint once, and it does
/// not come back while the pop-up has them (panel-widgets.md, Step grid,
/// Status line).
#[test]
fn a_pop_up_clears_the_cell_hint() {
    let (scene, views, selected) = (scene(), views(), BTreeSet::new());
    let canvas = CanvasModel::new(&scene, &selected).data(&views);
    let blocked = CanvasModel::new(&scene, &selected)
        .data(&views)
        .focus_policy(CanvasFocusPolicy {
            interactive: false,
            ..CanvasFocusPolicy::default()
        });
    let mut state = state();
    let now = Instant::now();
    let at = cell(&canvas, GATE, 0, Vector::ZERO);
    let event = |canvas: &CanvasModel<'_>, state: &mut CanvasInput, event: Event| {
        let bounds = Rect::new(Point::ORIGIN, Size::new(800.0, 600.0));
        let mut out = Reaction::default();
        canvas.on_event(state, Some(&event), Some(at), bounds, now, &mut out);
        hints(&out.events)
    };
    assert_eq!(
        event(&canvas, &mut state, Event::Pointer(PointerEvent::Moved)),
        [Some(GATE_HINT)]
    );
    assert_eq!(event(&blocked, &mut state, Event::Redraw), [None]);
    assert_eq!(event(&blocked, &mut state, Event::Redraw), [], "it stays clear");
    assert_eq!(event(&canvas, &mut state, Event::Redraw), [Some(GATE_HINT)]);
}

/// A press on anything between two clicks on a cell, a knob or a right
/// click, ends the double-click: the second press is a click of its own.
#[test]
fn a_press_between_two_clicks_is_no_double_click() {
    let (scene, views, selected) = (scene(), views(), BTreeSet::new());
    let canvas = CanvasModel::new(&scene, &selected).data(&views);
    let now = Instant::now();
    let soon = now + DOUBLE_CLICK / 2;
    let at = cell(&canvas, VALUE, 1, STILL);
    let knob = scene.module(TILE).unwrap().widget_bounds(0).unwrap().center();
    for button in [PointerButton::Left, PointerButton::Right] {
        let mut state = state();
        press(&canvas, &mut state, at, now);
        release(&canvas, &mut state, at, now);
        let between = if button == PointerButton::Left { knob } else { at };
        pointer(&canvas, &mut state, PointerEvent::Moved, between, now);
        pointer(&canvas, &mut state, PointerEvent::Pressed(button), between, now);
        pointer(&canvas, &mut state, PointerEvent::Released(button), between, now);
        let second = grid_events(press(&canvas, &mut state, at, soon));
        assert_eq!(second, [pressed(VALUE, 1, false)], "{button:?}");
    }
}

/// Only the left button's release ends a press on a grid: another button
/// let go meanwhile leaves it held, and a cell of both flips at the left
/// button's release.
#[test]
fn another_button_s_release_leaves_a_grid_press_held() {
    let (scene, views, selected) = (scene(), views(), BTreeSet::new());
    let canvas = CanvasModel::new(&scene, &selected).data(&views);
    let now = Instant::now();
    let mut state = state();
    let at = cell(&canvas, BOTH, 1, STILL);
    press(&canvas, &mut state, at, now);
    let right = pointer(
        &canvas,
        &mut state,
        PointerEvent::Released(PointerButton::Right),
        at,
        now,
    );
    assert_eq!(grid_events(right), []);
    assert!(matches!(state.interaction, Interaction::Grid { .. }));
    assert_eq!(
        grid_events(release(&canvas, &mut state, at, now)),
        [
            edit(
                GridEdit::Set {
                    lane: BOTH,
                    steps: 1..=1,
                    on: true
                },
                false
            ),
            released(false)
        ]
    );
}

/// A press held on a patch's canvas while another patch opens ends as a
/// drag cut off, so a move after it edits nothing in the new patch, whose
/// modules may have the same IDs.
#[test]
fn a_new_patch_ends_a_held_grid_press() {
    let (scene, views, selected) = (scene(), views(), BTreeSet::new());
    let canvas = CanvasModel::new(&scene, &selected).data(&views);
    let now = Instant::now();
    let mut state = CanvasInput {
        framed_key: Some(0),
        level_key: Some(0),
        ..state()
    };
    let at = cell(&canvas, VALUE, 1, STILL);
    press(&canvas, &mut state, at, now);
    let next = CanvasModel::new(&scene, &selected).data(&views).frame_key(1);
    let bounds = Rect::new(Point::ORIGIN, Size::new(800.0, 600.0));
    let mut out = Reaction::default();
    next.handle(&mut state, Some(&Event::Redraw), Some(at), bounds, now, &mut out);
    assert_eq!(grid_events(out.events), [released(true)]);
    assert!(matches!(state.interaction, Interaction::Idle));
    let moved = drag(&next, &mut state, at + Vector::new(0.0, -100.0), now);
    assert_eq!(grid_events(moved), []);
}

/// A lane made shorter during a drag keeps the drag inside what it draws
/// now: a paint's run and a draw's line start at the lane's new last step,
/// never at a step it hides.
#[test]
fn a_drag_stays_inside_a_lane_made_shorter() {
    let (scene, selected) = (scene(), BTreeSet::new());
    let full = views();
    let mut data = full.grid(TILE, GRID_WIDGET).unwrap().clone();
    data.lanes[GATE].truncate(2);
    data.lanes[VALUE].truncate(2);
    let mut short = DataViews::default();
    short.set(TILE, GRID_WIDGET, data);
    let canvas = CanvasModel::new(&scene, &selected).data(&full);
    let shorter = CanvasModel::new(&scene, &selected).data(&short);
    let now = Instant::now();
    let mut state = state();
    press(&canvas, &mut state, cell(&canvas, GATE, 3, STILL), now);
    let painted = drag(&shorter, &mut state, cell(&canvas, GATE, 0, STILL), now);
    assert_eq!(
        grid_events(painted),
        [edit(
            GridEdit::Set {
                lane: GATE,
                steps: 0..=1,
                on: true
            },
            true
        )]
    );
    release(&shorter, &mut state, cell(&canvas, GATE, 0, STILL), now);
    let mut state = self::state();
    state.modifiers.alt = true;
    press(&canvas, &mut state, cell(&canvas, VALUE, 3, STILL), now);
    let drawn = grid_events(drag(&shorter, &mut state, cell(&canvas, VALUE, 0, STILL), now));
    let [
        CanvasEvent::GridEdit {
            edit: GridEdit::Draw { from, to, .. },
            ..
        },
    ] = &drawn[..]
    else {
        panic!("one draw: {drawn:?}");
    };
    assert_eq!((from.0, to.0), (1, 0));
}

/// A cell the pointer rests on that a shorter lane no longer draws is no
/// longer a cell: the row ends at its length, so nothing past it hovers as
/// a step (panel-widgets.md, Step grid, Cells).
#[test]
fn a_cell_past_a_new_length_no_longer_hovers() {
    let (scene, selected) = (scene(), BTreeSet::new());
    let full = views();
    let canvas = CanvasModel::new(&scene, &selected).data(&full);
    let at = cell(&canvas, GATE, 3, Vector::ZERO);
    let mut state = state();
    state.hover = Some(canvas.hit(&state, at));
    state.cursor = Some(at);
    assert_eq!(
        canvas.hover_target(&state),
        Some(HoverTarget::Cell(TILE, GRID_WIDGET, GATE, 3))
    );
    let mut data = full.grid(TILE, GRID_WIDGET).unwrap().clone();
    data.lanes[GATE].truncate(3);
    let mut short = DataViews::default();
    short.set(TILE, GRID_WIDGET, data);
    let shorter = CanvasModel::new(&scene, &selected).data(&short);
    assert_ne!(
        shorter.hover_target(&state),
        Some(HoverTarget::Cell(TILE, GRID_WIDGET, GATE, 3))
    );
}

/// A paint dragged on past a short lane's last step stops there: the steps
/// past its length are not drawn, so no edit reaches them and they keep what
/// they hold.
#[test]
fn a_paint_past_a_short_lane_stops_at_its_last_step() {
    let (scene, selected) = (scene(), BTreeSet::new());
    let full = views();
    let wide = CanvasModel::new(&scene, &selected).data(&full);
    // Where step 3 is drawn while the lane is whole: past the short lane.
    let past = cell(&wide, GATE, 3, STILL) + Vector::new(40.0, 0.0);
    let mut data = full.grid(TILE, GRID_WIDGET).unwrap().clone();
    data.lanes[GATE].truncate(2);
    let mut short = DataViews::default();
    short.set(TILE, GRID_WIDGET, data);
    let canvas = CanvasModel::new(&scene, &selected).data(&short);
    let mut state = state();
    let now = Instant::now();
    press(&canvas, &mut state, cell(&canvas, GATE, 0, STILL), now);
    assert_eq!(
        grid_events(drag(&canvas, &mut state, past, now)),
        [edit(
            GridEdit::Set {
                lane: GATE,
                steps: 0..=1,
                on: false
            },
            true
        )],
        "the run ends at step 2, the lane's last"
    );
}

/// The grid's cells, as [`views`] gives them, showing `shows`: the second
/// gate, off, has a chance of 0.5.
fn views_showing(shows: crate::GridAttribute) -> DataViews {
    let mut data = views().grid(TILE, GRID_WIDGET).unwrap().clone();
    data.shows = shows;
    data.lanes[GATE][1].chance = 0.5;
    let mut views = DataViews::default();
    views.set(TILE, GRID_WIDGET, data);
    views
}

/// An edit made in the view `shows`.
fn edit_in(edit: GridEdit, moving: bool, shows: crate::GridAttribute) -> CanvasEvent {
    CanvasEvent::GridEdit {
        module: TILE,
        widget: GRID_WIDGET,
        edit,
        moving,
        shows,
    }
}

/// In the Chance view every lane takes the pointer as a value lane: a
/// click on a gate cell changes nothing, a drag by height moves its chance
/// from where it was, and each edit carries the view it was made in. The
/// hover says the chance, and that the gate is off.
#[test]
fn a_chance_drags_by_height_and_a_click_does_nothing() {
    let (scene, selected) = (scene(), BTreeSet::new());
    let views = views_showing(crate::GridAttribute::Chance);
    let canvas = CanvasModel::new(&scene, &selected).data(&views);
    let mut state = state();
    let now = Instant::now();
    let at = cell(&canvas, GATE, 1, STILL);
    assert_eq!(
        grid_events(press(&canvas, &mut state, at, now)),
        [pressed(GATE, 1, false)]
    );
    let up = at + Vector::new(0.0, -40.0);
    let chance = GridEdit::Value {
        lane: GATE,
        step: 1,
        value: 0.7,
    };
    assert_eq!(
        grid_events(drag(&canvas, &mut state, up, now)),
        [edit_in(chance, true, crate::GridAttribute::Chance)]
    );
    assert_eq!(grid_events(release(&canvas, &mut state, up, now)), [released(true)]);
    let click = cell(&canvas, GATE, 2, STILL);
    let _ = press(&canvas, &mut state, click, now);
    assert_eq!(
        grid_events(release(&canvas, &mut state, click, now)),
        [released(false)],
        "a click alone changes nothing"
    );
    let (label, value, _) = hover_words(&canvas, cell(&canvas, GATE, 1, STILL)).unwrap();
    assert_eq!(
        format!("{label}: {}", value.unwrap()),
        "Gate: Step 2 of 4, chance 50%, gate off"
    );
    assert_eq!(
        hover_words(&canvas, cell(&canvas, CHORD, 0, STILL))
            .unwrap()
            .1
            .as_deref(),
        Some("Step 1 of 4, no chord")
    );
}

/// In the Accent view every lane takes the pointer as a gate lane: a
/// press flips the accent at once, whatever the gate, and a second press on
/// the same cell resets it, in that view.
#[test]
fn an_accent_flips_on_a_press() {
    let (scene, selected) = (scene(), BTreeSet::new());
    let views = views_showing(crate::GridAttribute::Accent);
    let canvas = CanvasModel::new(&scene, &selected).data(&views);
    let mut state = state();
    let now = Instant::now();
    let at = cell(&canvas, VALUE, 2, STILL);
    let set = GridEdit::Set {
        lane: VALUE,
        steps: 2..=2,
        on: true,
    };
    assert_eq!(
        grid_events(press(&canvas, &mut state, at, now)),
        [
            pressed(VALUE, 2, false),
            edit_in(set, false, crate::GridAttribute::Accent)
        ]
    );
    let _ = release(&canvas, &mut state, at, now);
    let reset = GridEdit::Reset { lane: VALUE, step: 2 };
    assert_eq!(
        grid_events(press(&canvas, &mut state, at, now)),
        [
            pressed(VALUE, 2, true),
            edit_in(reset, false, crate::GridAttribute::Accent)
        ]
    );
}

/// A gesture keeps the view it began in: a pick of another attribute while
/// a drag is held leaves the drag's edits in the first view.
#[test]
fn a_gesture_keeps_the_view_it_began_in() {
    let (scene, selected) = (scene(), BTreeSet::new());
    let chance = views_showing(crate::GridAttribute::Chance);
    let repeat = views_showing(crate::GridAttribute::Repeat);
    let mut state = state();
    let now = Instant::now();
    let canvas = CanvasModel::new(&scene, &selected).data(&chance);
    let at = cell(&canvas, GATE, 1, STILL);
    let _ = press(&canvas, &mut state, at, now);
    let canvas = CanvasModel::new(&scene, &selected).data(&repeat);
    let edits = grid_events(drag(&canvas, &mut state, at + Vector::new(0.0, -40.0), now));
    assert!(!edits.is_empty());
    assert!(
        edits.iter().all(|event| matches!(
            event,
            CanvasEvent::GridEdit {
                shows: crate::GridAttribute::Chance,
                ..
            }
        )),
        "{edits:?}"
    );
}

/// A tile whose panel is one gate lane of 8 steps, drawn as a ring.
fn ring_scene() -> Scene {
    let mut scene = scene();
    let grid = GridView {
        layout: crate::GridLayout::Ring,
        lanes: vec![GridLaneView {
            label: "Gate".into(),
            form: LaneForm::Gates,
            kind: None,
        }],
        across: 8,
        steps: 8,
        larger: false,
        notes: crate::NoteSet::No,
        names: crate::data_view::LABEL_UNITS,
        scrolls: false,
        picker: false,
        under_face: false,
        adds: false,
    };
    let mut tile = scene.module(TILE).unwrap().clone();
    tile.panel.widgets[GRID_WIDGET].kind = WidgetViewKind::Grid(Box::new(grid));
    tile.panel.height = 16;
    scene = Scene::new(vec![tile], Vec::new());
    scene
}

/// The ring's 8 cells, all off.
fn ring_views() -> DataViews {
    let mut views = DataViews::default();
    views.set(
        TILE,
        GRID_WIDGET,
        GridData {
            lanes: vec![vec![GridCell::new(false, 0.0); 8]],
            ..GridData::default()
        },
    );
    views
}

/// A drag round a ring paints the shorter way between its steps, so a run
/// across the top paints the lane's end and its start, never the whole
/// lane between them (panel-widgets.md, Step grid, Layouts).
#[test]
fn a_paint_round_a_ring_takes_the_shorter_way() {
    let (scene, views, selected) = (ring_scene(), ring_views(), BTreeSet::new());
    let canvas = CanvasModel::new(&scene, &selected).data(&views);
    let mut state = state();
    let now = Instant::now();
    let set = |steps: std::ops::RangeInclusive<usize>| {
        edit(
            GridEdit::Set {
                lane: GATE,
                steps,
                on: true,
            },
            true,
        )
    };
    let first = press(&canvas, &mut state, cell(&canvas, GATE, 7, STILL), now);
    assert_eq!(grid_events(first)[0], pressed(GATE, 7, false));
    let over_the_top = drag(&canvas, &mut state, cell(&canvas, GATE, 0, STILL), now);
    assert_eq!(grid_events(over_the_top), [set(7..=7), set(0..=0)]);
    let on = drag(&canvas, &mut state, cell(&canvas, GATE, 2, STILL), now);
    assert_eq!(grid_events(on), [set(0..=2)], "the short way, not over the top");
    let back = drag(&canvas, &mut state, cell(&canvas, GATE, 7, STILL), now);
    assert_eq!(grid_events(back), [set(7..=7), set(0..=2)], "back over the top");
}

/// A paint on piano keys takes each key the pointer passes and none
/// between: from C to E along the lower keys, C sharp and E flat stay
/// (panel-widgets.md, Step grid, Layouts, Keys).
#[test]
fn a_paint_over_keys_takes_only_the_keys_it_passes() {
    let mut tile = ring_scene().module(TILE).unwrap().clone();
    if let WidgetViewKind::Grid(view) = &mut tile.panel.widgets[GRID_WIDGET].kind {
        view.layout = crate::GridLayout::Keys;
        (view.across, view.steps) = (12, 12);
    }
    let (scene, selected) = (Scene::new(vec![tile], Vec::new()), BTreeSet::new());
    let mut views = DataViews::default();
    let data = GridData {
        lanes: vec![vec![GridCell::new(false, 0.0); 12]],
        ..GridData::default()
    };
    views.set(TILE, GRID_WIDGET, data);
    let canvas = CanvasModel::new(&scene, &selected).data(&views);
    let mut state = state();
    let now = Instant::now();
    let set = |key: usize| {
        edit(
            GridEdit::Set {
                lane: GATE,
                steps: key..=key,
                on: true,
            },
            true,
        )
    };
    let first = press(&canvas, &mut state, cell(&canvas, GATE, 0, STILL), now);
    assert_eq!(grid_events(first)[0], pressed(GATE, 0, false));
    let along = drag(&canvas, &mut state, cell(&canvas, GATE, 4, STILL), now);
    assert_eq!(grid_events(along), [set(2), set(4)], "D and E, in one fast move");
    let up = drag(&canvas, &mut state, cell(&canvas, GATE, 3, STILL), now);
    assert_eq!(grid_events(up), [set(3)], "E flat, over them");
}

/// The hover text of a bar goes below it when the bars stand under the wave
/// they make, so it never covers that wave, and above it on any other grid
/// (panel-widgets.md, The bars layout, Words).
#[test]
fn a_bars_hover_text_goes_below_only_under_its_wave() {
    let (views, selected) = (ring_views(), BTreeSet::new());
    let target = crate::hover::HoverTarget::Cell(TILE, GRID_WIDGET, 0, 1);
    for under_face in [false, true] {
        let mut tile = ring_scene().module(TILE).unwrap().clone();
        if let WidgetViewKind::Grid(view) = &mut tile.panel.widgets[GRID_WIDGET].kind {
            view.under_face = under_face;
        }
        let scene = Scene::new(vec![tile], Vec::new());
        let canvas = CanvasModel::new(&scene, &selected).data(&views);
        assert_eq!(canvas.shows_wave_above(target), under_face);
        assert!(!canvas.shows_wave_above(crate::hover::HoverTarget::Title(TILE)));
    }
}
