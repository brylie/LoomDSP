//! What a driver tells the runtime.
//!
//! There are two levels of event. What an element receives is
//! [`kudelma_ui_core::Event`]: the pointer, the keys, and the window losing
//! focus. What a driver sends the runtime is a [`DriverEvent`]: one of
//! those element events, or something about the window as a whole, or a
//! reason to run a turn. No element handles a resize or a dropped file
//! itself, so those live here and not in `kudelma-ui-core`.

use kudelma_ui_core::{Event, Point, Size, UiId};
use std::path::PathBuf;
use std::time::Duration;

/// One thing a driver tells the runtime.
#[derive(Debug, Clone, PartialEq)]
pub enum DriverEvent {
    /// An event for the elements. The pointer's place travels beside it, in
    /// logical pixels, because a key event can depend on where the pointer
    /// is and only the driver knows when something covers it. `None` means
    /// no element may see the pointer (see `kudelma_ui_core`'s input module).
    Input {
        /// The event.
        event: Event,
        /// Where the pointer is, or `None`.
        pointer: Option<Point>,
    },
    /// Something happened to the window as a whole.
    Window(WindowEvent),
    /// The system wants a frame the runtime did not ask for: the window was
    /// uncovered or resized. The turn runs no update and says to draw, and
    /// the driver draws that frame at once, asking for no other. A frame
    /// the driver asked for because a turn said to draw is drawn when it
    /// comes, with no `RedrawRequested` (see [`crate::Next`]).
    RedrawRequested,
    /// One animation frame. A driver sends one per display refresh, only
    /// while the runtime asks for frames. Draws, and runs no update.
    Frame,
    /// A frame has been drawn and shown. Sent once for each frame drawn,
    /// after it is on screen, and only for a frame that began after the
    /// latest turn that said to draw. A message waiting for the next frame
    /// to be shown arrives on this event, so a `Presented` for an older
    /// frame would deliver it before its frame is on screen.
    Presented,
    /// A waker sent a message, which is already in the queue.
    Woken,
    /// The driver woke at the time the runtime asked for.
    DeadlineReached,
    /// A screen reader started, asked for something, or left. The turn
    /// runs the app's message for it (`App::accessibility_event`).
    Accessibility(AccessEvent),
}

/// What a screen reader did, as the platform's adapter reports it.
#[derive(Debug, Clone, PartialEq)]
pub enum AccessEvent {
    /// A screen reader started listening. The driver has handed it the
    /// last whole tree, or nothing when there was none yet; the runtime
    /// sends a whole tree next.
    Activated,
    /// A screen reader asked for an action on a node: as the driver hands
    /// it to the runtime, and as the runtime hands it on when the tree holds
    /// no node with that ID.
    Action(accesskit::ActionRequest),
    /// A screen reader asked for an action on a node of the tree, which the
    /// runtime did not carry out itself: the request, and the node's UI ID
    /// (section 7, rule 6).
    Request {
        /// The request as the screen reader made it.
        request: accesskit::ActionRequest,
        /// The UI ID of the node it names.
        target: UiId,
    },
    /// The screen reader left. Not every platform says so: macOS does not.
    Deactivated,
}

/// Something that happened to the window as a whole.
#[derive(Debug, Clone, PartialEq)]
pub enum WindowEvent {
    /// The window's inside has this size, in logical pixels. It updates the
    /// runtime's window state and does not draw: the drawing comes from the
    /// `RedrawRequested` the window system sends after a resize, as macOS,
    /// Windows, and Linux window systems do through `winit`. A driver whose
    /// system sends none, such as a host's window, sends `RedrawRequested`
    /// itself after the resize.
    Resized(Size),
    /// The display's scale factor changed: the window moved to another
    /// display, or its settings changed. Like a resize, it does not draw by
    /// itself.
    ScaleChanged(f32),
    /// The window became the one that takes the keys (`true`), or stopped
    /// being it (`false`).
    Focused(bool),
    /// The window stopped showing (`true`): it was hidden, minimised, or
    /// covered whole, as a plugin host may do to its window at any time.
    /// `false` when it shows again. A capture a custom element holds ends
    /// with a cancel when it hides (section 9, rule 1).
    Hidden(bool),
    /// The user asked to close the window.
    CloseRequested,
    /// A file was dropped on the window.
    FileDropped(PathBuf),
    /// The window's graphics stopped, could not restart, or are back
    /// (ui-layer.md, section 2, rule 12). The patch and the audio carry on
    /// throughout; the app says so in its status line.
    Graphics(Graphics),
    /// The system's motion setting, as the driver read it (ui-layer.md,
    /// section 2, rule 12). The runtime stores it as it stores a resize.
    Motion(Motion),
    /// The system's contrast setting, as the driver read it (ui-layer.md,
    /// section 2, rule 12). The runtime stores it as it stores a resize.
    Contrast(Contrast),
}

/// The system's increased-contrast setting, as a driver reads it
/// (ui-layer.md, section 2, rule 12; visual-system.md, Surfaces).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Contrast {
    /// The system asks for more contrast.
    More,
    /// The system shows the usual contrast.
    Standard,
    /// The system gives no setting, or the driver cannot read it yet: the
    /// usual contrast is shown.
    #[default]
    Unknown,
}

/// The system's reduced-motion setting, as a driver reads it (ui-layer.md,
/// section 2, rule 12; preferences.md, Reduced motion).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Motion {
    /// The system asks for reduced motion.
    Reduce,
    /// The system shows full motion.
    Allow,
    /// The system gives no setting, or the driver cannot read it: a
    /// headless harness, a plugin's host window, or a read that failed.
    #[default]
    Unknown,
    /// The first read is on its way, for at most 500 ms: only a driver
    /// whose read can wait (the desktop portal on Linux) reports it, and
    /// the app treats it as reduced, the safe side.
    Reading,
}

/// What happened to the window's graphics device.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Graphics {
    /// The device was lost, and a new one is being made.
    Restarting,
    /// A new device could not be made; the shell keeps trying.
    Failed,
    /// A new device drew its first frame.
    Restored,
}

/// What the runtime knows about its window.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct WindowState {
    /// The inside of the window, in logical pixels.
    pub size: Size,
    /// Physical pixels per logical pixel.
    pub scale: f32,
    /// True while the window takes the keys.
    pub focused: bool,
    /// How long one frame of its display lasts. A driver that knows the
    /// display's rate sets it; the rest keep [`WindowState::FRAME`].
    pub frame: Duration,
    /// The system's motion setting, as the driver last reported it.
    pub motion: Motion,
    /// The system's contrast setting, as the driver last reported it.
    pub contrast: Contrast,
}

impl WindowState {
    /// The frame period of a display whose rate is not known: 16 ms, about
    /// 60 frames a second.
    pub const FRAME: Duration = Duration::from_millis(16);

    /// A window of `size` logical pixels at scale 1, with focus, on a
    /// display whose rate is not known.
    pub fn new(size: Size) -> Self {
        Self {
            size,
            scale: 1.0,
            focused: true,
            frame: Self::FRAME,
            motion: Motion::Unknown,
            contrast: Contrast::Unknown,
        }
    }
}

/// The input method, as the window should have it: off, or on with the
/// caret's area, so the system's candidate window opens beside it.
/// [`Runtime::ime`](crate::Runtime::ime) gives it for the focused field.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Ime {
    /// No text field takes text: the input method is off.
    Off,
    /// A field takes text, and its caret is in `area`, in logical pixels
    /// from the window's top left.
    On {
        /// The caret's area.
        area: kudelma_ui_core::Rect,
    },
}
