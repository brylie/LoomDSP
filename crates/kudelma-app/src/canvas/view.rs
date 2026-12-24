//! The views of the patch that host a canvas, and what each is: its UI ID,
//! its model, and the message its events go out as (ui-layer.md, section 9).
//!
//! Every view is one [`CanvasElement`](super::CanvasElement) with input
//! state of its own. Nothing else tells one from another, so what a view
//! does differently is here.

use super::canvas_id;
use crate::{App, Message};
use kudelma_canvas::{CanvasEvent, CanvasFocusPolicy, CanvasList, CanvasModel, CanvasTyped};
use kudelma_ui_core::{Rect, UiId};

/// One view of the patch.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) enum View {
    /// The patch canvas.
    #[default]
    Canvas,
    /// The Panel pane's controls (`pane.rs`).
    Pane,
    /// The larger view of one curve or step grid (`larger.rs`).
    Larger,
}

impl View {
    /// The UI ID of the view's element. Its parts are inside it.
    pub(crate) fn id(self) -> UiId {
        match self {
            Self::Canvas => canvas_id(),
            Self::Pane => crate::pane::controls_id(),
            Self::Larger => crate::larger::body_id(),
        }
    }

    /// The view `id` names, or the view of the part it names.
    pub(crate) fn of(id: &UiId) -> Option<Self> {
        [Self::Canvas, Self::Pane, Self::Larger]
            .into_iter()
            .find(|view| id.is_under(&view.id()))
    }

    /// The message one of the view's events goes out as.
    pub(crate) fn message(self, event: CanvasEvent) -> Message {
        match self {
            Self::Canvas => Message::Canvas(event),
            Self::Pane => Message::Pane(event),
            Self::Larger => Message::Larger(event),
        }
    }
}

impl App {
    /// The model of `view`: what it shows now.
    pub(crate) fn view_model(&self, view: View) -> CanvasModel<'_> {
        match view {
            View::Canvas => self.canvas_model(),
            View::Pane => self.pane_model(),
            View::Larger => self.larger_model(),
        }
    }

    /// Who else has the keyboard, for a key `view` hears itself.
    pub(crate) fn view_key_policy(&self, view: View) -> CanvasFocusPolicy {
        match view {
            View::Canvas => self.canvas_key_policy(),
            View::Pane => self.pane_key_policy(),
            View::Larger => self.larger_key_policy(),
        }
    }

    /// The generation of the scene `view` shows.
    pub(crate) fn view_scene_generation(&self, view: View) -> u64 {
        match view {
            View::Canvas => self.session.scene.generation(),
            View::Pane => self.session.pane.scene.generation(),
            View::Larger => self.session.larger.scene.generation(),
        }
    }

    /// The generation of the app lists' choices and state in the scene
    /// `view` shows ([`kudelma_canvas::Scene::lists_generation`]): a screen
    /// reader's nodes follow it, while no built picture does.
    pub(crate) fn view_lists_generation(&self, view: View) -> u64 {
        match view {
            View::Canvas => self.session.scene.lists_generation(),
            View::Pane => self.session.pane.scene.lists_generation(),
            View::Larger => self.session.larger.scene.lists_generation(),
        }
    }

    /// The control of `view` that has the keyboard, if one has.
    pub(crate) fn view_focus(&self, view: View) -> Option<(u32, usize)> {
        self.a11y.focus_in(view)
    }

    /// The tiles selected in `view`. The pane's one tile always is, so its
    /// controls take the keys.
    pub(crate) fn view_selection(&self, view: View) -> &std::collections::BTreeSet<u32> {
        match view {
            View::Canvas => &self.session.selection,
            View::Pane => &self.session.pane.selection,
            View::Larger => &self.session.larger.selection,
        }
    }

    /// True while `view`, or a part of it, has the runtime's focus.
    pub(crate) fn view_has_focus(&self, view: View) -> bool {
        self.focus.as_ref().is_some_and(|id| id.is_under(&view.id()))
    }

    /// True while the keys go to `view`. With nothing focused they go to
    /// the canvas, the window's home.
    pub(crate) fn view_has_keys(&self, view: View) -> bool {
        self.view_has_focus(view) || (view == View::Canvas && self.focus.is_none())
    }

    /// The view that shows `tile` now. The pane's tile is in no level's
    /// scene, so no tile is in two. A tile whose widget the larger view
    /// shows is the larger view's while it is open, as the dialog covers
    /// the view that opened it.
    pub(crate) fn view_of_tile(&self, tile: u32) -> View {
        if self.session.larger.selection.contains(&tile) {
            View::Larger
        } else if self.pane_open && self.session.pane.selection.contains(&tile) {
            View::Pane
        } else {
            View::Canvas
        }
    }

    /// The tile `id` as the view that shows it draws it.
    pub(crate) fn shown_tile(&self, id: u32) -> Option<&kudelma_canvas::ModuleView> {
        match self.view_of_tile(id) {
            View::Canvas => self.session.scene.module(id),
            View::Pane => self.session.pane.scene.module(id),
            View::Larger => self.session.larger.scene.module(id),
        }
    }

    /// How many presses landed outside `view`.
    pub(crate) fn pressed_outside(&self, view: View) -> u64 {
        match view {
            View::Canvas => self.pressed_outside.canvas,
            View::Pane => self.pressed_outside.pane,
            View::Larger => self.pressed_outside.larger,
        }
    }
}

/// How many presses landed outside each view.
#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct PressedOutside {
    /// Outside the canvas.
    pub(crate) canvas: u64,
    /// Outside the Panel pane.
    pub(crate) pane: u64,
    /// Outside the larger view's body.
    pub(crate) larger: u64,
}

/// The view's open choice list, as its element holds it.
pub(super) fn list_in(app: &App, element: &super::CanvasElement, bounds: Rect) -> Option<CanvasList> {
    element.input.open_list(&app.view_model(element.view), bounds)
}

/// The view's open typed field, as its element holds it.
pub(super) fn typed_in(app: &App, element: &super::CanvasElement, bounds: Rect) -> Option<CanvasTyped> {
    element.input.typed_field(&app.view_model(element.view), bounds)
}
