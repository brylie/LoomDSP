//! The window's layers on `kudelma-ui`'s shell: the app draws every frame
//! itself (ui-layer.md, section 9, rule 8).
//!
//! The shell owns the window, the GPU, the runtime, and the redraw rule.
//! These layers draw a frame through [`WindowPainter`] (`drawing.rs`), the
//! same path a capture takes, and hand the shell the control channel's
//! scripted input, one event a report, as the keyboard and the pointer
//! give theirs (`pointer.rs`).

use crate::App;
use crate::drawing::{FrameTarget, WindowPainter};
use kudelma_ui::paint::Typesetter;
use kudelma_ui::shell::{Frame, Gate, Layers, Parts, Redraw, Report};
use std::cell::RefCell;

/// The app's layers in the shell's window.
pub(crate) struct AppLayers {
    /// The renderers, made at the first frame for its format and device,
    /// and again if a frame's format or device generation differs.
    painter: Option<WindowPainter>,
    /// The text the panels are measured and drawn with: one typesetter for
    /// both, so what is measured is what is drawn.
    text: RefCell<Typesetter>,
    /// A scripted step went in and no frame has been drawn since: the next
    /// waits for one, so each step is drawn before the next (control
    /// channel, Pointer commands).
    stepped: bool,
    /// The toolbar's widest set was measured and sent to the app
    /// (`Message::ToolbarMeasured`), which happens once.
    measured: bool,
}

impl AppLayers {
    /// Layers with nothing drawn yet.
    pub(crate) fn new() -> Self {
        Self {
            painter: None,
            text: RefCell::new(Typesetter::new()),
            stepped: false,
            measured: false,
        }
    }
}

impl AppLayers {
    /// A frame was drawn: one the window shows lets the next scripted step
    /// go in; a capture, drawn into its own texture, does not.
    fn drawn(&mut self, capture: bool) {
        if !capture {
            self.stepped = false;
        }
    }
}

impl Layers<App> for AppLayers {
    /// Draws a whole frame, for the window or for a capture: a capture is
    /// the frame the window shows, drawn again into its own texture.
    fn draw(&mut self, mut parts: Parts<'_, App>, frame: &Frame<'_>) {
        let target = FrameTarget {
            device: frame.device,
            queue: frame.queue,
            view: frame.view,
            format: frame.format,
            size: frame.size,
            scale: frame.scale,
            capture: frame.capture,
            generation: frame.generation,
            clock: Some(frame.clock),
        };
        if self.painter.as_ref().is_none_or(|painter| !painter.draws(&target)) {
            self.painter = Some(WindowPainter::new(frame.device, frame.format, frame.generation));
        }
        let Some(painter) = self.painter.as_mut() else { return };
        let drop = parts.app.drop_marks();
        painter.draw(&mut parts.panels, &self.text, &target, &drop);
        self.drawn(frame.capture);
    }

    /// The toolbar's measured width, once, and the control channel's
    /// scripted input, one step a report, each after the last one's frame,
    /// as a pointer and a keyboard give theirs (`pointer.rs`). A scripted
    /// press outside the cable jump list closes it first, as a real one
    /// does.
    fn report(&mut self, parts: Parts<'_, App>) -> Report {
        // The window's minimum width follows the toolbar's widest set as
        // this typesetter measures it, since the labels' widths follow
        // their words
        // (visual-system.md, Toolbar, the window's minimum size).
        if !self.measured {
            self.measured = true;
            let width = parts.app.widest_toolbar(&mut *self.text.borrow_mut());
            parts.waker.send(crate::Message::ToolbarMeasured(width));
        }
        let input = if self.stepped {
            Vec::new()
        } else {
            parts.app.next_scripted(&parts.panels)
        };
        self.stepped |= !input.is_empty();
        for step in &input {
            parts
                .waker
                .send_all(parts.app.press_messages(&parts.panels, &step.event, step.at));
        }
        Report {
            redraw: if parts.app.pointer.waiting() || !input.is_empty() {
                Redraw::NextFrame
            } else {
                Redraw::No
            },
            input,
        }
    }

    /// A real pointer takes over from the script (`Pointer::gate`), and a
    /// real press outside the cable jump list closes it, before the press
    /// goes on. What the press sends goes only once it passes, so it comes
    /// after the input the script held, which the shell runs first.
    fn pointer_gate(
        &mut self,
        parts: Parts<'_, App>,
        event: &kudelma_ui_core::Event,
        pointer: Option<kudelma_ui_core::Point>,
    ) -> Gate {
        let gate = parts.app.pointer.gate(event);
        if gate == Gate::Pass {
            parts
                .waker
                .send_all(parts.app.press_messages(&parts.panels, event, pointer));
        }
        gate
    }
}

#[cfg(test)]
mod tests;
