//! The shell's steps that need no window: what the layers see, what the
//! window must do after a report, the layers' scripted input, the order of
//! turns around the pointer gate, the window's attributes, which turn a
//! frame starts with, and how the loop waits. The event loop only calls
//! them and carries out what they return, so each can be tested with no
//! window and no event loop.

use super::pacing::{FrameKind, Wait};
use super::{Gate, Layers, Parts, Report, ScriptedInput};
use crate::app::{App, WindowSpec};
use crate::event::{DriverEvent, Ime};
use crate::runtime::Runtime;
use kudelma_ui_core::{Cursor, Point, Size};
use std::collections::VecDeque;
use winit::dpi::LogicalSize;
use winit::event_loop::ControlFlow;
use winit::window::{Window, WindowAttributes};

use super::pacing::Pacing;

/// Runs `f` with the layers' view of `runtime`: the app, a waker, the
/// window as the runtime knows it, and the panels.
pub(super) fn with_parts<A: App, R>(runtime: &mut Runtime<A>, f: impl FnOnce(Parts<'_, A>) -> R) -> R {
    let waker = runtime.waker();
    let window = runtime.window();
    let (app, panels) = runtime.parts();
    f(Parts {
        app,
        waker: &waker,
        window,
        panels,
    })
}

/// `want` when the window does not show it yet, or `None` when it does;
/// `applied` is what the window was last set to. The pointer's shape and
/// the input method are the runtime's alone (ui-layer.md, section 8,
/// rule 4): with no shape the plain arrow, and with no field the input
/// method off, so neither outlasts the part that asked for it.
pub(super) fn to_apply<T: Copy + PartialEq>(applied: &mut Option<T>, want: T) -> Option<T> {
    if *applied == Some(want) {
        return None;
    }
    *applied = Some(want);
    Some(want)
}

/// What the shell keeps between reports: what the window was last set
/// to, so it is set again only on a change, and the layers' input still
/// to run.
#[derive(Debug, Default)]
pub(super) struct Steps {
    /// The pointer's shape the window was last set to.
    cursor: Option<Cursor>,
    /// The input method the window was last set to.
    ime: Option<Ime>,
    /// Input the layers reported for the runtime, not yet given to it.
    scripted: VecDeque<ScriptedInput>,
}

/// What the window must do after the layers' report. `None` keeps what
/// the window shows.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct WindowCalls {
    /// The pointer's shape to set.
    pub cursor: Option<Cursor>,
    /// The input method to set.
    pub ime: Option<Ime>,
    /// Ask for a frame.
    pub redraw: bool,
    /// End the loop: the app quit.
    pub exit: bool,
}

impl Steps {
    /// Asks the layers for their report and works out what the window must
    /// do: the runtime's cursor and input method, each only when it
    /// changed, a frame when the layers' time for one has come, and the end
    /// of the loop once the app quit or the driver was told to (`quit`).
    /// The layers' scripted input waits for the turns after this one.
    pub fn report<A: App, L: Layers<A>>(
        &mut self,
        runtime: &mut Runtime<A>,
        layers: &mut L,
        pacing: &mut Pacing,
        quit: bool,
    ) -> WindowCalls {
        let Report { redraw, input } = with_parts(runtime, |parts| layers.report(parts));
        self.scripted.extend(input);
        WindowCalls {
            cursor: to_apply(&mut self.cursor, runtime.cursor().unwrap_or(Cursor::Default)),
            ime: to_apply(&mut self.ime, runtime.ime().unwrap_or(Ime::Off)),
            redraw: pacing.layers(redraw),
            exit: quit || runtime.exited(),
        }
    }

    /// The next input the layers hold, as the event of a turn of its own,
    /// at its own place or at the window's pointer (`held`). `None` once
    /// the app quit, so nothing scripted runs after it, or when nothing
    /// waits.
    pub fn next_scripted(&mut self, quit: bool, held: Option<Point>) -> Option<DriverEvent> {
        if quit {
            return None;
        }
        let ScriptedInput { event, at } = self.scripted.pop_front()?;
        Some(DriverEvent::Input {
            event,
            pointer: at.or(held),
        })
    }
}

/// Runs the turns for the window's `converted` events, in order. Each
/// pointer event asks the layers' gate first (`ask`): `Pass` runs its
/// turn, `Hold` drops it, and `After` runs the layers' input first, one
/// turn each, then asks again, so what the layers do for the real event
/// comes after that input, not before it. `held` is the window's pointer,
/// for input with no place of its own. `cx` is what `ask` and `turn` work
/// on: the event loop's handler.
pub(super) fn gated_turns<C>(
    converted: Vec<DriverEvent>,
    held: Option<Point>,
    cx: &mut C,
    ask: impl Fn(&mut C, &kudelma_ui_core::Event, Option<Point>) -> Gate,
    mut turn: impl FnMut(&mut C, DriverEvent),
) {
    'events: for converted in converted {
        let gate_of = |cx: &mut C| match &converted {
            DriverEvent::Input {
                event: event @ kudelma_ui_core::Event::Pointer(_),
                pointer,
            } => ask(cx, event, *pointer),
            _ => Gate::Pass,
        };
        let mut gate = gate_of(cx);
        loop {
            match gate {
                Gate::Pass => break,
                Gate::Hold => continue 'events,
                Gate::After(first) => {
                    for ScriptedInput { event, at } in first {
                        let pointer = at.or(held);
                        turn(cx, DriverEvent::Input { event, pointer });
                    }
                    gate = gate_of(cx);
                }
            }
        }
        turn(cx, converted);
    }
}

/// What the layers do with the real pointer event `event` at `pointer`.
pub(super) fn gate<A: App, L: Layers<A>>(
    runtime: &mut Runtime<A>,
    layers: &mut L,
    event: &kudelma_ui_core::Event,
    pointer: Option<Point>,
) -> Gate {
    with_parts(runtime, |parts| layers.pointer_gate(parts, event, pointer))
}

/// The window the app asks for (`spec`), at `size` in logical pixels, with
/// the app's ID on a Linux desktop (`app_id`). It starts hidden, so it shows
/// only once its first frame is drawn.
pub(super) fn attributes(spec: &WindowSpec, size: Size, app_id: Option<&str>) -> WindowAttributes {
    let attributes = Window::default_attributes()
        .with_title(spec.title.clone())
        .with_inner_size(LogicalSize::new(size.width, size.height))
        .with_visible(false);
    #[cfg(target_os = "linux")]
    let attributes = match app_id {
        // One setting inside winit serves both window systems, whichever of
        // the two traits sets it.
        Some(id) => winit::platform::wayland::WindowAttributesExtWayland::with_name(attributes, id, id),
        None => attributes,
    };
    #[cfg(not(target_os = "linux"))]
    let _ = app_id;
    match spec.min_size {
        Some(min) => attributes.with_min_inner_size(LogicalSize::new(min.width, min.height)),
        None => attributes,
    }
}

/// The runtime's turn that a frame of `kind` starts with: none for a frame
/// the shell asked for, since the turn that asked drew it already.
pub(super) fn frame_event(kind: FrameKind) -> Option<DriverEvent> {
    match kind {
        FrameKind::Asked => None,
        FrameKind::Animation => Some(DriverEvent::Frame),
        FrameKind::System => Some(DriverEvent::RedrawRequested),
    }
}

/// How the loop waits while a lost device waits for its next try at
/// `retry`: until then at the latest, so the try is made on time.
pub(super) fn wait_for_retry(wait: Wait, retry: Option<std::time::Instant>) -> Wait {
    match (wait, retry) {
        (Wait::Poll, _) | (_, None) => wait,
        (Wait::Sleep, Some(at)) => Wait::Until(at),
        (Wait::Until(due), Some(at)) => Wait::Until(due.min(at)),
    }
}

/// How the event loop waits, as winit says it.
pub(super) fn control_flow(wait: Wait) -> ControlFlow {
    match wait {
        Wait::Sleep => ControlFlow::Wait,
        Wait::Until(at) => ControlFlow::WaitUntil(at),
        Wait::Poll => ControlFlow::Poll,
    }
}

#[cfg(test)]
mod tests;
