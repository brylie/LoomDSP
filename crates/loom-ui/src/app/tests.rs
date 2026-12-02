use super::*;
use crate::event::DriverEvent;
use crate::headless::Harness;
use std::sync::{Arc, mpsc};
use std::time::Duration;

/// The minimal app's messages.
#[derive(Debug, Clone, PartialEq)]
enum Msg {
    /// Starts a watcher thread with the context's waker.
    Watch,
    /// What the watcher sends.
    Heard(u32),
    /// Records the window state from the context.
    Look,
}

/// An app that keeps every default method.
#[derive(Default)]
struct Minimal {
    seen: Vec<Msg>,
    windows: Vec<WindowState>,
    watcher: Option<std::thread::JoinHandle<()>>,
}

impl App for Minimal {
    fn hint_style(&self) -> crate::HintStyle {
        crate::app::tests::hint_style()
    }

    type Message = Msg;

    fn update(&mut self, message: Msg, cx: &Context<'_, Msg>) -> Effects<Msg> {
        self.seen.push(message.clone());
        match message {
            Msg::Watch => {
                let waker = cx.waker();
                self.watcher = Some(std::thread::spawn(move || {
                    waker.send(Msg::Heard(7));
                }));
            }
            Msg::Look => self.windows.push(cx.window()),
            Msg::Heard(_) => {}
        }
        Effects::none()
    }

    fn view(&self, _view: &mut View) {}

    fn window(&self) -> WindowSpec {
        WindowSpec::default()
    }
}

/// The defaults: no deadline, no message for a window event, no frames.
#[test]
fn an_app_with_the_defaults_sleeps_and_ignores_window_events() {
    let mut harness = Harness::new(
        Minimal::default(),
        WindowState::new(Size::new(10.0, 10.0)),
        Instant::now(),
    );
    assert!(harness.next().sleeps());
    let next = harness.step(DriverEvent::Window(WindowEvent::CloseRequested));
    assert!(next.sleeps());
    assert!(harness.app().seen.is_empty());
}

/// A watcher started with the context's waker reaches the app, and the
/// context shows the window as the runtime knows it.
#[test]
fn the_context_gives_a_waker_and_the_window() {
    let mut harness = Harness::new(
        Minimal::default(),
        WindowState::new(Size::new(320.0, 200.0)),
        Instant::now(),
    );
    harness.send(Msg::Watch);
    let mut heard = false;
    for _ in 0..1000 {
        harness.step(DriverEvent::Woken);
        if harness.app().seen.contains(&Msg::Heard(7)) {
            heard = true;
            break;
        }
        std::thread::sleep(Duration::from_millis(1));
    }
    assert!(heard, "the watcher's message arrived");
    harness.send(Msg::Look);
    assert_eq!(harness.app().windows, [WindowState::new(Size::new(320.0, 200.0))]);
}

/// A context made outside a runtime, as a test stepping one app makes it,
/// gives back what it was made with.
#[test]
fn a_context_made_by_hand_reads_back_what_it_was_given() {
    let (sender, _queue) = mpsc::channel::<Msg>();
    let waker = Waker::new(sender, Arc::new(|| {}));
    let now = Instant::now();
    let field = UiId::panel("inspector").with("field");
    let window = WindowState::new(Size::new(640.0, 480.0));
    let cx = Context::new(now, &waker, Some(field.clone()), window);
    assert_eq!(cx.now(), now);
    assert_eq!(cx.focused(), Some(&field));
    assert_eq!(cx.window(), window);
    assert!(
        cx.waker().send(Msg::Look),
        "the waker sends into the queue it was made with"
    );
}

/// An app whose one panel shows a count, and which notes, in each update,
/// whether the context's layout was current.
struct Counter {
    count: u32,
    laid_out: Vec<bool>,
}

impl App for Counter {
    fn hint_style(&self) -> crate::HintStyle {
        crate::app::tests::hint_style()
    }

    type Message = ();

    fn update(&mut self, _message: (), cx: &Context<'_, ()>) -> Effects<()> {
        self.laid_out.push(cx.laid_out());
        self.count += 1;
        Effects::none()
    }

    fn view(&self, view: &mut crate::View) {
        view.panel_with(UiId::panel("count"), crate::Layer::Panels, self.count, |count| {
            crate::Element::text(count.to_string(), crate::layout::tests::STYLE)
        });
    }

    fn window(&self) -> WindowSpec {
        WindowSpec::default()
    }
}

/// `Context::laid_out` is false in a turn after one that rebuilt the view
/// with no layout between them, and true once the driver laid it out, so an
/// app can wait for the draw before it reads the layout.
#[test]
fn the_context_says_whether_the_layout_is_current() {
    use crate::layout::tests::Mono;
    let window = crate::event::WindowState::new(loom_ui_core::Size::new(100.0, 50.0));
    let app = Counter {
        count: 0,
        laid_out: Vec::new(),
    };
    let mut harness = crate::headless::Harness::new(app, window, Instant::now());
    harness.lay_out(&mut Mono::default());
    harness.send(());
    harness.send(());
    harness.lay_out(&mut Mono::default());
    harness.send(());
    assert_eq!(harness.app().laid_out, [true, false, true]);
}

/// The hover text look every test app of this crate gives: dark text on a
/// light box, 12 px text, 6 px padding, at most 480 wide. A host fills its
/// own from its style tokens; tests write theirs here.
pub(crate) fn hint_style() -> crate::HintStyle {
    use loom_ui_core::{Color, TextStyle, Weight};
    crate::HintStyle {
        text: TextStyle {
            size: 12.0,
            line_height: 1.3,
            weight: Weight::Regular,
            tabular: false,
        },
        colour: Color::rgb(0.1, 0.1, 0.1),
        background: Color::rgb(0.95, 0.95, 0.95),
        border: Color::rgb(0.6, 0.6, 0.6),
        border_width: 1.0,
        radius: 4.0,
        padding: 6.0,
        max_width: 480.0,
        gap: 2.0,
        margin: 4.0,
    }
}
