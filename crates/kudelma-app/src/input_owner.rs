//! Who has the input over the window.
//!
//! Every event reaches the runtime first, which routes it by section 6,
//! rule 6 of the UI layer spec: Panic, always heard (`App::always_key`,
//! `runtime_app.rs`), then the open question, the elements and fields, the
//! open overlay's keys, the canvas as the window's home element, and last
//! the app's shortcuts for a key nothing took (`App::unclaimed_key`). The
//! app's side of it is here: who owns the input, the overlay's keys, and
//! what the canvas may take.

use crate::canvas::View;
use crate::{App, settings};
use kudelma_ui_core::{Key, KeyEvent};

/// Who the keys and clicks over the window belong to. When two are open, the
/// earlier one has the input. From `Question` down to `Preferences` this is the
/// order the view draws them, top layer first. The rest are small and open
/// over the canvas, and do not normally share the screen.
///
/// To add an overlay, add it here and to [`Overlays`](crate::overlays::Overlays):
/// a panel is one more [`Overlay`](crate::overlays::Overlay) variant, and the
/// compiler points to `Overlays::owner` and [`App::overlay_key`]. The canvas, the
/// clipboard keys, and key handling then follow.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum InputOwner {
    /// A question must be answered first.
    Question,
    /// The help overlay.
    Help,
    /// The licence chooser, over Preferences or the inspector.
    Chooser,
    /// The Your patches browser.
    Patches,
    /// The Preferences window.
    Preferences,
    /// The module browser.
    Browser,
    /// The probe menu on an output.
    ProbeMenu,
    /// The tile's context menu.
    TileMenu,
    /// The larger view of a curve or a step grid. A menu its widget opens
    /// is over it.
    Larger,
    /// Nothing is over the canvas.
    Canvas,
}

impl App {
    /// Who has the input now.
    pub(crate) fn input_owner(&self) -> InputOwner {
        match self.overlays.owner() {
            InputOwner::Canvas if self.session.larger.shown.is_some() => InputOwner::Larger,
            owner => owner,
        }
    }

    /// Whether the canvas owns input, including its editor and shortcuts.
    pub(crate) fn no_overlay(&self) -> bool {
        self.input_owner() == InputOwner::Canvas
    }

    /// True while a pointer press reaches the window's own parts: a tile
    /// and its controls, the toolbar, the right panel's tabs, and the stats
    /// bar. That is only while nothing is open. Every panel and menu the
    /// view draws puts a layer over the whole window (`view.rs`), either
    /// to close itself on a press outside or to hold the press, so the
    /// press never reaches what is below. The small menus on the canvas do
    /// this too.
    ///
    /// A screen reader follows the pointer: what a press cannot reach is
    /// hidden from it and refuses its actions (ui-layer.md, section 7,
    /// rule 24). A test presses under every panel and checks that the tree
    /// agrees (`a11y::tests::the_tree_follows_the_pointer_under_every_panel`).
    pub(crate) fn pointer_reaches_window(&self) -> bool {
        self.input_owner() == InputOwner::Canvas
    }

    /// True while a screen reader's action on the canvas's part `id` is
    /// carried out: whenever a press reaches the window, and, with the
    /// larger view open, on the parts of its own widget.
    pub(crate) fn reader_reaches(&self, id: &kudelma_ui_core::UiId) -> bool {
        self.pointer_reaches_window()
            || (self.input_owner() == InputOwner::Larger && id.is_under(&crate::larger::body_id()))
    }

    /// Who else has the keyboard, for the canvas: the overlays, the matrix,
    /// and the app's text fields. One place decides it, so the canvas never
    /// infers it from loose flags.
    pub(crate) fn canvas_focus_policy(&self) -> kudelma_canvas::CanvasFocusPolicy {
        kudelma_canvas::CanvasFocusPolicy {
            interactive: self.input_owner() == InputOwner::Canvas,
            // The matrix keeps no flag: while the runtime's focus is on one
            // of its parts, the canvas reports a press on it
            // (`PointerDown`), which gives the keys back to the canvas.
            matrix_keyboard: self.focus_in_matrix()
                || self.session.outline.active
                || self.toolbar_has_focus()
                || self.session.outline.inspector_action.is_some(),
            jump_keyboard: self.session.outline.has_jump(),
            // A part of the runtime's has the keys; the canvas's own focus
            // is the canvas's.
            text_field_keys: self.part_focus().is_some(),
            text_field_keeps_tab: self.text_field_tabs(self.part_focus()),
        }
    }

    /// [`Self::canvas_focus_policy`] for a key the canvas hears itself, as
    /// the window's home element or as the focused element. The runtime
    /// gives it a key only while its own focus is on nothing or on the
    /// canvas, so the toolbar has no keys then, though the app's copy of
    /// the focus can still say so: a Tab that leaves the toolbar clears the
    /// runtime's focus and goes on to the canvas in the same turn, and the
    /// app hears of the move only on the next (ui-layer.md, section 6,
    /// rule 2's table: Tab from the toolbar goes into the canvas).
    pub(crate) fn canvas_key_policy(&self) -> kudelma_canvas::CanvasFocusPolicy {
        let mut policy = self.canvas_focus_policy();
        policy.matrix_keyboard =
            self.focus_in_matrix() || self.session.outline.active || self.session.outline.inspector_action.is_some();
        policy
    }

    /// Who else has the keyboard, for the Panel pane: the canvas's answer,
    /// except that the pane's own focus is no other part's.
    pub(crate) fn pane_focus_policy(&self) -> kudelma_canvas::CanvasFocusPolicy {
        kudelma_canvas::CanvasFocusPolicy {
            text_field_keys: !self.view_has_focus(View::Pane) && self.part_focus().is_some(),
            text_field_keeps_tab: [false; 2],
            ..self.canvas_focus_policy()
        }
    }

    /// [`Self::pane_focus_policy`] for a key the pane hears itself, with the
    /// same reason as [`Self::canvas_key_policy`].
    pub(crate) fn pane_key_policy(&self) -> kudelma_canvas::CanvasFocusPolicy {
        kudelma_canvas::CanvasFocusPolicy {
            text_field_keys: false,
            matrix_keyboard: false,
            ..self.pane_focus_policy()
        }
    }

    /// A key no widget used while an overlay has the input. An overlay's keys
    /// stop here, so none reaches the canvas or a window behind it.
    pub(crate) fn overlay_key(&mut self, event: &KeyEvent) {
        let KeyEvent::Pressed { key, modifiers, .. } = event else {
            return;
        };
        let escape = *key == Key::Escape;
        match self.input_owner() {
            // These have listeners or widgets of their own, and the menus
            // their own keys (`menus.rs`), which `update` gives them first.
            InputOwner::Question
            | InputOwner::Help
            | InputOwner::Patches
            | InputOwner::Browser
            | InputOwner::ProbeMenu
            | InputOwner::TileMenu
            | InputOwner::Canvas => {}
            // Escape its widget did not use closes it (panel-widgets.md,
            // The editor host).
            InputOwner::Larger if escape => self.larger_escape(),
            InputOwner::Larger => {}
            InputOwner::Chooser if escape => self.overlays.chooser = None,
            InputOwner::Chooser => {}
            InputOwner::Preferences => match key {
                Key::Escape => self.preferences(settings::Message::Close),
                Key::Character(',') if modifiers.shortcut() && !modifiers.shift => self.toggle_preferences(),
                _ => {}
            },
        }
    }
}

#[cfg(test)]
pub(crate) mod tests;
