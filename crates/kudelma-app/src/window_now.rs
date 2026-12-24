//! What the window shows now, read from the runtime at the start of each
//! update: the canvas's live view, its typed field, and the field that has
//! the keys.
//!
//! The runtime holds them, and an update's context reads them, so the app
//! keeps them for the update that needs them: Tab between fields and a
//! shortcut read the focus in the key's own turn (ui-layer.md, section 6,
//! rule 6, step 6), and `locate` and the accessibility tree read where the
//! canvas is.

use crate::canvas::View;
use crate::control::Found;
use crate::places::Places;
use crate::{App, Message};
use kudelma_canvas::{CanvasTyped, CanvasView};
use kudelma_ui_core::UiId;

/// What the window showed when the current update began.
#[derive(Debug, Clone, Default)]
pub(crate) struct WindowNow {
    /// The canvas and its camera, once it is laid out.
    pub(crate) canvas: Option<CanvasView>,
    /// The Panel pane's controls and how they are placed, while it is open.
    pub(crate) pane: Option<CanvasView>,
    /// The larger view's body, while it is open.
    pub(crate) larger: Option<CanvasView>,
    /// The window's inside size, in logical pixels, or nothing with no
    /// window.
    pub(crate) size: kudelma_ui_core::Size,
    /// The typed value field of the canvas or of the Panel pane, while one
    /// is open.
    pub(crate) typed: Option<CanvasTyped>,
    /// The text field that has the keys, if one does.
    pub(crate) field: Option<UiId>,
    /// The runtime's focus stops, in reading order, as last laid out: for
    /// a Tab step that needs one the app keeps no list of (`chrome.rs`).
    pub(crate) stops: Vec<UiId>,
    /// There is a window: the runtime holds the window's root panel. An
    /// update through `App::send`, in tests, has none, so nothing reads
    /// where a part is.
    pub(crate) window: bool,
    /// The latest press was a key, not the pointer
    /// (`Context::focus_by_key`): a focus that reaches the canvas now came
    /// by the keys, so its tile shows the ring.
    pub(crate) by_key: bool,
    /// The latest input was a held key's repeat (`Context::repeated_key`):
    /// what comes of it is no new answer to the player.
    pub(crate) repeat: bool,
    /// The system's motion setting, as the window's driver last read it
    /// (ui-layer.md, section 2, rule 12). `Unknown` with no window.
    pub(crate) motion: kudelma_ui::Motion,
    /// The system's contrast setting, as the window's driver last read it
    /// (ui-layer.md, section 2, rule 12). `Unknown` with no window.
    pub(crate) contrast: kudelma_ui::Contrast,
}

impl App {
    /// Reads what the window shows from the update's context.
    pub(crate) fn read_window(&mut self, cx: &kudelma_ui::Context<'_, Message>) {
        let before = self.window_now.size;
        let window = cx.holds(&crate::chrome::window_id());
        // An update with no window, through `App::send` in tests, keeps the
        // setting the window last gave.
        let motion = if window {
            cx.window().motion
        } else {
            self.window_now.motion
        };
        let contrast = if window {
            cx.window().contrast
        } else {
            self.window_now.contrast
        };
        self.window_now = WindowNow {
            canvas: crate::canvas::live_view(View::Canvas, cx),
            pane: crate::canvas::live_view(View::Pane, cx),
            larger: crate::canvas::live_view(View::Larger, cx),
            size: if window { cx.window().size } else { self.window_now.size },
            typed: crate::canvas::live_typed(self, cx),
            field: cx.focused().filter(|_| cx.field_has_focus()).cloned(),
            stops: cx.focus_stops().to_vec(),
            window,
            by_key: cx.focus_by_key(),
            repeat: cx.repeated_key(),
            motion,
            contrast,
        };
        // The larger view's widget takes the dialog's room, which follows
        // the window: built again on a resize, never per frame.
        if self.window_now.size != before && self.session.larger.shown.is_some() {
            self.refresh_larger();
        }
    }

    /// Whether motion is reduced now: the player's choice in Preferences,
    /// resolved with the system's setting (preferences.md, Reduced motion).
    /// The canvas reads it; nothing reaches the engine.
    pub(crate) fn motion_reduced(&self) -> bool {
        self.rig.store.saved().reduced_motion.resolve(self.window_now.motion)
    }

    /// The style the canvas draws with now: the dark one, or with each
    /// tile's outline back when the system asks for more contrast
    /// (visual-system.md, Surfaces; ADR-0093). The two share every measure,
    /// so what reads geometry keeps `canvas::canvas_style`.
    pub(crate) fn drawn_style(&self) -> &'static kudelma_style::Style {
        if self.window_now.contrast == kudelma_ui::Contrast::More {
            kudelma_style::more_contrast()
        } else {
            crate::canvas::canvas_style()
        }
    }

    /// The text field that has the keys now.
    pub(crate) fn focused_field_now(&self) -> Option<&UiId> {
        self.window_now.field.as_ref()
    }

    /// Where the canvas and its typed field are now, for the tree.
    pub(crate) fn places_now(&self) -> Places {
        Places::live(
            self.window_now.canvas,
            self.window_now.pane,
            self.window_now.larger,
            self.window_now.typed.clone(),
        )
    }

    /// What `locate` starts from: the canvas and its places now. A part of
    /// the runtime's own is placed when the answer runs (`Found::find_ours`),
    /// since that waits for a current layout.
    pub(crate) fn found_now(&self) -> Found {
        Found {
            canvas: self.window_now.canvas,
            places: self.places_now(),
            ..Found::default()
        }
    }
}

#[cfg(test)]
mod tests;
