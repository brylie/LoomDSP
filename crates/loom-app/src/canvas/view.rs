//! The views of the patch that host a canvas, and what each is: its UI ID,
//! its model, and the message its events go out as (ui-layer.md, section 9).
//!
//! Every view is one [`CanvasElement`](super::CanvasElement) with input
//! state of its own. Nothing else tells one from another, so what a view
//! does differently is here.

use super::canvas_id;
use crate::{App, Message};
use loom_canvas::{CanvasEvent, CanvasFocusPolicy, CanvasModel, CanvasTyped};
use loom_ui_core::{Rect, UiId};

/// One view of the patch.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum View {
    /// The patch canvas.
    Canvas,
}

impl View {
    /// The UI ID of the view's element. Its parts are inside it.
    pub(crate) fn id(self) -> UiId {
        match self {
            Self::Canvas => canvas_id(),
        }
    }

    /// The message one of the view's events goes out as.
    pub(crate) fn message(self, event: CanvasEvent) -> Message {
        match self {
            Self::Canvas => Message::Canvas(event),
        }
    }
}

impl App {
    /// The model of `view`: what it shows now.
    pub(crate) fn view_model(&self, view: View) -> CanvasModel<'_> {
        match view {
            View::Canvas => self.canvas_model(),
        }
    }

    /// Who else has the keyboard, for a key `view` hears itself.
    pub(crate) fn view_key_policy(&self, view: View) -> CanvasFocusPolicy {
        match view {
            View::Canvas => self.canvas_key_policy(),
        }
    }

    /// The generation of the scene `view` shows.
    pub(crate) fn view_scene_generation(&self, view: View) -> u64 {
        match view {
            View::Canvas => self.session.scene.generation(),
        }
    }

    /// The control of `view` that has the keyboard, if one has.
    pub(crate) fn view_focus(&self, view: View) -> Option<(u32, usize)> {
        match view {
            View::Canvas => self.a11y.focus(),
        }
    }

    /// How many presses landed outside `view`.
    pub(crate) fn pressed_outside(&self, view: View) -> u64 {
        match view {
            View::Canvas => self.pressed_elsewhere,
        }
    }
}

/// The view's open typed field, as its element holds it.
pub(super) fn typed_in(app: &App, element: &super::CanvasElement, bounds: Rect) -> Option<CanvasTyped> {
    element.input.typed_field(&app.view_model(element.view), bounds)
}
