//! Tests for the shell's steps that need no window: each runs on a plain
//! runtime with test layers, as the event loop calls it.

use super::*;
use crate::app::{Context, WindowSpec};
use crate::effect::Effects;
use crate::event::WindowState;
use crate::headless::Headless;
use crate::shell::Frame;
use crate::shell::pacing::Redraw;
use crate::view::View;
use kudelma_ui_core::{Event, PointerButton, PointerEvent, Size};
use std::sync::Arc;
use std::time::Instant;

/// An app that counts its messages and quits on `0`.
#[derive(Default)]
struct Counter {
    /// The messages it has had.
    seen: Vec<u32>,
}

impl App for Counter {
    fn hint_style(&self) -> crate::HintStyle {
        crate::app::tests::hint_style()
    }

    type Message = u32;

    fn update(&mut self, message: u32, _cx: &Context<'_, u32>) -> Effects<u32> {
        self.seen.push(message);
        if message == 0 { Effects::quit() } else { Effects::none() }
    }

    fn view(&self, _view: &mut View) {}

    fn window(&self) -> WindowSpec {
        WindowSpec {
            title: "steps".to_string(),
            min_size: None,
        }
    }
}

/// A runtime holding a [`Counter`], in a window 320 by 200.
fn runtime() -> Runtime<Counter> {
    Runtime::new(
        Counter::default(),
        WindowState::new(Size::new(320.0, 200.0)),
        Arc::new(|| {}),
    )
}

/// Layers that draw nothing and give the report they hold, recording what
/// they were shown.
#[derive(Default)]
struct Recorder {
    /// What the next report says.
    next: Report,
    /// The window size each call saw.
    seen: Vec<Size>,
}

impl Layers<Counter> for Recorder {
    fn draw(&mut self, _parts: Parts<'_, Counter>, _frame: &Frame<'_>) {}

    fn report(&mut self, parts: Parts<'_, Counter>) -> Report {
        self.seen.push(parts.window.size);
        std::mem::take(&mut self.next)
    }
}

/// A scripted pointer move, with or without a place of its own.
fn scripted(at: Option<Point>) -> ScriptedInput {
    ScriptedInput {
        event: Event::Pointer(PointerEvent::Moved),
        at,
    }
}

/// `with_parts` hands the layers the runtime's app, window, and a waker
/// that reaches the app.
#[test]
fn the_parts_are_the_runtimes() {
    let mut runtime = runtime();
    let waker = with_parts(&mut runtime, |parts| {
        assert_eq!(parts.window, WindowState::new(Size::new(320.0, 200.0)));
        assert!(parts.app.seen.is_empty());
        parts.waker.clone()
    });
    waker.send(7);
    runtime.handle(DriverEvent::Woken, Instant::now(), &mut Headless::default());
    let (app, _) = runtime.parts();
    assert_eq!(app.seen, [7], "the parts' waker reaches the app");
}

/// The runtime's field sets its area, and a moved caret sets it again;
/// when the field lets go, the input method turns off, so the window
/// never keeps a field's area. Nothing is set again while nothing changed.
#[test]
fn the_input_method_follows_the_runtimes_field() {
    let area = |x: f32| Ime::On {
        area: kudelma_ui_core::Rect::new(Point::new(x, 0.0), Size::new(10.0, 18.0)),
    };
    let mut applied = None;
    assert_eq!(to_apply(&mut applied, area(5.0)), Some(area(5.0)));
    assert_eq!(to_apply(&mut applied, area(5.0)), None, "nothing changed");
    assert_eq!(to_apply(&mut applied, area(12.0)), Some(area(12.0)));
    assert_eq!(to_apply(&mut applied, Ime::Off), Some(Ime::Off));
    assert_eq!(to_apply(&mut applied, Ime::Off), None);
}

/// A shape already shown is not set again, and the first one always is.
#[test]
fn a_shape_is_set_only_when_it_changes() {
    let mut applied = None;
    assert_eq!(to_apply(&mut applied, Cursor::Default), Some(Cursor::Default));
    assert_eq!(to_apply(&mut applied, Cursor::Grab), Some(Cursor::Grab));
    assert_eq!(to_apply(&mut applied, Cursor::Grab), None);
}

/// The first report sets the arrow and turns the input method off, since
/// the runtime asks for neither; the next sets nothing, as nothing changed.
/// The layers see the runtime's window, and nothing ends the loop.
#[test]
fn a_report_sets_the_window_once() {
    let (mut runtime, mut layers) = (runtime(), Recorder::default());
    let (mut steps, mut pacing) = (Steps::default(), Pacing::default());
    let first = steps.report(&mut runtime, &mut layers, &mut pacing, false);
    assert_eq!(
        first,
        WindowCalls {
            cursor: Some(Cursor::Default),
            ime: Some(Ime::Off),
            redraw: false,
            exit: false,
        }
    );
    let second = steps.report(&mut runtime, &mut layers, &mut pacing, false);
    assert_eq!((second.cursor, second.ime), (None, None), "nothing changed");
    assert_eq!(layers.seen, [Size::new(320.0, 200.0); 2]);
}

/// The layers' frame is asked for once until it begins, and their input
/// waits in order for the turns after the report.
#[test]
fn a_report_asks_for_a_frame_and_keeps_the_input() {
    let (mut runtime, mut layers) = (runtime(), Recorder::default());
    let (mut steps, mut pacing) = (Steps::default(), Pacing::default());
    let at = Point::new(4.0, 5.0);
    layers.next = Report {
        redraw: Redraw::NextFrame,
        input: vec![scripted_at(at), scripted_at(Point::new(6.0, 7.0))],
    };
    assert!(steps.report(&mut runtime, &mut layers, &mut pacing, false).redraw);
    assert_eq!(steps.scripted.len(), 2);
    assert_eq!(steps.scripted[0].at, Some(at), "in order");
    layers.next.redraw = Redraw::NextFrame;
    let again = steps.report(&mut runtime, &mut layers, &mut pacing, false);
    assert!(!again.redraw, "one ask until the frame begins");
}

/// A scripted step at `at`.
fn scripted_at(at: Point) -> ScriptedInput {
    scripted(Some(at))
}

/// The loop ends once the driver was told to quit, or once the app quit.
#[test]
fn a_report_ends_the_loop_once_the_app_quits() {
    let (mut runtime, mut layers) = (runtime(), Recorder::default());
    let (mut steps, mut pacing) = (Steps::default(), Pacing::default());
    assert!(steps.report(&mut runtime, &mut layers, &mut pacing, true).exit);
    assert!(!steps.report(&mut runtime, &mut layers, &mut pacing, false).exit);
    runtime.waker().send(0);
    runtime.handle(DriverEvent::Woken, Instant::now(), &mut Headless::default());
    assert!(runtime.exited());
    assert!(steps.report(&mut runtime, &mut layers, &mut pacing, false).exit);
}

/// Scripted input comes out in order, at its own place or at the window's
/// pointer, and none comes once the app quit.
#[test]
fn scripted_input_runs_in_order_at_its_place() {
    let (own, held) = (Point::new(1.0, 2.0), Point::new(9.0, 9.0));
    let mut steps = Steps {
        scripted: VecDeque::from([scripted(Some(own)), scripted(None), scripted(None)]),
        ..Steps::default()
    };
    let pointer_of = |event: Option<DriverEvent>| match event {
        Some(DriverEvent::Input { pointer, .. }) => pointer,
        other => panic!("not an input: {other:?}"),
    };
    assert_eq!(pointer_of(steps.next_scripted(false, Some(held))), Some(own));
    assert_eq!(pointer_of(steps.next_scripted(false, Some(held))), Some(held));
    assert!(steps.next_scripted(true, Some(held)).is_none(), "the app quit");
    assert_eq!(steps.scripted.len(), 1, "what waits stays");
    assert_eq!(pointer_of(steps.next_scripted(false, None)), None);
    assert!(steps.next_scripted(false, None).is_none(), "nothing waits");
}

/// What the gate test records: the turns run, and how often the gate was
/// asked, with what it answers next.
#[derive(Default)]
struct Gated {
    /// The answers the gate gives, in order; then `Pass`.
    answers: VecDeque<Gate>,
    /// How many times the gate was asked.
    asked: usize,
    /// Each turn's event, and its pointer for input.
    turns: Vec<(String, Option<Point>)>,
}

/// The name of a turn's event, for the record.
fn name(event: &DriverEvent) -> String {
    match event {
        DriverEvent::Input {
            event: Event::Pointer(PointerEvent::Pressed(_)),
            ..
        } => "press".into(),
        DriverEvent::Input { .. } => "input".into(),
        other => format!("{other:?}"),
    }
}

/// Runs `events` through [`gated_turns`] with the window's pointer at
/// `held`.
fn gate(cx: &mut Gated, events: Vec<DriverEvent>, held: Point) {
    gated_turns(
        events,
        Some(held),
        cx,
        |cx, _, _| {
            cx.asked += 1;
            cx.answers.pop_front().unwrap_or(Gate::Pass)
        },
        |cx, event| {
            let pointer = match &event {
                DriverEvent::Input { pointer, .. } => *pointer,
                _ => None,
            };
            cx.turns.push((name(&event), pointer));
        },
    );
}

/// A press: a pointer event, so the gate is asked.
fn press(at: Point) -> DriverEvent {
    DriverEvent::Input {
        event: Event::Pointer(PointerEvent::Pressed(PointerButton::Left)),
        pointer: Some(at),
    }
}

/// A pointer event the gate passes runs its turn; one it holds runs none;
/// an event that is not the pointer's never asks.
#[test]
fn the_gate_passes_or_holds_a_pointer_event() {
    let at = Point::new(3.0, 3.0);
    let mut cx = Gated {
        answers: VecDeque::from([Gate::Hold]),
        ..Gated::default()
    };
    gate(&mut cx, vec![press(at), press(at), DriverEvent::Woken], at);
    assert_eq!(cx.asked, 2, "only the presses ask");
    assert_eq!(
        cx.turns,
        [("press".to_string(), Some(at)), ("Woken".to_string(), None)],
        "the held press ran no turn"
    );
}

/// The gate's `After` input runs first, one turn each, at its own place or
/// the window's pointer; then the gate is asked again, and the real event
/// runs once it passes.
#[test]
fn the_layers_input_runs_before_the_event_it_holds() {
    let (own, held, at) = (Point::new(1.0, 1.0), Point::new(8.0, 8.0), Point::new(3.0, 3.0));
    let mut cx = Gated {
        answers: VecDeque::from([Gate::After(vec![scripted(Some(own)), scripted(None)]), Gate::Pass]),
        ..Gated::default()
    };
    gate(&mut cx, vec![press(at)], held);
    assert_eq!(cx.asked, 2, "asked again after the input");
    assert_eq!(
        cx.turns,
        [
            ("input".to_string(), Some(own)),
            ("input".to_string(), Some(held)),
            ("press".to_string(), Some(at)),
        ]
    );
}

/// Layers that keep every default: they only draw.
struct Plain;

impl Layers<Counter> for Plain {
    fn draw(&mut self, _parts: Parts<'_, Counter>, _frame: &Frame<'_>) {}
}

/// By default the layers hear a window event and do nothing, pass every
/// pointer event, and report nothing, so the window is the runtime's alone.
#[test]
fn layers_that_keep_the_defaults_change_nothing() {
    let mut runtime = runtime();
    let mut layers = Plain;
    with_parts(&mut runtime, |parts| {
        layers.window_event(parts, &winit::event::WindowEvent::Focused(true));
    });
    let event = Event::Pointer(PointerEvent::Moved);
    let gate = with_parts(&mut runtime, |parts| layers.pointer_gate(parts, &event, None));
    assert_eq!(gate, Gate::Pass);
    let report = with_parts(&mut runtime, |parts| layers.report(parts));
    assert_eq!(report, Report::default());
}

/// `settle` runs the turns that waiting messages need after the first,
/// and keeps the first turn's draw.
#[test]
fn settling_runs_the_waiting_turns_and_keeps_the_draw() {
    let mut runtime = runtime();
    runtime.waker().send(5);
    let next = crate::shell::settle(&mut runtime, &mut Headless::default(), |_, _| crate::runtime::Next {
        draw: true,
        again: true,
        frames: false,
        deadline: None,
    });
    assert!(next.draw, "the first turn's draw stays");
    assert!(!next.again, "nothing waits after");
    let (app, _) = runtime.parts();
    assert_eq!(app.seen, [5]);
}

/// Once the app quits, `settle` runs no more turns, even with messages
/// waiting.
#[test]
fn settling_stops_once_the_app_quits() {
    let mut runtime = runtime();
    let next = crate::shell::settle(&mut runtime, &mut Headless::default(), |runtime, driver| {
        runtime.waker().send(0);
        let first = runtime.handle(DriverEvent::Woken, Instant::now(), driver);
        runtime.waker().send(9);
        crate::runtime::Next { again: true, ..first }
    });
    assert!(next.again, "the quit left the rest waiting");
    let (app, _) = runtime.parts();
    assert_eq!(app.seen, [0], "nothing ran after the quit");
}

/// The gate step asks the layers, with the runtime's parts.
#[test]
fn the_gate_step_asks_the_layers() {
    let mut runtime = runtime();
    let event = Event::Pointer(PointerEvent::Moved);
    assert_eq!(
        super::gate(&mut runtime, &mut Plain, &event, Some(Point::new(1.0, 1.0))),
        Gate::Pass
    );
}

/// The window has the app's title, the size it was asked for, and the
/// app's smallest size, and it starts hidden.
#[test]
fn the_window_starts_hidden_at_its_size() {
    let spec = WindowSpec {
        title: "Kudelma".to_string(),
        min_size: Some(Size::new(400.0, 300.0)),
    };
    let made = attributes(&spec, Size::new(1280.0, 800.0), None);
    assert_eq!(made.title, "Kudelma");
    assert!(!made.visible);
    assert_eq!(made.inner_size, Some(LogicalSize::new(1280.0, 800.0).into()));
    assert_eq!(made.min_inner_size, Some(LogicalSize::new(400.0, 300.0).into()));
    let plain = WindowSpec { min_size: None, ..spec };
    assert_eq!(attributes(&plain, Size::new(10.0, 10.0), None).min_inner_size, None);
}

/// On Linux the window carries the app's ID. winit keeps it private, so
/// this reads its debug text; the release workflow checks the real window
/// (`scripts/check-linux-install.sh`).
#[cfg(target_os = "linux")]
#[test]
fn the_window_carries_the_app_id_on_linux() {
    let text = |id| format!("{:?}", attributes(&WindowSpec::default(), Size::new(10.0, 10.0), id));
    assert!(text(Some("org.example.app")).contains("org.example.app"));
    assert!(!text(None).contains("org.example.app"));
}

/// A frame the system asks for starts with `RedrawRequested`, an animation
/// frame with `Frame`, and one the shell asked for with no turn at all.
#[test]
fn each_kind_of_frame_starts_with_its_turn() {
    assert!(frame_event(FrameKind::Asked).is_none());
    assert!(matches!(frame_event(FrameKind::Animation), Some(DriverEvent::Frame)));
    assert!(matches!(
        frame_event(FrameKind::System),
        Some(DriverEvent::RedrawRequested)
    ));
}

/// The loop sleeps, waits until a moment, or polls, as the pacing says.
#[test]
fn the_loop_waits_as_the_pacing_says() {
    let at = Instant::now();
    assert_eq!(control_flow(Wait::Sleep), ControlFlow::Wait);
    assert_eq!(control_flow(Wait::Until(at)), ControlFlow::WaitUntil(at));
    assert_eq!(control_flow(Wait::Poll), ControlFlow::Poll);
}

/// While a lost device waits for its next try, the loop wakes for it: a
/// sleep becomes a wait until the try, a nearer deadline still comes
/// first, and polling stays polling.
#[test]
fn the_loop_wakes_for_a_retry() {
    let now = std::time::Instant::now();
    let try_at = now + std::time::Duration::from_secs(2);
    let sooner = now + std::time::Duration::from_secs(1);
    assert_eq!(wait_for_retry(Wait::Sleep, Some(try_at)), Wait::Until(try_at));
    assert_eq!(wait_for_retry(Wait::Until(sooner), Some(try_at)), Wait::Until(sooner));
    assert_eq!(
        wait_for_retry(Wait::Until(try_at + std::time::Duration::from_secs(1)), Some(try_at)),
        Wait::Until(try_at)
    );
    assert_eq!(wait_for_retry(Wait::Poll, Some(try_at)), Wait::Poll);
    assert_eq!(wait_for_retry(Wait::Sleep, None), Wait::Sleep);
}
