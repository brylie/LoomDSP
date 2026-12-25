//! The window shell: a `winit` window, its GPU surface, and the loop that
//! drives the [`Runtime`].
//!
//! This is the one module of `kudelma-ui` that names `winit` and `wgpu`
//! (ui-layer.md, section 1, rule 6, and `tests/purity.rs`), behind the
//! `shell` feature. It draws nothing of its own and knows no toolkit for
//! the app's views: the app's side gives two traits.
//!
//! - [`Layers`] hears every window event as winit gives it, draws every
//!   frame into the [`Frame`] it is handed, and [reports](Report) the
//!   cursor, the input method's area, and when it wants a frame.
//! - [`Services`] gives what the runtime's driver needs that the shell
//!   does not own: the clipboard and the system's dialogs.
//!
//! The shell does the rest:
//!
//! - It makes the window hidden, sets up the GPU, draws the first frame,
//!   and only then shows the window.
//! - It turns winit's events into the runtime's (`events.rs`).
//! - It runs one turn for each, and draws only when a turn, the layers, or
//!   the system asks (`pacing.rs`).
//! - It wakes for wakers through winit's event loop proxy, and at the
//!   runtime's deadline.
//! - It runs background work on threads, captures frames offscreen, and
//!   ends the loop when the app quits.
//!
//! The ui-layer spec (`docs/design/ui-layer.md`, section 2) says what each
//! part is for. The shell is a driver, so it reads the clock and passes the moment
//! in; the runtime never does.

mod access;
mod contrast;
mod events;
mod gpu;
mod motion;
mod pacing;
mod steps;

pub use gpu::GpuError;
pub use pacing::Redraw;

use crate::app::{App, WindowSpec};
use crate::draw::Panels;
use crate::driver::Driver;
use crate::effect::{Choice, ClipboardText, FileRequest, Image, Job, NoGpu, Question, Reply};
use crate::event::{AccessEvent, DriverEvent, WindowState};
use crate::runtime::{Next, Runtime};
use crate::waker::Waker;
use events::Held;
use gpu::Gpu;
use kudelma_ui_core::{Cursor, Size};
use pacing::{Drawn, FrameKind, Pacing};
use std::fmt;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Instant;
use steps::{Steps, with_parts};
use winit::application::ApplicationHandler;
use winit::dpi::{LogicalPosition, LogicalSize};
use winit::event::{StartCause, WindowEvent as WinitEvent};
use winit::event_loop::{ActiveEventLoop, EventLoop, EventLoopProxy};
use winit::platform::modifier_supplement::KeyEventExtModifierSupplement;
use winit::window::{CursorIcon, Window, WindowId};

/// Where one frame goes: a texture view and the device that draws to it.
/// The window's frame and a capture both come as one.
pub struct Frame<'a> {
    /// The GPU device.
    pub device: &'a wgpu::Device,
    /// Its queue. Each layer submits its own work, in order.
    pub queue: &'a wgpu::Queue,
    /// The texture to draw into.
    pub view: &'a wgpu::TextureView,
    /// The texture's format.
    pub format: wgpu::TextureFormat,
    /// The device's generation: it moves on when a lost device is made
    /// again, and what was built for an older one must be built again
    /// (ui-layer.md, section 2, rule 12).
    pub generation: u64,
    /// Its size in logical pixels.
    pub size: Size,
    /// Physical pixels per logical pixel.
    pub scale: f32,
    /// True for a capture, drawn offscreen for the app; false for the
    /// window's own frame. A capture draws the window as it is now, laid
    /// out and painted as a frame is, so it shows any change since the
    /// last frame too. Layers keep a capture out of their frame pacing:
    /// it is not a frame the window showed.
    pub capture: bool,
    /// The shell's clock, for a layer to time what it draws: the app hands
    /// it to [`GpuFrame::clock`](crate::GpuFrame), so the runtime times each
    /// custom element's frame with it (ui-layer.md, section 3, rule 9).
    pub clock: fn() -> std::time::Instant,
}

/// What the layers lend each call: the app to read, a waker to post
/// messages with, and the window as the runtime knows it. A message posted
/// here runs on a turn of its own.
pub struct Parts<'a, A: App> {
    /// The app, to read.
    pub app: &'a A,
    /// Posts messages for the next turn.
    pub waker: &'a Waker<A::Message>,
    /// The window as the runtime knows it.
    pub window: WindowState,
    /// The window's panels, to lay out and paint with the typesetter the
    /// layers draw text with.
    pub panels: Panels<'a, A>,
}

use crate::event::Ime;

/// What the layers ask of the window. `None` keeps what it was.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Report {
    /// When they want a frame.
    pub redraw: Redraw,
    /// Input the layers hold for the runtime, in order: a control
    /// channel's scripted keys and pointer steps. The shell gives each one
    /// to the runtime as [`DriverEvent::Input`], one turn each, as it gives
    /// a real event, so a scripted event goes where a real one would: the
    /// runtime's Tab, its panel keys and fields, a custom element, then the
    /// app's shortcuts (ui-layer.md, section 6, rule 6; section 10, rule 6).
    pub input: Vec<ScriptedInput>,
}

/// What the shell does with a real pointer event ([`Layers::pointer_gate`]).
#[derive(Debug, Clone, PartialEq)]
pub enum Gate {
    /// The runtime routes it, as always.
    Pass,
    /// It is dropped: the runtime never hears it.
    Hold,
    /// The runtime routes this input first, one turn each; then the gate
    /// is asked again for the event, and it goes on as that answer says.
    After(Vec<ScriptedInput>),
}

/// One input event the layers hold for the runtime ([`Report::input`]).
#[derive(Debug, Clone, PartialEq)]
pub struct ScriptedInput {
    /// The event.
    pub event: kudelma_ui_core::Event,
    /// Where the pointer is with it, in window logical pixels: a scripted
    /// pointer's own place. `None` keeps the window's pointer, as for a
    /// scripted key.
    pub at: Option<kudelma_ui_core::Point>,
}

impl From<kudelma_ui_core::Event> for ScriptedInput {
    /// An event with the window's own pointer.
    fn from(event: kudelma_ui_core::Event) -> Self {
        Self { event, at: None }
    }
}

/// What winit calls `cursor`. This is the only place our shapes meet
/// winit's.
fn icon(cursor: Cursor) -> CursorIcon {
    match cursor {
        Cursor::Default => CursorIcon::Default,
        Cursor::Grab => CursorIcon::Grab,
        Cursor::Grabbing => CursorIcon::Grabbing,
        Cursor::Pointer => CursorIcon::Pointer,
        Cursor::Crosshair => CursorIcon::Crosshair,
        Cursor::Text => CursorIcon::Text,
        Cursor::NotAllowed => CursorIcon::NotAllowed,
        Cursor::ResizeHorizontal => CursorIcon::EwResize,
        Cursor::ResizeVertical => CursorIcon::NsResize,
        Cursor::ResizeDiagonal => CursorIcon::NwseResize,
    }
}

/// The GPU and window, lent once when the window opens, for layers that
/// build their renderer or connect to the window's services.
pub struct Opened<'a> {
    /// The window.
    pub window: &'a Arc<Window>,
    /// The adapter the device came from.
    pub adapter: &'a wgpu::Adapter,
    /// The GPU device.
    pub device: &'a wgpu::Device,
    /// Its queue.
    pub queue: &'a wgpu::Queue,
    /// The format the window's frames are drawn in.
    pub format: wgpu::TextureFormat,
}

/// What draws the window: everything the app shows, in order.
pub trait Layers<A: App> {
    /// The window and its GPU are ready. Called once, before the first
    /// turn, the first frame, and the window is shown.
    fn open(&mut self, _parts: Parts<'_, A>, _opened: &Opened<'_>) {}

    /// A window event, as winit gave it. Called before the shell turns it
    /// into the runtime's events, so the app's side can keep its own copy.
    fn window_event(&mut self, _parts: Parts<'_, A>, _event: &WinitEvent) {}

    /// A real pointer event, with where the pointer is, before the runtime
    /// routes it: the layers may let it through, hold it back, or route
    /// input of their own before it. An app whose script drives a pointer
    /// uses this so the person at the computer wins: it holds real pointer
    /// events while a scripted command runs, and lets go of what the
    /// script held before the next real one. By default every event
    /// passes.
    fn pointer_gate(
        &mut self,
        _parts: Parts<'_, A>,
        _event: &kudelma_ui_core::Event,
        _pointer: Option<kudelma_ui_core::Point>,
    ) -> Gate {
        Gate::Pass
    }

    /// Draws a whole frame into `frame.view`, the clear included. Called
    /// for the window and for a capture, so it never assumes the screen.
    fn draw(&mut self, parts: Parts<'_, A>, frame: &Frame<'_>);

    /// What the layers want of the window now. Asked after each turn and
    /// each frame, with the parts, so the layers can post what the window's
    /// events gave them since.
    fn report(&mut self, _parts: Parts<'_, A>) -> Report {
        Report::default()
    }
}

/// The desktop's services that the runtime's driver needs and the shell
/// does not own: the system's dialogs. Each answer goes back through the
/// waker, for a later turn. The clipboard is the shell's own
/// ([`crate::clipboard`]), so it is not here.
pub trait Services<M> {
    /// Shows a file dialog.
    fn file_dialog(&mut self, request: FileRequest, reply: Reply<Option<PathBuf>, M>, waker: &Waker<M>);
    /// Asks a question.
    fn ask(&mut self, question: Question, reply: Reply<Choice, M>, waker: &Waker<M>);
}

/// Services for an app that uses none: every dialog is dismissed. For
/// examples and tests.
#[derive(Debug, Default, Clone, Copy)]
pub struct NoServices;

impl<M> Services<M> for NoServices {
    fn file_dialog(&mut self, _request: FileRequest, reply: Reply<Option<PathBuf>, M>, waker: &Waker<M>) {
        waker.send(reply.give(None));
    }

    fn ask(&mut self, _question: Question, reply: Reply<Choice, M>, waker: &Waker<M>) {
        waker.send(reply.give(None));
    }
}

/// How the window starts.
#[derive(Debug)]
pub struct Options<M> {
    /// Its inside, in logical pixels.
    pub size: Size,
    /// The app's ID on a Linux desktop, which sets the Wayland app ID and
    /// the X11 window class. It must be the name of the app's `.desktop`
    /// file, or the desktop shows the window as a second app with no icon.
    /// Other systems take the ID from the app's own file and ignore this.
    pub app_id: Option<&'static str>,
    /// The messages of the first turn, in order: the app's way to start
    /// work before anything else happens, since there is no waker before
    /// the window exists.
    pub first: Vec<M>,
    /// Build and send the accessibility tree from the start, as if a screen
    /// reader listened: for measuring what the tree costs (`--measure-tree`).
    pub reader: bool,
}

/// Why the shell stopped with an error.
#[derive(Debug)]
pub enum Error {
    /// winit's event loop failed.
    EventLoop(String),
    /// The window could not be made.
    Window(String),
    /// The window has no GPU to draw with.
    Gpu(GpuError),
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EventLoop(why) => write!(f, "the event loop failed: {why}"),
            Self::Window(why) => write!(f, "the window could not be made: {why}"),
            Self::Gpu(error) => error.fmt(f),
        }
    }
}

impl std::error::Error for Error {}

/// Runs `app` in a window until it quits, with `layers` drawing, and `services` for the clipboard and
/// dialogs. Call it from the main thread, as the window systems require.
pub fn run<A, L, S>(app: A, layers: L, services: S, options: Options<A::Message>) -> Result<(), Error>
where
    A: App,
    A::Message: Send + 'static,
    L: Layers<A>,
    S: Services<A::Message>,
{
    let event_loop = EventLoop::<ShellEvent>::with_user_event()
        .build()
        .map_err(|error| Error::EventLoop(error.to_string()))?;
    let mut handler = Handler {
        start: Some(app),
        layers,
        driver: ShellDriver {
            services,
            clipboard: crate::clipboard::Clipboard::system(),
            access: None,
            window: None,
            title: String::new(),
            note: None,
            captures: Vec::new(),
            exit: false,
        },
        proxy: event_loop.create_proxy(),
        options,
        live: None,
        held: Held::default(),
        shown: false,
        pacing: Pacing::default(),
        motion: motion::MotionState::default(),
        contrast: contrast::ContrastState::default(),
        steps: Steps::default(),
        error: None,
    };
    event_loop
        .run_app(&mut handler)
        .map_err(|error| Error::EventLoop(error.to_string()))?;
    handler.error.map_or(Ok(()), Err)
}

/// What the event loop is woken with from outside it.
#[derive(Debug, Clone, PartialEq)]
enum ShellEvent {
    /// A waker sent the runtime a message.
    Woken,
    /// A screen reader started, asked for something, or left.
    Access(AccessEvent),
    /// A read of the system's motion setting that ran on its own thread
    /// returned: its answer, or `None` for a failure.
    Motion(Option<crate::Motion>),
    /// A read of the system's contrast setting that ran on its own thread
    /// returned: its answer, or `None` for a failure.
    Contrast(Option<crate::Contrast>),
}

impl From<AccessEvent> for ShellEvent {
    fn from(event: AccessEvent) -> Self {
        Self::Access(event)
    }
}

impl From<accesskit_winit::Event> for ShellEvent {
    fn from(event: accesskit_winit::Event) -> Self {
        Self::Access(access::event(event.window_event))
    }
}

/// The window and what lives with it, once the event loop resumes.
struct Live<A: App> {
    /// The window.
    window: Arc<Window>,
    /// Its GPU.
    gpu: Gpu,
    /// The runtime, holding the app.
    runtime: Runtime<A>,
}

/// The shell's event loop handler.
struct Handler<A: App, L, S> {
    /// The app, until the window exists.
    start: Option<A>,
    /// What draws.
    layers: L,
    /// What carries out the runtime's effects.
    driver: ShellDriver<A::Message, S>,
    /// Wakes the loop from a waker's thread.
    proxy: EventLoopProxy<ShellEvent>,
    /// How the window starts.
    options: Options<A::Message>,
    /// The window, once made.
    live: Option<Live<A>>,
    /// The pointer and modifiers, between events.
    held: Held,
    /// What the window was last set to, and the layers' input still to run.
    steps: Steps,
    /// A frame has been shown in the window, so a capture has one to show.
    shown: bool,
    /// The redraw rule.
    pacing: Pacing,
    /// The system's motion setting, and the read in flight.
    motion: motion::MotionState,
    /// The system's contrast setting, and the read in flight.
    contrast: contrast::ContrastState,
    /// What stopped the loop, if anything failed.
    error: Option<Error>,
}

impl<A, L, S> Handler<A, L, S>
where
    A: App,
    A::Message: Send + 'static,
    L: Layers<A>,
    S: Services<A::Message>,
{
    /// Makes the window hidden, its GPU, and the runtime; draws the first
    /// frame; then shows the window.
    fn start(&mut self, event_loop: &ActiveEventLoop) -> Result<(), Error> {
        let Some(app) = self.start.take() else {
            return Ok(());
        };
        let attributes = steps::attributes(&app.window(), self.options.size, self.options.app_id);
        let window = Arc::new(
            event_loop
                .create_window(attributes)
                .map_err(|error| Error::Window(error.to_string()))?,
        );
        let gpu = Gpu::new(window.clone()).map_err(Error::Gpu)?;
        let scale = window.scale_factor() as f32;
        // The first read of the motion setting, before the first turn, so
        // the first frame already follows it.
        self.read_motion(true);
        self.read_contrast();
        let state = WindowState {
            size: events::logical(window.inner_size(), scale),
            scale,
            focused: true,
            frame: monitor_frame(&window),
            motion: self.motion.value(),
            contrast: self.contrast.value(),
        };
        let proxy = Mutex::new(self.proxy.clone());
        let wake = Arc::new(move || {
            if let Ok(proxy) = proxy.lock() {
                // Fails only once the loop has ended, when nothing waits.
                let _ = proxy.send_event(ShellEvent::Woken);
            }
        });
        self.driver.window = Some(window.clone());
        let runtime = Runtime::new(app, state, wake);
        // The screen reader's adapter, while the window is still hidden, as
        // AccessKit requires (section 7, rule 11). A screen reader that
        // starts gets the last whole tree at once; its actions and its
        // leaving come through the event loop.
        let tree = access::SharedTree::default();
        let activation = access::Activation {
            tree: tree.clone(),
            proxy: self.proxy.clone(),
        };
        let adapter =
            accesskit_winit::Adapter::with_mixed_handlers(event_loop, &window, activation, self.proxy.clone());
        self.driver.access = Some((adapter, tree));
        let live = self.live.insert(Live {
            window: window.clone(),
            gpu,
            runtime,
        });
        {
            let opened = Opened {
                window: &live.window,
                adapter: &live.gpu.adapter,
                device: &live.gpu.device.device,
                queue: &live.gpu.device.queue,
                format: live.gpu.device.format,
            };
            with_parts(&mut live.runtime, |parts| self.layers.open(parts, &opened));
            let waker = live.runtime.waker();
            for message in std::mem::take(&mut self.options.first) {
                waker.send(message);
            }
        }
        if self.options.reader {
            self.turn(event_loop, DriverEvent::Accessibility(crate::AccessEvent::Activated));
        }
        self.turn(event_loop, DriverEvent::Woken);
        self.draw(event_loop, FrameKind::Asked);
        window.set_visible(true);
        Ok(())
    }

    /// Reads the system's motion setting: at once where the platform
    /// answers at once, or on a thread of its own where it can wait, whose
    /// answer comes back as [`ShellEvent::Motion`]. Returns the new value
    /// if it changed now (ui-layer.md, section 2, rule 12).
    fn read_motion(&mut self, first: bool) -> Option<crate::Motion> {
        match motion::platform() {
            motion::Platform::Now(read) => self.motion.read_now(read(), first),
            motion::Platform::Waits(read) => {
                let (start, changed) = self.motion.begin(Instant::now(), first);
                // A read starts only when none is out (`MotionState::begin`),
                // so a bus that hangs holds at most this one thread, and a
                // read on focus waits for it rather than starting another.
                if start {
                    let proxy = self.proxy.clone();
                    std::thread::spawn(move || {
                        // Fails only once the loop has ended, when nothing waits.
                        let _ = proxy.send_event(ShellEvent::Motion(read()));
                    });
                }
                changed
            }
            motion::Platform::None => None,
        }
    }

    /// Reads the system's contrast setting, as [`Self::read_motion`] reads
    /// motion: at once, or on a thread of its own whose answer comes back as
    /// [`ShellEvent::Contrast`]. Returns the new value if it changed now.
    fn read_contrast(&mut self) -> Option<crate::Contrast> {
        match contrast::platform() {
            contrast::Platform::Now(read) => self.contrast.answered(read()),
            contrast::Platform::Waits(read) => {
                if self.contrast.begin() {
                    let proxy = self.proxy.clone();
                    std::thread::spawn(move || {
                        // Fails only once the loop has ended, when nothing waits.
                        let _ = proxy.send_event(ShellEvent::Contrast(read()));
                    });
                }
                None
            }
            contrast::Platform::None => None,
        }
    }

    /// Tells the runtime the contrast setting changed.
    fn contrast_changed(&mut self, event_loop: &ActiveEventLoop, changed: Option<crate::Contrast>) {
        if let Some(contrast) = changed {
            self.turn(event_loop, DriverEvent::Window(crate::WindowEvent::Contrast(contrast)));
        }
    }

    /// Tells the runtime the motion setting changed.
    fn motion_changed(&mut self, event_loop: &ActiveEventLoop, changed: Option<crate::Motion>) {
        if let Some(motion) = changed {
            self.turn(event_loop, DriverEvent::Window(crate::WindowEvent::Motion(motion)));
        }
    }

    /// Runs one turn for `event`, and the turns its waiting messages need;
    /// then carries out what they asked.
    fn turn(&mut self, event_loop: &ActiveEventLoop, event: DriverEvent) {
        self.run(|runtime, driver| runtime.handle(event, Instant::now(), driver));
        self.after(event_loop);
    }

    /// Runs one turn with `first`, and the turns its waiting messages need,
    /// and asks for the frame they want.
    fn run(&mut self, first: impl FnOnce(&mut Runtime<A>, &mut ShellDriver<A::Message, S>) -> Next) {
        let Some(live) = self.live.as_mut() else {
            return;
        };
        let next = settle(&mut live.runtime, &mut self.driver, first);
        if self.pacing.turn(&next) {
            live.window.request_redraw();
        }
    }

    /// What the layers do with the real pointer event `event`.
    fn gate(&mut self, event: &kudelma_ui_core::Event, pointer: Option<kudelma_ui_core::Point>) -> Gate {
        let Some(live) = self.live.as_mut() else {
            return Gate::Pass;
        };
        steps::gate(&mut live.runtime, &mut self.layers, event, pointer)
    }

    /// Captures what was asked, applies the layers' report, and ends the
    /// loop once the app has quit.
    fn after(&mut self, event_loop: &ActiveEventLoop) {
        loop {
            self.report(event_loop);
            // Then the layers' input, one turn each, as the window's own
            // would come, with what each turn reports applied after it.
            let quit = self.driver.exit || self.live.as_ref().is_none_or(|live| live.runtime.exited());
            let Some(event) = self.steps.next_scripted(quit, self.held.pointer) else {
                break;
            };
            self.run(|runtime, driver| runtime.handle(event, Instant::now(), driver));
        }
    }

    /// One pass of [`after`](Self::after): the captures, then the layers'
    /// report applied.
    fn report(&mut self, event_loop: &ActiveEventLoop) {
        let Some(live) = self.live.as_mut() else {
            return;
        };
        for reply in due_captures(self.shown, &mut self.driver.captures) {
            let waker = live.runtime.waker();
            let window = live.runtime.window();
            let (app, panels) = live.runtime.parts();
            let layers = &mut self.layers;
            let image = gpu::capture(&live.gpu.device, live.window.inner_size(), window.scale, |frame| {
                layers.draw(
                    Parts {
                        app,
                        waker: &waker,
                        window,
                        panels,
                    },
                    frame,
                );
            });
            waker.send(reply.give(image.ok_or(NoGpu)));
        }
        let (layers, pacing) = (&mut self.layers, &mut self.pacing);
        let calls = self.steps.report(&mut live.runtime, layers, pacing, self.driver.exit);
        if let Some(cursor) = calls.cursor {
            live.window.set_cursor(icon(cursor));
        }
        match calls.ime {
            Some(Ime::Off) => live.window.set_ime_allowed(false),
            Some(Ime::On { area }) => {
                live.window.set_ime_allowed(true);
                live.window.set_ime_cursor_area(
                    LogicalPosition::new(area.x, area.y),
                    LogicalSize::new(area.width, area.height),
                );
            }
            None => {}
        }
        if calls.redraw {
            live.window.request_redraw();
        }
        if calls.exit {
            event_loop.exit();
        }
    }

    /// Draws one frame: first the turn the runtime needs for it, then the
    /// layers into the window, then the `Presented` turn.
    fn draw(&mut self, event_loop: &ActiveEventLoop, kind: FrameKind) {
        let Some(live) = self.live.as_mut() else {
            return;
        };
        if let Some(event) = steps::frame_event(kind) {
            // This frame is the one the turn says to draw, so the turn asks
            // for no other, and an animation's next frame is asked for
            // after this one.
            let next = live.runtime.handle(event, Instant::now(), &mut self.driver);
            self.pacing.frame_turn(&next);
        }
        let waker = live.runtime.waker();
        let window = live.runtime.window();
        let (app, panels) = live.runtime.parts();
        let layers = &mut self.layers;
        let now = Instant::now();
        let drawn = live.gpu.frame(window.size, window.scale, &live.window, now, |frame| {
            layers.draw(
                Parts {
                    app,
                    waker: &waker,
                    window,
                    panels,
                },
                frame,
            );
        });
        // What the app hears of its graphics, and the title's note while
        // they are not drawing, which the system draws (section 2, rule 12).
        let news = live.gpu.recovery.take_news();
        if !news.is_empty() {
            self.driver.title_note(live.gpu.recovery.title_note());
            for graphics in news {
                self.turn(
                    event_loop,
                    DriverEvent::Window(crate::event::WindowEvent::Graphics(graphics)),
                );
            }
        }
        if drawn == Drawn::Shown {
            self.shown = true;
            self.turn(event_loop, DriverEvent::Presented);
        }
        if let Some(live) = self.live.as_ref()
            && self.pacing.frame_ended(drawn, live.runtime.waits_for_draw())
        {
            live.window.request_redraw();
        }
    }

    /// A key press or release, as the runtime's event.
    fn key(&mut self, event_loop: &ActiveEventLoop, event: &winit::event::KeyEvent, synthetic: bool) {
        let key = event.key_without_modifiers();
        let converted = events::key(
            &key,
            event.physical_key,
            event.state,
            event.repeat,
            event.text.as_deref(),
            synthetic,
            self.held.modifiers,
        );
        if let Some(converted) = converted {
            let pointer = self.held.pointer;
            self.turn(
                event_loop,
                DriverEvent::Input {
                    event: converted,
                    pointer,
                },
            );
        } else {
            // No turn ran, but the layers heard the event, so what they
            // report still applies now.
            self.after(event_loop);
        }
    }
}

impl<A, L, S> ApplicationHandler<ShellEvent> for Handler<A, L, S>
where
    A: App,
    A::Message: Send + 'static,
    L: Layers<A>,
    S: Services<A::Message>,
{
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if let Err(error) = self.start(event_loop) {
            self.error = Some(error);
            event_loop.exit();
        }
    }

    fn new_events(&mut self, event_loop: &ActiveEventLoop, cause: StartCause) {
        if let StartCause::ResumeTimeReached { .. } = cause {
            let due = self.pacing.due(Instant::now());
            if due.redraw
                && let Some(live) = self.live.as_ref()
            {
                live.window.request_redraw();
            }
            if due.deadline {
                self.turn(event_loop, DriverEvent::DeadlineReached);
            }
            // A try to make a lost device again is due: a frame makes it.
            if let Some(live) = self.live.as_ref()
                && live.gpu.recovery.next_try().is_some_and(|at| at <= Instant::now())
            {
                live.window.request_redraw();
            }
            // The first motion read had its time, with no answer.
            let changed = self.motion.tick(Instant::now());
            self.motion_changed(event_loop, changed);
        }
    }

    fn user_event(&mut self, event_loop: &ActiveEventLoop, event: ShellEvent) {
        match event {
            ShellEvent::Woken => self.turn(event_loop, DriverEvent::Woken),
            ShellEvent::Access(event) => self.turn(event_loop, DriverEvent::Accessibility(event)),
            ShellEvent::Motion(answer) => {
                let changed = self.motion.answered(answer);
                self.motion_changed(event_loop, changed);
            }
            ShellEvent::Contrast(answer) => {
                let changed = self.contrast.answered(answer);
                self.contrast_changed(event_loop, changed);
            }
        }
    }

    fn window_event(&mut self, event_loop: &ActiveEventLoop, _id: WindowId, event: WinitEvent) {
        let Some(live) = self.live.as_mut() else {
            return;
        };
        // The screen reader's adapter hears every event first, as AccessKit
        // asks: focus, and on some platforms the window's bounds.
        if let Some((adapter, _)) = self.driver.access.as_mut() {
            adapter.process_event(&live.window, &event);
        }
        with_parts(&mut live.runtime, |parts| self.layers.window_event(parts, &event));
        match &event {
            WinitEvent::RedrawRequested => {
                let kind = self.pacing.frame_begins();
                self.draw(event_loop, kind);
                return;
            }
            WinitEvent::Resized(size) => live.gpu.resize(*size),
            // The window may be on another display now, with another rate.
            WinitEvent::Moved(_) | WinitEvent::ScaleFactorChanged { .. } => {
                let frame = monitor_frame(&live.window);
                if frame != live.runtime.window().frame {
                    live.runtime.set_frame(frame);
                }
            }
            WinitEvent::KeyboardInput {
                event, is_synthetic, ..
            } => {
                let (event, synthetic) = (event.clone(), *is_synthetic);
                self.key(event_loop, &event, synthetic);
                return;
            }
            _ => {}
        }
        let scale = live.window.scale_factor() as f32;
        let converted = events::driver_events(&event, scale, &mut self.held);
        if converted.is_empty() {
            // No turn runs, but the layers heard the event, so what they
            // report (a cursor, the input method's area, a redraw) still
            // applies now.
            self.after(event_loop);
        }
        steps::gated_turns(converted, self.held.pointer, self, Self::gate, |shell, event| {
            shell.turn(event_loop, event)
        });
        // The window gained focus: read the motion setting again, as a
        // player comes back from the system's settings.
        if matches!(event, WinitEvent::Focused(true)) {
            let changed = self.read_motion(false);
            self.motion_changed(event_loop, changed);
            let changed = self.read_contrast();
            self.contrast_changed(event_loop, changed);
        }
    }

    fn about_to_wait(&mut self, event_loop: &ActiveEventLoop) {
        let retry = self.live.as_ref().and_then(|live| live.gpu.recovery.next_try());
        // The first motion read's time is up then, if it has not answered.
        let retry = match (retry, self.motion.deadline()) {
            (Some(a), Some(b)) => Some(a.min(b)),
            (a, b) => a.or(b),
        };
        event_loop.set_control_flow(steps::control_flow(steps::wait_for_retry(self.pacing.wait(), retry)));
    }
}

/// The captures to draw now: all of them once a frame has been `shown`,
/// none before. A capture draws the window as it is now, and before the
/// first frame the window is not on screen yet, so it waits for that frame
/// rather than give an image of a window nobody saw.
fn due_captures<R>(shown: bool, captures: &mut Vec<R>) -> Vec<R> {
    if shown { std::mem::take(captures) } else { Vec::new() }
}

/// Runs one turn with `first`, then a turn for each batch of messages
/// still waiting, and gives what is next once they have all run. A turn
/// that drew keeps its draw.
fn settle<A: App, D: Driver<A::Message>>(
    runtime: &mut Runtime<A>,
    driver: &mut D,
    first: impl FnOnce(&mut Runtime<A>, &mut D) -> Next,
) -> Next {
    let mut next = first(runtime, driver);
    while next.again && !runtime.exited() {
        let more = runtime.handle(DriverEvent::Woken, Instant::now(), driver);
        next = Next {
            draw: next.draw || more.draw,
            ..more
        };
    }
    next
}

/// How long one frame lasts on the display `window` is on now.
fn monitor_frame(window: &Window) -> std::time::Duration {
    events::frame_period(
        window
            .current_monitor()
            .and_then(|monitor| monitor.refresh_rate_millihertz()),
    )
}

/// The runtime's driver in the window: the shell's own effects, and the
/// app's [`Services`] for the rest.
struct ShellDriver<M, S> {
    /// The dialogs.
    services: S,
    /// The clipboard: the system's, one for the process.
    clipboard: crate::clipboard::Clipboard,
    /// The screen reader's adapter and the last whole tree, once the window
    /// exists.
    access: Option<(accesskit_winit::Adapter, access::SharedTree)>,
    /// The window, for its title and limits.
    window: Option<Arc<Window>>,
    /// The title the app last set.
    title: String,
    /// The note the title carries while graphics are not drawing.
    note: Option<&'static str>,
    /// Captures asked for in this turn, drawn after it.
    captures: Vec<Reply<Result<Image, NoGpu>, M>>,
    /// The app asked to quit.
    exit: bool,
}

impl<M, S> ShellDriver<M, S> {
    /// Sets the note the window's title carries while graphics are not
    /// drawing, after the app's own title, and takes it away with `None`
    /// (ui-layer.md, section 2, rule 12).
    fn title_note(&mut self, note: Option<&'static str>) {
        if self.note == note {
            return;
        }
        self.note = note;
        if let Some(window) = &self.window {
            window.set_title(&gpu::recovery::titled(&self.title, note));
        }
    }
}

impl<M: Send + 'static, S: Services<M>> Driver<M> for ShellDriver<M, S> {
    fn window(&mut self, spec: &WindowSpec) {
        self.title.clone_from(&spec.title);
        if let Some(window) = &self.window {
            window.set_title(&gpu::recovery::titled(&spec.title, self.note));
            window.set_min_inner_size(spec.min_size.map(|min| LogicalSize::new(min.width, min.height)));
        }
    }

    /// Answered from the clipboard's thread, on a later turn.
    fn clipboard_write(&mut self, text: String, written: crate::Written) {
        self.clipboard.write(text, move |answer| written.give(answer));
    }

    /// Answered from the clipboard's thread, through the waker, on a later
    /// turn.
    fn clipboard_read(&mut self, reply: Reply<ClipboardText, M>, waker: &Waker<M>) {
        let waker = waker.clone();
        self.clipboard.read(move |text| {
            waker.send(reply.give(text));
        });
    }

    fn clipboard_paste(&mut self, paste: crate::Paste) {
        self.clipboard.read(move |text| paste.give(text));
    }

    fn file_dialog(&mut self, request: FileRequest, reply: Reply<Option<PathBuf>, M>, waker: &Waker<M>) {
        self.services.file_dialog(request, reply, waker);
    }

    fn ask(&mut self, question: Question, reply: Reply<Choice, M>, waker: &Waker<M>) {
        self.services.ask(question, reply, waker);
    }

    /// Kept for after the turn, when the shell has the layers to draw with.
    fn capture(&mut self, reply: Reply<Result<Image, NoGpu>, M>, _waker: &Waker<M>) {
        self.captures.push(reply);
    }

    fn work(&mut self, job: Job<M>, waker: &Waker<M>) {
        let waker = waker.clone();
        thread::spawn(move || job.run(&waker));
    }

    fn exit(&mut self) {
        self.exit = true;
    }

    /// Keeps the whole tree for a screen reader that starts later, and
    /// applies what the adapter is owed, if a screen reader listens.
    fn accessibility(&mut self, whole: accesskit::TreeUpdate, changes: Option<accesskit::TreeUpdate>) {
        if let Some((adapter, tree)) = self.access.as_mut()
            && let Some(update) = tree.hand_over(whole, changes)
        {
            adapter.update_if_active(|| update);
        }
    }
}

#[cfg(test)]
mod tests;
