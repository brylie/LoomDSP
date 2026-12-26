//! Tests for a step grid's scrolling (panel-widgets.md, Step grid,
//! Scrolling): the scrollbar, Shift and the wheel, autoscroll, and the
//! keyboard's cell kept in view.

use super::*;
use crate::DataViews;
use crate::camera::Camera;
use crate::data_view::{BarParts, GridCell, GridLaneView, LaneForm};
use crate::input::grid_input::{BOTH_SCROLL_HINT, CHORD_SCROLL_HINT, GATE_SCROLL_HINT, VALUE_SCROLL_HINT};
use crate::scene::{HoverText, ModuleView, PanelView, WidgetView};
use kudelma_style::DARK;

/// The tile's ID.
const TILE: u32 = 1;
/// The grid's widget index: a knob comes first.
const GRID_WIDGET: usize = 1;
/// The lanes, top first.
const GATE: usize = 0;
const LEVEL: usize = 1;
/// The steps the grid draws across.
const ACROSS: usize = 4;

/// A tile with a knob, then a grid of a gate lane and a value lane, 4 steps
/// across, whose slot holds more steps than that.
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
        lanes: vec![lane("Gate", LaneForm::Gates), lane("Level", LaneForm::Values)],
        across: ACROSS as u8,
        steps: ACROSS as u8,
        larger: false,
        notes: crate::NoteSet::No,
        names: crate::data_view::LABEL_UNITS,
        scrolls: true,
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

/// A grid on a canvas at zoom 1, with the app's part played by the test:
/// each scroll the canvas reports is given back, as the app does.
struct Rig {
    scene: Scene,
    views: DataViews,
    selected: BTreeSet<u32>,
    state: CanvasInput,
    reduced: bool,
    /// The cell of the last "Set value…" the app asked for, which every
    /// model after it keeps asking for, as the app does, so it is not a
    /// new request.
    request: Option<(usize, usize)>,
    /// Each grid's current cell, kept from the canvas's reports, as the
    /// app keeps it.
    current: crate::CurrentCells,
}

impl Rig {
    /// The grid with `steps` drawn in each lane, all gates off and values
    /// at 0.5, its tile selected.
    fn new(steps: usize) -> Self {
        Self::with_lanes(steps, steps)
    }

    /// The grid with `gate` steps drawn in the gate lane and `level` in
    /// the level lane.
    fn with_lanes(gate: usize, level: usize) -> Self {
        let mut views = DataViews::default();
        views.set(
            TILE,
            GRID_WIDGET,
            GridData {
                lanes: vec![
                    vec![GridCell::new(false, 0.0); gate],
                    vec![GridCell::new(false, 0.5); level],
                ],
                ..GridData::default()
            },
        );
        let mut rig = Self {
            scene: scene(),
            views,
            selected: BTreeSet::from([TILE]),
            state: CanvasInput::default(),
            reduced: false,
            request: None,
            current: crate::CurrentCells::default(),
        };
        // The first frame frames the patch; the camera then goes back to
        // zoom 1, so a screen point is the world point.
        rig.send(Some(Event::Redraw), None, Instant::now());
        rig.state.camera = Camera {
            origin: Point::ORIGIN,
            zoom: 1.0,
        };
        rig
    }

    /// Sends `event` with the pointer at `at`, gives back the scrolls, and
    /// returns what the canvas reported.
    fn send(&mut self, event: Option<Event>, at: Option<Point>, now: Instant) -> Vec<CanvasEvent> {
        let mut model = CanvasModel::new(&self.scene, &self.selected)
            .data(&self.views)
            .current_cells(&self.current)
            .reduced_motion(self.reduced);
        if let Some(cell) = self.request {
            model = model
                .focus_request(2, Some((TILE, GRID_WIDGET)))
                .focus_cell(Some(cell))
                .focus_typing(true);
        }
        let moment = Moment {
            pointer: at,
            bounds: Rect::new(Point::ORIGIN, Size::new(800.0, 600.0)),
            now,
        };
        let out = match &event {
            Some(event) => self.state.handle(&model, event, moment),
            None => self.state.pass(&model, moment),
        };
        drop(model);
        for event in &out.events {
            match *event {
                CanvasEvent::GridScrolled { module, widget, first } => {
                    self.views.set_first(module, widget, first);
                }
                CanvasEvent::GridCurrent {
                    module,
                    widget,
                    lane,
                    step,
                } => self.current.set(module, widget, lane, step),
                _ => {}
            }
        }
        out.events
    }

    /// A press of the left button at `at`, the pointer moving there first.
    fn press(&mut self, at: Point, now: Instant) -> Vec<CanvasEvent> {
        let mut events = self.send(Some(Event::Pointer(PointerEvent::Moved)), Some(at), now);
        events.extend(self.send(
            Some(Event::Pointer(PointerEvent::Pressed(PointerButton::Left))),
            Some(at),
            now,
        ));
        events
    }

    /// A move to `at`, with the button held or not.
    fn move_to(&mut self, at: Point, now: Instant) -> Vec<CanvasEvent> {
        self.send(Some(Event::Pointer(PointerEvent::Moved)), Some(at), now)
    }

    /// A release of the left button at `at`.
    fn release(&mut self, at: Point, now: Instant) -> Vec<CanvasEvent> {
        self.send(
            Some(Event::Pointer(PointerEvent::Released(PointerButton::Left))),
            Some(at),
            now,
        )
    }

    /// A key press, with the pointer off the grid.
    fn key(&mut self, key: Key, now: Instant) -> Vec<CanvasEvent> {
        let event = Event::Key(KeyEvent::Pressed {
            key,
            modifiers: Modifiers::NONE,
            text: None,
            repeat: false,
            code: kudelma_ui_core::Code::Other,
        });
        self.send(Some(event), Some(Point::new(700.0, 500.0)), now)
    }

    /// Shift held or let go.
    fn shift(&mut self, held: bool, now: Instant) {
        let modifiers = Modifiers {
            shift: held,
            ..Modifiers::NONE
        };
        self.send(Some(Event::Key(KeyEvent::ModifiersChanged(modifiers))), None, now);
    }

    /// A wheel or a trackpad's scroll of `delta` at `at`.
    fn wheel(&mut self, delta: ScrollDelta, at: Point, now: Instant) -> Vec<CanvasEvent> {
        self.send(Some(Event::Pointer(PointerEvent::Scrolled(delta))), Some(at), now)
    }

    /// The first step in view, as the app keeps it.
    fn first(&self) -> usize {
        self.views.first(TILE, GRID_WIDGET)
    }

    /// When a held arrow or an autoscroll next steps. The canvas wakes no
    /// later than that.
    fn deadline(&self) -> Option<Instant> {
        let model = CanvasModel::new(&self.scene, &self.selected)
            .data(&self.views)
            .reduced_motion(self.reduced);
        let due = CanvasModel::grid_due(&self.state);
        if let Some(due) = due {
            assert!(self.state.next_deadline(&model).is_some_and(|wake| wake <= due));
        }
        due
    }

    /// The grid's view, its place now, and its data.
    fn parts(&self) -> (GridView, GridPlace, GridData) {
        let model = CanvasModel::new(&self.scene, &self.selected).data(&self.views);
        let (view, place, data) = model.grid_parts(TILE, GRID_WIDGET).unwrap();
        (view.clone(), place, data.clone())
    }

    /// The scrollbar's parts, where it is now.
    fn bar(&self) -> BarParts {
        let (view, place, data) = self.parts();
        let scroll = &DARK.chrome.scroll;
        view.bar_parts(place, &data, scroll.width, scroll.min_thumb)
            .expect("a grid with somewhere to scroll draws its bar")
    }

    /// The centre of the cell at `lane` and `step`, which must be in view.
    fn cell(&self, lane: usize, step: usize) -> Point {
        let (view, place, _) = self.parts();
        view.cell_rect(place, lane, step).center()
    }

    /// A point `by` cells to the right of the last column, or to the left
    /// of the first when negative, in lane `lane`'s row.
    fn beside(&self, lane: usize, by: f32) -> Point {
        let (view, place, _) = self.parts();
        let side = f32::from(crate::CELL_UNITS) * crate::scene::GRID;
        let first = view.cell_rect(place, lane, place.first);
        let x = if by < 0.0 {
            first.x + by * side
        } else {
            first.x + (ACROSS as f32 + by) * side
        };
        Point::new(x, first.center().y)
    }

    /// The cell the keyboard is on, as (lane, step, grab).
    fn on(&self) -> Option<(usize, usize, bool)> {
        self.state
            .focus
            .grid_cell()
            .map(|cell| (cell.lane, cell.step, cell.grab))
    }

    /// Opens the cell menu's "Set value…" field on `(lane, step)`, as the
    /// app asks for it: the second focus request acts.
    fn set_value(&mut self, (lane, step): (usize, usize), now: Instant) {
        for key in [1, 2] {
            let model = CanvasModel::new(&self.scene, &self.selected)
                .data(&self.views)
                .focus_request(key, Some((TILE, GRID_WIDGET)))
                .focus_cell(Some((lane, step)))
                .focus_typing(true);
            let moment = Moment {
                pointer: None,
                bounds: Rect::new(Point::ORIGIN, Size::new(800.0, 600.0)),
                now,
            };
            let _ = self.state.handle(&model, &Event::Redraw, moment);
        }
        self.request = Some((lane, step));
        assert_eq!(self.field(), Some((lane, step)), "the field is open");
    }

    /// The cell of the open "Set value…" field.
    fn field(&self) -> Option<(usize, usize)> {
        self.state.focus.typed().and_then(|field| field.cell)
    }

    /// Focuses the grid from the keyboard and goes inside, on the first
    /// cell.
    fn enter(&mut self, now: Instant) {
        self.state.focus.set(TILE, GRID_WIDGET, true);
        self.key(Key::Enter, now);
        assert_eq!(self.on(), Some((GATE, 0, false)));
    }
}

/// The scrolls among `events`, as the first step each showed.
fn scrolls(events: &[CanvasEvent]) -> Vec<usize> {
    events
        .iter()
        .filter_map(|event| match *event {
            CanvasEvent::GridScrolled {
                module: TILE,
                widget: GRID_WIDGET,
                first,
            } => Some(first),
            _ => None,
        })
        .collect()
}

/// The grid's edits among `events`.
fn edits(events: &[CanvasEvent]) -> Vec<(GridEdit, bool)> {
    events
        .iter()
        .filter_map(|event| match event {
            CanvasEvent::GridEdit { edit, moving, .. } => Some((edit.clone(), *moving)),
            _ => None,
        })
        .collect()
}

/// A step arrow moves one step a press and stops at either end; the track
/// pages by the steps across on either side of the thumb.
#[test]
fn the_arrows_step_and_the_track_pages() {
    let now = Instant::now();
    let mut rig = Rig::new(12);
    let forward = rig.bar().forward.center();
    assert_eq!(scrolls(&rig.press(forward, now)), [1]);
    rig.release(forward, now);
    let back = rig.bar().back.center();
    assert_eq!(scrolls(&rig.press(back, now)), [0]);
    rig.release(back, now);
    assert_eq!(scrolls(&rig.press(back, now)), [] as [usize; 0], "at the first step");
    rig.release(back, now);
    // The track after the thumb pages on, then back before it.
    let bar = rig.bar();
    let after = Point::new(bar.track.x + bar.track.width - 1.0, bar.track.center().y);
    assert_eq!(scrolls(&rig.press(after, now)), [ACROSS]);
    rig.release(after, now);
    let before = Point::new(rig.bar().track.x + 1.0, bar.track.center().y);
    assert_eq!(scrolls(&rig.press(before, now)), [0]);
    rig.release(before, now);
    // Paging stops at the last place the grid can show.
    for _ in 0..3 {
        rig.press(after, now);
        rig.release(after, now);
    }
    assert_eq!(rig.first(), 12 - ACROSS);
}

/// A held arrow waits 400 ms, then steps every 100 ms, through the
/// canvas's deadline, so no clock is read; the release stops it.
#[test]
fn a_held_arrow_repeats_after_a_wait() {
    let start = Instant::now();
    let mut rig = Rig::new(12);
    let forward = rig.bar().forward.center();
    rig.press(forward, start);
    assert_eq!(rig.first(), 1);
    assert_eq!(rig.deadline(), Some(start + ARROW_WAIT));
    rig.send(None, Some(forward), start + ARROW_WAIT - Duration::from_millis(1));
    assert_eq!(rig.first(), 1, "not before the wait");
    let at = start + ARROW_WAIT;
    assert_eq!(scrolls(&rig.send(None, Some(forward), at)), [2]);
    assert_eq!(rig.deadline(), Some(at + SCROLL_STEP));
    assert_eq!(scrolls(&rig.send(None, Some(forward), at + SCROLL_STEP)), [3]);
    rig.release(forward, at + SCROLL_STEP);
    assert_eq!(rig.deadline(), None);
}

/// With reduced motion on, a held arrow still waits 400 ms, then steps
/// every 250 ms.
#[test]
fn a_held_arrow_repeats_at_the_reduced_step() {
    let start = Instant::now();
    let mut rig = Rig::new(12);
    rig.reduced = true;
    let forward = rig.bar().forward.center();
    rig.press(forward, start);
    let at = start + ARROW_WAIT;
    assert_eq!(scrolls(&rig.send(None, Some(forward), at)), [2]);
    assert_eq!(rig.deadline(), Some(at + REDUCED_SCROLL_STEP));
    rig.send(None, Some(forward), at + SCROLL_STEP);
    assert_eq!(rig.first(), 2, "not at the full-motion step");
    assert_eq!(scrolls(&rig.send(None, Some(forward), at + REDUCED_SCROLL_STEP)), [3]);
}

/// The thumb drags the view in proportion: across the whole track's room
/// is from the first step to the last place.
#[test]
fn the_thumb_drags_in_proportion() {
    let now = Instant::now();
    let mut rig = Rig::new(12);
    let bar = rig.bar();
    let grip = bar.thumb.center();
    let room = bar.track.width - bar.thumb.width;
    assert!(
        scrolls(&rig.press(grip, now)).is_empty(),
        "a press on the thumb scrolls nothing"
    );
    assert_eq!(scrolls(&rig.move_to(grip + Vector::new(room, 0.0), now)), [12 - ACROSS]);
    assert_eq!(scrolls(&rig.move_to(grip + Vector::new(room / 2.0, 0.0), now)), [4]);
    assert_eq!(scrolls(&rig.move_to(grip - Vector::new(room, 0.0), now)), [0]);
    rig.release(grip, now);
}

/// Shift and the wheel over the grid scrolls it a step a notch, and a
/// trackpad's pixels add up to a cell's width a step, on either axis.
/// Without Shift the wheel zooms the canvas, as before.
#[test]
fn shift_and_the_wheel_scrolls_the_steps() {
    let now = Instant::now();
    let mut rig = Rig::new(12);
    let over = rig.cell(GATE, 1);
    rig.shift(true, now);
    assert_eq!(
        scrolls(&rig.wheel(ScrollDelta::Lines { x: 0.0, y: -1.0 }, over, now)),
        [1]
    );
    assert_eq!(
        scrolls(&rig.wheel(ScrollDelta::Lines { x: 0.0, y: 1.0 }, over, now)),
        [0]
    );
    let side = f32::from(crate::CELL_UNITS) * crate::scene::GRID;
    let half = ScrollDelta::Pixels { x: 0.0, y: -side / 2.0 };
    assert!(scrolls(&rig.wheel(half, over, now)).is_empty(), "half a cell");
    assert_eq!(scrolls(&rig.wheel(half, over, now)), [1], "a whole cell");
    // A sideways wheel or swipe goes the same way: a negative x reveals
    // what is to the right, as a negative y reveals what is below.
    assert_eq!(
        scrolls(&rig.wheel(ScrollDelta::Lines { x: -1.0, y: 0.0 }, over, now)),
        [2]
    );
    assert_eq!(
        scrolls(&rig.wheel(ScrollDelta::Pixels { x: -side, y: 0.0 }, over, now)),
        [3]
    );
    assert_eq!(
        scrolls(&rig.wheel(ScrollDelta::Lines { x: 1.0, y: 0.0 }, over, now)),
        [2]
    );
    assert_eq!(rig.state.camera.zoom, 1.0, "the canvas did not zoom");
    rig.shift(false, now);
    assert!(scrolls(&rig.wheel(ScrollDelta::Lines { x: 0.0, y: -1.0 }, over, now)).is_empty());
    assert_ne!(rig.state.camera.zoom, 1.0, "the wheel zooms without Shift");
}

/// Over a grid whose steps all fit, Shift and the wheel go on to the
/// canvas exactly as they did before scrolling existed.
#[test]
fn shift_and_the_wheel_fall_through_where_nothing_scrolls() {
    let now = Instant::now();
    let mut rig = Rig::new(ACROSS);
    let mut plain = Rig::new(ACROSS);
    let over = rig.cell(GATE, 1);
    rig.shift(true, now);
    plain.shift(true, now);
    let wheel = ScrollDelta::Lines { x: 0.0, y: -1.0 };
    assert!(scrolls(&rig.wheel(wheel, over, now)).is_empty());
    // The same wheel away from any grid moves the camera the same way.
    plain.wheel(wheel, Point::new(700.0, 500.0), now);
    assert_ne!(rig.state.camera.zoom, 1.0);
    assert_eq!(rig.state.camera.zoom, plain.state.camera.zoom);
}

/// A paint held past the last column scrolls one step every 100 ms and
/// paints the cell now at the edge; it does not start on the last visible
/// cell, and it stops when the pointer comes back and on release.
#[test]
fn autoscroll_starts_outside_the_cells_and_paints() {
    let start = Instant::now();
    let mut rig = Rig::new(12);
    let last = rig.cell(GATE, ACROSS - 1);
    rig.press(last, start);
    assert_eq!(rig.deadline(), None, "on the last visible cell");
    let out = rig.beside(GATE, 1.0);
    rig.move_to(out, start);
    let due = start + SCROLL_STEP;
    assert_eq!(rig.deadline(), Some(due));
    let events = rig.send(None, Some(out), due);
    assert_eq!(scrolls(&events), [1]);
    assert_eq!(
        edits(&events),
        [(
            GridEdit::Set {
                lane: GATE,
                steps: ACROSS - 1..=ACROSS,
                on: true,
            },
            true
        )]
    );
    assert_eq!(rig.deadline(), Some(due + SCROLL_STEP));
    // A pointer that comes back stops it.
    let back = rig.cell(GATE, 2);
    rig.move_to(back, due);
    assert_eq!(rig.deadline(), None);
    // Out again, then the release stops it.
    let out = rig.beside(GATE, 1.0);
    rig.move_to(out, due);
    assert!(rig.deadline().is_some());
    rig.release(out, due);
    assert_eq!(rig.deadline(), None);
}

/// A paint held before the first column scrolls back, and Escape stops it.
#[test]
fn autoscroll_runs_back_and_escape_stops_it() {
    let start = Instant::now();
    let mut rig = Rig::new(12);
    rig.views.set_first(TILE, GRID_WIDGET, 4);
    let first = rig.cell(GATE, 4);
    rig.press(first, start);
    let out = rig.beside(GATE, -1.0);
    rig.move_to(out, start);
    assert_eq!(scrolls(&rig.send(None, Some(out), start + SCROLL_STEP)), [3]);
    rig.key(Key::Escape, start + SCROLL_STEP);
    assert_eq!(rig.deadline(), None);
}

/// With reduced motion on, autoscroll steps every 250 ms.
#[test]
fn autoscroll_steps_at_the_reduced_step() {
    let start = Instant::now();
    let mut rig = Rig::new(12);
    rig.reduced = true;
    rig.press(rig.cell(GATE, ACROSS - 1), start);
    let out = rig.beside(GATE, 1.0);
    rig.move_to(out, start);
    assert_eq!(rig.deadline(), Some(start + REDUCED_SCROLL_STEP));
    rig.send(None, Some(out), start + SCROLL_STEP);
    assert_eq!(rig.first(), 0);
    assert_eq!(scrolls(&rig.send(None, Some(out), start + REDUCED_SCROLL_STEP)), [1]);
}

/// A key that moves the keyboard's cell out of view scrolls the least that
/// shows it, with no easing: End to the last step, Home back.
#[test]
fn a_key_move_scrolls_to_the_focus() {
    let now = Instant::now();
    let mut rig = Rig::new(12);
    rig.enter(now);
    assert_eq!(scrolls(&rig.key(Key::End, now)), [12 - ACROSS]);
    assert_eq!(rig.on(), Some((GATE, 11, false)));
    assert_eq!(scrolls(&rig.key(Key::Left, now)), [] as [usize; 0], "still in view");
    assert_eq!(scrolls(&rig.key(Key::Home, now)), [0]);
    for _ in 0..ACROSS {
        rig.key(Key::Right, now);
    }
    assert_eq!(rig.first(), 1, "one step at a time");
}

/// A pointer's scroll that takes the keyboard's cell out of view moves it
/// to the nearest cell in view in its lane, and it stays there when the
/// scroll brings its old cell back into view. A press on the bar, as on a
/// cell, takes the keyboard's focus off the grid, so the wheel is the
/// pointer's scroll that meets a focused cell.
#[test]
fn a_pointer_scroll_keeps_the_cell_in_view() {
    let now = Instant::now();
    let mut rig = Rig::new(12);
    rig.enter(now);
    let over = rig.cell(LEVEL, 2);
    rig.shift(true, now);
    let notch = |down: bool| ScrollDelta::Lines {
        x: 0.0,
        y: if down { -1.0 } else { 1.0 },
    };
    rig.wheel(notch(true), over, now);
    rig.wheel(notch(true), over, now);
    assert_eq!(rig.first(), 2);
    assert_eq!(rig.on(), Some((GATE, 2, false)));
    assert_eq!(
        rig.current.get(TILE, GRID_WIDGET),
        Some((GATE, 2)),
        "the grid's current cell moves with the keys"
    );
    rig.wheel(notch(false), over, now);
    rig.wheel(notch(false), over, now);
    assert_eq!(rig.first(), 0);
    assert_eq!(rig.on(), Some((GATE, 2, false)), "the focus does not move back");
    // A press on the bar leaves the grid, as a press on a cell does.
    let forward = rig.bar().forward.center();
    rig.press(forward, now);
    assert_eq!(rig.on(), None);
}

/// A grab on a cell that a pointer's scroll takes out of view lets go, and
/// the canvas says so after the focus moves.
#[test]
fn a_pointer_scroll_lets_go_of_a_grab() {
    let now = Instant::now();
    let mut rig = Rig::new(12);
    rig.enter(now);
    rig.key(Key::Down, now);
    rig.key(Key::Enter, now);
    assert_eq!(rig.on(), Some((LEVEL, 0, true)));
    rig.shift(true, now);
    let events = rig.wheel(ScrollDelta::Lines { x: 0.0, y: -1.0 }, rig.cell(GATE, 2), now);
    assert_eq!(rig.on(), Some((LEVEL, 1, false)));
    assert!(events.contains(&CanvasEvent::GridLetGo));
    let focus = events
        .iter()
        .position(|event| matches!(event, CanvasEvent::CellFocused(_)));
    let said = events.iter().position(|event| *event == CanvasEvent::GridLetGo);
    assert!(focus < said, "the let-go is said after the focus moves: {events:?}");
}

/// A screen reader's scroll moves the view under a cell that stayed: the
/// cell comes along to the nearest cell in view, as after a pointer's.
#[test]
fn a_scroll_from_the_app_brings_the_cell_along() {
    let now = Instant::now();
    let mut rig = Rig::new(12);
    rig.enter(now);
    rig.views.set_first(TILE, GRID_WIDGET, 6);
    assert!(
        scrolls(&rig.send(Some(Event::Redraw), None, now)).is_empty(),
        "the view stays"
    );
    assert_eq!(rig.on(), Some((GATE, 6, false)));
}

/// The scrollbar row and the thumb say what the grid's cells are.
#[test]
fn the_scrollbar_names_its_partials() {
    let mut rig = Rig::new(12);
    let mut data = rig.views.grid(TILE, GRID_WIDGET).unwrap().clone();
    data.unit = crate::GridUnit::Partial;
    rig.views.set(TILE, GRID_WIDGET, data);
    let model = CanvasModel::new(&rig.scene, &rig.selected).data(&rig.views);
    let row = rig.parts().0.bar_row(rig.parts().1.origin).unwrap().center();
    assert_eq!(
        model.scroll_hint_at(TILE, GRID_WIDGET, row),
        Some("Shift and the wheel scrolls the partials.")
    );
    let thumb = HoverTarget::Thumb(TILE, GRID_WIDGET);
    let (words, ..) = model.hover_content(&rig.state, thumb).unwrap();
    assert_eq!(
        words,
        "Scroll to see more partials. The arrow keys reach every partial."
    );
}

/// On a grid with somewhere to scroll, each cell's hint ends with the
/// wheel's, and the scrollbar row and the column of names say it alone.
#[test]
fn the_hints_on_a_grid_that_scrolls() {
    for (hint, scrolling) in [
        (crate::GATE_HINT, GATE_SCROLL_HINT),
        (crate::VALUE_HINT, VALUE_SCROLL_HINT),
        (crate::BOTH_HINT, BOTH_SCROLL_HINT),
        (crate::CHORD_HINT, CHORD_SCROLL_HINT),
    ] {
        assert_eq!(scrolling, format!("{hint} {SCROLLS_TAIL}"));
    }
    assert_eq!(
        BOTH_SCROLL_HINT,
        "Click to flip. Drag up or down to change the value. Alt-drag to draw. Shift and the wheel scrolls."
    );
    let rig = Rig::new(12);
    let model = CanvasModel::new(&rig.scene, &rig.selected).data(&rig.views);
    let (view, place, _) = rig.parts();
    let row = view.bar_row(place.origin).unwrap().center();
    assert_eq!(
        model.scroll_hint_at(TILE, GRID_WIDGET, row),
        Some("Shift and the wheel scrolls the steps.")
    );
    assert_eq!(model.scroll_hint_at(TILE, GRID_WIDGET, rig.cell(GATE, 0)), None);
    let short = Rig::new(ACROSS);
    let model = CanvasModel::new(&short.scene, &short.selected).data(&short.views);
    assert_eq!(model.scroll_hint_at(TILE, GRID_WIDGET, row), None, "nowhere to scroll");
}

/// An open "Set value…" field stands for its cell: a scroll that hides the
/// cell closes it, and the keys come to the nearest cell in view, from the
/// wheel and from a screen reader's scroll alike.
#[test]
fn a_scroll_that_hides_an_open_field_closes_it() {
    let now = Instant::now();
    let mut rig = Rig::new(12);
    rig.set_value((LEVEL, 0), now);
    rig.shift(true, now);
    rig.wheel(ScrollDelta::Lines { x: 0.0, y: -1.0 }, rig.cell(GATE, 1), now);
    assert_eq!(rig.first(), 1);
    assert_eq!(rig.field(), None, "the wheel closed the field");
    assert_eq!(rig.on(), Some((LEVEL, 1, false)));
    let mut rig = Rig::new(12);
    rig.set_value((LEVEL, 2), now);
    rig.views.set_first(TILE, GRID_WIDGET, 6);
    rig.send(Some(Event::Redraw), None, now);
    assert_eq!(rig.field(), None, "the reader's scroll closed the field");
    assert_eq!(rig.on(), Some((LEVEL, 6, false)));
    // A scroll that keeps the cell in view leaves the field open.
    let mut rig = Rig::new(12);
    rig.set_value((LEVEL, 3), now);
    rig.views.set_first(TILE, GRID_WIDGET, 1);
    rig.send(Some(Event::Redraw), None, now);
    assert_eq!(rig.field(), Some((LEVEL, 3)));
}

/// A scroll past the end of a shorter lane moves the keys' cell to the
/// nearest cell in view in another lane: a focus, a grab that lets go, and
/// an open field alike (panel-widgets.md, Step grid, Scrolling).
#[test]
fn a_lane_scrolled_out_of_view_hands_its_cell_to_another() {
    let now = Instant::now();
    let to_level_end = |rig: &mut Rig| {
        rig.enter(now);
        rig.key(Key::Down, now);
        rig.key(Key::End, now);
        assert_eq!(rig.on(), Some((LEVEL, 5, false)));
        assert_eq!(rig.first(), 2);
    };
    // A focus.
    let mut rig = Rig::with_lanes(12, 6);
    to_level_end(&mut rig);
    rig.shift(true, now);
    rig.wheel(ScrollDelta::Lines { x: 0.0, y: -4.0 }, rig.cell(GATE, 3), now);
    assert_eq!(rig.first(), 6, "the level lane has no cell in view");
    assert_eq!(rig.on(), Some((GATE, 6, false)));
    assert_eq!(rig.current.get(TILE, GRID_WIDGET), Some((GATE, 6)));
    // A grab lets go.
    let mut rig = Rig::with_lanes(12, 6);
    to_level_end(&mut rig);
    rig.key(Key::Enter, now);
    assert_eq!(rig.on(), Some((LEVEL, 5, true)));
    rig.views.set_first(TILE, GRID_WIDGET, 8);
    let events = rig.send(Some(Event::Redraw), None, now);
    assert_eq!(rig.on(), Some((GATE, 8, false)));
    assert!(events.contains(&CanvasEvent::GridLetGo));
    // An open field closes.
    let mut rig = Rig::with_lanes(12, 6);
    rig.set_value((LEVEL, 3), now);
    rig.views.set_first(TILE, GRID_WIDGET, 7);
    rig.send(Some(Event::Redraw), None, now);
    assert_eq!(rig.field(), None);
    assert_eq!(rig.on(), Some((GATE, 7, false)));
}

/// A paint on a scrolled grid reaches the steps in view past the number
/// the grid draws across, and not only the first of them.
#[test]
fn a_paint_on_a_scrolled_grid_reaches_every_step_in_view() {
    let now = Instant::now();
    let mut rig = Rig::new(12);
    rig.views.set_first(TILE, GRID_WIDGET, 6);
    let (from, to) = (rig.cell(GATE, 7), rig.cell(GATE, 9));
    let mut events = rig.press(from, now);
    events.extend(rig.move_to(to, now));
    events.extend(rig.release(to, now));
    let painted: BTreeSet<usize> = (edits(&events).iter())
        .filter_map(|(edit, _)| match edit {
            GridEdit::Set { steps, .. } => Some(steps.clone()),
            _ => None,
        })
        .flatten()
        .collect();
    assert_eq!(painted, BTreeSet::from([7, 8, 9]));
}

/// In the larger view a grid of one lane wraps into blocks, so Up and Down
/// move 16 steps, to the cell seen over or under, and stay put where there
/// is none; with two lanes they move between the lanes.
#[test]
fn up_and_down_on_one_lane_move_a_block() {
    let now = Instant::now();
    let larger = |lanes: usize| {
        let mut rig = Rig::new(40);
        let mut tile = rig.scene.modules()[0].clone();
        if let WidgetViewKind::Grid(view) = &mut tile.panel.widgets[GRID_WIDGET].kind {
            view.lanes.truncate(lanes);
            view.steps = 40;
            **view = view.enlarged();
        }
        rig.scene = Scene::new(vec![tile], Vec::new());
        rig.enter(now);
        rig
    };
    let mut rig = larger(1);
    let mut after = |key: Key| {
        rig.key(key, now);
        rig.on().expect("the keys stay inside").1
    };
    assert_eq!(after(Key::Up), 0, "nothing over the first block");
    assert_eq!(after(Key::Down), 16);
    for _ in 0..8 {
        after(Key::Right);
    }
    assert_eq!(after(Key::Down), 24, "no step 40 in the short last block");
    assert_eq!(after(Key::Up), 8);
    let mut rig = larger(2);
    rig.key(Key::Down, now);
    assert_eq!(rig.on(), Some((LEVEL, 0, false)));
}

/// On a grid of one lane that scrolls, the expand mark's press area reaches
/// over the scrollbar's forward arrow: the arrow wins there, and the mark
/// opens the larger view on its own row.
#[test]
fn the_scrollbar_wins_over_the_expand_mark() {
    let now = Instant::now();
    let mut rig = Rig::new(40);
    let mut tile = rig.scene.modules()[0].clone();
    if let WidgetViewKind::Grid(view) = &mut tile.panel.widgets[GRID_WIDGET].kind {
        view.lanes.truncate(1);
    }
    let rect = tile.widget_bounds(GRID_WIDGET).expect("drawn");
    rig.scene = Scene::new(vec![tile], Vec::new());
    let (view, ..) = rig.parts();
    let target = view.expand_target(rect, &kudelma_style::DARK).expect("a mark");
    let arrow = rig.bar().forward;
    let both = Point::new(target.center_x(), arrow.y + arrow.height - 1.0);
    assert!(
        target.contains(both) && arrow.contains(both),
        "{target:?} over {arrow:?}"
    );
    let opens = |events: &[CanvasEvent]| events.iter().any(|e| matches!(e, CanvasEvent::OpenLarger { .. }));
    let mut events = rig.press(both, now);
    events.extend(rig.release(both, now));
    assert_eq!(scrolls(&events), [1]);
    assert!(!opens(&events));
    let mut events = rig.press(target.center(), now);
    events.extend(rig.release(target.center(), now));
    assert!(scrolls(&events).is_empty() && opens(&events));
}
