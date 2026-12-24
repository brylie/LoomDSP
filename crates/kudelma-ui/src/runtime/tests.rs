//! The runtime's turn, one test per rule of ui-layer.md, section 2, and
//! the redraw rules of section 3. Each test names its rule.

use super::*;
use crate::effect::{Choice, Effects};
use crate::headless::{Harness, Headless};
use crate::view::Layer;
use kudelma_ui_core::{Code, Key, KeyEvent, Modifiers, Point, Size, UiId};
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

/// The test app's messages.
#[derive(Debug, Clone, PartialEq)]
enum Msg {
    /// Adds to the count, which its panel shows.
    Add(u32),
    /// Starts two pieces of work that each add.
    Chain,
    /// Changes nothing.
    Noop,
    /// A periodic check that changes nothing shown.
    Poll,
    /// Polls every this many milliseconds from now on.
    PollEvery(u64),
    /// The window's close button.
    Close,
    /// A file dropped on the window.
    Dropped(PathBuf),
    /// Work that sends three results as it goes.
    Load,
    /// One of those results.
    Loaded(u32),
    /// Asks a question.
    Ask,
    /// The question's answer.
    Answered(Choice),
    /// Reads the clipboard.
    Paste,
    /// The clipboard's text.
    Pasted(crate::ClipboardText),
    /// Focuses the search field, selecting all of it.
    FocusSearch,
    /// Scrolls the search field into view.
    ShowSearch,
    /// Records what has focus, from the context.
    ReadFocus,
    /// Asks for a message after the next frame is shown.
    Note,
    /// That message.
    Drawn,
    /// Hands a request to something that applies it when it draws.
    Touch,
    /// Starts or stops animating.
    Spin(bool),
    /// Sets the title.
    Title(&'static str),
    /// Quits.
    Quit,
    /// Asks for `Add(1)`, `Add(2)`, and `Add(3)` on the next turn, as one
    /// batch, and for a redraw.
    Post,
}

/// An app that does what its messages say and records each one.
#[derive(Default)]
struct TestApp {
    count: u32,
    seen: Vec<Msg>,
    period: Option<Duration>,
    next_poll: Option<Instant>,
    polls: u32,
    closed: bool,
    animating: bool,
    title: &'static str,
    focus_seen: Vec<Option<UiId>>,
    times: Vec<Instant>,
}

/// The search field's ID.
fn search() -> UiId {
    UiId::panel("browser").with("search")
}

impl App for TestApp {
    fn hint_style(&self) -> crate::HintStyle {
        crate::app::tests::hint_style()
    }

    type Message = Msg;

    fn update(&mut self, message: Msg, cx: &Context<'_, Msg>) -> Effects<Msg> {
        self.seen.push(message.clone());
        self.times.push(cx.now());
        match message {
            Msg::Add(n) => self.count += n,
            Msg::Chain => return Effects::work(|| Msg::Add(1)).and(Effects::work(|| Msg::Add(2))),
            Msg::Noop | Msg::Dropped(_) | Msg::Loaded(_) | Msg::Answered(_) | Msg::Pasted(_) | Msg::Drawn => {}
            Msg::Poll => {
                self.polls += 1;
                self.next_poll = self.period.map(|period| cx.now() + period);
            }
            Msg::PollEvery(ms) => {
                self.period = Some(Duration::from_millis(ms));
                self.next_poll = self.period.map(|period| cx.now() + period);
            }
            Msg::Close => self.closed = true,
            Msg::Load => {
                return Effects::job(|waker| {
                    for n in 1..=3 {
                        waker.send(Msg::Loaded(n));
                    }
                });
            }
            Msg::Ask => {
                return Effects::ask(
                    crate::effect::Question {
                        level: crate::effect::Level::Warning,
                        title: "Unsaved".into(),
                        text: "Save first?".into(),
                        buttons: vec!["Save".into(), "Cancel".into()],
                    },
                    Msg::Answered,
                );
            }
            Msg::Paste => return Effects::clipboard_read(Msg::Pasted),
            Msg::FocusSearch => return Effects::focus_and_select_all(search()),
            Msg::ShowSearch => return Effects::scroll_into_view(search()),
            Msg::ReadFocus => self.focus_seen.push(cx.focused().cloned()),
            Msg::Note => return Effects::after_draw(Msg::Drawn),
            Msg::Touch => return Effects::redraw(),
            Msg::Spin(on) => self.animating = on,
            Msg::Title(title) => self.title = title,
            Msg::Quit => return Effects::quit(),
            Msg::Post => return Effects::next_turn([Msg::Add(1), Msg::Add(2), Msg::Add(3)]).and(Effects::redraw()),
        }
        Effects::none()
    }

    fn view(&self, view: &mut View) {
        view.panel(UiId::panel("counter"), Layer::Panels, self.count);
        view.panel(UiId::panel("closed"), Layer::Panels, self.closed);
    }

    fn window(&self) -> WindowSpec {
        WindowSpec {
            title: self.title.to_string(),
            min_size: None,
        }
    }

    fn next_deadline(&self) -> Option<Deadline<Msg>> {
        self.next_poll.map(|at| Deadline { at, message: Msg::Poll })
    }

    fn window_event(&self, event: &WindowEvent) -> Option<Msg> {
        match event {
            WindowEvent::CloseRequested => Some(Msg::Close),
            WindowEvent::FileDropped(path) => Some(Msg::Dropped(path.clone())),
            _ => None,
        }
    }

    fn animating(&self) -> bool {
        self.animating
    }

    /// A key press nothing took adds one, so a test can see a key reach the
    /// app's shortcuts.
    fn unclaimed_key(&self, key: &KeyEvent) -> Vec<Msg> {
        match key {
            KeyEvent::Pressed { .. } => vec![Msg::Add(1)],
            _ => Vec::new(),
        }
    }
}

/// A harness for the test app.
fn harness() -> Harness<TestApp> {
    Harness::new(
        TestApp::default(),
        WindowState::new(Size::new(800.0, 600.0)),
        Instant::now(),
    )
}

/// A key press event, as a driver would send it.
fn key_press() -> DriverEvent {
    DriverEvent::Input {
        event: Event::Key(KeyEvent::Pressed {
            key: Key::Character('a'),
            modifiers: Modifiers::default(),
            text: Some("a".into()),
            repeat: false,
            code: Code::Other,
        }),
        pointer: None,
    }
}

/// Section 2, rule 5: one message gives one update, and the messages its
/// effects produce wait for the next turn.
#[test]
fn one_message_gives_one_update_and_effect_messages_wait() {
    let mut runtime = Runtime::new(
        TestApp::default(),
        WindowState::new(Size::new(100.0, 100.0)),
        Arc::new(|| {}),
    );
    let mut driver = Headless::new();
    let now = Instant::now();
    runtime.waker().send(Msg::Chain);

    let next = runtime.handle(DriverEvent::Woken, now, &mut driver);
    assert_eq!(runtime.counts().updates, 1, "only Chain ran in the first turn");
    assert_eq!(runtime.app().count, 0);
    assert!(next.again, "the work's two messages wait");

    let next = runtime.handle(DriverEvent::Woken, now, &mut driver);
    assert_eq!(runtime.counts().updates, 3);
    assert_eq!(runtime.app().seen, [Msg::Chain, Msg::Add(1), Msg::Add(2)]);
    assert!(!next.again);
}

/// Section 2, rule 4: work runs inline under the headless driver, and its
/// messages arrive in order on the next turn.
#[test]
fn work_runs_inline_and_its_messages_arrive_in_order() {
    let mut harness = harness();
    let before = harness.runtime().counts().turns;
    harness.send(Msg::Load);
    assert_eq!(
        harness.app().seen,
        [Msg::Load, Msg::Loaded(1), Msg::Loaded(2), Msg::Loaded(3)]
    );
    assert_eq!(
        harness.runtime().counts().turns - before,
        2,
        "one turn for Load, one for its results"
    );
}

/// Section 2, rule 7: a message from another thread is queued, wakes the
/// loop once, and runs on the next turn.
#[test]
fn a_message_from_another_thread_wakes_the_loop_and_runs_next_turn() {
    let wakes = Arc::new(AtomicUsize::new(0));
    let counter = Arc::clone(&wakes);
    let mut runtime = Runtime::new(
        TestApp::default(),
        WindowState::new(Size::new(100.0, 100.0)),
        Arc::new(move || {
            counter.fetch_add(1, Ordering::SeqCst);
        }),
    );
    let waker = runtime.waker();
    std::thread::spawn(move || {
        waker.send(Msg::Add(5));
        waker.send(Msg::Add(6));
    })
    .join()
    .expect("the watcher ends");
    assert_eq!(wakes.load(Ordering::SeqCst), 2);

    runtime.handle(DriverEvent::Woken, Instant::now(), &mut Headless::new());
    assert_eq!(runtime.app().seen, [Msg::Add(5), Msg::Add(6)]);
}

/// Section 2, rule 8: a deadline wakes the loop and runs update, and when
/// that update changes nothing shown it costs no draw. The deadline moves
/// on from state.
#[test]
fn a_deadline_runs_update_and_costs_no_draw_when_nothing_changes() {
    let mut harness = harness();
    let start = harness.now();
    harness.send(Msg::PollEvery(250));
    assert_eq!(harness.next().deadline, Some(start + Duration::from_millis(250)));
    let draws = harness.driver().redraws();

    harness.advance(Duration::from_secs(1));
    assert_eq!(harness.app().polls, 4);
    assert_eq!(harness.driver().redraws(), draws, "polls changed nothing shown");
    assert_eq!(harness.next().deadline, Some(start + Duration::from_millis(1250)));
    let poll_times: Vec<_> = harness
        .app()
        .seen
        .iter()
        .zip(&harness.app().times)
        .filter(|(message, _)| **message == Msg::Poll)
        .map(|(_, at)| at.duration_since(start).as_millis())
        .collect();
    assert_eq!(poll_times, [250, 500, 750, 1000], "each poll ran at its own time");
}

/// Section 2, Behaviour 7: with nothing queued, no deadline, and nothing
/// animating, the loop sleeps. Animating asks for frames, and a frame
/// draws with no update.
#[test]
fn the_loop_sleeps_when_nothing_is_due_and_frames_draw_without_update() {
    let mut harness = harness();
    assert!(harness.next().sleeps());

    let next = harness.send(Msg::Spin(true));
    assert!(next.frames && !next.sleeps());
    let (updates, draws) = (harness.runtime().counts().updates, harness.driver().redraws());
    harness.step(DriverEvent::Frame);
    harness.step(DriverEvent::Frame);
    assert_eq!(harness.runtime().counts().updates, updates, "frames run no update");
    assert_eq!(harness.driver().redraws(), draws + 2);
    assert_eq!(harness.runtime().counts().frames, 2);

    assert!(harness.send(Msg::Spin(false)).sleeps());
}

/// Section 2, Behaviour 2: a close request and a dropped file become
/// messages through the app, and size, scale, and focus change the
/// runtime's window state.
#[test]
fn window_events_become_messages_or_window_state() {
    let mut harness = harness();
    harness.step(DriverEvent::Window(WindowEvent::CloseRequested));
    harness.step(DriverEvent::Window(WindowEvent::FileDropped("a.ron".into())));
    assert!(harness.app().closed);
    assert_eq!(harness.app().seen, [Msg::Close, Msg::Dropped("a.ron".into())]);

    harness.step(DriverEvent::Window(WindowEvent::Resized(Size::new(1024.0, 768.0))));
    harness.step(DriverEvent::Window(WindowEvent::ScaleChanged(2.0)));
    harness.step(DriverEvent::Window(WindowEvent::Focused(false)));
    harness.step(DriverEvent::Window(WindowEvent::Motion(crate::Motion::Reduce)));
    assert_eq!(
        harness.runtime().window().motion,
        crate::Motion::Reduce,
        "the system's motion setting is window state, as a resize is"
    );
    harness.step(DriverEvent::Window(WindowEvent::Contrast(crate::Contrast::More)));
    assert_eq!(
        harness.runtime().window().contrast,
        crate::Contrast::More,
        "so is its contrast setting"
    );
    let window = harness.runtime().window();
    assert_eq!(
        (window.size, window.scale, window.focused),
        (Size::new(1024.0, 768.0), 2.0, false)
    );
    assert_eq!(
        harness.app().seen.len(),
        2,
        "resize, scale, and focus send no message here"
    );
}

/// Section 2, Behaviour 2: a key nothing took reaches the app's shortcuts,
/// and the message it gives runs in the same turn.
#[test]
fn a_key_nothing_took_reaches_the_app_and_its_message_runs() {
    let mut harness = harness();
    harness.step(key_press());
    assert_eq!(harness.app().count, 1);
    assert_eq!(harness.runtime().counts().turns, 2, "the first turn, then the key's");
}

/// Section 2, Behaviour 2: an input event's messages run in its own turn,
/// one update each, after the messages already waiting, so a watcher's
/// message sent before the key is applied before it. One turn does both.
#[test]
fn an_input_events_messages_run_after_what_waits_in_one_turn() {
    let mut harness = harness();
    let seen = harness.app().seen.len();
    let turns = harness.runtime().counts().turns;
    harness.runtime().waker().send(Msg::Add(5));
    harness.step(key_press());
    assert_eq!(harness.app().seen[seen..], [Msg::Add(5), Msg::Add(1)]);
    assert_eq!(harness.runtime().counts().turns, turns + 1, "one turn");
}

/// Section 3, rule 6, and the redraw guarantee of plan step 2.1: a changed
/// panel draws, a message that changes nothing does not, an explicit
/// Redraw draws once, and a system redraw request draws with no update.
#[test]
fn only_a_visible_change_or_a_request_draws() {
    let mut harness = harness();
    let draws = |harness: &Harness<TestApp>| harness.driver().redraws();
    let start = draws(&harness);
    assert_eq!(start, 1, "the first turn draws the first view");

    harness.send(Msg::Noop);
    assert_eq!(draws(&harness), start, "nothing changed");
    harness.send(Msg::Add(1));
    assert_eq!(draws(&harness), start + 1, "the counter panel changed");
    harness.send(Msg::Touch);
    assert_eq!(draws(&harness), start + 2, "a request with no model change still draws");

    let updates = harness.runtime().counts().updates;
    harness.step(DriverEvent::RedrawRequested);
    assert_eq!(draws(&harness), start + 3);
    assert_eq!(
        harness.runtime().counts().updates,
        updates,
        "a system request runs no update"
    );
}

/// Section 3, rule 2: the runtime compares each panel each turn that ran
/// an update, and counts only those that changed.
#[test]
fn panels_are_compared_each_turn_and_only_changes_count() {
    let mut harness = harness();
    let first = harness.runtime().counts();
    assert_eq!(
        (first.panels_compared, first.panels_changed),
        (2, 2),
        "the first view is all new"
    );
    harness.send(Msg::Add(1));
    harness.send(Msg::Noop);
    let counts = harness.runtime().counts();
    assert_eq!((counts.panels_compared, counts.panels_changed), (6, 3));
    assert_eq!(harness.runtime().view().map(View::len), Some(2));
}

/// `AfterDraw`: the message waits until the next frame has been shown, and
/// asking for it draws even when nothing else changed.
#[test]
fn after_draw_waits_for_the_frame_to_be_shown() {
    let mut harness = harness();
    let draws = harness.driver().redraws();
    assert!(!harness.runtime().waits_for_draw());
    harness.send(Msg::Note);
    assert_eq!(harness.driver().redraws(), draws + 1);
    assert!(!harness.app().seen.contains(&Msg::Drawn));
    assert!(harness.runtime().waits_for_draw(), "a message waits for the frame");
    harness.step(DriverEvent::Presented);
    assert_eq!(harness.app().seen.last(), Some(&Msg::Drawn));
    assert!(!harness.runtime().waits_for_draw(), "and nothing once it came");
    harness.step(DriverEvent::Presented);
    assert_eq!(
        harness
            .app()
            .seen
            .iter()
            .filter(|message| **message == Msg::Drawn)
            .count(),
        1,
        "it comes once"
    );
}

/// The context: `update` reads the moment from the driver, and a focus
/// effect on an ID the window does not hold is dropped, so the focus it
/// reads stays empty (section 6, rule 2). Reading a focus an earlier
/// message set in the same batch is `focus/tests.rs`'s
/// `update_reads_a_focus_set_earlier_in_the_same_batch`.
#[test]
fn update_reads_focus_and_time_from_the_context() {
    let mut harness = harness();
    let waker = harness.runtime().waker();
    waker.send(Msg::ReadFocus);
    waker.send(Msg::FocusSearch);
    waker.send(Msg::ReadFocus);
    harness.step(DriverEvent::Woken);
    assert_eq!(harness.app().focus_seen, [None, None]);
    assert!(harness.app().times.iter().all(|at| *at == harness.now()));
}

/// Effects with answers: a question's button and the clipboard's text
/// arrive on the next turn, and the driver records the question.
#[test]
fn answers_arrive_on_the_next_turn() {
    let mut harness = harness();
    harness.driver_mut().answer_question(Some(1));
    harness.driver_mut().set_clipboard(Some("osc".into()));
    harness.send(Msg::Ask);
    harness.send(Msg::Paste);
    assert_eq!(
        harness.app().seen,
        [
            Msg::Ask,
            Msg::Answered(Some(1)),
            Msg::Paste,
            Msg::Pasted(crate::ClipboardText::Text("osc".into()))
        ]
    );
    assert_eq!(harness.driver().questions()[0].title, "Unsaved");
}

/// The window spec reaches the driver on the first turn and then only
/// when it changes.
#[test]
fn the_window_spec_reaches_the_driver_only_when_it_changes() {
    let mut harness = harness();
    assert_eq!(harness.driver().window_changes(), 1);
    harness.send(Msg::Title("Patch"));
    harness.send(Msg::Title("Patch"));
    harness.send(Msg::Noop);
    assert_eq!(harness.driver().window_changes(), 2);
    assert_eq!(
        harness.driver().window_spec().map(|spec| spec.title.as_str()),
        Some("Patch")
    );
}

/// Quit ends the loop: the driver is told, later messages in the batch do
/// not run, and later events change nothing.
#[test]
fn quit_ends_the_loop() {
    let mut harness = harness();
    let waker = harness.runtime().waker();
    waker.send(Msg::Quit);
    waker.send(Msg::Add(1));
    let next = harness.step(DriverEvent::Woken);
    assert!(harness.runtime().exited() && harness.driver().exited());
    assert!(next.sleeps());
    assert_eq!(harness.app().seen, [Msg::Quit]);
    let turns = harness.runtime().counts().turns;
    harness.step(key_press());
    assert_eq!(harness.runtime().counts().turns, turns);
    assert_eq!(harness.app().count, 0);
}

/// A scroll effect on an ID the window does not hold is dropped, with no
/// panic and nothing drawn (section 6, rule 2).
#[test]
fn a_scroll_effect_on_a_missing_id_is_dropped() {
    let mut harness = harness();
    let next = harness.send(Msg::ShowSearch);
    assert!(!next.draw, "nothing moved");
    assert_eq!(harness.app().seen, [Msg::ShowSearch]);
}

/// `Presented`: a frame shown before the turn that asks for the after-draw
/// message does not deliver it; the next one shown after that turn does.
#[test]
fn a_frame_shown_before_the_request_does_not_deliver_the_message() {
    let mut harness = harness();
    harness.step(DriverEvent::Presented);
    assert!(harness.app().seen.is_empty(), "nothing waits yet");

    let next = harness.send(Msg::Note);
    assert!(next.draw, "asking for the message draws a frame");
    assert!(!harness.app().seen.contains(&Msg::Drawn), "that frame is not shown yet");
    harness.step(DriverEvent::Presented);
    assert_eq!(harness.app().seen, [Msg::Note, Msg::Drawn]);
}

/// A system redraw request and a frame each say to draw at once, and run
/// no update; a turn that changes nothing says not to draw.
#[test]
fn next_says_when_to_draw() {
    let mut harness = harness();
    assert!(!harness.send(Msg::Noop).draw);
    assert!(harness.send(Msg::Add(1)).draw);
    assert!(harness.step(DriverEvent::RedrawRequested).draw);
    assert!(harness.step(DriverEvent::Frame).draw);
    assert!(
        !harness
            .step(DriverEvent::Window(WindowEvent::Resized(Size::new(5.0, 5.0))))
            .draw,
        "a resize draws through the system's redraw request"
    );
}

/// Section 2, "Not effects" and the effects table: messages for the next
/// turn run there, not in this one, in order, each its own update, after
/// the effects of this turn are carried out (the redraw it asked for).
#[test]
fn next_turn_messages_run_next_turn_in_order() {
    let mut runtime = Runtime::new(
        TestApp::default(),
        WindowState::new(Size::new(100.0, 100.0)),
        Arc::new(|| {}),
    );
    let mut driver = Headless::new();
    let now = Instant::now();
    runtime.waker().send(Msg::Post);
    let next = runtime.handle(DriverEvent::Woken, now, &mut driver);
    assert_eq!(runtime.app().seen, [Msg::Post], "only Post ran in its turn");
    assert!(next.draw, "its own effect ran in its turn");
    assert!(next.again, "the batch waits for the next turn");
    let next = runtime.handle(DriverEvent::Woken, now, &mut driver);
    assert_eq!(runtime.app().seen, [Msg::Post, Msg::Add(1), Msg::Add(2), Msg::Add(3)]);
    assert_eq!(runtime.counts().updates, 4, "one update each");
    assert!(!next.again);
    assert_eq!(Effects::<Msg>::next_turn([]).len(), 0, "an empty batch is no effect");
}

/// A batch for the next turn stays whole while another thread sends: the
/// runtime queues it itself, so no message from a waker lands inside it.
#[test]
fn nothing_from_another_thread_lands_in_a_next_turn_batch() {
    let mut runtime = Runtime::new(
        TestApp::default(),
        WindowState::new(Size::new(100.0, 100.0)),
        Arc::new(|| {}),
    );
    let mut driver = Headless::new();
    let other = runtime.waker();
    let watcher = std::thread::spawn(move || {
        for _ in 0..2000 {
            other.send(Msg::Noop);
        }
    });
    for _ in 0..50 {
        runtime.waker().send(Msg::Post);
        while runtime.handle(DriverEvent::Woken, Instant::now(), &mut driver).again {}
    }
    watcher.join().expect("the watcher ends");
    while runtime.handle(DriverEvent::Woken, Instant::now(), &mut driver).again {}
    let seen = &runtime.app().seen;
    let starts: Vec<usize> = (0..seen.len()).filter(|&at| seen[at] == Msg::Add(1)).collect();
    assert_eq!(starts.len(), 50);
    for at in starts {
        assert_eq!(
            &seen[at..at + 3],
            [Msg::Add(1), Msg::Add(2), Msg::Add(3)],
            "a batch was split"
        );
    }
}

/// An app whose window is one panel with a slot, and a toolbar in it.
#[derive(Default)]
struct Composed {
    /// The toolbar's buttons, each keyed by its name.
    buttons: Vec<&'static str>,
}

impl App for Composed {
    fn hint_style(&self) -> crate::HintStyle {
        crate::app::tests::hint_style()
    }

    type Message = Vec<&'static str>;

    fn update(&mut self, buttons: Vec<&'static str>, _cx: &Context<'_, Self::Message>) -> Effects<Self::Message> {
        self.buttons = buttons;
        Effects::none()
    }

    fn view(&self, view: &mut View) {
        /// The window: the toolbar's slot across the top.
        fn frame(_: &()) -> crate::Element {
            crate::Element::column([crate::Element::slot(UiId::panel("toolbar"))
                .width(crate::Length::FILL)
                .height(crate::Length::Fixed(20.0))])
            .width(crate::Length::FILL)
            .height(crate::Length::FILL)
        }
        /// The toolbar: a 30-pixel square per button.
        fn toolbar(buttons: &Vec<&'static str>) -> crate::Element {
            crate::Element::row(
                buttons.iter().map(|name| {
                    crate::Element::space(crate::Length::Fixed(30.0), crate::Length::Fixed(20.0)).key(*name)
                }),
            )
        }
        view.panel_with(UiId::panel("window"), Layer::Panels, (), frame);
        view.panel_with(UiId::panel("toolbar"), Layer::Panels, self.buttons.clone(), toolbar);
    }

    fn window(&self) -> WindowSpec {
        WindowSpec {
            title: "Composed".to_string(),
            min_size: None,
        }
    }
}

/// A runtime for `Composed` in a 200 by 100 window, after its first turn.
fn composed() -> Runtime<Composed> {
    let mut runtime = Runtime::new(
        Composed::default(),
        WindowState::new(Size::new(200.0, 100.0)),
        Arc::new(|| {}),
    );
    runtime.handle(DriverEvent::Woken, Instant::now(), &mut Headless::new());
    runtime
}

/// Section 5, rule 8: a turn builds elements but lays nothing out; the
/// driver's `lay_out` does, and counts what it laid out.
#[test]
fn a_turn_lays_nothing_out_and_lay_out_does() {
    let mut runtime = composed();
    runtime.waker().send(vec!["open", "save"]);
    runtime.handle(DriverEvent::Woken, Instant::now(), &mut Headless::new());
    assert_eq!(runtime.counts().panels_laid_out, 0);

    runtime.lay_out(&mut crate::layout::tests::Mono::default());
    let counts = runtime.counts();
    assert_eq!(counts.panels_laid_out, 2);
    // The window's column and slot, and the toolbar's row and buttons.
    assert_eq!(counts.elements_laid_out, 2 + 3);
    let save = UiId::panel("toolbar").with("save");
    assert_eq!(
        runtime.bounds(&save),
        Some(Rect::new(Point::new(30.0, 0.0), Size::new(30.0, 20.0)))
    );
    match runtime.hit(Point::new(35.0, 5.0)) {
        Some((Layer::Panels, Hit::Element(id))) => assert_eq!(id, &save),
        other => panic!("the save button is hit, not {other:?}"),
    }
}

/// Section 5, rule 8: a read after a change and before `lay_out` would be
/// out of date, so it panics in a debug build.
#[test]
#[cfg(debug_assertions)]
#[should_panic(expected = "call Runtime::lay_out first")]
fn a_read_before_lay_out_panics() {
    let mut runtime = composed();
    runtime.lay_out(&mut crate::layout::tests::Mono::default());
    runtime.waker().send(vec!["open"]);
    runtime.handle(DriverEvent::Woken, Instant::now(), &mut Headless::new());
    let _ = runtime.bounds(&UiId::panel("toolbar"));
}

/// Section 5, rule 9: painting a layer counts the panels and elements it
/// painted, every time it is asked, and a layer with no panels paints
/// nothing.
#[test]
fn paint_counts_what_it_painted() {
    let mut runtime = composed();
    runtime.waker().send(vec!["open", "save"]);
    runtime.handle(DriverEvent::Woken, Instant::now(), &mut Headless::new());
    runtime.lay_out(&mut crate::layout::tests::Mono::default());
    let style = crate::paint::PanelStyle {
        text: kudelma_ui_core::Color::WHITE,
        caret: kudelma_ui_core::Color::WHITE,
        selection: kudelma_ui_core::Color::BLACK,
        ring: crate::focus::RingStyle {
            color: kudelma_ui_core::Color::WHITE,
            width: 2.0,
            offset: 2.0,
        },
        quiet: kudelma_ui_core::Color::rgb(0.6, 0.6, 0.6),
        mark: kudelma_ui_core::Color::rgb(0.9, 0.9, 0.9),
        primary: kudelma_ui_core::Color::rgb(0.3, 0.6, 1.0),
        track: kudelma_ui_core::Color::rgb(0.4, 0.4, 0.4),
        check: crate::paint::CheckLook {
            edge: kudelma_ui_core::Color::rgb(0.6, 0.6, 0.6),
            fill: kudelma_ui_core::Color::rgb(0.3, 0.5, 0.9),
            mark: kudelma_ui_core::Color::rgb(0.1, 0.1, 0.1),
            border: 1.0,
            radius: 2.0,
            stroke: 2.0,
        },
        dot: 6.0,
    };
    let mut recorder = crate::paint::testing::Recorder::default();
    runtime.paint(Layer::Panels, &mut recorder, &style);
    runtime.paint(Layer::Panels, &mut recorder, &style);
    runtime.paint(Layer::Overlays, &mut recorder, &style);
    let counts = runtime.counts();
    assert_eq!(counts.panels_painted, 2 * 2, "two panels, painted twice");
    assert_eq!(counts.elements_painted, 2 * (2 + 3));
}

/// Painting after a change and before `lay_out` would paint an old layout,
/// so it panics in a debug build, as a read does.
#[test]
#[cfg(debug_assertions)]
#[should_panic(expected = "call Runtime::lay_out first")]
fn paint_before_lay_out_panics() {
    let mut runtime = composed();
    runtime.lay_out(&mut crate::layout::tests::Mono::default());
    runtime.waker().send(vec!["open"]);
    runtime.handle(DriverEvent::Woken, Instant::now(), &mut Headless::new());
    let style = crate::paint::PanelStyle {
        text: kudelma_ui_core::Color::WHITE,
        caret: kudelma_ui_core::Color::WHITE,
        selection: kudelma_ui_core::Color::BLACK,
        ring: crate::focus::RingStyle {
            color: kudelma_ui_core::Color::WHITE,
            width: 2.0,
            offset: 2.0,
        },
        quiet: kudelma_ui_core::Color::rgb(0.6, 0.6, 0.6),
        mark: kudelma_ui_core::Color::rgb(0.9, 0.9, 0.9),
        primary: kudelma_ui_core::Color::rgb(0.3, 0.6, 1.0),
        track: kudelma_ui_core::Color::rgb(0.4, 0.4, 0.4),
        check: crate::paint::CheckLook {
            edge: kudelma_ui_core::Color::rgb(0.6, 0.6, 0.6),
            fill: kudelma_ui_core::Color::rgb(0.3, 0.5, 0.9),
            mark: kudelma_ui_core::Color::rgb(0.1, 0.1, 0.1),
            border: 1.0,
            radius: 2.0,
            stroke: 2.0,
        },
        dot: 6.0,
    };
    runtime.paint(Layer::Panels, &mut crate::paint::testing::Recorder::default(), &style);
}

/// A resize needs a new `lay_out` too, and then the panels fill the new
/// size.
#[test]
fn a_resize_is_laid_out_on_the_next_lay_out() {
    let mut runtime = composed();
    runtime.lay_out(&mut crate::layout::tests::Mono::default());
    runtime.handle(
        DriverEvent::Window(WindowEvent::Resized(Size::new(400.0, 100.0))),
        Instant::now(),
        &mut Headless::new(),
    );
    runtime.lay_out(&mut crate::layout::tests::Mono::default());
    assert_eq!(runtime.bounds(&UiId::panel("toolbar")).map(|at| at.width), Some(400.0));
}

/// Section 4, rule 7: keys a rebuild drops are counted.
#[test]
fn dropped_keys_are_counted() {
    let mut runtime = composed();
    runtime.panels.allow_mistakes();
    runtime.waker().send(vec!["open", "open", "open"]);
    runtime.handle(DriverEvent::Woken, Instant::now(), &mut Headless::new());
    assert_eq!(runtime.counts().duplicate_keys, 2);
}

/// Two roots, `a` and `b`, in the order the message gives.
#[derive(Default)]
struct Ordered {
    /// True to list `b` first.
    flipped: bool,
}

impl App for Ordered {
    fn hint_style(&self) -> crate::HintStyle {
        crate::app::tests::hint_style()
    }

    type Message = bool;

    fn update(&mut self, flipped: bool, _cx: &Context<'_, Self::Message>) -> Effects<Self::Message> {
        self.flipped = flipped;
        Effects::none()
    }

    fn view(&self, view: &mut View) {
        /// A keyed square.
        fn square(_: &()) -> crate::Element {
            crate::Element::space(crate::Length::Fixed(10.0), crate::Length::Fixed(10.0)).key("square")
        }
        let keys = if self.flipped { ["b", "a"] } else { ["a", "b"] };
        for key in keys {
            view.panel_with(UiId::panel(key), Layer::Panels, (), square);
        }
    }

    fn window(&self) -> WindowSpec {
        WindowSpec {
            title: "Ordered".to_string(),
            min_size: None,
        }
    }
}

/// Section 5, rule 8: a new order of panels with the same models changes
/// what is drawn on top, so the turn draws.
#[test]
fn a_new_order_of_panels_draws() {
    let mut runtime = Runtime::new(
        Ordered::default(),
        WindowState::new(Size::new(100.0, 100.0)),
        Arc::new(|| {}),
    );
    let mut driver = Headless::new();
    runtime.handle(DriverEvent::Woken, Instant::now(), &mut driver);
    runtime.waker().send(false);
    assert!(!runtime.handle(DriverEvent::Woken, Instant::now(), &mut driver).draw);
    runtime.waker().send(true);
    assert!(runtime.handle(DriverEvent::Woken, Instant::now(), &mut driver).draw);
}

/// An app that hears a screen reader: each action becomes its message.
#[derive(Default)]
struct Reader {
    /// The actions heard, by the node they were on.
    acted_on: Vec<u64>,
}

impl App for Reader {
    fn hint_style(&self) -> crate::HintStyle {
        crate::app::tests::hint_style()
    }

    type Message = accesskit::ActionRequest;

    fn update(
        &mut self,
        request: accesskit::ActionRequest,
        _cx: &Context<'_, Self::Message>,
    ) -> Effects<Self::Message> {
        self.acted_on.push(request.target_node.0);
        Effects::none()
    }

    fn view(&self, _view: &mut View) {}

    fn window(&self) -> WindowSpec {
        WindowSpec {
            title: "Reader".into(),
            min_size: None,
        }
    }

    fn accessibility_event(&self, event: &crate::AccessEvent) -> Option<accesskit::ActionRequest> {
        match event {
            crate::AccessEvent::Action(request) => Some(request.clone()),
            _ => None,
        }
    }
}

/// Section 7, rule 6: a screen reader's action is a driver event whose turn
/// runs the app's message for it, and an event the app wants no message
/// for runs none.
#[test]
fn a_screen_readers_action_is_a_message() {
    let mut runtime = Runtime::new(
        Reader::default(),
        WindowState::new(Size::new(100.0, 100.0)),
        Arc::new(|| {}),
    );
    let mut driver = Headless::new();
    let request = accesskit::ActionRequest {
        action: accesskit::Action::Click,
        target_tree: accesskit::TreeId::ROOT,
        target_node: accesskit::NodeId(7),
        data: None,
    };
    let event = DriverEvent::Accessibility(crate::AccessEvent::Action(request));
    runtime.handle(event, Instant::now(), &mut driver);
    assert_eq!(runtime.app().acted_on, [7]);
    let left = DriverEvent::Accessibility(crate::AccessEvent::Deactivated);
    runtime.handle(left, Instant::now(), &mut driver);
    assert_eq!(
        runtime.app().acted_on,
        [7],
        "an event the app wants no message for runs none"
    );
}

/// The runtime sends the tree only while a screen reader listens: once it
/// leaves, a change the tree would report sends nothing, until one starts
/// again, which gets the whole tree (section 7, rule 7).
#[test]
fn the_runtime_sends_nothing_after_the_screen_reader_leaves() {
    let mut runtime = Runtime::new(
        TestApp::default(),
        WindowState::new(Size::new(100.0, 100.0)),
        Arc::new(|| {}),
    );
    let mut driver = Headless::new();
    let mut text = crate::layout::tests::Mono::default();
    let activated = DriverEvent::Accessibility(crate::AccessEvent::Activated);
    runtime.handle(activated.clone(), Instant::now(), &mut driver);
    runtime.lay_out(&mut text);
    runtime.handle(DriverEvent::Woken, Instant::now(), &mut driver);
    assert!(driver.accessibility().is_some(), "the runtime sent the tree");
    let left = DriverEvent::Accessibility(crate::AccessEvent::Deactivated);
    runtime.handle(left, Instant::now(), &mut driver);
    let mut quiet = Headless::new();
    runtime.handle(
        DriverEvent::Window(crate::WindowEvent::Resized(Size::new(200.0, 150.0))),
        Instant::now(),
        &mut quiet,
    );
    runtime.lay_out(&mut text);
    runtime.handle(DriverEvent::Woken, Instant::now(), &mut quiet);
    assert!(quiet.accessibility().is_none(), "nothing is built for nobody");
    runtime.handle(activated, Instant::now(), &mut quiet);
    runtime.lay_out(&mut text);
    runtime.handle(DriverEvent::Woken, Instant::now(), &mut quiet);
    assert!(
        quiet.accessibility().is_some(),
        "a screen reader that comes back gets the tree"
    );
}

/// A screen reader that starts listening is the runtime's to answer: the
/// app's default `App::accessibility_event` wants no message, so no update
/// runs, and the runtime sends the window's tree itself once the window is
/// laid out, with the window as its root and its focus (section 7).
#[test]
fn the_runtime_answers_a_screen_reader_that_starts() {
    let mut runtime = Runtime::new(
        TestApp::default(),
        WindowState::new(Size::new(100.0, 100.0)),
        Arc::new(|| {}),
    );
    let mut driver = Headless::new();
    let event = DriverEvent::Accessibility(crate::AccessEvent::Activated);
    runtime.handle(event, Instant::now(), &mut driver);
    assert_eq!(runtime.counts().updates, 0, "the app hears nothing");
    runtime.lay_out(&mut crate::layout::tests::Mono::default());
    runtime.handle(DriverEvent::Woken, Instant::now(), &mut driver);
    let tree = driver.accessibility().expect("the runtime sent the tree");
    let root = tree.tree.as_ref().expect("the whole tree names its root").root;
    assert_eq!(tree.focus, root, "focus on the window while nothing has it");
    let window = tree.nodes.iter().find(|(id, _)| *id == root).expect("the root's node");
    assert_eq!(window.1.role(), accesskit::Role::Window);
    assert_eq!(runtime.counts().updates, 0);
}

/// What the combobox test app hears.
#[derive(Debug, Clone, PartialEq)]
enum ComboMsg {
    /// The element that takes keys first took this key.
    Panel(UiId, Key),
    /// The search field changed.
    Edited(String),
    /// Focus this element.
    Focus(UiId),
    /// Show the panel in this layer, under the input layer or not.
    Below(bool),
    /// A click on this element.
    Clicked(UiId),
    /// From now on the app takes Escape first too, as a browser's closes it.
    TakeEscape,
    /// A key press nothing took reached the app's shortcuts.
    Unclaimed(Key),
}

/// A browser as the combobox pattern has it: a column that takes Up, Down,
/// Enter, Escape, and Tab first (Tab, which it may not take, is dropped),
/// holding a search field and, beside the column, a button that is not
/// inside it. The app answers Up, Down, and Enter, and lets Escape pass.
#[derive(Default)]
struct Combo {
    heard: Vec<ComboMsg>,
    search: String,
    below: bool,
    /// The app takes Escape too, as a browser's closes it.
    takes_escape: bool,
}

impl App for Combo {
    fn hint_style(&self) -> crate::HintStyle {
        crate::app::tests::hint_style()
    }

    type Message = ComboMsg;

    fn update(&mut self, message: ComboMsg, _cx: &Context<'_, ComboMsg>) -> Effects<ComboMsg> {
        let effects = match &message {
            ComboMsg::Edited(text) => {
                self.search = text.clone();
                Effects::none()
            }
            ComboMsg::Focus(id) => Effects::focus(id.clone()),
            ComboMsg::Below(below) => {
                self.below = *below;
                Effects::none()
            }
            ComboMsg::TakeEscape => {
                self.takes_escape = true;
                Effects::none()
            }
            ComboMsg::Panel(..) | ComboMsg::Clicked(_) | ComboMsg::Unclaimed(_) => Effects::none(),
        };
        self.heard.push(message);
        effects
    }

    fn view(&self, view: &mut crate::view::View) {
        use crate::access::{Access, Action, Role};
        use crate::element::{Element, Length};
        let search = self.search.clone();
        view.panel_with(UiId::panel("browser"), Layer::Overlays, search, |search| {
            let style = crate::layout::tests::STYLE;
            let field = Element::field(search.clone(), style, 0.0)
                .key("search")
                .width(Length::Fixed(200.0))
                .access(Access::new(Role::TextInput, "Search"));
            let go = Element::text("Go", style)
                .key("go")
                .focusable()
                .access(Access::new(Role::Button, "Go").action(Action::Click));
            let combo = Element::column([field, go]).key("combo").takes_first([
                Key::Up,
                Key::Down,
                Key::Enter,
                Key::Escape,
                Key::Tab,
            ]);
            let outside = Element::text("Close", style)
                .key("close")
                .focusable()
                .access(Access::new(Role::Button, "Close").action(Action::Click));
            Element::column([combo, outside])
        });
    }

    fn window(&self) -> crate::app::WindowSpec {
        crate::app::WindowSpec::default()
    }

    fn input(&self) -> crate::app::InputState {
        crate::app::InputState {
            layer: if self.below { Layer::Question } else { Layer::Overlays },
            home_first: false,
        }
    }

    fn clicked(&self, id: &UiId) -> Option<ComboMsg> {
        Some(ComboMsg::Clicked(id.clone()))
    }

    fn panel_key(&self, id: &UiId, key: &KeyEvent) -> Option<ComboMsg> {
        let KeyEvent::Pressed { key, .. } = key else {
            return None;
        };
        let taken = matches!(key, Key::Up | Key::Down | Key::Enter) || (*key == Key::Escape && self.takes_escape);
        taken.then(|| ComboMsg::Panel(id.clone(), *key))
    }

    fn field_event(&self, _id: &UiId, event: &crate::field::FieldEvent) -> Option<ComboMsg> {
        match event {
            crate::field::FieldEvent::Edited(text) => Some(ComboMsg::Edited(text.clone())),
            _ => None,
        }
    }

    fn unclaimed_key(&self, key: &KeyEvent) -> Vec<ComboMsg> {
        match key {
            KeyEvent::Pressed { key, .. } => vec![ComboMsg::Unclaimed(*key)],
            _ => Vec::new(),
        }
    }
}

/// `key` pressed with no modifiers.
fn press(key: Key) -> DriverEvent {
    DriverEvent::Input {
        event: Event::Key(KeyEvent::Pressed {
            key,
            modifiers: Modifiers::default(),
            text: match key {
                Key::Character(c) => Some(c.to_string()),
                _ => None,
            },
            repeat: false,
            code: Code::Other,
        }),
        pointer: None,
    }
}

/// The combobox app with the search field focused.
fn combo() -> Harness<Combo> {
    let mut harness = Harness::new(
        Combo::default(),
        WindowState::new(Size::new(800.0, 600.0)),
        Instant::now(),
    );
    harness.lay_out(&mut crate::layout::tests::Mono::default());
    let search = UiId::panel("browser").with("combo").with("search");
    harness.send(ComboMsg::Focus(search.clone()));
    harness.lay_out(&mut crate::layout::tests::Mono::default());
    assert_eq!(harness.runtime().focused(), Some(&search));
    harness
}

/// The key presses that reached the app's shortcuts.
fn unclaimed(harness: &Harness<Combo>) -> Vec<Key> {
    harness
        .app()
        .heard
        .iter()
        .filter_map(|message| match message {
            ComboMsg::Unclaimed(key) => Some(*key),
            _ => None,
        })
        .collect()
}

/// The keys the app heard that the element taking keys first took.
fn taken(harness: &Harness<Combo>) -> Vec<Key> {
    harness
        .app()
        .heard
        .iter()
        .filter_map(|message| match message {
            ComboMsg::Panel(_, key) => Some(*key),
            _ => None,
        })
        .collect()
}

/// Section 6, rule 6, step 2b: Up, Down, and Enter over the focused
/// search field go to the element around it that takes them first, named
/// by its UI ID, and neither the field nor the app's shortcuts hear them; a key it
/// does not name, a letter, goes to the field as before.
#[test]
fn an_element_takes_its_keys_before_the_focused_field() {
    let mut harness = combo();
    for key in [Key::Up, Key::Down, Key::Enter] {
        harness.step(press(key));
    }
    assert_eq!(taken(&harness), [Key::Up, Key::Down, Key::Enter]);
    let owner = harness.app().heard.iter().find_map(|message| match message {
        ComboMsg::Panel(id, _) => Some(id.clone()),
        _ => None,
    });
    assert_eq!(owner, Some(UiId::panel("browser").with("combo")));
    assert!(unclaimed(&harness).is_empty(), "the shortcuts heard none of them");
    harness.step(press(Key::Character('s')));
    harness.step(DriverEvent::Woken);
    assert_eq!(harness.app().search, "s", "a letter is the field's");
}

/// A key the element names but the app lets pass goes on as if nothing took
/// it first: Escape, which the field does not take, reaches the app's
/// shortcuts.
/// Tab is never taken first, though the element named it.
#[test]
fn a_key_the_app_passes_goes_on() {
    let mut harness = combo();
    harness.step(press(Key::Escape));
    assert!(taken(&harness).is_empty());
    assert_eq!(unclaimed(&harness), [Key::Escape], "Escape went on to the shortcuts");
    harness.step(press(Key::Tab));
    assert!(taken(&harness).is_empty(), "Tab is not taken first");
}

/// Only the focus's own ancestors are asked: with the focus on a button
/// beside the element, its keys are not taken first. Nor are they while a
/// layer above takes input.
#[test]
fn only_around_the_focus_and_in_the_input_layer() {
    let mut harness = combo();
    harness.send(ComboMsg::Focus(UiId::panel("browser").with("close")));
    harness.lay_out(&mut crate::layout::tests::Mono::default());
    harness.step(press(Key::Down));
    assert!(taken(&harness).is_empty(), "the button is not inside it");

    let mut harness = combo();
    harness.send(ComboMsg::Below(true));
    harness.step(press(Key::Down));
    assert!(taken(&harness).is_empty(), "a layer above takes input");
}

/// What the opener test app hears.
#[derive(Debug, Clone, PartialEq)]
enum OpenMsg {
    /// Open the dialog and focus its Close button as the latest input says.
    Open,
    /// Open it the same way, then, in the same update, focus its Help
    /// button with a plain focus effect.
    OpenThenHelp,
}

/// An app that shows, once opened, a dialog with a Close button in the
/// Overlays layer, and focuses it with `Effects::focus_as_input` in the
/// same turn that opens it.
#[derive(Default)]
struct Opener {
    open: bool,
}

impl App for Opener {
    fn hint_style(&self) -> crate::HintStyle {
        crate::app::tests::hint_style()
    }

    type Message = OpenMsg;

    fn update(&mut self, message: OpenMsg, _cx: &Context<'_, OpenMsg>) -> Effects<OpenMsg> {
        self.open = true;
        let quiet = Effects::focus_as_input(UiId::panel("dialog").with("close"));
        match message {
            OpenMsg::Open => quiet,
            OpenMsg::OpenThenHelp => quiet.and(Effects::focus(UiId::panel("dialog").with("help"))),
        }
    }

    fn view(&self, view: &mut crate::view::View) {
        use crate::access::{Access, Action, Role};
        use crate::element::Element;
        if self.open {
            view.panel_with(UiId::panel("dialog"), Layer::Overlays, (), |_| {
                let button = |key: &'static str, label: &'static str| {
                    Element::text(label, crate::layout::tests::STYLE)
                        .key(key)
                        .focusable()
                        .access(Access::new(Role::Button, label).action(Action::Click))
                };
                Element::column([button("close", "Close"), button("help", "Help")])
            });
        }
    }

    fn window(&self) -> crate::app::WindowSpec {
        crate::app::WindowSpec::default()
    }

    fn input(&self) -> crate::app::InputState {
        crate::app::InputState {
            layer: if self.open { Layer::Overlays } else { Layer::Canvas },
            home_first: false,
        }
    }
}

/// Opens the dialog right after `before`, and says whether the focus on
/// its Close button shows a ring.
fn opened_after(before: DriverEvent) -> bool {
    let mut harness = Harness::new(
        Opener::default(),
        WindowState::new(Size::new(400.0, 300.0)),
        Instant::now(),
    );
    harness.lay_out(&mut crate::layout::tests::Mono::default());
    harness.step(before);
    harness.send(OpenMsg::Open);
    harness.lay_out(&mut crate::layout::tests::Mono::default());
    assert_eq!(
        harness.runtime().focused(),
        Some(&UiId::panel("dialog").with("close")),
        "the focus moved in"
    );
    harness.runtime().focus_ring().is_some()
}

/// Section 6, rule 3: a focus effect that follows the latest input shows
/// the ring after a key press, as a browser's `:focus-visible` does when a
/// script moves the focus, and none after a pointer press, also when the
/// element is laid out only after the turn that asked for it.
#[test]
fn a_focus_as_input_rings_after_a_key_and_not_after_a_press() {
    use kudelma_ui_core::{PointerButton, PointerEvent};
    assert!(opened_after(press(Key::F10)), "opened from the keyboard");
    let pointer = DriverEvent::Input {
        event: Event::Pointer(PointerEvent::Pressed(PointerButton::Left)),
        pointer: Some(Point::new(300.0, 250.0)),
    };
    assert!(!opened_after(pointer), "opened by the pointer");
}

/// The quiet mark of a focus effect that follows a pointer press belongs
/// to its element alone: a plain focus effect on another element, before
/// the layout that takes either, shows its ring.
#[test]
fn a_quiet_focus_never_quiets_another() {
    use kudelma_ui_core::{PointerButton, PointerEvent};
    let mut harness = Harness::new(
        Opener::default(),
        WindowState::new(Size::new(400.0, 300.0)),
        Instant::now(),
    );
    harness.lay_out(&mut crate::layout::tests::Mono::default());
    harness.step(DriverEvent::Input {
        event: Event::Pointer(PointerEvent::Pressed(PointerButton::Left)),
        pointer: Some(Point::new(300.0, 250.0)),
    });
    harness.send(OpenMsg::OpenThenHelp);
    harness.lay_out(&mut crate::layout::tests::Mono::default());
    let help = UiId::panel("dialog").with("help");
    assert_eq!(harness.runtime().focused(), Some(&help));
    assert_eq!(
        harness.runtime().focus_ring().map(|(id, _)| id),
        Some(help),
        "the plain focus rings"
    );
}

/// Escape with a Space held on a button inside the element cancels the
/// button's click, as everywhere (section 3, rule 4), before the element
/// that takes Escape first can: releasing Space then clicks nothing.
#[test]
fn escape_cancels_a_held_space_before_it_is_taken_first() {
    let mut harness = combo();
    harness.send(ComboMsg::TakeEscape);
    let go = UiId::panel("browser").with("combo").with("go");
    harness.send(ComboMsg::Focus(go.clone()));
    harness.lay_out(&mut crate::layout::tests::Mono::default());
    assert_eq!(harness.runtime().focused(), Some(&go));
    harness.step(press(Key::Space));
    harness.step(press(Key::Escape));
    harness.step(DriverEvent::Input {
        event: Event::Key(KeyEvent::Released {
            key: Key::Space,
            code: Code::Other,
        }),
        pointer: None,
    });
    harness.step(DriverEvent::Woken);
    let clicks = harness
        .app()
        .heard
        .iter()
        .filter(|m| matches!(m, ComboMsg::Clicked(_)))
        .count();
    assert_eq!(clicks, 0, "the held Space clicked nothing");
    assert!(
        taken(&harness).is_empty(),
        "the Escape cancelled it, and went to no element first"
    );
}

mod hooks;

/// An app whose one panel shows a live reading, moved by each message.
#[derive(Default)]
struct Meter {
    reading: u32,
}

impl App for Meter {
    fn hint_style(&self) -> crate::HintStyle {
        crate::app::tests::hint_style()
    }

    type Message = ();

    fn update(&mut self, (): (), _cx: &Context<'_, ()>) -> Effects<()> {
        self.reading += 1;
        Effects::none()
    }

    fn view(&self, view: &mut crate::view::View) {
        use crate::access::Access;
        use crate::element::Element;
        view.panel_with(UiId::panel("bar"), Layer::Panels, self.reading, |reading| {
            let text = format!("load {reading}%");
            Element::text(text.clone(), crate::layout::tests::STYLE)
                .key("load")
                .access(Access::label(text).live())
        });
    }

    fn window(&self) -> crate::app::WindowSpec {
        crate::app::WindowSpec::default()
    }
}

/// The values a screen reader got for the meter, oldest first.
fn meter_values(harness: &mut Harness<Meter>) -> Vec<String> {
    let load = harness.node_id(&UiId::panel("bar").with("load"));
    harness
        .driver_mut()
        .take_accessibility_changes()
        .iter()
        .flat_map(|update| update.nodes.iter())
        .filter(|(id, _)| *id == load)
        .filter_map(|(_, node)| node.value().map(str::to_owned))
        .collect()
}

/// A live reading reaches a screen reader at most every 250 ms, and the
/// last one always goes: the runtime wakes when the cap ends. Its deadline
/// is never in the past, so a cap that falls due while a layout is stale
/// waits for that layout, which nudges the loop, and never spins it
/// (section 7, rule 7).
#[test]
fn a_live_reading_is_capped_and_its_deadline_never_spins() {
    let mut harness = Harness::new(
        Meter::default(),
        WindowState::new(Size::new(400.0, 300.0)),
        Instant::now(),
    );
    let mono = &mut crate::layout::tests::Mono::default();
    harness.step(DriverEvent::Accessibility(crate::AccessEvent::Activated));
    harness.lay_out(mono);
    harness.step(DriverEvent::Woken);
    let _ = meter_values(&mut harness);
    harness.send(());
    harness.lay_out(mono);
    harness.step(DriverEvent::Woken);
    assert_eq!(
        meter_values(&mut harness),
        ["load 1%"],
        "after a quiet spell it goes at once"
    );
    harness.advance(Duration::from_millis(50));
    let next = harness.send(());
    // The panel is stale until it is laid out: no deadline in the past.
    assert!(next.deadline.is_none_or(|at| at > harness.now()));
    harness.lay_out(mono);
    let next = harness.step(DriverEvent::Woken);
    assert!(meter_values(&mut harness).is_empty(), "inside the cap it waits");
    let due = next.deadline.expect("the runtime wakes when the cap ends");
    assert!(due > harness.now() && due <= harness.now() + Duration::from_millis(250));
    harness.advance(Duration::from_millis(300));
    assert_eq!(meter_values(&mut harness), ["load 2%"], "the last reading goes");
    assert!(harness.next().deadline.is_none(), "and nothing waits");
}

/// Two buttons and a label whose text follows a count, for the tree's
/// sends: the app answers no focus move (`App::focus_moved` gives no
/// message, as by default).
#[derive(Default)]
struct Pair {
    count: u32,
}

impl App for Pair {
    fn hint_style(&self) -> crate::HintStyle {
        crate::app::tests::hint_style()
    }

    type Message = ();

    fn update(&mut self, (): (), _cx: &Context<'_, ()>) -> Effects<()> {
        self.count += 1;
        Effects::none()
    }

    fn view(&self, view: &mut crate::view::View) {
        use crate::access::{Access, Action, Role};
        use crate::element::Element;
        view.panel_with(UiId::panel("pair"), Layer::Panels, self.count, |count| {
            let button = |key: &'static str| {
                Element::text(key, crate::layout::tests::STYLE)
                    .key(key)
                    .focusable()
                    .access(Access::new(Role::Button, key).action(Action::Click))
            };
            Element::column([
                button("a"),
                button("b"),
                Element::text(format!("count {count}"), crate::layout::tests::STYLE)
                    .key("count")
                    .access(Access::label(format!("count {count}"))),
            ])
        });
    }

    fn window(&self) -> crate::app::WindowSpec {
        crate::app::WindowSpec::default()
    }
}

/// A harness for [`Pair`] with a screen reader listening and its first
/// tree taken.
fn pair_listening() -> Harness<Pair> {
    let mut harness = Harness::new(
        Pair::default(),
        WindowState::new(Size::new(400.0, 300.0)),
        Instant::now(),
    );
    let mono = &mut crate::layout::tests::Mono::default();
    harness.step(DriverEvent::Accessibility(crate::AccessEvent::Activated));
    harness.lay_out(mono);
    harness.step(DriverEvent::Woken);
    let _ = harness.driver_mut().take_accessibility_changes();
    harness
}

/// A focus move is sent to a screen reader though the app answers it with
/// no message: the tree is built from what it last read, and the focus is
/// part of that (section 7, rule 5).
#[test]
fn a_focus_move_the_app_does_not_answer_is_still_sent() {
    let mut harness = pair_listening();
    let mono = &mut crate::layout::tests::Mono::default();
    for key in ["a", "b"] {
        harness.step(press(Key::Tab));
        harness.lay_out(mono);
        harness.step(DriverEvent::Woken);
        let node = harness.node_id(&UiId::panel("pair").with(key));
        let sent = harness.driver_mut().take_accessibility_changes();
        assert!(
            sent.iter().any(|update| update.focus == node),
            "focus on {key} was sent"
        );
    }
}

/// A layout the driver runs through `Runtime::parts`, as a frame does, is
/// sent on the next turn: a label that changed reaches the screen reader
/// with no other change to mark the tree.
#[test]
fn a_layout_through_the_parts_is_sent_on_the_next_turn() {
    let mut harness = pair_listening();
    let mono = &mut crate::layout::tests::Mono::default();
    harness.send(());
    harness.parts().1.lay_out(mono);
    harness.step(DriverEvent::Presented);
    let count = harness.node_id(&UiId::panel("pair").with("count"));
    let sent = harness.driver_mut().take_accessibility_changes();
    assert!(
        sent.iter()
            .flat_map(|update| update.nodes.iter())
            .any(|(id, node)| *id == count && node.value() == Some("count 1")),
        "{sent:?}"
    );
}

/// Two panels whose order in the view flips, with neither model changing.
#[derive(Default)]
struct Flip {
    flipped: bool,
}

impl App for Flip {
    fn hint_style(&self) -> crate::HintStyle {
        crate::app::tests::hint_style()
    }

    type Message = ();

    fn update(&mut self, (): (), _cx: &Context<'_, ()>) -> Effects<()> {
        self.flipped = !self.flipped;
        Effects::none()
    }

    fn view(&self, view: &mut crate::view::View) {
        use crate::access::Access;
        use crate::element::Element;
        let mut panel = |key: &'static str| {
            view.panel_with(UiId::panel(key), Layer::Panels, key, |key| {
                Element::text(*key, crate::layout::tests::STYLE)
                    .key("label")
                    .access(Access::label(*key))
            });
        };
        if self.flipped {
            panel("two");
            panel("one");
        } else {
            panel("one");
            panel("two");
        }
    }

    fn window(&self) -> crate::app::WindowSpec {
        crate::app::WindowSpec::default()
    }
}

/// Panels that change their order with no model changing are sent in the
/// new order: the tree is built again for a new composition.
#[test]
fn a_new_order_of_panels_is_sent() {
    let mut harness = Harness::new(
        Flip::default(),
        WindowState::new(Size::new(400.0, 300.0)),
        Instant::now(),
    );
    let mono = &mut crate::layout::tests::Mono::default();
    harness.step(DriverEvent::Accessibility(crate::AccessEvent::Activated));
    harness.lay_out(mono);
    harness.step(DriverEvent::Woken);
    let _ = harness.driver_mut().take_accessibility_changes();
    let window = harness.node_id(&UiId::panel("window"));
    let one = harness.node_id(&UiId::panel("one").with("label"));
    let two = harness.node_id(&UiId::panel("two").with("label"));
    harness.send(());
    harness.lay_out(mono);
    harness.step(DriverEvent::Woken);
    let sent = harness.driver_mut().take_accessibility_changes();
    let children = sent
        .iter()
        .flat_map(|update| update.nodes.iter())
        .find(|(id, _)| *id == window)
        .map(|(_, node)| node.children().to_vec())
        .expect("the window is sent with its new order");
    let place = |id| {
        children
            .iter()
            .position(|child| *child == id)
            .expect("both panels are there")
    };
    assert!(place(two) < place(one), "{children:?}");
}

/// A bar with one live text, whose reading the app writes to the live
/// value table, never to its panel's model. `None` hides the reading, or
/// shows it again.
#[derive(Default)]
struct Reading {
    hidden: bool,
    /// Words heard after the reading, which the bar does not show.
    suffix: Option<&'static str>,
}

impl App for Reading {
    fn hint_style(&self) -> crate::HintStyle {
        crate::app::tests::hint_style()
    }

    type Message = Option<u32>;

    fn update(&mut self, load: Option<u32>, _cx: &Context<'_, Option<u32>>) -> Effects<Option<u32>> {
        match load {
            Some(load) => Effects::live_text(UiId::panel("bar").with("load"), format!("load {load}%")),
            None => {
                self.hidden = !self.hidden;
                Effects::none()
            }
        }
    }

    fn view(&self, view: &mut crate::view::View) {
        use crate::access::Access;
        use crate::element::Element;
        view.panel_with(
            UiId::panel("bar"),
            Layer::Panels,
            (self.hidden, self.suffix),
            |&(hidden, suffix)| {
                if hidden {
                    return Element::text("nothing", crate::layout::tests::STYLE);
                }
                let access = Access::label("load 999%").live();
                let access = match suffix {
                    Some(words) => access.value_suffix(words),
                    None => access,
                };
                Element::live_text("load 999%", crate::layout::tests::STYLE)
                    .key("load")
                    .access(access)
            },
        );
    }

    fn window(&self) -> crate::app::WindowSpec {
        crate::app::WindowSpec::default()
    }
}

/// A live text's reading comes from the live value table: writing it
/// rebuilds no panel and asks for a frame, its node carries the reading,
/// and a screen reader hears a new one at most every 250 ms (section 3,
/// rule 7; section 7, rule 7).
#[test]
fn a_live_text_reads_the_table_and_rebuilds_nothing() {
    let mut harness = Harness::new(
        Reading::default(),
        WindowState::new(Size::new(400.0, 300.0)),
        Instant::now(),
    );
    let mono = &mut crate::layout::tests::Mono::default();
    harness.step(DriverEvent::Accessibility(crate::AccessEvent::Activated));
    harness.lay_out(mono);
    harness.step(DriverEvent::Woken);
    let _ = harness.driver_mut().take_accessibility_changes();
    let load = harness.node_id(&UiId::panel("bar").with("load"));
    let values = |harness: &mut Harness<Reading>| -> Vec<String> {
        harness
            .driver_mut()
            .take_accessibility_changes()
            .iter()
            .flat_map(|update| update.nodes.iter())
            .filter(|(id, _)| *id == load)
            .filter_map(|(_, node)| node.value().map(str::to_owned))
            .collect()
    };

    let changed = harness.runtime().counts().panels_changed;
    let next = harness.send(Some(3));
    assert!(next.draw, "a new reading asks for a frame");
    assert_eq!(
        harness.runtime().counts().panels_changed,
        changed,
        "and rebuilds no panel"
    );
    harness.lay_out(mono);
    harness.step(DriverEvent::Woken);
    assert_eq!(values(&mut harness), ["load 3%"], "the node carries the reading");

    harness.advance(Duration::from_millis(50));
    harness.send(Some(4));
    harness.lay_out(mono);
    harness.step(DriverEvent::Woken);
    assert!(values(&mut harness).is_empty(), "inside the cap it waits");
    harness.advance(Duration::from_millis(250));
    harness.lay_out(mono);
    harness.step(DriverEvent::Woken);
    assert_eq!(values(&mut harness), ["load 4%"], "and goes when the cap ends");
    assert_eq!(harness.runtime().counts().panels_changed, changed);
}

/// A live text's node can carry words after its reading that the screen
/// does not show, such as a severity the bar marks by weight: the node's
/// value is the reading and the words, and a new reading keeps them.
#[test]
fn a_live_texts_value_carries_its_suffix() {
    let mut harness = Harness::new(
        Reading {
            hidden: false,
            suffix: Some(", high"),
        },
        WindowState::new(Size::new(400.0, 300.0)),
        Instant::now(),
    );
    let mono = &mut crate::layout::tests::Mono::default();
    harness.step(DriverEvent::Accessibility(crate::AccessEvent::Activated));
    harness.lay_out(mono);
    harness.step(DriverEvent::Woken);
    let _ = harness.driver_mut().take_accessibility_changes();
    let load = harness.node_id(&UiId::panel("bar").with("load"));
    harness.send(Some(78));
    harness.lay_out(mono);
    harness.step(DriverEvent::Woken);
    let values: Vec<String> = harness
        .driver_mut()
        .take_accessibility_changes()
        .iter()
        .flat_map(|update| update.nodes.iter())
        .filter(|(id, _)| *id == load)
        .filter_map(|(_, node)| node.value().map(str::to_owned))
        .collect();
    assert_eq!(values, ["load 78%, high"]);
}

/// Before the app writes a reading, a live text shows nothing and its node
/// has no value: never its sample, which would read as a real value. An
/// element that goes and comes back has lost its reading, as the layout
/// sweeps the values of elements it no longer holds (section 3, rule 7).
#[test]
fn a_live_text_shows_nothing_before_a_reading_and_after_it_comes_back() {
    let mut harness = Harness::new(
        Reading::default(),
        WindowState::new(Size::new(400.0, 300.0)),
        Instant::now(),
    );
    let mono = &mut crate::layout::tests::Mono::default();
    let load = UiId::panel("bar").with("load");
    let value = |harness: &mut Harness<Reading>, mono: &mut crate::layout::tests::Mono| {
        let tree = harness.accessibility_tree(mono);
        let node = harness.node_id(&load);
        tree.nodes
            .iter()
            .find(|(id, _)| *id == node)
            .map(|(_, node)| node.value().unwrap_or_default().to_owned())
    };
    harness.lay_out(mono);
    assert_eq!(
        value(&mut harness, mono).as_deref(),
        Some(""),
        "no reading yet: no value"
    );
    harness.send(Some(7));
    harness.lay_out(mono);
    assert_eq!(value(&mut harness, mono).as_deref(), Some("load 7%"));

    harness.send(None);
    harness.lay_out(mono);
    assert_eq!(value(&mut harness, mono), None, "the element is gone");
    harness.send(None);
    harness.lay_out(mono);
    assert_eq!(
        value(&mut harness, mono).as_deref(),
        Some(""),
        "back, with no old reading"
    );
}

/// A reading that arrives inside the cap, with nothing else after it, still
/// reaches the screen reader when the cap ends: the send that skipped its
/// build set a deadline, and that deadline alone, with no other event or
/// message, sends it (section 7, rule 7).
#[test]
fn a_held_reading_goes_out_by_the_deadline_alone() {
    let mut harness = Harness::new(
        Reading::default(),
        WindowState::new(Size::new(400.0, 300.0)),
        Instant::now(),
    );
    let mono = &mut crate::layout::tests::Mono::default();
    harness.step(DriverEvent::Accessibility(crate::AccessEvent::Activated));
    harness.lay_out(mono);
    harness.step(DriverEvent::Woken);
    let load = harness.node_id(&UiId::panel("bar").with("load"));
    harness.send(Some(1));
    harness.lay_out(mono);
    harness.step(DriverEvent::Woken);
    let _ = harness.driver_mut().take_accessibility_changes();

    harness.advance(Duration::from_millis(50));
    let next = harness.send(Some(2));
    let due = next.deadline.expect("the held reading sets a deadline");
    assert!(
        due > harness.now() && due <= harness.now() + Duration::from_millis(250),
        "{due:?}"
    );
    assert!(
        harness.driver_mut().take_accessibility_changes().is_empty(),
        "inside the cap nothing is sent"
    );
    // Only time passes: `advance` steps no event but the deadlines.
    harness.advance(Duration::from_millis(300));
    let sent: Vec<String> = harness
        .driver_mut()
        .take_accessibility_changes()
        .iter()
        .flat_map(|update| update.nodes.iter())
        .filter(|(id, _)| *id == load)
        .filter_map(|(_, node)| node.value().map(str::to_owned))
        .collect();
    assert_eq!(sent, ["load 2%"], "the deadline sent the held reading");
}

/// Where a live text shows is found by its reading, not by its sample,
/// which it never shows (section 10, rule 6).
#[test]
fn a_live_text_is_found_by_its_reading() {
    let mut harness = Harness::new(
        Reading::default(),
        WindowState::new(Size::new(400.0, 300.0)),
        Instant::now(),
    );
    let mono = &mut crate::layout::tests::Mono::default();
    harness.send(Some(3));
    harness.lay_out(mono);
    assert!(
        harness.runtime().text_bounds("load 3%").is_some(),
        "the reading is found"
    );
    assert!(
        harness.runtime().text_bounds("load 999%").is_none(),
        "the sample is not"
    );
}

/// A panel keyed as the window's root, with a node of its own: the root
/// stays the runtime's, and no two nodes share a node ID.
#[derive(Default)]
struct RootKeyed;

impl App for RootKeyed {
    fn hint_style(&self) -> crate::HintStyle {
        crate::app::tests::hint_style()
    }

    type Message = ();

    fn update(&mut self, (): (), _cx: &Context<'_, ()>) -> Effects<()> {
        Effects::none()
    }

    fn view(&self, view: &mut crate::view::View) {
        use crate::access::{Access, Role};
        use crate::element::Element;
        view.panel_with(UiId::panel("window"), Layer::Panels, (), |()| {
            Element::text("hello", crate::layout::tests::STYLE)
                .key("hello")
                .access(Access::label("hello"))
                .panel_node(Access::new(Role::Group, "Main"))
        });
    }

    fn window(&self) -> crate::app::WindowSpec {
        crate::app::WindowSpec::default()
    }
}

/// A panel keyed as the window's root gives no node of its own, so its
/// node never takes the root's ID (section 4, rule 4).
#[test]
fn a_panel_keyed_as_the_root_shares_no_node_id() {
    let mut harness = Harness::new(RootKeyed, WindowState::new(Size::new(400.0, 300.0)), Instant::now());
    let mono = &mut crate::layout::tests::Mono::default();
    harness.lay_out(mono);
    let tree = harness.accessibility_tree(mono);
    let mut ids: Vec<_> = tree.nodes.iter().map(|(id, _)| *id).collect();
    let all = ids.len();
    ids.sort_unstable_by_key(|id| id.0);
    ids.dedup();
    assert_eq!(ids.len(), all, "no node ID twice");
    let root = tree.tree.as_ref().expect("a whole tree").root;
    let window = tree
        .nodes
        .iter()
        .find(|(id, _)| *id == root)
        .expect("the root")
        .1
        .clone();
    assert!(!window.children().contains(&root), "the root is not its own child");
}
